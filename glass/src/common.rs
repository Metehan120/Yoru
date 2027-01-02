//! What every glass widget has, as those of `yoru` do.

use std::time::Duration;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use yoru::__private::Motion;
use yoru_core::FrameHandle;

use yoru::widgets::TextInput;
use yoru_core::{
    NodeId, Ui,
    input::{KeyEvent, MouseEvent},
    utils::{Cursor, Vec2},
};

/// A handler of events of type `E` that the builder and the widget share.
pub(crate) type Shared<E> = Rc<RefCell<dyn FnMut(&mut Ui, NodeId, &E)>>;

/// Where a widget goes, and the input it is given beside its own.
#[derive(Clone)]
pub(crate) struct Place {
    pub at: Vec2,
    pub visible: bool,
    pub cursor: Option<Cursor>,
    pub on_mouse: Option<Shared<MouseEvent>>,
    pub on_key: Option<Shared<KeyEvent>>,
    pub focus_on_click: bool,
    pub stay_focused_on_escape: bool,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            at: Vec2::ZERO,
            visible: true,
            cursor: None,
            on_mouse: None,
            on_key: None,
            focus_on_click: false,
            stay_focused_on_escape: false,
        }
    }
}

impl Place {
    /// Where it is and whether it shows, for a widget whose input goes to a part of it.
    pub fn outer(&self, ui: &mut Ui, id: FrameHandle) {
        if let Some(mut frame) = id.get_mut(ui) {
            frame.geometry.offset = self.at;
            frame.visible = self.visible;
        }
    }

    pub fn apply(&self, ui: &mut Ui, id: FrameHandle) {
        self.outer(ui, id);
        let Some(mut frame) = id.get_mut(ui) else {
            return;
        };
        if self.cursor.is_some() {
            frame.cursor = self.cursor;
        }
        frame.focus_on_click = self.focus_on_click;
        frame.escape = !self.stay_focused_on_escape;
        if let Some(f) = self.on_key.clone() {
            frame.set_on_key(move |ui, id, event| (f.borrow_mut())(ui, id, event));
        }
        if let Some(f) = self.on_mouse.clone() {
            frame.set_on_mouse(move |ui, id, event| (f.borrow_mut())(ui, id, event));
        }
    }

    /// Gives the field of a widget its input, but not its place.
    pub fn field(&self, mut input: TextInput) -> TextInput {
        if let Some(cursor) = self.cursor {
            input = input.change_cursor(cursor);
        }
        if let Some(f) = self.on_key.clone() {
            input = input.on_key(move |ui, id, event| (f.borrow_mut())(ui, id, event));
        }
        if let Some(f) = self.on_mouse.clone() {
            input = input.on_mouse(move |ui, id, event| (f.borrow_mut())(ui, id, event));
        }
        input.stay_focused_on_escape(self.stay_focused_on_escape)
    }
}

type Slot<T> = Option<Box<dyn FnMut(&mut Ui, T)>>;

/// A callback shared by a widget's handle and its handlers. It is taken out while it runs, so it
/// can use the widget, or set a new callback.
pub(crate) struct Callback<T>(Rc<Cell<Slot<T>>>);

impl<T> Clone for Callback<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Default for Callback<T> {
    fn default() -> Self {
        Self(Rc::default())
    }
}

impl<T: 'static> Callback<T> {
    pub fn new(f: Slot<T>) -> Self {
        Self(Rc::new(Cell::new(f)))
    }

    pub fn set(&self, f: impl FnMut(&mut Ui, T) + 'static) {
        self.0.set(Some(Box::new(f)));
    }

    pub fn call(&self, ui: &mut Ui, value: T) {
        if let Some(mut f) = self.0.take() {
            f(ui, value);
            // unless the callback put another in its place
            let new = self.0.take();
            self.0.set(new.or(Some(f)));
        }
    }
}

/// How long an animation runs that takes `usual` by default, which is not at all when they are off.
pub(crate) fn time(motion: Motion, usual: Duration) -> Duration {
    motion.time(usual).unwrap_or_default()
}

/// The builder of widgets that animate, which keep it in `motion`.
macro_rules! animated_builder {
    () => {
        /// How long its animations take, or `None` for none. It goes over
        /// `GlobalWidgetTheme::set_animations`, which it follows unless this is set.
        pub fn animated(mut self, duration: impl Into<Option<std::time::Duration>>) -> Self {
            self.motion = yoru::__private::Motion::new(duration.into());
            self
        }
    };
}

/// The builders of a widget with a `place`.
macro_rules! placement_builders {
    () => {
        /// Where it is, from its parent's top left corner.
        pub fn at(mut self, offset: impl Into<yoru_core::utils::Vec2>) -> Self {
            self.place.at = offset.into();
            self
        }

        /// Whether it is shown, which it is unless set.
        pub fn visible(mut self, visible: bool) -> Self {
            self.place.visible = visible;
            self
        }

        /// Raw presses, releases, moves and wheel on the widget.
        pub fn on_mouse<F>(mut self, f: F) -> Self
        where
            F: FnMut(&mut yoru_core::Ui, yoru_core::NodeId, &yoru_core::input::MouseEvent)
                + 'static,
        {
            self.place.on_mouse = Some(std::rc::Rc::new(std::cell::RefCell::new(f)));
            self
        }

        /// Key events while it has the focus.
        pub fn on_key<F>(mut self, f: F) -> Self
        where
            F: FnMut(&mut yoru_core::Ui, yoru_core::NodeId, &yoru_core::input::KeyEvent) + 'static,
        {
            self.place.on_key = Some(std::rc::Rc::new(std::cell::RefCell::new(f)));
            self
        }

        /// Whether a click gives it the focus.
        pub fn focus_on_click(mut self, focus: bool) -> Self {
            self.place.focus_on_click = focus;
            self
        }

        /// Keeps the focus on it when Escape is pressed.
        pub fn stay_focused_on_escape(mut self, stay: bool) -> Self {
            self.place.stay_focused_on_escape = stay;
            self
        }

        /// The mouse cursor over it.
        pub fn change_cursor(mut self, cursor: yoru_core::utils::Cursor) -> Self {
            self.place.cursor = Some(cursor);
            self
        }
    };
}

/// The `style` builder of a widget that keeps it in `style: Option<GlassStyle>`.
macro_rules! style_builder {
    ($(#[$doc:meta])*) => {
        $(#[$doc])*
        pub fn style(mut self, style: crate::GlassStyle) -> Self {
            self.style = Some(style);
            self
        }
    };
}

/// What every handle with a `root` frame can do.
macro_rules! handle_methods {
    ($handle:ident) => {
        impl From<$handle> for yoru_core::NodeId {
            fn from(handle: $handle) -> Self {
                handle.root.id
            }
        }

        impl $handle {
            /// Moves the widget.
            pub fn set_at(
                &self,
                ui: &mut yoru_core::Ui,
                offset: impl Into<yoru_core::utils::Vec2>,
            ) {
                if let Some(mut frame) = self.root.get_mut(ui) {
                    frame.geometry.offset = offset.into();
                }
            }

            /// Shows or hides it.
            pub fn set_visible(&self, ui: &mut yoru_core::Ui, visible: bool) {
                if let Some(mut element) = self.root.get_mut(ui) {
                    element.visible = visible;
                }
            }

            /// Changes the mouse cursor over it.
            pub fn change_cursor(
                &self,
                ui: &mut yoru_core::Ui,
                cursor: yoru_core::utils::Cursor,
            ) -> Result<(), yoru_core::UiError> {
                self.root.set_cursor(ui, cursor)
            }
        }
    };
}
