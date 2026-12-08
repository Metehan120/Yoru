use crate::utils::{Bounds, Corners, Vec2};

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
    /// A box with rounded corners that nothing is drawn outside of, none if `radius` is zero.
    pub round: Bounds,
    pub radius: Corners,
    /// `rot` and `shift` of the space `round` is in.
    pub space: [f32; 4],
}

impl Transform {
    pub const IDENTITY: Self = Self {
        rot: [1.0, 0.0],
        shift: [0.0, 0.0],
        clip: Bounds::EVERYTHING,
        round: Bounds::ZERO,
        radius: Corners::ZERO,
        space: [1.0, 0.0, 0.0, 0.0],
    };

    /// This transform, also clipping to `round`, which is in its unrotated space.
    pub fn rounded(&self, round: Bounds, radius: Corners) -> Self {
        let ([c, s], [x, y]) = (self.rot, self.shift);
        Self {
            round,
            radius,
            space: [c, s, x, y],
            ..*self
        }
    }

    pub fn is_upright(&self) -> bool {
        self.rot == Self::IDENTITY.rot && self.shift == Self::IDENTITY.shift
    }

    /// Whether a window position is inside the rounded clip.
    pub fn inside_round(&self, point: Vec2) -> bool {
        let radius = self.radius;
        if radius == Corners::ZERO {
            return true;
        }
        let [c, s, x, y] = self.space;
        let space = Self {
            rot: [c, s],
            shift: [x, y],
            ..Self::IDENTITY
        };
        let (start, end) = (self.round.start(), self.round.end());
        let half = (end - start) * 0.5;
        let at = space.invert(point) - start - half;
        let corner = match (at.x() > 0.0, at.y() > 0.0) {
            (false, false) => radius.top_left,
            (true, false) => radius.top_right,
            (true, true) => radius.bottom_right,
            (false, true) => radius.bottom_left,
        };
        let corner = corner.min(half.min_element());
        let [qx, qy] = at.get();
        let q = Vec2::new(qx.abs(), qy.abs()) - half + Vec2::new(corner, corner);
        let [ox, oy] = q.max(Vec2::ZERO).get();
        ox.hypot(oy) + q.x().max(q.y()).min(0.0) <= corner
    }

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
            ..*self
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
