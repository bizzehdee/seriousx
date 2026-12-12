use gpu_video::{VideoAdapterExt, parameters::VideoDeviceDescriptor};
use seriousx_core::Unsupported;

/// The device and queue of an adapter that decodes H.264 in the Main profile,
/// the profile of the console's stream. `gpu-video` must create a device
/// that it is to decode on, so the shared device is requested here.
pub fn request_video_device(
    adapter: &wgpu::Adapter,
) -> Result<(wgpu::Device, wgpu::Queue), Unsupported> {
    let info = adapter
        .video_adapter_info()
        .ok_or_else(|| Unsupported::new("the adapter has no Vulkan Video support"))?;
    let decodes_main = info
        .decode_capabilities
        .h264
        .is_some_and(|h264| h264.main_profile.is_some());
    if !decodes_main {
        return Err(Unsupported::new(
            "the adapter does not decode H.264 in the Main profile",
        ));
    }
    adapter
        .request_device_with_video_support(&VideoDeviceDescriptor {
            // For measuring the GPU time of each frame (T153), when offered.
            wgpu_features: adapter.features() & seriousx_core::GPU_TIMER_FEATURES,
            ..Default::default()
        })
        .map_err(|error| Unsupported::new(format!("the video device failed: {error}")))
}

#[cfg(test)]
mod tests {
    use seriousx_core::graphics_without_gpu;

    use super::*;

    #[tokio::test]
    async fn an_adapter_without_vulkan_video_is_refused_with_the_reason() {
        let gfx = graphics_without_gpu().await;

        let refused = request_video_device(&gfx.adapter).err();

        assert_eq!(
            refused.map(|unsupported| unsupported.reason),
            Some("the adapter has no Vulkan Video support".to_owned())
        );
    }
}
