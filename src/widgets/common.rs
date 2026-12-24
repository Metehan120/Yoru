//! What the widgets are built from.

use std::{cell::RefCell, rc::Rc};

use crate::{
    Ui,
    raw_elements::frame::Frame,
    raw_elements::{KeyHandler, MouseHandler},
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
    pub focus_on_click: bool,
    pub stay_focused_on_escape: bool,
    pub on_key: Option<Rc<RefCell<KeyHandler>>>,
}

impl Placement {
    pub fn new(cursor: Option<Cursor>) -> Self {
        Self {
            at: Vec2::ZERO,
            visible: true,
            cursor,
            on_mouse: None,
            focus_on_click: false,
            stay_focused_on_escape: false,
            on_key: None,
        }
    }

    /// A widget's outer frame.
    pub fn frame(&self, width: Size, height: Size, color: Color) -> Frame {
        let mut frame = Frame::new(width, height, color)
            .at(self.at)
            .visible(self.visible);
        frame.cursor = self.cursor;
        frame.focus_on_click = self.focus_on_click;
        frame.escape = !self.stay_focused_on_escape;
        if let Some(f) = self.on_key.clone() {
            frame.set_on_key(move |ui, id, event| (f.borrow_mut())(ui, id, event));
        }
        if let Some(f) = self.on_mouse.clone() {
            frame.set_on_mouse(move |ui, id, event| (f.borrow_mut())(ui, id, event));
        }
        frame
    }
}

/// A `Ui` that adds roots, for what must not be clipped or moved by a parent, such as a popup.
pub(crate) fn at_root<'a>(ui: &'a mut Ui) -> Ui<'a> {
    ui.at_root()
}

/// An empty frame that a widget sizes and colors when it applies its style.
pub(crate) fn part(color: Color) -> Frame {
    Frame::new(Size::Px(0.0), Size::Px(0.0), color)
}

/// The line height of widget text, as a multiple of the font size. A label has to be given it too,
/// or it sits at the top of the room made for it.
pub(crate) const LINE_HEIGHT: f32 = 1.6;

/// The height of a line of widget text.
pub(crate) fn line_height(font_size: f32) -> f32 {
    font_size * LINE_HEIGHT
}

/// The builders of widgets with a `placement`.
macro_rules! placement_builders {
    () => {
        pub fn at(mut self, offset: impl Into<$crate::utils::Vec2>) -> Self {
            self.placement.at = offset.into();
            self
        }

        pub fn visible(mut self, visible: bool) -> Self {
            self.placement.visible = visible;
            self
        }

        /// Raw presses, releases, moves and wheel on the widget, see `MouseEvent`.
        ///
        /// Raw input, alongside the other handlers:
        ///
        /// ```
        /// # use yoru::{widgets::Button, input::{MouseButton, MouseKind}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Button::new("File", 80.0, 32.0)
        ///     .on_mouse(|_, _, event| {
        ///         if event.kind == MouseKind::Press(MouseButton::Right) {
        ///             println!("context menu");
        ///         }
        ///     })
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_mouse<F>(mut self, f: F) -> Self
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::MouseEvent) + 'static,
        {
            let f: $crate::raw_elements::MouseHandler = Box::new(f);
            self.placement.on_mouse = Some(std::rc::Rc::new(std::cell::RefCell::new(f)));
            self
        }

        /// Whether a click gives it the focus, which key events go to.
        pub fn focus_on_click(mut self, focus: bool) -> Self {
            self.placement.focus_on_click = focus;
            self
        }

        pub fn stay_focused_on_escape(mut self, stay: bool) -> Self {
            self.placement.stay_focused_on_escape = stay;
            self
        }

        /// Key events while it has the focus.
        ///
        /// Keys arrive while it has the focus:
        ///
        /// ```
        /// # use yoru::{widgets::Button, input::{ElementState, Key}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Button::new("Play", 80.0, 32.0)
        ///     .focus_on_click(true)
        ///     .on_key(|_, _, event| {
        ///         if event.state == ElementState::Pressed && event.logical_key == Key::Character(" ".into()) {
        ///             println!("play");
        ///         }
        ///     })
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_key<F>(mut self, f: F) -> Self
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::KeyEvent) + 'static,
        {
            let f: $crate::raw_elements::KeyHandler = Box::new(f);
            self.placement.on_key = Some(std::rc::Rc::new(std::cell::RefCell::new(f)));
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
            /// Moves the widget.
            pub fn set_at(&self, ui: &mut $crate::Ui, offset: impl Into<$crate::utils::Vec2>) {
                if let Some(mut f) = ui.frame_mut(self.root) {
                    f.geometry.offset = offset.into();
                }
            }

            pub fn set_visible(&self, ui: &mut $crate::Ui, visible: bool) {
                if let Some(mut f) = ui.frame_mut(self.root) {
                    f.visible = visible;
                }
            }
        }
    };
}
