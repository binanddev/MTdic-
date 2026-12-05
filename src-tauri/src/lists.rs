use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::dictionary::{field, id, now, AppResult};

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
    #[serde(default)]
    words: Vec<WordKey>,
}

#[derive(Serialize, Deserialize)]
struct WordKey {
    word: String,
    #[serde(default)]
    pos: String,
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

fn insert_list(db: &Connection, name: &str, description: &str) -> AppResult<String> {
    let list = id();
    db.execute(
        "INSERT INTO word_lists(id,name,description,created_at) VALUES (?,?,?,?)",
        params![list, name, description, now()],
    )?;
    Ok(list)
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
         EXISTS(SELECT 1 FROM word_list_items i WHERE i.list_id=l.id AND i.word_id=?)
         FROM word_lists l ORDER BY l.name, l.id")?;
    let rows = statement.query_map([args.word_id], |row| {
        Ok(json!({"id":row.get::<_,String>(0)?,"name":row.get::<_,String>(1)?,"description":row.get::<_,String>(2)?,
            "count":row.get::<_,u32>(3)?,"included":row.get::<_,bool>(4)?}))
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
        "SELECT w.id, w.word, w.pos, w.meaning, w.family_id FROM word_list_items i JOIN words w ON w.id=i.word_id
         WHERE i.list_id=? ORDER BY i.added_at DESC, i.rowid DESC")?;
    let rows = statement.query_map([args.id], |row| {
        Ok((row.get::<_, Option<String>>(4)?, ListWord::from_row(row)?))
    })?;
    let mut result = Vec::new();
    for row in rows {
        let (family, word) = row?;
        let relatives: Vec<_> = family
            .as_ref()
            .and_then(|family| families.get(family))
            .into_iter()
            .flatten()
            .filter(|relative| relative.id != word.id)
            .collect();
        let mut item = serde_json::to_value(word)?;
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
        insert_list(&tx, &name, &description)?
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

pub fn backup(db: &Connection) -> AppResult<Vec<BackupList>> {
    let mut query = db.prepare("SELECT id,name,description FROM word_lists ORDER BY name")?;
    let mut words = db.prepare(
        "SELECT w.word,w.pos FROM word_list_items i JOIN words w ON w.id=i.word_id
         WHERE i.list_id=? ORDER BY i.added_at,i.rowid",
    )?;
    let mut result = Vec::new();
    let rows = query.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get(1)?, row.get(2)?))
    })?;
    for row in rows {
        let (list, name, description) = row?;
        let entries = words.query_map([list], |row| {
            Ok(WordKey {
                word: row.get(0)?,
                pos: row.get(1)?,
            })
        })?;
        result.push(BackupList {
            name,
            description,
            words: entries.collect::<rusqlite::Result<_>>()?,
        });
    }
    Ok(result)
}

pub fn restore(db: &Connection, lists: &[BackupList]) -> AppResult<()> {
    for list in lists {
        let name = field(&list.name, "Tên danh sách", 100, true)?;
        let description = field(&list.description, "Mô tả", 500, false)?;
        let list_id = match name_owner(db, &name)? {
            Some(id) => id,
            None => insert_list(db, &name, &description)?,
        };
        for key in &list.words {
            let word = field(&key.word, "Mặt chữ", 160, true)?;
            let pos = field(&key.pos, "Loại từ", 160, false)?;
            db.execute(
                "INSERT OR IGNORE INTO word_list_items(list_id,word_id,added_at)
                 SELECT ?1,id,?2 FROM words WHERE word=?3 AND pos=?4",
                params![list_id, now(), word, pos],
            )?;
        }
    }
    Ok(())
}

pub fn run(db: &mut Connection, action: &str, args: Value) -> AppResult<Value> {
    match action {
        "lists" => index(db, serde_json::from_value(args)?),
        "list_items" => items(db, serde_json::from_value(args)?),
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
