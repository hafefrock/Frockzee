//! Parser dan pencocok selector CSS tahap awal.
//!
//! Mendukung selector tipe, universal, ID, class, atribut presence/equality,
//! serta combinator descendant dan child. Pseudo-class, sibling combinator,
//! namespace, dan escape selector belum didukung.

use super::tokenizer::{Token, Tokenizer};
use crate::dom::{Document, NodeId, NodeKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectorList {
    pub selectors: Vec<ComplexSelector>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplexSelector {
    /// Compound selector disimpan dari kiri ke kanan.
    pub compounds: Vec<CompoundSelector>,
    /// combinators[i] menghubungkan compounds[i] ke compounds[i + 1].
    pub combinators: Vec<Combinator>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompoundSelector {
    pub type_selector: Option<String>,
    pub simples: Vec<SimpleSelector>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimpleSelector {
    Universal,
    Id(String),
    Class(String),
    AttributeExists(String),
    AttributeEquals(String, String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combinator {
    Descendant,
    Child,
}

/// Mem-parsing daftar selector CSS dari teks.
pub fn parse_selector_list(input: &str) -> Result<SelectorList, String> {
    parse_selector_tokens(&Tokenizer::new(input).tokenize())
}

/// Mem-parsing selector dari token CSS yang sudah tersedia.
pub(crate) fn parse_selector_tokens(tokens: &[Token]) -> Result<SelectorList, String> {
    SelectorParser::new(tokens.to_vec()).parse()
}

/// Memeriksa apakah elemen cocok dengan setidaknya satu selector dalam daftar.
pub fn matches_selector_list(
    document: &Document,
    element: NodeId,
    selectors: &SelectorList,
) -> bool {
    selectors
        .selectors
        .iter()
        .any(|selector| matches_selector(document, element, selector))
}

/// Memeriksa kecocokan selector kompleks terhadap sebuah elemen.
pub fn matches_selector(document: &Document, element: NodeId, selector: &ComplexSelector) -> bool {
    if selector.compounds.is_empty()
        || selector.combinators.len() + 1 != selector.compounds.len()
        || !matches_compound(
            document,
            element,
            &selector.compounds[selector.compounds.len() - 1],
        )
    {
        return false;
    }

    let mut current = element;
    for index in (0..selector.combinators.len()).rev() {
        match selector.combinators[index] {
            Combinator::Child => {
                let Some(parent) = document.parent(current).ok().flatten() else {
                    return false;
                };
                if !matches_compound(document, parent, &selector.compounds[index]) {
                    return false;
                }
                current = parent;
            }
            Combinator::Descendant => {
                let mut ancestor = document.parent(current).ok().flatten();
                let mut found = None;
                while let Some(id) = ancestor {
                    if matches_compound(document, id, &selector.compounds[index]) {
                        found = Some(id);
                        break;
                    }
                    ancestor = document.parent(id).ok().flatten();
                }
                let Some(id) = found else {
                    return false;
                };
                current = id;
            }
        }
    }

    true
}

fn matches_compound(document: &Document, element: NodeId, selector: &CompoundSelector) -> bool {
    let Some(node) = document.node(element) else {
        return false;
    };
    let NodeKind::Element { name, .. } = &node.kind else {
        return false;
    };

    if selector
        .type_selector
        .as_ref()
        .is_some_and(|tag| !name.eq_ignore_ascii_case(tag))
    {
        return false;
    }

    selector.simples.iter().all(|simple| match simple {
        SimpleSelector::Universal => true,
        SimpleSelector::Id(target) => document
            .get_attribute(element, "id")
            .ok()
            .flatten()
            .is_some_and(|value| value == target),
        SimpleSelector::Class(target) => document
            .get_attribute(element, "class")
            .ok()
            .flatten()
            .is_some_and(|value| value.split_ascii_whitespace().any(|class| class == target)),
        SimpleSelector::AttributeExists(attribute) => document
            .get_attribute(element, attribute)
            .ok()
            .flatten()
            .is_some(),
        SimpleSelector::AttributeEquals(attribute, expected) => document
            .get_attribute(element, attribute)
            .ok()
            .flatten()
            .is_some_and(|value| value == expected),
    })
}

struct SelectorParser {
    tokens: Vec<Token>,
    position: usize,
}

impl SelectorParser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }

    fn parse(mut self) -> Result<SelectorList, String> {
        let mut selectors = Vec::new();
        self.skip_whitespace();
        while self.position < self.tokens.len() {
            selectors.push(self.parse_complex()?);
            self.skip_whitespace();
            if self.position == self.tokens.len() {
                break;
            }
            if !matches!(self.peek(), Some(Token::Comma)) {
                return Err("Token tidak dikenal setelah selector".into());
            }
            self.position += 1;
            self.skip_whitespace();
            if self.position == self.tokens.len() {
                return Err("Daftar selector tidak boleh diakhiri koma".into());
            }
        }
        if selectors.is_empty() {
            return Err("Selector kosong".into());
        }
        Ok(SelectorList { selectors })
    }

    fn parse_complex(&mut self) -> Result<ComplexSelector, String> {
        let mut compounds = vec![self.parse_compound()?];
        let mut combinators = Vec::new();

        loop {
            let had_whitespace = self.skip_whitespace();
            if self.position >= self.tokens.len() || matches!(self.peek(), Some(Token::Comma)) {
                break;
            }

            let combinator = if matches!(self.peek(), Some(Token::Delim('>'))) {
                self.position += 1;
                self.skip_whitespace();
                Combinator::Child
            } else if had_whitespace {
                Combinator::Descendant
            } else {
                return Err("Combinator selector tidak didukung atau tidak valid".into());
            };

            if self.position >= self.tokens.len() || matches!(self.peek(), Some(Token::Comma)) {
                return Err("Selector tidak boleh berakhir dengan combinator".into());
            }
            combinators.push(combinator);
            compounds.push(self.parse_compound()?);
        }

        Ok(ComplexSelector {
            compounds,
            combinators,
        })
    }

    fn parse_compound(&mut self) -> Result<CompoundSelector, String> {
        let mut type_selector = None;
        let mut simples = Vec::new();

        match self.peek() {
            Some(Token::Ident(name)) => {
                type_selector = Some(name.clone());
                self.position += 1;
            }
            Some(Token::Delim('*')) => {
                simples.push(SimpleSelector::Universal);
                self.position += 1;
            }
            _ => {}
        }

        loop {
            match self.peek().cloned() {
                Some(Token::Hash(value)) => {
                    simples.push(SimpleSelector::Id(value));
                    self.position += 1;
                }
                Some(Token::Delim('.')) => {
                    self.position += 1;
                    let Some(Token::Ident(value)) = self.advance() else {
                        return Err("Selector class membutuhkan nama".into());
                    };
                    simples.push(SimpleSelector::Class(value));
                }
                Some(Token::OpenBracket) => {
                    self.position += 1;
                    let Some(Token::Ident(attribute)) = self.advance() else {
                        return Err("Selector atribut membutuhkan nama atribut".into());
                    };
                    let simple = if matches!(self.peek(), Some(Token::CloseBracket)) {
                        SimpleSelector::AttributeExists(attribute)
                    } else {
                        if !matches!(self.peek(), Some(Token::Delim('='))) {
                            return Err("Hanya operator atribut = yang didukung".into());
                        }
                        self.position += 1;
                        let value = match self.advance() {
                            Some(Token::Ident(value)) | Some(Token::String(value)) => value,
                            _ => return Err("Nilai selector atribut tidak valid".into()),
                        };
                        SimpleSelector::AttributeEquals(attribute, value)
                    };
                    if !matches!(self.peek(), Some(Token::CloseBracket)) {
                        return Err("Kurung siku selector atribut tidak lengkap".into());
                    }
                    self.position += 1;
                    simples.push(simple);
                }
                _ => break,
            }
        }

        if type_selector.is_none() && simples.is_empty() {
            return Err("Compound selector tidak valid".into());
        }
        Ok(CompoundSelector {
            type_selector,
            simples,
        })
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn advance(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.position)?.clone();
        self.position += 1;
        Some(token)
    }

    fn skip_whitespace(&mut self) -> bool {
        let start = self.position;
        while matches!(self.peek(), Some(Token::Whitespace)) {
            self.position += 1;
        }
        self.position > start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Document, NodeId, NodeId, NodeId) {
        let mut document = Document::new();
        let main = document.create_element("main");
        let section = document.create_element("section");
        let paragraph = document.create_element("p");
        document.append_node(document.root(), main).unwrap();
        document.append_node(main, section).unwrap();
        document.append_node(section, paragraph).unwrap();
        document
            .set_attribute(section, "class", "content wide")
            .unwrap();
        document.set_attribute(paragraph, "id", "intro").unwrap();
        document
            .set_attribute(paragraph, "class", "lead highlighted")
            .unwrap();
        document.set_attribute(paragraph, "role", "note").unwrap();
        (document, main, section, paragraph)
    }

    #[test]
    fn parses_type_universal_id_class_and_attributes() {
        let parsed = parse_selector_list("p, *.lead#intro[role][role=\"note\"]").unwrap();
        assert_eq!(parsed.selectors.len(), 2);
        assert_eq!(
            parsed.selectors[0].compounds[0].type_selector.as_deref(),
            Some("p")
        );
        assert!(parsed.selectors[1].compounds[0]
            .simples
            .contains(&SimpleSelector::Class("lead".into())));
        assert!(parsed.selectors[1].compounds[0].simples.contains(
            &SimpleSelector::AttributeEquals("role".into(), "note".into())
        ));
    }

    #[test]
    fn matches_type_id_class_and_attribute_selectors() {
        let (document, _, _, paragraph) = fixture();
        for query in [
            "p",
            "#intro",
            ".lead",
            ".highlighted",
            "[role]",
            "[role=note]",
        ] {
            let selector = parse_selector_list(query).unwrap();
            assert!(
                matches_selector_list(&document, paragraph, &selector),
                "{query}"
            );
        }
        assert!(!matches_selector_list(
            &document,
            paragraph,
            &parse_selector_list(".missing").unwrap()
        ));
    }

    #[test]
    fn matches_descendant_and_child_combinators() {
        let (document, _, section, paragraph) = fixture();
        for query in [
            "main p",
            "main > section > p",
            "section p",
            ".content > #intro",
        ] {
            let selector = parse_selector_list(query).unwrap();
            assert!(
                matches_selector_list(&document, paragraph, &selector),
                "{query}"
            );
        }
        let selector = parse_selector_list("main > p").unwrap();
        assert!(!matches_selector_list(&document, paragraph, &selector));
        assert!(document.parent(paragraph).unwrap() == Some(section));
    }

    #[test]
    fn selector_list_matches_any_member_and_rejects_non_elements() {
        let (mut document, _, _, paragraph) = fixture();
        let selector = parse_selector_list("aside, #intro").unwrap();
        assert!(matches_selector_list(&document, paragraph, &selector));
        let text = document.create_text_node("hello");
        document.append_node(paragraph, text).unwrap();
        assert!(!matches_selector_list(&document, text, &selector));
    }

    #[test]
    fn rejects_unsupported_or_malformed_selectors() {
        for query in ["", "p,", "div + p", "p:hover", "[role~=note]", "."] {
            assert!(parse_selector_list(query).is_err(), "{query}");
        }
    }
}
