//! Rects, circles and triangles. Each is one instance, shaped in the fragment shader with a signed
//! distance field, which also antialiases the edges and draws borders. See `wgsl/frame.wgsl`.

use crate::{
    gpu::{Bound, Layer, instances::Instances},
    utils::{Color, Corners, Vec2},
};

/// One rect as the GPU reads it. The field order is the shader's vertex layout.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct RectInstance {
    /// Top left corner and size, as they would be without rotation.
    pub pos: Vec2,
    pub size: Vec2,
    pub color: Color,
    pub radius: Corners,
    /// `[left, top, right, bottom]` nothing is drawn outside of, in the same space as `pos`.
    pub clip: crate::utils::Bounds,
    /// Border width inwards from the edge, 0 for none.
    pub border: f32,
    pub border_color: Color,
    /// End color of a linear gradient (the start is `color`).
    pub color2: Color,
    /// Unit gradient direction across the rect; zero means no gradient.
    pub grad_dir: Vec2,
    /// 0 is a rounded rect; 1..=4 is a triangle pointing up, right, down, left; 5 is an ellipse,
    /// 6 a polygon, 7 a star and 8 an arc, which keep their settings in `radius`.
    /// `-1 - shape` draws the soft shadow of that shape, with `border` as the blur.
    pub shape: f32,
    /// Index into the frame's transforms, 0 for not rotated.
    pub transform: u32,
    /// The gradient's `GradientStop`s: the first one's index shifted by 8, plus how many. 0 for
    /// none. A backdrop keeps its bend and zoom here, and its blur in `border`.
    pub stops: u32,
}

/// A color between the ends of a gradient, as the GPU reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GradientStop {
    /// Linear, unlike a `Color`, so the shader does not convert it for every pixel.
    pub color: [f32; 4],
    pub at: f32,
    pub padding: [f32; 3],
}

impl GradientStop {
    pub fn new(at: f32, color: Color) -> Self {
        let [r, g, b, a] = color.get_color();
        let linear = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        Self {
            color: [linear(r), linear(g), linear(b), a],
            at,
            padding: [0.0; 3],
        }
    }
}

struct Stops {
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    capacity: usize,
}

impl Stops {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, capacity: usize) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gradient stops"),
            size: (capacity * size_of::<GradientStop>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gradient stops"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Self {
            buffer,
            bind_group,
            capacity,
        }
    }
}

/// Draws all rects of a frame from one instance buffer.
pub struct RectPipeline {
    shader: wgpu::ShaderModule,
    /// Of the screen, the transforms and the gradient stops, which both pipelines share.
    layouts: [wgpu::BindGroupLayout; 3],
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    /// How the pipeline reads the transform list, see `TransformBuffer`.
    pub transforms: wgpu::BindGroupLayout,
    instances: Instances<RectInstance>,
    stops: Stops,
}

impl RectPipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, screen: &wgpu::Buffer) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("wgsl/frame.wgsl"));
        let layouts = layouts(device);
        let pipeline = pipeline(device, &shader, "fs", format, &layouts, None);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layouts[0],
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: screen.as_entire_binding(),
            }],
        });

        Self {
            transforms: layouts[1].clone(),
            stops: Stops::new(device, &layouts[2], 16),
            shader,
            layouts,
            pipeline,
            bind_group,
            instances: Instances::new(device, "rect instances", 256),
        }
    }

    /// Draws the instances that are backdrops, which read what is behind them through `behind`.
    pub fn backdrop_pipeline(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        behind: &wgpu::BindGroupLayout,
    ) -> wgpu::RenderPipeline {
        let (shader, layouts) = (&self.shader, &self.layouts);
        pipeline(device, shader, "fs_backdrop", format, layouts, Some(behind))
    }

    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layers: &[Layer],
        stops: &[GradientStop],
    ) {
        if stops.len() > self.stops.capacity {
            let capacity = stops.len().next_power_of_two();
            self.stops = Stops::new(device, &self.layouts[2], capacity);
        }
        if !stops.is_empty() {
            queue.write_buffer(&self.stops.buffer, 0, bytemuck::cast_slice(stops));
        }
        let rects = layers.iter().map(|layer| layer.rects.as_slice());
        self.instances.upload_layers(device, queue, rects);
    }

    /// Draws one layer's rects. `backdrops` are the places of those that are one, and `glass` is
    /// what draws them.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        layer: usize,
        bound: &mut Bound,
        transforms: &wgpu::BindGroup,
        backdrops: &[usize],
        glass: Option<(&wgpu::RenderPipeline, &wgpu::BindGroup)>,
    ) {
        let Some(range) = self.instances.range(layer) else {
            return;
        };
        if *bound != Bound::Rects {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(1, transforms, &[]);
            pass.set_bind_group(2, &self.stops.bind_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice());
            *bound = Bound::Rects;
        }

        let mut next = range.start;
        for &at in backdrops {
            let at = range.start + at as u32;
            if next < at {
                pass.draw(0..6, next..at);
            }
            if let Some((pipeline, behind)) = glass {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(3, behind, &[]);
                pass.draw(0..6, at..at + 1);
                pass.set_pipeline(&self.pipeline);
            }
            next = at + 1;
        }
        if next < range.end {
            pass.draw(0..6, next..range.end);
        }
    }
}

fn layouts(device: &wgpu::Device) -> [wgpu::BindGroupLayout; 3] {
    use wgpu::{BufferBindingType as Kind, ShaderStages as Stages};
    let list = Kind::Storage { read_only: true };
    [
        ("screen", Stages::VERTEX_FRAGMENT, Kind::Uniform),
        ("transforms", Stages::VERTEX_FRAGMENT, list),
        ("gradient stops", Stages::FRAGMENT, list),
    ]
    .map(|(label, visibility, ty)| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility,
                ty: wgpu::BindingType::Buffer {
                    ty,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        })
    })
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    entry: &str,
    format: wgpu::TextureFormat,
    [screen, transforms, stops]: &[wgpu::BindGroupLayout; 3],
    behind: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let mut groups = vec![Some(screen), Some(transforms), Some(stops)];
    groups.extend(behind.map(Some));
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("rect pipeline"),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("rect pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<RectInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4,
                    4 => Float32x4, 5 => Float32, 6 => Float32x4, 7 => Float32x4,
                    8 => Float32x2, 9 => Float32, 10 => Uint32, 11 => Uint32],
            })],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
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
