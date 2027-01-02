//! What `Backdrop`s see: the window as it is before their layer, in smaller and smaller versions to
//! blur from, and a copy at full size for sharp ones. The smaller ones that wide blurs read are
//! blurred once, so a pixel of glass needs only a few samples. Each layer with glass has textures for
//! all of that, which are kept for as long as nothing below the layer changes.
//!
//! Where the window's own texture can be read, glass reads that. Where it cannot, a frame that has to
//! read it is drawn into a texture of ours, and that one is copied to the window at the end.

use crate::{
    gpu::{
        GradientStop, Layer, Transform,
        frame_pipeline::RectPipeline,
        pipeline::{Globals, bind_textures, texture_layout},
    },
    utils::Bounds,
};

/// Shrinks more than this are not needed for any blur worth having.
const MOST_LEVELS: u32 = 8;
/// The most items below glass that are remembered, so that a long list which scrolls behind
/// it is not copied every frame.
const MOST_BELOW: usize = 1024;
/// The furthest `glass` in `frame.wgsl` bends what it shows, in logical pixels.
const MOST_BEND: f32 = 44.0;
/// The most separate parts of the window that are made for one layer.
const MOST_AREAS: usize = 4;

/// `[left, top, right, bottom]` in physical pixels, inside the window.
type Area = [u32; 4];

/// What one layer's backdrops can read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// Where its glass looks, apart where it is far apart. The first `used` are in use.
    areas: [Area; MOST_AREAS],
    used: usize,
    /// How many smaller levels the widest blur needs.
    pub levels: usize,
    /// The first level one of them reads, 0 being the window at its full size. A blur of 4 pixels
    /// starts at 1, and every time it doubles at one more.
    pub first: usize,
    /// The levels that are read blurred, as bits.
    pub soft: u8,
}

impl Reach {
    pub fn areas(&self) -> &[Area] {
        &self.areas[..self.used]
    }

    /// Adds what one glass looks at. It joins the areas it saves nothing to keep apart from, and
    /// when there is no room for one more, the one that grows the least by it.
    fn add(&mut self, mut new: Area) {
        let size = |a: Area| u64::from(a[2] - a[0]) * u64::from(a[3] - a[1]);
        let both = |a: Area, b: Area| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        };
        loop {
            let grows = |a: Area| size(both(a, new)).saturating_sub(size(a) + size(new));
            let closest = (0..self.used).min_by_key(|&n| grows(self.areas[n]));
            match closest {
                Some(n) if grows(self.areas[n]) == 0 || self.used == MOST_AREAS => {
                    // bigger now, so it may reach others
                    new = both(self.areas[n], new);
                    self.used -= 1;
                    self.areas[n] = self.areas[self.used];
                    self.areas[self.used] = [0; 4];
                }
                _ => break,
            }
        }
        self.areas[self.used] = new;
        self.used += 1;
    }

    /// Whether what was made for this is enough for `other` too.
    fn covers(&self, other: &Self) -> bool {
        let inside = |&[left, top, right, bottom]: &Area| {
            let mut own = self.areas().iter();
            own.any(|own| own[0] <= left && own[1] <= top && own[2] >= right && own[3] >= bottom)
        };
        other.areas().iter().all(inside)
            && self.first <= other.first
            && self.levels >= other.levels
            && self.soft & other.soft == other.soft
    }
}

/// The first and last level `blurred` in `frame.wgsl` reads for a deviation of `spread` pixels, and
/// those of them it reads blurred.
fn spread_levels(spread: f32) -> (usize, usize, u8) {
    let top = MOST_LEVELS as usize - 1;
    if spread < 0.25 {
        (0, 0, 0)
    } else if spread < 2.4 {
        let octave = spread.max(1.0).log2();
        let level = (octave - 0.5).max(octave.floor());
        (level as usize, level.ceil() as usize, 0)
    } else {
        let first = ((spread / 1.2).log2() as usize).min(top);
        let last = (first + 1).min(top);
        (first, last, 1 << first | 1 << last)
    }
}

/// `None` if none of its glass can be seen, being empty, clipped away or outside the window.
pub fn reach(
    layer: &Layer,
    transforms: &[Transform],
    scale: f32,
    size: (u32, u32),
) -> Option<Reach> {
    let glass = || {
        layer
            .backdrops
            .iter()
            .map(|&at| &layer.rects[at])
            .filter(|rect| {
                let own = Bounds::new(rect.pos, rect.pos + rect.size);
                rect.size.x() > 0.0 && rect.size.y() > 0.0 && rect.clip.overlaps(own)
            })
    };
    let widest = glass().map(|rect| rect.border).fold(0.0, f32::max) * scale;
    let (mut first, mut levels, mut soft) = (usize::MAX, 0, 0);
    for rect in glass() {
        let (from, to, blurred) = spread_levels(rect.border * scale / 2.0);
        first = first.min(from);
        levels = levels.max(to);
        soft |= blurred;
    }
    // the blur's samples, and what the smaller levels average around each of them
    let around = widest + 4.0 * (1u32 << levels) as f32 + 2.0;

    let mut reach = Reach {
        areas: [[0; 4]; MOST_AREAS],
        used: 0,
        levels,
        first: first.min(levels),
        soft,
    };
    let (width, height) = (size.0 as f32, size.1 as f32);
    for rect in glass() {
        // as `glass` in `frame.wgsl` unpacks them
        let bend = (rect.stops >> 16) as f32 / 65535.0;
        let zoom = ((rect.stops & 65535) as f32 / 1024.0).max(0.01);
        let half = rect.size.x().hypot(rect.size.y()) / 2.0;
        let moved = half * (1.0 - 1.0 / zoom).abs() + bend * MOST_BEND;
        let grow = moved * scale + around;

        let own = Bounds::new(rect.pos, rect.pos + rect.size);
        let transform = transforms.get(rect.transform as usize);
        let shown = transform.map_or(own, |t| t.bounds(own));
        let [left, top] = shown.start().get();
        let [right, bottom] = shown.end().get();
        let area = [
            (left * scale - grow).floor().clamp(0.0, width) as u32,
            (top * scale - grow).floor().clamp(0.0, height) as u32,
            (right * scale + grow).ceil().clamp(0.0, width) as u32,
            (bottom * scale + grow).ceil().clamp(0.0, height) as u32,
        ];
        if area[0] < area[2] && area[1] < area[3] {
            reach.add(area);
        }
    }
    (reach.used > 0).then_some(reach)
}

/// `area` of the window as the pixels of a level of this size, rounded outwards.
fn on_level(area: [u32; 4], window: (u32, u32), level: (u32, u32)) -> [u32; 4] {
    let down = |v: u32, from: u32, to: u32| (u64::from(v) * u64::from(to) / u64::from(from)) as u32;
    let up = |v: u32, from: u32, to: u32| {
        (u64::from(v) * u64::from(to)).div_ceil(u64::from(from)) as u32
    };
    let x = down(area[0], window.0, level.0);
    let y = down(area[1], window.1, level.1);
    let right = up(area[2], window.0, level.0).min(level.0);
    let bottom = up(area[3], window.1, level.1).min(level.1);
    [x, y, right - x, bottom - y]
}

pub struct Backdrops {
    /// Draws the rects of a layer with backdrops.
    pipeline: wgpu::RenderPipeline,
    /// Of one texture and the sampler.
    layout: wgpu::BindGroupLayout,
    /// Of what glass reads: the levels, the blurred ones and the sampler.
    seen: wgpu::BindGroupLayout,
    blur: wgpu::RenderPipeline,
    shrink: wgpu::RenderPipeline,
    /// Two shrinks at once.
    quarter: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    /// The window's, which the textures are made for.
    size: (u32, u32),
    /// Made where the window cannot be read, when something has to be.
    canvas: Option<Frame>,
    /// One for each layer with glass that can be seen, from the lowest up.
    behind: Vec<Behind>,
}

/// What the glass of one layer sees.
struct Behind {
    texture: wgpu::Texture,
    /// Every level on its own: to read it, and to draw into it.
    levels: Vec<(wgpu::BindGroup, wgpu::TextureView)>,
    /// The blurred levels, the first of them for the level after the window's full size.
    soft: Vec<wgpu::TextureView>,
    /// All the levels, for the glass.
    seen: wgpu::BindGroup,
    /// What is in it. `None` if it has to be made again whatever is asked for.
    made: Option<Made>,
}

/// What a texture was made from. While that is the same, so is the texture.
struct Made {
    reach: Reach,
    below: Vec<Layer>,
    transforms: Vec<Transform>,
    stops: Vec<GradientStop>,
}

/// What is drawn below a layer with glass.
#[derive(Clone, Copy)]
pub struct Below<'a> {
    pub layers: &'a [Layer],
    pub transforms: &'a [Transform],
    pub stops: &'a [GradientStop],
}

impl Below<'_> {
    /// Up to the last transform it uses, as what is above can turn and move while this does not.
    fn transforms(&self) -> &[Transform] {
        let used = |layer: &Layer| {
            let rects = layer.rects.iter().map(|rect| rect.transform);
            let images = layer.images.iter().map(|image| image.transform);
            let texts = layer.texts.iter().map(|text| text.transform);
            rects.chain(images).chain(texts).max()
        };
        let last = self.layers.iter().filter_map(used).max().unwrap_or(0) as usize;
        &self.transforms[..(last + 1).min(self.transforms.len())]
    }
}

/// A texture a frame is drawn into and read back from: ours, or the window's.
pub struct Frame {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    /// To read it through while it is not drawn into.
    read: wgpu::BindGroup,
}

/// What a texture needs for glass to read it.
pub const READABLE: wgpu::TextureUsages =
    wgpu::TextureUsages::TEXTURE_BINDING.union(wgpu::TextureUsages::COPY_SRC);

impl Backdrops {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        globals: &Globals,
        rects: &RectPipeline,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("wgsl/backdrop.wgsl"));
        let layout = texture_layout(device, "backdrop", 1, true);
        let seen = texture_layout(device, "glass", 2, true);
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
            pipeline: rects.glass_pipeline(device, format, globals, &seen),
            blur: pipeline("fs_blur"),
            shrink: pipeline("fs_shrink"),
            quarter: pipeline("fs_quarter"),
            copy: pipeline("fs_copy"),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            layout,
            seen,
            format,
            size: (0, 0),
            canvas: None,
            behind: Vec::new(),
        }
    }

    /// Gives the textures back, and with them what is remembered.
    pub fn release(&mut self) {
        self.canvas = None;
        self.behind.clear();
    }

    /// Makes the textures for `count` layers with glass in a window of this size, unless they are
    /// there.
    pub fn prepare(&mut self, device: &wgpu::Device, size: (u32, u32), count: usize) {
        if self.size != size {
            self.release();
            self.size = size;
        }
        self.behind.truncate(count);
        while self.behind.len() < count {
            self.behind.push(self.behind(device));
        }
    }

    /// Whether the texture of the `at`th layer with glass still shows what is below it.
    pub fn holds(&self, at: usize, reach: &Reach, below: Below) -> bool {
        self.behind[at].made.as_ref().is_some_and(|made| {
            made.reach.covers(reach)
                && made.below == below.layers
                && made.transforms == below.transforms()
                && made.stops == below.stops
        })
    }

    /// Notes what the texture of the `at`th layer with glass is about to be made from. `fixed` is
    /// whether `below` looks the same for as long as it is the same.
    pub fn remember(&mut self, at: usize, reach: &Reach, below: Below, fixed: bool) {
        let count = |layer: &Layer| layer.rects.len() + layer.images.len() + layer.texts.len();
        let items = below.layers.iter().map(count);
        self.behind[at].made = (fixed && items.sum::<usize>() <= MOST_BELOW).then(|| Made {
            reach: *reach,
            below: below.layers.to_vec(),
            transforms: below.transforms().to_vec(),
            stops: below.stops.to_vec(),
        });
    }

    /// Makes what the frame is drawn into where the window cannot be read, unless it is there.
    pub fn make_canvas(&mut self, device: &wgpu::Device) {
        if self.canvas.is_none() {
            let canvas = self.texture(device, wgpu::TextureUsages::COPY_SRC, 1);
            self.canvas = Some(self.frame(device, &canvas));
        }
    }

    pub fn canvas(&self) -> Option<&Frame> {
        self.canvas.as_ref()
    }

    fn bind(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        bind_textures(
            device,
            "backdrop",
            &self.layout,
            &[view],
            Some(&self.sampler),
        )
    }

    /// `texture` as something to draw into and read. It has to be `READABLE`.
    pub fn frame(&self, device: &wgpu::Device, texture: &wgpu::Texture) -> Frame {
        let view = texture.create_view(&Default::default());
        Frame {
            read: self.bind(device, &view),
            texture: texture.clone(),
            view,
        }
    }

    /// One as big as the window.
    fn texture(
        &self,
        device: &wgpu::Device,
        usage: wgpu::TextureUsages,
        mip_level_count: u32,
    ) -> wgpu::Texture {
        use wgpu::TextureUsages as Usage;
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("backdrop"),
            size: self.extent(),
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: usage | Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    fn extent(&self) -> wgpu::Extent3d {
        wgpu::Extent3d {
            width: self.size.0,
            height: self.size.1,
            depth_or_array_layers: 1,
        }
    }

    fn behind(&self, device: &wgpu::Device) -> Behind {
        let most = self.extent().max_mips(wgpu::TextureDimension::D2);
        let count = most.min(MOST_LEVELS);
        let texture = self.texture(device, wgpu::TextureUsages::COPY_DST, count);
        let level = |level| {
            let view = texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            });
            (self.bind(device, &view), view)
        };
        // half the size, as none is read blurred at full size
        let half = self.extent();
        let soft = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("blurred backdrop"),
            size: wgpu::Extent3d {
                width: (half.width / 2).max(1),
                height: (half.height / 2).max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: count.saturating_sub(1).max(1),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let soft_level = |level| {
            soft.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let all = texture.create_view(&Default::default());
        let blurred = soft.create_view(&Default::default());
        Behind {
            levels: (0..count).map(level).collect(),
            soft: (0..soft.mip_level_count()).map(soft_level).collect(),
            seen: bind_textures(
                device,
                "glass",
                &self.seen,
                &[&all, &blurred],
                Some(&self.sampler),
            ),
            texture,
            made: None,
        }
    }

    /// What draws the `at`th layer with glass, and what is behind it.
    pub fn glass(&self, at: usize) -> (&wgpu::RenderPipeline, &wgpu::BindGroup) {
        (&self.pipeline, &self.behind[at].seen)
    }

    /// Makes what is drawn so far ready for the `at`th layer with glass, only as much as it can read.
    ///
    /// `drawn` is what the frame is drawn into. It is read directly where that is enough: between the
    /// passes nothing draws into it. It is copied only for glass that reads it at its full size, as
    /// that is drawn while reading.
    pub fn look(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        drawn: &Frame,
        at: usize,
        reach: &Reach,
    ) {
        let Behind {
            texture,
            levels,
            soft,
            ..
        } = &self.behind[at];
        // a window too small for the level it starts at has the ones before it made
        let last = reach.levels.min(levels.len() - 1);
        let first = reach.first.min(last);
        if first == 0 {
            for &[x, y, right, bottom] in reach.areas() {
                let origin = wgpu::Origin3d { x, y, z: 0 };
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        origin,
                        ..drawn.texture.as_image_copy()
                    },
                    wgpu::TexelCopyTextureInfo {
                        origin,
                        ..texture.as_image_copy()
                    },
                    wgpu::Extent3d {
                        width: right - x,
                        height: bottom - y,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        // the levels before `first` are read by no glass, so they are left out two at a time
        let mut level = 0;
        while level < last {
            let from = match level {
                0 if first > 0 => &drawn.read,
                _ => &levels[level].0,
            };
            let (pipeline, by) = match first.saturating_sub(level) {
                2.. => (&self.quarter, 2),
                _ => (&self.shrink, 1),
            };
            level += by;
            let side = |v: u32| (v >> level).max(1);
            let size = (side(self.size.0), side(self.size.1));
            let areas = reach
                .areas()
                .iter()
                .map(|&area| on_level(area, self.size, size));
            draw_over(encoder, pipeline, from, &levels[level].1, areas);
        }
        for level in 1..=last {
            // a window too small for some of them reads the last one in their place
            let wanted = reach.soft & 1 << level != 0 || level == last && reach.soft >> last != 0;
            if wanted {
                let side = |v: u32| (v >> level).max(1);
                let size = (side(self.size.0), side(self.size.1));
                let areas = reach
                    .areas()
                    .iter()
                    .map(|&area| on_level(area, self.size, size));
                let (from, to) = (&levels[level].0, &soft[level - 1]);
                draw_over(encoder, &self.blur, from, to, areas);
            }
        }
    }

    /// Shows a frame that was drawn into the canvas in the window.
    pub fn show(&self, encoder: &mut wgpu::CommandEncoder, window: &wgpu::TextureView) {
        if let Some(canvas) = &self.canvas {
            let whole = [0, 0, self.size.0, self.size.1];
            draw_over(encoder, &self.copy, &canvas.read, window, [whole]);
        }
    }
}

fn draw_over(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    from: &wgpu::BindGroup,
    to: &wgpu::TextureView,
    // `[x, y, width, height]`, all drawn in one pass
    only: impl IntoIterator<Item = [u32; 4]>,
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
    for [x, y, width, height] in only {
        pass.set_scissor_rect(x, y, width, height);
        pass.draw(0..3, 0..1);
    }
}
