use base64::{engine::general_purpose::STANDARD, Engine as _};
use rusqlite::{
    functions::FunctionFlags, params, Connection, OptionalExtension, Row, TransactionBehavior,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::Path, time::Duration};
use time::OffsetDateTime;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
use uuid::Uuid;

use crate::{kokoro, lists, study, transfer};

mod usage;
pub use usage::Usage;
pub(crate) use usage::{
    merge_entries, migrate_legacy_usages, parts_of_speech, replace_meanings, set_usages, usage_meaning, usages,
};

pub type AppResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub const WORD_COLUMNS: &str = "id, word, pos, ipa, meaning, family_id, audio_file, keywords, note, lookup_count, suggestions_enabled";
const PAGE_SIZE: usize = 60;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Example {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_id: Option<String>,
    pub sentence: String,
    pub translation: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Entry {
    pub word: String,
    #[serde(default)]
    pub pos: String,
    #[serde(default)]
    pub ipa: String,
    #[serde(default)]
    pub meaning: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub usages: Vec<Usage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keywords: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lookup_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestions_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggestion_history: Vec<study::Event>,
    pub family_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_file: Option<String>,
    #[serde(default)]
    pub examples: Vec<Example>,
}

#[derive(Serialize)]
pub struct StoredWord {
    pub id: String,
    pub word: String,
    pub pos: String,
    pub ipa: String,
    pub meaning: String,
    pub family_id: Option<String>,
    pub audio_file: Option<String>,
    pub keywords: String,
    pub note: String,
    pub lookup_count: u32,
    pub suggestions_enabled: bool,
}

impl StoredWord {
    pub fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            word: row.get(1)?,
            pos: row.get(2)?,
            ipa: row.get(3)?,
            meaning: row.get(4)?,
            family_id: row.get(5)?,
            audio_file: row.get(6)?,
            keywords: row.get(7)?,
            note: row.get(8)?,
            lookup_count: row.get(9)?,
            suggestions_enabled: row.get(10)?,
        })
    }
}

pub fn id() -> String {
    Uuid::new_v4().to_string()
}

pub fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

pub fn field(value: &str, label: &str, max: usize, required: bool) -> AppResult<String> {
    let value: String = value.trim().nfc().collect();
    if required && value.is_empty() {
        return Err(format!("Thiếu {}.", label.to_lowercase()).into());
    }
    if value.chars().count() > max || value.contains('\0') {
        return Err(format!("{label} không hợp lệ hoặc vượt quá {max} ký tự.").into());
    }
    Ok(value)
}

pub fn example_key(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn validate_entry(entry: Entry) -> AppResult<Entry> {
    let Entry {
        word,
        pos,
        ipa,
        meaning,
        usages,
        keywords,
        note,
        lookup_count,
        suggestions_enabled,
        suggestion_history,
        family_group,
        audio_file,
        mut examples,
    } = entry;
    let usages = usage::validate_usages(usages, &meaning, &mut examples)?;
    let mut unique: Vec<Example> = Vec::new();
    let mut index = std::collections::HashMap::new();
    for example in examples {
        let sentence = field(&example.sentence, "Câu ví dụ", 3000, false)?;
        let translation = field(
            example.translation.as_deref().unwrap_or(""),
            "Bản dịch",
            3000,
            false,
        )?;
        let translation = (!translation.is_empty()).then_some(translation);
        if sentence.is_empty() {
            if translation.is_some() {
                return Err("Hãy nhập câu tiếng Anh cho bản dịch đã điền.".into());
            }
            continue;
        }
        let key = (example.usage_id.clone(), example_key(&sentence));
        match index.entry(key) {
            std::collections::hash_map::Entry::Occupied(found) => {
                let position: usize = *found.get();
                if unique[position].translation.is_none() {
                    unique[position].translation = translation;
                }
            }
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(unique.len());
                unique.push(Example {
                    id: None,
                    usage_id: example.usage_id,
                    sentence,
                    translation,
                });
            }
        }
    }
    let family = field(
        family_group.as_deref().unwrap_or(""),
        "Tên nhóm",
        160,
        false,
    )?;
    let audio = field(
        audio_file.as_deref().unwrap_or(""),
        "Tên file MP3",
        255,
        false,
    )?;
    if !audio.is_empty()
        && (audio.contains(['/', '\\']) || !audio.to_ascii_lowercase().ends_with(".mp3"))
    {
        return Err("audio_file phải là tên một file .mp3.".into());
    }
    Ok(Entry {
        word: field(&word, "Từ vựng", 160, true)?,
        pos: field(&parts_of_speech(&pos), "Loại từ", 160, false)?,
        ipa: field(&ipa, "IPA", 160, false)?,
        meaning: usage_meaning(&usages),
        usages,
        keywords: keywords
            .map(|value| field(&value, "Từ khóa liên quan", 1000, false))
            .transpose()?,
        note: note.as_deref().map(study::validate_note).transpose()?,
        lookup_count,
        suggestions_enabled,
        suggestion_history,
        family_group: (!family.is_empty()).then_some(family),
        audio_file: (!audio.is_empty()).then_some(audio),
        examples: unique,
    })
}

pub(crate) fn fold(value: &str) -> String {
    value
        .to_lowercase()
        .nfd()
        .filter(|letter| !is_combining_mark(*letter))
        .map(|letter| if letter == 'đ' { 'd' } else { letter })
        .collect()
}

pub(crate) fn prepare(path: &Path) -> AppResult<Connection> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(10))?;
    db.pragma_update(None, "foreign_keys", true)?;
    register_search(&db)?;
    if db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))? < 8 {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version = tx.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))?;
        match version {
            0 => tx.execute_batch(include_str!("schema.sql"))?,
            1 => {
                tx.execute_batch("ALTER TABLE words ADD COLUMN keywords TEXT NOT NULL DEFAULT '';")?
            }
            _ => {}
        }
        if version < 3 {
            tx.execute_batch(include_str!("learning.sql"))?;
        }
        if version < 4 {
            tx.execute_batch(include_str!("lists.sql"))?;
        }
        if version < 5 {
            tx.execute_batch(
                "CREATE TABLE pronunciation_audio (text TEXT PRIMARY KEY NOT NULL, data BLOB NOT NULL);",
            )?;
        }
        if (1..6).contains(&version) {
            tx.execute_batch("ALTER TABLE words ADD COLUMN usages TEXT NOT NULL DEFAULT '[]';")?;
        }
        if (1..7).contains(&version) {
            tx.execute_batch("ALTER TABLE examples ADD COLUMN usage_id TEXT;")?;
            migrate_legacy_usages(&tx)?;
        }
        if version == 0 {
            for entry in transfer::parse_text(include_str!("starter.txt"))? {
                let entry = validate_entry(entry)?;
                let family = group(&tx, entry.family_group.as_deref())?;
                insert_word(&tx, &entry, family.as_deref(), None)?;
            }
        }
        if version < 6 {
            usage::consolidate_headwords(&tx)?;
        }
        if version < 8 {
            lists::upgrade_notebooks(&tx)?;
            tx.pragma_update(None, "user_version", 8)?;
        }
        tx.commit()?;
    }
    Ok(db)
}

pub fn group(db: &Connection, label: Option<&str>) -> AppResult<Option<String>> {
    let Some(label) = label else { return Ok(None) };
    let found = db
        .query_row(
            "SELECT family_id FROM family_groups WHERE name = ?",
            [label],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    if found.is_some() {
        return Ok(found);
    }
    let family = id();
    db.execute(
        "INSERT INTO family_groups(name, family_id) VALUES (?, ?)",
        params![label, family],
    )?;
    Ok(Some(family))
}

pub fn get_word(db: &Connection, id: &str) -> AppResult<StoredWord> {
    db.query_row(
        &format!("SELECT {WORD_COLUMNS} FROM words WHERE id = ?"),
        [id],
        StoredWord::from_row,
    )
    .optional()?
    .ok_or_else(|| "Không tìm thấy mục từ.".into())
}

pub fn examples(db: &Connection, id: &str) -> AppResult<Vec<Example>> {
    let mut statement = db.prepare(
        "SELECT id, sentence, translation, usage_id FROM examples WHERE word_id = ? ORDER BY rowid",
    )?;
    let rows = statement.query_map([id], |row| {
        Ok(Example {
            id: row.get(0)?,
            sentence: row.get(1)?,
            translation: row.get(2)?,
            usage_id: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn insert_examples(db: &Connection, word_id: &str, examples: &[Example]) -> AppResult<()> {
    let mut statement =
        db.prepare("INSERT INTO examples(id, word_id, sentence, translation, usage_id) VALUES (?, ?, ?, ?, ?)")?;
    for example in examples {
        statement.execute(params![
            id(),
            word_id,
            example.sentence,
            example.translation,
            example.usage_id
        ])?;
    }
    Ok(())
}

pub fn insert_word(
    db: &Connection,
    entry: &Entry,
    family: Option<&str>,
    audio: Option<&str>,
) -> AppResult<String> {
    let word_id = id();
    let now = now();
    db.execute(
        "INSERT INTO words(id, word, pos, ipa, meaning, family_id, audio_file, created_at, updated_at, keywords,
                          note, lookup_count, suggestions_enabled)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![word_id, entry.word, entry.pos, entry.ipa, entry.meaning, family, audio, now, now,
            entry.keywords.as_deref().unwrap_or(""), entry.note.as_deref().unwrap_or(""),
            entry.lookup_count.unwrap_or(0), entry.suggestions_enabled.unwrap_or(true)],
    )?;
    set_usages(db, &word_id, &entry.usages)?;
    insert_examples(db, &word_id, &entry.examples)?;
    Ok(word_id)
}

pub fn existing(db: &Connection, entry: &Entry) -> AppResult<Option<StoredWord>> {
    Ok(db
        .query_row(
            &format!("SELECT {WORD_COLUMNS} FROM words WHERE word = ?"),
            [&entry.word],
            StoredWord::from_row,
        )
        .optional()?)
}

pub fn prune_audio(db: &Connection) -> AppResult<()> {
    db.execute(
        "DELETE FROM audio_assets WHERE NOT EXISTS (SELECT 1 FROM words WHERE audio_file = name)",
        [],
    )?;
    Ok(())
}

pub(crate) fn link_family(
    db: &Connection,
    current: Option<&StoredWord>,
    target_id: &str,
) -> AppResult<String> {
    if current.is_some_and(|word| word.id == target_id) {
        return Err("Hãy chọn một mục từ khác.".into());
    }
    let target = get_word(db, target_id)?;
    let prior = current.and_then(|word| word.family_id.as_deref());
    let family = match (target.family_id.as_ref(), prior) {
        (Some(family), _) => family.clone(),
        (None, Some(family)) => family.to_owned(),
        (None, None) => {
            let label = format!("{}-family", target.word.to_lowercase());
            let used = db
                .query_row(
                    "SELECT 1 FROM family_groups WHERE name = ?",
                    [&label],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();
            let label = if used || label.chars().count() > 160 {
                id()
            } else {
                label
            };
            group(db, Some(&label))?.expect("group is created with a name")
        }
    };
    if let Some(previous) = prior.filter(|previous| *previous != family) {
        db.execute(
            "UPDATE family_groups SET family_id = ? WHERE family_id = ?",
            params![family, previous],
        )?;
        db.execute(
            "UPDATE words SET family_id = ?, updated_at = ? WHERE family_id = ?",
            params![family, now(), previous],
        )?;
    }
    if target.family_id.is_none() {
        db.execute(
            "UPDATE words SET family_id = ?, updated_at = ? WHERE id = ?",
            params![family, now(), target_id],
        )?;
    }
    Ok(family)
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Search {
    query: String,
    pos: String,
    exclude: String,
    offset: u32,
    scope: String,
    #[serde(default = "enabled")]
    related: bool,
}

fn enabled() -> bool {
    true
}

#[derive(Deserialize)]
struct Select {
    id: String,
}

#[derive(Deserialize)]
struct Save {
    id: Option<String>,
    link_id: Option<String>,
    word: Entry,
    #[serde(default)]
    family_entries: Vec<Entry>,
}

#[derive(Deserialize)]
struct Pronounce {
    id: String,
    example_id: Option<String>,
    #[serde(default)]
    tts_only: bool,
}

#[derive(Serialize)]
struct Summary {
    id: String,
    word: String,
    pos: String,
    meaning: String,
}

impl Summary {
    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            word: row.get(1)?,
            pos: row.get(2)?,
            meaning: row.get(3)?,
        })
    }
}

fn match_quality(value: &str, query: &str) -> i64 {
    if value.is_empty() || query.is_empty() {
        return 0;
    }
    let text = fold(value);
    if text == query {
        3
    } else if text.contains(query) {
        2
    } else {
        let mut tokens = query.split_whitespace();
        let first = tokens.next().unwrap_or_default();
        let rest: Vec<_> = tokens.collect();
        i64::from(
            !rest.is_empty()
                && text.contains(first)
                && rest.iter().all(|token| text.contains(token)),
        )
    }
}

fn near_spelling(value: &str, query: &str) -> bool {
    if query.len() < 4 || query.contains(' ') || value.contains(' ') {
        return false;
    }
    let left: Vec<_> = fold(value).chars().collect();
    let right: Vec<_> = query.chars().collect();
    if left.len().abs_diff(right.len()) > 1 {
        return false;
    }
    let common = left.iter().zip(&right).take_while(|(a, b)| a == b).count();
    let (a, b) = (&left[common..], &right[common..]);
    match (a.len(), b.len()) {
        (0, 0) => false,
        (x, y) if x > y => a[1..] == *b,
        (x, y) if x < y => *a == b[1..],
        _ => a[1..] == b[1..] || (a.len() >= 2 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..]),
    }
}

fn shared_gloss(left: &str, right: &str) -> bool {
    let left = fold(left);
    let right = fold(right);
    left.split([',', ';', '|', '\n'])
        .map(str::trim)
        .filter(|part| part.split_whitespace().count() >= 2)
        .any(|part| {
            right
                .split([',', ';', '|', '\n'])
                .any(|other| other.trim() == part)
        })
}

pub(crate) fn register_search(db: &Connection) -> AppResult<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    db.create_scalar_function("is_blank", 1, flags, |ctx| {
        Ok(ctx.get_raw(0).as_str()?.trim().is_empty())
    })?;
    db.create_scalar_function("match_quality", 2, flags, |ctx| {
        Ok(match_quality(
            ctx.get_raw(0).as_str()?,
            ctx.get_raw(1).as_str()?,
        ))
    })?;
    db.create_scalar_function("near_spelling", 2, flags, |ctx| {
        Ok(near_spelling(
            ctx.get_raw(0).as_str()?,
            ctx.get_raw(1).as_str()?,
        ))
    })?;
    db.create_scalar_function("shared_gloss", 2, flags, |ctx| {
        Ok(shared_gloss(
            ctx.get_raw(0).as_str()?,
            ctx.get_raw(1).as_str()?,
        ))
    })?;
    db.create_scalar_function("note_text", 1, flags, |ctx| {
        Ok(study::note_text(ctx.get_raw(0).as_str()?))
    })?;
    db.create_scalar_function("has_pos", 2, flags, |ctx| {
        let pos = ctx.get_raw(0).as_str()?;
        let expected = ctx.get_raw(1).as_str()?;
        Ok(pos
            .split([',', ';'])
            .any(|part| part.trim().eq_ignore_ascii_case(expected)))
    })?;
    Ok(())
}

fn search(db: &Connection, args: Search) -> AppResult<Value> {
    let query = fold(&field(&args.query, "Tìm kiếm", 300, false)?)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let pos = field(&args.pos, "Loại từ", 160, false)?;
    let scope = match args.scope.as_str() {
        "word" | "meaning" | "examples" | "details" | "notes" => args.scope.as_str(),
        _ => "all",
    };
    let mut statement = db.prepare(
        "WITH candidates AS MATERIALIZED (
            SELECT id, word, pos, meaning, keywords, family_id, lookup_count,
                CASE WHEN :query = '' THEN 1 ELSE max(
                    CASE WHEN :scope IN ('all', 'word') THEN CASE match_quality(word, :query)
                        WHEN 3 THEN 100 WHEN 2 THEN 80 WHEN 1 THEN 68 ELSE 0 END ELSE 0 END,
                    CASE WHEN :scope IN ('all', 'meaning') THEN CASE max(
                        match_quality(meaning, :query), match_quality(keywords, :query),
                        coalesce((SELECT max(match_quality(coalesce(json_extract(u.value, '$.meaning'), ''), :query))
                                  FROM json_each(w.usages) u), 0))
                        WHEN 3 THEN 78 WHEN 2 THEN 74 WHEN 1 THEN 62 ELSE 0 END ELSE 0 END,
                    CASE WHEN :scope IN ('all', 'details') AND
                        max(match_quality(pos, :query), match_quality(ipa, :query)) > 0 THEN 58 ELSE 0 END,
                    CASE WHEN :scope IN ('all', 'examples') AND EXISTS(
                        SELECT 1 FROM examples AS e WHERE e.word_id = w.id AND
                        match_quality(e.sentence || ' ' || coalesce(e.translation, ''), :query) > 0
                    ) THEN 50 ELSE 0 END,
                    CASE WHEN :scope IN ('all', 'notes') AND match_quality(note_text(note), :query) > 0 THEN 48 ELSE 0 END,
                    CASE WHEN :scope = 'all' AND instr(:query, ' ') > 0 AND
                        match_quality(word || ' ' || meaning || ' ' || keywords || ' ' || pos || ' ' || ipa, :query) > 0
                        THEN 60 ELSE 0 END
                ) END AS score
            FROM words AS w WHERE id != :exclude AND (:pos = '' OR has_pos(pos, :pos))
        ), anchors AS MATERIALIZED (
            SELECT family_id, meaning || ';' || keywords AS gloss FROM candidates
            WHERE :related AND score >= 68 ORDER BY score DESC, id LIMIT 12
        ), ranked AS (
            SELECT id, word, pos, meaning, lookup_count,
                CASE WHEN score > 0 THEN score
                     WHEN :related AND :scope IN ('all', 'word') AND near_spelling(word, :query) THEN 32
                     WHEN EXISTS(SELECT 1 FROM anchors WHERE family_id = candidates.family_id
                         OR shared_gloss(gloss, candidates.meaning || ';' || candidates.keywords)) THEN 20
                     ELSE 0 END AS rank
            FROM candidates
        )
        SELECT id, word, pos, meaning, rank, lookup_count FROM ranked WHERE rank > 0
        ORDER BY rank DESC, lookup_count DESC, word COLLATE NOCASE, pos COLLATE NOCASE, id
        LIMIT :limit OFFSET :offset",
    )?;
    let rows = statement.query_map(
        rusqlite::named_params! {
            ":query": query, ":pos": pos, ":scope": scope, ":related": args.related,
            ":exclude": args.exclude, ":limit": (PAGE_SIZE + 1) as i64, ":offset": args.offset
        },
        |row| {
            let word = Summary::from_row(row)?;
            let rank = row.get::<_, i64>(4)?;
            let match_kind = match rank {
                20 => Some("related"),
                32 => Some("similar"),
                _ => None,
            };
            Ok((word, match_kind, row.get::<_, u32>(5)?))
        },
    )?;
    let words = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    let more = words.len() > PAGE_SIZE;
    let words: Vec<_> = words.into_iter().take(PAGE_SIZE).map(|(word, kind, lookup_count)| json!({
        "id": word.id, "word": word.word, "pos": word.pos, "meaning": word.meaning, "match_kind": kind, "lookup_count": lookup_count
    })).collect();
    Ok(json!({ "words": words, "more": more }))
}

pub(crate) fn detail(db: &Connection, id: &str) -> AppResult<Value> {
    let word = get_word(db, id)?;
    let mut statement = db.prepare(
        "SELECT id, word, pos, meaning FROM words WHERE family_id = ? AND id != ? ORDER BY word, pos",
    )?;
    let family = statement
        .query_map(params![word.family_id, word.id], Summary::from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let has_audio: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM audio_assets WHERE name = ?)
             OR EXISTS(SELECT 1 FROM pronunciation_audio WHERE text = ?)",
        params![word.audio_file, word.word.trim()],
        |row| row.get(0),
    )?;
    let examples = examples(db, &word.id)?;
    let usages = usages(db, &word.id)?;
    let mut result = serde_json::to_value(word)?;
    result["has_audio"] = json!(has_audio);
    result["family"] = json!(family);
    result["examples"] = json!(examples);
    result["usages"] = json!(usages);
    Ok(result)
}

fn save(db: &mut Connection, args: Save) -> AppResult<Value> {
    let entry = validate_entry(args.word)?;
    let family_entries = args
        .family_entries
        .into_iter()
        .filter(|draft| {
            !draft.word.trim().is_empty()
                || !draft.pos.trim().is_empty()
                || !draft.meaning.trim().is_empty()
        })
        .map(validate_entry)
        .collect::<AppResult<Vec<_>>>()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current = args.id.as_deref().map(|id| get_word(&tx, id)).transpose()?;
    if let Some(duplicate) = existing(&tx, &entry)? {
        if args.id.as_deref() != Some(duplicate.id.as_str()) {
            return Err("Mục từ này đã tồn tại. Hãy mở mục từ để thêm cách dùng.".into());
        }
    }
    let family = match args.link_id {
        Some(target) => Some(link_family(&tx, current.as_ref(), &target)?),
        None => current.as_ref().and_then(|word| word.family_id.clone()),
    };
    let id = if let Some(word) = current {
        tx.execute(
            "UPDATE words SET word = ?, pos = ?, ipa = ?, meaning = ?, family_id = ?, updated_at = ?, keywords = COALESCE(?, keywords) WHERE id = ?",
            params![entry.word, entry.pos, entry.ipa, entry.meaning, family, now(), entry.keywords, word.id],
        )?;
        set_usages(&tx, &word.id, &entry.usages)?;
        tx.execute("DELETE FROM examples WHERE word_id = ?", [&word.id])?;
        insert_examples(&tx, &word.id, &entry.examples)?;
        word.id
    } else {
        insert_word(&tx, &entry, family.as_deref(), None)?
    };
    for relative in family_entries {
        let current = get_word(&tx, &id)?;
        let target_id = match existing(&tx, &relative)? {
            Some(target) => {
                if current.id == target.id {
                    return Err(
                        "Mục từ chính không thể xuất hiện trong gia đình của chính nó.".into(),
                    );
                }
                usage::add_entry_usages(&tx, &target, relative)?;
                target.id
            }
            None => insert_word(&tx, &relative, current.family_id.as_deref(), None)?,
        };
        let family = link_family(&tx, Some(&current), &target_id)?;
        tx.execute(
            "UPDATE words SET family_id = ?, updated_at = ? WHERE id = ?",
            params![family, now(), id],
        )?;
    }
    tx.commit()?;
    Ok(json!({ "id": id }))
}

fn remove(db: &mut Connection, args: Select) -> AppResult<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if tx.execute("DELETE FROM words WHERE id = ?", [&args.id])? == 0 {
        return Err("Không tìm thấy mục từ.".into());
    }
    prune_audio(&tx)?;
    tx.commit()?;
    Ok(json!({ "id": args.id }))
}

fn pronounce(db: &Connection, data: &Path, args: Pronounce) -> AppResult<Value> {
    let word = get_word(db, &args.id)?;
    let sentence = if let Some(example_id) = args.example_id {
        db.query_row(
            "SELECT sentence FROM examples WHERE id = ? AND word_id = ?",
            params![example_id, word.id],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .ok_or("Không tìm thấy câu ví dụ.")?
    } else {
        if !args.tts_only {
            let mp3 = db
                .query_row(
                    "SELECT data FROM audio_assets WHERE name = ?",
                    [&word.audio_file],
                    |row| row.get::<_, Vec<u8>>(0),
                )
                .optional()?;
            if let Some(mp3) = mp3 {
                return Ok(
                    json!({ "mime": "audio/mpeg", "data": STANDARD.encode(mp3), "attached": true }),
                );
            }
        }
        word.word
    };
    let mp3 = match db
        .query_row(
            "SELECT data FROM pronunciation_audio WHERE text = ?",
            [sentence.trim()],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .optional()?
    {
        Some(mp3) => mp3,
        None => kokoro::mp3(data, &sentence)?,
    };
    Ok(json!({ "mime": "audio/mpeg", "data": STANDARD.encode(mp3), "attached": false }))
}

pub fn run(path: &Path, action: &str, args: Value) -> AppResult<Value> {
    let mut db = prepare(path)?;
    match action {
        "search" => search(&db, serde_json::from_value(args)?),
        "detail" => detail(&db, &serde_json::from_value::<Select>(args)?.id),
        "save" => save(&mut db, serde_json::from_value(args)?),
        "management_words" => crate::word_management::list(&db, serde_json::from_value(args)?),
        "save_management_word" => {
            crate::word_management::save(&mut db, serde_json::from_value(args)?)
        }
        "completion_template" => {
            crate::word_completion::template(&db, serde_json::from_value(args)?)
        }
        "export_completion" => crate::word_completion::export(serde_json::from_value(args)?),
        "read_completion" => crate::word_completion::read(serde_json::from_value(args)?),
        "apply_completion" => crate::word_completion::apply(&mut db, serde_json::from_value(args)?),
        "delete" => remove(&mut db, serde_json::from_value(args)?),
        "preview_import" => transfer::preview(&mut db, serde_json::from_value(args)?),
        "apply_import" => transfer::apply(&mut db, serde_json::from_value(args)?),
        "export" => transfer::export(&mut db, path, serde_json::from_value(args)?),
        "pronounce" => pronounce(
            &db,
            path.parent().ok_or("Invalid dictionary path")?,
            serde_json::from_value(args)?,
        ),
        "record_lookup" => study::record_lookup(&db, serde_json::from_value(args)?),
        "save_note" => study::save_note(&db, serde_json::from_value(args)?),
        "study_preference" => study::prefer(&db, serde_json::from_value(args)?),
        "study_suggest" => study::suggest(&mut db),
        "study_history" => study::history(&db),
        "clear_dictionary" => transfer::clear(&mut db, path, serde_json::from_value(args)?),
        _ => lists::run(&mut db, action, args),
    }
}
