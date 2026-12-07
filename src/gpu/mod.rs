use std::{cell::RefCell, error::Error, rc::Rc};
mod frame_pipeline;
mod image_pipeline;
mod text_pipeline;

pub use {
    frame_pipeline::FrameElementProperties, image_pipeline::ImageItem, text_pipeline::TextItem,
};

use {crate::gpu::image_pipeline::ImagePipeline, std::sync::Arc};
use {crate::gpu_config::WgpuConfig, winit::window::Window};

use frame_pipeline::RectPipeline;
use wgpu::PresentMode;

use crate::gpu::text_pipeline::TextPipeline;
use crate::utils::{Font, TextAlign, TextLayout};

#[derive(Default)]
pub struct Layer {
    pub rects: Vec<FrameElementProperties>,
    pub images: Vec<ImageItem>,
    pub texts: Vec<TextItem>,
}

/// Which of our pipelines is currently bound on the render pass, so
/// consecutive draws of the same kind skip redundant state changes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bound {
    Nothing,
    Rects,
    Images,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageId(pub(crate) u64);

/// Ids of images nobody holds any more, waiting for the GPU to free their atlas space.
type Freed = Rc<RefCell<Vec<ImageId>>>;

/// Owns an image's space in the atlas: dropping it frees the space. It lives in the node's
/// `Texture`, so removing the node or replacing its pixels is enough.
pub struct ImageHandle {
    pub(crate) id: ImageId,
    freed: Freed,
}

impl Drop for ImageHandle {
    fn drop(&mut self) {
        self.freed.borrow_mut().push(self.id);
    }
}

pub struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    screen: wgpu::Buffer,
    scale: f32,
    rects: RectPipeline,
    text: TextPipeline,
    images: ImagePipeline,
    freed: Freed,
    next: u64,
}

impl Gpu {
    pub fn new(window: Arc<Window>, desired: &WgpuConfig) -> Result<Self, Box<dyn Error>> {
        let size = window.inner_size();
        let scale = window.scale_factor() as f32;
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("could not create a surface for the window: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| format!("no usable GPU: {e}"))?;

        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .map_err(|e| format!("could not open the GPU: {e}"))?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the GPU cannot draw to this window")?;

        let modes = surface.get_capabilities(&adapter).present_modes;
        config.present_mode = match desired.preffered_preset_mode {
            m @ (PresentMode::AutoVsync | PresentMode::AutoNoVsync) => m,
            m if modes.contains(&m) => m,
            PresentMode::Mailbox | PresentMode::Immediate => PresentMode::AutoNoVsync,
            _ => PresentMode::AutoVsync,
        };
        config.desired_maximum_frame_latency =
            desired.desired_maximum_lattency.unwrap_or_else(|| 1);

        surface.configure(&device, &config);
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen size"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        write_screen(&queue, &screen, &config, scale);
        let rects = RectPipeline::new(&device, config.format, &screen);
        let text = TextPipeline::new(&device, &queue, config.format);
        let images = ImagePipeline::new(&device, config.format, &screen);

        Ok(Self {
            surface,
            device,
            queue,
            config,
            screen,
            scale,
            rects,
            text,
            images,
            freed: Freed::default(),
            next: 0,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        write_screen(&self.queue, &self.screen, &self.config, self.scale);
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
        write_screen(&self.queue, &self.screen, &self.config, scale);
    }

    pub fn load_image(&mut self, rgba: &[u8], w: u32, h: u32) -> Option<ImageHandle> {
        // freed space is reclaimed first, so replacing an image can reuse it
        for id in self.freed.borrow_mut().drain(..) {
            self.images.unload(id.0);
        }
        let id = ImageId(self.next);
        if !self.images.load(&self.queue, id.0, rgba, w, h) {
            return None;
        }
        self.next += 1;
        Some(ImageHandle {
            id,
            freed: self.freed.clone(),
        })
    }

    /// Returns false if the frame was skipped and should be retried.
    pub fn draw(&mut self, layers: &[Layer]) -> bool {
        use wgpu::CurrentSurfaceTexture as Frame;
        let frame = match self.surface.get_current_texture() {
            Frame::Success(f) | Frame::Suboptimal(f) => f,
            Frame::Outdated | Frame::Lost => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            _ => return false,
        };

        self.rects.upload(&self.device, &self.queue, layers);
        self.images.prepare(&self.device, &self.queue, layers);
        self.text.prepare(
            &self.device,
            &self.queue,
            self.config.width,
            self.config.height,
            self.scale,
            layers,
        );

        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.02,
                            b: 0.02,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let mut bound = Bound::Nothing;
            for i in 0..layers.len() {
                self.rects.draw(&mut pass, i, &mut bound);
                self.images.draw(&mut pass, i, &mut bound);
                if self.text.draw(&mut pass, i) {
                    bound = Bound::Nothing;
                }
            }
        }

        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        true
    }

    pub fn text_layout(
        &mut self,
        text: &str,
        font_size: f32,
        width: f32,
        align: TextAlign,
        font: Font,
    ) -> TextLayout {
        self.text.layout(text, font_size, width, align, font)
    }

    pub fn measure_text(&mut self, text: &str, font_size: f32, font: Font) -> f32 {
        self.text.measure(text, font_size, font)
    }

    pub fn load_font(&mut self, data: Vec<u8>) {
        self.text.load_font(data);
    }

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
