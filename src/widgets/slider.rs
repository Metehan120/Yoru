use crate::{
    Ui,
    elements::{NodeId, frame::Frame},
    utils::{Color, Size, Vec2},
};

#[derive(Clone, Copy)]
pub struct SliderStyle {
    pub track: Color,
    pub fill: Color,
    pub knob: Color,
    pub track_height: f32,
    pub track_radius: u32,
    pub knob_size: f32,
    pub knob_radius: Option<u32>,
    pub knob_border_width: f32,
    pub knob_border_color: Color,
}

impl Default for SliderStyle {
    fn default() -> Self {
        Self {
            track: Color::hex(0x23262F),
            fill: Color::hex(0x7C5CFF),
            knob: Color::hex(0xFFFFFF),
            track_height: 6.0,
            track_radius: 3,
            knob_size: 20.0,
            knob_radius: None,
            knob_border_width: 0.0,
            knob_border_color: Color::hex(0xFFFFFF),
        }
    }
}

#[derive(Clone, Copy)]
pub struct SliderHandle {
    pub root: NodeId,
}

impl From<SliderHandle> for NodeId {
    fn from(handle: SliderHandle) -> NodeId {
        handle.root
    }
}

impl SliderHandle {
    pub fn rebuild(&self, ui: &mut Ui, widget: Slider) {
        ui.replace_frame(self.root, widget.frame());
        ui.clear_children(self.root);
        widget.populate(ui, self.root);
    }
}

pub struct Slider {
    width: f32,
    value: f32,
    at: Vec2,
    visible: bool,
    style: SliderStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, f32)>>,
}

impl Slider {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            value: 0.0,
            at: Vec2::ZERO,
            visible: true,
            style: SliderStyle::default(),
            on_change: None,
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

    pub fn style(mut self, style: SliderStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_change<F: FnMut(&mut Ui, f32) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        let knob = self.style.knob_size;
        let height = knob.max(self.style.track_height);
        Frame::new(
            Size::Px(self.width + knob),
            Size::Px(height),
            Color::rgba(0, 0, 0, 0),
        )
        .visible(self.visible)
        .at(self.at)
    }

    fn populate(self, ui: &mut Ui, area: NodeId) {
        let Slider {
            width,
            value,
            style,
            mut on_change,
            ..
        } = self;

        let knob = style.knob_size;
        let height = knob.max(style.track_height);

        let mut ids = None;
        ui.child_of(area, |ui| {
            let at = Vec2::new(knob / 2.0, (height - style.track_height) / 2.0);
            ui.frame(
                Frame::new(Size::Px(width), Size::Px(style.track_height), style.track)
                    .radius(style.track_radius)
                    .at(at),
            );
            let fill = ui.frame(
                Frame::new(Size::Px(0.0), Size::Px(style.track_height), style.fill)
                    .radius(style.track_radius)
                    .at(at),
            );
            let mut thumb = Frame::new(Size::Px(knob), Size::Px(knob), style.knob)
                .border(style.knob_border_width, style.knob_border_color);
            thumb = match style.knob_radius {
                Some(radius) => thumb.radius(radius),
                None => thumb.circle(),
            };
            let thumb = ui.frame(thumb);
            ids = Some((fill, thumb));
        });
        let (fill, thumb) = ids.unwrap();

        let apply = move |ui: &mut Ui, t: f32| {
            if let Some(f) = ui.frame_mut(fill) {
                f.geometry.width = Size::Px(t * width);
            }
            if let Some(k) = ui.frame_mut(thumb) {
                k.geometry.offset = Vec2::new(t * width, (height - knob) / 2.0);
            }
        };
        apply(ui, value);

        if let Some(frame) = ui.frame_mut(area) {
            frame.set_on_drag(move |ui, (_, geometry), drag| {
                let t = ((drag.cursor.x() - geometry.pos.x() - knob / 2.0) / width).clamp(0.0, 1.0);
                apply(ui, t);
                if let Some(f) = on_change.as_mut() {
                    f(ui, t);
                }
            });
        }
    }

    pub fn build(self, ui: &mut Ui) -> SliderHandle {
        let root = ui.frame(self.frame());
        self.populate(ui, root);
        SliderHandle { root }
    }
}
