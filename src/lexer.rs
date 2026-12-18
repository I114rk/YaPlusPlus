use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Pos {
    pub line: usize,
    pub column: usize,
}

impl Pos {
    pub fn error(self, message: impl std::fmt::Display) -> String {
        format!("{}:{}: {message}", self.line, self.column)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Word,
    Number,
    String,
    Symbol,
    End,
}

#[derive(Clone)]
pub struct Token {
    pub pos: Pos,
    pub kind: Kind,
    pub text: String,
}

impl Token {
    pub fn symbol(&self) -> &str {
        match self.kind {
            Kind::Word | Kind::Symbol => &self.text,
            _ => "",
        }
    }
}

struct Scanner<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    pos: Pos,
}

impl Scanner<'_> {
    fn take(&mut self) -> Option<char> {
        let c = self.chars.next()?;
        if c == '\n' {
            self.pos.line += 1;
            self.pos.column = 1;
        } else {
            self.pos.column += 1;
        }
        Some(c)
    }

    fn peek(&mut self) -> Option<char> {
        self.chars.peek().copied()
    }

    fn string(&mut self, quote: char, start: Pos) -> Result<String, String> {
        let mut text = String::new();
        while let Some(c) = self.take() {
            match c {
                c if c == quote => return Ok(text),
                '\r' | '\n' => break,
                '\\' => text.push(match self.take() {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some('r') => '\r',
                    Some(c @ ('\\' | '"' | '\'')) => c,
                    Some(c) => {
                        return Err(self
                            .pos
                            .error(format!("неизвестная escape-последовательность \\{c}")));
                    }
                    None => break,
                }),
                _ => text.push(c),
            }
        }
        Err(start.error("строка не закрыта"))
    }
}

pub fn scan(source: &str) -> Result<Vec<Token>, String> {
    let mut s = Scanner {
        chars: source.trim_start_matches('\u{feff}').chars().peekable(),
        pos: Pos { line: 1, column: 1 },
    };
    let mut tokens = Vec::new();
    loop {
        let pos = s.pos;
        let Some(c) = s.take() else { break };
        let mut text = c.to_string();
        let kind = match c {
            c if c.is_whitespace() => continue,
            '/' if s.peek() == Some('/') => {
                while s.take().is_some_and(|c| c != '\n') {}
                continue;
            }
            '/' if s.peek() == Some('*') => {
                s.take();
                loop {
                    match s.take() {
                        None => return Err(pos.error("комментарий не закрыт")),
                        Some('*') if s.peek() == Some('/') => {
                            s.take();
                            break;
                        }
                        _ => {}
                    }
                }
                continue;
            }
            '"' | '\'' => {
                text = s.string(c, pos)?;
                Kind::String
            }
            c if c == '_' || c.is_alphabetic() => {
                while s.peek().is_some_and(|c| c == '_' || c.is_alphanumeric()) {
                    text.push(s.take().unwrap());
                }
                Kind::Word
            }
            c if c.is_ascii_digit() => {
                while s.peek().is_some_and(|c| c.is_ascii_digit()) {
                    text.push(s.take().unwrap());
                }
                if s.peek() == Some('.')
                    && s.chars.clone().nth(1).is_some_and(|c| c.is_ascii_digit())
                {
                    text.push(s.take().unwrap());
                    while s.peek().is_some_and(|c| c.is_ascii_digit()) {
                        text.push(s.take().unwrap());
                    }
                }
                Kind::Number
            }
            c if "(){}[],;.+-*/%!=<>&|".contains(c) => {
                if matches!(
                    (c, s.peek()),
                    (
                        '+' | '-' | '*' | '/' | '%' | '!' | '=' | '<' | '>',
                        Some('=')
                    ) | ('+', Some('+'))
                        | ('-', Some('-'))
                        | ('&', Some('&'))
                        | ('|', Some('|'))
                ) {
                    text.push(s.take().unwrap());
                }
                Kind::Symbol
            }
            _ => return Err(pos.error(format!("неожиданный символ «{c}»"))),
        };
        tokens.push(Token { pos, kind, text });
    }
    tokens.push(Token {
        pos: s.pos,
        kind: Kind::End,
        text: String::new(),
    });
    Ok(tokens)
}
