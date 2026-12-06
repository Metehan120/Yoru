use crate::{
    elements::{
        Element, Node, NodeId,
        frame::Frame,
        layout::{GridLayout, HorizontalLayout, VerticalLayout},
        on_draw::OnDraw,
        text::Label,
    },
    renderer::render_tree::RenderTree,
    utils::SizePos,
};

pub struct Ui<'a> {
    pub(crate) tree: &'a mut RenderTree,
    pub(crate) parent: Option<NodeId>,
}

impl Ui<'_> {
    pub fn frame(&mut self, frame: Frame) -> NodeId {
        self.add(Element::Frame(frame))
    }

    pub fn text_label(&mut self, label: Label) -> NodeId {
        self.add(Element::Label(label))
    }

    fn add(&mut self, mut element: Element) -> NodeId {
        if let Some(p) = self.parent {
            let parent = &self.tree.node(p).element;
            let bump = matches!(parent, Element::Frame(_)) as u16;
            let base = parent.geometry().layer.saturating_add(bump);

            let g = element.geometry_mut();
            g.layer = g.layer.saturating_add(base);
        }
        let node = Node::new_element(element, self.parent, None);
        self.tree.insert(node, true)
    }

    pub fn child_of(&mut self, id: NodeId, f: impl FnOnce(&mut Ui)) {
        f(&mut Ui {
            tree: &mut *self.tree,
            parent: Some(id),
        });
    }

    pub fn parent_size_pos(&self) -> Option<SizePos> {
        let parent = self.tree.node(self.parent?);
        let geometry = parent.element.geometry();
        Some(SizePos {
            size: geometry.size,
            pos: geometry.pos,
        })
    }

    pub fn text_width(&mut self, text: &str, font_size: f32) -> Option<f32> {
        Some(self.tree.gpu.as_mut()?.measure_text(text, font_size))
    }

    pub fn vertical(&mut self, layout: VerticalLayout, f: impl FnOnce(&mut Ui)) -> NodeId {
        let id = self.add(Element::Vertical(layout));
        self.child_of(id, f);
        id
    }

    pub fn horizontal(&mut self, layout: HorizontalLayout, f: impl FnOnce(&mut Ui)) -> NodeId {
        let id = self.add(Element::Horizontal(layout));
        self.child_of(id, f);
        id
    }

    pub fn grid(&mut self, layout: GridLayout, f: impl FnOnce(&mut Ui)) -> NodeId {
        let id = self.add(Element::Grid(layout));
        self.child_of(id, f);
        id
    }

    pub fn frame_mut(&mut self, id: NodeId) -> Option<&mut Frame> {
        match &mut self.tree.node_mut_for_ui(id)?.element {
            Element::Frame(f) => Some(f),
            _ => None,
        }
    }

    pub fn text_mut(&mut self, id: NodeId) -> Option<&mut Label> {
        match &mut self.tree.node_mut_for_ui(id)?.element {
            Element::Label(f) => Some(f),
            _ => None,
        }
    }

    pub fn vertical_mut(&mut self, id: NodeId) -> Option<&mut VerticalLayout> {
        match &mut self.tree.node_mut_for_ui(id)?.element {
            Element::Vertical(f) => Some(f),
            _ => None,
        }
    }

    pub fn horizontal_mut(&mut self, id: NodeId) -> Option<&mut HorizontalLayout> {
        match &mut self.tree.node_mut_for_ui(id)?.element {
            Element::Horizontal(f) => Some(f),
            _ => None,
        }
    }

    pub fn grid_mut(&mut self, id: NodeId) -> Option<&mut GridLayout> {
        match &mut self.tree.node_mut_for_ui(id)?.element {
            Element::Grid(f) => Some(f),
            _ => None,
        }
    }

    pub fn add_on_draw(&mut self, f: OnDraw) -> NodeId {
        self.tree.insert_on_draw(f)
    }

    pub fn remove_on_draw(&mut self, id: NodeId) {
        self.tree.remove_on_draw(id);
    }

    pub fn remove_element(&mut self, id: NodeId) -> bool {
        self.tree.remove_element(id)
    }
}
