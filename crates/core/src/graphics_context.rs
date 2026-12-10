/// The GPU handles that every decoder and renderer backend shares.
///
/// One device serves both, so that a picture can stay in GPU memory from
/// the decoder to the screen. No backend creates a device of its own.
#[derive(Debug, Clone)]
pub struct GraphicsContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}
