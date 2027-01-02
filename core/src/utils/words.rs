//! What a double or triple click selects, shared with the text inputs of `yoru`.

pub fn word_at(text: &str, at: usize) -> (usize, usize) {
    let kind = |c: char| match c {
        '\n' => None,
        c if c.is_alphanumeric() || c == '_' => Some(2),
        c if c.is_whitespace() => Some(0),
        _ => Some(1),
    };
    let (head, tail) = text.split_at(at);
    let before = head.chars().next_back().and_then(kind);
    let Some(wanted) = before.max(tail.chars().next().and_then(kind)) else {
        return (at, at);
    };
    let same = |c: &char| kind(*c) == Some(wanted);
    let left: usize = head
        .chars()
        .rev()
        .take_while(same)
        .map(char::len_utf8)
        .sum();
    let right: usize = tail.chars().take_while(same).map(char::len_utf8).sum();
    (at - left, at + right)
}

pub fn block_at(text: &str, at: usize) -> (usize, usize) {
    let blank = |line: &str| line.trim().is_empty();
    let line_start = |end: usize| text[..end].rfind('\n').map_or(0, |i| i + 1);
    let line_end = |from: usize| text[from..].find('\n').map_or(text.len(), |i| from + i);

    let (mut from, mut to) = (line_start(at), line_end(at));
    if blank(&text[from..to]) {
        return (from, to);
    }
    while from > 0 {
        let above = line_start(from - 1);
        if blank(&text[above..from - 1]) {
            break;
        }
        from = above;
    }
    while to < text.len() {
        let below = line_end(to + 1);
        if blank(&text[to + 1..below]) {
            break;
        }
        to = below;
    }
    (from, to)
}

pub fn extend_words(first: (usize, usize), now: (usize, usize)) -> (usize, usize) {
    if now.0 < first.0 {
        (first.1, now.0)
    } else {
        (first.0, now.1.max(first.1))
    }
}
