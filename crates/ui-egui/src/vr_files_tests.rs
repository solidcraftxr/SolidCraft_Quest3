//! The headset's file window (`vr_files`): what a folder lists, the names it takes, and a file
//! picker's request answered (or cancelled) in it.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use crate::OpenFilter;
use crate::scenario::Harness;
use crate::vr_files::{self, Kind, Mode, Place, Refused, Request, Shared};

/// A folder of its own for one test, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("solidcraft-vr-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir
}

/// Write `name` in `dir`, last changed `age` seconds after an hour ago.
fn write(dir: &Path, name: &str, age: u64) {
    let path = dir.join(name);
    std::fs::write(&path, "{}").expect("written");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let file = std::fs::File::options().write(true).open(&path).expect("open");
    file.set_modified(old + std::time::Duration::from_secs(age)).expect("dated");
}

fn poll<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
    Pin::new(future).poll(&mut Context::from_waker(Waker::noop()))
}

fn strings(extensions: &[&str]) -> Vec<String> {
    extensions.iter().map(|e| e.to_string()).collect()
}

/// A folder lists its folders first, then its files newest first (then by name), only those of
/// the kinds asked for (any case; none or `*`: any), never hidden ones; without files, only its
/// folders. A folder that is not there says why.
#[test]
fn a_folder_lists_its_folders_then_its_files_newest_first() {
    let dir = scratch("list");
    write(&dir, "Old.sc", 10);
    write(&dir, "Bracket.SC", 40);
    write(&dir, "Plate.step", 30);
    write(&dir, "notes.txt", 50);
    write(&dir, ".hidden.sc", 60);
    std::fs::create_dir_all(dir.join("Archive")).expect("a folder");
    std::fs::create_dir_all(dir.join(".cache")).expect("a hidden folder");
    let names = |listing: &vr_files::Listing| listing.entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    let designs = vr_files::list(&dir, &strings(&["sc", "step"]), true);
    assert_eq!(names(&designs), ["Archive", "Bracket.SC", "Plate.step", "Old.sc"]);
    assert!(designs.entries[0].folder && !designs.entries[1].folder);
    assert_eq!(designs.entries[1].bytes, 2, "its size");
    assert!(designs.entries[1].modified > designs.entries[3].modified);
    assert!(!designs.cut && designs.error.is_none());
    assert_eq!(names(&vr_files::list(&dir, &[], true)).len(), 5, "every file shown, the hidden ones not");
    assert_eq!(names(&vr_files::list(&dir, &strings(&["*"]), true)).len(), 5);
    assert_eq!(names(&vr_files::list(&dir, &strings(&["sc"]), false)), ["Archive"], "a folder's choice: folders only");
    let missing = vr_files::list(&dir.join("not-there"), &[], true);
    assert!(missing.entries.is_empty() && missing.error.is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file's kind is its extension, in any case, with or without its dot.
#[test]
fn a_file_matches_the_kinds_by_its_extension_in_any_case() {
    assert!(vr_files::matches("Bracket.STL", &strings(&["stl"])));
    assert!(vr_files::matches("Bracket.stl", &strings(&[".STL"])));
    assert!(!vr_files::matches("Bracket.stl", &strings(&["3mf"])));
    assert!(!vr_files::matches("stl", &strings(&["stl"])), "no extension");
    assert!(vr_files::matches("anything", &[]));
    assert!(vr_files::matches("anything", &strings(&["*"])));
}

/// A typed name becomes a file name with its extension once; a name no file can have is refused
/// with the reason.
#[test]
fn a_typed_name_is_a_file_name_or_the_reason_it_cannot_be() {
    assert_eq!(vr_files::file_name("Bracket", "sc"), Ok("Bracket.sc".into()));
    assert_eq!(vr_files::file_name("  Bracket v2  ", ".sc"), Ok("Bracket v2.sc".into()), "trimmed");
    assert_eq!(vr_files::file_name("Bracket.SC", "sc"), Ok("Bracket.sc".into()), "the extension once");
    assert_eq!(vr_files::file_name("Bracket.", "stl"), Ok("Bracket.stl".into()), "no dot at the end");
    assert_eq!(vr_files::file_name("part-1_a", ""), Ok("part-1_a".into()), "a folder's name: no extension");
    assert_eq!(vr_files::file_name("   ", "sc"), Err(Refused::Empty));
    assert_eq!(vr_files::file_name(".sc", "sc"), Err(Refused::Empty));
    assert_eq!(vr_files::file_name("a/b", "sc"), Err(Refused::Character('/')));
    assert_eq!(vr_files::file_name("what?", "sc"), Err(Refused::Character('?')));
    assert_eq!(vr_files::file_name("tab\there", "sc"), Err(Refused::Character('\t')));
    assert_eq!(vr_files::file_name("..", ""), Err(Refused::Empty));
    for reserved in ["CON", "nul", "Com1", "LPT9.backup"] {
        assert_eq!(vr_files::file_name(reserved, "sc"), Err(Refused::Reserved), "{reserved}");
    }
    assert_eq!(vr_files::file_name("Company", "sc"), Ok("Company.sc".into()), "not a device's name");
    assert_eq!(vr_files::file_name(&"x".repeat(300), "sc"), Err(Refused::TooLong));
    // A name offered with a slash in it (a design's own) becomes one the keyboard can change.
    assert_eq!(vr_files::clean_name(" A/B: v2 "), "A-B- v2");
}

/// The name offered for a save is split into the name typed and an extension it may be saved
/// as: its own where it is one of them, else the first.
#[test]
fn the_name_offered_is_split_from_its_extension() {
    let exts = strings(&["sc", "scprt", "json"]);
    assert_eq!(vr_files::split_name("Bracket.sc", &exts), ("Bracket".into(), "sc".into()));
    assert_eq!(vr_files::split_name("Bracket.SCPRT", &exts), ("Bracket".into(), "scprt".into()));
    assert_eq!(vr_files::split_name("Bracket v1.2", &exts), ("Bracket v1.2".into(), "sc".into()), "a dot of its own");
    assert_eq!(vr_files::split_name("Bracket", &[]), ("Bracket".into(), String::new()));
}

/// Browsing stays under the places' folders: up stops at them, and a path that climbs out
/// (`..`) is never inside. With no folders given, anywhere.
#[test]
fn browsing_stays_under_the_places_folders() {
    let root = PathBuf::from("files").join("designs");
    let roots = vec![root.clone()];
    let inner = root.join("Archive").join("2026");
    assert!(vr_files::within(&inner, &roots));
    assert!(!vr_files::within(&root.join("..").join("control"), &roots), "climbing out");
    assert!(!vr_files::within(&PathBuf::from("files").join("control"), &roots));
    assert_eq!(vr_files::up(&inner, &roots), Some(root.join("Archive")));
    assert_eq!(vr_files::up(&root, &roots), None, "no higher than the place");
    assert!(vr_files::within(&PathBuf::from("anywhere"), &[]));
}

/// A request starts in the place for what it asks: a design's save among the designs, any
/// other save among the exports, a picture among the pictures, anything else among the designs.
#[test]
fn a_request_starts_in_the_place_for_what_it_asks() {
    let save = |extensions: &[&str]| Request { mode: Mode::Save, filters: vec![OpenFilter { label: String::new(), extensions: strings(extensions) }], ..Request::default() };
    assert_eq!(save(&["sc", "scprt", "scasm", "json"]).purpose(), Kind::Designs);
    assert_eq!(save(&["stl"]).purpose(), Kind::Exports);
    assert_eq!(save(&["usd", "usda", "usdc", "usdz"]).purpose(), Kind::Exports);
    let pictures = Request { filters: vec![OpenFilter { label: "Pictures".into(), extensions: strings(&["png", "JPG"]) }], ..Request::default() };
    assert_eq!(pictures.purpose(), Kind::Pictures);
    assert_eq!(Request::default().purpose(), Kind::Designs, "Open");
    assert_eq!(Request { mode: Mode::Folder, ..Request::default() }.purpose(), Kind::Designs);
}

/// The kinds of file offered: the command's own first, then all files; Open with none offers
/// what Open opens (designs and more) before all files.
#[test]
fn the_kinds_of_file_offered_start_with_the_commands_own() {
    crate::i18n::install();
    let mesh = Request { mode: Mode::OpenMany, filters: vec![OpenFilter { label: String::new(), extensions: strings(&["stl", "3MF"]) }], ..Request::default() };
    let groups = vr_files::groups(&mesh);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].extensions, strings(&["stl", "3mf"]));
    assert_eq!(groups[0].label, "STL, 3MF", "unnamed: its extensions");
    assert!(groups[1].extensions.is_empty(), "then all files");
    let open = vr_files::groups(&Request::default());
    assert_eq!(open.len(), 2);
    assert!(open[0].extensions.iter().any(|e| e == "sc") && open[0].extensions.iter().any(|e| e == "step"), "{:?}", open[0].extensions);
    assert_eq!(vr_files::groups(&Request { mode: Mode::Folder, ..Request::default() }).len(), 1);
}

/// A request waits until the window answers it: chosen, its paths; cancelled, none. One at a
/// time: the next cancels the one before; dropped, it is let go of. The answer is news once.
#[test]
fn a_request_waits_for_its_answer_and_says_it_once() {
    let shared = Shared::new(vec![Place { kind: Kind::Designs, label: "vr.files_place_designs", path: PathBuf::from("designs") }], true);
    let mut first = shared.ask(Request { name: "Bracket.sc".into(), mode: Mode::Save, ..Request::default() });
    assert_eq!(poll(&mut first), Poll::Pending);
    let (serial, request) = shared.asked().expect("asked");
    assert_eq!(request.name, "Bracket.sc");
    shared.answer(serial, vec!["designs/Bracket 2.sc".into()], Some(("Saved".into(), 1.0, false)));
    assert!(shared.asked().is_none());
    assert_eq!(poll(&mut first), Poll::Ready(vec!["designs/Bracket 2.sc".to_string()]));
    let picked = shared.take_picked().expect("news");
    assert_eq!((picked.serial, picked.mode, picked.paths.len()), (serial, Mode::Save, 1));
    assert!(shared.take_picked().is_none(), "once");
    // Cancelled: nothing chosen.
    let mut second = shared.ask(Request::default());
    shared.cancel();
    assert_eq!(poll(&mut second), Poll::Ready(Vec::new()));
    assert!(shared.take_picked().is_some_and(|p| p.paths.is_empty()));
    // The next request takes the place of one still waiting, which ends with nothing.
    let mut third = shared.ask(Request::default());
    let mut fourth = shared.ask(Request { mode: Mode::OpenMany, ..Request::default() });
    assert_eq!(poll(&mut third), Poll::Ready(Vec::new()));
    assert_eq!(poll(&mut fourth), Poll::Pending);
    let (serial, _) = shared.asked().expect("the fourth waits");
    shared.answer(serial + 1, vec!["x".into()], None);
    assert_eq!(poll(&mut fourth), Poll::Pending, "another request's answer is not its own");
    drop(fourth);
    assert!(shared.asked().is_none(), "dropped: let go of");
}

/// Installed, the app's pickers ask the window while a VR session runs, and the host's own
/// otherwise; the belt's quick Save is answered at once in the designs place, under the name's
/// file name only. With no places, nothing is installed.
#[test]
fn the_pickers_ask_the_window_while_a_session_runs() {
    let mut services = crate::Services::default();
    vr_files::install(&mut services);
    assert!(services.pick_open.is_none(), "no places: nothing installed");
    let designs = PathBuf::from("designs");
    services.vr_files = Shared::new(vec![Place { kind: Kind::Designs, label: "vr.files_place_designs", path: designs.clone() }], true);
    services.pick_save = Some(Box::new(|name, _| Box::pin(std::future::ready(Some(format!("native/{name}"))))));
    vr_files::install(&mut services);
    let shared = services.vr_files.clone();
    let save = |services: &crate::Services, name: &str| services.pick_save.as_ref().map(|pick| pick(name, &["stl"])).expect("a save picker");
    // No session: the host's own.
    assert_eq!(poll(&mut save(&services, "Plate.stl")), Poll::Ready(Some("native/Plate.stl".into())));
    assert!(shared.asked().is_none());
    // A session: the window.
    shared.set_active(true);
    let mut asked = save(&services, "Plate.stl");
    assert_eq!(poll(&mut asked), Poll::Pending);
    let (serial, request) = shared.asked().expect("the window asks");
    assert_eq!((request.mode, request.name.as_str()), (Mode::Save, "Plate.stl"));
    assert_eq!(request.purpose(), Kind::Exports);
    shared.answer(serial, vec!["exports/Plate.stl".into()], None);
    assert_eq!(poll(&mut asked), Poll::Ready(Some("exports/Plate.stl".into())));
    // Each picker asks in its own way.
    let folder = services.pick_folder.as_ref().map(|pick| pick("designs/Archive")).expect("a folder picker");
    assert_eq!(shared.asked().map(|(_, r)| (r.mode, r.start)), Some((Mode::Folder, Some(PathBuf::from("designs/Archive")))));
    drop(folder);
    let files = services.pick_files.as_ref().map(|pick| pick("Meshes", &["stl", "obj"])).expect("a files picker");
    assert_eq!(shared.asked().map(|(_, r)| (r.mode, r.filters[0].extensions.clone())), Some((Mode::OpenMany, strings(&["stl", "obj"]))));
    drop(files);
    assert!(shared.asked().is_none());
}

/// The belt's quick Save of a design never saved writes into the designs place under the name
/// given, with no window; a save after it asks the window again.
#[test]
fn a_quick_save_goes_into_the_designs_place_without_a_window() {
    let dir = scratch("quick");
    let mut h = Harness::new();
    h.app.run("solid.box", serde_json::json!({"length": 10, "width": 10, "height": 10})).expect("a box");
    h.app.services.vr_files = Shared::new(vec![Place { kind: Kind::Designs, label: "vr.files_place_designs", path: dir.clone() }], true);
    vr_files::install(&mut h.app.services);
    vr_files::set_active(&h.app, true);
    vr_files::save_quick(&mut h.app, "Bracket");
    assert!(vr_files::asked(&h.app).is_none(), "no window");
    h.settle();
    assert!(dir.join("Bracket.sc").is_file(), "saved into the designs place");
    // Save As asks the window.
    crate::toolbar::FileAction::SaveAs.run(&mut h.app);
    let (serial, request) = h.app.services.vr_files.asked().expect("the window asks");
    assert_eq!(request.mode, Mode::Save);
    assert_eq!(request.purpose(), Kind::Designs);
    h.app.services.vr_files.answer(serial, Vec::new(), None);
    h.frames(2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// One pass of the file window in `ctx`, 720 × 540 points, given `events`.
fn pass(h: &mut Harness, ctx: &egui::Context, events: Vec<egui::Event>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(720.0, 540.0))),
        events,
        focused: true,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| vr_files::show(&mut h.app, ui));
    out.textures_delta.clear();
}

/// A press and release on the window's control published as `name`.
fn click(h: &mut Harness, ctx: &egui::Context, name: &str) {
    pass(h, ctx, Vec::new());
    let at = solidcraft_ui_registry::handle_at(name).unwrap_or_else(|| panic!("no {name}"));
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    pass(h, ctx, vec![egui::Event::PointerMoved(at)]);
    pass(h, ctx, vec![button(true)]);
    pass(h, ctx, vec![button(false)]);
}

/// In the window's Save, the name offered is typed over on its keyboard, and Save answers with
/// that name in the folder shown, in the kind of file asked for.
#[test]
fn the_window_saves_under_the_name_typed_on_its_keyboard() {
    let dir = scratch("keys");
    write(&dir, "Old.stl", 10);
    let mut h = Harness::new();
    let shared = Shared::new(vec![Place { kind: Kind::Exports, label: "vr.files_place_exports", path: dir.clone() }], true);
    h.app.services.vr_files = shared.clone();
    let mut waiting = shared.ask(Request {
        mode: Mode::Save,
        filters: vec![OpenFilter { label: String::new(), extensions: strings(&["stl"]) }],
        name: "Plate.stl".into(),
        start: None,
    });
    let ctx = egui::Context::default();
    pass(&mut h, &ctx, Vec::new());
    for _ in 0.."Plate".len() {
        click(&mut h, &ctx, "vr_files:key:backspace");
    }
    for key in ["b", "1", "-", "space", "x"] {
        click(&mut h, &ctx, &format!("vr_files:key:{key}"));
    }
    click(&mut h, &ctx, "vr_files:do");
    let chosen = match poll(&mut waiting) {
        Poll::Ready(paths) => paths,
        Poll::Pending => panic!("not answered"),
    };
    assert_eq!(chosen, vec![dir.join("b1- x.stl").to_string_lossy().into_owned()]);
    // A name that is there already is offered as a replacement, still saved on a press.
    let mut again = shared.ask(Request {
        mode: Mode::Save,
        filters: vec![OpenFilter { label: String::new(), extensions: strings(&["stl"]) }],
        name: "Old.stl".into(),
        start: None,
    });
    click(&mut h, &ctx, "vr_files:do");
    assert_eq!(poll(&mut again), Poll::Ready(vec![dir.join("Old.stl").to_string_lossy().into_owned()]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// In the window's Open, a folder pressed is shown, a file pressed is chosen, and pressed again
/// is opened; Cancel answers that nothing was.
#[test]
fn the_window_opens_a_file_pressed_twice_and_cancel_chooses_nothing() {
    let dir = scratch("open");
    std::fs::create_dir_all(dir.join("Archive")).expect("a folder");
    write(&dir.join("Archive"), "Bracket.sc", 10);
    let mut h = Harness::new();
    let shared = Shared::new(vec![Place { kind: Kind::Designs, label: "vr.files_place_designs", path: dir.clone() }], true);
    h.app.services.vr_files = shared.clone();
    let mut waiting = shared.ask(Request::default());
    let ctx = egui::Context::default();
    click(&mut h, &ctx, "vr_files:row:0");
    click(&mut h, &ctx, "vr_files:row:0");
    assert_eq!(poll(&mut waiting), Poll::Pending, "chosen, not yet opened");
    click(&mut h, &ctx, "vr_files:row:0");
    assert_eq!(poll(&mut waiting), Poll::Ready(vec![dir.join("Archive").join("Bracket.sc").to_string_lossy().into_owned()]));
    let mut cancelled = shared.ask(Request::default());
    click(&mut h, &ctx, "vr_files:cancel");
    assert_eq!(poll(&mut cancelled), Poll::Ready(Vec::new()));
    let _ = std::fs::remove_dir_all(&dir);
}
