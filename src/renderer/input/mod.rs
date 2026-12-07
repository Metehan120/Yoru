mod global;
mod keyboard;
mod mouse;
mod select;

pub use global::{EventId, Globals};

use crate::{
    elements::{Drag, Element, Geometry, Hit, NodeId, Pointer},
    renderer::render_tree::RenderTree,
    ui::Ui,
};

/// What `fire` delivers to a node. Move is sent on every cursor move over a hoverable node, Hover and Leave only when the topmost one changes.
enum Event {
    Click,
    Hover,
    Leave,
    Focus,
    Blur,
    Drag(Drag),
    Move(Pointer),
}

/// The active drag: a scrollbar thumb (`grab` is where inside the thumb it was grabbed), a frame
/// with an `on_drag` handler, or text being selected.
pub enum Dragging {
    Thumb {
        id: NodeId,
        grab: f32,
    },
    Frame {
        id: NodeId,
        start: [f32; 2],
        last: [f32; 2],
    },
    Select {
        id: NodeId,
        /// The word a double click started on.
        word: (usize, usize),
    },
}

impl RenderTree {
    /// The topmost node over the cursor that has the handler `kind` asks for. Only the targets from
    /// the last layout are looked at, which are the visible nodes that take input. Higher layer wins,
    /// and on a tie the later one, which is drawn on top. Targets removed since are skipped.
    fn top(&self, cursor: [f32; 2], kind: Hit) -> Option<NodeId> {
        self.top_where(cursor, |element| element.wants(kind))
    }

    /// Like `top`, for any condition on the element.
    fn top_where(&self, cursor: [f32; 2], wanted: impl Fn(&Element) -> bool) -> Option<NodeId> {
        let mut best: Option<(u16, NodeId)> = None;
        for (&id, target) in &self.targets {
            if best.is_some_and(|(layer, _)| target.layer < layer) {
                continue;
            }
            let Some(node) = self.dynamic_tree.get(&id) else {
                continue;
            };
            let element = &node.element;
            if element.visible()
                && wanted(element)
                && target.contains(element.geometry(), cursor, &self.transforms)
            {
                best = Some((target.layer, id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// The last (topmost) target under the cursor whose geometry `pick` accepts. `pick` gets the
    /// cursor in the node's unrotated space.
    fn find_top(
        &self,
        cursor: [f32; 2],
        pick: impl Fn(&Geometry, [f32; 2]) -> bool,
    ) -> Option<NodeId> {
        self.targets
            .iter()
            .rev()
            .find(|(id, target)| {
                self.dynamic_tree.get(id).is_some_and(|n| {
                    let g = n.element.geometry();
                    n.element.visible()
                        && target.contains(g, cursor, &self.transforms)
                        && pick(g, self.transforms[target.transform as usize].invert(cursor))
                })
            })
            .map(|(&id, _)| id)
    }

    /// Runs the handler for `event` on a node. The handler is taken out of the node while it runs (so it
    /// can use the tree), and gets copies of the node's own style and geometry that are written back afterwards.
    /// The write-back is skipped when the handler reached its own node through the `Ui`, so such an
    /// edit is kept and changes made through the arguments are dropped. Returns true if a handler ran.
    fn fire(&mut self, id: NodeId, event: Event) -> bool {
        if !self.dynamic_tree.contains_key(&id) {
            return false;
        }

        macro_rules! fire {
            ($variant:ident, $field:ident $(, $arg:expr)?) => {{
                let Element::$variant(e) = &mut self.node_mut(id).element else {
                    return false;
                };
                let Some(mut f) = e.$field.take() else {
                    return false;
                };
                // copies given to the handler, see the docs on `fire`
                let (mut style, mut geometry) = (e.style, e.geometry);
                // nested fires save and restore the outer handler's state
                let outer = (self.firing.replace(id), std::mem::take(&mut self.touched));

                f(
                    &mut Ui {
                        tree: &mut *self,
                        parent: None,
                    },
                    (&mut style, &mut geometry)
                    $(, $arg)?
                );

                let touched = self.touched;
                (self.firing, self.touched) = outer;

                // a handler that edited its own node through the `Ui` (a widget mutator) changed
                // the real style and geometry, so the stale copies must not be written back over
                // them. The handler itself is always put back unless it was replaced.
                if let Some(node) = self.dynamic_tree.get_mut(&id) {
                    if let Element::$variant(e) = &mut node.element {
                        if !touched {
                            e.style = style;
                            e.geometry = geometry;
                        }
                        e.$field.get_or_insert(f);
                    }
                }
                // handlers can change style or size, so the node is marked
                self.mark(id);
                true
            }};
        }

        // only frames and texts have handlers
        let frame = match &self.node(id).element {
            Element::Frame(_) => true,
            Element::Text(_) => false,
            _ => return false,
        };
        match (frame, event) {
            (true, Event::Click) => fire!(Frame, on_click),
            (true, Event::Hover) => fire!(Frame, on_hover),
            (true, Event::Leave) => fire!(Frame, on_leave),
            (true, Event::Focus) => fire!(Frame, on_focus),
            (true, Event::Blur) => fire!(Frame, on_blur),
            (true, Event::Drag(d)) => fire!(Frame, on_drag, &d),
            (true, Event::Move(p)) => fire!(Frame, on_move, &p),
            (false, Event::Click) => fire!(Text, on_click),
            (false, Event::Hover) => fire!(Text, on_hover),
            (false, Event::Leave) => fire!(Text, on_leave),
            (false, Event::Focus) => fire!(Text, on_focus),
            (false, Event::Blur) => fire!(Text, on_blur),
            (false, Event::Move(p)) => fire!(Text, on_move, &p),
            (false, Event::Drag(_)) => false,
        }
    }
}
