//! Struktur DOM dasar untuk dokumen HTML Frockzee.

use std::collections::BTreeMap;

/// Identitas node di dalam arena dokumen.
pub type NodeId = usize;

/// Jenis node DOM yang didukung pada tahap awal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    Document,
    Doctype {\n        name: String,\n    },
    Element {
        name: String,
        attributes: BTreeMap<String, String>,
    },
    Text(String),
    Comment(String),
}

/// Node DOM. Relasi parent dan children menggunakan NodeId.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
}

/// Dokumen DOM berbasis arena node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    nodes: Vec<Node>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// Membuat dokumen dengan satu root node Document pada indeks 0.
    pub fn new() -> Self {
        Self {
            nodes: vec![Node {
                kind: NodeKind::Document,
                parent: None,
                children: Vec::new(),
            }],
        }
    }

    pub const fn root(&self) -> NodeId {
        0
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id)
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub(crate) fn append_child(&mut self, parent: NodeId, kind: NodeKind) -> NodeId {
        let id = self.nodes.len();
        self.nodes.push(Node {
            kind,
            parent: Some(parent),
            children: Vec::new(),
        });
        self.nodes[parent].children.push(id);
        id
    }

    pub(crate) fn append_text(&mut self, parent: NodeId, text: String) {
        if text.is_empty() {
            return;
        }

        if let Some(last_child) = self.nodes[parent].children.last().copied() {
            if let NodeKind::Text(existing) = &mut self.nodes[last_child].kind {
                existing.push_str(&text);
                return;
            }
        }

        self.append_child(parent, NodeKind::Text(text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_document_root() {
        let document = Document::new();
        let root = document.node(document.root()).unwrap();

        assert_eq!(root.kind, NodeKind::Document);
        assert!(root.parent.is_none());
    }
}
