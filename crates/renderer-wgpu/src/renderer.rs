use std::time::{Duration, Instant};

use seriousx_core::{
    FrameData, GraphicsContext, OverPainter, PaintTarget, PresentMode, PresentSteps, RenderError,
    Renderer, RendererMeasures, SLOW_PRESENT_STEP, ScalingFilter, Snapshot, Unsupported,
    VideoFrame, ViewMode, WindowSurface,
};

use crate::{
    Nv12Painter, frame_measure::FrameMeasure, gpu_timer::GpuTimer, present_mode_choice,
    snapshot::Snapshots,
};

/// Presents frames in system memory on the window's surface.
///
/// The caller reports the window's size with `resize` before the first
/// frame. Until then, and while the window has no area, frames are dropped.
pub struct WgpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: WindowSurface,
    config: wgpu::SurfaceConfiguration,
    /// Whether the window has an area.
    has_area: bool,
    /// The change of the surface that is configured; none when it has to be
    /// configured before the next frame.
    configured: Option<u64>,
    painter: Nv12Painter,
    /// How pictures are placed: a new painter is told again.
    view_mode: ViewMode,
    /// With measuring asked for: what is measured of each frame (T153,
    /// T155).
    measure: Option<FrameMeasure>,
    /// The picture being presented, while measuring: its last packet's
    /// arrival and its upload's time.
    presenting: Option<(Instant, Option<Duration>)>,
    /// The snapshot asked for, for a screenshot (#208).
    snapshots: Snapshots,
}

impl WgpuRenderer {
    pub fn new(
        gfx: &GraphicsContext,
        present_mode: PresentMode,
        scaling: ScalingFilter,
    ) -> Result<Self, Unsupported> {
        let surface = gfx
            .surface
            .clone()
            .ok_or_else(|| Unsupported::new("the graphics context has no window surface"))?;
        let capabilities = surface
            .hold()
            .surface
            .as_ref()
            .ok_or_else(|| Unsupported::new("the window has no surface now"))?
            .get_capabilities(&gfx.adapter);
        let views = gfx
            .adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS);
        let format = surface_format(&capabilities.formats, views).ok_or_else(|| {
            Unsupported::new("the GPU cannot present 8-bit colour to this window")
        })?;
        let (mode, fell_back) =
            present_mode_choice::choose(present_mode, &capabilities.present_modes);
        if fell_back {
            tracing::warn!(wanted = ?present_mode, used = ?mode, "the driver lacks the present mode");
        }
        let target_format = format.remove_srgb_suffix();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: 0,
            height: 0,
            present_mode: mode,
            desired_maximum_frame_latency: 1,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: if target_format == format {
                Vec::new()
            } else {
                vec![target_format]
            },
        };
        tracing::debug!(?format, present_mode = ?mode, "renderer ready");
        Ok(Self {
            device: gfx.device.clone(),
            queue: gfx.queue.clone(),
            surface,
            painter: Nv12Painter::new(&gfx.device, &gfx.queue, target_format, scaling),
            view_mode: ViewMode::default(),
            config,
            has_area: false,
            configured: None,
            measure: None,
            presenting: None,
            snapshots: Snapshots::default(),
        })
    }

    fn configure(&mut self) {
        self.has_area = self.config.width > 0 && self.config.height > 0;
        self.configured = None;
    }

    /// Draws `picture`, or black without one, and `over`, on the surface's
    /// next texture, and shows it.
    fn show(
        &mut self,
        picture: Option<&FrameData>,
        over: &mut dyn OverPainter,
    ) -> Result<(), RenderError> {
        let shared = self.surface.clone();
        let held = shared.hold();
        let Some(surface) = &held.surface else {
            tracing::trace!("frame dropped: the window has no surface");
            return Ok(());
        };
        if self.configured != Some(held.change) {
            surface.configure(&self.device, &self.config);
            self.configured = Some(held.change);
        }
        let started = Instant::now();
        let acquired = surface.get_current_texture();
        let acquire = started.elapsed();
        note_slow_step("acquire the surface texture", started);
        match acquired {
            wgpu::CurrentSurfaceTexture::Success(texture) => {
                self.draw_and_present(texture, picture, over, acquire);
            }
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                self.draw_and_present(texture, picture, over, acquire);
                self.configure();
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                tracing::debug!("frame dropped: the surface changed");
                self.configure();
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                tracing::debug!("frame dropped: the surface is not ready");
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(RenderError::Failed(
                    "the surface did not give a texture".to_owned(),
                ));
            }
        }
        Ok(())
    }

    fn draw_and_present(
        &mut self,
        texture: wgpu::SurfaceTexture,
        picture: Option<&FrameData>,
        over: &mut dyn OverPainter,
        acquire: Duration,
    ) {
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.target_format()),
            ..Default::default()
        });
        let started = Instant::now();
        draw_frame(
            &self.device,
            &self.queue,
            &mut self.painter,
            (&view, (self.config.width, self.config.height)),
            picture,
            over,
            self.measure
                .as_mut()
                .and_then(|measure| measure.timer.as_mut()),
        );
        let draw = started.elapsed();
        note_slow_step("draw and submit", started);
        let started = Instant::now();
        self.queue.present(texture);
        let presented = Instant::now();
        note_slow_step("present the surface texture", started);
        if let (Some(measure), Some((received, upload))) =
            (&mut self.measure, self.presenting.take())
        {
            let steps = PresentSteps {
                acquire,
                upload,
                draw,
                present: presented.duration_since(started),
            };
            measure.presented(&self.queue, steps, (received, presented));
        }
    }
}

/// The first of the `offered` formats with 8-bit colour. The renderer draws
/// without sRGB encoding, so an sRGB format needs a view of another format.
/// Without `views` the adapter allows none, as on a phone with Android 12
/// (#270), and only a format without sRGB will do.
fn surface_format(offered: &[wgpu::TextureFormat], views: bool) -> Option<wgpu::TextureFormat> {
    offered.iter().copied().find(|format| {
        let drawn = format.remove_srgb_suffix();
        matches!(
            drawn,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
        ) && (views || drawn == *format)
    })
}

/// Logs `step` as slow when it has taken longer than [`SLOW_PRESENT_STEP`]
/// since `started` (bug B21).
fn note_slow_step(step: &'static str, started: Instant) {
    let took = started.elapsed();
    if took > SLOW_PRESENT_STEP {
        tracing::warn!(
            step,
            ms = took.as_secs_f64() * 1000.0,
            "a step of presenting was slow"
        );
    }
}

/// Records and submits one frame into `target`, a view and its width and
/// height in pixels: `picture`, or black without one, then `over`.
fn draw_frame(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    painter: &mut Nv12Painter,
    (view, size): (&wgpu::TextureView, (u32, u32)),
    picture: Option<&FrameData>,
    over: &mut dyn OverPainter,
    mut timer: Option<&mut GpuTimer>,
) {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let timed = timer.as_mut().and_then(|timer| timer.begin(&mut encoder));
    match picture {
        None => painter.clear(&mut encoder, view),
        Some(FrameData::Cpu(_)) => painter.draw(device, queue, &mut encoder, view, size),
        Some(FrameData::Gpu(gpu)) => {
            painter.draw_gpu_picture(device, queue, &mut encoder, view, size, gpu);
        }
    }
    let before = over.paint(PaintTarget {
        device,
        queue,
        encoder: &mut encoder,
        view,
        size,
    });
    if let (Some(timer), Some(slot)) = (timer.as_deref(), timed) {
        timer.end(&mut encoder, slot);
    }
    queue.submit(before.into_iter().chain([encoder.finish()]));
    if let Some(timer) = timer {
        if let Some(slot) = timed {
            timer.submitted(slot);
        }
        // Runs the read-back callbacks of earlier frames without waiting.
        let _ = device.poll(wgpu::PollType::Poll);
    }
}

impl Renderer for WgpuRenderer {
    /// True: the renderer draws on the shared device, which holds every
    /// decoder's pictures.
    fn accepts_gpu_frames(&self) -> bool {
        true
    }

    fn present(
        &mut self,
        frame: VideoFrame,
        over: &mut dyn OverPainter,
    ) -> Result<(), RenderError> {
        check_device(&self.device, &frame.data)?;
        self.snapshots.draw(&self.device, &self.queue, &frame.data);
        if !self.has_area {
            tracing::debug!("frame dropped: the window has no area");
            return Ok(());
        }
        let started = Instant::now();
        let uploaded = if let FrameData::Cpu(picture) = &frame.data {
            self.painter.upload(&self.device, &self.queue, picture);
            Some(started.elapsed())
        } else {
            None
        };
        if self.measure.is_some() {
            self.presenting = Some((frame.received_at, uploaded));
        }
        let shown = self.show(Some(&frame.data), over);
        self.presenting = None;
        shown
    }

    fn redraw(&mut self, over: &mut dyn OverPainter) -> Result<(), RenderError> {
        if !self.has_area {
            return Ok(());
        }
        self.show(None, over)
    }

    fn target_format(&self) -> wgpu::TextureFormat {
        self.config.format.remove_srgb_suffix()
    }

    fn resize(&mut self, (width, height): (u32, u32)) {
        self.config.width = width;
        self.config.height = height;
        self.configure();
    }

    fn set_scaling_filter(&mut self, filter: ScalingFilter) {
        self.painter = Nv12Painter::new(&self.device, &self.queue, self.target_format(), filter);
        self.painter.set_view_mode(self.view_mode);
        tracing::info!(scaling_filter = ?filter, "the scaling filter changed");
    }

    fn set_view_mode(&mut self, mode: ViewMode) {
        self.view_mode = mode;
        self.painter.set_view_mode(mode);
    }

    fn measure(&mut self) {
        if self.measure.is_none() {
            self.measure = Some(FrameMeasure::new(&self.device, &self.queue));
        }
    }

    fn take_measures(&mut self) -> RendererMeasures {
        self.measure
            .as_mut()
            .map(FrameMeasure::take)
            .unwrap_or_default()
    }

    fn gpu_memory(&self) -> Option<u64> {
        self.device
            .generate_allocator_report()
            .map(|report| report.total_reserved_bytes)
    }
    fn snapshot_next(&mut self) -> bool {
        self.snapshots.ask();
        true
    }

    fn take_snapshot(&mut self) -> Option<Result<Snapshot, RenderError>> {
        self.snapshots.take(&self.device)
    }
}

/// A picture in GPU memory can be drawn only on the device that holds it.
fn check_device(own: &wgpu::Device, picture: &FrameData) -> Result<(), RenderError> {
    match picture {
        FrameData::Gpu(gpu) if gpu.device != *own => Err(RenderError::GpuFrameNotAccepted),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use seriousx_core::{GpuTexture, Nv12Planes, graphics_without_gpu};

    use super::*;

    #[test]
    fn without_views_of_another_format_the_surface_has_none_with_srgb() {
        use wgpu::TextureFormat::{Bgra8Unorm, Rgb10a2Unorm, Rgba8Unorm, Rgba8UnormSrgb};
        let offered = [Rgb10a2Unorm, Rgba8UnormSrgb, Rgba8Unorm, Bgra8Unorm];

        assert_eq!(surface_format(&offered, true), Some(Rgba8UnormSrgb));
        assert_eq!(surface_format(&offered, false), Some(Rgba8Unorm));
        assert_eq!(surface_format(&[Rgba8UnormSrgb], false), None);
        assert_eq!(surface_format(&[Rgb10a2Unorm], true), None);
    }

    /// A painter that records the size of each target it is given.
    #[derive(Default)]
    struct Recording {
        sizes: Vec<(u32, u32)>,
    }

    impl OverPainter for Recording {
        fn paint(&mut self, target: PaintTarget<'_>) -> Vec<wgpu::CommandBuffer> {
            self.sizes.push(target.size);
            Vec::new()
        }
    }

    fn target(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
    }

    #[tokio::test]
    async fn the_painter_paints_once_over_black_and_over_each_picture() {
        let gfx = graphics_without_gpu().await;
        let mut painter = Nv12Painter::new(
            &gfx.device,
            &gfx.queue,
            wgpu::TextureFormat::Rgba8Unorm,
            ScalingFilter::default(),
        );
        let planes = Nv12Planes::new((2, 2), vec![16; 4], vec![128; 2]).unwrap();
        painter.upload(&gfx.device, &gfx.queue, &planes);
        let gpu = gpu_picture(&gfx.device);
        let view = target(&gfx.device, (64, 36));
        let mut over = Recording::default();
        let scope = gfx.device.push_error_scope(wgpu::ErrorFilter::Validation);

        for picture in [None, Some(&FrameData::Cpu(planes.clone())), Some(&gpu)] {
            draw_frame(
                &gfx.device,
                &gfx.queue,
                &mut painter,
                (&view, (64, 36)),
                picture,
                &mut over,
                None,
            );
        }

        let error = scope.pop().await;
        assert!(error.is_none(), "{error:?}");
        assert_eq!(over.sizes, [(64, 36); 3]);
    }

    fn gpu_picture(device: &wgpu::Device) -> FrameData {
        let view = |format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d {
                        width: 2,
                        height: 2,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        FrameData::Gpu(GpuTexture {
            size: (2, 2),
            y: view(wgpu::TextureFormat::R8Unorm),
            uv: view(wgpu::TextureFormat::Rg8Unorm),
            device: device.clone(),
        })
    }

    #[tokio::test]
    async fn a_picture_on_the_own_device_is_taken() {
        let gfx = graphics_without_gpu().await;

        assert_eq!(check_device(&gfx.device, &gpu_picture(&gfx.device)), Ok(()));
    }

    #[tokio::test]
    async fn a_picture_on_another_device_is_refused() {
        // From the same instance: `wgpu` tells devices apart by an index that
        // each instance counts on its own.
        let own = graphics_without_gpu().await;
        let (other, _queue) = own
            .adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .expect("the noop adapter gives a second device");

        assert_eq!(
            check_device(&own.device, &gpu_picture(&other)),
            Err(RenderError::GpuFrameNotAccepted)
        );
    }

    #[tokio::test]
    async fn a_picture_in_system_memory_is_always_taken() {
        let gfx = graphics_without_gpu().await;
        let planes = Nv12Planes::new((2, 2), vec![16; 4], vec![128; 2]).unwrap();

        assert_eq!(check_device(&gfx.device, &FrameData::Cpu(planes)), Ok(()));
    }
}
