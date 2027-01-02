//! A layout pass: walks the tree, places every node and fills the scene.

use std::iter::successors;

use crate::{
    gpu::{Gpu, Transform},
    raw_elements::{
        Element, ElementKind, NodeId,
        layout::{Align, Axis, Justify, Padding},
    },
    renderer::{
        nodes::Nodes,
        paint::reaches,
        scene::{Context, Scene},
    },
    utils::{Area, Bounds, Corners, Size, Vec2},
};

/// A grid or a scroll position can only be settled by laying out again.
const MAX_PASSES: usize = 3;

/// How a node places its children.
#[derive(Clone, Copy)]
enum Flow {
    /// Each child at its own offset.
    Free,
    Stack(Stack),
    Grid(Grid),
}

#[derive(Clone, Copy)]
struct Stack {
    axis: Axis,
    gap: f32,
    padding: Padding,
    align: Align,
    justify: Justify,
}

#[derive(Clone, Copy)]
struct Grid {
    columns: usize,
    gap: f32,
    padding: Padding,
}

impl Flow {
    fn of(element: &Element, size: Vec2) -> Self {
        match element {
            Element::Stack(stack) => Flow::Stack(Stack {
                axis: stack.axis,
                gap: stack.gap,
                padding: stack.padding,
                align: stack.align,
                justify: stack.justify,
            }),
            Element::Grid(grid) => Flow::Grid(Grid {
                columns: grid.columns_for(size.x()),
                gap: grid.gap,
                padding: grid.padding,
            }),
            _ => Flow::Free,
        }
    }
}

/// The inside of a rounded frame: its box, its corners and how wide its border is.
type Rounded = (Area, Corners, f32);

/// Whether a corner of `area` is in what a corner of the frame cuts off. One that leaves the frame
/// altogether is let out.
fn pokes_out((inner, radius, border): Rounded, area: Area) -> bool {
    let (start, end) = (area.pos - inner.pos, inner.end() - area.end());
    // how far each corner of `area` is inside the frame, with the radius of that corner
    [
        (start.x(), start.y(), radius.top_left),
        (end.x(), start.y(), radius.top_right),
        (end.x(), end.y(), radius.bottom_right),
        (start.x(), end.y(), radius.bottom_left),
    ]
    .into_iter()
    .any(|(x, y, r)| {
        let (dx, dy) = (r - x, r - y);
        dx > 0.0 && dy > 0.0 && x >= -border && y >= -border && dx * dx + dy * dy > r * r
    })
}

/// What the children of one node are placed against.
#[derive(Clone, Copy)]
struct Parent {
    area: Area,
    scroll: Vec2,
    scrollable_x: bool,
    context: Context,
}

struct Pass<'a> {
    nodes: &'a mut Nodes,
    scene: &'a mut Scene,
    gpu: &'a mut Gpu,
    unsettled: bool,
    /// Something was measured at another width than it got, so the sizes of this pass are not final.
    stale: bool,
    /// The highest layer reached by the subtree being walked.
    highest: u16,
    /// The corners of a `round_clip` frame around that does not clip itself, which what clips in
    /// it is cut at.
    under: Option<Rounded>,
    /// The node to scroll into view and everything it is in, from the inside out. Empty without one.
    path: &'a [NodeId],
    /// Where that node is, once the walk got to it.
    revealed: Option<Area>,
    /// Whether it goes to the top of the view, and not just into it.
    top: bool,
}

/// Lays the tree out into the scene. If it does not settle, the tree stays dirty so the next
/// frame continues.
pub fn layout(nodes: &mut Nodes, scene: &mut Scene, gpu: &mut Gpu, window: Vec2) {
    nodes.dirty = false;
    let mut unsettled = false;
    let reveal = nodes.reveal.filter(|&(id, _)| nodes.contains(id));
    let top = reveal.is_some_and(|(_, top)| top);
    let path: Vec<NodeId> =
        successors(reveal.map(|(id, _)| id), |&id| nodes.node(id).parent).collect();
    for _ in 0..MAX_PASSES {
        scene.begin(window);
        let mut pass = Pass {
            nodes: &mut *nodes,
            scene: &mut *scene,
            gpu: &mut *gpu,
            unsettled: false,
            stale: false,
            highest: 0,
            under: None,
            path: &path,
            revealed: None,
            top,
        };
        pass.roots(window);
        unsettled = pass.unsettled;
        if !unsettled {
            break;
        }
    }

    scene.finish();
    nodes.dirty = unsettled;
    if !unsettled {
        nodes.reveal = None;
    }
}

/// The scroll that brings `id` into view in the nearest node around it that scrolls. Nothing is
/// drawn or scrolled: only the way from there to `id` is walked, as everything else is culled.
pub fn scroll_for(nodes: &mut Nodes, gpu: &mut Gpu, id: NodeId, top: bool) -> Option<Vec2> {
    nodes.get(id)?;
    let mut path = vec![id];
    let around = loop {
        let parent = nodes.node(*path.last()?).parent?;
        if nodes.node(parent).element.geometry().scrolls() {
            break parent;
        }
        path.push(parent);
    };
    let view = *nodes.node(around).element.geometry();

    let mut scene = Scene::default();
    let mut revealed = None;
    for _ in 0..MAX_PASSES {
        scene.begin(Vec2::ZERO);
        let mut pass = Pass {
            nodes: &mut *nodes,
            scene: &mut scene,
            gpu: &mut *gpu,
            unsettled: false,
            stale: false,
            highest: 0,
            under: None,
            path: &path,
            revealed: None,
            top,
        };
        // far from everything, so nothing reaches into it
        let nowhere = Vec2::splat(-1e9);
        let context = Context {
            clip: Bounds::new(nowhere, nowhere),
            layer: 0,
            transform: 0,
        };
        pass.visit(around, view.area(), context);
        let unsettled = pass.unsettled;
        revealed = pass.revealed;
        // shorter content can have moved it
        nodes.node_mut(around).element.geometry_mut().scroll = view.scroll;
        if !unsettled {
            break;
        }
    }
    let geometry = nodes.node(around).element.geometry();
    Some(geometry.scroll_by(into_view(revealed?, view.area(), top)).0)
}

/// Whether an element's size was measured at another width than the `size` it is given now, and
/// depends on that width.
fn is_stale(element: &Element, size: Vec2) -> bool {
    let geometry = element.geometry();
    if geometry.size.x() == size.x() {
        return false;
    }
    match element {
        // only an `Auto` grid measures itself, and only its width picks the columns
        Element::Grid(_) => {
            (geometry.width == Size::Auto || geometry.height == Size::Auto)
                && !matches!(geometry.width, Size::Px(_))
        }
        // a text wrapped to the width it is given was measured with the last one
        Element::Text(_) => {
            geometry.height == Size::Auto && matches!(geometry.width, Size::Fill | Size::Percent(_))
        }
        _ => false,
    }
}

/// How far to scroll so that `target` is inside `view`, as little as it takes. What is larger than
/// the view is shown from its start, and with `top` everything is, vertically.
fn into_view(target: Area, view: Area, top: bool) -> Vec2 {
    let (start, end) = (target.pos - view.pos, target.end() - view.end());
    let along = |start: f32, end: f32, top: bool| {
        let by = if top || start < 0.0 || end > start {
            start
        } else {
            end.max(0.0)
        };
        // positions far down are rounded, and correcting that would never end
        if by.abs() < 0.5 { 0.0 } else { by }
    };
    Vec2::new(
        along(start.x(), end.x(), false),
        along(start.y(), end.y(), top),
    )
}

/// Where the first child of a stack starts, and the room added between two children.
fn justified(justify: Justify, spare: f32, children: usize) -> (f32, f32) {
    match justify {
        Justify::Start => (0.0, 0.0),
        Justify::Center => (spare / 2.0, 0.0),
        Justify::End => (spare, 0.0),
        Justify::SpaceBetween => (0.0, spare / children.saturating_sub(1).max(1) as f32),
    }
}

// The walk: one node, then its children.
impl Pass<'_> {
    fn roots(&mut self, window: Vec2) {
        let context = Context {
            clip: Bounds::new(Vec2::ZERO, window),
            layer: 0,
            transform: 0,
        };
        for i in 0..self.nodes.roots.len() {
            let id = self.nodes.roots[i];
            let node = self.nodes.node(id);
            let geometry = node.element.geometry();
            let wanted = self.nodes.wanted_of(node, Some(self.gpu));
            let size = geometry.resolve(window, window, wanted);
            self.visit(id, Area::new(geometry.offset, size), context);
        }
    }

    /// Places a node at `area`, paints it, and does the same for everything inside it.
    fn visit(&mut self, id: NodeId, area: Area, mut context: Context) {
        let node = self.nodes.node_mut(id);
        if !node.element.visible() {
            return;
        }

        if self.path.first() == Some(&id) {
            self.revealed = Some(area);
        }

        // 1. the node gets its place
        let (is_frame, round_clip) = match &node.element {
            Element::Frame(frame) => (true, frame.round_clip),
            _ => (false, false),
        };
        let flow = Flow::of(&node.element, area.size);
        let stale = is_stale(&node.element, area.size);

        let geometry = node.element.geometry_mut();
        (geometry.pos, geometry.size) = (area.pos, area.size);
        let geometry = *geometry;
        if stale {
            self.nodes.forget_sizes();
            self.stale = true;
            self.unsettled = true;
        }

        // 2. it is painted
        // a layer counts from the parent's, so moving a node moves what is inside it
        context.layer = context.layer.saturating_add(geometry.layer);
        if geometry.rotation != 0.0 {
            self.scene.rotate(&mut context, area, geometry.rotation);
        }
        // what clips inside a rounded frame and sticks into its corners is cut at them, itself
        // included. One that is turned has its corners elsewhere
        let clips = geometry.scrolls() || geometry.clip;
        let above = self.under.filter(|_| geometry.rotation == 0.0);
        if let Some(around) = above
            && clips
            && pokes_out(around, area)
        {
            context.transform = self.scene.round(context.transform, around.0, around.1);
        }
        let node = self.nodes.node_mut(id);
        self.scene.paint(id, &mut node.element, context, self.gpu);
        if self.nodes.ring == Some(id) {
            let color = self.nodes.ring_color(id);
            let element = &self.nodes.node(id).element;
            self.scene.ring(element, color, context);
        }
        let node = self.nodes.node_mut(id);

        // 3. its children are placed and painted
        // taken out so the tree can be borrowed while walking them
        let children = std::mem::take(&mut node.children);
        // this node's subtree is measured on its own, and then counts towards its parent's
        let outside = std::mem::replace(&mut self.highest, context.layer);

        let mut inner = context;
        // children draw over a frame, its image included
        inner.layer = inner.layer.saturating_add(is_frame as u16);
        // only looked up for the few that have it
        let round = round_clip
            .then(|| match &self.nodes.node(id).element {
                Element::Frame(frame) => Some(frame.round_inside()),
                _ => None,
            })
            .flatten();
        let outer_under = self.under;
        if clips {
            inner.clip = context.clip.intersect(area.bounds());
            // carried by the transform from here on
            self.under = None;
            if let Some((border, radius)) = round {
                let area = area.expand(-border);
                inner.clip = context.clip.intersect(area.bounds());
                inner.transform = self.scene.round(inner.transform, area, radius);
                // the edges of a rotated one cross pixels, and need room to fade out in
                if self.scene.transforms[inner.transform as usize].rot != Transform::IDENTITY.rot {
                    inner.clip = context.clip.intersect(area.expand(1.0).bounds());
                }
            }
        } else {
            self.under = round
                .map(|(border, radius)| (area.expand(-border), radius, border))
                .or(above);
        }
        let parent = Parent {
            area,
            scroll: geometry.scroll,
            scrollable_x: geometry.scrollable_x,
            context: inner,
        };
        let content = match flow {
            Flow::Free => self.free(&children, parent),
            Flow::Stack(stack) => self.stack(&children, stack, parent),
            Flow::Grid(grid) => self.grid(&children, grid, parent),
        };
        self.nodes.node_mut(id).children = children;
        self.under = outer_under;

        // 4. what depends on the size of the content
        // an `Auto` grid sized itself from the last frame
        if matches!(flow, Flow::Grid(_))
            && geometry.height == Size::Auto
            && (content.y() - area.size.y()).abs() > 0.5
        {
            self.unsettled = true;
        }
        if geometry.scrolls() {
            self.finish_scroll(id, content, context);
        }

        self.highest = self.highest.max(outside);
    }

    /// Keeps the scroll of a node inside its new content, and paints its scrollbars.
    fn finish_scroll(&mut self, id: NodeId, content: Vec2, context: Context) {
        let element = &mut self.nodes.node_mut(id).element;
        let (border, round) = match element {
            Element::Frame(frame) if frame.round_clip => frame.round_inside(),
            _ => (0.0, Corners::ZERO),
        };
        let geometry = element.geometry_mut();
        geometry.content = content;
        (geometry.border, geometry.round) = (border, round);
        // only here, as the content of the last layout says nothing about where this one ends, and
        // neither does a pass whose sizes are not final
        let target = self.revealed.as_mut().filter(|_| self.path.contains(&id));
        let view = geometry.area();
        let by = (target.as_ref()).map_or(Vec2::ZERO, |target| into_view(**target, view, self.top));
        let (scroll, _) = geometry.scroll_by(by);
        if scroll != geometry.scroll && !self.stale {
            // what this is in looks for the target where it will be
            if let Some(target) = target {
                target.pos = target.pos + geometry.scroll - scroll;
            }
            geometry.scroll = scroll;
            self.unsettled = true;
        }

        let over = Context {
            layer: self.highest,
            ..context
        };
        self.scene.push_thumb(id, geometry, over);
    }

    /// Culled children are skipped with their whole subtree, unless they got another width: the
    /// texts inside wrap to it, and how high they are counts towards the content. The way to a node
    /// that is scrolled into view is walked too, to find out where it is.
    fn child(&mut self, id: NodeId, area: Area, context: Context) {
        let element = &self.nodes.node(id).element;
        let geometry = element.geometry();
        let rewraps = geometry.height == Size::Auto && geometry.size.x() != area.size.x();
        if rewraps || reaches(element, context.clip, area) || self.path.contains(&id) {
            self.visit(id, area, context);
        }
    }
}

// The three flows. Each places the children and returns the size of the content.
impl Pass<'_> {
    fn free(&mut self, children: &[NodeId], parent: Parent) -> Vec2 {
        let Area { pos, size } = parent.area;
        let mut extent = Vec2::ZERO;
        for &id in children {
            let node = self.nodes.node(id);
            if !node.element.visible() {
                continue;
            }
            let geometry = node.element.geometry();
            let room = (size - geometry.offset).max(Vec2::ZERO);
            let wanted = self.nodes.wanted_of(node, Some(self.gpu));
            let child = Area::new(geometry.offset, geometry.resolve(size, room, wanted));
            extent = extent.max(child.end());
            self.child(id, child.translate(pos - parent.scroll), parent.context);
        }
        extent
    }

    fn stack(&mut self, children: &[NodeId], stack: Stack, parent: Parent) -> Vec2 {
        let Stack {
            axis, gap, padding, ..
        } = stack;
        let shown = self.nodes.shown(children);
        let children = &*shown;

        let (pos, size) = padding.inside(parent.area.pos, parent.area.size);
        let (main_size, cross_size) = axis.split(size.x(), size.y());

        // `share` walks every child, so it waits until `justify` or a `Fill` child needs it
        let mut shared = (stack.justify != Justify::Start)
            .then(|| self.nodes.share(children, axis, gap, size, Some(self.gpu)));
        let spare = shared.map_or(0.0, |share| share.spare);

        let (mut cursor, spread) = justified(stack.justify, spare, children.len());
        let mut extent = Vec2::ZERO;
        for &id in children {
            let node = self.nodes.node(id);
            let geometry = node.element.geometry();
            let wanted = self.nodes.wanted_of(node, Some(self.gpu));
            let (main_asked, cross_asked) = axis.split(geometry.width, geometry.height);
            let (main_wanted, cross_wanted) = axis.split(wanted.x(), wanted.y());

            // how big it is
            let fill = match main_asked {
                Size::Fill => {
                    let share = shared.get_or_insert_with(|| {
                        self.nodes.share(children, axis, gap, size, Some(self.gpu))
                    });
                    share.per_fill
                }
                _ => 0.0,
            };
            let main = main_asked.resolve_in(main_size, fill, main_wanted);
            let cross = cross_asked.resolve(cross_size, cross_wanted);

            // where it goes
            let mut room = cross_size - cross;
            // a child wider than a sideways scrolling column starts where it can be reached
            if axis == Axis::Vertical && parent.scrollable_x {
                room = room.max(0.0);
            }
            let at = axis.join(cursor, room * stack.align.factor());
            let area = Area::new(pos + at - parent.scroll, axis.join(main, cross));

            // alignment across the stack does not count as content
            extent = extent.max(axis.join(cursor + main, cross));
            cursor += main + gap + spread;
            self.child(id, area, parent.context);
        }
        extent + padding.total()
    }

    fn grid(&mut self, children: &[NodeId], grid: Grid, parent: Parent) -> Vec2 {
        let Grid {
            columns,
            gap,
            padding,
        } = grid;
        let shown = self.nodes.shown(children);
        let children = &*shown;

        let (pos, size) = padding.inside(parent.area.pos, parent.area.size);
        let cell = ((size.x() - gap * (columns - 1) as f32) / columns as f32).max(0.0);

        let mut y = 0.0;
        let mut right = 0.0f32;
        for row in children.chunks(columns) {
            // a row is as high as its highest child
            let height = row
                .iter()
                .map(|&id| self.nodes.wanted_size(id, Some(self.gpu)).y())
                .fold(0.0, f32::max);
            let room = Vec2::new(cell, height);

            for (column, &id) in row.iter().enumerate() {
                let node = self.nodes.node(id);
                let geometry = node.element.geometry();
                let wanted = self.nodes.wanted_of(node, Some(self.gpu));
                let child = geometry.resolve(room, room, wanted);
                let x = column as f32 * (cell + gap);
                right = right.max(x + child.x());
                let at = pos + Vec2::new(x, y) - parent.scroll;
                self.child(id, Area::new(at, child), parent.context);
            }
            y += height + gap;
        }
        Vec2::new(right, (y - gap).max(0.0)) + padding.total()
    }
}
