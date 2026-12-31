//! The card of a tool called by its name (`tool_call`; docs/vr-fork-changes.md, "A tool called by
//! its name"): a small dark panel over the place where the tool arc's row was, facing the head,
//! with the tool's name and a few lines on what it does (or why it cannot start), and its 3D icon
//! above the middle of its top edge, swinging slowly. It stays where it stood up.
//!
//! It is only to be read, and never in the way: it stands clear over the ray that called it
//! ([`CARD_LIFT`]), and no ray stops at it. What is behind it is pointed at, pressed and spoken to
//! through it, as if it were not there. A Select press of either hand whose ray is not on it closes
//! it, and does its ordinary work. It goes by itself [`CARD_STAYS`] seconds after its tool has ended
//! (a tool that is done at once, such as Undo, shows it for that time). "Close" said to the tool arc
//! closes it, and another tool called takes its place.
//!
//! Here: the card between frames, where a ray is on it, its board and its icon. The frame
//! (`Vr::step`) opens it, tells it the presses and draws it.

use serde_json::{Value, json};
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_tools::{self, ToolEntry};
use solidcraft_vr::icon_models;
use solidcraft_xr::input::Button;

use crate::{Board, arc_icons, sign};

/// Whether the card shows (over 0.5); off, the tool only starts and its name is said.
pub(crate) const CARD_SHOWS: f64 = 1.0;

/// How long the card stays once its tool has ended, or could not start (seconds).
pub(crate) const CARD_STAYS: f64 = 4.0;

/// How wide the card is (metres); its words grow with it.
pub(crate) const CARD_WIDTH: f64 = 0.22;

/// How far the card's lower edge stands over the middle of the tool arc's row (metres), which is on
/// the ray of the controller that held the arc: the card is clear of that ray.
pub(crate) const CARD_LIFT: f64 = 0.06;

/// How big the 3D icon over the card is (metres, its longest side), and how far its bottom stands
/// over the card's top edge.
pub(crate) const CARD_ICON: f64 = 0.06;
pub(crate) const CARD_ICON_LIFT: f64 = 0.012;

/// How far the icon swings either way (radians: 25°) and how long a swing there and back takes
/// (seconds): the icons are modelled to be seen from the front, so it does not turn its back.
const SWING: f64 = 25.0 * std::f64::consts::PI / 180.0;
const SWING_SECONDS: f64 = 7.0;

/// How opaque the icon of a tool that could not start is.
const REFUSED_ICON: f32 = 0.45;

/// The most characters of a tool's name on the card.
const NAME_CHARS: usize = 60;

/// The card standing.
pub(crate) struct Card {
    /// Its tool, and that tool's icon.
    id: &'static str,
    icon: Option<&'static str>,
    /// Its tool could not start: the words are why.
    refused: bool,
    /// The name and, on the lines after it, the words; how many lines those take.
    text: String,
    lines: u8,
    /// Its middle in the room, and its right, up and out (toward the head).
    at: [f64; 3],
    axes: [[f64; 3]; 3],
    /// When it stood up, and when its tool last ran (the frame's time).
    since: f64,
    ran: f64,
    /// Whether each hand's ray was on it last frame, left first, and each hand's Select, as the
    /// card reads it for itself.
    on: [bool; 2],
    select: [Button; 2],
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

/// A size read live, held to a range; `stock` where it is no number.
fn held(value: f64, stock: f64, least: f64, most: f64) -> f64 {
    if value.is_finite() { value.clamp(least, most) } else { stock }
}

/// How wide and how tall a card with `lines` lines of words is (metres).
fn size(lines: u8) -> [f64; 2] {
    let wide = held(solidcraft_vr::tune!(CARD_WIDTH), CARD_WIDTH, 0.05, 1.0);
    let [w, h] = sign::Look::ToolCard { lines }.size().map(f64::from);
    [wide, wide * h / w]
}

impl Card {
    /// The card of the tool `entry` (as it was when it was called) with `help` on what it does,
    /// over the tool arc's `row` (the middle of it), facing `head`, at the frame's time `now`.
    /// `None` with the card switched off, or where it can face nothing (the head straight over it).
    pub(crate) fn open(entry: &ToolEntry, help: &str, row: [f64; 3], head: [f64; 3], now: f64) -> Option<Card> {
        if !(solidcraft_vr::tune!(CARD_SHOWS) > 0.5) || !row.iter().chain(&head).all(|v| v.is_finite()) {
            return None;
        }
        let out = unit([0, 1, 2].map(|k| head[k] - row[k]))?;
        let right = unit(cross([0.0, 1.0, 0.0], out))?;
        let up = unit(cross(out, right))?;
        let words = if entry.enabled { help } else { entry.why.as_deref().unwrap_or(help) };
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        let name: String = entry.label.chars().filter(|c| !c.is_control()).take(NAME_CHARS).collect();
        let lines = sign::card_lines(&words);
        // Up its own plane, which holds the row's middle too: a ray through that middle meets the
        // plane there and nowhere else, so whichever way it goes it is not on the card.
        let lift = held(solidcraft_vr::tune!(CARD_LIFT), CARD_LIFT, 0.0, 0.5) + size(lines)[1] * 0.5;
        let at = [0, 1, 2].map(|k| row[k] + up[k] * lift);
        Some(Card {
            id: entry.id,
            icon: entry.icon,
            refused: !entry.enabled,
            text: format!("{name}\n{words}"),
            lines,
            at,
            axes: [right, up, out],
            since: now,
            ran: now,
            on: [false; 2],
            // A Select held as it opens is no press.
            select: [Button { down: true, ..Button::default() }; 2],
        })
    }

    /// Whether it still stands at the frame's time `now`: while its tool runs, and for
    /// [`CARD_STAYS`] after.
    pub(crate) fn stands(&mut self, app: &SolveApp, now: f64) -> bool {
        if !self.refused && vr_tools::active_tool(app) == Some(self.id) {
            self.ran = now;
        }
        now - self.ran <= held(solidcraft_vr::tune!(CARD_STAYS), CARD_STAYS, 0.0, 120.0)
    }

    /// Whether hand `i`'s Select, as far down as `value` (0 to 1) this frame, closes it: pressed
    /// with its ray not on the card. The press is never the card's: on it or off it, it is a press
    /// of what the ray is on behind it. (The card follows the button itself: the frame's own copy
    /// is read let go wherever something else has taken the press.)
    pub(crate) fn closes(&mut self, i: usize, value: f32) -> bool {
        let on = self.on.get(i).copied().unwrap_or(false);
        let Some(select) = self.select.get_mut(i) else { return false };
        *select = select.next(value);
        select.pressed && !on
    }

    /// How wide and how tall it is (metres).
    fn size(&self) -> [f64; 2] {
        size(self.lines)
    }

    /// How far along the ray from `from` the way `dir` (of length 1) the card is, where the ray is
    /// on it.
    pub(crate) fn hit(&self, from: [f64; 3], dir: [f64; 3]) -> Option<f64> {
        let [right, up, out] = self.axes;
        let away = [0, 1, 2].map(|k| self.at[k] - from[k]);
        // From its front only.
        let toward = dot(dir, out);
        if toward >= -1e-6 {
            return None;
        }
        let t = dot(away, out) / toward;
        let across = [0, 1, 2].map(|k| from[k] + dir[k] * t - self.at[k]);
        let [wide, tall] = self.size();
        (t.is_finite() && t > 0.0 && dot(across, right).abs() <= wide * 0.5 && dot(across, up).abs() <= tall * 0.5).then_some(t)
    }

    /// Which hands' rays are on it, for the next frame's presses ([`Card::closes`]) and for nothing
    /// else: no ray stops at it.
    pub(crate) fn hovered(&mut self, on: [bool; 2]) {
        self.on = on;
    }

    /// Its board.
    pub(crate) fn board(&self) -> Board {
        let t = solidcraft_theme::Tokens::get();
        let [right, up, _] = self.axes;
        Board {
            text: self.text.clone(),
            at: self.at,
            height: Some(self.size()[1]),
            factor: 1.0,
            look: sign::Look::ToolCard { lines: self.lines },
            fill: t.nav_tip,
            ink: t.nav_tip_ink,
            bend: None,
            axes: Some([right, up]),
        }
    }

    /// Its 3D icon at the frame's time `now`, over the middle of its top edge; `None` where the
    /// tool has none.
    pub(crate) fn icon(&self, icons: &arc_icons::Loaded, now: f64) -> Option<arc_icons::Draw> {
        let icon = icons.tool(self.id, self.icon)?;
        let side = held(solidcraft_vr::tune!(CARD_ICON), CARD_ICON, 0.005, 0.5);
        let lift = held(solidcraft_vr::tune!(CARD_ICON_LIFT), CARD_ICON_LIFT, -0.2, 0.5);
        let over = self.size()[1] * 0.5 + lift + side * 0.5;
        let at = [0, 1, 2].map(|k| self.at[k] + self.axes[1][k] * over);
        let yaw = SWING * (std::f64::consts::TAU * (now - self.since) / SWING_SECONDS).sin();
        let world = icon_models::placement(at, self.axes, side, yaw)?;
        let opacity = if self.refused { REFUSED_ICON } else { 1.0 };
        let tint = self.icon.map_or(arc_icons::NO_TINT, arc_icons::tint_of);
        Some(arc_icons::Draw { icon, world, opacity, glow: 0.0, alpha: 1.0, tint })
    }

    /// The card for `vr.state`.
    pub(crate) fn json(&self) -> Value {
        json!({ "tool": self.id, "refused": self.refused, "text": self.text, "at": self.at, "on": self.on })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The middle of the row the card stands over, and the head.
    const ROW: [f64; 3] = [0.0, 1.2, -0.5];
    const HEAD: [f64; 3] = [0.0, 1.2, 0.0];

    fn card() -> Card {
        let entry = ToolEntry { id: "solid.box", icon: Some("box"), label: "Box".into(), enabled: true, why: None, pressed: false };
        Card::open(&entry, "Makes a box.", ROW, HEAD, 0.0).expect("a card")
    }

    /// A ray on the card's front finds it as far as it is; past its edge, or from behind, nothing.
    #[test]
    fn a_ray_is_on_the_card_or_off_it() {
        let card = card();
        let (ahead, up) = ([0.0, 0.0, -1.0], card.at[1]);
        assert!((card.hit([0.0, up, 0.0], ahead).unwrap() - 0.5).abs() < 1e-9);
        assert_eq!(card.hit([0.2, up, 0.0], ahead), None);
        assert_eq!(card.hit([0.0, up + 0.2, 0.0], ahead), None);
        assert_eq!(card.hit([0.0, up, -1.0], [0.0, 0.0, 1.0]), None);
        assert_eq!(card.hit([f64::NAN; 3], ahead), None);
    }

    /// The ray that held the arc goes through the middle of its row: whichever way it went, it is
    /// not on the card, whose lower edge is [`CARD_LIFT`] over that middle.
    #[test]
    fn the_card_stands_clear_of_the_ray_that_called_it() {
        let entry = ToolEntry { id: "solid.box", icon: None, label: "Box".into(), enabled: true, why: None, pressed: false };
        for head in [HEAD, [0.3, 1.6, -0.1], [-0.4, 1.9, -0.4], [0.1, 0.9, 0.2]] {
            let card = Card::open(&entry, "Makes a box of a length, a width and a height.", ROW, head, 0.0).expect("a card");
            let down = dot([0, 1, 2].map(|k| card.at[k] - ROW[k]), card.axes[1]) - card.size()[1] * 0.5;
            assert!((down - CARD_LIFT).abs() < 1e-9, "{down}");
            for x in -4..=4 {
                for y in -4..=4 {
                    let from = [f64::from(x) * 0.1, ROW[1] + f64::from(y) * 0.1, ROW[2] + 0.11];
                    let dir = unit([0, 1, 2].map(|k| ROW[k] - from[k])).expect("a way");
                    assert_eq!(card.hit(from, dir), None, "from {from:?}, the head at {head:?}");
                }
            }
        }
    }

    /// A Select pressed with the ray off the card closes it; one held since before it stood, or
    /// pressed with the ray on it, does not.
    #[test]
    fn a_press_off_the_card_closes_it() {
        let mut card = card();
        assert!(!card.closes(0, 1.0), "held since before the card");
        assert!(!card.closes(1, 0.0));
        card.hovered([false, true]);
        assert!(!card.closes(1, 1.0), "on it");
        card.hovered([false, false]);
        assert!(!card.closes(1, 1.0), "slid off it, still held");
        assert!(!card.closes(1, 0.0));
        assert!(card.closes(1, 1.0));
        assert!(!card.closes(7, 1.0), "no such hand");
    }
}
