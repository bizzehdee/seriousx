use crate::GraphicsContext;

/// A `GraphicsContext` on the `noop` backend of `wgpu`, for tests on a
/// machine without a GPU. It creates textures and views, and draws nothing.
/// It has no window, and so no surface.
///
/// # Panics
///
/// When `wgpu` was built without its `noop` feature. The feature
/// `test-support` of this crate turns it on.
pub async fn graphics_without_gpu() -> GraphicsContext {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::NOOP;
    descriptor.backend_options.noop.enable = true;
    let instance = wgpu::Instance::new(descriptor);
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .expect("the noop backend has an adapter");
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await
        .expect("the noop adapter has a device");
    GraphicsContext {
        instance,
        adapter,
        device,
        queue,
        surface: None,
    }
}
