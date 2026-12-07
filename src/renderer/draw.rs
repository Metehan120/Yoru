use crate::{
    elements::{Element, NodeId, frame::Frame},
    gpu::{FrameElementProperties, Gpu, ImageItem, Layer},
    renderer::{
        layout::Flow,
        render_tree::{RenderTree, Target},
    },
    utils::{Color, Size, Vec2},
};

/// What one layout pass writes into: the per-layer draw lists and the GPU, which is needed to upload images on first use.
struct Canvas<'a> {
    layers: &'a mut Vec<Layer>,
    gpu: &'a mut Gpu,
}

/// The overlap of two `[left, top, right, bottom]` rectangles. Used to narrow the clip as we go down into scroll areas.
fn intersect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

/// True if a rectangle touches the clip. Anything outside is laid out but not emitted.
fn overlaps(clip: [f32; 4], pos: Vec2, size: Vec2) -> bool {
    pos.x() < clip[2]
        && pos.x() + size.x() > clip[0]
        && pos.y() < clip[3]
        && pos.y() + size.y() > clip[1]
}

impl RenderTree {
    /// Draws a frame. Hooks run first. If nothing is dirty the last frame's layers are sent to the GPU again,
    /// which skips layout completely. Otherwise the tree is laid out (up to three passes, see `again`),
    /// the scrollbar thumbs are added as a top layer, and the result is cached for the next clean frame.
    pub fn draw(&mut self) -> bool {
        let window = self.size();
        if self.gpu.is_none() {
            return false;
        }
        // hooks run while the GPU is still in the tree, so they can measure text
        self.run_on_draw();
        self.run_updates();
        // the GPU is taken out so it can be passed down through `Canvas` while the tree is borrowed mutably
        let Some(mut gpu) = self.gpu.take() else {
            return false;
        };

        // clean frame: nothing changed, so the previous layers are still correct
        if !self.is_dirty() {
            let drawn = gpu.draw(&self.cache);
            self.gpu = Some(gpu);
            return drawn;
        }

        self.dirty = false;
        // roots are taken out so `collect` can borrow the tree mutably while walking them
        let roots = std::mem::take(&mut self.roots);
        let mut layers = Vec::new();
        // a later pass fixes what depended on sizes that changed in the one before
        for _ in 0..3 {
            layers.clear();
            self.thumbs.clear();
            self.targets.clear();
            self.again = false;
            let mut canvas = Canvas {
                layers: &mut layers,
                gpu: &mut gpu,
            };
            for &root in &roots {
                // a root is sized against the whole window and placed at its own offset
                let (w, h, off) = self.sizes(root);
                let (cw, ch) = self.want(root);
                let size = Vec2::new(w.resolve(window.x(), cw), h.resolve(window.y(), ch));
                // the clip starts as the whole window and only gets narrower below
                let clip = [0.0, 0.0, window.x(), window.y()];
                self.collect(root, off, size, clip, 0, &mut canvas);
            }
            if !self.again {
                break;
            }
        }
        // thumbs go in a layer of their own after all others, so no content can cover a scrollbar
        if !self.thumbs.is_empty() {
            layers.push(Layer {
                rects: std::mem::take(&mut self.thumbs),
                ..Default::default()
            });
        }
        self.roots = roots;

        // layout did not settle in three passes: stay dirty so the next frame continues
        self.dirty = self.again;
        // layers are kept for clean frames after being drawn
        let drawn = gpu.draw(&layers);
        self.cache = layers;
        self.gpu = Some(gpu);
        drawn
    }

    /// Stores the node's position and size and pushes what it draws (rect, image, text) into its layer.
    /// Returns how the node places its children. Off-screen nodes still get a position,
    /// because input and layout need it, but nothing is pushed for them.
    fn emit(
        &mut self,
        id: NodeId,
        pos: Vec2,
        size: Vec2,
        clip: [f32; 4],
        layer: u16,
        canvas: &mut Canvas,
    ) -> Flow {
        // off-screen nodes are still positioned, only the draw items are skipped
        let on_screen = overlaps(clip, pos, size);
        // layers are created on demand, up to the highest one used
        if canvas.layers.len() <= layer as usize {
            canvas
                .layers
                .resize_with(layer as usize + 1, Layer::default);
        }
        let out = &mut canvas.layers[layer as usize];

        let flow = match &mut self.node_mut(id).element {
            Element::Frame(f) => {
                f.geometry.pos = pos;
                f.geometry.size = size;

                if on_screen {
                    let mut rect = f.to_rect();
                    rect.clip = clip;
                    out.rects.push(rect);

                    // the image gets the frame's corner radius so it is cut to the same shape
                    let radius = f.effective_radius();
                    if let Some(t) = &mut f.texture {
                        // images are uploaded to the atlas on first use, then referenced by id
                        if t.image.is_none() {
                            t.image = canvas.gpu.load_image(
                                &t.texture,
                                t.size.x() as u32,
                                t.size.y() as u32,
                            );
                        }
                        if let Some(image) = &t.image {
                            out.images.push(ImageItem {
                                id: image.id.0,
                                pos: pos.get(),
                                size: size.get(),
                                radius,
                                clip,
                            });
                        }
                    }
                }
                Flow::Free
            }
            Element::Label(f) => {
                f.geometry.pos = pos;
                f.geometry.size = size;
                if on_screen {
                    // the selection goes in as rects of the same layer, which draw under its text
                    if let Some((from, to)) = f.selected_range() {
                        let layout = canvas.gpu.text_layout(
                            &f.text,
                            f.style.font_size,
                            size.x(),
                            f.align,
                            f.style.font,
                        );
                        let own = [pos.x(), pos.y(), pos.x() + size.x(), pos.y() + size.y()];
                        let bounds = intersect(clip, own);
                        for [x, y, w, h] in layout.rects(from, to) {
                            let mut mark = Frame::new(Size::Px(w), Size::Px(h), f.selection_color);
                            mark.geometry.pos = Vec2::new(pos.x() + x, pos.y() + y);
                            mark.geometry.size = Vec2::new(w, h);
                            let mut rect = mark.to_rect();
                            rect.clip = bounds;
                            out.rects.push(rect);
                        }
                    }
                    let mut item = f.to_item();
                    item.clip = clip;
                    out.texts.push(item);
                }
                Flow::Free
            }
            Element::Vertical(l) => {
                l.geometry.pos = pos;
                l.geometry.size = size;
                Flow::Stack {
                    vertical: true,
                    gap: l.gap,
                }
            }
            Element::Horizontal(l) => {
                l.geometry.pos = pos;
                l.geometry.size = size;
                Flow::Stack {
                    vertical: false,
                    gap: l.gap,
                }
            }
            Element::Grid(l) => {
                l.geometry.pos = pos;
                l.geometry.size = size;
                Flow::Grid {
                    cols: l.columns_for(size.x()),
                    gap: l.gap,
                }
            }
            _ => Flow::Free,
        };

        // only what can take input is kept, and only if it is visible on screen
        let element = &self.node(id).element;
        if on_screen && (element.interactive() || element.geometry().scrollable) {
            self.targets.insert(id, Target { layer, clip });
        }
        flow
    }

    /// Lays out one node and recurses into its children. The flags are cleared on the way
    /// (before the visibility check, so hidden nodes do not stay dirty). A child is never below its
    /// parent's layer, and the clip is narrowed at scroll areas and `clip` frames. A pass is repeated
    /// (`again`) when something it relied on, like a grid's size or a scroll position, changed during the pass.
    fn collect(
        &mut self,
        id: NodeId,
        pos: Vec2,
        size: Vec2,
        clip: [f32; 4],
        parent_layer: u16,
        canvas: &mut Canvas,
    ) {
        self.node(id).clean();
        if !self.node(id).element.visible() {
            return;
        }

        // a child is never below its parent
        let layer = parent_layer.max(self.node(id).element.geometry().layer);
        // a grid sizes itself from its previous size, so a change needs another pass
        let element = &self.node(id).element;
        if matches!(element, Element::Grid(_)) && element.geometry().size.get() != size.get() {
            self.invalidate(id);
            self.again = true;
        }
        let flow = self.emit(id, pos, size, clip, layer, canvas);
        // children are taken out so the tree can be borrowed mutably while recursing
        let children = std::mem::take(&mut self.node_mut(id).children);

        let (scrollable, clips) = {
            let g = self.node_mut(id).element.geometry_mut();
            if g.scrollable {
                // keep the offset valid if the content got shorter or the area taller
                g.scroll = g.scroll.min((g.content - size.y()).max(0.0));
            }
            (g.scrollable, g.clip)
        };
        // scroll areas and `clip` frames cut their children off at their own edges
        let child_clip = if scrollable || clips {
            intersect(
                clip,
                [pos.x(), pos.y(), pos.x() + size.x(), pos.y() + size.y()],
            )
        } else {
            clip
        };

        match flow {
            Flow::Grid { cols, gap } => self.collect_grid(
                id, &children, cols, gap, pos, size, child_clip, layer, canvas,
            ),
            Flow::Stack { vertical, gap } => self.collect_flow(
                id,
                &children,
                Some((vertical, gap)),
                pos,
                size,
                child_clip,
                layer,
                canvas,
            ),
            Flow::Free => {
                self.collect_flow(id, &children, None, pos, size, child_clip, layer, canvas)
            }
        }

        if scrollable {
            let g = self.node_mut(id).element.geometry_mut();
            let max = (g.content - g.size.y()).max(0.0);
            let clamped = g.scroll > max;
            if clamped {
                g.scroll = max;
            }
            self.again |= clamped;
            self.push_thumb(id, clip);
        }

        // put the children back
        self.node_mut(id).children = children;
    }

    /// Places children in equal-width columns, rows as tall as their tallest cell.
    fn collect_grid(
        &mut self,
        id: NodeId,
        children: &[NodeId],
        cols: usize,
        gap: f32,
        pos: Vec2,
        size: Vec2,
        clip: [f32; 4],
        layer: u16,
        canvas: &mut Canvas,
    ) {
        // every column is the same width
        let cell_w = ((size.x() - gap * (cols - 1) as f32) / cols as f32).max(0.0);
        let mut y = 0.0;
        for row in children.chunks(cols) {
            // a row is as tall as its tallest cell
            let row_h = row.iter().map(|&c| self.want(c).1).fold(0.0, f32::max);
            for (i, &c) in row.iter().enumerate() {
                let (w, h, _) = self.sizes(c);
                let (cw, ch) = self.want(c);
                let s = Vec2::new(w.resolve(cell_w, cw), h.resolve(row_h, ch));
                let p = Vec2::new(pos.x() + i as f32 * (cell_w + gap), pos.y() + y);
                // outside the clip nothing of the child can be seen, so it is skipped with its whole
                // subtree; its place was already counted above, so siblings and `content` stay right
                if overlaps(clip, p, s) {
                    self.collect(c, p, s, clip, layer, canvas);
                }
            }
            y += row_h + gap;
        }
        // an `Auto` height grid sized itself from last frame, so repeat if its content ended up another height
        let needed = (y - gap).max(0.0);
        if self.sizes(id).1 == Size::Auto && (needed - size.y()).abs() > 0.5 {
            self.again = true;
        }
    }

    /// Places children of a `Stack` (row or column) or of a `Free` node (each at its own offset).
    /// For scroll areas, children are shifted by the scroll and `content` is updated to the bottom of the last child.
    fn collect_flow(
        &mut self,
        id: NodeId,
        children: &[NodeId],
        stack: Option<(bool, f32)>,
        pos: Vec2,
        size: Vec2,
        clip: [f32; 4],
        layer: u16,
        canvas: &mut Canvas,
    ) {
        let (scroll, scrollable) = {
            let g = self.node(id).element.geometry();
            (g.scroll, g.scrollable)
        };
        // space each `Fill` child gets, only needed in a stack
        let share = stack.map_or(0.0, |(vertical, gap)| {
            self.share(children, vertical, gap, size)
        });

        let mut cursor = 0.0;
        // `bottom` tracks the lowest child edge, which is the scrollable content height
        let mut bottom = pos.y();
        for &c in children {
            let (w, h, off) = self.sizes(c);
            let (cw, ch) = self.want(c);
            let (p, s) = match stack {
                // free node: the child sits at its offset, shifted up by the scroll
                None => (
                    Vec2::new(pos.x() + off.x(), pos.y() + off.y() - scroll),
                    Vec2::new(
                        w.resolve((size.x() - off.x()).max(0.0), cw),
                        h.resolve((size.y() - off.y()).max(0.0), ch),
                    ),
                ),
                // column: stacked downward, `cursor` is the distance used so far
                Some((true, gap)) => {
                    let s = Vec2::new(w.resolve(size.x(), cw), h.resolve(share, ch));
                    let p = Vec2::new(pos.x(), pos.y() + cursor);
                    cursor += s.y() + gap;
                    (p, s)
                }
                // row: stacked rightward
                Some((false, gap)) => {
                    let s = Vec2::new(w.resolve(share, cw), h.resolve(size.y(), ch));
                    let p = Vec2::new(pos.x() + cursor, pos.y());
                    cursor += s.x() + gap;
                    (p, s)
                }
            };
            bottom = bottom.max(p.y() + s.y());
            if scrollable {
                // scroll is added back since children were moved up by it
                self.node_mut(id).element.geometry_mut().content = bottom - pos.y() + scroll;
            }
            // outside the clip nothing of the child can be seen, so it is skipped with its whole
            // subtree; its place was already counted above, so siblings and `content` stay right
            if overlaps(clip, p, s) {
                self.collect(c, p, s, clip, layer, canvas);
            }
        }
    }

    /// Adds a scrollbar thumb to its own list, drawn above every layer so content can never cover it.
    fn push_thumb(&mut self, id: NodeId, clip: [f32; 4]) {
        let Some([x, y, w, h]) = self.node(id).element.geometry().thumb() else {
            return;
        };
        self.thumbs.push(FrameElementProperties {
            pos: Vec2::new(x, y),
            size: Vec2::new(w, h),
            color: Color::rgba(255, 255, 255, 90),
            radius: w / 2.0,
            clip,
            border: 0.0,
            border_color: Color::rgba(0, 0, 0, 0),
            color2: Color::rgba(255, 255, 255, 90),
            grad_dir: Vec2::ZERO,
            shape: 0.0,
        });
    }
}
