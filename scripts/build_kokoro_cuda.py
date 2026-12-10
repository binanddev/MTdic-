#!/usr/bin/env python3
"""Build the optional MTdic CUDA resources from pinned upstream wheels."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import shutil
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
LOCK = ROOT / "scripts/kokoro-cuda-wheels.json"
MANIFEST = ROOT / "src-tauri/src/kokoro/cuda-assets.json"
NOTICE = ROOT / "docs/kokoro-cuda-notice.md"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def fetch_wheel(wheel, directory):
    path = directory / wheel["name"]
    if not path.is_file():
        temporary = path.with_suffix(".part")
        request = Request(wheel["url"], headers={"User-Agent": "MTdic CUDA packaging/1"})
        try:
            with urlopen(request, timeout=90) as response, temporary.open("wb") as output:
                shutil.copyfileobj(response, output, 1024 * 1024)
            if temporary.stat().st_size != wheel["bytes"] or digest(temporary) != wheel["sha256"]:
                raise ValueError(f"Invalid wheel: {wheel['name']}")
            temporary.replace(path)
        finally:
            temporary.unlink(missing_ok=True)
    elif path.stat().st_size != wheel["bytes"] or digest(path) != wheel["sha256"]:
        raise ValueError(f"Invalid cached wheel: {path}")
    return path


def build(wheels, directory, output):
    directory.mkdir(parents=True, exist_ok=True)
    output.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(max_workers=6) as pool:
        files = list(pool.map(lambda wheel: fetch_wheel(wheel, directory), wheels))
    for path in files:
        destination = output / path.name
        if not destination.is_file() or not destination.samefile(path):
            temporary = destination.with_suffix(".part")
            try:
                try:
                    os.link(path, temporary)
                except OSError:
                    shutil.copyfile(path, temporary)
                temporary.replace(destination)
            finally:
                temporary.unlink(missing_ok=True)
    manifests = [{key: wheel[key] for key in ("name", "url", "sha256", "bytes")} for wheel in wheels]
    shutil.copyfile(NOTICE, output / "KOKORO-CUDA-NOTICE.md")
    shutil.copyfile(LOCK, output / LOCK.name)
    (output / "KOKORO-CUDA-SHA256SUMS").write_text(
        "".join(f"{wheel['sha256']}  {wheel['name']}\n" for wheel in manifests),
        encoding="ascii",
    )
    return manifests


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    base = ROOT / "src-tauri/target/kokoro-gpu"
    parser.add_argument("--wheels", type=Path, default=base / "wheels")
    parser.add_argument("--output", type=Path, default=base / "release")
    parser.add_argument("--write-manifest", action="store_true", help="Record a new resource digest in the app")
    args = parser.parse_args()
    manifests = build(json.loads(LOCK.read_text()), args.wheels, args.output)
    if args.write_manifest:
        MANIFEST.write_text(json.dumps(manifests, indent=2) + "\n", encoding="ascii")
    elif json.loads(MANIFEST.read_text()) != manifests:
        raise SystemExit("Built assets do not match the app manifest.")
    print(args.output)
    for part in manifests:
        print(part["name"], part["bytes"], part["sha256"])


if __name__ == "__main__":
    main()
