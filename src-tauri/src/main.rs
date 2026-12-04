mod dictionary;
mod study;
mod transfer;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
async fn dictionary(app: AppHandle, action: String, mut args: Value) -> Result<Value, String> {
    let data = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    let path = data.join("dictionary.sqlite3");
    if action == "clear_dictionary" {
        let backup_dir = app
            .path()
            .download_dir()
            .ok()
            .filter(|path| path.is_dir())
            .unwrap_or_else(|| data.join("backups"));
        args = json!({ "confirmation": args.get("confirmation"), "directory": backup_dir });
    }
    tauri::async_runtime::spawn_blocking(move || dictionary::run(&path, &action, args))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn choose_path(app: AppHandle, kind: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dialog = app.dialog().file();
        let selected = match kind.as_str() {
            "json" => dialog.add_filter("JSON", &["json"]).blocking_pick_file(),
            "text" => dialog.add_filter("Văn bản", &["txt"]).blocking_pick_file(),
            "audio" => dialog.blocking_pick_folder(),
            "export" => dialog
                .add_filter("JSON", &["json"])
                .set_file_name("MTdic-backup.json")
                .blocking_save_file(),
            _ => return Err("Loại hộp thoại không hợp lệ.".to_owned()),
        };
        selected
            .map(|file| {
                file.into_path()
                    .map_err(|error| error.to_string())?
                    .into_os_string()
                    .into_string()
                    .map_err(|_| "Tên đường dẫn phải dùng UTF-8.".to_owned())
            })
            .transpose()
    })
    .await
    .map_err(|error| error.to_string())?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![dictionary, choose_path])
        .run(tauri::generate_context!())
        .expect("MTdic could not start");
}
