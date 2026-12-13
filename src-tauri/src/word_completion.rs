use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::PathBuf,
};

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    dictionary::{examples, field, AppResult, Example, StoredWord, WORD_COLUMNS},
    word_management::{add_family, apply_changes, Change, SaveWord},
};

const FIELDS: [&str; 7] = [
    "pos",
    "ipa",
    "meaning",
    "keywords",
    "example",
    "translation",
    "family",
];
const MISSING_EXAMPLE: &str = "NOT EXISTS (
    SELECT 1 FROM examples e WHERE e.word_id = w.id AND NOT is_blank(e.sentence)
)";
const MISSING_FAMILY: &str = "NOT EXISTS (
    SELECT 1 FROM words r WHERE r.family_id = w.family_id AND r.id != w.id
)";

const GUIDE_VI: &str = "# MTdic · Mẫu bổ sung mục từ
# Giữ nguyên word và key_pos (mặt chữ và loại từ hiện tại). key_pos: \"\" là chưa có loại từ.
# Điền các trường được liệt kê sau dấu hai chấm. Bỏ trống các trường bạn muốn điền sau.
# pos = loại từ (n, v, adj, adv...); ipa = phiên âm; meaning = nghĩa tiếng Việt.
# keywords = từ khóa, cụm từ hoặc đoạn ngắn tiếng Anh và/hoặc tiếng Việt.
# example = câu tiếng Anh; translation = bản dịch tiếng Việt (tùy chọn).
# family = họ từ. Ghi một từ mỗi dòng, dùng từ | loại từ nếu cần phân biệt mục trùng.
# Để viết nhiều dòng trong cùng một trường, thêm hai dấu cách ở đầu mỗi dòng tiếp theo.
# Ví dụ hai dòng họ từ:
# family: prove | v
#   proof | n
# Dán văn bản đã điền hoặc mở tệp TXT trong Quản lý từ → Bổ sung hàng loạt.\n";

const GUIDE_EN: &str = "# MTdic · Word completion template
# Keep word and key_pos (the current headword and part of speech). key_pos: \"\" means no part of speech.
# Fill the listed fields after the colon. Leave fields blank to fill them later.
# pos = part of speech (n, v, adj, adv...); ipa = phonetic spelling; meaning = Vietnamese meaning.
# keywords = keywords, phrases or a short paragraph in English and/or Vietnamese.
# example = English sentence; translation = optional Vietnamese translation.
# family = word family. Enter one word per line, with word | part of speech to distinguish entries.
# To add multiple lines to a field, start each continuation line with two spaces.
# Example with two related words:
# family: prove | v
#   proof | n
# Paste your completed text or open your TXT file in Manage words → Bulk completion.\n";

#[derive(Deserialize)]
pub struct Template {
    language: Option<String>,
}

pub fn template(db: &Connection, args: Template) -> AppResult<Value> {
    let mut content = if args.language.as_deref() == Some("en") {
        GUIDE_EN
    } else {
        GUIDE_VI
    }
    .to_owned();
    let mut statement = db.prepare(&format!(
        "SELECT w.word, w.pos, is_blank(w.pos), is_blank(w.ipa), is_blank(w.meaning),
                is_blank(w.keywords), {MISSING_EXAMPLE}, {MISSING_FAMILY}
         FROM words w ORDER BY w.word, w.pos, w.id",
    ))?;
    let mut rows = statement.query([])?;
    let mut total = 0;
    while let Some(row) = rows.next()? {
        let missing_example = row.get::<_, bool>(6)?;
        let missing: [bool; 7] = [
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
            missing_example,
            missing_example,
            row.get(7)?,
        ];
        if !missing.iter().any(|flag| *flag) {
            continue;
        }
        let word = serde_json::to_string(row.get_ref(0)?.as_str()?)?;
        let pos = serde_json::to_string(row.get_ref(1)?.as_str()?)?;
        content.push_str(&format!("\nword: {word}\nkey_pos: {pos}\n"));
        for (name, missing) in FIELDS.into_iter().zip(missing) {
            if missing {
                content.push_str(name);
                content.push_str(":\n");
            }
        }
        total += 1;
    }
    Ok(json!({ "content": content, "total": total }))
}

#[derive(Deserialize)]
pub struct TextFile {
    path: PathBuf,
}

pub fn read(args: TextFile) -> AppResult<Value> {
    Ok(json!(fs::read_to_string(args.path)?))
}

#[derive(Deserialize)]
pub struct Export {
    path: PathBuf,
    content: String,
}

pub fn export(args: Export) -> AppResult<Value> {
    let mut path = args.path;
    let add_extension = path.extension().is_none();
    match path.extension() {
        None => {
            path.set_extension("txt");
        }
        Some(extension) if extension.eq_ignore_ascii_case("txt") => {}
        Some(_) => return Err("Hãy chọn tên tệp có đuôi .txt.".into()),
    }
    let parent = path.parent().ok_or("Đường dẫn lưu không hợp lệ.")?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(args.content.as_bytes())?;
    file.as_file().sync_all()?;
    if add_extension {
        file.persist_noclobber(path).map_err(|error| {
            if error.error.kind() == std::io::ErrorKind::AlreadyExists {
                "Tệp TXT đã tồn tại. Hãy chọn lại tên tệp.".into()
            } else {
                Box::new(error) as Box<dyn std::error::Error + Send + Sync>
            }
        })?;
    } else {
        file.persist(path)?;
    }
    Ok(json!(true))
}

struct Block {
    line: usize,
    word: String,
    key_pos: Option<String>,
    fields: HashMap<&'static str, String>,
}

fn key(value: &str, label: &str, required: bool) -> AppResult<String> {
    let value: String = serde_json::from_str(value)
        .map_err(|_| "Giữ giá trị của word và key_pos trong dấu ngoặc kép.")?;
    field(&value, label, 160, required)?;
    Ok(value)
}

fn parse(content: &str) -> AppResult<Vec<Block>> {
    let mut blocks = Vec::<Block>::new();
    let mut previous_field = None;
    for (index, line) in content.trim_start_matches('\u{feff}').lines().enumerate() {
        let number = index + 1;
        let contextualize = |message: &str| format!("Dòng {number}: {message}");
        let trimmed = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(text) = line.strip_prefix("  ").or_else(|| line.strip_prefix('\t')) {
            let value = blocks
                .last_mut()
                .zip(previous_field)
                .and_then(|(block, name)| block.fields.get_mut(name))
                .ok_or_else(|| contextualize("Đặt dòng viết tiếp ngay sau trường cần điền."))?;
            if !value.is_empty() {
                value.push('\n');
            }
            value.push_str(text.trim_end());
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        let (name, value) = trimmed
            .split_once(':')
            .ok_or_else(|| contextualize("Mỗi trường cần có tên và dấu hai chấm."))?;
        let value = value.trim();
        previous_field = None;
        if name == "word" {
            let word =
                key(value, "Từ vựng", true).map_err(|error| contextualize(&error.to_string()))?;
            blocks.push(Block {
                line: number,
                word,
                key_pos: None,
                fields: HashMap::new(),
            });
            continue;
        }
        let block = blocks
            .last_mut()
            .ok_or_else(|| contextualize("Mỗi mục phải bắt đầu bằng word."))?;
        if name == "key_pos" && block.key_pos.is_none() && block.fields.is_empty() {
            block.key_pos = Some(
                key(value, "Loại từ", false).map_err(|error| contextualize(&error.to_string()))?,
            );
            continue;
        }
        if block.key_pos.is_none() {
            return Err(contextualize("Cần có key_pos ngay sau word.").into());
        }
        let name = FIELDS
            .into_iter()
            .find(|field| *field == name)
            .ok_or_else(|| contextualize("Tên trường không có trong mẫu bổ sung."))?;
        if block.fields.insert(name, value.to_owned()).is_some() {
            return Err(contextualize("Trường bị lặp trong cùng một mục từ.").into());
        }
        previous_field = Some(name);
    }
    if let Some(block) = blocks.iter().find(|block| block.key_pos.is_none()) {
        return Err(format!("Dòng {}: Cần có key_pos ngay sau word.", block.line).into());
    }
    Ok(blocks)
}

#[derive(Deserialize)]
pub struct Apply {
    content: String,
}

struct Pending {
    line: usize,
    changes: SaveWord,
    family: Option<String>,
    has_fields: bool,
}

fn fill(before: String, after: Option<String>) -> Option<Change<String>> {
    after
        .filter(|value| before.trim().is_empty() && !value.trim().is_empty())
        .map(|after| Change { before, after })
}

fn plan(db: &Connection, blocks: Vec<Block>) -> AppResult<(Vec<Pending>, usize)> {
    let mut seen = HashSet::new();
    let mut pending = Vec::new();
    let mut skipped = 0;
    let mut lookup = db.prepare(&format!(
        "SELECT {WORD_COLUMNS}, {MISSING_FAMILY} FROM words w WHERE word = ? AND pos = ?",
    ))?;
    for mut block in blocks {
        if block.fields.values().all(|value| value.trim().is_empty()) {
            continue;
        }
        let result = (|| -> AppResult<Option<Pending>> {
            let pos = block.key_pos.as_deref().unwrap_or_default();
            let (word, missing_family) = lookup
                .query_row(params![block.word, pos], |row| {
                    Ok((StoredWord::from_row(row)?, row.get::<_, bool>(11)?))
                })
                .optional()?
                .ok_or(
                    "Không tìm thấy cặp word và key_pos. Hãy xuất lại mẫu nếu loại từ đã đổi.",
                )?;
            let mut changes = SaveWord::for_id(word.id);
            if !seen.insert(changes.id.clone()) {
                return Err("Cặp word và key_pos bị lặp trong dữ liệu nhập.".into());
            }
            changes.pos = fill(word.pos, block.fields.remove("pos"));
            changes.ipa = fill(word.ipa, block.fields.remove("ipa"));
            changes.meaning = fill(word.meaning, block.fields.remove("meaning"));
            changes.keywords = fill(word.keywords, block.fields.remove("keywords"));
            let sentence = block.fields.remove("example").unwrap_or_default();
            let translation = block
                .fields
                .remove("translation")
                .filter(|value| !value.trim().is_empty());
            if !sentence.trim().is_empty() || translation.is_some() {
                let before = examples(db, &changes.id)?;
                if before
                    .iter()
                    .all(|example| example.sentence.trim().is_empty())
                {
                    if sentence.trim().is_empty() {
                        return Err("Hãy nhập câu tiếng Anh cho bản dịch đã điền.".into());
                    }
                    let after = vec![Example {
                        id: None,
                        usage_id: None,
                        sentence,
                        translation,
                    }];
                    changes.examples = Some(Change { before, after });
                }
            }
            let family = block
                .fields
                .remove("family")
                .filter(|text| missing_family && !text.trim().is_empty());
            let has_fields = changes.pos.is_some()
                || changes.ipa.is_some()
                || changes.meaning.is_some()
                || changes.keywords.is_some()
                || changes.examples.is_some();
            Ok((has_fields || family.is_some()).then_some(Pending {
                line: block.line,
                changes,
                family,
                has_fields,
            }))
        })();
        match result.map_err(|error| format!("Dòng {}: {error}", block.line))? {
            Some(edit) => pending.push(edit),
            None => skipped += 1,
        }
    }
    Ok((pending, skipped))
}

pub fn apply(db: &mut Connection, args: Apply) -> AppResult<Value> {
    let blocks = parse(&args.content)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (pending, skipped) = plan(&tx, blocks)?;
    let updated = pending.len();
    let mut families = Vec::new();
    for edit in pending {
        if let Some(text) = edit.family {
            families.push((edit.line, edit.changes.id.clone(), text));
        }
        if edit.has_fields {
            apply_changes(&tx, edit.changes)
                .map_err(|error| format!("Dòng {}: {error}", edit.line))?;
        }
    }
    for (line, id, text) in families {
        add_family(&tx, &id, &text).map_err(|error| format!("Dòng {line}: {error}"))?;
    }
    tx.commit()?;
    Ok(json!({ "updated": updated, "skipped": skipped }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::{get_word, register_search};

    fn fixture() -> AppResult<Connection> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(include_str!("schema.sql"))?;
        db.execute_batch(include_str!("learning.sql"))?;
        register_search(&db)?;
        db.execute_batch(
            "INSERT INTO words(id, word, pos, ipa, meaning, keywords, family_id, created_at, updated_at)
             VALUES ('noun', 'proof', 'n', '/pruːf/', 'bằng chứng', 'evidence', 'existing', 0, 0),
                    ('verb', 'prove', 'v', '/pruːv/', 'chứng minh', 'verify', 'existing', 0, 0),
                    ('missing', 'proof', '', '/pruːf/', '', '', NULL, 0, 0),
                    ('partial', 'verify', 'v', '', 'xác minh', '', NULL, 0, 0);
             INSERT INTO examples(id, word_id, sentence, translation)
             VALUES ('first', 'noun', 'Here is the proof.', NULL),
                    ('second', 'verb', 'Can you prove it?', NULL);",
        )?;
        Ok(db)
    }

    #[test]
    fn exported_template_round_trips_and_updates_only_missing_fields() -> AppResult<()> {
        let mut db = fixture()?;
        let output = template(&db, Template { language: None })?;
        assert_eq!(output["total"], 2);
        let text = output["content"].as_str().unwrap();
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("mẫu bổ sung");
        export(Export {
            path: path.clone(),
            content: text.to_owned(),
        })?;
        assert_eq!(
            read(TextFile {
                path: path.with_extension("txt")
            })?,
            text
        );
        let blocks = parse(text)?;
        let first = &blocks[0];
        assert_eq!(first.word, "proof");
        assert_eq!(first.key_pos.as_deref(), Some(""));
        assert!(first.fields.contains_key("pos"));
        assert!(!first.fields.contains_key("ipa"));
        let second = &blocks[1];
        assert_eq!(second.key_pos.as_deref(), Some("v"));
        assert!(!second.fields.contains_key("pos"));
        assert!(!second.fields.contains_key("meaning"));
        assert_eq!(
            apply(
                &mut db,
                Apply {
                    content: text.into()
                }
            )?["updated"],
            0
        );

        let update = r#"word: "proof"
key_pos: ""
pos: adj
ipa: ignore this value
meaning: chịu được
keywords: resistant, waterproof
  chống nước; không thấm
example: Is this fabric waterproof?
translation: Vải này có chống nước không?
family: proof | n
  water-resistant | adj

word: "proof"
key_pos: "n"
meaning: ignore this value
example: ignore this value
family: unrelated | adj

word: "verify"
key_pos: "v"
family: proof | adj"#;
        let report = apply(
            &mut db,
            Apply {
                content: update.into(),
            },
        )?;
        assert_eq!(report, json!({"updated": 2, "skipped": 1}));
        let updated = get_word(&db, "missing")?;
        assert_eq!(updated.pos, "adj");
        assert_eq!(updated.ipa, "/pruːf/");
        assert_eq!(
            updated.keywords,
            "resistant, waterproof\nchống nước; không thấm"
        );
        assert_eq!(get_word(&db, "noun")?.meaning, "bằng chứng");
        assert_eq!(examples(&db, "noun")?[0].id.as_deref(), Some("first"));
        assert_eq!(
            examples(&db, "missing")?[0].translation.as_deref(),
            Some("Vải này có chống nước không?")
        );
        assert_eq!(get_word(&db, "partial")?.family_id, updated.family_id);
        let count = db.query_row(
            "SELECT count(*) FROM words WHERE word IN ('water-resistant', 'unrelated')",
            [],
            |row| row.get::<_, u32>(0),
        )?;
        assert_eq!(count, 1);
        Ok(())
    }

    #[test]
    fn a_conflicting_part_of_speech_rolls_back_the_whole_batch() -> AppResult<()> {
        let mut db = fixture()?;
        let update = r#"word: "verify"
key_pos: "v"
ipa: /ˈverɪfaɪ/

word: "proof"
key_pos: ""
pos: n"#;
        let error = apply(
            &mut db,
            Apply {
                content: update.into(),
            },
        )
        .unwrap_err();
        assert!(error.to_string().starts_with("Dòng 5:"));
        assert!(get_word(&db, "partial")?.ipa.is_empty());
        assert!(get_word(&db, "missing")?.pos.is_empty());
        Ok(())
    }
}
