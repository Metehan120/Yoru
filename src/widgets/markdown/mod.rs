use crate::StackHandle;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, Ui,
    layout::{GridLayout, Padding, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Font, Size, Span, TextAlign},
    widgets::{
        common::{Callback, Placement},
        text::Text,
    },
};
use parse::{Block, Item, Row, Run};
use pulldown_cmark::Alignment;

mod parse;
#[cfg(test)]
mod test;

/// Colors and sizes of a `Markdown`.
#[derive(Clone, Copy)]
pub struct MarkdownStyle {
    pub text: Color,
    /// Quoted text.
    pub muted: Color,
    pub link: Color,
    pub code_text: Color,
    pub code_background: Color,
    pub quote_background: Color,
    pub rule: Color,
    pub font: Font,
    pub code_font: Font,
    /// Of a paragraph. A heading is this times 2.0, 1.6, 1.35, 1.15, 1.0 and 0.9.
    pub font_size: f32,
    /// Between blocks.
    pub gap: f32,
    /// Inside a code block or a quote.
    pub padding: f32,
    pub radius: u32,
    /// Of the marker of a list entry (`•`, `1.`), and between it and the entry.
    pub marker_width: f32,
    pub marker_gap: f32,
}

impl Default for MarkdownStyle {
    fn default() -> Self {
        Self {
            text: WidgetColor::Text.of(Widget::Markdown, Color::hex(0xE6E6EA)),
            muted: WidgetColor::Faint.of(Widget::Markdown, Color::hex(0xA0A3B0)),
            link: WidgetColor::Link.of(Widget::Markdown, Color::hex(0x7AA2F7)),
            code_text: Widget::Markdown.accent(),
            code_background: WidgetColor::Card.of(Widget::Markdown, Color::hex(0x181A20)),
            quote_background: WidgetColor::Surface.of(Widget::Markdown, Color::hex(0x1C1E26)),
            rule: WidgetColor::Border.of(Widget::Markdown, Color::hex(0x3A3D49)),
            font: Font::Default,
            code_font: Font::Monospace,
            font_size: 15.0,
            gap: 10.0,
            padding: 12.0,
            radius: 6,
            marker_width: 26.0,
            marker_gap: 4.0,
        }
    }
}

impl MarkdownStyle {
    fn heading(&self, level: u8) -> f32 {
        const SCALE: [f32; 6] = [2.0, 1.6, 1.35, 1.15, 1.0, 0.9];
        self.font_size * SCALE[usize::from(level.clamp(1, 6)) - 1]
    }
}

/// Reads and changes a built `Markdown`.
#[derive(Clone)]
pub struct MarkdownHandle {
    pub root: FrameHandle,
    source: Rc<RefCell<String>>,
    style: Rc<Cell<MarkdownStyle>>,
    on_link: Callback<str>,
}

handle_methods!(MarkdownHandle);

impl MarkdownHandle {
    /// The Markdown being shown.
    pub fn source(&self) -> String {
        self.source.borrow().clone()
    }

    /// Replaces the text, and so everything drawn from it.
    ///
    /// ```
    /// # use yoru::widgets::Markdown;
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let notes = Markdown::new("# Notes").build(ui);
    /// notes.set_source(ui, "# Notes\n\n- milk\n- eggs");
    /// # }
    /// ```
    pub fn set_source(&self, ui: &mut Ui, source: &str) {
        *self.source.borrow_mut() = source.to_string();
        self.rebuild(ui);
    }

    pub fn set_style(&self, ui: &mut Ui, style: MarkdownStyle) {
        self.style.set(style);
        self.rebuild(ui);
    }

    /// Replaces the handler of a click on a link. It gets the address as written.
    pub fn set_on_link<F: FnMut(&mut Ui, &str) + 'static>(&self, f: F) {
        self.on_link.set(f);
    }

    fn rebuild(&self, ui: &mut Ui) {
        self.root.clear(ui);
        let blocks = parse::parse(&self.source.borrow());
        let (style, link) = (self.style.get(), self.on_link.clone());
        self.root.add(ui, |ui| {
            stack(ui, style.gap, 0.0, |ui| {
                blocks_in(ui, &blocks, &style, style.text, &link)
            });
        });
    }
}

/// Formatted text from Markdown: headings, paragraphs, bold, italic, strikethrough, code, links,
/// quotes, ordered, unordered and task lists, tables and rules. The columns of a table are equally
/// wide. Images and raw HTML are not drawn as such; an image shows its description and raw HTML
/// shows as text.
///
/// ```
/// # use yoru::{utils::Size, widgets::Markdown};
/// # fn demo(ui: &mut yoru::Ui) {
/// Markdown::new("# Hello\n\nSome **bold** text and a [link](https://example.com).")
///     .width(Size::Px(420.0))
///     .on_link(|_, url| println!("open {url}"))
///     .build(ui);
/// # }
/// ```
///
/// It is as high as its text, so put it in a `ScrollArea` for a long document.
pub struct Markdown {
    source: String,
    width: Size,
    style: MarkdownStyle,
    on_link: Option<Box<dyn FnMut(&mut Ui, &str)>>,
    placement: Placement,
}

impl Markdown {
    pub fn new(source: &str) -> Self {
        Self {
            source: source.to_string(),
            width: Size::Fill,
            style: MarkdownStyle::default(),
            on_link: None,
            placement: Placement::new(None),
        }
    }

    pub fn width(mut self, width: Size) -> Self {
        self.width = width;
        self
    }

    pub fn style(mut self, style: MarkdownStyle) -> Self {
        self.style = style;
        self
    }

    placement_builders!();

    /// Called with the address of a link that is clicked.
    pub fn on_link<F: FnMut(&mut Ui, &str) + 'static>(mut self, f: F) -> Self {
        self.on_link = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> MarkdownHandle {
        let root = ui.frame(
            self.placement
                .frame(self.width, Size::Auto, Color::TRANSPARENT),
        );
        let handle = MarkdownHandle {
            root: root,
            source: Rc::new(RefCell::new(self.source)),
            style: Rc::new(Cell::new(self.style)),
            on_link: Callback::default(),
        };
        if let Some(mut f) = self.on_link {
            handle.on_link.set(move |ui, url| f(ui, url));
        }
        handle.rebuild(ui);
        handle
    }
}

/// A column that is as high as its blocks and as wide as what holds it.
fn stack(ui: &mut Ui, gap: f32, padding: f32, f: impl FnOnce(&mut Ui)) -> StackHandle {
    let layout = StackLayout::vertical(Size::Fill, Size::Auto)
        .gap(gap)
        .padding(Padding::all(padding));
    ui.stack(layout, f)
}

fn blocks_in(
    ui: &mut Ui,
    blocks: &[Block],
    style: &MarkdownStyle,
    color: Color,
    link: &Callback<str>,
) {
    for block in blocks {
        match block {
            Block::Heading(level, runs) => {
                let (size, align) = (style.heading(*level), TextAlign::Left);
                lines(ui, runs, style, color, size, true, align, link);
            }
            Block::Paragraph(runs) => {
                let (size, align) = (style.font_size, TextAlign::Left);
                lines(ui, runs, style, color, size, false, align, link);
            }
            Block::Table { align, head, rows } => {
                table(ui, align, head, rows, style, color, link);
            }
            Block::Code(code) => boxed(ui, style, style.code_background, |ui| {
                let text = Text::new(code)
                    .font(style.code_font)
                    .font_size(style.font_size * 0.93)
                    .color(style.code_text)
                    .height(Size::Auto);
                text.build(ui);
            }),
            Block::Quote(inner) => boxed(ui, style, style.quote_background, |ui| {
                blocks_in(ui, inner, style, style.muted, link)
            }),
            Block::List { start, items } => list(ui, *start, items, style, color, link),
            Block::Rule => {
                ui.frame(Frame::new(Size::Fill, Size::Px(1.0), style.rule));
            }
        }
    }
}

/// Text that wraps to the width it is given.
#[allow(clippy::too_many_arguments)]
fn lines(
    ui: &mut Ui,
    runs: &[Run],
    style: &MarkdownStyle,
    color: Color,
    size: f32,
    bold: bool,
    align: TextAlign,
    link: &Callback<str>,
) {
    let spans = runs.iter().map(|run| span(run, style, bold));
    let link = link.clone();
    Text::rich(spans)
        .font(style.font)
        .font_size(size)
        .color(color)
        .height(Size::Auto)
        .align(align)
        .on_link(move |ui, url| link.call(ui, url))
        .build(ui);
}

fn span(run: &Run, style: &MarkdownStyle, bold: bool) -> Span {
    let mut span = Span::new(run.text.as_str());
    if bold || run.bold {
        span = span.bold();
    }
    if run.italic {
        span = span.italic();
    }
    if run.strike {
        span = span.strikethrough();
    }
    if run.code {
        span = span
            .font(style.code_font)
            .color(style.code_text)
            .background(style.code_background);
    }
    if let Some(url) = &run.link {
        span = span.underline().color(style.link).link(url.as_str());
    }
    span
}

/// A head and rows of cells, with a line between each and the next.
fn table(
    ui: &mut Ui,
    align: &[Alignment],
    head: &Row,
    rows: &[Row],
    style: &MarkdownStyle,
    color: Color,
    link: &Callback<str>,
) {
    let row = |ui: &mut Ui, cells: &Row, head: bool| {
        let grid = GridLayout::new(Size::Fill, Size::Auto).columns(align.len());
        ui.grid(grid, |ui| {
            for (runs, align) in cells.iter().zip(align) {
                let align = match align {
                    Alignment::Center => TextAlign::Center,
                    Alignment::Right => TextAlign::Right,
                    _ => TextAlign::Left,
                };
                stack(ui, 0.0, style.padding / 2.0, |ui| {
                    lines(ui, runs, style, color, style.font_size, head, align, link);
                });
            }
        });
    };
    let line = |ui: &mut Ui| {
        ui.frame(Frame::new(Size::Fill, Size::Px(1.0), style.rule));
    };
    stack(ui, 0.0, 0.0, |ui| {
        let top = ui.frame(Frame::new(Size::Fill, Size::Auto, style.quote_background));
        top.add(ui, |ui| row(ui, head, true));
        line(ui);
        for cells in rows {
            row(ui, cells, false);
            line(ui);
        }
    });
}

/// A padded box with a color behind what `f` adds to it.
fn boxed(ui: &mut Ui, style: &MarkdownStyle, color: Color, f: impl FnOnce(&mut Ui)) {
    let card = ui.frame(Frame::new(Size::Fill, Size::Auto, color).radius(style.radius));
    card.add(ui, |ui| {
        stack(ui, style.gap, style.padding, f);
    });
}

fn list(
    ui: &mut Ui,
    start: Option<u64>,
    items: &[Item],
    style: &MarkdownStyle,
    color: Color,
    link: &Callback<str>,
) {
    stack(ui, style.gap / 2.0, 0.0, |ui| {
        for (i, item) in items.iter().enumerate() {
            let marker = match (item.checked, start) {
                (Some(true), _) => "☑".to_string(),
                (Some(false), _) => "☐".to_string(),
                (None, Some(n)) => format!("{}.", n + i as u64),
                (None, None) => "•".to_string(),
            };
            let row = StackLayout::horizontal(Size::Fill, Size::Auto).gap(style.marker_gap);
            ui.stack(row, |ui| {
                Text::new(&marker)
                    .font(style.font)
                    .font_size(style.font_size)
                    .color(style.muted)
                    .width(Size::Px(style.marker_width))
                    .build(ui);
                stack(ui, style.gap / 2.0, 0.0, |ui| {
                    blocks_in(ui, &item.blocks, style, color, link)
                });
            });
        }
    });
}
