//! Properti border: longhand per sisi, shorthand, dan nilai terhitung.
//!
//! `dashed`, `dotted`, dan `double` diterima tetapi masih digambar `solid`.

use super::computed::{parse_color, parse_length, Color, Length};
use super::tokenizer::Token;

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];
const PARTS: [&str; 3] = ["width", "style", "color"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub width: f64,
    pub solid: bool,
    /// `None` berarti mengikuti warna teks (`currentColor`).
    pub color: Option<Color>,
}

impl Edge {
    const INITIAL: Self = Self {
        width: 3.0,
        solid: false,
        color: None,
    };

    /// Lebar yang dipakai layout; nol bila garis tidak tampil.
    pub fn used_width(&self) -> f64 {
        if self.solid {
            self.width
        } else {
            0.0
        }
    }
}

/// Urutan sisi: atas, kanan, bawah, kiri.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border(pub [Edge; 4]);

impl Border {
    pub const INITIAL: Self = Self([Edge::INITIAL; 4]);

    pub fn widths(&self) -> [f64; 4] {
        self.0.map(|edge| edge.used_width())
    }
}

fn is_wide_keyword(token: &Token) -> bool {
    matches!(token, Token::Ident(word)
        if ["inherit", "initial", "unset"].iter().any(|k| word.eq_ignore_ascii_case(k)))
}

fn parse_width(tokens: &[&Token], em: f64, rem: f64) -> Option<f64> {
    if let [Token::Ident(word)] = tokens {
        return match word.to_ascii_lowercase().as_str() {
            "thin" => Some(1.0),
            "medium" => Some(3.0),
            "thick" => Some(5.0),
            _ => None,
        };
    }
    match parse_length(tokens, em, rem, false, false)? {
        Length::Px(value) => Some(value),
        _ => None,
    }
}

fn parse_style(tokens: &[&Token]) -> Option<bool> {
    let [Token::Ident(word)] = tokens else {
        return None;
    };
    match word.to_ascii_lowercase().as_str() {
        "none" | "hidden" => Some(false),
        "solid" | "dashed" | "dotted" | "double" => Some(true),
        _ => None,
    }
}

/// Menerapkan longhand border. `None` bila properti bukan longhand border,
/// `Some(false)` bila nilainya tidak valid.
pub(super) fn apply(
    border: &mut Border,
    property: &str,
    tokens: &[&Token],
    parent: &Border,
    em: f64,
    rem: f64,
) -> Option<bool> {
    let (side, part) = property.strip_prefix("border-")?.split_once('-')?;
    let index = SIDES.iter().position(|name| *name == side)?;
    if !PARTS.contains(&part) {
        return None;
    }

    let source = match tokens {
        [Token::Ident(word)] if word.eq_ignore_ascii_case("inherit") => Some(parent.0[index]),
        [token] if is_wide_keyword(token) => Some(Edge::INITIAL),
        _ => None,
    };
    let edge = &mut border.0[index];
    let valid = match part {
        "width" => source
            .map(|from| from.width)
            .or_else(|| parse_width(tokens, em, rem))
            .map(|width| edge.width = width),
        "style" => source
            .map(|from| from.solid)
            .or_else(|| parse_style(tokens))
            .map(|solid| edge.solid = solid),
        _ => source
            .map(|from| from.color)
            .or_else(|| parse_color(tokens).map(Some))
            .map(|color| edge.color = color),
    };
    Some(valid.is_some())
}

/// Memecah nilai menjadi komponen; satu fungsi seperti `rgb()` tetap utuh.
fn components(value: &[Token]) -> Vec<Vec<Token>> {
    let mut groups: Vec<Vec<Token>> = Vec::new();
    let mut open = false;
    for token in value {
        if open {
            if let Some(group) = groups.last_mut() {
                group.push(token.clone());
            }
            open = *token != Token::CloseParen;
        } else if *token != Token::Whitespace {
            open = matches!(token, Token::Function(_));
            groups.push(vec![token.clone()]);
        }
    }
    groups
}

/// Memecah shorthand border menjadi longhand. `None` bila bukan shorthand;
/// daftar kosong berarti nilainya tidak valid.
pub(super) fn expand(name: &str, value: &[Token]) -> Option<Vec<(String, Vec<Token>)>> {
    let rest = name.strip_prefix("border")?;
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    let groups = components(value);
    let wide = groups.iter().flatten().any(is_wide_keyword);
    if wide && groups.len() > 1 {
        return Some(Vec::new());
    }

    // border-width, border-style, border-color: satu sampai empat sisi.
    if PARTS.contains(&rest) {
        let order = match groups.len() {
            1 => [0, 0, 0, 0],
            2 => [0, 1, 0, 1],
            3 => [0, 1, 2, 1],
            4 => [0, 1, 2, 3],
            _ => return Some(Vec::new()),
        };
        return Some(
            SIDES
                .iter()
                .zip(order)
                .map(|(side, index)| (format!("border-{side}-{rest}"), groups[index].clone()))
                .collect(),
        );
    }

    // border dan border-<sisi>: lebar, gaya, dan warna dalam urutan bebas.
    let sides: &[&str] = match SIDES.iter().position(|side| *side == rest) {
        Some(index) => &SIDES[index..=index],
        None if rest.is_empty() => &SIDES,
        None => return None,
    };
    let mut found: [Option<Vec<Token>>; 3] = [None, None, None];
    if wide {
        found = [0, 1, 2].map(|_| groups.first().cloned());
    } else {
        if groups.is_empty() || groups.len() > 3 {
            return Some(Vec::new());
        }
        for group in groups {
            let tokens: Vec<&Token> = group.iter().collect();
            let slot = if parse_width(&tokens, 16.0, 16.0).is_some() {
                0
            } else if parse_style(&tokens).is_some() {
                1
            } else if parse_color(
                &group
                    .iter()
                    .filter(|t| **t != Token::Whitespace)
                    .collect::<Vec<_>>(),
            )
            .is_some()
            {
                2
            } else {
                return Some(Vec::new());
            };
            if found[slot].replace(group).is_some() {
                return Some(Vec::new());
            }
        }
    }

    let mut longhands = Vec::new();
    for side in sides {
        for (part, group) in PARTS.iter().zip(&found) {
            // Komponen yang tidak ditulis kembali ke nilai awal.
            let value = group
                .clone()
                .unwrap_or_else(|| vec![Token::Ident("initial".into())]);
            longhands.push((format!("border-{side}-{part}"), value));
        }
    }
    Some(longhands)
}
