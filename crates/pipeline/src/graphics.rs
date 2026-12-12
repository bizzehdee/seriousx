use std::sync::Arc;

use seriousx_core::GraphicsContext;

/// Why no GPU could be set up.
///
/// The texts come from `wgpu` and name no private value.
#[derive(Debug, thiserror::Error)]
pub enum GraphicsError {
    #[error("no GPU can present to the window: {0}")]
    NoAdapter(String),
    #[error("the GPU device failed: {0}")]
    Device(String),
}

/// The `wgpu` instance that the window's surface and the shared GPU come
/// from.
///
/// The caller makes the surface from it, on the thread that owns the
/// window: some window systems give a window's handle on that thread only.
pub fn create_instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle())
}

/// Sets up the GPU that every decoder and renderer shares, from `instance`
/// and the window's surface made from it.
///
/// It takes the first adapter that can present to the window and decode
/// video, and otherwise the best adapter that can present to the window.
/// Without a window, any adapter can present. With `software`, for the
/// software renderer, it takes `wgpu`'s software adapter and nothing else.
/// Without a window, any adapter can present.
pub async fn create_graphics(
    instance: wgpu::Instance,
    surface: Option<wgpu::Surface<'static>>,
    software: bool,
) -> Result<GraphicsContext, GraphicsError> {
    let surface = surface.map(Arc::new);

    #[cfg(feature = "gpu-video")]
    if !software
        && let Some((adapter, device, queue)) = video_device(&instance, surface.as_deref()).await
    {
        tracing::info!(adapter = %adapter.get_info().name, video_decode = true, "GPU selected");
        return Ok(GraphicsContext {
            instance,
            adapter,
            device,
            queue,
            surface,
        });
    }

    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: software,
            compatible_surface: surface.as_deref(),
            // No untrusted content sees the adapter, so its true limits apply.
            apply_limit_buckets: false,
        })
        .await
        .map_err(|error| GraphicsError::NoAdapter(error.to_string()))?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            // For measuring the GPU time of each frame (T153), when offered.
            required_features: adapter.features() & seriousx_core::GPU_TIMER_FEATURES,
            ..Default::default()
        })
        .await
        .map_err(|error| GraphicsError::Device(error.to_string()))?;
    tracing::info!(
        adapter = %adapter.get_info().name,
        video_decode = false,
        software,
        "GPU selected"
    );
    Ok(GraphicsContext {
        instance,
        adapter,
        device,
        queue,
        surface,
    })
}

/// The first adapter that can present to `surface` and gives a device that
/// decodes video. Each adapter passed over is logged with the reason.
#[cfg(feature = "gpu-video")]
async fn video_device(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'static>>,
) -> Option<(wgpu::Adapter, wgpu::Device, wgpu::Queue)> {
    for adapter in instance.enumerate_adapters(wgpu::Backends::all()).await {
        let name = adapter.get_info().name;
        if surface.is_some_and(|surface| !adapter.is_surface_supported(surface)) {
            tracing::debug!(adapter = %name, "passed over: it cannot present to the window");
            continue;
        }
        match seriousx_decoder_gpu_video::request_video_device(&adapter) {
            Ok((device, queue)) => return Some((adapter, device, queue)),
            Err(unsupported) => {
                tracing::debug!(adapter = %name, reason = %unsupported, "passed over for video decode");
            }
        }
    }
    None
}

#[cfg(test)]
mod software_tests {
    use super::*;

    #[tokio::test]
    #[ignore = "needs a system with a software adapter; run with --ignored"]
    async fn the_software_context_is_on_a_cpu_adapter() {
        let gfx = create_graphics(create_instance(), None, true)
            .await
            .expect("a software adapter is set up");

        assert_eq!(gfx.adapter.get_info().device_type, wgpu::DeviceType::Cpu);
    }
}

#[cfg(all(test, feature = "gpu-video"))]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "needs a GPU with Vulkan Video; run with --ignored"]
    async fn on_a_gpu_with_vulkan_video_the_context_decodes_video() {
        let gfx = create_graphics(create_instance(), None, false)
            .await
            .expect("a GPU is set up");

        assert!(gfx.surface.is_none());
        assert!(
            seriousx_decoder_gpu_video::request_video_device(&gfx.adapter).is_ok(),
            "the chosen adapter {} decodes video",
            gfx.adapter.get_info().name
        );
    }
}
