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
    pub clip: [f32; 4],
}

impl Transform {
    pub const IDENTITY: Self = Self {
        rot: [1.0, 0.0],
        shift: [0.0, 0.0],
        clip: [-1e9, -1e9, 1e9, 1e9],
    };

    /// This transform with a rotation around `center` applied first, clockwise on screen.
    pub fn rotated(&self, center: [f32; 2], degrees: f32) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let [c, s] = self.rot;
        let own = Self {
            rot: [cos, sin],
            ..Self::IDENTITY
        };
        let [x, y] = own.apply(center);
        Self {
            rot: [c * cos - s * sin, s * cos + c * sin],
            shift: self.apply([center[0] - x, center[1] - y]),
            clip: self.clip,
        }
    }

    /// From the unrotated space to the window.
    pub fn apply(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [c, s] = self.rot;
        [c * x - s * y + self.shift[0], s * x + c * y + self.shift[1]]
    }

    /// From the window back to the unrotated space.
    pub fn invert(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [c, s] = self.rot;
        let (x, y) = (x - self.shift[0], y - self.shift[1]);
        [c * x + s * y, c * y - s * x]
    }

    /// The upright box around a rotated `[left, top, right, bottom]` rectangle.
    pub fn bounds(&self, rect: [f32; 4]) -> [f32; 4] {
        around(rect, |p| self.apply(p))
    }

    /// `bounds` the other way: from the window back to the unrotated space.
    pub fn local_bounds(&self, rect: [f32; 4]) -> [f32; 4] {
        around(rect, |p| self.invert(p))
    }
}

fn around([l, t, r, b]: [f32; 4], map: impl Fn([f32; 2]) -> [f32; 2]) -> [f32; 4] {
    [[l, t], [r, t], [l, b], [r, b]]
        .into_iter()
        .map(map)
        .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, [x, y]| {
            [a[0].min(x), a[1].min(y), a[2].max(x), a[3].max(y)]
        })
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
