//! Snapshots for screenshots (#208): a presented picture drawn again at its
//! own size, with the bilinear filter and nothing over it, and read back to
//! system memory without waiting for the GPU.

use std::sync::mpsc::{self, Receiver, TryRecvError};

use seriousx_core::{FrameData, RenderError, ScalingFilter, Snapshot};

use crate::Nv12Painter;

/// The format the snapshot is drawn in: the bytes a [`Snapshot`] holds.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BYTES_PER_PIXEL: u32 = 4;

/// The snapshot asked for, and the one being read back.
#[derive(Default)]
pub(crate) struct Snapshots {
    /// Made on the first snapshot, so that a session without one costs
    /// nothing. Its own painter, so that the window's scaling filter, its
    /// sharpening and its uniforms play no part.
    painter: Option<Nv12Painter>,
    asked: bool,
    reading: Option<Reading>,
}

/// A snapshot copied to a buffer that is being mapped.
struct Reading {
    buffer: wgpu::Buffer,
    size: (u32, u32),
    padded_row: u32,
    mapped: Receiver<Result<(), wgpu::BufferAsyncError>>,
}

impl Snapshots {
    /// Asks for a snapshot of the next picture drawn.
    pub(crate) fn ask(&mut self) {
        self.asked = true;
    }

    /// Draws `picture` into a texture of its own size and starts reading it
    /// back, when a snapshot was asked for and none is being read.
    pub(crate) fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, picture: &FrameData) {
        if !self.asked || self.reading.is_some() {
            return;
        }
        self.asked = false;
        let size = picture.size();
        let painter = self.painter.get_or_insert_with(|| {
            Nv12Painter::new(device, queue, FORMAT, ScalingFilter::Bilinear)
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("snapshot"),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("snapshot"),
        });
        match picture {
            FrameData::Cpu(planes) => {
                painter.upload(device, queue, planes);
                painter.draw(device, queue, &mut encoder, &view, size);
            }
            FrameData::Gpu(gpu) => {
                painter.draw_gpu_picture(device, queue, &mut encoder, &view, size, gpu);
            }
        }
        let padded_row = (size.0 * BYTES_PER_PIXEL).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("snapshot read-back"),
            size: u64::from(padded_row) * u64::from(size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(size.1),
                },
            },
            extent(size),
        );
        queue.submit([encoder.finish()]);
        let (done, mapped) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // The receiver is gone only when the renderer was dropped.
            let _ = done.send(result);
        });
        self.reading = Some(Reading {
            buffer,
            size,
            padded_row,
            mapped,
        });
    }

    /// The snapshot being read, once the GPU has finished it, or why it
    /// failed; none while it is not ready or none was drawn.
    pub(crate) fn take(&mut self, device: &wgpu::Device) -> Option<Result<Snapshot, RenderError>> {
        let reading = self.reading.as_ref()?;
        // Runs the mapping's callback if the GPU is done, without waiting.
        let _ = device.poll(wgpu::PollType::Poll);
        let mapped = match reading.mapped.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Ok(result) => result.map_err(|error| {
                RenderError::Failed(format!("the snapshot could not be read back: {error}"))
            }),
            Err(TryRecvError::Disconnected) => Err(RenderError::Failed(
                "the snapshot's read-back ended without an answer".into(),
            )),
        };
        let reading = self.reading.take()?;
        Some(mapped.and_then(|()| reading.unpadded()))
    }
}

impl Reading {
    /// The mapped picture without the padding at the end of each row.
    fn unpadded(self) -> Result<Snapshot, RenderError> {
        let row = (self.size.0 * BYTES_PER_PIXEL) as usize;
        let rgba = {
            let bytes = self.buffer.get_mapped_range(..).map_err(|error| {
                RenderError::Failed(format!("the snapshot could not be read back: {error}"))
            })?;
            bytes
                .chunks(self.padded_row as usize)
                .flat_map(|padded| &padded[..row])
                .copied()
                .collect()
        };
        self.buffer.unmap();
        Ok(Snapshot {
            size: self.size,
            rgba,
        })
    }
}

fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

#[cfg(test)]
mod tests {
    use seriousx_core::{GpuTexture, GraphicsContext};

    use super::*;
    use crate::test_gpu::{graphics_with_gpu, uniform_picture};

    /// Takes the snapshot drawn, waiting for the GPU.
    fn wait_for(snapshots: &mut Snapshots, gfx: &GraphicsContext) -> Result<Snapshot, RenderError> {
        gfx.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes");
        snapshots.take(&gfx.device).expect("the snapshot is ready")
    }

    /// The picture copied into plane textures, as a GPU decoder gives it.
    fn in_gpu_memory(gfx: &GraphicsContext, picture: &seriousx_core::Nv12Planes) -> GpuTexture {
        let plane = |label, size: (u32, u32), format, bytes: &[u8], row| {
            let texture = gfx.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent(size),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            gfx.queue.write_texture(
                texture.as_image_copy(),
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(size.1),
                },
                extent(size),
            );
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let chroma = picture.chroma_size();
        GpuTexture {
            size: picture.size(),
            y: plane(
                "luma",
                picture.size(),
                wgpu::TextureFormat::R8Unorm,
                picture.y(),
                picture.size().0,
            ),
            uv: plane(
                "chroma",
                chroma,
                wgpu::TextureFormat::Rg8Unorm,
                picture.uv(),
                chroma.0 * 2,
            ),
            device: gfx.device.clone(),
        }
    }

    #[tokio::test]
    #[ignore = "needs a GPU; run with --ignored"]
    async fn a_picture_comes_back_at_its_own_size_in_bt709_colour() {
        let gfx = graphics_with_gpu().await;
        // An odd width, so that the rows need padding to 256 bytes.
        let size = (67, 5);
        let picture = uniform_picture(size, (63, 102, 240));
        let from_memory = FrameData::Cpu(picture.clone());
        let from_gpu = FrameData::Gpu(in_gpu_memory(&gfx, &picture));

        for (path, frame) in [("system memory", from_memory), ("GPU memory", from_gpu)] {
            let mut snapshots = Snapshots::default();
            snapshots.ask();
            snapshots.draw(&gfx.device, &gfx.queue, &frame);
            let snapshot = wait_for(&mut snapshots, &gfx).expect("the snapshot is read back");

            assert_eq!(snapshot.size, size, "{path}");
            assert_eq!(snapshot.rgba.len(), 67 * 5 * 4, "{path}");
            for pixel in snapshot.rgba.chunks(4) {
                let red = [255, 0, 0, 255];
                let close = pixel.iter().zip(red).all(|(&a, e)| a.abs_diff(e) <= 3);
                assert!(close, "{path}: {pixel:?}, expected about {red:?}");
            }
        }
    }

    #[tokio::test]
    #[ignore = "needs a GPU; run with --ignored"]
    async fn nothing_is_drawn_or_taken_without_a_request() {
        let gfx = graphics_with_gpu().await;
        let mut snapshots = Snapshots::default();

        snapshots.draw(
            &gfx.device,
            &gfx.queue,
            &FrameData::Cpu(uniform_picture((4, 4), (16, 128, 128))),
        );

        assert!(snapshots.painter.is_none());
        assert!(snapshots.take(&gfx.device).is_none());
    }

    #[tokio::test]
    #[ignore = "needs a GPU; run with --ignored"]
    async fn one_request_takes_one_picture() {
        let gfx = graphics_with_gpu().await;
        let mut snapshots = Snapshots::default();
        let frame = FrameData::Cpu(uniform_picture((4, 4), (235, 128, 128)));

        snapshots.ask();
        snapshots.draw(&gfx.device, &gfx.queue, &frame);
        wait_for(&mut snapshots, &gfx).expect("the snapshot is read back");
        snapshots.draw(&gfx.device, &gfx.queue, &frame);

        assert!(snapshots.reading.is_none());
    }
}
