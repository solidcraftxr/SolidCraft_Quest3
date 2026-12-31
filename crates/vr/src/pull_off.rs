//! The "pull the headset off" gesture, which shows the real room around the model (or stops
//! showing it): a hand closes on a small area beside the headset, as on the arm of a pair of
//! glasses, and pulls out of it.
//!
//! The area ([`Zone`]) is a ball fixed to the head. Its middle is given from between the eyes in
//! the head's own directions ([`Head`]): to the hand's side, up and forward, so it turns and
//! moves with the head. The left hand's area is the right hand's mirrored. Every number of it is
//! live-tuned ([`Zone::tuned`]), and the little headset (`headset_mini`) shows it.
//!
//! The gesture arms only when everything says the hand reached for the headset and for nothing
//! else: on the frame its button goes on ([`Press`]: the grip, the trigger or either; SolidCraft's
//! button thresholds, held from [`PRESS`](solidcraft_xr::input::PRESS), 0.6, let go at
//! [`RELEASE`](solidcraft_xr::input::RELEASE), 0.4), with the hand inside its area, holding
//! nothing and touching nothing, and the other hand not grabbing something of its own. Armed, the
//! button does nothing else, and the gesture counts once the hand is more than the area's radius
//! and [`PULL`] from the area's middle: it was pulled out, whichever way. Letting go before then
//! gives it up without a word, and so does the other hand's grab going on. Once it counted, or
//! was given up with the button still held, that button does nothing until it is let go: a grab
//! never starts halfway through a hand's movement.
//!
//! Both hands may take hold at once, as two hands take a pair of glasses off: the first to pull
//! out counts, once, and the other is spent with it.
//!
//! Nothing here knows an app: [`PullOff::step`] takes distances and buttons and says what
//! happened, so the same gesture can be put into another program as it is.

use solidcraft_xr::input::{Button, Pulse};
use solidcraft_xr::view::Pose;

use crate::vector::{add, cross, dot, finite, length, scale, sub, turn, unit};

/// The area's middle: how far to the hand's side of the middle of the eyes (metres). At 0 both
/// hands' areas are one, in the middle of the face.
pub const ZONE_SIDE: f64 = 0.115;

/// The area's middle: how far above the eyes (metres; below them when negative).
pub const ZONE_UP: f64 = -0.015;

/// The area's middle: how far in front of the eyes (metres; behind them, toward the ear, when
/// negative).
pub const ZONE_FORWARD: f64 = 0.055;

/// The area's radius (metres): the button going on with the hand this near the area's middle
/// arms the gesture.
pub const ZONE_RADIUS: f64 = 0.065;

/// How far past the area's surface the hand is pulled for the gesture to count (metres). At 0 it
/// counts as the hand leaves the area.
pub const PULL: f64 = 0.015;

/// The left hand has an area too, the right hand's mirrored (1; 0: the right hand alone).
pub const BOTH_HANDS: f64 = 1.0;

/// Which button takes hold ([`BUTTONS`]): 0 the grip, 1 the trigger, 2 either.
pub const BUTTON: f64 = 0.0;

/// The names of [`BUTTON`]'s choices (message keys).
pub const BUTTONS: &[&str] = &["vr.context_pull_off_grip", "vr.context_pull_off_trigger", "vr.context_pull_off_either"];

/// A free hand coming into its area is felt (1; 0: nothing until it takes hold), so the area is
/// found without seeing it.
pub const FEEL_ZONE: f64 = 1.0;

/// A hand in its area stays in it until it is this far outside (metres): no flutter at its edge.
pub const LEAVE: f64 = 0.015;

/// Felt in a free hand as it comes into its area: very light.
pub const ENTERED: Pulse = Pulse { amplitude: 0.12, seconds: 0.02 };

/// Felt in the hand when the gesture arms: light, a hand closing on the headset.
pub const ARMED: Pulse = Pulse { amplitude: 0.2, seconds: 0.03 };

/// Felt in the hand when the gesture counts and the room changes.
pub const PULLED: Pulse = Pulse { amplitude: 0.7, seconds: 0.08 };

/// Whether the left hand has an area too ([`BOTH_HANDS`], live-tuned).
pub fn both_hands() -> bool {
    crate::tune!(BOTH_HANDS) > 0.5
}

/// Whether a free hand coming into its area is felt ([`FEEL_ZONE`], live-tuned).
pub fn feel_zone() -> bool {
    crate::tune!(FEEL_ZONE) > 0.5
}

/// `value` between `low` and `high`, and `otherwise` when it is not a number.
pub(crate) fn bounded(value: f64, low: f64, high: f64, otherwise: f64) -> f64 {
    if value.is_finite() { value.clamp(low, high) } else { otherwise }
}

/// The head in the room: where it is (the middle of the eyes) and its own right, up and back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    /// The middle of the eyes (the room, metres).
    pub at: [f64; 3],
    /// Its right, up and back directions in the room, each of length 1 and square to the others.
    pub axes: [[f64; 3]; 3],
}

impl Head {
    /// The head whose eyes are at `left` and `right`: right is from the left eye to the right one
    /// (their own right, where both are at one place), back is the eyes' own back between them.
    /// `None` while an eye's pose is not one.
    pub fn of(left: &Pose, right: &Pose) -> Option<Head> {
        let [left_right, _, left_back] = left.axes()?;
        let [right_right, _, right_back] = right.axes()?;
        let at = scale(add(left.position, right.position), 0.5);
        let across = unit(sub(right.position, left.position)).or_else(|| unit(add(left_right, right_right)))?;
        let back = add(left_back, right_back);
        let back = unit(sub(back, scale(across, dot(back, across))))?;
        let up = cross(back, across);
        (finite(at) && finite(up)).then_some(Head { at, axes: [across, up, back] })
    }

    /// `room`, a point of the room, in the head's own frame: how far to its right, above it and
    /// behind it (metres).
    pub fn local(&self, room: [f64; 3]) -> [f64; 3] {
        let from = sub(room, self.at);
        self.axes.map(|axis| dot(from, axis))
    }

    /// `local`, a point of the head's own frame, in the room.
    pub fn room(&self, local: [f64; 3]) -> [f64; 3] {
        add(self.at, turn(&self.axes, local))
    }
}

/// The trigger area: a ball fixed to the head, and how far out of it the hand is pulled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    /// Its middle from the middle of the eyes: to the hand's side, up and forward (metres).
    pub side: f64,
    pub up: f64,
    pub forward: f64,
    /// Its radius (metres).
    pub radius: f64,
    /// How far past its surface the pull counts (metres).
    pub pull: f64,
}

impl Zone {
    /// The area as the constants have it.
    pub const DEFAULT: Zone = Zone { side: ZONE_SIDE, up: ZONE_UP, forward: ZONE_FORWARD, radius: ZONE_RADIUS, pull: PULL };

    /// The area as it is set now (live tuning), within what a head and an arm allow.
    pub fn tuned() -> Zone {
        Zone {
            side: crate::tune!(ZONE_SIDE),
            up: crate::tune!(ZONE_UP),
            forward: crate::tune!(ZONE_FORWARD),
            radius: crate::tune!(ZONE_RADIUS),
            pull: crate::tune!(PULL),
        }
        .sane()
    }

    /// The area with each number within its bounds; one that is no number is the constant's.
    pub fn sane(self) -> Zone {
        Zone {
            side: bounded(self.side, 0.0, 0.5, ZONE_SIDE),
            up: bounded(self.up, -0.5, 0.5, ZONE_UP),
            forward: bounded(self.forward, -0.5, 0.5, ZONE_FORWARD),
            radius: bounded(self.radius, 0.01, 0.5, ZONE_RADIUS),
            pull: bounded(self.pull, 0.0, 0.5, PULL),
        }
    }

    /// The middle of `hand`'s area in the head's own frame (right, up, back): the right hand's
    /// (1) on the right, the left hand's (0) its mirror image.
    pub fn middle(&self, hand: usize) -> [f64; 3] {
        [if hand == 0 { -self.side } else { self.side }, self.up, -self.forward]
    }

    /// How far `point` (the head's own frame) is from the middle of `hand`'s area (metres).
    pub fn away(&self, hand: usize, point: [f64; 3]) -> f64 {
        length(sub(point, self.middle(hand)))
    }

    /// How far from the area's middle the pull counts (metres): its radius and the pull.
    pub fn outer(&self) -> f64 {
        self.radius + self.pull
    }
}

/// Which button takes hold of the headset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Press {
    #[default]
    Grip,
    Trigger,
    Either,
}

impl Press {
    /// The button as it is set now ([`BUTTON`]).
    pub fn tuned() -> Press {
        match crate::tune!(BUTTON).round() as i64 {
            1 => Press::Trigger,
            2 => Press::Either,
            _ => Press::Grip,
        }
    }

    /// Whether the grip takes hold.
    pub fn grip(self) -> bool {
        self != Press::Trigger
    }

    /// Whether the trigger takes hold.
    pub fn trigger(self) -> bool {
        self != Press::Grip
    }

    /// How far the gesture's button is pressed (0 to 1) on a hand whose grip is at `squeeze` and
    /// whose trigger is at `trigger`.
    pub fn of(self, squeeze: f32, trigger: f32) -> f32 {
        match self {
            Press::Grip => squeeze,
            Press::Trigger => trigger,
            Press::Either => squeeze.max(trigger),
        }
    }

    /// What `vr.state` calls it.
    pub fn name(self) -> &'static str {
        match self {
            Press::Grip => "grip",
            Press::Trigger => "trigger",
            Press::Either => "either",
        }
    }
}

/// Where a hand's gesture is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Waiting for the button to go on inside the area.
    #[default]
    Idle,
    /// Armed: the hand has hold of the headset and has not pulled out yet.
    Armed,
    /// Counted, or given up by the other hand's grab, with the button still held: it does nothing
    /// until it is let go.
    Spent,
}

impl State {
    /// What `vr.state` calls it.
    pub fn name(self) -> &'static str {
        match self {
            State::Idle => "idle",
            State::Armed => "armed",
            State::Spent => "spent",
        }
    }
}

/// What the gesture reads of one hand in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HandReach {
    /// How far the gesture's button is pressed on this hand, 0 to 1 ([`Press::of`]).
    pub press: f32,
    /// How far this hand's grip is pressed, 0 to 1: held outside the gesture it is a grab of its
    /// own, which the other hand's gesture gives way to.
    pub grip: f32,
    /// How far the hand is from the middle of its area (metres, [`Zone::away`]); `None` while the
    /// hand or the head is not tracked, and for a hand that has no area.
    pub away: Option<f64>,
    /// The hand holds something (the model, a part, the belt, the section, the tool arc, a press
    /// on a window).
    pub holds: bool,
    /// The hand touches something it would take hold of (its grab sphere is on it).
    pub touches: bool,
}

/// What the gesture reads in a frame: both hands, left first, and the area's size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reach {
    pub hands: [HandReach; 2],
    /// The area's radius (metres).
    pub radius: f64,
    /// How far past the area's surface the pull counts (metres).
    pub pull: f64,
}

/// What a frame did, each hand left first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Did {
    /// A free hand came into its area ([`ENTERED`] in that hand).
    pub entered: [bool; 2],
    /// The gesture armed in this hand ([`ARMED`]).
    pub armed: [bool; 2],
    /// The gesture counted, pulled by this hand: the room is to change ([`PULLED`]).
    pub pulled: Option<usize>,
    /// This hand's gesture was given up before it counted: nothing is felt.
    pub gave_up: [bool; 2],
}

/// The gesture between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PullOff {
    /// Each hand's gesture button, read as a button.
    press: [Button; 2],
    /// Each hand's grip, read as a button.
    grips: [Button; 2],
    state: [State; 2],
    /// Each hand was inside its area last frame.
    inside: [bool; 2],
}

impl PullOff {
    /// One frame: the hands as `reach` has them, and what that did.
    pub fn step(&mut self, reach: &Reach) -> Did {
        let mut did = Did::default();
        let press = [0, 1].map(|i| self.press[i].next(reach.hands[i].press));
        let grips = [0, 1].map(|i| self.grips[i].next(reach.hands[i].grip));
        (self.press, self.grips) = (press, grips);
        let radius = bounded(reach.radius, 0.0, f64::MAX, 0.0);
        let pull = bounded(reach.pull, 0.0, f64::MAX, 0.0);
        let away = reach.hands.map(|hand| hand.away.filter(|d| d.is_finite() && *d >= 0.0));
        let free = reach.hands.map(|hand| !hand.holds && !hand.touches);
        let was = self.state;
        // A hand whose button goes on inside its area with nothing else to take: it reaches for
        // the headset.
        let starts = [0, 1].map(|i| was[i] == State::Idle && press[i].pressed && free[i] && away[i].is_some_and(|d| d < radius));
        // A grip held outside the gesture is a grab of its own.
        let grabs = [0, 1].map(|i| grips[i].down && was[i] == State::Idle && !starts[i]);
        for (i, state) in was.into_iter().enumerate() {
            let other = grabs[1 - i];
            match state {
                State::Idle => {
                    if starts[i] && !other {
                        self.state[i] = State::Armed;
                        did.armed[i] = true;
                    }
                }
                State::Armed => {
                    if !press[i].down {
                        self.state[i] = State::Idle;
                        did.gave_up[i] = true;
                    } else if other {
                        self.state[i] = State::Spent;
                        did.gave_up[i] = true;
                    } else if did.pulled.is_none() && away[i].is_some_and(|d| d > radius + pull) {
                        did.pulled = Some(i);
                    }
                    // Not tracked a moment: still armed, the pull counted once it is seen again.
                }
                State::Spent => {
                    if !press[i].down {
                        self.state[i] = State::Idle;
                    }
                }
            }
        }
        // It counted once: every hand that had hold is spent with it.
        if did.pulled.is_some() {
            for state in &mut self.state {
                if *state == State::Armed {
                    *state = State::Spent;
                }
            }
        }
        for i in [0, 1] {
            // Not tracked a moment: where it was.
            let inside = match away[i] {
                Some(d) if self.inside[i] => d < radius + LEAVE,
                Some(d) => d < radius,
                None => self.inside[i],
            };
            let came = inside && !self.inside[i];
            self.inside[i] = inside;
            did.entered[i] = came && self.state[i] == State::Idle && !press[i].down && free[i] && !grabs[1 - i];
        }
        did
    }

    /// The gesture holds `hand`'s button (armed, or spent and not let go yet): nothing else is to
    /// read it this frame.
    pub fn holds_button(&self, hand: usize) -> bool {
        self.state.get(hand).is_some_and(|state| *state != State::Idle)
    }

    /// Where `hand`'s gesture is.
    pub fn state(&self, hand: usize) -> State {
        self.state.get(hand).copied().unwrap_or_default()
    }

    /// Whether `hand` is inside its area, as the last frame found it.
    pub fn inside(&self, hand: usize) -> bool {
        self.inside.get(hand).copied().unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: usize = 0;
    const RIGHT: usize = 1;

    /// The area's size in these tests: 0.10 m, and 0.06 m past it.
    const RADIUS: f64 = 0.10;
    const OUT: f64 = 0.06;

    /// A hand with the gesture's button (its grip) at `press`, `away` from its area's middle.
    fn hand(press: f32, away: f64) -> HandReach {
        HandReach { press, grip: press, away: Some(away), holds: false, touches: false }
    }

    /// A hand at rest with no area.
    const NONE: HandReach = HandReach { press: 0.0, grip: 0.0, away: None, holds: false, touches: false };

    /// A frame with the right hand's button at `press`, `away` from its area's middle, and the
    /// left hand at rest.
    fn right(press: f32, away: f64) -> Reach {
        Reach { hands: [NONE, hand(press, away)], radius: RADIUS, pull: OUT }
    }

    /// Steps `gesture` through `frames`, returning what each did.
    fn run(gesture: &mut PullOff, frames: &[Reach]) -> Vec<Did> {
        frames.iter().map(|r| gesture.step(r)).collect()
    }

    const NOTHING: Did = Did { entered: [false; 2], armed: [false; 2], pulled: None, gave_up: [false; 2] };

    fn armed(hand: usize) -> Did {
        let mut did = NOTHING;
        did.armed[hand] = true;
        did
    }

    fn pulled(hand: usize) -> Did {
        Did { pulled: Some(hand), ..NOTHING }
    }

    fn gave_up(hand: usize) -> Did {
        let mut did = NOTHING;
        did.gave_up[hand] = true;
        did
    }

    /// The button going on inside the area arms it; pulling the hand out past the radius and the
    /// pull counts, once; the button is the gesture's until it is let go, and the same again
    /// counts again (the room back off).
    #[test]
    fn a_press_in_the_area_pulled_out_counts_once() {
        let mut g = PullOff::default();
        // Held already as it starts inside: it came in with the button up, which is felt.
        let steps = run(&mut g, &[right(0.0, 0.05), right(1.0, 0.05)]);
        assert_eq!(steps[1], armed(RIGHT));
        assert!(g.holds_button(RIGHT), "armed on the frame it goes on: the button does nothing else then");
        assert!(!g.holds_button(LEFT));
        assert_eq!(g.state(RIGHT), State::Armed);
        // Out of the area but not past the pull (0.15 m of 0.16), then past it.
        assert_eq!(run(&mut g, &[right(1.0, 0.15), right(1.0, 0.17)]), [NOTHING, pulled(RIGHT)]);
        assert_eq!(g.state(RIGHT), State::Spent);
        // Held on and pulled farther, and brought back in: nothing more, and still nothing else
        // reads the button.
        assert_eq!(run(&mut g, &[right(1.0, 0.6), right(1.0, 0.05)]), [NOTHING, NOTHING]);
        assert!(g.holds_button(RIGHT));
        assert_eq!(g.step(&right(0.0, 0.05)), NOTHING);
        assert!(!g.holds_button(RIGHT), "let go: the button is free again");
        // The same gesture again.
        assert_eq!(run(&mut g, &[right(1.0, 0.02), right(1.0, 0.2)]), [armed(RIGHT), pulled(RIGHT)]);
    }

    /// With no pull asked for it counts as the hand leaves the area.
    #[test]
    fn with_no_pull_it_counts_at_the_areas_edge() {
        let mut g = PullOff::default();
        let at = |press: f32, away: f64| Reach { pull: 0.0, ..right(press, away) };
        assert_eq!(run(&mut g, &[at(1.0, 0.05), at(1.0, 0.099), at(1.0, 0.101)]), [armed(RIGHT), NOTHING, pulled(RIGHT)]);
    }

    /// It never arms but on the button going on, inside the area, with the hand holding and
    /// touching nothing and the other hand not grabbing.
    #[test]
    fn it_arms_only_on_a_free_press_inside_the_area() {
        let arms = |frames: &[Reach]| {
            let mut g = PullOff::default();
            run(&mut g, frames).iter().any(|did| did.armed != [false; 2])
        };
        let with = |left: HandReach, right: HandReach| Reach { hands: [left, right], radius: RADIUS, pull: OUT };
        let grabbing = HandReach { press: 0.0, grip: 1.0, away: None, holds: false, touches: false };
        assert!(arms(&[right(0.0, 0.099), right(0.7, 0.099)]));
        assert!(!arms(&[right(0.0, 0.101), right(1.0, 0.101)]), "outside the area");
        assert!(!arms(&[right(1.0, 0.6), right(1.0, 0.05)]), "held already, then brought into the area: no edge");
        assert!(!arms(&[with(grabbing, hand(0.0, 0.05)), with(grabbing, hand(1.0, 0.05))]), "the other hand grabs");
        assert!(!arms(&[with(NONE, hand(0.0, 0.05)), with(grabbing, hand(1.0, 0.05))]), "the other hand's grab at once");
        assert!(!arms(&[right(0.0, 0.05), with(NONE, HandReach { holds: true, ..hand(1.0, 0.05) })]), "the hand holds something");
        assert!(!arms(&[right(0.0, 0.05), with(NONE, HandReach { touches: true, ..hand(1.0, 0.05) })]), "it touches something");
        assert!(!arms(&[right(0.0, 0.05), right(0.59, 0.05)]), "not pressed far enough");
        assert!(!arms(&[right(0.0, 0.05), with(NONE, HandReach { away: None, ..hand(1.0, 0.05) })]), "not tracked, or no area");
        assert!(!arms(&[right(0.0, 0.05), right(1.0, f64::NAN)]), "a distance that is not one");
        assert!(!arms(&[right(0.0, 0.05), right(f32::NAN, 0.05)]), "a button that is not a number is not pressed");
        assert!(!arms(&[right(0.0, 0.05), Reach { radius: f64::NAN, ..right(1.0, 0.05) }]), "an area with no size");
        // The other hand's grab let go first: the hand arms on its next press.
        assert!(arms(&[with(grabbing, hand(0.0, 0.05)), with(NONE, hand(0.0, 0.05)), with(NONE, hand(1.0, 0.05))]));
    }

    /// Letting go before the pull gives it up, and the button is free at once; the other hand's
    /// grab going on gives it up too, and the button then does nothing until let go.
    #[test]
    fn letting_go_or_the_other_hands_grab_gives_it_up() {
        let mut g = PullOff::default();
        assert_eq!(run(&mut g, &[right(1.0, 0.05), right(0.0, 0.12)]), [armed(RIGHT), gave_up(RIGHT)]);
        assert!(!g.holds_button(RIGHT));
        // Pulled away after letting go: nothing.
        assert_eq!(g.step(&right(0.0, 0.6)), NOTHING);

        let mut g = PullOff::default();
        let grabbing = HandReach { press: 0.0, grip: 1.0, away: None, holds: false, touches: false };
        let with_grab = |away: f64| Reach { hands: [grabbing, hand(1.0, away)], radius: RADIUS, pull: OUT };
        assert_eq!(run(&mut g, &[right(1.0, 0.05), with_grab(0.05)]), [armed(RIGHT), gave_up(RIGHT)]);
        assert_eq!(g.state(RIGHT), State::Spent);
        assert!(g.holds_button(RIGHT), "the button still held: it grabs nothing halfway");
        assert_eq!(run(&mut g, &[right(1.0, 0.6), right(0.0, 0.6)]), [NOTHING, NOTHING], "no pull counts once given up");
        assert!(!g.holds_button(RIGHT));
    }

    /// Two hands take hold as they take a pair of glasses off, in one frame or one after the
    /// other: the first to pull out counts, once, and the other is spent with it.
    #[test]
    fn two_hands_take_hold_and_count_once() {
        let both = |press: [f32; 2], away: [f64; 2]| Reach { hands: [hand(press[0], away[0]), hand(press[1], away[1])], radius: RADIUS, pull: OUT };
        // Both in one frame.
        let mut g = PullOff::default();
        let did = g.step(&both([1.0, 1.0], [0.05, 0.05]));
        assert_eq!(did.armed, [true, true]);
        assert_eq!(g.step(&both([1.0, 1.0], [0.2, 0.2])).pulled, Some(LEFT), "both out in one frame: one count");
        assert_eq!((g.state(LEFT), g.state(RIGHT)), (State::Spent, State::Spent));
        assert_eq!(g.step(&both([1.0, 1.0], [0.3, 0.3])), NOTHING);
        assert_eq!(g.step(&both([0.0, 0.0], [0.3, 0.3])), NOTHING);
        assert!(!g.holds_button(LEFT) && !g.holds_button(RIGHT));
        // One after the other: the second hand's hold is no grab, so the first keeps its own.
        let mut g = PullOff::default();
        assert_eq!(g.step(&both([0.0, 1.0], [0.3, 0.05])), armed(RIGHT));
        assert_eq!(g.step(&both([1.0, 1.0], [0.05, 0.05])), armed(LEFT));
        assert_eq!(g.step(&both([1.0, 1.0], [0.05, 0.2])), pulled(RIGHT));
        assert_eq!(g.step(&both([1.0, 1.0], [0.2, 0.2])), NOTHING, "the left hand was spent with it");
    }

    /// The button is read with SolidCraft's thresholds: one eased to half-way stays held (no
    /// giving up), one let out past 0.4 is let go.
    #[test]
    fn the_button_is_read_with_the_button_thresholds() {
        let mut g = PullOff::default();
        assert_eq!(run(&mut g, &[right(1.0, 0.05), right(0.45, 0.05)]), [armed(RIGHT), NOTHING]);
        assert_eq!(g.step(&right(0.39, 0.05)), gave_up(RIGHT));
        // The other hand's grip eased in but not past 0.6 is no grab.
        let eased = HandReach { press: 0.0, grip: 0.55, away: None, holds: false, touches: false };
        let with = |away: f64| Reach { hands: [eased, hand(1.0, away)], radius: RADIUS, pull: OUT };
        assert_eq!(run(&mut g, &[with(0.05), with(0.05), with(0.17)]), [armed(RIGHT), NOTHING, pulled(RIGHT)]);
    }

    /// Tracking lost while armed keeps it armed; the pull counts once the hand is seen again.
    #[test]
    fn tracking_lost_while_armed_waits() {
        let mut g = PullOff::default();
        assert_eq!(g.step(&right(1.0, 0.03)), armed(RIGHT));
        let lost = Reach { hands: [NONE, HandReach { away: None, ..hand(1.0, 0.0) }], radius: RADIUS, pull: OUT };
        assert_eq!(g.step(&lost), NOTHING);
        assert_eq!(g.step(&right(1.0, f64::INFINITY)), NOTHING);
        assert_eq!(g.state(RIGHT), State::Armed);
        assert_eq!(g.step(&right(1.0, 0.17)), pulled(RIGHT));
    }

    /// A free hand coming into its area is felt once; it is in until it is clearly out, and a
    /// hand that could not take hold (its button held, or holding something) is not told.
    #[test]
    fn a_free_hand_coming_into_its_area_is_felt_once() {
        let entered = |did: Did| did.entered[RIGHT];
        let mut g = PullOff::default();
        assert!(!entered(g.step(&right(0.0, 0.3))));
        assert!(entered(g.step(&right(0.0, 0.09))));
        assert!(g.inside(RIGHT));
        assert!(!entered(g.step(&right(0.0, 0.05))), "still in");
        assert!(!entered(g.step(&right(0.0, 0.11))), "at the edge: still in");
        assert!(g.inside(RIGHT));
        assert!(!entered(g.step(&right(0.0, 0.09))), "and back: no second tick");
        assert!(!entered(g.step(&right(0.0, 0.12))));
        assert!(!g.inside(RIGHT), "clearly out");
        // Not tracked a moment inside: no tick as it is seen again.
        assert!(entered(g.step(&right(0.0, 0.05))));
        assert!(!entered(g.step(&Reach { hands: [NONE, NONE], radius: RADIUS, pull: OUT })));
        assert!(!entered(g.step(&right(0.0, 0.05))));
        // Brought in with the button held, or holding something: it could not take hold.
        let mut g = PullOff::default();
        assert!(!entered(g.step(&right(1.0, 0.3))));
        assert!(!entered(g.step(&right(1.0, 0.05))));
        let mut g = PullOff::default();
        let holding = Reach { hands: [NONE, HandReach { holds: true, ..hand(0.0, 0.05) }], radius: RADIUS, pull: OUT };
        assert!(!entered(g.step(&right(0.0, 0.3))));
        assert!(!entered(g.step(&holding)));
    }

    /// The head's frame: right from the left eye to the right one, back as the eyes look back,
    /// and a point there and back again.
    #[test]
    fn the_heads_frame_follows_the_eyes() {
        let close = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-12);
        let eye = |x: f64| Pose { position: [x, 1.6, 0.0], orientation: [0.0, 0.0, 0.0, 1.0] };
        let head = Head::of(&eye(-0.032), &eye(0.032)).expect("a head");
        assert!(close(head.at, [0.0, 1.6, 0.0]));
        assert!(close(head.axes[0], [1.0, 0.0, 0.0]) && close(head.axes[1], [0.0, 1.0, 0.0]) && close(head.axes[2], [0.0, 0.0, 1.0]), "{:?}", head.axes);
        assert!(close(head.local([0.14, 1.6, -0.03]), [0.14, 0.0, -0.03]));
        // Turned a quarter turn to the left (about up): its right is the room's −Z, its back +X.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let turned = |at: [f64; 3]| Pose { position: at, orientation: [0.0, half, 0.0, half] };
        let head = Head::of(&turned([0.0, 1.6, 0.032]), &turned([0.0, 1.6, -0.032])).expect("a head");
        assert!(close(head.axes[0], [0.0, 0.0, -1.0]) && close(head.axes[2], [1.0, 0.0, 0.0]), "{:?}", head.axes);
        let point = [0.3, 1.2, -0.4];
        assert!(close(head.room(head.local(point)), point));
        // To the head's right is the room's −Z now.
        assert!(close(head.local([0.0, 1.6, -0.14]), [0.14, 0.0, 0.0]));
        // Eyes at one place: their own right stands in. A pose that is not one: no head.
        assert!(Head::of(&eye(0.0), &eye(0.0)).is_some_and(|head| head.axes[0] == [1.0, 0.0, 0.0]));
        assert!(Head::of(&eye(0.0), &Pose { position: [0.0; 3], orientation: [0.0; 4] }).is_none());
        assert!(Head::of(&eye(f64::NAN), &eye(0.0)).is_none());
    }

    /// The area's middle is to each hand's own side, forward of the eyes, and its bounds hold
    /// whatever was tuned.
    #[test]
    fn the_area_is_mirrored_for_the_left_hand_and_stays_in_bounds() {
        let zone = Zone::DEFAULT;
        let right = [ZONE_SIDE, ZONE_UP, -ZONE_FORWARD];
        assert_eq!(zone.middle(RIGHT), right);
        assert_eq!(zone.middle(LEFT), [-ZONE_SIDE, ZONE_UP, -ZONE_FORWARD]);
        assert_eq!(zone.away(RIGHT, right), 0.0);
        assert!((zone.away(LEFT, right) - 2.0 * ZONE_SIDE).abs() < 1e-12);
        assert!((zone.outer() - (ZONE_RADIUS + PULL)).abs() < 1e-12);
        assert_eq!(zone.sane(), zone);
        let wild = Zone { side: -3.0, up: f64::NAN, forward: 9.0, radius: 0.0, pull: f64::INFINITY }.sane();
        assert_eq!(wild, Zone { side: 0.0, up: ZONE_UP, forward: 0.5, radius: 0.01, pull: PULL });
    }

    /// Which button takes hold: the grip, the trigger, or whichever is pressed farther.
    #[test]
    fn the_button_is_the_grip_the_trigger_or_either() {
        assert_eq!((Press::Grip.of(0.8, 0.2), Press::Trigger.of(0.8, 0.2), Press::Either.of(0.8, 0.2)), (0.8, 0.2, 0.8));
        assert_eq!(Press::Either.of(0.1, 0.9), 0.9);
        assert!(Press::Grip.grip() && !Press::Grip.trigger());
        assert!(!Press::Trigger.grip() && Press::Trigger.trigger());
        assert!(Press::Either.grip() && Press::Either.trigger());
        assert_eq!(Press::default(), Press::Grip);
    }
}
