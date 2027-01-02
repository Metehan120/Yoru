//! What input looks like, and where elements keep the handlers for it.

use std::path::PathBuf;

use std::{any::Any, rc::Rc};

use crate::utils::Color;
use winit::event::{KeyEvent, MouseButton, TouchPhase};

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
pub type TextHandler = Box<dyn FnMut(&mut Ui, &TextEvent)>;
/// Gets the wheel amount (positive scrolls down). Returns false to pass the wheel on to what is behind.
pub type WheelHandler = Box<dyn FnMut(&mut Ui, f32) -> bool>;
/// Gets the id of its node. Returns false to pass the pinch on to what is behind.
pub type PinchHandler = Box<dyn FnMut(&mut Ui, NodeId, &Pinch) -> bool>;
pub type KeyHandler = Box<dyn FnMut(&mut Ui, NodeId, &KeyEvent)>;
pub type MouseHandler = Box<dyn FnMut(&mut Ui, NodeId, &MouseEvent)>;
pub type TouchpadHandler = Box<dyn FnMut(&mut Ui, NodeId, &TouchpadEvent)>;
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

/// Two fingers moving apart or together on a touchpad. Only macOS and Wayland report it.
#[derive(Clone, Copy, Debug)]
pub struct Pinch {
    /// What to multiply the zoom by: above 1 zooms in, below 1 zooms out.
    pub scale: f32,
    /// In window coordinates.
    pub cursor: Vec2,
    /// Relative to the node's top left corner, the point to zoom around.
    pub local: Vec2,
    pub size: Vec2,
}

/// What the fingers on a touchpad did, each since the last event.
#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
pub enum TouchpadKind {
    /// Two fingers scrolling, in pixels, positive is right and down. The gliding after they are
    /// lifted is not included.
    Scroll { dx: f32, dy: f32 },
    /// What to multiply the zoom by.
    Pinch { scale: f32 },
    /// In degrees, positive is clockwise, like `rotation`.
    Rotate { degrees: f32 },
    /// How far the middle of a pinch moved, in pixels. Only on Wayland.
    Pan { dx: f32, dy: f32 },
    /// Fingers resting without moving, which has no `Moved`. Only on Wayland.
    Hold,
    /// A double tap with two fingers, which comes once, as `Ended`. Only on macOS.
    DoubleTap,
}

/// Raw touchpad input for `set_on_touchpad`, from macOS and Wayland, the systems that report it.
/// It is delivered alongside scrolling, `on_wheel` and `on_pinch` and takes nothing away from
/// them. The node a gesture started on gets all of it. On Wayland a pinch also sends `Rotate` and
/// `Pan`, as one gesture can do all three.
///
/// ```
/// # use yoru::{widgets::Panel, utils::{Color, Size}, input::TouchpadKind};
/// # fn demo(ui: &mut yoru::Ui) {
/// Panel::new(Size::Px(300.0), Size::Px(200.0), Color::hex(0x181A20))
///     .on_touchpad(|ui, id, event| {
///         if let TouchpadKind::Rotate { degrees } = event.kind
///             && let Some(mut frame) = ui.frame_mut(id)
///         {
///             frame.geometry.rotation += degrees;
///         }
///     })
///     .build(ui, |_| {});
/// # }
/// ```
#[derive(Clone, Copy, Debug)]
pub struct TouchpadEvent {
    pub kind: TouchpadKind,
    pub phase: TouchPhase,
    /// In window coordinates.
    pub cursor: Vec2,
    /// Relative to the node's top left corner.
    pub local: Vec2,
    pub size: Vec2,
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

/// Which part of carrying something over a drop target this is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropPhase {
    /// It came over the target.
    Enter,
    /// It moved over the target, also right after `Enter`.
    Over,
    /// It left, or the drag was given up.
    Leave,
    /// It was let go here.
    Drop,
}

/// Something dragged over or dropped on a node, see `Ui::on_drop`.
#[derive(Clone)]
pub struct DropEvent {
    pub phase: DropPhase,
    /// In window coordinates.
    pub cursor: Vec2,
    /// Relative to the node's top left corner.
    pub local: Vec2,
    pub size: Vec2,
    pub(crate) data: Rc<dyn Any>,
}

impl DropEvent {
    /// What `Ui::set_drag_data` was given, if it is a `T`.
    pub fn data<T: 'static>(&self) -> Option<&T> {
        self.data.downcast_ref()
    }
}

pub type DropHandler = Box<dyn FnMut(&mut Ui, NodeId, &DropEvent)>;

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
    Pinch,
    Touchpad,
    Drop,
    /// A click handler, which Enter and Space can run.
    Activate,
}

/// Handlers that do not see the element's style, so they are the same for every element.
#[derive(Default)]
pub struct InputHandlers {
    pub key: Option<KeyHandler>,
    pub text: Option<TextHandler>,
    pub wheel: Option<WheelHandler>,
    pub pinch: Option<PinchHandler>,
    pub touchpad: Option<TouchpadHandler>,
    pub mouse: Option<MouseHandler>,
    pub drop: Option<DropHandler>,
    /// The color of the focus ring here and inside, see `Ui::set_focus_ring`.
    pub ring: Option<Color>,
    /// Tab does not stop here, see `Ui::set_tab_stop`.
    pub skip_tab: bool,
    /// Tab goes to the key handler and does not move the focus.
    pub keeps_tab: bool,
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
            Interest::Pinch => self.input.pinch.is_some(),
            Interest::Touchpad => self.input.touchpad.is_some(),
            Interest::Select => false,
            Interest::Drop => self.input.drop.is_some(),
            Interest::Activate => self.click.is_some(),
        }
    }

    /// Whether any handler needs the node to be found under the cursor.
    pub fn takes_input(&self) -> bool {
        use Interest::*;
        [
            Click, Drag, Hover, Focus, Mouse, Wheel, Pinch, Touchpad, Drop,
        ]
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

        /// Makes it a drop target, see `Ui::on_drop`.
        pub fn set_on_drop<F>(&mut self, f: F)
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::DropEvent) + 'static,
        {
            self.handlers_mut().input.drop = Some(Box::new(f));
        }

        /// A pinch on a touchpad, see `Pinch`. Returning false passes it on to what is behind.
        ///
        /// ```
        /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// let mut map = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
        /// let mut zoom = 1.0;
        /// map.set_on_pinch(move |_, _, pinch| {
        ///     zoom *= pinch.scale;
        ///     println!("{zoom}");
        ///     true
        /// });
        /// ui.frame(map);
        /// # }
        /// ```
        pub fn set_on_pinch<F>(&mut self, f: F)
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::Pinch) -> bool + 'static,
        {
            self.handlers_mut().input.pinch = Some(Box::new(f));
        }

        /// Raw scrolls, pinches, rotations and other touchpad gestures, see `TouchpadEvent`.
        ///
        /// ```
        /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
        /// card.set_on_touchpad(|_, _, event| println!("{:?} {:?}", event.phase, event.kind));
        /// ui.frame(card);
        /// # }
        /// ```
        pub fn set_on_touchpad<F>(&mut self, f: F)
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::TouchpadEvent) + 'static,
        {
            self.handlers_mut().input.touchpad = Some(Box::new(f));
        }

        /// Keeps the focus when Escape is pressed.
        pub fn stay_focused_on_escape(mut self, focus: bool) -> Self {
            self.escape = !focus;
            self
        }
    };
}
