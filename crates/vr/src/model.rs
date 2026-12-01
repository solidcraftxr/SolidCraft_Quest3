//! A controller's model as the VR runtime hands it out (a GLB, core glTF), read into what the
//! frame draws: triangle meshes with their colour and picture, on a tree of nodes, some of which
//! the runtime moves each frame (the stick, the trigger, the buttons).
//!
//! The asset comes from the VR software, so it is read with care: counts and sizes are capped,
//! and anything wrong is an error, never a panic.

use solidcraft_xr::view::Pose;

/// The most nodes taken.
const MAX_NODES: usize = 1024;

/// The most vertices in one model.
const MAX_VERTICES: usize = 1_000_000;

/// The most pictures in one model.
const MAX_IMAGES: usize = 16;

/// The largest picture side taken (pixels).
const MAX_IMAGE_SIDE: u32 = 4096;

/// The largest picture side kept (pixels): a controller never takes enough of the view for more,
/// so a larger picture is shrunk to it as it is read (its shape kept), a quarter of the memory
/// on the GPU for one of [`MAX_IMAGE_SIDE`].
pub const KEPT_IMAGE_SIDE: u32 = 2048;

/// The most a picture's decoding may hold at once (bytes): the largest picture at 16 bits a
/// channel.
const MAX_IMAGE_BYTES: u64 = MAX_IMAGE_SIDE as u64 * MAX_IMAGE_SIDE as u64 * 8;

/// The most indices in one model: three for each vertex taken.
const MAX_INDICES: usize = 3 * MAX_VERTICES;

/// The most meshes (one for each primitive drawn) in one model.
const MAX_MESHES: usize = 4096;

/// The deepest a node hangs below the top of its tree: a controller's parts hang a few deep, and
/// placing a node walks up its parents.
const MAX_DEPTH: usize = 64;

/// A 4 × 4 matrix, its columns one after another.
pub type Mat4 = [[f64; 4]; 4];

/// The identity matrix.
pub const IDENTITY: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// One node of the tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub parent: Option<usize>,
    /// Its place within its parent, as the asset gives it.
    pub local: Mat4,
    pub name: String,
}

/// One triangle mesh with one material.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    /// The node it hangs on.
    pub node: usize,
    /// Each vertex: place (3), normal (3), picture coordinates (2).
    pub vertices: Vec<[f32; 8]>,
    pub indices: Vec<u32>,
    /// The base colour (linear, with alpha).
    pub colour: [f32; 4],
    /// The picture its base colour is multiplied by, an index into [`Model::images`].
    pub image: Option<usize>,
    /// The asset gives it a picture this could not read (Meta's are KTX2, `KHR_texture_basisu`):
    /// its colour alone does not show what it looks like (often plain white), and a host may
    /// paint it a colour of its own.
    pub picture_lost: bool,
    /// For each vertex of a skinned mesh, the node of the joint that moves it most (`u16::MAX`:
    /// none); empty for a mesh that is not skinned. A controller drawn as one mesh tells its parts
    /// (buttons, stick, trigger) apart by these.
    pub bones: Vec<u16>,
    /// For a skinned mesh, each joint's frame at bind in the mesh's own space, by the joint's
    /// node: the inverse of its inverse bind matrix. Its origin is where the joint turns (a
    /// trigger's hinge, a stick's pivot) and its axes are the joint's own, as the vertices stand,
    /// whatever the nodes above the joints do. Empty for a mesh that is not skinned, or whose skin
    /// has no inverse bind matrices this can read (its parts then do not move); a joint whose
    /// matrix cannot be inverted is left out.
    pub bind: Vec<(u16, Mat4)>,
}

/// A picture: RGBA, 8 bits a channel, colours as the screen shows them (sRGB).
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

impl Image {
    /// This picture with its longer side at most `side` pixels ([`kept_size`]); as it is when it
    /// fits already, or when its pixels are not as many as its size says.
    pub fn shrunk(&self, side: u32) -> Image {
        let size = kept_size(self.size, side);
        if size == self.size {
            return self.clone();
        }
        let Some(picture) = image::RgbaImage::from_raw(self.size[0], self.size[1], self.rgba.clone()) else { return self.clone() };
        let small = image::imageops::resize(&picture, size[0], size[1], image::imageops::FilterType::Triangle);
        Image { size, rgba: small.into_raw() }
    }
}

/// A controller's model (by default an empty one: nothing to draw).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub nodes: Vec<Node>,
    pub meshes: Vec<Mesh>,
    pub images: Vec<Image>,
    /// For each moving part the runtime names (in its order), the node it moves.
    pub animated: Vec<Option<usize>>,
    /// [`Model::stick`], found once when the model is read (from the nodes' names).
    stick_node: Option<usize>,
    /// [`Model::middle_of`] for each node, worked out once when the model is read (from the
    /// nodes' parents and own places, and the meshes' vertices): a frame asks for them for both
    /// hands, and a model's nodes and vertices do not change while it is drawn. Changing
    /// [`Model::nodes`] or [`Model::meshes`] afterwards does not change them.
    middles: Vec<Option<[f64; 3]>>,
}

/// Read `glb`, `animatable` the names of the parts the runtime moves (its order kept). An asset
/// whose pictures are in a form glTF's core does not have (one that needs `KHR_texture_basisu`)
/// is read without its pictures: its meshes say their picture is lost ([`Mesh::picture_lost`]).
pub fn parse(glb: &[u8], animatable: &[String]) -> Result<Model, String> {
    match parse_as_it_is(glb, animatable) {
        Ok(model) => Ok(model),
        Err(first) => match without_pictures(glb) {
            Some(plain) => parse_as_it_is(&plain, animatable).map(|mut model| {
                for mesh in &mut model.meshes {
                    mesh.picture_lost = true;
                }
                model
            }),
            None => Err(first),
        },
    }
}

/// The chunks of a GLB: its JSON, and its binary chunk where it has one. `None` for anything
/// that is not a whole GLB of version 2 (its header's length the bytes there are, or fewer).
fn glb_chunks(glb: &[u8]) -> Option<(&[u8], Option<&[u8]>)> {
    let length = glb.get(8..12).and_then(|b| <[u8; 4]>::try_from(b).ok()).map(u32::from_le_bytes).and_then(|n| usize::try_from(n).ok())?;
    if !glb.starts_with(b"glTF") || glb.get(4..8) != Some(&2u32.to_le_bytes()[..]) || length < 12 || length > glb.len() {
        return None;
    }
    // Nothing past the header's length is read.
    let glb = glb.get(..length)?;
    let word = |at: usize| glb.get(at..at.checked_add(4)?).and_then(|b| <[u8; 4]>::try_from(b).ok());
    let number = |at: usize| word(at).map(u32::from_le_bytes).and_then(|n| usize::try_from(n).ok());
    let json_length = number(12)?;
    if word(16)? != *b"JSON" {
        return None;
    }
    let json = glb.get(20..20usize.checked_add(json_length)?)?;
    let at = 20 + json_length;
    let bin = match (number(at), word(at + 4)) {
        (Some(length), Some(kind)) if kind == *b"BIN\0" => Some(glb.get(at + 8..(at + 8).checked_add(length)?)?),
        _ => None,
    };
    Some((json, bin))
}

/// `glb` with its pictures taken out: its images, textures and samplers, the materials'
/// references to them (and their extensions, which may name pictures too), and the extensions it
/// says a reader needs. `None` for anything that is not a GLB with JSON.
fn without_pictures(glb: &[u8]) -> Option<Vec<u8>> {
    let (json, bin) = glb_chunks(glb)?;
    let mut value: serde_json::Value = serde_json::from_slice(json).ok()?;
    let top = value.as_object_mut()?;
    for key in ["images", "textures", "samplers", "extensionsRequired"] {
        top.remove(key);
    }
    for material in top.get_mut("materials").and_then(serde_json::Value::as_array_mut).into_iter().flatten() {
        let Some(material) = material.as_object_mut() else { continue };
        for key in ["normalTexture", "occlusionTexture", "emissiveTexture", "extensions"] {
            material.remove(key);
        }
        if let Some(pbr) = material.get_mut("pbrMetallicRoughness").and_then(serde_json::Value::as_object_mut) {
            pbr.remove("baseColorTexture");
            pbr.remove("metallicRoughnessTexture");
        }
    }
    let mut json = serde_json::to_vec(&value).ok()?;
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let bin_part = bin.map_or(0, |b| 8 + b.len().next_multiple_of(4));
    let total = u32::try_from(12 + 8 + json.len() + bin_part).ok()?;
    let mut out = Vec::with_capacity(total as usize);
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(total.to_le_bytes());
    out.extend(u32::try_from(json.len()).ok()?.to_le_bytes());
    out.extend(b"JSON");
    out.extend(json);
    if let Some(bin) = bin {
        let padded = bin.len().next_multiple_of(4);
        out.extend(u32::try_from(padded).ok()?.to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(bin);
        out.resize(out.len() + padded - bin.len(), 0);
    }
    Some(out)
}

/// [`parse`] of `glb` as it is.
fn parse_as_it_is(glb: &[u8], animatable: &[String]) -> Result<Model, String> {
    // The glTF reader takes the header's length less the header's own 12 bytes without checking
    // that it is at least that: a shorter one is refused here first.
    let length = glb.get(8..12).and_then(|b| <[u8; 4]>::try_from(b).ok()).map(u32::from_le_bytes);
    if glb.starts_with(b"glTF") && !length.is_some_and(|l| l >= 12) {
        return Err("the controller model is not glTF: its header is cut short".into());
    }
    let not_gltf = |e: gltf::Error| format!("the controller model is not glTF: {e}");
    let unchecked = gltf::Gltf::from_slice_without_validation(glb).map_err(not_gltf)?;
    let json = unchecked.document.into_json();
    // The glTF checks look up each primitive's POSITION accessor without checking that it is
    // there: a primitive naming one past the accessors is refused before they run.
    let positions = gltf::json::validation::Checked::Valid(gltf::json::mesh::Semantic::Positions);
    let accessors = json.accessors.len();
    if json.meshes.iter().flat_map(|m| &m.primitives).any(|p| p.attributes.get(&positions).is_some_and(|a| a.value() >= accessors)) {
        return Err("the controller model is not glTF: a mesh names a position accessor it does not have".into());
    }
    // The reader looks a skin's inverse bind matrices up the same way: checked here too.
    if json.skins.iter().any(|s| s.inverse_bind_matrices.is_some_and(|a| a.value() >= accessors)) {
        return Err("the controller model is not glTF: a skin names an accessor it does not have".into());
    }
    let document = gltf::Document::from_json(json).map_err(not_gltf)?;
    let blob = unchecked.blob.as_deref();
    let doc = &document;
    if doc.nodes().len() > MAX_NODES {
        return Err(format!("the controller model has {} nodes", doc.nodes().len()));
    }
    let mut nodes: Vec<Node> =
        doc.nodes().map(|n| Node { parent: None, local: to_f64(n.transform().matrix()), name: n.name().unwrap_or_default().to_string() }).collect();
    for n in doc.nodes() {
        for child in n.children() {
            if let Some(c) = nodes.get_mut(child.index()) {
                c.parent = Some(n.index());
            }
        }
    }
    let mut images = Vec::new();
    let mut image_of = std::collections::HashMap::new();
    let mut meshes = Vec::new();
    let mut vertices_seen = 0usize;
    let mut indices_seen = 0usize;
    for n in doc.nodes() {
        let Some(mesh) = n.mesh() else { continue };
        if shows_a_state(n.name().unwrap_or_default()) {
            continue;
        }
        for primitive in mesh.primitives() {
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let Some(at) = primitive.get(&gltf::Semantic::Positions) else { continue };
            // The glTF reader trusts each accessor's numbers and panics on some (no items, a
            // stride shorter than an item, an index of a type it has no case for): checked here
            // before anything is read, and the counts capped before anything is held.
            use gltf::accessor::{DataType as T, Dimensions as D};
            let fits = |a: &gltf::Accessor, shape: fn(T, D) -> bool| shape(a.data_type(), a.dimensions()) && readable(a, blob);
            let vec3 = |t, d| matches!((t, d), (T::F32, D::Vec3));
            let uv = |t, d| matches!((t, d), (T::F32 | T::U8 | T::U16, D::Vec2));
            let index = |t, d| matches!((t, d), (T::U8 | T::U16 | T::U32, D::Scalar));
            let normals_fit = primitive.get(&gltf::Semantic::Normals).is_none_or(|a| fits(&a, vec3));
            let uvs_fit = primitive.get(&gltf::Semantic::TexCoords(0)).is_none_or(|a| fits(&a, uv));
            let indices_fit = primitive.indices().is_none_or(|a| fits(&a, index));
            // A skin is only for telling parts apart: one whose data does not fit is passed over.
            let joints_fit = primitive.get(&gltf::Semantic::Joints(0)).is_some_and(|a| fits(&a, |t, d| matches!((t, d), (T::U8 | T::U16, D::Vec4))));
            let weights_fit =
                primitive.get(&gltf::Semantic::Weights(0)).is_some_and(|a| fits(&a, |t, d| matches!((t, d), (T::F32 | T::U8 | T::U16, D::Vec4))));
            let skin = n.skin().filter(|_| joints_fit && weights_fit);
            if !(fits(&at, vec3) && normals_fit && uvs_fit && indices_fit) {
                return Err("the controller model has a mesh its own data does not hold".into());
            }
            vertices_seen = vertices_seen.saturating_add(at.count());
            if vertices_seen > MAX_VERTICES {
                return Err("the controller model has too many vertices".into());
            }
            indices_seen = indices_seen.saturating_add(primitive.indices().map_or(at.count(), |a| a.count()));
            if indices_seen > MAX_INDICES {
                return Err("the controller model has too many triangles".into());
            }
            if meshes.len() >= MAX_MESHES {
                return Err("the controller model has too many meshes".into());
            }
            let reader = primitive.reader(|buffer| match buffer.source() {
                gltf::buffer::Source::Bin => blob,
                gltf::buffer::Source::Uri(_) => None,
            });
            let Some(positions) = reader.read_positions() else { continue };
            let positions: Vec<[f32; 3]> = positions.collect();
            let normals: Vec<[f32; 3]> = reader.read_normals().map(Iterator::collect).unwrap_or_default();
            let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_default();
            let (bones, bind) = match &skin {
                Some(skin) => {
                    let joints: Vec<[u16; 4]> = reader.read_joints(0).map(|j| j.into_u16().collect()).unwrap_or_default();
                    let weights: Vec<[f32; 4]> = reader.read_weights(0).map(|w| w.into_f32().collect()).unwrap_or_default();
                    let nodes: Vec<usize> = skin.joints().take(MAX_NODES).map(|j| j.index()).collect();
                    (strongest_bones(positions.len(), &joints, &weights, &nodes), bind_frames(skin, &nodes, blob))
                }
                None => (Vec::new(), Vec::new()),
            };
            let indices: Vec<u32> = match reader.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..positions.len() as u32).collect(),
            };
            if indices.iter().any(|&i| i as usize >= positions.len()) || !indices.len().is_multiple_of(3) {
                return Err("the controller model has a mesh that points past its vertices".into());
            }
            let vertices = positions
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let n = normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
                    let t = uvs.get(i).copied().unwrap_or([0.0, 0.0]);
                    [p[0], p[1], p[2], n[0], n[1], n[2], t[0], t[1]]
                })
                .collect();
            let pbr = primitive.material().pbr_metallic_roughness();
            let wants_picture = pbr.base_color_texture().is_some();
            let image = match pbr.base_color_texture().map(|t| t.texture().source()) {
                Some(source) => match image_of.get(&source.index()) {
                    Some(at) => *at,
                    None => {
                        let read = if images.len() < MAX_IMAGES { read_image(&source, blob) } else { None };
                        let at = read.map(|image| {
                            images.push(image);
                            images.len() - 1
                        });
                        image_of.insert(source.index(), at);
                        at
                    }
                },
                None => None,
            };
            meshes.push(Mesh {
                node: n.index(),
                vertices,
                indices,
                colour: pbr.base_color_factor(),
                image,
                picture_lost: wants_picture && image.is_none(),
                bones,
                bind,
            });
        }
    }
    if meshes.is_empty() {
        // Drawn, it would leave the hand empty: a hand with a model of its own has no box.
        return Err("the controller model has nothing to draw".into());
    }
    // A loop of parents (a broken asset) would never end the walk up, and a tree too deep would
    // take the stack with it: refused.
    for node in &nodes {
        let mut at = node.parent;
        let mut steps = 0;
        while let Some(p) = at {
            steps += 1;
            if steps > nodes.len() || steps > MAX_DEPTH {
                return Err("the controller model's nodes form a loop or nest too deep".into());
            }
            at = nodes.get(p).and_then(|n| n.parent);
        }
    }
    let animated = animatable.iter().map(|name| nodes.iter().position(|n| !name.is_empty() && n.name == *name)).collect();
    // Unnamed nodes keep an empty name; a picture that could not be read leaves its meshes plain.
    nodes.shrink_to_fit();
    let stick_node = find_stick(&nodes);
    let middles = middles(&nodes, &meshes);
    Ok(Model { nodes, meshes, images, animated, stick_node, middles })
}

/// For each of `count` vertices, the node of the joint that moves it most: `joints` and `weights`
/// as the mesh gives them (the joints as places in the skin's list `nodes`). A vertex with no
/// weight, or a joint the skin does not list, has none (`u16::MAX`). Empty unless both lists have
/// a row for every vertex.
fn strongest_bones(count: usize, joints: &[[u16; 4]], weights: &[[f32; 4]], nodes: &[usize]) -> Vec<u16> {
    if joints.len() != count || weights.len() != count {
        return Vec::new();
    }
    joints
        .iter()
        .zip(weights)
        .map(|(j, w)| {
            let strongest = (0..4).filter(|&k| w[k].is_finite() && w[k] > 0.0).max_by(|&a, &b| w[a].total_cmp(&w[b]));
            strongest
                .and_then(|k| nodes.get(usize::from(j[k])))
                .and_then(|&node| u16::try_from(node).ok())
                .filter(|&node| node != u16::MAX)
                .unwrap_or(u16::MAX)
        })
        .collect()
}

/// Each joint of `skin` (the joints as nodes, `nodes`) with its frame at bind in the mesh's
/// space: the inverse of its inverse bind matrix, from the asset's own buffer `blob`. Empty when
/// the skin gives no matrices (glTF then means them all the identity: frames at the mesh's
/// origin, which say nothing of where a part turns), or ones this cannot read, or fewer than it
/// has joints; a joint whose matrix is not an invertible move-and-turn is left out.
fn bind_frames(skin: &gltf::Skin, nodes: &[usize], blob: Option<&[u8]>) -> Vec<(u16, Mat4)> {
    use gltf::accessor::{DataType as T, Dimensions as D};
    let Some(accessor) = skin.inverse_bind_matrices() else { return Vec::new() };
    if accessor.data_type() != T::F32 || accessor.dimensions() != D::Mat4 || !readable(&accessor, blob) || accessor.count() < nodes.len() {
        return Vec::new();
    }
    let reader = skin.reader(|buffer| match buffer.source() {
        gltf::buffer::Source::Bin => blob,
        gltf::buffer::Source::Uri(_) => None,
    });
    let Some(matrices) = reader.read_inverse_bind_matrices() else { return Vec::new() };
    nodes
        .iter()
        .zip(matrices)
        .filter_map(|(&node, m)| {
            let node = u16::try_from(node).ok().filter(|&n| n != u16::MAX)?;
            Some((node, inverse(&to_f64(m))?))
        })
        .collect()
}

/// The parts of a controller its look tells apart: the body, and what a finger works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Body,
    /// The lower face button (A, X).
    LowerButton,
    /// The upper face button (B, Y).
    UpperButton,
    /// The system or menu button.
    System,
    Trigger,
    /// The grip button (squeeze).
    Grip,
    /// The stick, or the touchpad standing in for one.
    Stick,
}

impl Part {
    /// Every part, in the order of [`Part::index`].
    pub const ALL: [Part; 7] = [Part::Body, Part::LowerButton, Part::UpperButton, Part::System, Part::Trigger, Part::Grip, Part::Stick];

    /// Its place in [`Part::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The part a node of this name is, by the names runtimes give them (Meta's bones
    /// `b_button_x`, `b_trigger_grip`, `b_thumbstick`; other runtimes' `trigger`, `squeeze`,
    /// `trackpad`); `None` for a name that is none of them.
    pub fn named(name: &str) -> Option<Part> {
        let name = name.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        if has(&["trigger_grip", "squeeze", "grip_button", "handgrip"]) {
            Some(Part::Grip)
        } else if has(&["trigger"]) {
            Some(Part::Trigger)
        } else if has(&["thumbstick", "joystick", "trackpad", "touchpad"]) {
            Some(Part::Stick)
        } else if has(&["button_oculus", "button_menu", "button_home", "button_system", "menu", "system"]) {
            // Before the face buttons: Meta's bones all begin `b_`, so `b_button_oculus` is no B.
            Some(Part::System)
        } else if has(&["button_a", "button_x", "a_button", "x_button"]) {
            Some(Part::LowerButton)
        } else if has(&["button_b", "button_y", "b_button", "y_button"]) {
            Some(Part::UpperButton)
        } else {
            None
        }
    }
}

/// Whether a node of this name shows a state of the controller only its picture tells (Meta's
/// battery level, a quad whose picture the runtime changes): it is left out, as a plain quad
/// would show nothing but a patch on the controller.
fn shows_a_state(name: &str) -> bool {
    name.to_ascii_lowercase().contains("batteryindicator")
}

/// The node of the stick (or the touchpad standing in for one), by the names runtimes give it.
fn find_stick(nodes: &[Node]) -> Option<usize> {
    let named = |words: &[&str]| nodes.iter().position(|n| words.iter().any(|w| n.name.to_ascii_lowercase().contains(w)));
    named(&["thumbstick", "joystick"]).or_else(|| named(&["trackpad", "touchpad"]))
}

/// A box: its least and its greatest corner.
type Bounds = ([f64; 3], [f64; 3]);

/// `bounds` grown to hold `p`; a point that is not one is passed over.
fn grow(bounds: &mut Option<Bounds>, p: [f64; 3]) {
    if !p.iter().all(|v| v.is_finite()) {
        return;
    }
    let (lo, hi) = bounds.get_or_insert((p, p));
    for k in 0..3 {
        lo[k] = lo[k].min(p[k]);
        hi[k] = hi[k].max(p[k]);
    }
}

/// For each node, the middle of the box around the meshes hanging on it or on any node below
/// it, in the node's own place (the asset's own places of the nodes between); `None` where no
/// mesh does. A child's box is carried up to its parent as its eight corners placed there, so
/// a child's middle lands exactly where it is in the parent. The tree has no loops and is
/// shallow (refused in [`parse`] before this runs).
fn middles(nodes: &[Node], meshes: &[Mesh]) -> Vec<Option<[f64; 3]>> {
    let mut boxes: Vec<Option<Bounds>> = vec![None; nodes.len()];
    for mesh in meshes {
        let Some(slot) = boxes.get_mut(mesh.node) else { continue };
        for v in &mesh.vertices {
            grow(slot, [v[0], v[1], v[2]].map(f64::from));
        }
    }
    // The deepest first: each node's box holds everything below it before it is carried up.
    let depth = |mut i: usize| {
        let mut d = 0;
        while let Some(p) = nodes.get(i).and_then(|n| n.parent)
            && d <= MAX_DEPTH
        {
            d += 1;
            i = p;
        }
        d
    };
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(depth(i)));
    for i in order {
        let (Some(Some((lo, hi))), Some(node)) = (boxes.get(i).copied(), nodes.get(i)) else { continue };
        let Some(parent) = node.parent else { continue };
        let m = &node.local;
        for c in 0..8 {
            let corner = [0, 1, 2].map(|k| if c & (1 << k) == 0 { lo[k] } else { hi[k] });
            let placed = [0, 1, 2].map(|k| m[0][k] * corner[0] + m[1][k] * corner[1] + m[2][k] * corner[2] + m[3][k]);
            if let Some(slot) = boxes.get_mut(parent) {
                grow(slot, placed);
            }
        }
    }
    boxes.into_iter().map(|b| b.map(|(lo, hi)| [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5))).collect()
}

/// The picture `source` in the asset's own buffer, when it is one this can read (PNG).
fn read_image(source: &gltf::Image, blob: Option<&[u8]>) -> Option<Image> {
    let gltf::image::Source::View { view, .. } = source.source() else { return None };
    let start = view.offset();
    let bytes = blob?.get(start..start.checked_add(view.length())?)?;
    // Limited before it is decoded: a small file can claim a huge picture.
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_SIDE);
    limits.max_image_height = Some(MAX_IMAGE_SIDE);
    limits.max_alloc = Some(MAX_IMAGE_BYTES);
    reader.limits(limits);
    let picture = reader.decode().ok()?;
    if picture.width() > MAX_IMAGE_SIDE || picture.height() > MAX_IMAGE_SIDE || picture.width() == 0 || picture.height() == 0 {
        return None;
    }
    let [width, height] = kept_size([picture.width(), picture.height()], KEPT_IMAGE_SIDE);
    let picture = if [width, height] == [picture.width(), picture.height()] {
        picture
    } else {
        picture.resize_exact(width, height, image::imageops::FilterType::Triangle)
    };
    let rgba = picture.to_rgba8();
    Some(Image { size: [rgba.width(), rgba.height()], rgba: rgba.into_raw() })
}

/// The size a picture of `size` pixels is kept at with at most `side` pixels a side (one at
/// least): as it is when it fits, else shrunk so its longer side is that, its shape kept and no
/// side below one pixel. Pictures are read at most [`KEPT_IMAGE_SIDE`] a side.
pub fn kept_size(size: [u32; 2], side: u32) -> [u32; 2] {
    let side = side.max(1);
    let longest = size[0].max(size[1]);
    if longest <= side {
        return size;
    }
    let scale = f64::from(side) / f64::from(longest);
    size.map(|s| ((f64::from(s) * scale).round() as u32).clamp(1, side))
}

/// Whether the glTF reader can read all of `accessor` from the asset's own buffer `blob`: at
/// least one item, not sparse (controller models have none), a stride that holds a whole item,
/// every item within its view and the view within the buffer.
fn readable(accessor: &gltf::Accessor, blob: Option<&[u8]>) -> bool {
    let (Some(view), Some(blob), None) = (accessor.view(), blob, accessor.sparse()) else { return false };
    if !matches!(view.buffer().source(), gltf::buffer::Source::Bin) {
        return false;
    }
    let item = accessor.size();
    let stride = view.stride().unwrap_or(item);
    let end = accessor
        .count()
        .checked_sub(1)
        .and_then(|n| n.checked_mul(stride))
        .and_then(|n| n.checked_add(item))
        .and_then(|n| n.checked_add(accessor.offset()));
    let view_end = view.offset().checked_add(view.length());
    item > 0 && stride >= item && end.is_some_and(|end| end <= view.length()) && view_end.is_some_and(|end| end <= blob.len())
}

/// A glTF matrix in double precision.
fn to_f64(m: [[f32; 4]; 4]) -> Mat4 {
    m.map(|column| column.map(f64::from))
}

/// `a` · `b`.
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0; 4]; 4];
    for (c, column) in out.iter_mut().enumerate() {
        for (r, value) in column.iter_mut().enumerate() {
            *value = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    out
}

/// The inverse of `m`, a move-and-turn (its last row 0, 0, 0, 1; it may scale and shear): `None`
/// for one that is not (a projection), that flattens space (its turn's determinant next to
/// nothing) or that holds a number that is not one.
pub fn inverse(m: &Mat4) -> Option<Mat4> {
    if !m.iter().flatten().all(|v| v.is_finite()) || [m[0][3], m[1][3], m[2][3]].iter().any(|v| v.abs() > 1e-9) || (m[3][3] - 1.0).abs() > 1e-9 {
        return None;
    }
    // The turn's rows are its columns' entries: a[r][c] = m[c][r].
    let a = |r: usize, c: usize| m[c][r];
    let cof = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        a(r1, c1) * a(r2, c2) - a(r1, c2) * a(r2, c1)
    };
    let det = a(0, 0) * cof(0, 0) + a(0, 1) * cof(0, 1) + a(0, 2) * cof(0, 2);
    let size = m.iter().take(3).flat_map(|c| c.iter().take(3)).fold(0.0f64, |s, v| s.max(v.abs()));
    if !(det.is_finite() && det.abs() > 1e-12 * size.powi(3).max(f64::MIN_POSITIVE)) {
        return None;
    }
    // The inverse turn: the cofactors transposed over the determinant (inv[r][c] = cof(c, r)).
    let mut out = IDENTITY;
    for (c, column) in out.iter_mut().take(3).enumerate() {
        for (r, value) in column.iter_mut().take(3).enumerate() {
            *value = cof(c, r) / det;
        }
    }
    // The inverse move: the inverse turn applied to the move, negated.
    let t = [m[3][0], m[3][1], m[3][2]];
    let moved = [0, 1, 2].map(|r| -(0..3).map(|k| out[k][r] * t[k]).sum::<f64>());
    out[3] = [moved[0], moved[1], moved[2], 1.0];
    out.iter().flatten().all(|v| v.is_finite()).then_some(out)
}

/// A pose as a matrix (a turn, then a move).
pub fn pose_matrix(pose: &Pose) -> Option<Mat4> {
    let [x, y, z] = pose.axes()?;
    let p = pose.position;
    Some([[x[0], x[1], x[2], 0.0], [y[0], y[1], y[2], 0.0], [z[0], z[1], z[2], 0.0], [p[0], p[1], p[2], 1.0]])
}

impl Model {
    /// Where each node is relative to the model's origin, with the runtime's `states` (each
    /// moving part's pose within its parent, and whether it shows) in place of the asset's own;
    /// `None` for a node not shown (it or a node above it hidden). Without states the asset's own
    /// places stand.
    pub fn places(&self, states: &[(Pose, bool)]) -> Vec<Option<Mat4>> {
        let mut local: Vec<Option<Mat4>> = self.nodes.iter().map(|n| Some(n.local)).collect();
        for (state, node) in states.iter().zip(&self.animated) {
            let (Some(node), (pose, visible)) = (node, state) else { continue };
            if let Some(slot) = local.get_mut(*node) {
                *slot = if *visible { pose_matrix(pose) } else { None };
            }
        }
        let mut out: Vec<Option<Option<Mat4>>> = vec![None; self.nodes.len()];
        for i in 0..self.nodes.len() {
            self.place(i, &local, &mut out, 0);
        }
        out.into_iter().map(Option::flatten).collect()
    }

    /// Node `i`'s place, worked out once (`out`), its parents first.
    fn place(&self, i: usize, local: &[Option<Mat4>], out: &mut [Option<Option<Mat4>>], depth: usize) -> Option<Mat4> {
        if let Some(done) = out.get(i).copied().flatten() {
            return done;
        }
        let own = local.get(i).copied().flatten();
        let parent = self.nodes.get(i).and_then(|n| n.parent);
        let placed = match (own, parent) {
            (None, _) => None,
            (Some(m), None) => Some(m),
            // The tree has no loops and is shallow (refused in `parse`); the cap guards all the same.
            (Some(_), Some(_)) if depth > MAX_DEPTH => None,
            (Some(m), Some(p)) => self.place(p, local, out, depth + 1).map(|pm| mul(&pm, &m)),
        };
        if let Some(slot) = out.get_mut(i) {
            *slot = Some(placed);
        }
        placed
    }

    /// The middle of the meshes hanging on `node` or on any node below it (the middle of their
    /// box), in the node's own place: where a part is, as a runtime often leaves its nodes at the
    /// model's origin and puts the part's place in its vertices, or hangs the part's meshes on a
    /// child of the node it moves. `None` when no mesh hangs there. Worked out when the model was
    /// read.
    pub fn middle_of(&self, node: usize) -> Option<[f64; 3]> {
        self.middles.get(node).copied().flatten()
    }

    /// The node of the stick (or the touchpad standing in for one), by the names runtimes give
    /// it. Found when the model was read.
    pub fn stick(&self) -> Option<usize> {
        self.stick_node
    }

    /// The part node `node` is: the first of it and the nodes above it whose name is a part's
    /// ([`Part::named`]).
    fn part_at(&self, node: usize) -> Option<Part> {
        let mut at = Some(node);
        for _ in 0..=MAX_DEPTH {
            let n = self.nodes.get(at?)?;
            if let Some(part) = Part::named(&n.name) {
                return Some(part);
            }
            at = n.parent;
        }
        None
    }

    /// The part each vertex of `mesh` is: where the mesh is skinned, the part of the joint that
    /// moves it most (Meta's controllers are one mesh on a bone for each button); else the part
    /// of the node it hangs on. The body where neither says.
    pub fn vertex_parts(&self, mesh: &Mesh) -> Vec<Part> {
        if mesh.bones.len() == mesh.vertices.len() {
            let mut known = std::collections::HashMap::new();
            mesh.bones.iter().map(|&bone| *known.entry(bone).or_insert_with(|| self.part_at(usize::from(bone)).unwrap_or(Part::Body))).collect()
        } else {
            vec![self.part_at(mesh.node).unwrap_or(Part::Body); mesh.vertices.len()]
        }
    }

    /// What the model is made of, for the log: its meshes, triangles and pictures, the names of
    /// the nodes with meshes on them, of the joints that move skinned vertices (with how many
    /// each moves most), and of all the nodes (the first few of each).
    pub fn summary(&self) -> String {
        const NAMED: usize = 32;
        let triangles: usize = self.meshes.iter().map(|m| m.indices.len() / 3).sum();
        let lost = self.meshes.iter().filter(|m| m.picture_lost).count();
        let name = |i: usize| self.nodes.get(i).map_or("?", |n| n.name.as_str());
        let few = |mut names: Vec<String>| {
            let more = names.len().saturating_sub(NAMED);
            names.truncate(NAMED);
            if more > 0 {
                names.push(format!("{more} more"));
            }
            names.join(", ")
        };
        let mut meshes_on: Vec<String> = self.meshes.iter().map(|m| name(m.node).to_string()).collect();
        meshes_on.dedup();
        let mut moved: std::collections::BTreeMap<u16, usize> = std::collections::BTreeMap::new();
        for bone in self.meshes.iter().flat_map(|m| &m.bones) {
            *moved.entry(*bone).or_default() += 1;
        }
        let bones = moved.iter().map(|(b, n)| format!("{} {n}", if *b == u16::MAX { "none" } else { name(usize::from(*b)) })).collect();
        // Where the joints turn at bind (the first skinned mesh's), where a skin says.
        let bind: Vec<String> = self.meshes.iter().find(|m| !m.bind.is_empty()).map_or(Vec::new(), |m| {
            // In millimetres (`+ 0.0`: no "-0.0").
            let mm = |v: f64| v * 1e3 + 0.0;
            m.bind.iter().map(|(b, f)| format!("{} ({:.1}, {:.1}, {:.1})", name(usize::from(*b)), mm(f[3][0]), mm(f[3][1]), mm(f[3][2]))).collect()
        });
        let bind = if bind.is_empty() { String::new() } else { format!("; joints at bind (mm) [{}]", few(bind)) };
        format!(
            "{} meshes ({lost} without their picture), {triangles} triangles, {} pictures; meshes on [{}]; skinned vertices by joint [{}]{bind}; nodes [{}]",
            self.meshes.len(),
            self.images.len(),
            few(meshes_on),
            few(bones),
            few(self.nodes.iter().map(|n| n.name.clone()).collect())
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `json` and `bin` as a GLB: the header, then the JSON chunk padded with spaces and the
    /// binary chunk padded with zeros, each to four bytes.
    fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
        let pad = |mut v: Vec<u8>, with: u8| {
            while !v.len().is_multiple_of(4) {
                v.push(with);
            }
            v
        };
        let (json, bin) = (pad(json.as_bytes().to_vec(), b' '), pad(bin.to_vec(), 0));
        let total = 12 + 8 + json.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
        let mut out = b"glTF".to_vec();
        out.extend(2u32.to_le_bytes());
        out.extend((total as u32).to_le_bytes());
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(json);
        if !bin.is_empty() {
            out.extend((bin.len() as u32).to_le_bytes());
            out.extend(b"BIN\0");
            out.extend(bin);
        }
        out
    }

    /// `values` as little-endian bytes.
    fn floats(values: &[f32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    /// A PNG `width` × `height`, all one colour.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(width, height, image::Rgba([255, 128, 0, 255])))
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    /// The buffer of [`controller`]: three positions, normals and picture coordinates, three
    /// `u16` indices (and two bytes to keep four apart), then `picture`. 104 bytes before it.
    fn buffer(indices: [u16; 3], picture: &[u8]) -> Vec<u8> {
        let mut bin = floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, 0.0]);
        bin.extend(floats(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]));
        bin.extend(floats(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0]));
        bin.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
        bin.extend([0, 0]);
        bin.extend(picture);
        bin
    }

    /// The accessors of [`controller`], `positions` and `indices` given (the normals and picture
    /// coordinates as they are).
    fn accessors(positions: &str, indices: &str) -> String {
        format!(
            r#"[{positions},{{"bufferView":1,"componentType":5126,"count":3,"type":"VEC3"}},{{"bufferView":2,"componentType":5126,"count":3,"type":"VEC2"}},{indices}]"#
        )
    }

    /// The position accessor of [`controller`] as it should be.
    const POSITIONS: &str = r#"{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,2,0]}"#;

    /// The index accessor of [`controller`] as it should be.
    const INDICES: &str = r#"{"bufferView":3,"componentType":5123,"count":3,"type":"SCALAR"}"#;

    /// The buffer views of [`controller`] as they should be, the picture `picture` bytes long.
    fn views(picture: usize) -> String {
        format!(
            r#"[{{"buffer":0,"byteOffset":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":36}},{{"buffer":0,"byteOffset":72,"byteLength":24}},{{"buffer":0,"byteOffset":96,"byteLength":6}},{{"buffer":0,"byteOffset":104,"byteLength":{picture}}}]"#
        )
    }

    /// The nodes of [`controller`] as they should be: the body with its triangle, and a stick
    /// hanging on it a centimetre up.
    const NODES: &str = r#"[{"name":"body","mesh":0,"children":[1]},{"name":"Thumbstick","translation":[0,0.01,0]}]"#;

    /// A controller's model: one triangle (positions, normals, picture coordinates, indices)
    /// with a picture, on `nodes`, its views and accessors given.
    fn asset(views: &str, accessors: &str, nodes: &str, bin: &[u8]) -> Vec<u8> {
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],"bufferViews":{views},"accessors":{accessors},"images":[{{"bufferView":4,"mimeType":"image/png"}}],"textures":[{{"source":0}}],"materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[0.5,0.25,1,1],"baseColorTexture":{{"index":0}}}}}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2}},"indices":3,"material":0}}]}}],"nodes":{nodes}}}"#,
            bin.len()
        );
        glb(&json, bin)
    }

    /// The model as it should be, its picture 2 × 1.
    fn controller() -> Vec<u8> {
        let picture = png(2, 1);
        asset(&views(picture.len()), &accessors(POSITIONS, INDICES), NODES, &buffer([0, 1, 2], &picture))
    }

    /// [`controller`] as Meta's runtime hands models out: its picture KTX2, named only through
    /// `KHR_texture_basisu` (no core `source`), which the asset says a reader needs.
    fn basisu_controller() -> Vec<u8> {
        // KTX2's own twelve-byte identifier: no picture format the image reader has.
        let ktx2: &[u8] = &[0xAB, b'K', b'T', b'X', b' ', b'2', b'0', 0xBB, 0x0D, 0x0A, 0x1A, 0x0A];
        let bin = buffer([0, 1, 2], ktx2);
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"extensionsUsed":["KHR_texture_basisu"],"extensionsRequired":["KHR_texture_basisu"],"buffers":[{{"byteLength":{}}}],"bufferViews":{},"accessors":{},"images":[{{"bufferView":4,"mimeType":"image/ktx2"}}],"textures":[{{"extensions":{{"KHR_texture_basisu":{{"source":0}}}}}}],"materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[1,1,1,1],"baseColorTexture":{{"index":0}}}}}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2}},"indices":3,"material":0}}]}}],"nodes":{NODES}}}"#,
            bin.len(),
            views(ktx2.len()),
            accessors(POSITIONS, INDICES)
        );
        glb(&json, &bin)
    }

    /// A model whose pictures only an extension names (Meta's KTX2) is read without them: the
    /// same tree and triangle, its meshes saying their picture is lost so a host paints them.
    #[test]
    fn a_model_with_pictures_in_a_form_it_cannot_read_is_read_in_its_colours() {
        let model = parse(&basisu_controller(), &names()).expect("read without its pictures");
        assert!(model.images.is_empty());
        assert_eq!(model.meshes.len(), 1);
        assert!(model.meshes[0].picture_lost && model.meshes[0].image.is_none());
        assert_eq!(model.meshes[0].indices, [0, 1, 2]);
        assert_eq!(model.stick(), Some(1));
        // A model it reads whole loses nothing.
        let whole = parse(&controller(), &names()).expect("the model");
        assert!(whole.meshes.iter().all(|m| !m.picture_lost));
        assert_eq!(
            whole.summary(),
            "1 meshes (0 without their picture), 1 triangles, 1 pictures; meshes on [body]; skinned vertices by joint []; nodes [body, Thumbstick]"
        );
        // Each vertex goes with its strongest joint, as a node; none without weight or a joint
        // the skin does not list, and nothing when the lists do not cover every vertex.
        let joints = [[0, 1, 0, 0], [1, 0, 0, 0], [5, 0, 0, 0], [0, 0, 0, 0]];
        let weights = [[0.25, 0.75, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0, f32::NAN, 0.0, 0.0]];
        assert_eq!(strongest_bones(4, &joints, &weights, &[7, 9]), [9, 9, u16::MAX, u16::MAX]);
        assert!(strongest_bones(5, &joints, &weights, &[7, 9]).is_empty());
        // Meta's bones and other runtimes' nodes name their parts; the rest is the body.
        let named = |names: &[&str]| names.iter().map(|n| Part::named(n)).collect::<Vec<_>>();
        assert_eq!(
            named(&[
                "b_button_x",
                "b_button_b",
                "b_button_oculus",
                "b_trigger_front",
                "b_trigger_grip",
                "b_thumbstick",
                "left_oculus_controller_world"
            ]),
            [Some(Part::LowerButton), Some(Part::UpperButton), Some(Part::System), Some(Part::Trigger), Some(Part::Grip), Some(Part::Stick), None]
        );
        assert_eq!(
            named(&["Trigger", "squeeze", "trackpad", "menu_button", "body", ""]),
            [Some(Part::Trigger), Some(Part::Grip), Some(Part::Stick), Some(Part::System), None, None]
        );
        assert!(Part::ALL.iter().enumerate().all(|(i, p)| p.index() == i));
        // A skinned mesh's vertices are their bones' parts (the body without one); a mesh that is
        // not skinned is all its node's part.
        let mut model = whole.clone();
        model.nodes[1].name = "b_thumbstick".into();
        let mut mesh = model.meshes[0].clone();
        assert_eq!(model.vertex_parts(&mesh), [Part::Body; 3], "the mesh's node is the body");
        mesh.bones = vec![1, 0, u16::MAX];
        assert_eq!(model.vertex_parts(&mesh), [Part::Stick, Part::Body, Part::Body]);
        mesh.node = 1;
        mesh.bones.clear();
        assert_eq!(model.vertex_parts(&mesh), [Part::Stick; 3], "hung on the stick's node");
        // Meta's battery quad is left out; the controller is not.
        assert!(shows_a_state("left_batteryIndicatorQuad"));
        assert!(!shows_a_state("left_oculus_controller_mesh") && !shows_a_state(""));
        // Anything that is not a GLB is not taken apart.
        assert!(without_pictures(b"not a model").is_none());
        assert!(without_pictures(&basisu_controller()[..30]).is_none());
    }

    /// The moving part names a runtime would give for [`controller`]: the stick, one the model
    /// does not have, and an empty one.
    fn names() -> Vec<String> {
        ["Thumbstick", "trigger", ""].map(String::from).to_vec()
    }

    /// Whether two matrices are the same but for the rounding of `f32`.
    fn close(a: &Mat4, b: &Mat4) -> bool {
        a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| (x - y).abs() < 1e-6)
    }

    /// The model is read whole: its tree, its triangle with each vertex's place, normal and
    /// picture coordinates, its colour and picture, and the runtime's moving parts found by name.
    #[test]
    fn a_controller_model_is_read_with_its_tree_mesh_and_picture() {
        let model = parse(&controller(), &names()).unwrap();
        assert_eq!(model.nodes.len(), 2);
        assert_eq!((model.nodes[0].parent, model.nodes[1].parent), (None, Some(0)));
        assert_eq!(model.nodes[1].name, "Thumbstick");
        assert_eq!(model.meshes.len(), 1);
        let mesh = &model.meshes[0];
        assert_eq!(mesh.node, 0);
        assert_eq!(mesh.indices, [0, 1, 2]);
        assert_eq!(mesh.vertices[1], [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0]);
        assert_eq!(mesh.vertices[2], [0.0, 2.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0]);
        assert_eq!(mesh.colour, [0.5, 0.25, 1.0, 1.0]);
        assert_eq!(mesh.image, Some(0));
        assert_eq!(model.images.len(), 1);
        assert_eq!(model.images[0].size, [2, 1]);
        assert_eq!(model.images[0].rgba, [255, 128, 0, 255, 255, 128, 0, 255]);
        assert_eq!(model.animated, [Some(1), None, None], "found by name; an empty name finds nothing");
        assert_eq!(model.stick(), Some(1), "by its name, whatever its case");
        assert_eq!(model.middle_of(0), Some([0.5, 1.0, 0.0]), "the middle of the triangle's box");
        assert_eq!(model.middle_of(1), None, "no mesh hangs on the stick");
        assert_eq!(model.middle_of(2), None, "no such node");
    }

    /// The model with `nodes` in place of [`NODES`] (the triangle is mesh 0).
    fn with_nodes(nodes: &str) -> Model {
        let picture = png(2, 1);
        parse(&asset(&views(picture.len()), &accessors(POSITIONS, INDICES), nodes, &buffer([0, 1, 2], &picture)), &[]).unwrap()
    }

    /// A stick whose mesh hangs on a child of the stick's node has its middle where the child
    /// puts it, and so has every node above it; a turned child's middle turns with it.
    #[test]
    fn a_parts_middle_counts_the_meshes_of_the_nodes_below_it() {
        let nodes = r#"[{"name":"body","children":[1]},{"name":"Thumbstick","children":[2],"translation":[0,0.01,0]},{"name":"cap","mesh":0,"translation":[0,0,0.5]}]"#;
        let model = with_nodes(nodes);
        assert_eq!(model.stick(), Some(1));
        assert_eq!(model.middle_of(2), Some([0.5, 1.0, 0.0]), "the cap's own");
        assert_eq!(model.middle_of(1), Some([0.5, 1.0, 0.5]), "the stick's, from its cap");
        let body = model.middle_of(0).unwrap();
        assert!((0..3).all(|k| (body[k] - [0.5, 1.01, 0.5][k]).abs() < 1e-6), "{body:?}");
        // The cap turned a quarter about Z: its box's middle (0.5, 1) goes to (-1, 0.5).
        let (s, c) = std::f64::consts::FRAC_PI_4.sin_cos();
        let turned = format!(r#"[{{"name":"Thumbstick","children":[1]}},{{"name":"cap","mesh":0,"rotation":[0,0,{s},{c}]}}]"#);
        let middle = with_nodes(&turned).middle_of(0).unwrap();
        assert!((0..3).all(|k| (middle[k] - [-1.0, 0.5, 0.0][k]).abs() < 1e-6), "{middle:?}");
    }

    /// The stick is found by its name, whatever its case, a touchpad standing in where there is
    /// no stick; a model with neither has none.
    #[test]
    fn the_stick_is_found_by_name_with_a_touchpad_standing_in() {
        let pad = with_nodes(r#"[{"name":"body","mesh":0,"children":[1,2]},{"name":"TrackPad"},{"name":"Joystick_Top"}]"#);
        assert_eq!(pad.stick(), Some(2), "a stick before a pad");
        let only_pad = with_nodes(r#"[{"name":"body","mesh":0,"children":[1]},{"name":"touchpad"}]"#);
        assert_eq!(only_pad.stick(), Some(1));
        assert_eq!(with_nodes(r#"[{"name":"body","mesh":0}]"#).stick(), None);
    }

    /// Without the runtime's states each node stands where the asset puts it, under its parent;
    /// a state moves its part, a hidden part is not drawn and neither is what hangs on it, and a
    /// part whose pose is no pose is not drawn either.
    #[test]
    fn the_runtime_moves_and_hides_the_parts() {
        let model = parse(&controller(), &names()).unwrap();
        let mut up = IDENTITY;
        up[3][1] = 0.01;
        let places = model.places(&[]);
        assert_eq!(places[0], Some(IDENTITY));
        assert!(close(&places[1].unwrap(), &up), "a centimetre up");

        let pushed = Pose { position: [0.0, 0.0, 0.5], orientation: [0.0, 0.0, 0.0, 1.0] };
        let mut back = IDENTITY;
        back[3][2] = 0.5;
        let places = model.places(&[(pushed, true)]);
        assert!(close(&places[1].unwrap(), &back), "the state in place of the asset's own");
        assert_eq!(model.places(&[(pushed, false)]), [Some(IDENTITY), None]);
        let lost = Pose { position: [0.0; 3], orientation: [0.0; 4] };
        assert_eq!(model.places(&[(lost, true)]), [Some(IDENTITY), None]);
        // More states than moving parts: the extra ones change nothing.
        assert_eq!(model.places(&[(pushed, false), (pushed, false), (pushed, false), (pushed, false)]), [Some(IDENTITY), None]);

        // The body hidden: the stick on it goes too.
        let by_body = parse(&controller(), &["body".to_string()]).unwrap();
        assert_eq!(by_body.places(&[(pushed, false)]), [None, None]);
    }

    /// A pose as a matrix turns, then moves; matrices multiply as columns.
    #[test]
    fn poses_and_matrices_compose() {
        let (s, c) = (std::f64::consts::FRAC_PI_4.sin(), std::f64::consts::FRAC_PI_4.cos());
        // A quarter turn about the vertical: X to −Z, Z to X.
        let quarter = Pose { position: [1.0, 2.0, 3.0], orientation: [0.0, s, 0.0, c] };
        let m = pose_matrix(&quarter).unwrap();
        let want = [[0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [1.0, 2.0, 3.0, 1.0]];
        assert!(m.iter().flatten().zip(want.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-12), "{m:?}");
        assert_eq!(mul(&IDENTITY, &m), m);
        assert_eq!(mul(&m, &IDENTITY), m);
        // Moved one along its own X after the turn: one toward −Z in the room.
        let mut along = IDENTITY;
        along[3][0] = 1.0;
        let moved = mul(&m, &along);
        assert!((0..3).all(|k| (moved[3][k] - [1.0, 2.0, 2.0][k]).abs() < 1e-12), "{moved:?}");
        assert_eq!(pose_matrix(&Pose { position: [0.0; 3], orientation: [0.0; 4] }), None);
        assert_eq!(pose_matrix(&Pose { position: [f64::NAN, 0.0, 0.0], orientation: [0.0, 0.0, 0.0, 1.0] }), None);
    }

    /// Bytes that are no model, or a GLB cut anywhere, are refused with an error, never a panic.
    #[test]
    fn what_is_not_a_model_is_refused() {
        assert!(parse(&[], &[]).is_err());
        assert!(parse(b"not a model at all", &[]).is_err());
        assert!(parse(&[0xff; 64], &[]).is_err());
        assert!(parse(b"glTF", &[]).is_err());
        let whole = controller();
        for end in 0..whole.len() {
            assert!(parse(&whole[..end], &names()).is_err(), "cut at {end}");
        }
        // A header whose length is shorter than the header: the glTF reader would take 12 from it.
        for length in [0u32, 4, 11] {
            let mut short = whole.clone();
            short[8..12].copy_from_slice(&length.to_le_bytes());
            assert!(parse(&short, &[]).is_err(), "length {length}");
        }
        let mut long = whole.clone();
        long[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&long, &[]).is_err(), "a header longer than the bytes");
        let mut version = whole;
        version[4..8].copy_from_slice(&7u32.to_le_bytes());
        assert!(parse(&version, &[]).is_err(), "a version this does not read");
    }

    /// A model with nothing to draw is refused: a hand given it would show nothing at all.
    #[test]
    fn a_model_with_no_mesh_is_refused() {
        let picture = png(2, 1);
        let bin = buffer([0, 1, 2], &picture);
        let nodes = r#"[{"name":"body"},{"name":"Thumbstick"}]"#;
        let error = parse(&asset(&views(picture.len()), &accessors(POSITIONS, INDICES), nodes, &bin), &names()).unwrap_err();
        assert!(error.contains("nothing to draw"), "{error}");
        let points = r#"{"asset":{"version":"2.0"},"meshes":[{"primitives":[{"attributes":{},"mode":0}]}],"nodes":[{"mesh":0}]}"#;
        assert!(parse(points.as_bytes(), &[]).is_err(), "points only, no triangles");
    }

    /// Accessors whose numbers the glTF reader would trust and panic on (no items, a stride
    /// shorter than an item, indices of a type it has no case for, sparse data, items past the
    /// end of their view or the view past the buffer) are refused before anything is read.
    #[test]
    fn accessors_the_reader_would_trip_on_are_refused() {
        let picture = png(2, 1);
        let bin = buffer([0, 1, 2], &picture);
        let read = |views: &str, positions: &str, indices: &str| parse(&asset(views, &accessors(positions, indices), NODES, &bin), &[]);
        let good_views = views(picture.len());
        assert!(read(&good_views, POSITIONS, INDICES).is_ok());
        let no_items = POSITIONS.replace(r#""count":3"#, r#""count":0"#);
        assert!(read(&good_views, &no_items, INDICES).is_err(), "no items");
        let narrow = good_views.replacen(r#""byteLength":36}"#, r#""byteLength":36,"byteStride":4}"#, 1);
        assert!(read(&narrow, POSITIONS, INDICES).is_err(), "a stride of 4 bytes for 12-byte items");
        let float_indices = INDICES.replace("5123", "5126");
        assert!(read(&good_views, POSITIONS, &float_indices).is_err(), "indices as floats");
        let signed_indices = INDICES.replace("5123", "5122");
        assert!(read(&good_views, POSITIONS, &signed_indices).is_err(), "indices as signed numbers");
        let flat = POSITIONS.replace("VEC3", "VEC2");
        assert!(read(&good_views, &flat, INDICES).is_err(), "positions with two numbers");
        let sparse = POSITIONS
            .replace(r#""count":3,"#, r#""count":3,"sparse":{"count":1,"indices":{"bufferView":3,"componentType":5123},"values":{"bufferView":0}},"#);
        assert!(read(&good_views, &sparse, INDICES).is_err(), "sparse");
        let past_view = POSITIONS.replace(r#""count":3"#, r#""count":4"#);
        assert!(read(&good_views, &past_view, INDICES).is_err(), "more items than the view holds");
        let offset = POSITIONS.replace(r#""bufferView":0,"#, r#""bufferView":0,"byteOffset":4,"#);
        assert!(read(&good_views, &offset, INDICES).is_err(), "items moved past the view's end");
        let huge = POSITIONS.replace(r#""count":3"#, r#""count":18446744073709551615"#);
        assert!(read(&good_views, &huge, INDICES).is_err(), "a count that overflows any size");
        let past_buffer = good_views.replacen(r#""byteOffset":0,"byteLength":36"#, r#""byteOffset":100000,"byteLength":36"#, 1);
        assert!(read(&past_buffer, POSITIONS, INDICES).is_err(), "a view past the buffer");
        let wrapping = good_views.replacen(r#""byteOffset":0,"byteLength":36"#, r#""byteOffset":18446744073709551615,"byteLength":36"#, 1);
        assert!(read(&wrapping, POSITIONS, INDICES).is_err(), "a view whose end overflows");
        let no_view = POSITIONS.replace(r#""bufferView":0,"#, "");
        assert!(read(&good_views, &no_view, INDICES).is_err(), "positions with no data");
        // A primitive naming a position accessor past the accessors: the glTF checks would index
        // past them.
        let named = |at: &str| {
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},"accessors":[],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":{at}}}}}]}}],"nodes":[{{"mesh":0}}]}}"#
            );
            parse(json.as_bytes(), &[])
        };
        assert!(named("0").is_err());
        assert!(named("4294967295").is_err());
        let mut past = asset(&good_views, &accessors(POSITIONS, INDICES), NODES, &bin);
        let at = past.windows(12).position(|w| w == br#""POSITION":0"#).unwrap();
        past[at + 11] = b'4';
        assert!(parse(&past, &[]).is_err(), "POSITION 4 of four accessors");
    }

    /// Indices past the vertices, or not three to a triangle, are refused.
    #[test]
    fn triangles_that_point_past_their_vertices_are_refused() {
        let picture = png(2, 1);
        let at = |indices: [u16; 3], accessor: &str| {
            parse(&asset(&views(picture.len()), &accessors(POSITIONS, accessor), NODES, &buffer(indices, &picture)), &[])
        };
        assert!(at([0, 1, 2], INDICES).is_ok());
        assert!(at([0, 1, 3], INDICES).is_err(), "index 3 of three vertices");
        assert!(at([0, 1, u16::MAX], INDICES).is_err());
        assert!(at([0, 1, 2], &INDICES.replace(r#""count":3"#, r#""count":2"#)).is_err(), "two indices: no triangle");
    }

    /// A tree whose parents form a loop, or nest deeper than [`MAX_DEPTH`], is refused; one just
    /// shallow enough is read and placed all the way down.
    #[test]
    fn trees_that_loop_or_nest_too_deep_are_refused() {
        let picture = png(2, 1);
        let bin = buffer([0, 1, 2], &picture);
        let read = |nodes: &str| parse(&asset(&views(picture.len()), &accessors(POSITIONS, INDICES), nodes, &bin), &[]);
        assert!(read(r#"[{"mesh":0,"children":[0]}]"#).is_err(), "its own child");
        assert!(read(r#"[{"mesh":0,"children":[1]},{"children":[0]}]"#).is_err(), "each the other's child");
        // A chain of `count` nodes, each a centimetre along Z from its parent.
        let chain = |count: usize| {
            let nodes: Vec<String> = (0..count)
                .map(|i| {
                    let mesh = if i == 0 { r#""mesh":0,"# } else { "" };
                    let children = if i + 1 < count { format!(r#","children":[{}]"#, i + 1) } else { String::new() };
                    format!(r#"{{{mesh}"translation":[0,0,0.01]{children}}}"#)
                })
                .collect();
            format!("[{}]", nodes.join(","))
        };
        // The last of MAX_DEPTH + 1 nodes hangs MAX_DEPTH below the top: taken.
        let deepest = read(&chain(MAX_DEPTH + 1)).unwrap();
        let last = deepest.places(&[])[MAX_DEPTH].unwrap();
        assert!((last[3][2] - 0.01 * (MAX_DEPTH + 1) as f64).abs() < 1e-5, "{}", last[3][2]);
        assert!(read(&chain(MAX_DEPTH + 2)).is_err(), "one deeper");
        assert!(read(&chain(MAX_NODES)).is_err());
    }

    /// More nodes, vertices, triangles or meshes than a controller has are refused before they
    /// are held, however few bytes claim them.
    #[test]
    fn models_past_the_caps_are_refused() {
        let empty_nodes = |count: usize| format!(r#"[{{"mesh":0}}{}]"#, ",{}".repeat(count - 1));
        let picture = png(2, 1);
        let bin = buffer([0, 1, 2], &picture);
        let read = |nodes: &str| parse(&asset(&views(picture.len()), &accessors(POSITIONS, INDICES), nodes, &bin), &[]);
        assert!(read(&empty_nodes(MAX_NODES)).is_ok());
        let error = read(&empty_nodes(MAX_NODES + 1)).unwrap_err();
        assert!(error.contains("1025 nodes"), "{error}");

        // `count` nodes sharing one mesh of `vertices` vertices (zeros) and no indices.
        let shared = |vertices: usize, count: usize| {
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{bytes}}}],"bufferViews":[{{"buffer":0,"byteLength":{bytes}}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":{vertices},"type":"VEC3","min":[0,0,0],"max":[0,0,0]}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],"nodes":[{nodes}]}}"#,
                bytes = vertices * 12,
                nodes = vec![r#"{"mesh":0}"#; count].join(",")
            );
            parse(&glb(&json, &vec![0; vertices * 12]), &[])
        };
        // 333 × 3003 = 999 999 vertices: taken; 334 × 3003 is past a million.
        assert_eq!(shared(3003, 333).unwrap().meshes.len(), 333);
        let error = shared(3003, 334).unwrap_err();
        assert!(error.contains("vertices"), "{error}");

        // Three vertices, `count` nodes sharing one mesh of `indices` indices (all 0).
        let indexed = |indices: usize, count: usize| {
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{bytes}}}],"bufferViews":[{{"buffer":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":{index_bytes}}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}},{{"bufferView":1,"componentType":5123,"count":{indices},"type":"SCALAR"}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"nodes":[{nodes}]}}"#,
                bytes = 36 + indices * 2,
                index_bytes = indices * 2,
                nodes = vec![r#"{"mesh":0}"#; count].join(",")
            );
            parse(&glb(&json, &vec![0; 36 + indices * 2]), &[])
        };
        // 100 × 30 000 = three million indices: taken; one more node is past the cap.
        assert!(indexed(30_000, 100).is_ok());
        let error = indexed(30_000, 101).unwrap_err();
        assert!(error.contains("triangles"), "{error}");

        // One node, one mesh of `count` triangles, each its own primitive.
        let primitives = |count: usize| {
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":36}}],"bufferViews":[{{"buffer":0,"byteLength":36}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}}],"meshes":[{{"primitives":[{p}]}}],"nodes":[{{"mesh":0}}]}}"#,
                p = vec![r#"{"attributes":{"POSITION":0}}"#; count].join(",")
            );
            parse(&glb(&json, &[0; 36]), &[])
        };
        assert_eq!(primitives(MAX_MESHES).unwrap().meshes.len(), MAX_MESHES);
        let error = primitives(MAX_MESHES + 1).unwrap_err();
        assert!(error.contains("meshes"), "{error}");
    }

    /// A picture is kept as it is up to [`KEPT_IMAGE_SIDE`] a side, and larger ones shrunk to it
    /// in their own shape, never to nothing.
    #[test]
    fn large_pictures_are_kept_smaller_in_their_shape() {
        let kept = |size| kept_size(size, KEPT_IMAGE_SIDE);
        assert_eq!(kept([KEPT_IMAGE_SIDE, 10]), [KEPT_IMAGE_SIDE, 10]);
        assert_eq!(kept([16, 16]), [16, 16]);
        assert_eq!(kept([4096, 4096]), [2048, 2048]);
        assert_eq!(kept([4096, 1024]), [2048, 512]);
        assert_eq!(kept([1024, 4096]), [512, 2048]);
        assert_eq!(kept([3000, 7]), [2048, 5]);
        assert_eq!(kept([4096, 1]), [2048, 1], "no side below one pixel");
        assert_eq!(kept([u32::MAX, 1]), [2048, 1]);
        assert_eq!(kept_size([2048, 2048], 1024), [1024, 1024]);
        assert_eq!(kept_size([5, 3], 0), [1, 1], "a side of nothing is one pixel");
    }

    /// A picture shrunk keeps its colours and its shape; one that fits, or whose pixels do not
    /// match its size, is kept as it is.
    #[test]
    fn a_picture_shrunk_keeps_its_colours() {
        let orange = Image { size: [8, 4], rgba: [255, 128, 0, 255].repeat(32) };
        let small = orange.shrunk(2);
        assert_eq!(small.size, [2, 1]);
        assert_eq!(small.rgba, [255, 128, 0, 255].repeat(2));
        assert_eq!(orange.shrunk(8), orange, "fits already");
        let short = Image { size: [8, 4], rgba: vec![0; 3] };
        assert_eq!(short.shrunk(2), short, "its pixels are not what its size says");
    }

    /// A picture wider than [`MAX_IMAGE_SIDE`], one that only claims to be huge, or one that is
    /// no picture is left out and its mesh drawn plain; the model itself is still read.
    #[test]
    fn pictures_too_big_or_broken_leave_the_mesh_plain() {
        let model_with =
            |picture: &[u8]| parse(&asset(&views(picture.len()), &accessors(POSITIONS, INDICES), NODES, &buffer([0, 1, 2], picture)), &[]).unwrap();
        let wide = model_with(&png(MAX_IMAGE_SIDE + 1, 1));
        assert_eq!((wide.meshes[0].image, wide.images.len()), (None, 0));
        let widest = model_with(&png(MAX_IMAGE_SIDE, 1));
        assert_eq!(widest.images[0].size, [KEPT_IMAGE_SIDE, 1], "taken, and shrunk");
        assert_eq!(&widest.images[0].rgba[..4], [255, 128, 0, 255], "in its own colours");
        let broken = model_with(b"\x89PNG\r\n\x1a\n not really");
        assert_eq!((broken.meshes[0].image, broken.images.len()), (None, 0));
        // A real PNG whose header claims 100 000 × 100 000 pixels.
        let mut claims = png(1, 1);
        claims[16..20].copy_from_slice(&100_000u32.to_be_bytes());
        claims[20..24].copy_from_slice(&100_000u32.to_be_bytes());
        assert_eq!(model_with(&claims).meshes[0].image, None);
    }

    /// Every digit of the asset's JSON changed to every other digit (counts, offsets, lengths,
    /// strides, indices, component types and sizes all go wrong in turn) and every byte of its
    /// binary chunk flipped: each is read or refused, never a panic.
    #[test]
    fn a_model_with_any_number_changed_never_panics() {
        let whole = controller();
        let json_end = 20 + u32::from_le_bytes([whole[12], whole[13], whole[14], whole[15]]) as usize;
        let mut tried = 0;
        for at in 20..json_end {
            if !whole[at].is_ascii_digit() {
                continue;
            }
            for digit in b'0'..=b'9' {
                let mut changed = whole.clone();
                changed[at] = digit;
                let _ = parse(&changed, &names());
                tried += 1;
            }
        }
        assert!(tried > 500, "{tried}");
        for at in json_end..whole.len() {
            let mut changed = whole.clone();
            changed[at] ^= 0xa5;
            let _ = parse(&changed, &names());
        }
    }

    /// The trigger's frame at bind in the mesh's space for [`skinned`]: turned 30° about Z and
    /// 20° about X, and standing off the mesh's origin.
    fn trigger_frame() -> Mat4 {
        let (sz, cz) = 30f64.to_radians().sin_cos();
        let (sx, cx) = 20f64.to_radians().sin_cos();
        let about_z: Mat4 = [[cz, sz, 0.0, 0.0], [-sz, cz, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let about_x: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, cx, sx, 0.0], [0.0, -sx, cx, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let mut m = mul(&about_z, &about_x);
        m[3] = [0.01, -0.02, -0.05, 1.0];
        m
    }

    /// A model as Meta's are made: one mesh skinned to a trigger bone and the body's, the bones
    /// hanging on a root turned a quarter about X (so their nodes' own places are not where they
    /// stand at bind in the mesh's space), the inverse bind matrices `ibm` (a 4 × 4 each, the
    /// trigger's first; `None`: the skin gives none).
    fn skinned(ibm: Option<&[Mat4]>) -> Vec<u8> {
        let mut bin = floats(&[0.0, 0.0, 0.0, 0.01, 0.0, 0.0, 0.0, 0.02, 0.0]);
        bin.extend([0u8, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        bin.extend(floats(&[1.0, 0.0, 0.0, 0.0, 0.75, 0.25, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]));
        bin.extend([0u16, 1, 2].iter().flat_map(|i| i.to_le_bytes()));
        bin.extend([0, 0]);
        let matrices = ibm.unwrap_or(&[]);
        bin.extend(matrices.iter().flat_map(|m| floats(&m.iter().flatten().map(|v| *v as f32).collect::<Vec<_>>())));
        let n = matrices.len();
        let ibm_view = if n == 0 { String::new() } else { format!(r#",{{"buffer":0,"byteOffset":104,"byteLength":{}}}"#, 64 * n) };
        let ibm_accessor = if n == 0 { String::new() } else { format!(r#",{{"bufferView":4,"componentType":5126,"count":{n},"type":"MAT4"}}"#) };
        let skin = if matrices.is_empty() { r#"{"joints":[2,3]}"#.to_string() } else { r#"{"joints":[2,3],"inverseBindMatrices":4}"#.to_string() };
        let (s, c) = std::f64::consts::FRAC_PI_4.sin_cos();
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":12}},{{"buffer":0,"byteOffset":48,"byteLength":48}},{{"buffer":0,"byteOffset":96,"byteLength":6}}{ibm_view}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0.01,0.02,0]}},{{"bufferView":1,"componentType":5121,"count":3,"type":"VEC4"}},{{"bufferView":2,"componentType":5126,"count":3,"type":"VEC4"}},{{"bufferView":3,"componentType":5123,"count":3,"type":"SCALAR"}}{ibm_accessor}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2}},"indices":3}}]}}],"skins":[{skin}],"nodes":[{{"name":"root","rotation":[{s},0,0,{c}],"scale":[0.5,0.5,0.5],"children":[1,2,3]}},{{"name":"r_controller_mesh","mesh":0,"skin":0}},{{"name":"b_trigger_front","translation":[0,0.02,-0.03]}},{{"name":"r_oculus_controller_world"}}]}}"#,
            bin.len()
        );
        glb(&json, &bin)
    }

    /// A skinned mesh keeps each joint's frame at bind in the mesh's space, the inverse of its
    /// inverse bind matrix (a frame turned and off the mesh's origin comes back as it was), not
    /// where the joint's node stands under its parents. A skin without matrices, with fewer than
    /// it has joints, or with one that flattens space keeps none for those joints, and the model
    /// is still read.
    #[test]
    fn a_skinned_mesh_keeps_its_joints_frames_at_bind() {
        let frame = trigger_frame();
        let ibm = [inverse(&frame).expect("a frame inverts"), IDENTITY];
        let model = parse(&skinned(Some(&ibm)), &[]).expect("the skinned model");
        let mesh = &model.meshes[0];
        assert_eq!(mesh.bones, [2, 2, 3], "the trigger's two vertices and the body's");
        assert_eq!(mesh.bind.len(), 2);
        assert_eq!((mesh.bind[0].0, mesh.bind[1].0), (2, 3));
        assert!(close(&mesh.bind[0].1, &frame), "{:?}", mesh.bind[0].1);
        assert!(close(&mesh.bind[1].1, &IDENTITY));
        // The node's own place under the turned root is elsewhere: what the hinge was taken from.
        let node = model.places(&[])[2].expect("the trigger's node");
        assert!((0..3).map(|k| (node[3][k] - frame[3][k]).abs()).fold(0.0, f64::max) > 0.01, "{node:?}");
        assert!(model.summary().contains("joints at bind (mm) [b_trigger_front (10.0, -20.0, -50.0), r_oculus_controller_world (0.0, 0.0, 0.0)]"));
        // No matrices: no frames (glTF's identity would put every hinge at the origin).
        let bare = parse(&skinned(None), &[]).expect("read without matrices");
        assert_eq!(bare.meshes[0].bones, [2, 2, 3]);
        assert!(bare.meshes[0].bind.is_empty());
        // Fewer matrices than joints: none taken.
        assert!(parse(&skinned(Some(&ibm[..1])), &[]).expect("read").meshes[0].bind.is_empty());
        // A matrix that flattens space leaves its joint out; the other stays.
        let mut flat = IDENTITY;
        flat[1][1] = 0.0;
        let one = parse(&skinned(Some(&[flat, IDENTITY])), &[]).expect("read");
        assert_eq!(one.meshes[0].bind.iter().map(|(b, _)| *b).collect::<Vec<_>>(), [3]);
    }

    /// A move-and-turn's inverse undoes it (scaled and sheared too); one that flattens space, is a
    /// projection or holds a number that is not one has none.
    #[test]
    fn a_move_and_turn_inverts() {
        let mut m = trigger_frame();
        m[0][1] += 0.3;
        m[2] = m[2].map(|v| v * 2.5);
        let back = mul(&m, &inverse(&m).expect("invertible"));
        assert!(close(&back, &IDENTITY), "{back:?}");
        assert!(close(&mul(&inverse(&m).unwrap(), &m), &IDENTITY));
        let mut flat = m;
        flat[2] = [0.0; 4];
        assert_eq!(inverse(&flat), None);
        let mut projection = m;
        projection[0][3] = 0.5;
        assert_eq!(inverse(&projection), None);
        let mut wild = m;
        wild[3][1] = f64::NAN;
        assert_eq!(inverse(&wild), None);
        let tiny = IDENTITY.map(|c| c.map(|v| v * 1e-3));
        let mut tiny = tiny;
        tiny[3][3] = 1.0;
        assert!(inverse(&tiny).is_some(), "a small frame (millimetres) still inverts");
    }

    /// A skinned model with any digit of its JSON changed, or any byte of its binary chunk
    /// flipped (the joints, the weights, the inverse bind matrices), is read or refused, never a
    /// panic.
    #[test]
    fn a_skinned_model_with_any_number_changed_never_panics() {
        let whole = skinned(Some(&[inverse(&trigger_frame()).unwrap(), IDENTITY]));
        let json_end = 20 + u32::from_le_bytes([whole[12], whole[13], whole[14], whole[15]]) as usize;
        for at in 20..json_end {
            if !whole[at].is_ascii_digit() {
                continue;
            }
            for digit in b'0'..=b'9' {
                let mut changed = whole.clone();
                changed[at] = digit;
                let _ = parse(&changed, &[]);
            }
        }
        for at in json_end..whole.len() {
            let mut changed = whole.clone();
            changed[at] ^= 0xa5;
            let _ = parse(&changed, &[]);
        }
    }
}
