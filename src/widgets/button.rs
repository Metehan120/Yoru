use crate::widgets::{ACCENT, ACCENT_HOVER, ON_ACCENT};
use crate::{
    Ui,
    raw_elements::{NodeId, frame::Frame, text},
    utils::{Color, Cursor, Font, Size, TextAlign, Vec2},
    widgets::common::{LINE_HEIGHT, Placement, line_height},
};

/// Colors and sizes of a `Button`.
#[derive(Clone, Copy)]
pub struct ButtonStyle {
    pub background: Color,
    pub hover: Color,
    pub text: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    pub font_size: f32,
    pub font: Font,
    pub align: TextAlign,
    pub padding: f32,
}

impl Default for ButtonStyle {
    fn default() -> Self {
        Self {
            background: ACCENT,
            hover: ACCENT_HOVER,
            text: ON_ACCENT,
            border_color: ACCENT,
            border_width: 0.0,
            radius: 8,
            font_size: 15.0,
            font: Font::Default,
            align: TextAlign::Center,
            padding: 0.0,
        }
    }
}

/// Changes a built `Button`.
///
/// ```
/// # use yoru::{widgets::{Button, ButtonStyle}};
/// # fn demo(ui: &mut yoru::Ui) {
/// let save = Button::new("Save", 120.0, 36.0).build(ui);
///
/// save.set_text(ui, "Saved");
/// save.set_style(ui, ButtonStyle { radius: 20, ..ButtonStyle::default() });
/// # }
/// ```
#[derive(Clone, Copy)]
pub struct ButtonHandle {
    pub root: NodeId,
    label: NodeId,
    width: f32,
    height: f32,
}

handle_methods!(ButtonHandle);

impl ButtonHandle {
    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        if let Some(mut l) = ui.text_mut(self.label) {
            l.text = text.to_string().into();
        }
    }

    pub fn set_style(&self, ui: &mut Ui, style: ButtonStyle) {
        if let Some(mut frame) = ui.frame_mut(self.root) {
            frame.style.color = style.background;
            frame.style.radius = style.radius.into();
            frame.style.border = style.border_width;
            frame.style.border_color = style.border_color;
            hover_colors(&mut frame, style);
        }
        self.layout_label(ui, style);
    }

    /// Resizes it. The handle keeps the old size, so a later `set_style` centers the label by that.
    pub fn set_size(&self, ui: &mut Ui, width: f32, height: f32, style: ButtonStyle) {
        if let Some(mut frame) = ui.frame_mut(self.root) {
            frame.geometry.width = Size::Px(width);
            frame.geometry.height = Size::Px(height);
        }
        Self {
            width,
            height,
            ..*self
        }
        .layout_label(ui, style);
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        ui.change_cursor(self.root, cursor);
    }

    /// ```
    /// # use yoru::{widgets::Button};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let play = Button::new("Play", 120.0, 36.0).build(ui);
    /// play.set_on_click(ui, move |ui| play.set_text(ui, "Pause"));
    /// # }
    /// ```
    pub fn set_on_click<F: FnMut(&mut Ui) + 'static>(&self, ui: &mut Ui, mut f: F) {
        if let Some(mut frame) = ui.frame_mut(self.root) {
            frame.set_on_click(move |ui, _| f(ui));
        }
    }

    fn layout_label(&self, ui: &mut Ui, style: ButtonStyle) {
        let line = line_height(style.font_size);
        if let Some(mut l) = ui.text_mut(self.label) {
            l.style.color = style.text;
            l.style.font_size = style.font_size;
            l.style.line_height = LINE_HEIGHT;
            l.style.font = style.font;
            l.align = style.align;
            l.geometry.width = Size::Px((self.width - 2.0 * style.padding).max(0.0));
            l.geometry.height = Size::Px(line);
            l.geometry.offset = Vec2::new(style.padding, (self.height - line) / 2.0);
        }
    }
}

fn hover_colors(frame: &mut Frame, style: ButtonStyle) {
    let (background, hover) = (style.background, style.hover);
    frame.set_on_hover(move |_, (mut s, _)| s.color = hover);
    frame.set_on_leave(move |_, (mut s, _)| s.color = background);
}

/// A clickable box with a centered label that changes color on hover.
///
/// ```
/// # use yoru::{widgets::Button};
/// # fn demo(ui: &mut yoru::Ui) {
/// let save = Button::new("Save", 120.0, 36.0)
///     .on_click(|_| println!("saving"))
///     .build(ui);
/// # }
/// ```
pub struct Button {
    label: String,
    width: f32,
    height: f32,
    style: ButtonStyle,
    on_click: Option<Box<dyn FnMut(&mut Ui)>>,
    placement: Placement,
}

impl Button {
    pub fn new(label: &str, width: f32, height: f32) -> Self {
        Self {
            label: label.to_string(),
            width,
            height,
            placement: Placement::new(Some(Cursor::Click)),
            style: ButtonStyle::default(),
            on_click: None,
        }
    }

    placement_builders!();

    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }

    /// The handler can keep its own state:
    ///
    /// ```
    /// # use yoru::{widgets::{Button, Text}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let status = Text::new("idle").build(ui);
    /// let mut clicks = 0;
    /// Button::new("Click me", 120.0, 36.0)
    ///     .on_click(move |ui| {
    ///         clicks += 1;
    ///         Text::set_text(ui, status, &format!("clicked {clicks} times"));
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_click<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        self.placement
            .frame(
                Size::Px(self.width),
                Size::Px(self.height),
                self.style.background,
            )
            .radius(self.style.radius)
            .border(self.style.border_width, self.style.border_color)
    }

    pub fn build(self, ui: &mut Ui) -> ButtonHandle {
        let root = ui.frame(self.frame());
        let Button {
            label,
            width,
            height,
            style,
            mut on_click,
            ..
        } = self;

        if let Some(mut frame) = ui.frame_mut(root) {
            hover_colors(&mut frame, style);
            frame.set_on_click(move |ui, _| {
                if let Some(f) = on_click.as_mut() {
                    f(ui);
                }
            });
        }

        let mut label_id = root;
        ui.child_of(root, |ui| {
            label_id = ui.text(text::RawText::new(
                label,
                Size::Px(0.0),
                Size::Px(0.0),
                style.font_size,
                style.text,
            ));
        });
        let handle = ButtonHandle {
            root,
            label: label_id,
            width,
            height,
        };
        handle.layout_label(ui, style);
        handle
    }
}
