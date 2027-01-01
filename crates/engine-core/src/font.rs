//! Metrik huruf bawaan: lebar glyph Liberation Sans (setara Arial).
//!
//! Hanya ASCII yang punya lebar asli; karakter lain diperkirakan. Kerning dan
//! pembacaan berkas font belum ada. Miring memakai lebar huruf tegak.

const UNITS_PER_EM: f64 = 2048.0;

/// Lebar untuk U+0020 sampai U+007E.
#[rustfmt::skip]
const REGULAR: [u16; 95] = [
    569, 569, 727, 1139, 1139, 1821, 1366, 391, 682, 682, 797, 1196, 569, 682, 569, 569,
    1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 569, 569, 1196, 1196, 1196, 1139,
    2079, 1366, 1366, 1479, 1479, 1366, 1251, 1593, 1479, 569, 1024, 1366, 1139, 1706, 1479, 1593,
    1366, 1593, 1479, 1366, 1251, 1479, 1366, 1933, 1366, 1366, 1251, 569, 569, 569, 961, 1139,
    682, 1139, 1139, 1024, 1139, 1139, 569, 1139, 1139, 455, 455, 1024, 455, 1706, 1139, 1139,
    1139, 1139, 682, 1024, 569, 1139, 1024, 1479, 1024, 1024, 1024, 684, 532, 684, 1196,
];

#[rustfmt::skip]
const BOLD: [u16; 95] = [
    569, 682, 971, 1139, 1139, 1821, 1479, 487, 682, 682, 797, 1196, 569, 682, 569, 569,
    1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 682, 682, 1196, 1196, 1196, 1251,
    1997, 1479, 1479, 1479, 1479, 1366, 1251, 1593, 1479, 569, 1139, 1479, 1251, 1706, 1479, 1593,
    1366, 1593, 1479, 1366, 1251, 1479, 1366, 1933, 1366, 1366, 1251, 682, 569, 682, 1196, 1139,
    682, 1139, 1251, 1139, 1251, 1139, 682, 1251, 1251, 569, 569, 1139, 569, 1821, 1251, 1251,
    1251, 1251, 797, 1139, 682, 1251, 1139, 1593, 1139, 1139, 1024, 797, 573, 797, 1196,
];

fn units(ch: char, bold: bool) -> u16 {
    let table = if bold { &BOLD } else { &REGULAR };
    match ch {
        ' '..='~' => table[ch as usize - ' ' as usize],
        // Spasi tak-terputus selebar spasi biasa.
        '\u{a0}' => table[0],
        // Aksara CJK dan emoji umumnya selebar satu em.
        '\u{2e80}'.. => 2048,
        _ => 1139,
    }
}

/// Lebar teks dalam piksel.
pub fn text_width(text: &str, font_size: f64, bold: bool) -> f64 {
    let total: f64 = text.chars().map(|ch| f64::from(units(ch, bold))).sum();
    total * font_size / UNITS_PER_EM
}

#[cfg(test)]
mod tests {
    use super::text_width;

    #[test]
    fn narrow_and_wide_letters_differ() {
        assert_eq!(text_width("i", 2048.0, false), 455.0);
        assert_eq!(text_width("W", 2048.0, false), 1933.0);
        assert_eq!(text_width("b", 2048.0, true), 1251.0);
    }
}
