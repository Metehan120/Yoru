use crate::{
    Ui,
    raw_elements::{NodeId, frame::Frame},
    utils::{Color, Size, Vec2},
};

#[derive(Clone, Copy)]
pub struct ProgressBarStyle {
    pub track: Color,
    pub fill: Color,
    pub fill_gradient: Option<Color>,
    pub height: f32,
    pub radius: Option<u32>,
}

impl Default for ProgressBarStyle {
    fn default() -> Self {
        Self {
            track: Color::hex(0x23262F),
            fill: Color::hex(0x7C5CFF),
            fill_gradient: None,
            height: 8.0,
            radius: None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ProgressHandle {
    pub bar: NodeId,
    fill: NodeId,
    width: f32,
}

impl ProgressHandle {
    pub fn set(&self, ui: &mut Ui, value: f32) {
        if let Some(f) = ui.frame_mut(self.fill) {
            f.geometry.width = Size::Px(value.clamp(0.0, 1.0) * self.width);
        }
    }
}

pub struct ProgressBar {
    width: f32,
    value: f32,
    at: Vec2,
    visible: bool,
    style: ProgressBarStyle,
}

impl ProgressBar {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            value: 0.0,
            at: Vec2::ZERO,
            visible: true,
            style: ProgressBarStyle::default(),
        }
    }

    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(0.0, 1.0);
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

    pub fn style(mut self, style: ProgressBarStyle) -> Self {
        self.style = style;
        self
    }

    pub fn build(self, ui: &mut Ui) -> ProgressHandle {
        let ProgressBar {
            width,
            value,
            at,
            visible,
            style,
        } = self;

        let rounded = |frame: Frame| match style.radius {
            Some(radius) => frame.radius(radius),
            None => frame.circle(),
        };

        let bar = ui.frame(rounded(
            Frame::new(Size::Px(width), Size::Px(style.height), style.track)
                .visible(visible)
                .at(at),
        ));

        let mut fill = None;
        ui.child_of(bar, |ui| {
            let mut frame = Frame::new(Size::Px(value * width), Size::Px(style.height), style.fill);
            if let Some(to) = style.fill_gradient {
                frame = frame.gradient(to, 90.0);
            }
            fill = Some(ui.frame(rounded(frame)));
        });

        ProgressHandle {
            bar,
            fill: fill.expect("child_of runs its closure"),
            width,
        }
    }
}
