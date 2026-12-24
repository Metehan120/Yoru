//! Measuring: how big a node wants to be.

use std::borrow::Cow;

use crate::{
    gpu::Gpu,
    raw_elements::{
        Element, ElementKind, NodeId,
        layout::{Axis, GridLayout},
        text::RawText,
    },
    renderer::nodes::{Node, Nodes},
    utils::{Size, TextAlign, Vec2},
};

/// What text is measured with, see `Nodes::wanted_size`.
pub type Measure<'a> = Option<&'a mut Gpu>;

/// The size of a text's lines: unwrapped for an `Auto` width, otherwise wrapped to its width,
/// which for `Fill` and `Percent` is the one the last layout gave it.
fn text_size(text: &RawText, gpu: Measure) -> Vec2 {
    let Some(gpu) = gpu else {
        return Vec2::ZERO;
    };
    let geometry = &text.geometry;
    let width = match geometry.width {
        Size::Px(px) => px,
        Size::Auto => f32::MAX,
        _ => geometry.size.x(),
    };
    // before its first layout, a text that will be wrapped is measured as one line
    let width = if width > 0.0 { width } else { f32::MAX };
    let mut item = text.to_item();
    item.size = [width, f32::MAX];
    if width == f32::MAX {
        item.align = TextAlign::Left;
    }
    let layout = gpu.drawn_text_layout(&item);
    Vec2::new(layout.width().ceil(), layout.height().ceil())
}

/// How the room along a stack is handed out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Share {
    /// What each `Fill` child gets.
    pub per_fill: f32,
    /// The room nobody takes, which is none if there is a `Fill` child.
    pub spare: f32,
}

impl Nodes {
    /// The size a node asks for: `Px` as is, `Fill` and `Percent` count as 0, and `Auto` is
    /// measured from the children, or for a text from its lines. Text needs `gpu` to be
    /// measured, and is empty without it.
    pub fn wanted_size(&self, id: NodeId, gpu: Measure) -> Vec2 {
        self.wanted_of(self.node(id), gpu)
    }

    /// `wanted_size` for a node already looked up.
    pub fn wanted_of(&self, node: &Node, gpu: Measure) -> Vec2 {
        if let Some((at, cached)) = node.wanted.get()
            && at == self.sizes
        {
            return cached;
        }
        let geometry = node.element.geometry();
        // children are only measured when something is `Auto`
        let content = if geometry.width == Size::Auto || geometry.height == Size::Auto {
            self.content_size(node, gpu)
        } else {
            Vec2::ZERO
        };
        let pick = |size: Size, content: f32| match size {
            Size::Px(px) => px,
            Size::Fill | Size::Percent(_) => 0.0,
            Size::Auto => content,
        };
        let wanted = Vec2::new(
            pick(geometry.width, content.x()),
            pick(geometry.height, content.y()),
        );
        node.wanted.set(Some((self.sizes, wanted)));
        wanted
    }

    /// The children that take room: all of them unless some are hidden, which take none and
    /// no gap.
    pub fn shown<'a>(&self, children: &'a [NodeId]) -> Cow<'a, [NodeId]> {
        let hidden = |id: &NodeId| !self.node(*id).element.visible();
        if children.iter().any(hidden) {
            Cow::Owned(children.iter().copied().filter(|id| !hidden(id)).collect())
        } else {
            Cow::Borrowed(children)
        }
    }

    /// Takes the children that are `shown`.
    pub fn share(
        &self,
        children: &[NodeId],
        axis: Axis,
        gap: f32,
        size: Vec2,
        mut gpu: Measure,
    ) -> Share {
        let total = axis.main(size);
        let mut left = total - gap * children.len().saturating_sub(1) as f32;
        let mut fills = 0;
        for &child in children {
            let node = self.node(child);
            let geometry = node.element.geometry();
            match axis.split(geometry.width, geometry.height).0 {
                Size::Fill => fills += 1,
                Size::Auto => left -= axis.main(self.wanted_of(node, gpu.as_deref_mut())),
                sized => left -= sized.resolve(total, 0.0),
            }
        }

        Share {
            per_fill: (left / fills.max(1) as f32).max(0.0),
            spare: if fills == 0 { left.max(0.0) } else { 0.0 },
        }
    }

    fn content_size(&self, node: &Node, mut gpu: Measure) -> Vec2 {
        match &node.element {
            Element::Text(text) => text_size(text, gpu),
            Element::Grid(grid) => self.grid_size(grid, &node.children, gpu),
            Element::Stack(stack) => {
                let children = self.shown(&node.children);
                let (mut main, mut cross) = (0.0f32, 0.0f32);
                for &child in children.iter() {
                    let wanted = self.wanted_size(child, gpu.as_deref_mut());
                    let (along, across) = stack.axis.split(wanted.x(), wanted.y());
                    main += along;
                    cross = cross.max(across);
                }
                main += stack.gap * children.len().saturating_sub(1) as f32;
                stack.axis.join(main, cross) + stack.padding.total()
            }
            _ => node.children.iter().fold(Vec2::ZERO, |size, &child| {
                let child = self.node(child);
                if !child.element.visible() {
                    return size;
                }
                size.max(
                    child.element.geometry().offset + self.wanted_of(child, gpu.as_deref_mut()),
                )
            }),
        }
    }

    fn grid_size(&self, grid: &GridLayout, children: &[NodeId], mut gpu: Measure) -> Vec2 {
        // without a fixed width, the last frame's size picks the column count
        let given = match grid.geometry.width {
            Size::Px(px) => px,
            _ => grid.geometry.size.x(),
        };
        let shown = self.shown(children);
        let children = &*shown;
        let (mut width, mut height, mut rows) = (0.0f32, 0.0f32, 0usize);
        for row in children.chunks(grid.columns_for(given)) {
            let (mut row_width, mut row_height) =
                (grid.gap * row.len().saturating_sub(1) as f32, 0.0f32);
            for &child in row {
                let wanted = self.wanted_size(child, gpu.as_deref_mut());
                row_width += wanted.x();
                row_height = row_height.max(wanted.y());
            }
            width = width.max(row_width);
            height += row_height;
            rows += 1;
        }
        height += grid.gap * rows.saturating_sub(1) as f32;
        Vec2::new(width, height) + grid.padding.total()
    }
}
