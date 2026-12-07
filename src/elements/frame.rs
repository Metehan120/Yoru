use std::sync::Arc;

use crate::{
    elements::{
        Drag, DragHandler, Geometry, Handler, KeyHandler, MouseEvent, MouseHandler, MoveHandler,
        NodeId, Pointer, TextHandler, UpdateHandler, WheelHandler,
    },
    gpu::{FrameElementProperties, ImageHandle},
    ui::Ui,
    utils::{Color, Corners, Cursor, Size, Vec2},
};

/// How an image is sized into its frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fit {
    /// Fills the frame, whatever that does to the proportions.
    #[default]
    Stretch,
    /// Fills the frame and keeps the proportions, cutting off what sticks out.
    Cover,
    /// Shows all of the image and keeps the proportions, which can leave room around it.
    Contain,
}

pub struct Texture {
    pub texture: Arc<Vec<u8>>,
    pub size: Vec2,
    pub fit: Fit,
    /// The `[x, y, width, height]` in image pixels to show, or all of it.
    pub source: Option<[f32; 4]>,
    /// Multiplied with the image, so its alpha is the opacity.
    pub tint: Color,
    /// Keeps hard pixel edges instead of smoothing when scaled.
    pub pixelated: bool,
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
            fit: Fit::Stretch,
            source: None,
            tint: Color::rgb(255, 255, 255),
            pixelated: false,
            image: None,
        })
    }

    /// The part of the image that is shown: `source` kept inside the image.
    pub(crate) fn region(&self) -> [f32; 4] {
        let (w, h) = (self.size.x(), self.size.y());
        let [x, y, sw, sh] = self.source.unwrap_or([0.0, 0.0, w, h]);
        let (left, top) = (x.clamp(0.0, w), y.clamp(0.0, h));
        [
            left,
            top,
            (x + sw).clamp(left, w) - left,
            (y + sh).clamp(top, h) - top,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Right,
    Down,
    Left,
}

/// What a frame looks like. Only `Rect` uses the style's corner radius, and textures are only
/// cut to the shape of `Rect` and `Circle`. Clicking and hovering use the whole box.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Shape {
    #[default]
    Rect,
    /// A rect rounded as far as it goes: a circle when square, a pill otherwise.
    Circle,
    Ellipse,
    Triangle(Direction),
    /// A regular polygon with this many sides and a corner at the top.
    Polygon(u32),
    /// `inner` is how far out the inner corners are, from 0 to 1.
    Star {
        points: u32,
        inner: f32,
    },
    /// Part of a ring, in degrees clockwise from the top. A `thickness` of half the size or more
    /// makes it a pie slice.
    Arc {
        start: f32,
        sweep: f32,
        thickness: f32,
    },
}

#[derive(Clone, Copy)]
pub struct Gradient {
    pub to: Color,
    pub angle: f32,
}

/// A soft copy of the frame's shape drawn under it.
#[derive(Clone, Copy)]
pub struct Shadow {
    pub offset: Vec2,
    /// How far the edge fades, to both sides of it.
    pub blur: f32,
    pub color: Color,
}

#[derive(Clone, Copy)]
pub struct Style {
    pub color: Color,
    pub gradient: Option<Gradient>,
    pub radius: Corners,
    pub shape: Shape,
    pub border: f32,
    pub border_color: Color,
    pub shadow: Option<Shadow>,
}

pub struct Frame {
    pub visible: bool,
    /// The mouse cursor shown over this element and its children.
    pub cursor: Option<Cursor>,
    pub geometry: Geometry,
    pub style: Style,
    /// Boxed, so frames without an image stay small.
    pub texture: Option<Box<Texture>>,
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
    /// Whether Escape takes the focus away.
    pub escape: bool,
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
                radius: Corners::ZERO,
                shape: Shape::Rect,
                border: 0.0,
                border_color: color,
                shadow: None,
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

    pub fn shadow(mut self, offset: Vec2, blur: f32, color: Color) -> Self {
        self.style.shadow = Some(Shadow {
            offset,
            blur,
            color,
        });
        self
    }

    pub fn at(mut self, offset: Vec2) -> Self {
        self.geometry.offset = offset;
        self
    }

    pub fn rotation(mut self, degrees: f32) -> Self {
        self.geometry.rotation = degrees;
        self
    }

    pub fn radius(mut self, radius: u32) -> Self {
        self.style.radius = Corners::all(radius as f32);
        self
    }

    pub fn corners(
        mut self,
        top_left: u32,
        top_right: u32,
        bottom_right: u32,
        bottom_left: u32,
    ) -> Self {
        self.style.radius = Corners::new(
            top_left as f32,
            top_right as f32,
            bottom_right as f32,
            bottom_left as f32,
        );
        self
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.style.shape = shape;
        self
    }

    pub fn circle(self) -> Self {
        self.shape(Shape::Circle)
    }

    pub fn triangle(self, direction: Direction) -> Self {
        self.shape(Shape::Triangle(direction))
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn load_texture(&mut self, rgba: Arc<Vec<u8>>, width: u32, height: u32) -> bool {
        let Some(texture) = Texture::new(rgba, width, height) else {
            return false;
        };
        self.texture = Some(Box::new(texture));
        true
    }

    pub fn unload_texture(&mut self) -> bool {
        self.texture.take().is_some()
    }

    pub fn texture(mut self, rgba: Arc<Vec<u8>>, size: Vec2) -> Self {
        self.texture = Texture::new(rgba, size.x() as u32, size.y() as u32).map(Box::new);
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

    pub(crate) fn effective_radius(&self) -> Corners {
        match self.style.shape {
            Shape::Rect => self.style.radius,
            Shape::Circle => Corners::all(self.geometry.size.x().min(self.geometry.size.y()) / 2.0),
            _ => Corners::ZERO,
        }
    }

    /// The number the shader knows the shape by, and its settings, which travel in the place of
    /// the corner radius.
    fn encoded_shape(&self) -> (f32, Corners) {
        let settings = |a, b, c| Corners::new(a, b, c, 0.0);
        match self.style.shape {
            Shape::Rect | Shape::Circle => (0.0, self.effective_radius()),
            Shape::Triangle(direction) => {
                let shape = match direction {
                    Direction::Up => 1.0,
                    Direction::Right => 2.0,
                    Direction::Down => 3.0,
                    Direction::Left => 4.0,
                };
                (shape, Corners::ZERO)
            }
            Shape::Ellipse => (5.0, Corners::ZERO),
            Shape::Polygon(sides) => (6.0, settings(sides.max(3) as f32, 0.0, 0.0)),
            Shape::Star { points, inner } => (
                7.0,
                settings(points.max(2) as f32, inner.clamp(0.0, 1.0), 0.0),
            ),
            Shape::Arc {
                start,
                sweep,
                thickness,
            } => {
                // sent as the middle angle and half the sweep
                let middle = (start + sweep / 2.0).to_radians();
                let half = (sweep.abs() / 2.0).min(180.0).to_radians();
                (8.0, settings(middle, half, thickness.max(0.0)))
            }
        }
    }

    /// The rect that draws the shadow, if there is one. The shader knows it by a `shape` below
    /// zero, and reads the blur from `border`.
    pub(crate) fn to_shadow(&self) -> Option<FrameElementProperties> {
        let shadow = self.style.shadow?;
        let rect = self.to_rect();
        Some(FrameElementProperties {
            pos: Vec2::new(
                rect.pos.x() + shadow.offset.x(),
                rect.pos.y() + shadow.offset.y(),
            ),
            color: shadow.color,
            color2: shadow.color,
            grad_dir: Vec2::ZERO,
            border: shadow.blur.max(0.0),
            shape: -1.0 - rect.shape,
            ..rect
        })
    }

    pub(crate) fn to_rect(&self) -> FrameElementProperties {
        let (color2, grad_dir) = match self.style.gradient {
            Some(g) => {
                let a = g.angle.to_radians();
                (g.to, Vec2::new(a.sin(), -a.cos()))
            }
            None => (self.style.color, Vec2::ZERO),
        };
        let (shape, radius) = self.encoded_shape();
        FrameElementProperties {
            shape,
            color2,
            grad_dir,
            pos: self.geometry.pos,
            size: self.geometry.size,
            color: self.style.color,
            radius,
            clip: [0.0; 4],
            border: self.style.border,
            border_color: self.style.border_color,
            transform: 0,
        }
    }
}
