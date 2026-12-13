use crate::i18n::tr;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "core"], js_name = invoke)]
    fn invoke_raw(command: &str, args: JsValue) -> Result<js_sys::Promise, JsValue>;
}

fn message(error: JsValue) -> String {
    error
        .as_string()
        .or_else(|| {
            error
                .dyn_ref::<js_sys::Error>()
                .map(|error| String::from(error.message()))
        })
        .unwrap_or_else(|| tr("Không thể kết nối với ứng dụng desktop.").to_owned())
}

async fn invoke<T: DeserializeOwned>(command: &str, args: Value) -> Result<T, String> {
    let args = args
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|error| error.to_string())?;
    let promise = invoke_raw(command, args).map_err(message)?;
    let value = JsFuture::from(promise).await.map_err(message)?;
    serde_wasm_bindgen::from_value(value).map_err(|error| error.to_string())
}

pub async fn dictionary<T: DeserializeOwned>(action: &str, args: Value) -> Result<T, String> {
    invoke("dictionary", json!({ "action": action, "args": args }))
        .await
        .map_err(crate::i18n::error)
}

pub async fn audio_batch(request: Option<Value>) -> Result<crate::audio_batch::Status, String> {
    invoke("audio_batch", json!({ "request": request }))
        .await
        .map_err(crate::i18n::error)
}

pub async fn audio_colab(action: &str, path: String) -> Result<usize, String> {
    invoke("audio_colab", json!({ "action": action, "path": path }))
        .await
        .map_err(crate::i18n::error)
}

pub async fn kokoro_resources(
    action: Option<&str>,
    local: Option<String>,
) -> Result<crate::resources::Status, String> {
    invoke(
        "kokoro_resources",
        json!({ "action": action, "local": local }),
    )
    .await
    .map_err(crate::i18n::error)
}

pub async fn choose(kind: &str) -> Result<Option<String>, String> {
    invoke(
        "choose_path",
        json!({ "kind": kind, "language": crate::i18n::current().code() }),
    )
    .await
    .map_err(crate::i18n::error)
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct Word {
    pub id: String,
    pub word: String,
    pub pos: String,
    pub meaning: String,
    pub match_kind: Option<String>,
    pub lookup_count: Option<u32>,
}

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
pub struct Example {
    pub id: Option<String>,
    #[serde(default)]
    pub usage_id: Option<String>,
    pub sentence: String,
    pub translation: Option<String>,
}

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
pub struct Usage {
    pub id: String,
    pub meaning: String,
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct Detail {
    #[serde(flatten)]
    pub entry: Word,
    pub ipa: String,
    pub keywords: String,
    pub examples: Vec<Example>,
    #[serde(default)]
    pub usages: Vec<Usage>,
    pub family: Vec<Word>,
    pub has_audio: bool,
    pub note: String,
    pub lookup_count: u32,
    pub suggestions_enabled: bool,
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct StudyWord {
    pub id: String,
    pub word: String,
    pub pos: String,
    pub meaning: String,
    pub lookup_count: u32,
    pub suggestions_enabled: bool,
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct StudyRound {
    pub id: String,
    pub suggested_at: i64,
    pub words: Vec<StudyWord>,
}

#[derive(Deserialize)]
pub struct Cleared {
    pub total: usize,
    pub path: String,
}

#[derive(Clone, Default, Deserialize, PartialEq)]
pub struct SearchResults {
    pub words: Vec<Word>,
    pub more: bool,
}

#[derive(Deserialize)]
pub struct Id {
    pub id: String,
}

#[derive(Deserialize)]
pub struct Audio {
    pub mime: String,
    pub data: String,
    pub attached: bool,
}

#[derive(Clone, Deserialize)]
pub struct Conflict {
    pub word: String,
    pub pos: String,
}

#[derive(Clone, Deserialize)]
pub struct Preview {
    pub total: usize,
    pub added: usize,
    pub existing: usize,
    pub conflicts: Vec<Conflict>,
    #[serde(default)]
    pub audio: usize,
    #[serde(default)]
    pub full_backup: bool,
}

#[derive(Deserialize)]
pub struct Counts {
    pub added: usize,
    pub skipped: usize,
    pub overwritten: usize,
    pub merged: usize,
    pub audio: usize,
}

#[derive(Deserialize)]
pub struct Exported {
    pub total: usize,
    pub audio: usize,
}
