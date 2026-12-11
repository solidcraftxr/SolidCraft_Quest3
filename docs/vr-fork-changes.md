# SolidCraft VR fork: changes relative to upstream SolidCraft

Reference change log for the SolidCraft VR fork: what it changes relative to upstream
[tangency-labs/solidcraft](https://github.com/tangency-labs/solidcraft), and why. Written
2026-12-03 from the fork's commit `e35f64f253` (branch `vr/update-0.54`), read-only.

Three later commits are described only here and in the sections they touch. `1d830f738a`: the
everyday Android manifest targets API level 34 (with `xtask/src/headset.rs` adjusted to match),
the gaze pointer's messages at the hand are placed at the real controller, and the placements
round the controller are hand-set values (Section 5, item 8). `88acacda94`: upstream's GitHub
workflows are removed from this copy (Section 5, item 11). The commit after it adds this file.
The fork's own commits carry the project's contact address; their hashes here are the current
ones.

A further commit of 2026-12-05 ("VR: control mode B, favourite tools, the tool at the laser's
end, sizes said aloud") is described in Sections 3.15 to 3.18, in the notes it adds to Sections
3.5 and 3.13, and in Section 5, item 12. Of upstream's own files it touches only `Cargo.lock`.
The counts in Sections 1 and 2 are not redone for it.

The commit of 2026-12-07 ("VR: sketch tool list and laser figures, context menu, reference
pictures, laser drawn over everything") is described in Sections 3.19 to 3.25, in the notes it
adds to Sections 3.4 to 3.6, 3.9 to 3.11 and 3.15 to 3.18, in Section 4's row on the buttons, and
in Section 5, item 13. Of upstream's own files it touches `crates/ui-egui/src/lib.rs` and
`crates/ui-egui/src/ref_images.rs` (Section 2.5). The counts in Sections 1 and 2 are not redone
for it either.

The next commit (work of 2026-12-08 to 2026-12-12: the section plane in the hand, the relation
list, the sketch pick list, dimensions by voice, plugin commands, B's tap and hold, Trim held,
Select's box, drawing and look changes, the context menu's new contexts, the Control layout
view) is described in Sections 3.26 to 3.39, in the notes it adds to Sections 2.2, 2.5, 2.10,
3.4, 3.5, 3.7, 3.9, 3.11, 3.15, 3.16, 3.18 and 3.22, in Section 4, and in Section 5, item 14. Of
upstream's own files it touches two in `crates/engine` (Section 2.2) and seven in
`crates/ui-egui` (Section 2.5). The counts in Sections 1 and 2 are not redone for it.

Readers: developers who know SolidCraft but have not seen this fork. Section 2 is the checklist
for every upstream upgrade.

**Contents**

1. [Summary](#1-summary)
2. [Changes to upstream's own files](#2-changes-to-upstreams-own-files)
3. [Additions that exist only in the fork](#3-additions-that-exist-only-in-the-fork)
4. [Behaviour that deliberately differs from desktop SolidCraft](#4-behaviour-that-deliberately-differs-from-desktop-solidcraft)
5. [Where the fork is behind upstream's rules](#5-where-the-fork-is-behind-upstreams-rules)
6. [How to keep this document current](#6-how-to-keep-this-document-current)

---

## 1. Summary

### What the fork is

SolidCraft VR is a standalone Meta Quest version of SolidCraft. The whole SolidCraft app
(`SolveApp`, with its engine, commands, timeline, sketch solver and kernel) runs inside the
headset on a window nobody sees. The headset shows the design in the room. The user works it
with VR controls built for the purpose: pointers, a grab sphere, handles on the model, and menus
at the hands.

The same VR interface also runs in two other places:
- the desktop app's VR view, over PC VR (Quest Link, SteamVR);
- a PC build of the headset app (`solidcraft-headset-pc`).

The fork's owner has stated where the work is heading:
- Tools should work as handles on the model ("digital clay"), not as menus where you type values
  and press OK. Extrude by push and pull was the first.
- The headset's interface is made for VR. The hidden desktop window only runs SolidCraft's
  logic, and anything it draws that the headset never shows can go.
- Longer term, the desktop dialogs are to be replaced one tool at a time by VR controls that
  call engine commands directly.
- The app must keep running on a Quest 2, although it has only been tried on a Quest 3.
- The owner plans a private alpha on Meta's release channel. The tooling is in the repository
  (Section 3.13), but nothing has been published.

### What it is built on

| Name used here | Commit | What it is |
|---|---|---|
| **base** | `2e93c0a4f` (2026-11-22) | upstream `main` where PR #18712 branched off |
| **PR** | `vr/base` = `d3a3b060e` | base plus the 24 commits of upstream pull request #18712 ("VR viewer", by another contributor, not merged upstream) |
| **upstream** | `c8cf30aaf` = tag `v0.54.1` (2026-12-02) | upstream release 0.54.1, 13,192 commits after base; merged into the fork as `2f7392721` |
| **fork** | `e35f64f253` | the fork's tip: 13 commits of its own plus 4 merges, on top of the PR |

PR #18712 added a desktop VR viewer:
- an OpenXR session (`crates/xr`);
- view maths and grab (`crates/vr`);
- part picking, a ring menu and a belt (`apps/solidcraft/src/vr*.rs`);
- VR settings (`crates/ui-egui/src/vr_settings.rs`, `vr_pick.rs`, `vr_browser.rs`);
- `docs/vr.md`.

**That work is not this fork's.** It is described only where the fork changed it further.

The fork's own work is everything in `vr/base..e35f64f253` that is not upstream's:

| Commit | What |
|---|---|
| `1a5c5b3e8` | First snapshot of the fork's work (2026-11-26 to 12-01): the headset app, `crates/vr-ui`, the modelling interface, and the engine and UI hooks |
| `973ef86de`, `1f612bca5` | Merge with upstream 0.53.0, and the fixes for what upstream had moved |
| `c2f99b3d6`, `366b58d1c` | The hidden window paints only for screenshots; merged into the upgrade |
| `251e854e5`, `9da41f2c1`, `5cf7df014`, `b85d5d6fa`, `909808497`, `08d2bb639` | Fixes after the 0.53 upgrade (tests, lost device, second-view culling, lints, icon list), merged |
| `1af4456c5`, `badb18ae7`, `492304868` | Interface work: Browser menu, tool picker, sketch tool ring, top bar, standard views, button scheme, origin widget, Select and Trim, History list, store build |
| `1aa1b6359` | Laser dimensioning, release roll-back, whole-shape select, relation icon picking, origin snap while dragging, dimension scrub direction fix, live size labels, and an experimental simulated eye-tracking pointer |
| `2f7392721` | Merge with upstream 0.54.1 |
| `e35f64f253` | The headset's start-up calls `kernel::rigor::follow_designs()`, as the desktop app does since 0.54 |

### Upgrade history

| Upstream | Merge | Upstream commits | Text conflicts | Compile errors | Follow-up |
|---|---|---:|---|---|---|
| 0.53.0 (`2c1495dd3`) | `973ef86de` | 12,233 since base | 24 files, 47 hunks (merge message) | 25, as reported by the agent that ran the merge; fixed in `1f612bca5` | `c2f99b3d6`, the fixes merged in `08d2bb639` |
| 0.54.1 (`c8cf30aaf`) | `2f7392721` | 959 since 0.53.0 | 2 files: `crates/ui-kit/src/fields.rs`, `xtask/src/layers.rs` (merge message); 32 files changed on both sides | none, as reported | one behaviour fix: `follow_designs` (`e35f64f253`) |

The 0.54.1 merge message records that upstream did not touch any function the fork rewrites in
place, apart from the split of `editor_reserving` described in Section 2.6.

### How big the difference is

All numbers are measured; Section 6 gives the commands.

How the lines are counted:
- Line counts are raw `git diff --numstat`.
- Ignoring whitespace and line endings changes only two files, by 2 and 5 lines.
- "Tests" means files named `*_tests.rs`, plus the inline `#[cfg(test)] mod … { … }` blocks inside
  other Rust files.
- Everything else counts as production code, including manifests and the docs in mixed rows.

| Group (against upstream `c8cf30aaf`) | Files | Production +/− | Tests +/− |
|---|---:|---:|---:|
| Upstream files changed **only by the fork** | 34 | +882 / −75 | +497 / −49 |
| Upstream files changed by **both the PR and the fork** (combined diff) | 12 | +1,008 / −84 | +392 / −0 |
| … of which the fork's own commits changed (sum over its commits) | 12 | +621 / −37 | +71 / −0 |
| Upstream files changed **only by the PR** (not the fork's) | 17 | +194 / −18 | +84 / −1 |
| **New files added by the fork:** Rust code and build files | 79 | +46,736 | +19,296 |
| New files: UI strings (`assets/locales/pending`, 37 files, 304 English strings) and attribution (`attribution/pending`, 3 files) | 40 | +2,904 (1,222 strings, 1,682 attribution) | — |
| New files: 3D tool icons (`assets/Icons-3D/sculpted`, 891 `.glb` plus manifests and reports) | 904 | 16.2 MB | — |

The PR's own files changed further by the fork (against `vr/base`):

| Group | Files | Production +/− | Tests +/− |
|---|---:|---:|---:|
| PR files modified by the fork (Rust and manifests) | 19 | +2,852 / −529 | +1,323 / −185 |
| `docs/vr.md` (the PR's guide, mostly rewritten) | 1 | +1,793 / −70 | — |
| `assets/locales/pending/vr-pick.json` (ring menu strings removed) | 1 | +15 / −359 | — |
| PR files deleted by the fork (the desktop VR view moved into `crates/vr-ui`; ring menu; press timing) | 9 | −4,735 | −1,588 |
| PR files left unchanged | 12 | — | — |

The 79 new code files break down by crate:

| Crate | Files | Production | Tests |
|---|---:|---:|---:|
| `crates/vr-ui` | 33 | +27,078 | +10,118 |
| `crates/vr` | 15 | +8,294 | +4,769 |
| `crates/ui-egui/src/vr_*.rs` and `prefs/fields/xr.rs` | 17 | +8,225 | +3,852 |
| `apps/solidcraft-headset` | 10 | +1,879 | +474 |
| `xtask/src/headset.rs` | 1 | +846 | +47 |
| `crates/ui-kit/src/hand_scrub.rs` | 1 | +255 | — |
| `crates/xr` | 2 | +159 | +36 |

Part of `crates/vr-ui` is moved code, not new code. 3,478 of the 4,442 non-trivial lines (78 %)
of the PR's deleted desktop VR files reappear there word for word.

### What a maintainer most needs to know

1. **Some upstream functions are rewritten in place.** These collide on every merge where
   upstream touches them:
   - `crates/ui-egui/src/tools.rs`: `paint_preview_curve` and `preview` now route through new
     path callbacks (`preview_curve_paths`, `sampled_preview_paths`).
   - `crates/ui-egui/src/recovery_ui.rs`: `show` and `confirm_discard_all` answer through a new
     `choose`.
   - `crates/ui-egui/src/viewport.rs`: `origin_planes` is split in two, and there are eleven
     edits scattered elsewhere in the file.
   - `crates/ui-egui/src/gpu.rs`: the test helper `paint_egui_output_in` is cut out into
     `paint_output`.
   - `crates/ui-egui/src/prefs.rs`: part of `show` is cut out into `settings_edited`.
   - `crates/engine/src/recovery.rs`: `data_dir`, `cache_dir` and `default_dir`.
   - `crates/engine/src/cmd/sketch.rs`: `drag_frame`.
   - `crates/engine/src/cmd/sketch_selection.rs`: `kinds_fit`.
   - `crates/ui-kit/src/fields.rs`: `editor_with` (upstream 0.54 split it out of
     `editor_reserving`, which is now a wrapper) and `bounded_number_field`.
   - `crates/ui-egui/src/lib.rs`: `ui`.

   The busiest of these files upstream, counted as non-merge commits from base to 0.53.0 plus
   0.53.0 to 0.54.1:

   | File | Commits |
   |---|---|
   | `dialogs.rs` | 246 + 11 |
   | `lib.rs` | 202 + 17 |
   | `prefs.rs` | 158 + 3 |
   | `viewport.rs` | 153 + 6 |
2. **Two changes reach the plain desktop app:**
   - A selection of one sketch entity plus one body edge or vertex now offers and applies
     relations (Parallel, Coincident…) from the ribbon and the quick menu.
   - Delete Sketch Entities, started while part of the open sketch is selected, deletes the
     selection.

   Everything else is switched off on the desktop. It is gated by a flag (`chrome_hidden`,
   `viewport.stereo.*`, `viewport.headset_*`), by `cfg(target_os = "android")`, or by being code
   that runs only when a headset host calls it.
3. **Compile breaks without text conflicts.** About 12,000 lines of the fork's code live inside
   upstream's `ui-egui` crate (`crates/ui-egui/src/vr_*.rs`) and call its crate-private
   functions. Text merges of those files never conflict, but any upgrade can break them.
   - The 0.53.0 merge needed `1f612bca5` for exactly this: the signatures of `face_candidates`,
     `from_slope_height` and `Camera` had changed, and `glyph_letter` had been removed.
   - The 0.54.1 merge needed no such fix. It did need a start-up call that compiles either way:
     without `follow_designs`, every design is built in the certified, slower mode.
4. **The fork is behind upstream's quality rules** (Section 5). Since the 0.53 upgrade, work has
   been done in a "fast lane" (compile and headset build only). As a result:
   - several tests are known to fail, and two tests were deleted;
   - `docs/vr.md` no longer matches the button scheme;
   - 18 string files are English only;
   - 781 attribution rows name files that are not in the repository.

---

## 2. Changes to upstream's own files

This section covers every file that exists in upstream 0.54.1 and differs in the fork. It leaves
out the files that only PR #18712 changed; those are listed in Section 2.9. For files that both
the PR and the fork changed, only the fork's part is described.

The file lists are the same as at 0.53.0: 34 files changed only by the fork, 12 shared with the
PR, and 17 changed only by the PR. The 0.54.1 merge carried the fork's lines over unchanged,
except in `fields.rs`. The 2026-12-07 commit adds a 35th file changed only by the fork,
`crates/ui-egui/src/ref_images.rs` (Section 2.5); the counts in Section 1 leave it out. The
next commit (work of 2026-12-08 to 2026-12-12) changes three more upstream files that the fork
had not touched, `crates/engine/src/plugin/user_storage.rs` (Section 2.2),
`crates/ui-egui/src/plugin_menu.rs` and `crates/ui-egui/src/sketch_dims.rs` (Section 2.5), and
adds to six it had (`recovery.rs`, `lib.rs`, `browser.rs`, `dialogs.rs`, `sketch_tools.rs`,
`viewport.rs`); the counts leave these out too.

Each entry gives the following:
- **Lines**: the raw diff against upstream for that file. For a shared file, the fork's share is
  the sum of its own commits' diffs.
- **Upstream activity**: upstream non-merge commits that touched the file, written as "base to
  0.53.0 + 0.53.0 to 0.54.1". It shows how often the file moves.
- **Invasiveness**, one of:
  - visibility only;
  - hook: a flag, field, `cfg` or call that does nothing on the desktop;
  - addition: new functions in an upstream file;
  - rewrite: upstream's own function reshaped;
  - scattered: several unrelated edits in one file.
- **Callers**: the fork files that use the change. "docs/vr.md" names the section of the VR guide
  that describes the behaviour.

### 2.1 Workspace, build and the desktop app

**`Cargo.toml`** (shared with the PR). Fork's lines: +11. Upstream activity: 28 + 5.
- What:
  - The workspace dependency `solidcraft-vr-ui = { path = "crates/vr-ui" }`, next to the PR's
    `solidcraft-xr` and `solidcraft-vr`.
  - A new `[profile.headset-store]`: release, with no debug information and symbols stripped.
- Why:
  - The VR interface became its own crate, shared by the desktop app's VR view and the headset
    app ("shared rather than copied", docs/vr.md "Standalone headsets").
  - The profile keeps the store package small: "the line tables alone are most of the library"
    (comment, `492304868`).
- Invasiveness: additions inside the PR's block, plus one profile section.
- To stop colliding: leave it. Profiles must live in the workspace root.

**`Cargo.lock`** (shared). Fork's lines: +66. Upstream activity: 101 + 19.
- What: new packages `android_log-sys`, `android_logger`, `env_filter`, `solidcraft-headset` and
  `solidcraft-vr-ui`, with their dependency lists. The PR's packages are `libloading`, `openxr`,
  `openxr-sys`, `solidcraft-vr` and `solidcraft-xr`.
- Why: the headset app (its Android logger) and the `vr-ui` crate.
- To stop colliding: never resolve it by hand. Take upstream's file and let cargo regenerate it;
  both merges did this.

**`apps/solidcraft/Cargo.toml`** (shared). Fork's lines: +2. Upstream activity: 15 + 1.
- What: `solidcraft-vr-ui` added to the PR's Windows/Linux dependency block.
- Why: the desktop VR view now comes from that crate.
- Invasiveness: hook. Leave it.

**`apps/solidcraft/src/main.rs`** (shared). Fork's lines: +15 / −5. Upstream activity: 80 + 3.
- What:
  - `use solidcraft_vr_ui as vr;` replaces the PR's `mod vr;`, so the PR's `vr::…` calls keep
    working after the move.
  - `vr.take_keys(raw)` in the app's raw input hook, placed before the space mouse and before
    upstream's `raw_input_hook_with_pointers(...)` call. Keys typed while a field of the
    headset's window has focus go to that field, not to the window's shortcuts.
  - `services()` fills the two new `Services` fields (`vr_display`, `vr_controller_inputs`).
  - The in-process lost-device recovery, new in 0.53, is skipped whenever the window draws on
    the device the VR runtime made (`Vr::runtime_device`, `9da41f2c1`). Before, it was skipped
    only while a session was open.
- Why:
  - The move: the headset app runs the same VR view (docs/vr.md "Standalone headsets").
  - The keys: "the desktop's keyboard types into it and its keys do nothing else" (docs/vr.md
    "The tools").
  - The device (`9da41f2c1` message): a device the runtime made cannot be remade from the
    window's own setup, so the app closes and restarts.
- Invasiveness: scattered small hooks. Most of the file's 18 changed regions are the PR's, and
  the fork's lines sit inside or next to them.
- To stop colliding: gather the PR's and the fork's `Services` VR fields into one struct the fork
  owns.

**`xtask/src/main.rs`** (fork only). +15. Upstream activity: 20 + 1.
- What: `mod headset;`, the help text for `headset [build | install | run | log | control]`
  with `--store` and `inspect`, and the dispatch line.
- Why: `xtask/src/headset.rs` packs and signs the Quest package without Gradle (Section 3.13).
- Invasiveness: addition.
- To stop colliding: leave it. Alternatively, a cargo alias or binary owned by the fork would
  take it out of upstream's xtask.

**`xtask/src/layers.rs`** (shared). Fork's lines: +5. Upstream activity: 12 + 6.
- What: the crates `headset` and `vr-ui` are listed as `Exempt`. The PR lists `xr` and `vr` as
  layer 5.
- Why: otherwise the layering check rejects the new crates.
- Invasiveness: hook.
- Note: this file conflicted in the 0.54.1 merge. Both sides had added an intra-layer order and a
  doc sentence, and both were kept (`cadmpeg` before `io`, then the PR's `xr` before `vr`). The
  conflict came from the PR's lines, not the fork's.

### 2.2 `crates/engine`

**`sketch.drag` takes a `turn`.**

| File | Lines | Upstream activity | Change |
|---|---|---|---|
| `crates/engine/src/cmd/sketch.rs` | +48 / −8 | 42 + 6 | `struct Turn`; in `drag_frame`: a refusal on drawing sheets, parsing, the turn after the move, and `turned` in the reply; the command's parameter text |
| `crates/engine/src/cmd/sketch_drag.rs` | +107 / −1 | 0 + 0 | `Path::Turn` (and its arms in `length`, `points` and `apply`), `Turned`, `turn_entity`, `plan_turn` |
| `crates/engine/src/schema/sketch_session.rs` | +19 | 5 + 0 | `DragParams::turn` and its deserializer, `DragResult::turned` |
| `crates/engine/src/schema/sketch_session_tests.rs` | +4 / −1 (test) | 5 + 1 | the schema key list, and accepted and refused `turn` values |
| `crates/engine/src/cmd/sketch_drag_live_tests.rs` | +61 (test) | 0 + 1 | `a_drag_turns_what_it_moves_about_the_grab_as_far_as_the_constraints_let_it` |

- What: after the move, the dragged geometry turns counter-clockwise about the grabbed position,
  as far as the constraints allow. The geometry is a line or spline, or a selection dragged with
  `with`. Without `turn` the command behaves as before.
- Why: the headset turns a sketch curve or selection when the hand twists while dragging. Callers:
  `crates/vr-ui/src/sketch_edit.rs` and `crates/ui-egui/src/vr_sketch_edit.rs` (docs/vr.md
  "Editing and dimensioning a sketch by hand").
- Invasiveness: an addition in `sketch_drag.rs`. In `drag_frame` it is partly a rewrite: six
  edits, and the closure's return type becomes `(Dragged, Option<Turn>)`.
- To stop colliding: offer it upstream as one topic ("sketch.drag: optional `turn`"). It is
  engine-only, comes with its own tests, and works through the command API without VR.

**Relations between a sketch entity and a body's edge or vertex, taken from the selection
(#6348).**

| File | Lines | Upstream activity | Change |
|---|---|---|---|
| `crates/engine/src/cmd/sketch_selection.rs` | +84 / −2 | 5 + 0 | public `model_operand` and `model_projection`; private `model_kind`, `model_pair` and `kinds_fit_with`; a new arm in `params_with_axes`; `kinds_fit` calls `kinds_fit_with`; `params_for` uses it |
| `crates/engine/src/cmd/sketch_project.rs` | +21 | 11 + 0 | `pub(crate) fn projected`: what an edge or vertex projects to, without changing the sketch |
| `crates/engine/src/cmd/sketch_constraints_tests.rs` | +108 (test) | 15 + 3 | `a_selection_with_a_body_edge_or_vertex_takes_the_relations_it_fits` |

- Why: the headset applies relations between a sketch entity and a workpiece edge picked with
  the grab sphere (docs/vr.md "The workpiece's edges and corners"). In `vr_sketch_edit.rs`,
  `model_operand` builds the relation and `model_projection` draws the dotted preview of where
  the edge lands.
- **Desktop effect:** `CommandSpec::for_selection` feeds the desktop ribbon's start and the quick
  menu. With a sketch line and a body edge selected, the desktop now offers and applies Parallel,
  Coincident and so on directly. Before, it fell back to the pick tool.
- Invasiveness: additions, plus a small rewrite of `kinds_fit` and `params_for`.
- To stop colliding: offer it upstream (issue #6348).

**`crates/engine/src/recovery.rs`**: +64 / −3, of which +20 are 2 tests. Upstream activity:
11 + 0.
- What:
  - A new `use_app_dirs(data, cache)`: a `OnceLock` that a host sets once.
  - `data_dir`, `cache_dir` and `default_dir` prefer the named folders.
  - The environment lookups are factored into `env_dir`, `data_dir_from`, `cache_dir_from` and
    `named_recovery_dir`.
  - Tests: `named_app_dirs_come_before_the_environment`,
    `without_named_dirs_or_home_there_is_no_data_dir`.
- Why: Android has no HOME or XDG variables. The headset app names its files folder so that
  preferences, autosave, Home's pictures, the import cache and plugins work (doc comment).
- Invasiveness: the three folder functions are rewritten. Nothing changes on the desktop unless
  a host calls `use_app_dirs`.
- To stop colliding: offer it upstream ("engine: a host can name the data and cache folders").
- Since the next commit (+6, not in the count above): `named_data_dir()`, the data folder a host
  named, or `None`. Caller: `user_storage.rs` below.

**`crates/engine/src/plugin/user_storage.rs`** (since the next commit): +6 / −2. Upstream
activity: not counted.
- What: `settings_dir()` falls back to `recovery::named_data_dir()` (when it is absolute) where
  the environment names no folder. The platform branches are kept as they were.
- Why: Android gives an app no HOME, so a plugin's user storage had no folder in the headset. It
  now sits beside the headset's preferences (Section 3.30).
- Invasiveness: hook. Nothing changes on the desktop unless a host calls `use_app_dirs`.
- To stop colliding: offer it upstream with the `recovery.rs` change above.

### 2.3 `crates/control`

**`crates/control/src/auth.rs`**: +5 / −1. Upstream activity: 0 + 0.
- What: in `write_token_file_with`, the Unix permission modes are skipped on Android.
- Why: on a Quest, `adb shell` reads the token through the storage service, and setting the modes
  would lock that service out. Android already keeps the folder private to the app (comment).
- Invasiveness: hook, Android only.

### 2.4 `crates/ui-egui` and `crates/ui-kit`: building for Android without a clipboard

| File | Lines | Upstream activity | Change |
|---|---|---|---|
| `crates/ui-egui/Cargo.toml` | +6 / −3 | 19 + 0 | `arboard` moved to a `cfg(not(any(wasm32, android)))` block |
| `crates/ui-egui/src/agent_chat/mod.rs` | +11 / −2 | 42 + 3 | `paste_picture` always returns "no picture" on Android |
| `crates/ui-egui/src/agent_chat/paste.rs` | +13 | 0 + 0 | an Android `impl Clipboard for System` that gives no files and no picture |
| `crates/ui-egui/src/prefs.rs` (part) | +4 | — | `theme_action`: a theme paste finds no text on Android |
| `crates/ui-kit/Cargo.toml` | +4 / −1 | 6 + 0 | `arboard` moved to the same target block |
| `crates/ui-kit/src/text_menu.rs` | +3 / −2 | 3 + 0 | `clipboard_text` returns `None` on Android, as on the web |
| `crates/ui-egui/src/fonts.rs` | +4 | 6 + 0 | `cfg_attr(android, allow(...))` on `scan_dir_for_font` and `system_font_dirs` |

- Why: `arboard` has no Android backend, and the desktop font folders do not exist there. Without
  these changes a `-D warnings` build fails.
- Invasiveness: hooks, with no desktop effect.
- To stop colliding: offer one upstream topic, "ui-egui, ui-kit: build for Android". A new
  platform needs the maintainers' approval first.

### 2.5 `crates/ui-egui`: the app crate

**`crates/ui-egui/src/lib.rs`** (shared). Fork's lines: +103 / −4. Upstream activity: 202 + 17.
- What:
  1. Module lines for `vr_arc_contexts`, `vr_browser_menu`, `vr_grab`, `vr_handles`,
     `vr_inputs`, `vr_options`, `vr_point`, `vr_sketch_draw`, `vr_sketch_edit` and `vr_tools`,
     plus six `#[cfg(test)]` modules. They sit among the PR's `stereo`, `vr_browser`, `vr_pick`
     and `vr_settings`.
  2. Two `Services` fields, `vr_controller_inputs` and `vr_display`, next to the PR's four.
  3. A `SolveApp::chrome_hidden` field (false by default). When it is set, `ui()` returns early
     into a new 43-line `unseen_window_ui`, which lays out only:
     - the design view and previews;
     - the open dialog's logic;
     - the view's OK and Cancel.

     `seen` guards in `ui()` skip the desktop windows, resize zones, file picker and Home.
  4. In `start_with_variant_memory`: starting `sketch.delete` while curves, points or relations
     of the open sketch are selected deletes them, as the Delete key does.
- Why:
  1. The `vr_*` files glue the headset to SolidCraft's own tools. They call this crate's private
     functions, so they must live here.
  2. Filled by `crates/vr-ui`; read by Preferences › XR › VR › Display and by Controller inputs.
  3. Only the headset app sets this. docs/vr.md records that the frame's work dropped from
     12–15 ms to about 3.5–4 ms.
  4. The tool arc offers Delete for a sketch selection.
- **Desktop effect** of item 4: the ribbon's Delete Sketch Entities now does the same on the
  desktop.
- Invasiveness: scattered.
- To stop colliding:
  - Keep the VR `mod` lines together.
  - Gather the `Services` fields into one struct.
  - Move the body of `unseen_window_ui` into a `vr_*.rs` file.
  - Offer item 4 upstream.
- Since the 2026-12-07 commit (+8 lines, not in the count above): two more module lines,
  `vr_context_menu` and `vr_pictures`, and two more `Services` fields, `vr_context` (the context
  menu's rows and what the user changed in them, Section 3.22) and `vr_reference` (the reference
  view's request and the model's outline on each picture, Section 3.23). Both are filled by
  `crates/vr-ui` and do nothing on the desktop.
- Since the next commit (+12 lines, not in the count above):
  - two more module lines, `vr_control_layout` and `vr_section`;
  - two more `Services` fields, `vr_control_layout` (Section 3.38) and `vr_section`
    (Section 3.26);
  - in `start_with_variant_memory`, starting `inspect.section` while a VR session is open asks
    the session to take the plane in hand (`vr_section::ask`) and opens no dialog.
  - **Desktop effect:** `vr_connected` is set by any VR session, the desktop app's VR view
    included. While one is open, the desktop's Section Analysis dialog does not open; the plane
    goes into the right hand. With no session, nothing changes.

**`crates/ui-egui/src/browser.rs`** (shared). Fork's lines: +179. Upstream activity: 47 + 2.
- What: a new section at the end of the file:
  - `VrRow`, `vr_rows`;
  - `VrOrigin`, `vr_origin_rows`, `vr_click_origin`;
  - `vr_feature_bodies`, `vr_click_feature`;
  - `vr_placements`, `vr_click_placement`.

  All are built on the Browser's private `Entry`, `cache` and click handling.
- Why: the Browser menu at the left hand lists and clicks exactly what the tree does (caller
  `vr_browser_menu.rs`). The PR's own lines in this file are not the fork's.
- Invasiveness: addition.
- To stop colliding: move it into a child module (`#[path = "browser_vr.rs"] mod vr;`), as the
  file already does for `cache` and `model`.
- Since the next commit (+1 / −1): `section_plane_shown` becomes `pub(crate)`, so the Browser
  menu's Analysis rows show a plane's eye as the tree does (caller `vr_browser_menu.rs`, Section
  3.26). Visibility only.

**`crates/ui-egui/src/canvas.rs`**: +3 / −2. Upstream activity: 36 + 3.
- What: `from_slope_height` and `reference_height` become `pub(crate)`.
- Why: the headset's extrude arrow starts where the desktop's arrow starts (caller
  `vr_handles.rs`).
- Invasiveness: visibility only.

**`crates/ui-egui/src/dialogs.rs`**: +95. Upstream activity: 246 + 11, the busiest file here.
- What: new `DetachedDialog`, `detached`, `detached_rows`, `AskedOk`, `asked_ok` and
  `enter_runs_ok`, inserted after `corner_confirms`.
- Why: the headset's tools window draws the open dialog's own rows into another `egui` context.
  Confirm and Back report how an OK went (caller `vr_tools.rs`).
- Invasiveness: addition.
- To stop colliding: move it into a child module next to `dialogs_dense.rs`.
- Since the next commit (+4): in `edit_section_plane`, with a VR session open, the plane is taken
  in hand (`vr_section::ask(app, Some(id))`) instead of the dialog opening (Section 3.26; the same
  desktop effect as in `lib.rs` above). Hook.

**`crates/ui-egui/src/plugin_menu.rs`** (since the next commit): +4. Upstream activity: not
counted.
- What: `#[path = "plugin_menu_vr.rs"] pub(crate) mod vr;` at the end of the file.
- Why: the headset's tools window offers plugin commands and draws their entry dialogs with the
  dialog's own private functions, so the new file must be a child module (Section 3.30).
- Invasiveness: hook (one module line).

**`crates/ui-egui/src/gpu.rs`**: +102 / −48 (−49 within the test helper). Upstream activity:
19 + 0.
- What:
  - New `pub fn prepare_output` (`c2f99b3d6`): uploads changed textures and runs the paint
    callbacks' prepare, without painting.
  - New `pub fn paint_output`: cut out of the test helper `paint_egui_output_in`, which now calls
    it.
- Why: the headset's hidden window must upload the scenes the eyes draw, and it paints its
  picture only when a screenshot asks (caller `apps/solidcraft-headset/src/host.rs`).
- Invasiveness: an addition plus a rewrite of a test helper.
- To stop colliding: move both functions into the headset app. They use public `egui-wgpu` API
  and `solidcraft_window_gpu::Compositor`. Not verified to compile there.

**`crates/ui-egui/src/prefs.rs`** (shared). Fork's lines: +27 / −6, including the 4 clipboard
lines in Section 2.4. Upstream activity: 158 + 3.
- What:
  - `host_page(index)`: returns a Preferences page so another window can draw it.
  - `settings_edited(app, before)`: cut out of `prefs::show`. It writes the startup graphics and
    applies a new up axis.
- Why: the headset's Options window draws Preferences' own pages (caller `vr_options.rs`).
- Invasiveness: an addition, plus a small rewrite inside `show`.
- To stop colliding: move `host_page` into a child module there, copy `settings_edited`'s two
  checks into it, and leave `show` as upstream has it.

**`crates/ui-egui/src/prefs/fields/mod.rs`**: +4 / −1. Upstream activity: 3 + 0.
- What: registers a new `xr` field file.
- Why: upstream 0.53 split the field table into one file per page. The 0.53 merge moved the PR's
  two VR fields into a new `prefs/fields/xr.rs`, so the content is the PR's.
- Invasiveness: hook.

**`crates/ui-egui/src/recovery_ui.rs`**: +157 / −32, of which +20 is 1 test. Upstream activity:
12 + 0.
- What:
  - `flush(app)`: writes every dirty design's autosave now.
  - `show` is split into `Prompt`/`prompt`, `Offered`/`offered`, `discard_all_title` and
    `Choice`/`choose`. Both the desktop window and `confirm_discard_all` answer through `choose`.
  - Test: `a_flush_keeps_every_dirty_design_before_the_next_autosave`.
- Why:
  - `flush` runs when Android pauses the app, because Android kills paused apps without warning.
  - With the split, the headset's recovery card answers "so the two never differ" (doc comment).
- Invasiveness: a rewrite of `show` and `confirm_discard_all`. It conflicted in the 0.53 merge
  (merge message `973ef86de`).
- To stop colliding: leave upstream's `show` untouched, and put `offered` and `choose` in a child
  module.

**`crates/ui-egui/src/ref_images.rs`** (since the 2026-12-07 commit): +15 / −2. Upstream
activity: 5 + 2.
- What:
  - The type `Decoded` and the function `pixels` (a canvas's decoded picture, from the file's
    cache) become `pub(crate)`.
  - New `free_canvases(app)`: the reference pictures drawn that lie on no face of the model, each
    once, with its canvas id and its corners in the world.
- Why: the headset's reference view draws the design's pictures in an `egui` context of its own
  and lays the model's outline on them (caller `vr_pictures.rs`, Section 3.23).
- Invasiveness: visibility, plus an addition.
- To stop colliding: leave it, or move `free_canvases` into `vr_pictures.rs`, which would need
  the private `placed_canvases` and `face_body` made `pub(crate)` instead.

**`crates/ui-egui/src/selection_mode.rs`**: +11 / −2. Upstream activity: 2 + 0.
- What: `picks()` returns `PickMode::Faces` while `viewport.stereo.pointing`.
- Why: the headset's ray picks faces, edges and corners, and the headset's own filter narrows
  them.
- Invasiveness: hook.

**`crates/ui-egui/src/sketch_dims.rs`** (since the next commit): +15. Upstream activity: not
counted.
- What: a thread-local `AXIS_FREE` and `pub fn set_axis_free(on)`. While it is set,
  `snap_axis` returns the angle as it is, so a line is not pulled horizontal or vertical.
- Why: in mode A the left trigger held short of the grid's pull means "snap nothing", the axis
  snap included (caller `vr_sketch_draw.rs`, Section 3.34).
- Invasiveness: hook. Only the headset sets it, so it is off on the desktop.

**`crates/ui-egui/src/sketch_display.rs`**: +34. Upstream activity: 2 + 0.
- Tests:
  - `sketch_display_preview_tests.rs` (+62, `a_headsets_preview_is_whole_however_big_it_grows`);
  - `sketch_display_ui_tests.rs` (+58, `a_headsets_sketch_curves_are_whole_beyond_the_windows_view`).
- What: `WHOLE_TURN`, `WHOLE_VERTICES` and `curve_whole`, which sample a curve whole, for no
  particular view.
- Why: the headset's eyes look anywhere. Curves sampled for the window's view were cut off at its
  edge.
- Invasiveness: addition.

**`crates/ui-egui/src/sketch_tools.rs`**: +3 / −3. Upstream activity: 48 + 0.
- What: `glyph_constraints`, `constraint_entities` and `glyph_anchors` become `pub(crate)`.
- Why: the relation glyphs stand in the room at the desktop's anchors (caller
  `vr_sketch_edit.rs`).
- Invasiveness: visibility only.
- Since the next commit (+13 / −1): a thread-local `ALIGN_ANYWHERE` and `pub fn
  set_align_anywhere(on)`. While it is set, `align_targets` takes the sketch's visible points
  wherever they are, not only those inside the view's rectangle. Why: the headset's "view" is a
  small square round the ray (Section 3.34). Hook; only the headset sets it.

**`crates/ui-egui/src/toolbar.rs`**: +12. Upstream activity: 92 + 2.
- What: `save_named(app, name)` and `saving(app)`.
- Why: Save and Close work in the headset without the desktop (callers in `crates/vr-ui/src/lib.rs`).
- Invasiveness: addition.
- To stop colliding: move both into a `vr_*.rs` file. They call only `save_as_named` and
  `save_job::host_pending`, which upstream already makes `pub(crate)`.

**`crates/ui-egui/src/tools.rs`**: +78 / −10. Upstream activity: 34 + 0.
- What:
  - `paint_preview_curve` calls a new `preview_curve_paths`.
  - `preview`'s body moved into `sampled_preview_paths`, which hands each path (with its line
    mode and dash phase) to a callback.
  - `preview_paths` and `preview_paths_whole` are the two entry points.
  - The desktop draws the same picture as before.
- Why: the next shape is drawn whole in the room as the ray moves (caller `vr_point.rs`).
- Invasiveness: a **rewrite** of upstream's preview. In the 0.53 merge, upstream's new dash-phase
  argument had to be carried through it by hand.
- To stop colliding: offer upstream a behaviour-neutral refactor, or redo it at each upgrade.

**`crates/ui-egui/src/view_pick.rs`** (shared). Fork's lines: +9 / −6. Upstream activity: 9 + 0.
- What: changes to the PR's `nearest_body`:
  - adapted to 0.53's `face_candidates` and `sort_enabled_first` (`1f612bca5`);
  - now also returns the surface normal (`492304868`).
- Why: with the normal, the laser's cursor ring lies flat on the surface (caller `vr_pick.rs`).
- Invasiveness: a small rewrite of a PR function.

**`crates/ui-egui/src/viewport.rs`** (shared). Fork's lines: +145 / −16. Upstream activity:
153 + 6.

The PR's part is the `stereo` field and the `stereo.publish` call in `show_view`. The fork's
edits are these:

| # | Where | Change | Why |
|---|---|---|---|
| a | `ViewportState` | five fields: `headset_origin`, `headset_origin_open`, `headset_origin_half`, `headset_hide_projected`, `headset_face_behind` | own origin widget; sketch border hidden outside its sketch; the face behind a sketch curve, for face gestures (`492304868`) |
| b | `sketch_scene_keys` | hashes `stereo.on` | the sketch scene is rebuilt when a headset starts or stops showing it |
| c | `build_sketch_scene` | while `stereo.on`, curves are sampled whole; with `headset_hide_projected`, the projected and lost curves of a sketch that is not open are skipped | the eyes look anywhere; Section 4 |
| d | `point_drag_mapping`, `tool_hover`, `dragged_with` | become `pub(crate)` | a hand drags sketch points and curves as the mouse does; what a tool's ray lights |
| e | `origin_planes` | split into `origin_planes` (only the widget's open planes) and `origin_planes_shown`; centred, widget-sized squares | the picked planes match what the widget draws |
| f | new `origin_widget_sizes`, `shown_bodies_bounds` | origin sizes; extent of the shown bodies | `shown_bodies_bounds` centres the standard views; `origin_widget_sizes` has no caller (reason not recorded) |
| g | `pick_hits` | uses `stereo.cut` for the section when it is set | the ray passes through what the headset's own section cuts away |
| h | `highlight_geometry_key_with`, `highlight_key_with_projection_and_scene`, one test in `build_highlight_with_projection` | hash or test `stereo.touch` | the grab sphere's highlight redraws when what it touches changes |
| i | `build_highlight_with_projection` | origin planes and axes left out while `headset_origin`; a 40-line block lights what the grab sphere touches, in the theme's error red | docs/vr.md "The grab sphere as a pointer" |
| j | `show_view` | while `stereo.pointing`, the mouse hover is dropped; while `chrome_hidden`, no legends or placement note (`c2f99b3d6`) | the two pointers must not fight; nobody reads the hidden window |
| k | `build_highlight_with_projection`, the `Sel::SketchCurve` arm | with `chrome_hidden`, the open sketch falls back to `session.active_sketch` (`1aa1b6359`, +4 / −1) | the headset "opens its sketches by command, with no window view of its own to sketch in" (comment), so selected sketch curves show as selected |
| l | `build_highlight_with_projection` (four places), new `highlight_curve` | since the next commit (+23 / −5): highlighted sketch curves are sampled by `highlight_curve`, which while `stereo.on` takes the curve whole (`curve_whole`); the open sketch's selected curves take `stereo.sketch_selected` when a headset sets it | selected and lit curves are not cut where the window's view ends, and show in the headset's own selection colour (Section 3.36) |

- Invasiveness: **scattered**. Eleven edits over about a dozen functions in one of upstream's
  busiest files, including the rewrite of `origin_planes` (twelve with (l)).
- To stop colliding:
  - Move (i) and the plane logic of (e) into a child module.
  - Move (f) into a `vr_*.rs` file. The `pub(crate)` status of its helpers is only partly
    verified.
  - Keep the rest as hooks.

### 2.6 `crates/ui-kit`

**Hand-scrub hooks.**

| File | Lines | Upstream activity | Change |
|---|---|---|---|
| `crates/ui-kit/src/lib.rs` | +1 | 20 + 1 | `pub mod hand_scrub;` |
| `crates/ui-kit/src/fields.rs` | +21 / −2 | 25 + 2 | `count_field` calls `hand_scrub::mark_next`. In `editor_with`, after upstream's `show(ui, edit)` call, the response is passed to `hand_scrub::expression`, and a hand's change commits as Enter does. `bounded_number_field` takes a driven value as a change and reports the field. |
| `crates/ui-kit/src/layout.rs` | +2 | 12 + 0 | `expr_row_positive` and `hint_row_positive` call `hand_scrub::mark_next` |
| `crates/ui-kit/src/fields_tests.rs` | +132 (test) | 14 + 1 | helper `HandForm`; `a_hand_drives_number_fields_as_typing_and_enter_do`, `a_context_that_does_not_offer_its_fields_takes_no_drive` |

- Why: holding the trigger on any number field and moving the hand changes the value, in every
  dialog and Preferences page (callers `crates/vr-ui/src/panel.rs`, `number_scrub.rs`). Desktop
  contexts behave as before, and the second test checks this.
- History: upstream 0.54 split `editor_reserving` into `editor_with`, which takes a `show` closure
  for its new horizontally scrolling field. The 0.54.1 merge moved the hook after that call. The
  new `scrollable_text_field` passes `completion = false`, so it takes no drive (merge message).
- Invasiveness: hooks inside core widgets that every desktop number field uses. A wrong merge
  here affects the whole desktop.
- To stop colliding: re-place the hooks with care at each upgrade.

### 2.7 `crates/viewport-gpu`

**`crates/viewport-gpu/src/view.rs`** (shared). Fork's lines: +71 (test). Upstream activity:
44 + 1.
- What: the test `a_second_view_culls_the_placements_for_its_own_camera` (`5cf7df014`). The rest
  of the file's diff is the PR's second view, adapted in the 0.53 merge.
- Why: since 0.53, upstream culls instanced placements on the GPU using the window's depth. The
  test checks that a second view culls for its own camera.
- Invasiveness: addition (a test only).

### 2.8 Docs

**`docs/control-protocol.md`** (shared). Fork's lines: +59. Upstream activity: 103 + 4.
- What: a new `## VR` section covering `vr.state`, `vr.hands`, `vr.eye_picture` and scripted
  hands. The PR's part is one settings row.
- Why: documents `apps/solidcraft-headset/src/control.rs` and `crates/vr-ui/src/remote.rs`.
- To stop colliding: move the section into `docs/vr.md`.

### 2.9 Upstream files that differ only because of PR #18712

No fork commit touches these files; the merges re-applied the PR's lines. Raw lines against
upstream:

| File | +/− | PR's change |
|---|---|---|
| `.agents/skills/solidcraft-crash-safety/SKILL.md` | +2 / −1 | lists `crates/xr` interop as an `unsafe` exception |
| `CONTRIBUTING.md` | +3 / −2 | (PR's wording) |
| `crates/engine/src/cmd/motion.rs`, `motion_tests.rs` | +39 / −5, +74 | `explode.show` with `spread` |
| `crates/engine/src/schema/motion.rs`, `motion_tests.rs` | +29, +9 / −1 | its schema |
| `crates/look/icons/design/aliases.toml`, `requested_icons.txt` | +3, +1 | the `prefs_vr` icon |
| `crates/ui-egui/src/browser/features.rs` | +7 / −2 | (PR's) |
| `crates/ui-egui/src/scenario.rs` | +7 / −3 | scrolling the Preferences page list |
| `crates/ui-egui/src/semantic_content.rs` | +66 / −2 | the Browser drawn in a context of its own |
| `crates/ui-egui/src/settings_profiles_tests.rs` | +1 | (PR's) |
| `crates/ui-egui/src/update.rs` | +18 | `restart_for_vr` |
| `crates/ui-kit/src/panel.rs` | +2 | (PR's) |
| `docs/architecture.md`, `docs/book/src/reference/glossary.md`, `docs/design/preferences/README.md` | +1 / −1, +14, +2 / −2 | VR entries |

### 2.10 The PR's own files changed by the fork

These are not upstream's files, but any later push to PR #18712 will collide with them.

| Theme | Files (fork's +/− against `vr/base`) | What and why |
|---|---|---|
| The desktop VR view moved into its own crate | deleted: `apps/solidcraft/src/vr.rs`, `vr/{belt,controllers,menu,model_depth,panel,sign}.rs` | moved into `crates/vr-ui`, so the headset app and the desktop share one VR view; 78 % of the non-trivial lines reappear there |
| The ring menu removed | deleted: `apps/solidcraft/src/vr/menu.rs`, `crates/vr/src/menu.rs`, `crates/vr/src/press.rs`; `crates/vr/src/lib.rs` (+40 / −6); `vr-pick.json` (+15 / −359) | replaced by the belt, the Browser menu and the tool arc (docs/vr.md "No ring menu") |
| VR settings reworked | `vr_settings.rs` (+1,208 / −363), `vr_settings_tests.rs` (+651 / −150) | ring-menu settings removed. Added: tool arc layouts, blur and tuning; Confirm, Back and Accept bindings (Accept is stored under the old Undo key); belt place and lock; display; accent; controller fit and look; number scrub; handles; select filter; standard-view distance; origin style; tool-in-hand and laser-centre settings; the Experimental gaze pointer (`1aa1b6359`) |
| Picking follows the new selection | `vr_pick.rs` (+62 / −32), `vr_pick_tests.rs` (+70 / −9) | corners, edges and faces now belong to `vr_point`; `vr_pick` returns the hit normal |
| The viewport's VR state | `stereo.rs` (+19 / −1; the next commit +3 more) | `Stereo` gains `pointing`, `cut` and `touch`; since the next commit also `sketch_selected`, the headset's colour for a sketch's selection (Section 3.36) |
| The section plane (since the next commit) | `crates/vr/src/section.rs` (+144 / −58 in that commit) | `Plane::ahead` replaces `at_tip` (5 cm ahead of the tip); the outline is a dashed rounded rectangle that turns with the hand; its tests changed to match (Section 3.26) |
| Second view adapted to 0.53 | `view/second_view.rs` (+4 / −2) | `Batches::cull`'s new arguments |
| The `vr` maths crate | `marks.rs` (+207 / −29), `model.rs` (+532 / −2), `Cargo.toml` (+2) | thinner ray with a glass ball at its end; controller models read without unreadable KTX2 pictures; skinned meshes so that buttons and sticks move |
| The `xr` crate: Android and Meta extensions | `session.rs` (+693 / −44), `input.rs` (+376 / −33), `plan.rs` (+123), `session/controls.rs` (+100 / −25), `session/interop.rs` (+57 / −7), `installed.rs` (+13), `lib.rs` (+9 / −8), `Cargo.toml` (+7 / −2), `render_models.rs` (+2 / −1) | Android loader start-up; `XR_FB_render_model`, `XR_FB_passthrough`, `XR_EXT_performance_settings`, `XR_FB_display_refresh_rate`; Touch Plus sensors; render scale and the panel table (`native_eye`); recentring |
| The VR guide | `docs/vr.md` (+1,793 / −70) | the modelling interface, the standalone headset, remote driving; it lags behind (Section 5) |

Unchanged PR files:
- `crates/vr/src/{flick,grab,room}.rs` (`section.rs` was in this list until the next commit)
- `crates/xr/src/view.rs`
- `crates/ui-egui/src/{vr_browser,vr_browser_tests}.rs` and `prefs/vr.rs`
- `assets/locales/pending/vr-viewer.json`
- `attribution/pending/vr-pick-icons.md`
- `eye_off.svg`
- `docs/design/preferences/pages/xr.md`

`isolate.svg` differs from the PR's version only because upstream added its own.

---

## 3. Additions that exist only in the fork

A map of the new files by area. Most of the design decisions come from the files' module comments
and from `docs/vr.md`.

### Terms

- **Belt** (also called the **top bar**): the bar of groups (File, Edit, Room, Browser, Tools,
  Options…) in front of the user. It rests as a circle and opens when the ray hovers over it.
- **Tool arc** (the **A-menu**): a curved row of tool cards that opens in front of the right hand
  while A is held. Each card has columns of further tools.
- **Grab sphere**: a small see-through ball beside the right controller's grip. It is a pointer
  for corners, edges, faces, profiles and sketch items, picked by touch.
- **Cursor ring**: the flat ring at the end of a laser. It lies on the surface the laser hits.
- **Tool ring**: in an open sketch, the drawing tools and relations arranged around the right
  controller.
- **Browser menu** and **History list**: the design's Browser and history, shown at the left
  hand.
- **Hidden window**: the SolidCraft window that the headset app lays out offscreen to run the
  app's logic.

### 3.1 The headset app and its host

**Files:** `apps/solidcraft-headset/`: `Cargo.toml`, `android/AndroidManifest.xml`, and in
`src/`: `android.rs`, `host.rs`, `hidden.rs`, `storage.rs`, `control.rs`, `lib.rs`, `main.rs`,
`host_tests.rs`.

**What it does for the user:**
- SolidCraft runs on a Quest with no computer, or on a PC's VR as `solidcraft-headset-pc`.
- It opens on the sample design.
- Preferences, autosaves and designs live in the app's files folder, and unsaved work is offered
  again at the next start.

**Design decisions:**
- **The whole `SolveApp` runs on a hidden window** (`chrome_hidden`). Every tool, dialog and
  command is upstream's own.
- **The hidden window paints only for screenshots** (`c2f99b3d6`). The owner had objected to its
  cost.
- **One thread does all the GPU work.** Vulkan allows only one thread at a time on the queue that
  the OpenXR runtime shares.
- **Android's thread only answers lifecycle events**, so a slow frame never makes Android close
  the app.
- **Autosaves are flushed when the app is paused**, and the data folder is named by the host
  (`recovery::use_app_dirs`).
- **The kernel follows each design's own "Certify geometry"** (`e35f64f253`). Since 0.54 the
  kernel certifies every design until the app calls `kernel::rigor::follow_designs()` once at
  start. The desktop does this after `kernel::start()`, and the headset now does too. Without
  the call, every design's blends were built certified, which is several times slower. Certify
  is off for new designs.
- **The desktop's other new start-up call, `solidcraft_cli::install_kernel()`, is left out.** It
  picks a test kernel that shipped builds do not contain (commit message).

### 3.2 The OpenXR session additions

**Files:** the fork's changes to the PR's `crates/xr` (Section 2.10), plus the new files
`crates/xr/src/session/interop/fb_models.rs` and `passthrough.rs`.

**What it does for the user:**
- Meta's own controller models are shown.
- Passthrough shows the real room.
- CPU and GPU clocks are kept high.
- A display refresh rate can be chosen.
- The render resolution is measured against the headset's panel.

**Design decisions:**
- Every Meta extension is enabled only if the runtime offers it.
- The plain `oculus/touch_controller` profile is bound beside Touch Plus, for the Quest 2. This
  has not been tried on a Quest 2.
- `unsafe` is confined to the interop modules, with `SAFETY` notes.

### 3.3 Controllers, lasers, cursor ring, grab sphere, and releases

**Files:**
- Controllers: `crates/vr-ui/src/controllers.rs`, `crates/vr/src/controller_fit.rs`,
  `crates/vr-ui/src/inputs.rs`, `crates/ui-egui/src/vr_inputs.rs`.
- Grab sphere: `crates/vr/src/grab_sphere.rs`, `crates/vr-ui/src/grab_sphere.rs` (with
  `grab_sphere/draw.rs`), `sphere_veil.rs`, `crates/ui-egui/src/vr_grab.rs`.
- Lasers, cursor ring and release roll-back: `crates/vr-ui/src/lib.rs` (`cursor_ring`,
  `Rollback`), `crates/ui-egui/src/vr_point.rs`.

**What it does for the user:**
- Meta's controller models are drawn tinted by mode: green in a sketch, blue while a dialog is
  open.
- Each laser picks like the mouse. A cursor ring lies on the surface it hits.
- The grab sphere picks by touch, and its size decides what a press takes in a sketch.
- A Controller inputs view shows every sensor.
- **Release roll-back** (`1aa1b6359`): letting go of a trigger or grip moves the controller a
  little. So the aim and grip of a release are taken from just before the finger began to let go,
  and a point drawn, a drag ended or a pull's value lands where the hand was. Right A commits a
  held drawing, drag or pull at once.

**Design decisions:**
- What the grab sphere touches is decided on exact geometry, on a worker thread.
- The sphere's highlight colour differs from the ray's.
- Roll-back looks back at most a fixed time, using the analog trigger's value where the
  controller has one. It is a live switch (`ROLLBACK`).

### 3.4 Menus: Browser menu, History list, tool arc, tool picker, belt

**Files:**
- Browser menu and History list: `crates/vr/src/browser_menu.rs`,
  `crates/vr-ui/src/browser_menu.rs`, `crates/ui-egui/src/vr_browser_menu.rs`, and the section
  in `browser.rs`.
- Tool arc and tool picker: `crates/vr/src/tool_arc.rs`, `crates/vr/src/tool_picker.rs`,
  `crates/vr-ui/src/arc_blur.rs`, `arc_icons.rs`, `arc_workings.rs`,
  `crates/ui-egui/src/vr_arc_contexts.rs`.
- Belt: `crates/vr-ui/src/belt.rs`.
- Windows and signs: `confirm.rs`, `panel.rs`, `window_frame.rs`, `sign.rs`,
  `crates/vr/src/icon_models.rs`.

**What it does for the user:**
- **Browser menu** (left X): groups, items and item buttons at the left hand.
- **History list** (left stick click): the design's history at the left hand.
- **Tool arc** (hold right A): the tab's tools, or the tools that fit what the hand is on or has
  selected.
- **Arranging the arc**: a "+" opens the tool picker.
- **Belt**: Save, Close and so on (Undo and Redo until the next commit), plus a progress ring
  with Cancel for calculations that run longer than 2 seconds.

**Design decisions:**
- Nothing in these menus is a copy of desktop code. The rows, tools and dialogs are the desktop's
  own.
- Only actions that work with a controller alone are offered.
- The model behind the arc is blurred, as an optional setting.
- The 3D icons are read as hostile input.

**Since the 2026-12-07 commit:**
- A tab's arc ends in a presets item, and the MODEL and SURFACE tabs' own arcs are laid out by
  use (Section 3.24).
- The tool picker is a room window with a bar and dots, opens just in front of the arc, and a
  press a little off its controls no longer closes it (Section 3.24).
- The 3D icons of the tool arc, the tool picker, the tool in hand, the sketch tool ring and the
  Browser menu paint their accent parts in the tool's own colour from SolidCraft's icon set
  (`vr_tools::icon_accent`, `arc_icons::tint_of`): a sketch tool's green, a surface tool's
  orange, a relation's red and so on. Icons of the set's base colours keep the VR accent.
- The belt's File group gains Picture and, with a picture in the design, Reference view
  (Section 3.23).
- The windows' dots grow into their glyphs as a ray comes onto them, the belt's Cancel dot too
  (Section 3.25).
- The left menu button shows the context menu, except while the tool arc is held open or
  arranged with no tool picker open, where it stays the arc's (Section 3.22).

**Since the next commit:**
- The belt has no Edit group (Undo and Redo); the left stick undoes and redoes (Section 3.39).
- The Browser menu has an Analysis group with the section's planes (Section 3.26), and its lists
  are drawn for the sketch pick list too (Section 3.28).
- The tools window's MODEL tab offers the installed plugins' commands (Section 3.30).

### 3.5 Sketch: drawing, editing, dimensions, relations, Trim and Select

**Files:**
- Drawing: `crates/vr/src/sketch_draw.rs`, `crates/vr-ui/src/sketch_draw.rs`,
  `crates/ui-egui/src/vr_sketch_draw.rs`.
- Editing: `crates/vr-ui/src/sketch_edit.rs`, `crates/ui-egui/src/vr_sketch_edit.rs`.
- Size labels: `labels.rs` in both crates.
- Engine support: Section 2.2.

**What it does for the user:**
- **Drawing:**
  - A drag of the trigger on a face opens a sketch and draws the first shape.
  - Tools and relations sit on the tool ring.
  - Points snap to sketch and model geometry, and the left trigger snaps sizes.
  - The live sizes stand by the point being placed, outside the shape (`1aa1b6359`).
- **Editing:**
  - The grab sphere grabs points, curves, dimension values and relation glyphs. A twist turns
    what is dragged.
  - With the left trigger held, the Dimension tool picks. Since `1aa1b6359` the right laser also
    picks for it, whatever tool is in hand, and the ring shows Dimension for the hold.
- **Select and Trim:**
  - Select is the state with no tool, and Trim cuts curves by dragging across them.
  - Since `1aa1b6359`, the Select laser picks relation glyphs first, and B deletes a selection
    of relations only (until the next commit: Section 3.31).
  - A tap inside a closed shape selects the whole drawn shape. Holding there and pressing B
    deletes it in one undo step.
  - Selected points are drawn selected.
- **Origin snap** (`1aa1b6359`): a dragged sketch point snaps onto the sketch origin with no
  modifier, within 1.5° as seen from the head. Let go there, it is tied to the origin with
  Coincident. This is a live switch (`ORIGIN_SNAP`).
- **Dimension scrub through zero** (`1aa1b6359`): a value followed through zero keeps going in
  the hand's direction. Before, it was re-measured on the flipped geometry. Tests were added.
- **Finish:** finishing an untouched sketch cancels it (Section 4).
- **Since the 2026-12-05 commit:**
  - The right A puts down the next point of a shape under way, and ends a press the trigger
    still holds as letting go would.
  - A Trim drag leaves a dashed trail and shows the pieces it would remove before the trigger is
    let go. Its path is what SolidCraft's own Trim Along Path takes (`sketch.trim.path`), and the
    pieces are trimmed in one undo step.
  - A size given to the shape under way is kept and becomes its dimension (`set_size`), which
    sizes said aloud use (Section 3.18).
  - Control mode B, the favourite tools and the figure at the laser's end: Sections 3.15 to 3.17.
- **Since the 2026-12-07 commit:**
  - Select is no longer one of the tool ring's tools. A sketch still starts on Select, and the
    right B puts the tool down to it.
  - Trim is the last tool of the Line's kind, no longer a kind of its own. The ring has eight
    kinds and more tools in them (Section 3.19).
- **Since the next commit:**
  - B no longer deletes only a selection of relations: a tap clears any selection and a hold of
    0.3 s deletes it; the right A never finishes the sketch (Section 3.31).
  - The left grip with B holds Trim, and Trim with a trigger pulled deletes whole curves
    (Section 3.32).
  - Select's drag on nothing is a box or line selection (Section 3.33).
  - Crossings snap, line angles keep to steps, the left trigger short of 0.6 snaps nothing,
    points line up anywhere with pink guides, and a press in an open sketch no longer pulls into
    Extrude (Section 3.34). Drags line up and show their place (Section 3.35).
  - Points, selection, hover and open ends look different (Section 3.36). A list at the laser
    picks a relation (Section 3.27), and a size said can set a dimension (Section 3.29).

**Design decisions:**
- Every shape is its own tool's command, one undo step, using the desktop's inference and snaps.
- Picks use the sketch's exact solved geometry.
- The sphere's size, not a hard filter, decides what a press takes.

### 3.6 The origin corner widget

**Files:** `crates/vr-ui/src/origin_widget.rs`, plus the `viewport.rs` hooks (a), (e) and (f).

**What it does for the user:**
- At rest the widget shows three axes and a dot. Pointing at it opens the XY, XZ and YZ planes
  as the inside corner of a room.
- A plane can be selected, snapped to, or dragged to start a sketch.
- The widget is a fixed 50 mm in the room.
- Since `1aa1b6359`, the laser stops on the centre dot.
- Options › Original / Corner widget switches between this widget and the original origin.
- Since the 2026-12-07 commit, a selected plane goes on past its square. Where the right laser
  is on no window or belt, it stops on the plane when the plane is more than 1 mm nearer than
  what it stops on in the design (`PLANE_STOP_NEARER` in `crates/vr-ui/src/lib.rs`), the cursor
  ring lies on the plane there, and a press there is the widget's, as on its square
  (`origin_widget::on_plane`).

**Design decision:** the planes the view picks must match what the widget draws.

### 3.7 Handles on the model, push and pull, fillet by pull

**Files:** `crates/vr/src/handles.rs`, `crates/vr-ui/src/handles.rs`,
`crates/ui-egui/src/vr_handles.rs`, `crates/vr-ui/src/round.rs`, `crates/vr-ui/src/select.rs`.

**What it does for the user:**
- A tool's values stand on the model as arrows and outlines that the hand pulls.
- Pulling a profile or face out starts Extrude.
- Pulling an edge or corner starts Fillet, and X switches it to Chamfer.
- The other hand's stick sets the step, and its trigger snaps.
- Since `1aa1b6359`, A or X ends a pull where the hand is.
- Since the next commit, a press in an open sketch no longer pulls a profile into Extrude
  (`PULL_IN_SKETCH`, 0 by default); a pull starts only on a finished sketch with nothing open
  (Section 3.34). In mode A, a trigger held still on a finished sketch opens it instead
  (Section 3.28).

**Design decision:** the "digital clay" direction. Values go into the tool's own dialog.

### 3.8 Standard views

**Files:** `crates/vr/src/view_snap.rs`, `crates/vr-ui/src/lib.rs`, and `shown_bodies_bounds`.

**What it does for the user:** the right stick, with nothing selected, turns the model:
- a click gives Front;
- a push gives Left, Right, Top or Bottom;
- a 0.5 s hold gives Back.

The view's name shows under the model, and the distance is a setting. Since `1aa1b6359` the debug
drawing is off by default.

### 3.9 Settings, Options window and live tuning

**Files:** `crates/ui-egui/src/vr_options.rs`, `crates/vr-ui/src/options.rs`, the PR's
`vr_settings.rs`, `crates/ui-kit/src/hand_scrub.rs`, `crates/vr-ui/src/number_scrub.rs`,
`crates/vr/src/scrub.rs`, `tune.rs` in both crates.

**What it does for the user:**
- Preferences' own pages are shown in a VR window.
- A hand moves any number field.
- Live tuning: a developer pushes `tune.json` to the app's external files folder to change VR
  sizes and thresholds with no rebuild. The app lists what can be tuned in `tune-known.json`.

**Design decisions:**
- Pages are drawn by Preferences' own `HostPage::draw`.
- Constants stay constants; only their run-time uses read through `tune!`.

**Since the 2026-12-07 commit:**
- The Options window can show two more things in place of the Preferences pages: the context
  menu (Section 3.22) and the reference view (Section 3.23). After the context menu the window
  is as it was before: closed, or open where and as big as it stood.
- Live tuning can be done in the headset: the context menu sets tuned numbers and the app
  writes `tune.json` itself (`tune::set`, `tune::text`, `Poll::write`), so a value changed
  there is still set at the next start.
- The settings' layout is 14. Settings saved before it with the laser at the old default length
  of 3 m get the new 4 m; a length the user set is kept (`vr_settings.rs`, `marks::RAY_LENGTH`).
- A new setting, `arc_preset`, keeps the tool arc's preset (Section 3.24).

**Since the next commit:**
- The Options window no longer shows Preferences' XR page; it is the context menu's "VR
  settings" tab instead (the owner's decision, 2026-12-09; Section 3.37).
- The window has a Control layout page, opened under the page list (Section 3.38).

### 3.10 Performance work and renderer workarounds

**Files:** `crates/vr-ui/src/switches.rs`, `gpu_time.rs`, `model_depth.rs`, `arc_blur.rs`,
`display.rs` in both crates, `headset_device` in `crates/vr-ui/src/lib.rs`, and
`apps/solidcraft-headset/src/host.rs`.

**What was done:**
- The hidden window's chrome is not laid out, and the window paints only for screenshots.
- Model work runs off the frame thread where the app already had a path for it: Finish Sketch,
  the rollback bar, and feature OK.
- Live on/off switches (thirteen at the 2026-12-01 measurement) and GPU timestamp queries make
  each effect measurable.
- **Indirect draws are turned off on Qualcomm (Adreno) GPUs**, because there instanced copies
  came out missing or as scattered dots (doc comment on `headset_device`).
- Dynamic resolution.
- `follow_designs` (Section 3.1).

**The owner's measurements** (Quest 3, 120 Hz, 130 %, 2026-12-01) are in notes, not in the
repository:
- The grab sphere's exact edge search in an open sketch (`model_under`) was the worst cost by
  far. It now runs on the sphere's worker thread.
- Menu blur costs 1.2–1.8 ms of GPU time.
- The model-depth pass costs 0.59 ms, and the floor grid 0.33 ms.

The 2026-12-07 commit adds the live switch `LASER_OVER` and two more passes for the controllers
(Section 3.21). The 2026-12-08 change adds the same two passes for the grab sphere and the 3D
icons, and a laser that reads the model's depth. Their cost has not been measured.

### 3.11 Remote control

**Files:** `apps/solidcraft-headset/src/control.rs`, `crates/vr-ui/src/remote.rs`, and the
`docs/control-protocol.md` VR section.

**What it does:** a program can drive the headset over USB, with nobody wearing it, through every
desktop request plus `vr.state` and scripted hands.

**Design decisions:**
- The channel listens on the headset's loopback only.
- The token is in a folder that only the app and `adb shell` can read.
- The store build has no channel.

Since the 2026-12-07 commit, `vr.state` also reports `reference`: whether the reference view
shows, whether an outline is being worked out or the worker failed, and how many lines the
outline on each picture has (Section 3.23).

Since the next commit, `vr.state` reports the section as `held_by` and `moves` (no longer
`placed`, Section 3.26) and adds `relation_popup` (Section 3.27).

### 3.12 Other additions

- **Passthrough by gesture**: close the grip beside the headset and pull it away
  (`pull_off.rs` in both crates).
- **Head-jump correction**: the belt and model are placed again once tracking settles
  (`crates/vr/src/head_jump.rs`).
- **Recovery card and Save question in VR** (`vr_tools.rs`, the `recovery_ui.rs` split, the
  `toolbar.rs` additions).
- **3D tool icons**: `assets/Icons-3D/sculpted`, packed into the app. The desktop VR view shows
  the flat icons.

### 3.13 Build tooling, including the store build

**Files:** `xtask/src/headset.rs`, `apps/solidcraft-headset/android/AndroidManifest.xml`, the
`headset-store` profile.

**What it does:**
- `cargo xtask headset build | install | run | log | control` packs the app without Gradle,
  using:
  - `cargo ndk`;
  - the Khronos OpenXR loader 1.1.58, pinned by SHA-256;
  - `aapt2` and `zipalign`;
  - `apksigner` with the Android debug key.
- `--release` and `--profiling` choose the build profile.
- `--store` makes a separate package:
  - built with the `headset-store` profile and the `store` feature, so it has no control channel;
  - targets SDK 34;
  - has no network permission and is not profileable;
  - its name, label, version code and key come from the `HEADSET_STORE_*` variables (`PACKAGE`,
    `LABEL`, `VERSION_CODE`, `KEYSTORE`, `KEY_ALIAS`, `KEYSTORE_PASS`, `KEY_PASS`).
- `inspect` reports what a package is.

**Design decisions:**
- No configuration or key is in the repository.
- Passwords are passed by variable name, never by value.
- The tool never uploads.
- The default store label is "VR CAD (alpha)".
- Since `1d830f738a` the everyday manifest targets API 34 as the store package does (minimum 32).
  The manifest lists `quest2|questpro|quest3|quest3s`.
- Since the 2026-12-05 commit, `SOLIDCRAFT_HEADSET_SPEECH_LIBS` names a folder of the speech
  recogniser's arm64 libraries: set, the app is built with its `speech` feature and the
  libraries are packed beside it (Section 3.18). Not set, the package is built as before.

### 3.14 Experimental: simulated eye-tracking pointer

**Files:** `crates/vr-ui/src/gaze.rs` (new in `1aa1b6359`), its settings in `vr_settings.rs`
(`gaze_pointer`, `gaze_accuracy`, `gaze_error`), and `assets/locales/pending/vr-gaze-pointer.json`.

**What it does:** Preferences › XR › VR › Experimental › Simulated eye-tracking pointer is off by
default. When it is on:
- the head's own ray (the middle of the view) stands in for the right hand's aim, as an eye
  tracker's gaze would;
- the right hand's buttons act on what the gaze is on;
- a ring the size of the tracker's accuracy (1° by default, 0.25–3°), with a cross at its middle,
  shows where the gaze is;
- with "Simulate tracker error" on, the pick wanders slowly within that accuracy.

**Design decision:** the gaze replaces the right aim in one place (`Vr::frame`), so with the
option off nothing changes.

**Status:** built and installed; a first experiment. Reason: the owner wants to try what
pointing by eye would feel like on a headset with eye tracking of about 1 degree accuracy,
using the head's direction as a stand-in for the eyes, with the controller's buttons acting on
what is looked at.

### 3.15 Control mode B and the sketch keys

**Files:** `crates/vr-ui/src/control_mode.rs` (new), `ControlMode` in `vr_settings.rs`, drawing
by presses in `crates/vr-ui/src/sketch_draw.rs`, and the strings in
`assets/locales/pending/vr-control-mode.json` and `vr-sketch-keys.json`.

**What it does for the user:** Preferences › XR › VR › Buttons › Control mode. Mode A is the
controller as it is. In mode B:
- on each hand the trigger and the lower face button (A on the right, X on the left) change
  places;
- a shape is drawn by presses alone: one press starts it, each further press puts its next point
  down, and a line is one line (no polyline);
- in an open sketch the right trigger held snaps what is drawn, dragged or changed to the unit
  steps, the left trigger held keeps the point off the sketch's other elements, and X while a
  shape is drawn makes it construction geometry or normal again.

The right B held in a sketch accepts as Y does, so the right hand can finish a sketch by itself.
That B acts when it is let go, so a hold never goes back a step first.

**Reason:** letting go of a trigger moves the controller a little, and letting go of a face
button hardly does.

**Design decision:** the swap is made in one place, where the controllers are read
(`ControlMode::apply`), so no other code knows of it.

**Tried and removed:** the finger's slide along the right trigger read as a scroll wheel that
picks the sketch tool (2026-12-04). The sensor could not be read reliably enough in the hand.
Settings layout 13 is left over from that trial.

**Since the 2026-12-07 commit:**
- The right B held finishes the sketch after 0.3 s (was 0.4 s). The time is live-tunable
  (`BACK_HOLD_SECONDS`) and is a row of the context menu's laser tools (Section 3.22).
- **On trial (2026-12-06), mode A's light trigger.** In mode A each trigger now reads pressed
  from 2 % of its travel (a touch of it) and let go under half of that, and reads fully pulled
  or not at all, as mode B's does (`TRIGGER_PRESS_A` in `control_mode.rs`, live-tunable; set at
  or above the usual press point, the trial is off and the trigger reads as the controller
  gives it). It applies to both hands and everything the trigger does in mode A. The code marks
  it as a trial; the repository holds no verdict on it.

**Since the next commit:** B held 0.3 s still finishes a sketch with nothing selected, but with
something selected it deletes the selection, and a tap clears it (Section 3.31). In mode A the
right trigger held still on a finished sketch opens it, in place of the right A's 0.15 s hold
(Section 3.28).

### 3.16 Favourite tools by a thumb slide

**Files:** `crates/vr-ui/src/quick_tools.rs` (new), `quick_tools` and `quick_tool_list` in
`vr_settings.rs`, and `assets/locales/pending/vr-quick-tools.json`.

**What it does for the user:** Preferences › XR › VR › Buttons › Favourite tools by a thumb
slide, off by default. In a sketch:
- the right thumb sliding from the thumb rest onto A puts the next favourite tool in hand, and
  from A onto the thumb rest the one before;
- for a moment after a slide the tool ring shows the favourites in their order;
- a double click of the right stick sets them: the stick picks a tool, a click keeps it, and a
  double click (or the fourth tool kept) ends it. Two to four tools are kept.

**Reason:** the eyes stay on the drawing while the tool changes.

**Since the 2026-12-07 commit:**
- The favourites out of the box are Line, the rectangle by two corners, the circle from its
  centre and the arc through three points. Select is no longer one of them (it is no longer on
  the tool ring, Section 3.19).
- After a slide, the right laser's dashes are the favourites', the one in hand in gold, until
  another tool is put in hand (`QuickTools::dashes`, Section 3.20).
- The favourite's name lies on the laser instead of the sign at the controller (Section 3.20).

**Since the next commit** the favourites are put away whatever this setting says
(`FAVOURITE_TOOLS` 0); the context menu's Laser row brings them back (Section 3.39).

### 3.17 The tool at the laser's end

**Files:** `crates/vr-ui/src/laser_tip.rs` (new).

**What it does for the user:** in a sketch, a small figure of the tool in hand lies at the end
of the right laser:
- flat on the surface the laser is on, in the laser's colour, see-through, with the laser as its
  stem;
- Select is a small solid arrow head along the laser;
- where the point is snapped, the laser's end shows a small white dot (onto a line) or a small
  white square (onto a point). A dragged point shows the same marks; the mark the drag drew in
  the accent is gone.

**Reason:** the tool ring at the controller is seldom looked at while drawing.

**Since the 2026-12-07 commit** the figure is upright as the user sees it and leans with the
controller's roll, fades while a shape is drawn, and has figures for every tool on the ring; the
laser is cut into dashes near its end and carries the tool's name; Select's arrow head has a size
setting. Section 3.20 describes them.

### 3.18 Sizes said aloud

**Files:**
- `crates/vr/src/spoken.rs` (new): the words read as sizes.
- `crates/vr-ui/src/spoken_sizes.rs` (new): the sizes put into the shape's size boxes.
- `apps/solidcraft-headset/src/speech.rs` (new): the microphone and the recogniser, on a thread
  of their own.
- `set_size` in `crates/ui-egui/src/vr_sketch_draw.rs`, the microphone on the belt in
  `crates/vr-ui/src/sign.rs`, `speech` in `vr_settings.rs`, and
  `assets/locales/pending/vr-spoken-sizes.json`.

**What it does for the user:** Preferences › XR › VR › Buttons › Say sizes aloud, on by default.
It does something only in a package built with the recogniser.
- Sizes said while the press that starts a shape is held, or with the right thumb on the thumb
  rest, go into the size boxes of the shape under way ("33 by 20 millimetres", "radius 5"), as
  if typed there. Put down, they are the shape's dimensions.
- A size named in the words goes into the box of that name. An unnamed size goes into the first
  free box it fits. Sizes said with no shape under way wait a short time for the next one.
- While the microphone is open, the belt's resting circle turns into a microphone that shows the
  level and the words heard.

**How it is built:**
- The recogniser is sherpa-onnx (the crate `sherpa-onnx`, 2.0.3) with a whole-clip transducer
  model, and the microphone is read with `cpal`. Both are optional dependencies behind the app's
  `speech` feature, on Android only.
- `cargo xtask headset build` turns the feature on when `SOLIDCRAFT_HEADSET_SPEECH_LIBS` is set
  (Section 3.13). The recogniser's crate links the libraries in that folder and downloads none.
- The model is not in the package. The app reads `encoder.onnx`, `decoder.onnx`, `joiner.onnx`
  and `tokens.txt` from the folder `speech` of its external files folder, put there with
  `adb push`. With no model there, nothing listens.
- The everyday manifest asks for `RECORD_AUDIO`.

**Design decisions:**
- Speech is recognised on the headset. What the microphone hears is kept nowhere and sent
  nowhere.
- The microphone is open only during the two holds above.
- The words are read as sizes by rules (`spoken.rs`), with no language model. A recogniser's
  words are never trusted: what is not understood is passed over.
- A frame never waits for the microphone or the recogniser.

**Not in the repository:** the recogniser's libraries, its model, and the owner's trials of
recognisers and of understanding whole spoken commands.

**Since the 2026-12-07 commit**, in control mode A the drawing trigger opens the microphone only
when it is pulled all the way (past 98 % of its travel, `SPOKEN_TRIGGER_FULL`, live-tunable)
while it draws (a drawing or trim held, or a shape under way), and the full pull counts until
the trigger is let go: eased off a little, it still counts, so the microphone does not close in
the middle of a word. Reason (module comment):
in mode A a touch of the trigger draws (Section 3.15), so the full pull is free to mean "now I
speak". In mode B the press that starts a shape opens it, as before. The thumb rest is
unchanged.

**Since the next commit**, the thumb rest no longer opens the microphone out of the box
(`SPOKEN_THUMB_REST` 0, was 1). In a sketch in mode A, the right A held 0.12 s opens it for as
long as it is held, and a size said with a dimension or curve aimed at or selected sets a
dimension (Section 3.29). The full pull while drawing still opens it. So the microphone is
still open only while something is held, but out of the box the right A's hold takes the thumb
rest's place.

### 3.19 The sketch tool list

**Files:** `FAMILIES` and `EXTRA` in `crates/ui-egui/src/vr_sketch_draw.rs`, `choose` in
`crates/vr-ui/src/sketch_draw.rs`, and `FIRST` in `crates/vr-ui/src/quick_tools.rs`.

**What it does for the user:** the tool ring holds eight kinds of shape. The right stick's left
and right go through the kinds, and its up and down through the ways of drawing the kind in
hand, the usual one first:

| Kind | Ways of drawing it |
|---|---|
| Line | Line, construction line, midpoint line, Trim |
| Rectangle | two corners, centre, three points, an edge's middle, rounded |
| Circle | centre, two points, three points |
| Arc | three points, centre, tangent |
| Slot | centre to centre, overall, centre point, arc through three points, arc from its centre |
| Polygon | inscribed, circumscribed, by an edge |
| Spline | through points, by control points, by control points of degree 5 |
| Ellipse and conic | ellipse, conic |

- The tools new to the ring (the midpoint line, the tangent arc, three slots, three splines, the
  ellipse and the conic; `EXTRA`) draw by presses of the trigger, one point a press, as the
  others do. A spline takes points until the right B ends it. The tangent arc starts on the end
  of a curve.
- Not on the ring:
  - Select. A sketch still starts on it, and the right B puts the tool in hand down to it.
  - The circles tangent to two or three curves, which pick curves and no points.
  - The point and the text, which a single click places.
- Trim is the last of the Line's ways, no longer a kind of its own. Outside a sketch (on the
  Origin widget's plane) it is passed over: up and down go on to the next way, left and right
  to the kind's first.

**Tested:** `the_extra_tools_of_the_ring_draw_by_presses` (`sketch_draw.rs`) draws each new tool
by taps, and a tangent arc from a line's end.

### 3.20 The laser's end: figures, dashes and the tool's name

**Files:** `crates/vr-ui/src/laser_tip.rs`, `ray_piece` in `crates/vr/src/marks.rs`, `Look::Name`
in `crates/vr-ui/src/sign.rs`, and where `crates/vr-ui/src/lib.rs` draws them. This extends
Section 3.17.

**What it does for the user**, in a sketch, at the right laser:
- **A figure for every tool on the ring**, modelled on SolidCraft's own 2D tool icons
  (`crates/look/icons/design/svg`). New figures: the rounded rectangle, the three new slots, the
  three splines, the ellipse and the conic. Pale dots stand where the tool's points go. What
  only guides the shape (the circle a polygon stands in or round, a spline's control polygon, an
  arc slot's lines to its centre) is dotted, in the brown of construction geometry. The Line,
  and a tool with no figure of its own, shows the laser alone.
- **Upright as the user sees it.** The figure's up is up as the user sees it on the surface,
  turned as far as the controller is rolled (`LASER_TIP_ROLL`: 1 as far as the roll, 0 not at
  all). Before, its up was the way the laser crossed the surface.
- **Away while a shape is drawn.** The figure fades out as a shape is begun and back once it is
  made or ended (0.15 s each way, `fade`), so nothing lies over what is drawn. Select's arrow
  head does not fade, and now has a size of its own (`LASER_TIP_CONE_SCALE`).
- **Dashes.** A little back from its end, the laser is cut into dashes, one for each way of
  drawing the kind in hand, the one in hand in a colour of its own (`dash_plan`). After a slide
  to a favourite (Section 3.16) there is one for each favourite, the one in hand in gold. A kind
  with one way has none. The more the laser is seen end on, the longer they are drawn, up to
  three times (`LASER_DASH_FORESHORTEN`), so they look as long from anywhere.
- **The tool's name on the laser.** When the stick or a favourite slide puts a tool in hand, its
  name lies on the right laser behind the dashes for 1.5 s: white words outlined dark, tipped up
  toward the user (20°), the laser cut away under it. It lies where six dashes would end,
  whatever the kind, so it stays in one place as the stick goes through the kinds. It replaces
  the sign at the controller for these picks.

Each of these is a live-tuned number and a row of the context menu's laser tools (Section 3.22):
the dashes' length, gap, distance from the tip, thickness and keeping their size end on; the
size of the figure and dashes; how far the figure turns with the controller; the name on or
off, its size, tilt and distance from the dashes; and the size of Select's arrow head.

**Tested:** four tests in `laser_tip.rs` (the fade, the upright figure and its lean, a dash for
each tool of the kind, the name behind the dashes).

### 3.21 The lasers drawn over everything, and the controllers seen through the model

**Files:** the draw in `crates/vr-ui/src/lib.rs` (`vs_mark_over`, the `marks_over` pipeline,
`fs_mark_over_model`), `crates/vr-ui/src/controllers.rs` (`draw_hidden`, `stamp`,
`CONTROLLER_HIDDEN_OPACITY`), `crates/vr-ui/src/grab_sphere/draw.rs` and
`crates/vr-ui/src/arc_icons.rs` (`draw_hidden`, `stamp`), `LASER_HIDDEN_LIGHTER` in
`crates/vr-ui/src/laser_tip.rs`, `LASER_OVER` in `crates/vr-ui/src/switches.rs`, and `RAY_LENGTH`
in `crates/vr/src/marks.rs`.

**What it does for the user:**
- **The lasers over everything.** The straight lasers, the right one's dashes and what is at
  their ends (the cursor ring, the sketch tool's figure, the snap's mark) are drawn last, over
  everything, as a mouse's pointer is: over the model, the windows, the belt, and the sketch's
  numbers and relation glyphs. It is the live switch `LASER_OVER`, on by default. Off, they are
  drawn in the room's depth, hidden by what is nearer, as before.
- **But not over the controllers.** Just before the lasers, the controllers' shapes are stamped
  into the depth at the nearest depth there is, with no colour (`Controllers::stamp`). The
  lasers are drawn just behind that depth, so a controller stays in front of them.
- **Controllers seen through the model.** Where the model hides a controller, it is drawn faint
  over the model (`CONTROLLER_HIDDEN_OPACITY`, 0.35; at 0 it is not drawn there, as before).
  Only its faces turned toward the head are drawn, so it is one layer. Reason (doc comment): it
  is still found, but reads as hidden.
- **The grab sphere and the tools' 3D icons go with the controllers** (2026-12-08). Their shapes
  are stamped with the controllers', so the lasers are not drawn across them, and where the
  model hides them they are drawn faint over it, at the controllers' opacity there. The laser
  is hidden across the whole ball, not seen through its glass.
- **The lasers are lighter inside the model** (2026-12-08). Where the model is in front of a
  laser or its dashes by more than 4 mm, they are drawn toward white by `LASER_HIDDEN_LIGHTER`
  (0.25; at 0 they are one colour and the model's depth is not read). Each fragment compares
  its own distance with the model's depth picture, so only the model lightens them, not a
  window or the belt. What lies at the lasers' ends is not lightened.
- The signs at the controller that say what the hand did now stand a little over the laser
  (`SAID_LIFT`), not on it.
- The lasers reach 4 m (was 3 m). Settings saved at the old default are moved on (Section 3.9).

**Status:** the lasers over everything, the controllers' stamp and the faint controllers were
built on 2026-12-07, the sphere's and the icons' passes and the lighter laser on 2026-12-08.
Their frame time has not been measured, and the 2026-12-08 parts have not been seen on a
headset.

### 3.22 The context menu

**Files:**
- `crates/vr-ui/src/context_menu.rs` (new): what the menu is about, its rows, and the left
  hand's controls while it shows.
- `crates/ui-egui/src/vr_context_menu.rs` (new): the list and how it is drawn.
- The Options window: `crates/vr-ui/src/options.rs`, `Pages` in `crates/ui-egui/src/vr_options.rs`.
- Writing the tuning file: `Poll::write` in `crates/vr-ui/src/tune.rs`, `set` and `text` in
  `crates/vr/src/tune.rs`.
- `assets/locales/pending/vr-context-menu.json`.

**What it does for the user:**
- The left menu button shows a short list of settings for what the user is in or points at, and
  the button again puts it away. It shows in the Options window's place, at its own size (about
  0.36 by 0.44 m), to the left of straight ahead (`CONTEXT_LEFT`), beside what it is about.
  Afterwards the Options window is as it was.
- There are three contexts: the tool picker (while it is open), the windows (the right ray on a
  window or its controls), and the laser tools (in a sketch, or with the Origin widget's plane
  ready for one). With none of these, the one shown last. Another context can be picked in the
  menu.
- While it shows, the left stick is the menu's: up and down step through the rows, across
  changes the row it is on. The ray changes any row as on a Preferences page: a slider, a value
  dragged, a switch, a colour.
- The rows:
  - Tool picker: background opacity, item size, height over the tool row, distance in front of
    the tools, the miss margin round its bar, and billboard while moved (Section 3.24).
  - Windows: billboard while moved, and the dots' growing time (Section 3.25).
  - Laser tools: the rows of Section 3.20, the lasers drawn over everything and the controllers'
    opacity inside the model (Section 3.21), and how long B is held to finish a sketch (Section
    3.15).
- The button stays the tool arc's while the arc is held open (it pins the arc) and while the arc
  is arranged with no tool picker open (it keeps the layout). The hand that arranges the arc can
  reach the menu too.

**How values are kept:** every row is a live-tuned number (Section 3.9). A change is set at once
(`tune::set`; a row back at its default is unset), and the app writes `tune.json` a second after
the last change and when the menu goes away: the whole file beside it, then renamed. So a value
changed in the headset is still set at the next start, and can be read from the file. These are
tuned numbers, not preferences: they are not in the preferences file.

**Design decision:** the menu is only the list and how it is drawn. The VR session fills the rows
for a context and takes the changed values where they belong, so anything can be given a context
menu by naming its numbers in `context_menu::entries`.

**Tested:** `the_left_menu_button_shows_the_context_menu_and_puts_it_away`
(`crates/vr-ui/src/lib.rs`), and one test each in `context_menu.rs` and `vr_context_menu.rs`.

**Since the next commit:** five contexts, not three; "VR settings" and "Control layout" tabs; a
choice row; the left stick is the menu's only while a ray is on its window; and the B row reads
"Hold B to delete the selection or finish the sketch". Section 3.37 describes them.

### 3.23 Reference pictures

**Files:**
- `crates/vr/src/picture.rs` (new): where a picture goes, and the model's outline on it.
- `crates/vr-ui/src/pictures.rs` (new): the outline worked out beside the frames.
- `crates/ui-egui/src/vr_pictures.rs` (new): placing the picture, and the reference view.
- The belt's File items in `crates/vr-ui/src/belt.rs` (`Act::Picture`, `Act::PictureFile`,
  `Act::Reference`, `picture_files`, `open_pictures_from`), and `belt_place_picture` in
  `crates/vr-ui/src/lib.rs`.
- `ref_images.rs` (Section 2.5); the pictures folder in the headset app's `storage.rs`,
  `android.rs` and `host.rs`; `assets/locales/pending/vr-pictures.json`.

**What it does for the user:**
- **File › Picture** lists the `.png`, `.jpg` and `.jpeg` files in the headset's pictures folder
  in place of File's items. On a Quest that is the folder `pictures` of the app's external files
  folder, filled with `adb push`; on a computer, `pictures` in the app's data folder.
- **A pick places the picture in the design** as SolidCraft's own Canvas (`canvas.insert`, one
  undo step). It is kept in the design, listed in the Browser, and drawn by the design view as
  on the desktop.
- **Where it goes** (`picture::place`): on the origin plane the user looks at the model most
  squarely against (Front, Top or Right, or their far sides, mirrored to read from where the user
  is), behind the model as seen from the head, its middle behind the model's middle. It is 1.5
  times as wide as the model's larger extent in that plane (200 mm in an empty design), and
  stands behind the model by 5 % of the model's diagonal (at least 1 mm). Placing it opens the
  reference view on it.
- **The reference view** (File › Reference view, offered when the design has a picture; shown
  in the Options window): the picture, as large as fits, with the model's outline laid flat on
  it in the accent. The outline is where the shown bodies' surfaces turn from facing the
  picture to facing away, seen straight along the picture's normal with no perspective, laid on
  the picture's own plane. Picture and outline are then one flat drawing and line up from
  wherever the head is, "which a model standing in front of its picture never does" (module
  comment). Next picture steps through the design's pictures. Scale takes two points picked on
  the picture and their true length, and scales the picture to it (`canvas.calibrate`, one undo
  step). Pictures that lie on a face of the model are not shown in the view.

**Design decisions:**
- A picture is upstream's Canvas, not something of the headset's own.
- The outline is taken from the bodies' display meshes: it is a drawing to compare by eye, and
  decides nothing about the model.
- It is worked out on a worker thread, one question at a time, and asked again only when the
  design, its revision, the world shown or a picture's place changed. Nothing is asked while
  the view is closed. A picture's outline is drawn with at most 40,000 lines. A panic in the
  kernel loses only that body's outline.

**Tested:** `belt_picture_lists_the_pictures_and_a_pick_places_one_behind_the_model`
(`crates/vr-ui/src/lib.rs`), three tests in `pictures.rs` and seven in `picture.rs`.

### 3.24 Tool arc presets and the tool picker's window

**Files:** `crates/ui-egui/src/vr_tools.rs` (`add_presets`, `choose_preset`, `save_preset`,
`delete_preset`, `MODEL_ARC`, `SURFACE_ARC`, `ALL_ARC`, `icon_accent`), `arc_preset` in
`vr_settings.rs`, `MAX_ROW` in `crates/vr/src/tool_arc.rs`, `crates/vr/src/tool_picker.rs`,
`picker_step` and `picker_home` in `crates/vr-ui/src/lib.rs`, the tint in
`crates/vr-ui/src/arc_icons.rs`, and `assets/locales/pending/vr-arc-presets.json`.

**What it does for the user:**
- **Presets.** A tab's tool arc ends in a presets item, a card of its own kind: a bubble with its
  name under its tab's icon, lit for the preset the arc shows.
  - Below it are the presets that come with the app: All (the tools of every tab in one arc),
    then one for each tab the ribbon shows.
  - Above it are up to five presets saved in the headset ("Preset 1" and so on), then Save,
    which keeps the arc shown now as the next free one, then the tabs that had no room below.
  - Letting go on a preset starts no command. The preset becomes the arc that opens from then on
    (`VrSettings::arc_preset`), whatever tab the tools window shows. Choosing a tab in the tools
    window's palette clears it, and the arc follows that tab again.
  - A saved preset whose card is taken out while the arc is arranged (B on it) is dropped. Reset
    tool arc layouts resets the All preset's arrangement and keeps the saved presets.
  - To make room for the item, the row holds twelve tools and the presets item (`MAX_ROW` is 13).
- **The All preset's arc**: seven items for the solid and surface tools by family (sketching,
  features, holes and joints, edges and faces, moving and repeating, surfaces, Form and meshes),
  then an item for each other tab while the row has room. Arranging a preset's arc offers every
  tab's tools, grouped by tab in the tool picker.
- **The MODEL and SURFACE tabs' arcs are laid out by use.** MODEL's row is what a part is mostly
  built with, in the order it is built: sketch, the features from it, the shapes with no sketch,
  the edges, the shell, bodies together, moved and repeated, and a plane to go on from. Under
  each tool is what is used with it or in its place, the commoner nearer the row; above it the
  rarer kin. A tool the tab offers that the layout does not name goes at the end of a column
  with room, so nothing is out of reach. The other tabs keep their arcs in the ribbon's order.
- **The tool picker is a room window.** It opens just in front of the arc (4 cm nearer than its
  nearest card, but no nearer the eyes than 25 cm), its bottom edge a little under the row's
  middle, facing the eyes. Before, it opened at eye level, 0.55 m from the head toward the arc.
  It has a window's bar and dots but no corners (Section 3.25): the bar carries it on the ray,
  Close closes it as B does, and More's "Move in front of me" puts it back in front of the arc.
  A press that misses those controls by up to 3.5 cm, or lands on the window's margin under its
  grid, closes nothing (`PICKER_BUFFER`). Its background is more opaque (`PICKER_FILL`, 0.9, was
  0.72).
- **Icons in their tools' colours**: Section 3.4.

**Tested:** `the_model_and_surface_arcs_are_laid_out_by_use_and_hold_every_tool` and
`a_preset_taken_in_the_arc_is_the_arc_that_opens_from_then_on` (`vr_tools_tests.rs`),
`letting_go_on_a_preset_chooses_it_and_starts_nothing` (`crates/vr-ui/src/lib.rs`), and two
tests in `tool_picker.rs` (where the window opens, and the margin round its controls).

### 3.25 Room windows: the bar, the dots and the tilt

**Files:** `crates/vr-ui/src/window_frame.rs`, `Look::WindowDot` in `crates/vr-ui/src/sign.rs`.

**What it does for the user**, for the Browser window, the Options window and the tool picker:
- **A carried window tilts with the hand.** Carried by its bar, a window still turns to the head
  about the vertical and keeps its long side level. It now also tilts back and forward as far as
  the ray's pitch has changed since it was taken (at most 1.4 radians from upright each way), so
  pointing higher or lower, or tipping the wrist, tilts it. Before, it kept the tilt it was
  taken with. A live-tuned number, `BILLBOARD` (off by default), makes a carried window face the
  eyes straight on instead.
- **The dots grow into their glyphs** (the three dots of More, the X of Close) as a ray comes
  onto them, quickly and eased (0.09 s, `DOT_GROW`), and shrink back after. Before, they changed
  at once. The belt's Cancel dot looks the same.
- **A window of a fixed size** (`Frame::fix`: the tool picker, and the Options window while it
  shows the context menu) has the bar and the dots, but no corners and no Reset size.

**Tested:** `a_dot_grows_under_the_ray_and_shrinks_back` and
`a_fixed_window_has_its_bar_and_dots_and_no_corners` (`window_frame.rs`).

### 3.26 The section plane in the hand (Section Analysis in VR)

**Files:**
- `crates/ui-egui/src/vr_section.rs` (new): `Wanted` (`New`, `Move(id)`), `Shared`, `ask`, `take`,
  `shown`, `place`.
- The hooks: `start_with_variant_memory` in `crates/ui-egui/src/lib.rs` and `edit_section_plane`
  in `dialogs.rs` (Section 2.5).
- `crates/vr/src/section.rs`: `Plane::ahead` (replaces `at_tip`) and the outline.
- `crates/vr-ui/src/lib.rs`: `Section` is now only `Off` or `Held(hand)`, with `section_moves`;
  `Scene` gains `cut_slot` and `section_marks`.
- The Browser menu's Analysis group (`Kind::Analysis`, `What::Section` in `vr_browser_menu.rs`).

**What it does for the user:**
- With a VR session open, starting Section Analysis (from the tools window, the tool arc, or
  Edit on an Analysis row of the Browser menu) puts a plane in the right hand. No dialog opens.
  With no session, the desktop's dialog runs as before.
- The plane sits 5 cm ahead of the controller's tip (`AHEAD`) and cuts away the side toward the
  hand. It is drawn as a dashed rounded rectangle, 12 by 8 cm, that turns with the hand. The
  design's own planes on show get the same rectangles, upright.
- While held, it cuts together with the design's other planes. It takes the clip slot of the
  plane it moves (and keeps that plane's hatch), else a free slot, else the last one.
- The trigger places it with `inspect.section` (`add`, or `replace` when it moves a plane). It is
  then a plane of the design's own Section Analysis: in the Browser's Analysis folder, and
  editable and deletable on the desktop. If the command refuses (the section is full, or the
  plane is one it already has), the plane stays in the hand and the reason is said.
- B puts it away with nothing placed.
- The Browser menu's Analysis rows have an eye (`set_section_shown`), Edit (the plane back in
  the hand) and Remove.
- `vr.state` reports the section as `held_by` and `moves`.
- Before: the plane was held at the tip, a placed plane was the headset's own and never touched
  the design's section, and its outline was a 0.3 m square.

**Tested:** the existing tests of `crates/vr/src/section.rs` were changed to the new plane:
`the_held_plane_cuts_toward_the_hand`, `a_plane_from_numbers_that_are_not_any_is_refused`,
`a_flat_plane_still_has_an_outline_and_no_plane_has_none`, and
`the_outline_is_an_upright_rounded_rectangle_in_dashes` (renamed from
`the_outline_is_an_upright_square_in_the_plane`). No new tests; `vr_section.rs` has none.
Status: not yet judged on a headset.

### 3.27 The relation list at the laser

**Files:** `crates/vr-ui/src/relation_popup.rs` (new), `SketchDraw::relations_offered` and
`apply_picked`, `Look::Ground` in `sign.rs`, and `assets/locales/pending/vr-relation-popup.json`.

**What it does for the user:**
- In a sketch, when the selection fits more than one relation, the right A opens a list of them
  where the right laser ends. The relations' icons stand in a row on a light see-through ground
  (white at 60 %), facing the head and drawn over everything. It opens on the relation in the
  tool ring's middle.
- A frame in the middle holds the one to apply, and its name shows under the ground.
- Moving the hand sideways steps through the list: one relation per 2.5 cm (`POPUP_STEP`), with
  a tick at each. The controller's turn counts as if on an arm of 0.2 m (`POPUP_ARM`). The row
  follows the hand by 0.35 (`POPUP_FOLLOW`). Flicks of the right stick also step it.
- A applies the relation in the frame. B, or the left Y, puts the list away with nothing applied.
- It closes by itself when the selection or the design changes, the sketch closes, Trim is held,
  or relations are no longer offered.
- While it shows, A does not open the microphone and the tool ring is hidden.
- The `POPUP_*` values are rows of the context menu (Section 3.37). `vr.state` reports
  `relation_popup`.

**Tested:** `the_hand_moved_sideways_goes_through_the_relations`. Status: not yet judged on a
headset.

### 3.28 Opening a finished sketch, and the sketch pick list

**Files:** `crates/vr-ui/src/sketch_pick.rs` (new), `browser_menu::list_boards`, and in
`crates/vr-ui/src/lib.rs` `sketches_under`, `SKETCH_EDIT_TRIGGER_SECONDS` (0.4),
`SKETCH_ENTER_STILL_DEGREES` (2.5) and `SKETCH_ENTER_STILL_METRES` (0.015). In `sketch_draw.rs`:
`SKETCH_ENTER_FULL`, `enter_full`, `PULL_METRES` and `press_decided`.

**What it does for the user**, in control mode A with nothing open:
- Holding the right trigger still for 0.4 s on a finished sketch opens it for editing. "Still"
  means the press is not yet a pull or a drawing: the hand has moved no more than 15 mm and the
  ray has turned no more than 2.5° since the press.
- A full pull of the trigger can do the same (`SKETCH_ENTER_FULL`), but its default of 1 turns
  that off, so that a press on a finished sketch can still become a drag that starts a new
  sketch there.
- With two or more finished sketches under the ray, a list of their names opens at the right
  hand instead, the nearest first, drawn as the Browser menu's lists are. The hand's height, the
  controller's tilt or the right stick moves through it. The ray bends to the row, and that
  sketch is lit. Letting go of the trigger opens the chosen sketch
  (`vr_browser_menu::edit_feature`). B closes the list. The list gives way if anything else
  opens.
- Before, holding the right A for 0.15 s on a finished sketch opened it
  (`SKETCH_EDIT_HOLD_SECONDS`, now removed). The right A there is now plain A. Mode B keeps its
  0.4 s hold (`SKETCH_EDIT_HOLD_SECONDS_B`).
- The context menu's "Finished sketches" context has these numbers as rows (Section 3.37).

**Tested:** `the_list_of_sketches_is_moved_through_and_gives_the_one_the_hand_is_on`. Status:
not yet judged on a headset.

### 3.29 Saying a dimension's size

**Files:** `crates/vr-ui/src/spoken_sizes.rs` (`Aim`, `aim_at`, `make_dimension`,
`say_dimension`, `SpokenSizes::aim`), `MicHold` and `MIC_HOLD_SECONDS` in `control_mode.rs`,
`dimension_on` and `curve_on` in `sketch_edit.rs`, and in `crates/ui-egui/src/vr_sketch_edit.rs`
`selected_dimension`, `selected_curves`, `dimension_of_curve`, `angle_between`, `dimension_at`,
`dimension_is_angle` and `type_value`. Strings: `assets/locales/pending/vr-spoken-dimension.json`.

**What it does for the user:**
- In a sketch, in mode A, with speech on: holding the right A for 0.12 s opens the microphone for
  as long as it is held. A tap is still A, read when it is let go. This does not apply while
  Select's stroke is dragged (Section 3.33) or the relation list shows (Section 3.27).
- When no shape is under way, the first size said goes to a dimension. It picks, in this order:
  the dimension the sphere or laser is on; the one selected dimension; with two curves selected,
  the angle between them if there is one, else a new one (an angle said makes an angle, a length
  a distance); the curve pointed at; the one selected curve.
- A curve that already has its own dimension (a line's length, the distance between its ends, a
  radius or diameter) takes that dimension. Otherwise a new dimension is made at the size said,
  in one undo step, and later sizes change it.
- A size of the wrong kind is refused and said: "This dimension is an angle: say degrees", or
  "This dimension is a length".
- A shape under way takes the sizes, as before (Section 3.18).

**Tested:** `a_size_said_on_a_line_or_on_two_makes_its_dimension` and
`the_right_a_held_in_a_sketch_opens_the_microphone_and_a_tap_is_a`. Status: not yet judged on a
headset.

### 3.30 Plugin commands in the headset, and where Save puts designs

**Files:**
- `crates/ui-egui/src/plugin_menu_vr.rs` (new, the child module `plugin_menu::vr`, Section 2.5):
  `Button`, `Group`, `Card`, `groups`, `is_open`, `open`, `show`. `plugin_dialog` in
  `vr_tools.rs`.
- Storage: `Dirs::sharing`, `designs`, `own_designs` and `pictures_shared` in
  `apps/solidcraft-headset/src/storage.rs`; `android.rs`; `host.rs`. `named_data_dir` and
  `settings_dir` in `crates/engine` (Section 2.2).

**What it does for the user:**
- **Plugin commands.** The tools window's MODEL tab lists the commands of each plugin that is
  installed and turned on in Preferences › Plugins: its ribbon groups first, then its other
  commands under the plugin's name. A button opens the desktop's own entry dialog, shown as a
  card with its rows, Run and Cancel (or Close). Run is one `plugin.run`, one undo step, and
  the card says it is done for 4 s (`NEWS_MS`).
- Only commands are offered. Importers and exporters need a file picker, which the headset does
  not have. A dialog opened here starts with Preview off, because the headset's processor is too
  slow to run the command again on every change.
- **Save** now writes into the `designs` folder of the app's external files folder
  (`/sdcard/Android/data/<package>/files/designs`), which a computer on the cable can reach.
  Before, it wrote into the app's internal `files/solidcraft/designs`. File › Open lists both
  folders. The external `pictures` folder is made at the first start.
- **Plugin storage on Android.** With no HOME, a plugin's user storage now goes in the data
  folder the host named, beside the preferences. Before, it had no folder there.

**Tested:** no tests for these. Status: not yet judged on a headset.

### 3.31 The right B: tap and hold

**Files:** `Held`, `BackHold`, `BACK_HOLD_SECONDS` (0.3) and `BACK_TAP_SECONDS` (0.05) in
`crates/vr-ui/src/control_mode.rs`; `HandDelete` and `delete_selected` in
`crates/vr-ui/src/lib.rs`; `delete_selection`, `drop_press` and `back` in `sketch_edit.rs`;
`delete_selection` in `vr_sketch_edit.rs`. Described in `docs/vr.md` ("Deleting with B").

**What it does for the user:**
- With something selected, and B taken by nothing else, B acts when it is let go: a tap clears
  the selection, and a hold of 0.3 s deletes it, with the grip held or not. "Nothing else" means
  no dialog, question, menu, list or tool arc; no section in the hand; Trim not held; in a
  sketch, no shape under way and nothing pending from the Dimension tool; outside a sketch, no
  tool running.
- In a sketch the delete is one `sketch.delete` undo step, and any drag ends first.
- In the model it is the desktop's Delete (`delete::delete_selection`), which works out the
  dependent features off the frame thread. If it would delete more than the selection, the right
  hand says what, and "A deletes, B keeps". Refusals are said.
- With nothing selected: in a sketch, B held finishes the sketch as the left Y does (as before).
  A tap of B with the Select laser on a point, curve, dimension or relation glyph deletes it,
  and a tap while the grip holds an item deletes that item.
- The right A in a sketch never finishes the sketch now. Before, in mode A it did so when it had
  nothing else to do.
- The left grip held with B, with Select in hand and nothing selected, holds Trim (Section 3.32).
- Before: B deleted only a selection of relations, and otherwise cleared the selection. The
  context menu row now reads "Hold B to delete the selection or finish the sketch (s)".

**Tested:** `b_held_with_a_selection_asks_for_the_delete_once` (new, `control_mode.rs`);
`b_held_in_a_sketch_is_the_left_y`, `b_with_the_grip_held_deletes_what_it_holds`,
`the_select_laser_picks_a_glyph_first_and_b_deletes_the_selected_relations` and
`a_tap_inside_a_shape_takes_it_whole_and_b_held_on_it_deletes_it` (changed). Status: not yet
judged on a headset.

### 3.32 Trim held by B, and a trim that deletes

**Files:** in `crates/vr-ui/src/sketch_draw.rs` `TRIM_HOLD`, `TRIM_HOLD_DRAWS`,
`TRIM_DELETE_PULL` (0.5), `TRIM_DELETE_LINGER_SECONDS` (0.15), `TRIM_DELETE_TINT` (0.65),
`hold_trim`, `select_in_hand`, `preview_tint` and `trims`; `crossed_curves`, `delete_curves` and
`curve_outline` in `crates/ui-egui/src/vr_sketch_draw.rs`; `preview_delete` in `Scene`.

**What it does for the user:**
- With Select in hand and nothing selected, the right B pressed with the left grip held puts Trim
  in hand while B is held. Let go, the tool before comes back (`TRIM_HOLD`).
- With `TRIM_HOLD_DRAWS` on (the default), B itself draws the trim path from press to release,
  one trim per press, with no trigger.
- With Trim in hand, a trigger pulled past half way (the left one; the right one too when B
  draws) makes it delete instead of trim. A drag deletes every curve its path crosses, whole, in
  one undo step. A click deletes the curve under the pointer. Letting go of the left trigger up
  to 0.15 s before the right still counts as a delete.
- While it deletes, the trail and the pieces turn toward the error colour (by 0.65), and the
  hand is told "Delete" and Trim's name as the mode changes.
- The three switches are rows of the context menu's relations context (Section 3.37).

**Tested:** `b_holds_trim_from_select_and_the_left_trigger_makes_it_delete`. Status: not yet
judged on a headset.

### 3.33 Select's box and line

**Files:** `SELECT_STROKE`, `BOX_DASH_METRES` (0.006), `BOX_GAP_METRES` (0.004), `take_stroke`
and `stroke_right` in `crates/vr-ui/src/sketch_draw.rs`; `box_corners`, `box_curves` and
`plane_way` in `vr_sketch_draw.rs`; `select_curves` in `vr_sketch_edit.rs`.

**What it does for the user:**
- With Select in hand, a trigger drag that starts on none of the sketch's elements draws a
  selection box, as the window's does. Dragged to the right it takes the curves wholly inside,
  with a solid outline. Dragged to the left it also takes the curves it touches, with a dashed
  outline (6 mm dashes, 4 mm gaps, as the window's 6 and 4 points). Its sides are square to the
  user's view.
- What it would take is shown during the drag. On release it joins the selection.
- The right A during the drag turns the box into a line and back: a dashed path, and every curve
  it crosses joins. The hand is told "Box selection" or "Line selection".
- A click on nothing clears the selection.
- It is off while `PULL_IN_SKETCH` is on (Section 3.34).

**Tested:** `selects_drag_is_a_box_and_a_turns_it_into_a_line`. Status: not yet judged on a
headset.

### 3.34 Drawing: crossings, line angles, the left trigger, guides

**Files:** `crates/vr/src/sketch_draw.rs` (`SnapKind::Crossing`, `maths::angled`),
`SNAP_ANGLE_DEGREES`, `ALIGN_ANYWHERE` and `PULL_IN_SKETCH` in `crates/vr-ui/src/sketch_draw.rs`,
`SNAP_GRID_PULL` in `crates/vr-ui/src/lib.rs`, `SNAP_GUIDES` and `SNAP_GUIDE_WIDTH` in
`laser_tip.rs`, `MAX_GUIDES` in `crates/ui-egui/src/vr_sketch_draw.rs`, `PENDING_GLYPH` in
`sketch_edit.rs`, and the hooks in `sketch_dims.rs` and `sketch_tools.rs` (Section 2.5).

**What it does for the user:**
- **Crossings snap.** A point snaps where two curves cross, tried before places on a curve,
  within the point snap's reach. A drag let go on a crossing is tied Coincident to both curves;
  the second tie is left out if it would over-constrain.
- **Line angles with the grid.** With grid snap, a line's angle keeps to whole steps: 5° at the
  normal level, 15° at the large one, 1° at the fine one. Level and plumb are exact.
- **The left trigger in mode A.** Held short of 0.6 of its travel (`SNAP_GRID_PULL`), nothing
  snaps: no elements, no grid, and lines are not pulled level or plumb (`set_axis_free`). Past
  0.6, the grid snaps and the left stick sets the grid's level; otherwise the left stick undoes
  and redoes in a sketch. Pressed with nothing under way, it is still the Dimension tool.
- **Lining up anywhere.** A drawn point lines up with the sketch's points anywhere in the
  sketch (`ALIGN_ANYWHERE`). Before, only with those inside the ray's small picture.
- **Guides.** Pink lines (half the laser's width, at most 4) run from each point lined up with,
  and along the inference guides. A tick sounds as a point comes into line, and the controller
  says "Lined up".
- **A pending glyph.** A line lying level or plumb shows a dimmed Horizontal or Vertical glyph by
  its middle until it is made (`PENDING_GLYPH`).
- **No pull in an open sketch.** A press in an open sketch no longer pulls into Extrude
  (`PULL_IN_SKETCH` 0). That happens only on a finished sketch with nothing open.

**Tested:** `a_snapped_lines_angle_keeps_to_whole_steps` (`crates/vr/src/sketch_draw.rs`),
`a_drag_lines_up_with_points_that_stay_and_snaps_onto_a_crossing` (`sketch_edit.rs`), and
`a_pull_extrudes_every_profile_selected` (changed: no pull while a sketch is open, unless the
switch is set). Status: not yet judged on a headset.

### 3.35 Dragging: lining up and the readout

**Files:** `DRAG_ALIGN`, `DRAG_READOUT`, `DRAG_READOUT_LETTERS` (0.006 m) and `DRAG_DELTA_INK`
in `crates/vr-ui/src/sketch_edit.rs`, and the drag in `vr_sketch_edit.rs`.

**What it does for the user:**
- A dragged point that snaps to nothing lines up level or plumb with points that stay put. It
  ties nothing, and shows the guides of Section 3.34 (`DRAG_ALIGN`).
- The Select laser's drag now always snaps to the geometry and ties on release. Before, the
  trigger drag snapped only to the origin.
- While a point is dragged, its place ("x · y") and how far it has moved ("Δx · Δy", in a
  pale yellow) stand on the sketch beside it, read from the head, in 6 mm letters
  (`DRAG_READOUT`). The controller no longer repeats them.

**Tested:** `a_drag_lines_up_with_points_that_stay_and_snaps_onto_a_crossing`
(`sketch_edit.rs`). Status: not yet judged on a headset.

### 3.36 How the open sketch looks

**Files:** `crates/vr-ui/src/sketch_edit.rs` (the constants below), `points_shown`
and `glyphs_tying` in `vr_sketch_edit.rs`, `Stereo::sketch_selected` (Section 2.10) and
`highlight_curve` in `viewport.rs` (Section 2.5).

**What it does for the user:**
- Every point of the sketch is drawn as a square (`SKETCH_POINTS`), lighter than its curve by
  0.35 (`SKETCH_POINT_SHADE`: lighter, the same or darker). `MAX_CENTRES` is now 400 (was 64).
- Selected curves and their points are a pink red (0xE0406A, `SKETCH_SELECTED_COLOUR`). What the
  pointer or sphere is on is orange (0xFFA83C, `SKETCH_HOVER_COLOUR`); before, it was the
  theme's error red. The hovered point's square is half size (`POINT_DOT_SCALE` 0.5; the owner
  found it too big, 2026-12-09).
- Open ends get a ring of 4 mm radius in the warning colour (`OPEN_ENDS`, at most 96).
- Selected and lit curves are drawn whole in the headset, not cut where the window's view ends.
- Relation glyphs: the laser eases onto them less (`GLYPH_RAY_EASE` 0.7, was 1.3). A hovered
  glyph grows by 1.4 and holds the laser out to 1.4 times its reach (`GLYPH_HOVER_SCALE`). A
  switch, off by default (`GLYPHS_NEAR_ONLY`), shows only the glyphs within 6 cm of the laser or
  sphere, plus those tying the selection or the hovered item. Glyphs keep their slots.
- All of these are rows of the context menu's relations context (Section 3.37).

**Tested:** no new tests for these. Status: not yet judged on a headset.

### 3.37 The context menu's new contexts and VR settings

**Files:** `crates/vr-ui/src/context_menu.rs`, `crates/ui-egui/src/vr_context_menu.rs`,
`crates/ui-egui/src/vr_options.rs`, and 39 more strings in
`assets/locales/pending/vr-context-menu.json`.

**What it does for the user:**
- Two more contexts, five in all: "Finished sketches" (nothing open, the ray on a finished
  sketch; Section 3.28) and "Sketch relations and snapping" (in a sketch with Select in hand;
  Sections 3.27 and 3.31 to 3.36).
- Two new tabs: "VR settings" shows Preferences' XR page, and "Control layout" opens the view of
  Section 3.38. The Options window no longer shows the XR page (`LEFT_OUT` includes `PAGE_XR`;
  the owner's decision, 2026-12-09).
- A new kind of row, a choice: a dropdown, stepped through by the stick.
- Long row names slide along when dragged (`sliding_text`).
- The left stick is the menu's only while a ray is on its window (`Around::on_options`). Before,
  it was the menu's whenever the menu showed.
- Options on the belt puts the menu away and opens the pages.
- New Laser rows: "Laser lighter inside the model" (`LASER_HIDDEN_LIGHTER`) and the favourite
  tools (`FAVOURITE_TOOLS`, Section 3.16). The controllers' row now reads "Controller, sphere and
  tools opacity inside the model".

**Tested:** `the_left_menu_button_shows_the_context_menu_and_puts_it_away` (changed: five
contexts, and the stick off the window), and the test in `context_menu.rs` (changed for the
choice).

### 3.38 The Control layout view

**Files:** `crates/ui-egui/src/vr_control_layout.rs` (new, the drawing),
`crates/vr-ui/src/control_layout.rs` (new, the table of uses), `Pages::show_layout`, `close_layout` and `layout_shown` in
`vr_options.rs`, `Services::vr_control_layout` (Section 2.5), and
`assets/locales/pending/vr-control-layout.json`. Described in `docs/vr.md` ("Control layout").

**What it does for the user:**
- A page of the Options window, opened by "Control layout" under the page list (above Restore
  Defaults) or from the context menu's tab. Back returns to the pages.
- Both controllers are drawn from above in plain lines at the window's two sides, live: pressed
  parts lit, touched parts tinted, a finger near shown fainter. Trigger and grip fill by how far
  they are pulled, and the stick's cap moves.
- Under each controller's name, a chip says what that hand's pointer is on or holds, or
  "Pointer free".
- Across the top, the contexts the session is in, outermost first, with chevrons between them
  and the innermost lit. On one line 22 points high; if too long, the outer ones become "…".
- Between the controllers, each part (trigger, B or Y, stick, A or X, menu, grip) has a label in
  a fixed slot: its name, its reading (the trigger's force, curl and slide sensors too), and its
  uses as "how: what", or "free", or the system's. Leaders run at right angles in lanes of their
  own and do not cross.
- The table is worked out only while the view shows.

**Design decision:** the table of uses is written by hand beside the code that acts, so it must
be changed with every binding change.

**Tested:** `the_models_uses`, `the_select_tools_uses_in_a_sketch` and
`what_is_over_takes_the_inputs` (`control_layout.rs`),
`the_labels_stand_between_the_controllers`, `a_parts_lines_say_how_each_use_is_made` and
`a_part_is_lit_by_what_is_most` (`vr_control_layout.rs`). Status: not yet judged on a headset.

### 3.39 Smaller changes

- **The belt has no Edit group** (Undo, Redo): `belt::GROUPS` has six groups. The left stick
  undoes and redoes (the owner's decision, 2026-12-09).
- **Favourite tools are put away.** `FAVOURITE_TOOLS` is 0, which turns off the thumb slide, the
  double click and their ring whatever Preferences say, because a thumb sliding over the sensors
  is not how they are to be picked (comment). The context menu's Laser row brings them back.
- **The thumb rest no longer opens the microphone** out of the box (`SPOKEN_THUMB_REST` is 0, was
  1). The right A held does instead (Section 3.29).

---

## 4. Behaviour that deliberately differs from desktop SolidCraft

"Headset" means the standalone app (`chrome_hidden`). "VR" means both the headset app and the
desktop app's VR view, which share `crates/vr-ui`.

| Behaviour | Where | Why (as recorded) |
|---|---|---|
| A sketch's automatic face border (projected and lost curves) is hidden whenever that sketch is not open | headset; `viewport.headset_hide_projected`; the live switch `sketch_border_outside` brings it back | listed in `492304868` ("automatic face border hidden outside its sketch"); the field's comment says the border "shows only while its sketch is edited". Reason: in the headset a finished sketch's border made the whole face count as one closed sketch shape, which caught the laser in front of the face, so drawing on that face again and editing the face's feature both stopped working; the owner also expected the border to go once a sketch is finished. Picking looks past it for the same reason |
| Finish Sketch on a sketch holding only projected geometry cancels it instead, when the undo history still leads back to where it opened | VR; `finish_sketch` in `crates/vr-ui/src/lib.rs`, `vr_sketch_draw::untouched` | doc comment: a sketch "holding nothing the user drew (only a face's automatic border) is taken away again, as Cancel Sketch does, where that is clean". Reason: in VR a sketch is opened by a short drag on a face, so sketches holding nothing but the border were created by accident and piled up in the timeline |
| A sketch opened by a drag on a face and the first shape drawn in it are one undo step | VR; `crates/vr-ui/src/sketch_draw.rs` (`fold`) | "Undo takes the sketch, and with it its automatic border, away with that shape" (comment) |
| Render resolution 100 % means the headset's physical panel (a table by device: Quest 3, 3S, Pro, 2), not the runtime's recommended size, and nothing above 100 % is offered | VR; `crates/xr/src/plan.rs` `native_eye`, `vr_settings.rs` | `492304868` message. Reason: the owner asked for 100 % to mean the panel's own pixel count and for the choices above it to go; the runtime's recommended size is shown on the same scale (about 81 % on a Quest 3). Drawing more pixels than the panel has only costs frame time |
| Indirect draws turned off on Qualcomm GPUs | headset; `headset_device` in `crates/vr-ui/src/lib.rs` | instanced copies drew wrongly on the Quest's Adreno GPU (Section 3.10) |
| Save and Close work without the desktop: an automatic name in the designs folder, and an unsaved-changes question in VR. Since the next commit the designs folder is the one in the app's external files folder, which a computer on the cable can reach (Section 3.30) | headset; `toolbar::save_named`, `crates/vr-ui/src/lib.rs`, `storage.rs` | the desktop's file dialog and prompt are never seen in the headset |
| With a VR session open, starting Section Analysis (or Edit on one of its planes) puts the plane in the right hand and opens no dialog; the trigger places it as a plane of the design's own section | VR, the desktop app's VR view included (`vr_connected`); `vr_section.rs`, hooks in `lib.rs` and `dialogs.rs` | since the next commit; the dialog cannot be used from the headset, and the plane is placed by hand (Section 3.26) |
| The design Origin is drawn by the headset's own corner widget; the view leaves its planes and axes out and picks only open planes | headset with Options › Corner widget; `viewport.headset_origin*` | Section 3.6 |
| No legends, placement notes, ribbon, panels, status bar, Home or desktop windows in the hidden window | headset; `chrome_hidden` | frame cost; nobody sees them |
| While a VR ray points, the window picks faces, edges and corners whatever its pick setting, and the mouse lights nothing | VR; `selection_mode::picks`, `viewport::show_view` | the headset's filter decides; the two pointers must not fight |
| A release commits where the hand was just before the finger let go, and right A commits a held drawing, drag or pull at once | VR; `Rollback` in `crates/vr-ui/src/lib.rs` (live switch `ROLLBACK`), `SketchDraw::commits`, `SketchEdit::commits`, `Handles::commit` | releasing a trigger or grip moves the controller a little (doc comment; `1aa1b6359` "Release wobble") |
| A dragged sketch point snaps onto the sketch origin with no modifier, and is tied to it with Coincident when let go there | VR; `crates/vr-ui/src/sketch_edit.rs` (`ORIGIN_SNAP`, 1.5°) | `1aa1b6359` message. Reason: the owner expected a dragged corner to catch the sketch origin as a drawn point does; before, drag snapping ran only with the right trigger held during a grip drag and never for a laser drag |
| With the Select tool, a tap inside a closed shape selects the whole shape (sides, corners and the shape); relation glyphs are picked before curves; B deletes a relations-only selection. Since the next commit, B tapped clears any selection and B held 0.3 s deletes it, in a sketch or in the model (where the desktop's dependants check asks first) | VR; `vr_sketch_edit` (`shape`, `delete_selection`), `crates/vr-ui/src/sketch_edit.rs`, `delete_selected` in `crates/vr-ui/src/lib.rs` | `1aa1b6359` message. Reason: the owner wants to remove a whole drawn shape in one go; relation icons are drawn over everything, so they are picked before everything. B's tap and hold: docs/vr.md "Deleting with B" and Section 3.31, no reason recorded |
| Buttons: left stick left/right is Undo/Redo nearly everywhere; left Y accepts; right B goes back a step and never undoes; right A in a sketch accepts and applies; left X toggles the Browser menu; left stick click opens the History list; left trigger held is the Dimension tool in a sketch; since the 2026-12-07 commit the left menu button shows the context menu (Section 3.22), and in a sketch the right B puts the tool down to Select, which is no longer on the tool ring (Section 3.19). Since the next commit: right B tapped clears a selection and held deletes it (Section 3.31); right A in a sketch no longer finishes it, opens a relation list (Section 3.27) and, held, the microphone (Section 3.29); in mode A the right trigger held still opens a finished sketch (Section 3.28); the left grip with B holds Trim (Section 3.32); the left trigger short of 0.6 snaps nothing, past it snaps to the grid (Section 3.34); the belt has no Undo or Redo (Section 3.39) | VR; `vr_settings.rs` defaults, `crates/vr-ui` | the owner's button scheme since 2026-12-02, not yet confirmed as final (owner's notes); the belt's Edit group removed by the owner's decision of 2026-12-09 (comment) |
| Each design's own "Certify geometry" is followed | headset; `follow_designs` in `host.rs` | not a difference: this makes the headset match the desktop since 0.54 (Section 3.1) |
| Delete Sketch Entities with part of the open sketch selected deletes the selection | **also the desktop** (Section 2.5, `lib.rs`) | the tool arc offers Delete for a sketch selection |
| A sketch entity plus a body edge or vertex takes relations from the selection | **also the desktop** (Section 2.2) | relations from the grab sphere to the workpiece |
| Autosaves are written when the app is paused | headset; `recovery_ui::flush` | Android kills paused apps without warning |
| No system clipboard | Android builds; Section 2.4 | `arboard` has no Android backend |
| Experimental gaze pointer (off by default) | VR; `crates/vr-ui/src/gaze.rs` | Section 3.14 |

---

## 5. Where the fork is behind upstream's rules

This section checks the fork against `AGENTS.md` at `e35f64f253`, the owner's notes, and the code.
"Not verified" means the check needs a build or a tool run.

**Why most of these gaps exist.** Since 2026-12-01 the owner has worked in a "fast lane":
compile check, headset build and install, and no new tests, docs, translations or lints. A
"milestone lane" with all of those runs only when the owner asks for it. The last full pass was
on 2026-12-01: the targeted test suites, clippy and fmt were green, about 925 tests. The commits
`1af4456c5`, `badb18ae7`, `492304868` and `1aa1b6359` each say they are fast-lane work.

1. **Tests.**
   - Stale tests:
     - `1af4456c5`: several arc and menu tests "assert the old behaviour".
     - `1aa1b6359`: "several older tests still describe earlier behaviour and fail".
   - Deleted tests:
     - `badb18ae7` deleted `the_carousel_stands_over_the_stick_in_3d`.
     - `492304868` deleted `each_resolution_says_its_scale_and_the_most_it_draws`.
   - Added tests: `492304868` added two; `1aa1b6359` added six (selected look, glyph-first
     pick, whole-shape tap, and three dimension-through-zero tests).
   - Whether the 738 `#[test]` functions in the VR code pass is not verified.
2. **The docs lag.** `docs/vr.md` was last changed in `9da41f2c1`.
   - It still describes the earlier controls: Y as Undo, B as Back only, and the Browser menu on
     the menu button. Module comments say the same; for example `crates/vr-ui/src/sketch_draw.rs`
     says "the left Y (Undo)".
   - It does not describe the tool ring, the origin widget, Trim, Select, the History list,
     standard views, the store build, release roll-back, whole-shape select or the gaze pointer.
   - `crates/vr-ui/src/lib.rs` cites `docs/vr-ergonomics.md`, which is not in the repository.
3. **Lints and gates.** None of the following was verified at `e35f64f253`:
   - `cargo xtask ci`
   - clippy `-D warnings`
   - `cargo xtask lists`, `layers`, `assets`, `icons` and `wasm`
   - whether `crates/vr` and `crates/vr-ui` build for wasm
4. **UI strings.** There are 37 new pending string files, with 304 English strings.
   - Language coverage: 18 files are English only (including `vr-gaze-pointer.json`), 6 have two
     languages, 1 has four, and 12 have all eight that the ui-text skill asks for.
   - The complete catalogues (`ar he ja vi zh`) require every key, so their tests are expected to
     fail. Not verified.
5. **Old-style translation calls.** The fork's new Rust files use `tr(…)` 157 times and
   `tr_label` 25 times, against 2 `tr!(…)` macros. The skill asks for `tr!` and says to avoid
   `tr_label`.
6. **`unsafe` outside the listed modules.** The crash-safety skill lists only the PR's interop
   files. The fork adds `unsafe` in three more files, all with `SAFETY` notes:
   - `crates/xr/src/session/interop/fb_models.rs` (4)
   - `passthrough.rs` (1)
   - `apps/solidcraft-headset/src/android.rs` (2)
7. **Assets and attribution.**
   - `attribution/pending/sculpted-vr-tool-icons.md` has 1,558 rows. Every committed icon has a
     row, but 657 rows name files that are not committed.
   - `vr-icon-pilot-01.md` (90 rows) and `vr-icon-pilot-02.md` (34 rows) name only uncommitted
     folders. In total, 781 rows point at nothing.
   - `assets/AGENTS.md` wants audits and reports under `target/`. The committed `sculpted` folder
     still holds `glb-audit.json`, `mesh-report.json`, `validation.json`, `native-audit.json`,
     `gallery.html` and `latest-five.png`.
   - The `.blend` sources are not committed because they embed local paths. So the rule to
     "preserve native editable source documents" is not met.
8. **Placements round the controller.** Two placements (the grab sphere beside the grip, and
   the place, turn and roll of the tool arc's name) began as values carried over from the
   owner's earlier external prototype, with an unused derivation of them in
   `crates/vr/src/controller_fit.rs`. In `1d830f738a` the derivation and its tests were removed and
   the two placements were replaced by rounded starting values set by hand, each tunable live
   (`grab_sphere::SPHERE_*`, `tool_arc::LABEL_*`); the wording that named the prototype is gone
   from the code and `docs/vr.md`. They have not been worked out afresh against Meta's own
   controller model: before anything is proposed upstream, set them in the headset from
   scratch. The other placements (laser centre and angles, sketch tool ring, tool in hand) are
   settings the owner tuned in the headset. The fit on a Quest 2 is not verified.
9. **History not in topic form.** `1a5c5b3e8` is one snapshot: "To be split into topic commits
   before anything is published". `AGENTS.md` asks for one topic per pull request.
10. **Platform and name.**
    - A Quest app is a new platform integration, which needs the maintainers' approval.
    - `LICENSE-BRAND` requires the maintainers' written permission to distribute under the
      SolidCraft name or look.
    - The everyday package id, `io.tangencylabs.solidcraft.headset`, uses the maintainers'
      namespace.
11. **Publishing hygiene** (owner's audit, 2026-12-01; re-check before any push):
    - The fork's own commits were rewritten on 2026-12-03 to carry the project's contact
      address in place of a personal one; no upstream or PR commit was touched.
    - Upstream's `.github/workflows` are removed in this copy (`88acacda94`). At each upstream
      merge, workflow files changed upstream show as "deleted by us": keep them deleted
      (`git rm -r .github/workflows`).
    - PR #18712's 24 commits should stay intact under the fork's own.
12. **The 2026-12-05 commit** (Sections 3.15 to 3.18) is fast-lane work as well.
    - Tests: 25 were added, 15 in the new files and 10 in existing ones. Whether they and the
      older tests pass is not verified at this commit.
    - Strings: 4 more pending files with 18 strings, English only.
    - `docs/vr.md` describes none of it.
    - New dependencies: `cpal` and `sherpa-onnx` bring about 40 more package entries into
      `Cargo.lock`. `cargo xtask licences --check` was not run, and no licence rows were added.
    - The recogniser's prebuilt libraries and its model come from outside the repository. Their
      sources and licences are not yet recorded in it.
    - The app does not ask for the microphone permission itself. On a development headset it is
      granted over adb.
    - The store manifest keeps `RECORD_AUDIO`, whether or not the package is built with speech:
      only the network permission is taken out of it.
13. **The 2026-12-07 commit** (Sections 3.19 to 3.25) is fast-lane work as well.
    - Tests: 26 were added, 12 in the new files and 14 in existing ones. Existing tests were
      changed to the new behaviour (among them the favourites out of the box, the time B is held
      and the number of live switches). The tests of what each round changed were run and pass
      (`laser_tip`, `controllers`, `switches`, `context_menu`, `control_mode`'s B hold, the
      shader's validation, the favourites and the extra tools of the ring); the whole suite was
      not run at this commit, and tests known to fail before it were left as they were.
    - Strings: 3 more pending files with 54 strings, English only.
    - `docs/vr.md` describes none of it, although `context_menu.rs` and `vr_context_menu.rs`
      cite it for the context menu.
    - Not seen on a headset and not measured: the lasers drawn over everything, the controllers'
      stamp and the faint controllers (Section 3.21).
    - On trial: mode A's light trigger (Section 3.15).
    - Translation calls: the new code adds 27 lines with `tr(…)` and 5 with `tr_label`, and none
      with `tr!` (counted as in Section 6, comments left out).
    - It adds no `unsafe` and no dependencies.
14. **The next commit** (work of 2026-12-08 to 2026-12-12; Sections 3.26 to 3.39) is fast-lane
    work as well.
    - Tests: 15 were added, 8 in the new files and 7 in existing ones. Existing tests were
      changed to the new behaviour (B's hold, the pull in an open sketch, the context menu's
      contexts, the section plane's outline). Whether they pass is not verified here.
    - No tests for the section plane's link to the desktop (`vr_section.rs`), the plugin card
      (`plugin_menu_vr.rs`), the headset's shared designs folder, or the sketch's new look.
    - Strings: 3 more pending files with 152 strings (139, 10 and 3), English only, and 46 more
      strings in existing files (39 and 5 English only; 2 in English and German).
    - `docs/vr.md` now describes B's tap and hold and the Control layout view, and nothing else
      of it. The module comments of `vr_section.rs`, `relation_popup.rs` and `sketch_pick.rs`
      cite sections of `docs/vr.md` ("The section", "Relations", "Opening a sketch") that it does
      not have.
    - Translation calls: the new code adds 50 lines with `tr(…)`, 2 with `tr_label` and 3 with
      `tr!`.
    - Upstream's own files: three more are changed, and a VR session now changes what Section
      Analysis does on the desktop too (Sections 2.2 and 2.5).
    - Not yet judged on a headset, as far as the repository shows: everything in Sections 3.26 to
      3.38.
    - It adds no `unsafe` and no dependencies.

---

## 6. How to keep this document current

Run these in the fork's worktree with Git Bash.

Rules for this repository:
- Every git command carries the prefix below, so automatic gc never runs on this partial clone
  (`blob:none`).
- Never use `git log -S` or `-G`.
- Pass `--no-renames` to anything that diffs history, because rename detection fetches blobs.

The upstream releases (the `v0.54.*` tags) are on a release branch, not on `main`. So
`merge-base … upstream/main` no longer finds the merged release. Name the tag instead.

```sh
G="env GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=gc.auto GIT_CONFIG_VALUE_0=0 git"
BASE=2e93c0a4f                          # the PR's base: $G merge-base vr/base upstream/main
PR=d3a3b060e                            # vr/base
UP=$($G rev-parse 'v0.54.1^{commit}')   # the upstream release merged in (c8cf30aaf)
FORK=e35f64f253                         # the fork's tip described (branch vr/update-0.54)
```

**File lists:**

```sh
$G diff --name-status --no-renames $UP $FORK   > u_f.txt     # everything that differs from upstream
$G diff --name-status --no-renames $BASE $PR   > base_pr.txt # what the PR changed
for c in $BASE $PR $UP $FORK; do $G ls-tree -r --name-only $c | sort > t_$c.txt; done
comm -13 t_$BASE.txt t_$PR.txt > pr_new.txt                   # files the PR created
grep '^A' u_f.txt | cut -f2 | sort > added.txt
comm -23 added.txt pr_new.txt > fork_new.txt                  # files the fork created (1,023)
grep '^M' u_f.txt | cut -f2 | sort > mod.txt                  # upstream files that differ (63)
grep '^M' base_pr.txt | cut -f2 | sort > pr_mod.txt
for c in $($G log --no-merges --format=%h $PR..$FORK ^$UP); do   # the fork's 13 own commits
  $G diff-tree --no-commit-id -r --name-only --no-renames $c; done | sort -u > fork_touched.txt
comm -23 mod.txt pr_mod.txt                                > up_fork_only.txt  # 34
comm -12 <(comm -12 mod.txt pr_mod.txt) fork_touched.txt   > up_both.txt       # 12
comm -23 <(comm -12 mod.txt pr_mod.txt) fork_touched.txt   > up_pr_only.txt    # 17
comm -12 pr_new.txt t_$FORK.txt > pr_kept.txt; comm -23 pr_new.txt t_$FORK.txt # PR files kept (34) / deleted (9)
$G diff --numstat --no-renames $PR $FORK -- $(cat pr_kept.txt)                 # PR files the fork changed
```

**Line counts:**
- `$G diff --numstat --no-renames $UP $FORK -- $(cat up_fork_only.txt)`, and the same for the
  other lists.
- For `fork_new.txt`, the argument list is too long: take the full numstat and filter it by the
  list.
- To see the effect of whitespace, add `-w --ignore-cr-at-eol`.
- The fork's own share of the shared files is the sum of
  `$G show --numstat --format= $c -- $(cat up_both.txt)` over the fork's non-merge commits.

**Production versus tests.** A small read-only script runs `git diff -U0 OLD NEW -- FILE` for
each file and reads the hunk headers:
- A file named `*_tests.rs`, or one under `tests/`, is all test lines.
- Otherwise a line is a test line when it falls inside an inline block. The block starts at a
  `#[cfg(test)]` line followed by `mod NAME {` and runs to the next line that is exactly `}`
  (rustfmt layout).
- The block ranges come from `git show NEW:FILE` for added lines and `git show OLD:FILE` for
  removed lines.

**Moved lines.** For each PR file the fork deleted, count its trimmed lines of 12 or more
characters that appear anywhere in `crates/vr-ui/src/**.rs` at `$FORK`.

**Upstream activity per file**, one range per upgrade:
```sh
for R in $BASE..2c1495dd3 2c1495dd3..$UP; do
  $G log --no-merges --no-renames --format=format:C --name-only $R -- $(cat up_fork_only.txt up_both.txt) \
    | grep -v '^C$' | grep . | sort | uniq -c | sort -rn; done
```

**Section 5 checks:**
- Translation call styles: `$G grep -c -E '(ui_text::|[^_a-z!])tr\(' $FORK -- <fork .rs files>`,
  and the same for `tr_label` and `tr!(`.
- `unsafe`: `$G show $FORK:<file> | grep -c unsafe`.
- Attribution rows: run `grep -o 'assets/Icons-3D/[^ |]*'` on each
  `attribution/pending/*icon*.md`, then `comm` the result against the tree list.
- Locale coverage: load each `assets/locales/pending/vr-*.json` and count its top-level language
  keys.
- Added and deleted tests: `$G show -U0 --format= <commit> | grep -E '^[-+]\s*fn [a-z_0-9]+\(\)'`.

**After the next upstream merge:**
1. Set `UP` to the new release tag's commit and `FORK` to the new tip, then rerun all of the above.
2. Add a row to "Upgrade history", and add the new range to the upstream-activity numbers.
3. Re-read the merge commit's message: it lists the conflicts and how each was resolved.
4. Check Section 2's rewrite entries first.
5. Compare the functions the `vr_*.rs` files call with upstream's. Those calls break without a
   text conflict.
6. Compare the desktop app's start-up (`apps/solidcraft/src/main.rs`) with the headset's
   (`apps/solidcraft-headset/src/host.rs`). A new start-up call, as `follow_designs` was in 0.54,
   changes behaviour without any conflict or compile error.
