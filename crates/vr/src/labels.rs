//! Measurements standing at what they measure (docs/vr.md, "Measurements in the room"): a flat
//! label turned toward the head, as big to the eye wherever it stands, beside the middle of the
//! line or the arrow it measures, on its upper side as the user sees it (on its right where the
//! line runs up and down as seen), clear of the line by a gap so it covers neither the line nor
//! the pointer's end on it.
//!
//! Plain maths, tested without a headset:
//!
//! - [`place`]: where a label stands and which side of its line it is on, from the point it
//!   names, the way its line runs there and where the head is.
//! - [`shape_labels`]: which sizes of a shape being drawn in a sketch stand where on the sketch's
//!   plane (a line's length at its middle and its angle at its start, a rectangle's width and
//!   height at the middles of two of its sides, a circle's diameter on the circle across from the
//!   point being placed, ...).
//!
//! The label's picture is a sign (`vr-ui`'s `sign::Look::Sign`): its words on a rounded board in
//! the picture's middle, the board [`PILL_HEIGHT`] of the label's height tall and as wide as its
//! words.

use crate::sketch_draw::{Shape, Sizes, sizes};
use crate::vector::{add, cross, dot, finite, length, scale, sub, unit};

/// How tall a label is for each metre between the head and what it names (metres): it looks
/// the same size near or far (about 2.3° of the view for its line, its letters half that).
pub const HEIGHT_PER_METRE: f64 = 0.04;

/// A label is never shorter than this, nor taller than [`MOST_HEIGHT`] (metres): close to the
/// eyes it stays readable, far off it does not grow past the model.
pub const LEAST_HEIGHT: f64 = 0.01;

/// See [`LEAST_HEIGHT`].
pub const MOST_HEIGHT: f64 = 0.12;

/// How far the edge of a label's board is from its line, in the label's heights: clear of the
/// line, of an arrow's stem and of the ball at a ray's end on it.
pub const GAP: f64 = 0.5;

/// How tall the board round a label's words is, in the label's heights (the sign's words are
/// half its height, with a little room above and below).
pub const PILL_HEIGHT: f64 = 0.8;

/// How wide a character of a label's words is, in the label's heights (about), and how much
/// wider than its words its board is.
pub const CHAR_WIDTH: f64 = 0.27;
pub const PILL_PAD: f64 = 0.45;

/// A line running more upright than this as seen (the share of "across it" that is up) has its
/// label beside it, on its right, rather than above it.
pub const UPRIGHT: f64 = 0.4;

/// A point to keep clear of (the hand pulling) turns the label to the other side of its line
/// once it is this share of the label's reach over on the label's side.
pub const AVOID_SHARE: f64 = 0.3;

/// Which side of its line a label stands, as the head sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
    Right,
    Left,
}

/// Where a label stands in the room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The middle of its board (metres).
    pub at: [f64; 3],
    /// Its height (metres): [`HEIGHT_PER_METRE`] of its distance from the head.
    pub height: f64,
    /// Which side of its line it is on.
    pub side: Side,
}

/// How tall a label at `at` is, seen from `head` (metres): [`HEIGHT_PER_METRE`] of the distance,
/// within [`LEAST_HEIGHT`] and [`MOST_HEIGHT`].
pub fn height(at: [f64; 3], head: [f64; 3]) -> f64 {
    let d = length(sub(head, at));
    if d.is_finite() { (d * HEIGHT_PER_METRE).clamp(LEAST_HEIGHT, MOST_HEIGHT) } else { LEAST_HEIGHT }
}

/// The right and the up of a board at `at` turned toward `head`, as the boards are turned
/// (upright where it can be; seen from straight above or below, along the head's line).
fn board_axes(at: [f64; 3], head: [f64; 3]) -> Option<([f64; 3], [f64; 3], [f64; 3])> {
    let back = unit(sub(head, at))?;
    let right = unit(cross([0.0, 1.0, 0.0], back)).or_else(|| unit(cross(back, [0.0, 0.0, 1.0])))?;
    Some((right, cross(back, right), back))
}

/// Where a label of `chars` characters naming `anchor` stands, seen from `head` (the room,
/// metres): beside `anchor`, square to the line through it along `along` as the head sees that
/// line, on its upper side (its right where the line runs upright as seen, [`UPRIGHT`]), the
/// board's edge [`GAP`] heights off the line; with no line, or one pointing at the head, above
/// the point. `avoid` (the hand pulling the line, say) turns it to the other side when it is
/// over on the label's side ([`AVOID_SHARE`]). `factor` makes it that many times as big (the
/// signs' size setting; one that is not a number above nothing is 1). `None` with the head at the
/// anchor, or numbers that are not.
pub fn place(anchor: [f64; 3], along: Option<[f64; 3]>, head: [f64; 3], avoid: Option<[f64; 3]>, chars: usize, factor: f64) -> Option<Placed> {
    if !(finite(anchor) && finite(head)) {
        return None;
    }
    let (right, up, back) = board_axes(anchor, head)?;
    let factor = if factor.is_finite() && factor > 0.0 { factor } else { 1.0 };
    let height = height(anchor, head) * factor;
    // The line as the head sees it: what of it runs across the view.
    let seen = along.filter(|a| finite(*a)).and_then(|a| unit(sub(a, scale(back, dot(a, back)))));
    let mut across = match seen {
        Some(line) => {
            let square = cross(back, line);
            let upright = dot(square, up).abs() < UPRIGHT;
            let flip = if upright { dot(square, right) < 0.0 } else { dot(square, up) < 0.0 };
            if flip { scale(square, -1.0) } else { square }
        }
        None => up,
    };
    let half_width = (chars as f64 * CHAR_WIDTH + PILL_PAD) * 0.5 * height;
    let half_height = PILL_HEIGHT * 0.5 * height;
    let reach = |across: [f64; 3]| dot(across, up).abs() * half_height + dot(across, right).abs() * half_width + GAP * height;
    if let Some(p) = avoid.filter(|p| finite(*p))
        && dot(sub(p, anchor), across) > AVOID_SHARE * reach(across)
    {
        across = scale(across, -1.0);
    }
    let at = add(anchor, scale(across, reach(across)));
    let side = match (dot(across, up), dot(across, right)) {
        (u, r) if u.abs() >= r.abs() && u >= 0.0 => Side::Above,
        (u, r) if u.abs() >= r.abs() => Side::Below,
        (_, r) if r >= 0.0 => Side::Right,
        _ => Side::Left,
    };
    finite(at).then_some(Placed { at, height, side })
}

/// What a size of a shape being drawn is ([`shape_labels`]), in millimetres and degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measure {
    /// A line's, a chord's or a slot's length.
    Length(f64),
    /// A line's angle from the sketch's x.
    Angle(f64),
    /// A rectangle's width (along the sketch's x) and height (along its y), a slot's width.
    Width(f64),
    Height(f64),
    Diameter(f64),
    /// A polygon's centre to a corner.
    Radius(f64),
    /// An arc's radius and the angle it sweeps.
    Arc {
        radius: f64,
        angle: f64,
    },
}

/// One size of a shape being drawn and where it stands on the sketch's plane (millimetres): the
/// point it names, and the way the line it measures runs there (`None`: no line, as for a point).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeLabel {
    pub measure: Measure,
    pub at: [f64; 2],
    pub along: Option<[f64; 2]>,
}

fn mid2(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}

fn sub2(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

/// `a` where it has a direction.
fn way(a: [f64; 2]) -> Option<[f64; 2]> {
    (a[0].hypot(a[1]) > 1e-9).then_some(a)
}

/// The sizes of `shape` being drawn (`points` placed, the next point at `at`; the sketch's plane,
/// millimetres) as they stand at the shape, each with what it measures ([`sizes`]'s numbers):
///
/// - a line: its length at its middle, its angle at its start, both along it;
/// - a rectangle: its width at the middle of the side along x through the first point (a
///   centred one: through the point being placed), its height at the middle of the side along y
///   through the point being placed;
/// - a circle: its diameter on the circle across from the point being placed;
/// - a polygon: its radius at the middle of the line from its centre to the corner;
/// - an arc: its chord's length at the chord's middle, then its radius and angle there;
/// - a slot: its length at the middle of its centre line, then its width halfway out to its side
///   at its second end.
///
/// None for a shape with no size yet (before its first point), or numbers that are not.
pub fn shape_labels(shape: Shape, points: &[[f64; 2]], at: [f64; 2]) -> Vec<ShapeLabel> {
    let Some(size) = sizes(shape, points, at) else { return Vec::new() };
    let Some(&first) = points.first() else { return Vec::new() };
    let label = |measure: Measure, at: [f64; 2], along: Option<[f64; 2]>| ShapeLabel { measure, at, along };
    match (size, shape) {
        (Sizes::Line { length, angle }, _) => {
            let from = points.last().copied().unwrap_or(first);
            let along = way(sub2(at, from));
            vec![label(Measure::Length(length), mid2(from, at), along), label(Measure::Angle(angle), from, along)]
        }
        (Sizes::Box { width, height }, Shape::Centred) => vec![
            label(Measure::Width(width), [first[0], at[1]], Some([1.0, 0.0])),
            label(Measure::Height(height), [at[0], first[1]], Some([0.0, 1.0])),
        ],
        (Sizes::Box { width, height }, _) => vec![
            label(Measure::Width(width), [(first[0] + at[0]) * 0.5, first[1]], Some([1.0, 0.0])),
            label(Measure::Height(height), [at[0], (first[1] + at[1]) * 0.5], Some([0.0, 1.0])),
        ],
        (Sizes::Circle { diameter }, _) => {
            let out = sub2(at, first);
            match way(out) {
                Some(out) => vec![label(Measure::Diameter(diameter), sub2(first, out), Some([-out[1], out[0]]))],
                None => vec![label(Measure::Diameter(diameter), first, None)],
            }
        }
        (Sizes::Radius { radius }, _) => vec![label(Measure::Radius(radius), mid2(first, at), way(sub2(at, first)))],
        (Sizes::Length { length }, _) => {
            let (a, b) = match points {
                [start, end] => (*start, *end),
                _ => (first, at),
            };
            vec![label(Measure::Length(length), mid2(a, b), way(sub2(b, a)))]
        }
        (Sizes::Arc { radius, angle }, _) => {
            let end = points.get(1).copied().unwrap_or(at);
            vec![label(Measure::Arc { radius, angle }, mid2(first, end), way(sub2(end, first)))]
        }
        (Sizes::Slot { length, width }, _) => {
            let end = points.get(1).copied().unwrap_or(at);
            let along = way(sub2(end, first));
            let mut out = vec![label(Measure::Length(length), mid2(first, end), along)];
            // Square to the centre line, toward the side the point being placed is on.
            if let Some(u) = along.map(|a| {
                let l = a[0].hypot(a[1]);
                [a[0] / l, a[1] / l]
            }) {
                let across = [-u[1], u[0]];
                let off = sub2(at, first);
                let s = across[0] * off[0] + across[1] * off[1];
                let side = [end[0] + across[0] * s * 0.5, end[1] + across[1] * s * 0.5];
                out.push(label(Measure::Width(width), side, Some(across)));
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    fn near2(a: [f64; 2], b: [f64; 2]) -> bool {
        (0..2).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    /// The head 1.6 m up at the room's origin, looking down −Z.
    const HEAD: [f64; 3] = [0.0, 1.6, 0.0];

    /// A level line half a metre ahead of the head: its label above its middle as the head sees
    /// it, its board's lower edge a gap off the line; a metre ahead, twice as tall and as far off,
    /// so it looks the same; never smaller nor taller than its bounds.
    #[test]
    fn a_label_stands_above_a_level_line_as_big_to_the_eye_wherever_it_is() {
        let anchor = [0.0, 1.6, -0.5];
        let placed = place(anchor, Some([1.0, 0.0, 0.0]), HEAD, None, 6, 1.0).expect("placed");
        assert_eq!(placed.side, Side::Above);
        assert!(close(placed.height, 0.02), "{placed:?}");
        let reach = PILL_HEIGHT * 0.5 * placed.height + GAP * placed.height;
        assert!(near(placed.at, [0.0, 1.6 + reach, -0.5]), "{placed:?}");
        let far = place([0.0, 1.6, -1.0], Some([1.0, 0.0, 0.0]), HEAD, None, 6, 1.0).expect("placed");
        assert!(close(far.height, 2.0 * placed.height) && close(far.at[1] - 1.6, 2.0 * reach), "{far:?}");
        assert!(close(height([0.0, 1.6, -0.05], HEAD), LEAST_HEIGHT));
        assert!(close(height([0.0, 1.6, -50.0], HEAD), MOST_HEIGHT));
        // The line's way along it is either: the label stays above.
        let back = place(anchor, Some([-1.0, 0.0, 0.0]), HEAD, None, 6, 1.0).expect("placed");
        assert_eq!(back, placed);
        // The signs' size setting makes it bigger, and as much further off; one that is not a
        // number is none.
        let big = place(anchor, Some([1.0, 0.0, 0.0]), HEAD, None, 6, 2.0).expect("placed");
        assert!(close(big.height, 2.0 * placed.height) && close(big.at[1] - 1.6, 2.0 * reach), "{big:?}");
        assert_eq!(place(anchor, Some([1.0, 0.0, 0.0]), HEAD, None, 6, f64::NAN), Some(placed));
    }

    /// A line running up and down as seen has its label beside it, on its right, far enough off
    /// that the words do not cross it however long they are; a line pointing at the head, or no
    /// line, is a point: the label above it. A line seen slanting is labelled above it, square
    /// to it.
    #[test]
    fn an_upright_line_has_its_label_on_its_right_and_a_point_above() {
        let anchor = [0.0, 1.6, -0.5];
        let upright = place(anchor, Some([0.0, 1.0, 0.0]), HEAD, None, 10, 1.0).expect("placed");
        assert_eq!(upright.side, Side::Right);
        let half_width = (10.0 * CHAR_WIDTH + PILL_PAD) * 0.5 * upright.height;
        assert!(near(upright.at, [half_width + GAP * upright.height, 1.6, -0.5]), "{upright:?}");
        let toward = place(anchor, Some([0.0, 0.0, 1.0]), HEAD, None, 3, 1.0).expect("placed");
        let point = place(anchor, None, HEAD, None, 3, 1.0).expect("placed");
        assert_eq!((toward, point.side), (point, Side::Above));
        let slanting = place(anchor, Some([1.0, 1.0, 0.0]), HEAD, None, 3, 1.0).expect("placed");
        assert_eq!(slanting.side, Side::Above);
        let off = sub(slanting.at, anchor);
        assert!(close(dot(off, [1.0, 1.0, 0.0]), 0.0) && off[1] > 0.0, "square to the line, above it: {off:?}");
    }

    /// A hand pulling the line that is over on the label's side sends the label to the other
    /// side; one on the line, or on the other side already, leaves it where it is.
    #[test]
    fn the_hand_pulling_keeps_the_label_to_the_other_side() {
        let anchor = [0.0, 1.6, -0.5];
        let line = Some([1.0, 0.0, 0.0]);
        let above = place(anchor, line, HEAD, None, 5, 1.0).expect("placed");
        let below = place(anchor, line, HEAD, Some([0.0, 1.62, -0.5]), 5, 1.0).expect("placed");
        assert_eq!((above.side, below.side), (Side::Above, Side::Below));
        assert!(close(below.at[1] - 1.6, -(above.at[1] - 1.6)));
        assert_eq!(place(anchor, line, HEAD, Some([0.0, 1.6, -0.5]), 5, 1.0), Some(above), "on the line");
        assert_eq!(place(anchor, line, HEAD, Some([0.0, 1.5, -0.5]), 5, 1.0), Some(above), "below it already");
        assert_eq!(place(anchor, line, HEAD, Some([f64::NAN; 3]), 5, 1.0), Some(above));
    }

    /// Nothing is placed with the head at the point or numbers that are not; a line that is not
    /// a number is no line.
    #[test]
    fn what_is_not_a_number_is_not_placed() {
        assert_eq!(place(HEAD, None, HEAD, None, 3, 1.0), None);
        assert_eq!(place([f64::NAN, 0.0, 0.0], None, HEAD, None, 3, 1.0), None);
        assert_eq!(place([0.0, 1.6, -0.5], None, [f64::INFINITY, 0.0, 0.0], None, 3, 1.0), None);
        let point = place([0.0, 1.6, -0.5], None, HEAD, None, 3, 1.0);
        assert_eq!(place([0.0, 1.6, -0.5], Some([f64::NAN, 0.0, 0.0]), HEAD, None, 3, 1.0), point);
        assert!(close(height([f64::NAN; 3], HEAD), LEAST_HEIGHT));
    }

    /// A line's length stands at its middle and its angle at its start, along it; a rectangle's
    /// width and height at the middles of two of its sides; a circle's diameter on the circle
    /// across from the point being placed, along the circle; a polygon's radius halfway out; an
    /// arc's chord, then its radius and angle, at the chord's middle; a slot's length on its centre
    /// line and its width halfway out to its side.
    #[test]
    fn a_shapes_sizes_stand_at_the_shape() {
        let line = shape_labels(Shape::Line, &[[0.0, 0.0]], [30.0, 40.0]);
        assert_eq!(line.len(), 2);
        assert!(matches!(line[0].measure, Measure::Length(l) if close(l, 50.0)) && near2(line[0].at, [15.0, 20.0]));
        assert!(matches!(line[1].measure, Measure::Angle(a) if close(a, 40.0_f64.atan2(30.0).to_degrees())) && near2(line[1].at, [0.0, 0.0]));
        assert_eq!((line[0].along, line[1].along), (Some([30.0, 40.0]), Some([30.0, 40.0])));
        // A polyline's next line is from its last point.
        let next = shape_labels(Shape::Line, &[[0.0, 0.0], [10.0, 0.0]], [10.0, 20.0]);
        assert!(near2(next[0].at, [10.0, 10.0]) && near2(next[1].at, [10.0, 0.0]));
        let corners = shape_labels(Shape::Corners, &[[0.0, 0.0]], [20.0, -10.0]);
        assert!(matches!(corners[0].measure, Measure::Width(w) if close(w, 20.0)) && near2(corners[0].at, [10.0, 0.0]));
        assert!(matches!(corners[1].measure, Measure::Height(h) if close(h, 10.0)) && near2(corners[1].at, [20.0, -5.0]));
        assert_eq!((corners[0].along, corners[1].along), (Some([1.0, 0.0]), Some([0.0, 1.0])));
        let centred = shape_labels(Shape::Centred, &[[5.0, 5.0]], [15.0, 10.0]);
        assert!(matches!(centred[0].measure, Measure::Width(w) if close(w, 20.0)) && near2(centred[0].at, [5.0, 10.0]));
        assert!(matches!(centred[1].measure, Measure::Height(h) if close(h, 10.0)) && near2(centred[1].at, [15.0, 5.0]));
        let circle = shape_labels(Shape::Circle, &[[0.0, 0.0]], [10.0, 0.0]);
        assert!(matches!(circle[0].measure, Measure::Diameter(d) if close(d, 20.0)) && near2(circle[0].at, [-10.0, 0.0]));
        assert_eq!(circle[0].along, Some([0.0, 10.0]), "along the circle there");
        let dot = shape_labels(Shape::Circle, &[[1.0, 1.0]], [1.0, 1.0]);
        assert_eq!((dot[0].at, dot[0].along), ([1.0, 1.0], None));
        let polygon = shape_labels(Shape::Polygon, &[[0.0, 0.0]], [0.0, 8.0]);
        assert!(matches!(polygon[0].measure, Measure::Radius(r) if close(r, 8.0)) && near2(polygon[0].at, [0.0, 4.0]));
        let chord = shape_labels(Shape::Arc, &[[0.0, 0.0]], [10.0, 0.0]);
        assert!(matches!(chord[0].measure, Measure::Length(l) if close(l, 10.0)) && near2(chord[0].at, [5.0, 0.0]));
        let arc = shape_labels(Shape::Arc, &[[-10.0, 0.0], [10.0, 0.0]], [0.0, 10.0]);
        assert!(matches!(arc[0].measure, Measure::Arc { radius, angle } if close(radius, 10.0) && close(angle.abs(), 180.0)), "{arc:?}");
        assert!(near2(arc[0].at, [0.0, 0.0]));
        let slot = shape_labels(Shape::Slot, &[[0.0, 0.0], [20.0, 0.0]], [10.0, 3.0]);
        assert!(matches!(slot[0].measure, Measure::Length(l) if close(l, 20.0)) && near2(slot[0].at, [10.0, 0.0]));
        assert!(matches!(slot[1].measure, Measure::Width(w) if close(w, 6.0)) && near2(slot[1].at, [20.0, 1.5]), "{slot:?}");
        assert!(shape_labels(Shape::Line, &[], [1.0, 1.0]).is_empty(), "no first point: no size");
        assert!(shape_labels(Shape::Line, &[[0.0, 0.0]], [f64::NAN, 1.0]).is_empty());
    }
}
