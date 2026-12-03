//! The simulated eye-tracking pointer (Preferences › XR › VR › Experimental): the head's own ray
//! (the middle of the view, one ray for both eyes) stands in for the right hand's aim, as an eye
//! tracker's gaze would, and a ring the tracker's accuracy across, with a small cross at its
//! middle, shows where it is. `Vr::frame` puts it in place of the right aim in one place, so the
//! option off leaves everything as it was.

use solidcraft_vr::marks::{self, Vertex};
use solidcraft_xr::view::{Eye, Pose};

/// How fast the simulated tracker's error wanders (1: its slowest swing takes about ten
/// seconds, its quickest about two).
const GAZE_WANDER_SPEED: f64 = 1.0;
/// Where the ring stands along the gaze when the gaze is on nothing (metres).
const GAZE_REST_DISTANCE: f64 = 1.5;
/// At 1 the right laser is still drawn (from the head, where the gaze starts), to compare.
const GAZE_KEEP_LASER: f64 = 0.0;
/// The ring and the cross: how far in front of what the gaze is on they stand (a share of the
/// distance, so they are not lost in the surface), their lines' width to the eye and the dark
/// edge's (degrees), and the cross's arms (a share of the ring's radius).
const GAZE_LIFT: f64 = 0.02;
const GAZE_LINE_DEGREES: f64 = 0.06;
const GAZE_EDGE_DEGREES: f64 = 0.04;
const GAZE_CROSS: f64 = 0.35;

/// Whether the right laser is drawn while the gaze points ([`GAZE_KEEP_LASER`]).
pub(crate) fn keeps_laser() -> bool {
    solidcraft_vr::tune!(GAZE_KEEP_LASER) > 0.5
}

/// The head's ray: from between the eyes, along where the head faces (the left eye's turn, as the
/// placement takes it).
pub(crate) fn head_aim(eyes: &[Eye; 2]) -> Pose {
    let [left, right] = eyes;
    let position = [0, 1, 2].map(|k| (left.pose.position[k] + right.pose.position[k]) * 0.5);
    Pose { position, orientation: left.pose.orientation }
}

/// `aim` turned off its line by the simulated tracker's error at time `now` (seconds): a smooth,
/// slowly wandering offset (sums of slow sines, the same for the same time), never more than
/// `accuracy` (degrees) from the true gaze.
pub(crate) fn wandered(aim: &Pose, accuracy: f64, now: f64) -> Pose {
    let s = solidcraft_vr::tune!(GAZE_WANDER_SPEED).max(0.0) * now;
    let x = 0.5 * ((0.63 * s).sin() + (1.71 * s + 1.1).sin());
    let y = 0.5 * ((0.57 * s + 2.0).sin() + (3.1 * s + 0.4).sin());
    let length = (x * x + y * y).sqrt();
    let shrink = if length > 1.0 { 1.0 / length } else { 1.0 };
    let accuracy = if accuracy.is_finite() { accuracy.max(0.0).to_radians() } else { 0.0 };
    let (yaw, pitch) = (x * shrink * accuracy, y * shrink * accuracy);
    // Turned about its own up (left and right) and then its own right (up and down).
    let about = |axis: [f64; 3], angle: f64| {
        let (s, c) = (angle * 0.5).sin_cos();
        [axis[0] * s, axis[1] * s, axis[2] * s, c]
    };
    let turn = mul(about([0.0, 1.0, 0.0], yaw), about([1.0, 0.0, 0.0], pitch));
    Pose { position: aim.position, orientation: mul(aim.orientation, turn) }
}

/// The product of two quaternions (x, y, z, w): `b`'s turn, then `a`'s.
fn mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// The gaze's ring and cross, seen from `head`: on the true gaze `aim`, `distance` along it (what
/// it is on; [`GAZE_REST_DISTANCE`] where nothing), a little in front; the ring `accuracy`
/// (degrees) round, the cross at its middle; light lines with a thin dark edge, so they read on
/// any background, one size to the eye.
pub(crate) fn vertices(head: [f64; 3], aim: &Pose, distance: Option<f64>, accuracy: f64) -> Vec<Vertex> {
    let mut out = Vec::new();
    let Some([right, up, back]) = aim.axes() else { return out };
    let distance = distance.filter(|d| d.is_finite() && *d > 0.0).unwrap_or(solidcraft_vr::tune!(GAZE_REST_DISTANCE).max(0.05));
    let distance = distance * (1.0 - solidcraft_vr::tune!(GAZE_LIFT).clamp(0.0, 0.5));
    let at = |a: f64, b: f64| [0, 1, 2].map(|k| aim.position[k] - back[k] * distance + right[k] * a + up[k] * b);
    let middle = at(0.0, 0.0);
    let per_degree = distance * 1f64.to_radians().tan();
    let radius = per_degree * if accuracy.is_finite() { accuracy.max(0.05) } else { 1.0 };
    let width = per_degree * solidcraft_vr::tune!(GAZE_LINE_DEGREES).max(0.001) * 0.5;
    let edge = width + per_degree * solidcraft_vr::tune!(GAZE_EDGE_DEGREES).max(0.0);
    let toward = [0, 1, 2].map(|k| head[k] - middle[k]);
    let cross = radius * solidcraft_vr::tune!(GAZE_CROSS).clamp(0.05, 1.0);
    const PIECES: usize = 32;
    let mut lines: Vec<([f64; 3], [f64; 3])> = (0..PIECES)
        .map(|k| {
            let angle = |k: usize| std::f64::consts::TAU * k as f64 / PIECES as f64;
            let (a, b) = (angle(k), angle(k + 1));
            (at(radius * a.cos(), radius * a.sin()), at(radius * b.cos(), radius * b.sin()))
        })
        .collect();
    lines.push((at(-cross, 0.0), at(cross, 0.0)));
    lines.push((at(0.0, -cross), at(0.0, cross)));
    // The dark edge first, a little behind, then the light line over it.
    let behind = |p: [f64; 3]| [0, 1, 2].map(|k| p[k] - back[k] * distance * 0.002);
    for (a, b) in &lines {
        marks::line(&mut out, behind(*a), behind(*b), toward, edge, [0.05, 0.05, 0.05]);
    }
    for (a, b) in &lines {
        marks::line(&mut out, *a, *b, toward, width, [0.92, 0.92, 0.92]);
    }
    out
}

/// The most vertices [`vertices`] makes.
pub(crate) const MAX_VERTICES: usize = 2 * 34 * 6;
