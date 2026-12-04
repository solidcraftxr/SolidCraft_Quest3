//! The tool in hand, shown at the end of the right laser in a sketch: a small figure of the tool
//! where the eyes are (the tool ring at the controller is seldom looked at), drawn in the laser's
//! colour with the laser as its stem. The figure's pale dots are the points the tool takes.
//!
//! The figure lies flat on the surface the laser is on, as the cursor's ring does (`cursor_ring`),
//! a little off it and see-through ([`LASER_TIP_OPACITY`]); its "up" is the way the laser goes
//! across that surface, so the laser always comes into it from below as a stem. With no surface
//! under the laser it faces the head. Its lines are as thick as the laser ([`LASER_TIP_STROKE`]),
//! its size is [`LASER_TIP_SCALE`] (growing with the distance as the cursor's ring does), and its
//! lines stop short of its dots ([`LASER_TIP_HALO`]): nothing of it lies over anything else of it,
//! so see-through it is one even tone.
//!
//! Select is the one tool that is no flat figure: the laser itself ends in a small solid arrow
//! head, a cone of few sides with its tip cut off ([`cone`]), along the laser.
//!
//! Nothing of a figure stands on the laser's end itself: that place is the snap's ([`snap`]), a
//! small white dot where the drawn point is snapped onto a line and a small white square where it
//! is snapped onto a point.

use crate::vector::{add, cross, dot, scale, sub, unit};
use solidcraft_ui_egui::vr_sketch_draw as bridge;
use solidcraft_vr::marks::{self, Vertex};

/// The most vertices a figure has ([`vertices`]), and a snap's mark ([`snap`]).
pub(crate) const MAX_VERTICES: usize = 1_200;
pub(crate) const SNAP_VERTICES: usize = DOT_PIECES * 6;

/// How big the figure is: the length its measures are in, in the laser's own width.
const LASER_TIP_SCALE: f64 = 1.5;
/// How thick the figure's lines are, in the laser's own width.
const LASER_TIP_STROKE: f64 = 1.0;
/// How much of the figure covers what is behind it (0 to 1).
const LASER_TIP_OPACITY: f64 = 0.5;
/// How far off the surface the figure lies, and with no surface how far toward the head it
/// stands off the laser's end (the figure's measure).
const LASER_TIP_FLAT_LIFT: f64 = 0.3;
const LASER_TIP_LIFT: f64 = 6.0;
/// How far the lines stop short of a dot's rim (the figure's measure).
const LASER_TIP_HALO: f64 = 0.3;
/// How much of the way to white the pale dots are from the laser's colour.
const LASER_TIP_PALE: f64 = 0.7;
/// The laser this near square on to the surface (the share of its way that lies across it) has no
/// way across it to speak of: the figure's up is then the laser's way as the head sees it.
const LASER_TIP_SQUARE_ON: f64 = 0.08;
/// The construction line's dashes (linear light): the brown its geometry is told by.
const BROWN: [f32; 3] = [0.434, 0.138, 0.021];
/// How much of the laser's end the construction line's dashes take (the figure's measure):
/// three dashes one long with one between, from half of one off the end.
const CONSTRUCTION_LENGTH: f64 = 6.0;

/// Select's arrow head: a cone of this many sides along the laser, this long, this wide at its
/// back and at its cut-off tip (radii; the figure's measure), each side lit from the head and
/// from above so its shape is seen (the darkest a side gets, as a share of the laser's colour).
const CONE_SIDES: usize = 8;
const LASER_TIP_CONE_LENGTH: f64 = 3.2;
const LASER_TIP_CONE_BACK: f64 = 1.25;
const LASER_TIP_CONE_TIP: f64 = 0.3;
const LASER_TIP_CONE_SHADE: f64 = 0.45;

/// The snap's mark: the dot's radius and half the square's side, in the laser's own width
/// (growing with the distance as the figure does), and how much nearer the head it stands than
/// the place it marks (metres): a little more than the sketch's own marks and the drawing's
/// preview are lifted toward the head (2 mm each, `sketch_edit::LIFT`, `PREVIEW_LIFT`), so that
/// from any side it is in front of them and of the figure, never in one plane with them.
const SNAP_MARK_DOT: f64 = 1.0;
const SNAP_MARK_SQUARE: f64 = 0.9;
const SNAP_MARK_NEARER: f64 = 0.003;

/// How many straight pieces a full ring is drawn in, and a dot.
const RING_PIECES: usize = 32;
const DOT_PIECES: usize = 12;

/// How much the figure grows at `at` seen from `head`, as the ball at a ray's end did.
fn grow(head: [f64; 3], at: [f64; 3]) -> f64 {
    (marks::end_radius(at, Some(head)) / (0.5 * marks::RAY_END_SIZE)).max(1.0)
}

/// The figure's measure at `at` seen from `head` (the room, metres).
fn measure(head: [f64; 3], at: [f64; 3]) -> f64 {
    2.0 * marks::RAY_HALF_WIDTH * grow(head, at) * solidcraft_vr::tune!(LASER_TIP_SCALE).clamp(0.2, 10.0)
}

/// How much shorter the laser is drawn for `tool`'s figure, ending at `at` seen from `head`
/// (metres): the construction line's dashes stand in for its end, and Select's arrow head.
pub(crate) fn cut(tool: &str, head: [f64; 3], at: [f64; 3]) -> f64 {
    match tool {
        bridge::CONSTRUCTION_LINE => CONSTRUCTION_LENGTH * measure(head, at),
        bridge::SELECT => solidcraft_vr::tune!(LASER_TIP_CONE_LENGTH).clamp(0.5, 20.0) * measure(head, at),
        _ => 0.0,
    }
}

/// Select's arrow head: a solid cone of [`CONE_SIDES`] sides with its tip cut off, along the
/// laser that comes from `from`, its tip at the laser's end `at`, in the laser's `colour`, each
/// side as bright as it faces the head and the room's up. Only the sides that face the head are
/// made (of a solid with no dents those are all that is seen, and none of them is in front of
/// another), so it is right whatever the marks' depth is written as.
fn cone(head: [f64; 3], at: [f64; 3], from: [f64; 3], colour: [f32; 3]) -> Vec<Vertex> {
    let Some(way) = unit(sub(at, from)) else { return Vec::new() };
    let Some(side) = unit(cross(way, [0.0, 1.0, 0.0])).or_else(|| unit(cross(way, [1.0, 0.0, 0.0]))) else { return Vec::new() };
    let over = cross(side, way);
    let measure = measure(head, at);
    let length = solidcraft_vr::tune!(LASER_TIP_CONE_LENGTH).clamp(0.5, 20.0) * measure;
    let (back, tip) = (solidcraft_vr::tune!(LASER_TIP_CONE_BACK).clamp(0.1, 10.0) * measure, solidcraft_vr::tune!(LASER_TIP_CONE_TIP).clamp(0.0, 10.0) * measure);
    let behind = sub(at, scale(way, length));
    let round = |middle: [f64; 3], radius: f64, k: usize| {
        let angle = std::f64::consts::TAU * k as f64 / CONE_SIDES as f64;
        add(middle, add(scale(side, radius * angle.cos()), scale(over, radius * angle.sin())))
    };
    let light = unit(add(unit(sub(head, at)).unwrap_or([0.0, 1.0, 0.0]), [0.0, 0.6, 0.0])).unwrap_or([0.0, 1.0, 0.0]);
    let shade = solidcraft_vr::tune!(LASER_TIP_CONE_SHADE).clamp(0.0, 1.0);
    let mut out = Vec::new();
    // A flat face of the solid, its corners in order: made where it faces the head.
    let mut face = |corners: &[[f64; 3]], outward: [f64; 3]| {
        let Some(first) = corners.first().copied() else { return };
        if dot(outward, sub(head, first)) <= 0.0 {
            return;
        }
        let lit = (shade + (1.0 - shade) * dot(outward, light).max(0.0)) as f32;
        let colour = [colour[0] * lit, colour[1] * lit, colour[2] * lit, 1.0];
        for k in 1..corners.len().saturating_sub(1) {
            let (Some(b), Some(c)) = (corners.get(k).copied(), corners.get(k + 1).copied()) else { continue };
            for p in [first, b, c, first, c, b] {
                out.push(Vertex { position: p.map(|v| v as f32), colour });
            }
        }
    };
    for k in 0..CONE_SIDES {
        let quad = [round(behind, back, k), round(behind, back, k + 1), round(at, tip, k + 1), round(at, tip, k)];
        // Outward: across the side's two ways, turned away from the cone's middle line.
        let middle = scale(add(add(quad[0], quad[1]), add(quad[2], quad[3])), 0.25);
        let from_axis = sub(middle, add(behind, scale(way, dot(sub(middle, behind), way))));
        if let Some(n) = unit(cross(sub(quad[1], quad[0]), sub(quad[3], quad[0]))) {
            face(&quad, if dot(n, from_axis) < 0.0 { scale(n, -1.0) } else { n });
        }
    }
    let rim = |middle: [f64; 3], radius: f64| -> Vec<[f64; 3]> { (0..CONE_SIDES).map(|k| round(middle, radius, k)).collect() };
    face(&rim(behind, back), scale(way, -1.0));
    face(&rim(at, tip), way);
    out
}

/// The plane a figure lies in at `at` seen from `head`: the surface's (`normal`, turned toward
/// the head) or facing the head; and its right and up, up being the way the laser from `from`
/// goes across it (square on to it, the laser's way as the head sees it; then the room's up).
/// The plane's normal, right, up, and whether it is a surface's.
fn frame(head: [f64; 3], at: [f64; 3], from: [f64; 3], normal: Option<[f64; 3]>) -> Option<([f64; 3], [f64; 3], [f64; 3], bool)> {
    let toward = unit(sub(head, at))?;
    let flat = normal.and_then(unit).map(|n| if dot(n, toward) < 0.0 { scale(n, -1.0) } else { n });
    let plane = flat.unwrap_or(toward);
    let in_plane = |d: [f64; 3]| sub(d, scale(plane, dot(d, plane)));
    let along = sub(at, from);
    let across = in_plane(along);
    let share = (dot(across, across) / dot(along, along).max(1e-18)).sqrt();
    let seen = sub(along, scale(toward, dot(along, toward)));
    let up = unit(across)
        .filter(|_| share > solidcraft_vr::tune!(LASER_TIP_SQUARE_ON))
        .or_else(|| unit(in_plane(seen)))
        .or_else(|| unit(in_plane([0.0, 1.0, 0.0])))
        .or_else(|| unit(in_plane([1.0, 0.0, 0.0])))?;
    Some((plane, cross(up, plane), up, flat.is_some()))
}

/// A point of a figure: across and up from its middle, in the figure's measure.
type P = (f64, f64);

/// What a figure is drawn on: its middle (the laser's end, lifted off the surface), its right
/// and up in its plane and the plane's normal (toward the head), its measure and half its lines'
/// width (the room, metres), how much it covers, a turn of the whole figure (radians,
/// anticlockwise), and its dots (where, how big, in what colour): the lines stop short of them,
/// and they are drawn last.
struct Canvas {
    out: Vec<Vertex>,
    middle: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    normal: [f64; 3],
    measure: f64,
    half_width: f64,
    alpha: f32,
    turn: f64,
    dots: Vec<(P, f64, [f32; 3])>,
}

impl Canvas {
    /// The figure's point `p` in the room.
    fn at(&self, p: P) -> [f64; 3] {
        let (sin, cos) = self.turn.sin_cos();
        let (x, y) = (p.0 * cos - p.1 * sin, p.0 * sin + p.1 * cos);
        add(self.middle, add(scale(self.right, x * self.measure), scale(self.up, y * self.measure)))
    }

    /// Half a line's width, in the figure's measure.
    fn half(&self) -> f64 {
        self.half_width / self.measure.max(1e-12)
    }

    /// Dots of `radius` at `places`, in `colour`: drawn by [`Canvas::finish`], the lines made
    /// after this stopping short of them.
    fn take(&mut self, places: &[P], radius: f64, colour: [f32; 3]) {
        self.dots.extend(places.iter().map(|p| (*p, radius, colour)));
    }

    /// The parts of the way from `a` to `b` clear of the dots (each a share of the way, 0 to 1).
    fn clear_of_dots(&self, a: P, b: P) -> Vec<(f64, f64)> {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length2 = dx * dx + dy * dy;
        let halo = solidcraft_vr::tune!(LASER_TIP_HALO).max(0.0);
        let mut kept: Vec<(f64, f64)> = vec![(0.0, 1.0)];
        for (middle, radius, _) in &self.dots {
            // Where the way is within the dot's halo: between the two roots of |a + t d − m| = r.
            let (fx, fy) = (a.0 - middle.0, a.1 - middle.1);
            let r = radius + halo;
            let (half_b, c) = (fx * dx + fy * dy, fx * fx + fy * fy - r * r);
            let root = half_b * half_b - length2 * c;
            if !(root > 0.0 && length2 > 1e-12) {
                continue;
            }
            let (from, to) = ((-half_b - root.sqrt()) / length2, (-half_b + root.sqrt()) / length2);
            kept = kept.into_iter().flat_map(|(k0, k1)| [(k0, k1.min(from)), (k0.max(to), k1)]).filter(|(k0, k1)| k1 - k0 > 1e-6).collect();
        }
        kept
    }

    /// A line from `a` to `b`, stopping short of the dots.
    fn line(&mut self, a: P, b: P, colour: [f32; 3]) {
        let rgba = [colour[0], colour[1], colour[2], self.alpha];
        for (from, to) in self.clear_of_dots(a, b) {
            let along = |t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            let (p, q) = (self.at(along(from)), self.at(along(to)));
            marks::line_rgba(&mut self.out, p, q, self.normal, self.half_width, rgba);
        }
    }

    /// An arc round `middle`, `radius` out, from `from` to `to` (degrees, anticlockwise from the
    /// right).
    fn arc(&mut self, middle: P, radius: f64, from: f64, to: f64, colour: [f32; 3]) {
        let pieces = ((RING_PIECES as f64 * (to - from).abs() / 360.0).ceil() as usize).clamp(2, RING_PIECES);
        let point = |k: usize| {
            let angle = (from + (to - from) * k as f64 / pieces as f64).to_radians();
            (middle.0 + radius * angle.cos(), middle.1 + radius * angle.sin())
        };
        for k in 0..pieces {
            self.line(point(k), point(k + 1), colour);
        }
    }

    /// A rectangle's outline, `half` each way from the middle, open at the bottom where the
    /// laser comes in. Its sides run past the corners by half a line's width and its top and
    /// bottom stop as far short of them, so no line lies over another.
    fn box_open_below(&mut self, half: f64, colour: [f32; 3]) {
        let (h, w) = (half, self.half());
        self.line((-h, -h - w), (-h, h + w), colour);
        self.line((h, -h - w), (h, h + w), colour);
        self.line((-h + w, h), (h - w, h), colour);
        self.line((-h + w, -h), (-STEM_GAP, -h), colour);
        self.line((STEM_GAP, -h), (h - w, -h), colour);
    }

    /// The dots, and the figure's vertices.
    fn finish(mut self) -> Vec<Vertex> {
        for (middle, radius, colour) in std::mem::take(&mut self.dots) {
            let colour = [colour[0], colour[1], colour[2], self.alpha];
            let rim = |k: usize| {
                let angle = std::f64::consts::TAU * k as f64 / DOT_PIECES as f64;
                (middle.0 + radius * angle.cos(), middle.1 + radius * angle.sin())
            };
            for k in 0..DOT_PIECES {
                let (m, a, b) = (self.at(middle), self.at(rim(k)), self.at(rim(k + 1)));
                for p in [m, a, b, m, b, a] {
                    self.out.push(Vertex { position: p.map(|v| v as f32), colour });
                }
            }
        }
        self.out.truncate(MAX_VERTICES);
        self.out
    }
}

/// Half the gap a figure's outline leaves at the bottom for the laser.
const STEM_GAP: f64 = 1.3;
/// A figure's ring or arc, and half a rectangle's side.
const RING: f64 = 2.4;
const BOX: f64 = 2.6;
/// A pale dot's radius.
const PALE_DOT: f64 = 0.6;

/// The figure of `tool` (a drawing tool's command, `vr_sketch_draw::SELECT`, `TRIM` or the
/// construction line) at the end `at` of the laser that comes from `from`, seen from `head` (the
/// room), in the laser's `colour` (linear light), lying on the surface whose `normal` is given
/// (the room; facing the head where there is none). Nothing of it stands on the laser's end
/// itself (the snap's place, [`snap`]); the Line, and a tool with no figure of its own, has none;
/// Select has its arrow head ([`cone`]). At most [`MAX_VERTICES`].
pub(crate) fn vertices(tool: &str, head: [f64; 3], at: [f64; 3], from: [f64; 3], colour: [f32; 3], normal: Option<[f64; 3]>) -> Vec<Vertex> {
    if tool == bridge::SELECT {
        return cone(head, at, from, colour);
    }
    let Some((plane, right, up, flat)) = frame(head, at, from, normal) else { return Vec::new() };
    let measure = measure(head, at);
    let lift = if flat { solidcraft_vr::tune!(LASER_TIP_FLAT_LIFT) } else { solidcraft_vr::tune!(LASER_TIP_LIFT) }.max(0.0) * measure;
    let alpha = solidcraft_vr::tune!(LASER_TIP_OPACITY).clamp(0.05, 1.0) as f32;
    let half_width = marks::RAY_HALF_WIDTH * solidcraft_vr::tune!(LASER_TIP_STROKE).clamp(0.2, 10.0);
    let mut c = Canvas { out: Vec::new(), middle: add(at, scale(plane, lift)), right, up, normal: plane, measure, half_width, alpha, turn: 0.0, dots: Vec::new() };
    let dark = colour;
    let paler = solidcraft_vr::tune!(LASER_TIP_PALE).clamp(0.0, 1.0) as f32;
    let pale = dark.map(|v| v + (1.0 - v) * paler);
    let on_ring = |degrees: f64| (RING * degrees.to_radians().cos(), RING * degrees.to_radians().sin());
    match tool {
        // Three dashes back along the laser itself (in the room, where the laser was cut short:
        // `cut`), in the brown construction geometry is told by.
        bridge::CONSTRUCTION_LINE => {
            if let (Some(back), Some(toward)) = (unit(sub(from, at)), unit(sub(head, at))) {
                for k in 0..3 {
                    let (near, far) = (0.5 + 2.0 * k as f64, 1.5 + 2.0 * k as f64);
                    let (a, b) = (add(at, scale(back, near * measure)), add(at, scale(back, far * measure)));
                    marks::line_rgba(&mut c.out, a, b, toward, half_width, [BROWN[0], BROWN[1], BROWN[2], alpha]);
                }
            }
        }
        // What is cut away pale either side, and the two cuts.
        bridge::TRIM => {
            c.line((-4.6, 0.0), (-2.9, 0.0), pale);
            c.line((2.9, 0.0), (4.6, 0.0), pale);
            c.line((-2.3, -1.9), (-2.3, 1.9), dark);
            c.line((2.3, -1.9), (2.3, 1.9), dark);
        }
        // The line going out both ways from its middle. (The midpoint line and the tangent arc
        // are not on the ring yet: they take their own clicks, `sketch_tools`, which the
        // trigger's gestures do not give them. Their figures are here for when they are.)
        "sketch.line.midpoint" => {
            c.line((-3.6, 0.0), (-1.4, 0.0), dark);
            c.line((1.4, 0.0), (3.6, 0.0), dark);
        }
        // Arcs: its two ends and a point on it; about its middle (the laser's end); an end, a
        // point and the line it leaves.
        "sketch.arc.three_point" => {
            c.take(&[on_ring(0.0), on_ring(90.0), on_ring(180.0)], PALE_DOT, pale);
            c.arc((0.0, 0.0), RING, 0.0, 180.0, dark);
        }
        "sketch.arc.center_point" => c.arc((0.0, 0.0), RING, 0.0, 180.0, dark),
        "sketch.arc.tangent" => {
            c.take(&[on_ring(165.0), on_ring(90.0)], PALE_DOT, pale);
            c.arc((0.0, 0.0), RING, 45.0, 165.0, dark);
            let (x, y) = on_ring(45.0);
            c.line((x, y), (x + 1.3, y - 1.3), dark);
        }
        // Circles: about its middle (the laser's end); two points across it; three on it.
        "sketch.circle.center" => c.arc((0.0, 0.0), RING, 0.0, 360.0, dark),
        "sketch.circle.two_point" => {
            c.take(&[on_ring(30.0), on_ring(150.0)], PALE_DOT, pale);
            c.arc((0.0, 0.0), RING, 0.0, 360.0, dark);
        }
        "sketch.circle.three_point" => {
            c.take(&[on_ring(90.0), on_ring(210.0), on_ring(330.0)], PALE_DOT, pale);
            c.arc((0.0, 0.0), RING, 0.0, 360.0, dark);
        }
        // Rectangles: about its middle (the laser's end); two corners; three corners (turned); an
        // edge's middle.
        "sketch.rectangle.center" => c.box_open_below(BOX, dark),
        "sketch.rectangle.two_point" | "sketch.rectangle.rounded" => {
            c.take(&[(-BOX, BOX), (BOX, BOX)], PALE_DOT, pale);
            c.box_open_below(BOX, dark);
        }
        "sketch.rectangle.three_point" => {
            c.turn = 12.0_f64.to_radians();
            c.take(&[(-BOX, BOX), (BOX, BOX), (BOX, -BOX)], PALE_DOT, pale);
            c.box_open_below(BOX, dark);
        }
        "sketch.rectangle.edge_center" => {
            c.take(&[(0.0, BOX)], PALE_DOT, pale);
            c.box_open_below(BOX, dark);
        }
        // Slots: its two middles, or its two ends.
        "sketch.slot.center_to_center" | "sketch.slot.overall" => {
            let (half, radius) = (1.9, 1.5);
            let ends = if tool == "sketch.slot.overall" { half + radius } else { half };
            c.take(&[(-ends, 0.0), (ends, 0.0)], PALE_DOT, pale);
            c.arc((half, 0.0), radius, -90.0, 90.0, dark);
            c.arc((-half, 0.0), radius, 90.0, 270.0, dark);
            c.line((-half, radius), (half, radius), dark);
            c.line((-half, -radius), (-STEM_GAP, -radius), dark);
            c.line((STEM_GAP, -radius), (half, -radius), dark);
        }
        // Polygons: six sides; a corner, a side, or two corners (its middle is the laser's end).
        "sketch.polygon.inscribed" | "sketch.polygon.circumscribed" | "sketch.polygon.edge" => {
            let corner = |k: usize| on_ring(30.0 + 60.0 * k as f64);
            let side = ((corner(0).0 + corner(1).0) * 0.5, (corner(0).1 + corner(1).1) * 0.5);
            match tool {
                "sketch.polygon.inscribed" => c.take(&[corner(1)], PALE_DOT, pale),
                "sketch.polygon.circumscribed" => c.take(&[side], PALE_DOT, pale),
                _ => c.take(&[corner(0), corner(1)], PALE_DOT, pale),
            }
            for k in 0..6 {
                c.line(corner(k), corner(k + 1), dark);
            }
        }
        // The Line, and any tool with no figure of its own: the laser alone.
        _ => {}
    }
    c.finish()
}

/// Where the drawn point is snapped, marked at `at` (the room) seen from `head`, the laser coming
/// from `from`: a small white dot for a place on a line (a curve, an edge), a small white square
/// for a point (`point`: an end, a corner, a middle, a centre), lying on the surface whose
/// `normal` is given as the figure does, a little nearer the head than that place
/// ([`SNAP_MARK_NEARER`]). At most [`SNAP_VERTICES`].
pub(crate) fn snap(head: [f64; 3], at: [f64; 3], from: [f64; 3], point: bool, normal: Option<[f64; 3]>) -> Vec<Vertex> {
    let Some((plane, right, up, flat)) = frame(head, at, from, normal) else { return Vec::new() };
    let Some(toward) = unit(sub(head, at)) else { return Vec::new() };
    let width = 2.0 * marks::RAY_HALF_WIDTH * grow(head, at);
    // Half the square's side, or the dot's radius; and how far the mark reaches from its middle.
    let size = if point { solidcraft_vr::tune!(SNAP_MARK_SQUARE) } else { solidcraft_vr::tune!(SNAP_MARK_DOT) }.max(0.1) * width;
    let reach = if point { size * std::f64::consts::SQRT_2 } else { size };
    // Lying as the figure does (with no surface, where the figure stands), and nearer the head:
    // by as much more as its far edge, lying tilted, dips away from the head, so that all of it
    // is that much nearer.
    let lift = if flat { 0.0 } else { solidcraft_vr::tune!(LASER_TIP_LIFT).max(0.0) * measure(head, at) };
    let tilt = (1.0 - dot(plane, toward).powi(2)).max(0.0).sqrt();
    let nearer = solidcraft_vr::tune!(SNAP_MARK_NEARER).clamp(0.0, 0.05) + reach * tilt;
    let middle = add(add(at, scale(plane, lift)), scale(toward, nearer));
    let white = [1.0, 1.0, 1.0, 1.0];
    let place = |x: f64, y: f64| add(middle, add(scale(right, x), scale(up, y))).map(|v| v as f32);
    let mut out = Vec::with_capacity(SNAP_VERTICES);
    if point {
        let h = size;
        let [a, b, c, d] = [place(-h, -h), place(h, -h), place(h, h), place(-h, h)];
        for position in [a, b, c, a, c, d, a, c, b, a, d, c] {
            out.push(Vertex { position, colour: white });
        }
    } else {
        let rim = |k: usize| {
            let angle = std::f64::consts::TAU * k as f64 / DOT_PIECES as f64;
            place(size * angle.cos(), size * angle.sin())
        };
        for k in 0..DOT_PIECES {
            let (m, a, b) = (place(0.0, 0.0), rim(k), rim(k + 1));
            for position in [m, a, b, m, b, a] {
                out.push(Vertex { position, colour: white });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: [f64; 3] = [0.0, 1.6, 0.0];
    const AT: [f64; 3] = [0.1, 1.2, -0.6];
    const FROM: [f64; 3] = [0.2, 1.0, -0.2];

    /// Where a vertex is from the laser's end.
    fn off(v: &Vertex) -> [f64; 3] {
        [0, 1, 2].map(|k| f64::from(v.position[k]) - AT[k])
    }

    /// Every tool of the ring but the Line has a figure within the budget, round the laser's end
    /// but nowhere on it, see-through; on a surface it lies in the surface's plane, just off it
    /// (but for the construction line's dashes, which run back along the laser); and only the
    /// construction line cuts the laser short.
    #[test]
    fn every_tool_of_the_ring_has_a_figure_round_the_lasers_end() {
        let normal = unit([0.2, 1.0, 0.4]).unwrap();
        for tool in bridge::FAMILIES.iter().flat_map(|family| family.iter()).chain(&["sketch.line.midpoint", "sketch.arc.tangent"]) {
            for surface in [None, Some(normal)] {
                let figure = vertices(tool, HEAD, AT, FROM, [0.01, 0.3, 0.06], surface);
                assert_eq!(figure.is_empty(), *tool == bridge::LINE, "{tool}");
                assert!(figure.len() <= MAX_VERTICES && figure.len() % 3 == 0, "{tool}: {}", figure.len());
                assert!(*tool == bridge::SELECT || figure.iter().all(|v| v.colour[3] < 1.0), "{tool}: see-through");
                let far = figure.iter().map(|v| dot(off(v), off(v)).sqrt()).fold(0.0, f64::max);
                assert!(far < 0.05, "{tool}: {far} m from the laser's end");
                if surface.is_some() && ![bridge::CONSTRUCTION_LINE, bridge::SELECT].contains(tool) {
                    let above = figure.iter().map(|v| dot(off(v), normal)).fold((f64::MAX, f64::MIN), |(low, high), h| (low.min(h), high.max(h)));
                    assert!(figure.is_empty() || (above.0 > 0.0 && above.1 < 0.002 && above.1 - above.0 < 1e-5), "{tool}: {above:?} off the surface");
                }
                // The laser's end is the snap's: no dot of the figure is on it.
                let dots_on_end = figure.chunks(3).filter(|corners| corners.iter().any(|v| dot(off(v), off(v)).sqrt() < 0.2 * measure(HEAD, AT))).count();
                assert!(*tool == bridge::SELECT || dots_on_end == 0, "{tool}: {dots_on_end} triangles on the laser's end");
            }
            assert_eq!(cut(tool, HEAD, AT) > 0.0, [bridge::CONSTRUCTION_LINE, bridge::SELECT].contains(tool), "{tool}");
        }
    }

    /// Select's arrow head is a solid along the laser: from the laser's end back as far as the
    /// laser is cut short, widest at its back, solid colour, its sides lit differently; seen from
    /// behind (the hand's side) its back is seen, from in front its tip.
    #[test]
    fn selects_arrow_head_is_a_cone_along_the_laser() {
        let way = unit(sub(AT, FROM)).unwrap();
        let cone = vertices(bridge::SELECT, HEAD, AT, FROM, [0.01, 0.3, 0.06], Some([0.0, 1.0, 0.0]));
        assert!(!cone.is_empty() && cone.len() % 3 == 0 && cone.len() <= MAX_VERTICES);
        assert!(cone.iter().all(|v| v.colour[3] == 1.0), "solid");
        let along: Vec<f64> = cone.iter().map(|v| dot(off(v), way)).collect();
        let (back, front) = (along.iter().copied().fold(f64::MAX, f64::min), along.iter().copied().fold(f64::MIN, f64::max));
        assert!(front.abs() < 1e-6 && (back + cut(bridge::SELECT, HEAD, AT)).abs() < 1e-6, "{back} to {front}");
        let wide = |near: f64| {
            let across = |v: &Vertex| {
                let o = off(v);
                let side = sub(o, scale(way, dot(o, way)));
                dot(side, side).sqrt()
            };
            cone.iter().filter(|v| (dot(off(v), way) - near).abs() < 1e-6).map(across).fold(0.0, f64::max)
        };
        assert!(wide(back) > 3.0 * wide(front), "{} at the back, {} at the tip", wide(back), wide(front));
        let greens: std::collections::BTreeSet<u32> = cone.iter().map(|v| (v.colour[1] * 1000.0) as u32).collect();
        assert!(greens.len() >= 3, "sides lit differently: {greens:?}");
        // The head here is behind the laser's end: the back is seen, the tip's flat is not.
        let at_back = cone.chunks(3).filter(|t| t.iter().all(|v| (dot(off(v), way) - back).abs() < 1e-6)).count();
        let at_tip = cone.chunks(3).filter(|t| t.iter().all(|v| dot(off(v), way).abs() < 1e-6)).count();
        assert!(at_back > 0 && at_tip == 0, "{at_back} of the back, {at_tip} of the tip");
    }

    /// The snap's mark is a small white dot on a line and a small white square on a point, at
    /// the laser's end.
    #[test]
    fn the_snaps_mark_is_a_white_dot_or_square_at_the_lasers_end() {
        let width = 2.0 * marks::RAY_HALF_WIDTH * grow(HEAD, AT);
        for (point, corners) in [(false, DOT_PIECES * 6), (true, 12)] {
            let mark = snap(HEAD, AT, FROM, point, Some([0.0, 1.0, 0.0]));
            assert_eq!(mark.len(), corners);
            assert!(mark.len() <= SNAP_VERTICES && mark.iter().all(|v| v.colour == [1.0; 4]));
            let far = mark.iter().map(|v| dot(off(v), off(v)).sqrt()).fold(0.0, f64::max);
            assert!(far < 5.0 * width, "{far} m: little");
            // Nearer the head than the sketch's own marks are lifted (2 mm), from any side.
            let nearer = mark.iter().map(|v| dot(off(v), unit(sub(HEAD, AT)).unwrap())).fold(f64::MAX, f64::min);
            assert!(nearer > 0.0029, "{nearer} m nearer the head");
        }
    }

    /// A line stops short of a dot it runs into, both sides of it.
    #[test]
    fn lines_stop_short_of_the_dots() {
        let mut c = Canvas {
            out: Vec::new(),
            middle: [0.0; 3],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            normal: [0.0, 0.0, 1.0],
            measure: 1.0,
            half_width: 0.3,
            alpha: 0.5,
            turn: 0.0,
            dots: Vec::new(),
        };
        c.take(&[(0.0, 0.0)], 1.0, [1.0; 3]);
        let kept = c.clear_of_dots((-4.0, 0.0), (4.0, 0.0));
        let reach = 1.0 + LASER_TIP_HALO;
        assert_eq!(kept.len(), 2);
        assert!((kept[0].1 - (4.0 - reach) / 8.0).abs() < 1e-9 && (kept[1].0 - (4.0 + reach) / 8.0).abs() < 1e-9, "{kept:?}");
        assert_eq!(c.clear_of_dots((-4.0, 3.0), (4.0, 3.0)), [(0.0, 1.0)], "a line clear of it is whole");
    }
}
