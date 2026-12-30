//! Rects, circles and triangles. Each is one instance, shaped in the fragment shader with a signed
//! distance field, which also antialiases the edges and draws borders. See `wgsl/frame.wgsl`.

use crate::{
    gpu::{
        Bound, Layer,
        instances::Instances,
        pipeline::{Globals, instanced, shader},
    },
    utils::{Color, Corners, Vec2},
};

/// One rect as the GPU reads it. The field order is the shader's vertex layout.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct RectInstance {
    /// Top left corner and size, as they would be without rotation.
    pub pos: Vec2,
    pub size: Vec2,
    pub color: Color,
    pub radius: Corners,
    /// `[left, top, right, bottom]` nothing is drawn outside of, in the same space as `pos`.
    pub clip: crate::utils::Bounds,
    /// Border width inwards from the edge, 0 for none.
    pub border: f32,
    pub border_color: Color,
    /// End color of a linear gradient (the start is `color`).
    pub color2: Color,
    /// Unit gradient direction across the rect; zero means no gradient.
    pub grad_dir: Vec2,
    /// 0 is a rounded rect; 1..=4 is a triangle pointing up, right, down, left; 5 is an ellipse,
    /// 6 a polygon, 7 a star and 8 an arc, which keep their settings in `radius`.
    /// `-1 - shape` draws the soft shadow of that shape, with `border` as the blur, and
    /// `GLASS + shape` a backdrop.
    pub shape: f32,
    /// Index into the frame's transforms, 0 for not rotated.
    pub transform: u32,
    /// The gradient's `GradientStop`s: the first one's index shifted by 8, plus how many. 0 for
    /// none. A backdrop keeps its bend and zoom here, and its blur in `border`.
    pub stops: u32,
}

/// Added to the `shape` of a backdrop. Above all the shapes.
pub const GLASS: f32 = 16.0;

/// A color between the ends of a gradient, as the GPU reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GradientStop {
    /// Linear, unlike a `Color`, so the shader does not convert it for every pixel.
    pub color: [f32; 4],
    pub at: f32,
    pub padding: [f32; 3],
}

impl GradientStop {
    pub fn new(at: f32, color: Color) -> Self {
        let [r, g, b, a] = color.get_color();
        let linear = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        Self {
            color: [linear(r), linear(g), linear(b), a],
            at,
            padding: [0.0; 3],
        }
    }
}

/// Draws all rects of a frame from one instance buffer.
pub struct RectPipeline {
    shader: wgpu::ShaderModule,
    pipeline: wgpu::RenderPipeline,
    instances: Instances<RectInstance>,
}

impl RectPipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, globals: &Globals) -> Self {
        let shader = shader(device, "rects", include_str!("wgsl/frame.wgsl"));
        Self {
            pipeline: pipeline(device, (&shader, "fs"), format, globals, None),
            shader,
            instances: Instances::new(device, "rect instances", 256),
        }
    }

    /// The pipeline for a layer with backdrops, which read what is behind them through `behind`.
    pub fn glass_pipeline(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        globals: &Globals,
        behind: &wgpu::BindGroupLayout,
    ) -> wgpu::RenderPipeline {
        let entry = (&self.shader, "fs_glass");
        pipeline(device, entry, format, globals, Some(behind))
    }

    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layers: &[Layer]) {
        let rects = layers.iter().map(|layer| layer.rects.as_slice());
        self.instances.upload_layers(device, queue, rects);
    }

    /// Draws one layer's rects. `glass` is there for one with backdrops, and is what draws it and
    /// what is behind it.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        layer: usize,
        bound: &mut Bound,
        glass: Option<(&wgpu::RenderPipeline, &wgpu::BindGroup)>,
    ) {
        let Some(range) = self.instances.range(layer) else {
            return;
        };
        if let Some((pipeline, behind)) = glass {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, behind, &[]);
        } else if *bound != Bound::Rects {
            pass.set_pipeline(&self.pipeline);
        }
        if !matches!(bound, Bound::Rects | Bound::Glass) {
            pass.set_vertex_buffer(0, self.instances.slice());
        }
        *bound = match glass {
            Some(_) => Bound::Glass,
            None => Bound::Rects,
        };
        pass.draw(0..4, range);
    }
}

fn pipeline(
    device: &wgpu::Device,
    entry: (&wgpu::ShaderModule, &str),
    format: wgpu::TextureFormat,
    globals: &Globals,
    behind: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4,
        4 => Float32x4, 5 => Float32, 6 => Float32x4, 7 => Float32x4,
        8 => Float32x2, 9 => Float32, 10 => Uint32, 11 => Uint32];
    let globals = &globals.layout;
    instanced::<RectInstance>(device, "rects", entry, format, globals, behind, &attributes)
}
