use std::sync::Arc;

use crate::{
    gpu::ImageHandle,
    raw_elements::{Drag, Geometry, TextEvent, events::Handlers},
    ui::Ui,
    utils::{Area, Color, Corners, Cursor, Direction, Fit, Shape, Size, Vec2},
};

/// The image of a frame.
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
    /// `None` if the size is zero or `rgba` does not hold four bytes per pixel.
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
    pub(crate) fn region(&self) -> Area {
        let whole = Area::new(Vec2::ZERO, self.size);
        let source = self.source.map_or(whole, Area::from);
        let start = source.pos.max(Vec2::ZERO).min(self.size);
        let end = source.end().max(start).min(self.size);
        Area::new(start, end - start)
    }
}

/// A linear fade from the frame's color to `to`, `angle` in degrees.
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

/// How a frame looks.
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

/// The element behind every box and shape: one filled, bordered, shadowed or textured rect.
pub struct Frame {
    pub visible: bool,
    /// The mouse cursor shown over this element and its children.
    pub cursor: Option<Cursor>,
    pub geometry: Geometry,
    pub style: Style,
    /// Boxed, so frames without an image stay small.
    pub texture: Option<Box<Texture>>,
    /// Colors between the two ends of the gradient, by position.
    pub(crate) stops: Option<Box<Vec<(f32, Color)>>>,
    pub(crate) handlers: Option<Box<Handlers<Style>>>,
    /// Whether Escape takes the focus away.
    pub escape: bool,
    /// Nothing behind the frame gets clicks, hover, drags, selection or the wheel.
    pub blocks_input: bool,
    /// Whether a click gives it the focus. Without this only `Ui::focus` does.
    pub focus_on_click: bool,
}

impl Frame {
    pub fn new(width: Size, height: Size, color: Color) -> Self {
        Self {
            visible: true,
            cursor: None,
            geometry: Geometry::new(width, height),
            texture: None,
            stops: None,
            handlers: None,
            escape: true,
            blocks_input: false,
            focus_on_click: false,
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

    geometry_builders!();
    handler_setters!(Style);

    /// See `blocks_input`.
    pub fn block_input(mut self, block: bool) -> Self {
        self.blocks_input = block;
        self
    }

    pub fn focus_on_click(mut self, focus: bool) -> Self {
        self.focus_on_click = focus;
        self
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

    /// Another color on the way, `at` from 0 (the frame's color) to 1 (the gradient's end).
    pub fn gradient_stop(mut self, at: f32, color: Color) -> Self {
        let at = at.clamp(0.0, 1.0);
        let stops = self.stops.get_or_insert_default();
        let index = stops.partition_point(|&(other, _)| other <= at);
        stops.insert(index, (at, color));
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

    /// Replaces the image. False, changing nothing, if the length does not match the size.
    pub fn load_texture(&mut self, rgba: Arc<Vec<u8>>, width: u32, height: u32) -> bool {
        let Some(texture) = Texture::new(rgba, width, height) else {
            return false;
        };
        self.texture = Some(Box::new(texture));
        true
    }

    /// False if there was none.
    pub fn unload_texture(&mut self) -> bool {
        self.texture.take().is_some()
    }

    /// `load_texture` as a builder. A wrong length leaves no image.
    pub fn texture(mut self, rgba: Arc<Vec<u8>>, size: Vec2) -> Self {
        self.texture = Texture::new(rgba, size.x() as u32, size.y() as u32).map(Box::new);
        self
    }

    /// Pressing and moving, see `Drag`.
    pub fn set_on_drag<F>(&mut self, f: F)
    where
        F: FnMut(&mut Ui, (&mut Style, &mut Geometry), &Drag) + 'static,
    {
        self.handlers_mut().drag = Some(Box::new(f));
    }

    /// See `WheelHandler`.
    pub fn set_on_wheel<F: FnMut(&mut Ui, f32) -> bool + 'static>(&mut self, f: F) {
        self.handlers_mut().input.wheel = Some(Box::new(f));
    }

    /// Text from an input method while focused.
    pub fn set_on_text<F: FnMut(&mut Ui, &TextEvent) + 'static>(&mut self, f: F) {
        self.handlers_mut().input.text = Some(Box::new(f));
    }

    pub(crate) fn effective_radius(&self) -> Corners {
        match self.style.shape {
            Shape::Rect => self.style.radius,
            Shape::Circle => Corners::all(self.geometry.size.min_element() / 2.0),
            _ => Corners::ZERO,
        }
    }
}
