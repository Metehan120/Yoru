use crate::{
    elements::{
        Element, NodeId,
        frame::{Fit, Frame},
        layout::{Align, Justify, Padding},
    },
    gpu::{FrameElementProperties, Gpu, ImageItem, Layer, Transform},
    renderer::{
        layout::{Flow, Stack},
        render_tree::{RenderTree, Target},
    },
    utils::{Color, Corners, Size, Vec2},
};

/// What one layout pass writes into: the per-layer draw lists and the GPU, which is needed to upload images on first use.
struct Canvas<'a> {
    layers: &'a mut Vec<Layer>,
    /// How many of `layers` this pass has reached. Any past it are left over from the last frame.
    used: usize,
    gpu: &'a mut Gpu,
    /// The transform of what is being collected.
    transform: u32,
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

/// Where an image goes in a box of `size`: its offset in the box, its size, and the part of
/// `region` (`[x, y, width, height]` in image pixels) that is shown there.
pub(super) fn fit_image(fit: Fit, size: Vec2, region: [f32; 4]) -> (Vec2, Vec2, [f32; 4]) {
    let [x, y, w, h] = region;
    if fit == Fit::Stretch || w <= 0.0 || h <= 0.0 || size.x() <= 0.0 || size.y() <= 0.0 {
        return (Vec2::ZERO, size, region);
    }
    let (across, down) = (size.x() / w, size.y() / h);
    if fit == Fit::Contain {
        let scale = across.min(down);
        let inner = Vec2::new(w * scale, h * scale);
        let offset = Vec2::new((size.x() - inner.x()) / 2.0, (size.y() - inner.y()) / 2.0);
        return (offset, inner, region);
    }
    let scale = across.max(down);
    let (seen_w, seen_h) = (size.x() / scale, size.y() / scale);
    let crop = [
        x + (w - seen_w) / 2.0,
        y + (h - seen_h) / 2.0,
        seen_w,
        seen_h,
    ];
    (Vec2::ZERO, size, crop)
}

/// The `[left, top, right, bottom]` a node itself can draw in: its box, widened by its shadow.
fn extent(element: &Element, pos: Vec2, size: Vec2) -> [f32; 4] {
    let (x, y) = (pos.x(), pos.y());
    let own = [x, y, x + size.x(), y + size.y()];
    let Element::Frame(Frame { style, .. }) = element else {
        return own;
    };
    let Some(shadow) = style.shadow else {
        return own;
    };
    let (dx, dy, blur) = (shadow.offset.x(), shadow.offset.y(), shadow.blur.max(0.0));
    [
        own[0].min(own[0] + dx - blur),
        own[1].min(own[1] + dy - blur),
        own[2].max(own[2] + dx + blur),
        own[3].max(own[3] + dy + blur),
    ]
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
            let drawn = gpu.draw(&self.cache, &self.transforms);
            self.gpu = Some(gpu);
            return drawn;
        }

        self.dirty = false;
        // roots are taken out so `collect` can borrow the tree mutably while walking them
        let roots = std::mem::take(&mut self.roots);
        // last frame's lists are filled again, so a rebuild does not allocate them anew
        let mut layers = std::mem::take(&mut self.cache);
        let mut used = 0;
        // a later pass fixes what depended on sizes that changed in the one before
        for _ in 0..3 {
            layers.iter_mut().for_each(Layer::clear);
            self.thumbs.clear();
            self.targets.clear();
            self.transforms.clear();
            self.transforms.push(Transform::IDENTITY);
            self.again = false;
            let mut canvas = Canvas {
                layers: &mut layers,
                gpu: &mut gpu,
                used: 0,
                transform: 0,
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
            used = canvas.used;
            if !self.again {
                break;
            }
        }
        // thumbs go in a layer of their own after all others, so no content can cover a scrollbar
        if !self.thumbs.is_empty() {
            if layers.len() == used {
                layers.push(Layer::default());
            }
            // swapped, so both lists keep their room
            std::mem::swap(&mut layers[used].rects, &mut self.thumbs);
            used += 1;
        }
        layers.truncate(used);
        self.roots = roots;

        // layout did not settle in three passes: stay dirty so the next frame continues
        self.dirty = self.again;
        // layers are kept for clean frames after being drawn
        let drawn = gpu.draw(&layers, &self.transforms);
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
        canvas.used = canvas.used.max(layer as usize + 1);
        let out = &mut canvas.layers[layer as usize];
        let transform = canvas.transform;

        let flow = match &mut self.node_mut(id).element {
            Element::Frame(f) => {
                f.geometry.pos = pos;
                f.geometry.size = size;

                // the shadow can be on screen while the frame is not, and goes in first to be under it
                if let Some(mut shadow) = f.to_shadow() {
                    let blur = shadow.border;
                    let from = Vec2::new(shadow.pos.x() - blur, shadow.pos.y() - blur);
                    let grown = Vec2::new(size.x() + 2.0 * blur, size.y() + 2.0 * blur);
                    if overlaps(clip, from, grown) {
                        shadow.clip = clip;
                        shadow.transform = transform;
                        out.rects.push(shadow);
                    }
                }

                if on_screen {
                    let mut rect = f.to_rect();
                    rect.clip = clip;
                    rect.transform = transform;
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
                            let (offset, shown, source) = fit_image(t.fit, size, t.region());
                            out.images.push(ImageItem {
                                id: image.id.0,
                                pos: [pos.x() + offset.x(), pos.y() + offset.y()],
                                size: shown.get(),
                                source,
                                tint: t.tint,
                                pixelated: t.pixelated,
                                radius,
                                clip,
                                transform,
                            });
                        }
                    }
                }
                Flow::Free
            }
            Element::Text(f) => {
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
                            f.look(),
                        );
                        let own = [pos.x(), pos.y(), pos.x() + size.x(), pos.y() + size.y()];
                        let bounds = intersect(clip, own);
                        for [x, y, w, h] in layout.rects(from, to) {
                            let mut mark = Frame::new(Size::Px(w), Size::Px(h), f.selection_color);
                            mark.geometry.pos = Vec2::new(pos.x() + x, pos.y() + y);
                            mark.geometry.size = Vec2::new(w, h);
                            let mut rect = mark.to_rect();
                            rect.clip = bounds;
                            rect.transform = transform;
                            out.rects.push(rect);
                        }
                    }
                    let mut item = f.to_item();
                    item.clip = clip;
                    item.transform = transform;
                    out.texts.push(item);
                }
                Flow::Free
            }
            Element::Vertical(l) => {
                l.geometry.pos = pos;
                l.geometry.size = size;
                Flow::Stack(Stack {
                    vertical: true,
                    gap: l.gap,
                    padding: l.padding,
                    align: l.align,
                    justify: l.justify,
                })
            }
            Element::Horizontal(l) => {
                l.geometry.pos = pos;
                l.geometry.size = size;
                Flow::Stack(Stack {
                    vertical: false,
                    gap: l.gap,
                    padding: l.padding,
                    align: l.align,
                    justify: l.justify,
                })
            }
            Element::Grid(l) => {
                l.geometry.pos = pos;
                l.geometry.size = size;
                Flow::Grid {
                    cols: l.columns_for(size.x()),
                    gap: l.gap,
                    padding: l.padding,
                }
            }
            _ => Flow::Free,
        };

        // only what can take input is kept, and only if it is visible on screen
        let element = &self.node(id).element;
        if on_screen && (element.interactive() || element.geometry().scrollable) {
            self.targets.insert(
                id,
                Target {
                    layer,
                    clip,
                    transform,
                },
            );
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
        // from here on `clip` is in this node's unrotated space
        let outer = canvas.transform;
        let rotation = self.node(id).element.geometry().rotation;
        let mut clip = clip;
        if rotation != 0.0 {
            let center = [pos.x() + size.x() / 2.0, pos.y() + size.y() / 2.0];
            let mut own = self.transforms[outer as usize].rotated(center, rotation);
            if outer == 0 {
                own.clip = clip;
            }
            clip = Transform::IDENTITY
                .rotated(center, rotation)
                .local_bounds(clip);
            canvas.transform = self.transforms.len() as u32;
            self.transforms.push(own);
        }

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
                g.scroll = g.scroll.min(g.content - size.y()).max(0.0);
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
            Flow::Grid { cols, gap, padding } => self.collect_grid(
                id, &children, cols, gap, padding, pos, size, child_clip, layer, canvas,
            ),
            Flow::Stack(stack) => self.collect_flow(
                id,
                &children,
                Some(stack),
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
            self.push_thumb(id, clip, canvas.transform);
        }

        canvas.transform = outer;
        // put the children back
        self.node_mut(id).children = children;
    }

    /// Whether a child can be seen inside the clip, counting its shadow and own rotation.
    fn reaches(&self, id: NodeId, clip: [f32; 4], pos: Vec2, size: Vec2) -> bool {
        let element = &self.node(id).element;
        let mut area = extent(element, pos, size);
        let rotation = element.geometry().rotation;
        if rotation != 0.0 {
            let center = [pos.x() + size.x() / 2.0, pos.y() + size.y() / 2.0];
            area = Transform::IDENTITY.rotated(center, rotation).bounds(area);
        }
        let [l, t, r, b] = area;
        overlaps(clip, Vec2::new(l, t), Vec2::new(r - l, b - t))
    }

    /// Places children in equal-width columns, rows as tall as their tallest cell.
    fn collect_grid(
        &mut self,
        id: NodeId,
        children: &[NodeId],
        cols: usize,
        gap: f32,
        padding: Padding,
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
        let outer_h = size.y();
        let (pos, size) = padding.inside(pos, size);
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
                let p = Vec2::new(pos.x() + i as f32 * (cell_w + gap), pos.y() + y - scroll);
                // outside the clip nothing of the child can be seen, so it is skipped with its whole
                // subtree; its place was already counted above, so siblings and `content` stay right
                if self.reaches(c, clip, p, s) {
                    self.collect(c, p, s, clip, layer, canvas);
                }
            }
            y += row_h + gap;
        }
        // an `Auto` height grid sized itself from last frame, so repeat if its content ended up another height
        let needed = (y - gap).max(0.0) + padding.total().y();
        if scrollable {
            self.node_mut(id).element.geometry_mut().content = needed;
        }
        if self.sizes(id).1 == Size::Auto && (needed - outer_h).abs() > 0.5 {
            self.again = true;
        }
    }

    /// Places children of a `Stack` (row or column) or of a `Free` node (each at its own offset).
    /// For scroll areas, children are shifted by the scroll and `content` is updated to the bottom of the last child.
    fn collect_flow(
        &mut self,
        id: NodeId,
        children: &[NodeId],
        stack: Option<Stack>,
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
        let padding = stack.map_or(Padding::ZERO, |s| s.padding);
        let (pos, size) = padding.inside(pos, size);
        let justify = stack.map_or(Justify::Start, |s| s.justify);
        // `share` walks every child and only `justify` and `Fill` children need it, so with
        // `Start` it waits for the first `Fill`
        let measure = |tree: &Self| {
            stack.map_or((0.0, 0.0), |s| {
                tree.share(children, s.vertical, s.gap, size)
            })
        };
        let mut shared = (justify != Justify::Start).then(|| measure(self));
        let spare = shared.map_or(0.0, |(_, spare)| spare);
        // where the first child starts, and what is added to the gap between children
        let (mut cursor, spread) = match justify {
            Justify::Start => (0.0, 0.0),
            Justify::Center => (spare / 2.0, 0.0),
            Justify::End => (spare, 0.0),
            Justify::SpaceBetween => (0.0, spare / children.len().saturating_sub(1).max(1) as f32),
        };
        // how far across the stack a child moves, given the room it leaves
        let across = match stack.map_or(Align::Start, |s| s.align) {
            Align::Start => 0.0,
            Align::Center => 0.5,
            Align::End => 1.0,
        };
        // `bottom` tracks the lowest child edge, which is the scrollable content height
        let mut bottom = pos.y();
        for &c in children {
            let (w, h, off) = self.sizes(c);
            let (cw, ch) = self.want(c);
            let share = match stack {
                Some(s) if (if s.vertical { h } else { w }) == Size::Fill => {
                    shared.get_or_insert_with(|| measure(self)).0
                }
                _ => 0.0,
            };
            let (p, s) = match stack {
                // free node: the child sits at its offset, shifted up by the scroll
                None => (
                    Vec2::new(pos.x() + off.x(), pos.y() + off.y() - scroll),
                    Vec2::new(
                        w.resolve_in(size.x(), (size.x() - off.x()).max(0.0), cw),
                        h.resolve_in(size.y(), (size.y() - off.y()).max(0.0), ch),
                    ),
                ),
                // column: stacked downward, `cursor` is the distance used so far
                Some(Stack {
                    vertical: true,
                    gap,
                    ..
                }) => {
                    let s = Vec2::new(w.resolve(size.x(), cw), h.resolve_in(size.y(), share, ch));
                    let x = pos.x() + (size.x() - s.x()) * across;
                    let p = Vec2::new(x, pos.y() + cursor - scroll);
                    cursor += s.y() + gap + spread;
                    (p, s)
                }
                // row: stacked rightward
                Some(Stack { gap, .. }) => {
                    let s = Vec2::new(w.resolve_in(size.x(), share, cw), h.resolve(size.y(), ch));
                    let y = pos.y() + (size.y() - s.y()) * across;
                    let p = Vec2::new(pos.x() + cursor, y - scroll);
                    cursor += s.x() + gap + spread;
                    (p, s)
                }
            };
            // measured from the stack's line, so alignment across a row does not count as content
            let end = match stack {
                Some(Stack {
                    vertical: false, ..
                }) => pos.y() - scroll + s.y(),
                _ => p.y() + s.y(),
            };
            bottom = bottom.max(end);
            if scrollable {
                // scroll is added back since children were moved up by it
                let content = bottom - pos.y() + scroll + padding.total().y();
                self.node_mut(id).element.geometry_mut().content = content;
            }
            // outside the clip nothing of the child can be seen, so it is skipped with its whole
            // subtree; its place was already counted above, so siblings and `content` stay right
            if self.reaches(c, clip, p, s) {
                self.collect(c, p, s, clip, layer, canvas);
            }
        }
    }

    /// Adds a scrollbar thumb to its own list, drawn above every layer so content can never cover it.
    fn push_thumb(&mut self, id: NodeId, clip: [f32; 4], transform: u32) {
        let Some([x, y, w, h]) = self.node(id).element.geometry().thumb() else {
            return;
        };
        self.thumbs.push(FrameElementProperties {
            pos: Vec2::new(x, y),
            size: Vec2::new(w, h),
            color: Color::rgba(255, 255, 255, 90),
            radius: Corners::all(w / 2.0),
            clip,
            border: 0.0,
            border_color: Color::rgba(0, 0, 0, 0),
            color2: Color::rgba(255, 255, 255, 90),
            grad_dir: Vec2::ZERO,
            shape: 0.0,
            transform,
        });
    }
}
