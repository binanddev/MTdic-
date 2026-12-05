use std::{cell::Cell, rc::Rc};

use gloo_timers::callback::Interval;
use serde::Deserialize;
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

use crate::{api, dialogs::Modal, i18n::tr};

pub const KOKORO_REQUIRED: &str = "Kokoro chưa được cài. Mở Cài đặt → Tài nguyên để tải.";
pub const KOKORO_UNSUPPORTED: &str =
    "Kokoro chỉ tạo MP3 trên Ubuntu x86-64. Bạn vẫn có thể phát MP3 đã lưu.";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    Idle,
    Starting,
    DownloadingModel,
    InstallingRuntime,
    Checking,
    Activating,
    Removing,
    Complete,
    Current,
}

impl Stage {
    fn message(self) -> Option<&'static str> {
        let key = match self {
            Self::Idle => return None,
            Self::Starting => "Đang bắt đầu…",
            Self::DownloadingModel => "Đang chuẩn bị mô hình Kokoro…",
            Self::InstallingRuntime => "Đang tải và cài Python riêng cho Kokoro…",
            Self::Checking => "Đang kiểm tra bằng cách tạo MP3…",
            Self::Activating => "Đang kích hoạt tài nguyên Kokoro…",
            Self::Removing => "Đang gỡ tài nguyên Kokoro…",
            Self::Complete => "Đã hoàn tất.",
            Self::Current => "Kokoro đã ở phiên bản hiện tại.",
        };
        Some(tr(key))
    }
}

#[derive(Deserialize)]
struct Progress {
    stage: Stage,
    busy: bool,
    error: Option<String>,
}

#[derive(Deserialize)]
pub struct Status {
    supported: bool,
    installed: bool,
    current: bool,
    has_resources: bool,
    progress: Progress,
}

#[derive(Properties, PartialEq)]
pub struct Props {
    pub on_close: Callback<()>,
}

#[function_component(Resources)]
pub fn resources(props: &Props) -> Html {
    let status = use_state(|| None::<Status>);
    let error = use_state(|| None::<String>);
    let submitting = use_state(|| false);
    let confirm_remove = use_state(|| false);
    let request = use_memo((), |_| Cell::new(false));

    {
        let (status, error, request) = (status.clone(), error.clone(), request.clone());
        use_effect_with((), move |_| {
            let open = Rc::new(Cell::new(true));
            let refresh = {
                let open = open.clone();
                move || {
                    if request.replace(true) {
                        return;
                    }
                    let (status, error, request, open) =
                        (status.clone(), error.clone(), request.clone(), open.clone());
                    spawn_local(async move {
                        let result = api::kokoro_resources(None).await;
                        request.set(false);
                        if open.get() {
                            match result {
                                Ok(value) => {
                                    error.set(None);
                                    status.set(Some(value));
                                }
                                Err(message) => error.set(Some(message)),
                            }
                        }
                    });
                }
            };
            refresh();
            let timer = Interval::new(1000, refresh);
            move || {
                open.set(false);
                drop(timer);
            }
        });
    }

    if status.as_ref().is_some_and(|value| !value.supported) {
        return html! {
            <Modal title={tr("Tài nguyên")} on_close={props.on_close.clone()}>
                <div class="modal-body"><p>{tr(KOKORO_UNSUPPORTED)}</p></div>
            </Modal>
        };
    }

    let submit = |action| {
        let (status, error, submitting, confirm_remove) = (
            status.clone(),
            error.clone(),
            submitting.clone(),
            confirm_remove.clone(),
        );
        Callback::from(move |_| {
            submitting.set(true);
            confirm_remove.set(false);
            error.set(None);
            let (status, error, submitting) = (status.clone(), error.clone(), submitting.clone());
            spawn_local(async move {
                match api::kokoro_resources(Some(action)).await {
                    Ok(value) => status.set(Some(value)),
                    Err(message) => error.set(Some(message)),
                }
                submitting.set(false);
            });
        })
    };
    let busy = *submitting || status.as_ref().is_some_and(|value| value.progress.busy);
    let installed = status.as_ref().is_some_and(|value| value.installed);
    let current = status.as_ref().is_some_and(|value| value.current);
    let can_remove = status.as_ref().is_some_and(|value| value.has_resources);
    let progress = status.as_ref().map(|value| &value.progress);
    let problem = error
        .as_deref()
        .or_else(|| progress.and_then(|p| p.error.as_deref()));

    html! {
        <Modal title={tr("Tài nguyên")} on_close={props.on_close.clone()}>
            <div class="modal-body form-fields settings-fields">
                <section class="dialog-section" aria-labelledby="kokoro-resource">
                    <h3 id="kokoro-resource">{"Kokoro-82M v1.0"}</h3>
                    <p>{tr("Tạo phát âm cho mục từ và câu ví dụ ngay trên máy.")}</p>
                    <p>{tr("Cần Internet để tải. Tài nguyên sau khi cài chiếm khoảng 1,8 GB.")}</p>
                    <p role="status">{if status.is_none() {
                        tr("Đang kiểm tra Kokoro…")
                    } else if current {
                        tr("Đã cài · Phiên bản hiện tại")
                    } else if installed {
                        tr("Đã cài · Có bản cập nhật")
                    } else {
                        tr("Chưa cài")
                    }}</p>
                    if let Some(message) = problem {
                        <p class="form-error" role="alert">{tr(message)}</p>
                    } else if let Some(message) = progress.and_then(|p| p.stage.message()) {
                        <p role="status">{message}</p>
                    }
                    if busy { <progress aria-label={tr("Tiến độ tài nguyên Kokoro")}></progress> }
                </section>
                if *confirm_remove {
                    <section class="dialog-section">
                        <p>{tr("Gỡ Python và mô hình Kokoro khỏi MTdic? Bạn vẫn có thể phát các MP3 đã lưu.")}</p>
                        <div class="modal-actions">
                            <button type="button" class="button secondary"
                                onclick={{let confirm = confirm_remove.clone(); move |_| confirm.set(false)}}>{tr("Hủy")}</button>
                            <button type="button" class="button danger" onclick={submit("remove")}>{tr("Xác nhận gỡ")}</button>
                        </div>
                    </section>
                }
            </div>
            <div class="modal-actions">
                <button type="button" class="button primary" disabled={busy || status.is_none() || installed}
                    onclick={submit("download")}>{tr("Tải")}</button>
                <button type="button" class="button secondary" disabled={busy || !installed || current}
                    onclick={submit("update")}>{tr("Cập nhật")}</button>
                <button type="button" class="button secondary" disabled={busy || !can_remove || *confirm_remove}
                    onclick={{let confirm = confirm_remove.clone(); move |_| confirm.set(true)}}>{tr("Gỡ Kokoro")}</button>
            </div>
        </Modal>
    }
}
