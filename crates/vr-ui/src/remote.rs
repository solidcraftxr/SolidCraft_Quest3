//! The headset driven from outside it (docs/vr.md, "Driving it from a computer"): scripted
//! controllers that stand in for the real ones ([`VirtualHand`], `Vr::set_virtual_hand`), so a
//! program can grab, point, select and open the tool arc with nobody wearing the headset, and what
//! the VR interface is doing as data (`Vr::state`).
//!
//! A scripted hand replaces what the runtime reports for that controller in [`Vr::step`]'s input,
//! before anything reads it, so every interaction goes the way it goes for a real hand. What it
//! leaves out is the real controller's. Its poses are given relative to the head (so "a little
//! below the eyes, pointing ahead" is easy) or in the room, and face a way, a point, or the
//! model's middle.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use solidcraft_vr::room::Transform;
use solidcraft_xr::input::{Hand, HandInput};
use solidcraft_xr::view::{Eye, Pose};

use crate::{ArcOpen, Section, Status, Vr, arc_held, belt};

/// The head a scripted pose is placed from before the headset has ever reported one (nobody
/// wears it): standing at the room's origin, the eyes 1.6 m up, looking down −Z.
pub const UNTRACKED_HEAD: Pose = Pose { position: [0.0, 1.6, 0.0], orientation: [0.0, 0.0, 0.0, 1.0] };

/// What a scripted pose is given in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Space {
    /// The head's own frame: x right, y up, −z ahead of the eyes, metres from between them.
    #[default]
    Head,
    /// The room (metres, y up), as `vr.state` reports positions.
    Room,
}

/// Which way a scripted pose faces: where its −Z (where a controller points) goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Facing {
    /// This turn (a quaternion x, y, z, w) of its space.
    Orientation([f64; 4]),
    /// Along this direction of its space.
    Forward([f64; 3]),
    /// At this point of its space.
    At([f64; 3]),
    /// At the model's middle (ahead, while no model is placed).
    Model,
}

/// A scripted pose: where, which way, and in what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptedPose {
    pub position: [f64; 3],
    pub facing: Facing,
    /// Which way is up for [`Facing::Forward`], [`Facing::At`] and [`Facing::Model`] (the space's
    /// +Y when `None`, or another direction when the pose looks straight up or down).
    pub up: Option<[f64; 3]>,
    pub space: Space,
}

/// One hand's scripted input. What it gives replaces the controller's; what it leaves out
/// (`None`) is the controller's own. A pose given for only one of the grip and the aim is both.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VirtualHand {
    /// No controller at all: not tracked, nothing pressed (the rest is not read).
    pub absent: bool,
    pub grip: Option<ScriptedPose>,
    pub aim: Option<ScriptedPose>,
    /// 0 to 1.
    pub trigger: Option<f32>,
    /// The grip button, 0 to 1.
    pub squeeze: Option<f32>,
    /// x right, y up, each −1 to 1.
    pub stick: Option<[f32; 2]>,
    pub stick_click: Option<bool>,
    /// A (right) or X (left).
    pub primary: Option<bool>,
    /// B (right) or Y (left).
    pub secondary: Option<bool>,
    pub menu: Option<bool>,
}

/// How long a scripted hand stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// For this many more of the headset's frames that read the controllers.
    Frames(u32),
    /// Until then.
    Until(Instant),
    /// Until it is cleared.
    Cleared,
}

impl Hold {
    /// For `seconds` from `now`, at most an hour (not a number: none at all).
    pub fn seconds(now: Instant, seconds: f64) -> Hold {
        let wait = Duration::try_from_secs_f64(seconds.clamp(0.0, 3600.0)).unwrap_or(Duration::ZERO);
        Hold::Until(now + wait)
    }

    fn over(&self, now: Instant) -> bool {
        match self {
            Hold::Frames(n) => *n == 0,
            Hold::Until(at) => now >= *at,
            Hold::Cleared => false,
        }
    }
}

/// The scripted hands, and what the last frame read: the input source [`Vr::step`] takes the
/// controllers from.
#[derive(Clone, Debug, Default)]
pub(crate) struct VirtualHands {
    slots: [Option<(VirtualHand, Hold)>; 2],
    /// The head as last tracked: scripted poses relative to it are placed from it.
    head: Option<Pose>,
    /// The controllers as the last frame read them (scripted or not), and which were scripted.
    last: Option<[HandInput; 2]>,
    scripted: [bool; 2],
}

impl VirtualHands {
    /// Script hand `i` (0 left) with `hand` for `hold`, or stop scripting it (`None`).
    pub(crate) fn set(&mut self, i: usize, hand: Option<VirtualHand>, hold: Hold) {
        if let Some(slot) = self.slots.get_mut(i) {
            *slot = hand.map(|h| (h, hold)).filter(|(_, hold)| !matches!(hold, Hold::Frames(0)));
        }
    }

    /// Hand `i`'s script and how long it still holds.
    pub(crate) fn get(&self, i: usize) -> Option<(VirtualHand, Hold)> {
        self.slots.get(i).copied().flatten()
    }

    /// The controllers this frame: `real` (what the runtime reported) with the scripted hands in
    /// place of theirs, their poses placed from the head the frame's `eyes` give (or the last one,
    /// or [`UNTRACKED_HEAD`]) and aimed at the model `placed` puts in the room. A script whose
    /// time is up at `now` or whose frames are used up is dropped.
    pub(crate) fn apply(&mut self, real: [HandInput; 2], eyes: Option<&[Eye; 2]>, placed: Option<&Transform>, now: Instant) -> [HandInput; 2] {
        if let Some(head) = eyes.and_then(head_of) {
            self.head = Some(head);
        }
        let head = self.head.unwrap_or(UNTRACKED_HEAD);
        let model = placed.map(|t| t.apply(t.pivot));
        let mut out = real;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.as_ref().is_some_and(|(_, hold)| hold.over(now)) {
                *slot = None;
            }
            self.scripted[i] = false;
            let Some((hand, hold)) = slot.as_mut() else { continue };
            if let (Some(o), Some(r)) = (out.get_mut(i), real.get(i)) {
                *o = hand.over(r, &head, model);
                self.scripted[i] = true;
            }
            if let Hold::Frames(n) = hold {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    *slot = None;
                }
            }
        }
        self.last = Some(out);
        out
    }
}

impl VirtualHand {
    /// This script over the controller's `real` input, its poses placed from `head` and aimed
    /// at `model` (the model's middle in the room).
    pub fn over(&self, real: &HandInput, head: &Pose, model: Option<[f64; 3]>) -> HandInput {
        if self.absent {
            return HandInput::NONE;
        }
        let place = |p: &Option<ScriptedPose>| p.as_ref().map(|p| resolve(p, head, model));
        let (grip, aim) = match (place(&self.grip), place(&self.aim)) {
            (Some(g), Some(a)) => (g, a),
            (Some(one), None) | (None, Some(one)) => (one, one),
            (None, None) => (real.grip, real.aim),
        };
        let amount = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let axis = |v: f32| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 };
        HandInput {
            grip,
            aim,
            trigger: self.trigger.map_or(real.trigger, amount),
            squeeze: self.squeeze.map_or(real.squeeze, amount),
            stick: self.stick.map_or(real.stick, |s| s.map(axis)),
            has_stick: real.has_stick || self.stick.is_some(),
            stick_click: self.stick_click.unwrap_or(real.stick_click),
            primary: self.primary.unwrap_or(real.primary),
            secondary: self.secondary.unwrap_or(real.secondary),
            menu: self.menu.unwrap_or(real.menu),
            // The sensors are only shown: a script leaves the controller's own.
            sensors: real.sensors,
        }
    }
}

/// The head between the two eyes, turned as the left one is; `None` while they are not tracked.
fn head_of(eyes: &[Eye; 2]) -> Option<Pose> {
    let [left, right] = eyes;
    let position = [0, 1, 2].map(|k| (left.pose.position[k] + right.pose.position[k]) * 0.5);
    let head = Pose { position, orientation: left.pose.orientation };
    head.axes().map(|_| head)
}

/// Where `pose` is in the room, placed from `head` and aimed at `model`; `None` for one that is
/// not a pose (numbers that are not, a direction of no length).
pub fn resolve(pose: &ScriptedPose, head: &Pose, model: Option<[f64; 3]>) -> Option<Pose> {
    let (origin, turn) = match pose.space {
        Space::Head => (head.position, head.orientation),
        Space::Room => ([0.0; 3], Pose::IDENTITY.orientation),
    };
    let to_room = |v: [f64; 3]| rotate(turn, v);
    let position = add(origin, to_room(pose.position)?);
    let up = to_room(pose.up.unwrap_or([0.0, 1.0, 0.0]))?;
    let toward = |point: [f64; 3]| sub(point, position);
    let orientation = match pose.facing {
        Facing::Orientation(q) => quat_mul(turn, unit_quat(q)?),
        Facing::Forward(forward) => look(to_room(forward)?, up)?,
        Facing::At(point) => look(toward(add(origin, to_room(point)?)), up)?,
        Facing::Model => match model {
            Some(middle) => look(toward(middle), up)?,
            None => look(to_room([0.0, 0.0, -1.0])?, up)?,
        },
    };
    let placed = Pose { position, orientation };
    placed.axes().map(|_| placed)
}

/// The turn whose −Z is `forward` and whose +Y leans toward `up` (another direction where the
/// two are parallel); `None` for a forward of no length.
fn look(forward: [f64; 3], up: [f64; 3]) -> Option<[f64; 4]> {
    let back = unit(forward.map(|v| -v))?;
    let right = [up, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]].into_iter().find_map(|hint| unit(cross(hint, back)))?;
    let up = cross(back, right);
    Some(from_axes(right, up, back))
}

/// The quaternion (x, y, z, w) of the turn taking X, Y and Z to `right`, `up` and `back` (unit
/// and perpendicular, right-handed).
fn from_axes(right: [f64; 3], up: [f64; 3], back: [f64; 3]) -> [f64; 4] {
    let (m00, m11, m22) = (right[0], up[1], back[2]);
    let (m01, m02, m10, m12, m20, m21) = (up[0], back[0], right[1], back[1], right[2], up[2]);
    let trace = m00 + m11 + m22;
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [(m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, s / 4.0]
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        [s / 4.0, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        [(m01 + m10) / s, s / 4.0, (m12 + m21) / s, (m02 - m20) / s]
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        [(m02 + m20) / s, (m12 + m21) / s, s / 4.0, (m10 - m01) / s]
    };
    unit_quat(q).unwrap_or(Pose::IDENTITY.orientation)
}

/// `a` then `b`: the turn `b` made in `a`'s frame.
fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// `v` turned by `q`; `None` when `q` is no turn or `v` holds a number that is not.
fn rotate(q: [f64; 4], v: [f64; 3]) -> Option<[f64; 3]> {
    let [right, up, back] = Pose { position: [0.0; 3], orientation: q }.axes()?;
    let out = [0, 1, 2].map(|k| right[k] * v[0] + up[k] * v[1] + back[k] * v[2]);
    out.iter().all(|x| x.is_finite()).then_some(out)
}

fn unit_quat(q: [f64; 4]) -> Option<[f64; 4]> {
    let length = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    (length.is_finite() && length > 1e-9).then(|| q.map(|v| v / length))
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let length = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    (length.is_finite() && length > 1e-9).then(|| v.map(|x| x / length))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// A pose as `vr.state` gives it: position (metres), orientation (x, y, z, w) and where it points.
fn pose_json(pose: &Pose) -> Value {
    let forward = pose.axes().map(|[_, _, back]| back.map(|v| -v));
    json!({"position": pose.position, "orientation": pose.orientation, "forward": forward})
}

/// A hand's name in `vr.state`.
fn hand_name(i: usize) -> &'static str {
    if i == 0 { "left" } else { "right" }
}

/// The tool arc as `vr.state` gives it: the hand holding it, whether it is open, what the hand is
/// on (a command's id; `microphone`; while arranged also `+left`, `+right`, `+column` or `reset`), whether the microphone it opened on shows alone (`mic_alone`: null for an arc without one) and listens (`listening`), the kind of work standing beside the tool the hand is on (`kind`: its text key), its tab, whether its row is one arranged in the headset, the tool it
/// opens on, and its row (each tool with its columns). While it is arranged (`arranging`): the tool
/// carried, whether anything was changed, and how many tools the palette has. Whether the 3D icons
/// are on the GPU (`icons_3d`), and for each tool of its cards (row, columns, palette) whether its
/// item shows a 3D icon (`models`: id to true, or false for its flat icon); `icons` the icons when
/// they are on the GPU. `label`: the name shown at the controller while the arc is open (a tool's,
/// "+" or Reset's word), or null.
fn arc_json(open: &ArcOpen, icons: Option<&crate::arc_icons::Loaded>) -> Value {
    use solidcraft_vr::tool_arc::Entry;
    let arc = &open.arc;
    let named = |entry: Entry| match entry {
        Entry::Add { right } => Some(if right { "+right" } else { "+left" }.to_string()),
        Entry::ColumnAdd { .. } => Some("+column".to_string()),
        Entry::Reset => Some("reset".to_string()),
        Entry::Mic => Some("microphone".to_string()),
        Entry::Item(_) | Entry::Column { .. } => arc.tool_of(entry).map(str::to_string),
    };
    let row: Vec<Value> = arc.items().iter().map(|item| json!({"id": item.id, "up": item.up, "down": item.down})).collect();
    // The arranged arc's tool picker, while open: where it adds, its tabs and the shown one, the
    // tiles shown (each tool and whether it fits), what the ray is on and how far a hold has gone.
    let picker = open.picker.as_ref().map(|p| {
        use solidcraft_vr::tool_arc::AddTo;
        use solidcraft_vr::tool_picker::Spot;
        let to = match p.to() {
            AddTo::End { right } => json!({"end": if right { "right" } else { "left" }}),
            AddTo::Column { item, up } => json!({"item": arc.items().get(item).map(|i| i.id.clone()), "up": up}),
        };
        let tiles: Vec<Value> =
            p.shown().iter().filter_map(|(i, _, _)| p.tiles().get(*i)).map(|t| json!({"id": t.id, "fits": t.fits})).collect();
        let hovered = p.hovered().map(|spot| match spot {
            Spot::Tab(k) => json!({"tab": p.tabs().get(k).map(|t| t.name.clone())}),
            Spot::Tile(i) => json!({"tile": p.tiles().get(i).map(|t| t.id.clone())}),
        });
        json!({
            "open": true,
            "to": to,
            "tab": p.tabs().get(p.tab()).map(|t| t.name.clone()),
            "tabs": p.tabs().iter().map(|t| t.name.clone()).collect::<Vec<_>>(),
            "tools": p.tiles().len(),
            "tiles": tiles,
            "scroll": p.scroll(),
            "hovered": hovered,
            "hold": p.progress().map(|(_, share)| share),
            "pointer": p.pointer(),
        })
    });
    let models: serde_json::Map<String, Value> =
        open.entries.values().map(|e| (e.id.to_string(), json!(icons.is_some_and(|l| l.tool(e.id, e.icon).is_some())))).collect();
    json!({
        "hand": hand_name(open.hand),
        "open": arc.is_open(),
        "on": arc.hovered().and_then(named),
        "mic_alone": arc.has_mic().then(|| arc.mic_alone()),
        "listening": open.mic.is_some(),
        "kind": crate::kind_sign::kind_of(open).map(|(kind, _)| kind),
        "pointer": arc.pointer(),
        "leaving": arc.leaving(),
        "label": crate::arc_label(open),
        "tools": arc.items().len(),
        "tab": open.tab,
        "context": open.context.map(|c| c.name()),
        "custom": open.custom,
        "home": arc.items().get(arc.focus()).map(|item| item.id.clone()),
        "arranging": arc_held(Some(open)).is_some_and(|(_, pinned)| pinned),
        "carrying": arc.carried().and_then(|e| arc.tool_of(e)),
        "changed": arc.changed(),
        "palette": arc.palette().len(),
        "picker": picker,
        // A tool picked up from the picker, carried on the ray: the tool, where it is, the "+" it
        // would drop on (`+left`, `+right`, `+column`), and whether it is fading away (let go off
        // a "+").
        "picker_carry": open.carry.as_ref().map(|c| json!({
            "tool": c.id,
            "at": c.at,
            "target": c.target.and_then(|(_, entry)| named(entry)),
            "fading": c.fading.is_some(),
        })),
        "picker_window": open.window_shown(),
        "row": row,
        "icons_3d": icons.is_some(),
        "models": models,
    })
}

/// How long a script still holds, for `vr.hands`' and `vr.state`'s replies.
fn hold_json(hold: &Hold, now: Instant) -> Value {
    match hold {
        Hold::Frames(n) => json!({"frames_left": n}),
        Hold::Until(at) => json!({"seconds_left": at.saturating_duration_since(now).as_secs_f64()}),
        Hold::Cleared => json!({"until": "cleared"}),
    }
}

impl Vr {
    /// Script `hand`'s controller with `input` for `hold`: from the next frame the VR interface
    /// reads it in place of what the runtime reports (what `input` leaves out stays the real
    /// controller's). Replaces that hand's earlier script; the other hand's stays.
    pub fn set_virtual_hand(&mut self, hand: Hand, input: VirtualHand, hold: Hold) {
        self.virtual_hands.set(hand.index(), Some(input), hold);
    }

    /// `hand`'s controller is the real one again.
    pub fn clear_virtual_hand(&mut self, hand: Hand) {
        self.virtual_hands.set(hand.index(), None, Hold::Cleared);
    }

    /// Both controllers are the real ones again.
    pub fn clear_virtual_hands(&mut self) {
        for hand in Hand::BOTH {
            self.clear_virtual_hand(hand);
        }
    }

    /// `hand`'s script and how long it still holds; `None` while it is the real controller.
    pub fn virtual_hand(&self, hand: Hand) -> Option<(VirtualHand, Hold)> {
        self.virtual_hands.get(hand.index())
    }

    /// The scripted hands as `vr.hands` answers: each hand's script (`null`: the real
    /// controller) and how long it holds.
    pub fn virtual_hands_json(&self, now: Instant) -> Value {
        let one = |i: usize| match self.virtual_hands.get(i) {
            None => Value::Null,
            Some((hand, hold)) => {
                let given = |on: bool, name: &str| on.then(|| name.to_string());
                let parts: Vec<String> = [
                    given(hand.absent, "absent"),
                    given(hand.grip.is_some(), "grip"),
                    given(hand.aim.is_some(), "aim"),
                    given(hand.trigger.is_some(), "trigger"),
                    given(hand.squeeze.is_some(), "squeeze"),
                    given(hand.stick.is_some(), "stick"),
                    given(hand.stick_click.is_some() || hand.primary.is_some() || hand.secondary.is_some() || hand.menu.is_some(), "buttons"),
                ]
                .into_iter()
                .flatten()
                .collect();
                let mut v = hold_json(&hold, now);
                if let Some(o) = v.as_object_mut() {
                    o.insert("scripted".into(), json!(parts));
                }
                v
            }
        };
        json!({"left": one(0), "right": one(1)})
    }

    /// What the VR interface is doing, for `vr.state`: the session, where the model is, each
    /// hand (its input as the last frame read it, scripted or not, what it holds and points at),
    /// the belt and its window, the Browser menu at the left hand (`browser_menu`),
    /// the tool arc and the blur round it (`arc_blur`), the number a hand changes and the windows' number fields (`number_scrub`),
    /// the section, the real room (passthrough) and the gesture that shows or hides it, the
    /// controllers' models and the last frame's times, and the controllers' inputs (each hand's
    /// sensors, the profiles bound).
    pub fn state(&self, now: Instant) -> Value {
        let (status, reason) = match &self.status {
            Status::Off(_) => ("off", None),
            Status::Waiting => ("waiting", None),
            Status::Running => ("running", None),
            Status::Ended => ("ended", None),
            Status::Failed(reason) => ("failed", Some(reason.text())),
        };
        let model = self.transform.as_ref().map(|t| {
            json!({
                "middle": t.apply(t.pivot),
                "origin": t.translation,
                "axes": t.axes,
                "metres_per_unit": t.scale,
                "real_size": t.scale == solidcraft_vr::room::REAL_SIZE,
            })
        });
        let arc_hand = self.arc.as_ref().filter(|a| a.arc.is_open()).map(|a| a.hand);
        let belt_hand = self.belt.held.map(|h| h.hand);
        let hand = |i: usize| {
            let input = self.virtual_hands.last.and_then(|l| l.get(i).copied());
            let buttons = self.buttons.get(i);
            let down = |k: usize| buttons.and_then(|b| b.get(k)).is_some_and(|b| b.down);
            let actions: Vec<&str> = ["grab", "select", "put_back", "section", "undo", "redo", "tool_arc", "confirm", "back"]
                .into_iter()
                .enumerate()
                .filter(|(k, _)| down(*k))
                .map(|(_, n)| n)
                .collect();
            let mut holds = Vec::new();
            if down(super::GRAB) && belt_hand != Some(i) && arc_hand != Some(i) && self.transform.is_some() && input.is_some_and(|h| h.grip.is_some())
            {
                holds.push("model");
            }
            if belt_hand == Some(i) {
                holds.push("belt");
            }
            if self.section == Section::Held(i) {
                holds.push("section");
            }
            if arc_hand == Some(i) {
                holds.push("tool_arc");
            }
            let points_at = self.pointer.pointed.get(i).and_then(Option::as_ref).map(|p| json!({"part": p.part.name, "at": p.at, "reach": p.reach}));
            let said = self.pointer.said.get(i).and_then(Option::as_ref).map(|(words, _)| words.clone());
            json!({
                "tracked": input.is_some_and(|h| h.grip.is_some() || h.aim.is_some()),
                "scripted": self.virtual_hands.scripted.get(i).copied().unwrap_or(false),
                "grip": input.and_then(|h| h.grip).as_ref().map(pose_json),
                "aim": input.and_then(|h| h.aim).as_ref().map(pose_json),
                "trigger": input.map_or(0.0, |h| h.trigger),
                "squeeze": input.map_or(0.0, |h| h.squeeze),
                "stick": input.map_or([0.0; 2], |h| h.stick),
                "buttons": {
                    "primary": input.is_some_and(|h| h.primary),
                    "secondary": input.is_some_and(|h| h.secondary),
                    "stick_click": input.is_some_and(|h| h.stick_click),
                    "menu": input.is_some_and(|h| h.menu),
                },
                "actions_down": actions,
                "holds": holds,
                "points_at": points_at,
                "design_pointer": self.design_pointer.hand == i,
                "says": said,
                // Its controller as the user moved it (metres along the grip's right, up and
                // back; degrees): its model and what stands around it.
                "controller_fit": self.fits.get(i).map(|f| json!({"offset": f.offset, "tilt": f.tilt, "turn": f.turn, "roll": f.roll, "scale": f.scale})),
                // Its touch and nearness sensors and the trigger's force, curl and slide (`inputs`).
                "sensors": input.map(|h| crate::inputs::json(&h)),
            })
        };
        let open_group = self.belt.open.and_then(|g| belt::GROUPS.get(g)).map(|g| format!("{g:?}").to_lowercase());
        let section = match self.section {
            Section::Off => json!("off"),
            Section::Held(i) => json!({"held_by": hand_name(i), "moves": self.section_moves}),
        };
        let icons = self.icons.as_deref().filter(|_| self.gpu.as_ref().is_some_and(|g| g.icons.ready()));
        let tool_arc = self.arc.as_ref().map(|open| arc_json(open, icons));
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        json!({
            "status": status,
            "reason": reason,
            "session": self.session.is_some(),
            "runtime": self.runtime,
            "headset": self.headset,
            "head": self.virtual_hands.head.as_ref().map(pose_json),
            "model": model,
            "hands": {"left": hand(0), "right": hand(1)},
            "belt": {
                // Where it was last put ("top" or "bottom", the setting) and its box's middle.
                "place": self.belt.at.map(|at| at.name()),
                "middle": self.belt_seen.as_ref().map(|l| l.panel.middle),
                // File › Open: the design files it lists (while it does), and the one opening.
                "files": self.belt.files.as_ref().map(|files| files.iter().map(|f| json!({"name": f.name, "path": f.path})).collect::<Vec<_>>()),
                "opening": self.belt.opening.as_ref().map(|o| json!({"name": o.name, "path": o.path, "hand": hand_name(o.hand)})),
                "window": self.belt.window,
                "shows": if self.belt.shows == belt::Shows::Tools { "tools" } else { "browser" },
                "open_group": open_group,
                "held_by": belt_hand.map(hand_name),
                // Locked where it stands, and where its lock stood last frame (beside the handle).
                "locked": self.belt.locked,
                "lock": self.belt_seen.as_ref().map(|l| l.lock),
                "options": self.options.place().map(|p| {
                    let on = [0, 1].map(|i| self.options.on(i));
                    json!({"middle": p.middle, "right": p.right, "up": p.up, "width": p.width, "height": p.height, "on": on, "frame": self.options.frame.json()})
                }),
                // The Browser's window's controls, size and place (`window_frame`).
                "window_frame": self.browser_frame.json(),
                // Where each bubble stood last frame (room metres), so a script can aim at one.
                "groups": self.belt_seen.as_ref().map(|l| {
                    belt::GROUPS.iter().zip(&l.groups).map(|(g, at)| json!({"name": format!("{g:?}").to_lowercase(), "middle": at})).collect::<Vec<_>>()
                }),
                "items": self.belt_seen.as_ref().map(|l| l.items.clone()),
                "bubble": self.belt_seen.as_ref().map(|l| l.bubble),
            },
            // The Browser menu at the left hand (`browser_menu`): open or not, the column the
            // hand is in, the group, the item and the button it is on, the list's scroll, how far
            // the hand is toward closing it, and where the menu stands, to aim a scripted hand
            // along it.
            "browser_menu": self.browser_menu.json(),
            // The active tool's icon on the right controller: the tool, whether drawn, and where.
            "tool_in_hand": self.tool_in_hand.json(),
            // Each controller's laser pointer as the settings make it (left mirrored), left first:
            // its centre point's move from the controller's own (metres along the grip's right,
            // up, forward), its turn from the controller's own way (degrees), and where the ray
            // starts from the centre (metres); null where nothing is applied.
            // The sketch's tool ring's settings in effect (degrees and millimetres, as set).
            "ring": {
                "spread": self.ring_settings[0],
                "radius": self.ring_settings[1],
                "longitude": self.ring_settings[2],
                "latitude": self.ring_settings[3],
                "dot_gap": self.ring_settings[4],
                "unfocused": self.ring_settings[5],
                "scale": self.ring_settings[6],
                // How far it is in focus (0 to 1) while shown, else null.
                "focus": self.ring_focus,
            },
            "pointer_adjust": self.pointer_adjust.map(|a| a.map(|p| json!({
                "centre_moved": p.moved,
                "longitude": p.longitude,
                "latitude": p.latitude,
                "start": p.start,
            }))),
            "tool_arc": tool_arc,
            // What Confirm and Back would do now, and how the last OK asked for went (`confirm`).
            "confirm_back": self.confirm.json(),
            // The model blurred round the tool arc: the setting, how strongly it shows, and each
            // eye's band last frame.
            "arc_blur": crate::arc_blur::json(self.arc_blur, self.arc_fade, self.arc_near, self.arc_cards, self.gpu.as_ref().map(|g| &g.blur)),
            // A narrower field of view simulated (Options › XR › VR › Display): on or off, the
            // angles (degrees; up and down null: no limit) and each eye's window last frame (x, y,
            // width, height in its picture's pixels).
            "narrow_fov": match &self.narrow_fov {
                Some(((across, high), windows)) => json!({"on": true, "across": across, "high": high, "windows": windows}),
                None => json!({"on": false}),
            },
            "grab_sphere": self.grab_sphere.state(),
            // The reference view: whether it shows, and the model's outline on each picture.
            "reference": json!({"shown": self.belt.options && self.options.reference_shown(), "outline": self.pictures.state()}),
            // Selecting with nothing open (`select`): the filter, what the design's pointer is
            // over, what the last Select did and what the design's selection holds.
            "selecting": self.selecting.json(),
            // The number a hand changes by moving (`number_scrub`), null while none is held, and
            // the number fields each window offers, with where they are to aim at.
            "number_scrub": self.scrub.json(),
            // The running tool's handles on the model (`handles`): each one shown with where it is
            // in the room and which way it is pulled, to aim a scripted hand at, the hands on it,
            // the pull going on (its value, level and snap) and the readout at the controller.
            "handles": self.handles.json(),
            // Drawing a sketch with the right trigger (`sketch_draw`): the current drawing tool,
            // the press and whether it is a drag, the shape under way, the left hand's level,
            // snap and fine control, and the readout.
            "sketch_draw": self.sketch_draw.json(),
            // The relation list at the right laser, while it shows (`relation_popup`): its
            // relations, the one in its frame, how far its row is slid.
            "relation_popup": self.relation_popup.as_ref().map(crate::relation_popup::Popup::json),
            // The relations lying on the sketch while the right A is held (`relation_row`):
            // its relations, the one the laser is on.
            "relation_row": self.relation_row.as_ref().map(crate::relation_row::Row::json),
            // The right trigger's press on the model outside a sketch: `pressed`, `full` (pulled all
            // the way, the microphone open), `listens` for a tool's name, `waits` for the last words
            // once it is let go (`trigger_call`).
            "trigger_call": self.trigger_call.name(),
            // The card of a tool called by its name while it stands (`tool_card`).
            "tool_card": self.tool_card.as_ref().map(crate::tool_card::Card::json),
            // The line over the work of what is said aloud (`VoiceLine`).
            "voice_line": self.voice_line.as_ref().map(|line| json!({ "text": line.text, "at": line.at })),
            // The list of the finished sketches under the right laser, while it shows
            // (`sketch_pick`): their names, the top one first, and the row the hand is on.
            "sketch_pick": self.sketch_pick.as_ref().map(crate::sketch_pick::SketchPick::json),
            // Editing and dimensioning a sketch with the grab sphere and the right grip
            // (`sketch_edit`): the Dimension tool armed, what the sphere is on, the press (a drag,
            // a value's change), the picks, the dimension being placed, the dimensions standing in
            // the room and the readout.
            "sketch_edit": self.sketch_edit.json(),
            // The snapping's step: its centre (powers of ten from the normal step, the modifier
            // stick's left and right) and the level that stick holds now.
            "snap": json!({"centre": self.snap_centre, "level": self.snap_level.name()}),
            "number_fields": {
                "window": crate::number_scrub::fields_json(self.panel.as_ref().filter(|_| self.belt.window), |uv| {
                    self.browser_frame.stands.as_ref().and_then(|s| crate::number_scrub::surface_point(s, uv))
                }),
                "options": crate::number_scrub::fields_json(self.options.panel(), |uv| self.options.place().map(|p| p.point(uv, 0.0))),
            },
            "section": section,
            "passthrough": crate::pull_off::passthrough_json(&self.pull_off, self.session.as_ref()),
            "pull_off": crate::pull_off::json(&self.pull_off),
            "controller_models": self.models.len(),
            "virtual_hands": self.virtual_hands_json(now),
            "frame_ms": {
                "waited": ms(self.times.waited),
                "drew": ms(self.times.drew),
                "picture_wait": ms(self.times.picture_wait),
                "ended": ms(self.times.ended),
            },
            // Whether the runtime asked the last frame to be drawn: `false` while the session runs
            // but the runtime shows something of its own (the boundary, finding the room), when no
            // eye is drawn and `frame_ms.drew` stays near nothing.
            "drawing": self.drawing,
            // The GPU's time for the frames (`gpu_time`): the last one read back and the spread
            // of the last few seconds; null on a device without timestamp queries.
            "gpu_ms": self.gpu.as_ref().and_then(|gpu| gpu.timer.as_ref()).map(crate::gpu_time::GpuTimer::json),
            // The live switches of the drawing as the last frame read them (`switches`).
            "switches": self.switches.json(),
            "display": self.display.json(self.session.as_ref()),
            // Each hand's interaction profile and the controllers' sensor extensions (`inputs`).
            "controller_inputs": self.session.as_ref().map(|s| crate::inputs::session_json(s.interaction_profiles(), s.input_extensions())),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_xr::view::Fov;

    const FOV: Fov = Fov { left: -0.8, right: 0.8, up: 0.8, down: -0.8 };

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6)
    }

    /// Where a pose points (its −Z) in the room.
    fn forward(pose: &Pose) -> [f64; 3] {
        pose.axes().map(|[_, _, back]| back.map(|v| -v)).unwrap_or([f64::NAN; 3])
    }

    fn ahead(position: [f64; 3], space: Space) -> ScriptedPose {
        ScriptedPose { position, facing: Facing::Forward([0.0, 0.0, -1.0]), up: None, space }
    }

    /// The two eyes of a head at `position`, turned by `orientation`.
    fn eyes(position: [f64; 3], orientation: [f64; 4]) -> [Eye; 2] {
        let eye = |dx: f64| Eye { pose: Pose { position: [position[0] + dx, position[1], position[2]], orientation }, fov: FOV };
        [eye(-0.03), eye(0.03)]
    }

    /// A quarter turn to the left about the vertical.
    fn quarter_left() -> [f64; 4] {
        let h = std::f64::consts::FRAC_PI_4;
        [0.0, h.sin(), 0.0, h.cos()]
    }

    #[test]
    fn a_pose_relative_to_the_head_follows_the_head() {
        let head = Pose { position: [1.0, 1.5, 2.0], orientation: Pose::IDENTITY.orientation };
        let placed = resolve(&ahead([0.1, -0.2, -0.3], Space::Head), &head, None).unwrap();
        assert!(close(placed.position, [1.1, 1.3, 1.7]), "{:?}", placed.position);
        assert!(close(forward(&placed), [0.0, 0.0, -1.0]));
        // Turned a quarter to the left, "ahead" is −X of the room, and "right" is −Z.
        let turned = Pose { position: [0.0, 1.6, 0.0], orientation: quarter_left() };
        let placed = resolve(&ahead([0.1, 0.0, -0.5], Space::Head), &turned, None).unwrap();
        assert!(close(placed.position, [-0.5, 1.6, -0.1]), "{:?}", placed.position);
        assert!(close(forward(&placed), [-1.0, 0.0, 0.0]), "{:?}", forward(&placed));
        // In the room, the head does not matter.
        let room = resolve(&ahead([0.1, 1.0, -0.5], Space::Room), &turned, None).unwrap();
        assert!(close(room.position, [0.1, 1.0, -0.5]) && close(forward(&room), [0.0, 0.0, -1.0]));
    }

    #[test]
    fn a_pose_can_face_a_point_the_model_or_a_turn() {
        let head = UNTRACKED_HEAD;
        let at = |facing| ScriptedPose { position: [0.0, 1.0, 0.0], facing, up: None, space: Space::Room };
        let to_point = resolve(&at(Facing::At([0.0, 1.0, -2.0])), &head, None).unwrap();
        assert!(close(forward(&to_point), [0.0, 0.0, -1.0]));
        let model = resolve(&at(Facing::Model), &head, Some([3.0, 1.0, 0.0])).unwrap();
        assert!(close(forward(&model), [1.0, 0.0, 0.0]), "points at the model's middle: {:?}", forward(&model));
        let no_model = resolve(&at(Facing::Model), &head, None).unwrap();
        assert!(close(forward(&no_model), [0.0, 0.0, -1.0]), "no model: ahead");
        let down = resolve(&at(Facing::Forward([0.0, -1.0, 0.0])), &head, None).unwrap();
        assert!(close(forward(&down), [0.0, -1.0, 0.0]), "straight down still has a turn");
        let turn = resolve(&at(Facing::Orientation(quarter_left())), &head, None).unwrap();
        assert!(close(forward(&turn), [-1.0, 0.0, 0.0]));
        // Not a pose: nothing tracked rather than a wrong one.
        assert_eq!(resolve(&at(Facing::Forward([0.0; 3])), &head, None), None);
        assert_eq!(resolve(&at(Facing::At([0.0, 1.0, 0.0])), &head, None), None, "a point where it already is");
        assert_eq!(resolve(&at(Facing::Orientation([0.0; 4])), &head, None), None);
        assert_eq!(resolve(&ScriptedPose { position: [f64::NAN, 0.0, 0.0], ..at(Facing::Model) }, &head, None), None);
    }

    #[test]
    fn a_scripted_hand_replaces_what_it_gives_and_keeps_the_rest() {
        let real = HandInput {
            trigger: 0.4,
            squeeze: 0.9,
            primary: true,
            ..HandInput::new(Some(Pose::IDENTITY), Some(Pose::IDENTITY), 0.4, 0.9, [0.5, 0.0])
        };
        let script = VirtualHand { trigger: Some(1.0), stick: Some([0.0, -2.0]), secondary: Some(true), ..VirtualHand::default() };
        let out = script.over(&real, &UNTRACKED_HEAD, None);
        assert_eq!((out.trigger, out.squeeze, out.stick), (1.0, 0.9, [0.0, -1.0]), "the stick kept to its range");
        assert!(out.primary && out.secondary && out.has_stick);
        assert_eq!((out.grip, out.aim), (real.grip, real.aim), "no pose given: the controller's");
        // A pose for the aim alone is the grip's too.
        let aimed =
            VirtualHand { aim: Some(ahead([0.0, -0.2, -0.3], Space::Head)), ..VirtualHand::default() }.over(&HandInput::NONE, &UNTRACKED_HEAD, None);
        assert!(aimed.aim.is_some() && aimed.grip == aimed.aim);
        assert!(close(aimed.aim.map_or([f64::NAN; 3], |p| p.position), [0.0, 1.4, -0.3]));
        // Absent: no controller at all, whatever the real one does.
        assert_eq!(VirtualHand { absent: true, trigger: Some(1.0), ..VirtualHand::default() }.over(&real, &UNTRACKED_HEAD, None), HandInput::NONE);
        // Numbers that are not count as not pressed.
        let junk = VirtualHand { trigger: Some(f32::NAN), squeeze: Some(f32::INFINITY), ..VirtualHand::default() }.over(&real, &UNTRACKED_HEAD, None);
        assert_eq!((junk.trigger, junk.squeeze), (0.0, 0.0));
        // The controller's sensors (only shown) are carried through a script as they are.
        let sensors = solidcraft_xr::input::Sensors::new(u32::MAX, solidcraft_xr::input::Control::TriggerTouch.bit(), [0.1, 0.2, 0.3]);
        let touched = HandInput { sensors, ..real };
        assert_eq!(script.over(&touched, &UNTRACKED_HEAD, None).sensors, sensors);
        let mut hands = VirtualHands::default();
        assert_eq!(hands.apply([touched, HandInput::NONE], None, None, Instant::now())[0].sensors, sensors, "unscripted: as read");
    }

    #[test]
    fn a_script_holds_for_its_frames_or_its_time_or_until_cleared() {
        let start = Instant::now();
        let mut hands = VirtualHands::default();
        let press = VirtualHand { trigger: Some(1.0), ..VirtualHand::default() };
        hands.set(Hand::Right.index(), Some(press), Hold::Frames(2));
        hands.set(Hand::Left.index(), Some(press), Hold::seconds(start, 1.0));
        let real = [HandInput::NONE; 2];
        let read = |hands: &mut VirtualHands, at: Instant| hands.apply(real, None, None, at).map(|h| h.trigger);
        assert_eq!(read(&mut hands, start), [1.0, 1.0]);
        assert_eq!(read(&mut hands, start), [1.0, 1.0]);
        assert_eq!(read(&mut hands, start), [1.0, 0.0], "the right's two frames are used up");
        assert_eq!(hands.get(1), None);
        assert_eq!(read(&mut hands, start + Duration::from_millis(999)), [1.0, 0.0]);
        assert_eq!(read(&mut hands, start + Duration::from_secs(1)), [0.0, 0.0], "the left's second is up");
        // Until cleared: every frame, until it is.
        hands.set(0, Some(press), Hold::Cleared);
        for k in 0..100 {
            assert_eq!(read(&mut hands, start + Duration::from_secs(k)), [1.0, 0.0]);
        }
        assert!(hands.scripted[0] && !hands.scripted[1]);
        hands.set(0, None, Hold::Cleared);
        assert_eq!(read(&mut hands, start), [0.0, 0.0]);
        // No frames at all is no script; a hand past the two is nothing.
        hands.set(0, Some(press), Hold::Frames(0));
        hands.set(7, Some(press), Hold::Cleared);
        assert_eq!(read(&mut hands, start), [0.0, 0.0]);
        // A length of time that is not one holds for none.
        hands.set(0, Some(press), Hold::seconds(start, f64::NAN));
        assert_eq!(read(&mut hands, start), [0.0, 0.0]);
    }

    #[test]
    fn scripted_poses_follow_the_tracked_head_and_keep_the_last_one() {
        let mut hands = VirtualHands::default();
        let point = VirtualHand { aim: Some(ahead([0.0, 0.0, -0.5], Space::Head)), ..VirtualHand::default() };
        hands.set(1, Some(point), Hold::Cleared);
        let real = [HandInput::NONE; 2];
        let now = Instant::now();
        // Nobody wears it: from the untracked head.
        let aim = |out: [HandInput; 2]| out[1].aim.map_or([f64::NAN; 3], |p| p.position);
        assert!(close(aim(hands.apply(real, None, None, now)), [0.0, 1.6, -0.5]));
        // Tracked, turned a quarter left: ahead of it.
        let tracked = eyes([2.0, 1.2, 0.0], quarter_left());
        assert!(close(aim(hands.apply(real, Some(&tracked), None, now)), [1.5, 1.2, 0.0]));
        // Lost again: the last head it had.
        assert!(close(aim(hands.apply(real, None, None, now)), [1.5, 1.2, 0.0]));
        // Eyes that are not tracked (a runtime's zeros) are not a head.
        let lost = eyes([0.0; 3], [0.0; 4]);
        assert!(close(aim(hands.apply(real, Some(&lost), None, now)), [1.5, 1.2, 0.0]));
        // Pointing at the model's middle, wherever it was put.
        let at_model =
            VirtualHand { aim: Some(ScriptedPose { facing: Facing::Model, ..ahead([0.0, 0.0, 0.0], Space::Room) }), ..VirtualHand::default() };
        hands.set(1, Some(at_model), Hold::Cleared);
        let placed = Transform { translation: [0.0, 0.0, -2.0], ..Transform::MILLIMETRES };
        let out = hands.apply(real, None, Some(&placed), now);
        assert!(close(out[1].aim.map_or([f64::NAN; 3], |p| forward(&p)), [0.0, 0.0, -1.0]));
    }
}
