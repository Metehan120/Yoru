use crate::{
    elements::{
        Element, NodeId,
        layout::{Align, GridLayout, Justify, Padding},
    },
    renderer::render_tree::RenderTree,
    utils::{Size, Vec2},
};

#[derive(Clone, Copy)]
/// How a node places its children. `Free` children sit at their own offset,
/// `Stack` lays them out in a row or column, `Grid` in equal columns.
pub(super) enum Flow {
    Free,
    Stack(Stack),
    Grid {
        cols: usize,
        gap: f32,
        padding: Padding,
    },
}

/// The settings of a row or column.
#[derive(Clone, Copy)]
pub(super) struct Stack {
    pub vertical: bool,
    pub gap: f32,
    pub padding: Padding,
    pub align: Align,
    pub justify: Justify,
}

impl RenderTree {
    /// The width, height and offset a node asks for. The offset only counts in a `Free` parent.
    pub(super) fn sizes(&self, id: NodeId) -> (Size, Size, Vec2) {
        let g = self.node(id).element.geometry();
        (g.width, g.height, g.offset)
    }

    /// The size a node asks for: `Px` as is, `Fill` counts as 0 and `Auto` is measured from
    /// the children. Cached on the node, the cache is cleared by `invalidate`.
    pub(crate) fn want(&self, id: NodeId) -> (f32, f32) {
        // cached by `mark`/`invalidate`
        let node = self.node(id);
        if let Some(cached) = node.want.get() {
            return cached;
        }
        let (w, h, _) = self.sizes(id);
        // children are only measured when something is `Auto`
        let auto = if w == Size::Auto || h == Size::Auto {
            self.content_size(id)
        } else {
            Vec2::ZERO
        };
        let pick = |s: Size, a: f32| match s {
            Size::Px(v) => v,
            Size::Fill | Size::Percent(_) => 0.0,
            Size::Auto => a,
        };
        let want = (pick(w, auto.x()), pick(h, auto.y()));
        node.want.set(Some(want));
        want
    }

    /// The size each `Fill` child gets along the stack direction: what is left after
    /// the gaps and the sized (`Px`, `Auto` and `Percent`) children, split evenly. The second value is
    /// the room nobody takes, which `Justify` places: none if there is a `Fill` child.
    pub(super) fn share(
        &self,
        children: &[NodeId],
        vertical: bool,
        gap: f32,
        size: Vec2,
    ) -> (f32, f32) {
        let total = if vertical { size.y() } else { size.x() };
        let mut left = total;
        // gaps come off first
        left -= gap * children.len().saturating_sub(1) as f32;
        let mut fills = 0;
        for &c in children {
            let (w, h, _) = self.sizes(c);
            let (cw, ch) = self.want(c);
            // only the size along the stack direction matters here
            match if vertical { h } else { w } {
                Size::Px(v) => left -= v,
                Size::Auto => left -= if vertical { ch } else { cw },
                Size::Fill => fills += 1,
                s @ Size::Percent(_) => left -= s.resolve(total, 0.0),
            }
        }
        // never negative, and no divide by zero without `Fill` children
        let share = (left / fills.max(1) as f32).max(0.0);
        (share, if fills == 0 { left.max(0.0) } else { 0.0 })
    }

    /// The natural size of a grid: rows are as tall as their tallest cell and as wide as their cells plus gaps.
    fn grid_size(&self, l: &GridLayout, children: &[NodeId]) -> Vec2 {
        // a grid without a fixed width uses the size it got last frame to pick its column count
        // (`columns_for` takes the padding off itself)
        let width = match l.geometry.width {
            Size::Px(v) => v,
            _ => l.geometry.size.x(),
        };
        let cols = l.columns_for(width);

        let (mut w, mut h, mut rows) = (0.0f32, 0.0f32, 0usize);
        for row in children.chunks(cols) {
            let (mut rw, mut rh) = (0.0f32, 0.0f32);
            for &c in row {
                let (cw, ch) = self.want(c);
                rw += cw;
                rh = rh.max(ch);
            }
            rw += l.gap * row.len().saturating_sub(1) as f32;
            w = w.max(rw);
            h += rh;
            rows += 1;
        }
        h += l.gap * rows.saturating_sub(1) as f32;
        let padding = l.padding.total();
        Vec2::new(w + padding.x(), h + padding.y())
    }

    /// The size of a node's children, used to resolve `Auto`. A stack adds along its direction and takes the
    /// largest across it. A free node takes the farthest `offset + size`.
    fn content_size(&self, id: NodeId) -> Vec2 {
        let node = self.node(id);

        if let Element::Grid(l) = &node.element {
            return self.grid_size(l, &node.children);
        }

        // stacks add up along their direction, everything else is free placement
        let layout = match &node.element {
            Element::Vertical(l) => Some((true, l.gap, l.padding)),
            Element::Horizontal(l) => Some((false, l.gap, l.padding)),
            _ => None,
        };

        let (mut w, mut h) = (0.0f32, 0.0f32);
        for &c in &node.children {
            let (cw, ch) = self.want(c);
            match layout {
                Some((true, ..)) => {
                    h += ch;
                    w = w.max(cw);
                }
                Some((false, ..)) => {
                    w += cw;
                    h = h.max(ch);
                }
                None => {
                    let off = self.sizes(c).2;
                    w = w.max(off.x() + cw);
                    h = h.max(off.y() + ch);
                }
            }
        }
        if let Some((vertical, gap, padding)) = layout {
            // gaps sit between children, so one less than the children
            let gaps = gap * node.children.len().saturating_sub(1) as f32;
            if vertical {
                h += gaps;
            } else {
                w += gaps;
            }
            w += padding.total().x();
            h += padding.total().y();
        }
        Vec2::new(w, h)
    }
}
