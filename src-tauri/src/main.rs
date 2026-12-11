#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod audio_batch;
mod dictionary;
mod kokoro;
mod lists;
mod study;
mod transfer;
mod word_completion;
mod word_management;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager, Theme};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
fn kokoro_resources(
    app: AppHandle,
    job: tauri::State<'_, kokoro::resources::Job>,
    action: Option<kokoro::resources::Action>,
    local: Option<std::path::PathBuf>,
) -> Result<kokoro::resources::Status, String> {
    let data = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    if let (true, Some(action)) = (kokoro::SUPPORTED, action) {
        job.start(data.clone(), action, local);
    }
    Ok(job.status(&data))
}

#[tauri::command]
fn audio_batch(
    app: AppHandle,
    job: tauri::State<'_, audio_batch::Job>,
    request: Option<audio_batch::Request>,
) -> Result<audio_batch::Status, String> {
    let data = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    if let (true, Some(request)) = (kokoro::SUPPORTED, request) {
        job.request(data.clone(), request)
            .map_err(|error| error.to_string())?;
    }
    Ok(job.status(&data))
}

#[tauri::command]
async fn audio_colab(
    app: AppHandle,
    action: audio_batch::colab::Action,
    path: std::path::PathBuf,
) -> Result<usize, String> {
    let data = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        audio_batch::colab::run(&data, action, &path).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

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
    let update_title = matches!(
        action.as_str(),
        "get_language" | "set_language" | "get_preferences" | "set_preferences"
    );
    let result =
        tauri::async_runtime::spawn_blocking(move || dictionary::run(&path, &action, args))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
    if update_title {
        if let Some(window) = app.get_webview_window("main") {
            let language = result.get("language").unwrap_or(&result).as_str();
            let title = if language == Some("en") {
                "MTdic · English–Vietnamese Dictionary"
            } else {
                "MTdic · Từ điển Anh–Việt"
            };
            let _ = window.set_title(title);
            if let Some(theme) = result.get("theme").and_then(Value::as_str) {
                let theme = match theme {
                    "light" => Some(Theme::Light),
                    "dark" => Some(Theme::Dark),
                    _ => None,
                };
                let _ = window.set_theme(theme);
            }
        }
    }
    Ok(result)
}

#[tauri::command]
async fn choose_path(
    app: AppHandle,
    kind: String,
    language: Option<String>,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dialog = app.dialog().file();
        let selected = match kind.as_str() {
            "json" => dialog.add_filter("JSON", &["json"]).blocking_pick_file(),
            "zip" => dialog.add_filter("ZIP", &["zip"]).blocking_pick_file(),
            "mp3" => dialog.add_filter("MP3", &["mp3"]).blocking_pick_file(),
            "text" => dialog
                .add_filter(
                    if language.as_deref() == Some("en") {
                        "Plain text"
                    } else {
                        "Văn bản"
                    },
                    &["txt"],
                )
                .blocking_pick_file(),
            "audio" | "kokoro_gpu" => dialog.blocking_pick_folder(),
            "export_dictionary" => dialog
                .add_filter("ZIP", &["zip"])
                .set_file_name("MTdic-dictionary.zip")
                .blocking_save_file(),
            "export_full" => dialog
                .add_filter("ZIP", &["zip"])
                .set_file_name("MTdic-backup.zip")
                .blocking_save_file(),
            "completion_export" => dialog
                .add_filter("TXT", &["txt"])
                .set_file_name("MTdic-bo-sung-tu.txt")
                .blocking_save_file(),
            "colab_json" => dialog
                .add_filter("JSON", &["json"])
                .set_file_name("MTdic-missing-audio.json")
                .blocking_save_file(),
            "colab_notebook" => dialog
                .add_filter("Jupyter Notebook", &["ipynb"])
                .set_file_name("MTdic-Colab-Audio.ipynb")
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
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new(audio_batch::WORKER_FLAG)) {
        let (Some(data), Some(options), Some(total)) = (args.next(), args.next(), args.next())
        else {
            std::process::exit(2)
        };
        let (Some(options), Some(total)) = (
            serde_json::from_str(&options.to_string_lossy()).ok(),
            total.to_string_lossy().parse().ok(),
        ) else {
            std::process::exit(2)
        };
        if audio_batch::worker(std::path::Path::new(&data), options, total).is_err() {
            std::process::exit(1);
        }
        return;
    }
    tauri::Builder::default()
        .manage(audio_batch::Job::default())
        .manage(kokoro::resources::Job::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            dictionary,
            choose_path,
            audio_batch,
            audio_colab,
            kokoro_resources
        ])
        .run(tauri::generate_context!())
        .expect("MTdic could not start");
}
