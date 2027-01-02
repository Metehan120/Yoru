use crate::StackHandle;
use crate::{
    FrameHandle, Ui,
    layout::{Padding, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Size, Vec2},
};
use std::time::Duration;

/// Fills and scrolls a built `ScrollArea`.
#[derive(Clone, Copy)]
pub struct ScrollAreaHandle {
    pub root: FrameHandle,
    /// The row or column the children are in.
    pub content: StackHandle,
}

handle_methods!(ScrollAreaHandle);

impl ScrollAreaHandle {
    /// Adds more children after the ones already there.
    pub fn add(&self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) {
        self.content.add(ui, children);
    }

    /// Removes all children.
    pub fn clear(&self, ui: &mut Ui) {
        let _ = self.content.clear(ui);
    }

    /// How far it is scrolled.
    pub fn scroll(&self, ui: &Ui) -> Vec2 {
        self.root.scroll(ui).unwrap_or(Vec2::ZERO)
    }

    /// Kept inside the content by the next frame.
    ///
    /// ```
    /// # use yoru::{widgets::ScrollArea, utils::{Size, Vec2}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let log = ScrollArea::new(Size::Px(320.0), Size::Px(200.0)).build(ui, |_| {});
    /// log.scroll_to(ui, Vec2::ZERO);
    /// # }
    /// ```
    pub fn scroll_to(&self, ui: &mut Ui, scroll: impl Into<Vec2>) {
        if let Some(mut f) = self.root.get_mut(ui) {
            f.geometry.scroll = scroll.into();
        }
    }
}

/// A column, or a row, of children that scrolls when it does not fit.
///
/// ```
/// # use yoru::{widgets::{ScrollArea, Text}, utils::Size};
/// # fn demo(ui: &mut yoru::Ui) {
/// let log = ScrollArea::new(Size::Px(320.0), Size::Px(200.0))
///     .gap(4.0)
///     .padding(8.0)
///     .build(ui, |ui| {
///         Text::new("started").build(ui);
///     });
///
/// log.add(ui, |ui| {
///     Text::new("another line").build(ui);
/// });
/// log.clear(ui);
/// # }
/// ```
pub struct ScrollArea {
    frame: Frame,
    horizontal: bool,
    gap: f32,
    padding: Padding,
}

impl ScrollArea {
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            frame: Frame::new(width, height, Color::TRANSPARENT),
            horizontal: false,
            gap: 0.0,
            padding: Padding::ZERO,
        }
    }

    frame_methods!();
    rounded_methods!();

    pub fn color(mut self, color: Color) -> Self {
        self.frame.style.color = color;
        self
    }

    /// A row that scrolls sideways, instead of a column.
    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    /// Cuts off children at its round corners too, see `Frame::round_clip`.
    pub fn round_clip(mut self, round: bool) -> Self {
        self.frame = self.frame.round_clip(round);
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

    pub fn build(self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) -> ScrollAreaHandle {
        let (frame, layout) = if self.horizontal {
            let layout = StackLayout::horizontal(Size::Auto, Size::Fill);
            (self.frame.scrollable_x(true), layout)
        } else {
            let layout = StackLayout::vertical(Size::Fill, Size::Auto);
            (self.frame.scrollable(true), layout)
        };
        let root = ui.frame(frame);
        let mut content = None;
        root.add(ui, |ui| {
            let layout = layout.gap(self.gap).padding(self.padding);
            content = Some(ui.stack(layout, children));
        });
        ScrollAreaHandle {
            root,
            content: content.expect("child_of runs its closure"),
        }
    }
}
