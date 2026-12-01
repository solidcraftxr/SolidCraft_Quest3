//! The model's depth in the headset's own depth buffer round the tool arc's cards. The model is
//! drawn by the window's renderer into a picture of its own (`Renderer::draw_second_view`) with
//! the same projection as the room's, so its depth is the room's once turned round where the
//! renderer's runs reversed; the eye's pass writes it as it lays the model's picture down
//! (`fs_eye_depth`), so what is behind the model is hidden by it, as in the room.
//!
//! Round the tool arc's cards (`arc_blur`) the model's depth is written again after the floor's
//! grid ([`ModelDepth::bind_band`]): pushed back behind the arc as far as the blur's strength says
//! (all the way from half of it on, so an icon is never half hidden where the blur is strong), so
//! the arc's icons are drawn over the blurred model there and still hide each other.

use egui_wgpu::wgpu;

/// The band's draw, for depth pictures of one sample and of several.
pub struct ModelDepth {
    band_single: (wgpu::BindGroupLayout, wgpu::RenderPipeline),
    band_multi: (wgpu::BindGroupLayout, wgpu::RenderPipeline),
    /// The picture's size, whether the depth runs reversed, the depth it pushes the model's back
    /// to and the map into the blur's pictures.
    band_uniform: wgpu::Buffer,
}

/// The shader for a depth picture of `kind` (`texture_depth_2d` or the multisampled one); for
/// the arc's band (`band`) the depth is pushed back toward `D.size.w` as far as twice the blur's
/// strength says (read through `D.map` from the eye's picture into the blur's), and nothing is
/// written where it is none.
fn shader(kind: &str, band: bool) -> String {
    let (inputs, out) = if band {
        (
            "@group(0) @binding(2) var cover: texture_2d<f32>;\n@group(0) @binding(3) var smp: sampler;",
            "let m = textureSampleLevel(cover, smp, pos.xy / d.size.xy * d.map.xy + d.map.zw, 0.0).r;\n    let k = clamp(2.0 * m, 0.0, 1.0);\n    if (k <= 0.0) {\n        discard;\n    }\n    return mix(near, max(near, d.size.w), k);",
        )
    } else {
        ("", "return near;")
    };
    format!(
        r#"
// size: the picture's size (x, y), whether the depth runs reversed (z), the depth the band pushes
// the model's back to (w); map: from the eye's picture into the blur's (the band's only).
struct D {{ size: vec4<f32>, map: vec4<f32> }};
@group(0) @binding(0) var depth: {kind};
@group(0) @binding(1) var<uniform> d: D;
{inputs}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {{
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @builtin(frag_depth) f32 {{
    let dims = vec2<f32>(textureDimensions(depth));
    let at = vec2<i32>(clamp(floor(pos.xy * dims / d.size.xy), vec2<f32>(0.0), dims - 1.0));
    let z = textureLoad(depth, at, 0);
    let near = select(z, 1.0 - z, d.size.z > 0.5);
    {out}
}}
"#
    )
}

/// The pass's uniform as the shader's `D` takes it: the picture's size, whether the depth runs
/// reversed, the depth the arc's band pushes the model's back to and the map into the blur's
/// pictures (both 0 for the plain pass; numbers that are not ones are far and no map).
fn uniform(size: [u32; 2], reversed: bool, behind: f32, map: [f32; 4]) -> [u8; UNIFORM as usize] {
    let map = if map.iter().all(|v| v.is_finite()) { map } else { [0.0; 4] };
    let values = [
        size[0] as f32,
        size[1] as f32,
        if reversed { 1.0 } else { 0.0 },
        if behind.is_finite() { behind.clamp(0.0, 1.0) } else { 1.0 },
        map[0],
        map[1],
        map[2],
        map[3],
    ];
    let mut out = [0; UNIFORM as usize];
    for (bytes, v) in out.as_chunks_mut::<4>().0.iter_mut().zip(values) {
        *bytes = v.to_le_bytes();
    }
    out
}

/// The uniform's size: the shader's `D`, two `vec4<f32>`.
const UNIFORM: u64 = 32;

impl ModelDepth {
    /// The pipelines, for pictures in `format` with depth in `depth`.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, depth: wgpu::TextureFormat) -> ModelDepth {
        let band_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sc_vr_model_depth"),
            size: UNIFORM,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let make = |multisampled: bool, band: bool| {
            let kind = if multisampled { "texture_depth_multisampled_2d" } else { "texture_depth_2d" };
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("sc_vr_model_depth"),
                source: wgpu::ShaderSource::Wgsl(shader(kind, band).into()),
            });
            let mut entries = vec![
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(UNIFORM),
                    },
                    count: None,
                },
            ];
            if band {
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                });
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                });
            }
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("sc_vr_model_depth"), entries: &entries });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sc_vr_model_depth"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sc_vr_model_depth"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::empty() })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
            (layout, pipeline)
        };
        ModelDepth { band_single: make(false, true), band_multi: make(true, true), band_uniform }
    }

    /// What a draw needs to write the model's depth (`samples` a pixel, `reversed` or not, in
    /// `view`, for a picture of `size` pixels) within the tool arc's band (`arc_blur`): pushed
    /// back toward `behind` (0 near, 1 far; never nearer than the model) as far as twice the
    /// blur's strength (`cover`, read with `sampler` through `map` from the eye's picture) says,
    /// and none written where it is none. Drawn after the eye's picture, within the band's box.
    /// The uniform is written now, so the pass must be submitted before the next eye's is made.
    pub fn bind_band(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        samples: u32,
        reversed: bool,
        view: &wgpu::TextureView,
        size: [u32; 2],
        behind: f32,
        map: [f32; 4],
        cover: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> (&wgpu::RenderPipeline, wgpu::BindGroup) {
        let (layout, pipeline) = if samples > 1 { &self.band_multi } else { &self.band_single };
        queue.write_buffer(&self.band_uniform, 0, &uniform(size, reversed, behind, map));
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sc_vr_model_depth_band"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: self.band_uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(cover) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        (pipeline, bind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every shader is valid WGSL, with the two entry points the pipelines name: plain and for
    /// the arc's band, for either kind of picture.
    #[test]
    fn the_shaders_are_valid() {
        for kind in ["texture_depth_2d", "texture_depth_multisampled_2d"] {
            for band in [false, true] {
                let module = wgpu::naga::front::wgsl::parse_str(&shader(kind, band)).unwrap_or_else(|e| panic!("{kind} {band}: {e}"));
                let names: Vec<&str> = module.entry_points.iter().map(|e| e.name.as_str()).collect();
                assert_eq!(names, ["vs", "fs"], "{kind} {band}");
                wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::empty())
                    .validate(&module)
                    .unwrap_or_else(|e| panic!("{kind} {band}: {e:?}"));
            }
        }
    }

    /// The uniform written is as big as the shader's `D`, for either kind of picture, holds the
    /// size, the reversal, the band's depth (held to 0..1, far where it is not a number) and the
    /// map into the blur's pictures (none where it is not a number), and stays that size for a
    /// picture of no size.
    #[test]
    fn the_uniform_is_as_big_as_the_shader_reads_it() {
        for kind in ["texture_depth_2d", "texture_depth_multisampled_2d"] {
            for band in [false, true] {
                assert_eq!(super::super::tests::wgsl_struct_size(&shader(kind, band), "D"), UNIFORM, "{kind} {band}");
            }
        }
        let float = |bytes: &[u8], at: usize| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let bytes = uniform([1920, 1080], true, 0.97, [0.5, 0.25, -0.125, 2.0]);
        let all: Vec<f32> = (0..8).map(|k| float(&bytes, 4 * k)).collect();
        assert_eq!(all, [1920.0, 1080.0, 1.0, 0.97, 0.5, 0.25, -0.125, 2.0]);
        assert_eq!(float(&uniform([1, 1], false, f32::NAN, [0.0; 4]), 12), 1.0);
        assert_eq!(float(&uniform([1, 1], false, 7.0, [0.0; 4]), 12), 1.0);
        assert_eq!(float(&uniform([1, 1], false, 0.5, [1.0, f32::NAN, 0.0, 0.0]), 16), 0.0, "no map");
        assert_eq!(uniform([0, 0], false, 0.0, [0.0; 4]).len() as u64, UNIFORM);
        assert_eq!(uniform([u32::MAX; 2], false, -1.0, [f32::INFINITY; 4]).len() as u64, UNIFORM);
    }

    /// A kind of picture WGSL has not is refused by the parser, not drawn with.
    #[test]
    fn a_depth_picture_of_no_known_kind_is_refused() {
        assert!(wgpu::naga::front::wgsl::parse_str(&shader("texture_2d_of_nothing", false)).is_err());
        assert!(wgpu::naga::front::wgsl::parse_str(&shader("texture_2d_of_nothing", true)).is_err());
    }
}
