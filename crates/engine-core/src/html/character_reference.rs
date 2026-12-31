//! Decoding character reference HTML (`&amp;`, `&#169;`, `&#x1F600;`).

use std::collections::HashMap;
use std::sync::OnceLock;

fn named() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    TABLE.get_or_init(|| {
        entities::ENTITIES
            .iter()
            .map(|item| (item.entity, item.characters))
            .collect()
    })
}

/// Mengganti character reference; referensi yang tidak dikenal dibiarkan apa adanya.
pub(crate) fn decode(input: &str, in_attribute: bool) -> String {
    let mut output = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(start) = rest.find('&') {
        output.push_str(&rest[..start]);
        rest = &rest[start..];
        let consumed = if rest.starts_with("&#") {
            numeric(rest, &mut output)
        } else {
            by_name(rest, in_attribute, &mut output)
        };
        match consumed {
            Some(length) => rest = &rest[length..],
            None => {
                output.push('&');
                rest = &rest[1..];
            }
        }
    }

    output.push_str(rest);
    output
}

fn by_name(text: &str, in_attribute: bool, output: &mut String) -> Option<usize> {
    let mut end = 1 + text[1..]
        .bytes()
        .take_while(u8::is_ascii_alphanumeric)
        .count();
    if text[end..].starts_with(';') {
        if let Some(value) = named().get(&text[..=end]) {
            output.push_str(value);
            return Some(end + 1);
        }
    }

    // Bentuk lama tanpa titik koma: ambil nama terpanjang yang dikenal.
    while end > 1 {
        if let Some(value) = named().get(&text[..end]) {
            let ambiguous =
                text[end..].starts_with(|ch: char| ch == '=' || ch.is_ascii_alphanumeric());
            if in_attribute && ambiguous {
                return None;
            }
            output.push_str(value);
            return Some(end);
        }
        end -= 1;
    }
    None
}

fn numeric(text: &str, output: &mut String) -> Option<usize> {
    let (radix, prefix) = match text.as_bytes().get(2) {
        Some(b'x' | b'X') => (16, 3),
        _ => (10, 2),
    };
    let digits = text[prefix..]
        .chars()
        .take_while(|ch| ch.is_digit(radix))
        .count();
    if digits == 0 {
        return None;
    }
    let end = prefix + digits;
    // Nilai yang meluap diperlakukan sebagai di luar rentang Unicode.
    let code = u32::from_str_radix(&text[prefix..end], radix).unwrap_or(u32::MAX);
    output.push(code_to_char(code));
    Some(end + usize::from(text[end..].starts_with(';')))
}

fn code_to_char(code: u32) -> char {
    // Pengganti windows-1252 untuk rentang 0x80..=0x9F sesuai HTML Living Standard.
    const C1: [u32; 32] = [
        0x20AC, 0x81, 0x201A, 0x192, 0x201E, 0x2026, 0x2020, 0x2021, 0x2C6, 0x2030, 0x160, 0x2039,
        0x152, 0x8D, 0x17D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
        0x2DC, 0x2122, 0x161, 0x203A, 0x153, 0x9D, 0x17E, 0x178,
    ];
    let code = match code {
        0 => 0xFFFD,
        0x80..=0x9F => C1[(code - 0x80) as usize],
        _ => code,
    };
    char::from_u32(code).unwrap_or('\u{FFFD}')
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn decodes_named_and_numeric_references() {
        assert_eq!(
            decode("&amp; &copy &#169; &#x1F600; &notin;", false),
            "& © © 😀 ∉"
        );
        assert_eq!(decode("&notit;", false), "¬it;");
    }

    #[test]
    fn handles_invalid_references() {
        assert_eq!(decode("& &; &#; &#x; &zzz;", false), "& &; &#; &#x; &zzz;");
        assert_eq!(
            decode("&#0;&#xD800;&#99999999999;", false),
            "\u{FFFD}\u{FFFD}\u{FFFD}"
        );
        assert_eq!(decode("&#x80;", false), "€");
    }
}
