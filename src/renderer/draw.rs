use crate::{
    elements::{Element, NodeId, layout::GridLayout},
    gpu::{FrameElementProperties, Gpu, ImageItem, Layer},
    renderer::render_tree::RenderTree,
    utils::{Color, Size, Vec2},
};

fn intersect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

fn overlaps(clip: [f32; 4], pos: Vec2, size: Vec2) -> bool {
    pos.x() < clip[2]
        && pos.x() + size.x() > clip[0]
        && pos.y() < clip[3]
        && pos.y() + size.y() > clip[1]
}

impl RenderTree {
    pub fn draw(&mut self) -> bool {
        let window = Vec2::new(self.window[0] as f32, self.window[1] as f32);
        let Some(mut gpu) = self.gpu.take() else {
            return false;
        };
        self.run_on_draw();

        let roots = std::mem::take(&mut self.roots);
        let mut layers = Vec::new();
        for _ in 0..3 {
            layers.clear();
            self.thumbs.clear();
            self.again = false;
            for &root in &roots {
                let (w, h, off) = self.sizes(root);
                let (cw, ch) = self.want(root);
                let size = Vec2::new(w.resolve(window.x(), cw), h.resolve(window.y(), ch));
                let clip = [0.0, 0.0, window.x(), window.y()];
                self.collect(root, off, size, clip, 0, &mut layers, &mut gpu);
            }
            if !self.again {
                break;
            }
        }
        if !self.thumbs.is_empty() {
            layers.push(Layer {
                rects: std::mem::take(&mut self.thumbs),
                ..Default::default()
            });
        }
        self.roots = roots;

        let drawn = gpu.draw(layers);
        self.gpu = Some(gpu);
        drawn
    }

    fn sizes(&self, id: NodeId) -> (Size, Size, Vec2) {
        match &self.node(id).element {
            Element::Frame(f) => (f.geometry.width, f.geometry.height, f.geometry.offset),
            Element::Label(f) => (f.geometry.width, f.geometry.height, f.geometry.offset),
            Element::Vertical(l) => (l.geometry.width, l.geometry.height, Vec2::new(0.0, 0.0)),
            Element::Horizontal(l) => (l.geometry.width, l.geometry.height, Vec2::new(0.0, 0.0)),
            Element::OnDraw(l) => (l.geometry.width, l.geometry.height, Vec2::new(0.0, 0.0)),
            Element::Grid(l) => (l.geometry.width, l.geometry.height, Vec2::new(0.0, 0.0)),
        }
    }

    fn grid_size(&self, l: &GridLayout, children: &[NodeId]) -> Vec2 {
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

    /// What an element asks for: Px as is, Auto from its content, Fill counts as 0.
    fn want(&self, id: NodeId) -> (f32, f32) {
        let (w, h, _) = self.sizes(id);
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
        (pick(w, auto.x()), pick(h, auto.y()))
    }

    fn content_size(&self, id: NodeId) -> Vec2 {
        let node = self.node(id);

        if let Element::Grid(l) = &node.element {
            return self.grid_size(l, &node.children);
        }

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
            let gaps = gap * node.children.len().saturating_sub(1) as f32;
            if vertical {
                h += gaps;
            } else {
                w += gaps;
            }
        }
        Vec2::new(w, h)
    }

    fn collect(
        &mut self,
        id: NodeId,
        pos: Vec2,
        size: Vec2,
        clip: [f32; 4],
        parent_layer: u16,
        layers: &mut Vec<Layer>,
        gpu: &mut Gpu,
    ) {
        if !self.node(id).element.visible() {
            return;
        }

        // children are never below their parent
        let layer = parent_layer.max(self.node(id).element.geometry().layer);
        let on_screen = overlaps(clip, pos, size);
        if layers.len() <= layer as usize {
            layers.resize_with(layer as usize + 1, Layer::default);
        }
        let out = &mut layers[layer as usize];

        let layout = match &mut self.node_mut(id).element {
            Element::Frame(f) => {
                f.geometry.pos = pos;
                f.geometry.size = size;

                if on_screen {
                    let mut rect = f.to_rect();
                    rect.clip = clip;
                    out.rects.push(rect);

                    let radius = f.effective_radius();
                    if let Some(t) = &mut f.texture {
                        if t.id.is_none() {
                            t.id = gpu.load_image(&t.texture, t.size.x() as u32, t.size.y() as u32);
                        }
                        if let Some(image) = t.id {
                            out.images.push(ImageItem {
                                id: image.0,
                                pos: pos.get(),
                                size: size.get(),
                                radius,
                                clip,
                            });
                        }
                    }
                }
                None
            }
            Element::Label(f) => {
                f.geometry.pos = pos;
                f.geometry.size = size;
                if on_screen {
                    let mut item = f.to_item();
                    item.clip = clip;
                    out.texts.push(item);
                }
                None
            }
            Element::Vertical(l) => {
                l.geometry.pos = pos;
                l.geometry.size = size;
                Some((true, l.gap))
            }
            Element::Horizontal(l) => {
                l.geometry.pos = pos;
                l.geometry.size = size;
                Some((false, l.gap))
            }
            Element::Grid(l) => {
                l.geometry.pos = pos;
                l.geometry.size = size;
                None
            }
            _ => None,
        };

        let children = std::mem::take(&mut self.node_mut(id).children);

        let mut share = 0.0;
        if let Some((vertical, gap)) = layout {
            let mut left = if vertical { size.y() } else { size.x() };
            left -= gap * children.len().saturating_sub(1) as f32;
            let mut fills = 0;
            for &c in &children {
                let (w, h, _) = self.sizes(c);
                let (cw, ch) = self.want(c);
                match if vertical { h } else { w } {
                    Size::Px(v) => left -= v,
                    Size::Auto => left -= if vertical { ch } else { cw },
                    Size::Fill => fills += 1,
                }
            }
            share = (left / fills.max(1) as f32).max(0.0);
        }

        let (scroll, scrollable) = {
            let g = self.node_mut(id).element.geometry_mut();
            if g.scrollable {
                g.scroll = g.scroll.min((g.content - size.y()).max(0.0));
            }
            (g.scroll, g.scrollable)
        };
        let mut bottom = pos.y();
        // children of a scroll area are cut off at its edges
        let child_clip = if scrollable {
            intersect(
                clip,
                [pos.x(), pos.y(), pos.x() + size.x(), pos.y() + size.y()],
            )
        } else {
            clip
        };

        let mut cursor = 0.0;

        let grid = match &self.node(id).element {
            Element::Grid(l) => Some((l.columns_for(size.x()), l.gap)),
            _ => None,
        };

        if let Some((cols, gap)) = grid {
            let cell_w = ((size.x() - gap * (cols - 1) as f32) / cols as f32).max(0.0);
            let mut y = 0.0;
            for row in children.chunks(cols) {
                let row_h = row.iter().map(|&c| self.want(c).1).fold(0.0, f32::max);
                for (i, &c) in row.iter().enumerate() {
                    let (w, h, _) = self.sizes(c);
                    let (cw, ch) = self.want(c);
                    let s = Vec2::new(w.resolve(cell_w, cw), h.resolve(row_h, ch));
                    let p = Vec2::new(pos.x() + i as f32 * (cell_w + gap), pos.y() + y);
                    self.collect(c, p, s, child_clip, layer, layers, gpu);
                }
                y += row_h + gap;
            }
            let needed = (y - gap).max(0.0);
            if self.sizes(id).1 == Size::Auto && (needed - size.y()).abs() > 0.5 {
                self.again = true;
            }
        } else {
            for &c in &children {
                let (w, h, off) = self.sizes(c);
                let (cw, ch) = self.want(c);
                let (p, s) = match layout {
                    None => (
                        Vec2::new(pos.x() + off.x(), pos.y() + off.y() - scroll),
                        Vec2::new(
                            w.resolve((size.x() - off.x()).max(0.0), cw),
                            h.resolve((size.y() - off.y()).max(0.0), ch),
                        ),
                    ),
                    Some((true, gap)) => {
                        let s = Vec2::new(w.resolve(size.x(), cw), h.resolve(share, ch));
                        let p = Vec2::new(pos.x(), pos.y() + cursor);
                        cursor += s.y() + gap;
                        (p, s)
                    }
                    Some((false, gap)) => {
                        let s = Vec2::new(w.resolve(share, cw), h.resolve(size.y(), ch));
                        let p = Vec2::new(pos.x() + cursor, pos.y());
                        cursor += s.x() + gap;
                        (p, s)
                    }
                };
                bottom = bottom.max(p.y() + s.y());
                if scrollable {
                    self.node_mut(id).element.geometry_mut().content = bottom - pos.y() + scroll;
                }
                self.collect(c, p, s, child_clip, layer, layers, gpu);
            }
        }

        if scrollable {
            let g = self.node_mut(id).element.geometry_mut();
            let max = (g.content - g.size.y()).max(0.0);
            if g.scroll > max {
                g.scroll = max;
                self.again = true;
            }
        }

        if scrollable {
            if let Some([x, y, w, h]) = self.node(id).element.geometry().thumb() {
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

        self.node_mut(id).children = children;
    }
}
