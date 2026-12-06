use std::sync::Arc;

use hashlink::LinkedHashMap;
use winit::{
    keyboard::{Key, NamedKey},
    window::Window,
};

use crate::{
    elements::{
        BAR_MARGIN, Drag, DragPhase, Element, Geometry, Hit, Node, NodeId, on_draw::OnDraw,
    },
    gpu::Gpu,
    gpu_config::WgpuConfig,
    ui::Ui,
    utils::Vec2,
};

fn inside(g: &Geometry, [x, y]: [f32; 2]) -> bool {
    x >= g.pos.x() && x < g.pos.x() + g.size.x() && y >= g.pos.y() && y < g.pos.y() + g.size.y()
}

enum Event {
    Click,
    Hover,
    Leave,
    Focus,
    Blur,
    Drag(Drag),
}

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
}

pub struct RenderTree {
    pub hovered: Option<NodeId>,
    pub dynamic_tree: LinkedHashMap<NodeId, Node>,
    pub draw_list: Vec<(NodeId, OnDraw)>,
    pub roots: Vec<NodeId>,
    pub window: [u32; 2],
    pub next: u64,
    pub gpu: Option<Gpu>,
    pub focused: Option<NodeId>,
    pub dragging: Option<Dragging>,
    pub again: bool,
    /// scrollbar thumbs, drawn in a layer above everything else
    pub thumbs: Vec<crate::gpu::FrameElementProperties>,
}

impl RenderTree {
    pub fn new() -> Self {
        Self {
            dynamic_tree: LinkedHashMap::new(),
            draw_list: Vec::new(),
            hovered: None,
            roots: Vec::new(),
            window: [0, 0],
            next: 0,
            gpu: None,
            focused: None,
            dragging: None,
            again: false,
            thumbs: Vec::new(),
        }
    }

    pub fn run(&mut self, window: Arc<Window>, wgpu_config: &WgpuConfig) {
        self.gpu = Some(Gpu::new(window.clone(), wgpu_config));
        let size = window.inner_size();
        self.window = [size.width, size.height];
    }

    pub fn insert(&mut self, node: Node, dynamic: bool) -> NodeId {
        let id = NodeId {
            id: self.next,
            dynamic,
        };
        self.next += 1;

        let parent = node.parent;
        self.dynamic_tree.insert(id, node);
        self.link(id, parent);

        id
    }

    pub fn insert_on_draw(&mut self, element: OnDraw) -> NodeId {
        let id = NodeId {
            id: self.next,
            dynamic: true,
        };
        self.next += 1;
        self.dynamic_tree.insert(
            id,
            Node::new_element(Element::OnDraw(element.clone()), None, None),
        );
        self.draw_list.push((id, element));
        id
    }

    pub fn remove_on_draw(&mut self, id: NodeId) {
        self.draw_list.retain(|(hook, _)| *hook != id);
    }

    pub fn run_on_draw(&mut self) {
        for (id, hook) in self.draw_list.clone() {
            (&mut *hook.f.borrow_mut())(
                &mut Ui {
                    tree: &mut *self,
                    parent: None,
                },
                id,
            );
        }
    }

    pub fn node_mut_for_ui(&mut self, id: NodeId) -> Option<&mut Node> {
        self.dynamic_tree.get_mut(&id)
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        self.dynamic_tree.get_mut(&id).expect("unknown NodeId")
    }

    pub fn node(&self, id: NodeId) -> &Node {
        self.dynamic_tree.get(&id).expect("unknown NodeId")
    }

    fn link(&mut self, id: NodeId, parent: Option<NodeId>) {
        match parent {
            Some(p) => self.node_mut(p).children.push(id),
            None => self.roots.push(id),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let Some(gpu) = &mut self.gpu else {
            return;
        };

        self.window = [width, height];
        gpu.resize(width, height);
    }

    fn hit(
        &self,
        id: NodeId,
        cursor: [f32; 2],
        parent_layer: u16,
        best: &mut Option<(u16, NodeId)>,
        hover: Hit,
    ) {
        let node = self.node(id);
        if !node.element.visible() {
            return;
        }
        let geometry = node.element.geometry();
        if geometry.scrollable && !inside(geometry, cursor) {
            return;
        }
        let layer = parent_layer.max(node.element.geometry().layer);
        if node.element.contains(cursor, hover) && best.is_none_or(|(top, _)| layer >= top) {
            *best = Some((layer, id));
        }
        for &c in &node.children {
            self.hit(c, cursor, layer, best, hover);
        }
    }

    fn top(&self, cursor: [f32; 2], hover: Hit) -> Option<NodeId> {
        let mut best = None;
        for &r in &self.roots {
            self.hit(r, cursor, 0, &mut best, hover);
        }
        best.map(|(_, id)| id)
    }

    pub fn click(&mut self, cursor: [f32; 2]) -> bool {
        let target = self.top(cursor, Hit::Focus);
        let focus_changed = self.set_focus(target);

        let Some(id) = self.top(cursor, Hit::Click) else {
            return focus_changed;
        };
        self.fire(id, Event::Click) || focus_changed
    }

    pub fn key(&mut self, event: &crate::input::KeyEvent) -> bool {
        let Some(id) = self.focused else { return false };

        let element = self.dynamic_tree.get_mut(&id).map(|n| &mut n.element);

        let escape = match element {
            Some(Element::Frame(e)) => e.escape,
            Some(Element::Label(e)) => e.escape,
            _ => {
                self.focused = None;
                return false;
            }
        };

        if event.logical_key == Key::Named(NamedKey::Escape) && escape {
            self.set_focus(None);
            return true;
        }

        let handler = match element {
            Some(Element::Frame(e)) => e.on_key.take(),
            Some(Element::Label(e)) => e.on_key.take(),
            _ => {
                self.focused = None;
                None
            }
        };
        let Some(mut f) = handler else { return false };

        f(
            &mut Ui {
                tree: &mut *self,
                parent: None,
            },
            id,
            event,
        );

        match self.dynamic_tree.get_mut(&id).map(|n| &mut n.element) {
            Some(Element::Frame(e)) => {
                e.on_key.get_or_insert(f);
            }
            Some(Element::Label(e)) => {
                e.on_key.get_or_insert(f);
            }
            _ => {}
        }
        true
    }

    fn find_thumb(&self, id: NodeId, cursor: [f32; 2]) -> Option<NodeId> {
        let node = self.node(id);
        if !node.element.visible() {
            return None;
        }
        let g = node.element.geometry();
        if g.scrollable && !inside(g, cursor) {
            return None;
        }
        node.children
            .iter()
            .rev()
            .find_map(|&c| self.find_thumb(c, cursor))
            .or_else(|| {
                let [x, y, w, h] = g.thumb()?;
                let hit = cursor[0] >= x - 4.0
                    && cursor[0] < x + w + 4.0
                    && cursor[1] >= y
                    && cursor[1] < y + h;
                hit.then_some(id)
            })
    }

    pub fn press(&mut self, cursor: [f32; 2]) -> bool {
        let found = self
            .roots
            .iter()
            .rev()
            .find_map(|&r| self.find_thumb(r, cursor));
        if let Some(id) = found {
            let thumb_y = self
                .node(id)
                .element
                .geometry()
                .thumb()
                .map_or(0.0, |t| t[1]);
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
        changed |= self.click(cursor);
        changed
    }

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

    pub fn drag(&mut self, cursor: [f32; 2]) -> bool {
        match self.dragging {
            None => false,
            Some(Dragging::Thumb { id, grab }) => {
                let Some(node) = self.dynamic_tree.get_mut(&id) else {
                    self.dragging = None; // removed since
                    return false;
                };
                let g = node.element.geometry_mut();
                let Some([_, _, _, h]) = g.thumb() else {
                    return false;
                };

                let free = (g.size.y() - 2.0 * BAR_MARGIN - h).max(1.0);
                let t = ((cursor[1] - grab - g.pos.y() - BAR_MARGIN) / free).clamp(0.0, 1.0);
                let new = t * (g.content - g.size.y()).max(0.0);
                let changed = new != g.scroll;
                g.scroll = new;
                changed
            }
            Some(Dragging::Frame { id, start, last }) => {
                if !self.dynamic_tree.contains_key(&id) {
                    self.dragging = None;
                    return false;
                }
                let delta = [cursor[0] - last[0], cursor[1] - last[1]];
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

    pub fn release(&mut self) -> bool {
        match self.dragging.take() {
            Some(Dragging::Frame { id, start, last }) => {
                let total = [last[0] - start[0], last[1] - start[1]];
                self.drag_frame(id, DragPhase::End, last, [0.0; 2], total)
            }
            _ => false,
        }
    }

    pub fn hover(&mut self, cursor: [f32; 2]) -> bool {
        let target = self.top(cursor, Hit::Hover);
        if target == self.hovered {
            return false;
        }

        let old = std::mem::replace(&mut self.hovered, target);
        let mut changed = false;
        if let Some(id) = old {
            changed |= self.fire(id, Event::Leave);
        }
        if let Some(id) = target {
            changed |= self.fire(id, Event::Hover);
        }
        changed
    }

    fn fire(&mut self, id: NodeId, event: Event) -> bool {
        if !self.dynamic_tree.contains_key(&id) {
            return false; // removed since
        }

        macro_rules! fire {
            ($variant:ident, $field:ident $(, $arg:expr)?) => {{
                let Element::$variant(e) = &mut self.node_mut(id).element else {
                    return false;
                };
                let Some(mut f) = e.$field.take() else {
                    return false;
                };
                let (mut style, mut geometry) = (e.style, e.geometry);

                f(
                    &mut Ui {
                        tree: &mut *self,
                        parent: None,
                    },
                    (&mut style, &mut geometry)
                    $(, $arg)?
                );

                if let Some(node) = self.dynamic_tree.get_mut(&id) {
                    if let Element::$variant(e) = &mut node.element {
                        e.style = style;
                        e.geometry = geometry;
                        e.$field.get_or_insert(f);
                    }
                }
                true
            }};
        }

        let kind = match &self.node(id).element {
            Element::Frame(_) => 0,
            Element::Label(_) => 1,
            _ => return false,
        };
        match (kind, event) {
            (0, Event::Click) => fire!(Frame, on_click),
            (0, Event::Hover) => fire!(Frame, on_hover),
            (0, Event::Leave) => fire!(Frame, on_leave),
            (0, Event::Focus) => fire!(Frame, on_focus),
            (0, Event::Blur) => fire!(Frame, on_blur),
            (0, Event::Drag(d)) => fire!(Frame, on_drag, &d),
            (_, Event::Drag(_)) => false,
            (_, Event::Click) => fire!(Label, on_click),
            (_, Event::Hover) => fire!(Label, on_hover),
            (_, Event::Leave) => fire!(Label, on_leave),
            (_, Event::Focus) => fire!(Label, on_focus),
            (_, Event::Blur) => fire!(Label, on_blur),
        }
    }

    pub fn set_focus(&mut self, new: Option<NodeId>) -> bool {
        if new == self.focused {
            return false;
        }
        let old = std::mem::replace(&mut self.focused, new);

        let mut changed = true;
        if let Some(id) = old {
            changed |= self.fire(id, Event::Blur);
        }
        if let Some(id) = new {
            changed |= self.fire(id, Event::Focus);
        }
        changed
    }

    fn find_scroll(&self, id: NodeId, cursor: [f32; 2]) -> Option<NodeId> {
        let node = self.node(id);
        if !node.element.visible() {
            return None;
        }
        let g = node.element.geometry();
        if g.scrollable && !inside(g, cursor) {
            return None;
        }
        node.children
            .iter()
            .rev()
            .find_map(|&c| self.find_scroll(c, cursor))
            .or_else(|| {
                let g = node.element.geometry();
                (g.scrollable && inside(g, cursor)).then_some(id)
            })
    }

    pub fn scroll(&mut self, cursor: [f32; 2], dy: f32) -> bool {
        let Some(id) = self
            .roots
            .iter()
            .rev()
            .find_map(|&r| self.find_scroll(r, cursor))
        else {
            return false;
        };
        let g = self.node_mut(id).element.geometry_mut();
        let max = (g.content - g.size.y()).max(0.0);
        let new = (g.scroll + dy).clamp(0.0, max);
        let changed = new != g.scroll;
        g.scroll = new;
        changed
    }

    pub fn remove_element(&mut self, id: NodeId) -> bool {
        let Some(node) = self.dynamic_tree.remove(&id) else {
            return false;
        };

        match node.parent {
            Some(p) => {
                if let Some(parent) = self.dynamic_tree.get_mut(&p) {
                    parent.children.retain(|&c| c != id);
                }
            }
            None => self.roots.retain(|&r| r != id),
        }
        let mut stack = node.children;
        while let Some(c) = stack.pop() {
            if let Some(child) = self.dynamic_tree.remove(&c) {
                if self.hovered == Some(c) {
                    self.hovered = None;
                }
                stack.extend(child.children);
            }
        }
        if self.hovered == Some(id) {
            self.hovered = None;
        }
        true
    }
}
