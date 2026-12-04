# MTdic

Từ điển Anh–Việt cá nhân cho Ubuntu. Tauri 2 mở cửa sổ desktop, Rust xử lý dữ liệu và Rust/WebAssembly chạy giao diện. MTdic dùng WebKitGTK của Ubuntu và không cần tài khoản hay máy chủ.

## Cài đặt trên Ubuntu

Tải tệp `.deb` từ [GitHub Releases](https://github.com/binanddev/MTdic-/releases/latest). Bản cài được build cho Ubuntu 26.04 trên máy x86-64 (`amd64`). Mở Terminal ở thư mục chứa tệp đã tải và chạy lệnh sau.

```bash
sudo apt install ./MTdic_0.1.0_amd64.deb
```

Sau khi cài, mở **MTdic** từ menu ứng dụng. APT sẽ cài các thư viện hệ thống cần thiết nếu máy chưa có. MTdic hoạt động offline sau khi cài.

## Dữ liệu và âm thanh

SQLite tự tạo cơ sở dữ liệu và 12 mục từ mẫu ở lần mở đầu tiên. Đường dẫn mặc định là `~/.local/share/vn.mtdic.desktop/dictionary.sqlite3` hoặc thư mục tương ứng trong `$XDG_DATA_HOME`. Mỗi cặp từ và loại từ có thẻ riêng. Để tạo một mục, chỉ cần nhập từ hoặc cụm từ. Trong phần **Gia đình từ**, bạn có thể gõ trực tiếp mục mới hoặc chọn một từ đang có để gộp hai nhóm.

Ô tìm kiếm tra theo mặt chữ, nghĩa, từ khóa liên quan, IPA, loại từ và cả câu ví dụ lẫn bản dịch. Tìm kiếm chạy offline, hỗ trợ tiếng Việt không dấu, lỗi gõ nhẹ và gợi ý các mục cùng gia đình hoặc dùng chung một cụm nghĩa. Bạn có thể thêm từ đồng nghĩa hoặc cách diễn đạt thay thế vào ô **Từ khóa liên quan**.

eSpeak NG đọc từ và câu ví dụ bằng giọng Anh offline. Nếu nhập kèm thư mục MP3, MTdic ghép theo `từ-loại_từ.mp3` trước rồi thử `từ.mp3`. Trong JSON có thể chỉ rõ tên file bằng `audio_file`. MTdic sao chép MP3 đã ghép vào SQLite, tối đa 12 MiB mỗi tệp. Bản sao lưu JSON gồm nội dung từ điển, liên kết gia đình từ và những MP3 đã lưu.

## Ghi chú và học từ

- Viết trực tiếp trong **Ghi chú** của mục từ. Ghi chú tự lưu. Ở cửa sổ rộng, trình soạn thảo nằm cạnh mục từ. Ở cửa sổ hẹp, phần này nằm phía dưới.
- Gõ `/` để chèn tiêu đề cấp 1–3, danh sách, checklist, trích dẫn, bảng, đường phân cách hoặc khối mã. Có thể dùng phím mũi tên và Enter để chọn lệnh. Dùng `Ctrl+B`, `Ctrl+I` hoặc `Ctrl+U` để định dạng chữ. Trong bảng, `Tab` chuyển ô và thêm hàng khi đang ở ô cuối. Dùng `Ctrl+Enter` để rời khối mã.
- **Lượt tra** tăng khi mở một mục từ từ kết quả tìm kiếm. **Học từ** gợi ý tối đa 10 mục mỗi lượt, ưu tiên từ được tra nhiều. Lịch sử gợi ý hiển thị trong 14 ngày. Một từ đã gợi ý chỉ đủ điều kiện trở lại sau 14 ngày. Bạn có thể tắt hoặc bật lại gợi ý cho từng từ.
- **Dữ liệu → Xóa toàn bộ từ điển** yêu cầu nhập `XÓA` để xác nhận. App ghi bản sao JSON vào thư mục Tải xuống trước khi xóa. Nếu thư mục Tải xuống không có sẵn, app dùng thư mục `backups` trong vùng dữ liệu MTdic. Khi báo hoàn tất, app hiển thị đường dẫn của file. Bản sao giữ cả ghi chú, lượt tra và lịch sử gợi ý còn hiệu lực. Dùng **Dữ liệu → Nhập từ → JSON** để khôi phục. Xóa riêng một mục từ không xóa mục từ khác trong cùng gia đình.

## Nhập hàng loạt

Dán nội dung hoặc chọn tệp. Xem trước để kiểm tra số từ mới và số cặp từ–loại từ đã có trước khi nhập.

- **JSON** dùng cấu trúc `{"version":"1.0","words":[...]}`. Mỗi mục cần `word` và có thể thêm `pos`, `ipa`, `meaning`, `keywords`, `family_group` cùng mảng `examples` với `sentence` và `translation`.
- **Văn bản** dùng một dòng cho mỗi mục theo thứ tự từ, loại từ, IPA, nghĩa, nhóm, từ khóa. Dùng `|` để ngăn các trường và chỉ cần điền mặt chữ. Dòng bắt đầu bằng `>` thuộc mục từ ngay phía trên. Dòng bắt đầu bằng `#` là ghi chú.

```text
prove | v | /pruːv/ | chứng minh, chứng tỏ | prove-family
> Can you prove it? | Bạn có thể chứng minh điều đó không?
proof | n | /pruːf/ | bằng chứng | prove-family
```

**Bỏ qua** giữ nguyên mục từ cũ. **Ghi đè** thay IPA, nghĩa và danh sách câu ví dụ. **Gộp** giữ nội dung cũ, thêm câu chưa trùng và gán nhóm cho từ cũ chưa có nhóm.

## Phát triển trên Ubuntu

Để phát triển từ mã nguồn, cài các gói phát triển theo [hướng dẫn Tauri cho Ubuntu](https://v2.tauri.app/start/prerequisites/) cùng `libsqlite3-dev`, eSpeak NG, Rust 1.96 trở lên với đích `wasm32-unknown-unknown`, Tauri CLI 2 và Trunk.

Chạy `cargo tauri dev` tại gốc dự án. Nếu dùng bộ công cụ cục bộ đã có trong `.tooling` ở máy phát triển, nạp môi trường như sau.

```bash
export CARGO_HOME="$PWD/.tooling/cargo"
export RUSTUP_HOME="$PWD/.tooling/rustup"
export PATH="$CARGO_HOME/bin:$PWD/.tooling/bin:$PATH"
cargo tauri dev
```

Lần mở đầu tiên cần đợi biên dịch bản phát triển. Nhấn `Ctrl+C` trong terminal để dừng. Công cụ phát triển cần Rust có đích `wasm32-unknown-unknown`, Tauri CLI, Trunk, SQLite và WebKitGTK bản phát triển. Gói Ubuntu hướng đến các thư viện runtime của Ubuntu, SQLite, eSpeak NG và bộ giải mã GStreamer.
