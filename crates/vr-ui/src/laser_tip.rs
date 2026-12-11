//! The tool in hand, shown at the end of the right laser in a sketch: a small figure of the tool
//! where the eyes are (the tool ring at the controller is seldom looked at), drawn in the laser's
//! colour with the laser as its stem. The figure's pale dots are the points the tool takes.
//!
//! The figure lies flat on the surface the laser is on, as the cursor's ring does (`cursor_ring`),
//! a little off it and see-through ([`LASER_TIP_OPACITY`]); its "up" is up as the user sees it
//! there, turned as far as the controller is rolled ([`LASER_TIP_ROLL`]): the controller held
//! flat, the figure stands upright to the user; rolled left, it leans left ([`frame`]). With no
//! surface under the laser it faces the head. Its lines are as thick as the laser
//! ([`LASER_TIP_STROKE`]), its size is [`LASER_TIP_SCALE`] (growing with the distance as the
//! cursor's ring does), and its lines stop short of its dots ([`LASER_TIP_HALO`]): nothing of it
//! lies over anything else of it, so see-through it is one even tone.
//!
//! While a shape is drawn the figure is away ([`fade`]): it fades out as the shape is begun and
//! comes back once the shape is made or ended, so nothing lies over what is being drawn.
//!
//! Select is the one tool that is no flat figure: the laser itself ends in a small solid arrow
//! head, a cone of few sides with its tip cut off ([`cone`]), along the laser. It does not fade.
//!
//! The figures follow SolidCraft's own tool icons (`crates/look/icons/design/svg`): the shape,
//! pale dots where its points go, and in the construction colour, dotted, what only guides it
//! (the circle a polygon stands in or round, a spline's control polygon).
//!
//! A little back from the laser's end the laser is cut into dashes ([`dash_plan`]), one for each
//! tool of the kind of shape in hand (the ways of drawing it the stick's up and down go
//! through), the one in hand in another colour; while the favourite tools are slid through, one
//! for each favourite, the one in hand in gold.
//!
//! Nothing of a figure stands on the laser's end itself: that place is the snap's ([`snap`]), a
//! small white dot where the drawn point is snapped onto a line and a small white square where it
//! is snapped onto a point.

use crate::vector::{add, cross, dot, scale, sub, unit};
use solidcraft_ui_egui::vr_sketch_draw as bridge;
use solidcraft_vr::marks::{self, Vertex};

/// The most vertices a figure has ([`vertices`]), and a snap's mark ([`snap`]).
pub(crate) const MAX_VERTICES: usize = 2_400;
pub(crate) const SNAP_VERTICES: usize = DOT_PIECES * 6;

/// The guides of what the point being drawn is lined up with ([`guides`]): whether they are
/// drawn (over a half), how wide they are in the laser's own width, and their colour, a reddish
/// pink (linear light).
pub(crate) const SNAP_GUIDES: f64 = 1.0;
pub(crate) const SNAP_GUIDE_WIDTH: f64 = 0.5;
const SNAP_GUIDE_COLOUR: [f32; 3] = [1.0, 0.08, 0.32];
pub(crate) const GUIDE_VERTICES: usize = solidcraft_ui_egui::vr_sketch_draw::MAX_GUIDES * 12;

/// Whether the guides are drawn now ([`SNAP_GUIDES`]).
pub(crate) fn guides_on() -> bool {
    solidcraft_vr::tune!(SNAP_GUIDES) > 0.5
}

/// A thin line along each of `lines` (the room: from what the point drawn is lined up with to
/// where it is), lying on the surface (`normal`, else facing the head), a little nearer the head
/// than the sketch so it shows over it.
pub(crate) fn guides(head: [f64; 3], lines: &[[[f64; 3]; 2]], normal: Option<[f64; 3]>) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(GUIDE_VERTICES);
    for [a, b] in lines.iter().take(solidcraft_ui_egui::vr_sketch_draw::MAX_GUIDES) {
        let middle = [0, 1, 2].map(|k| (a[k] + b[k]) * 0.5);
        let Some(toward) = unit(sub(head, middle)) else { continue };
        let half = solidcraft_vr::tune!(SNAP_GUIDE_WIDTH).clamp(0.05, 4.0) * marks::RAY_HALF_WIDTH * grow(head, middle);
        let lift = scale(toward, solidcraft_vr::tune!(SNAP_MARK_NEARER).clamp(0.0, 0.05));
        marks::line(&mut out, add(*a, lift), add(*b, lift), normal.unwrap_or(toward), half, SNAP_GUIDE_COLOUR);
    }
    out
}

/// How big the figure is: the length its measures are in, in the laser's own width.
pub(crate) const LASER_TIP_SCALE: f64 = 1.5;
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
/// [`LASER_TIP_CONE_SCALE`] sizes the whole of it (its length and widths alike).
const CONE_SIDES: usize = 8;
pub(crate) const LASER_TIP_CONE_SCALE: f64 = 0.7;
const LASER_TIP_CONE_LENGTH: f64 = 3.2;
const LASER_TIP_CONE_BACK: f64 = 1.25;
const LASER_TIP_CONE_TIP: f64 = 0.3;
const LASER_TIP_CONE_SHADE: f64 = 0.45;

/// How long the figure takes to fade away as a shape is begun, and to come back once it is made
/// or ended (seconds).
const LASER_TIP_FADE_SECONDS: f64 = 0.15;
/// How much of the controller's roll the figure turns by: at 1 as far as the controller is
/// rolled, at 0 not at all (it then stands upright to the user whatever the hand does).
pub(crate) const LASER_TIP_ROLL: f64 = 1.0;
/// Looking this near straight down the surface's normal or along the surface (the share of the
/// room's up that is seen across the view), the user's up there is no direction to speak of:
/// the figure's up is then the way the laser goes across the surface.
const LASER_TIP_NO_UP: f64 = 0.12;

/// The dashes near the laser's end, in the figure's measure: how long each is, the gap between
/// two (and before the first and after the last), and how far from the laser's end the first
/// gap begins (the laser is whole from its end to there).
pub(crate) const LASER_DASH_LENGTH: f64 = 1.75;
pub(crate) const LASER_DASH_GAP: f64 = 0.7;
pub(crate) const LASER_DASH_FROM_TIP: f64 = 6.5;
/// How wide a dash is, in the laser's own width.
pub(crate) const LASER_DASH_WIDTH: f64 = 1.0;
/// Over a half: the dashes are drawn longer the more the laser is seen end on, so that they look
/// as long from wherever the laser is seen, up to [`LASER_DASH_MOST_GROWN`] times.
pub(crate) const LASER_DASH_FORESHORTEN: f64 = 1.0;
const LASER_DASH_MOST_GROWN: f64 = 3.0;
/// The dashes and the laser's whole end before them take at most this share of the laser.
const LASER_DASH_MOST_SHARE: f64 = 0.6;
/// The dash of the tool in hand (sRGB, 0 to 1), and of the favourite in hand.
const LASER_DASH_ACTIVE_R: f64 = 0.925;
const LASER_DASH_ACTIVE_G: f64 = 0.11;
const LASER_DASH_ACTIVE_B: f64 = 0.61;
const LASER_DASH_GOLD_R: f64 = 1.0;
const LASER_DASH_GOLD_G: f64 = 0.76;
const LASER_DASH_GOLD_B: f64 = 0.1;

/// The most dashes drawn, and the most vertices they, the laser's whole end before them and its
/// piece between them and the tool's name have (a box each, [`marks::ray_piece`]).
pub(crate) const MAX_DASHES: usize = 8;
pub(crate) const DASH_VERTICES: usize = (MAX_DASHES + 2) * 36;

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
/// (metres): Select's arrow head stands in for its end, and while the figure shows (`shows`,
/// [`fade`]) the construction line's dashes.
pub(crate) fn cut(tool: &str, head: [f64; 3], at: [f64; 3], shows: f64) -> f64 {
    match tool {
        bridge::SELECT => solidcraft_vr::tune!(LASER_TIP_CONE_LENGTH).clamp(0.5, 20.0) * cone_measure(head, at),
        bridge::CONSTRUCTION_LINE if shows > SHOWS_LEAST => CONSTRUCTION_LENGTH * measure(head, at),
        _ => 0.0,
    }
}

/// Under this much of the figure showing it is not drawn.
const SHOWS_LEAST: f64 = 0.02;

/// How much of the figure shows a frame of `dt` seconds on (0 to 1): going away while a shape
/// is drawn (`busy`), coming back otherwise, in [`LASER_TIP_FADE_SECONDS`].
pub(crate) fn fade(shows: f64, busy: bool, dt: f64) -> f64 {
    let step = dt.clamp(0.0, 0.1) / solidcraft_vr::tune!(LASER_TIP_FADE_SECONDS).max(1e-3);
    let shows = if shows.is_finite() { shows } else { 1.0 };
    if busy { (shows - step).max(0.0) } else { (shows + step).min(1.0) }
}

/// The tools the dashes near the laser's end stand for: how many, which is in hand, and whether
/// they are the favourite tools (the one in hand then in gold).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Dashes {
    pub count: usize,
    pub active: usize,
    pub favourite: bool,
}

/// Where the dashes are on the laser, as distances back from its end (metres).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DashPlan {
    /// The laser's whole end before the dashes: from where the tool's figure cut it to the first
    /// gap.
    pub stem: (f64, f64),
    /// Each dash, the first tool's nearest the laser's end.
    pub dashes: Vec<(f64, f64)>,
    /// Where the laser goes on behind the last gap: it is drawn that much shorter.
    pub cut: f64,
}

/// The dashes `d` on the laser from `from` that ends at `at`, seen from `head` (the room), behind
/// `base` (metres) that the tool's figure took of its end ([`cut`]): the laser whole for
/// [`LASER_DASH_FROM_TIP`], then a gap, the dashes [`LASER_DASH_LENGTH`] long with
/// [`LASER_DASH_GAP`] between, and a gap. Their measure is the figure's (it grows with the
/// distance as the figure does), longer the more the laser is seen end on
/// ([`LASER_DASH_FORESHORTEN`]), and all of it shorter on a short laser
/// ([`LASER_DASH_MOST_SHARE`]). `None` with no dash to draw or no laser to speak of.
pub(crate) fn dash_plan(d: Dashes, base: f64, head: [f64; 3], at: [f64; 3], from: [f64; 3]) -> Option<DashPlan> {
    let n = d.count.min(MAX_DASHES);
    let along = sub(at, from);
    let length = dot(along, along).sqrt();
    let (way, toward) = (unit(along)?, unit(sub(head, at))?);
    if n == 0 || !(length.is_finite() && base.is_finite() && base >= 0.0) {
        return None;
    }
    // How much of the laser's length is seen across the view at its end.
    let across = cross(way, toward);
    let seen = dot(across, across).sqrt();
    let most = solidcraft_vr::tune!(LASER_DASH_MOST_GROWN).max(1.0);
    let grown = if solidcraft_vr::tune!(LASER_DASH_FORESHORTEN) > 0.5 { (1.0 / seen.max(1e-6)).min(most) } else { 1.0 };
    let measure = measure(head, at) * grown;
    let dash = solidcraft_vr::tune!(LASER_DASH_LENGTH).clamp(0.1, 50.0) * measure;
    let gap = solidcraft_vr::tune!(LASER_DASH_GAP).clamp(0.05, 50.0) * measure;
    let off = solidcraft_vr::tune!(LASER_DASH_FROM_TIP).clamp(0.0, 200.0) * measure;
    let all = off + n as f64 * dash + (n + 1) as f64 * gap;
    let room = (length - base) * solidcraft_vr::tune!(LASER_DASH_MOST_SHARE).clamp(0.1, 0.95);
    if !(room > 0.0 && all.is_finite() && all > 0.0) {
        return None;
    }
    let fit = (room / all).min(1.0);
    let (dash, gap, off) = (dash * fit, gap * fit, off * fit);
    let dashes = (0..n)
        .map(|k| {
            let near = base + off + gap + k as f64 * (dash + gap);
            (near, near + dash)
        })
        .collect();
    Some(DashPlan { stem: (base, base + off), dashes, cut: base + all * fit })
}

/// A colour given in sRGB (0 to 1 each) in linear light.
fn linear(srgb: [f64; 3]) -> [f32; 3] {
    srgb.map(|v| {
        let v = v.clamp(0.0, 1.0);
        (if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }) as f32
    })
}

/// The pieces of `plan` on the laser of `aim`, which is `length` long (metres) and drawn in
/// `colour` (linear light): the laser's whole end in that colour, the dashes paler, the one of
/// the tool in hand in its own colour (gold among the favourites). At most [`DASH_VERTICES`].
pub(crate) fn dash_vertices(plan: &DashPlan, d: Dashes, aim: &solidcraft_xr::view::Pose, length: f64, colour: [f32; 3]) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(DASH_VERTICES);
    let piece = |out: &mut Vec<Vertex>, (near, far): (f64, f64), half_width: f64, colour: [f32; 3]| {
        marks::ray_piece(out, aim, (length - far).max(0.0), length - near, half_width, colour);
    };
    piece(&mut out, plan.stem, marks::RAY_HALF_WIDTH, colour);
    let paler = solidcraft_vr::tune!(LASER_TIP_PALE).clamp(0.0, 1.0) as f32;
    let pale = colour.map(|v| v + (1.0 - v) * paler);
    let active = if d.favourite {
        linear([solidcraft_vr::tune!(LASER_DASH_GOLD_R), solidcraft_vr::tune!(LASER_DASH_GOLD_G), solidcraft_vr::tune!(LASER_DASH_GOLD_B)])
    } else {
        linear([solidcraft_vr::tune!(LASER_DASH_ACTIVE_R), solidcraft_vr::tune!(LASER_DASH_ACTIVE_G), solidcraft_vr::tune!(LASER_DASH_ACTIVE_B)])
    };
    let half_width = marks::RAY_HALF_WIDTH * solidcraft_vr::tune!(LASER_DASH_WIDTH).clamp(0.3, 10.0);
    for (k, dash) in plan.dashes.iter().enumerate() {
        piece(&mut out, *dash, half_width, if k == d.active { active } else { pale });
    }
    out.truncate(DASH_VERTICES);
    out
}

/// The name of the tool just picked lies on the laser behind the dashes ([`name_place`]) for
/// [`LASER_NAME_SECONDS`], white words outlined dark, the laser cut away under it: whether it
/// does at all (over a half), how tall its letters are and how far it is from the dashes (the
/// figure's measure), and how far its top is tipped up off the laser toward the user (degrees;
/// at 0 it lies flat on the laser).
pub(crate) const LASER_NAME: f64 = 1.0;
pub(crate) const LASER_NAME_SIZE: f64 = 5.0;
pub(crate) const LASER_NAME_GAP: f64 = 1.5;
pub(crate) const LASER_NAME_TILT_DEGREES: f64 = 20.0;
const LASER_NAME_SECONDS: f64 = 1.5;
/// The name and what is before it take at most this share of the laser.
const LASER_NAME_MOST_SHARE: f64 = 0.9;
/// The name lies where this many dashes would end, however many the kind in hand has (the most
/// a kind has is five), so it stays where it is as the stick goes through the kinds; the laser
/// is whole between the dashes there are and the name.
const LASER_NAME_DASHES: usize = 6;

/// How much lighter the lasers and the dashes are where the model is in front of them (0 to 1:
/// that far toward white), so a laser going into or behind the workpiece reads as inside it. At 0
/// they are one colour all along, and the model's depth is not read for them.
pub(crate) const LASER_HIDDEN_LIGHTER: f64 = 0.25;

/// [`LASER_HIDDEN_LIGHTER`] as it is set now (0 to 1).
pub(crate) fn hidden_lighter() -> f32 {
    let lighter = solidcraft_vr::tune!(LASER_HIDDEN_LIGHTER);
    if lighter.is_finite() { lighter.clamp(0.0, 1.0) as f32 } else { 0.0 }
}

/// Whether the tool just picked is named on the laser ([`LASER_NAME`]).
pub(crate) fn names() -> bool {
    solidcraft_vr::tune!(LASER_NAME) > 0.5
}

/// Whether a name put on the laser `age` seconds ago still lies there ([`LASER_NAME_SECONDS`]).
pub(crate) fn named(age: f64) -> bool {
    names() && age <= solidcraft_vr::tune!(LASER_NAME_SECONDS).max(0.0)
}

/// How far back from the laser's end `at` the place of `tool`'s name begins (metres; the laser
/// from `from`, seen from `head`, the figure showing `shows`): where [`LASER_NAME_DASHES`]
/// dashes would end ([`DashPlan::cut`]), whatever dashes there are, so never before the end of
/// those.
pub(crate) fn name_from(tool: &str, head: [f64; 3], at: [f64; 3], from: [f64; 3], shows: f64) -> f64 {
    let base = cut(tool, head, at, shows);
    match dash_plan(Dashes { count: LASER_NAME_DASHES, active: 0, favourite: false }, base, head, at, from) {
        Some(plan) => plan.cut,
        None => base,
    }
}

/// Where the tool's name lies on the laser: its middle (the room), the directions its words run
/// along and their tops point, its letters' height (metres), and the part of the laser not
/// drawn under it (how far back from the laser's end it begins and ends).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NamePlace {
    pub at: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub letters: f64,
    pub near: f64,
    pub cut: f64,
}

/// The name's place on the laser of `aim` that ends at `at`, seen from `head`, `behind` (metres)
/// back from its end kept for the figure and the dashes ([`name_from`]): its middle on the laser a
/// gap further back, its words along the controller's right (so it rolls with the hand), their
/// tops toward the laser's end, tipped up off the laser toward the user by
/// [`LASER_NAME_TILT_DEGREES`]; seen from under the laser, their tops toward the hand instead, so
/// it is never read mirrored. Its size grows with the distance as the dashes' does. On a short
/// laser it comes nearer the end ([`LASER_NAME_MOST_SHARE`]). `None` with no laser to speak of.
pub(crate) fn name_place(aim: &solidcraft_xr::view::Pose, head: [f64; 3], at: [f64; 3], behind: f64) -> Option<NamePlace> {
    let [right, hand_up, back] = aim.axes()?;
    let way = back.map(|v| -v);
    let length = dot(sub(at, aim.position), way);
    if !(length.is_finite() && length > 0.0 && behind.is_finite() && behind >= 0.0) {
        return None;
    }
    let measure = measure(head, at);
    let letters = solidcraft_vr::tune!(LASER_NAME_SIZE).clamp(0.5, 60.0) * measure;
    let gap = solidcraft_vr::tune!(LASER_NAME_GAP).clamp(0.0, 60.0) * measure;
    let (s, c) = solidcraft_vr::tune!(LASER_NAME_TILT_DEGREES).clamp(0.0, 90.0).to_radians().sin_cos();
    // Half of what the letters take along the laser.
    let half = 0.5 * letters * c;
    let far = (behind + 2.0 * (gap + half)).min(length * solidcraft_vr::tune!(LASER_NAME_MOST_SHARE).clamp(0.1, 1.0));
    let middle = far - gap - half;
    if !(middle.is_finite() && middle > 0.0 && letters > 0.0) {
        return None;
    }
    let centre = sub(at, scale(way, middle));
    let along = if dot(sub(head, centre), hand_up) >= 0.0 { 1.0 } else { -1.0 };
    let up = add(scale(way, along * c), scale(hand_up, s));
    Some(NamePlace { at: centre, right, up, letters, near: (far - 2.0 * (gap + half)).max(0.0), cut: far })
}

/// The measure Select's arrow head is made in at `at` seen from `head` (metres): the figure's
/// ([`measure`]) by [`LASER_TIP_CONE_SCALE`].
fn cone_measure(head: [f64; 3], at: [f64; 3]) -> f64 {
    measure(head, at) * solidcraft_vr::tune!(LASER_TIP_CONE_SCALE).clamp(0.1, 4.0)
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
    let measure = cone_measure(head, at);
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

/// How far the controller whose laser goes `way` (a unit vector) is rolled about it, its own up
/// being `hand_up` (radians, anticlockwise as seen from behind it, which is to the left): 0 held
/// flat, its up as near the room's up as the laser's way lets it be. Pointing straight up or
/// down, where the room's up says nothing, flat is its up pointing on from the head (`head`,
/// `from`: where the head and the controller are). 0 where it cannot be told.
fn roll(way: [f64; 3], hand_up: [f64; 3], head: [f64; 3], from: [f64; 3]) -> f64 {
    let across = |d: [f64; 3]| sub(d, scale(way, dot(d, way)));
    let level = across([0.0, 1.0, 0.0]);
    let flat = if dot(level, level).sqrt() > LASER_TIP_NO_UP {
        unit(level)
    } else {
        // Straight down: flat is the controller's top pointing away from the user; straight up,
        // toward them.
        let ahead = [from[0] - head[0], 0.0, from[2] - head[2]];
        unit(across(if way[1] < 0.0 { ahead } else { scale(ahead, -1.0) }))
    };
    let (Some(flat), Some(up)) = (flat, unit(across(hand_up))) else { return 0.0 };
    let angle = dot(cross(flat, up), scale(way, -1.0)).atan2(dot(flat, up));
    if angle.is_finite() { angle } else { 0.0 }
}

/// The plane a figure lies in at `at` seen from `head`: the surface's (`normal`, turned toward
/// the head) or facing the head; and its right and up. Up is up as the user sees it there (the
/// room's up as it is seen from the head, laid into the plane: up a wall, away from the user on
/// a table), turned about the plane's normal as far as the controller is rolled (`hand_up`: the
/// controller's own up; [`roll`], [`LASER_TIP_ROLL`]), so the controller held flat it stands
/// upright to the user and rolled left it leans left. Where the user's up is no direction in the
/// plane (looking straight down on it, or along it) it is the way the laser from `from` goes
/// across it. The plane's normal, right, up, and whether it is a surface's.
fn frame(head: [f64; 3], at: [f64; 3], from: [f64; 3], normal: Option<[f64; 3]>, hand_up: Option<[f64; 3]>) -> Option<([f64; 3], [f64; 3], [f64; 3], bool)> {
    let toward = unit(sub(head, at))?;
    let flat = normal.and_then(unit).map(|n| if dot(n, toward) < 0.0 { scale(n, -1.0) } else { n });
    let plane = flat.unwrap_or(toward);
    let in_plane = |d: [f64; 3]| sub(d, scale(plane, dot(d, plane)));
    let long = |d: [f64; 3]| dot(d, d).sqrt() > LASER_TIP_NO_UP;
    // The room's up as the head sees it at the laser's end, and that laid into the plane.
    let seen_up = sub([0.0, 1.0, 0.0], scale(toward, toward[1]));
    let along = sub(at, from);
    let across = in_plane(along);
    let share = (dot(across, across) / dot(along, along).max(1e-18)).sqrt();
    let seen = sub(along, scale(toward, dot(along, toward)));
    let upright = Some(in_plane(seen_up))
        .filter(|up| long(seen_up) && long(*up))
        .and_then(unit)
        .or_else(|| unit(across).filter(|_| share > solidcraft_vr::tune!(LASER_TIP_SQUARE_ON)))
        .or_else(|| unit(in_plane(seen)))
        .or_else(|| unit(in_plane([0.0, 1.0, 0.0])))
        .or_else(|| unit(in_plane([1.0, 0.0, 0.0])))?;
    // Turned as the controller is rolled: anticlockwise as the head sees the plane.
    let turned = hand_up.zip(unit(along)).map_or(0.0, |(hand_up, way)| roll(way, hand_up, head, from)) * solidcraft_vr::tune!(LASER_TIP_ROLL).clamp(0.0, 2.0);
    let (sin, cos) = turned.sin_cos();
    let up = add(scale(upright, cos), scale(cross(plane, upright), sin));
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
    /// Places the lines stop short of as they do of the dots, with nothing drawn there (where,
    /// how big): the laser's end, which is the snap's, where a figure's line would cross it.
    holes: Vec<(P, f64)>,
}

/// A point of the Bézier curve of `control` at `t` (0 to 1).
fn bezier(control: &[P], t: f64) -> P {
    let mut points = control.to_vec();
    while points.len() > 1 {
        points = points.windows(2).map(|w| (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)).collect();
    }
    points.first().copied().unwrap_or((0.0, 0.0))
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
        for (middle, radius) in self.dots.iter().map(|(middle, radius, _)| (middle, radius)).chain(self.holes.iter().map(|(middle, radius)| (middle, radius))) {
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
        self.oval(middle, radius, radius, from, to, colour);
    }

    /// A part of an ellipse round `middle`, `across` and `up` its half axes, from `from` to `to`
    /// (degrees of its circle, anticlockwise from the right).
    fn oval(&mut self, middle: P, across: f64, up: f64, from: f64, to: f64, colour: [f32; 3]) {
        let pieces = ((RING_PIECES as f64 * (to - from).abs() / 360.0).ceil() as usize).clamp(2, RING_PIECES);
        let point = |k: usize| {
            let angle = (from + (to - from) * k as f64 / pieces as f64).to_radians();
            (middle.0 + across * angle.cos(), middle.1 + up * angle.sin())
        };
        for k in 0..pieces {
            self.line(point(k), point(k + 1), colour);
        }
    }

    /// The Bézier curve of `control`.
    fn curve(&mut self, control: &[P], colour: [f32; 3]) {
        for k in 0..CURVE_PIECES {
            self.line(bezier(control, k as f64 / CURVE_PIECES as f64), bezier(control, (k + 1) as f64 / CURVE_PIECES as f64), colour);
        }
    }

    /// A dotted line from `a` to `b`: short dashes ([`DOTTED`] long, as far apart).
    fn dotted(&mut self, a: P, b: P, colour: [f32; 3]) {
        let length = (b.0 - a.0).hypot(b.1 - a.1);
        // An odd count of dash and gap lengths, so it starts and ends on a dash.
        let steps = ((length / DOTTED).round() as usize).max(1) | 1;
        let along = |k: usize| (a.0 + (b.0 - a.0) * k as f64 / steps as f64, a.1 + (b.1 - a.1) * k as f64 / steps as f64);
        for k in (0..steps).step_by(2) {
            self.line(along(k), along(k + 1), colour);
        }
    }

    /// A dotted circle round `middle`, `radius` out: [`RING_DASHES`] short dashes, the gaps
    /// between them at every 15° from the right (where a hexagon's corners and its sides'
    /// middles are).
    fn dotted_ring(&mut self, middle: P, radius: f64, colour: [f32; 3]) {
        let pitch = 360.0 / RING_DASHES as f64;
        let on = |degrees: f64| (middle.0 + radius * degrees.to_radians().cos(), middle.1 + radius * degrees.to_radians().sin());
        for k in 0..RING_DASHES {
            let from = pitch * (k as f64 + 0.25);
            self.line(on(from), on(from + pitch * 0.5), colour);
        }
    }

    /// A rectangle's outline with its corners rounded (`round` their radius), `half` each way
    /// from the middle, open at the bottom where the laser comes in.
    fn rounded_box_open_below(&mut self, half: f64, round: f64, colour: [f32; 3]) {
        let (h, i) = (half, half - round);
        self.line((-i, h), (i, h), colour);
        self.line((-h, -i), (-h, i), colour);
        self.line((h, -i), (h, i), colour);
        self.line((-i, -h), (-STEM_GAP, -h), colour);
        self.line((STEM_GAP, -h), (i, -h), colour);
        for (k, middle) in [(i, i), (-i, i), (-i, -i), (i, -i)].into_iter().enumerate() {
            self.arc(middle, round, 90.0 * k as f64, 90.0 * (k + 1) as f64, colour);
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
/// A rounded rectangle's corner radius.
const ROUND: f64 = 1.1;
/// How many straight pieces a Bézier curve is drawn in, how long a dotted line's dashes are,
/// and how many dashes a dotted circle has.
const CURVE_PIECES: usize = 24;
const DOTTED: f64 = 0.45;
const RING_DASHES: usize = 24;
/// How big the place is that a figure's lines leave free at the laser's end, where they would
/// cross it.
const HOLE: f64 = 0.45;

/// The figure of `tool` (a drawing tool's command, `vr_sketch_draw::SELECT`, `TRIM` or the
/// construction line) at the end `at` of the laser that comes from `from`, seen from `head` (the
/// room), in the laser's `colour` (linear light), lying on the surface whose `normal` is given
/// (the room; facing the head where there is none), turned as the controller is rolled
/// (`hand_up`: its own up, [`frame`]), as much of it showing as `shows` says (0 to 1, [`fade`]).
/// Nothing of it stands on the laser's end itself (the snap's place, [`snap`]); the Line, and a
/// tool with no figure of its own, has none; Select has its arrow head ([`cone`]), which does
/// not fade. At most [`MAX_VERTICES`].
pub(crate) fn vertices(tool: &str, head: [f64; 3], at: [f64; 3], from: [f64; 3], colour: [f32; 3], normal: Option<[f64; 3]>, hand_up: Option<[f64; 3]>, shows: f64) -> Vec<Vertex> {
    if tool == bridge::SELECT {
        return cone(head, at, from, colour);
    }
    if !(shows > SHOWS_LEAST) {
        return Vec::new();
    }
    let Some((plane, right, up, flat)) = frame(head, at, from, normal, hand_up) else { return Vec::new() };
    let measure = measure(head, at);
    let lift = if flat { solidcraft_vr::tune!(LASER_TIP_FLAT_LIFT) } else { solidcraft_vr::tune!(LASER_TIP_LIFT) }.max(0.0) * measure;
    let alpha = (solidcraft_vr::tune!(LASER_TIP_OPACITY).clamp(0.05, 1.0) * shows.min(1.0)) as f32;
    let half_width = marks::RAY_HALF_WIDTH * solidcraft_vr::tune!(LASER_TIP_STROKE).clamp(0.2, 10.0);
    let mut c = Canvas { out: Vec::new(), middle: add(at, scale(plane, lift)), right, up, normal: plane, measure, half_width, alpha, turn: 0.0, dots: Vec::new(), holes: Vec::new() };
    let dark = colour;
    // What only guides a shape (dotted): the brown construction geometry is told by.
    let guide = BROWN;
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
        // The line going out both ways from its middle.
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
        "sketch.rectangle.two_point" => {
            c.take(&[(-BOX, BOX), (BOX, BOX)], PALE_DOT, pale);
            c.box_open_below(BOX, dark);
        }
        // Rounded: its corners round, the dots on the two upper ones.
        "sketch.rectangle.rounded" => {
            let on = BOX - ROUND + ROUND * std::f64::consts::FRAC_1_SQRT_2;
            c.take(&[(-on, on), (on, on)], PALE_DOT, pale);
            c.rounded_box_open_below(BOX, ROUND, dark);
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
        // Slots: its two middles; its two ends; or its centre (the laser's end), a middle and
        // its width.
        "sketch.slot.center_to_center" | "sketch.slot.overall" | "sketch.slot.center_point" => {
            let (half, radius) = (1.9, 1.5);
            match tool {
                "sketch.slot.overall" => c.take(&[(-half - radius, 0.0), (half + radius, 0.0)], PALE_DOT, pale),
                "sketch.slot.center_point" => c.take(&[(half, 0.0), (half, radius)], PALE_DOT, pale),
                _ => c.take(&[(-half, 0.0), (half, 0.0)], PALE_DOT, pale),
            }
            c.arc((half, 0.0), radius, -90.0, 90.0, dark);
            c.arc((-half, 0.0), radius, 90.0, 270.0, dark);
            c.line((-half, radius), (half, radius), dark);
            c.line((-half, -radius), (-STEM_GAP, -radius), dark);
            c.line((STEM_GAP, -radius), (half, -radius), dark);
        }
        // Arc slots, bent over the laser's end: the two ends of its middle line and a point on
        // it; or the middle line's centre and its two ends.
        "sketch.slot.arc_three_point" | "sketch.slot.arc_center" => {
            let (middle, radius, half_width, from, to) = ((0.0, -0.95), 2.6, 0.9, 25.0_f64, 155.0_f64);
            let on = |degrees: f64| (middle.0 + radius * degrees.to_radians().cos(), middle.1 + radius * degrees.to_radians().sin());
            let (right, left) = (on(from), on(to));
            if tool == "sketch.slot.arc_center" {
                c.take(&[middle, right, left], PALE_DOT, pale);
                c.dotted(middle, right, guide);
                c.dotted(middle, left, guide);
            } else {
                c.take(&[right, on(90.0), left], PALE_DOT, pale);
            }
            c.arc(middle, radius + half_width, from, to, dark);
            c.arc(middle, radius - half_width, from, to, dark);
            c.arc(right, half_width, from, from - 180.0, dark);
            c.arc(left, half_width, to, to + 180.0, dark);
        }
        // Polygons: six sides; a corner, a side, or two corners (its middle is the laser's end).
        // Dotted, the circle it stands in (its corners on it) or round (its sides on it).
        "sketch.polygon.inscribed" | "sketch.polygon.circumscribed" | "sketch.polygon.edge" => {
            let corner = |k: usize| on_ring(30.0 + 60.0 * k as f64);
            let side = ((corner(0).0 + corner(1).0) * 0.5, (corner(0).1 + corner(1).1) * 0.5);
            match tool {
                "sketch.polygon.inscribed" => {
                    c.take(&[corner(1)], PALE_DOT, pale);
                    c.dotted_ring((0.0, 0.0), RING, guide);
                }
                "sketch.polygon.circumscribed" => {
                    c.take(&[side], PALE_DOT, pale);
                    c.dotted_ring((0.0, 0.0), side.0.hypot(side.1), guide);
                }
                _ => c.take(&[corner(0), corner(1)], PALE_DOT, pale),
            }
            for k in 0..6 {
                c.line(corner(k), corner(k + 1), dark);
            }
        }
        // Splines. Through its points: an S through four dots.
        "sketch.spline.fit_point" => {
            let first = [(-3.2, -1.5), (-2.2, 2.3), (-0.7, 2.3), (0.0, 0.0)];
            let second = [(0.0, 0.0), (0.7, -2.3), (2.2, -2.3), (3.2, 1.5)];
            c.holes.push(((0.0, 0.0), HOLE));
            c.take(&[first[0], bezier(&first, 0.5), bezier(&second, 0.5), second[3]], PALE_DOT, pale);
            c.curve(&first, dark);
            c.curve(&second, dark);
        }
        // By its control points: the curve between them, the dots on the control polygon
        // (dotted) and off the curve; four of them, or six for the one of degree 5.
        "sketch.spline.control_point" | "sketch.spline.control_point_5" => {
            let control: &[P] = if tool == "sketch.spline.control_point" {
                &[(-3.0, -2.0), (-1.5, 2.75), (1.5, -2.75), (3.0, 2.0)]
            } else {
                &[(-3.7, -1.2), (-2.4, 2.8), (-0.8, -2.8), (0.8, 2.8), (2.4, -2.8), (3.7, 1.2)]
            };
            c.holes.push(((0.0, 0.0), HOLE));
            c.take(control, PALE_DOT, pale);
            c.curve(control, dark);
            for edge in control.windows(2) {
                c.dotted(edge[0], edge[1], guide);
            }
        }
        // The ellipse about its middle (the laser's end): the end of one axis and of the other.
        "sketch.ellipse" => {
            let (across, up) = (3.2, 2.0);
            c.take(&[(across, 0.0), (0.0, up)], PALE_DOT, pale);
            c.oval((0.0, 0.0), across, up, 0.0, 360.0, dark);
        }
        // The conic: an arch over the laser's end, its two ends and its top.
        "sketch.conic" => {
            let (middle, across, up) = ((0.0, -0.3), 3.0, 2.1);
            let on = |degrees: f64| (middle.0 + across * degrees.to_radians().cos(), middle.1 + up * degrees.to_radians().sin());
            c.take(&[on(15.0), on(90.0), on(165.0)], PALE_DOT, pale);
            c.oval(middle, across, up, 15.0, 165.0, dark);
        }
        // The Line, and any tool with no figure of its own: the laser alone.
        _ => {}
    }
    c.finish()
}

/// Where the drawn point is snapped, marked at `at` (the room) seen from `head`, the laser coming
/// from `from`: a small white dot for a place on a line (a curve, an edge), a small white square
/// for a point (`point`: an end, a corner, a middle, a centre), lying on the surface whose
/// `normal` is given as the figure does (turned with it, `hand_up`), a little nearer the head
/// than that place ([`SNAP_MARK_NEARER`]). At most [`SNAP_VERTICES`].
pub(crate) fn snap(head: [f64; 3], at: [f64; 3], from: [f64; 3], point: bool, normal: Option<[f64; 3]>, hand_up: Option<[f64; 3]>) -> Vec<Vertex> {
    let Some((plane, right, up, flat)) = frame(head, at, from, normal, hand_up) else { return Vec::new() };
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
    /// construction line cuts the laser short. (Select, which the ring no longer lists, has its
    /// arrow head.)
    #[test]
    fn every_tool_of_the_ring_has_a_figure_round_the_lasers_end() {
        let normal = unit([0.2, 1.0, 0.4]).unwrap();
        for tool in bridge::FAMILIES.iter().flat_map(|family| family.iter()).chain(&["sketch.line.midpoint", "sketch.arc.tangent"]) {
            for surface in [None, Some(normal)] {
                let figure = vertices(tool, HEAD, AT, FROM, [0.01, 0.3, 0.06], surface, Some([0.3, 0.9, 0.1]), 1.0);
                assert_eq!(figure.is_empty(), *tool == bridge::LINE, "{tool}");
                assert!(figure.len() <= MAX_VERTICES && figure.len() % 3 == 0, "{tool}: {}", figure.len());
                assert!(figure.iter().all(|v| v.colour[3] < 1.0), "{tool}: see-through");
                let far = figure.iter().map(|v| dot(off(v), off(v)).sqrt()).fold(0.0, f64::max);
                assert!(far < 0.05, "{tool}: {far} m from the laser's end");
                if surface.is_some() && *tool != bridge::CONSTRUCTION_LINE {
                    let above = figure.iter().map(|v| dot(off(v), normal)).fold((f64::MAX, f64::MIN), |(low, high), h| (low.min(h), high.max(h)));
                    assert!(figure.is_empty() || (above.0 > 0.0 && above.1 < 0.002 && above.1 - above.0 < 1e-5), "{tool}: {above:?} off the surface");
                }
                // The laser's end is the snap's: no dot of the figure is on it.
                let dots_on_end = figure.chunks(3).filter(|corners| corners.iter().any(|v| dot(off(v), off(v)).sqrt() < 0.2 * measure(HEAD, AT))).count();
                assert!(dots_on_end == 0, "{tool}: {dots_on_end} triangles on the laser's end");
            }
            assert_eq!(cut(tool, HEAD, AT, 1.0) > 0.0, *tool == bridge::CONSTRUCTION_LINE, "{tool}");
        }
    }

    /// Select's arrow head is a solid along the laser: from the laser's end back as far as the
    /// laser is cut short, widest at its back, solid colour, its sides lit differently; seen from
    /// behind (the hand's side) its back is seen, from in front its tip.
    #[test]
    fn selects_arrow_head_is_a_cone_along_the_laser() {
        let way = unit(sub(AT, FROM)).unwrap();
        let cone = vertices(bridge::SELECT, HEAD, AT, FROM, [0.01, 0.3, 0.06], Some([0.0, 1.0, 0.0]), None, 0.0);
        assert!(!cone.is_empty() && cone.len() % 3 == 0 && cone.len() <= MAX_VERTICES);
        assert!(cone.iter().all(|v| v.colour[3] == 1.0), "solid");
        let along: Vec<f64> = cone.iter().map(|v| dot(off(v), way)).collect();
        let (back, front) = (along.iter().copied().fold(f64::MAX, f64::min), along.iter().copied().fold(f64::MIN, f64::max));
        assert!(front.abs() < 1e-6 && (back + cut(bridge::SELECT, HEAD, AT, 0.0)).abs() < 1e-6, "{back} to {front}");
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

    /// The figure goes away while a shape is drawn and comes back after it, in a moment; gone,
    /// nothing of it is drawn and the laser is whole.
    #[test]
    fn the_figure_fades_away_while_a_shape_is_drawn() {
        let tool = "sketch.rectangle.center";
        let mut shows = 1.0;
        for _ in 0..40 {
            shows = fade(shows, true, 1.0 / 90.0);
        }
        assert_eq!(shows, 0.0);
        assert!(vertices(tool, HEAD, AT, FROM, [0.01, 0.3, 0.06], None, None, shows).is_empty());
        assert_eq!(cut(bridge::CONSTRUCTION_LINE, HEAD, AT, shows), 0.0);
        let half = fade(1.0, true, LASER_TIP_FADE_SECONDS / 2.0 * 0.999);
        assert!(half > 0.4 && half < 0.6, "{half}");
        let dim = vertices(tool, HEAD, AT, FROM, [0.01, 0.3, 0.06], None, None, half);
        assert!(!dim.is_empty() && dim.iter().all(|v| v.colour[3] < LASER_TIP_OPACITY as f32 * 0.7), "paler as it goes");
        for _ in 0..40 {
            shows = fade(shows, false, 1.0 / 90.0);
        }
        assert_eq!(shows, 1.0);
    }

    /// The figure's up is up as the user sees it: up a wall and away from the user on a table,
    /// whatever way the laser comes in; the controller rolled left, it leans left as far.
    #[test]
    fn the_figure_stands_upright_to_the_user_and_leans_as_the_controller_rolls() {
        // A wall ahead (facing the user, +Z), the laser coming in from below and from the right.
        let head = [0.0, 1.6, 0.0];
        let at = [0.0, 1.5, -1.0];
        for from in [[0.0, 1.0, -0.3], [0.4, 1.3, -0.3]] {
            let (plane, right, up, flat) = frame(head, at, from, Some([0.0, 0.0, 1.0]), Some([0.0, 1.0, 0.0])).unwrap();
            assert!(flat && plane[2] > 0.99);
            assert!(up[1] > 0.99 && right[0] > 0.99, "{from:?}: up {up:?}, right {right:?}");
        }
        // A table below: up is away from the user.
        let on_table = [0.0, 0.8, -0.6];
        let (_, _, up, _) = frame(head, on_table, [0.2, 1.0, -0.2], Some([0.0, 1.0, 0.0]), None).unwrap();
        assert!(up[2] < -0.99, "{up:?}");
        // The controller pointing straight ahead (−Z), rolled 30° to the left: its up leans to −X.
        let from = [0.0, 1.5, -0.2];
        let lean = 30.0_f64.to_radians();
        let hand_up = [-lean.sin(), lean.cos(), 0.0];
        assert!((roll([0.0, 0.0, -1.0], hand_up, head, from) - lean).abs() < 1e-9);
        let (_, _, up, _) = frame(head, at, from, Some([0.0, 0.0, 1.0]), Some(hand_up)).unwrap();
        assert!((up[0] + lean.sin()).abs() < 1e-6 && (up[1] - lean.cos()).abs() < 1e-6, "{up:?}");
        // Rolled right, it leans right; pitched down and not rolled, it stands upright still.
        let (_, _, up, _) = frame(head, at, from, Some([0.0, 0.0, 1.0]), Some([lean.sin(), lean.cos(), 0.0])).unwrap();
        assert!(up[0] > 0.49 && up[1] > 0.8, "{up:?}");
        let down = unit([0.0, -1.0, -1.0]).unwrap();
        assert!(roll(down, unit([0.0, 1.0, -1.0]).unwrap(), head, from).abs() < 1e-9);
        // Straight down, its top pointing on from the head: not rolled.
        assert!(roll([0.0, -1.0, 0.0], [0.0, 0.0, -1.0], head, [0.0, 1.2, -0.3]).abs() < 1e-9);
    }

    /// The dashes: one for each tool, the first nearest the laser's end, behind the laser's whole
    /// end and a gap, the laser going on behind the last gap; the one in hand in its own colour
    /// (gold among the favourites), the others pale; all of it shorter on a short laser.
    #[test]
    fn the_laser_is_cut_into_a_dash_for_each_tool_of_the_kind() {
        // Seen square on from the side, so nothing is grown.
        let (at, from) = ([0.0, 1.6, -1.0], [0.0, 1.6, 0.0]);
        let head = [0.5, 1.6, -1.0];
        let m = measure(head, at);
        let d = Dashes { count: 4, active: 1, favourite: false };
        let plan = dash_plan(d, 0.0, head, at, from).unwrap();
        assert_eq!(plan.dashes.len(), 4);
        assert!((plan.stem.0).abs() < 1e-12 && (plan.stem.1 - LASER_DASH_FROM_TIP * m).abs() < 1e-9, "{:?}", plan.stem);
        assert!((plan.dashes[0].0 - plan.stem.1 - LASER_DASH_GAP * m).abs() < 1e-9);
        for pair in plan.dashes.windows(2) {
            assert!((pair[0].1 - pair[0].0 - LASER_DASH_LENGTH * m).abs() < 1e-9 && (pair[1].0 - pair[0].1 - LASER_DASH_GAP * m).abs() < 1e-9, "{pair:?}");
        }
        assert!((plan.cut - plan.dashes[3].1 - LASER_DASH_GAP * m).abs() < 1e-9);
        // Behind what the tool's figure took of the laser's end.
        let behind = dash_plan(d, 0.01, head, at, from).unwrap();
        assert!((behind.stem.0 - 0.01).abs() < 1e-12 && (behind.cut - plan.cut - 0.01).abs() < 1e-9);
        // Seen nearly end on they are drawn longer, as far as they may be.
        let end_on = dash_plan(d, 0.0, [0.0, 1.62, 0.1], at, from).unwrap();
        let (long, was) = (end_on.dashes[0].1 - end_on.dashes[0].0, plan.dashes[0].1 - plan.dashes[0].0);
        assert!(long > 2.0 * was, "{long} {was}");
        // On a short laser all of it takes its share of it and no more.
        let short = dash_plan(d, 0.0, head, [0.0, 1.6, -0.02], from).unwrap();
        assert!((short.cut - 0.02 * LASER_DASH_MOST_SHARE).abs() < 1e-9, "{}", short.cut);
        assert_eq!(dash_plan(Dashes { count: 0, ..d }, 0.0, head, at, from), None);
        // The pieces: the laser's whole end and four dashes, a box each; the second in its own colour.
        let aim = solidcraft_xr::view::Pose { position: from, ..solidcraft_xr::view::Pose::IDENTITY };
        let green = [0.01, 0.3, 0.06];
        let pieces = dash_vertices(&plan, d, &aim, 1.0, green);
        assert_eq!(pieces.len(), 5 * 36);
        assert!(pieces.len() <= DASH_VERTICES);
        let far = pieces.iter().map(|v| f64::from(v.position[2])).fold(f64::MAX, f64::min);
        let near = pieces.iter().map(|v| f64::from(v.position[2])).fold(f64::MIN, f64::max);
        assert!((far + 1.0).abs() < 1e-6 && (near + 1.0 - plan.dashes[3].1).abs() < 1e-6, "{far} {near}");
        let reddest = |from: usize| pieces[from * 36..(from + 1) * 36].iter().map(|v| v.colour[0] / v.colour[1].max(1e-6)).fold(0.0, f32::max);
        assert!(reddest(2) > 5.0 && reddest(1) < 1.5 && reddest(3) < 1.5, "the second dash is the one in hand");
        let gold = dash_vertices(&plan, Dashes { favourite: true, ..d }, &aim, 1.0, green);
        let blue = |v: &Vertex| v.colour[2] / v.colour[0].max(1e-6);
        assert!(gold[2 * 36..3 * 36].iter().all(|v| blue(v) < 0.1), "gold among the favourites");
    }

    /// The tool's name lies on the laser behind the dashes, in one place however many dashes the
    /// kind in hand has (behind where the most there are would end): its middle on the laser,
    /// the laser not drawn under it; its words along the hand's right, their tops toward the
    /// laser's end and tipped up toward a head over the laser, and toward the hand for a head
    /// under it (never mirrored).
    #[test]
    fn the_tools_name_lies_on_the_laser_behind_the_dashes() {
        let aim = solidcraft_xr::view::Pose { position: [0.0, 1.0, 0.0], orientation: [0.0, 0.0, 0.0, 1.0] };
        let (head, at) = ([0.0, 1.5, 0.3], [0.0, 1.0, -1.0]);
        let behind = name_from("sketch.rectangle.two_point", head, at, aim.position, 1.0);
        for count in 1..=5 {
            let plan = dash_plan(Dashes { count, active: 0, favourite: false }, 0.0, head, at, aim.position).unwrap();
            assert!(plan.cut < behind, "{count} dashes end at {}, before the name's place at {behind}", plan.cut);
        }
        let place = name_place(&aim, head, at, behind).unwrap();
        let back = dot(sub(at, place.at), [0.0, 0.0, -1.0]);
        assert!(place.at[0].abs() < 1e-12 && (place.at[1] - 1.0).abs() < 1e-12, "on the laser: {:?}", place.at);
        assert!((place.near - behind).abs() < 1e-12 && back > place.near && place.cut > back && place.cut < 1.0, "{behind} < {back} < {}", place.cut);
        assert!(place.letters > 0.0);
        assert_eq!(place.right, [1.0, 0.0, 0.0]);
        assert!(place.up[2] < -0.5 && place.up[1] > 0.0, "tops away, tipped up: {:?}", place.up);
        let under = name_place(&aim, [0.0, 0.5, 0.3], at, behind).unwrap();
        assert!(under.up[2] > 0.5 && under.up[1] > 0.0, "from under: tops toward the hand: {:?}", under.up);
        // A short laser: all of it nearer the end.
        let short = name_place(&aim, head, [0.0, 1.0, -0.03], 0.02).unwrap();
        assert!(short.cut <= 0.03 * LASER_NAME_MOST_SHARE + 1e-12);
        assert_eq!(name_place(&aim, head, at, f64::NAN), None);
    }

    /// The snap's mark is a small white dot on a line and a small white square on a point, at
    /// the laser's end.
    #[test]
    fn the_snaps_mark_is_a_white_dot_or_square_at_the_lasers_end() {
        let width = 2.0 * marks::RAY_HALF_WIDTH * grow(HEAD, AT);
        for (point, corners) in [(false, DOT_PIECES * 6), (true, 12)] {
            let mark = snap(HEAD, AT, FROM, point, Some([0.0, 1.0, 0.0]), None);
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
            holes: Vec::new(),
        };
        c.take(&[(0.0, 0.0)], 1.0, [1.0; 3]);
        let kept = c.clear_of_dots((-4.0, 0.0), (4.0, 0.0));
        let reach = 1.0 + LASER_TIP_HALO;
        assert_eq!(kept.len(), 2);
        assert!((kept[0].1 - (4.0 - reach) / 8.0).abs() < 1e-9 && (kept[1].0 - (4.0 + reach) / 8.0).abs() < 1e-9, "{kept:?}");
        assert_eq!(c.clear_of_dots((-4.0, 3.0), (4.0, 3.0)), [(0.0, 1.0)], "a line clear of it is whole");
    }
}
