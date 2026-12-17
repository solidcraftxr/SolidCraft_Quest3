//! The relation list at the laser (docs/vr.md, "Relations"): with a selection of the open sketch
//! that fits more than one relation, the right A stands the relations' icons in a row on a light
//! see-through ground where the right laser ends, facing the head and drawn over everything. A
//! frame in the row's middle holds the one that would be applied, its name under the ground. The
//! hand moved (or the controller turned) right slides the row left under the frame, a relation
//! for every [`POPUP_STEP`] of the way, with a tick at each; the row follows the hand a little
//! between them, so it is felt to move. The right A again applies the one in the frame; the right
//! B puts the list away with nothing applied. It goes away by itself when the selection or the
//! design changes.
//!
//! Flat pictures only (the boards the frame draws, `sign`): nothing of it stands in the model.
//!
//! Here: the list between frames and its boards. The frame (`Vr::step`) opens it, reads A and B
//! for it, and gives it the hand and where the laser ends.

use serde_json::{Value, json};
use solidcraft_engine::Sel;
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_sketch_draw as bridge;
use solidcraft_xr::view::Pose;

use crate::{Board, sign};

/// How tall a relation's icon is for each metre the list stands from the head (metres): about as
/// big to the eye wherever the laser ends.
pub(crate) const POPUP_ICON: f64 = 0.05;

/// How far the hand goes sideways from one relation to the next (metres).
pub(crate) const POPUP_STEP: f64 = 0.025;

/// The controller's turn counts as the hand's move at the end of an arm this long (metres): 0,
/// only the hand's own move counts.
pub(crate) const POPUP_ARM: f64 = 0.2;

/// How much of the hand's way toward the next relation the row is slid by before it steps (0 to
/// 1): 0, the row moves only as it steps.
pub(crate) const POPUP_FOLLOW: f64 = 0.35;

/// How fast the row slides to where it belongs (a share of what is left, each second).
pub(crate) const POPUP_RATE: f64 = 14.0;

/// The ground's colour (packed sRGB) and how opaque it is (0 to 1).
pub(crate) const POPUP_GROUND: f64 = 0xFF_FF_FF as f64;
pub(crate) const POPUP_GROUND_ALPHA: f64 = 0.6;

/// How far past the half way to the next relation the hand goes before the frame takes it
/// (places): the frame does not flicker between two.
const HYSTERESIS: f64 = 0.6;

/// How far apart the row's icons stand (icon heights).
const GAP: f64 = 1.35;

/// How many places either side of the frame the row shows; the last of them fades out.
const REACH: f64 = 2.6;

/// How much bigger the icon in the frame is.
const MIDDLE: f64 = 0.3;

/// How fast the list grows as it opens (a share of what is left, each second).
const GROW_RATE: f64 = 22.0;

/// The most relations the list shows (`vr_sketch_draw::OFFERED`: Normal/Construction too).
pub(crate) const ICONS: usize = bridge::OFFERED;

/// How many boards the list has: its ground, its icons, the frame and the name.
pub(crate) const SLOTS: usize = ICONS + 3;

/// Where the list stands in the room.
#[derive(Clone, Copy, Debug)]
struct Place {
    at: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    /// An icon's height (metres).
    icon: f64,
    /// The hand's measure along `right` last frame ([`measure`]).
    hand: f64,
}

/// The open list.
pub(crate) struct Popup {
    /// The relations, and their names.
    list: Vec<&'static str>,
    names: Vec<String>,
    /// The design and the selection it was opened on.
    held: (u64, u64, Vec<Sel>),
    /// The relation in the frame.
    on: usize,
    /// Where the hand is along the row (places from the first).
    pos: f64,
    /// Where the row is shown slid to (places).
    shown: f64,
    /// How far it has grown (0 to 1).
    grown: f64,
    place: Option<Place>,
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

/// How far along `right` the hand is, its controller's turn counted as a move
/// ([`POPUP_ARM`]).
fn measure(aim: &Pose, right: [f64; 3]) -> Option<f64> {
    let [_, _, back] = aim.axes()?;
    let arm = solidcraft_vr::tune!(POPUP_ARM).clamp(0.0, 2.0);
    Some(dot(aim.position, right) - arm * dot(back, right))
}

impl Popup {
    /// The list of the relations `list` (the ones the selection fits; at most [`ICONS`] are
    /// shown), the one at `at` in the frame.
    pub(crate) fn open(app: &SolveApp, mut list: Vec<&'static str>, at: usize) -> Popup {
        list.truncate(ICONS);
        let on = at.min(list.len().saturating_sub(1));
        let names = list.iter().map(|cmd| bridge::name(app, cmd)).collect();
        let s = &app.session;
        Popup { list, names, held: (s.uid, s.revision, s.selection.clone()), on, pos: on as f64, shown: on as f64, grown: 0.0, place: None }
    }

    /// Whether the design and the selection are still the ones it was opened on.
    pub(crate) fn holds(&self, app: &SolveApp) -> bool {
        let s = &app.session;
        (s.uid, s.revision) == (self.held.0, self.held.1) && s.selection == self.held.2
    }

    /// The relation in the frame.
    pub(crate) fn choice(&self) -> Option<&'static str> {
        self.list.get(self.on).copied()
    }

    /// One frame, `dt` seconds on: the right hand's `aim`, the `head`, and where the right laser
    /// ends (`end`); the list stands where the laser ended when it was first given all three.
    /// Whether another relation came into the frame (a tick is felt).
    pub(crate) fn step(&mut self, aim: Option<&Pose>, head: Option<[f64; 3]>, end: Option<[f64; 3]>, dt: f64) -> bool {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 };
        self.grown += (1.0 - self.grown) * (1.0 - (-GROW_RATE * dt).exp());
        if self.place.is_none() {
            self.place = aim.zip(head).zip(end).and_then(|((aim, head), end)| place(aim, head, end));
        }
        let Some(place) = self.place.as_mut() else { return false };
        let last = self.list.len().saturating_sub(1) as f64;
        if let Some(hand) = aim.and_then(|aim| measure(aim, place.right)) {
            let step = solidcraft_vr::tune!(POPUP_STEP).clamp(0.005, 0.3);
            // Past an end the hand's way is forgotten: it comes back from there at once.
            self.pos = (self.pos + (hand - place.hand) / step).clamp(-0.4, last + 0.4);
            place.hand = hand;
        }
        let was = self.on;
        if (self.pos - self.on as f64).abs() > HYSTERESIS {
            self.on = self.pos.round().clamp(0.0, last) as usize;
        }
        let follow = solidcraft_vr::tune!(POPUP_FOLLOW).clamp(0.0, 1.0);
        let target = self.on as f64 + follow * (self.pos - self.on as f64);
        let rate = solidcraft_vr::tune!(POPUP_RATE).clamp(1.0, 200.0);
        self.shown += (target - self.shown) * (1.0 - (-rate * dt).exp());
        self.on != was
    }

    /// The right stick flicked left (`by` -1) or right (1): the relation before or after comes
    /// into the frame. Whether there was one.
    pub(crate) fn nudge(&mut self, by: i32) -> bool {
        let last = self.list.len().saturating_sub(1) as i64;
        let to = (self.on as i64 + i64::from(by)).clamp(0, last) as usize;
        let moved = to != self.on;
        (self.on, self.pos) = (to, to as f64);
        moved
    }

    /// The list's boards into `out` from `first` on ([`SLOTS`] of them), drawn in that order: the
    /// ground, the icons, the frame, the name.
    pub(crate) fn boards(&self, out: &mut [Option<Board>], first: usize) {
        let Some(place) = self.place else { return };
        let t = solidcraft_theme::Tokens::get();
        let icon = place.icon * self.grown.clamp(0.0, 1.0);
        if icon <= 1e-5 {
            return;
        }
        let gap = GAP * icon;
        let along = |x: f64, y: f64| [0, 1, 2].map(|k| place.at[k] + place.right[k] * x + place.up[k] * y);
        let mut put = |slot: usize, board: Board| {
            if let Some(place) = out.get_mut(first + slot) {
                *place = Some(board);
            }
        };
        let board = |text: String, at: [f64; 3], height: f64, look: sign::Look, fill: egui::Color32| Board {
            text,
            at,
            height: Some(height),
            factor: 1.0,
            look,
            fill,
            ink: t.nav_tip_ink,
            bend: None,
            axes: Some([place.right, place.up]),
        };
        // The ground: as wide as the row can show either side of the frame.
        let sides = (self.list.len().saturating_sub(1) as f64).min(REACH);
        let (wide, tall) = ((2.0 * sides + 1.5) * gap, icon * (1.0 + MIDDLE) * 1.35);
        let packed = solidcraft_vr::tune!(POPUP_GROUND);
        let packed = if packed.is_finite() { packed.clamp(0.0, f64::from(0x00FF_FFFFu32)) as u32 } else { 0x00FF_FFFF };
        let ground = egui::Color32::from_rgb((packed >> 16) as u8, (packed >> 8) as u8, packed as u8);
        let alpha = (solidcraft_vr::tune!(POPUP_GROUND_ALPHA).clamp(0.0, 1.0) * 255.0).round() as u8;
        let ratio_tenths = (wide / tall * 10.0).round().clamp(10.0, 200.0) as u32;
        put(0, board(String::new(), place.at, tall, sign::Look::Ground { ratio_tenths, alpha, feather: 0, ends: 100 }, ground));
        // The icons, each in its own slot whatever the row is slid to.
        for (i, cmd) in self.list.iter().enumerate() {
            let across = i as f64 - self.shown;
            let away = across.abs();
            // Whole to a place short of the row's end, gone at it; in fifths, so its picture is
            // painted again only a few times on the way.
            let fade = ((REACH - away).clamp(0.0, 1.0) * 5.0).round() as u8 * 20;
            if fade == 0 {
                continue;
            }
            let size = icon * (1.0 + MIDDLE * (1.0 - away).clamp(0.0, 1.0));
            let look = sign::Look::ArcIcon { icon: bridge::icon(cmd), fade, ring: sign::Ring::None, home: false };
            let name = self.names.get(i).cloned().unwrap_or_default();
            put(1 + i, board(name, along(across * gap, 0.0), size / sign::ARC_ICON_SHARE, look, t.nav_tip));
        }
        // The frame in the middle: a ring alone.
        let frame = sign::Look::ArcIcon { icon: Some(sign::MODEL_ICON), fade: 100, ring: sign::Ring::Glow(sign::GLOW_STEPS), home: false };
        put(1 + ICONS, board(String::new(), place.at, icon * (1.0 + MIDDLE) * 1.22, frame, t.nav_tip));
        // The name of the one in the frame, under the ground: a line of it about a third of an
        // icon tall (a sign's picture holds four lines' height).
        if let Some(name) = self.names.get(self.on) {
            let line = icon * 0.36;
            put(2 + ICONS, board(name.clone(), along(0.0, -(tall * 0.5 + line * 0.9)), line * 4.0, sign::Look::Sign, t.nav_tip));
        }
    }

    /// The list for `vr.state`: its relations, the one in the frame, and how far the row is slid.
    pub(crate) fn json(&self) -> Value {
        json!({
            "list": self.list,
            "on": self.on,
            "shown": (self.shown * 100.0).round() / 100.0,
            "placed": self.place.is_some(),
        })
    }
}

/// Where a list opened with the laser ending at `end` stands: there, a little toward the `head`,
/// facing it, upright; as the hand's `aim` stands where the head is straight above or below.
fn place(aim: &Pose, head: [f64; 3], end: [f64; 3]) -> Option<Place> {
    let to_head = [0, 1, 2].map(|k| head[k] - end[k]);
    let far = dot(to_head, to_head).sqrt();
    let back = unit(to_head)?;
    let right = unit(cross([0.0, 1.0, 0.0], back)).or_else(|| aim.axes().map(|[right, _, _]| right))?;
    let up = unit(cross(back, right))?;
    let at = [0, 1, 2].map(|k| end[k] + back[k] * far.min(1.0) * 0.02);
    let icon = solidcraft_vr::tune!(POPUP_ICON).clamp(0.005, 0.5) * far.clamp(0.25, 5.0);
    Some(Place { at, right, up, icon, hand: measure(aim, right)? })
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_ui_egui::scenario::Harness;

    fn aim(x: f64) -> Pose {
        Pose { position: [x, 1.2, -0.3], orientation: [0.0, 0.0, 0.0, 1.0] }
    }

    /// The hand moved right brings the next relations into the frame, one for each step of the
    /// way and no further than the last; back left, the first again. Its boards: the ground, the
    /// icons near the frame, the frame and the name.
    #[test]
    fn the_hand_moved_sideways_goes_through_the_relations() {
        let h = Harness::new();
        let list: Vec<&'static str> = bridge::RELATIONS.iter().copied().take(4).collect();
        let mut popup = Popup::open(&h.app, list.clone(), 1);
        assert_eq!(popup.choice(), Some(list[1]), "opened on the one in the ring's middle");
        assert!(popup.holds(&h.app));
        let (head, end) = (Some([0.0, 1.6, 0.0]), Some([0.0, 1.2, -0.8]));
        assert!(!popup.step(Some(&aim(0.0)), head, end, 0.011), "placed: nothing moved yet");
        let step = POPUP_STEP;
        let mut ticks = 0;
        for k in 1..=40 {
            ticks += usize::from(popup.step(Some(&aim(step * 0.1 * f64::from(k))), head, end, 0.011));
        }
        assert_eq!((popup.choice(), ticks), (Some(list[3]), 2), "four steps right from the second: the last, two ticks");
        for k in 1..=12 {
            popup.step(Some(&aim(step * (4.0 - 0.1 * f64::from(k)))), head, end, 0.011);
        }
        assert_eq!(popup.choice(), Some(list[2]), "a step back from the end is one relation back at once");
        for _ in 0..200 {
            popup.step(Some(&aim(-1.0)), head, end, 0.011);
        }
        assert_eq!(popup.choice(), Some(list[0]));
        assert!((popup.json()["shown"].as_f64().unwrap() - (-0.4 * POPUP_FOLLOW)).abs() < 0.02, "slid a little past the first");
        let mut out: Vec<Option<Board>> = (0..SLOTS).map(|_| None).collect();
        popup.boards(&mut out, 0);
        assert!(matches!(out[0].as_ref().map(|b| b.look), Some(sign::Look::Ground { .. })));
        let icons = out[1..1 + ICONS].iter().flatten().count();
        assert_eq!(icons, 3, "the first in the frame, two to its right, the fourth faded out");
        assert!(matches!(out[1 + ICONS].as_ref().map(|b| b.look), Some(sign::Look::ArcIcon { ring: sign::Ring::Glow(_), .. })));
        assert_eq!(out[2 + ICONS].as_ref().map(|b| b.text.clone()), Some(bridge::name(&h.app, list[0])));
    }
}
