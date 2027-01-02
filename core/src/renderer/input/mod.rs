//! Input: which element an event goes to, and what happens to it.
//!
//! Hit testing scans the targets recorded during the last layout instead of walking the tree. Of
//! the targets under the cursor that want the event, the one on the highest layer wins, and there is
//! no bubbling. A target that does not want it still hides what is behind it, see `block_under`.
//! `mouse` handles the pointer, `keyboard` the focus and keys, `select` text selection,
//! `touchpad` gliding and pinches, and `global` the window-wide handlers. Handlers are run by `fire`, which gives them copies of
//! their node's style and geometry and marks the tree by what they wrote.

#[cfg(all(
    feature = "accessibility",
    any(target_os = "linux", windows, target_os = "macos")
))]
pub(crate) mod access;
mod drop;
mod focus;
mod global;
mod keyboard;
mod mouse;
mod select;
mod touchpad;

use std::{
    any::Any,
    cell::Cell,
    cmp::Reverse,
    rc::Rc,
    time::{Duration, Instant},
};

use winit::{event::MouseButton, keyboard::ModifiersState};

pub use global::{EventId, Globals};
use touchpad::Touchpad;

use crate::{
    mutable::{Change, GeometryMut, StyleMut, Tracked},
    raw_elements::{
        Drag, Element, ElementKind, NodeId, Pointer, Styled,
        events::{Handlers, InputHandlers, Interest},
        frame::Frame,
        layout::Axis,
        text::RawText,
    },
    renderer::{render_tree::RenderTree, scene::Target},
    ui::Ui,
    utils::{Area, Vec2},
};

/// What the user is doing: where the mouse and keyboard point.
pub struct Input {
    /// The topmost hoverable node under the cursor.
    pub hovered: Option<NodeId>,
    /// The node that receives keys.
    pub focused: Option<NodeId>,
    /// The texts holding what the user selected, in tree order. One, unless the selection ran
    /// across several.
    pub selection: Vec<NodeId>,
    /// Whether a selection can run across texts, see `Ui::set_global_select`.
    pub global_select: bool,
    /// Whether Tab moves the focus, see `Ui::set_tab_focus`.
    pub tab_focus: bool,
    /// Whether a mouse wheel glides, see `Ui::set_smooth_scrolling`.
    pub smooth_scroll: Option<bool>,
    /// Whether the middle button scrolls, see `Ui::set_autoscroll`.
    pub autoscroll: bool,
    /// The `NOTCH` of a smooth wheel, see `Ui::set_smooth_scroll_time`.
    pub notch: f32,
    /// How long a drag of the content goes on, see `Ui::set_drag_scroll_time`.
    pub coast: Duration,
    pub dragging: Option<Dragging>,
    /// Whether a frame was asked for and has not come yet.
    pub frame_due: bool,
    /// Whether moves wait for it, see `Ui::set_move_coalescing`.
    pub coalesce: bool,
    /// Where the pointer went meanwhile, not yet hovered or dragged to.
    pub held_move: Option<Vec2>,
    /// What the drag carries to a drop target, see `Ui::set_drag_data`.
    pub carried: Option<Rc<dyn Any>>,
    /// The drop target it is over.
    pub over: Option<NodeId>,
    /// When and where the last press was.
    pub last_press: Option<(Instant, Vec2)>,
    /// 1, 2 or 3: how many quick presses in a row the last one was.
    pub clicks: u8,
    /// Mouse buttons that are down.
    pub held: Vec<MouseButton>,
    /// The `on_mouse` node under the first of them, which keeps the events until all are up.
    pub captured: Option<NodeId>,
    pub modifiers: ModifiersState,
    pub touchpad: Touchpad,
    /// The node whose styled handler is running.
    pub firing: Option<NodeId>,
    /// Set when that handler reached its own node through the `Ui`.
    pub touched: bool,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            hovered: None,
            focused: None,
            selection: Vec::new(),
            global_select: true,
            tab_focus: true,
            smooth_scroll: None,
            autoscroll: false,
            notch: touchpad::NOTCH,
            coast: touchpad::COAST,
            dragging: None,
            frame_due: false,
            coalesce: true,
            held_move: None,
            carried: None,
            over: None,
            last_press: None,
            clicks: 1,
            held: Vec::new(),
            captured: None,
            modifiers: ModifiersState::empty(),
            touchpad: Touchpad::default(),
            firing: None,
            touched: false,
        }
    }
}

impl Input {
    /// Cmd on macOS, Ctrl elsewhere.
    pub fn shortcut(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.modifiers.meta_key()
        } else {
            self.modifiers.control_key()
        }
    }
}

pub enum Dragging {
    /// A scrollbar, `grab` being where inside the thumb it was taken.
    Thumb { id: NodeId, axis: Axis, grab: f32 },
    /// A frame with `on_drag`.
    Frame { id: NodeId, start: Vec2, last: Vec2 },
    /// Text being selected, `word` being what a double click started on.
    Select { id: NodeId, word: (usize, usize) },
    /// The content of what has `drag_scroll`, innermost first. It is a click until it has `moved`.
    Scroll {
        targets: Vec<(NodeId, bool)>,
        start: Vec2,
        last: Vec2,
        moved: bool,
    },
}

/// What `fire` delivers to a node.
enum Event {
    Click,
    Hover,
    Leave,
    Focus,
    Blur,
    Drag(Drag),
    Move(Pointer),
}

impl RenderTree {
    /// The topmost node under the cursor that has what `interest` asks for.
    pub fn top(&self, cursor: Vec2, interest: Interest) -> Option<NodeId> {
        self.top_where(cursor, |element| element.listens(interest))
    }

    /// A higher layer wins, and on a tie the later one, which is drawn on top.
    pub fn top_where(&self, cursor: Vec2, wanted: impl Fn(&Element) -> bool) -> Option<NodeId> {
        let mut best: Option<&Target> = None;
        for target in self.scene.candidates(cursor) {
            if best.is_some_and(|best| target.layer < best.layer) {
                continue;
            }
            // the point first, which needs no node, so what is far away costs little
            if !self.scene.hit(target, cursor) {
                continue;
            }
            // removed nodes are skipped
            let Some(node) = self.nodes.get(target.id) else {
                continue;
            };
            let element = &node.element;
            let blocks = element.blocks_input() || element.blocks_under();
            if element.visible() && (wanted(element) || blocks) {
                best = Some(target);
            }
        }

        // a blocker that does not want it hides what is behind
        best.map(|target| target.id)
            .filter(|&id| wanted(&self.nodes.node(id).element))
    }

    /// The targets under the cursor, topmost first like `top_where`: the highest layer, and in one
    /// layer what was painted last.
    fn under(&self, cursor: Vec2) -> impl Iterator<Item = (&Target, &Element)> {
        let hits = self.scene.candidates(cursor).rev();
        let mut hits: Vec<_> = hits
            .filter(|target| self.scene.hit(target, cursor))
            .filter_map(|target| {
                let element = &self.nodes.get(target.id)?.element;
                element.visible().then_some((target, element))
            })
            .collect();
        // stable, so the order within a layer stays
        hits.sort_by_key(|(target, _)| Reverse(target.layer));
        hits.into_iter()
    }

    /// `under`, down to the first element that blocks input.
    fn reachable(&self, cursor: Vec2) -> impl Iterator<Item = (&Target, &Element)> {
        let mut blocked = false;
        self.under(cursor).take_while(move |(_, element)| {
            let was = blocked;
            blocked |= element.blocks_input();
            !was
        })
    }

    /// The scrollbar under the cursor, with `slack` extra pixels to each side. What takes input
    /// in a layer above the bar covers it.
    fn thumb_at(&self, cursor: Vec2, slack: f32) -> Option<(NodeId, Axis)> {
        let highest = self
            .reachable(cursor)
            .map(|(target, _)| target.layer)
            .max()?;
        self.reachable(cursor).find_map(|(target, element)| {
            if self.scene.bar_layer(target) < highest {
                return None;
            }
            let local = self.scene.transforms[target.transform as usize].invert(cursor);
            let under = |axis: Axis| {
                element.geometry().thumb(axis).is_some_and(|thumb| {
                    // only across the bar
                    let slack = axis.join(0.0, slack);
                    Area::new(thumb.pos - slack, thumb.size + slack * 2.0).contains(local)
                })
            };
            [Axis::Vertical, Axis::Horizontal]
                .into_iter()
                .find(|&axis| under(axis))
                .map(|axis| (target.id, axis))
        })
    }

    /// Runs one of the handlers every element has. It is taken out while it runs, so it can use
    /// the tree, and put back unless it was replaced.
    pub fn invoke<H, R>(
        &mut self,
        id: NodeId,
        slot: fn(&mut InputHandlers) -> &mut Option<H>,
        run: impl FnOnce(&mut Ui, &mut H) -> R,
    ) -> Option<R> {
        let mut handler = slot(self.nodes.get_mut(id)?.element.input_mut()?).take()?;
        let result = run(&mut self.ui(), &mut handler);
        if let Some(input) = self
            .nodes
            .get_mut(id)
            .and_then(|node| node.element.input_mut())
        {
            slot(input).get_or_insert(handler);
        }
        Some(result)
    }

    /// Returns true if a handler ran.
    fn fire(&mut self, id: NodeId, event: Event) -> bool {
        match self.nodes.get(id).map(|node| &node.element) {
            Some(Element::Frame(_)) => self.fire_as::<Frame>(id, event),
            Some(Element::Text(_)) => self.fire_as::<RawText>(id, event),
            _ => false,
        }
    }

    fn fire_as<E: Styled>(&mut self, id: NodeId, event: Event) -> bool {
        match event {
            Event::Click => self.fire_on::<E, _>(id, |h| &mut h.click, |ui, f, own| f(ui, own)),
            Event::Hover => self.fire_on::<E, _>(id, |h| &mut h.hover, |ui, f, own| f(ui, own)),
            Event::Leave => self.fire_on::<E, _>(id, |h| &mut h.leave, |ui, f, own| f(ui, own)),
            Event::Focus => self.fire_on::<E, _>(id, |h| &mut h.focus, |ui, f, own| f(ui, own)),
            Event::Blur => self.fire_on::<E, _>(id, |h| &mut h.blur, |ui, f, own| f(ui, own)),
            Event::Drag(drag) => {
                self.fire_on::<E, _>(id, |h| &mut h.drag, |ui, f, own| f(ui, own, &drag))
            }
            Event::Move(pointer) => {
                self.fire_on::<E, _>(id, |h| &mut h.movement, |ui, f, own| f(ui, own, &pointer))
            }
        }
    }

    /// The handler gets copies of the node's style and geometry, which are written back unless it
    /// edited its own node through the `Ui`: that edit is kept instead.
    fn fire_on<E: Styled, H>(
        &mut self,
        id: NodeId,
        slot: fn(&mut Handlers<E::Style>) -> &mut Option<H>,
        run: impl FnOnce(&mut Ui, &mut H, (StyleMut<'_, E::Style>, GeometryMut<'_>)),
    ) -> bool {
        let Some(element) = self
            .nodes
            .get_mut(id)
            .and_then(|node| E::of(&mut node.element))
        else {
            return false;
        };
        let (style, geometry, handlers) = element.parts();
        let Some(mut handler) = handlers.and_then(|h| slot(h).take()) else {
            return false;
        };
        let (mut style, mut geometry) = (*style, *geometry);
        // nested fires save and restore the outer handler's state
        let outer = (
            self.input.firing.replace(id),
            std::mem::take(&mut self.input.touched),
        );

        let changed = Cell::new(Change::None);
        let own = (
            Tracked::new(&mut style, &changed, E::STYLE),
            Tracked::new(&mut geometry, &changed, Change::Layout),
        );
        run(&mut self.ui(), &mut handler, own);

        let touched = self.input.touched;
        (self.input.firing, self.input.touched) = outer;
        if let Some(element) = self
            .nodes
            .get_mut(id)
            .and_then(|node| E::of(&mut node.element))
        {
            let (own_style, own_geometry, handlers) = element.parts();
            if changed.get() != Change::None && !touched {
                *own_style = style;
                *own_geometry = geometry;
            }
            if let Some(handlers) = handlers {
                slot(handlers).get_or_insert(handler);
            }
        }

        match changed.get() {
            Change::None => {}
            Change::Paint => self.nodes.repaint(id),
            Change::Layout => self.nodes.relayout(id),
        }
        true
    }
}
