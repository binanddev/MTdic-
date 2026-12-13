mod entry;

use std::{cell::Cell, rc::Rc};

use gloo_timers::callback::Timeout;
use serde::Deserialize;
use serde_json::{json, Value};
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};
use yew::prelude::*;

use crate::{
    api::{self, Id, SearchResults, Word},
    dialogs::Modal,
    display_field,
    i18n::{tr, trf, Language},
    icon,
    note_saves::{NoteSaves, NoteTarget},
};

#[derive(Clone, Deserialize)]
struct List {
    id: String,
    name: String,
    description: String,
    count: u32,
    included: bool,
    study_date: Option<String>,
    reviewed: u32,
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

#[derive(Clone, Deserialize, PartialEq)]
struct ListEntry {
    #[serde(flatten)]
    word: Word,
    #[serde(default)]
    family: Vec<Word>,
    has_note: bool,
    reviewed: bool,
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
    pub on_play: Callback<(String, Option<String>)>,
    pub saves: NoteSaves,
    #[prop_or_default]
    pub last_read: Option<String>,
    #[prop_or_default]
    pub on_reading: Callback<(String, String)>,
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

#[derive(Clone, Copy, PartialEq)]
enum ReviewFilter {
    All,
    Pending,
    Reviewed,
}

fn local_study_date() -> (String, String) {
    let now = js_sys::Date::new_0();
    let (year, month, day) = (now.get_full_year(), now.get_month() + 1, now.get_date());
    let stamp = format!("{year:04}-{month:02}-{day:02}");
    let display = match crate::i18n::current() {
        Language::Vi => format!("{day:02}/{month:02}/{year:04}"),
        Language::En => stamp.clone(),
    };
    (stamp, trf("Buổi học {}", &[&display]))
}

fn progress(count: u32, reviewed: u32) -> Html {
    html! {
        <div class="notebook-progress">
            <div class="notebook-total">
                <span>{tr("Từ đã lưu")}</span>
                <strong>{count_label(count)}</strong>
            </div>
            if count > 0 {
                <label>
                    <span class="notebook-review-count">{trf("Đã ôn {} / {}", &[&reviewed.to_string(), &count.to_string()])}</span>
                    <progress max={count.to_string()} value={reviewed.to_string()} />
                </label>
            }
        </div>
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
    let review_filter = use_state_eq(|| ReviewFilter::All);
    let active_word = use_state_eq(|| props.last_read.clone());
    let adding = use_state(|| false);
    let lookup = use_state(String::new);
    let results = use_state(|| None::<Vec<Word>>);
    let busy = use_state(|| false);
    let error = use_state(|| None::<String>);
    let revision = use_state(|| 0_u64);
    let word_id = props.word.as_ref().map(|word| word.id.clone());
    let (today_date, today_name) = local_study_date();
    let today_list = lists.as_ref().and_then(|lists| {
        lists
            .iter()
            .find(|list| list.study_date.as_deref() == Some(today_date.as_str()))
    });
    let play_word = props.on_play.reform(|word| (word, None));
    let select_word = {
        let active_word = active_word.clone();
        Callback::from(move |word: String| active_word.set(Some(word)))
    };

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
            results.set(None);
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
                            Ok(result) => {
                                results.set(Some(result.words.into_iter().take(8).collect()))
                            }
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
        let (busy, error, revision, form, confirming, on_select, active_word, saves) = (
            busy.clone(),
            error.clone(),
            revision.clone(),
            form.clone(),
            confirming.clone(),
            props.on_select.clone(),
            active_word.clone(),
            props.saves.clone(),
        );
        let picker = word_id.is_some();
        Callback::from(move |(action, args): (&'static str, Value)| {
            if *busy {
                return;
            }
            busy.set(true);
            error.set(None);
            let (busy, error, revision, form, confirming, on_select, active_word, saves) = (
                busy.clone(),
                error.clone(),
                revision.clone(),
                form.clone(),
                confirming.clone(),
                on_select.clone(),
                active_word.clone(),
                saves.clone(),
            );
            spawn_local(async move {
                let open_list = !picker
                    && (action == "notebook_today"
                        || (action == "list_save" && args["id"].is_null()));
                let removed_list = (action == "list_delete")
                    .then(|| args["id"].as_str().map(str::to_owned))
                    .flatten();
                let changed_word = if action == "list_membership" && !picker {
                    args["list_id"]
                        .as_str()
                        .zip(args["word_id"].as_str())
                        .map(|(list, word)| {
                            (
                                list.to_owned(),
                                word.to_owned(),
                                args["included"].as_bool().unwrap_or_default(),
                            )
                        })
                } else {
                    None
                };
                let reply = if open_list {
                    api::dictionary::<Id>(action, args)
                        .await
                        .map(|reply| Some(reply.id))
                } else {
                    api::dictionary::<Value>(action, args).await.map(|_| None)
                };
                match reply {
                    Ok(open) => {
                        if matches!(action, "list_save" | "list_delete") {
                            form.dispatch(Edit::Set(None));
                            confirming.set(false);
                        }
                        if let Some((list_id, word_id, included)) = changed_word {
                            if included {
                                active_word.set(Some(word_id));
                            } else {
                                saves.forget(&NoteTarget::Notebook { list_id, word_id });
                            }
                        }
                        revision.set(*revision + 1);
                        if let Some(id) = removed_list {
                            saves.forget_notebook(&id);
                            on_select.emit(None);
                        } else if let Some(id) = open {
                            on_select.emit(Some(id));
                        }
                    }
                    Err(message) => error.set(Some(message)),
                }
                busy.set(false);
            });
        })
    };
    let open_today = mutate.reform({
        let word_id = word_id.clone();
        move |_| {
            let (date, name) = local_study_date();
            (
                "notebook_today",
                json!({"date": date, "name": name, "word_id": word_id}),
            )
        }
    });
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
                let matches_review = match *review_filter {
                    ReviewFilter::All => true,
                    ReviewFilter::Pending => !entry.reviewed,
                    ReviewFilter::Reviewed => entry.reviewed,
                };
                matches_review
                    && (word.word.to_lowercase().contains(&search)
                        || word.meaning.to_lowercase().contains(&search)
                        || word.pos.to_lowercase().contains(&search))
            })
            .collect();
        if *sort {
            filtered.sort_by_key(|entry| entry.word.word.to_lowercase());
        }
        filtered
    };
    let selected_index = active_word
        .as_ref()
        .and_then(|active| filtered.iter().position(|entry| entry.word.id == *active))
        .unwrap_or_default();
    {
        let on_reading = props.on_reading.clone();
        let selection = props
            .list_id
            .as_ref()
            .zip(filtered.get(selected_index))
            .map(|(list, entry)| (list.clone(), entry.word.id.clone()));
        use_effect_with(selection, move |selection| {
            if let Some(selection) = selection {
                on_reading.emit(selection.clone());
            }
        });
    }
    let listed = lists
        .as_ref()
        .into_iter()
        .flatten()
        .filter(|list| {
            let q = query.trim().to_lowercase();
            list.name.to_lowercase().contains(&q) || list.description.to_lowercase().contains(&q)
        })
        .collect::<Vec<_>>();
    let notebook_card = |list: &List| {
        let open = props.on_select.reform({
            let id = list.id.clone();
            move |_| Some(id.clone())
        });
        html! {
            <button type="button" class="list-index-card" key={list.id.clone()} disabled={*busy} onclick={open}>
                <span class="list-index-icon">{icon(if list.study_date.is_some() { "calendar" } else { "book" })}</span>
                <span class="list-index-text"><strong>{list.name.clone()}</strong>
                    if !list.description.is_empty() { <small>{list.description.clone()}</small> }
                </span>
                <span class="list-index-count">{count_label(list.count)}
                    if list.count > 0 {
                        <small>{trf("Đã ôn {} / {}", &[&list.reviewed.to_string(), &list.count.to_string()])}</small>
                    }
                </span>
                {icon("chevron")}
            </button>
        }
    };
    let body = html! {
            <div class={classes!("list-panel", word_id.is_some().then_some("modal-body"))}>
                if let Some(list) = current {
                    <button type="button" class="back-link lists-back" disabled={*busy} onclick={props.on_select.reform(|_| None)}>
                        {icon("back")}{tr("Về sổ từ")}
                    </button>
                    <div class="section-heading list-page-heading">
                        <div><h1>{list.name.clone()}</h1>
                        </div>
                        <div class="list-actions">
                            <button class="button secondary" type="button" disabled={*busy}
                                onclick={{let (form, confirming)=(form.clone(), confirming.clone());
                                    let fields=Form{id:Some(list.id.clone()),name:list.name.clone(),description:list.description.clone()};
                                    move |_| {confirming.set(false); form.dispatch(Edit::Set(Some(fields.clone())));}}}>{icon("edit")}{tr("Sửa tên và mô tả")}</button>
                            <button class="icon-button delete" type="button" title={tr("Xóa sổ")} aria-label={tr("Xóa sổ")} disabled={*busy}
                                onclick={{let (form, confirming)=(form.clone(), confirming.clone()); move |_| {form.dispatch(Edit::Set(None));confirming.set(true);}}}>{icon("trash")}</button>
                        </div>
                    </div>
                } else if props.list_id.is_none() {
                    <div class="section-heading list-page-heading">
                        if let Some(word) = props.word.as_ref() {
                            <strong lang="en">{word.word.clone()}</strong>
                        } else {
                            <h1>{tr("Sổ từ")}</h1>
                        }
                        <button class="button secondary" type="button" disabled={*busy} onclick={new_list}>
                            {icon("plus")}{tr("Tạo sổ theo chủ đề")}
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
                        <label>{tr("Tên sổ")}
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
                            <button type="submit" class="button primary" disabled={*busy || editor.name.trim().is_empty()}>{tr("Lưu sổ")}</button>
                        </div>
                    </form>
                }
                if let (Some(word), Some(lists)) = (&word_id, lists.as_ref()) {
                    <div class="notebook-quick-save">
                        <span>{icon("calendar")}{tr("Buổi học hôm nay")}</span>
                        <button type="button" class="button primary" onclick={open_today.clone()}
                            disabled={*busy || today_list.is_some_and(|list| list.included)}>
                            {if today_list.is_some_and(|list| list.included) { tr("Đã lưu hôm nay") } else { tr("Thêm vào buổi hôm nay") }}
                        </button>
                    </div>
                    <div class="list-picker">
                        {for lists.iter().filter(|list| Some(list.id.as_str()) != today_list.map(|list| list.id.as_str())).map(|list| {
                            let action = mutate.reform({let list=list.id.clone(); let word=word.clone();
                                move |_| ("list_membership",json!({"list_id":list,"word_id":word,"included":true}))});
                            html!{<div key={list.id.clone()}>
                                <span><strong>{list.name.clone()}</strong>
                                    if !list.description.is_empty() { <small>{list.description.clone()}</small> }
                                </span>
                                <small>{count_label(list.count)}</small>
                                <button type="button" class="button secondary" disabled={*busy || list.included} onclick={action}>
                                    {if list.included { tr("Đã lưu") } else { tr("Thêm vào sổ") }}
                                </button>
                            </div>}
                        })}
                    </div>
                } else if let Some(list) = current {
                    {progress(list.count, list.reviewed)}
                    if !list.description.is_empty() { <p class="notebook-description">{list.description.clone()}</p> }
                    if *confirming {
                        <div class="list-form">
                            <strong>{tr("Xóa sổ này?")}</strong><p>{tr("Ghi chú học tập và tiến độ ôn trong sổ này sẽ bị xóa.")}</p>
                            <div class="list-actions">
                                <button class="button secondary" disabled={*busy} onclick={{let confirming=confirming.clone();move |_| confirming.set(false)}}>{tr("Hủy")}</button>
                                <button class="button danger" disabled={*busy} onclick={mutate.reform({let id=list.id.clone();move |_| ("list_delete",json!({"id":id}))})}>{tr("Xóa sổ")}</button>
                            </div>
                        </div>
                    }
                    <div class="list-filters">
                        <label class="search-field">{icon("search")}
                            <input type="search" value={(*query).clone()} placeholder={tr("Tìm từ trong sổ…")} aria-label={tr("Tìm từ trong sổ…")}
                                oninput={{let query=query.clone(); move |event: InputEvent| query.set(event.target_unchecked_into::<HtmlInputElement>().value())}}/>
                        </label>
                        <select aria-label={tr("Sắp xếp từ trong sổ")} onchange={{let sort=sort.clone(); move |event: Event| sort.set(event.target_unchecked_into::<HtmlSelectElement>().value()=="az")}}>
                            <option value="recent" selected={!*sort}>{tr("Mới thêm")}</option>
                            <option value="az" selected={*sort}>{tr("Theo bảng chữ cái")}</option>
                        </select>
                        <label class="list-family-switch">
                            <input type="checkbox" checked={props.show_family} onchange={props.on_family.reform(|event: Event| event.target_unchecked_into::<HtmlInputElement>().checked())}/>
                            {tr("Hiện họ từ")}
                        </label>
                        <button class="button secondary" disabled={*busy} aria-expanded={adding.to_string()} onclick={{let adding=adding.clone();move |_| adding.set(!*adding)}}>
                            {icon("plus")}{tr("Thêm từ từ điển")}
                        </button>
                    </div>
                    if *adding {
                        <label class="search-field">{icon("search")}
                            <input type="search" maxlength="300" autofocus=true value={(*lookup).clone()} placeholder={tr("Tìm trong từ điển để thêm…")}
                                aria-label={tr("Tìm trong từ điển để thêm…")} oninput={{let lookup=lookup.clone();move |event: InputEvent| {
                                    lookup.set(event.target_unchecked_into::<HtmlInputElement>().value());
                                }}}/>
                        </label>
                        <div class="list-lookup">
                            if !lookup.trim().is_empty() && results.as_ref().is_some_and(Vec::is_empty) {
                                <p class="muted">{tr("Không tìm thấy mục từ.")}</p>
                            }
                            {for results.as_ref().into_iter().flatten().map(|word| {
                                let include = words.as_ref().is_some_and(|entries| entries.iter().any(|entry| entry.word.id==word.id));
                                let add = mutate.reform({let list=list.id.clone(); let word=word.id.clone();move |_| (
                                    "list_membership",json!({"list_id":list,"word_id":word,"included":true}))});
                                html!{<div><span class="list-word-term"><strong lang="en">{word.word.clone()}</strong><span class="mini-pos">{display_field(&word.pos)}</span>
                                    {pronounce_button(word, &play_word)}</span>
                                    <button class="button secondary" disabled={*busy || include} onclick={add}>
                                        {if include {tr("Đã thêm")} else {tr("Thêm vào sổ")}}
                                    </button></div>}
                            })}
                        </div>
                    }
                    <div class="notebook-filter-tabs" role="group" aria-label={tr("Lọc theo tiến độ ôn")}>
                        {for [(ReviewFilter::All, "Tất cả"), (ReviewFilter::Pending, "Cần ôn"), (ReviewFilter::Reviewed, "Đã ôn")].into_iter().map(|(filter, label)| {
                            let review_filter = review_filter.clone();
                            html! {<button type="button" aria-pressed={(*review_filter == filter).to_string()}
                                onclick={move |_| review_filter.set(filter)}>{tr(label)}</button>}
                        })}
                    </div>
                    if words.as_ref().is_some_and(Vec::is_empty) {
                        <div class="notebook-empty">
                            {icon("book")}<p>{tr("Sổ này chưa có từ. Thêm từ từ điển để bắt đầu ghi chú.")}</p>
                        </div>
                    } else if words.is_some() && filtered.is_empty() {
                        <p class="muted">{tr("Không có từ phù hợp.")}</p>
                    } else if let Some(entry) = filtered.get(selected_index) {
                        <div class="notebook-spread">
                            <nav class="notebook-words" aria-label={tr("Các từ trong sổ")}>
                                {for filtered.iter().enumerate().map(|(index, entry)| {
                                    let select = select_word.reform({let id=entry.word.id.clone(); move |_| id.clone()});
                                    let target = NoteTarget::Notebook {list_id:list.id.clone(),word_id:entry.word.id.clone()};
                                    let has_note = props.saves.value(&target).map_or(entry.has_note, |note| !note.is_empty());
                                    html! {<button type="button" key={entry.word.id.clone()} aria-current={(index == selected_index).then_some("true")}
                                        class="notebook-word-link" onclick={select}>
                                        <span class="notebook-word-copy">
                                            <strong lang="en">{entry.word.word.clone()}</strong>
                                            <small lang="vi">{display_field(&entry.word.meaning)}</small>
                                        </span>
                                        <span class="notebook-word-indicators">
                                            if has_note { <span title={tr("Có ghi chú học tập")}>{icon("edit")}</span> }
                                            if entry.reviewed { <span title={tr("Đã ôn")}>{icon("check")}</span> }
                                        </span>
                                    </button>}
                                })}
                            </nav>
                            <select class="notebook-word-select" aria-label={tr("Các từ trong sổ")}
                                onchange={select_word.reform(|event: Event| event.target_unchecked_into::<HtmlSelectElement>().value())}>
                                {for filtered.iter().map(|item| html! {
                                    <option value={item.word.id.clone()} selected={item.word.id == entry.word.id}>{item.word.word.clone()}</option>
                                })}
                            </select>
                            <entry::NotebookEntry key={entry.word.id.clone()} list_id={list.id.clone()} entry={(*entry).clone()}
                                saves={props.saves.clone()} busy={*busy} data_revision={props.data_revision}
                                on_open={props.on_open.clone()} on_play={props.on_play.clone()}
                                previous={selected_index.checked_sub(1).map(|i| filtered[i].word.id.clone())}
                                next={filtered.get(selected_index + 1).map(|entry| entry.word.id.clone())}
                                on_select={select_word.clone()}
                                on_review={mutate.reform({let (list_id,word_id,reviewed)=(list.id.clone(),entry.word.id.clone(),!entry.reviewed);
                                    move |_| ("notebook_review",json!({"list_id":list_id,"word_id":word_id,"reviewed":reviewed}))})}
                                on_remove={mutate.reform({let (list,word)=(list.id.clone(),entry.word.id.clone());
                                    move |_| ("list_membership",json!({"list_id":list,"word_id":word,"included":false}))})}/>
                        </div>
                    } else {
                        <p class="muted" role="status">{tr("Đang tải sổ từ…")}</p>
                    }
                 } else if lists.is_some() {
                    if props.list_id.is_some() {
                        <button type="button" class="back-link lists-back" onclick={props.on_select.reform(|_| None)}>
                            {icon("back")}{tr("Về sổ từ")}
                        </button>
                        <p class="muted">{tr("Không tìm thấy sổ từ.")}</p>
                    } else {
                        <section class="notebook-today">
                            <div class="section-heading">
                                <div class="notebook-today-title">{icon("calendar")}<div>
                                    <h2>{tr("Buổi học hôm nay")}</h2>
                                    <p>{today_name.clone()}</p>
                                </div></div>
                                <button type="button" class="button primary" disabled={*busy} onclick={open_today}>
                                    {if today_list.is_some() { tr("Mở buổi học") } else { tr("Bắt đầu buổi học") }}{icon("chevron")}
                                </button>
                            </div>
                            {progress(today_list.map_or(0, |list| list.count), today_list.map_or(0, |list| list.reviewed))}
                        </section>
                        <label class="search-field notebook-library-search">{icon("search")}
                            <input type="search" value={(*query).clone()} placeholder={tr("Tìm sổ hoặc buổi học…")} aria-label={tr("Tìm sổ hoặc buổi học…")}
                                oninput={{let query=query.clone(); move |event: InputEvent| query.set(event.target_unchecked_into::<HtmlInputElement>().value())}}/>
                        </label>
                        if listed.iter().any(|list| list.study_date.as_deref().is_some_and(|date| date != today_date)) {
                            <section class="notebook-library">
                                <h2>{tr("Các buổi học trước")}</h2>
                                <div class="list-index">
                                    {for listed.iter().filter(|list| list.study_date.as_deref().is_some_and(|date| date != today_date)).map(|list| notebook_card(list))}
                                </div>
                            </section>
                        }
                        <section class="notebook-library">
                            <h2>{tr("Sổ theo chủ đề")}</h2>
                            if listed.iter().any(|list| list.study_date.is_none()) {
                                <div class="list-index">{for listed.iter().filter(|list| list.study_date.is_none()).map(|list| notebook_card(list))}</div>
                            } else {
                                <p class="muted">{if query.trim().is_empty() {tr("Chưa có sổ theo chủ đề.")} else {tr("Không tìm thấy sổ phù hợp.")}}</p>
                            }
                        </section>
                    }
                } else {
                    <p class="muted" role="status">{tr("Đang tải sổ từ…")}</p>
                }
            </div>
    };

    if word_id.is_some() {
        html! { <Modal title={tr("Lưu vào sổ từ")} on_close={props.on_close.clone()} busy={*busy}>{body}</Modal> }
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
