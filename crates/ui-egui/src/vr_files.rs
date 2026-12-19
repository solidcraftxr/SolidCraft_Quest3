//! The headset's file window (docs/vr.md): SolidCraft's own file pickers, answered in the room.
//!
//! A host whose pickers cannot be seen in the headset (the headset app has none; the desktop's
//! open on its monitor) gives [`Services::vr_files`] the places a person keeps files in and calls
//! [`install`]. Every picker the app then asks for (Open, Insert Mesh's several files, a folder
//! setting, a plugin field's Browse, Save As, an export) is a [`Request`] here: the headset shows
//! it as a window of folders and files ([`show`], drawn in its Options window), and answers it
//! when the person picks or cancels. The app's own code waits for that answer as it waits for a
//! native dialog (`file_picker`), so every feature that asks for a file works in the headset
//! unchanged. A host with pickers of its own keeps them while no VR session is running
//! ([`Shared::set_active`]).
//!
//! A folder is read when the window opens on it, when it moves to another folder or another kind
//! of file, and on Refresh: never on a frame of its own. Browsing stays inside the places'
//! folders, where the host names them ([`Shared::new`]): a headset's app reaches only its own
//! files and its shared folder.

use std::cell::RefCell;
use std::future::Future;
use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use egui::{Sense, vec2};
use serde_json::Value;
use solidcraft_theme::Tokens;

use crate::{FilePickerFuture, FilesPickerFuture, OpenFilter, Services, SolveApp};

/// What a place holds: a request starts in the place for what it asks ([`Request::purpose`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Designs: where a design is saved, and where Open starts.
    Designs,
    /// Exported files (STL, 3MF, STEP, ...): where an export is saved.
    Exports,
    /// Pictures, where a picture to place is looked for.
    Pictures,
    /// Anything else.
    Other,
}

/// A folder the window offers to jump to: what it holds, its name (a text key) and where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub kind: Kind,
    pub label: &'static str,
    pub path: PathBuf,
}

/// What a request asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// One file to open.
    #[default]
    Open,
    /// One file or more (Insert Mesh, the agent chat's files).
    OpenMany,
    /// A folder (a folder setting, a plugin field's Browse).
    Folder,
    /// Where to save a file: a folder and a name.
    Save,
}

/// What the app asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Request {
    pub mode: Mode,
    /// The kinds of file offered, the first shown first: the groups the command named, none for
    /// what Open opens. Save: one group, the extensions the file may be saved as.
    pub filters: Vec<OpenFilter>,
    /// Save: the name offered, with its extension.
    pub name: String,
    /// Folder: where it starts (`None`: where the last one ended).
    pub start: Option<PathBuf>,
}

/// The extensions of the pictures a person places (`canvas.insert` and the like ask for these).
const PICTURE_EXTS: [&str; 6] = ["png", "jpg", "jpeg", "svg", "webp", "bmp"];

/// Whether `extension` (any case) is a design's or a drawing file's: saved among the designs.
fn is_design_extension(extension: &str) -> bool {
    use solidcraft_engine::io;
    let e = extension.to_ascii_lowercase();
    io::formats::DESIGN_SAVE_EXTS.contains(&e.as_str()) || io::DESIGN_EXTS.contains(&e.as_str()) || e == io::DRAWING_EXT
}

impl Request {
    /// The kind of place it starts in: a design's save among the designs, any other save among
    /// the exports, a picture among the pictures, anything else among the designs.
    pub fn purpose(&self) -> Kind {
        let extensions = OpenFilter::every(&self.filters);
        let named = !extensions.is_empty() && !extensions.iter().any(|e| e == "*");
        match self.mode {
            Mode::Save if named && extensions.iter().all(|e| is_design_extension(e)) => Kind::Designs,
            Mode::Save => Kind::Exports,
            Mode::Open | Mode::OpenMany if named && extensions.iter().all(|e| PICTURE_EXTS.contains(&e.to_ascii_lowercase().as_str())) => {
                Kind::Pictures
            }
            Mode::Open | Mode::OpenMany | Mode::Folder => Kind::Designs,
        }
    }

    /// Save: the extensions the file may be saved as, lower case, each once.
    fn save_extensions(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in OpenFilter::every(&self.filters) {
            let e = e.trim_start_matches('.').to_ascii_lowercase();
            if !e.is_empty() && e != "*" && !out.contains(&e) {
                out.push(e);
            }
        }
        out
    }
}

/// A request answered, for the headset to say what came of it: its number, what it asked, the
/// paths chosen (none: cancelled), and the status line as it was when it was answered (what the
/// work it starts says next is another).
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    pub serial: u64,
    pub mode: Mode,
    pub paths: Vec<String>,
    pub status: Option<(String, f64, bool)>,
}

/// The window's state for the request it shows, kept between its passes.
#[derive(Clone, Debug, Default)]
struct Browse {
    serial: u64,
    folder: PathBuf,
    listing: Listing,
    /// Which of the request's kinds of file shows ([`groups`]).
    group: usize,
    chosen: Vec<PathBuf>,
    /// Save: the name typed (without its extension), and the extension chosen.
    name: String,
    extension: String,
    /// The keyboard types capitals.
    capitals: bool,
}

#[derive(Default)]
struct Inner {
    places: Vec<Place>,
    /// Browsing stays under these folders; none: anywhere.
    roots: Vec<PathBuf>,
    serial: u64,
    asked: Option<(u64, Request)>,
    answered: Option<(u64, Vec<String>)>,
    waker: Option<Waker>,
    browse: Option<Browse>,
    /// Where the window last ended for each kind of request, this session.
    last: Vec<(Kind, PathBuf)>,
    /// The next save is answered at once, in the designs place ([`save_quick`]).
    quick: bool,
    /// A VR session is running: the host's own pickers, where it has any, give way to the window.
    active: bool,
    picked: Option<Picked>,
    /// The belt's Open: the file chosen and where its load answers ([`open_design`]).
    opened: Option<(String, std::sync::mpsc::Receiver<Value>)>,
}

/// The file window's state, shared by the app's pickers (the futures they return) and the headset
/// that shows and answers them. All on the app's thread.
#[derive(Clone, Default)]
pub struct Shared(Rc<RefCell<Inner>>);

impl Shared {
    /// A file window offering `places` (the first is where a request with no place of its own
    /// starts), browsing only under them where `confined`.
    pub fn new(places: Vec<Place>, confined: bool) -> Shared {
        let roots = if confined { places.iter().map(|p| p.path.clone()).collect() } else { Vec::new() };
        Shared(Rc::new(RefCell::new(Inner { places, roots, ..Inner::default() })))
    }

    /// `f` on the state; `None` while it is in use (never, on one thread, outside `f` itself).
    fn with<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> Option<R> {
        self.0.try_borrow_mut().ok().map(|mut inner| f(&mut inner))
    }

    /// Whether the host gave it places: without them nothing is installed.
    pub fn has_places(&self) -> bool {
        self.with(|s| !s.places.is_empty()).unwrap_or(false)
    }

    /// The places it offers.
    pub fn places(&self) -> Vec<Place> {
        self.with(|s| s.places.clone()).unwrap_or_default()
    }

    /// The request waiting for an answer, and its serial number.
    pub fn asked(&self) -> Option<(u64, Request)> {
        self.with(|s| s.asked.clone()).flatten()
    }

    /// The serial number of the request waiting for an answer: looked at every frame, so nothing
    /// is copied.
    pub fn asked_serial(&self) -> Option<u64> {
        self.with(|s| s.asked.as_ref().map(|(n, _)| *n)).flatten()
    }

    /// A VR session runs (`true`) or not: a host with pickers of its own uses them while none does.
    pub fn set_active(&self, active: bool) {
        self.with(|s| s.active = active);
    }

    fn active(&self) -> bool {
        self.with(|s| s.active).unwrap_or(false)
    }

    /// Ask `request`: the future answers when [`Shared::answer`] or [`Shared::cancel`] does. One
    /// at a time: a request still waiting is cancelled by the next.
    pub fn ask(&self, request: Request) -> Waiting {
        let serial = self
            .with(|s| {
                s.serial += 1;
                s.asked = Some((s.serial, request));
                s.answered = None;
                s.browse = None;
                if let Some(waker) = s.waker.take() {
                    waker.wake();
                }
                s.serial
            })
            .unwrap_or(0);
        Waiting { shared: self.clone(), serial }
    }

    /// Answer request `serial` with `paths` (none: cancelled), the status line being `status`.
    pub fn answer(&self, serial: u64, paths: Vec<String>, status: Option<(String, f64, bool)>) {
        self.with(|s| {
            let Some((asked, request)) = s.asked.take_if(|(n, _)| *n == serial) else { return };
            if !paths.is_empty()
                && let Some(browse) = s.browse.as_ref()
            {
                let purpose = request.purpose();
                s.last.retain(|(kind, _)| *kind != purpose);
                s.last.push((purpose, browse.folder.clone()));
            }
            s.browse = None;
            s.picked = Some(Picked { serial: asked, mode: request.mode, paths: paths.clone(), status });
            s.answered = Some((asked, paths));
            if let Some(waker) = s.waker.take() {
                waker.wake();
            }
        });
    }

    /// Cancel the request waiting, if one is.
    pub fn cancel(&self) {
        if let Some(serial) = self.asked_serial() {
            self.answer(serial, Vec::new(), None);
        }
    }

    /// The request last answered, once.
    pub fn take_picked(&self) -> Option<Picked> {
        self.with(|s| s.picked.take()).flatten()
    }

    /// The designs place's path, where there is one.
    fn designs(&self) -> Option<PathBuf> {
        self.with(|s| s.places.iter().find(|p| p.kind == Kind::Designs).map(|p| p.path.clone())).flatten()
    }

    /// A save answered at once while [`save_quick`] runs: `name`'s file name in the designs place.
    fn quick_save(&self, name: &str) -> Option<String> {
        let quick = self.with(|s| std::mem::take(&mut s.quick)).unwrap_or(false);
        if !quick {
            return None;
        }
        let file = Path::new(name.trim()).file_name()?;
        Some(self.designs()?.join(file).to_string_lossy().into_owned())
    }

    /// Set the name typed in the window's Save (a name said aloud, later): whether one shows.
    pub fn set_name(&self, text: &str) -> bool {
        self.with(|s| {
            let save = s.asked.as_ref().is_some_and(|(_, r)| r.mode == Mode::Save);
            match s.browse.as_mut().filter(|_| save) {
                Some(browse) => {
                    browse.name = clean_name(text).chars().take(MOST_NAME_CHARS).collect();
                    true
                }
                None => false,
            }
        })
        .unwrap_or(false)
    }
}

/// A request's answer, as the app's picker waits for it: the paths chosen, none when cancelled
/// (or when the request was dropped or another took its place).
pub struct Waiting {
    shared: Shared,
    serial: u64,
}

impl Future for Waiting {
    type Output = Vec<String>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Vec<String>> {
        let serial = self.serial;
        let state = self.shared.with(|s| {
            if let Some((_, paths)) = s.answered.take_if(|(n, _)| *n == serial) {
                return Poll::Ready(paths);
            }
            if s.asked.as_ref().is_some_and(|(n, _)| *n == serial) {
                s.waker = Some(cx.waker().clone());
                return Poll::Pending;
            }
            Poll::Ready(Vec::new())
        });
        // In use (it is not, on one thread): asked again on the next poll.
        state.unwrap_or_else(|| {
            cx.waker().wake_by_ref();
            Poll::Pending
        })
    }
}

impl Drop for Waiting {
    /// No one waits for it any more: the window lets it go.
    fn drop(&mut self) {
        let serial = self.serial;
        self.shared.with(|s| {
            if s.asked.take_if(|(n, _)| *n == serial).is_some() {
                s.browse = None;
            }
            s.answered.take_if(|(n, _)| *n == serial);
        });
    }
}

fn one(waiting: Waiting) -> FilePickerFuture {
    Box::pin(async move { waiting.await.into_iter().next() })
}

fn many(waiting: Waiting) -> FilesPickerFuture {
    Box::pin(waiting)
}

/// The window takes the app's pickers ([`Services::vr_files`] holding places): Open, Open many,
/// a file or files of a kind, a folder or folders, and Save. A picker the host had already is
/// kept for while no VR session runs ([`Shared::set_active`]). With no places, nothing changes.
pub fn install(services: &mut Services) {
    let shared = services.vr_files.clone();
    if !shared.has_places() {
        return;
    }
    let (s, native) = (shared.clone(), services.pick_open.take());
    services.pick_open = Some(Box::new(move |filters: &[OpenFilter]| match native.as_ref().filter(|_| !s.active()) {
        Some(native) => native(filters),
        None => one(s.ask(Request { mode: Mode::Open, filters: filters.to_vec(), ..Request::default() })),
    }));
    let (s, native) = (shared.clone(), services.pick_open_many.take());
    services.pick_open_many = Some(Box::new(move |filters: &[OpenFilter]| match native.as_ref().filter(|_| !s.active()) {
        Some(native) => native(filters),
        None => many(s.ask(Request { mode: Mode::OpenMany, filters: filters.to_vec(), ..Request::default() })),
    }));
    let kind = |label: &str, extensions: &[&str]| vec![OpenFilter { label: label.to_string(), extensions: extensions.iter().map(|e| e.to_string()).collect() }];
    let (s, native) = (shared.clone(), services.pick_file.take());
    services.pick_file = Some(Box::new(move |label: &str, extensions: &[&str]| match native.as_ref().filter(|_| !s.active()) {
        Some(native) => native(label, extensions),
        None => one(s.ask(Request { mode: Mode::Open, filters: kind(label, extensions), ..Request::default() })),
    }));
    let (s, native) = (shared.clone(), services.pick_files.take());
    services.pick_files = Some(Box::new(move |label: &str, extensions: &[&str]| match native.as_ref().filter(|_| !s.active()) {
        Some(native) => native(label, extensions),
        None => many(s.ask(Request { mode: Mode::OpenMany, filters: kind(label, extensions), ..Request::default() })),
    }));
    let (s, native) = (shared.clone(), services.pick_folder.take());
    services.pick_folder = Some(Box::new(move |current: &str| match native.as_ref().filter(|_| !s.active()) {
        Some(native) => native(current),
        None => {
            let start = (!current.trim().is_empty()).then(|| PathBuf::from(current.trim()));
            one(s.ask(Request { mode: Mode::Folder, start, ..Request::default() }))
        }
    }));
    let (s, native) = (shared.clone(), services.pick_folders.take());
    services.pick_folders = Some(Box::new(move || match native.as_ref().filter(|_| !s.active()) {
        Some(native) => native(),
        None => many(s.ask(Request { mode: Mode::Folder, ..Request::default() })),
    }));
    let (s, native) = (shared, services.pick_save.take());
    services.pick_save = Some(Box::new(move |name: &str, extensions: &[&str]| {
        // The belt's quick Save: no window, the designs place.
        if let Some(path) = s.quick_save(name) {
            return Box::pin(std::future::ready(Some(path)));
        }
        match native.as_ref().filter(|_| !s.active()) {
            Some(native) => native(name, extensions),
            None => one(s.ask(Request { mode: Mode::Save, filters: kind("", extensions), name: name.to_string(), start: None })),
        }
    }));
}

/// The request waiting for the window, by its serial number.
pub fn asked(app: &SolveApp) -> Option<u64> {
    app.services.vr_files.asked_serial()
}

/// Cancel the request waiting for the window, if one is.
pub fn cancel(app: &SolveApp) {
    app.services.vr_files.cancel();
}

/// A VR session runs (`true`) or not ([`Shared::set_active`]).
pub fn set_active(app: &SolveApp, active: bool) {
    app.services.vr_files.set_active(active);
}

/// The request last answered, once ([`Picked`]).
pub fn take_picked(app: &SolveApp) -> Option<Picked> {
    app.services.vr_files.take_picked()
}

/// The design the belt's Open chose, and where its load answers (`{"ok": ...}`), once.
pub fn take_opened(app: &SolveApp) -> Option<(String, std::sync::mpsc::Receiver<Value>)> {
    app.services.vr_files.with(|s| s.opened.take()).flatten()
}

/// The belt's Open: the window asks for a design (or a file Open reads as one), which then opens
/// as the desktop's Open opens it (`file_load`, beside the frames), its news at [`take_opened`].
/// `false` while a file is being chosen, saved or loaded: nothing is asked.
pub fn open_design(app: &mut SolveApp) -> bool {
    if app.file_picker_busy() || app.file_load_holds() {
        return false;
    }
    app.pick_open(|app, path| {
        if let Some(path) = path {
            let reply = app.open_path_answered(&path);
            app.services.vr_files.with(|s| s.opened = Some((path, reply)));
        }
    });
    true
}

/// Save the active design as `name` with no window, in the designs place: the belt's quick Save
/// and the unsaved-changes question, where a design never saved gets an automatic name.
pub fn save_quick(app: &mut SolveApp, name: &str) {
    let shared = app.services.vr_files.clone();
    shared.with(|s| s.quick = true);
    crate::toolbar::save_named(app, name);
    // A save that asked nothing (refused, or a question first) leaves the next one to the window.
    shared.with(|s| s.quick = false);
}

/// Set the name typed in the window's Save, where one shows ([`Shared::set_name`]).
pub fn set_name(app: &SolveApp, text: &str) -> bool {
    app.services.vr_files.set_name(text)
}

/// A file or folder of a listed folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub folder: bool,
    pub bytes: u64,
    /// When it last changed, in seconds since 1970 (0 where it is not known).
    pub modified: u64,
}

/// A folder as read: its folders and files, folders first, each newest first; whether it was cut
/// short ([`MOST_ENTRIES`]); why it could not be read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub entries: Vec<Entry>,
    pub cut: bool,
    pub error: Option<String>,
}

/// The most entries of one folder looked at: a folder of many thousands is not read whole.
pub const MOST_ENTRIES: usize = 2000;

/// Whether the file name `name` ends in one of `extensions` (any case); none, or `*`, takes any.
pub fn matches(name: &str, extensions: &[String]) -> bool {
    if extensions.is_empty() || extensions.iter().any(|e| e == "*") {
        return true;
    }
    let Some(own) = Path::new(name).extension().and_then(|e| e.to_str()) else { return false };
    extensions.iter().any(|e| e.trim_start_matches('.').eq_ignore_ascii_case(own))
}

/// The folders of `folder` and, with `files`, its files whose names end in one of `extensions`
/// ([`matches`]): no hidden ones (a name starting with a dot), no links, nothing whose name is not
/// text; at most [`MOST_ENTRIES`] entries looked at. Folders first, then newest first, then by
/// name.
pub fn list(folder: &Path, extensions: &[String], files: bool) -> Listing {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) => return Listing { error: Some(e.to_string()), ..Listing::default() },
    };
    let mut out = Listing::default();
    for (seen, entry) in entries.enumerate() {
        if seen >= MOST_ENTRIES {
            out.cut = true;
            break;
        }
        let Ok(entry) = entry else { continue };
        let Ok(name) = entry.file_name().into_string() else { continue };
        let Ok(kind) = entry.file_type() else { continue };
        if name.starts_with('.') || name.trim().is_empty() {
            continue;
        }
        let shown = kind.is_dir() || (files && kind.is_file() && matches(&name, extensions));
        if !shown {
            continue;
        }
        let meta = entry.metadata().ok();
        let modified = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let bytes = if kind.is_file() { meta.map_or(0, |m| m.len()) } else { 0 };
        out.entries.push(Entry { name, path: entry.path(), folder: kind.is_dir(), bytes, modified });
    }
    out.entries.sort_by(|a, b| {
        b.folder.cmp(&a.folder).then(b.modified.cmp(&a.modified)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

/// Whether `path` lies under one of `roots` (none: anywhere). A path that climbs (`..`) never
/// does.
pub fn within(path: &Path, roots: &[PathBuf]) -> bool {
    roots.is_empty() || (!path.components().any(|c| c == Component::ParentDir) && roots.iter().any(|root| path.starts_with(root)))
}

/// The folder above `folder`, where browsing may go there ([`within`]).
pub fn up(folder: &Path, roots: &[PathBuf]) -> Option<PathBuf> {
    let parent = folder.parent().filter(|p| !p.as_os_str().is_empty())?;
    within(parent, roots).then(|| parent.to_path_buf())
}

/// Why a typed name cannot be a file's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Empty,
    /// It holds a character no file name may hold (one of `/\:*?"<>|`, or a control character).
    Character(char),
    /// A name the system keeps for itself (`.`, `..`, `CON`, `NUL`, ...).
    Reserved,
    TooLong,
}

/// The most characters of a typed name.
const MOST_NAME_CHARS: usize = 120;

/// The most bytes of a file's whole name: within what every file system takes.
const MOST_NAME_BYTES: usize = 200;

/// The characters no file name may hold, on any system the files may go to.
const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// The file name of `typed` with `extension` (without its dot; empty: none): the typed name
/// trimmed (with no dots or spaces at its end, and `extension` once at most), else why not.
pub fn file_name(typed: &str, extension: &str) -> Result<String, Refused> {
    let extension = extension.trim().trim_start_matches('.');
    let mut stem = typed.trim().trim_end_matches(['.', ' ']);
    // Typed with its extension already: not twice.
    if !extension.is_empty()
        && let Some(cut) = stem.len().checked_sub(extension.len() + 1)
        && stem.is_char_boundary(cut)
        && stem[cut..].eq_ignore_ascii_case(&format!(".{extension}"))
    {
        stem = stem[..cut].trim_end_matches(['.', ' ']);
    }
    if stem.is_empty() {
        return Err(Refused::Empty);
    }
    if let Some(c) = stem.chars().find(|c| c.is_control() || FORBIDDEN.contains(c)) {
        return Err(Refused::Character(c));
    }
    let base = stem.split('.').next().unwrap_or(stem).to_ascii_uppercase();
    let device = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((base.starts_with("COM") || base.starts_with("LPT")) && base.len() == 4 && base.ends_with(|c: char| c.is_ascii_digit()));
    if stem.chars().all(|c| c == '.') || device {
        return Err(Refused::Reserved);
    }
    let name = if extension.is_empty() { stem.to_string() } else { format!("{stem}.{extension}") };
    if name.len() > MOST_NAME_BYTES {
        return Err(Refused::TooLong);
    }
    Ok(name)
}

/// `name` with each character no file name may hold made a dash: a name offered (a design's own
/// may hold a slash) is then one the keyboard can change.
pub fn clean_name(name: &str) -> String {
    name.trim().chars().map(|c| if c.is_control() || FORBIDDEN.contains(&c) { '-' } else { c }).collect()
}

/// The name offered for a save, `name`, as the name to type and its extension: the extension it
/// ends in where that is one of `extensions` (lower case, as they are), else the first of them.
pub fn split_name(name: &str, extensions: &[String]) -> (String, String) {
    let path = Path::new(name);
    let own = path.extension().and_then(|e| e.to_str()).and_then(|own| extensions.iter().find(|e| e.eq_ignore_ascii_case(own)));
    match (own, path.file_stem().and_then(|s| s.to_str())) {
        (Some(extension), Some(stem)) => (stem.to_string(), extension.clone()),
        _ => (name.to_string(), extensions.first().cloned().unwrap_or_default()),
    }
}

/// A kind of file the window shows: its words and its extensions (none: any file).
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub label: String,
    pub extensions: Vec<String>,
}

/// The kinds of file `request` offers, the first shown first: the command's own groups (with
/// none, the files Open opens), then all files. Save shows the extensions it saves as; a folder,
/// nothing but folders.
pub fn groups(request: &Request) -> Vec<Group> {
    use solidcraft_ui_text::tr;
    match request.mode {
        Mode::Save => vec![Group { label: String::new(), extensions: request.save_extensions() }],
        Mode::Folder => vec![Group { label: String::new(), extensions: Vec::new() }],
        Mode::Open | Mode::OpenMany => {
            let mut out: Vec<Group> = request
                .filters
                .iter()
                .filter(|f| !f.extensions.is_empty() && !f.extensions.iter().any(|e| e == "*"))
                .map(|f| {
                    let label = if f.label.is_empty() {
                        f.extensions.iter().map(|e| e.to_uppercase()).collect::<Vec<_>>().join(", ")
                    } else {
                        solidcraft_ui_text::tr_label(&f.label).to_string()
                    };
                    Group { label, extensions: f.extensions.iter().map(|e| e.to_ascii_lowercase()).collect() }
                })
                .collect();
            if request.filters.is_empty() {
                let mut opens: Vec<String> = solidcraft_engine::io::formats::open_extensions(true).into_iter().map(str::to_string).collect();
                for (_, extensions) in solidcraft_engine::io::formats::plugin_open_filters() {
                    for e in extensions {
                        if !opens.contains(&e) {
                            opens.push(e);
                        }
                    }
                }
                out.push(Group { label: tr("vr.files_kind_opens").to_string(), extensions: opens });
            }
            out.push(Group { label: tr("vr.files_kind_all").to_string(), extensions: Vec::new() });
            out
        }
    }
}

/// Where the window opens for `request`: a folder's own start where it may go there; else where
/// the last request of its kind ended; else its kind's place; else the first place.
fn start_folder(request: &Request, places: &[Place], roots: &[PathBuf], last: &[(Kind, PathBuf)]) -> PathBuf {
    let purpose = request.purpose();
    let start = request.start.as_ref().filter(|p| within(p, roots) && p.is_dir());
    let before = last.iter().find(|(kind, p)| *kind == purpose && within(p, roots) && p.is_dir()).map(|(_, p)| p);
    let place = places.iter().find(|p| p.kind == purpose).or(places.first()).map(|p| &p.path);
    start.or(before).or(place).cloned().unwrap_or_default()
}

impl Browse {
    /// The window as it opens on `request`.
    fn start(serial: u64, request: &Request, places: &[Place], roots: &[PathBuf], last: &[(Kind, PathBuf)]) -> Browse {
        let (name, extension) = split_name(&clean_name(&request.name), &request.save_extensions());
        let name = name.chars().take(MOST_NAME_CHARS).collect();
        let mut browse = Browse { serial, folder: start_folder(request, places, roots, last), name, extension, ..Browse::default() };
        browse.read(request);
        browse
    }

    /// The folder read again, as the request and the kind of file chosen show it.
    fn read(&mut self, request: &Request) {
        let shown = groups(request).into_iter().nth(self.group).map(|g| g.extensions).unwrap_or_default();
        self.listing = list(&self.folder, &shown, request.mode != Mode::Folder);
        let listing = &self.listing;
        self.chosen.retain(|p| listing.entries.iter().any(|e| &e.path == p));
    }

    /// Show `folder`, as `request` shows it.
    fn go(&mut self, folder: PathBuf, request: &Request) {
        self.folder = folder;
        self.chosen.clear();
        self.read(request);
    }
}

/// What a pass of the window decided.
enum Outcome {
    Cancel,
    Chosen(Vec<String>),
}

/// How long a key of the keyboard takes to grow under the ray, and back (seconds).
const KEY_GROW: f32 = 0.1;

/// How much bigger a key under the ray is drawn.
const KEY_GROWN: f32 = 0.08;

/// The keyboard's rows of characters: the case key starts the last, the backspace ends it.
const KEYS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm_"];

/// The places column's width (points).
const PLACES_WIDTH: f32 = 168.0;

/// The window's content into `ui` (the whole Options window, while a request waits): its title,
/// the places, the folder shown with its folders and files, and at its foot what the request
/// needs: the kinds of file and Open, Choose this folder, or a name with a keyboard and Save.
/// Cancel (and the window's own Close) answers that nothing was chosen.
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    let shared = app.services.vr_files.clone();
    let Some((serial, request)) = shared.asked() else { return };
    let Some((places, roots, last, browse)) = shared.with(|s| (s.places.clone(), s.roots.clone(), s.last.clone(), s.browse.take())) else {
        return;
    };
    let mut browse = browse.filter(|b| b.serial == serial).unwrap_or_else(|| Browse::start(serial, &request, &places, &roots, &last));
    let outcome = view(ui, &request, &places, &roots, &mut browse);
    shared.with(|s| {
        if s.asked.as_ref().is_some_and(|(n, _)| *n == serial) {
            s.browse = Some(browse);
        }
    });
    match outcome {
        Some(Outcome::Cancel) => shared.cancel(),
        Some(Outcome::Chosen(paths)) => shared.answer(serial, paths, app.status.clone()),
        None => {}
    }
}

fn view(ui: &mut egui::Ui, request: &Request, places: &[Place], roots: &[PathBuf], browse: &mut Browse) -> Option<Outcome> {
    let t = Tokens::get();
    let rect = ui.max_rect();
    let row = t.control_height + t.space_8;
    let save = request.mode == Mode::Save;
    let title = rect.with_max_y(rect.top() + row);
    title_bar(ui, title, request);
    ui.painter().hline(rect.x_range(), title.bottom(), egui::Stroke::new(1.0, t.dialog_rule));
    // From the bottom up: the buttons, and for a save the keyboard and the name over it.
    let buttons = rect.with_min_y(rect.bottom() - row - t.space_4).shrink2(vec2(t.space_12, t.space_4));
    let key_height = ((rect.height() * 0.36) / 5.0).clamp(22.0, 44.0);
    let keyboard = if save { 5.0 * key_height + t.space_8 } else { 0.0 };
    let name_row = if save { row } else { 0.0 };
    let foot_top = (buttons.top() - t.space_4 - keyboard - name_row).max(title.bottom() + row);
    let body = egui::Rect::from_min_max(egui::pos2(rect.left(), title.bottom() + 0.5), egui::pos2(rect.right(), foot_top));
    let column = body.with_max_x(body.left() + if places.is_empty() { 0.0 } else { PLACES_WIDTH.min(body.width() * 0.3) });
    if !places.is_empty() {
        let corner = egui::CornerRadius::ZERO;
        ui.painter().rect_filled(column.with_min_x(column.left() + 1.0), corner, t.dialog_footer);
        ui.painter().vline(column.right(), column.y_range(), egui::Stroke::new(1.0, t.dialog_rule));
        if let Some(place) = places_column(ui, column.shrink2(vec2(t.space_8, t.space_8)), places, &browse.folder) {
            browse.go(place, request);
        }
    }
    let main = body.with_min_x(column.right() + 0.5);
    let path_row = main.with_max_y(main.top() + row);
    path_bar(ui, path_row.shrink2(vec2(t.space_8, t.space_4)), places, roots, request, browse);
    ui.painter().hline(main.x_range(), path_row.bottom(), egui::Stroke::new(1.0, t.dialog_rule));
    let list_rect = main.with_min_y(path_row.bottom() + 0.5).shrink2(vec2(t.space_4, t.space_4));
    let mut outcome = file_list(ui, list_rect, request, browse);
    ui.painter().hline(rect.x_range(), foot_top, egui::Stroke::new(1.0, t.dialog_rule));
    if save {
        let name_rect = egui::Rect::from_min_max(egui::pos2(rect.left(), foot_top), egui::pos2(rect.right(), foot_top + name_row));
        name_field(ui, name_rect.shrink2(vec2(t.space_12, t.space_4)), request, browse);
        let keys = egui::Rect::from_min_max(egui::pos2(rect.left(), name_rect.bottom()), egui::pos2(rect.right(), buttons.top()));
        keyboard_keys(ui, keys.shrink2(vec2(t.space_12, t.space_4)), key_height, browse);
    }
    if let Some(chosen) = foot(ui, buttons, request, roots, browse) {
        outcome = Some(chosen);
    }
    outcome
}

/// The title: the request's icon and what it asks, with a save's kinds of file.
fn title_bar(ui: &mut egui::Ui, rect: egui::Rect, request: &Request) {
    use solidcraft_ui_text::tr;
    let t = Tokens::get();
    let (icon, words) = match request.mode {
        Mode::Open => ("open", tr("vr.files_title_open").to_string()),
        Mode::OpenMany => ("open", tr("vr.files_title_open_many").to_string()),
        Mode::Folder => ("folder", tr("vr.files_title_folder").to_string()),
        Mode::Save => {
            let kinds = request.save_extensions().iter().map(|e| e.to_uppercase()).collect::<Vec<_>>().join(", ");
            ("save", if kinds.is_empty() { tr("vr.files_title_save").to_string() } else { format!("{} · {kinds}", tr("vr.files_title_save")) })
        }
    };
    let inner = rect.shrink2(vec2(t.space_12, t.space_4));
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let (at, _) = bar.allocate_exact_size(vec2(t.space_16, t.space_16), Sense::hover());
    crate::ui_kit::icons::paint_ink(bar.painter(), at, icon, t.form_ink);
    bar.add_space(t.space_8);
    bar.label(egui::RichText::new(words).font(crate::ui_kit::type_face::semibold(t.font_label)).color(t.form_ink));
}

/// The places in `rect`, the one the folder shown is in lit; the place chosen.
fn places_column(ui: &mut egui::Ui, rect: egui::Rect, places: &[Place], folder: &Path) -> Option<PathBuf> {
    let t = Tokens::get();
    // The place the folder is in: the deepest whose folder holds it.
    let lit = places.iter().enumerate().filter(|(_, p)| folder.starts_with(&p.path)).max_by_key(|(_, p)| p.path.components().count()).map(|(i, _)| i);
    let mut column = ui.new_child(egui::UiBuilder::new().id_salt("sc_vr_files_places").max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    column.set_clip_rect(rect);
    column.spacing_mut().item_spacing.y = t.space_2;
    let mut chosen = None;
    for (i, place) in places.iter().enumerate() {
        let label = solidcraft_ui_text::tr(place.label);
        let (row, response) = column.allocate_exact_size(vec2(column.available_width(), t.control_height + t.space_4), Sense::click());
        crate::scenario::publish_target(&format!("vr_files:place:{i}"), row);
        let on = lit == Some(i);
        if on || response.hovered() {
            column.painter().rect_filled(row, t.control_radius, if on { t.selected_bg } else { t.hover });
        }
        let ink = if on { t.form_primary } else { t.form_ink };
        let icon = egui::Rect::from_center_size(egui::pos2(row.left() + t.space_16, row.center().y), vec2(t.space_16, t.space_16));
        crate::ui_kit::icons::paint_ink(column.painter(), icon, "folder", if on { ink } else { t.form_dim });
        let font = if on { crate::ui_kit::type_face::semibold(t.font_label) } else { egui::FontId::proportional(t.font_label) };
        column.painter_at(row).text(egui::pos2(icon.right() + t.space_8, row.center().y), egui::Align2::LEFT_CENTER, label, font, ink);
        if response.clicked() {
            chosen = Some(place.path.clone());
        }
    }
    chosen
}

/// Where the folder shown is: its place's name and the folders below it, else its path.
fn where_shown(places: &[Place], folder: &Path) -> String {
    let place = places.iter().filter(|p| folder.starts_with(&p.path)).max_by_key(|p| p.path.components().count());
    match place.and_then(|p| folder.strip_prefix(&p.path).ok().map(|rest| (p, rest))) {
        Some((place, rest)) => std::iter::once(solidcraft_ui_text::tr(place.label).to_string())
            .chain(rest.components().map(|c| c.as_os_str().to_string_lossy().into_owned()))
            .collect::<Vec<_>>()
            .join(" › "),
        None => folder.display().to_string(),
    }
}

/// Up, where the folder shown is, and Refresh.
fn path_bar(ui: &mut egui::Ui, rect: egui::Rect, places: &[Place], roots: &[PathBuf], request: &Request, browse: &mut Browse) {
    use crate::ui_kit::{Button, button};
    use solidcraft_ui_text::tr;
    let t = Tokens::get();
    let mut bar = ui.new_child(egui::UiBuilder::new().id_salt("sc_vr_files_path").max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let above = up(&browse.folder, roots);
    let go_up = bar.add_enabled_ui(above.is_some(), |ui| button(ui, tr("vr.files_up"), Button::Normal)).inner;
    crate::scenario::publish_target("vr_files:up", go_up.rect);
    if go_up.clicked()
        && let Some(above) = above
    {
        browse.go(above, request);
    }
    bar.add_space(t.space_8);
    let mut right = bar.new_child(egui::UiBuilder::new().max_rect(bar.available_rect_before_wrap()).layout(egui::Layout::right_to_left(egui::Align::Center)));
    let refresh = button(&mut right, tr("vr.files_refresh"), Button::Normal);
    crate::scenario::publish_target("vr_files:refresh", refresh.rect);
    if refresh.clicked() {
        browse.read(request);
    }
    right.add_space(t.space_8);
    let room = right.available_rect_before_wrap();
    let words = where_shown(places, &browse.folder);
    right.painter_at(room).text(room.left_center(), egui::Align2::LEFT_CENTER, words, egui::FontId::proportional(t.font_label), t.form_ink);
}

/// A size in bytes as words: B, KB, MB or GB.
pub fn size_words(bytes: u64) -> String {
    use solidcraft_ui_text::format;
    const K: f64 = 1024.0;
    let b = bytes as f64;
    if b < K {
        format("vr.files_size_b", &[("size", &bytes.to_string())])
    } else if b < K * K {
        format("vr.files_size_kb", &[("size", &format!("{:.0}", (b / K).max(1.0)))])
    } else if b < K * K * K {
        format("vr.files_size_mb", &[("size", &format!("{:.1}", b / (K * K)))])
    } else {
        format("vr.files_size_gb", &[("size", &format!("{:.1}", b / (K * K * K)))])
    }
}

/// The icon of a listed entry: a folder, a design, a mesh, a picture, or another file.
fn entry_icon(entry: &Entry) -> &'static str {
    if entry.folder {
        return "folder";
    }
    let extension = Path::new(&entry.name).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    if is_design_extension(&extension) {
        "open"
    } else if PICTURE_EXTS.contains(&extension.as_str()) {
        "canvas"
    } else if matches!(extension.as_str(), "stl" | "3mf" | "obj" | "ply" | "glb" | "gltf") {
        "insert_mesh"
    } else {
        "import"
    }
}

/// The folder's folders and files in `rect`, scrolled, the chosen lit. A folder pressed is
/// shown; a file pressed is chosen (Open: pressed again, it is opened; Open many: pressed again,
/// it is not chosen; Save: its name is the one typed).
fn file_list(ui: &mut egui::Ui, rect: egui::Rect, request: &Request, browse: &mut Browse) -> Option<Outcome> {
    use solidcraft_ui_text::{format, tr};
    let t = Tokens::get();
    let mut area = ui.new_child(egui::UiBuilder::new().id_salt(("sc_vr_files_list", browse.serial)).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    area.set_clip_rect(rect);
    let note = |ui: &mut egui::Ui, words: &str, ink: egui::Color32| {
        ui.add_space(t.space_8);
        ui.label(egui::RichText::new(words).font(egui::FontId::proportional(t.font_label)).color(ink));
    };
    if let Some(why) = &browse.listing.error {
        note(&mut area, &format("vr.files_unreadable", &[("why", why)]), t.error);
        return None;
    }
    if browse.listing.entries.is_empty() {
        note(&mut area, tr("vr.files_empty"), t.form_dim);
        return None;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let height = t.control_height + t.space_6;
    let cut = browse.listing.cut;
    let count = browse.listing.entries.len() + usize::from(cut);
    let mut pressed: Option<usize> = None;
    let entries = &browse.listing.entries;
    let chosen = &browse.chosen;
    // Scrolled to the top in each folder.
    egui::ScrollArea::vertical().id_salt(("sc_vr_files_rows", browse.serial, &browse.folder)).auto_shrink([false, false]).show_rows(&mut area, height, count, |ui, range| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for i in range {
            let Some(entry) = entries.get(i) else {
                // Past the last: the folder held more than was read.
                ui.label(egui::RichText::new(format("vr.files_cut", &[("count", &MOST_ENTRIES.to_string())])).color(t.form_dim));
                continue;
            };
            let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
            if i < 24 {
                crate::scenario::publish_target(&format!("vr_files:row:{i}"), row);
            }
            let on = chosen.contains(&entry.path);
            if on || response.hovered() {
                ui.painter().rect_filled(row.shrink2(vec2(0.0, 1.0)), t.control_radius, if on { t.selected_bg } else { t.hover });
            }
            let ink = if on { t.selected_ink } else { t.form_ink };
            let icon = egui::Rect::from_center_size(egui::pos2(row.left() + t.space_16, row.center().y), vec2(t.space_16, t.space_16));
            crate::ui_kit::icons::paint_ink(ui.painter(), icon, entry_icon(entry), if on { ink } else { t.form_dim });
            let font = egui::FontId::proportional(t.font_label);
            let small = egui::FontId::proportional(t.font_small);
            // At the right: how old it is and how big; a folder, the way in.
            let age_width = 96.0_f32.min(row.width() * 0.22);
            let size_width = 72.0_f32.min(row.width() * 0.16);
            let right = row.right() - t.space_8;
            if entry.folder {
                let chevron = egui::Rect::from_center_size(egui::pos2(right - t.space_8, row.center().y), vec2(t.space_12, t.space_12));
                crate::ui_kit::icons::paint_ink(ui.painter(), chevron, "chevron_right", t.form_dim);
            } else {
                let age = if entry.modified > 0 { crate::recovery_ui::ago_between(now, entry.modified) } else { String::new() };
                ui.painter().text(egui::pos2(right, row.center().y), egui::Align2::RIGHT_CENTER, age, small.clone(), t.form_dim);
                ui.painter().text(egui::pos2(right - age_width, row.center().y), egui::Align2::RIGHT_CENTER, size_words(entry.bytes), small, t.form_dim);
            }
            let name_end = if entry.folder { right - t.space_24 } else { right - age_width - size_width };
            let name_rect = egui::Rect::from_min_max(egui::pos2(icon.right() + t.space_8, row.top()), egui::pos2(name_end.max(icon.right() + t.space_8), row.bottom()));
            ui.painter_at(name_rect).text(name_rect.left_center(), egui::Align2::LEFT_CENTER, &entry.name, font, ink);
            if response.clicked() {
                pressed = Some(i);
            }
        }
    });
    let entry = pressed.and_then(|i| browse.listing.entries.get(i).cloned())?;
    if entry.folder {
        browse.go(entry.path, request);
        return None;
    }
    match request.mode {
        Mode::Open if browse.chosen == [entry.path.clone()] => return Some(Outcome::Chosen(vec![entry.path.to_string_lossy().into_owned()])),
        Mode::Open => browse.chosen = vec![entry.path],
        Mode::OpenMany => {
            if let Some(at) = browse.chosen.iter().position(|p| *p == entry.path) {
                browse.chosen.remove(at);
            } else {
                browse.chosen.push(entry.path);
            }
        }
        Mode::Save => {
            let (name, extension) = split_name(&entry.name, &request.save_extensions());
            browse.name = name.chars().take(MOST_NAME_CHARS).collect();
            if !extension.is_empty() {
                browse.extension = extension;
            }
        }
        Mode::Folder => {}
    }
    None
}

/// The words for why a typed name is refused.
fn refusal_words(refused: Refused) -> String {
    use solidcraft_ui_text::{format, tr};
    match refused {
        Refused::Empty => tr("vr.files_name_empty").to_string(),
        Refused::Character(c) => format("vr.files_name_character", &[("character", &c.to_string())]),
        Refused::Reserved => tr("vr.files_name_reserved").to_string(),
        Refused::TooLong => tr("vr.files_name_long").to_string(),
    }
}

/// The file name the save would write, in the folder shown, and whether a file of that name is
/// there already (as listed: no file is looked at here).
fn save_target(browse: &Browse) -> Result<(PathBuf, bool), Refused> {
    let name = file_name(&browse.name, &browse.extension)?;
    let there = browse.listing.entries.iter().any(|e| !e.folder && e.name.eq_ignore_ascii_case(&name));
    Ok((browse.folder.join(name), there))
}

/// A save's name: the field, its extension (chosen among several where it may be saved as
/// several), and what the name would do (replace a file) or why it can't be one.
fn name_field(ui: &mut egui::Ui, rect: egui::Rect, request: &Request, browse: &mut Browse) {
    use crate::ui_kit::{Button, button};
    use solidcraft_ui_text::format;
    let t = Tokens::get();
    let mut line = ui.new_child(egui::UiBuilder::new().id_salt("sc_vr_files_name").max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let width = (rect.width() * 0.45).max(120.0);
    let field = line.add(egui::TextEdit::singleline(&mut browse.name).char_limit(MOST_NAME_CHARS).desired_width(width).font(egui::FontId::proportional(t.font_label)));
    crate::scenario::publish_target("vr_files:name", field.rect);
    let extensions = request.save_extensions();
    if extensions.len() > 1 {
        for extension in &extensions {
            let on = *extension == browse.extension;
            let chip = button(&mut line, format!(".{extension}"), if on { Button::SmallSelected } else { Button::Small });
            crate::scenario::publish_target(&format!("vr_files:extension:{extension}"), chip.rect);
            if chip.clicked() {
                browse.extension = extension.clone();
            }
        }
    } else if !browse.extension.is_empty() {
        line.label(egui::RichText::new(format!(".{}", browse.extension)).font(egui::FontId::proportional(t.font_label)).color(t.form_dim));
    }
    line.add_space(t.space_8);
    let (words, ink) = match save_target(browse) {
        Ok((path, true)) => {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            (format("vr.files_replaces", &[("name", &name)]), t.warning)
        }
        Ok(_) => (String::new(), t.form_dim),
        Err(refused) => (refusal_words(refused), t.error),
    };
    let room = line.available_rect_before_wrap();
    line.painter_at(room).text(room.left_center(), egui::Align2::LEFT_CENTER, words, egui::FontId::proportional(t.font_small), ink);
}

/// One key of the keyboard at `rect`, growing under the ray; whether it was pressed. `draw`
/// paints its mark in the rectangle given, in the ink given.
fn key(ui: &mut egui::Ui, rect: egui::Rect, id: egui::Id, lit: bool, draw: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32)) -> bool {
    let t = Tokens::get();
    let response = ui.interact(rect, id, Sense::click());
    let grow = ui.ctx().animate_bool_with_time(id, response.hovered(), KEY_GROW);
    // Eased: quick at first, settling.
    let grow = 1.0 - (1.0 - grow).powi(3);
    let shown = egui::Rect::from_center_size(rect.center(), rect.size() * (1.0 + KEY_GROWN * grow));
    let fill = if lit { t.selected_bg } else if response.hovered() { t.hover } else { t.control_fill };
    ui.painter().rect(shown, t.control_radius, fill, egui::Stroke::new(1.0, t.control_border), egui::StrokeKind::Inside);
    draw(ui.painter(), shown, if lit { t.selected_ink } else { t.form_ink });
    response.clicked()
}

/// The keyboard: digits, letters, `-` and `_`, the case key and the backspace, then Clear and the
/// space bar; each key `height` tall and as wide as ten fit across `rect`. It types into the name.
fn keyboard_keys(ui: &mut egui::Ui, rect: egui::Rect, height: f32, browse: &mut Browse) {
    use solidcraft_ui_text::tr;
    let t = Tokens::get();
    let gap = t.space_4;
    let width = ((rect.width() - 9.0 * gap) / 10.0).max(8.0);
    let key_h = (height - gap).max(8.0);
    let font = egui::FontId::proportional((key_h * 0.48).clamp(10.0, 22.0));
    let at = |row: usize, column: f32, span: f32| {
        egui::Rect::from_min_size(egui::pos2(rect.left() + column * (width + gap), rect.top() + row as f32 * height), vec2(span * width + (span - 1.0) * gap, key_h))
    };
    let base = egui::Id::unique("sc_vr_files_keys");
    let mut typed: Option<char> = None;
    for (r, letters) in KEYS.iter().enumerate() {
        // The last row starts one key in, after the case key.
        let first = if r == 3 { 1.0 } else { 0.0 };
        for (c, letter) in letters.chars().enumerate() {
            let shown = if browse.capitals { letter.to_ascii_uppercase() } else { letter };
            let place = at(r, first + c as f32, 1.0);
            crate::scenario::publish_target(&format!("vr_files:key:{letter}"), place);
            if key(ui, place, base.with((r, c)), false, |p, k, ink| {
                p.text(k.center(), egui::Align2::CENTER_CENTER, shown, font.clone(), ink);
            }) {
                typed = Some(shown);
            }
        }
    }
    // The case key: an arrow up.
    let case = at(3, 0.0, 1.0);
    crate::scenario::publish_target("vr_files:key:case", case);
    if key(ui, case, base.with("case"), browse.capitals, |p, k, ink| {
        let s = k.height().min(k.width()) * 0.22;
        let c = k.center();
        let points = vec![
            egui::pos2(c.x, c.y - s * 1.3),
            egui::pos2(c.x + s * 1.2, c.y),
            egui::pos2(c.x + s * 0.5, c.y),
            egui::pos2(c.x + s * 0.5, c.y + s * 1.2),
            egui::pos2(c.x - s * 0.5, c.y + s * 1.2),
            egui::pos2(c.x - s * 0.5, c.y),
            egui::pos2(c.x - s * 1.2, c.y),
        ];
        p.add(egui::Shape::closed_line(points, egui::Stroke::new(1.5, ink)));
    }) {
        browse.capitals = !browse.capitals;
    }
    // The backspace: an arrow's head with a cross in it.
    let back = at(3, 9.0, 1.0);
    crate::scenario::publish_target("vr_files:key:backspace", back);
    if key(ui, back, base.with("backspace"), false, |p, k, ink| {
        let s = k.height().min(k.width()) * 0.2;
        let c = k.center();
        let points = vec![
            egui::pos2(c.x - s * 2.0, c.y),
            egui::pos2(c.x - s, c.y - s * 1.2),
            egui::pos2(c.x + s * 1.8, c.y - s * 1.2),
            egui::pos2(c.x + s * 1.8, c.y + s * 1.2),
            egui::pos2(c.x - s, c.y + s * 1.2),
        ];
        p.add(egui::Shape::closed_line(points, egui::Stroke::new(1.5, ink)));
        let x = egui::pos2(c.x + s * 0.4, c.y);
        let d = s * 0.5;
        p.line_segment([x + vec2(-d, -d), x + vec2(d, d)], egui::Stroke::new(1.5, ink));
        p.line_segment([x + vec2(-d, d), x + vec2(d, -d)], egui::Stroke::new(1.5, ink));
    }) {
        browse.name.pop();
    }
    // Clear, and the space bar: a long low bracket.
    let clear = at(4, 0.0, 2.0);
    crate::scenario::publish_target("vr_files:key:clear", clear);
    let words = tr("vr.files_clear");
    if key(ui, clear, base.with("clear"), false, |p, k, ink| {
        p.text(k.center(), egui::Align2::CENTER_CENTER, words, egui::FontId::proportional(t.font_label), ink);
    }) {
        browse.name.clear();
    }
    let space = at(4, 2.0, 6.0);
    crate::scenario::publish_target("vr_files:key:space", space);
    if key(ui, space, base.with("space"), false, |p, k, ink| {
        let w = k.width() * 0.25;
        let c = k.center() + vec2(0.0, k.height() * 0.12);
        let h = k.height() * 0.14;
        let points = vec![egui::pos2(c.x - w, c.y - h), egui::pos2(c.x - w, c.y), egui::pos2(c.x + w, c.y), egui::pos2(c.x + w, c.y - h)];
        p.add(egui::Shape::line(points, egui::Stroke::new(1.5, ink)));
    }) {
        typed = Some(' ');
    }
    if let Some(c) = typed
        && browse.name.chars().count() < MOST_NAME_CHARS
    {
        browse.name.push(c);
    }
}

/// The foot: the kinds of file to show (where there are several) at the left; Cancel and what
/// the request does at the right.
fn foot(ui: &mut egui::Ui, rect: egui::Rect, request: &Request, roots: &[PathBuf], browse: &mut Browse) -> Option<Outcome> {
    use crate::ui_kit::{Button, button};
    use solidcraft_ui_text::{format, tr};
    let t = Tokens::get();
    let mut outcome = None;
    let mut right = ui.new_child(egui::UiBuilder::new().id_salt("sc_vr_files_foot").max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
    let (words, enabled, chosen): (String, bool, Vec<String>) = match request.mode {
        Mode::Open => (tr("vr.files_open").to_string(), !browse.chosen.is_empty(), browse.chosen.iter().take(1).map(|p| p.to_string_lossy().into_owned()).collect()),
        Mode::OpenMany => {
            let words = if browse.chosen.len() > 1 { format("vr.files_open_count", &[("count", &browse.chosen.len().to_string())]) } else { tr("vr.files_open").to_string() };
            (words, !browse.chosen.is_empty(), browse.chosen.iter().map(|p| p.to_string_lossy().into_owned()).collect())
        }
        Mode::Folder => (tr("vr.files_choose_folder").to_string(), within(&browse.folder, roots) && browse.folder.is_dir(), vec![browse.folder.to_string_lossy().into_owned()]),
        Mode::Save => match save_target(browse) {
            Ok((path, there)) => (tr(if there { "vr.files_replace" } else { "vr.files_save" }).to_string(), within(&path, roots), vec![path.to_string_lossy().into_owned()]),
            Err(_) => (tr("vr.files_save").to_string(), false, Vec::new()),
        },
    };
    let primary = right.add_enabled_ui(enabled, |ui| button(ui, words, Button::Primary)).inner;
    crate::scenario::publish_target("vr_files:do", primary.rect);
    if primary.clicked() && enabled && !chosen.is_empty() {
        outcome = Some(Outcome::Chosen(chosen));
    }
    right.add_space(t.space_8);
    let cancel = button(&mut right, tr("vr.files_cancel"), Button::Normal);
    crate::scenario::publish_target("vr_files:cancel", cancel.rect);
    if cancel.clicked() {
        outcome = Some(Outcome::Cancel);
    }
    // The kinds of file, where the request offers several.
    let kinds = groups(request);
    if kinds.len() > 1 {
        let room = right.available_rect_before_wrap();
        let mut left = right.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::left_to_right(egui::Align::Center)));
        left.set_clip_rect(room);
        for (i, kind) in kinds.iter().enumerate() {
            let on = i == browse.group;
            let chip = button(&mut left, kind.label.clone(), if on { Button::SmallSelected } else { Button::Small });
            crate::scenario::publish_target(&format!("vr_files:kind:{i}"), chip.rect);
            if chip.clicked() && !on {
                browse.group = i;
                browse.read(request);
            }
        }
    }
    outcome
}
