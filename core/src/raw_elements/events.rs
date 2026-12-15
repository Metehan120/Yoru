//! What input looks like, and where elements keep the handlers for it.

use std::path::PathBuf;

use winit::event::{KeyEvent, MouseButton};

use crate::{
    mutable::{GeometryMut, StyleMut},
    raw_elements::NodeId,
    ui::Ui,
    utils::Vec2,
};

/// Gets the element's own style and geometry to change.
pub type Handler<S> = Box<dyn FnMut(&mut Ui, (StyleMut<'_, S>, GeometryMut<'_>))>;
pub type MoveHandler<S> = Box<dyn FnMut(&mut Ui, (StyleMut<'_, S>, GeometryMut<'_>), &Pointer)>;
pub type DragHandler<S> = Box<dyn FnMut(&mut Ui, (StyleMut<'_, S>, GeometryMut<'_>), &Drag)>;
/// Gets the id of its node.
pub type UpdateHandler = Box<dyn FnMut(&mut Ui, NodeId)>;
pub type TextHandler = Box<dyn FnMut(&mut Ui, &TextEvent)>;
/// Gets the wheel amount (positive scrolls down). Returns false to pass the wheel on to what is behind.
pub type WheelHandler = Box<dyn FnMut(&mut Ui, f32) -> bool>;
pub type KeyHandler = Box<dyn FnMut(&mut Ui, NodeId, &KeyEvent)>;
pub type MouseHandler = Box<dyn FnMut(&mut Ui, NodeId, &MouseEvent)>;
pub type LinkHandler = Box<dyn FnMut(&mut Ui, &str)>;

/// What the mouse did.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MouseKind {
    Press(MouseButton),
    Release(MouseButton),
    Move,
    /// In pixels, positive is right and down.
    Wheel {
        dx: f32,
        dy: f32,
    },
}

/// Raw mouse input for `set_on_mouse`. It is delivered alongside click, drag and the other
/// handlers and takes nothing away from them. After a press, the same node gets the moves and
/// releases until every button is up, even outside of it.
///
/// ```
/// # use yoru::{widgets::Panel, utils::{Color, Size}, input::{MouseButton, MouseKind}};
/// # fn demo(ui: &mut yoru::Ui) {
/// Panel::new(Size::Px(300.0), Size::Px(200.0), Color::hex(0x181A20))
///     .on_mouse(|_, _, event| {
///         if let MouseKind::Press(MouseButton::Right) = event.kind {
///             println!("right click at {:?}", event.local.get());
///         }
///     })
///     .build(ui, |_| {});
/// # }
/// ```
#[derive(Clone, Copy, Debug)]
pub struct MouseEvent {
    pub kind: MouseKind,
    /// In window coordinates.
    pub cursor: Vec2,
    /// Relative to the node's top left corner.
    pub local: Vec2,
    pub size: Vec2,
}

/// Files dragged from outside onto the window. Several files send one `Hover` or `Drop` each, and
/// a single `Cancel` when they leave without being dropped.
#[derive(Clone, Debug)]
pub enum FileDrop {
    Hover(PathBuf),
    Drop(PathBuf),
    Cancel,
}

/// Text from an input method (IME). `Preedit` is the text still being composed (empty when
/// composing stops), `Commit` is the finished text.
#[derive(Clone, Debug)]
pub enum TextEvent {
    Preedit(String),
    Commit(String),
}

/// Where the mouse is over an element.
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub cursor: Vec2,
    pub local: Vec2,
    pub size: Vec2,
}

impl Pointer {
    /// `local` as a share of the size, 0 to 1 inside it.
    pub fn normalized(&self) -> Vec2 {
        let share = |at: f32, of: f32| if of > 0.0 { at / of } else { 0.0 };
        Vec2::new(
            share(self.local.x(), self.size.x()),
            share(self.local.y(), self.size.y()),
        )
    }
}

/// Which part of a drag this is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DragPhase {
    Start,
    Move,
    End,
}

/// A press that moves.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub phase: DragPhase,
    pub cursor: Vec2,
    pub delta: Vec2,
    pub total: Vec2,
}

/// What a hit test looks for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Interest {
    Click,
    Drag,
    Hover,
    Focus,
    Select,
    Mouse,
    Wheel,
}

/// Handlers that do not see the element's style, so they are the same for every element.
#[derive(Default)]
pub struct InputHandlers {
    pub key: Option<KeyHandler>,
    pub text: Option<TextHandler>,
    pub wheel: Option<WheelHandler>,
    pub mouse: Option<MouseHandler>,
    pub update: Option<UpdateHandler>,
    /// For texts, a click on a span made with `Span::link`.
    pub link: Option<LinkHandler>,
}

/// Adds a handler to a slot without dropping the one already there.
pub(crate) fn chain<S: 'static>(
    slot: &mut Option<Handler<S>>,
    mut next: impl FnMut(&mut Ui, (StyleMut<'_, S>, GeometryMut<'_>)) + 'static,
) {
    *slot = Some(match slot.take() {
        Some(mut first) => Box::new(move |ui, (mut style, mut geometry)| {
            first(ui, (style.reborrow(), geometry.reborrow()));
            next(ui, (style, geometry));
        }),
        None => Box::new(next),
    });
}

/// Every handler of an element with style `S`. Elements box this, so the many nodes without
/// handlers stay small.
pub struct Handlers<S> {
    pub click: Option<Handler<S>>,
    pub hover: Option<Handler<S>>,
    pub leave: Option<Handler<S>>,
    pub focus: Option<Handler<S>>,
    pub blur: Option<Handler<S>>,
    pub movement: Option<MoveHandler<S>>,
    pub drag: Option<DragHandler<S>>,
    pub input: InputHandlers,
}

impl<S> Default for Handlers<S> {
    fn default() -> Self {
        Self {
            click: None,
            hover: None,
            leave: None,
            focus: None,
            blur: None,
            movement: None,
            drag: None,
            input: InputHandlers::default(),
        }
    }
}

impl<S> Handlers<S> {
    pub fn listens(&self, interest: Interest) -> bool {
        match interest {
            Interest::Click => self.click.is_some() || self.input.link.is_some(),
            Interest::Drag => self.drag.is_some(),
            Interest::Hover => {
                self.hover.is_some() || self.leave.is_some() || self.movement.is_some()
            }
            Interest::Focus => self.input.key.is_some(),
            Interest::Mouse => self.input.mouse.is_some(),
            Interest::Wheel => self.input.wheel.is_some(),
            Interest::Select => false,
        }
    }

    /// Whether any handler needs the node to be found under the cursor.
    pub fn takes_input(&self) -> bool {
        use Interest::*;
        [Click, Drag, Hover, Focus, Mouse, Wheel]
            .into_iter()
            .any(|interest| self.listens(interest))
    }
}

/// The `set_on_*` methods shared by the elements that take input.
macro_rules! handler_setters {
    ($style:ty) => {
        pub(crate) fn handlers_mut(
            &mut self,
        ) -> &mut $crate::raw_elements::events::Handlers<$style> {
            self.handlers.get_or_insert_default()
        }

        /// Like `set_on_hover`, but runs after the hover handler already there instead of
        /// replacing it, so two parts of a program can both react.
        pub fn add_on_hover<F>(&mut self, f: F)
        where
            F: FnMut(
                    &mut $crate::Ui,
                    (
                        $crate::mutable::StyleMut<'_, $style>,
                        $crate::mutable::GeometryMut<'_>,
                    ),
                ) + 'static,
        {
            $crate::raw_elements::events::chain(&mut self.handlers_mut().hover, f);
        }

        /// Like `set_on_leave`, but runs after the leave handler already there instead of
        /// replacing it.
        pub fn add_on_leave<F>(&mut self, f: F)
        where
            F: FnMut(
                    &mut $crate::Ui,
                    (
                        $crate::mutable::StyleMut<'_, $style>,
                        $crate::mutable::GeometryMut<'_>,
                    ),
                ) + 'static,
        {
            $crate::raw_elements::events::chain(&mut self.handlers_mut().leave, f);
        }

        /// Replaces any click handler.
        ///
        /// The handler gets the element's own style and geometry to change:
        ///
        /// ```
        /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
        /// card.set_on_click(|_, (mut style, _)| style.color = Color::hex(0xFFB454));
        /// ui.frame(card);
        /// # }
        /// ```
        pub fn set_on_click<F>(&mut self, f: F)
        where
            F: FnMut(
                    &mut $crate::Ui,
                    (
                        $crate::mutable::StyleMut<'_, $style>,
                        $crate::mutable::GeometryMut<'_>,
                    ),
                ) + 'static,
        {
            self.handlers_mut().click = Some(Box::new(f));
        }

        /// The mouse came over it.
        ///
        /// ```
        /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
        /// card.set_on_hover(|_, (mut style, _)| style.color = Color::hex(0x2E313B));
        /// ui.frame(card);
        /// # }
        /// ```
        pub fn set_on_hover<F>(&mut self, f: F)
        where
            F: FnMut(
                    &mut $crate::Ui,
                    (
                        $crate::mutable::StyleMut<'_, $style>,
                        $crate::mutable::GeometryMut<'_>,
                    ),
                ) + 'static,
        {
            self.handlers_mut().hover = Some(Box::new(f));
        }

        /// The mouse left it.
        ///
        /// ```
        /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
        /// card.set_on_leave(|_, (mut style, _)| style.color = Color::hex(0x181A20));
        /// ui.frame(card);
        /// # }
        /// ```
        pub fn set_on_leave<F>(&mut self, f: F)
        where
            F: FnMut(
                    &mut $crate::Ui,
                    (
                        $crate::mutable::StyleMut<'_, $style>,
                        $crate::mutable::GeometryMut<'_>,
                    ),
                ) + 'static,
        {
            self.handlers_mut().leave = Some(Box::new(f));
        }

        /// It got the focus.
        ///
        /// Only elements with a key handler can be focused:
        ///
        /// ```
        /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
        /// card.focus_on_click = true;
        /// card.set_on_key(|_, _, _| {});
        /// card.set_on_focus(|_, (mut style, _)| style.border = 2.0);
        /// ui.frame(card);
        /// # }
        /// ```
        pub fn set_on_focus<F>(&mut self, f: F)
        where
            F: FnMut(
                    &mut $crate::Ui,
                    (
                        $crate::mutable::StyleMut<'_, $style>,
                        $crate::mutable::GeometryMut<'_>,
                    ),
                ) + 'static,
        {
            self.handlers_mut().focus = Some(Box::new(f));
        }

        /// It lost the focus.
        ///
        /// ```
        /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
        /// card.focus_on_click = true;
        /// card.set_on_key(|_, _, _| {});
        /// card.set_on_blur(|_, (mut style, _)| style.border = 0.0);
        /// ui.frame(card);
        /// # }
        /// ```
        pub fn set_on_blur<F>(&mut self, f: F)
        where
            F: FnMut(
                    &mut $crate::Ui,
                    (
                        $crate::mutable::StyleMut<'_, $style>,
                        $crate::mutable::GeometryMut<'_>,
                    ),
                ) + 'static,
        {
            self.handlers_mut().blur = Some(Box::new(f));
        }

        /// The mouse moved over it.
        ///
        /// ```
        /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
        /// card.set_on_move(|_, _, pointer| println!("{:?}", pointer.local.get()));
        /// ui.frame(card);
        /// # }
        /// ```
        pub fn set_on_move<F>(&mut self, f: F)
        where
            F: FnMut(
                    &mut $crate::Ui,
                    (
                        $crate::mutable::StyleMut<'_, $style>,
                        $crate::mutable::GeometryMut<'_>,
                    ),
                    &$crate::input::Pointer,
                ) + 'static,
        {
            self.handlers_mut().movement = Some(Box::new(f));
        }

        /// Key events while it has the focus.
        ///
        /// ```
        /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
        /// card.focus_on_click = true;
        /// card.set_on_key(|ui, id, event| {
        ///     println!("{:?} on a frame at {:?}", event.logical_key, ui.position_of(id).map(|p| p.get()));
        /// });
        /// ui.frame(card);
        /// # }
        /// ```
        pub fn set_on_key<F>(&mut self, f: F)
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::KeyEvent) + 'static,
        {
            self.handlers_mut().input.key = Some(Box::new(f));
        }

        /// Raw presses, releases, moves and wheel, see `MouseEvent`.
        ///
        /// ```
        /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
        /// card.set_on_mouse(|_, _, event| println!("{:?}", event.kind));
        /// ui.frame(card);
        /// # }
        /// ```
        pub fn set_on_mouse<F>(&mut self, f: F)
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::MouseEvent) + 'static,
        {
            self.handlers_mut().input.mouse = Some(Box::new(f));
        }

        /// Keeps the focus when Escape is pressed.
        pub fn stay_focused_on_escape(mut self, focus: bool) -> Self {
            self.escape = !focus;
            self
        }
    };
}
