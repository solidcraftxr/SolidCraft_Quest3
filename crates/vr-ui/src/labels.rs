//! Measurements in the room (docs/vr.md, "Measurements in the room"): the sizes a hand changes
//! stand as flat labels at what they measure, instead of inside the right controller: a handle's
//! value beside the arrow or the outline being pulled (`handles`), a shape's sizes at the shape
//! being drawn (`sketch_draw`), a dimension's value on its own sign (`sketch_edit`). Where a label
//! stands is `solidcraft_vr::labels::place`'s; here they become signs, drawn over everything so
//! the model never hides them, and their words are painted again at most every [`EVERY`].
//!
//! The controller keeps the words that are not measurements: a drawing tool's name while it is
//! new ([`Labels::tool_name`]), the Dimension tool's state, the level's step and the snap
//! ([`step_hint`]).

use solidcraft_ui_egui::ui_kit::{Literal, scrub_text};
use solidcraft_vr::labels as maths;
use solidcraft_vr::scrub::Level;

use crate::Board;

/// The most labels standing at once: a line's length and angle, a rectangle's width and height,
/// a handle's value.
pub(crate) const MAX_LABELS: usize = 4;

/// A label's words are painted again at most this often (seconds): each change paints its
/// picture anew.
pub(crate) const EVERY: f64 = 0.1;

/// How long a drawing tool's name stays in the controller after the tool changes (seconds).
pub(crate) const TOOL_NAME_FOR: f64 = 1.5;

/// A measurement to stand at what it measures.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Label {
    /// Its words ("12.5 mm").
    pub text: String,
    /// The point it names (the room, metres): an arrow's middle, a line's middle.
    pub at: [f64; 3],
    /// The way the line it measures runs there (the room); `None` for a point.
    pub along: Option<[f64; 3]>,
    /// A point to keep clear of (the hand's grab ball pulling it), the room.
    pub avoid: Option<[f64; 3]>,
    /// Being changed by a hand now: in the accent.
    pub lit: bool,
    /// A live size of a shape being drawn: it stands by the point being placed, outside the shape
    /// (`solidcraft_vr::labels::place_pinned`), not at `at`.
    pub pinned: Option<Pinned>,
}

/// Where a live size of a shape being drawn stands ([`Label::pinned`]): by `cursor` (the point
/// being placed, the room), on the side away from `interior` (a point inside the shape, or its
/// other end), as `role` says (`None`: by the way its line runs as seen,
/// `solidcraft_vr::labels::pin_role_of`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pinned {
    pub cursor: [f64; 3],
    pub interior: [f64; 3],
    pub role: Option<maths::PinRole>,
}

/// The labels between frames: what each slot last said and when, the live value of a dimension
/// being changed, and the drawing tool for its name.
#[derive(Default)]
pub(crate) struct Labels {
    written: [Option<(String, f64)>; MAX_LABELS],
    /// The sides each pinned label stood on last frame (`place_pinned`'s), kept against flicker.
    sides: [Option<[f64; 2]>; MAX_LABELS],
    /// Of the two sizes pinned by how they run, which stood across last frame (0 or 1).
    across: Option<usize>,
    live: Option<(String, f64)>,
    tool: Option<(&'static str, f64)>,
}

/// `text` as `slot` lets it be written at `now`: the words it said, while they are younger than
/// [`EVERY`]; else these, from now on.
pub(crate) fn paced(slot: &mut Option<(String, f64)>, text: String, now: f64) -> String {
    match slot {
        Some((was, at)) if *was != text && now - *at < EVERY && now >= *at => was.clone(),
        Some((was, _)) if *was == text => text,
        _ => {
            *slot = Some((text.clone(), now));
            text
        }
    }
}

impl Labels {
    /// `labels` as signs into `out` from `first` on ([`MAX_LABELS`] slots, the rest emptied),
    /// each where `solidcraft_vr::labels::place` stands it seen from `head`, `size` times as big
    /// (the signs' size setting): the one a hand changes in the accent, the others as the
    /// pointer's signs are.
    pub(crate) fn boards(&mut self, out: &mut [Option<Board>], first: usize, labels: &[Label], head: Option<[f64; 3]>, size: f64, now: f64) {
        let t = solidcraft_theme::Tokens::get();
        // Two sizes pinned by how they run (a rectangle's width and height): always one across
        // and one beside, the more level one across, swapping only clearly (`across_of_two`).
        let auto: Vec<usize> = labels.iter().enumerate().filter(|(_, l)| l.pinned.is_some_and(|p| p.role.is_none())).map(|(k, _)| k).collect();
        let mut roles: [Option<maths::PinRole>; MAX_LABELS] = [None; MAX_LABELS];
        if let ([a, b], Some(head)) = (auto.as_slice(), head) {
            let level = |k: usize| {
                labels.get(k).and_then(|l| Some(maths::level_share(l.along?, l.pinned?.cursor, head))).unwrap_or(0.0)
            };
            let across = maths::across_of_two([level(*a), level(*b)], self.across.filter(|w| *w < 2));
            self.across = Some(across);
            for (n, k) in [*a, *b].into_iter().enumerate() {
                if let Some(role) = roles.get_mut(k) {
                    *role = Some(if n == across { maths::PinRole::Across } else { maths::PinRole::Beside });
                }
            }
        } else {
            self.across = None;
        }
        for (k, written) in self.written.iter_mut().enumerate() {
            let Some(place) = out.get_mut(first + k) else { continue };
            let Some(label) = labels.get(k) else {
                *place = None;
                *written = None;
                if let Some(s) = self.sides.get_mut(k) {
                    *s = None;
                }
                continue;
            };
            let text = paced(written, label.text.clone(), now);
            let chars = text.chars().count();
            let side = self.sides.get_mut(k);
            let placed = head.and_then(|head| match label.pinned {
                // A live size of a shape: by the point being placed, outside the shape.
                Some(pin) => {
                    let paired = roles.get(k).copied().flatten();
                    let role = pin.role.or(paired).unwrap_or_else(|| label.along.map_or(maths::PinRole::Beside, |a| maths::pin_role_of(a, pin.cursor, head)));
                    let was = side.as_ref().and_then(|s| **s);
                    let (placed, now_side) = maths::place_pinned(pin.cursor, pin.interior, role, head, chars, size, was)?;
                    if let Some(s) = side {
                        *s = Some(now_side);
                    }
                    Some(placed)
                }
                None => maths::place(label.at, label.along, head, label.avoid, chars, size),
            });
            let (fill, ink) = if label.lit { (t.accent, t.on_accent) } else { (t.nav_tip, t.nav_tip_ink) };
            *place = placed.map(|p| Board {
                text,
                at: p.at,
                height: Some(p.height),
                factor: 1.0,
                look: crate::sign::Look::Sign,
                fill,
                ink,
                bend: None,
                axes: None,
            });
        }
    }

    /// The value of a dimension being changed, `text` as the hand has it now, written to its sign
    /// at most every [`EVERY`]; `None` forgets it.
    pub(crate) fn live(&mut self, text: Option<String>, now: f64) -> Option<String> {
        match text {
            Some(text) => Some(paced(&mut self.live, text, now)),
            None => {
                self.live = None;
                None
            }
        }
    }

    /// Whether the controller says the drawing tool's name now: for [`TOOL_NAME_FOR`] after the
    /// drawing tool running (`running`, while a shape is drawn) changed, or one started.
    pub(crate) fn tool_name(&mut self, running: Option<&'static str>, now: f64) -> bool {
        match (running, self.tool) {
            (None, _) => {
                self.tool = None;
                false
            }
            (Some(cmd), Some((was, since))) if was == cmd => now - since < TOOL_NAME_FOR,
            (Some(cmd), _) => {
                self.tool = Some((cmd, now));
                true
            }
        }
    }
}

/// The level's step and whether the other hand's trigger snaps to it, for the controller while a
/// hand changes a value ("Step 10 mm", "Step 1 mm · snap", in the value's unit as `literal` writes
/// it): `None` at the middle level not snapping, where there is nothing to say but the value,
/// which stands at what it measures.
pub(crate) fn step_hint(level: Level, snap: bool, step: f64, literal: &Literal) -> Option<String> {
    if level == Level::Normal && !snap {
        return None;
    }
    let step = scrub_text(step, step, literal);
    Some(solidcraft_ui_text::format(if snap { "vr.readout_step_snap" } else { "vr.readout_step" }, &[("step", &step)]))
}

/// The words `parts` together on one line (" · " between), `None` for none.
pub(crate) fn joined(parts: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let parts: Vec<String> = parts.into_iter().flatten().filter(|p| !p.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(text: &str, at: [f64; 3]) -> Label {
        Label { text: text.into(), at, along: Some([1.0, 0.0, 0.0]), avoid: None, lit: false, pinned: None }
    }

    /// Labels become signs over everything beside what they name, turned to the head, the one
    /// changed in the accent; slots past them are emptied; without a head none stands. Their
    /// words change at most every tenth of a second, and at once once that has passed.
    #[test]
    fn labels_stand_as_signs_beside_what_they_name() {
        let t = solidcraft_theme::Tokens::get();
        let mut labels = Labels::default();
        let mut out: Vec<Option<Board>> = (0..MAX_LABELS + 2).map(|_| None).collect();
        let head = Some([0.0, 1.6, 0.0]);
        let lit = Label { lit: true, ..label("12.5 mm", [0.0, 1.6, -0.5]) };
        labels.boards(&mut out, 1, &[lit.clone(), label("30°", [0.1, 1.6, -0.5])], head, 1.0, 0.0);
        let first = out[1].as_ref().expect("the first label");
        assert_eq!((first.text.as_str(), first.look, first.fill, first.height.is_some()), ("12.5 mm", crate::sign::Look::Sign, t.accent, true));
        assert!(first.at[1] > 1.6 && (first.at[2] + 0.5).abs() < 1e-9, "above its line: {:?}", first.at);
        assert_eq!(out[2].as_ref().map(|b| (b.text.as_str(), b.fill)), Some(("30°", t.nav_tip)));
        assert!(out[0].is_none() && out[3].is_none() && out[5].is_none(), "the slots before and past them");
        // Written again at once: the words keep what was painted for a tenth of a second.
        labels.boards(&mut out, 1, &[Label { text: "12.6 mm".into(), ..lit.clone() }], head, 1.0, 0.05);
        assert_eq!(out[1].as_ref().map(|b| b.text.as_str()), Some("12.5 mm"));
        assert!(out[2].is_none(), "one label now");
        labels.boards(&mut out, 1, &[Label { text: "12.7 mm".into(), ..lit.clone() }], head, 1.0, 0.11);
        assert_eq!(out[1].as_ref().map(|b| b.text.as_str()), Some("12.7 mm"));
        labels.boards(&mut out, 1, &[lit], None, 1.0, 1.0);
        assert!(out[1].is_none(), "no head: nowhere to stand");
    }

    /// A dimension's live value is paced as a label's words are; a drawing tool's name shows for
    /// a while after the tool changes, again for the next tool, and not once nothing is drawn.
    #[test]
    fn the_live_value_is_paced_and_a_new_tools_name_shows_a_while() {
        let mut labels = Labels::default();
        assert_eq!(labels.live(Some("20 mm".into()), 0.0).as_deref(), Some("20 mm"));
        assert_eq!(labels.live(Some("21 mm".into()), 0.05).as_deref(), Some("20 mm"));
        assert_eq!(labels.live(Some("22 mm".into()), 0.2).as_deref(), Some("22 mm"));
        assert_eq!(labels.live(None, 0.3), None);
        assert!(labels.tool_name(Some("sketch.line"), 0.0));
        assert!(labels.tool_name(Some("sketch.line"), 1.0));
        assert!(!labels.tool_name(Some("sketch.line"), TOOL_NAME_FOR + 0.1));
        assert!(labels.tool_name(Some("sketch.circle.center"), 5.0), "another tool: named again");
        assert!(!labels.tool_name(None, 5.1));
        assert!(labels.tool_name(Some("sketch.circle.center"), 5.2), "drawn again: named again");
    }

    /// The controller's hint says the step only off the middle level or snapping; words join on
    /// one line, nothing left being none.
    #[test]
    fn the_controller_keeps_the_step_and_the_snap() {
        solidcraft_ui_egui::i18n::install();
        let mm = Literal { number: 12.0, unit: " mm".into(), comma: false };
        assert_eq!(step_hint(Level::Normal, false, 1.0, &mm), None);
        let snap = step_hint(Level::Normal, true, 1.0, &mm).expect("snapping");
        assert!(snap.contains("1 mm") && snap.contains("snap"), "{snap}");
        let large = step_hint(Level::Large, false, 10.0, &mm).expect("the large level");
        assert!(large.contains("10 mm") && !large.contains("snap"), "{large}");
        assert_eq!(joined([Some("Line".into()), None, Some(large.clone())]), Some(format!("Line · {large}")));
        assert_eq!(joined([None, Some(String::new())]), None);
    }
}
