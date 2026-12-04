use std::{cell::Cell, rc::Rc};

use gloo_timers::callback::Timeout;
use serde::Serialize;
use serde_json::{json, Value};
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlDialogElement, HtmlInputElement, HtmlTextAreaElement};
use yew::prelude::*;

use crate::{
    api::{self, Counts, Detail, Example, Id, Preview, SearchResults, Word},
    icon,
    note_saves::NoteSaves,
    pos_label, POS,
};

#[derive(Properties, PartialEq)]
pub struct ModalProps {
    pub title: &'static str,
    pub on_close: Callback<()>,
    pub children: Children,
    #[prop_or(false)]
    pub busy: bool,
}

#[function_component(Modal)]
pub fn modal(props: &ModalProps) -> Html {
    let node = use_node_ref();
    {
        let node = node.clone();
        use_effect_with((), move |_| {
            if let Some(dialog) = node.cast::<HtmlDialogElement>() {
                let _ = dialog.show_modal();
            }
        });
    }
    let keyboard = {
        let close = props.on_close.clone();
        let busy = props.busy;
        Callback::from(move |event: KeyboardEvent| {
            if event.key() == "Escape" {
                event.prevent_default();
                if !busy {
                    close.emit(());
                }
            }
        })
    };
    html! {
        <dialog ref={node} onkeydown={keyboard} aria-label={props.title} class="modal">
            <div class="modal-title">
                <h2>{props.title}</h2>
                <button class="icon-button" aria-label="Đóng" disabled={props.busy}
                    onclick={props.on_close.reform(|_| ())}>{icon("close")}</button>
            </div>
            {props.children.clone()}
        </dialog>
    }
}

#[derive(Properties, PartialEq)]
pub struct EditProps {
    #[prop_or_default]
    pub detail: Option<Detail>,
    #[prop_or_default]
    pub focus_family: bool,
    pub on_close: Callback<()>,
    pub on_saved: Callback<String>,
}

#[derive(Clone, Default, Serialize)]
struct FamilyDraft {
    word: String,
    pos: String,
    meaning: String,
}

#[function_component(EditDialog)]
pub fn edit_dialog(props: &EditProps) -> Html {
    let word = use_state(|| {
        props
            .detail
            .as_ref()
            .map(|detail| detail.entry.word.clone())
            .unwrap_or_default()
    });
    let pos = use_state(|| {
        props
            .detail
            .as_ref()
            .map(|detail| detail.entry.pos.clone())
            .unwrap_or_default()
    });
    let ipa = use_state(|| {
        props
            .detail
            .as_ref()
            .map(|detail| detail.ipa.clone())
            .unwrap_or_default()
    });
    let meaning = use_state(|| {
        props
            .detail
            .as_ref()
            .map(|detail| detail.entry.meaning.clone())
            .unwrap_or_default()
    });
    let examples = use_state(|| {
        props
            .detail
            .as_ref()
            .map(|detail| detail.examples.clone())
            .unwrap_or_default()
    });
    let keywords = use_state(|| {
        props
            .detail
            .as_ref()
            .map(|detail| detail.keywords.clone())
            .unwrap_or_default()
    });
    let family_entries = use_state(|| {
        if props.focus_family {
            vec![FamilyDraft::default()]
        } else {
            Vec::new()
        }
    });
    let family_section = use_node_ref();
    {
        let family_section = family_section.clone();
        use_effect_with(props.focus_family, move |focus| {
            let timer = focus.then(|| {
                Timeout::new(0, move || {
                    if let Some(section) = family_section.cast::<web_sys::Element>() {
                        section.scroll_into_view();
                    }
                })
            });
            move || drop(timer)
        });
    }
    let lookup = use_state(String::new);
    let matches = use_state(Vec::<Word>::new);
    let link = use_state(|| None::<Word>);
    let error = use_state(|| None::<String>);
    let busy = use_state(|| false);
    let id = props.detail.as_ref().map(|detail| detail.entry.id.clone());

    {
        let matches = matches.clone();
        let error = error.clone();
        use_effect_with(
            ((*lookup).trim().to_owned(), id.clone()),
            move |(query, id)| {
                matches.set(Vec::new());
                let alive = Rc::new(Cell::new(true));
                let active = alive.clone();
                let query = query.clone();
                let args = json!({ "query": query, "exclude": id.as_deref().unwrap_or_default(), "related": false });
                let timer = Timeout::new(160, move || {
                    if query.is_empty() {
                        return;
                    }
                    spawn_local(async move {
                        let result = api::dictionary::<SearchResults>("search", args).await;
                        if active.get() {
                            match result {
                                Ok(results) => {
                                    matches.set(results.words.into_iter().take(6).collect())
                                }
                                Err(message) => error.set(Some(message)),
                            }
                        }
                    });
                });
                move || {
                    alive.set(false);
                    drop(timer);
                }
            },
        );
    }

    let submit = {
        let (word, pos, ipa, meaning, examples, link, error, busy) = (
            word.clone(),
            pos.clone(),
            ipa.clone(),
            meaning.clone(),
            examples.clone(),
            link.clone(),
            error.clone(),
            busy.clone(),
        );
        let saved = props.on_saved.clone();
        let keywords = keywords.clone();
        let family_entries = family_entries.clone();
        Callback::from(move |event: SubmitEvent| {
            event.prevent_default();
            if *busy {
                return;
            }
            busy.set(true);
            error.set(None);
            let args = json!({ "id": id, "link_id": link.as_ref().map(|word| &word.id),
                "family_entries": *family_entries,
                "word": { "word": *word, "pos": *pos, "ipa": *ipa, "meaning": *meaning, "keywords": *keywords, "examples": *examples } });
            let (saved, error, busy) = (saved.clone(), error.clone(), busy.clone());
            spawn_local(async move {
                match api::dictionary::<Id>("save", args).await {
                    Ok(result) => saved.emit(result.id),
                    Err(message) => {
                        error.set(Some(message));
                        busy.set(false);
                    }
                }
            });
        })
    };
    let add_example = {
        let examples = examples.clone();
        Callback::from(move |_| {
            let mut updated = (*examples).clone();
            updated.push(Example::default());
            examples.set(updated);
        })
    };

    let add_family = {
        let family_entries = family_entries.clone();
        Callback::from(move |_| {
            let mut updated = (*family_entries).clone();
            updated.push(FamilyDraft::default());
            family_entries.set(updated);
        })
    };

    html! {
        <Modal title={if props.detail.is_some() { "Sửa mục từ" } else { "Thêm mục từ" }} on_close={props.on_close.clone()} busy={*busy}>
            <form onsubmit={submit}>
                <div class="modal-body">
                    <fieldset disabled={*busy} class="form-fields">
                        <p class="hint">{"Chỉ cần nhập mặt chữ của từ hoặc cụm từ. Bạn có thể bổ sung các trường khác sau."}</p>
                        <div class="form-grid">
                            <label>{"Từ hoặc cụm từ"}
                                <input type="text" lang="en" required=true maxlength="160" value={(*word).clone()} oninput={set_input(&word)} placeholder="proven" />
                            </label>
                            <label>{"Loại từ"}
                                <input type="text" list="pos-options" maxlength="160" value={(*pos).clone()} oninput={set_input(&pos)} placeholder="adj" />
                                <datalist id="pos-options">
                                    {for POS.iter().map(|code| html!{<option value={*code}>{pos_label(code)}</option>})}
                                </datalist>
                            </label>
                            <label>{"IPA"}
                                <input type="text" maxlength="160" value={(*ipa).clone()} oninput={set_input(&ipa)} placeholder="/ˈpruː.vən/" />
                            </label>
                        </div>
                        <label>{"Nghĩa tiếng Việt"}
                            <textarea rows="2" maxlength="3000" value={(*meaning).clone()} oninput={set_area(&meaning)} />
                        </label>
                        <label>{"Từ khóa liên quan"}
                            <input type="text" maxlength="1000" placeholder="Từ đồng nghĩa hoặc cách diễn đạt khác" value={(*keywords).clone()} oninput={set_input(&keywords)} />
                        </label>
                        <section class="dialog-section">
                            <div class="section-heading">
                                <h3>{"Câu ví dụ"}</h3>
                                <button type="button" class="button secondary" onclick={add_example}>{icon("plus")}{"Thêm câu"}</button>
                            </div>
                            {for examples.iter().enumerate().map(|(index, example)| {
                                let change_sentence = edit_example(&examples, index, false);
                                let change_translation = edit_example(&examples, index, true);
                                let remove = {
                                    let examples = examples.clone();
                                    Callback::from(move |_| {
                                        let mut values = (*examples).clone();
                                        values.remove(index);
                                        examples.set(values);
                                    })
                                };
                                html! { <div class="example-input">
                                    <div>
                                        <input lang="en" type="text" maxlength="3000" placeholder="Câu tiếng Anh" aria-label="Câu tiếng Anh" value={example.sentence.clone()} oninput={change_sentence}/>
                                        <input type="text" maxlength="3000" placeholder="Bản dịch (tùy chọn)" aria-label="Bản dịch" value={example.translation.clone().unwrap_or_default()} oninput={change_translation}/>
                                    </div>
                                    <button type="button" class="icon-button delete" title="Bỏ câu ví dụ" aria-label="Bỏ câu ví dụ" onclick={remove}>{icon("trash")}</button>
                                </div> }
                            })}
                        </section>
                        <section class="dialog-section" ref={family_section}>
                            <div class="section-heading">
                                <h3>{icon("link")}{"Gia đình từ"}</h3>
                                <button type="button" class="button secondary" onclick={add_family}>{icon("plus")}{"Thêm dòng"}</button>
                            </div>
                            if !family_entries.is_empty() {
                                <p class="hint">{"Nhập trực tiếp từ, cụm từ hoặc cách diễn đạt. Loại từ và nghĩa có thể để trống."}</p>
                                <div class="table-wrap">
                                    <table class="word-table family-editor" aria-label="Thêm mục vào gia đình từ">
                                        <thead><tr><th scope="col">{"Từ hoặc cụm từ"}</th><th scope="col">{"Loại từ"}</th><th scope="col">{"Nghĩa tiếng Việt"}</th><th scope="col" class="table-action">{"Xóa"}</th></tr></thead>
                                        <tbody>{for family_entries.iter().enumerate().map(|(index, draft)| {
                                            let word = edit_family(&family_entries, index, |draft| &mut draft.word);
                                            let pos = edit_family(&family_entries, index, |draft| &mut draft.pos);
                                            let meaning = edit_family(&family_entries, index, |draft| &mut draft.meaning);
                                            let remove = {
                                                let family_entries = family_entries.clone();
                                                move |_| {
                                                    let mut values = (*family_entries).clone();
                                                    values.remove(index);
                                                    family_entries.set(values);
                                                }
                                            };
                                            html! {<tr>
                                                <td><input type="text" maxlength="160" aria-label="Từ hoặc cụm từ liên kết" value={draft.word.clone()} oninput={word}/></td>
                                                <td><input type="text" maxlength="160" aria-label="Loại từ liên kết" value={draft.pos.clone()} oninput={pos}/></td>
                                                <td><input type="text" maxlength="3000" aria-label="Nghĩa của mục liên kết" value={draft.meaning.clone()} oninput={meaning}/></td>
                                                <td class="table-action"><button type="button" class="icon-button delete" aria-label="Bỏ dòng liên kết" onclick={remove}>{icon("trash")}</button></td>
                                            </tr>}
                                        })}</tbody>
                                    </table>
                                </div>
                            }
                            if let Some(target) = link.as_ref() {
                                <div class="chosen-link">
                                    <span><strong>{target.word.clone()}</strong><span class="mini-pos">{target.pos.clone()}</span></span>
                                    <button type="button" class="icon-button" aria-label="Bỏ lựa chọn" onclick={{let link = link.clone(); move |_| link.set(None)}}>{icon("close")}</button>
                                </div>
                                <p class="hint">{"Hai gia đình từ sẽ được hợp nhất khi lưu."}</p>
                            } else {
                                <label class="search-field">{icon("search")}
                                    <input type="search" aria-label="Tìm từ để liên kết" value={(*lookup).clone()} maxlength="300"
                                        placeholder="Tìm từ đang có trong từ điển…" oninput={set_input(&lookup)} />
                                </label>
                                if !matches.is_empty() {
                                    <div class="link-results">
                                        {for matches.iter().cloned().map(|target| {
                                            let label = if target.pos.is_empty() { target.word.clone() } else { format!("{} ({})", target.word, target.pos) };
                                            let meaning = target.meaning.clone();
                                            let choose = {
                                                let link = link.clone();
                                                let lookup = lookup.clone();
                                                Callback::from(move |_| { link.set(Some(target.clone())); lookup.set(String::new()); })
                                            };
                                            html!{<button type="button" onclick={choose}><strong>{label}</strong><span>{meaning}</span>{icon("chevron")}</button>}
                                        })}
                                    </div>
                                } else if !lookup.trim().is_empty() {
                                    <p class="hint">{"Chọn một mục từ trong kết quả tìm kiếm."}</p>
                                }
                            }
                        </section>
                    </fieldset>
                    if let Some(message) = error.as_ref() { <p class="form-error" role="alert">{message.clone()}</p> }
                </div>
                <div class="modal-actions">
                    <button type="button" class="button secondary" disabled={*busy} onclick={props.on_close.reform(|_| ())}>{"Hủy"}</button>
                    <button type="submit" class="button primary" disabled={*busy}>{if *busy { "Đang lưu…" } else { "Lưu mục từ" }}</button>
                </div>
            </form>
        </Modal>
    }
}

fn set_input(value: &UseStateHandle<String>) -> Callback<InputEvent> {
    let value = value.clone();
    Callback::from(move |event: InputEvent| {
        value.set(event.target_unchecked_into::<HtmlInputElement>().value())
    })
}

fn set_area(value: &UseStateHandle<String>) -> Callback<InputEvent> {
    let value = value.clone();
    Callback::from(move |event: InputEvent| {
        value.set(event.target_unchecked_into::<HtmlTextAreaElement>().value())
    })
}

fn edit_family(
    entries: &UseStateHandle<Vec<FamilyDraft>>,
    index: usize,
    field: fn(&mut FamilyDraft) -> &mut String,
) -> Callback<InputEvent> {
    let entries = entries.clone();
    Callback::from(move |event: InputEvent| {
        let mut values = (*entries).clone();
        *field(&mut values[index]) = event.target_unchecked_into::<HtmlInputElement>().value();
        entries.set(values);
    })
}

fn edit_example(
    examples: &UseStateHandle<Vec<Example>>,
    index: usize,
    translation: bool,
) -> Callback<InputEvent> {
    let examples = examples.clone();
    Callback::from(move |event: InputEvent| {
        let value = event.target_unchecked_into::<HtmlInputElement>().value();
        let mut values = (*examples).clone();
        if translation {
            values[index].translation = Some(value);
        } else {
            values[index].sentence = value;
        }
        examples.set(values);
    })
}

#[derive(Properties, PartialEq)]
pub struct ImportProps {
    pub saves: NoteSaves,
    pub on_close: Callback<()>,
    pub on_imported: Callback<String>,
}

#[function_component(ImportDialog)]
pub fn import_dialog(props: &ImportProps) -> Html {
    let format = use_state(|| "text");
    let content = use_state(String::new);
    let path = use_state(|| None::<String>);
    let audio = use_state(|| None::<String>);
    let preview = use_state(|| None::<Preview>);
    let mode = use_state(|| "skip");
    let error = use_state(|| None::<String>);
    let busy = use_state(|| false);

    let edit_content = {
        let (content, path, preview, error) = (
            content.clone(),
            path.clone(),
            preview.clone(),
            error.clone(),
        );
        Callback::from(move |event: InputEvent| {
            content.set(event.target_unchecked_into::<HtmlTextAreaElement>().value());
            path.set(None);
            preview.set(None);
            error.set(None);
        })
    };
    let file = choose_file(*format, &path, &preview, &error, &busy);
    let folder = choose_file("audio", &audio, &preview, &error, &busy);
    let run = {
        let (mode, preview, busy, error) =
            (mode.clone(), preview.clone(), busy.clone(), error.clone());
        let done = props.on_imported.clone();
        let saves = props.saves.clone();
        let args =
            json!({"format": *format, "content": *content, "path": *path, "audio_dir": *audio});
        Callback::from(move |_| {
            busy.set(true);
            error.set(None);
            let (preview, busy, error, done) =
                (preview.clone(), busy.clone(), error.clone(), done.clone());
            let saves = saves.clone();
            let mut request: Value = args.clone();
            request["mode"] = json!(*mode);
            spawn_local(async move {
                if preview.is_some() {
                    let result = async {
                        saves.flush_all().await?;
                        api::dictionary::<Counts>("apply_import", request).await
                    }
                    .await;
                    match result {
                        Ok(result) => {
                            let values = [
                                (result.added, "thêm mới"),
                                (result.overwritten, "ghi đè"),
                                (result.merged, "gộp"),
                                (result.skipped, "bỏ qua"),
                                (result.audio, "gắn MP3"),
                            ];
                            let summary: Vec<_> = values
                                .iter()
                                .filter(|(count, _)| *count > 0)
                                .map(|(count, label)| format!("{count} {label}"))
                                .collect();
                            done.emit(format!("Đã nhập · {}.", summary.join(", ")));
                        }
                        Err(message) => error.set(Some(message)),
                    }
                } else {
                    match api::dictionary::<Preview>("preview_import", request).await {
                        Ok(report) => preview.set(Some(report)),
                        Err(message) => error.set(Some(message)),
                    }
                }
                busy.set(false);
            });
        })
    };

    html! {
        <Modal title="Nhập hàng loạt" on_close={props.on_close.clone()} busy={*busy}>
            <div class="modal-body">
                <fieldset class="form-fields" disabled={*busy}>
                    <div class="format-tabs" aria-label="Định dạng nhập">
                        { for [("text", "Văn bản"), ("json", "JSON")].into_iter().map(|(key, label)| {
                            let (format, content, path, preview, error) = (format.clone(), content.clone(), path.clone(), preview.clone(), error.clone());
                            let selected = *format == key;
                            let switch = move |_| {
                                if !selected {
                                    format.set(key); content.set(String::new()); path.set(None); preview.set(None); error.set(None);
                                }
                            };
                            html! {<button type="button" aria-pressed={selected.to_string()} class={classes!(selected.then_some("selected"))} onclick={switch}>{label}</button>}
                        })}
                    </div>
                    <label>{"Dữ liệu nhập"}
                        <textarea class="import-text" rows="6" value={(*content).clone()} oninput={edit_content}
                            placeholder={if *format == "text" { "prove | v | /pruːv/ | chứng minh | prove-family\n> Can you prove it? | Bạn có thể chứng minh điều đó không?\nproof | n | /pruːf/ | bằng chứng | prove-family" }
                            else { "{\"version\": \"1.0\", \"words\": [... ]}" }} />
                    </label>
                    <p class="hint">{if *format == "text" {
                        "Mỗi mục một dòng theo thứ tự từ | loại từ | IPA | nghĩa | nhóm | từ khóa. Chỉ mặt chữ là bắt buộc, dòng ví dụ bắt đầu bằng >."
                    } else { "Dán JSON theo định dạng sao lưu MTdic, hoặc chọn một tệp JSON." }}</p>
                    <div class="import-pickers">
                        <button type="button" class="button secondary" onclick={file}>{icon("upload")}{"Chọn tệp"}</button>
                        if let Some(path) = path.as_ref() { <span class="picked" title={path.clone()}>{basename(path)}</span> }
                        <button type="button" class="button secondary" onclick={folder}>{icon("folder")}{"Thư mục MP3"}</button>
                        if let Some(directory) = audio.as_ref() {
                            <span class="picked" title={directory.clone()}>{basename(directory)}</span>
                            <button type="button" class="icon-button" aria-label="Bỏ thư mục MP3" onclick={{
                                let audio = audio.clone(); let preview = preview.clone();
                                move |_| { audio.set(None); preview.set(None); }
                            }}>{icon("close")}</button>
                        }
                    </div>
                    if let Some(report) = preview.as_ref() {
                        <section class="import-preview">
                            <h3>{"Xem trước"}</h3>
                            <p>{format!("{} mục từ · {} mới · {} đã tồn tại", report.total, report.added, report.existing)}</p>
                            if report.existing > 0 {
                                <p class="hint">{report.conflicts.iter().map(|item| format!("{} ({})", item.word, item.pos)).collect::<Vec<_>>().join(", ")}
                                    {if report.existing > report.conflicts.len() { "…" } else { "" }}</p>
                                <fieldset class="conflict-options">
                                    <legend>{"Với từ đã tồn tại"}</legend>
                                    {for [
                                        ("skip", "Bỏ qua", "Giữ nguyên mục từ."),
                                        ("overwrite", "Ghi đè", "Thay IPA, nghĩa, ví dụ và từ khóa có trong tệp. Giữ nhóm hiện tại."),
                                        ("merge", "Gộp", "Thêm ví dụ mới và gán nhóm cho từ chưa có nhóm."),
                                    ].into_iter().map(|(key, title, explanation)| {
                                        let change = { let mode = mode.clone(); move |_| mode.set(key) };
                                        html! {<label><input type="radio" name="conflict" value={key} checked={*mode == key} onchange={change}/>
                                            <span><strong>{title}</strong><small>{explanation}</small></span></label>}
                                    })}
                                </fieldset>
                            }
                        </section>
                    }
                </fieldset>
                if let Some(message) = error.as_ref() { <p class="form-error" role="alert">{message.clone()}</p> }
            </div>
            <div class="modal-actions">
                <button class="button secondary" disabled={*busy} onclick={props.on_close.reform(|_| ())}>{"Hủy"}</button>
                <button class="button primary" disabled={*busy || (path.is_none() && content.trim().is_empty())
                    || preview.as_ref().is_some_and(|report| report.total == 0)} onclick={run}>
                    {if *busy { "Đang xử lý…" } else if preview.is_some() { "Nhập mục từ" } else { "Xem trước" }}
                </button>
            </div>
        </Modal>
    }
}

fn basename(path: &str) -> String {
    path.rsplit('/')
        .find(|item| !item.is_empty())
        .unwrap_or(path)
        .to_owned()
}

fn choose_file(
    kind: &'static str,
    path: &UseStateHandle<Option<String>>,
    preview: &UseStateHandle<Option<Preview>>,
    error: &UseStateHandle<Option<String>>,
    busy: &UseStateHandle<bool>,
) -> Callback<MouseEvent> {
    let (path, preview, error, busy) = (path.clone(), preview.clone(), error.clone(), busy.clone());
    Callback::from(move |_| {
        let (path, preview, error, busy) =
            (path.clone(), preview.clone(), error.clone(), busy.clone());
        busy.set(true);
        spawn_local(async move {
            match api::choose(kind).await {
                Ok(Some(result)) => {
                    path.set(Some(result));
                    preview.set(None);
                    error.set(None);
                }
                Ok(None) => {}
                Err(message) => error.set(Some(message)),
            }
            busy.set(false);
        });
    })
}

#[derive(Properties, PartialEq)]
pub struct DeleteProps {
    pub id: String,
    pub word: String,
    pub pos: String,
    pub on_close: Callback<()>,
    pub on_removed: Callback<()>,
}

#[function_component(DeleteDialog)]
pub fn delete_dialog(props: &DeleteProps) -> Html {
    let busy = use_state(|| false);
    let error = use_state(|| None::<String>);
    let delete = {
        let id = props.id.clone();
        let (error, busy, removed) = (error.clone(), busy.clone(), props.on_removed.clone());
        Callback::from(move |_| {
            busy.set(true);
            let (id, error, busy, removed) =
                (id.clone(), error.clone(), busy.clone(), removed.clone());
            spawn_local(async move {
                match api::dictionary::<Id>("delete", json!({ "id": id })).await {
                    Ok(_) => removed.emit(()),
                    Err(message) => {
                        error.set(Some(message));
                        busy.set(false);
                    }
                }
            });
        })
    };
    html! {
        <Modal title="Xóa mục từ?" on_close={props.on_close.clone()} busy={*busy}>
            <div class="modal-body">
                <p>{format!("Xóa {} ({}) cùng các câu ví dụ của mục từ này?", props.word, props.pos)}</p>
                if let Some(message) = error.as_ref() { <p class="form-error" role="alert">{message.clone()}</p> }
            </div>
            <div class="modal-actions">
                <button class="button secondary" disabled={*busy} onclick={props.on_close.reform(|_| ())}>{"Hủy"}</button>
                <button class="button danger" disabled={*busy} onclick={delete}>{"Xóa mục từ"}</button>
            </div>
        </Modal>
    }
}
