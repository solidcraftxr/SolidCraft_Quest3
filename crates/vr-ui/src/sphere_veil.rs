//! The grab sphere over the sketch's numbers. A sketch's dimension values and relation glyphs
//! are signs drawn over everything, after the grab sphere, so on their own they paint over the
//! ball whichever is nearer. Here each of them is drawn once more, straight after itself, as the
//! ball's glass where the ball is in front of it: the number then shows through the ball, dimmed,
//! and one in front of the ball covers it as before, so the two give each other's depth away.
//!
//! - The ball is worked out for each pixel of the number's board (the ray from the eye to that
//!   point of the board against the ball itself: its middle and its radius), so nothing else is
//!   drawn or kept: no picture of the ball's depth, no pass of its own. Where the ray meets the
//!   ball before the board, the ball's own glass is laid over the number (one wall where the
//!   number is inside the ball, both where it is behind it, shaded as `grab_sphere::draw` shades
//!   them), and the number is dimmed besides ([`BEHIND_SPHERE`]).
//! - Only the ball that is seen counts: the piece is tested against the room's depth at the
//!   ball's nearest wall there (its depth written by the shader, nothing kept), exactly as the
//!   ball itself is, so a ball inside the model changes no number.
//! - The numbers are otherwise as they were: over the model, the controllers and the rest.
//!
//! It costs a small quad for each number shown, and only while the ball and a number are.

use egui_wgpu::wgpu;

use crate::grab_sphere;

/// How much of its brightness a sketch's number loses where the grab sphere is in front of it
/// (0 to 1), on top of the ball's own glass: 0 leaves it to the glass alone (clear in the ball's
/// middle), 1 hides it behind the ball.
pub(crate) const BEHIND_SPHERE: f64 = 0.5;

const SHADER: &str = r#"
// A sign's own: the room's view, the sampler and its picture (`sign_layout`).
struct M { view_proj: mat4x4<f32> };
@group(0) @binding(0) var<uniform> m: M;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(3) var sign_src: texture_2d<f32>;

struct V {
    view_proj: mat4x4<f32>,
    // xyz: the ball's middle in the room, w: its radius (metres).
    middle: vec4<f32>,
    // xyz: where the eye is in the room, w: how quickly the ball clears toward its middle.
    eye: vec4<f32>,
    // rgb: the ball's colour (linear), a: how opaque its silhouette is.
    colour: vec4<f32>,
    // x: how much of its brightness a number behind the ball loses.
    look: vec4<f32>,
};
@group(1) @binding(0) var<uniform> v: V;

struct S { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) at: vec3<f32> };

@vertex
fn vs_veil(@location(0) at: vec3<f32>, @location(1) uv: vec2<f32>) -> S {
    var o: S;
    o.pos = m.view_proj * vec4<f32>(at, 1.0);
    o.uv = uv;
    o.at = at;
    return o;
}

struct F { @location(0) colour: vec4<f32>, @builtin(frag_depth) depth: f32 };

// The ball's glass over this point of the board, where the ball is between it and the eye; the
// depth is the ball's nearest wall there, so the room hides this as it hides the ball.
@fragment
fn fs_veil(i: S) -> F {
    let c = textureSampleLevel(sign_src, smp, i.uv, 0.0);
    if c.a < 0.02 {
        discard;
    }
    let to_board = i.at - v.eye.xyz;
    let reach = length(to_board);
    if reach < 1e-6 {
        discard;
    }
    let way = to_board / reach;
    let off = v.eye.xyz - v.middle.xyz;
    let along = dot(off, way);
    let radius = max(v.middle.w, 1e-6);
    let through = along * along - (dot(off, off) - radius * radius);
    if through <= 0.0 {
        discard;
    }
    let chord = sqrt(through);
    let front = -along - chord;
    let rear = -along + chord;
    // The ball's walls between the eye and the board here, and the nearest of them.
    var walls = 0.0;
    var nearest = 0.0;
    if front > 0.0 && front < reach {
        walls = 1.0;
        nearest = front;
    }
    if rear > 0.0 && rear < reach {
        if walls == 0.0 {
            nearest = rear;
        }
        walls = walls + 1.0;
    }
    if walls == 0.0 {
        discard;
    }
    // One wall as the ball is drawn: clear where the eye looks straight through it, opaque
    // toward where it grazes it; the same for the near wall and the far one.
    let rim = pow(clamp(1.0 - chord / radius, 0.0, 1.0), max(v.eye.w, 0.01));
    let wall = clamp(v.colour.a * rim, 0.0, 1.0);
    let glass = 1.0 - pow(1.0 - wall, walls);
    let a = (1.0 - (1.0 - glass) * (1.0 - clamp(v.look.x, 0.0, 1.0))) * c.a;
    let p = v.view_proj * vec4<f32>(v.eye.xyz + way * nearest, 1.0);
    var o: F;
    o.colour = vec4<f32>(v.colour.rgb * a, a);
    o.depth = clamp(p.z / max(p.w, 1e-6), 0.0, 1.0);
    return o;
}
"#;

/// The uniform's size in bytes: a matrix and four vectors.
const UNIFORM: u64 = 64 + 4 * 16;

/// Whether the shader is one the GPU will take: parsed and checked here before it is handed to
/// the device, so a mistake in it leaves the numbers as they were instead of stopping the app.
fn shader_valid() -> bool {
    use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};
    wgpu::naga::front::wgsl::parse_str(SHADER)
        .is_ok_and(|module| Validator::new(ValidationFlags::all(), Capabilities::empty()).validate(&module).is_ok())
}

/// What draws the ball's glass over the numbers behind it, on the window's device.
pub(crate) struct Veil {
    /// `None` where the shader is not valid ([`shader_valid`]): nothing is drawn.
    pipeline: Option<wgpu::RenderPipeline>,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    /// There is a ball to lay over the numbers in this eye's picture.
    shown: bool,
}

impl Veil {
    /// For pictures in `format`, over signs whose bind groups are of `sign_layout` (the room's
    /// view, the sampler and the sign's picture), tested against the depth buffer of the
    /// controllers' pass (`controllers::DEPTH`) and writing none.
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, sign_layout: &wgpu::BindGroupLayout) -> Veil {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sc_vr_veil"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORM),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sc_vr_veil"),
            bind_group_layouts: &[Some(sign_layout), Some(&layout)],
            immediate_size: 0,
        });
        const ATTRIBUTES: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2];
        let valid = shader_valid();
        if !valid {
            log::warn!("VR: the grab sphere's shader over the sketch's numbers is not valid; the numbers stay over the sphere");
        }
        let pipeline = valid.then(|| {
            let module = device
                .create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("sc_vr_veil"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sc_vr_veil"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_veil"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: crate::SIGN_VERTEX,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTRIBUTES,
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_veil"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                // A sign is seen from either side.
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(crate::controllers::depth_state(false, wgpu::CompareFunction::LessEqual)),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sc_vr_veil"),
            size: UNIFORM,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sc_vr_veil"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        Veil { pipeline, uniform, bind, shown: false }
    }

    /// Before an eye's pass: the ball as that eye sees it (`view_proj` the room's view for it,
    /// `eye` where it is in the room). `None` (no ball, or no number to lay it over), or a ball
    /// that is not one, draws nothing.
    pub(crate) fn prepare(&mut self, queue: &wgpu::Queue, look: Option<&grab_sphere::Look>, view_proj: &[[f32; 4]; 4], eye: [f64; 3]) {
        self.shown = false;
        let (Some(look), true) = (look, self.pipeline.is_some()) else { return };
        let bytes = uniform(look, view_proj, eye, solidcraft_vr::tune!(BEHIND_SPHERE));
        if bytes.is_empty() {
            return;
        }
        queue.write_buffer(&self.uniform, 0, &bytes);
        self.shown = true;
    }

    /// The ball's glass over the sign just drawn in the eye's pass: `sign` its bind group (the
    /// room's view, the sampler, its picture), `vertices` its own among the sign vertices, which
    /// are the pass's vertex buffer. The caller sets its next pipeline itself.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, sign: &wgpu::BindGroup, vertices: std::ops::Range<u32>) {
        let Some(pipeline) = self.pipeline.as_ref().filter(|_| self.shown) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, sign, &[]);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.draw(vertices, 0..1);
    }
}

/// The uniform's bytes for the ball `look` seen with `view_proj` from `eye`, a number behind it
/// losing `dim` of its brightness; empty for a ball that is not one (no finite middle, no radius).
fn uniform(look: &grab_sphere::Look, view_proj: &[[f32; 4]; 4], eye: [f64; 3], dim: f64) -> Vec<u8> {
    let c = look.centre.map(|v| v as f32);
    let e = eye.map(|v| v as f32);
    let r = look.radius as f32;
    if !(c.iter().chain(&e).all(|v| v.is_finite()) && r.is_finite() && r > 0.0) {
        return Vec::new();
    }
    let dim = if dim.is_finite() { dim.clamp(0.0, 1.0) as f32 } else { 0.0 };
    let rows: [[f32; 4]; 4] = [
        [c[0], c[1], c[2], r],
        [e[0], e[1], e[2], look.power],
        [look.colour[0], look.colour[1], look.colour[2], look.alpha.clamp(0.0, 1.0)],
        [dim, 0.0, 0.0, 0.0],
    ];
    view_proj.iter().flatten().chain(rows.iter().flatten()).flat_map(|v| v.to_le_bytes()).collect()
}
