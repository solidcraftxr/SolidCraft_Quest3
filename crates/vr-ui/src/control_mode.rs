//! The control mode (Preferences › XR › VR › Buttons, "Control mode"): which of a hand's inputs
//! is its trigger and which its lower face button.
//!
//! Letting go of a trigger moves the controller a little; letting go of a face button hardly
//! does. Mode A is the controller as it is. Mode B swaps, on each hand, the trigger with the
//! lower face button (A on the right, X on the left) where the controllers are read
//! ([`ControlMode::apply`]), before anything else reads them: everything the trigger did the
//! button does, and the other way round, with no other code knowing. (In mode B a shape is also
//! drawn by presses alone: `sketch_draw`.)
//!
//! The right B held is not Back ([`BackHold`]): B alone is Back, B held [`BACK_HOLD_SECONDS`]
//! deletes what is selected, in the model and in a sketch ([`Held::Delete`]); in a sketch with
//! nothing selected it is the left Y and accepts as Y does (it finishes the sketch,
//! [`Held::Accept`]), so the right hand can end a sketch by itself. Where a hold has a use, B
//! acts when it is let go, not as it goes down, so that a hold never goes back a step first.
//!
//! In an open sketch mode B gives the inputs the swap leaves over their own work
//! ([`SketchKeys`]): the right trigger held snaps what is drawn, dragged or changed to the unit
//! steps (and finishes no sketch), the left trigger held keeps the point off the sketch's other
//! elements, and X pressed while a shape is drawn makes it construction geometry or normal again.
//!
//! Reading the finger's slide along the right trigger as a scroll wheel that picks the sketch
//! tool was tried with it (2026-12-04) and taken out again: the sensor could not be read
//! reliably enough in the hand.

use solidcraft_ui_egui::vr_settings::ControlMode as Mode;
use solidcraft_xr::input::{Hand, HandInput, PRESS, Pulse, RELEASE};

/// On trial (2026-12-06): in mode A a trigger is pressed from this far down (0 to 1), a touch of
/// it, and let go under half of that; it then reads fully pulled or not at all, as mode B's
/// does. At or above [`PRESS`] the trial is off and the trigger reads as the controller gives
/// it.
const TRIGGER_PRESS_A: f64 = 0.02;

/// The right B held this long (seconds) is a hold ([`Held`]); let go sooner it is B, read held
/// for [`BACK_TAP_SECONDS`] from then.
pub(crate) const BACK_HOLD_SECONDS: f64 = 0.3;
const BACK_TAP_SECONDS: f64 = 0.05;

/// What the right B does once it is held [`BACK_HOLD_SECONDS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    /// It is the left Y: it accepts (it finishes the sketch).
    Accept,
    /// What is selected is deleted (the frame's to do); B then does nothing until let go.
    Delete,
}

/// The right B, between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum BackHold {
    /// B is up.
    #[default]
    Up,
    /// B went down where a hold of it has no use: it is B until it is let go.
    Plain,
    /// B went down at this time where a hold does this: not yet a tap or a hold.
    Waiting(f64, Held),
    /// B was let go before the hold: read held until this time.
    Tap(f64),
    /// B was held: it is the left Y until it is let go.
    Accept,
    /// B was held and its hold's work is done: nothing until it is let go.
    Spent,
}

impl BackHold {
    /// `hands` with the right B read as a tap or a hold at `now` (seconds). `held`: what a hold
    /// of it does where the user is, as B goes down (none: B is B as it goes down). Where a hold
    /// does something B reads let go while it is held and held for a moment once it is let go
    /// early; from [`BACK_HOLD_SECONDS`] until it is let go it is the left Y ([`Held::Accept`]),
    /// or nothing at all ([`Held::Delete`]). The hold reached this frame, once.
    pub(crate) fn apply(&mut self, mut hands: [HandInput; 2], held: Option<Held>, now: f64) -> ([HandInput; 2], Option<Held>) {
        let b = hands[Hand::Right.index()].secondary;
        let mut reached = None;
        *self = match *self {
            BackHold::Up | BackHold::Tap(_) if b => match held {
                Some(held) => BackHold::Waiting(now, held),
                None => BackHold::Plain,
            },
            BackHold::Up => BackHold::Up,
            BackHold::Plain => {
                if b {
                    BackHold::Plain
                } else {
                    BackHold::Up
                }
            }
            BackHold::Waiting(..) if !b => BackHold::Tap(now + solidcraft_vr::tune!(BACK_TAP_SECONDS).clamp(0.02, 0.5)),
            BackHold::Waiting(since, held) => {
                if now - since >= solidcraft_vr::tune!(BACK_HOLD_SECONDS).max(0.05) {
                    reached = Some(held);
                    match held {
                        Held::Accept => BackHold::Accept,
                        Held::Delete => BackHold::Spent,
                    }
                } else {
                    BackHold::Waiting(since, held)
                }
            }
            BackHold::Tap(until) => {
                if now < until {
                    BackHold::Tap(until)
                } else {
                    BackHold::Up
                }
            }
            BackHold::Accept => {
                if b {
                    BackHold::Accept
                } else {
                    BackHold::Up
                }
            }
            BackHold::Spent => {
                if b {
                    BackHold::Spent
                } else {
                    BackHold::Up
                }
            }
        };
        let right = Hand::Right.index();
        match *self {
            BackHold::Up | BackHold::Plain => {}
            BackHold::Waiting(..) | BackHold::Spent => hands[right].secondary = false,
            BackHold::Tap(_) => hands[right].secondary = true,
            BackHold::Accept => {
                hands[right].secondary = false;
                hands[Hand::Left.index()].secondary = true;
            }
        }
        (hands, reached)
    }
}

/// The right A held this long in a sketch opens the microphone (seconds; `spoken_sizes`), for as
/// long as it is held; let go sooner it is A, read held for [`BACK_TAP_SECONDS`] from then.
pub(crate) const MIC_HOLD_SECONDS: f64 = 0.12;

/// The same with the ray on a value of the running tool ([`HANDLE_SPEAKS`]), where A is above all
/// what confirms the tool: longer, so an ordinary press of it there still confirms.
pub(crate) const VALUE_HOLD_SECONDS: f64 = 0.3;

/// Felt as the microphone opens for a tool's value: soft and long, unlike the tick of a confirm
/// (`confirm::DID`), which that hold did not make.
pub(crate) const LISTENS: Pulse = Pulse { amplitude: 0.25, seconds: 0.12 };

/// Whether the right A held with the ray on a handle of the running tool, or on a number of its
/// window, opens the microphone for that value (over a half: it does). Off, A confirms the tool as
/// it goes down there too.
pub(crate) const HANDLE_SPEAKS: f64 = 1.0;

/// Whether A held on a tool's value speaks ([`HANDLE_SPEAKS`]).
pub(crate) fn handle_speaks() -> bool {
    solidcraft_vr::tune!(HANDLE_SPEAKS) > 0.5
}

/// How long the right A is held until it opens the microphone (seconds): on a tool's value
/// (`value`), or in a sketch.
pub(crate) fn hold_seconds(value: bool) -> f64 {
    let hold = if value { solidcraft_vr::tune!(VALUE_HOLD_SECONDS) } else { solidcraft_vr::tune!(MIC_HOLD_SECONDS) };
    hold.max(0.03)
}

/// The right A in a sketch or on a tool's value, between frames ([`MicHold::apply`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum MicHold {
    /// A is up.
    #[default]
    Up,
    /// A went down where it opens no microphone: it is A until it is let go.
    Plain,
    /// A went down at this time: not yet a tap or a hold.
    Waiting(f64),
    /// A was let go before the hold: read held until this time.
    Tap(f64),
    /// A was held: the microphone is open until it is let go, and A presses nothing.
    Open,
    /// What A was held for is over ([`MicHold::spend`]): the microphone is closed, and A presses
    /// nothing until it is let go.
    Spent,
}

impl MicHold {
    /// Whether A going down now is a press of its own (it is up as the last frame read it).
    pub(crate) fn up(self) -> bool {
        matches!(self, MicHold::Up | MicHold::Tap(_))
    }

    /// What A is held for is over (the tool whose value it spoke to has ended, the headset was
    /// taken off): it opens no microphone and presses nothing any more until it is let go.
    pub(crate) fn spend(&mut self) {
        *self = MicHold::Spent;
    }

    /// `hands` with the right A read as a tap or a hold at `now` (seconds), where a hold of it
    /// opens the microphone (`on`, as A goes down: in a sketch in mode A, or with the ray on a
    /// tool's value, speech on): A reads let go while it is held, held for a moment once it is let
    /// go before it was held `hold` seconds ([`hold_seconds`]), and not at all from then until it
    /// is let go. Whether the microphone is held open, and whether it opened this frame.
    pub(crate) fn apply(&mut self, mut hands: [HandInput; 2], on: bool, hold: f64, now: f64) -> ([HandInput; 2], bool, bool) {
        let right = Hand::Right.index();
        let a = hands[right].primary;
        let mut opened = false;
        *self = match *self {
            MicHold::Up | MicHold::Tap(_) if a => {
                if on {
                    MicHold::Waiting(now)
                } else {
                    MicHold::Plain
                }
            }
            MicHold::Up => MicHold::Up,
            MicHold::Plain => {
                if a {
                    MicHold::Plain
                } else {
                    MicHold::Up
                }
            }
            MicHold::Waiting(_) if !a => MicHold::Tap(now + solidcraft_vr::tune!(BACK_TAP_SECONDS).clamp(0.02, 0.5)),
            MicHold::Waiting(since) => {
                if now - since >= hold {
                    opened = true;
                    MicHold::Open
                } else {
                    MicHold::Waiting(since)
                }
            }
            MicHold::Tap(until) => {
                if now < until {
                    MicHold::Tap(until)
                } else {
                    MicHold::Up
                }
            }
            MicHold::Open => {
                if a {
                    MicHold::Open
                } else {
                    MicHold::Up
                }
            }
            MicHold::Spent => {
                if a {
                    MicHold::Spent
                } else {
                    MicHold::Up
                }
            }
        };
        match *self {
            MicHold::Up | MicHold::Plain => {}
            MicHold::Waiting(_) | MicHold::Open | MicHold::Spent => hands[right].primary = false,
            MicHold::Tap(_) => hands[right].primary = true,
        }
        (hands, *self == MicHold::Open, opened)
    }
}

/// What the left trigger and X ask for in an open sketch in mode B, this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Keys {
    /// The left trigger is held: the point drawn or dragged snaps onto nothing of the sketch.
    pub free_of_geometry: bool,
    /// X went down while a shape is drawn: construction geometry, or normal again.
    pub construction: bool,
}

/// The triggers and X in an open sketch in mode B, between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SketchKeys {
    x_was: bool,
    /// X was held while something was drawn or dragged: no Dimension hold until it is let go.
    x_spent: bool,
    /// The right trigger was held while something was drawn or dragged: no press of the lower
    /// button's until it is let go.
    snap_spent: bool,
}

impl SketchKeys {
    /// `hands` (as the swap left them) with the sketch's keys read out, where they are `on` (mode
    /// B, a sketch open); `busy`: a shape is drawn or something of the sketch is dragged or
    /// changed; `drawing`: a shape is drawn.
    ///
    /// - The right trigger (the right hand's lower button after the swap) held while `busy` is the
    ///   unit snap: it reads as the left trigger, which is the snap everywhere, and as no press of
    ///   the lower button, then and until it is let go. (Not busy, it is the lower button still:
    ///   it keeps a dimension, applies a relation. What finishes no sketch is the frame's.)
    /// - The left trigger (the left hand's lower button after the swap) is [`Keys::free_of_geometry`]
    ///   and no button.
    /// - X (the left trigger after the swap) holds the Dimension tool as ever while nothing is
    ///   drawn or dragged; pressed while a shape is drawn it is [`Keys::construction`]; held while
    ///   `busy` it holds nothing until it is let go.
    pub(crate) fn apply(&mut self, mut hands: [HandInput; 2], on: bool, busy: bool, drawing: bool) -> ([HandInput; 2], Keys) {
        let (l, r) = (Hand::Left.index(), Hand::Right.index());
        let x = hands[l].trigger >= PRESS;
        let x_was = std::mem::replace(&mut self.x_was, x);
        if !on {
            self.x_spent = false;
            self.snap_spent = false;
            return (hands, Keys::default());
        }
        let snap = hands[r].primary;
        let free = hands[l].primary;
        self.snap_spent = snap && (busy || self.snap_spent);
        self.x_spent = x && (busy || self.x_spent);
        if self.snap_spent {
            hands[r].primary = false;
        }
        hands[l].primary = false;
        if busy {
            hands[l].trigger = if snap { 1.0 } else { 0.0 };
        } else if self.x_spent {
            hands[l].trigger = 0.0;
        }
        (hands, Keys { free_of_geometry: free, construction: x && !x_was && drawing })
    }
}

/// The swap's state between frames.
#[derive(Default)]
pub(crate) struct ControlMode {
    /// The mode the last frame was read in: a change starts every button let go.
    mode: Option<Mode>,
    /// Each hand's trigger read as a button (with `Button`'s gap), for mode B.
    down: [bool; 2],
    /// Each hand's trigger read as a button at mode A's light press ([`TRIGGER_PRESS_A`]).
    light: [bool; 2],
}

impl ControlMode {
    /// The controllers as the rest of the frame reads them in `mode`, from `real` (as the
    /// runtime reports them). In mode B each hand's trigger reads 1 while its lower face button
    /// is held and 0 otherwise, and its lower face button reads held while the trigger is pulled
    /// ([`PRESS`], [`RELEASE`]). In mode A each hand's trigger reads 1 from [`TRIGGER_PRESS_A`]
    /// down and 0 otherwise. And whether the mode changed since the last frame (what was held
    /// then is not held by the same input now).
    pub(crate) fn apply(&mut self, real: [HandInput; 2], mode: Mode) -> ([HandInput; 2], bool) {
        let changed = self.mode.is_some_and(|m| m != mode);
        self.mode = Some(mode);
        let mut hands = real;
        let light_press = solidcraft_vr::tune!(TRIGGER_PRESS_A) as f32;
        let light_on = light_press.is_finite() && light_press < PRESS;
        let light_press = light_press.max(0.005);
        for ((hand, down), light) in hands.iter_mut().zip(self.down.iter_mut()).zip(self.light.iter_mut()) {
            *down = if *down { hand.trigger > RELEASE } else { hand.trigger >= PRESS };
            *light = if *light { hand.trigger > light_press * 0.5 } else { hand.trigger >= light_press };
            if mode == Mode::B {
                hand.trigger = if hand.primary { 1.0 } else { 0.0 };
                hand.primary = *down;
            } else if light_on {
                hand.trigger = if *light { 1.0 } else { 0.0 };
            }
        }
        (hands, changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mode B swaps each hand's trigger with its lower face button, and mode A leaves both.
    #[test]
    fn mode_b_swaps_the_trigger_and_the_lower_face_button() {
        let pulled = HandInput { trigger: 1.0, ..HandInput::NONE };
        let pressed = HandInput { primary: true, ..HandInput::NONE };
        let mut mode = ControlMode::default();
        let (a, _) = mode.apply([pulled, pressed], Mode::A);
        assert_eq!(a, [pulled, pressed]);
        // Mode A's trigger is pressed by a touch of it, and let go under half of that.
        let at = |trigger: f32| HandInput { trigger, ..HandInput::NONE };
        let read = |mode: &mut ControlMode, trigger: f32| mode.apply([at(trigger), pressed], Mode::A).0[0].trigger;
        let mut light = ControlMode::default();
        let pulls = [0.0, 0.015, 0.02, 0.3, 0.012, 0.009, 0.015, 0.0].map(|t| read(&mut light, t));
        assert_eq!(pulls, [0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
        let (b, changed) = mode.apply([pulled, pressed], Mode::B);
        assert!(changed);
        assert_eq!((b[0].trigger, b[0].primary), (0.0, true), "the trigger pulled is the button");
        assert_eq!((b[1].trigger, b[1].primary), (1.0, false), "the button held is the trigger");
    }

    /// The right A in a sketch: a tap is A (read once it is let go), a hold opens the microphone
    /// and presses nothing; where it opens none, A is A at once.
    #[test]
    fn the_right_a_held_in_a_sketch_opens_the_microphone_and_a_tap_is_a() {
        let a = |down: bool| [HandInput::NONE, HandInput { primary: down, ..HandInput::NONE }];
        let r = Hand::Right.index();
        let mut hold = MicHold::default();
        // A tap: nothing while it is down, A once it is let go, for a moment.
        let (hands, open, _) = hold.apply(a(true), true, MIC_HOLD_SECONDS, 0.0);
        assert!(!hands[r].primary && !open);
        let (hands, open, _) = hold.apply(a(false), true, MIC_HOLD_SECONDS, 0.05);
        assert!(hands[r].primary && !open, "let go early: A");
        let (hands, _, _) = hold.apply(a(false), true, MIC_HOLD_SECONDS, 0.2);
        assert!(!hands[r].primary);
        // A hold: the microphone from the hold on, A never.
        let _ = hold.apply(a(true), true, MIC_HOLD_SECONDS, 1.0);
        let (hands, open, opened) = hold.apply(a(true), true, MIC_HOLD_SECONDS, 1.0 + MIC_HOLD_SECONDS);
        assert!(open && opened && !hands[r].primary);
        let (hands, open, opened) = hold.apply(a(true), true, MIC_HOLD_SECONDS, 2.0);
        assert!(open && !opened && !hands[r].primary);
        let (hands, open, _) = hold.apply(a(false), true, MIC_HOLD_SECONDS, 2.1);
        assert!(!open && !hands[r].primary, "let go: closed, and no A");
        // Where it opens none: A as it is.
        let (hands, open, _) = hold.apply(a(true), false, MIC_HOLD_SECONDS, 3.0);
        assert!(hands[r].primary && !open);
        let (hands, open, _) = hold.apply(a(true), true, MIC_HOLD_SECONDS, 4.0);
        assert!(hands[r].primary && !open, "held on from outside: still A");
    }

    /// On a tool's value A confirms unless it is held longer than an ordinary press; and once the
    /// tool has ended under it, A opens nothing and presses nothing until it is let go.
    #[test]
    fn a_press_on_a_tools_value_confirms_unless_it_is_held_long() {
        let a = |down: bool| [HandInput::NONE, HandInput { primary: down, ..HandInput::NONE }];
        let r = Hand::Right.index();
        assert!(hold_seconds(true) > 2.0 * hold_seconds(false));
        assert_ne!(LISTENS.bounded(), crate::confirm::DID.bounded());
        let mut hold = MicHold::default();
        let _ = hold.apply(a(true), true, hold_seconds(true), 0.0);
        let (_, open, _) = hold.apply(a(true), true, hold_seconds(true), 0.25);
        assert!(!open, "a quarter of a second is a press");
        let (hands, open, _) = hold.apply(a(false), true, hold_seconds(true), 0.26);
        assert!(hands[r].primary && !open, "let go: A");
        let mut hold = MicHold::default();
        for at in [0.0, 0.31] {
            let _ = hold.apply(a(true), true, hold_seconds(true), at);
        }
        assert_eq!(hold, MicHold::Open);
        hold.spend();
        let (hands, open, opened) = hold.apply(a(true), true, hold_seconds(true), 1.0);
        assert!(!hands[r].primary && !open && !opened && !hold.up(), "spent");
        let (hands, _, _) = hold.apply(a(false), true, hold_seconds(true), 1.1);
        assert!(!hands[r].primary && hold.up());
    }

    /// In a sketch in mode B the right trigger held while something is drawn is the unit snap and
    /// no button, the left trigger keeps the point off the sketch's elements, and X pressed while
    /// a shape is drawn asks for construction geometry; with nothing drawn X and the right trigger
    /// are what they were.
    #[test]
    fn in_a_sketch_mode_b_gives_the_triggers_and_x_their_own_work() {
        // After the swap: the right trigger is the right `primary`, the left trigger the left
        // `primary`, X the left `trigger`.
        let hands = |right_trigger: bool, left_trigger: bool, x: bool| {
            [
                HandInput { primary: left_trigger, trigger: if x { 1.0 } else { 0.0 }, ..HandInput::NONE },
                HandInput { primary: right_trigger, ..HandInput::NONE },
            ]
        };
        let mut keys = SketchKeys::default();
        // Off (mode A, or no sketch): as they are.
        let (out, asked) = keys.apply(hands(true, true, true), false, true, true);
        assert_eq!((out, asked), (hands(true, true, true), Keys::default()));
        let mut keys = SketchKeys::default();
        // Nothing drawn: the right trigger is the lower button, X the Dimension hold; the left
        // trigger is no button and frees the point.
        let (out, asked) = keys.apply(hands(true, true, true), true, false, false);
        assert!(out[1].primary && out[0].trigger == 1.0 && !out[0].primary);
        assert_eq!(asked, Keys { free_of_geometry: true, construction: false });
        keys.apply(hands(false, false, false), true, false, false);
        // A shape drawn: the right trigger is the snap (the left trigger's) and no button; X
        // asks for construction once, as it goes down, and holds nothing.
        let (out, asked) = keys.apply(hands(true, false, true), true, true, true);
        assert!(!out[1].primary && out[0].trigger == 1.0);
        assert!(asked.construction);
        let (out, asked) = keys.apply(hands(false, false, true), true, true, true);
        assert!(out[0].trigger == 0.0 && !asked.construction, "X held: no snap, asked once");
        // The shape made with both still held: neither is a press or a hold until let go.
        let (out, _) = keys.apply(hands(true, false, true), true, true, true);
        assert!(!out[1].primary);
        let (out, _) = keys.apply(hands(true, false, true), true, false, false);
        assert!(!out[1].primary && out[0].trigger == 0.0);
        keys.apply(hands(false, false, false), true, false, false);
        let (out, _) = keys.apply(hands(true, false, true), true, false, false);
        assert!(out[1].primary && out[0].trigger == 1.0, "let go and pressed again: as ever");
    }

    /// Where a hold of the right B accepts (a sketch, nothing selected), B let go early is B once
    /// it is let go, and held it is the left Y and never B; where a hold does nothing it is B as
    /// it goes down.
    #[test]
    fn b_held_in_a_sketch_is_the_left_y() {
        let b = [HandInput::NONE, HandInput { secondary: true, ..HandInput::NONE }];
        let up = [HandInput::NONE; 2];
        let read = |hold: &mut BackHold, hands, held, now| {
            let (out, reached): ([HandInput; 2], Option<Held>) = hold.apply(hands, held, now);
            (out[1].secondary, out[0].secondary, reached)
        };
        let accept = Some(Held::Accept);
        // A tap: nothing while it is down, B once it is up, then nothing.
        let mut hold = BackHold::default();
        assert_eq!(read(&mut hold, b, accept, 0.0), (false, false, None));
        assert_eq!(read(&mut hold, b, accept, 0.1), (false, false, None));
        assert_eq!(read(&mut hold, up, accept, 0.2), (true, false, None));
        assert_eq!(read(&mut hold, up, accept, 0.22), (true, false, None));
        assert_eq!(read(&mut hold, up, accept, 0.3), (false, false, None));
        // A hold: Y from 0.3 s until B is let go, B never; the sketch closing meanwhile changes
        // nothing.
        assert_eq!(read(&mut hold, b, accept, 1.0), (false, false, None));
        assert_eq!(read(&mut hold, b, accept, 1.29), (false, false, None));
        assert_eq!(read(&mut hold, b, accept, 1.31), (false, true, accept));
        assert_eq!(read(&mut hold, b, None, 1.6), (false, true, None));
        assert_eq!(read(&mut hold, up, None, 1.7), (false, false, None));
        // Where a hold does nothing: B as it is.
        assert_eq!(read(&mut hold, b, None, 2.0), (true, false, None));
        assert_eq!(read(&mut hold, b, None, 2.6), (true, false, None));
    }

    /// With something selected the right B let go early is B once it is let go (Back clears the
    /// selection), and held it asks for the delete once and is neither B nor Y, then or until it
    /// is let go, whatever is selected by then.
    #[test]
    fn b_held_with_a_selection_asks_for_the_delete_once() {
        let b = [HandInput::NONE, HandInput { secondary: true, ..HandInput::NONE }];
        let up = [HandInput::NONE; 2];
        let read = |hold: &mut BackHold, hands, held, now| {
            let (out, reached): ([HandInput; 2], Option<Held>) = hold.apply(hands, held, now);
            (out[1].secondary, out[0].secondary, reached)
        };
        let delete = Some(Held::Delete);
        let mut hold = BackHold::default();
        // A tap: B once it is up.
        assert_eq!(read(&mut hold, b, delete, 0.0), (false, false, None));
        assert_eq!(read(&mut hold, up, delete, 0.1), (true, false, None));
        assert_eq!(read(&mut hold, up, delete, 0.2), (false, false, None));
        // A hold: the delete asked for at 0.3 s, once; no B and no Y after, the selection gone
        // (a hold would accept now) or not.
        assert_eq!(read(&mut hold, b, delete, 1.0), (false, false, None));
        assert_eq!(read(&mut hold, b, delete, 1.29), (false, false, None));
        assert_eq!(read(&mut hold, b, delete, 1.31), (false, false, delete));
        assert_eq!(read(&mut hold, b, Some(Held::Accept), 1.5), (false, false, None));
        assert_eq!(read(&mut hold, b, None, 2.5), (false, false, None));
        assert_eq!(read(&mut hold, up, None, 2.6), (false, false, None));
        // Let go and pressed again where a hold does nothing: B as it goes down.
        assert_eq!(read(&mut hold, b, None, 3.0), (true, false, None));
    }
}
