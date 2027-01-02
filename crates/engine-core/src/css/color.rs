//! Parsing warna CSS dan pengambilan warna dari shorthand `background`.
//!
//! Transparansi sebagian didekati dengan mencampur warna ke latar putih,
//! karena backend gambar belum mendukungnya.

use super::computed::Color;
use super::tokenizer::Token;

#[rustfmt::skip]
const NAMED: &[(&str, u32)] = &[
    ("aqua", 0x00ffff), ("beige", 0xf5f5dc), ("black", 0x000000), ("blue", 0x0000ff),
    ("brown", 0xa52a2a), ("coral", 0xff7f50), ("crimson", 0xdc143c), ("cyan", 0x00ffff),
    ("darkblue", 0x00008b), ("darkgray", 0xa9a9a9), ("darkgreen", 0x006400),
    ("darkred", 0x8b0000), ("fuchsia", 0xff00ff), ("gainsboro", 0xdcdcdc),
    ("gold", 0xffd700), ("gray", 0x808080), ("green", 0x008000), ("grey", 0x808080),
    ("indigo", 0x4b0082), ("ivory", 0xfffff0), ("khaki", 0xf0e68c), ("lightblue", 0xadd8e6),
    ("lightgray", 0xd3d3d3), ("lightgrey", 0xd3d3d3), ("lime", 0x00ff00),
    ("magenta", 0xff00ff), ("maroon", 0x800000), ("navy", 0x000080), ("olive", 0x808000),
    ("orange", 0xffa500), ("pink", 0xffc0cb), ("purple", 0x800080), ("red", 0xff0000),
    ("salmon", 0xfa8072), ("silver", 0xc0c0c0), ("skyblue", 0x87ceeb),
    ("slategray", 0x708090), ("steelblue", 0x4682b4), ("teal", 0x008080),
    ("tomato", 0xff6347), ("violet", 0xee82ee), ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5), ("yellow", 0xffff00),
];

/// `tokens` tidak boleh berisi spasi.
pub(super) fn parse_color(tokens: &[&Token]) -> Option<Color> {
    match tokens {
        [Token::Hash(hex)] => parse_hex(hex),
        [Token::Function(name), arguments @ .., Token::CloseParen]
            if name.eq_ignore_ascii_case("rgb") || name.eq_ignore_ascii_case("rgba") =>
        {
            parse_rgb(arguments)
        }
        [Token::Ident(name)] if name.eq_ignore_ascii_case("transparent") => {
            Some(Color::TRANSPARENT)
        }
        [Token::Ident(name)] => NAMED
            .iter()
            .find(|(known, _)| name.eq_ignore_ascii_case(known))
            .map(|(_, value)| {
                let [_, r, g, b] = value.to_be_bytes();
                Color { r, g, b, a: 255 }
            }),
        _ => None,
    }
}

fn parse_rgb(arguments: &[&Token]) -> Option<Color> {
    let values: Vec<f64> = arguments
        .iter()
        .enumerate()
        .filter_map(|(index, token)| match token {
            Token::Number { value, .. } => Some(*value),
            // Persentase: kanal warna berskala 255, alfa berskala 1.
            Token::Percentage { value, .. } if index < 5 => Some(value * 2.55),
            Token::Percentage { value, .. } => Some(value / 100.0),
            _ => None,
        })
        .collect();
    let (r, g, b, alpha) = match values[..] {
        [r, g, b] => (r, g, b, 1.0),
        [r, g, b, alpha] => (r, g, b, alpha.clamp(0.0, 1.0)),
        _ => return None,
    };
    Some(with_alpha([r, g, b], alpha))
}

fn with_alpha(channels: [f64; 3], alpha: f64) -> Color {
    if alpha == 0.0 {
        return Color::TRANSPARENT;
    }
    let [r, g, b] = channels.map(|value| {
        let mixed = value.clamp(0.0, 255.0) * alpha + 255.0 * (1.0 - alpha);
        mixed.round() as u8
    });
    Color { r, g, b, a: 255 }
}

fn parse_hex(hex: &str) -> Option<Color> {
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let full: String = match hex.len() {
        3 | 4 => hex.chars().flat_map(|ch| [ch, ch]).collect(),
        6 | 8 => hex.to_owned(),
        _ => return None,
    };
    let channel = |start: usize| u8::from_str_radix(&full[start..start + 2], 16).ok();
    let alpha = if full.len() == 8 { channel(6)? } else { 255 };
    let rgb = [channel(0)?, channel(2)?, channel(4)?].map(f64::from);
    Some(with_alpha(rgb, f64::from(alpha) / 255.0))
}

/// Nilai `background-color` yang setara dengan shorthand `background`.
/// `None` bila nilainya tidak bisa ditafsirkan (memakai `var()`).
pub(super) fn background_color(value: &[Token]) -> Option<Vec<Token>> {
    let mut groups: Vec<Vec<&Token>> = Vec::new();
    let mut depth = 0u32;
    for token in value {
        if matches!(token, Token::Function(name) if name.eq_ignore_ascii_case("var")) {
            return None;
        }
        if depth == 0 {
            if *token == Token::Whitespace {
                continue;
            }
            groups.push(Vec::new());
        }
        match token {
            Token::Function(_) => depth += 1,
            Token::CloseParen => depth = depth.saturating_sub(1),
            _ => {}
        }
        if let Some(group) = groups.last_mut() {
            if *token != Token::Whitespace {
                group.push(token);
            }
        }
    }

    let found = groups.into_iter().find(|group| {
        parse_color(group).is_some()
            || matches!(group[..], [Token::Ident(word)]
                if ["inherit", "initial", "unset"].iter().any(|k| word.eq_ignore_ascii_case(k)))
    });
    // Tanpa warna, shorthand mengembalikan latar ke transparan.
    Some(match found {
        Some(group) => group.into_iter().cloned().collect(),
        None => vec![Token::Ident("transparent".into())],
    })
}
