use super::{Dragging, Event};
use crate::{
    elements::{BAR_MARGIN, Drag, DragPhase, Hit, NodeId, Pointer},
    renderer::render_tree::RenderTree,
    utils::Vec2,
};

impl RenderTree {
    /// Focuses the topmost focusable node (blurring the old one), then runs the topmost `on_click`.
    pub fn click(&mut self, cursor: [f32; 2]) -> bool {
        let target = self.top(cursor, Hit::Focus);
        let focus_changed = self.set_focus(target);

        let Some(id) = self.top(cursor, Hit::Click) else {
            return focus_changed;
        };
        self.fire(id, Event::Click) || focus_changed
    }

    /// Mouse down. A scrollbar thumb under the cursor starts a thumb drag. Otherwise the topmost frame
    /// with `on_drag` starts a frame drag (Start phase), and the press is also a click.
    pub fn press(&mut self, cursor: [f32; 2]) -> bool {
        // thumbs are checked first so a scrollbar wins over what is under it; 4px of slack on the left makes it easier to grab
        let thumb = self.find_top(cursor, |g| {
            g.thumb().is_some_and(|[x, y, w, h]| {
                cursor[0] >= x - 4.0
                    && cursor[0] < x + w + 4.0
                    && cursor[1] >= y
                    && cursor[1] < y + h
            })
        });

        if let Some(id) = thumb {
            let thumb_y = self
                .node(id)
                .element
                .geometry()
                .thumb()
                .map_or(0.0, |t| t[1]);
            // `grab` is where inside the thumb it was grabbed, so it does not jump to the cursor
            self.dragging = Some(Dragging::Thumb {
                id,
                grab: cursor[1] - thumb_y,
            });
            return true;
        }

        let mut changed = false;
        if let Some(id) = self.top(cursor, Hit::Drag) {
            self.dragging = Some(Dragging::Frame {
                id,
                start: cursor,
                last: cursor,
            });
            changed |= self.drag_frame(id, DragPhase::Start, cursor, [0.0; 2], [0.0; 2]);
        }
        // a press is also a click
        changed |= self.click(cursor);
        changed
    }

    /// Builds a `Drag` for the phase and sends it to the node.
    fn drag_frame(
        &mut self,
        id: NodeId,
        phase: DragPhase,
        cursor: [f32; 2],
        delta: [f32; 2],
        total: [f32; 2],
    ) -> bool {
        let drag = Drag {
            phase,
            cursor: Vec2::new(cursor[0], cursor[1]),
            delta: Vec2::new(delta[0], delta[1]),
            total: Vec2::new(total[0], total[1]),
        };
        self.fire(id, Event::Drag(drag))
    }

    /// Cursor moved with the button down. A thumb drag maps the cursor to a scroll position. A frame
    /// drag sends Move with the delta since the last event and the total since the press.
    pub fn drag(&mut self, cursor: [f32; 2]) -> bool {
        match self.dragging {
            None => false,
            Some(Dragging::Thumb { id, grab }) => {
                let Some(node) = self.dynamic_tree.get_mut(&id) else {
                    self.dragging = None;
                    return false;
                };
                let g = node.element.geometry_mut();
                let Some([_, _, _, h]) = g.thumb() else {
                    return false;
                };

                // distance the thumb can travel
                let free = (g.size.y() - 2.0 * BAR_MARGIN - h).max(1.0);
                // 0..1 position of the thumb along its track
                let t = ((cursor[1] - grab - g.pos.y() - BAR_MARGIN) / free).clamp(0.0, 1.0);
                let new = t * (g.content - g.size.y()).max(0.0);
                let changed = new != g.scroll;
                g.scroll = new;
                if changed {
                    self.touch(id);
                }
                changed
            }
            Some(Dragging::Frame { id, start, last }) => {
                if !self.dynamic_tree.contains_key(&id) {
                    self.dragging = None;
                    return false;
                }
                let delta = [cursor[0] - last[0], cursor[1] - last[1]];
                // no movement, no event
                if delta == [0.0, 0.0] {
                    return false;
                }
                self.dragging = Some(Dragging::Frame {
                    id,
                    start,
                    last: cursor,
                });
                let total = [cursor[0] - start[0], cursor[1] - start[1]];
                self.drag_frame(id, DragPhase::Move, cursor, delta, total)
            }
        }
    }

    /// Mouse up. Ends a frame drag with an End event at the last cursor position.
    pub fn release(&mut self) -> bool {
        match self.dragging.take() {
            Some(Dragging::Frame { id, start, last }) => {
                let total = [last[0] - start[0], last[1] - start[1]];
                self.drag_frame(id, DragPhase::End, last, [0.0; 2], total)
            }
            _ => false,
        }
    }

    /// Cursor moved. Sends Leave to the old topmost hoverable node and Hover to the new one when it changes.
    /// Move is sent every time, with the cursor in window and node-local coordinates.
    /// Only the topmost node is tracked, its ancestors do not get Hover.
    pub fn hover(&mut self, cursor: [f32; 2]) -> bool {
        let target = self.top(cursor, Hit::Hover);
        let mut changed = false;

        if target != self.hovered {
            // `hovered` is updated before the handlers run, since they may remove nodes
            let old = std::mem::replace(&mut self.hovered, target);
            if let Some(id) = old {
                changed |= self.fire(id, Event::Leave);
            }
            if let Some(id) = target {
                changed |= self.fire(id, Event::Hover);
            }
        }

        if let Some(id) = target {
            let g = self.node(id).element.geometry();
            let pointer = Pointer {
                cursor: Vec2::new(cursor[0], cursor[1]),
                local: Vec2::new(cursor[0] - g.pos.x(), cursor[1] - g.pos.y()),
                size: g.size,
            };
            changed |= self.fire(id, Event::Move(pointer));
        }
        changed
    }

    /// Scrolls the topmost scroll area under the cursor, clamped to its content. Returns true if the offset changed.
    pub fn scroll(&mut self, cursor: [f32; 2], dy: f32) -> bool {
        let Some(id) = self.find_top(cursor, |g| g.scrollable && g.contains(cursor)) else {
            return false;
        };
        let g = self.node_mut(id).element.geometry_mut();
        // furthest the content can be scrolled
        let max = (g.content - g.size.y()).max(0.0);
        let new = (g.scroll + dy).clamp(0.0, max);
        let changed = new != g.scroll;
        g.scroll = new;
        if changed {
            self.touch(id);
        }
        changed
    }
}
