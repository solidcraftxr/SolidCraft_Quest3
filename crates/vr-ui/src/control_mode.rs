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
//! The right B held in a sketch is the left Y ([`BackHold`]): B alone is Back, B held
//! [`BACK_HOLD_SECONDS`] accepts as Y does (it finishes the sketch), so the right hand can end a
//! sketch by itself. That B then acts when it is let go, not as it goes down, so that a hold
//! never goes back a step first.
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
use solidcraft_xr::input::{Hand, HandInput, PRESS, RELEASE};

/// On trial (2026-12-06): in mode A a trigger is pressed from this far down (0 to 1), a touch of
/// it, and let go under half of that; it then reads fully pulled or not at all, as mode B's
/// does. At or above [`PRESS`] the trial is off and the trigger reads as the controller gives
/// it.
const TRIGGER_PRESS_A: f64 = 0.02;

/// The right B held this long in a sketch (seconds) is the left Y; let go sooner it is B, read
/// held for [`BACK_TAP_SECONDS`] from then.
pub(crate) const BACK_HOLD_SECONDS: f64 = 0.3;
const BACK_TAP_SECONDS: f64 = 0.05;

/// The right B in a sketch, between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum BackHold {
    /// B is up.
    #[default]
    Up,
    /// B went down outside a sketch: it is B until it is let go.
    Plain,
    /// B went down in a sketch at this time: not yet a tap or a hold.
    Waiting(f64),
    /// B was let go before the hold: read held until this time.
    Tap(f64),
    /// B was held: it is the left Y until it is let go.
    Accept,
}

impl BackHold {
    /// `hands` with the right B read as a tap or a hold at `now` (seconds): in a sketch
    /// (`in_sketch`, as B goes down) B reads let go while it is held, held for a moment once it
    /// is let go early, and as the left Y from [`BACK_HOLD_SECONDS`] until it is let go. Whether
    /// the hold was reached this frame.
    pub(crate) fn apply(&mut self, mut hands: [HandInput; 2], in_sketch: bool, now: f64) -> ([HandInput; 2], bool) {
        let b = hands[Hand::Right.index()].secondary;
        let mut reached = false;
        *self = match *self {
            BackHold::Up | BackHold::Tap(_) if b => {
                if in_sketch {
                    BackHold::Waiting(now)
                } else {
                    BackHold::Plain
                }
            }
            BackHold::Up => BackHold::Up,
            BackHold::Plain => {
                if b {
                    BackHold::Plain
                } else {
                    BackHold::Up
                }
            }
            BackHold::Waiting(since) if !b => {
                let _ = since;
                BackHold::Tap(now + solidcraft_vr::tune!(BACK_TAP_SECONDS).clamp(0.02, 0.5))
            }
            BackHold::Waiting(since) => {
                if now - since >= solidcraft_vr::tune!(BACK_HOLD_SECONDS).max(0.05) {
                    reached = true;
                    BackHold::Accept
                } else {
                    BackHold::Waiting(since)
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
        };
        let right = Hand::Right.index();
        match *self {
            BackHold::Up | BackHold::Plain => {}
            BackHold::Waiting(_) => hands[right].secondary = false,
            BackHold::Tap(_) => hands[right].secondary = true,
            BackHold::Accept => {
                hands[right].secondary = false;
                hands[Hand::Left.index()].secondary = true;
            }
        }
        (hands, reached)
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

    /// In a sketch the right B let go early is B once it is let go, and held it is the left Y and
    /// never B; outside a sketch it is B as it goes down.
    #[test]
    fn b_held_in_a_sketch_is_the_left_y() {
        let b = [HandInput::NONE, HandInput { secondary: true, ..HandInput::NONE }];
        let up = [HandInput::NONE; 2];
        let read = |hold: &mut BackHold, hands, in_sketch, now| {
            let (out, reached): ([HandInput; 2], bool) = hold.apply(hands, in_sketch, now);
            (out[1].secondary, out[0].secondary, reached)
        };
        // A tap: nothing while it is down, B once it is up, then nothing.
        let mut hold = BackHold::default();
        assert_eq!(read(&mut hold, b, true, 0.0), (false, false, false));
        assert_eq!(read(&mut hold, b, true, 0.1), (false, false, false));
        assert_eq!(read(&mut hold, up, true, 0.2), (true, false, false));
        assert_eq!(read(&mut hold, up, true, 0.22), (true, false, false));
        assert_eq!(read(&mut hold, up, true, 0.3), (false, false, false));
        // A hold: Y from 0.3 s until B is let go, B never; the sketch closing meanwhile changes
        // nothing.
        assert_eq!(read(&mut hold, b, true, 1.0), (false, false, false));
        assert_eq!(read(&mut hold, b, true, 1.29), (false, false, false));
        assert_eq!(read(&mut hold, b, true, 1.31), (false, true, true));
        assert_eq!(read(&mut hold, b, false, 1.6), (false, true, false));
        assert_eq!(read(&mut hold, up, false, 1.7), (false, false, false));
        // Outside a sketch: B as it is.
        assert_eq!(read(&mut hold, b, false, 2.0), (true, false, false));
        assert_eq!(read(&mut hold, b, false, 2.6), (true, false, false));
    }
}
