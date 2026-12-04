mod api;
mod dialogs;
mod learning;
mod note_document;
mod note_saves;
mod notes;

use std::{cell::Cell, rc::Rc};

use api::{Audio, Cleared, Detail, Exported, SearchResults, Word};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use dialogs::{EditDialog, ImportDialog};
use gloo_timers::callback::Timeout;
use serde_json::json;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Blob, BlobPropertyBag, HtmlAudioElement, HtmlInputElement, HtmlSelectElement, Url};
use yew::prelude::*;

pub fn icon(name: &str) -> Html {
    let lines = match name {
        "study" => "M3 8l9-4 9 4-9 4-9-4Zm4 2v6c3 2 7 2 10 0v-6m4-2v7",
        "settings" => "M4 6h16M4 12h16M4 18h16m-12-2v4m8-10v4M8 4v4",
        "book" => "M12 6c-3-2-6-3-9-2v15c3-1 6 0 9 2 3-2 6-3 9-2V4c-3-1-6 0-9 2Zm0 0v15",
        "search" => "M21 21l-4.3-4.3M19 11a8 8 0 1 1-16 0 8 8 0 0 1 16 0Z",
        "plus" => "M12 5v14M5 12h14",
        "upload" => "M12 16V3m-5 5 5-5 5 5M4 15v5h16v-5",
        "download" => "M12 3v13m-5-5 5 5 5-5M4 15v5h16v-5",
        "audio" => "M4 10v4h4l5 4V6l-5 4H4Zm12-1a4 4 0 0 1 0 6m2-8a7 7 0 0 1 0 10",
        "edit" => "m14 6 4 4M4 20l4.5-1L20 7.5 16.5 4 5 15.5 4 20Z",
        "trash" => "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 10v7m4-7v7",
        "link" => "m10 13 4-4m-5-1 2-2a4 4 0 0 1 6 6l-2 2m0 2-2 2a4 4 0 0 1-6-6l2-2",
        "close" => "m6 6 12 12M6 18 18 6",
        "chevron" => "m9 6 6 6-6 6",
        "back" => "m14 6-6 6 6 6",
        "folder" => "M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z",
        _ => "",
    };
    html! { <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" fill="none"
        stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round">
        <path d={lines.to_owned()} />
    </svg> }
}

pub fn pos_label(pos: &str) -> &str {
    match pos {
        "n" => "Danh từ",
        "v" => "Động từ",
        "adj" => "Tính từ",
        "adv" => "Trạng từ",
        "prep" => "Giới từ",
        "pron" => "Đại từ",
        "conj" => "Liên từ",
        "interj" => "Thán từ",
        "det" => "Từ hạn định",
        _ => pos,
    }
}

pub const POS: [&str; 9] = [
    "n", "v", "adj", "adv", "prep", "pron", "conj", "interj", "det",
];

#[derive(Clone, PartialEq)]
enum Dialog {
    Add,
    Edit(Detail, bool),
    Import,
    Delete(Word),
    Study,
    Clear,
}

#[derive(Default)]
struct Revision(u64);

impl Reducible for Revision {
    type Action = ();

    fn reduce(self: Rc<Self>, _: ()) -> Rc<Self> {
        Rc::new(Self(self.0 + 1))
    }
}

type AudioPlayer = Option<(HtmlAudioElement, String)>;

fn stop(player: &mut AudioPlayer) {
    if let Some((audio, url)) = player.take() {
        let _ = audio.pause();
        let _ = Url::revoke_object_url(&url);
    }
}

async fn play(
    word: &str,
    example: Option<&str>,
    generation: u64,
    latest: &Cell<u64>,
    player: &std::cell::RefCell<AudioPlayer>,
) -> Result<(), String> {
    let mut tts_only = false;
    loop {
        let audio: Audio = api::dictionary(
            "pronounce",
            json!({
                "id": word, "example_id": example, "tts_only": tts_only,
            }),
        )
        .await?;
        if latest.get() != generation {
            return Ok(());
        }
        let bytes = STANDARD
            .decode(audio.data)
            .map_err(|_| "Dữ liệu âm thanh không hợp lệ.")?;
        let parts = js_sys::Array::new();
        parts.push(&js_sys::Uint8Array::from(bytes.as_slice()));
        let props = BlobPropertyBag::new();
        props.set_type(&audio.mime);
        let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &props)
            .map_err(|_| "Không thể chuẩn bị âm thanh.")?;
        let url = Url::create_object_url_with_blob(&blob).map_err(|_| "Không thể mở âm thanh.")?;
        let sound = match HtmlAudioElement::new_with_src(&url) {
            Ok(sound) => sound,
            Err(_) => {
                let _ = Url::revoke_object_url(&url);
                return Err("Không thể mở trình phát âm thanh.".into());
            }
        };
        *player.borrow_mut() = Some((sound.clone(), url));
        if let Ok(promise) = sound.play() {
            if JsFuture::from(promise).await.is_ok() {
                return Ok(());
            }
        }
        if latest.get() != generation {
            return Ok(());
        }
        stop(&mut player.borrow_mut());
        if audio.mime != "audio/mpeg" {
            return Err("Không phát được giọng đọc. Hãy kiểm tra thiết bị âm thanh.".into());
        }
        tts_only = true;
    }
}

#[derive(Properties, PartialEq)]
struct WordTableProps {
    words: Vec<Word>,
    label: &'static str,
    #[prop_or(false)]
    show_count: bool,
    on_open: Callback<String>,
}

fn display_field(value: &str) -> &str {
    if value.is_empty() {
        "—"
    } else {
        value
    }
}

#[function_component(WordTable)]
fn word_table(props: &WordTableProps) -> Html {
    html! {
        <div class="table-wrap">
            <table class="word-table" aria-label={props.label}>
                <thead><tr>
                    <th scope="col">{"Từ"}</th>
                    <th scope="col">{"Loại từ"}</th>
                    <th scope="col">{"Nghĩa tiếng Việt"}</th>
                    if props.show_count { <th scope="col" class="lookup-total">{"Lượt tra"}</th> }
                    <th scope="col" class="table-action">{"Hành động"}</th>
                </tr></thead>
                <tbody>{for props.words.iter().cloned().map(|row| {
                    let on_open = props.on_open.reform({ let id = row.id.clone(); move |_| id.clone() });
                    let label = format!("Xem {}", row.word);
                    html! { <tr key={row.id}>
                        <th scope="row"><span lang="en">{row.word}</span>
                            if let Some(kind) = row.match_kind {
                                <small>{if kind == "related" { "Liên quan" } else { "Gần đúng" }}</small>
                            }
                        </th>
                        <td>{display_field(&row.pos)}</td>
                        <td>{display_field(&row.meaning)}</td>
                        if props.show_count { <td class="lookup-total">{row.lookup_count.unwrap_or_default()}</td> }
                        <td class="table-action"><button class="table-link" aria-label={label} onclick={on_open}>
                            {"Xem"}{icon("chevron")}
                        </button></td>
                    </tr>}
                })}</tbody>
            </table>
        </div>
    }
}

#[function_component(App)]
fn app() -> Html {
    let query = use_state(String::new);
    let scope = use_state(String::new);
    let show_results = use_state(|| false);
    let page = use_state(|| 0_u32);
    let revision = use_reducer(Revision::default);
    let search = use_state(|| None::<SearchResults>);
    let selected = use_state(|| None::<String>);
    let entry = use_state(|| None::<Detail>);
    let history = use_state(Vec::<String>::new);
    let dialog = use_state(|| None::<Dialog>);
    let notice = use_state(|| None::<(String, bool)>);
    let player = use_mut_ref(|| None::<(HtmlAudioElement, String)>);
    let play_generation = use_memo((), |_| Cell::new(0_u64));
    let exporting = use_state(|| false);
    let data_menu = use_state(|| false);
    let note_saves = use_memo((), |_| note_saves::NoteSaves::default());
    let note_generation = use_state(|| 0_u64);
    let setting_preference = use_state(|| false);

    {
        let search = search.clone();
        let selected = selected.clone();
        let notice = notice.clone();
        use_effect_with(
            ((*query).clone(), (*scope).clone(), *page, revision.0),
            move |(q, scope, page, _)| {
                search.set(None);
                let alive = Rc::new(Cell::new(true));
                let active = alive.clone();
                let args = json!({ "query": q, "scope": scope, "offset": *page * 60 });
                let initial = q.trim().is_empty();
                let timer = Timeout::new(140, move || {
                    spawn_local(async move {
                        let result = api::dictionary::<SearchResults>("search", args).await;
                        if active.get() {
                            match result {
                                Ok(results) => {
                                    if initial && selected.is_none() {
                                        selected.set(
                                            results
                                                .words
                                                .iter()
                                                .find(|word| {
                                                    word.word == "prove" && word.pos == "v"
                                                })
                                                .or_else(|| results.words.first())
                                                .map(|word| word.id.clone()),
                                        );
                                    }
                                    search.set(Some(results));
                                }
                                Err(error) => {
                                    notice.set(Some((error, true)));
                                    search.set(Some(SearchResults::default()));
                                }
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

    {
        let player = player.clone();
        let play_generation = play_generation.clone();
        use_effect_with((*selected).clone(), move |_| {
            play_generation.set(play_generation.get() + 1);
            stop(&mut player.borrow_mut());
        });
    }

    {
        let entry = entry.clone();
        let notice = notice.clone();
        use_effect_with(((*selected).clone(), revision.0), move |(id, _)| {
            let alive = Rc::new(Cell::new(true));
            let active = alive.clone();
            if entry.as_ref().map(|detail| &detail.entry.id) != id.as_ref() {
                entry.set(None);
            }
            if let Some(id) = id.clone() {
                spawn_local(async move {
                    let result = api::dictionary::<Detail>("detail", json!({ "id": id })).await;
                    if active.get() {
                        match result {
                            Ok(detail) => entry.set(Some(detail)),
                            Err(error) => notice.set(Some((error, true))),
                        }
                    }
                });
            }
            move || alive.set(false)
        });
    }

    let on_query = {
        let query = query.clone();
        let page = page.clone();
        let show_results = show_results.clone();
        Callback::from(move |event: InputEvent| {
            let value = event.target_unchecked_into::<HtmlInputElement>().value();
            show_results.set(!value.trim().is_empty());
            query.set(value);
            page.set(0);
        })
    };
    let on_scope = {
        let scope = scope.clone();
        let page = page.clone();
        let show_results = show_results.clone();
        let query = query.clone();
        Callback::from(move |event: Event| {
            scope.set(event.target_unchecked_into::<HtmlSelectElement>().value());
            show_results.set(!query.trim().is_empty());
            page.set(0);
        })
    };
    let navigate = {
        let selected = selected.clone();
        let history = history.clone();
        Callback::from(move |id: String| {
            if let Some(previous) = selected.as_ref() {
                if previous == &id {
                    return;
                }
                let mut back = (*history).clone();
                back.push(previous.clone());
                history.set(back);
            }
            selected.set(Some(id));
        })
    };
    let open_result = {
        let navigate = navigate.clone();
        let show_results = show_results.clone();
        let revision = revision.clone();
        let notice = notice.clone();
        Callback::from(move |id: String| {
            show_results.set(false);
            navigate.emit(id.clone());
            let (revision, notice) = (revision.clone(), notice.clone());
            spawn_local(async move {
                match api::dictionary::<bool>("record_lookup", json!({"id": id})).await {
                    Ok(_) => revision.dispatch(()),
                    Err(error) => notice.set(Some((error, true))),
                }
            });
        })
    };
    let search_keyboard = {
        let search = search.clone();
        let open_result = open_result.clone();
        let show_results = show_results.clone();
        Callback::from(move |event: KeyboardEvent| {
            if event.key() == "Enter" && *show_results {
                if let Some(word) = search.as_ref().and_then(|results| results.words.first()) {
                    event.prevent_default();
                    open_result.emit(word.id.clone());
                }
            }
            if event.key() == "Escape" {
                show_results.set(false);
            }
        })
    };
    let go_back = {
        let history = history.clone();
        let selected = selected.clone();
        Callback::from(move |_| {
            let mut back = (*history).clone();
            if let Some(id) = back.pop() {
                history.set(back);
                selected.set(Some(id));
            }
        })
    };
    let play_sound = {
        let player = player.clone();
        let notice = notice.clone();
        let latest = play_generation.clone();
        Callback::from(move |(word, example): (String, Option<String>)| {
            let player = player.clone();
            let notice = notice.clone();
            let latest = latest.clone();
            let generation = latest.get() + 1;
            latest.set(generation);
            stop(&mut player.borrow_mut());
            spawn_local(async move {
                if let Err(error) =
                    play(&word, example.as_deref(), generation, &latest, &player).await
                {
                    if latest.get() == generation {
                        notice.set(Some((error, true)));
                    }
                }
            });
        })
    };
    let close = {
        let dialog = dialog.clone();
        Callback::from(move |_| dialog.set(None))
    };
    let on_saved = {
        let navigate = navigate.clone();
        let query = query.clone();
        let show_results = show_results.clone();
        let page = page.clone();
        let revision = revision.clone();
        let dialog = dialog.clone();
        let notice = notice.clone();
        Callback::from(move |id| {
            query.set(String::new());
            show_results.set(false);
            page.set(0);
            navigate.emit(id);
            revision.dispatch(());
            dialog.set(None);
            notice.set(Some(("Đã lưu mục từ.".into(), false)));
        })
    };
    let on_imported = {
        let revision = revision.clone();
        let dialog = dialog.clone();
        let notice = notice.clone();
        let page = page.clone();
        let (note_saves, note_generation) = (note_saves.clone(), note_generation.clone());
        Callback::from(move |message| {
            note_saves.invalidate_saved();
            note_generation.set(*note_generation + 1);
            page.set(0);
            revision.dispatch(());
            dialog.set(None);
            notice.set(Some((message, false)));
        })
    };
    let export = {
        let notice = notice.clone();
        let exporting = exporting.clone();
        let note_saves = note_saves.clone();
        Callback::from(move |_| {
            let (notice, exporting, saves) =
                (notice.clone(), exporting.clone(), note_saves.clone());
            exporting.set(true);
            spawn_local(async move {
                let result: Result<Option<Exported>, String> = async {
                    let Some(path) = api::choose("export").await? else {
                        return Ok(None);
                    };
                    saves.flush_all().await?;
                    api::dictionary("export", json!({ "path": path }))
                        .await
                        .map(Some)
                }
                .await;
                match result {
                    Ok(Some(report)) => notice.set(Some((
                        format!(
                            "Đã sao lưu {} mục từ và {} tệp MP3.",
                            report.total, report.audio
                        ),
                        false,
                    ))),
                    Ok(None) => {}
                    Err(error) => notice.set(Some((error, true))),
                }
                exporting.set(false);
            });
        })
    };

    let on_study_open = {
        let (dialog, navigate, show_results) =
            (dialog.clone(), navigate.clone(), show_results.clone());
        Callback::from(move |id| {
            dialog.set(None);
            show_results.set(false);
            navigate.emit(id);
        })
    };
    let refresh = {
        let revision = revision.clone();
        Callback::from(move |_| revision.dispatch(()))
    };
    let on_cleared = {
        let (dialog, revision, notice, selected, entry, query, page, history, show_results) = (
            dialog.clone(),
            revision.clone(),
            notice.clone(),
            selected.clone(),
            entry.clone(),
            query.clone(),
            page.clone(),
            history.clone(),
            show_results.clone(),
        );
        let note_saves = note_saves.clone();
        Callback::from(move |report: Cleared| {
            note_saves.invalidate_saved();
            dialog.set(None);
            selected.set(None);
            entry.set(None);
            history.set(Vec::new());
            query.set(String::new());
            page.set(0);
            show_results.set(false);
            revision.dispatch(());
            notice.set(Some((
                format!(
                    "Đã xóa {} mục từ. Bản sao đã lưu tại {}.",
                    report.total, report.path
                ),
                false,
            )));
        })
    };

    let detail = if let Some(detail) = (*entry).clone() {
        let Word {
            id,
            word,
            pos,
            meaning,
            ..
        } = detail.entry.clone();
        let sound = play_sound.reform({
            let id = id.clone();
            move |_| (id.clone(), None)
        });
        let edit = {
            let dialog = dialog.clone();
            let detail = detail.clone();
            Callback::from(move |_| dialog.set(Some(Dialog::Edit(detail.clone(), false))))
        };
        let add_relation = {
            let dialog = dialog.clone();
            let detail = detail.clone();
            Callback::from(move |_| dialog.set(Some(Dialog::Edit(detail.clone(), true))))
        };
        let toggle_suggestions = {
            let (revision, note, busy) =
                (revision.clone(), notice.clone(), setting_preference.clone());
            let id = id.clone();
            let enabled = !detail.suggestions_enabled;
            Callback::from(move |_| {
                if *busy {
                    return;
                }
                busy.set(true);
                let (revision, note, busy, id) =
                    (revision.clone(), note.clone(), busy.clone(), id.clone());
                spawn_local(async move {
                    match api::dictionary::<bool>(
                        "study_preference",
                        json!({"id": id, "enabled": enabled}),
                    )
                    .await
                    {
                        Ok(_) => revision.dispatch(()),
                        Err(message) => note.set(Some((message, true))),
                    }
                    busy.set(false);
                });
            })
        };
        let delete = {
            let dialog = dialog.clone();
            let word = detail.entry.clone();
            Callback::from(move |_| dialog.set(Some(Dialog::Delete(word.clone()))))
        };
        html! {
            <article class="entry-card entry-layout" key={id.clone()}>
                <div class="entry-main">
                <div class="entry-top">
                    <div class="word-block">
                        <div class="headword">
                            <h1 lang="en">{word}</h1>
                            if !pos.is_empty() { <span class="pos-pill" title={pos_label(&pos).to_owned()}>{pos}</span> }
                        </div>
                        <div class="pronunciation">
                            if !detail.ipa.is_empty() { <span class="ipa">{detail.ipa}</span> }
                            <button class="audio-button" aria-label="Phát âm mục từ" title="Phát âm mục từ" onclick={sound}>{icon("audio")}</button>
                            if detail.has_audio { <span class="audio-note">{"MP3 cục bộ"}</span> }
                        </div>
                    </div>
                    <div class="edit-actions">
                        <button class="button secondary" onclick={edit}>{icon("edit")}{"Sửa"}</button>
                        <button class="icon-button delete" aria-label="Xóa mục từ" title="Xóa mục từ" onclick={delete}>{icon("trash")}</button>
                    </div>
                </div>
                <div class="entry-study-meta">
                    <span title="Tính khi mở mục từ từ kết quả tìm kiếm">{format!("{} lượt tra", detail.lookup_count)}</span>
                    <button class="table-link" disabled={*setting_preference} onclick={toggle_suggestions}>
                        {if detail.suggestions_enabled { "Tắt gợi ý học từ này" } else { "Bật lại gợi ý học" }}
                    </button>
                </div>
                <section class="entry-section definition">
                    <h2>{"Nghĩa tiếng Việt"}</h2>
                    if meaning.is_empty() { <p class="missing-definition">{"Chưa có nghĩa."}</p> } else { <p>{meaning}</p> }
                    if !detail.keywords.is_empty() {
                        <div class="entry-keywords"><strong>{"Từ khóa liên quan"}</strong>{detail.keywords}</div>
                    }
                </section>
                if !detail.examples.is_empty() {
                <section class="entry-section">
                    <h2>{"Câu ví dụ"}</h2>
                    <div class="examples">
                            { for detail.examples.into_iter().map(|example| {
                                let sound = play_sound.reform({
                                    let id = id.clone();
                                    let example_id = example.id.clone();
                                    move |_| (id.clone(), example_id.clone())
                                });
                                html! {
                                    <div class="example" key={example.id.unwrap_or_default()}>
                                        <button class="audio-button small" aria-label="Đọc câu ví dụ" title="Đọc câu ví dụ" onclick={sound}>{icon("audio")}</button>
                                        <div>
                                            <p lang="en" class="sentence">{example.sentence}</p>
                                            if let Some(translation) = example.translation { <p class="translation">{translation}</p> }
                                        </div>
                                    </div>
                                }
                            })}
                    </div>
                </section>
                }
                <section class="entry-section family">
                    <div class="section-heading">
                        <h2>{"Gia đình từ"}</h2>
                        <button class="button secondary" onclick={add_relation}>{icon("plus")}{"Thêm liên kết"}</button>
                    </div>
                    if detail.family.is_empty() {
                        <p class="muted">{"Chưa có từ hoặc cụm từ liên kết."}</p>
                    } else {
                        <WordTable words={detail.family} label="Gia đình từ" on_open={navigate.clone()}/>
                    }
                </section>
                </div>
                <notes::InlineNote key={format!("{id}-{}", *note_generation)} id={id.clone()} note={detail.note}
                    saves={(*note_saves).clone()} />
            </article>
        }
    } else {
        html! { <section class="entry-card empty-detail">
            <div class="empty-icon">{icon("book")}</div>
            if selected.is_some() {
                <h1>{"Đang mở mục từ…"}</h1>
            } else {
                <h1>{"Chọn một mục từ"}</h1>
                <p>{"Nhập từ khóa để tra cứu hoặc thêm mục từ mới."}</p>
            }
        </section> }
    };

    html! {
        <>
            <header class="app-header">
                <div class="brand">
                    <img class="brand-mark" src="/128x128.png" alt="" width="38" height="38" />
                    <div><strong>{"MTdic"}</strong><span>{"Từ điển Anh–Việt"}</span></div>
                </div>
                <div class="header-actions">
                    <button class="button secondary" onclick={{ let dialog = dialog.clone(); move |_| dialog.set(Some(Dialog::Study)) }}>
                        {icon("study")}<span>{"Học từ"}</span>
                    </button>
                    <div class="data-menu" onkeydown={{let data_menu = data_menu.clone(); move |event: KeyboardEvent| {
                        if event.key() == "Escape" { data_menu.set(false); }
                    }}}>
                        <button class="button secondary" aria-expanded={data_menu.to_string()} onclick={{
                            let data_menu = data_menu.clone(); move |_| data_menu.set(!*data_menu)
                        }}>{icon("settings")}<span>{"Dữ liệu"}</span></button>
                        if *data_menu {
                            <div class="data-actions" role="group" aria-label="Quản lý dữ liệu">
                                <button onclick={{let (dialog, data_menu) = (dialog.clone(), data_menu.clone()); move |_| {
                                    data_menu.set(false); dialog.set(Some(Dialog::Import));
                                }}}>{icon("upload")}{"Nhập từ"}</button>
                                <button disabled={*exporting} onclick={{let data_menu = data_menu.clone(); let export = export.clone(); move |event| {
                                    data_menu.set(false); export.emit(event);
                                }}}>{icon("download")}{"Sao lưu JSON"}</button>
                                <button class="clear-action" onclick={{let (dialog, data_menu) = (dialog.clone(), data_menu.clone()); move |_| {
                                    data_menu.set(false); dialog.set(Some(Dialog::Clear));
                                }}}>{icon("trash")}{"Xóa toàn bộ từ điển"}</button>
                            </div>
                        }
                    </div>
                    <button class="button primary" onclick={{ let dialog = dialog.clone(); move |_| dialog.set(Some(Dialog::Add)) }}>
                        {icon("plus")}<span>{"Thêm từ"}</span>
                    </button>
                </div>
            </header>
            <main class="workspace">
                <div class="lookup">
                    <label class="search-field">
                        {icon("search")}
                        <input type="search" placeholder="Tìm từ, nghĩa, IPA hoặc câu ví dụ…" aria-label="Tìm trong từ điển"
                            maxlength="300" value={(*query).clone()} oninput={on_query} onkeydown={search_keyboard}
                            onfocus={{let query = query.clone(); let show_results = show_results.clone();
                                move |_| if !query.trim().is_empty() { show_results.set(true); } }} />
                    </label>
                    <select class="filter" aria-label="Trường tìm kiếm" onchange={on_scope}>
                        <option value="" selected={scope.is_empty()}>{"Tất cả các trường"}</option>
                        <option value="word" selected={*scope == "word"}>{"Từ hoặc cụm từ"}</option>
                        <option value="meaning" selected={*scope == "meaning"}>{"Nghĩa và từ khóa"}</option>
                        <option value="examples" selected={*scope == "examples"}>{"Câu ví dụ"}</option>
                        <option value="details" selected={*scope == "details"}>{"IPA và loại từ"}</option>
                        <option value="notes" selected={*scope == "notes"}>{"Ghi chú"}</option>
                    </select>
                </div>
                if *show_results {
                    <section class="search-results">
                        <div class="section-heading">
                            <h2>{"Kết quả tìm kiếm"}</h2>
                            if selected.is_some() {
                                <button class="button secondary" onclick={{let show_results = show_results.clone(); move |_| show_results.set(false)}}>
                                    {icon("back")}{"Về mục từ"}
                                </button>
                            }
                        </div>
                        if let Some(results) = search.as_ref() {
                            if results.words.is_empty() {
                                <p class="muted">{"Không tìm thấy mục từ."}</p>
                            } else {
                                <WordTable words={results.words.clone()} label="Kết quả tìm kiếm" show_count=true on_open={open_result}/>
                            }
                            if *page > 0 || results.more {
                                <div class="pagination">
                                    <button class="icon-button" aria-label="Trang trước" disabled={*page == 0} onclick={{ let page = page.clone(); move |_| page.set(page.saturating_sub(1)) }}>{icon("back")}</button>
                                    <span>{format!("Trang {}", *page + 1)}</span>
                                    <button class="icon-button" aria-label="Trang sau" disabled={!results.more} onclick={{ let page = page.clone(); move |_| page.set(*page + 1) }}>{icon("chevron")}</button>
                                </div>
                            }
                        } else {
                            <p class="muted" aria-live="polite">{"Đang tìm…"}</p>
                        }
                    </section>
                } else {
                    <div class="reader">
                        if !history.is_empty() {
                            <button class="back-link" onclick={go_back}>{icon("back")}{"Quay lại"}</button>
                        }
                        {detail}
                    </div>
                }
            </main>
            if let Some((message, error)) = (*notice).clone() {
                <div class={classes!("toast", error.then_some("error"))} role={if error { "alert" } else { "status" }}>
                    <span>{message}</span>
                    <button class="icon-button" aria-label="Đóng thông báo" onclick={{ let notice = notice.clone(); move |_| notice.set(None) }}>{icon("close")}</button>
                </div>
            }
            {
                match &*dialog {
                    Some(Dialog::Add) => html!{<EditDialog on_close={close} on_saved={on_saved} />},
                    Some(Dialog::Edit(entry, focus_family)) => html!{<EditDialog detail={Some(entry.clone())} focus_family={*focus_family} on_close={close} on_saved={on_saved} />},
                    Some(Dialog::Study) => html!{<learning::StudyDialog on_close={close} on_open={on_study_open} on_changed={refresh}/>},
                    Some(Dialog::Clear) => html!{<learning::ClearDialog on_close={close} on_cleared={on_cleared} saves={(*note_saves).clone()}/>},
                    Some(Dialog::Import) => html!{<ImportDialog on_close={close} on_imported={on_imported} saves={(*note_saves).clone()}/>},
                    Some(Dialog::Delete(word)) => {
                        let word_id = word.id.clone();
                        let (revision, selected, dialog, notice, history, page) = (revision.clone(), selected.clone(),
                            dialog.clone(), notice.clone(), history.clone(), page.clone());
                        let saves = note_saves.clone();
                        let removed_id = word_id.clone();
                        let removed = Callback::from(move |_| {
                            saves.forget(&removed_id);
                            selected.set(None);
                            history.set(Vec::new());
                            page.set(0);
                            revision.dispatch(());
                            dialog.set(None);
                            notice.set(Some(("Đã xóa mục từ.".into(), false)));
                        });
                        html!{<dialogs::DeleteDialog id={word_id} word={word.word.clone()} pos={word.pos.clone()} on_close={close} on_removed={removed}/>}
                    }
                    None => Html::default(),
                }
            }
        </>
    }
}

fn main() {
    yew::Renderer::<App>::new().render();
}
