//! Draws glyphs as one quad each, all layers sharing an instance buffer. Positions are whole
//! physical pixels and bitmaps are read texel for texel, and quads are clipped here on the CPU.
//! Rotated text is built the same way, upright, and the vertex shader turns the finished quads.
//! Span backgrounds and lines through or under text are quads of one color in the same pass.

use std::ops::Range;

use cosmic_text::{Buffer, FontSystem, LayoutRun, SwashCache, UnderlineStyle};

use crate::gpu::{
    Bound, Layer, TextItem,
    instances::Instances,
    text_pipeline::atlas::{Atlas, Glyph},
};

/// One glyph quad, in physical pixels and atlas texels.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    pos: [i32; 2],
    size: [u16; 2],
    uv: [u16; 2],
    color: [u8; 4],
    /// The transform index above `COLORED` and `SOLID`.
    flags: u32,
}

/// The glyph has its own colors, like an emoji.
const COLORED: u32 = 1;
/// Not a glyph but a rectangle of the instance's color.
const SOLID: u32 = 2;

/// Owns the glyph atlas and draws from it.
pub struct GlyphRenderer {
    pipeline: wgpu::RenderPipeline,
    /// How the pipeline reads the transform list, see `TransformBuffer`.
    pub transforms: wgpu::BindGroupLayout,
    screen: wgpu::Buffer,
    atlas: Atlas,
    bind: wgpu::BindGroup,
    instances: Instances<Instance>,
    scratch: Vec<Instance>,
    /// The glyphs and lines of the text being built, which go over its outlines.
    above: Vec<Instance>,
    ends: Vec<usize>,
    /// Where each item's quads are in `scratch`.
    ranges: Vec<Range<usize>>,
    /// The items of the last build and where each one's quads are in `last`, to take over what
    /// has not changed.
    items: Vec<TextItem>,
    last: Vec<Instance>,
    last_ranges: Vec<Range<usize>>,
    last_ends: Vec<usize>,
    /// The window size and scale `last` was built for.
    last_view: ([u32; 2], f32),
}

fn bind_group(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    screen: &wgpu::Buffer,
    atlas: &Atlas,
) -> wgpu::BindGroup {
    let [masks, colors] = atlas.views();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: screen.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&masks),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&colors),
            },
        ],
    })
}

impl GlyphRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, screen: &wgpu::Buffer) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("../wgsl/text.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("text pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Sint32x2, 1 => Uint16x2, 2 => Uint16x2, 3 => Unorm8x4, 4 => Uint32],
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let atlas = Atlas::new(device);
        let bind = bind_group(device, &pipeline, screen, &atlas);

        Self {
            transforms: pipeline.get_bind_group_layout(1),
            pipeline,
            screen: screen.clone(),
            atlas,
            bind,
            instances: Instances::new(device, "glyph instances", 256),
            ends: Vec::new(),
            scratch: Vec::new(),
            above: Vec::new(),
            items: Vec::new(),
            ranges: Vec::new(),
            last: Vec::new(),
            last_ranges: Vec::new(),
            last_ends: Vec::new(),
            last_view: ([0, 0], 0.0),
        }
    }

    /// Builds the quads of every text. `buffer` gives an item's shaped text, `window` is the
    /// surface size in physical pixels and `frame` counts up, for the atlas's eviction. A text
    /// that is the same as at the same place last time keeps the quads it had.
    pub fn prepare<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut FontSystem,
        swash: &mut SwashCache,
        layers: &[Layer],
        buffer: impl Fn(&TextItem) -> &'a Buffer,
        window: [u32; 2],
        scale: f32,
        frame: u64,
    ) {
        let view = (window, scale);
        let evicted = self.atlas.evictions();
        let reuse = self.last_view == view;
        let mut hits = self.build(
            device, queue, fonts, swash, layers, &buffer, window, scale, frame, reuse,
        );
        // a quad taken over can point at a glyph that one built after it evicted
        if hits > 0 && self.atlas.evictions() != evicted {
            hits = self.build(
                device, queue, fonts, swash, layers, &buffer, window, scale, frame, false,
            );
        }

        if std::mem::take(&mut self.atlas.changed) {
            self.bind = bind_group(device, &self.pipeline, &self.screen, &self.atlas);
        }
        // with everything taken over, what is on the GPU is already right
        if hits == self.ranges.len() && self.ends == self.last_ends {
            return;
        }
        // the same texts in other layers, or fewer of them
        if hits == self.ranges.len() {
            let end = self.ranges.last().map_or(0, |range| range.end);
            self.scratch.extend_from_slice(&self.last[..end]);
        }
        self.instances
            .upload_flat(device, queue, &self.scratch, &self.ends);
        self.last_view = view;
        std::mem::swap(&mut self.scratch, &mut self.last);
        std::mem::swap(&mut self.ranges, &mut self.last_ranges);
        std::mem::swap(&mut self.ends, &mut self.last_ends);
    }

    /// Drops what `prepare` would take over, once the shaping it came from is gone.
    pub fn forget(&mut self) {
        self.items.clear();
    }

    /// Fills `scratch` and `ends`, with the quads of the items that are as they were last time
    /// copied, not built. Returns how many were. If that is all of them, nothing is copied either:
    /// `scratch` stays empty, as `last` has every quad.
    fn build<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut FontSystem,
        swash: &mut SwashCache,
        layers: &[Layer],
        buffer: &impl Fn(&TextItem) -> &'a Buffer,
        window: [u32; 2],
        scale: f32,
        frame: u64,
        reuse: bool,
    ) -> usize {
        self.scratch.clear();
        self.ends.clear();
        self.ranges.clear();
        let mut hits = 0;
        let px = |v: f32| (v * scale) as i32;

        for layer in layers {
            for item in &layer.texts {
                let start = self.ranges.last().map_or(0, |range| range.end);
                let n = self.ranges.len();
                if reuse && self.items.get(n) == Some(item) {
                    let quads = self.last_ranges[n].clone();
                    self.ranges.push(start..start + quads.len());
                    if hits < n {
                        self.scratch.extend_from_slice(&self.last[quads]);
                    }
                    hits += 1;
                    continue;
                }
                // the first one that changed, everything before it is taken over at once
                if hits == n {
                    self.scratch.extend_from_slice(&self.last[..start]);
                }
                let [x, y] = item.pos;
                let [w, h] = item.size;
                // the item's box inside its clip, as `[left, top, right, bottom]` pixels
                let [clip_left, clip_top] = item.clip.start().get();
                let [clip_right, clip_bottom] = item.clip.end().get();
                // an outline reaches past the box, which would otherwise cut it off
                let reach = item.style.outline.clamp(0.0, MAX_OUTLINE);
                let left = px(x - reach).max(px(clip_left));
                let top = px(y - reach).max(px(clip_top));
                let right = px(x + w + reach).min(px(clip_right)).max(px(x));
                let bottom = px(y + h + reach).min(px(clip_bottom)).max(px(y));
                // rotated text is laid out where it would be unrotated, which can be off the window
                // even though it is seen
                let (min, max) = if item.transform == 0 {
                    let min = [left.max(0), top.max(0)];
                    let max = [
                        right.min(window[0] as i32).max(min[0]),
                        bottom.min(window[1] as i32).max(min[1]),
                    ];
                    (min, max)
                } else {
                    ([left, top], [right, bottom])
                };
                // in quarters of a physical pixel, as the atlas keys it
                let outline = (reach * scale * 4.0).round() as u16;
                let outline_color = item
                    .style
                    .outline_color
                    .get_color()
                    .map(|c| (c * 255.0).round() as u8);

                let color = item
                    .style
                    .color
                    .get_color()
                    .map(|c| (c * 255.0).round() as u8);
                let backgrounds = item
                    .spans
                    .as_ref()
                    .filter(|s| s.runs.iter().any(|run| run.background.is_some()));
                // a rectangle relative to the box, in logical pixels
                let fill = |from: [f32; 2], to: [f32; 2], color: [u8; 4], out: &mut Vec<_>| {
                    let corner = |p: [f32; 2]| {
                        [
                            ((x + p[0]) * scale).round() as i32,
                            ((y + p[1]) * scale).round() as i32,
                        ]
                    };
                    out.extend(solid(
                        corner(from),
                        corner(to),
                        min,
                        max,
                        color,
                        item.transform,
                    ));
                };

                let visible = |run: &cosmic_text::LayoutRun| {
                    let from = (y * scale + run.line_top * scale) as i32;
                    from <= bottom && top <= from + (run.line_height * scale) as i32
                };
                let runs = buffer(item)
                    .layout_runs()
                    .skip_while(|run| !visible(run))
                    .take_while(visible);

                for run in runs {
                    if let Some(spans) = backgrounds {
                        for (left, right, index) in pieces(&run) {
                            let background = spans.runs.get(index - 1).and_then(|r| r.background);
                            if let Some(background) = background {
                                let top = run.line_top;
                                let bottom = top + run.line_height;
                                fill([left, top], [right, bottom], background, &mut self.scratch);
                            }
                        }
                    }
                    let line = (run.line_y * scale).round() as i32;
                    for glyph in run.glyphs {
                        let start = (x + glyph.x) * scale;
                        let end = start + glyph.w * scale;
                        if outside(start, end, glyph.font_size * scale, min[0], max[0]) {
                            continue;
                        }
                        // text is shaped in logical pixels, so wrapping does not depend on the
                        // scale, and glyphs are rasterized at the physical size
                        let physical = glyph.physical((x * scale, y * scale), scale);
                        let Some((found, band)) = self.atlas.glyph(
                            device,
                            queue,
                            fonts,
                            swash,
                            physical.cache_key,
                            outline,
                            frame,
                        ) else {
                            continue;
                        };
                        let pen = [physical.x, line + physical.y];
                        if let Some(band) = band {
                            self.scratch.extend(clipped(
                                band,
                                pen,
                                min,
                                max,
                                outline_color,
                                item.transform,
                            ));
                        }
                        if let Some(instance) = clipped(
                            found,
                            pen,
                            min,
                            max,
                            // a span's own color wins over the text's
                            glyph.color_opt.map_or(color, |c| c.as_rgba()),
                            item.transform,
                        ) {
                            self.above.push(instance);
                        }
                    }
                    decorate(&run, color, scale, |from, to, color| {
                        fill(from, to, color, &mut self.above)
                    });
                }
                // the glyphs go over every outline of their text, not only their own
                self.scratch.append(&mut self.above);
                match self.items.get_mut(n) {
                    Some(old) => *old = item.clone(),
                    None => self.items.push(item.clone()),
                }
                self.ranges.push(start..self.scratch.len());
            }
            self.ends
                .push(self.ranges.last().map_or(0, |range| range.end));
        }
        self.items.truncate(self.ranges.len());
        hits
    }

    /// Draws one layer's glyphs.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        layer: usize,
        bound: &mut Bound,
        transforms: &wgpu::BindGroup,
    ) {
        let Some(range) = self.instances.range(layer) else {
            return;
        };
        if *bound != Bound::Text {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_bind_group(1, transforms, &[]);
            pass.set_vertex_buffer(0, self.instances.slice());
            *bound = Bound::Text;
        }
        pass.draw(0..4, range);
    }
}

/// The widest outline, in logical pixels, which keeps its glyphs small in the atlas.
const MAX_OUTLINE: f32 = 8.0;

/// Whether a glyph advancing from `start` to `end` cannot show between `min` and `max`. Its
/// bitmap can overhang the advance, which `margin` allows for.
pub fn outside(start: f32, end: f32, margin: f32, min: i32, max: i32) -> bool {
    end + margin < min as f32 || start - margin > max as f32
}

/// The quad of a glyph whose pen is at `pen`, cut to the area from `min` to `max`.
fn clipped(
    glyph: Glyph,
    pen: [i32; 2],
    min: [i32; 2],
    max: [i32; 2],
    color: [u8; 4],
    transform: u32,
) -> Option<Instance> {
    let from = [pen[0] + glyph.left, pen[1] - glyph.top];
    let to = [
        from[0] + glyph.size[0] as i32,
        from[1] + glyph.size[1] as i32,
    ];
    let pos = [from[0].max(min[0]), from[1].max(min[1])];
    let size = [to[0].min(max[0]) - pos[0], to[1].min(max[1]) - pos[1]];
    if size[0] <= 0 || size[1] <= 0 {
        return None;
    }
    Some(Instance {
        pos,
        size: size.map(|v| v as u16),
        uv: [
            glyph.uv[0] + (pos[0] - from[0]) as u16,
            glyph.uv[1] + (pos[1] - from[1]) as u16,
        ],
        color,
        flags: transform << 2 | if glyph.colored { COLORED } else { 0 },
    })
}

/// A rectangle from `from` to `to` cut to the area from `min` to `max`.
fn solid(
    from: [i32; 2],
    to: [i32; 2],
    min: [i32; 2],
    max: [i32; 2],
    color: [u8; 4],
    transform: u32,
) -> Option<Instance> {
    let pos = [from[0].max(min[0]), from[1].max(min[1])];
    let size = [to[0].min(max[0]) - pos[0], to[1].min(max[1]) - pos[1]];
    if size[0] <= 0 || size[1] <= 0 {
        return None;
    }
    Some(Instance {
        pos,
        size: size.map(|v| v as u16),
        uv: [0, 0],
        color,
        flags: transform << 2 | SOLID,
    })
}

/// The stretches of a line that belong to one span each, as `(left, right, span index + 1)`. Glyphs
/// outside of any span have 0.
fn pieces(run: &LayoutRun) -> Vec<(f32, f32, usize)> {
    let mut pieces: Vec<(f32, f32, usize)> = Vec::new();
    for glyph in run.glyphs {
        let (left, right) = (glyph.x, glyph.x + glyph.w);
        match pieces.last_mut() {
            Some(last) if last.2 == glyph.metadata => {
                last.0 = last.0.min(left);
                last.1 = last.1.max(right);
            }
            _ => pieces.push((left, right, glyph.metadata)),
        }
    }
    pieces.retain(|p| p.2 != 0);
    pieces
}

/// The underlines and strikethroughs of a line, as rectangles relative to the box. They are at
/// least a physical pixel thick.
fn decorate(
    run: &LayoutRun,
    color: [u8; 4],
    scale: f32,
    mut fill: impl FnMut([f32; 2], [f32; 2], [u8; 4]),
) {
    for span in run.decorations {
        let glyphs = &run.glyphs[span.glyph_range.clone()];
        // right-to-left glyphs come in visual order, so the ends are found from all of them
        let left = glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
        let right = glyphs
            .iter()
            .map(|g| g.x + g.w)
            .fold(f32::NEG_INFINITY, f32::max);
        if right <= left {
            continue;
        }
        let data = &span.data;
        let decoration = &data.text_decoration;
        let own = span.color_opt.map_or(color, |c| c.as_rgba());
        let mut line = |metrics: cosmic_text::DecorationMetrics,
                        color: Option<cosmic_text::Color>| {
            let thick = (metrics.thickness * span.font_size).max(1.0 / scale);
            let top = run.line_y - metrics.offset * span.font_size;
            fill(
                [left, top],
                [right, top + thick],
                color.map_or(own, |c| c.as_rgba()),
            );
        };
        if decoration.underline != UnderlineStyle::None {
            line(data.underline_metrics, decoration.underline_color_opt);
        }
        if decoration.strikethrough {
            line(
                data.strikethrough_metrics,
                decoration.strikethrough_color_opt,
            );
        }
    }
}
