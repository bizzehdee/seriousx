//! What the renderer measures of each frame for `play --measure` (T153,
//! T155): the GPU time of its drawing, the steps of presenting it, and when
//! the GPU finished it.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use seriousx_core::{GpuDone, PresentSteps, RendererMeasures};

use crate::gpu_timer::GpuTimer;

/// How often the watch checks the device while a frame is in flight. A
/// blocking wait cannot be used: in `wgpu` 30 it holds the device's lock
/// that presenting takes for writing, so it would hold up the draw thread
/// (`wgpu-core`'s `Device::maintain` and `Surface::present`).
const CHECK_EVERY: Duration = Duration::from_micros(250);
/// How long the watch sleeps with no frame in flight before it looks again.
const IDLE: Duration = Duration::from_millis(100);

pub(crate) struct FrameMeasure {
    /// None where the device has no timestamp queries.
    pub(crate) timer: Option<GpuTimer>,
    steps: Vec<PresentSteps>,
    /// None when its thread could not start.
    done: Option<DoneWatch>,
}

impl FrameMeasure {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let timer = GpuTimer::new(device, queue);
        if timer.is_none() {
            tracing::info!("the GPU time is not measured: the device has no timestamp queries");
        }
        let done = DoneWatch::start(device.clone())
            .inspect_err(|error| {
                tracing::warn!(%error, "when the GPU finishes a frame is not measured");
            })
            .ok();
        Self {
            timer,
            steps: Vec::new(),
            done,
        }
    }

    /// Notes a picture presented at `presented`, whose last packet arrived
    /// at `received`, and asks to know when the GPU finishes it.
    pub(crate) fn presented(
        &mut self,
        queue: &wgpu::Queue,
        steps: PresentSteps,
        (received, presented): (Instant, Instant),
    ) {
        self.steps.push(steps);
        if let Some(done) = &self.done {
            done.watch(queue, received, presented);
        }
    }

    pub(crate) fn take(&mut self) -> RendererMeasures {
        RendererMeasures {
            gpu: self.timer.as_mut().map(GpuTimer::take).unwrap_or_default(),
            steps: std::mem::take(&mut self.steps),
            gpu_done: self.done.as_ref().map(DoneWatch::take).unwrap_or_default(),
        }
    }
}

/// A thread of its own, `gpu done watch`, that checks the device every
/// [`CHECK_EVERY`] while a frame is in flight, so that each frame's
/// completion callback runs, and notes its time, soon after the GPU
/// finishes it.
struct DoneWatch {
    in_flight: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    sender: Sender<GpuDone>,
    done: Receiver<GpuDone>,
}

impl DoneWatch {
    fn start(device: wgpu::Device) -> std::io::Result<Self> {
        let in_flight = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new()
            .name("gpu done watch".to_owned())
            .spawn({
                let in_flight = Arc::clone(&in_flight);
                let stop = Arc::clone(&stop);
                move || check(&device, &in_flight, &stop)
            })?;
        let (sender, done) = mpsc::channel();
        Ok(Self {
            in_flight,
            stop,
            thread: Some(thread),
            sender,
            done,
        })
    }

    /// Asks to know when the GPU finishes the work submitted so far.
    fn watch(&self, queue: &wgpu::Queue, received: Instant, presented: Instant) {
        let in_flight = Arc::clone(&self.in_flight);
        let sender = self.sender.clone();
        in_flight.fetch_add(1, Ordering::AcqRel);
        queue.on_submitted_work_done(move || {
            let now = Instant::now();
            in_flight.fetch_sub(1, Ordering::AcqRel);
            let _ = sender.send(done_at(now, received, presented));
        });
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }

    fn take(&self) -> Vec<GpuDone> {
        self.done.try_iter().collect()
    }
}

impl Drop for DoneWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

/// The watch's loop: checks the device without waiting while a frame is
/// in flight, and sleeps otherwise.
fn check(device: &wgpu::Device, in_flight: &AtomicUsize, stop: &AtomicBool) {
    while !stop.load(Ordering::Acquire) {
        if in_flight.load(Ordering::Acquire) == 0 {
            std::thread::park_timeout(IDLE);
            continue;
        }
        let _ = device.poll(wgpu::PollType::Poll);
        std::thread::sleep(CHECK_EVERY);
    }
}

fn done_at(now: Instant, received: Instant, presented: Instant) -> GpuDone {
    GpuDone {
        after_present: now.saturating_duration_since(presented),
        after_received: now.saturating_duration_since(received),
    }
}

#[cfg(test)]
mod tests {
    use seriousx_core::graphics_without_gpu;

    use super::*;

    #[test]
    fn done_counts_from_the_present_and_from_the_last_packet() {
        let received = Instant::now();
        let presented = received + Duration::from_micros(400);
        let now = presented + Duration::from_micros(900);

        assert_eq!(
            done_at(now, received, presented),
            GpuDone {
                after_present: Duration::from_micros(900),
                after_received: Duration::from_micros(1_300),
            }
        );
    }

    #[test]
    fn a_frame_finished_before_its_present_returned_counts_as_zero() {
        let presented = Instant::now();

        let done = done_at(presented - Duration::from_micros(5), presented, presented);

        assert_eq!(done.after_present, Duration::ZERO);
    }

    #[tokio::test]
    async fn the_watch_notes_each_submission_finished() {
        let gfx = graphics_without_gpu().await;
        let mut measure = FrameMeasure::new(&gfx.device, &gfx.queue);
        let steps = PresentSteps {
            acquire: Duration::ZERO,
            upload: None,
            draw: Duration::ZERO,
            present: Duration::ZERO,
        };

        for _ in 0..3 {
            gfx.queue.submit([]);
            let now = Instant::now();
            measure.presented(&gfx.queue, steps, (now, now));
        }
        let (mut done, mut taken) = (Vec::new(), Vec::new());
        let started = Instant::now();
        while done.len() < 3 && started.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(1));
            let measures = measure.take();
            done.extend(measures.gpu_done);
            taken.extend(measures.steps);
        }

        assert_eq!(done.len(), 3);
        assert_eq!(taken, vec![steps; 3]);
    }

    /// On the machine's GPU, each frame's finish comes back soon after its
    /// present.
    #[tokio::test]
    #[ignore = "needs a GPU"]
    async fn the_gpu_finishes_each_frame_soon_after_its_present() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .expect("a GPU");
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .expect("a device");
        // On the NVIDIA GPU under Vulkan, work submitted just after the
        // device is made finishes only once the driver is ready, 16 to 71 ms
        // later (#200). The client draws its window long before a session's
        // frames, so the test waits for a ready device too.
        queue.submit([device.create_command_encoder(&Default::default()).finish()]);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the first submission finishes");
        let mut measure = FrameMeasure::new(&device, &queue);
        let steps = PresentSteps {
            acquire: Duration::ZERO,
            upload: None,
            draw: Duration::ZERO,
            present: Duration::ZERO,
        };
        let mut done = Vec::new();

        for _ in 0..20 {
            queue.submit([device.create_command_encoder(&Default::default()).finish()]);
            let now = Instant::now();
            measure.presented(&queue, steps, (now, now));
            std::thread::sleep(Duration::from_millis(16));
            done.extend(measure.take().gpu_done);
        }

        assert!(done.len() >= 19, "{} came back", done.len());
        assert!(
            done.iter()
                .all(|done| done.after_present < Duration::from_millis(16)),
            "{done:?}"
        );
        println!(
            "GPU done after present: {:?}",
            done.iter()
                .map(|done| done.after_present)
                .collect::<Vec<_>>()
        );
    }

    /// The watch's thread is joined when the measure is dropped, so the
    /// drop returns only once the thread has ended.
    #[tokio::test]
    async fn dropping_the_measure_ends_its_watch() {
        let gfx = graphics_without_gpu().await;
        let measure = FrameMeasure::new(&gfx.device, &gfx.queue);
        assert!(
            measure
                .done
                .as_ref()
                .is_some_and(|done| done.thread.is_some())
        );
        let started = Instant::now();

        drop(measure);

        assert!(started.elapsed() < IDLE * 2, "{:?}", started.elapsed());
    }
}
