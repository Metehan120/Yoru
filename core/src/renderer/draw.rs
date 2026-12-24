//! A layout pass: walks the tree, places every node and fills the scene.

use crate::{
    gpu::Gpu,
    raw_elements::{
        Element, ElementKind, NodeId,
        layout::{Align, Axis, Justify, Padding},
    },
    renderer::{
        nodes::Nodes,
        paint::reaches,
        scene::{Context, Scene},
    },
    utils::{Area, Bounds, Size, Vec2},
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
            Element::Stack(s) => Flow::Stack(Stack {
                axis: s.axis,
                gap: s.gap,
                padding: s.padding,
                align: s.align,
                justify: s.justify,
            }),
            Element::Grid(g) => Flow::Grid(Grid {
                columns: g.columns_for(size.x()),
                gap: g.gap,
                padding: g.padding,
            }),
            _ => Flow::Free,
        }
    }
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
    /// The highest layer reached by the subtree being walked.
    highest: u16,
}

/// Lays the tree out into the scene. If it does not settle, the tree stays dirty so the next
/// frame continues.
pub fn layout(nodes: &mut Nodes, scene: &mut Scene, gpu: &mut Gpu, window: Vec2) {
    nodes.dirty = false;
    let mut unsettled = false;
    for _ in 0..MAX_PASSES {
        scene.begin(window);
        let mut pass = Pass {
            nodes: &mut *nodes,
            scene: &mut *scene,
            gpu: &mut *gpu,
            unsettled: false,
            highest: 0,
        };
        pass.roots(window);
        unsettled = pass.unsettled;
        if !unsettled {
            break;
        }
    }

    scene.finish();
    nodes.dirty = unsettled;
}

/// Whether an element's size was measured at another width than the `size` it is given now, and
/// depends on that width.
fn is_stale(element: &Element, size: Vec2) -> bool {
    let g = element.geometry();
    if g.size.x() == size.x() {
        return false;
    }
    match element {
        // only an `Auto` grid measures itself, and only its width picks the columns
        Element::Grid(_) => {
            (g.width == Size::Auto || g.height == Size::Auto) && !matches!(g.width, Size::Px(_))
        }
        // a text wrapped to the width it is given was measured with the last one
        Element::Text(_) => {
            g.height == Size::Auto && matches!(g.width, Size::Fill | Size::Percent(_))
        }
        _ => false,
    }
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
            let g = node.element.geometry();
            let wanted = self.nodes.wanted_of(node, Some(self.gpu));
            let size = g.resolve(window, window, wanted);
            self.visit(id, Area::new(g.offset, size), context);
        }
    }

    /// Places a node at `area`, paints it, and does the same for everything inside it.
    fn visit(&mut self, id: NodeId, area: Area, mut context: Context) {
        let node = self.nodes.node_mut(id);
        if !node.element.visible() {
            return;
        }

        // 1. the node gets its place
        let is_frame = matches!(node.element, Element::Frame(_));
        let flow = Flow::of(&node.element, area.size);
        let stale = is_stale(&node.element, area.size);

        let g = node.element.geometry_mut();
        (g.pos, g.size) = (area.pos, area.size);
        let g = *g;
        if stale {
            self.nodes.forget_sizes();
            self.unsettled = true;
        }

        // 2. it is painted
        // a layer counts from the parent's, so moving a node moves what is inside it
        context.layer = context.layer.saturating_add(g.layer);
        if g.rotation != 0.0 {
            self.scene.rotate(&mut context, area, g.rotation);
        }
        let node = self.nodes.node_mut(id);
        self.scene.paint(id, &mut node.element, context, self.gpu);

        // 3. its children are placed and painted
        // taken out so the tree can be borrowed while walking them
        let children = std::mem::take(&mut node.children);
        // this node's subtree is measured on its own, and then counts towards its parent's
        let outside = std::mem::replace(&mut self.highest, context.layer);

        let mut inner = context;
        // children draw over a frame, its image included
        inner.layer = inner.layer.saturating_add(is_frame as u16);
        if g.scrolls() || g.clip {
            inner.clip = context.clip.intersect(area.bounds());
        }
        let parent = Parent {
            area,
            scroll: g.scroll,
            scrollable_x: g.scrollable_x,
            context: inner,
        };
        let content = match flow {
            Flow::Free => self.free(&children, parent),
            Flow::Stack(stack) => self.stack(&children, stack, parent),
            Flow::Grid(grid) => self.grid(&children, grid, parent),
        };
        self.nodes.node_mut(id).children = children;

        // 4. what depends on the size of the content
        // an `Auto` grid sized itself from the last frame
        if matches!(flow, Flow::Grid(_))
            && g.height == Size::Auto
            && (content.y() - area.size.y()).abs() > 0.5
        {
            self.unsettled = true;
        }
        if g.scrolls() {
            self.finish_scroll(id, content, context);
        }

        self.highest = self.highest.max(outside);
    }

    /// Keeps the scroll of a node inside its new content, and paints its scrollbars.
    fn finish_scroll(&mut self, id: NodeId, content: Vec2, context: Context) {
        let g = self.nodes.node_mut(id).element.geometry_mut();
        g.content = content;
        // only here, as the content of the last layout says nothing about where this one ends
        let scroll = g.clamped_scroll(g.scroll);
        if scroll != g.scroll {
            g.scroll = scroll;
            self.unsettled = true;
        }

        let over = Context {
            layer: self.highest,
            ..context
        };
        self.scene.push_thumb(id, g, over);
    }

    /// Culled children are skipped with their whole subtree.
    fn child(&mut self, id: NodeId, area: Area, context: Context) {
        if reaches(&self.nodes.node(id).element, context.clip, area) {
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
            let g = node.element.geometry();
            let room = (size - g.offset).max(Vec2::ZERO);
            let wanted = self.nodes.wanted_of(node, Some(self.gpu));
            let child = Area::new(g.offset, g.resolve(size, room, wanted));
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
            let g = node.element.geometry();
            let wanted = self.nodes.wanted_of(node, Some(self.gpu));
            let (main_asked, cross_asked) = axis.split(g.width, g.height);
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
                let g = node.element.geometry();
                let wanted = self.nodes.wanted_of(node, Some(self.gpu));
                let child = g.resolve(room, room, wanted);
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
