use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    dictionary::{self, field, id, now, AppResult},
    study,
};

pub(crate) fn upgrade_notebooks(db: &Connection) -> AppResult<()> {
    db.execute_batch(
        "ALTER TABLE word_lists ADD COLUMN study_date TEXT;
         CREATE UNIQUE INDEX word_lists_study_date ON word_lists(study_date);
         ALTER TABLE word_list_items ADD COLUMN note TEXT NOT NULL DEFAULT '';
         ALTER TABLE word_list_items ADD COLUMN reviewed_at INTEGER;",
    )?;
    Ok(())
}

#[derive(Deserialize)]
struct ListId {
    id: String,
}

#[derive(Deserialize)]
struct ListQuery {
    word_id: Option<String>,
}

#[derive(Deserialize)]
struct Save {
    id: Option<String>,
    name: String,
    #[serde(default)]
    description: String,
    word_id: Option<String>,
}

#[derive(Deserialize)]
struct Membership {
    list_id: String,
    word_id: String,
    included: bool,
}

#[derive(Deserialize)]
struct Today {
    date: String,
    name: String,
    word_id: Option<String>,
}

#[derive(Deserialize)]
struct ItemKey {
    list_id: String,
    word_id: String,
}

#[derive(Deserialize)]
struct ItemNote {
    #[serde(flatten)]
    item: ItemKey,
    note: String,
}

#[derive(Deserialize)]
struct Review {
    #[serde(flatten)]
    item: ItemKey,
    reviewed: bool,
}

#[derive(Deserialize)]
struct Language {
    language: String,
}

#[derive(Deserialize)]
struct Preferences {
    language: String,
    theme: String,
    font_size: String,
}

#[derive(Serialize, Deserialize)]
pub struct BackupList {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    study_date: Option<String>,
    #[serde(default)]
    words: Vec<WordKey>,
}

#[derive(Serialize, Deserialize)]
struct WordKey {
    word: String,
    #[serde(default)]
    pos: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reviewed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    added_at: Option<i64>,
}

fn exists(db: &Connection, list: &str) -> AppResult<()> {
    if db
        .query_row("SELECT 1 FROM word_lists WHERE id = ?", [list], |_| Ok(()))
        .optional()?
        .is_none()
    {
        return Err("Không tìm thấy danh sách.".into());
    }
    Ok(())
}

fn name_owner(db: &Connection, name: &str) -> AppResult<Option<String>> {
    Ok(db
        .query_row("SELECT id FROM word_lists WHERE name = ?", [name], |row| {
            row.get(0)
        })
        .optional()?)
}

fn insert_list(
    db: &Connection,
    name: &str,
    description: &str,
    date: Option<&str>,
) -> AppResult<String> {
    let list = id();
    db.execute(
        "INSERT INTO word_lists(id,name,description,created_at,study_date) VALUES (?,?,?,?,?)",
        params![list, name, description, now(), date],
    )?;
    Ok(list)
}

fn valid_study_date(value: &str) -> AppResult<&str> {
    let parsed = (|| {
        let mut parts = value.split('-');
        let year = parts.next()?.parse().ok()?;
        let month = time::Month::try_from(parts.next()?.parse::<u8>().ok()?).ok()?;
        let day = parts.next()?.parse().ok()?;
        time::Date::from_calendar_date(year, month, day).ok()
    })();
    if parsed.is_some_and(|date| date.to_string() == value) {
        Ok(value)
    } else {
        Err("Ngày buổi học không hợp lệ.".into())
    }
}

fn ensure_daily(db: &Connection, date: &str, name: &str, description: &str) -> AppResult<String> {
    if let Some(id) = db
        .query_row(
            "SELECT id FROM word_lists WHERE study_date = ?",
            [date],
            |row| row.get(0),
        )
        .optional()?
    {
        return Ok(id);
    }
    if name_owner(db, name)?.is_none() {
        return insert_list(db, name, description, Some(date));
    }
    // Leave room for the numeric suffix and keep any manually named notebook intact.
    let prefix: String = name.chars().take(85).collect();
    for suffix in 2.. {
        let candidate = format!("{prefix} ({suffix})");
        if name_owner(db, &candidate)?.is_none() {
            return insert_list(db, &candidate, description, Some(date));
        }
    }
    unreachable!()
}

fn today(db: &mut Connection, args: Today) -> AppResult<Value> {
    let date = valid_study_date(&args.date)?;
    let name = field(&args.name, "Tên danh sách", 100, true)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let list = ensure_daily(&tx, date, &name, "")?;
    if let Some(word) = args.word_id {
        insert_item(&tx, &list, &word)?;
    }
    tx.commit()?;
    Ok(json!({"id":list}))
}

fn insert_item(db: &Connection, list: &str, word: &str) -> AppResult<()> {
    if db
        .query_row("SELECT 1 FROM words WHERE id = ?", [word], |_| Ok(()))
        .optional()?
        .is_none()
    {
        return Err("Không tìm thấy mục từ.".into());
    }
    db.execute(
        "INSERT OR IGNORE INTO word_list_items(list_id,word_id,added_at) VALUES (?,?,?)",
        params![list, word, now()],
    )?;
    Ok(())
}

fn index(db: &Connection, args: ListQuery) -> AppResult<Value> {
    let mut statement = db.prepare(
        "SELECT l.id, l.name, l.description, (SELECT count(*) FROM word_list_items i WHERE i.list_id=l.id),
         EXISTS(SELECT 1 FROM word_list_items i WHERE i.list_id=l.id AND i.word_id=?),
         l.study_date,
         (SELECT count(*) FROM word_list_items i WHERE i.list_id=l.id AND i.reviewed_at IS NOT NULL)
         FROM word_lists l ORDER BY l.study_date DESC, l.name, l.id")?;
    let rows = statement.query_map([args.word_id], |row| {
        Ok(json!({"id":row.get::<_,String>(0)?,"name":row.get::<_,String>(1)?,"description":row.get::<_,String>(2)?,
            "count":row.get::<_,u32>(3)?,"included":row.get::<_,bool>(4)?,
            "study_date":row.get::<_,Option<String>>(5)?,"reviewed":row.get::<_,u32>(6)?}))
    })?;
    Ok(json!(rows.collect::<rusqlite::Result<Vec<_>>>()?))
}

#[derive(Deserialize)]
struct ItemsQuery {
    id: String,
    #[serde(default)]
    include_family: bool,
}

#[derive(Serialize)]
struct ListWord {
    id: String,
    word: String,
    pos: String,
    meaning: String,
}

impl ListWord {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            word: row.get(1)?,
            pos: row.get(2)?,
            meaning: row.get(3)?,
        })
    }
}

fn items(db: &Connection, args: ItemsQuery) -> AppResult<Value> {
    exists(db, &args.id)?;
    let mut families: HashMap<String, Vec<ListWord>> = HashMap::new();
    if args.include_family {
        let mut statement = db.prepare(
            "SELECT w.id, w.word, w.pos, w.meaning, w.family_id FROM words w
             JOIN (SELECT DISTINCT saved.family_id AS id FROM word_list_items i
                   JOIN words saved ON saved.id=i.word_id
                   WHERE i.list_id=? AND saved.family_id IS NOT NULL) f ON f.id=w.family_id
             ORDER BY w.word COLLATE NOCASE,w.pos,w.id",
        )?;
        let rows = statement.query_map([&args.id], |row| {
            Ok((row.get(4)?, ListWord::from_row(row)?))
        })?;
        for row in rows {
            let (family, word) = row?;
            families.entry(family).or_default().push(word);
        }
    }
    let mut statement = db.prepare(
        "SELECT w.id, w.word, w.pos, w.meaning, w.family_id, i.note != '', i.reviewed_at IS NOT NULL
         FROM word_list_items i JOIN words w ON w.id=i.word_id
         WHERE i.list_id=? ORDER BY i.added_at DESC, i.rowid DESC")?;
    let rows = statement.query_map([args.id], |row| {
        Ok((
            row.get::<_, Option<String>>(4)?,
            ListWord::from_row(row)?,
            row.get::<_, bool>(5)?,
            row.get::<_, bool>(6)?,
        ))
    })?;
    let mut result = Vec::new();
    for row in rows {
        let (family, word, has_note, reviewed) = row?;
        let relatives: Vec<_> = family
            .as_ref()
            .and_then(|family| families.get(family))
            .into_iter()
            .flatten()
            .filter(|relative| relative.id != word.id)
            .collect();
        let mut item = serde_json::to_value(word)?;
        item["has_note"] = json!(has_note);
        item["reviewed"] = json!(reviewed);
        if !relatives.is_empty() {
            item["family"] = json!(relatives);
        }
        result.push(item);
    }
    Ok(json!(result))
}

fn save(db: &mut Connection, args: Save) -> AppResult<Value> {
    let name = field(&args.name, "Tên danh sách", 100, true)?;
    let description = field(&args.description, "Mô tả", 500, false)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(owner) = name_owner(&tx, &name)? {
        if args.id.as_deref() != Some(owner.as_str()) {
            return Err("Tên danh sách đã tồn tại.".into());
        }
    }
    let list = if let Some(list) = args.id {
        exists(&tx, &list)?;
        tx.execute(
            "UPDATE word_lists SET name=?,description=? WHERE id=?",
            params![name, description, list],
        )?;
        list
    } else {
        insert_list(&tx, &name, &description, None)?
    };
    if let Some(word) = args.word_id {
        insert_item(&tx, &list, &word)?;
    }
    tx.commit()?;
    Ok(json!({"id":list}))
}

fn membership(db: &mut Connection, args: Membership) -> AppResult<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    exists(&tx, &args.list_id)?;
    if args.included {
        insert_item(&tx, &args.list_id, &args.word_id)?;
    } else {
        tx.execute(
            "DELETE FROM word_list_items WHERE list_id=? AND word_id=?",
            params![args.list_id, args.word_id],
        )?;
    }
    tx.commit()?;
    Ok(json!(true))
}

fn item_detail(db: &Connection, item: ItemKey) -> AppResult<Value> {
    let note: String = db
        .query_row(
            "SELECT note FROM word_list_items WHERE list_id=? AND word_id=?",
            params![item.list_id, item.word_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or("Mục từ không còn trong sổ.")?;
    Ok(json!({"note": note, "detail": dictionary::detail(db, &item.word_id)?}))
}

fn update_item(
    db: &Connection,
    item: &ItemKey,
    note: Option<&str>,
    reviewed: Option<bool>,
) -> AppResult<Value> {
    if db.execute(
        "UPDATE word_list_items SET note = COALESCE(?1, note),
           reviewed_at = CASE ?2 WHEN 1 THEN COALESCE(reviewed_at, ?3) WHEN 0 THEN NULL ELSE reviewed_at END
         WHERE list_id = ?4 AND word_id = ?5",
        params![note, reviewed, now(), item.list_id, item.word_id],
    )? == 0 {
        return Err("Mục từ không còn trong sổ.".into());
    }
    Ok(json!(true))
}

pub fn backup(db: &Connection) -> AppResult<Vec<BackupList>> {
    let mut query =
        db.prepare("SELECT id,name,description,study_date FROM word_lists ORDER BY name")?;
    let mut words = db.prepare(
        "SELECT w.word,w.pos,i.note,i.reviewed_at,i.added_at FROM word_list_items i JOIN words w ON w.id=i.word_id
         WHERE i.list_id=? ORDER BY i.added_at,i.rowid",
    )?;
    let mut result = Vec::new();
    let rows = query.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
        ))
    })?;
    for row in rows {
        let (list, name, description, study_date) = row?;
        let entries = words.query_map([list], |row| {
            Ok(WordKey {
                word: row.get(0)?,
                pos: row.get(1)?,
                note: row.get(2)?,
                reviewed_at: row.get(3)?,
                added_at: row.get(4)?,
            })
        })?;
        result.push(BackupList {
            name,
            description,
            study_date,
            words: entries.collect::<rusqlite::Result<_>>()?,
        });
    }
    Ok(result)
}

pub fn restore(db: &Connection, lists: &[BackupList]) -> AppResult<()> {
    for list in lists {
        let name = field(&list.name, "Tên danh sách", 100, true)?;
        let description = field(&list.description, "Mô tả", 500, false)?;
        let list_id = if let Some(date) = &list.study_date {
            ensure_daily(db, valid_study_date(date)?, &name, &description)?
        } else {
            match name_owner(db, &name)? {
                Some(id) => id,
                None => insert_list(db, &name, &description, None)?,
            }
        };
        for key in &list.words {
            let word = field(&key.word, "Mặt chữ", 160, true)?;
            let note = study::validate_note(&key.note)?;
            db.execute(
                "INSERT INTO word_list_items(list_id,word_id,added_at,note,reviewed_at)
                 SELECT ?1,id,?2,?3,?4 FROM words WHERE word=?5
                 ON CONFLICT(list_id,word_id) DO UPDATE SET
                     added_at = min(added_at, excluded.added_at),
                     note = CASE WHEN note = '' THEN excluded.note ELSE note END,
                     reviewed_at = CASE WHEN reviewed_at IS NULL THEN excluded.reviewed_at
                                        WHEN excluded.reviewed_at IS NULL THEN reviewed_at
                                        ELSE max(reviewed_at, excluded.reviewed_at) END",
                params![
                    list_id,
                    key.added_at.unwrap_or_else(now),
                    note,
                    key.reviewed_at,
                    word
                ],
            )?;
        }
    }
    Ok(())
}

pub fn run(db: &mut Connection, action: &str, args: Value) -> AppResult<Value> {
    match action {
        "lists" => index(db, serde_json::from_value(args)?),
        "list_items" => items(db, serde_json::from_value(args)?),
        "notebook_today" => today(db, serde_json::from_value(args)?),
        "notebook_entry" => item_detail(db, serde_json::from_value(args)?),
        "notebook_note" => {
            let args: ItemNote = serde_json::from_value(args)?;
            let note = study::validate_note(&args.note)?;
            update_item(db, &args.item, Some(&note), None)
        }
        "notebook_review" => {
            let args: Review = serde_json::from_value(args)?;
            update_item(db, &args.item, None, Some(args.reviewed))
        }
        "list_save" => save(db, serde_json::from_value(args)?),
        "list_membership" => membership(db, serde_json::from_value(args)?),
        "list_delete" => {
            let args: ListId = serde_json::from_value(args)?;
            if db.execute("DELETE FROM word_lists WHERE id=?", [&args.id])? == 0 {
                return Err("Không tìm thấy danh sách.".into());
            }
            Ok(json!(true))
        }
        "get_preferences" => Ok(db.query_row(
            "SELECT COALESCE((SELECT value FROM app_preferences WHERE key='language'), 'vi'),
                    COALESCE((SELECT value FROM app_preferences WHERE key='theme'), 'light'),
                    COALESCE((SELECT value FROM app_preferences WHERE key='font_size'), 'medium')",
            [],
            |row| {
                Ok(json!({
                    "language": row.get::<_, String>(0)?,
                    "theme": row.get::<_, String>(1)?,
                    "font_size": row.get::<_, String>(2)?,
                }))
            },
        )?),
        "set_preferences" => {
            let prefs: Preferences = serde_json::from_value(args)?;
            if !matches!(prefs.language.as_str(), "vi" | "en")
                || !matches!(prefs.theme.as_str(), "light" | "dark" | "system")
                || !matches!(
                    prefs.font_size.as_str(),
                    "small" | "medium" | "large" | "extra_large"
                )
            {
                return Err("Cài đặt không hợp lệ.".into());
            }
            db.execute(
                "INSERT INTO app_preferences(key, value) VALUES
                 ('language', ?), ('theme', ?), ('font_size', ?)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![prefs.language, prefs.theme, prefs.font_size],
            )?;
            Ok(json!({
                "language": prefs.language,
                "theme": prefs.theme,
                "font_size": prefs.font_size,
            }))
        }
        "get_language" => {
            let result: Option<String> = db
                .query_row(
                    "SELECT value FROM app_preferences WHERE key='language'",
                    [],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(json!(result.unwrap_or_else(|| "vi".to_owned())))
        }
        "set_language" => {
            let args: Language = serde_json::from_value(args)?;
            if !matches!(args.language.as_str(), "vi" | "en") {
                return Err("Ngôn ngữ không được hỗ trợ.".into());
            }
            db.execute(
                "INSERT INTO app_preferences(key,value) VALUES ('language',?)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [&args.language],
            )?;
            Ok(json!(args.language))
        }
        _ => Err("Thao tác không được hỗ trợ.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_lists_become_notebooks_and_daily_learning_notes_are_independent() -> AppResult<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("dictionary.sqlite3");
        let db = dictionary::prepare(&path)?;
        let word: String = db.query_row("SELECT id FROM words WHERE word='prove'", [], |row| {
            row.get(0)
        })?;
        db.execute_batch(
            "DROP INDEX word_lists_study_date;
             ALTER TABLE word_lists DROP COLUMN study_date;
             ALTER TABLE word_list_items DROP COLUMN note;
             ALTER TABLE word_list_items DROP COLUMN reviewed_at;
             PRAGMA user_version = 7;
             INSERT INTO word_lists(id,name,created_at) VALUES ('old','My old list',0);",
        )?;
        db.execute("INSERT INTO word_list_items VALUES ('old', ?, 0)", [&word])?;
        drop(db);

        let mut db = dictionary::prepare(&path)?;
        let old = json!({"list_id": "old", "word_id": word});
        assert_eq!(run(&mut db, "notebook_entry", old.clone())?["note"], "");
        let daily = json!({"date": "2026-12-13", "name": "Buổi học 13/12/2026", "word_id": word});
        let opened = run(&mut db, "notebook_today", daily.clone())?;
        assert_eq!(run(&mut db, "notebook_today", daily)?, opened);
        assert!(run(
            &mut db,
            "notebook_today",
            json!({"date": "2026-02-29", "name": "Invalid"})
        )
        .is_err());
        let list = opened["id"].as_str().unwrap();
        let daily_item = json!({"list_id": list, "word_id": word});
        let mut edit = daily_item.clone();
        edit["note"] = json!("Write a sentence using prove.");
        run(&mut db, "notebook_note", edit)?;
        let mut review = daily_item.clone();
        review["reviewed"] = json!(true);
        run(&mut db, "notebook_review", review.clone())?;

        let index = run(&mut db, "lists", json!({"word_id": word}))?;
        assert_eq!(index[0]["study_date"], "2026-12-13");
        assert_eq!(index[0]["count"], 1);
        assert_eq!(index[0]["reviewed"], 1);
        assert_eq!(index[1]["study_date"], Value::Null);
        let saved = run(&mut db, "notebook_entry", daily_item.clone())?;
        assert_eq!(saved["note"], "Write a sentence using prove.");
        assert_eq!(saved["detail"]["note"], "");
        assert_eq!(run(&mut db, "notebook_entry", old)?["note"], "");
        review["reviewed"] = json!(false);
        run(&mut db, "notebook_review", review)?;
        assert_eq!(
            run(&mut db, "list_items", json!({"id": list}))?[0]["reviewed"],
            false
        );
        assert_eq!(
            run(&mut db, "notebook_entry", daily_item)?["note"],
            saved["note"]
        );
        let extra_words = (1..=12)
            .map(|number| format!("zz-review-{number}"))
            .collect::<Vec<_>>()
            .join("\n");
        dictionary::run(
            &path,
            "apply_import",
            json!({
                "format": "text", "mode": "skip", "content": extra_words,
            }),
        )?;
        let more = db
            .prepare("SELECT id FROM words WHERE word LIKE 'zz-review-%'")?
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for word_id in more {
            run(
                &mut db,
                "list_membership",
                json!({"list_id": list, "word_id": word_id, "included": true}),
            )?;
        }
        assert_eq!(run(&mut db, "lists", json!({}))?[0]["count"], 13);
        Ok(())
    }
}
