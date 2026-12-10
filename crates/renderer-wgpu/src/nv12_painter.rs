use seriousx_core::{GpuTexture, Nv12Planes};

use crate::fit;

/// Draws NV12 pictures into a target of one format, from system memory or
/// from GPU memory.
///
/// For pictures from system memory it keeps one texture for each plane and
/// makes new ones only when the picture size changes.
pub struct Nv12Painter {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    planes: Option<PlaneTextures>,
}

struct PlaneTextures {
    size: (u32, u32),
    y: wgpu::Texture,
    uv: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

impl Nv12Painter {
    /// `target_format` must be a format without sRGB encoding: the shader's
    /// output is gamma-encoded already.
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("nv12.wgsl"));
        let plane_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("nv12 planes"),
            entries: &[
                plane_entry(0),
                plane_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("nv12 painter"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("nv12 painter"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nv12 planes"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            sampler,
            planes: None,
        }
    }

    /// Copies a picture to the GPU. The next `draw` shows it.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, picture: &Nv12Planes) {
        if self.planes.as_ref().map(|planes| planes.size) != Some(picture.size()) {
            self.planes = Some(self.create_planes(device, picture));
        }
        let Some(planes) = &self.planes else {
            return;
        };
        let (width, height) = picture.size();
        let (chroma_width, chroma_height) = picture.chroma_size();
        write_plane(queue, &planes.y, picture.y(), width, (width, height));
        write_plane(
            queue,
            &planes.uv,
            picture.uv(),
            chroma_width * 2,
            (chroma_width, chroma_height),
        );
    }

    /// Records a pass that clears `target` to black and draws the last
    /// uploaded picture into it, scaled to fit with its shape kept. Without
    /// an uploaded picture the target is only cleared.
    pub fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
    ) {
        let picture = self
            .planes
            .as_ref()
            .map(|planes| (&planes.bind_group, planes.size));
        self.record_pass(encoder, target, target_size, picture);
    }

    /// Records a pass that only clears `target` to black.
    pub fn clear(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
    ) {
        self.record_pass(encoder, target, target_size, None);
    }

    /// Records the same pass for a picture in GPU memory. Its views must
    /// belong to the device that made this painter.
    pub fn draw_gpu_picture(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
        picture: &GpuTexture,
    ) {
        let bind_group = self.bind_planes(device, &picture.y, &picture.uv);
        self.record_pass(
            encoder,
            target,
            target_size,
            Some((&bind_group, picture.size)),
        );
    }

    fn record_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
        picture: Option<(&wgpu::BindGroup, (u32, u32))>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("nv12 painter"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let Some((bind_group, size)) = picture else {
            return;
        };
        let viewport = fit(size, target_size);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.set_viewport(
            viewport.x,
            viewport.y,
            viewport.width,
            viewport.height,
            0.0,
            1.0,
        );
        pass.draw(0..3, 0..1);
    }

    fn bind_planes(
        &self,
        device: &wgpu::Device,
        y: &wgpu::TextureView,
        uv: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("nv12 planes"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(y),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(uv),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    fn create_planes(&self, device: &wgpu::Device, picture: &Nv12Planes) -> PlaneTextures {
        let y = plane_texture(device, "luma", picture.size(), wgpu::TextureFormat::R8Unorm);
        let uv = plane_texture(
            device,
            "chroma",
            picture.chroma_size(),
            wgpu::TextureFormat::Rg8Unorm,
        );
        let bind_group = self.bind_planes(
            device,
            &y.create_view(&wgpu::TextureViewDescriptor::default()),
            &uv.create_view(&wgpu::TextureViewDescriptor::default()),
        );
        PlaneTextures {
            size: picture.size(),
            y,
            uv,
            bind_group,
        }
    }
}

fn plane_texture(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write_plane(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    bytes: &[u8],
    bytes_per_row: u32,
    (width, height): (u32, u32),
) {
    queue.write_texture(
        texture.as_image_copy(),
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(bytes_per_row),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

#[cfg(test)]
mod tests {
    use seriousx_core::{GraphicsContext, graphics_without_gpu};

    use super::*;

    const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    fn target(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    fn uniform_picture(size: (u32, u32), (y, cb, cr): (u8, u8, u8)) -> Nv12Planes {
        let (luma, chroma) = Nv12Planes::plane_lengths(size).unwrap();
        let uv = [cb, cr].repeat(chroma / 2);
        Nv12Planes::new(size, vec![y; luma], uv).unwrap()
    }

    /// Uploads each picture and draws it into a target of `target_size`,
    /// and returns the first validation error of `wgpu`.
    async fn paint(
        gfx: &GraphicsContext,
        pictures: &[Nv12Planes],
        target_size: (u32, u32),
    ) -> (wgpu::Texture, Option<wgpu::Error>) {
        let scope = gfx.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut painter = Nv12Painter::new(&gfx.device, TARGET_FORMAT);
        let target = target(&gfx.device, target_size);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        for picture in pictures {
            painter.upload(&gfx.device, &gfx.queue, picture);
            let mut encoder = gfx
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            painter.draw(&mut encoder, &view, target_size);
            gfx.queue.submit([encoder.finish()]);
        }
        (target, scope.pop().await)
    }

    /// Puts a picture in plane textures of its own, as a decoder does, and
    /// draws it from their views into a target of `target_size`.
    async fn paint_gpu_picture(
        gfx: &GraphicsContext,
        picture: &Nv12Planes,
        target_size: (u32, u32),
    ) -> (wgpu::Texture, Option<wgpu::Error>) {
        let scope = gfx.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let (width, height) = picture.size();
        let (chroma_width, chroma_height) = picture.chroma_size();
        let y = plane_texture(
            &gfx.device,
            "luma",
            picture.size(),
            wgpu::TextureFormat::R8Unorm,
        );
        let uv = plane_texture(
            &gfx.device,
            "chroma",
            picture.chroma_size(),
            wgpu::TextureFormat::Rg8Unorm,
        );
        write_plane(&gfx.queue, &y, picture.y(), width, (width, height));
        write_plane(
            &gfx.queue,
            &uv,
            picture.uv(),
            chroma_width * 2,
            (chroma_width, chroma_height),
        );
        let gpu = GpuTexture {
            size: picture.size(),
            y: y.create_view(&wgpu::TextureViewDescriptor::default()),
            uv: uv.create_view(&wgpu::TextureViewDescriptor::default()),
            device: gfx.device.clone(),
        };
        let painter = Nv12Painter::new(&gfx.device, TARGET_FORMAT);
        let target = target(&gfx.device, target_size);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = gfx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        painter.draw_gpu_picture(&gfx.device, &mut encoder, &view, target_size, &gpu);
        gfx.queue.submit([encoder.finish()]);
        (target, scope.pop().await)
    }

    #[tokio::test]
    async fn a_picture_in_gpu_memory_passes_validation() {
        let gfx = graphics_without_gpu().await;
        let picture = uniform_picture((6, 4), (235, 128, 128));

        let (_, error) = paint_gpu_picture(&gfx, &picture, (12, 4)).await;

        assert!(error.is_none(), "{error:?}");
    }

    #[tokio::test]
    async fn the_painter_passes_validation_for_pictures_of_two_sizes() {
        let gfx = graphics_without_gpu().await;
        let pictures = [
            uniform_picture((6, 4), (235, 128, 128)),
            uniform_picture((7, 3), (16, 128, 128)),
        ];

        let (_, error) = paint(&gfx, &pictures, (12, 4)).await;

        assert!(error.is_none(), "{error:?}");
    }

    #[tokio::test]
    async fn a_draw_before_any_upload_only_clears() {
        let gfx = graphics_without_gpu().await;

        let (_, error) = paint(&gfx, &[], (4, 4)).await;

        assert!(error.is_none(), "{error:?}");
    }

    #[tokio::test]
    async fn a_target_of_another_format_is_reported_by_validation() {
        let gfx = graphics_without_gpu().await;
        let scope = gfx.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut painter = Nv12Painter::new(&gfx.device, wgpu::TextureFormat::Bgra8Unorm);
        let target = target(&gfx.device, (4, 4));
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());

        painter.upload(
            &gfx.device,
            &gfx.queue,
            &uniform_picture((4, 4), (16, 128, 128)),
        );
        let mut encoder = gfx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        painter.draw(&mut encoder, &view, (4, 4));
        gfx.queue.submit([encoder.finish()]);

        assert!(scope.pop().await.is_some());
    }

    async fn graphics_with_gpu() -> GraphicsContext {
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

    /// Reads the RGBA bytes of a target of `Rgba8Unorm` texels.
    async fn read_pixels(gfx: &GraphicsContext, target: &wgpu::Texture) -> Vec<[u8; 4]> {
        let (width, height) = (target.width(), target.height());
        let padded_row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = gfx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: u64::from(padded_row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gfx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(height),
                },
            },
            target.size(),
        );
        gfx.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |result| {
            result.expect("the read-back buffer maps")
        });
        gfx.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes");
        let bytes = buffer
            .get_mapped_range(..)
            .expect("the mapped range is readable");
        bytes
            .chunks(padded_row as usize)
            .flat_map(|row| row[..(width * 4) as usize].chunks(4))
            .map(|texel| [texel[0], texel[1], texel[2], texel[3]])
            .collect()
    }

    fn assert_close(actual: [u8; 4], expected: [u8; 4], what: &str) {
        let close = actual
            .iter()
            .zip(expected)
            .all(|(&a, e)| a.abs_diff(e) <= 3);
        assert!(close, "{what}: {actual:?}, expected about {expected:?}");
    }

    #[tokio::test]
    #[ignore = "needs a GPU; run with --ignored"]
    async fn colours_come_out_as_bt709_rgb_with_black_bars() {
        let gfx = graphics_with_gpu().await;
        let colours = [
            ("white", (235, 128, 128), [255, 255, 255, 255]),
            ("red", (63, 102, 240), [255, 0, 0, 255]),
            ("blue", (32, 240, 118), [0, 0, 255, 255]),
            ("black", (16, 128, 128), [0, 0, 0, 255]),
        ];

        for (name, nv12, rgba) in colours {
            let picture = uniform_picture((4, 4), nv12);
            let from_memory = paint(&gfx, std::slice::from_ref(&picture), (8, 4)).await;
            let from_gpu = paint_gpu_picture(&gfx, &picture, (8, 4)).await;

            for (path, (target, error)) in
                [("system memory", from_memory), ("GPU memory", from_gpu)]
            {
                assert!(error.is_none(), "{path}: {error:?}");
                let pixels = read_pixels(&gfx, &target).await;
                assert_close(pixels[2 * 8 + 4], rgba, &format!("{name} from {path}"));
                assert_close(pixels[2 * 8], [0, 0, 0, 255], "the bar beside the picture");
            }
        }
    }
}
