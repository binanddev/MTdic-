use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gloo_timers::{callback::Timeout, future::TimeoutFuture};
use serde_json::json;
use wasm_bindgen_futures::spawn_local;
use yew::Callback;

use crate::api;

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum NoteTarget {
    Dictionary(String),
    Notebook { list_id: String, word_id: String },
}

impl NoteTarget {
    async fn save(&self, note: String) -> Result<bool, String> {
        let (action, args) = match self {
            Self::Dictionary(id) => ("save_note", json!({"id": id, "note": note})),
            Self::Notebook { list_id, word_id } => (
                "notebook_note",
                json!({"list_id": list_id, "word_id": word_id, "note": note}),
            ),
        };
        api::dictionary(action, args).await
    }
}

#[derive(Clone, Default)]
pub struct NoteSaves(Rc<RefCell<HashMap<NoteTarget, Draft>>>);

impl PartialEq for NoteSaves {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Default, PartialEq)]
pub enum SaveStatus {
    #[default]
    Idle,
    Saving,
    Saved,
    Failed(String),
}

#[derive(Default)]
struct Draft {
    value: Option<String>,
    dirty: bool,
    running: bool,
    error: Option<String>,
    delay: Option<Timeout>,
    listener: Option<Callback<SaveStatus>>,
}

impl Draft {
    fn status(&self) -> SaveStatus {
        if let Some(error) = &self.error {
            SaveStatus::Failed(error.clone())
        } else if self.running || self.dirty {
            SaveStatus::Saving
        } else if self.value.is_some() {
            SaveStatus::Saved
        } else {
            SaveStatus::Idle
        }
    }

    fn notify(&self) {
        if let Some(listener) = &self.listener {
            listener.emit(self.status());
        }
    }
}

impl NoteSaves {
    pub fn subscribe(&self, id: &NoteTarget, listener: Callback<SaveStatus>) {
        let mut drafts = self.0.borrow_mut();
        let draft = drafts.entry(id.to_owned()).or_default();
        draft.listener = Some(listener);
        draft.notify();
    }

    pub fn unsubscribe(&self, id: &NoteTarget) {
        let mut drafts = self.0.borrow_mut();
        if let Some(draft) = drafts.get_mut(id) {
            draft.listener = None;
        }
    }

    pub fn value(&self, id: &NoteTarget) -> Option<String> {
        self.0
            .borrow()
            .get(id)
            .and_then(|draft| draft.value.clone())
    }

    pub fn update(&self, id: &NoteTarget, value: String) {
        let mut drafts = self.0.borrow_mut();
        let draft = drafts.entry(id.to_owned()).or_default();
        if draft.value.as_deref() == Some(value.as_str()) {
            return;
        }
        draft.value = Some(value);
        draft.error = None;
        draft.dirty = true;
        let (saves, id) = (self.clone(), id.to_owned());
        draft.delay = Some(Timeout::new(350, move || saves.flush(&id)));
        draft.notify();
    }

    pub fn flush(&self, id: &NoteTarget) {
        let value = {
            let mut drafts = self.0.borrow_mut();
            let Some(draft) = drafts.get_mut(id) else {
                return;
            };
            draft.delay = None;
            if !draft.dirty || draft.running {
                return;
            }
            draft.running = true;
            draft.dirty = false;
            draft.error = None;
            draft.notify();
            draft.value.clone().unwrap_or_default()
        };
        let (saves, id) = (self.clone(), id.to_owned());
        spawn_local(async move {
            let result = id.save(value).await;
            let more = {
                let mut drafts = saves.0.borrow_mut();
                let Some(draft) = drafts.get_mut(&id) else {
                    return;
                };
                draft.running = false;
                if let Err(error) = result {
                    if !draft.dirty {
                        draft.dirty = true;
                        draft.error = Some(error);
                    }
                }
                draft.notify();
                draft.dirty && draft.error.is_none() && draft.delay.is_none()
            };
            if more {
                saves.flush(&id);
            }
        });
    }

    pub async fn flush_all(&self) -> Result<(), String> {
        let ids: Vec<_> = self.0.borrow().keys().cloned().collect();
        for id in ids {
            self.flush(&id);
        }
        loop {
            {
                let drafts = self.0.borrow();
                if let Some(error) = drafts.values().find_map(|draft| draft.error.as_ref()) {
                    return Err(crate::i18n::trf("Chưa lưu được ghi chú: {}", &[error]));
                }
                if !drafts.values().any(|draft| draft.running || draft.dirty) {
                    return Ok(());
                }
            }
            TimeoutFuture::new(35).await;
        }
    }

    pub fn forget(&self, id: &NoteTarget) {
        self.0.borrow_mut().remove(id);
    }

    pub fn forget_word(&self, word: &str) {
        self.0.borrow_mut().retain(|target, _| match target {
            NoteTarget::Dictionary(id) | NoteTarget::Notebook { word_id: id, .. } => id != word,
        });
    }

    pub fn forget_notebook(&self, list: &str) {
        self.0.borrow_mut().retain(
            |target, _| !matches!(target, NoteTarget::Notebook { list_id, .. } if list_id == list),
        );
    }

    pub fn invalidate_saved(&self) {
        for draft in self.0.borrow_mut().values_mut() {
            if !draft.running && !draft.dirty {
                draft.value = None;
                draft.notify();
            }
        }
    }
}
