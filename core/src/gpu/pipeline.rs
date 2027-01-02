//! What the pipelines have in common: the bind group all of them read, and how they are made. Each
//! draws one kind of item, with one instance for each and a quad of four corners.

use std::marker::PhantomData;

use crate::gpu::{GradientStop, Transform};

/// Group 0 of every pipeline, so it is bound once for a whole pass: the screen, the transforms and
/// the gradient stops. The start of `wgsl/common.wgsl`.
pub struct Globals {
    pub layout: wgpu::BindGroupLayout,
    pub bind: wgpu::BindGroup,
    screen: wgpu::Buffer,
    transforms: List<Transform>,
    stops: List<GradientStop>,
}

impl Globals {
    pub fn new(device: &wgpu::Device) -> Self {
        use wgpu::{BufferBindingType as Kind, ShaderStages as Stages};
        let list = Kind::Storage { read_only: true };
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                entry(0, Stages::VERTEX_FRAGMENT, Kind::Uniform),
                entry(1, Stages::VERTEX_FRAGMENT, list),
                entry(2, Stages::FRAGMENT, list),
            ],
        });
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen size"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let transforms = List::new(device, "transforms", 16);
        let stops = List::new(device, "gradient stops", 16);
        Self {
            bind: bind_globals(
                device,
                &layout,
                [&screen, &transforms.buffer, &stops.buffer],
            ),
            layout,
            screen,
            transforms,
            stops,
        }
    }

    /// The surface size, given in physical pixels, and the scale. The shaders get it in logical ones,
    /// as positions are, and the scale for antialiasing over one physical pixel.
    pub fn set_screen(&self, queue: &wgpu::Queue, width: u32, height: u32, scale: f32) {
        let size = [width as f32 / scale, height as f32 / scale, scale, 0.0];
        queue.write_buffer(&self.screen, 0, bytemuck::cast_slice(&size));
    }

    /// Writes a frame's lists, with bigger buffers for those that do not fit.
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        transforms: &[Transform],
        stops: &[GradientStop],
    ) {
        let grown = self.transforms.write(device, queue, transforms);
        if self.stops.write(device, queue, stops) || grown {
            let buffers = [&self.screen, &self.transforms.buffer, &self.stops.buffer];
            self.bind = bind_globals(device, &self.layout, buffers);
        }
    }
}

fn bind_globals(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffers: [&wgpu::Buffer; 3],
) -> wgpu::BindGroup {
    let mut binding = 0;
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("globals"),
        layout,
        entries: &buffers.map(|buffer| {
            binding += 1;
            wgpu::BindGroupEntry {
                binding: binding - 1,
                resource: buffer.as_entire_binding(),
            }
        }),
    })
}

/// A storage buffer that grows to what is written to it.
struct List<T> {
    buffer: wgpu::Buffer,
    label: &'static str,
    kind: PhantomData<T>,
}

impl<T: bytemuck::Pod> List<T> {
    fn new(device: &wgpu::Device, label: &'static str, capacity: usize) -> Self {
        Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (capacity * size_of::<T>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            label,
            kind: PhantomData,
        }
    }

    /// Whether the buffer was replaced by a bigger one.
    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[T]) -> bool {
        let grows = size_of_val(data) as u64 > self.buffer.size();
        if grows {
            *self = Self::new(device, self.label, data.len().next_power_of_two());
        }
        if !data.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(data));
        }
        grows
    }
}

/// A shader of ours after `wgsl/common.wgsl`, which has what all of them use.
pub fn shader(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    let source = [include_str!("wgsl/common.wgsl"), source].concat();
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// A pipeline that draws instances of `T`, blended over what is there. `own` is its group 1, after
/// the globals.
pub fn instanced<T>(
    device: &wgpu::Device,
    label: &str,
    (shader, fragment): (&wgpu::ShaderModule, &str),
    format: wgpu::TextureFormat,
    globals: &wgpu::BindGroupLayout,
    own: Option<&wgpu::BindGroupLayout>,
    attributes: &[wgpu::VertexAttribute],
) -> wgpu::RenderPipeline {
    let mut groups = vec![Some(globals)];
    groups.extend(own.map(Some));
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<T>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes,
            })],
        },
        // see `corner` in the shaders
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The layout of a group with `textures` textures for the fragment shader. With `sampled` a sampler
/// follows them, and without they can only be read texel for texel.
pub fn texture_layout(
    device: &wgpu::Device,
    label: &str,
    textures: u32,
    sampled: bool,
) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let texture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float {
            filterable: sampled,
        },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let mut entries: Vec<_> = (0..textures).map(|at| entry(at, texture)).collect();
    entries.extend(sampled.then(|| entry(textures, sampler)));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

/// A group of a `texture_layout`.
pub fn bind_textures(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    views: &[&wgpu::TextureView],
    sampler: Option<&wgpu::Sampler>,
) -> wgpu::BindGroup {
    let views = views
        .iter()
        .copied()
        .map(wgpu::BindingResource::TextureView);
    let entries: Vec<_> = views
        .chain(sampler.map(wgpu::BindingResource::Sampler))
        .zip(0..)
        .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}
