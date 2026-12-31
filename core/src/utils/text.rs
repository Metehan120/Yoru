use super::Area;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::utils::Color;

/// A piece of rich text. What is not set here follows the text it is part of.
#[derive(Debug, Clone)]
pub struct Span {
    pub text: String,
    pub color: Option<Color>,
    pub font: Option<Font>,
    pub font_size: Option<f32>,
    pub weight: Option<Weight>,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// Filled behind its glyphs, line by line.
    pub background: Option<Color>,
    /// Given to the text's `on_link` when the span is clicked.
    pub link: Option<Arc<str>>,
}

impl Span {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            color: None,
            font: None,
            font_size: None,
            weight: None,
            italic: false,
            underline: false,
            strikethrough: false,
            background: None,
            link: None,
        }
    }

    /// An icon in a line of text, sized to fit the letters around it.
    ///
    /// ```
    /// # use yoru::{widgets::Text, utils::{Icon, Span}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::rich([Span::icon(Icon::Star), Span::new(" 4.8")]).build(ui);
    /// # }
    /// ```
    #[cfg(feature = "icons")]
    pub fn icon(icon: super::Icon) -> Self {
        Self::new(icon.char())
            .font(super::Icon::font())
            .weight(Weight::NORMAL)
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn font(mut self, font: Font) -> Self {
        self.font = Some(font);
        self
    }

    pub fn font_size(mut self, font_size: f32) -> Self {
        self.font_size = Some(font_size);
        self
    }

    pub fn weight(mut self, weight: Weight) -> Self {
        self.weight = Some(weight);
        self
    }

    pub fn bold(self) -> Self {
        self.weight(Weight::BOLD)
    }

    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    pub fn underline(mut self) -> Self {
        self.underline = true;
        self
    }

    pub fn strikethrough(mut self) -> Self {
        self.strikethrough = true;
        self
    }

    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Makes the span clickable, with a hand cursor over it. `link` is what the text's `on_link`
    /// gets, a URL or anything else that says what was clicked.
    pub fn link(mut self, link: impl Into<Arc<str>>) -> Self {
        self.link = Some(link.into());
        self
    }
}

/// How heavy a font is, from 100 to 900. A face that is not installed is stood in for by the
/// nearest one that is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Weight(pub u16);

impl Weight {
    pub const THIN: Self = Self(100);
    pub const EXTRA_LIGHT: Self = Self(200);
    pub const LIGHT: Self = Self(300);
    pub const NORMAL: Self = Self(400);
    pub const MEDIUM: Self = Self(500);
    pub const SEMIBOLD: Self = Self(600);
    pub const BOLD: Self = Self(700);
    pub const EXTRA_BOLD: Self = Self(800);
    pub const BLACK: Self = Self(900);
}

impl Default for Weight {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// Where a line too long for the box breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Wrap {
    /// Between words, or inside a word too long for a line of its own.
    #[default]
    Word,
    /// Between any two letters.
    Glyph,
    /// Never, the text runs on and is cut off by the box.
    None,
}

/// The style of a span, from where the one before it ends up to byte `end`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Run {
    pub end: usize,
    pub color: Option<[u8; 4]>,
    pub font: Option<Font>,
    pub font_size: Option<f32>,
    pub weight: Option<Weight>,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub background: Option<[u8; 4]>,
    pub link: Option<Arc<str>>,
}

/// The styles of a rich text. They belong to one string, and are ignored once the text they were
/// made for has been replaced, as their positions would no longer mean anything.
#[derive(Debug, PartialEq)]
pub(crate) struct Spans {
    pub text: Arc<String>,
    pub runs: Vec<Run>,
    /// The color and the background of the runs where one is a variable, by index. What the run
    /// has is what they were last looked up as.
    variables: Vec<(usize, Option<Color>, Option<Color>)>,
}

fn bytes(color: Color) -> [u8; 4] {
    color.get_color().map(|v| (v * 255.0).round() as u8)
}

impl Spans {
    /// Joins the spans into one string and the styles over it.
    pub fn new(spans: impl IntoIterator<Item = Span>) -> Self {
        let (mut text, mut variables) = (String::new(), Vec::new());
        let runs = spans
            .into_iter()
            .enumerate()
            .map(|(i, span)| {
                text.push_str(&span.text);
                let colors = [span.color, span.background];
                if colors.iter().flatten().any(|color| color.id().is_some()) {
                    variables.push((i, span.color, span.background));
                }
                Run {
                    end: text.len(),
                    color: span.color.map(bytes),
                    font: span.font,
                    font_size: span.font_size,
                    weight: span.weight,
                    italic: span.italic,
                    underline: span.underline,
                    strikethrough: span.strikethrough,
                    background: span.background.map(bytes),
                    link: span.link,
                }
            })
            .collect();
        Self {
            text: Arc::new(text),
            runs,
            variables,
        }
    }

    /// These with the colors the window has for the variables now, or `None` if they have them.
    pub fn recolored(&self, colors: &crate::renderer::colors::Colors) -> Option<Self> {
        let now = |color: Option<Color>| color.map(|color| bytes(colors.get(color)));
        let same = |&(i, color, background): &(usize, _, _)| {
            self.runs[i].color == now(color) && self.runs[i].background == now(background)
        };
        if self.variables.iter().all(same) {
            return None;
        }
        let mut runs = self.runs.clone();
        for &(i, color, background) in &self.variables {
            (runs[i].color, runs[i].background) = (now(color), now(background));
        }
        Some(Self {
            text: self.text.clone(),
            runs,
            variables: self.variables.clone(),
        })
    }

    /// The span holding byte `at`.
    pub fn run_at(&self, at: usize) -> Option<&Run> {
        self.runs
            .get(self.runs.partition_point(|run| run.end <= at))
    }
}

/// Everything besides size and box that decides how a text is shaped.
#[derive(Clone, Copy)]
pub(crate) struct Look<'a> {
    pub font: Font,
    pub weight: Weight,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// In pixels.
    pub letter_spacing: f32,
    /// A multiple of the font size.
    pub line_height: f32,
    pub spans: Option<&'a Spans>,
}

impl<'a> Look<'a> {
    pub fn of(style: &crate::raw_elements::text::Style, spans: Option<&'a Spans>) -> Self {
        Self {
            font: style.font,
            weight: style.weight,
            italic: style.italic,
            underline: style.underline,
            strikethrough: style.strikethrough,
            letter_spacing: style.letter_spacing,
            line_height: style.line_height,
            spans,
        }
    }
}

impl From<Font> for Look<'_> {
    fn from(font: Font) -> Self {
        Self {
            font,
            weight: Weight::NORMAL,
            italic: false,
            underline: false,
            strikethrough: false,
            letter_spacing: 0.0,
            line_height: 1.25,
            spans: None,
        }
    }
}

/// The font family of a piece of text. `Default` follows `Ui::set_default_font`, which starts as
/// the system's sans-serif. A name that is not installed or loaded falls back to another font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Font {
    #[default]
    Default,
    SansSerif,
    Serif,
    Monospace,
    /// Made with `Font::named`.
    Name(FontName),
}

/// An index into the names seen so far. A string here would make every node bigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontName(u16);

static FONT_NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

fn font_names() -> MutexGuard<'static, Vec<&'static str>> {
    FONT_NAMES.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Font {
    /// A family by name. Each different name is kept for the rest of the program. Past 65536 of
    /// them this gives `Default`.
    pub fn named(name: &str) -> Self {
        let mut names = font_names();
        let at = names.iter().position(|&n| n == name);
        let Ok(index) = u16::try_from(at.unwrap_or(names.len())) else {
            return Font::Default;
        };
        if at.is_none() {
            names.push(Box::leak(name.into()));
        }
        Font::Name(FontName(index))
    }
}

impl FontName {
    /// The family name.
    pub fn as_str(self) -> &'static str {
        font_names()[self.0 as usize]
    }
}

/// Where lines sit in the width of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    /// Stretches the spaces of every line but the last of a paragraph to fill the width.
    Justify,
}

/// One line of laid out text. `start` and `end` are byte indices, the rest is in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    pub top: f32,
    pub height: f32,
    pub start: usize,
    pub end: usize,
    /// Where the caret goes before each byte index, in index order. In right-to-left text the
    /// positions run leftwards.
    pub xs: Vec<(usize, f32)>,
    /// The span of each grapheme as `(start, end, left, right)`: bytes, then pixels. Only lines with
    /// right-to-left text have them, elsewhere each span runs from one of `xs` to the next.
    pub cells: Vec<(usize, usize, f32, f32)>,
    /// Whether the paragraph this line belongs to reads right to left.
    pub rtl: bool,
}

/// Where the lines and carets of a text are, relative to its top left corner. Indices are bytes
/// into the text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLayout {
    pub lines: Vec<TextLine>,
}

impl TextLayout {
    pub fn height(&self) -> f32 {
        self.lines.last().map_or(0.0, |l| l.top + l.height)
    }

    /// The rightmost edge of the text.
    pub fn width(&self) -> f32 {
        self.lines
            .iter()
            .flat_map(|l| l.xs.iter().map(|x| x.1).chain(l.cells.iter().map(|c| c.3)))
            .fold(0.0, f32::max)
    }

    /// The leftmost edge of the text, which is not 0 for centered or right-to-left text.
    pub fn left(&self) -> f32 {
        self.lines
            .iter()
            .flat_map(|l| l.xs.iter().map(|x| x.1).chain(l.cells.iter().map(|c| c.2)))
            .reduce(f32::min)
            .unwrap_or(0.0)
    }

    /// Whether the paragraph at `index` reads right to left.
    pub fn is_rtl(&self, index: usize) -> bool {
        self.lines.get(self.line_of(index)).is_some_and(|l| l.rtl)
    }

    /// The line `index` is on.
    pub fn line_of(&self, index: usize) -> usize {
        self.lines
            .iter()
            .rposition(|l| l.start <= index)
            .unwrap_or(0)
    }

    /// The caret before `index` as `(x, top, height)`.
    pub fn caret(&self, index: usize) -> (f32, f32, f32) {
        let Some(line) = self.lines.get(self.line_of(index)) else {
            return (0.0, 0.0, 0.0);
        };
        (local_x(line, index), line.top, line.height)
    }

    /// The index nearest a point.
    ///
    /// ```
    /// # use yoru::{widgets::Text, utils::{Font, TextAlign}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("click a letter")
    ///     .selectable(false)
    ///     .on_move(|ui, pointer| {
    ///         let layout = ui.text_layout("click a letter", 14.0, 200.0, TextAlign::Left, Font::Default);
    ///         if let Some(layout) = layout {
    ///             println!("byte {}", layout.index_at(pointer.local.x(), pointer.local.y()));
    ///         }
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn index_at(&self, x: f32, y: f32) -> usize {
        let Some(line) = self
            .lines
            .iter()
            .find(|l| y < l.top + l.height)
            .or(self.lines.last())
        else {
            return 0;
        };
        nearest(line, x)
    }

    /// The index a line up or down from `index`, as the arrow keys move.
    pub fn step(&self, index: usize, down: bool) -> usize {
        let current = self.line_of(index);
        let target = if down {
            (current + 1).min(self.lines.len().saturating_sub(1))
        } else {
            current.saturating_sub(1)
        };
        let Some(line) = self.lines.get(current) else {
            return index;
        };
        nearest(&self.lines[target], local_x(line, index))
    }

    /// Whether a point is on the text itself, not just inside the box it was laid out in.
    pub fn covers(&self, x: f32, y: f32) -> bool {
        self.lines.iter().any(|line| {
            y >= line.top
                && y < line.top + line.height
                && if line.cells.is_empty() {
                    line.xs.first().is_some_and(|a| x >= a.1)
                        && line.xs.last().is_some_and(|b| x < b.1)
                } else {
                    line.cells.iter().any(|c| x >= c.2 && x < c.3)
                }
        })
    }

    /// The start of the grapheme under a point, if the point is on one.
    pub fn grapheme_at(&self, x: f32, y: f32) -> Option<usize> {
        let line = self
            .lines
            .iter()
            .find(|l| y >= l.top && y < l.top + l.height)?;
        if !line.cells.is_empty() {
            return line.cells.iter().find(|c| x >= c.2 && x < c.3).map(|c| c.0);
        }
        line.xs
            .windows(2)
            .find(|pair| x >= pair[0].1 && x < pair[1].1)
            .map(|pair| pair[0].0)
    }

    /// The areas covering a byte range. A line that mixes directions can need more than one.
    pub fn rects(&self, from: usize, to: usize) -> Vec<Area> {
        let mut rects = Vec::new();
        for line in &self.lines {
            if line.cells.is_empty() {
                let (a, b) = (from.max(line.start), to.min(line.end));
                if a < b {
                    let x = local_x(line, a);
                    rects.push(Area::from([x, line.top, local_x(line, b) - x, line.height]));
                }
                continue;
            }
            let mut spans: Vec<(f32, f32)> = line
                .cells
                .iter()
                .filter(|c| c.0 < to && c.1 > from)
                .map(|c| (c.2, c.3))
                .collect();
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            spans.dedup_by(|next, last| {
                let touching = next.0 <= last.1 + 0.5;
                if touching {
                    last.1 = last.1.max(next.1);
                }
                touching
            });
            rects.extend(
                spans
                    .into_iter()
                    .map(|(a, b)| Area::from([a, line.top, b - a, line.height])),
            );
        }
        rects
    }

    /// The `(start, end)` of the line `index` is on.
    pub fn line_bounds(&self, index: usize) -> (usize, usize) {
        self.lines
            .get(self.line_of(index))
            .map_or((0, 0), |l| (l.start, l.end))
    }
}

fn local_x(line: &TextLine, index: usize) -> f32 {
    line.xs
        .iter()
        .rfind(|(i, _)| *i <= index)
        .or(line.xs.first())
        .map_or(0.0, |x| x.1)
}

fn nearest(line: &TextLine, x: f32) -> usize {
    line.xs
        .iter()
        .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
        .map_or(line.start, |p| p.0)
}

#[doc(hidden)]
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

#[doc(hidden)]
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

#[doc(hidden)]
pub fn extend_words(first: (usize, usize), now: (usize, usize)) -> (usize, usize) {
    if now.0 < first.0 {
        (first.1, now.0)
    } else {
        (first.0, now.1.max(first.1))
    }
}
