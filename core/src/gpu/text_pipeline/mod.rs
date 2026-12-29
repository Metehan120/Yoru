//! Text. cosmic-text shapes, wraps and rasterizes, and the drawing is ours:
//!
//! - `layout`: shaping, and caret and selection positions
//! - `atlas`: rasterized glyphs on the GPU
//! - `renderer`: one quad per glyph
//!
//! Shaping is the expensive step, so a text is shaped once and kept while it is drawn.

use std::{collections::HashMap, sync::Arc};

use hashlink::DefaultHashBuilder;

use cosmic_text::{Buffer, FontSystem, Metrics, SwashCache};

mod atlas;
mod layout;
mod renderer;

use crate::{
    gpu::{Bound, Layer},
    raw_elements::text::Style,
    utils::{Font, Look, Spans, TextAlign, TextLayout, Weight, Wrap},
};
use layout::{empty_line_x, layout_text, lines_of, metrics, reshape, set_text, shape};
use renderer::GlyphRenderer;

/// A text to draw: what to shape, and where and how to show it.
#[derive(Clone, PartialEq)]
pub struct TextItem {
    pub text: Arc<String>,
    /// Top left corner of the box the text is laid out in.
    pub pos: [f32; 2],
    /// Size of that box, which wraps and cuts off the text.
    pub size: [f32; 2],
    pub style: Style,
    pub(crate) spans: Option<Arc<Spans>>,
    /// `[left, top, right, bottom]` nothing is drawn outside of.
    pub clip: crate::utils::Bounds,
    pub align: TextAlign,
    /// Index into the frame's transforms, 0 for not rotated.
    pub transform: u32,
}

/// What makes two items shape the same. The text and spans are compared by address, which is cheap
/// and safe because `Shaped` keeps them alive.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    text: usize,
    font_size: u32,
    font: Font,
    weight: Weight,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    letter_spacing: u32,
    line_height: u32,
    wrap: Wrap,
    max_lines: u16,
    ellipsis: bool,
    spans: usize,
    width: u32,
    height: u32,
    align: TextAlign,
}

impl Key {
    /// What a buffer can be reused for: the same look and box, whatever the words. Texts with
    /// spans are left out, their spans change with their words.
    fn look(&self) -> Option<Self> {
        (self.spans == 0).then_some(Self { text: 0, ..*self })
    }

    fn of(item: &TextItem) -> Self {
        let style = &item.style;
        Self {
            text: Arc::as_ptr(&item.text) as usize,
            font_size: style.font_size.to_bits(),
            font: style.font,
            weight: style.weight,
            italic: style.italic,
            underline: style.underline,
            strikethrough: style.strikethrough,
            letter_spacing: style.letter_spacing.to_bits(),
            line_height: style.line_height.to_bits(),
            wrap: style.wrap,
            max_lines: style.max_lines,
            ellipsis: style.ellipsis,
            spans: item.spans.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize),
            width: item.size[0].to_bits(),
            height: item.size[1].to_bits(),
            align: item.align,
        }
    }
}

/// A shaped text kept between frames.
struct Shaped {
    /// Held so that no other string can take its address while the entry lives.
    _text: Arc<String>,
    _spans: Option<Arc<Spans>>,
    buffer: Buffer,
    /// The last frame that drew it.
    frame: u64,
}

/// The fonts, the shaped texts and the glyph renderer.
pub struct TextPipeline {
    fonts: FontSystem,
    swash: SwashCache,
    renderer: GlyphRenderer,
    /// Looked up for every text of every frame, so not with the slower default hasher.
    cache: HashMap<Key, Shaped, DefaultHashBuilder>,
    frame: u64,
    /// What `Font::Default` stands for.
    default: Font,
}

impl TextPipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, screen: &wgpu::Buffer) -> Self {
        let mut text = Self {
            fonts: FontSystem::new(),
            swash: SwashCache::new(),
            renderer: GlyphRenderer::new(device, format, screen),
            cache: HashMap::default(),
            frame: 0,
            default: Font::Default,
        };
        #[cfg(feature = "icons")]
        text.fonts
            .db_mut()
            .load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(
                crate::utils::Icon::FILE,
            )));
        text.load_faces();
        text
    }

    /// Loads the regular and bold faces of the default font, which takes milliseconds the first
    /// time a face is used, so that it happens here and not in a frame.
    fn load_faces(&mut self) {
        for weight in [Weight::NORMAL, Weight::BOLD] {
            let look = Look {
                weight,
                ..Font::Default.into()
            };
            let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(14.0, 18.0));
            set_text(&mut buffer, "a", 14.0, look, self.default, None);
            buffer.shape_until_scroll(&mut self.fonts, false);
        }
    }

    /// Adds the faces in a font file. Everything is shaped again, as fallbacks can change.
    pub fn load_font(&mut self, data: Vec<u8>) {
        self.fonts.db_mut().load_font_data(data);
        self.cache.clear();
        self.renderer.forget();
    }

    /// Sets what `Font::Default` stands for, and shapes everything again.
    pub fn set_default_font(&mut self, font: Font) {
        self.default = font;
        self.cache.clear();
        self.renderer.forget();
        self.load_faces();
    }

    /// Shapes what is new, forgets what is no longer drawn, and builds the glyph quads. `width`
    /// and `height` are the surface size in physical pixels.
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

        // shape only texts we haven't seen with the same text/font size/box
        let mut new = Vec::new();
        for item in layers.iter().flat_map(|l| &l.texts) {
            match self.cache.get_mut(&Key::of(item)) {
                Some(shaped) => shaped.frame = frame,
                None => new.push(item),
            }
        }
        if !new.is_empty() {
            // the texts that are gone, by look, for the new ones to reuse
            let mut gone: HashMap<Key, Vec<Key>, DefaultHashBuilder> = HashMap::default();
            for (key, _) in self.cache.iter().filter(|(_, s)| s.frame != frame) {
                if let Some(look) = key.look() {
                    gone.entry(look).or_default().push(*key);
                }
            }
            for item in new {
                let key = Key::of(item);
                if self.cache.contains_key(&key) {
                    continue;
                }
                let old = key
                    .look()
                    .and_then(|look| gone.get_mut(&look)?.pop())
                    .and_then(|old| self.cache.remove(&old));
                let buffer = match old {
                    Some(mut old) => {
                        reshape(&mut self.fonts, &mut old.buffer, item, self.default);
                        old.buffer
                    }
                    None => shape(&mut self.fonts, item, self.default),
                };
                self.cache.insert(
                    key,
                    Shaped {
                        _text: item.text.clone(),
                        _spans: item.spans.clone(),
                        buffer,
                        frame,
                    },
                );
            }
        }
        self.cache.retain(|_, s| s.frame == frame);

        let cache = &self.cache;
        self.renderer.prepare(
            device,
            queue,
            &mut self.fonts,
            &mut self.swash,
            layers,
            |item| &cache[&Key::of(item)].buffer,
            [width, height],
            scale,
            frame,
        );
    }

    /// How the renderer reads the transform list, see `TransformBuffer`.
    pub fn transforms(&self) -> &wgpu::BindGroupLayout {
        &self.renderer.transforms
    }

    /// Draws one layer's text.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        layer: usize,
        bound: &mut Bound,
        transforms: &wgpu::BindGroup,
    ) {
        self.renderer.draw(pass, layer, bound, transforms);
    }

    /// Shapes a text as it is, without a box to wrap in.
    fn line(&mut self, text: &str, font_size: f32, font: Font) -> Buffer {
        let mut buffer = Buffer::new(&mut self.fonts, metrics(font_size, font_size * 1.25));
        buffer.set_size(None, None);
        set_text(
            &mut buffer,
            text,
            font_size,
            font.into(),
            self.default,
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
        look: Look,
    ) -> TextLayout {
        let default = self.default;
        layout_text(
            &mut self.fonts,
            text,
            font_size,
            width,
            align,
            look,
            default,
        )
    }

    /// `layout` of a text that is drawn, with the shaping kept for drawing it, so a selection
    /// does not shape it again on every frame.
    pub fn layout_of(&mut self, item: &TextItem) -> TextLayout {
        lines_of(self.shaped(item), &item.text, item.size[0], item.align)
    }

    /// The width and height of `layout_of`, without working out where every letter is.
    pub fn size_of(&mut self, item: &TextItem) -> [f32; 2] {
        let empty = empty_line_x(item.size[0], item.align);
        self.shaped(item)
            .layout_runs()
            .fold([0.0, 0.0], |[width, _], run| {
                let edges = run.glyphs.iter().map(|g| g.x + g.w);
                let edge = edges.reduce(f32::max).unwrap_or(empty);
                [edge.max(width), run.line_top + run.line_height]
            })
    }

    fn shaped(&mut self, item: &TextItem) -> &Buffer {
        let (fonts, default, frame) = (&mut self.fonts, self.default, self.frame);
        let shaped = self.cache.entry(Key::of(item)).or_insert_with(|| Shaped {
            _text: item.text.clone(),
            _spans: item.spans.clone(),
            buffer: shape(fonts, item, default),
            frame,
        });
        &shaped.buffer
    }

    /// The width of the widest line of a text without wrapping.
    pub fn measure(&mut self, text: &str, font_size: f32, font: Font) -> f32 {
        self.line(text, font_size, font)
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod test;
