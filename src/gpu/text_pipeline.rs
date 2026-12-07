use std::{collections::HashMap, sync::Arc};

use glyphon::{
    Attrs, Buffer, Cache, Color, Family, FontSystem, LayoutRun, Metrics, Resolution, Shaping,
    SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, cosmic_text::Align,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    gpu::Layer,
    utils::{Font, TextAlign, TextLayout, TextLine},
};

#[derive(PartialEq)]
pub struct TextItem {
    pub text: Arc<String>,
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub font_size: f32,
    pub font: Font,
    pub color: [f32; 4],
    pub clip: [f32; 4],
    pub align: TextAlign,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    text: usize,
    font_size: u32,
    font: Font,
    width: u32,
    height: u32,
    align: TextAlign,
}

impl Key {
    fn of(item: &TextItem) -> Self {
        Self {
            text: Arc::as_ptr(&item.text) as usize,
            font_size: item.font_size.to_bits(),
            font: item.font,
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
    /// What `Font::Default` stands for.
    default: Font,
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
            default: Font::Default,
        }
    }

    /// Adds the faces in a font file. Everything is shaped again, as fallbacks can change.
    pub fn load_font(&mut self, data: Vec<u8>) {
        self.fonts.db_mut().load_font_data(data);
        self.cache.clear();
    }

    pub fn set_default_font(&mut self, font: Font) {
        self.default = font;
        self.cache.clear();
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
            let default = self.default;
            self.cache
                .entry(Key::of(item))
                .and_modify(|s| s.frame = frame)
                .or_insert_with(|| Shaped {
                    _text: item.text.clone(),
                    buffer: shape(fonts, item, family(item.font, default)),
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
                .expect("could not prepare text, the glyph atlas is full");
        }
    }

    /// Returns true if anything was drawn (and the pass pipeline was changed).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, layer: usize) -> bool {
        if !self.active.get(layer).copied().unwrap_or(false) {
            return false;
        }
        self.renderers[layer]
            .render(&self.atlas, &self.viewport, pass)
            .expect("prepared text could not be drawn");
        true
    }

    fn line(&mut self, text: &str, font_size: f32, font: Font) -> Buffer {
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(font_size, font_size * 1.25));
        buffer.set_size(None, None);
        buffer.set_text(
            text,
            &Attrs::new().family(family(font, self.default)),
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
        font: Font,
    ) -> TextLayout {
        let family = family(font, self.default);
        layout_text(&mut self.fonts, text, font_size, width, align, family)
    }

    pub fn measure(&mut self, text: &str, font_size: f32, font: Font) -> f32 {
        self.line(text, font_size, font)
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
    family: Family,
) -> TextLayout {
    let mut buffer = Buffer::new(fonts, Metrics::new(font_size, font_size * 1.25));
    buffer.set_size(Some(width), None);
    buffer.set_text(
        text,
        &Attrs::new().family(family),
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
            let (cells, mut xs) = positions(&run, base);
            if xs.is_empty() {
                // no glyphs to take a position from, so an empty line is aligned by hand
                xs.push((
                    base,
                    match align {
                        TextAlign::Left => 0.0,
                        TextAlign::Center => width / 2.0,
                        TextAlign::Right => width,
                    },
                ));
            }
            TextLine {
                top: run.line_top,
                height: run.line_height,
                start: xs.first().map_or(base, |x| x.0),
                end: xs.last().map_or(base, |x| x.0),
                xs,
                cells,
                rtl: run.rtl,
            }
        })
        .collect();
    TextLayout { lines }
}

type Positions = (Vec<(usize, usize, f32, f32)>, Vec<(usize, f32)>);

/// The graphemes of a line and the caret positions between them, both in text order. Glyphs come
/// in the order they are seen, which in right-to-left text is the reverse of that.
fn positions(run: &LayoutRun, base: usize) -> Positions {
    let in_order = run.glyphs.windows(2).all(|g| g[0].start <= g[1].start);
    if in_order && !run.glyphs.iter().any(|g| g.level.is_rtl()) {
        return (Vec::new(), left_to_right(run, base));
    }

    // glyphs of one cluster (a letter and its marks) are one span
    let mut clusters: Vec<(usize, usize, f32, f32, bool)> = run
        .glyphs
        .iter()
        .map(|g| (g.start, g.end, g.x, g.x + g.w, g.level.is_rtl()))
        .collect();
    clusters.sort_by_key(|c| c.0);
    clusters.dedup_by(|next, last| {
        let same = next.0 == last.0;
        if same {
            last.1 = last.1.max(next.1);
            last.2 = last.2.min(next.2);
            last.3 = last.3.max(next.3);
        }
        same
    });

    let mut cells = Vec::with_capacity(clusters.len());
    let mut xs = Vec::with_capacity(clusters.len() + 1);
    let mut after = None;
    for (start, end, left, right, rtl) in clusters {
        // a ligature holds several graphemes, which share its width
        let text = &run.text[start..end];
        let each = (right - left) / text.graphemes(true).count().max(1) as f32;
        for (n, (at, grapheme)) in text.grapheme_indices(true).enumerate() {
            let from = if rtl {
                right - (n + 1) as f32 * each
            } else {
                left + n as f32 * each
            };
            let (first, last) = (base + start + at, base + start + at + grapheme.len());
            cells.push((first, last, from, from + each));
            xs.push((first, if rtl { from + each } else { from }));
            after = Some((last, if rtl { from } else { from + each }));
        }
    }
    xs.extend(after);
    (cells, xs)
}

/// `positions` for the common case. The glyphs are already in text order, and each span ends where
/// the next one starts, so only the caret positions are needed.
fn left_to_right(run: &LayoutRun, base: usize) -> Vec<(usize, f32)> {
    let mut xs = Vec::with_capacity(run.glyphs.len() + 1);
    let mut glyphs = run.glyphs.iter().peekable();
    while let Some(first) = glyphs.next() {
        let (start, left) = (first.start, first.x);
        let (mut end, mut right) = (first.end, first.x + first.w);
        while let Some(mark) = glyphs.next_if(|g| g.start == start) {
            end = end.max(mark.end);
            right = right.max(mark.x + mark.w);
        }
        xs.push((base + start, left));

        let text = &run.text[start..end];
        if text.chars().nth(1).is_some() {
            let each = (right - left) / text.graphemes(true).count().max(1) as f32;
            for (n, (at, _)) in text.grapheme_indices(true).enumerate().skip(1) {
                xs.push((base + start + at, left + n as f32 * each));
            }
        }
        if glyphs.peek().is_none() {
            xs.push((base + end, right));
        }
    }
    xs
}

fn align_of(align: TextAlign) -> Option<Align> {
    match align {
        TextAlign::Left => None,
        TextAlign::Center => Some(Align::Center),
        TextAlign::Right => Some(Align::Right),
    }
}

fn family(font: Font, default: Font) -> Family<'static> {
    match if font == Font::Default { default } else { font } {
        Font::Default | Font::SansSerif => Family::SansSerif,
        Font::Serif => Family::Serif,
        Font::Monospace => Family::Monospace,
        Font::Name(name) => Family::Name(name.as_str()),
    }
}

fn shape(fonts: &mut FontSystem, item: &TextItem, family: Family) -> Buffer {
    let metrics = Metrics::new(item.font_size, item.font_size * 1.25);
    let mut buffer = Buffer::new(fonts, metrics);
    buffer.set_size(Some(item.size[0]), Some(item.size[1]));
    buffer.set_text(
        &item.text,
        &Attrs::new().family(family),
        Shaping::Advanced,
        align_of(item.align),
    );
    buffer.shape_until_scroll(fonts, false);
    buffer
}
