use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

use super::{store_audio, validate_mp3, AppResult, Backup, Mode, MAX_AUDIO};
use crate::{dictionary::fold, kokoro::Cache};

const DICTIONARY: &str = "dictionary.json";
const INDEX: &str = "index.json";
const MAX_JSON: u64 = 256 * 1024 * 1024;
const GUIDE: &str = "MTdic — Sao lưu từ điển / Dictionary backup
\ndictionary.json — Từ, ví dụ, ghi chú, nhóm, danh sách và lịch sử học.
                  Dictionary, examples, notes, families, lists and study history.
audio/words/    — MP3 của mục từ / Word MP3s
audio/examples/ — MP3 của câu ví dụ / Example MP3s
audio/index.json — Liên kết MP3 với từ hoặc câu / Maps MP3s to words or sentences.
\nNhập cả ZIP trong Dữ liệu → Nhập dữ liệu → ZIP. Để nhập từng phần,
giải nén rồi chọn dictionary.json ở tab JSON hoặc thư mục audio ở tab Âm thanh.
Bạn có thể thay MP3 trong thư mục audio và giữ nguyên tên tệp, hoặc sửa đường dẫn
tương ứng trong index.json. Nhập JSON trước nếu cần tạo mục từ mới.
\nImport the full ZIP under Data → Import data → ZIP. For a partial import,
extract it and select dictionary.json under JSON or the audio folder under Audio.
To replace a recording, keep its filename or update the path in index.json.
Import JSON first if you need to create entries.
";
const DICTIONARY_GUIDE: &str = "MTdic — Từ điển / Dictionary

dictionary.json — Từ, nghĩa, cách dùng, ví dụ và họ từ.
                  Words, meanings, usages, examples and word families.
audio/ — MP3 và danh mục âm thanh / MP3s and audio index.

Nhập ZIP trong Dữ liệu → Nhập dữ liệu → ZIP.
Import this archive under Data → Import data → ZIP.
";

const BAD_PATH: &str = "Đường dẫn MP3 trong danh mục âm thanh không hợp lệ.";
const BAD_INDEX: &str = "Danh mục âm thanh không hợp lệ.";
const LARGE_JSON: &str = "Tệp JSON vượt quá 256 MiB.";

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct AudioIndex {
    words: Vec<WordClip>,
    pronunciation: Vec<SpeechClip>,
}

#[derive(Deserialize, Serialize)]
struct WordClip {
    word: String,
    pos: String,
    file: String,
}

#[derive(Deserialize, Serialize)]
struct SpeechClip {
    text: String,
    file: String,
}

pub(super) enum Source {
    Zip(ZipArchive<File>),
    Folder(PathBuf),
}

impl Source {
    pub(super) fn zip(path: &Path) -> AppResult<Self> {
        let zip = ZipArchive::new(File::open(path)?)
            .map_err(|error| format!("Không đọc được ZIP: {error}"))?;
        Ok(Self::Zip(zip))
    }

    pub(super) fn folder(path: &Path) -> AppResult<Self> {
        Ok(Self::Folder(path.canonicalize()?))
    }

    pub(super) fn bytes(&mut self, name: &str, limit: u64, too_large: &str) -> AppResult<Option<Vec<u8>>> {
        let reader: Box<dyn Read + '_> = match self {
            Self::Zip(zip) => match zip.by_name(name) {
                Ok(file) if file.is_file() && !file.is_symlink() => Box::new(file),
                Ok(_) => return Err(BAD_PATH.into()),
                Err(zip::result::ZipError::FileNotFound) => return Ok(None),
                Err(error) => return Err(error.into()),
            },
            Self::Folder(root) => {
                let file = match root.join(name).canonicalize() {
                    Ok(file) if file.starts_with(root.as_path()) && file.is_file() => file,
                    Ok(_) => return Err(BAD_PATH.into()),
                    Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
                    Err(error) => return Err(error.into()),
                };
                Box::new(File::open(file)?)
            }
        };
        let mut bytes = Vec::new();
        reader.take(limit + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(too_large.to_owned().into());
        }
        Ok(Some(bytes))
    }

    pub(super) fn dictionary(&mut self) -> AppResult<Vec<u8>> {
        self.bytes(DICTIONARY, MAX_JSON, LARGE_JSON)?
            .ok_or_else(|| "ZIP thiếu tệp dictionary.json.".into())
    }

    fn index(&mut self) -> AppResult<Option<AudioIndex>> {
        let path = match self {
            Self::Zip(_) => "audio/index.json",
            Self::Folder(_) => INDEX,
        };
        let Some(bytes) = self.bytes(path, MAX_JSON, LARGE_JSON)? else {
            return Ok(None);
        };
        let index: AudioIndex =
            serde_json::from_slice(&bytes).map_err(|error| format!("{BAD_INDEX} {error}"))?;
        let mut words = HashSet::new();
        let mut speech = HashSet::new();
        for clip in &index.words {
            if !words.insert(word_key(&clip.word, &clip.pos)) || clip.word.trim().is_empty() {
                return Err(BAD_INDEX.into());
            }
            validate_path(&clip.file)?;
        }
        for clip in &index.pronunciation {
            if clip.text.trim().is_empty() || !speech.insert(clip.text.trim()) {
                return Err(BAD_INDEX.into());
            }
            validate_path(&clip.file)?;
        }
        Ok(Some(index))
    }

    fn mp3(&mut self, name: &str) -> AppResult<Vec<u8>> {
        let path = match self {
            Self::Zip(_) => format!("audio/{name}"),
            Self::Folder(_) => name.to_owned(),
        };
        self.bytes(&path, MAX_AUDIO as u64, &format!("{name} vượt quá 12 MiB."))?
            .ok_or_else(|| format!("Không tìm thấy tệp MP3: {name}").into())
    }
}

fn validate_path(file: &str) -> AppResult<()> {
    let Some((directory, name)) = file.split_once('/') else {
        return Err(BAD_PATH.into());
    };
    if !matches!(directory, "words" | "examples")
        || name.contains(['/', '\\', ':', '\0'])
        || !name.to_ascii_lowercase().ends_with(".mp3")
    {
        return Err(BAD_PATH.into());
    }
    Ok(())
}

pub(super) fn word_key(word: &str, pos: &str) -> (String, String) {
    (word.to_ascii_lowercase(), pos.to_ascii_lowercase())
}

struct Matches {
    words: Vec<(String, String)>,
    speech: Vec<(String, String)>,
}

fn matching(
    db: &Connection,
    index: AudioIndex,
    conflicts: &HashSet<String>,
    mode: &Mode,
) -> AppResult<Matches> {
    let mut words = Vec::new();
    let mut seen = HashSet::new();
    let mut find_word = db.prepare(
        "SELECT w.id, a.name IS NOT NULL FROM words w
         LEFT JOIN audio_assets a ON w.audio_file = a.name WHERE w.word = ?",
    )?;
    for clip in index.words {
        let key = clip.word.to_ascii_lowercase();
        let existed = conflicts.contains(&key);
        if (existed && matches!(mode, Mode::Skip)) || !seen.insert(key) {
            continue;
        }
        let found = find_word
            .query_row([clip.word], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
            })
            .optional()?;
        if let Some((id, has_audio)) = found {
            if !(existed && has_audio && matches!(mode, Mode::Merge)) {
                words.push((id, clip.file));
            }
        }
    }

    let mut speech = Vec::new();
    if !index.pronunciation.is_empty() {
        let mut query = db.prepare(
            "SELECT word COLLATE BINARY AS text FROM words
             UNION ALL SELECT sentence FROM examples",
        )?;
        let texts: HashSet<String> = query
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut already_imported =
            db.prepare("SELECT EXISTS(SELECT 1 FROM pronunciation_audio WHERE text = ?)")?;
        for clip in index.pronunciation {
            let text = clip.text.trim();
            if texts.contains(text)
                && (matches!(mode, Mode::Overwrite)
                    || !already_imported.query_row([text], |row| row.get::<_, bool>(0))?)
            {
                speech.push((text.to_owned(), clip.file));
            }
        }
    }
    Ok(Matches { words, speech })
}

pub(super) fn count_matching(db: &Connection, source: &mut Source) -> AppResult<Option<usize>> {
    source
        .index()?
        .map(|index| {
            let found = matching(db, index, &HashSet::new(), &Mode::Overwrite)?;
            Ok(found.words.len() + found.speech.len())
        })
        .transpose()
}

pub(super) fn import(
    db: &Connection,
    source: &mut Source,
    conflicts: &HashSet<String>,
    mode: &Mode,
) -> AppResult<Option<usize>> {
    let Some(index) = source.index()? else {
        return Ok(None);
    };
    let found = matching(db, index, conflicts, mode)?;
    let mut count = 0;
    for (id, file) in found.words {
        let name = store_audio(db, &file, source.mp3(&file)?)?;
        count += db.execute(
            "UPDATE words SET audio_file = ? WHERE id = ?",
            params![name, id],
        )?;
    }
    for (text, file) in found.speech {
        let bytes = source.mp3(&file)?;
        validate_mp3(&file, &bytes)?;
        count += db.execute(
            "INSERT INTO pronunciation_audio(text, data) VALUES (?, ?)
             ON CONFLICT(text) DO UPDATE SET data = excluded.data",
            params![text, bytes],
        )?;
    }
    Ok(Some(count))
}

fn filename(text: &str, number: usize) -> String {
    let label: String = fold(text)
        .chars()
        .take(56)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let label = label
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    format!("{number:04}-{label}.mp3")
}

pub(super) fn import_colab_audio(
    db: &Connection,
    source: &mut Source,
    cache: &Cache,
) -> AppResult<usize> {
    let index = source
        .index()?
        .filter(|index| index.words.is_empty() && !index.pronunciation.is_empty())
        .ok_or("ZIP không có danh mục âm thanh Google Colab hợp lệ.")?;
    let mut clips = index
        .pronunciation
        .into_iter()
        .map(|clip| (clip.text.trim().to_owned(), clip.file))
        .collect::<HashMap<_, _>>();
    let mut pending = Vec::new();
    crate::audio_batch::visit_missing(db, cache, |text, _, _| {
        if let Some(file) = clips.remove(text) {
            pending.push((text.to_owned(), file));
        }
        Ok(())
    })?;
    let mut store = db.prepare(
        "INSERT INTO pronunciation_audio(text, data) VALUES (?, ?)
         ON CONFLICT(text) DO NOTHING",
    )?;
    let mut imported = 0;
    for (text, file) in pending {
        let bytes = source.mp3(&file)?;
        validate_mp3(&file, &bytes)?;
        imported += store.execute(params![text, bytes])?;
    }
    Ok(imported)
}

fn add_mp3(zip: &mut ZipWriter<&mut File>, name: &str, content: &mut impl Read) -> AppResult<()> {
    zip.start_file(format!("audio/{name}"), SimpleFileOptions::default())?;
    let copied = io::copy(&mut content.take(MAX_AUDIO as u64 + 1), zip)?;
    if copied > MAX_AUDIO as u64 {
        return Err(format!("{name} vượt quá 12 MiB.").into());
    }
    Ok(())
}

pub(super) fn write_zip<T>(
    destination: &Path,
    overwrite: bool,
    write: impl FnOnce(&mut ZipWriter<&mut File>) -> AppResult<T>,
) -> AppResult<T> {
    let parent = destination
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    let mut zip = ZipWriter::new(temp.as_file_mut());
    let result = write(&mut zip)?;
    zip.finish()?;
    temp.as_file().sync_all()?;
    if overwrite {
        temp.persist(destination)?;
    } else {
        temp.persist_noclobber(destination)?;
        File::open(parent)?.sync_all()?;
    }
    Ok(result)
}

pub(super) fn write(
    destination: &Path,
    db: &Connection,
    data: &Path,
    backup: &mut Backup,
    overwrite: bool,
) -> AppResult<usize> {
    write_zip(destination, overwrite, |zip| write_dictionary(zip, db, data, backup))
}

fn write_dictionary(
    zip: &mut ZipWriter<&mut File>,
    db: &Connection,
    data: &Path,
    backup: &mut Backup,
) -> AppResult<usize> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut index = AudioIndex::default();
    let mut attached: HashMap<String, String> = HashMap::new();
    let mut speech = HashSet::new();
    let cache = Cache::new(data);
    let mut asset = db.prepare("SELECT data FROM audio_assets WHERE name = ?")?;
    let mut portable = db.prepare("SELECT data FROM pronunciation_audio WHERE text = ?")?;
    let mut files = 0;

    zip.start_file("README.txt", options)?;
    zip.write_all(if backup.dictionary_only {
        DICTIONARY_GUIDE.as_bytes()
    } else {
        GUIDE.as_bytes()
    })?;
    zip.add_directory("audio/words/", SimpleFileOptions::default())?;
    zip.add_directory("audio/examples/", SimpleFileOptions::default())?;
    for entry in &mut backup.words {
        if let Some(original) = &entry.audio_file {
            let existing = attached.get(original).cloned();
            let file = if existing.is_some() {
                existing
            } else if let Some(bytes) = asset
                .query_row([original], |row| row.get::<_, Vec<u8>>(0))
                .optional()?
            {
                files += 1;
                let path = format!("words/{}", filename(&entry.word, files));
                add_mp3(zip, &path, &mut bytes.as_slice())?;
                attached.insert(original.clone(), path.clone());
                Some(path)
            } else {
                None
            };
            if let Some(file) = file {
                entry.audio_file = file.rsplit('/').next().map(str::to_owned);
                index.words.push(WordClip {
                    word: entry.word.clone(),
                    pos: entry.pos.clone(),
                    file,
                });
            } else if backup.dictionary_only {
                entry.audio_file = None;
            }
        }

        for (folder, text) in std::iter::once(("words", entry.word.as_str())).chain(
            entry
                .examples
                .iter()
                .map(|example| ("examples", example.sentence.as_str())),
        ) {
            let text = text.trim();
            if !speech.insert(text.to_owned()) {
                continue;
            }
            let file = format!("{folder}/{}", filename(text, files + 1));
            if let Some(bytes) = portable
                .query_row([text], |row| row.get::<_, Vec<u8>>(0))
                .optional()?
            {
                add_mp3(zip, &file, &mut bytes.as_slice())?;
            } else if let Some(mut cached) = cache.open(text)? {
                add_mp3(zip, &file, &mut cached)?;
            } else {
                continue;
            }
            files += 1;
            index.pronunciation.push(SpeechClip {
                text: text.to_owned(),
                file,
            });
        }
    }
    zip.start_file(DICTIONARY, options)?;
    serde_json::to_writer_pretty(&mut *zip, backup)?;
    zip.write_all(b"\n")?;
    zip.start_file("audio/index.json", options)?;
    serde_json::to_writer_pretty(&mut *zip, &index)?;
    zip.write_all(b"\n")?;
    Ok(files)
}
