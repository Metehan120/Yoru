use std::{collections::HashMap, sync::Arc};

use glyphon::{
    Attrs, Buffer, Cache, Color, Family, FontSystem, Metrics, Resolution, Shaping, SwashCache,
    TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, cosmic_text::Align,
};

use crate::{
    gpu::Layer,
    utils::{TextAlign, TextLayout, TextLine},
};

#[derive(PartialEq)]
pub struct TextItem {
    pub text: Arc<String>,
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub font_size: f32,
    pub color: [f32; 4],
    pub clip: [f32; 4],
    pub align: TextAlign,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    text: usize,
    font_size: u32,
    width: u32,
    height: u32,
    align: TextAlign,
}

impl Key {
    fn of(item: &TextItem) -> Self {
        Self {
            text: Arc::as_ptr(&item.text) as usize,
            font_size: item.font_size.to_bits(),
            width: item.size[0].to_bits(),
            height: item.size[1].to_bits(),
            align: item.align,
        }
    }
}

struct Shaped {
    _text: Arc<String>,
    buffer: Buffer,
    frame: u64,
}

pub struct TextPipeline {
    fonts: FontSystem,
    swash: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    renderers: Vec<TextRenderer>, // one per layer
    active: Vec<bool>,            // whether a layer has text this frame
    cache: HashMap<Key, Shaped>,
    frame: u64,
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
            active: Vec::new(),
            cache: HashMap::new(),
            frame: 0,
        }
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        scale: f32,
        layers: &[Layer],
    ) {
        self.frame += 1;
        let frame = self.frame;
        self.viewport.update(queue, Resolution { width, height });
        self.atlas.trim();

        // shape only texts we haven't seen with the same text/font size/box
        for item in layers.iter().flat_map(|l| &l.texts) {
            let fonts = &mut self.fonts;
            self.cache
                .entry(Key::of(item))
                .and_modify(|s| s.frame = frame)
                .or_insert_with(|| Shaped {
                    _text: item.text.clone(),
                    buffer: shape(fonts, item),
                    frame,
                });
        }
        self.cache.retain(|_, s| s.frame == frame);

        self.active.clear();
        self.active
            .extend(layers.iter().map(|l| !l.texts.is_empty()));

        for (layer, l) in layers.iter().enumerate() {
            if l.texts.is_empty() {
                continue;
            }
            while self.renderers.len() <= layer {
                let renderer = TextRenderer::new(&mut self.atlas, device, Default::default(), None);
                self.renderers.push(renderer);
            }

            let cache = &self.cache;
            // text is shaped in logical pixels, so wrapping does not depend on the scale, and
            // glyphon rasterizes the glyphs at the physical size
            let px = |v: f32| (v * scale) as i32;
            let areas = l.texts.iter().map(|item| {
                let [x, y] = item.pos;
                let [w, h] = item.size;
                let [r, g, b, a] = item.color.map(|c| (c * 255.0).round() as u8);

                TextArea {
                    buffer: &cache[&Key::of(item)].buffer,
                    left: x * scale,
                    top: y * scale,
                    scale,
                    bounds: TextBounds {
                        left: px(x).max(px(item.clip[0])),
                        top: px(y).max(px(item.clip[1])),
                        right: px(x + w).min(px(item.clip[2])).max(px(x)),
                        bottom: px(y + h).min(px(item.clip[3])).max(px(y)),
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

    /// Returns true if anything was drawn (and the pass pipeline was changed).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, layer: usize) -> bool {
        if !self.active.get(layer).copied().unwrap_or(false) {
            return false;
        }
        self.renderers[layer]
            .render(&self.atlas, &self.viewport, pass)
            .unwrap();
        true
    }

    fn line(&mut self, text: &str, font_size: f32) -> Buffer {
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
    }

    /// Lays the text out in a box `width` wide, wrapping at words, and returns where every glyph
    /// is. Byte indices are relative to the whole text, not to the paragraph they came from.
    pub fn layout(
        &mut self,
        text: &str,
        font_size: f32,
        width: f32,
        align: TextAlign,
    ) -> TextLayout {
        layout_text(&mut self.fonts, text, font_size, width, align)
    }

    pub fn measure(&mut self, text: &str, font_size: f32) -> f32 {
        self.line(text, font_size)
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0, f32::max)
    }
}

/// The layout behind `TextPipeline::layout`, on its own so it can be tested without a GPU.
pub fn layout_text(
    fonts: &mut FontSystem,
    text: &str,
    font_size: f32,
    width: f32,
    align: TextAlign,
) -> TextLayout {
    let mut buffer = Buffer::new(fonts, Metrics::new(font_size, font_size * 1.25));
    buffer.set_size(Some(width), None);
    buffer.set_text(
        text,
        &Attrs::new().family(Family::SansSerif),
        Shaping::Advanced,
        align_of(align),
    );
    buffer.shape_until_scroll(fonts, false);

    // `line_i` counts paragraphs (split at '\n'), so glyph offsets are relative to where each starts
    let mut paragraphs = vec![0];
    paragraphs.extend(text.match_indices('\n').map(|(i, _)| i + 1));

    let lines = buffer
        .layout_runs()
        .map(|run| {
            let base = paragraphs.get(run.line_i).copied().unwrap_or(0);
            let mut xs: Vec<(usize, f32)> =
                run.glyphs.iter().map(|g| (base + g.start, g.x)).collect();
            let end = run
                .glyphs
                .iter()
                .map(|g| base + g.end)
                .max()
                .unwrap_or(base);
            match run.glyphs.last() {
                Some(last) => xs.push((end, last.x + last.w)),
                // no glyphs to take a position from, so an empty line is aligned by hand
                None => xs.push((
                    base,
                    match align {
                        TextAlign::Left => 0.0,
                        TextAlign::Center => width / 2.0,
                        TextAlign::Right => width,
                    },
                )),
            }
            let start = xs.first().map_or(base, |x| x.0);
            TextLine {
                top: run.line_top,
                height: run.line_height,
                start,
                end,
                xs,
            }
        })
        .collect();
    TextLayout { lines }
}

fn align_of(align: TextAlign) -> Option<Align> {
    match align {
        TextAlign::Left => None,
        TextAlign::Center => Some(Align::Center),
        TextAlign::Right => Some(Align::Right),
    }
}

fn shape(fonts: &mut FontSystem, item: &TextItem) -> Buffer {
    let metrics = Metrics::new(item.font_size, item.font_size * 1.25);
    let mut buffer = Buffer::new(fonts, metrics);
    buffer.set_size(Some(item.size[0]), Some(item.size[1]));
    buffer.set_text(
        &item.text,
        &Attrs::new().family(Family::SansSerif),
        Shaping::Advanced,
        align_of(item.align),
    );
    buffer.shape_until_scroll(fonts, false);
    buffer
}
