use std::collections::HashMap;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use super::{example_key, field, link_family, AppResult, Entry, Example, StoredWord, WORD_COLUMNS};
use crate::study;

const MAX_USAGE_LENGTH: usize = 6002;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Usage {
    pub id: String,
    pub meaning: String,
}

impl<'de> Deserialize<'de> for Usage {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Fields {
            #[serde(default)]
            id: String,
            #[serde(default)]
            meaning: String,
            #[serde(default)]
            context: String,
        }

        let fields = Fields::deserialize(deserializer)?;
        Ok(Self {
            id: fields.id,
            meaning: merge_text(fields.meaning.trim(), fields.context.trim(), "\n"),
        })
    }
}

pub(crate) fn parts_of_speech(value: &str) -> String {
    let mut parts = Vec::<&str>::new();
    for part in value
        .split([',', ';'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        if !parts.iter().any(|seen| seen.eq_ignore_ascii_case(part)) {
            parts.push(part);
        }
    }
    parts.join(", ")
}

fn from_meaning(meaning: &str) -> Vec<Usage> {
    if meaning.trim().is_empty() {
        return Vec::new();
    }
    vec![Usage {
        id: String::new(),
        meaning: meaning.trim().to_owned(),
    }]
}

pub(super) fn validate_usages(
    mut usages: Vec<Usage>,
    old_meaning: &str,
    examples: &mut [Example],
) -> AppResult<Vec<Usage>> {
    if usages.is_empty() {
        usages = from_meaning(old_meaning);
    }
    let legacy = usages.iter().all(|usage| usage.id.is_empty());
    let mut seen = std::collections::HashSet::new();
    for usage in &mut usages {
        usage.meaning = field(
            &usage.meaning,
            "Nghĩa và cách dùng",
            MAX_USAGE_LENGTH,
            false,
        )?;
        usage.id = if usage.id.is_empty() {
            super::id()
        } else {
            field(&usage.id, "Mã cách dùng", 160, true)?
        };
        if !seen.insert(usage.id.clone()) {
            return Err("Mã cách dùng bị trùng trong cùng mục từ.".into());
        }
    }
    let mut normalized = Vec::new();
    let links = merge_usages(&mut normalized, usages);
    for example in examples {
        if let Some(previous) = example.usage_id.as_ref() {
            if !seen.contains(previous) {
                return Err("Câu ví dụ tham chiếu đến cách dùng không tồn tại.".into());
            }
            example.usage_id = links.get(previous).cloned();
        } else if legacy && normalized.len() == 1 {
            example.usage_id = Some(normalized[0].id.clone());
        }
    }
    Ok(normalized)
}

pub(crate) fn usage_meaning(usages: &[Usage]) -> String {
    usages
        .iter()
        .filter_map(|usage| (!usage.meaning.is_empty()).then_some(usage.meaning.as_str()))
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub(crate) fn usages(db: &Connection, id: &str) -> AppResult<Vec<Usage>> {
    let (encoded, meaning): (String, String) = db.query_row(
        "SELECT usages, meaning FROM words WHERE id = ?",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let result: Vec<Usage> = serde_json::from_str(&encoded)?;
    Ok(if result.is_empty() {
        from_meaning(&meaning)
    } else {
        result
    })
}

pub(crate) fn set_usages(db: &Connection, id: &str, usages: &[Usage]) -> AppResult<()> {
    db.execute(
        "UPDATE words SET usages = ? WHERE id = ?",
        params![serde_json::to_string(usages)?, id],
    )?;
    Ok(())
}

pub(crate) fn replace_meanings(db: &Connection, id: &str, meaning: &str) -> AppResult<String> {
    let old = usages(db, id)?;
    let count = old.len();
    let edited = if count > 1 {
        meaning.split("\n\n").collect::<Vec<_>>()
    } else {
        vec![meaning]
    };
    let mut results = edited
        .into_iter()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|meaning| {
            Ok(Usage {
                id: String::new(),
                meaning: field(meaning, "Nghĩa và cách dùng", MAX_USAGE_LENGTH, true)?,
            })
        })
        .collect::<AppResult<Vec<_>>>()?;
    let mut available = old;
    for usage in &mut results {
        if let Some(index) = available
            .iter()
            .position(|prior| prior.meaning == usage.meaning)
        {
            usage.id = available.remove(index).id;
        }
    }
    let mut available = available.into_iter();
    for usage in results.iter_mut().filter(|usage| usage.id.is_empty()) {
        usage.id = available.next().map_or_else(super::id, |prior| prior.id);
    }
    let mut normalized = Vec::new();
    let links = merge_usages(&mut normalized, results);
    for (source, destination) in links {
        if source != destination {
            reassign_examples(db, id, &source, Some(&destination))?;
        }
    }
    for usage in available {
        reassign_examples(db, id, &usage.id, None)?;
    }
    if count == 0 {
        attach_unassigned_examples(db, id, &normalized)?;
    }
    set_usages(db, id, &normalized)?;
    Ok(usage_meaning(&normalized))
}

fn reassign_examples(
    db: &Connection,
    word: &str,
    source: &str,
    target: Option<&str>,
) -> AppResult<()> {
    db.execute(
        "UPDATE examples SET usage_id = ? WHERE word_id = ? AND usage_id = ?",
        params![target, word, source],
    )?;
    Ok(())
}

fn merge_usages(target: &mut Vec<Usage>, incoming: Vec<Usage>) -> HashMap<String, String> {
    let mut links = HashMap::new();
    for mut usage in incoming
        .into_iter()
        .filter(|usage| !usage.meaning.is_empty())
    {
        let source = usage.id.clone();
        if let Some(prior) = target.iter().find(|prior| prior.meaning == usage.meaning) {
            links.insert(source, prior.id.clone());
        } else {
            if usage.id.is_empty() || target.iter().any(|prior| prior.id == usage.id) {
                usage.id = super::id();
            }
            links.insert(source, usage.id.clone());
            target.push(usage);
        }
    }
    links
}

pub(crate) fn migrate_legacy_usages(db: &Connection) -> AppResult<()> {
    let mut query = db.prepare("SELECT id FROM words")?;
    let ids = query
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in ids {
        let mut normalized = Vec::new();
        merge_usages(&mut normalized, usages(db, &id)?);
        set_usages(db, &id, &normalized)?;
        db.execute(
            "UPDATE words SET meaning = ? WHERE id = ?",
            params![usage_meaning(&normalized), id],
        )?;
        attach_unassigned_examples(db, &id, &normalized)?;
    }
    Ok(())
}

fn attach_unassigned_examples(db: &Connection, word: &str, usages: &[Usage]) -> AppResult<()> {
    if let [usage] = usages {
        db.execute(
            "UPDATE examples SET usage_id = ? WHERE word_id = ? AND usage_id IS NULL",
            params![usage.id, word],
        )?;
    }
    Ok(())
}

pub(super) fn add_entry_usages(
    db: &Connection,
    stored: &StoredWord,
    incoming: Entry,
) -> AppResult<()> {
    let pos = parts_of_speech(&format!("{}, {}", stored.pos, incoming.pos));
    let mut values = usages(db, &stored.id)?;
    let before = values.len();
    merge_usages(&mut values, incoming.usages);
    if before != values.len() || pos != stored.pos {
        let pos = field(&pos, "Loại từ", 160, false)?;
        set_usages(db, &stored.id, &values)?;
        db.execute(
            "UPDATE words SET pos = ?, meaning = ?, updated_at = ? WHERE id = ?",
            params![pos, usage_meaning(&values), super::now(), stored.id],
        )?;
    }
    Ok(())
}

fn merge_text(left: &str, right: &str, separator: &str) -> String {
    if right.is_empty() || left == right || left.split(separator).any(|value| value == right) {
        left.to_owned()
    } else if left.is_empty() {
        right.to_owned()
    } else {
        format!("{left}{separator}{right}")
    }
}

pub(crate) fn merge_entries(target: &mut Entry, mut incoming: Entry) {
    let links = merge_usages(&mut target.usages, std::mem::take(&mut incoming.usages));
    target.meaning = usage_meaning(&target.usages);
    target.pos = parts_of_speech(&format!("{}, {}", target.pos, incoming.pos));
    target.ipa = merge_text(&target.ipa, &incoming.ipa, " · ");
    if let Some(keywords) = incoming.keywords {
        target.keywords = Some(merge_text(
            target.keywords.as_deref().unwrap_or_default(),
            &keywords,
            "\n",
        ));
    }
    if let Some(note) = incoming.note {
        target.note = Some(study::merge_notes(
            target.note.as_deref().unwrap_or_default(),
            &note,
        ));
    }
    if let Some(count) = incoming.lookup_count {
        target.lookup_count = Some(target.lookup_count.unwrap_or(0).saturating_add(count));
    }
    if let Some(enabled) = incoming.suggestions_enabled {
        target.suggestions_enabled = Some(target.suggestions_enabled.unwrap_or(true) && enabled);
    }
    target
        .suggestion_history
        .extend(incoming.suggestion_history);
    target.family_group = target.family_group.take().or(incoming.family_group);
    target.audio_file = target.audio_file.take().or(incoming.audio_file);
    for mut example in incoming.examples {
        example.usage_id = example
            .usage_id
            .as_ref()
            .and_then(|id| links.get(id))
            .cloned();
        let key = example_key(&example.sentence);
        if let Some(prior) = target
            .examples
            .iter_mut()
            .find(|prior| prior.usage_id == example.usage_id && example_key(&prior.sentence) == key)
        {
            if prior.translation.is_none() {
                prior.translation = example.translation;
            }
        } else {
            target.examples.push(example);
        }
    }
}

pub(super) fn consolidate_headwords(db: &Connection) -> AppResult<()> {
    let mut query = db.prepare(&format!(
        "SELECT {WORD_COLUMNS} FROM words WHERE word IN
         (SELECT word FROM words GROUP BY word HAVING count(*) > 1)
         ORDER BY word, created_at, rowid"
    ))?;
    let duplicates = query
        .query_map([], StoredWord::from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let groups = duplicates.chunk_by(|left, right| left.word.eq_ignore_ascii_case(&right.word));
    for group in groups {
        let Some((main, rest)) = group.split_first() else {
            continue;
        };
        for duplicate in rest {
            merge_stored(db, &main.id, &duplicate.id)?;
        }
        let pos = group
            .iter()
            .map(|word| word.pos.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        db.execute(
            "UPDATE words SET pos = ? WHERE id = ?",
            params![parts_of_speech(&pos), main.id],
        )?;
    }
    db.execute_batch("CREATE UNIQUE INDEX words_headword ON words(word COLLATE NOCASE);")?;
    Ok(())
}

fn merge_stored(db: &Connection, keep: &str, duplicate: &str) -> AppResult<()> {
    let main = super::get_word(db, keep)?;
    let alternate = super::get_word(db, duplicate)?;
    let family = if alternate.family_id.is_some() {
        Some(link_family(db, Some(&main), duplicate)?)
    } else {
        main.family_id.clone()
    };
    let mut values = usages(db, keep)?;
    let links = merge_usages(&mut values, usages(db, duplicate)?);
    for example in super::examples(db, duplicate)? {
        let usage_id = example.usage_id.as_ref().and_then(|id| links.get(id));
        db.execute(
            "UPDATE examples SET usage_id = ? WHERE id = ?",
            params![usage_id, example.id],
        )?;
    }
    set_usages(db, keep, &values)?;
    db.execute(
        "UPDATE words SET ipa = ?, meaning = ?, family_id = ?, audio_file = CASE
            WHEN EXISTS (SELECT 1 FROM audio_assets WHERE name = audio_file) THEN audio_file
            ELSE coalesce(?, audio_file) END,
            keywords = ?, note = ?, lookup_count = ?, suggestions_enabled = ?,
            updated_at = max(updated_at, (SELECT updated_at FROM words WHERE id = ?)) WHERE id = ?",
        params![
            merge_text(&main.ipa, &alternate.ipa, " · "),
            usage_meaning(&values),
            family,
            alternate.audio_file,
            merge_text(&main.keywords, &alternate.keywords, "\n"),
            study::merge_notes(&main.note, &alternate.note),
            main.lookup_count.saturating_add(alternate.lookup_count),
            main.suggestions_enabled && alternate.suggestions_enabled,
            duplicate,
            keep
        ],
    )?;
    db.execute(
        "UPDATE examples SET word_id = ? WHERE word_id = ?",
        params![keep, duplicate],
    )?;
    db.execute(
        "INSERT INTO word_list_items(list_id, word_id, added_at)
         SELECT list_id, ?1, added_at FROM word_list_items WHERE word_id = ?2
         ON CONFLICT(list_id, word_id) DO UPDATE SET added_at = min(added_at, excluded.added_at)",
        params![keep, duplicate],
    )?;
    db.execute(
        "INSERT INTO study_suggestions(batch_id, word_id, suggested_at, position)
         SELECT batch_id, ?1, suggested_at, position FROM study_suggestions WHERE word_id = ?2
         ON CONFLICT(batch_id, word_id) DO UPDATE SET position = min(position, excluded.position)",
        params![keep, duplicate],
    )?;
    db.execute("DELETE FROM words WHERE id = ?", [duplicate])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::{examples, get_word, prepare, run};

    #[test]
    fn migrates_legacy_usages_and_merges_examples_with_the_correct_usage() -> AppResult<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("dictionary.sqlite3");
        let db = prepare(&path)?;
        db.execute_batch(
            r#"DROP INDEX word_lists_study_date;
             ALTER TABLE word_lists DROP COLUMN study_date;
             ALTER TABLE word_list_items DROP COLUMN note;
             ALTER TABLE word_list_items DROP COLUMN reviewed_at;
             ALTER TABLE examples DROP COLUMN usage_id;
             PRAGMA user_version = 6;
             INSERT INTO words(id, word, pos, ipa, meaning, usages, created_at, updated_at)
             VALUES ('a', 'cognitive', 'adj', '', 'thuộc về nhận thức',
                     '[{"meaning":"thuộc về nhận thức","context":"nói về tư duy"}]', 0, 0),
                    ('b', 'zz-usage-record', 'n, v', '', 'hồ sơ',
                     '[{"meaning":"hồ sơ"},{"meaning":"ghi lại"}]', 0, 0);
             INSERT INTO examples(id, word_id, sentence)
             VALUES ('one', 'a', 'Cognitive development.'), ('two', 'b', 'I record the show.');"#,
        )?;
        drop(db);

        let db = prepare(&path)?;
        let original = usages(&db, "a")?;
        assert_eq!(original[0].meaning, "thuộc về nhận thức\nnói về tư duy");
        assert_eq!(get_word(&db, "a")?.meaning, original[0].meaning);
        let legacy = examples(&db, "a")?;
        assert_eq!(legacy[0].id.as_deref(), Some("one"));
        assert_eq!(legacy[0].usage_id.as_deref(), Some(original[0].id.as_str()));
        assert_eq!(examples(&db, "b")?[0].usage_id, None);

        let entry = serde_json::json!({
            "word": "cognitive",
            "usages": [
                {"id": "matching", "meaning": original[0].meaning},
                {"id": original[0].id, "meaning": "liên quan đến quá trình học"}
            ],
            "examples": [
                {"usage_id": "matching", "sentence": "Cognitive development.", "translation": "Phát triển nhận thức."},
                {"usage_id": "matching", "sentence": "Cognitive science."},
                {"usage_id": original[0].id, "sentence": "Cognitive development."}
            ]
        });
        for _ in 0..2 {
            run(
                &path,
                "apply_import",
                serde_json::json!({
                    "format": "json", "mode": "merge",
                    "content": serde_json::json!({"words": [entry]}).to_string(),
                }),
            )?;
        }
        let usages = usages(&db, "a")?;
        let examples = examples(&db, "a")?;
        assert_eq!(usages.len(), 2);
        assert_ne!(usages[0].id, usages[1].id);
        assert_eq!(examples.len(), 3);
        assert_eq!(examples[0].id.as_deref(), Some("one"));
        assert_eq!(
            examples[0].translation.as_deref(),
            Some("Phát triển nhận thức.")
        );
        assert_eq!(examples[0].usage_id.as_deref(), Some(usages[0].id.as_str()));
        assert_eq!(examples[1].usage_id, examples[0].usage_id);
        assert_eq!(examples[2].usage_id.as_deref(), Some(usages[1].id.as_str()));
        Ok(())
    }
}
