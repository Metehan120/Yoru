use winit::keyboard::{Key, NamedKey};

use super::Event;
use crate::{elements::NodeId, renderer::render_tree::RenderTree, ui::Ui};

impl RenderTree {
    /// Sends a key to the focused node's `on_key`. Escape drops focus unless the node asked to stay focused
    /// (`stay_focused_on_escape`). If the focused node no longer exists, focus is cleared.
    pub fn key(&mut self, event: &crate::input::KeyEvent) -> bool {
        // any press elsewhere drops a text selection, so one that exists is what the user means
        if self.selection_key(&event.logical_key) {
            return true;
        }
        let Some(id) = self.focused else {
            return event.logical_key == Key::Named(NamedKey::Escape) && self.clear_selection();
        };

        // also checks that the node still exists and can take keys
        let Some(escape) = self.dynamic_tree.get(&id).and_then(|n| n.element.escape()) else {
            self.focused = None;
            return false;
        };

        if event.logical_key == Key::Named(NamedKey::Escape) && escape {
            self.set_focus(None);
            return true;
        }

        // the handler is taken out while it runs, so it can use the tree
        let Some(mut f) = self
            .node_mut(id)
            .element
            .on_key_mut()
            .and_then(|h| h.take())
        else {
            return false;
        };

        f(
            &mut Ui {
                tree: &mut *self,
                parent: None,
            },
            id,
            event,
        );

        if let Some(handler) = self
            .dynamic_tree
            .get_mut(&id)
            .and_then(|n| n.element.on_key_mut())
        {
            // put it back, unless the handler set a new one meanwhile
            handler.get_or_insert(f);
        }
        true
    }

    /// Sends text from the input method to the focused node's `on_text`.
    pub fn text(&mut self, event: &crate::elements::TextEvent) -> bool {
        let Some(id) = self.focused else { return false };
        let Some(mut f) = self
            .dynamic_tree
            .get_mut(&id)
            .and_then(|n| n.element.on_text_mut())
            .and_then(|h| h.take())
        else {
            return false;
        };

        f(
            &mut Ui {
                tree: &mut *self,
                parent: None,
            },
            event,
        );

        if let Some(handler) = self
            .dynamic_tree
            .get_mut(&id)
            .and_then(|n| n.element.on_text_mut())
        {
            handler.get_or_insert(f);
        }
        self.mark(id);
        true
    }

    /// Moves focus, sending Blur to the old node and Focus to the new one. Returns true if focus changed.
    /// Before the window exists it only remembers the node, and `run` focuses it for real, so its
    /// handler runs once and with a window to set up the input method on.
    pub fn set_focus(&mut self, new: Option<NodeId>) -> bool {
        if new == self.focused {
            return false;
        }
        // the new focus is set before the handlers run, since they may change it again
        let old = std::mem::replace(&mut self.focused, new);
        if self.window_handle.is_none() {
            return true;
        }

        // the input method is only on while a node that takes text has focus
        let ime = new
            .and_then(|id| self.dynamic_tree.get_mut(&id))
            .and_then(|n| n.element.on_text_mut())
            .is_some_and(|h| h.is_some());
        if let Some(w) = &self.window_handle {
            w.set_ime_allowed(ime);
        }

        let mut changed = true;
        for (id, event) in [(old, Event::Blur), (new, Event::Focus)] {
            let Some(id) = id else { continue };
            let ran = self.fire(id, event);
            // a handler can move focus away from or to its own node, whose copies in the outer
            // `fire` must then not be written back over what Blur or Focus changed
            if ran && self.firing == Some(id) {
                self.touched = true;
            }
            changed |= ran;
        }
        changed
    }
}
