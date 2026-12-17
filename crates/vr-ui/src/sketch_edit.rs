//! Editing and dimensioning an open sketch with the right hand's grab sphere (docs/vr.md,
//! "Editing and dimensioning a sketch by hand"). What of the sketch the sphere is on, the drags,
//! the values and the dimensions placed are the app's (`ui_egui::vr_sketch_edit`, on the sketch's
//! exact geometry and through its commands); the value's change follows the hand as a handle's
//! does (`solidcraft_vr::handles::Drag`). Here they meet the frame:
//!
//! - **What the sphere is on**, while a sketch is open: a point anywhere in it, else a curve it
//!   reaches, else a dimension's value within [`TEXT_REACH`] past it, else a relation's glyph, else
//!   a body's corner or edge (the workpiece's, for a relation or a dimension to tie the sketch to:
//!   lit where it is; once selected, where it lands on the sketch's plane is drawn dotted, a dot
//!   for a corner, in the selection's colour), else the closed shape it is over; lit in the
//!   sphere's red (a glyph with what it ties). What a
//!   press takes with it is the sphere's size's ([`Step::choice`]), all of it lit while the sphere
//!   hovers: at its smallest that one thing alone; at the next every point and every curve in it
//!   together; at the largest and past it every closed shape it is over too. Whatever is alone in
//!   the sphere is taken at every size.
//! - **Right B with the right grip held** on one of them deletes it (the whole selection when it
//!   is in it, and everything the press took), as the window's Delete does
//!   ([`SketchEdit::back`]).
//! - **The right grip** pressed on one of them is this module's until let go ([`take_right_grip`]):
//!   let go without moving (a tap), what the press takes is selected, in place of the selection, or
//!   added to it with the left grip held (so press after press gathers a selection); a tap on what
//!   is all selected already takes that out of the selection instead, the rest staying (tap, tap
//!   toggles); moved [`DRAG_START`], a point or a curve is dragged as the mouse drags it, with
//!   everything selected when it is (what the press takes joins the selection first with the left
//!   grip held, or when the press was on something already selected; else it is the selection),
//!   and stays selected when let go. What can turn (a
//!   curve, a point dragged with a selection) also turns with the hand's twist about the sketch's
//!   normal, past [`TWIST_START`], about where the hand took hold, in the same frame as the move
//!   and as far as the constraints let it. Moved [`SCRUB_START`] on a value, the value follows the
//!   hand up and down. Pressed on nothing, it is the model's grab as ever.
//! - **The Dimension tool**, while the left trigger is held, pressed with the right hand idle (a
//!   momentary button), or armed from the tool arc until B ([`SketchEdit::arm_dimension`]): each
//!   right grip press on a point or a curve picks it, and as soon as the picks make a dimension it
//!   stands on the sketch with its value. The trigger let go, the grip goes back to its own work at
//!   once (picks that made no dimension go); the dimension standing stays: right A keeps it, right
//!   B takes it back. Its value taken by the grip while the trigger still holds the tool turns the
//!   trigger into that change's snap (the dimension stays placed, the hold picks no more). Pressed with the right hand busy (drawing, holding something of the sketch, a
//!   number or a handle changing), the trigger is that work's snap until let go instead.
//! - **While a drag or a value's change is live**, the left trigger held is the snap (a tick in the
//!   right hand at each step it takes: a dragged point on the grid, a curve or a selection dragged
//!   by it in whole steps, a turn by whole angle steps, a value by its step) and the left stick the
//!   level, about the snapping's
//!   centre ([`Step::centre`]): they select nothing and undo nothing. The left grip snaps nothing:
//!   it stays the model's, and gathers the selection.
//! - **Drawn in the room**: the sketch's dimensions (their lines and their values), what the sphere
//!   is on in the sphere's red, the Dimension tool's picks in the accent; the readout inside the
//!   right controller.
//!
//! [`take_right_grip`]: SketchEdit::take_right_grip

use serde_json::{Value, json};
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::ui_kit::{Literal, scrub_text};
use solidcraft_ui_egui::vr_handles::Unit;
use solidcraft_ui_egui::vr_sketch_edit::{self as edit, On};
use solidcraft_vr::handles::Drag as ValueDrag;
use solidcraft_vr::marks::{self, Vertex};
use solidcraft_vr::room::Transform;
use solidcraft_vr::scrub::{Felt, Level, Quantity};
use solidcraft_xr::input::{Button, HandInput, Pulse};

use crate::grab_sphere::HAND;
use crate::handles::{READOUT_EVERY, WRITE_BUSY, WRITE_EVERY};
use crate::number_scrub::{LEVEL, REFUSED, STARTED, STEPPED};

/// The other hand: its trigger snaps and its stick sets the level while the right hand drags.
const OTHER: usize = 1 - HAND;

/// The most dimensions' values standing in the room at once: the nearest the head.
pub(crate) const MAX_DIMS: usize = 24;

/// The most pieces a dimension's lines are drawn with, and a lit or picked curve.
const DIM_SEGMENTS: usize = 48;
const CURVE_SEGMENTS: usize = 160;

/// The most curves, points and closed shapes' loops lit together, of everything a press takes at
/// once at the sphere's larger sizes (a chain of curves at the next size lit whole).
const MAX_LIT: usize = 48;

/// The most pieces of where the selected body edges and corners land on the sketch's plane drawn
/// at once.
const MAX_PROJECTED: usize = 8;

/// Where a selected body edge lands on the sketch's plane is drawn dotted: dashes this long, this
/// far apart (room metres), at most [`CURVE_SEGMENTS`] dashes a piece.
const DASH: f64 = 0.003;
const DASH_GAP: f64 = 0.002;

/// A circle's or an arc's centre, drawn as the window draws a sketch point: half the side of its
/// square, and the radius of the ring round a selected one (room metres; the window's are 5 and
/// 12 points across), the ring in so many pieces, and at most so many centres.
const CENTRE_HALF: f64 = 0.0015;
const CENTRE_RING: f64 = 0.0035;
const RING_SEGMENTS: usize = 10;
const MAX_CENTRES: usize = 400;

/// The sketch's origin: its X and Y arrows' length in the room whatever the model's scale, their
/// heads' length and how far off the shaft they spread (radians), and half their width (metres).
const ORIGIN_ARROW: f64 = 0.025;
const ORIGIN_HEAD: f64 = 0.005;
const ORIGIN_SPREAD: f64 = 0.45;
const ORIGIN_HALF_WIDTH: f64 = 0.0008;

/// The sketch's third arrow, along its plane's normal, in the third axis's colour: how much of it
/// covers what is behind (0 to 1), and its length as a share of the other two's (its head and
/// width are theirs).
const ORIGIN_NORMAL_OPACITY: f64 = 0.6;
const ORIGIN_NORMAL_SHARE: f64 = 1.0 / 3.0;

/// A relation's glyph: its side in the room (metres) whatever the model's scale, how far past the
/// sphere it is reached (a share of its side, as the window's pointer reaches its glyphs), at
/// most so many standing at once (the nearest the head), and at most so many curves and points it
/// ties lit with it.
pub(crate) const GLYPH_SIZE: f64 = 0.01;
const GLYPH_REACH: f64 = 0.6;
/// The Select tool's laser is on a glyph within this many times half its side of its middle (a
/// ball round it, so it is as easy to hit from any side): under 1, the laser must be almost on
/// it. The glyph it is on holds it to [`GLYPH_HOVER_SCALE`] times that, so it does not flicker.
pub(crate) const GLYPH_RAY_EASE: f64 = 0.7;
/// The glyph the laser or the sphere is on stands this many times its size.
pub(crate) const GLYPH_HOVER_SCALE: f64 = 1.4;
/// Over a half: only the relations near the hand stand, those within [`GLYPHS_NEAR_RADIUS`]
/// (room metres) of where the right laser meets the sketch or of the grab sphere, and those that
/// tie something selected or what the hand is on. Off: all of them stand.
pub(crate) const GLYPHS_NEAR_ONLY: f64 = 0.0;
pub(crate) const GLYPHS_NEAR_RADIUS: f64 = 0.06;
pub(crate) const MAX_GLYPHS: usize = 32;
const MAX_TIES: usize = 4;

/// Where the grab sphere meets the sketch's plane: the ring of the cut in so many pieces; the
/// shadow under its middle shows from this many of its radii off the plane, and at least this far
/// (room metres), growing to this half side (metres) as the sphere comes down to the plane.
const CONTACT_SEGMENTS: usize = 32;
const CONTACT_REACH_RADII: f64 = 3.0;
const CONTACT_REACH_LEAST: f64 = 0.03;
const SHADOW_HALF: f64 = 0.002;

/// Switches for measuring, live, what an open sketch's work on every frame costs (above 0.5 on,
/// as by default; off, that work is not done and nothing else changes): the bodies' corners and
/// edges looked for under the sphere when it is on nothing of the sketch (`vr_sketch_edit`'s
/// `touched`: off, they are not taken); the relations' glyphs laid out (off, none stand); and the
/// drawing's and a drag's snapping measured onto the edges of model faces in the sketch's plane
/// (`vr_sketch_draw::snap`'s last stage: off, only its worked-out points are offered).
const SKETCH_MODEL_TOUCH: f64 = 1.0;
const SKETCH_GLYPHS: f64 = 1.0;
const SNAP_MODEL_EDGES: f64 = 1.0;

/// Switches for measuring, live, what keeping work from one frame to the next saves (above 0.5
/// the work is kept, as by default; off, it is done again as it was before the keeping came, and
/// nothing else changes): the model's corners and edges the snapping offers, kept while the
/// bodies and the sketch's plane are the same, so through a whole drag (off, they are made again
/// whenever the session's revision moves, which a drag does on every frame); and the finished
/// sketches' lines the grab sphere is tried against, kept while the design is the same (off,
/// every shown sketch's curves are sampled again on every frame).
const KEEP_MODEL_SNAPS: f64 = 1.0;
const KEEP_TOUCHED_SKETCHES: f64 = 1.0;

/// Whether only the relations near the hand stand now ([`GLYPHS_NEAR_ONLY`]).
pub(crate) fn near_only() -> bool {
    solidcraft_vr::tune!(GLYPHS_NEAR_ONLY) > 0.5
}

/// A relation's glyph's side in the room now ([`GLYPH_SIZE`], metres).
pub(crate) fn glyph_size() -> f64 {
    solidcraft_vr::tune!(GLYPH_SIZE)
}

/// Whether the snapping measures onto the model faces' edges now ([`SNAP_MODEL_EDGES`]), for the
/// drawing (`sketch_draw`) and a drag alike.
pub(crate) fn snap_model_edges() -> bool {
    solidcraft_vr::tune!(SNAP_MODEL_EDGES) > 0.5
}

/// Whether the snapping keeps the model's corners and edges while the bodies and the plane are
/// the same ([`KEEP_MODEL_SNAPS`]), for the drawing (`sketch_draw`) and a drag alike.
pub(crate) fn keep_model_snaps() -> bool {
    solidcraft_vr::tune!(KEEP_MODEL_SNAPS) > 0.5
}

/// Whether the finished sketches' lines are kept for the grab sphere ([`KEEP_TOUCHED_SKETCHES`];
/// `vr_sketch_draw::sketch_touched`, asked every frame by `Vr::step`).
pub(crate) fn keep_touched_sketches() -> bool {
    solidcraft_vr::tune!(KEEP_TOUCHED_SKETCHES) > 0.5
}

/// The signs [`SketchEdit::boards`] puts up: the dimensions' values, then the relations' glyphs;
/// and three more places after them, which the frame puts up: one ([`PENDING_GLYPH`]) for the
/// glyph of the relation the line being drawn will get (`sketch_draw`), and two for where a
/// dragged point is and how far it has gone ([`DRAG_COORDS`], [`DRAG_DELTA`]).
pub(crate) const SLOTS: usize = MAX_DIMS + MAX_GLYPHS + 3;
pub(crate) const PENDING_GLYPH: usize = MAX_DIMS + MAX_GLYPHS;
pub(crate) const DRAG_COORDS: usize = PENDING_GLYPH + 1;
pub(crate) const DRAG_DELTA: usize = PENDING_GLYPH + 2;

/// While a point or a curve of the sketch is dragged, where it is (its x and y in the sketch)
/// and under that how far it has gone lie on the sketch beside it (above a half), drawn over
/// everything as the relations' glyphs are: white words outlined dark, the second line tinted
/// ([`DRAG_DELTA_INK`]), their letters [`DRAG_READOUT_LETTERS`] tall (metres).
pub(crate) const DRAG_READOUT: f64 = 1.0;
pub(crate) const DRAG_READOUT_LETTERS: f64 = 0.006;
/// White, a little gold (sRGB): the user's own choice for the line that says how far.
pub(crate) const DRAG_DELTA_INK: [u8; 3] = [255, 236, 184];

/// How tall the drag readout's letters are (metres), or `None` while it is off ([`DRAG_READOUT`]).
pub(crate) fn drag_letters() -> Option<f64> {
    (solidcraft_vr::tune!(DRAG_READOUT) > 0.5).then(|| solidcraft_vr::tune!(DRAG_READOUT_LETTERS).clamp(0.002, 0.05))
}

/// The most vertices [`SketchEdit::vertices`] makes: the dimensions' lines, three curves (the one
/// the sphere is on and two picks), three dots, the centres (a square and a ring each), the
/// origin's three arrows (three lines each), a relation's glyphs' leaders and what the one the
/// sphere is on ties (its curves and points), where a body's edge or corner lands on the
/// sketch's plane, and the grab sphere's contact with the plane (a ring, a dot and a line), a
/// [`marks::line`] a piece.
pub(crate) const MARK_VERTICES: usize = (CONTACT_SEGMENTS
    + 2
    + MAX_DIMS * DIM_SEGMENTS
    + (3 + MAX_LIT) * CURVE_SEGMENTS
    + 3 * 2
    + MAX_CENTRES
    + MAX_RINGS * RING_SEGMENTS
    + 3 * 3
    + MAX_GLYPHS
    + MAX_TIES * (CURVE_SEGMENTS + 2)
    + MAX_PROJECTED * (CURVE_SEGMENTS + 2)
    + 4)
    * 12;

/// How tall a dimension's value stands in the room (metres) with the sketch near the head
/// ([`TEXT_NEAR`]) and the model at the size it had when the sketch opened; its picture is laid
/// out for it (`vr_sketch_edit::LINE_PX` pixels a line).
pub(crate) const TEXT_HEIGHT: f64 = 0.018;

/// Further from the head than this (metres) a dimension's value grows with the distance, so it
/// looks as big from anywhere further (to [`TEXT_FAR_MOST`] times); nearer it keeps its height,
/// and is never smaller. The distance is the head's to the nearest value standing.
pub(crate) const TEXT_NEAR: f64 = 0.6;
const TEXT_FAR_MOST: f64 = 6.0;

/// How much a dimension's value grows and shrinks with the model as the model is made bigger
/// and smaller from the size it had when the sketch opened (0 to 1): 0, it keeps its height in
/// the room, so beside a model made bigger it looks smaller; 1, it is as if written on the
/// model. Never more than [`TEXT_MOST`] times its height, nor less than [`TEXT_LEAST`] of it
/// (it stays easy to read).
pub(crate) const TEXT_FOLLOW: f64 = 0.5;
const TEXT_MOST: f64 = 2.5;
const TEXT_LEAST: f64 = 0.75;

/// The height the values stand at is kept until the one wanted is this far off it (a share):
/// the dimensions are laid out again only when it is. At 0.06 the values were seen to jump
/// from size to size as the head moved in and out (the owner, 2026-12-16); at half a percent a
/// step is not seen, and a head held still (which sways a millimetre or two) lays nothing out
/// again. At 0 they are laid out every frame.
pub(crate) const TEXT_STEP: f64 = 0.005;

/// The dimensions and the relations' glyphs are laid out for the size they have in the design's
/// units (their size in the room over the model's scale), and that layout is kept until the size
/// wanted is this far off the one it was made for (a share). So a model being made bigger or
/// smaller, or a head moving in and out, lays them out again at each such step and not on every
/// frame. The values and the glyphs are still drawn at their size in the room on every frame, so
/// nothing is seen to change size in steps; only where they stand and the room left for them is
/// up to this share off. At 0 they are laid out again whenever the size moves at all (as it was
/// before, for measuring).
pub(crate) const LAYOUT_STEP: f64 = 0.08;

/// The size a layout is made for ([`LAYOUT_STEP`]): the one it was `laid` for while the one
/// wanted `now` is within the step of it, else the one wanted.
fn layout_size(laid: f64, now: f64) -> f64 {
    let step = solidcraft_vr::tune!(LAYOUT_STEP).clamp(0.0, 0.5);
    if laid > 0.0 && (now / laid - 1.0).abs() <= step { laid } else { now }
}

/// How tall a dimension's value stands in the room (metres) with the model at `scale`, the
/// sketch opened with it at `opened` ([`TEXT_FOLLOW`]), the nearest value `far` metres from the
/// head ([`TEXT_NEAR`]).
fn text_height(scale: f64, opened: f64, far: Option<f64>) -> f64 {
    let grown = if scale.is_finite() && opened.is_finite() && scale > 0.0 && opened > 0.0 { scale / opened } else { 1.0 };
    let follow = solidcraft_vr::tune!(TEXT_FOLLOW);
    let follow = if follow.is_finite() { follow.clamp(0.0, 1.0) } else { 0.0 };
    let near = solidcraft_vr::tune!(TEXT_NEAR).clamp(0.1, 5.0);
    let away = far.filter(|far| far.is_finite()).map_or(1.0, |far| (far / near).clamp(1.0, TEXT_FAR_MOST));
    solidcraft_vr::tune!(TEXT_HEIGHT).clamp(0.004, 0.1) * grown.powf(follow).clamp(TEXT_LEAST, TEXT_MOST) * away
}

/// Whether the right trigger held still on a curve or a dimension opens the microphone for its
/// size (over 0.5), and after how long (seconds): a size said then is that dimension's value,
/// or makes the curve's dimension. A switch, since numbers said in a conversation would go in.
pub(crate) const QUICK_SPEAK: f64 = 1.0;
pub(crate) const SPEAK_AFTER: f64 = 0.4;

/// The microphone open for a size ([`QUICK_SPEAK`]) and nothing said yet, the pointer moved this
/// many times the distance that starts a drag ([`DRAG_START`], [`SCRUB_START`]) is a move by
/// hand after all: the microphone closes and the press drags, or changes the value, as ever.
/// (At 0.115 s, [`SPEAK_AFTER`] took nearly every press on a line or a dimension before the
/// hand had begun to move, and nothing could be dragged.)
const SPEAK_MOVED: f64 = 3.0;

/// With [`QUICK_SPEAK`] on: the laser or the sphere resting this long (seconds) on a dimension's
/// value, nothing pressed, opens the microphone too; the first size heard is its value, and the
/// microphone closes then, or once nothing was heard for [`SPEAK_QUIET`] seconds. It opens again
/// only once the pointer has left the value and come back.
pub(crate) const SPEAK_POINTED_AFTER: f64 = 0.05;
pub(crate) const SPEAK_QUIET: f64 = 2.5;

/// How far past its radius the grab sphere reaches a dimension's value (room metres).
const TEXT_REACH: f64 = 0.008;

/// A new dimension's text stands where the grab sphere's middle was at the pick that made it, but
/// at least this far (room metres) off what it measures, so its line never lies on the geometry.
const DIM_PLACE_LEAST: f64 = 0.012;

/// How far the hand moves (room metres), the grip held on a point or a curve, before that is a
/// drag of it: more than a hand's jolt as it squeezes, little enough that taking hold and moving
/// is one movement.
const DRAG_START: f64 = 0.008;

/// How far the hand moves (room metres), the grip held on a dimension's value, before the value
/// follows it.
const SCRUB_START: f64 = 0.01;

/// How much of a linear dimension's value the dry run grows it by to find which end of what it
/// measures moves, and which way (`vr_sketch_edit::value_axis`).
const SCRUB_PROBE: f64 = 0.01;

/// How far the hand moves up or down (room metres) for one step of a value at the normal level:
/// 1 mm of a length, or 1° of an angle, for each centimetre of hand, as a number field's.
const HAND_PER_STEP: f64 = 0.01;

/// A dragged point's target, while the hand is still, is asked again only past this (the design's
/// units): the solver is not asked to go nowhere every frame.
const STILL: f64 = 1e-4;

/// How far the right hand turns about the sketch's normal (degrees), dragging, before what it
/// drags turns with it: a plain move does not turn it by accident. Past it, the turn follows the
/// hand from there (no jump), and stays on for the rest of the drag.
const TWIST_START: f64 = 8.0;

/// How far past its radius the grab sphere reaches a dimension's lines (room metres): its
/// dimension line, arrows and extension lines, which move where it is drawn.
const DIM_LINE_REACH: f64 = 0.003;

/// With the right trigger held, a dragged point snaps onto a point within this many degrees of it
/// seen from the head, else onto a curve or an edge within the second; what it is snapped onto
/// holds it to the third times that (the drawing's reach, `sketch_draw::SNAP_POINT_DEGREES`).
const DRAG_SNAP_POINT_DEGREES: f64 = 0.84;

/// A drag of the sketch's geometry (the grip's or the laser's) snaps its point onto the sketch's
/// origin always, with no modifier, within this angle of it seen from the head (degrees); on at 1
/// (a live switch). Let go there, the point is tied to the origin (Coincident).
const ORIGIN_SNAP_DEGREES: f64 = 0.84;
const ORIGIN_SNAP: f64 = 1.0;
const DRAG_SNAP_CURVE_DEGREES: f64 = 0.56;
const DRAG_SNAP_HOLD: f64 = 1.5;

/// What the Select tool's laser is on is kept until the laser's point is this many times the
/// tool's reach from it (`crate::SELECT_REACH_METRES`, the circle drawn there,
/// `laser_tip::reach_ring`): at 1 it is let go where the circle leaves it, so what is lit is
/// always inside the circle. (The grab sphere keeps what it is on to `vr_point::HOLD` times its
/// radius, against a hand's shake; the laser's point on the plane shakes less.)
pub(crate) const SELECT_HOLD: f64 = 1.0;

/// A second tap on the same curve this soon (seconds) after the first is a double press: it
/// selects the whole closed shape the curve bounds (a square's four sides), else the chain of
/// curves joined to it end to end (`vr_sketch_edit::chain`), in place of the selection or added
/// to it. At 0 there is no double press: each tap selects or takes out as ever.
pub(crate) const DOUBLE_TAP_SECONDS: f64 = 0.5;

/// A drag that snaps onto other geometry and is on none lines its point up, level or plumb, with
/// the sketch's points that stay where they are (above a half), within the curves' reach of it;
/// a line from each shows it (`laser_tip::guides`). Letting go ties nothing for it.
pub(crate) const DRAG_ALIGN: f64 = 1.0;

/// The right hand's turn about the open sketch's normal while it drags, since it took hold: the
/// twist part of the hand's turn about that axis, so tilting the hand other ways turns nothing.
#[derive(Clone, Copy, Debug)]
struct Twist {
    /// The hand's right, up and back as it took hold (the model's directions).
    from: [[f64; 3]; 3],
    /// Its twist about the normal last frame (radians, within half a turn of where it took hold),
    /// and the twist counted on through whole turns (degrees, counter-clockwise in the sketch).
    last: f64,
    total: f64,
    /// Past [`TWIST_START`]: the edge it passed (±[`TWIST_START`]), the turn counted from there.
    edge: Option<f64>,
}

impl Twist {
    /// The hand taking hold, its right, up and back `axes` in the room, the model placed by `t`.
    fn new(axes: Option<[[f64; 3]; 3]>, t: &Transform) -> Option<Twist> {
        Some(Twist { from: axes?.map(|a| t.direction_to_model(a)), last: 0.0, total: 0.0, edge: None })
    }

    /// The hand now, its `axes` in the room, the model placed by `t` and the sketch's normal
    /// `normal` (the model's, of length 1): its twist since it took hold, counted on.
    fn update(&mut self, axes: Option<[[f64; 3]; 3]>, t: &Transform, normal: [f64; 3]) {
        let Some(now) = axes.map(|a| a.map(|v| t.direction_to_model(v))) else { return };
        let Some(raw) = twist(self.from, now, normal) else { return };
        let by = (raw - self.last + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        self.last = raw;
        self.total += by.to_degrees();
        if self.edge.is_none() && self.total.abs() > solidcraft_vr::tune!(TWIST_START) {
            self.edge = Some(solidcraft_vr::tune!(TWIST_START).copysign(self.total));
        }
    }

    /// Whether the hand has turned past [`TWIST_START`] in this drag.
    fn started(&self) -> bool {
        self.edge.is_some()
    }

    /// How far what it drags is to turn (degrees): nothing within [`TWIST_START`], then the
    /// twist past the edge it passed.
    fn turn(&self) -> f64 {
        self.edge.map_or(0.0, |edge| self.total - edge)
    }
}

/// The twist about `n` (of length 1) of the turn taking the frame `from` to `now` (each its three
/// axes, of length 1 and square to each other): the angle (radians, counter-clockwise about `n`,
/// within half a turn) of that turn's swing-twist part about `n`. `None` for frames that are not.
fn twist(from: [[f64; 3]; 3], now: [[f64; 3]; 3], n: [f64; 3]) -> Option<f64> {
    // The turn as a matrix, R = Σ now_k from_kᵀ, then as a quaternion.
    let r = |i: usize, j: usize| (0..3).map(|k| now[k][i] * from[k][j]).sum::<f64>();
    let trace = r(0, 0) + r(1, 1) + r(2, 2);
    let (w, v) = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        (0.25 * s, [(r(2, 1) - r(1, 2)) / s, (r(0, 2) - r(2, 0)) / s, (r(1, 0) - r(0, 1)) / s])
    } else if r(0, 0) > r(1, 1) && r(0, 0) > r(2, 2) {
        let s = (1.0 + r(0, 0) - r(1, 1) - r(2, 2)).sqrt() * 2.0;
        ((r(2, 1) - r(1, 2)) / s, [0.25 * s, (r(0, 1) + r(1, 0)) / s, (r(0, 2) + r(2, 0)) / s])
    } else if r(1, 1) > r(2, 2) {
        let s = (1.0 + r(1, 1) - r(0, 0) - r(2, 2)).sqrt() * 2.0;
        ((r(0, 2) - r(2, 0)) / s, [(r(0, 1) + r(1, 0)) / s, 0.25 * s, (r(1, 2) + r(2, 1)) / s])
    } else {
        let s = (1.0 + r(2, 2) - r(0, 0) - r(1, 1)).sqrt() * 2.0;
        ((r(1, 0) - r(0, 1)) / s, [(r(0, 2) + r(2, 0)) / s, (r(1, 2) + r(2, 1)) / s, 0.25 * s])
    };
    // The twist part: the quaternion's part along `n`.
    let along = v[0] * n[0] + v[1] * n[1] + v[2] * n[2];
    let angle = 2.0 * along.atan2(w);
    let angle = (angle + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    angle.is_finite().then_some(angle)
}

/// What a drag is snapped onto, to tell another target from the same one slid along: a point by
/// its id (or where it is), a curve by its id, a model edge as any edge.
fn snap_target(s: &solidcraft_ui_egui::vr_sketch_draw::Snap) -> (&'static str, String) {
    use solidcraft_ui_egui::vr_sketch_draw::SnapKind;
    let place = match s.kind {
        SnapKind::Curve => {
            s.id.as_deref()
                .and_then(|id| id.strip_prefix("on:"))
                .and_then(|rest| rest.rsplit_once(':'))
                .map(|(c, _)| c.to_string())
                .unwrap_or_default()
        }
        SnapKind::Edge => String::new(),
        _ => s.id.clone().unwrap_or_else(|| format!("{:?}", s.world)),
    };
    (s.kind.name(), place)
}

/// `angle` (degrees) written at the precision of `step` (degrees): "30°", "12.5°".
fn angle_text(angle: f64, step: f64) -> String {
    let decimals = if step.is_finite() && step > 0.0 && step < 1.0 { (-step.log10()).ceil().clamp(0.0, 6.0) as usize } else { 0 };
    format!("{angle:.decimals$}°")
}

/// How far (a share of its radius) the ball moves in the model, or its radius changes, before
/// what it is on is asked again.
const ASK_AGAIN: f64 = 0.02;

/// A write that took longer than this (seconds) makes the next wait the busy one
/// ([`WRITE_BUSY`]): the sketch and what follows it are slow to solve.
const SLOW_WRITE: f64 = 0.03;

/// The drawn lines: half their width (metres), the lit and picked ones' wider, and how far they
/// are lifted toward the head off the sketch, so a face under them does not hide them.
const LINE_HALF_WIDTH: f64 = 0.0005;
const LIT_HALF_WIDTH: f64 = 0.0013;
const LIFT: f64 = 0.002;

/// A point's dot: half its side for each metre between it and the head, within these (metres).
const DOT_PER_METRE: f64 = 0.008;
const DOT_HALF: std::ops::RangeInclusive<f64> = 0.003..=0.02;
/// The open sketch's colours in the headset (0xRRGGBB, sRGB): what is selected (its curves, by
/// the design view, and their points), and what the pointer or the sphere is on, drawn over the
/// sketch's own a little thicker. What is neither keeps the sketch's own colours (blue until it
/// is fully constrained). What was just selected shows the selection's colour and not the
/// hover's until the pointer or the sphere has left it (`SketchEdit::hushed`): it is seen to be
/// taken.
pub(crate) const SKETCH_SELECTED_COLOUR: f64 = 0xE6_1E_1E as f64;
pub(crate) const SKETCH_HOVER_COLOUR: f64 = 0xFF_A8_3C as f64;

/// At 1 every point of the open sketch is drawn (a square at each line's end and corner, as the
/// window paints them), not only the circles' and arcs' centres and the selected points.
pub(crate) const SKETCH_POINTS: f64 = 1.0;

/// A point's square beside its curve's colour: 0 lighter, 1 the same, 2 darker
/// ([`POINT_SHADES`]), by [`POINT_SHADE_BY`] of the way to white or black.
pub(crate) const SKETCH_POINT_SHADE: f64 = 0.0;
pub(crate) const POINT_SHADES: &[&str] = &["vr.context_shade_lighter", "vr.context_shade_same", "vr.context_shade_darker"];
const POINT_SHADE_BY: f32 = 0.35;

/// At 1 an open end of the sketch's profile curves (an end no other curve meets) has a ring
/// round it in the theme's warning colour, as the window draws one: its radius (room metres)
/// and the most rings drawn (those and the selected points').
pub(crate) const OPEN_ENDS: f64 = 1.0;
const OPEN_RING: f64 = 0.004;
const MAX_RINGS: usize = 96;

/// The colour the number `packed` is (0xRRGGBB, sRGB).
fn packed_colour(packed: f64) -> egui::Color32 {
    let packed = if packed.is_finite() { packed.clamp(0.0, f64::from(0x00FF_FFFFu32)) as u32 } else { 0 };
    egui::Color32::from_rgb((packed >> 16) as u8, (packed >> 8) as u8, packed as u8)
}

/// The colour the open sketch's selection is shown in ([`SKETCH_SELECTED_COLOUR`]).
pub(crate) fn selected_colour() -> egui::Color32 {
    packed_colour(solidcraft_vr::tune!(SKETCH_SELECTED_COLOUR))
}

/// A point's colour beside `colour`, its curve's (linear light): lighter, the same or darker
/// ([`SKETCH_POINT_SHADE`]).
fn point_shade(colour: [f32; 3]) -> [f32; 3] {
    let toward = match solidcraft_vr::tune!(SKETCH_POINT_SHADE).round() as i64 {
        0 => 1.0,
        2 => 0.0,
        _ => return colour,
    };
    colour.map(|c| c + (toward - c) * POINT_SHADE_BY)
}

/// How big a point's dot is drawn of that (the square on the point the sphere is on, on a pick,
/// on what a relation ties): at 1 it was found too big over a rectangle's corner (the user,
/// 2026-12-09).
pub(crate) const POINT_DOT_SCALE: f64 = 0.5;

/// What a frame gives the sketch editing ([`SketchEdit::step`]).
pub(crate) struct Step<'a> {
    /// The grab sphere: its middle in the room and its radius (metres), while tracked.
    pub ball: Option<([f64; 3], f64)>,
    /// With the Select tool in hand (`sketch_draw`), where the right ray meets the sketch's plane
    /// (the room) and how far round it it picks (metres): the trigger's pointer, as the sphere is
    /// the grip's ([`SketchEdit::take_right_trigger`]).
    pub ray: Option<([f64; 3], f64)>,
    pub transform: Option<&'a Transform>,
    pub hands: &'a [HandInput; 2],
    /// The right hand is free to touch the design: not on the belt or a window, not holding the
    /// tool arc or the section.
    pub free: bool,
    pub head: Option<[f64; 3]>,
    /// The frame's time (seconds).
    pub now: f64,
    /// How the sphere chooses, at its size, among several things in it.
    pub choice: edit::Choice,
    /// The snapping's centre, in powers of ten from the normal step (`scrub::Quantity::grid`).
    pub centre: i32,
    /// The right hand is busy elsewhere: its trigger draws a shape, it changes a window's number
    /// or pulls a handle on the model. The left trigger pressed then is that work's snap.
    pub busy: bool,
    /// The left hand's ray is on the belt, a window or Options: its trigger is their click.
    pub left_on_panel: bool,
    /// The body corner or edge under the ball, as the grab sphere's worker last answered
    /// ([`SketchEdit::model_question`]); never measured here.
    pub model: Option<crate::grab_sphere::SketchAnswer>,
    /// With the Select tool in hand, the right laser (where it starts and its way, the room): the
    /// relations' glyphs, drawn over everything, are picked on it first ([`glyph_on_ray`]).
    pub aim: Option<([f64; 3], [f64; 3])>,
    /// Where the right laser meets the sketch's plane (the room), whatever tool is in hand: the
    /// relations near it stand ([`GLYPHS_NEAR_ONLY`]).
    pub pointer: Option<[f64; 3]>,
    /// The Dimension tool's own key and whether it is held (control mode A: the left Y); none:
    /// the left trigger holds the tool, as in mode B.
    pub dimension_key: Option<bool>,
    /// Speech is on and there is a recogniser: a size can be said ([`QUICK_SPEAK`]).
    pub speech: bool,
    /// The open microphone has heard a voice since it opened.
    pub voiced: bool,
}

/// What the right grip's press became.
#[derive(Debug)]
enum Press {
    /// Pressed on `on` with the sphere's middle at `from` (the room), not moved past its start
    /// yet; `add`: the left grip was held, so what the press takes is added to the selection;
    /// `all`: everything the press takes together at the sphere's size (`on` among it), or nothing
    /// where it takes `on` alone.
    Waiting { on: On, from: Option<[f64; 3]>, add: bool, all: Vec<On> },
    /// A point or a curve (`on`) follows the hand: the left stick's level and the left trigger's
    /// snap (a point's target on the grid of `step`, the design's units, a curve moved by whole
    /// steps), and where the hand was last asked for; and, for what can turn, the hand's twist
    /// about the sketch's normal and the turn last asked for (degrees).
    Dragging { on: On, drag: edit::Drag, level: Level, snap: bool, step: f64, hand: [f64; 3], retry: bool, twist: Option<Twist>, turn: f64 },
    /// A dimension's value follows the hand along its dimension line (or its arc, or up and down).
    Scrubbing(Scrub),
    /// A dimension (`on`, its lines) moves where it is drawn with the hand; its value stays. The
    /// left stick's level and the left trigger's snap as a drag's, and where the hand was last.
    Placing { on: On, placing: edit::Placing, level: Level, hand: [f64; 3] },
    /// Nothing more until let go: the press picked for the Dimension tool, or deleted what it held
    /// (`on: None`), or was refused on what it still holds (`on`, which B deletes).
    Held { on: Option<On> },
}

/// A dimension's value changing with the hand.
#[derive(Debug)]
struct Scrub {
    /// The dimension's constraint.
    constraint: String,
    /// The one being placed (its value placed again at each write), or an existing one's
    /// parameter, written in one undo step from the history's length then.
    target: Target,
    drag: ValueDrag,
    /// Its number as typed when taken: its unit and decimal mark.
    literal: Literal,
    /// The value the design holds from this change, when it was written, and whether that write
    /// was slow.
    written: f64,
    wrote_at: f64,
    busy: bool,
    /// The way the value follows the hand (`vr_sketch_edit::value_axis`, the way the value as the
    /// drag counts it grows), none: up and down; and for one that flips, whether what it measures
    /// stands on the other side now than when the hand took hold (the value then counted below
    /// zero).
    axis: Option<edit::ValueAxis>,
    flipped: bool,
    /// The hand's travel along `axis` counted from `travel_from` with the hand at `hand_from` (the
    /// design's units), at the `reach` the drag was taken with; all fixed at the grab, through a
    /// flip too.
    travel_from: f64,
    hand_from: [f64; 3],
    reach: f64,
}

impl Scrub {
    /// The value as shown: its size, for one that flips (the other side is no other number).
    fn shown(&self) -> f64 {
        let value = self.drag.value();
        if self.axis.is_some_and(|a| a.flips) { value.abs() } else { value }
    }

    /// The hand's travel along the dimension for the hand `at` (the design's units), as the drag
    /// counts it: the reach it was taken with for each of the axis's own.
    fn travel(&self, at: [f64; 3]) -> Option<f64> {
        let axis = self.axis?;
        let along = (0..3).map(|k| (at[k] - self.hand_from[k]) * axis.axis[k]).sum::<f64>();
        Some(self.travel_from + along * self.reach / axis.per)
    }
}

#[derive(Debug)]
enum Target {
    Draft,
    Param { param: String, depth: usize },
}

/// Where the ball was (its middle and radius, the design's units), the design's uid and revision,
/// and the serial of the worker's answer in, when what the sphere is on was last asked.
type Asked = ([f64; 3], f64, u64, u64, Option<u64>);

/// What the drawn sketch was last made from ([`SketchEdit::step`]), so an unchanged sketch makes
/// nothing again: the dimensions and the centres from the design (its uid and revision), the
/// scale (`px`, in steps: [`LAYOUT_STEP`]), the dimension being placed, the ellipse axes'
/// preference and the selection; the glyphs from those, their size (in the same steps), whether
/// they are shown and the one the sphere is on; and the lit
/// paths from the design, what the sphere is on, what a press takes together, whether the
/// Dimension tool picks and its picks.
#[derive(Default)]
struct Made {
    design: Option<(u64, u64)>,
    px: f64,
    keep: Option<String>,
    half_axes: bool,
    selection: Vec<solidcraft_engine::Sel>,
    side: f64,
    glyphs_on: bool,
    touched_glyph: Option<String>,
    paths: Option<((u64, u64), Option<On>, Vec<On>, bool, Vec<On>)>,
}

/// What the sphere is on, among everything a press there takes together (`all`): itself, unless
/// one held a little past the sphere is not among it; then its first point, or curve, stands for it.
fn among(on: Option<On>, all: &[On]) -> Option<On> {
    if all.len() > 1 && !on.as_ref().is_some_and(|on| all.iter().any(|o| o.same(on))) {
        let first = |kind: fn(&On) -> bool| all.iter().find(|o| kind(o));
        return first(|o| matches!(o, On::Point { .. })).or_else(|| first(|o| matches!(o, On::Curve { .. }))).or(all.first()).cloned();
    }
    on
}

/// Editing and dimensioning the open sketch, between frames.
#[derive(Default)]
pub(crate) struct SketchEdit {
    /// The open sketch the hand edits, as the last frame found it.
    sketch: Option<u64>,
    /// What the grab sphere is on (or pressed on, while held).
    on: Option<On>,
    /// Where the ball was (its middle and radius, the design's units) in which design at which
    /// revision, and which answer of the grab sphere's worker was in, when what it is on was last
    /// asked.
    asked: Option<Asked>,
    /// What the sphere is on of the sketch alone (its own items and closed shapes, no body), and
    /// what a press there takes together: what a press takes while [`SketchEdit::on`] is a body's
    /// corner or edge from an answer for somewhere else than where the ball is (`fresh_model`
    /// false), as with the body search switched off.
    sketch_on: Option<On>,
    sketch_all: Vec<On>,
    fresh_model: bool,
    /// The right hand was free to touch the design last frame: the body under the ball is asked
    /// only then ([`SketchEdit::model_question`]).
    free: bool,
    /// What the drawn sketch was last made from.
    made: Made,
    /// The open sketch's dimensions this frame, and those nearest the head (at most
    /// [`MAX_DIMS`], in the sketch's order).
    dims: Vec<edit::Shown>,
    near: Vec<usize>,
    /// Where the model stands this frame.
    transform: Option<Transform>,
    /// The right grab sphere (its middle in the room and its radius, metres) while it is shown
    /// with a sketch open, for its contact with the sketch's plane.
    contact: Option<([f64; 3], f64)>,
    press: Option<Press>,
    /// The Dimension tool is armed from the tool arc: a latch, until B (or the left trigger held
    /// for it and let go).
    armed: bool,
    /// The left trigger is held for the Dimension tool: the right grip picks while it is.
    held: bool,
    /// The left trigger, pressed while the right hand was busy (or on a panel), is not the
    /// Dimension tool's until it is let go: the busy work's snap, or the panel's click.
    trigger_elsewhere: bool,
    /// What it has picked for the dimension it places next (at most two).
    picks: Vec<On>,
    /// The dimension it places now, standing on the sketch with its value.
    draft: Option<edit::Draft>,
    /// The paths to light (the design's units): the curve (or the body's edge) the sphere is on,
    /// and the picked ones.
    lit: Vec<[f64; 3]>,
    picked: Vec<Vec<[f64; 3]>>,
    /// What the pointer or the sphere is on was selected while it was on it: its hover's colour
    /// is not drawn (the selection's shows) until it is on something else or on nothing; what it
    /// was on last frame, and the selection then.
    hushed: bool,
    /// Nothing the pointer or the sphere is on is lit (the relations lie on the sketch,
    /// `relation_row`: the laser chooses among them).
    quiet: bool,
    /// Since when the press has waited (the frame's time), and whether it has waited still long
    /// enough on a curve or a dimension, by the trigger, for a size to be said ([`QUICK_SPEAK`]):
    /// from then on it moves nothing. And whether a voice was heard meanwhile (`Step::voiced`).
    waited: Option<f64>,
    speaking: bool,
    voiced: bool,
    /// The dimension's value the pointer rests on and since when ([`SPEAK_POINTED_AFTER`]);
    /// whether the microphone is open for it; and whether it was, or the value was pressed: no
    /// more until the pointer has left it.
    pointed: Option<(String, f64)>,
    pointed_listens: bool,
    pointed_spent: bool,
    /// The model's scale when the sketch opened, and how tall a dimension's value stands now
    /// (room metres, [`text_height`]).
    text_from: Option<f64>,
    text_tall: f64,
    hush_on: Option<(&'static str, String)>,
    hush_selection: Vec<solidcraft_engine::Sel>,
    /// Where the selected body edges and corners land on the sketch's plane (the design's units:
    /// runs of points, a point alone for a corner), and the selection and the design (its uid and
    /// revision) they were asked for.
    projection: Vec<Vec<[f64; 3]>>,
    projected_for: Option<(Vec<solidcraft_engine::Sel>, u64, u64)>,
    /// The open sketch's circles' and arcs' centres, and its origin with its X and Y directions
    /// (the design's units), to draw.
    centres: Vec<edit::Centre>,
    origin: Option<([f64; 3], [f64; 3], [f64; 3])>,
    /// The open sketch's relations' glyphs this frame, those standing (the nearest the head, at
    /// most [`MAX_GLYPHS`], in the sketch's order), and what the one the sphere is on ties (the
    /// design's units: its curves' paths and its points).
    glyphs: Vec<edit::ShownGlyph>,
    near_glyphs: Vec<usize>,
    /// Each standing glyph's place among the glyphs' signs (its place among the nearest before
    /// any were left out, so a glyph keeps its sign while others come and go), and with
    /// [`GLYPHS_NEAR_ONLY`] the relations that tie something selected or what the hand is on
    /// (`vr_sketch_edit::glyphs_tying`) and what they were asked for.
    glyph_slots: Vec<usize>,
    tying: Vec<String>,
    tying_for: Option<(Option<(u64, u64)>, Option<On>)>,
    ties: (Vec<Vec<[f64; 3]>>, Vec<[f64; 3]>),
    /// The left trigger as a button (held from idle, the Dimension tool; held while a drag or a
    /// value's change is live, it snaps), and whether the left Select is this module's (read let
    /// go by everything else).
    snap: Button,
    /// The key that holds the Dimension tool: its own (`Step::dimension_key`, `own_key`), else
    /// the left trigger.
    key: Button,
    own_key: bool,
    own_left: bool,
    /// The right trigger as a button (held while the grip drags, the drag snaps onto other
    /// geometry), whether the right Select is this module's (read let go by everything else), and
    /// the model's points and edges the drag snaps to (`vr_sketch_draw::ModelSnaps`).
    geometry: Button,
    own_right: bool,
    /// A drag snaps onto nothing of the sketch or the model, as the frame last said
    /// ([`SketchEdit::free_of_geometry`]).
    no_geometry: bool,
    /// The left trigger held snaps nothing to the grid's steps, as the frame last said
    /// ([`SketchEdit::free_of_grid`]).
    no_grid: bool,
    model_snaps: solidcraft_ui_egui::vr_sketch_draw::ModelSnaps,
    /// How the sphere chose when what it is on was last asked, and the snapping's centre this
    /// frame.
    choice: Option<edit::Choice>,
    centre: i32,
    /// Everything of the sketch a press takes together at the sphere's size
    /// (`vr_sketch_edit::within`); empty at the smallest, or on a value or a glyph. And what of it
    /// is lit (a curve's path, a point alone, a closed shape's loops), when it is more than one
    /// thing.
    all: Vec<On>,
    together: Vec<Vec<[f64; 3]>>,
    /// What the right hand feels and its sign says, this frame.
    pulse: Option<Pulse>,
    said: Option<String>,
    /// The readout inside the right controller, and when it was last written (seconds).
    readout: Option<String>,
    readout_at: f64,
    /// What the last press did, for `vr.state`.
    last: Option<&'static str>,
    /// What [`SketchEdit::on`] is was found by the Select tool's ray, not the sphere (nothing of
    /// the sketch under the sphere): the trigger presses on it, the grip does not. Where the ray
    /// was (the design's units) when last asked.
    on_by_ray: bool,
    ray_asked: Option<([f64; 3], f64)>,
    /// The relation's glyph the Select tool's laser passes through this frame ([`glyph_on_ray`]):
    /// its id, and how far along the laser its middle is (metres); and the one it was when what
    /// the ray is on was last asked.
    ray_glyph: Option<(String, f64)>,
    ray_glyph_asked: Option<String>,
    /// The press going on is the right trigger's (the Select tool), not the grip's.
    by_trigger: bool,
    /// The frame's time, as last stepped.
    clock: f64,
    /// The curve last tapped alone, and when (the frame's time): tapped again within
    /// [`DOUBLE_TAP_SECONDS`], its whole shape or chain is taken.
    tapped: Option<(String, f64)>,
}

/// A value's quantity as the hand's maths takes it.
fn quantity(unit: Unit) -> Quantity {
    match unit {
        Unit::Length { mm } => Quantity::Length { mm },
        Unit::Angle { degrees } => Quantity::Angle { degrees },
    }
}

fn tr(id: &str) -> String {
    solidcraft_ui_text::tr(id).to_string()
}

impl SketchEdit {
    /// While `on`, what the pointer or the sphere is on is not lit (the relations lie on the
    /// sketch and the laser chooses among them, `relation_row`).
    pub(crate) fn quiet(&mut self, on: bool) {
        self.quiet = on;
    }

    /// The open sketch's origin and its X and Y directions (the design's units), as last seen.
    pub(crate) fn plane(&self) -> Option<([f64; 3], [f64; 3], [f64; 3])> {
        self.origin
    }

    /// Arm the Dimension tool and keep it armed (a latch, where the left trigger is a button held):
    /// each right grip press on a point or a curve then picks it, until B disarms it (or the left
    /// trigger is held for it and let go). For the tool arc's Sketch context to start the headset's Dimension tool
    /// (in place of the window's), which cannot be held. Whether it is armed: not without an open
    /// sketch.
    pub(crate) fn arm_dimension(&mut self, app: &SolveApp) -> bool {
        if edit::open(app).is_none() {
            return false;
        }
        if !self.armed {
            self.armed = true;
            self.picks.clear();
            self.said = Some(tr("vr.sketch_dimension_on"));
            self.pulse = Some(Pulse::TICK);
        }
        true
    }

    /// Whether the left trigger holds the Dimension tool now: the right laser's trigger picks for
    /// it too (whatever tool is in hand), and the tool ring shows it.
    pub(crate) fn dimension_hold(&self) -> bool {
        self.held
    }

    /// Whether the right grip picks for a dimension now: the left trigger holds it, or it is armed
    /// from the tool arc.
    fn picking(&self) -> bool {
        self.held || self.armed
    }

    /// Whether the left trigger snaps what the right grip moves now: held, and not for the
    /// Dimension tool (but a drag or a value's change takes the held trigger over as its snap).
    fn snapping(&self) -> bool {
        self.snap.down && !self.no_grid && (self.own_key || !self.held || self.takes_held_trigger())
    }

    /// Whether the right hand's own drag or value's change takes the left trigger held for the
    /// Dimension tool as its snap, from its first frame: a drag with no dimension being placed, or
    /// a value's change (the dimension being placed's own too: it stays placed, and the hold picks
    /// nothing more).
    fn takes_held_trigger(&self) -> bool {
        match &self.press {
            Some(Press::Dragging { .. }) => self.draft.is_none(),
            Some(Press::Scrubbing(scrub)) => self.draft.is_none() || matches!(scrub.target, Target::Draft),
            _ => false,
        }
    }

    /// Whether a drag or a value's change follows the hand now (not a dimension being placed):
    /// what the unit snap is for (`control_mode::SketchKeys`).
    pub(crate) fn snaps(&self) -> bool {
        matches!(self.press, Some(Press::Dragging { .. } | Press::Scrubbing(_)))
    }

    /// A drag snaps onto nothing of the sketch or the model while `on`, its origin neither
    /// (control mode B's left trigger held, `control_mode::SketchKeys`).
    pub(crate) fn free_of_geometry(&mut self, on: bool) {
        self.no_geometry = on;
    }

    /// The left trigger held snaps nothing to the grid's steps while `on` (control mode A: it is
    /// not pulled far enough for the grid, `SNAP_GRID_PULL`).
    pub(crate) fn free_of_grid(&mut self, on: bool) {
        self.no_grid = on;
    }

    /// Whether a drag or a value's change follows the hand now: the left trigger is then the snap
    /// and the left stick the level.
    pub(crate) fn live(&self) -> bool {
        matches!(self.press, Some(Press::Dragging { .. } | Press::Scrubbing(_) | Press::Placing { .. }))
    }

    /// The hand whose stick picks the level, while a drag or a value's change is live.
    pub(crate) fn modifier(&self) -> Option<usize> {
        self.live().then_some(OTHER)
    }

    /// The dimension the sphere or the Select tool's laser is on (its value or its lines), by
    /// its constraint's id: a size said then is its value (`spoken_sizes`).
    pub(crate) fn dimension_on(&self) -> Option<&str> {
        match self.on.as_ref()? {
            On::Dimension { id, .. } | On::DimensionLine { id, .. } => Some(id.as_str()),
            _ => None,
        }
    }

    /// Whether the microphone is open because the pointer rests on a dimension's value, and
    /// after how long with nothing heard it closes (seconds, [`SPEAK_QUIET`]).
    pub(crate) fn pointed_speak(&self) -> bool {
        self.pointed_listens
    }

    pub(crate) fn speak_quiet() -> f64 {
        solidcraft_vr::tune!(SPEAK_QUIET).max(0.2)
    }

    /// The microphone opened by the pointer on a value has done its work (a size was heard, or
    /// nothing for long enough): it closes, and opens again only once the pointer has left the
    /// value and come back.
    pub(crate) fn pointed_done(&mut self) {
        if self.pointed_listens {
            (self.pointed_listens, self.pointed_spent) = (false, true);
        }
    }

    /// Whether a size is said with the trigger held on a curve or a dimension ([`QUICK_SPEAK`]).
    pub(crate) fn quick_speak() -> bool {
        solidcraft_vr::tune!(QUICK_SPEAK) > 0.5
    }

    /// While the right trigger, held still on a dimension or a curve, has the microphone open
    /// for its size ([`QUICK_SPEAK`]): that dimension's id, or that curve's.
    pub(crate) fn speaks(&self) -> Option<(Option<&str>, Option<&str>)> {
        // Or the pointer rests on a dimension's value ([`SPEAK_POINTED_AFTER`]).
        if self.pointed_listens
            && let Some((id, _)) = &self.pointed
        {
            return Some((Some(id.as_str()), None));
        }
        if !self.speaking {
            return None;
        }
        match &self.press {
            Some(Press::Waiting { on: On::Dimension { id, .. } | On::DimensionLine { id, .. }, .. }) => Some((Some(id.as_str()), None)),
            Some(Press::Waiting { on: On::Curve { id, .. }, .. }) => Some((None, Some(id.as_str()))),
            _ => None,
        }
    }

    /// The curve the sphere or the Select tool's laser is on, by its id: a size said then is its
    /// dimension's value (`spoken_sizes`).
    pub(crate) fn curve_on(&self) -> Option<&str> {
        match self.on.as_ref()? {
            On::Curve { id, .. } => Some(id.as_str()),
            _ => None,
        }
    }

    /// Whether the grab sphere is on something of the open sketch, or the right grip holds what it
    /// pressed: the sphere is red, and the right grip is no other gesture's.
    pub(crate) fn touching(&self) -> bool {
        (self.on.is_some() && !self.on_by_ray) || (self.press.is_some() && !self.by_trigger)
    }

    /// How far along the right laser (metres) it ends on a relation's glyph: while the Select
    /// tool's laser is on one, or its trigger holds the one it pressed. The glyphs are drawn over
    /// everything, so it ends there whatever lies in front or behind.
    pub(crate) fn ray_stop(&self) -> Option<f64> {
        let (id, along) = self.ray_glyph.as_ref()?;
        let on_it = if self.press.is_some() {
            self.by_trigger && matches!(self.held_on(), Some(On::Glyph { id: held, .. }) if held == *id)
        } else {
            self.on_by_ray && matches!(&self.on, Some(On::Glyph { id: on, .. }) if on == id)
        };
        on_it.then_some(*along)
    }

    /// The left hand's Select this frame, as read: while a drag or a value's change is live its
    /// trigger is the snap, so its Select is read let go by everything else (it selects nothing),
    /// and stays so until it is let go. Already while the sphere is on something of the sketch or
    /// the right grip holds it: a left trigger squeezed ready for the snap, before the hand has
    /// moved, must not click the sketch with the left ray (and drop what is selected). And in an
    /// open sketch (`open`) always, but for a press that goes down with the left ray on the belt, a
    /// window or Options (`on_panel`), theirs until let go: the left trigger is the Dimension
    /// tool's or the snap there, and the left ray points at nothing in the design.
    pub(crate) fn take_left_select(&mut self, select: &mut Button, open: bool, on_panel: bool) {
        let ours = self.on.is_some() || self.press.is_some() || self.held;
        self.own_left = if select.pressed || !select.down { ours || (open && !on_panel) } else { ours || self.own_left };
        if self.own_left {
            *select = Button::default();
        }
    }

    /// The right hand's Select this frame, as read: while the right grip holds something of the
    /// sketch its trigger snaps the drag onto other geometry and does nothing else (no drawing, no
    /// ray pick), until it is let go.
    pub(crate) fn take_right_select(&mut self, select: &mut Button) {
        self.own_right = self.press.is_some() || (self.own_right && select.down);
        if self.own_right {
            *select = Button::default();
        }
    }

    /// What a press takes now, and what it takes together with it (nothing where it takes that
    /// alone): what the sphere is on; but a body's corner or edge only from the worker's answer for
    /// where the ball is, else what the sketch gives there, as with the body search switched off
    /// (nothing waits for the worker).
    fn pressed(&self) -> Option<(On, Vec<On>)> {
        let (on, all) = match &self.on {
            Some(On::Model { .. }) if !self.fresh_model => (self.sketch_on.as_ref()?, &self.sketch_all),
            on => (on.as_ref()?, &self.all),
        };
        Some((on.clone(), if all.len() > 1 { all.clone() } else { Vec::new() }))
    }

    /// The question for the grab sphere's worker this frame ([`crate::grab_sphere::Input::sketch`]):
    /// which body corner or edge the ball is on, what it was on given. Asked while a sketch is open,
    /// the right hand free, nothing pressed, and the body search on ([`SKETCH_MODEL_TOUCH`]).
    pub(crate) fn model_question(&self, app: &SolveApp) -> Option<crate::grab_sphere::SketchAsk> {
        let asks = self.free && self.press.is_none() && solidcraft_vr::tune!(SKETCH_MODEL_TOUCH) > 0.5 && edit::open(app).is_some();
        asks.then(|| crate::grab_sphere::SketchAsk { held: self.on.as_ref().and_then(On::touched_model) })
    }

    /// The right hand's Grab this frame, as read, with the sphere's middle at `ball` (the room, as
    /// last known) and the right hand `free`; `add`: the left grip is held. Pressed with the sphere
    /// on something of the open sketch ([`SketchEdit::pressed`]), it is this module's until let
    /// go: while the Dimension tool picks (the left trigger held for it, or armed), a point or a
    /// curve is picked for it; otherwise the press takes what the sphere would take at its size,
    /// and waits to see whether the hand moves ([`SketchEdit::step`]). Let go: a press that stayed
    /// one (a tap) selects, or takes out of the selection what is all selected already
    /// ([`SketchEdit::release`]); a drag ends, having selected what it took; a value is written
    /// once more. Pressed on nothing, it is left as read: the model's grab.
    pub(crate) fn take_right_grip(&mut self, app: &mut SolveApp, grab: &mut Button, ball: Option<[f64; 3]>, add: bool, free: bool) {
        if self.press.is_some() && !self.by_trigger && !grab.down {
            self.release(app, add);
        }
        if grab.pressed && !self.on_by_ray {
            self.begin_press(app, ball, add, free, false);
        }
        if self.press.is_some() && !self.by_trigger {
            *grab = Button::default();
        }
    }

    /// The right hand's Select (its trigger) this frame, as read, with the Select tool in hand
    /// (`tool`) and the ray on the sketch's plane at `ray` (the room): the grip's press, taken by
    /// the trigger on what the ray is on ([`SketchEdit::take_right_grip`], the same press: a tap
    /// selects or takes out, the left grip adds, the left trigger's hold picks for a dimension, a
    /// drag moves, places or changes a value). A closed shape the ray is over is pressed as well (a
    /// tap takes the whole drawn shape, [`whole_shapes`]) and stays watched for its pull into
    /// Extrude (`sketch_draw`); a press on nothing is left to the trigger's click. Whether the
    /// trigger is this module's now, a closed shape's press aside (read let go by everything else).
    pub(crate) fn take_right_trigger(&mut self, app: &mut SolveApp, select: &mut Button, ray: Option<[f64; 3]>, add: bool, free: bool, tool: bool) -> bool {
        if self.press.is_some() && self.by_trigger && !select.down {
            self.release(app, add);
        }
        if select.pressed && tool && self.on_by_ray && self.on.is_some() {
            self.begin_press(app, ray, add, free, true);
        }
        let ours = self.press.is_some() && self.by_trigger;
        if ours {
            *select = Button::default();
        }
        // A closed shape pressed is still watched for a pull into Extrude (`sketch_draw`).
        ours && !matches!(&self.press, Some(Press::Waiting { on: On::Profile { .. }, .. }))
    }

    /// Where the drag is snapped onto other geometry this frame (the design's units), and whether
    /// onto a point (an end, a corner, a middle, a centre) or a place on a curve or an edge: marked
    /// by a small white square or dot (`laser_tip::snap`).
    pub(crate) fn snap_at(&self) -> Option<([f64; 3], bool)> {
        match &self.press {
            Some(Press::Dragging { drag, .. }) => drag.snapped().map(|snap| (snap.world, snap.kind.is_point())),
            _ => None,
        }
    }

    /// While a point or a curve is dragged: where it is in the design, and its two lines of
    /// words: its x and y in the sketch, and how far each has gone since the drag began
    /// (`vr_sketch_edit::Drag::readout`), in the design's unit.
    pub(crate) fn drag_readout(&self, app: &SolveApp) -> Option<([f64; 3], String, String)> {
        let Some(Press::Dragging { drag, .. }) = &self.press else { return None };
        let (at, by, world) = drag.readout(app)?;
        // (No "-0": nothing added to a negative nothing is nothing.)
        let length = |v: f64| edit::shown_length(app, v + 0.0);
        let coords = solidcraft_ui_text::format("vr.sketch_drag_at", &[("x", &length(at[0])), ("y", &length(at[1]))]);
        let delta = solidcraft_ui_text::format("vr.sketch_drag_by", &[("x", &length(by[0])), ("y", &length(by[1]))]);
        Some((world, coords, delta))
    }

    /// What the drag's point is lined up with this frame, as lines to draw (the design's units):
    /// from each point it lines up with to where it goes ([`DRAG_ALIGN`]).
    pub(crate) fn guides(&self, app: &SolveApp) -> Vec<([f64; 3], [f64; 3])> {
        match &self.press {
            Some(Press::Dragging { drag, .. }) => drag.guides(app),
            _ => Vec::new(),
        }
    }

    /// Whether the right grip or trigger holds something whose result its release takes (a press
    /// waiting to be a tap or a drag, a drag, a value's change, the dimension being placed): the
    /// right A then takes it at once ([`SketchEdit::commit`]).
    pub(crate) fn commits(&self) -> bool {
        matches!(self.press, Some(Press::Waiting { .. } | Press::Dragging { .. } | Press::Scrubbing(_) | Press::Placing { .. }))
    }

    /// The right A while the grip or trigger holds something ([`SketchEdit::commits`]): what the
    /// release would do is done now, from this frame's pointer, and the press then holds nothing
    /// until let go (its release does nothing more). `add`: the left grip is held.
    pub(crate) fn commit(&mut self, app: &mut SolveApp, add: bool) {
        if !self.commits() {
            return;
        }
        self.release(app, add);
        self.press = Some(Press::Held { on: None });
    }

    /// A press of the grip, or of the trigger (`by_trigger`), on what is under its pointer (at
    /// `ball`, the room): a pick for the Dimension tool while it picks, else waiting to see whether
    /// the hand moves.
    fn begin_press(&mut self, app: &mut SolveApp, ball: Option<[f64; 3]>, add: bool, free: bool, by_trigger: bool) {
        if self.press.is_some() || !free || edit::open(app).is_none() {
            return;
        }
        let Some((on, all)) = self.pressed() else { return };
        self.by_trigger = by_trigger;
        if self.picking() && matches!(on, On::Point { .. } | On::Curve { .. } | On::Model { .. }) {
            let at = ball.zip(self.transform).map(|(b, t)| t.to_model(b));
            self.pick(app, on, at);
            self.press = Some(Press::Held { on: None });
        } else {
            self.press = Some(Press::Waiting { on, from: ball, add, all });
        }
    }

    /// The right grip let go: what its press does then. A tap (let go before the hand moved
    /// [`DRAG_START`], or [`SCRUB_START`] on a value) on what is all selected already takes it out
    /// of the selection, the rest staying (so a second tap undoes the first); else it selects what
    /// the press takes, in place of the selection or added to it (`add`, the left grip). A tick
    /// either way.
    fn release(&mut self, app: &mut SolveApp, add: bool) {
        match self.press.take() {
            // A size was said while it was held ([`QUICK_SPEAK`]): that was the press's work.
            Some(Press::Waiting { .. }) if self.speaking && self.voiced => self.last = Some("said"),
            Some(Press::Waiting { on, add: was, all, from }) => {
                let added = was || add;
                // A curve tapped alone a second time, soon after the first: its whole closed
                // shape, or its chain ([`DOUBLE_TAP_SECONDS`]).
                let within = solidcraft_vr::tune!(DOUBLE_TAP_SECONDS);
                let alone = match &on {
                    On::Curve { id, .. } if all.len() <= 1 => Some(id.clone()),
                    _ => None,
                };
                let again = alone.as_ref().zip(self.tapped.as_ref()).is_some_and(|(id, (last, at))| id == last && self.clock - at <= within);
                self.tapped = alone.clone().filter(|_| !again).map(|id| (id, self.clock));
                if again && let Some(id) = &alone {
                    let near = from.zip(self.transform).map(|(ball, t)| t.to_model(ball));
                    let chain = edit::chain(app, id, near);
                    if chain.len() > 1 {
                        edit::select_together(app, &chain, added);
                        self.last = Some("chain_selected");
                        self.pulse = Some(Pulse::TICK);
                        return;
                    }
                }
                let taken = whole_shapes(app, if all.len() > 1 { all } else { vec![on] });
                if taken.iter().all(|o| edit::selected(app, o)) {
                    edit::deselect(app, &taken);
                    self.last = Some("deselected");
                } else {
                    if let [one] = taken.as_slice() {
                        edit::select(app, one, added);
                    } else {
                        edit::select_together(app, &taken, added);
                    }
                    self.last = Some(if added { "added" } else { "selected" });
                }
                self.pulse = Some(Pulse::TICK);
            }
            Some(Press::Dragging { drag, .. }) => {
                // Let go snapped onto other geometry: tied to it, or why not (the move stays).
                let tied = drag.snapped().is_some();
                if let Some(why) = edit::drag_end(app, drag) {
                    self.said = Some(why);
                    self.pulse = Some(REFUSED);
                }
                self.last = Some(if tied { "dragged_snapped" } else { "dragged" });
            }
            Some(Press::Scrubbing(mut scrub)) => {
                let value = scrub.drag.value();
                if value != scrub.written {
                    self.write(app, &mut scrub, value, f64::INFINITY);
                }
                self.last = Some("changed");
                self.readout = None;
            }
            // Moved where it is drawn: the move is already in, one undo step.
            Some(Press::Placing { .. }) => self.last = Some("placed"),
            Some(Press::Held { .. }) | None => {}
        }
    }

    /// What the right grip holds now, for B to delete: what it pressed on (a point, a curve, a
    /// dimension's value or a relation's glyph), dragged or changing or not. None while it holds
    /// nothing, or only a pick for the Dimension tool.
    fn held_on(&self) -> Option<On> {
        match &self.press {
            Some(Press::Waiting { on, .. } | Press::Dragging { on, .. } | Press::Placing { on, .. }) => Some(on.clone()),
            Some(Press::Scrubbing(scrub)) => {
                let at = self.dims.iter().find(|d| d.id == scrub.constraint).map_or([0.0; 3], |d| d.at);
                Some(On::Dimension { id: scrub.constraint.clone(), at })
            }
            Some(Press::Held { on }) => on.clone(),
            None => None,
        }
    }

    /// Right B pressed while the right grip holds `on`: it is deleted as the window deletes it
    /// (`vr_sketch_edit::delete`: the whole selection when `on` is in it). What the grip did ends
    /// first, where it is: a drag ends as the mouse's does (`sketch.drag_end`, its own undo step,
    /// so the delete is the next), a value keeps what was written. The dimension being placed is
    /// taken back instead (the design as it was before it); anything else deleted keeps that one as
    /// it stands first. The grip is held with nothing until let go. What to say.
    fn delete_held(&mut self, app: &mut SolveApp, on: On) -> String {
        // What the press takes is selected first, as a press let go selects it (in place of the
        // selection, or added to it with the left grip held), so all of it goes.
        if let Some(Press::Waiting { on: pressed, add, all, .. }) = &self.press {
            let taken = whole_shapes(app, if all.len() > 1 { all.clone() } else { vec![pressed.clone()] });
            if taken.len() > 1 {
                // Held on what is all selected already: the rest of the selection goes with it.
                let joins = *add || taken.iter().all(|o| edit::selected(app, o));
                edit::select_together(app, &taken, joins);
            } else if *add {
                edit::select(app, pressed, true);
            }
        }
        self.drop_press(app);
        let placing =
            matches!(&on, On::Dimension { id, .. } | On::DimensionLine { id, .. } if self.draft.as_ref().is_some_and(|d| d.constraint == *id));
        if placing {
            self.give_up(app);
            self.last = Some("cancelled");
            return tr("vr.sketch_dimension_cancelled");
        }
        self.keep(app);
        match edit::delete(app, &on) {
            Ok(_) => {
                self.last = Some("deleted");
                tr("vr.sketch_deleted")
            }
            Err(why) => {
                self.pulse = Some(REFUSED);
                self.last = Some("refused");
                why
            }
        }
    }

    /// What the press does ends where it is, and it holds nothing until let go: a drag ends as
    /// the mouse's does (`sketch.drag_end`, its own undo step, tying nothing), a value keeps what
    /// was written.
    fn drop_press(&mut self, app: &mut SolveApp) {
        match self.press.take() {
            Some(Press::Dragging { drag, .. }) => {
                edit::drag_end(app, drag.unsnapped());
            }
            Some(Press::Scrubbing(mut scrub)) if matches!(scrub.target, Target::Param { .. }) => {
                let value = scrub.drag.value();
                if value != scrub.written {
                    self.write(app, &mut scrub, value, f64::INFINITY);
                }
            }
            _ => {}
        }
        self.press = Some(Press::Held { on: None });
        self.readout = None;
        self.on = None;
        self.asked = None;
    }

    /// The right B held with something selected: what is selected of the sketch is deleted as the
    /// window deletes it (`vr_sketch_edit::delete_selection`, one undo step), whatever the pointer
    /// is on and whether or not the grip holds something (what it did ends first, where it is,
    /// [`SketchEdit::drop_press`]). The dimension being placed is kept as it stands first. What to
    /// say, or why nothing went.
    pub(crate) fn delete_selection(&mut self, app: &mut SolveApp) -> Result<String, String> {
        if self.press.is_some() {
            self.drop_press(app);
        }
        self.on = None;
        self.asked = None;
        self.ray_asked = None;
        self.keep(app);
        match edit::delete_selection(app) {
            Ok(_) => {
                self.last = Some("deleted");
                Ok(tr("vr.sketch_deleted"))
            }
            Err(why) => {
                self.last = Some("refused");
                Err(why)
            }
        }
    }

    /// Whether Back has something of the Dimension tool's to take back first: a dimension being
    /// placed, picks made for one, or the tool armed from the tool arc.
    pub(crate) fn placing(&self) -> bool {
        self.draft.is_some() || !self.picks.is_empty() || self.armed
    }

    /// `on` picked for the Dimension tool, as a click of the window's tool picks: a point waits
    /// for a second pick; a curve, or a second pick, places the dimension they make (the one shown
    /// before is taken back first); a pick that makes none says why and leaves the one shown. A
    /// third pick starts again from it. The first pick of a new hold of the left trigger, with a
    /// dimension still standing from the last one, keeps that one as it stands first. The
    /// dimension placed stands where the sphere's middle was at the pick that made it (`at`, the
    /// design's units; `vr_sketch_edit::place_draft`), [`DIM_PLACE_LEAST`] off what it measures at
    /// least.
    fn pick(&mut self, app: &mut SolveApp, on: On, at: Option<[f64; 3]>) {
        if self.picks.iter().any(|p| p.same(&on)) {
            self.pulse = Some(crate::confirm::NOTHING);
            return;
        }
        if self.picks.is_empty() {
            self.keep(app);
        }
        if self.picks.len() >= 2 {
            if let Some(draft) = self.draft.take() {
                edit::cancel_draft(app, draft);
            }
            self.picks.clear();
        }
        let mut picks = self.picks.clone();
        // A body's edge is a length of its own, as a curve is; its corner waits as a point does
        // (the window's Dimension tool, #7912).
        let curve = matches!(on, On::Curve { .. } | On::Model { corner: false, .. });
        picks.push(on);
        self.last = Some("picked");
        if !(curve || picks.len() == 2) {
            self.picks = picks;
            self.pulse = Some(Pulse::TICK);
            return;
        }
        let shown = self.draft.take();
        if let Some(draft) = shown.as_ref() {
            edit::cancel_draft(app, draft.clone());
        }
        let entities = picks.iter().filter_map(|p| edit::entity(app, p)).collect();
        match edit::begin_draft(app, entities) {
            Ok(mut draft) => {
                if let (Some(at), Some(t)) = (at.or_else(|| picks.last().map(On::at)), self.transform) {
                    edit::place_draft(app, &mut draft, at, solidcraft_vr::tune!(DIM_PLACE_LEAST) / t.scale);
                }
                self.draft = Some(draft);
                self.picks = picks;
                self.pulse = Some(Pulse::TICK);
            }
            Err(why) => {
                // The one shown before stands again.
                if shown.is_some() {
                    let entities = self.picks.iter().filter_map(|p| edit::entity(app, p)).collect();
                    self.draft = edit::begin_draft(app, entities).ok();
                }
                self.said = Some(why);
                self.pulse = Some(REFUSED);
                self.last = Some("refused");
            }
        }
    }

    /// The dimension being placed and the picks are given up: the design goes back to before it.
    fn give_up(&mut self, app: &mut SolveApp) {
        if let Some(draft) = self.draft.take() {
            edit::cancel_draft(app, draft);
        }
        self.picks.clear();
    }

    /// The dimension being placed is kept as it stands.
    fn keep(&mut self, app: &mut SolveApp) {
        if let Some(draft) = self.draft.take() {
            edit::accept_draft(app, draft);
        }
        self.picks.clear();
    }

    /// Right B pressed (Back), before Back's own. With nothing selected: while the right grip
    /// holds something of the sketch (dragged, changing or not), that is deleted
    /// ([`SketchEdit::delete_held`]); while it holds a pick, or nothing, the dimension being placed
    /// (or the picks made) is taken back; else a Dimension tool armed from the tool arc is
    /// disarmed; else a dimension's value the pointer rests on is deleted, whatever is selected;
    /// else what the laser is on is deleted. With something selected B deletes nothing else:
    /// after the dimension being placed and the armed tool it is Back's (`None`: the selection is
    /// cleared), whatever the pointer is on and whether or not the grip holds something (what the
    /// grip did ends where it is); B held deletes the selection instead
    /// ([`SketchEdit::delete_selection`], the frame's to ask). Else it is Back's: the left trigger
    /// held arms nothing to disarm. The press is taken only on the frame it goes down, and Back
    /// reads only that one, so a B held on reaches nothing after. What to say (empty: nothing).
    pub(crate) fn back(&mut self, app: &mut SolveApp) -> Option<String> {
        let chosen = !app.session.selection.is_empty();
        if !chosen && let Some(on) = self.held_on() {
            return Some(self.delete_held(app, on));
        }
        if self.draft.is_some() || !self.picks.is_empty() {
            self.give_up(app);
            self.last = Some("cancelled");
            return Some(tr("vr.sketch_dimension_cancelled"));
        }
        if self.armed {
            self.armed = false;
            self.last = Some("disarmed");
            return Some(tr("vr.sketch_dimension_off"));
        }
        // The pointer resting on a dimension's value, nothing pressed: that dimension is deleted,
        // whatever is selected and whether or not the microphone listens for its size (B there
        // is B as it goes down, [`SketchEdit::on_value`]).
        if self.on_value()
            && let Some(on) = self.on.clone()
        {
            return Some(self.delete_pointed(app, on));
        }
        // Something is selected: B only clears the selection (Back's), so nothing is deleted by a
        // B meant for the selection. What the grip does ends first, and it holds nothing after.
        if chosen {
            if self.press.is_some() {
                self.drop_press(app);
            }
            return None;
        }
        // The right grip still held on what it deleted or picked: B undoes nothing under it.
        if self.press.is_some() {
            return Some(String::new());
        }
        // Nothing selected: what the Select tool's laser is on (a point, a curve, a dimension, a
        // relation's glyph) is deleted, as the grip held on it and B deletes it.
        let on = self.on.clone().filter(|on| !matches!(on, On::Profile { .. } | On::Model { .. }));
        if self.on_by_ray
            && let Some(on) = on
        {
            return Some(self.delete_pointed(app, on));
        }
        None
    }

    /// Whether the pointer (the Select tool's laser, or the sphere) rests on a dimension's value
    /// with nothing pressed, no dimension being placed and no Dimension tool armed: the right B
    /// then deletes that dimension as it goes down, with no hold of its own
    /// ([`SketchEdit::back`]).
    pub(crate) fn on_value(&self) -> bool {
        self.press.is_none() && matches!(self.on, Some(On::Dimension { .. })) && self.draft.is_none() && self.picks.is_empty() && !self.armed
    }

    /// What the pointer is on (`on`), nothing pressed, deleted as the window deletes it; the
    /// pointer is then on nothing until asked again. What to say.
    fn delete_pointed(&mut self, app: &mut SolveApp, on: On) -> String {
        self.on = None;
        self.asked = None;
        self.ray_asked = None;
        self.keep(app);
        match edit::delete(app, &on) {
            Ok(_) => {
                self.last = Some("deleted");
                tr("vr.sketch_deleted")
            }
            Err(why) => {
                self.pulse = Some(REFUSED);
                self.last = Some("refused");
                why
            }
        }
    }

    /// Right A pressed (Confirm), before Confirm's own: while a drag or a value's change is live it
    /// does nothing; the dimension being placed is kept at the value it shows, the tool as it was
    /// (still armed, or picking while the left trigger is held) for the next; else it is Confirm's and
    /// the tool arc's (`None`). What to say (empty: nothing).
    pub(crate) fn confirm(&mut self, app: &mut SolveApp) -> Option<String> {
        if self.live() {
            return Some(String::new());
        }
        self.draft.as_ref()?;
        self.keep(app);
        self.last = Some("accepted");
        Some(tr("vr.sketch_dimension_added"))
    }

    /// What the right hand feels and its sign says from this frame's editing, once.
    pub(crate) fn felt(&mut self) -> (Option<Pulse>, Option<String>) {
        (self.pulse.take(), self.said.take().filter(|s| !s.is_empty()))
    }

    /// Everything is let go (the headset was taken off, the session ends): a drag ends where it
    /// is, a value keeps what was written; the dimension being placed stays shown.
    pub(crate) fn let_go(&mut self, app: &mut SolveApp) {
        if let Some(Press::Dragging { drag, .. }) = self.press.take() {
            edit::drag_end(app, drag.unsnapped());
        }
        self.own_left = false;
        self.own_right = false;
        self.contact = None;
        self.free = false;
        self.on = None;
        self.all.clear();
        self.sketch_on = None;
        self.sketch_all.clear();
        self.fresh_model = false;
        self.together.clear();
        self.projection.clear();
        self.projected_for = None;
        self.asked = None;
        self.made = Made::default();
        self.readout = None;
    }

    /// The open sketch is another one, or none: what was being done in the last one ends, and the
    /// dimension being placed there is kept as the design holds it.
    fn reset(&mut self, app: &mut SolveApp) {
        self.let_go(app);
        if let Some(draft) = self.draft.take() {
            edit::accept_draft(app, draft);
        }
        self.picks.clear();
        self.armed = false;
        self.held = false;
        (self.pointed, self.pointed_listens, self.pointed_spent) = (None, false, false);
        self.text_from = None;
        self.dims.clear();
        self.near.clear();
        self.lit.clear();
        self.picked.clear();
        self.centres.clear();
        self.origin = None;
        self.glyphs.clear();
        self.near_glyphs.clear();
        self.ties = Default::default();
    }

    /// One frame, after the grab sphere stood where the hand is: the left trigger held from idle
    /// makes the right grip pick for a dimension, let go it no longer does; the press goes on (a drag, a value's
    /// change, or waiting to see which); what the sphere is on is asked; the dimensions and the
    /// readout are made for drawing.
    pub(crate) fn step(&mut self, app: &mut SolveApp, s: Step<'_>) {
        let sketch = edit::open(app);
        if sketch != self.sketch {
            self.reset(app);
            self.sketch = sketch;
        }
        self.transform = s.transform.copied();
        self.clock = s.now;
        self.voiced = s.voiced;
        self.centre = s.centre;
        self.snap = self.snap.next(s.hands.get(OTHER).map_or(0.0, |h| h.trigger));
        self.own_key = s.dimension_key.is_some();
        self.key = match s.dimension_key {
            Some(down) => self.key.next(if down { 1.0 } else { 0.0 }),
            None => self.snap,
        };
        self.geometry = self.geometry.next(s.hands.get(HAND).map_or(0.0, |h| h.trigger));
        // Another size of the sphere chooses otherwise: what it is on is asked again.
        if self.choice != Some(s.choice) {
            self.choice = Some(s.choice);
            self.asked = None;
        }
        let (Some(_), Some(transform)) = (sketch, s.transform.copied()) else {
            self.on = None;
            self.all.clear();
            self.together.clear();
            self.asked = None;
            self.held = false;
            (self.pointed, self.pointed_listens, self.pointed_spent) = (None, false, false);
            self.trigger_elsewhere = self.key.down;
            self.contact = None;
            self.free = false;
            self.sketch_on = None;
            self.sketch_all.clear();
            self.fresh_model = false;
            self.on_by_ray = false;
            self.ray_asked = None;
            return;
        };
        self.contact = s.ball.filter(|_| s.free);
        self.free = s.free;
        // The Dimension tool's key (the left Y in control mode A, else the left trigger as far
        // as Select's press) going down with the right hand idle: the
        // Dimension tool for as long as it is held, the right grip picking for a dimension. With
        // the right hand busy (its trigger down drawing, its grip holding something of the sketch,
        // a window's number or a handle on the model changing), it is that work's snap until let
        // go, and arms nothing when the work ends first; on a panel, it is the panel's click. A
        // latch from the tool arc gives way to the hold, so letting go leaves the tool disarmed.
        if self.key.pressed {
            let right_trigger = s.hands.get(HAND).is_some_and(|h| h.trigger >= solidcraft_xr::input::RELEASE);
            let busy = s.busy || right_trigger || self.press.is_some();
            if busy || s.left_on_panel {
                self.trigger_elsewhere = true;
            } else {
                self.armed = false;
                self.held = true;
                self.last = Some("held");
                self.pulse = Some(Pulse::TICK);
            }
        }
        // Let go, the right grip goes back to its own work at once: picks that made no dimension
        // go, a dimension standing stays to be kept, taken back or changed.
        if !self.key.down {
            self.trigger_elsewhere = false;
            if self.held {
                self.held = false;
                self.picks.clear();
                self.last = Some("let_go");
            }
        }
        // Held for the Dimension tool when the right hand takes up other work (a drag or a value's
        // change of the sketch, a window's number, a handle on the model, a shape drawn): from then
        // on the trigger is that work's snap until let go, as if pressed while it was busy. The
        // hold places nothing more, its picks go, and letting go after the work ended arms
        // nothing. The dimension it placed, its value taken by the grip, stays placed (kept by A,
        // taken back by B, kept by the next pick).
        if self.held && (self.takes_held_trigger() || (self.draft.is_none() && s.busy)) {
            self.held = false;
            self.picks.clear();
            self.trigger_elsewhere = true;
            self.last = Some("snap");
        }
        // Something else changed the design under the dimension being placed: it is kept as the
        // design holds it, and the picks start again.
        if self.draft.as_ref().is_some_and(|d| !d.current(app)) {
            self.keep(app);
        }
        // The press goes on.
        self.advance(app, &s, &transform);
        // What is drawn of the sketch is made again only when what it is made from changed: the
        // design (its uid and revision), the selection, the scale, the dimension being placed, the
        // sphere's glyph (an unchanged sketch makes nothing a frame).
        let design = (app.session.uid, app.session.revision);
        // How tall the values stand: by the model's size and by how far the nearest of them
        // (as they stood last frame) is from the head. `near` is in the sketch's order, so the
        // nearest is looked for among them.
        let far = s.head.and_then(|head| self.near.iter().filter_map(|k| self.dims.get(*k)).map(|d| crate::between(transform.apply(d.at), head)).min_by(f64::total_cmp));
        let tall = text_height(transform.scale, *self.text_from.get_or_insert(transform.scale), far);
        if !(self.text_tall > 0.0) || (tall / self.text_tall - 1.0).abs() > solidcraft_vr::tune!(TEXT_STEP).clamp(0.0, 0.5) {
            self.text_tall = tall;
        }
        // What they are laid out for: the height in the design's units, in steps
        // ([`LAYOUT_STEP`]); `boards` draws them at the height itself.
        let px = layout_size(self.made.px, self.text_tall / edit::LINE_PX / transform.scale);
        let keep = self.draft.as_ref().map(|d| d.constraint.clone());
        let half_axes = app.preferences.ellipse_axes;
        let same_design = self.made.design == Some(design);
        let laid = same_design
            && self.made.px == px
            && self.made.keep == keep
            && self.made.half_axes == half_axes
            && self.made.selection == app.session.selection;
        // The dimensions, laid out for a value as tall in the room as it stands now
        // ([`text_height`]), and the centres.
        if !laid {
            self.dims = edit::dimensions(app, px, keep.as_deref());
            self.centres = if solidcraft_vr::tune!(SKETCH_POINTS) > 0.5 { edit::points_shown(app) } else { edit::centres(app) };
        }
        if !same_design {
            self.origin = edit::origin(app);
        }
        self.near = nearest(&self.dims, &transform, s.head);
        // The relations' glyphs, [`GLYPH_SIZE`] across in the room, the one the sphere is on red.
        let touched_glyph = match &self.on {
            Some(On::Glyph { id, .. }) => Some(id.clone()),
            _ => None,
        };
        // Switched off for measuring (`SKETCH_GLYPHS`), none stand.
        let (side, glyphs_on) = (layout_size(self.made.side, solidcraft_vr::tune!(GLYPH_SIZE) / transform.scale), solidcraft_vr::tune!(SKETCH_GLYPHS) > 0.5);
        if !(laid && self.made.side == side && self.made.glyphs_on == glyphs_on && self.made.touched_glyph == touched_glyph) {
            self.glyphs = if glyphs_on { edit::glyphs(app, side, &self.dims, touched_glyph.as_deref()) } else { Vec::new() };
        }
        self.near_glyphs = nearest_of(self.glyphs.iter().map(|g| g.at), MAX_GLYPHS, &transform, s.head);
        self.glyph_slots = (0..self.near_glyphs.len()).collect();
        // Only the relations near the hand ([`GLYPHS_NEAR_ONLY`]): those near where the laser
        // meets the sketch or near the grab sphere, those that tie something selected or what
        // the hand is on (asked again only when one of those changed), and the one it is on.
        if near_only() {
            let hovered = self.on.clone().filter(|on| matches!(on, On::Point { .. } | On::Curve { .. }));
            let tying_for = (Some(design), hovered);
            if !laid || self.tying_for.as_ref() != Some(&tying_for) {
                self.tying = edit::glyphs_tying(app, tying_for.1.as_slice());
                self.tying_for = Some(tying_for);
            }
            let radius = solidcraft_vr::tune!(GLYPHS_NEAR_RADIUS).max(0.0);
            let near = |at: [f64; 3]| {
                let off = |p: [f64; 3]| (0..3).map(|k| (at[k] - p[k]).powi(2)).sum::<f64>().sqrt();
                s.pointer.filter(|_| s.free).is_some_and(|p| off(p) <= radius) || s.ball.is_some_and(|(centre, r)| off(centre) <= radius + r)
            };
            let (mut kept, mut slots) = (Vec::new(), Vec::new());
            for (slot, &k) in self.near_glyphs.iter().enumerate() {
                let Some(g) = self.glyphs.get(k) else { continue };
                if touched_glyph.as_deref() == Some(g.id.as_str()) || self.tying.contains(&g.id) || near(transform.apply(g.at)) {
                    kept.push(k);
                    slots.push(slot);
                }
            }
            (self.near_glyphs, self.glyph_slots) = (kept, slots);
        } else {
            self.tying_for = None;
        }
        // The glyph the Select tool's laser passes through: drawn over everything, the glyphs are
        // picked on it first (a ray test for each standing one, at most [`MAX_GLYPHS`] a frame).
        // Not while the Dimension tool picks, nor with the hand elsewhere. The one it was on
        // holds it a little further out ([`GLYPH_HOVER_SCALE`]).
        let glyph_ball = solidcraft_vr::tune!(GLYPH_RAY_EASE).max(0.0) * solidcraft_vr::tune!(GLYPH_SIZE) * 0.5;
        let held_glyph = self.ray_glyph.take().map(|(id, _)| id);
        let ray_glyph = s.aim.filter(|_| s.free && !self.picking()).and_then(|(from, way)| {
            let standing = || self.near_glyphs.iter().filter_map(|k| self.glyphs.get(*k)).map(|g| (g.id.as_str(), transform.apply(g.at)));
            let hold = glyph_ball * solidcraft_vr::tune!(GLYPH_HOVER_SCALE).max(1.0);
            glyph_on_ray(standing(), from, way, glyph_ball)
                .or_else(|| glyph_on_ray(standing().filter(|(id, _)| held_glyph.as_deref() == Some(*id)), from, way, hold))
                .map(|(id, along)| (id.to_string(), along))
        });
        self.ray_glyph = ray_glyph;
        if !laid {
            self.made.selection.clone_from(&app.session.selection);
        }
        (self.made.design, self.made.px, self.made.keep, self.made.half_axes) = (Some(design), px, keep, half_axes);
        (self.made.side, self.made.glyphs_on, self.made.touched_glyph) = (side, glyphs_on, touched_glyph);
        // What the sphere is on: what it pressed while the grip holds it, else asked (again only
        // once the ball has moved in the model, the design or its size changed, or another answer
        // of the grab sphere's worker came).
        if self.press.is_none() {
            let ball = s.ball.filter(|_| s.free).map(|(centre, radius)| (transform.to_model(centre), radius / transform.scale));
            // The body corner or edge under the ball, as the worker last answered for this design
            // and this size of ball (an answer for another revision, design or size is stale). It
            // is never measured here: that walks the bodies, and would hold the frame.
            let answer = s.model.as_ref().filter(|a| {
                solidcraft_vr::tune!(SKETCH_MODEL_TOUCH) > 0.5
                    && a.design == design
                    && ball.is_some_and(|(_, radius)| (a.radius - radius).abs() <= ASK_AGAIN * radius)
            });
            let key = ball.map(|(centre, radius)| (centre, radius, design.0, design.1, answer.map(|a| a.serial)));
            let same = match (key, self.asked) {
                (Some((c, r, uid, revision, serial)), Some((c0, r0, uid0, revision0, serial0))) => {
                    (uid, revision, serial) == (uid0, revision0, serial0)
                        && crate::between(c, c0) <= ASK_AGAIN * r0
                        && (r - r0).abs() <= ASK_AGAIN * r0
                }
                _ => false,
            };
            // The Select tool's ray on the sketch's plane, asked again as the ball is.
            let ray = s.ray.filter(|_| s.free).map(|(centre, radius)| (transform.to_model(centre), radius / transform.scale));
            let ray_same = match (ray, self.ray_asked) {
                (Some((c, r)), Some((c0, r0))) => crate::between(c, c0) <= ASK_AGAIN * r0 && (r - r0).abs() <= ASK_AGAIN * r0,
                (None, None) => true,
                _ => false,
            };
            let glyph_now = self.ray_glyph.as_ref().map(|(id, _)| id.clone());
            if !same || !ray_same || glyph_now != self.ray_glyph_asked {
                let standing: Vec<edit::ShownGlyph> = self.near_glyphs.iter().filter_map(|k| self.glyphs.get(*k).cloned()).collect();
                let signs = edit::Signs {
                    hold: None,
                    dims: &self.dims,
                    text_reach: TEXT_REACH / transform.scale,
                    line_reach: solidcraft_vr::tune!(DIM_LINE_REACH) / transform.scale,
                    glyphs: &standing,
                    glyph_reach: solidcraft_vr::tune!(GLYPH_SIZE) * GLYPH_REACH / transform.scale,
                    skip_model: true,
                };
                // The sketch's own items first; where the ball is on none of them (or only over a
                // closed shape), the body corner or edge the worker found, as `touched` orders them.
                let sketch_on = ball.and_then(|(centre, radius)| edit::touched(app, centre, radius, &signs, self.on.as_ref()));
                let model_on = answer.and_then(|a| a.on.clone());
                let on = match &sketch_on {
                    None | Some(On::Profile { .. }) => model_on.or_else(|| sketch_on.clone()),
                    Some(_) => sketch_on.clone(),
                };
                // With nothing of the sketch under the sphere (or only a closed shape), what the
                // Select tool's ray is on: one thing a press (no sizes), and nothing of a body. A
                // glyph it passes through first, over anything in front of it or behind.
                let free_of_sphere = matches!(on, None | Some(On::Profile { .. }));
                let by_glyph = glyph_now
                    .as_deref()
                    .filter(|_| free_of_sphere)
                    .and_then(|id| self.glyphs.iter().find(|g| g.id == id))
                    .map(|g| (On::Glyph { id: g.id.clone(), at: g.at }, (g.at, glyph_ball / transform.scale)));
                let by_ray = by_glyph.or_else(|| {
                    // Let go at the tool's own reach, the circle drawn round its point.
                    let signs = edit::Signs { hold: Some(solidcraft_vr::tune!(SELECT_HOLD).clamp(1.0, 3.0)), ..signs };
                    ray.filter(|_| free_of_sphere)
                        .and_then(|(centre, radius)| edit::touched(app, centre, radius, &signs, self.on.as_ref()).map(|o| (o, (centre, radius))))
                        .filter(|(o, _)| on.is_none() || !matches!(o, On::Profile { .. }))
                });
                self.on_by_ray = by_ray.is_some();
                let (on, ball, choice) = match by_ray {
                    Some((o, at)) => (Some(o), Some(at), edit::Choice::One),
                    None => (on, ball, s.choice),
                };
                // On the sketch's geometry, at the sphere's larger sizes: what a press takes with it
                // (not while the Dimension tool picks, which takes one thing a press).
                let picking = self.picking();
                let all_of = |on: &Option<On>| match (on, ball) {
                    (Some(On::Point { .. } | On::Curve { .. } | On::Profile { .. }), Some((centre, radius))) if !picking => {
                        edit::within(app, centre, radius, choice)
                    }
                    _ => Vec::new(),
                };
                let all = all_of(&on);
                self.on = among(on, &all);
                self.all = all;
                // A press on a body's corner or edge takes it only from an answer for where the ball
                // is; else what the sketch gives there ([`SketchEdit::pressed`]).
                let model = matches!(self.on, Some(On::Model { .. }));
                self.fresh_model =
                    model && answer.zip(ball).is_some_and(|(a, (centre, radius))| crate::between(a.centre, centre) <= ASK_AGAIN * radius);
                self.sketch_all = if model { all_of(&sketch_on) } else { Vec::new() };
                self.sketch_on = if model { among(sketch_on, &self.sketch_all) } else { None };
                self.asked = key;
                self.ray_asked = ray;
                self.ray_glyph_asked = glyph_now;
            }
        } else {
            self.asked = None;
            self.ray_asked = None;
            self.ray_glyph_asked = None;
        }
        // Where the selected body edges and corners land on the sketch's plane, for a relation
        // with the sketch: asked again only when the selection or the design changes. Touched
        // only, nothing of a body is projected.
        let current = self.projected_for.as_ref().is_some_and(|(selection, uid, revision)| {
            *selection == app.session.selection && (*uid, *revision) == (app.session.uid, app.session.revision)
        });
        if !current {
            self.projection = edit::selected_projections(app).into_iter().take(MAX_PROJECTED).collect();
            self.projected_for = Some((app.session.selection.clone(), app.session.uid, app.session.revision));
        }
        // What was selected with the pointer or the sphere on it shows as selected, its hover
        // put out, until the pointer or the sphere leaves it; come back, it is lit again.
        let on_now = self.on.as_ref().map(|on| (on.kind(), on.id().to_string()));
        if on_now != self.hush_on {
            self.hushed = false;
            self.hush_on = on_now;
        }
        if self.hush_selection != app.session.selection {
            self.hush_selection.clone_from(&app.session.selection);
            self.hushed = self.on.as_ref().is_some_and(|on| edit::selected(app, on));
        }
        // While the relations lie on the sketch too, and until the laser is on something else.
        self.hushed |= self.quiet;
        // The pointer resting on a dimension's value, nothing pressed: the microphone opens for
        // its size ([`SPEAK_POINTED_AFTER`], [`SketchEdit::speaks`]), once for each time the
        // pointer comes onto it. A press on it ends that (the press has its own hold).
        let value = match &self.on {
            Some(On::Dimension { id, .. }) if !self.quiet && !self.picking() && s.speech && solidcraft_vr::tune!(QUICK_SPEAK) > 0.5 => {
                // One that only measures takes no size.
                self.dims.iter().any(|d| d.id == *id && !d.driven).then(|| id.clone())
            }
            _ => None,
        };
        if self.press.is_some() {
            self.pointed_listens = false;
            self.pointed_spent |= self.pointed.is_some();
        } else if let Some(id) = value {
            if self.pointed.as_ref().is_none_or(|(on, _)| *on != id) {
                (self.pointed, self.pointed_listens, self.pointed_spent) = (Some((id, s.now)), false, false);
            }
            let since = self.pointed.as_ref().map_or(s.now, |(_, since)| *since);
            if !self.pointed_spent && !self.pointed_listens && s.now - since >= solidcraft_vr::tune!(SPEAK_POINTED_AFTER).max(0.0) {
                self.pointed_listens = true;
            }
        } else {
            (self.pointed, self.pointed_listens, self.pointed_spent) = (None, false, false);
        }
        // The paths to light, made again only when the design or what they light changed.
        let picking = self.picking();
        let current = self
            .made
            .paths
            .as_ref()
            .is_some_and(|(d, on, all, p, picks)| *d == design && *on == self.on && *all == self.all && *p == picking && *picks == self.picks);
        if !current {
            self.make_paths(app);
            self.made.paths = Some((design, self.on.clone(), self.all.clone(), picking, self.picks.clone()));
        }
        self.make_readout(app, s.now);
    }

    /// The paths to light (the design's units): the curve or the body's edge the sphere is on,
    /// what a glyph it is on ties, everything a press would take together (the closed shapes'
    /// loops first, then the curves and the points), and the Dimension tool's picks.
    fn make_paths(&mut self, app: &SolveApp) {
        self.lit = match &self.on {
            Some(On::Curve { id, .. }) => edit::curve_path(app, id),
            Some(on @ On::Model { .. }) => edit::model_path(app, on),
            _ => Vec::new(),
        };
        self.ties = match &self.on {
            Some(On::Glyph { id, .. }) => edit::glyph_ties(app, id),
            _ => Default::default(),
        };
        let lit_of = |o: &On| match o {
            On::Profile { index, .. } => edit::profile_paths(app, *index, CURVE_SEGMENTS),
            On::Curve { id, .. } => vec![edit::curve_path(app, id)],
            On::Point { id, .. } => edit::point_at(app, id).map(|at| vec![vec![at]]).unwrap_or_default(),
            On::Dimension { .. } | On::DimensionLine { .. } | On::Glyph { .. } | On::Model { .. } => Vec::new(),
        };
        let taken = self.all.iter().filter(|_| self.all.len() > 1 && !self.picking());
        let (shapes, rest): (Vec<&On>, Vec<&On>) = taken.partition(|o| matches!(o, On::Profile { .. }));
        self.together = shapes.into_iter().chain(rest).flat_map(lit_of).take(MAX_LIT).collect();
        self.picked = self
            .picks
            .iter()
            .filter_map(|p| match p {
                On::Curve { id, .. } => Some(edit::curve_path(app, id)),
                On::Point { id, .. } => edit::point_at(app, id).map(|at| vec![at]),
                On::Model { corner: true, at, .. } => Some(vec![*at]),
                On::Model { .. } => Some(edit::model_path(app, p)),
                On::Dimension { .. } | On::DimensionLine { .. } | On::Glyph { .. } | On::Profile { .. } => None,
            })
            .collect();
    }

    /// The press goes on this frame.
    fn advance(&mut self, app: &mut SolveApp, s: &Step<'_>, transform: &Transform) {
        // The press's own pointer: the Select tool's ray for the trigger's, the sphere for the grip's.
        let ball = if self.by_trigger { s.ray.map(|(centre, _)| centre) } else { s.ball.map(|(centre, _)| centre) };
        let stick = s.hands.get(OTHER).map_or(0.0, |h| h.stick[1]);
        // The right hand's right, up and back in the room, while its grip is tracked.
        let right_axes = s.hands.get(HAND).and_then(|h| h.grip).and_then(|g| g.axes());
        if !matches!(self.press, Some(Press::Waiting { .. })) {
            (self.waited, self.speaking) = (None, false);
        }
        match self.press.take() {
            Some(Press::Waiting { on, from, add, all }) => {
                let from = from.or(ball);
                let moved = ball.zip(from).map_or(0.0, |(b, f)| crate::between(b, f));
                // Held still by the trigger on a curve or a dimension for [`SPEAK_AFTER`]: the
                // microphone opens for its size ([`SketchEdit::speaks`]), and from then on the
                // press moves nothing (a hand is not still while one speaks). Moved first, it
                // drags or changes the value as ever, and no microphone opens.
                let since = *self.waited.get_or_insert(s.now);
                let start = if matches!(on, On::Dimension { .. }) { solidcraft_vr::tune!(SCRUB_START) } else { solidcraft_vr::tune!(DRAG_START) };
                if !self.speaking
                    && self.by_trigger
                    && s.speech
                    && solidcraft_vr::tune!(QUICK_SPEAK) > 0.5
                    && matches!(on, On::Dimension { .. } | On::DimensionLine { .. } | On::Curve { .. })
                    && !self.picking()
                    && moved <= start
                    && s.now - since >= solidcraft_vr::tune!(SPEAK_AFTER).max(0.0)
                {
                    self.speaking = true;
                    self.pulse = Some(Pulse::TICK);
                }
                // Open, the microphone holds the press still (a hand drifts while one speaks);
                // moved plainly with nothing said yet, it is a move by hand ([`SPEAK_MOVED`]).
                if self.speaking && !self.voiced && moved > start * solidcraft_vr::tune!(SPEAK_MOVED).max(1.0) {
                    self.speaking = false;
                }
                let still = self.speaking;
                let value = match &on {
                    On::Dimension { id, .. } => Some(id.clone()),
                    On::Point { .. } | On::Curve { .. } | On::DimensionLine { .. } | On::Glyph { .. } | On::Profile { .. } | On::Model { .. } => None,
                };
                let lines = match &on {
                    On::DimensionLine { id, .. } => Some(id.clone()),
                    _ => None,
                };
                // A relation's glyph, a closed shape and a body's edge or corner are not moved:
                // held, they only wait to be let go (selected) or deleted.
                let geometry = matches!(on, On::Point { .. } | On::Curve { .. });
                let next = match (ball, value) {
                    // On a value: it follows the hand from where the hand is now.
                    (Some(ball), Some(id)) if !still && moved > solidcraft_vr::tune!(SCRUB_START) => {
                        self.start_scrub(app, &on, &id, [ball, from.unwrap_or(ball)], transform, s.now)
                    }
                    // On a dimension's lines: it moves where it is drawn with the hand from where
                    // the hand is now (a dimension standing is kept as it stands first).
                    (Some(ball), None) if !still && lines.is_some() && moved > solidcraft_vr::tune!(DRAG_START) && !self.picking() => {
                        let id = lines.unwrap_or_default();
                        let text = self.dims.iter().find(|d| d.id == id).map(|d| d.at);
                        if self.draft.as_ref().is_some_and(|d| d.constraint != id) {
                            self.keep(app);
                        }
                        let hand = transform.to_model(ball);
                        match text.and_then(|text| edit::place_dimension(app, &id, text, hand)) {
                            Some(placing) => {
                                self.pulse = Some(STARTED);
                                Press::Placing { on, placing, level: Level::Normal, hand }
                            }
                            None => Press::Held { on: Some(on) },
                        }
                    }
                    // On a point or a curve: taken hold of where the hand is now, so nothing jumps;
                    // a dimension standing is kept as it stands first.
                    (Some(ball), None) if !still && geometry && moved > solidcraft_vr::tune!(DRAG_START) && !self.picking() => {
                        self.keep(app);
                        // What the press takes joins the selection, and all of it moves together
                        // (as a drag in the window that starts on a selected entity): with the
                        // left grip held, or pressed on something already selected. Else what it
                        // takes is the selection from now on, and is dragged: a grab selects
                        // whether the hand moves or not (the relations for it are then on offer).
                        let joins = add || edit::selected(app, &on);
                        if all.len() > 1 {
                            edit::select_together(app, &all, joins);
                        } else {
                            edit::select(app, &on, joins);
                        }
                        let hand = transform.to_model(ball);
                        match edit::drag_start(app, &on, hand) {
                            Some(drag) => {
                                self.pulse = Some(STARTED);
                                // What can turn turns with the hand's twist from here.
                                let twist = drag.turns().then(|| Twist::new(right_axes, transform)).flatten();
                                Press::Dragging { on, drag, level: Level::Normal, snap: false, step: 0.0, hand, retry: false, twist, turn: 0.0 }
                            }
                            None => Press::Held { on: Some(on) },
                        }
                    }
                    _ => Press::Waiting { on, from, add, all },
                };
                self.press = Some(next);
            }
            Some(Press::Dragging { on, mut drag, level, snap, step, hand, retry, mut twist, turn }) => {
                let now_level = Level::of_stick(level, stick);
                let now_snap = self.snapping();
                let unit = edit::unit_mm(app);
                let now_step = Quantity::Length { mm: unit }.grid(now_level, s.centre) * unit;
                // The hand's twist about the sketch's normal: past the dead zone, the turn asked
                // for, snapped to the angle's grid at the level and the centre while the left
                // trigger is held.
                let normal = self.origin.and_then(|(_, x, y)| unit_vector(cross(x, y)));
                if let (Some(twist), Some(normal)) = (twist.as_mut(), normal) {
                    twist.update(right_axes, transform, normal);
                }
                let angle_step = Quantity::Angle { degrees: 1.0 }.grid(now_level, s.centre);
                let now_turn =
                    twist.filter(Twist::started).map_or(0.0, |t| if now_snap { (t.turn() / angle_step).round() * angle_step } else { t.turn() });
                let turned = (now_turn - turn).abs() > 1e-9;
                // The right trigger held: the drag snaps onto other geometry, seen from the head.
                // (Not for the trigger's own drag: the trigger is the press itself.)
                // The trigger's own drag (the Select tool's laser) snaps so always: a point let
                // go on another is tied to it.
                let geometry_on = (self.geometry.down || self.by_trigger) && !self.no_geometry;
                let changed = now_level != level || now_snap != snap || now_step != step || turned || self.geometry.pressed || self.geometry.released;
                if now_level != level || now_snap != snap {
                    self.pulse = Some(LEVEL);
                }
                if geometry_on {
                    self.model_snaps.refresh(app, keep_model_snaps());
                    self.model_snaps.measure_edges(snap_model_edges());
                }
                let at = ball.map(|b| transform.to_model(b)).unwrap_or(hand);
                let moved = (0..3).map(|k| (at[k] - hand[k]).powi(2)).sum::<f64>().sqrt() > STILL;
                let mut again = retry;
                if moved || retry || changed {
                    let was = drag.to();
                    let snapped_before = drag.snapped().map(snap_target);
                    let asked = twist.filter(Twist::started).map(|_| now_turn);
                    let reach = solidcraft_ui_egui::vr_sketch_draw::Reach {
                        points: solidcraft_vr::tune!(DRAG_SNAP_POINT_DEGREES),
                        curves: solidcraft_vr::tune!(DRAG_SNAP_CURVE_DEGREES),
                        hold: solidcraft_vr::tune!(DRAG_SNAP_HOLD),
                    };
                    // Without the right trigger (and for the trigger's own drag): onto the sketch's
                    // origin only, always, within its own reach (`ORIGIN_SNAP_DEGREES`).
                    let origin_reach = solidcraft_ui_egui::vr_sketch_draw::Reach {
                        points: solidcraft_vr::tune!(ORIGIN_SNAP_DEGREES),
                        curves: 0.0,
                        hold: solidcraft_vr::tune!(DRAG_SNAP_HOLD),
                    };
                    let origin_on = solidcraft_vr::tune!(ORIGIN_SNAP) > 0.5 && origin_reach.points > 0.0 && !self.no_geometry;
                    let geometry = s.head.filter(|_| geometry_on || origin_on).map(|head| edit::GeometrySnap {
                        model: &self.model_snaps,
                        eye: transform.to_model(head),
                        reach: if geometry_on { reach } else { origin_reach },
                        origin_only: !geometry_on,
                        align: solidcraft_vr::tune!(DRAG_ALIGN) > 0.5,
                    });
                    let lined_before = drag.guides(app).len();
                    again = edit::drag_to(app, &mut drag, at, now_snap.then_some(now_step), asked, geometry);
                    // A tick at each step the snapped drag takes (a point onto the next line of
                    // the grid, a curve or a selection one step further, a turn by one more step).
                    if now_snap && self.pulse.is_none() && ((was.is_some() && drag.to() != was) || turned) {
                        self.pulse = Some(STEPPED);
                    }
                    // And as it snaps onto something else of the sketch or the model.
                    let snapped_now = drag.snapped().map(snap_target);
                    let lined_now = drag.guides(app).len();
                    if ((snapped_now.is_some() && snapped_now != snapped_before) || lined_now > lined_before) && self.pulse.is_none() {
                        self.pulse = Some(STEPPED);
                    }
                }
                self.press = Some(Press::Dragging {
                    on,
                    drag,
                    level: now_level,
                    snap: now_snap,
                    step: now_step,
                    hand: at,
                    retry: again,
                    twist,
                    turn: now_turn,
                });
            }
            Some(Press::Placing { on, mut placing, level, hand }) => {
                // Moved where it is drawn by the hand's way on the plane, in whole steps of the
                // grid while the left trigger is held.
                let now_level = Level::of_stick(level, stick);
                if now_level != level {
                    self.pulse = Some(LEVEL);
                }
                let at = ball.map(|b| transform.to_model(b)).unwrap_or(hand);
                let moved = (0..3).map(|k| (at[k] - hand[k]).powi(2)).sum::<f64>().sqrt() > STILL;
                if moved || self.snap.pressed || self.snap.released {
                    let unit = edit::unit_mm(app);
                    let step = Quantity::Length { mm: unit }.grid(now_level, s.centre) * unit;
                    edit::place_to(app, &mut placing, at, self.snapping().then_some(step));
                }
                self.press = Some(Press::Placing { on, placing, level: now_level, hand: at });
            }
            Some(Press::Scrubbing(mut scrub)) => {
                let moved_centre = scrub.drag.set_centre(s.centre);
                // The hand's way along the dimension's line (its arc, its radial line), in the
                // design's units; else up and down in the room.
                let at = ball.map(|b| transform.to_model(b));
                let travel = match scrub.axis {
                    Some(_) => at.and_then(|at| scrub.travel(at)),
                    None => ball.map(|b| b[1]),
                };
                let felt = scrub.drag.update(travel, stick, self.snapping()).or(moved_centre);
                match felt {
                    Some(Felt::Stepped) => self.pulse = Some(STEPPED),
                    Some(Felt::Level) => self.pulse = Some(LEVEL),
                    Some(Felt::Started) | None => {}
                }
                let value = scrub.drag.value();
                let wait = if scrub.busy { WRITE_BUSY } else { WRITE_EVERY };
                // Gone over to the other side, the way taken at the grab stands: the end it moves
                // goes on the same way in the room, so measuring it again on the flipped geometry
                // (which turned it round, and the solver's share with it) is not done.
                if value != scrub.written && s.now - scrub.wrote_at >= wait {
                    self.write(app, &mut scrub, value, s.now);
                }
                self.press = Some(Press::Scrubbing(scrub));
            }
            other => self.press = other,
        }
    }

    /// The right grip held on the value of dimension `id` has moved past its start, the hand at
    /// `ball` (the room): the value follows the hand from there, along the dimension's own line
    /// (`vr_sketch_edit::value_axis`: what it measures follows the hand, going on through zero to
    /// the other side for one that flips; the end it moves found by a dry run, the hand where the
    /// grip closed, `took`, telling which where both move), else up and down. Another dimension
    /// than the one being placed keeps that one as it stands first. A driven dimension, and one
    /// whose value is a parameter or a formula, refuse (said, and felt).
    fn start_scrub(&mut self, app: &mut SolveApp, on: &On, id: &str, [ball, took]: [[f64; 3]; 2], transform: &Transform, now: f64) -> Press {
        let placing = self.draft.as_ref().is_some_and(|d| d.constraint == id);
        if !placing && self.draft.is_some() {
            self.keep(app);
        }
        let number = match self.draft.as_ref().filter(|_| placing) {
            Some(draft) => edit::draft_number(app, draft),
            None => edit::number(app, id),
        };
        let number = match number {
            Ok(number) => number,
            Err(refused) => {
                self.said = Some(tr(refused.words()));
                self.pulse = Some(REFUSED);
                return Press::Held { on: Some(on.clone()) };
            }
        };
        let quantity = quantity(number.unit);
        let text = self.dims.iter().find(|d| d.id == id).map_or_else(|| on.at(), |d| d.at);
        // The way its size grows; a value counted below zero (one that flips, standing on the
        // other side) grows the other way.
        let probe = solidcraft_vr::tune!(SCRUB_PROBE);
        let axis = edit::value_axis(app, id, text, number.unit, transform.to_model(took), probe)
            .map(|a| if a.flips && number.literal.number < 0.0 { edit::ValueAxis { axis: a.axis.map(|v| -v), ..a } } else { a });
        let limits = match number.unit {
            Unit::Length { .. } if axis.is_some_and(|a| a.flips) => (f64::NEG_INFINITY, f64::INFINITY),
            Unit::Length { .. } => (0.0, f64::INFINITY),
            Unit::Angle { degrees } => (-360.0 / degrees, 360.0 / degrees),
        };
        // Along the dimension: what it measures moves as far as the hand (the design's units for
        // one unit of the value); else up and down, a step for each centimetre of hand.
        let at = transform.to_model(ball);
        let reach = match axis {
            Some(a) => a.per,
            None => solidcraft_vr::tune!(HAND_PER_STEP) / quantity.step(Level::Normal),
        };
        let travel = if axis.is_some() { 0.0 } else { ball[1] };
        let Some(drag) = ValueDrag::linear(number.literal.number, quantity, limits, reach, Some(travel)) else {
            return Press::Held { on: Some(on.clone()) };
        };
        let target = if placing { Target::Draft } else { Target::Param { param: number.param, depth: app.session.undo.len() } };
        self.pulse = Some(STARTED);
        let written = number.literal.number;
        Press::Scrubbing(Scrub {
            constraint: id.to_string(),
            target,
            drag,
            literal: number.literal,
            written,
            wrote_at: now - WRITE_BUSY,
            busy: false,
            axis,
            flipped: false,
            travel_from: 0.0,
            hand_from: at,
            reach,
        })
    }

    /// `value` written into the dimension `scrub` changes, as typed at its precision. Below zero
    /// (one that flips): the dimension being placed is placed again at it (a negative value puts
    /// what it measures on the other side, from the design as it was); an existing one is written
    /// negative only to go over to the other side, or back (the design keeps the size and flips
    /// what it measures, `parameters.change`), else as its size.
    fn write(&mut self, app: &mut SolveApp, scrub: &mut Scrub, value: f64, now: f64) {
        let took = std::time::Instant::now();
        let precision = scrub.drag.precision();
        match &mut scrub.target {
            Target::Draft => {
                let text = scrub_text(value, precision, &scrub.literal);
                if let Some(draft) = self.draft.as_mut()
                    && let Err(why) = edit::set_draft_value(app, draft, &text)
                {
                    self.said = Some(why);
                }
            }
            Target::Param { param, depth } => {
                let flips = scrub.axis.is_some_and(|a| a.flips);
                let over = flips && value.abs() >= precision * 0.5 && (value < 0.0) != scrub.flipped;
                let written = if !flips {
                    value
                } else if over {
                    -value.abs()
                } else {
                    value.abs()
                };
                if edit::write(app, param, written, precision, &scrub.literal, depth) && over {
                    scrub.flipped = !scrub.flipped;
                }
            }
        }
        scrub.written = value;
        scrub.wrote_at = now;
        scrub.busy = took.elapsed().as_secs_f64() > SLOW_WRITE;
    }

    /// The readout's words this frame: while a value changes, the value, the level's step and the
    /// snap, as a handle's ("12.5 mm · 1 mm · snap"), at most every [`READOUT_EVERY`]; while a
    /// point is dragged, where it goes, and a curve how far it went (with the step and the snap),
    /// and once it turns how far it turned (with the angle's step too); while the Dimension tool
    /// picks or a dimension stands, the
    /// tool ("Dimension" with the left trigger held, "Dimension (armed)" from the tool arc) and what it
    /// waits for or shows.
    fn make_readout(&mut self, app: &SolveApp, now: f64) {
        let words = match &self.press {
            Some(Press::Scrubbing(scrub)) => {
                if self.readout.is_some() && now - self.readout_at < READOUT_EVERY {
                    return;
                }
                let value = scrub_text(scrub.shown(), scrub.drag.precision(), &scrub.literal);
                let step = scrub_text(scrub.drag.step(), scrub.drag.step(), &scrub.literal);
                Some(caption(&value, &step, scrub.drag.snapping()))
            }
            // A point: where it goes; a curve (and a selection dragged by it): how far it went;
            // turning, how far it turned beside it, and the angle's step beside the length's.
            Some(Press::Dragging { drag, step, snap, level, twist, .. }) => {
                let words = if drag.point() {
                    drag.to().map(|[x, y]| format!("{}, {}", edit::shown_length(app, x), edit::shown_length(app, y)))
                } else {
                    drag.moved().map(|[x, y]| {
                        let (x, y) = (edit::shown_length(app, x), edit::shown_length(app, y));
                        solidcraft_ui_text::format("vr.sketch_moved", &[("x", &x), ("y", &y)])
                    })
                };
                let step_words = edit::shown_length(app, *step);
                words.map(|words| match twist.filter(Twist::started) {
                    Some(_) => {
                        let angle_step = Quantity::Angle { degrees: 1.0 }.grid(*level, self.centre);
                        let angle = angle_text(drag.turned(), angle_step);
                        let words = solidcraft_ui_text::format("vr.sketch_turned", &[("moved", &words), ("angle", &angle)]);
                        caption(&words, &format!("{step_words} · {}", angle_text(angle_step, angle_step)), *snap)
                    }
                    None => caption(&words, &step_words, *snap),
                })
            }
            _ if self.picking() || self.draft.is_some() => {
                let tool = tr(if self.armed { "vr.sketch_dimension_armed" } else { "vr.sketch_dimension" });
                Some(match (&self.draft, self.picks.len()) {
                    (Some(draft), _) => {
                        let value = self.dims.iter().find(|d| d.id == draft.constraint).map(|d| d.text.clone()).unwrap_or_default();
                        solidcraft_ui_text::format("vr.sketch_dimension_value", &[("tool", &tool), ("value", &value)])
                    }
                    (None, 0) => tool,
                    (None, _) => solidcraft_ui_text::format("vr.sketch_dimension_next", &[("tool", &tool)]),
                })
            }
            _ => None,
        };
        self.readout = words;
        self.readout_at = now;
    }

    /// The readout inside the right controller: the hand and its words.
    pub(crate) fn readout_board(&self) -> Option<(usize, String)> {
        self.readout.clone().map(|words| (HAND, words))
    }

    /// What the controller says now, the dimensions' values standing on their own signs instead
    /// (`labels`): while a value changes, the level's step and the snap (`labels::step_hint`;
    /// nothing at the middle level unsnapped); while the Dimension tool picks or places, the tool
    /// and what it waits for, without the value; else the readout as it is (a point dragged: where
    /// it goes; a curve: how far it went; and how far either turned).
    pub(crate) fn controller(&self) -> Option<(usize, String)> {
        let words = match &self.press {
            Some(Press::Scrubbing(scrub)) => crate::labels::step_hint(scrub.drag.level(), scrub.drag.snapping(), scrub.drag.step(), &scrub.literal),
            // A drag's readout lies on the sketch beside what is dragged ([`DRAG_READOUT`]):
            // the controller repeats none of it. With that one off, it is said here.
            Some(Press::Dragging { .. }) if drag_letters().is_some() => None,
            Some(Press::Dragging { .. }) => return self.readout_board(),
            _ if self.picking() || self.draft.is_some() => {
                let tool = tr(if self.armed { "vr.sketch_dimension_armed" } else { "vr.sketch_dimension" });
                Some(match (&self.draft, self.picks.len()) {
                    (None, n) if n > 0 => solidcraft_ui_text::format("vr.sketch_dimension_next", &[("tool", &tool)]),
                    _ => tool,
                })
            }
            _ => None,
        };
        words.map(|words| (HAND, words))
    }

    /// The dimension whose value the right grip changes and its value as the hand has it now, as
    /// its field would write it (ahead of what the sketch holds between two writes): for its sign
    /// to follow the hand ([`SketchEdit::slot_of`]).
    pub(crate) fn scrubbed(&self) -> Option<(&str, String)> {
        match &self.press {
            Some(Press::Scrubbing(scrub)) => Some((scrub.constraint.as_str(), scrub_text(scrub.shown(), scrub.drag.precision(), &scrub.literal))),
            _ => None,
        }
    }

    /// Where dimension `id`'s sign is among those [`SketchEdit::boards`] puts up (from its
    /// `first`), while it stands.
    pub(crate) fn slot_of(&self, id: &str) -> Option<usize> {
        self.near.iter().take(MAX_DIMS).position(|k| self.dims.get(*k).is_some_and(|d| d.id == id))
    }

    /// What of the open sketch the sphere is on is lit in the design as the sphere's own pick
    /// (`Stereo::touch`): after the frame's own sphere light, which it stands in for while a
    /// sketch is open.
    pub(crate) fn light(&self, app: &mut SolveApp) {
        if self.sketch.is_some() {
            // Of several things taken together, the closed shape is the one lit in the design (the
            // points and the curves are drawn lit in the room).
            let shape = self.all.iter().filter(|_| self.all.len() > 1).find(|o| matches!(o, On::Profile { .. }));
            // Just selected: it shows as selected, not lit, until the sphere leaves it.
            edit::light(app, shape.or(self.on.as_ref()).filter(|_| !self.hushed));
        }
    }

    /// The marks in the room, seen from `head`: the dimensions' lines (the one being placed in the
    /// `accent`, the one the sphere is on in the sphere's red); the sketch's origin, its X and Y
    /// arrows lying in its plane in the theme's `axis_x` and `axis_y`; its circles' and arcs'
    /// centres as the window draws its points (a square in the point's colour, a ring in
    /// `sel_edge` round a selected one); the curve or the point the sphere is on in red; the
    /// Dimension tool's picks in the accent. At most [`MARK_VERTICES`].
    pub(crate) fn vertices(&self, head: Option<[f64; 3]>, accent: [f32; 3]) -> Vec<Vertex> {
        let mut out = Vec::new();
        let (Some(head), Some(t)) = (head, self.transform.as_ref()) else { return out };
        let tokens = solidcraft_theme::Tokens::get();
        // What the pointer or the sphere is on: the hover's colour (once the sphere's red).
        let red = linear(packed_colour(solidcraft_vr::tune!(SKETCH_HOVER_COLOUR)));
        let draft = self.draft.as_ref().map(|d| d.constraint.as_str());
        // A dimension's lines are lit only where the sphere is on them (its value is lit on its
        // own sign, `boards`).
        let touched = match &self.on {
            Some(On::DimensionLine { id, .. }) => Some(id.as_str()),
            _ => None,
        };
        for &k in &self.near {
            let Some(d) = self.dims.get(k) else { continue };
            let colour = if touched == Some(d.id.as_str()) {
                red
            } else if draft == Some(d.id.as_str()) {
                accent
            } else {
                linear(d.colour)
            };
            let mut left = DIM_SEGMENTS;
            for line in &d.lines {
                for w in line.windows(2) {
                    if left == 0 {
                        break;
                    }
                    segment(&mut out, t.apply(w[0]), t.apply(w[1]), head, solidcraft_vr::tune!(LINE_HALF_WIDTH), colour);
                    left -= 1;
                }
            }
        }
        if let Some((o, x, y)) = self.origin {
            // Coloured as the window colours the axes: by the design's axis an arrow lies along
            // (the front plane's sketch y runs down −Z: blue), else the sketch's own X, Y and
            // normal colours (a sketch on a slanted face).
            let world = [linear(tokens.axis_x), linear(tokens.axis_y), linear(tokens.axis_z)];
            let along = |d: [f64; 3], own: [f32; 3]| (0..3).find(|k| d.get(*k).is_some_and(|v| v.abs() > 0.999)).and_then(|k| world.get(k).copied()).unwrap_or(own);
            let colours = [along(x, world[0]), along(y, world[1]), along(cross(x, y), world[2])];
            origin(&mut out, t, head, (o, x, y), colours);
            // Where the grab sphere meets the plane, in the sphere's own colour.
            if let Some((centre, radius)) = self.contact {
                contact(&mut out, t, head, (o, x, y), (centre, radius), linear(tokens.figure_shadow));
            }
        }
        // The sketch's points: a square each, in its curve's colour a shade lighter or darker
        // (the selection's with its curve selected); a ring round a selected one, and round an
        // open end in the warning colour, as the window draws them.
        let (selection, warning) = (linear(selected_colour()), linear(tokens.warning));
        let open_ends = solidcraft_vr::tune!(OPEN_ENDS) > 0.5;
        let mut rings = 0;
        for c in self.centres.iter().take(MAX_CENTRES) {
            let at = t.apply(c.at);
            square(&mut out, at, head, CENTRE_HALF, point_shade(if c.tinted { selection } else { linear(c.colour) }));
            if c.selected && rings < MAX_RINGS {
                rings += 1;
                ring(&mut out, at, head, CENTRE_RING, selection);
            }
            if c.open && open_ends && rings < MAX_RINGS {
                rings += 1;
                ring(&mut out, at, head, solidcraft_vr::tune!(OPEN_RING).clamp(0.001, 0.02), warning);
            }
        }
        // A glyph pushed off its entity: the window's faint leader back to it.
        let leader = linear(tokens.text_dim.gamma_multiply(0.6));
        for g in self.near_glyphs.iter().filter_map(|k| self.glyphs.get(*k)).filter(|g| g.leader) {
            segment(&mut out, t.apply(g.base), t.apply(g.at), head, solidcraft_vr::tune!(LINE_HALF_WIDTH), leader);
        }
        // (Not what was just selected, until the pointer or the sphere has left it: `hushed`.)
        if !self.hushed {
            path(&mut out, &self.lit, t, head, red);
        }
        // Everything a press at the largest size takes together, in the sphere's red.
        for lit in self.together.iter().filter(|_| !self.hushed) {
            match lit.as_slice() {
                [at] => dot(&mut out, t.apply(*at), head, red),
                points => path(&mut out, points, t, head, red),
            }
        }
        // What the relation the sphere is on ties, in the sphere's red.
        for tied in self.ties.0.iter().take(MAX_TIES) {
            path(&mut out, tied, t, head, red);
        }
        for at in self.ties.1.iter().take(MAX_TIES) {
            dot(&mut out, t.apply(*at), head, red);
        }
        for picked in &self.picked {
            match picked.as_slice() {
                [at] => dot(&mut out, t.apply(*at), head, accent),
                points => path(&mut out, points, t, head, accent),
            }
        }
        if let Some(On::Point { at, .. } | On::Model { corner: true, at, .. }) = self.on.as_ref().filter(|_| !self.hushed) {
            dot(&mut out, t.apply(*at), head, red);
        }
        // Where the selected body edges and corners land on the sketch's plane, for a relation:
        // dotted, a dot for a corner, in the selection's colour.
        let selected = linear(tokens.sel_edge);
        for run in self.projection.iter().take(MAX_PROJECTED) {
            match run.as_slice() {
                [at] => dot(&mut out, t.apply(*at), head, selected),
                points => dotted(&mut out, points, t, head, selected),
            }
        }
        out.truncate(MARK_VERTICES);
        out
    }

    /// The dimensions' values standing in the room, into `out` from `first` on (at most
    /// [`MAX_DIMS`]): each turned toward the head where the window lays it out, the one being
    /// placed in the accent, the one the sphere is on in the sphere's red, a driven one dimmed;
    /// then the relations' glyphs (at most [`MAX_GLYPHS`], [`SLOTS`] in all), [`GLYPH_SIZE`]
    /// across, where and as the window draws them.
    pub(crate) fn boards(&self, out: &mut [Option<crate::Board>], first: usize) {
        let Some(t) = self.transform.as_ref() else { return };
        let tokens = solidcraft_theme::Tokens::get();
        let draft = self.draft.as_ref().map(|d| d.constraint.as_str());
        let touched = match &self.on {
            Some(On::Dimension { id, .. }) => Some(id.as_str()),
            _ => None,
        };
        // The one whose size is being said (the trigger held on it): in the accent.
        let said = self.speaks().and_then(|(dimension, _)| dimension);
        let tall = if self.text_tall > 0.0 { self.text_tall } else { solidcraft_vr::tune!(TEXT_HEIGHT) };
        for (slot, &k) in self.near.iter().enumerate().take(MAX_DIMS) {
            let (Some(d), Some(place)) = (self.dims.get(k), out.get_mut(first + slot)) else { continue };
            let (fill, ink) = if said == Some(d.id.as_str()) {
                (tokens.accent, tokens.on_accent)
            } else if touched == Some(d.id.as_str()) {
                (tokens.error, tokens.on_accent)
            } else if draft == Some(d.id.as_str()) {
                (tokens.accent, tokens.on_accent)
            } else if d.failing {
                (tokens.nav_tip, tokens.error)
            } else if d.driven {
                (tokens.nav_tip, tokens.text_dim)
            } else {
                (tokens.nav_tip, tokens.nav_tip_ink)
            };
            *place = Some(crate::Board {
                text: d.text.clone(),
                at: t.apply(d.at),
                height: Some(tall),
                factor: 1.0,
                look: crate::sign::Look::Sign,
                fill,
                ink,
                bend: None,
                axes: None,
            });
        }
        // The relations' glyphs after the values, each painted as the window paints it.
        let hot = match &self.on {
            Some(On::Glyph { id, .. }) => Some(id.as_str()),
            _ => None,
        };
        for (&k, &slot) in self.near_glyphs.iter().zip(&self.glyph_slots) {
            if slot >= MAX_GLYPHS {
                continue;
            }
            let (Some(g), Some(place)) = (self.glyphs.get(k), out.get_mut(first + MAX_DIMS + slot)) else { continue };
            // The one the laser or the sphere is on stands bigger.
            let grown = if hot == Some(g.id.as_str()) { solidcraft_vr::tune!(GLYPH_HOVER_SCALE).clamp(1.0, 4.0) } else { 1.0 };
            *place = Some(crate::Board {
                text: String::new(),
                at: t.apply(g.at),
                height: Some(solidcraft_vr::tune!(GLYPH_SIZE) * grown),
                factor: 1.0,
                look: crate::sign::Look::Glyph { glyph: g.glyph },
                fill: g.glyph.fill,
                ink: g.glyph.ink,
                bend: None,
                axes: None,
            });
        }
    }

    /// For `vr.state`: whether the Dimension tool is armed from the tool arc, whether the left
    /// trigger is held for it (and what the left trigger is now: `dimension`, `other` for a busy
    /// right hand's snap or a panel's click, or none), whether the right grip picks for it, what the sphere is on (its kind, id
    /// and where, the design's units), the press going on, the picks, the dimension being placed,
    /// the dimensions standing in the room (each one's id, value and where, the room), the readout
    /// and what the last press did.
    pub(crate) fn json(&self) -> Value {
        let on = self.on.as_ref().map(|on| json!({"kind": on.kind(), "id": on.id(), "at": on.at()}));
        let press = self.press.as_ref().map(|p| match p {
            Press::Waiting { on, .. } => json!({"kind": "waiting", "on": on.id()}),
            Press::Dragging { drag, level, snap, step, twist, turn, .. } => json!({
                "kind": "dragging",
                "to": drag.to(),
                "level": level.name(),
                "snap": snap,
                "step": step,
                "twist": twist.map(|t| t.total),
                "turning": twist.is_some_and(|t| t.started()),
                "turn": turn,
                "turned": drag.turned(),
                "snapped": drag.snapped().map(|s| json!({"kind": s.kind.name(), "at": s.world, "id": s.id})),
            }),
            Press::Scrubbing(scrub) => json!({
                "kind": "scrubbing",
                "dimension": scrub.constraint,
                "value": scrub.drag.value(),
                "written": scrub.written,
                "level": scrub.drag.level().name(),
                "snap": scrub.drag.snapping(),
                "placing": matches!(scrub.target, Target::Draft),
            }),
            Press::Placing { placing, .. } => json!({"kind": "placing", "dimension": placing.id()}),
            Press::Held { on } => json!({"kind": "held", "on": on.as_ref().map(On::id)}),
        });
        let glyphs: Vec<Value> = self
            .near_glyphs
            .iter()
            .filter_map(|k| self.glyphs.get(*k))
            .map(|g| json!({"id": g.id, "icon": g.glyph.icon, "at": self.transform.as_ref().map(|t| t.apply(g.at))}))
            .collect();
        let dims: Vec<Value> = self
            .near
            .iter()
            .filter_map(|k| self.dims.get(*k))
            .map(|d| json!({"id": d.id, "text": d.text, "at": self.transform.as_ref().map(|t| t.apply(d.at)), "driven": d.driven}))
            .collect();
        json!({
            "points": {"shown": self.centres.len(), "open": self.centres.iter().filter(|c| c.open).count(), "tinted": self.centres.iter().filter(|c| c.tinted).count()},
            "sketch": self.sketch,
            "armed": self.armed,
            "held": self.held,
            "left_trigger": if self.held { Some("dimension") } else if self.trigger_elsewhere { Some("other") } else { None },
            "picking": self.picking(),
            "on": on,
            "press": press,
            "picks": self.picks.iter().map(On::id).collect::<Vec<_>>(),
            "draft": self.draft.as_ref().map(|d| json!({"dimension": d.constraint, "param": d.param, "entities": d.entities})),
            "dimensions": dims,
            "glyphs": glyphs,
            "readout": self.readout,
            "choice": self.choice.map(edit::Choice::name),
            "together": self.all.iter().filter(|_| self.all.len() > 1 && !self.picking()).map(On::id).collect::<Vec<_>>(),
            "projection": self.projection,
            "own_left_select": self.own_left,
            "centre": self.centre,
            "last": self.last,
        })
    }
}

/// The readout's words: a value, the level's step and whether it snaps, as a number field's
/// caption says them.
fn caption(value: &str, step: &str, snap: bool) -> String {
    let key = if snap { "vr.scrub_readout_snap" } else { "vr.scrub_readout" };
    solidcraft_ui_text::format(key, &[("value", value), ("step", step)])
}

/// The places in `dims` of those drawn: all of them up to [`MAX_DIMS`], else the nearest the head,
/// in the sketch's order (a board keeps its slot while the same ones stand).
fn nearest(dims: &[edit::Shown], transform: &Transform, head: Option<[f64; 3]>) -> Vec<usize> {
    nearest_of(dims.iter().map(|d| d.at), MAX_DIMS, transform, head)
}

/// `ons` with each closed shape among them taken whole (`vr_sketch_edit::shape`: its outer loop's
/// curves and their ends with it), once each.
fn whole_shapes(app: &SolveApp, ons: Vec<On>) -> Vec<On> {
    let mut out: Vec<On> = Vec::new();
    for on in &ons {
        for o in edit::shape(app, on) {
            if !out.iter().any(|x| x.same(&o)) {
                out.push(o);
            }
        }
    }
    out
}

/// Of `glyphs` (each one's id and middle, the room), the one the ray from `from` along `way` (the
/// room) passes within `radius` (metres) of, ahead of `from`: of several, the one whose middle is
/// nearest the ray. Its id, and how far along the ray its middle is (metres).
fn glyph_on_ray<'a>(glyphs: impl Iterator<Item = (&'a str, [f64; 3])>, from: [f64; 3], way: [f64; 3], radius: f64) -> Option<(&'a str, f64)> {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let length = dot(way, way).sqrt();
    if !(length.is_finite() && length > 1e-12 && radius.is_finite() && radius > 0.0) {
        return None;
    }
    let way = way.map(|v| v / length);
    let mut best: Option<(&str, f64, f64)> = None;
    for (id, at) in glyphs {
        let to = [at[0] - from[0], at[1] - from[1], at[2] - from[2]];
        let along = dot(to, way);
        let off = (dot(to, to) - along * along).max(0.0).sqrt();
        if along.is_finite() && along > 0.0 && off <= radius && best.is_none_or(|(_, o, _)| off < o) {
            best = Some((id, off, along));
        }
    }
    best.map(|(id, _, along)| (id, along))
}

/// The places among `ats` (the design's units) of those standing: all of them up to `most`, else
/// the nearest the head, in their own order.
fn nearest_of(ats: impl Iterator<Item = [f64; 3]>, most: usize, transform: &Transform, head: Option<[f64; 3]>) -> Vec<usize> {
    let ats: Vec<[f64; 3]> = ats.collect();
    let mut all: Vec<usize> = (0..ats.len()).collect();
    if let Some(head) = head.filter(|_| ats.len() > most) {
        let far = |k: &usize| ats.get(*k).map_or(f64::INFINITY, |at| crate::between(transform.apply(*at), head));
        all.sort_by(|a, b| far(a).total_cmp(&far(b)));
        all.truncate(most);
        all.sort_unstable();
    }
    all.truncate(most);
    all
}

fn linear(c: egui::Color32) -> [f32; 3] {
    let l = egui::Rgba::from(c);
    [l.r(), l.g(), l.b()]
}

/// `p` lifted toward `head` by [`LIFT`].
fn lifted(p: [f64; 3], head: [f64; 3]) -> [f64; 3] {
    let away = crate::between(head, p);
    if away > LIFT { [0, 1, 2].map(|k| p[k] + (head[k] - p[k]) / away * LIFT) } else { p }
}

/// A line from `a` to `b` (the room) seen from `head`, lifted toward it.
fn segment(out: &mut Vec<Vertex>, a: [f64; 3], b: [f64; 3], head: [f64; 3], half: f64, colour: [f32; 3]) {
    let (a, b) = (lifted(a, head), lifted(b, head));
    let toward = [0, 1, 2].map(|k| head[k] - (a[k] + b[k]) * 0.5);
    marks::line(out, a, b, toward, half, colour);
}

/// The path `points` (the design's units) drawn wide in the room, at most [`CURVE_SEGMENTS`]
/// pieces (a longer one taken every so-many-th point).
fn path(out: &mut Vec<Vertex>, points: &[[f64; 3]], t: &Transform, head: [f64; 3], colour: [f32; 3]) {
    if points.len() < 2 {
        return;
    }
    let every = points.len().div_ceil(CURVE_SEGMENTS).max(1);
    let mut kept: Vec<[f64; 3]> = points.iter().step_by(every).map(|p| t.apply(*p)).collect();
    if let Some(last) = points.last()
        && !(points.len() - 1).is_multiple_of(every)
    {
        kept.push(t.apply(*last));
    }
    for w in kept.windows(2) {
        segment(out, w[0], w[1], head, solidcraft_vr::tune!(LIT_HALF_WIDTH), colour);
    }
}

/// The path `points` (the design's units) drawn dotted and thin in the room: dashes [`DASH`]
/// long, [`DASH_GAP`] apart along it, at most [`CURVE_SEGMENTS`] of them.
fn dotted(out: &mut Vec<Vertex>, points: &[[f64; 3]], t: &Transform, head: [f64; 3], colour: [f32; 3]) {
    let room: Vec<[f64; 3]> = points.iter().map(|p| t.apply(*p)).collect();
    let period = solidcraft_vr::tune!(DASH) + solidcraft_vr::tune!(DASH_GAP);
    let (mut walked, mut dashes) = (0.0, 0);
    for w in room.windows(2) {
        let (a, b) = (w[0], w[1]);
        let length = crate::between(a, b);
        if !(length.is_finite() && length > 1e-12) {
            continue;
        }
        let at = |d: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * d / length);
        // The dashes this piece meets, from the one it starts in.
        let mut k = (walked / period).floor();
        while dashes < CURVE_SEGMENTS {
            let from = k * period - walked;
            if from >= length {
                break;
            }
            let (s, e) = (from.max(0.0), (from + solidcraft_vr::tune!(DASH)).min(length));
            if e > s {
                segment(out, at(s), at(e), head, solidcraft_vr::tune!(LINE_HALF_WIDTH), colour);
                dashes += 1;
            }
            k += 1.0;
        }
        walked += length;
    }
}

/// Seen from `head`, at `at` (the room): the way toward the head, a level way across the line of
/// sight and the way up across it (each length 1), how far the head is, and `at` lifted toward
/// it. `None` with the head at `at`.
fn facing(at: [f64; 3], head: [f64; 3]) -> Option<([f64; 3], [f64; 3], [f64; 3], f64, [f64; 3])> {
    let away = crate::between(head, at);
    if !(away.is_finite() && away > 1e-6) {
        return None;
    }
    let toward = [0, 1, 2].map(|k| (head[k] - at[k]) / away);
    let level = [toward[2], 0.0, -toward[0]];
    let length = (level[0] * level[0] + level[2] * level[2]).sqrt();
    let across = if length > 1e-6 { level.map(|v| v / length) } else { [1.0, 0.0, 0.0] };
    let up = cross(toward, across);
    let middle = [0, 1, 2].map(|k| at[k] + toward[k] * LIFT.min(away * 0.5));
    Some((toward, across, up, away, middle))
}

/// A point's dot at `at` (the room) seen from `head`: a square turned toward the head, lifted
/// toward it, about as big to the eye near or far.
fn dot(out: &mut Vec<Vertex>, at: [f64; 3], head: [f64; 3], colour: [f32; 3]) {
    let Some((_, _, _, away, _)) = facing(at, head) else { return };
    let scale = solidcraft_vr::tune!(POINT_DOT_SCALE).clamp(0.1, 2.0);
    square(out, at, head, (away * DOT_PER_METRE).clamp(*DOT_HALF.start(), *DOT_HALF.end()) * scale, colour);
}

/// A square `half` either way of `at` (the room), turned toward `head` and lifted toward it.
fn square(out: &mut Vec<Vertex>, at: [f64; 3], head: [f64; 3], half: f64, colour: [f32; 3]) {
    let Some((toward, across, _, _, middle)) = facing(at, head) else { return };
    let (a, b) = ([0, 1, 2].map(|k| middle[k] - across[k] * half), [0, 1, 2].map(|k| middle[k] + across[k] * half));
    marks::line(out, a, b, toward, half, colour);
}

/// A ring of `radius` round `at` (the room), turned toward `head` and lifted toward it, in
/// [`RING_SEGMENTS`] pieces.
fn ring(out: &mut Vec<Vertex>, at: [f64; 3], head: [f64; 3], radius: f64, colour: [f32; 3]) {
    let Some((toward, across, up, _, middle)) = facing(at, head) else { return };
    let around = |k: usize| {
        let angle = std::f64::consts::TAU * k as f64 / RING_SEGMENTS as f64;
        let (s, c) = angle.sin_cos();
        [0, 1, 2].map(|i| middle[i] + (across[i] * c + up[i] * s) * radius)
    };
    for k in 0..RING_SEGMENTS {
        marks::line(out, around(k), around(k + 1), toward, solidcraft_vr::tune!(LINE_HALF_WIDTH), colour);
    }
}

/// The sketch's origin at `o` with its X and Y directions `x` and `y` (the design's units): an
/// arrow along each, [`ORIGIN_ARROW`] long in the room, lying in the sketch's plane, lifted toward
/// `head` off it, in `colours` (X's, then Y's, then the normal's); and a third along the plane's
/// normal (X × Y), see-through ([`ORIGIN_NORMAL_OPACITY`]), turned to face the head.
fn origin(out: &mut Vec<Vertex>, t: &Transform, head: [f64; 3], (o, x, y): ([f64; 3], [f64; 3], [f64; 3]), colours: [[f32; 3]; 3]) {
    let (length, head_length, half_width) =
        (solidcraft_vr::tune!(ORIGIN_ARROW), solidcraft_vr::tune!(ORIGIN_HEAD), solidcraft_vr::tune!(ORIGIN_HALF_WIDTH));
    let start = t.apply(o);
    let room_way = |d: [f64; 3]| {
        let tip = t.apply([0, 1, 2].map(|k| o[k] + d[k]));
        let way = [0, 1, 2].map(|k| tip[k] - start[k]);
        let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        (length.is_finite() && length > 1e-12).then(|| way.map(|v| v / length))
    };
    let (Some(x), Some(y)) = (room_way(x), room_way(y)) else { return };
    let normal = cross(x, y);
    let at = |from: [f64; 3], way: [f64; 3], by: f64| lifted([0, 1, 2].map(|k| from[k] + way[k] * by), head);
    for (way, colour) in [x, y].into_iter().zip(colours) {
        let tip = [0, 1, 2].map(|k| start[k] + way[k] * length);
        marks::line(out, lifted(start, head), lifted(tip, head), normal, half_width, colour);
        let side = cross(normal, way);
        for turn in [ORIGIN_SPREAD, -ORIGIN_SPREAD] {
            let (s, c) = turn.sin_cos();
            let back = [0, 1, 2].map(|k| -way[k] * c + side[k] * s);
            marks::line(out, lifted(tip, head), at(tip, back, head_length), normal, half_width, colour);
        }
    }
    // The normal's arrow, see-through, lying across the way to the head (its head opening in the
    // plane the arrow and the head make).
    let Some(way) = unit_vector(normal) else { return };
    let [r, g, b] = colours[2];
    let colour = [r, g, b, solidcraft_vr::tune!(ORIGIN_NORMAL_OPACITY).clamp(0.0, 1.0) as f32];
    // Shorter than the other two (`ORIGIN_NORMAL_SHARE`), with their head and width.
    let length = length * solidcraft_vr::tune!(ORIGIN_NORMAL_SHARE).clamp(0.05, 1.0);
    let tip = [0, 1, 2].map(|k| start[k] + way[k] * length);
    let toward = [0, 1, 2].map(|k| head[k] - start[k]);
    let Some(side) = unit_vector(cross(toward, way)) else { return };
    let face = cross(way, side);
    marks::line_rgba(out, start, tip, face, half_width, colour);
    for turn in [ORIGIN_SPREAD, -ORIGIN_SPREAD] {
        let (s, c) = turn.sin_cos();
        let back = [0, 1, 2].map(|k| tip[k] + (-way[k] * c + side[k] * s) * head_length);
        marks::line_rgba(out, tip, back, face, half_width, colour);
    }
}

/// The grab sphere (its middle `centre` in the room and its `radius`, metres) against the sketch's
/// plane through `o` with directions `x` and `y` (the design's units), lying in the plane and
/// lifted toward `head` off it, in `colour`: while the sphere cuts the plane, the ring of the cut
/// (its radius √(r² − d²), the middle `d` off the plane); and from [`CONTACT_REACH_RADII`] of its
/// radii off (at least [`CONTACT_REACH_LEAST`]) down into the plane, a shadow under its middle,
/// growing to [`SHADOW_HALF`] as it comes, with a thin line from it up to the sphere while the
/// sphere is off the plane.
fn contact(
    out: &mut Vec<Vertex>,
    t: &Transform,
    head: [f64; 3],
    (o, x, y): ([f64; 3], [f64; 3], [f64; 3]),
    (centre, radius): ([f64; 3], f64),
    colour: [f32; 3],
) {
    let start = t.apply(o);
    let room_way = |d: [f64; 3]| {
        let tip = t.apply([0, 1, 2].map(|k| o[k] + d[k]));
        unit_vector([0, 1, 2].map(|k| tip[k] - start[k]))
    };
    let (Some(u), Some(w)) = (room_way(x), room_way(y)) else { return };
    let Some(normal) = unit_vector(cross(u, w)) else { return };
    let Some(v) = unit_vector(cross(normal, u)) else { return };
    if !(radius.is_finite() && radius > 0.0) {
        return;
    }
    let off = (0..3).map(|k| (centre[k] - start[k]) * normal[k]).sum::<f64>();
    let foot = [0, 1, 2].map(|k| centre[k] - normal[k] * off);
    // The marks face the side of the plane the head is on.
    let side = (0..3).map(|k| (head[k] - foot[k]) * normal[k]).sum::<f64>();
    let facing = if side < 0.0 { normal.map(|n| -n) } else { normal };
    let half = solidcraft_vr::tune!(LINE_HALF_WIDTH);
    let reach = (radius * solidcraft_vr::tune!(CONTACT_REACH_RADII)).max(solidcraft_vr::tune!(CONTACT_REACH_LEAST));
    let Some((cut, near)) = meets(off, radius, reach) else { return };
    // The shadow: nothing at the reach, its full size from the plane's touch on.
    let shadow = solidcraft_vr::tune!(SHADOW_HALF) * near;
    if shadow > 0.0 {
        let a = [0, 1, 2].map(|k| foot[k] - u[k] * shadow);
        let b = [0, 1, 2].map(|k| foot[k] + u[k] * shadow);
        marks::line(out, lifted(a, head), lifted(b, head), facing, shadow, colour);
    }
    let Some(cut) = cut else {
        // Up from the shadow to the sphere's nearest point.
        let toward = if off < 0.0 { -1.0 } else { 1.0 };
        let bottom = [0, 1, 2].map(|k| centre[k] - normal[k] * toward * radius);
        segment(out, foot, bottom, head, half, colour);
        return;
    };
    // The ring where the sphere cuts the plane.
    let around = |k: usize| {
        let (s, c) = (std::f64::consts::TAU * k as f64 / CONTACT_SEGMENTS as f64).sin_cos();
        lifted([0, 1, 2].map(|i| foot[i] + (u[i] * c + v[i] * s) * cut), head)
    };
    for k in 0..CONTACT_SEGMENTS {
        marks::line(out, around(k), around(k + 1), facing, half, colour);
    }
}

/// A sphere of `radius` whose middle is `off` from a plane (either side), against it: `None`
/// farther than `reach` off it; else the radius of the circle it cuts the plane in (`None` while
/// it is clear of the plane) and how near it has come, 0 at the reach to 1 from the touch on.
fn meets(off: f64, radius: f64, reach: f64) -> Option<(Option<f64>, f64)> {
    let gap = off.abs() - radius;
    if !(gap.is_finite() && reach.is_finite() && reach > 0.0 && gap < reach) {
        return None;
    }
    let near = (1.0 - gap.max(0.0) / reach).clamp(0.0, 1.0);
    let cut = (gap <= 0.0).then(|| (radius * radius - off * off).max(0.0).sqrt());
    Some((cut, near))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `v` made 1 long, or `None` where it has no length.
fn unit_vector(v: [f64; 3]) -> Option<[f64; 3]> {
    let length = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    (length.is_finite() && length > 1e-12).then(|| v.map(|x| x / length))
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_ui_egui::scenario::Harness;

    const PRESSED: Button = Button { down: true, pressed: true, released: false };
    const DOWN: Button = Button { down: true, pressed: false, released: false };
    const UP: Button = Button { down: false, pressed: false, released: false };

    /// The model at real size: a millimetre of it a millimetre of the room.
    const PLACED: Transform = Transform::MILLIMETRES;

    /// The grab sphere's radius in the room (metres): 2 mm of the model.
    const RADIUS: f64 = 0.002;

    /// Where the design's point `p` (millimetres) stands in the room.
    fn room(p: [f64; 3]) -> [f64; 3] {
        PLACED.apply(p)
    }

    /// A sketch open on XY with a line from (0, 0) to (20, 0).
    fn sketched() -> Harness {
        let mut h = Harness::new();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.settle();
        h.app.run("sketch.line", json!({"points":[[0,0],[20,0]]})).unwrap();
        h.settle();
        h
    }

    /// Hands at rest, the left trigger held all the way for the Dimension tool as `dimension` says
    /// and the left stick at `stick`.
    fn hands(dimension: bool, stick: f32) -> [HandInput; 2] {
        let trigger = if dimension { 1.0 } else { 0.0 };
        [HandInput { trigger, stick: [0.0, stick], ..HandInput::NONE }, HandInput::NONE]
    }

    /// What the grab sphere's worker answers for the ball at `at` (the room) as `edit` asks it
    /// (`grab_sphere`'s question for the sketch): the body corner or edge under it, with the
    /// design and the ball it was asked for; numbered `serial`.
    fn answered(edit: &SketchEdit, h: &Harness, at: [f64; 3], serial: u64) -> crate::grab_sphere::SketchAnswer {
        let (world, bodies) = solidcraft_ui_egui::vr_grab::touchable(&h.app);
        let (centre, radius) = (PLACED.to_model(at), RADIUS / PLACED.scale);
        let held = edit.on.as_ref().and_then(On::touched_model);
        let on = edit::model_under_in(&world, &bodies, centre, radius, held.as_ref());
        crate::grab_sphere::SketchAnswer { design: (h.app.session.uid, h.app.session.revision), centre, radius, on, serial }
    }

    /// One frame with the ball at `at` (the room) and the hands as given, the head well back; the
    /// grab sphere's worker has answered for where the ball is.
    fn frame(edit: &mut SketchEdit, h: &mut Harness, at: [f64; 3], hands: &[HandInput; 2], now: f64) {
        frame_with(edit, h, at, hands, now, edit::Choice::One, 0);
    }

    /// The same frame with the sphere choosing as `choice` and the snapping's centre at `centre`.
    fn frame_with(edit: &mut SketchEdit, h: &mut Harness, at: [f64; 3], hands: &[HandInput; 2], now: f64, choice: edit::Choice, centre: i32) {
        let model = Some(answered(edit, h, at, (now * 1000.0) as u64));
        frame_answered(edit, h, at, hands, now, choice, centre, model);
    }

    /// The same frame with `model` as the worker's last answer (`None`: none yet).
    #[allow(clippy::too_many_arguments)]
    fn frame_answered(
        edit: &mut SketchEdit,
        h: &mut Harness,
        at: [f64; 3],
        hands: &[HandInput; 2],
        now: f64,
        choice: edit::Choice,
        centre: i32,
        model: Option<crate::grab_sphere::SketchAnswer>,
    ) {
        let head = room([10.0, 0.0, 400.0]);
        let step = Step {
            ball: Some((at, RADIUS)),
            ray: None,
            transform: Some(&PLACED),
            hands,
            free: true,
            head: Some(head),
            now,
            choice,
            centre,
            busy: false,
            left_on_panel: false,
            model,
            aim: None,
            pointer: None,
            dimension_key: None,
            speech: false,
            voiced: false,
        };
        edit.step(&mut h.app, step);
    }

    /// The right grip this frame, `add` with the left one held.
    fn grip(edit: &mut SketchEdit, h: &mut Harness, button: Button, at: [f64; 3], add: bool) -> Button {
        let mut b = button;
        edit.take_right_grip(&mut h.app, &mut b, Some(at), add, true);
        b
    }

    /// The length of the open sketch's line, as the design holds it.
    fn line_length(h: &Harness) -> f64 {
        let sid = h.app.session.active_sketch.unwrap();
        let sk = h.app.session.doc.sketch(sid).unwrap();
        let c = sk.curves.iter().find(|c| matches!(c.kind, solidcraft_engine::sketch::CurveKind::Line { .. })).unwrap();
        let (a, b) = c.kind.ends().unwrap();
        let (a, b) = (sk.point(a).unwrap(), sk.point(b).unwrap());
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
    }

    /// The sphere on the line's end, the right grip pressed and moved: the end follows the hand,
    /// the grip is this module's (no model grab) and the left trigger is the snap meanwhile (its
    /// Select selects nothing); let go, the drag ends in one undo step. Pressed and let go without
    /// moving, it selects.
    #[test]
    fn the_right_grip_drags_a_point_and_selects_one_left_still() {
        let mut h = sketched();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let end = room([20.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, end, &still, 0.0);
        assert_eq!(edit.json()["on"]["kind"], "point", "{}", edit.json());
        assert!(edit.touching());
        // Pressed and let go where it is: selected.
        assert_eq!(grip(&mut edit, &mut h, PRESSED, end, false), UP, "the press is this module's");
        frame(&mut edit, &mut h, end, &still, 0.01);
        grip(&mut edit, &mut h, UP, end, false);
        assert_eq!(edit.json()["last"], "selected");
        assert_eq!(h.app.session.selection.len(), 1);
        // Pressed and moved: dragged, from where the hand is once it moved past the start.
        let depth = h.app.session.undo.len();
        frame(&mut edit, &mut h, end, &still, 0.02);
        grip(&mut edit, &mut h, PRESSED, end, false);
        frame(&mut edit, &mut h, room([20.0, 12.5, 0.0]), &still, 0.03);
        assert!(edit.live(), "past the start: {}", edit.json());
        assert_eq!(edit.modifier(), Some(OTHER));
        let mut left = PRESSED;
        edit.take_left_select(&mut left, false, false);
        assert_eq!(left, UP, "the left trigger is the snap while it drags: its Select selects nothing");
        let mut free = SketchEdit::default();
        let mut left = PRESSED;
        free.take_left_select(&mut left, false, false);
        assert_eq!(left, PRESSED, "with the sphere on nothing the left Select is left as read");
        grip(&mut edit, &mut h, DOWN, room([20.0, 12.5, 0.0]), false);
        frame(&mut edit, &mut h, room([24.0, 15.5, 0.0]), &still, 0.04);
        grip(&mut edit, &mut h, UP, room([24.0, 15.5, 0.0]), false);
        assert_eq!(edit.json()["last"], "dragged");
        assert!((line_length(&h) - (24.0f64.powi(2) + 3.0f64.powi(2)).sqrt()).abs() < 1e-6, "{}", line_length(&h));
        assert_eq!(h.app.session.undo.len(), depth + 1);
        // On nothing the grip is left as read: the model's grab.
        frame(&mut edit, &mut h, room([10.0, 30.0, 0.0]), &still, 0.05);
        assert_eq!(grip(&mut edit, &mut h, PRESSED, room([10.0, 30.0, 0.0]), false), PRESSED);
    }

    /// Whatever is alone in the sphere is taken at every size: the line off its ends (so it can
    /// be dimensioned with the smallest sphere), its end, the closed shape it is over. With the
    /// line and its end both in it, the sphere is on the end at every size, and a press takes: at
    /// the smallest the end alone; at the next the end and the line together (both lit while it
    /// hovers), in place of what was selected, and on the rectangle's corner the corner with its
    /// sides' whole chain; at the largest, on the rectangle's corner, the corner, its two sides and
    /// the rectangle, added with the left grip held.
    #[test]
    fn the_spheres_size_says_what_a_press_takes() {
        use edit::Choice::{Everything, One, PointsAndCurves};
        use solidcraft_engine::Sel;
        let mut h = sketched();
        h.app.run("sketch.rectangle.two_point", json!({"p0":[40,0],"p1":[100,60]})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        // Clear of the relations' glyphs, which the sphere takes at every size.
        let (on_line, end, inside) = (room([14.0, 0.5, 0.0]), room([20.0, 0.5, 0.0]), room([85.0, 45.0, 0.5]));
        let mut now = 0.0;
        let mut on = |edit: &mut SketchEdit, h: &mut Harness, at: [f64; 3], choice: edit::Choice| {
            now += 0.01;
            frame_with(edit, h, at, &still, now, choice, 0);
            edit.json()["on"]["kind"].as_str().map(str::to_owned)
        };
        let together = |edit: &SketchEdit| edit.json()["together"].as_array().map_or(0, Vec::len);
        for choice in [One, PointsAndCurves, Everything] {
            assert_eq!(on(&mut edit, &mut h, on_line, choice).as_deref(), Some("curve"), "the line alone: {choice:?}");
            assert_eq!(together(&edit), 0, "{choice:?}");
            assert_eq!(on(&mut edit, &mut h, end, choice).as_deref(), Some("point"), "its end: {choice:?}");
            assert_eq!(on(&mut edit, &mut h, inside, choice).as_deref(), Some("profile"), "the closed shape alone: {choice:?}");
            assert_eq!(together(&edit), 0, "{choice:?}");
        }
        // The closed shape alone is taken whole: the window's profile, its four sides and its four
        // corners.
        grip(&mut edit, &mut h, PRESSED, inside, false);
        on(&mut edit, &mut h, inside, Everything);
        grip(&mut edit, &mut h, UP, inside, false);
        let selection = &h.app.session.selection;
        assert_eq!(selection.len(), 9, "{selection:?}");
        assert_eq!(selection.iter().filter(|s| matches!(s, Sel::Profile { .. })).count(), 1, "{selection:?}");
        // 1.5 mm short of the end along the line, the 2 mm ball holds both: the smallest takes the
        // end alone, the next both, lit.
        let both = room([18.5, 0.3, 0.0]);
        assert_eq!(on(&mut edit, &mut h, both, One).as_deref(), Some("point"), "the point first");
        assert_eq!((together(&edit), edit.together.len()), (0, 0), "one thing a press");
        assert_eq!(on(&mut edit, &mut h, both, PointsAndCurves).as_deref(), Some("point"), "on the same one at every size");
        assert_eq!((together(&edit), edit.together.len()), (2, 2), "the line and its end, lit: {}", edit.json());
        grip(&mut edit, &mut h, PRESSED, both, false);
        on(&mut edit, &mut h, both, PointsAndCurves);
        grip(&mut edit, &mut h, UP, both, false);
        assert_eq!(edit.json()["last"], "selected");
        assert_eq!(h.app.session.selection.len(), 2, "{:?}", h.app.session.selection);
        assert!(!h.app.session.selection.iter().any(|s| matches!(s, Sel::Profile { .. })), "the shape selected before is replaced");
        // On the rectangle's corner at the next size: the corner and the whole chain of its sides
        // (all four, joined end to end), lit whole, no shape. At the largest: the corner, its two
        // sides and the rectangle, its loop lit with them; added with the left grip held (the
        // rectangle whole: all four sides and corners), the line and its end kept.
        let corner = room([40.5, 0.5, 0.0]);
        on(&mut edit, &mut h, corner, PointsAndCurves);
        assert_eq!(together(&edit), 5, "the next size: the corner and its chain, no shape: {}", edit.json());
        assert_eq!(edit.together.len(), 5, "all of it lit");
        on(&mut edit, &mut h, corner, Everything);
        assert_eq!(together(&edit), 4, "{}", edit.json());
        assert_eq!(edit.together.len(), 4, "its loop, its sides and its corner");
        assert!(edit.together[0].len() > 4, "the loop first, round the whole rectangle: {:?}", edit.together[0]);
        grip(&mut edit, &mut h, PRESSED, corner, true);
        on(&mut edit, &mut h, corner, Everything);
        grip(&mut edit, &mut h, UP, corner, true);
        assert_eq!(edit.json()["last"], "added");
        assert_eq!(h.app.session.selection.len(), 11, "{:?}", h.app.session.selection);
        assert!(h.app.session.selection.iter().any(|s| matches!(s, Sel::Profile { .. })));
        // Tapped again, all of it selected: the rectangle goes, the line and its end stay.
        grip(&mut edit, &mut h, PRESSED, corner, true);
        on(&mut edit, &mut h, corner, Everything);
        grip(&mut edit, &mut h, UP, corner, true);
        assert_eq!(edit.json()["last"], "deselected");
        assert_eq!(h.app.session.selection.len(), 2, "{:?}", h.app.session.selection);
        // Some of it selected (the corner, at the smallest size): a tap takes all of it again.
        on(&mut edit, &mut h, corner, One);
        grip(&mut edit, &mut h, PRESSED, corner, true);
        on(&mut edit, &mut h, corner, One);
        grip(&mut edit, &mut h, UP, corner, true);
        assert_eq!(h.app.session.selection.len(), 3, "{:?}", h.app.session.selection);
        on(&mut edit, &mut h, corner, Everything);
        grip(&mut edit, &mut h, PRESSED, corner, true);
        on(&mut edit, &mut h, corner, Everything);
        grip(&mut edit, &mut h, UP, corner, true);
        assert_eq!(edit.json()["last"], "added");
        assert_eq!(h.app.session.selection.len(), 11, "{:?}", h.app.session.selection);
    }

    /// The left trigger held snaps a dragged point to the grid, a tick at each step it takes, and
    /// the snapping's centre moves the grid a power of ten: 1 mm at the centre's middle, 10 mm one
    /// up.
    #[test]
    fn the_left_trigger_snaps_a_dragged_point_to_the_centres_grid() {
        let mut h = sketched();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let mut snapping = hands(false, 0.0);
        snapping[OTHER].trigger = 1.0;
        let end = room([20.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, end, &still, 0.0);
        grip(&mut edit, &mut h, PRESSED, end, false);
        frame(&mut edit, &mut h, room([20.0, 12.5, 0.0]), &still, 0.01);
        assert!(edit.live(), "{}", edit.json());
        let to = |edit: &SketchEdit| {
            let to = edit.json()["press"]["to"].clone();
            (to[0].as_f64().unwrap(), to[1].as_f64().unwrap())
        };
        frame(&mut edit, &mut h, room([23.3, 14.2, 0.0]), &snapping, 0.02);
        let (x, y) = to(&edit);
        assert!((x - x.round()).abs() < 1e-9 && (y - y.round()).abs() < 1e-9, "on the 1 mm grid: {x}, {y}");
        assert_eq!(edit.json()["press"]["snap"], true);
        edit.felt();
        frame(&mut edit, &mut h, room([25.4, 14.2, 0.0]), &snapping, 0.03);
        assert_eq!(edit.felt().0, Some(STEPPED), "a tick as it takes the next line");
        frame(&mut edit, &mut h, room([25.45, 14.2, 0.0]), &snapping, 0.04);
        assert_eq!(edit.felt().0, None, "none while it stays on its line");
        frame_with(&mut edit, &mut h, room([33.0, 28.0, 0.0]), &snapping, 0.05, edit::Choice::One, 1);
        let (x, y) = to(&edit);
        assert!((x / 10.0 - (x / 10.0).round()).abs() < 1e-9 && (y / 10.0 - (y / 10.0).round()).abs() < 1e-9, "on the 10 mm grid: {x}, {y}");
        assert_eq!(edit.json()["press"]["step"], 10.0);
        grip(&mut edit, &mut h, UP, room([33.0, 28.0, 0.0]), false);
    }

    /// A tap of the right grip alone on a line selects it, and the relations one line takes are on
    /// offer (the right stick's list); a second tap takes it out again, and a third selects it.
    /// With two selected (the second added with the left grip), a tap on one, with the left grip
    /// or without, takes only that one out.
    #[test]
    fn a_tap_selects_one_element_and_a_second_tap_takes_it_out() {
        use solidcraft_engine::Sel;
        use solidcraft_ui_egui::vr_sketch_draw::relations;
        let mut h = sketched();
        h.app.run("sketch.line", json!({"points":[[30,40],[50,45]]})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let mut now = 0.0;
        let mut tap = |edit: &mut SketchEdit, h: &mut Harness, at: [f64; 3], add: bool| {
            now += 0.01;
            frame(edit, h, at, &still, now);
            grip(edit, h, PRESSED, at, add);
            frame(edit, h, at, &still, now + 0.005);
            grip(edit, h, UP, at, add);
            edit.felt().0
        };
        let (first, second) = (room([10.0, 0.5, 0.0]), room([40.0, 42.8, 0.0]));
        assert_eq!(tap(&mut edit, &mut h, second, false), Some(Pulse::TICK));
        assert_eq!(edit.json()["last"], "selected");
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::SketchCurve { .. }]), "{:?}", h.app.session.selection);
        let offered = relations(&h.app);
        assert!(offered.contains(&"sketch.constraint.horizontal_vertical") && offered.contains(&"sketch.constraint.fix"), "{offered:?}");
        assert_eq!(tap(&mut edit, &mut h, second, false), Some(Pulse::TICK), "a tick as it goes");
        assert_eq!(edit.json()["last"], "deselected");
        assert!(h.app.session.selection.is_empty() && relations(&h.app).is_empty());
        tap(&mut edit, &mut h, second, false);
        assert_eq!(h.app.session.selection.len(), 1, "tap, tap, tap: selected again");
        // The first line added with the left grip: a tap on the second takes only that one out.
        tap(&mut edit, &mut h, first, true);
        assert_eq!((edit.json()["last"].as_str(), h.app.session.selection.len()), (Some("added"), 2));
        tap(&mut edit, &mut h, second, true);
        assert_eq!(edit.json()["last"], "deselected");
        let sk = h.app.session.doc.sketch(h.app.session.active_sketch.unwrap()).unwrap();
        let line = sk.curves.first().unwrap().id.clone();
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::SketchCurve { id, .. }] if *id == line), "{:?}", h.app.session.selection);
        // Without the left grip a tap on another replaces the selection; on one of two selected, it
        // takes only that one out.
        tap(&mut edit, &mut h, second, false);
        assert_eq!(h.app.session.selection.len(), 1, "in place of the first");
        tap(&mut edit, &mut h, first, true);
        assert_eq!(h.app.session.selection.len(), 2);
        tap(&mut edit, &mut h, first, false);
        assert_eq!(edit.json()["last"], "deselected");
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::SketchCurve { id, .. }] if *id != line), "{:?}", h.app.session.selection);
    }

    /// A grab of the right grip alone that drags a line leaves it selected (alone, in place of what
    /// was), and a drag of what is selected keeps it selected: a drag deselects nothing.
    #[test]
    fn a_drag_selects_what_it_grabbed_and_keeps_it_selected() {
        use solidcraft_engine::Sel;
        let mut h = sketched();
        h.app.run("sketch.line", json!({"points":[[30,40],[50,45]]})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let first = room([10.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, first, &still, 0.0);
        grip(&mut edit, &mut h, PRESSED, first, false);
        frame(&mut edit, &mut h, first, &still, 0.01);
        grip(&mut edit, &mut h, UP, first, false);
        assert_eq!(h.app.session.selection.len(), 1);
        let drag = |edit: &mut SketchEdit, h: &mut Harness, from: [f64; 3], to: [f64; 3], now: f64| {
            frame(edit, h, room(from), &still, now);
            grip(edit, h, PRESSED, room(from), false);
            frame(edit, h, room([from[0], from[1] + 12.0, 0.0]), &still, now + 0.01);
            assert!(edit.live(), "{}", edit.json());
            grip(edit, h, DOWN, room(to), false);
            frame(edit, h, room(to), &still, now + 0.02);
            grip(edit, h, UP, room(to), false);
            assert_eq!(edit.json()["last"], "dragged");
        };
        let second = |h: &Harness| {
            let sk = h.app.session.doc.sketch(h.app.session.active_sketch.unwrap()).unwrap();
            sk.curves.last().unwrap().id.clone()
        };
        drag(&mut edit, &mut h, [40.0, 42.8, 0.0], [40.0, 56.8, 0.0], 0.1);
        let line = second(&h);
        assert!(
            matches!(h.app.session.selection.as_slice(), [Sel::SketchCurve { id, .. }] if *id == line),
            "grabbed and dragged: selected, alone: {:?}",
            h.app.session.selection
        );
        // Moved up 2 (the hand's way after the drag began): dragged again, it stays selected.
        drag(&mut edit, &mut h, [40.0, 44.8, 0.0], [40.0, 58.8, 0.0], 0.2);
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::SketchCurve { id, .. }] if *id == line), "{:?}", h.app.session.selection);
    }

    /// Pressed with the left grip held and dragged, what the sphere is on joins the selection and
    /// all of it moves together: the other end of a free line, selected before, goes with the end
    /// dragged.
    #[test]
    fn a_drag_begun_with_the_left_grip_held_moves_the_whole_selection() {
        let mut h = sketched();
        h.app.run("sketch.line", json!({"points":[[30,40],[50,40]]})).unwrap();
        h.settle();
        let free_line = |h: &Harness| {
            let sk = h.app.session.doc.sketch(h.app.session.active_sketch.unwrap()).unwrap();
            let ends: Vec<_> = sk.curves.iter().filter_map(|c| c.kind.ends()).map(|(a, b)| (sk.point(a).unwrap(), sk.point(b).unwrap())).collect();
            ends[1]
        };
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let (start, end) = (room([30.0, 40.5, 0.0]), room([50.0, 40.5, 0.0]));
        frame(&mut edit, &mut h, start, &still, 0.0);
        grip(&mut edit, &mut h, PRESSED, start, false);
        frame(&mut edit, &mut h, start, &still, 0.01);
        grip(&mut edit, &mut h, UP, start, false);
        assert_eq!(h.app.session.selection.len(), 1);
        frame(&mut edit, &mut h, end, &still, 0.02);
        grip(&mut edit, &mut h, PRESSED, end, true);
        frame(&mut edit, &mut h, room([50.0, 52.5, 0.0]), &still, 0.03);
        assert!(edit.live(), "{}", edit.json());
        assert_eq!(h.app.session.selection.len(), 2, "it joined the selection");
        grip(&mut edit, &mut h, DOWN, room([50.0, 52.5, 0.0]), true);
        frame(&mut edit, &mut h, room([50.0, 62.5, 0.0]), &still, 0.04);
        grip(&mut edit, &mut h, UP, room([50.0, 62.5, 0.0]), true);
        let (a, b) = free_line(&h);
        assert!((a.y - 50.0).abs() < 1e-6 && (b.y - 50.0).abs() < 1e-6 && (b.x - a.x - 20.0).abs() < 1e-6, "both ends moved together: {a:?} {b:?}");
        assert_eq!(h.app.session.selection.len(), 2, "still selected");
        // Pressed again without the left grip on an end already selected: all of it moves, the
        // selection as it was.
        let start = room([30.0, 50.5, 0.0]);
        frame(&mut edit, &mut h, start, &still, 0.05);
        grip(&mut edit, &mut h, PRESSED, start, false);
        frame(&mut edit, &mut h, room([30.0, 62.5, 0.0]), &still, 0.06);
        assert!(edit.live(), "{}", edit.json());
        grip(&mut edit, &mut h, DOWN, room([30.0, 62.5, 0.0]), false);
        frame(&mut edit, &mut h, room([30.0, 72.5, 0.0]), &still, 0.07);
        grip(&mut edit, &mut h, UP, room([30.0, 72.5, 0.0]), false);
        let (a, b) = free_line(&h);
        assert!((a.y - 60.0).abs() < 1e-6 && (b.y - 60.0).abs() < 1e-6 && (b.x - a.x - 20.0).abs() < 1e-6, "both ends again: {a:?} {b:?}");
        assert_eq!(h.app.session.selection.len(), 2, "the selection as it was");
    }

    /// A press at the sphere's next size on what is not selected, without the left grip, makes
    /// what it takes the selection (a line and its end, in place of another line's end) and drags
    /// all of it: the line moves whole, the other stays.
    #[test]
    fn a_drag_at_the_next_size_moves_what_the_press_takes() {
        let mut h = sketched();
        h.app.run("sketch.line", json!({"points":[[30,40],[50,40]]})).unwrap();
        h.app.run("sketch.line", json!({"points":[[30,70],[50,70]]})).unwrap();
        h.settle();
        let ends = |h: &Harness| {
            let sk = h.app.session.doc.sketch(h.app.session.active_sketch.unwrap()).unwrap();
            sk.curves.iter().filter_map(|c| c.kind.ends()).map(|(a, b)| (sk.point(a).unwrap(), sk.point(b).unwrap())).collect::<Vec<_>>()
        };
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let other = room([30.0, 70.5, 0.0]);
        frame(&mut edit, &mut h, other, &still, 0.0);
        grip(&mut edit, &mut h, PRESSED, other, false);
        frame(&mut edit, &mut h, other, &still, 0.01);
        grip(&mut edit, &mut h, UP, other, false);
        assert_eq!(h.app.session.selection.len(), 1);
        // 1.5 mm short of the first line's end along it: the end and the line.
        let both = room([48.5, 40.3, 0.0]);
        let next =
            |edit: &mut SketchEdit, h: &mut Harness, at: [f64; 3], now: f64| frame_with(edit, h, at, &still, now, edit::Choice::PointsAndCurves, 0);
        next(&mut edit, &mut h, both, 0.02);
        grip(&mut edit, &mut h, PRESSED, both, false);
        next(&mut edit, &mut h, room([48.5, 52.3, 0.0]), 0.03);
        assert!(edit.live(), "{}", edit.json());
        assert_eq!(h.app.session.selection.len(), 2, "the line and its end, in place of the other's end: {:?}", h.app.session.selection);
        grip(&mut edit, &mut h, DOWN, room([48.5, 52.3, 0.0]), false);
        next(&mut edit, &mut h, room([48.5, 62.3, 0.0]), 0.04);
        grip(&mut edit, &mut h, UP, room([48.5, 62.3, 0.0]), false);
        let lines = ends(&h);
        let ((a, b), (c, d)) = (lines[1], lines[2]);
        assert!((a.y - 50.0).abs() < 1e-6 && (b.y - 50.0).abs() < 1e-6 && (b.x - a.x - 20.0).abs() < 1e-6, "the line moved whole: {a:?} {b:?}");
        assert!((c.y - 70.0).abs() < 1e-9 && (d.y - 70.0).abs() < 1e-9, "the other stayed: {c:?} {d:?}");
    }

    /// The left trigger held snaps a curve dragged (and what is selected with it) by whole steps
    /// from where the hand took hold, a tick in the right hand at each step.
    #[test]
    fn the_left_trigger_snaps_a_dragged_curve_by_whole_steps() {
        let mut h = sketched();
        h.app.run("sketch.line", json!({"points":[[30,40],[50,40]]})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let mut snapping = hands(false, 0.0);
        snapping[OTHER].trigger = 1.0;
        let middle = room([40.0, 40.5, 0.0]);
        frame(&mut edit, &mut h, middle, &still, 0.0);
        assert_eq!(edit.json()["on"]["kind"], "curve");
        grip(&mut edit, &mut h, PRESSED, middle, false);
        frame(&mut edit, &mut h, room([40.0, 52.5, 0.0]), &still, 0.01);
        assert!(edit.live(), "{}", edit.json());
        frame(&mut edit, &mut h, room([43.3, 54.2, 0.0]), &snapping, 0.02);
        let to = edit.json()["press"]["to"].clone();
        let (x, y) = (to[0].as_f64().unwrap(), to[1].as_f64().unwrap());
        assert!((x - 43.0).abs() < 1e-9 && (y - 42.0).abs() < 1e-9, "3 and 2 whole steps from where it took hold, (40, 40): {x}, {y}");
        assert!(edit.readout_board().is_some_and(|(_, words)| words.contains('3')), "how far it went: {:?}", edit.readout_board());
        edit.felt();
        frame(&mut edit, &mut h, room([44.6, 54.2, 0.0]), &snapping, 0.03);
        assert_eq!(edit.felt().0, Some(STEPPED), "a tick at the next step");
        frame(&mut edit, &mut h, room([44.7, 54.2, 0.0]), &snapping, 0.04);
        assert_eq!(edit.felt().0, None, "none within the step");
        grip(&mut edit, &mut h, UP, room([44.7, 54.2, 0.0]), false);
        let sk = h.app.session.doc.sketch(h.app.session.active_sketch.unwrap()).unwrap();
        let (a, b) = sk.curves.iter().filter_map(|c| c.kind.ends()).map(|(a, b)| (sk.point(a).unwrap(), sk.point(b).unwrap())).nth(1).unwrap();
        assert!(
            (a.x - 35.0).abs() < 1e-6 && (a.y - 42.0).abs() < 1e-6 && (b.x - 55.0).abs() < 1e-6 && (b.y - 42.0).abs() < 1e-6,
            "moved by (5, 2): {a:?} {b:?}"
        );
    }

    /// Hands at rest, the right one's grip turned `degrees` about the room's Z (the sketch's
    /// normal here), the left trigger held to snap or not.
    fn twisted(degrees: f64, snap: bool) -> [HandInput; 2] {
        let mut hands = hands(false, 0.0);
        let (s, c) = (degrees.to_radians() * 0.5).sin_cos();
        hands[HAND].grip = Some(solidcraft_xr::view::Pose { position: [0.0; 3], orientation: [0.0, 0.0, s, c] });
        hands[OTHER].trigger = if snap { 1.0 } else { 0.0 };
        hands
    }

    /// The open sketch's points (the design's units) by where they were: the lines' ends.
    fn line_ends(h: &Harness, first: usize) -> Vec<[f64; 2]> {
        let sk = h.app.session.doc.sketch(h.app.session.active_sketch.unwrap()).unwrap();
        sk.curves
            .iter()
            .skip(first)
            .filter_map(|c| c.kind.ends())
            .flat_map(|(a, b)| [a, b])
            .map(|q| sk.point(q).unwrap())
            .map(|p| [p.x, p.y])
            .collect()
    }

    /// `p` turned `degrees` counter-clockwise about `o`.
    fn turned_about(p: [f64; 2], o: [f64; 2], degrees: f64) -> [f64; 2] {
        let (s, c) = degrees.to_radians().sin_cos();
        let (x, y) = (p[0] - o[0], p[1] - o[1]);
        [o[0] + x * c - y * s, o[1] + x * s + y * c]
    }

    /// Dragging a selection by one of its lines, the right hand turning about the sketch's normal
    /// turns it with the move, about where the sphere took hold of the line: nothing within the
    /// 8° dead zone, then the twist past it (no jump), 12° for a 20° twist. The left trigger snaps
    /// the turn to whole degrees, a tick in the right hand at each; let go, all of it is one undo
    /// step.
    #[test]
    fn twisting_the_right_hand_turns_what_it_drags_past_a_dead_zone() {
        let mut h = sketched();
        h.app.run("sketch.line", json!({"points":[[30,40],[50,45],[45,60]]})).unwrap();
        h.settle();
        let sk = h.app.session.doc.sketch(h.app.session.active_sketch.unwrap()).unwrap();
        let lines: Vec<On> = sk
            .curves
            .iter()
            .skip(1)
            .filter_map(|c| {
                let (a, b) = c.kind.ends()?;
                let (a, b) = (sk.point(a)?, sk.point(b)?);
                Some(On::Curve { id: c.id.clone(), straight: true, at: [(a.x + b.x) * 0.5, (a.y + b.y) * 0.5, 0.0] })
            })
            .collect();
        assert_eq!(lines.len(), 2);
        edit::select_together(&mut h.app, &lines, false);
        let before = line_ends(&h, 1);
        let mut edit = SketchEdit::default();
        let depth = h.app.session.undo.len();
        let pressed = room([40.0, 43.0, 0.0]);
        frame(&mut edit, &mut h, pressed, &twisted(0.0, false), 0.0);
        assert_eq!(edit.json()["on"]["kind"], "curve");
        let on = edit.json()["on"]["at"].clone();
        let took = [on[0].as_f64().unwrap(), on[1].as_f64().unwrap()];
        grip(&mut edit, &mut h, PRESSED, pressed, false);
        frame(&mut edit, &mut h, room([40.0, 55.0, 0.0]), &twisted(0.0, false), 0.01);
        assert!(edit.live(), "{}", edit.json());
        // Moved by (5, 5), the hand turned 5°: within the dead zone, nothing turns.
        let there = room([45.0, 60.0, 0.0]);
        frame(&mut edit, &mut h, there, &twisted(5.0, false), 0.02);
        assert_eq!((edit.json()["press"]["turning"].as_bool(), edit.json()["press"]["turned"].as_f64()), (Some(false), Some(0.0)), "{}", edit.json());
        let moved: Vec<[f64; 2]> = before.iter().map(|p| [p[0] + 5.0, p[1] + 5.0]).collect();
        for (p, want) in line_ends(&h, 1).iter().zip(&moved) {
            assert!((p[0] - want[0]).abs() < 1e-6 && (p[1] - want[1]).abs() < 1e-6, "moved only: {p:?} {want:?}");
        }
        // Turned 20°: 12° past the dead zone, about where the sphere took hold (moved with it).
        frame(&mut edit, &mut h, there, &twisted(20.0, false), 0.03);
        let pivot = [took[0] + 5.0, took[1] + 5.0];
        assert!((edit.json()["press"]["turned"].as_f64().unwrap() - 12.0).abs() < 1e-6, "{}", edit.json());
        for (p, want) in line_ends(&h, 1).iter().zip(&moved) {
            let want = turned_about(*want, pivot, 12.0);
            assert!((p[0] - want[0]).abs() < 1e-6 && (p[1] - want[1]).abs() < 1e-6, "turned: {p:?} {want:?}");
        }
        assert!(edit.readout_board().is_some_and(|(_, words)| words.contains("12°")), "{:?}", edit.readout_board());
        // The left trigger: the turn on whole degrees, a tick at each.
        frame(&mut edit, &mut h, there, &twisted(25.4, true), 0.04);
        assert!((edit.json()["press"]["turned"].as_f64().unwrap() - 17.0).abs() < 1e-6, "{}", edit.json());
        edit.felt();
        frame(&mut edit, &mut h, there, &twisted(26.6, true), 0.05);
        assert_eq!(edit.felt().0, Some(STEPPED), "a tick at the next degree");
        assert!((edit.json()["press"]["turned"].as_f64().unwrap() - 19.0).abs() < 1e-6, "{}", edit.json());
        frame(&mut edit, &mut h, there, &twisted(26.7, true), 0.06);
        assert_eq!(edit.felt().0, None, "none within the degree");
        grip(&mut edit, &mut h, UP, there, false);
        assert_eq!(edit.json()["last"], "dragged");
        for (p, want) in line_ends(&h, 1).iter().zip(&moved) {
            let want = turned_about(*want, pivot, 19.0);
            assert!((p[0] - want[0]).abs() < 1e-6 && (p[1] - want[1]).abs() < 1e-6, "kept: {p:?} {want:?}");
        }
        assert_eq!(h.app.session.undo.len(), depth + 1, "one undo step");
    }

    /// In a sketch on a block's bottom plane, with nothing of the sketch in the sphere it is on the
    /// block's edge: lit where it is, nothing of it on the sketch's plane; a grip press and release
    /// with the left grip held adds it to a sketch point selected before, and moved meanwhile it
    /// drags nothing. Selected, where it lands on the sketch's plane is drawn (dotted), and the
    /// relations the pair takes are on offer; tapped again, it is taken out, and that goes.
    #[test]
    fn the_sphere_selects_a_bodys_edge_and_never_drags_it() {
        use solidcraft_engine::Sel;
        let mut h = Harness::new();
        h.app.run("solid.box", json!({"length": 40, "width": 20, "height": 10})).unwrap();
        h.settle();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.settle();
        h.app.run("sketch.point", json!({"point": [3, 30], "id": "p"})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let point = room([3.0, 30.5, 0.0]);
        frame(&mut edit, &mut h, point, &still, 0.0);
        assert_eq!(edit.json()["on"]["kind"], "point");
        grip(&mut edit, &mut h, PRESSED, point, false);
        frame(&mut edit, &mut h, point, &still, 0.01);
        grip(&mut edit, &mut h, UP, point, false);
        // The block's top front edge, 10 above the sketch's plane.
        let edge = room([20.0, -0.5, 10.5]);
        frame(&mut edit, &mut h, edge, &still, 0.02);
        assert_eq!(edit.json()["on"]["kind"], "model_edge", "{}", edit.json());
        assert!(edit.json()["projection"].as_array().is_some_and(Vec::is_empty), "touched only, nothing projected: {}", edit.json());
        assert!(!edit.lit.is_empty(), "lit");
        assert_eq!(grip(&mut edit, &mut h, PRESSED, edge, true), UP, "the press is this module's");
        frame(&mut edit, &mut h, room([20.0, -0.5, 25.0]), &still, 0.03);
        assert!(!edit.live(), "never dragged: {}", edit.json());
        grip(&mut edit, &mut h, UP, room([20.0, -0.5, 25.0]), true);
        assert_eq!(edit.json()["last"], "added");
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::SketchPoint { .. }, Sel::Edge { .. }]), "{:?}", h.app.session.selection);
        for id in ["sketch.constraint.coincident", "sketch.constraint.midpoint"] {
            assert!(solidcraft_engine::find_command(id).and_then(|c| c.for_selection(&h.app.session)).is_some(), "{id} on offer");
        }
        // Selected: where it lands on the plane, along the block's bottom front edge.
        frame(&mut edit, &mut h, room([20.0, 40.0, 0.0]), &still, 0.04);
        let lands = edit.json()["projection"].clone();
        assert_eq!(lands.as_array().map(Vec::len), Some(1), "{}", edit.json());
        assert!(
            lands[0].as_array().is_some_and(|run| run.len() >= 2 && run.iter().all(|p| p[1].as_f64().is_some_and(|y| y.abs() < 1e-6))),
            "{lands}"
        );
        assert!(edit.vertices(Some(room([10.0, 0.0, 400.0])), [1.0; 3]).len() <= MARK_VERTICES);
        // Tapped again, the edge is taken out of the selection: where it lands goes with it.
        frame(&mut edit, &mut h, edge, &still, 0.05);
        grip(&mut edit, &mut h, PRESSED, edge, false);
        frame(&mut edit, &mut h, edge, &still, 0.06);
        grip(&mut edit, &mut h, UP, edge, false);
        frame(&mut edit, &mut h, point, &still, 0.07);
        assert_eq!(edit.json()["last"], "deselected");
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::SketchPoint { .. }]), "{:?}", h.app.session.selection);
        assert!(edit.json()["projection"].as_array().is_some_and(Vec::is_empty), "{}", edit.json());
    }

    /// A line held horizontal, dragged with the hand turned well past the dead zone, moves and
    /// does not turn; tilting the hand about another axis turns nothing either.
    #[test]
    fn a_line_held_level_moves_and_does_not_turn_and_a_tilt_is_no_twist() {
        let mut h = sketched();
        h.app.run("sketch.line", json!({"points":[[30,80],[50,80]], "connect": false})).unwrap();
        h.settle();
        let level = h.app.session.doc.sketch(h.app.session.active_sketch.unwrap()).unwrap().curves.last().unwrap().id.clone();
        h.app.run("sketch.constraint.horizontal_vertical", json!({"line": level})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let pressed = room([40.0, 80.3, 0.0]);
        frame(&mut edit, &mut h, pressed, &twisted(0.0, false), 0.0);
        grip(&mut edit, &mut h, PRESSED, pressed, false);
        frame(&mut edit, &mut h, room([40.0, 92.0, 0.0]), &twisted(0.0, false), 0.01);
        assert!(edit.live(), "{}", edit.json());
        frame(&mut edit, &mut h, room([45.0, 97.0, 0.0]), &twisted(30.0, false), 0.02);
        assert_eq!(edit.json()["press"]["turning"], true);
        assert_eq!(edit.json()["press"]["turned"], 0.0, "{}", edit.json());
        let ends = line_ends(&h, 1);
        assert!(ends.iter().all(|p| (p[1] - 85.0).abs() < 1e-6), "moved by 5, still level: {ends:?}");
        grip(&mut edit, &mut h, UP, room([45.0, 97.0, 0.0]), false);
        // A hand tilted 40° about the room's X is no twist about the sketch's normal.
        let mut tilt = Twist::new(Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]), &PLACED).unwrap();
        let (s, c) = 40f64.to_radians().sin_cos();
        tilt.update(Some([[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]), &PLACED, [0.0, 0.0, 1.0]);
        assert!(tilt.total.abs() < 1e-9 && !tilt.started(), "{tilt:?}");
        // Turned about the normal past half a turn, the twist is counted on.
        for degrees in [90.0, 170.0, 250.0] {
            let (s, c) = f64::to_radians(degrees).sin_cos();
            tilt.update(Some([[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]]), &PLACED, [0.0, 0.0, 1.0]);
        }
        assert!((tilt.total - 250.0).abs() < 1e-6 && (tilt.turn() - 242.0).abs() < 1e-6, "{tilt:?}");
    }

    /// The left trigger pressed with the right hand idle is the Dimension tool, held (pressed with
    /// the right trigger down it is not): held, a grip press on the line's end picks it and waits
    /// for a second pick, the readout saying "Dimension"; let go, the pick goes and the grip on the
    /// line selects it as ever. Held again, a grip press on the line places its length; let go, it
    /// stands drawn with its value, and its value held and moved along its dimension line grows;
    /// A keeps it; with nothing standing, B is Back's at once. The left X arms nothing.
    #[test]
    fn the_left_trigger_held_from_idle_picks_and_let_go_the_grip_does_its_own_work() {
        let mut h = sketched();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let x = hands(true, 0.0);
        let away = room([10.0, 30.0, 0.0]);
        frame(&mut edit, &mut h, away, &still, 0.0);
        let mut busy = hands(true, 0.0);
        busy[HAND].trigger = 1.0;
        frame(&mut edit, &mut h, away, &busy, 0.01);
        assert_eq!(edit.json()["picking"], false, "the right trigger down gives the left trigger other work");
        assert_eq!(edit.json()["left_trigger"], "other");
        busy[HAND].trigger = 0.0;
        frame(&mut edit, &mut h, away, &busy, 0.015);
        assert_eq!(edit.json()["picking"], false, "nor once the right hand is idle again while it is still held");
        frame(&mut edit, &mut h, away, &still, 0.02);
        let button_x = [HandInput { primary: true, ..HandInput::NONE }, HandInput::NONE];
        frame(&mut edit, &mut h, away, &button_x, 0.025);
        assert_eq!(edit.json()["picking"], false, "the left X arms nothing");
        frame(&mut edit, &mut h, away, &still, 0.027);
        frame(&mut edit, &mut h, away, &x, 0.03);
        assert_eq!((edit.json()["held"].as_bool(), edit.json()["armed"].as_bool()), (Some(true), Some(false)));
        assert_eq!(edit.json()["left_trigger"], "dimension");
        assert_eq!(edit.readout_board(), Some((HAND, tr("vr.sketch_dimension"))));
        // Held: the line's end picked alone waits for a second pick; let go, it goes.
        let end = room([20.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, end, &x, 0.04);
        grip(&mut edit, &mut h, PRESSED, end, false);
        frame(&mut edit, &mut h, end, &x, 0.05);
        grip(&mut edit, &mut h, UP, end, false);
        assert_eq!(edit.json()["picks"].as_array().map(Vec::len), Some(1));
        let next = solidcraft_ui_text::format("vr.sketch_dimension_next", &[("tool", &tr("vr.sketch_dimension"))]);
        assert_eq!(edit.readout_board(), Some((HAND, next)));
        frame(&mut edit, &mut h, end, &still, 0.06);
        assert_eq!(edit.json()["held"], false);
        assert!(edit.json()["picks"].as_array().is_some_and(Vec::is_empty) && edit.json()["draft"].is_null(), "dropped");
        assert_eq!(edit.readout_board(), None);
        // Let go, the grip on the line selects it: no pick, no dimension.
        let on_line = room([10.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, on_line, &still, 0.07);
        grip(&mut edit, &mut h, PRESSED, on_line, false);
        frame(&mut edit, &mut h, on_line, &still, 0.08);
        grip(&mut edit, &mut h, UP, on_line, false);
        assert_eq!(edit.json()["last"], "selected");
        assert!(edit.json()["draft"].is_null());
        // Held again: the line picked, its length stands on it, and stays once the trigger is let
        // go.
        frame(&mut edit, &mut h, on_line, &x, 0.09);
        assert_eq!(edit.json()["on"]["kind"], "curve");
        grip(&mut edit, &mut h, PRESSED, on_line, false);
        frame(&mut edit, &mut h, on_line, &x, 0.1);
        grip(&mut edit, &mut h, UP, on_line, false);
        frame(&mut edit, &mut h, on_line, &still, 0.11);
        assert_eq!(edit.json()["held"], false);
        let state = edit.json();
        assert!(state["draft"]["param"].is_string(), "{state}");
        let dims = state["dimensions"].as_array().unwrap().clone();
        assert_eq!(dims.len(), 1, "drawn: {state}");
        let at: Vec<f64> = dims[0]["at"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let mut boards: Vec<Option<crate::Board>> = (0..MAX_DIMS).map(|_| None).collect();
        edit.boards(&mut boards, 0);
        assert!(boards[0].as_ref().is_some_and(|b| b.text.contains("20")), "its value stands in the room");
        assert!(!edit.vertices(Some(room([10.0, 0.0, 400.0])), [1.0; 3]).is_empty(), "its lines");
        // The value held and moved, the trigger let go: past the start (across the line, which
        // changes nothing), along the dimension line the end it moves follows the hand.
        let text = [at[0], at[1], at[2]];
        frame(&mut edit, &mut h, text, &still, 0.2);
        assert_eq!(edit.json()["on"]["kind"], "dimension", "{}", edit.json());
        grip(&mut edit, &mut h, PRESSED, text, false);
        let moved = |dx: f64, dy: f64| [text[0] + dx, text[1] + dy, text[2]];
        frame(&mut edit, &mut h, moved(0.0, 0.02), &still, 0.3);
        assert_eq!(edit.json()["press"]["kind"], "scrubbing", "{}", edit.json());
        assert_eq!(edit.json()["press"]["placing"], true, "the one standing");
        grip(&mut edit, &mut h, DOWN, moved(0.0, 0.02), false);
        frame(&mut edit, &mut h, moved(0.005, 0.02), &still, 0.4);
        grip(&mut edit, &mut h, DOWN, moved(0.005, 0.02), false);
        assert!((edit.json()["press"]["value"].as_f64().unwrap() - 25.0).abs() < 1e-6, "five millimetres along: {}", edit.json());
        assert!((line_length(&h) - 25.0).abs() < 1e-6, "the sketch solves at it");
        grip(&mut edit, &mut h, UP, moved(0.005, 0.02), false);
        // A keeps it.
        assert_eq!(edit.confirm(&mut h.app), Some(tr("vr.sketch_dimension_added")));
        assert!(edit.json()["draft"].is_null());
        // Nothing armed, nothing standing: B is Back's.
        assert_eq!(edit.back(&mut h.app), None);
        assert!((line_length(&h) - 25.0).abs() < 1e-6, "kept");
    }

    /// With a dimension standing and the left trigger let go, B takes it back; a drag started on
    /// the sketch keeps the one standing first.
    #[test]
    fn a_dimension_standing_is_taken_back_by_b_or_kept_by_a_drag() {
        let mut h = sketched();
        let mut edit = SketchEdit::default();
        let (still, x) = (hands(false, 0.0), hands(true, 0.0));
        let on_line = room([10.0, 0.5, 0.0]);
        let place = |edit: &mut SketchEdit, h: &mut Harness, now: f64| {
            frame(edit, h, on_line, &x, now);
            grip(edit, h, PRESSED, on_line, false);
            frame(edit, h, on_line, &x, now + 0.01);
            grip(edit, h, UP, on_line, false);
            frame(edit, h, on_line, &still, now + 0.02);
        };
        frame(&mut edit, &mut h, on_line, &still, 0.0);
        let depth = h.app.session.undo.len();
        place(&mut edit, &mut h, 0.1);
        assert!(edit.json()["draft"].is_object() && edit.json()["held"] == false);
        assert_eq!(edit.back(&mut h.app), Some(tr("vr.sketch_dimension_cancelled")));
        assert_eq!(h.app.session.undo.len(), depth, "as it was");
        place(&mut edit, &mut h, 0.2);
        let end = room([20.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, end, &still, 0.3);
        grip(&mut edit, &mut h, PRESSED, end, false);
        frame(&mut edit, &mut h, room([20.0, 12.5, 0.0]), &still, 0.31);
        assert!(edit.live() && edit.json()["draft"].is_null(), "kept as it stood: {}", edit.json());
        grip(&mut edit, &mut h, DOWN, room([20.0, 12.5, 0.0]), false);
        frame(&mut edit, &mut h, room([16.0, 16.5, 0.0]), &still, 0.32);
        grip(&mut edit, &mut h, UP, room([16.0, 16.5, 0.0]), false);
        assert_eq!(h.app.session.undo.len(), depth + 2, "the dimension, then the drag");
    }

    /// The sketch's origin is drawn with its X and Y arrows in the theme's axis colours, and a
    /// circle's centre as the window draws a point, ringed in the selection's colour once its
    /// circle is selected.
    #[test]
    fn the_origin_and_a_circles_centre_are_drawn() {
        let mut h = sketched();
        h.app.run("sketch.circle.center", json!({"center":[40,0],"radius":5})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        frame(&mut edit, &mut h, room([10.0, 30.0, 0.0]), &hands(false, 0.0), 0.0);
        let t = solidcraft_theme::Tokens::get();
        let has = |edit: &SketchEdit, c: egui::Color32| {
            let want = linear(c);
            edit.vertices(Some(room([10.0, 0.0, 400.0])), [1.0; 3]).iter().any(|v| v.colour[..3] == want)
        };
        assert!(has(&edit, t.axis_x) && has(&edit, t.axis_y), "the origin's arrows");
        assert!(has(&edit, t.sketch_point_free), "the centre");
        assert!(!has(&edit, t.sel_edge), "no ring yet");
        let circle = h
            .app
            .session
            .doc
            .sketch(h.app.session.active_sketch.unwrap())
            .unwrap()
            .curves
            .iter()
            .find(|c| matches!(c.kind, solidcraft_engine::sketch::CurveKind::Circle { .. }))
            .unwrap()
            .id
            .clone();
        edit::select(&mut h.app, &On::Curve { id: circle, straight: false, at: [45.0, 0.0, 0.0] }, false);
        frame(&mut edit, &mut h, room([10.0, 30.0, 0.0]), &hands(false, 0.0), 0.01);
        assert!(has(&edit, t.sel_edge), "ringed while its circle is selected");
        assert!(edit.vertices(Some(room([10.0, 0.0, 400.0])), [1.0; 3]).len() <= MARK_VERTICES);
    }

    /// While a dimension's value changes, its own sign has the value as the hand has it (ahead of
    /// the sketch between two writes), and the controller says nothing at the middle level: the
    /// value is not said twice. Placing it, the controller says the tool, not the value.
    #[test]
    fn the_value_changing_stands_on_its_sign_not_at_the_controller() {
        let mut h = sketched();
        let mut edit = SketchEdit::default();
        let (still, x) = (hands(false, 0.0), hands(true, 0.0));
        let on_line = room([10.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, on_line, &still, 0.0);
        frame(&mut edit, &mut h, on_line, &x, 0.1);
        grip(&mut edit, &mut h, PRESSED, on_line, false);
        frame(&mut edit, &mut h, on_line, &x, 0.11);
        grip(&mut edit, &mut h, UP, on_line, false);
        frame(&mut edit, &mut h, on_line, &still, 0.12);
        assert_eq!(edit.controller(), Some((HAND, tr("vr.sketch_dimension"))), "the tool, not its value");
        let state = edit.json();
        let id = state["draft"]["dimension"].as_str().expect("one standing").to_string();
        let at: Vec<f64> = state["dimensions"][0]["at"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let text = [at[0], at[1], at[2]];
        frame(&mut edit, &mut h, text, &still, 0.2);
        grip(&mut edit, &mut h, PRESSED, text, false);
        let moved = |dx: f64| [text[0] + dx, text[1] + 0.02, text[2]];
        frame(&mut edit, &mut h, moved(0.0), &still, 0.3);
        grip(&mut edit, &mut h, DOWN, moved(0.0), false);
        frame(&mut edit, &mut h, moved(0.004), &still, 0.31);
        let (scrubbed, words) = edit.scrubbed().expect("its value changes");
        assert_eq!(scrubbed, id);
        assert!(words.contains("24"), "four millimetres along its line: {words}");
        assert_eq!(edit.slot_of(&id), Some(0), "its sign is the first");
        assert_eq!(edit.controller(), None, "nothing but the value, which is on its sign");
        grip(&mut edit, &mut h, UP, moved(0.004), false);
        assert!(edit.scrubbed().is_none());
    }

    /// Dragging a circle by its rim selects it, as the mouse's drag does: B is then Back's (it
    /// clears the selection) and deletes nothing, and B held ends the drag where it is (its own
    /// undo step) and deletes the circle as the window's Delete does. With nothing selected, the
    /// right grip held on the line, not moved, B deletes it (one undo step); the grip then holds
    /// nothing, and B again undoes nothing under it; let go, B is Back's.
    #[test]
    fn b_with_the_grip_held_deletes_what_it_holds() {
        let mut h = sketched();
        h.app.run("sketch.circle.center", json!({"center":[40,0],"radius":5})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let curves = |h: &Harness| h.app.session.doc.sketch(h.app.session.active_sketch.unwrap()).unwrap().curves.len();
        let rim = room([45.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, rim, &still, 0.0);
        assert_eq!(edit.json()["on"]["kind"], "curve", "{}", edit.json());
        let (depth, before) = (h.app.session.undo.len(), curves(&h));
        grip(&mut edit, &mut h, PRESSED, rim, false);
        frame(&mut edit, &mut h, room([57.0, 0.5, 0.0]), &still, 0.01);
        grip(&mut edit, &mut h, DOWN, room([57.0, 0.5, 0.0]), false);
        frame(&mut edit, &mut h, room([60.0, 0.5, 0.0]), &still, 0.02);
        assert!(edit.live(), "{}", edit.json());
        assert!(!h.app.session.selection.is_empty(), "the drag selected it");
        assert_eq!(edit.delete_selection(&mut h.app), Ok(tr("vr.sketch_deleted")));
        assert!(!edit.live(), "the drag ended first");
        assert_eq!((h.app.session.undo.len(), curves(&h)), (depth + 2, before - 1), "the drag, then the delete");
        assert!(h.app.session.selection.is_empty());
        grip(&mut edit, &mut h, UP, room([60.0, 0.5, 0.0]), false);
        // The line held still, then B.
        let on_line = room([10.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, on_line, &still, 0.1);
        assert_eq!(edit.json()["on"]["kind"], "curve", "{}", edit.json());
        let (depth, before) = (h.app.session.undo.len(), curves(&h));
        grip(&mut edit, &mut h, PRESSED, on_line, false);
        assert_eq!(edit.back(&mut h.app), Some(tr("vr.sketch_deleted")));
        assert_eq!((h.app.session.undo.len(), curves(&h)), (depth + 1, before - 1), "one undo step");
        assert_eq!(edit.back(&mut h.app), Some(String::new()), "held on nothing now: B undoes nothing under it");
        grip(&mut edit, &mut h, DOWN, on_line, false);
        grip(&mut edit, &mut h, UP, on_line, false);
        assert_eq!(edit.back(&mut h.app), None, "let go: B is Back's");
    }

    /// A relation stands as the window's glyph, on a sign of its own after the values; the sphere
    /// on it lights it and the point it fixes in the sphere's red; held on it, B deletes the
    /// relation.
    #[test]
    fn a_relations_glyph_stands_and_b_deletes_it() {
        let mut h = sketched();
        let sid = h.app.session.active_sketch.unwrap();
        let end =
            h.app.session.doc.sketch(sid).unwrap().points.iter().find(|p| (p.pos.x - 20.0).abs() < 1e-9 && p.pos.y.abs() < 1e-9).unwrap().id.clone();
        h.app.run("sketch.constraint.fix", json!({"entity": end})).unwrap();
        let fix = h
            .app
            .session
            .doc
            .sketch(sid)
            .unwrap()
            .constraints
            .iter()
            .find(|c| matches!(c.kind, solidcraft_engine::sketch::ConstraintKind::Fix { .. }))
            .unwrap()
            .id
            .clone();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        frame(&mut edit, &mut h, room([10.0, 30.0, 0.0]), &still, 0.0);
        let state = edit.json();
        let glyph = state["glyphs"].as_array().unwrap().iter().find(|g| g["id"] == fix.as_str()).expect("the Fix stands").clone();
        let at: Vec<f64> = glyph["at"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let mut boards: Vec<Option<crate::Board>> = (0..SLOTS).map(|_| None).collect();
        edit.boards(&mut boards, 0);
        assert!(boards[MAX_DIMS..].iter().flatten().any(|b| matches!(b.look, crate::sign::Look::Glyph { .. })), "on a sign of its own");
        let at = [at[0], at[1], at[2]];
        frame(&mut edit, &mut h, at, &still, 0.1);
        assert_eq!((edit.json()["on"]["kind"].as_str(), edit.json()["on"]["id"].as_str()), (Some("glyph"), Some(fix.as_str())), "{}", edit.json());
        let red = linear(packed_colour(SKETCH_HOVER_COLOUR));
        assert!(edit.vertices(Some(room([10.0, 0.0, 400.0])), [1.0; 3]).iter().any(|v| v.colour[..3] == red), "what it ties, lit");
        grip(&mut edit, &mut h, PRESSED, at, false);
        frame(&mut edit, &mut h, at, &still, 0.11);
        assert_eq!(edit.back(&mut h.app), Some(tr("vr.sketch_deleted")));
        assert!(!h.app.session.doc.sketch(sid).unwrap().constraints.iter().any(|c| c.id == fix), "the relation is gone");
        assert!(edit.vertices(Some(room([10.0, 0.0, 400.0])), [1.0; 3]).len() <= MARK_VERTICES);
    }

    /// The Select tool's laser through a relation's glyph is on the glyph, before the curve and
    /// the point its foot on the plane reaches, and ends there; a trigger tap selects it. With
    /// something selected B is Back's (it clears the selection); B held deletes what is selected
    /// (one undo step).
    #[test]
    fn the_select_laser_picks_a_glyph_first_and_b_deletes_the_selected_relations() {
        use solidcraft_engine::Sel;
        use solidcraft_engine::sketch::ConstraintKind;
        let mut h = sketched();
        let sid = h.app.session.active_sketch.unwrap();
        let end =
            h.app.session.doc.sketch(sid).unwrap().points.iter().find(|p| (p.pos.x - 20.0).abs() < 1e-9 && p.pos.y.abs() < 1e-9).unwrap().id.clone();
        h.app.run("sketch.constraint.fix", json!({"entity": end})).unwrap();
        let fix = held_sketch(&h).constraints.iter().find(|c| matches!(c.kind, ConstraintKind::Fix { .. })).unwrap().id.clone();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let away = room([10.0, 30.0, 0.0]);
        frame(&mut edit, &mut h, away, &still, 0.0);
        let glyph = edit.json()["glyphs"].as_array().unwrap().iter().find(|g| g["id"] == fix.as_str()).expect("the Fix stands").clone();
        let at: Vec<f64> = glyph["at"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        // Where it stands in the room (as `dimensions`' places are given).
        let target = [at[0], at[1], at[2]];
        // The laser from above and to the side, through the glyph's middle (the room, metres); its
        // foot on the plane there reaches the line's end too.
        let from = [target[0] - 0.03, target[1] - 0.04, target[2] + 0.12];
        let way = [0, 1, 2].map(|k| target[k] - from[k]);
        let step = |edit: &mut SketchEdit, h: &mut Harness, now: f64| {
            let model = Some(answered(edit, h, away, (now * 1000.0) as u64));
            let s = Step {
                ball: Some((away, RADIUS)),
                ray: Some((target, 0.05)),
                transform: Some(&PLACED),
                hands: &still,
                free: true,
                head: Some(room([10.0, 0.0, 400.0])),
                now,
                choice: edit::Choice::One,
                centre: 0,
                busy: false,
                left_on_panel: false,
                model,
                aim: Some((from, way)),
                pointer: None,
                dimension_key: None,
                speech: false,
                voiced: false,
            };
            edit.step(&mut h.app, s);
        };
        step(&mut edit, &mut h, 0.1);
        assert_eq!((edit.json()["on"]["kind"].as_str(), edit.json()["on"]["id"].as_str()), (Some("glyph"), Some(fix.as_str())), "{}", edit.json());
        let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!(edit.ray_stop().is_some_and(|t| (t - length).abs() < 1e-6), "the laser ends on it: {:?}", edit.ray_stop());
        // A tap of the trigger selects it.
        let tap = |edit: &mut SketchEdit, h: &mut Harness, now: f64| {
            let mut b = PRESSED;
            assert!(edit.take_right_trigger(&mut h.app, &mut b, Some(target), false, true, true), "the trigger's");
            step(edit, h, now);
            let mut b = UP;
            edit.take_right_trigger(&mut h.app, &mut b, Some(target), false, true, true);
            step(edit, h, now + 0.01);
        };
        tap(&mut edit, &mut h, 0.2);
        assert_eq!(h.app.session.selection, vec![Sel::SketchConstraint { id: fix.clone() }]);
        // With the line selected too and the laser off everything, B is Back's.
        let line = edit::touched(&h.app, [10.0, 0.0, 0.0], 1.0, &edit::Signs::default(), None).expect("the line");
        assert!(edit::select(&mut h.app, &line, true));
        let model = Some(answered(&mut edit, &mut h, away, 300));
        let off = Step {
            ball: Some((away, RADIUS)),
            ray: None,
            transform: Some(&PLACED),
            hands: &still,
            free: true,
            head: Some(room([10.0, 0.0, 400.0])),
            now: 0.3,
            choice: edit::Choice::One,
            centre: 0,
            busy: false,
            left_on_panel: false,
            model,
            aim: None,
            pointer: None,
            dimension_key: None,
            speech: false,
            voiced: false,
        };
        edit.step(&mut h.app, off);
        assert_eq!(edit.back(&mut h.app), None, "B clears as ever");
        assert!(held_sketch(&h).constraints.iter().any(|c| c.id == fix));
        // The glyph alone selected: B is Back's still, and B held deletes it, in one undo step.
        h.app.run("select.set", json!({"items": [Sel::SketchConstraint { id: fix.clone() }]})).unwrap();
        let depth = h.app.session.undo.len();
        assert_eq!(edit.back(&mut h.app), None, "B deletes nothing of a selection");
        assert_eq!(h.app.session.undo.len(), depth);
        assert_eq!(edit.delete_selection(&mut h.app), Ok(tr("vr.sketch_deleted")));
        assert!(!held_sketch(&h).constraints.iter().any(|c| c.id == fix), "the relation is gone");
        assert_eq!(h.app.session.undo.len(), depth + 1, "one undo step");
        assert!(h.app.session.selection.is_empty());
        // Nothing selected now: B is Back's again.
        assert_eq!(edit.back(&mut h.app), None);
    }

    /// The Select tool's laser inside a closed shape, on none of its sides or corners: a trigger
    /// tap selects the whole drawn shape (its sides and corners, and the shape for its tint); the
    /// trigger held there again, B deletes nothing (it is Back's, and the press holds nothing
    /// after), and B held deletes all of it, its dimension and relations with it, in one undo step.
    #[test]
    fn a_tap_inside_a_shape_takes_it_whole_and_b_held_on_it_deletes_it() {
        use solidcraft_engine::Sel;
        let mut h = Harness::new();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.settle();
        h.app.run("sketch.line", json!({"points": [[5, 5], [25, 5], [25, 15], [5, 15]], "closed": true})).unwrap();
        h.settle();
        let bottom = line_at(&h, [5.0, 5.0]);
        h.app.run("sketch.dimension", json!({"entities": [bottom]})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let away = room([10.0, 60.0, 0.0]);
        let inside = room([12.0, 9.0, 0.0]);
        let step = |edit: &mut SketchEdit, h: &mut Harness, now: f64| {
            let model = Some(answered(edit, h, away, (now * 1000.0) as u64));
            let s = Step {
                ball: Some((away, RADIUS)),
                ray: Some((inside, 0.001)),
                transform: Some(&PLACED),
                hands: &still,
                free: true,
                head: Some(room([10.0, 0.0, 400.0])),
                now,
                choice: edit::Choice::One,
                centre: 0,
                busy: false,
                left_on_panel: false,
                model,
                aim: None,
                pointer: None,
                dimension_key: None,
                speech: false,
                voiced: false,
            };
            edit.step(&mut h.app, s);
        };
        step(&mut edit, &mut h, 0.0);
        assert_eq!(edit.json()["on"]["kind"], "profile", "{}", edit.json());
        let mut b = PRESSED;
        edit.take_right_trigger(&mut h.app, &mut b, Some(inside), false, true, true);
        step(&mut edit, &mut h, 0.1);
        let mut b = UP;
        edit.take_right_trigger(&mut h.app, &mut b, Some(inside), false, true, true);
        step(&mut edit, &mut h, 0.2);
        let selection = h.app.session.selection.clone();
        let count = |f: fn(&Sel) -> bool| selection.iter().filter(|s| f(s)).count();
        assert_eq!(count(|s| matches!(s, Sel::SketchCurve { .. })), 4, "its four sides: {selection:?}");
        assert_eq!(count(|s| matches!(s, Sel::SketchPoint { .. })), 4, "its four corners: {selection:?}");
        assert_eq!(count(|s| matches!(s, Sel::Profile { .. })), 1, "the shape, for its tint: {selection:?}");
        // Held on it again, B: nothing goes. B held: all of it, one undo step.
        let depth = h.app.session.undo.len();
        let mut b = PRESSED;
        edit.take_right_trigger(&mut h.app, &mut b, Some(inside), false, true, true);
        step(&mut edit, &mut h, 0.3);
        assert_eq!(edit.back(&mut h.app), None, "B is Back's with something selected");
        assert_eq!((h.app.session.undo.len(), held_sketch(&h).curves.len()), (depth, 4));
        assert_eq!(edit.delete_selection(&mut h.app), Ok(tr("vr.sketch_deleted")));
        let sk = held_sketch(&h);
        assert!(sk.curves.is_empty(), "the shape is gone: {:?}", sk.curves);
        assert!(sk.constraints.is_empty(), "its dimension and relations with it: {:?}", sk.constraints);
        assert_eq!(h.app.session.undo.len(), depth + 1, "one undo step");
    }

    /// From the tool arc the Dimension tool is a latch, said in the readout: picks go on until B,
    /// which takes back the one standing and then disarms; the left trigger held for the tool and
    /// let go leaves it disarmed.
    #[test]
    fn armed_from_the_tool_arc_it_stays_until_b_or_a_trigger_hold() {
        let mut h = sketched();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let on_line = room([10.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, on_line, &still, 0.0);
        assert!(edit.arm_dimension(&h.app));
        frame(&mut edit, &mut h, on_line, &still, 0.01);
        assert_eq!(edit.readout_board(), Some((HAND, tr("vr.sketch_dimension_armed"))));
        let depth = h.app.session.undo.len();
        grip(&mut edit, &mut h, PRESSED, on_line, false);
        assert!(edit.json()["draft"].is_object());
        grip(&mut edit, &mut h, UP, on_line, false);
        frame(&mut edit, &mut h, on_line, &still, 0.02);
        assert!(edit.json()["draft"].is_object() && edit.json()["armed"] == true, "no trigger to let go");
        assert_eq!(edit.back(&mut h.app), Some(tr("vr.sketch_dimension_cancelled")));
        assert_eq!(h.app.session.undo.len(), depth, "as it was");
        assert_eq!(edit.back(&mut h.app), Some(tr("vr.sketch_dimension_off")));
        assert_eq!(edit.json()["armed"], false);
        // Armed again, the left trigger pressed and let go: disarmed.
        assert!(edit.arm_dimension(&h.app));
        frame(&mut edit, &mut h, on_line, &hands(true, 0.0), 0.1);
        assert_eq!((edit.json()["armed"].as_bool(), edit.json()["held"].as_bool()), (Some(false), Some(true)));
        frame(&mut edit, &mut h, on_line, &still, 0.11);
        assert_eq!(edit.json()["picking"], false, "the trigger let go leaves it disarmed");
    }

    /// The open sketch as the design holds it.
    fn held_sketch(h: &Harness) -> solidcraft_engine::sketch::Sketch {
        h.app.session.doc.sketch(h.app.session.active_sketch.unwrap()).unwrap().clone()
    }

    /// The id of the open sketch's point at `at` (millimetres), not its origin's.
    fn point_id(h: &Harness, at: [f64; 2]) -> String {
        let sk = held_sketch(h);
        sk.points.iter().find(|p| p.id != "origin" && (p.pos.x - at[0]).abs() < 1e-6 && (p.pos.y - at[1]).abs() < 1e-6).unwrap().id.clone()
    }

    /// Where the open sketch's point `id` is now (millimetres).
    fn point_pos(h: &Harness, id: &str) -> [f64; 2] {
        let sk = held_sketch(h);
        let p = sk.resolve_point(id).and_then(|i| sk.point(i)).unwrap();
        [p.x, p.y]
    }

    /// The id of the open sketch's line with an end at `at` (millimetres).
    fn line_at(h: &Harness, at: [f64; 2]) -> String {
        let sk = held_sketch(h);
        let there = |i: usize| sk.point(i).is_some_and(|p| (p.x - at[0]).abs() < 1e-6 && (p.y - at[1]).abs() < 1e-6);
        sk.curves.iter().find(|c| matches!(c.kind, solidcraft_engine::sketch::CurveKind::Line { a, b } if there(a) || there(b))).unwrap().id.clone()
    }

    /// How many of the open sketch's constraints are of the kind `kind` says.
    fn relations(h: &Harness, kind: fn(&solidcraft_engine::sketch::ConstraintKind) -> bool) -> usize {
        held_sketch(h).constraints.iter().filter(|c| kind(&c.kind)).count()
    }

    /// The right grip pressed on the point at `from` (millimetres) and moved past its start (the
    /// drag takes hold there, the point keeping its way from the hand), then with the right trigger
    /// held on until the point would be at `to`, and let go there: what the drag was snapped onto
    /// as it was let go, and what the right hand felt and was told as it let go.
    fn drag_snapping(edit: &mut SketchEdit, h: &mut Harness, from: [f64; 2], to: [f64; 2], now: f64) -> (Value, (Option<Pulse>, Option<String>)) {
        let still = hands(false, 0.0);
        let mut snapping = hands(false, 0.0);
        snapping[HAND].trigger = 1.0;
        let at = |p: [f64; 2]| room([p[0], p[1], 0.0]);
        frame(edit, h, at(from), &still, now);
        assert_eq!(edit.json()["on"]["kind"], "point", "{}", edit.json());
        grip(edit, h, PRESSED, at(from), false);
        let past = [from[0], from[1] + 12.0];
        frame(edit, h, at(past), &still, now + 0.01);
        assert!(edit.live(), "{}", edit.json());
        grip(edit, h, DOWN, at(past), false);
        let hand = [to[0], to[1] + 12.0];
        frame(edit, h, at(hand), &snapping, now + 0.02);
        grip(edit, h, DOWN, at(hand), false);
        frame(edit, h, at(hand), &snapping, now + 0.03);
        let snapped = edit.json()["press"]["snapped"].clone();
        edit.felt();
        grip(edit, h, UP, at(hand), false);
        (snapped, edit.felt())
    }

    /// With the right trigger held a dragged point snaps onto other geometry of the sketch, and
    /// let go there it is tied to it in the drag's one undo step: onto another line's end, the two
    /// ends become one point (Coincident between two curves' ends merges them, as in the window,
    /// since 0.53); onto a line's middle, Midpoint; onto a line away from its ends and middle, on it.
    #[test]
    fn the_right_trigger_snaps_a_drag_onto_geometry_and_letting_go_ties_it() {
        use solidcraft_engine::sketch::ConstraintKind;
        let mut h = sketched();
        for points in [[[60, 0], [60, 80]], [[100, -30], [140, -30]], [[120, -60], [150, -80]], [[20, 40], [30, 60]]] {
            h.app.run("sketch.line", json!({ "points": points })).unwrap();
            h.settle();
        }
        let mut edit = SketchEdit::default();
        // The first line's end onto the vertical line's top end.
        let end = point_id(&h, [20.0, 0.0]);
        let coincident = relations(&h, |k| matches!(k, ConstraintKind::Coincident { .. }));
        let (depth, points) = (h.app.session.undo.len(), held_sketch(&h).points.len());
        let (snapped, _) = drag_snapping(&mut edit, &mut h, [20.0, 0.0], [60.6, 79.5], 0.0);
        assert_eq!(snapped["kind"], "end", "{snapped}");
        assert_eq!(edit.json()["last"], "dragged_snapped");
        assert_eq!(relations(&h, |k| matches!(k, ConstraintKind::Coincident { .. })), coincident, "merged, no relation between them");
        let sk = held_sketch(&h);
        assert_eq!(sk.points.len(), points - 1, "tied: the two ends are one point");
        let shared = sk.resolve_point(&end).expect("the dragged end is the point kept");
        assert_eq!(sk.curves.iter().filter(|c| c.kind.uses(shared)).count(), 2, "both lines end at it");
        let [x, y] = point_pos(&h, &end);
        assert!((x - 60.0).abs() < 1e-6 && (y - 80.0).abs() < 1e-6, "on it: {x}, {y}");
        assert_eq!(h.app.session.undo.len(), depth + 1, "the drag and its tie: one undo step");
        // The fourth line's start onto the second line's middle.
        let start = point_id(&h, [120.0, -60.0]);
        let midpoints = relations(&h, |k| matches!(k, ConstraintKind::Midpoint { .. }));
        let (snapped, _) = drag_snapping(&mut edit, &mut h, [120.0, -60.0], [120.4, -30.5], 1.0);
        assert_eq!(snapped["kind"], "midpoint", "{snapped}");
        assert_eq!(relations(&h, |k| matches!(k, ConstraintKind::Midpoint { .. })), midpoints + 1, "tied");
        let [x, y] = point_pos(&h, &start);
        assert!((x - 120.0).abs() < 1e-6 && (y + 30.0).abs() < 1e-6, "on its middle: {x}, {y}");
        // The last line's start onto the vertical line, between its end and its middle.
        let start = point_id(&h, [20.0, 40.0]);
        let on = relations(&h, |k| matches!(k, ConstraintKind::PointOnCurve { .. }));
        let (snapped, _) = drag_snapping(&mut edit, &mut h, [20.0, 40.0], [60.5, 20.0], 2.0);
        assert_eq!(snapped["kind"], "curve", "{snapped}");
        assert_eq!(relations(&h, |k| matches!(k, ConstraintKind::PointOnCurve { .. })), on + 1, "tied");
        let [x, _] = point_pos(&h, &start);
        assert!((x - 60.0).abs() < 1e-6, "on the line: {x}");
    }

    /// A drag that snaps onto geometry and is on none lines its point up, level or plumb, with a
    /// point that stays where it is, tying nothing; and it snaps onto where two curves cross,
    /// before a place on either: let go there, the point is on both.
    #[test]
    fn a_drag_lines_up_with_points_that_stay_and_snaps_onto_a_crossing() {
        use solidcraft_engine::sketch::ConstraintKind;
        let mut h = sketched();
        // (The last line leans away: a line's extension takes a point near it, as a curve does.)
        for points in [[[60, 0], [60, 80]], [[100, -30], [180, -30]], [[120, -120], [120, 0]], [[20, 40], [10, 60]]] {
            h.app.run("sketch.line", json!({ "points": points })).unwrap();
            h.settle();
        }
        let mut edit = SketchEdit::default();
        // The first line's end near the height of the vertical line's top end, away from it.
        let end = point_id(&h, [20.0, 0.0]);
        let relations_before = held_sketch(&h).constraints.len();
        let (snapped, _) = drag_snapping(&mut edit, &mut h, [20.0, 0.0], [40.0, 79.6], 0.0);
        assert!(snapped.is_null(), "on nothing: {snapped}");
        let [x, y] = point_pos(&h, &end);
        assert!((x - 40.0).abs() < 1e-6 && (y - 80.0).abs() < 1e-6, "level with the top end: {x}, {y}");
        assert_eq!(held_sketch(&h).constraints.len(), relations_before, "lining up ties nothing");
        // The last line's start onto where the two long lines cross (no point of the sketch there).
        let start = point_id(&h, [20.0, 40.0]);
        let on = relations(&h, |k| matches!(k, ConstraintKind::PointOnCurve { .. }));
        let (snapped, _) = drag_snapping(&mut edit, &mut h, [20.0, 40.0], [120.4, -30.5], 1.0);
        assert_eq!(snapped["kind"], "crossing", "{snapped}");
        let [x, y] = point_pos(&h, &start);
        assert!((x - 120.0).abs() < 1e-6 && (y + 30.0).abs() < 1e-6, "on the crossing: {x}, {y}");
        assert_eq!(relations(&h, |k| matches!(k, ConstraintKind::PointOnCurve { .. })), on + 2, "on both lines");
    }

    /// A tie the sketch cannot take (it would over-constrain it) is refused, felt and said, and the
    /// move stays where the drag left it, in its undo step.
    #[test]
    fn a_tie_the_sketch_refuses_keeps_the_move() {
        use solidcraft_engine::sketch::ConstraintKind;
        let mut h = sketched();
        h.app.run("sketch.line", json!({"points": [[40, 10], [80, 10]]})).unwrap();
        h.settle();
        // The first line level from a start that stays put; the other line fixed.
        let (first, second) = (line_at(&h, [0.0, 0.0]), line_at(&h, [40.0, 10.0]));
        h.app.run("sketch.constraint.horizontal_vertical", json!({"line": first})).unwrap();
        // Already held where it is when it sits on the sketch's origin.
        let _ = h.app.run("sketch.constraint.fix", json!({"entity": point_id(&h, [0.0, 0.0])}));
        h.app.run("sketch.constraint.fix", json!({"entities": [second]})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let end = point_id(&h, [20.0, 0.0]);
        let (coincident, depth) = (relations(&h, |k| matches!(k, ConstraintKind::Coincident { .. })), h.app.session.undo.len());
        let (snapped, (pulse, said)) = drag_snapping(&mut edit, &mut h, [20.0, 0.0], [40.5, 9.5], 0.0);
        assert_eq!(snapped["kind"], "end", "snapped onto the fixed line's end: {snapped}");
        assert_eq!(pulse, Some(REFUSED), "refused, felt");
        assert!(said.is_some(), "and said");
        let [x, y] = point_pos(&h, &end);
        assert!((x - 40.0).abs() < 1e-6 && y.abs() < 1e-6, "the move stays, level: {x}, {y}");
        assert_eq!(relations(&h, |k| matches!(k, ConstraintKind::Coincident { .. })), coincident, "nothing tied");
        assert_eq!(h.app.session.undo.len(), depth + 1, "the move, one undo step");
    }

    /// A distance followed past zero goes on to the other side: what it measures crosses over (its
    /// size written, flipped as a negative value typed in flips it) and keeps going with the hand
    /// the way it took at the grab; the value shown is its size.
    #[test]
    fn the_value_follows_the_hand_through_zero_to_the_other_side() {
        let mut h = Harness::new();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.settle();
        h.app.run("sketch.line", json!({"points":[[0,0],[40,0]]})).unwrap();
        h.app.run("sketch.point", json!({"point": [20, 10], "id": "p"})).unwrap();
        h.settle();
        let line = line_at(&h, [40.0, 0.0]);
        h.app.run("sketch.constraint.fix", json!({"entities": [line.clone()]})).unwrap();
        h.app.run("sketch.dimension", json!({"entities": ["p", line]})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        frame(&mut edit, &mut h, room([70.0, 40.0, 0.0]), &still, 0.0);
        let at: Vec<f64> = edit.json()["dimensions"][0]["at"].as_array().expect("standing").iter().map(|v| v.as_f64().unwrap()).collect();
        let text = [at[0], at[1], at[2]];
        frame(&mut edit, &mut h, text, &still, 0.1);
        assert_eq!(edit.json()["on"]["kind"], "dimension", "{}", edit.json());
        grip(&mut edit, &mut h, PRESSED, text, false);
        // Past the start across the dimension line (which changes nothing), then down.
        let hand = |dy_mm: f64| [text[0] + 0.02, text[1] + dy_mm / 1000.0, text[2]];
        let mut now = 0.2;
        let mut go = |edit: &mut SketchEdit, h: &mut Harness, dy_mm: f64| {
            for _ in 0..2 {
                frame(edit, h, hand(dy_mm), &still, now);
                grip(edit, h, DOWN, hand(dy_mm), false);
                now += 0.1;
            }
        };
        go(&mut edit, &mut h, 0.0);
        assert_eq!(edit.json()["press"]["kind"], "scrubbing", "{}", edit.json());
        assert!((point_pos(&h, "p")[1] - 10.0).abs() < 1e-6, "across the line: nothing");
        go(&mut edit, &mut h, -4.0);
        assert!((point_pos(&h, "p")[1] - 6.0).abs() < 1e-6, "down with the hand: {:?}", point_pos(&h, "p"));
        go(&mut edit, &mut h, -15.0);
        assert!((point_pos(&h, "p")[1] + 5.0).abs() < 1e-6, "through zero, over to the other side: {:?}", point_pos(&h, "p"));
        assert!(edit.scrubbed().is_some_and(|(_, words)| words.contains('5') && !words.contains('-')), "its size shown");
        go(&mut edit, &mut h, -20.0);
        assert!((point_pos(&h, "p")[1] + 10.0).abs() < 1e-6, "on with the hand: {:?}", point_pos(&h, "p"));
        go(&mut edit, &mut h, -8.0);
        assert!((point_pos(&h, "p")[1] - 2.0).abs() < 1e-6, "and back over: {:?}", point_pos(&h, "p"));
        grip(&mut edit, &mut h, UP, hand(-8.0), false);
    }

    /// A line's length followed down through zero to the other side and back up again: the end
    /// it moves goes with the hand both ways, with no stick at zero, no jump and no sign the wrong
    /// way, with the snap off and on.
    #[test]
    fn a_length_followed_through_zero_and_back_goes_with_the_hand_both_ways() {
        for snapping in [false, true] {
            let mut h = Harness::new();
            h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
            h.settle();
            h.app.run("sketch.line", json!({"points":[[10,0],[50,0]]})).unwrap();
            h.settle();
            let line = line_at(&h, [50.0, 0.0]);
            let start = {
                let sk = held_sketch(&h);
                sk.points.iter().find(|p| (p.pos.x - 10.0).abs() < 1e-9 && p.pos.y.abs() < 1e-9).map(|p| p.id.clone()).unwrap()
            };
            h.app.run("sketch.constraint.fix", json!({"entities": [start.clone()]})).unwrap();
            h.app.run("sketch.dimension", json!({"entities": [line]})).unwrap();
            h.settle();
            let end_x = |h: &Harness| {
                let sk = held_sketch(h);
                let c = sk.curves.iter().find(|c| matches!(c.kind, solidcraft_engine::sketch::CurveKind::Line { .. })).unwrap();
                let (a, b) = c.kind.ends().unwrap();
                let (a, b) = (sk.point(a).unwrap(), sk.point(b).unwrap());
                if sk.points.iter().position(|p| p.id == start) == c.kind.ends().map(|e| e.0) { b.x } else { a.x }
            };
            let mut edit = SketchEdit::default();
            let still = hands(false, 0.0);
            let snap = hands(true, 0.0);
            frame(&mut edit, &mut h, room([70.0, 40.0, 0.0]), &still, 0.0);
            let at: Vec<f64> = edit.json()["dimensions"][0]["at"].as_array().expect("standing").iter().map(|v| v.as_f64().unwrap()).collect();
            let text = [at[0], at[1], at[2]];
            frame(&mut edit, &mut h, text, &still, 0.1);
            assert_eq!(edit.json()["on"]["kind"], "dimension", "{}", edit.json());
            grip(&mut edit, &mut h, PRESSED, text, false);
            // Along the line (x), a millimetre of hand a millimetre of length.
            let hand = |dx_mm: f64| [text[0] + dx_mm / 1000.0 * PLACED.scale.recip() * PLACED.scale, text[1] + 0.02, text[2]];
            let mut now = 0.2;
            let mut seen = Vec::new();
            for dx in [0.0, -10.0, -30.0, -38.0, -45.0, -50.0, -45.0, -38.0, -30.0, -10.0, 0.0] {
                for _ in 0..3 {
                    frame(&mut edit, &mut h, hand(dx), if snapping { &snap } else { &still }, now);
                    grip(&mut edit, &mut h, DOWN, hand(dx), false);
                    now += 0.1;
                }
                seen.push((dx, end_x(&h)));
            }
            grip(&mut edit, &mut h, UP, hand(0.0), false);
            eprintln!("snapping {snapping}: {seen:?}");
            // The end goes with the hand: down, through zero, and all the way back.
            let (first, last) = (seen.first().map(|s| s.1), seen.last().map(|s| s.1));
            assert!(first.zip(last).is_some_and(|(a, b)| (a - b).abs() < 1.5), "back where it began: {seen:?}");
            for w in seen.windows(2) {
                let (hand_moved, end_moved) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                assert!(end_moved * hand_moved >= -1e-6, "the end went against the hand: {seen:?}");
            }
        }
    }

    /// A free rectangle (nothing fixed, both corners free to move) whose width between two corners
    /// is followed through zero and back: the width goes with the hand both ways, one way all the
    /// time, and comes back to where it began. Held at the text, or nearer the right corner, the
    /// hand going left takes it over to the other side; held nearer the left corner, that corner
    /// goes left with the hand and the width grows.
    #[test]
    fn a_free_rectangles_width_followed_through_zero_and_back_goes_with_the_hand() {
        for (placing, grab_side) in [(false, 0.0), (true, 0.0), (false, 0.006), (false, -0.006), (true, 0.006)] {
            let mut h = Harness::new();
            h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
            h.settle();
            h.app.run("sketch.line", json!({"points": [[5, 5], [25, 5], [25, 15], [5, 15]], "closed": true})).unwrap();
            h.settle();
            let (a, b) = (point_id(&h, [5.0, 5.0]), point_id(&h, [25.0, 5.0]));
            let mut edit = SketchEdit::default();
            if placing {
                edit.draft = Some(edit::begin_draft(&mut h.app, vec![json!(a), json!(b.clone())]).unwrap());
            } else {
                h.app.run("sketch.dimension", json!({"entities": [a.clone(), b.clone()], "type": "horizontal"})).unwrap();
            }
            h.settle();
            let width = |h: &Harness| point_pos(h, &b)[0] - point_pos(h, &a)[0];
            let still = hands(false, 0.0);
            frame(&mut edit, &mut h, room([70.0, 40.0, 0.0]), &still, 0.0);
            let at: Vec<f64> = edit.json()["dimensions"][0]["at"].as_array().expect("standing").iter().map(|v| v.as_f64().unwrap()).collect();
            let text = [at[0] + grab_side, at[1], at[2]];
            frame(&mut edit, &mut h, text, &still, 0.1);
            assert_eq!(edit.json()["on"]["kind"], "dimension", "{}", edit.json());
            grip(&mut edit, &mut h, PRESSED, text, false);
            let hand = |dx_mm: f64| [text[0] + dx_mm / 1000.0, text[1] + 0.02, text[2]];
            let mut now = 0.2;
            let mut seen = Vec::new();
            let path = [0.0, -5.0, -10.0, -15.0, -18.0, -21.0, -25.0, -30.0, -35.0, -40.0, -35.0, -30.0, -25.0, -21.0, -18.0, -15.0, -10.0, -5.0, 0.0];
            for dx in path {
                for _ in 0..3 {
                    frame(&mut edit, &mut h, hand(dx), &still, now);
                    grip(&mut edit, &mut h, DOWN, hand(dx), false);
                    now += 0.1;
                }
                seen.push((dx, width(&h)));
            }
            grip(&mut edit, &mut h, UP, hand(0.0), false);
            eprintln!("placing {placing} side {grab_side}: {seen:?}");
            let (first, last) = (seen[0].1, seen[seen.len() - 1].1);
            assert!((first - last).abs() < 1.0, "placing {placing} side {grab_side}: back where it began: {seen:?}");
            let way = if grab_side < 0.0 { -1.0 } else { 1.0 };
            if way > 0.0 {
                assert!(seen.iter().any(|s| s.1 < -1.0), "placing {placing} side {grab_side}: over to the other side: {seen:?}");
            }
            for w in seen.windows(2) {
                let (hand_moved, grew) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                assert!(grew * hand_moved * way >= -1e-6, "placing {placing} side {grab_side}: the width went against the hand: {seen:?}");
            }
        }
    }

    /// A rectangle's width, dimensioned between two of its corners (a distance and a horizontal
    /// one), followed through zero to the other side and back up again, the snap off and on: the
    /// corner it moves stays under the hand both ways.
    #[test]
    fn a_rectangles_width_followed_through_zero_and_back_stays_under_the_hand() {
        let cases = [
            ("distance", false, 0.0, false),
            ("distance", true, 0.0, false),
            ("horizontal", false, 0.3, false),
            ("horizontal", true, 0.0, false),
            ("distance", false, 0.3, false),
            ("distance", false, 0.0, true),
            ("distance", true, 0.0, true),
            ("distance", false, 0.3, true),
        ];
        for (kind, snapping, off, placing) in cases {
            let mut h = Harness::new();
            h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
            h.settle();
            h.app.run("sketch.line", json!({"points": [[0, 0], [20, 0], [20, 10], [0, 10]], "closed": true})).unwrap();
            h.settle();
            let (corner, moving) = (point_id(&h, [0.0, 0.0]), point_id(&h, [20.0, 0.0]));
            let _ = h.app.run("sketch.constraint.fix", json!({"entities": [corner.clone()]}));
            let _ = h.app.run("sketch.constraint.fix", json!({"entities": [point_id(&h, [0.0, 10.0])]}));
            let mut edit = SketchEdit::default();
            if placing {
                edit.draft = Some(edit::begin_draft(&mut h.app, vec![json!(corner), json!(moving.clone())]).unwrap());
            } else {
                h.app.run("sketch.dimension", json!({"entities": [corner, moving.clone()], "type": kind})).unwrap();
            }
            h.settle();
            let held = if snapping { hands(true, 0.0) } else { hands(false, 0.0) };
            let still = hands(false, 0.0);
            frame(&mut edit, &mut h, room([70.0, 40.0, 0.0]), &still, 0.0);
            let at: Vec<f64> = edit.json()["dimensions"][0]["at"].as_array().expect("standing").iter().map(|v| v.as_f64().unwrap()).collect();
            let text = [at[0], at[1], at[2]];
            frame(&mut edit, &mut h, text, &still, 0.1);
            assert_eq!(edit.json()["on"]["kind"], "dimension", "{}", edit.json());
            grip(&mut edit, &mut h, PRESSED, text, false);
            let hand = |dx_mm: f64| [text[0] + dx_mm / 1000.0, text[1] + 0.02, text[2]];
            let mut now = 0.2;
            let mut seen = Vec::new();
            let path = [0.0, -5.0, -10.0, -15.0, -19.0, -20.0, -21.0, -25.0, -30.0, -35.0, -30.0, -25.0, -21.0, -20.0, -19.0, -15.0, -10.0, -5.0, 0.0];
            for dx in path {
                let dx = if dx == 0.0 { dx } else { dx + off };
                for _ in 0..3 {
                    frame(&mut edit, &mut h, hand(dx), &held, now);
                    grip(&mut edit, &mut h, DOWN, hand(dx), false);
                    now += 0.1;
                }
                seen.push((dx, point_pos(&h, &moving)[0]));
            }
            grip(&mut edit, &mut h, UP, hand(0.0), false);
            for &(dx, x) in &seen {
                // At zero exactly the corner may stay at the last value the sketch took.
                let ease = if (20.0 + dx).abs() < 0.5 { 1.1 } else { 0.6 };
                assert!((x - (20.0 + dx)).abs() < ease, "{kind}, snap {snapping}, placing {placing}: the corner off the hand at {dx}: {seen:?}");
            }
            // Over to the other side, let go, held again and brought back up: the corner goes with
            // the hand from where it stands.
            let to = |edit: &mut SketchEdit, h: &mut Harness, hand: &dyn Fn(f64) -> [f64; 3], dx: f64, now: &mut f64| {
                for _ in 0..3 {
                    frame(edit, h, hand(dx), &held, *now);
                    grip(edit, h, DOWN, hand(dx), false);
                    *now += 0.1;
                }
            };
            frame(&mut edit, &mut h, text, &still, now);
            grip(&mut edit, &mut h, PRESSED, text, false);
            for dx in [0.0, -10.0, -20.0 + off, -30.0 + off] {
                to(&mut edit, &mut h, &hand, dx, &mut now);
            }
            grip(&mut edit, &mut h, UP, hand(-30.0 + off), false);
            let from = point_pos(&h, &moving)[0];
            assert!((from - (-10.0 + off)).abs() < 0.6, "over: {from}");
            frame(&mut edit, &mut h, room([70.0, 40.0, 0.0]), &still, now);
            now += 0.1;
            let at: Vec<f64> = edit.json()["dimensions"][0]["at"].as_array().expect("standing").iter().map(|v| v.as_f64().unwrap()).collect();
            let again = [at[0], at[1], at[2]];
            frame(&mut edit, &mut h, again, &still, now);
            now += 0.1;
            assert_eq!(edit.json()["on"]["kind"], "dimension", "{}", edit.json());
            grip(&mut edit, &mut h, PRESSED, again, false);
            let back = |dx_mm: f64| [again[0] + dx_mm / 1000.0, again[1] + 0.02, again[2]];
            let mut up = Vec::new();
            for dx in [0.0, 5.0, 9.0, 10.0, 11.0, 15.0, 20.0, 30.0] {
                to(&mut edit, &mut h, &back, dx, &mut now);
                up.push((dx, point_pos(&h, &moving)[0]));
            }
            grip(&mut edit, &mut h, UP, back(30.0), false);
            for &(dx, x) in &up {
                let ease = if (from + dx).abs() < 0.5 { 1.1 } else { 0.6 };
                assert!((x - (from + dx)).abs() < ease, "{kind}, snap {snapping}, placing {placing}: held again, the corner off the hand at {dx}: {up:?}");
            }
        }
    }

    /// Held on a dimension's lines (away from its value) and moved, the dimension moves where it is
    /// drawn; its value, and what it measures, stay.
    #[test]
    fn a_dimension_moved_by_its_lines_keeps_its_value() {
        let mut h = Harness::new();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.settle();
        h.app.run("sketch.line", json!({"points":[[0,0],[80,0]]})).unwrap();
        h.settle();
        let line = line_at(&h, [80.0, 0.0]);
        h.app.run("sketch.dimension", json!({"entities": [line]})).unwrap();
        h.settle();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        frame(&mut edit, &mut h, room([40.0, 60.0, 0.0]), &still, 0.0);
        let shown = edit.dims.first().expect("standing").clone();
        let value = |h: &Harness| held_sketch(h).constraints.iter().find(|c| c.id == shown.id).and_then(|c| c.kind.value());
        let before = value(&h);
        // A place on its lines the sphere is on them, not on its value or the line.
        let mut now = 0.0;
        let mut on_lines = None;
        'found: for run in &shown.lines {
            for w in run.windows(2) {
                for k in 1..10 {
                    let t = f64::from(k) / 10.0;
                    let p = [0, 1, 2].map(|i| w[0][i] + (w[1][i] - w[0][i]) * t);
                    now += 0.01;
                    frame(&mut edit, &mut h, room(p), &still, now);
                    if edit.json()["on"]["kind"] == "dimension_line" {
                        on_lines = Some(p);
                        break 'found;
                    }
                }
            }
        }
        let p = on_lines.expect("somewhere on its lines");
        grip(&mut edit, &mut h, PRESSED, room(p), false);
        // Past the start it takes hold where the hand is then, and goes on with the hand from there.
        let taken = [p[0] + 3.0, p[1] + 12.0, p[2]];
        now += 0.1;
        frame(&mut edit, &mut h, room(taken), &still, now);
        grip(&mut edit, &mut h, DOWN, room(taken), false);
        assert_eq!(edit.json()["press"]["kind"], "placing", "{}", edit.json());
        let moved = [taken[0], taken[1] + 8.0, taken[2]];
        now += 0.1;
        frame(&mut edit, &mut h, room(moved), &still, now);
        grip(&mut edit, &mut h, UP, room(moved), false);
        assert_eq!(edit.json()["last"], "placed");
        frame(&mut edit, &mut h, room([40.0, 60.0, 0.0]), &still, now + 0.1);
        let after = edit.dims.iter().find(|d| d.id == shown.id).expect("still standing");
        assert!((after.at[1] - shown.at[1] - 8.0).abs() < 1e-6, "moved with the hand: {:?} from {:?}", after.at, shown.at);
        assert_eq!(value(&h), before, "its value stays");
        assert!((line_length(&h) - 80.0).abs() < 1e-9, "what it measures stays");
    }

    /// The left trigger pressed while the right grip drags is the drag's snap, not the Dimension
    /// tool; still held when the drag ends, it arms nothing; let go and pressed again with the right
    /// hand idle, it is the Dimension tool.
    #[test]
    fn the_left_trigger_is_the_snap_not_dimension_while_the_right_hand_drags() {
        let mut h = sketched();
        let mut edit = SketchEdit::default();
        let (still, left) = (hands(false, 0.0), hands(true, 0.0));
        let end = room([20.0, 0.5, 0.0]);
        frame(&mut edit, &mut h, end, &still, 0.0);
        grip(&mut edit, &mut h, PRESSED, end, false);
        frame(&mut edit, &mut h, room([20.0, 12.5, 0.0]), &still, 0.01);
        assert!(edit.live(), "{}", edit.json());
        grip(&mut edit, &mut h, DOWN, room([20.0, 12.5, 0.0]), false);
        frame(&mut edit, &mut h, room([23.3, 14.2, 0.0]), &left, 0.02);
        let state = edit.json();
        assert_eq!(
            (state["press"]["snap"].as_bool(), state["held"].as_bool(), state["left_trigger"].as_str()),
            (Some(true), Some(false), Some("other")),
            "{state}"
        );
        grip(&mut edit, &mut h, UP, room([23.3, 14.2, 0.0]), false);
        frame(&mut edit, &mut h, room([23.3, 14.2, 0.0]), &left, 0.03);
        assert_eq!(edit.json()["picking"], false, "the drag over, still held: no Dimension");
        frame(&mut edit, &mut h, room([23.3, 14.2, 0.0]), &still, 0.04);
        frame(&mut edit, &mut h, room([23.3, 14.2, 0.0]), &left, 0.05);
        assert_eq!((edit.json()["picking"].as_bool(), edit.json()["left_trigger"].as_str()), (Some(true), Some("dimension")));
    }

    /// In an open sketch the left trigger clicks nothing in the design (the left hand has no ray
    /// there): its Select reads let go, but for a press that goes down with its ray on the belt, a
    /// window or Options, which stays theirs until let go. With no sketch open it is left as read.
    #[test]
    fn in_a_sketch_the_left_select_is_left_only_to_a_panel() {
        let mut edit = SketchEdit::default();
        let mut select = PRESSED;
        edit.take_left_select(&mut select, true, false);
        assert_eq!(select, UP, "off the panels: nothing clicked");
        let mut select = DOWN;
        edit.take_left_select(&mut select, true, true);
        assert_eq!(select, UP, "a press begun off them stays taken onto one");
        let mut select = UP;
        edit.take_left_select(&mut select, true, true);
        let mut select = PRESSED;
        edit.take_left_select(&mut select, true, true);
        assert_eq!(select, PRESSED, "on a panel: its click");
        let mut select = DOWN;
        edit.take_left_select(&mut select, true, false);
        assert_eq!(select, DOWN, "theirs until let go");
        let mut fresh = SketchEdit::default();
        let mut select = PRESSED;
        fresh.take_left_select(&mut select, false, false);
        assert_eq!(select, PRESSED, "no sketch open: as read");
    }

    /// The grab sphere against the sketch's plane: it cuts a circle √(r² − d²) across, either
    /// side, largest with its middle on the plane, gone once clear of it, where a shadow comes up
    /// to meet it from the reach; drawn in the sphere's own colour while it is near, nothing past
    /// the reach.
    #[test]
    fn the_contact_ring_is_where_the_sphere_cuts_the_plane() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12;
        let (r, reach) = (0.01, 0.03);
        assert!(matches!(meets(0.006, r, reach), Some((Some(c), n)) if close(c, 0.008) && close(n, 1.0)));
        assert!(matches!(meets(-0.006, r, reach), Some((Some(c), _)) if close(c, 0.008)), "either side");
        assert!(matches!(meets(0.0, r, reach), Some((Some(c), _)) if close(c, r)), "largest with its middle on it");
        assert!(matches!(meets(0.025, r, reach), Some((None, n)) if close(n, 0.5)), "clear: a shadow halfway up");
        assert_eq!(meets(0.045, r, reach), None, "past the reach");
        let mut h = sketched();
        let mut edit = SketchEdit::default();
        let colour = linear(solidcraft_theme::Tokens::get().figure_shadow);
        let drawn = |edit: &SketchEdit| edit.vertices(Some(room([10.0, 0.0, 400.0])), [1.0; 3]).iter().filter(|v| v.colour[..3] == colour).count();
        frame(&mut edit, &mut h, room([50.0, 50.0, 1.0]), &hands(false, 0.0), 0.0);
        assert!(drawn(&edit) >= CONTACT_SEGMENTS * 12, "the ring and the shadow: {}", drawn(&edit));
        frame(&mut edit, &mut h, room([50.0, 50.0, 200.0]), &hands(false, 0.0), 0.1);
        assert_eq!(drawn(&edit), 0, "far off the plane");
    }

    /// A 40 × 20 × 10 block from the origin, and a sketch open on XY (its bottom face's plane) with
    /// a rectangle from (−10, −30) to (50, 30) across the block's bottom front edge: its sides and
    /// their relations' glyphs (about 9 inside each side) are 20 or more from the edge's middle.
    fn block_sketched() -> Harness {
        let mut h = Harness::new();
        h.app.run("solid.box", json!({"length": 40, "width": 20, "height": 10})).unwrap();
        h.settle();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.settle();
        h.app.run("sketch.rectangle.two_point", json!({"p0":[-10,-30],"p1":[50,30]})).unwrap();
        h.settle();
        h
    }

    /// The frame never measures the bodies: with no answer from the grab sphere's worker the ball
    /// on the block's top edge is on nothing, and the question goes to the worker (what it is on
    /// given, held a little past its reach); the worker's answer for this design and this size of
    /// ball puts it on the edge. An answer for another revision of the design, or for another size
    /// of ball, is stale: not taken.
    #[test]
    fn the_body_under_the_ball_comes_from_the_worker_never_from_the_frame() {
        let mut h = block_sketched();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let edge = room([20.0, -0.5, 10.5]);
        frame_answered(&mut edit, &mut h, edge, &still, 0.0, edit::Choice::One, 0, None);
        assert!(edit.json()["on"].is_null(), "measured nothing of the block: {}", edit.json());
        assert_eq!(edit.model_question(&h.app), Some(crate::grab_sphere::SketchAsk { held: None }), "asked beside the frame");
        let answer = answered(&edit, &h, edge, 1);
        frame_answered(&mut edit, &mut h, edge, &still, 0.01, edit::Choice::One, 0, Some(answer.clone()));
        assert_eq!(edit.json()["on"]["kind"], "model_edge", "{}", edit.json());
        assert!(edit.model_question(&h.app).is_some_and(|q| q.held.is_some()), "what it is on, held");
        let stale = crate::grab_sphere::SketchAnswer { design: (answer.design.0, answer.design.1 + 1), serial: 2, ..answer.clone() };
        frame_answered(&mut edit, &mut h, edge, &still, 0.02, edit::Choice::One, 0, Some(stale));
        assert!(edit.json()["on"].is_null(), "for another revision: dropped");
        let other_size = crate::grab_sphere::SketchAnswer { radius: answer.radius * 2.0, serial: 3, ..answer };
        frame_answered(&mut edit, &mut h, edge, &still, 0.03, edit::Choice::One, 0, Some(other_size));
        assert!(edit.json()["on"].is_null(), "for another size of ball: dropped");
    }

    /// A press takes a body's edge only from the worker's answer for where the ball is. Before any
    /// answer the ball over the rectangle by the block's edge is on the closed shape, and a press
    /// selects it; with an answer from where the ball was a moment ago it shows the edge, but a
    /// press takes the closed shape (here a tap on it selected: out again); with the answer for
    /// where it is, a press takes the edge.
    #[test]
    fn a_press_before_the_answer_for_where_the_ball_is_takes_the_sketch_item() {
        use solidcraft_engine::Sel;
        let mut h = block_sketched();
        let mut edit = SketchEdit::default();
        let still = hands(false, 0.0);
        let (was, here) = (room([20.0, 0.5, 0.0]), room([20.0, 1.0, 0.0]));
        let press = |edit: &mut SketchEdit, h: &mut Harness, at: [f64; 3], model: Option<crate::grab_sphere::SketchAnswer>, now: f64| {
            frame_answered(edit, h, at, &still, now, edit::Choice::One, 0, model.clone());
            let kind = edit.json()["on"]["kind"].clone();
            grip(edit, h, PRESSED, at, false);
            frame_answered(edit, h, at, &still, now + 0.005, edit::Choice::One, 0, model);
            grip(edit, h, UP, at, false);
            kind
        };
        assert_eq!(press(&mut edit, &mut h, was, None, 0.0), "profile");
        // The closed shape whole: the shape, its four sides and its four corners.
        let selection = &h.app.session.selection;
        assert!(selection.len() == 9 && matches!(selection.first(), Some(Sel::Profile { .. })), "{selection:?}");
        let earlier = answered(&edit, &h, was, 1);
        assert!(matches!(earlier.on, Some(On::Model { corner: false, .. })), "the edge, where the ball was: {earlier:?}");
        assert_eq!(press(&mut edit, &mut h, here, Some(earlier), 0.1), "model_edge", "shown");
        assert_eq!(edit.json()["last"], "deselected", "the press took the closed shape");
        assert!(h.app.session.selection.is_empty(), "{:?}", h.app.session.selection);
        let now = answered(&edit, &h, here, 2);
        assert_eq!(press(&mut edit, &mut h, here, Some(now), 0.2), "model_edge");
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }]), "{:?}", h.app.session.selection);
    }
}
