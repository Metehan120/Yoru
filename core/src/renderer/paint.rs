//! Turning elements into draw items: rects, images and texts, put into the layers of the `Scene`.

use std::sync::Arc;

use crate::{
    gpu::{GLASS, Gpu, GradientStop, ImageItem, Layer, RectInstance, TextItem, Transform},
    raw_elements::{
        Element, ElementKind, Geometry, NodeId,
        frame::{Frame, Pixels, Texture},
        layout::Axis,
        text::RawText,
    },
    renderer::{
        colors::Colors,
        scene::{Context, Scene, Target},
        timed,
    },
    utils::{Area, Backdrop, Bounds, Color, Corners, Direction, Fit, Shape, Vec2, WindowColor},
};

/// How far outside of a node its focus ring reaches, and how wide it is.
const RING_GAP: f32 = 3.0;
const RING_WIDTH: f32 = 2.0;

impl Scene {
    /// Pushes what an element draws and records it as a target. Its geometry is already set.
    /// The focus ring, just outside of the element.
    pub fn ring(&mut self, element: &Element, own: Option<Color>, ctx: Context) {
        let radius = match element {
            Element::Frame(frame) => frame.style.radius,
            _ => Corners::ZERO,
        };
        let color = own.unwrap_or(Color::builtin(
            WindowColor::FocusRing as u32,
            Color::hex(0xFFB454),
        ));
        let area = element.geometry().area().expand(RING_GAP);
        let mut ring = solid(
            area,
            Color::TRANSPARENT,
            Corners::new(
                radius.top_left + RING_GAP,
                radius.top_right + RING_GAP,
                radius.bottom_right + RING_GAP,
                radius.bottom_left + RING_GAP,
            ),
            ctx,
        );
        (ring.border, ring.border_color) = (RING_WIDTH, self.colors.get(color));
        let at = self.layer(ctx.layer, false);
        self.layers[at].rects.push(ring);
    }

    pub fn paint(&mut self, id: NodeId, element: &mut Element, ctx: Context, gpu: &mut Gpu) {
        let on_screen = ctx.clip.overlaps(element.geometry().area().bounds());
        let at = self.layer(ctx.layer, false);
        let out = &mut self.layers[at];
        let layout = self.layouts;
        match element {
            Element::Frame(frame) => {
                timed!(PaintFrames);
                let from = out.rects.len();
                let stops = &mut self.stops;
                paint_frame(out, stops, &self.colors, frame, ctx, on_screen, layout, gpu);
                // its shadow, backdrop and own rect
                for rect in &mut out.rects[from..] {
                    look_up(rect, &self.colors);
                }
            }
            Element::Text(text) if on_screen => {
                timed!(PaintTexts);
                paint_text(out, &self.colors, text, ctx, gpu)
            }
            _ => {}
        }

        if on_screen && (element.interactive() || element.geometry().scrolls()) {
            self.add_target(Target {
                id,
                layer: ctx.layer,
                clip: ctx.clip,
                transform: ctx.transform,
                area: element.geometry().area().bounds(),
            });
        }
    }

    /// Thumbs go over the layer in `ctx`, which is the highest anything inside the node reaches,
    /// so its content cannot cover them. Higher layers, such as a popup's, still do.
    pub fn push_thumb(&mut self, id: NodeId, geometry: &Geometry, ctx: Context) {
        self.bars.push((id, ctx.layer));
        let color = self.bar_color.unwrap_or(Color::builtin(
            WindowColor::ScrollBar as u32,
            Color::rgba(255, 255, 255, 90),
        ));
        let color = self.colors.get(color);
        for axis in [Axis::Vertical, Axis::Horizontal] {
            if let Some(thumb) = geometry.thumb(axis) {
                let radius = Corners::all(thumb.size.min_element() / 2.0);
                let at = self.layer(ctx.layer, true);
                self.layers[at].rects.push(solid(thumb, color, radius, ctx));
            }
        }
    }
}

fn paint_frame(
    out: &mut Layer,
    stops: &mut Vec<GradientStop>,
    colors: &Colors,
    frame: &mut Frame,
    ctx: Context,
    on_screen: bool,
    layout: u64,
    gpu: &mut Gpu,
) {
    // the shadow can be on screen while the frame is not, and goes first to be under it
    if let Some(shadow) = shadow_rect(frame, ctx) {
        let area = Area::new(shadow.pos, shadow.size).expand(shadow.border);
        if ctx.clip.overlaps(area.bounds()) {
            out.rects.push(shadow);
        }
    }

    if !on_screen {
        return;
    }
    if let Some(backdrop) = &frame.backdrop {
        out.backdrops.push(out.rects.len());
        out.rects.push(backdrop_rect(frame, backdrop, ctx));
    }
    push_rect(&mut out.rects, stops, colors, frame, ctx);

    let radius = frame.effective_radius();
    let area = frame.geometry.area();
    let Some(texture) = &mut frame.texture else {
        return;
    };
    load_texture(texture, area.size, layout, gpu);
    let Some(image) = &texture.image else {
        return;
    };

    let Fitted { shown, source } = fit_image(texture.fit, area.size, texture.region());
    out.images.push(ImageItem {
        id: image.id.0,
        pos: (area.pos + shown.pos).get(),
        size: shown.size.get(),
        source: source.into(),
        tint: colors.get(texture.tint),
        pixelated: texture.pixelated,
        radius,
        clip: ctx.clip,
        transform: ctx.transform,
    });
}

/// Gets the image of a texture onto the GPU if it is not there. `shown` is the size of its frame,
/// and `layout` the number of the running one.
fn load_texture(texture: &mut Texture, shown: Vec2, layout: u64, gpu: &mut Gpu) {
    let (width, height) = (texture.size.x() as u32, texture.size.y() as u32);
    match &mut texture.pixels {
        // uploaded on first use
        Pixels::Cpu(rgba) if texture.image.is_none() => {
            texture.image = gpu.load_image_shared(rgba, width, height);
        }
        Pixels::Gpu(source) if texture.image.is_none() => {
            texture.image = gpu.load_gpu_image(source, width, height);
        }
        Pixels::InPlace(source) if texture.image.is_none() => {
            texture.image = gpu.load_gpu_image_in_place(source.clone(), width, height);
        }
        Pixels::Draw(painter) => {
            let scale = gpu.scale();
            let size = (shown * scale).max(Vec2::splat(1.0));
            let (width, height) = (size.x() as u32, size.y() as u32);
            let (width, height) = (width.min(gpu.atlas_max()), height.min(gpu.atlas_max()));
            let size = Vec2::new(width as f32, height as f32);
            // drawn on every layout, but once, however many passes that takes to settle
            if painter.layout != Some(layout) || texture.size != size || texture.image.is_none() {
                // its space goes back before it asks for new
                texture.image = None;
                texture.size = size;
                texture.image = painter.paint(gpu, width, height);
                painter.layout = Some(layout);
            }
        }
        _ => {}
    }
}

fn paint_text(out: &mut Layer, colors: &Colors, text: &mut RawText, ctx: Context, gpu: &mut Gpu) {
    // these are shaped with their colors, so only a change makes new ones
    if let Some(spans) = &mut text.spans
        && let Some(new) = spans.recolored(colors)
    {
        *spans = Arc::new(new);
    }
    let mut item = TextItem {
        clip: ctx.clip,
        transform: ctx.transform,
        ..text.to_item()
    };
    item.style.color = colors.get(item.style.color);
    item.style.outline_color = colors.get(item.style.outline_color);
    // the selection is rects of the same layer, which draw under its text
    if let Some((from, to)) = text.selected_range() {
        let area = text.geometry.area();
        let layout = gpu.drawn_text_layout(&item);
        let clipped = Context {
            clip: ctx.clip.intersect(area.bounds()),
            ..ctx
        };
        for rect in layout.rects(from, to) {
            let mark = rect.translate(area.pos);
            let color = colors.get(text.selection_color);
            out.rects.push(solid(mark, color, Corners::ZERO, clipped));
        }
    }
    out.texts.push(item);
}

/// Whether anything of an element can be seen inside the clip, counting its shadow and rotation.
pub fn reaches(element: &Element, clip: Bounds, area: Area) -> bool {
    let mut seen = area;
    if let Element::Frame(frame) = element
        && let Some(shadow) = frame.style.shadow
    {
        seen = area.union(area.translate(shadow.offset).expand(shadow.blur.max(0.0)));
    }
    let mut extent = seen.bounds();
    let rotation = element.geometry().rotation;
    if rotation != 0.0 {
        extent = Transform::IDENTITY
            .rotated(area.center(), rotation)
            .bounds(extent);
    }
    clip.overlaps(extent)
}

/// Where an image goes in its box, and what part of it is shown there.
pub struct Fitted {
    /// Relative to the box.
    pub shown: Area,
    /// In image pixels.
    pub source: Area,
}

pub fn fit_image(fit: Fit, size: Vec2, source: Area) -> Fitted {
    let whole = Area::new(Vec2::ZERO, size);
    if fit == Fit::Stretch || source.size.min_element() <= 0.0 || size.min_element() <= 0.0 {
        return Fitted {
            shown: whole,
            source,
        };
    }
    let scale = size / source.size;
    if fit == Fit::Contain {
        let inner = source.size * scale.min_element();
        return Fitted {
            shown: Area::new((size - inner) * 0.5, inner),
            source,
        };
    }
    let seen = size / scale.max_element();
    Fitted {
        shown: whole,
        source: Area::new(source.pos + (source.size - seen) * 0.5, seen),
    }
}

/// Gives a rect the colors that its variables stand for.
fn look_up(rect: &mut RectInstance, colors: &Colors) {
    for color in [&mut rect.color, &mut rect.color2, &mut rect.border_color] {
        *color = colors.get(*color);
    }
}

/// A plain filled box.
fn solid(area: Area, color: Color, radius: Corners, ctx: Context) -> RectInstance {
    RectInstance {
        pos: area.pos,
        size: area.size,
        color,
        radius,
        clip: ctx.clip,
        border: 0.0,
        border_color: color,
        color2: color,
        grad_dir: Vec2::ZERO,
        shape: 0.0,
        transform: ctx.transform,
        stops: 0,
    }
}

/// The number the shader knows a shape by, and its settings, which travel in place of the
/// corner radius.
fn encode_shape(frame: &Frame) -> (f32, Corners) {
    let settings = |a, b, c| Corners::new(a, b, c, 0.0);
    match frame.style.shape {
        Shape::Rect | Shape::Circle => (0.0, frame.effective_radius()),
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
            // as the middle angle and half the sweep
            let middle = (start + sweep / 2.0).to_radians();
            let half = (sweep.abs() / 2.0).min(180.0).to_radians();
            (8.0, settings(middle, half, thickness.max(0.0)))
        }
    }
}

pub fn frame_rect(frame: &Frame, ctx: Context) -> RectInstance {
    let style = &frame.style;
    let (shape, radius) = encode_shape(frame);
    let mut rect = solid(frame.geometry.area(), style.color, radius, ctx);
    rect.shape = shape;
    rect.border = style.border;
    rect.border_color = style.border_color;
    if let Some(gradient) = style.gradient {
        let angle = gradient.angle.to_radians();
        rect.color2 = gradient.to;
        rect.grad_dir = Vec2::new(angle.sin(), -angle.cos());
    }
    rect
}

/// Pushes a frame's rect, and the stops of its gradient if it has any.
pub fn push_rect(
    out: &mut Vec<RectInstance>,
    stops: &mut Vec<GradientStop>,
    colors: &Colors,
    frame: &Frame,
    ctx: Context,
) {
    let mut rect = frame_rect(frame, ctx);
    if let Some(between) = frame.stops.as_ref().filter(|_| rect.grad_dir != Vec2::ZERO) {
        // the count has 8 bits
        let count = between.len().min(255);
        rect.stops = (stops.len() as u32) << 8 | count as u32;
        let between = between[..count].iter();
        stops.extend(between.map(|&(at, color)| GradientStop::new(at, colors.get(color))));
    }
    out.push(rect);
}

/// The frame's shape with the settings of its backdrop, as `glass` in `frame.wgsl` reads them.
pub fn backdrop_rect(frame: &Frame, backdrop: &Backdrop, ctx: Context) -> RectInstance {
    let bend = (backdrop.bend.clamp(0.0, 1.0) * 65535.0) as u32;
    let zoom = (backdrop.zoom.clamp(0.01, 63.0) * 1024.0) as u32;
    let own = frame_rect(frame, ctx);
    RectInstance {
        border: backdrop.blur.max(0.0),
        grad_dir: Vec2::ZERO,
        shape: GLASS + own.shape,
        stops: bend << 16 | zoom,
        ..own
    }
}

/// The shader knows a shadow by a `shape` below zero, and reads the blur from `border`.
pub fn shadow_rect(frame: &Frame, ctx: Context) -> Option<RectInstance> {
    let shadow = frame.style.shadow?;
    let rect = frame_rect(frame, ctx);
    Some(RectInstance {
        pos: rect.pos + shadow.offset,
        color: shadow.color,
        color2: shadow.color,
        grad_dir: Vec2::ZERO,
        border: shadow.blur.max(0.0),
        shape: -1.0 - rect.shape,
        ..rect
    })
}
