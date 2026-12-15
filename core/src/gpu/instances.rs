//! A growing instance buffer holding every layer's instances back to back.

use std::{marker::PhantomData, ops::Range};

pub(super) struct Instances<T> {
    buffer: wgpu::Buffer,
    capacity: usize,
    label: &'static str,
    /// Where each layer's instances end.
    ends: Vec<u32>,
    kind: PhantomData<T>,
}

fn buffer<T>(device: &wgpu::Device, label: &str, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (capacity * size_of::<T>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl<T: bytemuck::Pod> Instances<T> {
    pub fn new(device: &wgpu::Device, label: &'static str, capacity: usize) -> Self {
        Self {
            buffer: buffer::<T>(device, label, capacity),
            capacity,
            label,
            ends: Vec::new(),
            kind: PhantomData,
        }
    }

    fn reserve(&mut self, device: &wgpu::Device, total: usize) {
        if total > self.capacity {
            self.capacity = total.next_power_of_two();
            self.buffer = buffer::<T>(device, self.label, self.capacity);
        }
    }

    /// Uploads already packed instances without splitting them back into layers.
    pub fn upload_flat(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        data: &[T],
        ends: &[usize],
    ) {
        self.ends.clear();
        self.ends.extend(ends.iter().map(|&end| end as u32));
        self.reserve(device, data.len());
        if !data.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(data));
        }
    }

    /// Packs disjoint layers directly into a single WGPU staging buffer.
    pub fn upload_layers<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layers: impl Iterator<Item = &'a [T]> + Clone,
    ) {
        self.ends.clear();
        let mut total = 0;
        let mut first = &[][..];
        for layer in layers.clone() {
            if first.is_empty() {
                first = layer;
            }
            total += layer.len();
            self.ends.push(total as u32);
        }
        if total == 0 {
            return;
        }
        self.reserve(device, total);
        if first.len() == total {
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(first));
            return;
        }
        let size = wgpu::BufferSize::new((total * size_of::<T>()) as u64).unwrap();
        if let Some(mut staging) = queue.write_buffer_with(&self.buffer, 0, size) {
            let mut offset = 0;
            for layer in layers.filter(|layer| !layer.is_empty()) {
                let bytes = bytemuck::cast_slice(layer);
                staging
                    .slice(offset..offset + bytes.len())
                    .copy_from_slice(bytes);
                offset += bytes.len();
            }
        }
    }

    /// The instances of a layer, if it has any.
    pub fn range(&self, layer: usize) -> Option<Range<u32>> {
        let start = if layer == 0 { 0 } else { self.ends[layer - 1] };
        let end = self.ends[layer];
        (start < end).then_some(start..end)
    }

    pub fn slice(&self) -> wgpu::BufferSlice<'_> {
        self.buffer.slice(..)
    }
}
