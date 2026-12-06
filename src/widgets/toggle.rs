use std::{cell::Cell, rc::Rc};

use crate::{
    Ui,
    elements::{NodeId, frame::Frame},
    utils::{Color, Size, Vec2},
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

#[derive(Clone, Copy)]
pub struct ToggleHandle {
    pub root: NodeId,
}

impl From<ToggleHandle> for NodeId {
    fn from(handle: ToggleHandle) -> NodeId {
        handle.root
    }
}

impl ToggleHandle {
    pub fn rebuild(&self, ui: &mut Ui, widget: Toggle) {
        ui.replace_frame(self.root, widget.frame());
        ui.clear_children(self.root);
        widget.populate(ui, self.root);
    }
}

pub struct Toggle {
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
        self.populate(ui, root);
        ToggleHandle { root }
    }

    fn populate(self, ui: &mut Ui, track: NodeId) {
        let Toggle {
            on,
            style,
            mut on_change,
            ..
        } = self;

        let inset = (style.height - style.knob_size) / 2.0;
        let knob_x = move |on: bool| {
            if on {
                style.width - inset - style.knob_size
            } else {
                inset
            }
        };
        let paint = move |on: bool| if on { style.on } else { style.off };

        let mut knob = None;
        ui.child_of(track, |ui| {
            let mut frame = Frame::new(
                Size::Px(style.knob_size),
                Size::Px(style.knob_size),
                style.knob,
            )
            .at(Vec2::new(knob_x(on), inset));
            frame = match style.knob_radius {
                Some(radius) => frame.radius(radius),
                None => frame.circle(),
            };
            knob = Some(ui.frame(frame));
        });
        let knob = knob.unwrap();

        let state = Rc::new(Cell::new(on));
        if let Some(frame) = ui.frame_mut(track) {
            frame.set_on_click(move |ui, (s, _)| {
                let on = !state.get();
                state.set(on);
                s.color = paint(on);
                if let Some(k) = ui.frame_mut(knob) {
                    k.geometry.offset = Vec2::new(knob_x(on), inset);
                }
                if let Some(f) = on_change.as_mut() {
                    f(ui, on);
                }
            });
        }
    }
}
