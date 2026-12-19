//! Textured rects. Images live in atlas pages, one texture each, made when the images need the room
//! and freed a while after they empty. A layer draws one batch per page it uses. Corners are
//! rounded like the frame the image belongs to.

use std::{
    collections::HashMap,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

use hashlink::DefaultHashBuilder;

use etagere::{AllocId, AtlasAllocator, size2};

use crate::{
    gpu::{Bound, Layer, instances::Instances},
    gpu_config::ImageMemory,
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

/// What a page is on the GPU.
#[derive(Clone)]
pub(super) struct PageGpu {
    pub texture: wgpu::Texture,
    bind: wgpu::BindGroup,
}

/// A page that may still be being made by another thread.
pub(super) struct Lazy {
    made: Mutex<Option<PageGpu>>,
    ready: Condvar,
}

impl Lazy {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            made: Mutex::new(None),
            ready: Condvar::new(),
        })
    }

    pub fn set(&self, gpu: PageGpu) {
        *self.made.lock().unwrap() = Some(gpu);
        self.ready.notify_all();
    }

    /// The page, if it is made.
    fn get(&self) -> Option<PageGpu> {
        self.made.lock().unwrap().clone()
    }

    /// The page, waiting for it to be made.
    pub fn wait(&self) -> PageGpu {
        let made = self.made.lock().unwrap();
        let made = self.ready.wait_while(made, |made| made.is_none()).unwrap();
        made.clone().unwrap()
    }
}

/// One texture of the atlas, with the room left in it. An image too big for a page gets a page of
/// its own size.
struct Page {
    gpu: Arc<Lazy>,
    allocator: AtlasAllocator,
    size: [u32; 2],
    images: u32,
    /// Since when no image is in it.
    empty_since: Option<Instant>,
}

impl Page {
    fn bytes(&self) -> usize {
        self.size[0] as usize * self.size[1] as usize * 4
    }
}

pub(super) fn make_page(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    screen: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    size: [u32; 2],
) -> PageGpu {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("image atlas"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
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
    PageGpu { texture, bind }
}

/// Writes `rgba` into `texture`, `size` pixels at `at`.
pub(super) fn write(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    at: [u32; 2],
    size: [u32; 2],
    rgba: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: at[0],
                y: at[1],
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * size[0]),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
    );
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
    /// Makes pages and uploads pixels off the UI thread.
    #[cfg(feature = "thread-pool")]
    worker: super::image_worker::Worker,
    /// How the pipeline reads the transform list, see `TransformBuffer`.
    pub transforms: wgpu::BindGroupLayout,
    /// The pages, made with the images that need them. A freed page leaves a hole to be reused,
    /// as images name their page by index.
    pages: Vec<Option<Page>>,
    /// How many of the first pages are kept even when empty.
    kept: usize,
    /// The most bytes the pages can take together.
    limit: Option<u64>,
    /// The side of a page, and of the longest image with its border.
    page: u32,
    most: u32,
    /// How long an empty page stays.
    keep: Duration,
    /// Per image id: its page, its allocation, and the pixel in the page it starts at.
    regions: HashMap<u64, (usize, AllocId, [f32; 2]), DefaultHashBuilder>,
    /// Images drawn in place, by id.
    external: HashMap<u64, External, DefaultHashBuilder>,
    /// The batches of every layer, in instance order: a page and how many instances come from it.
    /// The in-place ones follow them.
    runs: Vec<(usize, u32)>,
    /// Per layer, where its batches end in `runs`.
    run_ends: Vec<usize>,
    /// The ids of the in-place images of every layer, in instance order.
    in_place: Vec<u64>,
    /// Per layer, where its in-place images end in `in_place`.
    in_place_ends: Vec<usize>,
    instances: Instances<Instance>,
    scratch: Vec<Instance>,
    ends: Vec<usize>,
}

impl ImagePipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, screen: &wgpu::Buffer) -> Self {
        let limit = device.limits().max_texture_dimension_2d;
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

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            transforms: pipeline.get_bind_group_layout(1),
            #[cfg(feature = "thread-pool")]
            worker: super::image_worker::Worker::new(
                device.clone(),
                pipeline.clone(),
                screen.clone(),
                sampler.clone(),
            ),
            pipeline,
            screen: screen.clone(),
            sampler,
            pages: Vec::new(),
            kept: 0,
            limit: None,
            page: ImageMemory::DEFAULT.page.min(limit),
            most: ImageMemory::DEFAULT.largest.min(limit),
            keep: ImageMemory::DEFAULT.keep,
            regions: HashMap::default(),
            external: HashMap::default(),
            runs: Vec::new(),
            run_ends: Vec::new(),
            in_place: Vec::new(),
            in_place_ends: Vec::new(),
            instances: Instances::new(device, "image instances", 64),
            ends: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// Upload once per image. Returns false if there is no room for it, even in a new page.
    ///
    /// Each image gets a pixel of space around it, so filtering does not pick up a neighbor. The
    /// pixels are written before this returns.
    pub fn load(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> bool {
        let Some((page, at)) = self.reserve(device, id, width, height) else {
            return false;
        };
        write(queue, &page.wait().texture, at, [width, height], rgba);
        true
    }

    /// `load` for shared pixels. With the feature `thread-pool` they are written by the thread of
    /// the images, some time after this returns.
    pub fn load_shared(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        rgba: &Arc<Vec<u8>>,
        width: u32,
        height: u32,
    ) -> bool {
        let Some((page, at)) = self.reserve(device, id, width, height) else {
            return false;
        };
        #[cfg(feature = "thread-pool")]
        self.worker
            .upload(page, queue.clone(), at, [width, height], rgba.clone());
        #[cfg(not(feature = "thread-pool"))]
        write(queue, &page.wait().texture, at, [width, height], rgba);
        true
    }

    /// Waits for the uploads asked for so far.
    pub fn idle(&self) {
        #[cfg(feature = "thread-pool")]
        self.worker.idle();
    }

    pub fn set_waker(&self, waker: crate::app::Waker) {
        #[cfg(feature = "thread-pool")]
        self.worker.set_waker(waker);
        #[cfg(not(feature = "thread-pool"))]
        let _ = waker;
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
        // an upload still on its way to a space this one takes would land after the copy
        self.idle();
        let Some((page, [x, y])) = self.reserve(device, id, width, height) else {
            return false;
        };
        let page = page.wait();
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: source,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &page.texture,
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

    /// The longest side an image can have, which is what a page can reach less its border.
    pub fn max_image(&self) -> u32 {
        self.most - 2 * BORDER
    }

    /// Applies the settings, and makes the pages they keep. Pages already made stay as they are.
    pub fn configure(&mut self, device: &wgpu::Device, memory: ImageMemory) {
        let side = device.limits().max_texture_dimension_2d;
        self.page = memory.page.clamp(256, side);
        self.most = memory.largest.clamp(self.page, side);
        self.keep = memory.keep;
        self.limit = memory.limit;
        let size = [self.page; 2];
        while self.pages.len() < memory.pages as usize {
            let page = self.new_page(device, size);
            self.pages.push(Some(page));
        }
        self.kept = memory.pages as usize;
    }

    /// Frees the pages that hold no image, without waiting, and returns the bytes that gave back.
    pub fn shrink(&mut self) -> usize {
        self.free_empty(None)
    }

    /// Frees the empty pages, or only those empty for `keep` when `now` is given.
    fn free_empty(&mut self, now: Option<Instant>) -> usize {
        let mut freed = 0;
        for slot in self.pages.iter_mut().skip(self.kept) {
            let Some(page) = slot else { continue };
            let gone = match (page.empty_since, now) {
                (Some(_), None) => true,
                (Some(since), Some(now)) => now.duration_since(since) >= self.keep,
                _ => false,
            };
            if gone {
                freed += page.bytes();
                *slot = None;
            }
        }
        while self.pages.last().is_some_and(Option::is_none) {
            self.pages.pop();
        }
        freed
    }

    /// Finds room for an image and its border, in the first page that has it or in a new one, and
    /// the pixel it starts at. `None` if it is longer than a page can be. An image that is already
    /// there keeps its place.
    fn reserve(
        &mut self,
        device: &wgpu::Device,
        id: u64,
        width: u32,
        height: u32,
    ) -> Option<(Arc<Lazy>, [u32; 2])> {
        if let Some(&(page, _, [x, y])) = self.regions.get(&id) {
            return Some((self.pages[page].as_ref()?.gpu.clone(), [x as u32, y as u32]));
        }
        let room = size2((width + 2 * BORDER) as i32, (height + 2 * BORDER) as i32);
        let found = self
            .pages
            .iter_mut()
            .enumerate()
            .find_map(|(i, page)| Some((i, page.as_mut()?.allocator.allocate(room)?)));
        let (index, slot) = match found {
            Some(found) => found,
            None => {
                let size = [
                    self.page.max(room.width as u32),
                    self.page.max(room.height as u32),
                ];
                if size[0] > self.most || size[1] > self.most {
                    return None;
                }
                // an image bigger than a page gets one that is only as big as it needs
                let size = if size == [self.page; 2] {
                    size
                } else {
                    [room.width as u32, room.height as u32]
                };
                let held: usize = self.pages.iter().flatten().map(Page::bytes).sum();
                let wanted = size[0] as u64 * size[1] as u64 * 4;
                if self.limit.is_some_and(|limit| held as u64 + wanted > limit) {
                    return None;
                }
                let mut page = self.new_page(device, size);
                let slot = page.allocator.allocate(room)?;
                let index = self.pages.iter().position(Option::is_none);
                let index = index.unwrap_or(self.pages.len());
                if index == self.pages.len() {
                    self.pages.push(None);
                }
                self.pages[index] = Some(page);
                (index, slot)
            }
        };
        let (x, y) = (
            slot.rectangle.min.x as u32 + BORDER,
            slot.rectangle.min.y as u32 + BORDER,
        );
        let page = self.pages[index].as_mut()?;
        page.images += 1;
        page.empty_since = None;
        self.regions
            .insert(id, (index, slot.id, [x as f32, y as f32]));
        Some((page.gpu.clone(), [x, y]))
    }

    /// A page whose texture is made by the thread of the images if there is one, or now.
    fn new_page(&self, device: &wgpu::Device, size: [u32; 2]) -> Page {
        let gpu = Lazy::new();
        #[cfg(feature = "thread-pool")]
        {
            let _ = device;
            self.worker.make(gpu.clone(), size);
        }
        #[cfg(not(feature = "thread-pool"))]
        gpu.set(make_page(
            device,
            &self.pipeline,
            &self.screen,
            &self.sampler,
            size,
        ));
        Page {
            gpu,
            allocator: AtlasAllocator::new(size2(size[0] as i32, size[1] as i32)),
            size,
            images: 0,
            empty_since: None,
        }
    }

    /// For tests: how many images of the last `prepare` are drawn in place, and from the atlas.
    #[cfg(test)]
    pub fn counts(&self) -> (usize, u32) {
        (self.in_place.len(), self.runs.iter().map(|r| r.1).sum())
    }

    /// For tests: the page, and the pixel an image starts at.
    #[cfg(test)]
    pub fn placed(&self, id: u64) -> Option<(wgpu::Texture, [u32; 2])> {
        let &(page, _, [x, y]) = self.regions.get(&id)?;
        Some((
            self.pages[page].as_ref()?.gpu.wait().texture,
            [x as u32, y as u32],
        ))
    }

    /// For tests: how many pages there are.
    #[cfg(test)]
    pub fn page_count(&self) -> usize {
        self.pages.iter().flatten().count()
    }

    /// Gives an image's space in the atlas back.
    pub fn unload(&mut self, id: u64) {
        if let Some((page, slot, _)) = self.regions.remove(&id)
            && let Some(page) = self.pages[page].as_mut()
        {
            page.allocator.deallocate(slot);
            page.images -= 1;
            if page.images == 0 {
                page.empty_since = Some(Instant::now());
            }
        }
        self.external.remove(&id);
    }

    /// Builds the instances of every layer: the atlas images, then the ones drawn in place.
    /// Images that are not loaded are left out.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layers: &[Layer]) {
        self.free_empty(Some(Instant::now()));
        let data = &mut self.scratch;
        data.clear();
        self.ends.clear();
        self.runs.clear();
        self.run_ends.clear();
        self.in_place.clear();
        self.in_place_ends.clear();
        for layer in layers {
            for (index, page) in self.pages.iter().enumerate() {
                let Some(page) = page else { continue };
                let before = data.len();
                let size = page.size.map(|side| side as f32);
                data.extend(layer.images.iter().filter_map(|i| {
                    let &(at, _, origin) = self.regions.get(&i.id)?;
                    if at != index {
                        return None;
                    }
                    let (uv_pos, uv_size) = uv(origin, i.source, size);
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
                if data.len() > before {
                    self.runs.push((index, (data.len() - before) as u32));
                }
            }
            self.run_ends.push(self.runs.len());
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
        let mut split = range.start;
        let first_run = layer.checked_sub(1).map_or(0, |l| self.run_ends[l]);
        for &(page, count) in &self.runs[first_run..self.run_ends[layer]] {
            // a page the thread of the images has not made yet is drawn once it has
            if let Some(page) = self.pages[page].as_ref().and_then(|page| page.gpu.get()) {
                pass.set_bind_group(0, &page.bind, &[]);
                pass.draw(0..6, split..split + count);
            }
            split += count;
        }
        let first = layer.checked_sub(1).map_or(0, |l| self.in_place_ends[l]);
        let mine = &self.in_place[first..self.in_place_ends[layer]];
        for (at, id) in (split..).zip(mine) {
            pass.set_bind_group(0, &self.external[id].bind, &[]);
            pass.draw(0..6, at..at + 1);
        }
    }
}
