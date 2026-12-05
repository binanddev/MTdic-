use crate::i18n::{tr, trf, Language};
use serde_json::json;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlInputElement, HtmlSelectElement};
use yew::prelude::*;

use crate::{
    api::{self, Cleared, StudyRound},
    dialogs::Modal,
    display_field, icon,
    note_saves::NoteSaves,
};

#[derive(Properties, PartialEq)]
pub struct StudyProps {
    pub on_close: Callback<()>,
    pub on_open: Callback<String>,
    pub on_changed: Callback<()>,
}

fn round_label(round: &StudyRound) -> String {
    let date = js_sys::Date::new(&JsValue::from_f64(round.suggested_at as f64 * 1_000.0));
    match crate::i18n::current() {
        Language::Vi => format!(
            "{:02}/{:02} lúc {:02}:{:02} · {} từ",
            date.get_date(),
            date.get_month() + 1,
            date.get_hours(),
            date.get_minutes(),
            round.words.len()
        ),
        Language::En => format!(
            "{:02}/{:02} at {:02}:{:02} · {} words",
            date.get_month() + 1,
            date.get_date(),
            date.get_hours(),
            date.get_minutes(),
            round.words.len()
        ),
    }
}

#[function_component(StudyDialog)]
pub fn study_dialog(props: &StudyProps) -> Html {
    let _locale = use_context::<Language>();
    let rounds = use_state(Vec::<StudyRound>::new);
    let current = use_state(String::new);
    let busy = use_state(|| true);
    let error = use_state(|| None::<String>);
    let status = use_state(|| None::<String>);
    {
        let (rounds, current, busy, error) =
            (rounds.clone(), current.clone(), busy.clone(), error.clone());
        use_effect_with((), move |_| {
            spawn_local(async move {
                match api::dictionary::<Vec<StudyRound>>("study_history", json!({})).await {
                    Ok(result) => {
                        if let Some(latest) = result.first() {
                            current.set(latest.id.clone());
                        }
                        rounds.set(result);
                    }
                    Err(message) => error.set(Some(message)),
                }
                busy.set(false);
            });
        });
    }
    let generate = {
        let (rounds, current, busy, status, error) = (
            rounds.clone(),
            current.clone(),
            busy.clone(),
            status.clone(),
            error.clone(),
        );
        Callback::from(move |_| {
            if *busy {
                return;
            }
            busy.set(true);
            error.set(None);
            status.set(None);
            let (rounds, current, busy, status, error) = (
                rounds.clone(),
                current.clone(),
                busy.clone(),
                status.clone(),
                error.clone(),
            );
            spawn_local(async move {
                match api::dictionary::<Option<StudyRound>>("study_suggest", json!({})).await {
                    Ok(Some(round)) => {
                        if round.words.len() < 10 {
                            status.set(Some(trf("Còn {} từ đủ điều kiện trong lượt này.", &[&round.words.len().to_string()])));
                        }
                        current.set(round.id.clone());
                        let mut updated = (*rounds).clone();
                        let cutoff = round.suggested_at - 14 * 24 * 60 * 60;
                        updated.retain(|old| old.suggested_at > cutoff);
                        updated.insert(0, round);
                        rounds.set(updated);
                    }
                    Ok(None) => status.set(Some(tr("Hiện không còn từ đủ điều kiện. Từ đã gợi ý có thể xuất hiện lại sau 14 ngày nếu vẫn bật gợi ý.").into())),
                    Err(message) => error.set(Some(message)),
                }
                busy.set(false);
            });
        })
    };
    let choose_round = {
        let current = current.clone();
        Callback::from(move |event: Event| {
            current.set(event.target_unchecked_into::<HtmlSelectElement>().value())
        })
    };
    let shown = rounds.iter().find(|round| round.id == *current);
    html! {
        <Modal title={tr("Gợi ý học từ")} on_close={props.on_close.clone()} busy={*busy}>
            <div class="modal-body study-panel">
                <div class="section-heading">
                    <p class="hint">{tr("Mỗi lượt tối đa 10 từ. Từ đã xuất hiện được nghỉ 14 ngày.")}</p>
                    <button class="button primary" disabled={*busy} onclick={generate}>{icon("study")}{tr("Gợi ý 10 từ")}</button>
                </div>
                if let Some(message) = status.as_ref() { <p class="study-status" role="status">{message.clone()}</p> }
                if let Some(message) = error.as_ref() { <p class="form-error" role="alert">{message.clone()}</p> }
                if !rounds.is_empty() {
                    <label class="study-history">{tr("Lượt gợi ý trong 14 ngày")}
                        <select onchange={choose_round} disabled={*busy}>
                            {for rounds.iter().map(|round| html! {
                                <option key={round.id.clone()} value={round.id.clone()} selected={round.id == *current}>{round_label(round)}</option>
                            })}
                        </select>
                    </label>
                } else if !*busy {
                    <p class="muted">{tr("Chưa có lượt gợi ý nào.")}</p>
                }
                if let Some(round) = shown {
                    <div class="table-wrap">
                        <table class="word-table study-table" aria-label={tr("Từ được gợi ý")}>
                            <thead><tr><th scope="col">{tr("Từ")}</th><th scope="col">{tr("Nghĩa tiếng Việt")}</th>
                                <th scope="col">{tr("Lượt tra")}</th><th scope="col" class="table-action">{tr("Gợi ý sau")}</th></tr></thead>
                            <tbody>{for round.words.iter().map(|word| {
                                let open = props.on_open.reform({let id = word.id.clone(); move |_| id.clone()});
                                let enabled = word.suggestions_enabled;
                                let toggle = {
                                    let (rounds, busy, error, changed) = (rounds.clone(), busy.clone(), error.clone(), props.on_changed.clone());
                                    let id = word.id.clone();
                                    Callback::from(move |_| {
                                        busy.set(true);
                                        error.set(None);
                                        let (rounds, busy, error, changed, id) = (rounds.clone(), busy.clone(), error.clone(), changed.clone(), id.clone());
                                        spawn_local(async move {
                                            match api::dictionary::<bool>("study_preference", json!({"id": id, "enabled": !enabled})).await {
                                                Ok(_) => {
                                                    let mut updated = (*rounds).clone();
                                                    for word in updated.iter_mut().flat_map(|round| &mut round.words) {
                                                        if word.id == id { word.suggestions_enabled = !enabled; }
                                                    }
                                                    rounds.set(updated);
                                                    changed.emit(());
                                                }
                                                Err(message) => error.set(Some(message)),
                                            }
                                            busy.set(false);
                                        });
                                    })
                                };
                                html!{<tr key={word.id.clone()}>
                                    <th scope="row"><button class="table-link" lang="en" disabled={*busy} onclick={open}>{word.word.clone()}</button>
                                        if !word.pos.is_empty() { <small>{word.pos.clone()}</small> }
                                    </th>
                                    <td>{display_field(&word.meaning)}</td>
                                    <td>{word.lookup_count}</td>
                                    <td class="table-action"><button class="button secondary" disabled={*busy} onclick={toggle}>
                                        {if enabled { tr("Tắt") } else { tr("Bật lại") }}
                                    </button></td>
                                </tr>}
                            })}</tbody>
                        </table>
                    </div>
                }
            </div>
        </Modal>
    }
}

#[derive(Properties, PartialEq)]
pub struct ClearProps {
    pub saves: NoteSaves,
    pub on_close: Callback<()>,
    pub on_cleared: Callback<Cleared>,
}

#[function_component(ClearDialog)]
pub fn clear_dialog(props: &ClearProps) -> Html {
    let _locale = use_context::<Language>();
    let confirmation = use_state(String::new);
    let busy = use_state(|| false);
    let error = use_state(|| None::<String>);
    let oninput = {
        let confirmation = confirmation.clone();
        Callback::from(move |event: InputEvent| {
            confirmation.set(event.target_unchecked_into::<HtmlInputElement>().value())
        })
    };
    let submit = {
        let (confirmation, busy, error, cleared) = (
            confirmation.clone(),
            busy.clone(),
            error.clone(),
            props.on_cleared.clone(),
        );
        let saves = props.saves.clone();
        Callback::from(move |event: SubmitEvent| {
            event.prevent_default();
            if *busy || confirmation.trim() != tr("XÓA") {
                return;
            }
            busy.set(true);
            error.set(None);
            let args = json!({"confirmation": *confirmation});
            let (busy, error, cleared) = (busy.clone(), error.clone(), cleared.clone());
            let saves = saves.clone();
            spawn_local(async move {
                let result = async {
                    saves.flush_all().await?;
                    api::dictionary::<Cleared>("clear_dictionary", args).await
                }
                .await;
                match result {
                    Ok(report) => cleared.emit(report),
                    Err(message) => {
                        error.set(Some(message));
                        busy.set(false);
                    }
                }
            });
        })
    };
    html! {
        <Modal title={tr("Xóa toàn bộ từ điển")} on_close={props.on_close.clone()} busy={*busy}>
            <form onsubmit={submit}>
                <div class="modal-body form-fields">
                    <p>{tr("MTdic sẽ tự lưu bản sao JSON vào thư mục Tải xuống hoặc thư mục sao lưu của ứng dụng. Chỉ khi lưu thành công, app mới xóa tất cả mục từ, ghi chú và lịch sử học.")}</p>
                    <label>{tr("Nhập XÓA để xác nhận")}
                        <input type="text" maxlength="12" disabled={*busy} value={(*confirmation).clone()} oninput={oninput}/>
                    </label>
                    if let Some(message) = error.as_ref() { <p class="form-error" role="alert">{message.clone()}</p> }
                </div>
                <div class="modal-actions">
                    <button type="button" class="button secondary" disabled={*busy} onclick={props.on_close.reform(|_| ())}>{tr("Hủy")}</button>
                    <button type="submit" class="button danger" disabled={*busy || confirmation.trim() != tr("XÓA")}>
                        {if *busy { tr("Đang sao lưu…") } else { tr("Sao lưu rồi xóa") }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}
