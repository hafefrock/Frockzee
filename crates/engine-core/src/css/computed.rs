//! Computed style: inheritance, validasi nilai, dan resolusi satuan.
//!
//! Subset properti saja. `calc()` dan sebagian besar satuan belum didukung.

use std::collections::BTreeMap;

use super::border::{self, Border};
use super::cascade::compute_style;
pub(super) use super::color::parse_color;
use super::parser::{parse_stylesheet, Stylesheet};
use super::tokenizer::Token;
use crate::dom::{Document, NodeId, NodeKind};

const INITIAL_FONT_SIZE: f64 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Inline,
    Block,
    InlineBlock,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Right,
    Center,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    #[cfg(test)]
    const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    /// Warna bawaan tautan.
    const LINK: Self = Self {
        r: 0,
        g: 0,
        b: 238,
        a: 255,
    };
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    Auto,
    Px(f64),
    Percent(f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight {
    Normal,
    Number(f64),
    Px(f64),
}

/// Urutan sisi: atas, kanan, bawah, kiri.
pub type Edges = [Length; 4];

#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub display: Display,
    pub color: Color,
    pub background_color: Color,
    pub font_size: f64,
    pub font_weight: u16,
    pub italic: bool,
    pub text_align: TextAlign,
    pub line_height: LineHeight,
    pub visible: bool,
    pub width: Length,
    pub height: Length,
    pub margin: Edges,
    pub padding: Edges,
    pub border: Border,
}

impl Style {
    pub fn initial() -> Self {
        Self {
            display: Display::Inline,
            color: Color::BLACK,
            background_color: Color::TRANSPARENT,
            font_size: INITIAL_FONT_SIZE,
            font_weight: 400,
            italic: false,
            text_align: TextAlign::Left,
            line_height: LineHeight::Normal,
            visible: true,
            width: Length::Auto,
            height: Length::Auto,
            margin: [Length::Px(0.0); 4],
            padding: [Length::Px(0.0); 4],
            border: Border::INITIAL,
        }
    }

    /// Nilai awal dengan properti turunan disalin dari parent.
    fn inherited_from(parent: &Self) -> Self {
        Self {
            color: parent.color,
            font_size: parent.font_size,
            font_weight: parent.font_weight,
            italic: parent.italic,
            text_align: parent.text_align,
            line_height: parent.line_height,
            visible: parent.visible,
            ..Self::initial()
        }
    }
}

/// Stylesheet dari elemen `<style>`, sesuai urutan dokumen.
fn embedded_stylesheets(document: &Document) -> Vec<Stylesheet> {
    document
        .get_elements_by_tag_name(document.root(), "style")
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| document.text_content(id).ok())
        .map(|css| parse_stylesheet(&css))
        .collect()
}

/// Menghitung style seluruh elemen dari atas ke bawah.
///
/// Isi elemen `<style>` diterapkan setelah `stylesheets` yang diberikan.
pub fn compute_styles(document: &Document, stylesheets: &[Stylesheet]) -> BTreeMap<NodeId, Style> {
    let mut sheets = stylesheets.to_vec();
    sheets.extend(embedded_stylesheets(document));
    let mut styles = BTreeMap::new();
    let mut root_font_size = None;
    let mut stack = vec![(document.root(), Style::initial())];

    while let Some((id, parent)) = stack.pop() {
        let Some(node) = document.node(id) else {
            continue;
        };
        let style = if let NodeKind::Element { name, .. } = &node.kind {
            let rem = root_font_size.unwrap_or(INITIAL_FONT_SIZE);
            let style = element_style(document, id, name, &parent, rem, &sheets);
            root_font_size.get_or_insert(style.font_size);
            styles.insert(id, style.clone());
            style
        } else {
            parent
        };
        stack.extend(node.children.iter().map(|child| (*child, style.clone())));
    }

    styles
}

fn element_style(
    document: &Document,
    id: NodeId,
    name: &str,
    parent: &Style,
    rem: f64,
    stylesheets: &[Stylesheet],
) -> Style {
    let mut style = Style::inherited_from(parent);
    apply_default(&mut style, name, parent);
    if name == "a" && matches!(document.get_attribute(id, "href"), Ok(Some(_))) {
        style.color = Color::LINK;
    }

    let cascaded = compute_style(document, id, stylesheets);
    // font-size dihitung lebih dulu karena satuan em bergantung padanya.
    if let Some(value) = cascaded.get("font-size") {
        apply(&mut style, "font-size", value, parent, rem);
    }
    // Margin vertikal bawaan mengikuti ukuran huruf akhirnya.
    let spacing = match name {
        "p" | "ul" | "ol" | "dl" | "pre" | "blockquote" | "figure" => Some(1.0),
        "h1" => Some(0.67),
        "h2" => Some(0.83),
        "h3" => Some(1.0),
        _ => None,
    };
    if let Some(factor) = spacing {
        style.margin[0] = Length::Px(style.font_size * factor);
        style.margin[2] = Length::Px(style.font_size * factor);
    }
    for (property, value) in cascaded.properties() {
        if property != "font-size" {
            apply(&mut style, property, value, parent, rem);
        }
    }
    style
}

/// Stylesheet bawaan minimal; deklarasi author selalu menimpanya.
fn apply_default(style: &mut Style, name: &str, parent: &Style) {
    style.display = match name {
        "head" | "title" | "meta" | "link" | "base" | "style" | "script" => Display::None,
        "html" | "body" | "div" | "p" | "main" | "section" | "article" | "header" | "footer"
        | "nav" | "aside" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol" | "li"
        | "pre" | "blockquote" | "form" | "figure" | "figcaption" | "dl" | "dt" | "dd" | "hr"
        | "details" | "summary" | "fieldset" | "address" | "center" | "table" | "tr" => {
            Display::Block
        }
        _ => Display::Inline,
    };
    if matches!(name, "b" | "strong" | "th" | "h1" | "h2" | "h3" | "h4") {
        style.font_weight = 700;
    }
    if matches!(name, "i" | "em") {
        style.italic = true;
    }
    let scale = match name {
        "h1" => 2.0,
        "h2" => 1.5,
        "h3" => 1.17,
        _ => 1.0,
    };
    style.font_size = parent.font_size * scale;
    if name == "body" {
        style.margin = [Length::Px(8.0); 4];
    }
    if matches!(name, "ul" | "ol") {
        style.padding[3] = Length::Px(40.0);
    }
}

/// Deklarasi tidak valid harus diabaikan sebelum cascade memilih pemenang.
pub(super) fn is_valid_declaration(property: &str, value: &[Token]) -> bool {
    let initial = Style::initial();
    let mut scratch = initial.clone();
    apply(&mut scratch, property, value, &initial, INITIAL_FONT_SIZE)
}

/// Menerapkan satu deklarasi. `false` berarti nilainya tidak valid.
/// Properti yang tidak dikenal dianggap valid dan diabaikan.
fn apply(style: &mut Style, property: &str, value: &[Token], parent: &Style, rem: f64) -> bool {
    let tokens: Vec<&Token> = value
        .iter()
        .filter(|token| **token != Token::Whitespace)
        .collect();
    let initial = Style::initial();
    let font_size = style.font_size;

    macro_rules! set {
        ($inherits:expr, [$($field:tt)+], $parsed:expr) => {{
            let keyword = match tokens.as_slice() {
                [Token::Ident(name)] => name.to_ascii_lowercase(),
                _ => String::new(),
            };
            let result = match keyword.as_str() {
                "inherit" => Some(parent.$($field)+),
                "initial" => Some(initial.$($field)+),
                "unset" if $inherits => Some(parent.$($field)+),
                "unset" => Some(initial.$($field)+),
                _ => $parsed,
            };
            match result {
                Some(result) => {
                    style.$($field)+ = result;
                    true
                }
                None => false,
            }
        }};
    }

    match property {
        "display" => set!(false, [display], parse_display(&tokens)),
        "color" => set!(true, [color], parse_color(&tokens)),
        "background-color" => set!(false, [background_color], parse_color(&tokens)),
        "font-size" => set!(
            true,
            [font_size],
            parse_font_size(&tokens, parent.font_size, rem)
        ),
        "font-weight" => set!(true, [font_weight], parse_weight(&tokens)),
        "font-style" => set!(
            true,
            [italic],
            parse_keyword(&tokens, &[("normal", false), ("italic", true),])
        ),
        "text-align" => set!(
            true,
            [text_align],
            parse_keyword(
                &tokens,
                &[
                    ("left", TextAlign::Left),
                    ("right", TextAlign::Right),
                    ("center", TextAlign::Center),
                    ("justify", TextAlign::Justify),
                ]
            )
        ),
        "visibility" => set!(
            true,
            [visible],
            parse_keyword(&tokens, &[("visible", true), ("hidden", false),])
        ),
        "line-height" => set!(
            true,
            [line_height],
            parse_line_height(&tokens, font_size, rem)
        ),
        "width" => set!(
            false,
            [width],
            parse_length(&tokens, font_size, rem, true, false)
        ),
        "height" => set!(
            false,
            [height],
            parse_length(&tokens, font_size, rem, true, false)
        ),
        "margin-top" => set!(
            false,
            [margin[0]],
            parse_length(&tokens, font_size, rem, true, true)
        ),
        "margin-right" => set!(
            false,
            [margin[1]],
            parse_length(&tokens, font_size, rem, true, true)
        ),
        "margin-bottom" => {
            set!(
                false,
                [margin[2]],
                parse_length(&tokens, font_size, rem, true, true)
            )
        }
        "margin-left" => set!(
            false,
            [margin[3]],
            parse_length(&tokens, font_size, rem, true, true)
        ),
        "padding-top" => {
            set!(
                false,
                [padding[0]],
                parse_length(&tokens, font_size, rem, false, false)
            )
        }
        "padding-right" => {
            set!(
                false,
                [padding[1]],
                parse_length(&tokens, font_size, rem, false, false)
            )
        }
        "padding-bottom" => {
            set!(
                false,
                [padding[2]],
                parse_length(&tokens, font_size, rem, false, false)
            )
        }
        "padding-left" => {
            set!(
                false,
                [padding[3]],
                parse_length(&tokens, font_size, rem, false, false)
            )
        }
        _ => border::apply(
            &mut style.border,
            property,
            &tokens,
            &parent.border,
            font_size,
            rem,
        )
        .unwrap_or(true),
    }
}

fn parse_keyword<T: Copy>(tokens: &[&Token], options: &[(&str, T)]) -> Option<T> {
    let [Token::Ident(name)] = tokens else {
        return None;
    };
    options
        .iter()
        .find(|(keyword, _)| name.eq_ignore_ascii_case(keyword))
        .map(|(_, value)| *value)
}

fn parse_display(tokens: &[&Token]) -> Option<Display> {
    parse_keyword(
        tokens,
        &[
            ("inline", Display::Inline),
            ("block", Display::Block),
            ("inline-block", Display::InlineBlock),
            ("none", Display::None),
        ],
    )
}

pub(super) fn parse_length(
    tokens: &[&Token],
    em: f64,
    rem: f64,
    allow_auto: bool,
    allow_negative: bool,
) -> Option<Length> {
    let length = match tokens {
        [Token::Ident(name)] if allow_auto && name.eq_ignore_ascii_case("auto") => Length::Auto,
        [Token::Number { value, .. }] if *value == 0.0 => Length::Px(0.0),
        [Token::Percentage { value, .. }] => Length::Percent(*value),
        [Token::Dimension { value, unit, .. }] => match unit.to_ascii_lowercase().as_str() {
            "px" => Length::Px(*value),
            "em" => Length::Px(value * em),
            "rem" => Length::Px(value * rem),
            _ => return None,
        },
        _ => return None,
    };
    match length {
        Length::Px(value) | Length::Percent(value) if value < 0.0 && !allow_negative => None,
        _ => Some(length),
    }
}

fn parse_font_size(tokens: &[&Token], parent: f64, rem: f64) -> Option<f64> {
    if let Some(size) = parse_keyword(
        tokens,
        &[("small", 13.0), ("medium", 16.0), ("large", 18.0)],
    ) {
        return Some(size);
    }
    match parse_length(tokens, parent, rem, false, false)? {
        Length::Px(value) => Some(value),
        Length::Percent(value) => Some(parent * value / 100.0),
        Length::Auto => None,
    }
}

fn parse_weight(tokens: &[&Token]) -> Option<u16> {
    match tokens {
        [Token::Number { value, .. }] if (1.0..=1000.0).contains(value) => Some(*value as u16),
        _ => parse_keyword(tokens, &[("normal", 400), ("bold", 700)]),
    }
}

fn parse_line_height(tokens: &[&Token], em: f64, rem: f64) -> Option<LineHeight> {
    match tokens {
        [Token::Ident(name)] if name.eq_ignore_ascii_case("normal") => Some(LineHeight::Normal),
        [Token::Number { value, .. }] if *value >= 0.0 => Some(LineHeight::Number(*value)),
        _ => match parse_length(tokens, em, rem, false, false)? {
            Length::Px(value) => Some(LineHeight::Px(value)),
            Length::Percent(value) => Some(LineHeight::Px(em * value / 100.0)),
            Length::Auto => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::parser::parse_stylesheet;
    use crate::html::tree_builder::parse_html;

    fn style_of(html: &str, css: &str, tag: &str) -> Style {
        let document = parse_html(html);
        let styles = compute_styles(&document, &[parse_stylesheet(css)]);
        let id = document.get_elements_by_tag_name(document.root(), tag);
        styles[&id.unwrap()[0]].clone()
    }

    #[test]
    fn inherits_text_properties_but_not_box_properties() {
        let style = style_of(
            "<div><span>x</span></div>",
            "div { color: #00f; margin-left: 4px; font-size: 20px }",
            "span",
        );
        assert_eq!(style.color, Color::rgb(0, 0, 255));
        assert_eq!(style.font_size, 20.0);
        assert_eq!(style.margin[3], Length::Px(0.0));
    }

    #[test]
    fn invalid_declaration_keeps_earlier_valid_value() {
        let style = style_of("<p>x</p>", "p { color: red; color: banana }", "p");
        assert_eq!(style.color, Color::rgb(255, 0, 0));
    }

    #[test]
    fn resolves_relative_units() {
        let style = style_of(
            "<div><p>x</p></div>",
            "html { font-size: 10px } div { font-size: 2rem } p { font-size: 150%; width: 2em }",
            "p",
        );
        assert_eq!(style.font_size, 30.0);
        assert_eq!(style.width, Length::Px(60.0));
    }

    #[test]
    fn paragraph_default_margin_follows_font_size() {
        let style = style_of("<p>x</p>", "p { font-size: 32px }", "p");
        assert_eq!(style.margin[0], Length::Px(32.0));
    }

    #[test]
    fn reads_style_elements_and_attributes() {
        let style = style_of(
            "<style>p { color: red; padding: 2px }</style><p style='color: blue'>x</p>",
            "",
            "p",
        );
        assert_eq!(style.color, Color::rgb(0, 0, 255));
        assert_eq!(style.padding, [Length::Px(2.0); 4]);
    }

    #[test]
    fn reads_background_shorthand_and_more_colors() {
        let css = "p { background-color: red; background: url(a.png) no-repeat #0f0 } \
                   div { background: rgba(0, 0, 0, 0.5); color: Navy }";
        let html = "<div><p>x</p></div>";
        assert_eq!(
            style_of(html, css, "p").background_color,
            Color::rgb(0, 255, 0)
        );
        let div = style_of(html, css, "div");
        assert_eq!(div.background_color, Color::rgb(128, 128, 128));
        assert_eq!(div.color, Color::rgb(0, 0, 128));
    }

    #[test]
    fn gives_links_and_lists_default_styles() {
        let html = "<ul><li><a href='#'>x</a></li></ul>";
        assert_eq!(style_of(html, "", "a").color, Color::rgb(0, 0, 238));
        assert_eq!(style_of(html, "", "ul").padding[3], Length::Px(40.0));
    }

    #[test]
    fn supports_css_wide_keywords_and_defaults() {
        let style = style_of(
            "<div><p>x</p></div>",
            "div { background-color: rgb(1, 2, 3) } p { background-color: inherit }",
            "p",
        );
        assert_eq!(style.background_color, Color::rgb(1, 2, 3));
        assert_eq!(style.display, Display::Block);
        assert_eq!(style.margin[0], Length::Px(16.0));
    }
}
