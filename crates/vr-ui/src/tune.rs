//! Live tuning's file (`solidcraft_vr::tune`): the host names a file ([`read_from`]); once a
//! second the frame looks at it ([`Poll::step`]) and, when it changed, sets the values in it. On
//! a headset it is `tune.json` in the app's external files folder, which `adb push` writes while
//! the headset is worn: nothing is installed or restarted. Beside it `tune-known.json` lists
//! every name there is to tune so far, with its default and what it is now.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

use solidcraft_vr::tune;

/// The file live tuning reads ([`read_from`]).
static FILE: OnceLock<PathBuf> = OnceLock::new();

/// How often the file is looked at (seconds).
const EVERY: f64 = 1.0;

/// Read live tuning from `file` (a JSON object of name to number) from now on. Set once, by the
/// host, before a session (a second call changes nothing: `false`).
pub fn read_from(file: PathBuf) -> bool {
    FILE.set(file).is_ok()
}

/// The watch on the tuning file between frames.
#[derive(Default)]
pub(crate) struct Poll {
    /// When the file is looked at next (the frame's seconds).
    next: f64,
    /// The file's time when it was last read; `None`: no file then.
    stamp: Option<SystemTime>,
    /// How many names were known when the list was last written.
    listed: usize,
}

impl Poll {
    /// One frame at `now` (seconds): once a second, the file read again if it changed (gone, its
    /// values are unset), and the list of names written again if it grew.
    pub(crate) fn step(&mut self, now: f64) {
        if now < self.next {
            return;
        }
        self.next = now + EVERY;
        let Some(file) = FILE.get() else { return };
        let stamp = std::fs::metadata(file).and_then(|m| m.modified()).ok();
        if stamp != self.stamp {
            self.stamp = stamp;
            let text = match stamp {
                Some(_) => read(file),
                None => Ok("{}".to_string()),
            };
            match text.and_then(|text| tune::load(&text)) {
                Ok(loaded) => {
                    log::info!("VR tuning: {} set from {}", loaded.set, file.display());
                    if !loaded.unknown.is_empty() {
                        log::warn!("VR tuning: not read by anything yet: {}", loaded.unknown.join(", "));
                    }
                    if !loaded.skipped.is_empty() {
                        log::warn!("VR tuning: left out: {}", loaded.skipped.join(", "));
                    }
                    // What each name is now changed: the list says so.
                    self.listed = 0;
                }
                Err(why) => log::warn!("VR tuning: {} not read: {why}", file.display()),
            }
        }
        let known = tune::known_count();
        if known != self.listed {
            self.listed = known;
            if let Err(why) = list(file) {
                log::warn!("VR tuning: the list of names was not written: {why}");
            }
        }
    }
}

impl Poll {
    /// Write what is set now to the tuning file, in place of what it held (whole beside it, then
    /// named): what the headset's own controls changed (`context_menu`) is then still set the
    /// next time the app starts, and can be read from the file. The file is not read again for
    /// it. Nothing without a file.
    pub(crate) fn write(&mut self) {
        let Some(file) = FILE.get() else { return };
        let written = (|| {
            let folder = file.parent().ok_or_else(|| "the tuning file has no folder".to_string())?;
            let part = folder.join("tune.json.part");
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
            let text = tune::text();
            std::fs::write(&part, &text).map_err(|e| e.to_string())?;
            // Where the part cannot take the file's name (a file another user pushed there),
            // the file is written over as it stands.
            std::fs::rename(&part, file).or_else(|_| {
                let _ = std::fs::remove_file(&part);
                std::fs::write(file, &text)
            })
            .map_err(|e| e.to_string())
        })();
        match written {
            Ok(()) => {
                self.stamp = std::fs::metadata(file).and_then(|m| m.modified()).ok();
                // What each name is now changed: the list says so.
                self.listed = 0;
            }
            Err(why) => log::warn!("VR tuning: {} not written: {why}", file.display()),
        }
    }
}

/// The file's text, when it is no longer than a tuning text may be.
fn read(file: &Path) -> Result<String, String> {
    let size = std::fs::metadata(file).map_err(|e| e.to_string())?.len();
    if size > tune::MAX_TEXT as u64 {
        return Err(format!("it is {size} bytes; at most {} are read", tune::MAX_TEXT));
    }
    std::fs::read_to_string(file).map_err(|e| e.to_string())
}

/// Write every known name, its default and what it is now, to `tune-known.json` beside `file`
/// (whole beside it, then named, so a reader never sees half a list).
fn list(file: &Path) -> Result<(), String> {
    let Some(folder) = file.parent() else { return Err("the tuning file has no folder".to_string()) };
    let entries: serde_json::Map<String, serde_json::Value> =
        tune::known().into_iter().map(|(name, default, now)| (name.to_string(), serde_json::json!({ "default": default, "now": now }))).collect();
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(entries)).map_err(|e| e.to_string())?;
    let part = folder.join("tune-known.json.part");
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    std::fs::write(&part, text).map_err(|e| e.to_string())?;
    std::fs::rename(&part, folder.join("tune-known.json")).map_err(|e| e.to_string())
}
