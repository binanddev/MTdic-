use std::collections::HashSet;

use rusqlite::{named_params, params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::dictionary::{
    example_key, examples, field, fold, get_word, insert_examples, insert_word, link_family, now,
    parts_of_speech, replace_meanings, usages, AppResult, Entry, Example, StoredWord,
};

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct GridQuery {
    query: String,
    family: bool,
    limit: u32,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
struct FamilyMember {
    id: String,
    word: String,
    pos: String,
}

fn family_members(db: &Connection, id: &str, family: Option<&str>) -> AppResult<Vec<FamilyMember>> {
    let mut statement = db.prepare_cached(
        "SELECT id, word, pos FROM words WHERE family_id = ? AND id != ? ORDER BY word, pos, id",
    )?;
    let rows = statement.query_map(params![family, id], |row| {
        Ok(FamilyMember {
            id: row.get(0)?,
            word: row.get(1)?,
            pos: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[derive(Serialize)]
struct GridWord {
    id: String,
    word: String,
    pos: String,
    ipa: String,
    meaning: String,
    keywords: String,
    examples: Vec<Example>,
    family: Vec<FamilyMember>,
}

fn grid_word(db: &Connection, word: StoredWord) -> AppResult<GridWord> {
    Ok(GridWord {
        examples: examples(db, &word.id)?,
        family: family_members(db, &word.id, word.family_id.as_deref())?,
        id: word.id,
        word: word.word,
        pos: word.pos,
        ipa: word.ipa,
        meaning: word.meaning,
        keywords: word.keywords,
    })
}

pub fn list(db: &Connection, args: GridQuery) -> AppResult<Value> {
    let query = fold(&field(&args.query, "Tìm kiếm", 300, false)?)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let limit = args.limit.max(30) as usize;
    let mut statement = db.prepare(&format!(
        "SELECT {columns} FROM words w
         WHERE CASE WHEN :query != '' THEN match_quality(w.word, :query) > 0
               ELSE is_blank(w.pos) OR is_blank(w.ipa) OR is_blank(w.meaning)
                    OR is_blank(w.keywords)
                    OR CASE WHEN :family THEN NOT EXISTS (
                        SELECT 1 FROM words r WHERE r.family_id = w.family_id AND r.id != w.id
                    ) ELSE NOT EXISTS (
                        SELECT 1 FROM examples e WHERE e.word_id = w.id AND NOT is_blank(e.sentence)
                    ) END END
         ORDER BY match_quality(w.word, :query) DESC, w.word, w.pos, w.id LIMIT :limit",
        columns = crate::dictionary::WORD_COLUMNS
    ))?;
    let rows = statement.query_map(
        named_params! { ":query": query, ":family": args.family, ":limit": (limit as i64) + 1 },
        StoredWord::from_row,
    )?;
    let mut rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    let more = rows.len() > limit;
    rows.truncate(limit);
    let words = rows
        .into_iter()
        .map(|word| grid_word(db, word))
        .collect::<AppResult<Vec<_>>>()?;
    Ok(json!({ "words": words, "more": more }))
}

#[derive(Deserialize)]
pub(crate) struct Change<T> {
    pub before: T,
    pub after: T,
}

#[derive(Deserialize)]
struct FamilyEdit {
    before: Vec<FamilyMember>,
    after: String,
}

#[derive(Default, Deserialize)]
pub struct SaveWord {
    pub(crate) id: String,
    word: Option<Change<String>>,
    pub(crate) pos: Option<Change<String>>,
    pub(crate) ipa: Option<Change<String>>,
    pub(crate) meaning: Option<Change<String>>,
    pub(crate) keywords: Option<Change<String>>,
    pub(crate) examples: Option<Change<Vec<Example>>>,
    family: Option<FamilyEdit>,
}

impl SaveWord {
    pub(crate) fn for_id(id: String) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }
}

const STALE: &str = "Mục từ này vừa thay đổi. Hãy tải lại bảng trước khi sửa tiếp.";

fn changed_field(
    current: String,
    change: Option<Change<String>>,
    label: &str,
    max: usize,
    required: bool,
) -> AppResult<String> {
    let Some(change) = change else {
        return Ok(current);
    };
    let after = field(&change.after, label, max, required)?;
    if change.before != current && after != current {
        return Err(STALE.into());
    }
    Ok(after)
}

fn save_examples(db: &Connection, id: &str, changes: Change<Vec<Example>>) -> AppResult<()> {
    let current = examples(db, id)?;
    if current != changes.before {
        return Err(STALE.into());
    }
    let usages = usages(db, id)?;
    let mut kept = HashSet::new();
    let mut sentences = HashSet::new();
    for example in changes.after {
        let sentence = field(&example.sentence, "Câu ví dụ", 3000, false)?;
        let translation = field(
            example.translation.as_deref().unwrap_or(""),
            "Bản dịch",
            3000,
            false,
        )?;
        if sentence.is_empty() {
            if !translation.is_empty() {
                return Err("Hãy nhập câu tiếng Anh cho bản dịch đã điền.".into());
            }
            continue;
        }
        let usage_id = if let Some(example_id) = &example.id {
            current.iter().find(|prior| prior.id.as_ref() == Some(example_id))
                .and_then(|prior| prior.usage_id.clone())
        } else if let [usage] = usages.as_slice() {
            Some(usage.id.clone())
        } else {
            None
        };
        if !sentences.insert((usage_id.clone(), example_key(&sentence))) {
            return Err("Câu ví dụ bị trùng trong cùng mục từ.".into());
        }
        let translation = (!translation.is_empty()).then_some(translation);
        if let Some(example_id) = example.id {
            if !kept.insert(example_id.clone()) || db.execute(
                "UPDATE examples SET sentence = ?, translation = ? WHERE word_id = ? AND id = ?",
                params![sentence, translation, id, example_id],
            )? == 0 {
                return Err(STALE.into());
            }
        } else {
            insert_examples(
                db,
                id,
                &[Example {
                    id: None,
                    usage_id,
                    sentence,
                    translation,
                }],
            )?;
        }
    }
    for old in current {
        if let Some(example_id) = old.id.filter(|id| !kept.contains(id)) {
            db.execute(
                "DELETE FROM examples WHERE word_id = ? AND id = ?",
                params![id, example_id],
            )?;
        }
    }
    Ok(())
}

fn family_target(
    db: &Connection,
    current: &StoredWord,
    name: &str,
    pos: Option<&str>,
) -> AppResult<String> {
    let mut statement = db.prepare_cached(
        "SELECT id, family_id FROM words WHERE word = ? AND
         (? IS NULL OR pos = ? OR has_pos(pos, coalesce(?, '')) OR
           (SELECT count(*) FROM words WHERE word = ?1) = 1) ORDER BY id",
    )?;
    let candidates = statement
        .query_map(params![name, pos, pos, pos], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let linked = candidates
        .iter()
        .filter(|(id, family)| {
            id != &current.id && current.family_id.is_some() && family == &current.family_id
        })
        .collect::<Vec<_>>();
    match (candidates.as_slice(), linked.as_slice()) {
        (_, [(id, _)]) | ([(id, _)], _) if id != &current.id => Ok(id.clone()),
        ([], _) => insert_word(
            db,
            &Entry {
                word: name.to_owned(),
                pos: parts_of_speech(pos.unwrap_or_default()),
                ipa: String::new(),
                meaning: String::new(),
                usages: Vec::new(),
                keywords: None,
                note: None,
                lookup_count: None,
                suggestions_enabled: None,
                suggestion_history: Vec::new(),
                family_group: None,
                audio_file: None,
                examples: Vec::new(),
            },
            None,
            None,
        ),
        ([(id, _)], _) if id == &current.id => {
            Err("Mục từ chính không thể xuất hiện trong gia đình của chính nó.".into())
        }
        _ => Err(format!("Có nhiều mục từ khớp với «{name}». Hãy nhập từ | loại từ.").into()),
    }
}

fn family_targets(db: &Connection, current: &StoredWord, text: &str) -> AppResult<Vec<String>> {
    let mut targets = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (name, pos) = line
            .split_once('|')
            .map_or((line, None), |(name, pos)| (name, Some(pos)));
        let name = field(name, "Từ vựng", 160, true)?;
        let pos = pos
            .map(|pos| field(pos, "Loại từ", 160, false))
            .transpose()?;
        let id = family_target(db, current, &name, pos.as_deref())?;
        if !targets.contains(&id) {
            targets.push(id);
        }
    }
    Ok(targets)
}

fn link_targets(db: &Connection, id: &str, targets: Vec<String>) -> AppResult<()> {
    for target in targets {
        let source = get_word(db, id)?;
        let family = link_family(db, Some(&source), &target)?;
        if source.family_id.as_deref() != Some(&family) {
            db.execute(
                "UPDATE words SET family_id = ?, updated_at = ? WHERE id = ?",
                params![family, now(), source.id],
            )?;
        }
    }
    Ok(())
}

fn save_family(db: &Connection, current: StoredWord, edit: FamilyEdit) -> AppResult<()> {
    let before = family_members(db, &current.id, current.family_id.as_deref())?;
    if before != edit.before {
        return Err(STALE.into());
    }
    let targets = family_targets(db, &current, &edit.after)?;
    for member in before.iter().filter(|member| !targets.contains(&member.id)) {
        db.execute(
            "UPDATE words SET family_id = NULL, updated_at = ? WHERE id = ?",
            params![now(), member.id],
        )?;
    }
    link_targets(db, &current.id, targets)
}

pub(crate) fn add_family(db: &Connection, id: &str, text: &str) -> AppResult<()> {
    let current = get_word(db, id)?;
    let targets = family_targets(db, &current, text)?;
    link_targets(db, id, targets)
}

pub(crate) fn apply_changes(db: &Connection, args: SaveWord) -> AppResult<()> {
    let current = get_word(db, &args.id)?;
    let word = changed_field(current.word, args.word, "Từ vựng", 160, true)?;
    let pos = field(
        &parts_of_speech(&changed_field(
            current.pos,
            args.pos,
            "Loại từ",
            160,
            false,
        )?),
        "Loại từ",
        160,
        false,
    )?;
    let ipa = changed_field(current.ipa, args.ipa, "IPA", 160, false)?;
    if let Some(change) = args.examples {
        save_examples(db, &args.id, change)?;
    }
    let meaning = if args.meaning.is_some() {
        let prior = current.meaning.clone();
        let edited = changed_field(current.meaning, args.meaning, "Nghĩa", usize::MAX, false)?;
        if edited == prior {
            prior
        } else {
            replace_meanings(db, &args.id, &edited)?
        }
    } else {
        current.meaning
    };
    let keywords = changed_field(
        current.keywords,
        args.keywords,
        "Từ khóa liên quan",
        1000,
        false,
    )?;
    if let Err(error) = db.execute(
        "UPDATE words SET word = ?, pos = ?, ipa = ?, meaning = ?, keywords = ?, updated_at = ? WHERE id = ?",
        params![word, pos, ipa, meaning, keywords, now(), args.id],
    ) {
        if error.sqlite_error().map(|code| code.extended_code)
            == Some(rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE)
        {
            return Err("Mục từ này đã tồn tại. Hãy mở mục từ để thêm cách dùng.".into());
        }
        return Err(error.into());
    }
    if let Some(edit) = args.family {
        save_family(db, get_word(db, &args.id)?, edit)?;
    }
    Ok(())
}

pub fn save(db: &mut Connection, args: SaveWord) -> AppResult<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id = args.id.clone();
    apply_changes(&tx, args)?;
    let saved = grid_word(&tx, get_word(&tx, &id)?)?;
    tx.commit()?;
    Ok(serde_json::to_value(saved)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::register_search;

    fn fixture() -> AppResult<Connection> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(include_str!("schema.sql"))?;
        db.execute_batch(include_str!("learning.sql"))?;
        register_search(&db)?;
        db.execute_batch(
            "INSERT INTO words(id, word, pos, ipa, meaning, keywords, created_at, updated_at)
             VALUES ('noun', 'proof', 'n', '/pruːf/', 'bằng chứng', 'evidence', 0, 0),
                    ('adj', 'proof', 'adj', '', '', '', 0, 0),
                    ('verb', 'prove', 'v', '', '', '', 0, 0);
             INSERT INTO examples(id, word_id, sentence, translation)
             VALUES ('existing', 'noun', 'Is there any proof?', NULL),
                    ('second', 'noun', 'Here is the proof.', NULL);",
        )?;
        Ok(db)
    }

    #[test]
    fn search_includes_complete_entries_and_reuses_example_ids() -> AppResult<()> {
        let mut db = fixture()?;
        let missing = list(&db, GridQuery::default())?;
        assert_eq!(missing["words"].as_array().unwrap().len(), 2);
        let all = list(
            &db,
            GridQuery {
                query: " PROOF ".into(),
                ..GridQuery::default()
            },
        )?;
        assert_eq!(all["words"].as_array().unwrap().len(), 2);
        let before = examples(&db, "noun")?;
        let mut after = before.clone();
        after[0].translation = Some("Có bằng chứng nào không?".into());
        let saved = save(
            &mut db,
            serde_json::from_value(json!({
                "id": "noun",
                "meaning": { "before": "bằng chứng", "after": "chứng cứ" },
                "examples": { "before": before, "after": after },
            }))?,
        )?;
        assert_eq!(saved["meaning"], "chứng cứ");
        assert_eq!(saved["examples"][0]["id"], "existing");
        assert_eq!(saved["examples"][1]["id"], "second");
        assert_eq!(
            saved["examples"][0]["translation"],
            "Có bằng chứng nào không?"
        );
        Ok(())
    }

    #[test]
    fn family_links_existing_entries_creates_missing_words_and_rolls_back_ambiguity(
    ) -> AppResult<()> {
        let mut db = fixture()?;
        let edit = |id, before, after| {
            serde_json::from_value(json!({
                "id": id, "family": { "before": before, "after": after },
            }))
        };
        let ambiguous = save(&mut db, edit("verb", json!([]), "disprove\nproof")?);
        assert!(ambiguous.unwrap_err().to_string().contains("nhiều mục từ"));
        assert_eq!(
            db.query_row("SELECT count(*) FROM words", [], |row| row.get::<_, u32>(0))?,
            3
        );

        let saved = save(
            &mut db,
            edit("verb", json!([]), "PROOF | n\ndisprove\nDisprove")?,
        )?;
        let family = saved["family"].as_array().unwrap();
        assert_eq!(family.len(), 2);
        assert_eq!(family[0]["word"], "disprove");
        assert_eq!(family[1]["id"], "noun");

        let saved = save(&mut db, edit("verb", json!(family), "proof")?)?;
        assert_eq!(saved["family"].as_array().unwrap().len(), 1);
        assert_eq!(saved["family"][0]["id"], "noun");
        assert!(get_word(&db, family[0]["id"].as_str().unwrap())?
            .family_id
            .is_none());
        assert!(save(&mut db, edit("verb", json!([]), "unproved")?).is_err());
        Ok(())
    }
}
