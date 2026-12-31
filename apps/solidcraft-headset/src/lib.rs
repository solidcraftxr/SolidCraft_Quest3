//! SolidCraft in a headset on its own (#2172, docs/vr.md, "Standalone headsets"): no window, only
//! the headset's view. A standalone headset (Meta Quest 3, and other Android headsets with
//! OpenXR) starts it from this library; a computer's VR (Quest Link, SteamVR, Monado) runs the
//! same frames from the `solidcraft-headset-pc` binary, so what changes here is tried on a
//! computer before it is packed for the headset (`cargo xtask headset`).
//!
//! - `host` (Windows, Linux, Android): SolidCraft itself on a window no one sees, and the VR
//!   interface the desktop's VR view runs, drawing the headset's frames from it and working it
//!   with the controllers.
//! - `control` (the same): the desktop's control channel, with the headset's own `vr.*`
//!   requests, so a program on a computer drives and tests the app in the headset.
//! - [`hidden`]: that window's size and input.
//! - [`speech`]: the microphone and the speech recognisers for sizes said aloud (Android): the
//!   headset's own on-device one (the `speech-system` feature), and the app's own behind it
//!   (the `speech` feature).
//! - [`storage`]: where the app keeps its preferences, autosaves and saved designs.
//! - `android`: the entry point Android calls, and the log.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
pub mod control;
pub mod hidden;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
pub mod host;
#[cfg(test)]
mod host_tests;
pub mod speech;
pub mod storage;
