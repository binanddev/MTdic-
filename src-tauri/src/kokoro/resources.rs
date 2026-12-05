use std::{
    fs::{self, OpenOptions},
    io::{Seek, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};

use super::{command, open_mp3, prepare_model, prepare_runtime, run, Cache, SETUP_ERROR};
use crate::dictionary::AppResult;

const REVISION: &str = "2";
const PREFIX: &str = "install-";
const BUSY: &str = "Một cửa sổ khác đang quản lý tài nguyên Kokoro.";
const REMOVE_ERROR: &str = "Không thể gỡ tài nguyên Kokoro. Hãy thử lại.";
const CHECK_ERROR: &str = "Kokoro không tạo được âm thanh kiểm tra.";

pub(super) struct Installed {
    pub(super) python: PathBuf,
    pub(super) model: PathBuf,
    current: bool,
    directory: Option<PathBuf>,
}

pub(super) fn installed(data: &Path) -> Option<Installed> {
    let root = data.join("kokoro");
    if let Ok(name) = fs::read_to_string(root.join("active")) {
        let id = name.strip_prefix(PREFIX)?;
        uuid::Uuid::parse_str(id).ok()?;
        let directory = root.join(name);
        let mut installation = check_paths(&directory, "runtime", "model")?;
        installation.current = fs::read_to_string(directory.join("revision"))
            .as_deref()
            .ok()
            == Some(REVISION);
        installation.directory = Some(directory);
        Some(installation)
    } else {
        check_paths(&root, "runtime-v1", "model-v1")
    }
}

fn check_paths(root: &Path, runtime: &str, model: &str) -> Option<Installed> {
    let runtime = root.join(runtime);
    let python = runtime.join("venv/bin/python");
    let model = root.join(model);
    let complete = runtime.join("venv-ready").is_file()
        && python.is_file()
        && ["config.json", "kokoro-v1_0.pth", "af_heart.pt"]
            .iter()
            .all(|name| model.join(name).is_file());
    complete.then_some(Installed {
        python,
        model,
        current: false,
        directory: None,
    })
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Download,
    Update,
    Remove,
}

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    #[default]
    Idle,
    Starting,
    DownloadingModel,
    InstallingRuntime,
    Checking,
    Activating,
    Removing,
    Complete,
    Current,
}

#[derive(Clone, Default, Serialize)]
struct Progress {
    stage: Stage,
    busy: bool,
    error: Option<String>,
}

#[derive(Serialize)]
pub struct Status {
    supported: bool,
    installed: bool,
    current: bool,
    has_resources: bool,
    progress: Progress,
}

#[derive(Clone, Default)]
pub struct Job(Arc<Mutex<Progress>>);

impl Job {
    pub fn status(&self, data: &Path) -> Status {
        let installation = installed(data);
        Status {
            supported: super::SUPPORTED,
            installed: installation.is_some(),
            current: installation.is_some_and(|install| install.current),
            has_resources: data.join("kokoro").exists(),
            progress: self.0.lock().unwrap().clone(),
        }
    }

    pub fn start(&self, data: PathBuf, action: Action) {
        {
            let mut progress = self.0.lock().unwrap();
            if progress.busy {
                return;
            }
            *progress = Progress {
                stage: Stage::Starting,
                busy: true,
                error: None,
            };
        }
        let job = self.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let result = job.perform(&data, action);
            let mut progress = job.0.lock().unwrap();
            progress.busy = false;
            match result {
                Ok(stage) => progress.stage = stage,
                Err(error) => {
                    eprintln!("Kokoro resource operation failed: {error}");
                    progress.error = Some(
                        match error.to_string().as_str() {
                            BUSY => BUSY,
                            _ if matches!(action, Action::Remove) => REMOVE_ERROR,
                            _ => SETUP_ERROR,
                        }
                        .into(),
                    );
                }
            }
        });
    }

    fn stage(&self, stage: Stage) {
        self.0.lock().unwrap().stage = stage;
    }

    fn perform(&self, data: &Path, action: Action) -> AppResult<Stage> {
        fs::create_dir_all(data)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(data.join(".kokoro-resources.lock"))?;
        lock.try_lock().map_err(|_| BUSY)?;
        let root = data.join("kokoro");
        if matches!(action, Action::Remove) {
            self.stage(Stage::Removing);
            let _speech = Cache::new(data).lock()?;
            remove_dir(&root)?;
            return Ok(Stage::Complete);
        }

        let previous = installed(data);
        if previous
            .as_ref()
            .is_some_and(|install| install.current || matches!(action, Action::Download))
        {
            return Ok(Stage::Current);
        }
        fs::create_dir_all(&root)?;
        let active = previous
            .as_ref()
            .and_then(|install| install.directory.as_deref());
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            if entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(PREFIX))
                && Some(entry.path().as_path()) != active
            {
                remove_dir(&entry.path())?;
            }
        }
        let name = format!("{PREFIX}{}", uuid::Uuid::new_v4());
        // uv installs absolute interpreter paths, so the validated directory stays in place.
        let staged = tempfile::Builder::new()
            .prefix(&name)
            .rand_bytes(0)
            .tempdir_in(&root)?;
        let model = staged.path().join("model");
        let runtime = staged.path().join("runtime");

        self.stage(Stage::DownloadingModel);
        prepare_model(
            &model,
            previous.as_ref().map(|install| install.model.as_path()),
        )?;
        self.stage(Stage::InstallingRuntime);
        fs::create_dir(&runtime)?;
        let python = prepare_runtime(&runtime)?;
        self.stage(Stage::Checking);
        validate(data, &python, &model, staged.path())?;
        fs::write(staged.path().join("revision"), REVISION)?;

        self.stage(Stage::Activating);
        let _speech = Cache::new(data).lock()?;
        let mut marker = tempfile::NamedTempFile::new_in(&root)?;
        marker.write_all(name.as_bytes())?;
        marker.as_file().sync_all()?;
        marker.persist(root.join("active"))?;
        let _ = staged.keep();
        for obsolete in [
            active.map(Path::to_path_buf),
            Some(root.join("runtime-v1")),
            Some(root.join("model-v1")),
        ]
        .into_iter()
        .flatten()
        {
            if let Err(error) = remove_dir(&obsolete) {
                eprintln!("Kokoro could not remove old resources: {error}");
            }
        }
        Ok(Stage::Complete)
    }
}

fn validate(data: &Path, python: &Path, model: &Path, directory: &Path) -> AppResult<()> {
    let mut input = tempfile::tempfile_in(directory)?;
    input.write_all(b"Hello")?;
    input.rewind()?;
    let output = tempfile::NamedTempFile::new_in(directory)?;
    run(command(data, python, model)
        .arg(output.path())
        .stdin(Stdio::from(input)))?;
    if open_mp3(output.path())?.is_none() {
        return Err(CHECK_ERROR.into());
    }
    Ok(())
}

fn remove_dir(path: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
