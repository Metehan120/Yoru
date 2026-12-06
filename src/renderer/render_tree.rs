use std::sync::Arc;

use hashlink::LinkedHashMap;
use winit::window::Window;

use crate::{
    elements::{Element, Geometry, Node, NodeId, on_draw::OnDraw},
    gpu::Gpu,
    ui::Ui,
};

fn inside(g: &Geometry, [x, y]: [f32; 2]) -> bool {
    x >= g.pos.x() && x < g.pos.x() + g.size.x() && y >= g.pos.y() && y < g.pos.y() + g.size.y()
}

#[derive(Clone, Copy)]
enum Event {
    Click,
    Hover,
    Leave,
}

pub struct RenderTree {
    pub hovered: Option<NodeId>,
    pub dynamic_tree: LinkedHashMap<NodeId, Node>,
    pub draw_list: Vec<(NodeId, OnDraw)>,
    pub roots: Vec<NodeId>,
    pub window: [u32; 2],
    pub next: u64,
    pub gpu: Option<Gpu>,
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
        }
    }

    pub fn run(&mut self, window: Arc<Window>) {
        self.gpu = Some(Gpu::new(window.clone()));
        let size = window.inner_size();
        self.window = [size.width, size.height];
    }

    pub fn insert(&mut self, node: Node, dynamic: bool) -> NodeId {
        let id = NodeId {
            id: self.next,
            dynamic,
        };
        self.next += 1;

        let parent: Option<NodeId> = node.parent;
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
        hover: bool,
    ) {
        let node = self.node(id);
        if !node.element.visible() {
            return;
        }
        let g = node.element.geometry();
        if g.scrollable && !inside(g, cursor) {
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

    fn top(&self, cursor: [f32; 2], hover: bool) -> Option<NodeId> {
        let mut best = None;
        for &r in &self.roots {
            self.hit(r, cursor, 0, &mut best, hover);
        }
        best.map(|(_, id)| id)
    }

    pub fn click(&mut self, cursor: [f32; 2]) -> bool {
        let Some(id) = self.top(cursor, false) else {
            return false;
        };
        self.fire(id, Event::Click)
    }

    pub fn hover(&mut self, cursor: [f32; 2]) -> bool {
        let target = self.top(cursor, true);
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
            ($variant:ident, $field:ident) => {{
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
                    (&mut style, &mut geometry),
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
            (_, Event::Click) => fire!(Label, on_click),
            (_, Event::Hover) => fire!(Label, on_hover),
            (_, Event::Leave) => fire!(Label, on_leave),
        }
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
