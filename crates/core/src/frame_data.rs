use crate::{GpuTexture, Nv12Planes};

/// Where the picture of a decoded frame is held.
#[derive(Debug, Clone)]
pub enum FrameData {
    /// The common form. Every renderer accepts it.
    Cpu(Nv12Planes),
    /// The picture stays in GPU memory. A renderer takes it only when it
    /// shares the GPU device with the decoder.
    Gpu(GpuTexture),
}

impl FrameData {
    /// The width and height in pixels.
    pub fn size(&self) -> (u32, u32) {
        match self {
            FrameData::Cpu(planes) => planes.size(),
            FrameData::Gpu(texture) => texture.size,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::VideoFrame;

    fn frame(data: FrameData) -> VideoFrame {
        let now = Instant::now();
        VideoFrame {
            data,
            received_at: now,
            decoded_at: now,
        }
    }

    /// A device of the `noop` backend, which needs no GPU.
    async fn device_without_gpu() -> wgpu::Device {
        let mut instance = wgpu::InstanceDescriptor::new_without_display_handle();
        instance.backends = wgpu::Backends::NOOP;
        instance.backend_options.noop.enable = true;
        let adapter = wgpu::Instance::new(instance)
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .expect("the noop backend has an adapter");
        let (device, _queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .expect("the noop adapter has a device");
        device
    }

    fn plane(
        device: &wgpu::Device,
        size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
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
    }

    #[test]
    fn a_frame_in_system_memory_reports_the_size_of_its_planes() {
        let planes = Nv12Planes::new((6, 4), vec![0; 24], vec![0; 12]).unwrap();

        assert_eq!(frame(FrameData::Cpu(planes)).size(), (6, 4));
    }

    #[tokio::test]
    async fn a_frame_in_gpu_memory_reports_the_size_of_its_texture() {
        let device = device_without_gpu().await;
        let texture = GpuTexture {
            size: (6, 4),
            y: plane(&device, (6, 4), wgpu::TextureFormat::R8Unorm),
            uv: plane(&device, (3, 2), wgpu::TextureFormat::Rg8Unorm),
        };

        assert_eq!(frame(FrameData::Gpu(texture)).size(), (6, 4));
    }
}
