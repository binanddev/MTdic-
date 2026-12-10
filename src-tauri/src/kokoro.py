"""Render local Kokoro-82M audio as MP3 using the installed runtime."""

from contextlib import redirect_stdout
import json
import os
from pathlib import Path
import subprocess
import sys

gpu_site = os.environ.get("MTDIC_KOKORO_GPU_SITE")
if gpu_site:
    sys.path.insert(0, gpu_site)

import torch
from kokoro import KModel, KPipeline


class Speech:
    def __init__(self, model_dir, device):
        repo = "hexgrad/Kokoro-82M"
        model = KModel(
            repo_id=repo,
            config=str(model_dir / "config.json"),
            model=str(model_dir / "kokoro-v1_0.pth"),
        ).to(device).eval()
        self.device = device
        self.pipeline = KPipeline(lang_code="a", repo_id=repo, model=model, device=device)
        self.voice = torch.load(model_dir / "af_heart.pt", map_location="cpu", weights_only=True)

    def probe(self):
        with torch.inference_mode():
            sample = next(self.pipeline("Hello.", voice=self.voice))
            if sample.audio is None or sample.audio.numel() == 0:
                raise RuntimeError("Kokoro returned no GPU audio")
            torch.cuda.synchronize()

    def render(self, text, destination):
        with torch.inference_mode():
            chunks = (
                result.audio for result in self.pipeline(text, voice=self.voice)
                if result.audio is not None and result.audio.numel() > 0
            )
            first = next(chunks, None)
            if first is None:
                raise ValueError("Kokoro returned no audio")
            with subprocess.Popen(
                [
                    "/usr/bin/ffmpeg", "-nostdin", "-hide_banner", "-loglevel", "error", "-y",
                    "-f", "f32le", "-ar", "24000", "-ac", "1", "-i", "pipe:0",
                    "-c:a", "libmp3lame", "-b:a", "64k", "-f", "mp3", destination,
                ],
                stdin=subprocess.PIPE,
            ) as encoder:
                with encoder.stdin as pcm:
                    pcm.write(first.cpu().numpy().astype("<f4", copy=False).tobytes())
                    for chunk in chunks:
                        pcm.write(chunk.cpu().numpy().astype("<f4", copy=False).tobytes())
                if encoder.wait() != 0:
                    raise RuntimeError("FFmpeg could not encode MP3")


class GpuUnavailable(RuntimeError):
    pass


def load_speech(model_dir, preference, threads, probe=False):
    torch.set_num_threads(threads)
    torch.set_num_interop_threads(1)
    if preference != "cpu" and torch.cuda.is_available():
        try:
            speech = Speech(model_dir, "cuda")
            if probe:
                speech.probe()
            return speech
        except RuntimeError as error:
            print(f"Kokoro GPU initialization failed: {error}", file=sys.stderr)
    if preference == "gpu":
        raise GpuUnavailable()
    return Speech(model_dir, "cpu")


def batch(model_dir, preference, threads):
    protocol = sys.stdout
    with redirect_stdout(sys.stderr):
        try:
            speech = load_speech(model_dir, preference, threads, probe=True)
        except GpuUnavailable:
            print("gpu_unavailable", file=protocol, flush=True)
            return
        device = "gpu" if speech.device == "cuda" else "cpu"
        print(f"ready:{device}", file=protocol, flush=True)
        for line in sys.stdin.buffer:
            task = json.loads(line)
            try:
                speech.render(task["text"], task["destination"])
            except Exception as error:
                print(f"Kokoro generation failed: {type(error).__name__}", file=sys.stderr)
                cuda_error = isinstance(error, torch.cuda.OutOfMemoryError) or any(
                    marker in str(error) for marker in ("CUDA error", "CUDNN_STATUS", "CUBLAS_STATUS", "cuFFT")
                )
                print("gpu_failed" if device == "gpu" and cuda_error else "failed", file=protocol, flush=True)
            else:
                print("ok", file=protocol, flush=True)


if __name__ == "__main__":
    model_dir = Path(sys.argv[1])
    if sys.argv[2] == "--batch":
        batch(model_dir, sys.argv[3], int(sys.argv[4]))
    else:
        preference = sys.argv[3] if len(sys.argv) > 3 else "auto"
        speech = load_speech(model_dir, preference, 2)
        speech.render(sys.stdin.buffer.read().decode("utf-8"), sys.argv[2])
