//! A layout pass: walks the tree, places every node and fills the scene.

use crate::{
    elements::{
        Element, NodeId,
        layout::{Axis, Justify, Padding},
    },
    gpu::Gpu,
    renderer::{
        nodes::Nodes,
        paint::{Context, Scene, reaches},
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
    Grid {
        columns: usize,
        gap: f32,
        padding: Padding,
    },
}

#[derive(Clone, Copy)]
struct Stack {
    axis: Axis,
    gap: f32,
    padding: Padding,
    align: crate::elements::layout::Align,
    justify: Justify,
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
            Element::Grid(g) => Flow::Grid {
                columns: g.columns_for(size.x()),
                gap: g.gap,
                padding: g.padding,
            },
            _ => Flow::Free,
        }
    }
}

/// What the children of one node are placed against.
#[derive(Clone, Copy)]
struct Parent {
    area: Area,
    scroll: f32,
    context: Context,
}

struct Pass<'a> {
    nodes: &'a mut Nodes,
    scene: &'a mut Scene,
    gpu: &'a mut Gpu,
    unsettled: bool,
}

/// Lays the tree out into the scene. If it does not settle, the tree stays dirty so the next
/// frame continues.
pub(crate) fn layout(nodes: &mut Nodes, scene: &mut Scene, gpu: &mut Gpu, window: Vec2) {
    nodes.dirty = false;
    let mut unsettled = false;
    for _ in 0..MAX_PASSES {
        scene.begin();
        let mut pass = Pass {
            nodes: &mut *nodes,
            scene: &mut *scene,
            gpu: &mut *gpu,
            unsettled: false,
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
            let wanted = self.nodes.wanted_of(node);
            let size = g.resolve(window, window, wanted);
            self.visit(id, Area::new(g.offset, size), context);
        }
    }

    fn visit(&mut self, id: NodeId, area: Area, mut context: Context) {
        let node = self.nodes.node_mut(id);
        // cleaned before the visibility check, so hidden nodes do not stay dirty
        node.clean();
        if !node.element.visible() {
            return;
        }
        let is_grid = matches!(node.element, Element::Grid(_));
        let flow = Flow::of(&node.element, area.size);
        let g = node.element.geometry_mut();
        // a grid measures itself from its previous size
        let regrid = is_grid && g.size != area.size;
        (g.pos, g.size) = (area.pos, area.size);
        if g.scrollable {
            g.scroll = g.scroll.min(g.content - area.size.y()).max(0.0);
        }
        let g = *g;

        context.layer = context.layer.max(g.layer);
        if g.rotation != 0.0 {
            self.scene.rotate(&mut context, area, g.rotation);
        }
        if regrid {
            self.nodes.forget_sizes(id);
            self.unsettled = true;
        }
        let node = self.nodes.node_mut(id);
        self.scene.paint(id, &mut node.element, context, self.gpu);
        // taken out so the tree can be borrowed while walking them
        let children = std::mem::take(&mut node.children);

        let mut inner = context;
        if g.scrollable || g.clip {
            inner.clip = context.clip.intersect(area.bounds());
        }
        let parent = Parent {
            area,
            scroll: g.scroll,
            context: inner,
        };
        let content = match flow {
            Flow::Free => self.free(&children, parent),
            Flow::Stack(stack) => self.stack(&children, stack, parent),
            Flow::Grid {
                columns,
                gap,
                padding,
            } => {
                let content = self.grid(&children, columns, gap, padding, parent);
                // an `Auto` grid sized itself from the last frame
                if g.height == Size::Auto && (content - area.size.y()).abs() > 0.5 {
                    self.unsettled = true;
                }
                content
            }
        };

        let node = self.nodes.node_mut(id);
        node.children = children;
        if g.scrollable {
            let g = node.element.geometry_mut();
            g.content = content;
            if g.scroll > g.max_scroll() {
                g.scroll = g.max_scroll();
                self.unsettled = true;
            }
            self.scene.push_thumb(g, context);
        }
    }

    /// Culled children are skipped with their whole subtree.
    fn child(&mut self, id: NodeId, area: Area, context: Context) {
        if reaches(&self.nodes.node(id).element, context.clip, area) {
            self.visit(id, area, context);
        }
    }

    /// Returns the height of the content, as do `stack` and `grid`.
    fn free(&mut self, children: &[NodeId], parent: Parent) -> f32 {
        let Area { pos, size } = parent.area;
        let scrolled = Vec2::new(0.0, parent.scroll);
        let mut bottom = 0.0f32;
        for &id in children {
            let node = self.nodes.node(id);
            let g = node.element.geometry();
            let room = (size - g.offset).max(Vec2::ZERO);
            let child = Area::new(g.offset, g.resolve(size, room, self.nodes.wanted_of(node)));
            bottom = bottom.max(child.end().y());
            self.child(id, child.translate(pos - scrolled), parent.context);
        }
        bottom.max(parent.scroll)
    }

    fn stack(&mut self, children: &[NodeId], stack: Stack, parent: Parent) -> f32 {
        let Stack {
            axis, gap, padding, ..
        } = stack;
        let (pos, size) = padding.inside(parent.area.pos, parent.area.size);
        // `share` walks every child, so it waits until `justify` or a `Fill` child needs it
        let mut shared =
            (stack.justify != Justify::Start).then(|| self.nodes.share(children, axis, gap, size));
        let spare = shared.map_or(0.0, |share| share.spare);
        let (mut cursor, spread) = match stack.justify {
            Justify::Start => (0.0, 0.0),
            Justify::Center => (spare / 2.0, 0.0),
            Justify::End => (spare, 0.0),
            Justify::SpaceBetween => (0.0, spare / children.len().saturating_sub(1).max(1) as f32),
        };
        let (_, cross_size) = axis.split(size.x(), size.y());

        let mut bottom = 0.0f32;
        for &id in children {
            let node = self.nodes.node(id);
            let g = node.element.geometry();
            let wanted = self.nodes.wanted_of(node);
            let (main_asked, cross_asked) = axis.split(g.width, g.height);
            let (main_wanted, cross_wanted) = axis.split(wanted.x(), wanted.y());
            let fill = match main_asked {
                Size::Fill => {
                    shared
                        .get_or_insert_with(|| self.nodes.share(children, axis, gap, size))
                        .per_fill
                }
                _ => 0.0,
            };
            let main = main_asked.resolve_in(axis.main(size), fill, main_wanted);
            let cross = cross_asked.resolve(cross_size, cross_wanted);
            let at = axis.join(cursor, (cross_size - cross) * stack.align.factor());
            let child = axis.join(main, cross);
            cursor += main + gap + spread;

            // alignment across a row does not count as content
            let top = if axis == Axis::Vertical { at.y() } else { 0.0 };
            bottom = bottom.max(top + child.y() - parent.scroll);
            let at = pos + at - Vec2::new(0.0, parent.scroll);
            self.child(id, Area::new(at, child), parent.context);
        }
        bottom + parent.scroll + padding.total().y()
    }

    fn grid(
        &mut self,
        children: &[NodeId],
        columns: usize,
        gap: f32,
        padding: Padding,
        parent: Parent,
    ) -> f32 {
        let (pos, size) = padding.inside(parent.area.pos, parent.area.size);
        let cell = ((size.x() - gap * (columns - 1) as f32) / columns as f32).max(0.0);
        let mut y = 0.0;
        for row in children.chunks(columns) {
            let height = row
                .iter()
                .map(|&id| self.nodes.wanted_size(id).y())
                .fold(0.0, f32::max);
            for (column, &id) in row.iter().enumerate() {
                let node = self.nodes.node(id);
                let g = node.element.geometry();
                let wanted = self.nodes.wanted_of(node);
                let room = Vec2::new(cell, height);
                let child = g.resolve(room, room, wanted);
                let at = pos + Vec2::new(column as f32 * (cell + gap), y - parent.scroll);
                self.child(id, Area::new(at, child), parent.context);
            }
            y += height + gap;
        }
        (y - gap).max(0.0) + padding.total().y()
    }
}
