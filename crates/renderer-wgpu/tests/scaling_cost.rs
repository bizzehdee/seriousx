//! T139's measurement of the scaling filters: the GPU's time to draw one
//! frame with each filter, for pictures made larger and smaller, and an
//! image of each result to compare by eye.
//!
//! Ignored: it needs a GPU and frames of a recording as raw NV12, named
//! `t139-1920x1080.nv12` and `t139-1280x720.nv12`, in the folder that
//! `SERIOUSX_NV12_DIR` names. The images are written to `t139/` in that
//! folder. `SERIOUSX_ADAPTER` picks an adapter by part of its name.
//!
//! ```text
//! SERIOUSX_NV12_DIR=target/probe cargo test --release -p seriousx-renderer-wgpu \
//!     --test scaling_cost -- --ignored --nocapture
//! ```

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use seriousx_core::ScalingFilter;

// The renderer's own NIS coefficients and sharpening, so that the test
// measures what the renderer draws.
#[path = "../src/nis.rs"]
mod nis;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const WARM_UP: u32 = 20;
const RUNS: u32 = 200;
/// FSR 1's default for RCAS: 0.2 stops below the sharpest.
const RCAS_STOPS: f32 = 0.2;

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    Bilinear,
    CatmullRom,
    CatmullRom9,
    Lanczos3,
    Easu,
    EasuRcas,
    Nis,
    NisSharpened,
}

impl Filter {
    const ALL: [Filter; 8] = [
        Filter::Bilinear,
        Filter::CatmullRom,
        Filter::CatmullRom9,
        Filter::Lanczos3,
        Filter::Easu,
        Filter::EasuRcas,
        Filter::Nis,
        Filter::NisSharpened,
    ];

    fn name(self) -> &'static str {
        match self {
            Filter::Bilinear => "bilinear",
            Filter::CatmullRom => "catmull-rom",
            Filter::CatmullRom9 => "catmull-rom-9",
            Filter::Lanczos3 => "lanczos-3",
            Filter::Easu => "easu",
            Filter::EasuRcas => "easu+rcas",
            Filter::Nis => "nis",
            Filter::NisSharpened => "nis-sharpened",
        }
    }

    fn entry_point(self) -> &'static str {
        match self {
            Filter::Bilinear => "fs_bilinear",
            Filter::CatmullRom => "fs_catmull_rom",
            Filter::CatmullRom9 => "fs_catmull_rom_9",
            Filter::Lanczos3 => "fs_lanczos3",
            Filter::Easu | Filter::EasuRcas => "fs_easu",
            Filter::Nis | Filter::NisSharpened => "fs_nis",
        }
    }

    /// EASU scales up only: "1x to 4x area range" (`ffx_fsr1.h`), and so
    /// does NVScaler. The 9-tap Catmull-Rom has no widened kernel for
    /// making smaller.
    fn scales(self, from: (u32, u32), to: (u32, u32)) -> bool {
        match self {
            Filter::CatmullRom9
            | Filter::Easu
            | Filter::EasuRcas
            | Filter::Nis
            | Filter::NisSharpened => to.0 >= from.0 && to.1 >= from.1,
            _ => true,
        }
    }

    /// NIS's sharpening for the shader's `Params`; zeros for other filters.
    fn nis_sharpening(self) -> [f32; 4] {
        let filter = match self {
            Filter::Nis => ScalingFilter::Nis,
            Filter::NisSharpened => ScalingFilter::NisSharpened,
            _ => return [0.0; 4],
        };
        nis::sharpness(filter)
            .map(nis::sharpening)
            .expect("a NIS filter has a sharpness")
    }
}

struct Case {
    source: (u32, u32),
    output: (u32, u32),
}

const CASES: [Case; 5] = [
    Case {
        source: (1280, 720),
        output: (2560, 1440),
    },
    Case {
        source: (1920, 1080),
        output: (2560, 1440),
    },
    Case {
        source: (1920, 1080),
        output: (3840, 2160),
    },
    Case {
        source: (1920, 1080),
        output: (1280, 720),
    },
    Case {
        source: (1920, 1080),
        output: (960, 540),
    },
];

struct Gpu {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

async fn gpu() -> Gpu {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapters = instance.enumerate_adapters(wgpu::Backends::PRIMARY).await;
    for adapter in &adapters {
        let info = adapter.get_info();
        println!(
            "adapter: {} ({:?}, {:?})",
            info.name, info.backend, info.device_type
        );
    }
    let wanted = std::env::var("SERIOUSX_ADAPTER").ok();
    let adapter = match wanted {
        Some(part) => adapters
            .into_iter()
            .find(|adapter| {
                adapter
                    .get_info()
                    .name
                    .to_lowercase()
                    .contains(&part.to_lowercase())
            })
            .expect("an adapter whose name holds SERIOUSX_ADAPTER"),
        None => instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .expect("a GPU"),
    };
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default()
        })
        .await
        .expect("a device with timestamp queries");
    Gpu {
        adapter,
        device,
        queue,
    }
}

fn texture(
    gpu: &Gpu,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// The picture's two planes on the GPU.
fn planes(gpu: &Gpu, folder: &Path, (width, height): (u32, u32)) -> (wgpu::Texture, wgpu::Texture) {
    let file = folder.join(format!("t139-{width}x{height}.nv12"));
    let bytes = std::fs::read(&file).expect("the NV12 frame");
    let luma_length = (width * height) as usize;
    assert_eq!(
        bytes.len(),
        luma_length * 3 / 2,
        "an NV12 frame of {width}x{height}"
    );
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    let luma = texture(gpu, (width, height), wgpu::TextureFormat::R8Unorm, usage);
    let chroma = texture(
        gpu,
        (width / 2, height / 2),
        wgpu::TextureFormat::Rg8Unorm,
        usage,
    );
    for (plane, data, row, size) in [
        (&luma, &bytes[..luma_length], width, (width, height)),
        (
            &chroma,
            &bytes[luma_length..],
            width,
            (width / 2, height / 2),
        ),
    ] {
        gpu.queue.write_texture(
            plane.as_image_copy(),
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(size.1),
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
        );
    }
    (luma, chroma)
}

fn pipeline(
    gpu: &Gpu,
    module: &wgpu::ShaderModule,
    fragment: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fragment),
            layout: None,
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        })
}

fn uniform(gpu: &Gpu, floats: &[f32]) -> wgpu::Buffer {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (floats.len() * 4) as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bytes: Vec<u8> = floats
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    gpu.queue.write_buffer(&buffer, 0, &bytes);
    buffer
}

/// One pass of `pipeline` into `target` with `bind_group`, with the
/// timestamps given.
fn pass(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
    target: &wgpu::TextureView,
    timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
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
        timestamp_writes: timestamps,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[]);
    pass.draw(0..3, 0..1);
}

fn read_buffer(gpu: &Gpu, buffer: &wgpu::Buffer) -> Vec<u8> {
    buffer.map_async(wgpu::MapMode::Read, .., |result| {
        result.expect("the read-back buffer maps")
    });
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
    let bytes = buffer
        .get_mapped_range(..)
        .expect("the mapped range is readable")
        .to_vec();
    buffer.unmap();
    bytes
}

/// Where a run writes its two timestamps: the query set and the first index.
type Query<'a> = Option<(&'a wgpu::QuerySet, u32)>;

/// The time of each run, from the first pass's start to the last pass's end.
fn measure(gpu: &Gpu, draw: &dyn Fn(&mut wgpu::CommandEncoder, Query<'_>)) -> Vec<Duration> {
    for _ in 0..WARM_UP {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        draw(&mut encoder, None);
        gpu.queue.submit([encoder.finish()]);
    }
    let queries = gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
        label: None,
        ty: wgpu::QueryType::Timestamp,
        count: RUNS * 2,
    });
    let size = u64::from(RUNS * 2) * 8;
    let resolved = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let readable = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut buffers = Vec::new();
    for run in 0..RUNS {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        draw(&mut encoder, Some((&queries, run * 2)));
        buffers.push(encoder.finish());
    }
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.resolve_query_set(&queries, 0..RUNS * 2, &resolved, 0);
    encoder.copy_buffer_to_buffer(&resolved, 0, &readable, 0, size);
    buffers.push(encoder.finish());
    gpu.queue.submit(buffers);
    let bytes = read_buffer(gpu, &readable);
    let ticks: Vec<u64> = bytes
        .chunks(8)
        .map(|tick| u64::from_le_bytes(tick.try_into().unwrap()))
        .collect();
    let period = f64::from(gpu.queue.get_timestamp_period());
    ticks
        .chunks(2)
        .map(|pair| Duration::from_nanos((pair[1].saturating_sub(pair[0]) as f64 * period) as u64))
        .collect()
}

fn timestamps(
    query: Query<'_>,
    begin: bool,
    end: bool,
) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
    query.map(|(query_set, first)| wgpu::RenderPassTimestampWrites {
        query_set,
        beginning_of_pass_write_index: begin.then_some(first),
        end_of_pass_write_index: end.then_some(first + 1),
    })
}

/// `target` as a 32-bit BMP, top row first.
fn write_bmp(gpu: &Gpu, target: &wgpu::Texture, file: &Path) {
    let (width, height) = (target.width(), target.height());
    let row = width * 4;
    let padded =
        row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        target.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    let bytes = read_buffer(gpu, &buffer);
    let pixels = row * height;
    let mut bmp = Vec::with_capacity(54 + pixels as usize);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&(54 + pixels).to_le_bytes());
    bmp.extend_from_slice(&0_u32.to_le_bytes());
    bmp.extend_from_slice(&54_u32.to_le_bytes());
    bmp.extend_from_slice(&40_u32.to_le_bytes());
    bmp.extend_from_slice(&(width as i32).to_le_bytes());
    bmp.extend_from_slice(&(-(height as i32)).to_le_bytes());
    bmp.extend_from_slice(&1_u16.to_le_bytes());
    bmp.extend_from_slice(&32_u16.to_le_bytes());
    bmp.extend_from_slice(&[0; 24]);
    for line in bytes.chunks(padded as usize) {
        bmp.extend_from_slice(&line[..row as usize]);
    }
    std::fs::write(file, bmp).expect("the image is written");
}

fn summary(mut times: Vec<Duration>) -> String {
    times.sort();
    let mean = times.iter().sum::<Duration>() / times.len() as u32;
    let median = times[times.len() / 2];
    let max = times[times.len() - 1];
    let ms = |duration: Duration| duration.as_secs_f64() * 1000.0;
    format!(
        "mean {:.3} ms, median {:.3} ms, max {:.3} ms",
        ms(mean),
        ms(median),
        ms(max)
    )
}

#[tokio::test]
#[ignore = "needs a GPU and frames of a recording: see the module's documentation"]
async fn each_scaling_filter_is_timed_and_drawn() {
    let folder = PathBuf::from(std::env::var_os("SERIOUSX_NV12_DIR").expect("SERIOUSX_NV12_DIR"));
    let images = folder.join("t139");
    std::fs::create_dir_all(&images).unwrap();
    let gpu = gpu().await;
    println!("measured on: {}", gpu.adapter.get_info().name);

    let scaling = gpu
        .device
        .create_shader_module(wgpu::include_wgsl!("../src/scaling.wgsl"));
    let rcas = gpu
        .device
        .create_shader_module(wgpu::include_wgsl!("../src/rcas.wgsl"));
    let rcas_pipeline = pipeline(&gpu, &rcas, "fs_rcas", FORMAT);
    let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let rcas_params = uniform(&gpu, &[0.0, 0.0, (-RCAS_STOPS).exp2(), 0.0]);
    let nis_coefficients = nis::coefficients(&gpu.device, &gpu.queue);

    for case in &CASES {
        let (luma, chroma) = planes(&gpu, &folder, case.source);
        let target = texture(
            &gpu,
            case.output,
            FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let target_view = view(&target);
        let middle = texture(
            &gpu,
            case.output,
            FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let middle_view = view(&middle);
        let rcas_bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &rcas_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&middle_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: params_binding(&rcas_params),
                },
            ],
        });

        for filter in Filter::ALL {
            let label = format!(
                "{}x{} to {}x{} {}",
                case.source.0,
                case.source.1,
                case.output.0,
                case.output.1,
                filter.name()
            );
            if !filter.scales(case.source, case.output) {
                println!("{label}: not for making smaller");
                continue;
            }
            let mut params = vec![
                case.source.0 as f32,
                case.source.1 as f32,
                (case.source.0 / 2) as f32,
                (case.source.1 / 2) as f32,
                case.output.0 as f32,
                case.output.1 as f32,
                0.0,
                0.0,
            ];
            params.extend(filter.nis_sharpening());
            let params = uniform(&gpu, &params);
            let scale_pipeline = pipeline(&gpu, &scaling, filter.entry_point(), FORMAT);
            let layout = scale_pipeline.get_bind_group_layout(0);
            let luma_view = view(&luma);
            let chroma_view = view(&chroma);
            let entries: Vec<wgpu::BindGroupEntry> = [
                (0, wgpu::BindingResource::TextureView(&luma_view)),
                (1, wgpu::BindingResource::TextureView(&chroma_view)),
                (2, wgpu::BindingResource::Sampler(&sampler)),
                (3, params_binding(&params)),
                (4, wgpu::BindingResource::TextureView(&nis_coefficients)),
            ]
            .into_iter()
            .filter(|(binding, _)| uses(filter, *binding))
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
            let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &entries,
            });
            let two_passes = filter == Filter::EasuRcas;
            let draw = |encoder: &mut wgpu::CommandEncoder, query: Query<'_>| {
                if two_passes {
                    pass(
                        encoder,
                        &scale_pipeline,
                        &bind_group,
                        &middle_view,
                        timestamps(query, true, false),
                    );
                    pass(
                        encoder,
                        &rcas_pipeline,
                        &rcas_bind_group,
                        &target_view,
                        timestamps(query, false, true),
                    );
                } else {
                    pass(
                        encoder,
                        &scale_pipeline,
                        &bind_group,
                        &target_view,
                        timestamps(query, true, true),
                    );
                }
            };
            let times = measure(&gpu, &draw);
            println!("{label}: {}", summary(times));
            let name = label.replace([' ', '+'], "-");
            write_bmp(&gpu, &target, &images.join(format!("{name}.bmp")));
        }
    }
}

fn params_binding(buffer: &wgpu::Buffer) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::Buffer(buffer.as_entire_buffer_binding())
}

/// Whether the filter's shader uses `binding`: a layout made from the
/// shader holds only those.
fn uses(filter: Filter, binding: u32) -> bool {
    match filter {
        Filter::Bilinear => binding < 3,
        Filter::CatmullRom9 | Filter::Easu | Filter::EasuRcas => binding < 4,
        Filter::CatmullRom | Filter::Lanczos3 => binding == 0 || binding == 1 || binding == 3,
        Filter::Nis | Filter::NisSharpened => true,
    }
}
