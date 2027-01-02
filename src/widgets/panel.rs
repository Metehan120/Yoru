use crate::{
    FrameHandle, Ui,
    raw_elements::{NodeId, frame::Frame},
    utils::{Color, Size},
};
use std::time::Duration;

/// A frame that takes children.
///
/// One that scrolls both ways:
///
/// ```
/// # use yoru::{widgets::{Panel, Rect}, utils::{Color, Size}};
/// # fn demo(ui: &mut yoru::Ui) {
/// Panel::new(Size::Px(400.0), Size::Px(300.0), Color::hex(0x181A20))
///     .scrollable(true)
///     .scrollable_x(true)
///     .build(ui, |ui| {
///         Rect::new(Size::Px(900.0), Size::Px(700.0), Color::hex(0xFFB454)).build(ui);
///     });
/// # }
/// ```
pub struct Panel {
    frame: Frame,
}

impl Panel {
    pub fn new(width: Size, height: Size, color: Color) -> Self {
        Self {
            frame: Frame::new(width, height, color),
        }
    }

    frame_methods!();
    rounded_methods!();

    /// Nothing behind it gets input, for popups and modals.
    ///
    /// The shade behind a modal:
    ///
    /// ```
    /// # use yoru::{widgets::Panel, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Panel::new(Size::Fill, Size::Fill, Color::rgba(0, 0, 0, 160))
    ///     .block_input(true)
    ///     .layer(100)
    ///     .build(ui, |_| {});
    /// # }
    /// ```
    pub fn block_input(mut self, block: bool) -> Self {
        self.frame = self.frame.block_input(block);
        self
    }

    /// Cuts off children outside of it.
    pub fn clip(mut self, clip: bool) -> Self {
        self.frame = self.frame.clip(clip);
        self
    }

    /// Cuts off children at its round corners too, see `Frame::round_clip`.
    pub fn round_clip(mut self, round: bool) -> Self {
        self.frame = self.frame.round_clip(round);
        self
    }

    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.frame = self.frame.scrollable(scrollable);
        self
    }

    pub fn scrollable_x(mut self, scrollable: bool) -> Self {
        self.frame = self.frame.scrollable_x(scrollable);
        self
    }

    pub fn scroll_bar(mut self, scroll_bar: bool) -> Self {
        self.frame = self.frame.scroll_bar(scroll_bar);
        self
    }

    /// Scrolls with a drag of its content too, see `Frame::drag_scroll`.
    pub fn drag_scroll(mut self, drag_scroll: bool) -> Self {
        self.frame = self.frame.drag_scroll(drag_scroll);
        self
    }

    /// How long it goes on after a drag is let go, instead of the window's
    /// `Ui::set_drag_scroll_time`.
    pub fn drag_scroll_time(mut self, time: Duration) -> Self {
        self.frame = self.frame.drag_scroll_time(time);
        self
    }

    /// Another color while the mouse is over it.
    pub fn hover(mut self, color: Color) -> Self {
        let base = self.frame.style.color;
        self.frame
            .add_on_hover(move |_, (mut s, _)| s.color = color);
        self.frame.add_on_leave(move |_, (mut s, _)| s.color = base);
        self
    }

    pub fn set_visible(ui: &mut Ui, id: impl Into<NodeId>, visible: bool) {
        let id = id.into();
        if let Some(mut f) = ui.frame_mut(id) {
            f.visible = visible;
        }
    }

    pub fn set_width(ui: &mut Ui, id: impl Into<NodeId>, width: Size) {
        let id = id.into();
        if let Some(mut f) = ui.frame_mut(id) {
            f.geometry.width = width;
        }
    }

    pub fn build(self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) -> FrameHandle {
        let id = ui.frame(self.frame);
        id.add(ui, children);
        id
    }
}
