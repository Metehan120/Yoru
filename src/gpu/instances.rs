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

/// Cuts a flat list back into one slice per layer.
pub(super) fn split<'a, T>(
    data: &'a [T],
    ends: &'a [usize],
) -> impl Iterator<Item = &'a [T]> + Clone {
    (0..ends.len()).map(move |i| &data[if i == 0 { 0 } else { ends[i - 1] }..ends[i]])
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

    pub fn upload<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layers: impl Iterator<Item = &'a [T]> + Clone,
    ) {
        self.ends.clear();
        let mut total = 0;
        for layer in layers.clone() {
            total += layer.len();
            self.ends.push(total as u32);
        }
        if total > self.capacity {
            self.capacity = total.next_power_of_two();
            self.buffer = buffer::<T>(device, self.label, self.capacity);
        }
        let mut offset = 0;
        for layer in layers.filter(|layer| !layer.is_empty()) {
            queue.write_buffer(&self.buffer, offset, bytemuck::cast_slice(layer));
            offset += size_of_val(layer) as u64;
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
