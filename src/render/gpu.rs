//! wgpu renderer: instanced quads, a glyph atlas and per-image textures.
//! Metal on macOS, Vulkan or OpenGL on Linux.

use std::collections::HashMap;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use winit::window::Window;

use crate::font::{Fonts, GlyphKey};
use crate::scene::{Frame, Rgba};

const ATLAS: u32 = 2048;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Inst {
    rect: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
    /// x: mode (0 quad, 1 glyph, 2 image), y: corner radius
    params: [f32; 4],
}

const SHADER: &str = r#"
struct U { screen: vec2<f32>, pad: vec2<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) local: vec2<f32>,
    @location(3) @interpolate(flat) params: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32,
      @location(0) rect: vec4<f32>, @location(1) uv: vec4<f32>,
      @location(2) color: vec4<f32>, @location(3) params: vec4<f32>) -> VOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0));
    let c = corners[vi];
    let p = rect.xy + c * rect.zw;
    var o: VOut;
    o.pos = vec4<f32>(p.x / u.screen.x * 2.0 - 1.0, 1.0 - p.y / u.screen.y * 2.0, 0.0, 1.0);
    o.uv = uv.xy + c * uv.zw;
    o.color = color;
    o.local = c * rect.zw;
    o.params = params;
    o.size = rect.zw;
    return o;
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    let mode = i.params.x;
    if (mode < 0.5) {
        var a = 1.0;
        let r = i.params.y;
        if (r > 0.0) {
            let half = i.size * 0.5;
            let q = abs(i.local - half) - (half - vec2<f32>(r, r));
            let d = length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - r;
            a = clamp(0.5 - d, 0.0, 1.0);
        }
        return vec4<f32>(i.color.rgb, i.color.a * a);
    } else if (mode < 1.5) {
        let cov = textureSampleLevel(tex, samp, i.uv, 0.0).r;
        return vec4<f32>(i.color.rgb, i.color.a * cov);
    }
    return textureSampleLevel(tex, samp, i.uv, 0.0);
}
"#;

struct AtlasEntry {
    uv: [f32; 4],
    left: i32,
    top: i32,
    w: u32,
    h: u32,
}

struct Atlas {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    map: HashMap<GlyphKey, Option<AtlasEntry>>,
    x: u32,
    y: u32,
    row_h: u32,
    generation: u64,
}

struct ImageTex {
    bind: wgpu::BindGroup,
    last_used: u64,
    bytes: usize,
}

/// Texture memory kept for images not on screen this frame.
const IMAGE_TEX_BUDGET: usize = 256 * 1024 * 1024;

pub struct GpuRenderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    uniform_bind: wgpu::BindGroup,
    tex_layout: wgpu::BindGroupLayout,
    nearest: wgpu::Sampler,
    linear: wgpu::Sampler,
    atlas: Atlas,
    images: HashMap<u64, ImageTex>,
    instances: wgpu::Buffer,
    capacity: usize,
    frame_no: u64,
    srgb: bool,
    desc: String,
}

fn to_linear(c: u8) -> f32 {
    let v = c as f32 / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

impl GpuRenderer {
    pub fn new(window: Arc<Window>, allow_software: bool) -> Result<GpuRenderer, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::all(), ..Default::default() });
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .ok_or("no GPU adapter")?;
        let info = adapter.get_info();
        if info.device_type == wgpu::DeviceType::Cpu && !allow_software {
            return Err(format!("only a software adapter is available ({})", info.name));
        }
        log::info!("GPU adapter: {} ({:?})", info.name, info.backend);
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("lumora"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            },
            None,
        ))
        .map_err(|e| e.to_string())?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).or(caps.formats.first().copied()).ok_or("surface has no formats")?;
        let srgb = format.is_srgb();
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("lumora"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let uni_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&uni_layout, &tex_layout], push_constant_ranges: &[] });
        let attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lumora"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Inst>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let uniform_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &uni_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let sampler = |f: wgpu::FilterMode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: f,
                min_filter: f,
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                ..Default::default()
            })
        };
        let nearest = sampler(wgpu::FilterMode::Nearest);
        let linear = sampler(wgpu::FilterMode::Linear);
        let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d { width: ATLAS, height: ATLAS, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let atlas_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &tex_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&atlas_tex.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&nearest) },
            ],
        });
        let capacity = 4096;
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (capacity * std::mem::size_of::<Inst>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(GpuRenderer {
            surface,
            device,
            queue,
            config,
            pipeline,
            uniform,
            uniform_bind,
            tex_layout,
            nearest,
            linear,
            atlas: Atlas { texture: atlas_tex, bind: atlas_bind, map: HashMap::new(), x: 0, y: 0, row_h: 0, generation: u64::MAX },
            images: HashMap::new(),
            instances,
            capacity,
            frame_no: 0,
            srgb,
            desc: format!("GPU · {:?} · {}", info.backend, info.name),
        })
    }

    fn color(&self, c: Rgba) -> [f32; 4] {
        let a = c[3] as f32 / 255.0;
        if self.srgb {
            [to_linear(c[0]), to_linear(c[1]), to_linear(c[2]), a]
        } else {
            [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, a]
        }
    }

    fn reset_atlas(&mut self) {
        self.atlas.map.clear();
        self.atlas.x = 0;
        self.atlas.y = 0;
        self.atlas.row_h = 0;
    }

    /// Returns None when the atlas is full.
    fn glyph(&mut self, key: GlyphKey, fonts: &mut Fonts) -> Option<Option<&AtlasEntry>> {
        if self.atlas.map.contains_key(&key) {
            return Some(self.atlas.map.get(&key).unwrap().as_ref());
        }
        let Some(bm) = fonts.glyph(key) else {
            self.atlas.map.insert(key, None);
            return Some(None);
        };
        let (w, h) = (bm.w, bm.h);
        if w + 1 > ATLAS || h + 1 > ATLAS {
            self.atlas.map.insert(key, None);
            return Some(None);
        }
        let a = &mut self.atlas;
        if a.x + w + 1 > ATLAS {
            a.x = 0;
            a.y += a.row_h + 1;
            a.row_h = 0;
        }
        if a.y + h + 1 > ATLAS {
            return None;
        }
        let (x, y) = (a.x, a.y);
        a.x += w + 1;
        a.row_h = a.row_h.max(h);
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.atlas.texture, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All },
            &bm.data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: None },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let s = ATLAS as f32;
        let e = AtlasEntry { uv: [x as f32 / s, y as f32 / s, w as f32 / s, h as f32 / s], left: bm.left, top: bm.top, w, h };
        self.atlas.map.insert(key, Some(e));
        Some(self.atlas.map.get(&key).unwrap().as_ref())
    }

    fn image_bind(&mut self, img: &crate::graphics::ImageData) {
        if let Some(t) = self.images.get_mut(&img.id) {
            t.last_used = self.frame_no;
            return;
        }
        let format = if self.srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
        let max = self.device.limits().max_texture_dimension_2d;
        if img.w > max || img.h > max {
            return;
        }
        let size = wgpu::Extent3d { width: img.w, height: img.h, depth_or_array_layers: 1 };
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("image"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &img.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(img.w * 4), rows_per_image: None },
            size,
        );
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.tex_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&tex.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.linear) },
            ],
        });
        self.images.insert(img.id, ImageTex { bind, last_used: self.frame_no, bytes: img.rgba.len() });
    }

    fn quad_inst(&self, q: &crate::scene::Quad) -> Inst {
        Inst { rect: [q.x as f32, q.y as f32, q.w as f32, q.h as f32], uv: [0.0; 4], color: self.color(q.color), params: [0.0, q.radius, 0.0, 0.0] }
    }

    /// Build glyph instances; None if the atlas overflowed.
    fn glyph_insts(&mut self, frame: &crate::scene::Layer, fonts: &mut Fonts) -> Option<Vec<Inst>> {
        let mut out = Vec::with_capacity(frame.glyphs.len());
        for g in &frame.glyphs {
            let color = self.color(g.color);
            match self.glyph(g.key, fonts)? {
                Some(e) => out.push(Inst {
                    rect: [(g.x + e.left) as f32, (g.y + e.top) as f32, e.w as f32, e.h as f32],
                    uv: e.uv,
                    color,
                    params: [1.0, 0.0, 0.0, 0.0],
                }),
                None => {}
            }
        }
        Some(out)
    }
}

impl super::Renderer for GpuRenderer {
    fn resize(&mut self, w: u32, h: u32) {
        self.config.width = w.max(1);
        self.config.height = h.max(1);
        self.surface.configure(&self.device, &self.config);
    }

    fn render(&mut self, frame: &Frame, fonts: &mut Fonts) {
        self.frame_no += 1;
        if self.atlas.generation != fonts.generation {
            self.reset_atlas();
            self.atlas.generation = fonts.generation;
        }
        let mut all_glyphs = Vec::new();
        for layer in &frame.layers {
            match self.glyph_insts(layer, fonts) {
                Some(g) => all_glyphs.push(g),
                None => {
                    all_glyphs.clear();
                    break;
                }
            }
        }
        if all_glyphs.len() != frame.layers.len() {
            self.reset_atlas();
            all_glyphs = frame.layers.iter().map(|l| self.glyph_insts(l, fonts).unwrap_or_default()).collect();
        }

        // Per layer: [start, under_end) quads, images, [text_start, end) glyphs + over quads.
        struct Span {
            start: u32,
            under_end: u32,
            images: Vec<(u32, u64, crate::mux::Rect)>,
            text_start: u32,
            end: u32,
        }
        let mut insts: Vec<Inst> = Vec::new();
        let mut spans = Vec::new();
        for (layer, glyphs) in frame.layers.iter().zip(all_glyphs) {
            let start = insts.len() as u32;
            insts.extend(layer.under.iter().map(|q| self.quad_inst(q)));
            let under_end = insts.len() as u32;
            let mut images = Vec::new();
            for im in &layer.images {
                self.image_bind(&im.img);
                if !self.images.contains_key(&im.img.id) {
                    continue;
                }
                images.push((insts.len() as u32, im.img.id, im.clip));
                insts.push(Inst { rect: [im.x as f32, im.y as f32, im.w as f32, im.h as f32], uv: [0.0, 0.0, 1.0, 1.0], color: [1.0; 4], params: [2.0, 0.0, 0.0, 0.0] });
            }
            let text_start = insts.len() as u32;
            insts.extend(glyphs);
            insts.extend(layer.over.iter().map(|q| self.quad_inst(q)));
            spans.push(Span { start, under_end, images, text_start, end: insts.len() as u32 });
        }
        let total = insts.len() as u32;

        if insts.len() > self.capacity {
            self.capacity = insts.len().next_power_of_two();
            self.instances = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (self.capacity * std::mem::size_of::<Inst>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !insts.is_empty() {
            self.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&insts));
        }
        let (sw, sh) = (self.config.width as f32, self.config.height as f32);
        self.queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&[sw, sh, 0.0, 0.0]));

        let output = match self.surface.get_current_texture() {
            Ok(o) => o,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(e) => {
                log::warn!("surface error: {:?}", e);
                return;
            }
        };
        let view = output.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let c = self.color(frame.clear);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: c[0] as f64, g: c[1] as f64, b: c[2] as f64, a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if total > 0 {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.uniform_bind, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                for sp in &spans {
                    pass.set_bind_group(1, &self.atlas.bind, &[]);
                    if sp.under_end > sp.start {
                        pass.draw(0..6, sp.start..sp.under_end);
                    }
                    for (i, id, clip) in &sp.images {
                        let x0 = clip.x.clamp(0, sw as i32) as u32;
                        let y0 = clip.y.clamp(0, sh as i32) as u32;
                        let x1 = (clip.x + clip.w).clamp(0, sw as i32) as u32;
                        let y1 = (clip.y + clip.h).clamp(0, sh as i32) as u32;
                        if x1 <= x0 || y1 <= y0 {
                            continue;
                        }
                        pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
                        pass.set_bind_group(1, &self.images[id].bind, &[]);
                        pass.draw(0..6, *i..*i + 1);
                    }
                    pass.set_scissor_rect(0, 0, self.config.width, self.config.height);
                    pass.set_bind_group(1, &self.atlas.bind, &[]);
                    if sp.end > sp.text_start {
                        pass.draw(0..6, sp.text_start..sp.end);
                    }
                }
            }
        }
        self.queue.submit(Some(enc.finish()));
        output.present();

        // Drop textures of images not shown for a while, and the least
        // recently shown ones while they take more than the budget (a
        // changing drawing or animation makes a new texture every frame).
        let now = self.frame_no;
        self.images.retain(|_, t| now - t.last_used < 300);
        let mut total: usize = self.images.values().map(|t| t.bytes).sum();
        if total > IMAGE_TEX_BUDGET {
            let mut old: Vec<(u64, u64, usize)> = self.images.iter().filter(|(_, t)| t.last_used < now).map(|(id, t)| (t.last_used, *id, t.bytes)).collect();
            old.sort_unstable();
            for (_, id, bytes) in old {
                if total <= IMAGE_TEX_BUDGET {
                    break;
                }
                self.images.remove(&id);
                total -= bytes;
            }
        }
        let _ = &self.nearest;
    }

    fn name(&self) -> &'static str {
        "gpu"
    }

    fn info(&self) -> String {
        self.desc.clone()
    }
}
