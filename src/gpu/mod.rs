mod image_pipeline;
mod rect_pipeline;
mod text_pipeline;

pub use {
    image_pipeline::ImageItem, rect_pipeline::RectElementProperties, text_pipeline::TextItem,
};

use winit::window::Window;
use {crate::gpu::image_pipeline::ImagePipeline, std::sync::Arc};

use rect_pipeline::RectPipeline;

use crate::gpu::text_pipeline::TextPipeline;

#[derive(Default)]
pub struct Layer {
    pub rects: Vec<RectElementProperties>,
    pub images: Vec<ImageItem>,
    pub texts: Vec<TextItem>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageId(pub(crate) u64);

pub struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    rects: RectPipeline,
    text: TextPipeline,
    images: ImagePipeline,
    next: u64,
}

impl Gpu {
    pub fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window).unwrap();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .unwrap();
        config.present_mode = wgpu::PresentMode::Fifo;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&device, &config);
        let rects = RectPipeline::new(&device, config.format);
        let text = TextPipeline::new(&device, &queue, config.format);
        let images = ImagePipeline::new(&device, config.format);

        Self {
            surface,
            device,
            queue,
            config,
            rects,
            text,
            images,
            next: 0,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn load_image(&mut self, rgba: &[u8], w: u32, h: u32) -> Option<ImageId> {
        let id = ImageId(self.next);
        if !self.images.load(&self.queue, id.0, rgba, w, h) {
            return None;
        }
        self.next += 1;
        Some(id)
    }

    /// Returns false if the frame was skipped and should be retried.
    pub fn draw(&mut self, mut layers: Vec<Layer>) -> bool {
        use wgpu::CurrentSurfaceTexture as Frame;
        let frame = match self.surface.get_current_texture() {
            Frame::Success(f) | Frame::Suboptimal(f) => f,
            Frame::Outdated | Frame::Lost => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            _ => return false,
        };

        let screen = [self.config.width as f32, self.config.height as f32];
        self.rects
            .upload(&self.device, &self.queue, screen, &layers);
        self.images
            .prepare(&self.device, &self.queue, screen, &layers);
        let texts = layers
            .iter_mut()
            .map(|l| std::mem::take(&mut l.texts))
            .collect();
        self.text.prepare(
            &self.device,
            &self.queue,
            self.config.width,
            self.config.height,
            texts,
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
            for i in 0..layers.len() {
                self.rects.draw(&mut pass, i);
                self.images.draw(&mut pass, i);
                self.text.draw(&mut pass, i);
            }
        }

        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        true
    }

    pub fn measure_text(&mut self, text: &str, font_size: f32) -> f32 {
        self.text.measure(text, font_size)
    }
}
