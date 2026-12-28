#[cfg(feature = "icons")]
use crate::utils::Icon;
use crate::{
    Ui,
    input::{Drag, KeyEvent, Pinch, TouchpadEvent},
    raw_elements::{KeyHandler, MouseEvent, MouseHandler, NodeId, Pointer, text},
    raw_elements::{LinkHandler, PinchHandler, TouchpadHandler, WheelHandler},
    utils::{Color, Cursor, Font, Size, Span, TextAlign, Vec2, Weight, Wrap},
    widgets::common::line_height,
};

/// A piece of text, selectable by default.
///
/// ```
/// # use yoru::{widgets::Text, utils::{Color, Size}};
/// # fn demo(ui: &mut yoru::Ui) {
/// let title = Text::new("Settings")
///     .font_size(28.0)
///     .bold()
///     .color(Color::WHITE)
///     .width(Size::Px(240.0))
///     .build(ui);
///
/// Text::set_text(ui, title, "Preferences");
/// # }
/// ```
pub struct Text {
    cursor: Option<Cursor>,
    text: String,
    style: text::Style,
    width: Size,
    height: Option<Size>,
    align: TextAlign,
    at: Vec2,
    visible: bool,
    selectable: bool,
    exclude_from_global: bool,
    block_under: bool,
    selection_color: Option<Color>,
    spans: Option<Vec<Span>>,
    on_link: Option<LinkHandler>,
    on_click: Option<Box<dyn FnMut(&mut Ui)>>,
    on_mouse: Option<MouseHandler>,
    focus_on_click: bool,
    stay_focused_on_escape: bool,
    on_key: Option<KeyHandler>,
    on_hover: Option<Box<dyn FnMut(&mut Ui)>>,
    on_leave: Option<Box<dyn FnMut(&mut Ui)>>,
    on_move: Option<Box<dyn FnMut(&mut Ui, &Pointer)>>,
    on_drag: Option<Box<dyn FnMut(&mut Ui, &Drag)>>,
    on_wheel: Option<WheelHandler>,
    on_pinch: Option<PinchHandler>,
    on_touchpad: Option<TouchpadHandler>,
}

impl Text {
    /// Fills the width and is one line high unless set.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            style: text::Style::new(15.0, Color::WHITE),
            width: Size::Fill,
            height: None,
            align: TextAlign::Left,
            at: Vec2::ZERO,
            cursor: None,
            visible: true,
            selectable: true,
            exclude_from_global: false,
            block_under: true,
            selection_color: None,
            spans: None,
            on_link: None,
            on_click: None,
            on_mouse: None,
            focus_on_click: false,
            stay_focused_on_escape: false,
            on_key: None,
            on_hover: None,
            on_leave: None,
            on_move: None,
            on_drag: None,
            on_wheel: None,
            on_pinch: None,
            on_touchpad: None,
        }
    }

    /// Pieces of text, each in its own style.
    ///
    /// ```
    /// # use yoru::{widgets::Text, utils::{Color, Font, Span}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::rich([
    ///     Span::new("error: ").bold().color(Color::hex(0xFF5C5C)),
    ///     Span::new("expected "),
    ///     Span::new("u32").font(Font::Monospace).italic(),
    /// ])
    /// .build(ui);
    /// # }
    /// ```
    pub fn rich(spans: impl IntoIterator<Item = Span>) -> Self {
        Self {
            spans: Some(spans.into_iter().collect()),
            ..Self::new("")
        }
    }

    /// An icon in a square of `size`, with everything else a `Text` can do:
    ///
    /// ```
    /// # use yoru::{widgets::Text, utils::{Color, Icon}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::icon(Icon::Search, 20.0).color(Color::WHITE).at((12.0, 8.0)).build(ui);
    /// # }
    /// ```
    #[cfg(feature = "icons")]
    pub fn icon(icon: Icon, size: f32) -> Self {
        Self::rich([Span::icon(icon)])
            .font_size(size / Icon::SCALE)
            .line_height(Icon::SCALE)
            .selectable(false)
            .width(Size::Px(size))
            .height(Size::Px(size))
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

    pub fn font_size(mut self, font_size: f32) -> Self {
        self.style.font_size = font_size;
        self
    }

    pub fn font(mut self, font: Font) -> Self {
        self.style.font = font;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.style.color = color;
        self
    }

    /// Extra room after every letter, in pixels. Negative tightens.
    pub fn letter_spacing(mut self, px: f32) -> Self {
        self.style.letter_spacing = px;
        self
    }

    /// The distance between lines as a multiple of the font size, 1.25 unless set.
    pub fn line_height(mut self, line_height: f32) -> Self {
        self.style.line_height = line_height;
        self
    }

    pub fn wrap(mut self, wrap: Wrap) -> Self {
        self.style.wrap = wrap;
        self
    }

    /// Shows at most `lines` lines, the last ending in "…" if the text goes on. Without a
    /// `height` the text is made that many lines high.
    ///
    /// ```
    /// # use yoru::{widgets::Text, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("A synopsis far too long for the card it sits on, cut after two lines.")
    ///     .width(Size::Px(180.0))
    ///     .max_lines(2)
    ///     .build(ui);
    /// # }
    /// ```
    pub fn max_lines(mut self, lines: u16) -> Self {
        self.style.max_lines = lines;
        self
    }

    /// Ends the text in "…" at the last line that fits its box, or, with `Wrap::None`, where a
    /// line runs out of width.
    pub fn ellipsis(mut self) -> Self {
        self.style.ellipsis = true;
        self
    }

    /// The whole style at once.
    pub fn style(mut self, style: text::Style) -> Self {
        self.style = style;
        self
    }

    /// Called with the link of a span made with `Span::link` when it is clicked. The cursor is a
    /// hand over links.
    ///
    /// ```
    /// # use yoru::{widgets::Text, utils::{Color, Span}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::rich([
    ///     Span::new("read the "),
    ///     Span::new("changelog").underline().color(Color::hex(0x7AA2F7)).link("changelog"),
    /// ])
    /// .on_link(|_, link| println!("open {link}"))
    /// .build(ui);
    /// # }
    /// ```
    pub fn on_link<F: FnMut(&mut Ui, &str) + 'static>(mut self, f: F) -> Self {
        self.on_link = Some(Box::new(f));
        self
    }

    pub fn width(mut self, width: Size) -> Self {
        self.width = width;
        self
    }

    /// For wrapped text, which is otherwise given one line.
    pub fn height(mut self, height: Size) -> Self {
        self.height = Some(height);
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

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn change_cursor(mut self, cursor: Cursor) -> Self {
        self.cursor = Some(cursor);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// An outline around the glyphs, `width` pixels out, up to 8, to keep a text readable over a
    /// picture.
    ///
    /// ```
    /// use yoru::{utils::Color, widgets::Text};
    ///
    /// let _subtitle = Text::new("Over a video")
    ///     .color(Color::WHITE)
    ///     .outline(2.0, Color::BLACK);
    /// ```
    pub fn outline(mut self, width: f32, color: Color) -> Self {
        self.style.outline = width;
        self.style.outline_color = color;
        self
    }

    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Keeps the text out of selections that run across texts, see `Ui::disable_global_select`.
    /// A drag over it passes it by, and a selection that starts in it stays in it. It can still
    /// be selected alone.
    ///
    /// ```
    /// use yoru::widgets::Text;
    ///
    /// let _label = Text::new("Not part of a document selection").exclude_from_global(true);
    /// ```
    pub fn exclude_from_global(mut self, exclude: bool) -> Self {
        self.exclude_from_global = exclude;
        self
    }

    /// Whether it keeps the clicks, hover and drags it does not take from what is behind it,
    /// its parent included. On by default.
    pub fn block_under(mut self, block: bool) -> Self {
        self.block_under = block;
        self
    }

    pub fn selection_color(mut self, color: Color) -> Self {
        self.selection_color = Some(color);
        self
    }

    /// A text that works as a link:
    ///
    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("details")
    ///     .selectable(false)
    ///     .on_click(|_| println!("clicked"))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_click<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("details")
    ///     .on_hover(|_| println!("over"))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_hover<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_hover = Some(Box::new(f));
        self
    }

    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("details")
    ///     .on_leave(|_| println!("gone"))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_leave<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_leave = Some(Box::new(f));
        self
    }

    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("details")
    ///     .on_move(|_, pointer| println!("{:?}", pointer.local.get()))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_move<F: FnMut(&mut Ui, &Pointer) + 'static>(mut self, f: F) -> Self {
        self.on_move = Some(Box::new(f));
        self
    }

    /// A dragged text cannot be selected, as the drag takes the press.
    ///
    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("details")
    ///     .selectable(false)
    ///     .on_drag(|_, drag| println!("{:?}", drag.total.get()))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_drag<F: FnMut(&mut Ui, &Drag) + 'static>(mut self, f: F) -> Self {
        self.on_drag = Some(Box::new(f));
        self
    }

    /// Gets the wheel amount. Returning false passes it on to what is behind.
    ///
    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("details")
    ///     .on_wheel(|_, dy| {
    ///         println!("{dy}");
    ///         true
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_wheel<F: FnMut(&mut Ui, f32) -> bool + 'static>(mut self, f: F) -> Self {
        self.on_wheel = Some(Box::new(f));
        self
    }

    /// A pinch on a touchpad, see `Pinch`. Returning false passes it on to what is behind.
    ///
    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("details")
    ///     .on_pinch(|ui, id, pinch| {
    ///         if let Some(mut text) = ui.text_mut(id) {
    ///             text.style.font_size = (text.style.font_size * pinch.scale).clamp(8.0, 72.0);
    ///         }
    ///         true
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_pinch<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut Ui, NodeId, &Pinch) -> bool + 'static,
    {
        self.on_pinch = Some(Box::new(f));
        self
    }

    /// Raw scrolls, pinches, rotations and other touchpad gestures, see `TouchpadEvent`.
    ///
    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("details")
    ///     .on_touchpad(|_, _, event| println!("{:?} {:?}", event.phase, event.kind))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_touchpad<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut Ui, NodeId, &TouchpadEvent) + 'static,
    {
        self.on_touchpad = Some(Box::new(f));
        self
    }

    /// Replaces the text of a built `Text` and clears its selection.
    pub fn set_text(ui: &mut Ui, id: NodeId, text: &str) {
        if let Some(mut l) = ui.text_mut(id) {
            l.text = text.to_string().into();
            l.selection = None;
        }
    }

    /// Replaces the text of a built `Text` with styled pieces.
    ///
    /// ```
    /// # use yoru::{widgets::Text, utils::{Color, Span}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let status = Text::new("building").build(ui);
    /// Text::set_rich(ui, status, [
    ///     Span::new("ok ").color(Color::hex(0x30A46C)).bold(),
    ///     Span::new("build finished"),
    /// ]);
    /// # }
    /// ```
    pub fn set_rich(ui: &mut Ui, id: NodeId, spans: impl IntoIterator<Item = Span>) {
        if let Some(mut l) = ui.text_mut(id) {
            l.set_spans(spans);
        }
    }

    /// Whether a click gives it the focus, which key events go to.
    pub fn focus_on_click(mut self, focus: bool) -> Self {
        self.focus_on_click = focus;
        self
    }

    pub fn stay_focused_on_escape(mut self, stay: bool) -> Self {
        self.stay_focused_on_escape = stay;
        self
    }

    /// Key events while it has the focus.
    ///
    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("details")
    ///     .focus_on_click(true)
    ///     .on_key(|_, _, event| println!("{:?}", event.logical_key))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_key<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut Ui, NodeId, &KeyEvent) + 'static,
    {
        self.on_key = Some(Box::new(f));
        self
    }

    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("details")
    ///     .on_mouse(|_, _, event| println!("{:?}", event.kind))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_mouse<F: FnMut(&mut Ui, NodeId, &MouseEvent) + 'static>(mut self, f: F) -> Self {
        self.on_mouse = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> NodeId {
        // the first line with the room widgets give text, as before line heights could be set
        let line = self.style.line_px();
        let more = self.style.max_lines.saturating_sub(1) as f32;
        let first = line_height(self.style.font_size).max(line);
        let height = self
            .height
            .unwrap_or(Size::Px((first + line * more).ceil()));
        let mut element = text::RawText::new(self.text, self.width, height, 0.0, self.style.color)
            .align(self.align)
            .visible(self.visible)
            .selectable(self.selectable)
            .exclude_from_global(self.exclude_from_global)
            .block_under(self.block_under)
            .at(self.at);
        element.style = self.style;
        if let Some(f) = self.on_link {
            element.set_on_link(f);
        }
        if let Some(spans) = self.spans {
            element.set_spans(spans);
        }
        if let Some(color) = self.selection_color {
            element.selection_color = color;
        }
        if let Some(mut f) = self.on_click {
            element.set_on_click(move |ui, _| f(ui));
        }
        if let Some(mut f) = self.on_hover {
            element.set_on_hover(move |ui, _| f(ui));
        }
        if let Some(mut f) = self.on_leave {
            element.set_on_leave(move |ui, _| f(ui));
        }
        if let Some(mut f) = self.on_move {
            element.set_on_move(move |ui, _, pointer| f(ui, pointer));
        }
        if let Some(mut f) = self.on_drag {
            element.set_on_drag(move |ui, _, drag| f(ui, drag));
        }
        if let Some(f) = self.on_wheel {
            element.set_on_wheel(f);
        }
        if let Some(f) = self.on_pinch {
            element.set_on_pinch(f);
        }
        if let Some(f) = self.on_touchpad {
            element.set_on_touchpad(f);
        }
        element.cursor = self.cursor;
        if let Some(f) = self.on_mouse {
            element.set_on_mouse(f);
        }
        element.focus_on_click = self.focus_on_click;
        element.escape = !self.stay_focused_on_escape;
        if let Some(f) = self.on_key {
            element.set_on_key(f);
        }
        ui.text(element)
    }
}
