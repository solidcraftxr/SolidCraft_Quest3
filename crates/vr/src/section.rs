//! The section plane held in the hand: it cuts away what lies on the hand's side of it, so the
//! controller pushed into the model shows the inside just ahead of its tip. Held, it goes with
//! the controller; placed, it is one of the design's own section planes, which stay where they
//! are in the model and move with it. Where a plane is, a small rounded rectangle in dashes is
//! drawn ([`outline`]): the held one's turns with the hand.

use solidcraft_xr::view::Pose;

use crate::marks::Vertex;
use crate::room::Transform;
use crate::vector::{add, cross, dot, finite, scale, sub, turn, unit};

/// How far ahead of the controller's tip the held plane is (metres).
pub const AHEAD: f64 = 0.05;

/// Half the width and half the height of the rounded rectangle drawn where a plane is, and its
/// corners' radius (metres).
pub const HALF_WIDTH: f64 = 0.06;
pub const HALF_HEIGHT: f64 = 0.04;
pub const CORNER: f64 = 0.012;

/// The rectangle's dashes: how long each is and the gap to the next (metres).
pub const DASH: f64 = 0.008;
pub const GAP: f64 = 0.005;

/// Half the width of the rectangle's line (metres).
pub const EDGE_HALF_WIDTH: f64 = 0.0008;

/// The straight pieces a corner's quarter turn is drawn in.
const CORNER_STEPS: usize = 4;

/// The most pieces of line [`outline`] makes, and the vertices they take: each a quad seen from
/// both sides.
pub const OUTLINE_PIECES: usize = 96;
pub const OUTLINE_VERTICES: usize = OUTLINE_PIECES * 12;

/// A plane: a point on it and the direction it cuts toward (unit). What lies on the side the
/// normal points to is cut away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub origin: [f64; 3],
    pub normal: [f64; 3],
}

impl Plane {
    /// The plane in front of the controller `aim` points with (its −Z): [`AHEAD`] past its tip,
    /// across the pointing direction, cutting toward the hand. With it the controller's right,
    /// which the rectangle drawn there turns with. `None` when the pose is not one.
    pub fn ahead(aim: &Pose) -> Option<(Plane, [f64; 3])> {
        let [right, _, back] = aim.axes()?;
        let ahead = crate::tune!(AHEAD).clamp(0.0, 1.0);
        Some((Plane { origin: sub(aim.position, scale(back, ahead)), normal: back }, right))
    }

    /// The room plane in the model's units, `transform` placing the model. `None` when a number
    /// is not one.
    pub fn to_model(&self, transform: &Transform) -> Option<Plane> {
        let plane = Plane { origin: transform.to_model(self.origin), normal: unit(transform.direction_to_model(self.normal))? };
        (finite(plane.origin) && finite(plane.normal)).then_some(plane)
    }

    /// The model plane in the room, `transform` placing the model.
    pub fn to_room(&self, transform: &Transform) -> Option<Plane> {
        let plane = Plane { origin: transform.apply(self.origin), normal: unit(turn(&transform.axes, self.normal))? };
        (finite(plane.origin) && finite(plane.normal)).then_some(plane)
    }

    /// The renderer's clip: the normal and its dot with the origin, as `f32` (fragments where
    /// `normal · p > d` are cut away). Worked out in `f64` and rounded once, in the model's own
    /// units about the model's origin, as the window's section is: the offset lands within an
    /// `f32` step of its size (about 1e-7 of it: within a millimetre at 1e7 mm from the origin),
    /// as fine as the model's own vertices, which the renderer also holds as `f32`. Placing the
    /// plane relative to the model's middle would need the renderer's clip to be so too.
    pub fn clip(&self) -> [f32; 4] {
        let [x, y, z] = self.normal.map(|v| v as f32);
        [x, y, z, dot(self.normal, self.origin) as f32]
    }

    /// Whether model point `p` is kept (on the side away from the normal, within a hair).
    pub fn keeps(&self, p: [f64; 3]) -> bool {
        dot(self.normal, sub(p, self.origin)) <= 1e-9
    }
}

/// The rounded rectangle's line, in the plane's own two directions about its middle: closed,
/// from the right edge round by the top. `w` and `h`: half its width and height; `r`: its
/// corners' radius.
fn rounded(w: f64, h: f64, r: f64) -> Vec<[f64; 2]> {
    let r = r.clamp(0.0, w.min(h));
    let mut path = Vec::with_capacity(4 * (CORNER_STEPS + 1) + 1);
    for (k, (cx, cy)) in [(w - r, h - r), (r - w, h - r), (r - w, r - h), (w - r, r - h)].into_iter().enumerate() {
        for step in 0..=CORNER_STEPS {
            let angle = (k as f64 + step as f64 / CORNER_STEPS as f64) * std::f64::consts::FRAC_PI_2;
            path.push([cx + r * angle.cos(), cy + r * angle.sin()]);
        }
    }
    if let Some(first) = path.first().copied() {
        path.push(first);
    }
    path
}

/// The line through `path` cut into dashes `dash` long with `gap` between: the pieces drawn, a
/// dash that goes round a bend in several. At most [`OUTLINE_PIECES`].
fn dashes(path: &[[f64; 2]], dash: f64, gap: f64) -> Vec<[[f64; 2]; 2]> {
    let (dash, gap) = (dash.max(1e-4), gap.max(0.0));
    let period = dash + gap;
    let mut pieces = Vec::new();
    let mut phase = 0.0;
    for pair in path.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        if !(length > 1e-9) {
            continue;
        }
        let at = |t: f64| [a[0] + (b[0] - a[0]) * t / length, a[1] + (b[1] - a[1]) * t / length];
        let mut done = 0.0;
        while done < length && pieces.len() < OUTLINE_PIECES {
            // To the end of the dash or the gap the line is in, or of this piece of the path.
            let left = if phase < dash { dash - phase } else { period - phase };
            let step = left.min(length - done);
            if phase < dash && step > 1e-9 {
                pieces.push([at(done), at(done + step)]);
            }
            done += step;
            phase = (phase + step) % period;
        }
    }
    pieces
}

/// A rounded rectangle in dashes where room plane `plane` is, about its origin ([`HALF_WIDTH`]
/// by [`HALF_HEIGHT`]), in `colour` (linear light), seen from both sides. Its width lies along
/// `right` where one is given (the hand's, as much of it as lies in the plane); else it stands
/// upright where the plane allows.
pub fn outline(plane: &Plane, right: Option<[f64; 3]>, colour: [f32; 3]) -> Vec<Vertex> {
    let mut out = Vec::new();
    let Some(n) = unit(plane.normal) else { return out };
    if !finite(plane.origin) {
        return out;
    }
    let along = right.filter(|r| finite(*r)).and_then(|r| unit(sub(r, scale(n, dot(r, n)))));
    let Some(right) = along.or_else(|| unit(cross([0.0, 1.0, 0.0], n))).or_else(|| unit(cross(n, [0.0, 0.0, 1.0]))) else { return out };
    let up = cross(n, right);
    let at = |p: [f64; 2]| add(add(plane.origin, scale(right, p[0])), scale(up, p[1]));
    let (w, h) = (crate::tune!(HALF_WIDTH).clamp(1e-3, 1.0), crate::tune!(HALF_HEIGHT).clamp(1e-3, 1.0));
    let edge = crate::tune!(EDGE_HALF_WIDTH).clamp(1e-5, 0.01);
    let colour = [colour[0], colour[1], colour[2], 1.0];
    for [a, b] in dashes(&rounded(w, h, crate::tune!(CORNER)), crate::tune!(DASH), crate::tune!(GAP)) {
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        // Across the piece: its direction turned a quarter in the plane.
        let (ox, oy) = ((b[1] - a[1]) / length * edge, -(b[0] - a[0]) / length * edge);
        let quad = [at([a[0] - ox, a[1] - oy]), at([b[0] - ox, b[1] - oy]), at([b[0] + ox, b[1] + oy]), at([a[0] + ox, a[1] + oy])];
        for i in [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2] {
            out.push(Vertex { position: quad[i].map(|v| v as f32), colour });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::turn_about_vertical;

    /// Whether two points are the same but for rounding.
    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    /// A controller at `position` pointing down the room's −Z.
    fn ahead(position: [f64; 3]) -> Pose {
        Pose { position, orientation: [0.0, 0.0, 0.0, 1.0] }
    }

    /// The plane ahead of the controller's tip faces back toward the hand: what lies past it is
    /// kept, what lies between it and the hand is cut away.
    #[test]
    fn the_held_plane_cuts_toward_the_hand() {
        let (plane, right) = Plane::ahead(&ahead([0.1, 1.0, -0.5])).unwrap();
        assert!(close(plane.origin, [0.1, 1.0, -0.5 - AHEAD]), "{:?}", plane.origin);
        assert!(close(plane.normal, [0.0, 0.0, 1.0]) && close(right, [1.0, 0.0, 0.0]));
        assert!(plane.keeps([0.1, 1.0, -0.9]), "past the plane");
        assert!(plane.keeps([5.0, -3.0, -0.5 - AHEAD]), "on the plane");
        assert!(!plane.keeps([0.1, 1.0, -0.5]), "at the tip, toward the hand");
        // The controller turned a quarter to the left (pointing down −X): the plane turns with it.
        let (s, c) = std::f64::consts::FRAC_PI_4.sin_cos();
        let (left, _) = Plane::ahead(&Pose { position: [0.0; 3], orientation: [0.0, s, 0.0, c] }).unwrap();
        assert!(close(left.normal, [1.0, 0.0, 0.0]), "{:?}", left.normal);
        assert!(close(left.origin, [-AHEAD, 0.0, 0.0]), "{:?}", left.origin);
        assert!(left.keeps([-1.0, 0.0, 0.0]) && !left.keeps([1.0, 0.0, 0.0]));
        assert_eq!(Plane { origin: [0.1, 1.0, -0.5], normal: [0.0, 0.0, 1.0] }.clip(), [0.0, 0.0, 1.0, -0.5]);
    }

    /// The plane in the model's units and back: the same plane, and a point is kept in the
    /// room exactly when its model point is kept in the model.
    #[test]
    fn the_plane_goes_with_the_model() {
        // At real size, the model's origin a metre up: room (0.1, 1.2, 0.3) is model (100, 200, 300).
        let placed = Transform { translation: [0.0, 1.0, 0.0], ..Transform::MILLIMETRES };
        let room = Plane { origin: [0.1, 1.2, 0.3], normal: [0.0, 0.0, 1.0] };
        let model = room.to_model(&placed).unwrap();
        assert!(close(model.origin, [100.0, 200.0, 300.0]), "{:?}", model.origin);
        assert!(close(model.normal, [0.0, 0.0, 1.0]));
        // Turned a quarter about the vertical: the model's Z points along the room's X.
        let turned = Transform { axes: turn_about_vertical(std::f64::consts::FRAC_PI_2), ..placed };
        let sideways = Plane { origin: [0.0, 1.0, 0.0], normal: [1.0, 0.0, 0.0] }.to_model(&turned).unwrap();
        assert!(close(sideways.normal, [0.0, 0.0, 1.0]), "{:?}", sideways.normal);
        assert!(close(sideways.origin, [0.0; 3]));

        let t = Transform { axes: turn_about_vertical(0.7), scale: 0.002, translation: [1.0, -2.0, 0.5], pivot: [0.0; 3] };
        let plane = Plane { origin: [0.9, -1.8, 0.4], normal: unit([1.0, 2.0, -0.5]).unwrap() };
        let there = plane.to_model(&t).unwrap();
        let back = there.to_room(&t).unwrap();
        assert!(close(back.origin, plane.origin) && close(back.normal, plane.normal), "{back:?}");
        for p in [[0.0; 3], [100.0, -40.0, 7.0], [-50.0, 80.0, 300.0], [-120.0, -60.0, -20.0]] {
            assert_eq!(there.keeps(p), plane.keeps(t.apply(p)), "{p:?}");
        }
    }

    /// A plane far from the model's origin (1e7 mm) clips within an `f32` step there (one
    /// millimetre); one near the origin exactly where it is.
    #[test]
    fn a_far_plane_clips_within_an_f32_step_of_where_it_is() {
        let far = Plane { origin: [1.0e7 + 0.25, 3.0, -2.0], normal: [1.0, 0.0, 0.0] };
        let [x, y, z, d] = far.clip();
        assert_eq!([x, y, z], [1.0, 0.0, 0.0]);
        assert!((f64::from(d) - (1.0e7 + 0.25)).abs() <= 1.0, "{d}");
        let near = Plane { origin: [12.25, 3.0, -2.0], normal: [1.0, 0.0, 0.0] };
        assert_eq!(near.clip()[3], 12.25);
    }

    /// A pose that is no pose has no plane; a plane with no direction, or a model placed at no
    /// size or no place, has none in the other's units.
    #[test]
    fn a_plane_from_numbers_that_are_not_any_is_refused() {
        assert_eq!(Plane::ahead(&Pose { position: [0.0; 3], orientation: [0.0; 4] }), None);
        assert_eq!(Plane::ahead(&ahead([f64::NAN, 0.0, 0.0])), None);
        let flat = Plane { origin: [0.0; 3], normal: [0.0; 3] };
        assert_eq!(flat.to_model(&Transform::MILLIMETRES), None);
        assert_eq!(flat.to_room(&Transform::MILLIMETRES), None);
        let plane = Plane { origin: [0.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0] };
        assert_eq!(plane.to_model(&Transform { scale: 0.0, ..Transform::MILLIMETRES }), None, "no size");
        assert_eq!(plane.to_model(&Transform { translation: [f64::NAN; 3], ..Transform::MILLIMETRES }), None);
        assert_eq!(plane.to_room(&Transform { translation: [f64::INFINITY, 0.0, 0.0], ..Transform::MILLIMETRES }), None);
        assert_eq!(Plane { normal: [f64::NAN; 3], ..plane }.to_model(&Transform::MILLIMETRES), None);
    }

    /// The outline is a rounded rectangle [`HALF_WIDTH`] by [`HALF_HEIGHT`] from the middle, in
    /// dashes [`EDGE_HALF_WIDTH`] either side of its line, all in the plane, upright, and seen
    /// from both sides.
    #[test]
    fn the_outline_is_an_upright_rounded_rectangle_in_dashes() {
        let plane = Plane { origin: [0.0, 1.0, -0.5], normal: [0.0, 0.0, 1.0] };
        let out = outline(&plane, None, [0.2, 0.4, 0.6]);
        assert!(!out.is_empty() && out.len() % 12 == 0 && out.len() <= OUTLINE_VERTICES, "{}", out.len());
        // Dashes, not a whole line: about the share of the way round that a dash is of its period.
        let round = 4.0 * (HALF_WIDTH + HALF_HEIGHT) - (8.0 - 2.0 * std::f64::consts::PI) * CORNER;
        let drawn: f64 = out.chunks(12).map(|q| {
            let [a, b] = [q[0].position, q[1].position].map(|p| p.map(f64::from));
            sub(b, a).iter().map(|v| v * v).sum::<f64>().sqrt()
        }).sum();
        assert!((drawn / round - DASH / (DASH + GAP)).abs() < 0.05, "{drawn} of {round}");
        let reach = [(HALF_WIDTH + EDGE_HALF_WIDTH) as f32, (HALF_HEIGHT + EDGE_HALF_WIDTH) as f32];
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for v in &out {
            assert!((v.position[2] + 0.5).abs() < 1e-6, "in the plane: {:?}", v.position);
            assert_eq!(v.colour, [0.2, 0.4, 0.6, 1.0]);
            for k in 0..2 {
                lo[k] = lo[k].min(v.position[k]);
                hi[k] = hi[k].max(v.position[k]);
            }
        }
        // Right is the room's X and up its Y: the rectangle stands upright, wider than high.
        assert!((lo[0] + reach[0]).abs() < 1e-5 && (hi[0] - reach[0]).abs() < 1e-5, "{lo:?} {hi:?}");
        assert!((lo[1] - (1.0 - reach[1])).abs() < 1e-5 && (hi[1] - (1.0 + reach[1])).abs() < 1e-5, "{lo:?} {hi:?}");
        // Given the hand's right, its width lies along that (here the room's Y).
        let turned = outline(&plane, Some([0.0, 1.0, 0.3]), [1.0; 3]);
        let wide = turned.iter().map(|v| (v.position[1] - 1.0).abs()).fold(0.0, f32::max);
        assert!((wide - reach[0]).abs() < 1e-5, "{wide}");
        // Seen from both sides: half the triangles face along the normal, half against it.
        let facing: Vec<f64> = out
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| t[i].position.map(f64::from));
                dot(cross(sub(b, a), sub(c, a)), plane.normal)
            })
            .collect();
        assert_eq!(facing.iter().filter(|f| **f > 0.0).count(), out.len() / 6);
        assert_eq!(facing.iter().filter(|f| **f < 0.0).count(), out.len() / 6);
    }

    /// A plane facing straight up has no upright: its square lies flat, still in the plane; a
    /// plane with no direction, or none that is a number, has no outline.
    #[test]
    fn a_flat_plane_still_has_an_outline_and_no_plane_has_none() {
        let floor = Plane { origin: [0.0, 0.8, 0.0], normal: [0.0, 1.0, 0.0] };
        let out = outline(&floor, None, [1.0; 3]);
        assert!(!out.is_empty());
        assert!(out.iter().all(|v| (v.position[1] - 0.8).abs() < 1e-6));
        assert!(outline(&Plane { normal: [0.0; 3], ..floor }, None, [1.0; 3]).is_empty());
        assert!(outline(&Plane { normal: [f64::NAN, 1.0, 0.0], ..floor }, None, [1.0; 3]).is_empty());
        assert!(outline(&Plane { origin: [f64::INFINITY, 0.0, 0.0], ..floor }, None, [1.0; 3]).is_empty());
        // A normal not of length 1 is made so: the rectangle is the same size. A right that is
        // none, or straight along the normal, is as none given.
        let long = outline(&Plane { normal: [0.0, 5.0, 0.0], ..floor }, None, [1.0; 3]);
        assert_eq!(long, out);
        assert_eq!(outline(&floor, Some([0.0, 2.0, 0.0]), [1.0; 3]), out);
        assert_eq!(outline(&floor, Some([f64::NAN, 0.0, 0.0]), [1.0; 3]), out);
    }
}
