//! Carrying data from a dragged node to the node it is dropped on.

use std::iter::successors;

use super::Dragging;
use crate::{
    raw_elements::{DropEvent, DropPhase, ElementKind, NodeId, events::Interest},
    renderer::render_tree::RenderTree,
    utils::Vec2,
};

impl RenderTree {
    /// The drop target at `cursor`, never the dragged node or what is inside it. It is the
    /// closest one to what is hit, so what lies on a target does not hide it.
    fn drop_target(&self, cursor: Vec2) -> Option<NodeId> {
        let source = match self.input.dragging {
            Some(Dragging::Frame { id, .. }) => Some(id),
            _ => None,
        };
        let up = |id: NodeId| successors(Some(id), |&id| self.nodes.get(id)?.parent);
        let (hit, _) = self.under(cursor).find(|(target, element)| {
            let in_the_way =
                element.listens(Interest::Drop) || element.blocks_under() || element.blocks_input();
            in_the_way && !up(target.id).any(|id| Some(id) == source)
        })?;
        up(hit.id).find(|&id| {
            self.nodes
                .get(id)
                .is_some_and(|node| node.element.listens(Interest::Drop))
        })
    }

    fn fire_drop(&mut self, id: NodeId, phase: DropPhase, cursor: Vec2) -> bool {
        let (Some(data), Some(pointer)) = (self.input.carried.clone(), self.pointer(id, cursor))
        else {
            return false;
        };
        let event = DropEvent {
            phase,
            cursor: pointer.cursor,
            local: pointer.local,
            size: pointer.size,
            data,
        };
        self.invoke(id, |h| &mut h.drop, |ui, f| f(ui, id, &event))
            .is_some()
    }

    /// Tells the targets what is carried over them.
    pub(super) fn carry(&mut self, cursor: Vec2) -> bool {
        if self.input.carried.is_none() {
            return false;
        }
        let target = self.drop_target(cursor);
        let mut changed = false;
        if target != self.input.over {
            // updated before the handlers run, since they may remove nodes
            if let Some(old) = std::mem::replace(&mut self.input.over, target) {
                changed |= self.fire_drop(old, DropPhase::Leave, cursor);
            }
            if let Some(new) = target {
                changed |= self.fire_drop(new, DropPhase::Enter, cursor);
            }
        }
        if let Some(id) = target {
            changed |= self.fire_drop(id, DropPhase::Over, cursor);
        }
        changed
    }

    /// Ends the carrying, by dropping on what is at `cursor`, or with `None` by giving up.
    pub(super) fn let_go(&mut self, cursor: Option<Vec2>) -> bool {
        let changed = match cursor {
            Some(cursor) => {
                // the last move may not have been at the release
                let entered = self.carry(cursor);
                let target = self.input.over.take();
                target.is_some_and(|id| self.fire_drop(id, DropPhase::Drop, cursor)) || entered
            }
            None => {
                let target = self.input.over.take();
                target.is_some_and(|id| self.fire_drop(id, DropPhase::Leave, Vec2::ZERO))
            }
        };
        self.input.carried = None;
        changed
    }
}
