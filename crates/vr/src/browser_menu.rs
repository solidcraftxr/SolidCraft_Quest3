//! The Browser menu (docs/vr.md, "The Browser menu"): the design's Browser at the left hand, moved
//! through as the tool arc is.
//!
//! - It opens upright where the hand is, facing the head: the Browser's groups in a column
//!   (Origin, Bodies, Sketches…), the one it opens on level with the hand.
//! - The hand's height picks, and the column slides the other way, [`SLIDE`] times as far (the
//!   tool arc's slide), so the next places come under the hand quickly: a place passes the hand
//!   every [`reach`] of travel, and the place the hand is on stands level with it. Between two
//!   places the one it is on holds until the hand is 0.6 of a place past it (the arc's band).
//!   Pushed past a column's end, the column comes along, so coming back takes the next place at
//!   once.
//! - Moved right past [`ITEMS_AT`], the lit group's items open in a list beside the groups, which
//!   move left a little; the list slides against the hand the same way, at most [`MAX_ROWS`] of
//!   its rows shown around the one the hand is on.
//! - Moved right again past [`ACTIONS_AT`], the hand is on the lit row's buttons: small icons in
//!   line at the row's end, its eye first, one more every [`ACTION_STEP`] to the right, the one it
//!   is on named above it; the other rows fade. Its height still picks the row, and the same
//!   button of that row is taken where it has it ([`Lists::same_action`]).
//! - Moved back left it steps back through the buttons, the plain row, the groups; and left past
//!   the groups by [`CLOSE_AT`] the menu closes, shrinking as it nears that.
//! - The menu follows the hand in and out a little, as the arc's row does, and rides with it
//!   while the hand does something else ([`Menu::carry`]).
//!
//! Only where things stand and which one the hand is on is worked out here; what the groups, the
//! items and the buttons are is the app's ([`Lists`]). Every size, threshold and time is a first
//! guess to be tuned in the headset.

use crate::tool_arc::{
    EASE_RATE, END_EASE, FOLLOW_RATE, KEEP_BAND, MOVING_SPEED, SPEED_RATE, ease, level, mix3, past_wobble, pitch, settled, signed_angle, smoothstep,
    step,
};
use crate::vector::{add, cross, dot, finite, scale, sub, unit};

/// The most items shown in the list at once: with more, it scrolls.
pub const MAX_ROWS: usize = 10;

/// The most groups the first column shows.
pub const MAX_CATEGORIES: usize = 8;

/// The most buttons a row shows: its eye and every entry of the Browser's menus the headset
/// offers, were a group's table to have them all.
pub const MAX_ACTIONS: usize = 12;

/// How far past the hand (away from the head) the menu stands (metres): the controller is then in
/// front of it, not in it.
pub const AHEAD: f64 = 0.08;

/// How many times the hand's move up or down a column slides the other way: the tool arc's slide
/// out of the box (`tool_arc::Settings::slide`). A place then passes the hand every
/// 1 / (1 + `SLIDE`) of the places' pitch ([`reach`]).
pub const SLIDE: f64 = 2.0;

/// How far the menu follows the hand in and out at most (metres): the tool arc's follow out of
/// the box (`tool_arc::Settings::follow`).
pub const FOLLOW: f64 = 0.06;

/// How strongly turning the controller left or right since the menu opened moves where the hand
/// points across the menu: the tool arc's yaw gain (`tool_arc::Settings::yaw_gain`, 1 out of the
/// box). The tangent of the turn is multiplied by it and by [`AHEAD`]: 1 is a true pointer onto a
/// menu that far away, more reaches further with less turn, 0 leaves the turn out.
pub const TURN_GAIN: f64 = 1.0;

/// How strongly tilting the controller up or down since the menu opened moves where the hand
/// points up and down the menu: the tool arc's tilt gain, as [`TURN_GAIN`] is its yaw gain.
pub const TILT_GAIN: f64 = 1.0;

/// A turn or a tilt smaller than this since the menu opened is a wrist's wobble and counts for
/// nothing (degrees): the tool arc's wobble (0 out of the box).
pub const WOBBLE_DEGREES: f64 = 0.0;

/// How far off straight away from the head, and how far up or down, the controller's pointing
/// places the menu as it opens (degrees): the group it opens on stands on the controller's ray,
/// [`AHEAD`] along it, the menu still facing the head; a controller pointing further off than
/// this places it as one pointing this far off.
pub const AIM_MOST_DEGREES: f64 = 40.0;

/// How big a group's icon is (metres, its longest side).
pub const CATEGORY_SIZE: f64 = 0.04;

/// How far apart the groups' icons stand, middle to middle (metres).
pub const CATEGORY_PITCH: f64 = 0.055;

/// How much bigger the group the hand is on is drawn.
pub const CATEGORY_GROWTH: f64 = 1.25;

/// How tall a group's name is beside its icon (metres, its board; its letters are 0.44 of it).
pub const NAME_HEIGHT: f64 = 0.02;

/// How many times its height a group's name's board is wide (the hovered name's picture).
pub const NAME_ASPECT: f64 = 8.0;

/// The gap between a group's icon and its name (metres).
pub const NAME_GAP: f64 = 0.008;

/// How tall a row of the list is (metres).
pub const ROW_HEIGHT: f64 = 0.024;

/// How many times its height a row is wide (its picture's shape: 640 by 96 pixels).
pub const ROW_ASPECT: f64 = 640.0 / 96.0;

/// How far apart the rows stand, middle to middle (metres).
pub const ROW_PITCH: f64 = 0.028;

/// How much bigger the row the hand is on is drawn.
pub const ROW_GROWTH: f64 = 1.12;

/// How far right of the groups' icons' middle the list's left edge stands (metres).
pub const ITEMS_LEFT: f64 = 0.035;

/// How far left the groups (and the list beside them) move as the list opens (metres): room for
/// the list where the hand now is.
pub const GROUPS_SHIFT: f64 = 0.03;

/// How far right of where the menu opened the hand goes before the list opens (metres).
pub const ITEMS_AT: f64 = 0.0133;

/// How far right of where the menu opened the hand goes before it is on the row's buttons
/// (metres).
pub const ACTIONS_AT: f64 = 0.0733;

/// Where along the lit row the pointer rests while the hand is in the list (a share of the row's
/// width from its left end: 0.5 its middle, 0 its start): the menu slides sideways so that this
/// point of the row stands in front of the controller.
pub const ROW_REST: f64 = 0.25;

/// How many rows a second the left stick moves the list under the hand, pushed all the way up
/// (toward the list's top) or down (its bottom); less in proportion past [`STICK_DEAD`]. The
/// groups move the same way while the hand is on them.
pub const STICK_ROWS_PER_SECOND: f64 = 25.0;

/// How far off its middle the left stick is pushed, up or down, before it moves the list (a share
/// of its travel).
pub const STICK_DEAD: f64 = 0.15;

/// How far off its middle the left stick is held, up or down, for its click to jump to the list's
/// first or last row (a share of its travel): a click with the stick nearer its middle does
/// nothing.
pub const STICK_JUMP: f64 = 0.5;

/// How far off its middle the left stick is pushed left or right before it steps sideways
/// through the menu (a share of its travel): from the groups into the list, onto the row's
/// buttons, through them, and back. It is let go under four fifths of this.
pub const STICK_STEP_AT: f64 = 0.5;

/// How long the left stick held left or right waits before it steps again (seconds)...
pub const STICK_STEP_DELAY: f64 = 0.3;

/// ...and how many steps a second it then makes.
pub const STICK_STEPS_PER_SECOND: f64 = 6.0;

/// How much more one way than the other the left stick is pushed before that way leads (a share of
/// its travel): up and down scroll the list, left and right step sideways, never both.
pub const STICK_AXIS_BAND: f64 = 0.15;

/// How far past a threshold a stick step puts where the hand points (metres): into the list, or
/// back out of it to the groups.
pub const STICK_STEP_INTO: f64 = 0.004;

/// How far back left of the list's threshold the hand comes before the list closes again
/// (metres): a hand resting on the threshold opens and closes nothing.
pub const COLUMN_BACK: f64 = 0.005;

/// How far right the hand goes from one of a row's buttons to the next (metres).
pub const ACTION_STEP: f64 = 0.015;

/// How big a row's button is (metres, a square).
pub const ACTION_SIZE: f64 = 0.022;

/// How far apart a row's buttons stand, middle to middle (metres).
pub const ACTION_PITCH: f64 = 0.026;

/// How far right of the controller the button the hand is on stands (metres; to its left below
/// 0): the whole menu slides sideways so that it does.
pub const ACTION_ASIDE: f64 = 0.0;

/// How much bigger the button the hand is on is drawn.
pub const ACTION_GROWTH: f64 = 1.25;

/// How far in from the row's right edge its first button's middle stands (metres): where the
/// row's picture draws its eye (0.53 of its height in), which the first button is.
pub const ACTION_INSET: f64 = 0.0127;

/// How tall the line of the name above the button the hand is on is (metres; its letters are half
/// of it).
pub const ACTION_NAME_HEIGHT: f64 = 0.016;

/// The gap between a button and its name above it (metres).
pub const ACTION_NAME_GAP: f64 = 0.004;

/// How far left of where the menu opened the hand goes, on the groups, before the menu starts to
/// shrink away (metres): up to here nothing happens, so a hand coming back from the list a little
/// too far closes nothing.
pub const CLOSE_FROM: f64 = 0.03;

/// How far left of where the menu opened the hand goes, on the groups, before the menu closes
/// (metres).
pub const CLOSE_AT: f64 = 0.07;

/// How small the menu has shrunk as the hand reaches [`CLOSE_AT`] (a share of its size).
pub const CLOSE_SMALL: f64 = 0.5;

/// How many rows the list keeps in sight past the one the hand is on, above and below, while it
/// has more that way.
pub const SCROLL_MARGIN: usize = 3;

/// How far past a column's first or last place the hand counts (places): pushed further, the
/// column comes along with the hand, so no travel back is lost.
pub const END: f64 = 0.5;

/// How long the list takes to slide in or away, and the buttons to appear or go (seconds).
pub const SLIDE_TIME: f64 = 0.12;

/// How far left of its place the list starts as it slides in (metres).
pub const SLIDE_FROM: f64 = 0.03;

/// How big the list's rows, and a row's buttons, are as they start to come in (a share of their
/// size).
pub const SLIDE_SMALL: f64 = 0.6;

/// How far toward the head the place the hand is on stands out (metres); a row's buttons stand
/// that much out of their row, and the one the hand is on as much again.
pub const LIT_RISE: f64 = 0.006;

/// How tall the mark over or under the list is where more rows are (metres).
pub const MORE_SIZE: f64 = 0.012;

/// The longest step of time one update takes (seconds): a frame that took longer moves no further.
const LONGEST_STEP: f64 = 0.25;

/// An eased value this near where it is headed is there.
const NEAR: f64 = 1e-4;

/// The room's up.
const UP: [f64; 3] = [0.0, 1.0, 0.0];

/// How far the hand moves up or down for one place of a column whose places stand `pitch` apart
/// (metres): the column slides the other way [`SLIDE`] times as far.
pub const fn reach(pitch: f64) -> f64 {
    pitch / (1.0 + SLIDE)
}

/// What the hand is on, from the left: the groups, a row of the list, a row's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    /// The Browser's groups: the hand's height picks one.
    Categories,
    /// The lit group's items: the hand's height picks a row.
    Items,
    /// The lit row's buttons: how far right the hand is picks one, its height still the row.
    Actions,
}

impl Column {
    /// Its name in `vr.state`.
    pub fn name(self) -> &'static str {
        match self {
            Column::Categories => "categories",
            Column::Items => "items",
            Column::Actions => "actions",
        }
    }
}

/// Where the menu stands in the room: upright, its face toward the head as it opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Where the first column's middle is, level with the hand as the menu opened.
    pub origin: [f64; 3],
    /// Its right, its up (the room's) and its out, toward the head.
    pub axes: [[f64; 3]; 3],
}

impl Frame {
    /// The frame of a menu opened with the hand at `hand` and the head at `head`: upright, facing
    /// the head across the floor, [`AHEAD`] past the hand. With the hand straight under or over the
    /// head it faces `back` (the head's own back, where it is known). `None` for places that are
    /// not numbers, or no way to face.
    pub fn facing(hand: [f64; 3], head: [f64; 3], back: Option<[f64; 3]>) -> Option<Frame> {
        if !finite(hand) || !finite(head) {
            return None;
        }
        let level = |v: [f64; 3]| unit([v[0], 0.0, v[2]]);
        let out = level(sub(head, hand)).or_else(|| back.filter(|b| finite(*b)).and_then(level))?;
        let right = unit(cross(UP, out))?;
        Some(Frame { origin: sub(hand, scale(out, crate::tune!(AHEAD))), axes: [right, UP, out] })
    }

    /// How far right and up of the frame's origin `point` is (metres), whatever its distance from
    /// the menu's face; `None` for a point that is not one.
    pub fn across_up(&self, point: [f64; 3]) -> Option<[f64; 2]> {
        finite(point).then(|| {
            let from = sub(point, self.origin);
            [dot(from, self.axes[0]), dot(from, self.axes[1])]
        })
    }

    /// The point `across` right, `up` up and `out` toward the head of the frame's origin.
    pub fn point(&self, across: f64, up: f64, out: f64) -> [f64; 3] {
        add(add(add(self.origin, scale(self.axes[0], across)), scale(self.axes[1], up)), scale(self.axes[2], out))
    }
}

/// The place taken with the hand `at` (places from the first, a fraction between two), `current`
/// the one it is on now, of `len`: the nearest, but `current` until the hand is more than the
/// tool arc's keep band (0.6 of a place) from its middle. 0 for an empty list or a place that is
/// not a number.
pub fn pick(current: usize, at: f64, len: usize) -> usize {
    let Some(last) = len.checked_sub(1) else { return 0 };
    let current = current.min(last);
    if !at.is_finite() || (at - current as f64).abs() <= KEEP_BAND {
        return current;
    }
    // Never negative, never past the last: the cast then keeps the whole number.
    at.round().clamp(0.0, last as f64) as usize
}

/// How many rows of a list of `len` items show at once.
pub fn window(len: usize) -> usize {
    len.min(MAX_ROWS)
}

/// The furthest a list of `len` items scrolls (rows): its last row then the last one shown.
pub fn most_scroll(len: usize) -> f64 {
    (len - window(len)) as f64
}

/// The list's scroll (the first row it shows) with the hand on `item` of `len`, from `scroll`:
/// as it is while that leaves [`SCROLL_MARGIN`] rows in sight above the item and below it, else
/// moved just far enough that it does; never past the list's ends, where the item may be the
/// first or the last row shown. Whole rows.
pub fn scrolled(scroll: f64, item: usize, len: usize) -> f64 {
    if len == 0 {
        return 0.0;
    }
    let scroll = if scroll.is_finite() { scroll } else { 0.0 };
    let item = item.min(len - 1) as f64;
    let last = (window(len) - 1) as f64;
    let margin = (SCROLL_MARGIN as f64).min(last * 0.5);
    scroll.clamp(item - (last - margin), item - margin).clamp(0.0, most_scroll(len)).round()
}

/// What the menu shows, as the app has it now: asked only as far as the hand has opened.
pub trait Lists {
    /// How many groups there are.
    fn categories(&mut self) -> usize;
    /// How many items group `category` holds.
    fn items(&mut self, category: usize) -> usize;
    /// How many buttons item `item` of group `category` has.
    fn actions(&mut self, category: usize, item: usize) -> usize;
    /// The button of item `to` that is the same as button `action` of item `from` (both of group
    /// `category`): the hand on a row's buttons moved to another row. `None` where that row has
    /// no such button, or the app cannot tell: the button at the same place is then taken, the
    /// row's last where it has fewer.
    fn same_action(&mut self, category: usize, from: usize, action: usize, to: usize) -> Option<usize> {
        let _ = (category, from, action, to);
        None
    }
}

/// What an update changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    /// The hand went from the groups to the list, the list to a row's buttons, or back.
    pub column: bool,
    /// The hand is on another group, row or button: a tick is felt.
    pub place: bool,
    /// The hand went left past the groups and on to [`CLOSE_AT`]: the menu is to close.
    pub closed: bool,
}

/// What a card of the menu is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// A group's icon.
    Category(usize),
    /// A group's name beside its icon, while the list is not open.
    Name(usize),
    /// An item's row.
    Item(usize),
    /// The mark over (`up`) or under the list where it holds more rows.
    More { up: bool },
    /// A button of the row the hand is on.
    Action(usize),
    /// The name of the button the hand is on, above it.
    ActionName(usize),
}

/// One card of the menu to draw: on the menu's frame, its middle at `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub part: Part,
    /// Its middle in the room (metres).
    pub at: [f64; 3],
    /// How tall it is (metres): a group's icon's or a button's side, a name's or a row's board.
    pub height: f64,
    /// The one the hand is on, or the one kept while the hand is further right.
    pub lit: bool,
    /// Out of focus: a row other than the one whose buttons the hand is on.
    pub faded: bool,
}

/// A column of places that slides against the hand's height.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Strip {
    /// The place level with the hand (places from the first; a fraction between two).
    at: f64,
    /// How high the first place stands above the frame's origin (metres): where it is headed...
    top: f64,
    /// ...and where it is drawn, eased toward that.
    drawn: f64,
}

impl Strip {
    /// A strip whose place `place` is level with a hand `up` above the frame's origin, its places
    /// `pitch` apart.
    fn level(place: f64, up: f64, pitch: f64) -> Strip {
        let top = up + place * pitch;
        Strip { at: place, top, drawn: top }
    }

    /// The hand, now `up` above the frame's origin, rose `rise` (metres): the place under it
    /// moves on by the rise over [`reach`], no further than [`END`] past the first or the last of
    /// `len`, and that place stands level with the hand (so the strip slid the other way, and
    /// past its ends comes along).
    fn follow(&mut self, up: f64, rise: f64, pitch: f64, len: usize) {
        let last = len.saturating_sub(1) as f64;
        self.at = (self.at - rise * (1.0 + crate::tune!(SLIDE)) / pitch).clamp(-END, last + END);
        self.top = up + self.at * pitch;
    }

    /// The left stick moved the strip under the hand, now `up` above the frame's origin: the
    /// place level with it moves on by `places` (down the strip for more), or `jump`s to the
    /// first (`Some(true)`) or the last of `len`; no further than [`END`] past either.
    fn scroll(&mut self, places: f64, jump: Option<bool>, up: f64, pitch: f64, len: usize) {
        let last = len.saturating_sub(1) as f64;
        let at = match jump {
            Some(true) => 0.0,
            Some(false) => last,
            None => self.at + places,
        };
        if at.is_finite() && at != self.at {
            self.at = at.clamp(-END, last + END);
            self.top = up + self.at * pitch;
        }
    }

    /// `place` level with the hand again, the hand back on this strip at another height: it
    /// glides there, or stands there at once where it was not `seen`.
    fn settle(&mut self, place: f64, up: f64, pitch: f64, seen: bool) {
        *self = Strip { drawn: self.drawn, ..Strip::level(place, up, pitch) };
        if !seen {
            self.drawn = self.top;
        }
    }
}

/// `x` eased `k` of the way to `target`, and there once it is [`NEAR`].
fn toward(x: f64, target: f64, k: f64) -> f64 {
    let next = ease(x, target, k);
    if (next - target).abs() < NEAR { target } else { next }
}

/// The open menu: where it stands, what the hand is on, and how its columns have slid.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    frame: Frame,
    column: Column,
    category: usize,
    item: usize,
    action: usize,
    /// The groups, and the list's rows.
    groups: Strip,
    list: Strip,
    /// The list's first row shown: where it is headed (whole rows), and as drawn (eased).
    scroll_to: f64,
    scroll: f64,
    /// Where the hand is along the row's buttons (places from the first).
    action_at: f64,
    /// How far right of where the menu opened the hand goes before it is on the row's buttons:
    /// [`ACTIONS_AT`], or where the first button was level with it when it last left them.
    actions_from: f64,
    /// How far the list has slid in, and the buttons have appeared (0 to 1).
    shown: [f64; 2],
    /// The group the list was last open for, with its item and scroll: opened for it again, the
    /// list comes back as it was.
    kept: Option<(usize, usize, f64)>,
    /// The group the hand was on went from under it ([`Menu::regroup`]): no list opens until the
    /// hand has come back left of the list's threshold.
    barred: bool,
    /// Where the hand points on the menu's face, right and up of the frame's origin, as last
    /// tracked (metres): its travel since the menu opened, and its controller's turn and tilt
    /// since then (`turned`).
    hand: [f64; 2],
    /// Where on the menu's face the hand stood as the menu opened, pointing at the origin
    /// (metres right and up of it), and how far in front of the face it was.
    rest: [f64; 2],
    ahead: f64,
    /// How the controller pointed as the menu opened (level, and its pitch in radians), and how
    /// far its turn and its tilt since then move where the hand points (metres right and up).
    aim_open: Option<([f64; 3], f64)>,
    turned: [f64; 2],
    /// The hand in the room as last tracked, and how fast it moves, smoothed (metres a second).
    room: Option<[f64; 3]>,
    velocity: [f64; 3],
    /// The hand was not tracked last frame: where it comes back, the menu is ([`Menu::carry`]).
    lost: bool,
    /// How far the menu has followed the hand away from the head (metres; toward it below 0).
    depth: f64,
    /// How far right of where it stands the menu is drawn (metres, eased): what the hand is on is
    /// in front of the hand ([`Menu::slide_to`]).
    slide: f64,
    /// The pointer's end as drawn ([`Menu::pointer`]), the card it is on, and, while it eases
    /// from that card to the next, where it eases from and for how long it has (seconds).
    end: Option<[f64; 3]>,
    end_on: Option<Part>,
    blend: Option<([f64; 3], f64)>,
    /// The left stick for the next update ([`Menu::stick`]): how far it is pushed right and up
    /// (left and down below 0, −1 to 1), and its click's jump to the first (`Some(true)`) or the
    /// last place.
    stick: [f64; 2],
    jump: Option<bool>,
    /// Left and right lead on the stick (not up and down), and while it is held one way, which
    /// (−1, 1) and how long until its next step (seconds).
    lateral: bool,
    repeat: Option<(i8, f64)>,
    /// The hand holds the row it is on (a bar dragged along the list): the stick steps no
    /// further right.
    held_row: bool,
    /// A list alone ([`Menu::open_list`]): no groups and no buttons, closed by the hand moved
    /// this far left or right of where it opened (metres).
    list_only: Option<[f64; 2]>,
    /// How far right the hand has gone since a list alone opened (metres; left below 0).
    travel: f64,
}

impl Menu {
    /// The menu opened with the hand at `hand` and the head at `head` ([`Frame::facing`]), group
    /// `category` of `categories` level with the hand. `None` where it cannot stand.
    pub fn open(hand: [f64; 3], head: [f64; 3], back: Option<[f64; 3]>, categories: usize, category: usize) -> Option<Menu> {
        Menu::open_pointing(hand, None, head, back, categories, category)
    }

    /// [`Menu::open`] for a controller pointing along `pointing` (the room; any length), as the
    /// tool arc opens on its controller's ray: the group it opens on stands on that ray,
    /// [`AHEAD`] along it across the floor and as high as the ray is there (a ray further than
    /// [`AIM_MOST_DEGREES`] off straight away from the head, or up or down, counts as that far
    /// off), the menu facing the head as ever. From then on the controller's turn and tilt move
    /// where the hand points on the menu ([`Menu::aim`]). Without a pointing: [`Menu::open`].
    pub fn open_pointing(
        hand: [f64; 3],
        pointing: Option<[f64; 3]>,
        head: [f64; 3],
        back: Option<[f64; 3]>,
        categories: usize,
        category: usize,
    ) -> Option<Menu> {
        let mut frame = Frame::facing(hand, head, back)?;
        let [right, up, out] = frame.axes;
        let aim = pointing.filter(|v| finite(*v)).and_then(unit);
        if let Some(aim) = aim {
            let most = crate::tune!(AIM_MOST_DEGREES).to_radians().abs().min(1.4);
            let away = scale(out, -1.0);
            let turn = level(aim).map_or(0.0, |way| signed_angle(away, way)).max(-most).min(most);
            let tilt = pitch(aim).max(-most).min(most);
            let ahead = crate::tune!(AHEAD);
            let along = add(scale(away, ahead * turn.cos()), scale(right, -ahead * turn.sin()));
            let origin = add(hand, add(along, scale(up, ahead * tilt.tan())));
            if finite(origin) {
                frame.origin = origin;
            }
        }
        let from = sub(hand, frame.origin);
        let category = category.min(categories.min(MAX_CATEGORIES).saturating_sub(1));
        Some(Menu {
            frame,
            column: Column::Categories,
            category,
            item: 0,
            action: 0,
            groups: Strip::level(category as f64, 0.0, crate::tune!(CATEGORY_PITCH)),
            list: Strip::level(0.0, 0.0, crate::tune!(ROW_PITCH)),
            scroll_to: 0.0,
            scroll: 0.0,
            action_at: 0.0,
            actions_from: crate::tune!(ACTIONS_AT),
            shown: [0.0; 2],
            kept: None,
            barred: false,
            hand: [0.0; 2],
            rest: [dot(from, right), dot(from, up)],
            ahead: dot(from, out),
            aim_open: aim.and_then(|aim| Some((level(aim)?, pitch(aim)))),
            turned: [0.0; 2],
            room: Some(hand),
            velocity: [0.0; 3],
            lost: false,
            depth: 0.0,
            slide: 0.0,
            end: None,
            end_on: None,
            blend: None,
            stick: [0.0; 2],
            jump: None,
            lateral: false,
            repeat: None,
            held_row: false,
            list_only: None,
            travel: 0.0,
        })
    }

    /// A list alone, as [`Menu::open_pointing`] opens the menu but with no groups and no buttons:
    /// the list of `items` (at least one) open at once, its row `item` level with the hand, moved
    /// through as the menu's list is (the hand's height, the controller's tilt, the stick). The
    /// hand moved `close` (left, right; metres) either way from where it opened closes it
    /// ([`Moved::closed`]), everything shrinking as it nears that.
    pub fn open_list(
        hand: [f64; 3],
        pointing: Option<[f64; 3]>,
        head: [f64; 3],
        back: Option<[f64; 3]>,
        items: usize,
        item: usize,
        close: [f64; 2],
    ) -> Option<Menu> {
        let mut menu = Menu::open_pointing(hand, pointing, head, back, 1, 0)?;
        let items = items.max(1);
        let item = item.min(items - 1);
        menu.list_only = Some(close.map(|v| if v.is_finite() { v.abs().max(0.01) } else { 0.1 }));
        menu.kept = Some((0, item, scrolled(0.0, item, items)));
        menu.open_items(0.0, items);
        // The hand counts as in the list, and never on buttons.
        menu.point_at(crate::tune!(ITEMS_AT));
        menu.actions_from = f64::INFINITY;
        Some(menu)
    }

    /// The hand put on row `item` of the open list of `items`, that row level with the hand where
    /// it is now, the list scrolled to show it (gliding there): for a host that moves what the
    /// hand is on itself (the History list's line, as its steps land).
    pub fn focus(&mut self, item: usize, items: usize) {
        let items = items.max(1);
        let item = item.min(items - 1);
        if self.column == Column::Categories {
            return;
        }
        self.item = item;
        self.list.settle(item as f64, self.hand[1], crate::tune!(ROW_PITCH), true);
        self.scroll_to = scrolled(self.scroll_to, item, items);
    }

    /// Where the menu stands.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// What the hand is on: the groups, a row, a row's buttons.
    pub fn column(&self) -> Column {
        self.column
    }

    /// The group the hand is on, or the one kept while the hand is in the list.
    pub fn category(&self) -> usize {
        self.category
    }

    /// The row the hand is on (on its buttons too). Means nothing while the hand is on the groups.
    pub fn item(&self) -> usize {
        self.item
    }

    /// The button the hand is on. Means nothing while the hand is not on a row's buttons.
    pub fn action(&self) -> usize {
        self.action
    }

    /// The list's first row shown (rows; a fraction while it scrolls).
    pub fn scroll(&self) -> f64 {
        self.scroll
    }

    /// How far the list has slid in and the buttons have appeared (0 to 1): past 0 they are drawn.
    pub fn shown(&self) -> [f64; 2] {
        self.shown
    }

    /// The hand right and up of where the menu opened, as last tracked (metres).
    pub fn hand(&self) -> [f64; 2] {
        self.hand
    }

    /// How far the menu has followed the hand away from the head (metres).
    pub fn depth(&self) -> f64 {
        self.depth
    }

    /// How far the hand has gone toward closing the menu (0 to 1): 0 up to [`CLOSE_FROM`] left of
    /// where it opened, 1 at [`CLOSE_AT`], on the groups only.
    pub fn closing(&self) -> f64 {
        // A list alone: as far on toward its close either way, from the same share of it as the
        // menu's.
        if let Some([left, right]) = self.list_only {
            let at = if self.travel < 0.0 { left } else { right };
            let from = at * (crate::tune!(CLOSE_FROM) / crate::tune!(CLOSE_AT).max(1e-3)).clamp(0.0, 0.95);
            return ((self.travel.abs() - from) / (at - from).max(1e-3)).clamp(0.0, 1.0);
        }
        if self.column != Column::Categories {
            return 0.0;
        }
        ((-self.hand[0] - crate::tune!(CLOSE_FROM)) / (crate::tune!(CLOSE_AT) - crate::tune!(CLOSE_FROM))).clamp(0.0, 1.0)
    }

    /// Where the controller points this frame (`pointing`: the room, any length), told before
    /// [`Menu::update`]: its turn and its tilt since the menu opened move where the hand points
    /// on the menu as the tool arc's pointer moves along its row, each less the wobble
    /// ([`WOBBLE_DEGREES`]) and through its gain: [`AHEAD`] times [`TURN_GAIN`] times the turn's
    /// tangent to the side, and [`TILT_GAIN`] times the tilt's up or down. That is added to the
    /// hand's own travel, so either moves the pick, and both together as far as their sum.
    /// `None`, or a pointing that is not one: as it last pointed.
    pub fn aim(&mut self, pointing: Option<[f64; 3]>) {
        let Some(aim) = pointing.filter(|v| finite(*v)).and_then(unit) else { return };
        if self.aim_open.is_none() {
            self.aim_open = level(aim).map(|way| (way, pitch(aim)));
        }
        let Some((open, open_pitch)) = self.aim_open else { return };
        let (wobble, lever) = (crate::tune!(WOBBLE_DEGREES).to_radians().abs(), crate::tune!(AHEAD));
        // A turn to the left points further left on the menu, whose right is the head's right.
        let aside = level(aim).map(|way| -lever * crate::tune!(TURN_GAIN) * past_wobble(signed_angle(open, way), wobble).tan());
        let above = lever * crate::tune!(TILT_GAIN) * past_wobble(pitch(aim) - open_pitch, wobble).tan();
        if let Some(aside) = aside.filter(|v| v.is_finite()) {
            self.turned[0] = aside;
        }
        if above.is_finite() {
            self.turned[1] = above;
        }
    }

    /// The left stick this frame, told before [`Menu::update`]: pushed up (`push` toward 1) the
    /// list moves under the hand toward its top, down (toward −1) toward its bottom, past
    /// [`STICK_DEAD`] at up to [`STICK_ROWS_PER_SECOND`] rows a second in proportion, adding to
    /// the hand's own moves (the groups the same while the hand is on them). `clicked` (its
    /// click just went down) with the stick held past [`STICK_JUMP`] jumps to the list's last row
    /// (held down) or its first (held up). Counts for the next update only.
    ///
    /// `push` is the stick's right and up. Pushed right or left (more than up or down, by
    /// [`STICK_AXIS_BAND`]) past [`STICK_STEP_AT`] it steps sideways as the hand moving does
    /// ([`Menu::stick_step`]): once, then after [`STICK_STEP_DELAY`] [`STICK_STEPS_PER_SECOND`]
    /// times a second while held; up and down do nothing meanwhile.
    pub fn stick(&mut self, push: [f64; 2], clicked: bool) {
        self.stick = push.map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 });
        if clicked && !self.lateral && self.stick[1].abs() >= crate::tune!(STICK_JUMP) {
            self.jump = Some(self.stick[1] > 0.0);
        }
    }

    /// The places the stick moves the column under the hand by in `dt` seconds (down the column
    /// for more), its jump, and its sideways step this frame (−1 left, 1 right, 0 none); all then
    /// spent.
    fn stick_places(&mut self, dt: f64) -> (f64, Option<bool>, i8) {
        let [x, y] = std::mem::take(&mut self.stick);
        let band = crate::tune!(STICK_AXIS_BAND).max(0.0);
        if self.lateral {
            self.lateral = y.abs() <= x.abs() + band;
        } else {
            self.lateral = x.abs() > y.abs() + band;
        }
        let jump = self.jump.take();
        if self.lateral {
            return (0.0, None, self.stick_repeat(x, dt));
        }
        self.repeat = None;
        let dead = crate::tune!(STICK_DEAD).clamp(0.0, 0.95);
        let past = ((y.abs() - dead) / (1.0 - dead)).max(0.0);
        let places = -y.signum() * past * crate::tune!(STICK_ROWS_PER_SECOND).max(0.0) * dt;
        (if places.is_finite() { places } else { 0.0 }, jump, 0)
    }

    /// The stick held `x` sideways for `dt` more seconds: a step as it is pushed past
    /// [`STICK_STEP_AT`], and while it is held, after [`STICK_STEP_DELAY`] one every
    /// 1 / [`STICK_STEPS_PER_SECOND`] seconds.
    fn stick_repeat(&mut self, x: f64, dt: f64) -> i8 {
        let at = crate::tune!(STICK_STEP_AT).clamp(0.05, 1.0);
        let held = match self.repeat {
            Some(_) => x.abs() >= at * 0.8,
            None => x.abs() >= at,
        };
        if !held {
            self.repeat = None;
            return 0;
        }
        let way: i8 = if x > 0.0 { 1 } else { -1 };
        let every = 1.0 / crate::tune!(STICK_STEPS_PER_SECOND).max(0.5);
        match self.repeat {
            Some((was, wait)) if was == way => {
                let wait = wait - dt;
                if wait <= 0.0 {
                    self.repeat = Some((way, (wait + every).max(0.0)));
                    way
                } else {
                    self.repeat = Some((way, wait));
                    0
                }
            }
            _ => {
                self.repeat = Some((way, crate::tune!(STICK_STEP_DELAY).max(0.0)));
                way
            }
        }
    }

    /// The hand's row held (a bar dragged along the list): the stick steps no further right
    /// while it is.
    pub fn hold_row(&mut self, held: bool) {
        self.held_row = held;
    }

    /// Where the hand points moved to `to` right of where the menu opened, as if the hand had
    /// moved there: its own moves go on from there.
    fn point_at(&mut self, to: f64) {
        if to.is_finite() {
            self.rest[0] -= to - self.hand[0];
            self.hand[0] = to;
        }
    }

    /// The stick's step sideways (`way` 1 right, −1 left), as the hand moving would: right from
    /// the groups into the list, then onto the row's buttons, then from one button to the next;
    /// left back through them to the plain row, then to the groups (never further: it does not
    /// close the menu). Where the hand points moves with it, so the hand goes on from there.
    fn stick_step(&mut self, way: i8, lists: &mut dyn Lists) {
        let into = crate::tune!(STICK_STEP_INTO).max(0.0);
        match (self.column, way > 0) {
            (Column::Categories, true) => self.point_at(crate::tune!(ITEMS_AT) + into),
            (Column::Categories, false) => {}
            (Column::Items, true) if !self.held_row => self.point_at(self.actions_from + into.min(0.002)),
            (Column::Items, true) => {}
            (Column::Items, false) => self.point_at(crate::tune!(ITEMS_AT) - crate::tune!(COLUMN_BACK) - into),
            (Column::Actions, true) => {
                let last = lists.actions(self.category, self.item).min(MAX_ACTIONS).saturating_sub(1);
                if self.action < last {
                    self.action_at = (self.action + 1) as f64;
                }
            }
            // From the first button: back on the plain row (the list's own step does it).
            (Column::Actions, false) => self.action_at = self.action as f64 - 1.0,
        }
    }

    /// The menu moved with the hand, now at `hand` in the room, by as far as the hand moved since
    /// it was last tracked: the hand is where it was on the menu, so nothing is picked by the
    /// move. For a hand doing something else meanwhile (holding the model).
    pub fn carry(&mut self, hand: [f64; 3]) {
        if !finite(hand) {
            return;
        }
        if let Some(last) = self.room {
            self.frame.origin = add(self.frame.origin, sub(hand, last));
        }
        self.room = Some(hand);
    }

    /// One frame: the hand at `hand` in the room, `dt` seconds on, `lists` what the app has to
    /// show. A hand not tracked leaves everything as it is, and the menu is where the hand comes
    /// back ([`Menu::carry`]).
    ///
    /// On the groups and in the list the hand's height moves the place under it on by its rise
    /// over [`reach`] and the column slides the other way; the place is taken with the arc's band
    /// ([`pick`]). Moved right past [`ITEMS_AT`] the lit group's list opens, the row it opens on
    /// level with the hand; past [`ACTIONS_AT`] the hand is on that row's buttons, the first, and
    /// every [`ACTION_STEP`] further on the next; back left of the first the plain row again.
    /// On the buttons its height still picks the row, and the same button is kept
    /// ([`Lists::same_action`], else the one at the same place). Back left of the list's
    /// threshold the group kept stands level with the hand again; left of the groups by
    /// [`CLOSE_AT`] the menu is to close ([`Moved::closed`]).
    pub fn update(&mut self, hand: [f64; 3], dt: f64, lists: &mut dyn Lists) -> Moved {
        let dt = if dt.is_finite() { dt.clamp(0.0, LONGEST_STEP) } else { 0.0 };
        let before = (self.column, self.category, self.item, self.action);
        let [right, rise] = self.track(hand, dt);
        let (places, jump, step) = self.stick_places(dt);
        let stick = (places, jump);
        // A list alone: the hand far enough either way closes it; otherwise always in the list
        // (the stick's steps sideways are the host's).
        if let Some([left, right_close]) = self.list_only {
            self.travel += right;
            if self.travel <= -left || self.travel >= right_close {
                return Moved { closed: true, ..Moved::default() };
            }
            let items = lists.items(0);
            if items > 0 {
                if self.column == Column::Categories {
                    self.open_items(self.hand[1], items);
                } else {
                    let [across, up] = self.hand;
                    self.in_list(across, right, up, rise, stick, items, lists);
                }
            }
            self.animate(dt);
            return Moved {
                column: false,
                place: self.column == Column::Items && before.0 == Column::Items && before.2 != self.item,
                closed: false,
            };
        }
        if step != 0 {
            self.stick_step(step, lists);
        }
        let [across, up] = self.hand;
        let categories = lists.categories().min(MAX_CATEGORIES);
        self.category = self.category.min(categories.saturating_sub(1));
        if self.column == Column::Categories {
            if across <= -crate::tune!(CLOSE_AT) {
                return Moved { closed: true, ..Moved::default() };
            }
            self.groups.follow(up, rise, crate::tune!(CATEGORY_PITCH), categories);
            self.groups.scroll(stick.0, stick.1, up, crate::tune!(CATEGORY_PITCH), categories);
            self.category = pick(self.category, self.groups.at, categories);
        }
        let in_list =
            across >= if self.column == Column::Categories { crate::tune!(ITEMS_AT) } else { crate::tune!(ITEMS_AT) - crate::tune!(COLUMN_BACK) };
        // The hand's group went from under it: it opens nothing until it has come back left.
        self.barred &= in_list;
        let items = if in_list && !self.barred && categories > 0 { lists.items(self.category) } else { 0 };
        if items == 0 {
            self.back_on_categories(up);
            // Nothing opens here: the groups come along with a hand that goes on to the right.
            self.come_along(across - crate::tune!(ITEMS_AT));
        } else if self.column == Column::Categories {
            self.open_items(up, items);
        } else {
            self.in_list(across, right, up, rise, stick, items, lists);
        }
        self.animate(dt);
        Moved {
            column: before.0 != self.column,
            place: match self.column {
                Column::Categories => before.1 != self.category,
                Column::Items => before.0 == Column::Items && before.2 != self.item,
                Column::Actions => before.0 == Column::Actions && (before.2 != self.item || before.3 != self.action),
            },
            closed: false,
        }
    }

    /// The hand this frame: how far right and up it moved on the menu's face since it was last
    /// tracked (nothing for a hand not tracked, or just back), and the menu following it in and
    /// out as the tool arc's row does: up to [`FOLLOW`], only while the hand moves across the
    /// menu's face faster than in or out, so a reach toward it leaves it where it is.
    fn track(&mut self, hand: [f64; 3], dt: f64) -> [f64; 2] {
        if !finite(hand) {
            self.lost = true;
            return [0.0; 2];
        }
        let back = std::mem::take(&mut self.lost);
        if back {
            self.carry(hand);
            self.velocity = [0.0; 3];
        }
        let Some(at) = self.frame.across_up(hand) else { return [0.0; 2] };
        if back {
            // Back where it pointed before, however the controller has turned meanwhile.
            self.rest = [at[0] + self.turned[0] - self.hand[0], at[1] + self.turned[1] - self.hand[1]];
        }
        // Where it points on the menu: its travel, and its controller's turn and tilt.
        let at = [at[0] - self.rest[0] + self.turned[0], at[1] - self.rest[1] + self.turned[1]];
        let [right, up, out] = self.frame.axes;
        if let Some(last) = self.room.filter(|_| dt > 0.0) {
            let now = scale(sub(hand, last), 1.0 / dt);
            if finite(now) {
                self.velocity = mix3(self.velocity, now, step(SPEED_RATE, dt));
            }
        }
        self.room = Some(hand);
        let across_speed = dot(self.velocity, right).hypot(dot(self.velocity, up));
        if across_speed > MOVING_SPEED && across_speed > dot(self.velocity, out).abs() {
            let pushed = self.ahead - dot(sub(hand, self.frame.origin), out);
            let follow = crate::tune!(FOLLOW).abs();
            self.depth = ease(self.depth, pushed.max(-follow).min(follow), step(FOLLOW_RATE, dt));
        }
        let moved = [at[0] - self.hand[0], at[1] - self.hand[1]];
        self.hand = at;
        moved
    }

    /// The hand in the list of `items`, on a row or on its buttons: its height picks the row, and
    /// how far right it is the button; the left stick (`stick`: [`Menu::stick_places`]) moves
    /// the list under it too.
    #[allow(clippy::too_many_arguments)]
    fn in_list(&mut self, across: f64, right: f64, up: f64, rise: f64, stick: (f64, Option<bool>), items: usize, lists: &mut dyn Lists) {
        let from = self.item.min(items - 1);
        self.list.follow(up, rise, crate::tune!(ROW_PITCH), items);
        self.list.scroll(stick.0, stick.1, up, crate::tune!(ROW_PITCH), items);
        self.item = pick(from, self.list.at, items);
        self.scroll_to = scrolled(self.scroll_to, self.item, items);
        // However fast the hand went, its row is among the ones drawn.
        let shown = (window(items) - 1) as f64;
        self.scroll = self.scroll.clamp(self.item as f64 - shown, self.item as f64).clamp(0.0, most_scroll(items));
        if self.column != Column::Actions {
            if across >= self.actions_from {
                if lists.actions(self.category, self.item) > 0 {
                    (self.action, self.action_at, self.column) = (0, 0.0, Column::Actions);
                } else {
                    // A row with no buttons: the menu comes along with a hand that goes on right.
                    self.come_along(across - self.actions_from);
                }
            }
            return;
        }
        // On another row: the same button where it has it, else the one at the same place.
        let same = if self.item == from { None } else { lists.same_action(self.category, from, self.action, self.item) };
        let Some(last) = lists.actions(self.category, self.item).min(MAX_ACTIONS).checked_sub(1) else {
            // A row with no buttons: the hand is on the plain row, and on the first button of the
            // next row that has some.
            self.leave_actions(across);
            return;
        };
        if self.item != from {
            // As far off that button's middle as the hand was off the one it left.
            let off = self.action_at - self.action as f64;
            self.action = same.unwrap_or(self.action).min(last);
            self.action_at = self.action as f64 + off;
        }
        let (at, most) = (self.action_at + right / crate::tune!(ACTION_STEP), last as f64 + END);
        // Past the last button the menu comes along with the hand: no travel back is lost.
        self.come_along((at - most) * crate::tune!(ACTION_STEP));
        self.action_at = at.min(most);
        if self.action_at < -KEEP_BAND {
            // Left of the first: its buttons open again where the first was level with the hand,
            // so a hand resting where it left them opens and closes nothing.
            self.leave_actions(across + KEEP_BAND * crate::tune!(ACTION_STEP));
        } else {
            self.action = pick(self.action.min(last), self.action_at, last + 1);
        }
    }

    /// The buttons changed under the hand (the design did): the button the hand is on is now the
    /// `action`th of its row. The hand stays as far off its middle as it was, so the menu glides
    /// to put it in front of the hand again. Nothing while the hand is not on a row's buttons.
    pub fn recolumn(&mut self, action: usize) {
        if self.column == Column::Actions && action != self.action && action < MAX_ACTIONS {
            self.action_at += action as f64 - self.action as f64;
            self.action = action;
        }
    }

    /// The hand is back on the plain row: its buttons open again once the hand is `from` right of
    /// where the menu opened, never nearer than [`ACTIONS_AT`].
    fn leave_actions(&mut self, from: f64) {
        self.actions_from = from.max(crate::tune!(ACTIONS_AT));
        self.column = Column::Items;
    }

    /// The hand went `by` further right than what it is on reaches (metres; nothing for less than
    /// that): the menu stands that much further right, drawn where it was and gliding after the
    /// hand, so the way back left is as short as ever.
    fn come_along(&mut self, by: f64) {
        if by.is_finite() && by > 0.0 {
            self.frame.origin = add(self.frame.origin, scale(self.frame.axes[0], by));
            self.hand[0] -= by;
            self.slide -= by;
        }
    }

    /// How far right of where it stands the menu is headed (metres), so that what the hand is on
    /// is in front of the hand sideways too: on the groups where it stands (the hand is within a
    /// list's threshold of the lit group, and moving off it to the left closes the menu); in the
    /// list as far left as puts the lit row's point [`ROW_REST`] along it in front of the hand
    /// (at least [`GROUPS_SHIFT`] left), so the pointer rests there; on a row's buttons as far as
    /// puts the place of their line the hand is at ([`ACTION_ASIDE`] beside it) in front of the
    /// hand, so the menu slides against the hand as it steps through them, as the tool arc's row
    /// does.
    fn slide_to(&self) -> f64 {
        match self.column {
            Column::Categories => 0.0,
            Column::Items => {
                let width = crate::tune!(ROW_GROWTH) * crate::tune!(ROW_HEIGHT) * ROW_ASPECT;
                let rest = crate::tune!(ITEMS_LEFT) + crate::tune!(ROW_REST).clamp(0.0, 1.0) * width;
                (self.hand[0] - rest).min(-crate::tune!(GROUPS_SHIFT))
            }
            Column::Actions => {
                let first =
                    crate::tune!(ITEMS_LEFT) + crate::tune!(ROW_GROWTH) * (crate::tune!(ROW_HEIGHT) * ROW_ASPECT - crate::tune!(ACTION_INSET));
                self.hand[0] + crate::tune!(ACTION_ASIDE) - first - self.action_at * crate::tune!(ACTION_PITCH)
            }
        }
    }

    /// Where the hand points on the menu, in the room, for the host to mark as it marks the tool
    /// arc's pointer (a dot, a ray bent to it): on the group, the row or the button the hand is
    /// on ([`Menu::point`]). `None` until the menu's cards were first pointed at.
    pub fn pointer(&self) -> Option<[f64; 3]> {
        self.end
    }

    /// The pointer's end this frame, `dt` seconds on, among this frame's `cards`
    /// ([`Menu::cards`]): on the card the hand is on (a button not drawn yet counts as its row,
    /// a row as its group), its middle, or for a row the point of it in front of the hand. As the
    /// hand comes onto another card the end eases there from where it was, as the tool arc's
    /// does (its time and its curve).
    pub fn point(&mut self, cards: &[Card], dt: f64) {
        let dt = if dt.is_finite() { dt.clamp(0.0, LONGEST_STEP) } else { 0.0 };
        let on = match self.column {
            Column::Categories => [Part::Category(self.category); 3],
            Column::Items => [Part::Item(self.item), Part::Item(self.item), Part::Category(self.category)],
            Column::Actions => [Part::Action(self.action), Part::Item(self.item), Part::Category(self.category)],
        };
        let Some(card) = on.iter().find_map(|part| cards.iter().find(|c| c.part == *part)) else { return };
        // A row is wide: the point of it in front of the hand, half its height inside its ends. A
        // group's icon is as deep as it is big (the sculpted ones): its front.
        let [right, _, out] = self.frame.axes;
        let (half, front) = match card.part {
            Part::Item(_) => ((card.height * (ROW_ASPECT - 1.0) * 0.5).max(0.0), 0.0),
            Part::Category(_) => (0.0, card.height * 0.5),
            _ => (0.0, 0.0),
        };
        let pointed = self.frame.point(self.hand[0], self.hand[1], 0.0);
        let aside = dot(sub(pointed, card.at), right).max(-half).min(half);
        let target = add(card.at, add(scale(right, aside), scale(out, front)));
        if self.end_on != Some(card.part) {
            self.blend = self.end.map(|from| (from, 0.0));
            self.end_on = Some(card.part);
        }
        let drawn = match self.blend {
            Some((from, time)) if time + dt < END_EASE => {
                self.blend = Some((from, time + dt));
                mix3(from, target, settled(time + dt))
            }
            _ => {
                self.blend = None;
                target
            }
        };
        if finite(drawn) {
            self.end = Some(drawn);
        }
    }

    /// The groups changed under the open menu (the design did: an undo, a delete): the group the
    /// hand was on is now the `category`th, or gone (`None`: the hand is back on the groups, on
    /// the one that took its place, and opens no list until it has come back left of the list's
    /// threshold). The groups stay where they stand under the hand.
    pub fn regroup(&mut self, category: Option<usize>) {
        match category {
            Some(now) => {
                let moved = now as f64 - self.category as f64;
                self.groups.at += moved;
                self.groups.top += moved * crate::tune!(CATEGORY_PITCH);
                self.groups.drawn += moved * crate::tune!(CATEGORY_PITCH);
                self.kept = self.kept.filter(|kept| kept.0 == self.category).map(|kept| (now, kept.1, kept.2));
                self.category = now;
            }
            None => {
                self.barred = self.column != Column::Categories;
                self.back_on_categories(self.hand[1]);
                self.kept = None;
            }
        }
    }

    /// The hand is back on the groups (or there is nothing to list): the group kept glides level
    /// with the hand again, and what the list showed is kept for that group.
    fn back_on_categories(&mut self, up: f64) {
        if self.column == Column::Categories {
            return;
        }
        self.kept = Some((self.category, self.item, self.scroll_to));
        self.groups.settle(self.category as f64, up, crate::tune!(CATEGORY_PITCH), true);
        self.actions_from = crate::tune!(ACTIONS_AT);
        self.column = Column::Categories;
    }

    /// The list opens for the lit group, holding `items`: on the item it was on when it last
    /// showed this group (else its first), that one level with the hand.
    fn open_items(&mut self, up: f64, items: usize) {
        let (item, scroll) = match self.kept {
            Some((category, item, scroll)) if category == self.category => (item.min(items - 1), scroll),
            _ => (0, 0.0),
        };
        // Still sliding away, it glides to where it now stands; gone, it appears there.
        let seen = self.shown[0] > 0.0;
        self.item = item;
        self.list.settle(item as f64, up, crate::tune!(ROW_PITCH), seen);
        self.scroll_to = scrolled(scroll, item, items);
        if !seen {
            self.scroll = self.scroll_to;
        }
        (self.action, self.action_at, self.actions_from) = (0, 0.0, crate::tune!(ACTIONS_AT));
        self.column = Column::Items;
    }

    /// The list slides in and away, the buttons appear and go, and each column eases to where it
    /// now stands, as the tool arc's row does.
    fn animate(&mut self, dt: f64) {
        let open = [self.column != Column::Categories, self.column == Column::Actions];
        for (shown, open) in self.shown.iter_mut().zip(open) {
            let moved = dt / crate::tune!(SLIDE_TIME);
            *shown = if open { (*shown + moved).min(1.0) } else { (*shown - moved).max(0.0) };
        }
        let k = step(EASE_RATE, dt);
        for strip in [&mut self.groups, &mut self.list] {
            strip.drawn = toward(strip.drawn, strip.top, k);
        }
        self.scroll = toward(self.scroll, self.scroll_to, k);
        self.slide = toward(self.slide, self.slide_to(), k);
    }

    /// Whether the list of `items` holds rows above, and below, the ones shown.
    pub fn more(&self, items: usize) -> [bool; 2] {
        [self.scroll > 0.02, self.scroll < most_scroll(items) - 0.02]
    }

    /// The menu's cards, for lists of `categories`, `items` and `actions` (the list's and the
    /// buttons' as they were last open, while they go):
    ///
    /// - each group's icon, the lit one bigger and nearer, with its name beside it while the list
    ///   is not open; all moved [`GROUPS_SHIFT`] left as the list opens;
    /// - the list's rows around the one the hand is on (at most [`MAX_ROWS`] whole, one more at
    ///   an end while it scrolls, small as it comes in or goes), the lit one bigger, the others
    ///   faded while the hand is on the lit one's buttons, with a mark over and under the list
    ///   where it holds more;
    /// - the lit row's buttons in line at its right end, the first where the row draws its eye,
    ///   the one the hand is on bigger with its name above it.
    ///
    /// The place the hand is on stands level with the hand. Everything shrinks as the hand nears
    /// closing the menu ([`Menu::closing`]), and stands [`Menu::depth`] further from the head.
    pub fn cards(&self, categories: usize, items: usize, actions: usize) -> Vec<Card> {
        let mut out = Vec::new();
        let [list, acts] = self.shown.map(smoothstep);
        let whole = 1.0 - (1.0 - crate::tune!(CLOSE_SMALL)) * self.closing();
        // The whole menu slid sideways, so that what the hand is on is in front of the hand.
        let shift = self.slide;
        let card = |part: Part, across: f64, up: f64, risen: f64, height: f64, lit: bool, faded: bool| Card {
            part,
            at: self.frame.point(across, up, risen * crate::tune!(LIT_RISE) - self.depth),
            height,
            lit,
            faded,
        };
        let risen = |lit: bool| if lit { 1.0 } else { 0.0 };
        // A list alone has no groups.
        let categories = if self.list_only.is_some() { 0 } else { categories };
        for i in 0..categories.min(MAX_CATEGORIES) {
            let lit = i == self.category;
            let up = self.groups.drawn - i as f64 * crate::tune!(CATEGORY_PITCH);
            let size = crate::tune!(CATEGORY_SIZE) * whole * if lit { crate::tune!(CATEGORY_GROWTH) } else { 1.0 };
            out.push(card(Part::Category(i), shift, up, risen(lit), size, lit, false));
            // The names fold away as the list slides in over them.
            let share = (1.0 - list) * whole;
            if share > 0.05 {
                let height = crate::tune!(NAME_HEIGHT) * share;
                let left = shift + crate::tune!(CATEGORY_SIZE) * 0.5 + crate::tune!(NAME_GAP);
                out.push(card(Part::Name(i), left + height * NAME_ASPECT * 0.5, up, risen(lit), height, lit, false));
            }
        }
        if items == 0 || list <= 0.01 {
            return out;
        }
        let focus = self.column == Column::Actions;
        let shown = window(items) as f64;
        let left = shift + crate::tune!(ITEMS_LEFT) - (1.0 - list) * crate::tune!(SLIDE_FROM);
        let size = (crate::tune!(SLIDE_SMALL) + (1.0 - crate::tune!(SLIDE_SMALL)) * list) * whole;
        let first = (self.scroll - 1.0).ceil().max(0.0) as usize;
        let last = ((self.scroll + shown).floor().max(0.0) as usize).min(items - 1);
        for i in first..=last {
            // How far down from the first row shown, and how much of it is inside the list.
            let slot = i as f64 - self.scroll;
            let inside = (slot + 1.0).min(shown - slot).clamp(0.0, 1.0);
            if inside < 0.05 {
                continue;
            }
            let lit = i == self.item;
            let height = crate::tune!(ROW_HEIGHT) * size * inside * if lit { crate::tune!(ROW_GROWTH) } else { 1.0 };
            let up = self.list.drawn - i as f64 * crate::tune!(ROW_PITCH);
            out.push(card(Part::Item(i), left + height * ROW_ASPECT * 0.5, up, risen(lit), height, lit, focus && !lit));
        }
        let middle = left + crate::tune!(ROW_HEIGHT) * ROW_ASPECT * size * 0.5;
        for (up, more, slot) in [(true, self.more(items)[0], self.scroll - 0.75), (false, self.more(items)[1], self.scroll + shown - 0.25)] {
            if more {
                out.push(card(
                    Part::More { up },
                    middle,
                    self.list.drawn - slot * crate::tune!(ROW_PITCH),
                    0.0,
                    crate::tune!(MORE_SIZE) * size,
                    false,
                    focus,
                ));
            }
        }
        if acts > 0.01 {
            let row = self.list.drawn - self.item as f64 * crate::tune!(ROW_PITCH);
            let first = left + crate::tune!(ROW_GROWTH) * size * (crate::tune!(ROW_HEIGHT) * ROW_ASPECT - crate::tune!(ACTION_INSET));
            let size = (crate::tune!(SLIDE_SMALL) + (1.0 - crate::tune!(SLIDE_SMALL)) * acts) * whole;
            for k in 0..actions.min(MAX_ACTIONS) {
                let lit = focus && k == self.action;
                let height = crate::tune!(ACTION_SIZE) * size * if lit { crate::tune!(ACTION_GROWTH) } else { 1.0 };
                let across = first + k as f64 * crate::tune!(ACTION_PITCH);
                out.push(card(Part::Action(k), across, row, 2.0 + risen(lit), height, lit, false));
                if lit {
                    // Its name's line stands just clear of it (the line's board is 0.8 of it tall).
                    let name = crate::tune!(ACTION_NAME_HEIGHT) * size;
                    let above = height * 0.5 + crate::tune!(ACTION_NAME_GAP) + name * 0.4;
                    out.push(card(Part::ActionName(k), across, row + above, 4.0, name, true, false));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A head 1.6 m up at the room's middle and a hand in front of it, lower and to the left.
    const HEAD: [f64; 3] = [0.0, 1.6, 0.0];
    const HAND: [f64; 3] = [-0.2, 1.2, -0.4];

    /// How far the hand goes for one group, and for one row (metres).
    const GROUP: f64 = reach(CATEGORY_PITCH);
    const ROW: f64 = reach(ROW_PITCH);

    /// One headset frame (seconds).
    const FRAME: f64 = 0.011;

    /// Lists of fixed lengths: `items` in every group but the empty one, and on every item
    /// `actions` buttons, or the named ones of `buttons`.
    struct Fixed {
        categories: usize,
        items: usize,
        actions: usize,
        /// The group that holds nothing.
        empty: Option<usize>,
        /// Each item's buttons by name, where the items differ.
        buttons: Option<Vec<Vec<&'static str>>>,
        /// How often the items and the actions were asked for.
        asked: [usize; 2],
    }

    impl Fixed {
        fn new(categories: usize, items: usize, actions: usize) -> Fixed {
            Fixed { categories, items, actions, empty: None, buttons: None, asked: [0; 2] }
        }
    }

    impl Lists for Fixed {
        fn categories(&mut self) -> usize {
            self.categories
        }
        fn items(&mut self, category: usize) -> usize {
            self.asked[0] += 1;
            if self.empty == Some(category) { 0 } else { self.items }
        }
        fn actions(&mut self, _: usize, item: usize) -> usize {
            self.asked[1] += 1;
            match &self.buttons {
                Some(buttons) => buttons.get(item).map_or(0, Vec::len),
                None => self.actions,
            }
        }
        fn same_action(&mut self, _: usize, from: usize, action: usize, to: usize) -> Option<usize> {
            let buttons = self.buttons.as_ref()?;
            let name = buttons.get(from)?.get(action)?;
            buttons.get(to)?.iter().position(|other| other == name)
        }
    }

    /// A menu opened at [`HAND`] on group `category` of `lists`.
    fn opened(lists: &Fixed, category: usize) -> Menu {
        Menu::open(HAND, HEAD, None, lists.categories, category).expect("the menu opens")
    }

    /// The hand `across` right and `up` up of the menu's origin, as far in front of its face as
    /// it was when the menu opened.
    fn hand_at(menu: &Menu, across: f64, up: f64) -> [f64; 3] {
        menu.frame().point(across, up, AHEAD)
    }

    /// The hand moved to `across`, `up` in one frame.
    fn go(menu: &mut Menu, lists: &mut Fixed, across: f64, up: f64) -> Moved {
        let hand = hand_at(menu, across, up);
        menu.update(hand, FRAME, lists)
    }

    /// The hand held where it is until everything has come to rest.
    fn rest(menu: &mut Menu, lists: &mut Fixed) {
        let [across, up] = menu.hand();
        for _ in 0..120 {
            assert_eq!(go(menu, lists, across, up), Moved::default(), "a hand at rest moves nothing");
        }
    }

    /// The card of `part` among the menu's, for the lists' lengths now.
    fn card(menu: &Menu, lists: &mut Fixed, part: Part) -> Card {
        let actions = lists.actions(0, menu.item());
        let cards = menu.cards(lists.categories, lists.items, actions);
        *cards.iter().find(|c| c.part == part).unwrap_or_else(|| panic!("no {part:?} among {cards:?}"))
    }

    /// How far right and up of the menu's origin `card` stands.
    fn place(menu: &Menu, card: &Card) -> [f64; 2] {
        menu.frame().across_up(card.at).expect("a place")
    }

    /// The rows shown.
    fn rows(menu: &Menu, lists: &Fixed) -> Vec<usize> {
        menu.cards(lists.categories, lists.items, 0).iter().filter_map(|c| if let Part::Item(i) = c.part { Some(i) } else { None }).collect()
    }

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    const MOVED: Moved = Moved { column: false, place: true, closed: false };
    const COLUMN: Moved = Moved { column: true, place: false, closed: false };

    /// The menu stands upright past the hand, its face toward the head across the floor, the
    /// hand level with its origin; straight under the head it faces the way the head does, and
    /// with nowhere to face, or numbers that are not, there is none.
    #[test]
    fn the_menu_stands_upright_past_the_hand_facing_the_head() {
        let frame = Frame::facing(HAND, HEAD, None).expect("a frame");
        let [right, up, out] = frame.axes;
        assert_eq!(up, UP, "upright whatever the head's height");
        assert!(out[1].abs() < 1e-12 && dot(out, sub(HEAD, HAND)) > 0.0, "toward the head, level: {out:?}");
        assert!(close(cross(right, up), out), "right-handed: right × up is out");
        assert!(close(frame.origin, sub(HAND, scale(out, AHEAD))), "past the hand, away from the head");
        let at = frame.across_up(HAND).expect("the hand's place");
        assert!(at[0].abs() < 1e-12 && at[1].abs() < 1e-12, "the hand is where it opened: {at:?}");
        let moved = frame.across_up(add(HAND, add(scale(right, 0.05), scale(up, -0.03)))).expect("a place");
        assert!((moved[0] - 0.05).abs() < 1e-12 && (moved[1] + 0.03).abs() < 1e-12);
        // Seen from the head, the menu's right is the head's right: a head looking down −Z at a
        // hand straight ahead has the menu's right along +X.
        let ahead = Frame::facing([0.0, 1.2, -0.4], HEAD, None).expect("a frame");
        assert!(close(ahead.axes[0], [1.0, 0.0, 0.0]) && close(ahead.axes[2], [0.0, 0.0, 1.0]));
        // Straight under the head: the head's own back, laid level.
        let under = Frame::facing([0.0, 1.0, 0.0], HEAD, Some([0.0, 0.6, 0.8])).expect("faces as the head does");
        assert!(close(under.axes[2], [0.0, 0.0, 1.0]));
        assert_eq!(Frame::facing([0.0, 1.0, 0.0], HEAD, None), None, "nowhere to face");
        assert_eq!(Frame::facing([0.0, 1.0, 0.0], HEAD, Some([0.0, 1.0, 0.0])), None, "a head looking straight down");
        assert_eq!(Frame::facing([f64::NAN, 1.0, 0.0], HEAD, None), None);
        assert_eq!(Frame::facing(HAND, [0.0, f64::INFINITY, 0.0], None), None);
        assert_eq!(frame.across_up([0.0, f64::NAN, 0.0]), None);
    }

    /// The menu moves as the tool arc does: its columns slide as far against the hand as the
    /// arc's row does out of the box, it follows the hand in and out as far, and the hand keeps
    /// its place until it is the arc's band past it; it never takes a place the list lacks.
    #[test]
    fn the_menu_moves_as_the_tool_arc_does() {
        let arc = crate::tool_arc::Settings::default();
        assert_eq!((SLIDE, FOLLOW), (arc.slide, arc.follow));
        let share = 1.0 / (1.0 + SLIDE);
        assert!(
            (GROUP - CATEGORY_PITCH * share).abs() < 1e-12 && (ROW - ROW_PITCH * share).abs() < 1e-12,
            "a place every 1 / (1 + slide) of the pitch"
        );
        assert_eq!(pick(2, 2.4, 5), 2);
        assert_eq!(pick(2, 2.0 + KEEP_BAND - 1e-9, 5), 2, "just inside the band: still");
        assert_eq!(pick(2, 2.61, 5), 3, "past it: the next");
        assert_eq!(pick(3, 2.61, 5), 3, "and back only once well past the middle the other way");
        assert_eq!(pick(3, 2.39, 5), 2);
        assert_eq!(pick(0, 3.2, 5), 3, "a hand that jumped takes the nearest");
        assert_eq!((pick(0, -7.0, 5), pick(0, 70.0, 5)), (0, 4), "never past the ends");
        assert_eq!(pick(9, 1.0, 3), 1, "a place the list no longer has counts as its last");
        assert_eq!((pick(0, 1.0, 0), pick(3, f64::NAN, 5), pick(1, f64::INFINITY, 5)), (0, 3, 1), "nothing to take, or no place: as it was");
    }

    /// A list shows ten rows at most, around the row the hand is on: three more in sight above
    /// it and below it while the list goes on that way, the first or the last rows at its ends.
    #[test]
    fn a_list_shows_ten_rows_around_the_hands() {
        assert_eq!((window(0), window(4), window(10), window(25)), (0, 4, 10, 10));
        assert_eq!((most_scroll(4), most_scroll(10), most_scroll(25)), (0.0, 0.0, 15.0));
        assert_eq!((scrolled(0.0, 7, 8), scrolled(5.0, 3, 10)), (0.0, 0.0), "a short list never scrolls");
        assert_eq!((scrolled(0.0, 0, 25), scrolled(0.0, 6, 25)), (0.0, 0.0), "in the first rows: from the top");
        assert_eq!(scrolled(0.0, 7, 25), 1.0, "three rows kept in sight below the hand's");
        assert_eq!(scrolled(0.0, 14, 25), 8.0);
        assert_eq!((scrolled(8.0, 12, 25), scrolled(8.0, 11, 25)), (8.0, 8.0), "it stays while the hand's row is well inside");
        assert_eq!(scrolled(8.0, 10, 25), 7.0, "three rows kept in sight above it");
        assert_eq!((scrolled(8.0, 24, 25), scrolled(40.0, 24, 25)), (15.0, 15.0), "the last rows at the end");
        assert_eq!((scrolled(15.0, 1, 25), scrolled(f64::NAN, 0, 25), scrolled(3.0, 0, 0)), (0.0, 0.0, 0.0));
        assert_eq!(scrolled(0.0, 99, 12), 2.0, "an item past the end counts as the last");
    }

    /// The hand's height picks the group, a group every third of their pitch, and the column
    /// slides the other way twice as far as the hand goes, so the group the hand is on stands
    /// level with it. Pushed past an end the column comes along, and no travel back is lost.
    #[test]
    fn the_hands_height_picks_the_group_as_the_column_slides_against_it() {
        let mut lists = Fixed::new(5, 3, 2);
        let mut menu = opened(&lists, 4);
        assert_eq!((menu.column(), menu.category()), (Column::Categories, 4));
        assert_eq!(go(&mut menu, &mut lists, 0.0, 0.0), Moved::default(), "where it opened: the group it opened on");
        let opened_at = place(&menu, &card(&menu, &mut lists, Part::Category(4)))[1];
        assert!(opened_at.abs() < 1e-9, "level with the hand");
        // A group's travel up: the one above, with a tick.
        assert_eq!(go(&mut menu, &mut lists, 0.0, GROUP), MOVED);
        assert_eq!(menu.category(), 3);
        rest(&mut menu, &mut lists);
        let height = |menu: &Menu, lists: &mut Fixed, i: usize| place(menu, &card(menu, lists, Part::Category(i)))[1];
        assert!((height(&menu, &mut lists, 3) - GROUP).abs() < 1e-9, "the group the hand is on is level with it");
        assert!((height(&menu, &mut lists, 4) + SLIDE * GROUP).abs() < 1e-9, "the column slid down twice the hand's rise");
        // Between two it stays, until it is 0.6 of a place past.
        assert_eq!(go(&mut menu, &mut lists, 0.0, GROUP * 1.5), Moved::default());
        assert_eq!(go(&mut menu, &mut lists, 0.0, GROUP * 1.65), MOVED);
        assert_eq!(menu.category(), 2);
        // Far above them all: the first, and the column comes along; back down, the next at once.
        go(&mut menu, &mut lists, 0.0, 5.0);
        assert_eq!(menu.category(), 0);
        rest(&mut menu, &mut lists);
        assert!((height(&menu, &mut lists, 0) - (5.0 - END * CATEGORY_PITCH)).abs() < 1e-9, "half a place under the hand, wherever it went");
        go(&mut menu, &mut lists, 0.0, 5.0 - GROUP * 1.2);
        assert_eq!(menu.category(), 1, "no travel is lost past the end");
        go(&mut menu, &mut lists, 0.0, -5.0);
        assert_eq!(menu.category(), 4, "below them all: the last");
        assert_eq!(lists.asked[0], 0, "on the groups no list is asked for");
    }

    /// A long list needs little travel: its tenth row is under nine centimetres down, its
    /// twenty-fifth under twenty-three, a tick for each row, the row the hand is on level with it.
    /// Ten rows show around that row, with a mark where the list goes on.
    #[test]
    fn a_long_list_needs_little_travel() {
        let mut lists = Fixed::new(2, 25, 2);
        let mut menu = opened(&lists, 0);
        let x = ITEMS_AT + 0.01;
        assert_eq!(go(&mut menu, &mut lists, x, 0.0), COLUMN);
        assert_eq!((menu.item(), menu.scroll(), menu.more(25)), (0, 0.0, [false, true]));
        rest(&mut menu, &mut lists);
        assert_eq!(rows(&menu, &lists), (0..10).collect::<Vec<_>>(), "the first ten");
        // Nine rows' travel down in one go: the tenth row.
        const { assert!(ROW < 0.5 * ROW_PITCH, "less than half a row's height of travel a row") };
        assert_eq!(go(&mut menu, &mut lists, x, -9.0 * ROW), MOVED);
        assert_eq!(menu.item(), 9);
        rest(&mut menu, &mut lists);
        assert_eq!((menu.scroll(), menu.more(25)), (3.0, [true, true]), "three rows in sight past it");
        assert_eq!(rows(&menu, &lists), (3..13).collect::<Vec<_>>());
        let lit = card(&menu, &mut lists, Part::Item(9));
        assert!(lit.lit && (place(&menu, &lit)[1] + 9.0 * ROW).abs() < 1e-9, "level with the hand");
        let above = card(&menu, &mut lists, Part::Item(8));
        assert!((place(&menu, &above)[1] - place(&menu, &lit)[1] - ROW_PITCH).abs() < 1e-9 && !above.lit, "its neighbour a pitch above");
        // Row by row to the last: a tick each.
        let mut ticks = 0;
        for n in 10..25 {
            ticks += usize::from(go(&mut menu, &mut lists, x, -(n as f64) * ROW) == MOVED);
            assert!(rows(&menu, &lists).len() <= MAX_ROWS + 1 && rows(&menu, &lists).contains(&menu.item()), "{n}");
        }
        assert_eq!((ticks, menu.item()), (15, 24));
        rest(&mut menu, &mut lists);
        assert_eq!((menu.scroll(), menu.more(25)), (15.0, [true, false]));
        assert_eq!(rows(&menu, &lists), (15..25).collect::<Vec<_>>(), "the last ten, whole");
        let cards = menu.cards(2, 25, 0);
        assert_eq!(cards.iter().filter(|c| matches!(c.part, Part::More { .. })).count(), 1, "more above only");
        // Pushed far past the end the list comes along; back up, the row above at once.
        go(&mut menu, &mut lists, x, -24.0 * ROW - 0.1);
        assert_eq!(menu.item(), 24);
        go(&mut menu, &mut lists, x, -24.0 * ROW - 0.1 + 1.2 * ROW);
        assert_eq!(menu.item(), 23);
        // A list that got shorter under the hand (an undo) keeps its row and scroll inside it.
        lists.items = 12;
        go(&mut menu, &mut lists, x, -24.0 * ROW - 0.1 + 1.2 * ROW);
        rest(&mut menu, &mut lists);
        assert!(menu.item() < 12 && menu.scroll() <= 2.0, "{} {}", menu.item(), menu.scroll());
    }

    /// Moving right past the first threshold opens the list on its first item, level with the
    /// hand; past the second the hand is on that row's buttons, the first, and each step further
    /// right on the next, with the arc's band between two; back left it steps back, then is on
    /// the plain row, and a hand resting there opens and closes nothing.
    #[test]
    fn moving_right_opens_the_list_then_steps_through_the_rows_buttons() {
        let mut lists = Fixed::new(3, 6, 3);
        let mut menu = opened(&lists, 1);
        go(&mut menu, &mut lists, ITEMS_AT - 0.005, 0.0);
        assert_eq!(menu.column(), Column::Categories);
        assert_eq!(go(&mut menu, &mut lists, ITEMS_AT + 0.005, 0.0), COLUMN);
        assert_eq!((menu.column(), menu.category(), menu.item()), (Column::Items, 1, 0), "the first item, level with the hand");
        assert_eq!(go(&mut menu, &mut lists, ITEMS_AT + 0.005, -2.0 * ROW), MOVED);
        assert_eq!((menu.category(), menu.item()), (1, 2), "the group does not follow the height");
        assert_eq!(lists.asked[1], 0, "the buttons are not asked for before the hand reaches for them");
        // Resting on the list's threshold closes nothing; well back of it, the groups.
        go(&mut menu, &mut lists, ITEMS_AT - COLUMN_BACK + 0.001, -2.0 * ROW);
        assert_eq!(menu.column(), Column::Items);
        // Further right: the row's buttons, the first.
        let a = ACTIONS_AT + 0.001;
        assert_eq!(go(&mut menu, &mut lists, a, -2.0 * ROW), COLUMN);
        assert_eq!((menu.column(), menu.item(), menu.action()), (Column::Actions, 2, 0));
        assert_eq!(go(&mut menu, &mut lists, a + ACTION_STEP, -2.0 * ROW), MOVED);
        assert_eq!(menu.action(), 1, "a step right: the next");
        assert_eq!(go(&mut menu, &mut lists, a + 1.5 * ACTION_STEP, -2.0 * ROW), Moved::default(), "between two: it stays");
        assert_eq!(go(&mut menu, &mut lists, a + 1.65 * ACTION_STEP, -2.0 * ROW), MOVED);
        assert_eq!(menu.action(), 2);
        // Far past the last it stays on the last, and the menu comes along with the hand: where it
        // stands has moved right, the hand half a step past the last button, so a step back is
        // the one before at once.
        let stood = menu.frame().origin;
        go(&mut menu, &mut lists, a + 9.0 * ACTION_STEP, -2.0 * ROW);
        assert_eq!(menu.action(), 2);
        let came = dot(sub(menu.frame().origin, stood), menu.frame().axes[0]);
        assert!((came - (9.0 - 2.0 - END) * ACTION_STEP).abs() < 1e-9, "{came}");
        let far = menu.hand()[0];
        assert!((far - (a + (2.0 + END) * ACTION_STEP)).abs() < 1e-9, "{far}");
        assert_eq!(go(&mut menu, &mut lists, far - 1.2 * ACTION_STEP, -2.0 * ROW), MOVED);
        assert_eq!(menu.action(), 1);
        go(&mut menu, &mut lists, far - 2.5 * ACTION_STEP, -2.0 * ROW);
        assert_eq!((menu.column(), menu.action()), (Column::Actions, 0), "the first");
        // Half a step left of the first it is still on it; a little more, the plain row.
        assert_eq!(go(&mut menu, &mut lists, far - 3.0 * ACTION_STEP, -2.0 * ROW), Moved::default());
        assert_eq!(go(&mut menu, &mut lists, far - 3.2 * ACTION_STEP, -2.0 * ROW), COLUMN);
        assert_eq!((menu.column(), menu.item()), (Column::Items, 2));
        // Resting there, or a little right, opens nothing; back where the first was, its buttons.
        assert_eq!(go(&mut menu, &mut lists, far - 2.8 * ACTION_STEP, -2.0 * ROW), Moved::default());
        assert_eq!(go(&mut menu, &mut lists, far - 2.5 * ACTION_STEP, -2.0 * ROW), COLUMN);
        assert_eq!((menu.column(), menu.action()), (Column::Actions, 0));
        // Back left a little: the plain row; all the way: the groups, on the group it was on.
        assert_eq!(go(&mut menu, &mut lists, ITEMS_AT + 0.005, -2.0 * ROW), COLUMN);
        assert_eq!((menu.column(), menu.item()), (Column::Items, 2));
        assert_eq!(go(&mut menu, &mut lists, 0.0, -2.0 * ROW), COLUMN);
        assert_eq!((menu.column(), menu.category()), (Column::Categories, 1));
        // From there its height picks the group again, and its list comes back as it was left.
        go(&mut menu, &mut lists, 0.0, -2.0 * ROW - GROUP);
        assert_eq!(menu.category(), 2);
        go(&mut menu, &mut lists, 0.0, -2.0 * ROW);
        go(&mut menu, &mut lists, ITEMS_AT + 0.005, -2.0 * ROW);
        assert_eq!((menu.category(), menu.item()), (1, 2), "as it was left");
    }

    /// On a row's buttons the hand's height still picks the row, and the same button is kept:
    /// the one of that name where the row has it, else the one at the same place, the row's last
    /// where it has fewer; a row with none has the hand on the plain row. The other rows are out
    /// of focus meanwhile, and the buttons stand in line at the row's end, the lit one named
    /// above it.
    #[test]
    fn moving_down_on_the_buttons_keeps_the_button() {
        let buttons = vec![vec!["eye", "edit", "delete"], vec!["edit", "delete"], vec!["eye"], vec![], vec!["eye", "edit"]];
        let mut lists = Fixed { buttons: Some(buttons), ..Fixed::new(2, 5, 0) };
        let mut menu = opened(&lists, 0);
        go(&mut menu, &mut lists, ITEMS_AT + 0.01, 0.0);
        let a = ACTIONS_AT + 0.001;
        go(&mut menu, &mut lists, a, 0.0);
        go(&mut menu, &mut lists, a + 2.0 * ACTION_STEP, 0.0);
        assert_eq!((menu.column(), menu.item(), menu.action()), (Column::Actions, 0, 2), "Delete of the first row");
        // A row down: its Delete, which is its second button.
        assert_eq!(go(&mut menu, &mut lists, a + 2.0 * ACTION_STEP, -ROW), MOVED);
        assert_eq!((menu.column(), menu.item(), menu.action()), (Column::Actions, 1, 1));
        // From there a step left is the button before it, wherever the hand is.
        go(&mut menu, &mut lists, a + ACTION_STEP, -ROW);
        assert_eq!(menu.action(), 0, "Edit");
        rest(&mut menu, &mut lists);
        // The other rows are out of focus; the buttons in line at the row's end.
        let cards = menu.cards(2, 5, 2);
        for c in cards.iter().filter(|c| matches!(c.part, Part::Item(_))) {
            assert_eq!(c.faded, c.part != Part::Item(1), "{:?}", c.part);
        }
        let row = *cards.iter().find(|c| c.part == Part::Item(1)).expect("the row");
        let tiles: Vec<&Card> = cards.iter().filter(|c| matches!(c.part, Part::Action(_))).collect();
        assert_eq!(tiles.len(), 2);
        let (first, second) = (place(&menu, tiles[0]), place(&menu, tiles[1]));
        assert!((first[1] - place(&menu, &row)[1]).abs() < 1e-9 && (second[1] - first[1]).abs() < 1e-9, "in the row");
        let right_edge = place(&menu, &row)[0] + row.height * ROW_ASPECT * 0.5;
        assert!((right_edge - first[0] - ROW_GROWTH * ACTION_INSET).abs() < 1e-9, "the first where the row draws its eye");
        assert!((second[0] - first[0] - ACTION_PITCH).abs() < 1e-9 && second[0] - ACTION_SIZE * 0.5 > right_edge, "the next past the row's end");
        assert!(tiles[0].lit && !tiles[1].lit && (tiles[0].height - ACTION_SIZE * ACTION_GROWTH).abs() < 1e-12 && tiles[1].height == ACTION_SIZE);
        let name = cards.iter().find(|c| c.part == Part::ActionName(0)).expect("its name");
        assert!((place(&menu, name)[0] - first[0]).abs() < 1e-9 && place(&menu, name)[1] > first[1] + tiles[0].height * 0.5, "above it");
        assert_eq!(cards.iter().filter(|c| matches!(c.part, Part::ActionName(_))).count(), 1);
        // A row down: no Edit there, so the button at the same place, its eye.
        go(&mut menu, &mut lists, a + ACTION_STEP, -2.0 * ROW);
        assert_eq!((menu.column(), menu.item(), menu.action()), (Column::Actions, 2, 0));
        // Back up two rows on the eye: the first row's eye.
        go(&mut menu, &mut lists, a + ACTION_STEP, 0.0);
        assert_eq!((menu.item(), menu.action()), (0, 0));
        // To its Delete, then two rows down: the third row has one button, its last is taken.
        go(&mut menu, &mut lists, a + 3.0 * ACTION_STEP, 0.0);
        assert_eq!(menu.action(), 2);
        go(&mut menu, &mut lists, a + 3.0 * ACTION_STEP, -2.0 * ROW);
        assert_eq!((menu.item(), menu.action()), (2, 0));
        // The row below has no buttons: the hand is on the plain row, and nothing is out of focus.
        assert_eq!(go(&mut menu, &mut lists, a + 3.0 * ACTION_STEP, -3.0 * ROW), COLUMN);
        assert_eq!((menu.column(), menu.item()), (Column::Items, 3));
        rest(&mut menu, &mut lists);
        assert!(menu.cards(2, 5, 0).iter().all(|c| !c.faded && !matches!(c.part, Part::Action(_) | Part::ActionName(_))));
        // On to a row that has some: its buttons again, the first.
        assert_eq!(go(&mut menu, &mut lists, a + 3.0 * ACTION_STEP + 1e-9, -4.0 * ROW), COLUMN);
        assert_eq!((menu.column(), menu.item(), menu.action()), (Column::Actions, 4, 0));
    }

    /// Moving left past the groups, and a little more, closes the menu, which shrinks as the
    /// hand nears that; coming back from the list to the groups, even well past them, does not.
    #[test]
    fn moving_left_past_the_groups_and_a_little_more_closes_the_menu() {
        let mut lists = Fixed::new(3, 4, 2);
        let mut menu = opened(&lists, 1);
        go(&mut menu, &mut lists, ITEMS_AT + 0.01, 0.0);
        assert_eq!(menu.column(), Column::Items);
        // Back from the list in one sweep to just short of closing: on the groups, still open.
        let back = go(&mut menu, &mut lists, -CLOSE_AT + 0.005, 0.0);
        assert_eq!((back, menu.column()), (COLUMN, Column::Categories));
        assert_eq!(go(&mut menu, &mut lists, -CLOSE_AT + 0.005, 0.0), Moved::default(), "resting there closes nothing");
        // It has shrunk nearly as far as it goes.
        assert!((menu.closing() - 0.875).abs() < 1e-9, "{}", menu.closing());
        rest(&mut menu, &mut lists);
        let icon = card(&menu, &mut lists, Part::Category(0));
        assert!((icon.height - CATEGORY_SIZE * (1.0 - 0.5 * 0.875)).abs() < 1e-9, "{}", icon.height);
        // Up to the dead band's end nothing shrinks.
        go(&mut menu, &mut lists, -CLOSE_FROM + 0.001, 0.0);
        assert_eq!((menu.closing(), card(&menu, &mut lists, Part::Category(0)).height), (0.0, CATEGORY_SIZE));
        // A little more than just short: closed.
        assert_eq!(go(&mut menu, &mut lists, -CLOSE_AT - 0.001, 0.0), Moved { closed: true, ..Moved::default() });
        // Not from a row's buttons in one frame, however far left the hand is: the groups first.
        let mut menu = opened(&lists, 1);
        go(&mut menu, &mut lists, ITEMS_AT + 0.01, 0.0);
        go(&mut menu, &mut lists, ACTIONS_AT + 0.01, 0.0);
        assert_eq!(menu.column(), Column::Actions);
        assert_eq!(go(&mut menu, &mut lists, -0.3, 0.0), COLUMN);
        assert_eq!(menu.column(), Column::Categories);
        assert!(go(&mut menu, &mut lists, -0.3, 0.0).closed);
        const { assert!(CLOSE_FROM < CLOSE_AT && CLOSE_AT > COLUMN_BACK, "a dead band, then the close") };
    }

    /// A group with nothing in it opens no list, and an item with no buttons none.
    #[test]
    fn nothing_to_show_opens_nothing() {
        let mut lists = Fixed { empty: Some(0), ..Fixed::new(3, 4, 0) };
        let mut menu = opened(&lists, 0);
        go(&mut menu, &mut lists, 0.2, 0.0);
        assert_eq!(menu.column(), Column::Categories, "an empty group");
        go(&mut menu, &mut lists, 0.0, -GROUP);
        go(&mut menu, &mut lists, 0.2, -GROUP);
        assert_eq!((menu.column(), menu.category()), (Column::Items, 1));
        go(&mut menu, &mut lists, 0.2, -GROUP);
        assert_eq!(menu.column(), Column::Items, "no buttons: the hand stays on the row");
        // The group emptied under the hand (an undo): back to the groups.
        lists.empty = Some(1);
        go(&mut menu, &mut lists, 0.2, -GROUP);
        assert_eq!(menu.column(), Column::Categories);
        // No groups at all: nothing is taken and nothing asked for.
        let mut none = Fixed::new(0, 4, 2);
        let mut menu = opened(&none, 3);
        assert_eq!(go(&mut menu, &mut none, 0.3, -0.2), Moved::default());
        assert_eq!((menu.column(), menu.category(), none.asked), (Column::Categories, 0, [0, 0]));
        assert!(menu.cards(0, 0, 0).is_empty());
    }

    /// The groups changing under the open menu keep the hand on its group where that is still
    /// there, at its new place, the groups standing where they did under the hand; where it is
    /// gone the hand is back on the groups, and opens no list until it has come back left.
    #[test]
    fn the_hand_keeps_its_group_when_the_groups_change() {
        let mut lists = Fixed::new(4, 6, 2);
        let mut menu = opened(&lists, 2);
        let x = ITEMS_AT + 0.01;
        go(&mut menu, &mut lists, x, 0.0);
        go(&mut menu, &mut lists, x, -ROW);
        assert_eq!((menu.column(), menu.category(), menu.item()), (Column::Items, 2, 1));
        rest(&mut menu, &mut lists);
        let stood = card(&menu, &mut lists, Part::Category(2)).at;
        // A group before it went: it is the second now, where it stood, its list open on its item.
        lists.categories = 3;
        menu.regroup(Some(1));
        go(&mut menu, &mut lists, x, -ROW);
        assert_eq!((menu.column(), menu.category(), menu.item()), (Column::Items, 1, 1));
        assert!(close(card(&menu, &mut lists, Part::Category(1)).at, stood));
        // Back on the groups it is still on that group, and its list comes back as it was.
        go(&mut menu, &mut lists, 0.0, -ROW);
        assert_eq!((menu.column(), menu.category()), (Column::Categories, 1));
        go(&mut menu, &mut lists, x, -ROW);
        assert_eq!(menu.item(), 1);
        // Its own group went with the hand in its list: back on the groups, nothing kept, and no
        // list opens until the hand has come back left.
        menu.regroup(None);
        assert_eq!(menu.column(), Column::Categories);
        go(&mut menu, &mut lists, x, -ROW);
        assert_eq!(menu.column(), Column::Categories, "still right of the threshold: nothing opens");
        go(&mut menu, &mut lists, 0.0, -ROW);
        go(&mut menu, &mut lists, x, -ROW);
        assert_eq!((menu.column(), menu.item()), (Column::Items, 0), "back left and right again: the list of the group in its place, afresh");
    }

    /// The cards stand on the menu's face: the groups in a column at its origin, the lit one
    /// bigger and nearer, each with its name while the list is shut. As the list opens the groups
    /// move left a little and their names fold away, and the list slides in beside them, its rows
    /// a pitch apart with their left edges in line, the lit one bigger.
    #[test]
    fn the_groups_move_left_as_the_list_slides_in_beside_them() {
        let mut lists = Fixed::new(3, 4, 2);
        let mut menu = opened(&lists, 0);
        let frame = *menu.frame();
        let cards = menu.cards(3, 0, 0);
        let icons: Vec<&Card> = cards.iter().filter(|c| matches!(c.part, Part::Category(_))).collect();
        assert_eq!((icons.len(), cards.iter().filter(|c| matches!(c.part, Part::Name(_))).count()), (3, 3));
        assert!(close(icons[0].at, frame.point(0.0, 0.0, LIT_RISE)), "the lit group level with the hand, nearer");
        assert!(close(icons[1].at, frame.point(0.0, -CATEGORY_PITCH, 0.0)), "the next one a pitch under it");
        assert!(
            icons[0].lit && !icons[1].lit && (icons[0].height - CATEGORY_SIZE * CATEGORY_GROWTH).abs() < 1e-12 && icons[1].height == CATEGORY_SIZE
        );
        let name = cards.iter().find(|c| c.part == Part::Name(1)).expect("its name");
        let left = place(&menu, name)[0] - name.height * NAME_ASPECT * 0.5;
        assert!((left - (CATEGORY_SIZE * 0.5 + NAME_GAP)).abs() < 1e-9, "beside its icon: {left}");
        assert!(cards.iter().all(|c| !c.faded));
        // The list opens: it slides in, small and from the left, then stands in its place.
        let hand = hand_at(&menu, ITEMS_AT + 0.01, 0.0);
        menu.update(hand, SLIDE_TIME * 0.5, &mut lists);
        let sliding = menu.cards(3, 4, 0);
        let first = sliding.iter().find(|c| c.part == Part::Item(0)).expect("the first row");
        assert!(first.height < ROW_HEIGHT * ROW_GROWTH && first.lit, "small as it comes: {}", first.height);
        rest(&mut menu, &mut lists);
        assert_eq!(menu.shown(), [1.0, 0.0]);
        let open = menu.cards(3, 4, 0);
        assert!(
            !open.iter().any(|c| matches!(c.part, Part::Name(_) | Part::Action(_) | Part::More { .. })),
            "the names fold away; four rows need no marks"
        );
        let group = open.iter().find(|c| c.part == Part::Category(0)).expect("the group");
        assert!((place(&menu, group)[0] + GROUPS_SHIFT).abs() < 1e-9, "the groups moved left");
        let rows: Vec<&Card> = open.iter().filter(|c| matches!(c.part, Part::Item(_))).collect();
        assert_eq!(rows.len(), 4);
        let left = |c: &Card| place(&menu, c)[0] - c.height * ROW_ASPECT * 0.5;
        assert!((left(rows[0]) - (ITEMS_LEFT - GROUPS_SHIFT)).abs() < 1e-9 && (left(rows[1]) - left(rows[0])).abs() < 1e-9, "left edges in line");
        assert!(
            place(&menu, rows[0])[1].abs() < 1e-9 && (place(&menu, rows[1])[1] + ROW_PITCH).abs() < 1e-9,
            "a pitch apart, the first level with the hand"
        );
        assert!((rows[0].height - ROW_HEIGHT * ROW_GROWTH).abs() < 1e-12 && rows[1].height == ROW_HEIGHT, "the lit row bigger");
        // Back on the groups: the list slides away, the groups come back.
        go(&mut menu, &mut lists, 0.0, 0.0);
        rest(&mut menu, &mut lists);
        assert_eq!(menu.shown(), [0.0, 0.0]);
        let shut = menu.cards(3, 4, 2);
        assert!(shut.iter().all(|c| matches!(c.part, Part::Category(_) | Part::Name(_))));
        assert!(place(&menu, &shut[0])[0].abs() < 1e-9);
    }

    /// The menu follows the hand in and out as the tool arc's row does: only while the hand
    /// moves across its face, and no further than the follow. A hand reaching straight in moves
    /// nothing.
    #[test]
    fn the_menu_follows_the_hand_in_and_out_while_it_moves_across() {
        let mut lists = Fixed::new(6, 3, 2);
        let mut menu = opened(&lists, 3);
        let frame = *menu.frame();
        // Pushed 4 cm away from the head, the hand still: nothing follows.
        for _ in 0..100 {
            menu.update(frame.point(0.0, 0.0, AHEAD - 0.04), FRAME, &mut lists);
        }
        assert_eq!(menu.depth(), 0.0);
        // Moving up across the face (9 cm a second): the menu comes after it, the 4 cm.
        for n in 0..300 {
            menu.update(frame.point(0.0, 0.001 * f64::from(n), AHEAD - 0.04), FRAME, &mut lists);
        }
        assert!((menu.depth() - 0.04).abs() < 2e-3, "{}", menu.depth());
        let icon = card(&menu, &mut lists, Part::Category(5));
        let out = dot(sub(icon.at, frame.origin), frame.axes[2]);
        assert!((out + menu.depth()).abs() < 1e-9, "its cards stand that much further from the head: {out}");
        // Pushed far, it follows no further than the follow; pulled back toward the head, as far.
        for n in 0..300 {
            menu.update(frame.point(0.0, 0.3 - 0.001 * f64::from(n), AHEAD - 0.3), FRAME, &mut lists);
        }
        assert!((menu.depth() - FOLLOW).abs() < 2e-3, "{}", menu.depth());
        for n in 0..300 {
            menu.update(frame.point(0.0, 0.001 * f64::from(n), AHEAD + 0.3), FRAME, &mut lists);
        }
        assert!((menu.depth() + FOLLOW).abs() < 2e-3, "{}", menu.depth());
    }

    /// The menu rides with a hand that does something else, and is where a hand that was lost
    /// comes back: nothing is picked by that move, and from there the hand's moves count again.
    /// Numbers that are not move nothing out of what the menu has.
    #[test]
    fn a_carried_or_lost_hand_picks_nothing() {
        let mut lists = Fixed::new(40, 3, 40);
        let mut menu = opened(&lists, 39);
        assert_eq!(menu.category(), MAX_CATEGORIES - 1, "no group past the ones shown");
        let x = ITEMS_AT + 0.01;
        go(&mut menu, &mut lists, x, 0.0);
        go(&mut menu, &mut lists, x, -ROW);
        assert_eq!((menu.column(), menu.item()), (Column::Items, 1));
        // Carried 30 cm up and left: the menu went with it.
        let origin = menu.frame().origin;
        let hand = hand_at(&menu, x, -ROW);
        let moved = add(scale(menu.frame().axes[0], -0.3), scale(UP, 0.3));
        menu.carry(add(hand, moved));
        assert!(close(menu.frame().origin, add(origin, moved)));
        assert_eq!(go(&mut menu, &mut lists, x, -ROW), Moved::default(), "the hand is where it was on the menu");
        // Lost, then back somewhere else: the same.
        let before = menu.clone();
        assert_eq!(menu.update([f64::NAN; 3], FRAME, &mut lists), Moved::default());
        assert_eq!((menu.column(), menu.item(), menu.hand()), (before.column(), before.item(), before.hand()), "a lost hand stays where it was");
        let back = add(hand_at(&menu, x, -ROW), [0.2, -0.4, 0.1]);
        assert_eq!(menu.update(back, FRAME, &mut lists), Moved::default());
        assert_eq!((menu.column(), menu.item()), (Column::Items, 1));
        assert!(close(hand_at(&menu, x, -ROW), back), "the menu is where the hand came back");
        assert_eq!(go(&mut menu, &mut lists, x, -2.0 * ROW), MOVED, "and from there a row down is the next row");
        assert_eq!(menu.item(), 2);
        menu.carry([f64::NAN; 3]);
        assert!(finite(menu.frame().origin));
        // Times that are not, and lists longer than the menu shows.
        for dt in [f64::NAN, f64::INFINITY, -1.0, 1.0e9] {
            let hand = hand_at(&menu, ACTIONS_AT + 0.3, -100.0);
            menu.update(hand, dt, &mut lists);
            assert!(menu.item() < 3 && menu.action() < MAX_ACTIONS && menu.scroll() == 0.0, "{dt}");
            assert!(menu.shown().iter().all(|s| (0.0..=1.0).contains(s)) && menu.depth().abs() <= FOLLOW, "{dt}");
        }
        let cards = menu.cards(40, 3, 40);
        assert_eq!(cards.iter().filter(|c| matches!(c.part, Part::Category(_))).count(), MAX_CATEGORIES);
        assert_eq!(cards.iter().filter(|c| matches!(c.part, Part::Action(_))).count(), MAX_ACTIONS);
        assert!(cards.iter().all(|c| finite(c.at) && c.height.is_finite() && c.height > 0.0));
        assert_eq!(Menu::open([f64::NAN; 3], HEAD, None, 3, 0), None);
    }

    /// On a row's buttons the whole menu slides sideways, so the button the hand is on stands in
    /// front of the hand, step after step; back on the plain row it stands as it did. Rows with
    /// as many places for buttons (a table of them) have the hand in the same column, and
    /// buttons that change under the hand keep it on its button.
    #[test]
    fn the_menu_slides_to_put_the_button_in_front_of_the_hand() {
        let mut lists = Fixed::new(2, 5, 4);
        let mut menu = opened(&lists, 0);
        go(&mut menu, &mut lists, ITEMS_AT + 0.005, 0.0);
        rest(&mut menu, &mut lists);
        let across = |menu: &Menu, lists: &mut Fixed, part: Part| place(menu, &card(menu, lists, part))[0];
        let group = across(&menu, &mut lists, Part::Category(0));
        assert!((group + GROUPS_SHIFT).abs() < 1e-9, "in the list the groups stand a little left");
        let a = ACTIONS_AT + 0.001;
        go(&mut menu, &mut lists, a, 0.0);
        rest(&mut menu, &mut lists);
        assert!((across(&menu, &mut lists, Part::Action(0)) - (a + ACTION_ASIDE)).abs() < 1e-9, "the first button in front of the hand");
        let slid = across(&menu, &mut lists, Part::Category(0));
        assert!(slid < group - ACTION_PITCH, "the whole menu went left: {slid} from {group}");
        // A step right: the next button in front of the hand, the menu a little further left.
        go(&mut menu, &mut lists, a + ACTION_STEP, 0.0);
        rest(&mut menu, &mut lists);
        assert_eq!(menu.action(), 1);
        assert!((across(&menu, &mut lists, Part::Action(1)) - (a + ACTION_STEP + ACTION_ASIDE)).abs() < 1e-9);
        assert!((across(&menu, &mut lists, Part::Category(0)) - (slid - (ACTION_PITCH - ACTION_STEP))).abs() < 1e-9);
        // Two rows down: the same column.
        go(&mut menu, &mut lists, a + ACTION_STEP, -2.0 * ROW);
        assert_eq!((menu.column(), menu.item(), menu.action()), (Column::Actions, 2, 1));
        // Back on the plain row the menu stands as it did with the list open.
        go(&mut menu, &mut lists, ITEMS_AT + 0.005, -2.0 * ROW);
        rest(&mut menu, &mut lists);
        assert_eq!(menu.column(), Column::Items);
        assert!((across(&menu, &mut lists, Part::Category(0)) + GROUPS_SHIFT).abs() < 1e-9);
        // On its buttons again, and they change under the hand: its button is the fourth now, and
        // comes in front of the hand; one the menu cannot show is not taken.
        go(&mut menu, &mut lists, a, -2.0 * ROW);
        assert_eq!((menu.column(), menu.action()), (Column::Actions, 0));
        menu.recolumn(3);
        assert_eq!(menu.action(), 3);
        rest(&mut menu, &mut lists);
        assert!((across(&menu, &mut lists, Part::Action(3)) - (a + ACTION_ASIDE)).abs() < 1e-9);
        menu.recolumn(MAX_ACTIONS + 3);
        assert_eq!(menu.action(), 3);
    }

    /// The controller's turn and tilt since the menu opened point as its travel does: each moves
    /// where the hand points on the menu by the menu's distance times its gain times the turn's
    /// tangent, past the wobble, and the two add up; a hand that was lost points where it did
    /// when it comes back. The menu opens on the controller's ray, the group it opens on
    /// [`AHEAD`] along it across the floor, for a ray within [`AIM_MOST_DEGREES`].
    #[test]
    fn the_controllers_turn_and_tilt_point_as_its_travel_does() {
        let mut lists = Fixed::new(5, 6, 3);
        let plain = opened(&lists, 2);
        let [right, _, out] = plain.frame().axes;
        let away = scale(out, -1.0);
        // A pointing `turn` radians to the left of straight away from the head and `tilt` up.
        let pointing = |turn: f64, tilt: f64| {
            let level = add(scale(away, turn.cos()), scale(right, -turn.sin()));
            add(scale(level, tilt.cos()), scale(UP, tilt.sin()))
        };
        let open = |aim: Option<[f64; 3]>| Menu::open_pointing(HAND, aim, HEAD, None, 5, 2).expect("the menu opens");
        // The turn (to the left) or the tilt (up) that points `travel` further to the right, or up.
        let wobble = WOBBLE_DEGREES.to_radians();
        let turn_for = |travel: f64| -((travel / (AHEAD * TURN_GAIN)).atan() + travel.signum() * wobble);
        let tilt_for = |travel: f64| (travel / (AHEAD * TILT_GAIN)).atan() + travel.signum() * wobble;
        // Pointing straight away, level: the menu stands as it does with no pointing.
        let mut menu = open(Some(pointing(0.0, 0.0)));
        assert!(close(menu.frame().origin, plain.frame().origin));
        // Tilted up a group's worth with the hand still: the group above.
        menu.aim(Some(pointing(0.0, tilt_for(GROUP))));
        assert_eq!(menu.update(HAND, FRAME, &mut lists), MOVED);
        assert_eq!(menu.category(), 1);
        assert!(menu.hand()[0].abs() < 1e-9 && (menu.hand()[1] - GROUP).abs() < 1e-9, "{:?}", menu.hand());
        // Turned right past the list's threshold: the list.
        let x = ITEMS_AT + 0.005;
        menu.aim(Some(pointing(turn_for(x), tilt_for(GROUP))));
        assert_eq!(menu.update(HAND, FRAME, &mut lists), COLUMN);
        assert_eq!((menu.column(), menu.category()), (Column::Items, 1));
        assert!((menu.hand()[0] - x).abs() < 1e-9, "{:?}", menu.hand());
        // The hand moved as far to the left: the turn and the travel add up, back on the groups.
        let left = add(HAND, scale(right, -x));
        assert_eq!(menu.update(left, FRAME, &mut lists), COLUMN);
        assert!(menu.column() == Column::Categories && menu.hand()[0].abs() < 1e-9, "{:?}", menu.hand());
        // Turned on to the left: past the groups and a little more closes the menu.
        menu.aim(Some(pointing(turn_for(-CLOSE_AT - 0.005), tilt_for(GROUP))));
        assert!(menu.update(HAND, FRAME, &mut lists).closed, "{:?}", menu.hand());
        // A hand that was lost points where it did when it is back, wherever it is and however
        // its controller has turned meanwhile.
        let mut menu = open(Some(pointing(0.0, 0.0)));
        menu.update(HAND, FRAME, &mut lists);
        menu.update([f64::NAN; 3], FRAME, &mut lists);
        menu.aim(Some(pointing(0.3, 0.2)));
        assert_eq!(menu.update(add(HAND, [0.1, 0.05, 0.0]), FRAME, &mut lists), Moved::default());
        assert!(menu.category() == 2 && menu.hand().iter().all(|v| v.abs() < 1e-9), "{:?}", menu.hand());
        // Opened with the controller turned and tilted: the group it opens on stands on its ray,
        // AHEAD along it across the floor, the menu still facing the head.
        let most = AIM_MOST_DEGREES.to_radians();
        let aimed = pointing(0.5 * most, 0.25 * most);
        let menu = open(Some(aimed));
        assert_eq!(menu.frame().axes, plain.frame().axes, "facing the head as ever");
        let to = sub(menu.frame().origin, HAND);
        assert!(close(to, scale(aimed, dot(to, aimed))) && dot(to, aimed) > 0.0, "on the ray: {to:?}");
        assert!((to[0].hypot(to[2]) - AHEAD).abs() < 1e-9, "AHEAD along it across the floor: {to:?}");
        assert_eq!(menu.hand(), [0.0; 2], "the hand points at the group it opened on");
        let lit = menu.cards(5, 0, 0).into_iter().find(|c| c.part == Part::Category(2)).expect("the group it opens on");
        assert!(close(lit.at, menu.frame().point(0.0, 0.0, LIT_RISE)));
        // Further off than the most counts as that far off; no pointing, or one that is not one,
        // as none.
        assert!(close(open(Some(pointing(most + 0.5, -(most + 0.3)))).frame().origin, open(Some(pointing(most, -most))).frame().origin));
        for none in [None, Some([f64::NAN; 3]), Some([0.0; 3])] {
            assert!(close(open(none).frame().origin, plain.frame().origin), "{none:?}");
        }
    }

    /// The pointer's end is on what the hand is on: the front of the lit group's icon, the lit
    /// row where the hand points along it, the lit button. Onto another card it eases there, as
    /// the tool arc's pointer does.
    #[test]
    fn the_pointers_end_is_on_what_the_hand_is_on() {
        let mut lists = Fixed::new(3, 4, 3);
        let mut menu = opened(&lists, 1);
        assert_eq!(menu.pointer(), None, "nothing pointed at yet");
        // A frame with the hand where it is, and the pointer's end after it.
        let frame = |menu: &mut Menu, lists: &mut Fixed| {
            let [across, up] = menu.hand();
            go(menu, lists, across, up);
            let actions = lists.actions(0, menu.item());
            let cards = menu.cards(lists.categories, lists.items, actions);
            menu.point(&cards, FRAME);
            menu.pointer().expect("a pointer")
        };
        let settle = |menu: &mut Menu, lists: &mut Fixed| {
            let mut end = frame(menu, lists);
            for _ in 0..120 {
                end = frame(menu, lists);
            }
            end
        };
        let on_group = frame(&mut menu, &mut lists);
        let group = card(&menu, &mut lists, Part::Category(1));
        assert!(close(on_group, add(group.at, scale(menu.frame().axes[2], group.height * 0.5))), "the front of the lit group's icon, at once");
        // Onto a row: easing there, then on the row where the hand points along it (half its
        // height inside its ends).
        go(&mut menu, &mut lists, ITEMS_AT + 0.005, 0.0);
        let easing = frame(&mut menu, &mut lists);
        let on_row = |menu: &Menu, row: &Card| {
            let half = row.height * (ROW_ASPECT - 1.0) * 0.5;
            add(row.at, scale(menu.frame().axes[0], (menu.hand()[0] - place(menu, row)[0]).clamp(-half, half)))
        };
        let row = card(&menu, &mut lists, Part::Item(0));
        assert!(!close(easing, on_group) && !close(easing, on_row(&menu, &row)), "between the two as it eases");
        let settled = settle(&mut menu, &mut lists);
        let row = card(&menu, &mut lists, Part::Item(0));
        assert!(close(settled, on_row(&menu, &row)), "on the row");
        // Onto its buttons: the lit button's middle, which the menu slides in front of the hand.
        go(&mut menu, &mut lists, ACTIONS_AT + 0.001, 0.0);
        let settled = settle(&mut menu, &mut lists);
        let tile = card(&menu, &mut lists, Part::Action(0));
        assert!(close(settled, tile.at), "on the lit button");
        assert!((place(&menu, &tile)[0] - menu.hand()[0] - ACTION_ASIDE).abs() < 1e-9);
        // With no cards to point at it stays where it was.
        menu.point(&[], FRAME);
        assert_eq!(menu.pointer(), Some(settled));
    }
}
