use crate::{
    elements::{Element, NodeId, layout::GridLayout},
    renderer::render_tree::RenderTree,
    utils::{Size, Vec2},
};

#[derive(Clone, Copy)]
/// How a node places its children. `Free` children sit at their own offset,
/// `Stack` lays them out in a row or column with a gap, `Grid` in equal columns.
pub(super) enum Flow {
    Free,
    Stack { vertical: bool, gap: f32 },
    Grid { cols: usize, gap: f32 },
}

impl RenderTree {
    /// The width, height and offset a node asks for. Only frames and labels have an offset, layouts are always placed by their parent.
    pub(super) fn sizes(&self, id: NodeId) -> (Size, Size, Vec2) {
        let element = &self.node(id).element;
        let g = element.geometry();
        let offset = match element {
            Element::Frame(_) | Element::Label(_) => g.offset,
            _ => Vec2::ZERO,
        };
        (g.width, g.height, offset)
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
            Size::Fill => 0.0,
            Size::Auto => a,
        };
        let want = (pick(w, auto.x()), pick(h, auto.y()));
        node.want.set(Some(want));
        want
    }

    /// The size each `Fill` child gets along the stack direction: what is left after
    /// the gaps and the fixed (`Px` and `Auto`) children, split evenly.
    pub(super) fn share(&self, children: &[NodeId], vertical: bool, gap: f32, size: Vec2) -> f32 {
        let mut left = if vertical { size.y() } else { size.x() };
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
            }
        }
        // never negative, and no divide by zero without `Fill` children
        (left / fills.max(1) as f32).max(0.0)
    }

    /// The natural size of a grid: rows are as tall as their tallest cell and as wide as their cells plus gaps.
    fn grid_size(&self, l: &GridLayout, children: &[NodeId]) -> Vec2 {
        // a grid without a fixed width uses the size it got last frame to pick its column count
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
        Vec2::new(w, h)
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
            Element::Vertical(l) => Some((true, l.gap)),
            Element::Horizontal(l) => Some((false, l.gap)),
            _ => None,
        };

        let (mut w, mut h) = (0.0f32, 0.0f32);
        for &c in &node.children {
            let (cw, ch) = self.want(c);
            match layout {
                Some((true, _)) => {
                    h += ch;
                    w = w.max(cw);
                }
                Some((false, _)) => {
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
        if let Some((vertical, gap)) = layout {
            // gaps sit between children, so one less than the children
            let gaps = gap * node.children.len().saturating_sub(1) as f32;
            if vertical {
                h += gaps;
            } else {
                w += gaps;
            }
        }
        Vec2::new(w, h)
    }
}
