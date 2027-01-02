use crate::StackHandle;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, Ui,
    layout::{GridLayout, Padding, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Font, Size, Span, TextAlign},
    widgets::{
        common::{Callback, Placement},
        image::Image,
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

/// The pixels of an image in a `Markdown`, four bytes of RGBA a pixel, row by row.
#[derive(Clone)]
pub struct MarkdownImage {
    pub rgba: Arc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
}

type Loader = Rc<RefCell<Option<Box<dyn FnMut(&str) -> Option<MarkdownImage>>>>>;

/// What the handlers of a `Markdown` do for what is drawn.
#[derive(Clone, Default)]
struct Handlers {
    link: Callback<str>,
    images: Loader,
}

/// Reads and changes a built `Markdown`.
#[derive(Clone)]
pub struct MarkdownHandle {
    pub root: FrameHandle,
    source: Rc<RefCell<String>>,
    style: Rc<Cell<MarkdownStyle>>,
    handlers: Handlers,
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
        self.handlers.link.set(f);
    }

    /// Replaces what loads the images, see `Markdown::images`, and draws everything again. It also
    /// asks again for an image that was not there the last time.
    pub fn set_images(&self, ui: &mut Ui, f: impl FnMut(&str) -> Option<MarkdownImage> + 'static) {
        *self.handlers.images.borrow_mut() = Some(Box::new(f));
        self.rebuild(ui);
    }

    fn rebuild(&self, ui: &mut Ui) {
        self.root.clear(ui);
        let blocks = parse::parse(&self.source.borrow());
        let (style, handlers) = (self.style.get(), self.handlers.clone());
        self.root.add(ui, |ui| {
            stack(ui, style.gap, 0.0, |ui| {
                blocks_in(ui, &blocks, &style, style.text, &handlers)
            });
        });
    }
}

/// Formatted text from Markdown: headings, paragraphs, bold, italic, strikethrough, code, links,
/// quotes and alerts (`> [!NOTE]`), ordered, unordered, task and definition lists, tables,
/// footnotes, images and rules. The columns of a table are equally wide. Raw HTML shows as text,
/// but for comments and `<br>`, and front matter is left out.
///
/// An image shows its description, unless [`images`](Self::images) gives its pixels.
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
    images: Loader,
    placement: Placement,
}

impl Markdown {
    pub fn new(source: &str) -> Self {
        Self {
            source: source.to_string(),
            width: Size::Fill,
            style: MarkdownStyle::default(),
            on_link: None,
            images: Loader::default(),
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

    /// Gives the pixels of an image by its address as written, since Yoru does not read files or
    /// fetch anything itself. Where it gives `None`, the description shows.
    ///
    /// An image is on a line of its own, at its own size, and smaller where that does not fit.
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use yoru::widgets::{Markdown, MarkdownImage};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Markdown::new("![a white square](square)")
    ///     .images(|url| {
    ///         (url == "square").then(|| MarkdownImage {
    ///             rgba: Arc::new(vec![255; 64 * 64 * 4]),
    ///             width: 64,
    ///             height: 64,
    ///         })
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn images(self, f: impl FnMut(&str) -> Option<MarkdownImage> + 'static) -> Self {
        *self.images.borrow_mut() = Some(Box::new(f));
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
            handlers: Handlers {
                link: Callback::default(),
                images: self.images,
            },
        };
        if let Some(mut f) = self.on_link {
            handle.handlers.link.set(move |ui, url| f(ui, url));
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
    handlers: &Handlers,
) {
    for block in blocks {
        match block {
            Block::Heading(level, runs) => {
                let (size, align) = (style.heading(*level), TextAlign::Left);
                lines(ui, runs, style, color, size, true, align, handlers);
            }
            Block::Paragraph(runs) => {
                let (size, align) = (style.font_size, TextAlign::Left);
                lines(ui, runs, style, color, size, false, align, handlers);
            }
            Block::Table { align, head, rows } => {
                table(ui, align, head, rows, style, color, handlers);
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
                blocks_in(ui, inner, style, style.muted, handlers)
            }),
            Block::Definition(inner) => {
                let row = StackLayout::horizontal(Size::Fill, Size::Auto);
                ui.stack(row, |ui| {
                    let indent = Size::Px(style.marker_width);
                    ui.frame(Frame::new(indent, Size::Px(0.0), Color::TRANSPARENT));
                    stack(ui, style.gap / 2.0, 0.0, |ui| {
                        blocks_in(ui, inner, style, color, handlers)
                    });
                });
            }
            Block::List { start, items } => list(ui, *start, items, style, color, handlers),
            Block::Rule => {
                ui.frame(Frame::new(Size::Fill, Size::Px(1.0), style.rule));
            }
        }
    }
}

/// Runs that wrap to the width they are given, with the images there are pixels for between them.
#[allow(clippy::too_many_arguments)]
fn lines(
    ui: &mut Ui,
    runs: &[Run],
    style: &MarkdownStyle,
    color: Color,
    size: f32,
    bold: bool,
    align: TextAlign,
    handlers: &Handlers,
) {
    let text = |ui: &mut Ui, runs: &[Run]| {
        let spans = runs.iter().map(|run| span(run, style, bold));
        let link = handlers.link.clone();
        Text::rich(spans)
            .font(style.font)
            .font_size(size)
            .color(color)
            .height(Size::Auto)
            .align(align)
            .on_link(move |ui, url| link.call(ui, url))
            .build(ui);
    };
    let blank = |runs: &[Run]| runs.iter().all(|run| run.text.trim().is_empty());
    let mut from = 0;
    for (at, run) in runs.iter().enumerate() {
        let Some(url) = &run.image else { continue };
        let loaded = handlers.images.borrow_mut().as_mut().and_then(|f| f(url));
        let Some(image) = loaded else { continue };
        if !blank(&runs[from..at]) {
            text(ui, &runs[from..at]);
        }
        picture(
            ui,
            image,
            run.link.as_ref().filter(|&link| link != url),
            handlers,
        );
        from = at + 1;
    }
    // all of them where there was no image, even if that is nothing
    if from == 0 || !blank(&runs[from..]) {
        text(ui, &runs[from..]);
    }
}

/// An image at its own size, made smaller, with its proportions, where that is too wide.
fn picture(ui: &mut Ui, image: MarkdownImage, link: Option<&String>, handlers: &Handlers) {
    let (width, height) = (image.width as f32, image.height as f32);
    let mut frame = None;
    let room = stack(ui, 0.0, 0.0, |ui| {
        let shown = Image::new(image.rgba, image.width, image.height);
        frame = Some(shown.build(ui));
    });
    let Some(frame) = frame else { return };
    if let Some(url) = link.cloned()
        && let Some(mut on) = frame.set_handlers(ui)
    {
        let link = handlers.link.clone();
        on.on_click(move |ui, _, _| link.call(ui, &url));
    }

    // how wide it can be is only known once it was laid out
    let hook = Rc::new(Cell::new(None));
    let own = hook.clone();
    let added = ui.add_on_layout(move |ui| {
        if frame.is_stale(ui) {
            if let Some(hook) = own.take() {
                ui.remove_on_layout(hook);
            }
            return;
        }
        let Some(area) = room.area(ui) else { return };
        let wide = width.min(area.size.x());
        if wide <= 0.0 {
            return;
        }
        let Some(mut element) = frame.get_mut(ui) else {
            return;
        };
        // written only when it changes, or every layout would ask for another
        if !matches!(element.geometry.width, Size::Px(now) if now == wide) {
            element.geometry.width = Size::Px(wide);
            element.geometry.height = Size::Px(height * wide / width);
        }
    });
    hook.set(Some(added));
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
    handlers: &Handlers,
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
                    lines(
                        ui,
                        runs,
                        style,
                        color,
                        style.font_size,
                        head,
                        align,
                        handlers,
                    );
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
    handlers: &Handlers,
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
                    blocks_in(ui, &item.blocks, style, color, handlers)
                });
            });
        }
    });
}
