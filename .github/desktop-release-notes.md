## Tiếng Việt

**MTdic** là từ điển Anh–Việt cá nhân do **bindev** phát triển. Tra từ, ghi chú, tạo danh sách từ vựng và ôn tập với dữ liệu lưu trên máy. Bạn có thể sao lưu từ điển cùng MP3 trong một tệp ZIP.

### Điểm mới trong v0.4.0

- **Tạo MP3 hàng loạt có bước xem trước.** MTdic đếm các tệp còn thiếu trước khi bắt đầu, lưu từng MP3 sau khi tạo xong và tiếp tục với các mục còn thiếu khi chạy lại.
- **Chọn thiết bị và giới hạn RAM.** Trên Ubuntu x86-64, chọn **Tự động**, **CPU** hoặc **GPU**. Chế độ CPU chạy song song theo giới hạn RAM 4, 6, 8 hoặc 12 GiB đã chọn và tài nguyên khả dụng.
- **Tăng tốc Kokoro bằng NVIDIA CUDA 12.6.** Trong **Cài đặt → Tài nguyên**, cài Kokoro rồi chọn **Tải GPU** hoặc cài từ thư mục wheel. Tải GPU cần Internet, trình điều khiển NVIDIA hoạt động và khoảng 9 GiB trống trong lúc cài. MTdic xác minh các tệp tải về và tạo thử MP3 trước khi kích hoạt.
- **Bộ cài cho ba nền tảng.** Windows và macOS phát MP3 đã lưu hoặc nhập từ ZIP. Tạo MP3 bằng Kokoro hiện có trên Ubuntu x86-64.

### Cài đặt

- **Ubuntu 26.04 amd64.** Tải `MTdic_0.4.0_amd64.deb` rồi mở bằng trình cài gói hoặc chạy lệnh bên dưới từ thư mục tải xuống.
- **Windows x64.** Mở `MTdic_0.4.0_x64-setup.exe`. Bộ cài chưa ký nên Windows có thể hiển thị SmartScreen. Nếu thiếu WebView2, trình cài cần Internet.
- **Mac dùng chip Apple.** Mở `MTdic_0.4.0_aarch64.dmg` rồi kéo MTdic vào **Applications**. Nếu macOS yêu cầu xác nhận, vào **System Settings → Privacy & Security** sau khi thử mở MTdic.

## English

**MTdic** is a personal English–Vietnamese dictionary created by **bindev**. Look up words, take notes, build vocabulary lists, and review with data stored on your device. Back up your dictionary and saved MP3s in one ZIP file.

### What's new in v0.4.0

- **Preview batch MP3 generation.** MTdic counts missing clips before you start, saves each completed MP3, and picks up remaining clips when you run the batch again.
- **Choose a device and RAM limit.** On Ubuntu x86-64, select **Auto**, **CPU**, or **GPU**. CPU mode runs workers in parallel within the selected 4, 6, 8, or 12 GiB limit and the available resources.
- **Accelerate Kokoro with NVIDIA CUDA 12.6.** Install Kokoro under **Settings → Resources**, then download the optional GPU resources or install from a wheel folder. The download needs internet access, a working NVIDIA driver, and about 9 GiB of free disk space during installation. MTdic verifies downloads and generates a test MP3 before enabling GPU support.
- **Installers for three platforms.** Windows and macOS can play saved MP3s and audio restored from ZIP. Kokoro MP3 generation is available on Ubuntu x86-64.

### Installation

- **Ubuntu 26.04 amd64.** Download `MTdic_0.4.0_amd64.deb` and open it in a package installer or run the command below from your download folder.
- **Windows x64.** Run `MTdic_0.4.0_x64-setup.exe`. The unsigned installer may trigger SmartScreen. Setting up WebView2 requires internet access if it is missing.
- **Mac with Apple silicon.** Open `MTdic_0.4.0_aarch64.dmg` and drag MTdic into **Applications**. If macOS asks for confirmation, try opening MTdic, then go to **System Settings → Privacy & Security**.

```bash
sudo apt install ./MTdic_0.4.0_amd64.deb
```

[Hướng dẫn Windows và macOS / Windows and macOS guide](https://github.com/binanddev/MTdic-/blob/v0.4.0/docs/windows-macos.md) · [Hướng dẫn CUDA / CUDA guide](https://github.com/binanddev/MTdic-/blob/v0.4.0/docs/kokoro-cuda.md)
