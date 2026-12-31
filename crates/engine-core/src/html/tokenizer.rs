//! Tokenizer HTML tahap awal untuk Frockzee.
//!
//! Cakupan saat ini: doctype, tag awal/akhir, atribut, komentar, dan teks.
//! Ini belum merupakan tokenizer HTML Living Standard yang lengkap.

use crate::html::character_reference::decode;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Doctype {
        name: String,
    },
    StartTag {
        name: String,
        attributes: BTreeMap<String, String>,
        self_closing: bool,
    },
    EndTag {
        name: String,
    },
    Comment(String),
    Text(String),
}

pub struct Tokenizer {
    input: Vec<char>,
    position: usize,
}

impl Tokenizer {
    pub fn new(input: &str) -> Self {
        Self {
            input: input.chars().collect(),
            position: 0,
        }
    }

    pub fn tokenize(mut self) -> Vec<Token> {
        let mut tokens = Vec::new();
        while self.position < self.input.len() {
            if self.starts_with("<!--") {
                tokens.push(self.read_comment());
            } else if self.starts_with_case_insensitive("<!doctype") {
                tokens.push(self.read_doctype());
            } else if self.starts_with("</") {
                if let Some(token) = self.read_end_tag() {
                    tokens.push(token);
                } else {
                    tokens.push(self.read_text_char());
                }
            } else if self.peek() == Some('<') && self.peek_next().is_some_and(is_name_start) {
                let token = self.read_start_tag();
                let raw_element = match &token {
                    Token::StartTag {
                        name,
                        self_closing: false,
                        ..
                    } if is_raw_text(name) || is_escapable_raw_text(name) => Some(name.clone()),
                    _ => None,
                };
                tokens.push(token);
                if let Some(name) = raw_element {
                    if let Some(text) = self.read_raw_text(&name) {
                        tokens.push(text);
                    }
                }
            } else {
                tokens.push(self.read_text());
            }
        }
        tokens
    }

    fn peek(&self) -> Option<char> {
        self.input.get(self.position).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.input.get(self.position + 1).copied()
    }

    fn starts_with(&self, value: &str) -> bool {
        let chars: Vec<char> = value.chars().collect();
        self.input.get(self.position..self.position + chars.len()) == Some(chars.as_slice())
    }

    fn starts_with_case_insensitive(&self, value: &str) -> bool {
        let chars: Vec<char> = value.chars().collect();
        self.input
            .get(self.position..self.position + chars.len())
            .is_some_and(|slice| {
                slice
                    .iter()
                    .zip(chars.iter())
                    .all(|(a, b)| a.eq_ignore_ascii_case(b))
            })
    }

    fn consume(&mut self, count: usize) {
        self.position = (self.position + count).min(self.input.len());
    }

    fn skip_whitespace(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.consume(1);
        }
    }

    fn read_name(&mut self) -> String {
        let start = self.position;
        while self.peek().is_some_and(is_name_char) {
            self.consume(1);
        }
        self.input[start..self.position]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase()
    }

    fn read_text_char(&mut self) -> Token {
        let ch = self.peek().unwrap();
        self.consume(1);
        Token::Text(ch.to_string())
    }

    fn read_text(&mut self) -> Token {
        let start = self.position;
        while self.position < self.input.len() && self.peek() != Some('<') {
            self.consume(1);
        }
        if self.position == start {
            return self.read_text_char();
        }
        let text: String = self.input[start..self.position].iter().collect();
        Token::Text(decode(&text, false))
    }

    /// Membaca isi elemen teks mentah sampai tag penutup yang sesuai.
    fn read_raw_text(&mut self, name: &str) -> Option<Token> {
        let closing = format!("</{name}");
        let length = closing.chars().count();
        let start = self.position;
        while self.position < self.input.len() {
            let after = self.input.get(self.position + length);
            if self.starts_with_case_insensitive(&closing)
                && after.is_some_and(|ch| ch.is_whitespace() || matches!(ch, '/' | '>'))
            {
                break;
            }
            self.consume(1);
        }
        if self.position == start {
            return None;
        }
        let text: String = self.input[start..self.position].iter().collect();
        Some(Token::Text(if is_escapable_raw_text(name) {
            decode(&text, false)
        } else {
            text
        }))
    }

    fn read_comment(&mut self) -> Token {
        self.consume(4);
        let start = self.position;
        while self.position < self.input.len() && !self.starts_with("-->") {
            self.consume(1);
        }
        let value = self.input[start..self.position].iter().collect();
        if self.starts_with("-->") {
            self.consume(3);
        }
        Token::Comment(value)
    }

    fn read_doctype(&mut self) -> Token {
        self.consume(9);
        self.skip_whitespace();
        let name = self.read_name();
        while self.position < self.input.len() && self.peek() != Some('>') {
            self.consume(1);
        }
        if self.peek() == Some('>') {
            self.consume(1);
        }
        Token::Doctype { name }
    }

    fn read_end_tag(&mut self) -> Option<Token> {
        self.consume(2);
        let name = self.read_name();
        if name.is_empty() {
            return None;
        }
        while self.position < self.input.len() && self.peek() != Some('>') {
            self.consume(1);
        }
        if self.peek() == Some('>') {
            self.consume(1);
        }
        Some(Token::EndTag { name })
    }

    fn read_start_tag(&mut self) -> Token {
        self.consume(1);
        let name = self.read_name();
        let mut attributes = BTreeMap::new();
        let mut self_closing = false;

        loop {
            self.skip_whitespace();
            match self.peek() {
                None => break,
                Some('>') => {
                    self.consume(1);
                    break;
                }
                Some('/') if self.peek_next() == Some('>') => {
                    self.consume(2);
                    self_closing = true;
                    break;
                }
                _ => {
                    let attr_name = self.read_attribute_name();
                    if attr_name.is_empty() {
                        self.consume(1);
                        continue;
                    }
                    self.skip_whitespace();
                    let value = if self.peek() == Some('=') {
                        self.consume(1);
                        self.skip_whitespace();
                        self.read_attribute_value()
                    } else {
                        String::new()
                    };
                    attributes.entry(attr_name).or_insert(value);
                }
            }
        }

        Token::StartTag {
            name,
            attributes,
            self_closing,
        }
    }

    fn read_attribute_name(&mut self) -> String {
        let start = self.position;
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() || matches!(ch, '=' | '/' | '>' | '<' | '"' | '\'') {
                break;
            }
            self.consume(1);
        }
        self.input[start..self.position]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase()
    }

    fn read_attribute_value(&mut self) -> String {
        decode(&self.read_raw_attribute_value(), true)
    }

    fn read_raw_attribute_value(&mut self) -> String {
        match self.peek() {
            Some('"') | Some('\'') => {
                let quote = self.peek().unwrap();
                self.consume(1);
                let start = self.position;
                while self.position < self.input.len() && self.peek() != Some(quote) {
                    self.consume(1);
                }
                let value = self.input[start..self.position].iter().collect();
                if self.peek() == Some(quote) {
                    self.consume(1);
                }
                value
            }
            Some(_) => {
                let start = self.position;
                while self.peek().is_some_and(|ch| {
                    !ch.is_whitespace()
                        && ch != '>'
                        && !(ch == '/' && self.peek_next() == Some('>'))
                }) {
                    self.consume(1);
                }
                self.input[start..self.position].iter().collect::<String>()
            }
            None => String::new(),
        }
    }
}

fn is_name_start(ch: char) -> bool {
    ch.is_ascii_alphabetic()
}

fn is_name_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':')
}

fn is_raw_text(name: &str) -> bool {
    matches!(
        name,
        "script" | "style" | "xmp" | "iframe" | "noembed" | "noframes"
    )
}

fn is_escapable_raw_text(name: &str) -> bool {
    matches!(name, "title" | "textarea")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_doctype_and_tags() {
        let tokens = Tokenizer::new("<!doctype html><P>Hi</P>").tokenize();
        assert_eq!(
            tokens,
            vec![
                Token::Doctype {
                    name: "html".into(),
                },
                Token::StartTag {
                    name: "p".into(),
                    attributes: BTreeMap::new(),
                    self_closing: false,
                },
                Token::Text("Hi".into()),
                Token::EndTag { name: "p".into() },
            ]
        );
    }

    #[test]
    fn reads_attributes_and_self_closing_tags() {
        let tokens = Tokenizer::new("<img SRC='photo.png' alt=test />").tokenize();
        let mut attrs = BTreeMap::new();
        attrs.insert("src".into(), "photo.png".into());
        attrs.insert("alt".into(), "test".into());
        assert_eq!(
            tokens,
            vec![Token::StartTag {
                name: "img".into(),
                attributes: attrs,
                self_closing: true,
            }]
        );
    }

    #[test]
    fn reads_comments_and_unicode_text() {
        let tokens = Tokenizer::new("<!-- catatan -->Halo 世界").tokenize();
        assert_eq!(
            tokens,
            vec![
                Token::Comment(" catatan ".into()),
                Token::Text("Halo 世界".into())
            ]
        );
    }

    #[test]
    fn keeps_duplicate_attribute_first_value() {
        let tokens = Tokenizer::new("<div id='a' id='b'>").tokenize();
        let Token::StartTag { attributes, .. } = &tokens[0] else {
            panic!("token tag awal diharapkan");
        };
        assert_eq!(attributes.get("id").map(String::as_str), Some("a"));
    }

    #[test]
    fn decodes_references_in_text_and_attributes() {
        let tokens = Tokenizer::new("<a href='?a=1&amp;b=2&copy=3'>&lt;x&gt;</a>").tokenize();
        let Token::StartTag { attributes, .. } = &tokens[0] else {
            panic!("token tag awal diharapkan");
        };
        assert_eq!(
            attributes.get("href").map(String::as_str),
            Some("?a=1&b=2&copy=3")
        );
        assert_eq!(tokens[1], Token::Text("<x>".into()));
    }

    #[test]
    fn keeps_script_content_raw() {
        let tokens = Tokenizer::new("<script>if (a<b) x='&amp;</p>';</SCRIPT>").tokenize();
        assert_eq!(tokens[1], Token::Text("if (a<b) x='&amp;</p>';".into()));
        assert_eq!(
            tokens[2],
            Token::EndTag {
                name: "script".into()
            }
        );
        assert_eq!(tokens.len(), 3);
    }
}
