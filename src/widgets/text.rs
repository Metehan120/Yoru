use crate::{
    Ui,
    elements::{MouseEvent, MouseHandler, NodeId, text::Label},
    utils::{Color, Cursor, Font, Size, TextAlign, Vec2},
};

pub struct Text {
    cursor: Option<Cursor>,
    text: String,
    font_size: f32,
    font: Font,
    color: Color,
    width: Size,
    height: Option<Size>,
    align: TextAlign,
    at: Vec2,
    visible: bool,
    selectable: bool,
    selection_color: Option<Color>,
    on_click: Option<Box<dyn FnMut(&mut Ui)>>,
    on_mouse: Option<MouseHandler>,
}

impl Text {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            font_size: 15.0,
            font: Font::Default,
            color: Color::hex(0xFFFFFF),
            width: Size::Fill,
            height: None,
            align: TextAlign::Left,
            at: Vec2::ZERO,
            cursor: None,
            visible: true,
            selectable: true,
            selection_color: None,
            on_click: None,
            on_mouse: None,
        }
    }

    pub fn font_size(mut self, font_size: f32) -> Self {
        self.font_size = font_size;
        self
    }

    pub fn font(mut self, font: Font) -> Self {
        self.font = font;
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
        self.at = offset;
        self
    }

    pub fn change_cursor(mut self, cursor: Cursor) -> Self {
        self.cursor = Some(cursor);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    pub fn selection_color(mut self, color: Color) -> Self {
        self.selection_color = Some(color);
        self
    }

    pub fn on_click<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    pub fn set_text(ui: &mut Ui, id: NodeId, text: &str) {
        if let Some(l) = ui.text_mut(id) {
            l.text = text.to_string().into();
            l.selection = None;
        }
    }

    pub fn on_mouse<F: FnMut(&mut Ui, NodeId, &MouseEvent) + 'static>(mut self, f: F) -> Self {
        self.on_mouse = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> NodeId {
        let height = self.height.unwrap_or(Size::Px(self.font_size * 1.6));
        let mut label = Label::new(self.text, self.width, height, self.font_size, self.color)
            .font(self.font)
            .align(self.align)
            .visible(self.visible)
            .selectable(self.selectable)
            .at(self.at);
        if let Some(color) = self.selection_color {
            label.selection_color = color;
        }
        if let Some(mut f) = self.on_click {
            label.set_on_click(move |ui, _| f(ui));
        }
        label.cursor = self.cursor;
        if let Some(f) = self.on_mouse {
            label.set_on_mouse(f);
        }
        ui.text_label(label)
    }
}
