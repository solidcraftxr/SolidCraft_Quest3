# This fork's VR front end

This repository is a fork that adds a standalone VR headset app to SolidCraft. Its own code is
`crates/vr-ui`, `crates/vr`, `crates/xr`, `apps/solidcraft-headset` and the files
`crates/ui-egui/src/vr_*.rs`.

Before searching or changing any of it, read `crates/vr-ui/AGENTS.md`: a map from what the user
does in the headset to the file and the names to grep, with recipes for the common changes.
Two agent definitions know it already: `vr-coder` (makes one change) and `vr-reviewer` (reviews
by reading, changes nothing).
