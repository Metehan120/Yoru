//! Rotations, composed on the CPU, so a draw item only carries an index.

use crate::utils::{Bounds, Vec2};

/// Where a rotated node and everything under it end up on screen. Nodes keep their unrotated
/// positions, and this maps those to the window. Index 0 of a frame's list is the identity.
/// Composed on the CPU, so a draw item only carries an index.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Transform {
    /// Cosine and sine of the angle.
    pub rot: [f32; 2],
    pub shift: [f32; 2],
    /// The clip from outside the rotation, which is still upright on screen.
    pub clip: Bounds,
}

impl Transform {
    pub const IDENTITY: Self = Self {
        rot: [1.0, 0.0],
        shift: [0.0, 0.0],
        clip: Bounds::EVERYTHING,
    };

    /// This transform with a rotation around `center` applied first, clockwise on screen.
    pub fn rotated(&self, center: Vec2, degrees: f32) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let [c, s] = self.rot;
        let own = Self {
            rot: [cos, sin],
            ..Self::IDENTITY
        };
        Self {
            rot: [c * cos - s * sin, s * cos + c * sin],
            shift: self.apply(center - own.apply(center)).get(),
            clip: self.clip,
        }
    }

    /// From the unrotated space to the window.
    pub fn apply(&self, point: Vec2) -> Vec2 {
        let ([c, s], [x, y]) = (self.rot, point.get());
        Vec2::new(c * x - s * y, s * x + c * y) + Vec2::from(self.shift)
    }

    /// From the window back to the unrotated space.
    pub fn invert(&self, point: Vec2) -> Vec2 {
        let [c, s] = self.rot;
        let [x, y] = (point - Vec2::from(self.shift)).get();
        Vec2::new(c * x + s * y, c * y - s * x)
    }

    /// The upright box around a rotated one.
    pub fn bounds(&self, rect: Bounds) -> Bounds {
        Bounds::around(rect.corners().map(|p| self.apply(p)))
    }

    /// `bounds` the other way: from the window back to the unrotated space.
    pub fn local_bounds(&self, rect: Bounds) -> Bounds {
        Bounds::around(rect.corners().map(|p| self.invert(p)))
    }
}

/// The transform list on the GPU, with the bind group each pipeline reads it through.
pub struct TransformBuffer {
    buffer: wgpu::Buffer,
    pub rects: wgpu::BindGroup,
    pub images: wgpu::BindGroup,
    pub glyphs: wgpu::BindGroup,
    capacity: usize,
}

impl TransformBuffer {
    /// `layouts` are those of the rect, image and text pipelines.
    pub fn new(
        device: &wgpu::Device,
        [rects, images, glyphs]: [&wgpu::BindGroupLayout; 3],
        capacity: usize,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("transforms"),
            size: (capacity * size_of::<Transform>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = |layout| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("transforms"),
                layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            })
        };
        Self {
            rects: bind(rects),
            images: bind(images),
            glyphs: bind(glyphs),
            buffer,
            capacity,
        }
    }

    /// Writes a frame's transforms, replacing the buffer when it is too small.
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: [&wgpu::BindGroupLayout; 3],
        transforms: &[Transform],
    ) {
        if transforms.len() > self.capacity {
            let capacity = transforms.len().next_power_of_two();
            *self = Self::new(device, layouts, capacity);
        }
        if !transforms.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(transforms));
        }
    }
}
