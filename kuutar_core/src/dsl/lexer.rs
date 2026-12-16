use crate::{Failure, Result};

#[derive(Copy, Clone)]
pub struct Token<'a> {
    pub text: &'a str,
    pub offset: usize,
}

pub fn position(source: &str, offset: usize) -> String {
    let prefix = &source[..offset];
    let line = prefix.bytes().filter(|b| *b == b'\n').count() + 1;
    let col = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
    format!("source[{line}:{col}]")
}

pub fn lex(source: &str) -> Result<Vec<Token<'_>>> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let first = bytes[i];
        i += 1;
        match first {
            b' ' | b'\t' | b'\r' | b'\n' => continue,
            b'/' if bytes.get(i) == Some(&b'/') => {
                i += source[i..].find('\n').unwrap_or(bytes.len() - i);
                continue;
            }
            b'/' if bytes.get(i) == Some(&b'*') => {
                i += 1;
                let end = source[i..].find("*/").ok_or_else(|| {
                    Failure::new("dsl", position(source, start), "unclosed comment")
                })?;
                i += end + 2;
                continue;
            }
            b'"' => loop {
                match bytes.get(i) {
                    Some(b'\\') => i += 2,
                    Some(b'"') => {
                        i += 1;
                        break;
                    }
                    Some(_) => i += 1,
                    None => {
                        return Err(Failure::new(
                            "dsl",
                            position(source, start),
                            "unclosed string",
                        ))
                    }
                }
            },
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                while bytes
                    .get(i)
                    .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
                {
                    i += 1;
                }
            }
            b'0'..=b'9' => {
                while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                if bytes.get(i) == Some(&b'.') {
                    i += 1;
                    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                        i += 1;
                    }
                }
                if matches!(bytes.get(i), Some(b'e' | b'E')) {
                    i += 1;
                    if matches!(bytes.get(i), Some(b'+' | b'-')) {
                        i += 1;
                    }
                    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                        i += 1;
                    }
                }
            }
            b'=' | b'<' | b'>' | b'!' if bytes.get(i) == Some(&b'=') => i += 1,
            b'&' | b'|' if bytes.get(i) == Some(&first) => i += 1,
            _ if b"()[]{}.,:+-*/^<>=@".contains(&first) => (),
            _ => {
                return Err(Failure::new(
                    "dsl",
                    position(source, start),
                    format!(
                        "unexpected character {}",
                        source[start..].chars().next().unwrap()
                    ),
                ))
            }
        }
        out.push(Token {
            text: &source[start..i],
            offset: start,
        });
    }
    out.push(Token {
        text: "",
        offset: bytes.len(),
    });
    Ok(out)
}
