//! The focus, key presses and text from the keyboard or the input method.

use winit::{
    event::ElementState,
    keyboard::{Key, NamedKey},
};

use super::Event;
use crate::{
    input::KeyEvent,
    raw_elements::{ElementKind, NodeId, TextEvent},
    renderer::render_tree::RenderTree,
};

impl RenderTree {
    /// A key press or release: the global handlers, then a shortcut, or else the focused node.
    pub fn keyboard(&mut self, event: &KeyEvent) -> bool {
        if event.state == ElementState::Pressed {
            self.input.touchpad.stop();
        }
        let focused = self.input.focused;
        let seen = self.global_key(event);
        // a global handler that moved focus used up the press, or the key that opened
        // a text box would be typed into it
        let handled = event.state == ElementState::Pressed && self.input.focused == focused && {
            let typing = self.takes_text(focused);
            self.shortcut_key(event, typing) || self.key(event)
        };
        seen || handled
    }

    pub fn key(&mut self, event: &KeyEvent) -> bool {
        // any press elsewhere drops a text selection, so one that exists is what the user means
        if self.selection_key(&event.logical_key) {
            return true;
        }
        let modifiers = self.input.modifiers;
        // with Ctrl, Alt or Cmd it is a shortcut of the app
        let plain = !(modifiers.control_key() || modifiers.alt_key() || modifiers.meta_key());
        if plain
            && event.logical_key == Key::Named(NamedKey::Tab)
            && self.input.tab_focus
            && !self.keeps_tab()
            && self.focus_step(modifiers.shift_key())
        {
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
        let presses = event.logical_key == Key::Named(NamedKey::Enter)
            || event.logical_key == Key::Character(" ".into());
        // a key held down clicks once
        if presses && plain && !event.repeat && self.activate() {
            return true;
        }
        self.invoke(id, |h| &mut h.key, |ui, f| f(ui, id, event))
            .is_some()
    }

    pub(in crate::renderer) fn takes_text(&mut self, id: Option<NodeId>) -> bool {
        id.and_then(|id| self.nodes.get_mut(id))
            .and_then(|node| node.element.input_mut())
            .is_some_and(|h| h.text.is_some())
    }

    /// Whether the focused node wants Tab for itself.
    fn keeps_tab(&mut self) -> bool {
        self.shown_focus()
            .and_then(|id| self.nodes.get_mut(id))
            .and_then(|node| node.element.input_mut())
            .is_some_and(|h| h.keeps_tab)
    }

    /// The focused node. One that is hidden, itself or by a parent such as the page of a tab, loses
    /// the focus instead of taking keys nobody sees arrive.
    fn shown_focus(&mut self) -> Option<NodeId> {
        let focused = self.input.focused?;
        if !self.nodes.is_shown(focused) {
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
        // a screen reader is told after a frame, which the focus alone may not draw
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        self.nodes.repaint_mutator();
        // a ring that shows stays with the focus
        if self.nodes.ring.is_some() {
            self.nodes.ring = new;
            self.nodes.repaint_mutator();
        }
        if !self.window.opened && !self.clock.is_held() {
            return true;
        }

        let takes_text = self.takes_text(new);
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
