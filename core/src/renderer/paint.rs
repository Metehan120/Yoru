//! What a layout produces: draw layers, rotations and hit targets, and the conversion of
//! elements into draw items.

use crate::raw_elements::ElementKind;
use crate::{
    gpu::{Gpu, GradientStop, ImageItem, Layer, RectInstance, TextItem, Transform},
    raw_elements::{
        Element, Geometry, NodeId,
        frame::{Frame, Pixels},
        layout::Axis,
        text::RawText,
    },
    renderer::timed,
    utils::{Area, Bounds, Color, Corners, Direction, Fit, Shape, Vec2},
};

/// Where a node is drawn: nothing outside `clip`, in `layer`, rotated by `transform`.
#[derive(Clone, Copy)]
pub struct Context {
    pub clip: Bounds,
    pub layer: u16,
    pub transform: u32,
}

/// Where an on-screen node takes input, as of the last layout.
pub struct Target {
    pub id: NodeId,
    pub layer: u16,
    pub clip: Bounds,
    /// `clip` and the node's geometry are in the unrotated space of this transform.
    pub transform: u32,
    /// The node's box as of the layout, so a point can be tested without looking the node up.
    pub area: Bounds,
}

#[derive(Default)]
pub struct Scene {
    /// Two per layer: its content, then the scrollbar thumbs drawn over it.
    pub layers: Vec<Layer>,
    pub transforms: Vec<Transform>,
    /// Of all gradients with more than two colors.
    pub stops: Vec<GradientStop>,
    /// In paint order. Added with `add_target`, which also files them under the cells they cover.
    pub targets: Vec<Target>,
    /// A grid of `CELL` squares over the window, each holding the targets that cover it as indices
    /// into `targets`, in paint order. A point only has to be tried against its own cell. Empty
    /// without a window, and then every target is tried.
    cells: Vec<Vec<u32>>,
    columns: usize,
    rows: usize,
    /// Where each node's target is, by the slot of its id. An entry can be left over from an
    /// earlier layout, so the id found there is checked.
    slot_target: Vec<u32>,
    /// Of every scrollbar thumb, translucent white unless set.
    pub bar_color: Option<Color>,
    /// Set by a layout, cleared once the GPU has the new layers.
    pub fresh: bool,
    /// The layer the thumbs of each scrolling node are over.
    bars: Vec<(NodeId, u16)>,
    /// Counts the finished layouts.
    layouts: u64,
    /// How many of `layers` this frame reached.
    used: usize,
}

/// The side of a cell of the grid targets are filed in, in logical pixels.
const CELL: f32 = 64.0;
/// The most cells a window gets, beyond which targets are just scanned.
const MAX_CELLS: usize = 1 << 16;

/// The targets a point can be on, in paint order, from its cell or from all of them.
pub struct Candidates<'a> {
    targets: &'a [Target],
    ids: Ids<'a>,
}

enum Ids<'a> {
    Cell(std::slice::Iter<'a, u32>),
    All(std::ops::Range<usize>),
}

impl<'a> Iterator for Candidates<'a> {
    type Item = &'a Target;

    fn next(&mut self) -> Option<&'a Target> {
        let at = match &mut self.ids {
            Ids::Cell(ids) => *ids.next()? as usize,
            Ids::All(ids) => ids.next()?,
        };
        Some(&self.targets[at])
    }
}

impl DoubleEndedIterator for Candidates<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        let at = match &mut self.ids {
            Ids::Cell(ids) => *ids.next_back()? as usize,
            Ids::All(ids) => ids.next_back()?,
        };
        Some(&self.targets[at])
    }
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
    frame: &Frame,
    ctx: Context,
) {
    let mut rect = frame_rect(frame, ctx);
    if let Some(between) = frame.stops.as_ref().filter(|_| rect.grad_dir != Vec2::ZERO) {
        // the count has 8 bits
        let count = between.len().min(255);
        rect.stops = (stops.len() as u32) << 8 | count as u32;
        let between = between[..count].iter();
        stops.extend(between.map(|&(at, color)| GradientStop::new(at, color)));
    }
    out.push(rect);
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

impl Scene {
    pub fn begin(&mut self, window: Vec2) {
        self.layers.iter_mut().for_each(Layer::clear);
        self.targets.clear();
        let count = |side: f32| (side / CELL).ceil().max(0.0) as usize;
        let (columns, rows) = (count(window.x()), count(window.y()));
        let (columns, rows) = match columns.checked_mul(rows) {
            Some(cells) if cells <= MAX_CELLS => (columns, rows),
            _ => (0, 0),
        };
        if (columns, rows) == (self.columns, self.rows) {
            self.cells.iter_mut().for_each(Vec::clear);
        } else {
            self.cells.clear();
            self.cells.resize_with(columns * rows, Vec::new);
            (self.columns, self.rows) = (columns, rows);
        }
        self.bars.clear();
        self.transforms.clear();
        self.stops.clear();
        self.transforms.push(Transform::IDENTITY);
        self.used = 0;
    }

    pub fn finish(&mut self) {
        self.layers.truncate(self.used);
        self.layouts += 1;
        self.fresh = true;
    }

    pub fn target(&self, id: NodeId) -> Option<&Target> {
        let at = *self.slot_target.get(id.index as usize)?;
        self.targets
            .get(at as usize)
            .filter(|target| target.id == id)
    }

    /// Records where a node takes input.
    pub fn add_target(&mut self, target: Target) {
        let at = self.targets.len() as u32;
        let slot = target.id.index as usize;
        if self.slot_target.len() <= slot {
            self.slot_target.resize(slot + 1, u32::MAX);
        }
        self.slot_target[slot] = at;
        self.file(&target, at);
        self.targets.push(target);
    }

    /// Puts the index of a target in every cell it can be hit in. The box is the one of the
    /// target in the window, with a pixel to spare, as a point is tested after rounding.
    fn file(&mut self, target: &Target, at: u32) {
        if self.cells.is_empty() {
            return;
        }
        let local = target.area.intersect(target.clip);
        let (start, end) = (local.start(), local.end());
        if start.x() >= end.x() || start.y() >= end.y() {
            return;
        }
        let seen = self.transforms[target.transform as usize].bounds(local);
        let (start, end) = (
            seen.start() - Vec2::splat(1.0),
            seen.end() + Vec2::splat(1.0),
        );
        let (width, height) = (self.columns as f32 * CELL, self.rows as f32 * CELL);
        if end.x() <= 0.0 || end.y() <= 0.0 || start.x() >= width || start.y() >= height {
            return;
        }
        let cell = |v: f32, count: usize| ((v / CELL).max(0.0) as usize).min(count - 1);
        let (x, y) = (
            cell(start.x(), self.columns)..=cell(end.x(), self.columns),
            cell(start.y(), self.rows)..=cell(end.y(), self.rows),
        );
        for row in y {
            for column in x.clone() {
                self.cells[row * self.columns + column].push(at);
            }
        }
    }

    /// The targets `cursor` can be on, in paint order: a superset, to be tried with `hit`.
    pub fn candidates(&self, cursor: Vec2) -> Candidates<'_> {
        let ids = if self.cells.is_empty() {
            Ids::All(0..self.targets.len())
        } else {
            let (x, y) = (cursor.x() / CELL, cursor.y() / CELL);
            // NaN and what is off the window fail the tests, and nothing is hit there
            if x >= 0.0 && y >= 0.0 && (x as usize) < self.columns && (y as usize) < self.rows {
                Ids::Cell(self.cells[y as usize * self.columns + x as usize].iter())
            } else {
                Ids::Cell([].iter())
            }
        };
        Candidates {
            targets: &self.targets,
            ids,
        }
    }

    /// The layer a scrolling target's thumbs are over, which only higher ones cover.
    pub fn bar_layer(&self, target: &Target) -> u16 {
        let bar = self.bars.iter().find(|(id, _)| *id == target.id);
        bar.map_or(target.layer, |&(_, layer)| layer)
    }

    /// A window position in the unrotated space a node's geometry is in.
    pub fn local(&self, id: NodeId, cursor: Vec2) -> Vec2 {
        match self.target(id) {
            Some(target) => self.transforms[target.transform as usize].invert(cursor),
            None => cursor,
        }
    }

    /// Whether `cursor` is on the target, from what the target holds alone.
    #[inline]
    pub fn hit(&self, target: &Target, cursor: Vec2) -> bool {
        let transform = &self.transforms[target.transform as usize];
        let local = transform.invert(cursor);
        transform.clip.contains(cursor)
            && target.clip.contains(local)
            && target.area.contains(local)
    }

    /// Adds the transform of a node rotated around the middle of its box, and moves the context
    /// into its unrotated space.
    pub fn rotate(&mut self, ctx: &mut Context, area: Area, degrees: f32) {
        let middle = area.center();
        let mut own = self.transforms[ctx.transform as usize].rotated(middle, degrees);
        if ctx.transform == 0 {
            own.clip = ctx.clip;
        }
        ctx.clip = Transform::IDENTITY
            .rotated(middle, degrees)
            .local_bounds(ctx.clip);
        ctx.transform = self.transforms.len() as u32;
        self.transforms.push(own);
    }

    /// Where in `layers` a layer's content or thumbs go, made if it is not there yet.
    fn layer(&mut self, layer: u16, thumbs: bool) -> usize {
        let at = layer as usize * 2 + usize::from(thumbs);
        if self.layers.len() <= at {
            self.layers.resize_with(at + 1, Layer::default);
        }
        self.used = self.used.max(at + 1);
        at
    }

    /// Pushes what an element draws and records it as a target. Its geometry is already set.
    pub fn paint(&mut self, id: NodeId, element: &mut Element, ctx: Context, gpu: &mut Gpu) {
        let on_screen = ctx.clip.overlaps(element.geometry().area().bounds());
        let at = self.layer(ctx.layer, false);
        let out = &mut self.layers[at];
        let layout = self.layouts;
        match element {
            Element::Frame(frame) => {
                timed!(PaintFrames);
                paint_frame(out, &mut self.stops, frame, ctx, on_screen, layout, gpu)
            }
            Element::Text(text) if on_screen => {
                timed!(PaintTexts);
                paint_text(out, text, ctx, gpu)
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
        let color = self.bar_color.unwrap_or(Color::rgba(255, 255, 255, 90));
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
    push_rect(&mut out.rects, stops, frame, ctx);

    let radius = frame.effective_radius();
    let area = frame.geometry.area();
    let Some(texture) = &mut frame.texture else {
        return;
    };
    match &mut texture.pixels {
        // uploaded on first use
        Pixels::Cpu(rgba) if texture.image.is_none() => {
            let (w, h) = (texture.size.x() as u32, texture.size.y() as u32);
            texture.image = gpu.load_image_shared(rgba, w, h);
        }
        Pixels::Gpu(source) if texture.image.is_none() => {
            let (w, h) = (texture.size.x() as u32, texture.size.y() as u32);
            texture.image = gpu.load_gpu_image(source, w, h);
        }
        Pixels::InPlace(source) if texture.image.is_none() => {
            let (w, h) = (texture.size.x() as u32, texture.size.y() as u32);
            texture.image = gpu.load_gpu_image_in_place(source.clone(), w, h);
        }
        Pixels::Draw(painter) => {
            let scale = gpu.scale();
            let size = (area.size * scale).max(Vec2::splat(1.0));
            let (w, h) = (size.x() as u32, size.y() as u32);
            let (w, h) = (w.min(gpu.atlas_max()), h.min(gpu.atlas_max()));
            let size = Vec2::new(w as f32, h as f32);
            // drawn on every layout, but once, however many passes that takes to settle
            if painter.layout != Some(layout) || texture.size != size || texture.image.is_none() {
                // its space goes back before it asks for new
                texture.image = None;
                texture.size = size;
                texture.image = painter.paint(gpu, w, h);
                painter.layout = Some(layout);
            }
        }
        _ => {}
    }
    let Some(image) = &texture.image else {
        return;
    };
    let Fitted { shown, source } = fit_image(texture.fit, area.size, texture.region());
    out.images.push(ImageItem {
        id: image.id.0,
        pos: (area.pos + shown.pos).get(),
        size: shown.size.get(),
        source: source.into(),
        tint: texture.tint,
        pixelated: texture.pixelated,
        radius,
        clip: ctx.clip,
        transform: ctx.transform,
    });
}

fn paint_text(out: &mut Layer, text: &RawText, ctx: Context, gpu: &mut Gpu) {
    let item = TextItem {
        clip: ctx.clip,
        transform: ctx.transform,
        ..text.to_item()
    };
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
            out.rects
                .push(solid(mark, text.selection_color, Corners::ZERO, clipped));
        }
    }
    out.texts.push(item);
}
