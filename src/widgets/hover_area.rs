use crate::{
    Ui,
    raw_elements::{NodeId, Pointer, frame::Frame},
    utils::{Color, Cursor, Size, Vec2},
};

#[derive(Clone, Copy)]
pub struct HoverAreaStyle {
    pub background: Color,
    pub highlight: Color,
    pub marker: Color,
    pub marker_size: f32,
    pub marker_layer: u16,
    pub show_marker: bool,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
}

impl Default for HoverAreaStyle {
    fn default() -> Self {
        Self {
            background: Color::rgba(0, 0, 0, 0),
            highlight: Color::rgba(255, 255, 255, 18),
            marker: Color::hex(0x7C5CFF),
            marker_size: 14.0,
            marker_layer: 8,
            show_marker: true,
            border_color: Color::rgba(0, 0, 0, 0),
            border_width: 0.0,
            radius: 0,
        }
    }
}

pub struct HoverArea {
    cursor: Option<Cursor>,
    width: Size,
    height: Size,
    at: Vec2,
    visible: bool,
    style: HoverAreaStyle,
    on_enter: Option<Box<dyn FnMut(&mut Ui)>>,
    on_leave: Option<Box<dyn FnMut(&mut Ui)>>,
    on_move: Option<Box<dyn FnMut(&mut Ui, &Pointer)>>,
}

impl HoverArea {
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            width,
            height,
            at: Vec2::ZERO,
            cursor: None,
            visible: true,
            style: HoverAreaStyle::default(),
            on_enter: None,
            on_leave: None,
            on_move: None,
        }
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

    pub fn style(mut self, style: HoverAreaStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_enter<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_enter = Some(Box::new(f));
        self
    }

    pub fn on_leave<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_leave = Some(Box::new(f));
        self
    }

    pub fn on_move<F: FnMut(&mut Ui, &Pointer) + 'static>(mut self, f: F) -> Self {
        self.on_move = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) -> NodeId {
        let HoverArea {
            width,
            height,
            at,
            visible,
            style,
            mut on_enter,
            mut on_leave,
            mut on_move,
            cursor,
        } = self;

        let area = ui.frame(
            Frame::new(width, height, style.background)
                .radius(style.radius)
                .border(style.border_width, style.border_color)
                .clip(true)
                .visible(visible)
                .at(at),
        );
        if let Some(cursor) = cursor {
            ui.change_cursor(area, cursor);
        }
        ui.child_of(area, children);

        let mut marker = None;
        if style.show_marker {
            ui.child_of(area, |ui| {
                let mut frame = Frame::new(
                    Size::Px(style.marker_size),
                    Size::Px(style.marker_size),
                    style.marker,
                )
                .circle()
                .visible(false);
                frame.geometry.layer = style.marker_layer;
                marker = Some(ui.frame(frame));
            });
        }

        let Some(frame) = ui.frame_mut(area) else {
            return area;
        };

        let (background, highlight) = (style.background, style.highlight);
        frame.set_on_hover(move |ui, (s, _)| {
            s.color = highlight;
            if let Some(m) = marker.and_then(|m| ui.frame_mut(m)) {
                m.visible = true;
            }
            if let Some(f) = on_enter.as_mut() {
                f(ui);
            }
        });
        frame.set_on_leave(move |ui, (s, _)| {
            s.color = background;
            if let Some(m) = marker.and_then(|m| ui.frame_mut(m)) {
                m.visible = false;
            }
            if let Some(f) = on_leave.as_mut() {
                f(ui);
            }
        });
        let half = style.marker_size / 2.0;
        frame.set_on_move(move |ui, _, pointer| {
            if let Some(m) = marker.and_then(|m| ui.frame_mut(m)) {
                m.geometry.offset = Vec2::new(pointer.local.x() - half, pointer.local.y() - half);
            }
            if let Some(f) = on_move.as_mut() {
                f(ui, pointer);
            }
        });

        area
    }
}
