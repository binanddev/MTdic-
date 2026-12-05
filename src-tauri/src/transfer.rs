use base64::{engine::general_purpose::STANDARD, Engine as _};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{BufWriter, Read, Write},
    path::{Path, PathBuf},
};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::{lists, study};

use crate::dictionary::{
    example_key, examples, existing, field, group, insert_examples, insert_word, now, prune_audio,
    validate_entry, AppResult, Entry, Example, StoredWord, WORD_COLUMNS,
};

const MAX_AUDIO: usize = 12 * 1024 * 1024;

fn version() -> String {
    "1.0".to_owned()
}

#[derive(Deserialize, Serialize)]
struct Backup {
    #[serde(default = "version")]
    version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exported_at: Option<String>,
    words: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lists: Vec<lists::BackupList>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    family_aliases: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    audio: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Format {
    Json,
    Text,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Skip,
    Overwrite,
    Merge,
}

#[derive(Deserialize)]
pub struct Import {
    format: Format,
    path: Option<PathBuf>,
    #[serde(default)]
    content: String,
    audio_dir: Option<PathBuf>,
    mode: Option<Mode>,
}

#[derive(Deserialize)]
pub struct Export {
    path: PathBuf,
}

#[derive(Deserialize)]
pub struct Clear {
    confirmation: String,
    directory: PathBuf,
}

#[derive(Default, Serialize)]
struct Counts {
    added: usize,
    skipped: usize,
    overwritten: usize,
    merged: usize,
    audio: usize,
}

pub fn parse_text(content: &str) -> AppResult<Vec<Entry>> {
    let mut words: Vec<Entry> = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(example) = line.strip_prefix('>') {
            let (sentence, translation) = example.split_once('|').unwrap_or((example, ""));
            if sentence.trim().is_empty() {
                return Err(format!("Dòng {}: câu ví dụ đang trống.", index + 1).into());
            }
            let word = words
                .last_mut()
                .ok_or_else(|| format!("Dòng {}: hãy đặt câu ví dụ sau mục từ.", index + 1))?;
            word.examples.push(Example {
                id: None,
                sentence: sentence.to_owned(),
                translation: Some(translation.to_owned()),
            });
            continue;
        }
        let parts: Vec<_> = line.split('|').collect();
        if parts.len() > 6 {
            return Err(format!(
                "Dòng {}: dùng từ | loại từ | IPA | nghĩa | nhóm | từ khóa.",
                index + 1
            )
            .into());
        }
        words.push(Entry {
            word: parts[0].to_owned(),
            pos: parts.get(1).copied().unwrap_or_default().to_owned(),
            ipa: parts.get(2).copied().unwrap_or_default().to_owned(),
            meaning: parts.get(3).copied().unwrap_or_default().to_owned(),
            keywords: parts.get(5).map(|value| (*value).to_owned()),
            note: None,
            lookup_count: None,
            suggestions_enabled: None,
            suggestion_history: Vec::new(),
            family_group: parts.get(4).map(|value| (*value).to_owned()),
            audio_file: None,
            examples: Vec::new(),
        });
    }
    Ok(words)
}

fn parse(args: &Import) -> AppResult<Backup> {
    let file_content;
    let content = if let Some(path) = &args.path {
        file_content = fs::read_to_string(path)?;
        file_content.as_str()
    } else {
        &args.content
    }
    .trim_start_matches('\u{feff}');

    let mut backup = match args.format {
        Format::Json => serde_json::from_str::<Backup>(content)
            .map_err(|error| format!("Không đọc được JSON: {error}"))?,
        Format::Text => Backup {
            version: version(),
            exported_at: None,
            words: parse_text(content)?,
            lists: Vec::new(),
            family_aliases: BTreeMap::new(),
            audio: BTreeMap::new(),
        },
    };
    if backup.version != "1.0" {
        return Err("File JSON phải dùng định dạng phiên bản 1.0.".into());
    }
    let mut seen = HashSet::new();
    let mut words = Vec::new();
    for (index, entry) in std::mem::take(&mut backup.words).into_iter().enumerate() {
        let entry =
            validate_entry(entry).map_err(|error| format!("Mục từ {}: {error}", index + 1))?;
        if !seen.insert((
            entry.word.to_ascii_lowercase(),
            entry.pos.to_ascii_lowercase(),
        )) {
            return Err(format!(
                "Mục từ {}: cặp {} ({}) bị lặp trong dữ liệu nhập.",
                index + 1,
                entry.word,
                entry.pos
            )
            .into());
        }
        words.push(entry);
    }
    backup.words = words;
    let groups: HashSet<&str> = backup
        .words
        .iter()
        .filter_map(|entry| entry.family_group.as_deref())
        .collect();
    for (alias, target) in &backup.family_aliases {
        if field(alias, "Tên nhóm thay thế", 160, true)? != *alias
            || !groups.contains(target.as_str())
            || (groups.contains(alias.as_str()) && alias != target)
        {
            return Err(format!("Liên kết nhóm {alias} → {target} không hợp lệ.").into());
        }
    }
    Ok(backup)
}

pub fn preview(db: &mut Connection, args: Import) -> AppResult<Value> {
    let backup = parse(&args)?;
    let tx = db.transaction()?;
    let mut conflicts = Vec::new();
    let mut count = 0;
    for word in &backup.words {
        if existing(&tx, word)?.is_some() {
            count += 1;
            if conflicts.len() < 12 {
                conflicts.push(json!({ "word": word.word, "pos": word.pos }));
            }
        }
    }
    tx.commit()?;
    Ok(
        json!({ "total": backup.words.len(), "added": backup.words.len() - count, "existing": count,
        "conflicts": conflicts }),
    )
}

fn scan_audio(directory: Option<&Path>) -> AppResult<HashMap<String, PathBuf>> {
    let mut result = HashMap::new();
    let Some(directory) = directory else {
        return Ok(result);
    };
    for item in fs::read_dir(directory)? {
        let item = item?;
        if !item.file_type()?.is_file() {
            continue;
        }
        let file_name = item.file_name();
        let name = file_name.to_string_lossy().to_lowercase();
        if name.ends_with(".mp3") && result.insert(name.clone(), item.path()).is_some() {
            return Err(format!("Thư mục có hai file MP3 cùng tên: {name}.").into());
        }
    }
    Ok(result)
}

fn store_audio(db: &Connection, original: &str, bytes: Vec<u8>) -> AppResult<String> {
    if bytes.len() > MAX_AUDIO {
        return Err(format!("{original} vượt quá 12 MiB.").into());
    }
    if bytes.len() < 3
        || !(bytes.starts_with(b"ID3") || (bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0))
    {
        return Err(format!("{original} không có định dạng MP3 hợp lệ.").into());
    }
    let name = format!("{:x}.mp3", Sha256::digest(&bytes));
    db.execute(
        "INSERT OR IGNORE INTO audio_assets(name, data) VALUES (?, ?)",
        params![name, bytes],
    )?;
    Ok(name)
}

fn import_audio(
    db: &Connection,
    entry: &Entry,
    files: &HashMap<String, PathBuf>,
    backup: &BTreeMap<String, String>,
) -> AppResult<Option<String>> {
    if let Some((name, encoded)) = entry
        .audio_file
        .as_ref()
        .and_then(|name| backup.get_key_value(name))
    {
        if encoded.len() > MAX_AUDIO.div_ceil(3) * 4 {
            return Err(format!("{name} vượt quá 12 MiB.").into());
        }
        let bytes = STANDARD
            .decode(encoded)
            .map_err(|_| format!("Dữ liệu mã hóa của {name} không hợp lệ."))?;
        return Ok(Some(store_audio(db, name, bytes)?));
    }

    let names = match entry.audio_file.as_ref() {
        Some(name) => vec![name.clone()],
        None => vec![
            format!("{}-{}.mp3", entry.word, entry.pos),
            format!("{}.mp3", entry.word),
        ],
    };
    for name in names {
        if let Some(path) = files.get(&name.to_lowercase()) {
            let mut bytes = Vec::new();
            File::open(path)?
                .take(MAX_AUDIO as u64 + 1)
                .read_to_end(&mut bytes)?;
            return Ok(Some(store_audio(db, &name, bytes)?));
        }
    }
    Ok(entry.audio_file.clone())
}

fn add_alias(db: &Connection, existing_name: &str, new_name: &str) -> AppResult<()> {
    db.execute(
        "INSERT OR IGNORE INTO family_groups(name, family_id)
         SELECT ?1, family_id FROM family_groups WHERE name = ?2",
        params![new_name, existing_name],
    )?;
    Ok(())
}

pub fn apply(db: &mut Connection, args: Import) -> AppResult<Value> {
    let mode = args
        .mode
        .as_ref()
        .ok_or("Hãy chọn cách xử lý các mục từ đã tồn tại.")?;
    let backup = parse(&args)?;
    let files = scan_audio(args.audio_dir.as_deref())?;
    let mut counts = Counts::default();
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;

    for (alias, primary) in &backup.family_aliases {
        add_alias(&tx, alias, primary)?;
    }

    for entry in &backup.words {
        let found = existing(&tx, entry)?;
        let audio =
            match (found, mode) {
                (None, _) => {
                    let audio = import_audio(&tx, entry, &files, &backup.audio)?;
                    let family = group(&tx, entry.family_group.as_deref())?;
                    let word_id = insert_word(&tx, entry, family.as_deref(), audio.as_deref())?;
                    study::restore_events(&tx, &word_id, &entry.suggestion_history)?;
                    counts.added += 1;
                    audio
                }
                (Some(_), Mode::Skip) => {
                    counts.skipped += 1;
                    continue;
                }
                (Some(word), Mode::Overwrite) => {
                    let audio = import_audio(&tx, entry, &files, &backup.audio)?;
                    tx.execute(
                    "UPDATE words SET ipa = ?, meaning = ?, audio_file = COALESCE(?, audio_file),
                     updated_at = ?, keywords = COALESCE(?, keywords), note = COALESCE(?, note),
                     lookup_count = COALESCE(?, lookup_count),
                     suggestions_enabled = COALESCE(?, suggestions_enabled) WHERE id = ?",
                    params![entry.ipa, entry.meaning, audio, now(), entry.keywords, entry.note,
                        entry.lookup_count, entry.suggestions_enabled, word.id],
                )?;
                    tx.execute("DELETE FROM examples WHERE word_id = ?", [&word.id])?;
                    insert_examples(&tx, &word.id, &entry.examples)?;
                    study::restore_events(&tx, &word.id, &entry.suggestion_history)?;
                    counts.overwritten += 1;
                    audio
                }
                (Some(word), Mode::Merge) => {
                    let previous: HashSet<_> = examples(&tx, &word.id)?
                        .iter()
                        .map(|example| example_key(&example.sentence))
                        .collect();
                    let mut added = 0;
                    let mut insert = tx.prepare(
                    "INSERT INTO examples(id, word_id, sentence, translation) VALUES (?, ?, ?, ?)",
                )?;
                    for example in &entry.examples {
                        if !previous.contains(&example_key(&example.sentence)) {
                            added += insert.execute(params![
                                crate::dictionary::id(),
                                word.id,
                                example.sentence,
                                example.translation,
                            ])?;
                        }
                    }
                    let family = match &word.family_id {
                        Some(id) => Some(id.clone()),
                        None => group(&tx, entry.family_group.as_deref())?,
                    };
                    if added > 0 || family != word.family_id {
                        tx.execute(
                            "UPDATE words SET family_id = ?, updated_at = ? WHERE id = ?",
                            params![family, now(), word.id],
                        )?;
                    }
                    counts.merged += 1;
                    continue;
                }
            };
        if let Some(audio) = audio {
            if tx
                .query_row(
                    "SELECT 1 FROM audio_assets WHERE name = ?",
                    [&audio],
                    |_| Ok(()),
                )
                .optional()?
                .is_some()
            {
                counts.audio += 1;
            }
        }
    }
    for (alias, primary) in &backup.family_aliases {
        add_alias(&tx, primary, alias)?;
    }
    lists::restore(&tx, &backup.lists)?;
    prune_audio(&tx)?;
    tx.commit()?;
    Ok(serde_json::to_value(counts)?)
}

pub fn export(db: &mut Connection, database: &Path, args: Export) -> AppResult<Value> {
    if args.path == database
        || (args.path.exists() && args.path.canonicalize()? == database.canonicalize()?)
    {
        return Err("Hãy chọn vị trí khác cho bản sao lưu JSON.".into());
    }
    let tx = db.transaction()?;
    let backup = read_backup(&tx)?;
    tx.commit()?;
    write_backup(&args.path, &backup, true)?;
    Ok(json!({ "total": backup.words.len(), "audio": backup.audio.len() }))
}

pub fn clear(db: &mut Connection, args: Clear) -> AppResult<Value> {
    if !matches!(args.confirmation.trim(), "XÓA" | "DELETE") {
        return Err("Nhập XÓA để xác nhận xóa từ điển.".into());
    }
    fs::create_dir_all(&args.directory)?;
    let target = args.directory.join(format!(
        "MTdic-backup-{}-{}.json",
        OffsetDateTime::now_utc().date(),
        crate::dictionary::id()
    ));
    db.pragma_update(None, "secure_delete", true)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let backup = read_backup(&tx)?;
    write_backup(&target, &backup, false).map_err(|error| {
        format!(
            "Không lưu được bản sao tại {}. Từ điển vẫn còn nguyên. {error}",
            target.display()
        )
    })?;
    tx.execute_batch("DELETE FROM word_lists; DELETE FROM words; DELETE FROM family_groups; DELETE FROM audio_assets;")?;
    tx.commit()?;
    Ok(json!({ "total": backup.words.len(), "path": target }))
}

fn read_backup(db: &Connection) -> AppResult<Backup> {
    let mut labels: HashMap<String, String> = HashMap::new();
    let mut aliases = BTreeMap::new();
    {
        let mut lookup = db.prepare(
            "SELECT name, family_id FROM family_groups
             WHERE EXISTS (SELECT 1 FROM words WHERE words.family_id = family_groups.family_id)
             ORDER BY name",
        )?;
        for row in lookup.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })? {
            let (name, family) = row?;
            let primary = labels.entry(family).or_insert_with(|| name.clone());
            if *primary != name {
                aliases.insert(name, primary.clone());
            }
        }
    }
    let mut words = Vec::new();
    {
        let mut query = db.prepare(&format!(
            "SELECT {WORD_COLUMNS} FROM words ORDER BY word, pos"
        ))?;
        for row in query.query_map([], StoredWord::from_row)? {
            let word = row?;
            let examples = examples(db, &word.id)?
                .into_iter()
                .map(|example| Example {
                    id: None,
                    ..example
                })
                .collect();
            words.push(Entry {
                word: word.word,
                pos: word.pos,
                ipa: word.ipa,
                meaning: word.meaning,
                keywords: (!word.keywords.is_empty()).then_some(word.keywords),
                note: Some(word.note),
                lookup_count: Some(word.lookup_count),
                suggestions_enabled: Some(word.suggestions_enabled),
                suggestion_history: study::events(db, &word.id)?,
                family_group: word
                    .family_id
                    .and_then(|family| labels.get(&family).cloned()),
                audio_file: word.audio_file,
                examples,
            });
        }
    }
    let mut audio = BTreeMap::new();
    {
        let mut query = db.prepare("SELECT name, data FROM audio_assets ORDER BY name")?;
        for row in query.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
        })? {
            let (name, data) = row?;
            audio.insert(name, STANDARD.encode(data));
        }
    }
    Ok(Backup {
        version: version(),
        exported_at: Some(OffsetDateTime::now_utc().format(&Rfc3339)?),
        words,
        family_aliases: aliases,
        lists: lists::backup(db)?,
        audio,
    })
}

fn write_backup(path: &Path, backup: &Backup, overwrite: bool) -> AppResult<()> {
    let parent = path.parent().ok_or("Đường dẫn lưu không hợp lệ.")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut writer = BufWriter::new(temporary.as_file_mut());
        serde_json::to_writer_pretty(&mut writer, backup)?;
        writer.write_all(b"\n")?;
        writer.flush()?;
    }
    temporary.as_file().sync_all()?;
    if overwrite {
        temporary.persist(path)?;
    } else {
        temporary.persist_noclobber(path)?;
        File::open(parent)?.sync_all()?;
    }
    Ok(())
}
