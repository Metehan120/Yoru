//! Rects, circles and triangles. Each is one instance, shaped in the fragment shader with a signed
//! distance field, which also antialiases the edges and draws borders. See `wgsl/frame.wgsl`.

use crate::{
    gpu::{Bound, Layer},
    utils::{Color, Corners, Vec2},
};

/// One rect as the GPU reads it. The field order is the shader's vertex layout.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FrameElementProperties {
    /// Top left corner and size, as they would be without rotation.
    pub pos: Vec2,
    pub size: Vec2,
    pub color: Color,
    pub radius: Corners,
    /// `[left, top, right, bottom]` nothing is drawn outside of, in the same space as `pos`.
    pub clip: [f32; 4],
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
}

/// Draws all rects of a frame from one instance buffer.
pub struct RectPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    /// How the pipeline reads the transform list, see `TransformBuffer`.
    pub transforms: wgpu::BindGroupLayout,
    instances: wgpu::Buffer,
    capacity: usize,
    /// Where each layer's instances end in the buffer.
    ends: Vec<u32>,
    /// All layers' rects in one run, kept to reuse its memory.
    scratch: Vec<FrameElementProperties>,
}

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rect instances"),
        size: (capacity * size_of::<FrameElementProperties>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl RectPipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, screen: &wgpu::Buffer) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("wgsl/frame.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rect pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<FrameElementProperties>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4,
                        4 => Float32x4, 5 => Float32, 6 => Float32x4, 7 => Float32x4,
                        8 => Float32x2, 9 => Float32, 10 => Uint32],
                })],
            },
            primitive: Default::default(),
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

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: screen.as_entire_binding(),
            }],
        });

        let capacity = 256;
        let instances = instance_buffer(device, capacity);
        Self {
            transforms: pipeline.get_bind_group_layout(1),
            pipeline,
            bind_group,
            instances,
            capacity,
            ends: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// Copies every layer's rects to the GPU, growing the buffer when needed.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layers: &[Layer]) {
        let rects = &mut self.scratch;
        rects.clear();
        self.ends.clear();
        for layer in layers {
            rects.extend_from_slice(&layer.rects);
            self.ends.push(rects.len() as u32);
        }
        if rects.is_empty() {
            return;
        }

        if rects.len() > self.capacity {
            self.capacity = rects.len().next_power_of_two();
            self.instances = instance_buffer(device, self.capacity);
        }

        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(rects));
    }

    /// Draws one layer's rects.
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
        if *bound != Bound::Rects {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(1, transforms, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            *bound = Bound::Rects;
        }
        pass.draw(0..6, start..end);
    }
}
