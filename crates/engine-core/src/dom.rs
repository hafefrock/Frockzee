//! Struktur DOM dasar untuk dokumen HTML Frockzee.

use std::collections::BTreeMap;

/// Identitas node di dalam arena dokumen.
pub type NodeId = usize;

/// Jenis node DOM yang didukung pada tahap awal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    Document,
    Doctype {
        name: String,
    },
    Element {
        name: String,
        attributes: BTreeMap<String, String>,
    },
    Text(String),
    Comment(String),
}

/// Kesalahan operasi DOM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomError {
    NodeNotFound,
    InvalidParent,
    InvalidChild,
    HierarchyRequest,
    NotAnElement,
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

    /// Membuat elemen baru yang belum terhubung ke pohon dokumen.
    pub fn create_element(&mut self, name: impl Into<String>) -> NodeId {
        self.create_detached_node(NodeKind::Element {
            name: name.into(),
            attributes: BTreeMap::new(),
        })
    }

    /// Membuat node teks baru yang belum terhubung ke pohon dokumen.
    pub fn create_text_node(&mut self, text: impl Into<String>) -> NodeId {
        self.create_detached_node(NodeKind::Text(text.into()))
    }

    /// Membuat node komentar baru yang belum terhubung ke pohon dokumen.
    pub fn create_comment(&mut self, value: impl Into<String>) -> NodeId {
        self.create_detached_node(NodeKind::Comment(value.into()))
    }

    /// Menambahkan node ke parent. Node yang sudah terhubung akan dipindahkan.
    pub fn append_node(&mut self, parent: NodeId, child: NodeId) -> Result<(), DomError> {
        let parent_kind = self
            .nodes
            .get(parent)
            .ok_or(DomError::NodeNotFound)?
            .kind
            .clone();
        let child_kind = self
            .nodes
            .get(child)
            .ok_or(DomError::NodeNotFound)?
            .kind
            .clone();

        if !matches!(parent_kind, NodeKind::Document | NodeKind::Element { .. }) {
            return Err(DomError::InvalidParent);
        }
        if matches!(child_kind, NodeKind::Document) || parent == child {
            return Err(DomError::InvalidChild);
        }
        if matches!(child_kind, NodeKind::Doctype { .. })
            && !matches!(parent_kind, NodeKind::Document)
        {
            return Err(DomError::HierarchyRequest);
        }

        let mut ancestor = Some(parent);
        while let Some(id) = ancestor {
            if id == child {
                return Err(DomError::HierarchyRequest);
            }
            ancestor = self.nodes[id].parent;
        }

        self.detach(child);
        self.nodes[child].parent = Some(parent);
        self.nodes[parent].children.push(child);
        Ok(())
    }

    /// Melepaskan child dari parent tanpa menghapus node dari arena.
    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) -> Result<(), DomError> {
        let parent_node = self.nodes.get(parent).ok_or(DomError::NodeNotFound)?;
        if !parent_node.children.contains(&child) {
            return Err(DomError::InvalidChild);
        }
        self.detach(child);
        Ok(())
    }

    /// Mengambil nilai atribut elemen.
    pub fn get_attribute(&self, element: NodeId, name: &str) -> Result<Option<&str>, DomError> {
        let node = self.nodes.get(element).ok_or(DomError::NodeNotFound)?;
        match &node.kind {
            NodeKind::Element { attributes, .. } => {
                Ok(attributes.get(name).map(String::as_str))
            }
            _ => Err(DomError::NotAnElement),
        }
    }

    /// Menetapkan atau mengganti atribut elemen.
    pub fn set_attribute(
        &mut self,
        element: NodeId,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), DomError> {
        let node = self.nodes.get_mut(element).ok_or(DomError::NodeNotFound)?;
        match &mut node.kind {
            NodeKind::Element { attributes, .. } => {
                attributes.insert(name.into(), value.into());
                Ok(())
            }
            _ => Err(DomError::NotAnElement),
        }
    }

    /// Menghapus atribut elemen dan mengembalikan nilai sebelumnya jika ada.
    pub fn remove_attribute(
        &mut self,
        element: NodeId,
        name: &str,
    ) -> Result<Option<String>, DomError> {
        let node = self.nodes.get_mut(element).ok_or(DomError::NodeNotFound)?;
        match &mut node.kind {
            NodeKind::Element { attributes, .. } => Ok(attributes.remove(name)),
            _ => Err(DomError::NotAnElement),
        }
    }

    /// Menghasilkan teks dari node beserta seluruh turunannya.
    pub fn text_content(&self, id: NodeId) -> Result<String, DomError> {
        let node = self.nodes.get(id).ok_or(DomError::NodeNotFound)?;
        let mut result = String::new();
        if let NodeKind::Text(value) = &node.kind {
            result.push_str(value);
        }
        for child in &node.children {
            result.push_str(&self.text_content(*child)?);
        }
        Ok(result)
    }

    pub(crate) fn append_child(&mut self, parent: NodeId, kind: NodeKind) -> NodeId {
        let id = self.create_detached_node(kind);
        self.append_node(parent, id)
            .expect("tree builder hanya menambahkan node ke parent yang valid");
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

    fn create_detached_node(&mut self, kind: NodeKind) -> NodeId {
        let id = self.nodes.len();
        self.nodes.push(Node {
            kind,
            parent: None,
            children: Vec::new(),
        });
        id
    }

    fn detach(&mut self, child: NodeId) {
        if let Some(parent) = self.nodes[child].parent {
            self.nodes[parent].children.retain(|id| *id != child);
            self.nodes[child].parent = None;
        }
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

    #[test]
    fn creates_and_appends_element_and_text() {
        let mut document = Document::new();
        let element = document.create_element("p");
        let text = document.create_text_node("Halo");

        document.append_node(document.root(), element).unwrap();
        document.append_node(element, text).unwrap();

        assert_eq!(document.text_content(element).unwrap(), "Halo");
        assert_eq!(document.node(text).unwrap().parent, Some(element));
    }

    #[test]
    fn moves_node_between_parents() {
        let mut document = Document::new();
        let first = document.create_element("div");
        let second = document.create_element("section");
        let child = document.create_element("p");

        document.append_node(document.root(), first).unwrap();
        document.append_node(document.root(), second).unwrap();
        document.append_node(first, child).unwrap();
        document.append_node(second, child).unwrap();

        assert!(document.node(first).unwrap().children.is_empty());
        assert_eq!(document.node(child).unwrap().parent, Some(second));
    }

    #[test]
    fn rejects_cycles() {
        let mut document = Document::new();
        let parent = document.create_element("div");
        let child = document.create_element("p");

        document.append_node(document.root(), parent).unwrap();
        document.append_node(parent, child).unwrap();

        assert_eq!(
            document.append_node(child, parent),
            Err(DomError::HierarchyRequest)
        );
    }

    #[test]
    fn removes_child_without_deleting_node() {
        let mut document = Document::new();
        let element = document.create_element("p");

        document.append_node(document.root(), element).unwrap();
        document.remove_child(document.root(), element).unwrap();

        assert!(document.node(element).is_some());
        assert_eq!(document.node(element).unwrap().parent, None);
    }

    #[test]
    fn manages_attributes() {
        let mut document = Document::new();
        let element = document.create_element("p");

        document.set_attribute(element, "class", "intro").unwrap();
        assert_eq!(
            document.get_attribute(element, "class").unwrap(),
            Some("intro")
        );
        assert_eq!(
            document.remove_attribute(element, "class").unwrap(),
            Some("intro".to_string())
        );
        assert_eq!(document.get_attribute(element, "class").unwrap(), None);
    }
}
