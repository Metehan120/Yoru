//! Colors Rust source for the Code tab. Enough for the short examples, not a parser.

use yoru_core::utils::{Color, Span};

const KEYWORDS: [&str; 12] = [
    "pub", "fn", "use", "let", "mut", "move", "if", "else", "for", "in", "return", "struct",
];

pub fn spans(source: &str, plain: Color, faint: Color) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut rest = source;
    while let Some(first) = rest.chars().next() {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let (len, color) = if rest.starts_with("//") {
            (rest.find('\n').unwrap_or(rest.len()), faint)
        } else if first == '"' {
            let mut escaped = false;
            let end = rest.char_indices().skip(1).find(|&(_, c)| {
                let ends = c == '"' && !escaped;
                escaped = c == '\\' && !escaped;
                ends
            });
            (end.map_or(rest.len(), |(i, _)| i + 1), Color::hex(0x4FA66A))
        } else if word(first) {
            let len = rest.find(|c| !word(c) && c != '.').unwrap_or(rest.len());
            // a point is only part of a number
            let len = if first.is_ascii_digit() {
                len
            } else {
                rest[..len].find('.').unwrap_or(len)
            };
            let token = &rest[..len];
            let color = if KEYWORDS.contains(&token) {
                Color::hex(0xB56AD6)
            } else if first.is_ascii_digit() {
                Color::hex(0xD98E3B)
            } else if first.is_uppercase() {
                Color::hex(0x3D96C4)
            } else if rest[len..].starts_with('(') {
                Color::hex(0x5B7FE0)
            } else {
                plain
            };
            (len, color)
        } else {
            (first.len_utf8(), plain)
        };
        spans.push(Span {
            color: Some(color),
            ..Span::new(&rest[..len])
        });
        rest = &rest[len..];
    }
    spans
}
