---
paths:
  - "crates/ui-egui/src/vr_*.rs"
  - "crates/vr/src/**/*.rs"
  - "crates/xr/src/**/*.rs"
  - "apps/solidcraft-headset/src/**/*.rs"
---

# VR code outside `crates/vr-ui`

This file is part of the VR front end. The map of that code (what the user does, which file,
which names to grep, how the layers talk, the naming traps) is `crates/vr-ui/AGENTS.md`: read it
before searching.

- `crates/ui-egui/src/vr_*.rs` are bridge files: plain functions on `&SolveApp` or
  `&mut SolveApp`, in the app's own terms (sketch ids, `Sel`, the design's units, command ids).
  They see no headset type. Decisions about the model are made here on exact geometry and
  changes go through commands, as the root `AGENTS.md` requires. Their tests are the
  `vr_*_tests.rs` files beside them.
- `crates/vr` is maths and state machines with no app type; it is tested without an app.
- `crates/xr` is the OpenXR session and the controllers' input.
- `apps/solidcraft-headset` is the Quest app: the host loop, the control channel, speech.
- A bridge function called every frame must be cheap. `app.session.revision` goes up on every
  frame of a sketch drag and on every selection change, so a cache keyed on it misses for a
  whole drag; key a cache on what the cached thing depends on.
- Where upstream's own code must behave differently for the headset, add a hook to the upstream
  file (a `thread_local!` with a `pub fn set_…` that only the headset calls) instead of changing
  what the desktop does, and list the change in Section 2 of `docs/vr-fork-changes.md`.
