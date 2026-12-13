use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, Node, Range};

use crate::note_document::COLLAPSED;
const HIDDEN: &str = "data-note-fold-hidden";

#[derive(Clone, PartialEq)]
pub struct Control {
    pub index: usize,
    pub heading: Element,
    pub title: String,
    pub collapsed: bool,
    pub top: f64,
}

pub fn level(element: &Element) -> Option<u8> {
    match element.local_name().as_str() {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        _ => None,
    }
}

// Browsers can wrap editor blocks in divs. Keep tables, lists and quotes as whole blocks.
fn blocks(parent: &Node, output: &mut Vec<Node>) {
    let mut child = parent.first_child();
    while let Some(node) = child {
        child = node.next_sibling();
        if let Some(element) = node.dyn_ref::<Element>() {
            if element.local_name() == "div" {
                blocks(&node, output);
            } else {
                output.push(node);
            }
        } else if node.node_type() == Node::TEXT_NODE
            && node
                .node_value()
                .is_some_and(|text| !text.trim().is_empty())
        {
            output.push(node);
        }
    }
}

fn outline(editor: &HtmlElement) -> Vec<Node> {
    let mut result = Vec::new();
    blocks(editor, &mut result);
    result
}

fn set_hidden(node: &Node, hidden: bool) {
    if let Some(element) = node.dyn_ref::<Element>() {
        if hidden != element.has_attribute(HIDDEN) {
            if hidden {
                let _ = element.set_attribute(HIDDEN, "");
            } else {
                let _ = element.remove_attribute(HIDDEN);
            }
        }
    } else if hidden {
        // A contenteditable can contain bare text between headings.
        if let (Some(doc), Some(parent)) = (node.owner_document(), node.parent_node()) {
            if let Ok(wrapper) = doc.create_element("span") {
                let _ = wrapper.set_attribute(HIDDEN, "");
                if parent.insert_before(&wrapper, Some(node)).is_ok() {
                    let _ = wrapper.append_child(node);
                }
            }
        }
    }
}

pub fn refresh(editor: &HtmlElement) {
    let mut boundary = None;
    for node in outline(editor) {
        if let Some((heading, current)) = node
            .dyn_ref::<Element>()
            .and_then(|heading| level(heading).map(|level| (heading, level)))
        {
            if boundary.is_some_and(|parent| current <= parent) {
                boundary = None;
            }
            let hidden = boundary.is_some();
            set_hidden(&node, hidden);
            if !hidden && heading.has_attribute(COLLAPSED) {
                boundary = Some(current);
            }
        } else {
            set_hidden(&node, boundary.is_some());
        }
    }
}

pub fn controls(editor: &HtmlElement) -> Vec<Control> {
    let nodes = outline(editor);
    let top = editor.get_bounding_client_rect().top();
    nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| {
            let heading = node.dyn_ref::<Element>()?;
            let current = level(heading)?;
            if heading.has_attribute(HIDDEN) {
                return None;
            }
            let next = nodes.get(index + 1)?;
            if next
                .dyn_ref::<Element>()
                .and_then(level)
                .is_some_and(|next| next <= current)
            {
                return None;
            }
            Some(Control {
                index,
                heading: heading.clone(),
                title: heading.text_content().unwrap_or_default().trim().to_owned(),
                collapsed: heading.has_attribute(COLLAPSED),
                top: heading.get_bounding_client_rect().top() - top,
            })
        })
        .collect()
}

pub fn intersects_hidden(editor: &HtmlElement, range: &Range) -> bool {
    editor
        .query_selector_all("[data-note-fold-hidden]")
        .ok()
        .is_some_and(|hidden| {
            (0..hidden.length())
                .filter_map(|i| hidden.item(i))
                .any(|node| range.intersects_node(&node).unwrap_or(false))
        })
}

pub fn open_intersected(editor: &HtmlElement, range: &Range) {
    let mut owner: Option<Element> = None;
    for node in outline(editor) {
        let element = node.dyn_ref::<Element>();
        if element.is_some_and(|block| block.has_attribute(HIDDEN)) {
            if range.intersects_node(&node).unwrap_or(false) {
                if let Some(heading) = owner.take() {
                    let _ = heading.remove_attribute(COLLAPSED);
                }
            }
        } else if let Some(heading) =
            element.filter(|block| level(block).is_some() && block.has_attribute(COLLAPSED))
        {
            owner = Some(heading.clone());
        } else {
            owner = None;
        }
    }
}
