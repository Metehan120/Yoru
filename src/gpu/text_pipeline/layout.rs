//! Shaping text with cosmic-text, and turning a shaped line into caret and selection positions.

use cosmic_text::{
    Align, Attrs, AttrsList, Buffer, BufferLine, Color, Family, FontSystem, LayoutRun, LineEnding,
    LineIter, Metrics, Scroll, Shaping, Style, Weight,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    gpu::TextItem,
    utils::{Font, Look, TextAlign, TextLayout, TextLine},
};

/// The layout behind `TextPipeline::layout`, on its own so it can be tested without a GPU.
pub fn layout_text(
    fonts: &mut FontSystem,
    text: &str,
    font_size: f32,
    width: f32,
    align: TextAlign,
    look: Look,
    default: Font,
) -> TextLayout {
    let mut buffer = Buffer::new(fonts, Metrics::new(font_size, font_size * 1.25));
    buffer.set_size(Some(width), None);
    set_text(&mut buffer, text, look, default, align_of(align));
    buffer.shape_until_scroll(fonts, false);
    lines_of(&buffer, text, width, align)
}

/// The caret and selection positions of an already shaped text.
pub fn lines_of(buffer: &Buffer, text: &str, width: f32, align: TextAlign) -> TextLayout {
    // `line_i` counts paragraphs, so glyph offsets are relative to where each starts
    let paragraphs = paragraph_starts(text, buffer.lines.iter().map(|line| line.text()));

    let lines = buffer
        .layout_runs()
        .map(|run| {
            let base = paragraphs.get(run.line_i).copied().unwrap_or(0);
            let (cells, mut xs) = positions(&run, base);
            if xs.is_empty() {
                // no glyphs to take a position from, so an empty line is aligned by hand
                xs.push((
                    base,
                    match align {
                        TextAlign::Left => 0.0,
                        TextAlign::Center => width / 2.0,
                        TextAlign::Right => width,
                    },
                ));
            }
            TextLine {
                top: run.line_top,
                height: run.line_height,
                start: xs.first().map_or(base, |x| x.0),
                end: xs.last().map_or(base, |x| x.0),
                xs,
                cells,
                rtl: run.rtl,
            }
        })
        .collect();
    TextLayout { lines }
}

/// Where each paragraph of the shaped text begins. cosmic-text also breaks at a lone `\r` and,
/// for rich text, at other separators, so they are found from what it made of the text.
fn paragraph_starts<'a>(text: &str, paragraphs: impl Iterator<Item = &'a str>) -> Vec<usize> {
    let mut at = 0;
    paragraphs
        .enumerate()
        .map(|(i, paragraph)| {
            if i > 0 {
                let rest = &text[at..];
                at += if rest.starts_with("\r\n") || rest.starts_with("\n\r") {
                    2
                } else {
                    rest.chars().next().map_or(0, char::len_utf8)
                };
            }
            // almost always right here, and `find` costs far more than checking that
            let rest = &text[at..];
            let start = if rest.starts_with(paragraph) {
                at
            } else {
                at + rest.find(paragraph).unwrap_or(0)
            };
            at = start + paragraph.len();
            start
        })
        .collect()
}

type Positions = (Vec<(usize, usize, f32, f32)>, Vec<(usize, f32)>);

/// The graphemes of a line and the caret positions between them, both in text order. Glyphs come
/// in the order they are seen, which in right-to-left text is the reverse of that.
fn positions(run: &LayoutRun, base: usize) -> Positions {
    let in_order = run.glyphs.windows(2).all(|g| g[0].start <= g[1].start);
    if in_order && !run.glyphs.iter().any(|g| g.level.is_rtl()) {
        return (Vec::new(), left_to_right(run, base));
    }

    // glyphs of one cluster (a letter and its marks) are one span
    let mut clusters: Vec<(usize, usize, f32, f32, bool)> = run
        .glyphs
        .iter()
        .map(|g| (g.start, g.end, g.x, g.x + g.w, g.level.is_rtl()))
        .collect();
    clusters.sort_by_key(|c| c.0);
    clusters.dedup_by(|next, last| {
        let same = next.0 == last.0;
        if same {
            last.1 = last.1.max(next.1);
            last.2 = last.2.min(next.2);
            last.3 = last.3.max(next.3);
        }
        same
    });

    let mut cells = Vec::with_capacity(clusters.len());
    let mut xs = Vec::with_capacity(clusters.len() + 1);
    let mut after = None;
    for (start, end, left, right, rtl) in clusters {
        // a ligature holds several graphemes, which share its width
        let text = &run.text[start..end];
        let each = (right - left) / text.graphemes(true).count().max(1) as f32;
        for (n, (at, grapheme)) in text.grapheme_indices(true).enumerate() {
            let from = if rtl {
                right - (n + 1) as f32 * each
            } else {
                left + n as f32 * each
            };
            let (first, last) = (base + start + at, base + start + at + grapheme.len());
            cells.push((first, last, from, from + each));
            xs.push((first, if rtl { from + each } else { from }));
            after = Some((last, if rtl { from } else { from + each }));
        }
    }
    xs.extend(after);
    (cells, xs)
}

/// `positions` for the common case. The glyphs are already in text order, and each span ends where
/// the next one starts, so only the caret positions are needed.
fn left_to_right(run: &LayoutRun, base: usize) -> Vec<(usize, f32)> {
    let mut xs = Vec::with_capacity(run.glyphs.len() + 1);
    let mut glyphs = run.glyphs.iter().peekable();
    while let Some(first) = glyphs.next() {
        let (start, left) = (first.start, first.x);
        let (mut end, mut right) = (first.end, first.x + first.w);
        while let Some(mark) = glyphs.next_if(|g| g.start == start) {
            end = end.max(mark.end);
            right = right.max(mark.x + mark.w);
        }
        xs.push((base + start, left));

        let text = &run.text[start..end];
        if text.chars().nth(1).is_some() {
            let each = (right - left) / text.graphemes(true).count().max(1) as f32;
            for (n, (at, _)) in text.grapheme_indices(true).enumerate().skip(1) {
                xs.push((base + start + at, left + n as f32 * each));
            }
        }
        if glyphs.peek().is_none() {
            xs.push((base + end, right));
        }
    }
    xs
}

fn align_of(align: TextAlign) -> Option<Align> {
    match align {
        TextAlign::Left => None,
        TextAlign::Center => Some(Align::Center),
        TextAlign::Right => Some(Align::Right),
    }
}

/// The cosmic-text family for a font, with `default` standing in for `Font::Default`.
fn family(font: Font, default: Font) -> Family<'static> {
    match if font == Font::Default { default } else { font } {
        Font::Default | Font::SansSerif => Family::SansSerif,
        Font::Serif => Family::Serif,
        Font::Monospace => Family::Monospace,
        Font::Name(name) => Family::Name(name.as_str()),
    }
}

fn styled(mut attrs: Attrs<'static>, bold: bool, italic: bool) -> Attrs<'static> {
    if bold {
        attrs = attrs.weight(Weight::BOLD);
    }
    if italic {
        attrs = attrs.style(Style::Italic);
    }
    attrs
}

fn base(look: &Look, default: Font) -> Attrs<'static> {
    styled(
        Attrs::new().family(family(look.font, default)),
        look.bold,
        look.italic,
    )
}

/// Gives a buffer its text, with the font and styles of `look`.
pub fn set_text(buffer: &mut Buffer, text: &str, look: Look, default: Font, align: Option<Align>) {
    let base = base(&look, default);
    let Some(spans) = look.spans else {
        buffer.set_text(text, &base, Shaping::Advanced, align);
        return;
    };

    let mut start = 0;
    let pieces = spans.runs.iter().map(|run| {
        let mut attrs = styled(base.clone(), run.bold, run.italic);
        if let Some(font) = run.font {
            attrs = attrs.family(family(font, default));
        }
        if let Some([r, g, b, a]) = run.color {
            attrs = attrs.color(Color::rgba(r, g, b, a));
        }
        let piece = &text[start..run.end];
        start = run.end;
        (piece, attrs)
    });
    buffer.set_rich_text(pieces, &base, Shaping::Advanced, align);
}

fn look_of(item: &TextItem) -> Look<'_> {
    Look {
        font: item.font,
        bold: item.bold,
        italic: item.italic,
        spans: item.spans.as_deref(),
    }
}

/// Shapes and wraps an item's text in its box.
pub fn shape(fonts: &mut FontSystem, item: &TextItem, default: Font) -> Buffer {
    let metrics = Metrics::new(item.font_size, item.font_size * 1.25);
    let mut buffer = Buffer::new(fonts, metrics);
    buffer.set_size(Some(item.size[0]), Some(item.size[1]));
    set_text(
        &mut buffer,
        &item.text,
        look_of(item),
        default,
        align_of(item.align),
    );
    buffer.shape_until_scroll(fonts, false);
    buffer
}

/// `shape`, reusing a buffer that was shaped for a text with the same look and box. Lines it
/// already has are kept with their shaping, so an edit only shapes the lines that changed.
pub fn reshape(fonts: &mut FontSystem, buffer: &mut Buffer, item: &TextItem, default: Font) {
    let look = look_of(item);
    let align = align_of(item.align);
    if look.spans.is_some() {
        set_text(buffer, &item.text, look, default, align);
    } else {
        let attrs = AttrsList::new(&base(&look, default));
        let text = &item.text;
        let mut lines: Vec<(&str, LineEnding)> = LineIter::new(text)
            .map(|(range, ending)| (&text[range], ending))
            .collect();
        // like `Buffer::set_text`, the last line has no ending
        if lines
            .last()
            .is_none_or(|&(_, ending)| ending != LineEnding::None)
        {
            lines.push(("", LineEnding::None));
        }

        let old = &buffer.lines;
        let same = |line: &BufferLine, &(text, ending): &(&str, LineEnding)| {
            line.text() == text && line.ending() == ending && line.attrs_list() == &attrs
        };
        let before = old
            .iter()
            .zip(&lines)
            .take_while(|(a, b)| same(a, b))
            .count();
        let after = old[before..]
            .iter()
            .rev()
            .zip(lines[before..].iter().rev())
            .take_while(|(a, b)| same(a, b))
            .count();
        let changed = lines[before..lines.len() - after]
            .iter()
            .map(|&(text, ending)| {
                let mut line = BufferLine::new(text, ending, attrs.clone(), Shaping::Advanced);
                line.set_align(align);
                line
            });
        let end = old.len() - after;
        buffer.lines.splice(before..end, changed);
        // new lines are not marked as needing shaping, so without a change the buffer would not
        // look at them. A change of scroll makes it, and keeps the shaping it has.
        let away = Scroll {
            vertical: 1.0,
            ..Scroll::default()
        };
        buffer.set_scroll(away);
        buffer.set_scroll(Scroll::default());
    }
    buffer.shape_until_scroll(fonts, false);
}
