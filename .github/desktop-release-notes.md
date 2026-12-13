## Tiếng Việt

MTdic là từ điển Anh–Việt cá nhân do **bindev** phát triển. Bạn có thể tra từ, ghi chú, tổ chức từ vựng và ôn tập với dữ liệu lưu trên máy.

### Điểm mới trong v0.6.0

- **Mục từ có ví dụ theo từng cách dùng.** Mỗi mục từ có thể có nhiều nhóm nghĩa và cách dùng. Câu ví dụ tiếng Anh, bản dịch và nút phát âm xuất hiện ngay dưới nhóm tương ứng.
- **Ghi chú có chế độ toàn chiều ngang.** Khung ghi chú rộng hơn trên cửa sổ lớn. Bạn có thể thu gọn nội dung dưới tiêu đề H1, H2 và H3. MTdic ghi nhớ trạng thái thu gọn và vẫn tìm kiếm được nội dung đó.
- **Sổ từ theo buổi học hoặc chủ đề.** Lưu từ ngay khi tra hoặc thêm trực tiếp từ trong sổ. Mỗi từ có ghi chú học tập riêng theo từng sổ. Bạn có thể lọc **Cần ôn** hoặc **Đã ôn** và duyệt bằng **Từ trước** và **Từ tiếp theo**. Tiến độ tính theo số từ thực tế trong sổ.
- **Dữ liệu sau khi nâng cấp.** Danh sách cũ trở thành sổ theo chủ đề và giữ các từ đã lưu. Ví dụ cũ được gắn vào cách dùng duy nhất của mục từ, hoặc nằm trong **Ví dụ chưa gắn cách dùng** nếu mục có nhiều nhóm. Bản sao lưu toàn bộ giữ liên kết ví dụ, ghi chú học tập và tiến độ ôn. MTdic vẫn nhập được JSON cũ và ZIP sao lưu toàn bộ phiên bản 1 và 2.

### Cài đặt

- **Ubuntu 26.04 amd64.** Tải `MTdic_0.6.0_amd64.deb` và mở bằng trình cài gói hoặc chạy lệnh bên dưới.
- **Windows x64.** Chạy `MTdic_0.6.0_x64-setup.exe`. Windows có thể hiển thị cảnh báo SmartScreen vì bộ cài chưa ký. Nếu thiếu WebView2, trình cài cần Internet.
- **Mac dùng chip Apple.** Mở `MTdic_0.6.0_aarch64.dmg` rồi kéo MTdic vào **Applications**.

## English

MTdic is a personal English–Vietnamese dictionary created by **bindev**. Look up words, take notes, organize vocabulary, and review with data stored on your device.

### What's new in v0.6.0

- **Examples grouped by usage.** A dictionary entry can have multiple usage groups, with English examples, translations, and playback controls shown under the relevant group.
- **More room for notes.** The notes pane is wider on large windows and can expand to the full workspace width. Collapse sections under H1, H2, and H3 headings. MTdic remembers collapsed sections, and their contents remain searchable.
- **Vocabulary notebooks for study sessions and topics.** Save words from the dictionary or add them directly to a notebook. Each word can have separate learning notes in each notebook. Filter by review status and move through words in order. Progress reflects the number of words in the notebook.
- **Upgrade and backup compatibility.** Existing word lists become topic notebooks and retain their saved words. Old examples move under an entry's sole usage or stay in an unassigned examples section when several usages exist. Full backups preserve example links, learning notes, and review progress. Older JSON files and version 1 and 2 full-backup ZIPs can still be imported.

### Installation

- **Ubuntu 26.04 amd64.** Open `MTdic_0.6.0_amd64.deb` in a package installer or run the command below.
- **Windows x64.** Run `MTdic_0.6.0_x64-setup.exe`. The unsigned installer may trigger SmartScreen. Setting up WebView2 requires internet access if it is missing.
- **Mac with Apple silicon.** Open `MTdic_0.6.0_aarch64.dmg` and drag MTdic into **Applications**.

```bash
sudo apt install ./MTdic_0.6.0_amd64.deb
```

[Hướng dẫn Windows và macOS / Windows and macOS guide](https://github.com/binanddev/MTdic-/blob/v0.6.0/docs/windows-macos.md)
