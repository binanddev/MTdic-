use gloo_timers::future::TimeoutFuture;
use serde::Deserialize;
use std::{cell::Cell, rc::Rc};
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

use crate::{
    api,
    dialogs::Modal,
    i18n::{tr, trf},
};

const GIB: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Stage {
    Idle,
    Scanning,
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
    generated: u64,
    skipped: u64,
    failed: u64,
    peak_bytes: Option<u64>,
    error: Option<String>,
}

#[derive(Clone, Deserialize)]
pub struct Status {
    supported: bool,
    available_bytes: Option<u64>,
    progress: Progress,
}

#[derive(Properties, PartialEq)]
pub struct BatchDialogProps {
    pub on_close: Callback<()>,
}

fn gib(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / GIB as f64)
}

#[function_component(BatchDialog)]
pub fn batch_dialog(props: &BatchDialogProps) -> Html {
    let status = use_state(|| None::<Status>);
    let starting = use_state_eq(|| false);
    let error = use_state(|| None::<String>);
    let alive = use_memo((), |_| Cell::new(true));
    {
        let (status, error, alive) = (status.clone(), error.clone(), alive.clone());
        use_effect_with((), move |_| {
            let active = alive.clone();
            spawn_local(async move {
                while active.get() {
                    let result = api::audio_batch(false).await;
                    if !active.get() {
                        break;
                    }
                    match result {
                        Ok(next) => status.set(Some(next)),
                        Err(message) => {
                            error.set(Some(message));
                            break;
                        }
                    }
                    TimeoutFuture::new(850).await;
                }
            });
            move || alive.set(false)
        });
    }
    let start = {
        let (status, starting, error, alive) = (
            status.clone(),
            starting.clone(),
            error.clone(),
            Rc::clone(&alive),
        );
        Callback::from(move |_| {
            starting.set(true);
            error.set(None);
            let (status, starting, error, alive) = (
                status.clone(),
                starting.clone(),
                error.clone(),
                alive.clone(),
            );
            spawn_local(async move {
                let result = api::audio_batch(true).await;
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
            <Modal title={tr("Tạo âm thanh hàng loạt")} on_close={props.on_close.clone()}>
                <div class="modal-body"><p>{tr(crate::resources::KOKORO_UNSUPPORTED)}</p></div>
            </Modal>
        };
    }

    let progress = status.as_ref().map(|status| &status.progress);
    let running = progress.is_some_and(|progress| progress.stage.active());
    let available = status.as_ref().and_then(|status| status.available_bytes);
    html! {
        <Modal title={tr("Tạo âm thanh hàng loạt")} on_close={props.on_close.clone()} busy={*starting}>
            <div class="modal-body batch-audio">
                <p>{tr("Kokoro tạo MP3 cho mục từ và câu ví dụ còn thiếu âm thanh. Cài Kokoro trong phần Tài nguyên trước khi bắt đầu.")}</p>
                <div class="study-status">
                    <p>{tr("Nên có 4 GiB RAM khả dụng. MTdic xử lý tuần tự, ưu tiên giữ tác vụ dưới 3 GiB và đặt giới hạn 4 GiB.")}</p>
                    if let Some(bytes) = available {
                        <p>
                            {trf("RAM khả dụng hiện tại: {} GiB.", &[&gib(bytes)])}
                            if bytes < 4 * GIB {
                                {" "}{tr("Bạn có thể đóng bớt ứng dụng rồi kiểm tra lại.")}
                            }
                        </p>
                    } else if status.is_some() {
                        <p>{tr("Không đọc được RAM khả dụng.")}</p>
                    } else {
                        <p>{tr("Đang kiểm tra RAM khả dụng…")}</p>
                    }
                </div>
                if let Some(progress) = progress {
                    <div class="batch-progress">
                        <p role="status">{progress.stage.label()}</p>
                        if progress.total > 0 {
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
                <button type="button" class="button primary" disabled={status.is_none() || running || *starting}
                    onclick={start}>{tr("Bắt đầu tạo MP3")}</button>
            </div>
        </Modal>
    }
}
