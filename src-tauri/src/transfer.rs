mod archive;
mod snapshot;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::{lists, study};

use crate::dictionary::{
    examples, existing, field, group, insert_examples, insert_word, merge_entries,
    now, prune_audio, set_usages, usages, validate_entry, AppResult, Entry, Example, StoredWord,
    WORD_COLUMNS,
};

const MAX_AUDIO: usize = 12 * 1024 * 1024;

fn version() -> String {
    "1.0".to_owned()
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Deserialize, Serialize)]
struct Backup {
    #[serde(default = "version")]
    version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exported_at: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    dictionary_only: bool,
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
    Zip,
    Audio,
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
    #[serde(default)]
    replace_all: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ExportScope {
    Dictionary,
    Full,
}

#[derive(Deserialize)]
pub struct Export {
    path: PathBuf,
    scope: Option<ExportScope>,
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
                usage_id: None,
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
            usages: Vec::new(),
        });
    }
    Ok(words)
}

fn parse(args: &Import, zip: Option<&mut archive::Source>) -> AppResult<Backup> {
    let file_content;
    let content = if let Some(zip) = zip {
        file_content = String::from_utf8(zip.dictionary()?)?;
        file_content.as_str()
    } else if let Some(path) = &args.path {
        file_content = fs::read_to_string(path)?;
        file_content.as_str()
    } else {
        &args.content
    }
    .trim_start_matches('\u{feff}');

    let mut backup = match args.format {
        Format::Zip | Format::Json => serde_json::from_str::<Backup>(content)
            .map_err(|error| format!("Không đọc được JSON: {error}"))?,
        Format::Text => Backup {
            version: version(),
            exported_at: None,
            dictionary_only: false,
            words: parse_text(content)?,
            lists: Vec::new(),
            family_aliases: BTreeMap::new(),
            audio: BTreeMap::new(),
        },
        Format::Audio => return Err("Định dạng nhập không được hỗ trợ.".into()),
    };
    if backup.version != "1.0" {
        return Err("File JSON phải dùng định dạng phiên bản 1.0.".into());
    }
    let mut indices = HashMap::<String, usize>::new();
    let mut words = Vec::<Entry>::new();
    let mut groups = HashSet::new();
    for (index, entry) in std::mem::take(&mut backup.words).into_iter().enumerate() {
        let entry =
            validate_entry(entry).map_err(|error| format!("Mục từ {}: {error}", index + 1))?;
        if let Some(group) = &entry.family_group {
            groups.insert(group.clone());
        }
        let key = entry.word.to_ascii_lowercase();
        if let Some(&position) = indices.get(&key) {
            merge_entries(&mut words[position], entry);
        } else {
            indices.insert(key, words.len());
            words.push(entry);
        }
    }
    backup.words = words;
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

fn open_zip(args: &Import) -> AppResult<Option<archive::Source>> {
    if matches!(args.format, Format::Zip) {
        let path = args.path.as_deref().ok_or("Hãy chọn tệp ZIP.")?;
        Ok(Some(archive::Source::zip(path)?))
    } else {
        Ok(None)
    }
}

pub fn preview(db: &mut Connection, args: Import) -> AppResult<Value> {
    if matches!(args.format, Format::Audio) {
        let count = audio_only(db, &args, false)?;
        return Ok(
            json!({ "total": 0, "added": 0, "existing": 0, "conflicts": [], "audio": count }),
        );
    }
    let mut zip = open_zip(&args)?;
    if let Some(source) = &mut zip {
        if let Some(manifest) = snapshot::manifest(source)? {
            return Ok(json!({
                "full_backup": true, "total": manifest.total, "audio": manifest.audio,
                "added": 0, "existing": 0, "conflicts": [],
            }));
        }
    }
    let backup = parse(&args, zip.as_mut())?;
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

fn validate_mp3(original: &str, bytes: &[u8]) -> AppResult<()> {
    if bytes.len() > MAX_AUDIO {
        return Err(format!("{original} vượt quá 12 MiB.").into());
    }
    if bytes.len() < 3
        || !(bytes.starts_with(b"ID3") || (bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0))
    {
        return Err(format!("{original} không có định dạng MP3 hợp lệ.").into());
    }
    Ok(())
}

fn store_audio(db: &Connection, original: &str, bytes: Vec<u8>) -> AppResult<String> {
    validate_mp3(original, &bytes)?;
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

    if let Some((name, path)) =
        find_audio(&entry.word, &entry.pos, entry.audio_file.as_deref(), files)
    {
        return Ok(Some(store_audio(db, &name, read_mp3(path)?)?));
    }
    Ok(entry.audio_file.clone())
}

fn find_audio<'a>(
    word: &str,
    pos: &str,
    explicit: Option<&str>,
    files: &'a HashMap<String, PathBuf>,
) -> Option<(String, &'a Path)> {
    explicit
        .map(str::to_owned)
        .into_iter()
        .chain(std::iter::once(format!("{word}-{pos}.mp3")))
        .chain(pos.split(',').map(str::trim).filter(|part| !part.is_empty() && *part != pos)
            .map(|part| format!("{word}-{part}.mp3")))
        .chain(std::iter::once(format!("{word}.mp3")))
        .find_map(|name| {
            files
                .get(&name.to_lowercase())
                .map(|path| (name, path.as_path()))
        })
}

fn read_mp3(path: &Path) -> AppResult<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_AUDIO as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn audio_only(db: &Connection, args: &Import, apply: bool) -> AppResult<usize> {
    if let Some(directory) = &args.audio_dir {
        let mut folder = archive::Source::folder(directory)?;
        let count = if apply {
            archive::import(db, &mut folder, &HashSet::new(), &Mode::Overwrite)?
        } else {
            archive::count_matching(db, &mut folder)?
        };
        if let Some(count) = count {
            return Ok(count);
        }
    }

    let files = if let Some(path) = &args.path {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| name.to_ascii_lowercase().ends_with(".mp3"))
            .ok_or("Hãy chọn tệp MP3.")?;
        HashMap::from([(name.to_lowercase(), path.clone())])
    } else if args.audio_dir.is_some() {
        scan_audio(args.audio_dir.as_deref())?
    } else {
        return Err("Hãy chọn tệp hoặc thư mục MP3.".into());
    };

    let mut query = db.prepare("SELECT id, word, pos, audio_file FROM words")?;
    let mut rows = query.query([])?;
    let mut count = 0;
    let mut imported = HashMap::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let word: String = row.get(1)?;
        let pos: String = row.get(2)?;
        let explicit: Option<String> = row.get(3)?;
        if let Some((name, path)) = find_audio(&word, &pos, explicit.as_deref(), &files) {
            if apply {
                let asset = match imported.get(path) {
                    Some(asset) => asset,
                    None => {
                        let asset = store_audio(db, &name, read_mp3(path)?)?;
                        imported.entry(path.to_path_buf()).or_insert(asset)
                    }
                };
                db.execute(
                    "UPDATE words SET audio_file = ? WHERE id = ?",
                    params![asset, id],
                )?;
            }
            count += 1;
        }
    }
    Ok(count)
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
    if matches!(args.format, Format::Audio) {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let counts = Counts {
            audio: audio_only(&tx, &args, true)?,
            ..Counts::default()
        };
        prune_audio(&tx)?;
        tx.commit()?;
        return Ok(serde_json::to_value(counts)?);
    }

    let mut zip = open_zip(&args)?;
    if let Some(source) = &mut zip {
        if let Some(manifest) = snapshot::manifest(source)? {
            if !args.replace_all {
                return Err("Hãy xác nhận thay thế toàn bộ dữ liệu để khôi phục bản sao lưu.".into());
            }
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            snapshot::restore(&tx, source, &manifest)?;
            tx.commit()?;
            return Ok(serde_json::to_value(Counts {
                added: manifest.total,
                audio: manifest.audio,
                ..Counts::default()
            })?);
        }
    }
    if args.replace_all {
        return Err("Bản sao lưu toàn bộ không hợp lệ.".into());
    }
    let mode = args
        .mode
        .as_ref()
        .ok_or("Hãy chọn cách xử lý các mục từ đã tồn tại.")?;
    let backup = parse(&args, zip.as_mut())?;
    let restoring_zip = zip.is_some();
    let mut audio_source = match zip {
        Some(zip) => Some(zip),
        None => args
            .audio_dir
            .as_deref()
            .map(archive::Source::folder)
            .transpose()?,
    };
    let files = scan_audio(args.audio_dir.as_deref())?;
    let mut counts = Counts::default();
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;

    for (alias, primary) in &backup.family_aliases {
        add_alias(&tx, alias, primary)?;
    }

    let mut conflicts = HashSet::new();
    for entry in &backup.words {
        let found = existing(&tx, entry)?;
        if found.is_some() {
            conflicts.insert(entry.word.to_ascii_lowercase());
        }
        let audio = match (found, mode) {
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
                let mut audio = import_audio(&tx, entry, &files, &backup.audio)?;
                if (!restoring_zip || backup.dictionary_only) && !has_asset(&tx, audio.as_deref())? {
                    audio = word.audio_file.or(audio);
                }
                let family = if restoring_zip {
                    group(&tx, entry.family_group.as_deref())?
                } else {
                    word.family_id
                };
                let pos = if !restoring_zip && entry.pos.is_empty() {
                    &word.pos
                } else {
                    &entry.pos
                };
                tx.execute(
                    "UPDATE words SET pos = ?, ipa = ?, meaning = ?, audio_file = ?, family_id = ?,
                     updated_at = ?, keywords = COALESCE(?, keywords), note = COALESCE(?, note),
                     lookup_count = COALESCE(?, lookup_count),
                     suggestions_enabled = COALESCE(?, suggestions_enabled) WHERE id = ?",
                    params![
                        pos,
                        entry.ipa,
                        entry.meaning,
                        audio,
                        family,
                        now(),
                        entry.keywords,
                        entry.note,
                        entry.lookup_count,
                        entry.suggestions_enabled,
                        word.id
                    ],
                )?;
                set_usages(&tx, &word.id, &entry.usages)?;
                tx.execute("DELETE FROM examples WHERE word_id = ?", [&word.id])?;
                insert_examples(&tx, &word.id, &entry.examples)?;
                study::restore_events(&tx, &word.id, &entry.suggestion_history)?;
                counts.overwritten += 1;
                audio
            }
            (Some(word), Mode::Merge) => {
                let mut merged = backup_entry(&tx, &word, None, false)?;
                let previous_examples = merged.examples.clone();
                let family = match &word.family_id {
                    Some(id) => Some(id.clone()),
                    None => group(&tx, entry.family_group.as_deref())?,
                };
                let previous_usages = merged.usages.clone();
                merge_entries(&mut merged, entry.clone());
                for (before, after) in previous_examples.iter().zip(&merged.examples) {
                    if before.translation != after.translation {
                        tx.execute(
                            "UPDATE examples SET translation = ? WHERE id = ? AND word_id = ?",
                            params![after.translation, after.id, word.id],
                        )?;
                    }
                }
                insert_examples(&tx, &word.id, &merged.examples[previous_examples.len()..])?;
                if merged.examples != previous_examples || family != word.family_id
                    || merged.pos != word.pos || merged.usages != previous_usages
                {
                    tx.execute(
                        "UPDATE words SET pos = ?, meaning = ?, family_id = ?, updated_at = ? WHERE id = ?",
                        params![merged.pos, merged.meaning, family, now(), word.id],
                    )?;
                    set_usages(&tx, &word.id, &merged.usages)?;
                }
                counts.merged += 1;
                continue;
            }
        };
        if has_asset(&tx, audio.as_deref())? {
            counts.audio += 1;
        }
    }
    if let Some(source) = &mut audio_source {
        counts.audio += archive::import(&tx, source, &conflicts, mode)?.unwrap_or_default();
    }
    for (alias, primary) in &backup.family_aliases {
        add_alias(&tx, primary, alias)?;
    }
    lists::restore(&tx, &backup.lists)?;
    prune_audio(&tx)?;
    tx.commit()?;
    Ok(serde_json::to_value(counts)?)
}

fn has_asset(db: &Connection, name: Option<&str>) -> AppResult<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM audio_assets WHERE name = ?)",
        [name],
        |row| row.get(0),
    )?)
}

fn data_directory(database: &Path) -> AppResult<&Path> {
    database
        .parent()
        .ok_or_else(|| "Đường dẫn lưu không hợp lệ.".into())
}

pub fn export(db: &mut Connection, database: &Path, args: Export) -> AppResult<Value> {
    if args.path == database
        || (args.path.exists() && args.path.canonicalize()? == database.canonicalize()?)
    {
        return Err("Hãy chọn vị trí khác cho bản sao lưu ZIP.".into());
    }
    let tx = db.transaction()?;
    let data = data_directory(database)?;
    let (total, audio) = match args.scope {
        Some(ExportScope::Full) => {
            let backup = snapshot::write(&args.path, &tx, data, true)?;
            (backup.total, backup.audio)
        }
        scope => {
            let mut backup = read_backup(&tx, matches!(scope, Some(ExportScope::Dictionary)))?;
            let audio = archive::write(&args.path, &tx, data, &mut backup, true)?;
            (backup.words.len(), audio)
        }
    };
    tx.commit()?;
    Ok(json!({ "total": total, "audio": audio }))
}

pub fn clear(db: &mut Connection, database: &Path, args: Clear) -> AppResult<Value> {
    if !matches!(args.confirmation.trim(), "XÓA" | "DELETE") {
        return Err("Nhập XÓA để xác nhận xóa từ điển.".into());
    }
    fs::create_dir_all(&args.directory)?;
    let target = args.directory.join(format!(
        "MTdic-backup-{}-{}.zip",
        OffsetDateTime::now_utc().date(),
        crate::dictionary::id()
    ));
    db.pragma_update(None, "secure_delete", true)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let backup = snapshot::write(&target, &tx, data_directory(database)?, false).map_err(
        |error| {
            format!(
                "Không lưu được bản sao tại {}. Từ điển vẫn còn nguyên. {error}",
                target.display()
            )
        },
    )?;
    tx.execute_batch(
        "DELETE FROM word_lists; DELETE FROM words; DELETE FROM family_groups;
                      DELETE FROM audio_assets; DELETE FROM pronunciation_audio;",
    )?;
    tx.commit()?;
    Ok(json!({ "total": backup.total, "path": target }))
}

fn backup_entry(
    db: &Connection,
    word: &StoredWord,
    family_group: Option<String>,
    personal: bool,
) -> AppResult<Entry> {
    Ok(Entry {
        word: word.word.clone(),
        pos: word.pos.clone(),
        ipa: word.ipa.clone(),
        meaning: word.meaning.clone(),
        keywords: personal.then(|| word.keywords.clone()),
        note: personal.then(|| word.note.clone()),
        lookup_count: personal.then_some(word.lookup_count),
        suggestions_enabled: personal.then_some(word.suggestions_enabled),
        suggestion_history: if personal { study::events(db, &word.id)? } else { Vec::new() },
        family_group,
        audio_file: word.audio_file.clone(),
        examples: examples(db, &word.id)?,
        usages: usages(db, &word.id)?,
    })
}

fn read_backup(db: &Connection, dictionary_only: bool) -> AppResult<Backup> {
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
            let family_group = word.family_id.as_ref().and_then(|family| labels.get(family).cloned());
            let mut entry = backup_entry(db, &word, family_group, !dictionary_only)?;
            for example in &mut entry.examples {
                example.id = None;
            }
            words.push(entry);
        }
    }
    Ok(Backup {
        version: version(),
        exported_at: Some(OffsetDateTime::now_utc().format(&Rfc3339)?),
        dictionary_only,
        words,
        family_aliases: aliases,
        lists: if dictionary_only { Vec::new() } else { lists::backup(db)? },
        audio: BTreeMap::new(),
    })
}

pub(crate) fn import_colab_audio(
    db: &mut Connection,
    path: &Path,
    cache: &crate::kokoro::Cache,
) -> AppResult<usize> {
    let mut source = archive::Source::zip(path)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let imported = archive::import_colab_audio(&tx, &mut source, cache)?;
    tx.commit()?;
    Ok(imported)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary;

    #[test]
    fn restores_zip_and_its_parts_without_generating_audio() -> AppResult<()> {
        let root = tempfile::tempdir()?;
        let source = root.path().join("source/dictionary.sqlite3");
        let target = root.path().join("target/dictionary.sqlite3");
        let archive_path = root.path().join("backup.zip");
        let mp3_path = root.path().join("zz-portable-sound.mp3");
        let attached = b"ID3attached";
        fs::write(&mp3_path, attached)?;
        dictionary::run(
            &source,
            "apply_import",
            json!({
                "format": "json", "mode": "overwrite",
                "content": json!({
                    "words": [
                        {"word": "zz-portable-sound", "note": "A note",
                         "usages": [{"id": "first", "meaning": "Nghĩa đầu"}, {"id": "second", "meaning": "Nghĩa sau"}],
                         "examples": [
                            {"usage_id": "first", "sentence": "This is a portable example."},
                            {"usage_id": "first", "sentence": "Another example."},
                            {"usage_id": "second", "sentence": "Another example.", "translation": "Một cách dùng khác."}
                         ]},
                        {"word": "zz-no-sound"}
                    ],
                    "lists": [{"name": "Portable list", "study_date": "2026-12-13",
                        "words": [{"word": "zz-portable-sound", "note": "Practice in context.", "reviewed_at": 1797091200}]}]
                }).to_string()
            }),
        )?;
        assert_eq!(
            dictionary::run(
                &source,
                "apply_import",
                json!({
                    "format": "audio", "path": mp3_path
                })
            )?["audio"],
            1
        );

        let sentence = "This is a portable example.";
        let cache_dir = source
            .parent()
            .unwrap()
            .join("pronunciation/kokoro-v1-af-heart");
        fs::create_dir_all(&cache_dir)?;
        let mut generated = vec![0; 256];
        generated[..3].copy_from_slice(b"ID3");
        let generated_word = "zz-generated-word";
        dictionary::run(
            &source,
            "apply_import",
            json!({
                "format": "text", "mode": "skip", "content": generated_word
            }),
        )?;
        for text in [sentence, generated_word] {
            fs::write(
                cache_dir.join(format!("{:x}.mp3", Sha256::digest(text))),
                &generated,
            )?;
        }

        let exported = dictionary::run(&source, "export", json!({"path": archive_path}))?;
        assert_eq!(exported["audio"], 3);
        let mut archive = zip::ZipArchive::new(File::open(&archive_path)?)?;
        assert!(archive.by_name("README.txt").is_ok());
        assert!(archive
            .file_names()
            .filter_map(Result::ok)
            .any(|name| name.starts_with("audio/examples/") && name.ends_with(".mp3")));
        let extracted = root.path().join("extracted");
        archive.extract(&extracted)?;

        let blank_mp3 = root.path().join("zz-no-sound.mp3");
        fs::write(&blank_mp3, attached)?;
        dictionary::run(
            &target,
            "apply_import",
            json!({
                "format": "text", "mode": "skip", "content": "zz-no-sound"
            }),
        )?;
        dictionary::run(
            &target,
            "apply_import",
            json!({"format": "audio", "path": blank_mp3}),
        )?;
        let restored = dictionary::run(
            &target,
            "apply_import",
            json!({
                "format": "zip", "mode": "overwrite", "path": archive_path
            }),
        )?;
        assert_eq!(restored["audio"], 3);

        let db = dictionary::prepare(&target)?;
        let (word, id, note): (String, String, String) = db.query_row(
            "SELECT word, id, note FROM words WHERE word = 'zz-portable-sound'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        assert_eq!(note, "A note");
        let restored_examples = examples(&db, &id)?;
        assert_eq!(restored_examples.iter().map(|example| example.usage_id.as_deref()).collect::<Vec<_>>(),
            [Some("first"), Some("first"), Some("second")]);
        let lookup: String = db.query_row(
            "SELECT id FROM examples WHERE word_id = ? AND sentence = ?",
            params![id, sentence],
            |row| row.get(0),
        )?;
        for (example, expected) in [
            (Some(lookup), generated.as_slice()),
            (None, attached.as_slice()),
        ] {
            let response = dictionary::run(
                &target,
                "pronounce",
                json!({"id": id, "example_id": example}),
            )?;
            assert_eq!(
                STANDARD.decode(response["data"].as_str().unwrap())?,
                expected
            );
        }
        let generated_word_id: String = db.query_row(
            "SELECT id FROM words WHERE word = ?",
            [generated_word],
            |row| row.get(0),
        )?;
        let response = dictionary::run(&target, "pronounce", json!({"id": generated_word_id}))?;
        assert_eq!(
            STANDARD.decode(response["data"].as_str().unwrap())?,
            generated
        );
        assert_eq!(
            db.query_row(
                "SELECT audio_file IS NULL FROM words WHERE word = 'zz-no-sound'",
                [],
                |row| row.get::<_, bool>(0)
            )?,
            true
        );
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM word_lists WHERE name = 'Portable list'",
                [],
                |row| row.get::<_, i64>(0)
            )?,
            1
        );

        let partial = root.path().join("partial/dictionary.sqlite3");
        dictionary::run(
            &partial,
            "apply_import",
            json!({
                "format": "json", "mode": "overwrite", "path": extracted.join("dictionary.json")
            }),
        )?;
        let audio_dir = extracted.join("audio");
        let preview = dictionary::run(
            &partial,
            "preview_import",
            json!({"format": "audio", "audio_dir": audio_dir}),
        )?;
        assert_eq!(preview["audio"], 3);
        let imported = dictionary::run(
            &partial,
            "apply_import",
            json!({"format": "audio", "audio_dir": audio_dir}),
        )?;
        assert_eq!(imported["audio"], 3);
        let db = dictionary::prepare(&partial)?;
        let bytes: Vec<u8> = db.query_row(
            "SELECT data FROM audio_assets JOIN words ON audio_assets.name = words.audio_file WHERE word = ?",
            [&word], |row| row.get(0)
        )?;
        assert_eq!(bytes, attached);
        for database in [&target, &partial] {
            let db = dictionary::prepare(database)?;
            let restored: (String, String, i64) = db.query_row(
                "SELECT l.study_date, i.note, i.reviewed_at
                 FROM word_lists l JOIN word_list_items i ON i.list_id=l.id WHERE l.name='Portable list'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
            assert_eq!(restored, ("2026-12-13".into(), "Practice in context.".into(), 1797091200));
        }
        let imported = db.query_row("SELECT id FROM words WHERE word = ?", [&word], |row| row.get::<_, String>(0))?;
        let imported_examples = examples(&db, &imported)?;
        assert_eq!(imported_examples.iter().map(|example| example.usage_id.as_deref()).collect::<Vec<_>>(),
            [Some("first"), Some("first"), Some("second")]);
        Ok(())
    }
}
