//! No way to the headset's own recogniser in this package: it was built without the
//! `speech-system` feature (`cargo xtask headset build` found no JDK to compile the app's Java
//! class with). The same names as `system.rs`, so the speech thread reads the same with or
//! without it; the app's own recogniser (`own.rs`) is then the only one.

use std::sync::Arc;
use std::sync::atomic::AtomicU32;

use android_activity::AndroidApp;
use solidcraft_vr::spoken::Trust;

pub(super) struct Java;

impl Java {
    pub(super) fn of(_app: &AndroidApp) -> Option<Java> {
        None
    }
}

#[allow(dead_code)]
pub(super) enum Going {
    On,
    Ended { well: bool },
    GaveUp { held: bool, why: String },
}

pub(super) struct System;

impl System {
    pub(super) fn find(_java: Java) -> Option<System> {
        None
    }

    pub(super) fn permitted(&self) -> bool {
        true
    }

    pub(super) fn ask(&self) {}

    pub(super) fn open(&mut self, _level: &Arc<AtomicU32>) {}

    pub(super) fn close(&mut self, _level: &AtomicU32) {}

    pub(super) fn cancel(&mut self) {}

    pub(super) fn hurry(&mut self, _most: f64) {}

    pub(super) fn finishing(&self) -> bool {
        false
    }

    pub(super) fn step(&mut self, _level: &AtomicU32, _said: &mut Vec<(String, Trust)>) -> Going {
        Going::Ended { well: true }
    }
}
