use crate::{
    elements::{
        frame::Frame,
        layout::{HorizontalLayout, VerticalLayout},
        on_draw::OnDraw,
        text::Label,
    },
    ui::Ui,
    utils::{Size, Vec2},
};

pub mod frame;
pub mod layout;
pub mod on_draw;
pub mod text;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId {
    pub id: u64,
    pub dynamic: bool,
}

#[derive(Clone, Copy)]
pub struct Geometry {
    pub width: Size,
    pub height: Size,
    pub offset: Vec2,
    pub pos: Vec2,
    pub size: Vec2,
    pub layer: u16,

    pub scrollable: bool,
    pub scroll: f32,
    pub content: f32,
}

impl Geometry {
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            width,
            height,
            offset: Vec2::ZERO,
            pos: Vec2::ZERO,
            size: Vec2::ZERO,
            layer: 0,

            scrollable: false,
            scroll: 0.0,
            content: 0.0,
        }
    }
}

pub(crate) struct Node {
    pub element: Element,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
}

impl Node {
    pub fn new_element(
        element: Element,
        parent: Option<NodeId>,
        children: Option<Vec<NodeId>>,
    ) -> Self {
        let children = children.unwrap_or_else(|| Vec::new());

        Self {
            element,
            parent,
            children,
        }
    }
}

pub type Handler<S> = Box<dyn FnMut(&mut Ui, (&mut S, &mut Geometry))>;

pub(crate) enum Element {
    Frame(Frame),
    Vertical(VerticalLayout),
    Horizontal(HorizontalLayout),
    Label(Label),
    OnDraw(OnDraw),
}

impl Element {
    pub fn geometry(&self) -> &Geometry {
        match self {
            Self::Frame(e) => &e.geometry,
            Self::Label(e) => &e.geometry,
            Self::Vertical(e) => &e.geometry,
            Self::Horizontal(e) => &e.geometry,
            Self::OnDraw(e) => &e.geometry,
        }
    }

    pub fn geometry_mut(&mut self) -> &mut Geometry {
        match self {
            Self::Frame(e) => &mut e.geometry,
            Self::Label(e) => &mut e.geometry,
            Self::Vertical(e) => &mut e.geometry,
            Self::Horizontal(e) => &mut e.geometry,
            Self::OnDraw(e) => &mut e.geometry,
        }
    }

    pub fn visible(&self) -> bool {
        match self {
            Self::Frame(rect) => rect.visible,
            Self::Label(lab) => lab.visible,
            Self::Vertical(e) => e.visible,
            Self::Horizontal(e) => e.visible,
            Self::OnDraw(_) => false,
        }
    }

    pub(crate) fn clickable(&self) -> bool {
        match self {
            Element::Frame(f) => f.on_click.is_some(),
            Element::Label(l) => l.on_click.is_some(),
            _ => false,
        }
    }

    pub(crate) fn hoverable(&self) -> bool {
        match self {
            Element::Frame(f) => f.on_hover.is_some() || f.on_leave.is_some(),
            Element::Label(l) => l.on_hover.is_some() || l.on_leave.is_some(),
            _ => false,
        }
    }

    /// `hover` picks which kind of element can be hit: hoverable or clickable.
    pub(crate) fn contains(&self, [x, y]: [f32; 2], hover: bool) -> bool {
        if !(if hover {
            self.hoverable()
        } else {
            self.clickable()
        }) {
            return false;
        }

        let g = self.geometry();
        x >= g.pos.x() && x < g.pos.x() + g.size.x() && y >= g.pos.y() && y < g.pos.y() + g.size.y()
    }
}
