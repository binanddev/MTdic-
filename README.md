<p align="center">
  <img src="src-tauri/icons/128x128.png" alt="Biểu tượng MTdic" width="96" height="96">
</p>

# MTdic

**Từ điển Anh–Việt cá nhân chạy offline trên Ubuntu.** MTdic giúp bạn tra từ, ghi lại cách dùng và ôn tập ngay trong cùng một ứng dụng. Từ điển và ghi chú được lưu trên máy, không cần tài khoản.

[**Tải MTdic 0.1.0 cho Ubuntu (amd64)**](https://github.com/binanddev/MTdic-/releases/download/v0.1.0/MTdic_0.1.0_amd64.deb) · [Các bản phát hành](https://github.com/binanddev/MTdic-/releases)

## Cài đặt

Bản cài hiện tại dành cho **Ubuntu 26.04, x86-64 (amd64)**. Sau khi tải tệp `.deb`, mở Terminal tại thư mục chứa tệp và chạy:

```bash
sudo apt install ./MTdic_0.1.0_amd64.deb
```

APT có thể tải thêm thư viện hệ thống trong lúc cài. Sau đó, mở **MTdic** từ menu ứng dụng. Lần đầu mở, app có 12 mục từ mẫu để bạn thử tra cứu.

## Bắt đầu sử dụng

| Việc bạn muốn làm | Thao tác trong MTdic |
| --- | --- |
| Tra từ hoặc tìm theo nghĩa tiếng Việt | Nhập `prove` hoặc `chung minh` vào ô tìm kiếm. Có thể chọn trường tìm kiếm như nghĩa, IPA, câu ví dụ hoặc ghi chú. |
| Nghe cách phát âm | Bấm nút loa cạnh mục từ hoặc câu ví dụ. MTdic dùng eSpeak NG để đọc offline và ưu tiên MP3 cục bộ nếu mục từ có tệp đính kèm. |
| Thêm từ hoặc cụm từ | Chọn **Thêm từ** và nhập mặt chữ. Bạn có thể bổ sung loại từ, IPA, nghĩa và ví dụ sau. Các mục cùng mặt chữ nhưng khác loại từ có thẻ riêng. |
| Liên kết một gia đình từ | Mở mục từ và chọn **Thêm liên kết**. Gõ trực tiếp một mục mới hoặc chọn mục đã có. Bấm **Xem** ở một hàng để mở thẻ của mục đó. |
| Viết ghi chú | Gõ trực tiếp trong phần **Ghi chú**. Nội dung tự lưu. Ở cửa sổ hẹp, ghi chú nằm phía dưới. Khi cửa sổ đủ rộng, ghi chú nằm bên cạnh mục từ. |
| Ôn từ đã tra | Mở **Học từ → Gợi ý 10 từ**. Mỗi lượt có tối đa 10 từ, ưu tiên từ đã được tra nhiều. Một từ được gợi ý lại sau 14 ngày nếu bạn vẫn bật gợi ý cho từ đó. |

Tìm kiếm hỗ trợ tiếng Việt không dấu, lỗi gõ nhẹ và các mục có liên quan. Để tìm một mục bằng từ đồng nghĩa hoặc cách diễn đạt khác do bạn chọn, thêm chúng vào trường **Từ khóa liên quan**.

### Soạn ghi chú nhanh

| Phím hoặc lệnh | Cách dùng |
| --- | --- |
| `/` | Mở menu chèn tiêu đề, danh sách, checklist, bảng, trích dẫn, đường phân cách hoặc khối mã. Dùng phím mũi tên và Enter để chọn. |
| `Ctrl+B`, `Ctrl+I`, `Ctrl+U` | Bôi đậm, in nghiêng hoặc gạch chân. |
| `Tab` trong bảng | Chuyển sang ô kế tiếp. Ở ô cuối bảng, `Tab` thêm một hàng. |
| `Ctrl+Enter` trong khối mã | Rời khối mã để tiếp tục viết ghi chú. |

## Nhập từ hàng loạt

Mở **Dữ liệu → Nhập từ**, chọn **JSON** hoặc **Văn bản**, rồi dán nội dung hoặc chọn tệp. Bấm **Xem trước** để kiểm tra số mục mới và các mục đã có.

<details>
<summary>Mẫu văn bản</summary>

```text
prove | v | /pruːv/ | chứng minh, chứng tỏ | prove-family
> Can you prove it? | Bạn có thể chứng minh điều đó không?
proof | n | /pruːf/ | bằng chứng | prove-family
```

Thứ tự trường là mặt chữ, loại từ, IPA, nghĩa, tên nhóm và từ khóa. Dùng `|` để ngăn trường và chỉ cần điền mặt chữ. Dòng bắt đầu bằng `>` là ví dụ của mục ngay phía trên. Dòng bắt đầu bằng `#` là chú thích trong tệp nhập.

</details>

<details>
<summary>Mẫu JSON</summary>

```json
{
  "version": "1.0",
  "words": [
    {
      "word": "prove",
      "pos": "v",
      "ipa": "/pruːv/",
      "meaning": "chứng minh, chứng tỏ",
      "family_group": "prove-family",
      "examples": [
        {
          "sentence": "Can you prove it?",
          "translation": "Bạn có thể chứng minh điều đó không?"
        }
      ]
    },
    {
      "word": "proof",
      "pos": "n",
      "meaning": "bằng chứng",
      "family_group": "prove-family"
    }
  ]
}
```

Thêm `keywords` nếu muốn tra bằng từ khóa liên quan. Nếu chọn thư mục âm thanh khi nhập, app tìm `từ-loại_từ.mp3` trước rồi thử `từ.mp3`. Trường `audio_file` cho phép chỉ định tên tệp MP3. Tệp được lưu trong SQLite và có giới hạn 12 MiB mỗi tệp.

</details>

Khi trùng cặp từ và loại từ, **Bỏ qua** giữ dữ liệu cũ, **Ghi đè** thay nội dung theo tệp nhập, còn **Gộp** thêm ví dụ chưa có và gán nhóm cho mục chưa có nhóm.

## Sao lưu và khôi phục

- **Sao lưu.** Chọn **Dữ liệu → Sao lưu JSON**. Bản sao gồm từ điển, gia đình từ, ghi chú, lượt tra, lịch sử gợi ý còn hiệu lực và các tệp MP3 đã lưu.
- **Khôi phục.** Chọn **Dữ liệu → Nhập từ → JSON** và mở tệp sao lưu.
- **Xóa toàn bộ.** Chọn **Dữ liệu → Xóa toàn bộ từ điển** và nhập `XÓA` để xác nhận. MTdic chỉ xóa dữ liệu sau khi ghi thành công bản sao vào thư mục Tải xuống hoặc thư mục `backups` của app. App hiển thị đường dẫn bản sao khi hoàn tất.

Vị trí SQLite mặc định là `~/.local/share/vn.mtdic.desktop/dictionary.sqlite3`. Nếu bạn đặt `XDG_DATA_HOME`, MTdic dùng thư mục tương ứng trong đó.

## Phát triển từ mã nguồn

MTdic dùng Tauri 2 cho cửa sổ desktop, Rust cho logic ứng dụng, Rust/WebAssembly cho giao diện và SQLite cho dữ liệu. Cài Rust 1.96 trở lên, Tauri CLI 2, Trunk, `libsqlite3-dev`, eSpeak NG và [các thư viện hệ thống Tauri yêu cầu trên Ubuntu](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/binanddev/MTdic-.git
cd MTdic-
rustup target add wasm32-unknown-unknown
cargo tauri dev
```

Chạy `cargo tauri build --bundles deb` để tạo gói cài tại `src-tauri/target/release/bundle/deb/`.
