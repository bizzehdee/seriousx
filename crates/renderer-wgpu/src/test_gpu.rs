//! Helpers for the tests that draw on a GPU.

use seriousx_core::{GraphicsContext, Nv12Planes};

/// A device on the machine's default GPU, with no window.
pub(crate) async fn graphics_with_gpu() -> GraphicsContext {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .expect("this test needs a GPU");
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await
        .expect("the GPU gives a device");
    GraphicsContext {
        instance,
        adapter,
        device,
        queue,
        surface: None,
    }
}

/// A picture of `size` whose every pixel has the NV12 values `y`, `cb`
/// and `cr`.
pub(crate) fn uniform_picture(size: (u32, u32), (y, cb, cr): (u8, u8, u8)) -> Nv12Planes {
    let (luma, chroma) = Nv12Planes::plane_lengths(size).unwrap();
    let uv = [cb, cr].repeat(chroma / 2);
    Nv12Planes::new(size, vec![y; luma], uv).unwrap()
}
