//! Liquid Glass inside the window (added for Fast Download Manager; see ../../../src/ui.rs).
//!
//! A [`Glass`] shape in the paint list means: blur everything painted before this point inside the shape's
//! rectangle, tint it, and carry on painting on top. A frame with no such shape is painted exactly as upstream
//! egui-wgpu paints it.

use egui::{Color32, ViewportId, ViewportIdMap};
use wgpu::util::DeviceExt as _;

/// One pane of glass. Put it in the paint list as an `epaint::PaintCallback` whose `callback` is this value.
#[derive(Clone, Copy)]
pub struct Glass {
    /// Corner radii in points: top left, top right, bottom left, bottom right.
    pub radii: [f32; 4],
    /// Laid over the blur (premultiplied, as every `Color32` is).
    pub tint: Color32,
    /// Strength of the light edge; 0 for none.
    pub rim: f32,
    pub opacity: f32,
}

const SHADER: &str = r"
struct U {
    rect: vec4<f32>,
    radii: vec4<f32>,
    tint: vec4<f32>,
    // destination size, one source texel in uv
    size: vec4<f32>,
    // the part of the source that may be sampled, in uv
    clip: vec4<f32>,
    // rim, opacity
    extra: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var sharp: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
}

fn tap(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(src, samp, clamp(uv, u.clip.xy, u.clip.zw), 0.0);
}

// dual Kawase
@fragment
fn fs_down(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / u.size.xy;
    let o = u.size.zw;
    var c = tap(uv) * 4.0;
    c += tap(uv + vec2<f32>(-o.x, -o.y));
    c += tap(uv + vec2<f32>(o.x, -o.y));
    c += tap(uv + vec2<f32>(-o.x, o.y));
    c += tap(uv + vec2<f32>(o.x, o.y));
    return c / 8.0;
}

@fragment
fn fs_up(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / u.size.xy;
    let o = u.size.zw * 0.5;
    var c = tap(uv + vec2<f32>(-o.x * 2.0, 0.0));
    c += tap(uv + vec2<f32>(o.x * 2.0, 0.0));
    c += tap(uv + vec2<f32>(0.0, -o.y * 2.0));
    c += tap(uv + vec2<f32>(0.0, o.y * 2.0));
    c += tap(uv + vec2<f32>(-o.x, -o.y)) * 2.0;
    c += tap(uv + vec2<f32>(o.x, -o.y)) * 2.0;
    c += tap(uv + vec2<f32>(-o.x, o.y)) * 2.0;
    c += tap(uv + vec2<f32>(o.x, o.y)) * 2.0;
    return c / 12.0;
}

@fragment
fn fs_compose(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let hs = (u.rect.zw - u.rect.xy) * 0.5;
    let q = pos.xy - (u.rect.xy + hs);
    var r = u.radii.x;
    if (q.x > 0.0 && q.y <= 0.0) { r = u.radii.y; }
    if (q.x <= 0.0 && q.y > 0.0) { r = u.radii.z; }
    if (q.x > 0.0 && q.y > 0.0) { r = u.radii.w; }
    let k = abs(q) - hs + vec2<f32>(r, r);
    let d = length(max(k, vec2<f32>(0.0))) + min(max(k.x, k.y), 0.0) - r;
    let cover = clamp(0.5 - d, 0.0, 1.0) * u.extra.y;
    let under = textureLoad(sharp, vec2<i32>(pos.xy), 0);
    var blur = textureSampleLevel(src, samp, clamp(pos.xy / u.size.xy, u.clip.xy, u.clip.zw), 0.0);
    // a little more colour, as Apple's materials have
    let grey = dot(blur.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    blur = vec4<f32>(clamp(mix(vec3<f32>(grey), blur.rgb, 1.5), vec3<f32>(0.0), vec3<f32>(blur.a)), blur.a);
    var glass = u.tint + blur * (1.0 - u.tint.a);
    // light caught by the edge, strongest at the top
    let top = 1.0 - 0.6 * clamp((pos.y - u.rect.y) / max(u.rect.w - u.rect.y, 1.0), 0.0, 1.0);
    let edge = smoothstep(-2.0, -0.5, d) * u.extra.x * top;
    glass = vec4<f32>(min(glass.rgb + vec3<f32>(edge), vec3<f32>(1.0)), min(glass.a + edge, 1.0));
    return mix(under, glass, cover);
}

@fragment
fn fs_blit(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(src, vec2<i32>(pos.xy), 0);
}
";

/// Half, quarter and eighth size.
const LEVELS: usize = 3;
/// How far outside a pane (px) the blur reads.
const MARGIN: f32 = 48.0;

struct Target {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: [u32; 2],
}

struct Targets {
    scene: Target,
    sharp: Target,
    levels: [Target; LEVELS],
}

pub(crate) struct Compositor {
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    compose: wgpu::RenderPipeline,
    blit: wgpu::RenderPipeline,
    targets: ViewportIdMap<Targets>,
}

#[derive(Clone, Copy, Default)]
struct Uniforms {
    rect: [f32; 4],
    radii: [f32; 4],
    tint: [f32; 4],
    size: [f32; 4],
    clip: [f32; 4],
    extra: [f32; 4],
}

impl Uniforms {
    fn bytes(&self) -> Vec<u8> {
        [self.rect, self.radii, self.tint, self.size, self.clip, self.extra]
            .iter()
            .flatten()
            .flat_map(|f| f.to_le_bytes())
            .collect()
    }
}

fn target(device: &wgpu::Device, format: wgpu::TextureFormat, size: [u32; 2], usage: wgpu::TextureUsages) -> Target {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("egui_glass"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    Target { texture, view, size }
}

impl Compositor {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("egui_glass"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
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
            label: Some("egui_glass"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture_entry(3),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("egui_glass"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("egui_glass"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            format,
            down: pipeline("fs_down"),
            up: pipeline("fs_up"),
            compose: pipeline("fs_compose"),
            blit: pipeline("fs_blit"),
            layout,
            sampler,
            targets: Default::default(),
        }
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    pub fn forget(&mut self, keep: impl Fn(&ViewportId) -> bool) {
        self.targets.retain(|id, _| keep(id));
    }

    /// The off-screen picture this viewport is painted into while it has glass.
    pub fn scene(&mut self, device: &wgpu::Device, id: ViewportId, size: [u32; 2]) -> wgpu::TextureView {
        if self.targets.get(&id).is_none_or(|t| t.scene.size != size) {
            use wgpu::TextureUsages as U;
            let drawn = U::RENDER_ATTACHMENT | U::TEXTURE_BINDING;
            let level = |k: usize| {
                let s = [(size[0] >> k).max(1), (size[1] >> k).max(1)];
                target(device, self.format, s, drawn)
            };
            let targets = Targets {
                scene: target(device, self.format, size, drawn | U::COPY_SRC),
                sharp: target(device, self.format, size, U::TEXTURE_BINDING | U::COPY_DST),
                levels: [level(1), level(2), level(3)],
            };
            self.targets.insert(id, targets);
        }
        self.targets[&id].scene.view.clone()
    }

    #[expect(clippy::too_many_arguments)]
    fn pass(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        uniforms: Uniforms,
        src: &wgpu::TextureView,
        sharp: &wgpu::TextureView,
        out: &wgpu::TextureView,
        scissor: [u32; 4],
    ) {
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("egui_glass"),
            contents: &uniforms.bytes(),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("egui_glass"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(sharp) },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("egui_glass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: out,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.set_scissor_rect(scissor[0], scissor[1], scissor[2], scissor[3]);
        pass.draw(0..3, 0..1);
    }

    /// Turn what is under `rect` (px: left, top, right, bottom) in the scene into glass.
    pub fn pane(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        id: ViewportId,
        rect: [f32; 4],
        pixels_per_point: f32,
        glass: Glass,
    ) {
        let Some(t) = self.targets.get(&id) else { return };
        let full = t.scene.size;
        // the region, in pixels of a target that is `size` big
        let region = |margin: f32, size: [u32; 2]| -> [u32; 4] {
            let k = [size[0] as f32 / full[0] as f32, size[1] as f32 / full[1] as f32];
            let x0 = (((rect[0] - margin) * k[0]).floor().max(0.0) as u32).min(size[0]);
            let y0 = (((rect[1] - margin) * k[1]).floor().max(0.0) as u32).min(size[1]);
            let x1 = (((rect[2] + margin) * k[0]).ceil().max(0.0) as u32).min(size[0]);
            let y1 = (((rect[3] + margin) * k[1]).ceil().max(0.0) as u32).min(size[1]);
            [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
        };
        let inside = region(0.0, full);
        let copy = region(MARGIN, full);
        if inside[2] == 0 || inside[3] == 0 {
            return;
        }
        let at = |texture| wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x: copy[0], y: copy[1], z: 0 },
            aspect: wgpu::TextureAspect::All,
        };
        encoder.copy_texture_to_texture(
            at(&t.scene.texture),
            at(&t.sharp.texture),
            wgpu::Extent3d { width: copy[2], height: copy[3], depth_or_array_layers: 1 },
        );
        // only the copied region of each source holds this frame's picture
        let uniforms = |out: [u32; 2], source: [u32; 2], written: [u32; 4]| Uniforms {
            size: [out[0] as f32, out[1] as f32, 1.0 / source[0] as f32, 1.0 / source[1] as f32],
            clip: [
                (written[0] as f32 + 0.5) / source[0] as f32,
                (written[1] as f32 + 0.5) / source[1] as f32,
                (written[0] as f32 + written[2] as f32 - 0.5) / source[0] as f32,
                (written[1] as f32 + written[3] as f32 - 0.5) / source[1] as f32,
            ],
            ..Default::default()
        };
        let mut source: (&Target, [u32; 4]) = (&t.sharp, copy);
        for level in &t.levels {
            let to = region(MARGIN, level.size);
            if to[2] == 0 || to[3] == 0 {
                return;
            }
            let u = uniforms(level.size, source.0.size, source.1);
            self.pass(device, encoder, &self.down, u, &source.0.view, &t.sharp.view, &level.view, to);
            source = (level, to);
        }
        for level in t.levels[..LEVELS - 1].iter().rev() {
            let to = region(MARGIN, level.size);
            let u = uniforms(level.size, source.0.size, source.1);
            self.pass(device, encoder, &self.up, u, &source.0.view, &t.sharp.view, &level.view, to);
            source = (level, to);
        }
        let tint = glass.tint.to_array().map(|c| c as f32 / 255.0);
        let u = Uniforms {
            rect,
            radii: glass.radii.map(|r| r * pixels_per_point),
            tint,
            extra: [glass.rim, glass.opacity.clamp(0.0, 1.0), 0.0, 0.0],
            ..uniforms(full, source.0.size, source.1)
        };
        // `uniforms` sizes the clip in the source's uv, and `size.xy` maps a pixel to uv
        self.pass(device, encoder, &self.compose, u, &source.0.view, &t.sharp.view, &t.scene.view, inside);
    }

    /// Put the finished scene on the window.
    pub fn present(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, id: ViewportId, out: &wgpu::TextureView) {
        let Some(t) = self.targets.get(&id) else { return };
        let all = [0, 0, t.scene.size[0], t.scene.size[1]];
        self.pass(device, encoder, &self.blit, Uniforms::default(), &t.scene.view, &t.sharp.view, out, all);
    }
}
