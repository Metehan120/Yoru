use std::sync::Arc;

use crate::{
    elements::{Geometry, Handler, KeyHandler, MoveHandler, NodeId, Pointer},
    gpu::TextItem,
    ui::Ui,
    utils::{Color, Size, TextAlign, Vec2},
};

#[derive(Clone, Copy)]
pub struct Style {
    pub color: Color,
    pub font_size: f32,
}

pub struct Label {
    pub text: Arc<String>,
    pub visible: bool,
    pub align: TextAlign,
    pub style: Style,
    pub geometry: Geometry,
    pub(crate) on_click: Option<Handler<Style>>,
    pub(crate) on_hover: Option<Handler<Style>>,
    pub(crate) on_move: Option<MoveHandler<Style>>,
    pub(crate) on_leave: Option<Handler<Style>>,
    pub(crate) on_focus: Option<Handler<Style>>,
    pub(crate) on_blur: Option<Handler<Style>>,
    pub(crate) on_key: Option<KeyHandler>,
    pub(crate) escape: bool,
}

impl Label {
    pub fn new(text: String, width: Size, height: Size, font_size: f32, color: Color) -> Self {
        Self {
            text: Arc::new(text),
            geometry: Geometry::new(width, height),
            style: Style { color, font_size },
            visible: true,
            align: TextAlign::Left,
            on_leave: None,
            on_click: None,
            on_move: None,
            on_focus: None,
            on_blur: None,
            on_hover: None,
            on_key: None,
            escape: true,
        }
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn centered(mut self, center: bool) -> Self {
        self.align = if center {
            TextAlign::Center
        } else {
            TextAlign::Left
        };
        self
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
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

    pub fn set_on_move<F: FnMut(&mut Ui, (&mut Style, &mut Geometry), &Pointer) + 'static>(
        &mut self,
        f: F,
    ) {
        self.on_move = Some(Box::new(f));
    }

    pub fn set_on_leave<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_leave = Some(Box::new(f));
    }

    pub fn set_on_click<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_click = Some(Box::new(f));
    }

    pub fn stay_focused_on_escape(mut self, focus: bool) -> Self {
        self.escape = !focus;
        self
    }

    pub fn set_on_key<F: FnMut(&mut Ui, NodeId, &crate::input::KeyEvent) + 'static>(
        &mut self,
        f: F,
    ) {
        self.on_key = Some(Box::new(f));
    }

    pub fn set_on_focus<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_focus = Some(Box::new(f));
    }

    pub fn set_on_blur<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_blur = Some(Box::new(f));
    }

    pub fn to_item(&self) -> TextItem {
        TextItem {
            text: self.text.clone(),
            font_size: self.style.font_size,
            size: self.geometry.size.get(),
            pos: self.geometry.pos.get(),
            color: self.style.color.get_color(),
            clip: [0.0; 4],
            align: self.align,
        }
    }
}
