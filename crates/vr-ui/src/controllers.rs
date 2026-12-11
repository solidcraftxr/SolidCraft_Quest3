//! The controllers' own models in the room (`solidcraft_vr::model`, as the VR software hands them
//! out): their meshes and pictures uploaded once per model, each mesh placed every frame where the
//! runtime says the controller and its moving parts (stick, trigger, buttons) are, and painted with
//! the frame's [`Look`]: the body and the parts in colours of their own, each part lit while it is
//! pressed, and the body see-through while the hand holds the model (drawn after the rest).

use std::collections::HashMap;
use std::sync::Arc;

use egui_wgpu::{self, wgpu};
use solidcraft_vr::controller_fit::Fit;
use solidcraft_vr::model::{self, Mat4, Model, Part};
use solidcraft_xr::input::HandInput;

/// The depth buffer's format, for every pipeline drawn after the backdrop.
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The parts' slots in a mesh's uniform: [`Part::ALL`] and a spare.
pub const PART_SLOTS: usize = 8;

/// A mesh's uniform: where it is (`mat4x4<f32>`), its colour, where the head is (`vec4<f32>`
/// each), each part's paint and glow ([`PART_SLOTS`] `vec4<f32>` each), and how each part is
/// moved within the model ([`PART_SLOTS`] `mat4x4<f32>`).
const MESH_UNIFORM: u64 = 64 + 16 + 16 + 2 * 16 * PART_SLOTS as u64 + 64 * PART_SLOTS as u64;

/// A vertex: place, normal, picture coordinates, and its part ([`Part::index`]).
const VERTEX: u64 = 36;

/// Below this opacity a part is drawn see-through, after the solid ones.
const OPAQUE: f32 = 0.999;

/// How opaque a controller is where the model hides it (0 to 1): the part of it inside or behind
/// the model is drawn that faint over the model, so it is still found but reads as hidden. At 0
/// it is not drawn there at all, as before 2026-12-07.
pub(crate) const CONTROLLER_HIDDEN_OPACITY: f64 = 0.35;

/// [`CONTROLLER_HIDDEN_OPACITY`] as it is set now (0 to 1): what is drawn with a controller where
/// the model hides it (the grab sphere, the tools' 3D icons) is that faint too.
pub(crate) fn hidden_opacity() -> f32 {
    let hidden = solidcraft_vr::tune!(CONTROLLER_HIDDEN_OPACITY);
    if hidden.is_finite() { hidden.clamp(0.0, 1.0) as f32 } else { 0.0 }
}

/// How much lighter a part pressed all the way is (its colour toward white).
const PRESS_LIGHTEN: f32 = 0.4;

/// How much a part pressed all the way glows in its own colour.
const PRESS_GLOW: f32 = 0.9;

/// How far a pushed stick lights up: a little, against a click's all the way.
const STICK_GLOW: f32 = 0.35;

/// How far a face button, the system button and a clicked stick go in, pressed (metres).
const PRESS_TRAVEL: f64 = 0.0012;

/// How much flatter a pressed button gets (along the way it faces).
const PRESS_SQUASH: f64 = 0.35;

/// How far the trigger turns about its hinge, pulled all the way (radians: 20°).
const TRIGGER_TURN: f64 = 20.0 * std::f64::consts::PI / 180.0;

/// How far the grip button turns about its hinge, squeezed all the way (radians: 8°).
const GRIP_TURN: f64 = 8.0 * std::f64::consts::PI / 180.0;

/// How far the stick leans, pushed all the way (radians: 18°).
const STICK_LEAN: f64 = 18.0 * std::f64::consts::PI / 180.0;

/// A controller's own paint, part by part ([`Part::index`], sRGB): a light body and grip, a red
/// lower face button, a violet trigger, the rest dark. A thing in the room with colours of its
/// own, as the user chose them for their controllers, not the window's theme.
pub const PAINT: [[u8; 3]; PART_SLOTS] =
    [[237, 237, 240], [230, 20, 26], [31, 31, 33], [31, 31, 33], [107, 82, 242], [237, 237, 240], [26, 26, 28], [237, 237, 240]];

/// [`PAINT`] as linear light.
pub fn paint_linear() -> [[f32; 3]; PART_SLOTS] {
    PAINT.map(|[r, g, b]| {
        let l = egui::Rgba::from(egui::Color32::from_rgb(r, g, b));
        [l.r(), l.g(), l.b()]
    })
}

/// The user's fit of a controller as set (Preferences › XR › VR › Controllers: centimetres along
/// its right, up and forward, degrees) as the VR maths takes it (metres along the grip's right,
/// up and back).
pub fn fit_of(set: &solidcraft_ui_egui::vr_settings::ControllerFit) -> Fit {
    let cm = |v: f32| f64::from(v) / 100.0;
    Fit {
        offset: [cm(set.right_cm), cm(set.up_cm), -cm(set.forward_cm)],
        tilt: f64::from(set.tilt),
        turn: f64::from(set.turn),
        roll: f64::from(set.roll),
        scale: f64::from(set.scale),
    }
}

/// How one controller is painted this frame, part by part ([`Part::index`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Each part's paint: its colour (linear; a mesh with a picture of its own keeps the
    /// picture's) and how opaque it is (below 1: see-through).
    pub paint: [[f32; 4]; PART_SLOTS],
    /// Each part's glow: linear colour added to it.
    pub glow: [[f32; 3]; PART_SLOTS],
    /// How far each part is pressed, 0 to 1 (the stick: clicked).
    pub press: [f32; PART_SLOTS],
    /// Where the stick is pushed, each −1 to 1 (x right, y ahead), within the unit circle.
    pub lean: [f32; 2],
}

impl Look {
    /// Every part in `colour` (linear, with its opacity), none lit.
    pub fn plain(colour: [f32; 4]) -> Look {
        Look { paint: [colour; PART_SLOTS], glow: [[0.0; 3]; PART_SLOTS], press: [0.0; PART_SLOTS], lean: [0.0; 2] }
    }

    /// A held controller: each part in its `paint` (linear), the body with the opacity `shell`
    /// (1: solid); each part lighter and glowing in its own colour as far as `hand` presses it
    /// (the trigger and the grip as far as they are pulled, the stick a little as it is pushed and
    /// all the way when clicked).
    pub fn of(hand: &HandInput, paint: &[[f32; 3]; PART_SLOTS], shell: f32) -> Look {
        let mut look = Look::plain([1.0; 4]);
        let push = hand.stick[0].hypot(hand.stick[1]);
        let pushed = if push.is_finite() { (push * STICK_GLOW).min(STICK_GLOW) } else { 0.0 };
        for part in Part::ALL {
            let pressed = match part {
                Part::Body => 0.0,
                Part::LowerButton => f32::from(u8::from(hand.primary)),
                Part::UpperButton => f32::from(u8::from(hand.secondary)),
                Part::System => f32::from(u8::from(hand.menu)),
                Part::Trigger => hand.trigger,
                Part::Grip => hand.squeeze,
                Part::Stick => {
                    if hand.stick_click {
                        1.0
                    } else {
                        pushed
                    }
                }
            };
            let pressed = if pressed.is_finite() { pressed.clamp(0.0, 1.0) } else { 0.0 };
            let i = part.index();
            let colour = paint.get(i).copied().unwrap_or([1.0; 3]);
            let lift = PRESS_LIGHTEN * pressed;
            let [r, g, b] = colour.map(|c| c + (1.0 - c) * lift);
            look.paint[i] = [r, g, b, 1.0];
            look.glow[i] = colour.map(|c| c * PRESS_GLOW * pressed);
            look.press[i] = if part == Part::Stick { f32::from(u8::from(hand.stick_click)) } else { pressed };
        }
        let shell = if shell.is_finite() { shell.clamp(0.0, 1.0) } else { 1.0 };
        look.paint[Part::Body.index()][3] = shell;
        if push.is_finite() && push > 0.0 {
            look.lean = hand.stick.map(|v| v / push.max(1.0));
        }
        look
    }

    /// This look tinted: every part's paint multiplied `strength` of the way (0 to 1) by
    /// `colour` (linear), its opacity as it was.
    pub fn tinted(mut self, colour: [f32; 3], strength: f32) -> Look {
        let s = if strength.is_finite() { strength.clamp(0.0, 1.0) } else { 0.0 };
        if s <= 0.0 {
            return self;
        }
        for paint in &mut self.paint {
            for (c, t) in paint.iter_mut().zip(colour) {
                let t = if t.is_finite() { t.clamp(0.0, 4.0) } else { 1.0 };
                *c *= 1.0 - s + s * t;
            }
        }
        self
    }

    /// This look with every part but the body (the buttons, trigger, grip and stick) at the
    /// opacity `parts` (1: solid; one that is not a number: solid). They are then drawn as the
    /// see-through shell is, after the solid parts.
    pub fn with_parts(mut self, parts: f32) -> Look {
        let parts = if parts.is_finite() { parts.clamp(0.0, 1.0) } else { 1.0 };
        let body = Part::Body.index();
        for (i, paint) in self.paint.iter_mut().enumerate() {
            if i != body {
                paint[3] = paint[3].min(parts);
            }
        }
        self
    }

    /// Every part solid, whatever its paint's opacity was: drawn once, with no glass (the
    /// `CONTROLLER_SHELL` switch off, `switches`).
    pub fn opaque(mut self) -> Look {
        for paint in &mut self.paint {
            paint[3] = 1.0;
        }
        self
    }

    /// Whether any part is see-through.
    fn see_through(&self) -> bool {
        self.paint.iter().any(|p| p[3] < OPAQUE)
    }
}

/// Which model is drawn where: its asset's id and the hand holding it (two hands may hold the
/// same kind of controller, each drawn in its own place).
pub type Key = ([u8; 16], Option<usize>);

/// One controller to draw this frame.
pub struct Draw {
    pub key: Key,
    pub model: Arc<Model>,
    /// Where the model's origin is in the room.
    pub pose: Mat4,
    /// Each node's place relative to the origin; `None` for one not shown.
    pub places: Vec<Option<Mat4>>,
}

/// How far a part's bone may stand from the part's middle and still be where it turns (metres): a
/// controller is a hand across and a part's bone sits on it. Farther, the bone's frame is not
/// where its part is (an odd asset), and the part stays still rather than swing across the room.
const MAX_LEVER: f64 = 0.06;

/// A trigger or grip hinged within this of its middle (metres) is turned by its farthest point,
/// as its middle hardly moves about such a hinge; a stick's bone this far above its middle is
/// still under it.
const SHORT_LEVER: f64 = 0.002;

/// Below this share of a part's normals agreeing (the length of their sum over their count) its
/// surface faces no way of its own (a closed part's normals cancel out): which way is out of the
/// controller is then the way from the body's middle to the part.
const FACING_MIN: f64 = 0.25;

/// `a` + `b`.
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `a` − `b`.
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `a` made `s` times as long.
fn times(a: [f64; 3], s: f64) -> [f64; 3] {
    a.map(|v| v * s)
}

/// The dot product.
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The cross product, right-handed.
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `a` at length 1; `None` for no direction (no length, or numbers that are not ones).
fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(a, a).sqrt();
    (length.is_finite() && length > 1e-12).then(|| times(a, 1.0 / length))
}

/// A bone's frame at bind in its mesh's space ([`model::Mesh::bind`]): where it stands (where it
/// turns) and its own three axes at length 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BoneFrame {
    origin: [f64; 3],
    axes: [[f64; 3]; 3],
}

impl BoneFrame {
    /// `m`'s origin and its axes made length 1; `None` where a number is not one or an axis has
    /// no length.
    fn of(m: &Mat4) -> Option<BoneFrame> {
        let origin = [m[3][0], m[3][1], m[3][2]];
        let [Some(x), Some(y), Some(z)] = [0, 1, 2].map(|c| unit([m[c][0], m[c][1], m[c][2]])) else { return None };
        origin.iter().all(|v| v.is_finite()).then_some(BoneFrame { origin, axes: [x, y, z] })
    }

    /// Its axis nearest `toward` (either way along it), pointing that way.
    fn axis_toward(&self, toward: [f64; 3]) -> [f64; 3] {
        let [x, y, z] = self.axes;
        let best = [y, z].into_iter().fold(x, |best, a| if dot(a, toward).abs() > dot(best, toward).abs() { a } else { best });
        if dot(best, toward) < 0.0 { times(best, -1.0) } else { best }
    }
}

/// How a part moves as it is pressed, worked out once for a mesh as it is uploaded, from its
/// vertices and its bone's frame at bind (so a frame only scales it by how far the part is
/// pressed). Each part moves in its bone's own frame, as Meta's controllers are animated: the
/// trigger and the grip turn about an axis of their bone through its origin, the buttons go in
/// along an axis of theirs.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PartMove {
    /// It stays: the body, a part with no vertices, or one whose bone has no frame, or one that
    /// stands away from it.
    Still,
    /// A face or system button: in along `along` (length 1: its bone's axis nearest into the
    /// controller), flattening toward its `foot` (its deepest point that way).
    Push { along: [f64; 3], foot: [f64; 3] },
    /// The trigger or the grip: turned by `angle` (radians, pressed all the way) about `axis`
    /// (length 1: the axis of its bone a positive turn about which takes it into the handle)
    /// through `hinge` (its bone's origin).
    Turn { hinge: [f64; 3], axis: [f64; 3], angle: f64 },
    /// The stick: leans about `pivot` (its bone's origin, or its foot where that stands above
    /// its middle or away from it) away from `up` (length 1: its bone's axis nearest its shaft,
    /// from the bone to its middle, or else nearest out of the controller), and goes in along
    /// `up` when clicked.
    Lean { pivot: [f64; 3], up: [f64; 3] },
}

/// Each part's bone frame: the frame at bind (`bind`, by the bone's node) of the bone that moves
/// most of the part's vertices (`bones` for each vertex, `parts` the part of each); `None` where
/// that bone has no frame (or none could be taken from it).
fn part_frames(bones: &[u16], parts: &[Part], bind: &[(u16, Mat4)]) -> [Option<BoneFrame>; PART_SLOTS] {
    let mut counts: [HashMap<u16, usize>; PART_SLOTS] = Default::default();
    for (bone, part) in bones.iter().zip(parts) {
        if *bone != u16::MAX
            && let Some(count) = counts.get_mut(part.index())
        {
            *count.entry(*bone).or_default() += 1;
        }
    }
    counts.map(|count| {
        let (bone, _) = count.into_iter().max_by_key(|(bone, n)| (*n, std::cmp::Reverse(*bone)))?;
        let (_, m) = bind.iter().find(|(b, _)| *b == bone)?;
        BoneFrame::of(m)
    })
}

/// How each part of a mesh moves ([`PartMove`]): `vertices` the asset's eight numbers each,
/// `parts` the part of each, `frames` each part's bone frame ([`part_frames`]). Which way is out
/// of the controller at a part is the way its surface faces on average where its normals agree
/// on one, else the way from the body's middle to the part's; a pulled trigger and a squeezed
/// grip turn toward the body's middle (into the handle), against their facing where the mesh has
/// no body. Vertices that are not numbers are passed over.
fn part_moves(vertices: &[[f32; 8]], parts: &[Part], frames: &[Option<BoneFrame>; PART_SLOTS]) -> [PartMove; PART_SLOTS] {
    let mut points: [Vec<[f64; 3]>; PART_SLOTS] = Default::default();
    let mut normals = [[0.0f64; 3]; PART_SLOTS];
    for (v, part) in vertices.iter().zip(parts) {
        let (p, n) = ([v[0], v[1], v[2]].map(f64::from), [v[3], v[4], v[5]].map(f64::from));
        if !p.iter().chain(&n).all(|x| x.is_finite()) {
            continue;
        }
        if let (Some(list), Some(sum)) = (points.get_mut(part.index()), normals.get_mut(part.index())) {
            list.push(p);
            *sum = add(*sum, n);
        }
    }
    let middle = |list: &[[f64; 3]]| (!list.is_empty()).then(|| times(list.iter().fold([0.0; 3], |s, p| add(s, *p)), 1.0 / list.len() as f64));
    let body = points.get(Part::Body.index()).and_then(|list| middle(list));
    let mut moves = [PartMove::Still; PART_SLOTS];
    for (part, slot) in Part::ALL.into_iter().zip(&mut moves) {
        let i = part.index();
        let (Some(list), Some(Some(frame)), Some(normal)) = (points.get(i), frames.get(i), normals.get(i)) else { continue };
        let Some(m) = middle(list) else { continue };
        *slot = part_move(part, list, m, *normal, body, frame).unwrap_or(PartMove::Still);
    }
    moves
}

/// How `part` moves ([`PartMove`]): `points` its vertices, `middle` their middle, `normals` the
/// sum of their normals, `body` the body's middle where the mesh has one, `frame` its bone's.
/// `None` where it cannot be told (no way out of the controller, a hinge away from the part, no
/// turn that moves it).
fn part_move(part: Part, points: &[[f64; 3]], middle: [f64; 3], normals: [f64; 3], body: Option<[f64; 3]>, frame: &BoneFrame) -> Option<PartMove> {
    let faces = dot(normals, normals).sqrt() >= FACING_MIN * points.len() as f64;
    let out = if faces { unit(normals) } else { body.and_then(|b| unit(sub(middle, b))) }?;
    let lever = |p: [f64; 3]| dot(sub(p, frame.origin), sub(p, frame.origin)).sqrt();
    let reach = |toward: [f64; 3], deepest: bool| {
        let along = points.iter().map(|p| dot(sub(*p, middle), toward));
        if deepest { along.fold(0.0, f64::max) } else { along.fold(0.0, f64::min) }
    };
    match part {
        Part::Body => None,
        Part::LowerButton | Part::UpperButton | Part::System => {
            let along = frame.axis_toward(times(out, -1.0));
            Some(PartMove::Push { along, foot: add(middle, times(along, reach(along, true))) })
        }
        Part::Trigger | Part::Grip => {
            let hinge = frame.origin;
            if lever(middle) > MAX_LEVER {
                return None;
            }
            // The point it is turned by: its middle, or its farthest point about a hinge at it.
            let by = if lever(middle) >= SHORT_LEVER {
                middle
            } else {
                points.iter().copied().fold(middle, |far, p| if lever(p) > lever(far) { p } else { far })
            };
            let arm = sub(by, hinge);
            let inward = body.and_then(|b| unit(sub(b, by))).unwrap_or(times(out, -1.0));
            // The bone's axis about which the point goes in fastest, turned the way it goes in.
            let [x, y, z] = frame.axes;
            let speed = |a: [f64; 3]| dot(cross(a, arm), inward);
            let axis = [y, z].into_iter().fold(x, |best, a| if speed(a).abs() > speed(best).abs() { a } else { best });
            let s = speed(axis);
            if !(s.abs() > 1e-9) {
                return None;
            }
            let angle = if part == Part::Grip { GRIP_TURN } else { TRIGGER_TURN };
            Some(PartMove::Turn { hinge, axis: if s < 0.0 { times(axis, -1.0) } else { axis }, angle })
        }
        Part::Stick => {
            // A stick's bone stands under it, on its shaft (Meta's): its way up is from the bone
            // to the stick's middle, its bone's axis nearest that. A closed cap's normals cancel
            // out, and the way from the body's middle (in the handle, under the ring) is far from
            // the shaft's.
            let reach_middle = lever(middle);
            let shaft = (SHORT_LEVER..=MAX_LEVER).contains(&reach_middle).then(|| unit(sub(middle, frame.origin))).flatten();
            let up = frame.axis_toward(shaft.unwrap_or(out));
            let foot = add(middle, times(up, reach(up, false)));
            let under = dot(sub(middle, frame.origin), up) >= -SHORT_LEVER && reach_middle <= MAX_LEVER;
            Some(PartMove::Lean { pivot: if under { frame.origin } else { foot }, up })
        }
    }
}

/// A move by `d`.
fn moved_by(d: [f64; 3]) -> Mat4 {
    let mut m = model::IDENTITY;
    m[3] = [d[0], d[1], d[2], 1.0];
    m
}

/// A turn by `angle` (radians, right-handed) about the unit `axis` through `at`.
fn turned_about(at: [f64; 3], axis: [f64; 3], angle: f64) -> Mat4 {
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    let [x, y, z] = axis;
    // Columns one after another.
    let r = [
        [t * x * x + c, t * x * y + s * z, t * x * z - s * y, 0.0],
        [t * x * y - s * z, t * y * y + c, t * y * z + s * x, 0.0],
        [t * x * z + s * y, t * y * z - s * x, t * z * z + c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    model::mul(&moved_by(at), &model::mul(&r, &moved_by(at.map(|v| -v))))
}

/// A squash along the unit `along` by `amount` (0: none, 1: flat), about `at`.
fn squashed(at: [f64; 3], along: [f64; 3], amount: f64) -> Mat4 {
    let mut m = model::IDENTITY;
    for (c, column) in m.iter_mut().take(3).enumerate() {
        for (r, value) in column.iter_mut().take(3).enumerate() {
            *value -= amount * along[r] * along[c];
        }
    }
    model::mul(&moved_by(at), &model::mul(&m, &moved_by(at.map(|v| -v))))
}

/// Where `m` puts `p`.
#[cfg(test)]
fn placed(m: &Mat4, p: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| m[0][k] * p[0] + m[1][k] * p[1] + m[2][k] * p[2] + m[3][k])
}

/// The way ahead on a controller in its grip space (the model's origin): its front, away from the
/// user holding it. OpenXR's grip space has −Z from the little finger to the thumb (up, out of the
/// fist) and +Y toward the user, so ahead is −Y; a stick stands about along −Z, tilted toward the
/// user (Meta's: 30°), so both are taken (each across the stick's up, a stick pushed ahead tips
/// its top away from the user whichever way it is tilted).
const GRIP_AHEAD: [f64; 3] = [0.0, -std::f64::consts::FRAC_1_SQRT_2, -std::f64::consts::FRAC_1_SQRT_2];

/// The stick's two ways across its `up` in its mesh's space, from the grip space's right (+X) and
/// [`GRIP_AHEAD`] carried into the mesh by `grip_to_mesh` (its move left out): right, and ahead
/// at right angles to it. `None` where either lies along `up` or a number is not one.
fn stick_axes(up: [f64; 3], grip_to_mesh: &Mat4) -> Option<([f64; 3], [f64; 3])> {
    let m = grip_to_mesh;
    let into_mesh = |v: [f64; 3]| [0, 1, 2].map(|k| m[0][k] * v[0] + m[1][k] * v[1] + m[2][k] * v[2]);
    let across = |v: [f64; 3]| sub(v, times(up, dot(v, up)));
    let right = unit(across(into_mesh([1.0, 0.0, 0.0])))?;
    let ahead = across(into_mesh(GRIP_AHEAD));
    let ahead = unit(sub(ahead, times(right, dot(ahead, right))))?;
    Some((right, ahead))
}

/// How `part` (moving as `motion` says) is moved within the model for `look`, as far as it is
/// pressed: a button goes in along its bone's axis and flattens toward its foot; the trigger and
/// the grip turn in about their bone's axis; the stick leans about its pivot toward where it is
/// pushed and goes in when clicked; what stays, stays. The stick's x is the controller's right
/// and its y ahead ([`GRIP_AHEAD`]), in its grip space: `grip_to_mesh` carries those into the
/// mesh's own space, which a model may turn (Meta's: 60° about the grip's x and 180° about its
/// up), across the stick's up.
fn part_motion(part: Part, motion: &PartMove, look: &Look, grip_to_mesh: &Mat4) -> Mat4 {
    let press = f64::from(look.press.get(part.index()).copied().unwrap_or(0.0));
    let press = if press.is_finite() { press.clamp(0.0, 1.0) } else { 0.0 };
    match *motion {
        PartMove::Still => model::IDENTITY,
        PartMove::Push { along, foot } => model::mul(&moved_by(times(along, PRESS_TRAVEL * press)), &squashed(foot, along, PRESS_SQUASH * press)),
        PartMove::Turn { hinge, axis, angle } => turned_about(hinge, axis, angle * press),
        PartMove::Lean { pivot, up } => {
            let click = moved_by(times(up, -PRESS_TRAVEL * press));
            let [x, y] = look.lean.map(f64::from);
            let push = x.hypot(y);
            if !(push > 1e-6 && push.is_finite()) {
                return click;
            }
            let Some((right, ahead)) = stick_axes(up, grip_to_mesh) else { return click };
            // Where it is pushed, across its up; it turns its up that way: about up × push.
            let toward = add(times(right, x / push), times(ahead, y / push));
            let Some(axis) = unit(cross(up, toward)) else { return click };
            model::mul(&click, &turned_about(pivot, axis, STICK_LEAN * push.min(1.0)))
        }
    }
}

/// Each mesh's vertices as the GPU takes them ([`VERTEX`]): the asset's eight numbers and the
/// vertex's part.
fn vertex_bytes(model: &Model, mesh: &model::Mesh) -> Vec<u8> {
    let parts = model.vertex_parts(mesh);
    mesh.vertices
        .iter()
        .zip(parts.iter().map(|p| p.index() as f32).chain(std::iter::repeat(0.0)))
        .flat_map(|(v, part)| v.iter().copied().chain(std::iter::once(part)))
        .flat_map(f32::to_le_bytes)
        .collect()
}

/// A mesh on the GPU.
struct GpuMesh {
    node: usize,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    colour: [f32; 4],
    /// Its picture could not be read ([`model::Mesh::picture_lost`]): drawn in the frame's plain
    /// colour, not its own.
    plain: bool,
    /// How its parts move, where this draws their moves (a skinned mesh: Meta's, whose runtime
    /// moves nothing), worked out once as it is uploaded; `None` where the runtime moves the
    /// parts' nodes itself.
    moves: Option<[PartMove; PART_SLOTS]>,
}

/// The most bytes the controllers' pictures take on the GPU together: a model whose pictures
/// would go past it is drawn without them (in its colours alone).
pub const MAX_PICTURE_BYTES: u64 = 256 * 1024 * 1024;

/// A model on the GPU, for one hand: its meshes (each bound to its asset's pictures).
struct Uploaded {
    meshes: Vec<GpuMesh>,
}

/// An asset's pictures on the GPU, shared by every hand holding a controller of it, and the bytes
/// they take there (none: drawn without them).
struct Pictures {
    views: Vec<wgpu::TextureView>,
    bytes: u64,
}

/// The smallest side [`fit_pictures`] shrinks pictures to (pixels).
const MIN_PICTURE_SIDE: u32 = 64;

/// The bytes a model's pictures (`images`) take on the GPU (four a pixel), however big they say
/// they are.
pub fn picture_bytes(images: &[model::Image]) -> u64 {
    images.iter().map(|i| u64::from(i.size[0]).saturating_mul(u64::from(i.size[1])).saturating_mul(4)).fold(0, u64::saturating_add)
}

/// Whether pictures of `bytes` more fit beside the `used` ones within [`MAX_PICTURE_BYTES`].
fn pictures_fit(used: u64, bytes: u64) -> bool {
    used.saturating_add(bytes) <= MAX_PICTURE_BYTES
}

/// Keep the uploads whose asset is still `live` (the models the VR software handed out), drawn
/// this frame or not: a controller that loses tracking for a frame is not uploaded again.
fn keep_live<T>(uploaded: &mut HashMap<Key, T>, live: &[[u8; 16]]) {
    uploaded.retain(|key, _| live.contains(&key.0));
}

/// Shrink the pictures of `models` until they fit in [`MAX_PICTURE_BYTES`] together, halving the
/// side they are kept at each time, down to [`MIN_PICTURE_SIDE`]: every controller keeps its
/// pictures, smaller, rather than one going without (a controller can have a dozen large ones).
/// The side they were kept at.
pub fn fit_pictures(models: &mut [Model]) -> u32 {
    let total = |models: &[Model]| models.iter().map(|m| picture_bytes(&m.images)).fold(0, u64::saturating_add);
    let mut side = model::KEPT_IMAGE_SIDE;
    while !pictures_fit(0, total(models)) && side > MIN_PICTURE_SIDE {
        side /= 2;
        for image in models.iter_mut().flat_map(|m| m.images.iter_mut()) {
            if image.size[0].max(image.size[1]) > side {
                *image = image.shrunk(side);
            }
        }
    }
    side
}

/// The controllers' models by their asset's id.
pub type Models = HashMap<[u8; 16], Arc<Model>>;

/// Where the controllers' models are saved as the VR software hands them out ([`keep_models_in`]).
static MODEL_FOLDER: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Save each controller's model as the VR software hands it out, its bytes as they come, to
/// `folder` (`left.glb`, `right.glb`), where no such file is yet: on a headset the app's external
/// files folder, which `adb pull` reads, to look at the runtime's own model later. Set once, by
/// the host, before a session (a second call changes nothing: `false`).
pub fn keep_models_in(folder: std::path::PathBuf) -> bool {
    MODEL_FOLDER.set(folder).is_ok()
}

/// Each of `assets` a hand holds, saved in `folder` as `left.glb` or `right.glb` where that file
/// is not there yet (written whole beside it, then named, so a run cut short leaves no half file
/// that would keep its place). The files written; the log says where, or why one was not.
fn save_models(folder: &std::path::Path, assets: &[solidcraft_xr::ModelAsset]) -> Vec<std::path::PathBuf> {
    let mut written = Vec::new();
    for a in assets {
        let Some(name) = a.hand.and_then(|h| ["left", "right"].get(h.index())) else { continue };
        let path = folder.join(format!("{name}.glb"));
        if path.exists() || written.contains(&path) {
            continue;
        }
        let part = folder.join(format!("{name}.glb.part"));
        let saved = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&part, &a.glb)).and_then(|()| std::fs::rename(&part, &path));
        match saved {
            Ok(()) => {
                let bytes = a.glb.len();
                log::info!("VR: the {name} controller's model as the VR software hands it out ({bytes} bytes) is saved at {}", path.display());
                written.push(path);
            }
            Err(e) => log::info!("VR: the {name} controller's model was not saved at {}: {e}", path.display()),
        }
    }
    written
}

/// Each of `assets` read into a model (its meshes, and its pictures decoded); one that cannot be
/// read is left out, and the log says why. Each hand's model is first saved where the host asked
/// ([`keep_models_in`]), once.
pub fn read(assets: Vec<solidcraft_xr::ModelAsset>) -> Models {
    if let Some(folder) = MODEL_FOLDER.get() {
        save_models(folder, &assets);
    }
    let listed = assets.len();
    let mut ids = Vec::new();
    let mut read = Vec::new();
    for a in assets {
        // An asset listed twice (both hands hold the same kind) is read once.
        if ids.contains(&a.cache) {
            continue;
        }
        match model::parse(&a.glb, &a.nodes) {
            Ok(model) => {
                log::info!("VR: a controller model: {}", model.summary());
                ids.push(a.cache);
                read.push(model);
            }
            Err(e) => log::info!("VR: a controller model was not read: {e}"),
        }
    }
    let side = fit_pictures(&mut read);
    let pictures: Vec<usize> = read.iter().map(|m| m.images.len()).collect();
    let bytes = read.iter().map(|m| picture_bytes(&m.images)).fold(0, u64::saturating_add);
    log::info!("VR: {} of {listed} controller models read; pictures {pictures:?}, at most {side} pixels a side, {bytes} bytes", read.len());
    ids.into_iter().zip(read).map(|(id, model)| (id, Arc::new(model))).collect()
}

/// Reads the controllers' models beside the frame: parsing a model and decoding its pictures
/// takes longer than a frame may, so the frame goes on with the models it has until the new ones
/// are read.
#[derive(Default)]
pub struct Reader {
    job: Option<std::sync::mpsc::Receiver<Models>>,
}

impl Reader {
    /// Start reading `assets` ([`read`]) on a thread of its own, in place of a reading still
    /// going (its models are not wanted any more). Where no thread can be started, nothing is
    /// read: the controllers are drawn as boxes.
    pub fn start(&mut self, assets: Vec<solidcraft_xr::ModelAsset>) {
        let (send, receive) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new().name("sc_vr_models".into()).spawn(move || {
            // The frame stopped waiting for these (another reading took over): nobody to tell.
            let _ = send.send(read(assets));
        });
        self.job = match spawned {
            Ok(_) => Some(receive),
            Err(e) => {
                log::info!("VR: the controller models were not read: {e}");
                None
            }
        };
    }

    /// The models read, once: `None` while they are being read, when nothing is, or when the
    /// reading failed (the models the frame has are kept).
    pub fn poll(&mut self) -> Option<Models> {
        let result = self.job.as_ref()?.try_recv();
        match result {
            Ok(models) => {
                self.job = None;
                Some(models)
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.job = None;
                None
            }
        }
    }

    /// Wait for the models being read (tests: no clock decides when they are there).
    #[cfg(test)]
    fn wait(&mut self) -> Option<Models> {
        self.job.take()?.recv().ok()
    }
}

/// Draws the controllers' models.
pub struct Controllers {
    pipeline: wgpu::RenderPipeline,
    /// The see-through parts, blended over what is drawn, after it.
    shell: wgpu::RenderPipeline,
    /// The see-through parts' depth alone, drawn before them: only their nearest surface is then
    /// drawn, so a mesh not made to be seen through (its inner faces) shows as one clean glass.
    shell_depth: wgpu::RenderPipeline,
    /// The controllers where what was drawn before them (the model) is nearer: faint
    /// ([`CONTROLLER_HIDDEN_OPACITY`]), blended over it, writing no depth; only the faces turned
    /// toward the head, so it is one layer.
    through: wgpu::RenderPipeline,
    /// The controllers' shapes alone, at the nearest depth there is: what is drawn after it with
    /// a depth test is not drawn on them ([`Controllers::stamp`]).
    stamp: wgpu::RenderPipeline,
    /// Whether the hidden parts are drawn this frame ([`CONTROLLER_HIDDEN_OPACITY`] over 0).
    hidden_shown: bool,
    layout: wgpu::BindGroupLayout,
    /// A white picture for meshes without one.
    white: wgpu::TextureView,
    uploaded: HashMap<Key, Uploaded>,
    /// Each asset's pictures, shared by the hands.
    pictures: HashMap<[u8; 16], Pictures>,
    /// The meshes to draw this frame, after [`Controllers::prepare`]: which model, which mesh.
    shown: Vec<(Key, usize)>,
    /// A shown controller has see-through parts this frame.
    see_through: bool,
}

impl Controllers {
    /// The pipeline for pictures in `format`, from `module`'s `vs_ctrl` and `fs_ctrl`.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        module: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
        view_uniform_size: u64,
    ) -> Controllers {
        let uniform = |binding, visibility, size| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sc_vr_ctrl"),
            entries: &[
                uniform(0, wgpu::ShaderStages::VERTEX, view_uniform_size),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                uniform(4, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT, MESH_UNIFORM),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sc_vr_ctrl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        const ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32];
        // The solid parts write the depth; the see-through ones are blended over them and the
        // room (colours multiplied by their opacity) and leave it.
        let make_with =
            |vertex: &str, fragment: &str, blend: Option<wgpu::BlendState>, writes_depth: bool, compare: wgpu::CompareFunction, write_mask: wgpu::ColorWrites| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("sc_vr_ctrl"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module,
                        entry_point: Some(vertex),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: VERTEX,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &ATTRIBUTES,
                        })],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module,
                        entry_point: Some(fragment),
                        targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask })],
                        compilation_options: Default::default(),
                    }),
                    // Assets are not always wound the same way: both sides drawn, the depth sorts them.
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: Some(depth_state(writes_depth, compare)),
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
            };
        use wgpu::{ColorWrites, CompareFunction};
        let make = |fragment: &str, blend, writes_depth, compare, write_mask| make_with("vs_ctrl", fragment, blend, writes_depth, compare, write_mask);
        let through = make("fs_ctrl_through", Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), false, CompareFunction::Greater, ColorWrites::ALL);
        let stamp = make_with("vs_ctrl_stamp", "fs_ctrl_stamp", None, true, CompareFunction::Always, ColorWrites::empty());
        let pipeline = make("fs_ctrl", None, true, CompareFunction::Less, ColorWrites::ALL);
        let shell_depth = make("fs_ctrl_shell", None, true, CompareFunction::Less, ColorWrites::empty());
        let shell = make("fs_ctrl_shell", Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), false, CompareFunction::LessEqual, ColorWrites::ALL);
        let white = picture(device, queue, [1, 1], &[255; 4]);
        Controllers {
            pipeline,
            shell,
            shell_depth,
            through,
            stamp,
            hidden_shown: false,
            layout,
            white,
            uploaded: HashMap::new(),
            pictures: HashMap::new(),
            shown: Vec::new(),
            see_through: false,
        }
    }

    /// Get `draws` ready: each model uploaded the first time it is seen (with `view_uniform` and
    /// `sampler` bound), each shown mesh's place written with its controller's look (`looks`
    /// for each hand's, left first, `other` for one no hand holds) and where the `head` is. Models
    /// whose asset is no longer `live` are let go; the others stay uploaded while they are not
    /// drawn (tracking lost a moment).
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        rs: &egui_wgpu::RenderState,
        draws: &[Draw],
        live: &[[u8; 16]],
        view_uniform: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        looks: &[Look; 2],
        other: &Look,
        head: [f64; 3],
    ) {
        keep_live(&mut self.uploaded, live);
        self.pictures.retain(|id, _| live.contains(id));
        self.shown.clear();
        self.see_through = false;
        let hidden = hidden_opacity();
        self.hidden_shown = hidden > 0.004;
        for draw in draws {
            if !self.pictures.contains_key(&draw.key.0) {
                let used = self.pictures.values().map(|p| p.bytes).fold(0, u64::saturating_add);
                let bytes = picture_bytes(&draw.model.images);
                let pictures = if pictures_fit(used, bytes) {
                    let views = draw.model.images.iter().map(|image| picture(&rs.device, &rs.queue, image.size, &image.rgba)).collect();
                    Pictures { views, bytes }
                } else {
                    log::info!("VR: a controller model is drawn without its pictures: they would take more than {MAX_PICTURE_BYTES} bytes");
                    Pictures { views: Vec::new(), bytes: 0 }
                };
                self.pictures.insert(draw.key.0, pictures);
            }
            if !self.uploaded.contains_key(&draw.key) {
                let views = self.pictures.get(&draw.key.0).map_or(&[][..], |p| &p.views[..]);
                let meshes = self.upload(rs, &draw.model, views, view_uniform, sampler);
                self.uploaded.insert(draw.key, Uploaded { meshes });
            }
            let Some(uploaded) = self.uploaded.get(&draw.key) else { continue };
            let look = draw.key.1.and_then(|hand| looks.get(hand)).unwrap_or(other);
            self.see_through |= look.see_through();
            for (i, mesh) in uploaded.meshes.iter().enumerate() {
                let Some(Some(place)) = draw.places.get(mesh.node) else { continue };
                // The parts move in the mesh's own space; the stick is pushed in the grip's.
                let grip_to_mesh = model::inverse(place).unwrap_or(model::IDENTITY);
                let motions = Part::ALL.map(|part| {
                    mesh.moves
                        .as_ref()
                        .and_then(|m| m.get(part.index()))
                        .map_or(model::IDENTITY, |motion| part_motion(part, motion, look, &grip_to_mesh))
                });
                let world = model::mul(&draw.pose, place);
                rs.queue.write_buffer(&mesh.uniform, 0, &mesh_uniform(&world, mesh.colour, mesh.plain, look, head, hidden, &motions));
                self.shown.push((draw.key, i));
            }
        }
    }

    /// The meshes of `model` on the GPU, bound to its asset's `pictures` on the GPU (none: each
    /// mesh in its colour alone).
    fn upload(
        &self,
        rs: &egui_wgpu::RenderState,
        model: &Model,
        pictures: &[wgpu::TextureView],
        view_uniform: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
    ) -> Vec<GpuMesh> {
        use wgpu::util::DeviceExt as _;
        let device = &rs.device;
        model
            .meshes
            .iter()
            .filter(|m| !m.indices.is_empty())
            .map(|mesh| {
                let vertex_bytes = vertex_bytes(model, mesh);
                let index_bytes: Vec<u8> = mesh.indices.iter().flat_map(|v| v.to_le_bytes()).collect();
                let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("sc_vr_ctrl"),
                    contents: &vertex_bytes,
                    usage: wgpu::BufferUsages::VERTEX,
                });
                let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("sc_vr_ctrl"),
                    contents: &index_bytes,
                    usage: wgpu::BufferUsages::INDEX,
                });
                let uniform = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("sc_vr_ctrl"),
                    size: MESH_UNIFORM,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let picture = mesh.image.and_then(|i| pictures.get(i)).unwrap_or(&self.white);
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("sc_vr_ctrl"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: view_uniform.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(picture) },
                        wgpu::BindGroupEntry { binding: 4, resource: uniform.as_entire_binding() },
                    ],
                });
                // Each part moves in its bone's frame at bind, in the mesh's own space (not where
                // the bone's node stands under the nodes above it): worked out here, once.
                let moves = (!mesh.bones.is_empty()).then(|| {
                    let parts = model.vertex_parts(mesh);
                    let frames = part_frames(&mesh.bones, &parts, &mesh.bind);
                    part_moves(&mesh.vertices, &parts, &frames)
                });
                GpuMesh {
                    node: mesh.node,
                    vertices,
                    indices,
                    count: mesh.indices.len() as u32,
                    uniform,
                    bind,
                    colour: mesh.colour,
                    plain: mesh.picture_lost,
                    moves,
                }
            })
            .collect()
    }

    /// One `pipeline` over each of this frame's meshes.
    fn each(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        pass.set_pipeline(pipeline);
        for (key, i) in &self.shown {
            let Some(mesh) = self.uploaded.get(key).and_then(|u| u.meshes.get(*i)) else { continue };
            pass.set_bind_group(0, &mesh.bind, &[]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.count, 0, 0..1);
        }
    }

    /// This frame's meshes where what is in `pass`'s depth buffer already is nearer (the model,
    /// drawn before them): faint over it ([`CONTROLLER_HIDDEN_OPACITY`]), writing no depth. Before
    /// [`Controllers::draw`], whose own depth would otherwise count as what hides them.
    pub fn draw_hidden(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.hidden_shown && !self.shown.is_empty() {
            self.each(pass, &self.through);
        }
    }

    /// This frame's meshes' shapes into `pass`'s depth buffer at the nearest depth there is, no
    /// colour: what is drawn after this with a depth test (the lasers over everything) is not
    /// drawn on a controller. The last thing but those in a pass: the depth is no use after it.
    pub fn stamp(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.shown.is_empty() {
            self.each(pass, &self.stamp);
        }
    }

    /// Draw this frame's meshes ([`Controllers::prepare`]) into `pass`, whose depth buffer is
    /// [`DEPTH`].
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.shown.is_empty() {
            return;
        }
        // The solid parts first; then the see-through ones' depth, and over that their nearest
        // surface alone, blended over the solid parts and the room.
        let pipelines =
            if self.see_through { [Some(&self.pipeline), Some(&self.shell_depth), Some(&self.shell)] } else { [Some(&self.pipeline), None, None] };
        for pipeline in pipelines.into_iter().flatten() {
            pass.set_pipeline(pipeline);
            for (key, i) in &self.shown {
                let Some(mesh) = self.uploaded.get(key).and_then(|u| u.meshes.get(*i)) else { continue };
                pass.set_bind_group(0, &mesh.bind, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.count, 0, 0..1);
            }
        }
    }
}

/// A mesh's uniform as the shader takes it ([`MESH_UNIFORM`]): where it is in the room (`world`,
/// its columns one after another), its colour (white for a mesh painted by `look`: its picture
/// was lost: `plain`), where the `head` is and with it how opaque the mesh is where the model
/// hides it (`hidden`), then each part's paint and glow. A mesh with a picture of its
/// own keeps its colours: only the paint's opacity and the glow apply to it. Then how each part
/// moves within the model (`motions`, the identity for any not given).
fn mesh_uniform(world: &Mat4, colour: [f32; 4], plain: bool, look: &Look, head: [f64; 3], hidden: f32, motions: &[Mat4]) -> Vec<u8> {
    let mut bytes: Vec<u8> = world.iter().flatten().flat_map(|v| (*v as f32).to_le_bytes()).collect();
    let colour = if plain { [1.0; 4] } else { colour };
    bytes.extend(colour.iter().flat_map(|v| v.to_le_bytes()));
    bytes.extend([head[0] as f32, head[1] as f32, head[2] as f32, hidden].iter().flat_map(|v| v.to_le_bytes()));
    for paint in look.paint {
        let paint = if plain { paint } else { [1.0, 1.0, 1.0, paint[3]] };
        bytes.extend(paint.iter().flat_map(|v| v.to_le_bytes()));
    }
    for glow in look.glow {
        bytes.extend([glow[0], glow[1], glow[2], 0.0].iter().flat_map(|v| v.to_le_bytes()));
    }
    for k in 0..PART_SLOTS {
        let motion = motions.get(k).unwrap_or(&model::IDENTITY);
        bytes.extend(motion.iter().flatten().flat_map(|v| (*v as f32).to_le_bytes()));
    }
    bytes
}

/// Depth testing for a pipeline drawn after the backdrop: writing the depth or not, and how it
/// compares.
pub fn depth_state(write: bool, compare: wgpu::CompareFunction) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

/// A picture `size` pixels in sRGB RGBA, `rgba` its pixels.
fn picture(device: &wgpu::Device, queue: &wgpu::Queue, size: [u32; 2], rgba: &[u8]) -> wgpu::TextureView {
    use wgpu::util::DeviceExt as _;
    let descriptor = wgpu::TextureDescriptor {
        label: Some("sc_vr_ctrl"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    };
    device
        .create_texture_with_data(queue, &descriptor, wgpu::util::TextureDataOrder::LayerMajor, rgba)
        .create_view(&wgpu::TextureViewDescriptor::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mesh's uniform is the shader's `C` (a matrix, a colour, the head, then each part's
    /// paint and glow): as big, the place's move in the matrix's last column, the colour after it
    /// (white where the look paints the mesh), the parts after the head; a place that is not a
    /// number still fills it exactly. A vertex is the asset's eight numbers and its part.
    #[test]
    fn a_meshs_uniform_and_vertex_are_what_the_shader_reads() {
        assert_eq!(super::super::tests::wgsl_struct_size(super::super::SHADER, "C"), MESH_UNIFORM);
        let mut world = model::IDENTITY;
        world[3] = [0.1, 0.2, 0.3, 1.0];
        let mut look = Look::plain([0.2, 0.3, 0.4, 0.5]);
        look.glow[Part::Trigger.index()] = [0.9, 0.0, 0.0];
        let float = |bytes: &[u8], at: usize| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let mut lean = model::IDENTITY;
        lean[3] = [0.0, 0.0, -0.5, 1.0];
        let bytes = mesh_uniform(&world, [0.5, 0.6, 0.7, 1.0], false, &look, [1.0, 2.0, 3.0], 0.25, &[model::IDENTITY, lean]);
        assert_eq!(bytes.len() as u64, MESH_UNIFORM);
        assert_eq!([48, 52, 56, 60].map(|at| float(&bytes, at)), [0.1, 0.2, 0.3, 1.0], "the move in the last column");
        assert_eq!([float(&bytes, 64), float(&bytes, 76)], [0.5, 1.0], "the colour after the matrix");
        assert_eq!([80, 84, 88, 92].map(|at| float(&bytes, at)), [1.0, 2.0, 3.0, 0.25], "the head after it, and the hidden opacity");
        assert_eq!([96, 100, 108].map(|at| float(&bytes, at)), [1.0, 1.0, 0.5], "a picture's own colours, the paint's opacity");
        let glow = 96 + 16 * PART_SLOTS + 16 * Part::Trigger.index();
        assert_eq!(float(&bytes, glow), 0.9, "the parts' glow after their paint");
        let motions = 96 + 32 * PART_SLOTS;
        assert_eq!([0, 5, 10].map(|k| float(&bytes, motions + 4 * k)), [1.0, 1.0, 1.0], "the first part stays");
        assert_eq!(float(&bytes, motions + 64 + 56), -0.5, "the second moves");
        assert_eq!(float(&bytes, motions + 64 * 7), 1.0, "parts not given stay");
        let plain = mesh_uniform(&world, [0.5, 0.6, 0.7, 1.0], true, &look, [0.0; 3], 0.0, &[]);
        assert_eq!([64, 96, 100].map(|at| float(&plain, at)), [1.0, 0.2, 0.3], "a lost picture: painted by the look");
        assert_eq!(mesh_uniform(&[[f64::NAN; 4]; 4], [f32::INFINITY; 4], true, &look, [f64::NAN; 3], 0.0, &[]).len() as u64, MESH_UNIFORM);
        assert_eq!(std::mem::size_of::<[f32; 9]>() as u64, VERTEX);
    }

    /// A held controller's parts in their paint; a part pressed gets lighter and glows in its own
    /// colour as far as it is pressed, the stick a little when pushed; the body alone goes
    /// see-through.
    #[test]
    fn a_controller_lights_what_is_pressed_and_its_shell_fades_alone() {
        let paint = paint_linear();
        let idle = Look::of(&HandInput::NONE, &paint, 1.0);
        let body = paint[Part::Body.index()];
        assert_eq!(idle.paint[Part::Body.index()], [body[0], body[1], body[2], 1.0]);
        let trigger = paint[Part::Trigger.index()];
        assert_eq!(idle.paint[Part::Trigger.index()], [trigger[0], trigger[1], trigger[2], 1.0]);
        assert!(idle.glow.iter().all(|g| *g == [0.0; 3]) && !idle.see_through());
        assert!(trigger[2] > trigger[0] && paint[Part::LowerButton.index()][0] > 0.5, "a violet trigger, a red button");
        let hand = HandInput { primary: true, trigger: 0.5, stick: [1.0, 0.0], ..HandInput::NONE };
        let pressed = Look::of(&hand, &paint, 0.25);
        let a = paint[Part::LowerButton.index()];
        assert_eq!(pressed.glow[Part::LowerButton.index()], a.map(|c| c * PRESS_GLOW), "its own colour");
        assert!(pressed.paint[Part::LowerButton.index()][1] > a[1], "lighter");
        assert_eq!(pressed.glow[Part::Trigger.index()], trigger.map(|c| c * 0.5 * PRESS_GLOW));
        let stick = paint[Part::Stick.index()];
        assert_eq!(pressed.glow[Part::Stick.index()], stick.map(|c| c * PRESS_GLOW * STICK_GLOW));
        assert_eq!(pressed.glow[Part::UpperButton.index()], [0.0; 3]);
        assert_eq!(pressed.paint[Part::Body.index()][3], 0.25);
        assert!(Part::ALL[1..].iter().all(|p| pressed.paint[p.index()][3] == 1.0), "the parts stay solid");
        assert!(pressed.see_through());
        // Readings that are not numbers light nothing and leave the shell solid; past full is full.
        let wild = HandInput { trigger: f32::NAN, squeeze: f32::INFINITY, stick: [f32::NAN, 0.0], ..HandInput::NONE };
        let look = Look::of(&wild, &paint, f32::NAN);
        assert!([Part::Trigger, Part::Grip, Part::Stick].iter().all(|p| look.glow[p.index()] == [0.0; 3]), "{look:?}");
        assert!(!look.see_through());
        let over = Look::of(&HandInput { trigger: 3.0, ..HandInput::NONE }, &paint, 2.0);
        assert_eq!(over.glow[Part::Trigger.index()], trigger.map(|c| c * PRESS_GLOW), "pulled all the way");
        assert!(!over.see_through());
    }

    /// A vertex at `p` facing `n`, as the asset gives it.
    fn vertex(p: [f64; 3], n: [f64; 3]) -> [f32; 8] {
        [p[0] as f32, p[1] as f32, p[2] as f32, n[0] as f32, n[1] as f32, n[2] as f32, 0.0, 0.0]
    }

    /// A frame at `origin` with the axes of `turn` (a matrix whose move is left out).
    fn frame(turn: &Mat4, origin: [f64; 3]) -> Mat4 {
        let mut m = *turn;
        m[3] = [origin[0], origin[1], origin[2], 1.0];
        m
    }

    /// Whether `a` and `b` are within `tolerance` of each other.
    fn near(a: [f64; 3], b: [f64; 3], tolerance: f64) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < tolerance)
    }

    /// A controller as one skinned mesh, in its own (grip) space: x right, y up, z back. Its
    /// body a handle and a head; a trigger in front of the handle under the head, a closed slab
    /// whose normals cancel out; the lower face button on the head's top, which is tilted 20°
    /// toward the right; the stick standing on the head. The bones' frames at bind: the trigger's
    /// at its top edge, turned 15° about its own across; the button's at its foot with its up the
    /// button's own (tilted); the stick's at its foot turned 10° about its back. The vertices, the
    /// part of each, its bone (node) and the bones' frames.
    fn controller_skin() -> (Vec<[f32; 8]>, Vec<Part>, Vec<u16>, Vec<(u16, Mat4)>) {
        let mut vertices = Vec::new();
        let mut parts = Vec::new();
        let mut bones = Vec::new();
        let mut put = |p: [f64; 3], n: [f64; 3], part: Part, bone: u16| {
            vertices.push(vertex(p, n));
            parts.push(part);
            bones.push(bone);
        };
        // The body: a handle and a head, their corners facing out.
        for (lo, hi) in [([-0.015, -0.08, 0.0], [0.015, 0.0, 0.03]), ([-0.03, 0.0, -0.02], [0.03, 0.02, 0.04])] {
            for c in 0..8 {
                let p = [0, 1, 2].map(|k| if c & (1 << k) == 0 { lo[k] } else { hi[k] });
                let middle: [f64; 3] = [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5);
                put(p, unit(sub(p, middle)).unwrap_or([0.0, 1.0, 0.0]), Part::Body, 0);
            }
        }
        // The trigger: a slab ahead of the handle, its corners facing out (they cancel out).
        let (lo, hi) = ([-0.008, -0.035, -0.012], [0.008, -0.005, -0.008]);
        for c in 0..8 {
            let p = [0, 1, 2].map(|k| if c & (1 << k) == 0 { lo[k] } else { hi[k] });
            put(p, unit(sub(p, [0.0, -0.02, -0.01])).unwrap_or([0.0, 1.0, 0.0]), Part::Trigger, 1);
        }
        // The button: its top facing the head's tilted up, and its foot.
        let tilt = turned_about([0.0; 3], [0.0, 0.0, 1.0], (-20f64).to_radians());
        let n = placed(&tilt, [0.0, 1.0, 0.0]);
        let base = [0.012, 0.02, 0.01];
        for d in [[0.004, 0.0], [-0.004, 0.0], [0.0, 0.004], [0.0, -0.004]] {
            let flat = placed(&tilt, [d[0], 0.0, d[1]]);
            put(add(add(base, flat), times(n, 0.003)), n, Part::LowerButton, 2);
            put(add(base, flat), n, Part::LowerButton, 2);
        }
        // The stick: a cap on a post, standing on the head.
        for (y, normal) in [(0.035, [0.0, 1.0, 0.0]), (0.03, [0.0, 1.0, 0.0]), (0.022, [1.0, 0.0, 0.0]), (0.022, [-1.0, 0.0, 0.0])] {
            for x in [-0.004, 0.004] {
                put([x, y, 0.0], normal, Part::Stick, 3);
            }
        }
        let bind = vec![
            (0, model::IDENTITY),
            (1, frame(&turned_about([0.0; 3], [1.0, 0.0, 0.0], 15f64.to_radians()), [0.0, -0.005, -0.010])),
            (2, frame(&tilt, base)),
            (3, frame(&turned_about([0.0; 3], [0.0, 0.0, 1.0], 10f64.to_radians()), [0.0, 0.02, 0.0])),
        ];
        (vertices, parts, bones, bind)
    }

    /// `skin` moved rigidly by `m` (its vertices, their normals and the bones' frames), as a mesh
    /// whose space is turned and off the controller's.
    fn moved_skin(skin: &(Vec<[f32; 8]>, Vec<Part>, Vec<u16>, Vec<(u16, Mat4)>), m: &Mat4) -> (Vec<[f32; 8]>, Vec<(u16, Mat4)>) {
        let mut turn = *m;
        turn[3] = [0.0, 0.0, 0.0, 1.0];
        let vertices = skin
            .0
            .iter()
            .map(|v| {
                let [p, n] = [[v[0], v[1], v[2]], [v[3], v[4], v[5]]].map(|a| a.map(f64::from));
                vertex(placed(m, p), placed(&turn, n))
            })
            .collect();
        (vertices, skin.3.iter().map(|(b, f)| (*b, model::mul(m, f))).collect())
    }

    /// How each part of `skin` (its vertices and frames given) moves.
    fn moves_of(vertices: &[[f32; 8]], parts: &[Part], bones: &[u16], bind: &[(u16, Mat4)]) -> [PartMove; PART_SLOTS] {
        part_moves(vertices, parts, &part_frames(bones, parts, bind))
    }

    /// Each part moves in its own bone's frame at bind, its hinge the bone's origin: the trigger
    /// turns about its bone's across axis, so pulled its foot goes back into the handle and its
    /// middle toward the body; the button goes in along its bone's tilted up, its foot staying
    /// where it is but moved in; the stick leans about its bone's origin toward where it is pushed.
    /// The body stays.
    #[test]
    fn each_part_moves_in_its_bones_frame() {
        let skin = controller_skin();
        let (vertices, parts, bones, bind) = &skin;
        let moves = moves_of(vertices, parts, bones, bind);
        let hand = HandInput { primary: true, trigger: 1.0, stick: [0.0, 1.0], ..HandInput::NONE };
        let pressed = Look::of(&hand, &paint_linear(), 1.0);
        let motion = |part: Part| part_motion(part, &moves[part.index()], &pressed, &model::IDENTITY);
        assert_eq!(moves[Part::Body.index()], PartMove::Still);
        assert_eq!(motion(Part::Body), model::IDENTITY);
        // The trigger: about its bone's across (x), through its top edge.
        let PartMove::Turn { hinge, axis, angle } = moves[Part::Trigger.index()] else { panic!("{:?}", moves[Part::Trigger.index()]) };
        assert!(near(hinge, [0.0, -0.005, -0.010], 1e-12) && dot(axis, [1.0, 0.0, 0.0]).abs() > 1.0 - 1e-12 && angle == TRIGGER_TURN);
        let pulled = motion(Part::Trigger);
        let foot = placed(&pulled, [0.0, -0.035, -0.010]);
        assert!(foot[2] > -0.010 + 0.008, "its foot goes back into the handle: {foot:?}");
        assert!(near(placed(&pulled, hinge), hinge, 1e-12), "the hinge stays");
        // The button: in along its tilted up, by its travel; flattened toward its foot.
        let PartMove::Push { along, .. } = moves[Part::LowerButton.index()] else { panic!() };
        let up = placed(&turned_about([0.0; 3], [0.0, 0.0, 1.0], (-20f64).to_radians()), [0.0, 1.0, 0.0]);
        assert!(dot(along, up) < -1.0 + 1e-12, "{along:?}");
        let base = [0.012, 0.02, 0.01];
        let pushed = motion(Part::LowerButton);
        assert!(near(placed(&pushed, base), add(base, times(up, -PRESS_TRAVEL)), 1e-6), "{:?}", placed(&pushed, base));
        let top = add(base, times(up, 0.003));
        let want = add(base, times(up, 0.003 * (1.0 - PRESS_SQUASH) - PRESS_TRAVEL));
        assert!(near(placed(&pushed, top), want, 1e-9), "{:?} against {want:?}", placed(&pushed, top));
        // The stick: about its bone's origin under it, its top toward where it is pushed (ahead,
        // −Z), its foot staying.
        let PartMove::Lean { pivot, up } = moves[Part::Stick.index()] else { panic!() };
        assert!(near(pivot, [0.0, 0.02, 0.0], 1e-12) && dot(up, [0.0, 1.0, 0.0]) > 0.98);
        let lean = motion(Part::Stick);
        let tip = placed(&lean, [0.0, 0.035, 0.0]);
        assert!(tip[2] < -0.003 && tip[1] < 0.035, "{tip:?}");
        assert!(near(placed(&lean, pivot), pivot, 1e-12));
        // Not pressed: nothing moves.
        let idle = Look::of(&HandInput::NONE, &paint_linear(), 1.0);
        for part in Part::ALL {
            let m = part_motion(part, &moves[part.index()], &idle, &model::IDENTITY);
            assert!(m.iter().flatten().zip(model::IDENTITY.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-12), "{part:?}");
        }
    }

    /// A mesh whose space is turned and off the controller's (every vertex and every bone frame
    /// with it, as an asset whose root turns and moves its bones would bind them) moves its parts
    /// just as the controller's own would, moved the same way: the turn's axis and the button's
    /// way in are the bones' own, not the mesh's x; a pulled trigger stays within a couple of
    /// centimetres of where it was and goes toward the body.
    #[test]
    fn parts_move_the_same_in_a_turned_and_moved_mesh() {
        let skin = controller_skin();
        let (vertices, parts, bones, bind) = &skin;
        let rigid = model::mul(&moved_by([0.1, -0.2, 0.3]), &turned_about([0.0; 3], unit([1.0, 2.0, 3.0]).unwrap(), 1.1));
        let (turned_vertices, turned_bind) = moved_skin(&skin, &rigid);
        let here = moves_of(vertices, parts, bones, bind);
        let there = moves_of(&turned_vertices, parts, bones, &turned_bind);
        // The stick pushed ahead and right too: the mesh's space carried from the grip's by the
        // turn and move, the stick leans the same way within the controller.
        let held = HandInput { primary: true, trigger: 1.0, squeeze: 1.0, stick: [0.6, 0.8], stick_click: true, ..HandInput::NONE };
        let pressed = Look::of(&held, &paint_linear(), 1.0);
        let body: [f64; 3] = times(vertices.iter().take(16).fold([0.0; 3], |s, v| add(s, [v[0], v[1], v[2]].map(f64::from))), 1.0 / 16.0);
        for (v, part) in vertices.iter().zip(parts) {
            let p = [v[0], v[1], v[2]].map(f64::from);
            let a = placed(&rigid, placed(&part_motion(*part, &here[part.index()], &pressed, &model::IDENTITY), p));
            let b = placed(&part_motion(*part, &there[part.index()], &pressed, &rigid), placed(&rigid, p));
            assert!(near(a, b, 1e-6), "{part:?} at {p:?}: {a:?} against {b:?}");
            if *part == Part::Trigger {
                let moved = placed(&part_motion(*part, &here[part.index()], &pressed, &model::IDENTITY), p);
                let shift = sub(moved, p);
                assert!(dot(shift, shift).sqrt() < 0.012, "{p:?} went to {moved:?}");
            }
        }
        // The trigger's middle goes toward the body's.
        let middle = [0.0, -0.02, -0.01];
        let pulled = placed(&part_motion(Part::Trigger, &here[Part::Trigger.index()], &pressed, &model::IDENTITY), middle);
        let gap = |p: [f64; 3]| dot(sub(p, body), sub(p, body)).sqrt();
        assert!(gap(pulled) < gap(middle) - 0.002, "{pulled:?}");
        // The trigger's axis is the bone's across, turned with the mesh: not the mesh's own x.
        let (PartMove::Turn { axis, .. }, PartMove::Turn { axis: turned, .. }) = (here[Part::Trigger.index()], there[Part::Trigger.index()]) else {
            panic!()
        };
        let mut turn = rigid;
        turn[3] = [0.0, 0.0, 0.0, 1.0];
        assert!(near(placed(&turn, axis), turned, 1e-9) && turned[0].abs() < 0.9, "{turned:?}");
    }

    /// The stick tips the way it is pushed, as a real one does, where the mesh's space is turned
    /// from the grip's as Meta's is (the mesh 180° about the grip's up, then 60° about its x, and
    /// off it): seen in the grip's space, pushed right its top goes right, pushed ahead it goes
    /// ahead (away from the user), left and back the other ways, each by the stick's lean, about
    /// a pivot under it that stays; clicked it goes in along its own up. The way up is found from
    /// the bone under the stick, though the cap's normals cancel out.
    #[test]
    fn the_stick_tips_the_way_it_is_pushed_in_a_turned_mesh() {
        let skin = controller_skin();
        // Where the mesh is in the grip's space, as Meta's runtime nests it.
        let mesh_in_grip = model::mul(
            &moved_by([0.0, -0.02, -0.046]),
            &model::mul(
                &turned_about([0.0; 3], [1.0, 0.0, 0.0], (-60f64).to_radians()),
                &turned_about([0.0; 3], [0.0, 1.0, 0.0], std::f64::consts::PI),
            ),
        );
        let grip_to_mesh = model::inverse(&mesh_in_grip).unwrap();
        let (vertices, bind) = moved_skin(&skin, &grip_to_mesh);
        // The cap: a closed box whose normals cancel out (the body's middle is no guide).
        let mut vertices = vertices;
        for (v, part) in vertices.iter_mut().zip(&skin.1) {
            if *part == Part::Stick {
                v[3..6].copy_from_slice(&[0.0, 0.0, 0.0]);
            }
        }
        let moves = moves_of(&vertices, &skin.1, &skin.2, &bind);
        let PartMove::Lean { pivot, up } = moves[Part::Stick.index()] else { panic!("{:?}", moves[Part::Stick.index()]) };
        let mut turn = mesh_in_grip;
        turn[3] = [0.0, 0.0, 0.0, 1.0];
        assert!(dot(placed(&turn, up), [0.0, 1.0, 0.0]) > 0.98, "up out of the controller: {:?}", placed(&turn, up));
        assert!(near(placed(&mesh_in_grip, pivot), [0.0, 0.02, 0.0], 1e-9), "{pivot:?}");
        let top = [0.0, 0.035, 0.0];
        let top_in_mesh = placed(&grip_to_mesh, top);
        let tipped = |stick: [f32; 2], click: bool| {
            let look = Look::of(&HandInput { stick, stick_click: click, ..HandInput::NONE }, &paint_linear(), 1.0);
            let moved = placed(&part_motion(Part::Stick, &moves[Part::Stick.index()], &look, &grip_to_mesh), top_in_mesh);
            sub(placed(&mesh_in_grip, moved), top)
        };
        // The top stands 1.5 cm over the pivot (its bone turned 10° from upright: near enough).
        let reach = 0.015 * STICK_LEAN.sin();
        for (stick, way) in
            [([1.0, 0.0], [1.0, 0.0, 0.0]), ([-1.0, 0.0], [-1.0, 0.0, 0.0]), ([0.0, 1.0], [0.0, 0.0, -1.0]), ([0.0, -1.0], [0.0, 0.0, 1.0])]
        {
            let d = tipped(stick, false);
            let along = dot(d, way);
            let aside = sub(d, times(way, along));
            assert!(along > 0.85 * reach && along < 1.15 * reach, "pushed {stick:?}: the top moved {d:?}");
            assert!(aside[0].abs().max(aside[2].abs()) < 0.3 * reach, "pushed {stick:?}: the top went aside {d:?}");
            assert!(d[1] < 0.0, "it tips about a pivot under it: {d:?}");
        }
        // Half way, about half the lean; clicked, in along its up.
        let half = tipped([0.5, 0.0], false)[0];
        assert!(half > 0.4 * reach && half < 0.6 * reach, "{half}");
        let up_in_grip = placed(&turn, up);
        let click = tipped([0.0, 0.0], true);
        assert!(near(click, times(up_in_grip, -PRESS_TRAVEL), 1e-9), "{click:?}");
        // Why it needs the grip's way: the mesh's own x is the grip's left.
        assert!(dot(placed(&turn, [1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]) < -0.99);
    }

    /// A part whose bone has no frame, or one that stands away from it (an odd asset), stays
    /// still, as does a part with no vertices or with vertices that are not numbers; nothing
    /// panics on a frame that flattens space or holds numbers that are not ones.
    #[test]
    fn parts_of_odd_skins_stay_still() {
        let (vertices, parts, bones, bind) = controller_skin();
        let no_frames = moves_of(&vertices, &parts, &bones, &[]);
        assert!(no_frames.iter().all(|m| *m == PartMove::Still), "{no_frames:?}");
        // The trigger's bone 10 cm off: the trigger stays; the others still move.
        let mut far = bind.clone();
        far[1].1[3] = [0.0, -0.005, 0.09, 1.0];
        let moves = moves_of(&vertices, &parts, &bones, &far);
        assert_eq!(moves[Part::Trigger.index()], PartMove::Still);
        assert!(matches!(moves[Part::LowerButton.index()], PartMove::Push { .. }));
        // The stick's bone 10 cm off: it leans about its own foot instead.
        let mut off = bind.clone();
        off[3].1[3] = [0.0, 0.12, 0.0, 1.0];
        let PartMove::Lean { pivot, .. } = moves_of(&vertices, &parts, &bones, &off)[Part::Stick.index()] else { panic!() };
        assert!(pivot[1] < 0.023 && pivot[1] > 0.021, "{pivot:?}");
        // Frames that are not frames.
        let mut wild = bind.clone();
        wild[1].1 = [[f64::NAN; 4]; 4];
        wild[2].1[0] = [0.0; 4];
        let moves = moves_of(&vertices, &parts, &bones, &wild);
        assert_eq!((moves[Part::Trigger.index()], moves[Part::LowerButton.index()]), (PartMove::Still, PartMove::Still));
        // No vertices, or none that are numbers.
        assert!(moves_of(&[], &[], &[], &bind).iter().all(|m| *m == PartMove::Still));
        let nan = vec![[f32::NAN; 8]; parts.len()];
        assert!(moves_of(&nan, &parts, &bones, &bind).iter().all(|m| *m == PartMove::Still));
        // Bones past the parts' list, or none: as many parts as are told.
        let fewer = moves_of(&vertices, &parts[..3], &bones, &bind);
        assert!(fewer.iter().all(|m| *m == PartMove::Still));
        // A frame with no turn left: its pivot stays, nothing is not a number.
        let pushed = Look::of(&HandInput { stick: [f32::NAN, 1.0], stick_click: true, ..HandInput::NONE }, &paint_linear(), 1.0);
        let moves = moves_of(&vertices, &parts, &bones, &bind);
        for part in Part::ALL {
            assert!(part_motion(part, &moves[part.index()], &pushed, &model::IDENTITY).iter().flatten().all(|v| v.is_finite()), "{part:?}");
        }
    }

    /// A controller's fit as set (centimetres along its right, up and forward, degrees) is metres
    /// along the grip's right, up and back, forward being the grip's −Z; none set is none.
    #[test]
    fn a_controllers_fit_as_set_is_metres_along_the_grip() {
        use solidcraft_ui_egui::vr_settings::ControllerFit;
        let set = ControllerFit { right_cm: 1.0, up_cm: -2.0, forward_cm: 3.0, tilt: 10.0, turn: -5.0, roll: 2.5, scale: 1.1 };
        let fit = fit_of(&set);
        assert!(near(fit.offset, [0.01, -0.02, -0.03], 1e-9), "{fit:?}");
        assert_eq!((fit.tilt, fit.turn, fit.roll), (10.0, -5.0, 2.5));
        assert!((fit.scale - 1.1).abs() < 1e-6);
        assert_eq!(fit_of(&ControllerFit::NONE), Fit::NONE);
    }

    /// Pushed past the circle, the stick leans as far as the edge; readings that are not numbers
    /// lean nothing.
    #[test]
    fn a_stick_pushed_past_its_circle_leans_to_the_edge() {
        let far = Look::of(&HandInput { stick: [3.0, 4.0], ..HandInput::NONE }, &paint_linear(), 1.0);
        assert!((far.lean[0] - 0.6).abs() < 1e-6 && (far.lean[1] - 0.8).abs() < 1e-6);
        let wild = Look::of(&HandInput { stick: [f32::NAN, 1.0], ..HandInput::NONE }, &paint_linear(), 1.0);
        assert_eq!(wild.lean, [0.0; 2]);
    }

    /// Each hand's model is saved as the VR software hands it out, as `left.glb` and `right.glb`
    /// in the folder asked for, once: a file already there is kept as it was, and a model no hand
    /// holds is not saved.
    #[test]
    fn each_hands_model_is_saved_once() {
        let folder = std::env::temp_dir().join(format!("sc-vr-models-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        use solidcraft_xr::input::Hand;
        let asset = |hand: Option<Hand>, glb: &[u8]| solidcraft_xr::ModelAsset { cache: [1; 16], hand, glb: glb.to_vec(), nodes: Vec::new() };
        let first = save_models(&folder, &[asset(Some(Hand::Left), b"left one"), asset(None, b"nobody's"), asset(Some(Hand::Right), b"right one")]);
        assert_eq!(first, [folder.join("left.glb"), folder.join("right.glb")]);
        assert_eq!(std::fs::read(folder.join("left.glb")).unwrap(), b"left one");
        let again = save_models(&folder, &[asset(Some(Hand::Left), b"newer"), asset(Some(Hand::Left), b"newest")]);
        assert!(again.is_empty(), "already there");
        assert_eq!(std::fs::read(folder.join("left.glb")).unwrap(), b"left one");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2, "no part files left");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A model asset that is not glTF is left out (read on its own thread, never in the frame),
    /// and the frame learns of it by polling: nothing while it reads, the models once, then
    /// nothing again. A new reading takes the place of one still going.
    #[test]
    fn models_are_read_beside_the_frame_and_bad_ones_left_out() {
        let asset =
            |cache: u8, glb: &[u8]| solidcraft_xr::ModelAsset { cache: [cache; 16], hand: None, glb: glb.to_vec(), nodes: vec!["trigger".into()] };
        assert!(read(vec![asset(1, b"not glTF"), asset(2, b"glTF\x02\x00\x00\x00\x04\x00\x00\x00")]).is_empty());
        let mut reader = Reader::default();
        assert!(reader.poll().is_none(), "nothing asked");
        reader.start(vec![asset(1, b"junk")]);
        reader.start(vec![asset(3, b"more junk"), asset(4, &[0; 64])]);
        assert_eq!(reader.wait().map(|m| m.len()), Some(0), "the last reading's models: none could be read");
        assert!(reader.poll().is_none(), "told once");
    }

    /// A model stays uploaded while its asset is the VR software's, drawn this frame or not (a
    /// controller losing tracking for a frame is not uploaded again); one whose asset is gone is
    /// let go, for either hand.
    #[test]
    fn uploads_are_kept_while_their_asset_is_live() {
        let mut uploaded: HashMap<Key, ()> = [(([1; 16], Some(0)), ()), (([1; 16], Some(1)), ()), (([2; 16], None), ())].into_iter().collect();
        keep_live(&mut uploaded, &[[1; 16], [9; 16]]);
        let mut kept: Vec<Key> = uploaded.keys().copied().collect();
        kept.sort();
        assert_eq!(kept, [([1; 16], Some(0)), ([1; 16], Some(1))]);
        keep_live(&mut uploaded, &[]);
        assert!(uploaded.is_empty(), "no models handed out: none kept");
    }

    /// The controllers' pictures together stay within [`MAX_PICTURE_BYTES`]: a model whose
    /// pictures would go past it is drawn without them. Sizes that would overflow count as too
    /// big, not as small.
    #[test]
    fn the_controllers_pictures_stay_within_their_memory() {
        let with = |sides: &[[u32; 2]]| -> Vec<model::Image> { sides.iter().map(|s| model::Image { size: *s, rgba: Vec::new() }).collect() };
        assert_eq!(picture_bytes(&with(&[])), 0);
        assert_eq!(picture_bytes(&with(&[[2, 3], [1, 1]])), 28, "four bytes a pixel");
        let big = picture_bytes(&with(&[[4096, 4096]; 4]));
        assert_eq!(big, MAX_PICTURE_BYTES, "four of the largest pictures a model may have");
        assert!(pictures_fit(0, big));
        assert!(!pictures_fit(1, big), "one byte past");
        assert!(pictures_fit(MAX_PICTURE_BYTES, 0), "no pictures always fit");
        assert_eq!(picture_bytes(&with(&[[u32::MAX, u32::MAX]; 16])), u64::MAX, "saturated, not wrapped");
        assert!(!pictures_fit(0, u64::MAX) && !pictures_fit(u64::MAX, 1));
    }

    /// Pictures too large together are shrunk until they fit, every model keeping its own, in
    /// their shape; ones that fit are kept as they are. Two Steam Frame controllers have 9 and 12
    /// pictures of 2048 a side: kept at 1024.
    #[test]
    fn the_controllers_pictures_are_shrunk_to_fit_together() {
        let blank = |side: u32| model::Image { size: [side, side], rgba: vec![0; (side * side * 4) as usize] };
        let with = |count: usize, side: u32| {
            let mut model = Model::default();
            model.images = (0..count).map(|_| blank(side)).collect();
            model
        };
        let mut frame = [with(9, 2048), with(12, 2048)];
        assert_eq!(fit_pictures(&mut frame), 1024);
        assert!(frame.iter().all(|m| m.images.iter().all(|i| i.size == [1024, 1024] && i.rgba.len() == 1024 * 1024 * 4)));
        assert!(pictures_fit(0, frame.iter().map(|m| picture_bytes(&m.images)).sum()));
        let mut small = [with(2, 256)];
        assert_eq!(fit_pictures(&mut small), model::KEPT_IMAGE_SIDE, "fits: nothing shrunk");
        assert_eq!(small[0].images[0].size, [256, 256]);
        let mut none: [Model; 0] = [];
        assert_eq!(fit_pictures(&mut none), model::KEPT_IMAGE_SIDE);
    }

    /// The controllers draw over the backdrop with the depth buffer every pipeline after it
    /// shares.
    #[test]
    fn the_controllers_depth_is_the_one_the_room_shares() {
        let state = depth_state(true, wgpu::CompareFunction::Less);
        assert_eq!((state.format, state.depth_write_enabled, state.depth_compare), (DEPTH, Some(true), Some(wgpu::CompareFunction::Less)));
        assert_eq!(depth_state(false, wgpu::CompareFunction::Always).depth_write_enabled, Some(false));
    }
}
