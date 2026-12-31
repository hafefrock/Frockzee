//! Parser CSS tahap awal.
//!
//! Parser ini membangun AST sederhana untuk qualified rules, declarations,
//! dan at-rules. Token nilai deklarasi serta isi blok at-rule dipertahankan
//! sebagai token agar pemrosesan lanjutan dapat dilakukan oleh modul lain.

use super::tokenizer::{Token, Tokenizer};

#[derive(Debug, Clone, PartialEq)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    Qualified(QualifiedRule),
    At(AtRule),
}

#[derive(Debug, Clone, PartialEq)]
pub struct QualifiedRule {
    /// Token selector/prelude; parsing selector dilakukan pada tahap berikutnya.
    pub prelude: Vec<Token>,
    pub declarations: Vec<Declaration>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    pub name: String,
    /// Nilai disimpan sebagai token, belum dihitung atau divalidasi.
    pub value: Vec<Token>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtRule {
    pub name: String,
    pub prelude: Vec<Token>,
    /// None untuk at-rule yang diakhiri titik koma atau EOF.
    /// Some berisi token isi blok tanpa kurung kurawal pembungkus.
    pub block: Option<Vec<Token>>,
}

/// Mem-tokenisasi dan mem-parsing stylesheet CSS menjadi AST awal.
pub fn parse_stylesheet(input: &str) -> Stylesheet {
    Parser::new(Tokenizer::new(input).tokenize()).parse()
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }

    fn parse(mut self) -> Stylesheet {
        let mut rules = Vec::new();

        while self.position < self.tokens.len() {
            self.skip_whitespace();
            if self.position >= self.tokens.len() {
                break;
            }

            if matches!(self.peek(), Some(Token::AtKeyword(_))) {
                if let Some(rule) = self.parse_at_rule() {
                    rules.push(Rule::At(rule));
                }
            } else if let Some(rule) = self.parse_qualified_rule() {
                rules.push(Rule::Qualified(rule));
            } else {
                self.recover_to_rule_boundary();
            }
        }

        Stylesheet { rules }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn advance(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.position)?.clone();
        self.position += 1;
        Some(token)
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(Token::Whitespace)) {
            self.position += 1;
        }
    }

    fn parse_at_rule(&mut self) -> Option<AtRule> {
        let name = match self.advance()? {
            Token::AtKeyword(name) => name,
            _ => return None,
        };
        let mut prelude = Vec::new();

        loop {
            match self.peek() {
                Some(Token::Semicolon) => {
                    self.position += 1;
                    return Some(AtRule {
                        name,
                        prelude: trim_whitespace(prelude),
                        block: None,
                    });
                }
                Some(Token::OpenCurly) => {
                    self.position += 1;
                    let block = self.consume_block();
                    return Some(AtRule {
                        name,
                        prelude: trim_whitespace(prelude),
                        block: Some(block),
                    });
                }
                Some(token) => {
                    prelude.push(token.clone());
                    self.position += 1;
                }
                None => {
                    return Some(AtRule {
                        name,
                        prelude: trim_whitespace(prelude),
                        block: None,
                    });
                }
            }
        }
    }

    fn consume_block(&mut self) -> Vec<Token> {
        let mut contents = Vec::new();
        let mut depth = 1usize;

        while let Some(token) = self.advance() {
            match token {
                Token::OpenCurly => {
                    depth += 1;
                    contents.push(Token::OpenCurly);
                }
                Token::CloseCurly => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    contents.push(Token::CloseCurly);
                }
                other => contents.push(other),
            }
        }

        contents
    }

    fn parse_qualified_rule(&mut self) -> Option<QualifiedRule> {
        let mut prelude = Vec::new();

        loop {
            match self.peek() {
                Some(Token::OpenCurly) => {
                    self.position += 1;
                    let declarations = self.parse_declarations();
                    return Some(QualifiedRule {
                        prelude: trim_whitespace(prelude),
                        declarations,
                    });
                }
                Some(Token::CloseCurly) | Some(Token::Semicolon) => {
                    self.recover_to_rule_boundary();
                    return None;
                }
                Some(token) => {
                    prelude.push(token.clone());
                    self.position += 1;
                }
                None => return None,
            }
        }
    }

    fn parse_declarations(&mut self) -> Vec<Declaration> {
        let mut declarations = Vec::new();

        loop {
            self.skip_whitespace();
            while matches!(self.peek(), Some(Token::Semicolon)) {
                self.position += 1;
                self.skip_whitespace();
            }

            match self.peek() {
                Some(Token::CloseCurly) => {
                    self.position += 1;
                    break;
                }
                None => break,
                _ => {}
            }

            let start = self.position;
            let name = match self.advance() {
                Some(Token::Ident(name)) => name,
                _ => {
                    self.recover_declaration();
                    if self.position == start {
                        self.position += 1;
                    }
                    continue;
                }
            };

            self.skip_whitespace();
            if !matches!(self.peek(), Some(Token::Colon)) {
                self.recover_declaration();
                continue;
            }
            self.position += 1;

            let value = self.consume_declaration_value();
            if !value.is_empty() {
                declarations.push(Declaration {
                    name,
                    value: trim_whitespace(value),
                });
            }
        }

        declarations
    }

    fn consume_declaration_value(&mut self) -> Vec<Token> {
        let mut value = Vec::new();
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;

        while let Some(token) = self.peek() {
            if paren_depth == 0
                && bracket_depth == 0
                && matches!(token, Token::Semicolon | Token::CloseCurly)
            {
                break;
            }

            let token = self.advance().expect("token exists");
            match token {
                Token::Function(_) | Token::OpenParen => {
                    paren_depth += 1;
                    value.push(token);
                }
                Token::CloseParen => {
                    paren_depth = paren_depth.saturating_sub(1);
                    value.push(Token::CloseParen);
                }
                Token::OpenBracket => {
                    bracket_depth += 1;
                    value.push(Token::OpenBracket);
                }
                Token::CloseBracket => {
                    bracket_depth = bracket_depth.saturating_sub(1);
                    value.push(Token::CloseBracket);
                }
                other => value.push(other),
            }
        }

        if matches!(self.peek(), Some(Token::Semicolon)) {
            self.position += 1;
        }

        value
    }

    fn recover_declaration(&mut self) {
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;

        while let Some(token) = self.peek() {
            if paren_depth == 0
                && bracket_depth == 0
                && matches!(token, Token::Semicolon | Token::CloseCurly)
            {
                if matches!(token, Token::Semicolon) {
                    self.position += 1;
                }
                break;
            }

            match self.advance() {
                Some(Token::Function(_)) | Some(Token::OpenParen) => paren_depth += 1,
                Some(Token::CloseParen) => paren_depth = paren_depth.saturating_sub(1),
                Some(Token::OpenBracket) => bracket_depth += 1,
                Some(Token::CloseBracket) => bracket_depth = bracket_depth.saturating_sub(1),
                _ => {}
            }
        }
    }

    fn recover_to_rule_boundary(&mut self) {
        while let Some(token) = self.advance() {
            if matches!(token, Token::Semicolon | Token::CloseCurly) {
                break;
            }
        }
    }
}

fn trim_whitespace(mut tokens: Vec<Token>) -> Vec<Token> {
    while matches!(tokens.first(), Some(Token::Whitespace)) {
        tokens.remove(0);
    }
    while matches!(tokens.last(), Some(Token::Whitespace)) {
        tokens.pop();
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_qualified_rule_and_declarations() {
        let sheet = parse_stylesheet("p { color: red; margin: 0 1px; }");
        let Rule::Qualified(rule) = &sheet.rules[0] else {
            panic!("expected qualified rule");
        };

        assert_eq!(rule.prelude, vec![Token::Ident("p".into())]);
        assert_eq!(rule.declarations.len(), 2);
        assert_eq!(rule.declarations[0].name, "color");
        assert_eq!(rule.declarations[0].value, vec![Token::Ident("red".into())]);
        assert_eq!(rule.declarations[1].name, "margin");
        assert_eq!(
            rule.declarations[1].value,
            vec![
                Token::Number {
                    repr: "0".into(),
                    value: 0.0,
                },
                Token::Whitespace,
                Token::Dimension {
                    repr: "1".into(),
                    value: 1.0,
                    unit: "px".into(),
                },
            ]
        );
    }

    #[test]
    fn preserves_function_tokens_inside_declaration_values() {
        let sheet = parse_stylesheet("a { color: rgb(1, 2, 3); }");
        let Rule::Qualified(rule) = &sheet.rules[0] else {
            panic!("expected qualified rule");
        };

        assert_eq!(
            rule.declarations[0].value,
            vec![
                Token::Function("rgb".into()),
                Token::Number {
                    repr: "1".into(),
                    value: 1.0,
                },
                Token::Comma,
                Token::Whitespace,
                Token::Number {
                    repr: "2".into(),
                    value: 2.0,
                },
                Token::Comma,
                Token::Whitespace,
                Token::Number {
                    repr: "3".into(),
                    value: 3.0,
                },
                Token::CloseParen,
            ]
        );
    }

    #[test]
    fn parses_at_rules_with_and_without_blocks() {
        let sheet = parse_stylesheet("@charset \"utf-8\"; @media screen { a { color: red; } }");
        assert_eq!(sheet.rules.len(), 2);

        let Rule::At(charset) = &sheet.rules[0] else {
            panic!("expected at-rule");
        };
        assert_eq!(charset.name, "charset");
        assert!(charset.block.is_none());

        let Rule::At(media) = &sheet.rules[1] else {
            panic!("expected at-rule");
        };
        assert_eq!(media.name, "media");
        assert!(media.block.is_some());
        assert!(!media.block.as_ref().unwrap().is_empty());
    }

    #[test]
    fn skips_invalid_declarations_and_continues() {
        let sheet = parse_stylesheet("a { : broken; color: blue; width 10px; height: 2px; }");
        let Rule::Qualified(rule) = &sheet.rules[0] else {
            panic!("expected qualified rule");
        };

        assert_eq!(rule.declarations.len(), 2);
        assert_eq!(rule.declarations[0].name, "color");
        assert_eq!(rule.declarations[1].name, "height");
    }

    #[test]
    fn parses_multiple_rules_and_keeps_selector_tokens() {
        let sheet =
            parse_stylesheet("#utama, .item:hover { display: block } span { color: green }");
        assert_eq!(sheet.rules.len(), 2);

        let Rule::Qualified(first) = &sheet.rules[0] else {
            panic!("expected qualified rule");
        };
        assert!(first.prelude.contains(&Token::Hash("utama".into())));
        assert!(first.prelude.contains(&Token::Comma));
        assert_eq!(first.declarations[0].name, "display");
    }
}
