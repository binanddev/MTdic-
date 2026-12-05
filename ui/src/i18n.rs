use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Vi,
    En,
}

impl Language {
    pub fn from_code(value: &str) -> Self {
        if value == "en" {
            Self::En
        } else {
            Self::Vi
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Vi => "vi",
            Self::En => "en",
        }
    }
}

thread_local! { static LANGUAGE: Cell<Language> = const { Cell::new(Language::Vi) }; }

pub fn current() -> Language {
    LANGUAGE.get()
}
pub fn set(language: Language) {
    LANGUAGE.set(language);
}

pub fn tr(value: &str) -> &str {
    if current() == Language::Vi {
        return value;
    }
    match value {
        "Bật lại gợi ý học" => "Resume study suggestions",
        "Chưa có nghĩa." => "No definition yet.",
        "Chưa có từ hoặc cụm từ liên kết." => "No related words or phrases yet.",
        "Chọn một mục từ" => "Choose an entry",
        "Câu ví dụ" => "Example sentences",
        "Danh từ" => "Noun",
        "Dữ liệu" => "Data",
        "Dữ liệu âm thanh không hợp lệ." => "Invalid audio data.",
        "Ghi chú" => "Notes",
        "Gia đình từ" => "Word family",
        "Giới từ" => "Preposition",
        "Gần đúng" => "Near match",
        "Hành động" => "Action",
        "Học từ" => "Study",
        "IPA và loại từ" => "IPA and part of speech",
        "Không phát được giọng đọc. Hãy kiểm tra thiết bị âm thanh." => "Could not play speech. Check your audio device.",
        "Không thể chuẩn bị âm thanh." => "Could not prepare audio.",
        "Không thể mở trình phát âm thanh." => "Could not open the audio player.",
        "Không thể mở âm thanh." => "Could not open audio.",
        "Không tìm thấy mục từ." => "Entry not found.",
        "Kết quả tìm kiếm" => "Search results",
        "Liên quan" => "Related",
        "Liên từ" => "Conjunction",
        "Loại từ" => "Part of speech",
        "Lượt tra" => "Lookups",
        "MP3 cục bộ" => "Local MP3",
        "Nghĩa tiếng Việt" => "Vietnamese meaning",
        "Nghĩa và từ khóa" => "Meaning and keywords",
        "Nhập từ" => "Import words",
        "Nhập từ khóa để tra cứu hoặc thêm mục từ mới." => "Search the dictionary or add a new entry.",
        "Phát âm mục từ" => "Play pronunciation",
        "Quay lại" => "Back",
        "Quản lý dữ liệu" => "Manage data",
        "Sao lưu JSON" => "Export JSON backup",
        "Sửa" => "Edit",
        "Thán từ" => "Interjection",
        "Thêm liên kết" => "Add a related word",
        "Thêm từ" => "Add word",
        "Trang trước" => "Previous page",
        "Trang sau" => "Next page",
        "Trường tìm kiếm" => "Search field",
        "Trạng từ" => "Adverb",
        "Tìm trong từ điển" => "Search the dictionary",
        "Tìm từ, nghĩa, IPA hoặc câu ví dụ…" => "Search words, meanings, IPA or examples…",
        "Tính khi mở mục từ từ kết quả tìm kiếm" => "Counted when an entry is opened from search results",
        "Tính từ" => "Adjective",
        "Tất cả các trường" => "All fields",
        "Tắt gợi ý học từ này" => "Pause study suggestions",
        "Từ" => "Word",
        "Từ hoặc cụm từ" => "Word or phrase",
        "Từ hạn định" => "Determiner",
        "Từ khóa liên quan" => "Related keywords",
        "Từ điển Anh–Việt" => "English–Vietnamese Dictionary",
        "Về mục từ" => "Back to entry",
        "Xóa mục từ" => "Delete entry",
        "Xóa toàn bộ từ điển" => "Clear the dictionary",
        "Đang mở mục từ…" => "Opening entry…",
        "Đang tìm…" => "Searching…",
        "Đã lưu mục từ." => "Entry saved.",
        "Đã xóa mục từ." => "Entry deleted.",
        "Đóng thông báo" => "Dismiss notification",
        "Đại từ" => "Pronoun",
        "Đọc câu ví dụ" => "Play example",
        "Động từ" => "Verb",
        "Bản dịch" => "Translation",
        "Bản dịch (tùy chọn)" => "Translation (optional)",
        "Bỏ câu ví dụ" => "Remove example",
        "Bỏ dòng liên kết" => "Remove related word",
        "Bỏ lựa chọn" => "Clear selection",
        "Bỏ qua" => "Skip",
        "Bỏ thư mục MP3" => "Remove MP3 folder",
        "Cách nhanh nhất để nhập đúng định dạng" => "The fastest way to get import-ready data",
        "Chỉ cần nhập mặt chữ của từ hoặc cụm từ. Bạn có thể bổ sung các trường khác sau." => "Enter a word or phrase. You can fill in the other fields later.",
        "Chọn một mục từ trong kết quả tìm kiếm." => "Choose an entry from the search results.",
        "Chọn tệp" => "Choose file",
        "Câu tiếng Anh" => "English sentence",
        "Dán JSON theo định dạng MTdic hoặc chọn một tệp JSON." => "Paste JSON in MTdic format or select a JSON file.",
        "Đã sao chép." => "Copied.",
        "Dữ liệu nhập" => "Import data",
        "Ghi đè" => "Overwrite",
        "Giữ nguyên mục từ." => "Keep the existing entry.",
        "Gộp" => "Merge",
        "Hãy tạo danh sách 20 từ hoặc cụm từ tiếng Anh về [chủ đề] để nhập vào MTdic theo định dạng {} dưới đây. Với mỗi mục, hãy cung cấp loại từ, IPA, nghĩa tiếng Việt, một câu ví dụ tiếng Anh và bản dịch tiếng Việt. Dùng đúng cấu trúc của mẫu và chỉ trả về dữ liệu thô để tôi dán trực tiếp vào MTdic." => "Create a list of 20 English words or phrases about [topic] for import into MTdic using the {} format below. For each entry, provide its part of speech, IPA, Vietnamese definition, one English example sentence, and its Vietnamese translation. Follow the example structure and return only the raw data so I can paste it directly into MTdic.",
        "Hai gia đình từ sẽ được hợp nhất khi lưu." => "Saving will combine the two word families.",
        "Hủy" => "Cancel",
        "Không sao chép được. Bạn có thể chọn và sao chép mẫu bên dưới." => "Could not copy. You can select and copy the sample below.",
        "Loại từ liên kết" => "Related entry part of speech",
        "Lưu mục từ" => "Save entry",
        "Mẫu JSON" => "JSON sample",
        "Mẫu văn bản" => "Text sample",
        "Mỗi mục một dòng theo thứ tự từ | loại từ | IPA | nghĩa | nhóm | từ khóa. Chỉ mặt chữ là bắt buộc, dòng ví dụ bắt đầu bằng >." => "Use one line per entry in this order: word | part of speech | IPA | meaning | family | keywords. Only the word is required. Start examples with >.",
        "Nghĩa của mục liên kết" => "Meaning of the related entry",
        "Nhập hàng loạt" => "Bulk import",
        "Nhập mục từ" => "Import entries",
        "Nhập trực tiếp từ, cụm từ hoặc cách diễn đạt. Loại từ và nghĩa có thể để trống." => "Enter a word, phrase or expression directly. Part of speech and meaning are optional.",
        "Sao chép prompt kèm mẫu" => "Copy prompt and sample",
        "Sao chép prompt kèm mẫu vào ChatGPT (GPT) hoặc Gemini, thay [chủ đề] bằng chủ đề bạn muốn học. Dán kết quả vào ô Dữ liệu nhập rồi bấm Xem trước." => "Copy the prompt and sample into ChatGPT (GPT) or Gemini, then replace [topic] with what you want to study. Paste the result into Import data and select Preview.",
        "Sửa mục từ" => "Edit entry",
        "Thay IPA, nghĩa, ví dụ và từ khóa có trong tệp. Giữ nhóm hiện tại." => "Replace IPA, meaning, examples and supplied keywords. Keep the current family.",
        "Thêm câu" => "Add example",
        "Thêm dòng" => "Add row",
        "Thêm mục từ" => "Add entry",
        "Thêm mục vào gia đình từ" => "Add to the word family",
        "Thêm ví dụ mới và gán nhóm cho từ chưa có nhóm." => "Add new examples and assign a family to entries without one.",
        "Thư mục MP3" => "MP3 folder",
        "Tìm từ đang có trong từ điển…" => "Find an existing dictionary entry…",
        "Tìm từ để liên kết" => "Find a word to link",
        "Từ hoặc cụm từ liên kết" => "Related word or phrase",
        "Từ đồng nghĩa hoặc cách diễn đạt khác" => "Synonyms or alternative expressions",
        "Văn bản" => "Text",
        "Với từ đã tồn tại" => "When an entry already exists",
        "Xem" => "Open",
        "Xem trước" => "Preview",
        "Xóa" => "Delete",
        "Xóa mục từ?" => "Delete this entry?",
        "bỏ qua" => "skipped",
        "ghi đè" => "overwritten",
        "gắn MP3" => "MP3 attached",
        "gộp" => "merged",
        "thêm mới" => "added",
        "Đang lưu…" => "Saving…",
        "Đang xử lý…" => "Processing…",
        "Đóng" => "Close",
        "Định dạng nhập" => "Import format",
        "Bật lại" => "Resume",
        "Chưa có lượt gợi ý nào." => "No study sessions yet.",
        "Gợi ý 10 từ" => "Suggest 10 words",
        "Gợi ý học từ" => "Study suggestions",
        "Gợi ý sau" => "Future suggestions",
        "Hiện không còn từ đủ điều kiện. Từ đã gợi ý có thể xuất hiện lại sau 14 ngày nếu vẫn bật gợi ý." => "No more eligible words right now. Suggested words can reappear after 14 days if suggestions are enabled.",
        "Lượt gợi ý trong 14 ngày" => "Suggestions from the last 14 days",
        "MTdic sẽ tự lưu bản sao JSON vào thư mục Tải xuống hoặc thư mục sao lưu của ứng dụng. Chỉ khi lưu thành công, app mới xóa tất cả mục từ, ghi chú và lịch sử học." => "MTdic saves a JSON backup in Downloads or the app’s backup folder before deleting your entries, notes, word lists and study history.",
        "Mỗi lượt tối đa 10 từ. Từ đã xuất hiện được nghỉ 14 ngày." => "Each session has up to 10 words. Recently suggested words take a 14-day break.",
        "Nhập XÓA để xác nhận" => "Type DELETE to confirm",
        "Sao lưu rồi xóa" => "Back up and delete",
        "Tắt" => "Pause",
        "Từ được gợi ý" => "Suggested words",
        "XÓA" => "DELETE",
        "Đang sao lưu…" => "Backing up…",
        "+ Cột" => "+ Column",
        "+ Hàng" => "+ Row",
        "Bảng" => "Table",
        "Chèn bảng" => "Insert table",
        "Chèn khối mã" => "Insert code block",
        "Công cụ bảng" => "Table tools",
        "Danh sách dấu đầu dòng" => "Bulleted list",
        "Danh sách đánh số" => "Numbered list",
        "Ghi chú mục từ" => "Entry notes",
        "Gõ / để chèn khối · Ctrl+Enter để rời khối mã" => "Type / to insert a block · Ctrl+Enter to leave a code block",
        "Gạch chân" => "Underline",
        "Gạch chân (Ctrl+U)" => "Underline (Ctrl+U)",
        "Gạch ngang" => "Strikethrough",
        "In nghiêng" => "Italic",
        "In nghiêng (Ctrl+I)" => "Italic (Ctrl+I)",
        "In đậm" => "Bold",
        "In đậm (Ctrl+B)" => "Bold (Ctrl+B)",
        "Không có lệnh phù hợp." => "No matching commands.",
        "Khối mã" => "Code block",
        "Lệnh chèn khối" => "Insert block commands",
        "Nội dung ghi chú" => "Note content",
        "Thử lưu lại" => "Retry save",
        "Tiêu đề 1" => "Heading 1",
        "Tiêu đề 2" => "Heading 2",
        "Tiêu đề 3" => "Heading 3",
        "Trích dẫn" => "Quote",
        "Việc cần làm" => "To-do",
        "Đánh dấu việc cần làm" => "Toggle to-do item",
        "Đã lưu" => "Saved",
        "Đường phân cách" => "Divider",
        "Định dạng ghi chú" => "Note formatting",
        "Không thể kết nối với ứng dụng desktop." => "Could not connect to the desktop app.",
        "Viết ghi chú hoặc gõ / để chèn khối…" => "Write a note or type / to insert a block…",
        "Không tìm thấy danh sách." => "List not found.",
        "Tên danh sách đã tồn tại." => "A list with that name already exists.",
        "Thiếu tên danh sách." => "A list name is required.",
        "Tên danh sách không hợp lệ hoặc vượt quá 100 ký tự." => "List names must be valid and at most 100 characters.",
        "Mô tả không hợp lệ hoặc vượt quá 500 ký tự." => "Descriptions must be valid and at most 500 characters.",
        "Ngôn ngữ không được hỗ trợ." => "Unsupported language.",
        "Danh sách từ" => "Word lists",
        "Lưu vào danh sách" => "Save to list",
        "Danh sách của bạn" => "Your lists",
        "Chưa có danh sách nào." => "You don’t have any word lists yet.",
        "Tạo danh sách" => "New list",
        "Tên danh sách" => "List name",
        "Mô tả" => "Description",
        "Sửa danh sách" => "Edit list",
        "Xóa danh sách" => "Delete list",
        "Xóa danh sách này?" => "Delete this list?",
        "Các mục từ vẫn còn trong từ điển." => "The words will remain in your dictionary.",
        "Danh sách này còn trống." => "This list is empty.",
        "Tìm trong danh sách…" => "Search this list…",
        "Tìm trong từ điển để thêm…" => "Search the dictionary to add words…",
        "Thêm vào danh sách" => "Add to list",
        "Xóa khỏi danh sách" => "Remove from list",
        "Đã thêm" => "Added",
        "Lưu danh sách" => "Save list",
        "Chọn danh sách" => "Select a list",
        "Mới thêm" => "Recently added",
        "Theo bảng chữ cái" => "Alphabetical",
        "Không có từ phù hợp." => "No matching words.",
        "Cài đặt" => "Settings",
        "Giới thiệu MTdic" => "About MTdic",
        "MTdic là từ điển Anh–Việt cá nhân cho Ubuntu. Bạn có thể tra từ, tạo danh sách từ vựng, ghi chú và ôn tập. Từ điển và ghi chú được lưu trên máy để dùng ngoại tuyến." => "MTdic is a personal English–Vietnamese dictionary for Ubuntu. Look up words, build vocabulary lists, take notes, and review. Your dictionary and notes are stored on this device for offline use.",
        "Bấm nút loa để nghe từ hoặc câu ví dụ. Lần đầu dùng Kokoro cần Internet để tải mô hình và môi trường chạy. MTdic lưu MP3 đã tạo để phát lại ngoại tuyến." => "Select a speaker to hear a word or example sentence. Kokoro needs internet access on first use to download the model and runtime. MTdic saves generated MP3s for offline playback.",
        "MTdic do bindev phát triển." => "Created by bindev.",
        "Ngôn ngữ giao diện" => "Interface language",
        "Đã lưu cài đặt." => "Settings saved.",
        "Cài đặt không hợp lệ." => "Invalid settings.",
        "Giao diện" => "Appearance",
        "Sáng" => "Light",
        "Tối" => "Dark",
        "Theo hệ thống" => "Use system setting",
        "Cỡ chữ" => "Text size",
        "Nhỏ" => "Small",
        "Vừa" => "Medium",
        "Lớn" => "Large",
        "Rất lớn" => "Extra large",
        "Lưu cài đặt" => "Save settings",
        "Đã thêm mục từ vào danh sách." => "Entry added to the list.",
        "Sắp xếp danh sách" => "Sort list",
        "Xem {}" => "Open {}",
        "{} lượt tra" => "{} lookups",
        "Trang {}" => "Page {}",
        "Đã sao lưu {} mục từ và {} tệp MP3." => "Backed up {} entries and {} MP3 files.",
        "Đã xóa {} mục từ. Bản sao đã lưu tại {}." => "Deleted {} entries. Backup saved to {}.",
        "Đã nhập · {}." => "Import complete · {}.",
        "{} mục từ · {} mới · {} đã tồn tại" => "{} entries · {} new · {} already in the dictionary",
        "Xóa {} ({}) cùng các câu ví dụ của mục từ này?" => "Delete {} ({}) and its example sentences?",
        "Xóa {} cùng các câu ví dụ của mục từ này?" => "Delete {} and its example sentences?",
        "Còn {} từ đủ điều kiện trong lượt này." => "{} eligible words remain for this session.",
        "Chưa lưu được ghi chú: {}" => "Could not save notes: {}",
        "Không tìm thấy câu ví dụ." => "Example sentence not found.",
        "Đang chuẩn bị âm thanh. Lần đầu, Kokoro cần tải mô hình và môi trường chạy." => "Preparing audio. On first use, Kokoro downloads its model and runtime.",
        "Không thể thiết lập Kokoro. Kiểm tra kết nối mạng và dung lượng trống rồi thử lại." => "Could not set up Kokoro. Check your internet connection and available disk space, then try again.",
        "Không tạo được MP3 bằng Kokoro." => "Kokoro could not generate an MP3.",
        "Tạo âm thanh hàng loạt" => "Batch pronunciation",
        "Kokoro tạo MP3 cho mục từ và câu ví dụ còn thiếu âm thanh. Lần đầu có thể cần tải mô hình và môi trường chạy." => "Kokoro creates MP3s for entries and example sentences that still need audio. The first run may download the model and its runtime.",
        "Nên có 4 GiB RAM khả dụng. MTdic xử lý tuần tự, ưu tiên giữ tác vụ dưới 3 GiB và đặt giới hạn 4 GiB." => "4 GiB of available RAM is recommended. MTdic processes one item at a time, throttles the job above 3 GiB, and applies a 4 GiB limit.",
        "RAM khả dụng hiện tại: {} GiB." => "Available RAM: {} GiB.",
        "Bạn có thể đóng bớt ứng dụng rồi kiểm tra lại." => "You can close other apps and check again.",
        "Không đọc được RAM khả dụng." => "Available RAM could not be read.",
        "Đang kiểm tra RAM khả dụng…" => "Checking available RAM…",
        "Sẵn sàng tạo âm thanh." => "Ready to generate audio.",
        "Đang tìm các mục chưa có âm thanh…" => "Finding items that still need audio…",
        "Đang chuẩn bị Kokoro…" => "Preparing Kokoro…",
        "Đang tạo MP3…" => "Generating MP3s…",
        "Đã xử lý xong." => "Finished processing.",
        "Tác vụ đã dừng." => "The job stopped.",
        "Tiến độ tạo âm thanh" => "Audio generation progress",
        "Đã xử lý {}/{} · Tạo mới {} · Bỏ qua {} · Lỗi {}" => "Processed {}/{} · Created {} · Skipped {} · Failed {}",
        "Tất cả mục từ và câu ví dụ đều đã có âm thanh." => "All entries and example sentences already have audio.",
        "RAM đỉnh của tác vụ: {} GiB." => "Peak RAM for this job: {} GiB.",
        "Bắt đầu tạo MP3" => "Start generating MP3s",
        "Không thể áp giới hạn RAM cho tác vụ Kokoro. Cần phiên Ubuntu có systemd và cgroup v2." => "Could not apply the RAM limit for Kokoro. This requires an Ubuntu session with systemd and cgroup v2.",
        "Tạo âm thanh đã dừng. Các MP3 đã lưu vẫn có thể phát. Bạn có thể chạy lại để tiếp tục." => "Audio generation stopped. Saved MP3s are available to play. Run the job again to continue.",
        "Cặp từ và loại từ này đã tồn tại." => "An entry with this word and part of speech already exists.",
        "Đã có mục từ này với cùng loại từ." => "An entry with this word and part of speech already exists.",
        "Ghi chú không hợp lệ hoặc vượt quá 30.000 ký tự." => "The note is invalid or longer than 30,000 characters.",
        "Nhập XÓA để xác nhận xóa từ điển." => "Type DELETE to confirm clearing the dictionary.",
        "Thao tác không được hỗ trợ." => "Unsupported action.",
        "Hãy nhập câu tiếng Anh cho bản dịch đã điền." => "Add an English sentence for the translation you entered.",
        "Hãy chọn một mục từ khác." => "Choose another entry.",
        "Thiếu mặt chữ." => "A word or phrase is required.",
        "Thiếu từ." => "A word or phrase is required.",
        "Không đọc được JSON:" => "Could not read JSON:",
        "Hãy chọn vị trí khác cho bản sao lưu JSON." => "Choose another location for the JSON backup.",
        "Định dạng nhập không được hỗ trợ." => "Unsupported import format.",
        "Cặp từ vựng và loại từ này đã tồn tại." => "An entry with this word and part of speech already exists.",
        "Mục từ chính không thể xuất hiện trong gia đình của chính nó." => "An entry cannot be in its own word family.",
        "audio_file phải là tên một file .mp3." => "audio_file must be the filename of an MP3.",
        "File JSON phải dùng định dạng phiên bản 1.0." => "The JSON file must use format version 1.0.",
        "Hãy chọn cách xử lý các mục từ đã tồn tại." => "Choose how to handle existing entries.",
        "Đường dẫn lưu không hợp lệ." => "Invalid save location.",
        "Lịch sử gợi ý trong bản sao lưu không hợp lệ." => "The backup contains invalid study history.",
        "Loại hộp thoại không hợp lệ." => "Invalid dialog type.",
        "Tên đường dẫn phải dùng UTF-8." => "The path must use UTF-8.",
        "Từ vựng" => "Word or phrase",
        "Tìm kiếm" => "Search",
        "Nghĩa" => "Meaning",
        "Tên nhóm" => "Family name",
        "Tên file MP3" => "MP3 filename",
        "Mã lượt gợi ý" => "Study session ID",
        "Thêm {} vào danh sách" => "Save {} to a list",
        "Có trong {} danh sách" => "In {} lists",
        "Hãy chọn định dạng nhập phù hợp." => "Choose a supported import format.",
        "Từ điển" => "Dictionary",
        "Quản lý từ" => "Manage words",
        "Bổ sung hàng loạt" => "Bulk completion",
        "Nhập bổ sung" => "Import updates",
        "Mẫu có {} mục từ còn thiếu." => "The template contains {} incomplete entries.",
        "Sao chép mẫu" => "Copy template",
        "Tải TXT" => "Download TXT",
        "Đã lưu mẫu TXT." => "TXT template saved.",
        "Đang tạo mẫu…" => "Generating template…",
        "Chọn tệp TXT" => "Open TXT file",
        "Dán mẫu đã điền hoặc mở tệp TXT. App sẽ cập nhật các trường còn trống." => "Paste the completed template or open a TXT file. The app will fill empty fields.",
        "Văn bản bổ sung" => "Updates text",
        "Dán mẫu đã điền…" => "Paste your completed template…",
        "Cập nhật mục từ" => "Update entries",
        "Đã bổ sung {} mục từ." => "Updated {} entries.",
        "Đã bổ sung {} mục từ. Bỏ qua {} mục đã có dữ liệu." => "Updated {} entries. Skipped {} entries that already contained data.",
        "Chưa có trường nào được điền trong mẫu." => "No fields have been filled in the template.",
        "Từ khóa, cụm từ hoặc đoạn ngắn bằng tiếng Anh và tiếng Việt" => "Keywords, phrases, or a short paragraph in English and/or Vietnamese",
        "Hãy chọn tên tệp có đuôi .txt." => "Choose a filename ending in .txt.",
        "Tệp TXT đã tồn tại. Hãy chọn lại tên tệp." => "The TXT file already exists. Choose the filename again.",
        "Giữ giá trị của word và key_pos trong dấu ngoặc kép." => "Keep the word and key_pos values in double quotes.",
        "Đặt dòng viết tiếp ngay sau trường cần điền." => "Put each continuation line directly after its field.",
        "Mỗi trường cần có tên và dấu hai chấm." => "Each field needs a name followed by a colon.",
        "Mỗi mục phải bắt đầu bằng word." => "Each entry must start with word.",
        "Cần có key_pos ngay sau word." => "Add key_pos immediately after word.",
        "Tên trường không có trong mẫu bổ sung." => "This field name is not in the completion template.",
        "Trường bị lặp trong cùng một mục từ." => "The field is repeated within this entry.",
        "Không tìm thấy cặp word và key_pos. Hãy xuất lại mẫu nếu loại từ đã đổi." => "The word and key_pos pair was not found. Export a fresh template if the part of speech has changed.",
        "Cặp word và key_pos bị lặp trong dữ liệu nhập." => "The word and key_pos pair appears more than once.",
        "Mục từ còn thiếu thông tin" => "Incomplete entries",
        "Không còn mục từ nào thiếu thông tin." => "There are no incomplete entries.",
        "Đang tải các mục từ…" => "Loading entries…",
        "Tìm từ trong bảng" => "Search words in the table",
        "Tìm từ trong bảng…" => "Search words in the table…",
        "Nội dung cột cuối" => "Last column content",
        "Không tìm thấy từ phù hợp." => "No matching words.",
        "Mỗi từ một dòng. Nếu có nhiều mục trùng mặt chữ, nhập từ | loại từ (ví dụ: proof | n)." => "Enter one word per line. For words with multiple entries, type word | part of speech (e.g. proof | n).",
        "Mục từ này vừa thay đổi. Hãy tải lại bảng trước khi sửa tiếp." => "This entry has changed. Reload the table before editing it again.",
        "Câu ví dụ bị trùng trong cùng mục từ." => "This entry contains a duplicate example sentence.",
        "Thêm câu ví dụ" => "Add example sentence",
        "Thử lại" => "Retry",
        "Xem thêm" => "Show more",
        "Tất cả danh sách" => "All lists",
        "Về danh sách" => "Back to list",
        "Hiện họ từ" => "Show word families",
        "Họ từ" => "Word family",
        "Đang tải danh sách…" => "Loading lists…",
        "Phát âm {}" => "Pronounce {}",
        _ => value,
    }
}

pub fn error(error: String) -> String {
    if current() == Language::Vi {
        return error;
    }
    let translated = tr(&error);
    if translated != error {
        return translated.to_owned();
    }
    if let Some(word) = error.strip_prefix("Có nhiều mục từ khớp với «")
        .and_then(|text| text.strip_suffix("». Hãy nhập từ | loại từ."))
    {
        return format!("Multiple entries match “{word}”. Enter word | part of speech.");
    }
    if let Some((prefix, tail)) = error.split_once(": ") {
        if let Some(number) = prefix.strip_prefix("Mục từ ") {
            return format!("Entry {number}: {}", self::error(tail.to_owned()));
        }
        if let Some(number) = prefix.strip_prefix("Dòng ") {
            return format!("Line {number}: {}", self::error(tail.to_owned()));
        }
    }
    if let Some(field) = error
        .strip_prefix("Thiếu ")
        .and_then(|value| value.strip_suffix('.'))
    {
        return format!("Required field: {}.", tr(field));
    }
    if let Some((field, length)) = error.split_once(" không hợp lệ hoặc vượt quá ") {
        if let Some(limit) = length.strip_suffix(" ký tự.") {
            return format!(
                "{} is invalid or longer than {limit} characters.",
                tr(field)
            );
        }
    }
    [
        ("Không đọc được JSON:", "Could not read JSON:"),
        (
            "Không lưu được bản sao tại ",
            "Could not save the backup at ",
        ),
        (
            "Từ điển vẫn còn nguyên.",
            "The dictionary was left unchanged.",
        ),
        ("câu ví dụ đang trống.", "the example sentence is empty."),
        (
            "hãy đặt câu ví dụ sau mục từ.",
            "place the example after an entry.",
        ),
        ("vượt quá 12 MiB.", "exceeds the 12 MiB limit."),
        ("không có định dạng MP3 hợp lệ.", "is not a valid MP3."),
    ]
    .into_iter()
    .fold(error, |error, (vi, en)| error.replace(vi, en))
}

pub fn trf(template: &str, values: &[&str]) -> String {
    let mut chunks = tr(template).split("{}");
    let mut result = chunks.next().unwrap_or_default().to_owned();
    for (index, chunk) in chunks.enumerate() {
        result.push_str(values.get(index).copied().unwrap_or("{}"));
        result.push_str(chunk);
    }
    result
}
