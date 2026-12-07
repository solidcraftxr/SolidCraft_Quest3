//! The design Origin as the standalone headset draws it (`ViewportState::headset_origin`).
//!
//! - **At rest** only the three axes through the origin and a dot on it: thin, solid from the
//!   origin to L on the panels' side, dotted past that and on the far side of the origin.
//! - **Open** (the right laser on the origin's centre region, `Vr`'s `origin_open`): three squares
//!   round the origin, each a plane (XY, XZ, YZ), grow out of it; one quarter of each is filled
//!   (the panel) so the three make the inside corner of a room (a floor and two walls meeting at
//!   the origin), with the plane's name in it. Each spans −L..L (L: [`WIDGET_L`] in the room,
//!   the same to the user whatever the model's scale); the view picks the whole square at that size
//!   (`ViewportState::headset_origin_half`), and
//!   only while open (`viewport::origin_planes`). The panel is in the octant [`OCTANT_X`]… (the
//!   positive one out of the box): its two outer edges solid; nearer (the square big enough to the
//!   eye, [`Widget::detail`]) the rest of the outline dashed too.
//! - **Lines** keep one width to the eye ([`AXIS_DEGREES`], [`OUTLINE_DEGREES`]) whatever the
//!   widget's size or distance: strips turned toward the head, as wide as that angle is there.
//! - **Shading.** The model's own recipe ([`lit`]), once a plane a frame, on the fills clearly
//!   and the outlines a little; the axes and the dot are not shaded.
//! - **Hover.** The plane a press would take turns to the hover colour (fill and outline), and
//!   with the dashed outline shown its other quarters fill faintly.
//!
//! Drawn as marks in two layers after the rest (`Vr`'s frame): the lines, writing depth, then the
//! see-through fills, the farthest first, writing none; both pulled toward the eye by a depth bias
//! so a model face, a sketch or a plane lying in an origin plane never fights them, and the fills
//! never fight the lines or the names lying on them.

use solidcraft_vr::marks::{self, Vertex};
use solidcraft_vr::room::Transform;

/// The octant the panels are in (the sign along X, Y and Z, live: below 0 the negative side):
/// out of the box the positive one, each panel the positive quarter of its plane, so the axes'
/// solid parts (always toward +X, +Y and +Z, as the window draws them) run along the panels'
/// edges. (1, −1, 1) puts the floor toward the user in a new design's first view.
const OCTANT_X: f64 = 1.0;
const OCTANT_Y: f64 = 1.0;
const OCTANT_Z: f64 = 1.0;

/// [`OCTANT_X`]… as signs.
fn octant() -> [f64; 3] {
    let sign = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
    [sign(solidcraft_vr::tune!(OCTANT_X)), sign(solidcraft_vr::tune!(OCTANT_Y)), sign(solidcraft_vr::tune!(OCTANT_Z))]
}

/// L: each axis's solid length and the panels' side, half a plane square's, in the room (metres):
/// it keeps its size to the user whatever the model's scale, as the sketch's origin does (twice
/// its arrows).
const WIDGET_L: f64 = 0.05;

/// L as live tuning has it, in the design's units for a model drawn `scale` metres to the
/// design's unit (`Transform::scale`), worked out each frame.
pub(crate) fn half(scale: f64) -> f64 {
    let room = solidcraft_vr::tune!(WIDGET_L).max(1e-4);
    if scale.is_finite() && scale > 1e-12 { room / scale } else { room * 1000.0 }
}

// Sizes as shares of L (half a square's side).
const CORNER_RADIUS: f64 = 0.25;
/// The panel's outer corner rounded as the other three (1), or sharp (0).
const PANEL_CORNER_ROUND: f64 = 1.0;
/// The origin's dot while the cursor snaps to it: this much bigger, in the hover colour.
const SNAP_GROW: f64 = 1.8;
const DASH: f64 = 0.1;
const GAP: f64 = 0.07;
/// How far each axis goes on dotted past the panel's edge, and on the far side of the origin, and
/// its dots and gaps.
const AXIS_PAST: f64 = 0.5;
const AXIS_BACK: f64 = 0.3;
const AXIS_DOT: f64 = 0.06;
const AXIS_DOT_GAP: f64 = 0.06;
/// The names: their height, and how far from both axes they are pinned.
const TEXT_HEIGHT: f64 = 0.22;
const TEXT_PAD: f64 = 0.08;

// Widths and sizes to the eye (degrees seen from the head), whatever the widget's size.
const AXIS_DEGREES: f64 = 0.12;
const OUTLINE_DEGREES: f64 = 0.1;
/// The origin's dot across, and its rim; at most this share of L across, so it never swallows a
/// small widget.
const DOT_DEGREES: f64 = 0.6;
const DOT_RIM_DEGREES: f64 = 0.1;
const DOT_MOST: f64 = 0.15;
/// A name is dropped (faded out) below this height to the eye.
const TEXT_LEAST_DEGREES: f64 = 0.5;

/// The panels' fill: how much of it covers what is behind (0 to 1); the outline's grey (a share
/// of the origin point's light grey); the dot's rim (a share of its fill).
const FILL_OPACITY: f64 = 0.4;
const OUTLINE_GREY: f64 = 0.62;
const DOT_RIM_SHADE: f64 = 0.55;

/// The shading, the model's own recipe (the view's shader, `lit_color` with its sky fill): a key
/// light tied to the viewer, an eye fill, and a sky fill growing as a face turns up, weighted as
/// the shader weighs them; evaluated once a plane a frame. How much of it the fill takes and the
/// outline takes (0: none, 1: all of it), and the least it may darken.
const KEY_WEIGHT: f64 = 0.41;
const SKY_WEIGHT: f64 = 0.66;
const EYE_WEIGHT: f64 = 0.2;
const FILL_GAIN: f64 = 1.0;
const LINE_GAIN: f64 = 0.3;
const SHADE_FLOOR: f64 = 0.35;

/// The hover: how long it eases in and out (seconds), how far the fill and outline go to the hover
/// colour (0 to 1), the hovered panel's opacity, and the other three quarters' faint fill.
const HOVER_SECONDS: f64 = 0.08;
const HOVER_MIX: f64 = 0.85;
const HOVER_OPACITY: f64 = 0.6;
const HOVER_GHOST: f64 = 0.15;

/// Opening and closing: how long the planes take to grow out (seconds, eased), how long the laser
/// may be off the widget before they close (seconds), the centre region the laser opens them on
/// (degrees round the origin seen from the controller), and, at 1, the planes open while the
/// design has no body and no sketch.
const OPEN_SECONDS: f64 = 0.18;
const CLOSE_AFTER_SECONDS: f64 = 0.5;
const CENTRE_DEGREES: f64 = 3.0;
const ORIGIN_OPEN_WHEN_EMPTY: f64 = 0.0;

/// The detail by size to the eye: L seen from the head past this angle (degrees) shows the dashed
/// outlines too, below it less this much again hides them (no flicker at the edge), fading over
/// this long (seconds).
const DETAIL_DEGREES: f64 = 6.0;
const DETAIL_HYSTERESIS: f64 = 1.0;
const DETAIL_SECONDS: f64 = 0.15;

/// The live tuning `Vr` reads (the module's own `tune!` keys).
pub(crate) fn hover_seconds() -> f64 {
    solidcraft_vr::tune!(HOVER_SECONDS).max(1e-3)
}
pub(crate) fn open_seconds() -> f64 {
    solidcraft_vr::tune!(OPEN_SECONDS).max(1e-3)
}
pub(crate) fn close_after_seconds() -> f64 {
    solidcraft_vr::tune!(CLOSE_AFTER_SECONDS).max(0.0)
}
pub(crate) fn centre_degrees() -> f64 {
    solidcraft_vr::tune!(CENTRE_DEGREES).clamp(0.1, 45.0)
}
pub(crate) fn open_when_empty() -> bool {
    solidcraft_vr::tune!(ORIGIN_OPEN_WHEN_EMPTY) > 0.5
}
pub(crate) fn detail_seconds() -> f64 {
    solidcraft_vr::tune!(DETAIL_SECONDS).max(1e-3)
}

/// Whether the widget, L (`half_room`, metres) seen from `head` at `origin` (the room), is near
/// enough for its dashed outlines: past [`DETAIL_DEGREES`] (or, `was` near, past it less
/// [`DETAIL_HYSTERESIS`]), and its dashes no shorter than twice the outline's width to the eye.
pub(crate) fn near(head: [f64; 3], origin: [f64; 3], half_room: f64, was: bool) -> bool {
    let away = crate::between(head, origin).max(1e-6);
    let angle = (half_room / away).atan().to_degrees();
    let threshold = solidcraft_vr::tune!(DETAIL_DEGREES) - if was { solidcraft_vr::tune!(DETAIL_HYSTERESIS) } else { 0.0 };
    let dash = (solidcraft_vr::tune!(DASH) * half_room / away).atan().to_degrees();
    angle >= threshold && dash >= 2.0 * solidcraft_vr::tune!(OUTLINE_DEGREES)
}

/// The three planes: their name as the view picks it, their panel's directions (its quarter is
/// where both run from 0 to L, the model's axes signed by [`octant`]), and their name's words
/// (which way those stand is the room's: [`up_scores`]).
struct Plane {
    name: &'static str,
    u: [f64; 3],
    v: [f64; 3],
    words: &'static str,
}

fn planes() -> [Plane; 3] {
    let [sx, sy, sz] = octant();
    [
        Plane { name: "XY", u: [sx, 0.0, 0.0], v: [0.0, sy, 0.0], words: "vr.plane_base" },
        Plane { name: "XZ", u: [sx, 0.0, 0.0], v: [0.0, 0.0, sz], words: "vr.plane_front" },
        Plane { name: "YZ", u: [0.0, sy, 0.0], v: [0.0, 0.0, sz], words: "vr.plane_side" },
    ]
}

/// The planes' names in the order the widget keeps them (its hover, its names' slots).
pub(crate) const NAMES: [&str; 3] = ["XY", "XZ", "YZ"];

/// What a frame draws the widget from.
pub(crate) struct Widget<'a> {
    /// Where the model is in the room.
    pub transform: &'a Transform,
    pub head: [f64; 3],
    /// L: half a square's side (the design's units).
    pub half: f64,
    /// Which planes are shown, open or not ([`NAMES`] order).
    pub shown: [bool; 3],
    /// How far each is hovered (0 to 1, eased; [`NAMES`] order).
    pub hover: [f64; 3],
    /// How far each plane is open (0 to 1, eased; [`NAMES`] order).
    pub open: [f64; 3],
    /// The plane selected (its whole square in the hover's look), and whether the cursor snaps to
    /// the origin on it.
    pub selected: Option<usize>,
    pub snap: bool,
    /// Each name ([`NAMES`] order): which way is its up ([`up_scores`]' order: +u, −u, +v, −v of
    /// its panel), and how much of it shows as that changes (0 to 1).
    pub ups: [(usize, f64); 3],
    /// How far the dashed outlines show (0 to 1, eased: [`near`]).
    pub detail: f64,
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    a.map(|v| v * s)
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let l = dot(a, a).sqrt();
    (l.is_finite() && l > 1e-12).then(|| scale(a, 1.0 / l))
}
fn mix(a: [f32; 3], b: [f32; 3], t: f64) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0) as f32;
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A colour in linear light.
fn linear(c: egui::Color32) -> [f32; 3] {
    let l = egui::Rgba::from(c);
    [l.r(), l.g(), l.b()]
}

/// Half the width a line `degrees` wide to the eye has at `at` seen from `head` (metres).
fn half_width(head: [f64; 3], at: [f64; 3], degrees: f64) -> f64 {
    crate::between(head, at) * (degrees.max(0.0) * 0.5).to_radians().tan()
}

/// The square's outline in its own plane (`a` along u, `b` along v, the design's units): the
/// panel's two solid edges (with the sharp corner), then the rest round the three rounded corners.
fn outline(half: f64) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
    let l = half;
    let r = (solidcraft_vr::tune!(CORNER_RADIUS) * l).clamp(0.0, l);
    let arc = |centre: [f64; 2], from: f64, out: &mut Vec<[f64; 2]>| {
        const PIECES: usize = 8;
        for k in 0..=PIECES {
            let angle = (from - 90.0 * k as f64 / PIECES as f64).to_radians();
            out.push([centre[0] + r * angle.cos(), centre[1] + r * angle.sin()]);
        }
    };
    // The panel's outer corner, rounded as the others ([`PANEL_CORNER_ROUND`]) or sharp.
    let solid = if solidcraft_vr::tune!(PANEL_CORNER_ROUND) > 0.5 {
        let mut solid = vec![[0.0, l]];
        arc([l - r, l - r], 90.0, &mut solid);
        solid.push([l, 0.0]);
        solid
    } else {
        vec![[0.0, l], [l, l], [l, 0.0]]
    };
    let mut dashed = vec![[l, 0.0]];
    arc([l - r, -l + r], 0.0, &mut dashed);
    arc([-l + r, -l + r], -90.0, &mut dashed);
    arc([-l + r, l - r], 180.0, &mut dashed);
    dashed.push([0.0, l]);
    (solid, dashed)
}

/// The path through `points` cut into dashes `dash` long with `gap` between.
fn dashes(points: &[[f64; 3]], dash: f64, gap: f64) -> Vec<[[f64; 3]; 2]> {
    let (dash, gap) = (dash.max(1e-9), gap.max(0.0));
    let period = dash + gap;
    let mut out = Vec::new();
    let mut phase = 0.0;
    for w in points.windows(2) {
        let [a, b] = [w[0], w[1]];
        let length = dot(sub(b, a), sub(b, a)).sqrt();
        if !(length.is_finite() && length > 1e-12) {
            continue;
        }
        let at = |d: f64| add(a, scale(sub(b, a), d / length));
        let mut d = 0.0;
        while d < length {
            let left = if phase < dash { dash - phase } else { period - phase };
            let step = left.min(length - d).max(1e-12);
            if phase < dash {
                out.push([at(d), at(d + step)]);
            }
            d += step;
            phase = (phase + step) % period;
        }
    }
    out
}

/// A line from `a` to `b` (the room) turned toward `head`, `degrees` wide to the eye there.
fn strip(out: &mut Vec<Vertex>, head: [f64; 3], a: [f64; 3], b: [f64; 3], degrees: f64, colour: [f32; 3]) {
    let middle = scale(add(a, b), 0.5);
    marks::line(out, a, b, sub(head, middle), half_width(head, middle, degrees), colour);
}

/// A triangle seen from both sides.
fn triangle(out: &mut Vec<Vertex>, p: [[f64; 3]; 3], colour: [f32; 4]) {
    for i in [0, 1, 2, 0, 2, 1] {
        if let Some(at) = p.get(i) {
            out.push(Vertex { position: at.map(|v| v as f32), colour });
        }
    }
}

/// The brightness of a plane (its `normal`, the design's directions) as the model's shader lights
/// a face: seen along `view` (from the widget's origin to the head, one for both eyes), the room's
/// `up` (the design's directions): the key light (`v·0.8 + (−0.3, 0.2, 0.6)`), the eye fill (n·v)
/// and the sky fill (from 0.18 facing down to 0.42 facing up), weighted as the shader weighs them.
fn lit(normal: [f64; 3], view: [f64; 3], up: [f64; 3]) -> f64 {
    let n = if dot(normal, view) < 0.0 { scale(normal, -1.0) } else { normal };
    let key = unit(add(scale(view, 0.8), [-0.3, 0.2, 0.6])).unwrap_or(view);
    let diff = dot(n, key).max(0.0);
    let eye = dot(n, view).max(0.0);
    let facing_up = dot(n, up) * 0.5 + 0.5;
    let sky = 0.18 + (0.42 - 0.18) * facing_up;
    solidcraft_vr::tune!(KEY_WEIGHT) * diff + solidcraft_vr::tune!(SKY_WEIGHT) * sky + solidcraft_vr::tune!(EYE_WEIGHT) * eye
}

/// The most vertices each of [`vertices`]' layers makes.
pub(crate) const MAX_LINES: usize = 3 * (2 + 80) * 12 + 3 * 40 * 12 + 2 * 24 * 6;
pub(crate) const MAX_FILLS: usize = 3 * 16 * 6 + 3 * 40 * 6;

/// The widget's marks in two layers: the lines (the axes, the dot and, open, the outlines), and
/// the see-through fills (open), the farthest first.
pub(crate) fn vertices(w: &Widget<'_>) -> (Vec<Vertex>, Vec<Vertex>) {
    let (mut lines, mut fill_out) = (Vec::new(), Vec::new());
    let t = w.transform;
    let l = w.half;
    if !(l.is_finite() && l > 0.0) || !w.shown.iter().any(|s| *s) {
        return (lines, fill_out);
    }
    let tokens = solidcraft_theme::Tokens::get();
    let room = |p: [f64; 3]| t.apply(p);
    let room_l = l * t.scale;
    let origin = room([0.0; 3]);
    // The axes, each toward its positive side as the window draws them: solid from the origin to
    // L, dotted past it, and a short dotted tail behind the origin (along the whole panel edge
    // where a panel lies on the negative side); one width to the eye.
    let axis_degrees = solidcraft_vr::tune!(AXIS_DEGREES);
    let (dot_len, dot_gap) = (solidcraft_vr::tune!(AXIS_DOT) * l, solidcraft_vr::tune!(AXIS_DOT_GAP) * l);
    let signs = octant();
    for (k, colour) in [tokens.axis_x, tokens.axis_y, tokens.axis_z].into_iter().enumerate() {
        let mut dir = [0.0; 3];
        if let Some(d) = dir.get_mut(k) {
            *d = 1.0;
        }
        let colour = linear(colour);
        strip(&mut lines, w.head, origin, room(scale(dir, l)), axis_degrees, colour);
        let along = |from: f64, to: f64| vec![room(scale(dir, from)), room(scale(dir, to))];
        let back = if signs.get(k).copied().unwrap_or(1.0) < 0.0 { 1.0 } else { solidcraft_vr::tune!(AXIS_BACK) };
        for path in [along(l + dot_gap, l * (1.0 + solidcraft_vr::tune!(AXIS_PAST))), along(-dot_gap, -l * back)] {
            for [a, b] in dashes(&path, dot_len * t.scale, dot_gap * t.scale) {
                strip(&mut lines, w.head, a, b, axis_degrees, colour);
            }
        }
    }
    // The origin's dot: a light grey disc with a darker rim, facing the head, one size to the eye
    // (at most a share of L).
    if let Some(toward) = unit(sub(w.head, origin)) {
        let side = unit(cross(toward, [0.0, 1.0, 0.0])).or_else(|| unit(cross(toward, [1.0, 0.0, 0.0])));
        if let Some(side) = side {
            let up = cross(side, toward);
            // Snapped to (a plane selected, the cursor on the origin): bigger, in the hover colour.
            let radius = dot_radius(w.head, origin, room_l, w.snap);
            let rim = half_width(w.head, origin, solidcraft_vr::tune!(DOT_RIM_DEGREES) * 2.0).min(radius);
            const PIECES: usize = 24;
            let ring = |r: f64, k: usize| {
                let angle = std::f64::consts::TAU * k as f64 / PIECES as f64;
                add(origin, add(scale(side, r * angle.cos()), scale(up, r * angle.sin())))
            };
            let light = if w.snap { linear(tokens.origin_plane_hover) } else { linear(tokens.origin_point) };
            let dark = light.map(|v| v * solidcraft_vr::tune!(DOT_RIM_SHADE) as f32);
            for k in 0..PIECES {
                triangle(&mut lines, [origin, ring(radius - rim, k), ring(radius - rim, k + 1)], [light[0], light[1], light[2], 1.0]);
                triangle(&mut lines, [ring(radius - rim, k), ring(radius, k), ring(radius, k + 1)], [dark[0], dark[1], dark[2], 1.0]);
                triangle(&mut lines, [ring(radius - rim, k), ring(radius, k + 1), ring(radius - rim, k + 1)], [dark[0], dark[1], dark[2], 1.0]);
            }
        }
    }
    // The planes, open: each grown out of the origin by its opening's share.
    if w.open.iter().all(|o| smooth(*o) <= 0.001) {
        lines.truncate(MAX_LINES);
        return (lines, fill_out);
    }
    let grey = linear(tokens.origin_point).map(|c| c * solidcraft_vr::tune!(OUTLINE_GREY) as f32);
    let fill = linear(tokens.origin_plane);
    let hover_colour = linear(tokens.origin_plane_hover);
    let (solid, dashed) = outline(l);
    let outline_degrees = solidcraft_vr::tune!(OUTLINE_DEGREES);
    let detail = w.detail.clamp(0.0, 1.0);
    let view = unit(t.to_model(w.head)).unwrap_or([0.0, 0.0, 1.0]);
    let up = unit(t.direction_to_model([0.0, 1.0, 0.0])).unwrap_or([0.0, 0.0, 1.0]);
    let floor = solidcraft_vr::tune!(SHADE_FLOOR).clamp(0.0, 1.0);
    let mut fills: Vec<(f64, Vec<Vertex>)> = Vec::new();
    for (k, ((plane, shown), hover)) in planes().iter().zip(w.shown).zip(w.hover).enumerate() {
        let open = smooth(w.open.get(k).copied().unwrap_or(0.0));
        if !shown || open <= 0.001 {
            continue;
        }
        // The selected plane: its whole square in the hover's look.
        let chosen = w.selected == Some(k);
        let hover = if chosen { 1.0 } else { hover };
        let detail = if chosen { 1.0 } else { detail };
        let at = |plane: &Plane, ab: [f64; 2]| add(scale(plane.u, ab[0] * open), scale(plane.v, ab[1] * open));
        let centre = room(at(plane, [0.5 * l, 0.5 * l]));
        let light = lit(cross(plane.u, plane.v), view, up).max(floor);
        let gain = |g: f64| (1.0 + (light - 1.0) * g.clamp(0.0, 1.0)) as f32;
        let hover = hover.clamp(0.0, 1.0);
        let hover_mix = hover * solidcraft_vr::tune!(HOVER_MIX);
        // The outline: one grey, a little lit; then to the hover colour while hovered.
        let line = mix(grey.map(|c| c * gain(solidcraft_vr::tune!(LINE_GAIN))), hover_colour, hover_mix);
        for pair in solid.windows(2) {
            strip(&mut lines, w.head, room(at(plane, pair[0])), room(at(plane, pair[1])), outline_degrees, line);
        }
        let path: Vec<[f64; 3]> = dashed.iter().map(|ab| room(at(plane, *ab))).collect();
        // Nearer, the dashed rest of the outline (its width eased in with the detail).
        if detail > 0.01 {
            for [a, b] in dashes(&path, solidcraft_vr::tune!(DASH) * room_l * open, solidcraft_vr::tune!(GAP) * room_l * open) {
                strip(&mut lines, w.head, a, b, outline_degrees * detail, line);
            }
        }
        // The fill: the panel, lit, then to the hover colour while hovered; with the dashed
        // outline shown, the other quarters faintly while hovered.
        let [r, g, b] = mix(fill.map(|c| (c * gain(solidcraft_vr::tune!(FILL_GAIN))).min(1.0)), hover_colour, hover_mix);
        let opacity = (solidcraft_vr::tune!(FILL_OPACITY) + (solidcraft_vr::tune!(HOVER_OPACITY) - solidcraft_vr::tune!(FILL_OPACITY)) * hover) * open;
        let mut panel = Vec::new();
        // The panel: a fan from the origin round its outer edges (the solid outline's path, its
        // corner rounded or sharp).
        let colour = [r, g, b, opacity.clamp(0.0, 1.0) as f32];
        let inner = room([0.0; 3]);
        let edge: Vec<[f64; 3]> = std::iter::once([l, 0.0]).chain(solid.iter().rev().copied()).map(|ab| room(at(plane, ab))).collect();
        for pair in edge.windows(2) {
            triangle(&mut panel, [inner, pair[0], pair[1]], colour);
        }
        let ghost = hover * solidcraft_vr::tune!(HOVER_GHOST) * detail * open;
        if ghost > 0.002 {
            let colour = [r, g, b, ghost.clamp(0.0, 1.0) as f32];
            for pair in path.windows(2) {
                triangle(&mut panel, [origin, pair[0], pair[1]], colour);
            }
        }
        fills.push((crate::between(w.head, centre), panel));
    }
    fills.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, panel) in fills {
        fill_out.extend(panel);
    }
    lines.truncate(MAX_LINES);
    fill_out.truncate(MAX_FILLS);
    (lines, fill_out)
}

/// A plane's name lying in its panel: its words (in capitals), where its board's middle is, the
/// board's right and up (the room), its height (metres), whether the words end at its right, and
/// how much of it shows (0 to 1).
pub(crate) struct Label {
    pub words: String,
    pub at: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub height: f64,
    pub right_aligned: bool,
    pub shows: f64,
}

/// The names in their panels ([`NAMES`] order, none for a plane not shown or not open): pinned
/// near the origin, [`TEXT_PAD`] from both axes, growing away from it; read from the panel's side
/// the head is on, never mirrored (seen from behind, they read the other way, the other end
/// pinned); a hair toward the head off the panel (a share of the distance, never seen as a gap);
/// fading in at the end of the opening, and out below [`TEXT_LEAST_DEGREES`] to the eye.
/// `share`: the words' height in the board's (the look's font in its picture).
pub(crate) fn labels(w: &Widget<'_>, share: f64) -> [Option<Label>; 3] {
    let t = w.transform;
    let l = w.half;
    let room_l = l * t.scale;
    let share = if share.is_finite() && share > 0.0 { share } else { 0.5 };
    planes().map(|plane| {
        let k = NAMES.iter().position(|n| *n == plane.name)?;
        let open = smooth(w.open.get(k).copied().unwrap_or(0.0));
        let appear = ((open - 0.7) / 0.3).clamp(0.0, 1.0);
        if !w.shown.get(k).copied().unwrap_or(false) || !(l.is_finite() && l > 0.0) || appear <= 0.0 {
            return None;
        }
        let pad = solidcraft_vr::tune!(TEXT_PAD) * l;
        let pin_model = add(scale(plane.u, pad), scale(plane.v, pad));
        let pin = t.apply(pin_model);
        let room_dir = |d: [f64; 3]| unit(sub(t.apply(add(pin_model, d)), pin));
        let text = solidcraft_vr::tune!(TEXT_HEIGHT) * room_l;
        let away = crate::between(w.head, pin).max(1e-6);
        let seen = (text / away).atan().to_degrees();
        let least = solidcraft_vr::tune!(TEXT_LEAST_DEGREES);
        let readable = ((seen - least) / (least * 0.3).max(1e-6)).clamp(0.0, 1.0);
        let shows = appear * readable;
        if shows <= 0.01 {
            return None;
        }
        let height = text / share;
        let width = height * 8.0;
        // Its up: the panel's direction (with its sign) that looks most up to the user, the room's
        // up seen across the line of sight ([`up_scores`], chosen with hysteresis by the caller);
        // its reading the other direction, signed so it is not mirrored from the side seen.
        let (choice, fade) = w.ups.get(k).copied().unwrap_or((2, 1.0));
        let dirs = [plane.u, scale(plane.u, -1.0), plane.v, scale(plane.v, -1.0)];
        let stands = room_dir(*dirs.get(choice)?)?;
        let mut reads = room_dir(if choice < 2 { plane.v } else { plane.u })?;
        let shows = shows * fade.clamp(0.0, 1.0);
        // The words' near edge on the pin: their bottom where their up runs into the panel (away
        // from the origin), else their top, hanging into it.
        let across = if choice % 2 == 0 { text * 0.5 } else { -text * 0.5 };
        // Reading into the panel: their start on the pin; mirrored for the side seen, they read
        // toward the origin, their end on the pin.
        let mut right_aligned = false;
        if dot(cross(reads, stands), sub(w.head, pin)) < 0.0 {
            reads = scale(reads, -1.0);
            right_aligned = true;
        }
        let along = if right_aligned { -width * 0.5 } else { width * 0.5 };
        let lift = unit(sub(w.head, pin)).map_or([0.0; 3], |toward| scale(toward, away * 0.002));
        let at = add(add(add(pin, scale(reads, along)), scale(stands, across)), lift);
        Some(Label {
            words: solidcraft_ui_text::tr(plane.words).to_uppercase(),
            at,
            right: reads,
            up: stands,
            height,
            right_aligned,
            shows,
        })
    })
}

/// The axes' letters: their height to the eye (degrees), how far past the end of each axis's
/// dotted extension they stand (a share of L), and, at 1, only while the planes are open (else
/// whenever the widget is near enough for its dashed outlines, [`near`], fading with them).
const XYZ_DEGREES: f64 = 0.9;
const XYZ_GAP: f64 = 0.12;
const XYZ_NEEDS_OPEN: f64 = 0.0;

/// One axis's letter: what it says, where its board's middle stands and which way its right and
/// up run (facing the head, upright, never mirrored), its board's height, its colour (sRGB) and
/// how much of it shows.
pub(crate) struct AxisLetter {
    pub letter: &'static str,
    pub at: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub height: f64,
    pub colour: [u8; 3],
    pub shows: f64,
}

/// The letters X, Y and Z just past the positive end of each axis's dotted extension, in the
/// axis's colour, one size to the eye: shown as the dashed outlines are (`w.detail`), and with
/// [`XYZ_NEEDS_OPEN`] only while the planes are open. `share`: the letters' height in the board's.
pub(crate) fn axis_letters(w: &Widget<'_>, share: f64) -> [Option<AxisLetter>; 3] {
    let t = w.transform;
    let l = w.half;
    let share = if share.is_finite() && share > 0.0 { share } else { 0.5 };
    let tokens = solidcraft_theme::Tokens::get();
    let open = w.open.iter().copied().fold(0.0_f64, f64::max);
    let gate = if solidcraft_vr::tune!(XYZ_NEEDS_OPEN) > 0.5 { smooth(open) } else { 1.0 };
    let shows = w.detail.clamp(0.0, 1.0) * gate;
    let colours = [tokens.axis_x, tokens.axis_y, tokens.axis_z];
    std::array::from_fn(|k| {
        if shows <= 0.01 || !(l.is_finite() && l > 0.0) || !w.shown.iter().any(|s| *s) {
            return None;
        }
        let mut dir = [0.0; 3];
        *dir.get_mut(k)? = 1.0;
        let tip = t.apply(scale(dir, l * (1.0 + solidcraft_vr::tune!(AXIS_PAST) + solidcraft_vr::tune!(XYZ_GAP))));
        let toward = unit(sub(w.head, tip))?;
        let right = unit(cross([0.0, 1.0, 0.0], toward)).or_else(|| unit(cross([0.0, 0.0, 1.0], toward)))?;
        let up = cross(toward, right);
        let away = crate::between(w.head, tip).max(1e-6);
        let text = away * solidcraft_vr::tune!(XYZ_DEGREES).max(0.05).to_radians().tan();
        let height = text / share;
        // The board is wide and its letters start a little in from its left: the board's middle
        // set so the letter's middle stands at the point.
        let width = height * 8.0;
        let pad = height * 0.3 * share;
        let along = width * 0.5 - pad - text * 0.3;
        let lift = scale(toward, away * 0.002);
        let at = add(add(tip, scale(right, along)), lift);
        let c = colours.get(k)?;
        Some(AxisLetter { letter: ["X", "Y", "Z"].get(k)?, at, right, up, height, colour: [c.r(), c.g(), c.b()], shows })
    })
}

/// For each plane's name ([`NAMES`] order), how "up" each of its panel's directions (+u, −u, +v,
/// −v: its quarter runs along +u and +v) looks to the user at `head`, the model placed by
/// `transform` and L `half` (the design's units): along the room's up seen across the line of
/// sight from the head to the name's pin (`up − (up·s)s`). The name stands up along the best, so
/// a wall-like panel reads level with gravity however the model is turned, and a floor-like one
/// with its top away from the user. The room's up, not the head's: rolling the head flips
/// nothing. `None` for a name looked at straight down or up.
pub(crate) fn up_scores(transform: &Transform, head: [f64; 3], half: f64) -> [Option<[f64; 4]>; 3] {
    let origin = transform.apply([0.0; 3]);
    let pad = solidcraft_vr::tune!(TEXT_PAD) * half;
    planes().map(|plane| {
        let pin = transform.apply(add(scale(plane.u, pad), scale(plane.v, pad)));
        let s = unit(sub(pin, head))?;
        let up = [0.0, 1.0, 0.0];
        let seen_up = unit(sub(up, scale(s, dot(up, s))))?;
        let dir = |d: [f64; 3]| unit(sub(transform.apply(d), origin)).map_or(0.0, |d| dot(d, seen_up));
        Some([dir(plane.u), dir(scale(plane.u, -1.0)), dir(plane.v), dir(scale(plane.v, -1.0))])
    })
}

/// How long a name takes to fade out and in again as its up changes (seconds), and how much
/// better another up must look before it does (hysteresis).
const UP_FADE_SECONDS: f64 = 0.15;
const UP_SWITCH_MARGIN: f64 = 0.2;

/// The live tuning `Vr` reads for the names' ups.
pub(crate) fn up_fade_seconds() -> f64 {
    solidcraft_vr::tune!(UP_FADE_SECONDS).max(1e-3)
}
pub(crate) fn up_switch_margin() -> f64 {
    solidcraft_vr::tune!(UP_SWITCH_MARGIN).max(0.0)
}

/// The axis across plane `k` ([`NAMES`] order): Z for XY, Y for XZ, X for YZ.
fn across(k: usize) -> usize {
    match k {
        0 => 2,
        1 => 1,
        _ => 0,
    }
}

/// Plane `k`'s normal ([`NAMES`] order; the design's directions).
pub(crate) fn normal(k: usize) -> [f64; 3] {
    let mut n = [0.0; 3];
    if let Some(v) = n.get_mut(across(k)) {
        *v = 1.0;
    }
    n
}

/// Where the ray from `from` along `way` (the design) meets plane `k` ([`NAMES`] order), ahead
/// of it, however far from the origin: the plane goes on past its square. `None` for a ray along
/// the plane or away from it.
pub(crate) fn on_plane(k: usize, from: [f64; 3], way: [f64; 3]) -> Option<[f64; 3]> {
    let n = across(k);
    let (o, d) = (from.get(n).copied()?, way.get(n).copied()?);
    if d.abs() < 1e-12 {
        return None;
    }
    let t = -o / d;
    if !(t.is_finite() && t > 0.0) {
        return None;
    }
    let at = add(from, scale(way, t));
    at.iter().all(|v| v.is_finite()).then_some(at)
}

/// Where the ray from `from` along `way` (the design) meets plane `k` ([`NAMES`] order) within its
/// square (−`half`..`half` on its two axes), ahead of it; `None` off the square.
pub(crate) fn on_square(k: usize, from: [f64; 3], way: [f64; 3], half: f64) -> Option<[f64; 3]> {
    let n = across(k);
    let at = on_plane(k, from, way)?;
    let inside = (0..3).filter(|i| *i != n).all(|i| at.get(i).is_some_and(|v| v.abs() <= half));
    inside.then_some(at)
}

/// How near the origin the right laser opens the planes: as a share of L, the laser's own
/// distance from the origin (anywhere over the solid axes' reach at 1). Separate from the centre
/// region ([`CENTRE_DEGREES`]: the snap to the origin and the click at the centre).
const OPEN_REACH: f64 = 1.0;

/// Whether the ray from `from` along `way` (the room) passes within [`OPEN_REACH`] of L
/// (`half_room`, metres) of `origin` (the room), ahead of it: the laser's distance from the origin.
pub(crate) fn opens(from: [f64; 3], way: [f64; 3], origin: [f64; 3], half_room: f64) -> bool {
    let Some(way) = unit(way) else { return false };
    let to = sub(origin, from);
    let along = dot(to, way);
    let off = sub(to, scale(way, along));
    along > 0.0 && dot(off, off).sqrt() <= solidcraft_vr::tune!(OPEN_REACH).max(0.0) * half_room
}

/// The origin's dot as a laser stops on it: a ball round the origin of the dot's drawn radius
/// times this, so a laser on the dot, or just off its rim, ends on it.
const DOT_HIT: f64 = 1.3;

/// The origin's dot's radius as drawn (the room, metres): [`DOT_DEGREES`] across seen from `head`
/// at `origin` (one size to the eye), at most [`DOT_MOST`] of L (`room_l`, metres) across, and
/// [`SNAP_GROW`] times that while the cursor snaps to it (`snap`).
pub(crate) fn dot_radius(head: [f64; 3], origin: [f64; 3], room_l: f64, snap: bool) -> f64 {
    let grow = if snap { solidcraft_vr::tune!(SNAP_GROW).max(1.0) } else { 1.0 };
    half_width(head, origin, solidcraft_vr::tune!(DOT_DEGREES)).min(solidcraft_vr::tune!(DOT_MOST) * room_l * 0.5) * grow
}

/// How far along the ray from `from` along `way` (the room) it meets the ball round `origin` of
/// the dot's drawn `radius` (metres) times [`DOT_HIT`]: its near surface, ahead of `from` (`from`
/// inside it, where it is). `None` where the ray passes by, or the ball is behind.
pub(crate) fn dot_stop(from: [f64; 3], way: [f64; 3], origin: [f64; 3], radius: f64) -> Option<f64> {
    let way = unit(way)?;
    let r = radius * solidcraft_vr::tune!(DOT_HIT).max(0.0);
    if !(r.is_finite() && r > 0.0) {
        return None;
    }
    let to = sub(origin, from);
    let along = dot(to, way);
    let off2 = dot(to, to) - along * along;
    let inside = r * r - off2;
    if !(inside.is_finite() && inside >= 0.0) {
        return None;
    }
    let near = along - inside.sqrt();
    let stop = if near > 0.0 { near } else { along + inside.sqrt() };
    (stop.is_finite() && stop > 0.0).then_some(near.max(0.0))
}

/// Whether the ray from `from` along `way` (the room) passes within the centre region round
/// `origin` (the room): [`CENTRE_DEGREES`] seen from `from`.
pub(crate) fn on_centre(from: [f64; 3], way: [f64; 3], origin: [f64; 3]) -> bool {
    let (Some(way), Some(to)) = (unit(way), unit(sub(origin, from))) else { return false };
    dot(way, to) >= centre_degrees().to_radians().cos()
}
