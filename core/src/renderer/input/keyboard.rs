//! The focus, key presses and text from the keyboard or the input method.

use std::iter::successors;

use winit::keyboard::{Key, NamedKey};

use super::Event;
use crate::{
    input::KeyEvent,
    raw_elements::{ElementKind, NodeId, TextEvent},
    renderer::render_tree::RenderTree,
};

impl RenderTree {
    pub fn key(&mut self, event: &KeyEvent) -> bool {
        // any press elsewhere drops a text selection, so one that exists is what the user means
        if self.selection_key(&event.logical_key) {
            return true;
        }
        let escape_pressed = event.logical_key == Key::Named(NamedKey::Escape);
        let Some(id) = self.shown_focus() else {
            return escape_pressed && self.clear_selection();
        };
        let Some(escape) = self.nodes.get(id).and_then(|node| node.element.escape()) else {
            self.set_focus(None);
            return false;
        };
        if escape_pressed && escape {
            self.set_focus(None);
            return true;
        }
        self.invoke(id, |h| &mut h.key, |ui, f| f(ui, id, event))
            .is_some()
    }

    /// The focused node. One that is hidden, itself or by a parent such as the page of a tab, loses
    /// the focus instead of taking keys nobody sees arrive.
    fn shown_focus(&mut self) -> Option<NodeId> {
        let focused = self.input.focused?;
        let mut up = successors(self.nodes.get(focused), |node| self.nodes.get(node.parent?));
        if up.any(|node| !node.element.visible()) {
            self.set_focus(None);
        }
        self.input.focused
    }

    /// Sends text from the input method to the focused node.
    pub fn text(&mut self, event: &TextEvent) -> bool {
        let Some(id) = self.shown_focus() else {
            return false;
        };
        let ran = self
            .invoke(id, |h| &mut h.text, |ui, f| f(ui, event))
            .is_some();
        if ran {
            self.nodes.relayout(id);
        }
        ran
    }

    /// Before the window exists the node is only remembered, and `run` focuses it for real.
    pub fn set_focus(&mut self, new: Option<NodeId>) -> bool {
        if new == self.input.focused {
            return false;
        }
        // set before the handlers run, since they may change it again
        let old = std::mem::replace(&mut self.input.focused, new);
        if self.window.handle.is_none() {
            return true;
        }

        let takes_text = new
            .and_then(|id| self.nodes.get_mut(id))
            .and_then(|node| node.element.input_mut())
            .is_some_and(|h| h.text.is_some());
        self.window.ime_enabled(takes_text);

        let mut changed = true;
        for (id, event) in [(old, Event::Blur), (new, Event::Focus)] {
            let Some(id) = id else { continue };
            let ran = self.fire(id, event);
            // an outer `fire` on the same node must not write its stale copies over this
            if ran && self.input.firing == Some(id) {
                self.input.touched = true;
            }
            changed |= ran;
        }
        changed
    }
}
