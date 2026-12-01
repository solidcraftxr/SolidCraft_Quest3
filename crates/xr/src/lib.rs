//! SolidCraft in a VR headset (#2172), through OpenXR.
//!
//! - [`view`]: where the model is in the room, and how each eye sees it. Plain
//!   maths, built and tested everywhere.
//! - [`input`]: the controllers, what the viewer reads from them and the bindings it suggests.
//!   Plain values, tested without a headset.
//! - [`plan`]: what a session decides from what the runtime reports (picture format and sizes,
//!   what each session state asks for). Plain values, tested without a headset.
//! - [`installed`] (Windows, Linux and Android): whether this computer has OpenXR, from files and settings
//!   alone, for a run that does not start VR.
//! - [`Runtime`] and [`Session`] (Windows, Linux and Android): the OpenXR session itself, on a
//!   Vulkan device the runtime creates and the app draws with too (the window's, or on a
//!   standalone headset the headset app's own).
//!
//! The crate knows nothing of the viewport's renderer or the UI: the app draws the pictures a
//! [`Session`] hands out.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![deny(unsafe_code)]

pub mod input;
pub mod plan;
pub mod view;

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
mod installed;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
mod session;

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
pub use installed::{Found, installed};

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
pub use session::{Error, Frame, Gpu, ModelAsset, ModelPose, Picture, RealRoom, Runtime, Session, Status};
