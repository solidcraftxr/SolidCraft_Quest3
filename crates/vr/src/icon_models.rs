//! The tool arc's 3D icons (`assets/Icons-3D/sculpted`): the manifest (`icons.json`, an icon's
//! id to its colour parts, one GLB each), each icon's parts read into one mesh of unit size, each
//! vertex knowing its part's colour role, and every icon packed into one vertex list and one index
//! list the GPU takes as they are. Where an icon's model stands on the tool arc, and how it turns.
//!
//! The files come from the app's package, but are read as hostile: names, sizes and counts are
//! capped, and an icon whose manifest entry or parts are wrong is left out (it keeps its flat
//! icon), never a panic.

use std::collections::HashMap;

use crate::model::{self, Mat4};

/// The manifest's name among the files.
pub const MANIFEST: &str = "icons.json";

/// The largest manifest read (bytes).
pub const MAX_MANIFEST_BYTES: usize = 1 << 20;

/// The largest part read (bytes): the largest of the user's is about 80 kB.
pub const MAX_PART_BYTES: usize = 4 << 20;

/// The most bytes read for every part together: the user's are about 14 MB.
pub const MAX_TOTAL_BYTES: usize = 64 << 20;

/// The most ids the manifest may hold (the user's has 570).
pub const MAX_IDS: usize = 4096;

/// The most parts one icon may have (the user's have one to four).
pub const MAX_PARTS: usize = 8;

/// The most triangles one icon may have (the user's have at most 1,492).
pub const MAX_TRIANGLES: usize = 8192;

/// The longest file name taken.
const MAX_NAME: usize = 128;

/// A part's colour role, from its file name's last word (`*_light.glb`): the app paints each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Light,
    Mid,
    Dark,
    /// The accent (the setting's colour).
    Accent,
    /// See-through, drawn after the solid parts.
    Glass,
}

impl Role {
    pub const ALL: [Role; 5] = [Role::Light, Role::Mid, Role::Dark, Role::Accent, Role::Glass];

    /// Its place in [`Role::ALL`] (and in the shader's colours).
    pub fn index(self) -> usize {
        match self {
            Role::Light => 0,
            Role::Mid => 1,
            Role::Dark => 2,
            Role::Accent => 3,
            Role::Glass => 4,
        }
    }

    /// The role a part file's name gives (`name_light.glb`); `None` for another last word.
    pub fn of_file(name: &str) -> Option<Role> {
        let stem = name.strip_suffix(".glb")?;
        let word = stem.rsplit('_').next()?;
        match word {
            "light" => Some(Role::Light),
            "mid" => Some(Role::Mid),
            "dark" => Some(Role::Dark),
            "accent" => Some(Role::Accent),
            "glass" => Some(Role::Glass),
            _ => None,
        }
    }
}

/// Whether `name` is a part file to read: a plain `.glb` name in the folder (letters, digits,
/// `_`, `-`, `.`; no way out of it), not too long.
pub fn safe_part_name(name: &str) -> bool {
    name.len() <= MAX_NAME
        && name.ends_with(".glb")
        && !name.starts_with('.')
        && !name.contains("..")
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// The manifest's ids, each with its parts' file names, in the manifest's order (an id once):
/// what is not a map of ids to lists of names is refused; an entry that is not a list of safe
/// part names ([`safe_part_name`], one to [`MAX_PARTS`]) is left out, with why.
pub fn manifest(json: &[u8]) -> Result<(Vec<(String, Vec<String>)>, Vec<(String, String)>), String> {
    if json.len() > MAX_MANIFEST_BYTES {
        return Err(format!("{MANIFEST} is {} bytes, more than {MAX_MANIFEST_BYTES}", json.len()));
    }
    let value: serde_json::Value = serde_json::from_slice(json).map_err(|e| format!("{MANIFEST} is not JSON: {e}"))?;
    let serde_json::Value::Object(map) = value else { return Err(format!("{MANIFEST} is not a map of icons")) };
    let mut out = Vec::new();
    let mut skipped = Vec::new();
    for (id, parts) in map.into_iter().take(MAX_IDS) {
        if id.is_empty() || id.len() > MAX_NAME {
            skipped.push((id.chars().take(MAX_NAME).collect(), "an id of no length or too long".into()));
            continue;
        }
        let names: Option<Vec<String>> =
            parts.as_array().and_then(|list| list.iter().map(|n| n.as_str().map(str::to_string)).collect::<Option<Vec<_>>>());
        match names {
            Some(names) if (1..=MAX_PARTS).contains(&names.len()) && names.iter().all(|n| safe_part_name(n)) => out.push((id, names)),
            _ => skipped.push((id, "its parts are not a short list of .glb names".into())),
        }
    }
    Ok((out, skipped))
}

/// One icon in [`Library`]'s lists: its first vertex, its first index, and how many indices its
/// solid parts have, then its see-through ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub base_vertex: u32,
    pub first_index: u32,
    pub solid: u32,
    pub glass: u32,
}

/// A vertex as the GPU takes it: its place (the icon's longest side 1, its middle at the origin;
/// x right, y up, z toward the viewer), its normal, and its role's index ([`Role::index`]).
pub type Vertex = [f32; 7];

/// The bytes of one [`Vertex`].
pub const VERTEX_BYTES: u64 = 28;

/// One icon read: its vertices, and its indices (into them), the solid parts' first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Icon {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub solid: usize,
}

/// One icon from its `parts` (each its role and its GLB): every part read (a part that is not a
/// model is refused), placed by its nodes, and the whole moved and scaled so that its middle is at
/// the origin and its longest side 1 (the parts keep their shared middle). A part's pictures, where
/// it has any, are not used: each is painted in its role's colour. Refused with too many
/// triangles ([`MAX_TRIANGLES`]), nothing to draw, or a place that is not a number.
pub fn icon(parts: &[(Role, &[u8])]) -> Result<Icon, String> {
    let mut placed: Vec<(Role, Vec<[f32; 6]>, Vec<u32>)> = Vec::new();
    let mut triangles = 0usize;
    for (role, glb) in parts {
        let read = model::parse(glb, &[]).map_err(|e| e.replace("the controller model", "the part"))?;
        let places = read.places(&[]);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for mesh in &read.meshes {
            triangles = triangles.saturating_add(mesh.indices.len() / 3);
            if triangles > MAX_TRIANGLES {
                return Err(format!("more than {MAX_TRIANGLES} triangles"));
            }
            let Some(Some(m)) = places.get(mesh.node) else { continue };
            let base = vertices.len() as u32;
            for v in &mesh.vertices {
                let p = [v[0], v[1], v[2]].map(f64::from);
                let n = [v[3], v[4], v[5]].map(f64::from);
                let at = [0, 1, 2].map(|k| m[0][k] * p[0] + m[1][k] * p[1] + m[2][k] * p[2] + m[3][k]);
                let turned = [0, 1, 2].map(|k| m[0][k] * n[0] + m[1][k] * n[1] + m[2][k] * n[2]);
                let length = turned.iter().map(|x| x * x).sum::<f64>().sqrt();
                let normal = if length.is_finite() && length > 1e-12 { turned.map(|x| x / length) } else { [0.0, 0.0, 1.0] };
                vertices.push([at[0] as f32, at[1] as f32, at[2] as f32, normal[0] as f32, normal[1] as f32, normal[2] as f32]);
            }
            indices.extend(mesh.indices.iter().map(|i| base + i));
        }
        placed.push((*role, vertices, indices));
    }
    // The box around every part: its middle goes to the origin, its longest side to 1.
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for v in placed.iter().flat_map(|(_, v, _)| v) {
        for k in 0..3 {
            let x = f64::from(v[k]);
            if !x.is_finite() {
                return Err("a vertex whose place is not a number".into());
            }
            low[k] = low[k].min(x);
            high[k] = high[k].max(x);
        }
    }
    let longest = (0..3).map(|k| high[k] - low[k]).fold(0.0, f64::max);
    if !(longest.is_finite() && longest > 1e-9) {
        return Err("nothing to draw".into());
    }
    let middle = [0, 1, 2].map(|k| (low[k] + high[k]) * 0.5);
    let mut out = Icon::default();
    // The solid parts first, then the see-through ones.
    for glass in [false, true] {
        for (role, vertices, indices) in placed.iter().filter(|(r, _, _)| (*r == Role::Glass) == glass) {
            let base = out.vertices.len() as u32;
            out.vertices.extend(vertices.iter().map(|v| {
                let p = [0, 1, 2].map(|k| ((f64::from(v[k]) - middle[k]) / longest) as f32);
                [p[0], p[1], p[2], v[3], v[4], v[5], role.index() as f32]
            }));
            out.indices.extend(indices.iter().map(|i| base + i));
        }
        if !glass {
            out.solid = out.indices.len();
        }
    }
    if out.indices.is_empty() {
        return Err("nothing to draw".into());
    }
    Ok(out)
}

/// Every icon read ([`load`]): one vertex list and one index list for all of them, each icon's
/// [`Span`] in them, and which icon each id shows (aliases share one).
#[derive(Clone, Debug, Default)]
pub struct Library {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub icons: Vec<Span>,
    pub ids: HashMap<String, usize>,
    /// Each id left out, and why.
    pub skipped: Vec<(String, String)>,
}

impl Library {
    /// The icon id `icon` shows, where it has one.
    pub fn of(&self, icon: &str) -> Option<usize> {
        self.ids.get(icon).copied()
    }

    /// The vertices as the GPU takes them ([`VERTEX_BYTES`] each).
    pub fn vertex_bytes(&self) -> Vec<u8> {
        self.vertices.iter().flatten().flat_map(|v| v.to_le_bytes()).collect()
    }

    /// The indices as the GPU takes them (`u32`, each into its icon's vertices).
    pub fn index_bytes(&self) -> Vec<u8> {
        self.indices.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
}

/// Every icon of the manifest, its files read with `read` (a file's name in the folder to its
/// bytes): an icon whose parts cannot be read, or are not a model, is left out with why
/// ([`Library::skipped`]), the others kept. Ids with the same parts (aliases) share one icon. Only
/// a manifest that cannot be read at all is an error.
pub fn load(read: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>) -> Result<Library, String> {
    let json = read(MANIFEST)?;
    let (entries, skipped) = manifest(&json)?;
    let mut library = Library { skipped, ..Library::default() };
    let mut by_parts: HashMap<Vec<String>, usize> = HashMap::new();
    let mut total = json.len();
    for (id, names) in entries {
        let mut key = names.clone();
        key.sort();
        if let Some(&at) = by_parts.get(&key) {
            library.ids.insert(id, at);
            continue;
        }
        let mut parts = Vec::new();
        let mut failed = None;
        for name in &names {
            let Some(role) = Role::of_file(name) else {
                failed = Some(format!("{name}: no colour role in its name"));
                break;
            };
            match read(name) {
                Ok(bytes) if bytes.len() > MAX_PART_BYTES => {
                    failed = Some(format!("{name}: {} bytes, more than {MAX_PART_BYTES}", bytes.len()));
                    break;
                }
                Ok(bytes) => {
                    total = total.saturating_add(bytes.len());
                    parts.push((role, bytes));
                }
                Err(e) => {
                    failed = Some(format!("{name}: {e}"));
                    break;
                }
            }
        }
        if total > MAX_TOTAL_BYTES {
            library.skipped.push((id, format!("the icons together are more than {MAX_TOTAL_BYTES} bytes")));
            break;
        }
        if let Some(why) = failed {
            library.skipped.push((id, why));
            continue;
        }
        let borrowed: Vec<(Role, &[u8])> = parts.iter().map(|(r, b)| (*r, b.as_slice())).collect();
        match icon(&borrowed) {
            Ok(icon) => {
                let span = Span {
                    base_vertex: library.vertices.len() as u32,
                    first_index: library.indices.len() as u32,
                    solid: icon.solid as u32,
                    glass: (icon.indices.len() - icon.solid) as u32,
                };
                library.vertices.extend(icon.vertices);
                library.indices.extend(icon.indices);
                library.icons.push(span);
                let at = library.icons.len() - 1;
                by_parts.insert(key, at);
                library.ids.insert(id, at);
            }
            Err(e) => library.skipped.push((id, e)),
        }
    }
    Ok(library)
}

/// The id of the arranged tool arc's "+" model ([`add_plus`]): no command's icon is named so.
pub const PLUS: &str = "\u{1}vr_plus";

/// A plus made in code (two crossed bars, of unit size, its middle at the origin, in the light
/// role), added to `library` under [`PLUS`]: the arranged tool arc's "+" drawn in 3D, with no
/// file of its own.
pub fn add_plus(library: &mut Library) {
    let mut vertices: Vec<Vertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let role = Role::Light.index() as f32;
    let (long, thick) = (0.5_f32, 0.13_f32);
    for half in [[long, thick, thick], [thick, long, thick]] {
        for axis in 0..3 {
            for sign in [-1.0_f32, 1.0] {
                let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
                let mut normal = [0.0_f32; 3];
                normal[axis] = sign;
                let base = vertices.len() as u32;
                for (su, sv) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let mut p = [0.0_f32; 3];
                    p[axis] = sign * half[axis];
                    p[a] = su * half[a];
                    p[b] = sv * half[b];
                    vertices.push([p[0], p[1], p[2], normal[0], normal[1], normal[2], role]);
                }
                // Wound outward (counter-clockwise seen from outside), as the icons are.
                let order: [u32; 6] = if sign > 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                indices.extend(order.map(|k| base + k));
            }
        }
    }
    let span = Span { base_vertex: library.vertices.len() as u32, first_index: library.indices.len() as u32, solid: indices.len() as u32, glass: 0 };
    library.vertices.extend(vertices);
    library.indices.extend(indices);
    library.icons.push(span);
    library.ids.insert(PLUS.to_string(), library.icons.len() - 1);
}

/// The id of the small cube in the accent ([`add_dot`]): the sketch's tool ring's marks of the
/// front tool's other ways of drawing. No command's icon is named so.
pub const DOT: &str = "\u{1}vr_dot";

/// A small low-poly icosphere made in code (an icosahedron: twenty flat faces, so it reads as
/// faceted; unit size, its middle at the origin, in the accent role), added to `library` under
/// [`DOT`].
pub fn add_dot(library: &mut Library) {
    let mut vertices: Vec<Vertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let role = Role::Accent.index() as f32;
    let phi = (1.0 + 5.0_f32.sqrt()) * 0.5;
    // Scaled so its longest side is 1 (each corner's largest coordinate is phi).
    let s = 0.5 / phi;
    let corners: [[f32; 3]; 12] = [
        [-1.0, phi, 0.0],
        [1.0, phi, 0.0],
        [-1.0, -phi, 0.0],
        [1.0, -phi, 0.0],
        [0.0, -1.0, phi],
        [0.0, 1.0, phi],
        [0.0, -1.0, -phi],
        [0.0, 1.0, -phi],
        [phi, 0.0, -1.0],
        [phi, 0.0, 1.0],
        [-phi, 0.0, -1.0],
        [-phi, 0.0, 1.0],
    ]
    .map(|c| c.map(|v| v * s));
    const FACES: [[usize; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for [i, j, k] in FACES {
        let (Some(&a), Some(&b), Some(&c)) = (corners.get(i), corners.get(j), corners.get(k)) else { continue };
        let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        // Wound outward, as the icons are: the face's normal away from the middle.
        let outward = n[0] * a[0] + n[1] * a[1] + n[2] * a[2] >= 0.0;
        let (b, c) = if outward { (b, c) } else { (c, b) };
        if !outward {
            n = n.map(|x| -x);
        }
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
        let n = n.map(|x| x / length);
        let base = vertices.len() as u32;
        for p in [a, b, c] {
            vertices.push([p[0], p[1], p[2], n[0], n[1], n[2], role]);
        }
        indices.extend([base, base + 1, base + 2]);
    }
    let span = Span { base_vertex: library.vertices.len() as u32, first_index: library.indices.len() as u32, solid: indices.len() as u32, glass: 0 };
    library.vertices.extend(vertices);
    library.indices.extend(indices);
    library.icons.push(span);
    library.ids.insert(DOT.to_string(), library.icons.len() - 1);
}

/// How far the icon's top is tipped back, away from the viewer (radians: 14°): the icons are
/// modelled facing straight out, and a little of their top gives them depth.
pub const PRESENTATION_TILT: f64 = 14.0 * std::f64::consts::PI / 180.0;

/// Where an icon of unit size stands in the room: its middle at `at` (the tool arc's item), whose
/// right, up and out (toward the viewer) are `axes`, `side` long (metres), turned `yaw` about that
/// up (radians) and tipped back by [`PRESENTATION_TILT`]. Columns one after another. `None` for a
/// place, a size or axes that are not numbers.
pub fn placement(at: [f64; 3], axes: [[f64; 3]; 3], side: f64, yaw: f64) -> Option<Mat4> {
    if !(side.is_finite() && side > 0.0 && yaw.is_finite() && at.iter().chain(axes.iter().flatten()).all(|v| v.is_finite())) {
        return None;
    }
    let [right, up, out] = axes;
    // In the item's own axes: the yaw about its up, then the tilt about its right (the top back).
    let (sy, cy) = yaw.sin_cos();
    let (st, ct) = (-PRESENTATION_TILT).sin_cos();
    // The model's x, y and z in the item's axes (right, up, out).
    let yawed = [[cy, 0.0, -sy], [0.0, 1.0, 0.0], [sy, 0.0, cy]];
    let tilt = |v: [f64; 3]| [v[0], v[1] * ct - v[2] * st, v[1] * st + v[2] * ct];
    let column = |v: [f64; 3]| {
        let c = tilt(v);
        let w = [0, 1, 2].map(|k| (right[k] * c[0] + up[k] * c[1] + out[k] * c[2]) * side);
        [w[0], w[1], w[2], 0.0]
    };
    Some([column(yawed[0]), column(yawed[1]), column(yawed[2]), [at[0], at[1], at[2], 1.0]])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user's icons, read from the repository.
    fn exports() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Icons-3D/sculpted/exports")
    }

    fn read_exports(name: &str) -> Result<Vec<u8>, String> {
        std::fs::read(exports().join(name)).map_err(|e| e.to_string())
    }

    /// Every icon of the user's set is read: all 570 ids (aliases sharing), each of unit size with
    /// its middle at the origin, its roles from its files, within the triangle cap, its solid
    /// parts before its see-through ones; nothing is left out.
    #[test]
    fn every_sculpted_icon_is_read_at_unit_size() {
        let library = load(&mut read_exports).expect("the manifest");
        assert!(library.skipped.is_empty(), "{:?}", &library.skipped[..library.skipped.len().min(5)]);
        assert_eq!(library.ids.len(), 570);
        assert!(library.icons.len() >= 520 && library.icons.len() <= 570, "{}", library.icons.len());
        assert!(library.of("extrude").is_some() && library.of("no such icon").is_none());
        // The microphone and the kinds of work, which no tool asks for by a command's icon.
        assert!(library.of("microphone").is_some() && library.of("kind_face").is_some());
        for span in &library.icons {
            let first = span.first_index as usize;
            let all = &library.indices[first..first + (span.solid + span.glass) as usize];
            let used: Vec<&Vertex> = all.iter().map(|i| &library.vertices[span.base_vertex as usize + *i as usize]).collect();
            assert!(all.len() / 3 <= 1500 && all.len().is_multiple_of(3));
            let mut low = [f32::INFINITY; 3];
            let mut high = [f32::NEG_INFINITY; 3];
            for v in &used {
                for k in 0..3 {
                    low[k] = low[k].min(v[k]);
                    high[k] = high[k].max(v[k]);
                }
                assert!((0..5).contains(&(v[6] as usize)) && v[6].fract() == 0.0);
            }
            let longest = (0..3).map(|k| high[k] - low[k]).fold(0.0, f32::max);
            assert!((longest - 1.0).abs() < 1e-3, "{longest}");
            assert!((0..3).all(|k| (low[k] + high[k]).abs() < 1e-3), "{low:?} {high:?}");
            let glass = Role::Glass.index() as f32;
            let solid = &all[..span.solid as usize];
            assert!(solid.iter().all(|i| library.vertices[span.base_vertex as usize + *i as usize][6] != glass));
        }
        assert_eq!(library.vertex_bytes().len() as u64, library.vertices.len() as u64 * VERTEX_BYTES);
        assert_eq!(library.index_bytes().len(), library.indices.len() * 4);
    }

    /// A part's role is its name's last word; other names have none.
    #[test]
    fn a_parts_role_is_its_names_last_word() {
        assert_eq!(Role::of_file("extrude_shape_accent.glb"), Some(Role::Accent));
        assert_eq!(Role::of_file("hole_shape_glass.glb"), Some(Role::Glass));
        assert_eq!(Role::of_file("a_light.glb"), Some(Role::Light));
        assert_eq!(Role::of_file("a_light.obj"), None);
        assert_eq!(Role::of_file("a_shiny.glb"), None);
        assert!(Role::ALL.iter().enumerate().all(|(i, r)| r.index() == i));
    }

    /// Hostile manifests and files: names that leave the folder, junk, too many parts, sizes past
    /// the caps; each wrong entry is left out with why and the rest kept; a part that is not a
    /// model leaves its icon out, never a panic.
    #[test]
    fn a_broken_manifest_or_part_leaves_only_its_icon_out() {
        for bad in ["../x_light.glb", "a/b_light.glb", ".hidden_light.glb", "x_light.png", "x\\y_light.glb", ""] {
            assert!(!safe_part_name(bad), "{bad}");
        }
        assert!(safe_part_name("extrude_shape_accent.glb"));
        assert!(manifest(b"not json").is_err());
        assert!(manifest(b"[1, 2]").is_err());
        assert!(manifest(&vec![b' '; MAX_MANIFEST_BYTES + 1]).is_err());
        let json = br#"{"good": ["g_light.glb"], "escape": ["../../secret_light.glb"], "none": [], "many": ["a_light.glb","a_light.glb","a_light.glb","a_light.glb","a_light.glb","a_light.glb","a_light.glb","a_light.glb","a_light.glb"], "number": 3, "mixed": ["a_light.glb", 4]}"#;
        let (kept, skipped) = manifest(json).expect("a map");
        assert_eq!(kept, vec![("good".to_string(), vec!["g_light.glb".to_string()])]);
        assert_eq!(skipped.len(), 5);
        // Files: one junk, one missing, one too big, one with no role; the good one is a real part.
        let real = read_exports("extrude_shape_accent.glb").expect("a part");
        let mut files: HashMap<&str, Vec<u8>> = HashMap::new();
        files.insert(MANIFEST, br#"{"ok": ["ok_accent.glb"], "alias": ["ok_accent.glb"], "junk": ["junk_light.glb"], "gone": ["gone_light.glb"], "big": ["big_mid.glb"], "plain": ["plain.glb"]}"#.to_vec());
        files.insert("ok_accent.glb", real.clone());
        files.insert("junk_light.glb", b"glTF\x02\x00\x00\x00\x04\x00\x00\x00".to_vec());
        files.insert("big_mid.glb", vec![0; MAX_PART_BYTES + 1]);
        files.insert("plain.glb", real);
        let library = load(&mut |name: &str| files.get(name).cloned().ok_or_else(|| "missing".to_string())).expect("the manifest");
        assert_eq!(library.icons.len(), 1);
        assert_eq!((library.of("ok"), library.of("alias")), (Some(0), Some(0)), "an alias shares the icon");
        let mut out: Vec<&str> = library.skipped.iter().map(|(id, _)| id.as_str()).collect();
        out.sort();
        assert_eq!(out, ["big", "gone", "junk", "plain"]);
        assert!(load(&mut |_: &str| Err("no manifest".to_string())).is_err());
        assert!(icon(&[]).is_err(), "nothing to draw");
    }

    /// An icon stands where its item is: its middle there, its sides `side` long, its up tipped
    /// back (its top away from the viewer), its front toward the viewer; turned about its up by the
    /// yaw. Places that are not numbers give none.
    #[test]
    fn an_icon_stands_at_its_item_tipped_back_and_turned_by_its_yaw() {
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let m = placement([0.1, 1.2, -0.4], axes, 0.03, 0.0).expect("a place");
        let at = |p: [f64; 3]| [0, 1, 2].map(|k| m[0][k] * p[0] + m[1][k] * p[1] + m[2][k] * p[2] + m[3][k]);
        let middle = at([0.0; 3]);
        assert_eq!(middle, [0.1, 1.2, -0.4]);
        let top = at([0.0, 0.5, 0.0]);
        assert!(top[2] < middle[2] && top[1] > middle[1], "the top tipped back: {top:?}");
        let front = at([0.0, 0.0, 0.5]);
        assert!(front[2] > middle[2] && front[1] > middle[1], "the front toward the viewer, turned up a little");
        let side = (0..3).map(|k| (at([1.0, 0.0, 0.0])[k] - middle[k]).powi(2)).sum::<f64>().sqrt();
        assert!((side - 0.03).abs() < 1e-12);
        let turned = placement([0.0; 3], axes, 1.0, 0.5).expect("a place");
        assert!((turned[0][0] - 0.5f64.cos()).abs() < 1e-12, "turned about the up");
        assert!(placement([f64::NAN, 0.0, 0.0], axes, 1.0, 0.0).is_none());
        assert!(placement([0.0; 3], axes, 0.0, 0.0).is_none());
        assert!(placement([0.0; 3], axes, 1.0, f64::INFINITY).is_none());
    }
}
