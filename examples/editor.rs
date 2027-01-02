use std::{
    cell::RefCell,
    collections::HashMap,
    future::Future,
    path::PathBuf,
    pin::Pin,
    rc::Rc,
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use yoru::unicode_segmentation::UnicodeSegmentation;
use yoru::{
    App, FrameHandle, NodeId, TaskId, Ui, clipboard,
    input::{DragPhase, Key, NamedKey, TextEvent},
    raw_elements::{frame::Frame, text},
    utils::{Color, Cursor, Font, Size, TextAlign, TextLayout, TextLine, Vec2},
};

const BG: Color = Color::hex(0x0F1014);
const PANEL: Color = Color::hex(0x181A20);
const LINE: Color = Color::hex(0x191B22);
const SELECTION: Color = Color::hex(0x35406B);
const CARET: Color = Color::hex(0xE6E8F0);
const PLAIN: Color = Color::hex(0xD5D8E3);
const MUTED: Color = Color::hex(0x666A7A);
const KEYWORD: Color = Color::hex(0xC792EA);
const TYPE: Color = Color::hex(0xFFCB6B);
const CALL: Color = Color::hex(0x82AAFF);
const STRING: Color = Color::hex(0xC3E88D);
const NUMBER: Color = Color::hex(0xF78C6C);
const COMMENT: Color = Color::hex(0x6B7280);
const THUMB: Color = Color::rgba(255, 255, 255, 60);
const THUMB_HELD: Color = Color::rgba(255, 255, 255, 110);
const CLEAR: Color = Color::rgba(0, 0, 0, 0);

const FONT: f32 = 15.0;
const LINE_H: f32 = 22.0;
const GUTTER: f32 = 64.0;
const PAD: f32 = 8.0;
const STATUS_H: f32 = 28.0;
const BAR_W: f32 = 12.0;
const THUMB_MIN: f32 = 32.0;
const INDENT: &str = "    ";
const BLINK: Duration = Duration::from_millis(530);
const POLL: Duration = Duration::from_millis(50);

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Pos {
    line: usize,
    col: usize,
}

struct Edit {
    from: Pos,
    removed: String,
    inserted: String,
}

struct Buffer {
    lines: Vec<String>,
    caret: Pos,
    anchor: Option<Pos>,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    modified: bool,
    warned: bool,
}

fn end_of(from: Pos, text: &str) -> Pos {
    match text.rsplit_once('\n') {
        Some((head, tail)) => Pos {
            line: from.line + head.matches('\n').count() + 1,
            col: tail.len(),
        },
        None => Pos {
            line: from.line,
            col: from.col + text.len(),
        },
    }
}

impl Buffer {
    fn new(text: &str) -> Self {
        Self {
            lines: text.split('\n').map(str::to_string).collect(),
            caret: Pos { line: 0, col: 0 },
            anchor: None,
            undo: Vec::new(),
            redo: Vec::new(),
            modified: false,
            warned: false,
        }
    }

    fn selection(&self) -> Option<(Pos, Pos)> {
        let anchor = self.anchor.filter(|&a| a != self.caret)?;
        Some((anchor.min(self.caret), anchor.max(self.caret)))
    }

    fn text(&self, from: Pos, to: Pos) -> String {
        if from.line == to.line {
            return self.lines[from.line][from.col..to.col].to_string();
        }
        let mut out = self.lines[from.line][from.col..].to_string();
        for line in &self.lines[from.line + 1..to.line] {
            out.push('\n');
            out.push_str(line);
        }
        out.push('\n');
        out.push_str(&self.lines[to.line][..to.col]);
        out
    }

    fn splice(&mut self, from: Pos, to: Pos, text: &str) -> Pos {
        let tail = self.lines[to.line][to.col..].to_string();
        let mut joined = self.lines[from.line][..from.col].to_string();
        joined.push_str(text);
        joined.push_str(&tail);
        self.lines
            .splice(from.line..=to.line, joined.split('\n').map(str::to_string));
        end_of(from, text)
    }

    fn replace(&mut self, from: Pos, to: Pos, text: &str) {
        let removed = self.text(from, to);
        if removed.is_empty() && text.is_empty() {
            return;
        }
        self.caret = self.splice(from, to, text);
        self.anchor = None;
        self.redo.clear();
        self.modified = true;
        self.warned = false;

        let typing = removed.is_empty() && text.chars().count() == 1 && !text.trim().is_empty();
        if typing
            && let Some(last) = self.undo.last_mut()
            && last.removed.is_empty()
            && !last.inserted.ends_with(char::is_whitespace)
            && end_of(last.from, &last.inserted) == from
        {
            last.inserted.push_str(text);
            return;
        }
        self.undo.push(Edit {
            from,
            removed,
            inserted: text.to_string(),
        });
    }

    fn insert(&mut self, text: &str) {
        let (from, to) = self.selection().unwrap_or((self.caret, self.caret));
        self.replace(from, to, text);
    }

    fn undo(&mut self) {
        if let Some(edit) = self.undo.pop() {
            let end = end_of(edit.from, &edit.inserted);
            self.caret = self.splice(edit.from, end, &edit.removed);
            self.anchor = None;
            self.modified = true;
            self.warned = false;
            self.redo.push(edit);
        }
    }

    fn redo(&mut self) {
        if let Some(edit) = self.redo.pop() {
            let end = end_of(edit.from, &edit.removed);
            self.caret = self.splice(edit.from, end, &edit.inserted);
            self.anchor = None;
            self.modified = true;
            self.warned = false;
            self.undo.push(edit);
        }
    }

    fn left(&self, at: Pos, word: bool) -> Pos {
        if at.col == 0 {
            if at.line == 0 {
                return at;
            }
            let line = at.line - 1;
            let col = self.lines[line].len();
            return Pos { line, col };
        }
        let head = &self.lines[at.line][..at.col];
        let col = if word {
            let trimmed = head.trim_end();
            let kind = trimmed.chars().next_back().map(is_word);
            trimmed
                .trim_end_matches(|c: char| Some(is_word(c)) == kind && !c.is_whitespace())
                .len()
        } else {
            head.grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i)
        };
        Pos { col, ..at }
    }

    fn right(&self, at: Pos, word: bool) -> Pos {
        let line = &self.lines[at.line];
        if at.col == line.len() {
            if at.line + 1 == self.lines.len() {
                return at;
            }
            return Pos {
                line: at.line + 1,
                col: 0,
            };
        }
        let tail = &line[at.col..];
        let col = if word {
            let trimmed = tail.trim_start();
            let kind = trimmed.chars().next().map(is_word);
            let rest = trimmed
                .trim_start_matches(|c: char| Some(is_word(c)) == kind && !c.is_whitespace());
            line.len() - rest.len()
        } else {
            at.col + tail.graphemes(true).next().map_or(0, str::len)
        };
        Pos { col, ..at }
    }

    fn word_around(&self, at: Pos) -> (Pos, Pos) {
        let line = &self.lines[at.line];
        let start = line[..at.col].trim_end_matches(is_word).len();
        let end = line.len() - line[at.col..].trim_start_matches(is_word).len();
        (Pos { col: start, ..at }, Pos { col: end, ..at })
    }

    fn block_around(&self, line: usize) -> (Pos, Pos) {
        let blank = |l: &String| l.trim().is_empty();
        let (mut first, mut last) = (line, line);
        if !blank(&self.lines[line]) {
            while first > 0 && !blank(&self.lines[first - 1]) {
                first -= 1;
            }
            while last + 1 < self.lines.len() && !blank(&self.lines[last + 1]) {
                last += 1;
            }
        }
        let col = self.lines[last].len();
        (
            Pos {
                line: first,
                col: 0,
            },
            Pos { line: last, col },
        )
    }

    fn indent(&mut self, outdent: bool) {
        let selection = self.selection();
        if selection.is_none() && !outdent {
            let column = self.lines[self.caret.line][..self.caret.col]
                .chars()
                .count();
            self.insert(&INDENT[column % INDENT.len()..]);
            return;
        }

        let (from, to) = selection.unwrap_or((self.caret, self.caret));
        let last = if to.col == 0 && to.line > from.line {
            to.line - 1
        } else {
            to.line
        };
        let changed: Vec<String> = self.lines[from.line..=last]
            .iter()
            .map(|line| {
                if outdent {
                    let spaces = line.len() - line.trim_start_matches(' ').len();
                    line[spaces.min(INDENT.len())..].to_string()
                } else {
                    format!("{INDENT}{line}")
                }
            })
            .collect();

        let start = Pos {
            line: from.line,
            col: 0,
        };
        let end = Pos {
            line: last,
            col: self.lines[last].len(),
        };
        self.replace(start, end, &changed.join("\n"));
        if selection.is_some() {
            self.anchor = Some(start);
        }
    }

    fn newline(&mut self) {
        let (from, _) = self.selection().unwrap_or((self.caret, self.caret));
        let head = &self.lines[from.line][..from.col];
        let mut indent = head[..head.len() - head.trim_start().len()].to_string();
        if head.trim_end().ends_with(['{', '(', '[']) {
            indent.push_str(INDENT);
        }
        self.insert(&format!("\n{indent}"));
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn highlight(line: &str) -> Vec<(usize, usize, Color)> {
    let mut out: Vec<(usize, usize, Color)> = Vec::new();
    let mut at = 0;
    while let Some(c) = line[at..].chars().next() {
        let rest = &line[at..];
        let (len, color) = if rest.starts_with("//") {
            (rest.len(), COMMENT)
        } else if c == '"' {
            (quoted(rest, '"'), STRING)
        } else if c == '\'' && matches!(rest.chars().nth(2), Some('\'') | None) {
            (quoted(rest, '\''), STRING)
        } else if c == '\'' && rest[1..].starts_with('\\') {
            (quoted(rest, '\''), STRING)
        } else if c.is_ascii_digit() {
            let len = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            (len, NUMBER)
        } else if is_word(c) {
            let len = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            let word = &rest[..len];
            let color = if KEYWORDS.contains(&word) {
                KEYWORD
            } else if c.is_uppercase() {
                TYPE
            } else if rest[len..].starts_with(['(', '!']) {
                CALL
            } else {
                PLAIN
            };
            (len, color)
        } else {
            (c.len_utf8(), PLAIN)
        };

        match out.last_mut() {
            Some((_, end, last)) if last.get_color() == color.get_color() => *end = at + len,
            _ => out.push((at, at + len, color)),
        }
        at += len;
    }
    out
}

fn quoted(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (i, c) in text.char_indices().skip(1) {
        if c == quote && !escaped {
            return i + 1;
        }
        escaped = c == '\\' && !escaped;
    }
    text.len()
}

struct Editor {
    buffer: Buffer,
    path: Option<PathBuf>,
    crlf: bool,
    message: String,
    dialog: Option<(Receiver<Option<PathBuf>>, TaskId)>,
    discard: bool,
    grab: Option<f32>,
    size: Vec2,
    scroll: f64,
    max: f64,
    wrap: f32,
    /// How many characters fit on a wrapped row, for the scroll bar.
    per_row: usize,
    goal: Option<f32>,
    focused: bool,
    view: Option<FrameHandle>,
    caret: Option<FrameHandle>,
    typed: Instant,
    word: (Pos, Pos),
    layouts: HashMap<String, Rc<TextLayout>>,
    words: HashMap<String, Arc<String>>,
}

impl Editor {
    fn layout(&mut self, ui: &mut Ui, line: usize) -> Rc<TextLayout> {
        let width = (self.size.x() - GUTTER - BAR_W - 2.0 * PAD).max(40.0);
        if width != self.wrap {
            self.wrap = width;
            self.layouts.clear();
            if let Some(advance) = ui.text_width("0", FONT, Font::Monospace) {
                self.per_row = ((width / advance) as usize).max(1);
            }
        }
        let text = &self.buffer.lines[line];
        if let Some(layout) = self.layouts.get(text) {
            return layout.clone();
        }
        let Some(layout) = ui.text_layout(text, FONT, width, TextAlign::Left, Font::Monospace)
        else {
            return Rc::default();
        };
        if self.layouts.len() > 5_000 {
            self.layouts.clear();
        }
        let layout = Rc::new(layout);
        self.layouts.insert(text.clone(), layout.clone());
        layout
    }

    fn word(&mut self, text: &str) -> Arc<String> {
        if let Some(word) = self.words.get(text) {
            return word.clone();
        }
        if self.words.len() > 10_000 {
            self.words.clear();
        }
        let word = Arc::new(text.to_string());
        self.words.insert(text.to_string(), word.clone());
        word
    }

    fn place(&mut self, ui: &mut Ui, at: Pos) -> (f32, usize) {
        let layout = self.layout(ui, at.line);
        let row = layout.line_of(at.col);
        (layout.caret(at.col).0, row)
    }

    fn rows(&mut self, ui: &mut Ui, line: usize) -> usize {
        self.layout(ui, line).lines.len().max(1)
    }

    fn height(&mut self, ui: &mut Ui, line: usize) -> f32 {
        self.rows(ui, line) as f32 * LINE_H
    }

    fn col_at(&mut self, ui: &mut Ui, line: usize, row: usize, x: f32) -> usize {
        let layout = self.layout(ui, line);
        let Some(on) = layout.lines.get(row) else {
            return 0;
        };
        let col = layout.index_at(x, on.top + 1.0);
        match layout.lines.get(row + 1) {
            Some(next) if col >= next.start => self.buffer.lines[line][..next.start]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i),
            _ => col,
        }
    }

    fn top(&mut self, ui: &mut Ui) -> (usize, f32) {
        let line = (self.scroll as usize).min(self.buffer.lines.len() - 1);
        let part = (self.scroll - line as f64).clamp(0.0, 1.0) as f32;
        (line, part * self.height(ui, line))
    }

    fn position(&mut self, ui: &mut Ui, line: usize, offset: f32) -> f64 {
        line as f64 + (offset / self.height(ui, line)) as f64
    }

    fn scrolled(&mut self, ui: &mut Ui, line: usize, offset: f32) -> f64 {
        let (mut line, mut offset) = (line, offset);
        while offset < 0.0 && line > 0 {
            line -= 1;
            offset += self.height(ui, line);
        }
        while line + 1 < self.buffer.lines.len() && offset >= self.height(ui, line) {
            offset -= self.height(ui, line);
            line += 1;
        }
        self.position(ui, line, offset.max(0.0))
    }

    fn page(&self) -> f32 {
        (self.size.y() - STATUS_H).max(LINE_H)
    }

    fn clamp_scroll(&mut self, ui: &mut Ui) {
        let half = self.page();
        let (mut line, mut below) = (self.buffer.lines.len(), 0.0);
        self.max = 0.0;
        while line > 0 {
            line -= 1;
            let height = self.height(ui, line);
            if below + height >= half {
                self.max = self.position(ui, line, below + height - half);
                break;
            }
            below += height;
        }
        self.scroll = self.scroll.clamp(0.0, self.max);
    }

    /// How many rows a line wraps to, from its length alone. Laying out the whole file to know
    /// exactly would be far too slow, and the scroll bar does not need to.
    fn estimated_rows(&self, line: usize) -> f64 {
        self.buffer.lines[line].len().div_ceil(self.per_row).max(1) as f64
    }

    /// The rows above a scroll position, which counts lines and the part of one.
    fn rows_above(&self, scroll: f64) -> f64 {
        let line = (scroll as usize).min(self.buffer.lines.len() - 1);
        let above: f64 = (0..line).map(|i| self.estimated_rows(i)).sum();
        above + (scroll - line as f64) * self.estimated_rows(line)
    }

    /// The other way around.
    fn scroll_at_row(&self, row: f64) -> f64 {
        let mut above = 0.0;
        for line in 0..self.buffer.lines.len() {
            let rows = self.estimated_rows(line);
            if above + rows > row {
                return line as f64 + (row - above) / rows;
            }
            above += rows;
        }
        self.buffer.lines.len() as f64
    }

    fn thumb(&self) -> Option<(f32, f32)> {
        if self.max <= 0.0 {
            return None;
        }
        let page = self.page();
        let shown = (page / LINE_H) as f64;
        let total = self.rows_above(self.max);
        let height = ((page as f64 * shown / (total + shown)) as f32)
            .max(THUMB_MIN)
            .min(page);
        let along = (self.rows_above(self.scroll) / total) as f32;
        Some((along * (page - height), height))
    }

    fn drag_thumb(&mut self, y: f32) {
        let (Some(grab), Some((_, height))) = (self.grab, self.thumb()) else {
            return;
        };
        let free = (self.page() - height).max(1.0);
        let along = ((y - grab) / free).clamp(0.0, 1.0) as f64;
        self.scroll = self
            .scroll_at_row(along * self.rows_above(self.max))
            .min(self.max);
    }

    fn reveal(&mut self, ui: &mut Ui) {
        let caret = self.buffer.caret;
        let row = self.place(ui, caret).1 as f32 * LINE_H;
        let (first, offset) = self.top(ui);
        if caret.line < first || (caret.line == first && row < offset) {
            self.scroll = self.position(ui, caret.line, row);
            return;
        }

        let page = self.page();
        if caret.line - first <= (page / LINE_H) as usize + 1 {
            let mut y = row - offset;
            for line in first..caret.line {
                y += self.height(ui, line);
            }
            if y + LINE_H <= page {
                return;
            }
        }
        self.scroll = self.scrolled(ui, caret.line, row + LINE_H - page);
    }

    fn at_point(&mut self, ui: &mut Ui, point: Vec2) -> Pos {
        let (mut line, offset) = self.top(ui);
        let mut y = (point.y() + offset).max(0.0);
        while line + 1 < self.buffer.lines.len() && y >= self.height(ui, line) {
            y -= self.height(ui, line);
            line += 1;
        }
        let row = ((y / LINE_H) as usize).min(self.rows(ui, line) - 1);
        let col = self.col_at(ui, line, row, point.x() - GUTTER - PAD);
        Pos { line, col }
    }

    fn vertical(&mut self, ui: &mut Ui, steps: isize) -> Pos {
        let at = self.buffer.caret;
        let (here, mut row) = self.place(ui, at);
        let x = *self.goal.get_or_insert(here);
        let mut line = at.line;
        for _ in 0..steps.unsigned_abs() {
            if steps < 0 {
                if row > 0 {
                    row -= 1;
                } else if line > 0 {
                    line -= 1;
                    row = self.rows(ui, line) - 1;
                } else {
                    return Pos { line, col: 0 };
                }
            } else if row + 1 < self.rows(ui, line) {
                row += 1;
            } else if line + 1 < self.buffer.lines.len() {
                line += 1;
                row = 0;
            } else {
                let col = self.buffer.lines[line].len();
                return Pos { line, col };
            }
        }
        let col = self.col_at(ui, line, row, x);
        Pos { line, col }
    }

    fn move_to(&mut self, to: Pos, select: bool) {
        self.buffer.anchor = select.then(|| self.buffer.anchor.unwrap_or(self.buffer.caret));
        self.buffer.caret = to;
    }

    fn copy(&self) {
        match self.buffer.selection() {
            Some((from, to)) => clipboard::set(&self.buffer.text(from, to)),
            None => clipboard::set(&format!("{}\n", self.buffer.lines[self.buffer.caret.line])),
        };
    }

    fn save_as(&mut self, path: PathBuf) {
        let old = self.path.replace(path);
        if !self.save() {
            self.path = old;
        }
    }

    fn save(&mut self) -> bool {
        let Some(path) = &self.path else {
            return false;
        };
        let text = self
            .buffer
            .lines
            .join(if self.crlf { "\r\n" } else { "\n" });
        match std::fs::write(path, text) {
            Ok(()) => {
                self.buffer.modified = false;
                self.message = "saved".to_string();
                true
            }
            Err(error) => {
                self.message = format!("could not save: {error}");
                false
            }
        }
    }

    fn open(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.crlf = text.contains("\r\n");
                self.buffer = Buffer::new(&text.replace("\r\n", "\n"));
                self.path = Some(path);
                self.scroll = 0.0;
                self.goal = None;
                self.message = "opened".to_string();
            }
            Err(error) => self.message = format!("could not open {}: {error}", path.display()),
        }
    }

    fn label(&mut self, ui: &mut Ui, text: &str, color: Color, at: Vec2, width: f32) {
        let mut label = text::RawText::new(
            String::new(),
            Size::Px(width),
            Size::Px(LINE_H),
            FONT,
            color,
        )
        .selectable(false)
        .font(Font::Monospace)
        .at(at);
        label.text = self.word(text);
        ui.text(label);
    }

    fn draw(&mut self, ui: &mut Ui) {
        let Some(view) = self.view else {
            return;
        };
        self.clamp_scroll(ui);
        let _ = ui.clear_children(view);

        let (width, height) = (self.size.x(), self.page());
        let (mut line, offset) = self.top(ui);
        let mut lines = Vec::new();
        let mut y = -offset;
        while y < height && line < self.buffer.lines.len() {
            lines.push((line, y));
            y += self.height(ui, line);
            line += 1;
        }

        ui.child_of(view, |ui| {
            let gutter = ui.frame(Frame::new(Size::Px(GUTTER), Size::Px(height), BG).clip(true));
            ui.child_of(gutter, |ui| {
                for &(line, y) in &lines {
                    let color = if line == self.buffer.caret.line {
                        PLAIN
                    } else {
                        MUTED
                    };
                    let at = Vec2::new(PAD, y);
                    self.label(ui, &(line + 1).to_string(), color, at, GUTTER - PAD);
                }
            });

            let code = ui.frame(
                Frame::new(Size::Px((width - GUTTER).max(0.0)), Size::Px(height), BG)
                    .at(Vec2::new(GUTTER, 0.0))
                    .clip(true),
            );
            ui.child_of(code, |ui| self.draw_code(ui, &lines));

            if let Some((y, thumb_height)) = self.thumb() {
                let mut track = Frame::new(Size::Px(BAR_W), Size::Px(height), CLEAR)
                    .at(Vec2::new(width - BAR_W, 0.0));
                track.geometry.layer = 4;
                let track = ui.frame(track);
                let _ = ui.change_cursor(track, Cursor::Normal);
                ui.child_of(track, |ui| {
                    let color = if self.grab.is_some() {
                        THUMB_HELD
                    } else {
                        THUMB
                    };
                    ui.frame(
                        Frame::new(Size::Px(BAR_W - 4.0), Size::Px(thumb_height), color)
                            .radius(4)
                            .at(Vec2::new(2.0, y)),
                    );
                });
            }

            let status = ui.frame(
                Frame::new(Size::Px(width), Size::Px(STATUS_H), PANEL).at(Vec2::new(0.0, height)),
            );
            ui.child_of(status, |ui| {
                let name = self
                    .path
                    .as_ref()
                    .map_or("untitled".to_string(), |p| p.display().to_string());
                let text = format!(
                    "{name}{}    Ln {}, Col {}    {}",
                    if self.buffer.modified { " *" } else { "" },
                    self.buffer.caret.line + 1,
                    self.buffer.lines[self.buffer.caret.line][..self.buffer.caret.col]
                        .chars()
                        .count()
                        + 1,
                    self.message,
                );
                self.label(ui, &text, MUTED, Vec2::new(PAD, 3.0), width);
            });
        });
    }

    fn draw_code(&mut self, ui: &mut Ui, lines: &[(usize, f32)]) {
        let page = self.page();
        let seen = |y: f32| y > -LINE_H && y < page;
        let caret = self.buffer.caret;
        let selection = self.buffer.selection();

        if selection.is_none()
            && let Some(&(_, top)) = lines.iter().find(|l| l.0 == caret.line)
        {
            let height = self.height(ui, caret.line);
            ui.frame(Frame::new(Size::Fill, Size::Px(height), LINE).at(Vec2::new(0.0, top)));
        }

        if let Some((from, to)) = selection {
            for &(line, top) in lines
                .iter()
                .filter(|l| (from.line..=to.line).contains(&l.0))
            {
                let layout = self.layout(ui, line);
                let start = if line == from.line { from.col } else { 0 };
                let end = if line == to.line {
                    to.col
                } else {
                    self.buffer.lines[line].len()
                };
                for (row, on) in layout.lines.iter().enumerate() {
                    let y = top + row as f32 * LINE_H;
                    let next = layout.lines.get(row + 1).map(|l| l.start);
                    let a = start.max(on.start);
                    let b = end.min(next.unwrap_or(usize::MAX));
                    let past = line < to.line && next.is_none();
                    if !seen(y) || (a >= b && !past) {
                        continue;
                    }
                    let x = x_in(on, a);
                    let width = x_in(on, b.max(a)) - x + if past { 6.0 } else { 0.0 };
                    ui.frame(
                        Frame::new(Size::Px(width), Size::Px(LINE_H), SELECTION)
                            .at(Vec2::new(PAD + x, y)),
                    );
                }
            }
        }

        for &(line, top) in lines {
            let layout = self.layout(ui, line);
            let text = self.buffer.lines[line].clone();
            let spans = highlight(&text);
            for (row, on) in layout.lines.iter().enumerate() {
                let y = top + row as f32 * LINE_H;
                if !seen(y) {
                    continue;
                }
                let end = layout.lines.get(row + 1).map_or(text.len(), |l| l.start);
                for &(from, to, color) in &spans {
                    let (a, b) = (from.max(on.start), to.min(end));
                    if a >= b || text[a..b].trim().is_empty() {
                        continue;
                    }
                    let part = text[a..b].trim_end();
                    let x = x_in(on, a);
                    let width = x_in(on, a + part.len()) - x + 4.0;
                    self.label(ui, part, color, Vec2::new(PAD + x, y + 1.0), width);
                }
            }
        }

        self.caret = None;
        if let Some(&(_, top)) = lines.iter().find(|l| l.0 == caret.line) {
            let (x, row) = self.place(ui, caret);
            let at = Vec2::new(PAD + x, top + row as f32 * LINE_H);
            if seen(at.y()) {
                self.caret = Some(
                    ui.frame(
                        Frame::new(Size::Px(2.0), Size::Px(LINE_H), CARET)
                            .at(at)
                            .visible(self.focused),
                    ),
                );
                ui.set_ime_area(Vec2::new(GUTTER + at.x(), at.y()), Vec2::new(2.0, LINE_H));
            }
        }
    }
}

fn x_in(line: &TextLine, index: usize) -> f32 {
    line.xs
        .iter()
        .take_while(|x| x.0 <= index)
        .last()
        .or(line.xs.first())
        .map_or(0.0, |x| x.1)
}

type Shared = Rc<RefCell<Editor>>;

fn load() -> Result<Editor, Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).map(PathBuf::from);
    let text = match &path {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(format!("{}: {error}", path.display()).into()),
        },
        None => String::new(),
    };
    let crlf = text.contains("\r\n");

    Ok(Editor {
        buffer: Buffer::new(&text.replace("\r\n", "\n")),
        path,
        crlf,
        message: String::new(),
        dialog: None,
        discard: false,
        grab: None,
        size: Vec2::ZERO,
        scroll: 0.0,
        max: 0.0,
        wrap: 0.0,
        per_row: 1,
        goal: None,
        focused: false,
        view: None,
        caret: None,
        typed: Instant::now(),
        word: (Pos { line: 0, col: 0 }, Pos { line: 0, col: 0 }),
        layouts: HashMap::new(),
        words: HashMap::new(),
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Dialog {
    Open,
    Save,
}

fn show_dialog(ui: &mut Ui, state: &Shared, e: &mut Editor, root: NodeId, kind: Dialog) {
    if kind == Dialog::Open && e.buffer.modified && !e.discard {
        e.discard = true;
        e.message = "unsaved changes, press Ctrl+O again to discard them".to_string();
        return;
    }
    e.discard = false;

    let title = match kind {
        Dialog::Open => "Open file",
        Dialog::Save => "Save file as",
    };
    let mut dialog = rfd::AsyncFileDialog::new().set_title(title);
    let current = e.path.as_ref().and_then(|p| std::path::absolute(p).ok());
    if let Some(folder) = current.as_deref().and_then(|p| p.parent()) {
        dialog = dialog.set_directory(folder);
    }
    if kind == Dialog::Save
        && let Some(name) = current.as_deref().and_then(|p| p.file_name())
    {
        dialog = dialog.set_file_name(name.to_string_lossy());
    }
    let picked: Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + Send>> = match kind {
        Dialog::Open => Box::pin(dialog.pick_file()),
        Dialog::Save => Box::pin(dialog.save_file()),
    };

    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let path = pollster::block_on(picked).map(|file| file.path().to_path_buf());
        let _ = sender.send(path);
    });

    let state = state.clone();
    let task = ui.every(root, POLL, move |ui, _| {
        let mut e = state.borrow_mut();
        let Some((receiver, task)) = &e.dialog else {
            return;
        };
        let task = *task;
        let picked = match receiver.try_recv() {
            Ok(path) => path,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        let _ = ui.cancel(task);
        e.dialog = None;
        if let Some(path) = picked {
            match kind {
                Dialog::Open => e.open(path),
                Dialog::Save => e.save_as(path),
            }
            e.draw(ui);
        }
    });
    e.dialog = Some((receiver, task));
}

fn build(ui: &mut Ui, editor: Shared) {
    let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG).stay_focused_on_escape(true));
    let _ = ui.change_cursor(root, Cursor::Select);
    ui.child_of(root, |ui| {
        let view = ui.frame(Frame::new(Size::Fill, Size::Fill, CLEAR));
        editor.borrow_mut().view = Some(view);
    });

    let Some(mut frame) = ui.frame_mut(root) else {
        return;
    };

    let state = editor.clone();
    frame.focus_on_click = true;
    frame.set_on_key(move |ui, root, event| {
        let command = ui.shortcut();
        let word = ui.word_jump();
        let shift = ui.shift();
        let mut e = state.borrow_mut();
        if e.dialog.is_some() {
            return;
        }
        let at = e.buffer.caret;
        let page = (e.page() / LINE_H) as isize - 1;
        let mut goal = None;
        e.message.clear();
        if !matches!(&event.logical_key, Key::Character(c) if command && c.eq_ignore_ascii_case("o"))
            && !matches!(event.logical_key, Key::Named(NamedKey::Control | NamedKey::Meta))
        {
            e.discard = false;
        }

        match &event.logical_key {
            Key::Character(c) if command => match c.to_lowercase().as_str() {
                "o" => show_dialog(ui, &state, &mut e, root, Dialog::Open),
                "s" if shift || e.path.is_none() => {
                    show_dialog(ui, &state, &mut e, root, Dialog::Save)
                }
                "s" => {
                    e.save();
                }
                "z" if shift => e.buffer.redo(),
                "z" => e.buffer.undo(),
                "y" => e.buffer.redo(),
                "a" => {
                    let line = e.buffer.lines.len() - 1;
                    let col = e.buffer.lines[line].len();
                    e.buffer.anchor = Some(Pos { line: 0, col: 0 });
                    e.buffer.caret = Pos { line, col };
                }
                "c" => e.copy(),
                "x" => {
                    e.copy();
                    let (from, to) = e.buffer.selection().unwrap_or_else(|| {
                        let start = Pos { col: 0, ..at };
                        let col = e.buffer.lines[at.line].len();
                        (start, e.buffer.right(Pos { col, ..at }, false))
                    });
                    e.buffer.replace(from, to, "");
                }
                "v" => {
                    if let Some(text) = clipboard::get() {
                        e.buffer.insert(&text.replace("\r\n", "\n"));
                    }
                }
                _ => return,
            },
            Key::Named(NamedKey::ArrowLeft) => {
                let to = match e.buffer.selection() {
                    Some((from, _)) if !shift => from,
                    _ => e.buffer.left(at, word),
                };
                e.move_to(to, shift);
            }
            Key::Named(NamedKey::ArrowRight) => {
                let to = match e.buffer.selection() {
                    Some((_, to)) if !shift => to,
                    _ => e.buffer.right(at, word),
                };
                e.move_to(to, shift);
            }
            Key::Named(
                key @ (NamedKey::ArrowUp
                | NamedKey::ArrowDown
                | NamedKey::PageUp
                | NamedKey::PageDown),
            ) => {
                let lines = match key {
                    NamedKey::ArrowUp => -1,
                    NamedKey::ArrowDown => 1,
                    NamedKey::PageUp => -page,
                    _ => page,
                };
                let to = e.vertical(ui, lines);
                goal = e.goal;
                e.move_to(to, shift);
            }
            Key::Named(NamedKey::Home) => {
                let line = &e.buffer.lines[at.line];
                let indent = line.len() - line.trim_start().len();
                let to = if command {
                    Pos { line: 0, col: 0 }
                } else {
                    let col = if at.col == indent { 0 } else { indent };
                    Pos { col, ..at }
                };
                e.move_to(to, shift);
            }
            Key::Named(NamedKey::End) => {
                let line = if command {
                    e.buffer.lines.len() - 1
                } else {
                    at.line
                };
                let col = e.buffer.lines[line].len();
                e.move_to(Pos { line, col }, shift);
            }
            Key::Named(NamedKey::Backspace) => {
                let (from, to) = e
                    .buffer
                    .selection()
                    .unwrap_or_else(|| (e.buffer.left(at, word), at));
                e.buffer.replace(from, to, "");
            }
            Key::Named(NamedKey::Delete) => {
                let (from, to) = e
                    .buffer
                    .selection()
                    .unwrap_or_else(|| (at, e.buffer.right(at, word)));
                e.buffer.replace(from, to, "");
            }
            Key::Named(NamedKey::Enter) => e.buffer.newline(),
            Key::Named(NamedKey::Tab) => e.buffer.indent(shift),
            Key::Named(NamedKey::Escape) => e.buffer.anchor = None,
            _ => {
                let typed: String = event
                    .text
                    .as_ref()
                    .filter(|_| !command)
                    .map(|t| t.chars().filter(|c| !c.is_control()).collect())
                    .unwrap_or_default();
                if typed.is_empty() {
                    return;
                }
                e.buffer.insert(&typed);
            }
        }

        e.goal = goal;
        e.typed = Instant::now();
        e.reveal(ui);
        e.draw(ui);
    });

    let state = editor.clone();
    frame.set_on_text(move |ui, event| {
        let TextEvent::Commit(text) = event else {
            return;
        };
        let mut e = state.borrow_mut();
        if e.dialog.is_some() {
            return;
        }
        e.buffer.insert(text);
        e.goal = None;
        e.typed = Instant::now();
        e.reveal(ui);
        e.draw(ui);
    });

    let state = editor.clone();
    frame.set_on_drag(move |ui, _, drag| {
        if drag.phase == DragPhase::End {
            let mut e = state.borrow_mut();
            if e.grab.take().is_some() {
                e.draw(ui);
            }
            return;
        }
        let start = drag.phase == DragPhase::Start;
        let shift = ui.shift();
        let clicks = ui.clicks();
        let mut e = state.borrow_mut();
        if e.dialog.is_some() {
            return;
        }
        let (x, y) = (drag.cursor.x(), drag.cursor.y());
        if start
            && x >= e.size.x() - BAR_W
            && y < e.page()
            && let Some((top, height)) = e.thumb()
        {
            let on_thumb = y >= top && y < top + height;
            e.grab = Some(if on_thumb { y - top } else { height / 2.0 });
        }
        if e.grab.is_some() {
            e.drag_thumb(y);
            e.draw(ui);
            return;
        }
        let at = e.at_point(ui, drag.cursor);

        match clicks {
            2 | 3 => {
                let range = if clicks == 2 {
                    e.buffer.word_around(at)
                } else {
                    e.buffer.block_around(at.line)
                };
                if start {
                    e.word = range;
                }
                let first = e.word;
                let (anchor, caret) = if range.0 < first.0 {
                    (first.1, range.0)
                } else {
                    (first.0, range.1.max(first.1))
                };
                e.buffer.anchor = Some(anchor);
                e.buffer.caret = caret;
            }
            _ if start => {
                e.move_to(at, shift);
                if !shift {
                    e.buffer.anchor = Some(at);
                }
            }
            _ => e.buffer.caret = at,
        }

        e.goal = None;
        e.typed = Instant::now();
        if !start {
            e.reveal(ui);
        }
        e.draw(ui);
    });

    let state = editor.clone();
    frame.set_on_wheel(move |ui, dy| {
        let mut e = state.borrow_mut();
        let before = e.scroll;
        let (line, offset) = e.top(ui);
        e.scroll = e.scrolled(ui, line, offset + dy);
        e.clamp_scroll(ui);
        if (e.scroll - before).abs() < 1e-6 {
            return false;
        }
        e.draw(ui);
        true
    });

    let state = editor.clone();
    frame.set_on_focus(move |ui, _| {
        let mut e = state.borrow_mut();
        e.focused = true;
        e.draw(ui);
    });

    let state = editor.clone();
    frame.set_on_blur(move |ui, _| {
        let mut e = state.borrow_mut();
        e.focused = false;
        e.draw(ui);
    });

    let _ = ui.focus(root);

    let state = editor.clone();
    ui.every(root, BLINK, move |ui, _| {
        let e = state.borrow();
        if !e.focused {
            return;
        }
        let on = (e.typed.elapsed().as_millis() / BLINK.as_millis()) % 2 == 0;
        if let Some(caret) = e.caret
            && let Some(mut frame) = ui.frame_mut(caret)
        {
            frame.visible = on;
        }
    });

    let state = editor.clone();
    ui.on_close(move |ui| {
        let mut e = state.borrow_mut();
        if !e.buffer.modified || e.buffer.warned {
            return true;
        }
        e.buffer.warned = true;
        e.message = "unsaved changes, close again to discard them".to_string();
        e.draw(ui);
        false
    });

    ui.on_resize(move |ui, window| {
        editor.borrow_mut().size = window;
        let state = editor.clone();
        ui.after(root, Duration::ZERO, move |ui, _| {
            state.borrow_mut().draw(ui);
        });
    });

    ui.every(root, Duration::from_secs(100), |ui, _| {
        ui.shrink_memory();
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let editor = load()?;
    let mut app = App::new()
        .set_app_title("yoru editor".to_string())
        .set_window_size(1000.0, 700.0)
        .set_min_window_size(480.0, 240.0);

    app.setup_with(editor, build);
    app.run()
}
