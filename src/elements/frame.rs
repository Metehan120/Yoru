use std::sync::Arc;

use crate::{
    elements::{
        Drag, DragHandler, Geometry, Handler, KeyHandler, MouseEvent, MouseHandler, MoveHandler,
        NodeId, Pointer, TextHandler, UpdateHandler, WheelHandler,
    },
    gpu::{FrameElementProperties, ImageHandle},
    ui::Ui,
    utils::{Color, Cursor, Size, Vec2},
};

pub struct Texture {
    pub texture: Arc<Vec<u8>>,
    pub size: Vec2,
    pub(crate) image: Option<ImageHandle>,
}

impl Texture {
    pub fn new(rgba: Arc<Vec<u8>>, width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 || rgba.len() != width as usize * height as usize * 4 {
            return None;
        }

        Some(Self {
            texture: rgba,
            size: Vec2::new(width as f32, height as f32),
            image: None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Right,
    Down,
    Left,
}

#[derive(Clone, Copy)]
pub struct Gradient {
    pub to: Color,
    pub angle: f32,
}

#[derive(Clone, Copy)]
pub struct Style {
    pub color: Color,
    pub gradient: Option<Gradient>,
    pub radius: f32,
    pub circle: bool,
    pub triangle: Option<Direction>,
    pub border: f32,
    pub border_color: Color,
}

pub struct Frame {
    pub visible: bool,
    /// The mouse cursor shown over this element and its children.
    pub cursor: Option<Cursor>,
    pub geometry: Geometry,
    pub style: Style,
    pub texture: Option<Texture>,
    pub(crate) on_click: Option<Handler<Style>>,
    pub(crate) on_mouse: Option<MouseHandler>,
    pub(crate) on_hover: Option<Handler<Style>>,
    pub(crate) on_drag: Option<DragHandler<Style>>,
    pub(crate) on_move: Option<MoveHandler<Style>>,
    pub(crate) on_leave: Option<Handler<Style>>,
    pub(crate) on_focus: Option<Handler<Style>>,
    pub(crate) on_blur: Option<Handler<Style>>,
    pub(crate) on_key: Option<KeyHandler>,
    pub(crate) on_text: Option<TextHandler>,
    pub(crate) on_wheel: Option<WheelHandler>,
    pub(crate) on_update: Option<UpdateHandler>,
    pub(crate) escape: bool,
}

impl Frame {
    pub fn new(width: Size, height: Size, color: Color) -> Self {
        Self {
            visible: true,
            cursor: None,
            on_leave: None,
            on_click: None,
            on_mouse: None,
            on_focus: None,
            on_hover: None,
            on_blur: None,
            on_key: None,
            on_text: None,
            on_wheel: None,
            on_update: None,
            texture: None,
            on_drag: None,
            on_move: None,
            geometry: Geometry::new(width, height),
            escape: true,
            style: Style {
                color,
                gradient: None,
                radius: 0.0,
                circle: false,
                triangle: None,
                border: 0.0,
                border_color: color,
            },
        }
    }

    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.style.border = width;
        self.style.border_color = color;
        self
    }

    pub fn gradient(mut self, to: Color, angle: f32) -> Self {
        self.style.gradient = Some(Gradient { to, angle });
        self
    }

    pub fn at(mut self, offset: Vec2) -> Self {
        self.geometry.offset = offset;
        self
    }

    pub fn radius(mut self, radius: u32) -> Self {
        self.style.radius = radius as f32;
        self
    }

    pub fn circle(mut self) -> Self {
        self.style.circle = true;
        self
    }

    pub fn triangle(mut self, direction: Direction) -> Self {
        self.style.triangle = Some(direction);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn load_texture(&mut self, rgba: Arc<Vec<u8>>, width: u32, height: u32) -> bool {
        let Some(texture) = Texture::new(rgba, width, height) else {
            return false;
        };
        self.texture = Some(texture);
        true
    }

    pub fn unload_texture(&mut self) -> bool {
        self.texture.take().is_some()
    }

    pub fn texture(mut self, rgba: Arc<Vec<u8>>, size: Vec2) -> Self {
        self.texture = Texture::new(rgba, size.x() as u32, size.y() as u32);
        self
    }

    pub fn set_on_hover<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_hover = Some(Box::new(f));
    }

    pub fn set_on_drag<F: FnMut(&mut Ui, (&mut Style, &mut Geometry), &Drag) + 'static>(
        &mut self,
        f: F,
    ) {
        self.on_drag = Some(Box::new(f));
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

    pub fn set_on_wheel<F: FnMut(&mut Ui, f32) -> bool + 'static>(&mut self, f: F) {
        self.on_wheel = Some(Box::new(f));
    }

    pub fn set_on_text<F: FnMut(&mut Ui, &crate::elements::TextEvent) + 'static>(&mut self, f: F) {
        self.on_text = Some(Box::new(f));
    }

    /// Raw presses, releases, moves and wheel, see `MouseEvent`.
    pub fn set_on_mouse<F: FnMut(&mut Ui, NodeId, &MouseEvent) + 'static>(&mut self, f: F) {
        self.on_mouse = Some(Box::new(f));
    }

    pub fn set_on_focus<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_focus = Some(Box::new(f));
    }

    pub fn set_on_blur<F: FnMut(&mut Ui, (&mut Style, &mut Geometry)) + 'static>(&mut self, f: F) {
        self.on_blur = Some(Box::new(f));
    }

    pub fn clip(mut self, clip: bool) -> Self {
        self.geometry.clip = clip;
        self
    }

    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.geometry.scrollable = scrollable;
        self
    }

    pub fn scroll_bar(mut self, scroll_bar: bool) -> Self {
        self.geometry.scroll_bar = scroll_bar;
        self
    }

    pub const fn current_layer(&self) -> u16 {
        self.geometry.layer
    }

    pub(crate) fn effective_radius(&self) -> f32 {
        if self.style.circle {
            self.geometry.size.x().min(self.geometry.size.y()) / 2.0
        } else {
            self.style.radius
        }
    }

    pub(crate) fn to_rect(&self) -> FrameElementProperties {
        let (color2, grad_dir) = match self.style.gradient {
            Some(g) => {
                let a = g.angle.to_radians();
                (g.to, Vec2::new(a.sin(), -a.cos()))
            }
            None => (self.style.color, Vec2::ZERO),
        };
        let shape = match self.style.triangle {
            None => 0.0,
            Some(Direction::Up) => 1.0,
            Some(Direction::Right) => 2.0,
            Some(Direction::Down) => 3.0,
            Some(Direction::Left) => 4.0,
        };
        FrameElementProperties {
            shape,
            color2,
            grad_dir,
            pos: self.geometry.pos,
            size: self.geometry.size,
            color: self.style.color,
            radius: self.effective_radius(),
            clip: [0.0; 4],
            border: self.style.border,
            border_color: self.style.border_color,
        }
    }
}
