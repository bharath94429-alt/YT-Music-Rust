use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use std::sync::Arc;
use parking_lot::Mutex;
use ytm_core::backdrop::extract_wgsl_shader;

pub const KAWARP_GRID_SIZE: u32 = 32;

/// GPU resources holding the compiled Kawarp WGSL shader pipeline + dual cover art textures.
pub struct KawarpGpuResources {
    pub pipeline: wgpu::RenderPipeline,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
    pub uniform_buffer: wgpu::Buffer,
    pub sampler: wgpu::Sampler,
    pub tex_a: wgpu::Texture,
    pub tex_b: wgpu::Texture,
    pub pending_tex_a: Option<(u32, u32, Vec<u8>)>,
    pub pending_tex_b: Option<(u32, u32, Vec<u8>)>,
}

pub struct SharedBackdropTexture {
    pub inner: Mutex<PendingCoverSwap>,
}

#[derive(Default)]
pub struct PendingCoverSwap {
    pub next_a: Option<(u32, u32, Vec<u8>)>,
    pub next_b: Option<(u32, u32, Vec<u8>)>,
}

pub struct KawarpUniformPod {
    pub blend: f32,
    pub time: f32,
    pub intensity: f32,
    pub scale: f32,
    pub saturation: f32,
    pub dim: f32,
    pub resolution: [f32; 2],
    pub contrast: f32,
    pub dither: f32,
    pub rotate: f32,
    pub alpha: f32,
}

impl KawarpUniformPod {
    pub fn to_bytes(&self) -> [u8; 48] {
        let vals = [
            self.blend,
            self.time,
            self.intensity,
            self.scale,
            self.saturation,
            self.dim,
            self.resolution[0],
            self.resolution[1],
            self.contrast,
            self.dither,
            self.rotate,
            self.alpha,
        ];
        let mut out = [0u8; 48];
        for (i, v) in vals.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        out
    }
}

pub struct KawarpCallback {
    pub uniforms: KawarpUniformPod,
    pub tex_swap: Arc<SharedBackdropTexture>,
}

impl KawarpGpuResources {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
        initial_palette: [[f32; 4]; 4],
    ) -> Self {
        let wgsl = extract_wgsl_shader().replace("GRID_SIZE", &KAWARP_GRID_SIZE.to_string());
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kawarp_shader"),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kawarp_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kawarp_pl"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kawarp_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kawarp_uniforms"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kawarp_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let pixels = generate_palette_rgba(32, 32, initial_palette);
        let tex_a = create_rgba_texture(device, queue, "kawarp_tex_a", 32, 32, &pixels);
        let tex_b = create_rgba_texture(device, queue, "kawarp_tex_b", 32, 32, &pixels);
        let bind_group = rebuild_bind_group(device, &bind_group_layout, &uniform_buffer, &tex_a, &tex_b, &sampler);

        Self {
            pipeline,
            bind_group_layout,
            bind_group,
            uniform_buffer,
            sampler,
            tex_a,
            tex_b,
            pending_tex_a: None,
            pending_tex_b: None,
        }
    }
}

fn create_rgba_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    w: u32,
    h: u32,
    rgba: &[u8],
) -> wgpu::Texture {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * w.max(1)),
            rows_per_image: Some(h.max(1)),
        },
        wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
    );
    tex
}

fn rebuild_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buffer: &wgpu::Buffer,
    tex_a: &wgpu::Texture,
    tex_b: &wgpu::Texture,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let view_a = tex_a.create_view(&wgpu::TextureViewDescriptor::default());
    let view_b = tex_b.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("kawarp_bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view_a),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&view_b),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

pub fn generate_palette_rgba(w: u32, h: u32, pal: [[f32; 4]; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let fy = y as f32 / (h.max(2) - 1) as f32;
        for x in 0..w {
            let fx = x as f32 / (w.max(2) - 1) as f32;
            let top = lerp4(pal[0], pal[1], fx);
            let bot = lerp4(pal[2], pal[3], fx);
            let c = lerp4(top, bot, fy);
            out.push((c[0].clamp(0.0, 1.0) * 255.0) as u8);
            out.push((c[1].clamp(0.0, 1.0) * 255.0) as u8);
            out.push((c[2].clamp(0.0, 1.0) * 255.0) as u8);
            out.push(255);
        }
    }
    out
}

fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

impl CallbackTrait for KawarpCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(res) = callback_resources.get_mut::<KawarpGpuResources>() else {
            return Vec::new();
        };
        queue.write_buffer(&res.uniform_buffer, 0, &self.uniforms.to_bytes());
        let mut swapped = false;
        let mut swap = self.tex_swap.inner.lock();
        if let Some((w, h, rgba)) = swap.next_a.take() {
            res.tex_a = create_rgba_texture(device, queue, "kawarp_tex_a", w, h, &rgba);
            swapped = true;
        }
        if let Some((w, h, rgba)) = swap.next_b.take() {
            res.tex_b = create_rgba_texture(device, queue, "kawarp_tex_b", w, h, &rgba);
            swapped = true;
        }
        if swapped {
            res.bind_group = rebuild_bind_group(
                device,
                &res.bind_group_layout,
                &res.uniform_buffer,
                &res.tex_a,
                &res.tex_b,
                &res.sampler,
            );
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        if let Some(res) = callback_resources.get::<KawarpGpuResources>() {
            render_pass.set_pipeline(&res.pipeline);
            render_pass.set_bind_group(0, &res.bind_group, &[]);
            render_pass.draw(0..(KAWARP_GRID_SIZE * KAWARP_GRID_SIZE * 6), 0..1);
        }
    }
}
