//! Where rasterized glyphs live on the GPU. Each glyph is uploaded once and stays until its space
//! is wanted for another, oldest first. A glyph used in the current frame is never evicted, so the
//! atlas grows instead when everything in it is in use.

use cosmic_text::{CacheKey, FontSystem, SwashCache, SwashContent};
use etagere::{AllocId, BucketedAtlasAllocator, size2};
use hashlink::LinkedHashMap;

const START: u32 = 256;

/// A glyph in an atlas. One with nothing to draw, like a space, has no size and takes no room.
#[derive(Clone, Copy)]
pub struct Glyph {
    pub uv: [u16; 2],
    pub size: [u16; 2],
    /// From the pen position to the bitmap's left edge, and from the baseline up to its top.
    pub left: i32,
    pub top: i32,
    pub colored: bool,
}

struct Slot {
    glyph: Glyph,
    id: Option<AllocId>,
    /// The last frame that drew it.
    frame: u64,
}

/// One texture and what is in it: coverage masks, or colored glyphs like emoji.
struct Page {
    texture: wgpu::Texture,
    allocator: BucketedAtlasAllocator,
    /// Least recently used first.
    slots: LinkedHashMap<CacheKey, Slot>,
    size: u32,
    format: wgpu::TextureFormat,
}

fn texture(device: &wgpu::Device, format: wgpu::TextureFormat, size: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("glyph atlas"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

impl Page {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let size = START.min(device.limits().max_texture_dimension_2d);
        Self {
            texture: texture(device, format, size),
            allocator: BucketedAtlasAllocator::new(size2(size as i32, size as i32)),
            slots: LinkedHashMap::new(),
            size,
            format,
        }
    }

    fn used(&mut self, key: CacheKey, frame: u64) -> Option<Glyph> {
        let slot = self.slots.get_mut(&key)?;
        let glyph = slot.glyph;
        // moved to the back once per frame, however often the glyph appears in it
        if slot.frame != frame {
            slot.frame = frame;
            self.slots.to_back(&key);
        }
        Some(glyph)
    }

    /// Room for a bitmap, made by evicting old glyphs or by growing. `None` when this frame alone
    /// fills the largest texture the GPU allows. Also says whether the texture was replaced.
    fn allocate(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        [width, height]: [u32; 2],
        frame: u64,
    ) -> (Option<etagere::Allocation>, bool) {
        let size = size2(width as i32, height as i32);
        let mut grown = false;
        loop {
            if let Some(found) = self.allocator.allocate(size) {
                return (Some(found), grown);
            }
            if self.slots.front().is_some_and(|(_, s)| s.frame != frame) {
                if let Some(id) = self.slots.pop_front().and_then(|(_, s)| s.id) {
                    self.allocator.deallocate(id);
                }
                continue;
            }
            if !self.grow(device, queue) {
                return (None, grown);
            }
            grown = true;
        }
    }

    /// Doubles the texture. Glyphs keep their places, so their coordinates stay right.
    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let max = device.limits().max_texture_dimension_2d;
        if self.size >= max {
            return false;
        }
        let size = (self.size * 2).min(max);
        let bigger = texture(device, self.format, size);
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_texture(
            self.texture.as_image_copy(),
            bigger.as_image_copy(),
            self.texture.size(),
        );
        // uploads still waiting reach the old texture before this copy runs
        queue.submit([encoder.finish()]);
        self.allocator.grow(size2(size as i32, size as i32));
        self.texture = bigger;
        self.size = size;
        true
    }
}

/// The two pages of glyphs.
pub struct Atlas {
    masks: Page,
    colors: Page,
    /// Set when a texture was replaced and the bind group has to be made again.
    pub changed: bool,
}

impl Atlas {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            masks: Page::new(device, wgpu::TextureFormat::R8Unorm),
            colors: Page::new(device, wgpu::TextureFormat::Rgba8UnormSrgb),
            changed: false,
        }
    }

    /// The mask and color textures, for the bind group.
    pub fn views(&self) -> [wgpu::TextureView; 2] {
        [&self.masks, &self.colors].map(|p| p.texture.create_view(&Default::default()))
    }

    /// The glyph's place in the atlas, rasterizing and uploading it the first time.
    pub fn glyph(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut FontSystem,
        swash: &mut SwashCache,
        key: CacheKey,
        frame: u64,
    ) -> Option<Glyph> {
        if let Some(glyph) = self
            .masks
            .used(key, frame)
            .or_else(|| self.colors.used(key, frame))
        {
            return Some(glyph);
        }

        // not kept by swash, the atlas is the cache
        let image = swash.get_image_uncached(fonts, key)?;
        let place = image.placement;
        let colored = matches!(image.content, SwashContent::Color);
        let (page, channels) = if colored {
            (&mut self.colors, 4)
        } else {
            (&mut self.masks, 1)
        };

        let mut glyph = Glyph {
            uv: [0, 0],
            size: [place.width as u16, place.height as u16],
            left: place.left,
            top: place.top,
            colored,
        };
        let mut id = None;
        if place.width > 0 && place.height > 0 {
            let (found, grown) = page.allocate(device, queue, [place.width, place.height], frame);
            self.changed |= grown;
            let found = found?;
            let (x, y) = (found.rectangle.min.x as u32, found.rectangle.min.y as u32);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &page.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &image.data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(place.width * channels),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: place.width,
                    height: place.height,
                    depth_or_array_layers: 1,
                },
            );
            glyph.uv = [x as u16, y as u16];
            id = Some(found.id);
        }
        page.slots.insert(key, Slot { glyph, id, frame });
        Some(glyph)
    }
}
