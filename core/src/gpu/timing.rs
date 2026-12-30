//! How long the GPU takes for a frame, from timestamps it writes between the passes. Only built
//! with the `profile` feature.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use crate::renderer::profile::{self, Stage};

/// What a device needs for it.
pub const FEATURES: wgpu::Features =
    wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
/// The start and end of the frame, and of the backdrops of up to 31 layers.
const QUERIES: u32 = 64;
/// Frames that can be on their way back at once. One more than that is not timed.
const SLOTS: usize = 4;
const BYTES: u64 = QUERIES as u64 * 8;

struct Slot {
    buffer: wgpu::Buffer,
    /// Set once the buffer can be read.
    ready: Arc<AtomicBool>,
    /// How many timestamps it is waiting for, 0 when it is free.
    waiting: u32,
}

pub struct GpuTimer {
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    slots: [Slot; SLOTS],
    /// The slot of the frame being recorded, and the timestamps written into it.
    recording: Option<(usize, u32)>,
    /// Nanoseconds per tick.
    period: f32,
}

impl GpuTimer {
    /// `None` if the device cannot time.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(FEATURES) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("timestamps"),
                size: BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        use wgpu::BufferUsages as Usage;
        Some(Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: QUERIES,
            }),
            resolved: buffer(Usage::QUERY_RESOLVE | Usage::COPY_SRC),
            slots: std::array::from_fn(|_| Slot {
                buffer: buffer(Usage::COPY_DST | Usage::MAP_READ),
                ready: Arc::default(),
                waiting: 0,
            }),
            recording: None,
            period: queue.get_timestamp_period(),
        })
    }

    /// Records the times that have come back.
    pub fn collect(&mut self, device: &wgpu::Device) {
        // runs the callbacks of what is done, without waiting for the rest
        let _ = device.poll(wgpu::PollType::Poll);
        for slot in &mut self.slots {
            if slot.waiting == 0 || !slot.ready.swap(false, Ordering::Acquire) {
                continue;
            }
            if let Ok(bytes) = slot.buffer.slice(..).get_mapped_range() {
                let ticks: &[u64] = bytemuck::cast_slice(&bytes);
                let ticks = &ticks[..slot.waiting as usize];
                let between = |from: u64, to: u64| {
                    let nanos = to.saturating_sub(from) as f64 * f64::from(self.period);
                    Duration::from_nanos(nanos as u64)
                };
                // the frame's start, a pair for each layer with backdrops, and its end
                if let [start, pairs @ .., end] = ticks {
                    profile::add(Stage::GpuFrame, between(*start, *end));
                    if !pairs.is_empty() {
                        let pairs = pairs.chunks_exact(2);
                        let backdrops = pairs.map(|pair| between(pair[0], pair[1])).sum();
                        profile::add(Stage::GpuBackdrops, backdrops);
                    }
                }
            }
            slot.buffer.unmap();
            slot.waiting = 0;
        }
    }

    pub fn start(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let free = self.slots.iter().position(|slot| slot.waiting == 0);
        self.recording = free.map(|slot| (slot, 0));
        self.stamp(encoder);
    }

    fn stamp(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if let Some((_, count)) = &mut self.recording {
            encoder.write_timestamp(&self.queries, *count);
            *count += 1;
        }
    }

    /// Runs `f`, which prepares the backdrops of a layer, between two timestamps.
    pub fn backdrops(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        f: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        // the last one is for the end of the frame
        let room = self.recording.is_some_and(|(_, count)| count + 2 < QUERIES);
        if room {
            self.stamp(encoder);
        }
        f(encoder);
        if room {
            self.stamp(encoder);
        }
    }

    pub fn end(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.stamp(encoder);
        if let Some((slot, count)) = self.recording {
            encoder.resolve_query_set(&self.queries, 0..count, &self.resolved, 0);
            let to = &self.slots[slot].buffer;
            encoder.copy_buffer_to_buffer(&self.resolved, 0, to, 0, u64::from(count) * 8);
        }
    }

    /// Asks for the times of the frame that was just submitted.
    pub fn submitted(&mut self) {
        if let Some((slot, count)) = self.recording.take() {
            let slot = &mut self.slots[slot];
            slot.waiting = count;
            let ready = slot.ready.clone();
            slot.buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    ready.store(result.is_ok(), Ordering::Release);
                });
        }
    }
}
