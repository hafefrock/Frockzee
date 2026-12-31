//! Tree builder HTML dengan insertion mode dasar.
//!
//! Cakupan ini mulai mengikuti alur HTML Living Standard untuk elemen dokumen
//! implisit dan pemisahan konten head/body. Algoritma lengkap, foster parenting,
//! template, tabel, SVG/MathML, dan pemulihan parse error lanjutan belum didukung.

use crate::dom::{Document, NodeId, NodeKind};
use crate::html::tokenizer::{Token, Tokenizer};
use std::collections::VecDeque;

pub fn parse_html(input: &str) -> Document {
    build_dom(Tokenizer::new(input).tokenize())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InsertionMode {
    BeforeHtml,
    BeforeHead,
    InHead,
    AfterHead,
    InBody,
}

pub fn build_dom(tokens: Vec<Token>) -> Document {
    let mut document = Document::new();
    let root = document.root();
    let mut html = None;
    let mut head = None;
    let mut body = None;
    let mut open_elements = Vec::new();
    let mut mode = InsertionMode::BeforeHtml;
    let mut pending = VecDeque::from(tokens);

    while let Some(token) = pending.pop_front() {
        let mut reprocess = false;

        match mode {
            InsertionMode::BeforeHtml => match token.clone() {
                Token::Doctype { name } => {
                    if html.is_none() {
                        document.append_child(root, NodeKind::Doctype { name });
                    }
                }
                Token::Comment(value) => {
                    document.append_child(root, NodeKind::Comment(value));
                }
                Token::Text(value) if value.trim().is_empty() => {}
                Token::StartTag {
                    name, attributes, ..
                } if name == "html" => {
                    let id = document.append_child(root, NodeKind::Element { name, attributes });
                    html = Some(id);
                    open_elements.push(id);
                    mode = InsertionMode::BeforeHead;
                }
                _ => {
                    ensure_html(&mut document, &mut html, &mut open_elements, root);
                    mode = InsertionMode::BeforeHead;
                    reprocess = true;
                }
            },
            InsertionMode::BeforeHead => match token.clone() {
                Token::Text(value) if value.trim().is_empty() => {
                    document.append_text(html.expect("html tersedia"), value);
                }
                Token::Comment(value) => {
                    document.append_child(html.expect("html tersedia"), NodeKind::Comment(value));
                }
                Token::StartTag {
                    name, attributes, ..
                } if name == "head" => {
                    let id = document.append_child(
                        html.expect("html tersedia"),
                        NodeKind::Element { name, attributes },
                    );
                    head = Some(id);
                    open_elements.push(id);
                    mode = InsertionMode::InHead;
                }
                _ => {
                    ensure_head(&mut document, &mut head, &mut open_elements, html);
                    mode = InsertionMode::InHead;
                    reprocess = true;
                }
            },
            InsertionMode::InHead => match token.clone() {
                // Teks di dalam <title>, <style>, atau <script> tetap milik elemen itu.
                Token::Text(value)
                    if value.trim().is_empty() || open_elements.last() != head.as_ref() =>
                {
                    let parent = *open_elements.last().expect("head berada di stack");
                    document.append_text(parent, value);
                }
                Token::Comment(value) => {
                    let parent = *open_elements.last().expect("head berada di stack");
                    document.append_child(parent, NodeKind::Comment(value));
                }
                Token::StartTag {
                    name, attributes, ..
                } if matches!(
                    name.as_str(),
                    "base" | "basefont" | "bgsound" | "link" | "meta"
                ) =>
                {
                    let parent = *open_elements.last().expect("head berada di stack");
                    document.append_child(parent, NodeKind::Element { name, attributes });
                }
                Token::StartTag {
                    name,
                    attributes,
                    self_closing,
                } if matches!(name.as_str(), "title" | "style" | "script" | "noscript") => {
                    let parent = *open_elements.last().expect("head berada di stack");
                    let id = document.append_child(parent, NodeKind::Element { name, attributes });
                    if !self_closing {
                        open_elements.push(id);
                    }
                }
                Token::EndTag { name } if name == "head" => {
                    if open_elements.last() == head.as_ref() {
                        open_elements.pop();
                    }
                    mode = InsertionMode::AfterHead;
                }
                Token::EndTag { name } if matches!(name.as_str(), "body" | "html" | "br") => {
                    if open_elements.last() == head.as_ref() {
                        open_elements.pop();
                    }
                    mode = InsertionMode::AfterHead;
                    reprocess = true;
                }
                Token::EndTag { name }
                    if matches!(name.as_str(), "title" | "style" | "script" | "noscript") =>
                {
                    pop_open_element(&document, &mut open_elements, &name);
                }
                _ => {
                    if open_elements.last() == head.as_ref() {
                        open_elements.pop();
                    }
                    mode = InsertionMode::AfterHead;
                    reprocess = true;
                }
            },
            InsertionMode::AfterHead => match token.clone() {
                Token::Text(value) if value.trim().is_empty() => {
                    document.append_text(html.expect("html tersedia"), value);
                }
                Token::Comment(value) => {
                    document.append_child(html.expect("html tersedia"), NodeKind::Comment(value));
                }
                Token::StartTag {
                    name, attributes, ..
                } if name == "body" => {
                    let id = document.append_child(
                        html.expect("html tersedia"),
                        NodeKind::Element { name, attributes },
                    );
                    body = Some(id);
                    open_elements.clear();
                    open_elements.push(html.expect("html tersedia"));
                    open_elements.push(id);
                    mode = InsertionMode::InBody;
                }
                _ => {
                    ensure_body(&mut document, &mut body, &mut open_elements, html);
                    mode = InsertionMode::InBody;
                    reprocess = true;
                }
            },
            InsertionMode::InBody => match token.clone() {
                Token::Doctype { .. } => {}
                Token::Comment(value) => {
                    let current = *open_elements.last().expect("body berada di stack");
                    document.append_child(current, NodeKind::Comment(value));
                }
                Token::Text(value) => {
                    let current = *open_elements.last().expect("body berada di stack");
                    document.append_text(current, value);
                }
                Token::StartTag {
                    name,
                    attributes,
                    self_closing,
                } => {
                    if !matches!(name.as_str(), "html" | "head" | "body") {
                        if name == "p" {
                            pop_open_element(&document, &mut open_elements, "p");
                        }
                        let current = *open_elements.last().expect("body berada di stack");
                        let id = document.append_child(
                            current,
                            NodeKind::Element {
                                name: name.clone(),
                                attributes,
                            },
                        );
                        if !self_closing && !is_void_element(&name) {
                            open_elements.push(id);
                        }
                    }
                }
                Token::EndTag { name } => {
                    if name == "body" || name == "html" {
                        open_elements.truncate(2);
                    } else {
                        pop_open_element(&document, &mut open_elements, &name);
                    }
                }
            },
        }

        if reprocess {
            pending.push_front(token);
        }
    }

    if html.is_none() {
        ensure_html(&mut document, &mut html, &mut open_elements, root);
    }
    if head.is_none() {
        ensure_head(&mut document, &mut head, &mut open_elements, html);
    }
    if body.is_none() {
        ensure_body(&mut document, &mut body, &mut open_elements, html);
    }

    document
}

fn ensure_html(
    document: &mut Document,
    html: &mut Option<NodeId>,
    open_elements: &mut Vec<NodeId>,
    root: NodeId,
) {
    if html.is_none() {
        let id = document.append_child(
            root,
            NodeKind::Element {
                name: "html".into(),
                attributes: Default::default(),
            },
        );
        *html = Some(id);
        open_elements.clear();
        open_elements.push(id);
    }
}

fn ensure_head(
    document: &mut Document,
    head: &mut Option<NodeId>,
    open_elements: &mut Vec<NodeId>,
    html: Option<NodeId>,
) {
    if head.is_none() {
        let id = document.append_child(
            html.expect("html harus tersedia"),
            NodeKind::Element {
                name: "head".into(),
                attributes: Default::default(),
            },
        );
        *head = Some(id);
        open_elements.truncate(1);
        open_elements.push(id);
    }
}

fn ensure_body(
    document: &mut Document,
    body: &mut Option<NodeId>,
    open_elements: &mut Vec<NodeId>,
    html: Option<NodeId>,
) {
    if body.is_none() {
        let html_id = html.expect("html harus tersedia");
        let id = document.append_child(
            html_id,
            NodeKind::Element {
                name: "body".into(),
                attributes: Default::default(),
            },
        );
        *body = Some(id);
        open_elements.clear();
        open_elements.push(html_id);
        open_elements.push(id);
    }
}

fn pop_open_element(document: &Document, open_elements: &mut Vec<NodeId>, name: &str) {
    if let Some(position) = open_elements.iter().rposition(|id| {
        matches!(
            document.node(*id).map(|node| &node.kind),
            Some(NodeKind::Element { name: open_name, .. }) if open_name == name
        )
    }) {
        if position > 1 {
            open_elements.truncate(position);
        }
    }
}

fn is_void_element(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element_name(document: &Document, id: NodeId) -> Option<&str> {
        match &document.node(id)?.kind {
            NodeKind::Element { name, .. } => Some(name),
            _ => None,
        }
    }

    use crate::dom::NodeId;

    fn document_sections(document: &Document) -> (NodeId, NodeId, NodeId) {
        let html = document
            .node(document.root())
            .unwrap()
            .children
            .iter()
            .copied()
            .find(|id| element_name(document, *id) == Some("html"))
            .unwrap();
        let children = &document.node(html).unwrap().children;
        let head = children
            .iter()
            .copied()
            .find(|id| element_name(document, *id) == Some("head"))
            .unwrap();
        let body = children
            .iter()
            .copied()
            .find(|id| element_name(document, *id) == Some("body"))
            .unwrap();
        (html, head, body)
    }

    #[test]
    fn inserts_document_elements_implicitly() {
        let document = parse_html("<main><p>Halo</p></main>");
        let (_, _, body) = document_sections(&document);
        let main = document.node(body).unwrap().children[0];
        let paragraph = document.node(main).unwrap().children[0];

        assert_eq!(element_name(&document, main), Some("main"));
        assert_eq!(element_name(&document, paragraph), Some("p"));
        assert_eq!(document.node(paragraph).unwrap().children.len(), 1);
    }

    #[test]
    fn stores_attributes_and_text() {
        let document = parse_html("<p class='intro'>Halo dunia</p>");
        let (_, _, body) = document_sections(&document);
        let paragraph = document.node(body).unwrap().children[0];
        let node = document.node(paragraph).unwrap();

        assert!(matches!(
            &node.kind,
            NodeKind::Element { attributes, .. }
                if attributes.get("class").map(String::as_str) == Some("intro")
        ));
        assert_eq!(
            document.node(node.children[0]).unwrap().kind,
            NodeKind::Text("Halo dunia".into())
        );
    }

    #[test]
    fn void_element_does_not_capture_following_text() {
        let document = parse_html("<p>A<br>B</p>");
        let (_, _, body) = document_sections(&document);
        let paragraph = document.node(body).unwrap().children[0];
        let children = &document.node(paragraph).unwrap().children;

        assert_eq!(children.len(), 3);
        assert_eq!(element_name(&document, children[1]), Some("br"));
        assert_eq!(
            document.node(children[2]).unwrap().kind,
            NodeKind::Text("B".into())
        );
    }

    #[test]
    fn closing_tag_returns_to_parent() {
        let document = parse_html("<div><span>A</span><b>B</b></div>");
        let (_, _, body) = document_sections(&document);
        let div = document.node(body).unwrap().children[0];
        let children = &document.node(div).unwrap().children;

        assert_eq!(element_name(&document, children[0]), Some("span"));
        assert_eq!(element_name(&document, children[1]), Some("b"));
    }

    #[test]
    fn preserves_doctype_and_comments() {
        let document = parse_html("<!doctype html><!--catatan--><p>x</p>");
        let children = &document.node(document.root()).unwrap().children;

        assert_eq!(children.len(), 3);
        assert_eq!(
            document.node(children[0]).unwrap().kind,
            NodeKind::Doctype {
                name: "html".into()
            }
        );
        assert_eq!(
            document.node(children[1]).unwrap().kind,
            NodeKind::Comment("catatan".into())
        );
        assert_eq!(element_name(&document, children[2]), Some("html"));
    }

    #[test]
    fn keeps_title_text_inside_title() {
        let document = parse_html("<title>A &amp; B</title><p>Isi</p>");
        let (_, head, body) = document_sections(&document);
        let title = document.node(head).unwrap().children[0];
        let text = document.node(title).unwrap().children[0];

        assert_eq!(
            document.node(text).unwrap().kind,
            NodeKind::Text("A & B".into())
        );
        assert_eq!(document.node(body).unwrap().children.len(), 1);
    }

    #[test]
    fn places_head_content_inside_head() {
        let document = parse_html("<title>Judul</title><p>Isi</p>");
        let (_, head, body) = document_sections(&document);

        assert_eq!(
            element_name(&document, document.node(head).unwrap().children[0]),
            Some("title")
        );
        assert_eq!(
            element_name(&document, document.node(body).unwrap().children[0]),
            Some("p")
        );
    }
}
