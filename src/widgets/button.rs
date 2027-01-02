#[cfg(feature = "icons")]
use crate::utils::{Icon, Span};
use crate::widgets::motion::Motion;
use crate::widgets::theme::Widget;
use crate::{
    FrameHandle, TextHandle, Ui,
    raw_elements::{frame::Frame, text},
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
            background: Widget::Button.accent(),
            hover: Widget::Button.accent_hover(),
            text: Widget::Button.on_accent(),
            border_color: Widget::Button.accent(),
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
    motion: Motion,
    pub root: FrameHandle,
    label: TextHandle,
    width: f32,
    height: f32,
    hover_border: Option<Color>,
}

handle_methods!(ButtonHandle);

impl ButtonHandle {
    /// Keeps the icon, if there is one.
    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        if let Some(mut l) = self.label.get_mut(ui) {
            #[cfg(feature = "icons")]
            if let Some((icon, _)) = split_icon(&l.text) {
                l.set_spans(with_icon(icon, text));
                return;
            }
            l.text = text.to_string().into();
        }
    }

    /// Changes the icon, or adds one, and keeps the text.
    ///
    /// ```
    /// # use yoru::{widgets::Button, utils::Icon};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let play = Button::new("", 36.0, 36.0).icon(Icon::Play).build(ui);
    /// play.set_on_click(ui, move |ui| play.set_icon(ui, Icon::Pause));
    /// # }
    /// ```
    #[cfg(feature = "icons")]
    pub fn set_icon(&self, ui: &mut Ui, icon: Icon) {
        if let Some(mut l) = self.label.get_mut(ui) {
            let text = l.text.clone();
            let text = split_icon(&text).map_or(text.as_str(), |(_, text)| text);
            l.set_spans(with_icon(icon, text));
        }
    }

    pub fn set_style(&self, ui: &mut Ui, style: ButtonStyle) {
        if let Some(mut frame) = self.root.get_mut(ui) {
            frame.style.color = style.background;
            frame.style.radius = style.radius.into();
            frame.style.border = style.border_width;
            frame.style.border_color = style.border_color;
            self.set_hover(&mut frame, style);
        }
        self.layout_label(ui, style);
    }

    /// Resizes it. The handle keeps the old size, so a later `set_style` centers the label by that.
    pub fn set_size(&self, ui: &mut Ui, width: f32, height: f32, style: ButtonStyle) {
        if let Some(mut frame) = self.root.get_mut(ui) {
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
        let _ = self.root.set_cursor(ui, cursor);
    }

    /// ```
    /// # use yoru::{widgets::Button};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let play = Button::new("Play", 120.0, 36.0).build(ui);
    /// play.set_on_click(ui, move |ui| play.set_text(ui, "Pause"));
    /// # }
    /// ```
    pub fn set_on_click<F: FnMut(&mut Ui) + 'static>(&self, ui: &mut Ui, mut f: F) {
        if let Some(mut element) = self.root.get_mut(ui) {
            element.set_on_click(move |ui, _| f(ui));
        }
    }

    fn set_hover(&self, frame: &mut Frame, style: ButtonStyle) {
        let border = style.border_color;
        self.motion.hover_border(
            frame,
            self.root,
            [style.background, border],
            [style.hover, self.hover_border.unwrap_or(border)],
        );
    }

    fn layout_label(&self, ui: &mut Ui, style: ButtonStyle) {
        let line = line_height(style.font_size);
        if let Some(mut l) = self.label.get_mut(ui) {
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

/// Between an icon and the text after it.
#[cfg(feature = "icons")]
const ICON_GAP: &str = "  ";

#[cfg(feature = "icons")]
fn with_icon(icon: Icon, text: &str) -> impl Iterator<Item = Span> {
    let text = (!text.is_empty()).then(|| Span::new([ICON_GAP, text].concat()));
    std::iter::once(Span::icon(icon)).chain(text)
}

/// The icon a label starts with, and the text after it.
#[cfg(feature = "icons")]
fn split_icon(label: &str) -> Option<(Icon, &str)> {
    let mut chars = label.chars();
    let icon = Icon::from_char(chars.next()?)?;
    let text = chars.as_str();
    Some((icon, text.strip_prefix(ICON_GAP).unwrap_or(text)))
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
    motion: Motion,
    label: String,
    #[cfg(feature = "icons")]
    icon: Option<Icon>,
    width: f32,
    height: f32,
    style: ButtonStyle,
    hover_border: Option<Color>,
    on_click: Option<Box<dyn FnMut(&mut Ui)>>,
    placement: Placement,
}

impl Button {
    pub fn new(label: &str, width: f32, height: f32) -> Self {
        Self {
            label: label.to_string(),
            motion: Motion::default(),
            #[cfg(feature = "icons")]
            icon: None,
            width,
            height,
            placement: Placement::new(Some(Cursor::Click)),
            style: ButtonStyle::default(),
            hover_border: None,
            on_click: None,
        }
    }

    placement_builders!();

    /// An icon before the label, or alone when the label is empty:
    ///
    /// ```
    /// # use yoru::{widgets::Button, utils::Icon};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Button::new("Save", 120.0, 36.0).icon(Icon::Save).build(ui);
    /// Button::new("", 36.0, 36.0).icon(Icon::Trash2).build(ui);
    /// # }
    /// ```
    #[cfg(feature = "icons")]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    animated_builder!(motion);

    backdrop_builder!("the button", placement.backdrop);

    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }

    /// Another color for the border while the mouse is over it, for a style with a `border_width`.
    /// It stays when the style is changed later.
    ///
    /// ```
    /// # use yoru::{utils::Color, widgets::{Button, ButtonStyle}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Button::new("Open", 120.0, 36.0)
    ///     .style(ButtonStyle {
    ///         border_width: 1.0,
    ///         border_color: Color::hex(0x2E313B),
    ///         ..ButtonStyle::default()
    ///     })
    ///     .hover_border(Color::WHITE)
    ///     .build(ui);
    /// # }
    /// ```
    pub fn hover_border(mut self, color: Color) -> Self {
        self.hover_border = Some(color);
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
    ///         status.set_text(ui, &format!("clicked {clicks} times"));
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
        #[cfg(feature = "icons")]
        let icon = self.icon;
        let Button {
            label,
            width,
            height,
            style,
            hover_border,
            mut on_click,
            motion,
            ..
        } = self;

        if let Some(mut frame) = root.get_mut(ui) {
            frame.set_on_click(move |ui, _| {
                if let Some(f) = on_click.as_mut() {
                    f(ui);
                }
            });
        }

        let mut label_id = None;
        root.add(ui, |ui| {
            label_id = Some(ui.text(text::RawText::new(
                label,
                Size::Px(0.0),
                Size::Px(0.0),
                style.font_size,
                style.text,
            )));
        });
        let handle = ButtonHandle {
            root: root,
            label: label_id.expect("child_of runs its closure"),
            width,
            height,
            motion,
            hover_border,
        };
        if let Some(mut frame) = root.get_mut(ui) {
            handle.set_hover(&mut frame, style);
        }
        #[cfg(feature = "icons")]
        if let Some(icon) = icon {
            handle.set_icon(ui, icon);
        }
        handle.layout_label(ui, style);
        handle
    }
}
