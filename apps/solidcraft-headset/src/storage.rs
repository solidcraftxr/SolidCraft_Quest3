//! Where the headset app keeps what it writes (its preferences, its autosaves, the designs it
//! saves), and the preferences file. Plain paths and files, tried on any computer.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use solidcraft_ui_egui::vr_files::{Kind, Place};

/// The app's folders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dirs {
    /// What SolidCraft keeps: the preferences, autosaves, saved designs, plugins, imports.
    pub data: PathBuf,
    /// What it can make again: Home's pictures, files for a slicer.
    pub cache: PathBuf,
    /// The app's external files folder, where there is one ([`Dirs::sharing`]): the one place a
    /// computer on the cable reaches. The designs are kept there.
    pub shared: Option<PathBuf>,
}

impl Dirs {
    /// On Android: in the app's own files folder (`files`, the one folder an app writes without
    /// asking), which Android removes with the app.
    pub fn under(files: &Path) -> Dirs {
        Dirs { data: files.join("solidcraft"), cache: files.join("cache"), shared: None }
    }

    /// With the app's external files folder `files` (on a Quest
    /// `/sdcard/Android/data/<package>/files`): Save puts designs in its `designs` folder
    /// ([`shared_designs`]), which a computer on the cable sees, so one folder holds the designs
    /// saved in the headset and those put there from a computer.
    pub fn sharing(mut self, files: &Path) -> Dirs {
        self.shared = Some(files.to_path_buf());
        self
    }

    /// On a computer: a folder of its own in the desktop app's data and cache folders, so that
    /// the two keep their preferences and autosaves apart (each offers to recover only its own).
    pub fn beside_desktop(data: &Path, cache: &Path) -> Dirs {
        Dirs { data: data.join("headset"), cache: cache.join("headset"), shared: None }
    }

    /// The preferences file.
    pub fn prefs(&self) -> PathBuf {
        self.data.join("prefs.json")
    }

    /// The autosaves' folder.
    pub fn recovery(&self) -> PathBuf {
        self.data.join("recovery")
    }

    /// Where Save puts designs, and where the file window opens on them: the shared folder where
    /// there is one ([`Dirs::sharing`]), else the app's own ([`Dirs::own_designs`]).
    pub fn designs(&self) -> PathBuf {
        self.shared.as_deref().map_or_else(|| self.own_designs(), shared_designs)
    }

    /// The designs folder among the app's own files, which only the app reaches: where Save put
    /// designs before the shared folder took them, still listed by File › Open.
    pub fn own_designs(&self) -> PathBuf {
        self.data.join("designs")
    }

    /// The shared pictures folder, where there is a shared folder ([`shared_pictures`]).
    pub fn pictures_shared(&self) -> Option<PathBuf> {
        self.shared.as_deref().map(shared_pictures)
    }

    /// Where the belt's File › Picture looks for reference pictures on a computer.
    pub fn pictures(&self) -> PathBuf {
        self.data.join("pictures")
    }

    /// Where exported files go (STL, 3MF, STEP, ...): the shared folder's `exports`
    /// ([`shared_exports`]) where there is one, which a computer on the cable reaches, else a
    /// folder of the app's own.
    pub fn exports(&self) -> PathBuf {
        self.shared.as_deref().map_or_else(|| self.data.join("exports"), shared_exports)
    }

    /// The places the headset's file window offers (`vr_files`): the designs first, the exports,
    /// the pictures, and where the shared folder keeps the designs, those the app kept among its
    /// own files before. The window browses only under them: an app reaches its own files and
    /// its shared folder, not the rest of the headset's storage.
    pub fn file_places(&self) -> Vec<Place> {
        let mut places = vec![
            Place { kind: Kind::Designs, label: "vr.files_place_designs", path: self.designs() },
            Place { kind: Kind::Exports, label: "vr.files_place_exports", path: self.exports() },
            Place { kind: Kind::Pictures, label: "vr.files_place_pictures", path: self.pictures_shared().unwrap_or_else(|| self.pictures()) },
        ];
        if self.shared.is_some() {
            places.push(Place { kind: Kind::Other, label: "vr.files_place_own", path: self.own_designs() });
        }
        places
    }
}

/// The designs folder in the app's external files folder `files` (on a Quest
/// `/sdcard/Android/data/<package>/files/designs`): `adb push` writes there and the app reads it,
/// so the belt's File › Open lists the designs put there from a computer.
pub fn shared_designs(files: &Path) -> PathBuf {
    files.join("designs")
}

/// The pictures folder in the app's external files folder `files` (on a Quest
/// `/sdcard/Android/data/<package>/files/pictures`): `adb push` writes there and the app reads it,
/// so the belt's File › Picture lists the pictures put there from a computer.
pub fn shared_pictures(files: &Path) -> PathBuf {
    files.join("pictures")
}

/// The exports folder in the app's external files folder `files`: what the file window saves
/// an export in first, and a computer on the cable takes it from.
pub fn shared_exports(files: &Path) -> PathBuf {
    files.join("exports")
}

/// How often the Preferences are compared with those last written: a change to them is written
/// within this time. Comparing them takes next to nothing.
pub const PREFS_CHANGED_EVERY: Duration = Duration::from_secs(1);

/// How often everything the preferences file keeps (recent designs, the browser's folds, the
/// panels) is written out and compared with the file, for what changes outside the Preferences.
/// Writing it out takes some tens of milliseconds on a headset, a frame or two, so it is rare;
/// the app also writes it whenever Android pauses or stops it, and when it closes.
pub const PREFS_ALL_EVERY: Duration = Duration::from_secs(60);

/// Something done at most once in a given time.
pub struct Every {
    every: Duration,
    last: Option<Instant>,
}

impl Every {
    pub fn new(every: Duration) -> Every {
        Every { every, last: None }
    }

    /// Whether it is due at `now`: the first time at once, then once `every` has gone by since the
    /// last time this said yes.
    pub fn due(&mut self, now: Instant) -> bool {
        let due = self.last.is_none_or(|at| now.saturating_duration_since(at) >= self.every);
        if due {
            self.last = Some(now);
        }
        due
    }
}

/// The preferences file: read once at the start, and written again soon after the preferences
/// change rather than at the end, because Android ends a paused app without a word.
pub struct PrefsFile {
    path: PathBuf,
    /// What the file holds, as last read or written.
    written: Option<String>,
}

impl PrefsFile {
    pub fn new(path: PathBuf) -> PrefsFile {
        PrefsFile { path, written: None }
    }

    /// What the file holds, as last read or written.
    pub fn written(&self) -> Option<&str> {
        self.written.as_deref()
    }

    /// What the file holds; `None` when there is none yet (the first start) or it cannot be read.
    pub fn read(&mut self) -> Option<String> {
        let text = std::fs::read_to_string(&self.path).ok()?;
        self.written = Some(text.clone());
        Some(text)
    }

    /// Write `text` unless the file holds it already: into a file beside it first, which then
    /// takes its place, so a write cut short leaves the last preferences whole. Whether it wrote.
    pub fn write_if_changed(&mut self, text: &str) -> Result<bool, String> {
        if self.written.as_deref() == Some(text) {
            return Ok(false);
        }
        let failed = |e: std::io::Error| format!("{}: {e}", self.path.display());
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        let beside = self.path.with_extension("json.new");
        std::fs::write(&beside, text).map_err(failed)?;
        std::fs::rename(&beside, &self.path).map_err(failed)?;
        self.written = Some(text.to_owned());
        Ok(true)
    }
}
