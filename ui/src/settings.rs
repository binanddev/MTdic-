use serde::{Deserialize, Serialize};
use serde_json::json;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlSelectElement;
use yew::prelude::*;

use crate::{api, dialogs::Modal, i18n::tr};

#[derive(Clone, Deserialize, PartialEq, Serialize)]
pub struct Preferences {
    pub language: String,
    pub theme: String,
    pub font_size: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: "vi".into(),
            theme: "light".into(),
            font_size: "medium".into(),
        }
    }
}

#[derive(Properties, PartialEq)]
pub struct SettingsProps {
    pub current: Preferences,
    pub on_close: Callback<()>,
    pub on_saved: Callback<Preferences>,
    pub on_resources: Callback<()>,
}

#[function_component(Settings)]
pub fn settings(props: &SettingsProps) -> Html {
    let language = use_state(|| props.current.language.clone());
    let theme = use_state(|| props.current.theme.clone());
    let font_size = use_state(|| props.current.font_size.clone());
    let busy = use_state(|| false);
    let error = use_state(|| None::<String>);
    let select = |state: UseStateHandle<String>| {
        Callback::from(move |event: Event| {
            state.set(event.target_unchecked_into::<HtmlSelectElement>().value());
        })
    };
    let draft = Preferences {
        language: (*language).clone(),
        theme: (*theme).clone(),
        font_size: (*font_size).clone(),
    };
    let changed = draft != props.current;
    let save = {
        let (saved, busy, error) = (props.on_saved.clone(), busy.clone(), error.clone());
        Callback::from(move |event: SubmitEvent| {
            event.prevent_default();
            if *busy || !changed {
                return;
            }
            busy.set(true);
            error.set(None);
            let (draft, saved, busy, error) =
                (draft.clone(), saved.clone(), busy.clone(), error.clone());
            spawn_local(async move {
                match api::dictionary::<Preferences>("set_preferences", json!(draft)).await {
                    Ok(prefs) => saved.emit(prefs),
                    Err(message) => {
                        error.set(Some(message));
                        busy.set(false);
                    }
                }
            });
        })
    };
    html! {
        <Modal title={tr("Cài đặt")} on_close={props.on_close.clone()} busy={*busy}>
            <form onsubmit={save}>
                <div class="modal-body form-fields settings-fields">
                    <label><span id="settings-language">{tr("Ngôn ngữ giao diện")}</span>
                        <select aria-labelledby="settings-language" onchange={select(language.clone())} disabled={*busy}>
                            <option value="vi" lang="vi" selected={*language=="vi"}>{"Tiếng Việt"}</option>
                            <option value="en" lang="en" selected={*language=="en"}>{"English"}</option>
                        </select>
                    </label>
                    <label><span id="settings-theme">{tr("Giao diện")}</span>
                        <select aria-labelledby="settings-theme" onchange={select(theme.clone())} disabled={*busy}>
                            <option value="light" selected={*theme=="light"}>{tr("Sáng")}</option>
                            <option value="dark" selected={*theme=="dark"}>{tr("Tối")}</option>
                            <option value="system" selected={*theme=="system"}>{tr("Theo hệ thống")}</option>
                        </select>
                    </label>
                    <label><span id="settings-font-size">{tr("Cỡ chữ")}</span>
                        <select aria-labelledby="settings-font-size" onchange={select(font_size.clone())} disabled={*busy}>
                            <option value="small" selected={*font_size=="small"}>{tr("Nhỏ")}</option>
                            <option value="medium" selected={*font_size=="medium"}>{tr("Vừa")}</option>
                            <option value="large" selected={*font_size=="large"}>{tr("Lớn")}</option>
                            <option value="extra_large" selected={*font_size=="extra_large"}>{tr("Rất lớn")}</option>
                        </select>
                    </label>
                    <section class="dialog-section" aria-labelledby="settings-resources">
                        <h3 id="settings-resources">{tr("Tài nguyên")}</h3>
                        <button type="button" class="button secondary" disabled={*busy}
                            onclick={props.on_resources.reform(|_| ())}>{tr("Quản lý Kokoro")}</button>
                    </section>
                    <section class="dialog-section" aria-labelledby="about-mtdic">
                        <h3 id="about-mtdic">{tr("Giới thiệu MTdic")}{" · "}{env!("CARGO_PKG_VERSION")}</h3>
                        <p>{tr("MTdic là từ điển Anh–Việt cá nhân cho Ubuntu. Bạn có thể tra từ, tạo danh sách từ vựng, ghi chú và ôn tập. Từ điển và ghi chú được lưu trên máy để dùng ngoại tuyến.")}</p>
                        <p>{tr("Tải Kokoro trong phần Tài nguyên để tạo âm thanh. MTdic lưu MP3 đã tạo để phát lại ngoại tuyến.")}</p>
                        <p>{tr("MTdic do bindev phát triển.")}</p>
                    </section>
                    if let Some(message) = error.as_ref() { <p class="form-error" role="alert">{message.clone()}</p> }
                </div>
                <div class="modal-actions">
                    <button type="button" class="button secondary" disabled={*busy} onclick={props.on_close.reform(|_| ())}>{tr("Hủy")}</button>
                    <button type="submit" class="button primary" disabled={*busy || !changed}>{tr("Lưu cài đặt")}</button>
                </div>
            </form>
        </Modal>
    }
}
