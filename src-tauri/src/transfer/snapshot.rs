use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
};

use rusqlite::{params_from_iter, types::Value as SqlValue, Connection};
use serde::{Deserialize, Serialize};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

use super::{archive, validate_mp3, AppResult, MAX_AUDIO};
use crate::kokoro::Cache;

const MANIFEST: &str = "mtdic-backup.json";
const VERSION: u32 = 3;
const MAX_TABLE: u64 = 256 * 1024 * 1024;
const INVALID: &str = "Bản sao lưu toàn bộ không hợp lệ.";
const LARGE_TABLE: &str = "Tệp JSON vượt quá 256 MiB.";
const GUIDE: &str = "MTdic — Bản sao lưu toàn bộ / Full backup

Nhập trong Dữ liệu → Nhập dữ liệu → ZIP để khôi phục dữ liệu và cài đặt.
Restore your data and preferences under Data → Import data → ZIP.
";

// Insert parent records before children and delete them in reverse order.
const TABLES: &[(&str, &str)] = &[
    ("family_groups", "name, family_id"),
    ("audio_assets", "name, data"),
    (
        "words",
        "id, word, pos, ipa, meaning, keywords, family_id, audio_file, created_at, updated_at, note, lookup_count, suggestions_enabled, usages",
    ),
    ("examples", "id, word_id, sentence, translation, usage_id"),
    ("study_suggestions", "batch_id, word_id, suggested_at, position"),
    ("word_lists", "id, name, description, created_at, study_date"),
    ("word_list_items", "list_id, word_id, added_at, note, reviewed_at"),
    ("app_preferences", "key, value"),
    ("pronunciation_audio", "text, data"),
];

#[derive(Deserialize, Serialize)]
pub(super) struct Manifest {
    version: u32,
    pub total: usize,
    pub audio: usize,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Cell {
    Null,
    Integer(i64),
    Text(String),
    Audio { clip: usize },
}

fn json_options() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

fn table_path(table: &str) -> String {
    format!("state/{table}.json")
}

fn audio_path(table: &str, clip: usize) -> String {
    format!("audio/{table}/{clip}.mp3")
}

pub(super) fn manifest(source: &mut archive::Source) -> AppResult<Option<Manifest>> {
    let Some(bytes) = source.bytes(MANIFEST, 4096, INVALID)? else {
        return Ok(None);
    };
    let manifest: Manifest = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    if !(1..=VERSION).contains(&manifest.version) {
        return Err("Phiên bản bản sao lưu toàn bộ chưa được hỗ trợ.".into());
    }
    Ok(Some(manifest))
}

fn write_audio(
    zip: &mut ZipWriter<&mut File>,
    table: &str,
    clip: usize,
    source: impl Read,
) -> AppResult<Cell> {
    let path = audio_path(table, clip);
    zip.start_file(&path, SimpleFileOptions::default())?;
    if io::copy(&mut source.take(MAX_AUDIO as u64 + 1), zip)? > MAX_AUDIO as u64 {
        return Err(format!("{path} vượt quá 12 MiB.").into());
    }
    Ok(Cell::Audio { clip })
}

pub(super) fn write(
    destination: &Path,
    db: &Connection,
    data: &Path,
    overwrite: bool,
) -> AppResult<Manifest> {
    archive::write_zip(destination, overwrite, |zip| {
        let mut manifest = Manifest { version: VERSION, total: 0, audio: 0 };
        zip.start_file("README.txt", json_options())?;
        zip.write_all(GUIDE.as_bytes())?;

        for &(table, columns) in TABLES {
            let mut statement = db.prepare(&format!("SELECT {columns} FROM {table} ORDER BY rowid"))?;
            let column_count = statement.column_count();
            let mut rows = statement.query([])?;
            let mut records = Vec::new();
            while let Some(row) = rows.next()? {
                let record = (0..column_count)
                    .map(|column| -> AppResult<Cell> {
                        Ok(match row.get::<_, SqlValue>(column)? {
                            SqlValue::Null => Cell::Null,
                            SqlValue::Integer(value) => Cell::Integer(value),
                            SqlValue::Text(value) => Cell::Text(value),
                            SqlValue::Blob(bytes) => {
                                manifest.audio += 1;
                                write_audio(zip, table, manifest.audio, bytes.as_slice())?
                            }
                            SqlValue::Real(_) => return Err(INVALID.into()),
                        })
                    })
                    .collect::<AppResult<Vec<_>>>()?;
                records.push(record);
            }
            if table == "words" {
                manifest.total = records.len();
            }
            if table == "pronunciation_audio" {
                let cache = Cache::new(data);
                let mut statement = db.prepare(
                    "SELECT text FROM (
                        SELECT word COLLATE BINARY AS text FROM words
                        UNION SELECT sentence FROM examples
                    ) WHERE text NOT IN (SELECT text FROM pronunciation_audio)",
                )?;
                let texts = statement.query_map([], |row| row.get::<_, String>(0))?;
                for text in texts {
                    let text = text?;
                    if let Some(file) = cache.open(&text)? {
                        manifest.audio += 1;
                        let clip = write_audio(zip, table, manifest.audio, file)?;
                        records.push(vec![Cell::Text(text), clip]);
                    }
                }
            }
            let contents = serde_json::to_vec(&records)?;
            if contents.len() as u64 > MAX_TABLE {
                return Err(LARGE_TABLE.into());
            }
            zip.start_file(table_path(table), json_options())?;
            zip.write_all(&contents)?;
        }
        zip.start_file(MANIFEST, json_options())?;
        serde_json::to_writer(&mut *zip, &manifest)?;
        Ok(manifest)
    })
}

pub(super) fn restore(
    db: &Connection,
    source: &mut archive::Source,
    manifest: &Manifest,
) -> AppResult<()> {
    for &(table, _) in TABLES.iter().rev() {
        db.execute(&format!("DELETE FROM {table}"), [])?;
    }
    let mut audio = 0;
    for &(table, columns) in TABLES {
        let bytes = source.bytes(&table_path(table), MAX_TABLE, LARGE_TABLE)?.ok_or(INVALID)?;
        let records: Vec<Vec<Cell>> = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
        let column_count = columns.split(',').count();
        if table == "words" && records.len() != manifest.total {
            return Err(INVALID.into());
        }
        let bind = vec!["?"; column_count].join(", ");
        let mut insert = db.prepare(&format!("INSERT INTO {table}({columns}) VALUES ({bind})"))?;
        for mut record in records {
            if manifest.version == 1 && table == "examples" && record.len() == column_count - 1 {
                record.push(Cell::Null);
            }
            if manifest.version < 3 {
                match table {
                    "word_lists" if record.len() == column_count - 1 => record.push(Cell::Null),
                    "word_list_items" if record.len() == column_count - 2 => {
                        record.extend([Cell::Text(String::new()), Cell::Null]);
                    }
                    _ => {}
                }
            }
            if record.len() != column_count {
                return Err(INVALID.into());
            }
            let values = record
                .into_iter()
                .enumerate()
                .map(|(column, value)| -> AppResult<SqlValue> {
                    let audio_column = column == 1 && matches!(table, "audio_assets" | "pronunciation_audio");
                    if audio_column {
                        audio += 1;
                        let Cell::Audio { clip } = value else {
                            return Err(INVALID.into());
                        };
                        if clip != audio || clip > manifest.audio {
                            return Err(INVALID.into());
                        }
                        let path = audio_path(table, clip);
                        let data = source.bytes(&path, MAX_AUDIO as u64, INVALID)?.ok_or(INVALID)?;
                        validate_mp3(&path, &data)?;
                        return Ok(SqlValue::Blob(data));
                    }
                    Ok(match value {
                        Cell::Null => SqlValue::Null,
                        Cell::Integer(value) => SqlValue::Integer(value),
                        Cell::Text(value) => SqlValue::Text(value),
                        Cell::Audio { .. } => return Err(INVALID.into()),
                    })
                })
                .collect::<AppResult<Vec<_>>>()?;
            insert.execute(params_from_iter(values))?;
        }
    }
    if audio != manifest.audio {
        return Err(INVALID.into());
    }
    if manifest.version == 1 {
        crate::dictionary::migrate_legacy_usages(db)?;
    }
    Ok(())
}
