use std::{cell::Cell, path::PathBuf};

use winit::event::MouseButton;

use crate::{
    elements::{
        frame::Frame,
        layout::{GridLayout, HorizontalLayout, VerticalLayout},
        on_draw::OnDraw,
        text::Label,
    },
    ui::Ui,
    utils::{Cursor, Size, Vec2},
};

pub mod frame;
pub mod layout;
pub mod on_draw;
pub mod text;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId {
    pub(crate) index: u32,
    pub(crate) generation: u32,
}

pub(crate) const BAR_W: f32 = 6.0;
pub(crate) const BAR_MARGIN: f32 = 2.0;

#[derive(Clone, Copy)]
pub struct Geometry {
    pub width: Size,
    pub height: Size,
    pub offset: Vec2,
    pub pos: Vec2,
    pub size: Vec2,
    pub layer: u16,

    pub(crate) clip: bool,
    pub(crate) scrollable: bool,
    pub(crate) scroll_bar: bool,
    pub(crate) scroll: f32,
    pub(crate) content: f32,
}

impl Geometry {
    pub const fn new(width: Size, height: Size) -> Self {
        Self {
            width,
            height,
            offset: Vec2::ZERO,
            pos: Vec2::ZERO,
            size: Vec2::ZERO,
            layer: 0,

            clip: false,
            scrollable: false,
            scroll_bar: true,
            scroll: 0.0,
            content: 0.0,
        }
    }

    pub fn contains(&self, [x, y]: [f32; 2]) -> bool {
        x >= self.pos.x()
            && x < self.pos.x() + self.size.x()
            && y >= self.pos.y()
            && y < self.pos.y() + self.size.y()
    }

    pub fn thumb(&self) -> Option<[f32; 4]> {
        let track = self.size.y() - 2.0 * BAR_MARGIN;
        if !self.scrollable
            || !self.scroll_bar
            || track <= 0.0
            || self.content <= self.size.y() + 0.5
        {
            return None;
        }
        let h = (track * self.size.y() / self.content).clamp(24.0_f32.min(track), track);
        let t = (self.scroll / (self.content - self.size.y())).clamp(0.0, 1.0);
        Some([
            self.pos.x() + self.size.x() - BAR_W - BAR_MARGIN,
            self.pos.y() + BAR_MARGIN + t * (track - h),
            BAR_W,
            h,
        ])
    }
}

pub(crate) struct Node {
    pub element: Element,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub want: Cell<Option<(f32, f32)>>,
    pub dirty: Cell<bool>,
    pub child_dirty: Cell<bool>,
}

impl Node {
    pub fn is_dirty(&self) -> bool {
        self.dirty.get() || self.child_dirty.get()
    }

    pub fn clean(&self) {
        self.dirty.set(false);
        self.child_dirty.set(false);
    }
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
            want: Cell::new(None),
            dirty: Cell::new(true),
            child_dirty: Cell::new(false),
        }
    }
}

pub type Handler<S> = Box<dyn FnMut(&mut Ui, (&mut S, &mut Geometry))>;
pub type MoveHandler<S> = Box<dyn FnMut(&mut Ui, (&mut S, &mut Geometry), &Pointer)>;
pub type DragHandler<S> = Box<dyn FnMut(&mut Ui, (&mut S, &mut Geometry), &Drag)>;
pub type UpdateHandler = Box<dyn FnMut(&mut Ui, NodeId)>;
pub type TextHandler = Box<dyn FnMut(&mut Ui, &TextEvent)>;
/// Gets the wheel amount (positive scrolls down). Returns false to pass the wheel on to what is behind.
pub type WheelHandler = Box<dyn FnMut(&mut Ui, f32) -> bool>;
pub type KeyHandler = Box<dyn FnMut(&mut Ui, NodeId, &crate::input::KeyEvent)>;

pub type MouseHandler = Box<dyn FnMut(&mut Ui, NodeId, &MouseEvent)>;

/// What the mouse did, see `MouseEvent`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MouseKind {
    Press(MouseButton),
    Release(MouseButton),
    Move,
    /// In pixels, positive is right and down.
    Wheel {
        dx: f32,
        dy: f32,
    },
}

/// Raw mouse input for `set_on_mouse`. It is delivered alongside click, drag and the other
/// handlers and takes nothing away from them. After a press, the same node gets the moves and
/// releases until every button is up, even outside of it.
#[derive(Clone, Copy, Debug)]
pub struct MouseEvent {
    pub kind: MouseKind,
    /// In window coordinates.
    pub cursor: Vec2,
    /// Relative to the node's top left corner.
    pub local: Vec2,
    pub size: Vec2,
}

/// Files dragged from outside onto the window, for `Ui::on_file_drop`. Several files send one
/// `Hover` or `Drop` each, and a single `Cancel` when they leave without being dropped.
#[derive(Clone, Debug)]
pub enum FileDrop {
    Hover(PathBuf),
    Drop(PathBuf),
    Cancel,
}

/// Text that did not come from a key press, sent by an input method (IME). `Preedit` is the text
/// still being composed (empty when composing stops), `Commit` is the finished text.
#[derive(Clone, Debug)]
pub enum TextEvent {
    Preedit(String),
    Commit(String),
}

#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub cursor: Vec2,
    pub local: Vec2,
    pub size: Vec2,
}

impl Pointer {
    pub fn normalized(&self) -> Vec2 {
        Vec2::new(
            if self.size.x() > 0.0 {
                self.local.x() / self.size.x()
            } else {
                0.0
            },
            if self.size.y() > 0.0 {
                self.local.y() / self.size.y()
            } else {
                0.0
            },
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DragPhase {
    Start,
    Move,
    End,
}

#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub phase: DragPhase,
    pub cursor: Vec2,
    pub delta: Vec2,
    pub total: Vec2,
}

#[derive(Clone, Copy)]
pub(crate) enum Hit {
    Drag,
    Click,
    Hover,
    Focus,
    Select,
    Mouse,
}

pub(crate) enum Element {
    Frame(Frame),
    Vertical(VerticalLayout),
    Horizontal(HorizontalLayout),
    Label(Label),
    OnDraw(OnDraw),
    Grid(GridLayout),
}

impl Element {
    pub fn geometry(&self) -> &Geometry {
        match self {
            Self::Frame(e) => &e.geometry,
            Self::Label(e) => &e.geometry,
            Self::Vertical(e) => &e.geometry,
            Self::Horizontal(e) => &e.geometry,
            Self::OnDraw(e) => &e.geometry,
            Self::Grid(e) => &e.geometry,
        }
    }

    pub fn geometry_mut(&mut self) -> &mut Geometry {
        match self {
            Self::Frame(e) => &mut e.geometry,
            Self::Label(e) => &mut e.geometry,
            Self::Vertical(e) => &mut e.geometry,
            Self::Horizontal(e) => &mut e.geometry,
            Self::OnDraw(e) => &mut e.geometry,
            Self::Grid(e) => &mut e.geometry,
        }
    }

    pub fn visible(&self) -> bool {
        match self {
            Self::Frame(rect) => rect.visible,
            Self::Label(lab) => lab.visible,
            Self::Vertical(e) => e.visible,
            Self::Horizontal(e) => e.visible,
            Self::Grid(e) => e.visible,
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

    pub(crate) fn draggable(&self) -> bool {
        match self {
            Element::Frame(f) => f.on_drag.is_some(),
            _ => false,
        }
    }

    pub(crate) fn hoverable(&self) -> bool {
        match self {
            Element::Frame(f) => {
                f.on_hover.is_some() || f.on_leave.is_some() || f.on_move.is_some()
            }
            Element::Label(l) => {
                l.on_hover.is_some() || l.on_leave.is_some() || l.on_move.is_some()
            }
            _ => false,
        }
    }

    pub(crate) fn focusable(&self) -> bool {
        match self {
            Element::Frame(f) => f.on_key.is_some(),
            Element::Label(l) => l.on_key.is_some(),
            _ => false,
        }
    }

    pub(crate) fn on_update_mut(&mut self) -> Option<&mut Option<UpdateHandler>> {
        match self {
            Element::Frame(f) => Some(&mut f.on_update),
            _ => None,
        }
    }

    pub(crate) fn escape(&self) -> Option<bool> {
        match self {
            Element::Frame(f) => Some(f.escape),
            Element::Label(l) => Some(l.escape),
            _ => None,
        }
    }

    pub(crate) fn on_text_mut(&mut self) -> Option<&mut Option<TextHandler>> {
        match self {
            Element::Frame(f) => Some(&mut f.on_text),
            _ => None,
        }
    }

    pub(crate) fn on_key_mut(&mut self) -> Option<&mut Option<KeyHandler>> {
        match self {
            Element::Frame(f) => Some(&mut f.on_key),
            Element::Label(l) => Some(&mut l.on_key),
            _ => None,
        }
    }

    pub(crate) fn selectable(&self) -> bool {
        matches!(self, Element::Label(l) if l.selectable)
    }

    pub(crate) fn wheel(&self) -> bool {
        match self {
            Element::Frame(f) => f.on_wheel.is_some(),
            _ => false,
        }
    }

    pub(crate) fn on_wheel_mut(&mut self) -> Option<&mut Option<WheelHandler>> {
        match self {
            Element::Frame(f) => Some(&mut f.on_wheel),
            _ => None,
        }
    }

    /// The cursor shown over the element: its own, or the I-beam for selectable text. The I-beam
    /// only applies on the text itself, which `cursor_at` checks.
    pub(crate) fn cursor(&self) -> Option<Cursor> {
        match self {
            Element::Frame(f) => f.cursor,
            Element::Label(l) => l.cursor.or(l.selectable.then_some(Cursor::Select)),
            _ => None,
        }
    }

    pub(crate) fn mouse(&self) -> bool {
        match self {
            Element::Frame(f) => f.on_mouse.is_some(),
            Element::Label(l) => l.on_mouse.is_some(),
            _ => false,
        }
    }

    pub(crate) fn on_mouse_mut(&mut self) -> Option<&mut Option<MouseHandler>> {
        match self {
            Element::Frame(f) => Some(&mut f.on_mouse),
            Element::Label(l) => Some(&mut l.on_mouse),
            _ => None,
        }
    }

    pub(crate) fn interactive(&self) -> bool {
        self.clickable()
            || self.draggable()
            || self.hoverable()
            || self.focusable()
            || self.wheel()
            || self.selectable()
            || self.mouse()
            || self.cursor().is_some()
    }

    pub(crate) fn wants(&self, kind: Hit) -> bool {
        match kind {
            Hit::Drag => self.draggable(),
            Hit::Click => self.clickable(),
            Hit::Hover => self.hoverable(),
            Hit::Focus => self.focusable(),
            Hit::Select => self.selectable(),
            Hit::Mouse => self.mouse(),
        }
    }
}
