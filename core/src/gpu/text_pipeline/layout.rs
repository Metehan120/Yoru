//! Shaping text with cosmic-text, and turning a shaped line into caret and selection positions.

use cosmic_text::{
    Align, Attrs, AttrsList, AttrsOwned, Buffer, BufferLine, Color, Ellipsize, Family, FontSystem,
    LayoutLine, LayoutRun, LineEnding, LineIter, Metrics, Scroll, Shaping, Style, UnderlineStyle,
    Weight, Wrap,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    gpu::TextItem,
    utils::{self, Font, Look, TextAlign, TextLayout, TextLine},
};

const ELLIPSIS: &str = "…";
/// How far past its box a line can be and still fit, for rounding.
const SLACK: f32 = 0.1;

/// cosmic-text panics on a size or line height of 0, which an animated text passes through. `max`
/// also turns a NaN into the smallest size.
pub fn metrics(font_size: f32, line_height: f32) -> Metrics {
    const SMALLEST: f32 = 0.01;
    Metrics::new(font_size.max(SMALLEST), line_height.max(SMALLEST))
}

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
    let mut buffer = Buffer::new(fonts, metrics(font_size, font_size * look.line_height));
    buffer.set_size(Some(width), None);
    set_text(&mut buffer, text, font_size, look, default, align_of(align));
    buffer.shape_until_scroll(fonts, false);
    lines_of(&buffer, text, width, align)
}

/// The last `layout_text`, as a drag over an input asks for the same one with every move of the
/// mouse, and shaping it each time lags with some fonts.
pub struct Laid {
    text: String,
    /// Font size, width, letter spacing and line height, as bits.
    numbers: [u32; 4],
    font: Font,
    weight: crate::utils::Weight,
    italic: bool,
    align: TextAlign,
    layout: TextLayout,
}

#[cfg(test)]
impl Laid {
    pub fn forget_lines(&mut self) {
        self.layout.lines.clear();
    }
}

/// `layout_text`, or what is in `last` if that was of the same. A text with spans is not kept.
#[allow(clippy::too_many_arguments)]
pub fn layout_again(
    last: &mut Option<Laid>,
    fonts: &mut FontSystem,
    text: &str,
    font_size: f32,
    width: f32,
    align: TextAlign,
    look: Look,
    default: Font,
) -> TextLayout {
    if look.spans.is_some() {
        return layout_text(fonts, text, font_size, width, align, look, default);
    }
    let numbers = [font_size, width, look.letter_spacing, look.line_height].map(f32::to_bits);
    if let Some(laid) = last
        && laid.numbers == numbers
        && (laid.font, laid.weight, laid.italic, laid.align)
            == (look.font, look.weight, look.italic, align)
        && laid.text == text
    {
        return laid.layout.clone();
    }
    let layout = layout_text(fonts, text, font_size, width, align, look, default);
    *last = Some(Laid {
        text: text.to_owned(),
        numbers,
        font: look.font,
        weight: look.weight,
        italic: look.italic,
        align,
        layout: layout.clone(),
    });
    layout
}

/// The caret and selection positions of an already shaped text.
pub fn lines_of(buffer: &Buffer, text: &str, width: f32, align: TextAlign) -> TextLayout {
    // `line_i` counts paragraphs, so glyph offsets are relative to where each starts
    let paragraphs = paragraph_starts(text, &buffer.lines);

    let lines = buffer
        .layout_runs()
        .map(|run| {
            let base = paragraphs.get(run.line_i).copied().unwrap_or(0);
            let (mut cells, mut xs) = positions(&run, base);
            if buffer.lines[run.line_i].metadata().is_some() {
                // the ellipsis is not in the text, so both its sides are where it was cut
                let end = base + run.text.len() - ELLIPSIS.len();
                cells.iter_mut().for_each(|c| c.1 = c.1.min(end));
                xs.iter_mut().for_each(|x| x.0 = x.0.min(end));
            }
            if xs.is_empty() {
                // no glyphs to take a position from, so an empty line is aligned by hand
                xs.push((base, empty_line_x(width, align)));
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

/// Where the cursor is in a line without letters.
pub fn empty_line_x(width: f32, align: TextAlign) -> f32 {
    match align {
        TextAlign::Left | TextAlign::Justify => 0.0,
        TextAlign::Center => width / 2.0,
        TextAlign::Right => width,
    }
}

/// Where each paragraph of the shaped text begins. cosmic-text also breaks at a lone `\r` and,
/// for rich text, at other separators, so they are found from what it made of the text.
fn paragraph_starts(text: &str, paragraphs: &[BufferLine]) -> Vec<usize> {
    let mut at = 0;
    paragraphs
        .iter()
        .enumerate()
        .map(|(i, line)| {
            // of one that was cut, the metadata is its whole length
            let (paragraph, len) = match line.metadata() {
                Some(len) => (&line.text()[..line.text().len() - ELLIPSIS.len()], len),
                None => (line.text(), line.text().len()),
            };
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
            at = start + len;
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
        TextAlign::Justify => Some(Align::Justified),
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

/// The attributes of the whole text. Letter spacing is in ems for cosmic-text, so it depends on
/// the size.
fn base(look: &Look, font_size: f32, default: Font) -> Attrs<'static> {
    let mut attrs = Attrs::new()
        .family(family(look.font, default))
        .weight(Weight(look.weight.0));
    if look.italic {
        attrs = attrs.style(Style::Italic);
    }
    if look.underline {
        attrs = attrs.underline(UnderlineStyle::Single);
    }
    if look.strikethrough {
        attrs = attrs.strikethrough();
    }
    if look.letter_spacing != 0.0 && font_size > 0.0 {
        attrs = attrs.letter_spacing(look.letter_spacing / font_size);
    }
    attrs
}

/// The attributes of a span, on top of the text's. Its index is kept as metadata, so drawing can
/// find a glyph's span.
fn of_run(
    base: &Attrs<'static>,
    run: &utils::Run,
    index: usize,
    look: &Look,
    font_size: f32,
    default: Font,
) -> Attrs<'static> {
    let mut attrs = base.clone().metadata(index + 1);
    if let Some(font) = run.font {
        attrs = attrs.family(family(font, default));
    }
    if let Some(weight) = run.weight {
        attrs = attrs.weight(Weight(weight.0));
    }
    if run.italic {
        attrs = attrs.style(Style::Italic);
    }
    if run.underline {
        attrs = attrs.underline(UnderlineStyle::Single);
    }
    if run.strikethrough {
        attrs = attrs.strikethrough();
    }
    if let Some([r, g, b, a]) = run.color {
        attrs = attrs.color(Color::rgba(r, g, b, a));
    }
    if let Some(size) = run
        .font_size
        .filter(|&size| size != font_size && size > 0.0)
    {
        attrs = attrs.metrics(metrics(size, size * look.line_height));
        if look.letter_spacing != 0.0 {
            attrs = attrs.letter_spacing(look.letter_spacing / size);
        }
    }
    attrs
}

/// Gives a buffer its text, with the font and styles of `look`.
pub fn set_text(
    buffer: &mut Buffer,
    text: &str,
    font_size: f32,
    look: Look,
    default: Font,
    align: Option<Align>,
) {
    let base = base(&look, font_size, default);
    let Some(spans) = look.spans else {
        buffer.set_text(text, &base, Shaping::Advanced, align);
        return;
    };

    let mut start = 0;
    let pieces = spans.runs.iter().enumerate().map(|(i, run)| {
        let attrs = of_run(&base, run, i, &look, font_size, default);
        let piece = &text[start..run.end];
        start = run.end;
        (piece, attrs)
    });
    buffer.set_rich_text(pieces, &base, Shaping::Advanced, align);
}

fn look_of(item: &TextItem) -> Look<'_> {
    Look::of(&item.style, item.spans.as_deref())
}

/// The most lines an item shows, if it is cut off with an ellipsis.
pub fn limit(item: &TextItem) -> Option<usize> {
    let style = &item.style;
    if style.max_lines > 0 {
        Some(style.max_lines as usize)
    } else if style.ellipsis {
        Some(((item.size[1] / style.line_px()) as usize).max(1))
    } else {
        None
    }
}

/// How a box cuts an item's text off, which `reshape` keeps from the buffer it reuses.
fn fit(buffer: &mut Buffer, item: &TextItem) {
    buffer.set_wrap(match item.style.wrap {
        utils::Wrap::Word => Wrap::WordOrGlyph,
        utils::Wrap::Glyph => Wrap::Glyph,
        utils::Wrap::None => Wrap::None,
    });
}

/// Drops what is past the limit of an item, and ends what it cuts off with an ellipsis. cosmic-text
/// can do this too, but it starts the last line with the space it wrapped at, gives the ellipsis
/// the style of the first span, and does not see the paragraphs that follow.
fn cut(fonts: &mut FontSystem, buffer: &mut Buffer, item: &TextItem) {
    let Some(limit) = limit(item) else {
        return;
    };
    // of all lines, only those that do not wrap can be wider than the box
    let wide = |line: &LayoutLine| buffer.wrap() == Wrap::None && line.w > item.size[0] + SLACK;

    let mut left = limit;
    let mut cuts = Vec::new();
    for (i, paragraph) in buffer.lines.iter().enumerate() {
        // those below the box are not laid out
        let lines = paragraph.layout_opt().map_or(&[][..], Vec::as_slice);
        let Some(last) = lines.get(..left.min(lines.len())).and_then(<[_]>::last) else {
            continue;
        };
        let end = last.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
        let more = lines.len() >= left
            && std::iter::once(&paragraph.text()[end..])
                .chain(buffer.lines[i + 1..].iter().map(BufferLine::text))
                .any(|text| !text.trim().is_empty());
        if more || wide(last) {
            cuts.push((i, left));
        }
        if lines.len() >= left {
            buffer.lines.truncate(i + 1);
            break;
        }
        left -= lines.len();
    }
    for (i, lines) in cuts {
        end_with_ellipsis(fonts, buffer, i, lines);
    }
}

/// Replaces the end of a paragraph with an ellipsis, so that it takes `count` lines. The length it
/// had is kept as its metadata.
fn end_with_ellipsis(fonts: &mut FontSystem, buffer: &mut Buffer, i: usize, count: usize) {
    let (font_size, wrap) = (buffer.metrics().font_size, buffer.wrap());
    let (width, hinting, tab) = (buffer.size().0, buffer.hinting(), buffer.tab_width());
    let room = width.unwrap_or(f32::MAX) + SLACK;
    let paragraph = &mut buffer.lines[i];
    let (text, attrs) = (paragraph.text().to_string(), paragraph.attrs_list().clone());

    // the last line, in text order, up to where it leaves the box
    let mut glyphs: Vec<(usize, usize, f32)> = paragraph
        .layout_opt()
        .and_then(|lines| lines.get(count.min(lines.len()) - 1))
        .map(|line| line.glyphs.iter().map(|g| (g.start, g.end, g.w)).collect())
        .unwrap_or_default();
    glyphs.sort_by_key(|g| g.0);
    let start = glyphs.first().map_or(0, |g| g.0);
    let mut x = 0.0;
    let end = glyphs
        .iter()
        .take_while(|g| {
            x += g.2;
            x <= room
        })
        .map(|g| g.1)
        .max()
        .unwrap_or(start);

    // a few letters make room for the ellipsis, and how many is only known by shaping it, as
    // letters can join and kern
    let ends = text[start..end]
        .grapheme_indices(true)
        .map(|(at, _)| start + at);
    for end in std::iter::once(end).chain(ends.rev()) {
        let kept = start + text[start..end].trim_end().len();
        let mut attrs = attrs.clone();
        // the style of the letter before it
        let style = attrs.get_span(if kept > start { kept - 1 } else { start });
        let style = AttrsOwned::new(&style);
        attrs.split_off(kept);
        attrs.add_span(kept..kept + ELLIPSIS.len(), &style.as_attrs());

        paragraph.set_text(
            [&text[..kept], ELLIPSIS].concat(),
            paragraph.ending(),
            attrs,
        );
        paragraph.set_metadata(text.len());
        let lines = paragraph.layout(
            fonts,
            font_size,
            width,
            wrap,
            Ellipsize::None,
            None,
            tab,
            hinting,
        );
        if lines.len() <= count && lines.last().is_none_or(|line| line.w <= room) {
            break;
        }
    }
}

/// Shapes and wraps an item's text in its box.
pub fn shape(fonts: &mut FontSystem, item: &TextItem, default: Font) -> Buffer {
    let style = &item.style;
    let mut buffer = Buffer::new(fonts, metrics(style.font_size, style.line_px()));
    buffer.set_size(Some(item.size[0]), Some(item.size[1]));
    fit(&mut buffer, item);
    set_text(
        &mut buffer,
        &item.text,
        style.font_size,
        look_of(item),
        default,
        align_of(item.align),
    );
    buffer.shape_until_scroll(fonts, false);
    cut(fonts, &mut buffer, item);
    buffer
}

/// `shape`, reusing a buffer that was shaped for a text with the same look and box. Lines it
/// already has are kept with their shaping, so an edit only shapes the lines that changed.
pub fn reshape(fonts: &mut FontSystem, buffer: &mut Buffer, item: &TextItem, default: Font) {
    let look = look_of(item);
    let align = align_of(item.align);
    let font_size = item.style.font_size;
    if look.spans.is_some() {
        set_text(buffer, &item.text, font_size, look, default, align);
    } else {
        let attrs = AttrsList::new(&base(&look, font_size, default));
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
            // one with metadata was cut, and its text is not what it was made from
            line.metadata().is_none()
                && line.text() == text
                && line.ending() == ending
                && line.attrs_list() == &attrs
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
    cut(fonts, buffer, item);
}
