# SolidCraft on Meta Quest

A development fork of [SolidCraft](https://github.com/tangency-labs/solidcraft), the open-source
parametric 3D CAD program written in Rust, that runs as a standalone app on Meta Quest headsets.
You sketch, dimension and build solids in the room around you, with SolidCraft's own engine doing
the modelling.

This is work in progress and not an official SolidCraft release. It is built on SolidCraft
**0.54.1** and on the VR support from SolidCraft pull request
[#18712](https://github.com/tangency-labs/solidcraft/pull/18712). Everything about SolidCraft
itself (features, file format, desktop and browser builds) is in
[SolidCraft's README](../README.md) and at [solidcraft.io](https://solidcraft.io).

## What works

- A standalone app for Quest 3 (developed and tested there). Quest 2, Quest 3S and Quest Pro are
  listed as supported but have not been tried yet.
- Sketching on planes and faces with the laser or the grab sphere: lines, rectangles, circles and
  the other shapes, Trim, dimensions, relations, snapping.
- Push and pull on a sketch or a face, fillet and chamfer by pulling, editing a feature by
  pointing at its face.
- A feature list, an undo history list, standard views, passthrough, and saving and opening
  designs without a computer.
- On trial: sizes said aloud while a shape is drawn, a second control mode that swaps each
  trigger with its lower button, and favourite sketch tools picked by a thumb slide. Speech
  needs a recogniser's libraries and model, which are not in this repository (see Section 3.18
  of the change log).

## Install on a headset

You need a Quest in developer mode, a USB cable, and on the computer:

- Rust (the version in `rust-toolchain.toml` is installed for you), plus
  `rustup target add aarch64-linux-android` and `cargo install cargo-ndk`
- the Android SDK with an NDK and build-tools (Android Studio's SDK Manager)
- Java 11 or later

```sh
git clone https://github.com/solidcraftxr/SolidCraft_Quest3
cd SolidCraft_Quest3
cargo xtask headset run --profiling    # build, install over USB, start it
cargo xtask headset log                # the app's log
```

The first build takes a long time and tens of gigabytes of disk; later builds take minutes. The
app appears on the headset under **Unknown Sources**. To try a change without a headset build,
`cargo run -p solidcraft-headset` runs the same app on a computer's VR (Quest Link).

Designs live on the headset in
`/sdcard/Android/data/io.tangencylabs.solidcraft.headset/files/designs/`; copy files in or out
with `adb push` and `adb pull`.

## Controls

| | Left hand | Right hand |
|---|---|---|
| Trigger | Hold for Dimension in a sketch; snap while the right hand works | Point, select, draw, pull |
| Grip | Grab the model; add to a selection | Grab with the sphere; grip then hold the trigger on a face to edit its feature |
| Stick | Left / right: undo / redo. Click: undo history | In a sketch: pick the tool. Otherwise: standard views |
| Buttons | **X** feature list, **Y** accept or finish | **A** tool menu (accept in a sketch), **B** back or cancel |

## What changed from SolidCraft

[docs/vr-fork-changes.md](../docs/vr-fork-changes.md) lists every change this fork makes to
SolidCraft's own files and why, what exists only here, where behaviour differs on purpose, and
where the fork is behind SolidCraft's rules. It is measured against SolidCraft 0.54.1. For
changes made after that document, read the history: `git log --first-parent`.

## For developers

- [docs/vr.md](../docs/vr.md) is the VR guide. Parts of it describe an older button layout.
- [AGENTS.md](../AGENTS.md) and [CONTRIBUTING.md](../CONTRIBUTING.md) are SolidCraft's rules;
  they apply here too. The VR code is in `crates/vr`, `crates/vr-ui`, `crates/xr` and
  `apps/solidcraft-headset`.
- Most VR numbers can be changed on a running headset without a rebuild: put a `tune.json` in
  the app's `files` folder. The app writes the names it knows to `tune-known.json` there.
- Many tests still describe earlier behaviour and fail. The change log says which checks have
  not been run.
- To take a new SolidCraft release, merge its release tag; the change log's first section says
  which files collide and how the last two upgrades went.

## Licence and name

The code is MIT OR Apache-2.0, as SolidCraft's is. SolidCraft's name, logo and icons are covered
by [LICENSE-BRAND](../LICENSE-BRAND): a build of this fork may not be distributed under them
without the SolidCraft maintainers' written permission. Third-party notices are in
[NOTICE](../NOTICE) and [ATTRIBUTION.md](../ATTRIBUTION.md).
