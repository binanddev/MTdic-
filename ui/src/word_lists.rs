use std::{cell::Cell, rc::Rc};

use gloo_timers::callback::Timeout;
use serde::Deserialize;
use serde_json::{json, Value};
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};
use yew::prelude::*;

use crate::{
    api::{self, SearchResults, Word},
    dialogs::Modal,
    display_field,
    i18n::{tr, trf, Language},
    icon,
};

#[derive(Clone, Deserialize)]
struct List {
    id: String,
    name: String,
    description: String,
    count: u32,
    included: bool,
}

#[derive(Clone, Default)]
struct Form {
    id: Option<String>,
    name: String,
    description: String,
}

#[derive(Clone, Default)]
struct EditForm(Option<Form>);

enum Edit {
    Set(Option<Form>),
    Name(String),
    Description(String),
}

impl Reducible for EditForm {
    type Action = Edit;

    fn reduce(mut self: Rc<Self>, update: Self::Action) -> Rc<Self> {
        let form = Rc::make_mut(&mut self);
        match update {
            Edit::Set(value) => form.0 = value,
            Edit::Name(value) => {
                if let Some(form) = &mut form.0 {
                    form.name = value;
                }
            }
            Edit::Description(value) => {
                if let Some(form) = &mut form.0 {
                    form.description = value;
                }
            }
        }
        self
    }
}

#[derive(Clone, Deserialize)]
struct ListEntry {
    #[serde(flatten)]
    word: Word,
    #[serde(default)]
    family: Vec<Word>,
}

#[derive(Properties, PartialEq)]
pub struct ListsProps {
    #[prop_or_default]
    pub word: Option<Word>,
    #[prop_or_default]
    pub list_id: Option<String>,
    #[prop_or_default]
    pub show_family: bool,
    #[prop_or_default]
    pub data_revision: u64,
    #[prop_or_default]
    pub on_select: Callback<Option<String>>,
    #[prop_or_default]
    pub on_close: Callback<()>,
    #[prop_or_default]
    pub on_open: Callback<String>,
    #[prop_or_default]
    pub on_play: Callback<String>,
    #[prop_or_default]
    pub on_family: Callback<bool>,
}

fn count_label(count: u32) -> String {
    match crate::i18n::current() {
        Language::Vi => format!("{count} từ"),
        Language::En if count == 1 => "1 word".into(),
        Language::En => format!("{count} words"),
    }
}

#[function_component(ListsView)]
pub fn lists_view(props: &ListsProps) -> Html {
    let _locale = use_context::<Language>();
    let lists = use_state(|| None::<Vec<List>>);
    let words = use_state(|| None::<Vec<ListEntry>>);
    let form = use_reducer(EditForm::default);
    let confirming = use_state(|| false);
    let query = use_state(String::new);
    let sort = use_state(|| false);
    let adding = use_state(|| false);
    let lookup = use_state(String::new);
    let results = use_state(Vec::<Word>::new);
    let busy = use_state(|| false);
    let error = use_state(|| None::<String>);
    let revision = use_state(|| 0_u64);
    let word_id = props.word.as_ref().map(|word| word.id.clone());

    {
        let (lists, error) = (lists.clone(), error.clone());
        use_effect_with(
            (*revision, word_id.clone(), props.data_revision),
            move |(_, word, _)| {
                let alive = Rc::new(Cell::new(true));
                let active = alive.clone();
                let args = json!({"word_id": word});
                spawn_local(async move {
                    let reply = api::dictionary::<Vec<List>>("lists", args).await;
                    if !active.get() {
                        return;
                    }
                    match reply {
                        Ok(new) => lists.set(Some(new)),
                        Err(message) => {
                            error.set(Some(message));
                            lists.set(Some(Vec::new()));
                        }
                    }
                });
                move || alive.set(false)
            },
        );
    }
    {
        let (words, error) = (words.clone(), error.clone());
        use_effect_with(
            (
                props.list_id.clone(),
                *revision,
                props.show_family,
                props.data_revision,
            ),
            move |(list, _, show, _)| {
                words.set(None);
                let alive = Rc::new(Cell::new(true));
                let active = alive.clone();
                if let Some(list) = list.clone() {
                    let include_family = *show;
                    spawn_local(async move {
                        let result = api::dictionary::<Vec<ListEntry>>(
                            "list_items",
                            json!({"id": list, "include_family": include_family}),
                        )
                        .await;
                        if !active.get() {
                            return;
                        }
                        match result {
                            Ok(result) => words.set(Some(result)),
                            Err(message) => error.set(Some(message)),
                        }
                    });
                }
                move || alive.set(false)
            },
        );
    }
    {
        let (results, error) = (results.clone(), error.clone());
        use_effect_with(((*lookup).clone(), *adding), move |(q, open)| {
            results.set(Vec::new());
            let active = Rc::new(Cell::new(true));
            let request = active.clone();
            let q = q.trim().to_owned();
            let timer = open.then(|| {
                Timeout::new(170, move || {
                    if q.is_empty() {
                        return;
                    }
                    spawn_local(async move {
                        let result = api::dictionary::<SearchResults>(
                            "search",
                            json!({"query":q,"related":false}),
                        )
                        .await;
                        if !request.get() {
                            return;
                        }
                        match result {
                            Ok(result) => results.set(result.words.into_iter().take(8).collect()),
                            Err(message) => error.set(Some(message)),
                        }
                    });
                })
            });
            move || {
                active.set(false);
                drop(timer);
            }
        });
    }

    let mutate = {
        let (busy, error, revision, form, confirming, on_select) = (
            busy.clone(),
            error.clone(),
            revision.clone(),
            form.clone(),
            confirming.clone(),
            props.on_select.clone(),
        );
        Callback::from(move |(action, args): (&'static str, Value)| {
            if *busy {
                return;
            }
            busy.set(true);
            error.set(None);
            let (busy, error, revision, form, confirming, on_select) = (
                busy.clone(),
                error.clone(),
                revision.clone(),
                form.clone(),
                confirming.clone(),
                on_select.clone(),
            );
            spawn_local(async move {
                match api::dictionary::<Value>(action, args).await {
                    Ok(_) => {
                        form.dispatch(Edit::Set(None));
                        confirming.set(false);
                        revision.set(*revision + 1);
                        if action == "list_delete" {
                            on_select.emit(None);
                        }
                    }
                    Err(message) => error.set(Some(message)),
                }
                busy.set(false);
            });
        })
    };
    let new_list = {
        let (form, confirming) = (form.clone(), confirming.clone());
        Callback::from(move |_| {
            confirming.set(false);
            form.dispatch(Edit::Set(Some(Form::default())));
        })
    };
    let current = props
        .list_id
        .as_ref()
        .and_then(|id| lists.as_ref()?.iter().find(|list| list.id == *id));
    let filtered = {
        let search = query.trim().to_lowercase();
        let mut filtered: Vec<&ListEntry> = words
            .as_ref()
            .into_iter()
            .flatten()
            .filter(|entry| {
                let word = &entry.word;
                word.word.to_lowercase().contains(&search)
                    || word.meaning.to_lowercase().contains(&search)
                    || word.pos.to_lowercase().contains(&search)
            })
            .collect();
        if *sort {
            filtered.sort_by_key(|entry| entry.word.word.to_lowercase());
        }
        filtered
    };
    let body = html! {
            <div class={classes!("list-panel", word_id.is_some().then_some("modal-body"))}>
                if let Some(list) = current {
                    <button type="button" class="back-link lists-back" disabled={*busy} onclick={props.on_select.reform(|_| None)}>
                        {icon("back")}{tr("Tất cả danh sách")}
                    </button>
                    <div class="section-heading list-page-heading">
                        <div><h1>{list.name.clone()}</h1><p class="list-description">{count_label(list.count)}</p></div>
                        <div class="list-actions">
                            <button class="button secondary" type="button" disabled={*busy}
                                onclick={{let (form, confirming)=(form.clone(), confirming.clone());
                                    let fields=Form{id:Some(list.id.clone()),name:list.name.clone(),description:list.description.clone()};
                                    move |_| {confirming.set(false); form.dispatch(Edit::Set(Some(fields.clone())));}}}>{icon("edit")}{tr("Sửa danh sách")}</button>
                            <button class="icon-button delete" type="button" title={tr("Xóa danh sách")} aria-label={tr("Xóa danh sách")} disabled={*busy}
                                onclick={{let (form, confirming)=(form.clone(), confirming.clone()); move |_| {form.dispatch(Edit::Set(None));confirming.set(true);}}}>{icon("trash")}</button>
                        </div>
                    </div>
                } else if props.list_id.is_none() {
                    <div class="section-heading list-page-heading">
                        if let Some(word) = props.word.as_ref() {
                            <strong lang="en">{word.word.clone()}</strong>
                        } else {
                            <h1>{tr("Danh sách từ")}</h1>
                        }
                        <button class="button primary" type="button" disabled={*busy} onclick={new_list}>
                            {icon("plus")}{tr("Tạo danh sách")}
                        </button>
                    </div>
                }
                if let Some(message) = error.as_ref() { <p class="form-error" role="alert">{message.clone()}</p> }
                if let Some(editor) = form.0.as_ref() {
                    <form class="list-form form-fields" onsubmit={{
                        let editor = editor.clone(); let mutate = mutate.clone(); let word_id = word_id.clone();
                        move |event: SubmitEvent| {
                            event.prevent_default();
                            mutate.emit(("list_save", json!({"id":editor.id,"name":editor.name,
                                "description":editor.description,"word_id":word_id})));
                        }
                    }}>
                        <label>{tr("Tên danh sách")}
                            <input autofocus=true type="text" maxlength="100" required=true value={editor.name.clone()}
                                disabled={*busy} oninput={{let form=form.clone(); move |event: InputEvent| {
                                    form.dispatch(Edit::Name(event.target_unchecked_into::<HtmlInputElement>().value()));
                                }}} />
                        </label>
                        <label>{tr("Mô tả")}
                            <textarea maxlength="500" rows="2" value={editor.description.clone()} disabled={*busy}
                                oninput={{let form=form.clone(); move |event: InputEvent| {
                                    form.dispatch(Edit::Description(event.target_unchecked_into::<HtmlTextAreaElement>().value()));
                                }}} />
                        </label>
                        <div class="list-actions">
                            <button type="button" class="button secondary" disabled={*busy} onclick={{let form=form.clone(); move |_| form.dispatch(Edit::Set(None))}}>{tr("Hủy")}</button>
                            <button type="submit" class="button primary" disabled={*busy || editor.name.trim().is_empty()}>{tr("Lưu danh sách")}</button>
                        </div>
                    </form>
                }
                if lists.as_ref().is_some_and(Vec::is_empty) && form.0.is_none() {
                    <p class="muted">{tr("Chưa có danh sách nào.")}</p>
                }
                if let (Some(word), Some(lists)) = (&word_id, lists.as_ref()) {
                    <div class="list-picker">
                        {for lists.iter().map(|list| {
                            let action = mutate.reform({let next=!list.included; let list=list.id.clone(); let word=word.clone();
                                move |_| ("list_membership",json!({"list_id":list,"word_id":word,"included":next}))});
                            html!{<label key={list.id.clone()}>
                                <input type="checkbox" checked={list.included} disabled={*busy}
                                    onchange={{let included=list.included; move |event: Event| {
                                        event.target_unchecked_into::<HtmlInputElement>().set_checked(included);
                                        action.emit(());
                                    }}}/>
                                <span><strong>{list.name.clone()}</strong>
                                    if !list.description.is_empty() { <small>{list.description.clone()}</small> }
                                </span>
                                <small>{count_label(list.count)}</small>
                            </label>}
                        })}
                    </div>
                } else if let Some(list) = current {
                    if !list.description.is_empty() { <p class="list-description">{list.description.clone()}</p> }
                    if *confirming {
                        <div class="list-form">
                            <strong>{tr("Xóa danh sách này?")}</strong><p>{tr("Các mục từ vẫn còn trong từ điển.")}</p>
                            <div class="list-actions">
                                <button class="button secondary" disabled={*busy} onclick={{let confirming=confirming.clone();move |_| confirming.set(false)}}>{tr("Hủy")}</button>
                                <button class="button danger" disabled={*busy} onclick={mutate.reform({let id=list.id.clone();move |_| ("list_delete",json!({"id":id}))})}>{tr("Xóa danh sách")}</button>
                            </div>
                        </div>
                    }
                    <div class="list-filters">
                        <label class="search-field">{icon("search")}
                            <input type="search" value={(*query).clone()} placeholder={tr("Tìm trong danh sách…")} aria-label={tr("Tìm trong danh sách…")}
                                oninput={{let query=query.clone(); move |event: InputEvent| query.set(event.target_unchecked_into::<HtmlInputElement>().value())}}/>
                        </label>
                        <select aria-label={tr("Sắp xếp danh sách")} onchange={{let sort=sort.clone(); move |event: Event| sort.set(event.target_unchecked_into::<HtmlSelectElement>().value()=="az")}}>
                            <option value="recent" selected={!*sort}>{tr("Mới thêm")}</option>
                            <option value="az" selected={*sort}>{tr("Theo bảng chữ cái")}</option>
                        </select>
                        <label class="list-family-switch">
                            <input type="checkbox" checked={props.show_family} onchange={props.on_family.reform(|event: Event| event.target_unchecked_into::<HtmlInputElement>().checked())}/>
                            {tr("Hiện họ từ")}
                        </label>
                        <button class="button secondary" disabled={*busy} aria-expanded={adding.to_string()} onclick={{let adding=adding.clone();move |_| adding.set(!*adding)}}>
                            {icon("plus")}{tr("Thêm từ")}
                        </button>
                    </div>
                    if *adding {
                        <label class="search-field">{icon("search")}
                            <input type="search" maxlength="300" value={(*lookup).clone()} placeholder={tr("Tìm trong từ điển để thêm…")}
                                aria-label={tr("Tìm trong từ điển để thêm…")} oninput={{let lookup=lookup.clone();move |event: InputEvent| {
                                    lookup.set(event.target_unchecked_into::<HtmlInputElement>().value());
                                }}}/>
                        </label>
                        <div class="list-lookup">
                            {for results.iter().map(|word| {
                                let include = words.as_ref().is_some_and(|entries| entries.iter().any(|entry| entry.word.id==word.id));
                                let add = mutate.reform({let list=list.id.clone(); let word=word.id.clone();move |_| (
                                    "list_membership",json!({"list_id":list,"word_id":word,"included":true}))});
                                html!{<div><span class="list-word-term"><strong lang="en">{word.word.clone()}</strong><span class="mini-pos">{display_field(&word.pos)}</span>
                                    {pronounce_button(word, &props.on_play)}</span>
                                    <button class="button secondary" disabled={*busy || include} onclick={add}>
                                        {if include {tr("Đã thêm")} else {tr("Thêm vào danh sách")}}
                                    </button></div>}
                            })}
                        </div>
                    }
                    if words.as_ref().is_some_and(Vec::is_empty) {
                        <p class="muted">{tr("Danh sách này còn trống.")}</p>
                    } else if words.is_some() && filtered.is_empty() {
                        <p class="muted">{tr("Không có từ phù hợp.")}</p>
                    } else if !filtered.is_empty() {
                        <div class="table-wrap">
                            <table class={classes!("word-table", props.show_family.then_some("with-family-column"))} aria-label={tr("Danh sách từ")}>
                                <thead><tr>
                                    <th scope="col">{tr("Từ")}</th>
                                    <th scope="col">{tr("Loại từ")}</th>
                                    <th scope="col">{tr("Nghĩa tiếng Việt")}</th>
                                    if props.show_family { <th scope="col" class="list-family-column">{tr("Họ từ")}</th> }
                                    <th scope="col" class="table-action">{tr("Hành động")}</th>
                                </tr></thead>
                                <tbody>{for filtered.into_iter().map(|entry| {
                                    let word = &entry.word;
                                    let open=props.on_open.reform({let id=word.id.clone(); move |_| id.clone()});
                                    let remove=mutate.reform({let list=list.id.clone();let word=word.id.clone();move |_| (
                                        "list_membership",json!({"list_id":list,"word_id":word,"included":false}))});
                                    html!{<tr key={word.id.clone()}>
                                        <th scope="row">
                                            <span class="list-word-term">
                                                <button class="table-link" lang="en" onclick={open}>{word.word.clone()}</button>
                                                {pronounce_button(word, &props.on_play)}
                                            </span>
                                        </th>
                                        <td>{display_field(&word.pos)}</td><td>{display_field(&word.meaning)}</td>
                                        if props.show_family {
                                            <td class="list-family-column">{family_cell(&entry.family, &props.on_open, &props.on_play)}</td>
                                        }
                                        <td class="table-action">
                                            <button class="icon-button delete" aria-label={tr("Xóa khỏi danh sách")}
                                                title={tr("Xóa khỏi danh sách")} disabled={*busy} onclick={remove}>{icon("trash")}</button>
                                        </td>
                                    </tr>}
                                })}</tbody>
                            </table>
                        </div>
                    }
                 } else if let Some(lists) = lists.as_ref() {
                    if props.list_id.is_some() {
                        <button type="button" class="back-link lists-back" onclick={props.on_select.reform(|_| None)}>
                            {icon("back")}{tr("Tất cả danh sách")}
                        </button>
                        <p class="muted">{tr("Không tìm thấy danh sách.")}</p>
                    } else {
                        <div class="list-index">
                            {for lists.iter().map(|list| {
                                let on_select=props.on_select.reform({let id=list.id.clone();move |_| Some(id.clone())});
                                html!{<button type="button" class="list-index-card" key={list.id.clone()} disabled={*busy} onclick={on_select}>
                                    <span class="list-index-icon">{icon("bookmark")}</span>
                                    <span class="list-index-text"><strong>{list.name.clone()}</strong>
                                        if !list.description.is_empty() { <small>{list.description.clone()}</small> }
                                    </span>
                                    <span class="list-index-count">{count_label(list.count)}</span>
                                    {icon("chevron")}
                                </button>}
                            })}
                        </div>
                    }
                } else {
                    <p class="muted" role="status">{tr("Đang tải danh sách…")}</p>
                }
            </div>
    };

    if word_id.is_some() {
        html! { <Modal title={tr("Lưu vào danh sách")} on_close={props.on_close.clone()} busy={*busy}>{body}</Modal> }
    } else {
        html! { <section class="word-lists-page">{body}</section> }
    }
}

fn family_cell(words: &[Word], open_entry: &Callback<String>, play: &Callback<String>) -> Html {
    if words.is_empty() {
        return html! { <span class="muted">{"—"}</span> };
    }
    html! {
        <ul class="list-family-entries">
            {for words.iter().map(|word| {
                let open = open_entry.reform({let id = word.id.clone(); move |_| id.clone()});
                let term = if word.pos.is_empty() { word.word.clone() } else { format!("{} ({})", word.word, word.pos) };
                html! {<li key={word.id.clone()}>
                    <span>
                        <button type="button" class="table-link" lang="en" onclick={open}>{term}</button>
                        if !word.meaning.is_empty() { {format!(": {}", word.meaning)} }
                    </span>
                    {pronounce_button(word, play)}
                </li>}
            })}
        </ul>
    }
}

fn pronounce_button(word: &Word, play: &Callback<String>) -> Html {
    let label = trf("Phát âm {}", &[&word.word]);
    let activate = play.reform({
        let id = word.id.clone();
        move |_| id.clone()
    });
    html! {<button class="audio-button small list-pronounce" type="button" title={label.clone()} aria-label={label}
    onclick={activate}>{icon("audio")}</button>}
}
