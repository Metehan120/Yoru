//! What `Ui::frame`, `Ui::text`, `Ui::stack` and `Ui::grid` return: a `NodeId` that knows its kind.
//!
//! What a handle does is what `Ui` does for its id, so all of it does nothing once the node is
//! removed.

use std::time::Duration;

use crate::{
    HookId, NodeId, TaskId, Ui, UiError,
    input::{Drag, DropEvent, KeyEvent, MouseEvent, Pinch, Pointer, TextEvent, TouchpadEvent},
    mutable::{FrameMut, GeometryMut, GridMut, StackMut, StyleMut, TextMut},
    raw_elements::{Geometry, frame, text},
    utils::{Area, Color, Cursor, Ease, Span, Vec2},
};

macro_rules! handle {
    ($(#[$doc:meta])* $handle:ident, $guard:ident, $get:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(transparent)]
        pub struct $handle {
            pub id: NodeId,
        }

        impl $handle {
            /// The element, to read or change. `None` once it is removed.
            pub fn get_mut<'a>(self, ui: &'a mut Ui) -> Option<$guard<'a>> {
                ui.$get(self.id)
            }

            /// Takes it away with everything under it, as `Ui::remove_element` does.
            pub fn remove(self, ui: &mut Ui) -> Result<(), UiError> {
                ui.remove_element(self.id)
            }

            /// Whether it was removed.
            pub fn is_stale(self, ui: &Ui) -> bool {
                ui.is_stale(self.id)
            }

            /// Only its geometry, to change. Asks for a layout. `None` once it is removed.
            pub fn get_geometry<'a>(self, ui: &'a mut Ui) -> Option<&'a mut Geometry> {
                self.get_mut(ui).map(|element| element.into_geometry())
            }

            /// See `Ui::is_shown`.
            pub fn is_shown(self, ui: &Ui) -> bool {
                ui.is_shown(self.id)
            }

            /// See `Ui::area`.
            pub fn area(self, ui: &Ui) -> Option<Area> {
                ui.area(self.id)
            }

            /// See `Ui::position_of`.
            pub fn position(self, ui: &Ui) -> Option<Vec2> {
                ui.position_of(self.id)
            }

            /// See `Ui::wanted_size`.
            pub fn wanted_size(self, ui: &mut Ui) -> Option<Vec2> {
                ui.wanted_size(self.id)
            }

            /// See `Ui::root_of`.
            pub fn root(self, ui: &Ui) -> Option<NodeId> {
                ui.root_of(self.id)
            }

            /// See `Ui::repaint`.
            pub fn repaint(self, ui: &mut Ui) {
                ui.repaint(self.id);
            }

            /// See `Ui::scroll_to`.
            pub fn scroll_to(self, ui: &mut Ui) -> Result<(), UiError> {
                ui.scroll_to(self.id)
            }

            /// See `Ui::scroll_to_top`.
            pub fn scroll_to_top(self, ui: &mut Ui) -> Result<(), UiError> {
                ui.scroll_to_top(self.id)
            }

            /// See `Ui::focus`.
            pub fn focus(self, ui: &mut Ui) -> Result<(), UiError> {
                ui.focus(self.id)
            }

            /// See `Ui::set_focus_ring`.
            pub fn set_focus_ring(self, ui: &mut Ui, color: impl Into<Option<Color>>) -> Result<(), UiError> {
                ui.set_focus_ring(self.id, color)
            }

            /// See `Ui::set_tab_stop`.
            pub fn set_tab_stop(self, ui: &mut Ui, stops: bool) -> Result<(), UiError> {
                ui.set_tab_stop(self.id, stops)
            }

            /// See `Ui::set_keeps_tab`.
            pub fn set_keeps_tab(self, ui: &mut Ui, keeps: bool) -> Result<(), UiError> {
                ui.set_keeps_tab(self.id, keeps)
            }

            /// See `Ui::change_cursor`.
            pub fn set_cursor(self, ui: &mut Ui, cursor: Cursor) -> Result<(), UiError> {
                ui.change_cursor(self.id, cursor)
            }

            /// See `Ui::access`.
            #[cfg(any(feature = "accessibility", doc))]
            pub fn access(self, ui: &mut Ui, access: crate::access::Access) {
                ui.access(self.id, access);
            }

            /// See `Ui::clear_access`.
            #[cfg(any(feature = "accessibility", doc))]
            pub fn clear_access(self, ui: &mut Ui) {
                ui.clear_access(self.id);
            }

            /// `Ui::on_drop`, with the handle.
            pub fn on_drop(
                self,
                ui: &mut Ui,
                mut f: impl FnMut(&mut Ui, Self, &DropEvent) + 'static,
            ) -> Result<(), UiError> {
                ui.on_drop(self.id, move |ui, _, event| f(ui, self, event))
            }

            /// `Ui::on_update`, with the handle.
            pub fn on_update(
                self,
                ui: &mut Ui,
                mut f: impl FnMut(&mut Ui, Self) + 'static,
            ) -> Option<HookId> {
                ui.on_update(self.id, move |ui, _| f(ui, self))
            }

            /// `Ui::after`, with the handle.
            pub fn after(
                self,
                ui: &mut Ui,
                delay: Duration,
                f: impl FnOnce(&mut Ui, Self) + 'static,
            ) -> TaskId {
                ui.after(self.id, delay, move |ui, _| f(ui, self))
            }

            /// `Ui::every`, with the handle.
            pub fn every(
                self,
                ui: &mut Ui,
                period: Duration,
                mut f: impl FnMut(&mut Ui, Self) + 'static,
            ) -> TaskId {
                ui.every(self.id, period, move |ui, _| f(ui, self))
            }

            /// `Ui::animate`, with the handle.
            pub fn animate(
                self,
                ui: &mut Ui,
                duration: Duration,
                ease: Ease,
                mut f: impl FnMut(&mut Ui, Self, f32) + 'static,
            ) -> TaskId {
                ui.animate(self.id, duration, ease, move |ui, _, t| f(ui, self, t))
            }
        }

        impl From<$handle> for NodeId {
            fn from(handle: $handle) -> Self {
                handle.id
            }
        }

        impl PartialEq<NodeId> for $handle {
            fn eq(&self, other: &NodeId) -> bool {
                self.id == *other
            }
        }

        impl PartialEq<$handle> for NodeId {
            fn eq(&self, other: &$handle) -> bool {
                *self == other.id
            }
        }
    };
}

/// What holds other elements.
macro_rules! container {
    ($($handle:ident),*) => {$(
        impl $handle {
            /// Adds children, as `Ui::child_of` does.
            pub fn add(self, ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
                ui.child_of(self.id, f);
            }

            /// Removes the children.
            pub fn clear(self, ui: &mut Ui) -> Result<(), UiError> {
                ui.clear_children(self.id)
            }

            /// See `Ui::children`.
            pub fn children<'a>(self, ui: &'a Ui) -> &'a [NodeId] {
                ui.children(self.id)
            }

            /// How far it is scrolled.
            pub fn scroll(self, ui: &Ui) -> Option<Vec2> {
                ui.scroll_of(self.id)
            }

            /// See `Ui::set_scroll`.
            pub fn set_scroll(self, ui: &mut Ui, scroll: impl Into<Vec2>) {
                ui.set_scroll(self.id, scroll);
            }
        }
    )*};
}

/// The handlers of one element, from `set_handlers`: it is looked up once for all of them.
///
/// Every handler is given the handle, and the ones of clicks, hover, focus, moves and drags also
/// the element's own style and geometry, so changing those needs no lookup either.
///
/// ```
/// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
/// # fn demo(ui: &mut yoru::Ui) {
/// let card = ui.frame(Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20)));
/// if let Some(mut handlers) = card.set_handlers(ui) {
///     handlers
///         .on_hover(|_, _, (mut style, _)| style.color = Color::hex(0x2E313B))
///         .on_leave(|_, _, (mut style, _)| style.color = Color::hex(0x181A20))
///         .on_click(|ui, card, _| {
///             card.remove(ui);
///         });
/// }
/// # }
/// ```
pub struct SetHandlers<E, H> {
    element: E,
    handle: H,
}

/// What takes input and has a style.
macro_rules! input {
    ($handle:ident, $guard:ident, $style:ty) => {
        impl $handle {
            /// Only its style, to change. A frame's asks for a repaint, a text's for a layout too.
            /// `None` once it is removed.
            pub fn get_style<'a>(self, ui: &'a mut Ui) -> Option<&'a mut $style> {
                self.get_mut(ui).map(|element| element.into_style())
            }

            /// To set its handlers, see `SetHandlers`. `None` once it is removed.
            pub fn set_handlers<'a>(
                self,
                ui: &'a mut Ui,
            ) -> Option<SetHandlers<$guard<'a>, Self>> {
                Some(SetHandlers {
                    element: self.get_mut(ui)?,
                    handle: self,
                })
            }
        }

        impl SetHandlers<$guard<'_>, $handle> {
            /// Replaces the click handler.
            pub fn on_click(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, (StyleMut<'_, $style>, GeometryMut<'_>)) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element.for_handlers().set_on_click(move |ui, element| f(ui, handle, element));
                self
            }

            /// Replaces the handler of the mouse coming over it.
            pub fn on_hover(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, (StyleMut<'_, $style>, GeometryMut<'_>)) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element.for_handlers().set_on_hover(move |ui, element| f(ui, handle, element));
                self
            }

            /// Replaces the handler of the mouse leaving it.
            pub fn on_leave(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, (StyleMut<'_, $style>, GeometryMut<'_>)) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element.for_handlers().set_on_leave(move |ui, element| f(ui, handle, element));
                self
            }

            /// Replaces the handler of getting the focus.
            pub fn on_focus(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, (StyleMut<'_, $style>, GeometryMut<'_>)) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element.for_handlers().set_on_focus(move |ui, element| f(ui, handle, element));
                self
            }

            /// Replaces the handler of losing the focus.
            pub fn on_blur(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, (StyleMut<'_, $style>, GeometryMut<'_>)) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element.for_handlers().set_on_blur(move |ui, element| f(ui, handle, element));
                self
            }

            /// Replaces the handler of the mouse moving over it.
            pub fn on_move(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, (StyleMut<'_, $style>, GeometryMut<'_>), &Pointer) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element
                    .for_handlers()
                    .set_on_move(move |ui, element, event| f(ui, handle, element, event));
                self
            }

            /// Replaces the drag handler.
            pub fn on_drag(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, (StyleMut<'_, $style>, GeometryMut<'_>), &Drag) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element
                    .for_handlers()
                    .set_on_drag(move |ui, element, event| f(ui, handle, element, event));
                self
            }

            /// Replaces the key handler.
            pub fn on_key(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, &KeyEvent) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element
                    .for_handlers()
                    .set_on_key(move |ui, _, event| f(ui, handle, event));
                self
            }

            /// Replaces the raw mouse handler.
            pub fn on_mouse(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, &MouseEvent) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element
                    .for_handlers()
                    .set_on_mouse(move |ui, _, event| f(ui, handle, event));
                self
            }

            /// Makes it a drop target, see `Ui::on_drop`.
            pub fn on_drop(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, &DropEvent) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element
                    .for_handlers()
                    .set_on_drop(move |ui, _, event| f(ui, handle, event));
                self
            }

            /// Replaces the touchpad handler.
            pub fn on_touchpad(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, &TouchpadEvent) + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element
                    .for_handlers()
                    .set_on_touchpad(move |ui, _, event| f(ui, handle, event));
                self
            }

            /// Replaces the pinch handler. Returning false passes it on.
            pub fn on_pinch(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, &Pinch) -> bool + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element
                    .for_handlers()
                    .set_on_pinch(move |ui, _, event| f(ui, handle, event));
                self
            }

            /// Replaces the wheel handler. Returning false passes the wheel on.
            pub fn on_wheel(
                &mut self,
                mut f: impl FnMut(&mut Ui, $handle, f32) -> bool + 'static,
            ) -> &mut Self {
                let handle = self.handle;
                self.element.for_handlers().set_on_wheel(move |ui, dy| f(ui, handle, dy));
                self
            }
        }
    };
}

handle!(
    /// A frame, from `Ui::frame`.
    FrameHandle,
    FrameMut,
    frame_mut
);
handle!(
    /// A text, from `Ui::text`.
    TextHandle,
    TextMut,
    text_mut
);
handle!(
    /// A row or column, from `Ui::stack`.
    StackHandle,
    StackMut,
    stack_mut
);
handle!(
    /// A grid, from `Ui::grid`.
    GridHandle,
    GridMut,
    grid_mut
);

container!(FrameHandle, StackHandle, GridHandle);
input!(FrameHandle, FrameMut, frame::Style);
input!(TextHandle, TextMut, text::Style);

impl SetHandlers<FrameMut<'_>, FrameHandle> {
    /// Replaces the handler of text from an input method.
    pub fn on_text(
        &mut self,
        mut f: impl FnMut(&mut Ui, FrameHandle, &TextEvent) + 'static,
    ) -> &mut Self {
        let handle = self.handle;
        self.element
            .for_handlers()
            .set_on_text(move |ui, event| f(ui, handle, event));
        self
    }
}

impl SetHandlers<TextMut<'_>, TextHandle> {
    /// Replaces the handler of clicked links, see `Span::link`.
    pub fn on_link(&mut self, mut f: impl FnMut(&mut Ui, TextHandle, &str) + 'static) -> &mut Self {
        let handle = self.handle;
        self.element
            .for_handlers()
            .set_on_link(move |ui, link| f(ui, handle, link));
        self
    }
}

impl TextHandle {
    /// Replaces the text and clears its selection.
    pub fn set_text(self, ui: &mut Ui, text: impl Into<String>) {
        if let Some(mut l) = self.get_mut(ui) {
            l.text = text.into().into();
            l.selection = None;
        }
    }

    /// Replaces the text with styled pieces.
    pub fn set_rich(self, ui: &mut Ui, spans: impl IntoIterator<Item = Span>) {
        if let Some(mut l) = self.get_mut(ui) {
            l.set_spans(spans);
        }
    }
}
