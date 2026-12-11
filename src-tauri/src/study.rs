use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::dictionary::{field, id, now, AppResult};

const COOLDOWN: i64 = 14 * 24 * 60 * 60;
const BATCH_SIZE: u32 = 10;

#[derive(Deserialize)]
pub struct WordId {
    pub id: String,
}

#[derive(Deserialize)]
pub struct NoteEdit {
    pub id: String,
    pub note: String,
}

#[derive(Deserialize)]
pub struct Preference {
    pub id: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Event {
    batch_id: String,
    suggested_at: i64,
    position: u32,
}

#[derive(Serialize)]
struct StudyWord {
    id: String,
    word: String,
    pos: String,
    meaning: String,
    lookup_count: u32,
    suggestions_enabled: bool,
}

impl StudyWord {
    fn from_row(row: &rusqlite::Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            word: row.get(1)?,
            pos: row.get(2)?,
            meaning: row.get(3)?,
            lookup_count: row.get(4)?,
            suggestions_enabled: row.get(5)?,
        })
    }
}

#[derive(Serialize)]
struct Round {
    id: String,
    suggested_at: i64,
    words: Vec<StudyWord>,
}

const RICH_NOTE_PREFIX: &str = "#!mtdic-rich-note/1\n";

#[derive(Deserialize)]
struct RichNote {
    html: String,
    text: String,
}

fn rich_note(note: &str) -> Option<RichNote> {
    serde_json::from_str(note.strip_prefix(RICH_NOTE_PREFIX)?).ok()
}

pub fn note_text(note: &str) -> String {
    rich_note(note).map_or_else(|| note.to_owned(), |note| note.text)
}

pub(crate) fn merge_notes(first: &str, second: &str) -> String {
    if second.is_empty() || first == second {
        return first.to_owned();
    }
    if first.is_empty() {
        return second.to_owned();
    }
    let to_rich = |text: &str| {
        rich_note(text).unwrap_or_else(|| RichNote {
            html: format!(
                "<pre>{}</pre>",
                text.replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;")
            ),
            text: text.to_owned(),
        })
    };
    let first = to_rich(first);
    let second = to_rich(second);
    format!(
        "{RICH_NOTE_PREFIX}{}",
        json!({
            "html": format!("{}<hr>{}", first.html, second.html),
            "text": format!("{}\n\n{}", first.text, second.text),
        })
    )
}

pub fn validate_note(note: &str) -> AppResult<String> {
    let valid = match rich_note(note) {
        Some(note) => {
            note.text.chars().count() <= 30_000
                && note.html.len() <= 280_000
                && !note.text.contains('\0')
                && !note.html.contains('\0')
        }
        None => note.chars().count() <= 30_000,
    };
    if !valid || note.contains('\0') {
        return Err("Ghi chú không hợp lệ hoặc vượt quá 30.000 ký tự.".into());
    }
    Ok(note.replace("\r\n", "\n"))
}

fn changed(rows: usize) -> AppResult<Value> {
    if rows == 0 {
        return Err("Không tìm thấy mục từ.".into());
    }
    Ok(json!(true))
}

pub fn record_lookup(db: &Connection, args: WordId) -> AppResult<Value> {
    changed(db.execute(
        "UPDATE words SET lookup_count = min(lookup_count + 1, 4294967295) WHERE id = ?",
        [&args.id],
    )?)
}

pub fn save_note(db: &Connection, args: NoteEdit) -> AppResult<Value> {
    let note = validate_note(&args.note)?;
    changed(db.execute(
        "UPDATE words SET note = ?, updated_at = ? WHERE id = ?",
        params![note, now(), args.id],
    )?)
}

pub fn prefer(db: &Connection, args: Preference) -> AppResult<Value> {
    changed(db.execute(
        "UPDATE words SET suggestions_enabled = ? WHERE id = ?",
        params![args.enabled, args.id],
    )?)
}

pub fn suggest(db: &mut Connection) -> AppResult<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let suggested_at = now();
    let cutoff = suggested_at - COOLDOWN;
    tx.execute(
        "DELETE FROM study_suggestions WHERE suggested_at <= ?",
        [cutoff],
    )?;
    let words = {
        let mut statement = tx.prepare(
            "SELECT w.id, w.word, w.pos, w.meaning, w.lookup_count, w.suggestions_enabled FROM words w
             WHERE w.suggestions_enabled AND NOT EXISTS (
                 SELECT 1 FROM study_suggestions s WHERE s.word_id = w.id
             )
             ORDER BY w.lookup_count DESC, random() LIMIT ?",
        )?;
        let rows = statement.query_map([BATCH_SIZE], StudyWord::from_row)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    if words.is_empty() {
        tx.commit()?;
        return Ok(Value::Null);
    }
    let round = Round {
        id: id(),
        suggested_at,
        words,
    };
    {
        let mut insert = tx.prepare(
            "INSERT INTO study_suggestions(batch_id, word_id, suggested_at, position) VALUES (?, ?, ?, ?)",
        )?;
        for (position, word) in round.words.iter().enumerate() {
            insert.execute(params![
                round.id,
                word.id,
                round.suggested_at,
                position as u32
            ])?;
        }
    }
    tx.commit()?;
    Ok(serde_json::to_value(round)?)
}

pub fn history(db: &Connection) -> AppResult<Value> {
    let cutoff = now() - COOLDOWN;
    db.execute(
        "DELETE FROM study_suggestions WHERE suggested_at <= ?",
        [cutoff],
    )?;
    let mut statement = db.prepare(
        "WITH batches AS (
            SELECT batch_id, max(suggested_at) AS time, max(rowid) AS most_recent
            FROM study_suggestions WHERE suggested_at > ?1 GROUP BY batch_id
        )
        SELECT w.id, w.word, w.pos, w.meaning, w.lookup_count, w.suggestions_enabled, b.batch_id, b.time
        FROM batches b JOIN study_suggestions s USING(batch_id) JOIN words w ON w.id = s.word_id
        WHERE s.suggested_at > ?1
        ORDER BY b.time DESC, b.most_recent DESC, s.position",
    )?;
    let rows = statement.query_map([cutoff], |row| {
        Ok((
            StudyWord::from_row(row)?,
            row.get::<_, String>(6)?,
            row.get::<_, i64>(7)?,
        ))
    })?;
    let mut rounds: Vec<Round> = Vec::new();
    for row in rows {
        let (word, id, suggested_at) = row?;
        if let Some(round) = rounds.last_mut().filter(|round| round.id == id) {
            round.words.push(word);
        } else {
            rounds.push(Round {
                id,
                suggested_at,
                words: vec![word],
            });
        }
    }
    Ok(serde_json::to_value(rounds)?)
}

pub fn events(db: &Connection, word: &str) -> AppResult<Vec<Event>> {
    let mut statement = db.prepare(
        "SELECT batch_id, suggested_at, position FROM study_suggestions
         WHERE word_id = ? AND suggested_at > ? ORDER BY suggested_at, batch_id",
    )?;
    let rows = statement.query_map(params![word, now() - COOLDOWN], |row| {
        Ok(Event {
            batch_id: row.get(0)?,
            suggested_at: row.get(1)?,
            position: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn restore_events(db: &Connection, word: &str, events: &[Event]) -> AppResult<()> {
    if events.is_empty() {
        return Ok(());
    }
    let now = now();
    let mut statement = db.prepare(
        "INSERT OR IGNORE INTO study_suggestions(batch_id, word_id, suggested_at, position) VALUES (?, ?, ?, ?)",
    )?;
    for event in events {
        let batch = field(&event.batch_id, "Mã lượt gợi ý", 160, true)?;
        if event.position >= BATCH_SIZE || event.suggested_at > now + 86_400 {
            return Err("Lịch sử gợi ý trong bản sao lưu không hợp lệ.".into());
        }
        if event.suggested_at > now - COOLDOWN {
            statement.execute(params![batch, word, event.suggested_at, event.position])?;
        }
    }
    Ok(())
}
