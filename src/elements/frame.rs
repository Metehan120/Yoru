use std::sync::Arc;

use crate::{
    elements::{Geometry, GlobalElement, Handler},
    gpu::{ImageId, RectElementProperties},
    ui::Ui,
    utils::{Color, Size, Vec2},
};

pub struct Texture {
    pub texture: Arc<Vec<u8>>,
    pub size: Vec2,
    pub id: Option<ImageId>,
}

impl Texture {
    pub fn new(rgba: Arc<Vec<u8>>, width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 || rgba.len() != width as usize * height as usize * 4 {
            return None;
        }

        Some(Self {
            texture: rgba,
            size: Vec2::new(width as f32, height as f32),
            id: None,
        })
    }
}

#[derive(Clone, Copy)]
pub struct Style {
    pub color: Color,
    pub radius: f32,
}

pub struct Frame {
    pub visible: bool,
    pub dirty: bool,
    pub geometry: Geometry,
    pub style: Style,
    pub texture: Option<Texture>,
    pub(crate) on_click: Option<Handler<Style>>,
}

impl Frame {
    pub fn new(width: Size, height: Size, color: Color) -> Self {
        Self {
            visible: true,
            on_click: None,
            dirty: false,
            texture: None,
            geometry: Geometry::new(width, height),
            style: Style { color, radius: 0.0 },
        }
    }

    pub fn at(mut self, offset: Vec2) -> Self {
        self.geometry.offset = offset;
        self
    }

    pub fn radius(mut self, radius: u32) -> Self {
        self.style.radius = radius as f32;
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn texture(mut self, rgba: Arc<Vec<u8>>, size: Vec2) -> Self {
        self.texture = Texture::new(rgba, size.x() as u32, size.y() as u32);
        self
    }

    pub fn set_on_click<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_click = Some(Box::new(f));
    }

    pub fn scrollable(mut self) -> Self {
        self.geometry.scrollable = true;
        self
    }

    pub(crate) fn to_rect(&self) -> RectElementProperties {
        RectElementProperties {
            pos: self.geometry.pos,
            size: self.geometry.size,
            color: self.style.color,
            radius: self.style.radius,
            clip: [0.0; 4],
        }
    }
}

impl GlobalElement for Frame {
    type Output = RectElementProperties;

    fn paint(&self, out: &mut Vec<Self::Output>) {
        if self.visible {
            out.push(self.to_rect());
        }
    }

    fn visible(&self) -> bool {
        self.visible
    }

    fn dirty(&self) -> bool {
        self.dirty
    }

    fn get_size_pos(&self) -> (Vec2, Vec2) {
        (self.geometry.size, self.geometry.pos)
    }
}
