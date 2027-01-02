use crate::StackHandle;
use crate::widgets::motion::Motion;
use std::time::Duration;
use yoru_core::states::StateId;

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, Ui,
    layout::{Align, Justify, StackLayout},
    raw_elements::{frame::Frame, text},
    utils::{Backdrop, Color, Cursor, Font, Size, Vec2},
    widgets::common::{at_root, glass, text_box},
};

/// Above menus and modals, below tooltips.
const LAYER: u16 = 400;
/// Between the messages, and between them and the edge of the window.
const GAP: f32 = 8.0;
const MARGIN: f32 = 16.0;

/// Colors and sizes of the messages of a `Toast`.
#[derive(Clone, Copy)]
pub struct ToastStyle {
    pub background: Color,
    pub text: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    pub font_size: f32,
    pub font: Font,
    pub padding: Vec2,
    /// Longer text wraps.
    pub max_width: f32,
}

impl Default for ToastStyle {
    fn default() -> Self {
        Self {
            background: WidgetColor::Surface.of(Widget::Toast, Color::hex(0x22242C)),
            text: Widget::Toast.text(),
            border_color: WidgetColor::Border.of(Widget::Toast, Color::hex(0x3A3D48)),
            border_width: 1.0,
            radius: 8,
            font_size: 15.0,
            font: Font::Default,
            padding: Vec2::new(16.0, 10.0),
            max_width: 320.0,
        }
    }
}

/// Shows messages with a built `Toast`.
#[derive(Clone, Copy)]
pub struct ToastHandle {
    motion: Motion,
    /// The column of the messages, a root of its own.
    pub root: StackHandle,
    duration: Duration,
    /// A `ToastStyle` of the window.
    style: StateId,
    backdrop: Option<Backdrop>,
}

impl ToastHandle {
    /// The look of the messages that `show` adds from now on.
    pub fn set_style(&self, ui: &mut Ui, style: ToastStyle) {
        if let Some(state) = ui.shared_state::<ToastStyle>(self.style) {
            *state.borrow_mut() = style;
        }
    }

    /// Adds a message after those already shown. A click takes it away early, and so does
    /// `ui.remove_element` with the id returned.
    pub fn show(&self, ui: &mut Ui, text: impl Into<String>) -> FrameHandle {
        let style = ui.shared_state::<ToastStyle>(self.style);
        let style = style.map_or_else(ToastStyle::default, |style| *style.borrow());
        self.show_styled(ui, text, style)
    }

    /// `show` with another style, for example for an error.
    ///
    /// ```
    /// # use yoru::{utils::Color, widgets::{Toast, ToastStyle}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let toast = Toast::new().build(ui);
    /// let error = ToastStyle { border_color: Color::hex(0xE5484D), ..ToastStyle::default() };
    /// toast.show_styled(ui, "Could not save", error);
    /// # }
    /// ```
    pub fn show_styled(
        &self,
        ui: &mut Ui,
        text: impl Into<String>,
        style: ToastStyle,
    ) -> FrameHandle {
        let text = text.into();
        let size = text_box(ui, &text, style.font_size, style.font, style.max_width);
        let outer = size + style.padding * 2.0;

        let mut card = Frame::new(Size::Px(outer.x()), Size::Px(outer.y()), style.background)
            .radius(style.radius)
            .border(style.border_width, style.border_color)
            .shadow(Vec2::new(0.0, 8.0), 18.0, Color::rgba(0, 0, 0, 140));
        card = glass(card, self.backdrop);
        card.cursor = Some(Cursor::Click);

        let mut shown = None;
        self.root.add(ui, |ui| {
            let id = ui.frame(card);
            shown = Some(id);
            self.motion.slide(ui, id, Vec2::ZERO, Vec2::new(24.0, 0.0));
            id.add(ui, |ui| {
                ui.text(
                    text::RawText::new(
                        text,
                        Size::Px(size.x()),
                        Size::Px(size.y()),
                        style.font_size,
                        style.text,
                    )
                    .font(style.font)
                    .at(style.padding),
                );
            });
            if let Some(mut element) = id.get_mut(ui) {
                element.set_on_click(move |ui, _| {
                    let _ = id.remove(ui);
                });
            }
            id.after(ui, self.duration, |ui, id| {
                let _ = id.remove(ui);
            });
        });
        shown.expect("child_of runs its closure")
    }

    /// Takes away every message.
    pub fn clear(&self, ui: &mut Ui) {
        let _ = self.root.clear(ui);
    }
}

/// Short messages at an edge of the window that go away by themselves. Build one for the window,
/// and `show` as many messages as needed: they stack up. Only the messages take input, not the
/// room around them.
///
/// ```
/// # use yoru::widgets::{Button, Toast};
/// # fn demo(ui: &mut yoru::Ui) {
/// let toast = Toast::new().build(ui);
/// Button::new("Save", 120.0, 36.0)
///     .on_click(move |ui| {
///         toast.show(ui, "Saved");
///     })
///     .build(ui);
/// # }
/// ```
pub struct Toast {
    motion: Motion,
    duration: Duration,
    align: Align,
    top: bool,
    style: ToastStyle,
    backdrop: Option<Backdrop>,
}

impl Default for Toast {
    fn default() -> Self {
        Self::new()
    }
}

impl Toast {
    /// At the bottom right, for four seconds each.
    pub fn new() -> Self {
        Self {
            duration: Duration::from_secs(4),
            align: Align::End,
            top: false,
            motion: Motion::default(),
            style: ToastStyle::default(),
            backdrop: None,
        }
    }

    /// How long a message stays.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// At the left, the middle or the right of the window.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// At the top of the window instead of the bottom.
    pub fn top(mut self, top: bool) -> Self {
        self.top = top;
        self
    }

    animated_builder!(motion);

    backdrop_builder!("the messages", backdrop);

    pub fn style(mut self, style: ToastStyle) -> Self {
        self.style = style;
        self
    }

    pub fn build(self, ui: &mut Ui) -> ToastHandle {
        let mut column = StackLayout::vertical(Size::Fill, Size::Fill)
            .gap(GAP)
            .padding(MARGIN)
            .align(self.align)
            .justify(if self.top {
                Justify::Start
            } else {
                Justify::End
            });
        column.geometry.layer = LAYER;
        // a root of its own, so no parent clips or moves it
        let root = at_root(ui).stack(column, |_| {});
        ToastHandle {
            root,
            duration: self.duration,
            style: ui.add_state(self.style).id,
            backdrop: self.backdrop,
            motion: self.motion,
        }
    }
}
