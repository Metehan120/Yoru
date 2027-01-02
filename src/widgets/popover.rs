use crate::widgets::motion::Motion;
use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, NodeId, Ui,
    layout::{Align, Justify},
    utils::{Backdrop, Color, Size, Vec2},
    widgets::{Modal, ModalHandle, ModalStyle, dropdown::place, menu::fit},
};

/// Above a modal it is opened from, below the dropdowns and menus in it.
const LAYER: u16 = 220;

/// Colors of a `Popover`.
#[derive(Clone, Copy)]
pub struct PopoverStyle {
    pub background: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    /// Alpha 0 for no shadow.
    pub shadow: Color,
}

impl Default for PopoverStyle {
    fn default() -> Self {
        Self {
            background: WidgetColor::Card.of(Widget::Popover, Color::hex(0x1B1D24)),
            border_color: WidgetColor::Border.of(Widget::Popover, Color::hex(0x3A3D48)),
            border_width: 1.0,
            radius: 10,
            shadow: Color::rgba(0, 0, 0, 140),
        }
    }
}

fn modal_style(style: PopoverStyle) -> ModalStyle {
    ModalStyle {
        backdrop: Color::TRANSPARENT,
        card: style.background,
        border_color: style.border_color,
        border_width: style.border_width,
        radius: style.radius,
        shadow: style.shadow,
    }
}

/// Opens and closes a built `Popover`.
#[derive(Clone)]
pub struct PopoverHandle {
    /// The box that holds the content.
    pub card: FrameHandle,
    /// What the card is in, which is moved to where it opens.
    holder: NodeId,
    modal: ModalHandle,
}

impl PopoverHandle {
    pub fn set_style(&self, ui: &mut Ui, style: PopoverStyle) {
        self.modal.set_style(ui, modal_style(style));
    }

    pub fn is_open(&self) -> bool {
        self.modal.is_open()
    }

    /// Shows it under a node, or above it when only that fits, and inside the window.
    pub fn open_below(&self, ui: &mut Ui, anchor: impl Into<NodeId>) {
        let Some(anchor) = ui.area(anchor.into()) else {
            return;
        };
        let window = ui.window_size();
        let size = self.card.wanted_size(ui).unwrap_or(Vec2::ZERO);
        let at = place(anchor.pos, anchor.size.y(), size, window);
        if let Some(mut holder) = ui.stack_mut(self.holder) {
            holder.geometry.offset = fit(at, size, window);
        }
        self.modal.open(ui);
    }

    /// Does not call `on_close`.
    pub fn close(&self, ui: &mut Ui) {
        self.modal.close(ui);
    }

    /// Closes it and removes it, with the content, from the window.
    pub fn remove(&self, ui: &mut Ui) {
        self.modal.remove(ui);
    }

    /// Replaces the handler, see `Popover::on_close`.
    pub fn set_on_close<F: FnMut(&mut Ui) + 'static>(&self, f: F) {
        self.modal.set_on_close(f);
    }
}

/// A box with any content that opens under a button. A click outside or Escape closes it, and that
/// click does not go on to what is behind. It is built once and hidden, so what is in it keeps its
/// state between openings.
///
/// ```
/// # use yoru::{utils::Size, widgets::{Button, ColorPicker, Popover}};
/// # fn demo(ui: &mut yoru::Ui) {
/// let colors = Popover::new(Size::Px(272.0), Size::Px(270.0)).build(ui, |ui| {
///     ColorPicker::new(240.0).at((16.0, 16.0)).build(ui);
/// });
///
/// let button = Button::new("Color", 120.0, 36.0).build(ui);
/// button.set_on_click(ui, move |ui| colors.open_below(ui, button.root));
/// # }
/// ```
pub struct Popover {
    modal: Modal,
    style: PopoverStyle,
}

impl Popover {
    /// The size of the box, in pixels or `Auto`.
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            modal: Modal::new(width, height).layer(LAYER),
            style: PopoverStyle::default(),
        }
    }

    /// How long it takes to open, or `None` to open at once, see `Modal::animated`.
    ///
    /// ```
    /// # use yoru::{utils::Size, widgets::Popover};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let menu = Popover::new(Size::Px(240.0), Size::Px(160.0))
    ///     .animated(None)
    ///     .build(ui, |_| {});
    /// # }
    /// ```
    pub fn animated(mut self, duration: impl Into<Option<std::time::Duration>>) -> Self {
        self.modal = self.modal.animated(duration);
        self
    }

    /// `animated` for a widget that passes on what it was told, or that it was not.
    pub(crate) fn motion(mut self, motion: Motion) -> Self {
        self.modal.motion = motion;
        self
    }

    /// Makes the box glass, see `Modal::backdrop`.
    pub fn backdrop(mut self, backdrop: Backdrop) -> Self {
        self.modal = self.modal.backdrop(backdrop);
        self
    }

    pub fn style(mut self, style: PopoverStyle) -> Self {
        self.style = style;
        self
    }

    /// Called when the user closes it with a click outside or Escape, and not when the app does
    /// with `close`.
    pub fn on_close<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.modal = self.modal.on_close(f);
        self
    }

    /// `content` adds what goes in the box.
    pub fn build(self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> PopoverHandle {
        let style = self.style;
        // a modal without the shade, whose card is not in the middle
        let modal = self.modal.style(modal_style(style)).build(ui, content);
        let holder = modal.root.children(ui)[0];
        if let Some(mut stack) = ui.stack_mut(holder) {
            stack.align = Align::Start;
            stack.justify = Justify::Start;
        }
        PopoverHandle {
            card: modal.card,
            holder,
            modal,
        }
    }
}
