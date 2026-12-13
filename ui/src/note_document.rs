use crate::i18n::tr;
use pulldown_cmark::{html, Event, Options, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use web_sys::{Document, Element, HtmlElement, HtmlInputElement, HtmlTemplateElement, Node};

pub(crate) const COLLAPSED: &str = "data-note-collapsed";

const RICH_PREFIX: &str = "#!mtdic-rich-note/1\n";

#[derive(Deserialize, Serialize)]
struct RichNote {
    html: String,
    text: String,
}

fn markdown(value: &str) -> String {
    let events = Parser::new_ext(
        value,
        Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES,
    )
    .filter_map(|event| match event {
        Event::Html(raw) | Event::InlineHtml(raw) => Some(Event::Text(raw)),
        Event::SoftBreak => Some(Event::HardBreak),
        Event::Start(Tag::Link { .. } | Tag::Image { .. })
        | Event::End(TagEnd::Link | TagEnd::Image) => None,
        other => Some(other),
    });
    let mut result = String::new();
    html::push_html(&mut result, events);
    result
}

// Rebuild a small set of elements from inert markup or from the editor. Imported notes
// never supply attributes, URLs or event handlers to the live document.
fn copy_safe(doc: &Document, from: &Node, to: &Node, depth: u8) {
    if from.node_type() == Node::TEXT_NODE || depth == 64 {
        if let Some(value) = from.text_content() {
            let _ = to.append_child(&doc.create_text_node(&value));
        }
        return;
    }
    let Some(element) = from.dyn_ref::<Element>() else {
        copy_children(doc, from, to, depth);
        return;
    };
    let tag = element.local_name();
    let safe_tag = match tag.as_str() {
        "script" | "style" | "iframe" | "svg" | "math" | "object" | "template" => return,
        "b" => "strong",
        "i" => "em",
        "strike" | "del" => "s",
        "span" => {
            let style = element
                .get_attribute("style")
                .unwrap_or_default()
                .to_ascii_lowercase();
            if style.contains("underline") {
                "u"
            } else if style.contains("line-through") {
                "s"
            } else if style.contains("font-weight")
                && (style.contains("bold") || style.contains("700"))
            {
                "strong"
            } else if style.contains("font-style") && style.contains("italic") {
                "em"
            } else {
                copy_children(doc, from, to, depth);
                return;
            }
        }
        "p" | "div" | "br" | "hr" | "h1" | "h2" | "h3" | "strong" | "em" | "s" | "u" | "pre"
        | "code" | "blockquote" | "ul" | "ol" | "li" | "table" | "thead" | "tbody" | "tfoot"
        | "tr" | "th" | "td" | "input" => tag.as_str(),
        _ => {
            copy_children(doc, from, to, depth);
            return;
        }
    };
    let Ok(output) = doc.create_element(safe_tag) else {
        return;
    };
    if safe_tag == "input" {
        let Some(input) = from
            .dyn_ref::<HtmlInputElement>()
            .filter(|input| input.type_() == "checkbox")
        else {
            return;
        };
        let _ = output.set_attribute("type", "checkbox");
        let _ = output.set_attribute("contenteditable", "false");
        let _ = output.set_attribute("aria-label", tr("Đánh dấu việc cần làm"));
        if input.checked() {
            let _ = output.set_attribute("checked", "");
        }
    }
    if matches!(safe_tag, "h1" | "h2" | "h3") && element.has_attribute(COLLAPSED) {
        let _ = output.set_attribute(COLLAPSED, "");
    }
    if safe_tag == "ol" {
        if let Some(start) = element
            .get_attribute("start")
            .filter(|start| start.parse::<i32>().is_ok())
        {
            let _ = output.set_attribute("start", &start);
        }
    }
    copy_children(doc, from, &output, depth);
    let _ = to.append_child(&output);
}

fn copy_children(doc: &Document, from: &Node, to: &Node, depth: u8) {
    let mut child = from.first_child();
    while let Some(current) = child {
        child = current.next_sibling();
        copy_safe(doc, &current, to, depth + 1);
    }
}

pub fn load(editor: &HtmlElement, value: &str) {
    let Some(doc) = editor.owner_document() else {
        return;
    };
    let Ok(template) = doc.create_element("template") else {
        return;
    };
    let Ok(template) = template.dyn_into::<HtmlTemplateElement>() else {
        return;
    };
    let markup = value
        .strip_prefix(RICH_PREFIX)
        .and_then(|rest| serde_json::from_str::<RichNote>(rest).ok())
        .map_or_else(|| markdown(value), |note| note.html);
    template.set_inner_html(&markup);
    editor.set_text_content(None);
    copy_children(&doc, &template.content(), editor, 0);
    if editor.first_child().is_none() {
        editor.set_inner_html("<p><br></p>");
    }
}

pub fn snapshot(editor: &HtmlElement) -> Option<String> {
    let doc = editor.owner_document()?;
    let holder = doc.create_element("div").ok()?;
    copy_children(&doc, editor, &holder, 0);
    // Search and export include the whole note while sections are folded in the editor.
    let _ = editor.set_attribute("data-note-show-folds", "");
    let text = editor.inner_text().replace('\u{200b}', "");
    let _ = editor.remove_attribute("data-note-show-folds");
    if text.trim().is_empty()
        && holder
            .query_selector("table, pre, input, hr")
            .ok()
            .flatten()
            .is_none()
    {
        return Some(String::new());
    }
    let note = RichNote {
        html: holder.inner_html(),
        text,
    };
    serde_json::to_string(&note)
        .ok()
        .map(|value| format!("{RICH_PREFIX}{value}"))
}
