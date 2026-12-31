//! The tool arc's 3D icons in the frame (`solidcraft_vr::icon_models`, the user's sculpted icons):
//! read beside the frame from the files the host hands over ([`Files`]: the app's package on a
//! standalone headset, the repository's folder on a computer), put on the GPU a slice a frame into
//! one vertex buffer and one index buffer for every icon, and drawn on the cards that show them:
//! lit, each part in its role's colour (the neutral ones from the theme, the accent from the VR
//! accent setting, the glass see-through), one draw a card (two with glass), all with one pipeline
//! and one bind group, in the room's depth as the controllers are (what is nearer hides them). A
//! card whose tool has no model, or before the models are on the GPU, shows its flat icon as
//! before.
//!
//! They are in the frame's layers as the controllers are: faint where the model hides them
//! ([`IconGpu::draw_hidden`]), and the lasers drawn over everything are not drawn across them
//! ([`IconGpu::stamp`]).

use std::collections::HashMap;
use std::sync::Arc;

use egui_wgpu::{self, wgpu};
use solidcraft_vr::icon_models::{self, Role, Span};
use solidcraft_vr::model::Mat4;

/// Reads a file of the icons' folder (`exports/`: `icons.json` and the parts) by its name. Called
/// beside the frame, never in it.
pub type Files = Box<dyn FnMut(&str) -> Result<Vec<u8>, String> + Send>;

/// The largest file of the icons' folder taken (bytes): a host need not read a bigger one whole.
pub const MAX_FILE: u64 = icon_models::MAX_PART_BYTES as u64;

/// The icons as the GPU takes them: every icon's vertices and indices, each icon's place in them,
/// and the icon each icon id shows.
pub struct Loaded {
    pub vertices: Vec<u8>,
    pub indices: Vec<u8>,
    pub spans: Vec<Span>,
    pub ids: HashMap<String, usize>,
    /// Each vertex's outline way ([`outline_ways`]), three `f32` a vertex; anything else (none)
    /// draws no outlines.
    pub edges: Vec<u8>,
}

/// Each vertex's outline way: the normals of every vertex of the same icon at the same place
/// (to a hundred-thousandth of the icon's size) added up, at length 1, so an outline pushed
/// along it stays closed where faces meet at a hard corner; a vertex whose sum is nothing keeps
/// its own normal. Three `f32` a vertex of `vertices` ([`icon_models::VERTEX_BYTES`] each:
/// its place, its normal, its role), the icons' vertices where `spans` say.
pub fn outline_ways(vertices: &[u8], spans: &[Span]) -> Vec<u8> {
    let stride = icon_models::VERTEX_BYTES as usize;
    let count = vertices.len() / stride;
    let float = |v: usize, k: usize| {
        let at = v * stride + 4 * k;
        vertices.get(at..at + 4).map_or(0.0, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let mut starts: Vec<usize> = spans.iter().map(|s| s.base_vertex as usize).filter(|b| *b < count).collect();
    starts.push(0);
    starts.sort_unstable();
    starts.dedup();
    let mut ways = vec![[0.0_f32; 3]; count];
    for (k, &start) in starts.iter().enumerate() {
        let end = starts.get(k + 1).copied().unwrap_or(count).min(count);
        let key = |v: usize| [0, 1, 2].map(|i| (float(v, i) * 1e5).round() as i64);
        let mut sums: HashMap<[i64; 3], [f32; 3]> = HashMap::new();
        for v in start..end {
            let sum = sums.entry(key(v)).or_insert([0.0; 3]);
            for (i, s) in sum.iter_mut().enumerate() {
                *s += float(v, 3 + i);
            }
        }
        for (v, way) in ways.iter_mut().enumerate().take(end).skip(start) {
            let s = sums.get(&key(v)).copied().unwrap_or([0.0; 3]);
            let length = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
            *way = if length > 1e-6 && length.is_finite() { s.map(|c| c / length) } else { [float(v, 3), float(v, 4), float(v, 5)] };
        }
    }
    ways.iter().flatten().flat_map(|v| v.to_le_bytes()).collect()
}

impl Loaded {
    /// The icon `icon` (an icon id) shows, where it has a model.
    pub fn of(&self, icon: &str) -> Option<usize> {
        self.ids.get(icon).copied()
    }

    /// The icon the tool `command` (a command's id) shows, where it has a model: its own
    /// (`vr_tools::own_model`) before that of its 2D icon `icon`, which other tools can share. Its
    /// colour stays its 2D icon's ([`tint_of`]).
    pub fn tool(&self, command: &str, icon: Option<&str>) -> Option<usize> {
        self.of(&solidcraft_ui_egui::vr_tools::own_model(command)).or_else(|| icon.and_then(|i| self.of(i)))
    }
}

/// The icons read with `files`, the log saying what was left out and why.
fn read(mut files: Files) -> Option<Loaded> {
    let began = std::time::Instant::now();
    let mut library = match icon_models::load(&mut *files) {
        Ok(library) => library,
        Err(e) => {
            log::info!("VR: the tool arc's 3D icons were not read ({e}): it shows the flat icons");
            return None;
        }
    };
    for (id, why) in library.skipped.iter().take(SKIPS_TOLD) {
        log::info!("VR: the 3D icon `{id}` was left out: {why}");
    }
    if library.skipped.len() > SKIPS_TOLD {
        log::info!("VR: {} more 3D icons were left out", library.skipped.len() - SKIPS_TOLD);
    }
    // The arranged arc's "+", made in code.
    icon_models::add_plus(&mut library);
    // The sketch's tool ring's dots, made in code.
    icon_models::add_dot(&mut library);
    let vertices = library.vertex_bytes();
    let edges = outline_ways(&vertices, &library.icons);
    let loaded = Loaded { vertices, indices: library.index_bytes(), spans: library.icons, ids: library.ids, edges };
    log::info!(
        "VR: {} 3D icons read for {} icon ids in {} ms ({} kB of vertices, {} kB of indices)",
        loaded.spans.len(),
        loaded.ids.len(),
        began.elapsed().as_millis(),
        loaded.vertices.len() / 1024,
        loaded.indices.len() / 1024
    );
    Some(loaded)
}

/// How many left-out icons the log names one by one.
const SKIPS_TOLD: usize = 12;

/// Reads the icons on a thread of their own: reading and parsing them takes far longer than a
/// frame may.
#[derive(Default)]
pub struct Reader {
    job: Option<std::sync::mpsc::Receiver<Option<Loaded>>>,
}

impl Reader {
    /// Start reading the icons with `files`. Where no thread can be started, nothing is read: the
    /// arc keeps its flat icons.
    pub fn start(files: Files) -> Reader {
        let (send, receive) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new().name("sc_vr_icons".into()).spawn(move || {
            let _ = send.send(read(files));
        });
        match spawned {
            Ok(_) => Reader { job: Some(receive) },
            Err(e) => {
                log::info!("VR: the tool arc's 3D icons were not read: {e}");
                Reader::default()
            }
        }
    }

    /// The icons read, once; `None` while they are read, when nothing is, or when none could be.
    pub fn poll(&mut self) -> Option<Loaded> {
        let result = self.job.as_ref()?.try_recv();
        match result {
            Ok(loaded) => {
                self.job = None;
                loaded
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.job = None;
                None
            }
        }
    }

    /// Wait for the icons (tests).
    #[cfg(test)]
    fn wait(&mut self) -> Option<Loaded> {
        self.job.take()?.recv().ok().flatten()
    }
}

/// One icon to draw this frame: which ([`Loaded::of`]), where (columns, metres in the room, the
/// icon of unit size), how opaque its card is (1: not faded; less: a tool that cannot start,
/// greyed toward the card), and how strongly it is highlighted as the one the hand is on (0 to 1:
/// an outline in the accent round its shape, its own colours as they are, as wide as this share of
/// its full width).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    pub icon: usize,
    pub world: Mat4,
    pub opacity: f32,
    pub glow: f32,
    /// How see-through it is drawn (1: solid; less: all of it blended over what is behind, with
    /// the glass, writing no depth).
    pub alpha: f32,
    /// The colour its accent parts are painted in (linear; [`tint_of`]): the tool's own in
    /// SolidCraft's icon set. [`NO_TINT`] (no opacity): the VR accent, as the rest of the
    /// headset's own things.
    pub tint: [f32; 4],
}

/// No colour of its own ([`Draw::tint`]): the accent parts in the VR accent.
pub const NO_TINT: [f32; 4] = [0.0; 4];

/// The tint of the icon `icon` (an icon id): the colour SolidCraft's icon set gives it as its
/// own (`vr_tools::icon_accent`: sketch, surface, mesh, form, relations, construction), else
/// [`NO_TINT`].
pub fn tint_of(icon: &str) -> [f32; 4] {
    match solidcraft_ui_egui::vr_tools::icon_accent(icon) {
        Some(colour) => {
            let l = egui::Rgba::from(colour.to_opaque());
            [l.r(), l.g(), l.b(), 1.0]
        }
        None => NO_TINT,
    }
}

/// The most icons drawn in a frame: a card for every place of the arc (its row, a column above
/// and one below, the arranging's palette past them).
pub const MAX_SHOWN: usize = 80;

/// The colours the icons are painted in (linear, with their opacity): each role's
/// ([`Role::index`]), then the card's body (what a faded icon greys toward).
pub type Colours = [[f32; 4]; 6];

/// How see-through the glass parts are (their opacity face-on).
const GLASS: f32 = 0.35;

/// The icons' colours in theme `t` with the VR `accent`: the neutral roles between the card's body
/// and the theme's icon ink (light the nearest the ink, so it stands out on the card in a light
/// theme and a dark one alike), the accent the accent, the glass a pale neutral.
pub fn colours(t: &solidcraft_theme::Tokens, accent: egui::Color32) -> Colours {
    let body = t.dialog_body.to_opaque();
    let ink = t.icon.to_opaque();
    let tone = |k: f32| {
        let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * k).round().clamp(0.0, 255.0) as u8;
        egui::Color32::from_rgb(mix(body.r(), ink.r()), mix(body.g(), ink.g()), mix(body.b(), ink.b()))
    };
    let linear = |c: egui::Color32, a: f32| {
        let l = egui::Rgba::from(c);
        [l.r(), l.g(), l.b(), a]
    };
    let mut out = [[0.0; 4]; 6];
    out[Role::Light.index()] = linear(tone(0.92), 1.0);
    out[Role::Mid.index()] = linear(tone(0.66), 1.0);
    out[Role::Dark.index()] = linear(tone(0.4), 1.0);
    out[Role::Accent.index()] = linear(accent.to_opaque(), 1.0);
    out[Role::Glass.index()] = linear(tone(0.8), GLASS);
    out[5] = linear(body, 1.0);
    out
}

/// The icons' uniform: the head (`vec4<f32>`), the colours ([`Colours`], six `vec4<f32>`), then
/// for each drawn icon its place (`mat4x4<f32>`), its look (`vec4<f32>`: its opacity, its
/// highlight, how see-through) and its tint (`vec4<f32>`).
const UNIFORM: u64 = 16 + 6 * 16 + MAX_SHOWN as u64 * (64 + 16 + 16);

/// How many bytes of the icons go to the GPU in a frame, until all are there.
const UPLOAD_PER_FRAME: usize = 1 << 20;

const SHADER: &str = r#"
struct V { view_proj: mat4x4<f32> };
@group(0) @binding(0) var<uniform> v: V;

struct Item { world: mat4x4<f32>, look: vec4<f32>, tint: vec4<f32> };
struct Icons {
    // Where the head is; its w, how opaque an icon is where the model hides it.
    head: vec4<f32>,
    // light, mid, dark, accent, glass, then the card's body.
    colours: array<vec4<f32>, 6>,
    items: array<Item, 80>,
};
@group(0) @binding(1) var<uniform> icons: Icons;

struct O {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) at: vec3<f32>,
    @location(2) @interpolate(flat) role: u32,
    @location(3) @interpolate(flat) item: u32,
};

fn placed(at: vec3<f32>, normal: vec3<f32>, role: f32, item: u32) -> O {
    var o: O;
    o.item = min(item, 79u);
    let m = icons.items[o.item].world;
    let world = m * vec4<f32>(at, 1.0);
    o.pos = v.view_proj * world;
    // Turned and scaled the same every way: the normal turns with the place.
    o.normal = (m * vec4<f32>(normal, 0.0)).xyz;
    o.at = world.xyz;
    o.role = u32(clamp(role + 0.5, 0.0, 4.0));
    return o;
}

@vertex
fn vs_icon(@location(0) at: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) role: f32, @builtin(instance_index) item: u32) -> O {
    return placed(at, normal, role, item);
}

// Matte, lit from above the head (a key toward the viewer, a little sky), as the room's light;
// a faded card's icon greyed toward the card; glass more solid where it is seen edge-on.
fn shade(i: O) -> vec4<f32> {
    let n = normalize(i.normal + vec3<f32>(0.0, 1e-6, 0.0));
    let toward = normalize(icons.head.xyz - i.at + vec3<f32>(0.0, 1e-6, 0.0));
    let key = normalize(toward + vec3<f32>(0.0, 0.9, 0.0));
    let light = 0.3 + 0.55 * max(dot(n, key), 0.0) + 0.15 * (0.5 + 0.5 * n.y);
    // The accent parts in the tool's own colour, where it has one.
    let tint = icons.items[i.item].tint;
    var paint = icons.colours[i.role];
    if (i.role == 3u && tint.a > 0.5) {
        paint = vec4<f32>(tint.rgb, paint.a);
    }
    let lit = paint.rgb * light;
    let opacity = clamp(icons.items[i.item].look.x, 0.0, 1.0);
    let grey = vec3<f32>(dot(lit, vec3<f32>(0.2126, 0.7152, 0.0722)));
    let rgb = mix(icons.colours[5].rgb, mix(grey, lit, opacity), 0.35 + 0.65 * opacity);
    let rim = pow(1.0 - abs(dot(n, toward)), 2.0);
    return vec4<f32>(rgb, clamp(paint.a + (1.0 - paint.a) * rim * 0.8, 0.0, 1.0));
}

@fragment
fn fs_icon(i: O) -> @location(0) vec4<f32> {
    return vec4<f32>(shade(i).rgb, 1.0);
}

// The outline of the one the hand is on: the icon's back faces (its front ones culled), each
// corner pushed out on the screen along its outline way (the normals of every corner at its
// place, added up, so hard corners stay closed) by a share of the view's height, so the rim is
// as wide at any size or distance; the share eased in with the highlight. Glass corners fall to
// one point (no outline round see-through parts). Drawn before the icons, writing no depth: the
// icons cover all but the rim round their whole shape.
const OUTLINE: f32 = 0.0026;

@vertex
fn vs_outline(@location(0) at: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) role: f32, @location(3) edge: vec3<f32>, @builtin(instance_index) item: u32) -> O {
    var o: O;
    o.item = min(item, 79u);
    let m = icons.items[o.item].world;
    let world = m * vec4<f32>(at, 1.0);
    let clip = v.view_proj * world;
    let way = (m * vec4<f32>(edge, 0.0)).xyz;
    let ahead = v.view_proj * vec4<f32>(world.xyz + way * (0.01 / max(length(way), 1e-9)), 1.0);
    let w = max(abs(clip.w), 1e-6);
    let across = ahead.xy / max(abs(ahead.w), 1e-6) - clip.xy / w;
    let reach = length(across);
    let push = select(vec2<f32>(0.0), across / max(reach, 1e-9), reach > 1e-7);
    let glow = clamp(icons.items[o.item].look.y, 0.0, 1.0);
    o.pos = vec4<f32>(clip.xy + push * (OUTLINE * glow * clip.w), clip.z, clip.w);
    o.normal = vec3<f32>(0.0, 0.0, 0.0);
    o.at = world.xyz;
    o.role = 3u;
    if (role > 3.5) {
        o.pos = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return o;
}

@fragment
fn fs_outline(i: O) -> @location(0) vec4<f32> {
    return vec4<f32>(icons.colours[3].rgb, 1.0);
}

@fragment
fn fs_icon_glass(i: O) -> @location(0) vec4<f32> {
    let c = shade(i);
    // A see-through icon (its look's z under 1) is drawn whole here, all of it that much fainter.
    let a = c.a * clamp(icons.items[i.item].look.z, 0.0, 1.0);
    return vec4<f32>(c.rgb * a, a);
}

// An icon where the model hides it: all of it faint over the model (its faces turned toward the
// head only: the others are culled).
@fragment
fn fs_icon_through(i: O) -> @location(0) vec4<f32> {
    let c = shade(i);
    let a = c.a * clamp(icons.items[i.item].look.z, 0.0, 1.0) * clamp(icons.head.w, 0.0, 1.0);
    return vec4<f32>(c.rgb * a, a);
}

// An icon's shape alone at the nearest depth there is (no colour is written): the lasers drawn
// over everything after it are not drawn across an icon.
@vertex
fn vs_icon_stamp(@location(0) at: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) role: f32, @builtin(instance_index) item: u32) -> O {
    var o = placed(at, normal, role, item);
    o.pos.z = 0.0;
    return o;
}

@fragment
fn fs_icon_stamp(i: O) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
"#;

/// The icons on the GPU, while they are sent and once they are there.
struct Sent {
    loaded: Arc<Loaded>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// The vertices' outline ways ([`Loaded::edges`]).
    edges: wgpu::Buffer,
    /// How many bytes of each are there.
    done: [usize; 3],
}

impl Sent {
    /// Whether every vertex has its outline way, so outlines can be drawn.
    fn outlines(&self) -> bool {
        self.loaded.edges.len() / 12 == self.loaded.vertices.len() / icon_models::VERTEX_BYTES as usize && !self.loaded.edges.is_empty()
    }
}

/// Draws the tool arc's 3D icons.
pub struct IconGpu {
    solid: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    /// The outline round the one the hand is on (`vs_outline`).
    outline: wgpu::RenderPipeline,
    /// The icons where what was drawn before them is nearer (`fs_icon_through`).
    through: wgpu::RenderPipeline,
    /// The icons' shapes into the depth alone (`vs_icon_stamp`).
    stamp: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    sent: Option<Sent>,
    /// This frame's icons ([`IconGpu::prepare`]): each one's span, its glass first drawn after
    /// every solid part, and how strongly it is highlighted.
    shown: Vec<Span>,
    glows: Vec<f32>,
    /// Each one drawn see-through (its alpha under 1): all of it with the glass.
    see_through: Vec<bool>,
    /// They are drawn where the model hides them too (their opacity there is over nothing).
    hidden_shown: bool,
}

impl IconGpu {
    /// The pipelines for pictures in `format`, the depth buffer `depth` (the one the controllers
    /// and signs share), reading the eye's matrix from `view` (one `mat4x4<f32>`, written for each
    /// eye).
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        depth: impl Fn(bool, wgpu::CompareFunction) -> wgpu::DepthStencilState,
        view: &wgpu::Buffer,
    ) -> IconGpu {
        let module =
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("sc_vr_icons"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let uniform_entry = |binding, size| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sc_vr_icons"),
            entries: &[uniform_entry(0, 64), uniform_entry(1, UNIFORM)],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sc_vr_icons"),
            size: UNIFORM,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sc_vr_icons"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: uniform.as_entire_binding() },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sc_vr_icons"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        const ATTRIBUTES: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32];
        const EDGE: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![3 => Float32x3];
        let vertices =
            wgpu::VertexBufferLayout { array_stride: icon_models::VERTEX_BYTES, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ATTRIBUTES };
        let edges = wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: &EDGE };
        let make = |stages: [&str; 2],
                    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                    blend: Option<wgpu::BlendState>,
                    cull: wgpu::Face,
                    write_mask: wgpu::ColorWrites,
                    depth_stencil: wgpu::DepthStencilState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sc_vr_icons"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(stages[0]), buffers, compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(stages[1]),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask })],
                    compilation_options: Default::default(),
                }),
                // The icons are closed and wound outward (glTF's counter-clockwise): their back
                // faces are never seen, but by the outline, which is only their back faces.
                primitive: wgpu::PrimitiveState { cull_mode: Some(cull), front_face: wgpu::FrontFace::Ccw, ..Default::default() },
                depth_stencil: Some(depth_stencil),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        use wgpu::{ColorWrites, CompareFunction, Face};
        let blended = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let solid = make(["vs_icon", "fs_icon"], &[Some(vertices.clone())], None, Face::Back, ColorWrites::ALL, depth(true, CompareFunction::Less));
        let glass =
            make(["vs_icon", "fs_icon_glass"], &[Some(vertices.clone())], blended, Face::Back, ColorWrites::ALL, depth(false, CompareFunction::LessEqual));
        let through =
            make(["vs_icon", "fs_icon_through"], &[Some(vertices.clone())], blended, Face::Back, ColorWrites::ALL, depth(false, CompareFunction::Greater));
        let stamp =
            make(["vs_icon_stamp", "fs_icon_stamp"], &[Some(vertices.clone())], None, Face::Back, ColorWrites::empty(), depth(true, CompareFunction::Always));
        let outline =
            make(["vs_outline", "fs_outline"], &[Some(vertices), Some(edges)], None, Face::Front, ColorWrites::ALL, depth(false, CompareFunction::Less));
        IconGpu {
            solid,
            glass,
            outline,
            through,
            stamp,
            bind,
            uniform,
            sent: None,
            shown: Vec::new(),
            glows: Vec::new(),
            see_through: Vec::new(),
            hidden_shown: false,
        }
    }

    /// Every icon of the ones being sent is on the GPU: cards may show them.
    pub fn ready(&self) -> bool {
        self.sent.as_ref().is_some_and(|s| s.done == [s.loaded.vertices.len(), s.loaded.indices.len(), s.loaded.edges.len()])
    }

    /// Send the next slice of `loaded` (the icons read) to the GPU, its buffers made the first time
    /// it is seen; a frame sends at most [`UPLOAD_PER_FRAME`] bytes, so no frame waits on it.
    pub fn send(&mut self, rs: &egui_wgpu::RenderState, loaded: &Arc<Loaded>) {
        if self.sent.as_ref().is_none_or(|s| !Arc::ptr_eq(&s.loaded, loaded)) {
            let buffer = |label, len: usize, usage| {
                rs.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    // A buffer of nothing is not allowed; sizes stay multiples of four.
                    size: (len.max(4) as u64).next_multiple_of(4),
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            let vertices = buffer("sc_vr_icon_vertices", loaded.vertices.len(), wgpu::BufferUsages::VERTEX);
            let indices = buffer("sc_vr_icon_indices", loaded.indices.len(), wgpu::BufferUsages::INDEX);
            let edges = buffer("sc_vr_icon_edges", loaded.edges.len(), wgpu::BufferUsages::VERTEX);
            self.sent = Some(Sent { loaded: loaded.clone(), vertices, indices, edges, done: [0; 3] });
        }
        let Some(sent) = self.sent.as_mut() else { return };
        let mut budget = UPLOAD_PER_FRAME;
        let lists = [(&sent.loaded.vertices, &sent.vertices), (&sent.loaded.indices, &sent.indices), (&sent.loaded.edges, &sent.edges)];
        for (k, (bytes, buffer)) in lists.into_iter().enumerate() {
            let Some(done) = sent.done.get_mut(k) else { continue };
            let end = bytes.len().min(*done + budget);
            if end > *done
                && let Some(slice) = bytes.get(*done..end)
            {
                // Both lists are of four-byte numbers, and every slice ends on one.
                rs.queue.write_buffer(buffer, *done as u64, slice);
                budget -= end - *done;
                *done = end;
            }
        }
    }

    /// Get `draws` ready (at most [`MAX_SHOWN`]): their places and looks, the `colours` and where
    /// the `head` is written once for both eyes. Nothing while the icons are not all on the GPU.
    /// `hidden`: how opaque an icon is where the model hides it (0 to 1; 0: not drawn there).
    pub fn prepare(&mut self, queue: &wgpu::Queue, draws: &[Draw], colours: &Colours, head: [f64; 3], hidden: f32) {
        self.shown.clear();
        self.glows.clear();
        self.see_through.clear();
        self.hidden_shown = hidden.is_finite() && hidden > 0.004;
        if !self.ready() || draws.is_empty() {
            return;
        }
        let Some(sent) = &self.sent else { return };
        let mut items = Vec::new();
        for draw in draws.iter().take(MAX_SHOWN) {
            let Some(span) = sent.loaded.spans.get(draw.icon) else { continue };
            self.shown.push(*span);
            self.glows.push(if draw.glow.is_finite() { draw.glow } else { 0.0 });
            self.see_through.push(draw.alpha.is_finite() && draw.alpha < 0.999);
            items.push(*draw);
        }
        queue.write_buffer(&self.uniform, 0, &uniform_bytes(head, hidden, colours, &items));
    }

    /// This frame's icons where what is in `pass`'s depth buffer already is nearer (the model,
    /// drawn before them): all of each faint over it, writing no depth. Before
    /// [`IconGpu::draw_solid`], whose own depth would otherwise count as what hides them.
    pub fn draw_hidden(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.hidden_shown {
            self.draw_whole(pass, &self.through);
        }
    }

    /// This frame's icons' shapes into `pass`'s depth buffer at the nearest depth there is, no
    /// colour: the lasers drawn over everything after it are not drawn across an icon. The last
    /// thing but those in a pass: the depth is no use after it.
    pub fn stamp(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_whole(pass, &self.stamp);
    }

    /// Every part of every icon shown, solid and glass alike, with `pipeline`.
    fn draw_whole(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        let Some(sent) = &self.sent else { return };
        if !self.shown.iter().any(|s| s.solid + s.glass > 0) {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, sent.vertices.slice(..));
        pass.set_index_buffer(sent.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (k, span) in self.shown.iter().enumerate() {
            let n = span.solid + span.glass;
            if n > 0 {
                pass.draw_indexed(span.first_index..span.first_index + n, span.base_vertex as i32, k as u32..k as u32 + 1);
            }
        }
    }

    /// Draw this frame's icons' solid parts ([`IconGpu::prepare`]) into `pass`, in the room as the
    /// controllers are: tested against the depth and writing it, so what is nearer hides them and
    /// they hide what is behind. With the opaque things, before anything see-through. The outline
    /// of each highlighted one goes first, writing no depth, so the icons cover all of it but the
    /// rim round their whole shape.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_outlines(pass);
        self.draw_parts(pass, false);
    }

    /// The outline of every icon shown that is highlighted (its solid parts, see `vs_outline`).
    fn draw_outlines(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(sent) = self.sent.as_ref().filter(|s| s.outlines()) else { return };
        let lit = |k: usize| self.glows.get(k).is_some_and(|g| *g > 0.01);
        if !self.shown.iter().enumerate().any(|(k, s)| lit(k) && s.solid > 0) {
            return;
        }
        pass.set_pipeline(&self.outline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, sent.vertices.slice(..));
        pass.set_vertex_buffer(1, sent.edges.slice(..));
        pass.set_index_buffer(sent.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (k, span) in self.shown.iter().enumerate() {
            if lit(k) && span.solid > 0 {
                pass.draw_indexed(span.first_index..span.first_index + span.solid, span.base_vertex as i32, k as u32..k as u32 + 1);
            }
        }
    }

    /// Draw this frame's icons' glass parts into `pass`, after everything solid and the windows
    /// (they write no depth: what is drawn after them would cover them), tested against the depth.
    pub fn draw_glass(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_parts(pass, true);
    }

    /// The solid parts of every icon shown, or its glass ones.
    fn draw_parts(&self, pass: &mut wgpu::RenderPass<'_>, glass: bool) {
        let Some(sent) = &self.sent else { return };
        // Each one's index range in this pass: its solid parts (none for a see-through one), or
        // its glass (all of it for a see-through one).
        let range = |k: usize, s: &Span| -> (u32, u32) {
            let through = self.see_through.get(k).copied().unwrap_or(false);
            match (glass, through) {
                (false, false) => (s.first_index, s.solid),
                (false, true) => (s.first_index, 0),
                (true, false) => (s.first_index + s.solid, s.glass),
                (true, true) => (s.first_index, s.solid + s.glass),
            }
        };
        if !self.shown.iter().enumerate().any(|(k, s)| range(k, s).1 > 0) {
            return;
        }
        pass.set_pipeline(if glass { &self.glass } else { &self.solid });
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, sent.vertices.slice(..));
        pass.set_index_buffer(sent.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (k, span) in self.shown.iter().enumerate() {
            let (first, n) = range(k, span);
            if n > 0 {
                pass.draw_indexed(first..first + n, span.base_vertex as i32, k as u32..k as u32 + 1);
            }
        }
    }
}

/// The uniform as the shader takes it ([`UNIFORM`]): the head (and with it `hidden`, how opaque an
/// icon is where the model hides it), the colours, then each of `items` (its place, its opacity
/// and its highlight), the rest left as they are.
fn uniform_bytes(head: [f64; 3], hidden: f32, colours: &Colours, items: &[Draw]) -> Vec<u8> {
    let hidden = if hidden.is_finite() { hidden.clamp(0.0, 1.0) } else { 0.0 };
    let mut bytes: Vec<u8> = [head[0] as f32, head[1] as f32, head[2] as f32, hidden].iter().flat_map(|v| v.to_le_bytes()).collect();
    bytes.extend(colours.iter().flatten().flat_map(|v| v.to_le_bytes()));
    for item in items.iter().take(MAX_SHOWN) {
        bytes.extend(item.world.iter().flatten().flat_map(|v| (*v as f32).to_le_bytes()));
        let opacity = if item.opacity.is_finite() { item.opacity.clamp(0.0, 1.0) } else { 1.0 };
        let glow = if item.glow.is_finite() { item.glow.clamp(0.0, 1.0) } else { 0.0 };
        let alpha = if item.alpha.is_finite() { item.alpha.clamp(0.0, 1.0) } else { 1.0 };
        bytes.extend([opacity, glow, alpha, 0.0].iter().flat_map(|v| v.to_le_bytes()));
        let tint = if item.tint.iter().all(|v| v.is_finite()) { item.tint } else { NO_TINT };
        bytes.extend(tint.iter().flat_map(|v| v.to_le_bytes()));
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The uniform is the shader's `Icons`: as big, the head first, the colours after it, each
    /// icon's place and look after them; places past the most drawn are left out, an opacity that
    /// is not a number is opaque, a highlight that is not one none, and one past 1 held to 1.
    #[test]
    fn the_icons_uniform_is_what_the_shader_reads() {
        assert_eq!(super::super::tests::wgsl_struct_size(SHADER, "Icons"), UNIFORM);
        let colours = colours(&solidcraft_theme::Tokens::get(), egui::Color32::from_rgb(255, 0, 0));
        let mut world = solidcraft_vr::model::IDENTITY;
        world[3] = [0.1, 0.2, 0.3, 1.0];
        let mut draws = vec![Draw { icon: 0, world, opacity: f32::NAN, glow: f32::NAN, alpha: 1.0, tint: NO_TINT }; MAX_SHOWN + 3];
        draws[1].glow = 3.0;
        let bytes = uniform_bytes([1.0, 2.0, 3.0], 0.35, &colours, &draws);
        assert_eq!(bytes.len() as u64, UNIFORM);
        let float = |at: usize| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        assert_eq!([float(0), float(4), float(8), float(12)], [1.0, 2.0, 3.0, 0.35], "the head, and how opaque behind the model");
        let accent = 16 + 16 * Role::Accent.index();
        assert_eq!([float(accent), float(accent + 4), float(accent + 12)], [1.0, 0.0, 1.0], "the accent, linear");
        let first = 16 + 6 * 16;
        assert_eq!([float(first + 48), float(first + 52), float(first + 56)], [0.1, 0.2, 0.3], "the place's move");
        assert_eq!(float(first + 64), 1.0, "not a number: opaque");
        assert_eq!((float(first + 68), float(first + 96 + 68)), (0.0, 1.0), "the highlight: none, then held to 1");
        assert_eq!(float(first + 80 + 12), 0.0, "no tint of its own: the accent");
    }

    /// Each vertex's outline way is the sum of the normals of the same icon's vertices at its
    /// place, at length 1: a corner of three faces pushes out along their diagonal, a lone vertex
    /// along its own normal, and two icons with a vertex at the same place keep theirs apart.
    #[test]
    fn outline_ways_keep_a_hard_corner_closed() {
        let vertex = |at: [f32; 3], normal: [f32; 3]| -> Vec<u8> { at.iter().chain(&normal).chain(&[0.0]).flat_map(|v| v.to_le_bytes()).collect() };
        let mut vertices = Vec::new();
        for normal in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            vertices.extend(vertex([0.5, 0.5, 0.5], normal));
        }
        vertices.extend(vertex([-0.5, 0.0, 0.0], [-1.0, 0.0, 0.0]));
        // A second icon with a vertex at the first's corner.
        vertices.extend(vertex([0.5, 0.5, 0.5], [0.0, -1.0, 0.0]));
        let spans = [Span::default(), Span { base_vertex: 4, ..Span::default() }];
        let bytes = outline_ways(&vertices, &spans);
        assert_eq!(bytes.len(), 5 * 12);
        let way = |v: usize| {
            [0, 1, 2]
                .map(|k| f32::from_le_bytes([bytes[v * 12 + 4 * k], bytes[v * 12 + 4 * k + 1], bytes[v * 12 + 4 * k + 2], bytes[v * 12 + 4 * k + 3]]))
        };
        let d = 1.0 / 3.0_f32.sqrt();
        for v in 0..3 {
            assert!(way(v).iter().all(|c| (c - d).abs() < 1e-6), "{v}: {:?}", way(v));
        }
        assert_eq!(way(3), [-1.0, 0.0, 0.0]);
        assert_eq!(way(4), [0.0, -1.0, 0.0], "the other icon's own");
        assert!(outline_ways(&[], &[]).is_empty());
    }

    /// The icons' shader is valid, with its vertex and fragment stages: the icons', the glass's
    /// and the outline's, the icons where the model hides them, and their shapes for the depth.
    #[test]
    fn the_icons_shader_is_valid() {
        let module = wgpu::naga::front::wgsl::parse_str(SHADER).expect("the shader parses");
        let names: Vec<&str> = module.entry_points.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["vs_icon", "fs_icon", "vs_outline", "fs_outline", "fs_icon_glass", "fs_icon_through", "vs_icon_stamp", "fs_icon_stamp"]);
        let flags = wgpu::naga::valid::ValidationFlags::all();
        wgpu::naga::valid::Validator::new(flags, wgpu::naga::valid::Capabilities::empty()).validate(&module).expect("the shader is valid");
    }

    /// The colours: the accent as given, the glass see-through, every other solid; the neutral
    /// roles between the card's body and the icon ink, the light one nearest the ink.
    #[test]
    fn the_icons_neutral_roles_stand_out_on_the_card() {
        let t = solidcraft_theme::Tokens::get();
        let c = colours(&t, egui::Color32::from_rgb(0, 255, 0));
        assert_eq!(c[Role::Accent.index()], [0.0, 1.0, 0.0, 1.0]);
        assert!(c[Role::Glass.index()][3] < 1.0 && c[Role::Light.index()][3] == 1.0);
        let luma = |k: usize| 0.2126 * c[k][0] + 0.7152 * c[k][1] + 0.0722 * c[k][2];
        let body = luma(5);
        let away = |k: usize| (luma(k) - body).abs();
        assert!(away(Role::Light.index()) > away(Role::Mid.index()) && away(Role::Mid.index()) > away(Role::Dark.index()), "{c:?}");
    }

    /// The icons are read beside the frame: told once, the user's set with an icon for Extrude;
    /// files that cannot be read leave the arc with its flat icons.
    #[test]
    fn the_icons_are_read_beside_the_frame() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Icons-3D/sculpted/exports");
        let mut reader = Reader::start(Box::new(move |name: &str| std::fs::read(dir.join(name)).map_err(|e| e.to_string())));
        let loaded = reader.wait().expect("the icons");
        assert!(loaded.of("extrude").is_some() && loaded.spans.len() > 300);
        assert_eq!(loaded.vertices.len() % icon_models::VERTEX_BYTES as usize, 0);
        assert_eq!(loaded.edges.len() / 12, loaded.vertices.len() / icon_models::VERTEX_BYTES as usize, "an outline way a vertex");
        assert!(reader.poll().is_none(), "told once");
        let mut none = Reader::start(Box::new(|_: &str| Err("no such file".to_string())));
        assert!(none.wait().is_none());
    }
}
