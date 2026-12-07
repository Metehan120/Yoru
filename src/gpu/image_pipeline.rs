//! Textured rects. Every image lives in one atlas, so any number of them are drawn without
//! switching textures. Corners are rounded like the frame the image belongs to.

use std::collections::HashMap;

use etagere::{AllocId, AtlasAllocator, size2};

use crate::{
    gpu::{Bound, Layer},
    utils::{Color, Corners},
};

/// Side of the image atlas in pixels.
const ATLAS: u32 = 4096;

/// One image as the GPU reads it, with its place in the atlas.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    pos: [f32; 2],
    size: [f32; 2],
    radius: Corners,
    uv_pos: [f32; 2],
    uv_size: [f32; 2],
    clip: [f32; 4],
    tint: Color,
    transform: u32,
    pixelated: u32,
}

/// An image to draw, named by the id it was loaded under. The other fields are as in
/// `FrameElementProperties`.
#[derive(Clone, Copy)]
pub struct ImageItem {
    pub id: u64,
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub radius: Corners,
    pub clip: [f32; 4],
    pub transform: u32,
    /// The `[x, y, width, height]` of the image to show, in its pixels.
    pub source: [f32; 4],
    pub tint: Color,
    pub pixelated: bool,
}

/// Where to sample a `source` of the image at `origin`, as a UV position and size.
///
/// Smoothing samples from the centers of the outer texels, so nothing outside the source bleeds
/// in. Pixelated sampling covers the texels whole, stopping just short of the next one.
pub(super) fn uv(
    origin: [f32; 2],
    [x, y, w, h]: [f32; 4],
    pixelated: bool,
) -> ([f32; 2], [f32; 2]) {
    let (inset, shrink) = if pixelated { (0.0, 0.01) } else { (0.5, 1.0) };
    let s = ATLAS as f32;
    (
        [(origin[0] + x + inset) / s, (origin[1] + y + inset) / s],
        [(w - shrink).max(0.0) / s, (h - shrink).max(0.0) / s],
    )
}

/// Owns the image atlas and draws from it.
pub struct ImagePipeline {
    pipeline: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    /// How the pipeline reads the transform list, see `TransformBuffer`.
    pub transforms: wgpu::BindGroupLayout,
    atlas: wgpu::Texture,
    allocator: AtlasAllocator,
    /// Per image id: its allocation, and the pixel in the atlas it starts at.
    regions: HashMap<u64, (AllocId, [f32; 2])>,
    instances: wgpu::Buffer,
    capacity: usize,
    /// Where each layer's instances end in the buffer.
    ends: Vec<u32>,
    scratch: Vec<Instance>,
}

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("image instances"),
        size: (capacity * size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl ImagePipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, screen: &wgpu::Buffer) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("wgsl/image.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("image pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32x2, 2 => Float32x4,
                        3 => Float32x2, 4 => Float32x2, 5 => Float32x4, 6 => Float32x4,
                        7 => Uint32, 8 => Uint32],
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

        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("image atlas"),
            size: wgpu::Extent3d {
                width: ATLAS,
                height: ATLAS,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = atlas.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: screen.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let capacity = 64;
        Self {
            transforms: pipeline.get_bind_group_layout(1),
            pipeline,
            bind,
            atlas,
            allocator: AtlasAllocator::new(size2(ATLAS as i32, ATLAS as i32)),
            regions: HashMap::new(),
            instances: instance_buffer(device, capacity),
            capacity,
            ends: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// Upload once per image. Returns false if the atlas is full.
    ///
    /// Each image gets a pixel of space around it, so filtering does not pick up a neighbor.
    pub fn load(
        &mut self,
        queue: &wgpu::Queue,
        id: u64,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> bool {
        if self.regions.contains_key(&id) {
            return true;
        }
        let Some(slot) = self
            .allocator
            .allocate(size2(width as i32 + 2, height as i32 + 2))
        else {
            return false;
        };
        let (x, y) = (
            slot.rectangle.min.x as u32 + 1,
            slot.rectangle.min.y as u32 + 1,
        );

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.atlas,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        self.regions.insert(id, (slot.id, [x as f32, y as f32]));
        true
    }

    /// Gives an image's space in the atlas back.
    pub fn unload(&mut self, id: u64) {
        if let Some((slot, _)) = self.regions.remove(&id) {
            self.allocator.deallocate(slot);
        }
    }

    /// Builds the instances of every layer. Images that are not loaded are left out.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layers: &[Layer]) {
        let data = &mut self.scratch;
        data.clear();
        self.ends.clear();
        for layer in layers {
            data.extend(layer.images.iter().filter_map(|i| {
                let &(_, origin) = self.regions.get(&i.id)?;
                let (uv_pos, uv_size) = uv(origin, i.source, i.pixelated);
                Some(Instance {
                    pos: i.pos,
                    size: i.size,
                    radius: i.radius,
                    uv_pos,
                    uv_size,
                    clip: i.clip,
                    tint: i.tint,
                    transform: i.transform,
                    pixelated: i.pixelated.into(),
                })
            }));
            self.ends.push(data.len() as u32);
        }
        if data.is_empty() {
            return;
        }

        if data.len() > self.capacity {
            self.capacity = data.len().next_power_of_two();
            self.instances = instance_buffer(device, self.capacity);
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(data));
    }

    /// Draws one layer's images.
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
        if *bound != Bound::Images {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_bind_group(1, transforms, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            *bound = Bound::Images;
        }
        pass.draw(0..6, start..end);
    }
}
