use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

use crate::dictionary::AppResult;

const MODEL_URL: &str =
    "https://huggingface.co/hexgrad/Kokoro-82M/resolve/f3ff3571791e39611d31c381e3a41a3af07b4987";
const CONFIG_SHA256: &str = "5abb01e2403b072bf03d04fde160443e209d7a0dad49a423be15196b9b43c17f";
const WEIGHTS_SHA256: &str = "496dba118d1a58f5f3db2efc88dbdc216e0483fc89fe6e47ee1f2c53f18ad1e4";
const VOICE_SHA256: &str = "0ab5709b8ffab19bfd849cd11d98f75b60af7733253ad0d67b12382a102cb4ff";
const UV_ARCHIVE: &str = "uv-x86_64-unknown-linux-gnu";
const UV_URL: &str =
    "https://github.com/astral-sh/uv/releases/download/0.9.28/uv-x86_64-unknown-linux-gnu.tar.gz";
const UV_SHA256: &str = "66ad1822dd9cf96694b95c24f25bc05cff417a65351464da01682a91796d1f2b";
pub const SETUP_ERROR: &str =
    "Không thể thiết lập Kokoro. Kiểm tra kết nối mạng và dung lượng trống rồi thử lại.";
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

fn download(url: &str, destination: &Path, sha256: &str) -> AppResult<()> {
    if destination.is_file() {
        return Ok(());
    }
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
        .arg(url))?;
    let mut hasher = Sha256::new();
    io::copy(&mut temporary.reopen()?, &mut hasher)?;
    if format!("{:x}", hasher.finalize()) != sha256 {
        return Err("SHA-256 does not match the expected download".into());
    }
    temporary.persist(destination)?;
    Ok(())
}

fn prepare_runtime(runtime: &Path) -> AppResult<PathBuf> {
    let env = runtime.join("venv");
    let python = env.join("bin/python");
    let ready = runtime.join("venv-ready");
    if ready.is_file() && python.is_file() {
        return Ok(python);
    }

    if std::env::consts::ARCH != "x86_64" {
        return Err("Kokoro runtime requires Linux x86-64".into());
    }
    let uv = runtime.join("uv");
    if !uv.is_file() {
        let staging = tempfile::tempdir_in(runtime)?;
        let archive = staging.path().join("uv.tar.gz");
        download(UV_URL, &archive, UV_SHA256)?;
        let member = format!("{UV_ARCHIVE}/uv");
        run(Command::new("/usr/bin/tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(staging.path())
            .arg(&member))?;
        fs::rename(staging.path().join(member), &uv)?;
    }

    let uv_command = || {
        let mut command = Command::new(&uv);
        command
            .args(["--no-config", "--quiet"])
            .env("UV_CACHE_DIR", runtime.join("uv-cache"))
            .env("UV_PYTHON_INSTALL_DIR", runtime.join("python"))
            .env("UV_NO_MODIFY_PATH", "1");
        command
    };
    run(uv_command()
        .args([
            "venv",
            "--allow-existing",
            "--managed-python",
            "--python",
            "3.12.12",
        ])
        .arg(&env))?;
    let mut requirements = tempfile::NamedTempFile::new_in(runtime)?;
    requirements.write_all(include_bytes!("kokoro-requirements.txt"))?;
    run(uv_command()
        .args(["pip", "install", "--only-binary", ":all:", "--python"])
        .arg(&python)
        .arg("-r")
        .arg(requirements.path()))?;
    File::create(ready)?;
    Ok(python)
}

fn prepare(data: &Path) -> AppResult<(PathBuf, PathBuf)> {
    let runtime = data.join("kokoro/runtime-v1");
    let model = data.join("kokoro/model-v1");
    fs::create_dir_all(&runtime)?;
    fs::create_dir_all(&model)?;
    let python = prepare_runtime(&runtime)?;
    for (source, local, digest) in [
        ("config.json", "config.json", CONFIG_SHA256),
        ("kokoro-v1_0.pth", "kokoro-v1_0.pth", WEIGHTS_SHA256),
        ("voices/af_heart.pt", "af_heart.pt", VOICE_SHA256),
    ] {
        download(&format!("{MODEL_URL}/{source}"), &model.join(local), digest)?;
    }
    Ok((python, model))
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
    let (python, model) = prepare(data).map_err(|error| {
        eprintln!("Kokoro setup failed: {error}");
        SETUP_ERROR
    })?;
    let mut command = Command::new(python);
    command
        .args(["-I", "-c", include_str!("kokoro.py")])
        .arg(model)
        .env("HF_HOME", data.join("kokoro/huggingface"))
        .env("HF_HUB_OFFLINE", "1");
    Ok(command)
}

pub fn mp3(data: &Path, text: &str) -> AppResult<Vec<u8>> {
    let cache = Cache::new(data);
    let path = cache.path(text);
    if let Some(bytes) = read_mp3(&path)? {
        return Ok(bytes);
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
