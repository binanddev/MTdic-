use std::{
    fs::{self, OpenOptions},
    io::{Seek, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};

use super::{
    command, gpu, open_mp3, prepare_runtime, run, stage_model_asset, Cache, CHECKSUM_ERROR,
    DOWNLOAD_BYTES, DOWNLOAD_ERROR, GPU_SITE_ENV, MODEL_ASSETS, NOT_INSTALLED, RUNTIME_ASSET,
    SETUP_ERROR,
};
use crate::dictionary::AppResult;

const REVISION: &str = "2";
const PREFIX: &str = "install-";
const BUSY: &str = "Một cửa sổ khác đang quản lý tài nguyên Kokoro.";
const REMOVE_ERROR: &str = "Không thể gỡ tài nguyên Kokoro. Hãy thử lại.";
const CHECK_ERROR: &str = "Kokoro không tạo được âm thanh kiểm tra.";

pub(crate) struct Installed {
    pub(super) python: PathBuf,
    pub(super) model: PathBuf,
    current: bool,
    directory: Option<PathBuf>,
}

pub(crate) fn installed(data: &Path) -> Option<Installed> {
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
    DownloadGpu,
    InstallGpu,
    RemoveGpu,
}

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    #[default]
    Idle,
    Starting,
    DownloadingModel,
    DownloadingRuntime,
    DownloadingGpu,
    CheckingLocalGpu,
    InstallingGpu,
    InstallingRuntime,
    Checking,
    Activating,
    Removing,
    Removed,
    GpuRemoved,
    Complete,
    Current,
}

#[derive(Clone, Default, Serialize)]
struct Progress {
    stage: Stage,
    busy: bool,
    percent: u64,
    reused: u8,
    error: Option<String>,
}

#[derive(Serialize)]
pub struct Status {
    supported: bool,
    installed: bool,
    gpu_installed: bool,
    gpu_has_files: bool,
    nvidia_detected: bool,
    gpu_download_bytes: u64,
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
            gpu_installed: gpu::site(data).is_some(),
            gpu_has_files: gpu::directory(data).exists()
                || data.join("kokoro/gpu-downloads").exists(),
            nvidia_detected: gpu::nvidia_detected(),
            gpu_download_bytes: gpu::parts()
                .map(|parts| parts.iter().map(|part| part.asset().bytes).sum())
                .unwrap_or(0),
            current: installation.is_some_and(|install| install.current),
            has_resources: data.join("kokoro").exists(),
            progress: self.0.lock().unwrap().clone(),
        }
    }

    pub fn start(&self, data: PathBuf, action: Action, local: Option<PathBuf>) {
        {
            let mut progress = self.0.lock().unwrap();
            if progress.busy {
                return;
            }
            *progress = Progress {
                stage: Stage::Starting,
                busy: true,
                ..Progress::default()
            };
        }
        let job = self.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let result = job.perform(&data, action, local.as_deref());
            let mut progress = job.0.lock().unwrap();
            progress.busy = false;
            match result {
                Ok(stage) => {
                    progress.stage = stage;
                    progress.percent = 100;
                }
                Err(error) => {
                    eprintln!("Kokoro resource operation failed: {error}");
                    progress.error = Some(
                        match error.to_string().as_str() {
                            BUSY => BUSY,
                            DOWNLOAD_ERROR => DOWNLOAD_ERROR,
                            CHECKSUM_ERROR => CHECKSUM_ERROR,
                            CHECK_ERROR => CHECK_ERROR,
                            NOT_INSTALLED => NOT_INSTALLED,
                            gpu::INVALID_PACKAGE => gpu::INVALID_PACKAGE,
                            gpu::NVIDIA_REQUIRED => gpu::NVIDIA_REQUIRED,
                            gpu::UNSUPPORTED_GPU => gpu::UNSUPPORTED_GPU,
                            _ if matches!(action, Action::DownloadGpu | Action::InstallGpu) => {
                                gpu::GPU_INSTALL_ERROR
                            }
                            _ if matches!(action, Action::Remove | Action::RemoveGpu) => {
                                REMOVE_ERROR
                            }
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

    fn percent(&self, percent: u64) {
        let mut progress = self.0.lock().unwrap();
        progress.percent = progress.percent.max(percent);
    }

    fn transfer(&self, complete: u64) -> impl FnMut(u64, bool) + '_ {
        move |bytes, reused| {
            self.percent((complete + bytes) * 90 / DOWNLOAD_BYTES);
            if reused {
                self.0.lock().unwrap().reused += 1;
            }
        }
    }

    fn perform(&self, data: &Path, action: Action, local: Option<&Path>) -> AppResult<Stage> {
        fs::create_dir_all(data)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(data.join(".kokoro-resources.lock"))?;
        lock.try_lock().map_err(|_| BUSY)?;
        let root = data.join("kokoro");
        match action {
            Action::DownloadGpu => return self.install_gpu(data, &root, None),
            Action::InstallGpu => {
                let source = local.ok_or(gpu::INVALID_PACKAGE)?;
                return self.install_gpu(data, &root, Some(source));
            }
            Action::RemoveGpu | Action::Remove => {
                self.stage(Stage::Removing);
                let _speech = Cache::new(data).lock()?;
                if matches!(action, Action::RemoveGpu) {
                    remove_dir(&gpu::directory(data))?;
                    remove_dir(&root.join("gpu-downloads"))?;
                    return Ok(Stage::GpuRemoved);
                } else {
                    remove_dir(&root)?;
                }
                return Ok(Stage::Removed);
            }
            Action::Download | Action::Update => (),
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

        let downloads = root.join("downloads");
        fs::create_dir_all(&downloads)?;
        fs::create_dir(&model)?;
        self.stage(Stage::DownloadingModel);
        let mut downloaded = 0;
        for asset in &MODEL_ASSETS {
            stage_model_asset(
                asset,
                &model,
                previous.as_ref().map(|install| install.model.as_path()),
                &downloads,
                &mut self.transfer(downloaded),
            )?;
            downloaded += asset.bytes;
        }
        self.stage(Stage::DownloadingRuntime);
        let archive = RUNTIME_ASSET.obtain(&downloads, &mut self.transfer(downloaded))?;

        self.stage(Stage::InstallingRuntime);
        fs::create_dir(&runtime)?;
        let python = prepare_runtime(&runtime, &archive)?;
        self.stage(Stage::Checking);
        self.percent(95);
        validate(data, &python, &model, staged.path(), None).map_err(|error| {
            eprintln!("Kokoro validation failed: {error}");
            CHECK_ERROR
        })?;
        fs::write(staged.path().join("revision"), REVISION)?;

        self.stage(Stage::Activating);
        self.percent(99);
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
            Some(downloads),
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
    fn install_gpu(&self, data: &Path, root: &Path, local: Option<&Path>) -> AppResult<Stage> {
        let installed = installed(data).ok_or(NOT_INSTALLED)?;
        if gpu::site(data).is_some() {
            return Ok(Stage::Current);
        }
        if !gpu::nvidia_detected() {
            return Err(gpu::NVIDIA_REQUIRED.into());
        }
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with("gpu-staging-")
            {
                remove_dir(&entry.path())?;
            }
        }
        let staging = tempfile::Builder::new()
            .prefix("gpu-staging-")
            .tempdir_in(root)?;
        let downloads = root.join("gpu-downloads");
        if local.is_none() {
            fs::create_dir_all(&downloads)?;
        }
        self.stage(if local.is_some() {
            Stage::CheckingLocalGpu
        } else {
            Stage::DownloadingGpu
        });
        let parts = gpu::parts()?;
        let total: u64 = parts.iter().map(|part| part.asset().bytes).sum();
        let wheels = staging.path().join("wheels");
        gpu::stage_wheels(
            &parts,
            local.unwrap_or(&downloads),
            &wheels,
            &mut |bytes, reused| {
                self.percent(bytes * 85 / total);
                if reused {
                    self.0.lock().unwrap().reused += 1;
                }
            },
            local.is_some(),
        )?;

        self.stage(Stage::InstallingGpu);
        let site = staging.path().join("site");
        gpu::install_wheels(&installed.python, &wheels, &site)?;
        remove_dir(&wheels)?;
        self.percent(95);
        self.stage(Stage::Checking);
        validate(
            data,
            &installed.python,
            &installed.model,
            staging.path(),
            Some(&site),
        )
        .map_err(|error| {
            eprintln!("Kokoro GPU validation failed: {error}");
            gpu::UNSUPPORTED_GPU
        })?;
        fs::write(staging.path().join("ready"), b"cu126-v1")?;
        self.percent(99);
        self.stage(Stage::Activating);
        let _speech = Cache::new(data).lock()?;
        let destination = gpu::directory(data);
        remove_dir(&destination)?;
        fs::rename(staging.path(), destination)?;
        if let Err(error) = remove_dir(&downloads) {
            eprintln!("Kokoro could not remove GPU downloads: {error}");
        }
        Ok(Stage::Complete)
    }
}

fn validate(
    data: &Path,
    python: &Path,
    model: &Path,
    directory: &Path,
    gpu_site: Option<&Path>,
) -> AppResult<()> {
    let mut input = tempfile::tempfile_in(directory)?;
    input.write_all(b"Hello")?;
    input.rewind()?;
    let output = tempfile::NamedTempFile::new_in(directory)?;
    let mut render = command(data, python, model);
    if let Some(site) = gpu_site {
        render.env(GPU_SITE_ENV, site);
    }
    run(render
        .arg(output.path())
        .arg(if gpu_site.is_some() { "gpu" } else { "cpu" })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kokoro::{BatchSpeech, Device};

    #[test]
    #[ignore = "requires an NVIDIA GPU, installed CPU resources and the pinned CUDA wheel folder"]
    fn installs_and_runs_cuda_package() -> AppResult<()> {
        let data = PathBuf::from(std::env::var("MTDIC_GPU_TEST_DATA")?);
        let package = PathBuf::from(std::env::var("MTDIC_GPU_TEST_PACKAGE")?);
        let job = Job::default();
        assert!(installed(&data).is_some());
        assert!(matches!(
            job.perform(&data, Action::InstallGpu, Some(&package))?,
            Stage::Complete | Stage::Current
        ));
        assert!(job.status(&data).gpu_installed);
        let cache = Cache::new(&data);
        {
            let _lock = cache.lock()?;
            let mut automatic = BatchSpeech::start(&data, Device::Auto, 2)?;
            assert_eq!(automatic.device, Device::Gpu);
            let audio = automatic
                .render(&cache, "Kokoro is running on the graphics processor.")?
                .ok_or("CUDA did not produce an MP3")?;
            cache.publish(audio, "Kokoro is running on the graphics processor.")?;
        }
        {
            let _lock = cache.lock()?;
            let explicit_gpu = BatchSpeech::start(&data, Device::Gpu, 2)?;
            assert_eq!(explicit_gpu.device, Device::Gpu);
        }
        {
            let _lock = cache.lock()?;
            let cpu = BatchSpeech::start(&data, Device::Cpu, 2)?;
            assert_eq!(cpu.device, Device::Cpu);
        }
        Ok(())
    }
}
