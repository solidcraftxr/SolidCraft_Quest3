---
name: vr-change-binding
description: "Use when a controller button, trigger, grip or stick is to do something new or different in the headset, in any context (in a sketch, outside one, with a tool, on a menu). Covers where in Vr::step an input is taken, how precedence works, the two control modes, haptics and messages, and the Control layout table and strings that must change with it."
---

# Changing what a controller input does

## 1. Find who has the input now
- Section 1 of `crates/vr-ui/AGENTS.md` has a row per button and stick.
- `grep -n "STAGE:" crates/vr-ui/src/lib.rs` lists the stages of `Vr::step` in order. **Order
  is precedence:** an earlier stage takes an input by clearing it (`swapped[i].secondary = false`,
  a `Button` reset, a `…take(…)` call), and later stages never see it.
- The function has two phases. Near the top it rewrites the raw `HandInput` of each hand (the
  holds on the right B, the right A and the left Y, the left trigger's meanings in a sketch,
  the control mode's swap). After `let bindings = [&set.grab` it reads actions from
  `self.buttons` (`GRAB`, `SELECT`, …), per hand.
- The modules take buttons through their own `take…` functions (`SketchDraw::take`,
  `SketchEdit::take_right_grip`, `take_right_trigger`, `take_stroke`, `BrowserMenu::take`).

## 2. Decide the context
State the context in words first: which tool is in hand, whether a sketch is open, whether
something is selected, held or under way, what the pointer rests on. Most bugs here are a
binding that fires in a context it was not meant for. Ask the module a question
(`self.sketch_edit.on_value()`, `self.sketch_draw.selecting(app)`) instead of re-deriving its
state in `lib.rs`.

## 3. Mind the two control modes
`ControlMode::A` and `B` (`vr_settings::ControlMode`): in B each hand's trigger and lower face
button change places, and the sketch keys differ (`SketchKeys`). Several bindings are gated on
`control == settings::ControlMode::A`. Say which modes your change covers; if only A, gate it.

## 4. Tap, hold, double press
`crates/vr-ui/src/control_mode.rs` has the tap and hold logic (`BackHold`, `MicHold`); a hold's
length is a tunable constant. A press that may become a drag waits in `Press::Waiting`
(`sketch_edit.rs`) until the hand moves past `DRAG_START`. Do not let a timer take a press that
the user may still turn into a drag: that was a real bug.

## 5. Tell the user it happened
- Felt: `buzz(session, Hand::Right, Pulse::TICK)` (`Pulse::GRAB` is stronger; `confirm::DID`,
  `REFUSED`, `NOTHING`). Near the top of `step`, before `buzz` exists, use `session.pulse(…)`.
- Read: `self.pointer.say(hand, text)`; in a sketch it shows on the sketch where the laser is.
  New feedback goes on the work surface where the user looks, not at the controller.

## 6. Update the Control layout view (required)
`crates/vr-ui/src/control_layout.rs` is a hand-written table of what each input does in each
context; the user reads it in the headset. For every binding you change:
- add or change the `b.set(hand, Input, How, "vr.does_…")` line in the right context block
  (`b.within("vr.ctx_…")`); `How` is `Press`, `Hold` or `With("vr.layout_…")`;
- if the context is new, add a field to `State` and fill it where `lib.rs` builds
  `control_layout::State {` (after `app.services.vr_control_layout.now`);
- add the `vr.does_…` string (see the `vr-add-string` recipe), and remove strings no longer
  used;
- check both modes read right: the table swaps trigger and lower button for mode B on its own,
  but a binding that exists in one mode only needs its own condition.

## 7. Write it down
A Section 3 entry in `docs/vr-fork-changes.md` (what was asked, what it does, the files, that
it is untested on a headset until someone tries it). `docs/vr.md` has a button table that is
out of date; do not copy from it.

## 8. Report
Which input, in which contexts and modes; what it did there before and what took precedence;
the tests you know assert the old behaviour (they run only at milestones).
