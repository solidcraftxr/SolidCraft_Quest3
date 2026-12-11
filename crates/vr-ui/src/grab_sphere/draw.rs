//! Drawing the grab sphere: a glass ball, clear in its middle and darker toward its silhouette,
//! its far wall drawn too and no highlight on it, all in one colour. It is drawn over what is
//! behind it and hidden by what is in front of it (the model too), writing no depth: one colour
//! over itself comes out the same in any order, so both walls are drawn in one go.
//!
//! It is drawn with the controller it is on in the frame's layers: faint where the model hides
//! it ([`SphereGpu::draw_hidden`]), and the lasers drawn over everything are not drawn across it
//! ([`SphereGpu::stamp`]).

use egui_wgpu::wgpu;

/// How the ball is drawn this frame ([`super::GrabSphere::look`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    /// Its middle in the room (metres).
    pub centre: [f64; 3],
    /// Its radius (metres).
    pub radius: f64,
    /// Its colour, linear.
    pub colour: [f32; 3],
    /// How dark its silhouette is (0 to 1): seen edge-on it is this opaque, clearing toward its
    /// middle.
    pub alpha: f32,
    /// How quickly it clears toward its middle: the power of 1 − |cos| of the angle between its
    /// surface and the eye's ray.
    pub power: f32,
}

const SHADER: &str = r#"
struct G {
    view_proj: mat4x4<f32>,
    // xyz: the ball's middle in the room, w: its radius (metres).
    middle: vec4<f32>,
    // xyz: where the eye is in the room, w: how quickly the ball clears toward its middle.
    eye: vec4<f32>,
    // rgb: its colour (linear), a: how opaque its silhouette is.
    colour: vec4<f32>,
    // x: how much of that it keeps where the model hides it (`fs_sphere_through`).
    hidden: vec4<f32>,
};
@group(0) @binding(0) var<uniform> g: G;

struct O {
    @builtin(position) pos: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

@vertex
fn vs_sphere(@location(0) unit: vec3<f32>) -> O {
    var o: O;
    let at = g.middle.xyz + unit * g.middle.w;
    o.pos = g.view_proj * vec4<f32>(at, 1.0);
    o.at = at;
    o.normal = unit;
    return o;
}

// The near wall and the far one alike: clear where the eye looks straight through the surface,
// opaque toward where it grazes it (premultiplied).
@fragment
fn fs_sphere(i: O) -> @location(0) vec4<f32> {
    let n = normalize(i.normal + vec3<f32>(0.0, 1e-6, 0.0));
    let toward = normalize(g.eye.xyz - i.at + vec3<f32>(0.0, 1e-6, 0.0));
    let rim = pow(clamp(1.0 - abs(dot(n, toward)), 0.0, 1.0), max(g.eye.w, 0.01));
    let a = clamp(g.colour.a * rim, 0.0, 1.0);
    return vec4<f32>(g.colour.rgb * a, a);
}

// The ball where the model hides it: the same, fainter, over the model.
@fragment
fn fs_sphere_through(i: O) -> @location(0) vec4<f32> {
    let n = normalize(i.normal + vec3<f32>(0.0, 1e-6, 0.0));
    let toward = normalize(g.eye.xyz - i.at + vec3<f32>(0.0, 1e-6, 0.0));
    let rim = pow(clamp(1.0 - abs(dot(n, toward)), 0.0, 1.0), max(g.eye.w, 0.01));
    let a = clamp(g.colour.a * rim, 0.0, 1.0) * clamp(g.hidden.x, 0.0, 1.0);
    return vec4<f32>(g.colour.rgb * a, a);
}

// The ball's shape alone at the nearest depth there is (no colour is written): the lasers drawn
// over everything after it are not drawn across the ball.
@vertex
fn vs_sphere_stamp(@location(0) unit: vec3<f32>) -> O {
    var o: O;
    let at = g.middle.xyz + unit * g.middle.w;
    o.pos = g.view_proj * vec4<f32>(at, 1.0);
    o.pos.z = 0.0;
    o.at = at;
    o.normal = unit;
    return o;
}

@fragment
fn fs_sphere_stamp(i: O) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
"#;

/// The uniform's size in bytes: a matrix and four vectors.
const UNIFORM: u64 = 64 + 4 * 16;

/// Around the ball's axis, and from pole to pole: enough that a ball half a metre across shows no
/// corners at arm's length.
const SEGMENTS: u16 = 48;
const RINGS: u16 = 24;

/// What draws the ball on the window's device.
pub(crate) struct SphereGpu {
    pipeline: wgpu::RenderPipeline,
    /// The ball where what was drawn before it is nearer (`fs_sphere_through`).
    through: wgpu::RenderPipeline,
    /// The ball's shape into the depth alone (`vs_sphere_stamp`).
    stamp: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    /// It is drawn in this eye's picture.
    shown: bool,
    /// It is drawn where the model hides it too (its opacity there is over nothing).
    hidden_shown: bool,
}

impl SphereGpu {
    /// The ball for pictures in `format`, depth-tested against the depth buffer of the
    /// controllers' pass (`controllers::DEPTH`).
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> SphereGpu {
        use wgpu::util::DeviceExt as _;
        let module = device
            .create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("sc_vr_sphere"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sc_vr_sphere"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORM),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sc_vr_sphere"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        const ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];
        let make = |stages: [&str; 2], write_mask: wgpu::ColorWrites, depth_stencil: wgpu::DepthStencilState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sc_vr_sphere"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(stages[0]),
                    buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ATTRIBUTES })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(stages[1]),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask })],
                    compilation_options: Default::default(),
                }),
                // Both walls: the far one is seen through the near one.
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(depth_stencil),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        use crate::controllers::depth_state;
        use wgpu::{ColorWrites, CompareFunction};
        let pipeline = make(["vs_sphere", "fs_sphere"], ColorWrites::ALL, depth_state(false, CompareFunction::LessEqual));
        let through = make(["vs_sphere", "fs_sphere_through"], ColorWrites::ALL, depth_state(false, CompareFunction::Greater));
        let stamp = make(["vs_sphere_stamp", "fs_sphere_stamp"], ColorWrites::empty(), depth_state(true, CompareFunction::Always));
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sc_vr_sphere"),
            size: UNIFORM,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sc_vr_sphere"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let (points, triangles) = unit_sphere();
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sc_vr_sphere"),
            contents: &points.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>(),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sc_vr_sphere"),
            contents: &triangles.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>(),
            usage: wgpu::BufferUsages::INDEX,
        });
        SphereGpu { pipeline, through, stamp, uniform, bind, vertices, indices, count: triangles.len() as u32, shown: false, hidden_shown: false }
    }

    /// Before an eye's pass: the ball as that eye sees it (`view_proj` the room's view for it,
    /// `eye` where it is in the room); `None`, or a ball that is not one, draws nothing. `hidden`:
    /// how much of its opacity it keeps where the model hides it (0 to 1; 0: not drawn there).
    pub(crate) fn prepare(&mut self, queue: &wgpu::Queue, look: Option<&Look>, view_proj: &[[f32; 4]; 4], eye: [f64; 3], hidden: f32) {
        self.shown = false;
        self.hidden_shown = false;
        let Some(look) = look else { return };
        let bytes = uniform(look, view_proj, eye, hidden);
        if bytes.is_empty() {
            return;
        }
        queue.write_buffer(&self.uniform, 0, &bytes);
        self.shown = true;
        self.hidden_shown = hidden.is_finite() && hidden > 0.004;
    }

    /// Draw the ball in the eye's pass, as [`SphereGpu::prepare`] set it up.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.shown {
            self.with(pass, &self.pipeline);
        }
    }

    /// The ball where what is in `pass`'s depth buffer already is nearer (the model, drawn before
    /// it): fainter over it, writing no depth. While the depth holds the model's alone, as the
    /// controllers' is (`Controllers::draw_hidden`).
    pub(crate) fn draw_hidden(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.shown && self.hidden_shown {
            self.with(pass, &self.through);
        }
    }

    /// The ball's shape into `pass`'s depth buffer at the nearest depth there is, no colour: the
    /// lasers drawn over everything after it are not drawn across it (`Controllers::stamp`).
    pub(crate) fn stamp(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.shown {
            self.with(pass, &self.stamp);
        }
    }

    /// The ball with `pipeline`.
    fn with(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..self.count, 0, 0..1);
    }
}

/// The uniform's bytes for `look` seen with `view_proj` from `eye`, keeping `hidden` of its
/// opacity where the model hides it; empty for a ball that is not one (no finite middle, no
/// radius).
fn uniform(look: &Look, view_proj: &[[f32; 4]; 4], eye: [f64; 3], hidden: f32) -> Vec<u8> {
    let c = look.centre.map(|v| v as f32);
    let e = eye.map(|v| v as f32);
    let r = look.radius as f32;
    if !(c.iter().chain(&e).all(|v| v.is_finite()) && r.is_finite() && r > 0.0) {
        return Vec::new();
    }
    let hidden = if hidden.is_finite() { hidden.clamp(0.0, 1.0) } else { 0.0 };
    let rows: [[f32; 4]; 4] = [
        [c[0], c[1], c[2], r],
        [e[0], e[1], e[2], look.power],
        [look.colour[0], look.colour[1], look.colour[2], look.alpha.clamp(0.0, 1.0)],
        [hidden, 0.0, 0.0, 0.0],
    ];
    view_proj.iter().flatten().chain(rows.iter().flatten()).flat_map(|v| v.to_le_bytes()).collect()
}

/// A ball of radius 1 about the origin: its points (also its normals) and its triangles, each
/// wound counter-clockwise from outside.
fn unit_sphere() -> (Vec<[f32; 3]>, Vec<u16>) {
    let mut points = Vec::with_capacity(usize::from((SEGMENTS + 1) * (RINGS + 1)));
    for ring in 0..=RINGS {
        let (sin_lat, cos_lat) = (std::f32::consts::PI * f32::from(ring) / f32::from(RINGS)).sin_cos();
        for segment in 0..=SEGMENTS {
            let (sin_lon, cos_lon) = (std::f32::consts::TAU * f32::from(segment) / f32::from(SEGMENTS)).sin_cos();
            points.push([sin_lat * cos_lon, cos_lat, -sin_lat * sin_lon]);
        }
    }
    let row = SEGMENTS + 1;
    let mut triangles = Vec::with_capacity(usize::from(SEGMENTS) * usize::from(RINGS) * 6);
    for ring in 0..RINGS {
        for segment in 0..SEGMENTS {
            let (a, b) = (ring * row + segment, (ring + 1) * row + segment);
            triangles.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    (points, triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shader parses and is valid, with its entry points: the ball, the ball where the model
    /// hides it, and its shape alone for the depth.
    #[test]
    fn the_spheres_shader_is_valid() {
        let module = wgpu::naga::front::wgsl::parse_str(SHADER).expect("the shader parses");
        let names: Vec<&str> = module.entry_points.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["vs_sphere", "fs_sphere", "fs_sphere_through", "vs_sphere_stamp", "fs_sphere_stamp"]);
        let flags = wgpu::naga::valid::ValidationFlags::all();
        wgpu::naga::valid::Validator::new(flags, wgpu::naga::valid::Capabilities::empty()).validate(&module).expect("the shader is valid");
    }

    /// The uniform is as big as the shader reads it, holds the ball, the eye and the colour, and
    /// a ball that is not one is not drawn.
    #[test]
    fn the_uniform_has_the_shaders_layout() {
        let look = Look { centre: [0.1, 1.2, -0.3], radius: 0.01, colour: [0.5, 0.0, 0.0], alpha: 0.9, power: 1.5 };
        let identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let u = uniform(&look, &identity, [0.0, 1.6, 0.0], 0.35);
        assert_eq!(u.len() as u64, UNIFORM);
        let float = |at: usize| f32::from_le_bytes([u[at], u[at + 1], u[at + 2], u[at + 3]]);
        assert_eq!([float(64), float(64 + 12), float(80 + 4), float(80 + 12), float(96), float(96 + 12)], [0.1, 0.01, 1.6, 1.5, 0.5, 0.9]);
        assert_eq!(float(112), 0.35, "what it keeps where the model hides it");
        assert_eq!(uniform(&look, &identity, [0.0; 3], f32::NAN)[112..116], 0.0_f32.to_le_bytes(), "not a number: not drawn there");
        assert!(uniform(&Look { radius: 0.0, ..look }, &identity, [0.0; 3], 0.0).is_empty());
        assert!(uniform(&Look { centre: [f64::NAN; 3], ..look }, &identity, [0.0; 3], 0.0).is_empty());
        assert!(uniform(&look, &identity, [f64::INFINITY; 3], 0.0).is_empty());
    }

    /// Every point of the ball is on it, every triangle faces out (counter-clockwise from
    /// outside), and the indices stay within its points.
    #[test]
    fn the_ball_is_closed_and_faces_out() {
        let (points, triangles) = unit_sphere();
        assert!(points.iter().all(|p| ((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() - 1.0).abs() < 1e-5));
        assert_eq!(triangles.len() % 3, 0);
        assert!(triangles.iter().all(|&i| usize::from(i) < points.len()));
        let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let mut outward = 0;
        for t in triangles.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| points[usize::from(i)]);
            let (u, v) = (sub(b, a), sub(c, a));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let middle = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
            let facing = n[0] * middle[0] + n[1] * middle[1] + n[2] * middle[2];
            // At the poles a triangle has two corners at the pole and no area.
            assert!(facing >= -1e-6, "a triangle faces in");
            if facing > 0.0 {
                outward += 1;
            }
        }
        assert!(outward >= triangles.len() / 3 - 2 * usize::from(SEGMENTS));
    }
}
