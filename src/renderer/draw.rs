use crate::{
    elements::{Element, NodeId},
    gpu::{Gpu, ImageItem, Layer},
    renderer::render_tree::RenderTree,
    utils::{Size, Vec2},
};

fn intersect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

impl RenderTree {
    pub fn draw(&mut self) -> bool {
        let window = Vec2::new(self.window[0] as f32, self.window[1] as f32);
        let Some(mut gpu) = self.gpu.take() else {
            return false;
        };
        self.run_on_draw();

        let mut layers = Vec::new();
        let roots = std::mem::take(&mut self.roots);
        for &root in &roots {
            let (w, h, off) = self.sizes(root);
            let size = Vec2::new(w.resolve(window.x()), h.resolve(window.y()));
            let clip = [0.0, 0.0, window.x(), window.y()];
            self.collect(root, off, size, clip, 0, &mut layers, &mut gpu);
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
        }
    }

    fn collect(
        &mut self,
        id: NodeId,
        pos: Vec2,
        size: Vec2,
        clip: [f32; 4],
        parent_layer: u8,
        layers: &mut Vec<Layer>,
        gpu: &mut Gpu,
    ) {
        if !self.node(id).element.visible() {
            return;
        }

        // children are never below their parent
        let layer = parent_layer.max(self.node(id).element.geometry().layer);
        if layers.len() <= layer as usize {
            layers.resize_with(layer as usize + 1, Layer::default);
        }
        let out = &mut layers[layer as usize];

        let layout = match &mut self.node_mut(id).element {
            Element::Frame(f) => {
                f.geometry.pos = pos;
                f.geometry.size = size;
                let mut rect = f.to_rect();
                rect.clip = clip;
                out.rects.push(rect);

                let radius = f.style.radius;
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
                None
            }
            Element::Label(f) => {
                f.geometry.pos = pos;
                f.geometry.size = size;
                let mut item = f.to_item();
                item.clip = clip;
                out.texts.push(item);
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
                match if vertical { h } else { w } {
                    Size::Px(v) => left -= v,
                    Size::Fill => fills += 1,
                }
            }
            share = (left / fills.max(1) as f32).max(0.0);
        }

        let (scroll, scrollable) = {
            let g = self.node(id).element.geometry();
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
        for &c in &children {
            let (w, h, off) = self.sizes(c);
            let (p, s) = match layout {
                None => (
                    Vec2::new(pos.x() + off.x(), pos.y() + off.y() - scroll),
                    Vec2::new(w.resolve(size.x()), h.resolve(size.y())),
                ),
                Some((true, gap)) => {
                    let s = Vec2::new(w.resolve(size.x()), h.resolve(share));
                    let p = Vec2::new(pos.x(), pos.y() + cursor);
                    cursor += s.y() + gap;
                    (p, s)
                }
                Some((false, gap)) => {
                    let s = Vec2::new(w.resolve(share), h.resolve(size.y()));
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

        self.node_mut(id).children = children;
    }
}
