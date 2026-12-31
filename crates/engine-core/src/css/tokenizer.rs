//! Tokenizer CSS tahap awal.
//!
//! Implementasi ini mencakup token umum untuk stylesheet, tetapi belum
//! menerapkan seluruh algoritma CSS Syntax Level 3.

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Whitespace,
    Ident(String),
    Function(String),
    AtKeyword(String),
    Hash(String),
    String(String),
    Number {
        repr: String,
        value: f64,
    },
    Percentage {
        repr: String,
        value: f64,
    },
    Dimension {
        repr: String,
        value: f64,
        unit: String,
    },
    Colon,
    Semicolon,
    Comma,
    OpenCurly,
    CloseCurly,
    OpenParen,
    CloseParen,
    OpenBracket,
    CloseBracket,
    Delim(char),
}

/// Tokenizer CSS sederhana berbasis karakter Unicode.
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

        while let Some(ch) = self.peek(0) {
            if ch.is_whitespace() {
                self.consume_while(char::is_whitespace);
                tokens.push(Token::Whitespace);
                continue;
            }

            if ch == '/' && self.peek(1) == Some('*') {
                self.consume_comment();
                continue;
            }

            if ch == '"' || ch == '\'' {
                tokens.push(Token::String(self.consume_string(ch)));
                continue;
            }

            if ch == '@' && self.would_start_identifier(1) {
                self.advance();
                tokens.push(Token::AtKeyword(self.consume_identifier()));
                continue;
            }

            if ch == '#' && self.peek(1).is_some_and(is_name_char) {
                self.advance();
                tokens.push(Token::Hash(self.consume_name()));
                continue;
            }

            if self.would_start_number() {
                tokens.push(self.consume_numeric());
                continue;
            }

            if self.would_start_identifier(0) {
                let name = self.consume_identifier();
                if self.peek(0) == Some('(') {
                    self.advance();
                    tokens.push(Token::Function(name));
                } else {
                    tokens.push(Token::Ident(name));
                }
                continue;
            }

            self.advance();
            tokens.push(match ch {
                ':' => Token::Colon,
                ';' => Token::Semicolon,
                ',' => Token::Comma,
                '{' => Token::OpenCurly,
                '}' => Token::CloseCurly,
                '(' => Token::OpenParen,
                ')' => Token::CloseParen,
                '[' => Token::OpenBracket,
                ']' => Token::CloseBracket,
                other => Token::Delim(other),
            });
        }

        tokens
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.input.get(self.position + offset).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.peek(0)?;
        self.position += 1;
        Some(ch)
    }

    fn consume_while(&mut self, predicate: impl Fn(char) -> bool) -> String {
        let mut result = String::new();
        while let Some(ch) = self.peek(0) {
            if !predicate(ch) {
                break;
            }
            result.push(ch);
            self.advance();
        }
        result
    }

    fn consume_comment(&mut self) {
        self.advance();
        self.advance();
        while self.peek(0).is_some() {
            if self.peek(0) == Some('*') && self.peek(1) == Some('/') {
                self.advance();
                self.advance();
                break;
            }
            self.advance();
        }
    }

    fn consume_string(&mut self, quote: char) -> String {
        self.advance();
        let mut result = String::new();

        while let Some(ch) = self.peek(0) {
            if ch == quote {
                self.advance();
                break;
            }
            if ch == '\\' {
                self.advance();
                if let Some(escaped) = self.advance() {
                    result.push(escaped);
                }
                continue;
            }
            if ch == '\n' || ch == '\r' || ch == '\u{000c}' {
                break;
            }
            result.push(ch);
            self.advance();
        }

        result
    }

    fn would_start_identifier(&self, offset: usize) -> bool {
        match self.peek(offset) {
            Some('-') => match self.peek(offset + 1) {
                Some(next) => is_name_start(next) || next == '-',
                None => false,
            },
            Some(ch) => is_name_start(ch),
            None => false,
        }
    }

    fn consume_identifier(&mut self) -> String {
        self.consume_name()
    }

    fn consume_name(&mut self) -> String {
        self.consume_while(is_name_char)
    }

    fn would_start_number(&self) -> bool {
        match (self.peek(0), self.peek(1), self.peek(2)) {
            (Some('+') | Some('-'), Some(next), _) if next.is_ascii_digit() => true,
            (Some('+') | Some('-'), Some('.'), Some(next)) => next.is_ascii_digit(),
            (Some('.'), Some(next), _) => next.is_ascii_digit(),
            (Some(next), _, _) => next.is_ascii_digit(),
            _ => false,
        }
    }

    fn consume_numeric(&mut self) -> Token {
        let start = self.position;

        if matches!(self.peek(0), Some('+') | Some('-')) {
            self.advance();
        }

        self.consume_while(|ch| ch.is_ascii_digit());

        if self.peek(0) == Some('.') && self.peek(1).is_some_and(|ch| ch.is_ascii_digit()) {
            self.advance();
            self.consume_while(|ch| ch.is_ascii_digit());
        }

        if matches!(self.peek(0), Some('e') | Some('E')) {
            let exponent_offset = if matches!(self.peek(1), Some('+') | Some('-')) {
                2
            } else {
                1
            };
            if self
                .peek(exponent_offset)
                .is_some_and(|ch| ch.is_ascii_digit())
            {
                self.advance();
                if matches!(self.peek(0), Some('+') | Some('-')) {
                    self.advance();
                }
                self.consume_while(|ch| ch.is_ascii_digit());
            }
        }

        let repr: String = self.input[start..self.position].iter().collect();
        let value = repr.parse::<f64>().unwrap_or(0.0);

        if self.peek(0) == Some('%') {
            self.advance();
            return Token::Percentage { repr, value };
        }

        if self.would_start_identifier(0) {
            let unit = self.consume_identifier();
            return Token::Dimension { repr, value, unit };
        }

        Token::Number { repr, value }
    }
}

fn is_name_start(ch: char) -> bool {
    ch.is_ascii_alphabetic()
        || ch == '_'
        || (!ch.is_ascii() && !ch.is_whitespace() && !ch.is_control())
}

fn is_name_char(ch: char) -> bool {
    is_name_start(ch) || ch.is_ascii_digit() || ch == '-'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_basic_rule() {
        let tokens = Tokenizer::new("p { color: red; }").tokenize();
        assert_eq!(
            tokens,
            vec![
                Token::Ident("p".into()),
                Token::Whitespace,
                Token::OpenCurly,
                Token::Whitespace,
                Token::Ident("color".into()),
                Token::Colon,
                Token::Whitespace,
                Token::Ident("red".into()),
                Token::Semicolon,
                Token::Whitespace,
                Token::CloseCurly,
            ]
        );
    }

    #[test]
    fn tokenizes_at_keyword_hash_and_function() {
        let tokens = Tokenizer::new("@media #main rgb(1, 2, 3)").tokenize();
        assert_eq!(
            tokens,
            vec![
                Token::AtKeyword("media".into()),
                Token::Whitespace,
                Token::Hash("main".into()),
                Token::Whitespace,
                Token::Function("rgb".into()),
                Token::Number {
                    repr: "1".into(),
                    value: 1.0
                },
                Token::Comma,
                Token::Whitespace,
                Token::Number {
                    repr: "2".into(),
                    value: 2.0
                },
                Token::Comma,
                Token::Whitespace,
                Token::Number {
                    repr: "3".into(),
                    value: 3.0
                },
                Token::CloseParen,
            ]
        );
    }

    #[test]
    fn tokenizes_numbers_percentages_and_dimensions() {
        let tokens = Tokenizer::new("12 -2.5 1e2 50% 2.25rem").tokenize();
        assert_eq!(
            tokens,
            vec![
                Token::Number {
                    repr: "12".into(),
                    value: 12.0
                },
                Token::Whitespace,
                Token::Number {
                    repr: "-2.5".into(),
                    value: -2.5
                },
                Token::Whitespace,
                Token::Number {
                    repr: "1e2".into(),
                    value: 100.0
                },
                Token::Whitespace,
                Token::Percentage {
                    repr: "50".into(),
                    value: 50.0
                },
                Token::Whitespace,
                Token::Dimension {
                    repr: "2.25".into(),
                    value: 2.25,
                    unit: "rem".into()
                },
            ]
        );
    }

    #[test]
    fn removes_comments_and_preserves_unicode_strings() {
        let tokens = Tokenizer::new("/* catatan */ content: \"Halo 世界\";").tokenize();
        assert_eq!(
            tokens,
            vec![
                Token::Whitespace,
                Token::Ident("content".into()),
                Token::Colon,
                Token::Whitespace,
                Token::String("Halo 世界".into()),
                Token::Semicolon,
            ]
        );
    }

    #[test]
    fn tokenizes_custom_properties_and_delimiters() {
        let tokens = Tokenizer::new("--warna: #abc; @").tokenize();
        assert_eq!(
            tokens,
            vec![
                Token::Ident("--warna".into()),
                Token::Colon,
                Token::Whitespace,
                Token::Hash("abc".into()),
                Token::Semicolon,
                Token::Whitespace,
                Token::Delim('@'),
            ]
        );
    }

    #[test]
    fn handles_unterminated_comment() {
        let tokens = Tokenizer::new("a/* belum selesai").tokenize();
        assert_eq!(tokens, vec![Token::Ident("a".into())]);
    }
}
