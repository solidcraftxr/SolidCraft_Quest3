//! The relations on the sketch (docs/vr-fork-changes.md, "The relation row"): with a selection
//! of the open sketch that fits a relation, the right A held lays the relations it fits flat on
//! the sketch, their icons in a row through where the right laser meets its plane. A ground
//! with soft edges, darkest in its middle, lies just above the laser's point ([`ROW_LIFT`]: the
//! pointer hides none of it) and goes with it along the row; the relation in its middle is the
//! one lit, bigger, its name just over it. As the laser moves along the row the icons pass over
//! it the other way, so each relation comes to it after a short way (as the tool arc's cards
//! do). A let go applies the one lit; with the laser well past either end of the row, or well
//! off it, none is lit and A let go applies nothing.
//!
//! The row opens on its middle. With speech on, the microphone stands there ([`ROW_MIC`]): the
//! microphone is open while it is the one lit, and a relation's name said applies it
//! (`spoken_sizes`, `solidcraft_vr::spoken::relations`); the laser moved off it closes the
//! microphone and drops what was being said, and A let go on it applies nothing by pointing.
//! Either side of it, or in the middle itself with no microphone, the relations stand from the
//! one most often wanted of those that fit outwards ([`COMMON`]), right and left in turn.
//!
//! With no microphone in the row and speech on, the microphone is open for as long as the row
//! is; where something was said, the words decide and A let go applies nothing of its own.
//!
//! The row is the selection's own: it goes away when the sketch closes or the selection fits
//! nothing, and after a relation said aloud it shows what is left, where it lies, for the next.
//!
//! Flat pictures only (the boards the frame draws, `sign`): nothing of it stands in the model.
//!
//! Here: the row between frames and its boards. The frame (`Vr::step`) opens it with the hold,
//! gives it the sketch's plane and the hand, and applies what it chose.

use serde_json::{Value, json};
use solidcraft_engine::Sel;
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_sketch_draw as bridge;
use solidcraft_xr::view::Pose;

use crate::{Board, sign};

/// How tall a relation's icon is for each metre the row lies from the head (metres): about as
/// big to the eye wherever the laser meets the sketch.
pub(crate) const ROW_ICON: f64 = 0.05;

/// How many times as fast as the laser moves along the row the relations come under it: at 1
/// the row lies still and the laser goes along it; at 2 it slides the other way as far as the
/// laser moves (the tool arc's way).
pub(crate) const ROW_GAIN: f64 = 2.0;

/// How wide the ground is (places of the row): the relations further from the laser fade out.
pub(crate) const ROW_GROUND: f64 = 5.0;

/// How opaque the ground is in its middle (0 to 1).
pub(crate) const ROW_GROUND_ALPHA: f64 = 0.95;

/// How far above the laser's point the row lies (icon heights): 0, through it, where the
/// pointer's end covers the lit icon.
pub(crate) const ROW_LIFT: f64 = 1.1;

/// How the row looks ([`ROW_LOOKS`]): 0, a white ground with dark icons; 1, a dark ground with
/// white icons; 2, a white ground with the icons in the tab's colours, as the ribbon draws them;
/// 3, the model blurred behind it (`arc_blur`, as behind the tool arc) and darkened a little
/// ([`ROW_TINT`]), the icons in the tab's colour ([`ROW_ICON_TINT`]): gentle on the eyes.
pub(crate) const ROW_LOOK: f64 = 3.0;
pub(crate) const ROW_LOOKS: &[&str] = &["vr.context_row_look_light", "vr.context_row_look_dark", "vr.context_row_look_ribbon", "vr.context_row_look_blur"];

/// How dark the ground over the blurred model is in its middle (0 to 1), for the blurred look.
pub(crate) const ROW_TINT: f64 = 0.55;

/// How much of the ground's darkness in its middle is left near its two ends (0 to 1): it grows
/// fainter from the middle outwards, so the relation lit stands on the darkest of it; 1, as dark
/// all along.
pub(crate) const ROW_ENDS: f64 = 0.3;

/// The blurred look's icons: how far from the tab's colour toward white they are (percent): 0,
/// the tab's own green. The ones not lit are a little fainter ([`UNLIT_ICON`]).
pub(crate) const ROW_ICON_TINT: f64 = 0.0;
const UNLIT_ICON: f64 = 0.75;

/// How far above the row's line the lit relation's name stands (icon heights; under it below 0).
pub(crate) const ROW_NAME: f64 = 0.95;

/// Whether the microphone stands in the row's middle where speech is on (over 0.5): it listens
/// only while it is the one lit. Off, the microphone is open for as long as the row is.
pub(crate) const ROW_MIC: f64 = 1.0;

/// The microphone among the row's relations (no command's id), and how many steps its level is
/// shown in (each a picture painted again).
const MICROPHONE: &str = "vr.row.microphone";
const MIC_LEVELS: u8 = 8;

/// The cards the blur is asked round are this tall (the ground's heights): the model is blurred
/// whole within about the ground and fades to sharp a little past it (`arc_blur::INNER`).
const BLUR_CARD: f64 = 0.4;

/// Where the blur's cards are among the tool arc's places (`arc_blur::joins` joins neighbours).
const BLUR_PLACES: usize = 4000;

/// How the row looks now ([`ROW_LOOK`]).
fn look() -> i64 {
    let look = solidcraft_vr::tune!(ROW_LOOK);
    if look.is_finite() { (look.round() as i64).clamp(0, 3) } else { 3 }
}

/// How far toward white the blurred look's icons are (percent, [`ROW_ICON_TINT`]).
fn tint() -> u8 {
    let tint = solidcraft_vr::tune!(ROW_ICON_TINT);
    if tint.is_finite() { tint.round().clamp(0.0, 100.0) as u8 } else { 0 }
}

/// The ink the row's icons are in.
#[derive(Clone, Copy)]
enum Inks {
    /// One ink for the lit icon, one for the others.
    Flat(egui::Color32, egui::Color32),
    /// The tab's colour, so far toward white (percent); the ones not lit a little fainter.
    Tab(u8),
    /// As the ribbon draws them.
    Ribbon,
}

/// The relations from the one most often wanted to the least (the owner's order to change): of
/// those the selection fits, the first stands in the row's middle, the next right of it, the
/// next left, and so on outwards; round the microphone where that has the middle, the first
/// right of it.
const COMMON: [&str; 12] = [
    "sketch.constraint.horizontal_vertical",
    "sketch.constraint.parallel",
    "sketch.constraint.perpendicular",
    "sketch.constraint.equal",
    "sketch.constraint.coincident",
    "sketch.constraint.tangent",
    "sketch.constraint.concentric",
    "sketch.constraint.midpoint",
    "sketch.constraint.collinear",
    "sketch.constraint.symmetry",
    "sketch.constraint.fix",
    // Normal/Construction, no relation: outermost.
    bridge::CONSTRUCTION,
];

/// `list` as the row stands it: the most often wanted in the middle, the others outwards right
/// and left in turn ([`COMMON`]); with the microphone (`mic`) that in the middle
/// ([`MICROPHONE`]) and the relations round it; and where the middle one is.
fn centred(mut list: Vec<&'static str>, mic: bool) -> (Vec<&'static str>, usize) {
    list.sort_by_key(|cmd| COMMON.iter().position(|c| c == cmd).unwrap_or(COMMON.len()));
    let mut row = std::collections::VecDeque::with_capacity(list.len() + 1);
    if mic {
        row.push_back(MICROPHONE);
    }
    for (k, cmd) in list.into_iter().enumerate() {
        if (k % 2 == 1) != mic { row.push_back(cmd) } else { row.push_front(cmd) }
    }
    let middle = if mic { row.iter().position(|cmd| *cmd == MICROPHONE).unwrap_or(0) } else { row.len().saturating_sub(1) / 2 };
    (row.into(), middle)
}

/// How far apart the row's icons are (icon heights).
const GAP: f64 = 1.35;

/// How much bigger the lit icon is.
const MIDDLE: f64 = 0.3;

/// How far past the half way to the next relation the laser goes before that one is lit
/// (places): the light does not flicker between two.
const HYSTERESIS: f64 = 0.6;

/// How far past the row's ends (places) and how far off its line (icon heights) the laser still
/// lights the nearest relation; further, none is lit.
const PAST: f64 = 1.5;
const OFF: f64 = 2.2;

/// How much of the laser's way toward the next relation the row is slid by before that one is
/// lit (0 to 1), and how fast the row slides to where it belongs and the ground comes under the
/// laser (a share of what is left, each second).
const FOLLOW: f64 = 0.35;
const RATE: f64 = 14.0;
const GROUND_RATE: f64 = 30.0;

/// How tall the ground is (lit icons), and how much of its shorter side fades out at each edge
/// (percent).
const GROUND_TALL: f64 = 1.7;
const FEATHER: u8 = 34;

/// How opaque the ground is while no relation is lit (a share of [`ROW_GROUND_ALPHA`]).
const UNLIT: f64 = 0.4;

/// How fast the row grows as it opens (a share of what is left, each second).
const GROW_RATE: f64 = 22.0;

/// The most icons the row shows: the relations, Normal/Construction (`vr_sketch_draw::OFFERED`)
/// and the microphone.
pub(crate) const ICONS: usize = bridge::OFFERED + 1;

/// How many boards the row has: its ground, its icons and the name.
pub(crate) const SLOTS: usize = ICONS + 2;

/// The open sketch's plane in the room: its origin (metres), where its X and Y point (unit),
/// and how many metres one of its units is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub origin: [f64; 3],
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub scale: f64,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(v, v).sqrt();
    (length.is_finite() && length > 1e-6).then(|| v.map(|c| c / length))
}

fn unit2(v: [f64; 2]) -> Option<[f64; 2]> {
    let length = v[0].hypot(v[1]);
    (length.is_finite() && length > 1e-6).then(|| v.map(|c| c / length))
}

impl Frame {
    /// Where the ray of `aim` meets the plane, ahead of it, in the sketch's own x and y (its
    /// units).
    fn meet(&self, aim: &Pose) -> Option<[f64; 2]> {
        let [_, _, back] = aim.axes()?;
        let normal = unit(cross(self.x, self.y))?;
        let slope = -dot(back, normal);
        if !(self.scale.is_finite() && self.scale > 1e-9) || slope.abs() < 1e-6 {
            return None;
        }
        let far = dot([0, 1, 2].map(|k| self.origin[k] - aim.position[k]), normal) / slope;
        if !(far.is_finite() && far > 0.0 && far < 50.0) {
            return None;
        }
        let hit = [0, 1, 2].map(|k| aim.position[k] - back[k] * far - self.origin[k]);
        Some([dot(hit, self.x) / self.scale, dot(hit, self.y) / self.scale])
    }

    /// Where the ray of `aim` meets the plane, ahead of it (the room).
    pub(crate) fn hit(&self, aim: &Pose) -> Option<[f64; 3]> {
        self.meet(aim).map(|p| self.point(p))
    }

    /// The plane's normal (unit), on the side of it `head` is on, seen from `at` on it.
    pub(crate) fn toward(&self, at: [f64; 3], head: [f64; 3]) -> Option<[f64; 3]> {
        let normal = unit(cross(self.x, self.y))?;
        Some(if dot([0, 1, 2].map(|k| head[k] - at[k]), normal) < 0.0 { normal.map(|c| -c) } else { normal })
    }

    /// The sketch's point `p` (its units) in the room.
    fn point(&self, p: [f64; 2]) -> [f64; 3] {
        [0, 1, 2].map(|k| self.origin[k] + (self.x[k] * p[0] + self.y[k] * p[1]) * self.scale)
    }

    /// The sketch's direction `d` in the room.
    fn way(&self, d: [f64; 2]) -> [f64; 3] {
        [0, 1, 2].map(|k| self.x[k] * d[0] + self.y[k] * d[1])
    }
}

/// Where the row lies on the sketch.
#[derive(Clone, Copy, Debug)]
struct Place {
    /// Where the laser met the sketch as the row opened (the sketch's units), and the row's
    /// right and its up as read from the head (the sketch's directions, unit).
    centre: [f64; 2],
    right: [f64; 2],
    up: [f64; 2],
    /// An icon's height (metres).
    icon: f64,
}

/// The open row.
pub(crate) struct Row {
    /// The relations, and their names; among them the microphone where the row has one (`mic`,
    /// [`MICROPHONE`]).
    list: Vec<&'static str>,
    names: Vec<String>,
    mic: bool,
    /// The open microphone's level (of [`MIC_LEVELS`]; none while it is closed) and the words
    /// being said ([`Row::hear`]).
    level: Option<u8>,
    words: String,
    /// The design and the selection the relations were found for.
    held: (u64, u64, Vec<Sel>),
    /// The relation that was under the laser where the row opened ([`Place::centre`]), or where
    /// its relations were last found again (`anchor`, metres along the row from there).
    first: f64,
    anchor: f64,
    /// The relation lit.
    on: Option<usize>,
    /// Where the laser is along the row (places from the first relation), and where the row is
    /// shown slid to.
    pos: f64,
    shown: f64,
    /// Where the laser is along the row and where the ground is shown (metres from
    /// [`Place::centre`]).
    along: f64,
    ground: f64,
    /// How far it has grown (0 to 1).
    grown: f64,
    place: Option<Place>,
}

impl Row {
    /// The row of the relations `list` (the ones the selection fits), its middle at the laser;
    /// with the microphone in its middle where speech can be heard (`speech`) and [`ROW_MIC`]
    /// is on.
    pub(crate) fn open(app: &SolveApp, list: Vec<&'static str>, speech: bool) -> Row {
        let mut row = Row {
            list: Vec::new(),
            names: Vec::new(),
            mic: speech && solidcraft_vr::tune!(ROW_MIC) > 0.5,
            level: None,
            words: String::new(),
            held: (0, 0, Vec::new()),
            first: 0.0,
            anchor: 0.0,
            on: None,
            pos: 0.0,
            shown: 0.0,
            along: 0.0,
            ground: 0.0,
            grown: 0.0,
            place: None,
        };
        row.refresh(app, list);
        row
    }

    /// The relations the selection fits are `list` now (one was applied, or the selection is
    /// another): the row shows them where it lies, its middle at the laser where that is.
    pub(crate) fn refresh(&mut self, app: &SolveApp, mut list: Vec<&'static str>) {
        list.truncate(bridge::OFFERED);
        let (list, at) = centred(list, self.mic);
        self.names = list.iter().map(|cmd| bridge::name(app, cmd)).collect();
        self.on = (!list.is_empty()).then_some(at);
        self.list = list;
        (self.first, self.anchor) = (at as f64, self.along);
        (self.pos, self.shown) = (at as f64, at as f64);
        let s = &app.session;
        self.held = (s.uid, s.revision, s.selection.clone());
    }

    /// Whether the design and the selection are still the ones its relations were found for.
    pub(crate) fn holds(&self, app: &SolveApp) -> bool {
        let s = &app.session;
        (s.uid, s.revision) == (self.held.0, self.held.1) && s.selection == self.held.2
    }

    /// The relation lit (none on the microphone). None too while the row lies nowhere yet (the
    /// laser never met the sketch): a relation that was never shown is not picked by letting go.
    pub(crate) fn choice(&self) -> Option<&'static str> {
        self.on.filter(|_| self.place.is_some()).and_then(|on| self.list.get(on).copied()).filter(|cmd| *cmd != MICROPHONE)
    }

    /// Whether the microphone is the one lit.
    pub(crate) fn on_mic(&self) -> bool {
        self.on.is_some_and(|on| self.list.get(on) == Some(&MICROPHONE))
    }

    /// Whether the microphone is to be open now: while the row's microphone is the one lit; with
    /// no microphone in the row, for as long as the row is.
    pub(crate) fn listens(&self) -> bool {
        !self.mic || self.on_mic()
    }

    /// The open microphone's `level` (0 to 1; none while it is closed) and the `words` being
    /// said: the row's microphone shows them.
    pub(crate) fn hear(&mut self, level: Option<f64>, words: Option<String>) {
        self.level = level.map(|level| if level.is_finite() { (level.clamp(0.0, 1.0) * f64::from(MIC_LEVELS)).round() as u8 } else { 0 });
        self.words = words.unwrap_or_default();
    }

    /// One frame, `dt` seconds on: the sketch's plane in the room (`frame`), the right hand's
    /// `aim` and the `head`; the row lies through where the laser met the plane when it was
    /// first given all three. Whether another relation was lit (a tick is felt).
    pub(crate) fn step(&mut self, frame: Option<Frame>, aim: Option<&Pose>, head: Option<[f64; 3]>, dt: f64) -> bool {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 };
        self.grown += (1.0 - self.grown) * (1.0 - (-GROW_RATE * dt).exp());
        let Some((frame, aim)) = frame.zip(aim) else { return false };
        if self.place.is_none() {
            self.place = head.and_then(|head| place(&frame, aim, head));
        }
        let (Some(place), Some(hit)) = (self.place, frame.meet(aim)) else { return false };
        if self.list.is_empty() || !(place.icon > 1e-6) {
            return false;
        }
        let last = (self.list.len() - 1) as f64;
        // The laser's way from where the row opened: along it and off its line (metres).
        let from = [(hit[0] - place.centre[0]) * frame.scale, (hit[1] - place.centre[1]) * frame.scale];
        self.along = from[0] * place.right[0] + from[1] * place.right[1];
        let off = from[0] * place.up[0] + from[1] * place.up[1];
        let gain = solidcraft_vr::tune!(ROW_GAIN).clamp(0.5, 6.0);
        let pos = self.first + (self.along - self.anchor) * gain / (GAP * place.icon);
        if !pos.is_finite() {
            return false;
        }
        self.pos = pos.clamp(-PAST - 1.0, last + PAST + 1.0);
        let was = self.on;
        if pos < -PAST || pos > last + PAST || off.abs() > OFF * place.icon {
            self.on = None;
        } else {
            let near = self.pos.round().clamp(0.0, last) as usize;
            self.on = match was {
                Some(on) if (self.pos - on as f64).abs() <= HYSTERESIS => Some(on),
                _ => Some(near),
            };
        }
        // The row slid so the lit relation lies under the laser, a little of the way on toward
        // the next; with none lit, as the laser is.
        let target = match self.on {
            Some(on) => on as f64 + FOLLOW * (self.pos - on as f64).clamp(-1.0, 1.0),
            None => self.pos,
        };
        self.shown += (target - self.shown) * (1.0 - (-RATE * dt).exp());
        self.ground += (self.along - self.ground) * (1.0 - (-GROUND_RATE * dt).exp());
        self.on != was && self.on.is_some()
    }

    /// The row's boards into `out` from `first` on ([`SLOTS`] of them), drawn in that order: the
    /// ground, the icons, the name; lying on the sketch's plane (`frame`), read from the head's
    /// side.
    pub(crate) fn boards(&self, frame: Option<Frame>, out: &mut [Option<Board>], first: usize) {
        let (Some(place), Some(frame)) = (self.place, frame) else { return };
        let t = solidcraft_theme::Tokens::get();
        let icon = place.icon * self.grown.clamp(0.0, 1.0);
        if icon <= 1e-5 || !(frame.scale.is_finite() && frame.scale > 1e-9) {
            return;
        }
        let gap = GAP * icon;
        let axes = Some([frame.way(place.right), frame.way(place.up)]);
        // The row's line lies above the laser's point, so the pointer's end covers no icon.
        let lift = solidcraft_vr::tune!(ROW_LIFT).clamp(-3.0, 3.0) * icon;
        // A point of the row's line `x` metres along it from the ground's middle, `y` above it.
        let along = |x: f64, y: f64| {
            let (x, y) = ((self.ground + x) / frame.scale, (lift + y) / frame.scale);
            frame.point([place.centre[0] + place.right[0] * x + place.up[0] * y, place.centre[1] + place.right[1] * x + place.up[1] * y])
        };
        let mut put = |slot: usize, board: Board| {
            if let Some(place) = out.get_mut(first + slot) {
                *place = Some(board);
            }
        };
        let board = |text: String, at: [f64; 3], height: f64, look: sign::Look, fill: egui::Color32, ink: egui::Color32| Board {
            text,
            at,
            height: Some(height),
            factor: 1.0,
            look,
            fill,
            ink,
            bend: None,
            axes,
        };
        // How it looks: the ground's colour and how opaque it is, and the icons' ink.
        let dark = egui::Color32::from_rgb(16, 18, 22);
        let opaque = solidcraft_vr::tune!(ROW_GROUND_ALPHA);
        let (paper, opaque, inks) = match look() {
            0 => (egui::Color32::WHITE, opaque, Inks::Flat(egui::Color32::from_rgb(18, 20, 24), egui::Color32::from_rgb(104, 108, 116))),
            1 => (dark, opaque, Inks::Flat(egui::Color32::WHITE, egui::Color32::from_rgb(168, 172, 180))),
            2 => (egui::Color32::WHITE, opaque, Inks::Ribbon),
            _ => (dark, solidcraft_vr::tune!(ROW_TINT), Inks::Tab(tint())),
        };
        // The ground over the laser's point, its edges fading out, darkest in its middle.
        let reach = solidcraft_vr::tune!(ROW_GROUND).clamp(1.5, 12.0);
        let (wide, tall) = (reach * gap, icon * (1.0 + MIDDLE) * GROUND_TALL);
        let lit = if self.on.is_some() { 1.0 } else { UNLIT };
        let alpha = (opaque.clamp(0.0, 1.0) * lit * 255.0).round() as u8;
        let ratio_tenths = (wide / tall * 10.0).round().clamp(10.0, 200.0) as u32;
        let ends = (solidcraft_vr::tune!(ROW_ENDS).clamp(0.0, 1.0) * 100.0).round() as u8;
        put(0, board(String::new(), along(0.0, 0.0), tall, sign::Look::Ground { ratio_tenths, alpha, feather: FEATHER, ends }, paper, t.nav_tip_ink));
        // The icons, each in its own slot whatever the row is slid to: the lit one under the
        // laser, the others either side of it, fading out toward the ground's ends.
        let ends = (reach * 0.5).max(1.0);
        for (i, cmd) in self.list.iter().enumerate() {
            let across = i as f64 - self.shown;
            let away = across.abs();
            // In fifths, so its picture is painted again only a few times on the way.
            let fade = ((ends - away).clamp(0.0, 1.0) * 5.0).round() as u8 * 20;
            if fade == 0 {
                continue;
            }
            let lit = self.on == Some(i);
            let grown = if lit { MIDDLE * (1.0 - away).clamp(0.0, 1.0) } else { 0.0 };
            let glyph = bridge::icon(cmd);
            // In the tab's colour the ones not lit are a little fainter.
            let faint = if lit { fade } else { (f64::from(fade) * UNLIT_ICON).round() as u8 };
            let (look, ink) = match inks {
                // The microphone: its head's bars lit as far as its level goes while it is open.
                _ if *cmd == MICROPHONE => {
                    let lighten = if let Inks::Tab(tint) = inks { tint } else { 0 };
                    (sign::Look::RowMic { level: self.level.filter(|_| lit).unwrap_or(0), fade: faint, lighten }, t.nav_tip_ink)
                }
                Inks::Flat(bright, dim) => (sign::Look::InkIcon { icon: glyph, fade, lighten: None }, if lit { bright } else { dim }),
                Inks::Tab(tint) => (sign::Look::InkIcon { icon: glyph, fade: faint, lighten: Some(tint) }, t.nav_tip_ink),
                Inks::Ribbon => (sign::Look::ArcIcon { icon: glyph, fade, ring: sign::Ring::None, home: false }, t.nav_tip_ink),
            };
            let name = self.names.get(i).cloned().unwrap_or_default();
            put(1 + i, board(name, along(across * gap, 0.0), icon * (1.0 + grown) / sign::ARC_ICON_SHARE, look, t.nav_tip, ink));
        }
        // The name of the one lit, just over it (clear of the laser): white letters outlined
        // dark, no board. On the microphone, the words being said, or that it listens.
        let name = if self.on_mic() {
            let words = match self.level {
                _ if !self.words.is_empty() => self.words.clone(),
                Some(_) => solidcraft_ui_text::tr("vr.row_listening").to_string(),
                None => solidcraft_ui_text::tr("vr.row_microphone").to_string(),
            };
            Some(words)
        } else {
            self.on.and_then(|on| self.names.get(on)).cloned()
        };
        if let Some(name) = name {
            let letters = icon * 0.36;
            let height = letters * f64::from(sign::LABEL_PX[1]) / f64::from(sign::LABEL_FONT);
            let over = solidcraft_vr::tune!(ROW_NAME).clamp(-3.0, 3.0) * icon;
            put(1 + ICONS, board(name, along(0.0, over), height, sign::Look::Name, t.nav_tip, t.nav_tip_ink));
        }
    }

    /// The cards the model is blurred round while the row shows in its blurred look
    /// (`arc_blur`, as round the tool arc's): along the ground's middle line, on the sketch's
    /// plane (`frame`); none in the other looks.
    pub(crate) fn blur_cards(&self, frame: Option<Frame>) -> Vec<solidcraft_vr::tool_arc::Card> {
        use solidcraft_vr::tool_arc::{CARD_SIZE, Card, Entry, Marks, Place as At};
        let (Some(place), Some(frame)) = (self.place, frame) else { return Vec::new() };
        let icon = place.icon * self.grown.clamp(0.0, 1.0);
        if look() != 3 || icon <= 1e-5 || !(frame.scale.is_finite() && frame.scale > 1e-9) {
            return Vec::new();
        }
        let (right, up) = (frame.way(place.right), frame.way(place.up));
        let Some(out) = unit(cross(right, up)) else { return Vec::new() };
        let reach = solidcraft_vr::tune!(ROW_GROUND).clamp(1.5, 12.0);
        let (wide, tall) = (reach * GAP * icon, icon * (1.0 + MIDDLE) * GROUND_TALL);
        let lift = solidcraft_vr::tune!(ROW_LIFT).clamp(-3.0, 3.0) * icon;
        let size = tall * BLUR_CARD;
        // From one end of the ground's middle line to the other, a card every card's size.
        let half = (wide * 0.5 - tall * 0.5).max(0.0);
        let steps = ((2.0 * half / size).ceil() as usize).clamp(1, 12);
        (0..=steps)
            .map(|k| {
                let x = (self.ground - half + 2.0 * half * k as f64 / steps as f64) / frame.scale;
                let y = lift / frame.scale;
                let at = frame.point([place.centre[0] + place.right[0] * x + place.up[0] * y, place.centre[1] + place.right[1] * x + place.up[1] * y]);
                Card {
                    entry: Entry::Item(BLUR_PLACES + k),
                    place: At::Row(BLUR_PLACES + k),
                    at,
                    axes: [right, up, out],
                    scale: size / CARD_SIZE,
                    hover: 0.0,
                    spin: 0.0,
                    marks: Marks::default(),
                }
            })
            .collect()
    }

    /// The row for `vr.state`: its relations, the one lit, where the laser is along it (places)
    /// and whether it lies on the sketch yet.
    pub(crate) fn json(&self) -> Value {
        json!({
            "list": self.list,
            "on": self.choice(),
            "on_mic": self.on_mic(),
            "pos": (self.pos * 100.0).round() / 100.0,
            "placed": self.place.is_some(),
        })
    }
}

/// Where a row opened with the laser of `aim` on the sketch's plane lies: through where they
/// meet, its up the room's up along the plane as read from the `head` (`flat_axes`).
fn place(frame: &Frame, aim: &Pose, head: [f64; 3]) -> Option<Place> {
    let centre = frame.meet(aim)?;
    let at = frame.point(centre);
    let to_head = [0, 1, 2].map(|k| head[k] - at[k]);
    let normal = unit(cross(frame.x, frame.y))?;
    let normal = if dot(to_head, normal) < 0.0 { normal.map(|c| -c) } else { normal };
    let [right, up] = crate::flat_axes(normal, at, head)?;
    let far = dot(to_head, to_head).sqrt();
    let icon = solidcraft_vr::tune!(ROW_ICON).clamp(0.005, 0.5) * far.clamp(0.25, 5.0);
    Some(Place {
        centre,
        right: unit2([dot(right, frame.x), dot(right, frame.y)])?,
        up: unit2([dot(up, frame.x), dot(up, frame.y)])?,
        icon,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_ui_egui::scenario::Harness;

    /// A hand half a metre in front of the sketch, its ray straight at the sketch's point
    /// (`x`, `y`) (metres from its origin).
    fn aim(x: f64, y: f64) -> Pose {
        Pose { position: [x, 1.2 + y, -0.3], orientation: [0.0, 0.0, 0.0, 1.0] }
    }

    /// The row lies through where the laser met the sketch, the most often wanted relation in
    /// its middle and lit; the laser moved along it brings the next ones to it, twice as fast as
    /// it moves; well past an end or off the row none is lit; given other relations it shows
    /// those where it lies.
    #[test]
    fn the_laser_moved_along_the_row_goes_through_the_relations() {
        let h = Harness::new();
        let (hv, coincident, tangent, equal) =
            ("sketch.constraint.horizontal_vertical", "sketch.constraint.coincident", "sketch.constraint.tangent", "sketch.constraint.equal");
        assert_eq!(centred(vec![hv, coincident, tangent, equal], false), (vec![coincident, hv, equal, tangent], 1), "the commonest in the middle, the rest outwards");
        assert_eq!(centred(vec![tangent], false), (vec![tangent], 0));
        assert_eq!(centred(vec![tangent, equal], false), (vec![equal, tangent], 0));
        assert_eq!(centred(Vec::new(), false), (Vec::new(), 0));
        assert_eq!(centred(vec![hv, coincident, tangent, equal], true), (vec![tangent, equal, MICROPHONE, hv, coincident], 2), "round the microphone");
        assert_eq!(centred(Vec::new(), true), (vec![MICROPHONE], 0));
        let mut row = Row::open(&h.app, vec![hv, coincident, tangent, equal], false);
        assert!(row.listens() && !row.on_mic(), "no microphone in it: open for as long as the row is");
        assert!(row.holds(&h.app));
        assert_eq!(row.choice(), None, "lying nowhere yet: letting go picks nothing");
        // An upright sketch in millimetres, 0.8 m in front of the head.
        let frame = Some(Frame { origin: [0.0, 1.2, -0.8], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], scale: 0.001 });
        let head = Some([0.0, 1.6, 0.0]);
        assert!(!row.step(frame, Some(&aim(0.0, 0.0)), head, 0.011), "placed: nothing moved yet");
        assert_eq!((row.choice(), row.json()["placed"].as_bool()), (Some(hv), Some(true)));
        // A place of the row is this far for the laser (metres): the icons pass twice as fast.
        let icon = ROW_ICON * (0.4f64 * 0.4 + 0.8 * 0.8).sqrt();
        let place = GAP * icon / ROW_GAIN;
        assert!(row.step(frame, Some(&aim(place, 0.0)), head, 0.011), "a place right: the next, a tick");
        assert_eq!(row.choice(), Some(equal));
        assert!(!row.step(frame, Some(&aim(place * 1.3, 0.0)), head, 0.011), "a little on: still it");
        row.step(frame, Some(&aim(place * 2.0, 0.0)), head, 0.011);
        assert_eq!(row.choice(), Some(tangent), "the last");
        row.step(frame, Some(&aim(place * 3.0, 0.0)), head, 0.011);
        assert_eq!(row.choice(), Some(tangent), "a place past the end: the last still");
        row.step(frame, Some(&aim(place * 4.0, 0.0)), head, 0.011);
        assert_eq!(row.choice(), None, "well past the end: none");
        row.step(frame, Some(&aim(-place, 0.0)), head, 0.011);
        assert_eq!(row.choice(), Some(coincident), "left of where it opened: the first");
        row.step(frame, Some(&aim(-place, 3.0 * icon)), head, 0.011);
        assert_eq!(row.choice(), None, "well off the row: none");
        for _ in 0..60 {
            row.step(frame, Some(&aim(place, 0.0)), head, 0.011);
        }
        assert_eq!(row.choice(), Some(equal));
        let mut out: Vec<Option<Board>> = (0..SLOTS).map(|_| None).collect();
        row.boards(frame, &mut out, 0);
        assert!(matches!(out[0].as_ref().map(|b| b.look), Some(sign::Look::Ground { feather: FEATHER, ends: 30, .. })));
        let ground = out[0].as_ref().unwrap().at;
        assert!((ground[0] - place).abs() < 1e-3 && (ground[2] + 0.8).abs() < 1e-9, "at the laser, on the plane: {ground:?}");
        assert!((ground[1] - 1.2 - ROW_LIFT * icon).abs() < 1e-3, "lifted clear of the pointer: {ground:?}");
        let third = out[3].as_ref().unwrap();
        assert!((third.at[0] - ground[0]).abs() < 1e-3, "the lit one in the ground's middle: {:?}", third.at);
        assert!(matches!(third.look, sign::Look::InkIcon { lighten: Some(0), fade: 100, .. }), "an icon in the tab's colour, no box");
        // The model is blurred along the ground: cards on the plane, from end to end of it.
        let cards = row.blur_cards(frame);
        assert!(cards.len() >= 3, "{}", cards.len());
        assert!(cards.iter().all(|c| (c.at[2] + 0.8).abs() < 1e-9 && (c.at[1] - ground[1]).abs() < 1e-9 && c.axes[2] == [0.0, 0.0, 1.0]), "on the plane, facing the head");
        assert!(cards[0].at[0] < ground[0] && cards[cards.len() - 1].at[0] > ground[0]);
        assert_eq!(third.axes, Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]), "read from the head's side");
        assert!(out[2].as_ref().unwrap().at[0] < third.at[0] && out[4].as_ref().unwrap().at[0] > third.at[0], "its neighbours either side");
        let name = out[1 + ICONS].as_ref().unwrap();
        assert_eq!(name.text, bridge::name(&h.app, equal));
        assert!(name.at[1] > ground[1] && name.at[1] < ground[1] + 1.2 * icon, "the name just over the lit one");
        // One applied: the three left, where the row lies, their middle at the laser.
        row.refresh(&h.app, vec![coincident, tangent, equal]);
        assert_eq!((row.choice(), row.json()["list"].as_array().map(Vec::len)), (Some(equal), Some(3)));
        row.step(frame, Some(&aim(place * 2.0, 0.0)), head, 0.011);
        assert_eq!(row.choice(), Some(coincident), "a place on from there: the next of them");
        // With the microphone: it has the middle and is the one lit as the row opens; it
        // listens there only, and no relation is chosen on it.
        let mut row = Row::open(&h.app, vec![hv, coincident, tangent, equal], true);
        assert_eq!((row.choice(), row.on_mic(), row.listens()), (None, true, true));
        row.step(frame, Some(&aim(0.0, 0.0)), head, 0.011);
        row.hear(Some(0.5), Some("parallel".to_string()));
        let mut out: Vec<Option<Board>> = (0..SLOTS).map(|_| None).collect();
        row.boards(frame, &mut out, 0);
        assert!(matches!(out[3].as_ref().map(|b| b.look), Some(sign::Look::RowMic { level: 4, fade: 100, .. })), "the microphone in the middle, its level shown");
        assert_eq!(out[1 + ICONS].as_ref().map(|b| b.text.as_str()), Some("parallel"), "the words being said over it");
        assert!(row.step(frame, Some(&aim(place, 0.0)), head, 0.011), "a place right: the commonest relation");
        assert_eq!((row.choice(), row.on_mic(), row.listens()), (Some(hv), false, false), "off the microphone: it listens no more");
        row.step(frame, Some(&aim(0.0, 0.0)), head, 0.011);
        assert!(row.on_mic() && row.listens(), "back on it");
    }
}
