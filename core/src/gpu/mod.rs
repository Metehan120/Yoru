//! Everything that talks to wgpu. The renderer hands over a frame as `Layer`s of draw items and a
//! list of `Transform`s, and `Gpu` draws them with one pipeline per kind of item: rects, images and
//! text. All positions given to this module are logical pixels, and become physical ones here.

use std::{cell::RefCell, error::Error, rc::Rc};
mod backdrop;
mod frame_pipeline;
mod image_pipeline;
#[cfg(feature = "thread-pool")]
mod image_worker;
mod instances;
mod text_pipeline;
mod transform;

use crate::renderer::timed;
use backdrop::Backdrops;
use transform::TransformBuffer;
pub use {
    frame_pipeline::{GradientStop, RectInstance},
    image_pipeline::{ATLAS_FORMAT, ImageItem},
    text_pipeline::TextItem,
    transform::Transform,
};

use {crate::gpu::image_pipeline::ImagePipeline, std::sync::Arc};
use {crate::gpu_config::WgpuConfig, winit::window::Window};

use frame_pipeline::RectPipeline;
use wgpu::{MemoryHints, PresentMode};

use crate::gpu::text_pipeline::TextPipeline;
use crate::utils::{Font, Look, TextAlign, TextLayout};

/// One stacking level of a frame. Within it rects are drawn first, then images, then text, and
/// the next layer goes over all three.
#[derive(Default)]
pub struct Layer {
    pub rects: Vec<RectInstance>,
    /// Which of `rects` are backdrops, in order. They see the layers below this one.
    pub backdrops: Vec<usize>,
    pub images: Vec<ImageItem>,
    pub texts: Vec<TextItem>,
}

impl Layer {
    /// Empties the lists but keeps their room for the next frame.
    pub fn clear(&mut self) {
        self.rects.clear();
        self.backdrops.clear();
        self.images.clear();
        self.texts.clear();
    }
}

/// Which of our pipelines is currently bound on the render pass, so
/// consecutive draws of the same kind skip redundant state changes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Nothing,
    Rects,
    Images,
    Text,
}

/// Names an image in the atlas. Ids are not reused.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageId(pub u64);

/// Ids of images nobody holds any more, waiting for the GPU to free their atlas space.
type Freed = Rc<RefCell<Vec<ImageId>>>;

/// Owns an image's space in the atlas: dropping it frees the space. It lives in the node's
/// `Texture`, so removing the node or replacing its pixels is enough.
pub struct ImageHandle {
    pub id: ImageId,
    freed: Freed,
}

impl Drop for ImageHandle {
    fn drop(&mut self) {
        self.freed.borrow_mut().push(self.id);
    }
}

/// What every window's `Gpu` has in common. The handles are reference counted.
#[derive(Clone)]
pub struct Shared {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

impl Shared {
    fn open(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface>,
        hint: MemoryHints,
    ) -> Result<Self, Box<dyn Error>> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: surface,
            ..Default::default()
        }))
        .map_err(|e| format!("no usable GPU: {e}"))?;

        // lets an app hand in textures another API drew, such as a video decoder's output
        let optional = wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF;
        let descriptor = wgpu::DeviceDescriptor {
            memory_hints: hint,
            required_features: adapter.features() & optional,
            ..Default::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor))
            .map_err(|e| format!("could not open the GPU: {e}"))?;

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
        })
    }
}

/// The window's surface and device, with the pipelines that draw to it.
pub struct Gpu {
    shared: Shared,
    /// `None` for the tests' `offscreen`, which lays out but does not draw.
    surface: Option<wgpu::Surface<'static>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// The `screen` uniform every pipeline reads, see `write_screen`.
    screen: wgpu::Buffer,
    /// Physical pixels per logical one.
    scale: f32,
    rects: RectPipeline,
    /// Made for the first backdrop.
    backdrops: Option<Backdrops>,
    text: TextPipeline,
    images: ImagePipeline,
    transforms: TransformBuffer,
    /// Images dropped since the last load.
    freed: Freed,
    /// The next free `ImageId`.
    next: u64,
}

impl Gpu {
    /// Opens a device for the window and builds the pipelines. A missing GPU or surface is an
    /// error, not a panic.
    pub fn new(
        window: Arc<dyn Window>,
        desired: &WgpuConfig,
        shared: Option<&Shared>,
    ) -> Result<Self, Box<dyn Error>> {
        let size = window.surface_size();
        let scale = window.scale_factor() as f32;
        let instance = shared.map_or_else(wgpu::Instance::default, |s| s.instance.clone());
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("could not create a surface for the window: {e}"))?;
        let shared = match shared {
            Some(shared) => shared.clone(),
            None => Shared::open(instance, Some(&surface), desired.memory_usage.get())?,
        };
        let mut config = surface
            .get_default_config(&shared.adapter, size.width.max(1), size.height.max(1))
            .ok_or("the GPU cannot draw to this window")?;

        let modes = surface.get_capabilities(&shared.adapter).present_modes;
        config.present_mode = match desired.present_mode {
            m @ (PresentMode::AutoVsync | PresentMode::AutoNoVsync) => m,
            m if modes.contains(&m) => m,
            PresentMode::Mailbox | PresentMode::Immediate => PresentMode::AutoNoVsync,
            _ => PresentMode::AutoVsync,
        };
        config.desired_maximum_frame_latency = desired.max_frame_latency.unwrap_or(1);
        surface.configure(&shared.device, &config);
        let mut gpu = Self::with(shared, Some(surface), config, scale);
        gpu.images.configure(&gpu.device, desired.image_memory);
        Ok(gpu)
    }

    /// A `Gpu` without a window, for tests that need text shaped. `draw` does nothing.
    #[cfg(any(test, feature = "testing"))]
    pub fn offscreen(width: u32, height: u32, scale: f32) -> Result<Self, Box<dyn Error>> {
        let shared = Shared::open(wgpu::Instance::default(), None, MemoryHints::Performance)?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            width: width.max(1),
            height: height.max(1),
            present_mode: PresentMode::Fifo,
            desired_maximum_frame_latency: 1,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: Vec::new(),
            color_space: Default::default(),
        };
        Ok(Self::with(shared, None, config, scale))
    }

    fn with(
        shared: Shared,
        surface: Option<wgpu::Surface<'static>>,
        config: wgpu::SurfaceConfiguration,
        scale: f32,
    ) -> Self {
        let Shared { device, queue, .. } = shared.clone();
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen size"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        write_screen(&queue, &screen, &config, scale);
        let rects = RectPipeline::new(&device, config.format, &screen);
        let text = TextPipeline::new(&device, config.format, &screen);
        let images = ImagePipeline::new(&device, config.format, &screen);

        let transforms = TransformBuffer::new(
            &device,
            [&rects.transforms, &images.transforms, text.transforms()],
            16,
        );

        Self {
            shared,
            transforms,
            surface,
            device,
            queue,
            config,
            screen,
            scale,
            rects,
            backdrops: None,
            text,
            images,
            freed: Freed::default(),
            next: 0,
        }
    }

    /// Reconfigures the surface to a size in physical pixels. A zero size, from minimizing, is
    /// ignored.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
        write_screen(&self.queue, &self.screen, &self.config, self.scale);
    }

    /// Follows a change of the display's scale factor.
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
        write_screen(&self.queue, &self.screen, &self.config, scale);
    }

    /// The device and queue, for making textures to hand back through `load_gpu_image`.
    pub fn device(&self) -> (wgpu::Device, wgpu::Queue) {
        (self.device.clone(), self.queue.clone())
    }

    /// Physical pixels per logical one.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Frees what the dropped images held, so a new one can take the space.
    fn reclaim(&mut self) {
        for id in self.freed.borrow_mut().drain(..) {
            self.images.unload(id.0);
        }
    }

    fn handle(&mut self) -> ImageHandle {
        let id = ImageId(self.next);
        self.next += 1;
        ImageHandle {
            id,
            freed: self.freed.clone(),
        }
    }

    /// Copies the first `w` by `h` pixels of a texture of this GPU into the atlas, without the CPU
    /// seeing them. The texture needs `ATLAS_FORMAT` (or its non-sRGB twin) and `COPY_SRC`.
    /// `None` if it does not, or the atlas has no room. What is in it now is what is shown, later
    /// changes are not.
    pub fn load_gpu_image(
        &mut self,
        source: &wgpu::Texture,
        w: u32,
        h: u32,
    ) -> Option<ImageHandle> {
        self.draw_image(source, w, h, |_| {})
    }

    /// Draws a texture of this GPU as it is, with no copy and no room taken in the atlas, so it
    /// may be larger than the atlas and what is in it when drawn is what is shown. The texture
    /// needs `TEXTURE_BINDING` and `ATLAS_FORMAT` or its non-sRGB twin. `None` if it does not, or
    /// `w` by `h` is not inside it. It is drawn after the other images of its layer.
    pub fn load_gpu_image_in_place(
        &mut self,
        source: wgpu::Texture,
        w: u32,
        h: u32,
    ) -> Option<ImageHandle> {
        let format = source.format();
        let usable = source
            .usage()
            .contains(wgpu::TextureUsages::TEXTURE_BINDING)
            && (format == ATLAS_FORMAT || format == wgpu::TextureFormat::Rgba8Unorm)
            && source.sample_count() == 1
            && source.dimension() == wgpu::TextureDimension::D2
            && source.depth_or_array_layers() == 1
            && source.width() >= w
            && source.height() >= h
            && w > 0
            && h > 0;
        if !usable {
            return None;
        }
        self.reclaim();
        let handle = self.handle();
        self.images.load_in_place(&self.device, handle.id.0, source);
        Some(handle)
    }

    /// `load_gpu_image` after `draw` had a go at an encoder, which is submitted with the copy.
    pub fn draw_image(
        &mut self,
        source: &wgpu::Texture,
        w: u32,
        h: u32,
        draw: impl FnOnce(&mut wgpu::CommandEncoder),
    ) -> Option<ImageHandle> {
        let format = source.format();
        let fits = source.width() >= w && source.height() >= h && w > 0 && h > 0;
        let copyable = source.usage().contains(wgpu::TextureUsages::COPY_SRC)
            && (format == ATLAS_FORMAT || format == wgpu::TextureFormat::Rgba8Unorm)
            && source.sample_count() == 1
            && w <= self.images.max_image()
            && h <= self.images.max_image();
        if !(fits && copyable) {
            return None;
        }
        self.reclaim();
        let handle = self.handle();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        draw(&mut encoder);
        let loaded = self
            .images
            .load_gpu(&self.device, &mut encoder, handle.id.0, source, w, h);
        // on failure what `draw` recorded still has to run
        self.queue.submit([encoder.finish()]);
        loaded.then_some(handle)
    }

    /// The longest side an image can have, and so the biggest a drawn canvas gets.
    pub fn atlas_max(&self) -> u32 {
        self.images.max_image()
    }

    /// Gives the image atlas back while no image is in it, and returns the bytes that freed. It
    /// is made again with the next image.
    pub fn shrink_images(&mut self) -> usize {
        self.reclaim();
        self.images.shrink()
    }

    /// `load_image` for pixels that are shared. With the feature `thread-pool` the upload runs on
    /// another thread: the handle is returned at once, the image shows as soon as it is there, and
    /// a frame is asked for then.
    pub fn load_image_shared(&mut self, rgba: &Arc<Vec<u8>>, w: u32, h: u32) -> Option<ImageHandle> {
        if rgba.len() as u64 != u64::from(w) * u64::from(h) * 4 {
            return None;
        }
        self.reclaim();
        let handle = self.handle();
        self.images
            .load_shared(&self.device, &self.queue, handle.id.0, rgba, w, h)
            .then_some(handle)
    }

    /// What the thread of the images wakes the app with when an upload is done.
    pub fn set_waker(&mut self, waker: crate::app::Waker) {
        self.images.set_waker(waker);
    }

    /// Uploads RGBA pixels. The image stays until the returned handle is dropped. `None` when the
    /// atlas has no room, or `rgba` does not hold `w` by `h` pixels.
    pub fn load_image(&mut self, rgba: &[u8], w: u32, h: u32) -> Option<ImageHandle> {
        if rgba.len() as u64 != u64::from(w) * u64::from(h) * 4 {
            return None;
        }
        // freed space is reclaimed first, so replacing an image can reuse it
        self.reclaim();
        let handle = self.handle();
        if !self
            .images
            .load(&self.device, &self.queue, handle.id.0, rgba, w, h)
        {
            return None;
        }
        Some(handle)
    }

    /// Presents a frame, see `encode`. Unless `changed`, what was uploaded
    /// last time is drawn again. With vsync, `before_present` runs right before the frame is shown.
    /// Returns false if the frame was skipped and should be retried.
    pub fn draw(
        &mut self,
        layers: &[Layer],
        transforms: &[Transform],
        stops: &[GradientStop],
        changed: bool,
        before_present: impl FnOnce(),
    ) -> bool {
        use wgpu::CurrentSurfaceTexture as Frame;
        let Some(surface) = &self.surface else {
            return false;
        };
        timed!(acquire = Acquire);
        let frame = match surface.get_current_texture() {
            Frame::Success(f) | Frame::Suboptimal(f) => f,
            Frame::Outdated | Frame::Lost => {
                surface.configure(&self.device, &self.config);
                return false;
            }
            _ => return false,
        };
        timed!(end acquire);

        let view = frame.texture.create_view(&Default::default());
        let encoder = self.encode(&view, layers, transforms, stops, changed);
        {
            timed!(Submit);
            self.queue.submit([encoder.finish()]);
        }
        timed!(Present);
        // without vsync frames are not held to the display's pace
        if matches!(
            self.config.present_mode,
            PresentMode::AutoVsync | PresentMode::Fifo | PresentMode::FifoRelaxed
        ) {
            before_present();
        }
        self.queue.present(frame);
        true
    }

    /// Records a frame: layer by layer, in one render pass, and one more for each layer that has a
    /// backdrop.
    fn encode(
        &mut self,
        view: &wgpu::TextureView,
        layers: &[Layer],
        transforms: &[Transform],
        stops: &[GradientStop],
        changed: bool,
    ) -> wgpu::CommandEncoder {
        if changed {
            timed!(Upload);
            self.upload(layers, transforms, stops);
        }

        timed!(Encode);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        if layers.iter().all(|layer| layer.backdrops.is_empty()) {
            if let Some(backdrops) = &mut self.backdrops {
                backdrops.release();
            }
            self.draw_layers(&mut encoder, view, layers, 0..layers.len());
            return encoder;
        }

        let (device, format) = (&self.device, self.config.format);
        self.backdrops
            .get_or_insert_with(|| Backdrops::new(device, format, &self.rects))
            .prepare(device, format, (self.config.width, self.config.height));
        let Some(backdrops) = &self.backdrops else {
            return encoder;
        };
        let canvas = backdrops.canvas().unwrap_or(view);
        let mut from = 0;
        for (at, layer) in layers.iter().enumerate() {
            if !layer.backdrops.is_empty() {
                self.draw_layers(&mut encoder, canvas, layers, from..at);
                backdrops.look(&mut encoder, layer, self.scale);
                from = at;
            }
        }
        self.draw_layers(&mut encoder, canvas, layers, from..layers.len());
        backdrops.show(&mut encoder, view);
        encoder
    }

    /// One render pass over some of the layers. The first one clears what was there.
    fn draw_layers(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        layers: &[Layer],
        range: std::ops::Range<usize>,
    ) {
        let load = if range.start == 0 {
            wgpu::LoadOp::Clear(wgpu::Color {
                r: 0.02,
                g: 0.02,
                b: 0.02,
                a: 1.0,
            })
        } else {
            wgpu::LoadOp::Load
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        let glass = self
            .backdrops
            .as_ref()
            .and_then(|b| Some((&b.pipeline, b.seen()?)));
        let mut bound = Bound::Nothing;
        for i in range {
            let backdrops = &layers[i].backdrops;
            self.rects.draw(
                &mut pass,
                i,
                &mut bound,
                &self.transforms.rects,
                backdrops,
                glass,
            );
            self.images
                .draw(&mut pass, i, &mut bound, &self.transforms.images);
            self.text
                .draw(&mut pass, i, &mut bound, &self.transforms.glyphs);
        }
    }

    fn upload(&mut self, layers: &[Layer], transforms: &[Transform], stops: &[GradientStop]) {
        self.transforms.upload(
            &self.device,
            &self.queue,
            [
                &self.rects.transforms,
                &self.images.transforms,
                self.text.transforms(),
            ],
            transforms,
        );
        {
            timed!(UploadRects);
            self.rects.upload(&self.device, &self.queue, layers, stops);
        }
        {
            timed!(UploadImages);
            self.images.prepare(&self.device, &self.queue, layers);
        }
        timed!(UploadTexts);
        self.text.prepare(
            &self.device,
            &self.queue,
            self.config.width,
            self.config.height,
            self.scale,
            layers,
        );
    }

    /// Where the carets and lines of a text would be, see `TextPipeline::layout`.
    pub(crate) fn text_layout(
        &mut self,
        text: &str,
        font_size: f32,
        width: f32,
        align: TextAlign,
        look: Look,
    ) -> TextLayout {
        self.text.layout(text, font_size, width, align, look)
    }

    /// `text_layout` of a text that is drawn, which shares its shaping.
    pub fn drawn_text_layout(&mut self, item: &TextItem) -> TextLayout {
        self.text.layout_of(item)
    }

    /// The width and height of `drawn_text_layout`.
    pub fn drawn_text_size(&mut self, item: &TextItem) -> [f32; 2] {
        self.text.size_of(item)
    }

    /// The width of a text without wrapping.
    pub fn measure_text(&mut self, text: &str, font_size: f32, font: Font) -> f32 {
        self.text.measure(text, font_size, font)
    }

    /// Adds the faces in a font file.
    pub fn shared(&self) -> Shared {
        self.shared.clone()
    }

    pub fn load_font(&mut self, data: Vec<u8>) {
        self.text.load_font(data);
    }

    /// Sets what `Font::Default` stands for.
    pub fn set_default_font(&mut self, font: Font) {
        self.text.set_default_font(font);
    }
}

/// The shaders' `screen` uniform: the surface size in logical pixels, which is what positions are
/// given in, and the scale for antialiasing over one physical pixel.
fn write_screen(
    queue: &wgpu::Queue,
    screen: &wgpu::Buffer,
    config: &wgpu::SurfaceConfiguration,
    scale: f32,
) {
    let size = [
        config.width as f32 / scale,
        config.height as f32 / scale,
        scale,
        0.0,
    ];
    queue.write_buffer(screen, 0, bytemuck::cast_slice(&size));
}

#[cfg(test)]
mod test;
