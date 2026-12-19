//! Textured rects. Every image lives in one atlas, so any number of them are drawn without
//! switching textures. Corners are rounded like the frame the image belongs to.

use std::collections::HashMap;

use hashlink::DefaultHashBuilder;

use etagere::{AllocId, AtlasAllocator, size2};

use crate::{
    gpu::{Bound, Layer, instances::Instances},
    gpu_config::ImageAtlas,
    utils::{Color, Corners},
};

/// What an image takes beyond its own pixels, on each side, so filtering does not pick up a
/// neighbor.
const BORDER: u32 = 1;

/// What the atlas holds, and so what a texture copied into it must be.
pub const ATLAS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// One image as the GPU reads it, with its place in the atlas.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    pos: [f32; 2],
    size: [f32; 2],
    radius: Corners,
    uv_pos: [f32; 2],
    uv_size: [f32; 2],
    clip: crate::utils::Bounds,
    tint: Color,
    transform: u32,
    /// Bit 0: sample texel centers. Bit 1: the values are sRGB in a format that does not decode.
    flags: u32,
}

/// An image to draw, named by the id it was loaded under. The other fields are as in
/// `FrameElementProperties`.
#[derive(Clone, Copy)]
pub struct ImageItem {
    pub id: u64,
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub radius: Corners,
    pub clip: crate::utils::Bounds,
    pub transform: u32,
    /// The `[x, y, width, height]` of the image to show, in its pixels.
    pub source: [f32; 4],
    pub tint: Color,
    pub pixelated: bool,
}

/// A `source` of the image at `origin` in a texture of the size `texture`, as a UV position and
/// size. The shader keeps its samples half a texel inside, so nothing around the source bleeds in.
pub(super) fn uv(
    origin: [f32; 2],
    [x, y, w, h]: [f32; 4],
    [sx, sy]: [f32; 2],
) -> ([f32; 2], [f32; 2]) {
    (
        [(origin[0] + x) / sx, (origin[1] + y) / sy],
        [w / sx, h / sy],
    )
}

struct Atlas {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
}

impl Atlas {
    fn new(
        device: &wgpu::Device,
        pipeline: &wgpu::RenderPipeline,
        screen: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        side: u32,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("image atlas"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: ATLAS_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                // tests read it back
                | if cfg!(test) {
                    wgpu::TextureUsages::COPY_SRC
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let bind = bind(device, pipeline, screen, &view, sampler);
        Self { texture, bind }
    }
}

fn bind(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    screen: &wgpu::Buffer,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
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
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// An image drawn from the texture it came in, instead of from the atlas.
struct External {
    bind: wgpu::BindGroup,
    size: [f32; 2],
    /// The texture holds sRGB values but not in an sRGB format.
    decode: bool,
    /// Keeps the texture alive for as long as it is drawn.
    _texture: wgpu::Texture,
}

/// Owns the image atlas and draws from it.
pub struct ImagePipeline {
    pipeline: wgpu::RenderPipeline,
    screen: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// How the pipeline reads the transform list, see `TransformBuffer`.
    pub transforms: wgpu::BindGroupLayout,
    /// Created with the first image, as it is large.
    atlas: Option<Atlas>,
    allocator: AtlasAllocator,
    /// The side of the atlas, and the sides it starts at and can grow to.
    side: u32,
    start: u32,
    most: u32,
    /// What growing the atlas recorded, which has to run before anything is copied into it.
    pending: Vec<wgpu::CommandBuffer>,
    /// Per image id: its allocation, and the pixel in the atlas it starts at.
    regions: HashMap<u64, (AllocId, [f32; 2]), DefaultHashBuilder>,
    /// Images drawn in place, by id.
    external: HashMap<u64, External, DefaultHashBuilder>,
    /// Per layer, how many of its instances come from the atlas. The in-place ones follow them.
    atlas_counts: Vec<u32>,
    /// The ids of the in-place images of every layer, in instance order.
    in_place: Vec<u64>,
    /// Per layer, where its in-place images end in `in_place`.
    in_place_ends: Vec<usize>,
    instances: Instances<Instance>,
    scratch: Vec<Instance>,
    ends: Vec<usize>,
}

impl ImagePipeline {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        screen: &wgpu::Buffer,
        atlas: ImageAtlas,
    ) -> Self {
        let (start, most) = atlas.resolve(device.limits().max_texture_dimension_2d);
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

        Self {
            transforms: pipeline.get_bind_group_layout(1),
            pipeline,
            screen: screen.clone(),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            atlas: None,
            external: HashMap::default(),
            atlas_counts: Vec::new(),
            in_place: Vec::new(),
            in_place_ends: Vec::new(),
            allocator: AtlasAllocator::new(size2(start as i32, start as i32)),
            side: start,
            start,
            most,
            pending: Vec::new(),
            regions: HashMap::default(),
            instances: Instances::new(device, "image instances", 64),
            ends: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// Upload once per image. Returns false if the atlas is full.
    ///
    /// Each image gets a pixel of space around it, so filtering does not pick up a neighbor.
    pub fn load(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> bool {
        let placed = self.reserve(device, id, width, height);
        // the copy into the bigger atlas runs first, or it would cover what is written next
        queue.submit(self.pending.drain(..));
        let Some([x, y]) = placed else {
            return false;
        };
        let Some(atlas) = &self.atlas else {
            return false;
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &atlas.texture,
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
        true
    }

    /// `load` for a texture on the GPU: the copy is recorded on `encoder`, so the pixels never visit
    /// the CPU. The texture must be `ATLAS_FORMAT` with `COPY_SRC`, which `Gpu` checks.
    pub fn load_gpu(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        id: u64,
        source: &wgpu::Texture,
        width: u32,
        height: u32,
    ) -> bool {
        let Some([x, y]) = self.reserve(device, id, width, height) else {
            return false;
        };
        let Some(atlas) = &self.atlas else {
            return false;
        };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: source,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &atlas.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        true
    }

    /// Draws an image from `texture` itself, with no copy and no room in the atlas. The texture
    /// must be `TEXTURE_BINDING`, single sampled, and `ATLAS_FORMAT` or its plain twin. Its
    /// contents are read when drawing, so changes to it show.
    pub fn load_in_place(&mut self, device: &wgpu::Device, id: u64, texture: wgpu::Texture) {
        let view = texture.create_view(&Default::default());
        let size = [texture.width() as f32, texture.height() as f32];
        self.external.insert(
            id,
            External {
                bind: bind(device, &self.pipeline, &self.screen, &view, &self.sampler),
                size,
                decode: texture.format() != ATLAS_FORMAT,
                _texture: texture,
            },
        );
    }

    /// What growing the atlas recorded, to submit before the copy `load_gpu` recorded.
    pub fn take_pending(&mut self) -> Vec<wgpu::CommandBuffer> {
        std::mem::take(&mut self.pending)
    }

    /// The longest side an image can have, which is the room the atlas can reach less its border.
    pub fn max_image(&self) -> u32 {
        self.most - 2 * BORDER
    }

    /// Releases the atlas while no image is in it, and returns the bytes that gave back. It is
    /// made again, at its first side, with the next image.
    pub fn shrink(&mut self) -> usize {
        if !self.regions.is_empty() || self.atlas.is_none() {
            return 0;
        }
        let freed = self.side as usize * self.side as usize * 4;
        self.atlas = None;
        self.side = self.start;
        self.allocator = AtlasAllocator::new(size2(self.side as i32, self.side as i32));
        freed
    }

    /// Finds room for an image and its border, and the pixel it starts at. `None` if the atlas is
    /// full and cannot grow. An image that is already there keeps its place.
    fn reserve(
        &mut self,
        device: &wgpu::Device,
        id: u64,
        width: u32,
        height: u32,
    ) -> Option<[u32; 2]> {
        if let Some(&(_, [x, y])) = self.regions.get(&id) {
            return Some([x as u32, y as u32]);
        }
        let room = size2((width + 2 * BORDER) as i32, (height + 2 * BORDER) as i32);
        let slot = loop {
            if let Some(slot) = self.allocator.allocate(room) {
                break slot;
            }
            if self.side >= self.most || !self.grow(device) {
                return None;
            }
        };
        let (x, y) = (
            slot.rectangle.min.x as u32 + BORDER,
            slot.rectangle.min.y as u32 + BORDER,
        );
        let side = self.side;
        self.atlas.get_or_insert_with(|| {
            Atlas::new(device, &self.pipeline, &self.screen, &self.sampler, side)
        });
        self.regions.insert(id, (slot.id, [x as f32, y as f32]));
        Some([x, y])
    }

    /// Doubles the atlas, up to the most it can have. Images are placed again in the bigger one,
    /// and copied over by a command buffer for `take_pending`.
    fn grow(&mut self, device: &wgpu::Device) -> bool {
        let mut side = self.side;
        while side < self.most {
            side = (side * 2).min(self.most);
            // the shelves may not fit again, which takes another doubling
            if self.repack(device, side) {
                return true;
            }
        }
        false
    }

    fn repack(&mut self, device: &wgpu::Device, side: u32) -> bool {
        let mut allocator = AtlasAllocator::new(size2(side as i32, side as i32));
        let Some(old) = &self.atlas else {
            // without a texture yet, the first image makes one at this side
            self.allocator = allocator;
            self.side = side;
            return true;
        };
        let bigger = Atlas::new(device, &self.pipeline, &self.screen, &self.sampler, side);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut regions = self.regions.clone();
        for (&id, &(slot, _)) in &self.regions {
            let from = self.allocator.get(slot);
            let Some(to) = allocator.allocate(from.size()) else {
                return false;
            };
            let at = to.rectangle.min;
            let origin = |x: i32, y: i32| wgpu::Origin3d {
                x: x as u32,
                y: y as u32,
                z: 0,
            };
            let (mut src, mut dst) = (old.texture.as_image_copy(), bigger.texture.as_image_copy());
            (src.origin, dst.origin) = (origin(from.min.x, from.min.y), origin(at.x, at.y));
            let size = wgpu::Extent3d {
                width: from.width() as u32,
                height: from.height() as u32,
                depth_or_array_layers: 1,
            };
            encoder.copy_texture_to_texture(src, dst, size);
            regions.insert(id, (to.id, [(at.x + BORDER as i32) as f32, (at.y + BORDER as i32) as f32]));
        }
        self.pending.push(encoder.finish());
        self.regions = regions;
        self.allocator = allocator;
        self.atlas = Some(bigger);
        self.side = side;
        true
    }

    /// For tests: how many images of the last `prepare` are drawn in place, and from the atlas.
    #[cfg(test)]
    pub fn counts(&self) -> (usize, u32) {
        (self.in_place.len(), self.atlas_counts.iter().sum())
    }

    /// For tests: the atlas, and the pixel an image starts at.
    #[cfg(test)]
    pub fn placed(&self, id: u64) -> Option<(&wgpu::Texture, [u32; 2])> {
        let &(_, [x, y]) = self.regions.get(&id)?;
        Some((&self.atlas.as_ref()?.texture, [x as u32, y as u32]))
    }

    /// Gives an image's space in the atlas back.
    pub fn unload(&mut self, id: u64) {
        if let Some((slot, _)) = self.regions.remove(&id) {
            self.allocator.deallocate(slot);
        }
        self.external.remove(&id);
    }

    /// Builds the instances of every layer: the atlas images, then the ones drawn in place.
    /// Images that are not loaded are left out.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layers: &[Layer]) {
        let data = &mut self.scratch;
        data.clear();
        self.ends.clear();
        self.atlas_counts.clear();
        self.in_place.clear();
        self.in_place_ends.clear();
        let atlas = [self.side as f32; 2];
        for layer in layers {
            let start = data.len();
            data.extend(layer.images.iter().filter_map(|i| {
                let &(_, origin) = self.regions.get(&i.id)?;
                let (uv_pos, uv_size) = uv(origin, i.source, atlas);
                Some(Instance {
                    pos: i.pos,
                    size: i.size,
                    radius: i.radius,
                    uv_pos,
                    uv_size,
                    clip: i.clip,
                    tint: i.tint,
                    transform: i.transform,
                    flags: i.pixelated.into(),
                })
            }));
            self.atlas_counts.push((data.len() - start) as u32);
            // most windows have none, and then the images need no second look
            let looking = if self.external.is_empty() {
                &[][..]
            } else {
                &layer.images
            };
            for i in looking {
                let Some(external) = self.external.get(&i.id) else {
                    continue;
                };
                let (uv_pos, uv_size) = uv([0.0; 2], i.source, external.size);
                data.push(Instance {
                    pos: i.pos,
                    size: i.size,
                    radius: i.radius,
                    uv_pos,
                    uv_size,
                    clip: i.clip,
                    tint: i.tint,
                    transform: i.transform,
                    flags: u32::from(i.pixelated) | u32::from(external.decode) << 1,
                });
                self.in_place.push(i.id);
            }
            self.in_place_ends.push(self.in_place.len());
            self.ends.push(data.len());
        }
        self.instances.upload_flat(device, queue, data, &self.ends);
    }

    /// Draws one layer's images, the in-place ones after the others.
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
        if *bound != Bound::Images {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(1, transforms, &[]);
            pass.set_vertex_buffer(0, self.instances.slice());
            *bound = Bound::Images;
        }
        let split = range.start + self.atlas_counts[layer];
        if let (Some(atlas), true) = (&self.atlas, split > range.start) {
            pass.set_bind_group(0, &atlas.bind, &[]);
            pass.draw(0..6, range.start..split);
        }
        let first = layer.checked_sub(1).map_or(0, |l| self.in_place_ends[l]);
        let mine = &self.in_place[first..self.in_place_ends[layer]];
        for (at, id) in (split..).zip(mine) {
            pass.set_bind_group(0, &self.external[id].bind, &[]);
            pass.draw(0..6, at..at + 1);
        }
    }
}
