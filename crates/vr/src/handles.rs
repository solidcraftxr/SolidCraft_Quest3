//! Handles on the model (docs/vr.md, "Handles on the model"): a running tool's values stand on
//! the design as things to take hold of, an arrow for a length and an outline for an angle, and
//! the hand that takes one pulls the value with it.
//!
//! Plain maths here, tested without a headset:
//!
//! - **Where a handle is taken.** A ray is on a handle where it passes within a reach of it that
//!   grows with the distance ([`reach`]), so a handle far off is as easy to point at as one near;
//!   a hand's grab ball touches it where the two overlap ([`Arrow::ray`], [`Arrow::touched`],
//!   [`loop_ray`], [`loop_touch`]).
//! - **How far the hand has pulled.** Along the handle's line: the point of the line nearest the
//!   ray ([`ray_on_axis`]; a ray running along the line says nothing), or the hand's own place
//!   projected onto it ([`on_axis`]).
//! - **What the value does.** [`Drag`]: it follows that travel from where both were when the
//!   handle was taken, so nothing jumps; one to one at the normal level, ten times and a tenth
//!   at the large and the fine one, on the level's grid while snapping (`scrub::Follow`, the
//!   maths of a number changed by moving the hand). A length follows evenly; an angle that leans
//!   a wall follows as atan(sideways / height), so the wall's far edge stays under the hand.
//! - **What is drawn.** [`Arrow::mesh`] and [`loop_mesh`]: triangles in the room, as the
//!   controllers' marks are.

use crate::marks::{self, Vertex};
use crate::scrub::{Felt, Follow, Level, Quantity, Scale};
use crate::vector::{add, cross, dot, finite, length, scale, sub, unit};

/// How long an arrow is in the room (metres), whatever the model's scale.
pub const ARROW_LENGTH: f64 = 0.055;

/// How long its head is, and how wide (its radius) at its base (metres).
pub const ARROW_HEAD: f64 = 0.02;
pub const ARROW_HEAD_RADIUS: f64 = 0.0085;

/// Its stem's radius (metres).
pub const ARROW_STEM_RADIUS: f64 = 0.0028;

/// How far off the surface it stands on an arrow starts (metres).
pub const ARROW_LIFT: f64 = 0.004;

/// How long an arrow takes to turn over to pointing the other way, as its value passes nothing
/// (seconds; [`Arrow::turned`]).
pub const FLIP_SECONDS: f64 = 0.25;

/// How many times as big a handle is drawn while a ray is on it, a grab ball touches it or a
/// hand holds it.
pub const HOT_GROW: f64 = 1.25;

/// How far outside the boundary it follows an outline is drawn (metres in the room).
pub const OUTLINE_OFFSET: f64 = 0.008;

/// Half an outline's width (metres): thinner than an arrow's stem.
pub const OUTLINE_HALF_WIDTH: f64 = 0.001;

/// A ray is on an arrow where it passes within this of it (metres), or within
/// [`RAY_REACH_PER_METRE`] of the distance along the ray, whichever is more.
pub const RAY_REACH: f64 = 0.012;
pub const RAY_REACH_PER_METRE: f64 = 0.02;

/// A ray is on an outline where it passes within this share of an arrow's reach of it: the line
/// is thin, and an arrow beside it is the bigger thing to point at.
pub const OUTLINE_REACH: f64 = 0.6;

/// How thick a handle counts for a grab ball's touch (metres): the ball touches it where its
/// surface comes within this of the handle's line.
pub const TOUCH_REACH: f64 = 0.006;

/// A ray this close to running along a handle's line (1 − cos² of the angle between them, about
/// eight degrees) says nothing about where along it the hand is.
pub const PARALLEL: f64 = 0.02;

/// How many sides an arrow's stem and head have.
const SIDES: usize = 12;

/// The vertices of one arrow ([`Arrow::mesh`]): the stem's sides and its foot, the head's sides
/// and its base.
pub const ARROW_VERTICES: usize = SIDES * (6 + 3 + 3 + 3);

/// The most pieces of outline drawn ([`thinned`] keeps a longer one to this many).
pub const MAX_OUTLINE_SEGMENTS: usize = 384;

/// The most arrows drawn at once (a tool's two lengths).
pub const MAX_ARROWS: usize = 2;

/// The most vertices the handles take: the arrows, and the outlines a [`marks::line`] a piece.
pub const MAX_VERTICES: usize = MAX_ARROWS * ARROW_VERTICES + MAX_OUTLINE_SEGMENTS * 12;

/// How near a handle a ray `along` metres from its start must pass to be on it (metres).
pub fn reach(along: f64) -> f64 {
    if along.is_finite() { RAY_REACH.max(along * RAY_REACH_PER_METRE) } else { RAY_REACH }
}

/// How far along the line through `base` along `axis` (made length 1) the point nearest the ray
/// from `origin` along `direction` is, in the units the points are given in. `None` for a ray
/// running along the line ([`PARALLEL`]), and for a ray, a line or a point that is not one.
pub fn ray_on_axis(origin: [f64; 3], direction: [f64; 3], base: [f64; 3], axis: [f64; 3]) -> Option<f64> {
    let (ray, axis) = (unit(direction)?, unit(axis)?);
    if !(finite(origin) && finite(base)) {
        return None;
    }
    let to_base = sub(base, origin);
    let (b, d, e) = (dot(axis, ray), dot(axis, to_base), dot(ray, to_base));
    let den = 1.0 - b * b;
    if den < PARALLEL {
        return None;
    }
    let along = (b * e - d) / den;
    along.is_finite().then_some(along)
}

/// How far along the line through `base` along `axis` (made length 1) `point` is, projected onto
/// it. `None` for a line or a point that is not one.
pub fn on_axis(point: [f64; 3], base: [f64; 3], axis: [f64; 3]) -> Option<f64> {
    let axis = unit(axis)?;
    let along = dot(sub(point, base), axis);
    (finite(point) && finite(base) && along.is_finite()).then_some(along)
}

/// Where a ray or a ball is nearest a piece of a handle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// How far apart they are (metres).
    pub gap: f64,
    /// How far along the ray its nearest point is (metres; 0 for a ball).
    pub along: f64,
    /// The handle's nearest point.
    pub at: [f64; 3],
}

/// Where the ray from `origin` along `direction` (ahead of its start only) is nearest the piece
/// from `a` to `b`. `None` for a ray or a piece that is not one.
pub fn ray_to_segment(origin: [f64; 3], direction: [f64; 3], a: [f64; 3], b: [f64; 3]) -> Option<Near> {
    let ray = unit(direction)?;
    if !(finite(origin) && finite(a) && finite(b)) {
        return None;
    }
    let piece = sub(b, a);
    let from = sub(a, origin);
    let (len2, across, d, e) = (dot(piece, piece), dot(piece, ray), dot(piece, from), dot(ray, from));
    let den = len2 - across * across;
    // Along the piece (0 to 1), then along the ray; a ray that would be nearest behind its start
    // is nearest at its start.
    let mut u = if den > 1e-12 * len2.max(1e-12) { ((across * e - d) / den).clamp(0.0, 1.0) } else { 0.0 };
    let mut along = e + across * u;
    if along < 0.0 {
        along = 0.0;
        u = if len2 > 1e-18 { (-d / len2).clamp(0.0, 1.0) } else { 0.0 };
    }
    let at = add(a, scale(piece, u));
    let gap = length(sub(at, add(origin, scale(ray, along))));
    (gap.is_finite() && along.is_finite()).then_some(Near { gap, along, at })
}

/// Where `point` is nearest the piece from `a` to `b`. `None` for a point that is not one.
pub fn point_to_segment(point: [f64; 3], a: [f64; 3], b: [f64; 3]) -> Option<Near> {
    if !(finite(point) && finite(a) && finite(b)) {
        return None;
    }
    let piece = sub(b, a);
    let len2 = dot(piece, piece);
    let u = if len2 > 1e-18 { (dot(sub(point, a), piece) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let at = add(a, scale(piece, u));
    let gap = length(sub(at, point));
    gap.is_finite().then_some(Near { gap, along: 0.0, at })
}

/// A hand on a handle: how far along its ray (0 for a grab ball), how near for the reach it had
/// (0 on the handle's line, 1 at the edge of the reach), and the handle's nearest point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct On {
    pub along: f64,
    pub nearness: f64,
    pub at: [f64; 3],
}

/// An arrow in the room: a length's handle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrow {
    /// Where it starts, [`ARROW_LIFT`] off the point it stands on.
    pub foot: [f64; 3],
    /// The way it points: the way the value grows (length 1).
    pub axis: [f64; 3],
    /// How many times its own size it is drawn ([`HOT_GROW`] while hot).
    pub size: f64,
}

impl Arrow {
    /// The arrow standing on `at` (the room, metres) pointing along `axis`, `hot` or not. `None`
    /// for a point that is not one or an axis of no direction.
    pub fn at(at: [f64; 3], axis: [f64; 3], hot: bool) -> Option<Arrow> {
        let axis = unit(axis)?;
        let foot = add(at, scale(axis, ARROW_LIFT));
        finite(foot).then_some(Arrow { foot, axis, size: if hot { HOT_GROW } else { 1.0 } })
    }

    /// Its tip.
    pub fn tip(&self) -> [f64; 3] {
        add(self.foot, scale(self.axis, ARROW_LENGTH * self.size))
    }

    /// The arrow turned `turn` of the way over to pointing the other way from the point it stands
    /// on (0: as it is, 1: right round), swinging through a level way square to it (through the
    /// room's x for an arrow standing straight up or down), eased at both ends. For an arrow
    /// whose value went below nothing: it points the way the hand pushes, and turns over as the
    /// value passes nothing ([`FLIP_SECONDS`]). A turn that is not a number turns nothing.
    pub fn turned(&self, turn: f64) -> Arrow {
        let t = if turn.is_finite() { turn.clamp(0.0, 1.0) } else { 0.0 };
        if t <= 0.0 {
            return *self;
        }
        let stands = sub(self.foot, scale(self.axis, ARROW_LIFT));
        let side = unit(cross(self.axis, [0.0, 1.0, 0.0])).or_else(|| unit(cross(self.axis, [1.0, 0.0, 0.0])));
        let eased = t * t * (3.0 - 2.0 * t);
        let (s, c) = (std::f64::consts::PI * eased).sin_cos();
        let axis = match side {
            Some(side) if t < 1.0 => unit(add(scale(self.axis, c), scale(side, s))).unwrap_or(self.axis),
            _ => scale(self.axis, -1.0),
        };
        Arrow { foot: add(stands, scale(axis, ARROW_LIFT)), axis, size: self.size }
    }

    /// Whether the ray from `origin` along `direction` is on it ([`reach`]), and where.
    pub fn ray(&self, origin: [f64; 3], direction: [f64; 3]) -> Option<On> {
        let near = ray_to_segment(origin, direction, self.foot, self.tip())?;
        let reach = reach(near.along);
        (near.gap <= reach).then_some(On { along: near.along, nearness: near.gap / reach, at: near.at })
    }

    /// Whether a ball of `radius` at `centre` touches it ([`TOUCH_REACH`]), and where.
    pub fn touched(&self, centre: [f64; 3], radius: f64) -> Option<On> {
        let near = point_to_segment(centre, self.foot, self.tip())?;
        let reach = radius + TOUCH_REACH;
        (reach.is_finite() && reach > 0.0 && near.gap <= reach).then_some(On { along: 0.0, nearness: near.gap / reach, at: near.at })
    }

    /// Its triangles in `colour` (linear light), added to `out`: a round stem and a pointed head,
    /// each face wound counter-clockwise seen from outside and shaded by which way it faces so
    /// its shape shows ([`ARROW_VERTICES`] vertices).
    pub fn mesh(&self, out: &mut Vec<Vertex>, colour: [f32; 3]) {
        let axis = self.axis;
        // Two directions across it, with the axis a right-handed frame.
        let Some(u) = unit(cross(axis, [0.0, 1.0, 0.0])).or_else(|| unit(cross(axis, [1.0, 0.0, 0.0]))) else { return };
        let v = cross(axis, u);
        let size = if self.size.is_finite() && self.size > 0.0 { self.size } else { 1.0 };
        let (stem, head, wide) = (ARROW_STEM_RADIUS * size, ARROW_HEAD * size, ARROW_HEAD_RADIUS * size);
        let neck = add(self.foot, scale(axis, ARROW_LENGTH * size - head));
        let tip = self.tip();
        let around = |k: usize| {
            let angle = std::f64::consts::TAU * (k % SIDES) as f64 / SIDES as f64;
            add(scale(u, angle.cos()), scale(v, angle.sin()))
        };
        let mut face = |corners: [[f64; 3]; 3]| {
            let normal = unit(cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]))).unwrap_or(axis);
            let shade = (0.6 + 0.4 * dot(normal, LIGHT).abs()) as f32;
            let colour = [colour[0] * shade, colour[1] * shade, colour[2] * shade, 1.0];
            for corner in corners {
                out.push(Vertex { position: corner.map(|x| x as f32), colour });
            }
        };
        for k in 0..SIDES {
            let (r0, r1) = (around(k), around(k + 1));
            let (foot0, foot1) = (add(self.foot, scale(r0, stem)), add(self.foot, scale(r1, stem)));
            let (neck0, neck1) = (add(neck, scale(r0, stem)), add(neck, scale(r1, stem)));
            let (base0, base1) = (add(neck, scale(r0, wide)), add(neck, scale(r1, wide)));
            // The stem's side and its foot, the head's side and its base.
            face([foot0, foot1, neck1]);
            face([foot0, neck1, neck0]);
            face([self.foot, foot1, foot0]);
            face([base0, base1, tip]);
            face([neck, base1, base0]);
        }
    }
}

/// Where the light on a handle comes from (length 1): above, a little to the right and behind.
const LIGHT: [f64; 3] = [0.268_328_157_299_974_8, 0.894_427_190_999_915_9, 0.357_770_876_399_966_4];

/// Each piece of the closed line through `points`, the last back to the first.
fn pieces(points: &[[f64; 3]]) -> impl Iterator<Item = ([f64; 3], [f64; 3])> + '_ {
    let n = points.len();
    (0..n).filter_map(move |i| Some((*points.get(i)?, *points.get((i + 1) % n)?))).filter(move |_| n >= 2)
}

/// A hand on a closed line: where ([`On`]), and which way the line runs there (length 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnLoop {
    pub on: On,
    pub tangent: [f64; 3],
}

/// Whether the ray from `origin` along `direction` is on the closed line through `points`
/// ([`OUTLINE_REACH`] of [`reach`]): its piece the ray passes nearest. `None` when it is on none.
pub fn loop_ray(points: &[[f64; 3]], origin: [f64; 3], direction: [f64; 3]) -> Option<OnLoop> {
    pieces(points)
        .filter_map(|(a, b)| {
            let near = ray_to_segment(origin, direction, a, b)?;
            let reach = reach(near.along) * OUTLINE_REACH;
            let tangent = unit(sub(b, a))?;
            (near.gap <= reach).then_some(OnLoop { on: On { along: near.along, nearness: near.gap / reach, at: near.at }, tangent })
        })
        .min_by(|a, b| a.on.nearness.total_cmp(&b.on.nearness))
}

/// Whether a ball of `radius` at `centre` touches the closed line through `points`
/// ([`TOUCH_REACH`]): its piece nearest the middle. `None` when it touches none.
pub fn loop_touch(points: &[[f64; 3]], centre: [f64; 3], radius: f64) -> Option<OnLoop> {
    let reach = radius + TOUCH_REACH;
    if !(reach.is_finite() && reach > 0.0) {
        return None;
    }
    pieces(points)
        .filter_map(|(a, b)| {
            let near = point_to_segment(centre, a, b)?;
            let tangent = unit(sub(b, a))?;
            (near.gap <= reach).then_some(OnLoop { on: On { along: 0.0, nearness: near.gap / reach, at: near.at }, tangent })
        })
        .min_by(|a, b| a.on.nearness.total_cmp(&b.on.nearness))
}

/// The closed line through `points` as flat strips `half_width` either side, turned toward
/// `head`, in `colour` (linear light), added to `out`: twelve vertices a piece ([`marks::line`]).
pub fn loop_mesh(out: &mut Vec<Vertex>, points: &[[f64; 3]], head: [f64; 3], half_width: f64, colour: [f32; 3]) {
    for (a, b) in pieces(points) {
        let middle = scale(add(a, b), 0.5);
        marks::line(out, a, b, sub(head, middle), half_width, colour);
    }
}

/// `loops` with at most `most` points in all: where they hold more, every so-many-th point of
/// each is kept (three of a loop at least), so a long outline costs no more to draw and to point
/// at than a short one.
pub fn thinned(loops: &[Vec<[f64; 3]>], most: usize) -> Vec<Vec<[f64; 3]>> {
    let total: usize = loops.iter().map(Vec::len).sum();
    if total <= most.max(1) {
        return loops.to_vec();
    }
    let every = total.div_ceil(most.max(1)).max(1);
    loops
        .iter()
        .map(|points| {
            let every = every.min(points.len() / 3).max(1);
            points.iter().step_by(every).copied().collect()
        })
        .collect()
}

/// A handle held by a hand: its value following the hand along the handle's line.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    follow: Follow,
    /// The travel `follow` counts for each unit along the handle's line.
    per: f64,
    /// Where along the line the hand was when it took hold; `None` until it is known (a ray
    /// running along the line as the handle was taken).
    origin: Option<f64>,
}

impl Drag {
    /// A length's handle taken: `value` (a `quantity`, in its own unit, kept within `limits`)
    /// follows the hand along the handle's line, where the handle's point moves `reach` for one
    /// unit of the value (the line's units: the model's), so at the normal level the point stays
    /// under the hand. `at`: where along the line the hand is now (`None`: not known yet).
    /// `None` for numbers that are not, or a reach of nothing.
    pub fn linear(value: f64, quantity: Quantity, limits: (f64, f64), reach: f64, at: Option<f64>) -> Option<Drag> {
        let normal = quantity.step(Level::Normal);
        let per = 1.0 / (reach * normal);
        if !(reach.is_finite() && reach > 0.0 && per.is_finite()) {
            return None;
        }
        let follow = Follow::start(value, quantity, 0.0)?.within(limits.0, limits.1);
        Some(Drag { follow, per, origin: at.filter(|a| a.is_finite()) })
    }

    /// A leaning angle's handle taken: `value` (an angle, a `quantity` in its own unit, within
    /// `limits`) is the lean of a wall `height` tall (the line's units), and follows the hand
    /// pulling the wall's far edge sideways along the line: atan(sideways / height). `None` for
    /// numbers that are not, or a wall of no height.
    pub fn lean(value: f64, quantity: Quantity, limits: (f64, f64), height: f64, at: Option<f64>) -> Option<Drag> {
        if !(height.is_finite() && height.abs() > 1e-12) {
            return None;
        }
        let follow = Follow::start(value, quantity, 0.0)?.within(limits.0, limits.1).scaled(Scale::Lean { height });
        Some(Drag { follow, per: 1.0, origin: at.filter(|a| a.is_finite()) })
    }

    /// The hand `at` along the line now (`None`: not known this frame, so the value stays), the
    /// other hand's stick at `stick` (forward is up) and its grip snapping or not: the value
    /// follows, and what is felt ([`Felt::Level`] or [`Felt::Stepped`]).
    pub fn update(&mut self, at: Option<f64>, stick: f32, snap: bool) -> Option<Felt> {
        let travel = at.filter(|a| a.is_finite()).map(|a| {
            let origin = *self.origin.get_or_insert(a);
            (a - origin) * self.per
        });
        self.follow.update(travel, stick, snap)
    }

    /// The snapping's centre from now on (`scrub::Follow::set_centre`): the other hand's stick
    /// left and right moves it a power of ten. What is felt when it changed.
    pub fn set_centre(&mut self, centre: i32) -> Option<Felt> {
        self.follow.set_centre(centre)
    }

    /// The value now.
    pub fn value(&self) -> f64 {
        self.follow.value()
    }

    /// From now on the value stays within `limits` (its field's unit) in place of those it was
    /// taken with: a size the tool found too large to make is a wall the value stops at, while
    /// the hand goes on past it (`scrub::Follow::bound`).
    pub fn bound(&mut self, limits: (f64, f64)) {
        self.follow.bound(limits.0, limits.1);
    }

    /// The level the other hand's stick holds.
    pub fn level(&self) -> Level {
        self.follow.level()
    }

    /// Whether the value snaps to the level's grid.
    pub fn snapping(&self) -> bool {
        self.follow.snapping()
    }

    /// The level's step, in the value's unit.
    pub fn step(&self) -> f64 {
        self.follow.step()
    }

    /// What the value is kept to and shown at.
    pub fn precision(&self) -> f64 {
        self.follow.precision()
    }

    /// How many times the hand's travel the value moves: 10, 1 or a tenth.
    pub fn gain(&self) -> f64 {
        self.follow.gain()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MM: Quantity = Quantity::Length { mm: 1.0 };
    const DEGREES: Quantity = Quantity::Angle { degrees: 1.0 };
    const ANY: (f64, f64) = (f64::NAN, f64::NAN);

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    /// The point of a handle's line nearest a ray is where the ray passes it: found for rays
    /// crossing the line and passing beside it, whatever their lengths; a ray running along the
    /// line (within about eight degrees) says nothing, nor does anything that is not a number.
    #[test]
    fn a_ray_says_how_far_along_the_line_the_hand_is() {
        let (base, axis) = ([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        // Straight at the point 30 up the line, from the side.
        assert!(close(ray_on_axis([100.0, 0.0, 30.0], [-1.0, 0.0, 0.0], base, axis).unwrap(), 30.0));
        // Passing 5 beside the line, slanted: nearest where it is level with 12 up.
        let from = [50.0, 5.0, 62.0];
        let along = ray_on_axis(from, [-1.0, 0.0, -1.0], base, axis).unwrap();
        assert!(close(along, 12.0), "{along}");
        // Neither direction needs length 1, and the line's base may be anywhere on it.
        assert!(close(ray_on_axis(from, [-7.0, 0.0, -7.0], base, [0.0, 0.0, 4.0]).unwrap(), 12.0));
        assert!(close(ray_on_axis(from, [-1.0, 0.0, -1.0], [0.0, 0.0, 10.0], axis).unwrap(), 2.0));
        // A line the other way round counts the other way.
        assert!(close(ray_on_axis(from, [-1.0, 0.0, -1.0], base, [0.0, 0.0, -1.0]).unwrap(), -12.0));
        // Along the line, and nearly along it: nothing, rather than a point flung far away.
        assert_eq!(ray_on_axis([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], base, axis), None);
        assert_eq!(ray_on_axis([1.0, 0.0, 0.0], [0.0, 0.0, -3.0], base, axis), None);
        let (s, c) = 5.0_f64.to_radians().sin_cos();
        assert_eq!(ray_on_axis([1.0, 0.0, 0.0], [s, 0.0, c], base, axis), None, "five degrees off");
        let (s, c) = 12.0_f64.to_radians().sin_cos();
        assert!(ray_on_axis([1.0, 0.0, 0.0], [-s, 0.0, c], base, axis).is_some(), "twelve degrees off");
        for (origin, direction, base, axis) in [
            ([f64::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], base, axis),
            (from, [0.0; 3], base, axis),
            (from, [f64::INFINITY, 0.0, 0.0], base, axis),
            (from, [1.0, 0.0, 0.0], [0.0, f64::NAN, 0.0], axis),
            (from, [1.0, 0.0, 0.0], base, [0.0; 3]),
        ] {
            assert_eq!(ray_on_axis(origin, direction, base, axis), None, "{origin:?} {direction:?} {base:?} {axis:?}");
        }
    }

    /// A hand that holds a handle is where its place falls on the handle's line.
    #[test]
    fn a_hand_is_projected_onto_the_line() {
        let (base, axis) = ([1.0, 2.0, 3.0], [0.0, 2.0, 0.0]);
        assert!(close(on_axis([7.0, 12.5, -4.0], base, axis).unwrap(), 10.5));
        assert!(close(on_axis([1.0, -1.0, 3.0], base, axis).unwrap(), -3.0));
        assert_eq!(on_axis([f64::NAN, 0.0, 0.0], base, axis), None);
        assert_eq!(on_axis([0.0; 3], base, [0.0; 3]), None);
        assert_eq!(on_axis([0.0; 3], [f64::INFINITY, 0.0, 0.0], axis), None);
    }

    /// At the normal level a length follows the hand one to one (the handle's point stays under
    /// it), whatever unit its field is written in; held forward the stick takes it ten times as
    /// far, held back a tenth, and a change of level starts again from where the value and the
    /// hand are, so nothing jumps.
    #[test]
    fn a_length_follows_the_hand_at_the_levels_gain() {
        let mut d = Drag::linear(10.0, MM, ANY, 1.0, Some(40.0)).unwrap();
        assert_eq!(d.update(Some(40.0), 0.0, false), None);
        assert_eq!(d.value(), 10.0, "taken: unchanged");
        d.update(Some(47.5), 0.0, false);
        assert!(close(d.value(), 17.5), "{}", d.value());
        assert_eq!((d.gain(), d.step(), d.level()), (1.0, 1.0, Level::Normal));
        // Large: ten times the travel from here on (kept to whole millimetres there).
        assert_eq!(d.update(Some(47.5), 0.9, false), Some(Felt::Level));
        assert!(close(d.value(), 17.5), "no jump: {}", d.value());
        d.update(Some(49.55), 0.9, false);
        assert!(close(d.value(), 38.0), "{}", d.value());
        assert_eq!((d.gain(), d.step()), (10.0, 10.0));
        // Fine: a tenth.
        assert_eq!(d.update(Some(49.55), -0.9, false), Some(Felt::Level));
        d.update(Some(59.55), -0.9, false);
        assert!(close(d.value(), 39.0), "{}", d.value());
        assert!(close(d.gain(), 0.1));
        // Back at rest: one to one again.
        d.update(Some(59.55), 0.0, false);
        d.update(Some(57.05), 0.0, false);
        assert!(close(d.value(), 36.5), "{}", d.value());
        // A field in inches: 25.4 of the line for one of its units.
        let mut inches = Drag::linear(2.0, Quantity::Length { mm: 25.4 }, ANY, 25.4, Some(0.0)).unwrap();
        inches.update(Some(50.8), 0.0, false);
        assert!(close(inches.value(), 4.0), "{}", inches.value());
        // A symmetric extrude's whole distance: its top moves half of it.
        let mut both = Drag::linear(20.0, MM, ANY, 0.5, Some(0.0)).unwrap();
        both.update(Some(5.0), 0.0, false);
        assert!(close(both.value(), 30.0), "{}", both.value());
    }

    /// Pulled back past where it stands, a length goes below zero (an extrude that cuts); kept
    /// within limits it stops at them.
    #[test]
    fn a_length_goes_below_zero_unless_its_limits_stop_it() {
        let mut d = Drag::linear(4.0, MM, ANY, 1.0, Some(0.0)).unwrap();
        d.update(Some(-10.0), 0.0, false);
        assert!(close(d.value(), -6.0), "{}", d.value());
        let mut radius = Drag::linear(4.0, MM, (0.0, 50.0), 1.0, Some(0.0)).unwrap();
        radius.update(Some(-10.0), 0.0, false);
        assert_eq!(radius.value(), 0.0);
        radius.update(Some(100.0), 0.0, false);
        assert_eq!(radius.value(), 50.0);
        // A value typed outside its limits stays until it is pulled back in.
        let mut typed = Drag::linear(80.0, MM, (0.0, 50.0), 1.0, Some(0.0)).unwrap();
        typed.update(Some(0.0), 0.0, false);
        assert_eq!(typed.value(), 80.0);
        typed.update(Some(5.0), 0.0, false);
        assert_eq!(typed.value(), 80.0, "no further out");
        typed.update(Some(-40.0), 0.0, false);
        assert!(close(typed.value(), 40.0));
    }

    /// With the other hand's grip the value is on the level's grid: 1 mm at rest, 10 mm with the
    /// stick held forward, 0.1 mm with it held back, a tick felt at each line; taking the grip
    /// goes to the nearest line and letting go goes on from there.
    #[test]
    fn snapping_keeps_a_length_on_the_levels_grid() {
        let mut d = Drag::linear(12.34, MM, ANY, 1.0, Some(0.0)).unwrap();
        assert_eq!(d.update(Some(0.0), 0.0, true), Some(Felt::Level));
        assert_eq!(d.value(), 12.0);
        assert_eq!(d.update(Some(0.6), 0.0, true), None, "short of the next line");
        assert_eq!(d.update(Some(0.8), 0.0, true), Some(Felt::Stepped));
        assert_eq!(d.value(), 13.0);
        d.update(Some(4.2), 0.0, true);
        assert_eq!(d.value(), 16.0);
        // The 10 mm grid: the first step to the next line that way, then whole steps.
        assert_eq!(d.update(Some(4.2), 0.9, true), Some(Felt::Level));
        assert_eq!(d.value(), 16.0, "no jump at the change of level");
        d.update(Some(5.2), 0.9, true);
        assert_eq!(d.value(), 20.0);
        d.update(Some(7.2), 0.9, true);
        assert_eq!(d.value(), 40.0);
        d.update(Some(3.2), 0.9, true);
        assert_eq!(d.value(), 10.0, "back down the grid, past where it began");
        // The 0.1 mm grid.
        d.update(Some(3.2), -0.9, true);
        d.update(Some(6.2), -0.9, true);
        assert!(close(d.value(), 10.3), "{}", d.value());
        // Let go of the grip: smooth from there.
        assert_eq!(d.update(Some(6.2), 0.0, false), Some(Felt::Level), "the stick came back too");
        d.update(Some(6.75), 0.0, false);
        assert!(close(d.value(), 10.8) || close(d.value(), 10.9), "{}", d.value());
        assert!(!d.snapping());
    }

    /// An angle that leans a wall follows the hand's sideways pull of the wall's far edge:
    /// atan(sideways / height), so 45° when pulled out as far as the wall is tall, inward below
    /// zero, within its limits; the levels pull ten times and a tenth as far, snapping keeps it on
    /// 1°, 10° and 0.1°, and no change of level or of snapping makes it jump.
    #[test]
    fn a_leaning_angle_follows_the_far_edge_under_the_hand() {
        let mut d = Drag::lean(0.0, DEGREES, (-60.0, 60.0), 20.0, Some(3.0)).unwrap();
        d.update(Some(3.0), 0.0, false);
        assert_eq!(d.value(), 0.0);
        d.update(Some(23.0), 0.0, false);
        assert!(close(d.value(), 45.0), "{}", d.value());
        d.update(Some(3.0 + 20.0 * 30.0_f64.to_radians().tan()), 0.0, false);
        assert!(close(d.value(), 30.0), "{}", d.value());
        d.update(Some(3.0 - 20.0 * 10.0_f64.to_radians().tan()), 0.0, false);
        assert!(close(d.value(), -10.0), "inward: {}", d.value());
        d.update(Some(500.0), 0.0, false);
        assert_eq!(d.value(), 60.0, "no further than its limit");
        // From 20°, the fine level: a tenth of the pull, measured from where the edge is.
        let mut fine = Drag::lean(20.0, DEGREES, ANY, 10.0, Some(0.0)).unwrap();
        assert_eq!(fine.update(Some(0.0), -0.9, false), Some(Felt::Level));
        assert_eq!(fine.value(), 20.0);
        fine.update(Some(10.0), -0.9, false);
        let want = (10.0 * 20.0_f64.to_radians().tan() + 1.0).atan2(10.0).to_degrees();
        assert!((fine.value() - want).abs() < 0.006, "{} for {want}", fine.value());
        // Snapping: whole degrees, then tens.
        let mut snap = Drag::lean(3.4, DEGREES, ANY, 10.0, Some(0.0)).unwrap();
        assert_eq!(snap.update(Some(0.0), 0.0, true), Some(Felt::Level));
        assert_eq!(snap.value(), 3.0);
        snap.update(Some(10.0 * (8.2_f64.to_radians().tan() - 3.0_f64.to_radians().tan())), 0.0, true);
        assert_eq!(snap.value(), 8.0);
        let here = 10.0 * (8.2_f64.to_radians().tan() - 3.0_f64.to_radians().tan());
        assert_eq!(snap.update(Some(here), 0.9, true), Some(Felt::Level));
        assert_eq!(snap.value(), 8.0, "no jump to the 10° grid");
        snap.update(Some(here + 1.0), 0.9, true);
        assert!(snap.value() >= 10.0 && snap.value() % 10.0 == 0.0, "{}", snap.value());
        // A field in radians leans the same wall the same way.
        let mut radians = Drag::lean(0.0, Quantity::Angle { degrees: 180.0 / std::f64::consts::PI }, ANY, 5.0, Some(0.0)).unwrap();
        radians.update(Some(5.0), 0.0, false);
        assert!((radians.value() - std::f64::consts::FRAC_PI_4).abs() < 1e-3, "{}", radians.value());
    }

    /// A bound set while the hand pulls (the largest size a tool found it can make) stops the
    /// value there at once, and the hand going on past it moves nothing; coming back within it the
    /// value follows the hand again, one to one, with no jump. Taken off, the value is where the
    /// hand is. A least above the most gives way to the most; a bound that is not a number is none.
    #[test]
    fn a_bound_set_while_pulling_stops_the_value_where_it_is() {
        let mut d = Drag::linear(2.0, MM, (0.1, f64::INFINITY), 1.0, Some(0.0)).unwrap();
        d.update(Some(5.0), 0.0, false);
        assert!(close(d.value(), 7.0));
        d.bound((0.1, 3.2));
        assert!(close(d.value(), 3.2), "brought in at once: {}", d.value());
        d.update(Some(9.0), 0.0, false);
        assert!(close(d.value(), 3.2), "the hand goes on, the value waits");
        d.update(Some(0.5), 0.0, false);
        assert!(close(d.value(), 2.5), "back within: under the hand again, {}", d.value());
        d.update(Some(-10.0), 0.0, false);
        assert!(close(d.value(), 0.1), "and never below the least");
        d.bound((0.1, f64::INFINITY));
        d.update(Some(6.0), 0.0, false);
        assert!(close(d.value(), 8.0), "no bound: where the hand is, {}", d.value());
        d.bound((5.0, 1.0));
        assert!(close(d.value(), 5.0), "swapped: {}", d.value());
        d.bound((4.0, 1.0));
        assert!(close(d.value(), 4.0), "{}", d.value());
        d.bound((f64::NAN, f64::NAN));
        d.update(Some(7.0), 0.0, false);
        assert!(close(d.value(), 9.0), "{}", d.value());
        // Snapping keeps to the bound as well.
        let mut snap = Drag::linear(1.0, MM, ANY, 1.0, Some(0.0)).unwrap();
        snap.update(Some(0.0), 0.0, true);
        snap.update(Some(6.0), 0.0, true);
        assert_eq!(snap.value(), 7.0);
        snap.bound((0.0, 4.5));
        assert_eq!(snap.value(), 4.5);
        snap.update(Some(8.0), 0.0, true);
        assert_eq!(snap.value(), 4.5);
    }

    /// A hand whose place along the line is not known (a ray along the line, a lost controller, a
    /// number that is not one) moves nothing; a handle taken that way starts from where the hand
    /// is first known. Values, reaches and heights that are not numbers take no handle at all.
    #[test]
    fn what_is_not_a_number_moves_nothing() {
        let mut d = Drag::linear(5.0, MM, ANY, 1.0, Some(0.0)).unwrap();
        d.update(Some(2.0), 0.0, false);
        for at in [None, Some(f64::NAN), Some(f64::INFINITY)] {
            assert_eq!(d.update(at, f32::NAN, false), None, "{at:?}");
            assert!(close(d.value(), 7.0));
        }
        d.update(Some(3.0), 0.0, false);
        assert!(close(d.value(), 8.0), "on from where it was last known");
        // Taken with the hand's place unknown: no jump when it is found.
        let mut late = Drag::linear(5.0, MM, ANY, 1.0, None).unwrap();
        assert_eq!(late.update(None, 0.0, false), None);
        late.update(Some(123.0), 0.0, false);
        assert_eq!(late.value(), 5.0);
        late.update(Some(125.0), 0.0, false);
        assert!(close(late.value(), 7.0));
        assert!(Drag::linear(5.0, MM, ANY, 1.0, Some(f64::NAN)).is_some_and(|d| d.origin.is_none()));
        for (value, reach) in [(f64::NAN, 1.0), (f64::INFINITY, 1.0), (1.0, 0.0), (1.0, -2.0), (1.0, f64::NAN), (1.0, f64::INFINITY)] {
            assert!(Drag::linear(value, MM, ANY, reach, Some(0.0)).is_none(), "{value} {reach}");
        }
        for (value, height) in [(f64::NAN, 1.0), (1.0, 0.0), (1.0, f64::NAN), (1.0, f64::INFINITY)] {
            assert!(Drag::lean(value, DEGREES, ANY, height, Some(0.0)).is_none(), "{value} {height}");
        }
        // A wall measured downward is as tall.
        let mut down = Drag::lean(0.0, DEGREES, ANY, -10.0, Some(0.0)).unwrap();
        down.update(Some(10.0), 0.0, false);
        assert!(close(down.value(), 45.0));
    }

    /// A ray is on an arrow where it passes within the reach of it, which grows with the
    /// distance; a grab ball touches it where the two overlap. Behind the ray's start is not on
    /// the ray.
    #[test]
    fn a_ray_and_a_ball_find_the_arrow() {
        let arrow = Arrow::at([0.0, 1.0, -0.5], [0.0, 2.0, 0.0], false).unwrap();
        assert!(near(arrow.foot, [0.0, 1.0 + ARROW_LIFT, -0.5]) && near(arrow.axis, [0.0, 1.0, 0.0]));
        assert!(near(arrow.tip(), [0.0, 1.0 + ARROW_LIFT + ARROW_LENGTH, -0.5]));
        // Turned over it points the other way from the same point, through a way square to it.
        assert_eq!(arrow.turned(0.0), arrow);
        assert_eq!(arrow.turned(f64::NAN), arrow);
        let over = arrow.turned(1.0);
        assert!(near(over.axis, [0.0, -1.0, 0.0]) && near(over.foot, [0.0, 1.0 - ARROW_LIFT, -0.5]), "{over:?}");
        let half = arrow.turned(0.5);
        assert!(dot(half.axis, arrow.axis).abs() < 1e-9 && (length(half.axis) - 1.0).abs() < 1e-9, "{half:?}");
        let level = Arrow::at([0.0, 1.0, -0.5], [1.0, 0.0, 0.0], false).unwrap().turned(0.5);
        assert!(level.axis[1].abs() < 1e-9 && dot(level.axis, [1.0, 0.0, 0.0]).abs() < 1e-9, "a level arrow turns level: {level:?}");
        // Straight at its middle from half a metre: on it, at its line.
        let on = arrow.ray([0.0, 1.03, 0.0], [0.0, 0.0, -1.0]).unwrap();
        assert!(close(on.along, 0.5) && on.nearness < 1e-9 && near(on.at, [0.0, 1.03, -0.5]), "{on:?}");
        // A centimetre beside it: within the reach. Two beside it: off it.
        assert!(arrow.ray([0.01, 1.03, 0.0], [0.0, 0.0, -1.0]).is_some_and(|on| on.nearness > 0.5));
        assert_eq!(arrow.ray([0.02, 1.03, 0.0], [0.0, 0.0, -1.0]), None);
        // From three metres the reach is six centimetres.
        assert!(arrow.ray([0.05, 1.03, 2.5], [0.0, 0.0, -1.0]).is_some());
        assert_eq!(arrow.ray([0.07, 1.03, 2.5], [0.0, 0.0, -1.0]), None);
        // Pointing away from it.
        assert_eq!(arrow.ray([0.0, 1.03, 0.0], [0.0, 0.0, 1.0]), None);
        assert_eq!(arrow.ray([f64::NAN, 1.03, 0.0], [0.0, 0.0, -1.0]), None);
        // A hot arrow is bigger: a ray just past the tip of a plain one is on it.
        let hot = Arrow::at([0.0, 1.0, -0.5], [0.0, 1.0, 0.0], true).unwrap();
        assert!(hot.tip()[1] > arrow.tip()[1] + 0.01);
        // The ball: a centimetre across its radius, its middle 1.5 cm from the stem.
        assert!(arrow.touched([0.015, 1.03, -0.5], 0.01).is_some());
        assert_eq!(arrow.touched([0.03, 1.03, -0.5], 0.01), None);
        assert!(arrow.touched([0.03, 1.03, -0.5], 0.03).is_some(), "a bigger ball");
        assert_eq!(arrow.touched([0.0, 1.03, -0.5], f64::NAN), None);
        assert_eq!(Arrow::at([0.0; 3], [0.0; 3], false), None);
        assert_eq!(Arrow::at([f64::NAN; 3], [0.0, 1.0, 0.0], false), None);
    }

    /// An arrow's triangles all face out of it, its stem round its line and its tip at its end,
    /// and there are as many as [`ARROW_VERTICES`] says.
    #[test]
    fn an_arrows_triangles_face_out_of_it() {
        for axis in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.3, -0.5, 0.8]] {
            let arrow = Arrow::at([0.2, 1.0, -0.4], axis, true).unwrap();
            let mut out = Vec::new();
            arrow.mesh(&mut out, [1.0, 0.5, 0.0]);
            assert_eq!(out.len(), ARROW_VERTICES);
            let tip = arrow.tip();
            let p = |v: &Vertex| v.position.map(f64::from);
            for t in out.chunks(3) {
                let (a, b, c) = (p(&t[0]), p(&t[1]), p(&t[2]));
                let normal = unit(cross(sub(b, a), sub(c, a))).expect("a triangle with an area");
                let centre = scale(add(add(a, b), c), 1.0 / 3.0);
                // Out of the arrow: away from its line (the stem's and the head's sides), or
                // back along it (its foot and the head's base, which are flat).
                let from_foot = sub(centre, arrow.foot);
                let radial = sub(from_foot, scale(arrow.axis, dot(from_foot, arrow.axis)));
                let flat_end = dot(normal, arrow.axis) < -0.999;
                assert!(flat_end || dot(normal, radial) > 0.0, "{axis:?}: a triangle faces in");
                assert!(t.iter().all(|v| v.colour[3] == 1.0 && v.colour.iter().all(|c| c.is_finite())));
            }
            let far = out.iter().map(|v| dot(sub(p(v), arrow.foot), arrow.axis)).fold(f64::MIN, f64::max);
            assert!((far - ARROW_LENGTH * HOT_GROW).abs() < 1e-6, "{far}");
            assert!(out.iter().any(|v| length(sub(p(v), tip)) < 1e-6));
        }
    }

    /// A ray is on an outline at the piece it passes nearest, which says which way the line runs
    /// there; a ball touches the piece nearest its middle; a line of fewer than two points is
    /// none.
    #[test]
    fn a_ray_and_a_ball_find_the_outline() {
        // A square of 20 cm in the level plane a metre up, half a metre ahead.
        let square = [[-0.1, 1.0, -0.6], [0.1, 1.0, -0.6], [0.1, 1.0, -0.4], [-0.1, 1.0, -0.4]];
        // Down onto the middle of its right side.
        let on = loop_ray(&square, [0.1, 1.5, -0.5], [0.0, -1.0, 0.0]).unwrap();
        assert!(near(on.on.at, [0.1, 1.0, -0.5]) && close(on.on.along, 0.5), "{on:?}");
        assert!(near(on.tangent, [0.0, 0.0, 1.0]), "{on:?}");
        // The closing piece, from the last point back to the first.
        let closing = loop_ray(&square, [-0.1, 1.5, -0.5], [0.0, -1.0, 0.0]).unwrap();
        assert!(near(closing.tangent, [0.0, 0.0, -1.0]) && near(closing.on.at, [-0.1, 1.0, -0.5]));
        // Onto its middle: on no piece. An outline is thinner to point at than an arrow.
        assert_eq!(loop_ray(&square, [0.0, 1.5, -0.5], [0.0, -1.0, 0.0]), None);
        assert!(loop_ray(&square, [0.106, 1.5, -0.5], [0.0, -1.0, 0.0]).is_some());
        assert_eq!(loop_ray(&square, [0.11, 1.5, -0.5], [0.0, -1.0, 0.0]), None);
        // The ball.
        let touch = loop_touch(&square, [0.0, 1.01, -0.39], 0.01).unwrap();
        assert!(near(touch.on.at, [0.0, 1.0, -0.4]) && near(touch.tangent, [-1.0, 0.0, 0.0]), "{touch:?}");
        assert_eq!(loop_touch(&square, [0.0, 1.05, -0.5], 0.01), None);
        assert_eq!(loop_touch(&square, [0.0, 1.0, -0.4], f64::NAN), None);
        assert_eq!(loop_ray(&square[..1], [0.1, 1.5, -0.5], [0.0, -1.0, 0.0]), None);
        assert_eq!(loop_ray(&[], [0.1, 1.5, -0.5], [0.0, -1.0, 0.0]), None);
        // Drawn: a strip a piece, the closing one too.
        let mut out = Vec::new();
        loop_mesh(&mut out, &square, [0.0, 1.6, 0.0], OUTLINE_HALF_WIDTH, [0.2, 0.4, 0.6]);
        assert_eq!(out.len(), 4 * 12);
    }

    /// A long outline is thinned to what is drawn; a short one is left as it is.
    #[test]
    fn a_long_outline_is_thinned() {
        let ring = |n: usize| (0..n).map(|k| [k as f64, 0.0, 0.0]).collect::<Vec<_>>();
        let loops = vec![ring(1000), ring(8), ring(200)];
        let thin = thinned(&loops, MAX_OUTLINE_SEGMENTS);
        let total: usize = thin.iter().map(Vec::len).sum();
        assert!(total <= MAX_OUTLINE_SEGMENTS + 8, "{total}");
        assert!(thin.iter().all(|l| l.len() >= 3), "{:?}", thin.iter().map(Vec::len).collect::<Vec<_>>());
        assert_eq!(thin[0][0], [0.0, 0.0, 0.0]);
        assert_eq!(thinned(&loops[1..2], MAX_OUTLINE_SEGMENTS), loops[1..2].to_vec());
        assert!(thinned(&[], 10).is_empty());
    }

    /// The nearest point of a piece to a ray is found ahead of the ray's start only, and at the
    /// piece's ends where the ray passes beyond them.
    #[test]
    fn a_ray_meets_a_piece_within_its_ends() {
        let (a, b) = ([0.0, 0.0, -1.0], [1.0, 0.0, -1.0]);
        let mid = ray_to_segment([0.5, 0.2, 0.0], [0.0, 0.0, -1.0], a, b).unwrap();
        assert!(close(mid.gap, 0.2) && close(mid.along, 1.0) && near(mid.at, [0.5, 0.0, -1.0]));
        let past = ray_to_segment([2.0, 0.0, 0.0], [0.0, 0.0, -1.0], a, b).unwrap();
        assert!(close(past.gap, 1.0) && near(past.at, b));
        let behind = ray_to_segment([0.5, 0.0, -3.0], [0.0, 0.0, -1.0], a, b).unwrap();
        assert!(close(behind.along, 0.0) && close(behind.gap, 2.0), "{behind:?}");
        // A piece of no length is its point; a ray along the piece is nearest its near end.
        let point = ray_to_segment([0.0, 0.3, 0.0], [0.0, 0.0, -1.0], a, a).unwrap();
        assert!(close(point.gap, 0.3) && near(point.at, a));
        let along = ray_to_segment([-1.0, 0.1, -1.0], [1.0, 0.0, 0.0], a, b).unwrap();
        assert!(close(along.gap, 0.1));
        assert_eq!(ray_to_segment([0.0; 3], [0.0; 3], a, b), None);
        assert_eq!(ray_to_segment([0.0; 3], [0.0, 0.0, -1.0], [f64::NAN; 3], b), None);
        assert_eq!(point_to_segment([f64::NAN; 3], a, b), None);
        assert!(close(point_to_segment([0.25, 0.5, -1.0], a, b).unwrap().gap, 0.5));
        assert!(close(reach(0.1), RAY_REACH) && close(reach(2.0), 0.04) && close(reach(f64::NAN), RAY_REACH));
    }
}
