use seriousx_core::{GpuTexture, Nv12Planes, ScalingFilter, ViewMode};

use crate::{
    fit::{Viewport, fit},
    nis,
};

/// FSR 1's default sharpness for RCAS: 0.2 stops below the sharpest
/// (`ffx_fsr1.h`).
const RCAS_STOPS: f32 = 0.2;

/// Draws NV12 pictures into a target of one format, from system memory or
/// from GPU memory, scaled with one filter.
///
/// For pictures from system memory it keeps one texture for each plane and
/// makes new ones only when the picture size changes.
pub struct Nv12Painter {
    target_format: wgpu::TextureFormat,
    /// For a picture drawn at its size or larger.
    larger: wgpu::RenderPipeline,
    /// For a picture drawn smaller.
    smaller: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The shader's `Params`, written before each draw.
    params: wgpu::Buffer,
    /// NIS's sharpening, written into `Params`; zeros for other filters.
    nis_sharpening: [f32; 4],
    /// NIS's coefficient texture, for the NIS filters only.
    nis_coefficients: Option<wgpu::TextureView>,
    /// RCAS, for "FSR 1 (sharpened)".
    sharpen: Option<Sharpen>,
    planes: Option<PlaneTextures>,
    view_mode: ViewMode,
}

struct PlaneTextures {
    size: (u32, u32),
    y: wgpu::Texture,
    uv: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

/// FSR 1's second pass and the texture it reads: EASU's output at the size
/// the picture is drawn, remade only when that size changes.
struct Sharpen {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    scaled: Option<Scaled>,
}

struct Scaled {
    size: (u32, u32),
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

/// The fragment entry points of `filter`'s pipelines: for a picture drawn
/// at its size or larger, and for one drawn smaller. EASU, NIS and the
/// 9-tap Catmull-Rom only enlarge, so a smaller picture takes the full
/// Catmull-Rom.
fn entry_points(filter: ScalingFilter) -> (&'static str, &'static str) {
    match filter {
        ScalingFilter::Bilinear => ("fs_bilinear", "fs_bilinear"),
        ScalingFilter::CatmullRom => ("fs_catmull_rom_9", "fs_catmull_rom"),
        ScalingFilter::Fsr1 | ScalingFilter::Fsr1Sharpened => ("fs_easu", "fs_catmull_rom"),
        ScalingFilter::Lanczos3 => ("fs_lanczos3", "fs_lanczos3"),
        ScalingFilter::Nis | ScalingFilter::NisSharpened => ("fs_nis", "fs_catmull_rom"),
    }
}

/// Whether `picture` is drawn at its size or larger in `viewport`.
fn enlarges(picture: (u32, u32), viewport: Viewport) -> bool {
    viewport.width >= picture.0 as f32 && viewport.height >= picture.1 as f32
}

/// Where a picture of `picture` pixels is drawn by `mode`. A cropped picture
/// that is larger than `largest`, the device's longest side, is shown whole:
/// only a window of an extreme shape asks for one.
fn place(picture: (u32, u32), target: (u32, u32), mode: ViewMode, largest: u32) -> Viewport {
    let viewport = fit(picture, target, mode);
    if viewport.width.max(viewport.height) > largest as f32 {
        fit(picture, target, ViewMode::Native)
    } else {
        viewport
    }
}

/// The texture size of a viewport: its size rounded, at least one pixel.
fn rounded((width, height): (f32, f32)) -> (u32, u32) {
    (
        (width.round() as u32).max(1),
        (height.round() as u32).max(1),
    )
}

fn floats_to_bytes(floats: &[f32]) -> Vec<u8> {
    floats
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

/// The bytes of `scaling.wgsl`'s `Params`.
fn scaling_params(
    picture: (f32, f32),
    chroma: (f32, f32),
    output: [f32; 4],
    nis_sharpening: [f32; 4],
) -> Vec<u8> {
    let mut floats = vec![picture.0, picture.1, chroma.0, chroma.1];
    floats.extend(output);
    floats.extend(nis_sharpening);
    floats_to_bytes(&floats)
}

impl Nv12Painter {
    /// `target_format` must be a format without sRGB encoding: the shader's
    /// output is gamma-encoded already.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
        filter: ScalingFilter,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("scaling.wgsl"));
        let texture_entry = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let nis_sharpness = nis::sharpness(filter);
        let nis_coefficients = nis_sharpness.map(|_| nis::coefficients(device, queue));
        let mut entries = vec![
            texture_entry(0, true),
            texture_entry(1, true),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            uniform_entry(3),
        ];
        if nis_coefficients.is_some() {
            // Floats of 32 bits are not filterable without a device feature,
            // and the coefficients are only loaded.
            entries.push(texture_entry(4, false));
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("nv12 planes"),
            entries: &entries,
        });
        let (larger, smaller) = entry_points(filter);
        let larger = render_pipeline(device, &shader, &layout, larger, target_format);
        let smaller = render_pipeline(device, &shader, &layout, smaller, target_format);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nv12 planes"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sharpen =
            (filter == ScalingFilter::Fsr1Sharpened).then(|| Sharpen::new(device, target_format));
        Self {
            target_format,
            larger,
            smaller,
            layout,
            sampler,
            params: uniform_buffer(device, "scaling", 48),
            nis_sharpening: nis_sharpness.map(nis::sharpening).unwrap_or_default(),
            nis_coefficients,
            sharpen,
            planes: None,
            view_mode: ViewMode::default(),
        }
    }

    /// Places the next pictures by `mode`.
    pub fn set_view_mode(&mut self, mode: ViewMode) {
        self.view_mode = mode;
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

    /// Records the passes that clear `target` to black and draw the last
    /// uploaded picture into it, placed by the view mode. Without
    /// an uploaded picture the target is only cleared.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
    ) {
        let Some(planes) = &self.planes else {
            clear_pass(encoder, target);
            return;
        };
        let picture = (planes.bind_group.clone(), planes.size);
        self.draw_picture(
            (device, queue),
            encoder,
            target,
            target_size,
            (&picture.0, picture.1),
        );
    }

    /// Records a pass that only clears `target` to black.
    pub fn clear(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        clear_pass(encoder, target);
    }

    /// Records the same passes for a picture in GPU memory. Its views must
    /// belong to the device that made this painter.
    pub fn draw_gpu_picture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
        picture: &GpuTexture,
    ) {
        let bind_group = self.bind_planes(device, &picture.y, &picture.uv);
        self.draw_picture(
            (device, queue),
            encoder,
            target,
            target_size,
            (&bind_group, picture.size),
        );
    }

    /// Records the passes for a picture of `size` whose planes `planes` binds.
    fn draw_picture(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
        (planes, size): (&wgpu::BindGroup, (u32, u32)),
    ) {
        let largest = device.limits().max_texture_dimension_2d;
        let viewport = place(size, target_size, self.view_mode, largest);
        let larger = enlarges(size, viewport);
        let chroma = (size.0.div_ceil(2) as f32, size.1.div_ceil(2) as f32);
        let picture = (size.0 as f32, size.1 as f32);
        match (&mut self.sharpen, larger) {
            (Some(sharpen), true) => {
                // EASU into a texture of the drawn size, then RCAS from it
                // into the target.
                let scaled_size = rounded((viewport.width, viewport.height));
                let scaled = sharpen.scaled(device, self.target_format, scaled_size);
                let (scaled_view, scaled_group) = (scaled.view.clone(), scaled.bind_group.clone());
                queue.write_buffer(
                    &self.params,
                    0,
                    &scaling_params(
                        picture,
                        chroma,
                        [scaled_size.0 as f32, scaled_size.1 as f32, 0.0, 0.0],
                        self.nis_sharpening,
                    ),
                );
                queue.write_buffer(
                    &sharpen.params,
                    0,
                    &floats_to_bytes(&[viewport.x, viewport.y, (-RCAS_STOPS).exp2(), 0.0]),
                );
                let full = Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: scaled_size.0 as f32,
                    height: scaled_size.1 as f32,
                };
                picture_pass(encoder, &scaled_view, &self.larger, planes, full);
                picture_pass(encoder, target, &sharpen.pipeline, &scaled_group, viewport);
            }
            _ => {
                queue.write_buffer(
                    &self.params,
                    0,
                    &scaling_params(
                        picture,
                        chroma,
                        [viewport.width, viewport.height, viewport.x, viewport.y],
                        self.nis_sharpening,
                    ),
                );
                let pipeline = if larger { &self.larger } else { &self.smaller };
                picture_pass(encoder, target, pipeline, planes, viewport);
            }
        }
    }

    fn bind_planes(
        &self,
        device: &wgpu::Device,
        y: &wgpu::TextureView,
        uv: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let mut entries = vec![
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
            wgpu::BindGroupEntry {
                binding: 3,
                resource: self.params.as_entire_binding(),
            },
        ];
        if let Some(coefficients) = &self.nis_coefficients {
            entries.push(wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(coefficients),
            });
        }
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("nv12 planes"),
            layout: &self.layout,
            entries: &entries,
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

impl Sharpen {
    fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("rcas.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rcas"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                uniform_entry(1),
            ],
        });
        let pipeline = render_pipeline(device, &shader, &layout, "fs_rcas", target_format);
        Self {
            pipeline,
            layout,
            params: uniform_buffer(device, "rcas", 16),
            scaled: None,
        }
    }

    /// The texture EASU draws into, of `size`, made when the size changes.
    fn scaled(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: (u32, u32),
    ) -> &Scaled {
        if self.scaled.as_ref().map(|scaled| scaled.size) != Some(size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("easu output"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rcas"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.params.as_entire_binding(),
                    },
                ],
            });
            self.scaled = Some(Scaled {
                size,
                view,
                bind_group,
            });
        }
        self.scaled.as_ref().expect("made above")
    }
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn uniform_buffer(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn render_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    fragment: &str,
    target_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(fragment),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn begin_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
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
    })
}

fn clear_pass(encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
    begin_pass(encoder, target);
}

/// A pass that clears `target` to black and draws with `pipeline` into
/// `viewport`.
fn picture_pass(
    encoder: &mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
    viewport: Viewport,
) {
    let mut pass = begin_pass(encoder, target);
    pass.set_pipeline(pipeline);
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

    use crate::test_gpu::{graphics_with_gpu, uniform_picture};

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

    const MODES: [ViewMode; 3] = [ViewMode::Native, ViewMode::Stretch, ViewMode::Crop];
    const FILTERS: [ScalingFilter; 7] = [
        ScalingFilter::Bilinear,
        ScalingFilter::CatmullRom,
        ScalingFilter::Fsr1,
        ScalingFilter::Fsr1Sharpened,
        ScalingFilter::Lanczos3,
        ScalingFilter::Nis,
        ScalingFilter::NisSharpened,
    ];

    /// Uploads each picture and draws it into a target of `target_size`
    /// with `filter` and `mode`, and returns the first validation error of `wgpu`.
    async fn paint(
        gfx: &GraphicsContext,
        pictures: &[Nv12Planes],
        target_size: (u32, u32),
        (filter, mode): (ScalingFilter, ViewMode),
    ) -> (wgpu::Texture, Option<wgpu::Error>) {
        let scope = gfx.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut painter = Nv12Painter::new(&gfx.device, &gfx.queue, TARGET_FORMAT, filter);
        painter.set_view_mode(mode);
        let target = target(&gfx.device, target_size);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        if pictures.is_empty() {
            let mut encoder = gfx
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            painter.draw(&gfx.device, &gfx.queue, &mut encoder, &view, target_size);
            gfx.queue.submit([encoder.finish()]);
        }
        for picture in pictures {
            painter.upload(&gfx.device, &gfx.queue, picture);
            let mut encoder = gfx
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            painter.draw(&gfx.device, &gfx.queue, &mut encoder, &view, target_size);
            gfx.queue.submit([encoder.finish()]);
        }
        (target, scope.pop().await)
    }

    /// Puts a picture in plane textures of its own, as a decoder does, and
    /// draws it from their views into a target of `target_size` with `filter`
    /// and `mode`.
    async fn paint_gpu_picture(
        gfx: &GraphicsContext,
        picture: &Nv12Planes,
        target_size: (u32, u32),
        (filter, mode): (ScalingFilter, ViewMode),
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
        let mut painter = Nv12Painter::new(&gfx.device, &gfx.queue, TARGET_FORMAT, filter);
        painter.set_view_mode(mode);
        let target = target(&gfx.device, target_size);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = gfx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        painter.draw_gpu_picture(
            &gfx.device,
            &gfx.queue,
            &mut encoder,
            &view,
            target_size,
            &gpu,
        );
        gfx.queue.submit([encoder.finish()]);
        (target, scope.pop().await)
    }

    #[test]
    fn each_filter_takes_its_pipelines_for_larger_and_smaller() {
        assert_eq!(
            entry_points(ScalingFilter::Bilinear),
            ("fs_bilinear", "fs_bilinear")
        );
        assert_eq!(
            entry_points(ScalingFilter::CatmullRom),
            ("fs_catmull_rom_9", "fs_catmull_rom")
        );
        for fsr in [ScalingFilter::Fsr1, ScalingFilter::Fsr1Sharpened] {
            assert_eq!(entry_points(fsr), ("fs_easu", "fs_catmull_rom"));
        }
        assert_eq!(
            entry_points(ScalingFilter::Lanczos3),
            ("fs_lanczos3", "fs_lanczos3")
        );
        for nis in [ScalingFilter::Nis, ScalingFilter::NisSharpened] {
            assert_eq!(entry_points(nis), ("fs_nis", "fs_catmull_rom"));
        }
    }

    #[test]
    fn a_picture_enlarges_only_when_neither_side_shrinks() {
        let fill = |width, height| Viewport {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };
        assert!(enlarges((1920, 1080), fill(1920.0, 1080.0)));
        assert!(enlarges((1280, 720), fill(2560.0, 1440.0)));
        assert!(!enlarges((1920, 1080), fill(1280.0, 720.0)));
        assert!(!enlarges((1920, 1080), fill(1920.0, 1079.5)));
    }

    #[test]
    fn a_cropped_picture_too_large_for_the_device_is_shown_whole() {
        let window = (100, 1000);
        let whole = fit((1920, 1080), window, ViewMode::Native);
        let cropped = fit((1920, 1080), window, ViewMode::Crop);

        assert_eq!(place((1920, 1080), window, ViewMode::Crop, 1024), whole);
        assert_eq!(place((1920, 1080), window, ViewMode::Crop, 2048), cropped);
    }

    #[test]
    fn a_drawn_size_rounds_to_at_least_one_pixel() {
        assert_eq!(rounded((1279.6, 719.4)), (1280, 719));
        assert_eq!(rounded((0.2, 0.0)), (1, 1));
    }

    #[tokio::test]
    async fn a_picture_in_gpu_memory_passes_validation_with_each_filter() {
        let gfx = graphics_without_gpu().await;
        let picture = uniform_picture((6, 4), (235, 128, 128));

        for filter in FILTERS {
            for target_size in [(12, 4), (3, 2)] {
                for mode in MODES {
                    let (_, error) =
                        paint_gpu_picture(&gfx, &picture, target_size, (filter, mode)).await;
                    assert!(
                        error.is_none(),
                        "{filter:?} {mode:?} {target_size:?}: {error:?}"
                    );
                }
            }
        }
    }

    #[tokio::test]
    async fn each_filter_passes_validation_for_pictures_of_two_sizes_larger_and_smaller() {
        let gfx = graphics_without_gpu().await;
        let pictures = [
            uniform_picture((6, 4), (235, 128, 128)),
            uniform_picture((7, 3), (16, 128, 128)),
        ];

        for filter in FILTERS {
            for target_size in [(12, 4), (3, 2)] {
                for mode in MODES {
                    let (_, error) = paint(&gfx, &pictures, target_size, (filter, mode)).await;
                    assert!(
                        error.is_none(),
                        "{filter:?} {mode:?} {target_size:?}: {error:?}"
                    );
                }
            }
        }
    }

    #[tokio::test]
    async fn a_draw_before_any_upload_only_clears() {
        let gfx = graphics_without_gpu().await;

        for filter in FILTERS {
            let (_, error) = paint(&gfx, &[], (4, 4), (filter, ViewMode::Native)).await;
            assert!(error.is_none(), "{filter:?}: {error:?}");
        }
    }

    #[tokio::test]
    async fn a_target_of_another_format_is_reported_by_validation() {
        let gfx = graphics_without_gpu().await;
        let scope = gfx.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut painter = Nv12Painter::new(
            &gfx.device,
            &gfx.queue,
            wgpu::TextureFormat::Bgra8Unorm,
            ScalingFilter::Bilinear,
        );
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
        painter.draw(&gfx.device, &gfx.queue, &mut encoder, &view, (4, 4));
        gfx.queue.submit([encoder.finish()]);

        assert!(scope.pop().await.is_some());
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
    async fn colours_come_out_as_bt709_rgb_with_black_bars_with_each_filter() {
        let gfx = graphics_with_gpu().await;
        let colours = [
            ("white", (235, 128, 128), [255, 255, 255, 255]),
            ("red", (63, 102, 240), [255, 0, 0, 255]),
            ("blue", (32, 240, 118), [0, 0, 255, 255]),
            ("black", (16, 128, 128), [0, 0, 0, 255]),
        ];
        // The picture's size, the target's, a pixel inside the picture and
        // one in the bar beside it, as (row, column): the same size, larger
        // and smaller.
        let cases = [
            ((4, 4), (8, 4), (2, 4), (2, 0)),
            ((4, 4), (16, 8), (4, 8), (4, 0)),
            ((8, 8), (8, 4), (2, 4), (2, 0)),
        ];

        for filter in FILTERS {
            for (picture_size, target_size, inside, bar) in cases {
                for (name, nv12, rgba) in colours {
                    let picture = uniform_picture(picture_size, nv12);
                    let how = (filter, ViewMode::Native);
                    let from_memory =
                        paint(&gfx, std::slice::from_ref(&picture), target_size, how).await;
                    let from_gpu = paint_gpu_picture(&gfx, &picture, target_size, how).await;

                    for (path, (target, error)) in
                        [("system memory", from_memory), ("GPU memory", from_gpu)]
                    {
                        let what = format!(
                            "{filter:?} {picture_size:?} to {target_size:?} {name} from {path}"
                        );
                        assert!(error.is_none(), "{what}: {error:?}");
                        let pixels = read_pixels(&gfx, &target).await;
                        let at = |(row, column): (u32, u32)| {
                            pixels[(row * target_size.0 + column) as usize]
                        };
                        assert_close(at(inside), rgba, &what);
                        assert_close(at(bar), [0, 0, 0, 255], &format!("the bar: {what}"));
                    }
                }
            }
        }
    }

    /// White, with a red band at the top and a blue one at the bottom. Each
    /// ends well before a quarter of the picture's height, as the filters
    /// carry an edge a few pixels on.
    fn banded_picture(side: u32) -> Nv12Planes {
        let band = side / 8;
        let colour = |row: u32| match row {
            row if row < band => (63, [102, 240]),
            row if row >= side - band => (32, [240, 118]),
            _ => (235, [128, 128]),
        };
        let y = (0..side)
            .flat_map(|row| vec![colour(row).0; side as usize])
            .collect();
        let uv = (0..side / 2)
            .flat_map(|row| colour(row * 2).1.repeat(side as usize / 2))
            .collect();
        Nv12Planes::new((side, side), y, uv).unwrap()
    }

    #[tokio::test]
    #[ignore = "needs a GPU; run with --ignored"]
    async fn each_view_mode_shows_its_part_of_the_picture_with_each_filter() {
        const RED: [u8; 4] = [255, 0, 0, 255];
        const BLUE: [u8; 4] = [0, 0, 255, 255];
        const WHITE: [u8; 4] = [255; 4];
        const BLACK: [u8; 4] = [0, 0, 0, 255];
        let gfx = graphics_with_gpu().await;

        for filter in FILTERS {
            // Enlarged, and made smaller, in a window twice as wide as high.
            for (side, (width, height)) in [(64, (256, 128)), (256, (128, 64))] {
                let picture = banded_picture(side);
                // The top and the bottom in the middle, and the left edge.
                for (mode, top, bottom, left) in [
                    (ViewMode::Native, RED, BLUE, BLACK),
                    (ViewMode::Stretch, RED, BLUE, WHITE),
                    (ViewMode::Crop, WHITE, WHITE, WHITE),
                ] {
                    let what = format!("{filter:?} {mode:?} {side}");
                    let (target, error) = paint(
                        &gfx,
                        std::slice::from_ref(&picture),
                        (width, height),
                        (filter, mode),
                    )
                    .await;
                    assert!(error.is_none(), "{what}: {error:?}");
                    let pixels = read_pixels(&gfx, &target).await;
                    let at = |row: u32, column: u32| pixels[(row * width + column) as usize];
                    assert_close(at(1, width / 2), top, &format!("{what} top"));
                    assert_close(at(height - 2, width / 2), bottom, &format!("{what} bottom"));
                    assert_close(at(height / 2, 1), left, &format!("{what} left"));
                }
            }
        }
    }
}
