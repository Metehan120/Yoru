use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::{
    Ui,
    elements::{NodeId, frame::Frame, text},
    utils::{Color, Cursor, Font, Size, TextAlign, Vec2},
};

#[derive(Clone, Copy)]
pub struct CheckboxStyle {
    pub empty: Color,
    pub edge: Color,
    pub checked: Color,
    pub checked_edge: Color,
    pub mark: Color,
    pub text: Color,
    pub box_size: f32,
    pub radius: u32,
    pub edge_width: f32,
    pub mark_size: f32,
    pub mark_radius: u32,
    pub font_size: f32,
    pub font: Font,
    pub gap: f32,
    pub align: TextAlign,
}

impl Default for CheckboxStyle {
    fn default() -> Self {
        Self {
            empty: Color::hex(0x22242C),
            edge: Color::hex(0x3A3D49),
            checked: Color::hex(0x7C5CFF),
            checked_edge: Color::hex(0x7C5CFF),
            mark: Color::hex(0xFFFFFF),
            text: Color::hex(0xFFFFFF),
            box_size: 20.0,
            radius: 5,
            edge_width: 2.0,
            mark_size: 10.0,
            mark_radius: 2,
            font_size: 15.0,
            font: Font::Default,
            gap: 10.0,
            align: TextAlign::Left,
        }
    }
}

type Change = Rc<RefCell<Option<Box<dyn FnMut(&mut Ui, bool)>>>>;

#[derive(Clone)]
pub struct CheckboxHandle {
    pub root: NodeId,
    outer: NodeId,
    mark: NodeId,
    label: NodeId,
    checked: Rc<Cell<bool>>,
    style: Rc<Cell<CheckboxStyle>>,
    on_change: Change,
}

impl From<CheckboxHandle> for NodeId {
    fn from(handle: CheckboxHandle) -> NodeId {
        handle.root
    }
}

impl CheckboxHandle {
    pub fn is_checked(&self) -> bool {
        self.checked.get()
    }

    pub fn set_checked(&self, ui: &mut Ui, checked: bool) {
        self.checked.set(checked);
        self.apply(ui);
    }

    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        if let Some(l) = ui.text_mut(self.label) {
            l.text = text.to_string().into();
        }
    }

    pub fn set_style(&self, ui: &mut Ui, style: CheckboxStyle) {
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
        let checked = self.checked.get();
        let line = style.font_size * 1.6;
        let row_h = style.box_size.max(line);
        let (color, edge) = if checked {
            (style.checked, style.checked_edge)
        } else {
            (style.empty, style.edge)
        };

        if let Some(f) = ui.frame_mut(self.root) {
            f.geometry.height = Size::Px(row_h);
        }
        if let Some(f) = ui.frame_mut(self.outer) {
            f.style.color = color;
            f.style.border_color = edge;
            f.style.border = style.edge_width;
            f.style.radius = (style.radius as f32).into();
            f.geometry.width = Size::Px(style.box_size);
            f.geometry.height = Size::Px(style.box_size);
            f.geometry.offset = Vec2::new(0.0, (row_h - style.box_size) / 2.0);
        }
        if let Some(f) = ui.frame_mut(self.mark) {
            f.visible = checked;
            f.style.color = style.mark;
            f.style.radius = (style.mark_radius as f32).into();
            f.geometry.width = Size::Px(style.mark_size);
            f.geometry.height = Size::Px(style.mark_size);
            f.geometry.offset = Vec2::new(
                (style.box_size - style.mark_size) / 2.0,
                (row_h - style.mark_size) / 2.0,
            );
        }
        if let Some(l) = ui.text_mut(self.label) {
            l.style.color = style.text;
            l.style.font_size = style.font_size;
            l.style.font = style.font;
            l.align = style.align;
            l.geometry.height = Size::Px(line);
            l.geometry.offset = Vec2::new(style.box_size + style.gap, (row_h - line) / 2.0);
        }
    }
}

pub struct Checkbox {
    cursor: Cursor,
    label: String,
    width: f32,
    checked: bool,
    at: Vec2,
    visible: bool,
    style: CheckboxStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, bool)>>,
}

impl Checkbox {
    pub fn new(label: &str, width: f32) -> Self {
        Self {
            label: label.to_string(),
            width,
            checked: false,
            at: Vec2::ZERO,
            cursor: Cursor::Click,
            visible: true,
            style: CheckboxStyle::default(),
            on_change: None,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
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

    pub fn style(mut self, style: CheckboxStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_change<F: FnMut(&mut Ui, bool) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        let row_h = self.style.box_size.max(self.style.font_size * 1.6);
        Frame::new(
            Size::Px(self.width),
            Size::Px(row_h),
            Color::rgba(0, 0, 0, 0),
        )
        .visible(self.visible)
        .at(self.at)
    }

    pub fn build(self, ui: &mut Ui) -> CheckboxHandle {
        let root = ui.frame(self.frame());
        ui.change_cursor(root, self.cursor);
        let Checkbox {
            label,
            checked,
            style,
            on_change,
            ..
        } = self;

        let (mut outer, mut mark, mut text) = (root, root, root);
        ui.child_of(root, |ui| {
            outer = ui.frame(Frame::new(Size::Px(0.0), Size::Px(0.0), style.empty));
            mark = ui.frame(Frame::new(Size::Px(0.0), Size::Px(0.0), style.mark));
            text = ui.text(text::Text::new(
                label,
                Size::Fill,
                Size::Px(0.0),
                style.font_size,
                style.text,
            ));
        });

        let handle = CheckboxHandle {
            root,
            outer,
            mark,
            label: text,
            checked: Rc::new(Cell::new(checked)),
            style: Rc::new(Cell::new(style)),
            on_change: Rc::new(RefCell::new(on_change)),
        };
        handle.apply(ui);

        let inner = handle.clone();
        if let Some(frame) = ui.frame_mut(root) {
            frame.set_on_click(move |ui, _| {
                inner.set_checked(ui, !inner.checked.get());
                let callback = inner.on_change.borrow_mut().take();
                if let Some(mut f) = callback {
                    f(ui, inner.checked.get());
                    inner.on_change.borrow_mut().get_or_insert(f);
                }
            });
        }
        handle
    }
}
