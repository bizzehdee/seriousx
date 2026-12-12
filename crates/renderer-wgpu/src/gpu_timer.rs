//! The GPU time of each frame's drawing (T153): a timestamp written into
//! the frame's encoder before its first pass and after its last, read back
//! without waiting, through a ring of buffers.

use seriousx_core::GPU_TIMER_FEATURES;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::Duration,
};

/// How many frames can be in flight at once; a frame that finds no free
/// buffer is not timed.
const SLOTS: usize = 4;
/// A query resolve must start on this boundary of its buffer.
const RESOLVE_ALIGNMENT: u64 = wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT;
/// The bytes of a slot's two timestamps.
const PAIR_BYTES: u64 = 2 * std::mem::size_of::<u64>() as u64;

const FREE: u8 = 0;
const MAPPING: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;

struct Slot {
    readable: wgpu::Buffer,
    /// Written by the map's callback, on whichever thread polls the device.
    state: Arc<AtomicU8>,
}

pub(crate) struct GpuTimer {
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    slots: Vec<Slot>,
    /// Nanoseconds per timestamp tick.
    period: f32,
    times: Vec<Duration>,
}

impl GpuTimer {
    /// A timer on `device`, or none when it lacks [`GPU_TIMER_FEATURES`].
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(GPU_TIMER_FEATURES) {
            return None;
        }
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("frame timestamps"),
            ty: wgpu::QueryType::Timestamp,
            count: (SLOTS * 2) as u32,
        });
        let resolved = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame timestamps resolved"),
            size: RESOLVE_ALIGNMENT * SLOTS as u64,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let slots = (0..SLOTS)
            .map(|_| Slot {
                readable: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("frame timestamps read back"),
                    size: PAIR_BYTES,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                state: Arc::new(AtomicU8::new(FREE)),
            })
            .collect();
        Some(Self {
            queries,
            resolved,
            slots,
            period: queue.get_timestamp_period(),
            times: Vec::new(),
        })
    }

    /// Takes the times read back since the last call.
    pub(crate) fn take(&mut self) -> Vec<Duration> {
        std::mem::take(&mut self.times)
    }

    /// Reads back the slots whose map has completed, then writes the
    /// frame's first timestamp into a free slot, if there is one.
    pub(crate) fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) -> Option<usize> {
        self.collect();
        let states: Vec<u8> = self
            .slots
            .iter()
            .map(|slot| slot.state.load(Ordering::Acquire))
            .collect();
        let slot = free_slot(&states)?;
        encoder.write_timestamp(&self.queries, (slot * 2) as u32);
        Some(slot)
    }

    /// Writes the frame's last timestamp and copies the pair out.
    pub(crate) fn end(&self, encoder: &mut wgpu::CommandEncoder, slot: usize) {
        let first = (slot * 2) as u32;
        let offset = RESOLVE_ALIGNMENT * slot as u64;
        encoder.write_timestamp(&self.queries, first + 1);
        encoder.resolve_query_set(&self.queries, first..first + 2, &self.resolved, offset);
        encoder.copy_buffer_to_buffer(
            &self.resolved,
            offset,
            &self.slots[slot].readable,
            0,
            PAIR_BYTES,
        );
    }

    /// Asks for the slot's pair once the frame is submitted.
    pub(crate) fn submitted(&self, slot: usize) {
        let state = Arc::clone(&self.slots[slot].state);
        state.store(MAPPING, Ordering::Release);
        self.slots[slot]
            .readable
            .map_async(wgpu::MapMode::Read, .., move |result| {
                state.store(
                    if result.is_ok() { READY } else { FAILED },
                    Ordering::Release,
                );
            });
    }

    fn collect(&mut self) {
        for slot in &self.slots {
            match slot.state.load(Ordering::Acquire) {
                READY => {
                    let ticks = slot.readable.get_mapped_range(..).ok().map(|view| {
                        let word = |at: usize| {
                            u64::from_le_bytes(view[at..at + 8].try_into().unwrap_or([0; 8]))
                        };
                        (word(0), word(8))
                    });
                    slot.readable.unmap();
                    if let Some(time) =
                        ticks.and_then(|(start, end)| ticks_to_time(start, end, self.period))
                    {
                        self.times.push(time);
                    }
                    slot.state.store(FREE, Ordering::Release);
                }
                FAILED => {
                    slot.state.store(FREE, Ordering::Release);
                }
                _ => {}
            }
        }
    }
}

/// The first slot that is free.
fn free_slot(states: &[u8]) -> Option<usize> {
    states.iter().position(|state| *state == FREE)
}

/// The time between two timestamps of `period` nanoseconds a tick; none
/// when the second is before the first.
fn ticks_to_time(start: u64, end: u64, period: f32) -> Option<Duration> {
    let ticks = end.checked_sub(start)?;
    Some(Duration::from_nanos(
        (ticks as f64 * f64::from(period)).round() as u64,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_become_time_by_the_period() {
        assert_eq!(
            ticks_to_time(1_000, 3_500, 1.0),
            Some(Duration::from_nanos(2_500))
        );
        assert_eq!(
            ticks_to_time(0, 24_000, 41.67),
            Some(Duration::from_nanos(1_000_080))
        );
        assert_eq!(ticks_to_time(10, 10, 1.0), Some(Duration::ZERO));
    }

    #[test]
    fn a_reversed_pair_is_dropped() {
        assert_eq!(ticks_to_time(3_500, 1_000, 1.0), None);
    }

    /// Times frames that clear a target on the machine's GPU, and reads the
    /// times back.
    #[tokio::test]
    #[ignore = "needs a GPU with timestamp queries"]
    async fn the_gpu_time_of_a_frame_comes_back() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .expect("a GPU");
        assert!(
            adapter.features().contains(GPU_TIMER_FEATURES),
            "the GPU has no timestamp queries inside encoders"
        );
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: GPU_TIMER_FEATURES,
                ..Default::default()
            })
            .await
            .expect("a device with timestamp queries");
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: 1920,
                    height: 1080,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut timer = GpuTimer::new(&device, &queue).expect("a timer");
        let mut times = Vec::new();

        for _ in 0..20 {
            let mut encoder = device.create_command_encoder(&Default::default());
            let slot = timer.begin(&mut encoder);
            drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLUE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            }));
            if let Some(slot) = slot {
                timer.end(&mut encoder, slot);
            }
            queue.submit([encoder.finish()]);
            if let Some(slot) = slot {
                timer.submitted(slot);
            }
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("the GPU finishes");
            times.extend(timer.take());
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        let _ = timer.begin(&mut encoder);
        times.extend(timer.take());

        assert!(times.len() >= 15, "{} times came back", times.len());
        assert!(
            times.iter().all(|time| *time < Duration::from_millis(50)),
            "{times:?}"
        );
        assert!(times.iter().any(|time| !time.is_zero()), "{times:?}");
        println!("GPU times of a 1080p clear: {times:?}");
    }

    #[test]
    fn the_first_free_slot_is_taken() {
        assert_eq!(free_slot(&[MAPPING, READY, FREE, FREE]), Some(2));
        assert_eq!(free_slot(&[MAPPING, MAPPING, READY, FAILED]), None);
    }
}
