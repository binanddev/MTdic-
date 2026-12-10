# Gói GPU NVIDIA cho Kokoro

Gói tùy chọn này dùng PyTorch 2.9.1 CUDA 12.6 trên Linux x86-64, với Python 3.12 của MTdic. Nó tận dụng trình điều khiển NVIDIA đã cài trên máy và chỉ thêm thư viện trong thư mục dữ liệu riêng của Kokoro. Bộ wheel tải về chiếm khoảng 3,3 GiB và bản cài chiếm khoảng 5,7 GiB. Trong lúc cài cần khoảng 9 GiB trống ở ổ đĩa chứa dữ liệu Kokoro.

## Cài trên Ubuntu x86-64

1. Mở **Cài đặt → Tài nguyên → Quản lý Kokoro**. Nếu chưa có Kokoro, chọn **Tải** trong mục Kokoro-82M trước.
2. Trong mục **GPU NVIDIA · CUDA 12.6**, chọn **Tải GPU** để tải wheel đã ghim từ máy chủ chính thức của PyTorch và PyPI. Nếu đã có đầy đủ tệp `.whl`, chọn **Cài GPU từ thư mục**. MTdic kiểm tra SHA-256, cài ngoại tuyến và tạo thử một MP3 bằng GPU trước khi kích hoạt.
3. Trong **Quản lý dữ liệu → Tạo âm thanh hàng loạt**, thử **GPU** và kiểm tra trạng thái **Thiết bị: GPU**. **Tự động** thử GPU trước rồi chuyển sang CPU khi cần. **Gỡ GPU** gỡ riêng CUDA và giữ Kokoro CPU cùng các tệp MP3 đã lưu.

## Chuẩn bị tệp để cài ngoại tuyến

Chạy `python3 scripts/build_kokoro_cuda.py` từ kho MTdic để tải và xác minh wheel. Chọn `src-tauri/target/kokoro-gpu/release/` khi dùng **Cài GPU từ thư mục**. Script đối chiếu URL, kích thước và SHA-256 với danh mục trong ứng dụng. Khi cập nhật danh mục tài nguyên, dùng `--write-manifest` để đồng bộ danh mục trong ứng dụng. [Nguồn và điều khoản của các thư viện CUDA](kokoro-cuda-notice.md)
