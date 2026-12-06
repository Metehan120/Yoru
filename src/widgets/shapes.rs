use crate::{
    Ui,
    elements::{
        NodeId,
        frame::{Direction, Frame},
    },
    utils::{Color, Size},
};

pub struct Rect {
    frame: Frame,
}

impl Rect {
    pub fn new(width: Size, height: Size, color: Color) -> Self {
        Self {
            frame: Frame::new(width, height, color),
        }
    }

    frame_methods!();
    rounded_methods!();

    pub fn build(self, ui: &mut Ui) -> NodeId {
        ui.frame(self.frame)
    }
}

pub struct Circle {
    frame: Frame,
}

impl Circle {
    pub fn new(diameter: f32, color: Color) -> Self {
        Self {
            frame: Frame::new(Size::Px(diameter), Size::Px(diameter), color).circle(),
        }
    }

    frame_methods!();

    pub fn build(self, ui: &mut Ui) -> NodeId {
        ui.frame(self.frame)
    }
}

pub struct Triangle {
    frame: Frame,
}

impl Triangle {
    pub fn new(width: Size, height: Size, direction: Direction, color: Color) -> Self {
        Self {
            frame: Frame::new(width, height, color).triangle(direction),
        }
    }

    frame_methods!();

    pub fn build(self, ui: &mut Ui) -> NodeId {
        ui.frame(self.frame)
    }
}
