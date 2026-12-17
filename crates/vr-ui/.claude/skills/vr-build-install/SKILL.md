---
name: vr-build-install
description: "Use after changing the VR code (crates/vr-ui, crates/vr, crates/xr, apps/solidcraft-headset, crates/ui-egui/src/vr_*.rs) to compile-check it, build the headset app and install it on the connected headset. Covers the day-to-day lane (no tests), how long each step takes, the machine's local settings file, and what to report."
---

# Check, build and install the headset app

Day to day the VR work runs a short lane: compile check, headset build, install. Tests, lints
and `cargo xtask ci` run at milestones or before a push, when asked.

## The scripts
They sit beside this file in `scripts/` (`${CLAUDE_SKILL_DIR}/scripts/`) and read the machine's
own paths from `.claude/vr-local.sh` at the repository root, which Git ignores. If that file is
missing, copy `scripts/vr-local.example.sh` there and fill it in; never put a machine path, a
device serial or a user name in a tracked file.

| Step | Command | Time |
|---|---|---|
| Compile check (VR crates and their tests) | `bash "${CLAUDE_SKILL_DIR}/scripts/check.sh"` | 5 to 45 s |
| Build the headset app, check the package, install | `bash "${CLAUDE_SKILL_DIR}/scripts/build-install.sh"` | about 1 min if only `crates/vr-ui` changed; 8 to 10 min if `crates/ui-egui`, `crates/vr` or a locale file changed |

| The map still names real things | `python "${CLAUDE_SKILL_DIR}/scripts/check-map.py"` | 1 s |

The first two print a short result and keep the full log (its path is printed). Run the build
in the background and wait for it; do not poll. Run the map check after a rename, a move or a
deletion: it lists the names and files in `crates/vr-ui/AGENTS.md` that are no longer in the code.

## Rules
- Edit no source file while a check or build of these crates runs.
- Never `cargo clean`, never delete a target folder, never stop a `cargo` or `rustc` you did not
  start (other work on the machine may be building).
- One target folder per working tree: do not point two trees at the same `CARGO_TARGET_DIR`.
- The check must end with exit 0 and no new warning. Known old warnings: a deprecated `EPSILON`
  in vendored egui, `egui::Id::new` in `vr_context_menu.rs`.
- The install replaces the app at once and starts it again only if it was running.
- With speech set up, the package must hold two speech libraries (the build script counts them
  and says so). Zero means `SOLIDCRAFT_HEADSET_SPEECH_LIBS` was not set: the app still runs, but
  it hears nothing.
- A targeted test is worth running only for logic that cannot be tried on a headset:
  `cargo test -p solidcraft-vr-ui <name>` (or `-p solidcraft-vr`, `-p solidcraft-ui-egui`).

## What to report
The check's exit code and any new warning; the build's time and exit code; whether it was
installed and whether the app was running; and plainly that no test was run, with the names of
tests your change is known to break.

## Other headset commands
`cargo xtask headset run` starts the app, `cargo xtask headset log` follows its log,
`cargo xtask headset control` opens the control channel. That last one prints a token: never
print, paste or commit it. The release package for the store is built only when asked.
