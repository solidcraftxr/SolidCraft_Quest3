//! A number changed by moving the hand (docs/vr.md, "Changing a number by moving the hand"): the
//! trigger held on a number field of a window and the hand moved left or right.
//!
//! - **A click or a change.** A press that is let go within [`QUICK`] having moved less than
//!   [`STILL`] is a click on the field; moved further, held longer, or with the snap or the stick
//!   used, it changes the number ([`Scrub::started`]).
//! - **Rate.** The value follows the hand's move along the head's level right, captured at the
//!   press: one step of the level for every [`PER_STEP`] of hand.
//! - **Levels.** Where the other hand's stick is held picks the step ([`Level`]): back for fine (a
//!   tenth of the normal step), at rest for normal, forward for large (ten times). Lengths step
//!   0.1, 1 and 10 mm (or the power of ten nearest them in the field's own unit), angles 0.1°, 1°
//!   and 10°, counts 1, 1 and 10, other numbers a tenth of, at and ten times their normal step.
//! - **Snapping.** Without the snap (the other hand's trigger) the value moves smoothly and is
//!   kept one decimal finer than the level's step; with it held it moves in whole steps on the
//!   level's grid (multiples of the step), each step felt.
//! - **Nothing jumps.** A change of level, or the snap let go, starts again from the value shown
//!   and where the hand is; the snap pressed rounds the value to the nearest grid line first.
//!
//! The value stays within the field's limits; a value that started at zero or more stays there
//! when the field asks ([`Scrub::press`]'s `stops_at_zero`, a radius or a thickness).
//!
//! The levels, the snapping and the starting again are [`Follow`]'s: a value following a travel,
//! whatever moves along it. A number field's travel is the hand's move along the head's right
//! ([`Scrub`]); a handle on the model has its own (`handles`), evenly for a length or as the lean
//! of a wall for an angle ([`Scale`]).

use crate::vector::{dot, finite, length, sub, unit};

/// How far the hand moves for one step of the level (metres): a centimetre.
pub const PER_STEP: f64 = 0.01;

/// A press that moves less than this (metres)...
pub const STILL: f64 = 0.01;

/// ...and is let go sooner than this (seconds) is a click on the field.
pub const QUICK: f64 = 0.25;

/// The stick pushed this far forward (or pulled this far back, 0 to 1) takes the large (or the
/// fine) level...
pub const STICK_IN: f32 = 0.6;

/// ...which it keeps until it comes back nearer the middle than this, so a stick held at the edge
/// does not flicker between two levels.
pub const STICK_OUT: f32 = 0.35;

/// How far past half a step (in steps) the hand must go before a snapped value takes the next grid
/// line: a hand held still on the edge between two never flickers between them.
pub const SNAP_SLACK: f64 = 0.2;

/// The largest value a change reads or writes (as the fields' own label drag).
const CAP: f64 = 1e12;

/// How far the snapping's centre goes from the quantity's normal step, in powers of ten either
/// way ([`centre_stepped`]): 0.01 mm to 100 mm at the stick's middle, for a length in millimetres.
pub const CENTRE_RANGE: std::ops::RangeInclusive<i32> = -2..=2;

/// The snapping's centre `centre` (powers of ten from the normal step) one power of ten up
/// (`up`) or down, kept within [`CENTRE_RANGE`].
pub fn centre_stepped(centre: i32, up: bool) -> i32 {
    (centre + if up { 1 } else { -1 }).clamp(*CENTRE_RANGE.start(), *CENTRE_RANGE.end())
}

/// How big a step the stick picks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    /// The stick pulled back: a tenth of the normal step.
    Fine,
    /// The stick at rest.
    #[default]
    Normal,
    /// The stick pushed forward: ten times the normal step.
    Large,
}

impl Level {
    /// The level the stick at `y` (forward is up, −1 to 1) holds, coming from `was`: past
    /// [`STICK_IN`] either way it takes that way's level, which it keeps until the stick comes
    /// back within [`STICK_OUT`]. A reading that is not a number is the middle.
    pub fn of_stick(was: Level, y: f32) -> Level {
        let y = if y.is_finite() { y.clamp(-1.0, 1.0) } else { 0.0 };
        match was {
            Level::Large if y > STICK_OUT => Level::Large,
            Level::Fine if y < -STICK_OUT => Level::Fine,
            _ if y >= STICK_IN => Level::Large,
            _ if y <= -STICK_IN => Level::Fine,
            _ => Level::Normal,
        }
    }

    /// Powers of ten from the normal step.
    fn decades(self) -> i32 {
        match self {
            Level::Fine => -1,
            Level::Normal => 0,
            Level::Large => 1,
        }
    }

    /// Its name, as `vr.state` reports it.
    pub fn name(self) -> &'static str {
        match self {
            Level::Fine => "fine",
            Level::Normal => "normal",
            Level::Large => "large",
        }
    }
}

/// What a field's number is, which sets its steps and its limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quantity {
    /// A length written in a unit `mm` millimetres long (1 for mm, 25.4 for inches).
    Length { mm: f64 },
    /// An angle written in a unit `degrees` degrees big (1 for degrees, about 57.3 for radians).
    Angle { degrees: f64 },
    /// A whole number from `min` to `max` (a pattern's count).
    Count { min: f64, max: f64 },
    /// Any other number from `min` to `max`, its normal step the power of ten nearest `step`
    /// (a tenth where that is not a number above nothing); `whole`, whole numbers only.
    Plain { step: f64, min: f64, max: f64, whole: bool },
}

/// The power of ten nearest `v` (on a log scale), as its exponent; `fallback` where `v` is not a
/// number above nothing.
fn nearest_decade(v: f64, fallback: i32) -> i32 {
    if v.is_finite() && v > 0.0 { v.log10().round().clamp(-9.0, 9.0) as i32 } else { fallback }
}

/// `v` where it is a number above nothing, else 1.
fn positive_or_one(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 { v } else { 1.0 }
}

/// `v` on the grid of `step` (the nearest multiple of it), its last bits cleaned to the step's
/// decimals so 0.1 + 0.2 shows as 0.3. `v` itself where either is not a number or the step is
/// none.
pub fn on_grid(v: f64, step: f64) -> f64 {
    if !(step.is_finite() && step > 0.0 && v.is_finite()) {
        return v;
    }
    let k = (v / step).round() * step;
    let decimals = (-step.log10()).ceil().clamp(0.0, 12.0) as i32;
    let f = 10f64.powi(decimals);
    let clean = (k * f).round() / f;
    if clean.is_finite() { clean } else { k }
}

/// `anchor` moved `n` whole steps of `step` onto the grid: the first step goes to the next grid
/// line that way (an anchor between two lines goes to the nearer one ahead), each further one a
/// whole step on. No steps: the anchor as it is.
fn grid_steps(anchor: f64, n: i64, step: f64) -> f64 {
    if n == 0 || !(step.is_finite() && step > 0.0) {
        return anchor;
    }
    let q = anchor / step;
    // A value on a line read a hair off it is on it.
    let q = if (q - q.round()).abs() < 1e-9 * q.abs().max(1.0) { q.round() } else { q };
    let base = if n > 0 { q.floor() } else { q.ceil() };
    on_grid((base + n as f64) * step, step)
}

impl Quantity {
    /// The step of `level` as a power of ten (its exponent), in the field's own unit.
    fn exponent(&self, level: Level) -> i32 {
        let normal = match *self {
            // The power of ten nearest a millimetre, or a degree, in the field's unit.
            Quantity::Length { mm } => nearest_decade(1.0 / positive_or_one(mm), 0),
            Quantity::Angle { degrees } => nearest_decade(1.0 / positive_or_one(degrees), 0),
            Quantity::Count { .. } => 0,
            Quantity::Plain { step, .. } => nearest_decade(step, -1),
        };
        match self {
            // A count is never finer than one.
            Quantity::Count { .. } => level.decades().max(0),
            _ => normal + level.decades(),
        }
    }

    /// The step of `level`, in the field's own unit.
    pub fn step(&self, level: Level) -> f64 {
        let step = 10f64.powi(self.exponent(level));
        if self.whole() { step.max(1.0).round() } else { step }
    }

    /// The grid a snapped value keeps to at `level` with the snapping's centre moved `centre`
    /// powers of ten from the normal step (0: the level's own step), in the field's own unit. The
    /// centre is the user's nominal snapping step (the other hand's stick left and right); the
    /// level is the stick held forward or back from it.
    pub fn grid(&self, level: Level, centre: i32) -> f64 {
        let step = 10f64.powi((self.exponent(level) + centre).clamp(-12, 12));
        if self.whole() { step.max(1.0).round() } else { step }
    }

    /// Whether it takes whole numbers only.
    pub fn whole(&self) -> bool {
        matches!(self, Quantity::Count { .. } | Quantity::Plain { whole: true, .. })
    }

    /// The least and the most it may be (a bound that is not a number is none).
    pub fn limits(&self) -> (f64, f64) {
        let (min, max) = match *self {
            Quantity::Length { .. } | Quantity::Angle { .. } => (-CAP, CAP),
            Quantity::Count { min, max } | Quantity::Plain { min, max, .. } => (min, max),
        };
        let min = if min.is_nan() { -CAP } else { min.max(-CAP) };
        let max = if max.is_nan() { CAP } else { max.min(CAP) };
        if min <= max { (min, max) } else { (max, min) }
    }

    /// What the value is kept to at `level`: the step while snapping, a tenth of it while not (one
    /// decimal finer); a whole number at least for whole numbers.
    pub fn precision(&self, level: Level, snap: bool) -> f64 {
        let precision = 10f64.powi(self.exponent(level) - i32::from(!snap));
        if self.whole() { precision.max(1.0).round() } else { precision }
    }
}

/// Whether a press that went down with the hand at `pressed` at `since` (seconds) is past a click
/// with the hand at `hand` at `now`: moved [`STILL`] or held [`QUICK`]. A hand not tracked has
/// not moved; times that are not numbers have not passed.
pub fn past_click(pressed: [f64; 3], since: f64, hand: Option<[f64; 3]>, now: f64) -> bool {
    let moved = hand.filter(|h| finite(*h) && finite(pressed)).is_some_and(|h| length(sub(h, pressed)) >= STILL);
    moved || now - since >= QUICK
}

/// What the hand feels from a change, at most one a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Felt {
    /// The press became a change.
    Started,
    /// A snapped value took the next grid line.
    Stepped,
    /// The level changed, or the grip took hold and the value went to the grid.
    Level,
}

/// How a value follows the travel that moves it ([`Follow`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale {
    /// Evenly: one step of the level for each unit of travel (the travel is counted in normal
    /// steps, so at the normal level the value moves as far as the travel does).
    Even,
    /// As a lean: the travel is how far a line `height` long is pulled sideways at its far end
    /// (in the height's own units; the large level pulls ten times as far, the fine one a
    /// tenth), and the value is the angle that leans it that far, atan(sideways / height), in
    /// the quantity's own unit (an [`Quantity::Angle`]'s; another quantity's is taken as degrees).
    Lean { height: f64 },
}

/// A value following a travel: the stick's level, the grip's snapping, and starting again from
/// where the value and the travel are whenever either changes, so nothing jumps. What moves along
/// the travel is the caller's: the hand along the head's right for a number field ([`Scrub`]), the
/// hand along a handle's line on the model (`handles`).
#[derive(Clone, Debug, PartialEq)]
pub struct Follow {
    quantity: Quantity,
    scale: Scale,
    /// The least and the most the value may be.
    bounds: (f64, f64),
    level: Level,
    /// The snapping's centre, in powers of ten from the normal step ([`Quantity::grid`]): only
    /// the grid a snapped value keeps to moves with it, never how far the value follows the travel.
    centre: i32,
    snap: bool,
    /// The value and the travel it is measured from: the start, or the last change of level or of
    /// snapping.
    anchor: f64,
    origin: f64,
    /// Whole steps from the anchor while snapping.
    steps: i64,
    /// The value now.
    value: f64,
    /// The travel as last given.
    travel: f64,
}

impl Follow {
    /// `value` (a `quantity`) from now on following a travel that stands at `travel`. `None`
    /// where a number is not one, or the value is past what a field holds.
    pub fn start(value: f64, quantity: Quantity, travel: f64) -> Option<Follow> {
        if !(value.is_finite() && value.abs() < CAP && travel.is_finite()) {
            return None;
        }
        let bounds = quantity.limits();
        // A value outside its quantity's limits stays where it is until it is moved back in.
        let bounds = (bounds.0.min(value), bounds.1.max(value));
        Some(Follow {
            quantity,
            scale: Scale::Even,
            bounds,
            level: Level::Normal,
            centre: 0,
            snap: false,
            anchor: value,
            origin: travel,
            steps: 0,
            value,
            travel,
        })
    }

    /// The same, the value kept within `min` to `max` as well (a bound that is not a number is
    /// none; given the wrong way round they are swapped). A value that starts outside them may
    /// stay where it is, and only move back in.
    pub fn within(mut self, min: f64, max: f64) -> Follow {
        let (min, max) = if min > max { (max, min) } else { (min, max) };
        if !min.is_nan() {
            self.bounds.0 = self.bounds.0.max(min).min(self.value);
        }
        if !max.is_nan() {
            self.bounds.1 = self.bounds.1.min(max).max(self.value);
        }
        self
    }

    /// From now on the value is kept within `min` to `max` in place of the bounds it had (a bound
    /// that is not a number is none; the quantity's own still hold; given the wrong way round
    /// they are swapped, and a least above the most gives way to the most). A value outside them
    /// is brought in at once. The travel is not started again: a hand past a bound finds the
    /// value waiting at it, and moves it again once it comes back within.
    pub fn bound(&mut self, min: f64, max: f64) {
        let (min, max) = if min > max { (max, min) } else { (min, max) };
        let own = self.quantity.limits();
        let most = if max.is_nan() { own.1 } else { own.1.min(max) };
        let least = if min.is_nan() { own.0 } else { own.0.max(min) };
        self.bounds = (least.min(most), most);
        self.value = self.kept(self.value);
    }

    /// The same, following the travel as `scale` says (a lean of no height follows evenly).
    pub fn scaled(mut self, scale: Scale) -> Follow {
        self.scale = match scale {
            Scale::Lean { height } if !(height.is_finite() && height.abs() > 1e-12) => Scale::Even,
            Scale::Lean { height } => Scale::Lean { height: height.abs() },
            Scale::Even => Scale::Even,
        };
        self
    }

    /// The snapping's centre from now on, `centre` powers of ten from the normal step (kept within
    /// [`CENTRE_RANGE`]). Another one starts again from the value shown and where the travel is,
    /// a snapped value going to the nearest line of the new grid ([`Felt::Level`]).
    pub fn set_centre(&mut self, centre: i32) -> Option<Felt> {
        let centre = centre.clamp(*CENTRE_RANGE.start(), *CENTRE_RANGE.end());
        if centre == self.centre {
            return None;
        }
        self.centre = centre;
        if self.snap {
            self.value = self.kept(on_grid(self.value, self.step()));
        }
        self.anchor = self.value;
        self.origin = self.travel;
        self.steps = 0;
        Some(Felt::Level)
    }

    /// The travel at `travel` (`None`: not known this frame, so nothing moves), the stick at
    /// `stick` (forward is up) and snapping on or off: the value follows, and what the hand feels
    /// ([`Felt::Level`] or [`Felt::Stepped`]).
    pub fn update(&mut self, travel: Option<f64>, stick: f32, snap: bool) -> Option<Felt> {
        let travel = travel.filter(|t| t.is_finite());
        let level = Level::of_stick(self.level, stick);
        let mut felt = None;
        let here = travel.unwrap_or(self.travel);
        // Another level starts again from the value shown and where the travel is.
        if level != self.level {
            self.level = level;
            self.anchor = self.value;
            self.origin = here;
            self.steps = 0;
            felt = Some(Felt::Level);
        }
        // Snapping turned on goes to the nearest grid line; turned off, it goes on smoothly from
        // there.
        if snap != self.snap {
            self.snap = snap;
            self.origin = here;
            self.steps = 0;
            if snap {
                let snapped = self.kept(on_grid(self.value, self.step()));
                self.value = snapped;
                felt = Some(Felt::Level);
            }
            self.anchor = self.value;
        }
        let Some(travel) = travel else { return felt };
        self.travel = travel;
        let moved = travel - self.origin;
        if !moved.is_finite() {
            return felt;
        }
        // The value follows the travel by the level's own step; snapped, it keeps to the grid,
        // which the snapping's centre moves.
        let (step, grid) = (self.quantity.step(self.level), self.step());
        // How far the value has come from the anchor, and that in lines of the grid.
        let (shift, along) = match self.scale {
            Scale::Even => (moved * step, moved * step / grid),
            Scale::Lean { height } => {
                let unit = self.angle_unit();
                // The anchor's own lean, kept short of a right angle, where it has no end.
                let leant = height * (self.anchor * unit).clamp(-89.9, 89.9).to_radians().tan();
                let sideways = leant + moved * self.gain();
                let shift = sideways.atan2(height).to_degrees() / unit - self.anchor;
                (shift, shift / grid)
            }
        };
        if !(shift.is_finite() && along.is_finite()) {
            return felt;
        }
        let value = if self.snap {
            if (along - self.steps as f64).abs() > 0.5 + SNAP_SLACK {
                self.steps = along.round().clamp(-1e9, 1e9) as i64;
            }
            grid_steps(self.anchor, self.steps, grid)
        } else {
            let precision = self.precision();
            // Moved less than half a shown digit: the value as it was, unrounded (a press never
            // rewrites a value by itself).
            if shift.abs() < precision * 0.5 { self.anchor } else { on_grid(self.anchor + shift, precision) }
        };
        let value = self.kept(value);
        if value != self.value {
            if self.snap {
                felt = felt.or(Some(Felt::Stepped));
            }
            self.value = value;
        }
        felt
    }

    /// `v` within the bounds (a whole number for whole numbers); the value now where `v` is not
    /// a number.
    fn kept(&self, v: f64) -> f64 {
        if !v.is_finite() {
            return self.value;
        }
        let v = v.max(self.bounds.0).min(self.bounds.1);
        if self.quantity.whole() { v.round() } else { v }
    }

    /// How many degrees one of the quantity's units is (an angle's; 1 for another quantity).
    fn angle_unit(&self) -> f64 {
        match self.quantity {
            Quantity::Angle { degrees } => positive_or_one(degrees),
            _ => 1.0,
        }
    }

    /// How many times the normal step the level's step is: 10, 1 or a tenth for a length or an
    /// angle.
    pub fn gain(&self) -> f64 {
        let normal = self.quantity.step(Level::Normal);
        if normal > 0.0 { self.quantity.step(self.level) / normal } else { 1.0 }
    }

    /// The value now.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// The level the stick holds.
    pub fn level(&self) -> Level {
        self.level
    }

    /// Whether the value snaps to the level's grid.
    pub fn snapping(&self) -> bool {
        self.snap
    }

    /// The step a snapped value keeps to, in the quantity's unit: the level's, moved by the
    /// snapping's centre ([`Quantity::grid`]).
    pub fn step(&self) -> f64 {
        self.quantity.grid(self.level, self.centre)
    }

    /// The snapping's centre, in powers of ten from the normal step.
    pub fn centre(&self) -> i32 {
        self.centre
    }

    /// What the value is kept to and shown at: the grid while snapping, else a tenth of the
    /// level's own step ([`Quantity::precision`]).
    pub fn precision(&self) -> f64 {
        if self.snap { self.step() } else { self.quantity.precision(self.level, false) }
    }

    /// What the value is.
    pub fn quantity(&self) -> Quantity {
        self.quantity
    }
}

/// A number being changed by the hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Scrub {
    /// The head's level right at the press (unit).
    right: [f64; 3],
    /// Where the hand was at the press, and when (seconds).
    pressed: [f64; 3],
    since: f64,
    started: bool,
    /// The value, following the hand's move along the head's right ([`PER_STEP`] of it a step).
    follow: Follow,
}

impl Scrub {
    /// A press on a field holding `value` (a `quantity`) with the hand at `hand`, the head's right
    /// along `right`, at `now` (seconds). `stops_at_zero`: a value at or above zero stays there.
    /// `None` where a number is not one (or the value is past what a field holds), or `right` has
    /// no level direction.
    pub fn press(value: f64, quantity: Quantity, stops_at_zero: bool, hand: [f64; 3], right: [f64; 3], now: f64) -> Option<Scrub> {
        if !(finite(hand) && now.is_finite()) {
            return None;
        }
        let right = unit([right[0], 0.0, right[2]])?;
        let follow = Follow::start(value, quantity, 0.0)?;
        let follow = if stops_at_zero && value >= 0.0 { follow.within(0.0, f64::NAN) } else { follow };
        Some(Scrub { right, pressed: hand, since: now, started: false, follow })
    }

    /// The hand at `hand` (`None`: not tracked, so nothing moves), the stick that picks the level
    /// at `stick` (forward is up; the other hand's) and the snap held or not (`snap`: the other
    /// hand's trigger), at `now`: the value follows, and what the hand feels. Before it has
    /// started, a click stays a click: nothing changes until the press is past one
    /// ([`past_click`]) or the snap or the stick is used.
    pub fn update(&mut self, hand: Option<[f64; 3]>, stick: f32, snap: bool, now: f64) -> Option<Felt> {
        let hand = hand.filter(|h| finite(*h));
        let mut felt = None;
        if !self.started {
            let level = Level::of_stick(self.follow.level(), stick);
            if !(past_click(self.pressed, self.since, hand, now) || snap || level != Level::Normal) {
                return None;
            }
            self.started = true;
            felt = Some(Felt::Started);
        }
        // Steps of the level the hand has moved along the head's right since the press.
        let travel = hand.map(|h| dot(sub(h, self.pressed), self.right) / PER_STEP);
        match self.follow.update(travel, stick, snap) {
            Some(Felt::Level) => Some(Felt::Level),
            stepped => felt.or(stepped),
        }
    }

    /// The snapping's centre from now on ([`Follow::set_centre`]): the grid a snapped value keeps
    /// to moves by powers of ten, as for a handle's pull. What the hand feels where it changed.
    pub fn set_centre(&mut self, centre: i32) -> Option<Felt> {
        self.follow.set_centre(centre)
    }

    /// Whether the press has become a change (it is no longer a click).
    pub fn started(&self) -> bool {
        self.started
    }

    /// The value now, as shown and committed.
    pub fn value(&self) -> f64 {
        self.follow.value()
    }

    /// The level the stick holds.
    pub fn level(&self) -> Level {
        self.follow.level()
    }

    /// Whether the snap (the other hand's trigger) holds the value to the level's grid.
    pub fn snapping(&self) -> bool {
        self.follow.snapping()
    }

    /// The level's step, in the field's unit.
    pub fn step(&self) -> f64 {
        self.follow.step()
    }

    /// What the value is kept to and shown at ([`Quantity::precision`]).
    pub fn precision(&self) -> f64 {
        self.follow.precision()
    }

    /// What the field holds.
    pub fn quantity(&self) -> Quantity {
        self.follow.quantity()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Millimetres.
    const MM: Quantity = Quantity::Length { mm: 1.0 };

    /// The head's right: +X.
    const RIGHT: [f64; 3] = [1.0, 0.0, 0.0];

    /// The hand `cm` centimetres right of where it was pressed (at the origin).
    fn at(cm: f64) -> Option<[f64; 3]> {
        Some([cm * 0.01, 0.0, 0.0])
    }

    /// A press on `value` (a `quantity`) at the origin at time 0, already a change (held past a
    /// click).
    fn started(value: f64, quantity: Quantity) -> Scrub {
        let mut s = Scrub::press(value, quantity, false, [0.0; 3], RIGHT, 0.0).unwrap();
        assert_eq!(s.update(at(0.0), 0.0, false, QUICK), Some(Felt::Started));
        s
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// One step of the level a centimetre, smoothly without the grip, kept one decimal finer than
    /// the step: the value follows the hand left and right along the head's right only.
    #[test]
    fn the_value_follows_the_hand_a_step_a_centimetre() {
        let mut s = started(10.0, MM);
        assert_eq!(s.value(), 10.0, "held still: unchanged");
        s.update(at(3.0), 0.0, false, 0.5);
        assert!(close(s.value(), 13.0), "{}", s.value());
        s.update(at(2.54), 0.0, false, 0.6);
        assert!(close(s.value(), 12.5), "kept to a tenth of the step: {}", s.value());
        s.update(at(-4.0), 0.0, false, 0.7);
        assert!(close(s.value(), 6.0), "left: smaller: {}", s.value());
        // Up, down and toward the head are not along the head's right.
        s.update(Some([-0.04, 0.3, -0.2]), 0.0, false, 0.8);
        assert!(close(s.value(), 6.0), "{}", s.value());
        assert_eq!((s.step(), s.precision(), s.snapping()), (1.0, 0.1, false));
        // A value typed finer than shown is left as typed until the hand moves a shown digit.
        let mut s = started(12.345, MM);
        s.update(at(0.03), 0.0, false, 0.5);
        assert_eq!(s.value(), 12.345);
        s.update(at(0.1), 0.0, false, 0.6);
        assert!(close(s.value(), 12.4), "{}", s.value());
    }

    /// The right is taken level at the press: a head tipped down still moves the value with the
    /// hand's sideways move, and one with no level direction is no change at all.
    #[test]
    fn the_right_is_level_and_taken_at_the_press() {
        let tipped = [0.8, -0.6, 0.0];
        let mut s = Scrub::press(1.0, MM, false, [0.0; 3], tipped, 0.0).unwrap();
        s.update(at(2.0), 0.0, false, 1.0);
        assert!(close(s.value(), 3.0), "{}", s.value());
        assert!(Scrub::press(1.0, MM, false, [0.0; 3], [0.0, 1.0, 0.0], 0.0).is_none(), "straight up has no level right");
    }

    /// The stick held forward is the large level, pulled back the fine one, with room between so
    /// it does not flicker; a change of level starts again from the value and the hand where they
    /// are, so nothing jumps, and the hand feels it.
    #[test]
    fn the_stick_picks_the_level_and_nothing_jumps() {
        let mut s = started(20.0, MM);
        s.update(at(1.0), 0.0, false, 0.5);
        assert!(close(s.value(), 21.0));
        assert_eq!(s.update(at(1.0), 0.8, false, 0.6), Some(Felt::Level));
        assert_eq!((s.level(), s.step(), s.precision()), (Level::Large, 10.0, 1.0));
        assert!(close(s.value(), 21.0), "no jump at the change: {}", s.value());
        s.update(at(3.0), 0.5, false, 0.7);
        assert!(close(s.value(), 41.0), "10 mm a centimetre from there, still large at 0.5: {}", s.value());
        assert_eq!(s.update(at(3.0), 0.2, false, 0.8), Some(Felt::Level), "back near the middle: normal");
        assert_eq!(s.level(), Level::Normal);
        s.update(at(3.0), -0.7, false, 0.9);
        assert_eq!((s.level(), s.step(), s.precision()), (Level::Fine, 0.1, 0.01));
        s.update(at(5.5), -0.4, false, 1.0);
        assert!(close(s.value(), 41.25), "0.1 mm a centimetre: {}", s.value());
        for (was, y, want) in [
            (Level::Normal, 0.59, Level::Normal),
            (Level::Normal, STICK_IN, Level::Large),
            (Level::Large, 0.36, Level::Large),
            (Level::Large, STICK_OUT, Level::Normal),
            (Level::Fine, -0.36, Level::Fine),
            (Level::Fine, -0.2, Level::Normal),
            (Level::Large, -0.9, Level::Fine),
            (Level::Fine, f32::NAN, Level::Normal),
            (Level::Normal, f32::INFINITY, Level::Normal),
            (Level::Normal, -5.0, Level::Fine),
        ] {
            assert_eq!(Level::of_stick(was, y), want, "{was:?} {y}");
        }
    }

    /// With the grip held the value moves in whole steps on the level's grid, felt each step, and
    /// a hand held on the edge between two steps does not flicker. Pressing the grip rounds to the
    /// nearest grid line; letting go goes on smoothly from where it was.
    #[test]
    fn the_grip_snaps_to_the_grid_without_jumps() {
        let mut s = started(12.34, MM);
        assert_eq!(s.update(at(0.0), 0.0, true, 0.5), Some(Felt::Level));
        assert_eq!(s.value(), 12.0, "rounded to the nearest millimetre");
        assert!(s.snapping());
        assert_eq!(s.update(at(0.6), 0.0, true, 0.6), None, "not past half a step and the slack");
        assert_eq!(s.update(at(0.75), 0.0, true, 0.7), Some(Felt::Stepped));
        assert_eq!(s.value(), 13.0);
        for cm in [1.3, 0.35, 1.68, 0.4] {
            assert_eq!(s.update(at(cm), 0.0, true, 0.8), None, "{cm}: held on the edge");
            assert_eq!(s.value(), 13.0);
        }
        s.update(at(3.2), 0.0, true, 0.9);
        assert_eq!(s.value(), 15.0);
        s.update(at(-2.0), 0.0, true, 1.0);
        assert_eq!(s.value(), 10.0);
        // Let go: smooth from 10 and from where the hand is.
        assert_eq!(s.update(at(-2.0), 0.0, false, 1.1), None);
        assert_eq!(s.value(), 10.0);
        s.update(at(-1.5), 0.0, false, 1.2);
        assert!(close(s.value(), 10.5), "{}", s.value());
        // Snapping at the large level: the first step goes to the next 10 mm line.
        s.update(at(-1.5), 0.9, true, 1.3);
        assert_eq!((s.level(), s.value()), (Level::Large, 10.0), "10.5 to the nearest 10");
        s.update(at(-0.5), 0.9, true, 1.4);
        assert_eq!(s.value(), 20.0);
        // A level changed while snapping keeps an off-grid value until the first step.
        let mut s = started(12.5, MM);
        s.update(at(0.0), -0.9, true, 0.5);
        assert_eq!(s.value(), 12.5, "on the 0.1 grid already");
        s.update(at(0.0), 0.9, true, 0.6);
        assert_eq!((s.level(), s.value()), (Level::Large, 12.5), "no jump to the 10 mm grid");
        s.update(at(1.0), 0.9, true, 0.7);
        assert_eq!(s.value(), 20.0, "the next line up");
        s.update(at(-1.0), 0.9, true, 0.8);
        assert_eq!(s.value(), 10.0, "a step back from where it started: the line below 12.5");
    }

    /// Lengths step 0.1, 1 and 10 mm, or the power of ten nearest them in the field's own unit;
    /// angles 0.1°, 1° and 10°; counts 1, 1 and 10; other numbers a tenth of, at and ten times
    /// their normal step.
    #[test]
    fn each_quantity_has_its_steps() {
        let steps = |q: Quantity| [Level::Fine, Level::Normal, Level::Large].map(|l| q.step(l));
        assert_eq!(steps(MM), [0.1, 1.0, 10.0]);
        assert_eq!(steps(Quantity::Length { mm: 10.0 }), [0.01, 0.1, 1.0], "centimetres");
        assert_eq!(steps(Quantity::Length { mm: 1000.0 }), [0.0001, 0.001, 0.01], "metres");
        assert_eq!(steps(Quantity::Length { mm: 25.4 }), [0.01, 0.1, 1.0], "inches: 0.1 in is nearest a millimetre");
        assert_eq!(steps(Quantity::Angle { degrees: 1.0 }), [0.1, 1.0, 10.0]);
        assert_eq!(steps(Quantity::Angle { degrees: 180.0 / std::f64::consts::PI }), [0.001, 0.01, 0.1], "radians");
        assert_eq!(steps(Quantity::Count { min: 1.0, max: 100.0 }), [1.0, 1.0, 10.0]);
        assert_eq!(steps(Quantity::Plain { step: 0.1, min: -CAP, max: CAP, whole: false }), [0.01, 0.1, 1.0]);
        assert_eq!(steps(Quantity::Plain { step: 0.05, min: 0.0, max: 1.0, whole: false }), [0.01, 0.1, 1.0], "a drag step of 0.05");
        assert_eq!(steps(Quantity::Plain { step: 100.0, min: 0.0, max: 1e6, whole: true }), [10.0, 100.0, 1000.0]);
        assert_eq!(steps(Quantity::Plain { step: 0.1, min: 0.0, max: 9.0, whole: true }), [1.0, 1.0, 1.0], "whole numbers step whole");
        // Units and steps that are not numbers fall back to sensible ones.
        assert_eq!(steps(Quantity::Length { mm: f64::NAN }), [0.1, 1.0, 10.0]);
        assert_eq!(steps(Quantity::Angle { degrees: 0.0 }), [0.1, 1.0, 10.0]);
        assert_eq!(steps(Quantity::Plain { step: -1.0, min: 0.0, max: 1.0, whole: false }), [0.01, 0.1, 1.0]);
        assert_eq!(steps(Quantity::Plain { step: f64::INFINITY, min: 0.0, max: 1.0, whole: false }), [0.01, 0.1, 1.0]);
        // Angles: one decimal finer than the level while smooth.
        let mut s = started(45.0, Quantity::Angle { degrees: 1.0 });
        s.update(at(1.27), 0.0, false, 0.5);
        assert!(close(s.value(), 46.3), "{}", s.value());
    }

    /// A count is a whole number within its limits, whatever the hand or the grip does: never below
    /// its least (one), never past its most, ten at a time at the large level.
    #[test]
    fn a_count_stays_whole_and_within_its_limits() {
        let count = Quantity::Count { min: 1.0, max: 50.0 };
        let mut s = started(3.0, count);
        s.update(at(1.26), 0.0, false, 0.5);
        assert_eq!(s.value(), 4.0, "whole while smooth too");
        s.update(at(-20.0), 0.0, false, 0.6);
        assert_eq!(s.value(), 1.0, "never below one");
        s.update(at(-20.0), 1.0, false, 0.7);
        s.update(at(-17.0), 1.0, false, 0.8);
        assert_eq!(s.value(), 31.0, "ten a centimetre");
        s.update(at(10.0), 1.0, false, 0.9);
        assert_eq!(s.value(), 50.0, "never past the most");
        assert_eq!(count.precision(Level::Fine, false), 1.0);
        // Limits given the wrong way round, or not numbers, are still limits.
        assert_eq!(Quantity::Count { min: 9.0, max: 2.0 }.limits(), (2.0, 9.0));
        assert_eq!(Quantity::Plain { step: 1.0, min: f64::NAN, max: f64::NAN, whole: false }.limits(), (-CAP, CAP));
    }

    /// A value at or above zero in a field that stops there (a radius) stops at zero; one below it
    /// already, or in a field that does not, goes on below.
    #[test]
    fn a_field_that_stops_at_zero_stops_there() {
        let mut s = Scrub::press(2.0, MM, true, [0.0; 3], RIGHT, 0.0).unwrap();
        s.update(at(-5.0), 0.0, false, 1.0);
        assert_eq!(s.value(), 0.0);
        let mut s = Scrub::press(-2.0, MM, true, [0.0; 3], RIGHT, 0.0).unwrap();
        s.update(at(-1.0), 0.0, false, 1.0);
        assert!(close(s.value(), -3.0));
        let mut s = Scrub::press(2.0, MM, false, [0.0; 3], RIGHT, 0.0).unwrap();
        s.update(at(-5.0), 0.0, false, 1.0);
        assert!(close(s.value(), -3.0));
    }

    /// A press let go quickly and still is a click: nothing changes and nothing is felt. Held
    /// [`QUICK`], moved [`STILL`], the grip pressed or the stick pushed, it is a change.
    #[test]
    fn a_click_without_moving_stays_a_click() {
        let mut s = Scrub::press(5.0, MM, false, [0.0; 3], RIGHT, 0.0).unwrap();
        for (cm, t) in [(0.0, 0.05), (0.5, 0.1), (-0.9, 0.2), (0.99, QUICK - 0.01)] {
            assert_eq!(s.update(at(cm), 0.1, false, t), None, "{cm} cm at {t} s");
            assert!(!s.started());
            assert_eq!(s.value(), 5.0);
        }
        assert!(!past_click([0.0; 3], 0.0, at(0.9), 0.2));
        assert!(past_click([0.0; 3], 0.0, at(1.0), 0.1), "moved a centimetre");
        assert!(past_click([0.0; 3], 0.0, at(0.0), QUICK), "held");
        assert!(past_click([0.0; 3], 0.0, Some([0.0, 0.0, 0.011]), 0.0), "moved any way");
        assert!(!past_click([0.0; 3], 0.0, None, 0.1), "a hand not tracked has not moved");
        assert!(!past_click([0.0; 3], 0.0, Some([f64::NAN; 3]), 0.1));
        assert!(!past_click([0.0; 3], 0.0, at(0.0), f64::NAN), "a time that is not one has not passed");
        let mut grip = Scrub::press(5.0, MM, false, [0.0; 3], RIGHT, 0.0).unwrap();
        assert_eq!(grip.update(at(0.0), 0.0, true, 0.05), Some(Felt::Level), "the grip starts it, snapping");
        assert!(grip.started() && grip.snapping());
        let mut stick = Scrub::press(5.0, MM, false, [0.0; 3], RIGHT, 0.0).unwrap();
        assert_eq!(stick.update(at(0.0), 0.9, false, 0.05), Some(Felt::Level));
        assert!(stick.started());
        let mut moved = Scrub::press(5.0, MM, false, [0.0; 3], RIGHT, 0.0).unwrap();
        assert_eq!(moved.update(at(1.2), 0.0, false, 0.05), Some(Felt::Started));
        assert!(close(moved.value(), 6.2), "the move since the press counts: {}", moved.value());
    }

    /// Input that is not a number is left out: no press on a value, hand, time or right that is
    /// not one; a hand that is not one, or not tracked, moves nothing; a stick that is not one is
    /// at rest.
    #[test]
    fn input_that_is_not_a_number_is_ignored() {
        let nan = [f64::NAN; 3];
        assert!(Scrub::press(f64::NAN, MM, false, [0.0; 3], RIGHT, 0.0).is_none());
        assert!(Scrub::press(f64::INFINITY, MM, false, [0.0; 3], RIGHT, 0.0).is_none());
        assert!(Scrub::press(2e12, MM, false, [0.0; 3], RIGHT, 0.0).is_none(), "past what a field holds");
        assert!(Scrub::press(1.0, MM, false, nan, RIGHT, 0.0).is_none());
        assert!(Scrub::press(1.0, MM, false, [0.0; 3], nan, 0.0).is_none());
        assert!(Scrub::press(1.0, MM, false, [0.0; 3], RIGHT, f64::NAN).is_none());
        let mut s = started(7.0, MM);
        s.update(at(2.0), 0.0, false, 0.5);
        for hand in [Some(nan), None, Some([f64::INFINITY, 0.0, 0.0])] {
            assert_eq!(s.update(hand, f32::NAN, false, 0.6), None, "{hand:?}");
            assert!(close(s.value(), 9.0));
        }
        assert_eq!(s.level(), Level::Normal);
        // Back where it was tracked last: from there on.
        s.update(at(3.0), 0.0, false, 0.7);
        assert!(close(s.value(), 10.0));
        // Grids of no size leave a value as it is.
        assert_eq!(on_grid(1.234, 0.0), 1.234);
        assert_eq!(on_grid(1.234, f64::NAN), 1.234);
        assert!(on_grid(f64::NAN, 1.0).is_nan());
        assert_eq!(grid_steps(1.5, 3, -1.0), 1.5);
    }

    /// A value following a travel of its own (a handle on the model): counted in normal steps,
    /// from where the travel stood at the start; kept within the bounds asked for, which never
    /// push a value that starts outside them further out; a lean of no height follows evenly.
    #[test]
    fn a_value_follows_a_travel_within_its_bounds() {
        let mut f = Follow::start(5.0, MM, 100.0).unwrap();
        assert_eq!(f.update(Some(100.0), 0.0, false), None);
        assert_eq!(f.value(), 5.0);
        f.update(Some(103.0), 0.0, false);
        assert!(close(f.value(), 8.0), "{}", f.value());
        assert_eq!((f.gain(), f.step(), f.precision(), f.quantity()), (1.0, 1.0, 0.1, MM));
        f.update(Some(103.0), 0.9, false);
        assert_eq!((f.level(), f.gain()), (Level::Large, 10.0));
        // Bounds, given either way round; one that is not a number is none.
        let mut kept = Follow::start(5.0, MM, 0.0).unwrap().within(9.0, 2.0);
        kept.update(Some(50.0), 0.0, false);
        assert_eq!(kept.value(), 9.0);
        kept.update(Some(-50.0), 0.0, false);
        assert_eq!(kept.value(), 2.0);
        let mut above = Follow::start(5.0, MM, 0.0).unwrap().within(0.0, f64::NAN);
        above.update(Some(-50.0), 0.0, false);
        assert_eq!(above.value(), 0.0);
        above.update(Some(1e6), 0.0, false);
        assert!(close(above.value(), 1e6 + 5.0), "no upper bound: {}", above.value());
        let mut outside = Follow::start(-3.0, MM, 0.0).unwrap().within(0.0, 10.0);
        outside.update(Some(-5.0), 0.0, false);
        assert_eq!(outside.value(), -3.0, "not pushed further out");
        outside.update(Some(4.0), 0.0, false);
        assert!(close(outside.value(), 1.0));
        // A lean with no height to lean is an even follow.
        for height in [0.0, f64::NAN, f64::INFINITY] {
            let mut flat = Follow::start(1.0, Quantity::Angle { degrees: 1.0 }, 0.0).unwrap().scaled(Scale::Lean { height });
            flat.update(Some(2.0), 0.0, false);
            assert!(close(flat.value(), 3.0), "{height}: {}", flat.value());
        }
        assert!(Follow::start(f64::NAN, MM, 0.0).is_none());
        assert!(Follow::start(1.0, MM, f64::NAN).is_none());
        assert!(Follow::start(2e12, MM, 0.0).is_none());
    }

    /// The snapping's centre moves the grid a snapped value keeps to by powers of ten, and nothing
    /// else: unsnapped the value follows the travel as before, snapped it takes the lines of the
    /// centre's grid at the level the stick holds; another centre starts again from the value
    /// shown, on the new grid; the centre stays within its range.
    #[test]
    fn the_centre_moves_the_grid_a_snapped_value_keeps_to() {
        assert_eq!((MM.grid(Level::Normal, 0), MM.grid(Level::Large, 0), MM.grid(Level::Fine, 0)), (1.0, 10.0, 0.1));
        assert_eq!((MM.grid(Level::Normal, 1), MM.grid(Level::Large, 1), MM.grid(Level::Fine, 1)), (10.0, 100.0, 1.0));
        assert!(close(MM.grid(Level::Fine, -2), 0.001));
        assert_eq!(Quantity::Count { min: 1.0, max: 50.0 }.grid(Level::Normal, -2), 1.0, "a count is never finer than one");
        assert_eq!((centre_stepped(0, true), centre_stepped(0, false), centre_stepped(2, true), centre_stepped(-2, false)), (1, -1, 2, -2));
        let mut f = Follow::start(12.3, MM, 0.0).unwrap();
        assert_eq!(f.set_centre(0), None, "the same centre");
        assert_eq!(f.set_centre(1), Some(Felt::Level));
        assert_eq!((f.step(), f.gain()), (10.0, 1.0), "the grid moved, not how far the value follows");
        f.update(Some(4.0), 0.0, false);
        assert!(close(f.value(), 16.3), "unsnapped it follows as before: {}", f.value());
        assert_eq!(f.update(Some(4.0), 0.0, true), Some(Felt::Level));
        assert_eq!(f.value(), 20.0, "onto the 10 mm grid");
        f.update(Some(10.0), 0.0, true);
        assert_eq!(f.value(), 20.0, "6 mm of travel is short of the next line");
        assert_eq!(f.update(Some(13.0), 0.0, true), Some(Felt::Stepped));
        assert_eq!((f.value(), f.precision()), (30.0, 10.0));
        assert_eq!(f.set_centre(-1), Some(Felt::Level));
        assert_eq!((f.value(), f.step()), (30.0, 0.1), "it starts again from the value shown");
        f.update(Some(13.27), 0.0, true);
        assert!(close(f.value(), 30.3), "{}", f.value());
        f.set_centre(9);
        assert_eq!(f.centre(), *CENTRE_RANGE.end(), "kept within its range");
    }

    /// A number changed by the hand takes the snapping's centre as a handle's pull does, and with
    /// the snap held (the other hand's trigger) each grid line passed is felt as a step; not
    /// snapping, nothing is felt as the value moves.
    #[test]
    fn a_number_snaps_on_the_centres_grid_felt_at_each_step() {
        let right = [1.0, 0.0, 0.0];
        let mut s = Scrub::press(12.0, MM, false, [0.0; 3], right, 0.0).unwrap();
        assert_eq!(s.update(Some([0.02, 0.0, 0.0]), 0.0, false, 1.0), Some(Felt::Started));
        assert_eq!(s.update(Some([0.03, 0.0, 0.0]), 0.0, false, 1.1), None, "not snapping: nothing felt");
        assert!(close(s.value(), 15.0), "{}", s.value());
        assert_eq!(s.set_centre(1), Some(Felt::Level), "the grid moved");
        assert!(close(s.value(), 15.0), "unsnapped, the value stays: {}", s.value());
        assert_eq!(s.update(Some([0.03, 0.0, 0.0]), 0.0, true, 1.2), Some(Felt::Level), "the snap held: onto the 10 mm grid");
        assert_eq!(s.value(), 20.0);
        assert_eq!(s.update(Some([0.06, 0.0, 0.0]), 0.0, true, 1.3), None, "short of the next line: nothing felt");
        assert_eq!(s.update(Some([0.11, 0.0, 0.0]), 0.0, true, 1.4), Some(Felt::Stepped), "the next line, felt");
        assert_eq!(s.value(), 30.0);
        assert_eq!(s.set_centre(0), Some(Felt::Level), "a finer centre while snapping");
        assert_eq!(s.step(), 1.0);
    }

    /// Values on the grid show as typed: no float dust.
    #[test]
    fn grid_values_are_clean() {
        assert_eq!(on_grid(0.1 + 0.2, 0.1), 0.3);
        assert_eq!(on_grid(1.005 * 3.0, 0.001), 3.015);
        assert_eq!(grid_steps(0.3, 1, 0.1), 0.4);
        assert_eq!(grid_steps(0.30000000000000004, -1, 0.1), 0.2);
        assert_eq!(grid_steps(12.34, 1, 1.0), 13.0);
        assert_eq!(grid_steps(12.34, -1, 1.0), 12.0);
        assert_eq!(on_grid(123.4, 10.0), 120.0);
    }
}
