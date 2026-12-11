//! Drawing a sketch with the hand (docs/vr.md, "Drawing a sketch"): the maths of the right
//! trigger's gestures, free of the app and the headset.
//!
//! - **A press or a drag.** The trigger goes down with the ray on a point; it is a drag once the
//!   ray has swept more than [`DRAG_DEGREES`] off that point ([`Drag`]): an angle, so the same at
//!   arm's length and across the room, and the same whether the hand turns or moves.
//! - **Sizes.** What the readout says of the shape being drawn ([`sizes`]): a line's length and
//!   angle, a rectangle's width and height, a circle's diameter, an arc's radius and angle.
//! - **Snapping.** With the left trigger held the shape's size goes to whole steps of the level
//!   ([`sized`]): the line's length (its direction kept), the rectangle's width and height, the
//!   circle's diameter, the arc's radius; never to nothing.
//! - **Fine.** With the left stick held back the point being placed moves a tenth of the ray's
//!   movement from where it was when the stick went back ([`Fine`], on `scrub::Follow`'s fine
//!   level), so small sizes can be set by hand.
//! - **The tool carousel.** Over the right stick the drawing tools stand in a row that fades out
//!   toward its ends, the kind of shape the stick's left and right go to either side of the
//!   current tool, its other ways of drawing peeking out above and below ([`carousel_frame`],
//!   [`carousel_spot`]), sliding to its new place when the tool changes ([`slide_left`]).
//!
//! Points here are in the sketch's own plane (millimetres, its x and y), the carousel's in the
//! room (metres).

use crate::scrub::{Follow, Level, Quantity, on_grid};
use crate::vector::{dot, sub, unit};

/// How far the ray sweeps off the point the trigger went down on before the press is a drag
/// (degrees): more than a hand's shake and the turn a trigger's pull gives the controller, little
/// enough that drawing feels immediate (about 1.3 cm at half a metre). A first guess, to tune in
/// the headset.
pub const DRAG_DEGREES: f64 = 1.5;

/// How near two points of the sketch are the same point (millimetres): a polyline closed on its
/// first point.
pub const SAME_POINT: f64 = 1e-6;

/// The angle (degrees) between the ray from `origin` along `direction` and the line from
/// `origin` to `at`: how far the ray has swept off `at`. `None` where a number is not one or a
/// direction is none (`at` on the ray's start).
pub fn swept(at: [f64; 3], origin: [f64; 3], direction: [f64; 3]) -> Option<f64> {
    let to = unit(sub(at, origin))?;
    let along = unit(direction)?;
    let angle = dot(to, along).clamp(-1.0, 1.0).acos().to_degrees();
    angle.is_finite().then_some(angle)
}

/// A press of the trigger, watched for becoming a drag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    /// Where the ray was when the trigger went down (any frame in which the rays are given, as
    /// long as both are in the same one: the room, or the design).
    at: [f64; 3],
    dragged: bool,
}

impl Drag {
    /// A press with the ray on `at`. `None` where it is not a point.
    pub fn new(at: [f64; 3]) -> Option<Drag> {
        at.iter().all(|v| v.is_finite()).then_some(Drag { at, dragged: false })
    }

    /// A press that is a drag from the start (one that was watched elsewhere first).
    pub fn dragging(at: [f64; 3]) -> Option<Drag> {
        Drag::new(at).map(|d| Drag { dragged: true, ..d })
    }

    /// The ray now from `origin` along `direction`: whether the press became a drag this time
    /// (it stays one once it is).
    pub fn update(&mut self, origin: [f64; 3], direction: [f64; 3]) -> bool {
        if self.dragged {
            return false;
        }
        self.dragged = swept(self.at, origin, direction).is_some_and(|a| a > DRAG_DEGREES);
        self.dragged
    }

    /// Whether the ray has swept past [`DRAG_DEGREES`] since the press.
    pub fn dragged(&self) -> bool {
        self.dragged
    }

    /// Where the press was.
    pub fn at(&self) -> [f64; 3] {
        self.at
    }
}

/// What a drawing tool draws, as far as its sizes go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A line from the last point: its length and angle.
    Line,
    /// A rectangle by two opposite corners: its width and height.
    Corners,
    /// A rectangle by its middle and a corner: its width and height.
    Centred,
    /// A circle by its centre and a point on it: its diameter.
    Circle,
    /// An arc by its start, its end and a point it passes through: the chord, then its radius
    /// and angle.
    Arc,
    /// A polygon by its centre and a corner: its radius.
    Polygon,
    /// A slot by its two centres and a point on its side: its length, then its width.
    Slot,
}

/// A shape's sizes, as the readout says them (millimetres, degrees).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sizes {
    /// A line: its length, and its angle from the sketch's x (−180° to 180°).
    Line {
        length: f64,
        angle: f64,
    },
    /// A rectangle.
    Box {
        width: f64,
        height: f64,
    },
    Circle {
        diameter: f64,
    },
    /// A polygon's centre to a corner.
    Radius {
        radius: f64,
    },
    /// An arc's start to its end, or a slot's centre to centre, before the last point.
    Length {
        length: f64,
    },
    /// An arc: its radius, and the angle it sweeps from its start to its end.
    Arc {
        radius: f64,
        angle: f64,
    },
    Slot {
        length: f64,
        width: f64,
    },
}

fn sub2(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn add2(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn scale2(a: [f64; 2], s: f64) -> [f64; 2] {
    [a[0] * s, a[1] * s]
}

fn length2(a: [f64; 2]) -> f64 {
    a[0].hypot(a[1])
}

fn unit2(a: [f64; 2]) -> Option<[f64; 2]> {
    let l = length2(a);
    (l.is_finite() && l > 1e-12).then(|| scale2(a, 1.0 / l))
}

fn cross2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn finite2(a: [f64; 2]) -> bool {
    a.iter().all(|v| v.is_finite())
}

/// The circle through `a`, `b` and `c`: its centre and radius. `None` for three points on a line.
pub fn circle_through(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> Option<([f64; 2], f64)> {
    let (ab, ac) = (sub2(b, a), sub2(c, a));
    let d = 2.0 * cross2(ab, ac);
    let span = length2(ab).max(length2(ac)).max(1e-12);
    if !(d.is_finite() && d.abs() > 1e-12 * span * span) {
        return None;
    }
    let (ab2, ac2) = (ab[0] * ab[0] + ab[1] * ab[1], ac[0] * ac[0] + ac[1] * ac[1]);
    let centre = [a[0] + (ac[1] * ab2 - ab[1] * ac2) / d, a[1] + (ab[0] * ac2 - ac[0] * ab2) / d];
    let radius = length2(sub2(a, centre));
    (finite2(centre) && radius.is_finite()).then_some((centre, radius))
}

/// The angle (degrees, 0 to 360) an arc about `centre` sweeps from `start` to `end` passing
/// `through`.
fn sweep(centre: [f64; 2], start: [f64; 2], end: [f64; 2], through: [f64; 2]) -> f64 {
    let angle = |p: [f64; 2]| {
        let d = sub2(p, centre);
        d[1].atan2(d[0])
    };
    let tau = std::f64::consts::TAU;
    let a0 = angle(start);
    let ccw = (angle(end) - a0).rem_euclid(tau);
    let via = (angle(through) - a0).rem_euclid(tau);
    let turned = if via <= ccw { ccw } else { tau - ccw };
    turned.to_degrees()
}

/// What the readout says of `shape` with `points` placed (the sketch's plane) and the next one
/// at `at`; `None` before its first point, or where a number is not one.
pub fn sizes(shape: Shape, points: &[[f64; 2]], at: [f64; 2]) -> Option<Sizes> {
    let first = *points.first()?;
    if !finite2(at) || !points.iter().all(|p| finite2(*p)) {
        return None;
    }
    let d = sub2(at, first);
    let sizes = match (shape, points) {
        (Shape::Line, _) => {
            let from = *points.last()?;
            let v = sub2(at, from);
            Sizes::Line { length: length2(v), angle: v[1].atan2(v[0]).to_degrees() }
        }
        (Shape::Corners, [_]) => Sizes::Box { width: d[0].abs(), height: d[1].abs() },
        (Shape::Centred, [_]) => Sizes::Box { width: 2.0 * d[0].abs(), height: 2.0 * d[1].abs() },
        (Shape::Circle, [_]) => Sizes::Circle { diameter: 2.0 * length2(d) },
        (Shape::Polygon, [_]) => Sizes::Radius { radius: length2(d) },
        (Shape::Arc | Shape::Slot, [_]) => Sizes::Length { length: length2(d) },
        (Shape::Arc, [start, end]) => match circle_through(*start, *end, at) {
            Some((centre, radius)) => Sizes::Arc { radius, angle: sweep(centre, *start, *end, at) },
            None => Sizes::Length { length: length2(sub2(*end, *start)) },
        },
        (Shape::Slot, [a, b]) => {
            let along = sub2(*b, *a);
            let width = unit2(along).map_or(0.0, |u| 2.0 * cross2(u, sub2(at, *a)).abs());
            Sizes::Slot { length: length2(along), width }
        }
        _ => return None,
    };
    Some(sizes)
}

/// `size` (zero or more) on whole steps of `step`: the nearest, but never nothing for a size that
/// is something. `size` itself where `step` is none.
fn whole(size: f64, step: f64) -> f64 {
    if !(step.is_finite() && step > 0.0 && size.is_finite()) {
        return size;
    }
    let snapped = on_grid(size.abs(), step);
    if snapped <= 0.0 && size.abs() > 0.0 { step } else { snapped }
}

/// The next point of `shape` (with `points` placed, the next one at `at`) moved so that the
/// size it gives the shape is whole steps of `step` (millimetres): a line's length from its last
/// point along the way it points, a rectangle's width and height (each keeping its side), a
/// circle's diameter, a polygon's radius, an arc's chord and then its radius (the point slides
/// along the line from the new centre, so the arc stays on its side), a slot's length and then
/// its width. A size that is something never snaps to nothing. `at` as it is where there is no
/// size to snap (before the first point, a point with no direction from the last).
pub fn sized(shape: Shape, points: &[[f64; 2]], at: [f64; 2], step: f64) -> [f64; 2] {
    let Some(&first) = points.first() else { return at };
    if !(step.is_finite() && step > 0.0) || !finite2(at) {
        return at;
    }
    // Along the way from `from` to `at`, at whole steps of length.
    let along = |from: [f64; 2], factor: f64| match unit2(sub2(at, from)) {
        Some(u) => add2(from, scale2(u, whole(length2(sub2(at, from)) * factor, step) / factor)),
        None => at,
    };
    let snapped = match (shape, points) {
        (Shape::Line, _) => match points.last() {
            Some(last) => along(*last, 1.0),
            None => at,
        },
        (Shape::Arc | Shape::Slot | Shape::Polygon, [_]) => along(first, 1.0),
        (Shape::Circle, [_]) => along(first, 2.0),
        (Shape::Corners | Shape::Centred, [_]) => {
            let factor = if shape == Shape::Centred { 2.0 } else { 1.0 };
            let d = sub2(at, first);
            let side = |v: f64| whole(v.abs() * factor, step) / factor * if v < 0.0 { -1.0 } else { 1.0 };
            [first[0] + if d[0] == 0.0 { 0.0 } else { side(d[0]) }, first[1] + if d[1] == 0.0 { 0.0 } else { side(d[1]) }]
        }
        (Shape::Arc, [start, end]) => arc_radius(*start, *end, at, step).unwrap_or(at),
        (Shape::Slot, [a, b]) => match unit2(sub2(*b, *a)) {
            Some(u) => {
                let normal = [-u[1], u[0]];
                let off = dot2(sub2(at, *a), normal);
                let half = whole(2.0 * off.abs(), step) / 2.0 * if off < 0.0 { -1.0 } else { 1.0 };
                add2(at, scale2(normal, half - off))
            }
            None => at,
        },
        _ => at,
    };
    if finite2(snapped) { snapped } else { at }
}

/// The end `at` of a line from `from` turned about `from` so that the line's angle from the
/// sketch's X is whole steps of `step` degrees, its length kept: level and plumb exactly so (the
/// same y or the same x as `from`), so the line is made with that relation. `at` as it is for a
/// step that is none, or an end on its start.
pub fn angled(from: [f64; 2], at: [f64; 2], step: f64) -> [f64; 2] {
    let v = sub2(at, from);
    let length = length2(v);
    if !(step.is_finite() && step > 0.0 && length.is_finite() && length > 0.0 && finite2(from)) {
        return at;
    }
    let steps = (v[1].atan2(v[0]).to_degrees() / step).round();
    let degrees = (steps * step).rem_euclid(360.0);
    let quarter = (degrees / 90.0).round();
    let turned = if (degrees - quarter * 90.0).abs() <= 1e-9 {
        match quarter.rem_euclid(4.0) as i64 {
            0 => [from[0] + length, from[1]],
            1 => [from[0], from[1] + length],
            2 => [from[0] - length, from[1]],
            _ => [from[0], from[1] - length],
        }
    } else {
        let radians = degrees.to_radians();
        [from[0] + length * radians.cos(), from[1] + length * radians.sin()]
    };
    if finite2(turned) { turned } else { at }
}

fn dot2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// The point through which an arc from `start` to `end` has a radius of whole steps of `step`,
/// nearest `through`: the centre stays on the side of the chord it was on, the radius is at least
/// half the chord, and the point is where the line from the new centre to `through` meets the new
/// arc. `None` for three points on a line.
fn arc_radius(start: [f64; 2], end: [f64; 2], through: [f64; 2], step: f64) -> Option<[f64; 2]> {
    let (centre, radius) = circle_through(start, end, through)?;
    let chord = sub2(end, start);
    let half = length2(chord) / 2.0;
    let u = unit2(chord)?;
    let normal = [-u[1], u[0]];
    let middle = add2(start, scale2(chord, 0.5));
    let side = dot2(sub2(centre, middle), normal);
    let mut r = whole(radius, step);
    // Never shorter than half the chord: a smaller circle does not reach both ends.
    while r < half {
        r += step;
    }
    let h = (r * r - half * half).max(0.0).sqrt() * if side < 0.0 { -1.0 } else { 1.0 };
    let new_centre = add2(middle, scale2(normal, h));
    let toward = unit2(sub2(through, new_centre))?;
    let point = add2(new_centre, scale2(toward, r));
    finite2(point).then_some(point)
}

/// The level's step for a length (millimetres) in a design whose length unit is `unit_mm`
/// millimetres long: 10, 1 and 0.1 mm for millimetres (the power of ten nearest them in another
/// unit, as a handle's), at the large, normal and fine level.
pub fn step_mm(level: Level, unit_mm: f64) -> f64 {
    let unit = if unit_mm.is_finite() && unit_mm > 0.0 { unit_mm } else { 1.0 };
    Quantity::Length { mm: unit }.step(level) * unit
}

/// The step a snapped size keeps to (millimetres) at `level` with the snapping's centre `centre`
/// powers of ten from the normal step ([`Quantity::grid`]), in a design whose length unit is
/// `unit_mm` millimetres long: [`step_mm`] at the centre's middle.
pub fn grid_mm(level: Level, centre: i32, unit_mm: f64) -> f64 {
    let unit = if unit_mm.is_finite() && unit_mm > 0.0 { unit_mm } else { 1.0 };
    Quantity::Length { mm: unit }.grid(level, centre) * unit
}

/// The point being placed, following a tenth of the ray's movement on the sketch's plane from
/// where both were when the stick went back (`scrub::Follow` at its fine level, one for each of
/// the plane's directions, in millimetres: the tenth is the fine level's, and the point is kept
/// to a hundredth of a millimetre).
#[derive(Clone, Debug, PartialEq)]
pub struct Fine {
    x: Follow,
    y: Follow,
}

impl Fine {
    /// The point at `at` from now on following the ray's point on the plane, now at `travel`, at
    /// a tenth of its movement (millimetres). `None` where a number is not one.
    pub fn start(at: [f64; 2], travel: [f64; 2]) -> Option<Fine> {
        let follow = |value: f64, travel: f64| {
            let mut f = Follow::start(value, Quantity::Length { mm: 1.0 }, travel)?;
            // The stick held back: the fine level from here on.
            f.update(None, -1.0, false);
            Some(f)
        };
        Some(Fine { x: follow(at[0], travel[0])?, y: follow(at[1], travel[1])? })
    }

    /// The ray's point on the plane now at `travel` (`None`: not known this frame, nothing
    /// moves): where the point is (millimetres).
    pub fn update(&mut self, travel: Option<[f64; 2]>) -> [f64; 2] {
        self.x.update(travel.map(|t| t[0]), -1.0, false);
        self.y.update(travel.map(|t| t[1]), -1.0, false);
        self.at()
    }

    /// Where the point is now (millimetres).
    pub fn at(&self) -> [f64; 2] {
        [self.x.value(), self.y.value()]
    }
}

/// The mark where the drawn point is snapped (the room, metres), seen from `head`: a diamond round
/// it for a point, a cross on it for a place on a curve, turned toward the head, half as wide as
/// `per_metre` of its distance from the head, within `half`. As segments, for the preview's lines.
/// None where a number is not one or the point is on the head.
pub fn snap_mark(at: [f64; 3], head: [f64; 3], point: bool, per_metre: f64, half: std::ops::RangeInclusive<f64>) -> Vec<[[f64; 3]; 2]> {
    let toward = sub(head, at);
    let away = crate::vector::length(toward);
    let Some(toward) = unit(toward).filter(|_| away.is_finite() && crate::vector::finite(at)) else { return Vec::new() };
    // Across the line of sight, level where that can be; and up across both.
    let across = unit([toward[2], 0.0, -toward[0]]).unwrap_or([1.0, 0.0, 0.0]);
    let up = crate::vector::cross(toward, across);
    let h = (away * per_metre).clamp(*half.start(), *half.end());
    let p = |a: f64, u: f64| [0, 1, 2].map(|k| at[k] + (across[k] * a + up[k] * u) * h);
    if point {
        let corners = [p(1.0, 0.0), p(0.0, 1.0), p(-1.0, 0.0), p(0.0, -1.0)];
        (0..4).filter_map(|i| Some([*corners.get(i)?, *corners.get((i + 1) % 4)?])).collect()
    } else {
        let k = std::f64::consts::FRAC_1_SQRT_2;
        vec![[p(-k, -k), p(k, k)], [p(-k, k), p(k, -k)]]
    }
}

/// The next tool along `cycle` from `current` (`forward`), or the one before; from a tool not in
/// it, the first going forward and the last going back. `None` for an empty cycle.
pub fn next_tool<'a>(cycle: &[&'a str], current: &str, forward: bool) -> Option<&'a str> {
    let n = cycle.len();
    if n == 0 {
        return None;
    }
    let k = match (cycle.iter().position(|c| *c == current), forward) {
        (Some(k), true) => (k + 1) % n,
        (Some(k), false) => (k + n - 1) % n,
        (None, true) => 0,
        (None, false) => n - 1,
    };
    cycle.get(k).copied()
}

/// The tool carousel over the right stick, along its row (the kinds of shape, left and right of
/// the middle one): how far from the middle each place is (in sizes of the middle icon, the middle
/// first, then the first and the second place each side), how big an icon there is (a share of
/// the middle one's size) and how much of its colour it keeps (the rest greyed toward the card's).
/// First guesses, to tune in the headset.
const ROW_AT: [f64; 3] = [0.0, 1.05, 1.85];
const ROW_SIZE: [f64; 3] = [1.0, 0.7, 0.45];
const ROW_FADE: [f64; 3] = [1.0, 0.45, 0.12];

/// How many places from the middle the row shows (either way): an icon fades out on its way
/// there, and nothing past it is drawn.
pub const CAROUSEL_REACH: f64 = 2.5;

/// The middle kind's other ways of drawing it, above and below the middle icon: how far up or down
/// (middle sizes), how far back behind it (so the middle one hides part of them and they peek
/// out), how big and how much of their colour. Past [`PEEK_REACH`] places nothing is drawn.
const PEEK_AT: f64 = 0.62;
const PEEK_BACK: f64 = 0.5;
const PEEK_SIZE: f64 = 0.6;
const PEEK_FADE: f64 = 0.3;
const PEEK_REACH: f64 = 1.5;

/// How long the carousel slides to its new place when the tool changes (seconds).
pub const CAROUSEL_SLIDE_SECONDS: f64 = 0.12;

/// One place of the tool carousel ([`carousel_spot`]): where its icon's middle is from the
/// carousel's (its right, its up and its out toward the eye, in sizes of the middle icon), how big
/// it is (a share of the middle one's size) and how much of its colour it keeps (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: [f64; 3],
    pub size: f64,
    pub fade: f64,
}

/// `table` (the middle, one place out, two places out) at `x` places out, on between them in
/// straight steps; from two places out to `reach` the last step goes on for `at`, while a size or
/// a fade (`to_nothing`) goes to nothing there.
fn along(table: [f64; 3], x: f64, reach: f64, to_nothing: bool) -> f64 {
    let x = x.abs();
    let [a, b, c] = table;
    if x <= 1.0 {
        a + (b - a) * x
    } else if x <= 2.0 {
        b + (c - b) * (x - 1.0)
    } else if to_nothing {
        c * (1.0 - (x - 2.0) / (reach - 2.0).max(1e-9)).max(0.0)
    } else {
        c + (c - b) * (x - 2.0)
    }
}

/// The place `across` places right of the carousel's middle (left, below nothing) and `down`
/// places below it (up, below nothing), places in between too (as it slides): along the row the
/// icons shrink and fade toward its ends; up and down, the middle kind's other ways peek out from
/// behind the middle icon, small and faded. `None` past the row's [`CAROUSEL_REACH`] or the
/// peeks' reach, and for a number that is not one.
pub fn carousel_spot(across: f64, down: f64) -> Option<Spot> {
    if !(across.is_finite() && down.is_finite()) || across.abs() > crate::tune!(CAROUSEL_REACH) || down.abs() > crate::tune!(PEEK_REACH) {
        return None;
    }
    let x = across.abs();
    let y = down.abs();
    // Up and down: on to the peek's place in one step, then fading out to the reach.
    let (rise, back, size, fade) = if y <= 1.0 {
        (crate::tune!(PEEK_AT) * y, crate::tune!(PEEK_BACK) * y, 1.0 + (crate::tune!(PEEK_SIZE) - 1.0) * y, 1.0 + (crate::tune!(PEEK_FADE) - 1.0) * y)
    } else {
        let out = (1.0 - (y - 1.0) / (crate::tune!(PEEK_REACH) - 1.0)).max(0.0);
        (crate::tune!(PEEK_AT) * y, crate::tune!(PEEK_BACK), crate::tune!(PEEK_SIZE) * out, crate::tune!(PEEK_FADE) * out)
    };
    let spot = Spot {
        at: [across.signum() * along(ROW_AT, x, crate::tune!(CAROUSEL_REACH), false), -down.signum() * rise, -back],
        size: along(ROW_SIZE, x, crate::tune!(CAROUSEL_REACH), true) * size,
        fade: along(ROW_FADE, x, crate::tune!(CAROUSEL_REACH), true) * fade,
    };
    (spot.size > 1e-6).then_some(spot)
}

/// How many places the carousel still has to slide, `since` seconds after it moved one: one at
/// first, easing out to nothing over [`CAROUSEL_SLIDE_SECONDS`] (quick at first, settling
/// gently). Nothing for a time that is not one.
pub fn slide_left(since: f64) -> f64 {
    if !since.is_finite() || since >= crate::tune!(CAROUSEL_SLIDE_SECONDS) {
        return 0.0;
    }
    (1.0 - since.max(0.0) / crate::tune!(CAROUSEL_SLIDE_SECONDS)).powi(3)
}

/// The sketch's tool ring about the laser pointer's centre point on the right controller (the
/// carousel's tools around the controller's front end, lying face up): the front icon's size
/// (metres), and how many places it shows either side of the front one (its spread, a setting,
/// is the angle between the outermost places' middles, these spaced evenly in it).
pub const RING_SIZE: f64 = 0.022;
pub const RING_PLACES: f64 = 2.0;

/// How big the tools beside the front one are (a share of its size: one place out, and the
/// outermost), and how long the ring takes to come into focus or out of it (seconds).
pub const RING_NEAR_SHARE: f64 = 0.52;

/// How long the step from a place beside the front one to the next one out is, as a share of the
/// step from the front one to its neighbours: under 1, the outer tools stand closer in.
pub const RING_FAR_STEP: f64 = 0.8;
pub const RING_FAR_SHARE: f64 = 0.27;
pub const RING_FOCUS_SECONDS: f64 = 0.15;

/// The front tool's other ways of drawing: the dots' size (metres), and how much of their colour
/// they keep while the stick's forward and back pick nothing (they size the grab sphere then).
pub const RING_DOT_SIZE: f64 = 0.004;
pub const RING_DOT_ASLEEP: f64 = 0.35;

/// The ring's shape, as the settings have it: its radius from the centre point (metres), the
/// angle between its outermost places' middles (degrees), and how far from the front place each
/// of the two variant dots stands (metres, one beyond it, one before it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingShape {
    pub radius: f64,
    pub spread_degrees: f64,
    pub dot_gap: f64,
    /// A factor on the icons' and the dots' sizes, and how opaque the tools beside the front one
    /// and the dots are while the ring is out of focus (0 to 1).
    pub scale: f64,
    pub unfocused: f64,
}

/// How long the ring takes to come into focus or go out of it (seconds).
pub fn ring_focus_seconds() -> f64 {
    crate::tune!(RING_FOCUS_SECONDS).clamp(0.01, 2.0)
}

/// How long a new way of drawing grows out of its dot into the front place, and the old one
/// shrinks into the other dot (seconds).
pub const VARIANT_SECONDS: f64 = 0.15;

/// The ring's frame: the centre point, and the laser pointer's right, up and forward.
pub type RingFrame = ([f64; 3], [[f64; 3]; 3]);

/// The place on the tool ring `across` places right of the front one (left, below nothing; places
/// in between as it turns) and `down` way from it toward a dot (−1: grown out of or shrunk into the
/// dot beyond it, 1: the one before it): its middle, its right, up and out (face up: out the
/// ray's up, its top outward from the centre), its side (metres) and how much of its colour it
/// keeps. Round the centre at the shape's radius, its [`RING_PLACES`] places either side spaced
/// evenly in its spread (the outermost places' middles at its ends), shrinking and fading as the
/// carousel's row does, out to half a place past the outermost (as the ring turns), past which
/// nothing is drawn. `None` there, or for numbers that are not ones.
pub fn ring_spot(frame: RingFrame, shape: RingShape, across: f64, down: f64) -> Option<(Spot, [[f64; 3]; 3])> {
    let (centre, [right, up, forward]) = frame;
    let places = crate::tune!(RING_PLACES).round().clamp(1.0, 3.0);
    // The first step out from the front, then shorter ones ([`RING_FAR_STEP`]), the outermost
    // places' middles at the spread's ends.
    let far = crate::tune!(RING_FAR_STEP).clamp(0.2, 2.0);
    let step = (shape.spread_degrees * 0.5 / (1.0 + (places - 1.0) * far)).clamp(1.0, 120.0);
    let reach = places + 0.5;
    if !(across.is_finite() && down.is_finite()) || across.abs() > reach {
        return None;
    }
    let out = across.abs();
    let angle = across.signum() * step * if out <= 1.0 { out } else { 1.0 + (out - 1.0) * far };
    let d = down.clamp(-1.0, 1.0);
    let radius = shape.radius - d * shape.dot_gap;
    let (s, c) = angle.to_radians().sin_cos();
    let way = [0, 1, 2].map(|k| right[k] * s + forward[k] * c);
    let at = [0, 1, 2].map(|k| centre[k] + way[k] * radius);
    // The front one whole, one place out [`RING_NEAR_SHARE`] of it, the outermost
    // [`RING_FAR_SHARE`]; past the outermost each fades out (its `fade`) by half a place.
    let x = across.abs();
    let (near, far) = (crate::tune!(RING_NEAR_SHARE).clamp(0.05, 1.0), crate::tune!(RING_FAR_SHARE).clamp(0.05, 1.0));
    let share = if x <= 1.0 {
        1.0 + (near - 1.0) * x
    } else if places > 1.0 {
        near + (far - near) * ((x - 1.0) / (places - 1.0)).min(1.0)
    } else {
        near
    };
    let fade = if x <= places { 1.0 } else { (1.0 - (x - places) / 0.5).max(0.0) };
    let size = crate::tune!(RING_SIZE) * shape.scale * share * fade * (1.0 - d.abs());
    let axes = [crate::vector::cross(way, up), way, up];
    (crate::vector::finite(at) && size > 1e-6).then_some((Spot { at, size, fade }, axes))
}

/// The two dots of the front tool's other ways of drawing: the shape's dot gap beyond the front
/// place and before it, each its middle and its side (metres).
pub fn ring_dots(frame: RingFrame, shape: RingShape) -> [([f64; 3], f64); 2] {
    let (centre, [_, _, forward]) = frame;
    let size = crate::tune!(RING_DOT_SIZE) * shape.scale;
    let at = |r: f64| [0, 1, 2].map(|k| centre[k] + forward[k] * r);
    [(at(shape.radius + shape.dot_gap), size), (at(shape.radius - shape.dot_gap), size)]
}

/// How much of its way a new way of drawing still has to grow, `since` seconds after it was
/// picked: one at first, easing out to nothing over [`VARIANT_SECONDS`].
pub fn variant_left(since: f64) -> f64 {
    if !since.is_finite() || since >= crate::tune!(VARIANT_SECONDS) {
        return 0.0;
    }
    (1.0 - since.max(0.0) / crate::tune!(VARIANT_SECONDS).max(1e-3)).powi(2)
}

/// How much of its colour a variant dot keeps while the stick's forward and back pick nothing.
pub fn ring_dot_asleep() -> f64 {
    crate::tune!(RING_DOT_ASLEEP).clamp(0.0, 1.0)
}

/// Where the tool carousel stands over a stick at `stick` (the room, metres), whose controller's
/// right, up and forward are `axes`: `lift` along its up and `ahead` along its forward. Its own
/// axes face the eye at `head`: its out toward it, its right the controller's right across the
/// line of sight (so the stick's left and right are the carousel's), its up across both. Without
/// a head (or with it at the carousel) its out is the controller's back. `None` for a place or axes
/// that are not numbers, or a right along the line of sight.
pub fn carousel_frame(stick: [f64; 3], axes: [[f64; 3]; 3], head: Option<[f64; 3]>, lift: f64, ahead: f64) -> Option<([f64; 3], [[f64; 3]; 3])> {
    let [right, up, forward] = axes;
    let middle = [0, 1, 2].map(|k| stick[k] + up[k] * lift + forward[k] * ahead);
    if !crate::vector::finite(middle) {
        return None;
    }
    let out = head.and_then(|h| unit(sub(h, middle))).or_else(|| unit(forward.map(|v| -v)))?;
    let across = unit(sub(right, crate::vector::scale(out, dot(right, out))))?;
    let up = crate::vector::cross(out, across);
    Some((middle, [across, up, out]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn near2(a: [f64; 2], b: [f64; 2]) -> bool {
        near(a[0], b[0]) && near(a[1], b[1])
    }

    /// A press is a drag once the ray sweeps past the threshold off where it went down, whether
    /// the hand turns or moves, and stays one; a shake within it is still a press.
    #[test]
    fn a_press_is_a_drag_once_the_ray_sweeps_past_the_threshold() {
        let mut drag = Drag::new([0.0, 0.0, 0.0]).unwrap();
        let above = [0.0, 0.0, 0.5];
        assert!(!drag.update(above, [0.0, 0.0, -1.0]), "on the point");
        // A shake: a degree off.
        let shake = [1f64.to_radians().tan(), 0.0, -1.0];
        assert!(!drag.update(above, shake) && !drag.dragged());
        // Turned two degrees.
        let turned = [2f64.to_radians().tan(), 0.0, -1.0];
        assert!(drag.update(above, turned) && drag.dragged());
        assert!(!drag.update(above, [0.0, 0.0, -1.0]) && drag.dragged(), "once a drag, always");
        // The hand moved sideways 2 cm at half a metre, pointing the same way: 2.3°.
        let mut moved = Drag::new([0.0, 0.0, 0.0]).unwrap();
        assert!(moved.update([0.02, 0.0, 0.5], [0.0, 0.0, -1.0]));
        assert!(Drag::new([f64::NAN, 0.0, 0.0]).is_none());
        assert!(Drag::dragging([0.0; 3]).unwrap().dragged());
        assert_eq!(swept([0.0; 3], [0.0; 3], [0.0, 0.0, 1.0]), None, "the point on the ray's start");
        assert_eq!(swept([1.0, 0.0, 0.0], [0.0; 3], [0.0; 3]), None, "a ray going nowhere");
    }

    /// The readout's sizes: a line's length and angle from its last point, a rectangle's width
    /// and height by its corners or its middle, a circle's diameter, a polygon's radius, an arc's
    /// chord and then its radius and sweep, a slot's length and then its width.
    #[test]
    fn the_sizes_of_each_shape() {
        let o = [[0.0, 0.0]];
        assert_eq!(sizes(Shape::Line, &o, [3.0, 4.0]), Some(Sizes::Line { length: 5.0, angle: 4f64.atan2(3.0).to_degrees() }));
        assert_eq!(sizes(Shape::Line, &[[9.0, 9.0], [10.0, 0.0]], [10.0, -2.0]), Some(Sizes::Line { length: 2.0, angle: -90.0 }), "from the last");
        assert_eq!(sizes(Shape::Corners, &o, [-20.0, 10.0]), Some(Sizes::Box { width: 20.0, height: 10.0 }));
        assert_eq!(sizes(Shape::Centred, &o, [-20.0, 10.0]), Some(Sizes::Box { width: 40.0, height: 20.0 }));
        assert_eq!(sizes(Shape::Circle, &o, [0.0, 6.0]), Some(Sizes::Circle { diameter: 12.0 }));
        assert_eq!(sizes(Shape::Polygon, &o, [0.0, 6.0]), Some(Sizes::Radius { radius: 6.0 }));
        assert_eq!(sizes(Shape::Arc, &o, [8.0, 6.0]), Some(Sizes::Length { length: 10.0 }));
        assert_eq!(sizes(Shape::Slot, &o, [8.0, 6.0]), Some(Sizes::Length { length: 10.0 }));
        // A half circle from (−10, 0) to (10, 0) through (0, 10); the other way through (0, −10).
        let Some(Sizes::Arc { radius, angle }) = sizes(Shape::Arc, &[[-10.0, 0.0], [10.0, 0.0]], [0.0, 10.0]) else { panic!() };
        assert!(near(radius, 10.0) && near(angle, 180.0), "{radius} {angle}");
        // Through a point near the start on the far side: the long way round.
        let p = [10.0 * 150f64.to_radians().cos(), -10.0 * 150f64.to_radians().sin()];
        let Some(Sizes::Arc { radius, angle }) = sizes(Shape::Arc, &[[-10.0, 0.0], [0.0, 10.0]], p) else { panic!() };
        assert!(near(radius, 10.0) && near(angle, 270.0), "{radius} {angle}");
        // Three points on a line: no arc yet, its chord.
        assert_eq!(sizes(Shape::Arc, &[[0.0, 0.0], [10.0, 0.0]], [5.0, 0.0]), Some(Sizes::Length { length: 10.0 }));
        assert_eq!(sizes(Shape::Slot, &[[0.0, 0.0], [10.0, 0.0]], [5.0, -3.0]), Some(Sizes::Slot { length: 10.0, width: 6.0 }));
        assert_eq!(sizes(Shape::Line, &[], [1.0, 1.0]), None, "no first point");
        assert_eq!(sizes(Shape::Circle, &o, [f64::NAN, 1.0]), None);
    }

    /// A snapped line's angle keeps to whole steps, its length kept; level and plumb exactly.
    #[test]
    fn a_snapped_lines_angle_keeps_to_whole_steps() {
        let from = [3.0, 4.0];
        let length = |p: [f64; 2]| (p[0] - from[0]).hypot(p[1] - from[1]);
        // 32° to 30° at steps of 5°, as long as it was.
        let at = [from[0] + 10.0 * 32f64.to_radians().cos(), from[1] + 10.0 * 32f64.to_radians().sin()];
        let turned = angled(from, at, 5.0);
        assert!(near2(turned, [from[0] + 10.0 * 30f64.to_radians().cos(), from[1] + 10.0 * 30f64.to_radians().sin()]), "{turned:?}");
        assert!((length(turned) - 10.0).abs() < 1e-9);
        // Near level and near plumb: exactly so, each way.
        assert_eq!(angled(from, [13.0, 4.3], 5.0)[1], from[1]);
        assert_eq!(angled(from, [-7.0, 3.8], 5.0)[1], from[1]);
        assert!(angled(from, [-7.0, 3.8], 5.0)[0] < from[0]);
        assert_eq!(angled(from, [3.2, 14.0], 15.0)[0], from[0]);
        assert_eq!(angled(from, [2.9, -6.0], 15.0)[0], from[0]);
        assert!(angled(from, [2.9, -6.0], 15.0)[1] < from[1]);
        // No step, or an end on its start: as it is.
        assert_eq!(angled(from, at, 0.0), at);
        assert_eq!(angled(from, at, f64::NAN), at);
        assert_eq!(angled(from, from, 5.0), from);
    }

    /// Snapping moves the next point so the shape's size is whole steps: a line's length keeps
    /// its direction, a rectangle's sides keep their signs, a circle's diameter (not its radius)
    /// and a centred rectangle's width are whole, and nothing snaps to nothing.
    #[test]
    fn snapping_makes_each_size_whole_steps() {
        let o = [[0.0, 0.0]];
        // 23.4 long at 3-4-5: 23 long, the same way.
        let at = [23.4 * 0.6, 23.4 * 0.8];
        assert!(near2(sized(Shape::Line, &o, at, 1.0), [23.0 * 0.6, 23.0 * 0.8]));
        assert!(near2(sized(Shape::Line, &o, at, 10.0), [20.0 * 0.6, 20.0 * 0.8]));
        assert!(near2(sized(Shape::Line, &o, at, 0.1), [23.4 * 0.6, 23.4 * 0.8]));
        // Never nothing.
        assert!(near2(sized(Shape::Line, &o, [0.3, 0.0], 1.0), [1.0, 0.0]));
        assert!(near2(sized(Shape::Corners, &o, [-12.6, 4.2], 1.0), [-13.0, 4.0]));
        assert!(near2(sized(Shape::Corners, &o, [-12.6, 0.0], 1.0), [-13.0, 0.0]), "no height: none given");
        // A centred rectangle 25.2 wide: its half-width 12.6 → width 25, half 12.5.
        assert!(near2(sized(Shape::Centred, &o, [12.6, -7.7], 1.0), [12.5, -7.5]));
        // A circle through (0, 6.3): diameter 12.6 → 13, radius 6.5.
        assert!(near2(sized(Shape::Circle, &o, [0.0, 6.3], 1.0), [0.0, 6.5]));
        assert!(near2(sized(Shape::Polygon, &o, [0.0, 6.3], 1.0), [0.0, 6.0]));
        // A slot's width: 2 × 3.3 = 6.6 → 7, its side kept.
        assert!(near2(sized(Shape::Slot, &[[0.0, 0.0], [10.0, 0.0]], [4.0, -3.3], 1.0), [4.0, -3.5]));
        // Before a first point, and with no step, nothing moves.
        assert_eq!(sized(Shape::Line, &[], [1.2, 3.4], 1.0), [1.2, 3.4]);
        assert_eq!(sized(Shape::Line, &o, [1.2, 3.4], 0.0), [1.2, 3.4]);
        assert_eq!(sized(Shape::Line, &o, [1.2, 3.4], f64::NAN), [1.2, 3.4]);
        assert_eq!(sized(Shape::Line, &o, [0.0, 0.0], 1.0), [0.0, 0.0], "no direction");
    }

    /// An arc's radius snaps with its centre on the same side of the chord and its point on the
    /// way from the new centre to the hand's; it never gets shorter than half the chord.
    #[test]
    fn an_arcs_radius_snaps_and_keeps_its_side() {
        let (start, end) = ([-10.0, 0.0], [10.0, 0.0]);
        // Through (0, 3): a shallow arc, radius (100 + 9) / 6 = 18.17, centre below the chord.
        let p = sized(Shape::Arc, &[start, end], [0.0, 3.0], 1.0);
        let (centre, radius) = circle_through(start, end, p).unwrap();
        assert!(near(radius, 18.0), "{radius}");
        assert!(centre[1] < 0.0 && p[1] > 0.0, "{centre:?} {p:?}");
        // Through (0, −12): radius (100 + 144) / 24 = 10.17 → 10, the half circle below.
        let p = sized(Shape::Arc, &[start, end], [0.0, -12.0], 1.0);
        let (_, radius) = circle_through(start, end, p).unwrap();
        assert!(near(radius, 10.0) && near2(p, [0.0, -10.0]), "{radius} {p:?}");
        // A 10 step on a 20 chord whose radius is 18: 20, not 10 (which would just reach) nor
        // anything shorter.
        let p = sized(Shape::Arc, &[start, end], [0.0, 3.0], 10.0);
        assert!(near(circle_through(start, end, p).unwrap().1, 20.0));
        let p = sized(Shape::Arc, &[[0.0, 0.0], [20.0, 0.0]], [10.0, 9.0], 15.0);
        let r = circle_through([0.0, 0.0], [20.0, 0.0], p).unwrap().1;
        assert!(r >= 10.0 - 1e-9 && near(r, 15.0), "{r}");
        // On a line: nothing to snap.
        assert_eq!(sized(Shape::Arc, &[start, end], [3.0, 0.0], 1.0), [3.0, 0.0]);
        assert!(circle_through([0.0, 0.0], [1.0, 1.0], [2.0, 2.0]).is_none());
    }

    /// The level's steps: 10, 1 and 0.1 mm in a millimetre design; in an inch one the power of
    /// ten nearest them in inches.
    #[test]
    fn the_levels_steps_in_millimetres_and_inches() {
        assert!(near(step_mm(Level::Large, 1.0), 10.0) && near(step_mm(Level::Normal, 1.0), 1.0) && near(step_mm(Level::Fine, 1.0), 0.1));
        assert!(near(step_mm(Level::Normal, 25.4), 2.54) && near(step_mm(Level::Fine, 25.4), 0.254));
        assert!(near(step_mm(Level::Normal, f64::NAN), 1.0));
    }

    /// With the stick back the point moves a tenth of the ray's movement from where both were,
    /// and stays where it is while the ray is not known.
    #[test]
    fn fine_moves_a_tenth_of_the_ray() {
        let mut fine = Fine::start([10.0, 5.0], [12.0, 5.0]).unwrap();
        assert_eq!(fine.at(), [10.0, 5.0]);
        let at = fine.update(Some([22.0, 3.0]));
        assert!(near2(at, [11.0, 4.8]), "{at:?}");
        assert!(near2(fine.update(None), [11.0, 4.8]), "not known: where it was");
        // Kept to a hundredth of a millimetre.
        let at = fine.update(Some([22.123, 3.0]));
        assert!(near2(at, [11.01, 4.8]), "{at:?}");
        assert!(Fine::start([f64::NAN, 0.0], [0.0, 0.0]).is_none());
    }

    /// The snap's mark is a closed diamond round a point and a cross on a curve, square to the
    /// line to the head, as wide as its distance says within its bounds.
    #[test]
    fn the_snap_mark_faces_the_head_and_grows_with_distance() {
        let head = [0.0, 1.6, 0.0];
        let at = [0.0, 1.0, -0.5];
        let diamond = snap_mark(at, head, true, 0.01, 0.004..=0.03);
        assert_eq!(diamond.len(), 4);
        assert!(diamond.windows(2).all(|w| w[0][1] == w[1][0]) && diamond[3][1] == diamond[0][0], "closed");
        let toward = unit(sub(head, at)).unwrap();
        for [a, _] in &diamond {
            let off = sub(*a, at);
            assert!(dot(off, toward).abs() < 1e-12, "square to the line of sight");
            let r = crate::vector::length(off);
            assert!((r - 0.0078).abs() < 1e-4, "{r}");
        }
        let cross = snap_mark(at, head, false, 0.01, 0.004..=0.03);
        assert_eq!(cross.len(), 2);
        // Far off it is as big as its bound lets it be; on the head, none.
        let far = snap_mark([0.0, 1.0, -50.0], head, true, 0.01, 0.004..=0.03);
        assert!((crate::vector::length(sub(far[0][0], [0.0, 1.0, -50.0])) - 0.03).abs() < 1e-9);
        assert!(snap_mark(head, head, true, 0.01, 0.004..=0.03).is_empty());
        assert!(snap_mark([f64::NAN, 0.0, 0.0], head, true, 0.01, 0.004..=0.03).is_empty());
    }

    /// X goes forward through the tools, Y back, round at the ends; from a tool not in the
    /// cycle, to its first or its last.
    #[test]
    fn the_tools_cycle_both_ways() {
        let cycle = ["a", "b", "c"];
        assert_eq!(next_tool(&cycle, "a", true), Some("b"));
        assert_eq!(next_tool(&cycle, "c", true), Some("a"));
        assert_eq!(next_tool(&cycle, "a", false), Some("c"));
        assert_eq!(next_tool(&cycle, "z", true), Some("a"));
        assert_eq!(next_tool(&cycle, "z", false), Some("c"));
        assert_eq!(next_tool(&[], "a", true), None);
    }

    /// Along the carousel's row the icons shrink and fade toward its ends, the same each side,
    /// one after another without overlapping, and nothing past its reach; the ways of drawing
    /// above and below stand behind the middle one, smaller and fainter, and fade out past one
    /// place; between places (sliding) everything goes on smoothly.
    #[test]
    fn the_carousel_fades_toward_its_edges_and_its_ways_peek_from_behind() {
        let middle = carousel_spot(0.0, 0.0).unwrap();
        assert_eq!((middle.size, middle.fade), (1.0, 1.0));
        assert!(middle.at.iter().all(|v| v.abs() < 1e-12));
        let mut last = middle;
        for step in 1..=9 {
            let x = f64::from(step) * 0.25;
            let (right, left) = (carousel_spot(x, 0.0).unwrap(), carousel_spot(-x, 0.0).unwrap());
            assert!(right.size < last.size && right.fade < last.fade && right.at[0] > last.at[0], "{x}: {right:?}");
            assert!(near(left.at[0], -right.at[0]) && near(left.size, right.size) && near(left.fade, right.fade));
            last = right;
        }
        for k in [1.0, 2.0] {
            let (inner, outer) = (carousel_spot(k - 1.0, 0.0).unwrap(), carousel_spot(k, 0.0).unwrap());
            assert!(outer.at[0] - inner.at[0] > (outer.size + inner.size) * 0.5, "a gap between places {} and {k}", k - 1.0);
        }
        assert!(carousel_spot(CAROUSEL_REACH + 0.01, 0.0).is_none() && carousel_spot(-3.0, 0.0).is_none());
        assert!(carousel_spot(CAROUSEL_REACH - 0.01, 0.0).is_some_and(|s| s.size < 0.05));
        let (above, below) = (carousel_spot(0.0, -1.0).unwrap(), carousel_spot(0.0, 1.0).unwrap());
        assert!(above.at[1] > 0.0 && below.at[1] < 0.0 && near(above.at[1], -below.at[1]));
        assert!(above.at[2] < 0.0 && near(above.at[2], below.at[2]), "behind the middle");
        assert!(above.size < 1.0 && above.fade < 0.5);
        // Peeking: it reaches past the middle icon's top, its lower part behind it.
        assert!(above.at[1] - above.size * 0.5 < 0.5 && above.at[1] + above.size * 0.5 > 0.5);
        assert!(carousel_spot(0.0, 1.4).is_some_and(|s| s.size < below.size) && carousel_spot(0.0, 1.6).is_none());
        // A peek beside the middle (the carousel sliding across) shrinks as the middle one does.
        assert!(carousel_spot(0.5, 1.0).unwrap().size < below.size);
        assert!(carousel_spot(f64::NAN, 0.0).is_none() && carousel_spot(0.0, f64::INFINITY).is_none());
    }

    /// The carousel slides one place at once and settles in its time, quick at first.
    #[test]
    fn the_carousel_slides_into_place() {
        assert_eq!(slide_left(0.0), 1.0);
        assert_eq!(slide_left(-1.0), 1.0);
        let half = slide_left(CAROUSEL_SLIDE_SECONDS * 0.5);
        assert!(half > 0.0 && half < 0.5, "{half}");
        assert_eq!(slide_left(CAROUSEL_SLIDE_SECONDS), 0.0);
        assert_eq!(slide_left(f64::NAN), 0.0);
    }

    /// The carousel stands over the stick and a little ahead, facing the eye, its row along the
    /// controller's right across the line of sight, its axes square and right-handed.
    #[test]
    fn the_carousel_stands_over_the_stick_facing_the_eye() {
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
        let head = [0.0, 0.4, 0.4];
        let (middle, [right, up, out]) = carousel_frame([0.0; 3], axes, Some(head), 0.03, 0.01).unwrap();
        assert!(near(middle[1], 0.03) && near(middle[2], -0.01));
        assert!(dot(out, unit(sub(head, middle)).unwrap()) > 1.0 - 1e-9, "facing the eye");
        assert!(dot(right, [1.0, 0.0, 0.0]) > 0.99, "the controller's right");
        for (a, b) in [(right, up), (up, out), (out, right)] {
            assert!(dot(a, b).abs() < 1e-9);
        }
        assert!(dot(crate::vector::cross(right, up), out) > 1.0 - 1e-9, "right-handed");
        // No head: facing back along the controller.
        let (_, [_, _, back]) = carousel_frame([0.0; 3], axes, None, 0.03, 0.01).unwrap();
        assert!(dot(back, [0.0, 0.0, 1.0]) > 1.0 - 1e-9);
        assert!(carousel_frame([f64::NAN, 0.0, 0.0], axes, Some(head), 0.03, 0.01).is_none());
        // The eye straight along the controller's right: no row across it.
        assert!(carousel_frame([0.0; 3], axes, Some([5.0, 0.03, -0.01]), 0.03, 0.01).is_none());
    }
}
