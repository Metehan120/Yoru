use std::sync::Arc;

use crate::{
    Ui,
    raw_elements::{
        NodeId,
        frame::{Frame, Texture},
    },
    utils::{Color, Fit, Size, Vec2},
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

    pub fn fit(self, fit: Fit) -> Self {
        self.texture(|t| t.fit = fit)
    }

    pub fn source(self, x: f32, y: f32, width: f32, height: f32) -> Self {
        self.texture(|t| t.source = Some([x, y, width, height]))
    }

    pub fn tint(self, tint: Color) -> Self {
        self.texture(|t| t.tint = tint)
    }

    pub fn pixelated(self, pixelated: bool) -> Self {
        self.texture(|t| t.pixelated = pixelated)
    }

    fn texture(mut self, change: impl FnOnce(&mut Texture)) -> Self {
        if let Some(texture) = &mut self.frame.texture {
            change(texture);
        }
        self
    }

    frame_methods!();
    rounded_methods!();

    pub fn set_pixels(ui: &mut Ui, id: NodeId, rgba: Arc<Vec<u8>>, width: u32, height: u32) {
        if let Some(f) = ui.frame_mut(id) {
            let mut next = Texture::new(rgba, width, height).map(Box::new);
            if let (Some(next), Some(old)) = (&mut next, &f.texture) {
                next.fit = old.fit;
                next.source = old.source;
                next.tint = old.tint;
                next.pixelated = old.pixelated;
            }
            f.texture = next;
        }
    }

    pub fn build(self, ui: &mut Ui) -> NodeId {
        ui.frame(self.frame)
    }
}
