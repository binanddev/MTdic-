use crate::i18n::{tr, trf, Language};
use std::{cell::Cell, rc::Rc};

use gloo_timers::callback::Timeout;
use serde::Serialize;
use serde_json::{json, Value};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{HtmlDialogElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};
use yew::prelude::*;

use crate::{
    api::{self, Counts, Detail, Example, Id, Preview, SearchResults, Usage, Word},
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
    #[prop_or(false)]
    pub wide: bool,
}

#[function_component(Modal)]
pub fn modal(props: &ModalProps) -> Html {
    let _locale = use_context::<Language>();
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
        <dialog ref={node} onkeydown={keyboard} aria-label={props.title} class={classes!("modal", props.wide.then_some("modal-wide"))}>
            <div class="modal-title">
                <h2>{props.title}</h2>
                <button class="icon-button" aria-label={tr("Đóng")} disabled={props.busy}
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
    #[prop_or_default]
    pub add_usage: bool,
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
    let _locale = use_context::<Language>();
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
    let usages = use_state(|| {
        let mut values = props
            .detail
            .as_ref()
            .map(|detail| detail.usages.clone())
            .unwrap_or_default();
        if values.is_empty() || props.add_usage {
            values.push(new_usage());
        }
        values
    });
    let usage_target = use_node_ref();
    let usage_focus = use_state(|| u64::from(props.add_usage));
    {
        let usage_target = usage_target.clone();
        use_effect_with(*usage_focus, move |focus| {
            let timer = (*focus != 0).then(|| Timeout::new(0, move || {
                if let Some(field) = usage_target.cast::<HtmlTextAreaElement>() {
                    let _ = field.focus();
                    field.scroll_into_view();
                }
            }));
            move || drop(timer)
        });
    }
    let examples = use_state(|| {
        props
            .detail
            .as_ref()
            .map(|detail| detail.examples.clone())
            .unwrap_or_default()
    });
    let example_target = use_node_ref();
    let example_focus = use_state(|| Option::<String>::None);
    {
        let example_target = example_target.clone();
        use_effect_with((*example_focus).clone(), move |focus| {
            if focus.is_some() {
                if let Some(field) = example_target.cast::<HtmlTextAreaElement>() {
                    let _ = field.focus();
                }
            }
        });
    }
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
        let (word, pos, ipa, usages, examples, link, error, busy) = (
            word.clone(),
            pos.clone(),
            ipa.clone(),
            usages.clone(),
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
                "word": { "word": *word, "pos": *pos, "ipa": *ipa, "usages": *usages, "keywords": *keywords, "examples": *examples } });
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
    let append_usage = {
        let (usages, usage_focus) = (usages.clone(), usage_focus.clone());
        Callback::from(move |_| {
            let mut updated = (*usages).clone();
            updated.push(new_usage());
            usages.set(updated);
            usage_focus.set(usage_focus.wrapping_add(1));
        })
    };
    let render_examples = |usage_id: Option<&str>| {
        examples.iter().enumerate()
            .filter(|(_, example)| example.usage_id.as_deref() == usage_id)
            .map(|(index, example)| {
                let change_sentence = edit_example(&examples, index, false);
                let change_translation = edit_example(&examples, index, true);
                let remove = {
                    let examples = examples.clone();
                    move |_| {
                        let mut values = (*examples).clone();
                        values.remove(index);
                        examples.set(values);
                    }
                };
                let assign = {
                    let examples = examples.clone();
                    move |event: Event| {
                        let value = event.target_unchecked_into::<HtmlSelectElement>().value();
                        let mut values = (*examples).clone();
                        values[index].usage_id = (!value.is_empty()).then_some(value);
                        examples.set(values);
                    }
                };
                let target = if example.id.is_some() && example.id == *example_focus {
                    example_target.clone()
                } else {
                    NodeRef::default()
                };
                html! {
                    <div class="usage-example-edit" key={example.id.clone().unwrap_or_default()}>
                        <div class="usage-example-fields">
                            <textarea ref={target} lang="en" rows="2" maxlength="3000" placeholder={tr("Câu tiếng Anh")} aria-label={tr("Câu tiếng Anh")} value={example.sentence.clone()} oninput={change_sentence}/>
                            <textarea lang="vi" rows="2" maxlength="3000" placeholder={tr("Bản dịch (tùy chọn)")} aria-label={tr("Bản dịch")} value={example.translation.clone().unwrap_or_default()} oninput={change_translation}/>
                            if usage_id.is_none() && !usages.is_empty() {
                                <select class="example-assignment" aria-label={tr("Gắn vào cách dùng")} onchange={assign}>
                                    <option value="">{tr("Gắn vào cách dùng")}</option>
                                    {for usages.iter().enumerate().map(|(n, usage)| {
                                        let summary: String = usage.meaning.chars().take(54).collect();
                                        let label = trf("Cách dùng {}", &[&(n + 1).to_string()]);
                                        html! { <option value={usage.id.clone()}>
                                            {if summary.trim().is_empty() { label } else { format!("{label} · {summary}") }}
                                        </option> }
                                    })}
                                </select>
                            }
                        </div>
                        <button type="button" class="icon-button delete" title={tr("Bỏ câu ví dụ")} aria-label={tr("Bỏ câu ví dụ")} onclick={remove}>{icon("trash")}</button>
                    </div>
                }
            }).collect::<Html>()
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
        <Modal title={if props.detail.is_some() { tr("Sửa mục từ") } else { tr("Thêm mục từ") }} on_close={props.on_close.clone()} busy={*busy} wide={true}>
            <form onsubmit={submit}>
                <div class="modal-body">
                    <fieldset disabled={*busy} class="form-fields">
                        <div class="form-grid entry-form-grid">
                            <label>{tr("Từ hoặc cụm từ")}
                                <input type="text" lang="en" required=true maxlength="160" value={(*word).clone()} oninput={set_input(&word)} placeholder="proven" />
                            </label>
                            <label>{tr("Loại từ")}
                                <input type="text" list="pos-options" maxlength="160" value={(*pos).clone()} oninput={set_input(&pos)} placeholder="n, v, adj" title={tr("Cách nhau bằng dấu phẩy.")} />
                                <datalist id="pos-options">
                                    {for POS.iter().map(|code| html!{<option value={*code}>{pos_label(code)}</option>})}
                                </datalist>
                            </label>
                            <label>{"IPA"}
                                <input type="text" maxlength="160" value={(*ipa).clone()} oninput={set_input(&ipa)} placeholder="/ˈpruː.vən/" />
                            </label>
                        </div>
                        <section class="dialog-section usage-editor">
                            <div class="section-heading">
                                <h3>{tr("Nghĩa và cách dùng")}</h3>
                                <button type="button" class="button secondary" onclick={append_usage}>{icon("plus")}{tr("Thêm cách dùng")}</button>
                            </div>
                            {for usages.iter().enumerate().map(|(index, usage)| {
                                let meaning = edit_usage(&usages, index);
                                let target = if index + 1 == usages.len() { usage_target.clone() } else { NodeRef::default() };
                                let remove = {
                                    let (usages, examples, id) = (usages.clone(), examples.clone(), usage.id.clone());
                                    move |_| {
                                        let mut values = (*usages).clone();
                                        values.remove(index);
                                        usages.set(values);
                                        let mut retained = (*examples).clone();
                                        for example in &mut retained {
                                            if example.usage_id.as_deref() == Some(id.as_str()) {
                                                example.usage_id = None;
                                            }
                                        }
                                        examples.set(retained);
                                    }
                                };
                                let add_example = {
                                    let (examples, focus, usage_id) = (examples.clone(), example_focus.clone(), usage.id.clone());
                                    move |_| {
                                        let mut updated = (*examples).clone();
                                        let id = draft_id();
                                        updated.push(Example { id: Some(id.clone()), usage_id: Some(usage_id.clone()), ..Example::default() });
                                        examples.set(updated);
                                        focus.set(Some(id));
                                    }
                                };
                                html! {
                                    <div class="usage-editor-card" key={usage.id.clone()}>
                                        <div class="section-heading">
                                            <label class="usage-label" for={format!("usage-{}", usage.id)}>{trf("Cách dùng {}", &[&(index + 1).to_string()])}</label>
                                            <button type="button" class="icon-button delete" title={tr("Bỏ cách dùng")} aria-label={tr("Bỏ cách dùng")} onclick={remove}>{icon("trash")}</button>
                                        </div>
                                        <textarea id={format!("usage-{}", usage.id)} ref={target} lang="vi" rows="2" maxlength="6002" placeholder={tr("Nhập nghĩa hoặc cách dùng bằng tiếng Việt…")} value={usage.meaning.clone()} oninput={meaning} />
                                        <div class="usage-example-editor">
                                            {render_examples(Some(&usage.id))}
                                            <button type="button" class="button usage-add-example" onclick={add_example}>{icon("plus")}{tr("Thêm câu ví dụ")}</button>
                                        </div>
                                    </div>
                                }
                            })}
                            if examples.iter().any(|example| example.usage_id.is_none()) {
                                <div class="usage-editor-card usage-unassigned">
                                    <h4>{tr("Ví dụ chưa gắn cách dùng")}</h4>
                                    {render_examples(None)}
                                </div>
                            }
                        </section>
                        <label>{tr("Từ khóa liên quan")}
                            <textarea rows="1" maxlength="1000" placeholder={tr("Từ khóa, cụm từ hoặc đoạn ngắn bằng tiếng Anh và tiếng Việt")} value={(*keywords).clone()} oninput={set_area(&keywords)} />
                        </label>
                        <section class="dialog-section" ref={family_section}>
                            <div class="section-heading">
                                <h3>{icon("link")}{tr("Gia đình từ")}</h3>
                                <button type="button" class="button secondary" onclick={add_family}>{icon("plus")}{tr("Thêm dòng")}</button>
                            </div>
                            if !family_entries.is_empty() {
                                <p class="hint">{tr("Nhập trực tiếp từ, cụm từ hoặc cách diễn đạt. Loại từ và nghĩa có thể để trống.")}</p>
                                <div class="table-wrap">
                                    <table class="word-table family-editor" aria-label={tr("Thêm mục vào gia đình từ")}>
                                        <thead><tr><th scope="col">{tr("Từ hoặc cụm từ")}</th><th scope="col">{tr("Loại từ")}</th><th scope="col">{tr("Nghĩa tiếng Việt")}</th><th scope="col" class="table-action">{tr("Xóa")}</th></tr></thead>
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
                                                <td><input type="text" maxlength="160" aria-label={tr("Từ hoặc cụm từ liên kết")} value={draft.word.clone()} oninput={word}/></td>
                                                <td><input type="text" maxlength="160" aria-label={tr("Loại từ liên kết")} value={draft.pos.clone()} oninput={pos}/></td>
                                                <td><input type="text" maxlength="3000" aria-label={tr("Nghĩa của mục liên kết")} value={draft.meaning.clone()} oninput={meaning}/></td>
                                                <td class="table-action"><button type="button" class="icon-button delete" aria-label={tr("Bỏ dòng liên kết")} onclick={remove}>{icon("trash")}</button></td>
                                            </tr>}
                                        })}</tbody>
                                    </table>
                                </div>
                            }
                            if let Some(target) = link.as_ref() {
                                <div class="chosen-link">
                                    <span><strong>{target.word.clone()}</strong><span class="mini-pos">{target.pos.clone()}</span></span>
                                    <button type="button" class="icon-button" aria-label={tr("Bỏ lựa chọn")} onclick={{let link = link.clone(); move |_| link.set(None)}}>{icon("close")}</button>
                                </div>
                                <p class="hint">{tr("Hai gia đình từ sẽ được hợp nhất khi lưu.")}</p>
                            } else {
                                <label class="search-field">{icon("search")}
                                    <input type="search" aria-label={tr("Tìm từ để liên kết")} value={(*lookup).clone()} maxlength="300"
                                        placeholder={tr("Tìm từ đang có trong từ điển…")} oninput={set_input(&lookup)} />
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
                                    <p class="hint">{tr("Chọn một mục từ trong kết quả tìm kiếm.")}</p>
                                }
                            }
                        </section>
                    </fieldset>
                    if let Some(message) = error.as_ref() { <p class="form-error" role="alert">{message.clone()}</p> }
                </div>
                <div class="modal-actions">
                    <button type="button" class="button secondary" disabled={*busy} onclick={props.on_close.reform(|_| ())}>{tr("Hủy")}</button>
                    <button type="submit" class="button primary" disabled={*busy}>{if *busy { tr("Đang lưu…") } else { tr("Lưu mục từ") }}</button>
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

fn draft_id() -> String {
    format!("{:x}-{:x}", js_sys::Date::now() as u64, js_sys::Math::random().to_bits())
}

fn new_usage() -> Usage {
    Usage { id: draft_id(), meaning: String::new() }
}

fn edit_usage(usages: &UseStateHandle<Vec<Usage>>, index: usize) -> Callback<InputEvent> {
    let usages = usages.clone();
    Callback::from(move |event: InputEvent| {
        let mut values = (*usages).clone();
        values[index].meaning = event.target_unchecked_into::<HtmlTextAreaElement>().value();
        usages.set(values);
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
        let value = event.target_unchecked_into::<HtmlTextAreaElement>().value();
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
    pub on_imported: Callback<(String, bool)>,
}

const TEXT_IMPORT_SAMPLE: &str = "prove | v | /pruːv/ | chứng minh | prove-family | xác minh
> Can you prove it? | Bạn có thể chứng minh điều đó không?
proof | n | /pruːf/ | bằng chứng | prove-family | chứng cứ";

const JSON_IMPORT_SAMPLE: &str = r#"{
  "words": [
    {
      "word": "prove",
      "pos": "v",
      "ipa": "/pruːv/",
      "meaning": "chứng minh",
      "family_group": "prove-family",
      "keywords": "xác minh",
      "examples": [
        {
          "sentence": "Can you prove it?",
          "translation": "Bạn có thể chứng minh điều đó không?"
        }
      ]
    },
    {
      "word": "proof",
      "pos": "n",
      "ipa": "/pruːf/",
      "meaning": "bằng chứng",
      "family_group": "prove-family",
      "keywords": "chứng cứ"
    }
  ]
}"#;

#[derive(Properties, PartialEq)]
struct ImportGuideProps {
    format: &'static str,
}

#[function_component(ImportGuide)]
fn import_guide(props: &ImportGuideProps) -> Html {
    let _locale = use_context::<Language>();
    let copied = use_state(|| None::<bool>);
    let (sample, format, label) = if props.format == "text" {
        (TEXT_IMPORT_SAMPLE, tr("Văn bản"), tr("Mẫu văn bản"))
    } else {
        (JSON_IMPORT_SAMPLE, "JSON", tr("Mẫu JSON"))
    };
    let copy_prompt = {
        let copied = copied.clone();
        Callback::from(move |_| {
            let prompt = trf(
                "Hãy tạo danh sách 20 từ hoặc cụm từ tiếng Anh về [chủ đề] để nhập vào MTdic theo định dạng {} dưới đây. Với mỗi mục, hãy cung cấp loại từ, IPA, nghĩa tiếng Việt, một câu ví dụ tiếng Anh và bản dịch tiếng Việt. Dùng đúng cấu trúc của mẫu và chỉ trả về dữ liệu thô để tôi dán trực tiếp vào MTdic.",
                &[format],
            );
            let prompt = format!("{prompt}\n\n{sample}");
            let Some(window) = web_sys::window() else {
                copied.set(Some(false));
                return;
            };
            let clipboard = window.navigator().clipboard();
            let copied = copied.clone();
            let write = clipboard.write_text(&prompt);
            spawn_local(async move {
                copied.set(Some(JsFuture::from(write).await.is_ok()));
            });
        })
    };

    html! {
        <div class="import-guide">
            <p class="hint">
                <strong>{tr("Cách nhanh nhất để nhập đúng định dạng")}</strong>
                {" "}{tr("Sao chép prompt kèm mẫu vào ChatGPT (GPT) hoặc Gemini, thay [chủ đề] bằng chủ đề bạn muốn học. Dán kết quả vào ô Dữ liệu nhập rồi bấm Xem trước.")}
            </p>
            <div class="import-guide-actions">
                <button type="button" class="button secondary" onclick={copy_prompt}>
                    {tr("Sao chép prompt kèm mẫu")}
                </button>
                <span class="hint" role="status">
                    {match *copied {
                        Some(true) => tr("Đã sao chép."),
                        Some(false) => tr("Không sao chép được. Bạn có thể chọn và sao chép mẫu bên dưới."),
                        None => "",
                    }}
                </span>
            </div>
            <details>
                <summary>{label}</summary>
                <pre tabindex="0"><code>{sample}</code></pre>
            </details>
        </div>
    }
}

#[function_component(ImportDialog)]
pub fn import_dialog(props: &ImportProps) -> Html {
    let _locale = use_context::<Language>();
    let format = use_state(|| "text");
    let content = use_state(String::new);
    let path = use_state(|| None::<String>);
    let audio = use_state(|| None::<String>);
    let preview = use_state(|| None::<Preview>);
    let mode = use_state(|| "skip");
    let replace_all = use_state(|| false);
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
    let audio_only = *format == "audio";
    let archive = *format == "zip";
    let text_input = !audio_only && !archive;
    let file = choose_file(
        if audio_only { "mp3" } else { *format },
        &path,
        audio_only.then_some(&audio),
        &preview,
        &error,
        &busy,
    );
    let folder = choose_file(
        "audio",
        &audio,
        audio_only.then_some(&path),
        &preview,
        &error,
        &busy,
    );
    let has_input = path.is_some()
        || (audio_only && audio.is_some())
        || (text_input && !content.trim().is_empty());
    let full_backup = preview.as_ref().is_some_and(|report| report.full_backup);
    let run = {
        let (mode, preview, busy, error) =
            (mode.clone(), preview.clone(), busy.clone(), error.clone());
        let done = props.on_imported.clone();
        let saves = props.saves.clone();
        let replace_all = replace_all.clone();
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
            request["replace_all"] = json!(full_backup && *replace_all);
            if preview.is_none() {
                replace_all.set(false);
            }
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
                                (result.added, tr("thêm mới")),
                                (result.overwritten, tr("ghi đè")),
                                (result.merged, tr("gộp")),
                                (result.skipped, tr("bỏ qua")),
                                (result.audio, tr("gắn MP3")),
                            ];
                            let summary: Vec<_> = values
                                .iter()
                                .filter(|(count, _)| *count > 0)
                                .map(|(count, label)| format!("{count} {label}"))
                                .collect();
                            done.emit((if full_backup {
                                tr("Đã khôi phục toàn bộ dữ liệu và cài đặt.").to_owned()
                            } else if summary.is_empty() {
                                tr("Đã nhập dữ liệu.").to_owned()
                            } else {
                                trf("Đã nhập · {}.", &[&summary.join(", ")])
                            }, full_backup));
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
        <Modal title={tr("Nhập hàng loạt")} on_close={props.on_close.clone()} busy={*busy}>
            <div class="modal-body">
                <fieldset class="form-fields" disabled={*busy}>
                    <div class="format-tabs" aria-label={tr("Định dạng nhập")}>
                        { for [("text", tr("Văn bản")), ("zip", "ZIP"), ("json", "JSON"), ("audio", tr("Âm thanh"))].into_iter().map(|(key, label)| {
                            let (format, content, path, audio, preview, error) = (format.clone(), content.clone(), path.clone(), audio.clone(), preview.clone(), error.clone());
                            let selected = *format == key;
                            let switch = move |_| {
                                if !selected {
                                    format.set(key); content.set(String::new()); path.set(None); audio.set(None); preview.set(None); error.set(None);
                                }
                            };
                            html! {<button type="button" aria-pressed={selected.to_string()} class={classes!(selected.then_some("selected"))} onclick={switch}>{label}</button>}
                        })}
                    </div>
                    if text_input {
                        <ImportGuide key={*format} format={*format} />
                        <label>{tr("Dữ liệu nhập")}
                            <textarea class="import-text" rows="6" value={(*content).clone()} oninput={edit_content} />
                        </label>
                    }
                    <p class="hint">{match *format {
                        "text" => tr("Mỗi mục một dòng theo thứ tự từ | loại từ | IPA | nghĩa | nhóm | từ khóa. Chỉ mặt chữ là bắt buộc, dòng ví dụ bắt đầu bằng >."),
                        "zip" => tr("Chọn ZIP của MTdic để nhập từ điển hoặc khôi phục bản sao lưu toàn bộ."),
                        "audio" => tr("Chọn thư mục audio đã giải nén, hoặc dùng MP3 đặt tên theo từ-loại_từ.mp3 hay từ.mp3 để cập nhật mục từ có sẵn."),
                        _ => tr("Dán JSON theo định dạng MTdic hoặc chọn một tệp JSON."),
                    }}</p>
                    <div class="import-pickers">
                        <button type="button" class="button secondary" onclick={file}>
                            {icon("upload")}{if audio_only { tr("Chọn tệp MP3") } else if archive { tr("Chọn tệp ZIP") } else { tr("Chọn tệp") }}
                        </button>
                        if let Some(path) = path.as_ref() { <span class="picked" title={path.clone()}>{basename(path)}</span> }
                        if !archive {
                            <button type="button" class="button secondary" onclick={folder}>{icon("folder")}{tr("Thư mục MP3")}</button>
                            if let Some(directory) = audio.as_ref() {
                                <span class="picked" title={directory.clone()}>{basename(directory)}</span>
                                <button type="button" class="icon-button" aria-label={tr("Bỏ thư mục MP3")} onclick={{
                                    let audio = audio.clone(); let preview = preview.clone();
                                    move |_| { audio.set(None); preview.set(None); }
                                }}>{icon("close")}</button>
                            }
                        }
                    </div>
                    if let Some(report) = preview.as_ref() {
                        <section class="import-preview">
                            <h3>{tr("Xem trước")}</h3>
                            if audio_only {
                                <p>{if report.audio == 0 {
                                    tr("Không tìm thấy âm thanh khớp với mục từ hoặc câu ví dụ hiện có.").to_owned()
                                } else {
                                    trf("{} mục từ hoặc câu ví dụ sẽ được cập nhật âm thanh.", &[&report.audio.to_string()])
                                }}</p>
                            } else if report.full_backup {
                                <p>{trf("Bản sao lưu toàn bộ · {} mục từ · {} tệp MP3", &[&report.total.to_string(), &report.audio.to_string()])}</p>
                                <fieldset class="conflict-options">
                                    <label>
                                        <input type="checkbox" checked={*replace_all} onchange={{
                                            let replace_all = replace_all.clone();
                                            move |_| replace_all.set(!*replace_all)
                                        }}/>
                                        <span>
                                            <strong>{tr("Thay thế toàn bộ dữ liệu hiện tại")}</strong>
                                            <small>{tr("Khôi phục từ điển, ghi chú, danh sách, lịch sử học và cài đặt từ bản sao lưu.")}</small>
                                        </span>
                                    </label>
                                </fieldset>
                            } else {
                                <p>{trf("{} mục từ · {} mới · {} đã tồn tại", &[&report.total.to_string(), &report.added.to_string(), &report.existing.to_string()])}</p>
                            }
                            if report.existing > 0 {
                                <p class="hint">{report.conflicts.iter().map(|item| format!("{} ({})", item.word, item.pos)).collect::<Vec<_>>().join(", ")}
                                    {if report.existing > report.conflicts.len() { "…" } else { "" }}</p>
                                <fieldset class="conflict-options">
                                    <legend>{tr("Với từ đã tồn tại")}</legend>
                                    {for [
                                        ("skip", tr("Bỏ qua"), tr("Giữ nguyên mục từ.")),
                                        ("overwrite", tr("Ghi đè"), if archive {
                                            tr("Cập nhật nội dung, nhóm từ và MP3 đính kèm theo bản sao lưu.")
                                        } else { tr("Thay loại từ, IPA, nghĩa, cách dùng, ví dụ và từ khóa có trong tệp. Giữ nhóm hiện tại.") }),
                                        ("merge", tr("Gộp"), tr("Thêm loại từ, cách dùng và ví dụ mới. Gán nhóm cho từ chưa có nhóm.")),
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
                <button class="button secondary" disabled={*busy} onclick={props.on_close.reform(|_| ())}>{tr("Hủy")}</button>
                <button class="button primary" disabled={*busy || !has_input
                    || (full_backup && !*replace_all)
                    || (audio_only && preview.as_ref().is_some_and(|report| report.audio == 0))} onclick={run}>
                    {if *busy { tr("Đang xử lý…") } else if preview.is_none() { tr("Xem trước") }
                    else if full_backup { tr("Khôi phục toàn bộ") }
                    else if audio_only { tr("Nhập âm thanh") } else { tr("Nhập dữ liệu") }}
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
    clear: Option<&UseStateHandle<Option<String>>>,
    preview: &UseStateHandle<Option<Preview>>,
    error: &UseStateHandle<Option<String>>,
    busy: &UseStateHandle<bool>,
) -> Callback<MouseEvent> {
    let (path, preview, error, busy) = (path.clone(), preview.clone(), error.clone(), busy.clone());
    let clear = clear.cloned();
    Callback::from(move |_| {
        let (path, preview, error, busy) =
            (path.clone(), preview.clone(), error.clone(), busy.clone());
        let clear = clear.clone();
        busy.set(true);
        spawn_local(async move {
            match api::choose(kind).await {
                Ok(Some(result)) => {
                    path.set(Some(result));
                    if let Some(clear) = clear {
                        clear.set(None);
                    }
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
    let _locale = use_context::<Language>();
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
        <Modal title={tr("Xóa mục từ?")} on_close={props.on_close.clone()} busy={*busy}>
            <div class="modal-body">
                <p>{if props.pos.is_empty() { trf("Xóa {} cùng các câu ví dụ của mục từ này?", &[&props.word]) } else { trf("Xóa {} ({}) cùng các câu ví dụ của mục từ này?", &[&props.word, &props.pos]) }}</p>
                <p class="hint">{tr("Ghi chú học tập của mục từ này trong sổ từ cũng sẽ bị xóa.")}</p>
                if let Some(message) = error.as_ref() { <p class="form-error" role="alert">{message.clone()}</p> }
            </div>
            <div class="modal-actions">
                <button class="button secondary" disabled={*busy} onclick={props.on_close.reform(|_| ())}>{tr("Hủy")}</button>
                <button class="button danger" disabled={*busy} onclick={delete}>{tr("Xóa mục từ")}</button>
            </div>
        </Modal>
    }
}
