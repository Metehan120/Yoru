//! The pointer: hover, clicks, drags, the wheel and the cursor icon.

use std::time::Duration;
use winit::event::MouseButton;

use super::{Dragging, Event};
use crate::{
    raw_elements::{
        Drag, DragPhase, Element, ElementKind, Geometry, MouseEvent, MouseKind, NodeId, Pointer,
        events::Interest, layout::Axis,
    },
    renderer::render_tree::RenderTree,
    utils::{Cursor, Vec2},
};

/// Presses closer together than this, in time and in pixels, count as one multi-click.
const MULTI_CLICK: Duration = Duration::from_millis(500);
const MULTI_CLICK_SLOP: f32 = 4.0;
/// Extra room to each side of a scrollbar to make it easier to grab.
const THUMB_SLACK: f32 = 4.0;
/// A press that moved no further than this is a click, also where a drag scrolls.
const DRAG_SLOP: f32 = 4.0;

impl RenderTree {
    /// A mouse button going down or up at `cursor`.
    pub fn button(&mut self, button: MouseButton, pressed: bool, cursor: Vec2) -> bool {
        let (auto, coasting) = (
            self.input.touchpad.autoscrolling(),
            self.input.touchpad.coasting(),
        );
        if pressed {
            self.input.touchpad.stop();
        }
        let kind = if pressed {
            MouseKind::Press(button)
        } else {
            MouseKind::Release(button)
        };
        let mut changed = self.mouse(kind, cursor);
        // the press that ends an autoscroll does nothing else
        if auto && pressed {
            return changed;
        }
        match button {
            MouseButton::Left if pressed => {
                changed |= self.press(cursor);
                // catching what glides is not a click
                if let Some(Dragging::Scroll { moved, .. }) = &mut self.input.dragging {
                    *moved = coasting;
                }
            }
            MouseButton::Left => changed |= self.end_scroll_drag() | self.release(),
            MouseButton::Middle if pressed => self.start_autoscroll(cursor),
            MouseButton::Middle => self.input.touchpad.release_autoscroll(cursor),
            _ => {}
        }
        changed
    }

    fn count_click(&mut self, cursor: Vec2) {
        let now = self.clock.now();
        let again = self.input.last_press.is_some_and(|(at, last)| {
            now - at <= MULTI_CLICK && (cursor - last).abs().max_element() <= MULTI_CLICK_SLOP
        });
        self.input.clicks = if again { self.input.clicks % 3 + 1 } else { 1 };
        self.input.last_press = Some((now, cursor));
    }

    /// Also called after a draw, since the layout can change under a still mouse. A drag keeps
    /// the cursor it started with.
    pub fn update_cursor(&mut self, mouse: Vec2) {
        if self.input.dragging.is_some() {
            return;
        }
        self.window.hover_cursor = if self.input.touchpad.autoscrolling() {
            Some(Cursor::AllScroll)
        } else {
            self.cursor_at(mouse)
        };
        self.window.apply_cursor();
    }

    /// Tells what listens of where the pointer moved, at once if no frame is on its way, and else
    /// when it comes, so that a mouse which reports far more often than the screen draws runs
    /// the handlers once a frame. True if that needs a redraw.
    pub fn pointer_moved(&mut self, cursor: Vec2) -> bool {
        self.input.held_move = Some(cursor);
        // a covered window gets no frames to wait for
        if self.input.coalesce && self.input.frame_due && !self.window.occluded {
            return false;
        }
        self.catch_up()
    }

    /// Takes the move that was held back, before a frame and before any other input, which has to
    /// find the pointer where it is.
    pub fn catch_up(&mut self) -> bool {
        let Some(cursor) = self.input.held_move.take() else {
            return false;
        };
        let raw = self.mouse(MouseKind::Move, cursor);
        self.input.touchpad.steer(cursor, self.clock.now());
        let changed = self.drag(cursor) || self.hover(cursor);
        self.update_cursor(cursor);
        changed || raw
    }

    /// The cursor of the topmost target under the mouse, or of its closest ancestor with one.
    fn cursor_at(&mut self, mouse: Vec2) -> Option<Cursor> {
        self.cursor_source(mouse).map(|(cursor, _)| cursor)
    }

    /// `cursor_at`, with the node it comes from, `None` for a scrollbar's.
    pub fn cursor_source(&mut self, mouse: Vec2) -> Option<(Cursor, Option<NodeId>)> {
        if self.thumb_at(mouse, 0.0).is_some() {
            return Some((Cursor::Normal, None));
        }
        let mut at = self.top_where(mouse, |_| true);
        while let Some(id) = at {
            if self.link_under(id, mouse).is_some() {
                return Some((Cursor::Click, Some(id)));
            }
            let node = self.nodes.get(id)?;
            let (parent, cursor) = (node.parent, node.element.cursor());
            // a text's box can be much wider than its text, so the default I-beam needs a closer look
            let blank = matches!(&node.element, Element::Text(text) if text.cursor.is_none())
                && !self.on_text(id, mouse);
            if let Some(cursor) = cursor.filter(|_| !blank) {
                return Some((cursor, Some(id)));
            }
            at = parent;
        }
        None
    }

    /// Raw input for `on_mouse`: to the captured node while a button is down, otherwise to the
    /// topmost one under the cursor.
    pub fn mouse(&mut self, kind: MouseKind, cursor: Vec2) -> bool {
        let seen = self.global_mouse(kind, cursor);
        if let MouseKind::Press(button) = kind {
            if self.input.held.is_empty() {
                self.input.captured = self.top(cursor, Interest::Mouse);
            }
            self.input.held.push(button);
        }
        let target = if self.input.held.is_empty() {
            self.top(cursor, Interest::Mouse)
        } else {
            self.input.captured
        };
        if let MouseKind::Release(button) = kind {
            self.input.held.retain(|&held| held != button);
        }
        target.is_some_and(|id| self.fire_mouse(id, kind, cursor)) || seen
    }

    /// For when the release of held buttons will never arrive.
    pub fn drop_mouse(&mut self) -> bool {
        self.input.held.clear();
        self.input.captured = None;
        self.input.touchpad.end_autoscroll();
        // the drag did not end over anything
        self.let_go(None) | self.release()
    }

    fn fire_mouse(&mut self, id: NodeId, kind: MouseKind, cursor: Vec2) -> bool {
        let Some(pointer) = self.pointer(id, cursor) else {
            return false;
        };
        let event = MouseEvent {
            kind,
            cursor: pointer.cursor,
            local: pointer.local,
            size: pointer.size,
        };
        self.invoke(id, |h| &mut h.mouse, |ui, f| f(ui, id, &event))
            .is_some()
    }

    /// The cursor as seen by a node.
    pub(super) fn pointer(&self, id: NodeId, cursor: Vec2) -> Option<Pointer> {
        let geometry = self.nodes.get(id)?.element.geometry();
        Some(Pointer {
            cursor,
            local: self.scene.local(id, cursor) - geometry.pos,
            size: geometry.size,
        })
    }

    pub fn click(&mut self, cursor: Vec2) -> bool {
        // the ring is for the keyboard
        if self.nodes.ring.take().is_some() {
            self.nodes.repaint_mutator();
        }
        // clicking what already has the focus keeps it
        let focus = self.top(cursor, Interest::Focus).filter(|&id| {
            self.input.focused == Some(id) || self.nodes.node(id).element.focus_on_click()
        });
        let focus_changed = self.set_focus(focus);
        let Some(id) = self.top(cursor, Interest::Click) else {
            return focus_changed;
        };
        let linked = self.link_under(id, cursor).is_some_and(|link| {
            self.invoke(id, |h| &mut h.link, |ui, f| f(ui, &link))
                .is_some()
        });
        self.fire(id, Event::Click) || linked || focus_changed
    }

    /// A scrollbar wins over what is under it. Otherwise this starts a frame drag or a text
    /// selection, and is also a click.
    pub fn press(&mut self, cursor: Vec2) -> bool {
        if let Some((id, axis)) = self.thumb_at(cursor, THUMB_SLACK) {
            self.input.last_press = None;
            let top = self
                .nodes
                .node(id)
                .element
                .geometry()
                .thumb(axis)
                .map_or(0.0, |thumb| axis.main(thumb.pos));
            let grab = axis.main(self.scene.local(id, cursor)) - top;
            self.input.dragging = Some(Dragging::Thumb { id, axis, grab });
            return true;
        }

        self.count_click(cursor);
        let mut changed = self.clear_selection();
        let targets = self.scrollers(cursor, Interest::Drag, |g| g.drag_scroll && g.overflows());
        if !targets.is_empty() {
            self.input.dragging = Some(Dragging::Scroll {
                targets,
                start: cursor,
                last: cursor,
                moved: false,
            });
            return changed;
        }
        if let Some(id) = self.top(cursor, Interest::Drag) {
            self.input.dragging = Some(Dragging::Frame {
                id,
                start: cursor,
                last: cursor,
            });
            changed |= self.drag_frame(id, DragPhase::Start, cursor, Vec2::ZERO, Vec2::ZERO);
        } else if let Some(id) = self.selectable_at(cursor) {
            changed |= self.start_selection(id, cursor);
        }
        changed |= self.click(cursor);
        changed
    }

    fn drag_frame(
        &mut self,
        id: NodeId,
        phase: DragPhase,
        cursor: Vec2,
        delta: Vec2,
        total: Vec2,
    ) -> bool {
        // the cursor is on the node, `delta` and `total` stay in window directions
        let drag = Drag {
            phase,
            cursor: self.scene.local(id, cursor),
            delta,
            total,
        };
        self.fire(id, Event::Drag(drag))
    }

    pub fn drag(&mut self, cursor: Vec2) -> bool {
        match self.input.dragging {
            None => false,
            Some(Dragging::Select { id, word }) => self.extend_selection(id, word, cursor),
            Some(Dragging::Thumb { id, axis, grab }) => self.drag_thumb(id, axis, grab, cursor),
            Some(Dragging::Scroll { .. }) => self.drag_content(cursor),
            Some(Dragging::Frame { id, start, last }) => {
                if !self.nodes.contains(id) {
                    self.input.dragging = None;
                    return self.let_go(None);
                }
                let delta = cursor - last;
                if delta == Vec2::ZERO {
                    return false;
                }
                self.input.dragging = Some(Dragging::Frame {
                    id,
                    start,
                    last: cursor,
                });
                let total = cursor - start;
                let moved = self.drag_frame(id, DragPhase::Move, cursor, delta, total);
                self.carry(cursor) || moved
            }
        }
    }

    /// What is scrolled from `cursor`, innermost first: the `wanted` ones the topmost node is in.
    /// None if something closer wants `taken`.
    pub(super) fn scrollers(
        &self,
        cursor: Vec2,
        taken: Interest,
        wanted: impl Fn(&Geometry) -> bool,
    ) -> Vec<(NodeId, bool)> {
        let mut found = Vec::new();
        let mut at = self.top_where(cursor, |_| true);
        while let Some(id) = at
            && let Some(node) = self.nodes.get(id)
        {
            if wanted(node.element.geometry()) {
                found.push((id, false));
            } else if found.is_empty() && node.element.listens(taken) {
                break;
            }
            at = node.parent;
        }
        found
    }

    fn drag_content(&mut self, cursor: Vec2) -> bool {
        let Some(Dragging::Scroll {
            targets,
            start,
            last,
            moved,
        }) = self.input.dragging.take()
        else {
            return false;
        };
        let moved = moved || (cursor - start).abs().max_element() > DRAG_SLOP;
        let mut changed = false;
        let mut reached = last;
        if moved {
            // the content follows the pointer, also when it is rotated
            let id = targets[0].0;
            let by = self.scene.local(id, last) - self.scene.local(id, cursor);
            changed = self.scroll_through(&targets, by, false);
            self.input.touchpad.track(by, self.clock.now());
            self.window.hover_cursor = Some(Cursor::Grabbing);
            self.window.apply_cursor();
            reached = cursor;
        }
        self.input.dragging = Some(Dragging::Scroll {
            targets,
            start,
            last: reached,
            moved,
        });
        changed
    }

    /// The button came up: glides on, or is the click that `press` held back.
    fn end_scroll_drag(&mut self) -> bool {
        match self.input.dragging.take() {
            Some(Dragging::Scroll {
                targets,
                start,
                moved,
                ..
            }) => {
                if !moved {
                    return self.click(start);
                }
                let time = targets
                    .iter()
                    .find_map(|&(id, _)| self.nodes.get(id)?.element.geometry().drag_scroll_time)
                    .unwrap_or(self.input.coast);
                // the speed shrinks to a third three times in that
                let slowdown = time.as_secs_f32() / 3.0;
                let now = self.clock.now();
                self.input.touchpad.let_go(targets, false, slowdown, now);
                false
            }
            other => {
                self.input.dragging = other;
                false
            }
        }
    }

    fn drag_thumb(&mut self, id: NodeId, axis: Axis, grab: f32, cursor: Vec2) -> bool {
        let at = axis.main(self.scene.local(id, cursor));
        let Some(node) = self.nodes.get_mut(id) else {
            self.input.dragging = None;
            return false;
        };
        let geometry = node.element.geometry();
        let Some(to) = geometry.scroll_for_thumb(axis, at - grab) else {
            return false;
        };
        let scroll = match axis {
            Axis::Horizontal => Vec2::new(to, geometry.scroll.y()),
            Axis::Vertical => Vec2::new(geometry.scroll.x(), to),
        };
        self.scroll_to(id, scroll)
    }

    pub fn release(&mut self) -> bool {
        match self.input.dragging {
            Some(Dragging::Frame { id, start, last }) => {
                // dropped first, while the source is still known and before it hears of the end
                let dropped = self.input.carried.is_some() && self.let_go(Some(last));
                self.input.dragging = None;
                self.drag_frame(id, DragPhase::End, last, Vec2::ZERO, last - start) || dropped
            }
            _ => {
                self.input.dragging = None;
                false
            }
        }
    }

    /// Only the topmost hoverable node is tracked, its ancestors do not get Hover.
    pub fn hover(&mut self, cursor: Vec2) -> bool {
        let target = self.top(cursor, Interest::Hover);
        let mut changed = false;
        if target != self.input.hovered {
            // updated before the handlers run, since they may remove nodes
            let old = std::mem::replace(&mut self.input.hovered, target);
            if let Some(id) = old {
                changed |= self.fire(id, Event::Leave);
            }
            if let Some(id) = target {
                changed |= self.fire(id, Event::Hover);
            }
        }
        if let Some(id) = target
            && let Some(pointer) = self.pointer(id, cursor)
        {
            changed |= self.fire(id, Event::Move(pointer));
        }
        changed
    }

    /// Topmost first: a node with `on_wheel` can pass `dy` on by returning false, and each axis
    /// goes to the first node that scrolls it, even at the end of its content.
    pub fn scroll(&mut self, cursor: Vec2, wheel: Vec2) -> bool {
        let targets = self.scroll_targets(cursor);
        self.scroll_through(&targets, wheel, self.shifted(wheel))
    }

    /// Shift turns a vertical wheel sideways, unless the system already did.
    pub(super) fn shifted(&self, wheel: Vec2) -> bool {
        self.input.modifiers.shift_key() && wheel.x() == 0.0
    }

    /// What can take the wheel under the cursor, topmost first, and whether by a handler.
    pub(super) fn scroll_targets(&self, cursor: Vec2) -> Vec<(NodeId, bool)> {
        self.reachable(cursor)
            .filter_map(|(target, element)| {
                let handles = element.listens(Interest::Wheel);
                (handles || element.geometry().scrolls()).then_some((target.id, handles))
            })
            .collect()
    }

    pub(super) fn scroll_through(
        &mut self,
        targets: &[(NodeId, bool)],
        wheel: Vec2,
        shifted: bool,
    ) -> bool {
        let mut left = if shifted {
            Vec2::new(wheel.y(), 0.0)
        } else {
            wheel
        };

        let mut changed = false;
        for &(id, handles) in targets {
            if left == Vec2::ZERO {
                break;
            }
            if handles {
                let dy = wheel.y();
                let free = if shifted { left.x() } else { left.y() } != 0.0;
                if free && self.invoke(id, |h| &mut h.wheel, |ui, f| f(ui, dy)) == Some(true) {
                    changed = true;
                    left = Vec2::new(if shifted { 0.0 } else { left.x() }, 0.0);
                }
                continue;
            }

            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            let (scroll, rest) = node.element.geometry().scroll_by(left);
            left = rest;
            changed |= self.scroll_to(id, scroll);
        }
        changed
    }

    fn scroll_to(&mut self, id: NodeId, scroll: Vec2) -> bool {
        let Some(node) = self.nodes.get_mut(id) else {
            return false;
        };
        let geometry = node.element.geometry_mut();
        let changed = scroll != geometry.scroll;
        geometry.scroll = scroll;
        if changed {
            self.nodes.repaint(id);
        }
        changed
    }
}
