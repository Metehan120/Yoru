use std::sync::Arc;

use crate::{
    elements::{
        Geometry, Handler, KeyHandler, MouseEvent, MouseHandler, MoveHandler, NodeId, Pointer,
    },
    gpu::TextItem,
    ui::Ui,
    utils::{Color, Cursor, Font, Look, Size, Span, Spans, TextAlign, Vec2},
};

#[derive(Clone, Copy)]
pub struct Style {
    pub color: Color,
    pub font_size: f32,
    pub font: Font,
    pub bold: bool,
    pub italic: bool,
}

pub struct Text {
    pub text: Arc<String>,
    pub visible: bool,
    pub align: TextAlign,
    pub style: Style,
    pub geometry: Geometry,
    pub selectable: bool,
    /// The mouse cursor shown over this element and its children.
    pub cursor: Option<Cursor>,
    pub selection: Option<(usize, usize)>,
    pub selection_color: Color,
    /// See `set_spans`.
    pub(crate) spans: Option<Arc<Spans>>,
    pub(crate) on_click: Option<Handler<Style>>,
    pub(crate) on_mouse: Option<MouseHandler>,
    pub(crate) on_hover: Option<Handler<Style>>,
    pub(crate) on_move: Option<MoveHandler<Style>>,
    pub(crate) on_leave: Option<Handler<Style>>,
    pub(crate) on_focus: Option<Handler<Style>>,
    pub(crate) on_blur: Option<Handler<Style>>,
    pub(crate) on_key: Option<KeyHandler>,
    /// Whether Escape takes the focus away.
    pub escape: bool,
}

impl Text {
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
            selection: None,
            selection_color: Color::rgba(124, 92, 255, 110),
            on_leave: None,
            on_click: None,
            on_mouse: None,
            on_move: None,
            on_focus: None,
            on_blur: None,
            on_hover: None,
            on_key: None,
            escape: true,
            spans: None,
        }
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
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

    pub fn at(mut self, offset: Vec2) -> Self {
        self.geometry.offset = offset;
        self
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

    pub const fn current_layer(&self) -> u16 {
        self.geometry.layer
    }

    pub fn set_on_hover<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_hover = Some(Box::new(f));
    }

    pub fn set_on_move<F: FnMut(&mut Ui, (&mut Style, &mut Geometry), &Pointer) + 'static>(
        &mut self,
        f: F,
    ) {
        self.on_move = Some(Box::new(f));
    }

    pub fn set_on_leave<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_leave = Some(Box::new(f));
    }

    pub fn set_on_click<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_click = Some(Box::new(f));
    }

    pub fn stay_focused_on_escape(mut self, focus: bool) -> Self {
        self.escape = !focus;
        self
    }

    pub fn set_on_key<F: FnMut(&mut Ui, NodeId, &crate::input::KeyEvent) + 'static>(
        &mut self,
        f: F,
    ) {
        self.on_key = Some(Box::new(f));
    }

    /// Raw presses, releases, moves and wheel, see `MouseEvent`.
    pub fn set_on_mouse<F: FnMut(&mut Ui, NodeId, &MouseEvent) + 'static>(&mut self, f: F) {
        self.on_mouse = Some(Box::new(f));
    }

    pub fn set_on_focus<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_focus = Some(Box::new(f));
    }

    pub fn set_on_blur<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_blur = Some(Box::new(f));
    }

    pub fn to_item(&self) -> TextItem {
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
            clip: [0.0; 4],
            align: self.align,
        }
    }
}
