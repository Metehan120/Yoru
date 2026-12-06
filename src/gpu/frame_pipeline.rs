use crate::{
    gpu::{Bound, Layer},
    utils::{Color, Vec2},
};

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FrameElementProperties {
    pub pos: Vec2,
    pub size: Vec2,
    pub color: Color,
    pub radius: f32,
    pub clip: [f32; 4],
    pub border: f32,
    pub border_color: Color,
    /// End color of a linear gradient (the start is `color`).
    pub color2: Color,
    /// Unit gradient direction in screen space; zero means no gradient.
    pub grad_dir: Vec2,
    /// 0 is a rounded rect; 1..=4 is a triangle pointing up, right, down, left.
    pub shape: f32,
}

pub struct RectPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    ends: Vec<u32>,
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
                        0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32,
                        4 => Float32x4, 5 => Float32, 6 => Float32x4, 7 => Float32x4,
                        8 => Float32x2, 9 => Float32],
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
            pipeline,
            bind_group,
            instances,
            capacity,
            ends: Vec::new(),
            scratch: Vec::new(),
        }
    }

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

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, layer: usize, bound: &mut Bound) {
        let start = if layer == 0 { 0 } else { self.ends[layer - 1] };
        let end = self.ends[layer];
        if start == end {
            return;
        }
        if *bound != Bound::Rects {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            *bound = Bound::Rects;
        }
        pass.draw(0..6, start..end);
    }
}
