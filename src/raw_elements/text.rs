//! `RawText`, the element behind every piece of text, and how it looks.

use std::sync::Arc;

use crate::{
    Ui,
    gpu::TextItem,
    mutable::{GeometryMut, StyleMut},
    raw_elements::{Drag, Geometry, events::Handlers},
    utils::{Bounds, Color, Cursor, Font, Look, Size, Span, Spans, TextAlign},
};

/// How a text looks.
#[derive(Clone, Copy)]
pub struct Style {
    pub color: Color,
    pub font_size: f32,
    pub font: Font,
    pub bold: bool,
    pub italic: bool,
}

/// The element behind all text. Unlike the `Text` widget it is not selectable by default.
pub struct RawText {
    pub text: Arc<String>,
    pub visible: bool,
    pub align: TextAlign,
    pub style: Style,
    pub geometry: Geometry,
    pub selectable: bool,
    /// Whether a click gives it the focus.
    pub focus_on_click: bool,
    /// The mouse cursor shown over this element and its children.
    pub cursor: Option<Cursor>,
    pub selection: Option<(usize, usize)>,
    pub selection_color: Color,
    /// See `set_spans`.
    pub(crate) spans: Option<Arc<Spans>>,
    pub(crate) handlers: Option<Box<Handlers<Style>>>,
    /// Whether Escape takes the focus away.
    pub escape: bool,
}

impl RawText {
    pub fn new(text: String, width: Size, height: Size, font_size: f32, color: Color) -> Self {
        Self {
            text: Arc::new(text),
            geometry: Geometry::new(width, height),
            style: Style {
                color,
                font_size,
                font: Font::Default,
                bold: false,
                italic: false,
            },
            visible: true,
            cursor: None,
            align: TextAlign::Left,
            selectable: false,
            focus_on_click: false,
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

    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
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

    pub fn font(mut self, font: Font) -> Self {
        self.style.font = font;
        self
    }

    pub fn bold(mut self) -> Self {
        self.style.bold = true;
        self
    }

    pub fn italic(mut self) -> Self {
        self.style.italic = true;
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

    pub(crate) fn look(&self) -> Look<'_> {
        Look {
            font: self.style.font,
            bold: self.style.bold,
            italic: self.style.italic,
            spans: self.current_spans().map(|s| &**s),
        }
    }

    pub(crate) fn to_item(&self) -> TextItem {
        TextItem {
            text: self.text.clone(),
            font_size: self.style.font_size,
            font: self.style.font,
            bold: self.style.bold,
            italic: self.style.italic,
            spans: self.current_spans().cloned(),
            size: self.geometry.size.get(),
            pos: self.geometry.pos.get(),
            transform: 0,
            color: self.style.color.get_color(),
            clip: Bounds::ZERO,
            align: self.align,
        }
    }
}
