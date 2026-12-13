use std::{cell::Cell, rc::Rc};

use serde::Deserialize;
use serde_json::json;
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

use crate::{
    api::{self, Detail},
    display_field,
    i18n::tr,
    icon,
    note_saves::{NoteSaves, NoteTarget},
    notes::InlineNote,
};

use super::{family_cell, pronounce_button, ListEntry};

#[derive(Deserialize)]
struct Contents {
    note: String,
    detail: Detail,
}

#[derive(Properties, PartialEq)]
pub(super) struct EntryProps {
    pub list_id: String,
    pub entry: ListEntry,
    pub saves: NoteSaves,
    pub busy: bool,
    pub data_revision: u64,
    pub on_play: Callback<(String, Option<String>)>,
    pub on_open: Callback<String>,
    pub on_review: Callback<()>,
    pub on_remove: Callback<()>,
    pub previous: Option<String>,
    pub next: Option<String>,
    pub on_select: Callback<String>,
}

#[function_component(NotebookEntry)]
pub(super) fn notebook_entry(props: &EntryProps) -> Html {
    let content = use_state(|| None::<Result<Contents, String>>);
    let confirming = use_state_eq(|| false);
    let retry = use_state_eq(|| 0u32);
    let word = &props.entry.word;
    {
        let content = content.clone();
        use_effect_with(
            (
                props.list_id.clone(),
                word.id.clone(),
                *retry,
                props.data_revision,
            ),
            move |(list, word, _, _)| {
                let active = Rc::new(Cell::new(true));
                let keep = active.clone();
                let args = json!({"list_id": list, "word_id": word});
                spawn_local(async move {
                    let result = api::dictionary("notebook_entry", args).await;
                    if keep.get() {
                        content.set(Some(result));
                    }
                });
                move || active.set(false)
            },
        );
    }

    let target = NoteTarget::Notebook {
        list_id: props.list_id.clone(),
        word_id: word.id.clone(),
    };
    let open = props.on_open.reform({
        let id = word.id.clone();
        move |_| id.clone()
    });
    let play = props.on_play.reform(|word| (word, None));
    let select = |id: &Option<String>| {
        props.on_select.reform({
            let id = id.clone();
            move |_| id.clone().unwrap_or_default()
        })
    };
    let sample = |detail: &Detail, usage_id: Option<&str>| {
        detail.examples.iter().filter(|example| example.usage_id.as_deref() == usage_id)
            .map(|example| {
                let play = props.on_play.reform({
                    let (word_id, example_id) = (word.id.clone(), example.id.clone());
                    move |_| (word_id.clone(), example_id.clone())
                });
                html! {
                    <li class="example">
                        if example.id.is_some() {
                            <button type="button" class="audio-button small" aria-label={tr("Đọc câu ví dụ")} onclick={play}>{icon("audio")}</button>
                        }
                        <div>
                            <p class="sentence" lang="en">{example.sentence.clone()}</p>
                            if let Some(translation) = &example.translation {
                                <p class="translation" lang="vi">{translation.clone()}</p>
                            }
                        </div>
                    </li>
                }
            }).collect::<Html>()
    };

    html! {
        <section class="notebook-reading">
            <div class="notebook-reading-nav">
                <button type="button" class="button secondary" disabled={props.previous.is_none()} onclick={select(&props.previous)}>
                    {icon("back")}{tr("Từ trước")}
                </button>
                <button type="button" class="button secondary" disabled={props.next.is_none()} onclick={select(&props.next)}>
                    {tr("Từ tiếp theo")}{icon("chevron")}
                </button>
            </div>
            <div class="notebook-word">
                <div class="section-heading">
                    <div class="notebook-word-heading">
                        <h2 lang="en">{word.word.clone()}</h2>
                        if !word.pos.is_empty() { <span class="mini-pos">{word.pos.clone()}</span> }
                        {pronounce_button(word, &play)}
                    </div>
                    <button class="button secondary" type="button" onclick={open}>{tr("Mở trong từ điển")}{icon("chevron")}</button>
                </div>
                if let Some(Ok(item)) = content.as_ref() {
                    if !item.detail.ipa.is_empty() { <p class="notebook-ipa">{item.detail.ipa.clone()}</p> }
                }
                <p class="notebook-meaning" lang="vi">{display_field(&word.meaning)}</p>
                <div class="notebook-word-actions">
                    <button type="button" class={classes!("button", if props.entry.reviewed { "secondary" } else { "primary" })}
                        disabled={props.busy} onclick={props.on_review.reform(|_| ())}>
                        {icon(if props.entry.reviewed { "back" } else { "check" })}
                        {if props.entry.reviewed { tr("Đánh dấu cần ôn lại") } else { tr("Đánh dấu đã ôn") }}
                    </button>
                    <button type="button" class="icon-button delete" title={tr("Bỏ từ khỏi sổ")} aria-label={tr("Bỏ từ khỏi sổ")} disabled={props.busy}
                        onclick={{let confirming=confirming.clone(); move |_| confirming.set(!*confirming)}}>{icon("trash")}</button>
                </div>
                if *confirming {
                    <div class="list-form">
                        <p>{tr("Bỏ từ này và ghi chú học tập của nó khỏi sổ?")}</p>
                        <div class="list-actions">
                            <button type="button" class="button secondary" disabled={props.busy}
                                onclick={{let confirming=confirming.clone(); move |_| confirming.set(false)}}>{tr("Hủy")}</button>
                            <button type="button" class="button danger" disabled={props.busy} onclick={props.on_remove.reform(|_| ())}>{tr("Bỏ từ khỏi sổ")}</button>
                        </div>
                    </div>
                }
            </div>
            {match content.as_ref() {
                None => html! {<p class="muted" role="status">{tr("Đang tải ghi chú…")}</p>},
                Some(Err(message)) => html! {
                    <div class="form-error" role="alert">
                        {message.clone()}{" "}<button class="table-link" onclick={{let (retry,content)=(retry.clone(),content.clone()); move |_| {
                            content.set(None);
                            retry.set(*retry + 1);
                        }}}>{tr("Thử lại")}</button>
                    </div>
                },
                Some(Ok(item)) => html! {
                    <div class="notebook-note">
                        if !item.detail.examples.is_empty() {
                            <details class="notebook-reference">
                                <summary>{tr("Ví dụ trong từ điển")}</summary>
                                {for item.detail.usages.iter().filter(|usage| item.detail.examples.iter().any(|example|
                                    example.usage_id.as_deref() == Some(usage.id.as_str())
                                )).map(|usage| html! {
                                    <div class="notebook-reference-section">
                                        <strong lang="vi">{usage.meaning.clone()}</strong>
                                        <ul class="examples">{sample(&item.detail, Some(&usage.id))}</ul>
                                    </div>
                                })}
                                if item.detail.examples.iter().any(|example| example.usage_id.is_none()) {
                                    <ul class="examples">{sample(&item.detail, None)}</ul>
                                }
                            </details>
                        }
                        if !props.entry.family.is_empty() {
                            <details class="notebook-reference">
                                <summary>{tr("Họ từ")}</summary>
                                {family_cell(&props.entry.family, &props.on_open, &play)}
                            </details>
                        }
                        <InlineNote {target} note={item.note.clone()} saves={props.saves.clone()} title="Ghi chú học tập"
                            placeholder="Ghi cách dùng, cụm từ hoặc câu ví dụ của bạn…"/>
                    </div>
                },
            }}
        </section>
    }
}
