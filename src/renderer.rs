//! The GPU pipeline. Per subframe: background + shards into an HDR scene target, then
//! accumulate into a second HDR target (motion blur). Per frame: bloom chain, then tonemap
//! into whatever output texture the caller provides (swapchain or an offscreen PNG target).

use std::collections::HashMap;

use egui_wgpu::wgpu;
use wgpu::util::DeviceExt;

use crate::params::{Globals, Scene};

pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const BLOOM_LEVELS: u32 = 6;

const COMMON: &str = include_str!("shaders/common.wgsl");
const SHARDS: &str = include_str!("shaders/shards.wgsl");
const BACKGROUND: &str = include_str!("shaders/background.wgsl");
const POST: &str = include_str!("shaders/post.wgsl");

struct Targets {
    size: (u32, u32),
    scene_view: wgpu::TextureView,
    scene_read: wgpu::BindGroup,
    accum_view: wgpu::TextureView,
    accum_read: wgpu::BindGroup,
    bloom_views: Vec<wgpu::TextureView>,
    bloom_reads: Vec<wgpu::BindGroup>,
    bloom_read_tex_b: wgpu::BindGroup,
}

pub struct Renderer {
    globals_buf: wgpu::Buffer,
    globals_bg: wgpu::BindGroup,
    tex_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    index_buf: wgpu::Buffer,
    background: wgpu::RenderPipeline,
    shards: wgpu::RenderPipeline,
    accum: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    post_module: wgpu::ShaderModule,
    composite_layout: wgpu::PipelineLayout,
    composites: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    targets: Option<Targets>,
}

fn module(device: &wgpu::Device, label: &str, src: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(format!("{COMMON}\n{src}").into()),
    })
}

fn additive() -> wgpu::BlendState {
    let c = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState { color: c, alpha: c }
}

fn pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    fs: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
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
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    clear: bool,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load },
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

impl Renderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let globals_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals_buf.as_entire_binding() }],
        });
        let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let index_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("tetra indices"),
            contents: bytemuck::cast_slice(&[0u16, 1, 2, 0, 3, 1, 1, 3, 2, 2, 3, 0]),
            usage: wgpu::BufferUsages::INDEX,
        });

        let layout = |label: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let scene_layout = layout("scene", &[Some(&globals_bgl)]);
        let post_layout = layout("post", &[Some(&globals_bgl), Some(&tex_bgl)]);
        let composite_layout = layout("composite", &[Some(&globals_bgl), Some(&tex_bgl), Some(&tex_bgl)]);

        let bg_module = module(device, "background", BACKGROUND);
        let shard_module = module(device, "shards", SHARDS);
        let post_module = module(device, "post", POST);

        let background = pipeline(device, "background", &scene_layout, &bg_module, "fs_main", HDR_FORMAT, None);
        let shards = pipeline(device, "shards", &scene_layout, &shard_module, "fs_main", HDR_FORMAT, Some(additive()));
        let accum = pipeline(device, "accum", &post_layout, &post_module, "fs_accum", HDR_FORMAT, Some(additive()));
        let bright = pipeline(device, "bright", &post_layout, &post_module, "fs_bright", HDR_FORMAT, None);
        let down = pipeline(device, "down", &post_layout, &post_module, "fs_down", HDR_FORMAT, None);
        let up = pipeline(device, "up", &post_layout, &post_module, "fs_up", HDR_FORMAT, Some(additive()));

        Self {
            globals_buf,
            globals_bg,
            tex_bgl,
            sampler,
            index_buf,
            background,
            shards,
            accum,
            bright,
            down,
            up,
            post_module,
            composite_layout,
            composites: HashMap::new(),
            targets: None,
        }
    }

    fn read_group(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("texture read"),
            layout: &self.tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        })
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        if self.targets.as_ref().is_some_and(|t| t.size == (w, h)) {
            return;
        }
        let hdr = |label: &str, w: u32, h: u32, mips: u32| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                mip_level_count: mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HDR_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let scene_view = hdr("scene", w, h, 1).create_view(&Default::default());
        let accum_view = hdr("accum", w, h, 1).create_view(&Default::default());

        let levels = BLOOM_LEVELS.min(((w.min(h).max(2) as f32).log2() as u32).saturating_sub(1)).max(1);
        let bloom = hdr("bloom", (w / 2).max(1), (h / 2).max(1), levels);
        let bloom_views: Vec<_> = (0..levels)
            .map(|i| {
                bloom.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: i,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let bloom_reads = bloom_views.iter().map(|v| self.read_group(device, v)).collect();
        let bloom_read_tex_b = self.read_group(device, &bloom_views[0]);
        self.targets = Some(Targets {
            size: (w, h),
            scene_read: self.read_group(device, &scene_view),
            accum_read: self.read_group(device, &accum_view),
            scene_view,
            accum_view,
            bloom_views,
            bloom_reads,
            bloom_read_tex_b,
        });
    }

    fn composite_for(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        if !self.composites.contains_key(&format) {
            let p = pipeline(device, "composite", &self.composite_layout, &self.post_module, "fs_composite", format, None);
            self.composites.insert(format, p);
        }
        &self.composites[&format]
    }

    #[allow(clippy::too_many_arguments)]
    /// Render one frame (with `times.len()` motion-blur subframes) at `w`x`h` internal resolution,
    /// tonemapped into `output`. Submits its own command buffers.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        times: &[f32],
        (w, h): (u32, u32),
        output: &wgpu::TextureView,
        output_format: wgpu::TextureFormat,
    ) {
        self.ensure_targets(device, w, h);
        let n = times.len().max(1);
        let instances = scene.worms.shards_per_worm.saturating_mul(2);
        let weight = 1.0 / n as f32;

        for (i, &t) in times.iter().enumerate() {
            let g = scene.globals(t, w, h, weight);
            queue.write_buffer(&self.globals_buf, 0, bytemuck::bytes_of(&g));
            let tg = self.targets.as_ref().unwrap();
            let mut enc = device.create_command_encoder(&Default::default());
            {
                let mut rp = pass(&mut enc, "scene", &tg.scene_view, true);
                rp.set_bind_group(0, &self.globals_bg, &[]);
                rp.set_pipeline(&self.background);
                rp.draw(0..3, 0..1);
                rp.set_pipeline(&self.shards);
                rp.set_index_buffer(self.index_buf.slice(..), wgpu::IndexFormat::Uint16);
                rp.draw_indexed(0..12, 0, 0..instances);
            }
            {
                let mut rp = pass(&mut enc, "accumulate", &tg.accum_view, i == 0);
                rp.set_bind_group(0, &self.globals_bg, &[]);
                rp.set_bind_group(1, &tg.scene_read, &[]);
                rp.set_pipeline(&self.accum);
                rp.draw(0..3, 0..1);
            }
            queue.submit([enc.finish()]);
        }

        // The globals buffer now holds the last subframe; post only needs its post settings.
        self.composite_for(device, output_format);
        let tg = self.targets.as_ref().unwrap();
        let mut enc = device.create_command_encoder(&Default::default());
        let levels = tg.bloom_views.len();
        {
            let mut rp = pass(&mut enc, "bloom bright", &tg.bloom_views[0], true);
            rp.set_bind_group(0, &self.globals_bg, &[]);
            rp.set_bind_group(1, &tg.accum_read, &[]);
            rp.set_pipeline(&self.bright);
            rp.draw(0..3, 0..1);
        }
        for i in 1..levels {
            let mut rp = pass(&mut enc, "bloom down", &tg.bloom_views[i], true);
            rp.set_bind_group(0, &self.globals_bg, &[]);
            rp.set_bind_group(1, &tg.bloom_reads[i - 1], &[]);
            rp.set_pipeline(&self.down);
            rp.draw(0..3, 0..1);
        }
        for i in (0..levels.saturating_sub(1)).rev() {
            let mut rp = pass(&mut enc, "bloom up", &tg.bloom_views[i], false);
            rp.set_bind_group(0, &self.globals_bg, &[]);
            rp.set_bind_group(1, &tg.bloom_reads[i + 1], &[]);
            rp.set_pipeline(&self.up);
            rp.draw(0..3, 0..1);
        }
        {
            let mut rp = pass(&mut enc, "composite", output, true);
            rp.set_bind_group(0, &self.globals_bg, &[]);
            rp.set_bind_group(1, &tg.accum_read, &[]);
            rp.set_bind_group(2, &tg.bloom_read_tex_b, &[]);
            rp.set_pipeline(&self.composites[&output_format]);
            rp.draw(0..3, 0..1);
        }
        queue.submit([enc.finish()]);
    }
}

/// Render a frame offscreen and read it back as an 8-bit sRGB image.
pub fn capture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut Renderer,
    scene: &Scene,
    times: &[f32],
    (w, h): (u32, u32),
) -> image::RgbaImage {
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("capture"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    renderer.render(device, queue, scene, times, (w, h), &view, format);

    let row = w * 4;
    let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (padded * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    let slice = buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map readback buffer"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll device");
    let data = slice.get_mapped_range().expect("read mapped buffer");
    let mut pixels = Vec::with_capacity((row * h) as usize);
    for y in 0..h as usize {
        let start = y * padded as usize;
        pixels.extend_from_slice(&data[start..start + row as usize]);
    }
    drop(data);
    buf.unmap();
    image::RgbaImage::from_raw(w, h, pixels).expect("image size")
}
