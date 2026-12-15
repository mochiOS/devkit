use crate::{Error, Result};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Name,
    Number,
    String,
    Symbol,
    End,
}

#[derive(Clone, Copy)]
pub(super) struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
    line: usize,
}

pub(super) struct Tokens<'a> {
    name: &'a str,
    values: Vec<Token<'a>>,
    position: usize,
}

impl<'a> Tokens<'a> {
    pub fn new(name: &'a str, mut input: &'a str, includes: &[&str]) -> Result<Self> {
        if input.contains("\\\n")
            || input.contains("\\\r\n")
            || input.contains('\0')
            || input
                .as_bytes()
                .windows(3)
                .any(|bytes| bytes.starts_with(b"??") && b"=/\x27()!<>-".contains(&bytes[2]))
        {
            return Err(source_error(
                name,
                1,
                "unsupported source translation phase",
            ));
        }
        let mut values = Vec::new();
        let mut line = 1;
        let mut line_start = true;
        while !input.is_empty() {
            let bytes = input.as_bytes();
            let head = bytes[0];
            if head.is_ascii_whitespace() {
                if head == b'\n' {
                    line += 1;
                    line_start = true;
                }
                input = &input[1..];
                continue;
            }
            if input.starts_with("//") {
                input = &input[input.find('\n').unwrap_or(input.len())..];
                continue;
            }
            if let Some(comment) = input.strip_prefix("/*") {
                let end = comment
                    .find("*/")
                    .ok_or_else(|| source_error(name, line, "unterminated comment"))?;
                let lines = comment[..end].bytes().filter(|byte| *byte == b'\n').count();
                line += lines;
                line_start |= lines != 0;
                input = &comment[end + 2..];
                continue;
            }
            if line_start && head == b'#' {
                let end = input.find('\n').unwrap_or(input.len());
                let directive = input[1..end].trim();
                let header = directive.strip_prefix("include").map(str::trim_start);
                if !header.is_some_and(|header| includes.contains(&header)) {
                    return Err(source_error(
                        name,
                        line,
                        "unsupported preprocessor directive",
                    ));
                }
                input = &input[end..];
                line_start = false;
                continue;
            }
            line_start = false;
            let (kind, len) = match head {
                b'A'..=b'Z' | b'a'..=b'z' | b'_' => (
                    Kind::Name,
                    bytes.iter().take_while(|byte| is_name_byte(**byte)).count(),
                ),
                b'0'..=b'9' => (
                    Kind::Number,
                    bytes.iter().take_while(|byte| is_name_byte(**byte)).count(),
                ),
                b'"' => {
                    let end = input[1..]
                        .find('"')
                        .ok_or_else(|| source_error(name, line, "unterminated string"))?;
                    if !bytes[1..end + 1]
                        .iter()
                        .all(|b| b.is_ascii_graphic() && *b != b'\\' || *b == b' ')
                    {
                        return Err(source_error(name, line, "unsupported string literal"));
                    }
                    (Kind::String, end + 2)
                }
                b':' | b'-' | b'=' | b'!' | b'<' | b'>' | b'&' | b'|' | b'+' | b'*' | b'/'
                | b'%' | b'@' | b'.' | b',' | b';' | b'(' | b')' | b'{' | b'}' | b'[' | b']' => {
                    let pair = input.get(..2).unwrap_or("");
                    let len = if matches!(
                        pair,
                        "::" | "->"
                            | "=="
                            | "!="
                            | "<="
                            | ">="
                            | "&&"
                            | "||"
                            | "++"
                            | "--"
                            | "<<"
                            | ">>"
                            | "+="
                            | "-="
                            | "*="
                            | "/="
                            | "%="
                            | "&="
                            | "|="
                    ) {
                        2
                    } else {
                        1
                    };
                    (Kind::Symbol, len)
                }
                _ => return Err(source_error(name, line, "unsupported source character")),
            };
            let text = &input[..len];
            let text = if kind == Kind::String {
                &text[1..len - 1]
            } else {
                text
            };
            values.push(Token { kind, text, line });
            input = &input[len..];
        }
        values.push(Token {
            kind: Kind::End,
            text: "",
            line,
        });
        Ok(Self {
            name,
            values,
            position: 0,
        })
    }

    pub fn peek(&self) -> Token<'a> {
        self.values[self.position]
    }

    pub fn next(&mut self) -> Token<'a> {
        let token = self.peek();
        if token.kind != Kind::End {
            self.position += 1;
        }
        token
    }

    pub fn at(&self, symbol: &str) -> bool {
        let token = self.peek();
        matches!(token.kind, Kind::Name | Kind::Symbol) && token.text == symbol
    }

    pub fn eat(&mut self, symbol: &str) -> bool {
        if self.at(symbol) {
            self.next();
            true
        } else {
            false
        }
    }

    pub fn expect(&mut self, symbol: &str) -> Result<()> {
        if self.eat(symbol) {
            Ok(())
        } else {
            Err(self.error(&format!("expected '{symbol}'")))
        }
    }

    pub fn identifier(&mut self) -> Result<&'a str> {
        let token = self.peek();
        if token.kind != Kind::Name || token.text.len() > 255 {
            return Err(self.error("expected an ASCII identifier"));
        }
        Ok(self.next().text)
    }

    pub fn qualified(&mut self) -> Result<String> {
        let mut name = if self.eat("::") {
            "::".to_owned()
        } else {
            String::new()
        };
        name.push_str(self.identifier()?);
        while self.eat("::") {
            name.push_str("::");
            name.push_str(self.identifier()?);
            if name.len() > 255 {
                return Err(self.error("qualified name exceeds 255 bytes"));
            }
        }
        Ok(name)
    }

    pub fn error(&self, detail: &str) -> Error {
        source_error(self.name, self.peek().line, detail)
    }
}

pub(super) fn valid_qualified(name: &str) -> bool {
    name.len() <= 255
        && name.strip_prefix("::").is_some_and(|name| {
            name.split("::").all(|part| {
                part.as_bytes()
                    .first()
                    .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
                    && part.bytes().all(is_name_byte)
            })
        })
}

pub(super) fn integer(text: &str) -> Option<u64> {
    let (radix, digits) =
        if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            (16, digits)
        } else if text.len() > 1 && text.starts_with('0') {
            (8, text)
        } else {
            (10, text)
        };
    u64::from_str_radix(digits, radix).ok()
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn source_error(name: &str, line: usize, detail: &str) -> Error {
    Error::Source(format!("{name}:{line}: {detail}"))
}

pub(super) fn reserved_c_name(name: &str) -> bool {
    matches!(
        name,
        "auto"
            | "break"
            | "case"
            | "char"
            | "const"
            | "continue"
            | "default"
            | "do"
            | "double"
            | "else"
            | "enum"
            | "extern"
            | "float"
            | "for"
            | "goto"
            | "if"
            | "inline"
            | "int"
            | "long"
            | "register"
            | "restrict"
            | "return"
            | "short"
            | "signed"
            | "sizeof"
            | "static"
            | "struct"
            | "switch"
            | "typedef"
            | "union"
            | "unsigned"
            | "void"
            | "volatile"
            | "while"
            | "bool"
            | "true"
            | "false"
    ) || name.starts_with("__")
        || name
            .strip_prefix('_')
            .and_then(|tail| tail.as_bytes().first())
            .is_some_and(u8::is_ascii_uppercase)
}
