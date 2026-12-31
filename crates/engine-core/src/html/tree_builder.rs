//! Tree builder HTML tahap awal yang mengubah token menjadi DOM.

use crate::dom::{Document, NodeId, NodeKind};
use crate::html::tokenizer::{Token, Tokenizer};

/// Membuat DOM dari sumber HTML menggunakan tokenizer yang tersedia.
pub fn parse_html(input: &str) -> Document {
    build_dom(Tokenizer::new(input).tokenize())
}

/// Membentuk pohon node dari daftar token HTML.
pub fn build_dom(tokens: Vec<Token>) -> Document {
    let mut document = Document::new();
    let mut open_elements = vec![document.root()];

    for token in tokens {
        let current = *open_elements.last().expect("stack selalu memiliki root");

        match token {
            Token::Doctype { name } => {
                document.append_child(current, NodeKind::Doctype { name });
            }
            Token::StartTag {
                name,
                attributes,
                self_closing,
            } => {
                let element = document.append_child(
                    current,
                    NodeKind::Element {
                        name: name.clone(),
                        attributes,
                    },
                );

                if !self_closing && !is_void_element(&name) {
                    open_elements.push(element);
                }
            }
            Token::EndTag { name } => {
                if let Some(position) = open_elements.iter().rposition(|id| {
                    matches!(
                        &document.node(*id).map(|node| &node.kind),
                        Some(NodeKind::Element { name: open_name, .. }) if open_name == &name
                    )
                }) {
                    // Tutup elemen target beserta elemen terbuka di atasnya.
                    if position > 0 {
                        open_elements.truncate(position);
                    }
                }
            }
            Token::Comment(value) => {
                document.append_child(current, NodeKind::Comment(value));
            }
            Token::Text(value) => document.append_text(current, value),
        }
    }

    document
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
    use crate::dom::NodeKind;

    fn element_name(document: &Document, id: NodeId) -> Option<&str> {
        match &document.node(id)?.kind {
            NodeKind::Element { name, .. } => Some(name),
            _ => None,
        }
    }

    #[test]
    fn builds_nested_element_tree() {
        let document = parse_html("<main><p>Halo</p></main>");
        let main = document.node(document.root()).unwrap().children[0];
        let paragraph = document.node(main).unwrap().children[0];

        assert_eq!(element_name(&document, main), Some("main"));
        assert_eq!(element_name(&document, paragraph), Some("p"));
        assert_eq!(document.node(paragraph).unwrap().children.len(), 1);
    }

    #[test]
    fn stores_attributes_and_text() {
        let document = parse_html("<p class='intro'>Halo dunia</p>");
        let paragraph = document.node(document.root()).unwrap().children[0];
        let node = document.node(paragraph).unwrap();

        assert!(matches!(
            &node.kind,
            NodeKind::Element { attributes, .. }
                if attributes.get("class").map(String::as_str) == Some("intro")
        ));
        let text = document.node(node.children[0]).unwrap();
        assert_eq!(text.kind, NodeKind::Text("Halo dunia".into()));
    }

    #[test]
    fn void_element_does_not_capture_following_text() {
        let document = parse_html("<p>A<br>B</p>");
        let paragraph = document.node(document.root()).unwrap().children[0];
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
        let div = document.node(document.root()).unwrap().children[0];
        let children = &document.node(div).unwrap().children;

        assert_eq!(element_name(&document, children[0]), Some("span"));
        assert_eq!(element_name(&document, children[1]), Some("b"));
    }

    #[test]
    fn preserves_doctype_and_comments() {
        let document = parse_html("<!doctype html><!--catatan--><p>x</p>");
        let children = &document.node(document.root()).unwrap().children;

        assert_eq!(
            document.node(children[0]).unwrap().kind,
            NodeKind::Doctype {\n                name: "html".into()\n            }
        );
        assert_eq!(
            document.node(children[1]).unwrap().kind,
            NodeKind::Comment("catatan".into())
        );
    }
}
