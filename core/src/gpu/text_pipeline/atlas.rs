//! Where rasterized glyphs live on the GPU. Each glyph is uploaded once and stays until its space
//! is wanted for another, oldest first. A glyph used in the current frame is never evicted, so the
//! atlas grows instead when everything in it is in use.

use cosmic_text::{CacheKey, CacheKeyFlags, FontSystem, SwashCache, SwashContent, SwashImage};
use etagere::{AllocId, BucketedAtlasAllocator, size2};
use hashlink::LinkedHashMap;
use swash::{
    scale::{Render, ScaleContext, Source},
    zeno::{Angle, Format, Join, Stroke, Transform, Vector},
};

const START: u32 = 256;

/// A glyph, and how far its outline reaches in quarters of a physical pixel. 0 is the glyph
/// itself.
type Key = (CacheKey, u16);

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
    /// The outline, in the same slot so that one lookup finds both.
    band: Option<Glyph>,
    /// The room the two take.
    ids: [Option<AllocId>; 2],
    /// The last frame that drew it.
    frame: u64,
}

/// One texture and what is in it: coverage masks, or colored glyphs like emoji.
struct Page {
    texture: wgpu::Texture,
    allocator: BucketedAtlasAllocator,
    /// Least recently used first.
    slots: LinkedHashMap<Key, Slot>,
    size: u32,
    format: wgpu::TextureFormat,
    /// How many glyphs were evicted, which moves what a quad built earlier points at.
    evictions: u64,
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
            evictions: 0,
        }
    }

    fn used(&mut self, key: Key, frame: u64) -> Option<(Glyph, Option<Glyph>)> {
        let slot = self.slots.get_mut(&key)?;
        let found = (slot.glyph, slot.band);
        // moved to the back once per frame, however often the glyph appears in it
        if slot.frame != frame {
            slot.frame = frame;
            self.slots.to_back(&key);
        }
        Some(found)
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
                if let Some((_, slot)) = self.slots.pop_front() {
                    self.evictions += 1;
                    for id in slot.ids.into_iter().flatten() {
                        self.allocator.deallocate(id);
                    }
                }
                continue;
            }
            if !self.grow(device, queue) {
                return (None, grown);
            }
            grown = true;
        }
    }

    /// Uploads a bitmap. Returns where it went, the room it took, and whether the texture was
    /// replaced to make that room.
    fn add(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &SwashImage,
        channels: u32,
        frame: u64,
    ) -> Option<(Glyph, Option<AllocId>, bool)> {
        let place = image.placement;
        let mut glyph = Glyph {
            uv: [0, 0],
            size: [place.width as u16, place.height as u16],
            left: place.left,
            top: place.top,
            colored: false,
        };
        if place.width == 0 || place.height == 0 {
            return Some((glyph, None, false));
        }
        let (found, grown) = self.allocate(device, queue, [place.width, place.height], frame);
        let found = found?;
        let (x, y) = (found.rectangle.min.x as u32, found.rectangle.min.y as u32);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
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
        Some((glyph, Some(found.id), grown))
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
    /// For the outlines, which swash's cache does not rasterize.
    outlines: ScaleContext,
}

impl Atlas {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            masks: Page::new(device, wgpu::TextureFormat::R8Unorm),
            colors: Page::new(device, wgpu::TextureFormat::Rgba8UnormSrgb),
            changed: false,
            outlines: ScaleContext::new(),
        }
    }

    /// How many glyphs were evicted so far, to tell whether quads built earlier still hold.
    pub fn evictions(&self) -> u64 {
        self.masks.evictions + self.colors.evictions
    }

    /// The mask and color textures, for the bind group.
    pub fn views(&self) -> [wgpu::TextureView; 2] {
        [&self.masks, &self.colors].map(|p| p.texture.create_view(&Default::default()))
    }

    /// The places of a glyph and its outline in the atlas, rasterizing and uploading them the
    /// first time. `outline` is how far the outline reaches in quarters of a physical pixel,
    /// 0 for none.
    pub fn glyph(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut FontSystem,
        swash: &mut SwashCache,
        cache_key: CacheKey,
        outline: u16,
        frame: u64,
    ) -> Option<(Glyph, Option<Glyph>)> {
        let key = (cache_key, outline);
        if let Some(found) = self
            .masks
            .used(key, frame)
            .or_else(|| self.colors.used(key, frame))
        {
            return Some(found);
        }

        // not kept by swash, the atlas is the cache
        let image = swash.get_image_uncached(fonts, cache_key)?;
        let colored = matches!(image.content, SwashContent::Color);
        let (page, channels) = if colored {
            (&mut self.colors, 4)
        } else {
            (&mut self.masks, 1)
        };

        let (mut glyph, id, grown) = page.add(device, queue, &image, channels, frame)?;
        self.changed |= grown;
        glyph.colored = colored;
        // emoji keep their own colors and have no outline
        let band = (outline > 0 && !colored)
            .then(|| stroked(fonts, &mut self.outlines, cache_key, outline as f32 / 4.0))
            .flatten()
            .and_then(|image| page.add(device, queue, &image, channels, frame));
        let (band, band_id) = match band {
            Some((band, id, grown)) => {
                self.changed |= grown;
                (Some(band), id)
            }
            None => (None, None),
        };
        let slot = Slot {
            glyph,
            band,
            ids: [id, band_id],
            frame,
        };
        page.slots.insert(key, slot);
        Some((glyph, band))
    }
}

/// The band reaching `reach` pixels to both sides of a glyph's path, rounded at the corners.
/// Under the glyph itself it shows as its outline. Set up as `SwashCache` rasterizes the glyph,
/// so the two line up.
fn stroked(
    fonts: &mut FontSystem,
    context: &mut ScaleContext,
    key: CacheKey,
    reach: f32,
) -> Option<SwashImage> {
    let font = fonts.get_font(key.font_id, key.font_weight)?;
    let font = font.as_swash();
    let weight = swash::Tag::from_be_bytes(*b"wght");
    let mut builder = context
        .builder(font)
        .size(f32::from_bits(key.font_size_bits))
        .hint(!key.flags.contains(CacheKeyFlags::DISABLE_HINTING));
    if let Some(range) = font.variations().find_by_tag(weight) {
        let value = f32::from(key.font_weight.0).clamp(range.min_value(), range.max_value());
        builder = builder.normalized_coords(
            font.variations()
                .normalized_coords([(weight, value)]),
        );
    }
    let mut offset = Vector::new(key.x_bin.as_float(), key.y_bin.as_float());
    if key.flags.contains(CacheKeyFlags::PIXEL_FONT) {
        offset = Vector::new(offset.x.round(), offset.y.round());
    }
    let italic = key.flags.contains(CacheKeyFlags::FAKE_ITALIC).then(|| {
        Transform::skew(Angle::from_degrees(14.0), Angle::from_degrees(0.0))
    });
    let mut stroke = Stroke::new(reach * 2.0);
    stroke.join(Join::Round);
    Render::new(&[Source::Outline])
        .format(Format::Alpha)
        .offset(offset)
        .transform(italic)
        .style(stroke)
        .render(&mut builder.build(), key.glyph_id)
}
