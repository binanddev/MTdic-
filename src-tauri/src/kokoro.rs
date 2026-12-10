use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

mod gpu;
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
const UNSUPPORTED: &str = "Kokoro chỉ tạo MP3 trên Ubuntu x86-64. Bạn vẫn có thể phát MP3 đã lưu.";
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

const DOWNLOAD_ERROR: &str = "Không tải được tài nguyên. Hãy thử lại.";
const CHECKSUM_ERROR: &str = "Tệp tải về không khớp SHA-256. Hãy thử lại.";

struct Asset<'a> {
    name: &'a str,
    sha256: &'a str,
    bytes: u64,
}

const MODEL_ASSETS: [Asset<'static>; 3] = [
    Asset {
        name: "config.json",
        sha256: CONFIG_SHA256,
        bytes: 2351,
    },
    Asset {
        name: "kokoro-v1_0.pth",
        sha256: WEIGHTS_SHA256,
        bytes: 327_212_226,
    },
    Asset {
        name: "af_heart.pt",
        sha256: VOICE_SHA256,
        bytes: 523_425,
    },
];
const RUNTIME_ASSET: Asset<'static> = Asset {
    name: RUNTIME_ARCHIVE,
    sha256: RUNTIME_SHA256,
    bytes: 399_104_000,
};
const DOWNLOAD_BYTES: u64 =
    MODEL_ASSETS[0].bytes + MODEL_ASSETS[1].bytes + MODEL_ASSETS[2].bytes + RUNTIME_ASSET.bytes;

impl Asset<'_> {
    fn valid(&self, file: &Path) -> AppResult<bool> {
        match file.metadata() {
            Ok(metadata) if metadata.is_file() && metadata.len() == self.bytes => {
                matches_sha256(file, self.sha256.trim())
            }
            Ok(_) => Ok(false),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    fn obtain(&self, directory: &Path, progress: &mut impl FnMut(u64, bool)) -> AppResult<PathBuf> {
        self.obtain_from(&format!("{RESOURCE_URL}/{}", self.name), directory, progress)
    }

    fn obtain_from(
        &self,
        url: &str,
        directory: &Path,
        progress: &mut impl FnMut(u64, bool),
    ) -> AppResult<PathBuf> {
        let destination = directory.join(self.name);
        if self.valid(&destination)? {
            progress(self.bytes, true);
            return Ok(destination);
        }

        let temporary = tempfile::NamedTempFile::new_in(directory)?;
        let mut child = Command::new("/usr/bin/wget")
            .args([
                "--no-config",
                "--no-hsts",
                "--quiet",
                "--timeout=30",
                "--tries=3",
                "-O",
            ])
            .arg(temporary.path())
            .arg(url)
            .stdout(Stdio::null())
            .spawn()?;
        loop {
            if let Some(status) = child.try_wait()? {
                if !status.success() {
                    return Err(DOWNLOAD_ERROR.into());
                }
                break;
            }
            let bytes = temporary
                .as_file()
                .metadata()
                .map_or(0, |entry| entry.len())
                .min(self.bytes);
            progress(bytes, false);
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        if !self.valid(temporary.path())? {
            return Err(CHECKSUM_ERROR.into());
        }
        temporary.persist(&destination)?;
        progress(self.bytes, false);
        Ok(destination)
    }
}

fn matches_sha256(path: &Path, digest: &str) -> AppResult<bool> {
    let mut hasher = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()) == digest)
}

fn prepare_runtime(runtime: &Path, archive: &Path) -> AppResult<PathBuf> {
    if !SUPPORTED {
        return Err(UNSUPPORTED.into());
    }
    let staging = tempfile::tempdir_in(runtime)?;
    run(Command::new("/usr/bin/tar")
        .args(["--extract", "--no-same-owner", "--file"])
        .arg(archive)
        .arg("--directory")
        .arg(staging.path()))?;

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

fn stage_model_asset(
    asset: &Asset<'_>,
    model: &Path,
    previous: Option<&Path>,
    downloads: &Path,
    progress: &mut impl FnMut(u64, bool),
) -> AppResult<()> {
    let source = match previous.map(|directory| directory.join(asset.name)) {
        Some(existing) if asset.valid(&existing)? => {
            progress(asset.bytes, true);
            existing
        }
        _ => asset.obtain(downloads, progress)?,
    };
    let destination = model.join(asset.name);
    fs::hard_link(&source, &destination).or_else(|_| fs::copy(source, destination).map(drop))?;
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

fn speech_command(data: &Path, gpu_site: Option<&Path>) -> AppResult<Command> {
    let installed = resources::installed(data).ok_or(NOT_INSTALLED)?;
    let mut command = command(data, &installed.python, &installed.model);
    if let Some(site) = gpu_site {
        command.env(GPU_SITE_ENV, site);
    }
    Ok(command)
}

const GPU_SITE_ENV: &str = "MTDIC_KOKORO_GPU_SITE";

fn command(data: &Path, python: &Path, model: &Path) -> Command {
    let mut command = Command::new(python);
    command
        .args(["-I", "-c", include_str!("kokoro.py")])
        .arg(model)
        .env_remove(GPU_SITE_ENV)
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
    let mut render = |device: Device, gpu_site: Option<&Path>| -> AppResult<Vec<u8>> {
        input.rewind()?;
        run(speech_command(data, gpu_site)?
            .arg(output.path())
            .arg(device.argument())
            .stdin(Stdio::from(input.try_clone()?)))?;
        read_mp3(output.path())?.ok_or(GENERATE_ERROR.into())
    };
    let accelerated = gpu::site(data).and_then(|site| match render(Device::Gpu, Some(&site)) {
        Ok(bytes) => Some(bytes),
        Err(error) => {
            eprintln!("Kokoro GPU playback fell back to CPU: {error}");
            None
        }
    });
    let bytes = match accelerated {
        Some(bytes) => bytes,
        None => render(Device::Cpu, None).map_err(|error| {
            eprintln!("Kokoro generation failed: {error}");
            if error.to_string() == NOT_INSTALLED {
                NOT_INSTALLED
            } else {
                GENERATE_ERROR
            }
        })?,
    };
    cache.publish(output, text)?;
    Ok(bytes)
}

pub fn gpu_installed(data: &Path) -> bool {
    gpu::site(data).is_some()
}

pub const GPU_UNAVAILABLE: &str = gpu::UNSUPPORTED_GPU;
pub const GPU_NOT_INSTALLED: &str = "Chưa cài gói GPU NVIDIA. Mở Cài đặt → Tài nguyên để cài.";

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    Auto,
    Cpu,
    Gpu,
}

impl Device {
    fn argument(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
        }
    }
}

pub struct BatchSpeech {
    pub device: Device,
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl BatchSpeech {
    pub fn start(data: &Path, requested: Device, threads: usize) -> AppResult<Self> {
        match (requested, gpu::site(data)) {
            (Device::Cpu, _) | (Device::Auto, None) => {
                Self::launch(data, Device::Cpu, threads, None)
            }
            (Device::Gpu, None) => Err(GPU_NOT_INSTALLED.into()),
            (Device::Gpu, Some(site)) => Self::launch(data, Device::Gpu, threads, Some(&site)),
            (Device::Auto, Some(site)) => {
                match Self::launch(data, Device::Gpu, threads, Some(&site)) {
                    Ok(speech) => Ok(speech),
                    Err(error) => {
                        eprintln!("Kokoro batch fell back to CPU: {error}");
                        Self::launch(data, Device::Cpu, threads, None)
                    }
                }
            }
        }
    }

    fn launch(
        data: &Path,
        requested: Device,
        threads: usize,
        gpu_site: Option<&Path>,
    ) -> AppResult<Self> {
        let mut child = speech_command(data, gpu_site)?
            .arg("--batch")
            .arg(requested.argument())
            .arg(threads.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = child.stdin.take().expect("piped Kokoro input");
        let output = BufReader::new(child.stdout.take().expect("piped Kokoro output"));
        let mut speech = Self {
            device: Device::Cpu,
            child,
            input,
            output,
        };
        let mut response = String::new();
        speech.output.read_line(&mut response)?;
        speech.device = match response.trim_end() {
            "ready:cpu" => Device::Cpu,
            "ready:gpu" => Device::Gpu,
            "gpu_unavailable" => return Err(GPU_UNAVAILABLE.into()),
            _ if requested == Device::Gpu => return Err(GPU_UNAVAILABLE.into()),
            _ => return Err(GENERATE_ERROR.into()),
        };
        Ok(speech)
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
            "gpu_failed" => Err(GPU_UNAVAILABLE.into()),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_verified_asset_does_not_download_again() -> AppResult<()> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("config.json");
        fs::write(&file, b"abc")?;
        let asset = Asset {
            name: "config.json",
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            bytes: 3,
        };
        let mut snapshots = Vec::new();
        assert_eq!(
            asset.obtain(directory.path(), &mut |bytes, reused| snapshots
                .push((bytes, reused)))?,
            file
        );
        assert_eq!(snapshots, [(3, true)]);
        fs::write(&file, b"xyz")?;
        assert!(!asset.valid(&file)?);
        Ok(())
    }
}
