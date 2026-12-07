use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::{
    Ui,
    elements::{
        NodeId,
        frame::{Frame, Shape},
    },
    utils::{Color, Cursor, Size, Vec2},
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

type Change = Rc<RefCell<Option<Box<dyn FnMut(&mut Ui, f32)>>>>;

#[derive(Clone)]
pub struct SliderHandle {
    pub root: NodeId,
    track: NodeId,
    fill: NodeId,
    thumb: NodeId,
    value: Rc<Cell<f32>>,
    width: Rc<Cell<f32>>,
    style: Rc<Cell<SliderStyle>>,
    on_change: Change,
}

impl From<SliderHandle> for NodeId {
    fn from(handle: SliderHandle) -> NodeId {
        handle.root
    }
}

impl SliderHandle {
    pub fn value(&self) -> f32 {
        self.value.get()
    }

    pub fn set_value(&self, ui: &mut Ui, value: f32) {
        self.value.set(value.clamp(0.0, 1.0));
        self.apply(ui);
    }

    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        self.width.set(width);
        self.apply(ui);
    }

    pub fn set_style(&self, ui: &mut Ui, style: SliderStyle) {
        self.style.set(style);
        self.apply(ui);
    }

    pub fn set_at(&self, ui: &mut Ui, offset: Vec2) {
        if let Some(f) = ui.frame_mut(self.root) {
            f.geometry.offset = offset;
        }
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        ui.change_cursor(self.root, cursor);
    }

    pub fn set_visible(&self, ui: &mut Ui, visible: bool) {
        if let Some(f) = ui.frame_mut(self.root) {
            f.visible = visible;
        }
    }

    pub fn set_on_change<F: FnMut(&mut Ui, f32) + 'static>(&self, f: F) {
        *self.on_change.borrow_mut() = Some(Box::new(f));
    }

    fn apply(&self, ui: &mut Ui) {
        let style = self.style.get();
        let (width, t) = (self.width.get(), self.value.get());
        let knob = style.knob_size;
        let height = knob.max(style.track_height);
        let at = Vec2::new(knob / 2.0, (height - style.track_height) / 2.0);

        if let Some(f) = ui.frame_mut(self.root) {
            f.geometry.width = Size::Px(width + knob);
            f.geometry.height = Size::Px(height);
        }
        if let Some(f) = ui.frame_mut(self.track) {
            f.style.color = style.track;
            f.style.radius = (style.track_radius as f32).into();
            f.geometry.width = Size::Px(width);
            f.geometry.height = Size::Px(style.track_height);
            f.geometry.offset = at;
        }
        if let Some(f) = ui.frame_mut(self.fill) {
            f.style.color = style.fill;
            f.style.radius = (style.track_radius as f32).into();
            f.geometry.width = Size::Px(t * width);
            f.geometry.height = Size::Px(style.track_height);
            f.geometry.offset = at;
        }
        if let Some(k) = ui.frame_mut(self.thumb) {
            k.style.color = style.knob;
            k.style.border = style.knob_border_width;
            k.style.border_color = style.knob_border_color;
            k.style.shape = if style.knob_radius.is_none() {
                Shape::Circle
            } else {
                Shape::Rect
            };
            k.style.radius = (style.knob_radius.unwrap_or(0) as f32).into();
            k.geometry.width = Size::Px(knob);
            k.geometry.height = Size::Px(knob);
            k.geometry.offset = Vec2::new(t * width, (height - knob) / 2.0);
        }
    }
}

pub struct Slider {
    cursor: Cursor,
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
            cursor: Cursor::Click,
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

    pub fn change_cursor(mut self, cursor: Cursor) -> Self {
        self.cursor = cursor;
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

    pub fn build(self, ui: &mut Ui) -> SliderHandle {
        let root = ui.frame(self.frame());
        ui.change_cursor(root, self.cursor);
        let Slider {
            width,
            value,
            style,
            on_change,
            ..
        } = self;

        let (mut track, mut fill, mut thumb) = (root, root, root);
        ui.child_of(root, |ui| {
            track = ui.frame(Frame::new(Size::Px(0.0), Size::Px(0.0), style.track));
            fill = ui.frame(Frame::new(Size::Px(0.0), Size::Px(0.0), style.fill));
            thumb = ui.frame(Frame::new(Size::Px(0.0), Size::Px(0.0), style.knob));
        });

        let handle = SliderHandle {
            root,
            track,
            fill,
            thumb,
            value: Rc::new(Cell::new(value)),
            width: Rc::new(Cell::new(width)),
            style: Rc::new(Cell::new(style)),
            on_change: Rc::new(RefCell::new(on_change)),
        };
        handle.apply(ui);

        let inner = handle.clone();
        if let Some(frame) = ui.frame_mut(root) {
            frame.set_on_drag(move |ui, (_, geometry), drag| {
                let knob = inner.style.get().knob_size;
                let width = inner.width.get();
                let t = ((drag.cursor.x() - geometry.pos.x() - knob / 2.0) / width).clamp(0.0, 1.0);
                inner.set_value(ui, t);
                let callback = inner.on_change.borrow_mut().take();
                if let Some(mut f) = callback {
                    f(ui, t);
                    inner.on_change.borrow_mut().get_or_insert(f);
                }
            });
        }
        handle
    }
}
