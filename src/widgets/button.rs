use crate::{
    Ui,
    elements::{NodeId, frame::Frame, text::Label},
    utils::{Color, Size, Vec2},
};

#[derive(Clone, Copy)]
pub struct ButtonStyle {
    pub background: Color,
    pub hover: Color,
    pub text: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    pub font_size: f32,
}

impl Default for ButtonStyle {
    fn default() -> Self {
        Self {
            background: Color::hex(0x7C5CFF),
            hover: Color::hex(0x9479FF),
            text: Color::hex(0xFFFFFF),
            border_color: Color::hex(0x7C5CFF),
            border_width: 0.0,
            radius: 8,
            font_size: 15.0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ButtonHandle {
    pub root: NodeId,
}

impl From<ButtonHandle> for NodeId {
    fn from(handle: ButtonHandle) -> NodeId {
        handle.root
    }
}

impl ButtonHandle {
    pub fn rebuild(&self, ui: &mut Ui, widget: Button) {
        ui.replace_frame(self.root, widget.frame());
        ui.clear_children(self.root);
        widget.populate(ui, self.root);
    }
}

pub struct Button {
    label: String,
    width: f32,
    height: f32,
    at: Vec2,
    visible: bool,
    style: ButtonStyle,
    on_click: Option<Box<dyn FnMut(&mut Ui)>>,
}

impl Button {
    pub fn new(label: &str, width: f32, height: f32) -> Self {
        Self {
            label: label.to_string(),
            width,
            height,
            at: Vec2::ZERO,
            visible: true,
            style: ButtonStyle::default(),
            on_click: None,
        }
    }

    pub fn at(mut self, offset: Vec2) -> Self {
        self.at = offset;
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_click<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        Frame::new(
            Size::Px(self.width),
            Size::Px(self.height),
            self.style.background,
        )
        .radius(self.style.radius)
        .border(self.style.border_width, self.style.border_color)
        .visible(self.visible)
        .at(self.at)
    }

    fn populate(self, ui: &mut Ui, root: NodeId) {
        let Button {
            label,
            height,
            style,
            mut on_click,
            ..
        } = self;

        let (background, hover) = (style.background, style.hover);
        if let Some(frame) = ui.frame_mut(root) {
            frame.set_on_hover(move |_, (s, _)| s.color = hover);
            frame.set_on_leave(move |_, (s, _)| s.color = background);
            frame.set_on_click(move |ui, _| {
                if let Some(f) = on_click.as_mut() {
                    f(ui);
                }
            });
        }

        let line = style.font_size * 1.6;
        ui.child_of(root, |ui| {
            ui.text_label(
                Label::new(
                    label,
                    Size::Fill,
                    Size::Px(line),
                    style.font_size,
                    style.text,
                )
                .centered(true)
                .at(Vec2::new(0.0, (height - line) / 2.0)),
            );
        });
    }

    pub fn build(self, ui: &mut Ui) -> ButtonHandle {
        let root = ui.frame(self.frame());
        self.populate(ui, root);
        ButtonHandle { root }
    }
}
