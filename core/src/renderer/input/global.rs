//! Handlers for the whole window, which run whatever has the focus or is under the cursor.

use std::{cell::RefCell, rc::Rc};

use crate::{
    raw_elements::{FileDrop, MouseEvent, MouseKind},
    renderer::{next_id, render_tree::RenderTree},
    shortcut::Shortcut,
    ui::Ui,
    utils::Vec2,
};

/// A handle to a global handler, for `Ui::remove_event`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EventId(u64);

type Handler<T> = Rc<RefCell<dyn FnMut(&mut Ui, &T)>>;
type CloseHandler = Rc<RefCell<dyn FnMut(&mut Ui) -> bool>>;
type List<F> = Vec<(EventId, F)>;

/// Handlers for the window as a whole: input no matter what is focused or under the cursor,
/// closing, focus and dropped files. Key and mouse handlers run before the node handlers and
/// take nothing away from them. They belong to no node, so only `remove` drops them.
#[derive(Default)]
pub struct Globals {
    keys: List<Handler<crate::input::KeyEvent>>,
    /// Only the newest runs, see `Ui::on_escape`.
    escapes: List<Handler<crate::input::KeyEvent>>,
    mouse: List<Handler<MouseEvent>>,
    /// The newest of those that match runs.
    shortcuts: List<(Shortcut, Handler<crate::input::KeyEvent>)>,
    files: List<Handler<FileDrop>>,
    focus: List<Handler<bool>>,
    close: List<CloseHandler>,
}

impl Globals {
    fn id(&mut self) -> EventId {
        EventId(next_id())
    }

    /// How many key handlers there are.
    #[cfg(any(test, feature = "testing"))]
    pub fn key_handlers(&self) -> usize {
        self.keys.len() + self.escapes.len()
    }

    pub fn add_escape(&mut self, f: Handler<crate::input::KeyEvent>) -> EventId {
        let id = self.id();
        self.escapes.push((id, f));
        id
    }

    pub fn add_key(&mut self, f: Handler<crate::input::KeyEvent>) -> EventId {
        let id = self.id();
        self.keys.push((id, f));
        id
    }

    pub fn add_mouse(&mut self, f: Handler<MouseEvent>) -> EventId {
        let id = self.id();
        self.mouse.push((id, f));
        id
    }

    pub fn add_shortcut(
        &mut self,
        shortcut: Shortcut,
        f: Handler<crate::input::KeyEvent>,
    ) -> EventId {
        let id = self.id();
        self.shortcuts.push((id, (shortcut, f)));
        id
    }

    pub fn add_file(&mut self, f: Handler<FileDrop>) -> EventId {
        let id = self.id();
        self.files.push((id, f));
        id
    }

    pub fn add_focus(&mut self, f: Handler<bool>) -> EventId {
        let id = self.id();
        self.focus.push((id, f));
        id
    }

    pub fn add_close(&mut self, f: CloseHandler) -> EventId {
        let id = self.id();
        self.close.push((id, f));
        id
    }

    pub fn remove(&mut self, id: EventId) -> bool {
        let before = self.len();
        self.keys.retain(|(at, _)| *at != id);
        self.escapes.retain(|(at, _)| *at != id);
        self.mouse.retain(|(at, _)| *at != id);
        self.shortcuts.retain(|(at, _)| *at != id);
        self.files.retain(|(at, _)| *at != id);
        self.focus.retain(|(at, _)| *at != id);
        self.close.retain(|(at, _)| *at != id);
        before != self.len()
    }

    fn len(&self) -> usize {
        self.keys.len()
            + self.escapes.len()
            + self.mouse.len()
            + self.shortcuts.len()
            + self.files.len()
            + self.focus.len()
            + self.close.len()
    }
}

impl RenderTree {
    /// Runs `handlers` with `event`. They are a copy of the list, so a handler can add or remove
    /// handlers. Returns true if they left the tree needing a redraw.
    fn broadcast<T>(&mut self, handlers: List<Handler<T>>, event: &T) -> bool {
        if handlers.is_empty() {
            return false;
        }
        for (_, f) in handlers {
            (f.borrow_mut())(&mut self.ui(), event);
        }
        self.nodes.is_dirty()
    }

    /// Sends a key press or release to the global handlers.
    pub fn global_key(&mut self, event: &crate::input::KeyEvent) -> bool {
        use crate::input::{ElementState, Key, NamedKey};
        // taken first, so what a handler opens does not get this press
        let escape = (event.state == ElementState::Pressed
            && !event.repeat
            && event.logical_key == Key::Named(NamedKey::Escape))
        .then(|| self.globals.escapes.last().cloned())
        .flatten();
        let seen = self.broadcast(self.globals.keys.clone(), event);
        seen | self.broadcast(escape.into_iter().collect(), event)
    }

    /// Runs the shortcut this press is, and says whether there was one. While `typing`, the keys
    /// a field edits with are left to it.
    pub fn shortcut_key(&mut self, event: &crate::input::KeyEvent, typing: bool) -> bool {
        let modifiers = self.input.modifiers;
        let found = self
            .globals
            .shortcuts
            .iter()
            .rev()
            .find(|(_, (shortcut, _))| {
                shortcut.matches(&event.logical_key, modifiers)
                    && !(typing && shortcut.edits_text())
            });
        let Some(f) = found.map(|(_, (_, f))| f.clone()) else {
            return false;
        };
        (f.borrow_mut())(&mut self.ui(), event);
        true
    }

    /// Like `global_key` for the mouse. `local` and `size` are those of the window.
    pub fn global_mouse(&mut self, kind: MouseKind, cursor: Vec2) -> bool {
        let event = MouseEvent {
            kind,
            cursor,
            local: cursor,
            size: self.window.size(),
        };
        self.broadcast(self.globals.mouse.clone(), &event)
    }

    /// Files being dragged over or dropped on the window.
    pub fn file_drop(&mut self, event: FileDrop) -> bool {
        self.broadcast(self.globals.files.clone(), &event)
    }

    /// The window gained or lost focus.
    pub fn window_focus(&mut self, focused: bool) -> bool {
        self.broadcast(self.globals.focus.clone(), &focused)
    }

    /// Asks the close handlers whether the window may close. All of them are asked, and any one
    /// returning false keeps it open.
    pub fn close_requested(&mut self) -> bool {
        let mut close = true;
        for (_, f) in self.globals.close.clone() {
            close &= (f.borrow_mut())(&mut self.ui());
        }
        close
    }
}
