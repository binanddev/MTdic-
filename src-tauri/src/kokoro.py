"""Render local Kokoro-82M audio as MP3 using the installed CPU runtime."""

from contextlib import redirect_stdout
import json
from pathlib import Path
import subprocess
import sys

import torch
from kokoro import KModel, KPipeline


class Speech:
    def __init__(self, model_dir):
        repo = "hexgrad/Kokoro-82M"
        torch.set_num_threads(2)
        torch.set_num_interop_threads(1)
        model = KModel(
            repo_id=repo,
            config=str(model_dir / "config.json"),
            model=str(model_dir / "kokoro-v1_0.pth"),
        ).eval()
        self.pipeline = KPipeline(lang_code="a", repo_id=repo, model=model, device="cpu")
        self.voice = torch.load(model_dir / "af_heart.pt", map_location="cpu", weights_only=True)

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
                    pcm.write(first.numpy().astype("<f4", copy=False).tobytes())
                    for chunk in chunks:
                        pcm.write(chunk.numpy().astype("<f4", copy=False).tobytes())
                if encoder.wait() != 0:
                    raise RuntimeError("FFmpeg could not encode MP3")


def batch(model_dir):
    protocol = sys.stdout
    with redirect_stdout(sys.stderr):
        speech = Speech(model_dir)
        for line in sys.stdin.buffer:
            task = json.loads(line)
            try:
                speech.render(task["text"], task["destination"])
            except Exception as error:
                print(f"Kokoro generation failed: {type(error).__name__}", file=sys.stderr)
                print("failed", file=protocol, flush=True)
            else:
                print("ok", file=protocol, flush=True)


if __name__ == "__main__":
    model_dir = Path(sys.argv[1])
    if sys.argv[2] == "--batch":
        batch(model_dir)
    else:
        Speech(model_dir).render(sys.stdin.buffer.read().decode("utf-8"), sys.argv[2])
