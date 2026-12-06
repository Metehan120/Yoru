use std::sync::Arc;

use crate::{
    elements::{Geometry, Handler},
    gpu::TextItem,
    ui::Ui,
    utils::{Color, Size, Vec2},
};

#[derive(Clone, Copy)]
pub struct Style {
    pub color: Color,
    pub font_size: f32,
}

pub struct Label {
    pub text: Arc<String>,
    pub visible: bool,
    pub style: Style,
    pub geometry: Geometry,
    pub(crate) on_click: Option<Handler<Style>>,
    pub(crate) on_hover: Option<Handler<Style>>,
    pub(crate) on_leave: Option<Handler<Style>>,
}

impl Label {
    pub fn new(text: String, width: Size, height: Size, font_size: f32, color: Color) -> Self {
        Self {
            text: Arc::new(text),
            geometry: Geometry::new(width, height),
            style: Style { color, font_size },
            visible: true,
            on_leave: None,
            on_click: None,
            on_hover: None,
        }
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn at(mut self, offset: Vec2) -> Self {
        self.geometry.offset = offset;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.style.color = color;
        self
    }

    pub const fn current_layer(&self) -> u16 {
        self.geometry.layer
    }

    pub fn set_on_hover<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_hover = Some(Box::new(f));
    }

    pub fn set_on_leave<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_leave = Some(Box::new(f));
    }

    pub fn set_on_click<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_click = Some(Box::new(f));
    }

    pub fn to_item(&self) -> TextItem {
        TextItem {
            text: self.text.clone(),
            font_size: self.style.font_size,
            size: self.geometry.size.get(),
            pos: self.geometry.pos.get(),
            color: self.style.color.get_color(),
            clip: [0.0; 4],
        }
    }
}
