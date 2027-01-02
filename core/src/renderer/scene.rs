//! What a layout produces: draw layers, rotations and hit targets. `paint` fills it, the GPU draws
//! its layers, and `input` looks up its targets.

use std::iter::successors;

use crate::{
    gpu::{GradientStop, Layer, Transform},
    raw_elements::NodeId,
    renderer::colors::Colors,
    utils::{Area, Bounds, Color, Corners, Vec2},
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
    /// What the colors that are variables are drawn as.
    pub(crate) colors: Colors,
    /// Set by a layout, cleared once the GPU has the new layers.
    pub fresh: bool,
    /// The layer the thumbs of each scrolling node are over.
    pub(super) bars: Vec<(NodeId, u16)>,
    /// Counts the finished layouts.
    pub(super) layouts: u64,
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

// Filling it, once per layout pass.
impl Scene {
    pub fn begin(&mut self, window: Vec2) {
        self.layers.iter_mut().for_each(Layer::clear);
        self.targets.clear();
        self.bars.clear();
        self.stops.clear();
        self.transforms.clear();
        self.transforms.push(Transform::IDENTITY);
        self.used = 0;

        // the cells are kept unless the window changed size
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
    }

    /// After the last pass.
    pub fn finish(&mut self) {
        self.layers.truncate(self.used);
        self.layouts += 1;
        self.fresh = true;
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

    /// Adds the transform of a node rotated around the middle of its box, and moves the context
    /// into its unrotated space.
    pub fn rotate(&mut self, ctx: &mut Context, area: Area, degrees: f32) {
        let middle = area.center();
        let mut own = self.transforms[ctx.transform as usize].rotated(middle, degrees);
        if self.transforms[ctx.transform as usize].rot == Transform::IDENTITY.rot {
            own.clip = ctx.clip;
            own.whole = own.whole.intersect(ctx.clip);
        }
        ctx.clip = Transform::IDENTITY
            .rotated(middle, degrees)
            .local_bounds(ctx.clip);
        ctx.transform = self.transforms.len() as u32;
        self.transforms.push(own);
    }

    /// The index of `transform` with a cut at the round corners of `area`, on top of those it has.
    /// Kept out of the walk through the tree, as few nodes do this.
    #[cold]
    #[inline(never)]
    pub fn round(&mut self, transform: u32, area: Area, radius: Corners) -> u32 {
        let own = self.transforms[transform as usize];
        let half = area.size * 0.5;
        let Corners {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        } = radius;
        let radii = [top_left, top_right, bottom_right, bottom_left];
        let [a, b, c, d] = radii.map(|r| r.min(half.min_element()));

        // what is left without the strips at the short sides, which hold the corners, and without
        // the pixel at the long ones, which can be covered in part
        let strip = a.max(b).max(c).max(d).max(1.0);
        let strips = if half.x() > half.y() {
            Vec2::new(strip, 1.0)
        } else {
            Vec2::new(1.0, strip)
        };
        let inner = (half - strips).max(Vec2::splat(1e-3));
        // of that, as much as an upright box can hold if it is rotated, and all if not
        let ([w, h], [cos, sin]) = (inner.get(), own.rot.map(f32::abs));
        let fits = (w / (cos * w + sin * h)).min(h / (sin * w + cos * h));
        let (middle, inner) = (own.apply(area.center()), inner * fits);

        self.transforms.push(Transform {
            whole: Bounds::new(middle - inner, middle + inner).intersect(own.whole),
            round: [middle.x(), middle.y(), half.x(), half.y()],
            radius: Corners::new(a, b, c, d),
            round_rot: own.rot,
            // an own one has a size, unlike what is not in any
            around: if own.round == Transform::IDENTITY.round {
                0
            } else {
                transform
            },
            ..own
        });
        self.transforms.len() as u32 - 1
    }

    /// Where in `layers` a layer's content or thumbs go, made if it is not there yet.
    pub(super) fn layer(&mut self, layer: u16, thumbs: bool) -> usize {
        let at = layer as usize * 2 + usize::from(thumbs);
        if self.layers.len() <= at {
            self.layers.resize_with(at + 1, Layer::default);
        }
        self.used = self.used.max(at + 1);
        at
    }
}

// Looking targets up, for input.
impl Scene {
    pub fn target(&self, id: NodeId) -> Option<&Target> {
        let at = *self.slot_target.get(id.index as usize)?;
        self.targets
            .get(at as usize)
            .filter(|target| target.id == id)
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

    /// Whether the clips of `transform`, round ones included, leave a point of the window.
    #[inline]
    fn seen(&self, transform: &Transform, point: Vec2) -> bool {
        transform.whole.contains(point)
            || transform.clip.contains(point)
                && successors(Some(transform), |clip| {
                    (clip.around != 0).then(|| &self.transforms[clip.around as usize])
                })
                .all(|clip| clip.in_round(point))
    }

    /// Whether `cursor` is on the target, from what the target holds alone.
    #[inline]
    pub fn hit(&self, target: &Target, cursor: Vec2) -> bool {
        let transform = &self.transforms[target.transform as usize];
        let local = transform.invert(cursor);
        self.seen(transform, cursor) && target.clip.contains(local) && target.area.contains(local)
    }
}
