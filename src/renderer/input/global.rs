use std::{cell::RefCell, rc::Rc};

use crate::{
    elements::{MouseEvent, MouseKind},
    renderer::render_tree::RenderTree,
    ui::Ui,
    utils::Vec2,
};

/// A handle to a global handler, for `Ui::remove_event`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EventId(u64);

type KeyHandler = Rc<RefCell<dyn FnMut(&mut Ui, &crate::input::KeyEvent)>>;
type MouseHandler = Rc<RefCell<dyn FnMut(&mut Ui, &MouseEvent)>>;

/// Handlers that see input no matter what is focused or under the cursor. They run before the
/// node handlers and take nothing away from them. They belong to no node, so only
/// `remove` drops them.
#[derive(Default)]
pub struct Globals {
    keys: Vec<(EventId, KeyHandler)>,
    mouse: Vec<(EventId, MouseHandler)>,
    next: u64,
}

impl Globals {
    fn id(&mut self) -> EventId {
        self.next += 1;
        EventId(self.next)
    }

    pub fn add_key(&mut self, f: KeyHandler) -> EventId {
        let id = self.id();
        self.keys.push((id, f));
        id
    }

    pub fn add_mouse(&mut self, f: MouseHandler) -> EventId {
        let id = self.id();
        self.mouse.push((id, f));
        id
    }

    pub fn remove(&mut self, id: EventId) -> bool {
        let before = self.keys.len() + self.mouse.len();
        self.keys.retain(|(at, _)| *at != id);
        self.mouse.retain(|(at, _)| *at != id);
        before != self.keys.len() + self.mouse.len()
    }
}

impl RenderTree {
    /// Sends a key press or release to the global handlers. Returns true if they left the tree
    /// needing a redraw.
    pub fn global_key(&mut self, event: &crate::input::KeyEvent) -> bool {
        if self.globals.keys.is_empty() {
            return false;
        }
        // a copy, so a handler can add or remove handlers
        for (_, f) in self.globals.keys.clone() {
            (&mut *f.borrow_mut())(
                &mut Ui {
                    tree: &mut *self,
                    parent: None,
                },
                event,
            );
        }
        self.is_dirty()
    }

    /// Like `global_key` for the mouse. `local` and `size` are those of the window.
    pub fn global_mouse(&mut self, kind: MouseKind, cursor: [f32; 2]) -> bool {
        if self.globals.mouse.is_empty() {
            return false;
        }
        let cursor = Vec2::new(cursor[0], cursor[1]);
        let event = MouseEvent {
            kind,
            cursor,
            local: cursor,
            size: Vec2::new(self.window[0] as f32, self.window[1] as f32),
        };
        for (_, f) in self.globals.mouse.clone() {
            (&mut *f.borrow_mut())(
                &mut Ui {
                    tree: &mut *self,
                    parent: None,
                },
                &event,
            );
        }
        self.is_dirty()
    }
}
