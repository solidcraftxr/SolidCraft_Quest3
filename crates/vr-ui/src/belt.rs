//! The belt (docs/vr.md): what manages the designs and the room, in one box in front of the user,
//! above the eyes or at the hips ([`BeltPlace`]). It stays where it is put; Grab on it (or on the
//! handle under it) moves it. Pointing at a group with the ray (or touching it with the
//! controller) and pressing Select opens it, its items branching out from it toward the view (down
//! from a belt at the top, up from one at the bottom); Select on an item does it.

pub use solidcraft_ui_egui::vr_settings::BeltPlace;

/// How far above the level of the eyes a belt at the top is put (degrees), at the distance in
/// front the settings give (0.35 m: 0.11 m above the eyes). The eyes rest some 10 to 15° below
/// the horizontal and turn up easily some 20 to 30° from there, so 18° up is a glance and a
/// slight tip of the head away, while the model (put 0.3 m below the eyes, 27° down) stays clear
/// below it with the windows hanging between. The box then spans about 13 to 23° up, within a
/// raised arm's reach (some 0.5 m from the shoulder) and well within the rays'.
pub const TOP_DEGREES: f64 = 18.0;

/// What a belt item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Show the open design at this place.
    Switch(usize),
    NewDesign,
    Save,
    /// Asks where to save the design and under what name, in the file window
    /// (`solidcraft_ui_egui::vr_files`).
    SaveAs,
    /// Shows the kinds of file the design is exported as ([`EXPORTS`]) in place of File's items.
    Export,
    /// Exports the design as the kind of file at this place of [`EXPORTS`], asking where in the
    /// file window.
    ExportAs(usize),
    Close,
    /// Opens the file window on the designs, to open one (`vr_files::open_design`).
    Open,
    /// Shows the picture files there are to place ([`picture_files`]) in place of File's items.
    Picture,
    /// Places the picture file at this place of the list Picture shows ([`Belt::files`]) in the
    /// design, as a reference picture (SolidCraft's Canvas).
    PictureFile(usize),
    /// Opens the reference view: a picture of the design with the model's outline flat on it,
    /// in the Options window.
    Reference,
    Passthrough,
    PutBack,
    /// Opens this group's items above it.
    Group(Group),
}

impl Group {
    /// Whether the group opens the window beside the belt (the Browser, the tools) rather than
    /// items of its own.
    pub fn is_window(self) -> bool {
        matches!(self, Group::Browser | Group::Tools)
    }

    /// What the window shows when this group opens it.
    pub fn shows(self) -> Shows {
        if self == Group::Tools { Shows::Tools } else { Shows::Browser }
    }
}

/// What the window beside the belt shows: the design's tree, or the tools and the open tool's
/// dialog (`vr_tools`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shows {
    #[default]
    Browser,
    Tools,
}

/// The belt's groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Designs,
    File,
    Room,
    /// The design's tree, in a window of its own beside the belt.
    Browser,
    /// The workspace's tools and the open tool's dialog, in the same window.
    Tools,
    /// The settings: Preferences' pages in a window of their own, standing in front of the user
    /// (`options`).
    Options,
}

/// The groups, left to right. Undo and Redo are not among them: the left stick undoes and redoes
/// (the user's decision, 2026-12-09).
pub const GROUPS: [Group; 6] = [Group::Browser, Group::Designs, Group::File, Group::Room, Group::Tools, Group::Options];

/// The most items a group opens (the open designs past it are left out).
pub const MAX_ITEMS: usize = 8;

/// The kinds of file File › Export… offers, as the desktop's File › Export names them (the
/// formats' own names, not translated): the extension each is exported as and its name. Each is
/// exported by the desktop's own File › Export (`toolbar::FileAction::Export`), STL and 3MF at
/// the standard quality, with no mesh dialog.
pub const EXPORTS: [(&str, &str); 8] =
    [("step", "STEP"), ("stl", "STL"), ("3mf", "3MF"), ("obj", "OBJ"), ("glb", "GLB"), ("igs", "IGES"), ("3dm", "Rhino"), ("usd", "OpenUSD")];

/// One bubble: what it does, its words (already in the user's language: design names are not in
/// the catalogue), its pictogram, and whether it can be taken now (and is shown lit).
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub act: Act,
    pub words: String,
    pub icon: Option<&'static str>,
    pub on: bool,
    /// Shown as the current one (the design shown, passthrough on).
    pub current: bool,
}

/// What the items depend on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The open designs' names, and which one is shown.
    pub designs: Vec<String>,
    pub active: usize,
    pub passthrough: bool,
    /// The VR software can show the real room.
    pub passthrough_offered: bool,
    /// The design files File › Open lists ([`Belt::files`]), by name, while it lists them.
    pub files: Option<Vec<String>>,
    /// That list is File › Picture's: picture files to place ([`Belt::pictures`]).
    pub pictures: bool,
    /// File lists the kinds of file to export as ([`EXPORTS`]) in place of its items.
    pub exports: bool,
    /// The design has a reference picture: File offers the reference view.
    pub reference: bool,
}

/// A group's own bubble.
pub fn group_item(group: Group) -> Item {
    use solidcraft_ui_text::tr;
    let (words, icon) = match group {
        Group::Designs => ("vr.belt_designs", "folder"),
        Group::File => ("vr.belt_file", "save"),
        Group::Room => ("vr.belt_room", "eye"),
        Group::Browser => ("vr.belt_browser", "document_browser"),
        Group::Tools => ("vr.belt_tools", "prefs_tools"),
        Group::Options => ("vr.belt_options", "settings"),
    };
    Item { act: Act::Group(group), words: tr(words).to_string(), icon: Some(icon), on: true, current: false }
}

/// The items `group` opens, from the bottom up.
pub fn items(group: Group, state: &State) -> Vec<Item> {
    use solidcraft_ui_text::tr;
    let item = |act, words: &str, icon, on| Item { act, words: tr(words).to_string(), icon, on, current: false };
    match group {
        Group::Designs => {
            let mut out: Vec<Item> = state
                .designs
                .iter()
                .enumerate()
                .take(MAX_ITEMS - 1)
                .map(|(i, name)| Item { act: Act::Switch(i), words: name.clone(), icon: None, on: true, current: i == state.active })
                .collect();
            out.push(item(Act::NewDesign, "vr.belt_new", Some("new"), true));
            out
        }
        // Picture lists the picture files in place of File's own items, newest first; Export…
        // the kinds of file.
        Group::File if state.exports => EXPORTS
            .iter()
            .take(MAX_ITEMS)
            .enumerate()
            .map(|(k, (_, name))| Item { act: Act::ExportAs(k), words: (*name).to_string(), icon: None, on: true, current: false })
            .collect(),
        Group::File => match &state.files {
            Some(files) => files
                .iter()
                .take(MAX_ITEMS)
                .enumerate()
                .map(|(k, name)| Item { act: Act::PictureFile(k), words: name.clone(), icon: None, on: true, current: false })
                .collect(),
            None => {
                let mut out = vec![
                    item(Act::Save, "vr.belt_save", Some("save"), true),
                    item(Act::SaveAs, "vr.belt_save_as", Some("save"), true),
                    item(Act::Export, "vr.belt_export", Some("export"), true),
                    item(Act::Close, "vr.belt_close", Some("close"), true),
                ];
                // With a picture in the design, the view that shows the model's outline on it.
                if state.reference {
                    out.push(item(Act::Reference, "vr.belt_reference", None, true));
                }
                out.push(item(Act::Picture, "vr.belt_picture", Some("canvas"), true));
                out.push(item(Act::Open, "vr.belt_open", Some("open"), true));
                out
            }
        },
        Group::Room => vec![
            Item {
                current: state.passthrough && state.passthrough_offered,
                ..item(Act::Passthrough, "vr.belt_passthrough", Some("eye"), state.passthrough_offered)
            },
            // The house alone: no words beneath it.
            Item { words: String::new(), ..item(Act::PutBack, "vr.menu_put_back", Some("home"), true) },
        ],
        Group::Browser | Group::Tools | Group::Options => Vec::new(),
    }
}

/// The belt between frames.
#[derive(Default)]
pub struct Belt {
    /// Where it stands: its middle, the way it faces (level, toward the user) and the way its
    /// face looks (toward the head where it was put). `None` until it is first put in front of
    /// the user, and again after [`Belt::put_back`].
    place: Option<([f64; 3], [f64; 3], [f64; 3])>,
    /// The hand moving it, and where the belt is to that hand.
    pub held: Option<Held>,
    /// The group open, by its place in [`GROUPS`].
    pub open: Option<usize>,
    /// The open group was opened by a ray resting on its button (`Vr`'s dwell): a click on that
    /// button then keeps it open rather than shutting it.
    pub dwelt: bool,
    /// The Browser's window is open.
    pub window: bool,
    /// What the window shows while it is open.
    pub shows: Shows,
    /// The Options window is open (`options`).
    pub options: bool,
    /// Options was taken on the belt: the Options window is put in front of the user again at
    /// the next frame that can (a tracked head).
    pub summon_options: bool,
    /// What each hand points at on the belt, left first: the bubble and how far along the ray.
    pub hover: [Option<(Spot, f64)>; 2],
    /// The window's size (metres across and up) as it was resized this session (`window_frame`),
    /// in place of the settings' size; its middle stays where the settings' size puts it.
    pub window_size: Option<[f64; 2]>,
    /// Where the window stands in the room once it was moved by its bar (`window_frame`): it no
    /// longer stands beside the belt until it is closed.
    pub window_place: Option<super::options::Place>,
    /// The place the belt was last put for ([`Belt::place`]); `None` until it first stands. The
    /// setting changed, the belt is put in front of the user again at the new place.
    pub at: Option<BeltPlace>,
    /// Locked where it stands (the settings' `belt_locked`, turned by its lock beside the handle,
    /// [`Belt::lock_select`]): no hand moves it, by its handle, a bubble or its window, nor does
    /// the stick push it. Put back (and a changed place) still puts it in front of the user.
    pub locked: bool,
    /// Each hand's Select went down on the lock and is still held (left first): let go there,
    /// it turns the lock.
    lock_down: [bool; 2],
    /// The picture files File › Picture lists in place of File's items (newest first, at most
    /// [`MAX_ITEMS`]): read from the folders when Picture is taken, dropped when a group opens or
    /// closes.
    pub files: Option<Vec<DesignFile>>,
    /// What [`Belt::files`] lists is File › Picture's (always, now that Open has its window).
    pub pictures: bool,
    /// File › Export… lists the kinds of file ([`EXPORTS`]) in place of File's items, until a
    /// group opens or closes.
    pub exports: bool,
    /// A request of the file window an item of the belt made (Open, Save As…, an export), by its
    /// number, and the hand that took the item: the window stands in front of the belt for it,
    /// and that hand says what came of it.
    pub asked_files: Option<(u64, usize)>,
    /// The design File › Open is opening, until it is in or fails.
    pub opening: Option<Opening>,
    /// How far the belt has opened from its resting circle into the bar (0 to 1, not eased:
    /// [`Belt::morph`]), headed open or shut, and how long a ray has been on it, or off it
    /// (seconds).
    opened: f64,
    opening_to: bool,
    on_for: f64,
    off_for: f64,
    /// The long work under way that the circle's ring shows ([`Busy`]), as the frame read it.
    pub busy: Option<Busy>,
    /// How long work has been under way without a break (seconds), and how far the ring (and the
    /// open bar's strip) has faded in (0 to 1): only once work has run [`RING_AFTER_SECONDS`].
    busy_for: f64,
    ring_shown: f64,
    /// The ring as last shown while work ran (`sign::Look::BeltShape`'s `ring`) and the number in
    /// the middle, kept while it fades out after the work ended.
    pub ring: u8,
    pub ring_words: String,
}

/// How long work runs before the circle's ring (and the open bar's progress strip and Cancel)
/// shows (seconds), and how long the ring takes to fade in or out (seconds): short work never
/// flashes anything.
pub const RING_AFTER_SECONDS: f64 = 2.0;
pub const RING_FADE_SECONDS: f64 = 0.25;

/// Long work under way, as the belt shows it (`solidcraft_ui_egui::operations`): its short name,
/// how far it is (0 to 1; `None`: the work does not count its steps, and the ring sweeps), the
/// key it is cancelled by, and whether it can be.
#[derive(Clone, Debug, PartialEq)]
pub struct Busy {
    pub label: String,
    pub fraction: Option<f64>,
    pub key: String,
    pub cancellable: bool,
}

/// The resting circle's size, in bubbles (the bar is 1.5 bubbles tall).
pub const DISC: f64 = 1.8;

/// How long a ray stays inside the circle before it opens into the bar (seconds), how long no ray
/// is on the open bar before it shuts again (seconds), and how long the shape takes to change
/// (seconds).
pub const OPEN_HOLD: f64 = 0.1;
pub const SHUT_AFTER: f64 = 0.6;
pub const MORPH_SECONDS: f64 = 0.15;

/// How far the open bar's progress strip stands from the bar, in bubbles, and how tall it is.
const STRIP_GAP: f64 = 0.25;
pub const STRIP_HEIGHT: f64 = 0.45;

/// A picture file File › Picture offers: its name (the file's, without the extension) and where it
/// is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesignFile {
    pub name: String,
    pub path: String,
    modified: std::time::SystemTime,
}

/// A design File › Open is opening (`file_load`, beside the frames): the hand that picked it, which
/// says how it goes, its name, its path, and where the load answers (`{"ok": ...}`).
pub struct Opening {
    pub hand: usize,
    pub name: String,
    pub path: String,
    pub reply: std::sync::mpsc::Receiver<serde_json::Value>,
}

/// The most entries of one folder [`picture_files`] looks at: a folder of thousands of files is
/// not read whole while a group opens.
pub const SCAN_MOST: usize = 500;

/// The most characters of a file's name a bubble shows.
const NAME_CHARS: usize = 48;

/// The folders File › Open reads ([`open_designs_from`]).
static DESIGN_FOLDERS: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

/// The most folders File › Open reads.
const MOST_FOLDERS: usize = 8;

/// File › Open lists the design files in `folder` too: set by the host (on a headset, the folder
/// of the app's external files `adb push` writes to, and the folder Save puts designs in). A
/// folder given again is read once.
pub fn open_designs_from(folder: std::path::PathBuf) {
    let mut folders = DESIGN_FOLDERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !folders.contains(&folder) && folders.len() < MOST_FOLDERS {
        folders.push(folder);
    }
}

/// The folders File › Open reads, in the order they were given.
pub fn design_folders() -> Vec<std::path::PathBuf> {
    DESIGN_FOLDERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// The folders File › Picture reads ([`open_pictures_from`]).
static PICTURE_FOLDERS: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

/// File › Picture lists the picture files in `folder`: set by the host (on a headset, the folder
/// `pictures` of the app's external files, which `adb push` writes to). A folder given again is
/// read once.
pub fn open_pictures_from(folder: std::path::PathBuf) {
    let mut folders = PICTURE_FOLDERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !folders.contains(&folder) && folders.len() < MOST_FOLDERS {
        folders.push(folder);
    }
}

/// The folders File › Picture reads, in the order they were given.
pub fn picture_folders() -> Vec<std::path::PathBuf> {
    PICTURE_FOLDERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// The picture files a reference picture can be made of (`.png`, `.jpg`, `.jpeg`: what
/// SolidCraft's Canvas reads as it is) in `folders`, chosen and ordered as [`files_of`] says.
pub fn picture_files(folders: &[std::path::PathBuf], most: usize) -> Vec<DesignFile> {
    files_of(folders, most, &["png", "jpg", "jpeg"])
}

/// The files of `folders` whose name ends in one of `kinds` (whatever its case), newest first, at
/// most `most`: only regular files (no folders, links or devices), at most [`SCAN_MOST`] entries
/// of each folder looked at, names that are not text or are empty passed over. A folder that is
/// not there or cannot be read gives nothing.
fn files_of(folders: &[std::path::PathBuf], most: usize, kinds: &[&str]) -> Vec<DesignFile> {
    let mut out: Vec<DesignFile> = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else { continue };
        for entry in entries.take(SCAN_MOST).flatten() {
            let file = entry.path();
            let design = file.extension().and_then(|e| e.to_str()).is_some_and(|e| kinds.iter().any(|kind| e.eq_ignore_ascii_case(kind)));
            // The entry's own kind: a link is not followed.
            if !design || !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            let (Some(path), Some(stem)) = (file.to_str(), file.file_stem().and_then(|s| s.to_str())) else { continue };
            let name: String = stem.trim().chars().filter(|c| !c.is_control()).take(NAME_CHARS).collect();
            if name.is_empty() || out.iter().any(|d| d.path == path) {
                continue;
            }
            let modified = entry.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            out.push(DesignFile { name, path: path.to_string(), modified });
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    out.truncate(most);
    out
}

/// How the design File › Open is opening goes this frame: `None` while nothing is opening;
/// otherwise the hand that picked it and what it says: while it loads, that it is opening (with
/// `features`, the rebuild's features done of all, once known); once in, that it is open, or why
/// it is not (the load's error). Done or failed, [`Belt::opening`] is let go.
pub fn opening_news(belt: &mut Belt, features: Option<(usize, usize)>) -> Option<(usize, String)> {
    use solidcraft_ui_text::format;
    let opening = belt.opening.as_ref()?;
    let (hand, name) = (opening.hand, opening.name.clone());
    let answer = match opening.reply.try_recv() {
        Err(std::sync::mpsc::TryRecvError::Empty) => {
            let words = match features.filter(|(_, all)| *all > 0) {
                Some((done, all)) => {
                    format("vr.belt_opening_features", &[("name", &name), ("done", &done.min(all).to_string()), ("all", &all.to_string())])
                }
                None => format("vr.belt_opening", &[("name", &name)]),
            };
            return Some((hand, words));
        }
        Ok(answer) => answer,
        // The load was dropped unanswered (cancelled, or its tab closed).
        Err(std::sync::mpsc::TryRecvError::Disconnected) => serde_json::json!({"ok": false, "error": "cancelled"}),
    };
    belt.opening = None;
    if answer.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
        return Some((hand, format("vr.belt_opened", &[("name", &name)])));
    }
    let why = answer.get("error").map(|e| e.as_str().map_or_else(|| e.to_string(), str::to_string)).unwrap_or_default();
    let why: String = why.chars().take(160).collect();
    Some((hand, format("vr.belt_open_failed", &[("name", &name), ("why", &why)])))
}

/// A hand holding the belt: which, and the belt's middle and the way its face looks in that
/// hand's own frame (its right, up and back), so it goes and turns with the hand as a held part
/// does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub hand: usize,
    offset: [f64; 3],
    looks: [f64; 3],
}

impl Held {
    /// Hand `hand` holding the belt where it is (tests: what letting go lets go of).
    #[cfg(test)]
    pub fn by(hand: usize) -> Held {
        Held { hand, offset: [0.0; 3], looks: [0.0, 0.0, 1.0] }
    }
}

/// Where a hand is and how it is turned: its position and its right, up and back (the room).
pub type HandFrame = ([f64; 3], [[f64; 3]; 3]);

/// `v` (the room) in `axes`' frame.
fn local(axes: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    axes.map(|a| dot(a, v))
}

/// `v` in `axes`' frame back in the room.
fn world(axes: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| axes[0][k] * v[0] + axes[1][k] * v[1] + axes[2][k] * v[2])
}

/// A place on the belt: a group (its place), an item of the open group (its place), the handle it
/// is moved by, or the lock beside the handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Group(usize),
    Item(usize),
    Handle,
    Lock,
    /// The belt's own shape (the resting circle, or the bar between its bubbles): a ray there
    /// opens it, and keeps it open.
    Shape,
    /// The open bar's Cancel for the work under way.
    Cancel,
}

/// The curve the belt bends round: an upright cylinder (tilted back with the belt's face) whose
/// axis stands between the belt and the user.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    /// A point on the axis (room, metres), level with the belt's middle.
    pub axis: [f64; 3],
    /// The axis's direction: the belt's up.
    pub up: [f64; 3],
}

/// A flat area bent onto the belt's curve: its middle and its size (metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub middle: [f64; 3],
    pub width: f64,
    pub height: f64,
}

/// Where the belt stands this frame.
#[derive(Clone, Debug)]
pub struct Layout {
    /// Each group's bubble, left to right.
    pub groups: Vec<[f64; 3]>,
    /// The open group's items.
    pub items: Vec<[f64; 3]>,
    /// The bubbles' size (metres).
    pub bubble: f64,
    /// The box around the groups.
    pub panel: Area,
    /// The handle's middle, under the box.
    pub handle: [f64; 3],
    /// The lock's middle, beside the handle on its right.
    pub lock: [f64; 3],
    /// The Browser's window, while it is open.
    pub window: Option<Area>,
    /// The curve everything on the belt is bent round.
    pub bend: Bend,
    /// The belt stands at the top: what branches out from it goes down, toward the view.
    pub top: bool,
    /// How far it has opened into the bar (0: the resting circle, 1: the bar; eased), the
    /// circle's size (metres), and where the area its shape is drawn in stands (the bar, the
    /// circle and the handle row under them).
    pub morph: f64,
    pub disc: f64,
    pub shape: Area,
    /// While work is under way: the open bar's progress strip (its middle and width), and its
    /// Cancel beside it (where the work can be cancelled).
    pub strip: Option<([f64; 3], f64)>,
    pub cancel: Option<[f64; 3]>,
}

/// How many of a group's items stand in a row above it.
const ROW: usize = 4;

/// How far apart the groups stand, in bubbles.
const SPACING: f64 = 1.6;

/// How far the bubbles stand in front of the box (metres), so they are drawn over it.
const LIFT: f64 = 0.004;

/// How wide the Browser's window is for its height.
pub const WINDOW_RATIO: f64 = 0.62;

/// How far left of the handle's middle the lock (a dot until a ray is on it) stands, in bubbles:
/// clear of the handle (about 1.2 bubbles wide) and of its reach, so a ray on one is never on the
/// other.
pub const LOCK_ALONG: f64 = 1.0;

/// How far under the bar (or the circle) the handle row stands, in bubbles.
pub const HANDLE_BELOW: f64 = 0.3;

/// The handle's length, in bubbles.
pub const HANDLE_LENGTH: f64 = 1.2;

/// How tall the lock is drawn, in bubbles.
pub const LOCK_SIZE: f64 = 0.4;

/// How far from its middle a ray takes the lock, in bubbles (a bubble's or the handle's is 0.55).
const LOCK_REACH: f64 = 0.3;

/// `v` made a unit vector, `None` when it has no length.
fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let l = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    (l > 1e-9 && l.is_finite()).then(|| v.map(|x| x / l))
}

/// `a` × `b`.
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `a` · `b`.
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `v` without its part along unit `up`, and that part.
fn flat(v: [f64; 3], up: [f64; 3]) -> ([f64; 3], f64) {
    let along = dot(v, up);
    ([0, 1, 2].map(|k| v[k] - up[k] * along), along)
}

impl Bend {
    /// The point `along` (metres, along the curve; positive to the user's right) and `rise`
    /// (metres, up the belt) from the belt's middle, `radius` from the axis. `toward` is the
    /// way from the belt's middle to the axis.
    fn at(&self, toward: [f64; 3], radius: f64, along: f64, rise: f64) -> [f64; 3] {
        let right = cross(toward.map(|v| -v), self.up);
        let a = along / radius.max(1e-6);
        let (sin, cos) = a.sin_cos();
        [0, 1, 2].map(|k| self.axis[k] + self.up[k] * rise + radius * (-toward[k] * cos + right[k] * sin))
    }

    /// Where the ray from `origin` along unit `dir` meets the curve `radius` from the axis,
    /// going outward (the user is inside it), and how far along the ray.
    pub fn meet(&self, origin: [f64; 3], dir: [f64; 3], radius: f64) -> Option<([f64; 3], f64)> {
        let (o, _) = flat([0, 1, 2].map(|k| origin[k] - self.axis[k]), self.up);
        let (d, _) = flat(dir, self.up);
        let a = dot(d, d);
        let b = 2.0 * dot(o, d);
        let c = dot(o, o) - radius * radius;
        let disc = b * b - 4.0 * a * c;
        if a < 1e-12 || disc < 0.0 {
            return None;
        }
        let t = (-b + disc.sqrt()) / (2.0 * a);
        (t > 0.0 && t.is_finite()).then(|| ([0, 1, 2].map(|k| origin[k] + dir[k] * t), t))
    }

    /// Where `point` (on the curve) is on `area` (bent onto the same curve): across (0 at the
    /// left edge, 1 at the right) and down (0 at the top, 1 at the bottom), as its picture is.
    pub fn on_area(&self, area: &Area, point: [f64; 3]) -> [f64; 2] {
        let (m, m_up) = flat([0, 1, 2].map(|k| area.middle[k] - self.axis[k]), self.up);
        let (p, p_up) = flat([0, 1, 2].map(|k| point[k] - self.axis[k]), self.up);
        let (Some(out), Some(to)) = (unit(m), unit(p)) else { return [f64::NAN; 2] };
        // Seen from the axis (where the user is), to the right is a turn the other way about up.
        let angle = -dot(cross(out, to), self.up).atan2(dot(out, to));
        let radius = dot(m, m).sqrt();
        [0.5 + angle * radius / area.width, 0.5 - (p_up - m_up) / area.height]
    }

    /// The point of `area` (bent onto this curve) `uv` across and down it (0 to 1 inside it, as
    /// [`Bend::on_area`] says; past its edges outside them), `lift` nearer the axis (metres, in
    /// front of it). `None` where the area's middle is on the axis or a number is not one.
    pub fn on_curve(&self, area: &Area, uv: [f64; 2], lift: f64) -> Option<[f64; 3]> {
        let (m, m_up) = flat([0, 1, 2].map(|k| area.middle[k] - self.axis[k]), self.up);
        let radius = dot(m, m).sqrt();
        let out = unit(m)?;
        let right = cross(out, self.up);
        let angle = (uv[0] - 0.5) * area.width / radius;
        let rise = m_up + (0.5 - uv[1]) * area.height;
        let (sin, cos) = angle.sin_cos();
        let r = radius - lift;
        let p = [0, 1, 2].map(|k| self.axis[k] + self.up[k] * rise + r * (out[k] * cos + right[k] * sin));
        p.iter().all(|v| v.is_finite()).then_some(p)
    }

    /// The axis point and up of the curve for drawing: a board at `at` is bent round it.
    pub fn of(&self) -> ([f64; 3], [f64; 3]) {
        (self.axis, self.up)
    }
}

impl Belt {
    /// Where its middle stands, once it was put.
    pub fn middle(&self) -> Option<[f64; 3]> {
        self.place.map(|(middle, _, _)| middle)
    }

    /// Put the belt back in front of the user (the next [`Belt::place`]).
    pub fn put_back(&mut self) {
        self.place = None;
        self.held = None;
    }

    /// Held, the belt goes `step` further from the hand holding it (metres; less than nothing:
    /// closer), never nearer than a hand's breadth; a step that is not a number moves nothing,
    /// nor does any while it is locked.
    pub fn push(&mut self, step: f64) {
        let locked = self.locked;
        if let Some(held) = self.held.as_mut().filter(|_| !locked) {
            let offset = held.offset;
            let length = offset.iter().map(|v| v * v).sum::<f64>().sqrt();
            if step.is_finite() && length > 1e-6 && length + step > 0.08 {
                held.offset = offset.map(|v| v / length * (length + step));
            }
        }
    }

    /// Hand `i`'s Select this frame (`down`: held; `pressed`: went down this frame) for the lock:
    /// it turns the lock only on a whole click on it, pressed with the ray on the lock and let
    /// go with the ray still there ([`Belt::hover`] as it stands). A press that leaves
    /// the lock before it is let go does nothing. Whether it turned the lock (now
    /// [`Belt::locked`]).
    pub fn lock_select(&mut self, i: usize, down: bool, pressed: bool) -> bool {
        let on = self.hover.get(i).copied().flatten().is_some_and(|(spot, _)| spot == Spot::Lock);
        let Some(was_down) = self.lock_down.get_mut(i) else { return false };
        if pressed {
            *was_down = on;
        }
        if down {
            return false;
        }
        let click = std::mem::take(was_down) && on;
        if click {
            self.locked = !self.locked;
        }
        click
    }

    /// Take the belt with hand `hand`, where `frame` says it is: it keeps its place and its turn
    /// to the hand. A hand whose pose is not a number takes nothing.
    pub fn grab(&mut self, hand: usize, frame: HandFrame) {
        let (at, axes) = frame;
        if !at.iter().chain(axes.iter().flatten()).all(|v| v.is_finite()) {
            return;
        }
        if let Some((centre, _, looks)) = self.place {
            self.held = Some(Held { hand, offset: local(&axes, [0, 1, 2].map(|k| centre[k] - at[k])), looks: local(&axes, looks) });
        }
    }

    /// Where the belt stands this frame. The first time (and after [`Belt::put_back`], and when
    /// `at` is another place than the last frame's) it is put `distance` in front of the head at
    /// `head`, looking down `back`'s opposite: at the top [`TOP_DEGREES`] above the eyes, at the
    /// bottom `drop` below them, its face turned to the eyes. Held, it goes and turns with the
    /// hand (`hands`: where each hand is and how it is turned) as a held part does, but stays
    /// level (it never leans to a side); otherwise, and while [`Belt::locked`], it stays where it
    /// is, as it is. Its lock stands right of its handle. It bends round
    /// toward the user, `curve` from the axis; its bubbles `bubble` tall; the open group's items
    /// (`count` of them) branch out from it toward the view (at most [`MAX_ITEMS`]); the Browser's
    /// window (`window`: its height and side) stands beside it, hanging from it at the top and
    /// rising from it at the bottom. A head or a hand whose pose is not a number moves it nowhere.
    #[allow(clippy::too_many_arguments)]
    pub fn place(
        &mut self,
        head: [f64; 3],
        back: [f64; 3],
        at: BeltPlace,
        drop: f64,
        distance: f64,
        curve: f64,
        bubble: f64,
        count: usize,
        hands: [Option<HandFrame>; 2],
        window: (f64, solidcraft_ui_egui::vr_settings::BrowserSide),
    ) -> Layout {
        // The place changed (Options): put in front of the user again, where it now goes.
        if self.at.is_some_and(|before| before != at) {
            self.put_back();
        }
        self.at = Some(at);
        let top = at == BeltPlace::Top;
        let level = |v: [f64; 3]| unit([v[0], 0.0, v[2]]);
        let face = |centre: [f64; 3], facing: [f64; 3]| unit([0, 1, 2].map(|k| head[k] - centre[k])).unwrap_or(facing);
        let (mut centre, mut facing, mut looks) = match self.place {
            Some(place) => place,
            None => {
                let ahead = level([-back[0], 0.0, -back[2]]).unwrap_or([0.0, 0.0, -1.0]);
                let rise = if top { distance * TOP_DEGREES.to_radians().tan() } else { -drop };
                let centre = [head[0] + ahead[0] * distance, head[1] + rise, head[2] + ahead[2] * distance];
                let facing = ahead.map(|v| -v);
                (centre, facing, face(centre, facing))
            }
        };
        if let Some(held) = self.held.filter(|_| !self.locked)
            && let Some((at, axes)) = hands.get(held.hand).copied().flatten()
        {
            let offset = world(&axes, held.offset);
            let moved = [0, 1, 2].map(|k| at[k] + offset[k]);
            if moved.iter().all(|v| v.is_finite()) {
                centre = moved;
            }
            // Its face turns with the hand; its right stays level (worked out from the facing).
            if let Some(turned) = unit(world(&axes, held.looks))
                && let Some(level_facing) = level(turned)
            {
                facing = level_facing;
                looks = turned;
            }
        }
        if centre.iter().all(|v| v.is_finite()) {
            self.place = Some((centre, facing, looks));
        }
        // Locked, a hand holding it holds it where it stands: taken hold of again from where the
        // hand is each frame, so once unlocked it goes on from there without a jump.
        if self.locked
            && let Some(held) = self.held
            && let Some(frame) = hands.get(held.hand).copied().flatten()
        {
            self.grab(held.hand, frame);
        }
        // The belt's own frame: its face looks toward the head as it was when put down, its
        // right is level, its up square to both.
        let right = unit(cross(facing.map(|v| -v), [0.0, 1.0, 0.0])).unwrap_or([1.0, 0.0, 0.0]);
        let up = unit(cross(looks, right)).unwrap_or([0.0, 1.0, 0.0]);
        let toward = unit(cross(right, up)).unwrap_or(facing);
        let radius = curve.max(0.05);
        let bend = Bend { axis: [0, 1, 2].map(|k| centre[k] + toward[k] * radius), up };
        let n = GROUPS.len() as f64;
        let step = bubble * SPACING;
        let groups: Vec<[f64; 3]> = (0..GROUPS.len()).map(|i| bend.at(toward, radius - LIFT, (i as f64 - (n - 1.0) * 0.5) * step, 0.0)).collect();
        let panel = Area { middle: centre, width: n * step + bubble * 0.4, height: bubble * 1.5 };
        // The shape as far as it has opened from its resting circle: the handle row round the
        // circle's bottom, straightening under the bar as it opens; the lock's dot left of the
        // handle on that row.
        let morph = self.morph();
        let disc = bubble * solidcraft_vr::tune!(DISC).max(0.5);
        let row = |t: f64| row_point(t, morph, disc, panel.height, bubble);
        let [h_along, h_rise] = row(0.0);
        let handle = bend.at(toward, radius - LIFT, h_along, h_rise);
        let [l_along, l_rise] = row(-bubble * LOCK_ALONG);
        let lock = bend.at(toward, radius - LIFT, l_along, l_rise);
        let high = disc.max(panel.height) * 0.5;
        let low = high + bubble * (HANDLE_BELOW + 0.5);
        let shape = Area { middle: bend.at(toward, radius, 0.0, (high - low) * 0.5), width: panel.width, height: high + low };
        // Toward the view: down from a belt at the top, up from one at the bottom.
        let view = if top { -1.0 } else { 1.0 };
        // While work is under way, the open bar's progress strip on its far side from the view,
        // its Cancel at the strip's right end.
        let strip_rise = -view * (panel.height * 0.5 + bubble * (STRIP_GAP + STRIP_HEIGHT * 0.5));
        let strip_width = panel.width * 0.6;
        // Only once the work has run long enough to show its ring.
        let ready = self.ring_ready();
        let strip = self.busy.as_ref().filter(|_| ready).map(|_| (bend.at(toward, radius - LIFT, 0.0, strip_rise), strip_width));
        let cancel =
            self.busy.as_ref().filter(|b| ready && b.cancellable).map(|_| bend.at(toward, radius - LIFT, strip_width * 0.5 + bubble * 0.4, strip_rise));
        // The open group's items stand in rows past the box toward the view, from their group
        // out, in the belt's own curved face (in front of nothing, behind nothing), as far apart
        // as the groups.
        let count = count.min(MAX_ITEMS);
        let items = match self.open {
            Some(g) => {
                let along = (g as f64 - (n - 1.0) * 0.5) * step;
                let first = panel.height * 0.5 + bubble * 0.75;
                (0..count)
                    .map(|j| {
                        let (row, at) = (j / ROW, j % ROW);
                        let in_row = (count - row * ROW).min(ROW) as f64;
                        let across = (at as f64 - (in_row - 1.0) * 0.5) * step;
                        bend.at(toward, radius - LIFT, along + across, view * (first + row as f64 * bubble * 1.2))
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        // The Browser's window, on the belt's curve beside it, its edge on the far side from the
        // view level with the box's (its top with the box's top at the top: it hangs from the
        // belt; its bottom with the box's bottom at the bottom), or past the box toward the view.
        let window = self.window.then(|| {
            use solidcraft_ui_egui::vr_settings::BrowserSide;
            let (height, side) = window;
            let width = height * WINDOW_RATIO;
            let gap = bubble * 0.4;
            let (along, rise) = match side {
                BrowserSide::Left => (-(panel.width + width) * 0.5 - gap, view * (height - panel.height) * 0.5),
                BrowserSide::Right => ((panel.width + width) * 0.5 + gap, view * (height - panel.height) * 0.5),
                BrowserSide::Above => (0.0, view * ((height + panel.height) * 0.5 + gap)),
            };
            // Resized, it grows and shrinks about the middle the settings' size gives it.
            let [width, height] = self.window_size.filter(|s| s.iter().all(|v| v.is_finite() && *v > 0.0)).unwrap_or([width, height]);
            Area { middle: bend.at(toward, radius, along, rise), width, height }
        });
        Layout { groups, items, bubble, panel, handle, lock, window, bend, top, morph, disc, shape, strip, cancel }
    }

    /// One frame of the work's ring, `dt` seconds on, the work as [`Belt::busy`] has it now
    /// (`ring` and `words`: how the ring and its number show it): once it has run
    /// [`RING_AFTER_SECONDS`] the ring fades in, and out again when it ends.
    pub fn ring_step(&mut self, ring: u8, words: String, dt: f64) {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 };
        self.busy_for = if self.busy.is_some() { self.busy_for + dt } else { 0.0 };
        let shows = self.ring_ready();
        if shows {
            (self.ring, self.ring_words) = (ring, words);
        }
        let rate = dt / solidcraft_vr::tune!(RING_FADE_SECONDS).max(0.01);
        self.ring_shown = if shows { (self.ring_shown + rate).min(1.0) } else { (self.ring_shown - rate).max(0.0) };
    }

    /// Whether work has run long enough for its ring to show ([`RING_AFTER_SECONDS`]).
    pub fn ring_ready(&self) -> bool {
        self.busy.is_some() && self.busy_for >= solidcraft_vr::tune!(RING_AFTER_SECONDS).max(0.0)
    }

    /// How far the ring has faded in (0 to 1).
    pub fn ring_shown(&self) -> f64 {
        self.ring_shown
    }

    /// How far the belt has opened from its resting circle into the bar, eased (0 to 1).
    pub fn morph(&self) -> f64 {
        let t = self.opened.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// One frame of the belt's shape, `dt` seconds on: `on` a ray is on it (its shape, a bubble,
    /// the Cancel); `pressing` something of it is held (it is moved, or a Select is down on it).
    /// A ray inside the resting circle for [`OPEN_HOLD`] opens it into the bar; with no ray on it
    /// for [`SHUT_AFTER`], and nothing held, it shuts back into the circle, its open group shut.
    /// The shape changes over [`MORPH_SECONDS`].
    pub fn morph_step(&mut self, on: bool, pressing: bool, dt: f64) {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 };
        if on {
            (self.on_for, self.off_for) = (self.on_for + dt, 0.0);
        } else {
            (self.on_for, self.off_for) = (0.0, self.off_for + dt);
        }
        if on && (self.opening_to || self.on_for >= solidcraft_vr::tune!(OPEN_HOLD).max(0.0)) {
            self.opening_to = true;
        } else if !on && !pressing && self.held.is_none() && self.off_for >= solidcraft_vr::tune!(SHUT_AFTER).max(0.0) {
            self.opening_to = false;
        }
        let rate = dt / solidcraft_vr::tune!(MORPH_SECONDS).max(0.01);
        self.opened = if self.opening_to { (self.opened + rate).min(1.0) } else { (self.opened - rate).max(0.0) };
        if !self.opening_to {
            self.open = None;
        }
    }
}

/// The point `t` along the handle row (metres from its middle, to the right) of a belt opened
/// `morph` (0 to 1, eased) into its bar `bar` tall from its resting circle `disc` across (its
/// bubbles `bubble` big): along and up from the bar's middle (metres). Resting, the row follows
/// a circle round the circle's bottom; open, it is straight under the bar.
pub fn row_point(t: f64, morph: f64, disc: f64, bar: f64, bubble: f64) -> [f64; 2] {
    let e = morph.clamp(0.0, 1.0);
    let below = bubble * HANDLE_BELOW;
    let r = disc * 0.5 + below;
    let a = t / r.max(1e-6);
    let curved = [r * a.sin(), -r * a.cos()];
    let straight = [t, -(bar * 0.5 + below)];
    [curved[0] + (straight[0] - curved[0]) * e, curved[1] + (straight[1] - curved[1]) * e]
}

impl Layout {
    /// The nearest bubble (or the handle, or the lock) the ray from `origin` along unit `dir`
    /// passes through, and how far along; also one the point `origin` is inside (a touch, at 0).
    pub fn hit(&self, origin: [f64; 3], dir: [f64; 3]) -> Option<(Spot, f64)> {
        // The bubbles only once the bar is (nearly) open; the Cancel only on the open bar.
        let open = self.morph > 0.9;
        let spots = self
            .groups
            .iter()
            .enumerate()
            .filter(|_| open)
            .map(|(i, p)| (Spot::Group(i), *p))
            .chain(self.items.iter().enumerate().filter(|_| open).map(|(i, p)| (Spot::Item(i), *p)))
            .chain([(Spot::Handle, self.handle), (Spot::Lock, self.lock)])
            .chain(self.cancel.filter(|_| open).map(|p| (Spot::Cancel, p)));
        let mut best: Option<(Spot, f64)> = None;
        for (spot, p) in spots {
            let radius = self.bubble * if matches!(spot, Spot::Lock | Spot::Cancel) { LOCK_REACH } else { 0.55 };
            let to = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
            let along = to[0] * dir[0] + to[1] * dir[1] + to[2] * dir[2];
            let gap2 = to.iter().map(|v| v * v).sum::<f64>() - along * along;
            let touch = to.iter().map(|v| v * v).sum::<f64>().sqrt() < radius;
            let t = if touch {
                0.0
            } else if along > 0.0 && gap2 <= radius * radius {
                along
            } else {
                continue;
            };
            if best.is_none_or(|(_, b)| t < b) {
                best = Some((spot, t));
            }
        }
        best.or_else(|| self.shape_hit(origin, dir))
    }

    /// The ray from `origin` along unit `dir` inside the belt's shape as it stands (the resting
    /// circle, the bar, or between as it opens), and how far along it.
    fn shape_hit(&self, origin: [f64; 3], dir: [f64; 3]) -> Option<(Spot, f64)> {
        let area = self.panel;
        let (m, _) = flat([0, 1, 2].map(|k| area.middle[k] - self.bend.axis[k]), self.bend.up);
        let (point, t) = self.bend.meet(origin, dir, dot(m, m).sqrt())?;
        let [u, v] = self.bend.on_area(&area, point);
        let (x, y) = ((u - 0.5) * area.width, (0.5 - v) * area.height);
        let e = self.morph.clamp(0.0, 1.0);
        let half = [self.disc * 0.5 + (area.width - self.disc) * 0.5 * e, self.disc * 0.5 + (area.height - self.disc) * 0.5 * e];
        let inside = if e < 0.5 { x.hypot(y) <= half[0].max(half[1]) } else { x.abs() <= half[0] && y.abs() <= half[1] };
        (inside && t.is_finite()).then_some((Spot::Shape, t))
    }

    /// Where the ray from `origin` along unit `dir` meets the Browser's window: across and down
    /// it (0 to 1, as its picture is), and how far along the ray. The frame finds the window's
    /// controls and face through `window_frame` now; this stays for the tests of the curve.
    #[cfg(test)]
    pub fn window_hit(&self, origin: [f64; 3], dir: [f64; 3]) -> Option<([f64; 2], f64)> {
        let area = self.window?;
        let (m, _) = flat([0, 1, 2].map(|k| area.middle[k] - self.bend.axis[k]), self.bend.up);
        let (point, t) = self.bend.meet(origin, dir, dot(m, m).sqrt())?;
        let uv = self.bend.on_area(&area, point);
        (uv.iter().all(|v| (0.0..=1.0).contains(v))).then_some((uv, t))
    }

    /// `at`, the middle of a sign `height` tall, moved clear of the belt's bubbles and box toward
    /// the view (up from a belt at the bottom, down from one at the top) when it would stand in
    /// front of them: signs are drawn over everything, so the scale shown between the hands at hip
    /// height hid the bubbles (bluechetti's note on #18712). Elsewhere, or for a point or height
    /// that is no number, `at` as it is.
    pub fn clear_of(&self, at: [f64; 3], height: f64) -> [f64; 3] {
        if !(at.iter().all(|v| v.is_finite()) && height.is_finite() && height >= 0.0) {
            return at;
        }
        let half = self.bubble * 0.5;
        let (mut low, mut high, mut near) = (f64::INFINITY, f64::NEG_INFINITY, false);
        // A sign's words are a few times wider than it is tall.
        let reach = self.bubble + 4.0 * height;
        let spots = self.groups.iter().chain(&self.items).map(|p| (*p, half));
        for (p, up) in spots.chain(std::iter::once((self.panel.middle, self.panel.height * 0.5))) {
            if !p.iter().all(|v| v.is_finite()) {
                continue;
            }
            low = low.min(p[1] - up);
            high = high.max(p[1] + up);
            near |= (p[0] - at[0]).hypot(p[2] - at[2]) < reach;
        }
        let over = at[1] - height * 0.5 < high && at[1] + height * 0.5 > low;
        match (near && over, self.top) {
            (false, _) => at,
            (true, false) => [at[0], high + height * 0.5 + GAP, at[2]],
            (true, true) => [at[0], low - height * 0.5 - GAP, at[2]],
        }
    }
}

/// How far past the belt a sign moved clear of it stands (metres).
const GAP: f64 = 0.01;

#[cfg(test)]
mod tests {
    use super::*;

    /// The belt put in front of a head looking down −Z: its groups run left to right across the
    /// user's view, bend toward them, and a ray at the window's middle meets it there.
    #[test]
    fn the_belt_bends_toward_the_user_and_its_window_is_found() {
        let mut belt = Belt { window: true, ..Belt::default() };
        let side = solidcraft_ui_egui::vr_settings::BrowserSide::Left;
        let layout = belt.place([0.0, 1.6, 0.0], [0.0, 0.0, 1.0], BeltPlace::Bottom, 0.4, 0.35, 0.6, 0.045, 0, [None, None], (0.34, side));
        // Held and the hand turned a quarter about the vertical: the belt turns with it and stays
        // level.
        let start = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        belt.grab(1, ([0.2, 1.0, -0.3], start));
        let turned = [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
        let moved = belt.place(
            [0.0, 1.6, 0.0],
            [0.0, 0.0, 1.0],
            BeltPlace::Bottom,
            0.4,
            0.35,
            0.6,
            0.045,
            0,
            [None, Some(([0.2, 1.0, -0.3], turned))],
            (0.34, side),
        );
        let ends = (moved.groups[0], moved.groups[GROUPS.len() - 1]);
        assert!((ends.0[1] - ends.1[1]).abs() < 1e-9, "level: {ends:?}");
        assert!((ends.0[0] - ends.1[0]).abs() < (ends.0[2] - ends.1[2]).abs(), "turned a quarter: {ends:?}");
        let (first, last) = (layout.groups[0], layout.groups[GROUPS.len() - 1]);
        assert!(first[0] < last[0], "left to right: {first:?} {last:?}");
        let middle = layout.groups[GROUPS.len() / 2];
        assert!(first[2] > middle[2] && last[2] > middle[2], "the ends come toward the user");
        let window = layout.window.expect("open");
        assert!(window.middle[0] < first[0], "on the left");
        let head = [0.0, 1.6, 0.0];
        let to = unit([0, 1, 2].map(|k| window.middle[k] - head[k])).unwrap();
        let (uv, _) = layout.window_hit(head, to).expect("a ray at the window meets it");
        assert!((uv[0] - 0.5).abs() < 0.02 && (uv[1] - 0.5).abs() < 0.02, "{uv:?}");
    }

    /// Where the head is in these tests.
    const HEAD: [f64; 3] = [0.0, 1.6, 0.0];
    /// The way the head's back points: it looks down −Z.
    const BACK: [f64; 3] = [0.0, 0.0, 1.0];

    /// The Browser's window as the settings have it by default.
    fn window() -> (f64, solidcraft_ui_egui::vr_settings::BrowserSide) {
        (0.42, solidcraft_ui_egui::vr_settings::BrowserSide::Left)
    }

    /// `belt` placed for the head above, with the default drop, distance, curve and bubble, `count`
    /// items open and the hands as given.
    fn put(belt: &mut Belt, count: usize, hands: [Option<HandFrame>; 2]) -> Layout {
        belt.place(HEAD, BACK, BeltPlace::Bottom, 0.4, 0.35, 0.6, 0.045, count, hands, window())
    }

    /// `v` turned by `angle` (radians) about unit `axis` (right-handed).
    fn turn(axis: [f64; 3], angle: f64, v: [f64; 3]) -> [f64; 3] {
        let (sin, cos) = angle.sin_cos();
        let c = cross(axis, v);
        let along = dot(axis, v) * (1.0 - cos);
        [0, 1, 2].map(|k| v[k] * cos + c[k] * sin + axis[k] * along)
    }

    /// The length of `v`.
    fn length(v: [f64; 3]) -> f64 {
        dot(v, v).sqrt()
    }

    /// `a` − `b`.
    fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|k| a[k] - b[k])
    }

    /// Whether two bubbles of a layout, `bubble` tall and as wide as their picture, cover each
    /// other where they stand on the belt's face: nearer than their width across and than their
    /// height up the belt.
    fn overlap(layout: &Layout, a: [f64; 3], b: [f64; 3]) -> bool {
        let [w, h] = super::super::sign::BUBBLE_PX;
        let width = layout.bubble * f64::from(w) / f64::from(h);
        let (across, up) = flat(sub(a, b), layout.bend.up);
        length(across) < width && up.abs() < layout.bubble
    }

    /// The bug where a group's items covered each other: for every group and any number of items
    /// (past the most, only the most stand), the items stand in rows of [`ROW`] above the box,
    /// rows 1.2 bubbles apart, no two bubbles covering each other nor their hit spheres touching,
    /// for the default belt and the settings' extremes.
    #[test]
    fn a_groups_items_stand_in_rows_above_the_box_without_covering_each_other() {
        for (curve, bubble) in [(0.6, 0.045), (0.2, 0.045), (5.0, 0.045), (0.6, 0.015), (5.0, 0.015), (0.6, 0.15)] {
            for g in 0..GROUPS.len() {
                for count in (1..=12).chain([MAX_ITEMS]) {
                    let mut belt = Belt { open: Some(g), ..Belt::default() };
                    let layout = belt.place(HEAD, BACK, BeltPlace::Bottom, 0.4, 0.35, curve, bubble, count, [None, None], window());
                    let what = format!("curve {curve}, bubble {bubble}, group {g}, {count} items");
                    assert_eq!(layout.items.len(), count.min(MAX_ITEMS), "{what}");
                    let rise = |p: [f64; 3]| dot(sub(p, layout.bend.axis), layout.bend.up);
                    let top = rise(layout.panel.middle) + layout.panel.height * 0.5;
                    for (j, item) in layout.items.iter().enumerate() {
                        assert!(rise(*item) - bubble * 0.5 > top, "{what}: item {j} stands above the box");
                        for group in &layout.groups {
                            assert!(!overlap(&layout, *item, *group), "{what}: item {j} clear of the groups");
                        }
                        for (k, other) in layout.items.iter().enumerate().skip(j + 1) {
                            assert!(!overlap(&layout, *item, *other), "{what}: items {j} and {k} cover each other");
                            assert!(length(sub(*item, *other)) > 1.1 * bubble, "{what}: items {j} and {k} hit as one");
                            if k == j + ROW {
                                assert!((rise(*other) - rise(*item) - 1.2 * bubble).abs() < 1e-9, "{what}: rows 1.2 bubbles apart");
                            }
                            if k / ROW == j / ROW {
                                assert!((rise(*other) - rise(*item)).abs() < 1e-9, "{what}: one row is level");
                            }
                        }
                    }
                }
            }
        }
    }

    /// No group open, none of its items, or far more than a group holds: nothing stands, or only
    /// the most a group opens (the count is not trusted to size the layout).
    #[test]
    fn a_count_of_nothing_or_far_too_many_items_is_kept_to_what_a_group_holds() {
        let mut belt = Belt { open: Some(1), ..Belt::default() };
        assert!(put(&mut belt, 0, [None, None]).items.is_empty());
        assert_eq!(put(&mut belt, usize::MAX, [None, None]).items.len(), MAX_ITEMS);
        let mut closed = Belt::default();
        assert!(put(&mut closed, 5, [None, None]).items.is_empty(), "no group open");
        let mut past = Belt { open: Some(GROUPS.len() + 3), ..Belt::default() };
        let layout = put(&mut past, MAX_ITEMS, [None, None]);
        assert!(layout.items.iter().flatten().all(|v| v.is_finite()), "a group past the last still stands somewhere");
        // The groups' own items never ask for more than the belt draws.
        let state = State { designs: (0..50).map(|i| format!("Design {i}")).collect(), ..State::default() };
        for group in GROUPS {
            assert!(items(group, &state).len() <= MAX_ITEMS, "{group:?}");
        }
    }

    /// A held belt goes and turns with a hand that is moved, turned, tipped and rolled: its
    /// middle keeps its distance and side to the hand, its face turns with the hand, and its
    /// right stays level (it never leans to a side).
    #[test]
    fn a_held_belt_turns_with_a_tipped_rolled_hand_and_its_right_stays_level() {
        let mut belt = Belt::default();
        let first = put(&mut belt, 0, [None, None]);
        let looks = unit(sub(HEAD, first.panel.middle)).expect("the face looks at the head");
        let hand = [0.15, 1.05, -0.2];
        let start = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        belt.grab(0, (hand, start));
        assert_eq!(belt.held.map(|h| h.hand), Some(0));
        let offset = sub(first.panel.middle, hand);
        // Rolled about the hand's own forward, tipped about its right, turned about the vertical.
        let r = |v: [f64; 3]| turn([0.0, 1.0, 0.0], 1.2, turn([1.0, 0.0, 0.0], 0.6, turn([0.0, 0.0, 1.0], 0.5, v)));
        let to = [0.4, 1.3, 0.1];
        let moved = put(&mut belt, 0, [Some((to, start.map(r))), None]);
        let middle = moved.panel.middle;
        let expected = [0, 1, 2].map(|k| to[k] + r(offset)[k]);
        assert!(length(sub(middle, expected)) < 1e-9, "it goes with the hand: {middle:?} {expected:?}");
        let (left, right) = (moved.groups[0], moved.groups[GROUPS.len() - 1]);
        assert!((left[1] - right[1]).abs() < 1e-9, "level: {left:?} {right:?}");
        // Its right is square to its face turned with the hand, made level.
        let turned = r(looks);
        let facing = unit([turned[0], 0.0, turned[2]]).expect("level");
        let across = unit(sub(right, left)).expect("apart");
        let expected_right = unit(cross(facing.map(|v| -v), [0.0, 1.0, 0.0])).expect("right");
        assert!(dot(across, expected_right) > 0.99, "turned with the hand: {across:?} {expected_right:?}");
        // Its up is square to its right and to the face, tipped with the hand.
        let up = moved.bend.up;
        assert!(dot(up, expected_right).abs() < 1e-9 && dot(up, turned).abs() < 1e-9, "{up:?}");
        // Let go and still: it stays where the hand left it, as it was.
        belt.held = None;
        let left_there = put(&mut belt, 0, [None, None]);
        assert!(length(sub(left_there.panel.middle, middle)) < 1e-12 && left_there.bend == moved.bend);
    }

    /// A hand turned so the belt's face would look straight up: there is no level facing to take,
    /// so the belt keeps its last one and stays level.
    #[test]
    fn a_belt_turned_face_up_keeps_its_last_facing() {
        let mut belt = Belt::default();
        let first = put(&mut belt, 0, [None, None]);
        let looks = unit(sub(HEAD, first.panel.middle)).expect("the face looks at the head");
        let start = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let hand = [0.0, 1.0, -0.2];
        belt.grab(1, (hand, start));
        let axis = unit(cross(looks, [0.0, 1.0, 0.0])).expect("not already up");
        let angle = dot(looks, [0.0, 1.0, 0.0]).acos();
        let up = put(&mut belt, 0, [None, Some((hand, start.map(|v| turn(axis, angle, v))))]);
        let (left, right) = (up.groups[0], up.groups[GROUPS.len() - 1]);
        assert!((left[1] - right[1]).abs() < 1e-9, "level");
        assert!(left[0] < right[0], "still facing the user");
        assert!(up.groups.iter().flatten().all(|v| v.is_finite()));
    }

    /// The stick pushes a held belt away from the hand and pulls it closer along the line between
    /// them, never nearer than a hand's breadth; a belt not held is not pushed.
    #[test]
    fn a_held_belt_is_pushed_along_the_line_from_the_hand_never_into_it() {
        let mut belt = Belt::default();
        let first = put(&mut belt, 0, [None, None]);
        belt.push(0.5);
        assert_eq!(put(&mut belt, 0, [None, None]).panel.middle, first.panel.middle, "not held: not pushed");
        let hand = [0.1, 1.0, -0.1];
        let start = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let hands = [None, Some((hand, start))];
        belt.grab(1, (hand, start));
        let before = sub(first.panel.middle, hand);
        belt.push(0.1);
        let after = sub(put(&mut belt, 0, hands).panel.middle, hand);
        assert!((length(after) - length(before) - 0.1).abs() < 1e-9, "{} → {}", length(before), length(after));
        assert!(dot(unit(after).unwrap(), unit(before).unwrap()) > 1.0 - 1e-12, "along the same line");
        belt.push(-10.0);
        assert!((length(sub(put(&mut belt, 0, hands).panel.middle, hand)) - length(after)).abs() < 1e-12, "not through the hand");
        belt.push(0.09 - length(after));
        let near = length(sub(put(&mut belt, 0, hands).panel.middle, hand));
        assert!((near - 0.09).abs() < 1e-9, "{near}");
        belt.push(-0.02);
        let nearer = length(sub(put(&mut belt, 0, hands).panel.middle, hand));
        assert!((nearer - 0.09).abs() < 1e-9, "never nearer than a hand's breadth: {nearer}");
    }

    /// The lock stands right of the handle, apart from it: a ray on one is never on the other.
    /// It turns only on a whole click, Select pressed and let go with the ray on it; a press
    /// dragged off it, or one that went down elsewhere, turns nothing. Locked, the belt stays
    /// where it stands: a hand holding it (by its handle, a bubble or its window) moves, turns
    /// and pushes nothing. Unlocked while still held, it goes on with the hand from where it
    /// stands, without a jump.
    #[test]
    fn a_locked_belt_stays_where_it_stands_and_its_lock_turns_on_a_whole_click() {
        let mut belt = Belt::default();
        let first = put(&mut belt, 0, [None, None]);
        let ray = |p: [f64; 3]| first.hit(HEAD, unit(sub(p, HEAD)).expect("apart"));
        let (on_lock, on_handle) = (ray(first.lock), ray(first.handle));
        assert_eq!((on_lock.map(|h| h.0), on_handle.map(|h| h.0)), (Some(Spot::Lock), Some(Spot::Handle)));
        let right = unit(sub(first.groups[GROUPS.len() - 1], first.groups[0])).expect("apart");
        assert!(dot(sub(first.lock, first.handle), right) > first.bubble * 0.9, "right of the handle");
        // A whole click: pressed on the lock, held, let go on it.
        belt.hover[1] = on_lock;
        assert!(!belt.lock_select(1, true, true) && !belt.lock_select(1, true, false), "not while held");
        assert!(belt.lock_select(1, false, false) && belt.locked, "let go on it: locked");
        assert!(!belt.lock_select(1, false, false) && belt.locked, "once a click");
        // Held, moved, turned and pushed: it stays as it stands.
        let start = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        belt.grab(0, ([0.1, 1.0, -0.1], start));
        assert_eq!(belt.held.map(|h| h.hand), Some(0), "the hand has it, so it holds nothing else");
        let (to, turned) = ([0.4, 1.3, 0.1], start.map(|v| turn([0.0, 1.0, 0.0], 0.8, v)));
        belt.push(0.3);
        let still = put(&mut belt, 0, [Some((to, turned)), None]);
        assert_eq!((still.panel.middle, still.bend), (first.panel.middle, first.bend), "locked: not moved nor turned");
        belt.push(-0.2);
        assert_eq!(put(&mut belt, 0, [Some((to, turned)), None]).panel.middle, first.panel.middle, "nor pushed");
        // Unlocked with the hand still on it: it goes on with the hand from where it stands.
        belt.lock_select(1, true, true);
        assert!(belt.lock_select(1, false, false) && !belt.locked, "unlocked");
        let again = put(&mut belt, 0, [Some((to, turned)), None]);
        assert!(length(sub(again.panel.middle, first.panel.middle)) < 1e-9, "no jump: {:?}", again.panel.middle);
        let moved = put(&mut belt, 0, [Some(([to[0] + 0.1, to[1], to[2]], turned)), None]);
        assert!((moved.panel.middle[0] - first.panel.middle[0] - 0.1).abs() < 1e-9, "then with the hand: {:?}", moved.panel.middle);
        belt.held = None;
        // Pressed on the lock and dragged off it before letting go: nothing.
        let first = put(&mut belt, 0, [None, None]);
        let ray = |p: [f64; 3]| first.hit(HEAD, unit(sub(p, HEAD)).expect("apart"));
        belt.hover[1] = ray(first.lock);
        belt.lock_select(1, true, true);
        belt.hover[1] = ray(first.handle);
        belt.lock_select(1, true, false);
        assert!(!belt.lock_select(1, false, false) && !belt.locked, "let go off it");
        // Pressed elsewhere and let go on the lock: nothing either; nor is one hand's press the
        // other's click.
        belt.lock_select(1, true, true);
        belt.hover[1] = ray(first.lock);
        assert!(!belt.lock_select(1, false, false) && !belt.locked, "went down elsewhere");
        belt.hover[0] = ray(first.lock);
        belt.lock_select(1, true, true);
        assert!(!belt.lock_select(0, false, false) && !belt.locked, "the other hand never pressed");
        assert!(!belt.lock_select(7, false, true), "a hand that is not one");
    }

    /// A head, hand or push that is not a number leaves the belt where it was: it is not taken by
    /// a hand whose pose is not one, does not follow one, and a first place at a head that is
    /// not one is tried again next frame.
    #[test]
    fn a_pose_or_push_that_is_not_a_number_leaves_the_belt_where_it_was() {
        let nan = [f64::NAN; 3];
        let mut belt = Belt::default();
        let lost = belt.place(nan, BACK, BeltPlace::Bottom, 0.4, 0.35, 0.6, 0.045, 0, [None, None], window());
        assert!(lost.hit(HEAD, [0.0, 0.0, -1.0]).is_none(), "nothing to hit");
        let first = put(&mut belt, 0, [None, None]);
        assert!(first.panel.middle.iter().all(|v| v.is_finite()), "placed once the head is known");
        let start = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        belt.grab(0, (nan, start));
        belt.grab(0, ([0.0, 1.0, 0.0], [nan, [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]));
        assert!(belt.held.is_none(), "a lost hand takes nothing");
        let hand = [0.0, 1.0, -0.1];
        belt.grab(0, (hand, start));
        for frame in [(nan, start), (hand, [nan; 3]), ([f64::INFINITY, 0.0, 0.0], start)] {
            let layout = put(&mut belt, 0, [Some(frame), None]);
            assert_eq!(layout.panel.middle, first.panel.middle, "{frame:?}");
        }
        for step in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            belt.push(step);
            assert_eq!(put(&mut belt, 0, [Some((hand, start)), None]).panel.middle, first.panel.middle, "{step}");
        }
        // A frame with a lost hand on the other side changes nothing either.
        assert_eq!(put(&mut belt, 0, [Some((hand, start)), Some((nan, [nan; 3]))]).panel.middle, first.panel.middle);
    }

    /// The ray finds the bubble it passes through (a group, an open item, the handle), a hand
    /// inside a bubble touches it, and a ray past them all, away from them or from nowhere finds
    /// nothing.
    #[test]
    fn a_ray_or_a_touch_finds_the_bubble_it_is_on() {
        let mut belt = Belt { open: Some(2), ..Belt::default() };
        let layout = put(&mut belt, 6, [None, None]);
        let at = |p: [f64; 3]| unit(sub(p, HEAD)).expect("apart");
        for (g, p) in layout.groups.iter().enumerate() {
            let (spot, t) = layout.hit(HEAD, at(*p)).expect("hit");
            assert_eq!(spot, Spot::Group(g));
            assert!((t - length(sub(*p, HEAD))).abs() < 1e-9);
        }
        for (j, p) in layout.items.iter().enumerate() {
            assert_eq!(layout.hit(HEAD, at(*p)).map(|h| h.0), Some(Spot::Item(j)));
        }
        assert_eq!(layout.hit(HEAD, at(layout.handle)).map(|h| h.0), Some(Spot::Handle));
        assert_eq!(layout.hit(HEAD, at(layout.lock)).map(|h| h.0), Some(Spot::Lock), "the lock, beside the handle");
        let inside = [layout.groups[3][0] + 0.01, layout.groups[3][1], layout.groups[3][2]];
        assert_eq!(layout.hit(inside, [0.0, 1.0, 0.0]), Some((Spot::Group(3), 0.0)), "a touch");
        assert!(layout.hit(HEAD, [0.0, 1.0, 0.0]).is_none(), "looking up");
        assert!(layout.hit(HEAD, at(layout.groups[2]).map(|v| -v)).is_none(), "looking away");
        assert!(layout.hit([f64::NAN; 3], [0.0, 0.0, -1.0]).is_none());
        assert!(layout.hit(HEAD, [f64::NAN; 3]).is_none());
    }

    /// A point on the curve at a distance along it and up it: the ray from the axis toward it
    /// meets the curve there, and the point is found on an area bent onto the curve as far across
    /// and down as it is from the area's middle.
    #[test]
    fn a_point_on_the_curve_is_met_by_a_ray_and_found_on_its_area() {
        let bend = Bend { axis: [0.0, 1.0, 0.0], up: [0.0, 1.0, 0.0] };
        let toward = [0.0, 0.0, 1.0];
        let radius = 0.6;
        let area = Area { middle: bend.at(toward, radius, 0.0, 0.0), width: 0.4, height: 0.3 };
        assert!(length(sub(area.middle, [0.0, 1.0, -0.6])) < 1e-12, "in front of the axis");
        for along in [-0.3, -0.1, 0.0, 0.05, 0.2] {
            for rise in [-0.15, 0.0, 0.1] {
                let p = bend.at(toward, radius, along, rise);
                let from = [0.0, 1.0 + rise * 0.5, 0.0];
                let (met, t) = bend.meet(from, unit(sub(p, from)).unwrap(), radius).expect("met");
                assert!(length(sub(met, p)) < 1e-9 && (t - length(sub(p, from))).abs() < 1e-9, "{along} {rise}");
                let uv = bend.on_area(&area, p);
                let expected = [0.5 + along / area.width, 0.5 - rise / area.height];
                assert!((uv[0] - expected[0]).abs() < 1e-9 && (uv[1] - expected[1]).abs() < 1e-9, "{uv:?} {expected:?}");
            }
        }
        // Along the axis, or from nowhere, the ray meets nothing; a point on the axis is on no area.
        assert!(bend.meet([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], radius).is_none());
        assert!(bend.meet([f64::NAN; 3], [0.0, 0.0, -1.0], radius).is_none());
        assert!(bend.meet([0.0, 1.0, 0.0], [0.0, 0.0, -1.0], f64::NAN).is_none());
        assert!(bend.on_area(&area, [0.0, 2.0, 0.0]).iter().all(|v| v.is_nan()));
    }

    /// The Browser's window is hit only inside it: near its corners inside, not past its edges,
    /// not while it is closed, and not by a ray that is not one.
    #[test]
    fn the_browsers_window_is_hit_only_inside_it() {
        let mut belt = Belt { window: true, ..Belt::default() };
        let layout = put(&mut belt, 0, [None, None]);
        let area = layout.window.expect("open");
        let strips = super::super::bent(area.middle, &layout.bend, area.width, area.height).expect("a board");
        let (first, last) = (strips[0].0, strips[strips.len() - 1].0);
        // Just inside each corner (top left, top right, bottom right, bottom left), and just past.
        let corners = [first[0], last[1], last[2], first[3]];
        for (corner, uv) in corners.iter().zip([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]) {
            let towards = sub(area.middle, *corner);
            let inside = [0, 1, 2].map(|k| corner[k] + towards[k] * 0.02);
            let outside = [0, 1, 2].map(|k| corner[k] - towards[k] * 0.02);
            let (hit, _) = layout.window_hit(HEAD, unit(sub(inside, HEAD)).unwrap()).expect("inside");
            assert!((hit[0] - uv[0]).abs() < 0.03 && (hit[1] - uv[1]).abs() < 0.03, "{hit:?} {uv:?}");
            assert!(layout.window_hit(HEAD, unit(sub(outside, HEAD)).unwrap()).is_none(), "past {uv:?}");
        }
        let to = unit(sub(area.middle, HEAD)).unwrap();
        assert!(layout.window_hit(HEAD, to.map(|v| -v)).is_none(), "looking away");
        assert!(layout.window_hit(HEAD, [f64::NAN; 3]).is_none());
        assert!(layout.window_hit([f64::NAN; 3], to).is_none());
        belt.window = false;
        assert!(put(&mut belt, 0, [None, None]).window_hit(HEAD, to).is_none(), "closed");
    }

    /// The window resized for the session (`window_frame`) grows and shrinks about the middle the
    /// settings' size gives it; a size that is not one is left out. A point of the window found
    /// across and down it ([`Bend::on_area`]) is put back there by [`Bend::on_curve`], past its
    /// edges too (where its controls stand).
    #[test]
    fn a_resized_window_keeps_its_middle_and_its_points_go_back_where_they_were() {
        let mut belt = Belt { window: true, ..Belt::default() };
        let usual = put(&mut belt, 0, [None, None]).window.expect("open");
        belt.window_size = Some([0.5, 0.6]);
        let resized = put(&mut belt, 0, [None, None]).window.expect("open");
        assert_eq!((resized.width, resized.height), (0.5, 0.6));
        assert!(length(sub(resized.middle, usual.middle)) < 1e-12, "about its middle");
        belt.window_size = Some([f64::NAN, 0.6]);
        assert_eq!(put(&mut belt, 0, [None, None]).window.map(|w| w.width), Some(usual.width));
        let layout = put(&mut belt, 0, [None, None]);
        for uv in [[0.5, 0.5], [0.1, 0.9], [0.5, 1.2], [-0.1, -0.05]] {
            let p = layout.bend.on_curve(&usual, uv, 0.0).expect("a point");
            let back = layout.bend.on_area(&usual, p);
            assert!((back[0] - uv[0]).abs() < 1e-9 && (back[1] - uv[1]).abs() < 1e-9, "{uv:?} {back:?}");
        }
        let lifted = layout.bend.on_curve(&usual, [0.5, 0.5], 0.01).expect("a point");
        assert!((length(sub(lifted, usual.middle)) - 0.01).abs() < 1e-9, "lifted toward the axis");
    }

    /// The scale between the hands, at belt height in front of the bubbles, moves up clear of
    /// them; above the belt, off to the side, or no number at all, it stays where it is.
    #[test]
    fn a_sign_in_front_of_the_belt_moves_up_clear_of_it() {
        let mut belt = Belt::default();
        let layout = put(&mut belt, 3, [None, None]);
        let height = 0.03;
        let top = layout.groups.iter().chain(&layout.items).map(|p| p[1] + layout.bubble * 0.5).fold(f64::NEG_INFINITY, f64::max);
        let on = layout.groups[0];
        let moved = layout.clear_of(on, height);
        assert!(moved[1] - height * 0.5 >= top.max(layout.panel.middle[1] + layout.panel.height * 0.5) - 1e-9, "{moved:?} over the belt's top {top}");
        assert_eq!([moved[0], moved[2]], [on[0], on[2]], "only up");
        let above = [on[0], moved[1] + 0.2, on[2]];
        assert_eq!(layout.clear_of(above, height), above);
        let aside = [on[0] + 3.0, on[1], on[2]];
        assert_eq!(layout.clear_of(aside, height), aside);
        let lost = [f64::NAN, on[1], on[2]];
        assert!(layout.clear_of(lost, height)[0].is_nan());
        assert_eq!(layout.clear_of(on, f64::NAN), on);
    }

    /// `belt` placed for the head above at `at`, with the default drop, distance, curve and
    /// bubble, `count` items open, no hands, and the Browser's window on `side`.
    fn put_at(belt: &mut Belt, at: BeltPlace, count: usize, side: solidcraft_ui_egui::vr_settings::BrowserSide) -> Layout {
        belt.place(HEAD, BACK, at, 0.4, 0.35, 0.6, 0.045, count, [None, None], (0.42, side))
    }

    /// How far `p` is up the belt's face from its box's middle (metres, along its up).
    fn rise(layout: &Layout, p: [f64; 3]) -> f64 {
        dot(sub(p, layout.panel.middle), layout.bend.up)
    }

    /// At the top (the default) the belt stands [`TOP_DEGREES`] above the level of the eyes, as
    /// far in front as at the bottom, within an arm's reach; at the bottom, 0.4 m below the eyes
    /// as before. Either way its face looks at the eyes (its curve's axis is toward them, its up
    /// square to the way to them), its groups level, and the eyes' ray finds each group.
    #[test]
    fn a_belt_at_the_top_stands_above_the_eyes_and_one_at_the_bottom_below_both_facing_them() {
        use solidcraft_ui_egui::vr_settings::{BrowserSide, VrSettings};
        assert_eq!(VrSettings::default().belt_place, BeltPlace::Top, "the top by default");
        for at in [BeltPlace::Top, BeltPlace::Bottom] {
            let mut belt = Belt::default();
            let layout = put_at(&mut belt, at, 0, BrowserSide::Left);
            let middle = layout.panel.middle;
            let up = middle[1] - HEAD[1];
            let ahead = -middle[2];
            assert!((ahead - 0.35).abs() < 1e-9 && middle[0].abs() < 1e-9, "{at:?}: 0.35 m ahead: {middle:?}");
            match at {
                BeltPlace::Top => {
                    let angle = up.atan2(ahead).to_degrees();
                    assert!((angle - TOP_DEGREES).abs() < 1e-9 && (15.0..=20.0).contains(&angle), "above the eyes: {angle}°");
                    assert!(length(sub(middle, HEAD)) < 0.45, "within reach: {middle:?}");
                }
                BeltPlace::Bottom => assert!(length(sub(middle, [0.0, 1.2, -0.35])) < 1e-9, "below the eyes as before: {middle:?}"),
            }
            let to_eyes = unit(sub(HEAD, middle)).expect("apart");
            assert!(dot(to_eyes, layout.bend.up).abs() < 1e-9, "{at:?}: its up square to the way to the eyes");
            assert!(dot(unit(sub(layout.bend.axis, middle)).expect("apart"), to_eyes) > 1.0 - 1e-9, "{at:?}: it faces the eyes");
            let (first, last) = (layout.groups[0], layout.groups[GROUPS.len() - 1]);
            assert!((first[1] - last[1]).abs() < 1e-9 && first[0] < last[0], "{at:?}: level, left to right");
            for (g, p) in layout.groups.iter().enumerate() {
                assert_eq!(layout.hit(HEAD, unit(sub(*p, HEAD)).expect("apart")).map(|h| h.0), Some(Spot::Group(g)), "{at:?}");
            }
            assert!(layout.top == (at == BeltPlace::Top));
        }
    }

    /// At the top, a group's items hang below the box, toward the view, as the bottom's rise
    /// above it; the handle stays under the box.
    #[test]
    fn a_belt_at_the_tops_items_hang_below_it() {
        use solidcraft_ui_egui::vr_settings::BrowserSide;
        for g in 0..GROUPS.len() {
            let mut belt = Belt { open: Some(g), ..Belt::default() };
            let layout = put_at(&mut belt, BeltPlace::Top, MAX_ITEMS, BrowserSide::Left);
            let bottom = -layout.panel.height * 0.5;
            for (j, item) in layout.items.iter().enumerate() {
                assert!(rise(&layout, *item) + layout.bubble * 0.5 < bottom, "group {g}, item {j} below the box");
                assert!(item[1] < layout.panel.middle[1], "group {g}, item {j} lower in the room");
                for group in &layout.groups {
                    assert!(!overlap(&layout, *item, *group), "group {g}: item {j} clear of the groups");
                }
            }
            assert!(rise(&layout, layout.handle) < bottom, "the handle under the box");
        }
    }

    /// The Browser's window (as the settings put it, on the left) hangs from a belt at the top:
    /// left of the belt, its top level with the box's top, the rest below it; on the right, the
    /// same on the right; the middle choice puts it under the box. At the bottom it stands as
    /// before: its bottom level with the box's, or over the box.
    #[test]
    fn the_browsers_window_hangs_from_a_belt_at_the_top_and_rises_from_one_at_the_bottom() {
        use solidcraft_ui_egui::vr_settings::BrowserSide;
        let mut belt = Belt { window: true, ..Belt::default() };
        let layout = put_at(&mut belt, BeltPlace::Top, 0, BrowserSide::Left);
        let window = layout.window.expect("open");
        let (half, box_half) = (window.height * 0.5, layout.panel.height * 0.5);
        let middle = layout.panel.middle;
        assert!(window.middle[0] < layout.groups[0][0] && window.middle[1] < middle[1], "below and left of the belt: {window:?}");
        assert!((rise(&layout, window.middle) + half - box_half).abs() < 1e-9, "its top level with the box's");
        assert!(window.middle[1] < HEAD[1], "its middle below the eyes");
        let right = put_at(&mut Belt { window: true, ..Belt::default() }, BeltPlace::Top, 0, BrowserSide::Right).window.expect("open");
        assert!(right.middle[0] > layout.groups[GROUPS.len() - 1][0] && (rise(&layout, right.middle) + half - box_half).abs() < 1e-9, "{right:?}");
        let under = put_at(&mut Belt { window: true, ..Belt::default() }, BeltPlace::Top, 0, BrowserSide::Above).window.expect("open");
        assert!(under.middle[0].abs() < 1e-9 && rise(&layout, under.middle) + half < -box_half, "under the box: {under:?}");
        // At the bottom: as before.
        let low = put_at(&mut Belt { window: true, ..Belt::default() }, BeltPlace::Bottom, 0, BrowserSide::Left);
        let w = low.window.expect("open");
        let gap = low.bubble * 0.4;
        let along = -(low.panel.width + w.width) * 0.5 - gap;
        let expected = low.bend.at(unit(sub(low.bend.axis, low.panel.middle)).expect("apart"), 0.6, along, (w.height - low.panel.height) * 0.5);
        assert!(length(sub(w.middle, expected)) < 1e-9, "{w:?} {expected:?}");
        assert!((rise(&low, w.middle) - half + box_half).abs() < 1e-9, "its bottom level with the box's");
        let over = put_at(&mut Belt { window: true, ..Belt::default() }, BeltPlace::Bottom, 0, BrowserSide::Above).window.expect("open");
        assert!(rise(&low, over.middle) - half > box_half, "over the box: {over:?}");
    }

    /// The place changed in Options: the belt is put in front of the user again where it now
    /// goes (a hand holding it lets go), and the Browser's window comes with it, unless the user
    /// moved it into the room, where it stays.
    #[test]
    fn a_changed_place_moves_the_belt_and_leaves_a_moved_window_where_it_was() {
        use solidcraft_ui_egui::vr_settings::BrowserSide;
        let mut belt = Belt { window: true, ..Belt::default() };
        let top = put_at(&mut belt, BeltPlace::Top, 0, BrowserSide::Left);
        assert_eq!(belt.at, Some(BeltPlace::Top));
        // Held and moved: it stays where it was moved while the place stays.
        let hand = [0.1, 1.5, -0.2];
        let start = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        belt.grab(1, (hand, start));
        let moved =
            belt.place(HEAD, BACK, BeltPlace::Top, 0.4, 0.35, 0.6, 0.045, 0, [None, Some(([0.3, 1.4, -0.3], start))], (0.42, BrowserSide::Left));
        assert!(length(sub(moved.panel.middle, top.panel.middle)) > 0.1);
        let bottom = put_at(&mut belt, BeltPlace::Bottom, 0, BrowserSide::Left);
        assert!(belt.held.is_none(), "let go");
        assert!(length(sub(bottom.panel.middle, [0.0, 1.2, -0.35])) < 1e-9, "in front again, at the bottom: {:?}", bottom.panel.middle);
        let back = put_at(&mut belt, BeltPlace::Top, 0, BrowserSide::Left);
        assert!(length(sub(back.panel.middle, top.panel.middle)) < 1e-12, "back at the top");
        // A window moved into the room stays there.
        let place = super::super::options::Place::facing(HEAD, [0.5, 1.5, -0.5], [0.26, 0.42]).expect("a place");
        belt.window_place = Some(place);
        put_at(&mut belt, BeltPlace::Bottom, 0, BrowserSide::Left);
        assert_eq!(belt.window_place, Some(place));
    }

    /// At the top, a sign in front of the belt moves down clear of it (up would be out of view).
    #[test]
    fn a_sign_in_front_of_a_belt_at_the_top_moves_down_clear_of_it() {
        use solidcraft_ui_egui::vr_settings::BrowserSide;
        let mut belt = Belt { open: Some(2), ..Belt::default() };
        let layout = put_at(&mut belt, BeltPlace::Top, 3, BrowserSide::Left);
        let height = 0.03;
        let low = layout.groups.iter().chain(&layout.items).map(|p| p[1] - layout.bubble * 0.5).fold(f64::INFINITY, f64::min);
        let on = layout.groups[2];
        let moved = layout.clear_of(on, height);
        assert!(moved[1] + height * 0.5 <= low.min(layout.panel.middle[1] - layout.panel.height * 0.5) + 1e-9, "{moved:?} under the belt {low}");
        assert_eq!([moved[0], moved[2]], [on[0], on[2]], "only down");
        let below = [on[0], moved[1] - 0.2, on[2]];
        assert_eq!(layout.clear_of(below, height), below);
    }

    /// A folder of its own for a test, empty.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("solidcraft-belt-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        dir
    }

    /// The files of a kind in both folders are listed by name (no extension), newest first, as
    /// many as asked: not other files, folders named like them, or a file given twice (its
    /// folder given twice); a folder that is not there gives nothing, not an error. File's own
    /// items, and Picture's and Export…'s lists in their place.
    #[test]
    fn files_of_a_kind_are_listed_from_both_folders_newest_first() {
        let (shared, saved) = (scratch("shared"), scratch("saved"));
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        let write = |dir: &std::path::Path, name: &str, age: u64| {
            let path = dir.join(name);
            std::fs::write(&path, "{}").expect("written");
            let file = std::fs::File::options().write(true).open(&path).expect("open");
            file.set_modified(old + std::time::Duration::from_secs(age)).expect("dated");
        };
        write(&shared, "Rover-v7.solidcraft", 30);
        write(&shared, "notes.txt", 50);
        write(&shared, "Old.SC", 10);
        write(&saved, "Bracket.sc", 40);
        write(&saved, "plate.step", 60);
        std::fs::create_dir_all(shared.join("folder.solidcraft")).expect("a folder");
        let missing = shared.join("not-there");
        let folders = [shared.clone(), saved.clone(), missing.clone(), shared.clone()];
        let designs = |folders: &[std::path::PathBuf], most| files_of(folders, most, &solidcraft_engine::io::DESIGN_EXTS);
        let files = designs(&folders, MAX_ITEMS);
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Bracket", "Rover-v7", "Old"], "newest first, designs only, each once");
        assert_eq!(std::path::Path::new(&files[1].path), shared.join("Rover-v7.solidcraft"));
        assert_eq!(designs(&folders, 2).len(), 2, "capped: the newest");
        assert!(designs(&[missing], MAX_ITEMS).is_empty(), "a folder that is not there: nothing");
        // File's own items: Save, Save As…, Export…, Close, Picture, then Open (Open's window
        // lists the designs).
        let own: Vec<Act> = items(Group::File, &State::default()).iter().map(|i| i.act).collect();
        assert_eq!(own, [Act::Save, Act::SaveAs, Act::Export, Act::Close, Act::Picture, Act::Open]);
        // Picture's files listed in place of File's items, each placing its own.
        let state = State { files: Some(files.iter().map(|f| f.name.clone()).collect()), pictures: true, ..State::default() };
        let listed = items(Group::File, &state);
        assert_eq!(listed.iter().map(|i| i.act).collect::<Vec<_>>(), [Act::PictureFile(0), Act::PictureFile(1), Act::PictureFile(2)]);
        let many = State { files: Some((0..20).map(|i| format!("D{i}")).collect()), ..State::default() };
        assert_eq!(items(Group::File, &many).len(), MAX_ITEMS);
        // Export…'s kinds of file, each exporting as its own.
        let kinds = items(Group::File, &State { exports: true, ..State::default() });
        assert_eq!(kinds.len(), EXPORTS.len().min(MAX_ITEMS));
        assert_eq!(kinds.first().map(|i| (i.act, i.words.as_str())), Some((Act::ExportAs(0), "STEP")));
        assert!(kinds.iter().any(|i| i.words == "STL") && kinds.iter().any(|i| i.words == "3MF"));
        let _ = std::fs::remove_dir_all(&shared);
        let _ = std::fs::remove_dir_all(&saved);
    }

    /// While a design File › Open picked loads, its hand says so (with the features rebuilt once
    /// known); answered, it says it is open or why not, once, and the belt lets go of it.
    #[test]
    fn the_hand_that_picked_a_design_says_how_its_opening_goes() {
        solidcraft_ui_egui::i18n::install();
        let mut belt = Belt::default();
        assert_eq!(opening_news(&mut belt, None), None, "nothing opening");
        let (tell, reply) = std::sync::mpsc::channel();
        belt.opening = Some(Opening { hand: 1, name: "Rover-v7".into(), path: "/d/Rover-v7.solidcraft".into(), reply });
        let (hand, words) = opening_news(&mut belt, Some((120, 1395))).expect("loading");
        assert_eq!(hand, 1);
        assert!(words.contains("Rover-v7") && words.contains("120") && words.contains("1395"), "{words}");
        assert!(opening_news(&mut belt, None).is_some_and(|(_, w)| w.contains("Rover-v7")), "still loading");
        tell.send(serde_json::json!({"ok": false, "error": "the file is from a newer version"})).expect("sent");
        let (_, failed) = opening_news(&mut belt, None).expect("answered");
        assert!(failed.contains("newer version"), "{failed}");
        assert!(belt.opening.is_none() && opening_news(&mut belt, None).is_none(), "said once");
        let (tell, reply) = std::sync::mpsc::channel();
        belt.opening = Some(Opening { hand: 0, name: "Bracket".into(), path: "/d/Bracket.sc".into(), reply });
        tell.send(serde_json::json!({"ok": true})).expect("sent");
        let opened = solidcraft_ui_text::format("vr.belt_opened", &[("name", "Bracket")]);
        assert_eq!(opening_news(&mut belt, None), Some((0, opened)));
        // A load dropped unanswered says it did not open.
        let (tell, reply) = std::sync::mpsc::channel::<serde_json::Value>();
        belt.opening = Some(Opening { hand: 0, name: "Gone".into(), path: "/d/Gone.sc".into(), reply });
        drop(tell);
        assert!(opening_news(&mut belt, None).is_some() && belt.opening.is_none());
    }
}
