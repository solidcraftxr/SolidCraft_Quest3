//! The kind of work a tool of the tool arc is for, seen (docs/vr-fork-changes.md, "Each tool's own
//! icon, and the kind's"): while the hand is on a tool of a tab's arc whose items are laid out by
//! kind (`vr_tools::arc_kind`), the kind's 3D icon with its name to its right stands up and to the
//! right of the row's item, one kind at a time. The name at the controller is then the tool's alone.
//!
//! It stands off the row's own line (`ToolArc::stand`), so an open column slides past it: to the right of
//! the column, over the cards beside it. It is only a sign: no ray stops at it. An arc being arranged,
//! and one on its microphone, show none.

use solidcraft_ui_egui::vr_tools;
use solidcraft_vr::icon_models;
use solidcraft_vr::tool_arc::{self, Entry};

use crate::{ArcOpen, Board, arc_icons, arc_label_height, sign};

/// Whether the kind of work stands at the arc as a sign (over 0.5); else its name goes before the
/// tool's at the controller ("Face · Offset Face").
pub(crate) const KIND_SIGN: f64 = 1.0;

/// How big its icon is (metres; a tool's in the row is 0.045)...
pub(crate) const KIND_ICON: f64 = 0.035;

/// ...and how far to the right of the item's middle, and above it, the icon's middle stands (metres).
pub(crate) const KIND_ASIDE: f64 = 0.055;
pub(crate) const KIND_LIFT: f64 = 0.06;

/// How far the name starts from the icon's edge (metres).
const GAP: f64 = 0.004;

/// How fast it eases from one item to the next (per second), as the arc's own cards do.
const RATE: f64 = 14.0;

fn held(value: f64, stock: f64, least: f64, most: f64) -> f64 {
    if value.is_finite() { value.clamp(least, most) } else { stock }
}

/// Whether the kinds of `open`'s tools stand as signs: the switch, and not while it is arranged.
pub(crate) fn on(open: &ArcOpen) -> bool {
    solidcraft_vr::tune!(KIND_SIGN) > 0.5 && !open.arc.is_pinned()
}

/// The key of the kind of work of the tool the hand is on in the open arc, and its item of the row,
/// where it stands as a sign.
pub(crate) fn kind_of(open: &ArcOpen) -> Option<(&'static str, usize)> {
    if !on(open) || open.context.is_some() {
        return None;
    }
    let entry = open.arc.hovered()?;
    let item = match entry {
        Entry::Item(item) | Entry::Column { item, .. } => item,
        _ => return None,
    };
    Some((vr_tools::arc_kind(open.tab?, open.arc.tool_of(entry)?)?, item))
}

/// The sign, between frames.
#[derive(Default)]
pub(crate) struct KindSign {
    /// The kind it shows (still as it goes), and the item of the row it stands at.
    kind: Option<&'static str>,
    item: usize,
    /// How far it has come, 0 to 1.
    appear: f64,
    /// Where the item stands on the row's line, its right, up and out, and how far the sign still is from
    /// there, easing from the item before.
    at: [f64; 3],
    axes: [[f64; 3]; 3],
    off: [f64; 3],
}

impl KindSign {
    /// One frame, `dt` seconds on, the arc `open` after its update: it comes with the first tool of a
    /// kind, goes along with the hand, and goes away as there is none.
    pub(crate) fn step(&mut self, open: Option<&ArcOpen>, dt: f64) {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 };
        let stands = open.and_then(|open| kind_of(open).zip(open.arc.stand()));
        let Some(((kind, item), (at, axes))) = stands else {
            self.appear = (self.appear - dt / tool_arc::CLOSE_TIME).max(0.0);
            if self.appear <= 0.0 {
                self.kind = None;
            }
            return;
        };
        if self.kind.is_none() {
            (self.appear, self.off) = (0.0, [0.0; 3]);
        } else if self.item != item {
            self.off = [0, 1, 2].map(|k| self.at[k] + self.off[k] - at[k]);
        }
        (self.kind, self.item, self.at, self.axes) = (Some(kind), item, at, axes);
        let left = (-RATE * dt).exp();
        self.off = self.off.map(|v| v * left);
        self.appear = (self.appear + dt / tool_arc::OPEN_TIME).min(1.0);
    }

    /// The middle of its icon, how big that is drawn, and its axes; `None` while there is nothing to draw.
    fn place(&self) -> Option<([f64; 3], f64, [[f64; 3]; 3])> {
        self.kind?;
        let grown = self.appear * self.appear * (3.0 - 2.0 * self.appear);
        let side = held(solidcraft_vr::tune!(KIND_ICON), KIND_ICON, 0.005, 0.2) * grown;
        let aside = held(solidcraft_vr::tune!(KIND_ASIDE), KIND_ASIDE, -0.5, 0.5);
        let lift = held(solidcraft_vr::tune!(KIND_LIFT), KIND_LIFT, -0.5, 0.5);
        let [right, up, _] = self.axes;
        let at = [0, 1, 2].map(|k| self.at[k] + self.off[k] + right[k] * aside + up[k] * lift);
        (side > 1e-4 && at.iter().all(|v| v.is_finite())).then_some((at, side, self.axes))
    }

    /// Its 3D icon, where the set has one.
    pub(crate) fn icon(&self, icons: &arc_icons::Loaded) -> Option<arc_icons::Draw> {
        let icon = icons.of(vr_tools::kind_model(self.kind?))?;
        let (at, side, axes) = self.place()?;
        let world = icon_models::placement(at, axes, side, 0.0)?;
        Some(arc_icons::Draw { icon, world, opacity: 1.0, glow: 0.0, alpha: 1.0, tint: arc_icons::NO_TINT })
    }

    /// Its name, starting to the right of the icon.
    pub(crate) fn name(&self) -> Option<Board> {
        let t = solidcraft_theme::Tokens::get();
        let (at, side, [right, up, _]) = self.place()?;
        let full = held(solidcraft_vr::tune!(KIND_ICON), KIND_ICON, 0.005, 0.2);
        // Its letters two fifths of the icon, growing with it.
        let height = arc_label_height() * (side * 0.4 / tool_arc::LABEL_EM);
        let width = height * f64::from(sign::LABEL_PX[0]) / f64::from(sign::LABEL_PX[1]);
        // The picture's own margin before the words.
        let margin = side * 0.4 * 0.3;
        let across = full * 0.5 + GAP - margin + width * 0.5;
        Some(Board {
            text: solidcraft_ui_text::tr(self.kind?).to_string(),
            at: [0, 1, 2].map(|k| at[k] + right[k] * across),
            height: Some(height),
            factor: 1.0,
            look: sign::Look::Label { right: false },
            fill: t.nav_tip,
            ink: t.nav_tip_ink,
            bend: None,
            axes: Some([right, up]),
        })
    }
}
