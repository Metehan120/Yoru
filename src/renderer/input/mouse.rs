use std::time::{Duration, Instant};

use super::{Dragging, Event};
use crate::{
    elements::{BAR_MARGIN, Drag, DragPhase, Element, Hit, MouseEvent, MouseKind, NodeId, Pointer},
    renderer::render_tree::RenderTree,
    utils::{Cursor, Vec2},
};

/// Presses closer together than this, in time and in pixels, count as one multi-click.
const MULTI_CLICK: Duration = Duration::from_millis(500);
const MULTI_CLICK_SLOP: f32 = 4.0;

impl RenderTree {
    /// Updates `clicks` for a press: it counts up to 3 and then starts over.
    fn count_click(&mut self, cursor: [f32; 2]) {
        let now = Instant::now();
        let again = self.last_press.is_some_and(|(at, [x, y])| {
            now - at <= MULTI_CLICK
                && (cursor[0] - x).abs() <= MULTI_CLICK_SLOP
                && (cursor[1] - y).abs() <= MULTI_CLICK_SLOP
        });
        self.clicks = if again { self.clicks % 3 + 1 } else { 1 };
        self.last_press = Some((now, cursor));
    }

    /// Picks the cursor for the mouse position. Called when the mouse moves and after a draw, since
    /// the layout can change under a mouse that is still. A drag keeps the cursor it started with.
    pub fn update_cursor(&mut self, mouse: [f32; 2]) {
        if self.dragging.is_some() {
            return;
        }
        self.hover_cursor = self.cursor_at(mouse);
        self.apply_cursor();
    }

    /// The cursor of the topmost target under the mouse, or of its closest ancestor that has one.
    fn cursor_at(&mut self, mouse: [f32; 2]) -> Option<Cursor> {
        if self
            .find_top(mouse, |g, mouse| {
                g.thumb().is_some_and(|[x, y, w, h]| {
                    mouse[0] >= x && mouse[0] < x + w && mouse[1] >= y && mouse[1] < y + h
                })
            })
            .is_some()
        {
            return Some(Cursor::Normal);
        }
        let mut at = self.top_where(mouse, |_| true);
        while let Some(id) = at {
            let node = self.dynamic_tree.get(&id)?;
            let (parent, cursor) = (node.parent, node.element.cursor());
            // a text's box can be much wider than its text, so the default I-beam needs a closer look
            let blank = matches!(&node.element, Element::Text(l) if l.cursor.is_none())
                && !self.on_text(id, mouse);
            if cursor.is_some() && !blank {
                return cursor;
            }
            at = parent;
        }
        None
    }

    /// Sends raw input to `on_mouse`: to the captured node while a button is down, otherwise to
    /// the topmost one under the cursor. Returns true if a handler ran.
    pub fn mouse(&mut self, kind: MouseKind, cursor: [f32; 2]) -> bool {
        let seen = self.global_mouse(kind, cursor);
        if let MouseKind::Press(button) = kind {
            if self.held.is_empty() {
                self.captured = self.top(cursor, Hit::Mouse);
            }
            self.held.push(button);
        }
        let target = if self.held.is_empty() {
            self.top(cursor, Hit::Mouse)
        } else {
            self.captured
        };
        if let MouseKind::Release(button) = kind {
            self.held.retain(|&b| b != button);
        }
        target.is_some_and(|id| self.fire_mouse(id, kind, cursor)) || seen
    }

    /// Forgets held buttons, for when their release will never arrive.
    pub fn drop_mouse(&mut self) {
        self.held.clear();
        self.captured = None;
    }

    /// Runs the `on_mouse` handler, taking it out while it runs like `fire` does.
    fn fire_mouse(&mut self, id: NodeId, kind: MouseKind, cursor: [f32; 2]) -> bool {
        let Some(node) = self.dynamic_tree.get_mut(&id) else {
            return false;
        };
        let g = *node.element.geometry();
        let [x, y] = self.local_cursor(id, cursor);
        let Some(node) = self.dynamic_tree.get_mut(&id) else {
            return false;
        };
        let Some(mut f) = node.element.on_mouse_mut().and_then(|h| h.take()) else {
            return false;
        };
        let event = MouseEvent {
            kind,
            cursor: Vec2::new(cursor[0], cursor[1]),
            local: Vec2::new(x - g.pos.x(), y - g.pos.y()),
            size: g.size,
        };
        f(
            &mut crate::ui::Ui {
                tree: &mut *self,
                parent: None,
            },
            id,
            &event,
        );
        if let Some(handler) = self
            .dynamic_tree
            .get_mut(&id)
            .and_then(|n| n.element.on_mouse_mut())
        {
            handler.get_or_insert(f);
        }
        true
    }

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
    /// with `on_drag` starts a frame drag (Start phase), or else selectable text under the cursor starts a
    /// selection. The press is also a click.
    pub fn press(&mut self, cursor: [f32; 2]) -> bool {
        // thumbs are checked first so a scrollbar wins over what is under it; 4px of slack on the left makes it easier to grab
        let thumb = self.find_top(cursor, |g, cursor| {
            g.thumb().is_some_and(|[x, y, w, h]| {
                cursor[0] >= x - 4.0
                    && cursor[0] < x + w + 4.0
                    && cursor[1] >= y
                    && cursor[1] < y + h
            })
        });

        if let Some(id) = thumb {
            self.last_press = None;
            let thumb_y = self
                .node(id)
                .element
                .geometry()
                .thumb()
                .map_or(0.0, |t| t[1]);
            // `grab` is where inside the thumb it was grabbed, so it does not jump to the cursor
            self.dragging = Some(Dragging::Thumb {
                id,
                grab: self.local_cursor(id, cursor)[1] - thumb_y,
            });
            return true;
        }

        self.count_click(cursor);
        let mut changed = self.clear_selection();
        if let Some(id) = self.top(cursor, Hit::Drag) {
            self.dragging = Some(Dragging::Frame {
                id,
                start: cursor,
                last: cursor,
            });
            changed |= self.drag_frame(id, DragPhase::Start, cursor, [0.0; 2], [0.0; 2]);
        } else if let Some(id) = self.selectable_at(cursor) {
            changed |= self.start_selection(id, cursor);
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
        // where on the node, while `delta` and `total` stay in window directions
        let [x, y] = self.local_cursor(id, cursor);
        let drag = Drag {
            phase,
            cursor: Vec2::new(x, y),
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
            Some(Dragging::Select { id, word }) => self.extend_selection(id, word, cursor),
            Some(Dragging::Thumb { id, grab }) => {
                let y = self.local_cursor(id, cursor)[1];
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
                let t = ((y - grab - g.pos.y() - BAR_MARGIN) / free).clamp(0.0, 1.0);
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
            let [x, y] = self.local_cursor(id, cursor);
            let g = self.node(id).element.geometry();
            let pointer = Pointer {
                cursor: Vec2::new(cursor[0], cursor[1]),
                local: Vec2::new(x - g.pos.x(), y - g.pos.y()),
                size: g.size,
            };
            changed |= self.fire(id, Event::Move(pointer));
        }
        changed
    }

    /// Scrolls the topmost scroll area under the cursor, clamped to its content. Returns true if the offset changed.
    /// Sends the wheel to what is under the cursor, topmost first. A node with `on_wheel` gets it
    /// and can pass it on by returning false. The first scrollable node takes it: it scrolls its
    /// content, or does nothing when it is already at the end.
    pub fn scroll(&mut self, cursor: [f32; 2], dy: f32) -> bool {
        let candidates: Vec<NodeId> = self
            .targets
            .iter()
            .rev()
            .filter(|(id, target)| {
                self.dynamic_tree.get(id).is_some_and(|n| {
                    n.element.visible()
                        && target.contains(n.element.geometry(), cursor, &self.transforms)
                        && (n.element.wheel() || n.element.geometry().scrollable)
                })
            })
            .map(|(&id, _)| id)
            .collect();

        for id in candidates {
            if self
                .dynamic_tree
                .get(&id)
                .is_some_and(|n| n.element.wheel())
            {
                if self.fire_wheel(id, dy) {
                    return true;
                }
                continue;
            }
            return self.scroll_content(id, dy);
        }
        false
    }

    /// Runs the `on_wheel` handler, taking it out while it runs like `fire` does.
    fn fire_wheel(&mut self, id: NodeId, dy: f32) -> bool {
        let Some(mut f) = self
            .dynamic_tree
            .get_mut(&id)
            .and_then(|n| n.element.on_wheel_mut())
            .and_then(|h| h.take())
        else {
            return false;
        };
        let handled = f(
            &mut crate::ui::Ui {
                tree: &mut *self,
                parent: None,
            },
            dy,
        );
        if let Some(handler) = self
            .dynamic_tree
            .get_mut(&id)
            .and_then(|n| n.element.on_wheel_mut())
        {
            handler.get_or_insert(f);
        }
        handled
    }

    fn scroll_content(&mut self, id: NodeId, dy: f32) -> bool {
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
