---
name: vr-add-setting
description: "Use when a VR behaviour needs a number that can be changed on the worn headset without a rebuild: a size, a time, a threshold, or an on/off switch for an optional effect (also for measuring what something costs). Covers the constant, the tune! read, the row in the headset's settings menu, its string and the test that guards the menu."
---

# A tunable number or switch

Every size, time and threshold of the VR code is a constant read through live tuning, so it can
be changed on the worn headset: by the settings menu on the left menu button, or by a
`tune.json` pushed to the device. A new optional effect gets an on/off switch the same way, so
its cost can be measured by turning it off and on in one run.

## Steps
1. **The constant**, in the module that reads it, with a doc comment that says what it is, its
   unit, and what the ends of its range do:
   ```rust
   /// A second tap on the same curve this soon (seconds) after the first is a double press ...
   /// At 0 there is no double press.
   pub(crate) const DOUBLE_TAP_SECONDS: f64 = 0.5;
   ```
   A switch is `f64` too: `1.0` on, `0.0` off.
2. **Read it** where it is used, bounding what you read, since a tuned value can be anything:
   ```rust
   let within = solidcraft_vr::tune!(DOUBLE_TAP_SECONDS).clamp(0.0, 1.5);
   let on = solidcraft_vr::tune!(ANGLE_BOTH_WAYS) > 0.5;
   ```
   Its tuning name is the module path of this `tune!` call plus the constant's name
   (`solidcraft_vr_ui::sketch_edit::DOUBLE_TAP_SECONDS`; in `lib.rs` it is
   `solidcraft_vr_ui::NAME`; in `crates/vr` it starts `solidcraft_vr::`). Read a constant with
   `tune!` in one module only, else it has two names.
3. **The menu row**, in `entries` in `crates/vr-ui/src/context_menu.rs`, in the context the user
   is in when they want it (`Context::Picker`, `Windows`, `Laser`, `Sketches`, `Relations`):
   ```rust
   Entry { name: "solidcraft_vr_ui::sketch_edit::DOUBLE_TAP_SECONDS", label: "vr.context_double_tap", default: sketch_edit::DOUBLE_TAP_SECONDS, kind: number(0.0, 1.5, 0.05) },
   Entry { name: "solidcraft_vr_ui::sketch_draw::ANGLE_BOTH_WAYS", label: "vr.context_angle_both_ways", default: sketch_draw::ANGLE_BOTH_WAYS, kind: Kind::Toggle },
   ```
   `name` must be exactly the tuning name from step 2 (a wrong one makes a row that changes
   nothing, silently). The constant's value must lie inside the row's range.
4. **The row's string:** `label` is a text key; add it (see the `vr-add-string` recipe). Say the
   unit in the text: "(s)", "(m)", "(0 = off)".
5. **The guard:** the test `every_row_names_a_tuned_number_once_and_starts_in_its_range` in
   `context_menu.rs` checks rows against the registry. Run it when you add a row:
   `cargo test -p solidcraft-vr-ui every_row_names`.
6. **Write it down** in the feature's entry in `docs/vr-fork-changes.md`.

## Where settings go
The headset's own numbers go on this settings menu. The Preferences page (`ui/vr_settings.rs`,
`VrSettings`) is for what a user sets once and keeps: a field there is saved with the
preferences, needs `from_saved` and `sane` bounds and a `prefs.vr.…` string, and is more work;
use it only when asked.

## Measuring switches
Switches that exist only to measure a frame's cost live in `crates/vr-ui/src/switches.rs` and
are read once a frame by `Switches::read`; `vr.state` reports them. A switch for a feature the
user may want off lives with the feature, as above.

## Moving code
Moving a constant's `tune!` call to another module renames it: update the `Entry` name, and
tell the user, since a value they tuned on their headset under the old name no longer applies.
