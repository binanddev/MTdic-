# MTdic CUDA 12.6 resource notices

These files are an optional acceleration component for MTdic on Linux x86-64. MTdic installs the files in its private Kokoro data directory and uses them only for its GPU inference. The package assumes a compatible NVIDIA driver is installed on the system.

- PyTorch 2.9.1 CUDA 12.6 is from the [official PyTorch distribution](https://download.pytorch.org/whl/cu126/torch/) ([source](https://github.com/pytorch/pytorch/tree/v2.9.1)). Its original license and notices are included in the wheel.
- Triton 3.5.1 is from the [official Triton distribution on PyPI](https://pypi.org/project/triton/3.5.1/) ([source](https://github.com/triton-lang/triton/tree/v3.5.1)). The wheel retains its license and third-party notices.
- NVIDIA libraries are the original wheels named and versioned in `kokoro-cuda-wheels.json`. They are subject to their respective NVIDIA terms. See the [CUDA 12.6 EULA and redistribution list](https://docs.nvidia.com/cuda/archive/12.6.3/eula/index.html) and the [cuDNN 9.10.2 license](https://docs.nvidia.com/deeplearning/cudnn/backend/v9.10.2/reference/software-license-agreement.html). Software and notices inside the wheels are unmodified.

The wheel lock records upstream URLs and SHA-256 digests. The optional component should accompany MTdic. Review the applicable NVIDIA distribution terms for the intended release.
