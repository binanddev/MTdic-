<p align="center">
  <img src="src-tauri/icons/128x128.png" alt="Biểu tượng MTdic" width="96" height="96">
</p>

# MTdic

**Từ điển Anh–Việt cá nhân chạy offline trên Ubuntu.** MTdic giúp bạn tra từ, ghi lại cách dùng và ôn tập ngay trong cùng một ứng dụng. Từ điển và ghi chú được lưu trên máy, không cần tài khoản.

**Phát triển bởi bindev · Created by bindev**

[Tải MTdic / Download MTdic](https://github.com/binanddev/MTdic-/releases/latest)

## About MTdic

MTdic is a personal English–Vietnamese dictionary for Ubuntu 26.04 (64-bit). Look up vocabulary by word, meaning, IPA, example, or note. Organize entries into word lists and word families, write notes, and review frequently searched words. Dictionary data stays on your device. In **Settings**, you can change the interface language, choose one of four text sizes, and select a light, dark, or system theme.

Select a speaker next to a word or example to hear it. The first Kokoro pronunciation requires an internet connection to download the pretrained Kokoro-82M v1.0 weights and its private Python runtime. MTdic generates speech on your computer and saves each MP3 for offline playback. Existing attached MP3s play first. [Kokoro-82M model card](https://huggingface.co/hexgrad/Kokoro-82M)

## Installation · Cài đặt

**English.** Download `MTdic_0.2.0_amd64.deb` from GitHub Releases for **Ubuntu 26.04, x86-64 (amd64)**. Open the file in Ubuntu's package installer or run the command below from the download folder. APT may download required system libraries. After installation, open **MTdic** from the applications menu. The app includes 12 sample entries to get you started.

**Tiếng Việt.** Tải `MTdic_0.2.0_amd64.deb` từ GitHub Releases cho **Ubuntu 26.04, x86-64 (amd64)**. Mở tệp bằng trình cài gói của Ubuntu hoặc chạy lệnh dưới đây trong thư mục tải xuống. APT có thể tải thêm thư viện hệ thống. Sau khi cài, mở **MTdic** từ menu ứng dụng. Bạn có thể tra thử 12 mục từ mẫu có sẵn.

```bash
sudo apt install ./MTdic_0.2.0_amd64.deb
```

## Bắt đầu sử dụng

| Việc bạn muốn làm | Thao tác trong MTdic |
| --- | --- |
| Tra từ hoặc tìm theo nghĩa tiếng Việt | Nhập `prove` hoặc `chung minh` vào ô tìm kiếm. Có thể chọn trường tìm kiếm như nghĩa, IPA, câu ví dụ hoặc ghi chú. |
| Nghe cách phát âm | Bấm nút loa cạnh mục từ hoặc câu ví dụ. MTdic ưu tiên MP3 đính kèm. Với nội dung mới, Kokoro tạo MP3 một lần và lưu để phát lại offline. |
| Tạo âm thanh hàng loạt | Chọn **Dữ liệu → Tạo âm thanh hàng loạt**. Kiểm tra RAM khả dụng rồi chọn **Bắt đầu tạo MP3**. Thanh tiến trình cho biết số mục đã xử lý. |
| Đổi cỡ chữ và giao diện | Mở **Cài đặt** bằng nút bên cạnh **Dữ liệu**, chọn cỡ chữ và giao diện **Sáng**, **Tối** hoặc **Theo hệ thống**, rồi bấm **Lưu cài đặt**. |
| Thêm từ hoặc cụm từ | Chọn **Thêm từ** và nhập mặt chữ. Bạn có thể bổ sung loại từ, IPA, nghĩa và ví dụ sau. Các mục cùng mặt chữ nhưng khác loại từ có thẻ riêng. |
| Liên kết một gia đình từ | Mở mục từ và chọn **Thêm liên kết**. Gõ trực tiếp một mục mới hoặc chọn mục đã có. Bấm **Xem** ở một hàng để mở thẻ của mục đó. |
| Viết ghi chú | Gõ trực tiếp trong phần **Ghi chú**. Nội dung tự lưu. Ở cửa sổ hẹp, ghi chú nằm phía dưới. Khi cửa sổ đủ rộng, ghi chú nằm bên cạnh mục từ. |
| Ôn từ đã tra | Mở **Học từ → Gợi ý 10 từ**. Mỗi lượt có tối đa 10 từ, ưu tiên từ đã được tra nhiều. Một từ được gợi ý lại sau 14 ngày nếu bạn vẫn bật gợi ý cho từ đó. |

Tìm kiếm hỗ trợ tiếng Việt không dấu, lỗi gõ nhẹ và các mục có liên quan. Để tìm một mục bằng từ đồng nghĩa hoặc cách diễn đạt khác do bạn chọn, thêm chúng vào trường **Từ khóa liên quan**.

Khi tạo hàng loạt, Kokoro nạp mô hình một lần và xử lý từng mục từ hoặc câu ví dụ còn thiếu. MP3 đính kèm và MP3 đã tạo được giữ nguyên. Tác vụ cần systemd và cgroup v2 của Ubuntu. MTdic khuyến nghị có 4 GiB RAM khả dụng, hạn chế mức sử dụng từ 3 GiB và đặt trần 4 GiB cho tác vụ. Bạn có thể đóng hộp tiến trình trong lúc MTdic vẫn mở. Nếu tác vụ bị dừng, chạy lại sẽ tiếp tục với các mục còn thiếu.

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

MTdic đặt môi trường Python ảo và mô hình trong thư mục `kokoro/` bên cạnh tệp SQLite. MP3 do Kokoro tạo nằm trong `pronunciation/` để phát lại trên máy này. Bản sao JSON chứa MP3 đính kèm khi nhập từ. Khi dùng máy khác, Kokoro tạo MP3 theo yêu cầu.

## Phát triển từ mã nguồn

MTdic dùng Tauri 2 cho cửa sổ desktop, Rust cho logic ứng dụng, Rust/WebAssembly cho giao diện và SQLite cho dữ liệu. Cài Rust 1.96 trở lên, Tauri CLI 2, Trunk, `libsqlite3-dev`, `espeak-ng`, `ffmpeg`, `wget` và `ca-certificates`. [Thư viện hệ thống Tauri yêu cầu trên Ubuntu](https://v2.tauri.app/start/prerequisites/)

```bash
git clone https://github.com/binanddev/MTdic-.git
cd MTdic-
rustup target add wasm32-unknown-unknown
cargo tauri dev
```

Chạy `cargo tauri build --bundles deb` để tạo gói cài tại `src-tauri/target/release/bundle/deb/`.
