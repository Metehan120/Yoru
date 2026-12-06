use std::sync::Arc;

use glyphon::{
    Attrs, Buffer, Cache, Color, Family, FontSystem, Metrics, Resolution, Shaping, SwashCache,
    TextArea, TextAtlas, TextBounds, TextRenderer, Viewport,
};

#[derive(PartialEq)]
pub struct TextItem {
    pub text: Arc<String>,
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub font_size: f32,
    pub color: [f32; 4],
    pub clip: [f32; 4],
}

pub struct TextPipeline {
    fonts: FontSystem,
    swash: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    renderers: Vec<TextRenderer>,        // one per layer
    cache: Vec<Vec<(TextItem, Buffer)>>, // one per layer
}

impl TextPipeline {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let cache = Cache::new(device);
        let viewport = Viewport::new(device, &cache);
        let atlas = TextAtlas::new(device, queue, &cache, format);

        Self {
            fonts: FontSystem::new(),
            swash: SwashCache::new(),
            viewport,
            atlas,
            renderers: Vec::new(),
            cache: Vec::new(),
        }
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        layers: Vec<Vec<TextItem>>,
    ) {
        self.viewport.update(queue, Resolution { width, height });
        self.atlas.trim();

        while self.renderers.len() < layers.len() {
            let renderer = TextRenderer::new(&mut self.atlas, device, Default::default(), None);
            self.renderers.push(renderer);
        }
        self.cache.resize_with(layers.len(), Vec::new);

        for (layer, items) in layers.into_iter().enumerate() {
            let cache = &mut self.cache[layer];
            cache.truncate(items.len());

            // reshape only the texts that changed
            for (i, item) in items.into_iter().enumerate() {
                if cache.get(i).is_some_and(|(old, _)| *old == item) {
                    continue;
                }

                let metrics = Metrics::new(item.font_size, item.font_size * 1.25);
                let mut buffer = Buffer::new(&mut self.fonts, metrics);
                buffer.set_size(Some(item.size[0]), Some(item.size[1]));
                buffer.set_text(
                    &item.text,
                    &Attrs::new().family(Family::SansSerif),
                    Shaping::Advanced,
                    None,
                );
                buffer.shape_until_scroll(&mut self.fonts, false);

                if i < cache.len() {
                    cache[i] = (item, buffer);
                } else {
                    cache.push((item, buffer));
                }
            }

            let areas = cache.iter().map(|(item, buffer)| {
                let [x, y] = item.pos;
                let [w, h] = item.size;
                let [r, g, b, a] = item.color.map(|c| (c * 255.0).round() as u8);

                TextArea {
                    buffer,
                    left: x,
                    top: y,
                    scale: 1.0,
                    bounds: TextBounds {
                        left: (x as i32).max(item.clip[0] as i32),
                        top: (y as i32).max(item.clip[1] as i32),
                        right: ((x + w) as i32).min(item.clip[2] as i32).max(x as i32),
                        bottom: ((y + h) as i32).min(item.clip[3] as i32).max(y as i32),
                    },
                    default_color: Color::rgba(r, g, b, a),
                    custom_glyphs: &[],
                }
            });

            self.renderers[layer]
                .prepare(
                    device,
                    queue,
                    &mut self.fonts,
                    &mut self.atlas,
                    &self.viewport,
                    areas,
                    &mut self.swash,
                )
                .unwrap();
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, layer: usize) {
        self.renderers[layer]
            .render(&self.atlas, &self.viewport, pass)
            .unwrap();
    }

    pub fn measure(&mut self, text: &str, font_size: f32) -> f32 {
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(font_size, font_size * 1.25));
        buffer.set_size(None, None);
        buffer.set_text(
            text,
            &Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0, f32::max)
    }
}
