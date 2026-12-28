//! What `Backdrop`s see: a copy of the window as it is before their layer, and smaller and smaller
//! versions of it to blur from.
//!
//! The window's own texture often cannot be read, so a frame with a backdrop is drawn into a texture
//! of ours, and that one is copied to the window at the end.

use crate::gpu::{Layer, frame_pipeline::RectPipeline};

/// Shrinks more than this are not needed for any blur worth having.
const MOST_LEVELS: u32 = 8;

pub struct Backdrops {
    /// Draws the instances that are backdrops.
    pub pipeline: wgpu::RenderPipeline,
    /// The layout of `Targets::seen`.
    layout: wgpu::BindGroupLayout,
    shrink: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    targets: Option<Targets>,
}

/// The textures, for one size of the window. Gone again when nothing has a backdrop.
struct Targets {
    size: (u32, u32),
    canvas: wgpu::Texture,
    canvas_view: wgpu::TextureView,
    behind: wgpu::Texture,
    /// Per level of `behind` after the first: what it is drawn from, and itself.
    levels: Vec<(wgpu::BindGroup, wgpu::TextureView)>,
    /// `behind` with all its levels, for the instances.
    seen: wgpu::BindGroup,
    /// `canvas`, for the copy to the window.
    shown: wgpu::BindGroup,
}

impl Backdrops {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, rects: &RectPipeline) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("wgsl/backdrop.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("backdrop"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let whole = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("backdrop"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&whole),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            pipeline: rects.backdrop_pipeline(device, format, &layout),
            shrink: pipeline("fs_shrink"),
            copy: pipeline("fs_copy"),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            layout,
            targets: None,
        }
    }

    /// Gives the textures back.
    pub fn release(&mut self) {
        self.targets = None;
    }

    /// Makes the textures for a window of this size, unless they are there.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: (u32, u32),
    ) {
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            // the old ones go first, so both are never there at once
            self.targets = None;
            self.targets = Some(self.targets(device, format, size));
        }
    }

    fn targets(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: (u32, u32),
    ) -> Targets {
        use wgpu::TextureUsages as Usage;
        let extent = wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        };
        let texture = |label, usage, mip_level_count| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let bind = |view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("backdrop"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        };

        let canvas = texture("backdrop canvas", Usage::COPY_SRC, 1);
        let count = extent.max_mips(wgpu::TextureDimension::D2).min(MOST_LEVELS);
        let behind = texture("backdrop", Usage::COPY_DST, count);
        let level = |level| {
            behind.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let canvas_view = canvas.create_view(&Default::default());
        Targets {
            size,
            shown: bind(&canvas_view),
            seen: bind(&behind.create_view(&Default::default())),
            levels: (1..count)
                .map(|at| (bind(&level(at - 1)), level(at)))
                .collect(),
            canvas,
            canvas_view,
            behind,
        }
    }

    /// What the frame is drawn into, once `prepare` has run.
    pub fn canvas(&self) -> Option<&wgpu::TextureView> {
        self.targets.as_ref().map(|targets| &targets.canvas_view)
    }

    pub fn seen(&self) -> Option<&wgpu::BindGroup> {
        self.targets.as_ref().map(|targets| &targets.seen)
    }

    /// Copies what is drawn so far, for the backdrops of `layer`.
    pub fn look(&self, encoder: &mut wgpu::CommandEncoder, layer: &Layer, scale: f32) {
        let Some(targets) = &self.targets else {
            return;
        };
        encoder.copy_texture_to_texture(
            targets.canvas.as_image_copy(),
            targets.behind.as_image_copy(),
            targets.canvas.size(),
        );
        // only as small as the widest blur needs, which is what the shader reads
        let blurs = layer.backdrops.iter().map(|&at| layer.rects[at].border);
        let widest = blurs.fold(0.0, f32::max) * scale;
        let levels = (widest / 2.0).max(1.0).log2().ceil() as usize;
        for (from, to) in targets.levels.iter().take(levels) {
            draw_over(encoder, &self.shrink, from, to);
        }
    }

    /// Shows the finished frame in the window.
    pub fn show(&self, encoder: &mut wgpu::CommandEncoder, window: &wgpu::TextureView) {
        if let Some(targets) = &self.targets {
            draw_over(encoder, &self.copy, &targets.shown, window);
        }
    }
}

fn draw_over(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    from: &wgpu::BindGroup,
    to: &wgpu::TextureView,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: to,
            depth_slice: None,
            resolve_target: None,
            ops: Default::default(),
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, from, &[]);
    pass.draw(0..3, 0..1);
}
