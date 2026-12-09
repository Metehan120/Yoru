//! Measuring: how big a node wants to be.

use crate::{
    raw_elements::{
        Element, NodeId,
        layout::{Axis, GridLayout},
    },
    renderer::nodes::{Node, Nodes},
    utils::{Size, Vec2},
};

/// How the room along a stack is handed out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Share {
    /// What each `Fill` child gets.
    pub per_fill: f32,
    /// The room nobody takes, which is none if there is a `Fill` child.
    pub spare: f32,
}

impl Nodes {
    /// The size a node asks for: `Px` as is, `Fill` and `Percent` count as 0, and `Auto` is
    /// measured from the children.
    pub fn wanted_size(&self, id: NodeId) -> Vec2 {
        self.wanted_of(self.node(id))
    }

    /// `wanted_size` for a node already looked up.
    pub fn wanted_of(&self, node: &Node) -> Vec2 {
        if let Some((at, cached)) = node.wanted.get()
            && at == self.sizes
        {
            return cached;
        }
        let g = node.element.geometry();
        // children are only measured when something is `Auto`
        let content = if g.width == Size::Auto || g.height == Size::Auto {
            self.content_size(node)
        } else {
            Vec2::ZERO
        };
        let pick = |size: Size, content: f32| match size {
            Size::Px(v) => v,
            Size::Fill | Size::Percent(_) => 0.0,
            Size::Auto => content,
        };
        let wanted = Vec2::new(pick(g.width, content.x()), pick(g.height, content.y()));
        node.wanted.set(Some((self.sizes, wanted)));
        wanted
    }

    pub fn share(&self, children: &[NodeId], axis: Axis, gap: f32, size: Vec2) -> Share {
        let total = axis.main(size);
        let mut left = total - gap * children.len().saturating_sub(1) as f32;
        let mut fills = 0;
        for &child in children {
            let node = self.node(child);
            let g = node.element.geometry();
            match axis.split(g.width, g.height).0 {
                Size::Fill => fills += 1,
                Size::Auto => left -= axis.main(self.wanted_of(node)),
                sized => left -= sized.resolve(total, 0.0),
            }
        }
        Share {
            per_fill: (left / fills.max(1) as f32).max(0.0),
            spare: if fills == 0 { left.max(0.0) } else { 0.0 },
        }
    }

    fn content_size(&self, node: &Node) -> Vec2 {
        match &node.element {
            Element::Grid(grid) => self.grid_size(grid, &node.children),
            Element::Stack(stack) => {
                let (mut main, mut cross) = (0.0f32, 0.0f32);
                for &child in &node.children {
                    let wanted = self.wanted_size(child);
                    let (along, across) = stack.axis.split(wanted.x(), wanted.y());
                    main += along;
                    cross = cross.max(across);
                }
                main += stack.gap * node.children.len().saturating_sub(1) as f32;
                stack.axis.join(main, cross) + stack.padding.total()
            }
            _ => node.children.iter().fold(Vec2::ZERO, |size, &child| {
                let child = self.node(child);
                size.max(child.element.geometry().offset + self.wanted_of(child))
            }),
        }
    }

    fn grid_size(&self, grid: &GridLayout, children: &[NodeId]) -> Vec2 {
        // without a fixed width, the last frame's size picks the column count
        let width = match grid.geometry.width {
            Size::Px(v) => v,
            _ => grid.geometry.size.x(),
        };
        let (mut w, mut h, mut rows) = (0.0f32, 0.0f32, 0usize);
        for row in children.chunks(grid.columns_for(width)) {
            let (mut row_w, mut row_h) = (grid.gap * row.len().saturating_sub(1) as f32, 0.0f32);
            for &child in row {
                let wanted = self.wanted_size(child);
                row_w += wanted.x();
                row_h = row_h.max(wanted.y());
            }
            w = w.max(row_w);
            h += row_h;
            rows += 1;
        }
        h += grid.gap * rows.saturating_sub(1) as f32;
        Vec2::new(w, h) + grid.padding.total()
    }
}
