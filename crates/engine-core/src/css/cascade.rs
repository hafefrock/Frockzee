//! CSS cascade dasar untuk menggabungkan deklarasi stylesheet pada elemen DOM.
//!
//! Cakupan saat ini: author stylesheets, atribut `style`, shorthand
//! `margin`/`padding`/`border`/`background` (warna saja), specificity selector, !important, dan urutan sumber.
//! Origin cascade lengkap belum tersedia; inheritance serta computed value ada
//! di modul `computed`.

use std::collections::BTreeMap;

use super::border;
use super::color::background_color;
use super::computed::is_valid_declaration;
use super::parser::{parse_stylesheet, Declaration, Rule, Stylesheet};
use super::selector::{matches_selector, parse_selector_tokens, ComplexSelector, SelectorList};
use super::tokenizer::Token;
use crate::dom::{Document, NodeId};

/// Specificity selector dalam urutan (ID, class/atribut, tipe).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Specificity {
    pub ids: u32,
    pub classes: u32,
    pub types: u32,
}

impl Specificity {
    fn from_selector(selector: &ComplexSelector) -> Self {
        let mut specificity = Self::default();

        for compound in &selector.compounds {
            if compound.type_selector.is_some() {
                specificity.types += 1;
            }
            for simple in &compound.simples {
                match simple {
                    super::selector::SimpleSelector::Id(_) => specificity.ids += 1,
                    super::selector::SimpleSelector::Class(_)
                    | super::selector::SimpleSelector::AttributeExists(_)
                    | super::selector::SimpleSelector::AttributeEquals(_, _) => {
                        specificity.classes += 1;
                    }
                    super::selector::SimpleSelector::Universal => {}
                }
            }
        }

        specificity
    }
}

/// Hasil cascade dasar. Nilai masih berupa token CSS, belum computed value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComputedStyle {
    properties: BTreeMap<String, Vec<Token>>,
}

impl ComputedStyle {
    /// Mengambil token nilai properti setelah cascade.
    pub fn get(&self, property: &str) -> Option<&[Token]> {
        self.properties
            .get(&property.to_ascii_lowercase())
            .map(Vec::as_slice)
    }

    /// Mengembalikan seluruh properti hasil cascade.
    pub fn properties(&self) -> &BTreeMap<String, Vec<Token>> {
        &self.properties
    }
}

#[derive(Debug, Clone)]
struct Candidate {
    value: Vec<Token>,
    important: bool,
    inline: bool,
    specificity: Specificity,
    source_order: usize,
}

/// Menghitung hasil cascade untuk satu elemen dari daftar stylesheet.
///
/// Aturan dengan selector atau deklarasi yang belum didukung akan dilewati.
/// Urutan stylesheet dan aturan dipakai sebagai urutan sumber.
pub fn compute_style(
    document: &Document,
    element: NodeId,
    stylesheets: &[Stylesheet],
) -> ComputedStyle {
    let mut winners: BTreeMap<String, Candidate> = BTreeMap::new();
    let mut source_order = 0usize;

    for stylesheet in stylesheets {
        for rule in &stylesheet.rules {
            let Rule::Qualified(qualified) = rule else {
                continue;
            };

            let Ok(selectors) = parse_selector_tokens(&qualified.prelude) else {
                continue;
            };
            let Some(specificity) = matching_specificity(document, element, &selectors) else {
                continue;
            };

            for declaration in &qualified.declarations {
                add_declaration(&mut winners, declaration, false, specificity, source_order);
                source_order = source_order.saturating_add(1);
            }
        }
    }

    for declaration in &inline_declarations(document, element) {
        let specificity = Specificity::default();
        add_declaration(&mut winners, declaration, true, specificity, source_order);
        source_order = source_order.saturating_add(1);
    }

    ComputedStyle {
        properties: winners
            .into_iter()
            .map(|(name, candidate)| (name, candidate.value))
            .collect(),
    }
}

/// Deklarasi dari atribut `style` milik elemen.
fn inline_declarations(document: &Document, element: NodeId) -> Vec<Declaration> {
    let Ok(Some(style)) = document.get_attribute(element, "style") else {
        return Vec::new();
    };
    // Dibungkus sebagai satu aturan agar parser stylesheet dapat dipakai ulang.
    match parse_stylesheet(&format!("x{{{style}}}"))
        .rules
        .into_iter()
        .next()
    {
        Some(Rule::Qualified(rule)) => rule.declarations,
        _ => Vec::new(),
    }
}

fn add_declaration(
    winners: &mut BTreeMap<String, Candidate>,
    declaration: &Declaration,
    inline: bool,
    specificity: Specificity,
    source_order: usize,
) {
    let (value, important) = strip_important(&declaration.value);
    let name = declaration.name.to_ascii_lowercase();

    for (property, value) in expand_shorthand(name, value) {
        let candidate = Candidate {
            value,
            important,
            inline,
            specificity,
            source_order,
        };
        let should_replace = winners
            .get(&property)
            .is_none_or(|current| outranks(&candidate, current));

        if should_replace {
            winners.insert(property, candidate);
        }
    }
}

/// Memecah `margin`/`padding` menjadi longhand. Nilai tidak valid menghasilkan
/// daftar kosong sehingga seluruh deklarasi diabaikan.
fn expand_shorthand(name: String, value: Vec<Token>) -> Vec<(String, Vec<Token>)> {
    if name == "background" {
        return background_color(&value)
            .map(|color| ("background-color".to_owned(), color))
            .into_iter()
            .collect();
    }
    if let Some(longhands) = border::expand(&name, &value) {
        let valid = longhands
            .iter()
            .all(|(property, value)| is_valid_declaration(property, value));
        return if valid { longhands } else { Vec::new() };
    }
    if name != "margin" && name != "padding" {
        return if is_valid_declaration(&name, &value) {
            vec![(name, value)]
        } else {
            Vec::new()
        };
    }

    let parts: Vec<Token> = value
        .into_iter()
        .filter(|token| *token != Token::Whitespace)
        .collect();
    // Indeks bagian untuk sisi atas, kanan, bawah, kiri.
    let order = match parts.len() {
        1 => [0, 0, 0, 0],
        2 => [0, 1, 0, 1],
        3 => [0, 1, 2, 1],
        4 => [0, 1, 2, 3],
        _ => return Vec::new(),
    };
    let has_wide_keyword = parts.iter().any(|token| {
        matches!(token, Token::Ident(word)
            if ["inherit", "initial", "unset"].iter().any(|k| word.eq_ignore_ascii_case(k)))
    });
    if parts.len() > 1 && has_wide_keyword {
        return Vec::new();
    }

    let longhands: Vec<(String, Vec<Token>)> = ["top", "right", "bottom", "left"]
        .iter()
        .zip(order)
        .map(|(side, index)| (format!("{name}-{side}"), vec![parts[index].clone()]))
        .collect();
    if longhands
        .iter()
        .all(|(property, value)| is_valid_declaration(property, value))
    {
        longhands
    } else {
        Vec::new()
    }
}

fn matching_specificity(
    document: &Document,
    element: NodeId,
    selectors: &SelectorList,
) -> Option<Specificity> {
    selectors
        .selectors
        .iter()
        .filter(|selector| matches_selector(document, element, selector))
        .map(Specificity::from_selector)
        .max()
}

fn outranks(candidate: &Candidate, current: &Candidate) -> bool {
    (
        candidate.important,
        candidate.inline,
        candidate.specificity,
        candidate.source_order,
    ) > (
        current.important,
        current.inline,
        current.specificity,
        current.source_order,
    )
}

fn strip_important(tokens: &[Token]) -> (Vec<Token>, bool) {
    let mut end = tokens.len();
    while end > 0 && matches!(tokens[end - 1], Token::Whitespace) {
        end -= 1;
    }

    if end >= 2
        && matches!(tokens[end - 2], Token::Delim('!'))
        && matches!(&tokens[end - 1], Token::Ident(name) if name.eq_ignore_ascii_case("important"))
    {
        let mut value = tokens[..end - 2].to_vec();
        while matches!(value.last(), Some(Token::Whitespace)) {
            value.pop();
        }
        (value, true)
    } else {
        (tokens.to_vec(), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::parser::parse_stylesheet;

    fn fixture() -> (Document, NodeId) {
        let mut document = Document::new();
        let element = document.create_element("p");
        document.append_node(document.root(), element).unwrap();
        document.set_attribute(element, "id", "intro").unwrap();
        document
            .set_attribute(element, "class", "lead highlighted")
            .unwrap();
        (document, element)
    }

    fn value(style: &ComputedStyle, property: &str) -> Vec<Token> {
        style.get(property).unwrap().to_vec()
    }

    #[test]
    fn later_rule_wins_when_specificity_is_equal() {
        let (document, element) = fixture();
        let sheet = parse_stylesheet(".lead { color: red } .highlighted { color: blue }");
        let style = compute_style(&document, element, &[sheet]);

        assert_eq!(value(&style, "color"), vec![Token::Ident("blue".into())]);
    }

    #[test]
    fn higher_specificity_wins_over_later_lower_specificity_rule() {
        let (document, element) = fixture();
        let sheet = parse_stylesheet("#intro { color: red } p { color: blue }");
        let style = compute_style(&document, element, &[sheet]);

        assert_eq!(value(&style, "color"), vec![Token::Ident("red".into())]);
    }

    #[test]
    fn important_declaration_wins_over_non_important_declaration() {
        let (document, element) = fixture();
        let sheet = parse_stylesheet("#intro { color: red !important } p { color: blue }");
        let style = compute_style(&document, element, &[sheet]);

        assert_eq!(value(&style, "color"), vec![Token::Ident("red".into())]);
    }

    #[test]
    fn most_specific_matching_selector_in_list_is_used() {
        let (document, element) = fixture();
        let sheet = parse_stylesheet("#intro, p { color: red } .lead { color: blue }");
        let style = compute_style(&document, element, &[sheet]);

        assert_eq!(value(&style, "color"), vec![Token::Ident("red".into())]);
    }

    #[test]
    fn combines_properties_and_ignores_non_matching_rules() {
        let (document, element) = fixture();
        let sheet = parse_stylesheet("span { display: none } p { color: green; display: block }");
        let style = compute_style(&document, element, &[sheet]);

        assert_eq!(value(&style, "color"), vec![Token::Ident("green".into())]);
        assert_eq!(value(&style, "display"), vec![Token::Ident("block".into())]);
        assert_eq!(style.get("missing"), None);
    }

    #[test]
    fn later_stylesheet_has_later_source_order() {
        let (document, element) = fixture();
        let first = parse_stylesheet("p { color: red }");
        let second = parse_stylesheet("p { color: blue }");
        let style = compute_style(&document, element, &[first, second]);

        assert_eq!(value(&style, "color"), vec![Token::Ident("blue".into())]);
    }

    #[test]
    fn expands_box_shorthand_in_source_order() {
        let (document, element) = fixture();
        let sheet = parse_stylesheet("p { margin: 1px 2px 3px; margin-left: 9px; padding: 4px x }");
        let style = compute_style(&document, element, &[sheet]);
        let px = |name| match value(&style, name).as_slice() {
            [Token::Dimension { value, .. }] => *value,
            other => panic!("panjang diharapkan: {other:?}"),
        };

        assert_eq!(px("margin-top"), 1.0);
        assert_eq!(px("margin-right"), 2.0);
        assert_eq!(px("margin-bottom"), 3.0);
        assert_eq!(px("margin-left"), 9.0);
        assert_eq!(style.get("padding-top"), None);
    }

    #[test]
    fn style_attribute_beats_selectors_but_not_important() {
        let (mut document, element) = fixture();
        document
            .set_attribute(element, "style", "color: green; display: inline")
            .unwrap();
        let sheet = parse_stylesheet("#intro { color: red; display: block !important }");
        let style = compute_style(&document, element, &[sheet]);

        assert_eq!(value(&style, "color"), vec![Token::Ident("green".into())]);
        assert_eq!(value(&style, "display"), vec![Token::Ident("block".into())]);
    }
}
