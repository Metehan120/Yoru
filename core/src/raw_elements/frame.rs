//! `Frame`, the element behind every box, shape and image, and the `Texture` it may show.

use std::sync::Arc;

use crate::{
    gpu::{ATLAS_FORMAT, Gpu, ImageHandle},
    mutable::{GeometryMut, StyleMut},
    raw_elements::{Drag, Geometry, TextEvent, events::Handlers},
    ui::Ui,
    utils::{Area, Backdrop, Color, Corners, Cursor, Direction, Fit, Shape, Size, Vec2},
};

/// Where the pixels of an image come from.
pub enum Pixels {
    Cpu(Arc<Vec<u8>>),
    Gpu(wgpu::Texture),
    /// Drawn from the texture itself, see `Gpu::load_gpu_image_in_place`.
    InPlace(wgpu::Texture),
    Draw(Box<Painter>),
}

/// What a `Canvas` is given to draw on: a texture the size of the canvas in physical pixels. The
/// commands go on `encoder`, which is submitted, followed by the copy that shows the result.
pub struct CanvasTarget<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub texture: &'a wgpu::Texture,
    /// A view of `texture`, to render into.
    pub view: &'a wgpu::TextureView,
    /// The size of `texture` in pixels.
    pub size: (u32, u32),
}

pub struct Painter {
    pub draw: Box<dyn FnMut(&mut CanvasTarget)>,
    /// Kept between frames, and replaced when the canvas changes size.
    pub target: Option<wgpu::Texture>,
    /// The layout it last drew in.
    pub layout: Option<u64>,
}

impl Painter {
    /// Runs the drawing on a texture of `w` by `h` and returns the image of the result.
    pub fn paint(&mut self, gpu: &mut Gpu, w: u32, h: u32) -> Option<ImageHandle> {
        let (device, queue) = gpu.device();
        if self
            .target
            .as_ref()
            .is_none_or(|t| (t.width(), t.height()) != (w, h))
        {
            self.target = Some(device.create_texture(&wgpu::TextureDescriptor {
                label: Some("canvas"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: ATLAS_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            }));
        }
        let texture = self.target.as_ref()?;
        let view = texture.create_view(&Default::default());
        let draw = &mut self.draw;
        gpu.draw_image(texture, w, h, |encoder| {
            draw(&mut CanvasTarget {
                device: &device,
                queue: &queue,
                encoder,
                texture,
                view: &view,
                size: (w, h),
            })
        })
    }
}

/// The image of a frame.
pub struct Texture {
    pub pixels: Pixels,
    pub size: Vec2,
    pub fit: Fit,
    /// The `[x, y, width, height]` in image pixels to show, or all of it.
    pub source: Option<[f32; 4]>,
    /// Multiplied with the image, so its alpha is the opacity.
    pub tint: Color,
    /// Keeps hard pixel edges instead of smoothing when scaled.
    pub pixelated: bool,
    pub image: Option<ImageHandle>,
}

impl Texture {
    /// `None` if the size is zero or `rgba` does not hold four bytes per pixel.
    pub fn new(rgba: Arc<Vec<u8>>, width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 || rgba.len() != width as usize * height as usize * 4 {
            return None;
        }

        Some(Self::with(Pixels::Cpu(rgba), width, height))
    }

    /// An image that already is a texture on the GPU, see `Gpu::load_gpu_image` for what it needs.
    /// `None` if the size is zero.
    pub fn from_gpu(texture: wgpu::Texture, width: u32, height: u32) -> Option<Self> {
        (width != 0 && height != 0).then(|| Self::with(Pixels::Gpu(texture), width, height))
    }

    /// An image drawn from a texture on the GPU as it is, see `Gpu::load_gpu_image_in_place` for
    /// what it needs. `None` if the size is zero.
    pub fn in_place(texture: wgpu::Texture, width: u32, height: u32) -> Option<Self> {
        (width != 0 && height != 0).then(|| Self::with(Pixels::InPlace(texture), width, height))
    }

    /// An image `draw` paints, see `Canvas`.
    pub fn drawn(draw: impl FnMut(&mut CanvasTarget) + 'static) -> Self {
        let painter = Painter {
            draw: Box::new(draw),
            target: None,
            layout: None,
        };
        Self::with(Pixels::Draw(Box::new(painter)), 1, 1)
    }

    fn with(pixels: Pixels, width: u32, height: u32) -> Self {
        Self {
            pixels,
            size: Vec2::new(width as f32, height as f32),
            fit: Fit::Stretch,
            source: None,
            tint: Color::WHITE,
            pixelated: false,
            image: None,
        }
    }

    /// The part of the image that is shown: `source` kept inside the image.
    pub fn region(&self) -> Area {
        let whole = Area::new(Vec2::ZERO, self.size);
        let source = self.source.map_or(whole, Area::from);
        let start = source.pos.max(Vec2::ZERO).min(self.size);
        let end = source.end().max(start).min(self.size);
        Area::new(start, end - start)
    }
}

/// A linear fade from the frame's color to `to`, `angle` in degrees.
#[derive(Clone, Copy, PartialEq)]
pub struct Gradient {
    pub to: Color,
    pub angle: f32,
}

/// A soft copy of the frame's shape drawn under it.
#[derive(Clone, Copy, PartialEq)]
pub struct Shadow {
    pub offset: Vec2,
    /// How far the edge fades, to both sides of it.
    pub blur: f32,
    pub color: Color,
}

/// How a frame looks.
#[derive(Clone, Copy, PartialEq)]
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
///
/// A custom control starts here:
///
/// ```
/// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size, Vec2}};
/// # fn demo(ui: &mut yoru::Ui) {
/// let mut card = Frame::new(Size::Px(200.0), Size::Px(120.0), Color::hex(0x181A20))
///     .radius(12)
///     .at(Vec2::new(24.0, 24.0));
/// card.set_on_click(|_, (mut style, _)| style.color = Color::hex(0x2E313B));
/// let card = ui.frame(card);
/// # }
/// ```
pub struct Frame {
    pub visible: bool,
    /// The mouse cursor shown over this element and its children.
    pub cursor: Option<Cursor>,
    pub geometry: Geometry,
    pub style: Style,
    /// Boxed, so frames without an image stay small.
    pub texture: Option<Box<Texture>>,
    /// Shows what is behind the frame, under its color. Boxed like `texture`.
    pub backdrop: Option<Box<Backdrop>>,
    /// Colors between the two ends of the gradient, by position.
    pub stops: Option<Box<Vec<(f32, Color)>>>,
    pub handlers: Option<Box<Handlers<Style>>>,
    /// Whether Escape takes the focus away.
    pub escape: bool,
    /// Nothing behind the frame gets clicks, hover, drags, selection or the wheel.
    pub blocks_input: bool,
    /// Whether a hit target keeps the events it does not take from everything behind it, its
    /// parent included. The wheel always passes. On by default.
    pub block_under: bool,
    /// Whether a click gives it the focus. Without this only `Ui::focus` does.
    pub focus_on_click: bool,
    /// See `round_clip`. Set without `clip`, the children can leave the frame, and only those that
    /// clip or scroll are cut at its corners.
    pub round_clip: bool,
}

impl Frame {
    pub fn new(width: Size, height: Size, color: Color) -> Self {
        Self {
            visible: true,
            cursor: None,
            geometry: Geometry::new(width, height),
            texture: None,
            backdrop: None,
            stops: None,
            handlers: None,
            escape: true,
            blocks_input: false,
            block_under: true,
            focus_on_click: false,
            round_clip: false,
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

    /// See `block_under`.
    pub fn block_under(mut self, block: bool) -> Self {
        self.block_under = block;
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
    ///
    /// ```
    /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let sunset = Frame::new(Size::Px(200.0), Size::Px(80.0), Color::hex(0xFFB454))
    ///     .gradient(Color::hex(0xFFD43B), 90.0)
    ///     .gradient_stop(0.5, Color::hex(0xE5484D));
    /// ui.frame(sunset);
    /// # }
    /// ```
    pub fn gradient_stop(mut self, at: f32, color: Color) -> Self {
        let at = at.clamp(0.0, 1.0);
        let stops = self.stops.get_or_insert_default();
        let index = stops.partition_point(|&(other, _)| other <= at);
        stops.insert(index, (at, color));
        self
    }

    pub fn shadow(mut self, offset: impl Into<Vec2>, blur: f32, color: Color) -> Self {
        self.style.shadow = Some(Shadow {
            offset: offset.into(),
            blur,
            color,
        });
        self
    }

    /// Shows what is behind the frame through it, see `Backdrop`.
    pub fn backdrop(mut self, backdrop: Backdrop) -> Self {
        self.backdrop = Some(Box::new(backdrop));
        self
    }

    /// Cuts off children outside of it, also at its round corners, and keeps its border free. Turns
    /// `clip` on. What is cut off gets no input either.
    pub fn round_clip(mut self, round: bool) -> Self {
        self.round_clip = round;
        self.geometry.clip |= round;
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
    ///
    /// Something that can be moved around:
    ///
    /// ```
    /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let mut knob = Frame::new(Size::Px(40.0), Size::Px(40.0), Color::hex(0xFFB454)).circle();
    /// knob.set_on_drag(|_, (_, mut geometry), drag| {
    ///     geometry.offset = geometry.offset + drag.delta;
    /// });
    /// ui.frame(knob);
    /// # }
    /// ```
    pub fn set_on_drag<F>(&mut self, f: F)
    where
        F: FnMut(&mut Ui, (StyleMut<'_, Style>, GeometryMut<'_>), &Drag) + 'static,
    {
        self.handlers_mut().drag = Some(Box::new(f));
    }

    /// See `WheelHandler`.
    ///
    /// ```
    /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let mut dial = Frame::new(Size::Px(40.0), Size::Px(40.0), Color::hex(0xFFB454));
    /// let mut value = 0.0;
    /// dial.set_on_wheel(move |_, dy| {
    ///     value += dy;
    ///     println!("{value}");
    ///     true
    /// });
    /// ui.frame(dial);
    /// # }
    /// ```
    pub fn set_on_wheel<F: FnMut(&mut Ui, f32) -> bool + 'static>(&mut self, f: F) {
        self.handlers_mut().input.wheel = Some(Box::new(f));
    }

    /// Text from an input method while focused.
    ///
    /// Text from an input method, while it has the focus:
    ///
    /// ```
    /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}, input::TextEvent};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
    /// card.focus_on_click = true;
    /// card.set_on_key(|_, _, _| {});
    /// card.set_on_text(|_, event| match event {
    ///     TextEvent::Preedit(text) => println!("composing {text}"),
    ///     TextEvent::Commit(text) => println!("typed {text}"),
    /// });
    /// ui.frame(card);
    /// # }
    /// ```
    pub fn set_on_text<F: FnMut(&mut Ui, &TextEvent) + 'static>(&mut self, f: F) {
        self.handlers_mut().input.text = Some(Box::new(f));
    }

    /// The border a round clip leaves free, and the corners inside of it.
    pub(crate) fn round_inside(&self) -> (f32, Corners) {
        let most = self.geometry.size.min_element() / 2.0;
        let border = self.style.border.min(most).max(0.0);
        let Corners {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        } = self.effective_radius();
        let [a, b, c, d] = [top_left, top_right, bottom_right, bottom_left]
            .map(|radius| (radius.min(most) - border).max(0.0));
        (border, Corners::new(a, b, c, d))
    }

    pub fn effective_radius(&self) -> Corners {
        match self.style.shape {
            Shape::Rect => self.style.radius,
            Shape::Circle => Corners::all(self.geometry.size.min_element() / 2.0),
            _ => Corners::ZERO,
        }
    }
}
