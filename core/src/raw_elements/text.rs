//! `RawText`, the element behind every piece of text, and how it looks.

use std::sync::Arc;

use crate::{
    Ui,
    gpu::TextItem,
    mutable::{GeometryMut, StyleMut},
    raw_elements::{Drag, Geometry, events::Handlers},
    utils::{Bounds, Color, Cursor, Font, Size, Span, Spans, TextAlign, Weight, Wrap},
};

/// How a text looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub color: Color,
    pub font_size: f32,
    pub font: Font,
    pub weight: Weight,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// Extra room after every letter, in pixels. Negative tightens.
    pub letter_spacing: f32,
    /// The distance between lines as a multiple of `font_size`.
    pub line_height: f32,
    pub wrap: Wrap,
    /// The most lines shown, the last ending in "…" if the text goes on. 0 is no limit.
    pub max_lines: u16,
    /// Whether text that runs out of the box ends in "…" at the last line that fits.
    pub ellipsis: bool,
    /// How far the outline around the glyphs reaches, in pixels. 0 is none.
    pub outline: f32,
    pub outline_color: Color,
}

impl Style {
    /// `font_size` at the usual line height, 1.25.
    pub fn new(font_size: f32, color: Color) -> Self {
        Self {
            color,
            font_size,
            font: Font::Default,
            weight: Weight::NORMAL,
            italic: false,
            underline: false,
            strikethrough: false,
            letter_spacing: 0.0,
            line_height: 1.25,
            wrap: Wrap::Word,
            max_lines: 0,
            ellipsis: false,
            outline: 0.0,
            outline_color: Color::rgb(0, 0, 0),
        }
    }

    /// The distance between lines in pixels.
    pub fn line_px(&self) -> f32 {
        self.font_size * self.line_height
    }
}

/// The element behind all text. Unlike the `Text` widget it is not selectable by default.
pub struct RawText {
    pub text: Arc<String>,
    pub visible: bool,
    pub align: TextAlign,
    pub style: Style,
    pub geometry: Geometry,
    pub selectable: bool,
    /// Whether a selection that runs across texts goes past it. It can still be selected alone.
    pub exclude_from_global: bool,
    /// Whether a click gives it the focus.
    pub focus_on_click: bool,
    /// Whether it keeps the events it does not take from everything behind it, its parent
    /// included. The wheel always passes. On by default.
    pub block_under: bool,
    /// The mouse cursor shown over this element and its children.
    pub cursor: Option<Cursor>,
    pub selection: Option<(usize, usize)>,
    pub selection_color: Color,
    /// See `set_spans`.
    pub(crate) spans: Option<Arc<Spans>>,
    pub handlers: Option<Box<Handlers<Style>>>,
    /// Whether Escape takes the focus away.
    pub escape: bool,
}

impl RawText {
    pub fn new(text: String, width: Size, height: Size, font_size: f32, color: Color) -> Self {
        Self {
            text: Arc::new(text),
            geometry: Geometry::new(width, height),
            style: Style::new(font_size, color),
            visible: true,
            cursor: None,
            align: TextAlign::Left,
            selectable: false,
            exclude_from_global: false,
            focus_on_click: false,
            block_under: true,
            selection: None,
            selection_color: Color::rgba(255, 180, 84, 90),
            handlers: None,
            escape: true,
            spans: None,
        }
    }

    geometry_builders!();
    handler_setters!(Style);

    /// ```
    /// # use yoru::{raw_elements::text::RawText, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let mut label = RawText::new("42".into(), Size::Px(80.0), Size::Px(24.0), 16.0, Color::hex(0xFFFFFF));
    /// label.set_on_drag(|_, _, drag| println!("{}", drag.delta.x()));
    /// ui.text(label);
    /// # }
    /// ```
    pub fn set_on_drag<F>(&mut self, f: F)
    where
        F: FnMut(&mut Ui, (StyleMut<'_, Style>, GeometryMut<'_>), &Drag) + 'static,
    {
        self.handlers_mut().drag = Some(Box::new(f));
    }

    /// ```
    /// # use yoru::{raw_elements::text::RawText, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let mut label = RawText::new("42".into(), Size::Px(80.0), Size::Px(24.0), 16.0, Color::hex(0xFFFFFF));
    /// label.set_on_wheel(|_, dy| {
    ///     println!("{dy}");
    ///     true
    /// });
    /// ui.text(label);
    /// # }
    /// ```
    pub fn set_on_wheel<F: FnMut(&mut Ui, f32) -> bool + 'static>(&mut self, f: F) {
        self.handlers_mut().input.wheel = Some(Box::new(f));
    }

    /// Called with the link of a span made with `Span::link` when it is clicked.
    ///
    /// ```
    /// # use yoru::{raw_elements::text::RawText, utils::{Color, Size, Span}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let mut note = RawText::new(String::new(), Size::Fill, Size::Px(20.0), 15.0, Color::hex(0xFFFFFF))
    ///     .rich([Span::new("see "), Span::new("the docs").underline().link("https://docs.rs")]);
    /// note.set_on_link(|_, link| println!("open {link}"));
    /// ui.text(note);
    /// # }
    /// ```
    pub fn set_on_link<F: FnMut(&mut Ui, &str) + 'static>(&mut self, f: F) {
        self.handlers_mut().input.link = Some(Box::new(f));
    }

    pub fn centered(mut self, center: bool) -> Self {
        self.align = if center {
            TextAlign::Center
        } else {
            TextAlign::Left
        };
        self
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    pub fn focus_on_click(mut self, focus: bool) -> Self {
        self.focus_on_click = focus;
        self
    }

    /// See `block_under`.
    pub fn block_under(mut self, block: bool) -> Self {
        self.block_under = block;
        self
    }

    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Keeps the text out of selections that run across texts: it is skipped when one passes
    /// over it, and a selection that starts in it stays in it. It can still be selected alone.
    pub fn exclude_from_global(mut self, exclude: bool) -> Self {
        self.exclude_from_global = exclude;
        self
    }

    /// The selected byte range in order, if anything is selected. `selection` holds
    /// `(anchor, caret)`, so it can run backwards.
    pub fn selected_range(&self) -> Option<(usize, usize)> {
        let (anchor, caret) = self.selection?;
        (anchor != caret).then(|| (anchor.min(caret), anchor.max(caret)))
    }

    pub fn color(mut self, color: Color) -> Self {
        self.style.color = color;
        self
    }

    /// An outline around the glyphs, `width` pixels out, up to 8. It reads best in an opaque
    /// color. Each glyph is drawn several times for it, more the wider it is.
    pub fn outline(mut self, width: f32, color: Color) -> Self {
        self.style.outline = width;
        self.style.outline_color = color;
        self
    }

    pub fn font(mut self, font: Font) -> Self {
        self.style.font = font;
        self
    }

    pub fn weight(mut self, weight: Weight) -> Self {
        self.style.weight = weight;
        self
    }

    pub fn bold(self) -> Self {
        self.weight(Weight::BOLD)
    }

    pub fn italic(mut self) -> Self {
        self.style.italic = true;
        self
    }

    pub fn underline(mut self) -> Self {
        self.style.underline = true;
        self
    }

    pub fn strikethrough(mut self) -> Self {
        self.style.strikethrough = true;
        self
    }

    /// See `Style::letter_spacing`.
    pub fn letter_spacing(mut self, px: f32) -> Self {
        self.style.letter_spacing = px;
        self
    }

    /// See `Style::line_height`.
    pub fn line_height(mut self, line_height: f32) -> Self {
        self.style.line_height = line_height;
        self
    }

    pub fn wrap(mut self, wrap: Wrap) -> Self {
        self.style.wrap = wrap;
        self
    }

    /// See `Style::max_lines`.
    pub fn max_lines(mut self, lines: u16) -> Self {
        self.style.max_lines = lines;
        self
    }

    /// See `Style::ellipsis`.
    pub fn ellipsis(mut self) -> Self {
        self.style.ellipsis = true;
        self
    }

    /// `set_spans` as a builder.
    pub fn rich(mut self, spans: impl IntoIterator<Item = Span>) -> Self {
        self.set_spans(spans);
        self
    }

    /// Replaces the text with these pieces, each in its own style. Setting `text` afterwards
    /// drops the styles.
    pub fn set_spans(&mut self, spans: impl IntoIterator<Item = Span>) {
        let spans = Spans::new(spans);
        self.text = spans.text.clone();
        self.spans = Some(Arc::new(spans));
        self.selection = None;
    }

    /// The spans, if they are still the ones of `text`.
    fn current_spans(&self) -> Option<&Arc<Spans>> {
        self.spans
            .as_ref()
            .filter(|s| Arc::ptr_eq(&s.text, &self.text))
    }

    /// The link of the span holding byte `at`.
    pub fn link_at(&self, at: usize) -> Option<Arc<str>> {
        self.current_spans()?.run_at(at)?.link.clone()
    }

    /// Whether any span is a link.
    pub fn has_links(&self) -> bool {
        self.current_spans()
            .is_some_and(|s| s.runs.iter().any(|run| run.link.is_some()))
    }

    pub fn to_item(&self) -> TextItem {
        TextItem {
            text: self.text.clone(),
            style: self.style,
            spans: self.current_spans().cloned(),
            size: self.geometry.size.get(),
            pos: self.geometry.pos.get(),
            transform: 0,
            clip: Bounds::ZERO,
            align: self.align,
        }
    }
}
