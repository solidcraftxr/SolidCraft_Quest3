//! The "pull the headset off" gesture, which shows the real room around the model (or stops
//! showing it): the right hand closes its grip beside the headset and pulls away from the head,
//! as taking a headset off does.
//!
//! It arms only when everything says the hand reached for the headset and for nothing else: on
//! the frame the right grip goes on (SolidCraft's button thresholds: held from
//! [`PRESS`](solidcraft_xr::input::PRESS), 0.6, let go at [`RELEASE`](solidcraft_xr::input::RELEASE),
//! 0.4), with the grip's origin within [`REACH`] of the head (between the eyes), the right hand holding
//! nothing and its grab sphere touching nothing, and the left grip not held. Armed, the right
//! grip does nothing else (it grabs neither the room nor a part), and the gesture counts once the
//! hand is [`PULL`] farther from the head than where it armed, whichever way it went. Letting go
//! of the right grip before then gives it up without a word, and so does the left grip going on.
//! Once it counted, or was given up with the right grip still held, that grip does nothing until
//! it is let go: a grab never starts halfway through a hand's movement.

use solidcraft_xr::input::{Button, Pulse};

use crate::vector::{finite, length, sub};

/// The grip arms the gesture only this near the head (metres, from the grip's origin to between
/// the eyes): a hand beside the headset, not one held up in front of the face to look at.
pub const REACH: f64 = 0.30;

/// How much farther from the head than where it armed the hand goes for the gesture to count
/// (metres).
pub const PULL: f64 = 0.12;

/// Felt in the right hand when the gesture arms: light, a hand closing on the headset.
pub const ARMED: Pulse = Pulse { amplitude: 0.2, seconds: 0.03 };

/// Felt in the right hand when the gesture counts and the room changes.
pub const PULLED: Pulse = Pulse { amplitude: 0.7, seconds: 0.08 };

/// Where the gesture is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum State {
    /// Waiting for the right grip to go on near the head.
    #[default]
    Idle,
    /// Armed, the hand `from` metres from the head then.
    Armed { from: f64 },
    /// Counted, or given up by the left grip, with the right grip still held: it does nothing
    /// until it is let go.
    Spent,
}

/// What the gesture reads in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// How far each grip is pressed, 0 to 1, left first.
    pub squeeze: [f32; 2],
    /// Where the right grip's origin is in the room; `None` while it is not tracked.
    pub hand: Option<[f64; 3]>,
    /// Where the head is (between the eyes) in the room; `None` while it is not tracked.
    pub head: Option<[f64; 3]>,
    /// The right hand holds something (the model, a part, the belt, the section, the tool arc, a
    /// press on the window).
    pub holds: bool,
    /// The right hand's grab sphere touches something it would take hold of.
    pub touches: bool,
}

/// What a frame did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing changed (or only what the gesture keeps to itself).
    Nothing,
    /// The gesture armed: [`ARMED`] in the right hand.
    Armed,
    /// The gesture counted: the room is to change ([`PULLED`] in the right hand).
    Pulled,
    /// The gesture was given up before it counted: nothing is felt.
    GaveUp,
}

/// The gesture between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PullOff {
    /// Both grips read as buttons, left first.
    grips: [Button; 2],
    state: State,
}

impl PullOff {
    /// One frame: the grips as `reach` has them, and what that did.
    pub fn step(&mut self, reach: &Reach) -> Step {
        let [left, right] = [0, 1].map(|i| self.grips[i].next(reach.squeeze[i]));
        self.grips = [left, right];
        let distance = match (reach.hand, reach.head) {
            (Some(hand), Some(head)) if finite(hand) && finite(head) => Some(length(sub(hand, head))),
            _ => None,
        };
        match self.state {
            State::Idle => match distance {
                Some(from) if right.pressed && !left.down && !reach.holds && !reach.touches && from < REACH => {
                    self.state = State::Armed { from };
                    Step::Armed
                }
                _ => Step::Nothing,
            },
            State::Armed { from } => {
                if !right.down {
                    self.state = State::Idle;
                    Step::GaveUp
                } else if left.down {
                    self.state = State::Spent;
                    Step::GaveUp
                } else if distance.is_some_and(|d| d > from + PULL) {
                    self.state = State::Spent;
                    Step::Pulled
                } else {
                    // Not tracked a moment: still armed, the pull counted from where it armed.
                    Step::Nothing
                }
            }
            State::Spent => {
                if !right.down {
                    self.state = State::Idle;
                }
                Step::Nothing
            }
        }
    }

    /// The gesture holds the right grip (armed, or spent and not let go yet): nothing else is to
    /// read it this frame.
    pub fn holds_grip(&self) -> bool {
        self.state != State::Idle
    }

    /// Where the gesture is.
    pub fn state(&self) -> State {
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: [f64; 3] = [0.0, 1.6, 0.0];

    /// A frame with the right grip at `squeeze` this far right of the head, the left grip at
    /// `left`, holding and touching nothing.
    fn at(squeeze: f32, right_of_head: f64, left: f32) -> Reach {
        Reach { squeeze: [left, squeeze], hand: Some([right_of_head, HEAD[1], HEAD[2]]), head: Some(HEAD), holds: false, touches: false }
    }

    /// Steps `gesture` through `frames`, returning what each did.
    fn run(gesture: &mut PullOff, frames: &[Reach]) -> Vec<Step> {
        frames.iter().map(|r| gesture.step(r)).collect()
    }

    /// The grip going on beside the head arms it; pulling the hand 0.12 m farther away counts,
    /// once; the grip is the gesture's until it is let go, and the same again counts again (the
    /// room back off).
    #[test]
    fn a_grip_beside_the_head_pulled_away_counts_once() {
        let mut g = PullOff::default();
        let steps = run(&mut g, &[at(0.0, 0.2, 0.0), at(1.0, 0.2, 0.0)]);
        assert_eq!(steps, [Step::Nothing, Step::Armed]);
        assert!(g.holds_grip(), "armed on the frame it goes on: the grip grabs nothing then");
        assert_eq!(g.state(), State::Armed { from: 0.2 });
        // Not far enough yet (0.11 m), then far enough.
        assert_eq!(run(&mut g, &[at(1.0, 0.31, 0.0), at(1.0, 0.33, 0.0)]), [Step::Nothing, Step::Pulled]);
        // Held on and pulled farther: nothing more, and still nothing else reads the grip.
        assert_eq!(run(&mut g, &[at(1.0, 0.6, 0.0), at(1.0, 0.2, 0.0)]), [Step::Nothing, Step::Nothing]);
        assert!(g.holds_grip());
        assert_eq!(g.step(&at(0.0, 0.6, 0.0)), Step::Nothing);
        assert!(!g.holds_grip(), "let go: the grip is free again");
        // The same gesture again.
        assert_eq!(run(&mut g, &[at(1.0, 0.15, 0.0), at(1.0, 0.28, 0.0)]), [Step::Armed, Step::Pulled]);
    }

    /// The pull counts whichever way the hand goes from the head: down, back, forward.
    #[test]
    fn the_pull_counts_in_any_direction() {
        for away in [[0.0, -0.33, 0.0], [0.0, 0.0, 0.33], [0.0, 0.0, -0.33], [-0.2, -0.2, -0.2]] {
            let mut g = PullOff::default();
            let near = Reach { hand: Some([0.0, HEAD[1] - 0.2, 0.0]), ..at(1.0, 0.0, 0.0) };
            assert_eq!(g.step(&near), Step::Armed, "{away:?}");
            let far = Reach { hand: Some([away[0], HEAD[1] + away[1], away[2]]), ..near };
            assert_eq!(g.step(&far), Step::Pulled, "{away:?}");
        }
    }

    /// It never arms but on the right grip going on, near the head, with the left grip not held
    /// and the right hand holding and touching nothing.
    #[test]
    fn it_arms_only_on_a_free_right_grip_going_on_near_the_head() {
        let arms = |frames: &[Reach]| {
            let mut g = PullOff::default();
            run(&mut g, frames).contains(&Step::Armed)
        };
        assert!(arms(&[at(0.0, 0.29, 0.0), at(0.7, 0.29, 0.0)]));
        assert!(!arms(&[at(0.0, 0.31, 0.0), at(1.0, 0.31, 0.0)]), "too far from the head");
        assert!(!arms(&[at(1.0, 0.6, 0.0), at(1.0, 0.2, 0.0)]), "held already, then brought to the head: no edge");
        assert!(!arms(&[at(0.0, 0.2, 1.0), at(1.0, 0.2, 1.0)]), "the left grip held");
        assert!(!arms(&[at(0.0, 0.2, 0.0), at(1.0, 0.2, 1.0)]), "both grips at once");
        assert!(!arms(&[at(0.0, 0.2, 0.0), Reach { holds: true, ..at(1.0, 0.2, 0.0) }]), "the hand holds something");
        assert!(!arms(&[at(0.0, 0.2, 0.0), Reach { touches: true, ..at(1.0, 0.2, 0.0) }]), "the grab sphere touches something");
        assert!(!arms(&[at(0.0, 0.2, 0.0), at(0.59, 0.2, 0.0)]), "not pressed far enough");
        assert!(!arms(&[at(0.0, 0.2, 0.0), Reach { head: None, ..at(1.0, 0.2, 0.0) }]), "the head not tracked");
        assert!(!arms(&[at(0.0, 0.2, 0.0), Reach { hand: None, ..at(1.0, 0.2, 0.0) }]), "the hand not tracked");
        assert!(!arms(&[at(0.0, 0.2, 0.0), Reach { hand: Some([f64::NAN, 1.6, 0.0]), ..at(1.0, 0.2, 0.0) }]), "a place that is not one");
        assert!(!arms(&[at(0.0, 0.2, 0.0), at(f32::NAN, 0.2, 0.0)]), "a grip that is not a number is not pressed");
        // The left grip let go first: the right arms on its next press.
        assert!(arms(&[at(0.0, 0.2, 1.0), at(0.0, 0.2, 0.0), at(1.0, 0.2, 0.0)]));
    }

    /// Letting go of the right grip before the pull gives it up, and the grip is free at once;
    /// the left grip going on gives it up too, and the right grip then does nothing until let go.
    #[test]
    fn letting_go_or_the_left_grip_gives_it_up() {
        let mut g = PullOff::default();
        assert_eq!(run(&mut g, &[at(0.0, 0.2, 0.0), at(1.0, 0.2, 0.0), at(0.0, 0.25, 0.0)]), [Step::Nothing, Step::Armed, Step::GaveUp]);
        assert!(!g.holds_grip());
        // Pulled away after letting go: nothing.
        assert_eq!(g.step(&at(0.0, 0.6, 0.0)), Step::Nothing);

        let mut g = PullOff::default();
        assert_eq!(run(&mut g, &[at(1.0, 0.2, 0.0), at(1.0, 0.2, 1.0)]), [Step::Armed, Step::GaveUp]);
        assert_eq!(g.state(), State::Spent);
        assert!(g.holds_grip(), "the right grip still held: it grabs nothing halfway");
        assert_eq!(run(&mut g, &[at(1.0, 0.6, 0.0), at(0.0, 0.6, 0.0)]), [Step::Nothing, Step::Nothing], "no pull counts once given up");
        assert!(!g.holds_grip());
    }

    /// The grips are read with SolidCraft's thresholds: a grip eased to half-way stays held (no
    /// giving up), one let out past 0.4 is let go.
    #[test]
    fn the_grip_is_read_with_the_button_thresholds() {
        let mut g = PullOff::default();
        assert_eq!(run(&mut g, &[at(1.0, 0.2, 0.0), at(0.45, 0.2, 0.0)]), [Step::Armed, Step::Nothing]);
        assert_eq!(g.step(&at(0.39, 0.2, 0.0)), Step::GaveUp);
        // The left grip eased in but not past 0.6 does not give it up.
        assert_eq!(run(&mut g, &[at(1.0, 0.2, 0.0), at(1.0, 0.2, 0.55), at(1.0, 0.33, 0.55)]), [Step::Armed, Step::Nothing, Step::Pulled]);
    }

    /// Tracking lost while armed keeps it armed; the pull is counted from where it armed once the
    /// hand and the head are seen again.
    #[test]
    fn tracking_lost_while_armed_waits() {
        let mut g = PullOff::default();
        assert_eq!(g.step(&at(1.0, 0.1, 0.0)), Step::Armed);
        assert_eq!(g.step(&Reach { hand: None, ..at(1.0, 0.5, 0.0) }), Step::Nothing);
        assert_eq!(g.step(&Reach { head: Some([f64::INFINITY; 3]), ..at(1.0, 0.5, 0.0) }), Step::Nothing);
        assert_eq!(g.state(), State::Armed { from: 0.1 });
        assert_eq!(g.step(&at(1.0, 0.23, 0.0)), Step::Pulled);
    }
}
