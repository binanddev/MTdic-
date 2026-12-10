use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde::Deserialize;

use super::{run, Asset};
use crate::dictionary::AppResult;

const DIRECTORY: &str = "gpu-cu126-v1";
pub const INVALID_PACKAGE: &str = "Gói CUDA cục bộ thiếu tệp hoặc sai mã SHA-256.";
pub const UNSUPPORTED_GPU: &str = "Không tạo được MP3 trên GPU. Hãy kiểm tra GPU NVIDIA tương thích, trình điều khiển và bộ nhớ GPU.";
pub const NVIDIA_REQUIRED: &str = "Cần GPU NVIDIA và trình điều khiển hoạt động để cài gói CUDA.";
pub const GPU_INSTALL_ERROR: &str =
    "Không thể cài gói CUDA. Hãy kiểm tra dung lượng đĩa và thử lại.";

#[derive(Deserialize)]
pub(super) struct PackagePart {
    name: String,
    url: String,
    sha256: String,
    bytes: u64,
}

pub(super) fn parts() -> AppResult<Vec<PackagePart>> {
    let parts: Vec<_> = serde_json::from_str(include_str!("cuda-assets.json"))?;
    if parts.is_empty() {
        return Err(INVALID_PACKAGE.into());
    }
    Ok(parts)
}

impl PackagePart {
    pub(super) fn asset(&self) -> Asset<'_> {
        Asset {
            name: &self.name,
            sha256: &self.sha256,
            bytes: self.bytes,
        }
    }
}

pub(super) fn nvidia_detected() -> bool {
    Path::new("/dev/nvidiactl").exists()
}

pub(super) fn directory(data: &Path) -> PathBuf {
    data.join("kokoro").join(DIRECTORY)
}

pub(super) fn site(data: &Path) -> Option<PathBuf> {
    let directory = directory(data);
    let site = directory.join("site");
    (directory.join("ready").is_file() && site.join("torch/__init__.py").is_file()).then_some(site)
}

pub(super) fn stage_wheels(
    parts: &[PackagePart],
    source: &Path,
    staging: &Path,
    progress: &mut impl FnMut(u64, bool),
    local: bool,
) -> AppResult<()> {
    fs::create_dir(staging)?;
    let mut copied = 0;
    for part in parts {
        let asset = part.asset();
        let destination = staging.join(asset.name);
        if local {
            let path = source.join(asset.name);
            if !path
                .metadata()
                .is_ok_and(|file| file.is_file() && file.len() == asset.bytes)
            {
                return Err(INVALID_PACKAGE.into());
            }
            fs::copy(path, &destination)?;
            if !asset.valid(&destination)? {
                return Err(INVALID_PACKAGE.into());
            }
            progress(copied + asset.bytes, true);
        } else {
            let verified =
                asset.obtain_from(&part.url, source, &mut |bytes, existing| {
                    progress(copied + bytes, existing);
                })?;
            fs::hard_link(&verified, &destination)
                .or_else(|_| fs::copy(verified, destination).map(drop))?;
        }
        copied += asset.bytes;
    }
    Ok(())
}

pub(super) fn install_wheels(python: &Path, wheels: &Path, site: &Path) -> AppResult<()> {
    let mut files = fs::read_dir(wheels)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    files.retain(|path| path.extension().is_some_and(|extension| extension == "whl"));
    files.sort();
    if files.is_empty() {
        return Err(INVALID_PACKAGE.into());
    }

    let temporary = tempfile::tempdir_in(site.parent().ok_or(INVALID_PACKAGE)?)?;
    // The private uv virtual environment has no pip. Invoke its private base interpreter.
    let installer = "import subprocess,sys; sys.exit(subprocess.call([sys._base_executable, '-I', '-m', 'pip', *sys.argv[1:]]))";
    run(Command::new(python)
        .args([
            "-I",
            "-c",
            installer,
            "--isolated",
            "--disable-pip-version-check",
            "--no-cache-dir",
            "install",
            "--no-index",
            "--no-deps",
            "--no-compile",
            "--target",
        ])
        .arg(site)
        .args(files)
        .env("TMPDIR", temporary.path())
        .env("PIP_CONFIG_FILE", "/dev/null"))
}
