use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::{
    Ui,
    elements::{
        NodeId,
        frame::{Frame, Shape},
    },
    utils::{Color, Cursor, Size, Vec2},
};

#[derive(Clone, Copy)]
pub struct ToggleStyle {
    pub off: Color,
    pub on: Color,
    pub knob: Color,
    pub width: f32,
    pub height: f32,
    pub knob_size: f32,
    pub radius: Option<u32>,
    pub knob_radius: Option<u32>,
}

impl Default for ToggleStyle {
    fn default() -> Self {
        Self {
            off: Color::hex(0x3A3D49),
            on: Color::hex(0x7C5CFF),
            knob: Color::hex(0xFFFFFF),
            width: 44.0,
            height: 24.0,
            knob_size: 18.0,
            radius: None,
            knob_radius: None,
        }
    }
}

type Change = Rc<RefCell<Option<Box<dyn FnMut(&mut Ui, bool)>>>>;

#[derive(Clone)]
pub struct ToggleHandle {
    pub root: NodeId,
    knob: NodeId,
    on: Rc<Cell<bool>>,
    style: Rc<Cell<ToggleStyle>>,
    on_change: Change,
}

impl From<ToggleHandle> for NodeId {
    fn from(handle: ToggleHandle) -> NodeId {
        handle.root
    }
}

impl ToggleHandle {
    pub fn is_on(&self) -> bool {
        self.on.get()
    }

    pub fn set_on(&self, ui: &mut Ui, on: bool) {
        self.on.set(on);
        self.apply(ui);
    }

    pub fn set_style(&self, ui: &mut Ui, style: ToggleStyle) {
        self.style.set(style);
        self.apply(ui);
    }

    pub fn set_at(&self, ui: &mut Ui, offset: Vec2) {
        if let Some(f) = ui.frame_mut(self.root) {
            f.geometry.offset = offset;
        }
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        ui.change_cursor(self.root, cursor);
    }

    pub fn set_visible(&self, ui: &mut Ui, visible: bool) {
        if let Some(f) = ui.frame_mut(self.root) {
            f.visible = visible;
        }
    }

    pub fn set_on_change<F: FnMut(&mut Ui, bool) + 'static>(&self, f: F) {
        *self.on_change.borrow_mut() = Some(Box::new(f));
    }

    fn apply(&self, ui: &mut Ui) {
        let style = self.style.get();
        let on = self.on.get();
        let inset = (style.height - style.knob_size) / 2.0;

        if let Some(f) = ui.frame_mut(self.root) {
            f.style.color = if on { style.on } else { style.off };
            f.geometry.width = Size::Px(style.width);
            f.geometry.height = Size::Px(style.height);
            f.style.shape = pill(style.radius);
            f.style.radius = (style.radius.unwrap_or(0) as f32).into();
        }
        if let Some(k) = ui.frame_mut(self.knob) {
            k.style.color = style.knob;
            k.geometry.width = Size::Px(style.knob_size);
            k.geometry.height = Size::Px(style.knob_size);
            k.style.shape = pill(style.knob_radius);
            k.style.radius = (style.knob_radius.unwrap_or(0) as f32).into();
            let x = if on {
                style.width - inset - style.knob_size
            } else {
                inset
            };
            k.geometry.offset = Vec2::new(x, inset);
        }
    }
}

pub struct Toggle {
    cursor: Cursor,
    on: bool,
    at: Vec2,
    visible: bool,
    style: ToggleStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, bool)>>,
}

impl Toggle {
    pub fn new() -> Self {
        Self {
            on: false,
            at: Vec2::ZERO,
            cursor: Cursor::Click,
            visible: true,
            style: ToggleStyle::default(),
            on_change: None,
        }
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn at(mut self, offset: Vec2) -> Self {
        self.at = offset;
        self
    }

    pub fn change_cursor(mut self, cursor: Cursor) -> Self {
        self.cursor = cursor;
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn style(mut self, style: ToggleStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_change<F: FnMut(&mut Ui, bool) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        let paint = if self.on {
            self.style.on
        } else {
            self.style.off
        };
        let track = Frame::new(
            Size::Px(self.style.width),
            Size::Px(self.style.height),
            paint,
        )
        .visible(self.visible)
        .at(self.at);
        match self.style.radius {
            Some(radius) => track.radius(radius),
            None => track.circle(),
        }
    }

    pub fn build(self, ui: &mut Ui) -> ToggleHandle {
        let root = ui.frame(self.frame());
        ui.change_cursor(root, self.cursor);
        let Toggle {
            on,
            style,
            on_change,
            ..
        } = self;

        let mut knob = root;
        ui.child_of(root, |ui| {
            knob = ui.frame(Frame::new(Size::Px(0.0), Size::Px(0.0), style.knob));
        });

        let handle = ToggleHandle {
            root,
            knob,
            on: Rc::new(Cell::new(on)),
            style: Rc::new(Cell::new(style)),
            on_change: Rc::new(RefCell::new(on_change)),
        };
        handle.apply(ui);

        let inner = handle.clone();
        if let Some(frame) = ui.frame_mut(root) {
            frame.set_on_click(move |ui, _| {
                inner.set_on(ui, !inner.on.get());
                let callback = inner.on_change.borrow_mut().take();
                if let Some(mut f) = callback {
                    f(ui, inner.on.get());
                    inner.on_change.borrow_mut().get_or_insert(f);
                }
            });
        }
        handle
    }
}

fn pill(radius: Option<u32>) -> Shape {
    if radius.is_none() {
        Shape::Circle
    } else {
        Shape::Rect
    }
}
