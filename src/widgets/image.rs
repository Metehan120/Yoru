use std::sync::Arc;

use crate::{
    Ui,
    elements::{NodeId, frame::Frame},
    utils::{Color, Size, Vec2},
};

pub struct Image {
    frame: Frame,
}

impl Image {
    pub fn new(rgba: Arc<Vec<u8>>, width: u32, height: u32) -> Self {
        let (w, h) = (width as f32, height as f32);
        Self {
            frame: Frame::new(Size::Px(w), Size::Px(h), Color::rgba(0, 0, 0, 0))
                .texture(rgba, Vec2::new(w, h)),
        }
    }

    pub fn size(mut self, width: Size, height: Size) -> Self {
        self.frame.geometry.width = width;
        self.frame.geometry.height = height;
        self
    }

    frame_methods!();
    rounded_methods!();

    pub fn build(self, ui: &mut Ui) -> NodeId {
        ui.frame(self.frame)
    }
}
