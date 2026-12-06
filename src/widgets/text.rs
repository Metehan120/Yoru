use crate::{
    Ui,
    elements::{NodeId, text::Label},
    utils::{Color, Size, Vec2},
};

pub struct Text {
    text: String,
    font_size: f32,
    color: Color,
    width: Size,
    height: Option<Size>,
    center: bool,
    at: Vec2,
    visible: bool,
    on_click: Option<Box<dyn FnMut(&mut Ui)>>,
}

impl Text {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            font_size: 15.0,
            color: Color::hex(0xFFFFFF),
            width: Size::Fill,
            height: None,
            center: false,
            at: Vec2::ZERO,
            visible: true,
            on_click: None,
        }
    }

    pub fn font_size(mut self, font_size: f32) -> Self {
        self.font_size = font_size;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub fn width(mut self, width: Size) -> Self {
        self.width = width;
        self
    }

    pub fn height(mut self, height: Size) -> Self {
        self.height = Some(height);
        self
    }

    pub fn centered(mut self, center: bool) -> Self {
        self.center = center;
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

    pub fn on_click<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> NodeId {
        let height = self.height.unwrap_or(Size::Px(self.font_size * 1.6));
        let mut label = Label::new(self.text, self.width, height, self.font_size, self.color)
            .centered(self.center)
            .visible(self.visible)
            .at(self.at);
        if let Some(mut f) = self.on_click {
            label.set_on_click(move |ui, _| f(ui));
        }
        ui.text_label(label)
    }
}
