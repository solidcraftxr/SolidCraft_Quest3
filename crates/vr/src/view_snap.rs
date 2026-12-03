//! The model turned to a standard view in front of the user's face (the right stick, with nothing
//! selected and nothing else using it): the view's side of the model square to the head's gaze,
//! at a chosen distance, gliding there quickly along the shortest turn.

use solidcraft_xr::view::Pose;

use crate::room::Transform;
use crate::vector::{add, cross, dot, finite, scale, sub, turn, unit};

/// How long the glide to a view takes (seconds).
pub const VIEW_SNAP_SECONDS: f64 = 0.2;

/// How the model lands on its anchor ([`anchor`]): 0 keeps its size; 1 resizes it so its bounding
/// sphere fills [`VIEW_SNAP_ANGLE_DEGREES`] across at the anchor's distance.
pub const VIEW_SNAP_FIT: f64 = 0.0;

/// How much of the view the model's bounding sphere fills across when resized (degrees).
pub const VIEW_SNAP_ANGLE_DEGREES: f64 = 35.0;

/// A standard view: the model's directions that run along the paper's right (`x`) and up (`y`),
/// the side seen being `x × y` (toward the viewer), as SolidCraft's named views have them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewBasis {
    pub x: [f64; 3],
    pub y: [f64; 3],
}

/// The bounding sphere's radius of the box `bounds` (model units): half its diagonal.
pub fn radius(bounds: [[f64; 3]; 2]) -> f64 {
    let half = scale(sub(bounds[1], bounds[0]), 0.5);
    dot(half, half).sqrt()
}

/// Where a standard view puts the model's middle (the room): `distance` (metres) from the head
/// along its gaze (`head`: its pose; pitch kept, roll left out), turned down by `below_degrees`
/// about the gaze's level right, so the model sits a little under the eye line. `None` for a head
/// or a distance that is no such thing.
pub fn anchor(head: &Pose, below_degrees: f64, distance: f64) -> Option<[f64; 3]> {
    if !(distance.is_finite() && below_degrees.is_finite()) {
        return None;
    }
    let [_, head_up, back] = head.axes()?;
    let forward = scale(back, -1.0);
    // The gaze's right, level: from the room's up, or (looking straight up or down) the head's.
    let right = unit(cross(forward, [0.0, 1.0, 0.0])).or_else(|| unit(cross(forward, head_up)))?;
    let up = cross(right, forward);
    let (s, c) = below_degrees.clamp(-89.0, 89.0).to_radians().sin_cos();
    let way = unit(sub(scale(forward, c), scale(up, s)))?;
    let at = add(head.position, scale(way, distance.max(0.0)));
    finite(at).then_some(at)
}

/// The model placed for `view` with its box's middle (`bounds`, model units) on `anchor` (the
/// room), seen from the head at `head`: square to the line from the head to the anchor (the
/// room's up settles the model upright), the view's right along that line's level right, its up
/// square to the line, its seen side toward the face. Its size kept as `current` has it; or, with
/// [`VIEW_SNAP_FIT`] on, resized so its bounding sphere fills [`VIEW_SNAP_ANGLE_DEGREES`] at the
/// anchor's distance. Every view turns the model about the same middle, so one anchor turns it in
/// place. `None` for a head, a view or a box that is no such thing.
pub fn target(current: &Transform, bounds: [[f64; 3]; 2], view: ViewBasis, head: [f64; 3], anchor: [f64; 3]) -> Option<Transform> {
    let [lo, hi] = bounds;
    if !(finite(lo) && finite(hi) && finite(head) && finite(anchor)) {
        return None;
    }
    let forward = unit(sub(anchor, head))?;
    // The line's right, level: from the room's up, or (straight up or down) any across it.
    let right = unit(cross(forward, [0.0, 1.0, 0.0])).or_else(|| unit(cross(forward, [1.0, 0.0, 0.0])))?;
    let up = cross(right, forward);
    let (x, y) = (unit(view.x)?, unit(view.y)?);
    let seen = cross(x, y);
    // Model direction e_k to the room: its parts along the view's right, up and seen side go to
    // the line's right, up and back toward the face.
    let axes = [0, 1, 2].map(|k| add(add(scale(right, x[k]), scale(up, y[k])), scale(forward, -seen[k])));
    let middle = scale(add(lo, hi), 0.5);
    let s = if crate::tune!(VIEW_SNAP_FIT) > 0.5 {
        let r = radius(bounds);
        let angle = crate::tune!(VIEW_SNAP_ANGLE_DEGREES).clamp(1.0, 170.0).to_radians();
        let away = dot(sub(anchor, head), forward).max(0.05);
        if r > 0.0 { away * (angle * 0.5).tan() / r } else { current.scale }
    } else {
        current.scale
    };
    Transform { axes, scale: s, translation: sub(anchor, scale(turn(&axes, middle), s)), pivot: current.pivot }.tidy()
}

/// The model gliding to a view: from where it was to where the view puts it, turning along the
/// shortest way about its middle (`middle`, model units), over [`VIEW_SNAP_SECONDS`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    from: Transform,
    to: Transform,
    middle: [f64; 3],
    time: f64,
}

impl Glide {
    /// A glide from `from` to `to`, turning about `middle` (model units).
    pub fn new(from: Transform, to: Transform, middle: [f64; 3]) -> Glide {
        Glide { from, to, middle, time: 0.0 }
    }

    /// `dt` seconds on: where the model is now, and whether the glide is over.
    pub fn step(&mut self, dt: f64) -> (Option<Transform>, bool) {
        if dt.is_finite() {
            self.time += dt.max(0.0);
        }
        let t = (self.time / crate::tune!(VIEW_SNAP_SECONDS).max(0.01)).clamp(0.0, 1.0);
        let e = t * t * (3.0 - 2.0 * t);
        let (Some(q0), Some(q1)) = (quat_of(&self.from.axes), quat_of(&self.to.axes)) else { return (Some(self.to), true) };
        let axes = axes_of(slerp(q0, q1, e));
        let s = self.from.scale + (self.to.scale - self.from.scale) * e;
        let (a, b) = (self.from.apply(self.middle), self.to.apply(self.middle));
        let at = add(a, scale(sub(b, a), e));
        let now = Transform { axes, scale: s, translation: sub(at, scale(turn(&axes, self.middle), s)), pivot: self.to.pivot }.tidy();
        (now, t >= 1.0)
    }
}

/// The turn whose matrix has these columns, as a quaternion (x, y, z, w).
fn quat_of(m: &[[f64; 3]; 3]) -> Option<[f64; 4]> {
    // m[c][r]: column c, row r.
    let at = |r: usize, c: usize| m[c][r];
    let trace = at(0, 0) + at(1, 1) + at(2, 2);
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [(at(2, 1) - at(1, 2)) / s, (at(0, 2) - at(2, 0)) / s, (at(1, 0) - at(0, 1)) / s, 0.25 * s]
    } else if at(0, 0) > at(1, 1) && at(0, 0) > at(2, 2) {
        let s = (1.0 + at(0, 0) - at(1, 1) - at(2, 2)).sqrt() * 2.0;
        [0.25 * s, (at(0, 1) + at(1, 0)) / s, (at(0, 2) + at(2, 0)) / s, (at(2, 1) - at(1, 2)) / s]
    } else if at(1, 1) > at(2, 2) {
        let s = (1.0 + at(1, 1) - at(0, 0) - at(2, 2)).sqrt() * 2.0;
        [(at(0, 1) + at(1, 0)) / s, 0.25 * s, (at(1, 2) + at(2, 1)) / s, (at(0, 2) - at(2, 0)) / s]
    } else {
        let s = (1.0 + at(2, 2) - at(0, 0) - at(1, 1)).sqrt() * 2.0;
        [(at(0, 2) + at(2, 0)) / s, (at(1, 2) + at(2, 1)) / s, 0.25 * s, (at(1, 0) - at(0, 1)) / s]
    };
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    (n.is_finite() && n > 1e-9).then(|| q.map(|v| v / n))
}

/// The columns of the turn the unit quaternion `q` (x, y, z, w) is.
fn axes_of(q: [f64; 4]) -> [[f64; 3]; 3] {
    let [x, y, z, w] = q;
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)],
        [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)],
        [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

/// The turn `t` of the way from `a` to `b` along the shortest arc.
fn slerp(a: [f64; 4], b: [f64; 4], t: f64) -> [f64; 4] {
    let mut d = (0..4).map(|k| a[k] * b[k]).sum::<f64>();
    let b = if d < 0.0 {
        d = -d;
        b.map(|v| -v)
    } else {
        b
    };
    let mix = |wa: f64, wb: f64| {
        let q: [f64; 4] = [0, 1, 2, 3].map(|k| a[k] * wa + b[k] * wb);
        let n = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
        q.map(|v| v / n)
    };
    if d > 0.9995 {
        return mix(1.0 - t, t);
    }
    let theta = d.clamp(-1.0, 1.0).acos();
    let s = theta.sin();
    mix(((1.0 - t) * theta).sin() / s, (t * theta).sin() / s)
}
