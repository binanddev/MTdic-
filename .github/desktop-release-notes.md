## Tiếng Việt

MTdic là từ điển Anh–Việt cá nhân do **bindev** phát triển. Bạn có thể tra từ, ghi chú, tổ chức từ vựng và ôn tập với dữ liệu lưu trên máy.

### Điểm mới trong v0.5.0

- **Tạo MP3 bằng Google Colab trên Windows, macOS và Ubuntu.** Vào **Dữ liệu → Tạo âm thanh hàng loạt → Google Colab**. Chọn **Xuất JSON còn thiếu** và **Lưu notebook Colab**. Mở notebook trong Colab, chọn **Chạy tất cả** rồi tải lên tệp JSON khi được hỏi. Quay lại MTdic và dùng **Nhập ZIP âm thanh** để nhập `MTdic-colab-audio.zip`. Tệp JSON chứa các từ và câu ví dụ cần đọc. MP3 đã nhập phát được ngoại tuyến.
- **Nhiều nghĩa và cách dùng trong một mục từ.** Lưu nhiều loại từ, nghĩa và ngữ cảnh dưới cùng một mục. Tệp JSON cũ có trường `meaning` vẫn nhập được.
- **Hai cách xuất dữ liệu.** Dùng **Xuất từ điển** để chia sẻ mục từ, ví dụ và MP3. Dùng **Xuất toàn bộ** để sao lưu cả ghi chú, danh sách, lịch sử học và cài đặt. Khi xác nhận khôi phục toàn bộ, dữ liệu trong bản sao sẽ thay thế dữ liệu đang dùng.

### Cài đặt

- **Ubuntu 26.04 amd64.** Tải `MTdic_0.5.0_amd64.deb` và mở bằng trình cài gói hoặc chạy lệnh bên dưới.
- **Windows x64.** Chạy `MTdic_0.5.0_x64-setup.exe`. Windows có thể hiển thị cảnh báo SmartScreen vì bộ cài chưa ký. Nếu thiếu WebView2, trình cài cần Internet.
- **Mac dùng chip Apple.** Mở `MTdic_0.5.0_aarch64.dmg` rồi kéo MTdic vào **Applications**.

## English

MTdic is a personal English–Vietnamese dictionary created by **bindev**. Look up words, take notes, organize vocabulary, and review with data stored on your device.

### What's new in v0.5.0

- **Create MP3s in Google Colab on Windows, macOS, and Ubuntu.** Open **Data → Batch pronunciation → Google Colab** and choose **Export missing audio JSON** and **Save Colab notebook**. Open the notebook in Colab, select **Run all**, and upload the JSON when prompted. Back in MTdic, choose **Import audio ZIP** and select `MTdic-colab-audio.zip`. The JSON contains the words and example sentences to read aloud. Imported MP3s play offline.
- **Multiple meanings and usages in one entry.** Store multiple parts of speech, meanings, and contexts under the same headword. You can still import older JSON files that use the `meaning` field.
- **Two export options.** Use **Export dictionary** to share entries, examples, and MP3s. Use **Export full backup** to include notes, lists, study history, and settings. Confirming a full restore replaces the current data with the backup.

### Installation

- **Ubuntu 26.04 amd64.** Open `MTdic_0.5.0_amd64.deb` in a package installer or run the command below.
- **Windows x64.** Run `MTdic_0.5.0_x64-setup.exe`. The unsigned installer may trigger SmartScreen. Setting up WebView2 requires internet access if it is missing.
- **Mac with Apple silicon.** Open `MTdic_0.5.0_aarch64.dmg` and drag MTdic into **Applications**.

```bash
sudo apt install ./MTdic_0.5.0_amd64.deb
```

[Hướng dẫn Windows và macOS / Windows and macOS guide](https://github.com/binanddev/MTdic-/blob/v0.5.0/docs/windows-macos.md)
