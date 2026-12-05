use crate::i18n::{tr, Language};
use std::{cell::RefCell, rc::Rc};

use wasm_bindgen::JsCast;
use web_sys::{Document, Element, HtmlDocument, HtmlElement, Node, Range, Selection};
use yew::prelude::*;

use crate::{
    note_document,
    note_saves::{NoteSaves, SaveStatus},
};

#[derive(Clone, Copy)]
enum Tool {
    Format(&'static str, &'static str),
    Insert(&'static str),
    Table,
}

const PARAGRAPH: Tool = Tool::Format("formatBlock", "p");
const BOLD: Tool = Tool::Format("bold", "");
const ITALIC: Tool = Tool::Format("italic", "");
const UNDERLINE: Tool = Tool::Format("underline", "");
const STRIKE: Tool = Tool::Format("strikeThrough", "");
const H1: Tool = Tool::Format("formatBlock", "h1");
const H2: Tool = Tool::Format("formatBlock", "h2");
const H3: Tool = Tool::Format("formatBlock", "h3");
const BULLETS: Tool = Tool::Format("insertUnorderedList", "");
const NUMBERS: Tool = Tool::Format("insertOrderedList", "");
const QUOTE: Tool = Tool::Format("formatBlock", "blockquote");
const CHECKBOX: Tool = Tool::Insert("<p><input type=\"checkbox\" contenteditable=\"false\" aria-label=\"Đánh dấu việc cần làm\"> <br></p>");
const CODE: Tool = Tool::Insert("<pre><code data-note-caret=\"true\"><br></code></pre><p><br></p>");
const DIVIDER: Tool = Tool::Insert("<hr><p><br></p>");
const TABLE: &str = "<table><thead><tr><th data-note-caret=\"true\"><br></th><th><br></th></tr></thead><tbody><tr><td><br></td><td><br></td></tr><tr><td><br></td><td><br></td></tr></tbody></table><p><br></p>";

const COMMANDS: [(&str, &str, &str, Tool); 14] = [
    ("¶", "Văn bản", "text plain vanban", PARAGRAPH),
    ("H1", "Tiêu đề 1", "h1 # heading tieude1", H1),
    ("H2", "Tiêu đề 2", "h2 ## heading tieude2", H2),
    ("H3", "Tiêu đề 3", "h3 ### heading tieude3", H3),
    ("B", "In đậm", "bold dam", BOLD),
    ("I", "In nghiêng", "italic nghieng", ITALIC),
    ("U", "Gạch chân", "underline gachchan", UNDERLINE),
    (
        "•",
        "Danh sách dấu đầu dòng",
        "bullet list danhsach",
        BULLETS,
    ),
    ("1.", "Danh sách đánh số", "num number danhsachso", NUMBERS),
    (
        "☑",
        "Việc cần làm",
        "todo checkbox checklist viec",
        CHECKBOX,
    ),
    ("❝", "Trích dẫn", "quote trichdan", QUOTE),
    ("▦", "Bảng", "table bang", Tool::Table),
    ("‹›", "Khối mã", "code khoima", CODE),
    ("―", "Đường phân cách", "div divider duongke", DIVIDER),
];

const TOOLBAR: [(&str, &str, Tool); 13] = [
    ("B", "In đậm (Ctrl+B)", BOLD),
    ("I", "In nghiêng (Ctrl+I)", ITALIC),
    ("U", "Gạch chân (Ctrl+U)", UNDERLINE),
    ("S̶", "Gạch ngang", STRIKE),
    ("H1", "Tiêu đề 1", H1),
    ("H2", "Tiêu đề 2", H2),
    ("H3", "Tiêu đề 3", H3),
    ("•", "Danh sách dấu đầu dòng", BULLETS),
    ("1.", "Danh sách đánh số", NUMBERS),
    ("☑", "Việc cần làm", CHECKBOX),
    ("❝", "Trích dẫn", QUOTE),
    ("▦", "Chèn bảng", Tool::Table),
    ("‹›", "Chèn khối mã", CODE),
];

#[derive(Clone, PartialEq)]
struct SlashMenu {
    query: String,
    index: usize,
    left: i32,
    top: i32,
}

fn options(query: &str) -> Vec<(&'static str, &'static str, &'static str, Tool)> {
    let query = query.to_lowercase();
    let mut result: Vec<_> = COMMANDS
        .into_iter()
        .filter(|(_, name, aliases, _)| {
            tr(name).to_lowercase().contains(&query)
                || aliases
                    .split_whitespace()
                    .any(|alias| alias.starts_with(&query))
        })
        .collect();
    // Exact aliases such as "##" and "h2" should win over prefix matches.
    result
        .sort_by_key(|(_, _, aliases, _)| !aliases.split_whitespace().any(|alias| alias == query));
    result
}

fn command(doc: &Document, name: &str, value: &str) {
    if let Some(doc) = doc.dyn_ref::<HtmlDocument>() {
        let _ = doc.exec_command_with_show_ui_and_value(name, false, value);
    }
}

fn selection(editor: &HtmlElement) -> Option<(Selection, Range)> {
    let selected = editor.owner_document()?.get_selection().ok().flatten()?;
    let range = selected.get_range_at(0).ok()?;
    (editor.contains(Some(&range.start_container().ok()?))
        && editor.contains(Some(&range.end_container().ok()?)))
    .then_some((selected, range))
}

fn node_element(node: &Node) -> Option<Element> {
    node.dyn_ref::<Element>()
        .cloned()
        .or_else(|| node.parent_element())
}

fn near_element(editor: &HtmlElement, selector: &str) -> Option<Element> {
    let (_, range) = selection(editor)?;
    let result = node_element(&range.start_container().ok()?)?
        .closest(selector)
        .ok()
        .flatten()?;
    editor.contains(Some(&result)).then_some(result)
}

fn select_range(doc: &Document, range: &Range) {
    if let Ok(Some(sel)) = doc.get_selection() {
        let _ = sel.remove_all_ranges();
        let _ = sel.add_range(range);
    }
}

fn insert_code_text(editor: &HtmlElement, value: &str) {
    let Some((selected, range)) = selection(editor) else {
        return;
    };
    let Some(doc) = editor.owner_document() else {
        return;
    };
    let inserted = doc.create_text_node(value);
    if range.delete_contents().is_ok() && range.insert_node(&inserted).is_ok() {
        let _ = selected.collapse_with_offset(Some(&inserted), value.encode_utf16().count() as u32);
    }
}

fn caret(editor: &HtmlElement, node: &Node, at_start: bool) {
    if let Some(doc) = editor.owner_document() {
        if let Ok(range) = doc.create_range() {
            let _ = range.select_node_contents(node);
            range.collapse_with_to_start(at_start);
            select_range(&doc, &range);
        }
    }
}

fn word_at_caret(editor: &HtmlElement) -> Option<(Node, u32, String)> {
    let (selected, range) = selection(editor)?;
    if !range.collapsed() {
        return None;
    }
    let node = selected.focus_node()?;
    if node.node_type() != Node::TEXT_NODE {
        return None;
    }
    let units: Vec<_> = node.text_content()?.encode_utf16().collect();
    let offset = selected.focus_offset();
    let prefix = String::from_utf16_lossy(units.get(..offset as usize)?);
    Some((node, offset, prefix))
}

fn slash_token(editor: &HtmlElement) -> Option<(Range, String)> {
    if near_element(editor, "pre, code").is_some() {
        return None;
    }
    let (node, offset, prefix) = word_at_caret(editor)?;
    let index = prefix.rfind('/')?;
    let query = &prefix[index + 1..];
    if query.len() > 42
        || query
            .chars()
            .any(|ch| !(ch.is_alphanumeric() || ch == '#' || ch == '-'))
    {
        return None;
    }
    if index > 0 && !prefix[..index].ends_with(char::is_whitespace) {
        return None;
    }
    let range = editor.owner_document()?.create_range().ok()?;
    range
        .set_start(&node, prefix[..index].encode_utf16().count() as u32)
        .ok()?;
    range.set_end(&node, offset).ok()?;
    Some((range, query.to_owned()))
}

#[derive(Clone)]
struct Editor {
    node: NodeRef,
    menu: UseStateHandle<Option<SlashMenu>>,
    table_active: UseStateHandle<bool>,
    is_empty: UseStateHandle<bool>,
    bookmark: Rc<RefCell<Option<Range>>>,
    ignored_query: Rc<RefCell<Option<String>>>,
    saves: NoteSaves,
    id: String,
}

impl Editor {
    fn refresh_selection(&self, show_slash: bool) {
        let Some(editor) = self.node.cast::<HtmlElement>() else {
            return;
        };
        let Some((_, selected)) = selection(&editor) else {
            return;
        };
        self.bookmark.replace(Some(selected.clone_range()));
        self.table_active
            .set(near_element(&editor, "td, th").is_some());
        if !show_slash {
            return;
        }
        let Some((range, query)) = slash_token(&editor) else {
            self.ignored_query.replace(None);
            self.menu.set(None);
            return;
        };
        if self.ignored_query.borrow().as_deref() == Some(&query) {
            return;
        }
        let Some(window) = web_sys::window() else {
            return;
        };
        let width = window
            .inner_width()
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(900.0);
        let height = window
            .inner_height()
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(660.0);
        let rect = range.get_bounding_client_rect();
        let editor_rect = editor.get_bounding_client_rect();
        let left = rect
            .left()
            .max(editor_rect.left())
            .clamp(8.0, (width - 276.0).max(8.0));
        let top = if height - rect.bottom() > 245.0 {
            rect.bottom() + 5.0
        } else {
            (rect.top() - 235.0).max(6.0)
        };
        self.menu.set(Some(SlashMenu {
            query,
            index: 0,
            left: left as i32,
            top: top as i32,
        }));
    }

    fn save(&self) {
        if let Some(value) = self
            .node
            .cast::<HtmlElement>()
            .as_ref()
            .and_then(note_document::snapshot)
        {
            self.is_empty.set(value.is_empty());
            self.saves.update(&self.id, value);
        }
    }

    fn focus(&self, editor: &HtmlElement, doc: &Document) {
        let _ = editor.focus();
        if selection(editor).is_none() {
            if let Some(range) = self.bookmark.borrow().as_ref().filter(|range| {
                range
                    .start_container()
                    .ok()
                    .is_some_and(|node| editor.contains(Some(&node)))
            }) {
                select_range(doc, range);
            } else {
                caret(editor, editor, false);
            }
        }
    }

    fn apply(&self, tool: Tool, remove_slash: bool) {
        let Some(editor) = self.node.cast::<HtmlElement>() else {
            return;
        };
        let Some(doc) = editor.owner_document() else {
            return;
        };
        self.focus(&editor, &doc);
        if remove_slash {
            let Some((range, _)) = slash_token(&editor) else {
                self.menu.set(None);
                return;
            };
            select_range(&doc, &range);
            command(&doc, "delete", "");
        }
        match tool {
            Tool::Format(name, value) => {
                command(&doc, "styleWithCSS", "false");
                command(&doc, name, value);
            }
            Tool::Insert(markup) => command(&doc, "insertHTML", markup),
            Tool::Table if near_element(&editor, "table").is_none() => {
                command(&doc, "insertHTML", TABLE)
            }
            Tool::Table => {}
        }
        if let Ok(Some(mark)) = editor.query_selector("[data-note-caret]") {
            let _ = mark.remove_attribute("data-note-caret");
            caret(&editor, &mark, true);
        }
        if let Ok(inputs) = editor.query_selector_all("input[type=checkbox]") {
            for i in 0..inputs.length() {
                if let Some(input) = inputs
                    .item(i)
                    .and_then(|node| node.dyn_into::<Element>().ok())
                {
                    let _ = input.set_attribute("aria-label", tr("Đánh dấu việc cần làm"));
                }
            }
        }
        self.menu.set(None);
        self.refresh_selection(false);
        self.save();
    }

    fn add_table_space(&self, add_column: bool) -> Option<Element> {
        let editor = self.node.cast::<HtmlElement>()?;
        let doc = editor.owner_document()?;
        self.focus(&editor, &doc);
        let cell = near_element(&editor, "td, th")?;
        let row = cell.closest("tr").ok().flatten()?;
        let table = cell.closest("table").ok().flatten()?;
        let mut created = None;
        if add_column {
            let rows = table.query_selector_all("tr").ok()?;
            for i in 0..rows.length() {
                let Some(current) = rows
                    .item(i)
                    .and_then(|node| node.dyn_into::<Element>().ok())
                else {
                    continue;
                };
                let kind = if current.query_selector("th").ok().flatten().is_some() {
                    "th"
                } else {
                    "td"
                };
                let next = new_cell(&doc, kind)?;
                current.append_child(&next).ok()?;
                if current == row {
                    created = Some(next);
                }
            }
        } else {
            let body = table.query_selector("tbody").ok().flatten().or_else(|| {
                let body = doc.create_element("tbody").ok()?;
                table.append_child(&body).ok()?;
                Some(body)
            })?;
            let next = doc.create_element("tr").ok()?;
            for _ in 0..row.query_selector_all("td, th").ok()?.length() {
                let cell = new_cell(&doc, "td")?;
                next.append_child(&cell).ok()?;
            }
            body.append_child(&next).ok()?;
            created = next.first_element_child();
        }
        if let Some(cell) = &created {
            caret(&editor, cell, true);
        }
        self.refresh_selection(false);
        self.save();
        created
    }

    fn move_cell(&self, reverse: bool) -> bool {
        let Some(editor) = self.node.cast::<HtmlElement>() else {
            return false;
        };
        let Some(cell) = near_element(&editor, "td, th") else {
            return false;
        };
        let Some(cells) = cell
            .closest("table")
            .ok()
            .flatten()
            .and_then(|table| table.query_selector_all("td, th").ok())
        else {
            return false;
        };
        let Some(i) = (0..cells.length()).find(|i| cells.item(*i).as_ref() == Some(cell.as_ref()))
        else {
            return false;
        };
        let next = if reverse {
            i.checked_sub(1)
        } else {
            Some(i + 1)
        };
        if let Some(node) = next.and_then(|offset| cells.item(offset)) {
            caret(&editor, &node, true);
            self.refresh_selection(false);
            return true;
        }
        !reverse && self.add_table_space(false).is_some()
    }

    fn markdown_space(&self) -> bool {
        let Some(editor) = self.node.cast::<HtmlElement>() else {
            return false;
        };
        if near_element(&editor, "pre, code, td, th").is_some() {
            return false;
        }
        let Some((node, offset, prefix)) = word_at_caret(&editor) else {
            return false;
        };
        let tool = match prefix.as_str() {
            "#" => H1,
            "##" => H2,
            "###" => H3,
            "-" | "*" => BULLETS,
            "1." => NUMBERS,
            "[]" | "[ ]" => CHECKBOX,
            ">" => QUOTE,
            "---" => DIVIDER,
            _ => return false,
        };
        let Some(doc) = editor.owner_document() else {
            return false;
        };
        let Ok(range) = doc.create_range() else {
            return false;
        };
        if range.set_start(&node, 0).is_err() || range.set_end(&node, offset).is_err() {
            return false;
        }
        select_range(&doc, &range);
        command(&doc, "delete", "");
        self.apply(tool, false);
        true
    }

    fn keyboard(&self, event: KeyboardEvent) {
        if event.is_composing() {
            return;
        }
        let key = event.key();
        if let Some(menu) = self.menu.as_ref() {
            let items = options(&menu.query);
            match key.as_str() {
                "ArrowDown" | "ArrowUp" if !items.is_empty() => {
                    event.prevent_default();
                    let mut next = menu.clone();
                    next.index = if key == "ArrowDown" {
                        (next.index + 1) % items.len()
                    } else {
                        (next.index + items.len() - 1) % items.len()
                    };
                    self.menu.set(Some(next));
                    return;
                }
                "Enter" if !items.is_empty() => {
                    event.prevent_default();
                    self.apply(items[menu.index.min(items.len() - 1)].3, true);
                    return;
                }
                "Escape" => {
                    event.prevent_default();
                    self.ignored_query.replace(Some(menu.query.clone()));
                    self.menu.set(None);
                    return;
                }
                _ => {}
            }
        }
        let control = event.ctrl_key() || event.meta_key();
        if control && !event.alt_key() {
            match key.to_ascii_lowercase().as_str() {
                "s" => {
                    event.prevent_default();
                    self.saves.flush(&self.id);
                    return;
                }
                "b" | "i" | "u" => {
                    event.prevent_default();
                    self.apply(
                        match key.to_ascii_lowercase().as_str() {
                            "b" => BOLD,
                            "i" => ITALIC,
                            _ => UNDERLINE,
                        },
                        false,
                    );
                    return;
                }
                _ => {}
            }
        }
        if key == " " && !control && !event.alt_key() && self.markdown_space() {
            event.prevent_default();
        }
        if key == "Tab" && !control && !event.alt_key() && self.move_cell(event.shift_key()) {
            event.prevent_default();
        }
        if key == "Enter" {
            if let Some(editor) = self.node.cast::<HtmlElement>() {
                if let Some(pre) = near_element(&editor, "pre") {
                    if let Some(doc) = editor.owner_document() {
                        event.prevent_default();
                        if control {
                            if let (Ok(paragraph), Some(parent)) =
                                (doc.create_element("p"), pre.parent_node())
                            {
                                paragraph.set_inner_html("<br>");
                                let _ =
                                    parent.insert_before(&paragraph, pre.next_sibling().as_ref());
                                caret(&editor, &paragraph, true);
                            }
                        } else {
                            insert_code_text(&editor, "\n");
                        }
                        self.save();
                    }
                }
            }
        }
    }
}

fn new_cell(doc: &Document, kind: &str) -> Option<Element> {
    let cell = doc.create_element(kind).ok()?;
    cell.set_inner_html("<br>");
    Some(cell)
}

#[derive(Properties, PartialEq)]
pub struct NoteProps {
    pub id: String,
    pub note: String,
    pub saves: NoteSaves,
}

#[function_component(InlineNote)]
pub fn inline_note(props: &NoteProps) -> Html {
    let language = use_context::<Language>().unwrap_or_default();
    let node = use_node_ref();
    let popup = use_node_ref();
    let menu = use_state(|| None::<SlashMenu>);
    let table_active = use_state_eq(|| false);
    let status = use_state_eq(SaveStatus::default);
    let is_empty = use_state_eq(|| props.note.is_empty());
    let initialized = use_mut_ref(|| false);
    let bookmark = use_mut_ref(|| None::<Range>);
    let ignored_query = use_mut_ref(|| None::<String>);

    {
        let (node, saves, initialized, is_empty) = (
            node.clone(),
            props.saves.clone(),
            initialized.clone(),
            is_empty.clone(),
        );
        use_effect_with(
            (props.id.clone(), props.note.clone()),
            move |(id, stored)| {
                if let Some(element) = node.cast::<HtmlElement>() {
                    let draft = saves.value(id);
                    if !*initialized.borrow() || draft.is_none() {
                        note_document::load(&element, &draft.unwrap_or_else(|| stored.clone()));
                        is_empty.set(
                            note_document::snapshot(&element).is_none_or(|note| note.is_empty()),
                        );
                        *initialized.borrow_mut() = true;
                    }
                }
            },
        );
    }
    {
        let (id, saves, status) = (props.id.clone(), props.saves.clone(), status.clone());
        use_effect_with(id.clone(), move |_| {
            saves.subscribe(&id, Callback::from(move |next| status.set(next)));
            move || {
                saves.unsubscribe(&id);
                saves.flush(&id);
            }
        });
    }
    {
        let popup = popup.clone();
        use_effect_with((*menu).clone(), move |menu| {
            if let (Some(menu), Some(element)) = (menu, popup.cast::<HtmlElement>()) {
                let _ = element
                    .style()
                    .set_property("left", &format!("{}px", menu.left));
                let _ = element
                    .style()
                    .set_property("top", &format!("{}px", menu.top));
                if let Ok(Some(option)) = element.query_selector("[aria-selected=true]") {
                    if let Ok(option) = option.dyn_into::<HtmlElement>() {
                        let y = option.offset_top();
                        let bottom = y + option.offset_height();
                        if y < element.scroll_top() {
                            element.set_scroll_top(y);
                        }
                        if bottom > element.scroll_top() + element.client_height() {
                            element.set_scroll_top(bottom - element.client_height());
                        }
                    }
                }
            }
        });
    }

    {
        let node = node.clone();
        use_effect_with(language, move |_| {
            if let Some(editor) = node.cast::<HtmlElement>() {
                if let Ok(inputs) = editor.query_selector_all("input[type=checkbox]") {
                    for i in 0..inputs.length() {
                        if let Some(input) = inputs
                            .item(i)
                            .and_then(|node| node.dyn_into::<Element>().ok())
                        {
                            let _ = input.set_attribute("aria-label", tr("Đánh dấu việc cần làm"));
                        }
                    }
                }
            }
        });
    }
    let editor = Editor {
        node: node.clone(),
        menu: menu.clone(),
        table_active: table_active.clone(),
        is_empty: is_empty.clone(),
        bookmark,
        ignored_query,
        saves: props.saves.clone(),
        id: props.id.clone(),
    };
    {
        let editor = editor.clone();
        use_effect_with(props.id.clone(), move |_| {
            let listener = editor.node.cast::<HtmlElement>().map(|node| {
                gloo_events::EventListener::new(&node, "compositionend", move |_| editor.save())
            });
            move || drop(listener)
        });
    }
    let save_on_input = {
        let editor = editor.clone();
        Callback::from(move |event: InputEvent| {
            if !event.is_composing() {
                editor.refresh_selection(true);
                editor.save();
            }
        })
    };
    let paste = {
        let editor = editor.clone();
        Callback::from(move |event: web_sys::Event| {
            event.prevent_default();
            if let Some(text) = event
                .dyn_ref::<web_sys::ClipboardEvent>()
                .and_then(|clipboard| clipboard.clipboard_data())
                .and_then(|data| data.get_data("text/plain").ok())
            {
                if let Some(document) = editor
                    .node
                    .cast::<HtmlElement>()
                    .and_then(|node| node.owner_document())
                {
                    command(&document, "insertText", &text);
                    editor.save();
                }
            }
        })
    };
    let click = {
        let editor = editor.clone();
        move |_| {
            editor.menu.set(None);
            editor.refresh_selection(false);
        }
    };
    let retry = {
        let (saves, id) = (props.saves.clone(), props.id.clone());
        move |_| saves.flush(&id)
    };
    let tools = TOOLBAR.into_iter().map(|(label, title, tool)| {
        let editor = editor.clone();
        html! {<button type="button" class="icon-button" title={tr(title)} aria-label={tr(title)}
        onmousedown={|event: MouseEvent| event.prevent_default()}
        onclick={move |_| editor.apply(tool, false)}>{label}</button>}
    });

    html! {
        <section class="inline-note" aria-label={tr("Ghi chú mục từ")}>
            <div class="section-heading">
                <h2>{tr("Ghi chú")}</h2>
                <span class="note-status" role="status">{match &*status {
                    SaveStatus::Idle | SaveStatus::Failed(_) => "",
                    SaveStatus::Saving => tr("Đang lưu…"),
                    SaveStatus::Saved => tr("Đã lưu"),
                }}</span>
            </div>
                <div class="note-tools" role="group" aria-label={tr("Định dạng ghi chú")}>{for tools}</div>
                if *table_active {
                    <div class="note-table-tools" role="group" aria-label={tr("Công cụ bảng")}>
                        <button type="button" class="table-link" onmousedown={|event: MouseEvent| event.prevent_default()}
                            onclick={{let editor = editor.clone(); move |_| { editor.add_table_space(false); }}}>{tr("+ Hàng")}</button>
                        <button type="button" class="table-link" onmousedown={|event: MouseEvent| event.prevent_default()}
                            onclick={{let editor = editor.clone(); move |_| { editor.add_table_space(true); }}}>{tr("+ Cột")}</button>
                    </div>
                }
                <div ref={node} class={classes!("note-content", "note-surface", (*is_empty).then_some("empty-note"))} contenteditable="true" role="textbox"
                    aria-label={tr("Nội dung ghi chú")} data-placeholder={tr("Viết ghi chú hoặc gõ / để chèn khối…")} aria-multiline="true" aria-describedby="note-help"
                    oninput={save_on_input} onclick={click} onpaste={paste}
                    onchange={{let editor = editor.clone(); move |_| editor.save()}}
                    ondragover={|event: DragEvent| event.prevent_default()}
                    ondrop={|event: DragEvent| event.prevent_default()}
                    onkeydown={{let editor = editor.clone(); move |event| editor.keyboard(event)}}
                    onkeyup={{let editor = editor.clone(); move |event: KeyboardEvent| {
                        if event.key().starts_with("Arrow") { editor.refresh_selection(false); }
                    }}}
                    onblur={{let editor = editor.clone(); move |_| { editor.menu.set(None); editor.saves.flush(&editor.id); }}} />
            <p id="note-help" class="hint note-help">{tr("Gõ / để chèn khối · Ctrl+Enter để rời khối mã")}</p>
            if let SaveStatus::Failed(error) = &*status {
                <div class="form-error" role="alert">{error.clone()}{" "}<button class="table-link" onclick={retry}>{tr("Thử lưu lại")}</button></div>
            }
            if let Some(current) = menu.as_ref() {
                <div ref={popup} class="slash-menu" role="listbox" aria-label={tr("Lệnh chèn khối")}>
                    {for options(&current.query).into_iter().enumerate().map(|(index, (symbol, label, aliases, tool))| {
                        let editor = editor.clone();
                        html! {<button type="button" role="option" aria-selected={(index == current.index).to_string()}
                            tabindex="-1" onmousedown={|event: MouseEvent| event.prevent_default()} onclick={move |_| editor.apply(tool, true)}>
                            <span class="slash-icon">{symbol}</span><strong>{tr(label)}</strong>
                            <small>{format!("/{}", aliases.split_whitespace().next().unwrap_or_default())}</small>
                        </button>}
                    })}
                    if options(&current.query).is_empty() { <p class="hint">{tr("Không có lệnh phù hợp.")}</p> }
                </div>
            }
        </section>
    }
}
