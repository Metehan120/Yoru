//! Tab, Shift+Tab, Enter and Space, as a browser does them.

use super::Event;
use crate::{
    raw_elements::{Element, ElementKind, NodeId, events::Interest},
    renderer::render_tree::RenderTree,
};

impl RenderTree {
    /// What is shown and can be got to, in the order of the tree. Below a node that blocks input
    /// over the whole window, as a modal does, nothing can.
    pub(super) fn reach(&self) -> Vec<NodeId> {
        let (mut shown, mut barrier) = (Vec::new(), 0);
        // last first, so the first is taken first
        let mut left: Vec<_> = self
            .nodes
            .roots
            .iter()
            .rev()
            .map(|&id| (id, 0u16))
            .collect();
        while let Some((id, parent_layer)) = left.pop() {
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            let element = &node.element;
            if !element.visible() {
                continue;
            }
            // layers add up as they do when painting
            let layer = parent_layer.saturating_add(element.geometry().layer);
            if layer > barrier && self.blocks_window(element) {
                barrier = layer;
            }
            shown.push((id, layer));
            let inner = layer.saturating_add(matches!(element, Element::Frame(_)) as u16);
            left.extend(node.children.iter().rev().map(|&child| (child, inner)));
        }
        shown
            .into_iter()
            .filter(|&(_, layer)| layer >= barrier)
            .map(|(id, _)| id)
            .collect()
    }

    fn blocks_window(&self, element: &Element) -> bool {
        let (size, window) = (element.geometry().size, self.window.size());
        size.x() >= window.x() && size.y() >= window.y() && element.blocks_input()
    }

    /// What Tab goes through: what takes keys or is clicked.
    pub fn focus_order(&mut self) -> Vec<NodeId> {
        let mut order = self.reach();
        order.retain(|&id| {
            let Some(node) = self.nodes.get_mut(id) else {
                return false;
            };
            if node.element.input_mut().is_some_and(|h| h.skip_tab) {
                return false;
            }
            let element = &self.nodes.node(id).element;
            // what is clicked beside a popup to close it is not something to go to
            element.listens(Interest::Focus)
                || element.listens(Interest::Activate) && !self.blocks_window(element)
        });
        order
    }

    /// Focuses the node after the focused one, or before it, going round at the ends, scrolls to
    /// it and puts the focus ring on it. False if there is none to go to.
    pub fn focus_step(&mut self, back: bool) -> bool {
        let order = self.focus_order();
        let at = self
            .input
            .focused
            .and_then(|focused| order.iter().position(|&id| id == focused));
        let next = match (at, back) {
            (Some(at), false) => order.get(at + 1).or(order.first()),
            (Some(at), true) => at.checked_sub(1).map_or(order.last(), |at| order.get(at)),
            (None, false) => order.first(),
            (None, true) => order.last(),
        };
        let Some(&next) = next else {
            return false;
        };
        self.nodes.reveal = Some((next, false));
        // before the handlers run, as they can move the focus on and the ring with it
        self.nodes.ring = Some(next);
        self.nodes.repaint_mutator();
        self.set_focus(Some(next));
        true
    }

    /// Clicks the focused node for Enter or Space. One with a key handler has those keys itself,
    /// and one that a modal has covered since it got the focus is out of reach.
    pub(crate) fn activate(&mut self) -> bool {
        let Some(id) = self.input.focused else {
            return false;
        };
        let clicked = self.nodes.get(id).is_some_and(|node| {
            node.element.listens(Interest::Activate) && !node.element.listens(Interest::Focus)
        });
        clicked && self.focus_order().contains(&id) && self.fire(id, Event::Click)
    }
}
