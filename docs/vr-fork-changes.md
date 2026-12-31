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
| 0.68.0 dev (`047d0dcb7f`, 2026-12-19) | `e80f457da9` | 25,029 since 0.54.0 | 41 files, 62 hunks (merge message) | the VR code followed upstream's interfaces in `50c712ee02` (libraries), `6780102b58` (tests) and `559116479e` (the desktop app, which had not compiled on `vr/work` either) | the Android build, in the commit after them: the headset turns on the kernel we ship (upstream's workspace now leaves it to the app roots), the VR code reads a body's record as every kernel build does (`try_record`), and QuickJS is left out (`crates/script`) |

The 0.54.1 merge message records that upstream did not touch any function the fork rewrites in
place, apart from the split of `editor_reserving` described in Section 2.6.

The 0.68 merge (branch `vr/update-0.67`) is not yet worked into Sections 1 to 5: its merge
message says where each conflict went. Upstream still has no VR viewer of its own (no
`crates/xr`, `crates/vr` or `docs/vr.md`; PR #18712 is not merged). Upstream's files it changes
beyond the conflicts: `crates/script` (QuickJS has no bindings for Android, so the headset gets
the TypeScript runtime that refuses every run, as 32-bit Windows and FreeBSD do),
`crates/engine/src/cmd/sketch_selection.rs` (`kinds_allow` is the lookup tests' only),
`crates/ui-egui/src/browser.rs` and `ref_images.rs` (the fork's functions in them follow
upstream's new signatures), and `apps/solidcraft/src/lib.rs` and `startup.rs` (the VR services
and fields). The headset app's `solidcore`, `mesh-convert` and `cadir` features (on by default)
and `crates/vr-ui`'s test dependency on `solidcraft-ui-egui/solidcore` turn on the kernel the
fork used to get unconditionally.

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
- 2026-12-30 (Section 3.64): two more lines, `jni` and `solidcraft-vr` in the headset app's own
  dependency list. No new package: both were in the file already.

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
- Since the file window (2026-12-19, Section 3.62; the file is `apps/solidcraft/src/lib.rs` since
  upstream moved `main.rs` there): `services()` fills the new `vr_files` field with its default,
  and the app's start gives it the places of this computer (`vr_file_places`: Documents, Desktop,
  Downloads, the home folder) and wraps the computer's file pickers with it
  (`vr_files::install`). **Desktop effect:** none without a VR session; with one open in the
  desktop's VR view, the app's file pickers are answered in the headset, not on the monitor.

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

**`crates/engine/src/lib.rs`** (2026-12-17): +3 / −1. Upstream activity: not counted.
- What: `MAX_UNDO` (the most undo steps kept, 200) is `pub`, with a doc comment.
- Why: a move the hand makes over many frames folds its frames into one undo step, and must
  make room first where the history is full (`undo_room` in `crates/ui-egui/src/vr_sketch_edit.rs`,
  Section 3.61).
- Invasiveness: a visibility change. Nothing behaves differently.
- To stop colliding: the desktop's own folded moves have the same fault (Section 3.61); a fix
  upstream would bring its own way of knowing the history is full.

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
- Since the file window (2026-12-19, Section 3.62; +6 lines, not in the count above): one more
  module line, `vr_files`, with its `#[cfg(test)]` module, and one more `Services` field,
  `vr_files` (the file pickers' requests while a VR session shows them, and the places the
  window offers). Empty by default: a host that gives it no places changes nothing.
- Since tools are called by their names (2026-12-31, Section 3.66; +1 line, not in the count
  above): one more module line, `vr_tool_call`.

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
- Uncommitted since 2026-12-16 (+50): a thread-local `ANGLE_ALIGN`, `pub fn
  set_angle_align(point, level)`, `pub(crate) fn angle_aligned`, and four lines at the top of `placed`
  that use it. While a point is set, the Line tool's line at a typed angle ends level or plumb
  with it (Section 3.49). Hook; only the headset sets the point, so the desktop places lines as
  before.
- Uncommitted since 2026-12-16 (+50): a thread-local `ANGLE_BOTH_WAYS`, `pub fn
  set_angle_both_ways(on)`, `fn both_ways`, `pub(crate) fn against_angle`, a `both` argument to
  `line_end` and the same allowance in `angle_aligned`. While set, a line at a typed angle runs
  either way along it (Section 3.50). Hook; only the headset sets it, so the desktop's line at a
  typed angle runs one way as before.
- Uncommitted since 2026-12-16 (one condition): `placed` no longer drops the pointer's snap for a
  locked "Sides" box (Section 3.57). **This one is not a hook: it changes the desktop too.** A
  polygon whose number of sides was typed now keeps the snap of its second click, where before it
  was placed at the snapped place without the snap's relation.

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
- Uncommitted since 2026-12-16 (+35): `pub(crate) fn preview_paths_whole`, the extra sketch
  tools' preview as paths (the curve the next point makes, else the straight run through the
  points placed to the pointer). Why: these tools paint their own preview in the window, so
  the headset had none for them (Section 3.47; caller `vr_point.rs`). Addition; the window's
  `preview` is untouched.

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
- Uncommitted since 2026-12-16 (+1 / −1): `preview_curve_paths` becomes `pub(crate)` (caller
  `sketch_tools::preview_paths_whole`, Section 3.47). Visibility only.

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
- **Tool ring**: in an open sketch, the drawing tools arranged around the right controller
  (the relations too until 2026-12-16, Section 3.51).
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
  - Tools sit on the tool ring; relations are on the right A (Sections 3.40, 3.51).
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
  (`pull_off.rs` in both crates). Since Section 3.63 it arms in an area on the head that can be
  seen and set.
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
- Since 2026-12-30 (Section 3.64) the build compiles the app's one Java class
  (`apps/solidcraft-headset/android/java`) with `javac --release 8` against the SDK's
  `android.jar` and turns it into `classes.dex` with the build tools' `d8`, packs that, builds
  the app with its `speech-system` feature and writes `android:hasCode="true"` into the packed
  manifest (the manifest in the repository keeps "false"). It needs a JDK (`JAVA_HOME`, the one
  `apksigner` uses), `lib/d8.jar` in the build tools and a platform of API 33 or later; with any
  of them missing it says so in one line and builds the package without the class, as before.
  Still no Gradle.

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
- The favourite's name lies on the laser instead of the sign at the controller (Section 3.20;
  since 2026-12-16 on the sketch, Section 3.45).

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

**Since 2026-12-30 (Section 3.64):** this recogniser is the second of two. The headset's own
on-device recogniser is tried first where the headset has one; this one hears where there is
none, where that one is switched off, and when it fails. Its code moved from `speech.rs` to
`apps/solidcraft-headset/src/speech/own.rs`, and its model is loaded when it is first needed.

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
  **Removed 2026-12-16 (uncommitted):** the owner liked the name on the sketch (Section 3.45)
  and asked for the one on the laser to go. Gone with it: `name_place`, `name_from`,
  `NamePlace`, the `LASER_NAME*` numbers and their four rows of the context menu, the gap cut
  in the laser under the name, the `TOOL_NAME` board slot and the test of its place.
  `Look::Name` stays (the relation row's name uses it).

Each of these is a live-tuned number and a row of the context menu's laser tools (Section 3.22):
the dashes' length, gap, distance from the tip, thickness and keeping their size end on; the
size of the figure and dashes; how far the figure turns with the controller; and the size of
Select's arrow head (until 2026-12-16 also the name on or off, its size, tilt and distance from
the dashes).

**Tested:** three tests in `laser_tip.rs` (the fade, the upright figure and its lean, a dash
for each tool of the kind).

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
`delete_preset`, `LAID_ARCS`, `ALL_ARC`, `icon_accent`), `arc_preset` in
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
- **The All preset's arc**: the common tools of every tab in twelve kinds of work (Section 3.67).
  Arranging a preset's arc offers every tab's tools, grouped by tab in the tool picker.
- **The tabs' arcs are laid out by use.** Each item of the row is one kind of work: below it more
  of the same, above it its close relative, the commoner nearer the row. A tool the tab offers
  that the layout does not name goes at the end of a column with room, so nothing is out of
  reach. At first only MODEL and SURFACE were laid out so, and in another order; since
  Section 3.67 every tab of a design is.
- **The tool picker is a room window.** It opens just in front of the arc (4 cm nearer than its
  nearest card, but no nearer the eyes than 25 cm), its bottom edge a little under the row's
  middle, facing the eyes. Before, it opened at eye level, 0.55 m from the head toward the arc.
  It has a window's bar and dots but no corners (Section 3.25): the bar carries it on the ray,
  Close closes it as B does, and More's "Move in front of me" puts it back in front of the arc.
  A press that misses those controls by up to 3.5 cm, or lands on the window's margin under its
  grid, closes nothing (`PICKER_BUFFER`). Its background is more opaque (`PICKER_FILL`, 0.9, was
  0.72).
- **Icons in their tools' colours**: Section 3.4.

**Tested:** `every_tabs_arc_is_laid_out_by_use_and_holds_every_tool` and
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
- What it would take is shown during the drag. On release it joins the selection. Since
  2026-12-16 a drag that takes nothing clears the selection (Section 3.51).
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

### 3.40 The relation row: relations on the sketch, moved to or said

**Files:** `crates/vr-ui/src/relation_row.rs` (new), `relations` and `Relation` in
`crates/vr/src/spoken.rs`, `offer`, `take_related`, `spoke`, `cancel`, `ready` and
`relation_command` in `crates/vr-ui/src/spoken_sizes.rs`, `relate_as` in
`crates/ui-egui/src/vr_sketch_draw.rs`, `SketchDraw::apply_named`, `relation_row`,
`mic_listens`, `said_until` and `RELATION_SAID_SECONDS` in `crates/vr-ui/src/lib.rs`,
`Look::Ground`'s `feather` and `ends`, `Look::RowMic` and `paint_feathered` in `sign.rs`, the
opening's number in the words of `apps/solidcraft-headset/src/speech.rs`, and
`assets/locales/pending/vr-relation-row.json`.

**What it does for the user**, in a sketch in control mode A, with a selection that fits a
relation:
- Holding the right A (0.12 s, `MIC_HOLD_SECONDS`) lays the relations the selection fits flat on
  the sketch: their 2D icons in a row through where the right laser meets its plane, with no box
  round each. This works with speech off too.
- A ground with soft, fading edges lies just above the laser's point (`ROW_LIFT`, 1.1 icon
  heights, so the pointer's end covers no icon) and goes with it along the row. The relation in
  its middle is lit: bigger, its name just over it (`ROW_NAME`, 0.95 icon heights above the
  row's line; it stood over the ground's top edge before, which the owner found too high).
- The ground is darkest in its middle and grows fainter toward its two ends (`ROW_ENDS`, 0.3 of
  the middle's darkness left near the ends), so the one lit stands on the darkest of it.
- The row opens on its middle. With speech on, the microphone stands there (`ROW_MIC`, a switch
  of the context menu, on out of the box; the owner's trial of 2026-12-16). Round it, or in the
  middle itself with no microphone, stand the relations from the one most often wanted of those
  that fit outwards, right and left in turn (`COMMON`: Horizontal/Vertical, Parallel,
  Perpendicular, Equal, Coincident, Tangent, Concentric, Midpoint, Collinear, Symmetry, Fix;
  the order is the owner's to change).
- The microphone in the row: while it is the one lit the microphone is open, its head's bars
  show the level, and the words being said stand where a relation's name would ("Listening"
  before any). A relation's name said applies it, a size said sets a dimension, as during the
  hold before. The laser moved off it closes the microphone and what was being said counts as
  nothing said (`SpokenSizes::cancel`); what was applied already stays. Back on it, it opens
  again. A let go on it applies nothing by pointing.
- Four looks, a row of the context menu (`ROW_LOOK`). Out of the box: the model blurred behind
  the row (`Row::blur_cards` hands the tool arc's blur, `arc_blur`, cards along the ground; it
  runs only while Preferences' "Blur the model behind the arc" is on and the model is near),
  darkened by a soft dark ground (`ROW_TINT`, 0.55 in its middle), the icons in the tab's green
  (`Look::InkIcon`'s `lighten`, `ROW_ICON_TINT`: 0, the green itself; a light shade of it was
  tried first, and the owner asked for the green back), the ones not lit a little fainter. The
  others: a white ground with dark icons, a dark
  ground with white icons, and a white ground with the icons in the tab's green as the ribbon
  draws them (the first version). The owner found the white ground too strong as it appears and
  green on green hard to read, and asked for the blurred, darkened one with green icons.
- While the row lies on the sketch, what the laser passes over under it is not lit.
- As the laser moves along the row the icons pass under it the other way, twice as fast as it
  moves (`ROW_GAIN`, the tool arc's way), with a tick at each.
- A let go applies the one lit. With the laser more than 1.5 places past either end of the row,
  or well off its line, none is lit and A let go applies nothing.
- With `ROW_MIC` off, the microphone is open during the whole hold (where speech is on), as it
  is in a hold with no row. A relation's name said
  applies it: "parallel", "perpendicular", "equal", "horizontal", "vertical", "coincident",
  "tangent", "fix", "midpoint", "concentric", "collinear", "symmetric", and a few other words
  for them (`RELATION_WORDS`). "Horizontal" and "vertical" force that way of the one
  Horizontal/Vertical relation.
- With `ROW_MIC` off: where a voice was heard during the hold (`SpokenSizes::spoke`: the
  microphone's level over the one that shows, 0.15 s without a break), the words decide and A
  let go applies no relation of its own. So a size or a relation said does not also apply the
  one that happened to be lit. With the microphone in the row the two never meet: on a relation
  the microphone is closed.
- After a relation said aloud the row shows what still fits, where it lies.
- Sizes said during the hold still set a dimension (Section 3.29).
- A tap of the right A is unchanged: the relation list at the laser (Section 3.27).

**How it is built:**
- The row is the hold's: `MicHold` opens it with the microphone. It is kept in the sketch's own
  coordinates, so it stays on the sketch if the model is moved. Icon size is `ROW_ICON` (0.05)
  per metre from the head; the ground is `ROW_GROUND` (5) places wide and `ROW_GROUND_ALPHA`
  (0.95) opaque; the icons further from the laser fade out. These, the look and the lift are
  rows of the context menu. The icons in one ink are `Look::InkIcon` (`icons::paint_ink`).
- The ground is one picture: a patch whose outer third fades to nothing all round and which
  grows fainter from its middle to its ends (`paint_feathered`, a mesh with the colour given at
  its points).
- The microphone's picture is the belt's (`paint_mic`), in the icons' ink, its level in 8 steps
  (`Look::RowMic`).
- Dropping what was being said: the recogniser's thread sends, with each reading, which opening
  of the microphone it was said in; `SpokenSizes::cancel` marks the openings so far as dropped,
  so the last reading of a closed microphone, which comes a moment later, is not taken either.
  `mic_listens` (the hold has the microphone listen now) is what opens the microphone, offers
  the relations to the words and shows in the Control layout view.
- Words: a name heard as it is written is applied while speech still goes on; one only near
  enough (one letter off in a word of five or six, two in a longer one, or split in two words)
  waits for the words to settle. Each relation is applied once in a hold. Only relations the
  selection fits are listened for.
- The last words are read after the microphone closes, so a name said just before A is let go
  is still applied for 1.5 s (`RELATION_SAID_SECONDS`).
- `vr.state` reports `relation_row`. The Control layout view has the context "Relations on the
  sketch".

**Tested:** `relations_are_read_from_their_names` (run, passes);
`the_laser_moved_along_the_row_goes_through_the_relations` (compiled, not yet run). Status: not
yet judged on a headset. A first version (2026-12-16) was a ring of tiles round the laser; the
owner asked for a row instead.

### 3.41 What was just selected shows as selected

**Files:** `SketchEdit::hushed`, `hush_on`, `hush_selection` and `SKETCH_SELECTED_COLOUR` in
`crates/vr-ui/src/sketch_edit.rs`.

**What it does for the user:** in an open sketch, an element selected while the laser or the
sphere is on it no longer keeps the hover's orange over it: it shows the selection's colour at
once, so it is seen to be taken. Once the laser or the sphere leaves it and comes back, the
orange is drawn again. The selection's colour is now a plain red (0xE61E1E, was 0xE0406A).

**Tested:** no test. Status: not yet judged on a headset.

### 3.42 Quick speak: the trigger held on a line or a dimension takes a size said

**Files:** `QUICK_SPEAK`, `SPEAK_AFTER`, `SketchEdit::speaks`, `waited`, `speaking` and the wait
in `SketchEdit::advance` in `crates/vr-ui/src/sketch_edit.rs`, `aim_on` in
`crates/vr-ui/src/spoken_sizes.rs`, `size_hold` in `crates/vr-ui/src/lib.rs`,
`State::quick_speak` in `crates/vr-ui/src/control_layout.rs`, and
`assets/locales/pending/vr-quick-speak.json`.

**What it does for the user**, in a sketch with the Select tool, where speech is on:
- The right trigger pressed on a line (any curve), a dimension's value or a dimension's lines,
  and held still for 0.4 s (`SPEAK_AFTER`; 0.115 s until the evening of 2026-12-16, which took
  nearly every press before the hand had begun to move, so that lines and dimensions' lines
  could hardly be dragged), opens the microphone, with a tick. A size said
  is then that dimension's value; on a curve it changes the curve's own dimension, or makes it
  where the curve has none. What is selected plays no part (`aim_on`).
- No relations are listened for and nothing is laid on the sketch: the relation row and its
  microphone are the right A's hold only (Section 3.40). The belt's circle shows the open
  microphone and the words, as for every open microphone.
- Moved first (past `DRAG_START` or `SCRUB_START` before the wait is up), the press drags
  the curve or changes the value by hand as before, and no microphone opens. Once the
  microphone is open the press moves nothing until let go, since a hand is not still while
  one speaks; but moved three times that distance with nothing said yet (`SPEAK_MOVED`), it
  is a move by hand after all: the microphone closes and the press drags.
- Let go: the microphone closes and the last words are read, so a size said just before is
  still taken. Where a voice was heard, the press selects nothing; held and let go in
  silence, it selects as a tap does.
- A switch of the context menu turns it off (`QUICK_SPEAK`), for when people talk near the
  headset and numbers are said; the wait is a row there too. The right A's hold still takes a
  size said on what the laser is on (Section 3.29).
- A dimension's value whose size is being said stands in the accent's colour.
- Pointing alone does it too, on a dimension's value only (`SPEAK_POINTED_AFTER`, 0.05 s with
  the laser or the sphere on it, nothing pressed; not on one that only measures): the
  microphone opens, the first size heard is the value, and the microphone closes then, or once
  nothing was heard for 2.5 s (`SPEAK_QUIET`). It opens again only once the pointer has left
  the value and come back. The pointer gone from the value, or a press on it, what was not
  read yet is nothing said (`SpokenSizes::cancel`). The same switch turns it off; both times
  are rows of the context menu.

**Tested:** no test. Status: not yet judged on a headset. The owner asked for the microphone
to open by pointing alone, took that back for the trigger held, and then asked for both, the
pointing with its own short wait, its 2.5 s of silence and one size a visit.

### 3.43 A dimension's value grows and shrinks with the model

**Files:** `TEXT_FOLLOW`, `TEXT_MOST`, `text_height`, `text_from` and `text_tall` in
`crates/vr-ui/src/sketch_edit.rs`.

**What it does for the user:** a dimension's value stood 12 mm tall in the room whatever the
model's size and however far away, so beside a model made bigger it looked smaller, and beside
one made smaller, bigger; the owner found that the wrong way round, and the values a bit small.
- It is half again as tall: 18 mm (`TEXT_HEIGHT`) up close.
- It grows with the distance from the head: beyond 0.6 m (`TEXT_NEAR`) in step with it, so it
  looks as big from anywhere further (to 6 times); nearer than that it keeps its 18 mm and is
  never smaller. The distance is the head's to the nearest value standing; the height is kept
  until the one wanted is 0.5 % off it (`TEXT_STEP`, live-tuned, a row of the context menu), so
  a head held still lays nothing out again. It was 6 % at first, and the owner saw the values
  jump from size to size while moving in and out (2026-12-16); at 0.5 % a step is not seen. At
  0 the dimensions are laid out every frame; what that costs has not been measured.
- It grows and shrinks with the model from the size the model has when the sketch opens, by the
  square root of the model's growth out of the box (`TEXT_FOLLOW` 0.5: a model twice as big, a
  value 1.4 times as tall), never more than 2.5 times its height nor less than three quarters
  of it. 0 is a height that does not follow the model, 1 as if written on the model.
- `TEXT_HEIGHT`, `TEXT_NEAR` and `TEXT_FOLLOW` are rows of the context menu. The dimension's
  lines and arrows are laid out for the value's height as before.

**Tested:** no test. Status: not yet judged on a headset. The starting size is taken when the
sketch opens, so the same model size can show values of different heights in two sketches
opened at different sizes.

### 3.44 In a sketch the left trigger adds to the selection; the left Y holds the Dimension tool

**Files:** `y_dimension`, `y_was` and `sketch_adds` in `crates/vr-ui/src/lib.rs`,
`Step::dimension_key`, `key` and `own_key` in `crates/vr-ui/src/sketch_edit.rs`,
`SketchDraw::adding` in `crates/vr-ui/src/sketch_draw.rs`, `State::trigger_adds` in
`crates/vr-ui/src/control_layout.rs`.

**What it does for the user**, in an open sketch in control mode A (the owner's wish of
2026-12-16):
- The left trigger held is the Shift of a click: what the right hand's press takes joins what
  is selected, and a click on nothing leaves the selection. The left grip still adds as well,
  and still moves, turns and scales the model.
- The left Y held is the Dimension tool, as the left trigger was: held from idle the right
  grip or laser picks for a dimension, let go the tool is put away.
- The left Y no longer accepts there: it does not finish the sketch nor keep a dimension being
  placed (the right A keeps it; the right B held still finishes the sketch). Y is still OK
  with a dialog or a question open, and X and Y still step through the tools while the right
  trigger holds a drawing.
- The left trigger keeps its other work: held while something is drawn or dragged it frees the
  snaps, pulled far it snaps to the grid, and in Trim it deletes. So a drag begun with the
  trigger held to add also snaps onto nothing of the sketch.
- Control mode B is as it was (its left trigger, the X after the swap, holds the Dimension
  tool; its Y accepts).
- The Control layout view shows it.

**Tested:** no test. Status: not yet judged on a headset.

### 3.45 Words on the sketch: the tool's name and what is said, where the eyes are

**Files:** `SURFACE_NAME*`, `SURFACE_SAID*`, `SKETCH_WORDS` and the `on_sketch` block in
`crates/vr-ui/src/lib.rs`, `Look::FadedName` and `paint_faded` in `crates/vr-ui/src/sign.rs`,
`name_fade` and `measure` in `crates/vr-ui/src/laser_tip.rs`, `Frame::hit` and `Frame::toward`
in `crates/vr-ui/src/relation_row.rs`, `assets/locales/pending/vr-surface-words.json`.

**What it does for the user** (the owner, 2026-12-16: the user does not look down at the
controller, so what shows there moves up to where they look), in an open sketch with the right
laser on its plane:
- The name of the tool just picked lies on the sketch too, in the middle over the tool's
  figure at the laser's end, flat on the plane and read from the head. It shows as long as the
  name on the laser did (1.5 s from the switch of tools) and fades out over its last 0.4 s.
  The name on the laser stayed beside it for the trial; the owner liked the one on the sketch
  and had the laser's removed the same day (Section 3.20). With the laser off the sketch's
  plane no name shows: the tool's figure at the laser's end and the dashes still tell the tool.
- What is said to the right hand (a refusal, a conflict, what was done or heard) lies on the
  sketch over the laser's point, above the tool's name, and no longer at the controller. With
  the laser off the sketch's plane, or outside a sketch, it is at the controller as before;
  what is said to the left hand is at its controller.
- Both follow the laser's point, are drawn over everything, and are sized by the tool figure's
  measure (which grows with the distance). Each has a switch, a size and a height over the
  pointer on the context menu.

**Tested:** no test. Status: not yet judged on a headset.

### 3.46 A polygon's number of sides on the left stick

**Files:** `SIDES*`, `sides_in_hand`, `sides_step` and `keep_sides` in
`crates/vr-ui/src/sketch_draw.rs`, the left stick's branch and `State.sides` in
`crates/vr-ui/src/lib.rs`, `has_sides` and `sides` in `crates/ui-egui/src/vr_sketch_draw.rs`,
the draw tool's rows in `crates/vr-ui/src/control_layout.rs`,
`assets/locales/pending/vr-polygon-sides.json`.

**What it does for the user** (asked for by the owner, 2026-12-16), with a polygon tool in hand
(inscribed, circumscribed or by its edge):
- The left stick pushed up gives the polygon one side more, pushed down one fewer, a step a
  push, from 3 to 200. The number is said on the sketch ("8 sides", where the right hand's
  words go), and a polygon under way changes at once.
- The number stays: every polygon drawn afterwards has it, and so does another polygon tool
  picked with the right stick's up and down. It starts at SolidCraft's six and is kept while
  the app runs (not saved).
- A number of sides said into the microphone for a polygon under way becomes the number in
  hand.
- The stick's left and right still undo and redo. Up and down do nothing for the polygon while
  the stick is something else's: scrolling a window, the grid's level (the left trigger pulled
  for the grid in control mode A; in control mode B, a shape under way).

**How:** the number goes into the shape's own "Sides" box (`vr_sketch_draw::set_size`), the one
the desktop's typed value uses, when the shape begins and when the stick changes it; so the
preview and the polygon made are SolidCraft's own.

**Tested:** no test. Status: not yet judged on a headset.

### 3.47 The live shape of the spline, ellipse, conic and three-point slot tools

**Files:** `preview` in `crates/ui-egui/src/vr_point.rs`, `preview_paths_whole` in
`crates/ui-egui/src/sketch_tools.rs`, `preview_curve_paths` in `crates/ui-egui/src/tools.rs`
(Section 2).

**What was wrong** (reported by the owner, 2026-12-16: no live spline or ellipse while drawing,
the shape only seen once made): the tools the ring took on 2026-12-07 (`vr_sketch_draw::EXTRA`:
midpoint line, tangent arc, three slots, the splines, ellipse, conic) are SolidCraft's "extra"
sketch tools, which paint their own preview in the window. The headset's preview
(`vr_point::preview`) returned nothing for that kind of tool, so nothing was drawn until the
shape was in the sketch (a spline: only when B ends it).

**What it does now:** the headset draws for them what the window draws: the curve the next
point makes (the spline through the points so far and the pointer, the ellipse or conic being
sized, the slot), and before there is a curve the straight run through the points placed to
the pointer. One colour: a control-point spline's control polygon is not drawn.

**Tested:** no test. Status: not yet judged on a headset.

### 3.48 The Select tool's reach, as a faint circle on the sketch

**Files:** `reach_ring`, `SELECT_RING*` and `REACH_VERTICES` in `crates/vr-ui/src/laser_tip.rs`,
`select_ring` in the scene and `SELECT_REACH_METRES` in `crates/vr-ui/src/lib.rs`, four rows of
the context menu's laser tools (`crates/vr-ui/src/context_menu.rs`),
`assets/locales/pending/vr-select-ring.json`.

**What it does for the user** (asked for by the owner, 2026-12-16: the Select tool lights a
sketch element without pointing straight at it, and the border of that should be seen): with
the Select tool in hand in an open sketch (and while the left Y holds the Dimension tool, which
picks with the same pointer), a thin, faint white circle lies on the sketch round where the
right laser meets its plane. Its radius is the tool's own reach (`SELECT_REACH_METRES`, 5.6 mm
in the room, whatever the model's scale): a point or a curve inside the circle is what the tool
is on. It is not drawn while the hand is on the belt or a window, or drags something of the
sketch.

Not inside the circle's rule: a dimension's value is picked a further 8 mm out
(`sketch_edit::TEXT_REACH`), and a relation's glyph by the laser itself.

Live-tuned, on the context menu's laser tools: the circle on or off, its opacity (0.06), its
line's width (0.3 of the laser's, never over a tenth of the radius), the reach itself (a row
it did not have before), and how long what is lit is kept (`sketch_edit::SELECT_HOLD`).

**After the owner's first look (2026-12-16, same day):**
- The circle's line is thinner (0.5 of the laser's width became 0.3), and after a second look
  fainter (opacity 0.25 became 0.12) and drawn before the tool's arrow head, which was under it.
- What the laser was on stayed lit past the circle: the pick kept it to 1.5 times its reach
  (`vr_point::HOLD`, the grab sphere's rule against a hand's shake). The Select tool's laser now
  lets go at its reach itself (`SELECT_HOLD` 1, `Signs::hold` in
  `crates/ui-egui/src/vr_sketch_edit.rs`), so what is lit is inside the circle. The grab sphere
  keeps its 1.5.
- The owner asked for the tool's reach to be about 30 % smaller, "the selection, highlighting,
  interaction, snapping": the pick's reach 10 mm became 7 mm, and the snaps of a drag with the
  tool, which are angles seen from the head, went down by the same share
  (`DRAG_SNAP_POINT_DEGREES` 1.5° to 1.05°, `DRAG_SNAP_CURVE_DEGREES` 1° to 0.7°,
  `ORIGIN_SNAP_DEGREES` 1.5° to 1.05°). The drawing tools' own snaps
  (`sketch_draw::SNAP_POINT_DEGREES`, `SNAP_CURVE_DEGREES`) are as they were.
- Third look: "even fainter and 20% smaller". Opacity 0.12 became 0.06; the reach 7 mm became
  5.6 mm, and the drag's snaps went down by the same share again (0.84°, 0.56°, origin 0.84°).

**Tested:** no test. Status: not yet judged on a headset.

### 3.49 A line at a set angle ends lined up with the point the laser snaps onto

**Files:** `angle_aligned`, `set_angle_align` and the top of `placed` in
`crates/ui-egui/src/sketch_dims.rs` (Section 2), `align_angle` and `angle_aligned` in
`crates/ui-egui/src/vr_sketch_draw.rs`, `ANGLE_ALIGN`, the end of `follow` and the guides in
`crates/vr-ui/src/sketch_draw.rs`, a row of the context menu,
`assets/locales/pending/vr-angle-align.json`.

**What it does for the user** (the owner's idea, 2026-12-16): drawing a line with the Line tool
whose angle is set (said: "minus ninety degrees") and whose length is not, the line keeps that
angle; with the laser snapped onto a point elsewhere (an end, a corner, a middle, a centre, the
origin, a crossing, a model corner), the line now ends level or plumb with that point: where
the line crosses the horizontal or the vertical through the point, the nearer of the two (a
line straight down has only the horizontal's, so it stops at the point's height). Before, it
ended as far from its start as the pointer was. A thin guide runs from the point to the line's
end (the guides' pink, with their tick), and the press puts the end there.

Not then: with a length set too (it says where the line ends); with the laser on a place along
a curve (which slides with the pointer); when the point is behind the line's start (the line
goes on as before). Nothing ties the end to the point: the line is made with its angle's
dimension only, as a point "lined up" ties nothing. A switch on the context menu turns it off.

**The left stick chooses the way** (asked for the same day): with such a line under way (angle
set, length not), the left stick pushed up or down makes it end the other way with the point,
plumb with it where it was level and level where it was plumb, said on the sketch ("Lined up
horizontally" for level, "Lined up vertically" for plumb). The choice holds until the shape
ends; before any push the nearer end is taken. A line straight up, down or across can line up
only one way and keeps it. `SketchDraw::align_toggle` and `align_level` hold the choice, and
`set_angle_align` carries it as its second value; the Control layout view has the two stick
rows (control mode A, where the left stick is free while a shape is drawn).

**Tested:** no test. Status: not yet judged on a headset.

### 3.50 A line at a set angle runs either way (2026-12-16)

**Asked for:** "I still want to be able to go in the opposite direction ... that it's not
constrained to the positive version of that direction."

**Before:** a set angle gave the line one direction from its start (30° ran up to the right
only), as long as the laser was far from the start, wherever the laser was.

**Now (headset only):** the line runs to the side of its start the laser is on, and with no
length set it ends at the laser's foot on that line (the nearest place on it), so the end
slides through the start without a jump. With a length set too, the laser's side chooses the
direction. The point alignment of 3.49 follows: a point behind the start is lined up with too.

**The dimension:** the sketch's angle dimension of one line is the signed angle of its start to
end direction (`ConstraintKind::LineAngle`), so a line drawn against a typed 30° and
dimensioned 30° would be turned round when placed. Such a line is therefore sent with the
angle of the way it runs: the typed expression less 180° (more, for a negative angle), kept as
an expression (`30 - 180 deg`), which reads as -150°. An angle typed as `name = expression`
defines a parameter of that value and so keeps to the one way.

**Files:** `set_angle_both_ways`, `both_ways`, `against_angle`, `line_end` and `angle_aligned`
in `crates/ui-egui/src/sketch_dims.rs`; one line in `draw` in `crates/ui-egui/src/tools.rs`
(Section 2); `angle_both_ways` in `crates/ui-egui/src/vr_sketch_draw.rs`; `ANGLE_BOTH_WAYS`
and its line in `step` in `crates/vr-ui/src/sketch_draw.rs`; a switch on the context menu
(`vr.context_angle_both_ways` in `assets/locales/pending/vr-angle-align.json`).

**Tested:** no test (a test of `against_angle`'s expression through `sketch.draw.dimensioned`
is owed at the next milestone). Status: not yet judged on a headset.

### 3.51 The tool ring lists no relations; a drag that takes nothing clears the selection (2026-12-16)

**Asked for:** "I selected multiple elements. What comes up is a relations selections menu on
my right-hand controller ... I would like to get rid of that because it's been superseded by
the A button pop-up menu. ... when I've selected items and I click outside of those items into
empty space ... it doesn't deselect, and I want it to deselect."

**The ring.** Until now, a selection that fits a relation turned the tool ring over the right
stick from the drawing tools to the relations (the stick's left and right picking one, an "A"
mark beside the one in front, its name on the ring's label). That is gone: the ring lists the
drawing tools whatever is selected, the right stick's left and right pick the kind of shape
and its up and down the way of drawing it. Relations stay the right A's: held, the row on the
sketch (Section 3.40); tapped, the list at the laser where more than one fits, the one that
fits applied where it is one (Section 3.27). Removed from `crates/vr-ui/src/sketch_draw.rs`:
`relation_carousel`, `relation_named`, the relation half of `flick`, the fields `relating`,
`relating_since`, `offered`, `picked_relation`, `Carousel::relating`, `CarouselShown::hint`,
`HINT_HEIGHT`, `HINT_AT`; `SketchDraw::relating` stays as "relations are on offer". The
Control layout view lost the two stick rows; strings `vr.does_relation` and
`vr.relation_apply_hint` removed.

**The selection.** A click on empty sketch with Select already cleared the selection, but only
while the laser moved under 1 cm on the sketch during the press (`TRIM_DRAG_METRES`); past
that the press was a drag, whose box or line took nothing and left the selection as it was.
The ring was not the cause. Now a drag that takes nothing clears the selection as the click
does (`SketchDraw::unselect_missed`), and keeps it while the left trigger (the key that adds
to the selection, Section 3.44) is held. A drag that takes something still adds to what is
selected.

**Tested:** the ring's test rewritten (compiled, not run). Status: not yet judged on a
headset.

### 3.52 A double press on a curve selects its whole shape or chain (2026-12-16)

**Asked for:** "would it be possible to double click on a line and it selects the chain. so if
its a square it selects all 4 sides, even if another square is connecting then if i click one
of the selected elements i want to drag it to a new location if it is not held or constrained
by sketch relations."

**What it does:** a curve tapped alone (the Select tool's trigger, or the right grip) a second
time within `DOUBLE_TAP_SECONDS` (0.5 s; context menu, 0 = off) takes its whole outline in
place of the selection, or added to it with the key that adds held:
- the closed shape the curve bounds: its outer loop's curves (a square's four sides), so a
  second square joined to it at a corner stays out; a curve between two shapes takes the one
  the pointer is in, else the one of fewer curves;
- bounding no closed shape, every curve joined to it end to end, as the window's double-click
  does (`Sketch::chain`).
Curves only (no points), as the window selects them. The first tap does what a tap always did
(selects the curve, or takes it out).

**Dragging the selection** needed nothing new: a press on something selected, moved past
`DRAG_START`, drags everything selected together as the window's drag does, as far as the
sketch's relations and dimensions let it (the `joins` rule where `SketchEdit::step` starts a
drag).

**Files:** `chain` in `crates/ui-egui/src/vr_sketch_edit.rs` (a fork file); `DOUBLE_TAP_SECONDS`,
the fields `clock` and `tapped` and the start of `release`'s tap in
`crates/vr-ui/src/sketch_edit.rs`; a row on the context menu (`vr.context_double_tap` in
`assets/locales/pending/vr-select-ring.json`). The Control layout view has no row for it: its
table has presses, holds and drags, no double press.

**Tested:** no test. Status: not yet judged on a headset.

### 3.53 Normal/Construction among the relations (2026-12-16)

**Asked for:** "can you also add to the relations menu the ability to convert to construction
lines".

**What it does:** with a curve of the sketch selected, the relations on offer (the row on the
sketch the right A's hold lays out, Section 3.40; the list at the laser, Section 3.27) end
with SolidCraft's own Normal/Construction (`sketch.construction`, its icon and name), the
row's outermost item. Applied, the selected curves switch together, as the window's command
switches them: to construction geometry unless all of them are already, then back to normal;
one undo step, the selection kept, "Construction" or "Normal" said. Unlike a relation it
stays on offer afterwards, to switch them back. Points selected with the curves are left as
they are. Said aloud while the row listens: "construction" (`spoken::Relation::Construction`).

**Files:** `CONSTRUCTION`, `OFFERED`, `construct` and the end of `relations` in
`crates/ui-egui/src/vr_sketch_draw.rs` (a fork file; `RELATIONS` itself is unchanged, as its
test compares it with the A-menu's stock); the start of `apply` in
`crates/vr-ui/src/sketch_draw.rs`; `ICONS` in `relation_popup.rs` and `relation_row.rs`, and
`COMMON` in the latter; the variant and its words in `crates/vr/src/spoken.rs`, its command in
`spoken_sizes.rs`; `vr.made_construction` and `vr.made_normal` in
`assets/locales/pending/vr-sketch-draw.json`.

**Tested:** no test. Status: not yet judged on a headset.

### 3.54 The right B deletes the dimension whose value the pointer rests on (2026-12-16)

**Asked for:** "if i am hovering over a dimension number entry area and it is in quick speak
mode i still want to push b to delete it".

**Before:** B deleted what the Select tool's laser was on only with nothing selected and
only as a tap: with anything selected a tap cleared the selection and a hold deleted the
selection (Section 3.31), and with nothing selected a press past `BACK_HOLD_SECONDS` was the
left Y (it finishes the sketch). Nothing in quick speak itself stopped B; which of these the
owner met was not seen.

**Now:** while the pointer (the laser or the sphere) rests on a dimension's value with nothing
pressed, B is B as it goes down and deletes that dimension at once, tapped or held, whatever
is selected and whether or not the microphone listens for its size
(`SketchEdit::on_value`, `delete_pointed`, the new step in `SketchEdit::back`; `on_value` in
the frame's `held` in `crates/vr-ui/src/lib.rs`; `State::on_value` in the Control layout
view). A dimension that is itself selected takes the selection with it, as before
(`vr_sketch_edit::delete`). Everything else about B is unchanged.

**Tested:** no test. Status: not yet judged on a headset.

### 3.56 The left trigger's grid threshold is felt (2026-12-16)

**Asked for:** "on the left hand trigger for snapping off and then grid snapping. that
threshold, can we do a short left hand vibration for crossing that threshold".

In an open sketch in control mode A the left trigger held short of `SNAP_GRID_PULL` (0.6)
snaps nothing and past it snaps to the grid (Section 3.34). Crossing it now pulses the left
controller: `Pulse::GRAB` (0.5 for 30 ms) into the grid's snapping, `Pulse::TICK` (0.3 for
10 ms) out of it, which is at 85 % of the threshold so the two do not chatter. One block
where `grid_pull` is set in `crates/vr-ui/src/lib.rs`.

**Tested:** no test. Status: not yet judged on a headset.

### 3.55 The circle stands left of the Line on the tool ring (2026-12-16)

**Asked for:** "in the sketch tools can we put the circle on the left of the line tool".

`vr_sketch_draw::FAMILIES` has the circles last, which round past the ends is left of the
Line: Circle, Line, Rectangle side by side, then Arc, Slot, Polygon, Spline, Ellipse. Nothing
saved goes by a kind's place (the favourite tools are kept by name).

**Tested:** no test; two of the ring's tests in `crates/vr-ui/src/sketch_draw.rs` assert the
old order (`the_carousel_shows_what_the_stick_can_pick` and the one that flicks from the
rectangle to the circle) and are owed an update at the next milestone. Status: not yet judged
on a headset.

### 3.57 Five fixes from the code review (2026-12-16)

A review by reading (no test was run) found these; each is a small change.

- **A line against its typed angle from a snapped start turned round when placed** (Section
  3.50). `against_angle` read the line's two points from the command's `points`, where a click
  that snapped onto a point is that point's id and not a place; it found no place, left the
  typed angle as it was, and the placed line took the angle's own way. It now reads the tool's
  last two `pts` (the places clicked) and no longer takes the command's params.
- **Every polygon's second point lost its snap** (Section 3.46). The headset writes the "Sides"
  box as a polygon begins (`keep_sides`), a written box is locked, and `sketch_dims::placed`
  dropped the snap for any locked box. `placed` now leaves the Sides box out (Section 2: this
  changes the desktop too).
- **Dimension values were sized by the first dimension in the sketch's order** (Section 3.43),
  not the one nearest the head: `SketchEdit::step` took `near.first()`, and `near` is in the
  sketch's order. It now takes the least distance among them.
- **The right A let go could apply a relation that was never shown** (Section 3.40). A row with
  no microphone opens with the commonest relation lit; with the laser off the sketch's plane the
  row lies nowhere, yet `Row::choice` returned that relation. `choice` is now none until the row
  lies on the sketch.
- **Messages to the right hand moved onto the sketch while it pointed at a window** (Section
  3.45). `on_sketch` in `Vr::step` asked only whether the laser's line meets the sketch's plane
  (up to 50 m on); it is now none unless the hand is the sketch's (`sketch_free`). The tool's
  name on the sketch follows the same rule, so a tool picked while the hand is on a window is
  named nowhere.

**Files:** `against_angle` and `placed` in `crates/ui-egui/src/sketch_dims.rs`, its call in
`crates/ui-egui/src/tools.rs` (Section 2); `SketchEdit::step` in `crates/vr-ui/src/sketch_edit.rs`;
`Row::choice` and one test line in `crates/vr-ui/src/relation_row.rs`; `on_sketch` in
`crates/vr-ui/src/lib.rs`.

**Tested:** compiled; no test run. Status: not yet judged on a headset.

### 3.58 Code nothing uses taken out (2026-12-17)

The review (Section 3.57) listed what nothing calls any more; the owner asked for it to be
deleted. About 250 lines of code, 60 of tests and 75 of strings went. Nothing a user sees
changes, except one checkbox (last item).

- **Bridge (`crates/ui-egui/src/vr_*.rs`):** `vr_sketch_edit::delete_selected_relations`,
  `vr_tools::feature_dialog_open`, `vr_point::DEGREES_PER_POINT`, `vr_pick`'s `ActsOn`,
  `acted_on` and `targets` (with their tests), `vr_options::inputs_shown`.
- **`crates/vr`:** the tool arc's "+" offers at a row's ends, which the tool picker replaced
  (`tool_arc::add_picked`, `Entry::Offer`, `Cell::Offer`, `Editor.extended`); the tool ring's
  older row layout (`sketch_draw::carousel_spot`, `along`, `ROW_*`, `PEEK_*`, `carousel_frame`,
  `RING_DOT_ASLEEP`, `ring_dot_asleep`); `tool_picker::Grid.tab_rows`.
- **`crates/vr-ui`:** `sign::Look::Panel`, `Handle` and `Lock`; the belt's undo and redo
  (`belt::Group::Edit`, `belt::Act::Undo`, `belt::Act::Redo`, `State.can_undo`, `can_redo`: the
  belt has had no such buttons since the left stick took undo and redo, whose own `Act::Undo` and
  `Act::Redo` in `lib.rs` are another enum and stay); `TOOL_SIGN_LIFT`; a time argument nothing
  read in `picks_variants`, `apply_relation`, `apply_named` and `apply_picked`; an unused
  parameter of `belt_refusal`.
- **Strings no code names:** eight keys in `vr-pick.json` (each in its eight languages),
  `vr.does_apply_relation`, `vr.arc_preset_removed`, `prefs.vr.quick_tools` and its hint.
- **Favourite tools** (Section 3.16, hidden since `FAVOURITE_TOOLS` is 0): its checkbox in
  Preferences is gone, since it switched nothing. The setting's field (`VrSettings::quick_tools`,
  so saved settings still read) and the feature's own code (`quick_tools.rs`) stay.
- Added on the way: `vr.state` reports the sketch pick list (`sketch_pick`).

**Tested:** compiled, tests included (`cargo check --tests` on the three crates); no test run.

### 3.59 A map of the VR code for agents (2026-12-17)

So that an agent asked for a change finds the code by name, without reading its way there.

- **`crates/vr-ui/AGENTS.md`** (loaded through `crates/vr-ui/CLAUDE.md` when a file in that
  folder is opened): the rules of working here, a table from what the user does in the headset
  to the files and the names to grep, how the layers talk, and the names that mislead.
- **Stage markers in `Vr::step`:** sixty `// STAGE: <name>` lines, one where each stage of the
  frame begins. `grep -n "STAGE:" crates/vr-ui/src/lib.rs` lists the frame's order with today's
  line numbers.
- **`.claude/rules/vr-start.md`** (always loaded, a few lines: where the map is) and
  **`.claude/rules/vr-code.md`** (loaded when a bridge file, `crates/vr`, `crates/xr` or the
  headset app is opened: the rules of those layers).
- **Recipes as skills** under `crates/vr-ui/.claude/skills/`: `vr-build-install` (with its
  scripts: `check.sh`, `build-install.sh`, and `check-map.py`, which lists every name and file
  of the map that the code no longer has), `vr-add-setting`, `vr-change-binding`,
  `vr-add-string`.
- **Two agent definitions** in `.claude/agents/`: `vr-coder` (makes one change, compile-checks
  it) and `vr-reviewer` (reads and reports, changes nothing).
- A machine's own paths (the build folder, the device) are read from `.claude/vr-local.sh`,
  which Git ignores; `vr-local.example.sh` beside the scripts shows what it holds.

Upstream's own router (the root `AGENTS.md`) is unchanged; `cargo xtask skills` looks at none
of these files.

### 3.60 Five costs of a frame cut, each behind a switch (2026-12-17)

The review's five costliest findings, by reading. Each change has a switch that puts the old
behaviour back on a worn headset (`tune.json`, Section 3.22), so its gain can be measured.

- **The grab sphere on finished sketches** (nothing open). `vr_sketch_draw::sketch_touched`
  sampled every curve of every shown sketch on every frame. The sketches' lines are now made
  once per design as it is (kept in `TOUCHED`, keyed on the world shown, the session's uid and
  revision and the open sketch), each with its box, and a sketch whose box the sphere does not
  reach is not looked at. (A value changed by the trigger in an open sketch moves the revision
  on every frame, so there they are still made on each: not worse than before, not better.) Switch: `solidcraft_vr_ui::sketch_edit::KEEP_TOUCHED_SKETCHES`.
- **A window under a resting pointer.** The Browser's window and Options redrew their whole
  egui pass on every frame a laser rested on them, since a hand is never quite still. Two
  limits now. A hovering pointer is told to the window at most `panel::HOVER_HZ` times a second
  (30; the context menu's Windows page has the row; 0 is every frame). And it is not told at all
  while the ray stays within `panel::HOVER_STILL` points (3; `tune.json` only so far; 0 is off)
  of where it was last told. The first limit alone saved nothing when measured (below): egui
  asks for one more pass straight after every pass that got a pointer move, so each telling
  costs two passes, and at 90 frames a second two frames of three still redrew. The second was
  added for that and is not measured yet. A press first tells where the ray is now, so it lands
  where it points; a held pointer (a drag, a scroll) is told every frame as before.
- **Model snapping through a drag.** `ModelSnaps::refresh` was keyed on the session's revision,
  which goes up on every frame of a drag, so every face of every shown body was gone through
  again on each. It is now keyed on what it is made from: the sketch, its plane, and each shown
  body's record (`ModelKey`). Switch: `solidcraft_vr_ui::sketch_edit::KEEP_MODEL_SNAPS`.
- **Dimensions and glyphs laid out again on every frame of a zoom**, and on a few millimetres of
  head travel from further off: the layout is made for a size in the design's units, which is
  the size in the room over the model's scale. It is now kept until the size wanted is
  `sketch_edit::LAYOUT_STEP` (8 %) off the one it was made for; the values and glyphs are still
  drawn at their size in the room on every frame, so only where they stand is up to that share
  off. The context menu's dimension rows have it; 0 is as before. `vr_sketch_edit::points_shown`
  no longer searches the sketch's points once for every point (flags by the point's place).
- **Relations through a drag.** `SketchDraw` found the relations the selection fits again on
  every frame of a drag, up to four times a frame, and nothing offers them until the drag ends
  (a relation asked for during one is applied after it, on a list found again then). They are
  now kept through it (`SketchDraw::hold_relations`, told by `Vr::step` from `SketchEdit::live`).
  Switch: `solidcraft_vr_ui::sketch_draw::RELATIONS_REST`.

**Files:** `sketch_touched`, `TouchedSketch`, `ModelKey`, `ModelSnaps::refresh` in
`crates/ui-egui/src/vr_sketch_draw.rs`; `points_shown` in `crates/ui-egui/src/vr_sketch_edit.rs`;
`Panel::point`, `Panel::press`, `HOVER_HZ`, `HOVER_STILL` in `crates/vr-ui/src/panel.rs`; `LAYOUT_STEP`,
`layout_size` and the two switches' readers in `crates/vr-ui/src/sketch_edit.rs`;
`hold_relations`, `relations_current` in `crates/vr-ui/src/sketch_draw.rs`; two rows in
`crates/vr-ui/src/context_menu.rs`; strings in `assets/locales/pending/vr-frame-cost.json`.

**Tested:** compiled; no test run.

**Measured** on the Quest at 90 frames a second (11.1 ms a frame), 2064 x 2208 an eye, with the
build of 2026-12-17 00:54: all of the above but `HOVER_STILL`. The hands were scripted over the
control channel (`vr.hands`); each state is one whole 30 s frame report (`vr.state`, `frames`),
the two ways taken in turn, twice. The design: a plate with 36 holes and six finished sketches
of 40 circles each; then an open sketch on its top face with nine rectangles, 18 dimensions and
the holes' projected edges. The number is the report's `headset` part (controllers, `Vr::step`,
both eyes drawn), median, in ms.

| What the hands do | New way | Old way (by its switch) | Gain |
|---|---|---|---|
| Grab sphere held among the finished sketches | 3.49, 3.42 | 5.45, 5.47 | about 2.0 |
| Laser resting on the Browser's window, with a hand's tremor: `HOVER_HZ` 30 against 0 | 7.10, 7.11 | 7.08, 7.07 | none |
| Zooming the open sketch with both grips: `LAYOUT_STEP` 8 % against 0 | 3.87, 3.82 | 4.13, 4.14 | about 0.3 |
| Dragging a rectangle's corner, snapping on: model snaps kept | 7.52, 7.50 | 8.62 | about 1.1 |
| The same drag: relations kept | 7.52, 7.50 | 7.63 | about 0.1 |

The same tremor with the laser on nothing is 3.82, so a laser on a window costs about 3.3 ms a
frame, and the limit on tellings a second took none of it off. `points_shown` was not measured
on its own.

**Found by it, not fixed:** through a drag in the open sketch the hidden window's own pass
(`logic_and_ui` in the report: `app.logic` and `app.ui`, in `Host::pass`) takes about 20 ms a
frame, against 1.0 to 1.6 otherwise, and the headset draws 33 frames a second for as long as the
drag lasts. Not one of the five, and the cause is not found. One report each with a part of the
sketch's display off (`sketch.options`): all shown 20.1 ms, no profile regions 18.4, no
projected curves 20.7; dimensions, relations and points were not reached.

### 3.61 A drag is one undo step with the undo history full (2026-12-17)

Found while a drag was measured (Section 3.60): one drag of five seconds left more than 160 undo steps.

A move the hand makes over many frames (a drag of sketch geometry, a dimension moved, a value
changed by the hand, the text of a dimension being placed) runs a command on every frame, and
after each one the undo history is cut back (`undo.truncate(depth + 1)`) so that only the
move's first step stays. The history keeps 200 steps (`MAX_UNDO`) and drops its oldest for each
one more. Once it is full, a frame's command adds a step and drops the oldest, the length is
what it was, and the cut takes nothing off: every frame stays as a step of its own, and a real
older step is lost for each. After some 200 steps in one session, a drag had to be undone one
frame at a time.

`undo_room`, called before each such command, drops the oldest step itself where the history is
full and takes the move's own place (`depth`) down with it. The command's step is then added
without pushing anything out, and the cut takes it off as before. A move costs a full history
its two oldest steps at most. `place_to` and `write` now take their move's place by `&mut`.

Not fixed: the desktop's own folded moves in upstream's files (`viewport.rs`, `dim_view.rs`,
`sketch3d.rs`, `sketch_text_handles.rs`, `toolbar.rs`, `browser.rs`, `params_dialog.rs`) cut
back the same way and, by reading, have the same fault (not tried on the desktop). The headset
calls none of them. That is upstream's to fix.

**Files:** `undo_room`, `drag_to`, `drag_end`, `place_to`, `write`, `put_text` in
`crates/ui-egui/src/vr_sketch_edit.rs`; their callers in `crates/vr-ui/src/sketch_edit.rs`;
`MAX_UNDO` in `crates/engine/src/lib.rs` (Section 2.2).

**Tested:** `a_drag_is_one_undo_step_with_the_undo_history_full` in
`crates/ui-egui/src/vr_sketch_edit_tests.rs`, written and not yet compiled or run. The fix
itself is compiled (the VR crates' check) and not yet tried on a headset. What was seen on the
headset before it: with the history full, one drag took more than 160 undos to take back; with 35 to 38
steps in the history, each drag was one step.

### 3.62 A file window in the room: Open, Save As…, Export… (2026-12-19)

The headset had no file picker: Save wrote into the designs folder under an automatic name, the
belt's Open listed the newest designs as bubbles, and every other command that asks for a file
(Insert Mesh, an export, a folder setting's Browse, a plugin field's Browse) did nothing in the
headset. Now SolidCraft's own file pickers are answered in a window in the room.

- **The window** (`crates/ui-egui/src/vr_files.rs`, drawn in the Options window as a page of its
  own, `Pages::files`): the places on the left (the designs, the exports, the pictures and, on a
  headset, the designs the app kept among its own files before the shared folder took them; on a
  computer Documents, Desktop, Downloads and the home folder), the folder shown with Up and
  Refresh, its folders and then its files, newest first with their size and age, only the kinds
  of file the command asked for (chips at the foot switch to the others it offers, then All
  files). Open: a file pressed is chosen, pressed again (or Open) it is opened; several files are
  chosen one by one where the command takes several (Insert Mesh). A folder: Choose this folder.
  Save: the name, prefilled with the name the command offers (a design never saved: the name the
  belt's Save would give it), the extension or a chip for each where it may be saved as several,
  a keyboard of digits, letters, `-`, `_`, space, a case key, a backspace and Clear (each key
  grows under the ray in 0.1 s), and Save (Replace where the name is there already). A name no
  file may have is refused with the reason. Cancel and the window's Close dot answer that nothing
  was chosen.
- **How it answers** (`vr_files::install`): the host gives `Services::vr_files` its places and
  the window wraps the app's pickers (`pick_open`, `pick_open_many`, `pick_file`, `pick_files`,
  `pick_folder`, `pick_folders`, `pick_save`). While a VR session runs, each returns a future
  that waits for the window (`Waiting`); otherwise the host's own picker, where it has one, is
  used (`Shared::set_active`, called by `Vr::frame`). One request at a time, as the desktop's
  dialogs: a new one cancels one still waiting, and one the app drops is let go of. The app's
  code waits for the answer as it waits for a native dialog (`file_picker`), so every command
  that asks for a file works unchanged.
- **Where it stands** (`Options::stand`): a request opens the window where it was closed, and a
  request made by the belt (Open, Save As…, an export, `Belt::asked_files`) puts it in front of
  the belt, toward the belt from the head. Answered, the window is what it was before: closed, or
  open where it stood. The context menu still shows over it.
- **Browsing is confined** to the places' folders on a headset (an app reaches its own files and
  its shared folder; the rest of the storage is not tried). On a computer it goes anywhere, as
  the computer's own dialogs do. A folder is read when the window opens on it, moves to another
  folder or kind of file, and on Refresh, never on a frame of its own, at most 2,000 entries.
- **The belt's File group** (`belt.rs`): Save (unchanged: a design never saved is saved at once
  into the designs folder under an automatic name, now through `vr_files::save_quick`), Save
  As… (the window; refused while moved parts are not captured, as Save is), Export… (lists STEP,
  STL, 3MF, OBJ, GLB, IGES, Rhino and OpenUSD in place of File's items; each runs the desktop's
  own File › Export of it, `toolbar::FileAction::Export`, the window then asking where, starting
  in the shared `exports` folder, made at the first start as `designs` and `pictures` are), Close,
  Picture (unchanged), Reference view, and Open, which opens the window on the designs in place
  of the bubble list of the newest designs (`belt_list_designs`, `belt::design_files`,
  `Act::OpenFile` and the string `vr.belt_no_designs` are gone: the window lists the same designs,
  newest first, with every other place and folder). The design chosen opens as before
  (`open_path_answered`), the hand that took Open saying how it goes.
- **What the hand says:** a design saved through the window is watched as the question's save is
  (`save_wait`): saved, or why not. Any other file (an export) is watched until it is written
  (`FileWait`, `file_news`: the file is there and newer than the choice, looked for every 0.25 s
  once the app has finished with files), then "{name} is saved in {folder}", or the status line's
  reason with the refusal buzz; given up silently after five minutes.
- **STL and 3MF from the belt** are written at the standard mesh quality, without the desktop's
  mesh dialog (which would open in the hidden window). STL and 3MF asked for elsewhere (the
  command search's `file.export_stl`) still open that dialog.
- **A spoken name later:** `vr_files::set_name` sets the name typed in a Save that shows; nothing
  calls it yet.

**Files:** `crates/ui-egui/src/vr_files.rs` (new), `vr_files_tests.rs` (new),
`crates/ui-egui/src/vr_options.rs` (`Pages::files`, `show_files`, `close_files`),
`crates/vr-ui/src/options.rs` (`files_for`, `before_files`, `summon_files`),
`crates/vr-ui/src/panel.rs` (`Panel::again`), `crates/vr-ui/src/belt.rs` (`Act::SaveAs`,
`Act::Export`, `Act::ExportAs`, `EXPORTS`, `Belt::exports`, `Belt::asked_files`,
`Belt::middle`), `crates/vr-ui/src/lib.rs` (`belt_ask_files`, `belt_save_as`, `belt_export`,
`belt_opened`, `FileWait`, `file_news`, the file window's news in the belt state stage),
`apps/solidcraft-headset/src/storage.rs` (`Dirs::exports`, `Dirs::file_places`,
`shared_exports`; `save_path` gone), `apps/solidcraft-headset/src/host.rs` (`services`), the
desktop app (Section 2.1), `crates/ui-egui/src/lib.rs` (Section 2.5), strings in
`assets/locales/pending/vr-files.json` (English only: the other languages are owed).

**Tested:** `crates/ui-egui/src/vr_files_tests.rs` (listing, kinds, names, confinement, where a
request starts, a request answered, cancelled, replaced and dropped, the pickers routed by the
session, the quick save, the keyboard typing a name and saving, Open by a second press and
Cancel); `belt_open_asks_the_file_window_and_the_design_chosen_there_opens` and
`a_file_chosen_to_save_is_news_once_written_or_refused` in `crates/vr-ui/src/lib.rs`;
`files_of_a_kind_are_listed_from_both_folders_newest_first` in `belt.rs`;
`the_file_window_offers_the_designs_first_then_the_exports_and_pictures` in the headset's
`host_tests.rs`. All compiled (`cargo check --tests` of `solidcraft-vr`, `solidcraft-vr-ui`,
`solidcraft-ui-egui`, `solidcraft-headset` and `solidcraft`); none run yet (the run was stopped
at the end of the session). No headset build yet; not tried on a headset.

### 3.63 Passthrough by taking the glasses off: an area on the head, and a little headset that shows it (2026-12-21)

Asked for: the real room turned on and off as glasses are taken off, by an area beside the head
(a ball whose place and size can be changed) that a hand closes on and pulls out of, and a very
simple headset model in front of the user, with that area on it and a dot for each controller,
to see and try it with. It is meant for the user's other applications too, so the gesture itself
knows nothing of this app.

The gesture there was (Section 3.12) armed on the right grip anywhere within 0.30 m of the head
and counted 0.12 m farther away: two constants nobody could see or change in the headset.

- **The area** (`crates/vr/src/pull_off.rs`, `Zone`): a ball fixed to the head, its middle given
  from the middle of the eyes in the head's own directions (`Head::of` makes the frame from the
  two eyes; `Head::local`), 0.115 m to the hand's side, 0.015 m below, 0.055 m forward, 0.065 m in
  radius (the numbers the user set on the headset, 2026-12-21; the first build had 0.14, 0, 0.03
  and 0.10, with a pull of 0.06).
  The left hand's is the right's mirrored (`BOTH_HANDS`, on).
- **The gesture** (`PullOff::step`): the button going on with the hand inside its area arms it
  (the hand holding and touching nothing, the other hand not grabbing something of its own); it
  counts once the hand is more than the radius and `PULL` (0.015 m) from the area's middle; let
  go before, or the other hand's grab, gives it up. Both hands may take hold, in one frame or
  one after the other: the first to pull out counts, once, and the other is spent with it. The
  button is the grip, the trigger or either (`BUTTON`, the grip; the trigger is the one the
  control mode gives, so in mode B the lower button). A free hand coming into the area is felt,
  very lightly (`FEEL_ZONE`, `ENTERED`), with 15 mm of give at the edge (`LEAVE`).
- **In the frame** (`crates/vr-ui/src/pull_off.rs`): `step` runs it for both hands in the
  stage it had (before anything else reads the controllers), `Gesture::read` is the part with
  no session in it, `hand_holds` is `right_holds` for either hand. A button the gesture holds
  reads let go to the rest of the frame.
- **The little headset** (`crates/vr/src/headset_mini.rs`): the head's surroundings made small,
  a point `p` of the room drawn at `stand + (p − head) × size` (0.35). It stands 0.45 m in front
  of the head the way it faces, level, 0.14 m below the eyes, and eases back there as the head
  turns (`Stand`). The model is made in code: a visor with three dark marks, a face pad, a strap
  round the back and one over the top. Each hand's area and the ball its pull counts at are
  glass balls (clear in the middle, darker toward the silhouette); a dot stands where each hand
  is. The area is lit in the VR accent with a hand in it, more when held, and flashes for 0.45 s
  as the room changes. At most 7,200 vertices, only while it shows.
- **How it is drawn** (`crates/vr-ui/src/lib.rs`): its triangles go last into the marks' buffer
  (`MARK_VERTICES` grew by `headset_mini::MAX_VERTICES`) and are drawn after everything but the
  lasers, by two new pipelines on the marks' shader (`vs_mark_near`: the depth squeezed into the
  nearest hundredth, so it is in front of the model and the windows while its own parts still
  hide one another): `marks_near` for the solid triangles, writing depth, then
  `marks_near_glass` for the see-through ones, writing none.
- **Where it shows and is set** (`context_menu.rs`, `Context::Headset`, "Headset gesture"): the
  little headset shows while the settings menu is on that page (`on_headset`), or always with
  `MINI_STAYS`. The page opens from the menu's list, or by the menu button with the right hand
  in its area (`Around::at_head`). Its rows: `solidcraft_vr::pull_off::ZONE_SIDE`, `ZONE_UP`,
  `ZONE_FORWARD`, `ZONE_RADIUS`, `PULL`, `BUTTON`, `BOTH_HANDS`, `FEEL_ZONE`, and
  `solidcraft_vr::headset_mini::MINI_SCALE`, `MINI_AHEAD`, `MINI_BELOW`, `MINI_STAYS`.
- **Control layout** (`control_layout.rs`): "Beside the headset + grip (or trigger): pull out:
  show or hide the room", for the hands that have an area (`State::headset_hands`,
  `headset_grip`, `headset_trigger`), not for a hand whose ray is on a window.
- **`vr.state`**: `pull_off` is now `button`, `both_hands`, `area` (`side_m`, `up_m`,
  `forward_m`, `radius_m`, `pull_m`), `hands` (left first: `state`, `inside`, `away_m`,
  `holds_button`) and `little_headset`. `armed_at_m`, `distance_m`, `holds_grip` and `reach_m`
  are gone.

**Changed for the user:** the grip no longer arms anywhere within 0.30 m of the head, only in
the area; the left hand takes part; a tick is felt on coming into the area.

**Files:** `crates/vr/src/pull_off.rs` (rewritten), `crates/vr/src/headset_mini.rs` (new),
`crates/vr/src/lib.rs`, `crates/vr-ui/src/pull_off.rs` (rewritten),
`crates/vr-ui/src/context_menu.rs`, `crates/vr-ui/src/control_layout.rs`,
`crates/vr-ui/src/lib.rs`, strings in `assets/locales/pending/vr-pull-off.json` (English only:
the other languages are owed), `docs/vr.md`. No file outside the fork's own.

**Tested:** the compile check and the headset build (no warnings), installed on the headset
2026-12-21. Run: the 17 tests of `solidcraft_vr::pull_off` and `solidcraft_vr::headset_mini`
(the gesture's rules, the head's frame, the little headset's triangles, their winding and
count, hostile numbers), and in `solidcraft-vr-ui` the 5 of `pull_off`, the 4 of
`control_layout` (with the new `the_pull_the_headset_off_gestures_uses`),
`every_row_names_a_tuned_number_once_and_starts_in_its_range` and
`the_belt_and_the_windows_move_from_the_start_with_the_other_ray_on_the_model`: all pass. No
other test was run. **On the headset:** the user tried it on 2026-12-21, set the area and the pull
there, and asked for those numbers as the defaults; the tests above were run again with them.
What else they found (the tracking beside the headset, how the little headset looks) is not
written down yet.

### 3.64 The headset's own speech recogniser first, the app's own behind it (2026-12-30)

Asked for: Meta now has a speech-to-text of its own on the headset. Find how to bring it into
the app's speech well, and where it cannot be used, fall back to the recogniser the app had
(Section 3.18). The owner's other headset app uses it already and was the guide for how it
behaves; this app's code is its own.

**What Meta's recogniser is.** No Meta SDK and nothing in OpenXR: Android's standard
`android.speech.SpeechRecognizer`, which Horizon OS implements from version 210. It has two
doors. The ordinary one may send the sound to a server when the headset is online. The other,
`createOnDeviceSpeechRecognizer`, is documented not to: this app uses that one only, after
`isOnDeviceRecognitionAvailable` said yes. It is English only, gives live text while one
speaks, and runs one session on the whole headset at a time. It takes the microphone itself
unless it is handed the sound, which this app does (below).
Android hands its events to a Java interface, so a native app needs one small Java class.

- **Which recogniser hears** (`apps/solidcraft-headset/src/speech.rs`, `ears::run`): chosen anew
  at each opening of the microphone. The headset's own where the headset has it, it is wanted
  (`SYSTEM_SPEECH`, on) and it did not give up lately; else the app's own. When the headset's
  gives up while the microphone is still held, the app's own opens for the rest of that hold.
  After a give-up the app's own stands in for `SYSTEM_RETRY_SECONDS` (60 s), twice as long with
  each give-up in a row, an hour at most (`LONGEST_WAIT`); one opening that ends well resets it.
  Where no recogniser of the app's own can hear (no model on the headset, the usual case off a
  development headset), there is no such wait: the headset's is tried again at the next
  opening. The frames see no difference: the same `Speech` (the words so far, whether they are
  settled, which opening, the level).
- **The microphone is the app's** (`apps/solidcraft-headset/src/speech/microphone.rs`, the
  capture that was in `own.rs`, now for both recognisers). Left to open the microphone itself,
  the service plays a sound of its own each time it takes the microphone and each time it lets
  go (the owner, on the first try: "i dont like the open and close noise"; the log of that try
  shows the service adding a sound source of its own twice per opening, and none in any
  session that was fed a file). Android's interface has no switch for it. So the app opens the
  microphone as it always did, brings its sound to the one rate the service takes
  (`system_speech::ToRate`: a low-pass, then 16 kHz, piece by piece) and hands it over through
  the service's own way in for sound that is not the microphone's (`System::hand_over`, the
  Java class's `feed`, a pipe). What comes while a session starts, or between two, is kept
  (1.5 s at most) and handed to the next, so the first word is not cut. The microphone closes
  when the service is told to stop; silence is handed over until the last words are there.
  `SYSTEM_OWN_MICROPHONE` (on) switches it; off, or where the app's microphone does not open,
  the service opens the microphone itself, sounds and all. `SYSTEM_MICROPHONE_GAIN` (1) hands
  the sound over louder or quieter.
- **Openings in a row.** The headset's recogniser hears only once a session
  starts, and its last words come a moment after the close. So an opening that was closed again
  before the thread got to it is passed over (nobody heard it: the pointer swept over several
  values), and with the microphone wanted again the last words of the opening before are waited
  for 0.6 s after its close at most (`HURRY`), then what was shown is settled.
- **The rules** (`crates/vr/src/system_speech.rs`, no Android in it): `parse` reads the Java
  class's lines as events; `Talk` carries one opening over as many of the service's sessions as
  it takes. What the service does, as the other app measured it on Horizon OS 210 and as this
  one did with recordings (below), and what `Talk` does about it:
  - over a pause (0.2 to 0.5 s after the last word) the session goes on but the service forgets
    the words (its text empties, and its final text is only what came after): the words are
    settled when the text empties;
  - a session ends by itself (after 60 s, or in silence): the next follows while the microphone
    is held; "no match" and "speech timeout" are silence, no failure;
  - a session that ends after such a pause, or in silence, mostly ends with words nobody said
    ("Hey, Meta.", "N.", "Hi."), never shown as live words before: a final text counts only
    after live words of its own piece (`Guard`, `SYSTEM_NEED_LIVE`, on);
  - the live words come about a second behind the voice, so a size said and let go at once has
    none: its final text (what was said, some 0.1 s after the stop) looks like a made-up one.
    A final text that holds what the app acts on counts without live words (`meant`: a size as
    `spoken::sizes` reads one, in digits or words, or a relation's name as it is written). The
    cost that is left: another short word in a hold of under about a second may be left out
    with the made-up ones (since Section 3.66 it counts as a tool's name while the tool arc
    listens for one). `SYSTEM_VOICE_DB` lets any such text count when the service's own
    level reached a set loudness; it is off (100 dB), the service having given no level;
  - the end of the last word is still on its way when the button comes up: the service is told
    to stop 0.15 s after (`TAIL`); with no final text 5 s after, what was shown last is kept;
  - three failures in a row, a missing permission, a missing language, or no event of the
    service 4 s after a session's start (`SIGN_WITHIN`): it gives up (`Talk::is_hopeless`). An
    error that comes after the microphone was asked to close is not counted (a click stops a
    session before the service is ready);
  - the events carry no session's number: the Java class writes "started" as it starts a
    session, and what comes before that is dropped as the session before's. A session that
    failed is cancelled before the next one starts, so the service does not refuse that as busy.
  `tidy` takes the full stop and the like off a text's end and keeps a decimal point. The words
  are read as sizes by the rules there were (`spoken.rs`), which read digits and number words.
- **The Java class** (`apps/solidcraft-headset/android/java/…/OnDeviceSpeech.java`, the app's
  only one): makes the on-device recogniser, posts every call to the main thread as Android
  asks, and queues the listener's events as lines the speech thread takes (`poll`). It asks for
  dictation or search style (`SYSTEM_FREE_FORM`, dictation) and can tell the service the app's
  own words (`SYSTEM_OWN_WORDS`, off: untried). It never asks for the ordinary recogniser.
- **Its native end** (`apps/solidcraft-headset/src/speech/system.rs`): finds the class through
  the activity's class loader, calls it over JNI (the crate `jni`, which the activity crate
  brings anyway), steps `Talk` every 20 ms while the headset's recogniser has the microphone,
  and writes one line for each opening to the log (the words in a development build, only
  their length in the store's). A Java exception is caught there and is a failed call, no
  crash.
- **The app's own recogniser** (`apps/solidcraft-headset/src/speech/own.rs`): the code of
  Section 3.18, moved, behaving as before. Its model is loaded at the start only where it is
  the only one; else while the thread idles, once it is the one that will hear next (the
  headset's switched off, or given up); else when it is first needed (some seconds, during
  which the microphone's sound gathers and nothing is lost).
- **The level** the belt's microphone shows: with the app's microphone it is that
  microphone's own, as it was before this entry (the loudness of the voice, at once). Only
  where the service has the microphone is it the service's: Android lets it give a level in
  decibels on its own scale; `system_speech::level` puts that between the frames' "none" and
  "full" (`SYSTEM_LEVEL_QUIET_DB` 0.5, `SYSTEM_LEVEL_LOUD_DB` 8: on the owner's first try a
  quiet room read 0.0 and a voice up to 5.7), and gives no level at all at the quiet end and
  below, since the frames take any level over their least as a voice (`SpokenSizes::spoke`,
  which keeps a held trigger from dragging). Fed a test file the service gives no level (not
  one reading in over 160 sessions), so there live words that grew are a voice: for 0.5 s
  after each the level is a set one (`WORDS_LEVEL`, `WORDS_LEVEL_SECONDS` in `system.rs`).
  Asked to close, and between two sessions, the level is none.
- **In the frames** (`crates/vr-ui/src/spoken_sizes.rs`): what the microphone was opened on
  (`aim`) now belongs to its opening (`aim_from`, `aim_before`). The headset's recogniser gives
  its last words up to 0.6 s after the close; with the microphone opened again on another
  dimension by then, those words changed that one. They are the first one's now.
- **The permission:** with the headset's recogniser there and no microphone permission yet, the
  app has the headset ask its own question at the start (`OnDeviceSpeech.ask`). Before, the
  permission could only be given over adb or in the headset's settings.
- **The settings menu** (`context_menu.rs`, with the quick-speak rows): "Speech: the headset's
  own recogniser first (off: the app's own)", "…silent microphone (off: it opens it itself,
  with its sounds)", "…how loud it gets the microphone (times)", "…drop words it never showed
  while you spoke", "…write as dictation (off: as a search)", "…tell it this app's words". Each
  takes effect at the next opening of the microphone.
- **Test files in place of the microphone** (`apps/solidcraft-headset/src/speech/clips.rs`,
  never in the store's package): `.wav` files (one channel, 16 bit, 16 kHz: the service takes
  nothing else) pushed to `files/speech/input` are heard at the app's start by the headset's
  recogniser, handed over at the pace of speech by the same code that hands the microphone's
  sound over (Android's `EXTRA_AUDIO_SOURCE`), and read by the app's own; a line each in
  the log and in `input/heard.tsv` (the words, what the guard left out, the timing, the levels),
  and every event of the service with its time in `input/events.tsv`. The "button" comes up
  0.5 s after each file's end, or as many seconds as `input/hold.txt` says. The microphone
  stays closed. The folder is not read again while `heard.tsv` is in it. The app must stay in
  front for it: Android counts a session as a use of the microphone even when it is fed a
  file, and refuses that to an app that is not the one in front (error 9, "insufficient
  permissions"). An unworn headset in a dim room loses tracking, the boundary's dialog comes
  in front, and every file after it fails so: for such a run the boundary is paused over adb
  (`setprop debug.oculus.guardian_pause 1`) and set back after.
- **The build** (`xtask/src/headset.rs`, Section 3.13): compiles the class, packs it as
  `classes.dex`, turns on the app's new `speech-system` feature and writes
  `android:hasCode="true"` into the packed manifest; without a JDK the package is built without
  the class and behaves as before. The two features can be built alone: a package with only the
  headset's recogniser needs no libraries and no model (it has the microphone's crate, `cpal`,
  which `speech-system` now brings too).
- **The manifest:** `<queries>` names `android.speech.RecognitionService` (without it the app
  cannot see the service); the comment on `RECORD_AUDIO` says who reads the sound now.

**Measured** (2026-12-30, a Quest 3 on Horizon OS 210, recordings in the microphone's place
through the test-file mode above; synthetic voices, no real one):

- The class loads and finds the recogniser in 24 ms. A session is ready 10 to 50 ms after its
  start and tells "speech began" at 0.41 s whatever the sound. The first live words come 0.7
  to 1.4 s after the start (1.0 s on average, a lone short word last) and are written anew as
  they grow ("One." → "One and." → "1 1/2." → "1 1/2 inches.").
- The button up right after the words (0.05 and 0.25 s after the file's end): the final text
  is the words, 25 to 200 ms after the stop, also where no live words were shown yet. 64
  recordings so; each came out word for word as it did with the button up later.
- The button up 0.5 s after the words: the service has paused and forgotten them by then, and
  the final text was made up in 77 of 94 such sessions ("N." or "Hey, Meta."), as it was in
  all six silent ones ("Hey, Meta.", "Hey.", "Hi."). None got through, and the words shown
  before were kept.
- Right shapes drawn from its words (30 recordings of the 24 test phrases, through the ignored
  test `spoken_sizes_simulation`): 28, and 28 from the app's own recogniser on the same
  files. Its two misses: "radius ten six sides" as "Radius 106 sides", "fifty millimetres at
  thirty degrees" as "15 millimeters at 30°" (the app's own heard fifteen too).
- 64 more recordings (thousands, decimals, parts of one, feet, degrees, lone numbers, the
  relations' names, two command sentences; two voices): 63 written right, a lone "eight" in
  one voice never heard. The lone numbers and the relations' names fed again with the button
  up at once: the same.
- How it writes: digits ("33 by 20", "1200 millimeters", "0.5", ".25 inches", "2 1/4 inches",
  "45°", "Minus 5"), no thousands comma; a number under ten that starts the text as a word
  ("Five", "Two inches by 4 inches", "Three quarters of an inch"); "width" as "With"; a
  capital first, a full stop last; "Extrude" and "plane" right, where the app's own writes
  EXTREWED and PLAIN. The size reader took all of it as it was (lines added to its tests).
- No level reading and no confidence in any session.
- The owner's first try with the microphone (the service still opening it itself; seven
  openings in the log): "it works better"; the service's level came then, 0.0 dB in a quiet
  room and up to 5.7 with a voice; and the service added a sound source of its own twice an
  opening, fourteen in all: the noise at every opening and close.
- After that, with the sound handed over by the app (`feed`): the 41 recordings of two of the
  runs above again, word for word the same, the same made-up texts left out, no sound source
  added by the service, no piece dropped.

**Tested:** on the PC the 13 tests of the rules (one for `ToRate`: a tone at 48, 44.1 and
16 kHz, whole and in pieces), the size reader's tests, one in `spoken_sizes.rs`, one in
`xtask`, the settings menu's guard; the app compiles with each combination of its speech
features. On the headset what is above. Not tried by anybody yet: the app's microphone handed
to the service with a real voice (the capture is the one the app's own recogniser always
used; the hand-over was tried with recordings only), whether its loudness suits the service
(`SYSTEM_MICROPHONE_GAIN`), the permission question, the app's own recogniser taking over in
the middle of a hold, the settings rows. The full test suite and the lints were not run.

**Changed for the user:** on a headset with Horizon OS 210 or later the words come from Meta's
recogniser: they show about a second after they are said, sizes are written in digits, and
there is no model to wait for. A size said and let go at once lands a moment after the
release without having been shown. The microphone opens and closes without a sound, and the
belt's microphone moves with the voice as before. On any other headset, with the first row
off, or when Meta's fails: as before. What is said is still read on the headset. It now passes through a part of the
headset's own system, whose records the app cannot see; the app itself sends it nowhere and
keeps none of it.

**Files:** `crates/vr/src/system_speech.rs` (new), `crates/vr/src/lib.rs`,
`crates/vr/src/spoken.rs` (test lines only),
`apps/solidcraft-headset/src/speech.rs` (rewritten), `apps/solidcraft-headset/src/speech/`
(new: `system.rs`, `own.rs`, `microphone.rs`, `clips.rs`, and `no_system.rs`, `no_own.rs` for
a build without one of the two), `apps/solidcraft-headset/android/java/` (new: the class),
`apps/solidcraft-headset/android/AndroidManifest.xml`, `apps/solidcraft-headset/Cargo.toml`,
`apps/solidcraft-headset/src/android.rs`, `apps/solidcraft-headset/src/lib.rs`,
`xtask/src/headset.rs`, `crates/vr-ui/src/context_menu.rs`, `crates/vr-ui/src/spoken_sizes.rs`,
strings in
`assets/locales/pending/vr-system-speech.json` (English only: the other languages are owed),
`crates/vr-ui/AGENTS.md`, `docs/vr.md`. Of upstream's own files only `Cargo.lock` (two lines,
Section 2). Where this is behind upstream's rules: Section 5, item 15.

### 3.65 The 3D tool icons redrawn (2026-12-31)

Asked for: review every 3D model of the menus' icons and redraw them "to make logical sense in
3D", with some freedom to redesign what works better in 3D, the 2D icons as the reference; the
depth of an icon's space need not be filled, since it is read from the front. Then: put the
new ones in and take the old ones out.

**What changed.** Of the 375 icons, 349 are redrawn and 26 kept (the six the owner had approved
among them). A redrawn icon is the thing itself in space: parts rest on, pass through or hold
each other, there is no tile behind it, and marks that only point something out (arrows,
dimension lines, dashes) are slim and lie in the plane of what they point at. Some signs
changed outright where the old one said little in 3D: a spirit level and a plumb bob for
Horizontal and Vertical, a pin on a base for Fix, a drilled block cut in half for Section, a
faceted ball with its net for the mesh tools. `assets/Icons-3D/sculpted/review.md` has the
verdict on every icon.

**The set.** 882 GLB parts and `icons.json`: the same 414 ids with the same aliases, so no
code and no icon assignment changed. 109 part files of the old set are gone (an icon has other
colour parts now), 100 are new. 28 to 1,492 triangles an icon, 291,500 in all (the old set:
230,356), in 10.1 MB (the old: 14.6 MB). The app's reader (`crates/vr/src/icon_models.rs`)
reads all 414 ids of it, none left out, each of unit size about its middle.

**Taken out of the folder:** the old exports and Blender sources, the old per-icon pictures,
review sheets and review workbook, the all-icons Blender grid, the gallery page and the
reports that measured the old models (`glb-audit.json`, `mesh-report.json`,
`native-audit.json`, `latest-five.png`). `catalog.json` and `aliases.json` stay: they are the
table of ids and families (the sizes and triangle counts in `catalog.json` are the old set's).

**Not done:** the scripts that draw the models are not in the repository yet (they read the
old set from this folder and must be changed first). The attribution rows cover every file of
the folder as it is now; `cargo xtask assets` was not run.

**Tested:** the set read by the app's reader on the PC (a scratch program calling `load`). The
one test that reads the set bounds an icon's triangles at 1,500 now (was 1,440) and was not
run. Not yet seen in the headset by anybody.

**Changed for the user:** every menu that shows 3D icons (the tool arc, the tool picker, the
tool ring, the tool in hand) shows the new models.

**Files:** `assets/Icons-3D/sculpted/` (`exports/`, `source/`, `review/`, `review.md`,
`validation.json`, `README.md`, `attribution-rows.md`; files removed as above),
`attribution/pending/sculpted-vr-tool-icons.md`, `crates/vr/src/icon_models.rs` (a test's
bound and a comment).

### 3.66 A tool called by its name, and a value said to a tool's handle (2026-12-31)

Asked for: say a tool's name while the tool arc is held open, and that tool opens with a card
that shows its 3D icon and says what it does; and with a tool running, point at one of its
handles, hold A, say a value, and the handle takes it.

**A tool called by its name.** Outside a sketch, the right A held opens the tool arc as before.
After 0.12 s of holding (`CALL_AFTER`) the microphone opens too. Say "extrude", "open the fillet
tool" or "what does draft do": the arc closes, the tool starts as if it had been taken from the
arc (what the hand was on when the arc opened is selected first), and a card opens: the tool's 3D
icon, its name, and up to five lines of its help. A tool that cannot start is not started, and
its card gives the reason.

- *The card is never in the way.* It stands 6 cm over where the arc's row was (`CARD_LIFT`), in
  the row's own plane, so clear of the ray that called it, and it takes no ray: what is behind it
  is pointed at and pressed through it. A Select press with the ray not on it closes it and does
  its ordinary work; "close" closes it (and the arc) and starts nothing; it goes by itself 4 s
  after its tool has ended.

- *The names* (`vr_tool_call::callable`) are those of the tools the arc can offer
  (`arc_catalog`, 373 with an empty design): their labels in the app's language, each side of a
  slash, and a short table of other English words (`OTHER_WORDS`: "round" for Fillet). Commands
  the arc does not offer (Undo, Save, the views, the select commands) cannot be called. Of
  several tools with one name: one that can start, then one on the open arc, then the one whose
  own name it is.
- *Words to a name* (`crates/vr/src/tool_words.rs`, rules only, no model), in this order: the
  name with what is said around it; the same without word endings; the same with what
  recognisers are known to mishear put right (below); several words that sound all but the same
  as a name; a name of two words or more among at most two other words for each of its own; the
  name that sounds nearest, if it is near and clearly nearer than the next (`sounding`). A name
  of *one* word counts only by itself or with what is said around names (`BEFORE`, `AFTER`,
  `LITTLE`, to which "add", "draw" and "too", as "tool" is often heard, were added), or after
  another name taken back ("the extrude, no, revolve"): "cut it out", "no point" and "hold the
  line" start nothing. Only the first of these ways acts while speech goes on, and a name that
  begins a longer one ("point") waits; the rest wait for the pause. A name said after a pause
  counts though talk came before it.
- *What recognisers mishear* (`crates/vr/src/misheard.rs`), asked for by the owner: "Fill it" is
  Fillet, "Taurus" Torus, "Play a long path" Plane Along Path. A table of data, 91 words and 35
  whole names, from the measured mishearings the voice tests' `make_mishearings.py` counts into
  `mishearings-words.tsv` and `mishearings-phrases.tsv`: every row the headset's own recogniser
  made, and of the others those seen in two files or more. A row can be added with no other
  change. Left out: words people say while they think ("well" for Weld, "oh" for ball, "second"
  for Thicken: a pause after one would start a tool), small words and numbers, what is already
  another tool's name as heard ("a line" for Align, "make point" for Midpoint, "lips" for
  Ellipse), and what was heard for two tools. The table is used only where
  a name and what is said around it is all that was heard: among other words "hang on a second"
  and "hold on" would start tools. A test holds every row against the app's own names.
- *One short word* ("plane", "ball", "arc") often comes from the headset's recogniser as a
  final text it never showed while it was said, as do the words it makes up in silence ("N." 124
  times in 624 recordings), and its guard (Section 3.64, `SYSTEM_NEED_LIVE`) left both out. Now
  such a text is handed on marked as doubted (`spoken::Trust`, in place of the channel's settled
  or not), except the ones known to be made up (`MADE_UP`). Where sizes or relations are
  listened for it is still nothing said; the tool arc takes it only where it is exactly a tool's
  name, another word for one, "close", or a row of the table above (`Names::read_surely`). The
  settings row's words say so.
- *"Access" is Axis, a choice the owner can reverse.* Three of four voices' "axis" came from the
  headset's recogniser as "Access", the short name of Accessibility Analysis. While tool names
  are listened for, that tool no longer answers to the short name (`vr_tool_call::NOT_CALLED`),
  only to "Accessibility Analysis", and "access" is a row of the table above for Axis. To
  reverse it, take the line out of `NOT_CALLED` and the row out of `misheard.rs`.
- *The button let go in the middle of a name*: with no voice heard, letting go takes the item
  under the hand at once, as ever. With one, the arc closes and the words decide, whether the
  hand moved or not. The wait ends as soon as the recogniser is done with what it had heard (the
  speech thread then sends an empty settled text), or after 1.5 s at most (`CALL_SAID_SECONDS`).
  If no tool was named, the item that was under the hand starts after all, unless something else
  goes on by then (`Left`); if there was none, "No tool's name heard" stands where the row was.

**A value said to a handle.** With a tool running and the right ray on one of its handles (an
arrow or an outline), A held longer than 0.3 s (`VALUE_HOLD_SECONDS`, its own time, not the
sketch's microphone hold) opens the microphone: "thirty five", "minus one degree". The value is
written into the tool's field as if typed, in the field's own unit where the words name none. A
let go sooner stays OK. The same hold works with the ray on a number of the tools window, where
"Change numbers by moving the hand" is on (not on an empty field, and not in the Options window).
A size of the wrong kind (degrees for a distance) and a field that holds a formula are refused,
with the words the sketch's dimensions use. "mil" and "mill" are millimetres now, everywhere a
size is said.

- *It shows that it listens*: a long soft pulse (`LISTENS`) that is not the confirm's click, and
  "Say a value" over the place the ray was on, then the words as they are heard (`VoiceLine`).
- *The last size said in a hold wins* (`spoken::last_size`): "make this one fifty" is 50, "ten,
  no, twelve" is 12. The sketch's dimensions and curves follow the same rule, so a size said a
  second time in one hold now replaces the first there too.
- *"Radius" and "diameter"* said with the size are converted where the field is known to hold the
  other one: "diameter twenty" on a radius writes 10. It is known only from the last word of the
  field's own label in the dialog, "Radius", "Diameter" or "Ø" (`vr_handles::Round`): the
  fillet's radius, Cylinder, Sphere, Cone, Coil, Torus, Pipe, Hole with its counterbore and
  countersink, bend radii, thread, pulley and spline sizes. Not known, and so written as said: a
  fillet by chord length, "Distance", and labels shown in another language than English.
- *Nothing else loses its A*: the hold is not taken while the Browser menu is open, while the
  unsaved-changes question stands, while A deletes, or while the arc, the section plane or a
  number held in the hand has it.
- *The microphone closes* when A is let go, and also when the tool is cancelled or ends, or
  another starts, with A still held; the hold then does nothing until A goes up. It stays open
  while the ray drifts off the handle.

**The microphone and the headset coming off.** `Vr::hush` closes it, wherever it was opened from,
as soon as the session stops being shown or ends (`let_go`, `shut_down`) and at each place where
`Vr::step` leaves early with the session kept (no graphics device yet, no frame to draw).

**Control mode B** swaps the right trigger and the right A: there the right trigger does what A
does above, and A is Select.

**Switches** (the headset's settings, under the relations' group): `tool_call::ARC_LISTENS`,
`CALL_AFTER`, `CALL_SAID_SECONDS`, `tool_card::CARD_SHOWS`, `CARD_STAYS`, `CARD_WIDTH`,
`CARD_LIFT`, `CARD_ICON`, `CARD_ICON_LIFT`, `control_mode::HANDLE_SPEAKS`, `VALUE_HOLD_SECONDS`.

**Measured on the PC,** on the texts recognisers made of the test recordings, for the tools the
arc offers. The headset's own recogniser: tool names 351 of 352, in a sentence 104 of 104, other
words 100 of 100, "close" 16 of 16. The app's own on the headset: 349 of 352, 97 of 104, 99 of
100, 16 of 16. A desktop one of the same family: 1,713 of 1,782, 273 of 312, 285 of 300, 47 of
48. The stricter rule for names of one word costs 2 of the 104 and 11 of the 312 in a sentence.
The recordings that name nothing (32, 32 and 96) called nothing, nor did 30 sentences of everyday
talk, and of 56 short everyday phrases only "draw the line" starts a tool. The table was made
from these same recordings, so these figures flatter it. Measured only before that stricter rule:
23 of the desktop's 1,782 started another tool; and on recordings the table had not been made
from, 197 of 208 names by the headset's recogniser, and the rules without the table 1,335 of
1,430 by the desktop's.

**Known and left:** Align heard as "a line" starts Line. "Five more", "two less" and "half" are
read as the plain sizes 5, 2 and 0.5, and "double" as nothing. A minus misheard ("mine is two
point five") is lost. A value said to a handle is not held to the limits a pull has: an
impossible one shows the tool's own error, as typing it does.

**Tested:** the compile check, and on the PC the tests of the changed modules: `solidcraft-vr`
(`tool_words`, `misheard`, `spoken`, `system_speech`) 40 passed; in `solidcraft-vr-ui` those of
the changed modules and the tool arc's passed; `vr_handles` in `solidcraft-ui-egui` 14 passed, 1
failed. The expectations of two older tests were brought in line: a new extrude's taper reads
"0°", not "0 deg", as the dialog wrote it before this change already. The one that fails,
`extrude_then_a_face_stands_the_arrow_on_the_faces_middle`, fails before it reaches anything
changed here: after the ray's click on the block's top face, Extrude's field does not hold that
face alone; its cause was not looked for. Older failures seen beside them and left: 13 tests of
the Browser menu (most expect it to open on another section than it does) and one that counts the
belt's boards. Sizes said, read from the headset's own recogniser's texts: 324 of 324 right; from
the app's own: 320 (the same whether the first or the last size counts). The speech thread, which
is only there on Android, was compiled by building the headset package (not installed).

**Not tried by anybody:** all of it on a headset: the microphone's timing, the card's place and
size, the hold on a handle, its pulse and its line, the wait after the button is let go, both
control modes, and the microphone closing as the headset comes off.

**Changed for the user:** the right A held outside a sketch also listens. With a tool running
and the ray on a handle or a number, A confirms the tool as it is let go, no longer as it goes
down, and only if let go within 0.3 s: held longer it listens and confirms nothing (off the
handles, or with speech or `HANDLE_SPEAKS` off, as before). In a sketch the last size said in a
hold is the one taken, not the first. Two lines more in the Control layout view.

**Files:** new `crates/vr/src/tool_words.rs`, `crates/vr/src/misheard.rs`,
`crates/ui-egui/src/vr_tool_call.rs`, `crates/vr-ui/src/tool_call.rs`,
`crates/vr-ui/src/tool_card.rs`, `assets/locales/pending/vr-tool-call.json`. Changed:
`crates/vr/src/lib.rs`, `spoken.rs`; `crates/ui-egui/src/lib.rs` (one module line, Section 2),
`vr_tools.rs` (`catalog_ids`), `vr_handles.rs` (`say`, `in_unit`, `Round`), `vr_handles_tests.rs`;
`crates/vr-ui/src/lib.rs`, `spoken_sizes.rs`, `handles.rs`, `number_scrub.rs`, `panel.rs`,
`control_mode.rs`, `control_layout.rs`, `context_menu.rs`, `remote.rs`, `sign.rs`; for the doubted
words `crates/vr/src/system_speech.rs`, `apps/solidcraft-headset/src/speech.rs`,
`speech/system.rs`, `speech/no_system.rs`, `assets/locales/pending/vr-system-speech.json`;
`crates/vr-ui/AGENTS.md`.

### 3.67 The tool arc by kind of work (2026-12-31)

Asked for: the tools of the menu that opens when A is held outside a sketch, in a logical order
and in categories. A study of every arc came first; the layouts are the ones it proposed.

**What was wrong.** One kind of work was spread over the row: in MODEL's arc the tools for a face
stood in four places, the ready shapes in three, and a plane 11 places from the sketch made on
it. The arcs made from the ribbon drew the same tools at several neighbours (ASSEMBLE 149 cards
for 32 tools). The All preset lacked 104 of 272 tools, all that only INSERT, MANAGE and VIEW have
among them, because its row was full before their turn.

**The rule.** Each item of a row is one kind of work, and its row tool the one used most. Below it
is more of the same, above it its close relative, the likeliest next to the row. A tool stands
once in an arc.

- *MODEL:* Axis and point, Plane, Sketch, Solid, Hole and joint, Edge, Face, Wall, Body, Move and
  copy, Measure, Design. The arc opens on the sketch (`stock_home`), not on its first item: what
  a sketch stands on is to its left, what is made from it to its right. The ready shapes (Box
  first) stand above Extrude, the mirror and the patterns above Move.
- *SURFACE:* Sketch, From a sketch, From a face, Fill a gap, Cut and extend, Edge, Join, Make
  solid, Smooth and fit, Form, Mesh.
- *SHEET METAL, WELDMENTS, ASSEMBLE, Assemble mode, INSERT, INSPECT, ANNOTATE, MANAGE and VIEW*
  have layouts of their own now, of four to nine items. A sketch's tab, Form's and a drawing's
  are still made from the ribbon.
- *The All preset:* Sketch and plane, Solid, Hole and joint, Edge and face, Body, Surface, Form
  and mesh, Sheet and frame, Assembly, Measure and note, Insert, Settings. It holds 187 of the
  269 tools outside a sketch; the 82 it leaves to their tabs are listed in a test (`NOT_IN_ALL`),
  so that a tool added upstream is noticed. While Form or Assemble mode is open, the tools of
  that mode, what ends it first, take the last item's place.
- *A hidden tab or tool:* an item whose row tool is not offered has the next of its kind in the
  row, so the kinds keep their places (`lay`).

**The kind before the name.** On MODEL's and SURFACE's arcs and a preset's, the name at the
controller says the kind of work first: "Face · Offset Face" (`arc_kind`, `with_kind`), as a
context's arc already says its context. The name stands alone where the two are one word, or
would be cut (more than 48 characters: three of the construction tools).

**Ways out.** Finish and Cancel of annotating and the parent of the active component are in the
arc and the tools window only while there is something to leave, by the ribbon's own rule
(`toolbar::panel_shown`). They stay among the tools that can be called by name and in an arc
arranged with them (`offered_ever`).

**Tools in and out of what can be called by name** (Section 3.66): none. The catalogue is the one
it was, 373 tools with an empty design.

**ANNOTATE has a preset** now; it was the one tab without. With all five places for saved presets
in use one card is short, and VIEW's is the one left out.

**Decided without the owner**, who had not answered when this was built; each can be reversed:
1. MODEL's arc has a Measure item, with five tools of the INSPECT tab (`MODEL_GUESTS`): measuring
   a part was a change of tab. Without it, take the item out of `MODEL_ARC` and empty the list.
2. The whole list of every tool in one hold of A: not built. The All preset is the nearest to it.
3. Arcs already arranged and saved in the headset stay as they are. A tab arranged before this
   change shows that arrangement, not the new layout, until it is reset (Reset while arranging,
   or "Reset tool arc layouts").
4. VIEW keeps the 14 tools that set the desktop's window or need typing.

**Tested:** the compile check, and on the PC: `vr_tools` in `solidcraft-ui-egui`, 27 passed and 3
failed; in `solidcraft-vr` `tool_words` (19) and `misheard` (1) passed; in `solidcraft-vr-ui`
the arc's, 37 passed and 2 failed, and `tool_call` (6), which holds the table of mishearings
against the tools' names, passed. New: every tab's layout names just what its tab offers, and
its arc holds each tool once; what All leaves out, and a mode's way out in it; the words, and the
name with them; the ways out. The five that fail do not touch what changed here: two expect the
XR page among the headset's Options, which `vr_options.rs` leaves out; the list of tools without
a 3D icon (`missing-in-app.md`) was made for 346 tools and there are 373, 33 of them without; the
belt's count of boards; the Browser menu closing the arc.

**Not tried by anybody:** all of it on a headset: whether the kinds are found where they are
looked for, and how the longer names read at the controller.

**Changed for the user:** the arc of every tab of a design has another order, so a movement
learnt on the old one leads to another tool. MODEL's opens on New Sketch as before, now the third
from its left end. The name has the kind of work before it. Finish, Cancel and Parent come and go.

**Files:** `crates/ui-egui/src/vr_tools.rs`, `vr_tools_tests.rs`, `vr_arc_contexts.rs` (which list
an arranged context's arc may draw on); `crates/vr-ui/src/lib.rs` (`arc_label`, `with_kind`),
`sign.rs` (`LABEL_CHARS` read there); new `assets/locales/pending/vr-arc-kinds.json` (30 words,
English only: the other languages are owed); `docs/vr.md`, `crates/vr-ui/AGENTS.md`.

### 3.68 The process ends without the libraries' clean-up (2026-12-31)

**What was seen:** during a run of test recordings the headset closed the app while the
headset's own recogniser was listening. The app ended its session and wrote what it keeps, and
then the log held `FORTIFY: pthread_mutex_lock called on a destroyed mutex` and an abort
(signal 6) in the thread `speech sound`, the Java thread that feeds the recogniser (3.64).
Nothing was lost and the process's exit status was 0, but it is an abort in the headset's log.

**Why:** the Android entry point ended the process with `std::process::exit`, which first runs
the clean-up the loaded libraries registered (their static destructors) while the app's other
threads still run. A thread that takes a lock after its owner destroyed it aborts. Any thread
could meet this; the feeding thread did because it is busy just then.

**What it does now:** `leave` in `apps/solidcraft-headset/src/android.rs` ends the process with
`_exit`, which runs no clean-up, at both places the process ended before: after the frames'
thread has ended, and after the wait given to a frames' thread that was still closing. What the
app keeps is written by the frames' thread before either.

**Not tried by anybody:** on a headset. The compile for Android is its only check.

**Against upstream's rules:** one more `unsafe` block (with its `SAFETY` note; the app's crate
denies `unsafe` and allows it for that one function by name), and `libc` 0.2 as the app's own
dependency on Android. It brings no new package: the tree has it already.

**Files:** `apps/solidcraft-headset/src/android.rs`, `apps/solidcraft-headset/Cargo.toml`.

### 3.69 The full pull of the trigger on the model listens for a tool's name (2026-12-31)

Asked for: outside a sketch, pointing at an element, the trigger pressed down past 0.98 opens the
microphone.

**What it does.** Point at a face, an edge, a corner or a part and pull the right trigger all the
way: the element is selected as ever, and the microphone opens. Hold the pull a quarter of a second
(`TRIGGER_CALL_HOLD`): a long soft pulse (`LISTENS`), and "Say a tool's name" over the place the ray
was on, then the words as they are heard. Say "chamfer": Chamfer starts with that edge, and its card
opens on the ray by the element, 60 cm from the hand at most and 6 cm over the ray. It takes no ray.
The microphone is open until the trigger is let go; words said just before that are waited for as
the arc's are (Section 3.66). With no tool named, only the selection is left. It is the sketch's rule,
"a touch draws, the full pull speaks", with the same threshold (`SPOKEN_TRIGGER_FULL`). The names, the
mishearings and "close" are the arc's; of two tools with one name, the one on the element's own arc
(`context_arc`) is meant.

- *What the tool starts with* (`vr_point::select_pressed`). An element that was selected before the
  press is selected again together with all that was, whatever the press made of it: three edges
  selected and the pull on one of them gives all three. An element that was not is selected alone, as
  a press does, or with the others where the left grip was held. This happens as the tool starts, so
  a press that calls none leaves what a press leaves.
- *A firm click* shows, says and is felt as before: until the quarter second is over the microphone
  is open but shown nowhere, and let go before that, what it heard is dropped unread
  (`SpokenSizes::give_up`). Closed in the ordinary way, the headset's recogniser would first read the
  end of it, up to 0.6 s in which the next opening, the arc's too, would have lost a word.
- *Whose the press is* (`trigger_call.rs`). From the full pull until it is let go the press is the
  microphone's. A lighter press does all it did.

**What else the trigger does outside a sketch, and how each was settled:**

1. *A drag on a flat face opens a sketch there.* A press pulled all the way no longer becomes that
   drag; drawing on a face needs a touch short of the full pull. A drag that had begun before the
   full pull keeps the press, and the microphone stays shut. This is what the change costs.
2. *A finished sketch under the ray* keeps its press whole: held it opens the sketch, dragged it pulls
   out an Extrude. No microphone there. (The full pull that opens a sketch, `SKETCH_ENTER_FULL`, is off
   by default; the hold is what opens it.)
3. *The hold that edits a face's feature* needs the right grip held first, and with it held the trigger
   selects nothing: so no microphone, and the hold is as it was. A grip closed after the trigger never
   started it.
4. *"Select other"* by resting: its ring goes away at the full pull and the resting time starts anew.
   What the ring had chosen is what the press is on.
5. *A second press straight after the first* takes the whole part. Pulled all the way, a tool named
   starts with the element, not the part.
6. *The right A* pressed meanwhile opens no arc and accepts nothing.
7. *A tool, a dialog, the arc, the Browser menu, the unsaved-changes question, the delete question, the
   list of sketches, the section plane in the hand, the origin widget's plane, the belt and the
   windows* have the trigger or an answer to wait for: no microphone. One that comes up while it is
   open closes it, and what was said counts for nothing. So does a change of the design (Undo with
   the left stick), after which the element may be another one.
8. *Planes, axes and sketches* are no elements of the model: no microphone.

**The microphone closes** when the trigger is let go, when a tool was named, with each of point 7, and
as the headset comes off (`Vr::hush`).

**Control mode B: not built.** There the right trigger opens the tool arc, which listens itself.

**Switches** (the headset's settings, after the tool arc's): `trigger_call::TRIGGER_CALLS` (on),
`TRIGGER_CALL_HOLD` (0.25 s).

**Scripted hands** (`vr.hands`): outside a sketch their `trigger` now counts as pulled as far as given,
so that this can be scripted (`trigger_call` in `vr.state` says where the press is). With speech on, a
script that drags on a face with `trigger` 1 now speaks instead: give it 0.9.

**Tested:** the compile check, the headset package built (not installed), and on the PC: in
`solidcraft-vr-ui` whose the press is and when it listens (`trigger_call`, 7 tests), that a press the
microphone took opens no sketch, "schamfer" said on the third of three edges starting Chamfer on all
three, an opening not seen yet and one given up, the Control layout's line and the settings rows, all
passed; in `solidcraft-ui-egui` what the tool starts with (`vr_point`) passed. The frame's own part
(`Vr::step`) has no test. Failures seen beside them: 17 of `sketch_draw`, most of which expect Line
in the hand where a sketch now opens with Select (that file only gained a method none of them calls),
and `the_ray_takes_a_visible_sketchs_profile`, which expects the ray beside a sketch's outline to take
its region where it now takes the curve. They were not run before the change; that they are older
is read from what changed.

**Not tried by anybody:** all of it on a headset. Above all: whether an ordinary click often goes past
0.98 (each one that does opens the headset's recogniser for a moment; how it takes many short openings,
given up at once, is not known), whether a quarter of a second is right, and how much the drag on a face is
missed at a full pull.

**Changed for the user:** the full pull on the model outside a sketch listens, and is no drag. One line
more in the Control layout view ("Voice +" on the right trigger), two settings rows.

**Files:** new `crates/vr-ui/src/trigger_call.rs`. Changed: `crates/ui-egui/src/vr_point.rs`
(`select_pressed`, `pressed_on`), `vr_point_tests.rs`; `crates/vr-ui/src/lib.rs`, `select.rs`,
`sketch_draw.rs`, `spoken_sizes.rs`, `tool_call.rs`, `control_layout.rs`, `context_menu.rs`,
`remote.rs`; `assets/locales/pending/vr-tool-call.json` (four strings); `crates/vr-ui/AGENTS.md`.

### 3.70 More 3D icons: a microphone, the kinds of work, tools without one, tools that shared one (2026-12-31)

**What was asked** (the owner, after seeing the arc laid out by kind of work): "there are a few
icons in the A menu that are missing a 3D icon and some icons reuse the same icon for their
function. is it possible make variations for the ones that are used for multiple
functions/commands/tools; we can also make 3D icons for the categories and put text to the
right of them."

**The models.** 150 more, made in the workshop of 3.65 with the same tools and rules, and added
to `assets/Icons-3D/sculpted/exports` (442 GLB parts; no present file changed, no id removed):

- `microphone`;
- 30 kinds of work, `kind_*` (one for each text of `vr-arc-kinds.json`): all one dark toolbox
  with a grey handle, the kind's sign on its front, so a kind is not taken for a tool;
- 33 for the 36 tools of the arcs that had no model (the four Cancels share one); 19 of them
  under their 2D icon's id, which the arc finds as it is;
- 86 own models, `tool_<command id with underscores>`, for tools that were shown with another
  tool's (54 groups; in each one tool keeps the present model, 12 tools that do the same act go
  on sharing).

`icons.json` has 570 ids (414 before). The app's reader reads all of them, none left out, the
largest icon 1,496 triangles; its test pins the new numbers and asks for `microphone` and
`kind_face`. The lists the models were made from, and which id belongs to which command, are
kept outside the repository with the briefs.

**Each tool's own model** (`Loaded::tool`, bridge `own_model`). Wherever the command is known, the
model `tool_<command id with underscores>` is looked up first and the 2D icon's second: in the arc and
its tool picker, on the card of a tool called by its name, on the tool ring in a sketch, and for the
tool in hand on the controller. The colour of its accent part stays the 2D icon's (surface tools
orange, sketch tools green). `missing-in-app.md` counts the same way: all 373 tools it covers have a model
now, 100 of them their own, so it names none. (Six more own models are for arcs that open only in a
mode: a form prototype's, and Cancel Assemble.)

**The kind of work, seen** (`kind_sign.rs`). On MODEL's, SURFACE's and the presets' arcs, the kind of
the tool under the hand stands up and to the right of the row's item: its icon (3.5 cm) and, to
the right of that, its name. One kind at a time; it goes along with the hand. It is placed from the
row's own line, so a column slides past it: its left edge is 3.7 cm from the item's middle, a column's
cards reach 2.3 cm, and it is over the cards beside the item. It is no item: no ray stops at it. The
name at the controller is then the tool's alone ("Offset Face", not "Face · Offset Face"). Not on
the microphone (3.71), nor while the arc is arranged, where the name still says the kind. A model
that is missing leaves the name alone.

**Switches** (the headset's settings, after the tool arc's): `kind_sign::KIND_SIGN` (on; off, the
name at the controller says the kind as before), its size and place `KIND_ICON`, `KIND_ASIDE`,
`KIND_LIFT`.

**Tested:** on the PC: in `solidcraft-vr-ui` the own model before the icon's, the sign's place clear of the
column and of the cards beside it, its words after its icon, the switch, and none while arranged or on
an arc of a selection; in `solidcraft-ui-egui` that every `tool_*` model belongs to a command and that
every kind has a model. All tests of `solidcraft-vr-ui` were run with and without this entry's code and
3.71's: the same 37 fail either way (12 of `browser_menu`, 16 of `sketch_draw`, 3 of `belt`, 2 of
`sketch_edit`, 4 of `lib.rs`).

**Not tried by anybody:** in a headset. The models were judged on rendered pictures only (large
and at 64 px). The maker's least sure: Surface Match, Align Scan, Fit Curves to Section,
Recognize Sheet Metal (the idea is hard to read), Crosshairs (may look like a target), "Make
solid" (weak when small), "Edge and face" beside "Face" (one orange edge apart).

**Files:** `assets/Icons-3D/sculpted/exports/` (442 new parts, `icons.json`), `source/` (seven
family files and the new `10_kinds_of_work.blend`), `review/11_*` to `14_*`, `review.md`,
`validation.json`, `README.md`, `attribution-rows.md` and
`attribution/pending/sculpted-vr-tool-icons.md` (454 rows more, in path order);
`crates/vr/src/icon_models.rs` (the test's numbers). The code: new `crates/vr-ui/src/kind_sign.rs`;
changed `arc_icons.rs`, `lib.rs`, `tool_card.rs`, `sketch_draw.rs`, `remote.rs`, `context_menu.rs`;
`crates/ui-egui/src/vr_tools.rs` (`own_model`, `kind_model`), `vr_tools_tests.rs`;
`assets/locales/pending/vr-arc-kinds.json` (four strings); `missing-in-app.md`.

### 3.71 The arc opens on the microphone (2026-12-31)

**What was asked** (the owner): "when I push the A button, I wanted to bring up one single icon, and
that is a microphone that responds to text input and shows what's being said beneath it. But then,
or in the process, if I start moving to the left or to the right outside of that icon, it then
brings up the normal tool selection list. [...] I'm first focusing in on microphone input for
selecting the tool, but if I don't want to do the microphone, I can move off or to the left or to
the right of the microphone, and the selection list appears and I can move through it to
non-verbally get the tool that I'm looking for."

**What it does** (`arc_mic.rs`, `ToolArc::open_on_mic`). Outside a sketch the arc's button (the right A,
in mode B the trigger) shows a microphone alone, where the arc's middle was. It is dark until it
listens (0.12 s, `CALL_AFTER`), then in the accent, its outline as strong as the voice; the words stand
under it as they are heard. The arcs of a selection do the same.

- *Say a name:* as in 3.66: the tool starts, the arc closes, its card opens.
- *Move left or right:* once the hand points 0.8 of an item's step off the microphone (`MIC_STEP`;
  1.9 cm of the hand, or 10° of the wrist), the row pops up round it from the middle outwards, the hand
  on the item beside it. From there the arc is the one it was. The row comes up level with where the
  hand points by then, so a hand that had drifted up or down is on the item and not in its column.
- *The microphone stays* among the row's items. It listens only while the hand is on it, is dark
  otherwise, and listens again when the hand comes back. What was said before the hand left counts for
  nothing (`SpokenSizes::give_up`), and letting go beside it takes that item at once.
- *Up, down, in and out* on the microphone do nothing.
- *Let go on it:* a name heard starts its tool, the last words waited for as before. Nothing heard:
  the arc closes, nothing starts, nothing is said or felt. A voice that named no tool: "No tool's name
  heard", under where it was.

**Where the tool it used to open on is now:** one step to the left, always the same way, so "the
last tool again" is one habit. To the right is then what follows it in the row, which is what is
done next (Extrude after New Sketch, Press Pull after Fillet). Only where that tool is the last of
several it stands to the right, or there would be nothing on that side.

**Unchanged:** a press with a dialog's OK open confirms and opens no arc; with speech off, with no
recogniser ready, with the arc's listening switched off (`ARC_LISTENS`), and for an arc in the left hand,
the arc opens on its tool with the whole row. Arranging: the microphone goes away as the menu button
is pressed, the row coming up on the tool the hand is on (from the microphone alone, on the one it
opens on), and the layout kept never holds it.

**Changed for the user:** a quick press and let go with nothing open started the last tool again;
now it starts nothing. The last tool is a step aside. Saying a name while the hand is on a tool of the
row does nothing any more: the hand goes back onto the microphone first.

**Switches** (the headset's settings, after the tool arc's): `arc_mic::MIC_FIRST` (on; off gives the
opening of 3.66 back), `tool_arc::MIC_STEP` (0.8; 0.55 to 1.45).

**The Control layout** says both: the button's line with no arc open, on the microphone, and off it
(where "say a tool's name" is gone).

**Tested:** the compile check and the headset package built (not installed), and on the PC: in `solidcraft-vr`
six tests of the arc (the microphone alone, let go there, the row coming up either side for
the first, a middle, the last and an only tool, a drifted hand, the row's ends, the sign's place,
arranging); in `solidcraft-vr-ui` that it listens there alone, that let go there starts nothing, that a step
aside takes the tool, its two looks, the words' place, and the Control layout's lines. The frame's own
part (`Vr::step`: the microphone opening and closing) has no test. Three older tests of `tool_arc`
fail with and without this change: `pointing_past_either_end_of_the_row_and_a_little_more_closes_the_arc`,
`the_trigger_presses_past_its_threshold_and_lets_go_under_the_other`,
`the_row_turns_with_the_controller_only_while_moving_across`.

**Not tried by anybody:** all of it on a headset. Above all: whether a hand drifts off the
microphone while speaking (then raise `MIC_STEP`), and how the headset's recogniser takes being closed
and opened again as the hand goes off the microphone and back.

**Files:** new `crates/vr-ui/src/arc_mic.rs`. Changed: `crates/vr/src/tool_arc.rs`;
`crates/vr-ui/src/lib.rs`, `tool_call.rs`, `control_layout.rs`, `context_menu.rs`, `remote.rs`;
`assets/locales/pending/vr-tool-call.json` (four strings); `docs/vr.md`; `crates/vr-ui/AGENTS.md`.

### 3.72 A microphone closed right after it opened no longer ends the app (2026-12-31)

**What was seen** (the owner, on the first try of 3.71): "When I push the A button and then quickly
swipe left, I get a crash. [...] If I hold and then slowly go to the left or to the right, then I
don't seem to get a crash." Three times in the headset's log, each the same: `FATAL EXCEPTION: main`,
`java.lang.RuntimeException: Bad file descriptor`, under `SpeechRecognizer.handleStartListening`.

**The cause** (since 3.64, where the app's own microphone is handed to the headset's recogniser;
3.71 made it easy to meet). The sound goes to the service through a pipe whose reading end is put
into the Intent of `startListening`. Android's `SpeechRecognizer` does not send that Intent inside
`startListening`: it queues the sending on the main looper, and until it is connected to the service
(the first session of a run) it holds its queue back. The Java class closed the reading end as soon
as the session was cancelled or the next one started. A hand that left the arc's microphone at once
cancelled the session before its start had gone out; the start then wrote a closed descriptor, and
an exception on the main thread, inside Android's own handler, cannot be caught.

**The change** (`OnDeviceSpeech.java`, the class `Handed`). The reading end in the Intent is closed
once it has been written into the call to the service (which copies it), and nowhere else:
cancelling, the next start, a result, an error and `destroy` no longer touch it. One that is never
written (the recogniser destroyed before its start went out) is closed when the Intent is collected.
The start's order against cancel is the recogniser's own, so the service still gets start, then
cancel.

**Checked against:** Android 14's sources (`SpeechRecognizer.startListening`, `putMessage`,
`handleStartListening`; `ParcelFileDescriptor.writeToParcel`), whose line numbers are the ones in the
headset's stack trace.

**Files:** `apps/solidcraft-headset/android/java/io/tangencylabs/solidcraft/headset/OnDeviceSpeech.java`.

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
| With a VR session open, the app's file pickers (Open, Save As, exports, Insert Mesh, a folder's Browse) are answered in the headset's file window, not the computer's dialogs; the belt's Export… writes STL and 3MF at the standard quality with no mesh dialog | VR, the desktop app's VR view included; `vr_files.rs`, `vr_files::install` in both hosts | the computer's dialogs open on its monitor, out of sight; the headset has none (Section 3.62) |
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
      granted over adb. (Since Section 3.64 it asks, where the package has the Java class and
      the headset has a recogniser of its own; elsewhere this still holds.)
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
15. **The headset's own speech recogniser** (Section 3.64, 2026-12-30) is fast-lane work as well.
    - Java: the app now has one Java class, against "Rust-only app code" in the root
      `AGENTS.md`. Android gives a recogniser's events to a Java interface only. The class
      decides nothing: it hands calls and events over, and the rules are Rust
      (`system_speech.rs`).
    - A platform integration: the recogniser belongs to Horizon OS, and upstream's rules put
      platform integrations before a maintainer. It is the fork's alone.
    - `unsafe`: two blocks in `apps/solidcraft-headset/src/speech/system.rs` (`Java::of`), each
      with its reason, to take the Java virtual machine and the activity from the raw pointers
      the activity crate hands out. The app's crate denies `unsafe`; it is allowed for that one
      function by name.
    - Tests: 13 in `system_speech.rs`, 1 in `spoken_sizes.rs` and 1 in `xtask/src/headset.rs`.
      None for the speech thread, the JNI calls or the Java class, which run on Android only.
    - Strings: 1 more pending file with 6 strings, English only.
    - Dependencies: `jni` 0.22 is now the app's own dependency. It brings no new package (the
      activity crate and `cpal` use it already). `cargo xtask licences --check` was not run.
    - The build needs a JDK for the class, which a build without speech did not; without one it
      still builds, without the class.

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
