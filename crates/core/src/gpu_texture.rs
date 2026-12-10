/// A picture in NV12 form in GPU memory.
#[derive(Debug, Clone)]
pub struct GpuTexture {
    /// The width and height in pixels.
    pub size: (u32, u32),
    /// The luma plane, in the format `R8Unorm`.
    pub y: wgpu::TextureView,
    /// The chroma plane, in the format `Rg8Unorm`, with Cb in the first
    /// channel.
    pub uv: wgpu::TextureView,
    /// The device that holds the views. No other device can use them.
    /// Devices compare equal only within one `wgpu` instance.
    pub device: wgpu::Device,
}
