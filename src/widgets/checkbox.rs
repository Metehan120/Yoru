use std::{cell::Cell, rc::Rc};

use crate::{
    Ui,
    elements::{NodeId, frame::Frame, text::Label},
    utils::{Color, Size, Vec2},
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
    pub gap: f32,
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
            gap: 10.0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct CheckboxHandle {
    pub root: NodeId,
}

impl From<CheckboxHandle> for NodeId {
    fn from(handle: CheckboxHandle) -> NodeId {
        handle.root
    }
}

impl CheckboxHandle {
    pub fn rebuild(&self, ui: &mut Ui, widget: Checkbox) {
        ui.replace_frame(self.root, widget.frame());
        ui.clear_children(self.root);
        widget.populate(ui, self.root);
    }
}

pub struct Checkbox {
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

    fn populate(self, ui: &mut Ui, row: NodeId) {
        let Checkbox {
            label,
            checked,
            style,
            mut on_change,
            ..
        } = self;

        let paint = move |checked: bool| {
            if checked {
                (style.checked, style.checked_edge)
            } else {
                (style.empty, style.edge)
            }
        };

        let line = style.font_size * 1.6;
        let row_h = style.box_size.max(line);

        let mut ids = None;
        ui.child_of(row, |ui| {
            let (color, edge) = paint(checked);
            let outer = ui.frame(
                Frame::new(Size::Px(style.box_size), Size::Px(style.box_size), color)
                    .radius(style.radius)
                    .border(style.edge_width, edge)
                    .at(Vec2::new(0.0, (row_h - style.box_size) / 2.0)),
            );
            let mark = ui.frame(
                Frame::new(
                    Size::Px(style.mark_size),
                    Size::Px(style.mark_size),
                    style.mark,
                )
                .radius(style.mark_radius)
                .at(Vec2::new(
                    (style.box_size - style.mark_size) / 2.0,
                    (row_h - style.mark_size) / 2.0,
                ))
                .visible(checked),
            );
            ui.text_label(
                Label::new(
                    label,
                    Size::Fill,
                    Size::Px(line),
                    style.font_size,
                    style.text,
                )
                .at(Vec2::new(style.box_size + style.gap, (row_h - line) / 2.0)),
            );
            ids = Some((outer, mark));
        });
        let (outer, mark) = ids.unwrap();

        let state = Rc::new(Cell::new(checked));
        if let Some(frame) = ui.frame_mut(row) {
            frame.set_on_click(move |ui, _| {
                let on = !state.get();
                state.set(on);
                let (color, edge) = paint(on);
                if let Some(f) = ui.frame_mut(outer) {
                    f.style.color = color;
                    f.style.border_color = edge;
                }
                if let Some(f) = ui.frame_mut(mark) {
                    f.visible = on;
                }
                if let Some(f) = on_change.as_mut() {
                    f(ui, on);
                }
            });
        }
    }

    pub fn build(self, ui: &mut Ui) -> CheckboxHandle {
        let root = ui.frame(self.frame());
        self.populate(ui, root);
        CheckboxHandle { root }
    }
}
