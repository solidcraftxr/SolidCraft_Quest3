//! The headset host: where it keeps what it writes, the window no one sees, and (on a computer's
//! GPU, without a headset) SolidCraft started on that window as the headset starts it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::hidden;
use crate::host::{Report, Sample, spread};
use crate::storage::{self, Dirs, Every, PrefsFile};

#[test]
fn the_hidden_window_is_its_size_at_one_pixel_a_point() {
    let raw = hidden::raw_input(2.5, 4096, Vec::new());
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(hidden::SIZE[0], hidden::SIZE[1]));
    assert_eq!(raw.screen_rect, Some(rect));
    assert_eq!(raw.time, Some(2.5));
    assert_eq!(raw.max_texture_side, Some(4096));
    assert!(raw.focused && raw.events.is_empty());
    let root = raw.viewports.get(&egui::ViewportId::ROOT);
    assert_eq!(root.and_then(|v| v.native_pixels_per_point), Some(hidden::PIXELS_PER_POINT));
    assert_eq!(root.and_then(|v| v.inner_rect), Some(rect));
    assert_eq!(root.and_then(|v| v.focused), Some(true));
    // The picture is the window's size in pixels, and never bigger than the device draws.
    assert_eq!(hidden::pixels(8192), [1280, 800]);
    assert_eq!(hidden::pixels(1024), [1024, 800]);
    assert_eq!(hidden::pixels(0), [1, 1]);
}

/// A folder of its own for one test, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("solidcraft-headset-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The file window offers the designs first, then the exports and the pictures, in the shared
/// folder where there is one (and then the designs the app kept among its own files before);
/// without one, all among the app's own files.
#[test]
fn the_file_window_offers_the_designs_first_then_the_exports_and_pictures() {
    use solidcraft_ui_egui::vr_files::Kind;
    let files = Path::new("/data/user/0/io.tangencylabs.solidcraft.headset/files");
    let external = Path::new("/sdcard/Android/data/io.tangencylabs.solidcraft.headset/files");
    let shared = Dirs::under(files).sharing(external);
    let places = shared.file_places();
    let kinds: Vec<Kind> = places.iter().map(|p| p.kind).collect();
    assert_eq!(kinds, [Kind::Designs, Kind::Exports, Kind::Pictures, Kind::Other]);
    assert_eq!(places[0].path, storage::shared_designs(external));
    assert_eq!(places[1].path, storage::shared_exports(external));
    assert_eq!(places[2].path, storage::shared_pictures(external));
    assert_eq!(places[3].path, shared.own_designs());
    let own = Dirs::under(files);
    let places = own.file_places();
    assert_eq!(places.len(), 3);
    assert!(places.iter().all(|p| p.path.starts_with(&own.data)), "{places:?}");
    assert!(places.iter().all(|p| p.label.starts_with("vr.files_place_")));
}

#[test]
fn android_folders_are_under_the_apps_files() {
    let files = Path::new("/data/user/0/io.tangencylabs.solidcraft.headset/files");
    let dirs = Dirs::under(files);
    for (what, path) in [("data", &dirs.data), ("cache", &dirs.cache)] {
        assert!(path.starts_with(files) && path != files, "{what}: {}", path.display());
    }
    assert_ne!(dirs.data, dirs.cache);
    for path in [dirs.prefs(), dirs.recovery(), dirs.designs()] {
        assert!(path.starts_with(&dirs.data), "{}", path.display());
    }
    // The designs File › Open lists from a computer: in the external files folder adb writes to.
    let external = Path::new("/sdcard/Android/data/io.tangencylabs.solidcraft.headset/files");
    assert_eq!(storage::shared_designs(external), external.join("designs"));
    // On a computer, apart from the desktop app's own preferences and autosaves.
    let pc = Dirs::beside_desktop(Path::new("/home/me/.local/share/solidcraft"), Path::new("/home/me/.cache/solidcraft"));
    assert_ne!(pc.recovery(), Path::new("/home/me/.local/share/solidcraft/recovery"));
    assert!(pc.prefs().starts_with("/home/me/.local/share/solidcraft") && pc.cache.starts_with("/home/me/.cache/solidcraft"));
}

#[test]
fn preferences_are_written_only_when_they_changed() {
    let dir = scratch("prefs");
    let path = dir.join("prefs.json");
    let mut file = PrefsFile::new(path.clone());
    assert_eq!(file.read(), None, "no file at the first start");
    assert_eq!(file.write_if_changed("{\"a\":1}"), Ok(true), "the folder is made");
    assert_eq!(file.write_if_changed("{\"a\":1}"), Ok(false));
    assert_eq!(file.write_if_changed("{\"a\":2}"), Ok(true));
    assert_eq!(std::fs::read_to_string(&path).ok().as_deref(), Some("{\"a\":2}"));
    // The next start reads what was written, and does not write it back.
    let mut next = PrefsFile::new(path);
    assert_eq!(next.read().as_deref(), Some("{\"a\":2}"));
    assert_eq!(next.write_if_changed("{\"a\":2}"), Ok(false));
    let names: Vec<_> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.file_name()).collect();
    assert_eq!(names, ["prefs.json"], "nothing is left beside it");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SolidCraft on the hidden window as the headset starts it, on this computer's GPU and with no
/// VR session: the sample design open in the design view, which gives the headset its picture
/// frame after frame, and the preferences kept on closing. Skipped without a Vulkan adapter (the
/// headset's graphics API).
#[cfg(any(target_os = "windows", target_os = "linux"))]
#[test]
fn the_app_runs_on_the_hidden_window_with_the_sample_in_its_design_view() {
    use crate::host::Host;
    use egui_wgpu::wgpu;
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(desc);
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("skipped: no Vulkan adapter");
        return;
    };
    let Ok((device, queue)) = pollster::block_on(adapter.request_device(&solidcraft_vr_ui::headset_device(&adapter))) else {
        eprintln!("skipped: no Vulkan device");
        return;
    };
    let dir = scratch("host");
    let dirs = Dirs::under(&dir);
    // As the program does before its first command (`host::run`).
    solidcraft_engine_app::install();
    let mut host = Host::new(solidcraft_xr::Gpu { instance, adapter, device, queue }, Some(&dirs));
    assert!(host.app.viewport.gpu.is_some(), "the 3D view has its pipelines");
    assert_eq!(host.app.session.doc.name, "Sample Plate");
    assert!(!host.app.session.doc.features.is_empty(), "the sample was built");
    assert!(solidcraft_vr_ui::design_folders().contains(&dirs.designs()), "File › Open lists the designs saved in the headset");
    // The design view, not the start page: with VR on, each pass publishes what the headset draws.
    host.app.viewport.stereo.on = true;
    for _ in 0..3 {
        let raw = host.input();
        host.pass(raw);
        assert!(host.app.viewport.stereo.take().is_some(), "the design view gave the headset its picture");
    }
    // A screenshot (`ui.screenshot`) of the window no one sees: copied out of its picture and
    // handed back a pass or two later, the window's size.
    let (tx, shot) = std::sync::mpsc::channel();
    host.ctx.request_screenshot(move |image| {
        let _ = tx.send(image.resolution());
    });
    let mut size = None;
    for _ in 0..200 {
        let raw = host.input();
        host.pass(raw);
        size = shot.try_recv().ok();
        if size.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(size, Some(hidden::pixels(host.rs.device.limits().max_texture_dimension_2d).map(|p| p as usize)));
    // The preferences: written at the first look, then only for a change to them (or after a while).
    let start = Instant::now();
    let second = Duration::from_secs(1);
    assert!(host.prefs_due(start));
    host.write_prefs();
    assert!(dirs.prefs().is_file(), "the preferences were written");
    assert!(!host.prefs_due(start + 2 * second), "unchanged: nothing to write");
    host.app.preferences.msaa = if host.app.preferences.msaa == 2 { 4 } else { 2 };
    assert!(!host.prefs_due(start + 2 * second + second / 2), "at most one look a second");
    assert!(host.prefs_due(start + 3 * second), "a change is written within a second");
    host.write_prefs();
    assert!(std::fs::read_to_string(dirs.prefs()).is_ok_and(|text| text.contains(&format!("\"msaa\":{}", host.app.preferences.msaa))));
    assert!(host.prefs_due(start + storage::PREFS_ALL_EVERY + second), "and everything after a while");
    // Paused (Android may end the app from then on): an edit since the last autosave is kept now.
    let kept =
        || std::fs::read_dir(dirs.recovery()).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).count();
    assert_eq!(kept(), 0, "the sample is unchanged: nothing to keep");
    host.app.run("solid.box", serde_json::json!({"length": 10, "width": 10, "height": 10})).expect("a box");
    host.flush();
    assert_eq!(kept(), 1, "the edit is kept for recovery at once");
    // Closing keeps a preference changed just before.
    host.app.preferences.msaa = if host.app.preferences.msaa == 2 { 4 } else { 2 };
    host.close();
    assert!(dirs.designs().is_dir() && dirs.recovery().is_dir());
    assert!(
        std::fs::read_to_string(dirs.prefs()).is_ok_and(|text| text.contains(&format!("\"msaa\":{}", host.app.preferences.msaa))),
        "kept on closing"
    );
    drop(host);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn preferences_are_compared_once_a_second_and_written_out_once_a_minute() {
    for every in [storage::PREFS_CHANGED_EVERY, storage::PREFS_ALL_EVERY] {
        let mut look = Every::new(every);
        let start = Instant::now();
        assert!(look.due(start), "the first look is at once");
        assert!(!look.due(start + every / 2));
        assert!(look.due(start + every));
        assert!(!look.due(start + every + every / 2));
        // A clock read out of order counts as no time at all.
        assert!(!look.due(start));
    }
    assert!(storage::PREFS_CHANGED_EVERY <= Duration::from_secs(1) && storage::PREFS_ALL_EVERY >= Duration::from_secs(30));
}

#[test]
fn the_frames_report_gives_the_median_the_95th_percentile_and_the_longest() {
    assert_eq!(spread(Vec::new()), [0, 0, 0]);
    assert_eq!(spread(vec![7]), [7, 7, 7]);
    assert_eq!(spread((1..=100).rev().collect()), [51, 95, 100]);
}

/// `vr.state`'s frame numbers: the frames so far, and the last report the log gave, as numbers.
#[cfg(any(target_os = "windows", target_os = "linux"))]
#[test]
fn the_frames_report_is_numbers_for_the_control_channel_too() {
    let start = Instant::now();
    let mut report = Report::new(start);
    let ms = Duration::from_millis;
    let sample = Sample { headset: ms(3), waited: ms(1), drew: ms(2), ui: ms(8), paint: ms(2), gpu: None };
    let mut at = start;
    for _ in 0..10 {
        at += ms(14);
        report.frame(at, sample);
    }
    let now = report.json(at);
    assert_eq!(now["now"]["frames"], 10, "{now}");
    assert_eq!(now["now"]["ms"]["logic_and_ui"], serde_json::json!([8.0, 8.0, 8.0]), "{now}");
    assert_eq!(now["now"]["ms"]["work"][0], 13.0, "{now}");
    assert!(now["last"].is_null(), "the log has said nothing yet");
    // Past the report's time the log speaks, and its numbers stay for the next look.
    report.frame(at + Duration::from_secs(31), sample);
    let later = report.json(at + Duration::from_secs(31));
    assert_eq!(later["last"]["frames"], 11, "{later}");
    assert_eq!(later["now"]["frames"], 0, "{later}");
}

/// `vr.hands` is checked whole before anything changes: what each hand's script holds, how
/// long, and every way it can be wrong said by name.
#[cfg(any(target_os = "windows", target_os = "linux"))]
#[test]
fn vr_hands_requests_are_checked_whole_before_anything_changes() {
    use crate::control::parse_hands;
    use serde_json::{Value, json};
    use solidcraft_vr_ui::{Facing, Hold, Space};
    let now = Instant::now();
    let ok = |v: Value| parse_hands(&v, now).unwrap_or_else(|e| panic!("{v}: {e}"));
    // Nothing asked: nothing changes.
    let none = ok(json!({}));
    assert_eq!((none.clear, none.hands, none.hold), (false, [None, None], Hold::Cleared));
    assert_eq!(ok(Value::Null), none);
    // The right hand a little below the eyes, pointing at the model, trigger and A down, for
    // three frames; the left is left as it is.
    let r = ok(json!({"right": {"aim": {"position": [0.1, -0.2, -0.3], "at": "model"}, "trigger": 1, "buttons": ["a"]}, "frames": 3}));
    assert_eq!(r.hold, Hold::Frames(3));
    assert!(r.hands[0].is_none());
    let script = r.hands[1].flatten().unwrap();
    let aim = script.aim.unwrap();
    assert_eq!((aim.position, aim.facing, aim.space, aim.up), ([0.1, -0.2, -0.3], Facing::Model, Space::Head, None));
    assert!(script.grip.is_none(), "the aim alone: the session reads it for the grip too");
    assert_eq!((script.trigger, script.squeeze, script.stick), (Some(1.0), None, None));
    assert_eq!((script.primary, script.secondary, script.stick_click, script.menu), (Some(true), Some(false), Some(false), Some(false)));
    // `pose` places both, in the room; `null` gives a hand back to its controller; seconds.
    let pose = json!({"position": [0, 1, -0.5], "forward": [0, 0, -1], "up": [0, 0, 1]});
    let r = ok(json!({"left": {"pose": pose}, "right": null, "space": "room", "seconds": 2.5}));
    let script = r.hands[0].flatten().unwrap();
    assert_eq!(script.grip, script.aim);
    let pose = script.aim.unwrap();
    assert_eq!((pose.facing, pose.space, pose.up), (Facing::Forward([0.0, 0.0, -1.0]), Space::Room, Some([0.0, 0.0, 1.0])));
    assert_eq!(r.hands[1], Some(None));
    assert!(matches!(r.hold, Hold::Until(at) if at > now));
    // A pose's own space wins; with no way to face, it points ahead; a turn, a point.
    let (grip, aim) = (json!({"position": [0, 0, 0], "space": "room"}), json!({"position": [0, 0, 0], "orientation": [0, 0, 0, 1]}));
    let r = ok(json!({"left": {"grip": grip, "aim": aim, "stick": [0.5, -1], "stick_click": true}}));
    let script = r.hands[0].flatten().unwrap();
    assert_eq!(script.grip.map(|g| (g.space, g.facing)), Some((Space::Room, Facing::Forward([0.0, 0.0, -1.0]))));
    assert_eq!(script.aim.map(|a| (a.space, a.facing)), Some((Space::Head, Facing::Orientation([0.0, 0.0, 0.0, 1.0]))));
    assert_eq!((script.stick, script.stick_click, script.primary), (Some([0.5, -1.0]), Some(true), None));
    let at = ok(json!({"right": {"aim": {"position": [0, 0, 0], "at": [1, 2, 3]}}}));
    assert_eq!(at.hands[1].flatten().and_then(|s| s.aim).map(|a| a.facing), Some(Facing::At([1.0, 2.0, 3.0])));
    // "none": no controller at all; clear first.
    let r = ok(json!({"left": "none", "clear": true}));
    assert!(r.clear && r.hands[0].flatten().is_some_and(|s| s.absent));
    // Wrong or hostile: refused, saying what.
    for (bad, says) in [
        (json!([1, 2]), "must be an object"),
        (json!({"rigth": {}}), "unknown field `rigth`"),
        (json!({"frames": 0}), "frames"),
        (json!({"frames": 1.5}), "frames"),
        (json!({"frames": 3, "seconds": 1}), "not both"),
        (json!({"seconds": -1}), "seconds"),
        (json!({"seconds": 1e9}), "seconds"),
        (json!({"clear": "yes"}), "clear"),
        (json!({"space": "moon"}), "space"),
        (json!({"left": 7}), "must be an object"),
        (json!({"left": "nobody"}), "must be an object"),
        (json!({"left": {"trigger": 1.5}}), "trigger"),
        (json!({"left": {"squeeze": "full"}}), "squeeze"),
        (json!({"left": {"stick": [0, 2]}}), "stick"),
        (json!({"left": {"stick": [0]}}), "stick"),
        (json!({"left": {"buttons": ["a"]}}), "no button `a`"),
        (json!({"right": {"buttons": ["x"]}}), "no button `x`"),
        (json!({"left": {"buttons": "x"}}), "list"),
        (json!({"left": {"buttons": ["x"], "primary": true}}), "not both"),
        (json!({"left": {"menu": 1}}), "menu"),
        (json!({"left": {"pose": {"position": [0, 0, 0]}, "aim": {"position": [0, 0, 0]}}}), "pose places both"),
        (json!({"left": {"aim": {"forward": [0, 0, -1]}}}), "needs a position"),
        (json!({"left": {"aim": {"position": [0, 0, 1e9]}}}), "position"),
        (json!({"left": {"aim": {"position": [0, 0, "x"]}}}), "position"),
        (json!({"left": {"aim": {"position": [0, 0, 0], "forward": [0, 0, 0]}}}), "not zero"),
        (json!({"left": {"aim": {"position": [0, 0, 0], "up": [0, 0, 0]}}}), "not zero"),
        (json!({"left": {"aim": {"position": [0, 0, 0], "forward": [0, 0, -1], "at": "model"}}}), "one of"),
        (json!({"left": {"aim": {"position": [0, 0, 0], "orientation": [0, 0, 0, 0]}}}), "quaternion"),
        (json!({"left": {"aim": {"position": [0, 0, 0], "at": "the model"}}}), "at"),
        (json!({"left": {"aim": {"position": [0, 0, 0], "space": "moon"}}}), "space"),
        (json!({"left": {"aim": {"position": [0, 0, 0], "speed": 2}}}), "unknown field `speed`"),
    ] {
        match parse_hands(&bad, now) {
            Ok(r) => panic!("{bad} was taken: {r:?}"),
            Err(e) => assert!(e.contains(says), "{bad}: {e}"),
        }
    }
}

/// The headset's own requests are said to read, but for scripting the controllers; the rest as
/// the desktop says.
#[cfg(any(target_os = "windows", target_os = "linux"))]
#[test]
fn the_headset_tells_its_reads_from_its_changes() {
    use crate::control::effect;
    use serde_json::json;
    use solidcraft_control::Effect;
    assert_eq!(effect("vr.state", &json!({})), Effect::ReadsOnly);
    assert_eq!(effect("vr.eye_picture", &json!({})), Effect::ReadsOnly);
    assert_eq!(effect("vr.hands", &json!({})), Effect::ReadsOnly, "only asks what is scripted");
    assert_eq!(effect("vr.hands", &json!({"clear": true})), Effect::Changes);
    assert_eq!(effect("ui.inspect", &json!({})), Effect::ReadsOnly);
    assert_eq!(effect("engine.execute", &json!({"command": "solid.fillet"})), Effect::Changes);
}

/// On a headset the channel opens for the run when its listen file appears (`cargo xtask headset
/// control` writes it): the port it names, the default one for anything else.
#[cfg(any(target_os = "windows", target_os = "linux"))]
#[test]
fn the_listen_file_names_the_port_for_the_run() {
    use crate::control::{LISTEN_FILE, read_listen_file};
    let dir = scratch("listen");
    let file = dir.join(LISTEN_FILE);
    assert_eq!(read_listen_file(&file), None, "no file: no channel");
    let _ = std::fs::create_dir_all(&dir);
    for (text, port) in [("27900\n", 27900), ("", 27878), ("default", 27878), ("80", 1024), ("0", 27878), ("99999", 27878)] {
        let _ = std::fs::write(&file, text);
        assert_eq!(read_listen_file(&file).map(|(_, port)| port), Some(port), "{text:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The channel end to end, with no headset: a client with the token from the token file gets
/// `vr.*` answered by the host (the state, a script of the controllers, refusals), the rest by
/// the app, and `control.capabilities` names the headset's own; a hand scripted until cleared goes
/// back to its controller when the connection that scripted it closes; closing removes the files.
#[cfg(any(target_os = "windows", target_os = "linux"))]
#[test]
fn the_channel_answers_vr_requests_itself_and_hands_the_rest_to_the_app() {
    use crate::control::{Control, HEADSET, Options, keep_tokens_in};
    use serde_json::{Value, json};
    use solidcraft_xr::input::Hand;
    use std::io::{BufRead, BufReader, Write};
    let dir = scratch("control");
    assert!(keep_tokens_in(dir.clone()), "the only test that names the token folder");
    // As the program does before its first command (`host::run`).
    solidcraft_engine_app::install();
    let mut app = solidcraft_ui_egui::SolveApp::new(Default::default(), Default::default());
    // Any free port, as a launch's `--control` would name one.
    let mut control = Control::start(&mut app, Options { port: Some(0), listen_file: None });
    let port = HEADSET.read_current_port().expect("the discovery file names the port");
    let token = HEADSET.client_token(port, None).expect("the token file").token;
    assert!(dir.join("control").join(format!("{port}.token")).is_file());
    let client = std::thread::spawn(move || {
        let stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let mut out = stream.try_clone().unwrap();
        let mut lines = BufReader::new(stream);
        let mut ask = move |v: Value| -> Value {
            writeln!(out, "{v}").unwrap();
            let mut line = String::new();
            lines.read_line(&mut line).unwrap();
            serde_json::from_str(&line).unwrap()
        };
        let state = ask(json!({"id": 1, "method": "vr.state", "params": {}, "token": token}));
        let right = json!({"aim": {"position": [0, -0.2, -0.3]}, "trigger": 1});
        let script = ask(json!({"id": 2, "method": "vr.hands", "params": {"right": right, "frames": 3}}));
        let wrong = ask(json!({"id": 3, "method": "vr.hands", "params": {"left": {"trigger": 2}}}));
        let picture = ask(json!({"id": 4, "method": "vr.eye_picture"}));
        let capabilities = ask(json!({"id": 5, "method": "control.capabilities"}));
        let app = ask(json!({"id": 6, "method": "document.revision"}));
        let held = ask(json!({"id": 7, "method": "vr.hands", "params": {"left": {"squeeze": 1}}}));
        [state, script, wrong, picture, capabilities, app, held]
    });
    // The frames: the host takes the channel's requests, the app runs the rest in its pass.
    let mut vr = solidcraft_vr_ui::Vr::off(solidcraft_xr::Found::Ready);
    let report = Report::new(Instant::now());
    let ctx = egui::Context::default();
    let deadline = Instant::now() + Duration::from_secs(60);
    while !client.is_finished() && Instant::now() < deadline {
        control.pump(&mut vr, &report, Instant::now());
        // No painter takes the pass's textures here.
        ctx.run_ui(egui::RawInput::default(), |ui| app.logic(ui.ctx())).textures_delta.clear();
        std::thread::sleep(Duration::from_millis(2));
    }
    let [state, script, wrong, picture, capabilities, revision, held] = client.join().expect("the client");
    assert_eq!((&state["ok"], &state["result"]["status"], &state["result"]["session"]), (&json!(true), &json!("off"), &json!(false)), "{state}");
    assert!(state["result"]["frames"]["now"].is_object() && state["result"]["hands"]["right"].is_object(), "{state}");
    let right = &script["result"]["right"];
    assert_eq!((&script["ok"], &right["frames_left"], &script["result"]["left"]), (&json!(true), &json!(3), &Value::Null), "{script}");
    assert!(matches!(vr.virtual_hand(Hand::Right), Some((_, solidcraft_vr_ui::Hold::Frames(3)))));
    assert!(wrong["ok"] == false && wrong["error"].as_str().is_some_and(|e| e.contains("trigger")), "{wrong}");
    assert_eq!(held["result"]["left"]["scripted"], json!(["squeeze"]), "the refused trigger was never set: {held}");
    assert!(picture["ok"] == false && picture["error"].as_str().is_some_and(|e| e.contains("not available")), "{picture}");
    assert_eq!(capabilities["result"]["vr"], json!(["vr.state", "vr.hands"]), "{capabilities}");
    assert_eq!(revision["ok"], true, "the app answered: {revision}");
    assert!(revision["result"]["revision"].is_u64(), "{revision}");
    assert_eq!(held["result"]["left"]["until"], "cleared", "{held}");
    // The client has gone: its script held until cleared goes with its connection.
    let deadline = Instant::now() + Duration::from_secs(20);
    while vr.virtual_hand(Hand::Left).is_some() && Instant::now() < deadline {
        control.pump(&mut vr, &report, Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(vr.virtual_hand(Hand::Left).is_none(), "the connection closed: the left hand is its controller again");
    control.close();
    assert!(!dir.join("control").join(format!("{port}.token")).exists() && HEADSET.read_current_port().is_none(), "closing removes the files");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_frame_shown_a_frame_or_more_after_it_was_due_is_late() {
    let start = Instant::now();
    let mut report = Report::new(start);
    let ms = Duration::from_millis;
    let sample = Sample { headset: ms(3), waited: ms(1), drew: ms(2), ui: ms(8), paint: ms(2), gpu: None };
    // Every 14 ms, but for one frame 30 ms after the one before.
    let mut at = start;
    for k in 0..20 {
        at += if k == 10 { ms(30) } else { ms(14) };
        report.frame(at, sample);
    }
    let text = report.text(at - start);
    assert!(text.contains(", 1 late;"), "{text}");
    assert!(text.contains("work 13.0/13.0/13.0"), "the work leaves the wait out: {text}");
    assert!(text.contains("logic and UI 8.0/8.0/8.0"), "{text}");
    assert!(!text.contains("gpu"), "no GPU time taken, none said: {text}");
}

/// The GPU's time, where frames have one, is said after the parts over those frames alone (the
/// others left out, not counted as nothing), and given as numbers too.
#[test]
fn the_gpus_time_is_said_over_the_frames_that_have_one() {
    let start = Instant::now();
    let mut report = Report::new(start);
    let ms = Duration::from_millis;
    let mut at = start;
    for k in 0..20u64 {
        at += ms(14);
        // Every other frame has one: seven of 6 ms, then three of 9 ms.
        let gpu = (k % 2 == 0).then(|| ms(if k < 14 { 6 } else { 9 }));
        report.frame(at, Sample { headset: ms(3), waited: ms(1), drew: ms(2), ui: ms(8), paint: ms(2), gpu });
    }
    let text = report.text(at - start);
    // After the parts, before how often the hidden window painted (none of these frames did).
    assert!(text.ends_with(", gpu 6.0/9.0/9.0; window painted 0 times"), "{text}");
    let numbers = report.numbers(at - start);
    assert_eq!(numbers["gpu_ms"], serde_json::json!([6.0, 9.0, 9.0]), "{numbers}");
    assert!(Report::new(start).numbers(ms(1))["gpu_ms"].is_null());
}

/// With the display's rate known, a frame is late against its budget, not against the usual
/// frame: at 72 Hz frames every 14 ms with every other one 28 ms later are half late, which the
/// median alone would not see; the budget is said with the numbers and kept past a report.
#[test]
fn a_frame_is_late_against_the_display_rate_when_it_is_known() {
    let start = Instant::now();
    let mut report = Report::new(start);
    let ms = Duration::from_millis;
    let sample = Sample { headset: ms(3), waited: ms(1), drew: ms(2), ui: ms(8), paint: ms(2), gpu: None };
    report.budget = Some(Duration::from_micros(13_889));
    let mut at = start;
    for k in 0..21 {
        at += if k % 2 == 0 { ms(14) } else { ms(28) };
        report.frame(at, sample);
    }
    let text = report.text(at - start);
    assert!(text.contains(", 10 late (a frame may take 13.9 ms);"), "{text}");
    let numbers = report.numbers(at - start);
    assert!((numbers["budget_ms"].as_f64().unwrap() - 13.889).abs() < 1e-6, "{numbers}");
    report.frame(at + Duration::from_secs(31), sample);
    assert_eq!(report.budget, Some(Duration::from_micros(13_889)), "kept for the next report");
}
