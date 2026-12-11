<p align="center">
  <img src="src-tauri/icons/128x128.png" alt="Biểu tượng MTdic" width="96" height="96">
</p>

# MTdic

**Từ điển Anh–Việt cá nhân chạy offline.** MTdic giúp bạn tra từ, ghi lại cách dùng và ôn tập ngay trong cùng một ứng dụng. Từ điển và ghi chú được lưu trên máy, không cần tài khoản.

**Phát triển bởi bindev · Created by bindev**

[Tải MTdic / Download MTdic](https://github.com/binanddev/MTdic-/releases/latest)

## About MTdic

MTdic is a personal English–Vietnamese dictionary for Windows, macOS, and Ubuntu. Look up vocabulary by word, meaning, IPA, example, or note. Organize entries into word lists and word families, write notes, and review frequently searched words. Dictionary data stays on your device. In **Settings**, you can change the interface language, choose one of four text sizes, and select a light, dark, or system theme.

Select a speaker next to a word or example to hear its saved MP3. On Ubuntu x86-64, install Kokoro in **Settings → Resources** to generate new audio. The model, private Python runtime, and pinned libraries are available from the MTdic GitHub release. Internet access is required to download them. MTdic saves each generated MP3 for offline playback and plays attached MP3s first. [Kokoro-82M model card](https://huggingface.co/hexgrad/Kokoro-82M)

Use **Data → Export dictionary** to share entries, examples, word families, and saved MP3s. Use **Data → Export full backup** to back up your dictionary together with notes, lists, study history, and preferences. To restore a backup, open **Data → Import data → ZIP**. Restored MP3s play offline without installing Kokoro.

On Windows, macOS, and Ubuntu, you can also generate batches of missing MP3s with Google Colab. Open **Data → Batch pronunciation → Google Colab**, export the missing-audio JSON and notebook, run the notebook in Colab, then import the resulting audio ZIP into MTdic. The JSON contains the words and example sentences to read aloud.

## Installation · Cài đặt

| Hệ điều hành | Bộ cài trên GitHub Releases |
| --- | --- |
| Windows x64 | `MTdic_*_x64-setup.exe`. Bộ cài không ký, nên SmartScreen có thể hiện cảnh báo. Nếu máy thiếu WebView2, bộ cài cần Internet để tải runtime. |
| Mac dùng chip Apple | `MTdic_*_aarch64.dmg`. Mở DMG và kéo MTdic vào Applications. |
| Ubuntu 26.04 x86-64 | `MTdic_0.5.0_amd64.deb` trong release v0.5.0. |

Nếu macOS yêu cầu xác nhận, thử mở MTdic rồi vào **System Settings → Privacy & Security → Open Anyway**. [Hướng dẫn của Apple](https://support.apple.com/en-us/102445)

[Tải bộ cài Windows và macOS](https://github.com/binanddev/MTdic-/releases) · [Tải bộ cài Ubuntu](https://github.com/binanddev/MTdic-/releases/tag/v0.5.0)

[Hướng dẫn cài đặt và sử dụng trên Windows và macOS · Windows and macOS installation and user guide](docs/windows-macos.md)

**English.** Download `MTdic_0.5.0_amd64.deb` from GitHub Releases for **Ubuntu 26.04, x86-64 (amd64)**. Open the file in Ubuntu's package installer or run the command below from the download folder. APT may download required system libraries. After installation, open **MTdic** from the applications menu. The app includes 12 sample entries to get you started.

**Tiếng Việt.** Tải `MTdic_0.5.0_amd64.deb` từ GitHub Releases cho **Ubuntu 26.04, x86-64 (amd64)**. Mở tệp bằng trình cài gói của Ubuntu hoặc chạy lệnh dưới đây trong thư mục tải xuống. APT có thể tải thêm thư viện hệ thống. Sau khi cài, mở **MTdic** từ menu ứng dụng. Bạn có thể tra thử 12 mục từ mẫu có sẵn.

```bash
sudo apt install ./MTdic_0.5.0_amd64.deb
```

## Bắt đầu sử dụng

| Việc bạn muốn làm | Thao tác trong MTdic |
| --- | --- |
| Tra từ hoặc tìm theo nghĩa tiếng Việt | Nhập `prove` hoặc `chung minh` vào ô tìm kiếm. Có thể chọn trường tìm kiếm như nghĩa, IPA, câu ví dụ hoặc ghi chú. |
| Nghe cách phát âm | Bấm nút loa cạnh mục từ hoặc câu ví dụ. MTdic ưu tiên MP3 đính kèm. Để tạo MP3 cho nội dung mới, tải Kokoro trong **Cài đặt → Tài nguyên**. MP3 đã tạo được lưu để phát lại ngoại tuyến. |
| Tạo âm thanh hàng loạt | Chọn **Dữ liệu → Tạo âm thanh hàng loạt**. Kiểm tra RAM khả dụng rồi chọn **Bắt đầu tạo MP3**. Thanh tiến trình cho biết số mục đã xử lý. |
| Đổi cỡ chữ và giao diện | Mở **Cài đặt** bằng nút bên cạnh **Dữ liệu**, chọn cỡ chữ và giao diện **Sáng**, **Tối** hoặc **Theo hệ thống**, rồi bấm **Lưu cài đặt**. |
| Thêm từ hoặc cụm từ | Chọn **Thêm từ** và nhập mặt chữ. Ghi các loại từ trên cùng một mục, rồi bấm **Thêm cách dùng** cho từng nghĩa và ngữ cảnh. IPA và câu ví dụ được lưu ở cấp mục từ. |
| Liên kết một gia đình từ | Mở mục từ và chọn **Thêm liên kết**. Gõ trực tiếp một mục mới hoặc chọn mục đã có. Bấm **Xem** ở một hàng để mở thẻ của mục đó. |
| Viết ghi chú | Gõ trực tiếp trong phần **Ghi chú**. Nội dung tự lưu. Ở cửa sổ hẹp, ghi chú nằm phía dưới. Khi cửa sổ đủ rộng, ghi chú nằm bên cạnh mục từ. |
| Ôn từ đã tra | Mở **Học từ → Gợi ý 10 từ**. Mỗi lượt có tối đa 10 từ, ưu tiên từ đã được tra nhiều. Một từ được gợi ý lại sau 14 ngày nếu bạn vẫn bật gợi ý cho từ đó. |

Tìm kiếm hỗ trợ tiếng Việt không dấu, lỗi gõ nhẹ và các mục có liên quan. Để tìm một mục bằng từ đồng nghĩa hoặc cách diễn đạt khác do bạn chọn, thêm chúng vào trường **Từ khóa liên quan**.

MTdic quét trước để đếm các tệp MP3 cần tạo, sau đó chờ bạn bấm **Bắt đầu tạo MP3**. Bạn có thể chọn giới hạn RAM 4, 6, 8 hoặc 12 GiB. Khi chạy CPU, tác vụ dùng tối đa 1, 2, 3 hoặc 4 tiến trình Kokoro tương ứng, tùy số lõi và RAM đang khả dụng. MTdic lưu từng MP3 ngay khi tạo xong. Nếu tác vụ dừng, quét lại sẽ tiếp tục với các mục còn thiếu. Bạn có thể đóng hộp tiến trình trong lúc MTdic vẫn mở. Tác vụ cần systemd và cgroup v2 của Ubuntu.

Chọn **Tự động**, **CPU** hoặc **GPU** trước khi bắt đầu. **Tự động** dùng GPU khi PyTorch kiểm tra được khả năng chạy Kokoro trên GPU, và dùng CPU trong các trường hợp còn lại. Trên Ubuntu x86-64, cài thêm gói **GPU NVIDIA · CUDA 12.6** trong **Cài đặt → Tài nguyên** để dùng GPU. Gói này cần trình điều khiển NVIDIA đang hoạt động. [Cài và xây dựng gói GPU](docs/kokoro-cuda.md)

### Tạo âm thanh bằng Google Colab

1. Trong **Dữ liệu → Tạo âm thanh hàng loạt → Google Colab**, chọn **Xuất JSON còn thiếu** và **Lưu notebook Colab**. Bạn có thể dùng lại tệp JSON MTdic đã xuất.
2. Mở Google Colab, chọn **Tải lên** để mở `MTdic-Colab-Audio.ipynb`, rồi chọn **Chạy tất cả**. Notebook tự cài thư viện và tải mô hình. Nếu Colab chưa cấp GPU, chọn **Thời gian chạy → Thay đổi loại thời gian chạy → GPU** rồi chạy lại. [Google Colab](https://colab.research.google.com/)
3. Chọn tệp JSON MTdic khi notebook yêu cầu. Khi chạy xong, Colab sẽ tải xuống `MTdic-colab-audio.zip`. Bạn cũng có thể tải ZIP từ bảng **Tệp** trong Colab.
4. Quay lại MTdic và chọn **Nhập ZIP âm thanh**. Bạn có thể nghe lại các MP3 sau khi nhập, kể cả khi ngoại tuyến.

### Soạn ghi chú nhanh

| Phím hoặc lệnh | Cách dùng |
| --- | --- |
| `/` | Mở menu chèn tiêu đề, danh sách, checklist, bảng, trích dẫn, đường phân cách hoặc khối mã. Dùng phím mũi tên và Enter để chọn. |
| `Ctrl+B`, `Ctrl+I`, `Ctrl+U` | Bôi đậm, in nghiêng hoặc gạch chân. |
| `Tab` trong bảng | Chuyển sang ô kế tiếp. Ở ô cuối bảng, `Tab` thêm một hàng. |
| `Ctrl+Enter` trong khối mã | Rời khối mã để tiếp tục viết ghi chú. |

## Nhập từ hàng loạt

Mở **Dữ liệu → Nhập dữ liệu**, chọn **JSON** hoặc **Văn bản**, rồi dán nội dung hoặc chọn tệp. Bấm **Xem trước** để kiểm tra số mục mới và các mục đã có.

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
      "usages": [
        {
          "meaning": "chứng minh",
          "context": "prove something"
        },
        {
          "meaning": "hóa ra là",
          "context": "prove to be + tính từ hoặc danh từ"
        }
      ],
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

Nhập nhiều loại từ trong `pos`, phân cách bằng dấu phẩy. Tệp cũ dùng trường `meaning` vẫn nhập được. Thêm `keywords` nếu muốn tra bằng từ khóa liên quan. Nếu chọn thư mục âm thanh khi nhập, app tìm `từ-loại_từ.mp3` trước rồi thử `từ.mp3`. Trường `audio_file` cho phép chỉ định tên tệp MP3. Tệp được lưu trong SQLite và có giới hạn 12 MiB mỗi tệp.

</details>

Khi trùng mặt chữ, **Bỏ qua** giữ dữ liệu cũ, **Ghi đè** cập nhật nội dung theo tệp nhập, còn **Gộp** bổ sung nội dung vào mục hiện có.

## Sao lưu và khôi phục

- **Chia sẻ từ điển.** Chọn **Dữ liệu → Xuất từ điển** để lưu từ, loại từ, nghĩa, cách dùng, ví dụ, họ từ và MP3 đã có vào một tệp ZIP. Bản này loại bỏ ghi chú cá nhân, danh sách riêng, lịch sử tra và ôn từ, cùng cài đặt.
- **Sao lưu toàn bộ.** Chọn **Dữ liệu → Xuất toàn bộ** để lưu cả dữ liệu cá nhân và cài đặt trong một tệp ZIP.
- **Khôi phục.** Chọn **Dữ liệu → Nhập dữ liệu → ZIP**, chọn tệp và bấm **Xem trước**. Khi xác nhận khôi phục bản sao toàn bộ, dữ liệu trong bản sao sẽ thay thế dữ liệu hiện tại.
- **Nhập từng phần.** Giải nén tệp **Xuất từ điển**, rồi chọn `dictionary.json` trong tab **JSON** hoặc chọn thư mục `audio` trong tab **Âm thanh**. Để thay một bản ghi, có thể giữ nguyên tên MP3 trong thư mục hoặc sửa đường dẫn tương ứng trong `audio/index.json`. Tab **Âm thanh** cũng hỗ trợ tệp MP3 riêng hoặc thư mục MP3 đặt tên theo từ và loại từ. Bản sao JSON cũ vẫn nhập được.
- **Xóa toàn bộ.** Chọn **Dữ liệu → Xóa toàn bộ từ điển** và nhập `XÓA` để xác nhận. MTdic chỉ xóa dữ liệu sau khi ghi thành công bản sao vào thư mục Tải xuống hoặc thư mục `backups` của app. App hiển thị đường dẫn bản sao khi hoàn tất.

Vị trí SQLite mặc định là `~/.local/share/vn.mtdic.desktop/dictionary.sqlite3`. Nếu bạn đặt `XDG_DATA_HOME`, MTdic dùng thư mục tương ứng trong đó.

Trên Ubuntu x86-64, mở **Cài đặt → Tài nguyên** để **Tải**, **Cập nhật** hoặc **Gỡ Kokoro**. MTdic tải mô hình, Python riêng và các thư viện cố định từ GitHub Releases của MTdic rồi cài thư viện ngoại tuyến. Khi cập nhật, MTdic tạo thử MP3 bằng bản mới trước khi kích hoạt. Gỡ Kokoro thu hồi dung lượng của Python và mô hình, đồng thời giữ các MP3 đã lưu. [Bản sao tài nguyên Kokoro và giấy phép](https://github.com/binanddev/MTdic-/releases/tag/kokoro-resources-v1)

MTdic đặt môi trường Python ảo và mô hình trong thư mục `kokoro/` bên cạnh tệp SQLite. MP3 do Kokoro tạo nằm trong `pronunciation/`. Bản sao ZIP chứa MP3 đính kèm và các MP3 Kokoro đã tạo cho những từ và câu ví dụ trong từ điển. Nhập ZIP đưa âm thanh vào SQLite để có thể phát lại mà không cần tải mô hình. Những từ và câu ví dụ chưa có MP3 vẫn để trống khi nhập.

## Phát triển từ mã nguồn

MTdic dùng Tauri 2 cho cửa sổ desktop, Rust cho logic ứng dụng, Rust/WebAssembly cho giao diện và SQLite cho dữ liệu. Cài Rust 1.96 trở lên, Tauri CLI 2, Trunk, `libsqlite3-dev`, `espeak-ng`, `ffmpeg`, `wget` và `ca-certificates`. [Thư viện hệ thống Tauri yêu cầu trên Ubuntu](https://v2.tauri.app/start/prerequisites/)

```bash
git clone https://github.com/binanddev/MTdic-.git
cd MTdic-
rustup target add wasm32-unknown-unknown
cargo tauri dev
```

Chạy `cargo tauri build --bundles deb` để tạo gói cài tại `src-tauri/target/release/bundle/deb/`.

### Build Windows và macOS trên GitHub

1. Mở [Actions → Build MTdic desktop](https://github.com/binanddev/MTdic-/actions/workflows/desktop.yml), chọn **Run workflow** trên nhánh `master`.
2. Khi hai job build thành công, mở lượt chạy và tải ZIP tương ứng trong **Artifacts**. Giải nén để lấy bộ cài `.exe` hoặc `.dmg`.
3. Nếu phiên bản đã có GitHub Release, dùng lượt chạy thủ công trên `master` để lấy bộ cài cùng phiên bản. Với phiên bản mới, đẩy tag trùng với phiên bản app để workflow tạo release nháp. Mở **Releases**, kiểm tra các tệp rồi chọn **Publish release** nếu muốn công khai bản mới.
