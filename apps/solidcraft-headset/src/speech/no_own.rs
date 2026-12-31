//! No recogniser of the app's own in this package: it was built without the `speech` feature
//! (`cargo xtask headset build` with no `SOLIDCRAFT_HEADSET_SPEECH_LIBS`). The same names as
//! `own.rs`, so the speech thread reads the same with or without it; the headset's own
//! recogniser (`system.rs`) is then the only one.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use std::time::Duration;

pub(super) struct Own;

impl Own {
    pub(super) const LOOK_EVERY: Duration = Duration::from_millis(40);

    pub(super) fn new(_model: PathBuf) -> Result<Own, String> {
        Err("this package was built without it".to_string())
    }

    pub(super) fn load(&mut self) -> bool {
        false
    }

    pub(super) fn usable(&self) -> bool {
        false
    }

    pub(super) fn open(&mut self, _level: &Arc<AtomicU32>) {}

    pub(super) fn close(&mut self, _level: &AtomicU32) -> Option<(String, bool)> {
        None
    }

    pub(super) fn look(&mut self) -> Option<(String, bool)> {
        None
    }

    #[cfg(all(feature = "speech-system", not(feature = "store")))]
    pub(super) fn read(&mut self, _sound: &[f32]) -> Option<String> {
        None
    }
}
