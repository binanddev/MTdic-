use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use super::{example_key, field, link_family, AppResult, Entry, StoredWord, WORD_COLUMNS};
use crate::study;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Usage {
    #[serde(default)]
    pub meaning: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub context: String,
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
    if meaning.is_empty() {
        return Vec::new();
    }
    vec![Usage {
        meaning: meaning.to_owned(),
        context: String::new(),
    }]
}

pub(crate) fn validate_usages(usages: Vec<Usage>, old_meaning: &str) -> AppResult<Vec<Usage>> {
    let values = if usages.is_empty() {
        from_meaning(old_meaning)
    } else {
        usages
    };
    let mut usages = Vec::new();
    for usage in values {
        let usage = Usage {
            meaning: field(&usage.meaning, "Nghĩa", 3000, false)?,
            context: field(&usage.context, "Cách dùng", 3000, false)?,
        };
        if !(usage.meaning.is_empty() && usage.context.is_empty()) && !usages.contains(&usage) {
            usages.push(usage);
        }
    }
    Ok(usages)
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
    let mut old = usages(db, id)?;
    let scope = if old.iter().filter(|usage| !usage.meaning.is_empty()).count() > 1 {
        meaning.split("\n\n").collect::<Vec<_>>()
    } else {
        vec![meaning]
    };
    let edited = scope
        .into_iter()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let mut results = Vec::new();
    let mut new_indices = Vec::new();
    for meaning in edited {
        let original = old.iter().position(|usage| usage.meaning == meaning);
        results.push(match original {
            Some(index) => old.remove(index),
            None => {
                new_indices.push(results.len());
                Usage {
                    meaning: meaning.to_owned(),
                    context: String::new(),
                }
            }
        });
    }
    let mut edits = new_indices.into_iter();
    for mut previous in old.into_iter().filter(|usage| !usage.context.is_empty()) {
        if !previous.meaning.is_empty() {
            if let Some(index) = edits.next() {
                results[index].context = previous.context;
                continue;
            }
            previous.meaning.clear();
        }
        results.push(previous);
    }
    let results = validate_usages(results, "")?;
    set_usages(db, id, &results)?;
    Ok(usage_meaning(&results))
}

fn merge_usages(target: &mut Vec<Usage>, incoming: Vec<Usage>) {
    for usage in incoming {
        if !target.contains(&usage) {
            target.push(usage);
        }
    }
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
    if target.usages.is_empty() {
        target.usages = from_meaning(&target.meaning);
    }
    if incoming.usages.is_empty() {
        incoming.usages = from_meaning(&incoming.meaning);
    }
    merge_usages(&mut target.usages, incoming.usages);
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
    for example in incoming.examples {
        let key = example_key(&example.sentence);
        if let Some(prior) = target
            .examples
            .iter_mut()
            .find(|prior| example_key(&prior.sentence) == key)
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
    merge_usages(&mut values, usages(db, duplicate)?);
    set_usages(db, keep, &values)?;
    db.execute(
        "UPDATE words SET ipa = ?, meaning = ?, family_id = ?, audio_file = CASE
            WHEN EXISTS (SELECT 1 FROM audio_assets WHERE name = audio_file) THEN audio_file
            ELSE coalesce(?, audio_file) END,
            keywords = ?, note = ?, lookup_count = ?, suggestions_enabled = ?,
            updated_at = max(updated_at, (SELECT updated_at FROM words WHERE id = ?)) WHERE id = ?",
        params![merge_text(&main.ipa, &alternate.ipa, " · "), usage_meaning(&values), family,
            alternate.audio_file, merge_text(&main.keywords, &alternate.keywords, "\n"),
            study::merge_notes(&main.note, &alternate.note),
            main.lookup_count.saturating_add(alternate.lookup_count),
            main.suggestions_enabled && alternate.suggestions_enabled, duplicate, keep],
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
