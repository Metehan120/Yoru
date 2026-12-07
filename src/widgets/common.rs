//! What the widgets are built from.

use std::{cell::RefCell, rc::Rc};

use crate::{
    Ui,
    raw_elements::MouseHandler,
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Size, Vec2},
};

type Slot<A> = Option<Box<dyn FnMut(&mut Ui, &A)>>;

/// A user callback shared by a widget's handle and its handlers. It is taken out while it runs,
/// so it can use the widget, or set a new callback.
pub(crate) struct Callback<A: ?Sized>(Rc<RefCell<Slot<A>>>);

impl<A: ?Sized> Clone for Callback<A> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<A: ?Sized> Default for Callback<A> {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(None)))
    }
}

impl<A: ?Sized + 'static> Callback<A> {
    pub fn set(&self, f: impl FnMut(&mut Ui, &A) + 'static) {
        *self.0.borrow_mut() = Some(Box::new(f));
    }

    pub fn call(&self, ui: &mut Ui, value: &A) {
        let callback = self.0.borrow_mut().take();
        if let Some(mut f) = callback {
            f(ui, value);
            self.0.borrow_mut().get_or_insert(f);
        }
    }
}

/// Where a widget goes and how the mouse looks over it.
#[derive(Clone)]
pub(crate) struct Placement {
    pub at: Vec2,
    pub visible: bool,
    pub cursor: Option<Cursor>,
    pub on_mouse: Option<Rc<RefCell<MouseHandler>>>,
}

impl Placement {
    pub fn new(cursor: Option<Cursor>) -> Self {
        Self {
            at: Vec2::ZERO,
            visible: true,
            cursor,
            on_mouse: None,
        }
    }

    /// A widget's outer frame.
    pub fn frame(&self, width: Size, height: Size, color: Color) -> Frame {
        let mut frame = Frame::new(width, height, color)
            .at(self.at)
            .visible(self.visible);
        frame.cursor = self.cursor;
        if let Some(f) = self.on_mouse.clone() {
            frame.set_on_mouse(move |ui, id, event| (f.borrow_mut())(ui, id, event));
        }
        frame
    }
}

/// An empty frame that a widget sizes and colors when it applies its style.
pub(crate) fn part(color: Color) -> Frame {
    Frame::new(Size::Px(0.0), Size::Px(0.0), color)
}

/// The height of a line of widget text.
pub(crate) fn line_height(font_size: f32) -> f32 {
    font_size * 1.6
}

/// The builders of widgets with a `placement`.
macro_rules! placement_builders {
    () => {
        pub fn at(mut self, offset: $crate::utils::Vec2) -> Self {
            self.placement.at = offset;
            self
        }

        pub fn visible(mut self, visible: bool) -> Self {
            self.placement.visible = visible;
            self
        }

        /// Raw presses, releases, moves and wheel on the widget, see `MouseEvent`.
        pub fn on_mouse<F>(mut self, f: F) -> Self
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::MouseEvent) + 'static,
        {
            let f: $crate::raw_elements::MouseHandler = Box::new(f);
            self.placement.on_mouse = Some(std::rc::Rc::new(std::cell::RefCell::new(f)));
            self
        }

        pub fn change_cursor(mut self, cursor: $crate::utils::Cursor) -> Self {
            self.placement.cursor = Some(cursor);
            self
        }
    };
}

/// What every handle with a `root` frame can do.
macro_rules! handle_methods {
    ($handle:ident) => {
        impl From<$handle> for $crate::NodeId {
            fn from(handle: $handle) -> Self {
                handle.root
            }
        }

        impl $handle {
            pub fn set_at(&self, ui: &mut $crate::Ui, offset: $crate::utils::Vec2) {
                if let Some(f) = ui.frame_mut(self.root) {
                    f.geometry.offset = offset;
                }
            }

            pub fn set_visible(&self, ui: &mut $crate::Ui, visible: bool) {
                if let Some(f) = ui.frame_mut(self.root) {
                    f.visible = visible;
                }
            }
        }
    };
}
