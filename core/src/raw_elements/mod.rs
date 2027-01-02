//! The elements everything is made of. You can build a whole interface from widgets without ever
//! touching these, and come here to make something custom.
//!
//! Every item in a window is a node of a tree, and each node holds one of four elements:
//!
//! - [`frame::Frame`]: a filled, bordered, shadowed or textured rect, with handlers. Circles, stars
//!   and images are frames too, with a `Shape` or a texture. It can have children.
//! - [`text::RawText`]: a text and how it looks, with selection and handlers.
//! - [`layout::StackLayout`]: a row or column that places its children.
//! - [`layout::GridLayout`]: a grid of wrapping cells that places its children.
//!
//! Each has a [`Geometry`]: how big it wants to be, where it sits in its parent, its layer
//! (what is drawn above what), rotation, clipping and scrolling, and the position and size the
//! last layout gave it. Everything about placement lives there, so the same rules apply to every
//! element.
//!
//! # Handlers
//!
//! `set_on_click`, `set_on_hover`, `set_on_key` and the like store a closure in the element. A
//! handler gets `&mut Ui`, so it can add, remove or change any element, itself included. It also
//! gets its own element's style and geometry to edit directly, such as the color on hover. The
//! window is redrawn only if the handler changed something.
//!
//! # Building your own
//!
//! A widget is just a function that adds elements. This one makes a hoverable pill with a label,
//! from the same parts the built-in widgets use:
//!
//! ```
//! # use yoru::{
//! #     FrameHandle, Ui,
//! #     raw_elements::frame::Frame,
//! #     utils::{Color, Size},
//! #     widgets::Text,
//! # };
//! fn badge(ui: &mut Ui, label: &str) -> FrameHandle {
//!     let mut frame = Frame::new(Size::Px(120.0), Size::Px(32.0), Color::hex(0x181A20)).radius(16);
//!     frame.set_on_hover(|_, (mut style, _)| style.color = Color::hex(0x2E313B));
//!     let badge = ui.frame(frame);
//!     ui.child_of(badge, |ui| {
//!         Text::new(label).build(ui);
//!     });
//!     badge
//! }
//! ```
//!
//! Later changes go through `ui.frame_mut(id)` and `ui.text_mut(id)`. They notice what was written,
//! and redo the layout only if a size could have changed, otherwise just the drawing. See
//! [`crate::mutable`].

use std::time::Duration;

use crate::{
    mutable::Change,
    utils::{Area, Corners, Cursor, Size, Vec2},
};

/// The builders of everything that owns a `Geometry` and can be hidden.
macro_rules! geometry_builders {
    () => {
        /// The offset inside a parent frame, a `Vec2` or `(x, y)`. Parent layouts place their
        /// children themselves.
        pub fn at(mut self, offset: impl Into<$crate::utils::Vec2>) -> Self {
            self.geometry.offset = offset.into();
            self
        }

        pub fn visible(mut self, visible: bool) -> Self {
            self.visible = visible;
            self
        }

        /// Degrees, around the middle, carrying children and input along.
        pub fn rotation(mut self, degrees: f32) -> Self {
            self.geometry.rotation = degrees;
            self
        }

        /// Cuts off children outside of it.
        pub fn clip(mut self, clip: bool) -> Self {
            self.geometry.clip = clip;
            self
        }

        /// Scrolls vertically, which also clips.
        pub fn scrollable(mut self, scrollable: bool) -> Self {
            self.geometry.scrollable = scrollable;
            self
        }

        /// Scrolls sideways, with the wheel, Shift and the wheel, or the bottom bar.
        pub fn scrollable_x(mut self, scrollable: bool) -> Self {
            self.geometry.scrollable_x = scrollable;
            self
        }

        pub fn scroll_bar(mut self, scroll_bar: bool) -> Self {
            self.geometry.scroll_bar = scroll_bar;
            self
        }

        /// Scrolls with a drag of its content too, and glides on from it. What is in it is then
        /// clicked as the button comes up, so that a drag clicks nothing. What has an `on_drag`
        /// of its own, such as a slider, keeps it.
        pub fn drag_scroll(mut self, drag_scroll: bool) -> Self {
            self.geometry.drag_scroll = drag_scroll;
            self
        }

        /// How long it goes on after a drag is let go, instead of the window's
        /// `Ui::set_drag_scroll_time`.
        pub fn drag_scroll_time(mut self, time: std::time::Duration) -> Self {
            self.geometry.drag_scroll_time = Some(time);
            self
        }

        /// Layers above its parent.
        pub const fn current_layer(&self) -> u16 {
            self.geometry.layer
        }
    };
}

#[macro_use]
pub(crate) mod events;
pub mod frame;
pub(crate) mod layout;
mod scrollbar;
pub mod text;

pub(crate) mod node_id;
pub use node_id::NodeId;

pub use events::{
    Drag, DragPhase, DropEvent, DropPhase, FileDrop, MouseEvent, MouseKind, Pinch, Pointer,
    TextEvent, TouchpadEvent, TouchpadKind,
};
pub use events::{
    DragHandler, Handler, KeyHandler, LinkHandler, MouseHandler, MoveHandler, PinchHandler,
    TextHandler, TouchpadHandler, WheelHandler,
};

use enum_dispatch::enum_dispatch;
use events::{Handlers, InputHandlers, Interest};
use frame::Frame;
use layout::{GridLayout, StackLayout};
use text::RawText;

/// The box of an element: what it asks for, and where the last layout put it.
#[derive(Clone, Copy)]
pub struct Geometry {
    pub width: Size,
    pub height: Size,
    /// As set with `at`.
    pub offset: Vec2,
    /// Set by layout.
    pub pos: Vec2,
    /// Set by layout.
    pub size: Vec2,
    /// Layers above its parent.
    pub layer: u16,
    /// In degrees.
    pub rotation: f32,

    pub clip: bool,
    /// Vertically.
    pub scrollable: bool,
    pub scrollable_x: bool,
    pub scroll_bar: bool,
    /// With a drag of its content.
    pub drag_scroll: bool,
    /// How long it goes on after one, `None` for the time of the window.
    pub drag_scroll_time: Option<Duration>,
    /// How far the content is scrolled.
    pub scroll: Vec2,
    /// The size of what it holds, set by layout.
    pub content: Vec2,
    /// The corners a round clip cuts, which its scrollbars stay out of. Set by layout.
    pub(crate) round: Corners,
    /// The border a round clip leaves free, likewise.
    pub(crate) border: f32,
}

impl Geometry {
    pub const fn new(width: Size, height: Size) -> Self {
        Self {
            width,
            height,
            offset: Vec2::ZERO,
            pos: Vec2::ZERO,
            size: Vec2::ZERO,
            layer: 0,
            rotation: 0.0,
            clip: false,
            scrollable: false,
            scrollable_x: false,
            scroll_bar: true,
            drag_scroll: false,
            drag_scroll_time: None,
            scroll: Vec2::ZERO,
            content: Vec2::ZERO,
            round: Corners::ZERO,
            border: 0.0,
        }
    }

    /// A fixed size in logical pixels.
    pub fn set_px(&mut self, width: f32, height: f32) {
        self.width = Size::Px(width);
        self.height = Size::Px(height);
    }

    /// The size asked for in a parent of size `parent`, where `Fill` gets `fill`.
    pub fn resolve(&self, parent: Vec2, fill: Vec2, wanted: Vec2) -> Vec2 {
        Vec2::new(
            self.width.resolve_in(parent.x(), fill.x(), wanted.x()),
            self.height.resolve_in(parent.y(), fill.y(), wanted.y()),
        )
    }

    /// Where the last layout put it, in window coordinates.
    pub fn area(&self) -> Area {
        Area::new(self.pos, self.size)
    }

    /// Whether a point is inside `area`. Rotation is not considered.
    pub fn contains(&self, point: Vec2) -> bool {
        self.area().contains(point)
    }

    pub fn scrolls(&self) -> bool {
        self.scrollable || self.scrollable_x
    }

    /// Whether it scrolls and has more than it shows.
    pub(crate) fn overflows(&self) -> bool {
        let max = self.max_scroll();
        self.scrollable && max.y() > 0.0 || self.scrollable_x && max.x() > 0.0
    }

    /// The furthest the content can be scrolled.
    pub fn max_scroll(&self) -> Vec2 {
        (self.content - self.size).max(Vec2::ZERO)
    }

    /// `scroll` kept within the content, on the axes that scroll.
    pub fn clamped_scroll(&self, scroll: Vec2) -> Vec2 {
        let max = self.max_scroll();
        let clamp = |on: bool, v: f32, max: f32| if on { v.min(max).max(0.0) } else { v };
        Vec2::new(
            clamp(self.scrollable_x, scroll.x(), max.x()),
            clamp(self.scrollable, scroll.y(), max.y()),
        )
    }

    /// Takes the axes of `delta` that scroll, even at the end of the content. Returns the new
    /// scroll position and what is left for the elements behind.
    pub fn scroll_by(&self, delta: Vec2) -> (Vec2, Vec2) {
        let left = Vec2::new(
            if self.scrollable_x { 0.0 } else { delta.x() },
            if self.scrollable { 0.0 } else { delta.y() },
        );
        (self.clamped_scroll(self.scroll + (delta - left)), left)
    }
}

/// What a node is.
#[enum_dispatch(ElementKind)]
pub enum Element {
    Frame(Frame),
    Text(RawText),
    Stack(StackLayout),
    Grid(GridLayout),
}

/// What the tree asks of every element. Each one answers all of it, so a new element cannot fall
/// through a default by mistake.
#[enum_dispatch]
pub trait ElementKind {
    fn geometry(&self) -> &Geometry;

    fn geometry_mut(&mut self) -> &mut Geometry;

    fn visible(&self) -> bool;

    fn listens(&self, interest: Interest) -> bool;

    /// Whether it has handlers that take input.
    fn takes_input(&self) -> bool;

    /// Whether a click gives it the focus.
    fn focus_on_click(&self) -> bool;

    fn blocks_input(&self) -> bool;

    /// Only matters for hit targets, it does not make the node one.
    fn blocks_under(&self) -> bool;

    fn input_mut(&mut self) -> Option<&mut InputHandlers>;

    /// Whether Escape takes the focus away, for elements that can hold it.
    fn escape(&self) -> Option<bool>;

    /// The cursor shown over the element: its own, or the I-beam for selectable text.
    fn cursor(&self) -> Option<Cursor>;

    fn cursor_mut(&mut self) -> Option<&mut Option<Cursor>>;

    /// Whether the node has to be a hit target.
    fn interactive(&self) -> bool {
        self.takes_input() || self.cursor().is_some() || self.blocks_input()
    }
}

impl ElementKind for Frame {
    fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    fn geometry_mut(&mut self) -> &mut Geometry {
        &mut self.geometry
    }

    fn visible(&self) -> bool {
        self.visible
    }

    fn listens(&self, interest: Interest) -> bool {
        self.handlers.as_ref().is_some_and(|h| h.listens(interest))
    }

    fn takes_input(&self) -> bool {
        self.handlers.as_ref().is_some_and(|h| h.takes_input())
    }

    fn focus_on_click(&self) -> bool {
        self.focus_on_click
    }

    fn blocks_input(&self) -> bool {
        self.blocks_input
    }

    fn blocks_under(&self) -> bool {
        self.block_under
    }

    fn input_mut(&mut self) -> Option<&mut InputHandlers> {
        self.handlers.as_mut().map(|h| &mut h.input)
    }

    fn escape(&self) -> Option<bool> {
        Some(self.escape)
    }

    fn cursor(&self) -> Option<Cursor> {
        self.cursor
    }

    fn cursor_mut(&mut self) -> Option<&mut Option<Cursor>> {
        Some(&mut self.cursor)
    }
}

impl ElementKind for RawText {
    fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    fn geometry_mut(&mut self) -> &mut Geometry {
        &mut self.geometry
    }

    fn visible(&self) -> bool {
        self.visible
    }

    fn listens(&self, interest: Interest) -> bool {
        (interest == Interest::Select && self.selectable)
            || self.handlers.as_ref().is_some_and(|h| h.listens(interest))
    }

    fn takes_input(&self) -> bool {
        self.handlers.as_ref().is_some_and(|h| h.takes_input())
    }

    fn focus_on_click(&self) -> bool {
        self.focus_on_click
    }

    fn blocks_input(&self) -> bool {
        false
    }

    fn blocks_under(&self) -> bool {
        self.block_under
    }

    fn input_mut(&mut self) -> Option<&mut InputHandlers> {
        self.handlers.as_mut().map(|h| &mut h.input)
    }

    fn escape(&self) -> Option<bool> {
        Some(self.escape)
    }

    fn cursor(&self) -> Option<Cursor> {
        self.cursor.or(self.selectable.then_some(Cursor::Select))
    }

    fn cursor_mut(&mut self) -> Option<&mut Option<Cursor>> {
        Some(&mut self.cursor)
    }
}

/// A layout has no handlers and takes no input, so it answers the same for both kinds.
macro_rules! layout_kind {
    ($layout:ty) => {
        impl ElementKind for $layout {
            fn geometry(&self) -> &Geometry {
                &self.geometry
            }

            fn geometry_mut(&mut self) -> &mut Geometry {
                &mut self.geometry
            }

            fn visible(&self) -> bool {
                self.visible
            }

            fn listens(&self, _: Interest) -> bool {
                false
            }

            fn takes_input(&self) -> bool {
                false
            }

            fn focus_on_click(&self) -> bool {
                false
            }

            fn blocks_input(&self) -> bool {
                false
            }

            fn blocks_under(&self) -> bool {
                false
            }

            fn input_mut(&mut self) -> Option<&mut InputHandlers> {
                None
            }

            fn escape(&self) -> Option<bool> {
                None
            }

            fn cursor(&self) -> Option<Cursor> {
                None
            }

            fn cursor_mut(&mut self) -> Option<&mut Option<Cursor>> {
                None
            }
        }
    };
}

layout_kind!(StackLayout);
layout_kind!(GridLayout);

/// An element whose handlers get its own style and geometry to change.
pub(crate) trait Styled {
    type Style: Copy + 'static;
    /// What a write to the style asks for.
    const STYLE: Change;

    fn of(element: &mut Element) -> Option<&mut Self>;

    fn parts(
        &mut self,
    ) -> (
        &mut Self::Style,
        &mut Geometry,
        Option<&mut Handlers<Self::Style>>,
    );
}

macro_rules! styled {
    ($type:ident, $variant:ident, $style:ty, $change:expr) => {
        impl Styled for $type {
            type Style = $style;
            const STYLE: Change = $change;

            fn of(element: &mut Element) -> Option<&mut Self> {
                match element {
                    Element::$variant(e) => Some(e),
                    _ => None,
                }
            }

            fn parts(&mut self) -> (&mut $style, &mut Geometry, Option<&mut Handlers<$style>>) {
                (
                    &mut self.style,
                    &mut self.geometry,
                    self.handlers.as_deref_mut(),
                )
            }
        }
    };
}

styled!(Frame, Frame, frame::Style, Change::Paint);
// the font size changes the size of the text
styled!(RawText, Text, text::Style, Change::Layout);

#[cfg(test)]
mod test;
