//! Drawing a sketch with the right hand (docs/vr.md, "Drawing a sketch"): the right trigger
//! draws with the current drawing tool, on a flat face with nothing open or in an open sketch, by
//! a press and a drag or by presses; the left hand cycles the tool, sets the size finely and
//! snaps it.
//!
//! - **On a face.** With nothing open the trigger pressed with the right ray on a flat face (or a
//!   plane) selects it as ever (`select`). Held and dragged past
//!   [`OPEN_SKETCH_DEGREES`] it opens a new sketch there (New Sketch's own,
//!   one undo step) and draws on as a drag: the first point where the trigger went down, the
//!   shape following the ray, made where it is let go. The sketch stays open.
//! - **In a sketch.** With no tool open, or a drawing tool (`vr_sketch_draw::draws`), the right
//!   trigger is this module's from its press until it is let go ([`SketchDraw::take`]): the press
//!   puts the shape's first point down where the ray is (the tool started first when none runs);
//!   dragged and let go, the release puts the second one (one line with the Line tool; a 3-point
//!   shape then takes its third point by a press). Let go where it went down, the first point
//!   stays: with the Line tool a polyline begins, each further press adding a point where it is
//!   let go, a press on its first point closing it; another tool takes its next points a press
//!   each. A tool this started stops once its shape is made, the sketch staying open, so the left
//!   Y (Undo) undoes it next.
//! - **The right A** while the trigger holds a press ends it as its release would
//!   ([`Take::commit`]), and while a shape is under way with the trigger not on it puts the
//!   shape's next point down where the ray is, as a press and release of the trigger there would:
//!   a slot's middle line dragged out, A keeps it and A again its width.
//! - **By presses alone** ([`Take::clicks`], control mode B, where the lower face button is the
//!   trigger): a press starts a shape and never drags it out; each further press puts its next
//!   point down where it is let go, and a line is then one line (no polyline).
//! - **Back.** While a shape is under way (a sketch opening on a face counts) the right B ends it:
//!   a polyline where it is, another shape's points dropped, and the tool this started stops;
//!   nothing is undone. [`SketchDraw::take`] takes the press before Back sees it, and keeps B
//!   (and a trigger still held) until it is let go, so the same press never reaches Back on a
//!   later frame. A fresh press of B after that is Back as ever (with nothing open or running it
//!   does nothing; Undo is the left Y's).
//!
//!   While the right trigger holds a shape the left X and Y are the drawing's (below): an action
//!   bound to them (out of the box Undo, on the Y) reads them let go until each is let go, so Y
//!   steps the tool back and undoes nothing.
//! - **Snapping.** The point being drawn (the first one too) snaps onto the sketch's points (its
//!   curves' ends, its points, its circles' and arcs' centres, its origin), its lines' middles
//!   and the corners, edge middles and round-edge centres of model faces lying in its plane,
//!   within [`SNAP_POINT_DEGREES`] of the ray, else onto its curves and those faces' edges within
//!   [`SNAP_CURVE_DEGREES`] (`vr_sketch_draw::snap`, on the exact sketch and model); a mark in
//!   the room shows where, and the readout names it. With nothing near, the tool's own
//!   inference stands.
//! - **The left hand.** While the right trigger holds a shape, its X steps forward through the
//!   drawing tools ([`CYCLE`]) and its Y back, the shape changing at once, keeping its first
//!   point; the tool chosen stays for the next shape. While a shape is under way its trigger held
//!   snaps the shape's size to the level's step (`sketch_draw::sized`), its stick picks the level
//!   (forward 10 mm, middle 1 mm, back 0.1 mm), and with the stick back the point moves a tenth of
//!   the ray's movement (`sketch_draw::Fine`). Its trigger clicks nothing meanwhile.
//! - **The right stick** picks the drawing tool while a sketch can be drawn in
//!   ([`SketchDraw::flick`]): left and right through the kinds of shape (a line, a rectangle, a
//!   circle, an arc, a slot, a polygon; `vr_sketch_draw::FAMILIES`), before a shape or under one;
//!   down and up through that kind's other ways of drawing it (a rectangle from its centre, a
//!   circle through three points), while the trigger holds a shape or one is under way and for
//!   [`CAROUSEL_AWAKE_SECONDS`] after the stick last picked a tool (otherwise they size the grab
//!   sphere). Over the stick the tool carousel shows the choice ([`SketchDraw::carousel`],
//!   [`carousel_models`]): the current tool in the middle, the kinds of shape left and right of
//!   it fading toward the edges, its other ways peeking out above and below; bigger and brighter
//!   while up and down pick the way.
//! - **The construction line** is the Line's other way, below it (`vr_sketch_draw::CONSTRUCTION_LINE`):
//!   the Line tool with the sketch's construction mode on (the palette's, so every line drawn is
//!   construction geometry), a line under way becoming one too. Any other tool picked (by the
//!   stick, the left X and Y, or started elsewhere) turns the mode off again, and so does the
//!   sketch closing. The Line with the mode on from elsewhere shows as the construction line.
//! - **Relations are not the ring's.** With a selection that fits one, the right A held lays
//!   them in a row on the sketch (`relation_row`) and a tap of it lists them at the laser
//!   (`relation_popup`); the ring lists the drawing tools whatever is selected. (Until
//!   2026-12-16 the ring listed the relations then, the stick's left and right picking one.)
//! - **The readout** inside the right controller says the tool and the shape's sizes, and the
//!   level while the left hand snaps or fine-tunes ([`SketchDraw::readout`]).
//!
//! The drawing is the app's own sketch tools' (`vr_sketch_draw`), so the inference and the
//! constraints are the desktop's and every shape is its tool's command.

use serde_json::{Value, json};
use solidcraft_engine::Sel;
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_point;
use solidcraft_ui_egui::vr_sketch_draw::{self as bridge, CYCLE, LINE};
use solidcraft_vr::flick::Direction;
use solidcraft_vr::room::Transform;
use solidcraft_vr::scrub::Level;
use solidcraft_vr::sketch_draw::{self as maths, Drag, Fine, Shape, Sizes};
use solidcraft_xr::input::{Button, HandInput, Pulse};

use crate::number_scrub::{LEVEL, STARTED, STEPPED};
use crate::{ACTIONS, BACK, DesignPointer, GRAB, SELECT};

/// The hands, as the frame numbers them.
const LEFT: usize = 0;
const RIGHT: usize = 1;

/// The readout at the controller is written again at most this often (seconds): its picture is
/// painted anew each time its words change.
const READOUT_EVERY: f64 = 0.1;

/// Whether the Line tool's line at a set angle (said, with its length not set) ends level or
/// plumb with the point the laser is snapped onto (over 0.5), and not as far from its start as
/// the pointer is: the laser on a corner elsewhere gives the line that corner's height or its
/// place across (`vr_sketch_draw::align_angle`). A guide runs from that point to the line's end.
pub(crate) const ANGLE_ALIGN: f64 = 1.0;

/// Whether the Line tool's line at a set angle runs either way along that angle (over 0.5): to
/// the side of its start the laser is on, ending where the laser is along it, so a line set to
/// 30° is drawn up to the right or down to the left (`vr_sketch_draw::angle_both_ways`). Off, it
/// runs the angle's own way only, as long as the laser is far from its start.
pub(crate) const ANGLE_BOTH_WAYS: f64 = 1.0;

/// The sides a polygon has until the left stick changes them (SolidCraft's own number), and
/// the fewest and the most it takes.
const SIDES: u32 = 6;
const SIDES_LEAST: u32 = 3;
const SIDES_MOST: u32 = 200;

/// How far (degrees) the ray must sweep off where the trigger went down on a face or a plane,
/// with nothing open, before the drag opens a sketch there: wider than a click's
/// (`solidcraft_vr::sketch_draw::DRAG_DEGREES`), so a trigger pull's twitch opens none. On a
/// finished sketch it is also the sideways sweep that makes the press a drawing, not a pull
/// ([`decide`]).
pub(crate) const OPEN_SKETCH_DEGREES: f64 = 2.5;

/// Not in a sketch, in control mode A: the right trigger pulled further than this (0 to 1, as the
/// controller gives it) with the ray on a finished sketch opens that sketch for editing; with
/// several sketches under the ray there, a list of them to choose from. At 1 it never does:
/// the default, so that a press on a finished sketch has the trigger's hold
/// (`SKETCH_EDIT_TRIGGER_SECONDS`) to become a drag that starts a new sketch there instead.
pub(crate) const SKETCH_ENTER_FULL: f64 = 1.0;

/// Whether the right trigger at `pull` (0 to 1) is pulled all the way ([`SKETCH_ENTER_FULL`]).
pub(crate) fn enter_full(pull: f32) -> bool {
    f64::from(pull) > solidcraft_vr::tune!(SKETCH_ENTER_FULL).clamp(0.05, 1.0)
}

/// How far off the right ray (degrees, seen from the controller) the drawn point snaps onto a
/// point (an end, a centre, the origin, a middle, a model corner): more than the window's reach
/// through the ray's camera (about 1°, 7 or 8 of its points), which a hand-held ray rarely
/// holds, about 1.3 cm at half a metre. A first guess, to tune in the headset.
pub(crate) const SNAP_POINT_DEGREES: f64 = 1.5;

/// ...and onto a curve of the sketch or a model edge in its plane (less: drawing near a line
/// without landing on it must stay possible).
pub(crate) const SNAP_CURVE_DEGREES: f64 = 1.0;

/// What the point is snapped to holds it to this many times its reach, so a hand at rest does
/// not flicker on and off it.
const SNAP_HOLD: f64 = 1.5;

/// A switch for measuring, live (above 0.5 on, as by default): while a drag or a value's change
/// follows the hand ([`SketchDraw::hold_relations`]), the relations the selection fits are kept
/// as they were found before it. The design changes on every frame of it, and what is asked for
/// during it is applied only once it has ended, on a list found again then. Off, they are found
/// again on every such frame, as before.
const RELATIONS_REST: f64 = 1.0;

/// With the left hand snapping to the grid, the Line tool's line keeps to whole steps of this
/// many degrees from the sketch's X at the normal level, three times it at the large level and a
/// fifth of it at the fine one (5: 15°, 5° and 1°), as its length keeps to the grid's steps. At 0
/// its angle is free.
pub(crate) const SNAP_ANGLE_DEGREES: f64 = 5.0;

/// The point drawn lines up, level or plumb, with the sketch's points wherever they are (above
/// a half) or only with those within the ray's own picture, 15° round it (`vr_point`).
pub(crate) const ALIGN_ANYWHERE: f64 = 1.0;

/// The step a snapped line's angle keeps to at `level` (degrees, [`SNAP_ANGLE_DEGREES`]).
fn angle_step(level: Level) -> f64 {
    let normal = solidcraft_vr::tune!(SNAP_ANGLE_DEGREES).clamp(0.0, 90.0);
    match level {
        Level::Large => normal * 3.0,
        Level::Normal => normal,
        Level::Fine => normal / 5.0,
    }
}

/// How far the hand goes across the sketch's plane (along its normal), toward the sketch or back
/// from it, with the trigger held in a closed region of the sketch and the ray not yet swept into
/// a drawing, before the press is a pull that starts Extrude on the region (the room, metres). A
/// first guess, to tune.
pub(crate) const PULL_METRES: f64 = 0.015;

/// Drawing by presses alone ([`Take::clicks`]): at 1 a press there starts a shape and its release
/// never puts the second point down, however far the ray went meanwhile; at 0 a drag draws there
/// too, as with the trigger.
const CLICKS_ONLY: f64 = 1.0;

/// For this long after the right stick last picked a tool (seconds) its up and down pick the way
/// of drawing, as they do while a shape is held or under way; after it they size the grab sphere
/// again. The carousel shows it awake meanwhile. Picking a relation (the relation list) keeps it
/// awake as long, the right A applying the one in the middle meanwhile. A first guess, to tune.
pub(crate) const CAROUSEL_AWAKE_SECONDS: f64 = 2.0;

/// When the left trigger's hold puts the Dimension tool in front of the carousel, it grows and
/// comes to its colour over this long (seconds), from this share of its size.
const CAROUSEL_SWITCH_SECONDS: f64 = 0.15;
const CAROUSEL_SWITCH_FROM: f64 = 0.8;


/// Awake, the ring's front tool is this much bigger and outlined in the accent this strongly (0
/// to 1); the others keep their size (out of focus they are see-through instead: the setting).
const CAROUSEL_AWAKE_GROW: f64 = 1.15;

/// The tool ring's outer tools: how long they take to pop out of the front one on a pick
/// (seconds), how far past their places they overshoot doing it (1: the usual ease-out "back",
/// 0: none), how long they take to draw back into it once the ring is idle (seconds), and whether
/// the variant dots draw back with them (1) or always show (0).
const RING_POP_SECONDS: f64 = 0.1;
const RING_POP_OVERSHOOT: f64 = 1.0;
const RING_RETRACT_SECONDS: f64 = 0.25;
const RING_DOTS_RETRACT: f64 = 1.0;

/// The tool's name on the ring: how far ahead of the front tool's middle it lies (metres, along
/// the ring's front), how far it is tipped up from lying in the ring's plane toward standing
/// (degrees), and its size (a factor on the hovered names' size).
const RING_LABEL_AHEAD: f64 = 0.012;
const RING_LABEL_TILT_DEGREES: f64 = 0.0;
const RING_LABEL_SIZE: f64 = 0.8;

/// The tool's name on the ring as live tuning has it: how far ahead of the front tool's edge
/// (metres), its tilt up from the ring's plane (radians), and its size factor.
pub(crate) fn ring_label() -> (f64, f64, f64) {
    (
        solidcraft_vr::tune!(RING_LABEL_AHEAD),
        solidcraft_vr::tune!(RING_LABEL_TILT_DEGREES).clamp(-90.0, 90.0).to_radians(),
        solidcraft_vr::tune!(RING_LABEL_SIZE).clamp(0.2, 4.0),
    )
}
const CAROUSEL_GLOW: f32 = 0.6;

/// With no tool picked (put down by B), the tool in the carousel's middle keeps this share of its
/// colour: shown as where the stick picks from, not as picked. A first guess.
const CAROUSEL_NONE_FADE: f64 = 0.35;

/// What a drawing tool draws, as far as its sizes go; `None` for a tool whose sizes the readout
/// does not know (it says the tool's name alone, and its sizes do not snap).
fn shape_of(cmd: &str) -> Option<Shape> {
    Some(match cmd {
        LINE => Shape::Line,
        "sketch.rectangle.two_point" | "sketch.rectangle.rounded" => Shape::Corners,
        "sketch.rectangle.center" => Shape::Centred,
        "sketch.circle.center" => Shape::Circle,
        "sketch.arc.three_point" => Shape::Arc,
        "sketch.polygon.inscribed" | "sketch.polygon.circumscribed" => Shape::Polygon,
        "sketch.slot.center_to_center" => Shape::Slot,
        _ => return None,
    })
}

/// Where a press of the right trigger is.
#[derive(Clone, Debug, PartialEq)]
enum Stage {
    /// Pressed on `on` (a flat face or a plane, at `at` in the design) with nothing open: it
    /// selected as ever; a drag opens a sketch there. `widget`: pressed on the Origin widget's
    /// selected plane (`origin_widget`): the press is this one's (it selects nothing), and a drag
    /// opens the sketch there (from the origin where the press snapped to it).
    Watching { on: Sel, at: [f64; 3], widget: bool },
    /// The sketch on it was asked for: drawing starts once it is open in the view.
    Opening,
    /// Drawing in the open sketch: `first`, the press put the shape's first point down (else it
    /// is a further point of a shape under way, put down where the trigger is let go).
    Drawing { first: bool },
    /// Pressed with nothing open on `under`, a closed shape of a shown sketch (or a curve of one:
    /// the whole sketch, `Sel::Feature`): it selected as ever. What the press does is decided by
    /// what passes its threshold first ([`decide`]): the hand moved across the sketch's plane
    /// pulls it out into an Extrude; the ray swept along the surface opens a new sketch on
    /// `behind` (the face or plane the sketch lies on) and draws there, as on a bare face.
    Profile { under: Sel, behind: Option<Sel> },
    /// Pressed in the open sketch with no tool picked: it selected as ever; in a closed region the
    /// hand moved across the sketch's plane pulls it out into an Extrude.
    Region,
    /// Pressed in the open sketch with Trim in hand ([`Trimming`]).
    Trim,
}

/// The right trigger held with Trim in hand: where it went down on the sketch's plane, whether
/// it has been dragged (past [`TRIM_DRAG_METRES`]), its path since (the sketch's plane, what
/// Trim Along Path takes) and the same as the trail shown (the design's units), the pieces the
/// path would remove as Trim Along Path's dry run last said (the design's units), and when it
/// was last asked.
#[derive(Clone, Debug)]
struct Trimming {
    start: [f64; 2],
    dragged: bool,
    path: Vec<[f64; 2]>,
    trail: Vec<[f64; 3]>,
    removed: Vec<Vec<[f64; 3]>>,
    asked: f64,
    /// The left trigger makes it delete ([`TRIM_DELETE_LINGER_SECONDS`]): whether it does as of
    /// the last frame held, when the left trigger was last down, the curves the path has crossed
    /// so far (their ids, each once) and the path's first point not yet looked at for them.
    deletes: bool,
    left_at: f64,
    crossed: Vec<String>,
    checked: usize,
    /// It is the Select tool's stroke ([`SELECT_STROKE`]), not a trim: nothing is trimmed or
    /// deleted. As a line, every curve its path crosses joins the selection as it is crossed.
    selects: bool,
    /// That stroke is a box, as the window's is (the standard; the right A turns it into the
    /// line and back, `turn`): from `start` to `end`, its sides along `right` (the sketch's
    /// plane: what is to the right as the user sees it) and square to it. Dragged to the right
    /// it takes the curves wholly inside it, to the left those it touches as well; `taken` is
    /// what it would take as it is now, asked for with `end` at `asked_end`. They join the
    /// selection when it is let go.
    boxed: bool,
    turn: bool,
    right: [f64; 2],
    end: [f64; 2],
    asked_end: Option<[f64; 2]>,
    taken: Vec<String>,
}

impl Trimming {
    /// Whether the box is a crossing one: dragged to the left.
    fn crossing(&self) -> bool {
        (self.end[0] - self.start[0]) * self.right[0] + (self.end[1] - self.start[1]) * self.right[1] < 0.0
    }
}

/// At 1, with Select in hand, the right trigger pressed in the open sketch on none of its
/// elements and dragged draws a selection box as the window's (to the right: what is wholly
/// inside it, its outline solid; to the left: what it touches as well, its outline dashed); the
/// right A while it is dragged turns it into a dashed path, every curve the path crosses joining
/// the selection, and back. What was selected stays, so a second drag adds to the first; let go
/// without a drag, or after a drag that met nothing, it selects nothing: the selection is
/// cleared (kept while the key that adds to it is held). At 0 such a press is a click as ever.
pub(crate) const SELECT_STROKE: f64 = 1.0;

/// Whether Select's press on nothing is a selecting stroke ([`SELECT_STROKE`]): not while such
/// a press is watched for a pull into Extrude ([`PULL_IN_SKETCH`]).
fn select_stroke_on() -> bool {
    solidcraft_vr::tune!(SELECT_STROKE) > 0.5 && solidcraft_vr::tune!(PULL_IN_SKETCH) <= 0.5
}

/// With Trim in hand the left trigger held makes it delete: a drag takes every curve its path
/// crosses whole, a click the curve the pointer is on. The left trigger let go this long
/// (seconds) before the right one still counts as held, so that letting both go together never
/// trims what was shown as going.
const TRIM_DELETE_LINGER_SECONDS: f64 = 0.15;

/// At 1 the right B pressed in a sketch with the left grip held and Select in hand holds Trim
/// for as long as it is held ([`SketchDraw::hold_trim`]); at 0, and with a drawing tool in
/// hand, it is B as ever.
pub(crate) const TRIM_HOLD: f64 = 1.0;

/// At 1 the B that holds Trim draws the trim's path itself, from where it goes down to where it
/// is let go, with no trigger (either trigger held then makes it delete); at 0 the right trigger
/// draws it, as with Trim from the tool ring.
pub(crate) const TRIM_HOLD_DRAWS: f64 = 1.0;

/// The delete of a trim is held by a trigger pulled this far (0 to 1, as the controller gives it:
/// not the light touch that presses a trigger elsewhere, so a finger resting on it deletes
/// nothing).
pub(crate) const TRIM_DELETE_PULL: f64 = 0.5;

/// At 1 a press in the open sketch is watched for a pull into Extrude (in a closed region, the
/// hand moved along the sketch's normal); at 0 only a finished sketch is pulled, with nothing
/// open.
pub(crate) const PULL_IN_SKETCH: f64 = 0.0;

/// How far the trim's trail and the pieces it would take are tinted toward the theme's error
/// colour while it deletes (0 to 1; 0 the sketch's colour, as while it trims).
pub(crate) const TRIM_DELETE_TINT: f64 = 0.65;

/// Whether B with the left grip holds Trim at all ([`TRIM_HOLD`]).
pub(crate) fn trim_hold_on() -> bool {
    solidcraft_vr::tune!(TRIM_HOLD) > 0.5
}

/// Trim in hand: the ray's way on the sketch's plane past which a press is a drag (room metres),
/// and how far round the pointer a click looks for the piece to trim (room metres).
const TRIM_DRAG_METRES: f64 = 0.01;
const TRIM_PICK_METRES: f64 = 0.012;

/// A Trim drag's path: how far the ray goes on the sketch's plane before it takes another point
/// (room metres), and how often at most the pieces it would remove are asked for (seconds; each
/// asking is a dry run of the command on a copy of the sketch).
const TRIM_STEP_METRES: f64 = 0.003;
const TRIM_ASK_SECONDS: f64 = 0.05;

/// The trim's trail: its dashes' length and the gap between them (room metres), how long it takes
/// to draw back to nothing once let go (seconds), and the most points it keeps.
const TRIM_DOT_METRES: f64 = 0.004;
const TRIM_GAP_METRES: f64 = 0.004;

/// A crossing selection box's outline: its dashes' length and the gap between them (room
/// metres; the window's are 6 and 4 points).
const BOX_DASH_METRES: f64 = 0.006;
const BOX_GAP_METRES: f64 = 0.004;
const TRIM_FADE_SECONDS: f64 = 0.35;
const TRIM_TRAIL_POINTS: usize = 2_000;

impl Stage {
    fn name(&self) -> &'static str {
        match self {
            Stage::Watching { .. } => "watching",
            Stage::Opening => "opening",
            Stage::Drawing { first: true } => "first",
            Stage::Drawing { first: false } => "next",
            Stage::Profile { .. } => "profile",
            Stage::Region => "region",
            Stage::Trim => "trim",
        }
    }
}

/// The right trigger held for a drawing.
#[derive(Clone, Debug)]
struct Gesture {
    stage: Stage,
    /// Just pressed: the frame's step has not started it yet.
    new: bool,
    /// Let go this frame.
    released: bool,
    /// Ended by the right A ([`Take::commit`]), not by letting go.
    committed: bool,
    /// The press, watched for a drag (in the design).
    drag: Option<Drag>,
    /// The ray as the trigger went down (the design's units): where the first point goes.
    from: Option<([f64; 3], [f64; 3])>,
    /// Pressed in a closed region of the sketch: watched for the hand going along its aim, a
    /// pull that starts Extrude ([`PULL_METRES`]), until the ray sweeps into a drawing first.
    pull: Option<PullWatch>,
    /// A press on a finished sketch: not decided yet (`None`, no pull starts), a pull (`true`)
    /// or a drawing (`false`), for good once decided.
    decided: Option<bool>,
}

/// A press on a finished sketch decides between a pull and a drawing: whichever passes its own
/// threshold first ([`PULL_METRES`] of the hand along the plane's normal, [`OPEN_SKETCH_DEGREES`]
/// of the ray's sweep along the surface), the other then at least this share of its own threshold
/// behind it (a diagonal start waits until one leads clearly).
const DECIDE_LEAD: f64 = 0.3;

/// What a press on a finished sketch is, from how far the hand has gone along the plane's normal
/// and the ray has swept, each as a share of its threshold: `Some(true)` a pull, `Some(false)` a
/// drawing (only where there is a surface to draw on, `can_draw`), `None` not yet.
fn decide(pull: f64, sweep: f64, can_draw: bool) -> Option<bool> {
    let lead = solidcraft_vr::tune!(DECIDE_LEAD).max(0.0);
    let sweep = if can_draw { sweep } else { 0.0 };
    if pull >= 1.0 && sweep <= pull - lead {
        Some(true)
    } else if sweep >= 1.0 && pull <= sweep - lead {
        Some(false)
    } else {
        None
    }
}

/// A press in closed regions of the sketch, watched for a pull.
#[derive(Clone, Debug)]
struct PullWatch {
    /// What Extrude takes (`vr_sketch_draw::profiles_at`).
    profiles: Vec<Sel>,
    /// With nothing open, the closed shape pressed on: what Extrude takes is asked when the pull
    /// begins (`vr_sketch_draw::with_selected`), the press having selected it meanwhile.
    under: Option<Sel>,
    /// Where the ray met the sketch's plane at the press (the design's units): Extrude's arrow
    /// stands there.
    at: [f64; 3],
    /// Where the hand's aim started at the press, and the sketch's plane's normal (the room, of
    /// length 1): the hand's way along it is what makes a pull.
    from: [f64; 3],
    normal: [f64; 3],
    /// Where the hand's grab ball was at the press (the room): the extrusion's distance counts
    /// from there.
    ball: [f64; 3],
}

impl Gesture {
    fn new(stage: Stage) -> Gesture {
        Gesture { stage, new: true, released: false, committed: false, drag: None, from: None, pull: None, decided: None }
    }

    /// Whether the trigger is this gesture's: nothing else reads it (not while it only watches a
    /// press that selected).
    fn owns(&self) -> bool {
        !matches!(self.stage, Stage::Watching { widget: false, .. } | Stage::Profile { .. } | Stage::Region)
    }
}

/// What a frame tells the drawing as its buttons are read ([`SketchDraw::take`]).
pub(crate) struct Take<'a> {
    pub app: &'a SolveApp,
    /// What the Select other ring has chosen at the ray's spot (`Vr`'s): a press there is on that
    /// (a sketch or a region: pulled or drawn past; a face: drawn on), not on the top one.
    pub choice: Option<Sel>,
    /// The left trigger holds the Dimension tool (`SketchEdit::dimension_hold`): the right
    /// trigger's press is its pick (`sketch_edit`), and the tool in hand draws, trims or selects
    /// nothing meanwhile.
    pub dimension: bool,
    /// The right A pressed while the trigger holds a drawing, a trim or a press watched for a
    /// pull or a drag ([`SketchDraw::commits`]): the press ends now as its release would end it,
    /// from this frame's pointer, and the later release does nothing more. Pressed while a shape
    /// is under way with the trigger not on it: the shape's next point is put down where the
    /// ray is.
    pub commit: bool,
    /// Shapes are drawn by presses alone (control mode B: the trigger here is the lower face
    /// button, which is pressed and let go, not held and dragged; [`CLICKS_ONLY`]).
    pub clicks: bool,
    /// The hand's ray may start a drawing: it is on no belt, window or handle, and the hand holds
    /// nothing (the tool arc, the section), as the last frame found it.
    pub free: bool,
    /// The hand holds the tool arc open: its buttons are the arc's (B takes a tool out of it).
    pub on_arc: bool,
    /// Which of the hand's actions read its X or Y (its lower and upper face buttons).
    pub xy: [bool; ACTIONS],
    /// The hand whose ray is the design's pointer.
    pub design_hand: usize,
    /// How far the hand presses its Select and its Back (0 to 1), as their bindings read it: the
    /// drawing keeps its own reading of them, which taking them from the others does not reset.
    pub select: f32,
    pub back: f32,
    /// The Origin widget's selected plane under the right ray, outside a sketch
    /// (`origin_widget`): the plane, where the ray is on it (the design; the origin where it
    /// snapped there), and the ray a sketch's first point is put down with.
    pub widget: Option<(Sel, [f64; 3], ([f64; 3], [f64; 3]))>,
}

/// What the frame gives the drawing ([`SketchDraw::step`]).
pub(crate) struct Step<'a> {
    pub transform: Option<&'a Transform>,
    pub hands: &'a [HandInput; 2],
    /// The right ray points into the design this frame, as the design's pointer.
    pub pointing: bool,
    /// Where the right hand's grab ball is (the room): a pull into Extrude counts from it.
    pub ball: Option<[f64; 3]>,
    /// The frame's time (seconds).
    pub now: f64,
    /// The snapping's centre, in powers of ten from the normal step (`scrub::Quantity::grid`).
    pub centre: i32,
    /// The left and the right trigger as the controllers give them (0 to 1), whatever the control
    /// mode makes of them.
    pub pulls: [f32; 2],
}

/// What a frame of the drawing did: what each hand feels, and what to say at its controller.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Stepped {
    pub pulses: [Option<Pulse>; 2],
    pub said: [Option<String>; 2],
}

/// Drawing a sketch with the right hand, between frames.
pub(crate) struct SketchDraw {
    /// The drawing tool the trigger draws with (its command): the last one chosen (the tool arc,
    /// the window, X and Y), the Line to begin with.
    current: &'static str,
    gesture: Option<Gesture>,
    /// The tool this started (its command), while it runs: stopped once its shape is made.
    ours: Option<&'static str>,
    /// A shape the right trigger began is under way (its tool has points).
    shape: bool,
    /// The undo history's length before the sketch a drag on a face opened: its steps and those of
    /// the first shape drawn in it fold into one, until that shape is made.
    fold: Option<usize>,
    /// Since when the left trigger holds the Dimension tool (the frame's time), while it does: the
    /// tool ring shows it in front ([`SketchDraw::dimension_held`]).
    dimension_since: Option<f64>,
    /// Where the polyline the Line tool's presses draw began (the sketch's plane).
    polyline: Option<[f64; 2]>,
    /// The way of drawing last chosen for each kind of shape (its place in its family,
    /// `vr_sketch_draw::FAMILIES`): going left or right comes back to it.
    variants: [usize; bridge::FAMILIES.len()],
    /// When the right stick last picked a tool (the frame's time): for
    /// [`CAROUSEL_AWAKE_SECONDS`] after, its up and down pick the way of drawing.
    picked_at: f64,
    /// When the tool ring's outer tools last popped out of the front one (the frame's time):
    /// they stay out until [`CAROUSEL_AWAKE_SECONDS`] after the last pick, then draw back in.
    out_since: f64,
    /// Which way the carousel last moved, and when: it slides into place.
    slid: Option<(Direction, f64)>,
    /// The sketch this drawing turned the construction mode on in (the construction line picked):
    /// it goes off with that sketch, or with another tool picked or started.
    construction_in: Option<u64>,
    /// No drawing tool is picked (B put it down): the trigger draws nothing (it selects as ever,
    /// and pulls a closed region out into an Extrude) until the stick picks one again.
    none: bool,
    /// The open sketch, and the selection it opened with: left over from before, it is offered
    /// no relations (emptied once the selection changes).
    left_over: Option<(u64, Vec<Sel>)>,
    /// The relation the right A asked for while the right grip dragged: applied once the drag
    /// ends (a drag folds its frames into one undo step, which would take the relation in).
    queued: Option<&'static str>,
    /// The relation in the middle of the relation list (the last picked; the first of the list
    /// when that one is not in it).
    relation: Option<&'static str>,
    /// The relations applied on the selection as it is: they leave the list while it stays.
    applied: Vec<&'static str>,
    applied_on: Vec<Sel>,
    /// The relations the selection fits, and the design (its id and revision) and selection they
    /// were found for.
    relations: Vec<&'static str>,
    relations_for: Option<(u64, u64, Vec<Sel>)>,
    /// A drag or a value's change follows the hand: the relations found are kept through it
    /// ([`RELATIONS_REST`]).
    relations_held: bool,
    level: Level,
    /// The snapping's centre this frame (powers of ten from the normal step).
    centre: i32,
    /// The left trigger, as a button: held, the shape's sizes snap.
    snap_button: Button,
    snap: bool,
    fine: Option<Fine>,
    /// The left X and Y as last read.
    xy: [bool; 2],
    /// The key that adds to the selection is held ([`SketchDraw::adding`]).
    adding: bool,
    /// The number of sides the polygon tools draw with ([`SketchDraw::sides_step`]): every
    /// polygon from here on, whichever of them draws it. And whether the stick changed it since
    /// the polygon under way last took it.
    sides: u32,
    sides_changed: bool,
    /// How a slanted line at a set angle ends with the point snapped onto, once the left stick
    /// chose ([`SketchDraw::align_toggle`]): level with it (`true`) or plumb. `None`: whichever
    /// is nearer the point. For the shape under way.
    align_level: Option<bool>,
    /// The right Select and B and the left Select as the drawing reads them (its own state, which
    /// a button taken from the others, reset for them, does not reset).
    right_select: Button,
    right_back: Button,
    left_select: Button,
    /// The right Select read let go by everything else: while the trigger holds a drawing, and
    /// until it is let go after (a shape ended by B with the trigger held starts nothing).
    own_right: bool,
    /// The left Select read let go by everything else (while a shape is under way, and until let
    /// go after).
    own_left: bool,
    /// The right B read let go by everything else, from the press that ended a shape until it is
    /// let go: that press is never Back's, on this frame or a later one.
    own_back: bool,
    /// The left hand's actions on its X or Y read let go, while the trigger holds a drawing and
    /// until each is let go after.
    own_xy: [bool; ACTIONS],
    /// The right B taken this frame: it ends the shape under way.
    back: bool,
    /// The model's points and edges the drawn point snaps to in the open sketch.
    model_snaps: bridge::ModelSnaps,
    /// What the drawn point is snapped onto this frame (shown by the mark and the readout).
    snapped: Option<bridge::Snap>,
    /// The point last put where the snap had it (for the tick at each step).
    snapped_at: Option<[f64; 2]>,
    readout: Option<String>,
    readout_at: f64,
    /// What the last gesture did, for `vr.state`.
    last: Option<&'static str>,
    /// Shapes are drawn by presses alone, as the frame last said ([`Take::clicks`]).
    clicks: bool,
    /// A line begun by a press where shapes are drawn by presses alone: its next point ends it,
    /// one line and no polyline.
    one_line: bool,
    /// The point drawn snaps onto nothing of the sketch or the model, as the frame last said
    /// ([`SketchDraw::free_of_geometry`]): it is where the ray is.
    no_geometry: bool,
    /// The left trigger held snaps the shape's size to no steps, as the frame last said
    /// ([`SketchDraw::free_of_grid`]).
    no_grid: bool,
    /// What holds the point being drawn where it is, as lines to draw (the design's units,
    /// `vr_sketch_draw::guides`), and the line being drawn held level (`true`) or plumb with
    /// where its relation's glyph would stand (`vr_sketch_draw::axis_held`).
    guides: Vec<([f64; 3], [f64; 3])>,
    axis: Option<(bool, [f64; 3])>,
    /// The sketch's construction mode was turned on for the shape under way
    /// ([`SketchDraw::toggle_construction`]), whatever its tool: off again once it is made or ended.
    construction_item: bool,
    /// The right A asked for the shape's next point to be put down (a shape under way, the
    /// trigger not on it): done in this frame's step.
    advance: bool,
    /// The right trigger held with Trim in hand, and the trail of the last drag drawing back since
    /// it was let go (the design's units, and when).
    trim: Option<Trimming>,
    fading: Option<(Vec<[f64; 3]>, f64)>,
    /// The right B holds Trim ([`SketchDraw::hold_trim`]): the tool that was in hand before it
    /// (the drawing tool, and whether it was put down for Select), which is in hand again once B
    /// is let go; and whether B is still down.
    trim_from: Option<(&'static str, bool)>,
    trim_b: bool,
    /// The trail drawing back ([`SketchDraw::fading`]) is a deleting drag's.
    fading_deletes: bool,
    /// The trim under way is the one the B that holds Trim draws ([`TRIM_HOLD_DRAWS`]): it ends
    /// when B is let go, whatever the trigger does. And that B's one trim has been started.
    b_stroke: bool,
    b_stroke_done: bool,
    /// The press starting now is Select's stroke ([`SELECT_STROKE`]), for [`Trimming::selects`].
    stroke_selects: bool,
    /// What the last B with the left grip found, for `vr.state`.
    trim_note: Option<String>,
    /// The Origin widget has a plane selected outside a sketch (`origin_widget`): the tool ring
    /// shows as in a sketch, the tool in hand the one a drag on the plane draws with. And whether
    /// a drawing tool was used this session (else the plane starts on the corner rectangle).
    plane: bool,
    used: bool,
}

impl Default for SketchDraw {
    fn default() -> Self {
        SketchDraw {
            current: LINE,
            gesture: None,
            ours: None,
            shape: false,
            fold: None,
            dimension_since: None,
            polyline: None,
            variants: [0; bridge::FAMILIES.len()],
            picked_at: f64::NEG_INFINITY,
            out_since: f64::NEG_INFINITY,
            slid: None,
            construction_in: None,
            none: false,
            left_over: None,
            queued: None,
            relation: None,
            applied: Vec::new(),
            applied_on: Vec::new(),
            relations: Vec::new(),
            relations_for: None,
            relations_held: false,
            level: Level::Normal,
            centre: 0,
            snap_button: Button::default(),
            snap: false,
            fine: None,
            xy: [false; 2],
            adding: false,
            sides: SIDES,
            sides_changed: false,
            align_level: None,
            right_select: Button::default(),
            right_back: Button::default(),
            left_select: Button::default(),
            own_right: false,
            own_left: false,
            own_back: false,
            own_xy: [false; ACTIONS],
            back: false,
            model_snaps: bridge::ModelSnaps::default(),
            snapped: None,
            snapped_at: None,
            readout: None,
            readout_at: f64::NEG_INFINITY,
            last: None,
            clicks: false,
            one_line: false,
            no_geometry: false,
            no_grid: false,
            guides: Vec::new(),
            axis: None,
            construction_item: false,
            advance: false,
            trim: None,
            fading: None,
            trim_from: None,
            trim_b: false,
            fading_deletes: false,
            b_stroke: false,
            b_stroke_done: false,
            stroke_selects: false,
            trim_note: None,
            plane: false,
            used: false,
        }
    }
}

impl SketchDraw {
    /// Whether the right trigger holds a drawing (not one only watching a press on a face): the
    /// left X and Y are then the drawing's (the next tool, the one before), not the Browser
    /// menu's button.
    pub(crate) fn holding(&self) -> bool {
        self.gesture.as_ref().is_some_and(Gesture::owns)
    }

    /// Whether something is being drawn: the right trigger holds a drawing or a trim, or a shape
    /// is under way between its presses. The tool's figure at the laser's end is away meanwhile
    /// (`laser_tip::fade`).
    pub(crate) fn busy(&self) -> bool {
        self.holding() || self.shape
    }

    /// Whether the left hand is the drawing's: the right trigger holds a drawing (not a trim,
    /// which snaps nothing and leaves the left hand alone), or a shape it began is under way.
    fn active(&self) -> bool {
        self.gesture.as_ref().is_some_and(|g| g.owns() && !matches!(g.stage, Stage::Trim | Stage::Watching { .. })) || self.shape
    }

    /// The hand whose stick picks the level now (the left, while the drawing has it): it moves,
    /// turns, scrolls, undoes and redoes nothing meanwhile.
    pub(crate) fn modifier(&self) -> Option<usize> {
        self.active().then_some(LEFT)
    }

    /// Whether the right stick picks the drawing tool now: a sketch is open that the trigger draws
    /// in (`vr_sketch_draw::can_draw`). Its left and right then go through the kinds of shape.
    pub(crate) fn picks_tools(&self, app: &SolveApp) -> bool {
        bridge::can_draw(app) || (self.plane && app.tool.is_none() && !solidcraft_ui_egui::vr_tools::dialog_open(app))
    }

    /// The Origin widget has a plane selected outside a sketch (`ready`), or no longer: the tool
    /// ring shows as in a sketch, starting on the drawing tool last used this session, else the
    /// corner rectangle, a tool in hand.
    pub(crate) fn plane_ready(&mut self, ready: bool) {
        if ready && !self.plane {
            if !self.used {
                self.current = "sketch.rectangle.two_point";
                self.remember("sketch.rectangle.two_point");
            }
            self.none = false;
        }
        self.plane = ready;
    }

    /// Whether the right stick's up and down go through the ways of drawing the current kind of
    /// shape (otherwise they size the grab sphere): always, in a sketch the trigger draws in,
    /// whatever is selected (the host leaves the stick's up and down to the grab sphere while the
    /// right grip is held).
    pub(crate) fn picks_variants(&self, app: &SolveApp) -> bool {
        self.picks_tools(app)
    }

    /// How far the tool ring is in focus at `now` (0 to 1): while a shape is held or under way,
    /// and for [`CAROUSEL_AWAKE_SECONDS`] after the stick's last pick, coming in and going out
    /// over `sketch_draw::RING_FOCUS_SECONDS`.
    fn focus(&self, now: f64) -> f64 {
        if self.active() {
            return 1.0;
        }
        let since = now - self.picked_at;
        if !since.is_finite() || since < 0.0 {
            return 0.0;
        }
        let (awake, ease) = (solidcraft_vr::tune!(CAROUSEL_AWAKE_SECONDS), maths::ring_focus_seconds());
        (since / ease).min((awake + ease - since) / ease).clamp(0.0, 1.0)
    }

    /// How far the tool ring's outer tools (and its variant dots) stand out from the front one at
    /// `now` (0: drawn back into it, not shown; 1: out; a little past 1 as they pop out): popping
    /// out over [`RING_POP_SECONDS`] from a pick that found them in, staying out until
    /// [`CAROUSEL_AWAKE_SECONDS`] after the last pick, then drawing back in over
    /// [`RING_RETRACT_SECONDS`] (also while a shape is held: the controller stays quiet).
    fn spread(&self, now: f64) -> f64 {
        let since = now - self.picked_at;
        if !since.is_finite() {
            return 0.0;
        }
        let awake = solidcraft_vr::tune!(CAROUSEL_AWAKE_SECONDS).max(0.0);
        if since < awake {
            let t = ((now - self.out_since) / solidcraft_vr::tune!(RING_POP_SECONDS).max(0.01)).clamp(0.0, 1.0);
            // Out with a small overshoot (an ease-out "back").
            let (c1, u) = (1.70158 * solidcraft_vr::tune!(RING_POP_OVERSHOOT).max(0.0), t - 1.0);
            return 1.0 + (c1 + 1.0) * u * u * u + c1 * u * u;
        }
        let t = ((since - awake) / solidcraft_vr::tune!(RING_RETRACT_SECONDS).max(0.01)).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    }

    /// A pick of a drawing tool at `now`: the outer ones pop out again where they had drawn back
    /// in.
    fn pick_at(&mut self, now: f64) {
        if self.spread(now) < 0.5 {
            self.out_since = now;
        }
        self.picked_at = now;
    }

    /// Whether the stick's last pick was less than [`CAROUSEL_AWAKE_SECONDS`] before `now`.
    fn awake(&self, now: f64) -> bool {
        now - self.picked_at < solidcraft_vr::tune!(CAROUSEL_AWAKE_SECONDS)
    }

    /// The relations the selection fits now (`vr_sketch_draw::relations`, as last found for this
    /// design and selection), less those applied on it as it is; none while a shape is held or
    /// under way (the carousel lists the drawing tools then).
    fn fitting(&self, app: &SolveApp) -> Vec<&'static str> {
        // A selection left over from before the sketch opened is offered nothing.
        let left_over = self.left_over.as_ref().is_some_and(|(_, sel)| !sel.is_empty() && *sel == app.session.selection);
        if self.active() || left_over {
            return Vec::new();
        }
        let mut found = if self.relations_current(app) { self.relations.clone() } else { bridge::relations(app) };
        if self.applied_on == app.session.selection {
            found.retain(|r| !self.applied.contains(r));
        }
        found
    }

    /// Whether the relations last found were found for this design as it is and this selection;
    /// through a drag ([`SketchDraw::hold_relations`]) for this design and this selection, as
    /// the drag changes it.
    fn relations_current(&self, app: &SolveApp) -> bool {
        let s = &app.session;
        self.relations_for
            .as_ref()
            .is_some_and(|(uid, revision, selection)| *uid == s.uid && (self.relations_held || *revision == s.revision) && *selection == s.selection)
    }

    /// Told every frame, before anything asks for the relations: whether a drag or a value's
    /// change follows the hand (`SketchEdit::live`). The relations found are kept through it
    /// and found again once it has ended ([`RELATIONS_REST`]).
    pub(crate) fn hold_relations(&mut self, live: bool) {
        self.relations_held = live && solidcraft_vr::tune!(RELATIONS_REST) > 0.5;
    }

    /// The relations the selection fits found again where the design or the selection changed.
    fn refresh_relations(&mut self, app: &SolveApp) {
        if !self.relations_current(app) {
            self.relations = bridge::relations(app);
            self.relations_for = Some((app.session.uid, app.session.revision, app.session.selection.clone()));
        }
    }

    /// Whether relations are on offer (the right A's: `relation_row`, `relation_popup`): a sketch
    /// is open that the trigger draws in, no shape is held or under way, and the selection fits a
    /// relation ([`SketchDraw::fitting`]). The tool ring shows none of it.
    pub(crate) fn relating(&self, app: &SolveApp) -> bool {
        self.picks_tools(app) && !self.fitting(app).is_empty()
    }

    /// The relation in the middle of `list`: the last picked, else the first.
    fn shown_relation(&self, list: &[&'static str]) -> Option<&'static str> {
        self.relation.filter(|r| list.contains(r)).or_else(|| list.first().copied())
    }

    /// How far the carousel still has to slide at `now` (places right, places down).
    fn slide(&self, now: f64) -> (f64, f64) {
        let Some((direction, at)) = self.slid else { return (0.0, 0.0) };
        let (across, ways) = (maths::slide_left(now - at), maths::variant_left(now - at));
        match direction {
            Direction::Right => (across, 0.0),
            Direction::Left => (-across, 0.0),
            Direction::Down => (0.0, ways),
            Direction::Up => (0.0, -ways),
        }
    }

    /// The right A (Confirm) pressed with relations on offer: the one first in line (the last
    /// picked, else the first the selection fits) is applied to the selection
    /// (`vr_sketch_draw::relate`: one undo step, the selection kept) and leaves the list while
    /// the selection stays, the next one first in line.
    /// What to say at the hand and whether it was applied (a refusal changes nothing); `None`
    /// where there are no relations on offer. While the right grip drags
    /// (`dragging`) it is applied once the drag ends ([`SketchDraw::apply_queued`]): the drag folds
    /// its frames into one undo step, which would take it in.
    pub(crate) fn apply_relation(&mut self, app: &mut SolveApp, dragging: bool) -> Option<(String, bool)> {
        if !self.picks_tools(app) {
            return None;
        }
        self.refresh_relations(app);
        let list = self.fitting(app);
        let id = self.shown_relation(&list)?;
        if dragging {
            self.queued = Some(id);
            return Some((bridge::name(app, id), false));
        }
        Some(self.apply(app, id, &list, None))
    }

    /// The relation the right A asked for during a drag, applied now that the drag has ended (as
    /// [`SketchDraw::apply_relation`] applies one), on the selection as the drag left it; dropped
    /// where it no longer fits it.
    pub(crate) fn apply_queued(&mut self, app: &mut SolveApp) -> Option<(String, bool)> {
        let id = self.queued.take()?;
        self.refresh_relations(app);
        let list = self.fitting(app);
        list.contains(&id).then(|| self.apply(app, id, &list, None))
    }

    /// The relations the selection fits now, and the place among them of the one in the ring's
    /// middle: what the relation list at the laser shows (`relation_popup`). `None` where there
    /// are none on offer.
    pub(crate) fn relations_offered(&mut self, app: &SolveApp) -> Option<(Vec<&'static str>, usize)> {
        if !self.picks_tools(app) {
            return None;
        }
        self.refresh_relations(app);
        let list = self.fitting(app);
        let shown = self.shown_relation(&list)?;
        let at = list.iter().position(|r| *r == shown)?;
        Some((list, at))
    }

    /// The relation `id`, chosen in the relation list at the laser, applied to the selection as
    /// [`SketchDraw::apply_relation`] applies the one in the ring's middle (during a drag: once
    /// it ends). `None` where the selection no longer fits it.
    pub(crate) fn apply_picked(&mut self, app: &mut SolveApp, id: &'static str, dragging: bool) -> Option<(String, bool)> {
        self.apply_named(app, id, None, dragging)
    }

    /// [`SketchDraw::apply_picked`] for a relation said aloud (`spoken_sizes`): `mode` is which
    /// of Horizontal/Vertical's two the word named ("horizontal" or "vertical").
    pub(crate) fn apply_named(&mut self, app: &mut SolveApp, id: &'static str, mode: Option<&'static str>, dragging: bool) -> Option<(String, bool)> {
        if !self.picks_tools(app) {
            return None;
        }
        self.refresh_relations(app);
        let list = self.fitting(app);
        if !list.contains(&id) {
            return None;
        }
        self.relation = Some(id);
        if dragging {
            self.queued = Some(id);
            return Some((bridge::name(app, id), false));
        }
        Some(self.apply(app, id, &list, mode))
    }

    /// The relation `id` of `list` (the relations the selection fits) applied to the selection
    /// (`mode`: which of Horizontal/Vertical's two, where a word said so): what to say and
    /// whether it was applied.
    fn apply(&mut self, app: &mut SolveApp, id: &'static str, list: &[&'static str], mode: Option<&'static str>) -> (String, bool) {
        let name = bridge::name(app, id);
        // Normal/Construction is no relation: the selected curves switch, and it stays on offer.
        if id == bridge::CONSTRUCTION {
            return match bridge::construct(app) {
                Ok(construction) => {
                    self.last = Some("construction");
                    (solidcraft_ui_text::tr(if construction { "vr.made_construction" } else { "vr.made_normal" }).to_string(), true)
                }
                Err(why) => {
                    self.last = Some("refused");
                    (solidcraft_ui_text::format("vr.relation_refused", &[("relation", &name), ("why", &why)]), false)
                }
            };
        }
        match bridge::relate_as(app, id, mode) {
            Ok(()) => {
                if app.session.selection != self.applied_on {
                    self.applied_on = app.session.selection.clone();
                    self.applied.clear();
                }
                self.applied.push(id);
                let at = list.iter().position(|r| *r == id).unwrap_or(0);
                self.relation = (1..list.len()).filter_map(|k| list.get((at + k) % list.len()).copied()).find(|r| *r != id);
                self.last = Some("related");
                (solidcraft_ui_text::format("vr.relation_added", &[("relation", &name)]), true)
            }
            Err(why) => {
                self.last = Some("refused");
                (solidcraft_ui_text::format("vr.relation_refused", &[("relation", &name), ("why", &why)]), false)
            }
        }
    }

    /// Right B (Back), after a shape under way (which the drawing ends itself, [`SketchDraw::take`])
    /// and what the right grip holds (`SketchEdit::back`), in a sketch the trigger draws in: the
    /// selection cleared, if there is one (the carousel goes back to the tools); else the drawing
    /// tool put down (a running one with no shape stopped, the construction mode off): the trigger
    /// draws nothing until the stick picks a tool again. What to say (empty: a tick alone); `None`
    /// where it is Back's (a dialog, another tool, nothing left to put down).
    pub(crate) fn back(&mut self, app: &mut SolveApp) -> Option<String> {
        if !self.picks_tools(app) || self.shape {
            return None;
        }
        if !app.session.selection.is_empty() {
            bridge::clear_selection(app);
            self.last = Some("unselected");
            return Some(String::new());
        }
        if self.none {
            return None;
        }
        if bridge::running(app).is_some() {
            bridge::stop(app);
        }
        self.ours = None;
        self.none = true;
        self.set_construction(app, false);
        self.last = Some("put_down");
        Some(solidcraft_ui_text::tr("vr.did_stop_tool").to_string())
    }

    /// The right B, pressed in the open sketch with the left grip held and Select in hand
    /// ([`SketchDraw::select_in_hand`], the caller's to ask), holds Trim (`held`, every frame):
    /// Trim is in hand for as long as B is down, and what was in hand again once it is let go
    /// (a trim still held then is finished first). Not with a shape under way, whose B ends it as ever. Whether Trim was taken in
    /// hand by this call. Another tool picked meanwhile stays.
    pub(crate) fn hold_trim(&mut self, app: &mut SolveApp, held: bool) -> bool {
        let was_b = self.trim_b;
        self.trim_b = held && self.trim_from.is_some();
        if self.trim_b && !was_b {
            self.b_stroke_done = false;
        }
        match self.trim_from {
            None if held => {
                // Whatever the right hand was at ends first: a shape under way as B ends it (a
                // line's chain where it is, another shape's points dropped), a press held (a
                // light touch of the trigger is one) let go, a drawing tool stopped.
                if self.shape || !bridge::points(app).is_empty() {
                    bridge::end(app, self.ours.is_some());
                    self.shape_done(app);
                }
                self.gesture = None;
                self.trim = None;
                bridge::stop(app);
                if !bridge::can_draw(app) || app.tool.is_some() {
                    self.last = Some("trim_refused");
                    return false;
                }
                self.ours = None;
                self.trim_from = Some((self.current, self.none));
                self.current = bridge::TRIM;
                self.none = false;
                self.trim_b = true;
                (self.b_stroke, self.b_stroke_done) = (false, false);
                self.last = Some("trim_held");
                true
            }
            Some((was, none)) if !held && (self.gesture.is_none() || !bridge::can_draw(app)) => {
                self.trim_from = None;
                if self.current == bridge::TRIM && !self.none {
                    (self.current, self.none) = (was, none);
                    self.trim = None;
                    self.last = Some("trim_let_go");
                }
                false
            }
            _ => false,
        }
    }

    /// Select is in hand: no drawing tool, and no shape under way. The only tool the right B
    /// with the left grip holds Trim from.
    pub(crate) fn select_in_hand(&self) -> bool {
        self.none && !self.shape && self.trim_from.is_none()
    }

    /// Why [`SketchDraw::hold_trim`] would not take Trim in hand now, for the log.
    pub(crate) fn trim_hold_state(&self, app: &SolveApp) -> String {
        format!(
            "held already {}, press under way {}, shape {}, can draw {}, points {}, tool {:?}, none {}",
            self.trim_from.is_some(),
            self.gesture.is_some(),
            self.shape,
            bridge::can_draw(app),
            bridge::points(app).len(),
            app.tool.as_ref().map(|t| t.cmd),
            self.none
        )
    }

    /// What the last B with the left grip found (`vr.state`).
    pub(crate) fn note_trim(&mut self, note: String) {
        self.trim_note = Some(note);
    }

    /// How far the preview is tinted toward the error colour now (0 to 1): a trim that deletes
    /// is dragged, or its trail draws back ([`TRIM_DELETE_TINT`]).
    pub(crate) fn preview_tint(&self) -> f32 {
        let deleting = self.trim.as_ref().is_some_and(|trim| trim.dragged && trim.deletes) || (self.fading.is_some() && self.fading_deletes);
        if deleting { solidcraft_vr::tune!(TRIM_DELETE_TINT).clamp(0.0, 1.0) as f32 } else { 0.0 }
    }

    /// Whether Trim is the tool in hand (from the tool ring, or held by B).
    pub(crate) fn trims(&self, app: &SolveApp) -> bool {
        self.tool_shown(app) == Some(bridge::TRIM)
    }

    /// Whether the right trigger holds the press that starts a shape: the one that puts its first
    /// point down in the open sketch, or that opens a sketch to draw in (the microphone is open
    /// for as long, `spoken_sizes`). Not a press that puts a further point of the shape down.
    pub(crate) fn pressing(&self) -> bool {
        self.gesture.as_ref().is_some_and(|g| matches!(g.stage, Stage::Drawing { first: true } | Stage::Opening))
    }

    /// Whether the right A is the drawing's: the right trigger holds a press whose release ends
    /// something (a drawing, a trim, a press watched for a drag or a pull), which A then ends at
    /// once, or a shape is under way, whose next point A then puts down (`Take::commit`).
    pub(crate) fn commits(&self) -> bool {
        self.gesture.is_some() || self.shape
    }

    /// The left trigger holds the Dimension tool (`held`), as of `now`: shown as the tool in hand
    /// for the hold; let go, the tool in hand is shown again (the last drawing tool unchanged).
    /// Whether the key that adds to the selection is held (the left trigger in control mode A):
    /// Select's click on nothing then leaves what is selected.
    pub(crate) fn adding(&mut self, on: bool) {
        self.adding = on;
    }

    /// Whether a polygon tool is in hand (running, or the one a press starts): the left stick's
    /// up and down are then its number of sides.
    pub(crate) fn sides_in_hand(&self, app: &SolveApp) -> bool {
        self.tool_shown(app).is_some_and(bridge::has_sides)
    }

    /// The left stick pushed up (`more`) or down with a polygon tool in hand: one side more or
    /// one fewer for every polygon drawn from here on, by any of the polygon tools, and for the
    /// one under way at once. The number now (unchanged at either end); `None` with no polygon
    /// tool in hand.
    pub(crate) fn sides_step(&mut self, app: &mut SolveApp, more: bool) -> Option<u32> {
        if !self.sides_in_hand(app) {
            return None;
        }
        let sides = if more { self.sides.saturating_add(1) } else { self.sides.saturating_sub(1) }.clamp(SIDES_LEAST, SIDES_MOST);
        self.sides_changed |= sides != self.sides;
        self.sides = sides;
        self.keep_sides(app);
        Some(sides)
    }

    /// The polygon under way has the number of sides in hand: its "Sides" box takes it when the
    /// shape begins and when the stick changes it. A number put into the box otherwise (spoken)
    /// becomes the one in hand.
    fn keep_sides(&mut self, app: &mut SolveApp) {
        if !bridge::running(app).is_some_and(bridge::has_sides) || bridge::points(app).len() != 1 {
            return;
        }
        let held = bridge::sides(app);
        if let Some(sides) = held.filter(|_| !self.sides_changed) {
            self.sides = sides.clamp(SIDES_LEAST, SIDES_MOST);
            return;
        }
        if held != Some(self.sides) && bridge::set_size(app, "Sides", &self.sides.to_string()).is_err() {
            self.last = Some("sides_refused");
        }
        self.sides_changed = false;
    }

    pub(crate) fn dimension_held(&mut self, held: bool, now: f64) {
        self.dimension_since = if held { Some(self.dimension_since.unwrap_or(now)) } else { None };
    }

    /// The drawing tool whose icon stands over the right stick: the one running, else the one a
    /// press would start (the construction line for the Line with the sketch's construction mode
    /// on, from the stick or elsewhere); `None` while the stick picks no tool.
    pub(crate) fn tool_shown(&self, app: &SolveApp) -> Option<&'static str> {
        let none = self.none && bridge::running(app).is_none();
        self.picks_tools(app).then(|| if none { bridge::SELECT } else { shown_as(app, bridge::running(app).unwrap_or(self.current)) })
    }

    /// Whether the Select tool is in hand: a sketch is open that the trigger draws in, and no
    /// drawing tool is (B put it down, or the ring picked Select). The right trigger then does with
    /// the ray what the right grip does with the grab sphere (`sketch_edit`).
    pub(crate) fn selecting(&self, app: &SolveApp) -> bool {
        self.none && self.picks_tools(app) && bridge::running(app).is_none()
    }

    /// Whether Select's stroke is dragged now: the right A turns it (box and line), and opens no
    /// microphone.
    pub(crate) fn stroking(&self) -> bool {
        self.trim.as_ref().is_some_and(|trim| trim.selects)
    }

    /// The selection being dragged, once it is: a box (true) or a line (the Control layout view
    /// says which).
    pub(crate) fn stroke_boxed(&self) -> Option<bool> {
        self.trim.as_ref().filter(|trim| trim.selects && trim.dragged).map(|trim| trim.boxed)
    }

    /// With Select in hand, the right trigger's press in the open sketch that the Select tool's
    /// pick did not take (it is on none of the sketch's elements) is a selecting stroke's
    /// ([`SELECT_STROKE`]): no click to anything else, from the frame it goes down.
    pub(crate) fn take_stroke(&mut self, select: &mut Button) {
        if select_stroke_on() && self.gesture.as_ref().is_some_and(|g| g.stage == Stage::Region) {
            *select = Button::default();
        }
    }

    /// The trigger's press was taken by the Select tool's pick (`sketch_edit`): it is no click
    /// watched for a pull into Extrude.
    pub(crate) fn drop_region(&mut self) {
        if self.gesture.as_ref().is_some_and(|g| g.stage == Stage::Region) {
            self.gesture = None;
        }
    }

    /// The trigger's press outside a sketch is the microphone's (`trigger_call`): what was only
    /// watched for a drag or a pull becomes neither.
    pub(crate) fn drop_press(&mut self) {
        if self.gesture.as_ref().is_some_and(|g| !g.owns()) {
            self.gesture = None;
        }
    }

    /// The point drawn snaps onto nothing of the sketch or the model while `on` (control mode B's
    /// left trigger held, `control_mode::SketchKeys`): neither the headset's own snap nor the
    /// tool's inference holds it.
    pub(crate) fn free_of_geometry(&mut self, on: bool) {
        self.no_geometry = on;
    }

    /// The left trigger held snaps the shape's size to no steps while `on` (control mode A: it
    /// is not pulled far enough for the grid, `SNAP_GRID_PULL`).
    pub(crate) fn free_of_grid(&mut self, on: bool) {
        self.no_grid = on;
    }

    /// What holds the point being drawn where it is, as lines to draw (the design's units): from
    /// each point it is lined up with to where it is, and along what an inference took it from.
    pub(crate) fn guides(&self) -> &[([f64; 3], [f64; 3])] {
        &self.guides
    }

    /// The line being drawn would be made level (`true`) or plumb: where that relation's glyph
    /// would stand (the design's units), shown dimmed until the line is made.
    pub(crate) fn axis_glyph(&self) -> Option<(bool, [f64; 3])> {
        self.axis
    }

    /// The shape held or under way is made construction geometry, or normal again (control mode
    /// B's X, `control_mode::SketchKeys`): the sketch's construction mode on or off for it, off
    /// again once the shape is made or ended (the construction line picked on the ring keeps it).
    /// Whether it is on now; `None` with no shape held or under way.
    pub(crate) fn toggle_construction(&mut self, app: &mut SolveApp) -> Option<bool> {
        if !self.active() || bridge::running(app).is_none() {
            return None;
        }
        let on = !bridge::construction(app);
        self.set_construction(app, on);
        self.construction_item = on;
        Some(on)
    }

    /// The sketch's construction mode on (the construction line picked) or off (another tool), as
    /// this drawing turned it: it goes off again with the sketch (or another tool started) only
    /// where this turned it on.
    fn set_construction(&mut self, app: &mut SolveApp, on: bool) {
        if on || bridge::construction(app) || self.construction_in.is_some() {
            bridge::set_construction(app, on);
        }
        self.construction_in = if on { app.session.active_sketch } else { None };
    }

    /// The tool carousel over the right stick at the frame's time `now`, while the stick picks the
    /// drawing tool ([`SketchDraw::picks_tools`]), whatever is selected: the current tool in the middle ([`SketchDraw::tool_shown`]); the kinds of shape a
    /// flick left or right goes to either side of it, two each way (round past the ends, each at
    /// the way last chosen for it); the current kind's ways of drawing a flick up or down goes to
    /// above and below it (round past the ends, as the flick goes; with two, the other one on its
    /// side only); all where they are as the carousel slides into place after a change
    /// ([`maths::slide_left`]). Awake while up and down pick the way
    /// ([`SketchDraw::picks_variants`]).
    pub(crate) fn carousel(&self, app: &SolveApp, now: f64) -> Option<Carousel> {
        let cmd = self.tool_shown(app)?;
        // The left trigger holding the Dimension tool: it is the tool in hand for the hold, alone
        // in front (the others drawn in), growing in as the hold starts; let go, the tool in hand
        // comes back as it was.
        if let Some(since) = self.dimension_since {
            let appear = ((now - since) / solidcraft_vr::tune!(CAROUSEL_SWITCH_SECONDS).max(1e-3)).clamp(0.0, 1.0);
            return Some(Carousel {
                items: vec![CarouselItem { cmd: "sketch.dimension", across: 0.0, down: 0.0, middle: true }],
                awake: true,
                appear: if appear.is_finite() { appear } else { 1.0 },
                picked: true,
                ways: 0,
                focus: 1.0,
                spread: 0.0,
            });
        }
        // Awake (the front tool grown and outlined) while a shape is held or just after a pick.
        let awake = self.active() || self.awake(now);
        let focus = self.focus(now);
        let Some((f, v)) = bridge::family_of(cmd) else {
            return Some(Carousel {
                items: vec![CarouselItem { cmd, across: 0.0, down: 0.0, middle: true }],
                awake,
                appear: 1.0,
                picked: true,
                ways: 0,
                focus,
                spread: self.spread(now),
            });
        };
        let families = &bridge::FAMILIES;
        let n = families.len();
        let (dx, dy) = self.slide(now);
        let mut items = Vec::new();
        for k in -3_i32..=3 {
            let across = f64::from(k) + dx;
            if across.abs() > maths::CAROUSEL_REACH {
                continue;
            }
            let g = (f as i64 + i64::from(k)).rem_euclid(n as i64) as usize;
            let shown = if k == 0 {
                Some(cmd)
            } else {
                families.get(g).and_then(|ways| ways.get(self.variants.get(g).copied().unwrap_or(0).min(ways.len().saturating_sub(1))).copied())
            };
            if let Some(shown) = shown {
                items.push(CarouselItem { cmd: shown, across, down: if k == 0 { dy } else { 0.0 }, middle: k == 0 });
            }
        }
        // The kind's other ways of drawing are two dots, beyond the front place and before it:
        // just after a pick the new way grows out of one (the front one's `down` easing to 0) and
        // the one it was shrinks into the other.
        let ways = families.get(f).copied().unwrap_or(&[]);
        let m = ways.len();
        if m > 1 && dy != 0.0 {
            // Forward (up) went to the way before, back (down) to the next one.
            let old = if dy < 0.0 { (v + 1) % m } else { (v + m - 1) % m };
            if let Some(&shown) = ways.get(old) {
                items.push(CarouselItem { cmd: shown, across: dx, down: if dy < 0.0 { dy + 1.0 } else { dy - 1.0 }, middle: false });
            }
        }
        Some(Carousel { items, awake, appear: 1.0, picked: true, ways: m, focus, spread: self.spread(now) })
    }

    /// The tool `cmd` (a carousel entry: the construction line too) is the current one: its kind of
    /// shape comes back to it.
    fn remember(&mut self, cmd: &str) {
        if let Some((f, v)) = bridge::family_of(cmd)
            && let Some(kept) = self.variants.get_mut(f)
        {
            *kept = v;
        }
    }

    /// The right stick flicked `direction` at the frame's time `now` while it picks the drawing
    /// tool ([`SketchDraw::picks_tools`]): right and left go to the next kind of shape and the one
    /// before (round again past the ends), each at the way of drawing it last chosen for it; down
    /// and up, while they pick ([`SketchDraw::picks_variants`]), to that kind's next way of
    /// drawing it and the one before. A shape under way changes at once, keeping its first point
    /// (`vr_sketch_draw::switch`); with no tool running the choice is the one the next press
    /// starts. The carousel wakes ([`CAROUSEL_AWAKE_SECONDS`]) and slides. The tool chosen, when
    /// it is another one.
    pub(crate) fn flick(&mut self, app: &mut SolveApp, direction: Direction, now: f64) -> Option<&'static str> {
        if !self.picks_tools(app) {
            return None;
        }
        let families = &bridge::FAMILIES;
        let n = families.len();
        let cmd = self.tool_shown(app)?;
        let at = bridge::family_of(cmd);
        let (family, variant) = match (direction, at) {
            (Direction::Right, Some((f, _))) => ((f + 1) % n, None),
            (Direction::Left, Some((f, _))) => ((f + n - 1) % n, None),
            (Direction::Right, None) => (0, None),
            (Direction::Left, None) => (n - 1, None),
            (Direction::Down | Direction::Up, Some((f, v))) if self.picks_variants(app) => {
                let m = families.get(f)?.len();
                (f, Some(if direction == Direction::Down { (v + 1) % m } else { (v + m - 1) % m }))
            }
            _ => return None,
        };
        let variants = families.get(family)?;
        let ways = variants.len();
        let variant = variant.unwrap_or_else(|| self.variants.get(family).copied().unwrap_or(0)).min(ways.saturating_sub(1));
        // Trim only once a sketch is there to trim: passed over outside one (the Origin widget's
        // plane), up and down going on to the way after it, left and right to the kind's first.
        let variant = if variants.get(variant) == Some(&bridge::TRIM) && !bridge::can_draw(app) {
            match direction {
                Direction::Up => (variant + ways - 1) % ways,
                Direction::Down => (variant + 1) % ways,
                Direction::Left | Direction::Right => 0,
            }
        } else {
            variant
        };
        let next = *variants.get(variant)?;
        self.choose(app, next, direction, now)
    }

    /// The tool ring's entry `next` (`vr_sketch_draw::FAMILIES`) put in hand at the frame's time
    /// `now`, as the stick's flick `direction` onto it does ([`SketchDraw::flick`]; the favourite
    /// tools too, `quick_tools`): a shape under way changes at once, keeping its first point; the
    /// ring wakes and slides. The tool, when it is another one and could be taken (not Trim under
    /// a shape, nor outside a sketch; nor Select, which is not on the ring: the right B puts the
    /// tool down, [`SketchDraw::back`]).
    pub(crate) fn choose(&mut self, app: &mut SolveApp, next: &'static str, direction: Direction, now: f64) -> Option<&'static str> {
        if !self.picks_tools(app) || self.tool_shown(app) == Some(next) {
            return None;
        }
        let (family, variant) = bridge::family_of(next)?;
        if bridge::tool_of(next) == bridge::TRIM && !bridge::can_draw(app) {
            return None;
        }
        self.used = true;
        // The construction line draws with the Line (a line under way stays and becomes
        // construction), the sketch's construction mode on; any other tool turns it off.
        let tool = bridge::tool_of(next);
        if tool == bridge::TRIM {
            // Trim is the headset's own: a drawing tool running with no shape under way stops (one
            // with a shape under way keeps it).
            if !bridge::points(app).is_empty() {
                return None;
            }
            bridge::stop(app);
            if app.tool.is_some() {
                return None;
            }
            self.ours = None;
        } else if !(app.tool.is_none() || bridge::running(app) == Some(tool) || bridge::switch(app, tool)) {
            return None;
        }
        self.set_construction(app, next == bridge::CONSTRUCTION_LINE);
        self.none = false;
        if let Some(kept) = self.variants.get_mut(family) {
            *kept = variant;
        }
        self.current = tool;
        if self.ours.is_some() {
            self.ours = Some(tool);
        }
        self.fine = None;
        self.snapped_at = None;
        self.pick_at(now);
        self.slid = Some((direction, now));
        Some(next)
    }

    /// Hand `i`'s buttons this frame, as read: the right Select pressed in an open sketch (with no
    /// tool or a drawing tool open; `vr_sketch_draw::can_draw`) is the drawing's until let go, and
    /// pressed with nothing open on a flat face or a plane is watched for a drag (it selects as
    /// ever); the right B while a shape is under way ends it. While a shape is under way the left
    /// Select reads let go to everything else (until let go), and while the right trigger holds a
    /// drawing so do the left hand's actions on its X and Y.
    ///
    /// A button taken is read let go by the others until it is let go: taking it resets the
    /// state the frame reads it from, so held on it would read as a fresh press next frame.
    pub(crate) fn take(&mut self, i: usize, buttons: &mut [Button; ACTIONS], hand: &HandInput, t: Take<'_>) {
        match i {
            RIGHT => self.take_right(buttons, &t),
            LEFT => {
                self.snap_button = self.snap_button.next(hand.trigger);
                self.left_select = self.left_select.next(t.select);
                self.own_left = self.active() || (self.own_left && self.left_select.down);
                if self.own_left {
                    buttons[SELECT] = Button::default();
                }
                let holding = self.holding();
                for (k, button) in buttons.iter_mut().enumerate() {
                    let xy = k != GRAB && t.xy.get(k).copied().unwrap_or(false);
                    let Some(own) = self.own_xy.get_mut(k) else { continue };
                    *own = xy && (holding || (*own && button.down));
                    if *own {
                        *button = Button::default();
                    }
                }
            }
            _ => {}
        }
    }

    fn take_right(&mut self, buttons: &mut [Button; ACTIONS], t: &Take<'_>) {
        // The B that holds Trim is its trigger too, where set so ([`TRIM_HOLD_DRAWS`]).
        // The B that holds Trim draws its path itself, where set so ([`TRIM_HOLD_DRAWS`]): one
        // trim for each press of it, from the first frame the ray is free to where B is let go;
        // the trigger starts nothing meanwhile.
        let by_b = self.trim_b && solidcraft_vr::tune!(TRIM_HOLD_DRAWS) > 0.5;
        self.right_select = self.right_select.next(t.select);
        self.right_back = self.right_back.next(t.back);
        let select = self.right_select;
        self.clicks = t.clicks;
        if self.gesture.is_none() {
            self.b_stroke = false;
        }
        if let Some(gesture) = self.gesture.as_mut() {
            let let_go = if self.b_stroke { !self.trim_b } else { !select.down };
            // The right A while Select's stroke is dragged turns the box into the line and
            // back; it ends nothing.
            let turns = t.commit && gesture.stage == Stage::Trim && self.trim.as_ref().is_some_and(|trim| trim.selects);
            if turns && let Some(trim) = self.trim.as_mut() {
                trim.turn = true;
            }
            gesture.released |= let_go || (t.commit && !turns);
            gesture.committed |= t.commit && !turns;
        } else if by_b {
            if !self.b_stroke_done && t.free && !buttons[GRAB].down && bridge::can_draw(t.app) {
                self.gesture = Some(Gesture::new(Stage::Trim));
                (self.b_stroke, self.b_stroke_done) = (true, true);
            }
        } else if t.commit && self.shape {
            // A with a shape under way and the trigger not on it: its next point, in the step.
            self.advance = true;
        } else if select.pressed && t.free && !buttons[GRAB].down && !self.own_right && !t.dimension {
            if let Some((on, at, from)) = t.widget.clone().filter(|_| !bridge::can_draw(t.app)) {
                // On the Origin widget's selected plane: the press is this one's; a drag opens the
                // sketch there and draws from where it went down.
                let mut gesture = Gesture::new(Stage::Watching { on, at, widget: true });
                gesture.from = Some(from);
                self.gesture = Some(gesture);
            } else if bridge::can_draw(t.app) {
                // With no tool picked the press draws nothing: it selects as ever, watched for a
                // pull out of a closed region. With Trim in hand it trims.
                let stage = if self.none {
                    Stage::Region
                } else if self.current == bridge::TRIM {
                    Stage::Trim
                } else {
                    Stage::Drawing { first: false }
                };
                self.gesture = Some(Gesture::new(stage));
            } else if t.design_hand == RIGHT && vr_point::touched(t.app).is_none() {
                let chosen = match t.choice.clone() {
                    Some(under @ (Sel::Profile { .. } | Sel::Feature { .. })) => Some(Stage::Profile { behind: bridge::surface_of(t.app, &under), under }),
                    Some(on @ Sel::Face { point, .. }) => Some(Stage::Watching { at: [point.x, point.y, point.z], on, widget: false }),
                    _ => None,
                };
                if let Some(stage) = chosen {
                    self.gesture = Some(Gesture::new(stage));
                } else if let Some((on, at)) = bridge::face_at(t.app) {
                    self.gesture = Some(Gesture::new(Stage::Watching { on, at, widget: false }));
                } else if let Some(under) = bridge::profile_over(t.app) {
                    let behind = bridge::surface_of(t.app, &under);
                    self.gesture = Some(Gesture::new(Stage::Profile { under, behind }));
                }
            }
        }
        self.own_right = self.holding() || (self.own_right && select.down);
        if self.own_right {
            buttons[SELECT] = Button::default();
        }
        if self.right_back.pressed && self.shape && !t.on_arc {
            self.back = true;
            self.own_back = true;
        }
        self.own_back &= self.right_back.down;
        if self.own_back {
            buttons[BACK] = Button::default();
        }
    }

    /// One frame, after the design's pointer pointed (the running tool's next point follows the
    /// right ray, `vr_point::hover`): the press started, the press on a face opening a sketch once
    /// dragged, the tool cycled, the next point moved by the left hand's fine control and snap,
    /// the point put down where the trigger is let go, a shape ended by B; the preview in the
    /// room (`design`) as the point now is, and the readout.
    pub(crate) fn step(&mut self, app: &mut SolveApp, design: &mut DesignPointer, handles: &mut crate::handles::Handles, s: Step<'_>) -> Stepped {
        let mut out = Stepped::default();
        self.centre = s.centre;
        // Free of the sketch's elements, a line is pulled level or plumb by nothing either.
        bridge::free_axis(self.no_geometry);
        bridge::align_anywhere(solidcraft_vr::tune!(ALIGN_ANYWHERE) > 0.5);
        bridge::angle_both_ways(solidcraft_vr::tune!(ANGLE_BOTH_WAYS) > 0.5);
        // With no shape under way, no line ends level or plumb with a point (`follow` sets it).
        if !self.active() {
            bridge::align_angle(None, None);
            self.align_level = None;
        }
        // Another sketch open (or none): the selection it opened with is left over (offered no
        // relations), and a tool B put down is picked again; the left-over selection changed, it
        // no longer counts.
        let sketch = app.session.active_sketch;
        if self.left_over.as_ref().map(|(s, _)| *s) != sketch {
            self.left_over = sketch.map(|s| (s, app.session.selection.clone()));
            // A sketch starts on Select, unless a drawing tool already runs in it.
            self.none = bridge::running(app).is_none();
        } else if let Some((_, selection)) = self.left_over.as_mut()
            && *selection != app.session.selection
        {
            selection.clear();
        }
        // The relations the selection fits (the right A's: `relation_row`, `relation_popup`).
        if self.picks_tools(app) {
            self.refresh_relations(app);
        }
        let ray = s.transform.zip(s.hands[RIGHT].aim.as_ref()).and_then(|(t, aim)| crate::model_ray(t, aim));
        let left = &s.hands[LEFT];
        let (x, y) = (left.primary && !self.xy[0], left.secondary && !self.xy[1]);
        self.xy = [left.primary, left.secondary];
        // The tool running is the current one (as the tool arc or the window chose it); one this
        // did not start, or no longer running, is not this one's to stop.
        let running = bridge::running(app);
        if self.ours.is_some() && running != self.ours {
            self.ours = None;
        }
        // The construction mode this turned on goes off with its sketch, and with another tool
        // started (the tool arc, the window): nothing else is drawn as construction by it.
        if let Some(sketch) = self.construction_in
            && (app.session.active_sketch != Some(sketch) || (running.is_some_and(|cmd| cmd != LINE) && !self.construction_item))
        {
            self.set_construction(app, false);
        }
        if let Some(cmd) = running {
            self.current = cmd;
            self.none = false;
            self.remember(shown_as(app, cmd));
        }
        // A shape made, or ended elsewhere (the window's Esc, a tool started over it).
        if self.shape && bridge::points(app).is_empty() && !self.holding() {
            self.shape_done(app);
        }
        // A sketch a drag opened and the first shape drawn in it are one undo step, as a Trim
        // drag's trims are (back to before the sketch: Undo takes the sketch, and with it its
        // automatic border, away with that shape; Redo brings both back). Folded until the shape
        // is made or given up.
        if let Some(depth) = self.fold {
            if app.session.undo.len() > depth + 1 {
                app.session.undo.truncate(depth + 1);
            }
            if !self.shape && self.gesture.is_none() {
                self.fold = None;
            }
        }
        if let Some(mut gesture) = self.gesture.take()
            && self.started(app, design, &mut gesture, ray, &s, &mut out)
        {
            self.gesture = Some(gesture);
        }
        // A press in a closed region: the hand gone along its aim before the ray swept into a
        // drawing is a pull into Extrude; swept first, it is a drawing and no pull.
        let pull = self.gesture.as_mut().and_then(|g| {
            if g.released || g.drag.is_some_and(|d| d.dragged()) {
                g.pull = None;
            }
            let watch = g.pull.as_ref()?;
            // On a finished sketch only once the press was decided a pull ([`decide`]).
            if matches!(g.stage, Stage::Profile { .. }) && g.decided != Some(true) {
                return None;
            }
            let aim = s.hands[RIGHT].aim?;
            let travel: f64 = (0..3).map(|k| (aim.position[k] - watch.from[k]) * watch.normal[k]).sum();
            (travel.is_finite() && travel.abs() > solidcraft_vr::tune!(PULL_METRES)).then(|| watch.clone())
        });
        if let Some(watch) = pull {
            self.pull_out(app, handles, watch, &mut out);
        }
        // X and Y while the trigger holds a drawing: the next tool, or the one before (with no
        // tool yet, a sketch still opening on a face, the one it starts with).
        if (x || y)
            && self.active()
            && self.holding()
            && let Some(next) = maths::next_tool(&CYCLE, self.current, x)
            && (app.tool.is_none() || bridge::switch(app, next))
        {
            // Off the construction line too: the cycle's tools draw normal geometry.
            self.set_construction(app, false);
            self.current = next;
            self.remember(next);
            if self.ours.is_some() {
                self.ours = Some(next);
            }
            self.fine = None;
            out.pulses[LEFT] = Some(Pulse::TICK);
        }
        if self.active() {
            self.follow(app, ray, left, s.pointing, &mut out);
        } else {
            self.fine = None;
            self.snapped_at = None;
            // Where a press would put the first point: shown before the press (none with no tool
            // picked: a press draws nothing).
            // Trim snaps nothing.
            self.snapped = if self.none || self.current == bridge::TRIM { None } else { self.geometry_snap(app, ray, s.pointing) };
            if let Some(snap) = self.snapped.as_ref().filter(|_| bridge::running(app).is_some()) {
                bridge::set_snap(app, snap);
            }
        }
        if let Some(gesture) = self.gesture.take() {
            if gesture.released && gesture.stage == Stage::Trim {
                self.trim_released(app, &s, &mut out);
            } else if gesture.released {
                self.let_go(app, &gesture, s.pointing, &mut out);
            } else {
                self.gesture = Some(gesture);
            }
        }
        // The right A with a shape under way: its next point where the ray is, as a press and
        // release of the trigger there puts it.
        if std::mem::take(&mut self.advance) && self.shape && self.gesture.is_none() && bridge::can_draw(app) {
            let press = Gesture { new: false, released: true, committed: true, ..Gesture::new(Stage::Drawing { first: false }) };
            self.let_go(app, &press, s.pointing, &mut out);
        }
        if std::mem::take(&mut self.back) && self.shape {
            bridge::end(app, self.ours.is_some());
            self.gesture = None;
            self.shape_done(app);
            self.last = Some("ended");
            out.pulses[RIGHT] = Some(Pulse::TICK);
            out.said[RIGHT] = Some(solidcraft_ui_text::tr("vr.draw_ended").to_string());
        }
        if !self.active() && !bridge::can_draw(app) {
            self.snapped = None;
        }
        // A polygon under way has the sides in hand (before its preview is drawn).
        self.keep_sides(app);
        // The preview as the point is now, and the readout. (Where the point is snapped is
        // marked at the laser's end: `snap_at`, `laser_tip::snap`.)
        if let Some(t) = s.transform.filter(|_| self.active()) {
            design.preview = room_preview(app, design, t);
        }
        // What the tool's own snapping holds the point by (lined up with a point, along a line's
        // extension), and the relation the line under way will get, for the frame to show.
        let tool_runs = bridge::running(app).is_some();
        let lined = !self.guides.is_empty();
        self.guides = if tool_runs && !self.no_geometry && self.snapped.is_none() { bridge::guides(app) } else { Vec::new() };
        // A line at a set angle ended level or plumb with the point the pointer is snapped onto:
        // the guide from that point to the line's end.
        if let Some(snap) = self.snapped.as_ref()
            && let Some(end) = bridge::angle_aligned(app).and_then(|(end, _)| bridge::plane_point(app, end))
        {
            self.guides.push((snap.world, end));
        }
        // A tick as the point comes into line with something.
        if !lined && !self.guides.is_empty() && out.pulses[RIGHT].is_none() {
            out.pulses[RIGHT] = Some(STEPPED);
        }
        self.axis = s.transform.filter(|_| tool_runs && self.active()).and_then(|t| bridge::axis_held(app, crate::sketch_edit::glyph_size() / t.scale));
        // The trim's trail, dashed, while it is dragged, and drawing back from its start once let
        // go.
        if let Some(t) = s.transform {
            let fade = solidcraft_vr::tune!(TRIM_FADE_SECONDS).max(0.01);
            if self.fading.as_ref().is_some_and(|(_, at)| s.now - at >= fade) {
                self.fading = None;
            }
            let shown = match (&self.trim, &self.fading) {
                (Some(trim), _) if trim.dragged && !(trim.selects && trim.boxed) => Some((trim.trail.as_slice(), 0.0)),
                (_, Some((trail, at))) => Some((trail.as_slice(), ((s.now - at) / fade).clamp(0.0, 1.0))),
                _ => None,
            };
            if let Some((trail, gone)) = shown {
                let room: Vec<[f64; 3]> = trail.iter().map(|p| t.apply(*p)).collect();
                let skip = (room.len() as f64 * gone) as usize;
                let room = room.get(skip..).unwrap_or(&[]);
                let room_left = crate::PREVIEW_SEGMENTS.saturating_sub(design.preview.len());
                design.preview.extend(dashes(room, solidcraft_vr::tune!(TRIM_DOT_METRES), solidcraft_vr::tune!(TRIM_GAP_METRES)).into_iter().take(room_left));
            }
            // Select's box: its outline, solid while it takes what is inside it and dashed
            // while it takes what it touches, as the window draws its own.
            if let Some(trim) = self.trim.as_ref().filter(|trim| trim.dragged && trim.selects && trim.boxed) {
                let corners: Vec<[f64; 3]> =
                    bridge::box_corners(trim.start, trim.end, trim.right).iter().filter_map(|p| bridge::plane_point(app, *p)).map(|p| t.apply(p)).collect();
                if let [a, b, c, d] = corners.as_slice() {
                    let round = [*a, *b, *c, *d, *a];
                    let sides: Vec<[[f64; 3]; 2]> = if trim.crossing() {
                        dashes(&round, solidcraft_vr::tune!(BOX_DASH_METRES), solidcraft_vr::tune!(BOX_GAP_METRES))
                    } else {
                        round.windows(2).filter_map(|pair| Some([*pair.first()?, *pair.get(1)?])).collect()
                    };
                    let room_left = crate::PREVIEW_SEGMENTS.saturating_sub(design.preview.len());
                    design.preview.extend(sides.into_iter().take(room_left));
                }
            }
            // The pieces the drag would remove, drawn over the sketch's own while it is held.
            if let Some(trim) = self.trim.as_ref().filter(|trim| trim.dragged) {
                for piece in &trim.removed {
                    let room: Vec<[f64; 3]> = piece.iter().map(|p| t.apply(*p)).collect();
                    let room_left = crate::PREVIEW_SEGMENTS.saturating_sub(design.preview.len());
                    design.preview.extend(room.windows(2).filter_map(|pair| Some([*pair.first()?, *pair.get(1)?])).take(room_left));
                }
            }
        }
        let shown = self.active() || self.snapped.is_some();
        if !shown {
            self.readout = None;
        } else if s.now - self.readout_at >= READOUT_EVERY || self.readout.is_none() {
            self.readout = readout(app, self.current, (self.level, self.centre), self.snap, self.snapped.as_ref().map(|s| s.kind));
            self.readout_at = s.now;
        }
        out
    }

    /// What the drawn point snaps onto with the right ray this frame (`vr_sketch_draw::snap`):
    /// while it points into an open sketch the trigger draws in, not while the left stick sets the
    /// point finely. What it was snapped onto holds it a little longer.
    fn geometry_snap(&mut self, app: &SolveApp, ray: Option<([f64; 3], [f64; 3])>, pointing: bool) -> Option<bridge::Snap> {
        let (origin, direction) = ray.filter(|_| pointing && self.fine.is_none() && !self.no_geometry && bridge::can_draw(app))?;
        self.model_snaps.refresh(app, crate::sketch_edit::keep_model_snaps());
        // Switched off for measuring (`sketch_edit::SNAP_MODEL_EDGES`): no edges measured onto.
        self.model_snaps.measure_edges(crate::sketch_edit::snap_model_edges());
        let reach =
            bridge::Reach { points: solidcraft_vr::tune!(SNAP_POINT_DEGREES), curves: solidcraft_vr::tune!(SNAP_CURVE_DEGREES), hold: SNAP_HOLD };
        bridge::snap(app, &self.model_snaps, origin, direction, reach, self.snapped.as_ref())
    }

    /// The gesture's start and its stage before the point follows: a press on a face opening a
    /// sketch once dragged, the sketch opened starting the drawing, the press in a sketch putting
    /// the first point down (the tool started first when none runs). Whether it goes on.
    fn started(
        &mut self,
        app: &mut SolveApp,
        design: &mut DesignPointer,
        g: &mut Gesture,
        ray: Option<([f64; 3], [f64; 3])>,
        s: &Step<'_>,
        out: &mut Stepped,
    ) -> bool {
        // (The Origin widget's press comes with its own: the origin where it snapped there.)
        if g.new && g.from.is_none() {
            g.from = ray;
        }
        // With Select in hand, a press on none of the sketch's elements: a selecting stroke,
        // drawn and followed as a trim's path is.
        if g.stage == Stage::Region && g.new && select_stroke_on() {
            g.stage = Stage::Trim;
            self.stroke_selects = true;
        }
        if g.stage == Stage::Trim {
            return self.trimming(app, design, g, ray, s, out);
        }
        // On a shown sketch's closed shape, nothing open: only watched for a pull across its plane
        // while the trigger is held (the press selected it as ever).
        if let Stage::Profile { under, behind } = &g.stage {
            let behind = behind.clone();
            if std::mem::take(&mut g.new) {
                let sketch = match under {
                    Sel::Profile { sketch, .. } => *sketch,
                    Sel::Feature { id } => *id,
                    _ => return false,
                };
                g.pull = ray.zip(s.transform).zip(s.hands[RIGHT].aim).zip(s.ball).and_then(|((((origin, direction), t), aim), ball)| {
                    let (at, normal) = bridge::on_sketch_plane(app, sketch, origin, direction)?;
                    Some(PullWatch {
                        profiles: Vec::new(),
                        under: Some(under.clone()),
                        at,
                        from: aim.position,
                        normal: room_way(t, at, normal)?,
                        ball,
                    })
                });
            }
            if g.released {
                return false;
            }
            let Some(watch) = g.pull.clone() else { return false };
            // Pull or draw: whichever the hand does first, then for good.
            if g.decided.is_none() {
                let pull = s.hands[RIGHT].aim.map_or(0.0, |aim| {
                    let travel: f64 = (0..3).map(|k| (aim.position[k] - watch.from[k]) * watch.normal[k]).sum();
                    travel.abs() / solidcraft_vr::tune!(PULL_METRES).max(1e-4)
                });
                let sweep = ray.and_then(|(origin, direction)| maths::swept(watch.at, origin, direction)).unwrap_or(0.0)
                    / solidcraft_vr::tune!(OPEN_SKETCH_DEGREES).max(0.1);
                g.decided = decide(if pull.is_finite() { pull } else { 0.0 }, sweep, behind.is_some());
            }
            match (g.decided, behind) {
                // A drawing: a new sketch on the face or plane under this one, from the press.
                (Some(false), Some(on)) => {
                    g.pull = None;
                    g.drag = None;
                    g.stage = Stage::Watching { on, at: watch.at, widget: false };
                }
                _ => return true,
            }
        }
        // In the open sketch with no tool picked: only watched for a pull out of a closed region
        // while the trigger is held (the press selected as ever).
        if g.stage == Stage::Region {
            if std::mem::take(&mut g.new) {
                let pulls = solidcraft_vr::tune!(PULL_IN_SKETCH) > 0.5;
                g.pull = ray.filter(|_| pulls).zip(s.hands[RIGHT].aim).zip(s.ball).and_then(|(((origin, direction), aim), ball)| {
                    let (profiles, at) = bridge::profiles_at(app, origin, direction)?;
                    let normal = room_way(s.transform?, at, bridge::normal(app)?)?;
                    Some(PullWatch { profiles, under: None, at, from: aim.position, normal, ball })
                });
            }
            return !g.released && g.pull.is_some();
        }
        if let Stage::Watching { on, at, widget } = &g.stage {
            g.new = false;
            if g.released {
                return false;
            }
            if g.drag.is_none() {
                g.drag = Drag::new(*at);
            }
            if g.drag.is_none() {
                return false;
            }
            let Some((origin, direction)) = ray else { return true };
            // Past its own sweep ([`OPEN_SKETCH_DEGREES`], wider than a click's): a trigger
            // pull's twitch opens no sketch.
            if !maths::swept(*at, origin, direction).is_some_and(|a| a > solidcraft_vr::tune!(OPEN_SKETCH_DEGREES)) {
                return true;
            }
            // From the Origin widget with Select in hand, a drag draws nothing.
            if *widget && self.none {
                return false;
            }
            let on = on.clone();
            let depth = app.session.undo.len();
            if let Err(why) = bridge::sketch_on(app, &on) {
                out.said[RIGHT] = Some(why);
                self.last = Some("refused");
                return false;
            }
            // The sketch this opens and the first shape drawn in it are one undo step.
            self.fold = Some(depth);
            out.pulses[RIGHT] = Some(STARTED);
            g.stage = Stage::Opening;
            // Under way from here: B ends it (the sketch stays, nothing is undone).
            self.shape = true;
        }
        if g.stage == Stage::Opening {
            g.new = false;
            if !bridge::can_draw(app) {
                return !g.released;
            }
            let Some((origin, direction)) = g.from else { return false };
            if !self.first_point(app, design, origin, direction, out) {
                return false;
            }
            // The press was a while ago: the next point follows the ray as it is now.
            if let Some((origin, direction)) = ray {
                vr_point::hover(app, &mut design.picks, origin, direction);
            }
            g.stage = Stage::Drawing { first: true };
            g.drag = bridge::on_plane(app, origin, direction).and_then(Drag::dragging);
            return true;
        }
        if g.new {
            g.new = false;
            if !bridge::can_draw(app) {
                return false;
            }
            let Some((origin, direction)) = ray else { return false };
            design.hand = RIGHT;
            // In a closed region (before a tool starting clears what is selected): watched for a
            // pull into Extrude.
            let pulls = solidcraft_vr::tune!(PULL_IN_SKETCH) > 0.5;
            g.pull = bridge::profiles_at(app, origin, direction).filter(|_| pulls).zip(s.hands[RIGHT].aim).zip(s.ball).and_then(|(((profiles, at), aim), ball)| {
                let normal = room_way(s.transform?, at, bridge::normal(app)?)?;
                Some(PullWatch { profiles, under: None, at, from: aim.position, normal, ball })
            });
            let first = bridge::points(app).is_empty();
            if first && !self.first_point(app, design, origin, direction, out) {
                return false;
            }
            g.stage = Stage::Drawing { first };
            g.drag = bridge::on_plane(app, origin, direction).and_then(Drag::new);
            self.shape = true;
            return true;
        }
        if !bridge::can_draw(app) {
            // The sketch closed, or a dialog opened, under the drawing.
            self.shape = false;
            return false;
        }
        if let (Some(drag), Some((origin, direction))) = (g.drag.as_mut(), ray)
            && drag.update(origin, direction)
        {
            out.pulses[RIGHT] = Some(STARTED);
        }
        true
    }

    /// A frame of the right trigger held with Trim in hand: the press noted where the ray meets the
    /// sketch's plane; once the ray has gone [`TRIM_DRAG_METRES`] from there it is a drag, its way
    /// a dashed trail and the path SolidCraft's own Trim Along Path takes (`sketch.trim.path`):
    /// the pieces the path would remove are asked for as it grows (the command's dry run) and
    /// shown, and trimmed together when the trigger is let go. Whether it goes on.
    fn trimming(
        &mut self,
        app: &mut SolveApp,
        design: &mut DesignPointer,
        g: &mut Gesture,
        ray: Option<([f64; 3], [f64; 3])>,
        s: &Step<'_>,
        out: &mut Stepped,
    ) -> bool {
        let at = ray.and_then(|(origin, direction)| bridge::on_sketch(app, origin, direction));
        if std::mem::take(&mut g.new) {
            design.hand = RIGHT;
            let selects = std::mem::take(&mut self.stroke_selects);
            let Some(at) = at.filter(|_| bridge::can_draw(app)) else { return false };
            self.fading = None;
            self.trim = Some(Trimming {
                start: at,
                dragged: false,
                path: Vec::new(),
                trail: Vec::new(),
                removed: Vec::new(),
                asked: f64::NEG_INFINITY,
                deletes: false,
                left_at: f64::NEG_INFINITY,
                crossed: Vec::new(),
                checked: 0,
                selects,
                boxed: selects,
                turn: false,
                right: selects.then(|| stroke_right(app, ray, s.transform)).flatten().unwrap_or([1.0, 0.0]),
                end: at,
                asked_end: None,
                taken: Vec::new(),
            });
            return true;
        }
        if g.released {
            return true;
        }
        if !bridge::can_draw(app) {
            self.trim = None;
            return false;
        }
        let scale = s.transform.map_or(1.0, |t| t.scale);
        let by_b = self.b_stroke;
        let Some(trim) = self.trim.as_mut() else { return true };
        // The left trigger held makes it delete (and still does just after it is let go); where
        // B draws the path, the right trigger does as well.
        let pulled = |i: usize| s.pulls.get(i).is_some_and(|pull| f64::from(*pull) >= solidcraft_vr::tune!(TRIM_DELETE_PULL).clamp(0.05, 1.0));
        if !trim.selects && (pulled(LEFT) || (by_b && pulled(RIGHT))) {
            trim.left_at = s.now;
        }
        let deletes = s.now - trim.left_at <= TRIM_DELETE_LINGER_SECONDS;
        let switched = std::mem::replace(&mut trim.deletes, deletes) != deletes && trim.dragged;
        let Some(at) = at else { return true };
        if !trim.dragged {
            let moved = (at[0] - trim.start[0]).hypot(at[1] - trim.start[1]) * scale;
            if !(moved >= solidcraft_vr::tune!(TRIM_DRAG_METRES)) {
                return true;
            }
            trim.dragged = true;
            trim.path.push(trim.start);
            trim.trail.extend(bridge::plane_point(app, trim.start));
        }
        if trim.selects {
            // Select's stroke. Its path is kept from where the press went down, whichever way
            // it is read: as a box from there to the pointer, or as the line the pointer drew.
            // The right A changes how it is read, so what was dragged already counts either
            // way. What it would take is shown over the sketch, and joins the selection when
            // it is let go.
            trim.end = at;
            let far = trim.path.last().is_none_or(|last| (at[0] - last[0]).hypot(at[1] - last[1]) * scale >= solidcraft_vr::tune!(TRIM_STEP_METRES));
            let grown = far && trim.path.len() < TRIM_TRAIL_POINTS;
            if grown {
                trim.path.push(at);
                trim.trail.extend(bridge::plane_point(app, at));
            }
            let turned = std::mem::take(&mut trim.turn);
            if turned {
                trim.boxed = !trim.boxed;
                (trim.checked, trim.asked_end) = (0, None);
                trim.crossed.clear();
                out.said[RIGHT] = Some(solidcraft_ui_text::tr(if trim.boxed { "vr.select_box" } else { "vr.select_line" }).to_string());
            }
            let taken = if trim.boxed {
                // Asked again once the pointer has gone a step.
                let asks = trim.asked_end.is_none_or(|last| (at[0] - last[0]).hypot(at[1] - last[1]) * scale >= solidcraft_vr::tune!(TRIM_STEP_METRES));
                asks.then(|| {
                    trim.asked_end = Some(at);
                    bridge::box_curves(app, trim.start, at, trim.right, trim.crossing())
                })
            } else {
                // The path's new pieces (all of it just after a turn).
                (grown || turned).then(|| {
                    for id in bridge::crossed_curves(app, &trim.path, trim.checked) {
                        if !trim.crossed.contains(&id) {
                            trim.crossed.push(id);
                        }
                    }
                    trim.checked = trim.path.len().saturating_sub(1);
                    trim.crossed.clone()
                })
            };
            if let Some(taken) = taken {
                if taken.len() > trim.taken.len() || turned {
                    out.pulses[RIGHT] = Some(STEPPED);
                }
                trim.removed = taken.iter().map(|id| bridge::curve_outline(app, id).iter().filter_map(|p| bridge::plane_point(app, *p)).collect()).collect();
                trim.taken = taken;
            }
            return true;
        }
        // Another point of the path once the ray has gone far enough from the last one.
        let far = trim.path.last().is_none_or(|last| (at[0] - last[0]).hypot(at[1] - last[1]) * scale >= solidcraft_vr::tune!(TRIM_STEP_METRES));
        let grown = far && trim.path.len() < TRIM_TRAIL_POINTS;
        if grown {
            trim.path.push(at);
            trim.trail.extend(bridge::plane_point(app, at));
        }
        if switched {
            out.pulses[RIGHT] = Some(STEPPED);
            out.said[RIGHT] = Some(if deletes { solidcraft_ui_text::tr("vr.trim_deletes").to_string() } else { bridge::name(app, bridge::TRIM) });
        }
        if !grown && !switched {
            return true;
        }
        if deletes {
            // The curves the path crosses, whole: only its new pieces are looked at.
            let more = bridge::crossed_curves(app, &trim.path, trim.checked);
            trim.checked = trim.path.len().saturating_sub(1);
            let before = trim.crossed.len();
            for id in more {
                if !trim.crossed.contains(&id) {
                    trim.crossed.push(id);
                }
            }
            if trim.crossed.len() > before || switched {
                if trim.crossed.len() > before {
                    out.pulses[RIGHT] = Some(STEPPED);
                }
                trim.removed = trim
                    .crossed
                    .iter()
                    .map(|id| bridge::curve_outline(app, id).iter().filter_map(|p| bridge::plane_point(app, *p)).collect())
                    .collect();
            }
            return true;
        }
        // What the path would remove so far, asked no oftener than the dry run is worth.
        if switched || s.now - trim.asked >= solidcraft_vr::tune!(TRIM_ASK_SECONDS).max(0.0) {
            trim.asked = s.now;
            let removed: Vec<Vec<[f64; 3]>> =
                bridge::trim_path_preview(app, &trim.path).iter().map(|piece| piece.iter().filter_map(|p| bridge::plane_point(app, *p)).collect()).collect();
            if removed.len() > trim.removed.len() {
                out.pulses[RIGHT] = Some(STEPPED);
            }
            trim.removed = removed;
        }
        true
    }

    /// Select's press that took nothing (a click on none of the sketch's elements, or a drag
    /// whose box or line met none: a click with the hand not quite still is such a drag) leaves
    /// nothing selected, but with the key that adds to the selection held, when what is selected
    /// stays. Whether it cleared a selection.
    fn unselect_missed(&mut self, app: &mut SolveApp) -> bool {
        if self.adding || app.session.selection.is_empty() {
            return false;
        }
        bridge::clear_selection(app);
        true
    }

    /// The right trigger let go with Trim in hand: a press that was no drag trims the piece the
    /// pointer is on (the curve nearest it within [`TRIM_PICK_METRES`], as Trim's click there);
    /// a drag trims every piece its path crossed (Trim Along Path: one undo step), and its trail
    /// draws back. What it did is felt (and a refusal said).
    fn trim_released(&mut self, app: &mut SolveApp, s: &Step<'_>, out: &mut Stepped) {
        let Some(mut trim) = self.trim.take() else { return };
        if trim.selects && trim.boxed && trim.dragged {
            // What the box takes as it is let go joins the selection.
            let taken = bridge::box_curves(app, trim.start, trim.end, trim.right, trim.crossing());
            solidcraft_ui_egui::vr_sketch_edit::select_curves(app, &taken);
            self.last = Some(if taken.is_empty() { "box_took_nothing" } else { "box_selected" });
            if !taken.is_empty() || self.unselect_missed(app) {
                out.pulses[RIGHT] = Some(Pulse::TICK);
            }
            return;
        }
        if trim.selects {
            if trim.dragged {
                // Everything the line crossed, to where the pointer was last, joins the
                // selection; the trail draws back.
                trim.path.push(trim.end);
                for id in bridge::crossed_curves(app, &trim.path, trim.checked) {
                    if !trim.crossed.contains(&id) {
                        trim.crossed.push(id);
                    }
                }
                solidcraft_ui_egui::vr_sketch_edit::select_curves(app, &trim.crossed);
                self.last = Some(if trim.crossed.is_empty() { "stroke_crossed_nothing" } else { "stroke_selected" });
                if !trim.crossed.is_empty() || self.unselect_missed(app) {
                    out.pulses[RIGHT] = Some(Pulse::TICK);
                }
                (self.fading, self.fading_deletes) = (Some((trim.trail, s.now)), false);
            } else {
                // A click on none of the sketch's elements: nothing is selected; but with
                // the key that adds to the selection held, what is selected stays.
                if self.unselect_missed(app) {
                    out.pulses[RIGHT] = Some(Pulse::TICK);
                }
                self.last = Some("unselected");
            }
            return;
        }
        if trim.dragged {
            let done = if trim.deletes {
                // The left trigger held: every curve the path crossed goes whole.
                for id in bridge::crossed_curves(app, &trim.path, trim.checked) {
                    if !trim.crossed.contains(&id) {
                        trim.crossed.push(id);
                    }
                }
                bridge::delete_curves(app, &trim.crossed).map(|gone| (gone, None))
            } else if trim.path.len() >= 2 {
                bridge::trim_path(app, &trim.path)
            } else {
                Ok((0, None))
            };
            self.fading = Some((trim.trail, s.now));
            self.fading_deletes = trim.deletes;
            match done {
                Ok((cut, _)) if cut > 0 => {
                    self.last = Some(if trim.deletes { "deleted" } else { "trimmed" });
                    out.pulses[RIGHT] = Some(Pulse::TICK);
                }
                Ok((_, skipped)) => {
                    self.last = Some("trim_crossed_nothing");
                    out.said[RIGHT] = skipped;
                }
                Err(why) => {
                    self.last = Some("refused");
                    out.pulses[RIGHT] = Some(crate::confirm::REFUSED);
                    out.said[RIGHT] = Some(why);
                }
            }
            return;
        }
        let reach = solidcraft_vr::tune!(TRIM_PICK_METRES) / s.transform.map_or(1.0, |t| t.scale).max(1e-9);
        // A click with the left trigger held: the curve the pointer is on goes whole.
        let deletes = trim.deletes || s.pulls.get(LEFT).is_some_and(|pull| f64::from(*pull) >= solidcraft_vr::tune!(TRIM_DELETE_PULL).clamp(0.05, 1.0));
        match bridge::trim_nearest(app, trim.start, reach) {
            Some((id, at)) => match if deletes { bridge::delete_curves(app, std::slice::from_ref(&id)).map(|_| ()) } else { bridge::trim(app, &id, at) } {
                Ok(()) => {
                    self.last = Some(if deletes { "deleted" } else { "trimmed" });
                    out.pulses[RIGHT] = Some(Pulse::TICK);
                }
                Err(why) => {
                    self.last = Some("refused");
                    out.pulses[RIGHT] = Some(crate::confirm::REFUSED);
                    out.said[RIGHT] = Some(why);
                }
            },
            None => {
                self.last = Some("trim_missed");
                out.pulses[RIGHT] = Some(crate::confirm::NOTHING);
            }
        }
    }

    /// The current tool's first point where the ray from `origin` along `direction` is, the tool
    /// started first when none runs: the tool's own point there (its inference, as a click of the
    /// window's), snapped as every point drawn is ([`SketchDraw::geometry_snap`]), put down as a
    /// click puts it. Whether it is down.
    fn first_point(&mut self, app: &mut SolveApp, design: &mut DesignPointer, origin: [f64; 3], direction: [f64; 3], out: &mut Stepped) -> bool {
        design.hand = RIGHT;
        if app.tool.is_none() {
            if !bridge::begin(app, self.current) {
                return false;
            }
            self.ours = Some(self.current);
        }
        vr_point::hover(app, &mut design.picks, origin, direction);
        self.fine = None;
        self.snapped = self.geometry_snap(app, Some((origin, direction)), true);
        if let Some(snap) = &self.snapped {
            bridge::set_snap(app, snap);
        } else if self.no_geometry
            && let Some(at) = bridge::on_sketch(app, origin, direction)
        {
            // Free of the sketch's elements: where the ray is, the tool's own inference dropped.
            bridge::set_hover(app, at);
        }
        if bridge::place(app).is_none() || bridge::points(app).is_empty() {
            // Nothing there to put it on (the ray misses the plane): a tool this started stops.
            if self.ours.take().is_some() {
                bridge::stop(app);
            }
            return false;
        }
        self.shape = true;
        self.used = true;
        self.polyline = None;
        self.one_line = false;
        self.fine = None;
        out.pulses[RIGHT] = Some(Pulse::TICK);
        true
    }

    /// The trigger let go: a drag puts the shape's next point where it is let go (a dragged line
    /// is that one line), a press without one keeps the first point (a polyline begins with the
    /// Line tool), a press on a shape under way puts its point down there (on a polyline's first
    /// point, closing it). A tool this started stops once its shape is made. Let go with the ray
    /// off the design (on the belt, a window), nothing more is put down.
    fn let_go(&mut self, app: &mut SolveApp, g: &Gesture, pointing: bool, out: &mut Stepped) {
        let Stage::Drawing { first } = g.stage else { return };
        let cmd = bridge::running(app);
        // By presses alone the first press only starts the shape (unless the right A ended it:
        // that takes the point where the ray is).
        let clicks = self.clicks && solidcraft_vr::tune!(CLICKS_ONLY) > 0.5 && !g.committed;
        let dragged = g.drag.is_some_and(|d| d.dragged()) && !clicks;
        if (first && !dragged) || !pointing {
            // A press: the first point stays.
            if first && cmd == Some(LINE) {
                if clicks {
                    self.one_line = true;
                } else {
                    self.polyline = bridge::points(app).first().copied();
                }
            }
            self.last = Some("pressed");
            return;
        }
        let Some(placed) = bridge::place(app) else {
            self.last = Some("same_point");
            return;
        };
        out.pulses[RIGHT] = Some(Pulse::TICK);
        if (first || std::mem::take(&mut self.one_line)) && cmd == Some(LINE) {
            bridge::single(app);
        }
        let closed = !first
            && cmd == Some(LINE)
            && placed.snapped
            && self.polyline.is_some_and(|start| (start[0] - placed.at[0]).hypot(start[1] - placed.at[1]) <= maths::SAME_POINT);
        if closed {
            bridge::end(app, self.ours.is_some());
            self.shape_done(app);
            self.last = Some("closed");
            out.said[RIGHT] = Some(solidcraft_ui_text::tr("vr.draw_closed").to_string());
        } else if bridge::points(app).is_empty() {
            self.shape_done(app);
            self.last = Some("made");
        } else {
            self.last = Some("placed");
        }
    }

    /// The press is a pull: nothing of it stays a drawing (its point dropped as B drops it, the
    /// undo history untouched, and the tool this started stopped), then Extrude starts on the
    /// regions (`vr_sketch_draw::extrude`, which finishes the sketch as Extrude does), and the hand
    /// goes on pulling its arrow, standing where the ray met the plane, with the trigger held
    /// (`Handles::begin_held`): the distance is the hand's way along the arrow since the press.
    fn pull_out(&mut self, app: &mut SolveApp, handles: &mut crate::handles::Handles, watch: PullWatch, out: &mut Stepped) {
        if self.shape {
            bridge::end(app, self.ours.is_some());
        }
        self.shape_done(app);
        self.gesture = None;
        self.snapped = None;
        let profiles = match &watch.under {
            Some(under) => bridge::with_selected(app, under),
            None => watch.profiles,
        };
        let before = app.status.clone();
        if !bridge::extrude(app, &profiles) {
            self.last = Some("refused");
            // Why (a whole sketch with no closed region, open or crossing curves): the reason the
            // status line was given, at the hand.
            if let Some((why, _, true)) = app.status.clone().filter(|now| before.as_ref() != Some(now)) {
                out.said[RIGHT] = Some(why);
            }
            out.pulses[RIGHT] = Some(crate::confirm::REFUSED);
            return;
        }
        handles.begin_held(RIGHT, solidcraft_ui_egui::vr_handles::Field::Primary, watch.at, watch.ball);
        self.last = Some("pulled");
        out.pulses[RIGHT] = Some(Pulse::GRAB);
    }

    /// The shape is made or ended: the tool this started stops, the sketch staying open.
    fn shape_done(&mut self, app: &mut SolveApp) {
        if self.ours.take().is_some() {
            bridge::stop(app);
        }
        // Construction for that shape only (`toggle_construction`).
        if std::mem::take(&mut self.construction_item) {
            self.set_construction(app, false);
        }
        self.shape = false;
        self.polyline = None;
        self.one_line = false;
        self.fine = None;
        self.snapped_at = None;
    }

    /// The next point as the left hand has it: the stick's level, with the stick back a tenth of
    /// the ray's movement from where it was then (free: nothing snaps it); else snapped onto the
    /// sketch and the model within the headset's reach ([`SketchDraw::geometry_snap`]); and with
    /// the left trigger held the shape's size on the level's steps, not while the point is on
    /// something it snapped to (by that snap, or the tool's own as on the desktop), which wins.
    fn follow(&mut self, app: &mut SolveApp, ray: Option<([f64; 3], [f64; 3])>, left: &HandInput, pointing: bool, out: &mut Stepped) {
        let level = Level::of_stick(self.level, left.stick[1]);
        if level != self.level {
            self.level = level;
            out.pulses[LEFT] = Some(LEVEL);
        }
        let snap = self.snap_button.down && !self.no_grid;
        if snap != self.snap {
            self.snap = snap;
            out.pulses[LEFT] = Some(LEVEL);
        }
        let (Some((raw, on_something)), Some(cmd)) = (bridge::hover(app), bridge::running(app)) else {
            self.snapped = None;
            bridge::align_angle(None, None);
            return;
        };
        let travel = ray.and_then(|(origin, direction)| bridge::on_sketch(app, origin, direction));
        let mut at = raw;
        // Free of the sketch's elements (`free_of_geometry`): the tool's own inference has the
        // point on something, and it goes back to where the ray is.
        let free = self.no_geometry && travel.is_some();
        if let Some(travel) = travel.filter(|_| free) {
            at = travel;
        }
        if level == Level::Fine {
            if self.fine.is_none() {
                self.fine = travel.and_then(|travel| Fine::start(raw, travel));
            }
            if let Some(fine) = self.fine.as_mut() {
                at = fine.update(travel);
            }
            self.snapped = None;
        } else {
            self.fine = None;
            self.snapped = self.geometry_snap(app, ray, pointing);
        }
        if let Some(found) = &self.snapped {
            at = found.at;
        }
        let points = bridge::points(app);
        let held_by_inference = self.snapped.is_some() || (on_something && !free && self.fine.is_none());
        if snap
            && !held_by_inference
            && let Some(shape) = shape_of(cmd)
        {
            // A line's angle to whole steps first, then its length along that way.
            if let (Shape::Line, Some(last)) = (shape, points.last()) {
                at = maths::angled(*last, at, angle_step(level));
            }
            at = maths::sized(shape, &points, at, maths::grid_mm(level, self.centre, bridge::unit_mm(app)));
            if self.snapped_at.is_some_and(|was| was != at) {
                out.pulses[RIGHT] = Some(STEPPED);
            }
            self.snapped_at = Some(at);
        } else {
            self.snapped_at = None;
        }
        if let Some(found) = &self.snapped {
            bridge::set_snap(app, found);
        } else if at != raw || free {
            bridge::set_hover(app, at);
        }
        // A line at a set angle ends level or plumb with the point the pointer is snapped onto
        // ([`ANGLE_ALIGN`]): not with a place on a curve, which slides as the pointer does.
        bridge::align_angle(self.align_onto(), self.align_level);
    }

    /// The point a line at a set angle ends level or plumb with now: the one the pointer is
    /// snapped onto ([`ANGLE_ALIGN`]).
    fn align_onto(&self) -> Option<[f64; 2]> {
        self.snapped.as_ref().filter(|snap| snap.kind.is_point() && solidcraft_vr::tune!(ANGLE_ALIGN) > 0.5).map(|snap| snap.at)
    }

    /// Whether the left stick's up and down choose how a line at a set angle lines up with the
    /// point snapped onto ([`SketchDraw::align_toggle`]): the Line tool's line under way has its
    /// angle set and its length not.
    pub(crate) fn angle_aligns(&self, app: &SolveApp) -> bool {
        solidcraft_vr::tune!(ANGLE_ALIGN) > 0.5 && bridge::angle_set(app)
    }

    /// The left stick pushed up or down with such a line under way: it ends the other way with
    /// the point snapped onto, plumb with it where it was level and level where it was plumb,
    /// until the shape ends. How it ends now (`true`: level with the point; with the laser on no
    /// point yet, how it will); a line straight up, down or across lines up only one way, and
    /// keeps it. `None` with no such line.
    pub(crate) fn align_toggle(&mut self, app: &SolveApp) -> Option<bool> {
        if !self.angle_aligns(app) {
            return None;
        }
        let level = bridge::angle_aligned(app).map(|(_, level)| level).or(self.align_level).unwrap_or(true);
        self.align_level = Some(!level);
        bridge::align_angle(self.align_onto(), self.align_level);
        Some(bridge::angle_aligned(app).map_or(!level, |(_, level)| level))
    }

    /// Where the drawn point is snapped this frame (the design's units), and whether onto a point
    /// (an end, a corner, a middle, a centre) or a place on a curve or an edge: marked at the
    /// laser's end, a small white square or dot (`laser_tip::snap`).
    pub(crate) fn snap_at(&self) -> Option<([f64; 3], bool)> {
        self.snapped.as_ref().map(|snap| (snap.world, snap.kind.is_point()))
    }

    /// The readout's words for the controller while a shape is drawn, as last written.
    pub(crate) fn readout(&self) -> Option<&str> {
        self.readout.as_deref()
    }

    /// What the controller says while a shape is drawn or the point snaps, the shape's sizes
    /// standing at the shape instead ([`SketchDraw::labels`]): the drawing tool (named while it is
    /// new, `labels::Labels::tool_name`), what the point is snapped onto, and the level's step
    /// while the left hand snaps or the level is not the middle one. `None` with neither a shape
    /// under way nor a snap.
    pub(crate) fn controller(&self, app: &SolveApp) -> Option<(&'static str, Option<String>)> {
        if !self.active() && self.snapped.is_none() && self.guides.is_empty() {
            return None;
        }
        let cmd = bridge::running(app).unwrap_or(self.current);
        let snapped = self
            .snapped
            .as_ref()
            .map(|s| solidcraft_ui_text::tr(s.kind.words()).to_string())
            .or_else(|| (!self.guides.is_empty()).then(|| solidcraft_ui_text::tr("vr.snap_lined_up").to_string()));
        let step = (self.snap || self.level != Level::Normal).then(|| {
            let step = solidcraft_ui_egui::prefs::show_mm(app, maths::grid_mm(self.level, self.centre, bridge::unit_mm(app)), 1);
            solidcraft_ui_text::format(if self.snap { "vr.readout_step_snap" } else { "vr.readout_step" }, &[("step", &step)])
        });
        Some((cmd, crate::labels::joined([snapped, step])))
    }

    /// The sizes of the shape being drawn standing at it in the room (`labels`, the design placed
    /// by `transform`): where `solidcraft_vr::labels::shape_labels` puts them on the sketch's plane
    /// (a line's length at its middle and its angle at its start, a rectangle's width and height
    /// at two of its sides, a circle's diameter on the circle, ...), in the readout's units. None
    /// while no shape is under way or its tool's sizes are not known.
    pub(crate) fn labels(&self, app: &SolveApp, transform: &Transform) -> Vec<crate::labels::Label> {
        use solidcraft_vr::labels::Measure;
        let shape = bridge::running(app).filter(|_| self.active()).and_then(shape_of);
        let (Some(shape), Some(at)) = (shape, bridge::shown(app)) else { return Vec::new() };
        let mm = |v: f64| solidcraft_ui_egui::prefs::show_mm(app, v, 1);
        let degrees = |v: f64| {
            let text = format!("{v:.1}");
            format!("{}°", text.strip_suffix(".0").unwrap_or(&text))
        };
        let f = solidcraft_ui_text::format;
        let room = |p: [f64; 2]| bridge::plane_point(app, p).map(|p| transform.apply(p));
        // The sizes stand by the point being placed, outside the shape (`place_pinned`): away
        // from a point inside it (a rectangle's other corner or middle, a circle's or a polygon's
        // centre, an arc's chord, a line's other end).
        let points = bridge::points(app);
        let inside = match (shape, points.as_slice()) {
            (Shape::Line, [.., last]) => Some(*last),
            (Shape::Arc, [first, end, ..]) => Some([(first[0] + end[0]) * 0.5, (first[1] + end[1]) * 0.5]),
            (_, [first, ..]) => Some(*first),
            _ => None,
        };
        let pin_of = |measure: &Measure| -> Option<crate::labels::Pinned> {
            use solidcraft_vr::labels::PinRole;
            let role = match (shape, measure) {
                // A rectangle's width and height: by how each runs as seen.
                (Shape::Corners | Shape::Centred, _) => None,
                // A line's or a slot's second size along the edge, its first beside it.
                (_, Measure::Angle(_)) | (Shape::Slot, Measure::Width(_)) => Some(PinRole::Across),
                _ => Some(PinRole::Beside),
            };
            Some(crate::labels::Pinned { cursor: room(at)?, interior: room(inside?)?, role })
        };
        solidcraft_vr::labels::shape_labels(shape, &points, at)
            .into_iter()
            .filter_map(|l| {
                let text = match l.measure {
                    Measure::Length(v) | Measure::Width(v) | Measure::Height(v) => mm(v),
                    Measure::Angle(a) => degrees(a),
                    Measure::Diameter(d) => f("vr.label_diameter", &[("diameter", &mm(d))]),
                    Measure::Radius(r) => f("vr.label_radius", &[("radius", &mm(r))]),
                    Measure::Arc { radius, angle } => f("vr.label_arc", &[("radius", &mm(radius)), ("angle", &degrees(angle))]),
                };
                let at = room(l.at)?;
                let along = l.along.and_then(|a| room([l.at[0] + a[0], l.at[1] + a[1]])).map(|b| [0, 1, 2].map(|k| b[k] - at[k]));
                Some(crate::labels::Label { text, at, along, avoid: None, lit: false, pinned: pin_of(&l.measure) })
            })
            .take(crate::labels::MAX_LABELS)
            .collect()
    }

    /// Whether the press held is a pull or a drawing by now ([`decide`]): a press on a finished
    /// sketch is neither until the hand has gone far enough one way.
    pub(crate) fn press_decided(&self) -> bool {
        self.gesture.as_ref().is_some_and(|g| g.decided.is_some())
    }

    /// Everything is let go (the headset was taken off, the session ends): the press is gone,
    /// what was drawn and the shape under way stay.
    pub(crate) fn let_go_all(&mut self) {
        self.gesture = None;
        self.snap_button = Button::default();
        self.xy = [false; 2];
        (self.right_select, self.right_back, self.left_select) = (Button::default(), Button::default(), Button::default());
        (self.own_right, self.own_left, self.own_back) = (false, false, false);
        self.own_xy = [false; ACTIONS];
        self.back = false;
        self.fine = None;
        self.snapped = None;
    }

    /// For `vr.state`: the current drawing tool (`tool`), the one this started while it runs
    /// (`started`), the right trigger's press (`press`: its stage, `watching` a face, `opening`
    /// a sketch, `first` point or `next` point, and whether it is a drag), whether a shape is
    /// under way and a polyline, the left hand's level, snap and fine control, what the drawn
    /// point is snapped onto (`snapped`: its `kind`, where it is in the design, `at`, and the point
    /// argument it goes in as, `id`; null on nothing) and how many model points and edges the
    /// open sketch offers to snap to (`model_snaps`), the readout, what the last press did
    /// (`pressed`, `placed`, `made`, `closed`, `same_point`, `ended`, `refused`; `related` for a
    /// relation the right A applied), the buttons taken, and the carousel's relation list
    /// (`relations`: whether it lists them, the one in its middle as last picked, those applied on
    /// the selection as it is).
    pub(crate) fn json(&self) -> Value {
        let (model_points, model_edges) = self.model_snaps.counts();
        json!({
            "tool": self.current,
            "started": self.ours,
            "press": self.gesture.as_ref().map(|g| json!({
                "stage": g.stage.name(),
                "dragged": g.drag.is_some_and(|d| d.dragged()),
            })),
            "shape": self.shape,
            "polyline": self.polyline.is_some(),
            "level": self.level.name(),
            "centre": self.centre,
            "snap": self.snap,
            "fine": self.fine.is_some(),
            "snapped": self.snapped.as_ref().map(|s| json!({"kind": s.kind.name(), "at": s.world, "id": s.id})),
            "model_snaps": {"points": model_points, "edges": model_edges},
            "readout": self.readout,
            "last": self.last,
            "taken": {"right_select": self.own_right, "left_select": self.own_left, "back": self.own_back},
            "trim_hold": {"held": self.trim_from.is_some(), "b": self.trim_b, "by_b": self.b_stroke, "note": self.trim_note},
            "stroke": self.trim.as_ref().filter(|trim| trim.selects).map(|trim| json!({
                "box": trim.boxed, "crossing": trim.boxed && trim.crossing(), "dragged": trim.dragged,
                "taken": if trim.boxed { trim.taken.len() } else { trim.crossed.len() },
            })),
            "relations": {"picked": self.relation, "applied": self.applied},
            "construction": self.construction_in.is_some(),
            "no_tool": self.none,
            "queued": self.queued,
        })
    }
}

/// The carousel entry the tool `cmd` is: the construction line for the Line with the sketch's
/// construction mode on (`vr_sketch_draw::construction`), else the tool itself.
fn shown_as(app: &SolveApp, cmd: &'static str) -> &'static str {
    if cmd == LINE && bridge::construction(app) { bridge::CONSTRUCTION_LINE } else { cmd }
}

/// One tool or relation of the carousel over the right stick ([`SketchDraw::carousel`]): its
/// command, how many places right of the middle it is and how many below (places in between while
/// it slides), and whether it is the one in the middle.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CarouselItem {
    pub cmd: &'static str,
    pub across: f64,
    pub down: f64,
    pub middle: bool,
}

/// The carousel over the right stick: its tools; whether it is awake (the stick's up and down
/// pick the way of drawing); and how far it has grown in (0 to 1: the Dimension tool the left
/// trigger holds grows in, anything else is in).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Carousel {
    pub items: Vec<CarouselItem>,
    pub awake: bool,
    pub appear: f64,
    /// A tool is picked (else B put it down: the middle one is only where the stick picks from).
    pub picked: bool,
    /// How many ways of drawing the front tool's kind has (0 for the relations): with more than
    /// one, the ring shows the two dots they are picked from.
    pub ways: usize,
    /// How far the ring is in focus (0 to 1, eased): out of it, the tools beside the front one
    /// and the dots are see-through.
    pub focus: f64,
    /// How far the outer tools stand out from the front one (0: drawn back into it; a little past
    /// 1 as they pop out): `SketchDraw::spread`.
    pub spread: f64,
}

/// The carousel as it stands in the room ([`carousel_models`]).
pub(crate) struct CarouselShown {
    /// Where its middle is (the room).
    pub middle: [f64; 3],
    /// Its tools' 3D icons, the middle one first.
    pub draws: Vec<crate::arc_icons::Draw>,
    /// Whether the middle tool's icon is among them (else its flat icon stands at the middle).
    pub modelled: bool,
}

/// The `carousel` in the room over the right stick, at `stick` (its place, then its controller's
/// right, up and forward), facing the eye at `head`: each tool's
/// or relation's 3D icon in `icons` where it has one ([`crate::arc_icons::Loaded::of`]), at its
/// place along the carousel, as big and as faded as it is there,
/// round the laser pointer's centre point (`sketch_draw::ring_spot`); awake, the whole a
/// little bigger, at full colour, the middle one outlined; asleep, a little greyed; just turned to
/// another list, smaller and greyer, growing in. `None` where the stick's place or axes are not
/// numbers.
pub(crate) fn carousel_models(
    carousel: &Carousel,
    ring: maths::RingFrame,
    shape: maths::RingShape,
    icons: Option<&crate::arc_icons::Loaded>,
) -> Option<CarouselShown> {
    let (front, front_axes) = maths::ring_spot(ring, shape, 0.0, 0.0)?;
    let middle = front.at;
    // Only the front tool grows and is outlined while the ring is awake; the others keep one size.
    let grow = if carousel.awake { solidcraft_vr::tune!(CAROUSEL_AWAKE_GROW) } else { 1.0 };
    let appear = if carousel.appear.is_finite() { carousel.appear.clamp(0.0, 1.0) } else { 1.0 };
    let scale = solidcraft_vr::tune!(CAROUSEL_SWITCH_FROM) + (1.0 - solidcraft_vr::tune!(CAROUSEL_SWITCH_FROM)) * appear;
    // Idle, the tools beside the front one (and the dots) draw back into it along the ring,
    // shrinking and see-through as they go (passing the setting's opacity), and are not drawn once
    // in; a pick pops them out again. A way of drawing just left, shrinking into its dot, is not
    // one of them.
    let spread = if carousel.spread.is_finite() { carousel.spread.clamp(0.0, 1.3) } else { 0.0 };
    let unfocused = shape.unfocused.clamp(0.0, 1.0);
    let others = unfocused + (1.0 - unfocused) * spread.min(1.0);
    let mut items: Vec<&CarouselItem> = carousel.items.iter().collect();
    items.sort_by(|a, b| b.middle.cmp(&a.middle).then((a.across.abs() + a.down.abs()).total_cmp(&(b.across.abs() + b.down.abs()))));
    let mut draws = Vec::new();
    let mut modelled = false;
    for item in items {
        let outer = !item.middle && item.down == 0.0;
        if outer && spread <= 0.01 {
            continue;
        }
        let across = if outer { item.across * spread } else { item.across };
        // A command's own model, or its icon's; an item that is no command names its icon itself
        // (the Select other ring's sketch, face and body).
        let named = bridge::icon(item.cmd).unwrap_or(item.cmd);
        let model = icons.and_then(|i| i.tool(item.cmd, Some(named)));
        let (Some((spot, axes)), Some(icon)) = (maths::ring_spot(ring, shape, across, item.down), model) else {
            continue;
        };
        // Drawn back in, it shrinks with the way it goes, as big as its own place has it out.
        let own = if outer { maths::ring_spot(ring, shape, item.across, 0.0).map_or(spot.size, |(s, _)| s.size) } else { spot.size };
        let side = own * scale * if item.middle { grow } else if outer { spread.min(1.0) } else { 1.0 };
        let Some(world) = solidcraft_vr::icon_models::placement(spot.at, axes, side, 0.0) else { continue };
        // With no tool picked the front one is greyed and not outlined: nothing is picked.
        let unpicked = item.middle && !carousel.picked;
        let glow = if item.middle && carousel.awake && !unpicked { CAROUSEL_GLOW } else { 0.0 };
        let fade = if unpicked { solidcraft_vr::tune!(CAROUSEL_NONE_FADE) } else { 1.0 };
        let alpha = if outer { others * spot.fade } else if item.middle { 1.0 } else { spot.fade } * appear;
        // In the tool's own colour, as SolidCraft's icon set has it (a relation's red, construction's brown).
        let tint = crate::arc_icons::tint_of(named);
        draws.push(crate::arc_icons::Draw { icon, world, opacity: fade as f32, glow, alpha: alpha as f32, tint });
        modelled |= item.middle;
    }
    // The front tool's other ways of drawing: two dots, drawn back into the front tool with the
    // outer ones (where `RING_DOTS_RETRACT` says so).
    let dots = if solidcraft_vr::tune!(RING_DOTS_RETRACT) > 0.5 { spread.min(1.0) } else { 1.0 };
    if carousel.ways > 1
        && dots > 0.01
        && let Some(dot) = icons.and_then(|i| i.of(solidcraft_vr::icon_models::DOT))
    {
        let dot_alpha = if dots < 1.0 { unfocused + (1.0 - unfocused) * dots } else { 1.0 };
        for (at, side) in maths::ring_dots(ring, shape) {
            let at = [0, 1, 2].map(|k| middle[k] + (at[k] - middle[k]) * dots);
            if let Some(world) = solidcraft_vr::icon_models::placement(at, front_axes, side * scale * dots, 0.0) {
                let tint = crate::arc_icons::NO_TINT;
                draws.push(crate::arc_icons::Draw { icon: dot, world, opacity: 1.0, glow: 0.0, alpha: (dot_alpha * appear) as f32, tint });
            }
        }
    }
    Some(CarouselShown { middle, draws, modelled })
}

/// Which way across the open sketch's plane is to the right as the user sees it, for Select's
/// box (of length 1 there): square to the right ray `ray` (the design's units) and to the
/// room's vertical. `None` where that is no way (the ray straight up or down, or square to the
/// plane's own right).
fn stroke_right(app: &SolveApp, ray: Option<([f64; 3], [f64; 3])>, transform: Option<&Transform>) -> Option<[f64; 2]> {
    let (_, d) = ray?;
    let up = transform?.direction_to_model([0.0, 1.0, 0.0]);
    // Forward crossed with up is right.
    let right = [d[1] * up[2] - d[2] * up[1], d[2] * up[0] - d[0] * up[2], d[0] * up[1] - d[1] * up[0]];
    let length = right.iter().map(|x| x * x).sum::<f64>().sqrt();
    if !(length.is_finite() && length > 0.2 * d.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-12)) {
        return None;
    }
    bridge::plane_way(app, right.map(|x| x / length))
}

/// The way `way` of the design (from its point `at`) as it runs in the room with the design placed
/// by `transform`, of length 1. `None` for a way of no direction.
fn room_way(transform: &Transform, at: [f64; 3], way: [f64; 3]) -> Option<[f64; 3]> {
    let (from, to) = (transform.apply(at), transform.apply([0, 1, 2].map(|k| at[k] + way[k])));
    let v = [0, 1, 2].map(|k| to[k] - from[k]);
    let length = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    (length.is_finite() && length > 1e-12).then(|| v.map(|x| x / length))
}

/// The path through `points` (the room) as dashes `dash` long with `gap` between them (metres),
/// for the trim's dotted trail.
fn dashes(points: &[[f64; 3]], dash: f64, gap: f64) -> Vec<[[f64; 3]; 2]> {
    let (dash, gap) = (dash.max(1e-4), gap.max(0.0));
    let mut out = Vec::new();
    // How far into the current dash (below `dash`) or gap (from `dash` up) the walk is.
    let mut phase = 0.0;
    for w in points.windows(2) {
        let [a, b] = [w[0], w[1]];
        let length = crate::between(a, b);
        if !(length.is_finite() && length > 1e-12) {
            continue;
        }
        let at = |d: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * (d / length));
        let mut d = 0.0;
        while d < length {
            let period = dash + gap;
            let left = if phase < dash { dash - phase } else { period - phase };
            let step = left.min(length - d);
            if phase < dash {
                out.push([at(d), at(d + step)]);
            }
            d += step;
            phase = (phase + step) % period;
        }
    }
    out
}

/// The running tool's preview in the room (`transform` places the design), as the design's
/// pointer draws it (`vr_point::preview`), segment by segment.
fn room_preview(app: &SolveApp, design: &DesignPointer, transform: &Transform) -> Vec<[[f64; 3]; 2]> {
    vr_point::preview(app, &design.picks)
        .iter()
        .flat_map(|path| {
            path.windows(2).filter_map(|w| match w {
                [a, b] => Some([transform.apply(*a), transform.apply(*b)]),
                _ => None,
            })
        })
        .take(crate::PREVIEW_SEGMENTS)
        .collect()
}

/// The readout's words: the running drawing tool's name (with none running, the `current` one
/// a press would start) and its shape's sizes (a line's length and angle, a rectangle's width ×
/// height, a circle's diameter, an arc's radius and angle), what the point is snapped onto
/// (`snapped`), and while the left hand snaps or the level is not the middle one, its step, as a
/// number's caption says it. The tool's name alone before the first point.
fn readout(app: &SolveApp, current: &str, (level, centre): (Level, i32), snap: bool, snapped: Option<bridge::SnapKind>) -> Option<String> {
    let cmd = bridge::running(app).unwrap_or(current);
    let tool = bridge::name(app, cmd);
    let mm = |v: f64| solidcraft_ui_egui::prefs::show_mm(app, v, 1);
    let degrees = |v: f64| {
        let text = format!("{v:.1}");
        format!("{}°", text.strip_suffix(".0").unwrap_or(&text))
    };
    let f = solidcraft_ui_text::format;
    let sizes = shape_of(cmd).zip(bridge::shown(app)).and_then(|(shape, at)| maths::sizes(shape, &bridge::points(app), at));
    let words = match sizes {
        None => tool,
        Some(Sizes::Line { length, angle }) => f("vr.draw_line", &[("tool", &tool), ("length", &mm(length)), ("angle", &degrees(angle))]),
        Some(Sizes::Box { width, height }) => f("vr.draw_box", &[("tool", &tool), ("width", &mm(width)), ("height", &mm(height))]),
        Some(Sizes::Circle { diameter }) => f("vr.draw_circle", &[("tool", &tool), ("diameter", &mm(diameter))]),
        Some(Sizes::Radius { radius }) => f("vr.draw_radius", &[("tool", &tool), ("radius", &mm(radius))]),
        Some(Sizes::Length { length }) => f("vr.draw_length", &[("tool", &tool), ("length", &mm(length))]),
        Some(Sizes::Arc { radius, angle }) => f("vr.draw_arc", &[("tool", &tool), ("radius", &mm(radius)), ("angle", &degrees(angle))]),
        Some(Sizes::Slot { length, width }) => f("vr.draw_slot", &[("tool", &tool), ("length", &mm(length)), ("width", &mm(width))]),
    };
    let words = match snapped {
        Some(kind) => f("vr.draw_snapped", &[("value", &words), ("snap", solidcraft_ui_text::tr(kind.words()))]),
        None => words,
    };
    if !snap && level == Level::Normal {
        return Some(words);
    }
    let step = mm(maths::grid_mm(level, centre, bridge::unit_mm(app)));
    Some(f(if snap { "vr.scrub_readout_snap" } else { "vr.scrub_readout" }, &[("value", &words), ("step", &step)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use solidcraft_engine::geom::prelude::*;
    use solidcraft_engine::sketch::Shape as Curve;
    use solidcraft_ui_egui::scenario::Harness;
    use solidcraft_xr::view::Pose;

    /// The design standing in the room as it is in the design (a metre a unit).
    const ROOM: Transform = Transform { scale: 1.0, ..Transform::MILLIMETRES };

    /// No action of the left hand reads its X or Y.
    const XY: [bool; ACTIONS] = [false; ACTIONS];

    /// What the hands do in a frame: where the right ray comes straight down onto (the hand 100
    /// above it, and `lift` higher: back along its aim), the right trigger and B, the left
    /// trigger, X, Y and stick.
    #[derive(Clone, Copy, Default)]
    struct Hands {
        at: [f64; 3],
        lift: f64,
        trigger: bool,
        b: bool,
        /// The right A.
        a: bool,
        left_trigger: bool,
        x: bool,
        y: bool,
        stick: f32,
    }

    fn at(x: f64, y: f64, z: f64) -> Hands {
        Hands { at: [x, y, z], ..Hands::default() }
    }

    impl Hands {
        fn pressed(self) -> Hands {
            Hands { trigger: true, ..self }
        }
    }

    /// The app and the frame's parts the drawing works with, a frame at a time as `lib` runs it.
    struct Rig {
        h: Harness,
        draw: SketchDraw,
        design: DesignPointer,
        handles: crate::handles::Handles,
        buttons: [[Button; ACTIONS]; 2],
        now: f64,
        /// Presses of the right Select left to the frame with something open: clicks in the design.
        clicks: usize,
        /// Presses of the right B left to Back, which went back (`confirm::back`).
        backs: usize,
        /// Which of each hand's actions read its X or Y (none, unless a test binds one).
        xy: [[bool; ACTIONS]; 2],
        /// Shapes are drawn by presses alone (control mode B).
        presses_only: bool,
        /// The right A as the frame before had it.
        a_was: bool,
    }

    impl Rig {
        fn new(h: Harness) -> Rig {
            Rig {
                h,
                draw: SketchDraw::default(),
                design: DesignPointer::default(),
                handles: crate::handles::Handles::default(),
                buttons: [[Button::default(); ACTIONS]; 2],
                now: 0.0,
                clicks: 0,
                backs: 0,
                xy: [XY; 2],
                presses_only: false,
                a_was: false,
            }
        }

        /// A sketch open on XY, no tool running.
        fn sketch() -> Rig {
            let mut h = Harness::new();
            h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
            h.settle();
            Rig::new(h)
        }

        /// One frame: the buttons read and taken, a press left to the frame selecting (nothing
        /// open) or clicking (something open), the right ray pointing into the design, the
        /// drawing's step.
        fn frame(&mut self, hands: Hands) -> Stepped {
            let on = |b: bool| if b { 1.0 } else { 0.0 };
            let aim = Pose { position: [hands.at[0], hands.at[1], hands.at[2] + 100.0 + hands.lift], ..Pose::IDENTITY };
            let input = [
                HandInput { trigger: on(hands.left_trigger), primary: hands.x, secondary: hands.y, stick: [0.0, hands.stick], ..HandInput::NONE },
                HandInput { aim: Some(aim), trigger: on(hands.trigger), secondary: hands.b, ..HandInput::NONE },
            ];
            // As the frame reads them: each from its state of the frame before, which taking a
            // button resets for the others.
            for (buttons, hand) in self.buttons.iter_mut().zip(&input) {
                buttons[SELECT] = buttons[SELECT].next(hand.trigger);
                buttons[BACK] = buttons[BACK].next(on(hand.secondary));
            }
            // Undo on the left Y, as out of the box.
            self.buttons[LEFT][crate::UNDO] = self.buttons[LEFT][crate::UNDO].next(on(input[LEFT].secondary));
            // The right A pressed is the drawing's while it has something for it (`lib`).
            let a_was = std::mem::replace(&mut self.a_was, hands.a);
            let a_pressed = hands.a && !a_was;
            for (i, hand) in input.iter().enumerate() {
                let (mut select, mut grab) = (self.buttons[i][SELECT], self.buttons[i][GRAB]);
                self.handles.take(i, &mut select, &mut grab);
                (self.buttons[i][SELECT], self.buttons[i][GRAB]) = (select, grab);
                let take = Take {
                    clicks: self.presses_only,
                    app: &self.h.app,
                    choice: None,
                    dimension: false,
                    commit: i == RIGHT && a_pressed && self.draw.commits(),
                    free: true,
                    on_arc: false,
                    xy: self.xy[i],
                    design_hand: self.design.hand,
                    select: on(hand.trigger > 0.5),
                    back: on(hand.secondary),
                    widget: None,
                };
                self.draw.take(i, &mut self.buttons[i], hand, take);
            }
            // Select's stroke takes the press on none of the sketch's elements, as `lib` has it.
            self.draw.take_stroke(&mut self.buttons[RIGHT][SELECT]);
            if self.buttons[RIGHT][SELECT].pressed {
                let (origin, direction) = (aim.position, [0.0, 0.0, -1.0]);
                if vr_point::wanted(&self.h.app) {
                    self.clicks += 1;
                    vr_point::click(&mut self.h.app, &mut self.design.picks, origin, direction);
                } else {
                    vr_point::select(&mut self.h.app, &mut self.design.picks, origin, direction, self.now, false);
                }
            }
            // Back, as the frame runs it, with what is left of the right B.
            if self.buttons[RIGHT][BACK].pressed {
                self.backs += 1;
                crate::confirm::back(&mut self.h.app);
            }
            let balls = [None, Some((aim.position, 0.01))];
            let handle_step = crate::handles::Step {
                enabled: true,
                transform: Some(&ROOM),
                hands: &input,
                rays: [false; 2],
                ray_length: [1000.0; 2],
                balls,
                now: self.now,
            };
            self.handles.step(&mut self.h.app, handle_step);
            self.design.point(&mut self.h.app, &ROOM, &aim, 1000.0);
            let step = Step {
                transform: Some(&ROOM),
                hands: &input,
                pointing: true,
                ball: Some(aim.position),
                now: self.now,
                centre: 0,
                pulls: [on(hands.left_trigger), on(hands.trigger)],
            };
            let out = self.draw.step(&mut self.h.app, &mut self.design, &mut self.handles, step);
            self.now += 0.2;
            out
        }

        /// The right trigger pressed on `from`, dragged by way of the middle to `to` and let go
        /// there.
        fn drag(&mut self, from: [f64; 3], to: [f64; 3]) {
            self.frame(at(from[0], from[1], from[2]));
            self.frame(at(from[0], from[1], from[2]).pressed());
            let half = [0, 1, 2].map(|k| (from[k] + to[k]) * 0.5);
            self.frame(at(half[0], half[1], half[2]).pressed());
            self.frame(at(to[0], to[1], to[2]).pressed());
            self.frame(at(to[0], to[1], to[2]));
        }

        /// A quick press and let go on `on`.
        fn tap(&mut self, on: [f64; 3]) {
            self.frame(at(on[0], on[1], on[2]));
            self.frame(at(on[0], on[1], on[2]).pressed());
            self.frame(at(on[0], on[1], on[2]));
        }

        /// The open sketch's lines: their ends in its plane, and in the design.
        fn ends(&self) -> Vec<([f64; 2], [f64; 2], [f64; 3], [f64; 3])> {
            let sid = self.h.app.session.active_sketch.expect("a sketch is open");
            let state = self.h.app.session.model.state();
            let ss = state.sketch(sid).unwrap();
            (0..ss.sketch.curves.len())
                .filter_map(|i| match ss.sketch.shape(i)? {
                    Curve::Line { a, b } => {
                        let (wa, wb) = (ss.plane.to_world(a), ss.plane.to_world(b));
                        Some(([a.x, a.y], [b.x, b.y], [wa.x, wa.y, wa.z], [wb.x, wb.y, wb.z]))
                    }
                    _ => None,
                })
                .collect()
        }

        fn lines(&self) -> Vec<([f64; 2], [f64; 2])> {
            self.ends().into_iter().map(|(a, b, _, _)| (a, b)).collect()
        }
    }

    fn near(p: [f64; 2], x: f64, y: f64, within: f64) -> bool {
        (p[0] - x).hypot(p[1] - y) < within
    }

    /// The right stick picks the drawing tool: right and left through the kinds of shape before
    /// any is drawn; down and up through the ways of drawing it for a moment after it picked one
    /// (the carousel awake), and with the trigger holding a shape, the shape keeping its first
    /// point; otherwise up and down are not its (they size the grab sphere). Going back to a kind
    /// comes back to the way last chosen for it.
    #[test]
    fn the_right_stick_picks_the_kind_of_shape_and_the_way_of_drawing_it() {
        let mut rig = Rig::sketch();
        rig.frame(at(0.0, 0.0, 0.0));
        assert_eq!(rig.draw.tool_shown(&rig.h.app), Some(LINE));
        assert!(!rig.draw.picks_variants(&rig.h.app));
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Down, rig.now), None, "asleep: up and down are the sphere's");
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Right, rig.now), Some("sketch.rectangle.two_point"));
        // Awake a moment after: down is the rectangle from its centre, and keeps it awake.
        assert!(rig.draw.picks_variants(&rig.h.app));
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Down, rig.now + 1.5), Some("sketch.rectangle.center"));
        assert!(rig.draw.picks_variants(&rig.h.app));
        let later = rig.now + 1.5 + CAROUSEL_AWAKE_SECONDS + 0.1;
        assert!(!rig.draw.picks_variants(&rig.h.app));
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Up, later), None, "asleep again");
        rig.now = later;
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Right, rig.now), Some("sketch.circle.center"));
        assert_eq!(rig.draw.tool_shown(&rig.h.app), Some("sketch.circle.center"));
        assert!(rig.h.app.tool.is_none(), "chosen for the next press, not started");
        rig.now += CAROUSEL_AWAKE_SECONDS + 0.1;
        // The trigger holds a circle: down makes it one through three points, up back again.
        rig.frame(at(0.0, 0.0, 0.0).pressed());
        assert!(rig.draw.picks_variants(&rig.h.app));
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Down, rig.now), Some("sketch.circle.three_point"));
        assert_eq!((bridge::running(&rig.h.app), bridge::points(&rig.h.app).len()), (Some("sketch.circle.three_point"), 1), "its first point kept");
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Left, rig.now), Some("sketch.rectangle.center"), "the way last chosen for a rectangle");
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Right, rig.now), Some("sketch.circle.three_point"), "the way last chosen for a circle");
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Up, rig.now), Some("sketch.circle.center"));
        rig.frame(at(4.0, 0.0, 0.0).pressed());
        rig.frame(at(8.0, 0.0, 0.0).pressed());
        rig.frame(at(8.0, 0.0, 0.0));
        let sid = rig.h.app.session.active_sketch.unwrap();
        let curves = &rig.h.app.session.doc.sketch(sid).unwrap().curves;
        let circles = curves.iter().filter(|c| matches!(c.kind, solidcraft_engine::sketch::CurveKind::Circle { .. })).count();
        assert_eq!(circles, 1, "the circle is made");
        let still = rig.draw.flick(&mut rig.h.app, Direction::Left, rig.now);
        assert_eq!(still, Some("sketch.rectangle.center"), "and a rectangle is still from its centre");
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Left, rig.now), Some(LINE));
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Left, rig.now), Some("sketch.polygon.inscribed"), "round again past the first");
    }

    /// Every tool of the ring that the window's extra sketch tools draw (`vr_sketch_draw::EXTRA`)
    /// draws by presses of the trigger, a point each: picked on the ring, tapped where its points
    /// go (a spline then ended by B), it makes its curves.
    #[test]
    fn the_extra_tools_of_the_ring_draw_by_presses() {
        let taps: [(&str, &[[f64; 3]]); 9] = [
            ("sketch.line.midpoint", &[[0.0, 0.0, 0.0], [10.0, 4.0, 0.0]]),
            ("sketch.slot.center_point", &[[0.0, 0.0, 0.0], [12.0, 0.0, 0.0], [12.0, 5.0, 0.0]]),
            ("sketch.slot.arc_three_point", &[[-10.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 8.0, 0.0], [0.0, 11.0, 0.0]]),
            ("sketch.slot.arc_center", &[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 13.0, 0.0]]),
            ("sketch.ellipse", &[[0.0, 0.0, 0.0], [12.0, 0.0, 0.0], [0.0, 5.0, 0.0]]),
            ("sketch.conic", &[[-10.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 8.0, 0.0]]),
            ("sketch.spline.fit_point", &[[0.0, 0.0, 0.0], [8.0, 6.0, 0.0], [16.0, 0.0, 0.0], [24.0, 6.0, 0.0]]),
            ("sketch.spline.control_point", &[[0.0, 0.0, 0.0], [8.0, 6.0, 0.0], [16.0, 0.0, 0.0], [24.0, 6.0, 0.0]]),
            ("sketch.spline.control_point_5", &[[0.0, 0.0, 0.0], [6.0, 6.0, 0.0], [12.0, 0.0, 0.0], [18.0, 6.0, 0.0], [24.0, 0.0, 0.0], [30.0, 6.0, 0.0]]),
        ];
        for (tool, places) in taps {
            assert!(bridge::draws(tool) && bridge::ring_entry(tool).is_some(), "{tool}");
            let mut rig = Rig::sketch();
            let curves = |rig: &Rig| {
                let sid = rig.h.app.session.active_sketch.unwrap();
                rig.h.app.session.doc.sketch(sid).unwrap().curves.len()
            };
            let before = curves(&rig);
            // A frame first: a sketch just opened starts on Select.
            rig.frame(at(60.0, 60.0, 0.0));
            assert_eq!(rig.draw.choose(&mut rig.h.app, tool, Direction::Right, rig.now), Some(tool), "{tool}");
            assert_eq!(rig.draw.tool_shown(&rig.h.app), Some(tool));
            for place in places {
                rig.tap(*place);
            }
            if tool.starts_with("sketch.spline") {
                assert_eq!(bridge::points(&rig.h.app).len(), places.len(), "{tool}: a point a press");
                rig.frame(Hands { b: true, ..at(40.0, 0.0, 0.0) });
                rig.frame(at(40.0, 0.0, 0.0));
            }
            assert!(curves(&rig) > before, "{tool}: {} curves, {before} before; status {:?}", curves(&rig), rig.h.app.status);
            assert!(bridge::points(&rig.h.app).is_empty(), "{tool}: no shape left under way");
        }
        // The tangent arc goes on from the end of a line: pressed on that end, then where it ends.
        let mut rig = Rig::sketch();
        rig.frame(at(60.0, 60.0, 0.0));
        assert_eq!(rig.draw.choose(&mut rig.h.app, LINE, Direction::Right, rig.now), Some(LINE));
        rig.drag([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]);
        assert_eq!(rig.lines().len(), 1);
        let tool = "sketch.arc.tangent";
        assert_eq!(rig.draw.choose(&mut rig.h.app, tool, Direction::Right, rig.now), Some(tool));
        rig.tap([10.0, 0.0, 0.0]);
        assert_eq!(bridge::points(&rig.h.app).len(), 1, "on the line's end: {:?}, status {:?}", rig.draw.last, rig.h.app.status);
        rig.tap([15.0, 5.0, 0.0]);
        let sid = rig.h.app.session.active_sketch.unwrap();
        let arcs = rig.h.app.session.doc.sketch(sid).unwrap().curves.iter().filter(|c| matches!(c.kind, solidcraft_engine::sketch::CurveKind::Arc { .. })).count();
        assert_eq!(arcs, 1, "the arc is made: {:?}, status {:?}", rig.draw.last, rig.h.app.status);
    }

    /// The favourite tools (`quick_tools`): the right thumb going from the thumb rest onto A puts
    /// the next one in hand and from A onto the rest the one before, round past the ends; a double
    /// click of the stick sets them, a click keeping the tool in hand, and the double click that
    /// ends it keeps none.
    #[test]
    fn a_thumb_slide_goes_through_the_favourite_tools_and_the_stick_sets_them() {
        use crate::quick_tools::{Did, QuickTools, Read};
        fn step(rig: &mut Rig, quick: &mut QuickTools, (rest, a): (bool, bool), click: bool, now: f64) -> Did {
            quick.step(&mut rig.h.app, &mut rig.draw, Read { on: true, free: true, rest, a, click, now })
        }
        let (rest, a, off) = ((true, false), (false, true), (false, false));
        let mut rig = Rig::sketch();
        rig.frame(at(0.0, 0.0, 0.0));
        let mut quick = QuickTools::default();
        let first = crate::quick_tools::favourites(&rig.h.app);
        assert_eq!(first, [LINE, "sketch.rectangle.two_point", "sketch.circle.center", "sketch.arc.three_point"], "out of the box");
        assert_eq!(rig.draw.tool_shown(&rig.h.app), Some(bridge::SELECT), "a sketch starts on Select, which is no favourite");
        // From the rest onto A: the first one, said and felt.
        assert_eq!(step(&mut rig, &mut quick, rest, false, 10.0), Did::default());
        let did = step(&mut rig, &mut quick, a, false, 10.05);
        assert_eq!(rig.draw.tool_shown(&rig.h.app), Some(LINE));
        assert!(did.said.is_some() && did.pulse.is_some());
        assert!(quick.carousel(&rig.h.app, &rig.draw, 10.1).is_some_and(|c| c.items.len() == 4), "the ring shows the favourites");
        // Back onto the rest: the one before. Lifted back onto A (late: no slide), then onto the
        // rest again: round past the first to the last.
        step(&mut rig, &mut quick, rest, false, 10.5);
        assert_eq!(rig.draw.tool_shown(&rig.h.app), Some("sketch.arc.three_point"));
        step(&mut rig, &mut quick, off, false, 11.0);
        step(&mut rig, &mut quick, a, false, 12.0);
        assert_eq!(rig.draw.tool_shown(&rig.h.app), Some("sketch.arc.three_point"), "put down, not slid");
        step(&mut rig, &mut quick, rest, false, 12.05);
        assert_eq!(rig.draw.tool_shown(&rig.h.app), Some("sketch.circle.center"));
        // A double click sets them: the arc and the slot kept by a click each.
        step(&mut rig, &mut quick, rest, true, 20.0);
        step(&mut rig, &mut quick, rest, false, 20.05);
        assert!(quick.words(&rig.h.app, &rig.draw).is_none());
        step(&mut rig, &mut quick, rest, true, 20.1);
        assert!(quick.words(&rig.h.app, &rig.draw).is_some(), "being set");
        for (k, tool) in ["sketch.arc.three_point", "sketch.slot.center_to_center"].into_iter().enumerate() {
            let now = 21.0 + k as f64;
            step(&mut rig, &mut quick, rest, false, now - 0.1);
            assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Right, now), Some(tool));
            step(&mut rig, &mut quick, rest, true, now);
        }
        // Another tool in hand, and the double click that ends it: its first click's tool is not
        // kept.
        step(&mut rig, &mut quick, rest, false, 22.5);
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Right, 22.6), Some("sketch.polygon.inscribed"));
        step(&mut rig, &mut quick, rest, true, 23.0);
        step(&mut rig, &mut quick, rest, false, 23.05);
        let did = step(&mut rig, &mut quick, rest, true, 23.1);
        assert!(did.said.is_some() && quick.words(&rig.h.app, &rig.draw).is_none(), "ended");
        assert_eq!(rig.h.app.preferences.vr.quick_tool_list, ["sketch.arc.three_point", "sketch.slot.center_to_center"]);
        // With a tool in hand that is no favourite, a slide goes to the one last picked.
        step(&mut rig, &mut quick, rest, false, 23.5);
        step(&mut rig, &mut quick, a, false, 30.0);
        assert_eq!(rig.draw.tool_shown(&rig.h.app), Some("sketch.arc.three_point"));
        step(&mut rig, &mut quick, rest, false, 31.0);
        assert_eq!(rig.draw.tool_shown(&rig.h.app), Some("sketch.slot.center_to_center"), "two of them: the other one, either way");
        // One kept only: the favourites stay as they were.
        step(&mut rig, &mut quick, rest, true, 40.0);
        step(&mut rig, &mut quick, rest, false, 40.05);
        step(&mut rig, &mut quick, rest, true, 40.1);
        step(&mut rig, &mut quick, rest, false, 40.5);
        step(&mut rig, &mut quick, rest, true, 41.0);
        step(&mut rig, &mut quick, rest, false, 41.5);
        step(&mut rig, &mut quick, rest, true, 42.0);
        step(&mut rig, &mut quick, rest, false, 42.05);
        step(&mut rig, &mut quick, rest, true, 42.1);
        assert!(quick.words(&rig.h.app, &rig.draw).is_none());
        assert_eq!(rig.h.app.preferences.vr.quick_tool_list.len(), 2);
    }

    /// Every drawing tool the right stick picks (all but the Dimension tool) draws by the trigger's
    /// gestures: a drag puts its first two points, a press its third where it has one, and the
    /// shape is made, its tool stopping.
    #[test]
    fn every_tool_the_stick_picks_draws_by_the_gestures() {
        for &cmd in bridge::FAMILIES.iter().flat_map(|ways| ways.iter()).filter(|cmd| **cmd != bridge::CONSTRUCTION_LINE) {
            let mut rig = Rig::sketch();
            rig.draw.current = cmd;
            rig.drag([0.0, 0.0, 0.0], [20.0, 10.0, 0.0]);
            // A third point 4 off the first two's line: a slot's width within its length.
            if rig.h.app.tool.is_some() {
                rig.tap([9.0, 9.0, 0.0]);
            }
            let sid = rig.h.app.session.active_sketch.unwrap();
            assert!(!rig.h.app.session.doc.sketch(sid).unwrap().curves.is_empty(), "{cmd} draws");
            assert!(rig.h.app.tool.is_none(), "{cmd}: made, its tool stopped");
        }
    }

    /// The carousel over the right stick: the current tool in the middle, the kinds of shape a
    /// flick left or right goes to either side (two each way, at the way last chosen for each),
    /// the current kind's other ways above and below; it slides one place the way the stick went
    /// and settles; awake after a pick, asleep again later. With no sketch, none.
    #[test]
    fn the_carousel_shows_what_the_stick_can_pick() {
        let mut rig = Rig::sketch();
        rig.frame(at(0.0, 0.0, 0.0));
        let at_place = |c: &Carousel, across: f64, down: f64| {
            c.items.iter().find(|i| (i.across - across).abs() < 1e-9 && (i.down - down).abs() < 1e-9).map(|i| i.cmd)
        };
        let c = rig.draw.carousel(&rig.h.app, rig.now).unwrap();
        assert!(!c.awake);
        assert_eq!(c.items.iter().filter(|i| i.middle).map(|i| i.cmd).collect::<Vec<_>>(), [LINE]);
        assert_eq!(at_place(&c, 1.0, 0.0), Some("sketch.rectangle.two_point"));
        assert_eq!(at_place(&c, 2.0, 0.0), Some("sketch.circle.center"));
        assert_eq!(at_place(&c, -1.0, 0.0), Some("sketch.polygon.inscribed"), "round past the first");
        assert_eq!(at_place(&c, -2.0, 0.0), Some("sketch.slot.center_to_center"));
        assert_eq!(at_place(&c, 0.0, 1.0), Some(bridge::CONSTRUCTION_LINE), "the Line's other way, below it");
        assert!(c.items.iter().all(|i| i.down >= 0.0), "two ways: nothing above");
        // Right: the rectangle in the middle, sliding in from the right, its ways above and below.
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Right, rig.now), Some("sketch.rectangle.two_point"));
        let sliding = rig.draw.carousel(&rig.h.app, rig.now).unwrap();
        assert!(sliding.awake);
        assert_eq!(at_place(&sliding, 1.0, 0.0), Some("sketch.rectangle.two_point"), "where it was");
        assert_eq!(at_place(&sliding, 0.0, 0.0), Some(LINE));
        let c = rig.draw.carousel(&rig.h.app, rig.now + 1.0).unwrap();
        assert!(c.awake);
        assert_eq!(at_place(&c, 0.0, 0.0), Some("sketch.rectangle.two_point"));
        assert_eq!(at_place(&c, 0.0, 1.0), Some("sketch.rectangle.center"), "down: from its centre");
        assert_eq!(at_place(&c, 0.0, -1.0), Some("sketch.rectangle.rounded"), "up: round past the first");
        assert_eq!(at_place(&c, -1.0, 0.0), Some(LINE));
        // Down: from its centre, the one above now the corner to corner one.
        assert_eq!(rig.draw.flick(&mut rig.h.app, Direction::Down, rig.now + 1.0), Some("sketch.rectangle.center"));
        let c = rig.draw.carousel(&rig.h.app, rig.now + 2.0).unwrap();
        assert_eq!(at_place(&c, 0.0, -1.0), Some("sketch.rectangle.two_point"));
        assert_eq!(at_place(&c, 0.0, 1.0), Some("sketch.rectangle.three_point"));
        assert!(!rig.draw.carousel(&rig.h.app, rig.now + 1.0 + CAROUSEL_AWAKE_SECONDS + 0.1).unwrap().awake);
        // Two ways (a slot): the other one on its side only.
        let slot = Rig::sketch();
        let mut draw = SketchDraw { current: "sketch.slot.overall", ..SketchDraw::default() };
        draw.remember("sketch.slot.overall");
        let c = draw.carousel(&slot.h.app, 0.0).unwrap();
        assert_eq!((at_place(&c, 0.0, -1.0), at_place(&c, 0.0, 1.0)), (Some("sketch.slot.center_to_center"), None));
        // Left of the polygon, the slot as last chosen.
        draw.current = "sketch.polygon.inscribed";
        assert_eq!(at_place(&draw.carousel(&slot.h.app, 0.0).unwrap(), -1.0, 0.0), Some("sketch.slot.overall"));
        assert!(SketchDraw::default().carousel(&Harness::new().app, 0.0).is_none(), "no sketch open");
    }

    /// With entities of the open sketch selected, relations are on offer but the carousel lists
    /// the drawing tools still, the stick picking among them: its up and down the ways of
    /// drawing, its left and right the kinds of shape. A relation chosen elsewhere (the row on
    /// the sketch, the list at the laser, a word said) is applied in one undo step, the
    /// selection kept; one the solver refuses changes nothing.
    #[test]
    fn with_sketch_entities_selected_the_carousel_still_lists_the_drawing_tools() {
        const PARALLEL: &str = "sketch.constraint.parallel";
        const PERPENDICULAR: &str = "sketch.constraint.perpendicular";
        let mut rig = Rig::sketch();
        let line = |rig: &mut Rig, points: Value| {
            rig.h.app.run("sketch.line", json!({ "points": points })).unwrap()["curves"][0].as_str().unwrap().to_string()
        };
        let a = line(&mut rig, json!([[0, 0], [20, 5]]));
        let b = line(&mut rig, json!([[0, 10], [20, 22]]));
        rig.h.settle();
        rig.frame(at(50.0, 50.0, 0.0));
        assert!(!rig.draw.relating(&rig.h.app), "nothing selected: no relation on offer");
        let curve = |id: &str| Sel::SketchCurve { id: id.to_string(), sketch: None };
        rig.h.app.session.selection = vec![curve(&a), curve(&b)];
        rig.frame(at(50.0, 50.0, 0.0));
        assert!(rig.draw.relating(&rig.h.app), "two lines selected: relations on offer");
        let c = rig.draw.carousel(&rig.h.app, rig.now).unwrap();
        assert!(c.items.iter().all(|i| !bridge::RELATIONS.contains(&i.cmd)), "the drawing tools only: {c:?}");
        assert!(rig.draw.picks_variants(&rig.h.app), "up and down pick the way of drawing");
        let picked = rig.draw.flick(&mut rig.h.app, Direction::Right, rig.now);
        assert!(picked.is_some_and(|cmd| !bridge::RELATIONS.contains(&cmd)), "right picks a drawing tool: {picked:?}");
        // A relation chosen elsewhere is applied.
        let undo = rig.h.app.session.undo.len();
        let (said, applied) = rig.draw.apply_picked(&mut rig.h.app, PARALLEL, false).unwrap();
        assert!(applied && said.contains("Parallel"), "{said}");
        assert_eq!(rig.h.app.session.undo.len(), undo + 1, "one undo step");
        assert_eq!(rig.h.app.session.selection, vec![curve(&a), curve(&b)], "the selection kept");
        // Perpendicular to lines now parallel: the solver refuses, nothing changes.
        let (said, applied) = rig.draw.apply_picked(&mut rig.h.app, PERPENDICULAR, false).unwrap();
        assert!(!applied && said.contains("Perpendicular"), "{said}");
        assert_eq!(rig.h.app.session.undo.len(), undo + 1, "refused: nothing changed");
    }

    /// In an open sketch with no tool, a press and drag draws one line from where the trigger
    /// went down to where it is let go, with the Line tool (the current one to begin with),
    /// which then stops: the sketch stays open, and no press reaches the design as a click.
    #[test]
    fn a_press_and_drag_in_a_sketch_draws_one_line() {
        let mut rig = Rig::sketch();
        rig.drag([-20.0, 3.0, 0.0], [15.0, 8.0, 0.0]);
        let lines = rig.lines();
        assert!(matches!(lines.as_slice(), [(a, b)] if near(*a, -20.0, 3.0, 0.5) && near(*b, 15.0, 8.0, 0.5)), "{lines:?}");
        assert!(rig.h.app.tool.is_none() && rig.h.app.session.active_sketch.is_some(), "the tool stops, the sketch stays");
        let state = rig.draw.json();
        assert_eq!((state["last"].as_str(), state["tool"].as_str(), state["shape"].as_bool()), (Some("made"), Some(LINE), Some(false)));
        assert_eq!(rig.clicks, 0, "the trigger was the drawing's");
        assert!(rig.draw.readout().is_none(), "nothing drawn now");
    }

    /// By presses alone (control mode B) a press starts a line however far the ray goes before it
    /// is let go, and the next press ends it: one line, no polyline.
    #[test]
    fn by_presses_alone_a_press_starts_a_line_and_the_next_ends_it() {
        let mut rig = Rig::sketch();
        rig.presses_only = true;
        assert!(bridge::begin(&mut rig.h.app, LINE));
        rig.drag([-20.0, 3.0, 0.0], [15.0, 8.0, 0.0]);
        assert!(rig.lines().is_empty(), "the release puts nothing down");
        assert_eq!(rig.h.app.tool.as_ref().map(|t| t.pts.len()), Some(1), "the first point stays");
        assert_eq!(rig.draw.json()["shape"], true);
        rig.tap([30.0, -5.0, 0.0]);
        let lines = rig.lines();
        assert!(matches!(lines.as_slice(), [(a, b)] if near(*a, -20.0, 3.0, 0.5) && near(*b, 30.0, -5.0, 0.5)), "{lines:?}");
        assert_eq!(rig.draw.json()["shape"], false, "one line: no polyline goes on");
    }

    /// The right A puts a shape's next point down: a slot's middle line dragged out with the
    /// trigger, A where its width is makes the slot; and with the trigger still held, A ends the
    /// middle line and A again makes the slot.
    #[test]
    fn the_right_a_puts_the_next_point_of_a_shape_under_way() {
        let curves = |rig: &Rig| {
            let sid = rig.h.app.session.active_sketch.expect("a sketch is open");
            rig.h.app.session.model.state().sketch(sid).map_or(0, |ss| ss.sketch.curves.len())
        };
        // The middle line dragged and let go, then A.
        let mut rig = Rig::sketch();
        assert!(bridge::begin(&mut rig.h.app, "sketch.slot.center_to_center"));
        rig.drag([-20.0, 0.0, 0.0], [20.0, 0.0, 0.0]);
        assert_eq!((curves(&rig), rig.draw.json()["shape"].as_bool()), (0, Some(true)), "the slot is still under way");
        rig.frame(at(20.0, 8.0, 0.0));
        rig.frame(Hands { a: true, ..at(20.0, 8.0, 0.0) });
        assert!(curves(&rig) >= 4, "{} curves", curves(&rig));
        assert_eq!(rig.draw.json()["shape"], false);
        // The trigger held throughout: A for the middle line's end, A again for the width.
        let mut rig = Rig::sketch();
        assert!(bridge::begin(&mut rig.h.app, "sketch.slot.center_to_center"));
        rig.frame(at(-20.0, 0.0, 0.0));
        rig.frame(at(-20.0, 0.0, 0.0).pressed());
        rig.frame(at(0.0, 0.0, 0.0).pressed());
        rig.frame(at(20.0, 0.0, 0.0).pressed());
        rig.frame(Hands { a: true, ..at(20.0, 0.0, 0.0).pressed() });
        assert_eq!((curves(&rig), rig.draw.json()["shape"].as_bool()), (0, Some(true)));
        rig.frame(at(20.0, 8.0, 0.0).pressed());
        rig.frame(Hands { a: true, ..at(20.0, 8.0, 0.0).pressed() });
        assert!(curves(&rig) >= 4, "{} curves", curves(&rig));
        rig.frame(at(20.0, 8.0, 0.0));
        assert_eq!(rig.draw.json()["shape"], false);
    }

    /// A drag with Trim in hand: the piece its path crosses is shown while the trigger is held
    /// (Trim Along Path's dry run: the sketch as it was), and trimmed when it is let go, one undo
    /// step.
    #[test]
    fn a_trim_drag_shows_what_it_crosses_and_trims_it_on_release() {
        let mut rig = Rig::sketch();
        for points in [[[-30.0, 0.0], [30.0, 0.0]], [[0.0, -20.0], [0.0, 20.0]]] {
            rig.h.app.run("sketch.line", json!({ "points": points })).unwrap();
        }
        rig.h.settle();
        rig.frame(at(10.0, 12.0, 0.0));
        rig.draw.none = false;
        rig.draw.current = bridge::TRIM;
        let undo = rig.h.app.session.undo.len();
        // Down across the level line's right half, between the crossing and its end.
        rig.frame(at(10.0, 12.0, 0.0).pressed());
        rig.frame(at(10.0, 2.0, 0.0).pressed());
        rig.frame(at(10.0, -8.0, 0.0).pressed());
        assert_eq!(rig.draw.trim.as_ref().map(|trim| trim.removed.len()), Some(1), "the piece it would remove");
        assert!(rig.lines().iter().any(|(a, b)| a[0].max(b[0]) > 29.0), "nothing trimmed yet: {:?}", rig.lines());
        rig.frame(at(10.0, -8.0, 0.0));
        let lines = rig.lines();
        assert!(lines.iter().all(|(a, b)| a[0].max(b[0]) < 0.5), "the right half is gone: {lines:?}");
        assert_eq!(rig.h.app.session.undo.len(), undo + 1, "one undo step");
        assert_eq!(rig.draw.json()["last"], "trimmed");
    }

    /// The right B holding Trim (the left grip held, Select in hand) puts Trim in hand for as
    /// long, and Select again after; with the left trigger held a drag deletes the curves its
    /// path crosses whole, in one undo step, and a click the curve it is on.
    #[test]
    fn b_holds_trim_from_select_and_the_left_trigger_makes_it_delete() {
        let mut rig = Rig::sketch();
        for points in [[[-30.0, 0.0], [30.0, 0.0]], [[0.0, -20.0], [0.0, 20.0]], [[-30.0, 15.0], [30.0, 15.0]], [[-30.0, -40.0], [30.0, -40.0]]] {
            rig.h.app.run("sketch.line", json!({ "points": points })).unwrap();
        }
        rig.h.settle();
        rig.frame(at(10.0, 25.0, 0.0));
        // From a drawing tool in hand, which is in hand again after.
        rig.draw.none = false;
        let was = rig.draw.current;
        assert!(was != bridge::TRIM && rig.draw.hold_trim(&mut rig.h.app, true) && rig.draw.trims(&rig.h.app));
        rig.draw.hold_trim(&mut rig.h.app, false);
        assert!(rig.draw.current == was && !rig.draw.none && !rig.draw.trims(&rig.h.app));
        // From Select, a press of the trigger under way (a light touch of it): let go for it.
        rig.draw.none = true;
        assert!(rig.draw.selecting(&rig.h.app));
        rig.frame(at(10.0, 25.0, 0.0).pressed());
        assert!(rig.draw.hold_trim(&mut rig.h.app, true) && rig.draw.trims(&rig.h.app) && !rig.draw.selecting(&rig.h.app));
        assert!(!rig.draw.hold_trim(&mut rig.h.app, true), "taken once");
        let undo = rig.h.app.session.undo.len();
        // Down across the two level lines right of the plumb one, the left trigger held: B
        // itself draws the path, from where it went down.
        let left = |x: f64, y: f64| Hands { left_trigger: true, ..at(x, y, 0.0).pressed() };
        rig.frame(left(10.0, 25.0));
        rig.frame(left(10.0, 8.0));
        rig.frame(left(10.0, -8.0));
        assert_eq!(rig.draw.trim.as_ref().map(|trim| trim.crossed.len()), Some(2), "the two lines it crossed");
        assert!(rig.draw.preview_tint() > 0.0, "shown as deleting");
        assert_eq!(rig.lines().len(), 4, "nothing gone yet");
        // B and the left trigger let go together: still a delete.
        rig.draw.hold_trim(&mut rig.h.app, false);
        rig.frame(at(10.0, -8.0, 0.0));
        let lines = rig.lines();
        assert!(lines.len() == 2 && lines.iter().all(|(a, b)| a[0].abs().max(b[0].abs()) < 0.5 || a[1] < -30.0), "both went whole: {lines:?}");
        assert_eq!(rig.h.app.session.undo.len(), undo + 1, "one undo step");
        assert_eq!(rig.draw.json()["last"], "deleted");
        // B down and up again on the lowest line with the left trigger held takes it whole.
        assert!(rig.draw.trims(&rig.h.app), "Trim still, until the drag was done");
        rig.frame(Hands { left_trigger: true, ..at(10.0, -40.0, 0.0) });
        rig.draw.hold_trim(&mut rig.h.app, true);
        rig.frame(Hands { left_trigger: true, ..at(10.0, -40.0, 0.0) });
        rig.draw.hold_trim(&mut rig.h.app, false);
        rig.frame(Hands { left_trigger: true, ..at(10.0, -40.0, 0.0) });
        assert_eq!(rig.lines().len(), 1, "{:?}", rig.lines());
        // B let go: Select again, the drawing tool that was last in hand unchanged.
        rig.frame(at(10.0, 25.0, 0.0));
        rig.draw.hold_trim(&mut rig.h.app, false);
        assert!(rig.draw.selecting(&rig.h.app) && rig.draw.current == was);
    }

    /// With Select in hand a drag from none of the sketch's elements is a selection box: to the
    /// right it takes what is wholly inside it, to the left what it touches as well, each added
    /// to what is selected; a click on nothing clears the selection; the right A while it is
    /// dragged turns the box into a line that selects what it crosses, as it crosses it.
    #[test]
    fn selects_drag_is_a_box_and_a_turns_it_into_a_line() {
        let mut rig = Rig::sketch();
        // A short level line about the origin, and a long one above it.
        for points in [[[-5.0, 0.0], [5.0, 0.0]], [[-30.0, 10.0], [30.0, 10.0]]] {
            rig.h.app.run("sketch.line", json!({ "points": points })).unwrap();
        }
        rig.h.settle();
        rig.frame(at(-10.0, -5.0, 0.0));
        rig.draw.none = true;
        assert!(rig.draw.selecting(&rig.h.app));
        let curves = |rig: &Rig| rig.h.app.session.selection.iter().filter(|s| matches!(s, Sel::SketchCurve { .. })).count();
        // To the right, round the short line and across the long one: the short one alone.
        rig.frame(at(-10.0, -5.0, 0.0).pressed());
        rig.frame(at(0.0, 5.0, 0.0).pressed());
        rig.frame(at(10.0, 15.0, 0.0).pressed());
        assert_eq!(rig.draw.json()["stroke"], json!({"box": true, "crossing": false, "dragged": true, "taken": 1}));
        assert_eq!(curves(&rig), 0, "nothing selected until it is let go");
        assert_eq!(rig.clicks, 0, "the press is no click in the design");
        rig.frame(at(10.0, 15.0, 0.0));
        assert_eq!((curves(&rig), rig.draw.json()["last"].clone()), (1, json!("box_selected")));
        // To the left, touching the long line: it is added. (A frame with the trigger up between
        // two presses, as there always is.)
        rig.frame(at(10.0, 15.0, 0.0));
        rig.frame(at(10.0, 15.0, 0.0).pressed());
        rig.frame(at(0.0, 10.0, 0.0).pressed());
        rig.frame(at(-10.0, 5.0, 0.0).pressed());
        assert_eq!(rig.draw.json()["stroke"]["crossing"], true);
        rig.frame(at(-10.0, 5.0, 0.0));
        assert_eq!(curves(&rig), 2, "{:?}", rig.h.app.session.selection);
        // A click on nothing: nothing is selected.
        rig.frame(at(20.0, -20.0, 0.0));
        rig.frame(at(20.0, -20.0, 0.0).pressed());
        rig.frame(at(20.0, -20.0, 0.0));
        assert_eq!((curves(&rig), rig.draw.json()["last"].clone()), (0, json!("unselected")));
        // A while it is dragged: the path dragged so far is read as a line, so the long line
        // it crossed before A counts; let go, what the line crossed is selected.
        rig.frame(at(-20.0, 5.0, 0.0));
        rig.frame(at(-20.0, 5.0, 0.0).pressed());
        rig.frame(at(-20.0, 8.0, 0.0).pressed());
        rig.frame(at(-20.0, 12.0, 0.0).pressed());
        assert_eq!(rig.draw.json()["stroke"]["taken"], 0, "a box to the right round nothing");
        let said = rig.frame(Hands { a: true, ..at(-20.0, 12.0, 0.0).pressed() });
        assert_eq!(said.said[RIGHT], Some(solidcraft_ui_text::tr("vr.select_line").to_string()));
        assert_eq!(rig.draw.json()["stroke"], json!({"box": false, "crossing": false, "dragged": true, "taken": 1}));
        assert_eq!(curves(&rig), 0, "nothing selected until it is let go");
        // On down across the short line, and let go: both.
        rig.frame(at(-2.0, 5.0, 0.0).pressed());
        rig.frame(at(-2.0, -5.0, 0.0).pressed());
        rig.frame(at(-2.0, -5.0, 0.0));
        assert_eq!((curves(&rig), rig.draw.json()["last"].clone()), (2, json!("stroke_selected")));
        assert!(rig.draw.selecting(&rig.h.app), "Select still in hand");
    }

    /// Quick presses with the Line tool draw a polyline, a point each, and a press on its first
    /// point closes it; its tool then stops.
    #[test]
    fn quick_presses_draw_a_polyline_that_closes_on_its_first_point() {
        let mut rig = Rig::sketch();
        rig.tap([0.0, 0.0, 0.0]);
        assert_eq!(rig.draw.json()["polyline"], true);
        assert_eq!(rig.h.app.tool.as_ref().map(|t| t.pts.len()), Some(1), "the first point stays");
        rig.tap([20.0, 0.0, 0.0]);
        rig.tap([20.0, 10.0, 0.0]);
        assert_eq!(rig.lines().len(), 2);
        assert!(rig.h.app.tool.is_some(), "still drawing");
        rig.tap([0.0, 0.0, 0.0]);
        assert_eq!(rig.lines().len(), 3, "{:?}", rig.lines());
        assert_eq!(rig.draw.json()["last"], "closed");
        assert!(rig.h.app.tool.is_none() && rig.h.app.session.active_sketch.is_some());
    }

    /// B while a polyline is drawn ends it where it is (what was drawn stays, nothing is undone)
    /// and its tool stops; the next B is Back as ever.
    #[test]
    fn b_ends_a_polyline_before_it_is_back() {
        let mut rig = Rig::sketch();
        rig.tap([0.0, 0.0, 0.0]);
        rig.tap([20.0, 0.0, 0.0]);
        let undo = rig.h.app.session.undo.len();
        let said = rig.frame(Hands { b: true, ..at(20.0, 10.0, 0.0) }).said;
        assert!(!rig.buttons[RIGHT][BACK].pressed, "B was the drawing's");
        assert!(said[RIGHT].is_some());
        assert_eq!(rig.draw.json()["last"], "ended");
        assert!(rig.h.app.tool.is_none() && rig.lines().len() == 1 && rig.h.app.session.undo.len() == undo);
        rig.frame(at(20.0, 10.0, 0.0));
        rig.frame(Hands { b: true, ..at(20.0, 10.0, 0.0) });
        assert!(rig.buttons[RIGHT][BACK].pressed, "nothing under way: Back's");
    }

    /// Left X while the trigger drags a line: a rectangle from where the line began, at once,
    /// and the next drag draws a rectangle too. Y goes back to the line.
    #[test]
    fn x_while_dragging_changes_the_tool_keeping_its_first_point() {
        let mut rig = Rig::sketch();
        rig.frame(at(-10.0, -5.0, 0.0));
        rig.frame(at(-10.0, -5.0, 0.0).pressed());
        rig.frame(at(10.0, 5.0, 0.0).pressed());
        let pulses = rig.frame(Hands { x: true, ..at(10.0, 5.0, 0.0).pressed() }).pulses;
        assert!(pulses[LEFT].is_some());
        assert_eq!(rig.h.app.tool.as_ref().map(|t| t.cmd), Some("sketch.rectangle.two_point"));
        rig.frame(at(10.0, 5.0, 0.0));
        assert_eq!(rig.lines().len(), 4, "a rectangle");
        assert!(rig.h.app.tool.is_none());
        assert_eq!(rig.draw.json()["tool"], "sketch.rectangle.two_point", "the tool stays for the next shape");
        rig.drag([20.0, 0.0, 0.0], [30.0, 10.0, 0.0]);
        assert_eq!(rig.lines().len(), 8);
        // Y while dragging: back to the Line.
        rig.frame(at(40.0, 0.0, 0.0));
        rig.frame(at(40.0, 0.0, 0.0).pressed());
        rig.frame(Hands { y: true, ..at(50.0, 0.0, 0.0).pressed() });
        rig.frame(at(50.0, 0.0, 0.0));
        assert_eq!(rig.lines().len(), 9);
        assert_eq!(rig.draw.json()["tool"], LINE);
    }

    /// Undo is on the left Y out of the box. While the right trigger holds a shape, Y steps the
    /// drawing tool back and Undo reads it let go (on that press, and until it is let go after),
    /// so nothing is undone; with no shape held, Y is Undo's again, a press each.
    #[test]
    fn the_left_y_cycles_the_tool_while_a_shape_is_held_and_undoes_nothing() {
        use solidcraft_ui_egui::vr_settings::{Input, VrSettings};
        assert!(VrSettings::default().undo.reads(LEFT, Input::Secondary), "Undo on the left Y out of the box");
        let mut rig = Rig::sketch();
        rig.xy[LEFT][crate::UNDO] = true;
        rig.draw.current = "sketch.rectangle.two_point";
        rig.frame(at(-10.0, -5.0, 0.0));
        rig.frame(at(-10.0, -5.0, 0.0).pressed());
        rig.frame(at(10.0, 5.0, 0.0).pressed());
        rig.frame(Hands { y: true, ..at(10.0, 5.0, 0.0).pressed() });
        assert!(!rig.buttons[LEFT][crate::UNDO].pressed && !rig.buttons[LEFT][crate::UNDO].down, "Y was the drawing's");
        assert_eq!(rig.h.app.tool.as_ref().map(|t| t.cmd), Some(LINE), "back to the Line");
        // Let go of the trigger with Y still held: still not Undo's, until Y is let go.
        rig.frame(Hands { y: true, ..at(10.0, 5.0, 0.0) });
        assert!(!rig.buttons[LEFT][crate::UNDO].down, "held on from the drawing: not Undo's");
        rig.frame(at(10.0, 5.0, 0.0));
        // Nothing held: a fresh Y is Undo's, once a press.
        rig.frame(Hands { y: true, ..at(10.0, 5.0, 0.0) });
        assert!(rig.buttons[LEFT][crate::UNDO].pressed, "Undo's");
        rig.frame(Hands { y: true, ..at(10.0, 5.0, 0.0) });
        assert!(rig.buttons[LEFT][crate::UNDO].down && !rig.buttons[LEFT][crate::UNDO].pressed, "held: no second press");
    }

    /// The left trigger held snaps the shape's size to the level's step (1 mm with the stick in
    /// the middle), and the readout says so; with the stick back the point moves a tenth of the
    /// ray's movement from where it was.
    #[test]
    fn the_left_hand_snaps_the_size_and_sets_it_finely() {
        let mut rig = Rig::sketch();
        rig.frame(at(5.0, 30.0, 0.0));
        rig.frame(at(5.0, 30.0, 0.0).pressed());
        rig.frame(Hands { left_trigger: true, ..at(15.0, 30.0, 0.0).pressed() });
        // 23.2 long (the window's grid may hold the end a little off it, never past 23.5).
        rig.frame(Hands { left_trigger: true, ..at(28.2, 30.0, 0.0).pressed() });
        let readout = rig.draw.readout().unwrap_or_default().to_string();
        assert!(readout.contains("23") && readout.contains("snap"), "{readout}");
        assert_eq!((rig.draw.json()["snap"].as_bool(), rig.draw.json()["level"].as_str()), (Some(true), Some("normal")));
        rig.frame(Hands { left_trigger: true, ..at(28.2, 30.0, 0.0) });
        let lines = rig.lines();
        assert!(matches!(lines.as_slice(), [(a, b)] if near(*a, 5.0, 30.0, 1e-6) && near(*b, 28.0, 30.0, 1e-6)), "{lines:?}");
        // Fine: the stick back with the end at 15, the ray then moved 10 further: the end at 16.
        rig.frame(at(5.0, 60.0, 0.0));
        rig.frame(at(5.0, 60.0, 0.0).pressed());
        rig.frame(at(15.0, 60.0, 0.0).pressed());
        rig.frame(Hands { stick: -1.0, ..at(15.0, 60.0, 0.0).pressed() });
        assert_eq!((rig.draw.json()["level"].as_str(), rig.draw.json()["fine"].as_bool()), (Some("fine"), Some(true)));
        rig.frame(Hands { stick: -1.0, ..at(25.0, 60.0, 0.0).pressed() });
        rig.frame(Hands { stick: -1.0, ..at(25.0, 60.0, 0.0) });
        let lines = rig.lines();
        assert!(lines.iter().any(|(a, b)| near(*a, 5.0, 60.0, 0.3) && near(*b, 16.0, 60.0, 0.3)), "{lines:?}");
    }

    /// With nothing open, a press on the block's top face selects it as ever; pressed and dragged
    /// it opens a sketch on that face and draws a line on it from where the trigger went down to
    /// where it is let go.
    #[test]
    fn a_drag_on_a_flat_face_opens_a_sketch_there_and_draws() {
        let mut h = Harness::new();
        h.app.run("solid.box", json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"})).unwrap();
        h.settle();
        h.app.set_origin_shown(false);
        let mut rig = Rig::new(h);
        rig.tap([4.0, 2.0, 5.0]);
        assert!(rig.h.app.session.active_sketch.is_none(), "a press only selects");
        assert!(matches!(rig.h.app.session.selection.as_slice(), [Sel::Face { .. }]), "{:?}", rig.h.app.session.selection);
        rig.drag([4.0, 2.0, 5.0], [-4.0, -2.0, 5.0]);
        let ends: Vec<_> = rig.ends().into_iter().map(|(_, _, a, b)| (a, b)).collect();
        let close = |p: [f64; 3], q: [f64; 3]| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt() < 0.5;
        let (from, to) = ([4.0, 2.0, 5.0], [-4.0, -2.0, 5.0]);
        // The face's own edges are in the new sketch too (projected, as on the desktop).
        let drawn: Vec<_> = ends.iter().filter(|(a, b)| (close(*a, from) && close(*b, to)) || (close(*b, from) && close(*a, to))).collect();
        assert_eq!(drawn.len(), 1, "{ends:?}");
        assert!(rig.h.app.tool.is_none() && rig.h.app.session.active_sketch.is_some(), "the sketch stays open");
    }

    /// The press on a face pulled on all the way is the microphone's (`trigger_call`): dragged after
    /// that it opens no sketch, and the next press does as ever.
    #[test]
    fn a_press_the_microphone_took_opens_no_sketch() {
        let mut h = Harness::new();
        h.app.run("solid.box", json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"})).unwrap();
        h.settle();
        h.app.set_origin_shown(false);
        let mut rig = Rig::new(h);
        let (from, to) = ([4.0, 2.0, 5.0], [-4.0, -2.0, 5.0]);
        rig.frame(at(from[0], from[1], from[2]));
        rig.frame(at(from[0], from[1], from[2]).pressed());
        assert!(rig.draw.commits() && !rig.draw.holding(), "watched for a drag");
        rig.draw.drop_press();
        assert!(!rig.draw.commits());
        rig.frame(at(0.0, 0.0, 5.0).pressed());
        rig.frame(at(to[0], to[1], to[2]).pressed());
        rig.frame(at(to[0], to[1], to[2]));
        assert!(rig.h.app.session.active_sketch.is_none(), "no sketch");
        assert!(matches!(rig.h.app.session.selection.as_slice(), [Sel::Face { .. }]), "{:?}", rig.h.app.session.selection);
        rig.drag(from, to);
        assert!(rig.h.app.session.active_sketch.is_some(), "a press of its own");
    }

    /// The readout says the tool and the shape's sizes: a rectangle's width and height.
    #[test]
    fn the_readout_says_the_tool_and_the_shapes_sizes() {
        let mut rig = Rig::sketch();
        rig.draw.current = "sketch.rectangle.two_point";
        rig.frame(at(0.0, 0.0, 0.0));
        rig.frame(at(0.0, 0.0, 0.0).pressed());
        rig.frame(at(20.0, 10.0, 0.0).pressed());
        let name = bridge::name(&rig.h.app, "sketch.rectangle.two_point");
        let mm = |v: f64| solidcraft_ui_egui::prefs::show_mm(&rig.h.app, v, 1);
        let words = solidcraft_ui_text::format("vr.draw_box", &[("tool", &name), ("width", &mm(20.0)), ("height", &mm(10.0))]);
        assert_eq!(rig.draw.readout(), Some(words.as_str()));
        assert_eq!(rig.draw.json()["readout"], words);
        assert_eq!(shape_of("sketch.circle.center"), Some(Shape::Circle));
        assert_eq!(shape_of("sketch.dimension"), None);
    }

    /// The shape's sizes stand at the shape in the room as it is drawn (`labels`): a rectangle's
    /// width at the middle of its side along x through the first corner, its height at the middle
    /// of its side along y through the corner being placed, each along its side; the controller
    /// keeps the tool and no size. Nothing stands before a shape is under way.
    #[test]
    fn the_shapes_sizes_stand_at_the_shape() {
        let mut rig = Rig::sketch();
        rig.draw.current = "sketch.rectangle.two_point";
        rig.frame(at(0.0, 0.0, 0.0));
        assert!(rig.draw.labels(&rig.h.app, &ROOM).is_empty(), "nothing drawn yet");
        rig.frame(at(0.0, 0.0, 0.0).pressed());
        rig.frame(at(20.0, 10.0, 0.0).pressed());
        let mm = |v: f64| solidcraft_ui_egui::prefs::show_mm(&rig.h.app, v, 1);
        let labels = rig.draw.labels(&rig.h.app, &ROOM);
        let words: Vec<&str> = labels.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(words, [mm(20.0), mm(10.0)]);
        let near = |p: [f64; 3], q: [f64; 3]| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-6);
        assert!(near(labels[0].at, ROOM.apply([10.0, 0.0, 0.0])) && near(labels[1].at, ROOM.apply([20.0, 5.0, 0.0])), "{labels:?}");
        assert!(labels[0].along.is_some_and(|a| a[1].abs() < 1e-9 && a[0].abs() > 0.0), "along x: {labels:?}");
        assert!(labels[1].along.is_some_and(|a| a[0].abs() < 1e-9 && a[1].abs() > 0.0), "along y: {labels:?}");
        let (cmd, hint) = rig.draw.controller(&rig.h.app).expect("a shape under way");
        assert_eq!(cmd, "sketch.rectangle.two_point");
        assert!(hint.is_none_or(|h| !h.contains(&mm(10.0))), "no size at the controller");
    }

    /// B pressed while an element is being drawn, and held for frames as a thumb holds it, ends
    /// that element only: no press of it reaches Back (nothing is undone), and a trigger still
    /// held after starts nothing. A fresh press of B after the shape is finished is Back's.
    #[test]
    fn b_while_drawing_cancels_the_element_and_never_reaches_back() {
        let b = |h: Hands| Hands { b: true, ..h };
        // Held three frames, then let go.
        let hold_b = |rig: &mut Rig, h: Hands| {
            for _ in 0..3 {
                rig.frame(b(h));
            }
            rig.frame(h);
        };
        // Mid-drag, the trigger held through B and after it.
        let mut rig = Rig::sketch();
        let undo = rig.h.app.session.undo.len();
        rig.frame(at(-8.0, 3.0, 0.0));
        rig.frame(at(-8.0, 3.0, 0.0).pressed());
        rig.frame(at(10.0, 3.0, 0.0).pressed());
        hold_b(&mut rig, at(10.0, 3.0, 0.0).pressed());
        rig.frame(at(12.0, 3.0, 0.0).pressed());
        rig.frame(at(12.0, 3.0, 0.0));
        assert_eq!((rig.backs, rig.lines().len(), rig.h.app.session.undo.len()), (0, 0, undo), "{}", rig.draw.json());
        assert!(rig.h.app.tool.is_none() && rig.h.app.session.active_sketch.is_some());
        // After a quick press: the Line's first point, a rectangle's first corner.
        for tool in [LINE, "sketch.rectangle.two_point"] {
            let mut rig = Rig::sketch();
            rig.draw.current = tool;
            let undo = rig.h.app.session.undo.len();
            rig.tap([-8.0, 3.0, 0.0]);
            assert_eq!(bridge::points(&rig.h.app).len(), 1, "{tool}");
            hold_b(&mut rig, at(-8.0, 3.0, 0.0));
            assert_eq!((rig.backs, rig.lines().len(), rig.h.app.session.undo.len()), (0, 0, undo), "{tool}");
            assert!(rig.h.app.tool.is_none(), "{tool}: its tool stops");
        }
        // Mid-polyline: the segment drawn stays.
        let mut rig = Rig::sketch();
        rig.tap([-8.0, 3.0, 0.0]);
        rig.tap([12.0, 3.0, 0.0]);
        let undo = rig.h.app.session.undo.len();
        hold_b(&mut rig, at(12.0, 13.0, 0.0));
        assert_eq!((rig.backs, rig.lines().len(), rig.h.app.session.undo.len()), (0, 1, undo));
        // An arc waiting for the point it passes through.
        let mut rig = Rig::sketch();
        rig.draw.current = "sketch.arc.three_point";
        let undo = rig.h.app.session.undo.len();
        rig.drag([-8.0, 3.0, 0.0], [12.0, 3.0, 0.0]);
        assert_eq!(bridge::points(&rig.h.app).len(), 2);
        hold_b(&mut rig, at(2.0, 9.0, 0.0));
        assert_eq!((rig.backs, rig.h.app.session.undo.len()), (0, undo));
        assert!(rig.h.app.tool.is_none() && rig.ends().is_empty());
        // A fresh press after the shape is finished is Back's: with nothing open or running it
        // does nothing, and the shape stays (Undo is the left Y's).
        rig.drag([-8.0, 3.0, 0.0], [12.0, 3.0, 0.0]);
        rig.tap([2.0, 9.0, 0.0]);
        let made = rig.h.app.session.undo.len();
        assert!(made > undo && rig.h.app.tool.is_none());
        hold_b(&mut rig, at(2.0, 9.0, 0.0));
        assert_eq!((rig.backs, rig.h.app.session.undo.len()), (1, made), "one press of Back, nothing undone");
    }

    /// B right after a drag on a face opened a sketch there, the trigger still held: the element
    /// is dropped, the sketch stays open and nothing is undone.
    #[test]
    fn b_after_a_face_drag_opened_its_sketch_undoes_nothing() {
        let mut h = Harness::new();
        h.app.run("solid.box", json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"})).unwrap();
        h.settle();
        h.app.set_origin_shown(false);
        let mut rig = Rig::new(h);
        rig.frame(at(4.0, 2.0, 5.0));
        rig.frame(at(4.0, 2.0, 5.0).pressed());
        rig.frame(at(-4.0, -2.0, 5.0).pressed());
        assert!(rig.h.app.session.active_sketch.is_some(), "the sketch opened");
        let undo = rig.h.app.session.undo.len();
        let lines = rig.lines().len();
        for _ in 0..3 {
            rig.frame(Hands { b: true, ..at(-4.0, -2.0, 5.0).pressed() });
        }
        rig.frame(at(-4.0, -2.0, 5.0).pressed());
        rig.frame(at(-4.0, -2.0, 5.0));
        assert_eq!((rig.backs, rig.h.app.session.undo.len(), rig.lines().len()), (0, undo, lines));
        assert!(rig.h.app.session.active_sketch.is_some() && rig.h.app.tool.is_none());
    }

    /// The point drawn snaps onto an end within reach, the first one of a press too: where is
    /// given for the mark at the laser's end (`snap_at`: a point, so a square) and the readout
    /// names it; with nothing near there is none. A press on a face that opens a sketch puts its
    /// first point on the face's corner when it went down near it.
    #[test]
    fn the_drawn_point_snaps_and_the_headset_shows_where() {
        let mut rig = Rig::sketch();
        assert!(bridge::begin(&mut rig.h.app, LINE));
        rig.drag([5.0, 30.0, 0.0], [25.0, 30.0, 0.0]);
        assert_eq!(rig.lines().len(), 1);
        // Near the line's end (1.1 mm off at 100: 0.6°): the snap shows before the press.
        rig.frame(at(25.8, 30.7, 0.0));
        assert_eq!(rig.draw.json()["snapped"]["kind"], "end", "{}", rig.draw.json());
        let (mark, point) = rig.draw.snap_at().expect("a mark");
        assert!((mark[0] - 25.0).abs() < 1e-6 && (mark[1] - 30.0).abs() < 1e-6 && point, "at the end, a point: {mark:?}");
        let end = solidcraft_ui_text::tr(bridge::SnapKind::End.words()).to_string();
        assert!(rig.draw.readout().is_some_and(|r| r.contains(&end)), "{:?}", rig.draw.readout());
        // Pressed there and dragged away: the new line starts on that end exactly.
        rig.frame(at(25.8, 30.7, 0.0).pressed());
        rig.frame(at(25.8, 45.0, 0.0).pressed());
        rig.frame(at(25.8, 45.0, 0.0));
        let lines = rig.lines();
        assert!(lines.iter().any(|(a, b)| near(*a, 25.0, 30.0, 1e-9) && (b[1] - 45.0).abs() < 0.5), "{lines:?}");
        // Nothing near: no snap, no mark.
        rig.frame(at(-40.0, -40.0, 0.0));
        assert!(rig.draw.json()["snapped"].is_null() && rig.draw.snap_at().is_none());
        // A face drag beginning near the face's corner starts on the corner: 2.55 mm off it at
        // 100 (1.46°), and 1.8 off its edges, so that the ray is still on the face as it goes down.
        let mut h = Harness::new();
        h.app.run("solid.box", json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"})).unwrap();
        h.settle();
        h.app.set_origin_shown(false);
        let mut rig = Rig::new(h);
        rig.drag([8.2, 3.2, 5.0], [0.0, 0.0, 5.0]);
        let ends: Vec<_> = rig.ends().into_iter().map(|(_, _, a, b)| (a, b)).collect();
        let at_corner = |p: [f64; 3]| (p[0] - 10.0).abs() < 1e-6 && (p[1] - 5.0).abs() < 1e-6 && (p[2] - 5.0).abs() < 1e-6;
        let to_middle = |p: [f64; 3]| p[0].abs() < 0.5 && p[1].abs() < 0.5;
        assert!(ends.iter().any(|(a, b)| (at_corner(*a) && to_middle(*b)) || (at_corner(*b) && to_middle(*a))), "{ends:?}");
    }

    /// A rectangle sketched on XY, the sketch open, nothing running.
    /// A size given to the shape under way as if typed (what speech will do): the rectangle keeps
    /// it wherever the ray goes and is made with it, its sizes the sketch's dimensions; a value
    /// that is no size is refused and changes nothing.
    #[test]
    fn a_size_given_to_the_shape_under_way_is_kept_and_becomes_its_dimension() {
        let mut rig = Rig::sketch();
        rig.presses_only = true;
        assert!(bridge::begin(&mut rig.h.app, "sketch.rectangle.two_point"));
        assert!(bridge::size_boxes(&mut rig.h.app).is_empty(), "no shape under way");
        rig.tap([0.0, 0.0, 0.0]);
        let labels: Vec<_> = bridge::size_boxes(&mut rig.h.app).into_iter().map(|b| (b.label, b.kind, b.locked)).collect();
        assert_eq!(labels, [("Width", bridge::SizeKind::Length, false), ("Height", bridge::SizeKind::Length, false)]);
        assert!(bridge::set_size(&mut rig.h.app, "Width", "not a size").is_err());
        assert!(bridge::set_size(&mut rig.h.app, "Depth", "5 mm").is_err());
        assert!(bridge::size_boxes(&mut rig.h.app).iter().all(|b| !b.locked), "refused: as it was");
        assert_eq!(bridge::set_size(&mut rig.h.app, "Width", "33 mm"), Ok(()));
        assert_eq!(bridge::set_size(&mut rig.h.app, "Height", "20 mm"), Ok(()));
        // Placed with the ray somewhere else in that quarter: 33 by 20 all the same.
        rig.tap([7.0, 3.0, 0.0]);
        let lines = rig.lines();
        let long = |want: f64| lines.iter().filter(|(a, b)| ((a[0] - b[0]).hypot(a[1] - b[1]) - want).abs() < 1e-6).count();
        assert_eq!((lines.len(), long(33.0), long(20.0)), (4, 2, 2), "{lines:?}");
        let sid = rig.h.app.session.active_sketch.unwrap();
        let dimensions = rig.h.app.session.doc.sketch(sid).unwrap().constraints.iter().filter(|c| c.kind.is_dimension()).count();
        assert_eq!(dimensions, 2, "its width and its height are dimensions");
    }

    /// What a shape came to that was begun with a tool, sizes said for it, and put down by presses.
    #[derive(Debug)]
    struct Said {
        /// The sizes understood in the words, and the boxes they filled (at any stage).
        sizes: usize,
        filled: Vec<(&'static str, String)>,
        /// The sketch's dimensions' values (millimetres, radians), its lines' lengths and its
        /// circles' and arcs' radii, and where its first line ends.
        dimensions: Vec<f64>,
        lines: Vec<f64>,
        rounds: Vec<f64>,
        first_end: Option<[f64; 2]>,
    }

    /// `tool` begun in a sketch, its first point put down at the origin by a press, `heard` said
    /// (the words as a recogniser gives them), and the rest of the shape put down by presses up
    /// and to the right of it, the sizes that wait going in as each stage comes.
    fn said_into(tool: &str, heard: &str) -> Said {
        let mut rig = Rig::sketch();
        rig.presses_only = true;
        assert!(bridge::begin(&mut rig.h.app, tool), "{tool} starts");
        rig.tap([0.0, 0.0, 0.0]);
        let mut spoken = crate::spoken_sizes::SpokenSizes::default();
        let first = spoken.heard(&mut rig.h.app, heard, rig.now);
        let (sizes, mut filled) = (first.sizes, first.filled);
        for k in 0..4 {
            if rig.h.app.tool.as_ref().is_none_or(|t| t.pts.is_empty()) {
                break;
            }
            rig.tap([9.0 + 4.0 * f64::from(k), 6.0 + 5.0 * f64::from(k), 0.0]);
            if let Some(more) = spoken.settle(&mut rig.h.app, rig.now) {
                filled.extend(more.filled);
            }
        }
        let sid = rig.h.app.session.active_sketch.expect("a sketch is open");
        let dimensions = rig.h.app.session.doc.sketch(sid).unwrap().constraints.iter().filter_map(|c| c.kind.value()).collect();
        let state = rig.h.app.session.model.state();
        let ss = state.sketch(sid).unwrap();
        let shapes: Vec<_> = (0..ss.sketch.curves.len()).filter_map(|i| ss.sketch.shape(i)).collect();
        let lines: Vec<_> = shapes.iter().filter_map(|s| if let Curve::Line { a, b } = s { Some((*a, *b)) } else { None }).collect();
        Said {
            sizes,
            filled,
            dimensions,
            lines: lines.iter().map(|(a, b)| (a.x - b.x).hypot(a.y - b.y)).collect(),
            rounds: shapes.iter().filter_map(|s| if let Curve::Round { r, .. } = s { Some(*r) } else { None }).collect(),
            first_end: lines.first().map(|(_, b)| [b.x, b.y]),
        }
    }

    /// The speech simulation, run by hand: every case of the file `SOLIDCRAFT_SPOKEN_SIM` names
    /// (a list of `{"tool", "heard", ...}`, what a recogniser heard in a recording) goes into a
    /// shape of its tool as speech will put it there, and what the shape came to is written
    /// beside the file (`<file>.result.json`) for the simulation's script to mark.
    #[test]
    #[ignore = "the speech simulation: run by hand with SOLIDCRAFT_SPOKEN_SIM=<heard.json>"]
    fn spoken_sizes_simulation() {
        let Ok(path) = std::env::var("SOLIDCRAFT_SPOKEN_SIM") else { return };
        let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(&path).expect("the file is read")).expect("a list of cases");
        let results: Vec<Value> = cases
            .iter()
            .map(|case| {
                let made = said_into(case["tool"].as_str().expect("a tool"), case["heard"].as_str().expect("the words heard"));
                let mut out = case.clone();
                out["made"] = json!({
                    "sizes": made.sizes,
                    "filled": made.filled.iter().map(|(label, value)| json!([label, value])).collect::<Vec<_>>(),
                    "dimensions": made.dimensions,
                    "lines": made.lines,
                    "rounds": made.rounds,
                    "first_end": made.first_end,
                });
                out
            })
            .collect();
        std::fs::write(format!("{path}.result.json"), serde_json::to_string_pretty(&results).expect("json")).expect("the results are written");
    }

    /// Sizes said for the shape under way, in the words recognisers gave for recorded phrases
    /// (the speech simulation), with their units and without: the shape is made with them, each
    /// in the box it belongs in and a dimension of the sketch; a slot's width waits for its second
    /// stage; words with no size change nothing.
    #[test]
    fn sizes_said_go_into_the_shape_under_way_with_units_and_without() {
        let same = |got: &[f64], want: &[f64]| {
            let (mut got, mut want) = (got.to_vec(), want.to_vec());
            got.sort_by(f64::total_cmp);
            want.sort_by(f64::total_cmp);
            got.len() == want.len() && got.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-6)
        };
        // A rectangle: its width (across) and its height, in the unit said or the design's.
        for (heard, w, h) in [
            ("THIRTY THREE MILLIMETERS BY TWENTY MILLIMETERS", 33.0, 20.0),
            ("33 mm by 20 mm.", 33.0, 20.0),
            ("33mm by 20mm.", 33.0, 20.0),
            ("THIRTY THREE BY TWENTY", 33.0, 20.0),
            ("33 by 20.", 33.0, 20.0),
            ("65x42", 65.0, 42.0),
            ("TWO INCHES BY FOUR INCHES", 50.8, 101.6),
            ("2\" x 4\"", 50.8, 101.6),
            ("Three centimeters by 1.5 centimeters", 30.0, 15.0),
            ("WITH THIRTY HIGH TWENTY", 30.0, 20.0),
            ("With 30mm high-20mm.", 30.0, 20.0),
            ("height twenty width thirty", 30.0, 20.0),
        ] {
            let made = said_into("sketch.rectangle.two_point", heard);
            assert!(same(&made.lines, &[w, w, h, h]) && made.dimensions.len() == 2 && made.sizes == 2, "{heard}: {made:?}");
            assert!(made.first_end.is_some_and(|end| near(end, w, 0.0, 1e-6)), "{heard}: the width lies across: {made:?}");
        }
        // A circle: its diameter, or its radius where the words say so.
        for (heard, radius) in [
            ("TWENTY MILLIMETERS", 10.0),
            ("20mm", 10.0),
            ("TWENTY", 10.0),
            ("12.5", 6.25),
            ("7.25.", 3.625),
            ("RADIUS FIVE", 5.0),
            ("Radius 5mm", 5.0),
            ("Diameter 40 millimeters", 20.0),
            ("One and a half inches.", 19.05),
        ] {
            let made = said_into("sketch.circle.center", heard);
            assert!(same(&made.rounds, &[radius]) && made.dimensions.len() == 1, "{heard}: {made:?}");
        }
        // A line: its length, and its angle where one is said.
        for heard in ["FIFTY MILLIMETERS AT THIRTY DEGREES", "50mm at 30 degrees."] {
            let made = said_into(LINE, heard);
            let end = made.first_end.expect("a line");
            assert!(near(end, 50.0 * 30f64.to_radians().cos(), 25.0, 1e-6) && made.dimensions.len() == 2, "{heard}: {made:?}");
        }
        let made = said_into(LINE, "50");
        assert!(same(&made.lines, &[50.0]) && made.dimensions.len() == 1, "{made:?}");
        // A slot: its length now, its width once its second stage shows the box.
        for heard in ["FORTY BY TEN", "40 millimeters by 10 millimeters"] {
            let made = said_into("sketch.slot.center_to_center", heard);
            assert_eq!(made.filled.iter().map(|(label, _)| *label).collect::<Vec<_>>(), ["Length", "Width"], "{heard}");
            assert!(same(&made.lines, &[40.0; 3]) && same(&made.rounds, &[5.0; 2]) && made.dimensions.len() == 2, "{heard}: {made:?}");
        }
        // A polygon: its radius and how many sides.
        for heard in ["RADIUS TEN SIX SIDES", "Radius 10-6 sides."] {
            let made = said_into("sketch.polygon.inscribed", heard);
            assert!(same(&made.lines, &[10.0; 6]) && made.dimensions.len() == 1, "{heard}: {made:?}");
        }
        // No size in the words: the shape is as the presses put it, with no dimension.
        let made = said_into("sketch.rectangle.two_point", "make it a bit bigger");
        assert!(made.sizes == 0 && made.filled.is_empty() && made.dimensions.is_empty() && made.lines.len() == 4, "{made:?}");
    }

    /// Sizes said before a shape is begun wait for it and go into it as its first point is put
    /// down; waiting too long, they are dropped.
    #[test]
    fn sizes_said_before_a_shape_wait_for_it() {
        let mut rig = Rig::sketch();
        rig.presses_only = true;
        assert!(bridge::begin(&mut rig.h.app, "sketch.rectangle.two_point"));
        rig.frame(at(0.0, 0.0, 0.0));
        let mut spoken = crate::spoken_sizes::SpokenSizes::default();
        let heard = spoken.heard(&mut rig.h.app, "thirty three by twenty", rig.now);
        assert_eq!((heard.sizes, heard.filled.len(), heard.waiting), (2, 0, 2));
        assert_eq!(spoken.settle(&mut rig.h.app, rig.now), None, "no shape yet");
        rig.tap([0.0, 0.0, 0.0]);
        let went = spoken.settle(&mut rig.h.app, rig.now).expect("they go into the shape begun");
        assert_eq!((went.filled.len(), spoken.waiting()), (2, 0));
        rig.tap([9.0, 6.0, 0.0]);
        let lengths: Vec<f64> = rig.lines().iter().map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).collect();
        assert!(lengths.len() == 4 && lengths.iter().all(|l| (l - 33.0).abs() < 1e-6 || (l - 20.0).abs() < 1e-6), "{lengths:?}");
        // Said, and no shape begun for too long.
        rig.frame(at(40.0, 0.0, 0.0));
        let heard = spoken.heard(&mut rig.h.app, "5", rig.now);
        assert_eq!(heard.waiting, 1);
        assert_eq!(spoken.settle(&mut rig.h.app, rig.now + 100.0), None);
        assert_eq!(spoken.waiting(), 0, "dropped");
    }

    /// Free of the sketch's elements (control mode B's left trigger held): the point drawn snaps
    /// onto no end within reach, neither a press's first point nor the one put where it is let go,
    /// and no snap is shown.
    #[test]
    fn free_of_the_sketchs_elements_the_drawn_point_snaps_onto_nothing() {
        let mut rig = Rig::sketch();
        assert!(bridge::begin(&mut rig.h.app, LINE));
        rig.drag([5.0, 30.0, 0.0], [25.0, 30.0, 0.0]);
        assert_eq!(rig.lines().len(), 1);
        rig.draw.free_of_geometry(true);
        // 0.85 off the line's start (0.5° at 100): within the snap's reach, and the tool's own.
        rig.frame(at(5.6, 30.6, 0.0));
        assert!(rig.draw.snap_at().is_none(), "no snap shown");
        rig.frame(at(5.6, 30.6, 0.0).pressed());
        rig.frame(at(12.0, 45.0, 0.0).pressed());
        // Let go 0.85 off the line's end.
        rig.frame(at(25.6, 30.6, 0.0).pressed());
        rig.frame(at(25.6, 30.6, 0.0));
        let lines = rig.lines();
        assert!(lines.iter().any(|(a, b)| near(*a, 5.6, 30.6, 1e-6) && near(*b, 25.6, 30.6, 1e-6)), "where the ray was: {lines:?}");
        // Snapping again: the same press starts on the end.
        rig.draw.free_of_geometry(false);
        rig.frame(at(5.6, 29.4, 0.0));
        assert!(rig.draw.snap_at().is_some());
    }

    /// The shape under way made construction geometry (control mode B's X): that shape, whatever
    /// its tool, and the next one is normal again; with no shape under way nothing changes.
    #[test]
    fn a_shape_under_way_is_made_construction_geometry_for_itself_only() {
        let construction = |rig: &Rig| {
            let sid = rig.h.app.session.active_sketch.expect("a sketch is open");
            rig.h.app.session.doc.sketch(sid).unwrap().curves.iter().map(|c| c.construction).collect::<Vec<_>>()
        };
        let mut rig = Rig::sketch();
        assert!(bridge::begin(&mut rig.h.app, "sketch.rectangle.two_point"));
        rig.frame(at(0.0, 0.0, 0.0));
        assert_eq!(rig.draw.toggle_construction(&mut rig.h.app), None, "nothing under way");
        rig.frame(at(0.0, 0.0, 0.0).pressed());
        rig.frame(at(10.0, 5.0, 0.0).pressed());
        assert_eq!(rig.draw.toggle_construction(&mut rig.h.app), Some(true));
        rig.frame(at(20.0, 10.0, 0.0).pressed());
        assert!(bridge::construction(&rig.h.app), "kept on while the rectangle is drawn");
        rig.frame(at(20.0, 10.0, 0.0));
        let made = construction(&rig);
        assert!(made.len() >= 4 && made.iter().all(|c| *c), "the rectangle is construction geometry: {made:?}");
        assert!(!bridge::construction(&rig.h.app), "off again once it is made");
        // The next one is normal; toggled twice, normal too.
        rig.frame(at(30.0, 0.0, 0.0));
        rig.frame(at(30.0, 0.0, 0.0).pressed());
        rig.frame(at(35.0, 5.0, 0.0).pressed());
        assert_eq!(rig.draw.toggle_construction(&mut rig.h.app), Some(true));
        assert_eq!(rig.draw.toggle_construction(&mut rig.h.app), Some(false));
        rig.frame(at(40.0, 10.0, 0.0).pressed());
        rig.frame(at(40.0, 10.0, 0.0));
        let all = construction(&rig);
        assert!(all.len() > made.len() && all[made.len()..].iter().all(|c| !*c), "{all:?}");
    }

    fn rectangles(corners: &[([f64; 2], [f64; 2])]) -> Rig {
        let mut h = Harness::new();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        for (p0, p1) in corners {
            h.app.run("sketch.rectangle.two_point", json!({"p0": p0, "p1": p1})).unwrap();
        }
        h.settle();
        Rig::new(h)
    }

    /// The Extrude dialog's picks.
    fn extruding(rig: &Rig) -> Option<usize> {
        rig.h
            .app
            .dialog
            .as_ref()
            .filter(|d| matches!(d.kind, solidcraft_ui_egui::dialogs::Kind::Extrude { .. }))
            .map(|d| d.inputs.first().map_or(0, |i| i.items.len()))
    }

    /// With nothing open, the trigger held on a shown sketch's closed shape selects it as ever, and
    /// the hand moved across the sketch's plane past the threshold starts Extrude on it, the hand
    /// going on pulling its distance; a hand that only slides along the plane pulls nothing.
    #[test]
    fn pulling_a_shown_sketchs_closed_shape_with_the_trigger_starts_extrude() {
        let mut rig = rectangles(&[([0.0, 0.0], [20.0, 10.0])]);
        rig.h.app.run("sketch.finish", json!({})).unwrap();
        rig.h.settle();
        assert!(rig.h.app.session.active_sketch.is_none());
        rig.frame(at(5.0, 5.0, 0.0));
        rig.frame(at(5.0, 5.0, 0.0));
        assert!(bridge::profile_over(&rig.h.app).is_some(), "the pointer is on the closed shape");
        rig.frame(at(5.0, 5.0, 0.0).pressed());
        assert_eq!(rig.draw.json()["press"]["stage"], "profile", "{}", rig.draw.json());
        rig.frame(at(5.01, 5.0, 0.0).pressed());
        assert_eq!(extruding(&rig), None, "slid along the plane: no pull");
        rig.frame(Hands { lift: 0.02, ..at(5.0, 5.0, 0.0).pressed() });
        assert_eq!(extruding(&rig), Some(1), "Extrude on the shape: {}", rig.draw.json());
        assert_eq!(rig.draw.json()["last"], "pulled");
        for lift in [2.0, 6.0, 10.0, 10.0] {
            rig.frame(Hands { lift, ..at(5.0, 5.0, 0.0).pressed() });
        }
        let pull = &rig.handles.json()["pull"];
        assert_eq!(pull["by"], "trigger", "{pull}");
        assert!((pull["value"].as_f64().unwrap().abs() - 10.0).abs() < 0.1, "{pull}");
        rig.frame(Hands { lift: 10.0, ..at(5.0, 5.0, 0.0) });
        assert_eq!(extruding(&rig), Some(1), "let go, Extrude stays open");
    }

    /// The trigger held in a closed region and the hand pulled back along its aim past the
    /// threshold: nothing is drawn (the press's point is dropped, no undo step but the sketch's own
    /// finish, as Extrude started from the window makes it), Extrude opens on the region, and the
    /// hand goes on pulling its distance with the trigger: 10 more hand, 10 mm. Let go, Extrude
    /// stays open.
    #[test]
    fn pulling_a_region_with_the_trigger_starts_extrude_on_it() {
        let mut rig = rectangles(&[([0.0, 0.0], [20.0, 10.0])]);
        // What Extrude started from the window on the same profile leaves in the history.
        let mut window = Harness::new();
        window.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        window.app.run("sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [20, 10]})).unwrap();
        window.settle();
        let sketch = window.app.session.active_sketch.unwrap();
        window.app.run("select.set", json!({"items": [Sel::Profile { sketch, index: 0 }]})).unwrap();
        window.app.start("solid.extrude");
        let expected = window.app.session.undo.len();
        rig.frame(at(5.0, 5.0, 0.0));
        rig.frame(at(5.0, 5.0, 0.0).pressed());
        assert_eq!(bridge::points(&rig.h.app).len(), 1, "a press puts its point down first");
        rig.frame(Hands { lift: 0.01, ..at(5.0, 5.0, 0.0).pressed() });
        assert_eq!(extruding(&rig), None, "1 cm: not yet");
        rig.frame(Hands { lift: 0.02, ..at(5.0, 5.0, 0.0).pressed() });
        assert_eq!(extruding(&rig), Some(1), "Extrude on the profile: {}", rig.draw.json());
        assert_eq!(rig.draw.json()["last"], "pulled");
        assert!(rig.h.app.session.active_sketch.is_none() && rig.h.app.tool.is_none(), "the sketch finished");
        assert_eq!(rig.h.app.session.undo.len(), expected, "no step of the press");
        let state = rig.h.app.session.model.state();
        let curves = state.sketches.iter().map(|s| s.sketch.curves.len()).sum::<usize>();
        assert_eq!(curves, 4, "nothing drawn");
        for lift in [2.0, 6.0, 10.0, 10.0] {
            rig.frame(Hands { lift, ..at(5.0, 5.0, 0.0).pressed() });
        }
        let pull = &rig.handles.json()["pull"];
        assert_eq!(pull["by"], "trigger", "{pull}");
        // Toward the hand's side of the plane, whichever way Extrude's arrow points.
        assert!((pull["value"].as_f64().unwrap().abs() - 10.0).abs() < 0.1, "{pull}");
        rig.frame(Hands { lift: 10.0, ..at(5.0, 5.0, 0.0) });
        assert!(rig.handles.json()["pull"].is_null());
        assert_eq!(extruding(&rig), Some(1), "let go, Extrude stays open");
        assert_eq!((rig.clicks, rig.backs), (0, 0));
    }

    /// The ray swept past the drawing's threshold first: a drawing, never a pull; and a quick
    /// press in a region is a point of the drawing tool as ever.
    #[test]
    fn a_sweep_first_draws_in_a_region() {
        let mut rig = rectangles(&[([0.0, 0.0], [20.0, 10.0])]);
        rig.frame(at(5.0, 5.0, 0.0));
        rig.frame(at(5.0, 5.0, 0.0).pressed());
        rig.frame(at(15.0, 5.0, 0.0).pressed());
        rig.frame(Hands { lift: 0.05, ..at(15.0, 5.0, 0.0).pressed() });
        rig.frame(Hands { lift: 0.05, ..at(15.0, 5.0, 0.0) });
        assert_eq!(extruding(&rig), None);
        assert_eq!(rig.lines().len(), 5, "a line drawn in the rectangle");
        rig.tap([5.0, 5.0, 0.0]);
        assert_eq!((extruding(&rig), bridge::points(&rig.h.app).len()), (None, 1), "a press: a point");
    }

    /// In an open sketch a press pulls nothing ([`PULL_IN_SKETCH`]); where that is switched on,
    /// with several profiles selected and the press in one of them, the pull extrudes them all.
    #[test]
    fn a_pull_extrudes_every_profile_selected() {
        let mut rig = rectangles(&[([0.0, 0.0], [10.0, 10.0]), ([20.0, 0.0], [30.0, 10.0])]);
        // Open, the same press and pull start no Extrude.
        rig.frame(at(5.0, 5.0, 0.0));
        rig.frame(at(5.0, 5.0, 0.0).pressed());
        rig.frame(Hands { lift: 0.03, ..at(5.0, 5.0, 0.0).pressed() });
        rig.frame(at(5.0, 5.0, 0.0));
        assert_eq!(extruding(&rig), None, "no pull in the open sketch: {}", rig.draw.json());
        let switch = "solidcraft_vr_ui::sketch_draw::PULL_IN_SKETCH";
        assert!(solidcraft_vr::tune::set(switch, Some(1.0)));
        let mut rig = rectangles(&[([0.0, 0.0], [10.0, 10.0]), ([20.0, 0.0], [30.0, 10.0])]);
        let sketch = rig.h.app.session.active_sketch.unwrap();
        let items = [Sel::Profile { sketch, index: 0 }, Sel::Profile { sketch, index: 1 }];
        rig.h.app.run("select.set", json!({"items": items})).unwrap();
        rig.frame(at(5.0, 5.0, 0.0));
        rig.frame(at(5.0, 5.0, 0.0).pressed());
        rig.frame(Hands { lift: 0.03, ..at(5.0, 5.0, 0.0).pressed() });
        let pulled = extruding(&rig);
        solidcraft_vr::tune::set(switch, None);
        assert_eq!(pulled, Some(2), "{}", rig.draw.json());
    }
}
