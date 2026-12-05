use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

pub mod resources;

use crate::dictionary::AppResult;

const RESOURCE_URL: &str =
    "https://github.com/binanddev/MTdic-/releases/download/kokoro-resources-v1";
const CONFIG_SHA256: &str = "5abb01e2403b072bf03d04fde160443e209d7a0dad49a423be15196b9b43c17f";
const WEIGHTS_SHA256: &str = "496dba118d1a58f5f3db2efc88dbdc216e0483fc89fe6e47ee1f2c53f18ad1e4";
const VOICE_SHA256: &str = "0ab5709b8ffab19bfd849cd11d98f75b60af7733253ad0d67b12382a102cb4ff";
const RUNTIME_ARCHIVE: &str = "kokoro-runtime-linux-amd64-v1.tar";
const RUNTIME_SHA256: &str = include_str!("kokoro-runtime-sha256.txt");
const UV_ARCHIVE: &str = "uv-x86_64-unknown-linux-gnu";
const PYTHON_ARCHIVE: &str =
    "cpython-3.12.12+20260127-x86_64-unknown-linux-gnu-install_only_stripped.tar.gz";
pub const SETUP_ERROR: &str =
    "Không thể thiết lập Kokoro. Kiểm tra kết nối mạng và dung lượng trống rồi thử lại.";
pub const NOT_INSTALLED: &str = "Kokoro chưa được cài. Mở Cài đặt → Tài nguyên để tải.";
pub const SUPPORTED: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));
const UNSUPPORTED: &str =
    "Kokoro chỉ tạo MP3 trên Ubuntu x86-64. Bạn vẫn có thể phát MP3 đã lưu.";
const GENERATE_ERROR: &str = "Không tạo được MP3 bằng Kokoro.";

fn run(command: &mut Command) -> AppResult<()> {
    let result = command.output()?;
    if result.status.success() {
        return Ok(());
    }
    Err(format!(
        "{}: {}",
        result.status,
        String::from_utf8_lossy(&result.stderr).trim()
    )
    .into())
}

fn download(name: &str, destination: &Path, sha256: &str) -> AppResult<()> {
    let directory = destination.parent().ok_or("Invalid download path")?;
    let temporary = tempfile::NamedTempFile::new_in(directory)?;
    run(Command::new("/usr/bin/wget")
        .args([
            "--no-config",
            "--no-hsts",
            "--no-verbose",
            "--timeout=30",
            "--tries=3",
            "-O",
        ])
        .arg(temporary.path())
        .arg(format!("{RESOURCE_URL}/{name}")))?;
    if !matches_sha256(temporary.path(), sha256)? {
        return Err("SHA-256 does not match the expected download".into());
    }
    temporary.persist(destination)?;
    Ok(())
}

fn matches_sha256(path: &Path, digest: &str) -> AppResult<bool> {
    let mut hasher = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()) == digest)
}

fn prepare_runtime(runtime: &Path) -> AppResult<PathBuf> {
    if !SUPPORTED {
        return Err(UNSUPPORTED.into());
    }
    let staging = tempfile::tempdir_in(runtime)?;
    let archive = staging.path().join(RUNTIME_ARCHIVE);
    download(RUNTIME_ARCHIVE, &archive, RUNTIME_SHA256.trim())?;
    run(Command::new("/usr/bin/tar")
        .args(["--extract", "--no-same-owner", "--file"])
        .arg(&archive)
        .arg("--directory")
        .arg(staging.path()))?;
    fs::remove_file(archive)?;

    run(Command::new("/usr/bin/tar")
        .args(["--extract", "--no-same-owner", "--file"])
        .arg(staging.path().join(PYTHON_ARCHIVE))
        .arg("--directory")
        .arg(runtime))?;
    run(Command::new("/usr/bin/tar")
        .args(["--extract", "--no-same-owner", "--file"])
        .arg(staging.path().join(format!("{UV_ARCHIVE}.tar.gz")))
        .arg("--directory")
        .arg(staging.path())
        .arg(format!("{UV_ARCHIVE}/uv")))?;
    let uv = staging.path().join(UV_ARCHIVE).join("uv");
    let uv_command = || {
        let mut command = Command::new(&uv);
        for (name, _) in std::env::vars_os() {
            if name.to_str().is_some_and(|name| {
                name.starts_with("UV_") || name.starts_with("PYTHON") || name == "VIRTUAL_ENV"
            }) {
                command.env_remove(name);
            }
        }
        command
            .args([
                "--no-config",
                "--offline",
                "--no-python-downloads",
                "--quiet",
            ])
            .env("UV_CACHE_DIR", staging.path().join("cache"))
            .env("UV_PYTHON_INSTALL_DIR", staging.path().join("managed"))
            .env("UV_NO_MODIFY_PATH", "1");
        command
    };

    let env = runtime.join("venv");
    let python = env.join("bin/python");
    run(uv_command()
        .args(["venv", "--no-project", "--python"])
        .arg(runtime.join("python/bin/python3.12"))
        .arg(&env))?;
    let mut requirements = tempfile::NamedTempFile::new_in(staging.path())?;
    requirements.write_all(include_bytes!("kokoro-requirements.txt"))?;
    run(uv_command()
        .args([
            "pip",
            "install",
            "--no-index",
            "--only-binary",
            ":all:",
            "--no-deps",
            "--find-links",
        ])
        .arg(staging.path().join("wheels"))
        .arg("--python")
        .arg(&python)
        .arg("-r")
        .arg(requirements.path()))?;
    run(uv_command().args(["pip", "check", "--python"]).arg(&python))?;
    File::create(runtime.join("venv-ready"))?;
    Ok(python)
}

fn prepare_model(model: &Path, previous: Option<&Path>) -> AppResult<()> {
    fs::create_dir_all(&model)?;
    for (local, digest) in [
        ("config.json", CONFIG_SHA256),
        ("kokoro-v1_0.pth", WEIGHTS_SHA256),
        ("af_heart.pt", VOICE_SHA256),
    ] {
        let destination = model.join(local);
        if let Some(existing) = previous.map(|directory| directory.join(local)) {
            if existing.is_file() && matches_sha256(&existing, digest)? {
                fs::hard_link(&existing, &destination)
                    .or_else(|_| fs::copy(existing, &destination).map(drop))?;
                continue;
            }
        }
        download(local, &destination, digest)?;
    }
    Ok(())
}

fn open_mp3(path: &Path) -> AppResult<Option<File>> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut header = [0; 3];
    if file.metadata()?.len() <= 128 {
        return Ok(None);
    }
    file.read_exact(&mut header)?;
    if &header != b"ID3" && !(header[0] == 0xff && header[1] & 0xe0 == 0xe0) {
        return Ok(None);
    }
    file.rewind()?;
    Ok(Some(file))
}

fn read_mp3(path: &Path) -> AppResult<Option<Vec<u8>>> {
    open_mp3(path)?
        .map(|mut file| {
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            Ok(bytes)
        })
        .transpose()
}

pub struct Cache {
    directory: PathBuf,
}

impl Cache {
    pub fn new(data: &Path) -> Self {
        Self {
            directory: data.join("pronunciation/kokoro-v1-af-heart"),
        }
    }

    fn path(&self, text: &str) -> PathBuf {
        self.directory
            .join(format!("{:x}.mp3", Sha256::digest(text.trim().as_bytes())))
    }

    pub fn contains(&self, text: &str) -> AppResult<bool> {
        Ok(open_mp3(&self.path(text))?.is_some())
    }

    pub fn open(&self, text: &str) -> AppResult<Option<File>> {
        open_mp3(&self.path(text))
    }

    pub fn lock(&self) -> AppResult<File> {
        fs::create_dir_all(&self.directory)?;
        let lock = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(self.directory.join(".generate.lock"))?;
        lock.lock()?;
        Ok(lock)
    }

    fn temporary_mp3(&self) -> AppResult<tempfile::NamedTempFile> {
        Ok(tempfile::NamedTempFile::new_in(&self.directory)?)
    }

    pub fn publish(&self, output: tempfile::NamedTempFile, text: &str) -> AppResult<()> {
        output.as_file().sync_all()?;
        output.persist(self.path(text))?;
        Ok(())
    }
}

fn speech_command(data: &Path) -> AppResult<Command> {
    let installed = resources::installed(data).ok_or(NOT_INSTALLED)?;
    Ok(command(data, &installed.python, &installed.model))
}

fn command(data: &Path, python: &Path, model: &Path) -> Command {
    let mut command = Command::new(python);
    command
        .args(["-I", "-c", include_str!("kokoro.py")])
        .arg(model)
        .env("HF_HOME", data.join("kokoro/huggingface"))
        .env("HF_HUB_OFFLINE", "1")
        .env("TRANSFORMERS_OFFLINE", "1");
    command
}

pub fn mp3(data: &Path, text: &str) -> AppResult<Vec<u8>> {
    let cache = Cache::new(data);
    let path = cache.path(text);
    if let Some(bytes) = read_mp3(&path)? {
        return Ok(bytes);
    }
    if !SUPPORTED {
        return Err(UNSUPPORTED.into());
    }
    let _lock = cache.lock()?;
    if let Some(bytes) = read_mp3(&path)? {
        return Ok(bytes);
    }

    let mut input = tempfile::tempfile()?;
    input.write_all(text.trim().as_bytes())?;
    input.rewind()?;
    let output = cache.temporary_mp3()?;
    run(speech_command(data)?
        .arg(output.path())
        .stdin(Stdio::from(input)))
    .map_err(|error| {
        eprintln!("Kokoro generation failed: {error}");
        GENERATE_ERROR
    })?;
    let bytes = read_mp3(output.path())?.ok_or(GENERATE_ERROR)?;
    cache.publish(output, text)?;
    Ok(bytes)
}

pub struct BatchSpeech {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl BatchSpeech {
    pub fn start(data: &Path) -> AppResult<Self> {
        let mut child = speech_command(data)?
            .arg("--batch")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = child.stdin.take().expect("piped Kokoro input");
        let output = BufReader::new(child.stdout.take().expect("piped Kokoro output"));
        Ok(Self {
            child,
            input,
            output,
        })
    }

    pub fn render(
        &mut self,
        cache: &Cache,
        text: &str,
    ) -> AppResult<Option<tempfile::NamedTempFile>> {
        let output = cache.temporary_mp3()?;
        serde_json::to_writer(
            &mut self.input,
            &serde_json::json!({"text": text.trim(), "destination": output.path()}),
        )?;
        self.input.write_all(b"\n")?;
        let mut response = String::new();
        self.output.read_line(&mut response)?;
        match response.trim_end() {
            "ok" if open_mp3(output.path())?.is_some() => Ok(Some(output)),
            "ok" | "failed" => Ok(None),
            _ => Err(GENERATE_ERROR.into()),
        }
    }
}

impl Drop for BatchSpeech {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
