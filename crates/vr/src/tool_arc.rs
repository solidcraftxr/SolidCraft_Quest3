//! The tool arc: a curved row of tool cards that opens in front of the hand while a button is
//! held, with a column of further entries above and below each card, and an editor that arranges
//! them where they stand.
//!
//! - Opening ([`ToolArc::open`]) puts the focus item on the controller's ray, 11 cm out, and the
//!   others left and right of it in their order, along an arc whose middle is toward the person
//!   (or along a straight row). The cards pop in from the focus outwards.
//! - The hand points with a pointer from it: by default where the controller points (its turn
//!   and tilt since the arc opened, each through a gain and less a wobble, 1 and 0 out of the box).
//!   Where it crosses the row (straight or curved, in the level plane: [`crossing`]) moves as the
//!   hand moves or the wrist turns, and the row slides the other way, twice as far by default, so
//!   the next items come under it quickly. The card the crossing is on, where it is drawn, is
//!   hovered; between two cards the hovered one holds until the crossing is 0.6 of a spacing past
//!   it. Each change of it gives a tick.
//! - How high it points is its rise: how much higher it passes the row than the controller's ray
//!   did as the arc opened. Past +2.8 cm the hovered item's up column opens, past −2.8 cm its down
//!   column; it closes once the rise is back within 1.4 cm. The entry picked is the one level with
//!   where it points, an entry every 2 cm of rise. The column slides toward the hand as it goes
//!   and stops once its last entry is level.
//! - The pointer's end ([`ToolArc::pointer`]) is on the front of the picked card's box, and eases
//!   from one card to the next over 0.09 s; the card the hand is on is highlighted
//!   ([`ToolArc::glow`]).
//! - The row follows the hand a little in and out and turns a little with the controller, but
//!   only while the hand moves across the items (faster sideways than up or down), so reaching up
//!   or down a column, or turning the wrist, leaves it still. The turn that points counts from
//!   where the row has turned to.
//! - Letting go ([`ToolArc::close`]) takes the hovered entry: its card flies to where the host
//!   asks (the drawing cursor) and shrinks, and the others shrink away.
//! - Opened on its microphone ([`ToolArc::open_on_mic`]), the arc shows that alone, where its
//!   middle is, for a host that listens for a tool's name. The hand moving left or right off it
//!   ([`MIC_STEP`]) brings the row up round it, the hand on the item beside it; it stays among
//!   them as a place of the row that is no tool.
//! - Pinned ([`ToolArc::pin`]), the open arc stays open without its button and is arranged: a
//!   "+" at each end of the row, and a smaller one at the far end of each column, offers the
//!   tools not there yet (the palette) in a column of their own; Reset puts the tab's own layout
//!   back; the trigger or the arc's button picks a tool up, carries it along the row (or along its
//!   column, past the row into the opposite one) and drops it; B takes it out
//!   ([`ToolArc::edit`]). Let go ([`ToolArc::unpin`]), it hands back the layout to keep and
//!   closes.
//!
//! Items are plain data (ids the host names and draws) and the layout is only the list and the
//! focus. The arc knows nothing of buttons: the host feeds it the controller's poses (and while it
//! is edited, the buttons that edit it) each frame and draws the [`Card`]s it gives back. Every
//! eased value moves as `x += (target − x)·(1 − e^(−rate·dt))`, so the motion is the same at any
//! frame rate.

use std::f64::consts::TAU;

use solidcraft_xr::input::Pulse;
use solidcraft_xr::view::Pose;

use crate::controller_fit::Controller;
use crate::vector::{add, cross, dot, finite, length, scale, sub, unit};

/// How far apart neighbouring items are along the row (metres, along the arc).
pub const SPACING: f64 = 0.07;

/// How big a row card is at scale 1 (metres across its longest side). With [`SPACING`] between
/// their middles, even a hovered card (1.2 times as big) leaves a gap to its neighbours.
pub const CARD_SIZE: f64 = 0.045;

/// How big a column card is at rest (metres). A column card's [`Card::scale`] counts in
/// [`CARD_SIZE`]s as a row card's does, so every card is drawn `CARD_SIZE · scale` across.
pub const COLUMN_CARD_SIZE: f64 = 0.032;

/// How far apart the entries of a column are (metres).
pub const COLUMN_SPACING: f64 = 0.06;

/// The most entries a column shows; the rest are left out, as a taller column would reach past
/// where the arm goes.
pub const MAX_COLUMN: usize = 8;

/// How long a card takes to pop in as the arc opens, and a column as it opens (seconds).
pub const OPEN_TIME: f64 = 0.22;

/// How long the closing takes (seconds): the chosen card's flight and the others shrinking away.
pub const CLOSE_TIME: f64 = 0.16;

/// The pulse as the arc opens.
pub const OPEN_PULSE: Pulse = Pulse { amplitude: 0.3, seconds: 0.04 };

/// The pulse as a row item is picked.
pub const ITEM_PULSE: Pulse = Pulse { amplitude: 0.6, seconds: 0.06 };

/// The pulse as a column entry is picked.
pub const COLUMN_PULSE: Pulse = Pulse { amplitude: 0.5, seconds: 0.05 };

/// A frame longer than this (seconds) counts as this long: after a stall the row eases on rather
/// than jumping, and the clocks stay small numbers.
pub const LONGEST_STEP: f64 = 0.25;

/// The most items the row takes while it is arranged: past it, the "+" at its ends adds no more.
/// Twelve tools and the one item the app adds to a tab's row itself (its presets).
pub const MAX_ROW: usize = 13;

/// The most tools of the palette one column offers while the arc is arranged.
pub const MAX_PALETTE: usize = 24;

/// The most places of the row: [`MAX_ROW`] tools and, while it is arranged, a "+" at each end and
/// Reset.
pub const ROW_PLACES: usize = MAX_ROW + 3;

/// The most places of a column: its tools and, while the arc is arranged, its "+" and the palette
/// past it.
pub const COLUMN_PLACES: usize = MAX_COLUMN + MAX_PALETTE;

/// The pulse as the arc is pinned to be arranged, and as it is let go (its layout kept).
pub const PIN_PULSE: Pulse = Pulse { amplitude: 0.5, seconds: 0.05 };

/// The pulse for each change made while the arc is arranged: a tool picked up, dropped, added or
/// taken out, the layout reset.
pub const EDIT_PULSE: Pulse = Pulse { amplitude: 0.5, seconds: 0.04 };

/// While the arc is arranged the trigger counts as pressed once past this...
pub const TRIGGER_ON: f32 = 0.15;

/// ...and as let go once back under this.
pub const TRIGGER_OFF: f32 = 0.05;

/// The most tools a palette holds (a host could hand over any number).
const MAX_TOOLS: usize = 256;

/// A tool carried along the row stands this much above it (metres)...
const CARRY_RISE: f64 = 0.024;

/// ...and one carried along a column this far out of it toward the person (metres).
const CARRY_OUT: f64 = 0.024;

/// A column's "+" is this much smaller than its tools' cards.
const ADD_SIZE: f64 = 0.7;

/// The room's up.
const UP: [f64; 3] = [0.0, 1.0, 0.0];

/// Forward when neither the controller nor the head says which way it is: the room's −Z.
const WORLD_FORWARD: [f64; 3] = [0.0, 0.0, -1.0];

/// Each card pops in this long after its neighbour nearer the focus (seconds).
const OPEN_STAGGER: f64 = 0.025;

/// How fast the hover, the row's slide and the column's slide ease (per second). The Browser
/// menu's columns ease at it too (`browser_menu`).
pub(crate) const EASE_RATE: f64 = 14.0;

/// How fast the hand's measured speed is smoothed (per second).
pub(crate) const SPEED_RATE: f64 = 12.0;

/// How fast the in/out and turn nudges ease (per second): slower than the hand, so they damp it.
pub(crate) const FOLLOW_RATE: f64 = 7.0;

/// How much of the hand's move in or out the row follows.
const FOLLOW_GAIN: f64 = 1.0;

/// The most the row turns with the controller (degrees).
const TURN_MAX_DEGREES: f64 = 20.0;

/// A tilt or a turn counts this much past the wobble at most (degrees): further, the pointing
/// would shoot off up the column or along the row.
const POINT_MAX_DEGREES: f64 = 70.0;

/// The pointer heads at most this far up or down, and this far from across the row (degrees),
/// so it always meets the row.
const STEEPEST_DEGREES: f64 = 80.0;

/// The hand counts as moving one way once it moves faster than this that way (metres a second).
pub(crate) const MOVING_SPEED: f64 = 0.03;

/// The row is taken as at least this far in front of the hand when its tilt is turned into a
/// height or its turn into a place along the row (metres), so a hand pushed through the row
/// still points.
const NEAREST_ROW: f64 = 0.04;

/// A curve this small or less is a straight row.
const STRAIGHT: f64 = 0.001;

/// A pointing direction whose level part is shorter than this points straight up or down and
/// says nothing about which way is forward.
const LEVEL_MIN: f64 = 0.01;

/// A hand farther than this from where the arc opened (metres) is a tracking glitch, not a reach.
const REACH: f64 = 2.0;

/// A position farther than this from the room's origin on any axis (metres) is not a real one.
const FARTHEST: f64 = 1.0e4;

/// The open clock stops here (seconds), long after every card is in.
const LONGEST_OPEN: f64 = 1.0e6;

/// A hovered card is this many times as big as at rest...
const HOVER_GROWTH: f64 = 1.2;

/// A hovered column card is this many times as big as at rest (its own: a column card is smaller).
const COLUMN_GROWTH: f64 = 1.4;

/// ...rises this much (metres)...
const HOVER_RISE: f64 = 0.012;

/// ...swings this far either way about its up (radians: 10°, 20° from end to end)...
const HOVER_SWING: f64 = 10.0 * TAU / 360.0;

/// ...once back and forth in this long (seconds), a calm sine...
const SWING_PERIOD: f64 = 2.5;

/// ...and bobs this far up and down (metres)...
const BOB: f64 = 0.004;

/// ...this fast (radians a second).
const BOB_SPEED: f64 = 5.0;

/// Column cards bob this much even when not hovered (metres), so the column looks alive.
const COLUMN_BOB: f64 = 0.0016;

/// A closing column sinks this far toward the row as it fades (metres).
const COLUMN_SINK: f64 = 0.03;

/// Column cards stand turned this much about their up (degrees), a three-quarter view for hosts
/// with solid icons.
const COLUMN_TURN_DEGREES: f64 = 25.0;

/// How much later in the column's opening each entry grows, as a share of the opening.
const COLUMN_STAGGER: f64 = 0.15;

/// The picked column entry stays picked until the hand points this many entries away from it,
/// so it does not flicker between two at the halfway line. The row's hovered place likewise,
/// counted in spacings, once the pointer has left its card.
pub(crate) const KEEP_BAND: f64 = 0.6;

/// The chosen card shrinks to this share of its size as it flies.
const SHRUNK: f64 = 0.15;

/// How long the pointer's end takes to ease from one card to the next (seconds)... The Browser
/// menu's pointer eases the same way (`browser_menu`).
pub(crate) const END_EASE: f64 = 0.09;

/// ...critically damped with this time constant (seconds), so it neither jumps nor overshoots.
const END_SETTLE: f64 = 0.022;

/// How far past the row's first or last card the hand points before the arc starts to shrink away
/// (metres of the pointer's own travel along the row; the row slides the other way, so on the
/// cards as drawn it is [`Settings::slide`] + 1 times as far): up to here nothing happens, so the
/// end card stays easy to take. The Browser menu's `CLOSE_FROM`.
pub const LEAVE_FROM: f64 = 0.03;

/// How far past the row's first or last card the hand points before the arc closes, taking
/// nothing (metres, as [`LEAVE_FROM`]). The Browser menu's `CLOSE_AT`.
pub const LEAVE_AT: f64 = 0.07;

/// How small the arc has shrunk as the hand reaches [`LEAVE_AT`] (a share of its size). The
/// Browser menu's `CLOSE_SMALL`.
pub const LEAVE_SMALL: f64 = 0.5;

/// The arc opened on its microphone alone ([`ToolArc::open_on_mic`]): how far left or right of
/// it, as it is drawn, the hand points before the row comes up round it (in [`SPACING`]s: 1 is
/// where the item beside it stands). Held to [`MIC_STEPS`], within which that item is the nearest.
/// The row slides the other way, so with the stock slide of 2 it is a third as far for the hand.
pub const MIC_STEP: f64 = 0.8;

/// What [`MIC_STEP`] is held to.
pub const MIC_STEPS: [f64; 2] = [0.55, 1.45];

/// While the arc is arranged, two presses of its own button within this long of each other
/// (seconds) make the tool the hand is on the one the arc opens on (its home). A press let go
/// within this long moves nothing: what it picked up goes back where it was.
pub const HOME_DOUBLE_SECONDS: f64 = 0.35;

/// The arc's tunable numbers. Out-of-range numbers are held to the limits each one names, and a
/// number that is not one counts as the default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// How far along the controller's pointing the row's middle opens (metres; 0 to 0.5): on its
    /// ray, so the item it opens on is where it points.
    pub row_forward: f64,
    /// How far above that point the row opens (metres; −0.3 to 0.3).
    pub row_up: f64,
    /// How far the row's facing is turned about the vertical from straight across the
    /// controller's pointing (degrees; −90 to 90), about its middle on the ray. Positive turns its
    /// forward to the left, counter-clockwise seen from above.
    pub angle_degrees: f64,
    /// How curved the row is (0 to 10): the arc's radius is 0.5 / curve metres, its middle toward
    /// the person; 0.001 or less is a straight row.
    pub curve: f64,
    /// How many times the hand's sideways move the row slides the other way (0 to 10).
    pub slide: f64,
    /// How many times the hand's lift past [`Settings::raise_to_open`] a column slides toward the
    /// hand (0 to 10).
    pub column_slide: f64,
    /// How far the hand rises, or points up, before a column opens (metres; 0.002 to 0.1).
    pub raise_to_open: f64,
    /// How far the row follows the hand in and out at most (metres; 0 to 0.3).
    pub follow: f64,
    /// What share of the controller's turn left or right the row turns with (0 to 1).
    pub turn_follow: f64,
    /// How strongly tilting the controller points along a column (0 to 5): 1 is a true pointer,
    /// where the controller points; more reaches further with less tilt. The tangent of the tilt
    /// since the arc opened is multiplied by it.
    pub tilt_gain: f64,
    /// How strongly turning the controller left or right points along the row (0 to 5), as
    /// [`Settings::tilt_gain`] does up and down.
    pub yaw_gain: f64,
    /// A tilt or a turn smaller than this from where the controller pointed at opening is a
    /// wrist's wobble and counts for nothing (degrees; 0 to 10); 0 is a true pointer.
    pub wobble_degrees: f64,
    /// How strong the tick is as the hovered entry changes (0 to 1); a stronger tick is longer
    /// too, and 0 is none.
    pub tick: f32,
}

impl Default for Settings {
    /// The arc as a true pointer: its middle 11 cm along the controller's ray, a gentle curve, a
    /// quick slide, the pointer where the controller points.
    fn default() -> Self {
        Settings {
            row_forward: 0.11,
            row_up: 0.0,
            angle_degrees: 0.0,
            curve: 0.8,
            slide: 2.0,
            column_slide: 2.0,
            raise_to_open: 0.028,
            follow: 0.06,
            turn_follow: 0.3,
            tilt_gain: 1.0,
            yaw_gain: 1.0,
            wobble_degrees: 0.0,
            tick: 0.6,
        }
    }
}

/// The settings as used: each held to its range, and the default for one that is not a number.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tuned {
    forward: f64,
    up: f64,
    /// Radians.
    angle: f64,
    /// The arc's radius (metres), or `None` for a straight row.
    radius: Option<f64>,
    slide: f64,
    column_slide: f64,
    raise: f64,
    follow: f64,
    turn: f64,
    tilt: f64,
    yaw: f64,
    /// Radians.
    wobble: f64,
    tick: f32,
}

/// `value` held to `low..=high`, or `default` when it is not a number.
fn held(value: f64, default: f64, low: f64, high: f64) -> f64 {
    if value.is_finite() { value.clamp(low, high) } else { default }
}

impl Settings {
    /// The numbers the arc works with.
    fn tuned(&self) -> Tuned {
        let d = Settings::default();
        let curve = held(self.curve, d.curve, 0.0, 10.0);
        Tuned {
            forward: held(self.row_forward, d.row_forward, 0.0, 0.5),
            up: held(self.row_up, d.row_up, -0.3, 0.3),
            angle: held(self.angle_degrees, d.angle_degrees, -90.0, 90.0).to_radians(),
            radius: (curve > STRAIGHT).then(|| 0.5 / curve),
            slide: held(self.slide, d.slide, 0.0, 10.0),
            column_slide: held(self.column_slide, d.column_slide, 0.0, 10.0),
            raise: held(self.raise_to_open, d.raise_to_open, 0.002, 0.1),
            follow: held(self.follow, d.follow, 0.0, 0.3),
            turn: held(self.turn_follow, d.turn_follow, 0.0, 1.0),
            tilt: held(self.tilt_gain, d.tilt_gain, 0.0, 5.0),
            yaw: held(self.yaw_gain, d.yaw_gain, 0.0, 5.0),
            wobble: held(self.wobble_degrees, d.wobble_degrees, 0.0, 10.0).to_radians(),
            tick: if self.tick.is_finite() { self.tick.clamp(0.0, 1.0) } else { d.tick },
        }
    }
}

/// One item of the row: an id the host names and draws (a command's id), and the ids of the
/// entries in its two columns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// What the item is, for the host; the arc only hands it back by its index.
    pub id: String,
    /// The entries above it, nearest the row first; at most [`MAX_COLUMN`] are shown.
    pub up: Vec<String>,
    /// The entries below it, nearest the row first; at most [`MAX_COLUMN`] are shown.
    pub down: Vec<String>,
}

/// What a card or a pick is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The row's item at this index (0 the leftmost).
    Item(usize),
    /// Entry `index` (0 nearest the row) of the up column (`up`) or the down column of the row's
    /// item at `item`.
    Column { item: usize, up: bool, index: usize },
    /// While the arc is arranged: the "+" at the right end of the row (`right`) or at its left.
    Add { right: bool },
    /// While the arc is arranged: the small "+" at the far end of the up column (`up`) or the
    /// down column of the row's item at `item`.
    ColumnAdd { item: usize, up: bool },
    /// While the arc is arranged: Reset, past the right end of the row, which puts the tab's own
    /// layout back.
    Reset,
    /// The microphone the arc opened on ([`ToolArc::open_on_mic`]): a place of the row, no tool.
    Mic,
}

/// Where a "+" adds the tool taken from its palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddTo {
    /// At the right end of the row (`right`) or its left.
    End { right: bool },
    /// At the far end of the up column (`up`) or the down column of the row's item at `item`.
    Column { item: usize, up: bool },
}

/// Where a card stands among the arc's places, for a host that keeps one picture a place: the
/// row's places from the left (the "+" at its left end first while it is arranged), and the
/// places of a column above or below it (0 nearest the row). The columns of different items take
/// the same places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Row(usize),
    Column { up: bool, index: usize },
}

/// How a card is marked while the arc is arranged (none otherwise).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    /// A tool of the layout, which can be picked up, moved and taken out: outlined.
    pub outlined: bool,
    /// The tool the hand carries: outlined darker and wider.
    pub carried: bool,
    /// The tool the arc opens on.
    pub home: bool,
    /// A "+" with nothing left to add (its row or column full, or every tool there already).
    pub spent: bool,
}

/// One card to draw this frame, in the room (metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    /// What it shows.
    pub entry: Entry,
    /// Its place among the arc's places.
    pub place: Place,
    /// Where its middle is.
    pub at: [f64; 3],
    /// Its right (along the row, toward the higher indices), its up (the room's) and its out
    /// (toward the person, the card's normal: the side its picture is on), all of length 1.
    pub axes: [[f64; 3]; 3],
    /// How big it is drawn, in [`CARD_SIZE`]s: 1 for a row card at rest, up to 1.2 hovered, less
    /// while popping in or shrinking away; a column card at rest is
    /// [`COLUMN_CARD_SIZE`] / [`CARD_SIZE`].
    pub scale: f64,
    /// How far it has grown as the hovered one, 0 to 1. A row item stays grown while its column
    /// is open, so the entry to mark (a border, the name) is [`ToolArc::hovered`].
    pub hover: f64,
    /// How far it is turned about its up (radians), for hosts with solid icons; flat cards may
    /// leave it out. A hovered row card swings gently either way (10°), the others stand
    /// still; column cards stand at a fixed three-quarter turn.
    pub spin: f64,
    /// How it is marked while the arc is arranged.
    pub marks: Marks,
}

/// How the open arc picks this frame ([`ToolArc::workings`]), for a host to show while the arc is
/// tuned: the pointer, the numbers it comes from, and the row's pick boxes. In the room (metres)
/// unless it says otherwise.
#[derive(Clone, Debug, PartialEq)]
pub struct Workings {
    /// Where the pointer starts (the hand).
    pub hand: [f64; 3],
    /// Where the controller points, and where the pointer heads (with the gains and the wobble;
    /// the same with the stock settings), both of length 1.
    pub aim: [f64; 3],
    pub way: [f64; 3],
    /// The controller's turn since the arc opened (from where the row has turned to; left
    /// positive) and its tilt (up positive), each as measured and past the wobble (degrees).
    pub turn: [f64; 2],
    pub tilt: [f64; 2],
    /// How far the pointer goes, level, to the row.
    pub distance: f64,
    /// Where it crosses the row (metres along it from its middle, to the right, before the
    /// slide), how high it passes there from where the controller's ray passed the row's middle
    /// as the arc opened (the rise), and how far the row has slid (to the right).
    pub crossing: f64,
    pub rise: f64,
    pub shift: f64,
    /// The row's place the hand is on, and where along the open column it points (in entries,
    /// 0 level with the first), if one is open.
    pub hovered: usize,
    pub level: Option<f64>,
    /// The row's middle, its forward (away from the person) and its right, level.
    pub middle: [f64; 3],
    pub forward: [f64; 3],
    pub right: [f64; 3],
    /// Each place's pick box along the row, as its card is drawn.
    pub boxes: Vec<PickBox>,
    /// Where on the row the hovered place's hold ends either way (left, then right): past it,
    /// between cards, the nearer card is taken.
    pub band: [Option<[f64; 3]>; 2],
    /// [`ToolArc::pointer`].
    pub pointer: Option<[f64; 3]>,
}

/// One card's pick box ([`Workings`]): a square `half` either way of `at` along its right and
/// up (`axes`: right, up, out), and as deep toward the person; the pointer crossing the row within
/// its width is on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickBox {
    pub at: [f64; 3],
    pub axes: [[f64; 3]; 3],
    pub half: f64,
    pub hovered: bool,
}

/// The layout an arranging leaves ([`ToolArc::unpin`]): the row's items, the one the arc opens
/// on, and whether anything was changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub items: Vec<Item>,
    pub focus: usize,
    pub changed: bool,
    /// The home was chosen while arranging (a double press of the arc's button): kept even with
    /// the tab's own row.
    pub homed: bool,
}

/// How one place of the row is moving: a tool's or, while the arc is arranged, a "+"'s or
/// Reset's.
#[derive(Clone, Debug, PartialEq)]
struct Motion {
    /// Where along the row it is shown, in places: its own place, eased there as the places around
    /// it change (and following the hand while it is carried).
    shown: f64,
    /// How far it has popped in, 0 to 1.
    appear: f64,
    /// When it came (seconds after the arc opened): 0 for what the arc opened with, later for a
    /// tool added or a "+" shown as the arc is arranged, which pops in then.
    born: f64,
    hover: f64,
    /// How far it has moved with its open column (metres, up).
    drop: f64,
    spin: f64,
    up: ColumnMotion,
    down: ColumnMotion,
}

/// How one column is moving.
#[derive(Clone, Debug, PartialEq)]
struct ColumnMotion {
    /// How far it has opened, 0 to 1.
    appear: f64,
    /// How far it is drawn slid toward the hand (metres, up). While it is the open one this is
    /// the row's column slide (plus [`ColumnMotion::behind`]); once it closes it eases back to 0
    /// at the rate its item eases back to the row, so the two go back together.
    shift: f64,
    /// While it is the open one, how far its slide still trails the row's (metres), easing to 0.
    /// Only a column taken up again while it still shows starts behind.
    behind: f64,
    /// Whether it was the open one last frame.
    active: bool,
    /// Each card's hover...
    hover: Vec<f64>,
    /// ...where it is shown along the column, in places (its own, eased there as a carried entry
    /// opens a gap or closes one)...
    place: Vec<f64>,
    /// ...and how far it has grown in, 0 to 1: a card that comes while its column shows (a tool
    /// added, the palette past a "+") grows from nothing.
    grow: Vec<f64>,
}

impl ColumnMotion {
    /// A closed column of `len` cards.
    fn new(len: usize) -> ColumnMotion {
        let len = len.min(COLUMN_PLACES);
        ColumnMotion {
            appear: 0.0,
            shift: 0.0,
            behind: 0.0,
            active: false,
            hover: vec![0.0; len],
            place: (0..len).map(|j| j as f64).collect(),
            grow: vec![1.0; len],
        }
    }

    /// Room for `len` cards: the ones past it gone, new ones at their own place, grown at once
    /// while the column is shut (its opening grows them) and from nothing while it shows.
    fn fit(&mut self, len: usize) {
        let len = len.min(COLUMN_PLACES);
        let grown = if self.appear > 0.0 { 0.0 } else { 1.0 };
        while self.hover.len() < len {
            self.place.push(self.hover.len() as f64);
            self.hover.push(0.0);
            self.grow.push(grown);
        }
        self.hover.truncate(len);
        self.place.truncate(len);
        self.grow.truncate(len);
    }

    /// Card `j` taken out (its hover, place and growth), the ones past it moving up a place.
    fn take(&mut self, j: usize) -> Option<[f64; 3]> {
        (j < self.hover.len() && j < self.place.len() && j < self.grow.len())
            .then(|| [self.hover.remove(j), self.place.remove(j), self.grow.remove(j)])
    }

    /// `card` (its hover, place and growth) put in at `j`, or at the end when `j` is past it.
    fn put(&mut self, j: usize, [hover, place, grow]: [f64; 3]) {
        let len = self.hover.len().min(self.place.len()).min(self.grow.len());
        let j = j.min(len);
        self.hover.insert(j, hover);
        self.place.insert(j, place);
        self.grow.insert(j, grow);
    }
}

impl Motion {
    /// The row's item `item` at place `index`, not yet shown.
    fn new(index: usize, item: &Item) -> Motion {
        Motion {
            shown: index as f64,
            appear: 0.0,
            born: 0.0,
            hover: 0.0,
            drop: 0.0,
            spin: 0.0,
            up: ColumnMotion::new(shown_len(item, true)),
            down: ColumnMotion::new(shown_len(item, false)),
        }
    }

    /// A place shown at `shown` with nothing in its columns yet, popping in from `born`.
    fn born(shown: f64, born: f64) -> Motion {
        Motion { shown, born, ..Motion::new(0, &Item::default()) }
    }

    fn column(&self, up: bool) -> &ColumnMotion {
        if up { &self.up } else { &self.down }
    }

    fn column_mut(&mut self, up: bool) -> &mut ColumnMotion {
        if up { &mut self.up } else { &mut self.down }
    }
}

/// How many of `item`'s entries its up (`up`) or down column shows.
fn shown_len(item: &Item, up: bool) -> usize {
    (if up { item.up.len() } else { item.down.len() }).min(MAX_COLUMN)
}

/// What stands at a place of the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    /// The row's item at this index.
    Tool(usize),
    /// While arranged: the "+" at the right end (`true`) or the left.
    Add(bool),
    /// While arranged: Reset.
    Reset,
    /// The microphone the arc opened on.
    Mic,
}

/// What stands at a place of a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cell {
    /// The item's column's entry at this index.
    Tool(usize),
    /// While arranged: the column's "+".
    Add,
}

/// The entry a place of the row is.
fn slot_entry(slot: Slot) -> Entry {
    match slot {
        Slot::Tool(i) => Entry::Item(i),
        Slot::Add(right) => Entry::Add { right },
        Slot::Reset => Entry::Reset,
        Slot::Mic => Entry::Mic,
    }
}

/// The entry `cell` of the up column (`up`) or the down column of the row's `slot` is, or `None`
/// for a cell that column cannot have.
fn cell_entry(slot: Slot, up: bool, cell: Cell) -> Option<Entry> {
    Some(match (slot, cell) {
        (Slot::Tool(item), Cell::Tool(index)) => Entry::Column { item, up, index },
        (Slot::Tool(item), Cell::Add) => Entry::ColumnAdd { item, up },
        _ => return None,
    })
}

/// Where card `j` of a list goes while one of the list's cards (or a card to come into it) is
/// carried: in the list it was taken from (`from_here`, from `from`) the ones past it close up, and
/// in the list it would drop into (`to_here`, at `to`) the ones from there on open a gap.
fn gap(j: usize, from_here: bool, from: usize, to_here: bool, to: usize) -> f64 {
    let mut place = j;
    if from_here && j > from {
        place -= 1;
    }
    if to_here && place >= to {
        place += 1;
    }
    place as f64
}

/// `index` once the entry at `from` was moved to `to`.
fn moved_index(index: usize, from: usize, to: usize) -> usize {
    if index == from { to } else { gap(index, true, from, true, to) as usize }
}

/// The indices of `tools` that `taken` does not say are there already, each tool once.
fn offers(tools: &[String], taken: impl Fn(&str) -> bool) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for (k, id) in tools.iter().enumerate() {
        if !taken(id) && !out.iter().any(|o| tools.get(*o) == Some(id)) {
            out.push(k);
        }
    }
    out
}

/// A tool picked up to move while the arc is arranged.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Carried {
    /// The row's tool at `from`, to drop at `to` (its index in the row once it is moved).
    Row { from: usize, to: usize },
    /// Entry `from` of the up column (`from_up`) or the down column of the row's item at `item`,
    /// to drop at `to` of its up column (`up`) or its down one; `level` is where along that column
    /// the hand points (in places, −1 at the row), where its card is drawn.
    Column { item: usize, from_up: bool, from: usize, up: bool, to: usize, level: f64 },
}

/// The arc pinned open to be arranged.
#[derive(Clone, Debug, PartialEq)]
struct Editor {
    /// Every tool the tab offers, in the ribbon's order: what the "+"s offer, less what is there.
    tools: Vec<String>,
    /// The tab's own layout and the item it opens on, for Reset.
    stock: Vec<Item>,
    stock_focus: usize,
    /// The motion of the "+" at the left end of the row, the one at its right end, and Reset's.
    extras: [Motion; 3],
    carried: Option<Carried>,
    /// The trigger counts as held ([`TRIGGER_ON`] and [`TRIGGER_OFF`] apart).
    trigger: bool,
    /// The trigger or the arc's button was held last frame, and the button that takes out. Both
    /// start held, so the button that held the arc open as it was pinned presses nothing.
    grab_was: bool,
    remove_was: bool,
    /// Something was changed.
    changed: bool,
    /// The "+" whose tool picker is open (`ToolArc::picking`), and whether the host is still to
    /// be told it was asked for ([`ToolArc::take_ask`]).
    picking: Option<AddTo>,
    asked: bool,
    /// The arc's own button as last read, when it last went down (seconds since opening), and
    /// when the last quick press of it (let go within [`HOME_DOUBLE_SECONDS`]) went down.
    button_was: bool,
    button_at: f64,
    tapped: Option<f64>,
    /// The home was chosen by a double press: the item, for the host to say once
    /// ([`ToolArc::homed`]), and that it was at all ([`Layout::homed`]).
    homed: Option<usize>,
    home_set: bool,
}

/// The microphone the arc opened on ([`ToolArc::open_on_mic`]).
#[derive(Clone, Debug, PartialEq)]
struct Mic {
    /// Its place in the row, the tools from there on one further along.
    place: usize,
    motion: Motion,
    /// The row has come up round it; until then only it shows.
    up: bool,
}

/// Where the row is and what the hand has picked on it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    /// The hand where the arc opened.
    open_hand: [f64; 3],
    /// The level pointing as it opened, before the menu angle: the turn nudge counts from it.
    open_level: [f64; 3],
    /// How far up the controller pointed as it opened (radians).
    open_pitch: f64,
    /// The row's forward as it opened, and its middle from the hand then.
    base_forward: [f64; 3],
    base_offset: [f64; 3],
    /// How far the row still has to climb (metres, the room's up) to where the hand pointed as it
    /// came up round its microphone, eased into `base_offset`.
    climb: f64,
    /// The row's forward, right and middle now: as it opened, turned about the opening hand by
    /// `yaw`.
    forward: [f64; 3],
    right: [f64; 3],
    origin: [f64; 3],
    /// The place the row is laid out about (the focus as it opened), in places: it moves on with
    /// the places when the arc is arranged, so the place under the hand stays.
    centre: f64,
    /// How far the row has slid along itself (metres, to the right).
    shift: f64,
    /// How far the row has followed the hand in and out (metres, forward).
    depth: f64,
    /// How far the row has turned with the controller (radians, to the left).
    yaw: f64,
    /// The place of the row in front of the hand.
    hovered: usize,
    /// How high the controller's ray passed the row's middle as it opened (metres, the room's):
    /// the rise counts from it.
    ray_height: f64,
    /// Where the hand points this frame: along the row (metres from its middle before the slide,
    /// [`crossing`]) and up (the rise, metres).
    crossing: f64,
    rise: f64,
    /// This frame's pointing, for [`ToolArc::pointer`] and [`ToolArc::workings`]: where the
    /// pointer starts (the hand), the controller's true pointing and the pointer's (with the
    /// gains and the wobble), both of length 1; the turn and the tilt since opening as measured
    /// and past the wobble (radians, left and up positive); how far the pointer goes, level, to
    /// the row (metres); where along the open column it points (in entries), if one is open.
    hand: [f64; 3],
    aim: [f64; 3],
    way: [f64; 3],
    turn: [f64; 2],
    tilt: [f64; 2],
    distance: f64,
    level: Option<f64>,
    /// The pointer's end as drawn ([`ToolArc::pointer`]), the entry whose card it is on, and,
    /// while it eases from that card to the next, where it eases from.
    end: Option<[f64; 3]>,
    end_on: Option<Entry>,
    blend: Option<Blend>,
    /// The column the hand has raised or lowered to (`Some(true)` up), whether or not the hovered
    /// place has entries there.
    side: Option<bool>,
    /// How far the open column has slid toward the hand (metres, up).
    column_shift: f64,
    /// How far the hand has pointed past an end of the row toward closing the arc (0 to 1:
    /// [`ToolArc::leaving`]), and whether it has been within [`LEAVE_FROM`] of the row's ends, on
    /// the row or an end's column, since it last could not close it: only then does going past an
    /// end count.
    leaving: f64,
    leave_armed: bool,
    /// The open column's place of the row, side and picked card; `None` while no column with
    /// cards is open.
    pick: Option<(usize, bool, usize)>,
    /// The hand's smoothed speed (metres a second).
    velocity: [f64; 3],
    /// Where the hand was last frame, or `None` when that frame did not see it or did not know
    /// how long it was, so the next frame measures no speed from it.
    last_hand: Option<[f64; 3]>,
    /// How long it has been open (seconds).
    open_time: f64,
}

impl Row {
    /// A row nobody has opened yet.
    const START: Row = Row {
        open_hand: [0.0; 3],
        open_level: WORLD_FORWARD,
        open_pitch: 0.0,
        base_forward: WORLD_FORWARD,
        base_offset: [0.0; 3],
        climb: 0.0,
        forward: WORLD_FORWARD,
        right: [1.0, 0.0, 0.0],
        origin: [0.0; 3],
        centre: 0.0,
        shift: 0.0,
        depth: 0.0,
        yaw: 0.0,
        hovered: 0,
        ray_height: 0.0,
        crossing: 0.0,
        rise: 0.0,
        hand: [0.0; 3],
        aim: WORLD_FORWARD,
        way: WORLD_FORWARD,
        turn: [0.0; 2],
        tilt: [0.0; 2],
        distance: 0.0,
        level: None,
        end: None,
        end_on: None,
        blend: None,
        side: None,
        column_shift: 0.0,
        leaving: 0.0,
        leave_armed: false,
        pick: None,
        velocity: [0.0; 3],
        last_hand: None,
        open_time: 0.0,
    };
}

/// The pointer's end easing from the card it was on to the one picked now ([`END_EASE`]): that
/// card (`from`, while it is drawn) and where on its front it was (in halves of its size along its
/// right and up), or the point it was at (`at`: when the card is gone, or the end was already
/// easing), and how long it has eased (seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Blend {
    from: Option<Entry>,
    on: [f64; 2],
    at: [f64; 3],
    time: f64,
}

/// The chosen card's flight as the arc closes: from where it was (standing on `axes`, as big and
/// as turned as it was) to where the host asked.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flight {
    from: [f64; 3],
    axes: [[f64; 3]; 3],
    scale: f64,
    spin: f64,
    to: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Closed,
    Open,
    /// Let go: `time` seconds into the closing.
    Closing {
        chosen: Option<Entry>,
        flight: Option<Flight>,
        time: f64,
    },
}

/// The tool arc: its items, its settings, and where it is in opening, use and closing.
#[derive(Clone, Debug)]
pub struct ToolArc {
    items: Vec<Item>,
    focus: usize,
    settings: Settings,
    /// One for each item.
    motion: Vec<Motion>,
    phase: Phase,
    row: Row,
    /// The bob's clock (seconds, wrapped at the bob's period).
    clock: f64,
    /// While the arc is pinned open to be arranged.
    edit: Option<Editor>,
    /// The microphone it opened on; `None` while it opened without one, and while it is arranged.
    mic: Option<Mic>,
}

impl ToolArc {
    /// A closed arc of `items` that opens on the one at `focus` (the last one when `focus` is past
    /// the end).
    pub fn new(items: Vec<Item>, focus: usize, settings: Settings) -> ToolArc {
        let mut arc = ToolArc {
            items: Vec::new(),
            focus: 0,
            settings,
            motion: Vec::new(),
            phase: Phase::Closed,
            row: Row::START,
            clock: 0.0,
            edit: None,
            mic: None,
        };
        arc.set_items(items, focus);
        arc
    }

    /// The items, left to right.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The item the arc opens on.
    pub fn focus(&self) -> usize {
        self.focus
    }

    /// A new layout: `items` opening on the one at `focus` (the last one when `focus` is past the
    /// end). An open arc closes at once, as the cards it showed are gone; one being arranged is
    /// left as it is, its arranging dropped.
    pub fn set_items(&mut self, items: Vec<Item>, focus: usize) {
        self.focus = focus.min(items.len().saturating_sub(1));
        self.motion = items.iter().enumerate().map(|(i, item)| Motion::new(i, item)).collect();
        self.items = items;
        self.phase = Phase::Closed;
        self.edit = None;
        self.mic = None;
    }

    /// The settings in use.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The settings, to change; they count from the next frame (the row's distance and angle from
    /// the next opening).
    pub fn settings_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }

    /// The button pressed: opens on the focus item, straight in front of the hand (`grip`'s
    /// position: the app gives the aim's, where the controller is reached from:
    /// `controller_fit`), the row running across where the
    /// controller points (the aim's −Z) turned by
    /// [`Settings::angle_degrees`]. `head_forward` says which way is forward when the controller
    /// points straight up or down; without it, the room's −Z. Returns the opening pulse, or
    /// `None`, leaving the arc as it was, when there is nothing to open: no items, or poses that
    /// are not tracked or not numbers.
    pub fn open(&mut self, grip: &Pose, aim: &Pose, head_forward: Option<[f64; 3]>) -> Option<Pulse> {
        self.open_about(grip, aim, head_forward, None)
    }

    /// As [`ToolArc::open`], but on a microphone alone, where the focus item would stand: the row
    /// comes up round it once the hand points [`MIC_STEP`] left or right of it, the hand on the
    /// item beside it on that side, and the arc goes on from there as ever, the microphone a place
    /// of the row that is no tool. Up or down off it does nothing, and let go on it takes nothing.
    ///
    /// The focus item stands to its left, a step away whatever the row holds, and what follows it
    /// there to the right (the tool most often wanted next: Extrude after New Sketch). Only
    /// where the focus is the last of several it stands to the right, so there is a tool on
    /// either side.
    pub fn open_on_mic(&mut self, grip: &Pose, aim: &Pose, head_forward: Option<[f64; 3]>) -> Option<Pulse> {
        let last = self.items.len() > 1 && self.focus + 1 == self.items.len();
        let place = self.focus + usize::from(!last);
        self.open_about(grip, aim, head_forward, Some(place))
    }

    /// [`ToolArc::open`], or, with the place `mic` of the row for its microphone,
    /// [`ToolArc::open_on_mic`].
    fn open_about(&mut self, grip: &Pose, aim: &Pose, head_forward: Option<[f64; 3]>, mic: Option<usize>) -> Option<Pulse> {
        let hand = grip.position;
        let direction = pointing(aim)?;
        if self.items.is_empty() || !in_room(hand) {
            return None;
        }
        let tuned = self.settings.tuned();
        let level_forward = level(direction).or_else(|| head_forward.and_then(level)).unwrap_or(WORLD_FORWARD);
        let forward = about_up(level_forward, tuned.angle);
        let right = unit(cross(forward, UP))?;
        // The row's middle on the controller's ray, so the focus is where it points; the menu
        // angle turns only the row's facing about it.
        let on_ray = add(hand, scale(direction, tuned.forward));
        let origin = add(on_ray, scale(UP, tuned.up));
        let middle = mic.unwrap_or(self.focus);
        self.row = Row {
            open_hand: hand,
            open_level: level_forward,
            open_pitch: pitch(direction),
            base_forward: forward,
            base_offset: sub(origin, hand),
            forward,
            right,
            origin,
            centre: middle as f64,
            hovered: middle,
            hand,
            aim: direction,
            way: direction,
            last_hand: Some(hand),
            ..Row::START
        };
        // How high the pointer passes the row as it opens: the rise counts from there (the ray's
        // height at the row's middle, but for a controller pointing nearly straight up or down,
        // whose pointer is held off the vertical and taken as at least a little in front).
        let steepest = STEEPEST_DEGREES.to_radians();
        let (_, distance) = crossing(&self.row, hand, tuned.angle.max(-steepest).min(steepest).tan(), tuned.radius);
        self.row.distance = distance;
        self.row.ray_height = hand[1] + distance * pitch(direction).max(-steepest).min(steepest).tan();
        self.edit = None;
        self.mic = mic.map(|place| Mic { place, motion: Motion::born(place as f64, 0.0), up: false });
        // With the microphone alone the tools are not there yet: they pop in as the row comes up
        // ([`ToolArc::come_up`]).
        let born = if mic.is_some() { LONGEST_OPEN } else { 0.0 };
        self.motion = self.items.iter().enumerate().map(|(i, item)| Motion { born, ..Motion::new(self.tool_place(i), item) }).collect();
        self.phase = Phase::Open;
        self.clock = 0.0;
        OPEN_PULSE.bounded()
    }

    /// Every frame while [`ToolArc::visible`]: `dt` seconds since the last frame, and the
    /// controller's poses: the hand's (`grip`, as [`ToolArc::open`] has it) and the aim. While
    /// open, the hand slides the row, picks the hovered
    /// entry and opens columns (and carries what it picked up while the arc is arranged); open or
    /// closing, the cards animate. Returns the tick pulse when the hovered entry changed (or the
    /// place a carried tool would drop at).
    ///
    /// A frame whose poses are not tracked, are not numbers, or put the hand out of an arm's
    /// reach of where the arc opened leaves the row and the pick as they were. A `dt` that is not
    /// a positive number moves nothing, and one longer than [`LONGEST_STEP`] counts as that.
    pub fn update(&mut self, dt: f64, grip: &Pose, aim: &Pose) -> Option<Pulse> {
        if !self.visible() {
            return None;
        }
        let dt = if dt.is_finite() && dt > 0.0 { dt.min(LONGEST_STEP) } else { 0.0 };
        let tuned = self.settings.tuned();
        let before = self.aimed();
        let was_open = self.is_open();
        if self.is_open() {
            self.row.open_time = (self.row.open_time + dt).min(LONGEST_OPEN);
            let hand = grip.position;
            let reached = in_room(hand) && length(sub(hand, self.row.open_hand)) <= REACH;
            if let (Some(direction), true) = (pointing(aim), reached) {
                self.steer(dt, hand, direction, &tuned);
                self.leave(&tuned);
            } else {
                // The next frame that sees the hand measures no speed from before the gap.
                self.row.last_hand = None;
            }
        } else if let Phase::Closing { time, .. } = &mut self.phase {
            *time += dt;
        }
        self.animate(dt);
        self.clock = (self.clock + dt).rem_euclid(TAU / BOB_SPEED);
        if self.is_open() {
            self.ease_end(dt);
        }
        if let Phase::Closing { time, .. } = self.phase
            && time >= CLOSE_TIME
        {
            self.phase = Phase::Closed;
        }
        // Pointed past an end of the row and a little more: closed, with nothing taken, felt as
        // the Browser menu's close is.
        if was_open && !self.is_open() {
            return Some(Pulse::TICK);
        }
        if self.is_open() && self.aimed() != before { tick(tuned.tick) } else { None }
    }

    /// How far the hand has pointed past the row's first or last card toward closing the arc
    /// (0 to 1): 0 up to [`LEAVE_FROM`] past it, 1 at [`LEAVE_AT`], where the arc closes with
    /// nothing taken; between them the arc shrinks, to [`LEAVE_SMALL`], and letting go takes
    /// nothing either.
    pub fn leaving(&self) -> f64 {
        self.row.leaving
    }

    /// This frame's [`ToolArc::leaving`], after the hand was followed, and the close once it is
    /// all the way. The overshoot is measured along the pointer's own travel: the row slides the
    /// other way, so a card comes under the pointer every [`SPACING`] / (1 + slide) of that
    /// travel, and the first and last cards are under it at fixed crossings; how far the
    /// crossing is past those is the overshoot, whatever the row's easing is doing. It counts
    /// along the row, and with the hand raised or lowered toward the column of the row's first
    /// card (past that end only) or of its last (past that end only): the crossing is level, so
    /// reaching up or down a column moves it not. Not up or down any other column (and from
    /// there only once it has come back within [`LEAVE_FROM`] of the row's ends), and not while
    /// the arc is arranged, whose "+"s stand at its ends.
    fn leave(&mut self, tuned: &Tuned) {
        let Some(last) = self.places().checked_sub(1) else { return };
        // The microphone alone has no ends to go past.
        let alone = self.mic_alone();
        let r = &mut self.row;
        let raised = r.side.is_some() || r.pick.is_some();
        let end = [r.hovered == 0, r.hovered == last];
        if alone || self.edit.is_some() || (raised && !end[0] && !end[1]) || !r.crossing.is_finite() {
            (r.leaving, r.leave_armed) = (0.0, false);
            return;
        }
        let reach = SPACING / (1.0 + tuned.slide);
        let (first, last) = (-r.centre * reach, (last as f64 - r.centre) * reach);
        // Up or down an end's column, only past that end counts.
        let over = match (raised, end) {
            (true, [true, false]) => first - r.crossing,
            (true, [false, true]) => r.crossing - last,
            _ => (first - r.crossing).max(r.crossing - last),
        };
        let (from, at) = (crate::tune!(LEAVE_FROM), crate::tune!(LEAVE_AT));
        r.leave_armed |= over < from;
        let gone = if at > from {
            (over - from) / (at - from)
        } else if over >= from {
            1.0
        } else {
            0.0
        };
        r.leaving = if r.leave_armed && gone.is_finite() { gone.clamp(0.0, 1.0) } else { 0.0 };
        if r.leaving >= 1.0 {
            self.phase = Phase::Closing { chosen: None, flight: None, time: 0.0 };
        }
    }

    /// The button let go: takes the hovered entry (`None` when the arc was not open, or while the
    /// hand points far enough past an end of the row that the arc is shrinking away:
    /// [`ToolArc::leaving`]) and starts closing, the chosen card flying to `fly_to` (the drawing
    /// cursor, in the room; it shrinks where it is when `fly_to` is not a place). Returns the pick
    /// with its pulse. Let go on its microphone it takes nothing, and gives no pulse. An arc being
    /// arranged is not let go so: [`ToolArc::unpin`] ends it.
    pub fn close(&mut self, fly_to: [f64; 3]) -> (Option<Entry>, Option<Pulse>) {
        if !self.is_open() || self.edit.is_some() {
            return (None, None);
        }
        let chosen = self.hovered().filter(|entry| self.row.leaving <= 0.0 && *entry != Entry::Mic);
        let from = chosen.and_then(|entry| self.all_cards().into_iter().find(|c| c.entry == entry)).filter(card_finite);
        let flight = from.map(|c| Flight { from: c.at, axes: c.axes, scale: c.scale, spin: c.spin, to: if in_room(fly_to) { fly_to } else { c.at } });
        let pulse = match chosen {
            Some(Entry::Item(_)) => ITEM_PULSE.bounded(),
            Some(Entry::Column { .. }) => COLUMN_PULSE.bounded(),
            _ => None,
        };
        self.phase = Phase::Closing { chosen, flight, time: 0.0 };
        (chosen, pulse)
    }

    /// The arc closed from outside with nothing taken (another menu was shown): it closes as when
    /// let go, but no entry is chosen and no card flies. Not while it is arranged
    /// ([`ToolArc::unpin`] ends that). Whether it was open and is closing now.
    pub fn dismiss(&mut self) -> bool {
        if !self.is_open() || self.edit.is_some() {
            return false;
        }
        self.phase = Phase::Closing { chosen: None, flight: None, time: 0.0 };
        true
    }

    /// Whether the arc is open and taking the hand's moves (also while it is arranged).
    pub fn is_open(&self) -> bool {
        matches!(self.phase, Phase::Open)
    }

    /// Whether the arc is drawn: open, or still closing.
    pub fn visible(&self) -> bool {
        !matches!(self.phase, Phase::Closed)
    }

    /// Whether the arc is pinned open to be arranged ([`ToolArc::pin`]).
    pub fn is_pinned(&self) -> bool {
        self.edit.is_some()
    }

    /// Whether the arc opened on a microphone ([`ToolArc::open_on_mic`]) and still has it.
    pub fn has_mic(&self) -> bool {
        self.mic.is_some()
    }

    /// Whether the hand is on the open arc's microphone, where the host listens.
    pub fn on_mic(&self) -> bool {
        self.hovered() == Some(Entry::Mic)
    }

    /// Whether the microphone shows alone, the row not yet come up round it.
    pub fn mic_alone(&self) -> bool {
        self.mic.as_ref().is_some_and(|m| !m.up)
    }

    /// The entry the arc opened on: its microphone, or its focus item.
    pub fn opened_on(&self) -> Entry {
        if self.has_mic() { Entry::Mic } else { Entry::Item(self.focus) }
    }

    /// Where the row's place under the hand stands on the row's own line (its item's middle at
    /// rest, without the hover's rise or an open column's slide), and its right, up and out: for a
    /// sign the host stands beside the item, column or no. `None` unless open.
    pub fn stand(&self) -> Option<([f64; 3], [[f64; 3]; 3])> {
        if !self.is_open() {
            return None;
        }
        let m = self.motion_of(self.slot(self.row.hovered)?)?;
        let (at, axes) = self.spot(self.along(m), self.settings.tuned().radius);
        (finite(at) && axes.iter().all(|a| finite(*a))).then_some((at, axes))
    }

    /// The entry the hand is on, the one letting go would take: for the host's name label and
    /// border. `None` unless open, and while the hand carries a tool ([`ToolArc::carried`]).
    pub fn hovered(&self) -> Option<Entry> {
        if !self.is_open() || self.carrying() {
            return None;
        }
        let slot = self.slot(self.row.hovered)?;
        match self.row.pick {
            Some((place, up, index)) => self.slot(place).and_then(|s| self.cells(s, up).get(index).and_then(|c| cell_entry(s, up, *c))),
            None => Some(slot_entry(slot)),
        }
    }

    /// While the arc is arranged, the tool the hand carries, as it stands in the layout until it
    /// is dropped.
    pub fn carried(&self) -> Option<Entry> {
        Some(match self.edit.as_ref()?.carried? {
            Carried::Row { from, .. } => Entry::Item(from),
            Carried::Column { item, from_up, from, .. } => Entry::Column { item, up: from_up, index: from },
        })
    }

    /// While the arc is arranged, every tool the tab offers, which its "+"s offer where they are
    /// not yet; empty otherwise.
    pub fn palette(&self) -> &[String] {
        self.edit.as_ref().map_or(&[], |e| e.tools.as_slice())
    }

    /// Whether arranging has changed the layout so far.
    pub fn changed(&self) -> bool {
        self.edit.as_ref().is_some_and(|e| e.changed)
    }

    /// The command `entry` shows: a row item's or an entry's of its columns. `None` for a "+",
    /// Reset, the microphone, or a place the arc does not have.
    pub fn tool_of(&self, entry: Entry) -> Option<&str> {
        match entry {
            Entry::Item(i) => self.items.get(i).map(|item| item.id.as_str()),
            Entry::Column { item, up, index } => {
                self.items.get(item).and_then(|item| if up { &item.up } else { &item.down }.get(index)).map(String::as_str)
            }
            Entry::Add { .. } | Entry::ColumnAdd { .. } | Entry::Reset | Entry::Mic => None,
        }
    }

    /// Pins the open arc to be arranged: it stays open without its button until
    /// [`ToolArc::unpin`]. `palette` is every tool the tab offers in the ribbon's order (the "+"s
    /// offer those not there yet), `stock` and `stock_focus` the tab's own layout, which Reset
    /// puts back. A "+" comes at each end of the row and Reset past its right end; the row's
    /// places move one on for the "+" at its left end and the row with them, so nothing moves
    /// under the hand. A microphone it opened on goes, the row coming up where it was not yet
    /// ([`ToolArc::drop_mic`]). Whether it was pinned (not when closed or pinned already).
    pub fn pin(&mut self, palette: Vec<String>, stock: Vec<Item>, stock_focus: usize) -> bool {
        if !self.is_open() || self.edit.is_some() {
            return false;
        }
        let mut tools = palette;
        tools.truncate(MAX_TOOLS);
        self.drop_mic();
        self.renumber(1.0);
        let (n, born) = (self.items.len(), self.row.open_time);
        let stock_focus = stock_focus.min(stock.len().saturating_sub(1));
        self.edit = Some(Editor {
            tools,
            stock,
            stock_focus,
            extras: [Motion::born(0.0, born), Motion::born((n + 1) as f64, born), Motion::born((n + 2) as f64, born)],
            carried: None,
            trigger: false,
            grab_was: true,
            remove_was: true,
            changed: false,
            picking: None,
            asked: false,
            button_was: true,
            button_at: 0.0,
            tapped: None,
            homed: None,
            home_set: false,
        });
        true
    }

    /// The microphone taken out of the row, its places counted again without it: the tools close
    /// up toward the one the hand is on, which stays under it; with the hand on the microphone the
    /// focus item comes there. A row not yet up comes up.
    fn drop_mic(&mut self) {
        let Some(mic) = self.mic.take() else { return };
        let was = self.row.hovered;
        let now = match was.cmp(&mic.place) {
            std::cmp::Ordering::Less => was,
            std::cmp::Ordering::Equal => self.focus,
            std::cmp::Ordering::Greater => was - 1,
        };
        self.renumber(now as f64 - was as f64);
        if !mic.up {
            let born = self.row.open_time;
            for m in &mut self.motion {
                m.born = born;
            }
        }
    }

    /// Arranging ends: what the hand carries is dropped where it is, and the arc closes, taking
    /// nothing. Returns the layout to keep; `None` when it was not being arranged.
    pub fn unpin(&mut self) -> Option<Layout> {
        self.edit.as_ref()?;
        self.drop_carried();
        let edit = self.edit.take()?;
        // The places counted again without the "+" at the left end, so the tools close where
        // they stand.
        self.renumber(-1.0);
        self.phase = Phase::Closing { chosen: None, flight: None, time: 0.0 };
        Some(Layout { items: self.items.clone(), focus: self.focus, changed: edit.changed, homed: edit.home_set })
    }

    /// The "+" whose tool picker was asked for since this was last asked (the hand pressed it with
    /// room left there): the host opens its picker. `None` otherwise.
    pub fn take_ask(&mut self) -> Option<AddTo> {
        let edit = self.edit.as_mut()?;
        if std::mem::take(&mut edit.asked) { edit.picking } else { None }
    }

    /// The "+" whose tool picker is open: meanwhile the arc's own gestures do nothing
    /// ([`ToolArc::edit`]).
    pub fn picking(&self) -> Option<AddTo> {
        self.edit.as_ref().and_then(|e| e.picking)
    }

    /// The tool picker closed with nothing added.
    pub fn end_picking(&mut self) {
        if let Some(edit) = self.edit.as_mut() {
            (edit.picking, edit.asked) = (None, false);
        }
    }

    /// The tool `id` picked up from the picker dropped on the "+" that adds `to` a place (the one
    /// the picker was opened from, or another with room for it), and the picker's asking ended.
    /// Whether it was added (not where that "+" does not offer it).
    pub fn add_dropped(&mut self, id: &str, to: AddTo) -> bool {
        if !self.offered(to).contains(&id) {
            return false;
        }
        self.end_picking();
        let Some(tool) = self.palette().iter().position(|t| t == id) else { return false };
        self.add(tool, to)
    }

    /// The tools the "+" that adds `to` a place offers, in the palette's order: those not in the
    /// row (for its ends, while it has room), or not in the column nor its row tool (while it has
    /// room). Empty while not arranged.
    pub fn offered(&self, to: AddTo) -> Vec<&str> {
        let Some(edit) = &self.edit else { return Vec::new() };
        let picks = match to {
            AddTo::End { .. } => self.row_offers(),
            AddTo::Column { item, up } => {
                let Some(it) = self.items.get(item) else { return Vec::new() };
                let column = if up { &it.up } else { &it.down };
                if column.len() >= MAX_COLUMN {
                    return Vec::new();
                }
                offers(&edit.tools, |id| id == it.id || column.iter().any(|c| c == id))
            }
        };
        picks.into_iter().filter_map(|k| edit.tools.get(k).map(String::as_str)).collect()
    }

    /// The row item made the home by a double press of the arc's button since this was last
    /// asked, for the host to say once.
    pub fn homed(&mut self) -> Option<usize> {
        self.edit.as_mut()?.homed.take()
    }

    /// The tool the hand is on (a row item, or its column's entry: its item) made the one the arc
    /// opens on. Whether there was one.
    fn set_home(&mut self) -> bool {
        let item = match self.hovered() {
            Some(Entry::Item(i)) => i,
            Some(Entry::Column { item, .. }) => item,
            _ => return false,
        };
        if item >= self.items.len() {
            return false;
        }
        self.focus = item;
        if let Some(edit) = self.edit.as_mut() {
            edit.changed = true;
            edit.homed = Some(item);
            edit.home_set = true;
        }
        true
    }

    /// The "+" that adds `to` a place pressed: its tool picker is asked for, where it offers
    /// anything. Whether it was.
    fn ask(&mut self, to: AddTo) -> bool {
        if self.offered(to).is_empty() {
            return false;
        }
        if let Some(edit) = self.edit.as_mut() {
            (edit.picking, edit.asked, edit.carried) = (Some(to), true, None);
        }
        true
    }

    /// Every frame while the arc is arranged, after [`ToolArc::update`]: how far the trigger is
    /// pressed (0 to 1), and whether the arc's own button and the button that takes out (B) are
    /// held. The trigger (past [`TRIGGER_ON`], let go under [`TRIGGER_OFF`]) or the arc's button
    /// pressed on a tool picks it up, and let go drops it where it is carried; pressed on a tool
    /// a "+" offers it adds that tool there, on Reset it puts the tab's own layout back. B takes
    /// out the tool the hand carries or is on (the row keeps one at least). Returns
    /// [`EDIT_PULSE`] for each of those; `None` while not arranged.
    pub fn edit(&mut self, trigger: f32, button: bool, remove: bool) -> Option<Pulse> {
        if !self.is_open() {
            return None;
        }
        let now = self.row.open_time;
        let edit = self.edit.as_mut()?;
        let trigger = if trigger.is_finite() { trigger } else { 0.0 };
        edit.trigger = if edit.trigger { trigger > TRIGGER_OFF } else { trigger > TRIGGER_ON };
        let grab = edit.trigger || button;
        let (pressed, released) = (grab && !edit.grab_was, !grab && edit.grab_was);
        let removed = remove && !edit.remove_was;
        let (button_down, button_up) = (button && !edit.button_was, !button && edit.button_was);
        edit.grab_was = grab;
        edit.remove_was = remove;
        edit.button_was = button;
        // While the tool picker is open the hand's gestures are the picker's.
        if edit.picking.is_some() {
            return None;
        }
        let window = crate::tune!(HOME_DOUBLE_SECONDS).max(0.0);
        // The button's second quick press: the tool the hand is on becomes the home.
        let double = button_down && edit.tapped.is_some_and(|at| now - at <= window);
        if button_down {
            edit.button_at = now;
        }
        if button_up && now - edit.button_at <= window {
            // A quick press and let go (the first of a double, or a tap): what it picked up goes
            // back where it was, nothing moved.
            edit.tapped = Some(edit.button_at);
            if !edit.trigger {
                edit.carried = None;
            }
        }
        if double {
            edit.tapped = None;
            edit.carried = None;
            if self.set_home() {
                return EDIT_PULSE.bounded();
            }
        }
        let mut done = false;
        if removed {
            done |= self.remove();
        }
        if released {
            done |= self.drop_carried();
        }
        if pressed {
            done |= self.press();
        }
        if done { EDIT_PULSE.bounded() } else { None }
    }

    /// The cards to draw this frame, with their animation: the row's items, the entries of the
    /// columns that are open or closing, and the chosen card's flight. A card that has shrunk to
    /// nothing is left out; none while the arc is not [`ToolArc::visible`].
    pub fn cards(&self) -> Vec<Card> {
        self.all_cards().into_iter().filter(|c| c.scale > 0.0 && card_finite(c)).collect()
    }

    /// Where the hand points on the open arc, in the room, for the host to mark (a dot, the ray
    /// bent to it): where its pointer (from the hand, the way it points: with the stock settings
    /// the controller's own ray) meets the front of the box of the card it picks (the hovered
    /// entry's, or the carried tool's), the face toward the person, its box a cube as big as the
    /// card is drawn; held to that face where the pointer passes beside it (the hovered card
    /// holding between two, past a column's end, over an item with no column). With no such
    /// card, on the row where it crosses it as high as it points. `None` unless open (closing
    /// too).
    ///
    /// As the pick changes from one card to another the end eases from the old card's front to
    /// the new one's over [`END_EASE`] (critically damped), on the line between where it was on
    /// the old card (which it follows as that card moves) and where it goes on the new one: it
    /// moves smoothly and never leaves the two cards for free space.
    pub fn pointer(&self) -> Option<[f64; 3]> {
        if !self.is_open() {
            return None;
        }
        self.row.end.or_else(|| {
            let (_, at) = self.end_target(&self.all_cards());
            finite(at).then_some(at)
        })
    }

    /// Where the pointer's end goes this frame, not eased, among `cards` (this frame's), and the
    /// entry whose card it is on: the front of the picked card's box (the hovered entry's, or
    /// the carried tool's) where the pointer meets it, held to it; with no such card, on the row
    /// where the pointer crosses it, as high as it points.
    fn end_target(&self, cards: &[Card]) -> (Option<Entry>, [f64; 3]) {
        let r = &self.row;
        let picked = self.hovered().or_else(|| self.carried());
        match picked.and_then(|entry| cards.iter().find(|c| c.entry == entry)) {
            Some(c) => (picked, front_face(c, r.hand, r.way)),
            None => {
                let tuned = self.settings.tuned();
                let (base, _) = self.spot(r.crossing, tuned.radius);
                (None, add(base, scale(UP, r.rise - tuned.up)))
            }
        }
    }

    /// The pointer's end this frame, `dt` seconds on ([`ToolArc::pointer`]): on the picked card's
    /// front, or easing there from the card it was on since the pick changed.
    fn ease_end(&mut self, dt: f64) {
        let cards = self.all_cards();
        let (on, target) = self.end_target(&cards);
        let card = |entry: Option<Entry>| entry.and_then(|e| cards.iter().find(|c| c.entry == e));
        let r = &mut self.row;
        if on != r.end_on {
            if let Some(end) = r.end {
                // From the card it was on, held there; from the point it was at while it was
                // already easing (it is between two cards then).
                let old = card(r.end_on).filter(|_| r.blend.is_none());
                r.blend = Some(Blend { from: old.map(|c| c.entry), on: old.map_or([0.0; 2], |c| on_face(c, end)), at: end, time: 0.0 });
            }
            r.end_on = on;
        }
        let drawn = match r.blend {
            Some(mut b) => {
                b.time += dt;
                let start = card(b.from).map_or(b.at, |c| face_point(c, b.on));
                if b.time >= END_EASE {
                    r.blend = None;
                    target
                } else {
                    r.blend = Some(b);
                    mix3(start, target, settled(b.time))
                }
            }
            None => target,
        };
        r.end = finite(drawn).then_some(drawn).or(r.end);
    }

    /// How strongly `card` (one of [`ToolArc::cards`]) is highlighted as the one the hand is on,
    /// 0 to 1, eased in and out as the hand moves through: a column entry as it is picked, a row
    /// item as it is hovered and fading as its column opens (the column's entry is then the one
    /// lit), anything else (a "+", Reset) as it is hovered.
    pub fn glow(&self, card: &Card) -> f64 {
        let glow = match card.entry {
            Entry::Item(i) => self.motion.get(i).map_or(0.0, |m| card.hover * (1.0 - m.up.appear.max(m.down.appear))),
            _ => card.hover,
        };
        if glow.is_finite() { glow.clamp(0.0, 1.0) } else { 0.0 }
    }

    /// How the open arc picks this frame, to draw and read while it is tuned
    /// ([`Workings`]); `None` unless open.
    pub fn workings(&self) -> Option<Workings> {
        if !self.is_open() {
            return None;
        }
        let r = &self.row;
        let tuned = self.settings.tuned();
        let middle = add(r.origin, scale(r.forward, r.depth));
        let hovered = self.slot(r.hovered).and_then(|s| self.motion_of(s)).map(|m| self.along(m));
        let edge = |by: f64| hovered.map(|s| self.spot(s + by * KEEP_BAND * SPACING, tuned.radius).0);
        let boxes = (0..self.places())
            .filter_map(|p| {
                let m = self.motion_of(self.slot(p)?)?;
                let (at, axes) = self.spot(self.along(m), tuned.radius);
                let height = HOVER_RISE * m.hover + (self.clock * BOB_SPEED).sin() * BOB * m.hover + m.drop;
                Some(PickBox { at: add(at, scale(UP, height)), axes, half: 0.5 * CARD_SIZE * row_scale(m), hovered: p == r.hovered })
            })
            .collect();
        Some(Workings {
            hand: r.hand,
            aim: r.aim,
            way: r.way,
            turn: r.turn.map(f64::to_degrees),
            tilt: r.tilt.map(f64::to_degrees),
            distance: r.distance,
            crossing: r.crossing,
            rise: r.rise,
            shift: r.shift,
            hovered: r.hovered,
            level: r.level.filter(|_| r.pick.is_some()),
            middle,
            forward: r.forward,
            right: r.right,
            boxes,
            band: [edge(-1.0), edge(1.0)],
            pointer: self.pointer(),
        })
    }

    /// Whether the hand carries a tool.
    fn carrying(&self) -> bool {
        self.edit.as_ref().is_some_and(|e| e.carried.is_some())
    }

    /// What the hand aims at: the hovered entry, and the place a carried tool would drop at (its
    /// column's side, `None` along the row). A change of either is a tick.
    fn aimed(&self) -> (Option<Entry>, Option<(Option<bool>, usize)>) {
        let carried = self.edit.as_ref().and_then(|e| e.carried).map(|c| match c {
            Carried::Row { to, .. } => (None, to),
            Carried::Column { up, to, .. } => (Some(up), to),
        });
        (self.hovered(), carried)
    }

    /// How many places the row has: its tools and, while arranged, the "+"s and Reset, or the
    /// microphone it opened on.
    fn places(&self) -> usize {
        self.items.len() + if self.edit.is_some() { 3 } else { usize::from(self.mic.is_some()) }
    }

    /// What stands at place `k` of the row.
    fn slot(&self, k: usize) -> Option<Slot> {
        let n = self.items.len();
        if self.edit.is_none() {
            return match self.mic.as_ref().map(|m| m.place) {
                Some(mic) if k == mic => Some(Slot::Mic),
                Some(mic) if k > mic => (k <= n).then(|| Slot::Tool(k - 1)),
                _ => (k < n).then_some(Slot::Tool(k)),
            };
        }
        match k {
            0 => Some(Slot::Add(false)),
            k if k <= n => Some(Slot::Tool(k - 1)),
            k if k == n + 1 => Some(Slot::Add(true)),
            k if k == n + 2 => Some(Slot::Reset),
            _ => None,
        }
    }

    /// The place of the row's tool `i`.
    fn tool_place(&self, i: usize) -> usize {
        i + usize::from(self.edit.is_some() || self.mic.as_ref().is_some_and(|m| i >= m.place))
    }

    /// The motion of what stands at `slot`.
    fn motion_of(&self, slot: Slot) -> Option<&Motion> {
        match slot {
            Slot::Tool(i) => self.motion.get(i),
            Slot::Add(right) => self.edit.as_ref().and_then(|e| e.extras.get(usize::from(right))),
            Slot::Reset => self.edit.as_ref().and_then(|e| e.extras.get(2)),
            Slot::Mic => self.mic.as_ref().map(|m| &m.motion),
        }
    }

    fn motion_mut(&mut self, slot: Slot) -> Option<&mut Motion> {
        match slot {
            Slot::Tool(i) => self.motion.get_mut(i),
            Slot::Add(right) => self.edit.as_mut().and_then(|e| e.extras.get_mut(usize::from(right))),
            Slot::Reset => self.edit.as_mut().and_then(|e| e.extras.get_mut(2)),
            Slot::Mic => self.mic.as_mut().map(|m| &mut m.motion),
        }
    }

    /// The cards of the up column (`up`) or the down column of `slot`.
    fn cells(&self, slot: Slot, up: bool) -> Vec<Cell> {
        self.cells_with(slot, up)
    }

    /// What [`ToolArc::cells`] gives. A tool's column holds its entries and, while arranged and not
    /// full, its "+". A "+" offers its tools in a picker window of the host's ([`ToolArc::take_ask`]), not in
    /// columns, so the row's "+"s have none; nor has the microphone.
    fn cells_with(&self, slot: Slot, up: bool) -> Vec<Cell> {
        match slot {
            Slot::Tool(i) => {
                let Some(item) = self.items.get(i) else { return Vec::new() };
                let len = shown_len(item, up);
                let mut cells: Vec<Cell> = (0..len).map(Cell::Tool).collect();
                if self.edit.is_some() && len < MAX_COLUMN {
                    cells.push(Cell::Add);
                }
                cells
            }
            Slot::Add(_) | Slot::Reset | Slot::Mic => Vec::new(),
        }
    }

    /// The palette's tools not in the row (by their index in it); none while the row is full or
    /// not arranged.
    fn row_offers(&self) -> Vec<usize> {
        match &self.edit {
            Some(edit) if self.items.len() < MAX_ROW => offers(&edit.tools, |id| self.items.iter().any(|t| t.id == id)),
            _ => Vec::new(),
        }
    }

    /// The palette's tools the "+" of the up column (`up`) or the down column of item `i` offers:
    /// those not in that column, nor the item itself, at most [`MAX_PALETTE`].
    fn column_offers(&self, i: usize, up: bool) -> Vec<usize> {
        let (Some(edit), Some(item)) = (&self.edit, self.items.get(i)) else { return Vec::new() };
        let column = if up { &item.up } else { &item.down };
        if column.len() >= MAX_COLUMN {
            return Vec::new();
        }
        let mut out = offers(&edit.tools, |id| id == item.id || column.iter().any(|c| c == id));
        out.truncate(MAX_PALETTE);
        out
    }

    /// Every place of the row counted `by` places further along (the "+" at its left end coming
    /// or going, a tool added at its right end, the layout reset), and the row's middle with them,
    /// so nothing moves at once: what changes place eases there from where it stands.
    fn renumber(&mut self, by: f64) {
        let moved = |place: usize| (place as f64 + by).round().max(0.0) as usize;
        self.row.centre += by;
        self.row.hovered = moved(self.row.hovered);
        if let Some(pick) = self.row.pick.as_mut() {
            pick.0 = moved(pick.0);
        }
        for m in &mut self.motion {
            m.shown += by;
        }
        if let Some(edit) = self.edit.as_mut() {
            for m in &mut edit.extras {
                m.shown += by;
            }
        }
    }

    /// The hand at `hand` pointing along `pointing` this frame (`dt` seconds): the nudges, the
    /// row's slide, the hovered place, the columns and the column's pick, or where a carried
    /// tool goes.
    fn steer(&mut self, dt: f64, hand: [f64; 3], pointing: [f64; 3], tuned: &Tuned) {
        let k = step(EASE_RATE, dt);
        let (rise, crossing) = self.follow(dt, hand, pointing, tuned);
        if rise.is_finite() && crossing.is_finite() {
            (self.row.rise, self.row.crossing) = (rise, crossing);
        }
        if self.mic_alone() {
            self.come_up(rise, crossing);
            return;
        }
        // The place under the crossing on the evenly spaced row, for a tool carried along it.
        let at = self.row.centre + (crossing - self.row.shift) / SPACING;
        let carried = self.edit.as_ref().and_then(|e| e.carried);
        let tools = (self.tool_place(0) as f64, self.tool_place(self.items.len().saturating_sub(1)) as f64);
        match carried {
            // A tool carried along the row goes only among the tools...
            Some(Carried::Row { .. }) if at.is_finite() => self.row.hovered = at.round().clamp(tools.0, tools.1) as usize,
            Some(Carried::Row { .. }) => {}
            // ...and while one is carried along a column, the hand stays on its item.
            Some(Carried::Column { item, .. }) => self.row.hovered = self.tool_place(item),
            None => {
                if let Some(p) = self.under(crossing) {
                    self.row.hovered = p;
                }
            }
        }

        // A column opens past the raise and closes only once the hand is back within the margin,
        // so a hand at the line does not flick it open and shut.
        let margin = (tuned.raise * 0.5).min(0.015);
        self.row.side = match self.row.side {
            Some(true) if rise < tuned.raise - margin => None,
            Some(false) if rise > -tuned.raise + margin => None,
            side => side,
        };
        if self.row.side.is_none() {
            if rise > tuned.raise {
                self.row.side = Some(true);
            } else if rise < -tuned.raise {
                self.row.side = Some(false);
            }
        }
        match carried {
            Some(Carried::Row { from, .. }) => self.carry_row(from, at, tools, k),
            Some(Carried::Column { .. }) => self.carry_column(rise, tuned, k),
            None => self.pick(rise, tuned, k),
        }
    }

    /// With the microphone alone shown: the hand pointing `rise` high and at `crossing` along the
    /// row. Once that is [`MIC_STEP`] left or right of the microphone, as it is drawn, the row
    /// comes up round it, its cards popping in from the microphone outwards, with the hand on
    /// the item beside it on that side (on the microphone still where there is none). How high the
    /// hand points by then is the row's new level: the row climbs there, so a hand that drifted up
    /// or down is on the item, not in its column.
    fn come_up(&mut self, rise: f64, crossing: f64) {
        let Some(mic) = self.mic.as_ref() else { return };
        let off = crossing - self.along(&mic.motion);
        let far = held(crate::tune!(MIC_STEP), MIC_STEP, MIC_STEPS[0], MIC_STEPS[1]) * SPACING;
        if !off.is_finite() || off.abs() < far {
            return;
        }
        let place = mic.place;
        let beside = if off > 0.0 { Some(place + 1).filter(|p| *p < self.places()) } else { place.checked_sub(1) };
        self.row.hovered = beside.unwrap_or(place);
        let born = self.row.open_time;
        for m in &mut self.motion {
            m.born = born;
        }
        if let Some(mic) = self.mic.as_mut() {
            mic.up = true;
        }
        if rise.is_finite() {
            self.row.ray_height += rise;
            self.row.climb = rise;
            self.row.rise = 0.0;
        }
    }

    /// How the hand moves and points this frame: the nudges and the row's slide. Returns the rise
    /// (how high its pointer passes the row, from where the controller's ray passed it as the arc
    /// opened: its lift and its tilt) and where it points along the row: the crossing
    /// ([`crossing`]), in metres along the row from its middle before the slide. The row slides
    /// the other way from the crossing.
    fn follow(&mut self, dt: f64, hand: [f64; 3], pointing: [f64; 3], tuned: &Tuned) -> (f64, f64) {
        let row = &mut self.row;
        let k = step(EASE_RATE, dt);
        let k_follow = step(FOLLOW_RATE, dt);

        // How the hand moves: across the row, or up and down. Measured only from a frame just
        // before that saw the hand and knew its time: across a tracking gap the whole gap's move
        // would count as one frame's and read as a fling, turning the row with a column open.
        if let Some(last) = row.last_hand.filter(|_| dt > 0.0) {
            let now = scale(sub(hand, last), 1.0 / dt);
            if finite(now) {
                row.velocity = mix3(row.velocity, now, step(SPEED_RATE, dt));
            }
        }
        row.last_hand = (dt > 0.0).then_some(hand);
        let across_speed = dot(row.velocity, row.right).abs();
        let vertical_speed = row.velocity[1].abs();
        // Only moving across the row nudges it, faster sideways than up or down: reaching up or
        // down a column, in or out, or turning the wrist with the hand still leaves it where it is.
        let nudge = across_speed > MOVING_SPEED && across_speed > vertical_speed;

        if nudge && let Some(level_now) = level(pointing) {
            let most = TURN_MAX_DEGREES.to_radians();
            let turned = signed_angle(row.open_level, level_now) * tuned.turn;
            row.yaw = ease(row.yaw, turned.clamp(-most, most), k_follow);
        }
        row.forward = about_up(row.base_forward, row.yaw);
        if let Some(right) = unit(cross(row.forward, UP)) {
            row.right = right;
        }
        let climbed = row.climb * k;
        row.climb -= climbed;
        row.base_offset[1] += climbed;
        row.origin = add(row.open_hand, about_up(row.base_offset, row.yaw));
        if nudge {
            let reach = dot(sub(hand, row.open_hand), row.forward) * FOLLOW_GAIN;
            row.depth = ease(row.depth, reach.clamp(-tuned.follow, tuned.follow), k_follow);
        }

        // The pointer, from the hand: the controller's turn since opening (from where the row has
        // turned to) and its tilt, each past the wobble and through its gain (the tangent
        // multiplied), from where it pointed then. With the stock gains of 1 and no wobble it is
        // where the controller points.
        let steepest = STEEPEST_DEGREES.to_radians();
        let zero = about_up(row.open_level, row.yaw);
        let turn_raw = level(pointing).map_or(0.0, |now| signed_angle(zero, now));
        let turn = past_wobble(turn_raw, tuned.wobble);
        let turned = (tuned.yaw * turn.tan()).atan();
        let tilt_raw = pitch(pointing) - row.open_pitch;
        let tilt = past_wobble(tilt_raw, tuned.wobble);
        let up = (row.open_pitch + (tuned.tilt * tilt.tan()).atan()).max(-steepest).min(steepest);
        let heading = about_up(zero, turned);

        // Where it crosses the row, level (its heading from the row's forward, to the right), and
        // how far it goes to get there; how high its ray passes there, from where the
        // controller's ray passed the row's middle as the arc opened: the rise.
        let across = (tuned.angle - turned).max(-steepest).min(steepest).tan();
        let (at, distance) = crossing(row, hand, across, tuned.radius);
        let rise = hand[1] + distance * up.tan() - row.ray_height;
        if at.is_finite() && rise.is_finite() {
            row.hand = hand;
            row.aim = pointing;
            row.way = unit(add(scale(heading, up.cos()), scale(UP, up.sin()))).unwrap_or(pointing);
            row.turn = [turn_raw, turn];
            row.tilt = [tilt_raw, tilt];
            row.distance = distance;
        }

        // Sliding along: the row moves the other way from the crossing, bringing the next items
        // to it.
        if at.is_finite() {
            row.shift = ease(row.shift, -tuned.slide * at, k);
        }
        (rise, at)
    }

    /// The place of the row whose card the pointer crossing it at `crossing` (metres along the
    /// row from its middle, before the slide) is on, as the cards are drawn: the hovered one while
    /// the crossing is on it, else the one it is on, else (between cards) the hovered one until
    /// the crossing is [`KEEP_BAND`] of a spacing past it nearer another, then the nearest. `None`
    /// with no places, or a crossing that is not a number.
    fn under(&self, crossing: f64) -> Option<usize> {
        if !crossing.is_finite() {
            return None;
        }
        // Each card's offset from the crossing, and half its width, as drawn.
        let cards: Vec<(usize, f64, f64)> = (0..self.places())
            .filter_map(|p| {
                let m = self.motion_of(self.slot(p)?)?;
                Some((p, (self.along(m) - crossing).abs(), 0.5 * CARD_SIZE * row_scale(m)))
            })
            .collect();
        let nearest = |on: bool| cards.iter().filter(|c| !on || c.1 <= c.2).min_by(|a, b| a.1.total_cmp(&b.1));
        let current = cards.iter().find(|c| c.0 == self.row.hovered);
        let pick = match (current, nearest(true)) {
            (Some(c), _) if c.1 <= c.2 => c,
            (_, Some(on)) => on,
            (Some(c), None) => match nearest(false) {
                // Between cards the hovered one holds until the crossing is the keep band past
                // the halfway line to another (0.6 of a spacing from it with even spacing).
                Some(n) if c.1 - n.1 > (2.0 * KEEP_BAND - 1.0) * SPACING => n,
                _ => c,
            },
            (None, None) => nearest(false)?,
        };
        Some(pick.0)
    }

    /// How far along the row (metres from its middle, to the right, with the slide) the row's
    /// card moving as `m` is drawn.
    fn along(&self, m: &Motion) -> f64 {
        (m.shown - self.row.centre) * SPACING + self.row.shift
    }

    /// The open column of `up` (`true`) slides toward the hand by the rise past the raise, and
    /// stops once its last of `count` cards is level; returns where along it the hand points (in
    /// places, 0 level with the first card).
    fn slide_column(&mut self, up: bool, rise: f64, count: usize, tuned: &Tuned, k: f64) -> f64 {
        let dir = if up { 1.0 } else { -1.0 };
        let beyond = (rise.abs() - tuned.raise).max(0.0);
        let most = ((HOVER_RISE + COLUMN_SPACING * count as f64 - tuned.raise) / (1.0 + tuned.column_slide)).max(0.0);
        self.row.column_shift = ease(self.row.column_shift, -dir * tuned.column_slide * beyond.min(most), k);
        let level = (rise.abs() - dir * self.row.column_shift - HOVER_RISE) / COLUMN_SPACING - 1.0;
        self.row.level = level.is_finite().then_some(level);
        level
    }

    /// The open column (the side the hand has raised or lowered to, where the hovered place has
    /// cards) slides toward the hand and picks the card level with where it points.
    fn pick(&mut self, rise: f64, tuned: &Tuned, k: f64) {
        let slot = self.slot(self.row.hovered);
        let count = match (self.row.side, slot) {
            (Some(up), Some(slot)) => self.cells(slot, up).len(),
            _ => 0,
        };
        match self.row.side.filter(|_| count > 0) {
            Some(up) => {
                let level = self.slide_column(up, rise, count, tuned, k);
                if level.is_finite() {
                    let top = count.saturating_sub(1);
                    let nearest = level.round().clamp(0.0, top as f64) as usize;
                    // One pick for the open column, kept within the band even as the hand moves
                    // onto a neighbour's column (held to that column's length), so moving
                    // sideways at one height does not jump an entry.
                    let kept = self.row.pick.filter(|p| p.1 == up).map(|p| p.2.min(top)).filter(|&kept| (level - kept as f64).abs() < KEEP_BAND);
                    self.row.pick = Some((self.row.hovered, up, kept.unwrap_or(nearest)));
                }
            }
            None => {
                self.row.column_shift = ease(self.row.column_shift, 0.0, k);
                self.row.pick = None;
                self.row.level = None;
            }
        }
    }

    /// A tool carried along the row follows the hand among the tools; it would drop at the place
    /// in front of the hand. No column opens meanwhile.
    fn carry_row(&mut self, from: usize, at: f64, (first, last): (f64, f64), k: f64) {
        let to = self.row.hovered.saturating_sub(self.tool_place(0));
        if let Some(edit) = self.edit.as_mut() {
            edit.carried = Some(Carried::Row { from, to });
        }
        if at.is_finite()
            && let Some(m) = self.motion.get_mut(from)
        {
            m.shown = at.clamp(first, last);
        }
        self.row.side = None;
        self.row.pick = None;
        self.row.level = None;
        self.row.column_shift = ease(self.row.column_shift, 0.0, k);
    }

    /// An entry carried along its column follows where the hand points, past the row into the
    /// opposite column while that one has room; it would drop at the place level with the hand.
    fn carry_column(&mut self, rise: f64, tuned: &Tuned, k: f64) {
        let Some(Carried::Column { item, from_up, from, up, to, level }) = self.edit.as_ref().and_then(|e| e.carried) else { return };
        let Some(it) = self.items.get(item) else { return };
        let len = |side: bool| (if side { &it.up } else { &it.down }).len();
        let mut side = self.row.side.unwrap_or(up);
        if side != from_up && len(side) >= MAX_COLUMN {
            side = from_up;
        }
        // Where it can go: any place of the column, its own left out of its own column.
        let room = (len(side) + 1).saturating_sub(usize::from(side == from_up)).max(1);
        let place = self.tool_place(item);
        let now = self.slide_column(side, rise, room, tuned, k);
        let (to, level) = if now.is_finite() {
            let top = room - 1;
            let nearest = now.round().clamp(0.0, top as f64) as usize;
            let kept = (side == up).then_some(to.min(top)).filter(|&kept| (now - kept as f64).abs() < KEEP_BAND);
            (kept.unwrap_or(nearest), now.clamp(-1.0, top as f64))
        } else {
            (to, level)
        };
        self.row.side = Some(side);
        self.row.pick = Some((place, side, to));
        if let Some(edit) = self.edit.as_mut() {
            edit.carried = Some(Carried::Column { item, from_up, from, up: side, to, level });
        }
    }

    /// Where the place `p` (standing `slot`) goes along the row: its own place, or past the gap a
    /// carried tool opens.
    fn target(&self, p: usize, slot: Slot, carried: Option<Carried>) -> f64 {
        match (slot, carried) {
            (Slot::Tool(i), Some(Carried::Row { from, to })) => self.tool_place(0) as f64 + gap(i, true, from, true, to),
            _ => p as f64,
        }
    }

    /// The cards' own animation over `dt` seconds: popping in, moving to their places, hover,
    /// moving with the column, the columns opening and closing.
    ///
    /// A column's slide eases as its item's does wherever the menu's design would make it jump.
    /// The design adds the row's column slide to a column only while it is the open one, so a
    /// column closing with its slide in it (the hand dropped back fast, gone to a neighbour, or
    /// let go) would jump back by the whole slide in one frame while its item eases back up, and
    /// the two would part. Instead the closing column eases back at the item's rate and they
    /// move together. Likewise a column taken up again while it still shows (the hand back from
    /// a neighbour) eases onto the row's slide from where it is drawn instead of jumping to it.
    /// A column opening from nothing takes the row's slide at once, as the design has it: it
    /// grows from nothing, so nothing is seen to jump.
    fn animate(&mut self, dt: f64) {
        let k = step(EASE_RATE, dt);
        let open = self.is_open();
        let chosen = match self.phase {
            Phase::Closing { chosen, .. } => chosen,
            _ => None,
        };
        let carried = self.edit.as_ref().and_then(|e| e.carried);
        // The place lit as the hand's; while a tool is carried along the row, it is lit instead.
        let hovered = (open && !matches!(carried, Some(Carried::Row { .. }))).then_some(self.row.hovered);
        let column = if open { self.row.pick } else { None };
        let (centre, open_time, column_shift) = (self.row.centre, self.row.open_time, self.row.column_shift);
        // Each place's slot, where it goes along the row, and how many cards its columns have.
        let plan: Vec<(Slot, f64, [usize; 2])> = (0..self.places())
            .filter_map(|p| {
                let slot = self.slot(p)?;
                let lens = [true, false].map(|up| self.cells_with(slot, up).len());
                Some((slot, self.target(p, slot, carried), lens))
            })
            .collect();
        for (p, (slot, target, lens)) in plan.into_iter().enumerate() {
            let tool = match slot {
                Slot::Tool(i) => Some(i),
                _ => None,
            };
            let carried_row = matches!(carried, Some(Carried::Row { from, .. }) if Some(from) == tool);
            let carried_cell = match carried {
                Some(Carried::Column { item, from_up, from, up, to, .. }) if Some(item) == tool => Some((from_up, from, up, to)),
                _ => None,
            };
            let Some(m) = self.motion_mut(slot) else { continue };
            if open {
                if !carried_row {
                    m.shown = ease(m.shown, target, k);
                }
                let opened = ((open_time - m.born - OPEN_STAGGER * (m.shown - centre).abs()) / OPEN_TIME).clamp(0.0, 1.0);
                m.appear = m.appear.max(opened);
            }
            let lit = hovered == Some(p) || chosen == Some(slot_entry(slot)) || carried_row;
            m.hover = ease(m.hover, if lit { 1.0 } else { 0.0 }, k);
            // The swing's clock is the time open (it holds still while the arc closes).
            m.spin = HOVER_SWING * m.hover * (TAU * open_time / SWING_PERIOD).sin();
            let lifted = column.filter(|c| c.0 == p);
            m.drop = ease(m.drop, if lifted.is_some() { column_shift } else { 0.0 }, k);
            for (up, len) in [(true, lens[0]), (false, lens[1])] {
                let c = m.column_mut(up);
                c.fit(len);
                let active = lifted.filter(|l| l.1 == up);
                if active.is_some() {
                    if !c.active {
                        c.behind = if c.appear > 0.0 { c.shift - column_shift } else { 0.0 };
                    }
                    c.behind = ease(c.behind, 0.0, k);
                    c.shift = column_shift + c.behind;
                    c.appear = (c.appear + dt / OPEN_TIME).min(1.0);
                } else {
                    c.shift = ease(c.shift, 0.0, k);
                    c.appear = (c.appear - dt / CLOSE_TIME).max(0.0);
                }
                c.active = active.is_some();
                for (j, ((h, place), grown)) in c.hover.iter_mut().zip(c.place.iter_mut()).zip(c.grow.iter_mut()).enumerate() {
                    let goes = match carried_cell {
                        Some((from_up, from, to_up, to)) => gap(j, up == from_up, from, up == to_up, to),
                        None => j as f64,
                    };
                    *place = ease(*place, goes, k);
                    *grown = ease(*grown, 1.0, k);
                    let picked = carried_cell.is_none() && active.is_some_and(|a| a.2 == j);
                    let lit = picked || tool.is_some_and(|i| chosen == Some(Entry::Column { item: i, up, index: j }));
                    *h = ease(*h, if lit { 1.0 } else { 0.0 }, k);
                }
            }
        }
    }

    /// Where the row puts a card `s` metres along it from its middle (to the right), and the
    /// card's right, up and out.
    fn spot(&self, s: f64, radius: Option<f64>) -> ([f64; 3], [[f64; 3]; 3]) {
        let r = &self.row;
        match radius {
            // Along the arc by its length, so a slide turns the whole row about the arc's middle;
            // each card faces that middle.
            Some(radius) => {
                let (sin, cos) = (s / radius).sin_cos();
                let at = add(r.origin, add(scale(r.right, radius * sin), scale(r.forward, radius * (cos - 1.0) + r.depth)));
                let out = scale(add(scale(r.right, sin), scale(r.forward, cos)), -1.0);
                let side = sub(scale(r.right, cos), scale(r.forward, sin));
                (at, [side, UP, out])
            }
            None => (add(r.origin, add(scale(r.right, s), scale(r.forward, r.depth))), [r.right, UP, scale(r.forward, -1.0)]),
        }
    }

    /// Every card as animated now, those shrunk to nothing too.
    fn all_cards(&self) -> Vec<Card> {
        let tuned = self.settings.tuned();
        let (closing, chosen, flight, t) = match self.phase {
            Phase::Closed => return Vec::new(),
            Phase::Open => (false, None, None, 0.0),
            Phase::Closing { chosen, flight, time } => (true, chosen, flight, (time / CLOSE_TIME).clamp(0.0, 1.0)),
        };
        // Shrinking away as the hand points past an end of the row (`ToolArc::leaving`); an arc
        // closed that way goes on from that size.
        let fade = if closing { 1.0 - smoothstep(t) } else { 1.0 } * (1.0 - (1.0 - crate::tune!(LEAVE_SMALL)) * self.row.leaving);
        let bob = self.clock * BOB_SPEED;
        let column_turn = COLUMN_TURN_DEGREES.to_radians();
        let editing = self.edit.is_some();
        let carried = self.edit.as_ref().and_then(|e| e.carried);
        let row_offers = self.row_offers();
        let mut cards = Vec::with_capacity(self.places() + 2 * MAX_COLUMN + 2);
        for p in 0..self.places() {
            let Some(slot) = self.slot(p) else { continue };
            let Some(m) = self.motion_of(slot) else { continue };
            let (base, axes) = self.spot(self.along(m), tuned.radius);
            let entry = slot_entry(slot);
            let tool = match slot {
                Slot::Tool(i) => Some(i),
                _ => None,
            };
            let carried_here = matches!(carried, Some(Carried::Row { from, .. }) if Some(from) == tool);
            if chosen != Some(entry) {
                let carry = if carried_here { CARRY_RISE } else { 0.0 };
                let height = HOVER_RISE * m.hover + bob.sin() * BOB * m.hover + m.drop + carry;
                let size = row_scale(m) * fade;
                let marks = Marks {
                    outlined: editing && tool.is_some(),
                    carried: carried_here,
                    home: editing && tool == Some(self.focus),
                    spent: matches!(slot, Slot::Add(_)) && row_offers.is_empty(),
                };
                cards.push(Card {
                    entry,
                    place: Place::Row(p),
                    at: add(base, scale(UP, height)),
                    axes,
                    scale: size,
                    hover: m.hover,
                    spin: m.spin,
                    marks,
                });
            }
            for up in [true, false] {
                let c = m.column(up);
                let active = self.row.pick.is_some_and(|q| self.is_open() && q.0 == p && q.1 == up);
                if c.appear <= 0.0 && !active {
                    continue;
                }
                let cells = self.cells_with(slot, up);
                let dir = if up { 1.0 } else { -1.0 };
                // The entries grow one after another from the row out, each in full once open.
                let spread = 1.0 + COLUMN_STAGGER * c.hover.len().saturating_sub(1).max(2) as f64;
                let sink = if active { 0.0 } else { COLUMN_SINK * (1.0 - c.appear) };
                for (j, ((&h, &place), &grown)) in c.hover.iter().zip(&c.place).zip(&c.grow).enumerate() {
                    let Some(&cell) = cells.get(j) else { continue };
                    let Some(entry) = cell_entry(slot, up, cell) else { continue };
                    let carried_cell =
                        matches!(carried, Some(Carried::Column { item, from_up, from, .. }) if Some(item) == tool && from_up == up && from == j);
                    if chosen == Some(entry) || carried_cell {
                        continue;
                    }
                    let grow = (c.appear * spread - COLUMN_STAGGER * j as f64).clamp(0.0, 1.0);
                    let small = if cell == Cell::Add { ADD_SIZE } else { 1.0 };
                    let leave = 1.0 - (1.0 - crate::tune!(LEAVE_SMALL)) * self.row.leaving;
                    let size = if active { ease_out_back(grow) } else { grow } * mix(1.0, COLUMN_GROWTH, h) * COLUMN_CARD_SIZE / CARD_SIZE
                        * grown
                        * small
                        * leave;
                    let height =
                        dir * (HOVER_RISE + COLUMN_SPACING * (place + 1.0) - sink) + c.shift + (bob + j as f64).sin() * (COLUMN_BOB + BOB * h);
                    let marks = Marks {
                        outlined: editing && matches!(cell, Cell::Tool(_)),
                        spent: cell == Cell::Add && tool.is_some_and(|i| self.column_offers(i, up).is_empty()),
                        ..Marks::default()
                    };
                    cards.push(Card {
                        entry,
                        place: Place::Column { up, index: j },
                        at: add(base, scale(UP, height)),
                        axes,
                        scale: size,
                        hover: h,
                        spin: column_turn,
                        marks,
                    });
                }
            }
        }
        // The entry carried along its column: where the hand points along it, out of it toward
        // the person, in the column it would drop into.
        if let Some(Carried::Column { item, from_up, from, up, level, .. }) = carried
            && let Some(m) = self.motion.get(item)
        {
            let (base, axes) = self.spot(self.along(m), tuned.radius);
            let dir = if up { 1.0 } else { -1.0 };
            let height = dir * (HOVER_RISE + COLUMN_SPACING * (level + 1.0)) + m.column(up).shift;
            cards.push(Card {
                entry: Entry::Column { item, up: from_up, index: from },
                place: Place::Column { up: from_up, index: from },
                at: add(add(base, scale(UP, height)), scale(axes[2], CARRY_OUT)),
                axes,
                scale: COLUMN_GROWTH * COLUMN_CARD_SIZE / CARD_SIZE,
                hover: 1.0,
                spin: column_turn,
                marks: Marks { outlined: true, carried: true, ..Marks::default() },
            });
        }
        if let (Some(entry), Some(flight)) = (chosen, flight) {
            // Only a tool of the row or of a column is taken (an arc being arranged takes none),
            // so the place is its own.
            let (hover, spin, place) = match entry {
                Entry::Column { item, up, index } => (
                    self.motion.get(item).and_then(|m| m.column(up).hover.get(index).copied()).unwrap_or(1.0),
                    column_turn,
                    Place::Column { up, index },
                ),
                Entry::Item(i) => {
                    let place = Place::Row(self.tool_place(i));
                    self.motion.get(i).map_or((1.0, flight.spin, place), |m| (m.hover, m.spin, place))
                }
                _ => (1.0, flight.spin, Place::Row(0)),
            };
            let at = mix3(flight.from, flight.to, smoothstep(t));
            let scale = flight.scale * mix(1.0, SHRUNK, t);
            cards.push(Card { entry, place, at, axes: flight.axes, scale, hover, spin, marks: Marks::default() });
        }
        cards
    }

    /// The trigger or the arc's button pressed while arranged, on what the hand is on: a tool is
    /// picked up, a "+" opens its tool picker, Reset puts the tab's own layout back. Whether
    /// anything was done.
    fn press(&mut self) -> bool {
        let Some(entry) = self.hovered() else { return false };
        let carried = match entry {
            Entry::Item(from) => Carried::Row { from, to: from },
            Entry::Column { item, up, index } => Carried::Column { item, from_up: up, from: index, up, to: index, level: index as f64 },
            Entry::Reset => return self.reset(),
            // An arc being arranged has none.
            Entry::Mic => return false,
            // A "+" with room opens its tool picker.
            Entry::Add { right } => return self.ask(AddTo::End { right }),
            Entry::ColumnAdd { item, up } => return self.ask(AddTo::Column { item, up }),
        };
        if let Some(edit) = self.edit.as_mut() {
            edit.carried = Some(carried);
        }
        true
    }

    /// The palette's tool at `tool` added `to` where its "+" stands: at an end of the row (while
    /// it has room; at the right end the row moves one place on, so the "+" stays under the hand),
    /// or at the far end of a column. Whether it was.
    fn add(&mut self, tool: usize, to: AddTo) -> bool {
        let Some(id) = self.palette().get(tool).cloned() else { return false };
        match to {
            AddTo::End { right } => {
                if self.items.len() >= MAX_ROW || self.items.iter().any(|t| t.id == id) || self.motion.len() != self.items.len() {
                    return false;
                }
                if right {
                    self.renumber(1.0);
                }
                let at = if right { self.items.len() } else { 0 };
                let place = self.tool_place(at) as f64;
                // It pops in at once, without the opening's stagger from the middle.
                let born = self.row.open_time - OPEN_STAGGER * (place - self.row.centre).abs();
                self.items.insert(at, Item { id, ..Item::default() });
                self.motion.insert(at, Motion::born(place, born));
                if !right {
                    self.focus += 1;
                }
            }
            AddTo::Column { item, up } => {
                let Some(it) = self.items.get_mut(item) else { return false };
                if it.id == id {
                    return false;
                }
                let column = if up { &mut it.up } else { &mut it.down };
                if column.len() >= MAX_COLUMN || column.contains(&id) {
                    return false;
                }
                column.push(id);
            }
        }
        if let Some(edit) = self.edit.as_mut() {
            edit.changed = true;
        }
        true
    }

    /// B pressed while arranged: the tool the hand carries, or else the one it is on, taken out
    /// (the row keeps one at least). Whether one was.
    fn remove(&mut self) -> bool {
        let done = match self.carried().or_else(|| self.hovered()) {
            Some(Entry::Item(i)) if self.items.len() > 1 && i < self.items.len() && i < self.motion.len() => {
                self.items.remove(i);
                self.motion.remove(i);
                if i < self.focus || self.focus >= self.items.len() {
                    self.focus = self.focus.saturating_sub(1);
                }
                true
            }
            Some(Entry::Column { item, up, index }) => match (self.items.get_mut(item), self.motion.get_mut(item)) {
                (Some(it), Some(m)) => {
                    let column = if up { &mut it.up } else { &mut it.down };
                    let fits = index < column.len();
                    if fits {
                        column.remove(index);
                        m.column_mut(up).take(index);
                    }
                    fits
                }
                _ => false,
            },
            _ => false,
        };
        if done && let Some(edit) = self.edit.as_mut() {
            edit.carried = None;
            edit.changed = true;
        }
        done
    }

    /// The carried tool dropped where it would go: moved along the row, within its column, or
    /// into the opposite column. Whether one was carried.
    fn drop_carried(&mut self) -> bool {
        let Some(carried) = self.edit.as_mut().and_then(|e| e.carried.take()) else { return false };
        let moved = match carried {
            Carried::Row { from, to } => {
                let n = self.items.len();
                let fits = from < n && to < n && from != to && self.motion.len() == n;
                if fits {
                    let item = self.items.remove(from);
                    self.items.insert(to, item);
                    let m = self.motion.remove(from);
                    self.motion.insert(to, m);
                    self.focus = moved_index(self.focus, from, to);
                }
                fits
            }
            Carried::Column { item, from_up, from, up, to, level } => match (self.items.get_mut(item), self.motion.get_mut(item)) {
                (Some(it), Some(m)) => {
                    let Item { up: above, down: below, .. } = it;
                    let (source, target) = if from_up { (above, below) } else { (below, above) };
                    let dropped = [1.0, level, 1.0];
                    if from_up == up {
                        let fits = from < source.len() && to < source.len() && from != to;
                        if fits {
                            let entry = source.remove(from);
                            source.insert(to, entry);
                            let c = m.column_mut(up);
                            c.take(from);
                            c.put(to, dropped);
                        }
                        fits
                    } else {
                        let fits = from < source.len() && target.len() < MAX_COLUMN;
                        if fits {
                            let entry = source.remove(from);
                            let to = to.min(target.len());
                            target.insert(to, entry);
                            m.column_mut(from_up).take(from);
                            m.column_mut(up).put(to, dropped);
                        }
                        fits
                    }
                }
                _ => false,
            },
        };
        if let Some(edit) = self.edit.as_mut() {
            edit.changed |= moved;
        }
        true
    }

    /// Reset pressed: the tab's own layout back, popping in, with the focus on the same tool where
    /// it has it (else its own). The row moves on by as many places as it grows, so Reset stays
    /// under the hand. Whether it was put back (not when there is none).
    fn reset(&mut self) -> bool {
        let Some(edit) = self.edit.as_ref().filter(|e| !e.stock.is_empty()) else { return false };
        let stock = edit.stock.clone();
        let focus = self.items.get(self.focus).and_then(|t| stock.iter().position(|s| s.id == t.id)).unwrap_or(edit.stock_focus);
        self.renumber(stock.len() as f64 - self.items.len() as f64);
        let (offset, now, centre) = (self.tool_place(0), self.row.open_time, self.row.centre);
        self.motion = stock
            .iter()
            .enumerate()
            .map(|(i, item)| Motion { born: now - OPEN_STAGGER * ((offset + i) as f64 - centre).abs(), ..Motion::new(offset + i, item) })
            .collect();
        self.focus = focus.min(stock.len().saturating_sub(1));
        self.items = stock;
        self.row.pick = None;
        if let Some(edit) = self.edit.as_mut() {
            edit.carried = None;
            edit.changed = true;
        }
        true
    }
}

/// Where the hovered entry's name stands while the arc is open, in the grip's space of a right
/// controller (metres along its right, up and back), before the user's own fit of the controller:
/// inside the controller, low and a little ahead (2.8 cm toward the other hand, 2.8 cm down, 4 cm
/// ahead). Starting values set by hand in this app's headset, to be tuned live there
/// ([`label_home`]). An arc in the left hand mirrors it.
const LABEL_RIGHT: f64 = -0.028;
const LABEL_UP: f64 = -0.028;
const LABEL_BACK: f64 = -0.040;

/// Where the hovered entry's name stands in a right grip's space ([`LABEL_RIGHT`], [`LABEL_UP`],
/// [`LABEL_BACK`], as live tuning has them).
pub fn label_home() -> [f64; 3] {
    [crate::tune!(LABEL_RIGHT), crate::tune!(LABEL_UP), crate::tune!(LABEL_BACK)]
}

/// How tall the name's letters are (metres, the font's em).
pub const LABEL_EM: f64 = 0.014;

/// The name, facing the eyes, is turned inward about its own up by this much (degrees): its far
/// end, away from the controller, comes toward the eyes... (a starting value set by hand, tunable
/// live)
const LABEL_TURN_DEGREES: f64 = 12.5;

/// ...and rolled about the line to the eyes by this much (degrees), its end at the controller up
/// (likewise).
const LABEL_ROLL_DEGREES: f64 = 9.5;

/// Where the hovered entry's name stands, and which way it faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelPlace {
    /// The end of the words nearest the controller: they run from here inward, toward the body
    /// (left of it for the right hand, right of it for the left).
    pub anchor: [f64; 3],
    /// Its right, its up and its out (toward the eyes), all of length 1.
    pub axes: [[f64; 3]; 3],
}

/// The name of what the hand is on beside `controller` (its model where it is drawn, with the
/// user's fit of it; `left_hand`: the left one, all mirrored): at [`label_home`] around it (moved,
/// turned and scaled with the model), facing the point between the eyes (`eyes`) along the line
/// from where the controller is reached from (where its aim starts), the room's up kept upright
/// (`head_up` instead when the line is nearly upright), then turned inward and rolled. `None`
/// with the eyes there.
pub fn label_place(controller: &Controller, eyes: [f64; 3], head_up: [f64; 3], left_hand: bool) -> Option<LabelPlace> {
    let side = if left_hand { -1.0 } else { 1.0 };
    let anchor = controller.around(label_home(), left_hand);
    let back = unit(sub(eyes, controller.reach_from())).filter(|b| finite(*b))?;
    let upright = if dot(back, UP).abs() > 0.98 { head_up } else { UP };
    let across = unit(cross(upright, back))?;
    let up = cross(back, across);
    // In that frame: turned about its up, then rolled about its out (the line to the eyes).
    let (st, ct) = (side * crate::tune!(LABEL_TURN_DEGREES)).to_radians().sin_cos();
    let (sr, cr) = (side * crate::tune!(LABEL_ROLL_DEGREES)).to_radians().sin_cos();
    let frame = |v: [f64; 3]| add(add(scale(across, v[0]), scale(up, v[1])), scale(back, v[2]));
    let axes = [frame([ct * cr, ct * sr, -st]), frame([-sr, cr, 0.0]), frame([st * cr, st * sr, ct])];
    (finite(anchor) && axes.iter().all(|a| finite(*a))).then_some(LabelPlace { anchor, axes })
}

/// The tick for a change of the hovered entry, `strength` 0 to 1: a stronger one is longer too.
fn tick(strength: f32) -> Option<Pulse> {
    Pulse { amplitude: strength, seconds: 0.02 + 0.03 * strength }.bounded()
}

/// Where `aim` points (its −Z), or `None` when it is not a pose.
fn pointing(aim: &Pose) -> Option<[f64; 3]> {
    aim.axes().and_then(|[_, _, back]| unit(scale(back, -1.0)))
}

/// The level part of `v` at length 1, or `None` when `v` points (nearly) straight up or down or
/// is not a direction.
pub(crate) fn level(v: [f64; 3]) -> Option<[f64; 3]> {
    let flat = [v[0], 0.0, v[2]];
    if length(flat) > LEVEL_MIN { unit(flat) } else { None }
}

/// How far up the unit `v` points (radians).
pub(crate) fn pitch(v: [f64; 3]) -> f64 {
    v[1].clamp(-1.0, 1.0).asin()
}

/// A tilt or turn of the controller since the arc opened (radians) as it counts: less the
/// `wobble` (radians), at most [`POINT_MAX_DEGREES`] more, keeping its sign.
pub(crate) fn past_wobble(angle: f64, wobble: f64) -> f64 {
    angle.signum() * (angle.abs() - wobble).clamp(0.0, POINT_MAX_DEGREES.to_radians())
}

/// Where a pointer from `hand` crosses `row`, in the room's level plane: metres along the row
/// from its middle (to the right, along the arc by its length on a curved row of `radius`), as the
/// cards stand before the row's slide, and how far the pointer goes, level, to get there
/// (metres). The pointer heads `across` metres to the right for each metre along the row's
/// forward: 0 crosses level with the hand. A hand nearer the row than [`NEAREST_ROW`], or through
/// it, points as if it were that far in front of it.
fn crossing(row: &Row, hand: [f64; 3], across: f64, radius: Option<f64>) -> (f64, f64) {
    let middle = add(row.origin, scale(row.forward, row.depth));
    let from = sub(hand, middle);
    let (side, ahead) = (dot(from, row.right), dot(from, row.forward));
    match radius {
        None => {
            let ahead = (-ahead).max(NEAREST_ROW);
            (side + ahead * across, ahead * 1.0_f64.hypot(across))
        }
        Some(r) => {
            // About the arc's centre, `r` toward the person from its middle: the hand within
            // the circle, at least the nearest distance inside it.
            let (mut a, mut b) = (side, ahead + r);
            let most = (r - NEAREST_ROW).max(0.0);
            let off = a.hypot(b);
            if off > most {
                let k = most / off;
                (a, b) = (a * k, b * k);
            }
            // The pointer's way, at length 1, and how far along it the circle is (the hand being
            // inside it, once ahead).
            let n = 1.0_f64.hypot(across);
            let (va, vb) = (across / n, 1.0 / n);
            let toward = a * va + b * vb;
            let t = -toward + (toward * toward + r * r - a * a - b * b).max(0.0).sqrt();
            (r * (a + t * va).atan2(b + t * vb), t)
        }
    }
}

/// Where a pointer from `from` heading `way` (length 1) meets the front of `card`'s box: the face
/// toward the person (along its out) of a cube as big as the card is drawn, about its middle. Where
/// the pointer crosses that face's plane, held to the face; one heading along the face or away
/// from it is taken where it passes nearest the card's middle.
fn front_face(card: &Card, from: [f64; 3], way: [f64; 3]) -> [f64; 3] {
    let [right, up, out] = card.axes;
    let half = face_half(card);
    let face = add(card.at, scale(out, half));
    let into = dot(way, out);
    let t = if into < -1e-6 { dot(sub(face, from), out) / into } else { dot(sub(card.at, from), way) };
    let off = sub(add(from, scale(way, t.max(0.0))), face);
    let held = |v: f64| v.max(-half).min(half);
    add(face, add(scale(right, held(dot(off, right))), scale(up, held(dot(off, up)))))
}

/// Half the side of `card`'s box for the pointer: as big as it is drawn, but never less than at
/// rest, so a card still popping in (a column opening) has its whole box at once.
fn face_half(card: &Card) -> f64 {
    let rest = match card.place {
        Place::Row(_) => 1.0,
        Place::Column { .. } => COLUMN_CARD_SIZE / CARD_SIZE,
    };
    0.5 * CARD_SIZE * card.scale.max(rest)
}

/// Where `p` is on the front of `card`'s box ([`front_face`]), in halves of its side along its
/// right and up.
fn on_face(card: &Card, p: [f64; 3]) -> [f64; 2] {
    let half = face_half(card);
    let off = sub(p, add(card.at, scale(card.axes[2], half)));
    [dot(off, card.axes[0]) / half, dot(off, card.axes[1]) / half].map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 })
}

/// The point `on` ([`on_face`]) of the front of `card`'s box as it is now.
fn face_point(card: &Card, on: [f64; 2]) -> [f64; 3] {
    let half = face_half(card);
    let face = add(card.at, scale(card.axes[2], half));
    add(face, add(scale(card.axes[0], on[0] * half), scale(card.axes[1], on[1] * half)))
}

/// How far the pointer's end has eased `t` seconds into [`END_EASE`], 0 to 1: a critically damped
/// step ([`END_SETTLE`]), stretched to end exactly at 1, so it starts and ends without a jolt.
pub(crate) fn settled(t: f64) -> f64 {
    let step = |t: f64| {
        let k = t / END_SETTLE;
        1.0 - (1.0 + k) * (-k).exp()
    };
    if t.is_finite() { (step(t.max(0.0)) / step(END_EASE)).min(1.0) } else { 1.0 }
}

/// How big a row card moving as `m` is drawn while the arc is open, in [`CARD_SIZE`]s.
fn row_scale(m: &Motion) -> f64 {
    ease_out_back(m.appear) * mix(1.0, HOVER_GROWTH, m.hover)
}

/// The turn from `a` to `b` about the room's up (radians, to the left positive).
pub(crate) fn signed_angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    dot(cross(a, b), UP).atan2(dot(a, b))
}

/// `v` turned `angle` radians about the room's up: positive turns forward to the left
/// (counter-clockwise seen from above).
fn about_up(v: [f64; 3], angle: f64) -> [f64; 3] {
    let (s, c) = angle.sin_cos();
    [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s]
}

/// Whether `p` is a place in the room: numbers, and not absurdly far.
fn in_room(p: [f64; 3]) -> bool {
    p.iter().all(|x| x.is_finite() && x.abs() < FARTHEST)
}

/// Whether every number of `c` is one.
fn card_finite(c: &Card) -> bool {
    finite(c.at) && c.axes.iter().all(|a| finite(*a)) && c.scale.is_finite() && c.hover.is_finite() && c.spin.is_finite()
}

/// How much of the way to its target an eased value moves in `dt` seconds at `rate` (per
/// second): the same path at any frame rate.
pub(crate) fn step(rate: f64, dt: f64) -> f64 {
    1.0 - (-rate * dt).exp()
}

/// `x` moved `k` of the way to `target`; held when `target` is not a number.
pub(crate) fn ease(x: f64, target: f64, k: f64) -> f64 {
    if target.is_finite() { x + (target - x) * k } else { x }
}

/// `a` to `b` by `t`.
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// `a` to `b` by `t`, for points.
pub(crate) fn mix3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    add(a, scale(sub(b, a), t))
}

/// 0 to 1 starting and ending gently.
pub(crate) fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 to 1 overshooting a little (by a tenth) before it settles: a pop. Exactly 0 at the start,
/// which the formula misses by a rounding, so a card not yet begun is not drawn.
fn ease_out_back(t: f64) -> f64 {
    if !(t > 0.0) {
        return 0.0;
    }
    let u = t.min(1.0) - 1.0;
    1.0 + 2.70158 * u * u * u + 1.70158 * u * u
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    /// One frame at 90 Hz.
    const FRAME: f64 = 1.0 / 90.0;

    /// Where the hand opens the arc.
    const HAND: [f64; 3] = [0.2, 1.2, -0.3];

    /// The grip at `position`.
    fn grip(position: [f64; 3]) -> Pose {
        Pose { position, ..Pose::IDENTITY }
    }

    /// The aim at `position`, pointing `yaw` radians left of the room's forward (−Z) and `pitch`
    /// radians up.
    fn aim(position: [f64; 3], yaw: f64, pitch: f64) -> Pose {
        let (sy, cy) = (yaw * 0.5).sin_cos();
        let (sp, cp) = (pitch * 0.5).sin_cos();
        // The turn about up after the turn about the controller's right.
        Pose { position, orientation: [cy * sp, sy * cp, -sy * sp, cy * cp] }
    }

    /// `HAND` moved by `d`.
    fn hand(d: [f64; 3]) -> [f64; 3] {
        add(HAND, d)
    }

    /// `n` items named t0, t1..., each with `up` entries above and `down` below.
    fn items(n: usize, up: usize, down: usize) -> Vec<Item> {
        (0..n)
            .map(|i| Item {
                id: format!("t{i}"),
                up: (0..up).map(|j| format!("t{i}.up{j}")).collect(),
                down: (0..down).map(|j| format!("t{i}.down{j}")).collect(),
            })
            .collect()
    }

    /// The settings with no menu angle, so the row runs along the room's X in front of a hand
    /// pointing down −Z, and an earlier tuning of the pointer: gains of 1.5 and a 4° wobble. Most of
    /// the tests below were measured with it; the true pointer of the stock settings has its own.
    fn across() -> Settings {
        Settings { angle_degrees: 0.0, tilt_gain: 1.5, yaw_gain: 1.5, wobble_degrees: 4.0, raise_to_open: 0.014, ..Settings::default() }
    }

    /// Five items with three entries in each column, opened on the middle one at [`HAND`]
    /// pointing forward.
    fn opened(settings: Settings) -> ToolArc {
        let mut arc = ToolArc::new(items(5, 3, 3), 2, settings);
        assert!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None).is_some());
        arc
    }

    /// The tick for the default strength.
    fn default_tick() -> Pulse {
        Pulse { amplitude: 0.6, seconds: 0.02 + 0.03 * 0.6 }
    }

    /// Runs `seconds` of frames with the hand where `path` says at each share of the time (the
    /// hand, and the aim's yaw and pitch). Checks that a tick comes exactly when the hovered entry
    /// changes, and that every card is all numbers; returns the hovered entries changed to.
    fn drive(arc: &mut ToolArc, seconds: f64, path: impl Fn(f64) -> ([f64; 3], f64, f64)) -> Vec<Entry> {
        drive_ticking(arc, seconds, Some(default_tick()), path)
    }

    /// [`drive`], with `tick` the pulse each change of the hovered entry should give, or `None`
    /// when no frame should give one.
    fn drive_ticking(arc: &mut ToolArc, seconds: f64, tick: Option<Pulse>, path: impl Fn(f64) -> ([f64; 3], f64, f64)) -> Vec<Entry> {
        let frames = (seconds / FRAME).round().max(1.0) as usize;
        let mut changes = Vec::new();
        for f in 1..=frames {
            let (at, yaw, pitch) = path(f as f64 / frames as f64);
            let before = arc.hovered();
            let pulse = arc.update(FRAME, &grip(at), &aim(at, yaw, pitch));
            let after = arc.hovered();
            let wanted = if before != after { tick } else { None };
            match (pulse, wanted) {
                (None, None) => {}
                (Some(p), Some(w)) => assert!((p.amplitude - w.amplitude).abs() < 1e-6 && (p.seconds - w.seconds).abs() < 1e-6, "{p:?} for {w:?}"),
                _ => panic!("{pulse:?} as the hovered entry went from {before:?} to {after:?}; wanted {wanted:?}"),
            }
            if before != after {
                changes.extend(after);
            }
            assert!(arc.cards().iter().all(card_finite));
            assert!(arc.pointer().is_some_and(finite), "an open arc has its pointer");
        }
        changes
    }

    /// The hand held still at `at`, pointing forward, for `seconds`.
    fn still(arc: &mut ToolArc, at: [f64; 3], seconds: f64) -> Vec<Entry> {
        drive(arc, seconds, |_| (at, 0.0, 0.0))
    }

    /// The hand moved evenly from `from` to `to` over `seconds`, pointing forward, then held there
    /// half a second.
    fn glide(arc: &mut ToolArc, from: [f64; 3], to: [f64; 3], seconds: f64) -> Vec<Entry> {
        let mut changes = drive(arc, seconds, |t| (mix3(from, to, t), 0.0, 0.0));
        changes.extend(still(arc, to, 0.5));
        changes
    }

    /// The hand moved evenly from `from` and the controller tilted evenly from `pitch_from`
    /// degrees up to `to` and `pitch_to` over 0.4 s, pointing straight ahead, then held there
    /// half a second.
    fn sweep(arc: &mut ToolArc, (from, pitch_from): ([f64; 3], f64), (to, pitch_to): ([f64; 3], f64)) -> Vec<Entry> {
        let mut changes = drive(arc, 0.4, |t| (mix3(from, to, t), 0.0, mix(pitch_from, pitch_to, t).to_radians()));
        changes.extend(drive(arc, 0.5, |_| (to, 0.0, pitch_to.to_radians())));
        changes
    }

    /// The column cards drawn for `item`'s up column (`up`) or its down one, with their indices.
    fn column_cards(arc: &ToolArc, item: usize, up: bool) -> Vec<(usize, Card)> {
        let wanted = (item, up);
        arc.cards()
            .into_iter()
            .filter_map(|c| match c.entry {
                Column { item, up, index } if (item, up) == wanted => Some((index, c)),
                _ => None,
            })
            .collect()
    }

    /// Checks that every drawn card of `item`'s up column (`up`) or down column has slid with
    /// its item: as far from the item's card as at rest, give or take the closing sink, the
    /// hover and the bob. Returns how many cards it checked.
    fn moves_with_its_item(arc: &ToolArc, item: usize, up: bool) -> usize {
        let owner = card(arc, Entry::Item(item));
        let column = arc.motion[item].column(up);
        let active = arc.row.pick.is_some_and(|p| p.0 == item && p.1 == up);
        let sink = if active { 0.0 } else { COLUMN_SINK * (1.0 - column.appear) };
        let dir = if up { 1.0 } else { -1.0 };
        let bob = arc.clock * BOB_SPEED;
        // Where the item stands, with its slide but without its own hover and bob.
        let slid = owner.at[1] - HOVER_RISE * owner.hover - bob.sin() * BOB * owner.hover;
        let cards = column_cards(arc, item, up);
        for (j, c) in &cards {
            let j = *j as f64;
            let wanted = slid + dir * (HOVER_RISE + COLUMN_SPACING * (j + 1.0) - sink) + (bob + j).sin() * (COLUMN_BOB + BOB * c.hover);
            assert!((c.at[1] - wanted).abs() < 1e-3, "{c:?} is {} m off its item {owner:?}", c.at[1] - wanted);
        }
        cards.len()
    }

    /// The card drawn for `entry`.
    fn card(arc: &ToolArc, entry: Entry) -> Card {
        arc.cards().into_iter().find(|c| c.entry == entry).unwrap_or_else(|| panic!("no card for {entry:?}"))
    }

    /// Whether two points are within `tolerance` of each other on every axis.
    fn near(a: [f64; 3], b: [f64; 3], tolerance: f64) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() <= tolerance)
    }

    /// How far the hand rises for column entry `j` to be level with it at rest, with the stock
    /// slide (2) and raise (1.4 cm): the column has slid down twice the lift past the raise.
    fn level_with(j: usize) -> f64 {
        (HOVER_RISE + COLUMN_SPACING * (j as f64 + 1.0) + 2.0 * 0.014) / 3.0
    }

    use Entry::Column;

    /// The aim helper points where it says: forward, left and up.
    #[test]
    fn the_test_aim_points_where_it_says() {
        let p = |yaw: f64, pitch: f64| pointing(&aim(HAND, yaw, pitch)).unwrap();
        assert!(near(p(0.0, 0.0), [0.0, 0.0, -1.0], 1e-12));
        assert!(near(p(FRAC_PI_2, 0.0), [-1.0, 0.0, 0.0], 1e-12), "a quarter turn left");
        assert!(near(p(0.0, 0.3), [0.0, 0.3_f64.sin(), -0.3_f64.cos()], 1e-12), "up");
        assert!(near(p(0.5, 0.3), [-0.5_f64.sin() * 0.3_f64.cos(), 0.3_f64.sin(), -0.5_f64.cos() * 0.3_f64.cos()], 1e-12));
    }

    /// The arc opens with the focus item hovered, centred 11 cm in front of the hand (risen as
    /// the hovered one), grown to 1.2 and facing the person; the others stand along the arc,
    /// curving back toward the person and facing its middle.
    #[test]
    fn it_opens_on_the_focus_item_in_front_of_the_hand_facing_the_user() {
        let mut arc = ToolArc::new(items(5, 3, 3), 2, across());
        assert!(!arc.visible() && !arc.is_open() && arc.cards().is_empty() && arc.hovered().is_none());
        assert_eq!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None), Some(OPEN_PULSE));
        assert!(arc.is_open() && arc.visible());
        assert_eq!(arc.hovered(), Some(Entry::Item(2)));
        assert!(still(&mut arc, HAND, 0.6).is_empty(), "no tick while the hand stays put");

        let focus = card(&arc, Entry::Item(2));
        assert!((focus.at[0] - HAND[0]).abs() < 1e-9 && (focus.at[2] - (HAND[2] - 0.11)).abs() < 1e-9, "{focus:?}");
        assert!((focus.at[1] - (HAND[1] + HOVER_RISE)).abs() <= BOB + 1e-4, "risen 1.2 cm, bobbing: {focus:?}");
        assert!(near(focus.axes[0], [1.0, 0.0, 0.0], 1e-12) && near(focus.axes[1], UP, 0.0) && near(focus.axes[2], [0.0, 0.0, 1.0], 1e-12));
        assert!((focus.scale - HOVER_GROWTH).abs() < 1e-3 && (focus.hover - 1.0).abs() < 1e-3, "{focus:?}");

        let radius = 0.5 / 0.8;
        let a = SPACING / radius;
        let middle = [HAND[0], HAND[1], HAND[2] - 0.11 + radius];
        for (i, side) in [(3, 1.0), (1, -1.0)] {
            let c = card(&arc, Entry::Item(i));
            let expected = [HAND[0] + side * radius * a.sin(), HAND[1], HAND[2] - 0.11 + radius * (1.0 - a.cos())];
            assert!(near(c.at, expected, 1e-9), "item {i}: {c:?}");
            assert!(near(scale(c.axes[2], radius), sub(middle, c.at), 1e-9), "item {i} faces the arc's middle");
            assert!((dot(c.axes[0], c.axes[2])).abs() < 1e-12 && near(cross(c.axes[0], c.axes[1]), c.axes[2], 1e-12));
            assert_eq!((c.scale, c.hover, c.spin), (1.0, 0.0, 0.0), "at rest");
        }
        assert!(card(&arc, Entry::Item(4)).at[0] > card(&arc, Entry::Item(3)).at[0], "the higher indices on the right");
    }

    /// The menu angle turns only the row's facing to the left about the vertical, its middle (the
    /// focus) staying on the controller's ray; a controller pointing straight up opens the row on
    /// its ray above the hand, facing along the head's forward, or the room's without one.
    #[test]
    fn the_menu_angle_turns_the_rows_facing_and_a_vertical_controller_uses_the_head() {
        let mut arc = ToolArc::new(items(3, 0, 0), 1, Settings { angle_degrees: 16.0, ..Settings::default() });
        arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None);
        assert!(still(&mut arc, HAND, 0.3).is_empty());
        let (s, c) = 16.0_f64.to_radians().sin_cos();
        let focus = card(&arc, Entry::Item(1));
        assert!((focus.at[0] - HAND[0]).abs() < 1e-9 && (focus.at[2] - (HAND[2] - 0.11)).abs() < 1e-9, "on the ray: {focus:?}");
        assert!(near(focus.axes[2], [s, 0.0, c], 1e-12) && near(focus.axes[0], [c, 0.0, -s], 1e-12));
        assert_eq!(arc.hovered(), Some(Entry::Item(1)));

        let mut arc = ToolArc::new(items(3, 0, 0), 1, across());
        arc.open(&grip(HAND), &aim(HAND, 0.0, FRAC_PI_2), Some([2.0, 0.5, 0.0]));
        assert!(drive(&mut arc, 0.3, |_| (HAND, 0.0, FRAC_PI_2)).is_empty());
        let focus = card(&arc, Entry::Item(1));
        assert!(
            (focus.at[0] - HAND[0]).abs() < 1e-9 && (focus.at[2] - HAND[2]).abs() < 1e-9 && focus.at[1] > HAND[1] + 0.1,
            "above the hand: {focus:?}"
        );
        assert!(near(focus.axes[2], [-1.0, 0.0, 0.0], 1e-12), "facing back from the head's +X: {focus:?}");
        for head in [None, Some([0.0, 1.0, 0.0]), Some([f64::NAN; 3])] {
            arc.open(&grip(HAND), &aim(HAND, 0.0, -FRAC_PI_2), head);
            arc.update(FRAME, &grip(HAND), &aim(HAND, 0.0, -FRAC_PI_2));
            let focus = card(&arc, Entry::Item(1));
            assert!((focus.at[0] - HAND[0]).abs() < 1e-9 && (focus.at[2] - HAND[2]).abs() < 1e-9, "{head:?}: below the hand");
            assert!(near(focus.axes[2], [0.0, 0.0, 1.0], 1e-12), "{head:?}: facing back from the room's forward");
        }
    }

    /// The row runs across where the controller points, whichever way that is, and not the
    /// head's way: opened pointing along the room's +X with the head facing +Z, the focus stands
    /// 11 cm along +X facing back at the hand, and moving along +Z (the row's right now) hovers
    /// the items to the right.
    #[test]
    fn the_row_runs_across_the_controller_whichever_way_it_points() {
        let yaw = -FRAC_PI_2;
        let mut arc = ToolArc::new(items(5, 3, 3), 2, across());
        assert!(arc.open(&grip(HAND), &aim(HAND, yaw, 0.0), Some([0.0, 0.0, 1.0])).is_some());
        assert!(drive(&mut arc, 0.5, |_| (HAND, yaw, 0.0)).is_empty());
        let focus = card(&arc, Entry::Item(2));
        assert!((focus.at[0] - (HAND[0] + 0.11)).abs() < 1e-9 && (focus.at[2] - HAND[2]).abs() < 1e-9, "along +X: {focus:?}");
        assert!(near(focus.axes[0], [0.0, 0.0, 1.0], 1e-12) && near(focus.axes[2], [-1.0, 0.0, 0.0], 1e-12), "facing back along −X: {focus:?}");
        let right = hand([0.0, 0.0, 0.06]);
        let mut changes = drive(&mut arc, 0.5, |t| (mix3(HAND, right, t), yaw, 0.0));
        changes.extend(drive(&mut arc, 0.5, |_| (right, yaw, 0.0)));
        assert_eq!(changes, vec![Entry::Item(3), Entry::Item(4)]);
        assert!(card(&arc, Entry::Item(4)).at[2] > card(&arc, Entry::Item(3)).at[2], "the higher indices toward +Z");
    }

    /// Moving the hand to the right hovers the items to the right, one tick each, and stays on the
    /// last past the end; moving left goes back down to the first. Staying put ticks nothing. The
    /// row slides the other way, so the hovered item comes in front of the hand.
    #[test]
    fn moving_the_hand_sideways_hovers_the_neighbours_with_a_tick_for_each() {
        let mut arc = opened(across());
        still(&mut arc, HAND, 0.5);
        let right = hand([0.06, 0.0, 0.0]);
        assert_eq!(glide(&mut arc, HAND, right, 0.5), vec![Entry::Item(3), Entry::Item(4)]);
        assert!(still(&mut arc, right, 0.5).is_empty());
        let left = hand([-0.06, 0.0, 0.0]);
        assert_eq!(glide(&mut arc, right, left, 1.0), vec![Entry::Item(3), Entry::Item(2), Entry::Item(1), Entry::Item(0)]);
        assert!(still(&mut arc, left, 0.5).is_empty());

        // A third of a spacing to the right: the row has slid two thirds the other way, and the
        // next item stands in front of the hand.
        let mut arc = opened(across());
        let by = hand([SPACING / 3.0, 0.0, 0.0]);
        assert_eq!(glide(&mut arc, HAND, by, 0.3), vec![Entry::Item(3)]);
        still(&mut arc, by, 1.0);
        let next = card(&arc, Entry::Item(3));
        assert!((next.at[0] - by[0]).abs() < 1e-4, "in front of the hand: {next:?}");
        assert!(card(&arc, Entry::Item(2)).at[0] < HAND[0] - 0.04, "the focus has slid to the left");
    }

    /// A straight row stands every card on one line facing the same way, a spacing apart, and
    /// hovers the same items as the arc does.
    #[test]
    fn a_straight_row_behaves_the_same() {
        let mut arc = opened(Settings { curve: 0.0, ..across() });
        still(&mut arc, HAND, 0.5);
        let cards = arc.cards();
        for (i, c) in cards.iter().enumerate().filter(|(_, c)| c.entry != Entry::Item(2)) {
            assert!((c.at[2] - (HAND[2] - 0.11)).abs() < 1e-12 && near(c.axes[2], [0.0, 0.0, 1.0], 0.0), "{i}: {c:?}");
        }
        assert!((card(&arc, Entry::Item(4)).at[0] - card(&arc, Entry::Item(3)).at[0] - SPACING).abs() < 1e-12);
        let right = hand([0.06, 0.0, 0.0]);
        assert_eq!(glide(&mut arc, HAND, right, 0.5), vec![Entry::Item(3), Entry::Item(4)]);
        assert_eq!(glide(&mut arc, right, hand([-0.06, 0.0, 0.0]), 1.0), vec![Entry::Item(3), Entry::Item(2), Entry::Item(1), Entry::Item(0)]);
    }

    /// Lifting the hand opens the up column over the hovered item, picking the entry level with
    /// the hand, a tick for each; the item moves down with its column. Lifting past the last
    /// entry changes nothing: the column stops with its last entry level. Moving sideways goes to
    /// the neighbour's column.
    #[test]
    fn lifting_the_hand_opens_the_up_column_on_the_entry_level_with_it() {
        let mut arc = opened(across());
        still(&mut arc, HAND, 0.5);
        let lifted = hand([0.0, level_with(1), 0.0]);
        assert_eq!(glide(&mut arc, HAND, lifted, 0.5), vec![Column { item: 2, up: true, index: 0 }, Column { item: 2, up: true, index: 1 }]);
        still(&mut arc, lifted, 0.5);
        let picked = card(&arc, Column { item: 2, up: true, index: 1 });
        assert!((picked.at[1] - lifted[1]).abs() < COLUMN_BOB + BOB + 1e-4, "level with the hand: {picked:?}");
        assert!((picked.scale - COLUMN_GROWTH * COLUMN_CARD_SIZE / CARD_SIZE).abs() < 1e-3 && (picked.spin - 25.0_f64.to_radians()).abs() < 1e-12);
        let item = card(&arc, Entry::Item(2));
        let slid = -2.0 * (level_with(1) - 0.014);
        assert!((item.at[1] - (HAND[1] + HOVER_RISE + slid)).abs() < BOB + 1e-4, "the item moves with its column: {item:?}");
        assert!(arc.cards().iter().all(|c| !matches!(c.entry, Column { up: false, .. })), "no down column");

        // Past the last entry the column stands still and keeps it picked.
        let top = hand([0.0, level_with(2) + 0.01, 0.0]);
        assert_eq!(glide(&mut arc, lifted, top, 0.3), vec![Column { item: 2, up: true, index: 2 }]);
        let last = card(&arc, Column { item: 2, up: true, index: 2 }).at[1];
        assert!((last - (HAND[1] + level_with(2))).abs() < COLUMN_BOB + BOB + 1e-4, "stopped with the last entry level: {last}");
        let far = hand([0.0, 0.3, 0.0]);
        assert!(glide(&mut arc, top, far, 0.5).is_empty(), "lifting further changes nothing");
        let still_last = card(&arc, Column { item: 2, up: true, index: 2 }).at[1];
        assert!((still_last - last).abs() < 2.0 * (COLUMN_BOB + BOB), "{last} then {still_last}");

        // Sideways at the same height: the neighbour's column, the same entry.
        let mut arc = opened(across());
        glide(&mut arc, HAND, lifted, 0.5);
        assert_eq!(glide(&mut arc, lifted, add(lifted, [SPACING / 3.0, 0.0, 0.0]), 0.3), vec![Column { item: 3, up: true, index: 1 }]);
    }

    /// Tilting the controller up opens the up column with the hand still, a tilt pointing like a
    /// lift; a wobble under 4° does nothing; tilting down opens the down column.
    #[test]
    fn tilting_alone_opens_the_column() {
        let mut arc = opened(across());
        let tilt = |arc: &mut ToolArc, from: f64, to: f64| {
            let mut changes = drive(arc, 0.4, |t| (HAND, 0.0, mix(from, to, t).to_radians()));
            changes.extend(drive(arc, 0.5, |_| (HAND, 0.0, to.to_radians())));
            changes
        };
        assert!(tilt(&mut arc, 0.0, 3.9).is_empty(), "a wobble");
        // 8°: 4° past the wobble, pointing 1.5 × 11 cm × tan 4° = 1.2 cm up: under the raise.
        assert!(tilt(&mut arc, 3.9, 8.0).is_empty());
        // 20°: 4.7 cm up, between the first and second entries' lines, past the keep band.
        assert_eq!(tilt(&mut arc, 8.0, 20.0), vec![Column { item: 2, up: true, index: 0 }, Column { item: 2, up: true, index: 1 }]);
        assert_eq!(tilt(&mut arc, 20.0, 0.0).last(), Some(&Entry::Item(2)), "back level, the column closes");
        assert_eq!(tilt(&mut arc, 0.0, -20.0), vec![Column { item: 2, up: false, index: 0 }, Column { item: 2, up: false, index: 1 }]);
    }

    /// Tilt counts from where the controller pointed as the arc opened, not from level: opened
    /// pointing 30° down, the row stands on its ray (9.5 cm out, 5.5 cm down) and holding it
    /// there opens nothing; tilting up to 5° down (21° past the wobble, the pointer 1.5 × tan 21°
    /// up from 30° down: level) passes the row 5.5 cm higher and opens the up column to its second
    /// entry, as tilting from level to 20° up (4.7 cm) does.
    #[test]
    fn tilt_counts_from_where_the_controller_pointed_at_opening() {
        let mut arc = ToolArc::new(items(5, 3, 3), 2, across());
        assert!(arc.open(&grip(HAND), &aim(HAND, 0.0, (-30.0_f64).to_radians()), None).is_some());
        assert!(sweep(&mut arc, (HAND, -30.0), (HAND, -30.0)).is_empty(), "held where it opened: no column, no tick");
        assert_eq!(arc.hovered(), Some(Entry::Item(2)));
        let focus = card(&arc, Entry::Item(2));
        let (s, c) = (-30.0_f64).to_radians().sin_cos();
        assert!((focus.at[0] - HAND[0]).abs() < 1e-9 && (focus.at[2] - (HAND[2] - 0.11 * c)).abs() < 1e-9, "on the ray: {focus:?}");
        assert!((focus.at[1] - (HAND[1] + 0.11 * s + HOVER_RISE)).abs() < BOB + 1e-4, "on the ray: {focus:?}");
        let pitched = sweep(&mut arc, (HAND, -30.0), (HAND, -5.0));

        let mut level = opened(across());
        let from_level = sweep(&mut level, (HAND, 0.0), (HAND, 20.0));
        assert_eq!(from_level, vec![Column { item: 2, up: true, index: 0 }, Column { item: 2, up: true, index: 1 }]);
        assert_eq!(pitched, from_level);
    }

    /// The rise is the lift and the tilt's pointing added up. 0.8 cm of lift and 8° of tilt each
    /// fall short of the 1.4 cm raise, but together they open the column, in either order; 3.5 cm
    /// and 16° each reach only the first entry, but together the third.
    #[test]
    fn lift_and_tilt_add_up() {
        let low = hand([0.0, 0.008, 0.0]);
        let first = vec![Column { item: 2, up: true, index: 0 }];
        let mut arc = opened(across());
        assert!(sweep(&mut arc, (HAND, 0.0), (low, 0.0)).is_empty(), "0.8 cm alone");
        assert_eq!(sweep(&mut arc, (low, 0.0), (low, 8.0)), first, "then 8° with it");
        let mut arc = opened(across());
        assert!(sweep(&mut arc, (HAND, 0.0), (HAND, 8.0)).is_empty(), "8° alone");
        assert_eq!(sweep(&mut arc, (HAND, 8.0), (low, 8.0)), first, "then 0.8 cm with it");

        let high = hand([0.0, 0.035, 0.0]);
        let mut lift = opened(across());
        assert_eq!(sweep(&mut lift, (HAND, 0.0), (high, 0.0)), first, "3.5 cm alone");
        let mut tilt = opened(across());
        assert_eq!(sweep(&mut tilt, (HAND, 0.0), (HAND, 16.0)), first, "16° alone");
        sweep(&mut lift, (high, 0.0), (high, 16.0));
        assert_eq!(lift.hovered(), Some(Column { item: 2, up: true, index: 2 }), "both");
    }

    /// A tilt counts 70° past the wobble at most: opened pointing 50° down and tilted all the
    /// way to 50° up, the hand points to the top of the up column rather than flipping over to
    /// the down one.
    #[test]
    fn a_tilt_counts_seventy_degrees_at_most() {
        let mut arc = ToolArc::new(items(5, 3, 3), 2, across());
        assert!(arc.open(&grip(HAND), &aim(HAND, 0.0, (-50.0_f64).to_radians()), None).is_some());
        assert!(sweep(&mut arc, (HAND, -50.0), (HAND, -50.0)).is_empty());
        let changes = sweep(&mut arc, (HAND, -50.0), (HAND, 50.0));
        assert!(changes.iter().all(|e| matches!(e, Column { item: 2, up: true, .. })), "{changes:?}");
        assert_eq!(arc.hovered(), Some(Column { item: 2, up: true, index: 2 }));
    }

    /// A column closes only once the hand comes back within the margin below the raise (0.7 cm
    /// from the opening height), and reopens only past the raise.
    #[test]
    fn coming_back_within_the_hysteresis_closes_the_column() {
        let mut arc = opened(across());
        let up = |cm: f64| hand([0.0, cm / 100.0, 0.0]);
        assert_eq!(glide(&mut arc, HAND, up(3.0), 0.3), vec![Column { item: 2, up: true, index: 0 }]);
        assert!(glide(&mut arc, up(3.0), up(0.9), 0.3).is_empty(), "below the raise, above the margin: still open");
        assert_eq!(glide(&mut arc, up(0.9), up(0.5), 0.3), vec![Entry::Item(2)]);
        assert!(glide(&mut arc, up(0.5), up(1.2), 0.3).is_empty(), "under the raise: stays shut");
        assert_eq!(glide(&mut arc, up(1.2), up(2.0), 0.3), vec![Column { item: 2, up: true, index: 0 }]);
    }

    /// The down column closes the same way, mirrored: only once the hand comes back up within
    /// the margin above the lowered raise (0.7 cm under the opening height), and it reopens
    /// only past the raise.
    #[test]
    fn coming_back_within_the_hysteresis_closes_the_down_column() {
        let mut arc = opened(across());
        let down = |cm: f64| hand([0.0, -cm / 100.0, 0.0]);
        assert_eq!(glide(&mut arc, HAND, down(3.0), 0.3), vec![Column { item: 2, up: false, index: 0 }]);
        assert!(glide(&mut arc, down(3.0), down(0.9), 0.3).is_empty(), "above the raise, below the margin: still open");
        assert_eq!(glide(&mut arc, down(0.9), down(0.5), 0.3), vec![Entry::Item(2)]);
        assert!(glide(&mut arc, down(0.5), down(1.2), 0.3).is_empty(), "above the raise: stays shut");
        assert_eq!(glide(&mut arc, down(1.2), down(2.0), 0.3), vec![Column { item: 2, up: false, index: 0 }]);
    }

    /// Lowering the hand opens the down column under the item, its entries counting downward,
    /// the one level with the hand picked.
    #[test]
    fn lowering_the_hand_opens_the_down_column() {
        let mut arc = opened(across());
        let lowered = hand([0.0, -level_with(1), 0.0]);
        assert_eq!(glide(&mut arc, HAND, lowered, 0.5), vec![Column { item: 2, up: false, index: 0 }, Column { item: 2, up: false, index: 1 }]);
        let picked = card(&arc, Column { item: 2, up: false, index: 1 });
        assert!((picked.at[1] - lowered[1]).abs() < COLUMN_BOB + BOB + 1e-4, "{picked:?}");
        let first = card(&arc, Column { item: 2, up: false, index: 0 });
        assert!(first.at[1] > picked.at[1] && picked.at[1] < HAND[1], "counting down from the row");
    }

    /// The picked entry stays picked until the hand points 0.6 of a spacing past it, either way.
    #[test]
    fn the_picked_entry_holds_within_the_keep_band() {
        let mut arc = opened(across());
        // The hand at `jf` entries up the column: `jf` 0 level with the first.
        let at = |jf: f64| hand([0.0, (HOVER_RISE + COLUMN_SPACING * (jf + 1.0) + 2.0 * 0.014) / 3.0, 0.0]);
        assert_eq!(glide(&mut arc, HAND, at(0.0), 0.3), vec![Column { item: 2, up: true, index: 0 }]);
        assert!(glide(&mut arc, at(0.0), at(0.55), 0.3).is_empty(), "past halfway, inside the band");
        assert_eq!(glide(&mut arc, at(0.55), at(0.65), 0.3), vec![Column { item: 2, up: true, index: 1 }]);
        assert!(glide(&mut arc, at(0.65), at(0.45), 0.3).is_empty(), "back past halfway, inside the band");
        assert_eq!(glide(&mut arc, at(0.45), at(0.35), 0.3), vec![Column { item: 2, up: true, index: 0 }]);
    }

    /// The picked entry is one for the whole open column: moving sideways onto a neighbour's
    /// column at the same height keeps it within the band rather than jumping to the nearest,
    /// and a neighbour with fewer entries holds it to its last.
    #[test]
    fn the_picked_entry_holds_within_the_keep_band_onto_a_neighbour() {
        let mut layout = items(5, 3, 3);
        layout[1].up.truncate(1);
        let open = || {
            let mut arc = ToolArc::new(layout.clone(), 2, across());
            assert!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None).is_some());
            arc
        };
        let at = |jf: f64| hand([0.0, (HOVER_RISE + COLUMN_SPACING * (jf + 1.0) + 2.0 * 0.014) / 3.0, 0.0]);
        let mut arc = open();
        assert_eq!(glide(&mut arc, HAND, at(0.0), 0.3), vec![Column { item: 2, up: true, index: 0 }]);
        assert!(glide(&mut arc, at(0.0), at(0.55), 0.3).is_empty(), "past halfway, inside the band");
        let right = add(at(0.55), [SPACING / 3.0, 0.0, 0.0]);
        assert_eq!(glide(&mut arc, at(0.55), right, 0.3), vec![Column { item: 3, up: true, index: 0 }], "kept, not the nearest");

        let mut arc = open();
        glide(&mut arc, HAND, at(2.0), 0.5);
        assert_eq!(arc.hovered(), Some(Column { item: 2, up: true, index: 2 }));
        glide(&mut arc, at(2.0), add(at(2.0), [-SPACING / 3.0, 0.0, 0.0]), 0.3);
        assert_eq!(arc.hovered(), Some(Column { item: 1, up: true, index: 0 }), "held to the neighbour's only entry");
    }

    /// Letting go takes the hovered item with its pulse; its card flies to the cursor shrinking
    /// to 15% as the others shrink away where they stand, the hand moving them no more, all gone
    /// after 0.16 s.
    #[test]
    fn letting_go_picks_the_hovered_item_and_closes_in_its_time() {
        let mut arc = opened(across());
        still(&mut arc, HAND, 0.5);
        let cursor = hand([0.0, -0.05, -0.15]);
        let start = card(&arc, Entry::Item(2));
        assert_eq!(arc.close(cursor), (Some(Entry::Item(2)), Some(ITEM_PULSE)));
        assert!(!arc.is_open() && arc.visible() && arc.hovered().is_none());
        assert_eq!(arc.close(cursor), (None, None), "only once");
        let others: Vec<Card> = arc.cards().into_iter().filter(|c| c.entry != Entry::Item(2)).collect();
        assert_eq!(others.len(), 4);

        // Halfway through the time, the hand moving all the while: no ticks, and the hand counts
        // for nothing, so the cards shrinking away stay where they were as it let go.
        let away = hand([0.1, 0.1, 0.0]);
        assert_eq!(arc.update(0.08, &grip(away), &aim(away, 0.0, 0.0)), None);
        for before in &others {
            let after = card(&arc, before.entry);
            let (across, height) = (near([after.at[0], 0.0, after.at[2]], [before.at[0], 0.0, before.at[2]], 1e-12), after.at[1] - before.at[1]);
            assert!(across && height.abs() <= 2.0 * BOB * before.hover + 1e-12 && after.axes == before.axes, "{before:?} then {after:?}");
        }
        let flying = card(&arc, Entry::Item(2));
        assert!(near(flying.at, mix3(start.at, cursor, 0.5), 1e-12), "{flying:?}");
        assert!((flying.scale - start.scale * (1.0 - 0.85 * 0.5)).abs() < 1e-12);
        assert!(near(flying.axes[2], start.axes[2], 0.0));
        assert!((card(&arc, Entry::Item(1)).scale - 0.5).abs() < 1e-12, "the others half gone");

        arc.update(0.07, &grip(away), &aim(away, 0.0, 0.0));
        assert!(arc.visible());
        let landing = card(&arc, Entry::Item(2));
        assert!(length(sub(landing.at, cursor)) < 0.02 * length(sub(start.at, cursor)) && landing.scale < 0.25 * start.scale);
        assert!(arc.cards().iter().all(|c| c.entry == Entry::Item(2) || c.scale < 0.02), "the others nearly gone");
        assert_eq!(arc.update(0.02, &grip(away), &aim(away, 0.0, 0.0)), None);
        assert!(!arc.visible() && arc.cards().is_empty());
        assert_eq!(arc.update(FRAME, &grip(HAND), &aim(HAND, 0.0, 0.0)), None);
        assert_eq!(arc.close(cursor), (None, None));
    }

    /// Letting go on a column entry takes it with its own pulse, and its card is the one that
    /// flies; a cursor that is no place shrinks it where it is.
    #[test]
    fn letting_go_on_a_column_entry_picks_it() {
        let mut arc = opened(across());
        let lifted = hand([0.0, level_with(1), 0.0]);
        glide(&mut arc, HAND, lifted, 0.5);
        let entry = Column { item: 2, up: true, index: 1 };
        let start = card(&arc, entry);
        assert_eq!(arc.close([f64::NAN, 0.0, 0.0]), (Some(entry), Some(COLUMN_PULSE)));
        arc.update(0.08, &grip(lifted), &aim(lifted, 0.0, 0.0));
        let flying = card(&arc, entry);
        assert!(near(flying.at, start.at, 1e-12) && flying.scale < start.scale, "{flying:?}");
        let rest: Vec<Card> = arc.cards().into_iter().filter(|c| matches!(c.entry, Column { .. }) && c.entry != entry).collect();
        assert!(rest.iter().all(|c| c.scale < start.scale * 0.6), "the rest of the column shrinks: {rest:?}");
        arc.update(0.09, &grip(lifted), &aim(lifted, 0.0, 0.0));
        assert!(!arc.visible());
    }

    /// Opening again after use starts afresh, whether the last closing has finished or not: on
    /// the focus straight in front of the hand, with no column and nothing left of the last use,
    /// and no tick while the hand stays, however far the last use slid and lifted.
    #[test]
    fn opening_again_starts_afresh() {
        for wait in [0.2, 0.08] {
            let mut arc = opened(across());
            let right = hand([0.06, 0.0, 0.0]);
            glide(&mut arc, HAND, right, 0.5);
            let lifted = add(right, [0.0, level_with(1), 0.0]);
            glide(&mut arc, right, lifted, 0.5);
            let entry = Column { item: 4, up: true, index: 1 };
            assert_eq!(arc.close(HAND).0, Some(entry));
            arc.update(wait, &grip(lifted), &aim(lifted, 0.0, 0.0));
            assert_eq!(arc.visible(), wait < CLOSE_TIME);

            assert_eq!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None), Some(OPEN_PULSE));
            assert_eq!(arc.hovered(), Some(Entry::Item(2)));
            assert!(arc.cards().is_empty(), "nothing left of the last use: {:?}", arc.cards());
            assert!(still(&mut arc, HAND, 0.5).is_empty(), "no tick while the hand stays");
            assert_eq!(arc.hovered(), Some(Entry::Item(2)));
            let focus = card(&arc, Entry::Item(2));
            assert!((focus.at[0] - HAND[0]).abs() < 1e-9 && (focus.at[2] - (HAND[2] - 0.11)).abs() < 1e-9, "{wait}: {focus:?}");
            assert!(arc.cards().iter().all(|c| matches!(c.entry, Entry::Item(_))), "no column cards");
        }
    }

    /// The cards pop in from the focus outwards, each a little after its neighbour nearer it,
    /// overshooting a little before they settle at their size.
    #[test]
    fn cards_pop_in_from_the_middle_outwards() {
        let mut arc = ToolArc::new(items(5, 3, 3), 2, across());
        arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None);
        assert!(arc.cards().is_empty(), "nothing drawn before the first frame");
        let size = |arc: &ToolArc, i: usize| arc.cards().iter().find(|c| c.entry == Entry::Item(i)).map(|c| c.scale);
        arc.update(0.03, &grip(HAND), &aim(HAND, 0.0, 0.0));
        let (middle, left, right) = (size(&arc, 2).unwrap(), size(&arc, 1).unwrap(), size(&arc, 3).unwrap());
        assert!(middle > left && left == right && left > 0.0, "{middle} {left} {right}");
        assert_eq!((size(&arc, 0), size(&arc, 4)), (None, None), "the ends wait their turn");
        let mut most: f64 = 0.0;
        for _ in 0..40 {
            arc.update(FRAME, &grip(HAND), &aim(HAND, 0.0, 0.0));
            most = most.max(size(&arc, 0).unwrap_or(0.0));
        }
        assert!(most > 1.08 && most < 1.11, "a pop past its size: {most}");
        assert_eq!(size(&arc, 0), Some(1.0));

        // Opened on the first item, they come in from the left end.
        let mut arc = ToolArc::new(items(5, 3, 3), 0, across());
        arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None);
        arc.update(0.03, &grip(HAND), &aim(HAND, 0.0, 0.0));
        assert!(size(&arc, 0).is_some() && size(&arc, 1).is_some() && size(&arc, 2).is_none());
    }

    /// A column opens entry by entry from the row out, each popping in a little after the one
    /// nearer the row. Closing, it shrinks without a pop and sinks toward the row as it fades:
    /// 0.08 s after the hand comes back within the margin it is half gone and 1.5 cm down.
    #[test]
    fn a_column_pops_open_from_the_row_out_and_sinks_as_it_closes() {
        let rest = COLUMN_CARD_SIZE / CARD_SIZE;
        let spread = 1.0 + 2.0 * COLUMN_STAGGER;
        let mut arc = opened(across());
        still(&mut arc, HAND, 0.5);
        let lifted = hand([0.0, level_with(0), 0.0]);
        for n in 1..=8 {
            still(&mut arc, lifted, FRAME);
            assert_eq!(arc.hovered(), Some(Column { item: 2, up: true, index: 0 }));
            let appear = n as f64 * FRAME / OPEN_TIME;
            let column = column_cards(&arc, 2, true);
            // How far each entry has grown, its hover aside.
            let grown: Vec<f64> = (0..3)
                .map(|j| column.iter().find(|(i, _)| *i == j).map_or(0.0, |(_, c)| c.scale / mix(1.0, COLUMN_GROWTH, c.hover) / rest))
                .collect();
            for (j, &g) in grown.iter().enumerate() {
                let wanted = ease_out_back((appear * spread - COLUMN_STAGGER * j as f64).clamp(0.0, 1.0));
                assert!((g - wanted).abs() < 1e-9, "frame {n}, entry {j}: {g} for {wanted}");
            }
            assert!(grown[0] > 0.0 && grown[0] >= grown[1] && grown[1] >= grown[2], "the nearest the row first: frame {n}, {grown:?}");
            assert_eq!((grown[1] > 0.0, grown[2] > 0.0), (n >= 3, n >= 5), "each a little after the one before: frame {n}, {grown:?}");
        }

        let mut arc = opened(across());
        let up = |cm: f64| hand([0.0, cm / 100.0, 0.0]);
        glide(&mut arc, HAND, up(3.0), 0.3);
        glide(&mut arc, up(3.0), up(0.9), 0.3);
        assert_eq!(arc.hovered(), Some(Column { item: 2, up: true, index: 0 }));
        assert_eq!(still(&mut arc, up(0.5), FRAME), vec![Entry::Item(2)], "closed");
        assert_eq!(arc.update(0.08 - FRAME, &grip(up(0.5)), &aim(up(0.5), 0.0, 0.0)), None);
        let bob = arc.clock * BOB_SPEED;
        let column = column_cards(&arc, 2, true);
        assert_eq!(column.len(), 3);
        for (j, c) in column {
            let j = j as f64;
            let grow = (0.5 * spread - COLUMN_STAGGER * j).clamp(0.0, 1.0);
            assert!((c.scale - grow * mix(1.0, COLUMN_GROWTH, c.hover) * rest).abs() < 1e-9, "shrinking without a pop: {c:?}");
            let height = HOVER_RISE + COLUMN_SPACING * (j + 1.0) - 0.5 * COLUMN_SINK + (bob + j).sin() * (COLUMN_BOB + BOB * c.hover);
            assert!((c.at[1] - (HAND[1] + height)).abs() < 1e-4, "sunk 1.5 cm toward the row: {c:?}");
        }
    }

    /// A column that closes slides back toward the row with its item as it fades, instead of
    /// staying slid down while the item rises away from it; one taken up again while it still
    /// shows goes back onto the row's slide with its item, not in a jump.
    #[test]
    fn a_closing_column_slides_back_with_its_item() {
        let lifted = hand([0.0, level_with(1), 0.0]);
        let mut arc = opened(across());
        glide(&mut arc, HAND, lifted, 0.5);
        let slid = arc.row.column_shift;
        assert!(slid < -0.07, "{slid}");
        assert!(moves_with_its_item(&arc, 2, true) == 3);
        // Dropped back to the row in one frame: the column closes with all its slide in it.
        assert_eq!(still(&mut arc, HAND, FRAME), vec![Entry::Item(2)]);
        let mut checked = moves_with_its_item(&arc, 2, true);
        for _ in 0..10 {
            still(&mut arc, HAND, FRAME);
            checked += moves_with_its_item(&arc, 2, true);
        }
        assert!(checked > 10, "{checked}");
        assert!(arc.motion[2].up.shift > 0.25 * slid && arc.motion[2].drop > 0.25 * slid, "both most of the way back: {:?}", arc.motion[2]);

        // Over to the neighbour and straight back.
        let mut arc = opened(across());
        glide(&mut arc, HAND, lifted, 0.5);
        let beside = add(lifted, [SPACING / 3.0, 0.0, 0.0]);
        let (mut over, mut back) = (false, None);
        for f in 1..=60 {
            let t = f as f64 / 12.0;
            let at = if t <= 1.0 { mix3(lifted, beside, t) } else { mix3(beside, lifted, (t - 1.0).min(1.0)) };
            still(&mut arc, at, FRAME);
            match arc.hovered() {
                Some(Column { item: 3, .. }) => over = true,
                Some(Column { item: 2, .. }) if over && back.is_none() => back = Some(arc.motion[2].up.appear),
                _ => {}
            }
            moves_with_its_item(&arc, 2, true);
        }
        assert!(over, "went over to the neighbour");
        assert!(back.is_some_and(|appear| appear > 0.2), "taken up again while it still showed: {back:?}");
        assert_eq!(arc.hovered(), Some(Column { item: 2, up: true, index: 1 }));
        assert!(moves_with_its_item(&arc, 2, true) == 3);
    }

    /// A column stands over its own item: every card of it shares the item's place across the
    /// room and its facing, turned the fixed three-quarter turn about its up, also on a
    /// neighbour away from the arc's middle and while closing.
    #[test]
    fn a_column_stands_over_its_own_item_facing_as_it_does() {
        let mut arc = opened(across());
        let lifted = hand([0.0, level_with(1), 0.0]);
        glide(&mut arc, HAND, lifted, 0.5);
        let beside = add(lifted, [SPACING / 3.0, 0.0, 0.0]);
        let mut seen = [0; 5];
        for f in 1..=60 {
            still(&mut arc, mix3(lifted, beside, (f as f64 / 27.0).min(1.0)), FRAME);
            let cards = arc.cards();
            for c in &cards {
                if let Column { item, .. } = c.entry {
                    let owner = card(&arc, Entry::Item(item));
                    assert!((c.at[0] - owner.at[0]).abs() < 1e-12 && (c.at[2] - owner.at[2]).abs() < 1e-12, "{c:?} over {owner:?}");
                    assert!(c.axes == owner.axes && (c.spin - COLUMN_TURN_DEGREES.to_radians()).abs() < 1e-12, "{c:?} facing as {owner:?}");
                    seen[item] += 1;
                }
            }
        }
        assert!(seen[2] > 0 && seen[3] > 0 && seen[0] + seen[1] + seen[4] == 0, "{seen:?}");
        assert_eq!(arc.hovered(), Some(Column { item: 3, up: true, index: 1 }));
        let item = card(&arc, Entry::Item(3));
        assert!((item.at[0] - beside[0]).abs() < 1e-3 && item.axes[0][2].abs() > 0.01, "in front of the hand, turned along the arc: {item:?}");
    }

    /// The hovered card grows to 1.2, rises 1.2 cm, bobs 4 mm either way and swings about its up
    /// 10° either way and back in 2.5 s (never turning round); the others stay still.
    #[test]
    fn the_hovered_card_grows_rises_bobs_and_swings() {
        let mut arc = opened(across());
        still(&mut arc, HAND, 1.0);
        let swing = 10.0_f64.to_radians();
        let (mut least, mut most) = (f64::MAX, f64::MIN);
        for _ in 0..(SWING_PERIOD / FRAME).ceil() as usize {
            still(&mut arc, HAND, FRAME);
            let spin = card(&arc, Entry::Item(2)).spin;
            assert!(spin.abs() <= swing + 1e-9, "{spin}");
            (least, most) = (least.min(spin), most.max(spin));
        }
        assert!((most - swing).abs() < 1e-3 && (least + swing).abs() < 1e-3, "{least} {most}");
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for _ in 0..(2.0 * PI / BOB_SPEED / FRAME).ceil() as usize {
            still(&mut arc, HAND, FRAME);
            let y = card(&arc, Entry::Item(2)).at[1] - HAND[1] - HOVER_RISE;
            (low, high) = (low.min(y), high.max(y));
        }
        assert!((high - BOB).abs() < 1e-4 && (low + BOB).abs() < 1e-4, "{low} {high}");
        let other = card(&arc, Entry::Item(1));
        assert_eq!((other.spin, other.scale, other.at[1]), (0.0, 1.0, HAND[1]));
    }

    /// The hand moving across the row, 3 cm either side of `at` twice over a second, pointing
    /// `yaw` degrees left, then held at `at` half a second.
    fn wiggle(arc: &mut ToolArc, at: [f64; 3], yaw: f64) {
        drive(arc, 1.0, |t| (add(at, [0.03 * (2.0 * TAU * t).sin(), 0.0, 0.0]), yaw.to_radians(), 0.0));
        drive(arc, 0.5, |_| (at, yaw.to_radians(), 0.0));
    }

    /// The row follows the hand in and out, up to the follow, only while the hand moves across
    /// it (faster sideways than up or down): going straight in leaves it where it is, at the row
    /// as with a column open, and moving across then brings it along.
    #[test]
    fn the_row_follows_in_and_out_only_while_moving_across() {
        let mut arc = opened(across());
        let ahead = hand([0.0, 0.0, -0.03]);
        glide(&mut arc, HAND, ahead, 0.3);
        assert!(arc.row.depth.abs() < 1e-9, "held going straight in: {}", arc.row.depth);
        wiggle(&mut arc, ahead, 0.0);
        assert!((arc.row.depth - 0.03).abs() < 2e-3, "followed moving across: {}", arc.row.depth);
        assert!((card(&arc, Entry::Item(2)).at[2] - (HAND[2] - 0.11 - arc.row.depth)).abs() < 1e-4);
        let far = hand([0.0, 0.0, -0.2]);
        glide(&mut arc, ahead, far, 0.3);
        wiggle(&mut arc, far, 0.0);
        assert!((arc.row.depth - 0.06).abs() < 2e-3, "held to the follow: {}", arc.row.depth);

        let mut arc = opened(across());
        let up = hand([0.0, 0.05, 0.0]);
        glide(&mut arc, HAND, up, 0.3);
        assert!(matches!(arc.hovered(), Some(Column { up: true, .. })));
        let up_in = add(up, [0.0, 0.0, -0.04]);
        glide(&mut arc, up, up_in, 0.5);
        assert!(arc.row.depth.abs() < 1e-9, "held going in with a column open: {}", arc.row.depth);
        drive(&mut arc, 1.0, |t| (add(up_in, [0.03 * (2.0 * TAU * t).sin(), 0.0, 0.0]), 0.0, 0.0));
        assert!((arc.row.depth - 0.04).abs() < 2e-3, "followed moving across: {}", arc.row.depth);
    }

    /// The row turns with the controller by 30% of its turn, at most 20°, only while the hand
    /// moves across it: turning the wrist with the hand still holds it (and points along it), at
    /// the row as with a column open.
    #[test]
    fn the_row_turns_with_the_controller_only_while_moving_across() {
        let turn = |arc: &mut ToolArc, at: [f64; 3], from: f64, to: f64| {
            drive(arc, 0.3, |t| (at, mix(from, to, t).to_radians(), 0.0));
            drive(arc, 1.0, |_| (at, to.to_radians(), 0.0));
        };
        let mut arc = opened(across());
        turn(&mut arc, HAND, 0.0, 20.0);
        assert!(arc.row.yaw.abs() < 1e-9, "held turning the wrist with the hand still: {}", arc.row.yaw);
        // The turn points instead: 16° past the wobble, 1.5 × 11 cm × tan 16° = 4.7 cm to the
        // left, the row slid twice that the other way: two spacings, the first item.
        assert_eq!(arc.hovered(), Some(Entry::Item(0)));
        wiggle(&mut arc, HAND, 20.0);
        assert!((arc.row.yaw.to_degrees() - 6.0).abs() < 0.1, "followed moving across: {}", arc.row.yaw.to_degrees());
        // The turn points from where the row has turned to: 14°, 10° past the wobble, 2.9 cm, 1.25
        // spacings to the left.
        assert_eq!(arc.hovered(), Some(Entry::Item(1)), "the row's turn takes its share off the pointing");
        let middle = arc.spot(0.0, arc.settings.tuned().radius);
        let (s, c) = arc.row.yaw.sin_cos();
        assert!(near(middle.1[2], [s, 0.0, c], 1e-12), "{middle:?}");

        let mut arc = opened(across());
        let up = hand([0.0, 0.05, 0.0]);
        glide(&mut arc, HAND, up, 0.3);
        turn(&mut arc, up, 0.0, 20.0);
        assert!(arc.row.yaw.abs() < 1e-9, "held with a column open: {}", arc.row.yaw);
        let sway = |arc: &mut ToolArc, yaw: f64| drive(arc, 1.0, |t| (add(up, [0.03 * (2.0 * TAU * t).sin(), 0.0, 0.0]), yaw.to_radians(), 0.0));
        sway(&mut arc, 20.0);
        assert!((arc.row.yaw.to_degrees() - 6.0).abs() < 0.1, "followed moving across: {}", arc.row.yaw.to_degrees());
        // Turned right round, the row turns 20° at most. (With the hand up a column: on the row,
        // pointing that far past its end closes the arc.)
        turn(&mut arc, up, 20.0, 90.0);
        sway(&mut arc, 90.0);
        sway(&mut arc, 90.0);
        assert!((arc.row.yaw.to_degrees() - 20.0).abs() < 0.01, "at most 20°: {}", arc.row.yaw.to_degrees());
        assert!(arc.is_open());
    }

    /// A frame that does not see the hand gives the next one no speed: a hand that comes back
    /// from a tracking gap a centimetre to the side has not moved across, so with a column open
    /// the row still holds its turn.
    #[test]
    fn a_tracking_gap_gives_the_hand_no_speed() {
        let up = hand([0.0, 0.05, 0.0]);
        let turned = 20.0_f64.to_radians();
        let level = aim(up, turned, 0.0);
        for (g, a) in [(grip([f64::NAN; 3]), level), (grip(hand([3.0, 0.0, 0.0])), level), (grip(up), Pose { orientation: [0.0; 4], ..level })] {
            let mut arc = opened(across());
            glide(&mut arc, HAND, up, 0.3);
            drive(&mut arc, 0.3, |t| (up, mix(0.0, turned, t), 0.0));
            drive(&mut arc, 0.5, |_| (up, turned, 0.0));
            let picked = arc.hovered();
            // The turn pointed two spacings to the left, to the first item's column.
            assert!(matches!(picked, Some(Column { item: 0, up: true, .. })) && arc.row.yaw.abs() < 1e-9, "{picked:?} {}", arc.row.yaw);
            for _ in 0..10 {
                assert_eq!(arc.update(FRAME, &g, &a), None);
            }
            let back = add(up, [0.01, 0.0, 0.0]);
            assert!(drive(&mut arc, 1.0, |_| (back, turned, 0.0)).is_empty());
            assert_eq!(arc.hovered(), picked);
            assert!(arc.row.yaw.abs() < 1e-9, "{g:?} {a:?}: the gap's move read as a fling, turning the row {}°", arc.row.yaw.to_degrees());
        }
    }

    /// With no items there is nothing to open; a focus past the end opens on the last item; a new
    /// layout closes an open arc.
    #[test]
    fn no_items_open_nothing_and_a_focus_past_the_end_is_the_last() {
        let mut arc = ToolArc::new(Vec::new(), 3, Settings::default());
        assert_eq!((arc.focus(), arc.items().len()), (0, 0));
        assert_eq!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None), None);
        assert!(!arc.visible() && arc.cards().is_empty() && arc.hovered().is_none());
        assert_eq!(arc.update(FRAME, &grip(HAND), &aim(HAND, 0.0, 0.0)), None);
        assert_eq!(arc.close(HAND), (None, None));

        let mut arc = ToolArc::new(items(3, 1, 1), 99, across());
        assert_eq!(arc.focus(), 2);
        arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None);
        assert_eq!(arc.hovered(), Some(Entry::Item(2)));
        arc.set_items(items(4, 0, 0), 50);
        assert!(!arc.visible() && arc.cards().is_empty());
        assert_eq!((arc.focus(), arc.items().len()), (3, 4));
        arc.set_items(Vec::new(), 0);
        assert_eq!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None), None);
    }

    /// Over an item with no entries the hand's lift opens nothing and letting go takes the item;
    /// a column with too many entries shows only [`MAX_COLUMN`] of them.
    #[test]
    fn empty_columns_open_nothing_and_long_ones_are_cut() {
        let mut arc = ToolArc::new(items(3, 0, 0), 1, across());
        arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None);
        assert!(glide(&mut arc, HAND, hand([0.0, 0.2, 0.0]), 0.3).is_empty());
        assert!(glide(&mut arc, hand([0.0, 0.2, 0.0]), hand([0.0, -0.2, 0.0]), 0.3).is_empty());
        assert!(arc.cards().iter().all(|c| matches!(c.entry, Entry::Item(_))));
        assert_eq!(arc.close(HAND), (Some(Entry::Item(1)), Some(ITEM_PULSE)));

        let mut long = items(1, 0, 0);
        long[0].up = (0..100).map(|j| j.to_string()).collect();
        let mut arc = ToolArc::new(long, 0, across());
        arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None);
        glide(&mut arc, HAND, hand([0.0, 1.0, 0.0]), 1.0);
        assert_eq!(arc.hovered(), Some(Column { item: 0, up: true, index: MAX_COLUMN - 1 }));
        let column: Vec<Card> = arc.cards().into_iter().filter(|c| matches!(c.entry, Column { .. })).collect();
        assert_eq!(column.len(), MAX_COLUMN);
        assert!(column.iter().all(|c| (c.scale - COLUMN_CARD_SIZE / CARD_SIZE * mix(1.0, COLUMN_GROWTH, c.hover)).abs() < 1e-9), "all grown in full");
    }

    /// Poses that are not tracked or not numbers open nothing, and while open they hold the row
    /// and the pick where they were.
    #[test]
    fn untracked_poses_open_nothing_and_hold_the_open_arc() {
        let mut arc = ToolArc::new(items(5, 3, 3), 2, across());
        let level = aim(HAND, 0.0, 0.0);
        for (g, a) in [
            (grip([f64::NAN; 3]), level),
            (grip([f64::INFINITY, 0.0, 0.0]), level),
            (grip([1e300, 1.0, 0.0]), level),
            (grip(HAND), Pose { orientation: [0.0; 4], ..level }),
            (grip(HAND), Pose { orientation: [f64::NAN, 0.0, 0.0, 1.0], ..level }),
            (grip(HAND), Pose { position: [f64::NAN; 3], ..level }),
        ] {
            assert_eq!(arc.open(&g, &a, None), None, "{g:?} {a:?}");
            assert!(!arc.visible());
        }

        let mut arc = opened(across());
        glide(&mut arc, HAND, hand([0.03, 0.0, 0.0]), 0.3);
        let (hovered, row) = (arc.hovered(), arc.row);
        for g in [grip([f64::NAN; 3]), grip(hand([3.0, 0.0, 0.0])), grip([-1e300, 0.0, 0.0])] {
            assert_eq!(arc.update(FRAME, &g, &level), None);
        }
        assert_eq!(arc.update(FRAME, &grip(HAND), &Pose { orientation: [0.0; 4], ..level }), None);
        assert_eq!((arc.hovered(), arc.row.shift, arc.row.hovered), (hovered, row.shift, row.hovered), "held");
    }

    /// The tick setting sets each tick's strength and length, 0 giving none and a strength out
    /// of range held to 0 to 1. A slide that is not a number slides as the default, twice the
    /// hand, and one below 0 as 0, the row staying put. The row's height and distance follow
    /// their settings up to their limits.
    #[test]
    fn the_settings_count_and_are_held_to_their_ranges() {
        let right = hand([0.06, 0.0, 0.0]);
        let slide_right = |arc: &mut ToolArc, tick: Option<Pulse>| {
            let mut changes = drive_ticking(arc, 0.5, tick, |t| (mix3(HAND, right, t), 0.0, 0.0));
            changes.extend(drive_ticking(arc, 0.5, tick, |_| (right, 0.0, 0.0)));
            changes
        };
        let full = Some(Pulse { amplitude: 1.0, seconds: 0.05 });
        for (strength, tick) in [(0.0, None), (-1.0, None), (1.0, full), (5.0, full), (0.6, Some(default_tick()))] {
            let mut arc = opened(Settings { tick: strength, ..across() });
            assert_eq!(slide_right(&mut arc, tick), vec![Entry::Item(3), Entry::Item(4)], "tick {strength}");
        }

        let mut stock = opened(across());
        let mut not_a_number = opened(Settings { slide: f64::NAN, ..across() });
        assert_eq!(slide_right(&mut not_a_number, Some(default_tick())), slide_right(&mut stock, Some(default_tick())));
        assert_eq!(not_a_number.cards(), stock.cards(), "a slide that is not a number slides as the default");
        let mut none = opened(Settings { slide: 0.0, ..across() });
        let mut below = opened(Settings { slide: -1.0, ..across() });
        for arc in [&mut none, &mut below] {
            assert_eq!(glide(arc, HAND, right, 0.5), vec![Entry::Item(3)], "only the next item comes under the hand");
            assert!((card(arc, Entry::Item(2)).at[0] - HAND[0]).abs() < 1e-12, "the row stays put");
        }
        assert_eq!(below.cards(), none.cards(), "a slide below 0 slides as 0");

        for (settings, up, forward) in [
            (Settings { row_up: 0.05, ..across() }, 0.05, 0.11),
            (Settings { row_up: 1.0, ..across() }, 0.3, 0.11),
            (Settings { row_up: -1.0, ..across() }, -0.3, 0.11),
            (Settings { row_forward: 0.2, ..across() }, 0.0, 0.2),
            (Settings { row_forward: 2.0, ..across() }, 0.0, 0.5),
        ] {
            let mut arc = opened(settings);
            assert!(still(&mut arc, HAND, 0.5).is_empty());
            let focus = card(&arc, Entry::Item(2));
            assert!((focus.at[0] - HAND[0]).abs() < 1e-9 && (focus.at[2] - (HAND[2] - forward)).abs() < 1e-9, "{settings:?}: {focus:?}");
            assert!((focus.at[1] - (HAND[1] + up + HOVER_RISE)).abs() <= BOB + 1e-4, "{settings:?}: {focus:?}");
            let beside = card(&arc, Entry::Item(1));
            assert!((beside.at[1] - (HAND[1] + up)).abs() < 1e-12, "{settings:?}: {beside:?}");
        }
    }

    /// Whatever numbers come in (frame times, poses, settings, a cursor), nothing panics and
    /// every card drawn is all numbers.
    #[test]
    fn hostile_input_never_panics_or_draws_a_number_that_is_not_one() {
        let dts = [FRAME, 0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, f64::MIN_POSITIVE, 1e-300, f64::MAX];
        let positions = [
            HAND,
            [f64::NAN; 3],
            [f64::INFINITY, 0.0, 0.0],
            [1e300; 3],
            [9.9e3, 1.0, -9.9e3],
            [0.0; 3],
            hand([1.9, 0.0, 0.0]),
            hand([0.0, 1.9, 0.0]),
        ];
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let orientations = [
            [0.0, 0.0, 0.0, 1.0],
            [0.0; 4],
            [f64::NAN; 4],
            [f64::INFINITY, 0.0, 0.0, 1.0],
            [1e200, 0.0, 0.0, 1.0],
            [h, 0.0, 0.0, h],
            [-h, 0.0, 0.0, h],
            [0.0, 1.0, 0.0, 0.0],
        ];
        let n = f64::NAN;
        let settings = [
            Settings::default(),
            Settings { curve: 0.0, ..Settings::default() },
            Settings {
                row_forward: n,
                row_up: n,
                angle_degrees: n,
                curve: n,
                slide: n,
                column_slide: n,
                raise_to_open: n,
                follow: n,
                turn_follow: n,
                tilt_gain: n,
                yaw_gain: n,
                wobble_degrees: n,
                tick: f32::NAN,
            },
            Settings {
                row_forward: 1e300,
                row_up: 1e300,
                angle_degrees: 1e300,
                curve: 1e300,
                slide: 1e300,
                column_slide: 1e300,
                raise_to_open: 1e300,
                follow: 1e300,
                turn_follow: 1e300,
                tilt_gain: 1e300,
                yaw_gain: 1e300,
                wobble_degrees: 1e300,
                tick: f32::MAX,
            },
            Settings {
                row_forward: -1.0,
                row_up: -1.0,
                angle_degrees: -1e9,
                curve: -1.0,
                slide: -1.0,
                column_slide: -1.0,
                raise_to_open: -1.0,
                follow: -1.0,
                turn_follow: -1.0,
                tilt_gain: -1.0,
                yaw_gain: -1.0,
                wobble_degrees: -1.0,
                tick: -1.0,
            },
            Settings { curve: f64::INFINITY, slide: f64::NEG_INFINITY, raise_to_open: 0.0, tick: f32::INFINITY, ..Settings::default() },
        ];
        let mut layout = items(4, 3, 0);
        layout[1].up.clear();
        layout[2].down = (0..20).map(|j| j.to_string()).collect();
        for s in settings {
            let mut arc = ToolArc::new(layout.clone(), 7, s);
            for (k, &dt) in dts.iter().enumerate() {
                assert!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None).is_some());
                for p in positions {
                    for o in orientations {
                        let pose = Pose { position: p, orientation: o };
                        if let Some(pulse) = arc.update(dt, &pose, &pose) {
                            assert!(pulse.amplitude.is_finite() && pulse.seconds.is_finite());
                        }
                        // And a sane frame in between, so the row moves from the hostile one.
                        arc.update(FRAME, &grip(hand([0.01 * k as f64, 0.02, 0.0])), &aim(HAND, 0.1, 0.2));
                        assert!(arc.cards().iter().all(card_finite), "{s:?} {dt} {p:?} {o:?}");
                        assert!(arc.pointer().is_none_or(finite), "{s:?} {dt} {p:?} {o:?}");
                    }
                }
                let fly_to = [[f64::NAN; 3], [f64::INFINITY; 3], [1e300; 3], HAND][k % 4];
                arc.close(fly_to);
                for dt in dts {
                    arc.update(dt, &grip(HAND), &aim(HAND, 0.0, 0.0));
                    assert!(arc.cards().iter().all(card_finite), "closing: {s:?} {dt}");
                }
            }
        }
    }

    /// A hand pushed through the row still points as if the row were 4 cm in front of it: 20 cm
    /// past it, a 20° tilt (16° past the wobble) points 1.5 × 4 cm × tan 16° = 1.7 cm up, past
    /// the raise, and a 10° one (0.6 cm) does not.
    #[test]
    fn a_hand_pushed_through_the_row_points_as_if_it_were_four_centimetres_away() {
        let through = hand([0.0, 0.0, -0.2]);
        let mut arc = opened(across());
        assert!(sweep(&mut arc, (HAND, 0.0), (through, 0.0)).is_empty());
        assert!(arc.row.depth.abs() < 1e-9, "going straight in moved nothing");
        assert!(sweep(&mut arc, (through, 0.0), (through, 10.0)).is_empty(), "0.6 cm: short of the raise");
        assert_eq!(sweep(&mut arc, (through, 10.0), (through, 20.0)), vec![Column { item: 2, up: true, index: 0 }]);
    }

    /// The turn (degrees, to the left positive as [`aim`] has it) that points the earlier
    /// pointer of [`across`] (gain 1.5) from [`HAND`] at `c` metres along the row (to the right)
    /// of an arc opened there pointing level with its `curve`, the row 11 cm ahead: a straight
    /// row's tangent, or the arc's chord to the point `c` along it, through the 4° wobble.
    fn turn_to(c: f64, curve: f64) -> f64 {
        turn_with(c, curve, 1.5, 4.0)
    }

    /// [`turn_to`] for a pointer of `gain` and `wobble` (degrees): 1 and 0 the stock true one.
    fn turn_with(c: f64, curve: f64, gain: f64, wobble: f64) -> f64 {
        let ahead = 0.11;
        let tan = if curve > STRAIGHT {
            let r = 0.5 / curve;
            let (s, k) = (c / r).sin_cos();
            r * s / (r * k - r + ahead)
        } else {
            c / ahead
        };
        if c == 0.0 {
            return 0.0;
        }
        let past = (tan / gain).atan().to_degrees();
        -(past + c.signum() * wobble)
    }

    /// How far `p` is from the line through `from` along unit `way` (metres).
    fn off_line(p: [f64; 3], from: [f64; 3], way: [f64; 3]) -> f64 {
        let d = sub(p, from);
        length(sub(d, scale(way, dot(d, way))))
    }

    /// The stock pointer is where the controller points: opened level or pointing 20° down, the
    /// row's middle stands on the controller's ray 11 cm out, and turning the wrist to each card
    /// (with the row sliding twice the crossing the other way), or tilting it up a column, leaves
    /// the pointer on the controller's own ray, on the front of the box of the card it picks, so
    /// the drawn ray to it is straight. An item is 2.33 cm of the hand or 12° of the wrist (the
    /// first neighbour at 7.3°); a column opens at 2.8 cm of rise (14.3° of tilt) and each
    /// entry is 2 cm of rise more (10.3° near level).
    #[test]
    fn the_stock_pointer_is_where_the_controller_points() {
        let item = SPACING / 3.0;
        assert!((turn_with(item, 0.0, 1.0, 0.0) + 11.98).abs() < 0.01 && (turn_with(item, 0.8, 1.0, 0.0) + 12.02).abs() < 0.01);
        assert!((turn_with(0.6 * item, 0.0, 1.0, 0.0) + 7.25).abs() < 0.01);
        assert!(((0.028_f64 / 0.11).atan().to_degrees() - 14.28).abs() < 0.01 && ((0.02_f64 / 0.11).atan().to_degrees() - 10.30).abs() < 0.01);
        for pitch0 in [0.0, -20.0_f64] {
            let p0 = pitch0.to_radians();
            let mut arc = ToolArc::new(items(5, 3, 3), 2, Settings::default());
            assert!(arc.open(&grip(HAND), &aim(HAND, 0.0, p0), None).is_some());
            assert!(drive(&mut arc, 0.5, |_| (HAND, 0.0, p0)).is_empty());
            let focus = card(&arc, Entry::Item(2));
            let ray = pointing(&aim(HAND, 0.0, p0)).unwrap_or([0.0; 3]);
            assert!(off_line(sub(focus.at, scale(UP, HOVER_RISE)), HAND, ray) < BOB + 1e-4, "{pitch0}°: the focus on the ray: {focus:?}");
            let mut was = 0.0;
            for i in [1, 0, 3, 4] {
                // Level, the turn is the arc's chord; pointing down, the same turn about the room's
                // up crosses the row at the same place.
                let turn = turn_with((i as f64 - 2.0) * item, 0.8, 1.0, 0.0);
                drive(&mut arc, 0.3, |t| (HAND, mix(was, turn, t).to_radians(), p0));
                drive(&mut arc, 0.5, |_| (HAND, turn.to_radians(), p0));
                was = turn;
                assert_eq!(arc.hovered(), Some(Entry::Item(i)), "{pitch0}°");
                let at = arc.pointer().expect("open");
                let way = pointing(&aim(HAND, turn.to_radians(), p0)).unwrap_or([0.0; 3]);
                assert!(off_line(at, HAND, way) < 1e-9, "{pitch0}°, item {i}: {at:?} off the ray by {}", off_line(at, HAND, way));
                assert!(on_card(at, &card(&arc, Entry::Item(i))), "{pitch0}°, item {i}");
            }
            // Back to the focus and up its column: 32° of tilt passes the row 6.9 cm up (6.0 cm
            // from 20° down), its second entry once the column has slid.
            drive(&mut arc, 0.3, |t| (HAND, mix(was, 0.0, t).to_radians(), p0));
            let up = p0 + 32.0_f64.to_radians();
            drive(&mut arc, 0.4, |t| (HAND, 0.0, mix(p0, up, t)));
            drive(&mut arc, 0.5, |_| (HAND, 0.0, up));
            let entry = Column { item: 2, up: true, index: 1 };
            assert_eq!(arc.hovered(), Some(entry), "{pitch0}°");
            let at = arc.pointer().expect("open");
            let way = pointing(&aim(HAND, 0.0, up)).unwrap_or([0.0; 3]);
            assert!(off_line(at, HAND, way) < 1e-9 && on_card(at, &card(&arc, entry)), "{pitch0}°: {at:?} {:?}", card(&arc, entry));
        }
    }

    /// A hovered row item grows to 1.2 times its size (half the 40% it grew before: 5.4 cm), its
    /// pick box and the pointer's end on its front with it; a hovered column entry still grows
    /// to 1.4 times its own smaller size (3.2 to 4.5 cm, a row item's at rest).
    #[test]
    fn a_hovered_row_item_grows_a_fifth_and_a_column_entry_two_fifths() {
        let mut arc = opened(Settings::default());
        still(&mut arc, HAND, 0.5);
        let focus = card(&arc, Entry::Item(2));
        assert!((focus.scale - 1.2).abs() < 1e-3 && (CARD_SIZE * focus.scale - 0.054).abs() < 1e-4, "{focus:?}");
        let w = arc.workings().expect("open");
        assert!((w.boxes[2].half - 0.027).abs() < 1e-4, "{:?}", w.boxes[2]);
        let end = arc.pointer().expect("open");
        assert!((dot(sub(end, focus.at), focus.axes[2]) - 0.027).abs() < 1e-4, "on the front of the 5.4 cm box: {end:?}");
        let lifted = hand([0.0, 0.035, 0.0]);
        glide(&mut arc, HAND, lifted, 0.5);
        let entry = card(&arc, arc.hovered().expect("an entry"));
        assert!((CARD_SIZE * entry.scale - 1.4 * COLUMN_CARD_SIZE).abs() < 1e-4, "{entry:?}");
    }

    /// The stock rise to open a column is 2.8 cm (twice the first default's 1.4 cm), and from there
    /// the column steps exactly as before: an entry every 2 cm of rise (the column sliding twice
    /// the rise the other way), the second entry at 5.47 cm and the third at 7.47 cm (4.53 and 6.53
    /// with 1.4 cm: each 0.93 cm later, two thirds of the 1.4 cm, as the column also slides less
    /// far down by then). Back down, it closes under 1.4 cm.
    #[test]
    fn the_stock_raise_opens_a_column_later_with_the_same_steps() {
        for (raise, first, second) in [(0.028, 5.467, 7.467), (0.014, 4.533, 6.533)] {
            let mut arc = opened(Settings { raise_to_open: raise, ..Settings::default() });
            let up = |cm: f64| hand([0.0, cm / 100.0, 0.0]);
            let open = raise * 100.0;
            assert!(glide(&mut arc, HAND, up(open - 0.1), 0.3).is_empty(), "{raise}: under the raise");
            assert_eq!(glide(&mut arc, up(open - 0.1), up(open + 0.1), 0.3), vec![Column { item: 2, up: true, index: 0 }], "{raise}");
            assert!(glide(&mut arc, up(open + 0.1), up(first - 0.05), 0.3).is_empty(), "{raise}");
            assert_eq!(glide(&mut arc, up(first - 0.05), up(first + 0.05), 0.3), vec![Column { item: 2, up: true, index: 1 }], "{raise}");
            assert!(glide(&mut arc, up(first + 0.05), up(second - 0.05), 0.3).is_empty(), "{raise}");
            assert_eq!(glide(&mut arc, up(second - 0.05), up(second + 0.05), 0.3), vec![Column { item: 2, up: true, index: 2 }], "{raise}");
            assert!((second - first - 2.0).abs() < 1e-9);
        }
        let mut arc = opened(Settings::default());
        let up = |cm: f64| hand([0.0, cm / 100.0, 0.0]);
        glide(&mut arc, HAND, up(3.0), 0.3);
        assert!(glide(&mut arc, up(3.0), up(1.5), 0.3).is_empty(), "still open above 1.4 cm");
        assert_eq!(glide(&mut arc, up(1.5), up(1.3), 0.3), vec![Entry::Item(2)]);
    }

    /// The pointer's end moves smoothly at 72 frames a second while the wrist sweeps along the
    /// row and then up a column: never more than 1.5 cm a frame (a jump between two cards eases
    /// over 0.09 s instead of happening at once), and always on or between the fronts of the cards
    /// it was last on, never off in free space.
    #[test]
    fn the_pointers_end_moves_smoothly_between_the_cards_it_picks() {
        fn run(arc: &mut ToolArc, seconds: f64, path: &dyn Fn(f64) -> (f64, f64), seen: &mut Vec<Entry>, worst: &mut f64) {
            let dt = 1.0 / 72.0;
            let frames = (seconds / dt).round() as usize;
            let mut last = arc.pointer();
            for f in 1..=frames {
                let (yaw, pitch) = path(f as f64 / frames as f64);
                arc.update(dt, &grip(HAND), &aim(HAND, yaw.to_radians(), pitch.to_radians()));
                let p = arc.pointer().expect("open");
                if let Some(e) = arc.hovered()
                    && seen.last() != Some(&e)
                {
                    seen.push(e);
                }
                if let Some(q) = last {
                    let step = length(sub(p, q));
                    *worst = worst.max(step);
                    assert!(step < 0.015, "frame {f}: a step of {step} m after {seen:?}");
                }
                last = Some(p);
                let cards = arc.all_cards();
                let corners: Vec<[f64; 3]> = seen
                    .iter()
                    .rev()
                    .take(3)
                    .filter_map(|e| cards.iter().find(|c| c.entry == *e))
                    .flat_map(|c| [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|on| face_point(c, on)))
                    .collect();
                let within = (0..3).all(|k| {
                    let low = corners.iter().map(|c| c[k]).fold(f64::MAX, f64::min);
                    let high = corners.iter().map(|c| c[k]).fold(f64::MIN, f64::max);
                    p[k] >= low - 0.003 && p[k] <= high + 0.003
                });
                assert!(within, "frame {f}: {p:?} off the cards {seen:?}");
            }
        }
        let item = SPACING / 3.0;
        let left = turn_with(-2.0 * item, 0.8, 1.0, 0.0);
        let right = turn_with(2.0 * item, 0.8, 1.0, 0.0);
        let mut arc = opened(Settings::default());
        let (mut seen, mut worst) = (vec![Entry::Item(2)], 0.0_f64);
        run(&mut arc, 0.3, &|_| (0.0, 0.0), &mut seen, &mut worst);
        run(&mut arc, 0.6, &|t| (mix(0.0, left, t), 0.0), &mut seen, &mut worst);
        run(&mut arc, 2.0, &|t| (mix(left, right, t), 0.0), &mut seen, &mut worst);
        assert_eq!(seen, [2, 1, 0, 1, 2, 3, 4].map(Entry::Item), "along the row");
        run(&mut arc, 0.6, &|t| (mix(right, 0.0, t), 0.0), &mut seen, &mut worst);
        let along = seen.len();
        run(&mut arc, 2.0, &|t| (0.0, mix(0.0, 40.0, t)), &mut seen, &mut worst);
        let up: Vec<Entry> = seen[along..].to_vec();
        assert_eq!(up, (0..3).map(|index| Column { item: 2, up: true, index }).collect::<Vec<_>>(), "up the column");
        assert!(worst > 0.003, "it moved: {worst}");
    }

    /// The highlight follows the hand: the hovered item glows in full, the others not at all; as
    /// its column opens the item's glow fades and the picked entry's comes up; it eases, so a
    /// frame after the hand moves on both are part way.
    #[test]
    fn the_highlight_eases_onto_what_the_hand_is_on() {
        let mut arc = opened(across());
        still(&mut arc, HAND, 0.5);
        let glow = |arc: &ToolArc, entry: Entry| arc.glow(&card(arc, entry));
        assert!(glow(&arc, Entry::Item(2)) > 0.99 && glow(&arc, Entry::Item(1)) < 0.01 && glow(&arc, Entry::Item(3)) < 0.01);
        let right = hand([SPACING / 3.0, 0.0, 0.0]);
        glide(&mut arc, HAND, right, 0.3);
        assert!(glow(&arc, Entry::Item(3)) > 0.99 && glow(&arc, Entry::Item(2)) < 0.01);
        still(&mut arc, HAND, FRAME);
        still(&mut arc, HAND, FRAME);
        let (old, new) = (glow(&arc, Entry::Item(3)), glow(&arc, Entry::Item(2)));
        assert!(old > 0.0 && old < 1.0 && new > 0.0 && new < 1.0, "easing: {old} {new}");
        let lifted = hand([0.0, level_with(1), 0.0]);
        glide(&mut arc, HAND, lifted, 0.5);
        let entry = Column { item: 2, up: true, index: 1 };
        assert!(glow(&arc, entry) > 0.99 && glow(&arc, Entry::Item(2)) < 0.01, "{} {}", glow(&arc, entry), glow(&arc, Entry::Item(2)));
        assert!(glow(&arc, Column { item: 2, up: true, index: 0 }) < 0.01);
    }

    /// The workings say how the open arc picks: the numbers (the turn and the tilt as measured
    /// and past the wobble, the distance, the crossing, the rise, the slide, the place and the
    /// column's level), a pick box a place with the hovered one marked, its hold band's ends 0.6 of
    /// a spacing either side of it, and the pointer; none closed.
    #[test]
    fn the_workings_say_how_the_arc_picks() {
        let mut arc = ToolArc::new(items(5, 3, 3), 2, Settings { curve: 0.0, ..across() });
        assert_eq!(arc.workings(), None);
        arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None);
        drive(&mut arc, 0.5, |_| (HAND, (-10.0_f64).to_radians(), 7.0_f64.to_radians()));
        let w = arc.workings().expect("open");
        assert!(
            (w.turn[0] + 10.0).abs() < 1e-9 && (w.turn[1] + 6.0).abs() < 1e-9 && (w.tilt[0] - 7.0).abs() < 1e-9 && (w.tilt[1] - 3.0).abs() < 1e-9,
            "{w:?}"
        );
        let c = 0.11 * 1.5 * 6.0_f64.to_radians().tan();
        assert!((w.crossing - c).abs() < 1e-9 && (w.distance - 0.11 * 1.0_f64.hypot(c / 0.11)).abs() < 1e-9, "{w:?}");
        assert!((w.rise - w.distance * 1.5 * 3.0_f64.to_radians().tan()).abs() < 1e-9, "{w:?}");
        assert!((w.shift + 2.0 * c).abs() < 1e-3 && w.hovered == 3 && w.level.is_none(), "{w:?}");
        assert_eq!(w.boxes.len(), 5);
        assert_eq!(w.boxes.iter().filter(|b| b.hovered).count(), 1);
        let hovered = w.boxes[3];
        assert!(hovered.hovered && (hovered.half - 0.5 * CARD_SIZE * HOVER_GROWTH).abs() < 1e-3);
        let [left, right] = w.band.map(|e| e.expect("an end"));
        assert!((right[0] - hovered.at[0] - 0.6 * SPACING).abs() < 1e-9 && (hovered.at[0] - left[0] - 0.6 * SPACING).abs() < 1e-9, "{:?}", w.band);
        assert_eq!(w.pointer, arc.pointer());
        assert!(near(w.middle, hand([0.0, 0.0, -0.11]), 1e-9) && near(w.forward, [0.0, 0.0, -1.0], 1e-12) && near(w.right, [1.0, 0.0, 0.0], 1e-12));
        arc.close(HAND);
        assert_eq!(arc.workings(), None);
    }

    /// Where the row of an arc opened at [`HAND`] with `curve` stands `c` metres along it from
    /// its middle, unslid, in the room: the place a pointer crossing it at `c` is.
    fn on_row(c: f64, curve: f64) -> [f64; 3] {
        if curve > STRAIGHT {
            let r = 0.5 / curve;
            let (s, k) = (c / r).sin_cos();
            hand([r * s, 0.0, -(0.11 + r * k - r)])
        } else {
            hand([c, 0.0, -0.11])
        }
    }

    /// The hand at `at` turning the controller evenly from `from` to `to` degrees left over 0.3
    /// s, then held half a second: the hovered entries changed to.
    fn turn_wrist(arc: &mut ToolArc, at: [f64; 3], from: f64, to: f64) -> Vec<Entry> {
        let mut changes = drive(arc, 0.3, |t| (at, mix(from, to, t).to_radians(), 0.0));
        changes.extend(drive(arc, 0.5, |_| (at, to.to_radians(), 0.0)));
        changes
    }

    /// The stock pointer's sensitivity, as the user feels it: with the row sliding twice the
    /// crossing the other way, an item is a third of a spacing of crossing, 2.33 cm of the hand
    /// or a turn of 8.0° past the 4° wobble (a straight row; the arc's chord makes it 8.1°); the
    /// first neighbour comes at 0.6 of that (1.4 cm of crossing, 8.85° of turn), the second at
    /// 19.8°.
    #[test]
    fn an_item_is_two_and_a_third_centimetres_of_hand_or_eight_degrees_of_wrist() {
        let item = SPACING / 3.0;
        assert!((item - 0.02333).abs() < 1e-5);
        assert!((turn_to(item, 0.0) + 12.05).abs() < 0.01, "{}", turn_to(item, 0.0));
        assert!((turn_to(item, 0.8) + 12.08).abs() < 0.01, "{}", turn_to(item, 0.8));
        assert!((turn_to(0.6 * item, 0.0) + 8.85).abs() < 0.01, "{}", turn_to(0.6 * item, 0.0));
        assert!((turn_to(2.0 * item, 0.0) + 19.79).abs() < 0.01, "{}", turn_to(2.0 * item, 0.0));
        assert_eq!(turn_to(0.0, 0.8), 0.0);
        // The helpers agree with the arc's own pointer, curved and straight, either way.
        for curve in [0.8, 0.0] {
            let arc = opened(Settings { curve, ..across() });
            let radius = arc.settings.tuned().radius;
            for c in [-2.0 * item, -item, 0.3 * item, item, 3.0 * item] {
                let turn = past_wobble(-turn_to(c, curve).to_radians(), 4.0_f64.to_radians());
                let (crossed, _) = crossing(&arc.row, HAND, 1.5 * turn.tan(), radius);
                assert!((crossed - c).abs() < 1e-12, "curve {curve}: {crossed} for {c}");
                assert!(near(arc.spot(c, radius).0, on_row(c, curve), 1e-12), "curve {curve}: {c}");
            }
        }
    }

    /// With the hand still, turning the wrist so the pointer crosses the row at each card's
    /// middle as it is drawn hovers that card, one tick each, on a curved row and a straight one:
    /// the row slides twice the crossing the other way, so the card a third of a spacing of
    /// crossing away comes under it, and once the row has slid it stands right where the pointer
    /// crosses.
    #[test]
    fn turning_the_wrist_hovers_the_card_the_pointer_crosses_where_it_is_drawn() {
        for curve in [0.8, 0.0] {
            let mut arc = opened(Settings { curve, ..across() });
            still(&mut arc, HAND, 0.5);
            let mut was = 0.0;
            for i in [1, 0, 1, 2, 3, 4] {
                let c = (i as f64 - 2.0) * SPACING / 3.0;
                let turn = turn_to(c, curve);
                assert_eq!(turn_wrist(&mut arc, HAND, was, turn), vec![Entry::Item(i)], "curve {curve}: item {i} at {turn}°");
                was = turn;
                let drawn = card(&arc, Entry::Item(i));
                let crossed = on_row(c, curve);
                assert!(
                    (drawn.at[0] - crossed[0]).abs() < 1e-3 && (drawn.at[2] - crossed[2]).abs() < 1e-3,
                    "curve {curve}: {drawn:?} where it crosses {crossed:?}"
                );
            }
            // A little further to the right than the last card, the last one stays (much further
            // closes the arc: `pointing_past_either_end_of_the_row_and_a_little_more_closes_the_arc`).
            let past = turn_to(2.0 * SPACING / 3.0 + 0.8 * LEAVE_FROM, curve);
            assert!(turn_wrist(&mut arc, HAND, was, past).is_empty());
            assert_eq!((arc.hovered(), arc.leaving()), (Some(Entry::Item(4)), 0.0));
        }
    }

    /// Pointing past the row's first or last card does nothing for the dead band, then shrinks
    /// the arc, and a little further closes it with nothing taken, felt as a tick; coming back
    /// before that restores it. The overshoot is the pointer's own travel past where the end card
    /// comes under it. Letting go while the arc shrinks takes nothing either. It counts only
    /// along the row: not with the hand up a column, until it has been back near the ends, and
    /// not while the arc is arranged. Closed from outside it takes nothing too.
    #[test]
    fn pointing_past_either_end_of_the_row_and_a_little_more_closes_the_arc() {
        const { assert!(LEAVE_FROM > 0.0 && LEAVE_AT > LEAVE_FROM && LEAVE_SMALL > 0.0 && LEAVE_SMALL < 1.0) };
        // A straight row, so the hand's move to the side is the pointer's travel along it.
        let straight = Settings { curve: 0.0, ..across() };
        let hold = |arc: &mut ToolArc, at: [f64; 3], frames: usize| -> Vec<Pulse> {
            (0..frames).filter_map(|_| arc.update(FRAME, &grip(at), &aim(at, 0.0, 0.0))).collect()
        };
        // Where the pointer has the last card (two places right of the focus) under it, and the
        // first (two left).
        let reach = SPACING / (1.0 + straight.slide);
        let (first, last) = (-2.0 * reach, 2.0 * reach);
        let middle = 0.5 * (LEAVE_FROM + LEAVE_AT);
        for (end, way, item) in [(last, 1.0, 4), (first, -1.0, 0)] {
            let past = |over: f64| hand([end + way * over, 0.0, 0.0]);
            let mut arc = opened(straight);
            // Within the dead band the end card is hovered and nothing shrinks.
            hold(&mut arc, past(0.9 * LEAVE_FROM), 60);
            assert_eq!((arc.hovered(), arc.leaving(), arc.is_open()), (Some(Entry::Item(item)), 0.0, true));
            let whole = card(&arc, Entry::Item(item)).scale;
            assert_eq!(arc.clone().close(HAND).0, Some(Entry::Item(item)), "let go there, the end card is taken");
            // Past it the arc shrinks, still open, and letting go takes nothing.
            assert!(hold(&mut arc, past(middle), 60).is_empty(), "nothing is felt as it shrinks");
            assert!((arc.leaving() - 0.5).abs() < 1e-9 && arc.is_open(), "{}", arc.leaving());
            let shrunk = card(&arc, Entry::Item(item)).scale;
            assert!((shrunk / whole - (1.0 - 0.5 * (1.0 - LEAVE_SMALL))).abs() < 1e-3, "{shrunk} of {whole}");
            assert_eq!(arc.clone().close(HAND), (None, None), "let go while it shrinks: nothing");
            // Back inside the dead band it is whole again.
            hold(&mut arc, past(0.5 * LEAVE_FROM), 60);
            assert_eq!(arc.leaving(), 0.0);
            assert!((card(&arc, Entry::Item(item)).scale - whole).abs() < 1e-3);
            // A little more than the close distance: closed, with a tick, nothing taken.
            hold(&mut arc, past(middle), 5);
            let felt = hold(&mut arc, past(LEAVE_AT + 0.002), 1);
            assert_eq!(felt, vec![Pulse::TICK], "felt as the Browser menu's close is");
            assert!(!arc.is_open() && arc.visible() && arc.hovered().is_none() && arc.pointer().is_none());
            assert_eq!(arc.close(HAND), (None, None), "the button let go afterwards takes nothing");
            assert!(hold(&mut arc, past(LEAVE_AT + 0.002), (CLOSE_TIME / FRAME) as usize + 2).is_empty());
            assert!(!arc.visible(), "and it is gone");
        }
        // With the hand up a column nothing closes, however far past the end it points; nor when
        // it comes down there. Back near the end and out again, it does.
        let mut arc = opened(straight);
        let lifted = |over: f64| hand([last + over, 0.05, 0.0]);
        hold(&mut arc, lifted(0.0), 30);
        hold(&mut arc, lifted(2.0 * LEAVE_AT), 60);
        assert_eq!((arc.is_open(), arc.leaving()), (true, 0.0), "up a column");
        hold(&mut arc, hand([last + 2.0 * LEAVE_AT, 0.0, 0.0]), 60);
        assert_eq!((arc.is_open(), arc.leaving()), (true, 0.0), "lowered far past the end: not until it has been back");
        hold(&mut arc, hand([last, 0.0, 0.0]), 30);
        assert_eq!(hold(&mut arc, hand([last + LEAVE_AT + 0.002, 0.0, 0.0]), 1), vec![Pulse::TICK]);
        assert!(!arc.is_open());
        // Arranged, the row has its "+" at each end: nothing closes.
        let mut arc = opened(straight);
        assert!(arc.pin(Vec::new(), Vec::new(), 0));
        hold(&mut arc, hand([last + 3.0 * LEAVE_AT, 0.0, 0.0]), 60);
        assert_eq!((arc.is_open(), arc.leaving()), (true, 0.0));
        assert!(!arc.dismiss(), "nor is an arranged arc closed from outside");
        // Closed from outside (another menu shown): closing, nothing taken, once.
        let mut arc = opened(straight);
        assert!(arc.dismiss());
        assert!(!arc.is_open() && arc.visible() && !arc.dismiss());
        assert_eq!(arc.close(HAND), (None, None));
    }

    /// Moving the hand and turning the wrist add up, on a curved row and a straight one: the hand
    /// a third of a spacing to the right is the next item, and turning the wrist one item's worth
    /// the same way the one after; turned the other way they cancel. Lifted there, the column
    /// opens over the item pointed at.
    #[test]
    fn moving_the_hand_and_turning_the_wrist_add_up() {
        for curve in [0.8, 0.0] {
            let item = SPACING / 3.0;
            let right = hand([item, 0.0, 0.0]);
            let mut arc = opened(Settings { curve, ..across() });
            assert_eq!(glide(&mut arc, HAND, right, 0.3), vec![Entry::Item(3)], "curve {curve}: the hand alone");
            let further = turn_to(item, curve);
            assert_eq!(turn_wrist(&mut arc, right, 0.0, further), vec![Entry::Item(4)], "curve {curve}: and the wrist");
            assert_eq!(turn_wrist(&mut arc, right, further, -further), vec![Entry::Item(3), Entry::Item(2)], "curve {curve}: they cancel");
            let drawn = card(&arc, Entry::Item(2));
            assert!((drawn.at[0] - HAND[0]).abs() < 2e-3, "curve {curve}: the focus back in the middle: {drawn:?}");

            let lifted = add(right, [0.0, level_with(1), 0.0]);
            let turned = further.to_radians();
            let mut arc = opened(Settings { curve, ..across() });
            drive(&mut arc, 0.3, |t| (mix3(HAND, right, t), mix(0.0, turned, t), 0.0));
            let mut changes = drive(&mut arc, 0.5, |t| (mix3(right, lifted, t), turned, 0.0));
            changes.extend(drive(&mut arc, 0.5, |_| (lifted, turned, 0.0)));
            assert_eq!(changes.last(), Some(&Column { item: 4, up: true, index: 1 }), "curve {curve}: {changes:?}");
        }
    }

    /// Between two cards the hovered one holds until the crossing is 0.6 of a spacing (in the
    /// row's own places, the slide counted) past it, and back until 0.4: a wrist trembling
    /// ±0.25° at the hovered card's grown edge (0.45), short of the band (0.55) or just past it
    /// (0.65) ticks nothing, nor a hand trembling ±1 mm.
    #[test]
    fn the_hovered_card_holds_between_cards_without_flicker() {
        for curve in [0.8, 0.0] {
            let mut arc = opened(Settings { curve, ..across() });
            still(&mut arc, HAND, 0.5);
            // The turn that points `x` spacings past the focus once the row has slid.
            let at = |x: f64| turn_to(x * SPACING / 3.0, curve);
            let tremble = |arc: &mut ToolArc, x: f64| drive(arc, 1.0, |t| (HAND, (at(x) + 0.25 * (TAU * 5.0 * t).sin()).to_radians(), 0.0));
            assert!(turn_wrist(&mut arc, HAND, 0.0, at(0.45)).is_empty());
            assert!(tremble(&mut arc, 0.45).is_empty(), "curve {curve}: at the grown card's edge");
            assert!(turn_wrist(&mut arc, HAND, at(0.45), at(0.55)).is_empty(), "curve {curve}: past halfway, inside the band");
            assert!(tremble(&mut arc, 0.55).is_empty(), "curve {curve}");
            assert_eq!(turn_wrist(&mut arc, HAND, at(0.55), at(0.65)), vec![Entry::Item(3)], "curve {curve}");
            assert!(tremble(&mut arc, 0.65).is_empty(), "curve {curve}");
            assert!(turn_wrist(&mut arc, HAND, at(0.65), at(0.45)).is_empty(), "curve {curve}: back past halfway, inside the band");
            assert_eq!(turn_wrist(&mut arc, HAND, at(0.45), at(0.35)), vec![Entry::Item(2)], "curve {curve}");

            // The hand the same way: 0.55 spacings a third as far, trembling a millimetre.
            let mut arc = opened(Settings { curve, ..across() });
            let by = |x: f64| hand([x * SPACING / 3.0, 0.0, 0.0]);
            assert!(glide(&mut arc, HAND, by(0.55), 0.3).is_empty());
            assert!(drive(&mut arc, 1.0, |t| (add(by(0.55), [0.001 * (TAU * 5.0 * t).sin(), 0.0, 0.0]), 0.0, 0.0)).is_empty(), "curve {curve}");
            assert_eq!(glide(&mut arc, by(0.55), by(0.65), 0.3), vec![Entry::Item(3)], "curve {curve}");
        }
    }

    /// Whether `p` is on `c`'s card as drawn: within half its size of its middle along its right
    /// and up, and on its face (within a millimetre).
    fn on_card(p: [f64; 3], c: &Card) -> bool {
        let off = sub(p, c.at);
        // A rounding's worth over, for a pointer held to the card's edge.
        let half = 0.5 * CARD_SIZE * c.scale;
        let within = half + 1e-9;
        dot(off, c.axes[0]).abs() <= within && dot(off, c.axes[1]).abs() <= within && (dot(off, c.axes[2]) - half).abs() < 1e-9
    }

    /// The pointer the host marks lies on the card it picks, as drawn: each row card the wrist
    /// turns to, with the hand moved too, on a curved row and a straight one; a column entry
    /// lifted to with the wrist turned, and the last one past the column's end (held to it); a
    /// down column's entry; the hovered card when its item has no column. None closed or closing.
    #[test]
    fn the_pointer_lies_on_the_card_it_picks() {
        assert_eq!(ToolArc::new(items(5, 3, 3), 2, across()).pointer(), None);
        for curve in [0.8, 0.0] {
            let mut arc = opened(Settings { curve, ..across() });
            still(&mut arc, HAND, 0.5);
            let picked = |arc: &ToolArc| card(arc, arc.hovered().expect("a pick"));
            assert!(on_card(arc.pointer().expect("open"), &picked(&arc)), "curve {curve}: the focus");
            let mut was = 0.0;
            for i in [1, 0, 3, 4] {
                let turn = turn_to((i as f64 - 2.0) * SPACING / 3.0, curve);
                turn_wrist(&mut arc, HAND, was, turn);
                was = turn;
                assert_eq!(arc.hovered(), Some(Entry::Item(i)));
                assert!(on_card(arc.pointer().expect("open"), &picked(&arc)), "curve {curve}: item {i}: {:?} {:?}", arc.pointer(), picked(&arc));
            }

            // The hand a third of an item to the right and the wrist turned toward item 3, then
            // lifted to its up column's second entry, past its end, and down its down column.
            let mut arc = opened(Settings { curve, ..across() });
            let right = hand([SPACING / 9.0, 0.0, 0.0]);
            let turned = turn_to(2.0 * SPACING / 9.0, curve).to_radians();
            drive(&mut arc, 0.5, |t| (mix3(HAND, right, t), mix(0.0, turned, t), 0.0));
            drive(&mut arc, 0.5, |_| (right, turned, 0.0));
            assert_eq!(arc.hovered(), Some(Entry::Item(3)), "curve {curve}");
            assert!(on_card(arc.pointer().expect("open"), &picked(&arc)), "curve {curve}: hand and wrist");
            for (lift, wanted) in [
                (level_with(1), Column { item: 3, up: true, index: 1 }),
                (0.3, Column { item: 3, up: true, index: 2 }),
                (-level_with(0), Column { item: 3, up: false, index: 0 }),
            ] {
                let to = add(right, [0.0, lift, 0.0]);
                drive(&mut arc, 0.5, |_| (to, turned, 0.0));
                assert_eq!(arc.hovered(), Some(wanted), "curve {curve}");
                assert!(on_card(arc.pointer().expect("open"), &picked(&arc)), "curve {curve}: {wanted:?}: {:?} {:?}", arc.pointer(), picked(&arc));
            }
            arc.close(HAND);
            assert_eq!(arc.pointer(), None, "closing");
        }

        // No column: lifted far, the pointer stays on the hovered card.
        let mut arc = ToolArc::new(items(3, 0, 0), 1, across());
        arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None);
        glide(&mut arc, HAND, hand([0.0, 0.2, 0.0]), 0.3);
        assert!(on_card(arc.pointer().expect("open"), &card(&arc, Entry::Item(1))));
    }

    /// Arranged, the wrist points along the row as the hand does: turned to the "+" at the right
    /// end it hovers it, and a tool picked up there with the trigger follows the turn and drops
    /// where it points.
    #[test]
    fn arranging_follows_the_turned_wrist_too() {
        let mut arc = pinned();
        // Places 0 to 7, the row's middle at 3: the "+" at the right end is three places away.
        let plus = turn_to(SPACING, 0.0);
        assert_eq!(turn_wrist(&mut arc, HAND, 0.0, plus), vec![Entry::Item(3), Entry::Item(4), Entry::Add { right: true }]);
        let first = turn_to(-2.0 * SPACING / 3.0, 0.0);
        let changes = turn_wrist(&mut arc, HAND, plus, first);
        assert_eq!(changes.last(), Some(&Entry::Item(0)), "{changes:?}");
        let yaw = |deg: f64| aim(HAND, deg.to_radians(), 0.0);
        arc.update(FRAME, &grip(HAND), &yaw(first));
        assert_eq!(arc.edit(0.5, false, false), Some(EDIT_PULSE));
        assert_eq!(arc.carried(), Some(Entry::Item(0)));
        for f in 1..=60 {
            let deg = mix(first, 0.0, (f as f64 / 30.0).min(1.0));
            arc.update(FRAME, &grip(HAND), &yaw(deg));
            assert_eq!(arc.edit(0.5, false, false), None);
        }
        arc.update(FRAME, &grip(HAND), &yaw(0.0));
        assert_eq!(arc.edit(0.0, false, false), Some(EDIT_PULSE), "dropped");
        assert_eq!(ids(arc.items()), ["t1", "t2", "t0", "t3", "t4"]);
    }

    /// The palette of the arranged arcs: the row's tools t0..t4 and six more, p0..p5.
    fn palette() -> Vec<String> {
        (0..5).map(|i| format!("t{i}")).chain((0..6).map(|i| format!("p{i}"))).collect()
    }

    /// A straight row (so a place is a third of a spacing of the hand's move away) of five items
    /// with three entries in each column, opened on the middle one at [`HAND`] and pinned to be
    /// arranged, the tab's own layout being the same five; the arc's button held half a second
    /// more, then let go.
    fn pinned() -> ToolArc {
        let mut arc = opened(Settings { curve: 0.0, ..across() });
        still(&mut arc, HAND, 0.3);
        assert!(arc.pin(palette(), items(5, 3, 3), 2));
        for _ in 0..45 {
            assert_eq!(frame(&mut arc, HAND, 0.0, true, false), None);
        }
        assert_eq!(frame(&mut arc, HAND, 0.0, false, false), None, "let go: nothing was carried");
        arc
    }

    /// Where the hand stands in front of place `p` of `arc`'s straight row, `up` metres higher.
    fn at_place(arc: &ToolArc, p: f64, up: f64) -> [f64; 3] {
        hand([(p - arc.row.centre) * SPACING / 3.0, up, 0.0])
    }

    /// One frame with the hand at `at` pointing ahead, the trigger at `trigger` and the arc's
    /// button (`a`) and B (`b`) as given: the edit's pulse.
    fn frame(arc: &mut ToolArc, at: [f64; 3], trigger: f32, a: bool, b: bool) -> Option<Pulse> {
        arc.update(FRAME, &grip(at), &aim(at, 0.0, 0.0));
        let pulse = arc.edit(trigger, a, b);
        assert!(arc.cards().iter().all(card_finite));
        pulse
    }

    /// The hand moved evenly from `from` to `to` over `seconds`, then held there half a second,
    /// with the buttons held as given: the edits' pulses.
    fn carry(arc: &mut ToolArc, from: [f64; 3], to: [f64; 3], seconds: f64, (trigger, a, b): (f32, bool, bool)) -> Vec<Pulse> {
        let frames = (seconds / FRAME).round().max(1.0) as usize;
        let mut pulses = Vec::new();
        for f in 1..=frames {
            pulses.extend(frame(arc, mix3(from, to, f as f64 / frames as f64), trigger, a, b));
        }
        for _ in 0..45 {
            pulses.extend(frame(arc, to, trigger, a, b));
        }
        pulses
    }

    /// No button held.
    const NONE: (f32, bool, bool) = (0.0, false, false);

    /// The ids of `items`, left to right.
    fn ids(items: &[Item]) -> Vec<&str> {
        items.iter().map(|item| item.id.as_str()).collect()
    }

    /// Pinned, the arc stays open as it was: the same tools where they were and the hand still on
    /// the one it was on, with a "+" popping in at each end of the row and Reset past the right
    /// one; every tool outlined, the one the arc opens on marked. It is not let go as an unpinned
    /// arc is, nor pinned twice, and a closed one is not pinned.
    #[test]
    fn pinning_keeps_the_row_where_it_is_and_adds_a_plus_at_each_end() {
        let mut arc = opened(Settings { curve: 0.0, ..across() });
        still(&mut arc, HAND, 0.5);
        let before = arc.cards();
        assert!(!arc.is_pinned() && arc.palette().is_empty() && arc.edit(1.0, true, true).is_none(), "not arranged yet");
        assert!(arc.pin(palette(), items(5, 3, 3), 2));
        assert!(arc.is_pinned() && arc.is_open() && !arc.changed());
        assert_eq!(arc.hovered(), Some(Entry::Item(2)));
        for c in &before {
            let now = card(&arc, c.entry);
            assert!(near(now.at, c.at, 1e-12), "nothing moved: {c:?} then {now:?}");
            assert_eq!(now.place, Place::Row(c.place_index() + 1), "one place on for the \"+\" at the left");
        }
        assert!(!arc.pin(palette(), Vec::new(), 0), "pinned already");
        assert!(still(&mut arc, HAND, 0.5).is_empty(), "no tick while the hand stays");
        let (left, right, reset) = (card(&arc, Entry::Add { right: false }), card(&arc, Entry::Add { right: true }), card(&arc, Entry::Reset));
        assert!((left.at[0] - (card(&arc, Entry::Item(0)).at[0] - SPACING)).abs() < 1e-9, "{left:?}");
        assert!((right.at[0] - (card(&arc, Entry::Item(4)).at[0] + SPACING)).abs() < 1e-9, "{right:?}");
        assert!((reset.at[0] - (right.at[0] + SPACING)).abs() < 1e-9, "{reset:?}");
        assert_eq!((left.place, right.place, reset.place), (Place::Row(0), Place::Row(6), Place::Row(7)));
        assert!((left.scale - 1.0).abs() < 1e-9 && !left.marks.outlined && !left.marks.spent, "popped in: {left:?}");
        for i in 0..5 {
            let c = card(&arc, Entry::Item(i));
            assert!(c.marks.outlined && !c.marks.carried && c.marks.home == (i == 2), "{c:?}");
        }
        assert_eq!(arc.close(HAND), (None, None), "letting go of the arc's button does not close it");
        assert!(arc.is_open() && arc.is_pinned());

        let mut closed = ToolArc::new(items(3, 0, 0), 0, across());
        assert!(!closed.pin(palette(), Vec::new(), 0) && !closed.is_pinned());
    }

    impl Card {
        /// The row place's index of a row card.
        fn place_index(&self) -> usize {
            match self.place {
                Place::Row(p) => p,
                Place::Column { index, .. } => index,
            }
        }
    }

    /// The hand at the right end of the arranged row is on the "+" there.
    #[test]
    fn the_hand_at_the_right_end_of_the_row_is_on_its_plus() {
        let mut arc = pinned();
        let right = at_place(&arc, 6.0, 0.0);
        assert!(carry(&mut arc, HAND, right, 0.5, NONE).is_empty());
        assert_eq!(arc.hovered(), Some(Entry::Add { right: true }));
    }

    /// A full row's "+"s offer nothing and are marked spent; so is a column's "+" once every tool
    /// is in its column, and a column of eight has none.
    #[test]
    fn a_full_row_or_column_offers_nothing_more() {
        let mut arc = ToolArc::new(items(MAX_ROW, MAX_COLUMN, 1), 0, Settings { curve: 0.0, ..across() });
        assert!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None).is_some());
        let tools: Vec<String> = (0..MAX_ROW).map(|i| format!("t{i}")).chain(["t0.down0".to_string()]).collect();
        assert!(arc.pin(tools, items(3, 0, 0), 0));
        still(&mut arc, HAND, 0.5);
        assert!(card(&arc, Entry::Add { right: false }).marks.spent && card(&arc, Entry::Add { right: true }).marks.spent);
        let plus = at_place(&arc, 0.0, 0.0);
        carry(&mut arc, HAND, plus, 0.5, NONE);
        carry(&mut arc, plus, add(plus, [0.0, 0.1, 0.0]), 0.5, NONE);
        assert_eq!(arc.hovered(), Some(Entry::Add { right: false }), "nothing above to open");
        // Item 0's up column is full: no "+"; its down column's "+" offers every tool but t0 and
        // what is there already.
        let first = at_place(&arc, 1.0, 0.0);
        carry(&mut arc, plus, first, 0.5, NONE);
        carry(&mut arc, first, add(first, [0.0, 0.3, 0.0]), 0.5, NONE);
        assert_eq!(arc.hovered(), Some(Column { item: 0, up: true, index: MAX_COLUMN - 1 }), "the last of eight, no \"+\"");
        assert_eq!(arc.cells(Slot::Tool(0), false).len(), 2, "its one entry and its \"+\"");
        assert_eq!(arc.column_offers(0, false).len(), MAX_ROW - 1);
    }

    /// The trigger counts as pressed past 0.15 and as let go only under 0.05, the arc's button
    /// as the trigger does, and something that is not a number as let go. The button that held
    /// the arc open as it was pinned presses nothing until let go and pressed again. Dropped where
    /// it was picked up, nothing has changed.
    #[test]
    fn the_trigger_presses_past_its_threshold_and_lets_go_under_the_other() {
        let mut arc = opened(Settings { curve: 0.0, ..across() });
        still(&mut arc, HAND, 0.3);
        assert!(arc.pin(palette(), items(5, 3, 3), 2));
        assert_eq!(frame(&mut arc, HAND, 0.14, true, true), None, "the arc's button and B held since it was pinned; the trigger short of 0.15");
        assert_eq!(frame(&mut arc, HAND, 0.14, false, true), None, "let go: nothing was carried");
        assert_eq!(arc.items().len(), 5, "B held since it was pinned took nothing out");
        assert_eq!(frame(&mut arc, HAND, 0.16, false, false), Some(EDIT_PULSE));
        assert_eq!(arc.carried(), Some(Entry::Item(2)));
        assert_eq!(arc.hovered(), None, "the hand carries rather than hovers");
        assert_eq!(frame(&mut arc, HAND, 0.06, false, false), None, "still held");
        assert_eq!(frame(&mut arc, HAND, 0.04, false, false), Some(EDIT_PULSE), "dropped");
        assert_eq!(arc.carried(), None);
        assert!(!arc.changed(), "where it was");
        assert_eq!(frame(&mut arc, HAND, 0.0, true, false), Some(EDIT_PULSE), "the arc's button picks up");
        assert_eq!(frame(&mut arc, HAND, f32::NAN, true, false), None);
        assert_eq!(frame(&mut arc, HAND, f32::NAN, false, false), Some(EDIT_PULSE), "not a number: let go");
        assert_eq!(ids(arc.items()), ["t0", "t1", "t2", "t3", "t4"]);
    }

    /// A tool picked up follows the hand along the row, 2.4 cm up, marked as carried, while the
    /// others open a gap where it would drop, with a tick each time that place changes. Let go,
    /// it drops there with a pulse, and the arc opens on it still.
    #[test]
    fn a_tool_picked_up_moves_along_the_row_and_drops_where_the_hand_is() {
        let mut arc = pinned();
        assert_eq!(frame(&mut arc, HAND, 0.2, false, false), Some(EDIT_PULSE));
        let target = at_place(&arc, 5.0, 0.0);
        let mut ticks = 0;
        for f in 1..=45 {
            let at = mix3(HAND, target, f as f64 / 45.0);
            ticks += usize::from(arc.update(FRAME, &grip(at), &aim(at, 0.0, 0.0)).is_some());
            assert_eq!(arc.edit(0.2, false, false), None);
        }
        for _ in 0..45 {
            assert_eq!(frame(&mut arc, target, 0.2, false, false), None);
        }
        assert_eq!(ticks, 2, "a tick at each place it would drop at");
        let carried = card(&arc, Entry::Item(2));
        assert!(carried.marks.carried && carried.marks.outlined && carried.marks.home, "{carried:?}");
        assert!((carried.at[0] - target[0]).abs() < 1e-3, "in front of the hand: {carried:?}");
        assert!((carried.at[1] - (HAND[1] + HOVER_RISE + CARRY_RISE)).abs() < BOB + 1e-3, "2.4 cm up: {carried:?}");
        assert!((card(&arc, Entry::Item(4)).at[0] - (carried.at[0] - SPACING)).abs() < 1e-3, "t4 a place to the left");
        assert!((card(&arc, Entry::Item(3)).at[0] - (carried.at[0] - 2.0 * SPACING)).abs() < 1e-3, "t3 too");
        assert!((card(&arc, Entry::Item(1)).at[0] - (carried.at[0] - 3.0 * SPACING)).abs() < 1e-3, "t1 where it was");
        assert!(!card(&arc, Entry::Item(4)).marks.carried && card(&arc, Entry::Item(4)).hover < 0.01, "the others not lit");
        assert_eq!(frame(&mut arc, target, 0.0, false, false), Some(EDIT_PULSE));
        assert_eq!(ids(arc.items()), ["t0", "t1", "t3", "t4", "t2"]);
        assert!(arc.changed());
        assert_eq!(arc.focus(), 4, "the arc opens on t2, wherever it went");
        still(&mut arc, target, 0.5);
        assert_eq!(arc.hovered(), Some(Entry::Item(4)));
        assert!((card(&arc, Entry::Item(4)).at[0] - target[0]).abs() < 1e-3, "it stays in front of the hand");
    }

    /// An entry of a column picked up follows where the hand points along its column, out of it
    /// toward the person, the others opening a gap, and drops where it is level with the hand.
    /// Carried down past the row, it goes into the column below.
    #[test]
    fn an_entry_picked_up_moves_along_its_column_and_past_the_row_into_the_other() {
        let mut arc = pinned();
        let first = hand([0.0, level_with(0), 0.0]);
        carry(&mut arc, HAND, first, 0.5, NONE);
        assert_eq!(arc.hovered(), Some(Column { item: 2, up: true, index: 0 }));
        assert_eq!(frame(&mut arc, first, 0.2, false, false), Some(EDIT_PULSE));
        assert_eq!(arc.carried(), Some(Column { item: 2, up: true, index: 0 }));
        let third = hand([0.0, level_with(2), 0.0]);
        carry(&mut arc, first, third, 0.5, (0.2, false, false));
        let carried = card(&arc, Column { item: 2, up: true, index: 0 });
        assert!(carried.marks.carried, "{carried:?}");
        assert!((carried.at[1] - third[1]).abs() < 1e-3, "level with where the hand points: {carried:?}");
        assert!((carried.at[2] - (HAND[2] - 0.11 + CARRY_OUT)).abs() < 1e-9, "out of the column toward the person: {carried:?}");
        let (second, last) = (card(&arc, Column { item: 2, up: true, index: 1 }), card(&arc, Column { item: 2, up: true, index: 2 }));
        assert!(
            (last.at[1] - second.at[1] - COLUMN_SPACING).abs() < 0.01 && last.at[1] < carried.at[1] - 0.5 * COLUMN_SPACING,
            "the others a place lower"
        );
        assert_eq!(frame(&mut arc, third, 0.0, false, false), Some(EDIT_PULSE));
        assert_eq!(arc.items()[2].up, ["t2.up1", "t2.up2", "t2.up0"]);

        // t2.up1, now nearest the row, carried down past it to the second place below.
        carry(&mut arc, third, first, 0.5, NONE);
        assert_eq!(arc.hovered(), Some(Column { item: 2, up: true, index: 0 }));
        assert_eq!(frame(&mut arc, first, 0.0, true, false), Some(EDIT_PULSE));
        let low = hand([0.0, -level_with(1), 0.0]);
        carry(&mut arc, first, low, 0.8, (0.0, true, false));
        let carried = card(&arc, Column { item: 2, up: true, index: 0 });
        assert!((carried.at[1] - low[1]).abs() < 1e-3, "below the row now: {carried:?}");
        assert_eq!(frame(&mut arc, low, 0.0, false, false), Some(EDIT_PULSE));
        assert_eq!(arc.items()[2].up, ["t2.up2", "t2.up0"]);
        assert_eq!(arc.items()[2].down, ["t2.down0", "t2.up1", "t2.down1", "t2.down2"]);
        assert_eq!(ids(arc.items()), ["t0", "t1", "t2", "t3", "t4"], "the row as it was");
    }

    /// B takes out the tool the hand is on, or the one it carries, with a pulse: a row's tool (the
    /// row keeps one at least) or a column's entry. Held, it takes out one only.
    #[test]
    fn b_takes_out_the_tool_under_the_hand_and_the_row_keeps_one() {
        let mut arc = pinned();
        assert_eq!(frame(&mut arc, HAND, 0.0, false, true), Some(EDIT_PULSE));
        assert_eq!(frame(&mut arc, HAND, 0.0, false, true), None, "held: one only");
        assert_eq!(ids(arc.items()), ["t0", "t1", "t3", "t4"]);
        assert!(arc.changed());
        assert_eq!(arc.focus(), 2, "on its neighbour");
        let first = hand([0.0, level_with(0), 0.0]);
        carry(&mut arc, HAND, first, 0.5, NONE);
        assert_eq!(arc.hovered(), Some(Column { item: 2, up: true, index: 0 }));
        assert_eq!(frame(&mut arc, first, 0.0, false, true), Some(EDIT_PULSE));
        assert_eq!(arc.items()[2].up, ["t3.up1", "t3.up2"]);
        // Carried, then taken out.
        carry(&mut arc, first, HAND, 0.5, NONE);
        assert_eq!(frame(&mut arc, HAND, 0.3, false, false), Some(EDIT_PULSE));
        assert_eq!(frame(&mut arc, HAND, 0.3, false, true), Some(EDIT_PULSE));
        assert_eq!(arc.carried(), None);
        assert_eq!(ids(arc.items()), ["t0", "t1", "t4"]);
        assert_eq!(frame(&mut arc, HAND, 0.0, false, false), None, "nothing carried to drop");

        let mut two = ToolArc::new(items(2, 0, 0), 0, across());
        assert!(two.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None).is_some());
        assert!(two.pin(palette(), Vec::new(), 0));
        still(&mut two, HAND, 0.3);
        assert_eq!(frame(&mut two, HAND, 0.0, false, false), None);
        assert_eq!(frame(&mut two, HAND, 0.0, false, true), Some(EDIT_PULSE));
        assert_eq!(frame(&mut two, HAND, 0.0, false, false), None);
        assert_eq!(frame(&mut two, HAND, 0.0, false, true), None, "the row keeps one");
        assert_eq!(ids(two.items()), ["t1"]);
    }

    /// Each column has a small "+" past its entries, which the hand raised to it is on.
    #[test]
    fn a_column_has_a_small_plus_past_its_entries() {
        let mut arc = pinned();
        let plus = hand([0.0, level_with(3), 0.0]);
        carry(&mut arc, HAND, plus, 0.5, NONE);
        assert_eq!(arc.hovered(), Some(Entry::ColumnAdd { item: 2, up: true }));
        let small = card(&arc, Entry::ColumnAdd { item: 2, up: true });
        assert!((small.scale - COLUMN_GROWTH * COLUMN_CARD_SIZE / CARD_SIZE * ADD_SIZE).abs() < 1e-3, "smaller: {small:?}");
        assert!(!small.marks.outlined && !small.marks.spent);
    }

    /// Reset puts the tab's own layout back with a pulse, the arc opening on the same tool, and
    /// Reset stays in front of the hand.
    #[test]
    fn reset_puts_the_tabs_own_layout_back() {
        let mut arc = pinned();
        let t0 = at_place(&arc, 1.0, 0.0);
        carry(&mut arc, HAND, t0, 0.5, NONE);
        assert_eq!(frame(&mut arc, t0, 0.0, false, true), Some(EDIT_PULSE));
        assert_eq!(frame(&mut arc, t0, 0.0, false, false), None);
        assert_eq!(frame(&mut arc, t0, 0.0, false, true), Some(EDIT_PULSE));
        assert_eq!(ids(arc.items()), ["t2", "t3", "t4"]);
        assert_eq!(arc.focus(), 0);
        let reset = at_place(&arc, 5.0, 0.0);
        carry(&mut arc, t0, reset, 0.5, NONE);
        assert_eq!(arc.hovered(), Some(Entry::Reset));
        assert_eq!(frame(&mut arc, reset, 0.0, true, false), Some(EDIT_PULSE));
        assert_eq!(arc.items(), items(5, 3, 3).as_slice());
        assert_eq!(arc.focus(), 2, "on t2 still");
        still(&mut arc, reset, 0.5);
        assert_eq!(arc.hovered(), Some(Entry::Reset), "Reset stays in front of the hand");
        assert!(arc.cards().iter().filter(|c| matches!(c.entry, Entry::Item(_))).count() == 5);
    }

    /// Arranging ends with the layout to keep, what was carried dropped where it was going, and the
    /// arc closes taking nothing, the tools closing where they stand. Opened again, it is not
    /// arranged.
    #[test]
    fn unpinning_hands_back_the_layout_and_closes() {
        let mut arc = pinned();
        assert_eq!(frame(&mut arc, HAND, 0.2, false, false), Some(EDIT_PULSE));
        let left = at_place(&arc, 1.0, 0.0);
        carry(&mut arc, HAND, left, 0.5, (0.2, false, false));
        let standing = card(&arc, Entry::Item(4));
        let layout = arc.unpin().expect("a layout");
        assert_eq!(ids(&layout.items), ["t2", "t0", "t1", "t3", "t4"]);
        assert_eq!((layout.focus, layout.changed), (0, true));
        assert!(!arc.is_open() && arc.visible() && !arc.is_pinned() && arc.carried().is_none());
        assert!(near(card(&arc, Entry::Item(4)).at, standing.at, 1e-9), "closing where it stands");
        assert!(arc.cards().iter().all(|c| matches!(c.entry, Entry::Item(_))), "the \"+\"s and Reset gone");
        assert_eq!(arc.unpin(), None);
        arc.update(CLOSE_TIME, &grip(left), &aim(left, 0.0, 0.0));
        assert!(!arc.visible());
        assert!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None).is_some());
        assert!(!arc.is_pinned());
        still(&mut arc, HAND, 0.3);
        assert!(arc.cards().iter().all(|c| matches!(c.entry, Entry::Item(_)) && c.marks == Marks::default()));

        let mut untouched = pinned();
        let layout = untouched.unpin().expect("a layout");
        assert_eq!((layout.items, layout.focus, layout.changed), (items(5, 3, 3), 2, false));
    }

    /// Arranged, whatever comes in (frame times, poses, buttons pressed and let go at random, a
    /// palette of repeats or of nothing, a layout to reset to that is empty or full), nothing
    /// panics, every card is all numbers, and the row keeps one tool to [`MAX_ROW`] and each
    /// column at most [`MAX_COLUMN`].
    #[test]
    fn arranging_survives_anything() {
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let palettes = [palette(), Vec::new(), vec!["t0".to_string(); 50], (0..400).map(|i| format!("x{i}")).collect()];
        let stocks = [items(5, 3, 3), Vec::new(), items(MAX_ROW, MAX_COLUMN, MAX_COLUMN)];
        let triggers = [0.0, 0.1, 0.2, 1.0, f32::NAN, f32::INFINITY, -1.0];
        for (k, tools) in palettes.iter().enumerate() {
            for stock in &stocks {
                let mut arc = ToolArc::new(items(4, 2, 0), k, Settings { curve: [0.0, 0.8][k % 2], ..Settings::default() });
                assert!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None).is_some());
                assert!(arc.pin(tools.clone(), stock.clone(), 99));
                for _ in 0..1500 {
                    let r = next();
                    let d = |shift: u32| ((r >> shift) & 0xff) as f64 / 255.0 - 0.5;
                    let at = hand([d(0) * 0.6, d(8) * 0.8, d(16) * 0.2]);
                    let pitch = d(24) * 2.0;
                    let dt = if r % 97 == 0 { f64::NAN } else { FRAME };
                    arc.update(dt, &grip(at), &aim(at, d(32) * 0.5, pitch));
                    let trigger = triggers.get((r >> 40) as usize % triggers.len()).copied().unwrap_or(0.0);
                    if let Some(p) = arc.edit(trigger, (r >> 48) % 3 == 0, (r >> 52) % 11 == 0) {
                        assert_eq!(p, EDIT_PULSE);
                    }
                    assert!(arc.cards().iter().all(card_finite));
                    assert!((1..=MAX_ROW).contains(&arc.items().len()), "{}", arc.items().len());
                    assert!(arc.items().iter().all(|i| i.up.len() <= MAX_COLUMN && i.down.len() <= MAX_COLUMN));
                    assert!(arc.focus() < arc.items().len());
                    assert!(arc.cards().iter().all(|c| match c.place {
                        Place::Row(p) => p < ROW_PLACES,
                        Place::Column { index, .. } => index < COLUMN_PLACES,
                    }));
                }
                let layout = arc.unpin().expect("a layout");
                assert_eq!(layout.items, arc.items());
            }
        }
    }

    /// `n` items, three entries in each column, opened on the microphone at [`HAND`] with the
    /// focus at `focus`, and the microphone popped in.
    fn on_the_mic(n: usize, focus: usize) -> ToolArc {
        let mut arc = ToolArc::new(items(n, 3, 3), focus, across());
        assert_eq!(arc.open_on_mic(&grip(HAND), &aim(HAND, 0.0, 0.0), None), Some(OPEN_PULSE));
        assert!(still(&mut arc, HAND, 0.6).is_empty(), "no tick while the hand stays put");
        arc
    }

    /// What the arc's cards show.
    fn shown(arc: &ToolArc) -> Vec<Entry> {
        arc.cards().iter().map(|c| c.entry).collect()
    }

    /// One item's step of the hand to the right with the stock slide.
    const STEP: f64 = SPACING / 3.0;

    /// Opened on its microphone, the arc shows that alone, where the focus item would stand;
    /// the hand up, down, in and out, or a little to the side, changes nothing; and let go there
    /// it takes nothing, without a pulse.
    #[test]
    fn it_opens_on_the_microphone_alone_and_let_go_there_takes_nothing() {
        let mut arc = on_the_mic(5, 2);
        assert!(arc.has_mic() && arc.on_mic() && arc.mic_alone());
        assert_eq!((arc.opened_on(), arc.tool_of(Entry::Mic)), (Entry::Mic, None));
        assert_eq!(shown(&arc), [Entry::Mic]);
        let mic = card(&arc, Entry::Mic);
        assert!((mic.at[0] - HAND[0]).abs() < 1e-9 && (mic.at[2] - (HAND[2] - 0.11)).abs() < 1e-9, "{mic:?}");
        for d in [[0.0, 0.06, 0.0], [0.0, -0.06, 0.0], [0.0, 0.0, 0.03], [0.015, 0.0, 0.0], [-0.015, 0.0, 0.0]] {
            assert!(glide(&mut arc, HAND, hand(d), 0.3).is_empty(), "{d:?}");
            assert!(arc.on_mic() && arc.mic_alone() && arc.leaving() == 0.0, "{d:?}");
            assert_eq!(shown(&arc), [Entry::Mic], "{d:?}");
            assert!(glide(&mut arc, hand(d), HAND, 0.3).is_empty(), "back from {d:?}");
        }
        assert_eq!(arc.close(HAND), (None, None));
        assert!(!arc.is_open() && arc.visible());
        for _ in 0..30 {
            arc.update(FRAME, &grip(HAND), &aim(HAND, 0.0, 0.0));
            assert!(shown(&arc).iter().all(|e| *e == Entry::Mic), "the row does not come up as it closes");
        }
        assert!(!arc.visible());
        // Opened the other way, it has none.
        assert!(arc.open(&grip(HAND), &aim(HAND, 0.0, 0.0), None).is_some());
        assert!(!arc.has_mic() && !arc.mic_alone() && arc.opened_on() == Entry::Item(2) && arc.hovered() == Some(Entry::Item(2)));
    }

    /// The hand moving a step off the microphone brings the row up round it, with the hand on the
    /// item beside it: the focus item to its left and the next one to its right, or the other way
    /// about where the focus is the last of several. The microphone stays a place among them, the
    /// hand goes back onto it, and let go beside it takes that item.
    #[test]
    fn a_step_off_the_microphone_brings_the_row_up_on_the_item_beside_it() {
        for (n, focus, left, right) in [(5, 2, 2, Some(3)), (5, 0, 0, Some(1)), (5, 4, 3, Some(4)), (1, 0, 0, None), (2, 1, 0, Some(1))] {
            for (dir, beside) in [(-1.0, Some(left)), (1.0, right)] {
                let mut arc = on_the_mic(n, focus);
                let aside = hand([dir * STEP, 0.0, 0.0]);
                let wanted: Vec<Entry> = beside.map(Entry::Item).into_iter().collect();
                assert_eq!(glide(&mut arc, HAND, aside, 0.3), wanted, "{n} items on {focus}, {dir}");
                assert!(arc.has_mic() && !arc.mic_alone() && arc.on_mic() == beside.is_none());
                assert_eq!(arc.leaving(), 0.0, "one step is not past the row's end");
                let mut cards = shown(&arc);
                cards.sort_by_key(|e| format!("{e:?}"));
                let mut all: Vec<Entry> = (0..n).map(Entry::Item).chain([Entry::Mic]).collect();
                all.sort_by_key(|e| format!("{e:?}"));
                assert_eq!(cards, all, "{n} items on {focus}, {dir}");
                // They stand evenly, the microphone among them.
                let mut along: Vec<f64> = arc.cards().iter().map(|c| c.at[0]).collect();
                along.sort_by(f64::total_cmp);
                assert!(along.windows(2).all(|w| (w[1] - w[0]) > 0.8 * SPACING && (w[1] - w[0]) < 1.01 * SPACING), "{along:?}");
                let Some(beside) = beside else { continue };
                assert_eq!(glide(&mut arc, aside, HAND, 0.3), [Entry::Mic], "back on it");
                assert!(arc.on_mic() && !arc.mic_alone(), "the row stays");
                assert_eq!(glide(&mut arc, HAND, aside, 0.3), [Entry::Item(beside)]);
                assert_eq!(arc.close(HAND), (Some(Entry::Item(beside)), ITEM_PULSE.bounded()));
                let place = card(&arc, Entry::Item(beside)).place;
                assert_eq!(place, Place::Row(arc.tool_place(beside)), "the card that flies keeps its place");
            }
        }
    }

    /// Past the row's ends the arc closes as ever, the microphone counted among its places.
    #[test]
    fn the_row_that_came_up_closes_past_its_ends_only() {
        let mut arc = on_the_mic(3, 0);
        let last = hand([2.0 * STEP, 0.0, 0.0]);
        assert_eq!(glide(&mut arc, HAND, last, 0.4), [Entry::Item(1), Entry::Item(2)]);
        assert_eq!(arc.leaving(), 0.0);
        let out = hand([2.0 * STEP + LEAVE_AT + 0.01, 0.0, 0.0]);
        let mut at = last;
        for f in 0..90 {
            at = mix3(last, out, (f as f64 / 60.0).min(1.0));
            arc.update(FRAME, &grip(at), &aim(at, 0.0, 0.0));
        }
        assert!(!arc.is_open(), "{at:?}");
    }

    /// A hand that drifted up while it was on the microphone is on the item as the row comes up,
    /// not in its column: the row climbs to where the hand points, and the raise that opens a
    /// column counts from there.
    #[test]
    fn a_hand_that_drifted_up_is_on_the_item_as_the_row_comes_up() {
        for drift in [0.05, -0.05] {
            let mut arc = on_the_mic(5, 2);
            let up = hand([0.0, drift, 0.0]);
            assert!(glide(&mut arc, HAND, up, 0.3).is_empty());
            let aside = hand([-STEP, drift, 0.0]);
            assert_eq!(glide(&mut arc, up, aside, 0.3), [Entry::Item(2)], "no column's entry");
            let item = card(&arc, Entry::Item(2));
            assert!((item.at[1] - aside[1]).abs() < HOVER_RISE + BOB + 2e-3, "level with the hand: {item:?}");
            let raised = add(aside, [0.0, level_with(0), 0.0]);
            assert_eq!(glide(&mut arc, aside, raised, 0.3), [Column { item: 2, up: true, index: 0 }]);
        }
    }

    /// Where a sign beside the item under the hand stands: on the row's line, whatever the item's
    /// hover or its open column does.
    #[test]
    fn the_stand_is_on_the_rows_line_whatever_the_column_does() {
        let mut arc = on_the_mic(5, 2);
        let aside = hand([-STEP, 0.0, 0.0]);
        glide(&mut arc, HAND, aside, 0.3);
        let (at, axes) = arc.stand().expect("a place");
        let item = card(&arc, Entry::Item(2));
        assert!((at[0] - item.at[0]).abs() < 1e-9 && (at[1] - HAND[1]).abs() < 1e-3 && axes == item.axes, "{at:?} for {item:?}");
        glide(&mut arc, aside, add(aside, [0.0, level_with(2), 0.0]), 0.4);
        let raised = arc.stand().expect("a place").0;
        assert!((raised[1] - HAND[1]).abs() < 1e-3, "{raised:?}");
        arc.close(HAND);
        assert!(arc.stand().is_none());
    }

    /// Arranged, the arc has no microphone: with the hand on it alone the row comes up on the
    /// focus item, and with the row up the hand keeps the item it is on.
    #[test]
    fn arranging_puts_the_microphone_away() {
        let mut arc = on_the_mic(5, 2);
        assert!(arc.pin(palette(), items(5, 3, 3), 2));
        assert!(!arc.has_mic() && arc.hovered() == Some(Entry::Item(2)));
        assert!(still(&mut arc, HAND, 0.6).is_empty(), "nothing moves under the hand");
        let cards = shown(&arc);
        assert!((0..5).all(|i| cards.contains(&Entry::Item(i))) && !cards.contains(&Entry::Mic), "{cards:?}");
        assert!((card(&arc, Entry::Item(2)).at[0] - HAND[0]).abs() < 1e-3);
        for (dir, item) in [(-1.0, 2), (1.0, 3)] {
            let mut arc = on_the_mic(5, 2);
            let aside = hand([dir * STEP, 0.0, 0.0]);
            glide(&mut arc, HAND, aside, 0.3);
            assert!(arc.pin(palette(), items(5, 3, 3), 2));
            assert!(still(&mut arc, aside, 0.6).is_empty(), "nothing moves under the hand");
            assert_eq!(arc.hovered(), Some(Entry::Item(item)));
            let layout = arc.unpin().expect("a layout");
            assert_eq!(layout.items, items(5, 3, 3), "the layout knows no microphone");
        }
    }

    /// The hovered entry's name stands inside the right controller, low and a little ahead
    /// ([`label_home`] along the grip's own axes: 2.8 cm toward the other hand, 2.8 cm down, 4 cm
    /// ahead), facing the eyes from where the aim starts, turned 12.5° inward (its far end, away
    /// from the controller, toward the eyes) and rolled 9.5° (its controller end up). The left
    /// hand's is its mirror image; the user's fit of the controller moves and scales it with the
    /// model. The eyes where the aim starts give none; eyes straight above take the head's up.
    #[test]
    fn the_hovered_name_stands_inside_the_controller_facing_the_eyes() {
        use crate::controller_fit::Fit;
        let home = label_home();
        assert_eq!(home, [-0.028, -0.028, -0.040]);
        let g = Pose { position: [0.2, 1.0, -0.3], ..Pose::IDENTITY };
        let aim = Pose { position: [0.19, 0.95, -0.37], ..g };
        let held = Controller::at(&g, Some(&aim), &Fit::NONE).expect("a controller");
        let eyes = [0.0, 1.5, 0.1];
        let to_eyes = unit(sub(eyes, aim.position)).expect("a line");
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        for left in [false, true] {
            let place = label_place(&held, eyes, UP, left).expect("a place");
            let side = if left { -1.0 } else { 1.0 };
            let [x, y, z] = home;
            assert!(near(place.anchor[0], 0.2 + side * x) && near(place.anchor[1], 1.0 + y) && near(place.anchor[2], -0.3 + z), "{place:?}");
            let [right, up, out] = place.axes;
            for (a, b) in [(right, up), (up, out), (out, right)] {
                assert!(near(dot(a, b), 0.0), "square: {place:?}");
            }
            assert!(place.axes.iter().all(|a| near(length(*a), 1.0)));
            assert!(near(dot(cross(right, up), out), 1.0), "its front toward the eyes, read the right way round");
            let turn = LABEL_TURN_DEGREES.to_radians();
            assert!(near(dot(out, to_eyes), turn.cos()), "turned 12.5° off the line to the eyes");
            // The words run inward from the controller; their far end comes toward the eyes.
            let inward = scale(right, -side);
            assert!(near(dot(inward, to_eyes), turn.sin()), "the far end toward the eyes");
            let level = unit(cross(UP, to_eyes)).expect("across");
            assert!(
                near(dot(scale(inward, -1.0), cross(to_eyes, level)), turn.cos() * LABEL_ROLL_DEGREES.to_radians().sin()),
                "rolled: the controller's end up"
            );
            assert!(up[1] > 0.5, "upright, leaning back to the eyes above");
        }
        assert!(label_place(&held, aim.position, UP, false).is_none(), "the eyes where the aim starts");
        let above = label_place(&held, add(aim.position, [0.0, 0.5, 0.0]), [0.0, 0.0, -1.0], false).expect("the head's up");
        assert!(above.axes[1][2] < -0.9, "{above:?}");
        // The controller lifted 2 cm and made 1.1 times as big: the name with it, facing the same.
        let fit = Fit { offset: [0.0, 0.02, 0.0], scale: 1.1, ..Fit::NONE };
        let fitted_place = label_place(&Controller::at(&g, Some(&aim), &fit).expect("fitted"), eyes, UP, false).expect("a place");
        let want = add(add(g.position, scale(home, 1.1)), [0.0, 0.02, 0.0]);
        assert!((0..3).all(|k| near(fitted_place.anchor[k], want[k])), "{fitted_place:?}");
        assert_eq!(fitted_place.axes, label_place(&held, eyes, UP, false).expect("a place").axes);
    }
}
