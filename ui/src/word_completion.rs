use std::{cell::Cell, rc::Rc};

use serde::Deserialize;
use serde_json::json;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::HtmlTextAreaElement;
use yew::prelude::*;

use crate::{
    api,
    dialogs::Modal,
    i18n::{tr, trf, Language},
    icon,
};

#[derive(Deserialize)]
struct Template {
    content: String,
    total: usize,
}

#[derive(Deserialize)]
struct Report {
    updated: usize,
    skipped: usize,
}

#[derive(Properties, PartialEq)]
pub struct BulkCompletionProps {
    pub data_revision: u64,
    pub on_close: Callback<()>,
    pub on_applied: Callback<()>,
}

#[function_component(BulkCompletion)]
pub fn bulk_completion(props: &BulkCompletionProps) -> Html {
    let language = use_context::<Language>().unwrap_or_default();
    let template = use_state(|| None::<Template>);
    let template_error = use_state(|| None::<String>);
    let retry = use_state(|| 0_u64);
    let importing = use_state_eq(|| false);
    let busy = use_state_eq(|| false);
    let content = use_state(String::new);
    let status = use_state(|| None::<String>);
    let error = use_state(|| None::<String>);
    let preview = use_node_ref();
    {
        let (template, template_error) = (template.clone(), template_error.clone());
        use_effect_with(
            (props.data_revision, *retry, language),
            move |(_, _, language)| {
                let alive = Rc::new(Cell::new(true));
                let active = alive.clone();
                let args = json!({"language": language.code()});
                template_error.set(None);
                spawn_local(async move {
                    let result = api::dictionary("completion_template", args).await;
                    if active.get() {
                        match result {
                            Ok(value) => template.set(Some(value)),
                            Err(message) => template_error.set(Some(message)),
                        }
                    }
                });
                move || alive.set(false)
            },
        );
    }

    let switch = {
        let (importing, status, error) = (importing.clone(), status.clone(), error.clone());
        Callback::from(move |value| {
            if value != *importing {
                importing.set(value);
                status.set(None);
                error.set(None);
            }
        })
    };
    let copy = {
        let (template, status, preview) = (template.clone(), status.clone(), preview.clone());
        Callback::from(move |_| {
            if let (Some(template), Some(window)) = (template.as_ref(), web_sys::window()) {
                let result = window.navigator().clipboard().write_text(&template.content);
                let (status, preview) = (status.clone(), preview.clone());
                spawn_local(async move {
                    let copied = JsFuture::from(result).await.is_ok();
                    if !copied {
                        if let Some(text) = preview.cast::<HtmlTextAreaElement>() {
                            let _ = text.focus();
                            text.select();
                        }
                    }
                    status.set(Some(
                        tr(if copied {
                            "Đã sao chép."
                        } else {
                            "Không sao chép được. Bạn có thể chọn và sao chép mẫu bên dưới."
                        })
                        .into(),
                    ));
                });
            }
        })
    };
    let download = {
        let (template, busy, status, error) = (
            template.clone(),
            busy.clone(),
            status.clone(),
            error.clone(),
        );
        Callback::from(move |_| {
            let Some(template) = template.as_ref() else {
                return;
            };
            let text = template.content.clone();
            let (busy, status, error) = (busy.clone(), status.clone(), error.clone());
            busy.set(true);
            status.set(None);
            error.set(None);
            spawn_local(async move {
                let result: Result<bool, String> = async {
                    let Some(path) = api::choose("completion_export").await? else {
                        return Ok(false);
                    };
                    api::dictionary("export_completion", json!({"path": path, "content": text}))
                        .await
                }
                .await;
                match result {
                    Ok(true) => status.set(Some(tr("Đã lưu mẫu TXT.").into())),
                    Ok(false) => {}
                    Err(message) => error.set(Some(message)),
                }
                busy.set(false);
            });
        })
    };
    let open = {
        let (content, busy, status, error) =
            (content.clone(), busy.clone(), status.clone(), error.clone());
        Callback::from(move |_| {
            let (content, busy, status, error) =
                (content.clone(), busy.clone(), status.clone(), error.clone());
            busy.set(true);
            status.set(None);
            error.set(None);
            spawn_local(async move {
                let result: Result<Option<String>, String> = async {
                    let Some(path) = api::choose("text").await? else {
                        return Ok(None);
                    };
                    api::dictionary("read_completion", json!({"path": path}))
                        .await
                        .map(Some)
                }
                .await;
                match result {
                    Ok(Some(text)) => content.set(text),
                    Ok(None) => {}
                    Err(message) => error.set(Some(message)),
                }
                busy.set(false);
            });
        })
    };
    let apply = {
        let (content, busy, status, error, on_applied) = (
            content.clone(),
            busy.clone(),
            status.clone(),
            error.clone(),
            props.on_applied.clone(),
        );
        Callback::from(move |_| {
            let args = json!({"content": *content});
            let (busy, status, error, on_applied) = (
                busy.clone(),
                status.clone(),
                error.clone(),
                on_applied.clone(),
            );
            busy.set(true);
            status.set(None);
            error.set(None);
            spawn_local(async move {
                match api::dictionary::<Report>("apply_completion", args).await {
                    Ok(report) => {
                        if report.updated > 0 {
                            on_applied.emit(());
                        }
                        let message = if report.skipped > 0 {
                            trf(
                                "Đã bổ sung {} mục từ. Bỏ qua {} mục đã có dữ liệu.",
                                &[&report.updated.to_string(), &report.skipped.to_string()],
                            )
                        } else if report.updated > 0 {
                            trf("Đã bổ sung {} mục từ.", &[&report.updated.to_string()])
                        } else {
                            tr("Chưa có trường nào được điền trong mẫu.").to_owned()
                        };
                        status.set(Some(message));
                    }
                    Err(message) => error.set(Some(message)),
                }
                busy.set(false);
            });
        })
    };

    html! {
        <Modal title={tr("Bổ sung hàng loạt")} on_close={props.on_close.clone()} busy={*busy} wide={true}>
            <div class="modal-body completion-body">
                <div class="management-column-switch completion-tabs" role="group" aria-label={tr("Bổ sung hàng loạt")}>
                    <button type="button" disabled={*busy} aria-pressed={(!*importing).to_string()}
                        onclick={switch.reform(|_| false)}>{tr("Mẫu văn bản")}</button>
                    <button type="button" disabled={*busy} aria-pressed={importing.to_string()}
                        onclick={switch.reform(|_| true)}>{tr("Nhập bổ sung")}</button>
                </div>
                if *importing {
                    <div class="completion-tools">
                        <p class="muted">{tr("Dán mẫu đã điền hoặc mở tệp TXT. App sẽ cập nhật các trường còn trống.")}</p>
                        <button class="button secondary" type="button" disabled={*busy} onclick={open}>
                            {icon("folder")}{tr("Chọn tệp TXT")}
                        </button>
                    </div>
                    <textarea class="completion-text" rows="14" aria-label={tr("Văn bản bổ sung")}
                        placeholder={tr("Dán mẫu đã điền…")} spellcheck="false" readonly={*busy}
                        value={(*content).clone()} oninput={{
                            let (content, status, error) = (content.clone(), status.clone(), error.clone());
                            move |event: InputEvent| {
                                content.set(event.target_unchecked_into::<HtmlTextAreaElement>().value());
                                status.set(None);
                                error.set(None);
                            }
                        }}/>
                } else if let Some(template) = template.as_ref() {
                    <div class="completion-tools">
                        <p class="muted">{if template.total == 0 {
                            tr("Không còn mục từ nào thiếu thông tin.").to_owned()
                        } else {
                            trf("Mẫu có {} mục từ còn thiếu.", &[&template.total.to_string()])
                        }}</p>
                        <div class="completion-buttons">
                            <button class="button secondary" disabled={*busy || template.total == 0} onclick={copy}>
                                {tr("Sao chép mẫu")}
                            </button>
                            <button class="button secondary" disabled={*busy || template.total == 0} onclick={download}>
                                {icon("download")}{tr("Tải TXT")}
                            </button>
                        </div>
                    </div>
                    <textarea class="completion-text" rows="14" aria-label={tr("Mẫu văn bản")} ref={preview}
                        readonly=true spellcheck="false" value={template.content.clone()}/>
                } else if template_error.is_none() {
                    <p class="muted" role="status">{tr("Đang tạo mẫu…")}</p>
                }
                if let Some(message) = template_error.as_ref().filter(|_| !*importing) {
                    <div class="management-error" role="alert">
                        <span>{message}</span>
                        <button class="button secondary" onclick={{
                            let retry = retry.clone(); move |_| retry.set(*retry + 1)
                        }}>{tr("Thử lại")}</button>
                    </div>
                }
                if let Some(message) = error.as_ref() {
                    <p class="management-error" role="alert">{message}</p>
                }
                if let Some(message) = status.as_ref() {
                    <p class="muted" role="status">{message}</p>
                }
            </div>
            <div class="modal-actions">
                <button class="button secondary" type="button" disabled={*busy}
                    onclick={props.on_close.reform(|_| ())}>{tr("Đóng")}</button>
                if *importing {
                    <button class="button primary" type="button" disabled={*busy || content.trim().is_empty()}
                        onclick={apply}>{if *busy { tr("Đang xử lý…") } else { tr("Cập nhật mục từ") }}</button>
                }
            </div>
        </Modal>
    }
}
