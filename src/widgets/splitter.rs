use crate::StackHandle;
use crate::widgets::common::{Callback, after_layout};
use crate::widgets::motion::Motion;
use crate::widgets::theme::{Widget, WidgetColor};
use std::{cell::Cell, rc::Rc};

use crate::{
    FrameHandle, NodeId, Ui,
    input::DragPhase,
    layout::{Axis, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Size, Vec2},
};

/// Colors and size of the divider of a `Splitter`.
#[derive(Clone, Copy)]
pub struct SplitterStyle {
    pub divider: Color,
    /// Under the pointer.
    pub hover: Color,
    /// How thick it is, which is also how wide the part to grab is.
    pub thickness: f32,
}

impl Default for SplitterStyle {
    fn default() -> Self {
        Self {
            divider: WidgetColor::Border.of(Widget::Splitter, Color::hex(0x2E313B)),
            hover: Widget::Splitter.accent(),
            thickness: 6.0,
        }
    }
}

struct State {
    axis: Axis,
    /// The size of the first pane along the axis.
    size: Cell<f32>,
    /// What it was set to, which it has again once there is room for it.
    wanted: Cell<f32>,
    /// What it was when the drag began.
    grabbed: Cell<f32>,
    min_first: f32,
    min_second: f32,
    thickness: Cell<f32>,
}

impl State {
    /// `wanted` kept inside what the minimums leave of `total`, which is 0 until the first layout.
    /// The first pane wins when they do not both fit.
    fn clamp(&self, wanted: f32, total: f32) -> f32 {
        // before the first layout there is no total to keep inside of
        if total <= 0.0 {
            return wanted.max(self.min_first);
        }
        let most = (total - self.thickness.get() - self.min_second).max(self.min_first);
        wanted.clamp(self.min_first, most)
    }
}

/// Reads and changes a built `Splitter`.
#[derive(Clone)]
pub struct SplitterHandle {
    pub root: StackHandle,
    /// The left pane, or the top one.
    pub first: FrameHandle,
    pub divider: FrameHandle,
    /// The right pane, or the bottom one.
    pub second: FrameHandle,
    state: Rc<State>,
    on_resize: Callback<f32>,
    motion: Motion,
}

impl From<SplitterHandle> for NodeId {
    fn from(handle: SplitterHandle) -> Self {
        handle.root.id
    }
}

impl SplitterHandle {
    pub fn set_style(&self, ui: &mut Ui, style: SplitterStyle) {
        self.state.thickness.set(style.thickness);
        if let Some(mut frame) = self.divider.get_mut(ui) {
            frame.style.color = style.divider;
            match self.state.axis {
                Axis::Horizontal => frame.geometry.width = Size::Px(style.thickness),
                Axis::Vertical => frame.geometry.height = Size::Px(style.thickness),
            }
            self.motion
                .hover(&mut frame, self.divider, style.divider, style.hover);
        }
        self.fit(ui, self.state.wanted.get());
    }

    /// The size of the first pane, along the axis.
    pub fn size(&self) -> f32 {
        self.state.size.get()
    }

    /// Kept inside the minimums. Does not call `on_resize`.
    pub fn set_size(&self, ui: &mut Ui, size: f32) {
        self.resize(ui, size);
    }

    /// ```
    /// # use yoru::{utils::Size};
    /// # use yoru::widgets::{Splitter};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let split = Splitter::horizontal(Size::Fill, Size::Fill).build(ui, |_| {}, |_| {});
    /// split.set_on_resize(|_, size| println!("left pane is {size} wide"));
    /// # }
    /// ```
    pub fn set_on_resize<F: FnMut(&mut Ui, f32) + 'static>(&self, mut f: F) {
        self.on_resize.set(move |ui, &size| f(ui, size));
    }

    pub fn set_at(&self, ui: &mut Ui, offset: impl Into<Vec2>) {
        if let Some(mut s) = self.root.get_mut(ui) {
            s.geometry.offset = offset.into();
        }
    }

    pub fn set_visible(&self, ui: &mut Ui, visible: bool) {
        if let Some(mut element) = self.root.get_mut(ui) {
            element.visible = visible;
        }
    }

    /// Returns whether the size changed.
    fn resize(&self, ui: &mut Ui, wanted: f32) -> bool {
        let changed = self.fit(ui, wanted);
        self.state.wanted.set(self.state.size.get());
        changed
    }

    fn fit(&self, ui: &mut Ui, wanted: f32) -> bool {
        let state = &self.state;
        let total = self
            .root
            .area(ui)
            .map_or(0.0, |area| state.axis.main(area.size));
        let size = state.clamp(wanted, total);
        if size == state.size.get() {
            return false;
        }
        state.size.set(size);
        if let Some(mut pane) = self.first.get_mut(ui) {
            match state.axis {
                Axis::Horizontal => pane.geometry.width = Size::Px(size),
                Axis::Vertical => pane.geometry.height = Size::Px(size),
            }
        }
        true
    }
}

/// Two panes with a divider between them that is dragged to change how the room is shared. The
/// first pane has a size, and the second takes what is left.
///
/// ```
/// # use yoru::{utils::Size};
/// # use yoru::widgets::{Splitter, Text};
/// # fn demo(ui: &mut yoru::Ui) {
/// Splitter::horizontal(Size::Fill, Size::Fill)
///     .first_size(220.0)
///     .build(
///         ui,
///         |ui| {
///             Text::new("files").build(ui);
///         },
///         |ui| {
///             Text::new("editor").build(ui);
///         },
///     );
/// # }
/// ```
pub struct Splitter {
    motion: Motion,
    axis: Axis,
    width: Size,
    height: Size,
    first: f32,
    min_first: f32,
    min_second: f32,
    at: Vec2,
    visible: bool,
    style: SplitterStyle,
    on_resize: Option<Box<dyn FnMut(&mut Ui, f32)>>,
}

impl Splitter {
    fn new(axis: Axis, width: Size, height: Size) -> Self {
        Self {
            axis,
            motion: Motion::default(),
            width,
            height,
            first: 200.0,
            min_first: 80.0,
            min_second: 80.0,
            at: Vec2::ZERO,
            visible: true,
            style: SplitterStyle::default(),
            on_resize: None,
        }
    }

    /// Panes side by side, with the divider between them to drag left and right.
    pub fn horizontal(width: Size, height: Size) -> Self {
        Self::new(Axis::Horizontal, width, height)
    }

    /// Panes one above the other, with the divider between them to drag up and down.
    pub fn vertical(width: Size, height: Size) -> Self {
        Self::new(Axis::Vertical, width, height)
    }

    /// The size of the first pane to start with, 200 unless set.
    pub fn first_size(mut self, size: f32) -> Self {
        self.first = size;
        self
    }

    /// The least room each pane keeps, 80 unless set.
    pub fn min_sizes(mut self, first: f32, second: f32) -> Self {
        (self.min_first, self.min_second) = (first, second);
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    animated_builder!(motion);

    pub fn style(mut self, style: SplitterStyle) -> Self {
        self.style = style;
        self
    }

    /// Called with the new size of the first pane while the divider is dragged.
    ///
    /// ```
    /// # use yoru::{utils::Size};
    /// # use yoru::widgets::{Splitter};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Splitter::vertical(Size::Fill, Size::Fill)
    ///     .on_resize(|_, size| println!("top pane: {size}"))
    ///     .build(ui, |_| {}, |_| {});
    /// # }
    /// ```
    pub fn on_resize<F: FnMut(&mut Ui, f32) + 'static>(mut self, f: F) -> Self {
        self.on_resize = Some(Box::new(f));
        self
    }

    /// `first` and `second` add what goes in each pane. A pane cuts off what is outside of it.
    pub fn build(
        self,
        ui: &mut Ui,
        first: impl FnOnce(&mut Ui),
        second: impl FnOnce(&mut Ui),
    ) -> SplitterHandle {
        let (axis, style, motion) = (self.axis, self.style, self.motion);
        let clear = Color::TRANSPARENT;
        let state = Rc::new(State {
            axis,
            size: Cell::new(self.first.max(self.min_first)),
            wanted: Cell::new(self.first),
            grabbed: Cell::new(0.0),
            min_first: self.min_first,
            min_second: self.min_second,
            thickness: Cell::new(style.thickness),
        });

        let mut layout = StackLayout::new(axis, self.width, self.height);
        layout.geometry.offset = self.at;
        layout.visible = self.visible;

        // along the axis, then across it
        let across = Size::Fill;
        let along = |size: Size| match axis {
            Axis::Horizontal => (size, across),
            Axis::Vertical => (across, size),
        };

        let mut parts = None;
        let root = ui.stack(layout, |ui| {
            let (w, h) = along(Size::Px(state.size.get()));
            let pane1 = ui.frame(Frame::new(w, h, clear).clip(true));
            pane1.add(ui, first);

            let (w, h) = along(Size::Px(style.thickness));
            let mut divider = Frame::new(w, h, style.divider);
            divider.cursor = Some(match axis {
                Axis::Horizontal => Cursor::ResizeHorizontal,
                Axis::Vertical => Cursor::ResizeVertical,
            });
            let bar = ui.frame(divider);

            let (w, h) = along(Size::Fill);
            let pane2 = ui.frame(Frame::new(w, h, clear).clip(true));
            pane2.add(ui, second);
            parts = Some((pane1, bar, pane2));
        });
        let (pane1, bar, pane2) = parts.expect("stack runs its closure");

        let handle = SplitterHandle {
            root,
            first: pane1,
            divider: bar,
            second: pane2,
            state,
            on_resize: Callback::default(),
            motion,
        };
        if let Some(mut f) = self.on_resize {
            handle.on_resize.set(move |ui, &size| f(ui, size));
        }

        // it can get less room, or start with less than the first size
        let inner = handle.clone();
        after_layout(ui, root, move |ui| {
            inner.fit(ui, inner.state.wanted.get());
        });

        let inner = handle.clone();
        if let Some(mut frame) = bar.get_mut(ui) {
            let (rest, hover) = (style.divider, style.hover);
            motion.hover(&mut frame, bar, rest, hover);
            frame.set_on_drag(move |ui, _, drag| {
                if drag.phase == DragPhase::Start {
                    inner.state.grabbed.set(inner.state.size.get());
                    return;
                }
                // from where the drag began, so the pointer and the divider stay together after
                // the minimum was hit and left
                let wanted = inner.state.grabbed.get() + inner.state.axis.main(drag.total);
                if inner.resize(ui, wanted) {
                    inner.on_resize.call(ui, &inner.state.size.get());
                }
            });
        }
        handle
    }
}
