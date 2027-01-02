//! What the widgets are built from.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::{
    EventId, FrameHandle, NodeId, Ui,
    input::{ElementState, Key, KeyEvent, MouseEvent, NamedKey},
    raw_elements::frame::Frame,
    utils::{Backdrop, Color, Cursor, Font, Size, TextAlign, Vec2},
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

/// A handler of events of type `E` that every copy of a `Placement` shares.
pub(crate) type Shared<E> = Rc<RefCell<dyn FnMut(&mut Ui, NodeId, &E)>>;

/// Where a widget goes and how the mouse looks over it.
#[derive(Clone)]
pub(crate) struct Placement {
    pub at: Vec2,
    pub visible: bool,
    pub cursor: Option<Cursor>,
    pub on_mouse: Option<Shared<MouseEvent>>,
    pub focus_on_click: bool,
    pub stay_focused_on_escape: bool,
    pub on_key: Option<Shared<KeyEvent>>,
    pub backdrop: Option<Backdrop>,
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
            backdrop: None,
        }
    }

    /// Whether the widget handles keys itself: the app has not put an `on_key` of its own in
    /// place. It then has Tab to reach it, and a click gives it the focus with `focus_on_click`.
    pub fn takes_keys(&self) -> bool {
        self.on_key.is_none()
    }

    /// A widget's outer frame.
    pub fn frame(&self, width: Size, height: Size, color: Color) -> Frame {
        let mut frame = glass(Frame::new(width, height, color), self.backdrop)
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

/// The frame with a backdrop, if there is one.
pub(crate) fn glass(mut frame: Frame, backdrop: Option<Backdrop>) -> Frame {
    frame.backdrop = backdrop.map(Box::new);
    frame
}

/// What the rows of a list are filled with: its color, or nothing over glass, where the color
/// would be there twice.
pub(crate) fn row_color(list: Color, backdrop: Option<Backdrop>) -> Color {
    if backdrop.is_some() {
        Color::TRANSPARENT
    } else {
        list
    }
}

/// Gives a part of a widget its place and color.
pub(crate) fn set_part(ui: &mut Ui, id: FrameHandle, at: Vec2, size: Vec2, color: Color) {
    if let Some(mut frame) = id.get_mut(ui) {
        frame.geometry.offset = at;
        frame.geometry.set_px(size.x(), size.y());
        frame.style.color = color;
    }
}

/// An empty frame that a widget sizes and colors when it applies its style.
pub(crate) fn part(color: Color) -> Frame {
    Frame::new(Size::Px(0.0), Size::Px(0.0), color)
}

/// Runs `f` after every layout for as long as `node` exists. For what depends on where the layout
/// put something, as `on_update` runs before it.
pub(crate) fn after_layout(
    ui: &mut Ui,
    node: impl Into<NodeId>,
    mut f: impl FnMut(&mut Ui) + 'static,
) {
    let node = node.into();
    let own = Rc::new(Cell::new(None));
    let id = own.clone();
    own.set(Some(ui.add_on_layout(move |ui| {
        if !ui.is_stale(node) {
            f(ui);
        } else if let Some(id) = id.get() {
            ui.remove_on_layout(id);
        }
    })));
}

/// The line height of widget text, as a multiple of the font size. A label has to be given it too,
/// or it sits at the top of the room made for it.
pub(crate) const LINE_HEIGHT: f32 = 1.6;

/// The height of a line of widget text.
pub(crate) fn line_height(font_size: f32) -> f32 {
    font_size * LINE_HEIGHT
}

/// The size of a wrapped text no wider than `max`. Without a GPU, as in tests, it is a guess.
pub(crate) fn text_box(ui: &mut Ui, text: &str, size: f32, font: Font, max: f32) -> Vec2 {
    let measured = ui
        .text_width(text, size, font)
        .unwrap_or(text.chars().count() as f32 * size * 0.55);
    let width = (measured.ceil() + 1.0).min(max);
    let height = ui
        .text_layout(text, size, width, TextAlign::Left, font)
        .map_or(line_height(size), |layout| layout.height());
    Vec2::new(width, height)
}

/// Whether a key event is a press of Enter or Space. The repeats of a held key are not, or the
/// press that opens a list would also pick from it.
pub(crate) fn confirms(event: &KeyEvent) -> bool {
    event.state == ElementState::Pressed
        && !event.repeat
        && (event.logical_key == Key::Named(NamedKey::Enter)
            || event.logical_key == Key::Character(" ".into()))
}

/// The row that Up, Down, Home or End goes to from `at`, around the ends and past those that are
/// not `enabled`. `None` for other keys.
pub(crate) fn step(
    event: &KeyEvent,
    at: Option<usize>,
    count: usize,
    enabled: impl Fn(usize) -> bool,
) -> Option<usize> {
    if event.state != ElementState::Pressed {
        return None;
    }
    let last = count.checked_sub(1)?;
    let (from, by) = match event.logical_key {
        Key::Named(NamedKey::ArrowDown) => (at.map_or(0, |i| i + 1), 1),
        Key::Named(NamedKey::ArrowUp) => (at.map_or(last, |i| i + last), last),
        Key::Named(NamedKey::Home) => (0, 1),
        Key::Named(NamedKey::End) => (last, last),
        _ => return None,
    };
    // going back one is going on by all the others
    (0..count)
        .map(|n| (from + n * by) % count)
        .find(|&i| enabled(i))
}

/// A row of a `Popup`, with its colors.
pub(crate) struct Row {
    pub id: FrameHandle,
    pub rest: Color,
    pub active: Color,
    pub enabled: bool,
}

/// An open list over the window, of a `Dropdown` or a `Menu`. The list has the focus while it is
/// open, so keys do not also go to what had it before, which gets it back.
pub(crate) struct Popup {
    backdrop: FrameHandle,
    pub list: FrameHandle,
    escape: EventId,
    before: Option<NodeId>,
    rows: Vec<Row>,
    /// The row under the pointer or reached with the keys.
    pub active: Option<usize>,
}

impl Popup {
    /// `close` is called on Escape. The caller focuses `list` once it has stored the popup.
    pub fn new(
        ui: &mut Ui,
        backdrop: FrameHandle,
        list: FrameHandle,
        rows: Vec<Row>,
        close: impl Fn(&mut Ui) + 'static,
    ) -> Self {
        let escape = ui.on_escape(move |ui| close(ui));
        Self {
            backdrop,
            list,
            escape,
            before: ui.focused(),
            rows,
            active: None,
        }
    }

    pub fn close(self, ui: &mut Ui) {
        // a press on a row or the backdrop has taken the focus from the list already
        if ui.focused().is_none_or(|id| id == self.list) {
            match self.before.filter(|&id| ui.is_shown(id)) {
                Some(id) => {
                    let _ = ui.focus(id);
                }
                None => {
                    ui.blur();
                }
            }
        }
        let _ = self.backdrop.remove(ui);
        let _ = ui.remove_event(self.escape);
    }

    /// Moves the highlight.
    pub fn activate(&mut self, ui: &mut Ui, row: Option<usize>) {
        let old = std::mem::replace(&mut self.active, row);
        for (row, on) in [(old, false), (row, true)] {
            if let Some(row) = row.and_then(|i| self.rows.get(i))
                && let Some(mut f) = row.id.get_mut(ui)
            {
                f.style.color = if on { row.active } else { row.rest };
            }
        }
    }

    /// The pointer left a row, which the keys may have moved on from.
    pub fn leave(&mut self, ui: &mut Ui, row: usize) {
        if self.active == Some(row) {
            self.activate(ui, None);
        }
    }

    /// Moves the highlight with the arrow keys, Home and End, and returns the row it went to.
    pub fn step(&mut self, ui: &mut Ui, event: &KeyEvent) -> Option<usize> {
        let rows = &self.rows;
        let to = step(event, self.active, rows.len(), |i| rows[i].enabled)?;
        self.activate(ui, Some(to));
        Some(to)
    }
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
            self.placement.on_mouse = Some(std::rc::Rc::new(std::cell::RefCell::new(f)));
            self
        }

        /// Whether a click gives it the focus, which key events go to. A `Dropdown`, `RadioGroup` or
        /// `Slider` can then be used with the keyboard.
        pub fn focus_on_click(mut self, focus: bool) -> Self {
            self.placement.focus_on_click = focus;
            self
        }

        pub fn stay_focused_on_escape(mut self, stay: bool) -> Self {
            self.placement.stay_focused_on_escape = stay;
            self
        }

        /// Key events while it has the focus. It replaces the keys a widget has of its own.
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
            self.placement.on_key = Some(std::rc::Rc::new(std::cell::RefCell::new(f)));
            self
        }

        pub fn change_cursor(mut self, cursor: $crate::utils::Cursor) -> Self {
            self.placement.cursor = Some(cursor);
            self
        }
    };
}

/// The builder of widgets that animate. It is given the field it sets.
macro_rules! animated_builder {
    ($($field:ident).+) => {
        /// How long its animations take, or `None` for none. It goes over
        /// `GlobalWidgetTheme::set_animations`, which it follows unless this is set.
        ///
        /// Every widget that animates has it:
        ///
        /// ```
        /// # use std::time::Duration;
        /// # use yoru::widgets::{Button, Toggle};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// // slower than the others
        /// Toggle::new().animated(Duration::from_millis(300)).build(ui);
        /// // none for this one
        /// Button::new("Save", 120.0, 36.0).animated(None).build(ui);
        /// # }
        /// ```
        pub fn animated(mut self, duration: impl Into<Option<std::time::Duration>>) -> Self {
            self.$($field).+ = $crate::widgets::motion::Motion::new(duration.into());
            self
        }
    };
}

/// The builder of widgets that can be glass. It is given what it applies to, and the field it sets.
macro_rules! backdrop_builder {
    ($what:literal, $($field:ident).+) => {
        #[doc = concat!("Makes ", $what, " glass: what is behind shows through, blurred or bent.")]
        ///
        /// Its color in the style goes over that, so make it see-through. It sees only lower
        /// layers, see [`Backdrop`]($crate::utils::Backdrop).
        pub fn backdrop(mut self, backdrop: $crate::utils::Backdrop) -> Self {
            self.$($field).+ = Some(backdrop);
            self
        }
    };
}

/// What every handle with a `root` frame can do.
macro_rules! handle_methods {
    ($handle:ident) => {
        impl From<$handle> for $crate::NodeId {
            fn from(handle: $handle) -> Self {
                handle.root.id
            }
        }

        impl $handle {
            /// Moves the widget.
            pub fn set_at(&self, ui: &mut $crate::Ui, offset: impl Into<$crate::utils::Vec2>) {
                if let Some(mut f) = self.root.get_mut(ui) {
                    f.geometry.offset = offset.into();
                }
            }

            pub fn set_visible(&self, ui: &mut $crate::Ui, visible: bool) {
                if let Some(mut element) = self.root.get_mut(ui) {
                    element.visible = visible;
                }
            }
        }
    };
}
