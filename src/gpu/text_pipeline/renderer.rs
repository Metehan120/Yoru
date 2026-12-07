//! Draws glyphs as one quad each, all layers sharing an instance buffer. Positions are whole
//! physical pixels and bitmaps are read texel for texel, and quads are clipped here on the CPU.
//! Rotated text is built the same way, upright, and the vertex shader turns the finished quads.

use cosmic_text::{Buffer, FontSystem, SwashCache};

use crate::gpu::{
    Bound, Layer, TextItem,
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
    /// The transform index above the lowest bit, which says the glyph is colored.
    flags: u32,
}

/// Owns the glyph atlas and draws from it.
pub struct GlyphRenderer {
    pipeline: wgpu::RenderPipeline,
    /// How the pipeline reads the transform list, see `TransformBuffer`.
    pub transforms: wgpu::BindGroupLayout,
    screen: wgpu::Buffer,
    atlas: Atlas,
    bind: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    /// Where each layer's instances end in the buffer.
    ends: Vec<u32>,
    scratch: Vec<Instance>,
}

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glyph instances"),
        size: (capacity * size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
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

        let capacity = 256;
        Self {
            transforms: pipeline.get_bind_group_layout(1),
            pipeline,
            screen: screen.clone(),
            atlas,
            bind,
            instances: instance_buffer(device, capacity),
            capacity,
            ends: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// Builds the quads of every text. `buffer` gives an item's shaped text, `window` is the
    /// surface size in physical pixels and `frame` counts up, for the atlas's eviction.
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
        self.scratch.clear();
        self.ends.clear();
        let px = |v: f32| (v * scale) as i32;

        for layer in layers {
            for item in &layer.texts {
                let [x, y] = item.pos;
                let [w, h] = item.size;
                // the item's box inside its clip, as `[left, top, right, bottom]` pixels
                let left = px(x).max(px(item.clip[0]));
                let top = px(y).max(px(item.clip[1]));
                let right = px(x + w).min(px(item.clip[2])).max(px(x));
                let bottom = px(y + h).min(px(item.clip[3])).max(px(y));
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

                let color = item.color.map(|c| (c * 255.0).round() as u8);

                let visible = |run: &cosmic_text::LayoutRun| {
                    let from = (y * scale + run.line_top * scale) as i32;
                    from <= bottom && top <= from + (run.line_height * scale) as i32
                };
                let runs = buffer(item)
                    .layout_runs()
                    .skip_while(|run| !visible(run))
                    .take_while(visible);

                for run in runs {
                    let line = (run.line_y * scale).round() as i32;
                    for glyph in run.glyphs {
                        // text is shaped in logical pixels, so wrapping does not depend on the
                        // scale, and glyphs are rasterized at the physical size
                        let physical = glyph.physical((x * scale, y * scale), scale);
                        let Some(found) = self.atlas.glyph(
                            device,
                            queue,
                            fonts,
                            swash,
                            physical.cache_key,
                            frame,
                        ) else {
                            continue;
                        };
                        let pen = [physical.x, line + physical.y];
                        if let Some(instance) = clipped(
                            found,
                            pen,
                            min,
                            max,
                            // a span's own color wins over the text's
                            glyph.color_opt.map_or(color, |c| c.as_rgba()),
                            item.transform,
                        ) {
                            self.scratch.push(instance);
                        }
                    }
                }
            }
            self.ends.push(self.scratch.len() as u32);
        }

        if std::mem::take(&mut self.atlas.changed) {
            self.bind = bind_group(device, &self.pipeline, &self.screen, &self.atlas);
        }
        if self.scratch.is_empty() {
            return;
        }
        if self.scratch.len() > self.capacity {
            self.capacity = self.scratch.len().next_power_of_two();
            self.instances = instance_buffer(device, self.capacity);
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.scratch));
    }

    /// Draws one layer's glyphs.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        layer: usize,
        bound: &mut Bound,
        transforms: &wgpu::BindGroup,
    ) {
        let start = if layer == 0 { 0 } else { self.ends[layer - 1] };
        let end = self.ends[layer];
        if start == end {
            return;
        }
        if *bound != Bound::Text {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_bind_group(1, transforms, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            *bound = Bound::Text;
        }
        pass.draw(0..4, start..end);
    }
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
        flags: transform << 1 | glyph.colored as u32,
    })
}
