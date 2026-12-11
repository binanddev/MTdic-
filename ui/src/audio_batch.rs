use gloo_timers::future::TimeoutFuture;
use serde::Deserialize;
use serde_json::json;
use std::{cell::Cell, rc::Rc};
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlSelectElement;
use yew::prelude::*;

use crate::{
    api,
    dialogs::Modal,
    i18n::{tr, trf},
};

mod colab;

const GIB: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Stage {
    Idle,
    Scanning,
    Ready,
    Preparing,
    Running,
    Finished,
    Error,
}

impl Stage {
    fn active(self) -> bool {
        matches!(self, Self::Scanning | Self::Preparing | Self::Running)
    }

    fn label(self) -> &'static str {
        tr(match self {
            Self::Idle => "Sẵn sàng tạo âm thanh.",
            Self::Scanning => "Đang tìm các mục chưa có âm thanh…",
            Self::Ready => "Đã kiểm tra các mục cần tạo.",
            Self::Preparing => "Đang chuẩn bị Kokoro…",
            Self::Running => "Đang tạo MP3…",
            Self::Finished => "Đã xử lý xong.",
            Self::Error => "Tác vụ đã dừng.",
        })
    }
}

#[derive(Clone, Deserialize)]
struct Progress {
    stage: Stage,
    total: u64,
    words: u64,
    examples: u64,
    generated: u64,
    skipped: u64,
    failed: u64,
    peak_bytes: Option<u64>,
    error: Option<String>,
    device: Option<String>,
    workers: usize,
}

#[derive(Clone, Deserialize)]
pub struct Status {
    supported: bool,
    installed: bool,
    gpu_installed: bool,
    available_bytes: Option<u64>,
    progress: Progress,
}

#[derive(Properties, PartialEq)]
pub struct BatchDialogProps {
    pub on_close: Callback<()>,
    pub on_imported: Callback<()>,
}

#[function_component(BatchDialog)]
pub fn batch_dialog(props: &BatchDialogProps) -> Html {
    let colab = use_state_eq(|| false);
    let busy = use_state_eq(|| false);
    html! {
        <Modal title={tr("Tạo âm thanh hàng loạt")} on_close={props.on_close.clone()} busy={*busy}>
            <div class="modal-body">
                <div class="format-tabs" role="group" aria-label={tr("Nơi tạo âm thanh")}>
                    {for [(false, tr("Trên máy này")), (true, "Google Colab")].into_iter().map(|(online, label)| {
                        let selected = *colab == online;
                        let colab = colab.clone();
                        html! {
                            <button type="button" disabled={*busy}
                                aria-pressed={selected.to_string()} class={classes!(selected.then_some("selected"))}
                                onclick={move |_| colab.set(online)}>{label}</button>
                        }
                    })}
                </div>
            </div>
            if *colab {
                <colab::ColabAudio busy={busy.clone()} on_imported={props.on_imported.clone()}
                    on_close={props.on_close.clone()}/>
            } else {
                <LocalAudio busy={busy.clone()} on_close={props.on_close.clone()}/>
            }
        </Modal>
    }
}

#[derive(Properties, PartialEq)]
struct LocalAudioProps {
    on_close: Callback<()>,
    busy: UseStateHandle<bool>,
}

fn gib(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / GIB as f64)
}

#[function_component(LocalAudio)]
fn local_audio(props: &LocalAudioProps) -> Html {
    let status = use_state(|| None::<Status>);
    let starting = props.busy.clone();
    let ram = use_state_eq(|| 4_u64);
    let device = use_state_eq(|| "auto".to_owned());
    let error = use_state(|| None::<String>);
    let alive = use_memo((), |_| Cell::new(true));
    {
        let (status, error, alive) = (status.clone(), error.clone(), alive.clone());
        use_effect_with((), move |_| {
            let active = alive.clone();
            spawn_local(async move {
                let mut first = true;
                while active.get() {
                    let mut result = api::audio_batch(None).await;
                    if first
                        && active.get()
                        && result.as_ref().is_ok_and(|status| {
                            status.supported
                                && matches!(status.progress.stage, Stage::Idle | Stage::Ready)
                        })
                    {
                        result = api::audio_batch(Some(json!({ "action": "scan" }))).await;
                    }
                    first = false;
                    if !active.get() {
                        break;
                    }
                    match result {
                        Ok(next) => status.set(Some(next)),
                        Err(message) => error.set(Some(message)),
                    }
                    TimeoutFuture::new(850).await;
                }
            });
            move || alive.set(false)
        });
    }
    let submit = |request: serde_json::Value| {
        let (status, starting, error, alive) = (
            status.clone(),
            starting.clone(),
            error.clone(),
            Rc::clone(&alive),
        );
        Callback::from(move |_| {
            starting.set(true);
            error.set(None);
            let (status, starting, error, alive, request) = (
                status.clone(),
                starting.clone(),
                error.clone(),
                alive.clone(),
                request.clone(),
            );
            spawn_local(async move {
                let result = api::audio_batch(Some(request)).await;
                if alive.get() {
                    starting.set(false);
                    match result {
                        Ok(next) => status.set(Some(next)),
                        Err(message) => error.set(Some(message)),
                    }
                }
            });
        })
    };
    if status.as_ref().is_some_and(|value| !value.supported) {
        return html! {
            <div class="modal-body"><p>{tr(crate::resources::KOKORO_UNSUPPORTED)}</p></div>
        };
    }

    let progress = status.as_ref().map(|status| &status.progress);
    let running = progress.is_some_and(|progress| progress.stage.active());
    let available = status.as_ref().and_then(|status| status.available_bytes);
    let installed = status.as_ref().is_some_and(|status| status.installed);
    let gpu_installed = status.as_ref().is_some_and(|status| status.gpu_installed);
    let ready =
        progress.is_some_and(|progress| progress.stage == Stage::Ready && progress.total > 0);
    let options_disabled = running || *starting;
    let start =
        submit(json!({ "action": "start", "options": { "ram_gib": *ram, "device": *device } }));
    html! {
        <>
            <div class="modal-body batch-audio">
                <p>{tr("Kokoro tạo MP3 cho mục từ và câu ví dụ còn thiếu âm thanh. Cài Kokoro trong phần Tài nguyên trước khi bắt đầu.")}</p>
                <div class="study-status">
                    if let Some(bytes) = available {
                        <p>
                            {trf("RAM khả dụng hiện tại: {} GiB.", &[&gib(bytes)])}
                            if bytes < *ram * GIB {
                                {" "}{tr("Bạn có thể đóng bớt ứng dụng rồi kiểm tra lại.")}
                            }
                        </p>
                    } else if status.is_some() {
                        <p>{tr("Không đọc được RAM khả dụng.")}</p>
                    } else {
                        <p>{tr("Đang kiểm tra RAM khả dụng…")}</p>
                    }
                </div>
                <div class="form-fields settings-fields">
                    <label>{tr("RAM tối đa")}
                        <select disabled={options_disabled} onchange={{
                            let ram = ram.clone();
                            move |event: Event| {
                                if let Ok(value) = event.target_unchecked_into::<HtmlSelectElement>().value().parse() {
                                    ram.set(value);
                                }
                            }
                        }}>
                            {for [4, 6, 8, 12].into_iter().map(|limit| html! {
                                <option value={limit.to_string()} selected={*ram==limit}>{format!("{limit} GiB")}</option>
                            })}
                        </select>
                    </label>
                    <label>{tr("Thiết bị xử lý")}
                        <select disabled={options_disabled} onchange={{
                            let device = device.clone();
                            move |event: Event| device.set(event.target_unchecked_into::<HtmlSelectElement>().value())
                        }}>
                            <option value="auto" selected={*device=="auto"}>{tr("Tự động (ưu tiên GPU)")}</option>
                            <option value="cpu" selected={*device=="cpu"}>{"CPU"}</option>
                            <option value="gpu" selected={*device=="gpu"}>{"GPU"}</option>
                        </select>
                    </label>
                    if !gpu_installed {
                        <p class="muted">{tr("Chưa cài gói GPU NVIDIA. Mở Cài đặt → Tài nguyên để cài.")}</p>
                    }
                </div>
                if status.is_some() && !installed {
                    <p>{tr(crate::resources::KOKORO_REQUIRED)}</p>
                }
                if let Some(progress) = progress {
                    <div class="batch-progress">
                        <p role="status">{progress.stage.label()}</p>
                        if progress.stage == Stage::Ready {
                            if progress.total > 0 {
                                <p>{trf("Cần tạo {} tệp MP3 · {} mục từ · {} câu ví dụ.", &[
                                    &progress.total.to_string(), &progress.words.to_string(), &progress.examples.to_string()
                                ])}</p>
                            } else {
                                <p>{tr("Tất cả mục từ và câu ví dụ đều đã có âm thanh.")}</p>
                            }
                        } else if progress.total > 0 {
                            <progress aria-label={tr("Tiến độ tạo âm thanh")}
                                max={progress.total.to_string()}
                                value={(progress.generated + progress.skipped + progress.failed).to_string()} />
                            <p>{trf("Đã xử lý {}/{} · Tạo mới {} · Bỏ qua {} · Lỗi {}", &[
                                &(progress.generated + progress.skipped + progress.failed).to_string(),
                                &progress.total.to_string(),
                                &progress.generated.to_string(),
                                &progress.skipped.to_string(),
                                &progress.failed.to_string()
                            ])}</p>
                        } else if running {
                            <progress aria-label={tr("Tiến độ tạo âm thanh")} />
                        } else if progress.stage == Stage::Finished {
                            <p>{tr("Tất cả mục từ và câu ví dụ đều đã có âm thanh.")}</p>
                        }
                        if let Some(device) = &progress.device {
                            <p>{trf("Thiết bị: {} · Chạy đồng thời: {}", &[&device.to_uppercase(), &progress.workers.to_string()])}</p>
                        }
                        if let Some(bytes) = progress.peak_bytes {
                            <p class="muted">{trf("RAM đỉnh của tác vụ: {} GiB.", &[&gib(bytes)])}</p>
                        }
                        if let Some(message) = &progress.error {
                            <p class="form-error" role="alert">{crate::i18n::error(message.clone())}</p>
                        }
                    </div>
                }
                if let Some(message) = error.as_ref() {
                    <p class="form-error" role="alert">{message.clone()}</p>
                }
            </div>
            <div class="modal-actions">
                <button type="button" class="button secondary" disabled={*starting}
                    onclick={props.on_close.reform(|_| ())}>{tr("Đóng")}</button>
                <button type="button" class="button secondary" disabled={options_disabled}
                    onclick={submit(json!({ "action": "scan" }))}>{tr("Quét lại")}</button>
                <button type="button" class="button primary" disabled={!ready || !installed || options_disabled || (*device == "gpu" && !gpu_installed)}
                    onclick={start}>{tr("Bắt đầu tạo MP3")}</button>
            </div>
        </>
    }
}
