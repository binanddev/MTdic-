use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gloo_timers::callback::Timeout;
use serde::{Deserialize, Serialize};
use serde_json::json;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlElement, HtmlInputElement, HtmlTextAreaElement};
use yew::prelude::*;

use crate::{
    api::{self, Example},
    i18n::{tr, Language},
    icon, pos_label, POS,
};

const ROWS_PER_LOAD: u32 = 30;
const WORD_FIELDS: [(&str, usize); 5] = [
    ("Từ", 160),
    ("Loại từ", 160),
    ("IPA", 160),
    ("Nghĩa tiếng Việt", 3000),
    ("Từ khóa liên quan", 1000),
];

#[derive(Clone, Deserialize, PartialEq, Serialize)]
struct FamilyMember {
    id: String,
    word: String,
    pos: String,
}

#[derive(Clone, Deserialize, PartialEq)]
struct GridWord {
    id: String,
    word: String,
    pos: String,
    ipa: String,
    meaning: String,
    keywords: String,
    examples: Vec<Example>,
    family: Vec<FamilyMember>,
}

impl GridWord {
    fn values(&self) -> [&str; 5] {
        [
            &self.word,
            &self.pos,
            &self.ipa,
            &self.meaning,
            &self.keywords,
        ]
    }

    fn family_text(&self) -> String {
        self.family
            .iter()
            .map(|member| {
                if member.pos.is_empty() {
                    format!("{} |", member.word)
                } else {
                    format!("{} | {}", member.word, member.pos)
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Deserialize)]
struct WordPage {
    words: Vec<GridWord>,
    more: bool,
}

#[derive(Clone, PartialEq, Serialize)]
struct Change<T> {
    before: T,
    after: T,
}

#[derive(Clone, PartialEq, Serialize)]
struct FamilyEdit {
    before: Vec<FamilyMember>,
    after: String,
}

#[derive(Clone, Default, PartialEq)]
struct Draft {
    fields: [Option<Change<String>>; 5],
    examples: Option<Change<Vec<Example>>>,
    family: Option<FamilyEdit>,
}

type DraftCache = Rc<RefCell<HashMap<String, Draft>>>;

#[derive(Properties, PartialEq)]
pub struct ManageWordsProps {
    pub data_revision: u64,
    pub on_saved: Callback<()>,
}

#[function_component(ManageWords)]
pub fn manage_words(props: &ManageWordsProps) -> Html {
    let _locale = use_context::<Language>();
    let query = use_state(String::new);
    let family = use_state_eq(|| false);
    let page = use_state(|| None::<WordPage>);
    let error = use_state(|| None::<String>);
    let retry = use_state(|| 0_u64);
    let limit = use_state(|| ROWS_PER_LOAD);
    let bulk = use_state_eq(|| false);
    let drafts = use_mut_ref(HashMap::new);
    {
        let (page, error) = (page.clone(), error.clone());
        let request = (
            (*query).clone(),
            *family,
            *limit,
            props.data_revision,
            *retry,
        );
        use_effect_with(request, move |(query, family, limit, _, _)| {
            let alive = Rc::new(Cell::new(true));
            let active = alive.clone();
            let args = json!({"query": query, "family": family, "limit": limit});
            error.set(None);
            let timer = Timeout::new(120, move || {
                spawn_local(async move {
                    let result = api::dictionary("management_words", args).await;
                    if active.get() {
                        match result {
                            Ok(result) => page.set(Some(result)),
                            Err(message) => error.set(Some(message)),
                        }
                    }
                })
            });
            move || {
                alive.set(false);
                drop(timer);
            }
        });
    }

    let label = if query.trim().is_empty() {
        tr("Mục từ còn thiếu thông tin")
    } else {
        tr("Kết quả tìm kiếm")
    };
    html! {
        <section class="word-management" aria-labelledby="management-title">
            <header class="management-heading">
                <h1 id="management-title">{tr("Quản lý từ")}</h1>
                <div class="management-controls">
                <label class="search-field management-search">
                    {icon("search")}
                    <input type="search" aria-label={tr("Tìm từ trong bảng")} placeholder={tr("Tìm từ trong bảng…")}
                        maxlength="300" value={(*query).clone()} oninput={{
                            let (query, limit) = (query.clone(), limit.clone());
                            move |event: InputEvent| {
                                query.set(event.target_unchecked_into::<HtmlInputElement>().value());
                                limit.set(ROWS_PER_LOAD);
                            }
                        }}/>
                </label>
                <button type="button" class="button secondary" onclick={{
                    let bulk = bulk.clone(); move |_| bulk.set(true)
                }}>{icon("table")}{tr("Bổ sung hàng loạt")}</button>
                </div>
            </header>
            <div class="management-toolbar">
                <p class="muted">{label}</p>
                <div class="management-column-switch" role="group" aria-label={tr("Nội dung cột cuối")}>
                    <button type="button" aria-pressed={(!*family).to_string()} onclick={{
                        let family = family.clone(); move |_| family.set(false)
                    }}>{tr("Câu ví dụ")}</button>
                    <button type="button" aria-pressed={family.to_string()} onclick={{
                        let family = family.clone(); move |_| family.set(true)
                    }}>{tr("Họ từ")}</button>
                </div>
            </div>
            if *family {
                <p class="muted management-hint">{tr("Mỗi từ một dòng. Nếu có nhiều mục trùng mặt chữ, nhập từ | loại từ (ví dụ: proof | n).")}</p>
            }
            if let Some(message) = error.as_ref() {
                <div class="management-error" role="alert">
                    <span>{message}</span>
                    <button class="button secondary" onclick={{
                        let retry = retry.clone();
                        move |_| retry.set(*retry + 1)
                    }}>{tr("Thử lại")}</button>
                </div>
            }
            if let Some(page) = page.as_ref() {
                if page.words.is_empty() {
                    <p class="management-empty" role="status">{if query.trim().is_empty() {
                        tr("Không còn mục từ nào thiếu thông tin.")
                    } else {
                        tr("Không tìm thấy từ phù hợp.")
                    }}</p>
                } else {
                    <datalist id="management-pos">
                        {for POS.iter().map(|code| html!{<option value={*code}>{pos_label(code)}</option>})}
                    </datalist>
                    <div class="table-wrap" role="region" aria-label={label} tabindex="0">
                        <table class="management-table" aria-label={label}>
                            <colgroup>
                                <col class="management-word" />
                                <col class="management-pos" />
                                <col class="management-ipa" />
                                <col class="management-meaning" />
                                <col class="management-keywords" />
                                <col class="management-example" />
                                <col class="management-action" />
                            </colgroup>
                            <thead><tr>
                                {for WORD_FIELDS.into_iter().map(|(label, _)| html!{<th scope="col">{tr(label)}</th>})}
                                <th scope="col">{if *family { tr("Họ từ") } else { tr("Câu ví dụ") }}</th>
                                <th scope="col" aria-label={tr("Lưu mục từ")}>{icon("save")}</th>
                            </tr></thead>
                            <tbody>
                                {for page.words.iter().map(|word| html! {
                                    <ManagementRow key={word.id.clone()} word={word.clone()} family={*family}
                                        drafts={drafts.clone()} on_saved={props.on_saved.clone()}/>
                                })}
                            </tbody>
                        </table>
                    </div>
                    if page.more {
                        <button class="button secondary management-more" onclick={{
                            let limit = limit.clone(); move |_| limit.set(*limit + ROWS_PER_LOAD)
                        }}>{tr("Xem thêm")}</button>
                    }
                }
            } else if error.is_none() {
                <p class="muted" role="status">{tr("Đang tải các mục từ…")}</p>
            }
            if *bulk {
                <crate::word_completion::BulkCompletion data_revision={props.data_revision}
                    on_applied={props.on_saved.clone()} on_close={{
                        let bulk = bulk.clone(); Callback::from(move |_| bulk.set(false))
                    }}/>
            }
        </section>
    }
}

#[derive(Properties, PartialEq)]
struct ManagementRowProps {
    word: GridWord,
    family: bool,
    drafts: DraftCache,
    on_saved: Callback<()>,
}

#[function_component(ManagementRow)]
fn management_row(props: &ManagementRowProps) -> Html {
    let _locale = use_context::<Language>();
    let draft = use_state_eq(|| {
        props
            .drafts
            .borrow()
            .get(&props.word.id)
            .cloned()
            .unwrap_or_default()
    });
    let saved = use_state(|| None::<GridWord>);
    let word = saved.as_ref().unwrap_or(&props.word);
    let busy = use_state_eq(|| false);
    let error = use_state(|| None::<String>);
    let row = use_node_ref();
    let focus_example = use_state(|| 0_u32);
    {
        let saved = saved.clone();
        use_effect_with(props.word.clone(), move |_| saved.set(None));
    }
    {
        let row = row.clone();
        use_effect_with(*focus_example, move |request| {
            if *request != 0 {
                if let Some(row) = row.cast::<HtmlElement>() {
                    focus_editor(&row, ".grid-example:last-of-type textarea");
                }
            }
        });
    }
    let update = {
        let (cache, id, draft) = (props.drafts.clone(), word.id.clone(), draft.clone());
        Callback::from(move |value: Draft| {
            if value == Draft::default() {
                cache.borrow_mut().remove(&id);
            } else {
                cache.borrow_mut().insert(id.clone(), value.clone());
            }
            draft.set(value);
        })
    };

    let mut examples = draft.examples.clone();
    if let Some(change) = &mut examples {
        change.after.retain(|example| {
            example.id.is_some()
                || !example.sentence.trim().is_empty()
                || example
                    .translation
                    .as_ref()
                    .is_some_and(|text| !text.trim().is_empty())
        });
    }
    let examples = examples.filter(|change| change.before != change.after);
    let family = draft
        .family
        .as_ref()
        .filter(|edit| edit.after != word.family_text());
    let has_changes =
        draft.fields.iter().any(Option::is_some) || examples.is_some() || family.is_some();
    let save = {
        let (busy, error, saved, update, notify) = (
            busy.clone(),
            error.clone(),
            saved.clone(),
            update.clone(),
            props.on_saved.clone(),
        );
        let [word_edit, pos, ipa, meaning, keywords] = &draft.fields;
        let args = json!({
            "id": word.id, "word": word_edit, "pos": pos, "ipa": ipa, "meaning": meaning,
            "keywords": keywords, "examples": examples, "family": family,
        });
        Callback::from(move |()| {
            if *busy || !has_changes {
                return;
            }
            let (busy, error, saved, update, notify, args) = (
                busy.clone(),
                error.clone(),
                saved.clone(),
                update.clone(),
                notify.clone(),
                args.clone(),
            );
            busy.set(true);
            error.set(None);
            spawn_local(async move {
                match api::dictionary("save_management_word", args).await {
                    Ok(result) => {
                        saved.set(Some(result));
                        update.emit(Draft::default());
                        notify.emit(());
                    }
                    Err(message) => error.set(Some(message)),
                }
                busy.set(false);
            });
        })
    };

    let label = |field| format!("{} · {}", word.word, tr(field));
    let edit_field = |index: usize, current: &str| {
        let (draft, update, current) = (draft.clone(), update.clone(), current.to_owned());
        Callback::from(move |after| {
            let mut next = (*draft).clone();
            let before = next.fields[index]
                .as_ref()
                .map_or_else(|| current.clone(), |change| change.before.clone());
            next.fields[index] = (after != before).then_some(Change { before, after });
            update.emit(next);
        })
    };
    let field_cells = word.values().into_iter().enumerate().map(|(index, current)| {
        let (name, max) = WORD_FIELDS[index];
        let value = draft.fields[index].as_ref().map_or(current, |change| &change.after);
        let on_edit = edit_field(index, current);
        let content = if index < 3 {
            html! {
                <input class="grid-input" type="text" aria-label={label(name)}
                    list={(index == 1).then_some("management-pos")} maxlength={max.to_string()}
                    readonly={*busy} value={value.to_owned()} oninput={on_edit.reform(|event: InputEvent| {
                        event.target_unchecked_into::<HtmlInputElement>().value()
                    })}/>
            }
        } else {
            grid_area(value, label(name), max, *busy, "grid-text", on_edit)
        };
        if index == 0 {
            html!{<th scope="row" onclick={focus_cell}>{content}</th>}
        } else {
            html!{<td onclick={focus_cell}>{content}</td>}
        }
    });

    let edit_family = {
        let (draft, update, before) = (draft.clone(), update.clone(), word.family.clone());
        let original = word.family_text();
        Callback::from(move |after| {
            let mut next = (*draft).clone();
            let before = next
                .family
                .as_ref()
                .map_or_else(|| before.clone(), |edit| edit.before.clone());
            next.family = (after != original).then_some(FamilyEdit { before, after });
            update.emit(next);
        })
    };
    let examples = draft
        .examples
        .as_ref()
        .map_or(&word.examples, |change| &change.after);
    let mut shown = examples.clone();
    if shown.is_empty() {
        shown.push(Example::default());
    }
    let set_examples = {
        let (draft, update, before) = (draft.clone(), update.clone(), word.examples.clone());
        Callback::from(move |after| {
            let mut next = (*draft).clone();
            let before = next
                .examples
                .as_ref()
                .map_or_else(|| before.clone(), |change| change.before.clone());
            next.examples = (before != after).then_some(Change { before, after });
            update.emit(next);
        })
    };
    let display_examples = shown.iter().enumerate().map(|(index, example)| {
        let edit = |translation| {
            let (shown, set_examples) = (shown.clone(), set_examples.clone());
            Callback::from(move |value: String| {
                let mut after = shown.clone();
                if translation {
                    after[index].translation = (!value.is_empty()).then_some(value);
                } else {
                    after[index].sentence = value;
                }
                set_examples.emit(after);
            })
        };
        html! {
            <div class="grid-example" key={example.id.clone().unwrap_or_else(|| format!("new-{index}"))}>
                {grid_area(&example.sentence, label("Câu tiếng Anh"), 3000, *busy, "grid-text", edit(false))}
                if !example.sentence.is_empty() || example.translation.is_some() {
                    {grid_area(example.translation.as_deref().unwrap_or(""), label("Bản dịch (tùy chọn)"), 3000, *busy, "grid-translation", edit(true))}
                }
            </div>
        }
    });

    html! {
        <>
            <tr ref={row} class={classes!(has_changes.then_some("grid-dirty"))} onkeydown={{
                let save = save.clone();
                move |event: KeyboardEvent| {
                    if (event.ctrl_key() || event.meta_key()) && event.key().eq_ignore_ascii_case("s") {
                        event.prevent_default();
                        save.emit(());
                    }
                }
            }}>
                { for field_cells }
                <td onclick={focus_cell}>
                    if props.family {
                        {grid_area(draft.family.as_ref().map_or_else(|| word.family_text(), |edit| edit.after.clone()).as_str(),
                            label("Họ từ"), 30000, *busy, "grid-text", edit_family)}
                    } else {
                        { for display_examples }
                        if shown.last().is_some_and(|example| !example.sentence.trim().is_empty()) {
                            <button type="button" class="grid-add-example" disabled={*busy} title={tr("Thêm câu ví dụ")}
                                aria-label={label("Thêm câu ví dụ")} onclick={{
                                    let mut next = shown.clone();
                                    next.push(Example::default());
                                    move |_| {
                                        set_examples.emit(next.clone());
                                        focus_example.set(*focus_example + 1);
                                    }
                                }}>{icon("plus")}</button>
                        }
                    }
                </td>
                <td class="grid-save-cell">
                    <button class="grid-save" type="button" title={tr("Lưu mục từ")} aria-label={label("Lưu mục từ")}
                        aria-busy={busy.to_string()} disabled={*busy || !has_changes} onclick={save.reform(|_| ())}>
                        {icon("save")}
                    </button>
                </td>
            </tr>
            if let Some(message) = error.as_ref() {
                <tr><td class="management-row-error" colspan="7"><p role="alert">{message}</p></td></tr>
            }
        </>
    }
}

fn focus_editor(cell: &HtmlElement, selector: &str) {
    if let Ok(Some(editor)) = cell.query_selector(selector) {
        if let Ok(editor) = editor.dyn_into::<HtmlElement>() {
            let _ = editor.focus();
        }
    }
}

fn focus_cell(event: MouseEvent) {
    if let Some(cell) = event
        .current_target()
        .filter(|target| Some(target) == event.target().as_ref())
    {
        if let Ok(cell) = cell.dyn_into::<HtmlElement>() {
            focus_editor(&cell, "input, textarea");
        }
    }
}

fn grid_area(
    value: &str,
    label: String,
    max: usize,
    readonly: bool,
    class: &'static str,
    on_edit: Callback<String>,
) -> Html {
    html! {
        <div class={classes!("grid-grow", class)} data-value={value.to_owned()}>
            <textarea rows="1" maxlength={max.to_string()} aria-label={label} {readonly}
                placeholder={(class == "grid-translation").then(|| tr("Bản dịch (tùy chọn)"))}
                value={value.to_owned()} oninput={on_edit.reform(|event: InputEvent| {
                    event.target_unchecked_into::<HtmlTextAreaElement>().value()
                })}/>
        </div>
    }
}
