use std::sync::Arc;

use crate::{
    elements::{Geometry, GlobalElement, Handler},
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
}

impl Label {
    pub fn new(text: String, width: Size, height: Size, font_size: f32, color: Color) -> Self {
        Self {
            text: Arc::new(text),
            geometry: Geometry::new(width, height),
            style: Style { color, font_size },
            visible: true,
            on_click: None,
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

    pub fn set_on_click<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_click = Some(Box::new(f));
    }
}

impl GlobalElement for Label {
    type Output = TextItem;

    fn paint(&self, out: &mut Vec<Self::Output>) {
        if self.visible {
            out.push(self.to_item());
        }
    }

    fn visible(&self) -> bool {
        self.visible
    }

    fn get_size_pos(&self) -> (Vec2, Vec2) {
        (self.geometry.size, self.geometry.pos)
    }
}
