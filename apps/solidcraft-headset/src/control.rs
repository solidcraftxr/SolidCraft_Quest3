//! The headset app's control channel (docs/control-protocol.md, "VR"; docs/vr.md, "Driving it
//! from a computer"): the desktop's own, so every request the desktop's app answers is answered
//! here too, by the same `SolveApp` on the frames' thread between frames, and the headset's `vr.*`
//! requests, answered by the host, which owns the VR interface.
//!
//! On as the desktop's is: Preferences › AI › Agents through MCP › "Let AI agents connect" (off
//! by default) opens it and follows the setting (`control_switch`), and a launch can name a port
//! for its run. On a computer that is `--control PORT` or `SOLIDCRAFT_CONTROL_PORT`; on a headset,
//! which has neither, the file `control/listen.port` in the app's external files folder (only
//! `adb` and the app itself write there), looked for until a channel is open.
//!
//! It listens on loopback only, behind the launch's token (`solidcraft_control`). The token files
//! and the discovery file go where [`keep_tokens_in`] says: on a headset its external files
//! folder (`/sdcard/Android/data/<package>/files/control`), which `adb shell` reads and other
//! apps cannot; on a computer the app's own data folder beside the desktop's.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, SendError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use solidcraft_control::auth::{self, App, Listen};
use solidcraft_control::server::{self, Hub, Protocol, Summary};
use solidcraft_control::{ControlRequest, Effect};
use solidcraft_engine::control_pending;
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::control_switch::{self, StartError, Started, Status};
use solidcraft_vr_ui::{Facing, Hold, ScriptedPose, Space, VirtualHand, Vr};
use solidcraft_xr::input::Hand;

use crate::host::Report;
use crate::storage::Every;

/// The file in the control folder that opens the channel on a headset, as `--control` does on a
/// computer: it holds the port (empty: the default one).
pub const LISTEN_FILE: &str = "listen.port";

/// The headset's own requests, answered by the host.
pub const VR_METHODS: [&str; 3] = ["vr.state", "vr.hands", "vr.eye_picture"];

/// Requests the host takes from the channel each frame (the app runs at most 64 of them a frame,
/// as on the desktop).
const PER_FRAME: usize = 256;

/// The most frames a script of the controllers holds (about 23 minutes at 72 a second)...
pub const MAX_FRAMES: u64 = 100_000;

/// ...and the most seconds.
pub const MAX_SECONDS: f64 = 3600.0;

/// How far from the head or the room's origin a scripted pose may be (metres).
const MAX_REACH: f64 = 1000.0;

/// `vr.eye_picture`'s answer: the headset's pictures cannot be read back yet.
pub const NO_EYE_PICTURE: &str = "vr.eye_picture is not available yet: the eyes' pictures are the VR runtime's, made for drawing \
     into only, so they cannot be read back; ui.screenshot gives the app's window (its design view draws the same scenes) and \
     ui.render a picture of the model";

/// Where the token files go instead of the app's data folder, once set.
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Keep the token and discovery files in `folder`'s `control` folder rather than the app's data
/// folder's: on a headset its external files folder, which `adb shell` can read. Before the
/// channel first opens; `false` when a folder was set already.
pub fn keep_tokens_in(folder: PathBuf) -> bool {
    FOLDER.set(folder).is_ok()
}

fn data_dir() -> Option<PathBuf> {
    FOLDER.get().cloned().or_else(solidcraft_engine::recovery::data_dir)
}

/// The headset app's control channel: SolidCraft's (its environment, its default port), with its
/// token files where [`keep_tokens_in`] put them, else in the app's data folder (on a computer,
/// the headset app's own beside the desktop's, so the two never take each other's files).
pub const HEADSET: App = App {
    name: "SolidCraft",
    data_dir,
    env: solidcraft_engine::geom::env::var_os,
    utc: solidcraft_engine::crash::utc,
    default_port: solidcraft_engine::control_auth::APP.default_port,
};

/// What a launch asks of the channel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// A port named for this run (`--control`, `SOLIDCRAFT_CONTROL_PORT`): it wins over the
    /// setting, as on the desktop.
    pub port: Option<u16>,
    /// The file that names a port for the run on a headset ([`LISTEN_FILE`]).
    pub listen_file: Option<PathBuf>,
}

/// What SolidCraft's requests mean to the control server, as the desktop's say, and the
/// headset's own.
struct Headset;

impl Protocol for Headset {
    fn summary(&self, method: &str, p: &Value) -> Summary {
        let command = match method {
            "engine.execute" | "command" => p.get("command").and_then(Value::as_str).and_then(solidcraft_engine::find_command).map(|c| c.id),
            _ => None,
        };
        let steps = match method {
            "engine.batch" | "engine.script" => p.get("commands").and_then(Value::as_array).map(Vec::len),
            _ => None,
        };
        Summary { what: control_pending::describe(method, p), effect: effect(method, p), command, steps, long: method == "engine.batch" }
    }

    fn document(&self) -> &'static str {
        "design"
    }

    fn change_event(&self) -> &'static str {
        "design.changed"
    }

    fn revision_method(&self) -> &'static str {
        "document.revision"
    }

    fn docs(&self) -> &'static str {
        "docs/control-protocol.md"
    }

    fn stop_on_disconnect(&self, method: &str) -> bool {
        method == "control.joint_drive"
    }

    /// The desktop's, and the headset's own methods.
    fn capabilities(&self) -> Value {
        json!({
            "param_check": solidcraft_engine::schema::ParamCheck::ALL.map(|l| l.name()),
            "plugin_tools": true,
            "joint_drive": true,
            "joint_pose": true,
            "vr": ["vr.state", "vr.hands"],
        })
    }
}

/// What a request does if it outlasts its wait: the headset's own only read, but for scripting
/// the controllers.
pub fn effect(method: &str, params: &Value) -> Effect {
    match method {
        "vr.state" | "vr.eye_picture" => Effect::ReadsOnly,
        "vr.hands" if params.as_object().is_none_or(Map::is_empty) => Effect::ReadsOnly,
        _ => control_pending::effect(method, params),
    }
}

/// Where a channel's requests go: from its listener to the host, which answers `vr.*` itself and
/// hands the rest to the app's own channel, in the order they came.
struct Route {
    from: Receiver<ControlRequest>,
    to_app: Sender<ControlRequest>,
}

/// What the channels this run opened share with the host.
#[derive(Default)]
struct Shared {
    /// The channel opened last, until the host takes it.
    route: Option<Route>,
    /// The token files this run wrote and the token in each, and the port the discovery file
    /// names with its token: removed when the app ends, unless another launch wrote them since.
    files: Vec<(PathBuf, String)>,
    current: Option<(u16, String)>,
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The headset app's control channel, as the host runs it.
pub(crate) struct Control {
    shared: Arc<Mutex<Shared>>,
    hub: Arc<Hub>,
    route: Option<Route>,
    listen_file: Option<PathBuf>,
    /// When the listen file is looked for next, and what it held when a start from it failed
    /// (tried again only once it changes).
    look: Every,
    tried: Option<String>,
    /// The connection that scripted each hand until cleared: its script goes when it closes.
    owners: [Option<Weak<()>>; 2],
}

impl Control {
    /// The channel for `app`, opened now if the launch (`options`) or the setting asks for it.
    pub(crate) fn start(app: &mut SolveApp, options: Options) -> Control {
        let shared = Arc::new(Mutex::new(Shared::default()));
        // The frames run without pause, so a request needs no wake-up: it is taken next frame.
        let hub = Arc::new(Hub::new(Headset, || {}, solidcraft_engine::MAX_LINE));
        let mut control = Control {
            shared,
            hub,
            route: None,
            listen_file: options.listen_file,
            look: Every::new(Duration::from_secs(1)),
            tried: None,
            owners: [None, None],
        };
        let from_file = control.listen_file.as_deref().and_then(read_listen_file);
        if let Some((text, _)) = &from_file {
            control.tried = Some(text.clone());
        }
        let port = options.port.or(from_file.map(|(_, port)| port));
        control_switch::launch(app, control.starter(), port);
        if port.is_none() && control_switch::wanted(app).is_none() {
            log::info!(
                "SolidCraft headset: no control channel (Preferences › AI › \"Let AI agents connect\", {})",
                if control.listen_file.is_some() { "or `cargo xtask headset control`" } else { "or --control PORT" }
            );
        }
        control
    }

    /// What starts a channel when the launch or the setting asks: shared with this host.
    fn starter(&self) -> control_switch::Starter {
        let (shared, hub) = (Arc::clone(&self.shared), Arc::clone(&self.hub));
        Box::new(move |listen| open(listen, &shared, &hub))
    }

    /// Each frame, before the app's: a headset with no channel open opens one when the listen
    /// file appears (looked for once a second).
    pub(crate) fn tick(&mut self, app: &mut SolveApp, now: Instant) {
        let Some(file) = self.listen_file.as_deref() else { return };
        if !matches!(app.control_switch.status(), Status::Off | Status::Error(_)) || !self.look.due(now) {
            return;
        }
        let Some((text, port)) = read_listen_file(file) else { return };
        if self.tried.as_ref() == Some(&text) {
            return;
        }
        self.tried = Some(text);
        log::info!("SolidCraft headset: {} asks for the control channel on port {port}", file.display());
        control_switch::launch(app, self.starter(), Some(port));
    }

    /// Each frame, before the headset's: answer the `vr.*` requests that came with `vr` and the
    /// frames' `report`, and hand the rest to the app, which runs them in this frame's pass. A
    /// hand scripted until cleared goes back to its controller once the connection that scripted
    /// it closes.
    pub(crate) fn pump(&mut self, vr: &mut Vr, report: &Report, now: Instant) {
        if let Some(route) = lock(&self.shared).route.take() {
            self.route = Some(route);
        }
        for hand in Hand::BOTH {
            let i = hand.index();
            let closed = self.owners[i].as_ref().is_some_and(|owner| owner.strong_count() == 0);
            if closed {
                vr.clear_virtual_hand(hand);
            }
            if closed || vr.virtual_hand(hand).is_none() {
                self.owners[i] = None;
            }
        }
        let mut gone = false;
        for _ in 0..PER_FRAME {
            let Some(route) = self.route.as_ref() else { return };
            let req = match route.from.try_recv() {
                Ok(req) => req,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    gone = true;
                    break;
                }
            };
            if !VR_METHODS.contains(&req.method.as_str()) {
                if let Err(SendError(req)) = route.to_app.send(req) {
                    let _ = req.reply.send(json!({"ok": false, "error": "the control channel is closing"}));
                }
                continue;
            }
            // Its client cancelled it while it waited (`control.cancel`): it does not run.
            if !req.ticket.take() {
                let _ = req.reply.send(json!({"ok": false, "cancelled": true, "error": format!(
                    "cancelled: `{}` was cancelled (control.cancel) before it ran; nothing was applied", req.method
                )}));
                continue;
            }
            req.started.store(true, Ordering::Relaxed);
            let reply = self.answer(vr, report, &req, now);
            let _ = req.reply.send(reply);
        }
        if gone {
            self.route = None;
        }
    }

    /// The reply to one of the headset's own requests.
    fn answer(&mut self, vr: &mut Vr, report: &Report, req: &ControlRequest, now: Instant) -> Value {
        let done = |result: Result<Value, String>| match result {
            Ok(result) => json!({"ok": true, "result": result}),
            Err(error) => json!({"ok": false, "error": error}),
        };
        match req.method.as_str() {
            "vr.state" => done(no_params(&req.params, "vr.state").map(|()| {
                let mut state = vr.state(now);
                if let Some(o) = state.as_object_mut() {
                    o.insert("frames".into(), report.json(now));
                    // The hidden window's last pass: ran, painted, and why it painted.
                    o.insert("hidden".into(), report.hidden());
                }
                state
            })),
            "vr.hands" => done(parse_hands(&req.params, now).map(|asked| {
                if asked.clear {
                    vr.clear_virtual_hands();
                    self.owners = [None, None];
                }
                for hand in Hand::BOTH {
                    let i = hand.index();
                    match asked.hands[i] {
                        None => {}
                        Some(None) => {
                            vr.clear_virtual_hand(hand);
                            self.owners[i] = None;
                        }
                        Some(Some(script)) => {
                            vr.set_virtual_hand(hand, script, asked.hold);
                            self.owners[i] = if asked.hold == Hold::Cleared { req.connection.clone() } else { None };
                        }
                    }
                }
                vr.virtual_hands_json(now)
            })),
            _ => done(Err(NO_EYE_PICTURE.to_string())),
        }
    }

    /// The app is closing: this run's token files and discovery file go, unless another launch
    /// has written them since.
    pub(crate) fn close(&mut self) {
        let mut shared = lock(&self.shared);
        for (path, token) in shared.files.drain(..) {
            auth::remove_token_file(&path, &token);
        }
        if let Some((port, token)) = shared.current.take() {
            HEADSET.remove_current_port(port, &token);
        }
    }
}

/// Open a channel where `listen` says: its listener on loopback, its token file and the
/// discovery file, and its requests routed through the host.
fn open(listen: Listen, shared: &Arc<Mutex<Shared>>, hub: &Arc<Hub>) -> Result<Started, StartError> {
    // The store package has none: its manifest asks for no network either.
    if cfg!(feature = "store") {
        return Err(StartError::Failed("this build has no control channel".into()));
    }
    let token = HEADSET.env_token().or_else(server::new_token).ok_or_else(|| StartError::Failed("no random token available".into()))?;
    let listener = match listen {
        Listen::Exact(port) => TcpListener::bind(("127.0.0.1", port)),
        Listen::Default => auth::bind_with_fallback(HEADSET.default_port, auth::PORT_TRIES),
    };
    let listener = listener.map_err(|e| {
        log::warn!("SolidCraft headset: the control channel could not listen on 127.0.0.1: {e}");
        match (listen, e.kind()) {
            (Listen::Exact(port), std::io::ErrorKind::AddrInUse | std::io::ErrorKind::PermissionDenied) => StartError::PortTaken(port),
            (Listen::Default, std::io::ErrorKind::AddrInUse | std::io::ErrorKind::PermissionDenied) => StartError::PortTaken(HEADSET.default_port),
            _ => StartError::Failed(e.to_string()),
        }
    })?;
    let port = listener.local_addr().map_err(|e| StartError::Failed(e.to_string()))?.port();
    let (to_host, from) = channel();
    let (to_app, requests) = channel();
    let stop = hub.listen_stoppable(listener, token.clone(), to_host, false).map_err(|e| StartError::Failed(e.to_string()))?;
    let token_file = HEADSET.token_path(port);
    match &token_file {
        // Where it is, never the token.
        Some(path) => match HEADSET.write_token_file(path, &token, true) {
            Ok(()) => {
                log::info!("SolidCraft headset: control channel on 127.0.0.1:{port} (token in {})", path.display());
                lock(shared).files.push((path.clone(), token.clone()));
            }
            Err(e) => log::warn!(
                "SolidCraft headset: control channel on 127.0.0.1:{port}, but its token file {} could not be written ({e}); \
                 clients need SOLIDCRAFT_CONTROL_TOKEN",
                path.display()
            ),
        },
        None => log::warn!("SolidCraft headset: control channel on 127.0.0.1:{port}; no folder for its token, clients need SOLIDCRAFT_CONTROL_TOKEN"),
    }
    match HEADSET.write_current_port(port) {
        Ok(_) => lock(shared).current = Some((port, token.clone())),
        Err(e) => log::warn!("SolidCraft headset: the control discovery file was not written ({e})"),
    }
    lock(shared).route = Some(Route { from, to_app });
    let shared = Arc::clone(shared);
    let stop = Box::new(move || {
        stop.stop();
        let mut shared = lock(&shared);
        if shared.current.as_ref().is_some_and(|(held, _)| *held == port) {
            shared.current = None;
        }
        HEADSET.remove_current_port(port, &token);
        if let Some(path) = token_file {
            auth::remove_token_file(&path, &token);
            shared.files.retain(|(p, _)| *p != path);
        }
        log::info!("SolidCraft headset: control channel on 127.0.0.1:{port} closed");
    });
    Ok(Started { port, requests, stop })
}

/// What the listen file holds and the port it names (empty or not a port: the default one;
/// below 1024 raised to it, as the setting is); `None` without one.
pub fn read_listen_file(path: &Path) -> Option<(String, u16)> {
    let text = std::fs::read_to_string(path).ok()?;
    let text: String = text.trim().chars().take(64).collect();
    let port = text.parse::<u16>().ok().filter(|p| *p != 0).unwrap_or(HEADSET.default_port).max(control_switch::MIN_PORT);
    Some((text, port))
}

/// `params` must be empty.
fn no_params(params: &Value, method: &str) -> Result<(), String> {
    match params {
        Value::Null => Ok(()),
        Value::Object(o) => match o.keys().next() {
            None => Ok(()),
            Some(key) => Err(format!("{method} takes no parameters, not `{}`", clip(key))),
        },
        _ => Err(format!("{method}'s params must be an object")),
    }
}

/// A `vr.hands` request: what to do to each hand, and how long it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandsRequest {
    /// Both hands are the real controllers again first.
    pub clear: bool,
    /// For each hand, left first: `None` leaves it as it is, `Some(None)` gives it back to its
    /// controller, `Some(Some(script))` scripts it.
    pub hands: [Option<Option<VirtualHand>>; 2],
    pub hold: Hold,
}

/// A user's text in a message: at most 64 characters of it.
fn clip(text: &str) -> String {
    text.chars().take(64).collect()
}

/// The fields of `value`, which must be an object holding only `allowed` ones.
fn fields<'a>(value: &'a Value, what: &str, allowed: &[&str]) -> Result<&'a Map<String, Value>, String> {
    let o = value.as_object().ok_or_else(|| format!("{what} must be an object"))?;
    if let Some(key) = o.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Err(format!("{what}: unknown field `{}` (it takes {})", clip(key), allowed.join(", ")));
    }
    Ok(o)
}

/// `vr.hands`' parameters, checked whole before anything changes:
/// `{left?, right?, space?: "head"|"room", frames? | seconds?, clear?}`. A hand is an object (its
/// script), `null` (its controller again) or `"none"` (no controller at all). Without `frames` or
/// `seconds` a script holds until it is cleared, or until the connection that sent it closes.
pub fn parse_hands(params: &Value, now: Instant) -> Result<HandsRequest, String> {
    let params = if params.is_null() { &Value::Object(Map::new()) } else { params };
    let o = fields(params, "vr.hands", &["left", "right", "space", "frames", "seconds", "clear"])?;
    let space = match o.get("space") {
        None => Space::Head,
        Some(v) => parse_space(v, "vr.hands.space")?,
    };
    let clear = match o.get("clear") {
        None => false,
        Some(v) => v.as_bool().ok_or("vr.hands.clear must be true or false")?,
    };
    let hold = match (o.get("frames"), o.get("seconds")) {
        (Some(_), Some(_)) => return Err("vr.hands: give frames or seconds, not both".into()),
        (Some(frames), None) => match frames.as_u64() {
            Some(n @ 1..=MAX_FRAMES) => Hold::Frames(u32::try_from(n).unwrap_or(u32::MAX)),
            _ => return Err(format!("vr.hands.frames must be a whole number from 1 to {MAX_FRAMES}")),
        },
        (None, Some(seconds)) => match seconds.as_f64() {
            Some(s) if s.is_finite() && s > 0.0 && s <= MAX_SECONDS => Hold::seconds(now, s),
            _ => return Err(format!("vr.hands.seconds must be a number above 0 and at most {MAX_SECONDS}")),
        },
        (None, None) => Hold::Cleared,
    };
    let mut hands = [None, None];
    for hand in Hand::BOTH {
        let name = if hand == Hand::Left { "left" } else { "right" };
        if let Some(v) = o.get(name) {
            hands[hand.index()] = Some(parse_hand(v, hand, space)?);
        }
    }
    Ok(HandsRequest { clear, hands, hold })
}

fn parse_space(v: &Value, what: &str) -> Result<Space, String> {
    match v.as_str() {
        Some("head") => Ok(Space::Head),
        Some("room") => Ok(Space::Room),
        _ => Err(format!("{what} must be \"head\" or \"room\"")),
    }
}

/// One hand of `vr.hands`: `null`, `"none"` or its script.
fn parse_hand(v: &Value, hand: Hand, space: Space) -> Result<Option<VirtualHand>, String> {
    let name = if hand == Hand::Left { "left" } else { "right" };
    let what = format!("vr.hands.{name}");
    match v {
        Value::Null => return Ok(None),
        Value::String(s) if s == "none" => return Ok(Some(VirtualHand { absent: true, ..VirtualHand::default() })),
        _ => {}
    }
    let allowed = ["pose", "grip", "aim", "trigger", "squeeze", "stick", "buttons", "primary", "secondary", "stick_click", "menu"];
    let o = fields(v, &format!("{what} (an object, null for its controller again, or \"none\")"), &allowed)?;
    let pose = |key: &str| o.get(key).map(|p| parse_pose(p, &format!("{what}.{key}"), space)).transpose();
    let mut script = VirtualHand::default();
    match pose("pose")? {
        Some(both) => {
            if o.contains_key("grip") || o.contains_key("aim") {
                return Err(format!("{what}: pose places both the grip and the aim; give pose, or grip and aim"));
            }
            (script.grip, script.aim) = (Some(both), Some(both));
        }
        None => (script.grip, script.aim) = (pose("grip")?, pose("aim")?),
    }
    let amount = |key: &str| -> Result<Option<f32>, String> {
        match o.get(key) {
            None => Ok(None),
            Some(v) => match v.as_f64() {
                Some(x) if (0.0..=1.0).contains(&x) => Ok(Some(x as f32)),
                _ => Err(format!("{what}.{key} must be a number from 0 to 1")),
            },
        }
    };
    script.trigger = amount("trigger")?;
    script.squeeze = amount("squeeze")?;
    if let Some(v) = o.get("stick") {
        let xy = numbers::<2>(v).filter(|xy| xy.iter().all(|a| (-1.0..=1.0).contains(a)));
        script.stick = Some(xy.ok_or_else(|| format!("{what}.stick must be [x, y], each from -1 to 1"))?.map(|a| a as f32));
    }
    let flag = |key: &str| -> Result<Option<bool>, String> {
        o.get(key).map(|v| v.as_bool().ok_or_else(|| format!("{what}.{key} must be true or false"))).transpose()
    };
    let singles = [flag("primary")?, flag("secondary")?, flag("stick_click")?, flag("menu")?];
    match o.get("buttons") {
        Some(list) => {
            if singles.iter().any(Option::is_some) {
                return Err(format!("{what}: give buttons, or primary, secondary, stick_click and menu, not both"));
            }
            let [primary, secondary, stick_click, menu] = parse_buttons(list, hand, &what)?;
            (script.primary, script.secondary, script.stick_click, script.menu) = (Some(primary), Some(secondary), Some(stick_click), Some(menu));
        }
        None => [script.primary, script.secondary, script.stick_click, script.menu] = singles,
    }
    Ok(Some(script))
}

/// The buttons a `buttons` list holds down (the rest let go): primary, secondary, stick (its
/// click) and menu, or the hand's letters (A and B on the right, X and Y on the left).
fn parse_buttons(list: &Value, hand: Hand, what: &str) -> Result<[bool; 4], String> {
    let names = list.as_array().filter(|l| l.len() <= 8).ok_or_else(|| format!("{what}.buttons must be a list of at most 8 names"))?;
    let letters = if hand == Hand::Left { ["x", "y"] } else { ["a", "b"] };
    let mut down = [false; 4];
    for name in names {
        let name = name.as_str().ok_or_else(|| format!("{what}.buttons holds names"))?;
        let k = match name {
            "primary" => 0,
            "secondary" => 1,
            "stick" | "stick_click" => 2,
            "menu" => 3,
            n if n.eq_ignore_ascii_case(letters[0]) => 0,
            n if n.eq_ignore_ascii_case(letters[1]) => 1,
            other => {
                return Err(format!(
                    "{what}.buttons: no button `{}` on this hand (primary, secondary, stick, menu, {} or {})",
                    clip(other),
                    letters[0],
                    letters[1]
                ));
            }
        };
        down[k] = true;
    }
    Ok(down)
}

/// A scripted pose: `{position: [x, y, z], orientation?: [x, y, z, w] | forward?: [x, y, z] |
/// at?: [x, y, z] | "model", up?: [x, y, z], space?}`; with none of the three it points ahead
/// (−Z of its space).
fn parse_pose(v: &Value, what: &str, space: Space) -> Result<ScriptedPose, String> {
    let o = fields(v, what, &["position", "orientation", "forward", "at", "up", "space"])?;
    let space = match o.get("space") {
        None => space,
        Some(s) => parse_space(s, &format!("{what}.space"))?,
    };
    let point = |key: &str, v: &Value| -> Result<[f64; 3], String> {
        numbers::<3>(v).filter(|p| p.iter().all(|x| x.abs() <= MAX_REACH)).ok_or_else(|| format!("{what}.{key} must be [x, y, z] in metres"))
    };
    let direction = |key: &str, v: &Value| -> Result<[f64; 3], String> {
        numbers::<3>(v).filter(|d| d.iter().any(|x| *x != 0.0)).ok_or_else(|| format!("{what}.{key} must be a direction [x, y, z] that is not zero"))
    };
    let position = match o.get("position") {
        Some(p) => point("position", p)?,
        None => return Err(format!("{what} needs a position [x, y, z]")),
    };
    let faces = ["orientation", "forward", "at"].iter().filter(|k| o.contains_key(**k)).count();
    if faces > 1 {
        return Err(format!("{what}: give one of orientation, forward and at"));
    }
    let facing = if let Some(q) = o.get("orientation") {
        let q = numbers::<4>(q).filter(|q| q.iter().any(|x| *x != 0.0) && q.iter().all(|x| x.abs() <= 1e6));
        Facing::Orientation(q.ok_or_else(|| format!("{what}.orientation must be a quaternion [x, y, z, w]"))?)
    } else if let Some(f) = o.get("forward") {
        Facing::Forward(direction("forward", f)?)
    } else if let Some(at) = o.get("at") {
        if at.as_str() == Some("model") { Facing::Model } else { Facing::At(point("at", at)?) }
    } else {
        Facing::Forward([0.0, 0.0, -1.0])
    };
    let up = o.get("up").map(|u| direction("up", u)).transpose()?;
    Ok(ScriptedPose { position, facing, up, space })
}

/// `v` as `N` finite numbers.
fn numbers<const N: usize>(v: &Value) -> Option<[f64; N]> {
    let list = v.as_array().filter(|l| l.len() == N)?;
    let mut out = [0.0; N];
    for (slot, x) in out.iter_mut().zip(list) {
        *slot = x.as_f64().filter(|x| x.is_finite())?;
    }
    Some(out)
}
