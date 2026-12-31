//! The tool arc opening on a microphone alone (docs/vr-fork-changes.md, "The arc opens on the
//! microphone"): where the arc would listen for a tool's name (`tool_call`), the button's press shows
//! one thing, a microphone in the arc's middle, lit while it listens, with the words under it as
//! they are heard. The hand moving left or right off it brings the row up round it
//! (`ToolArc::open_on_mic`), and it stays the row's middle item: it listens only while the hand is
//! on it.
//!
//! Here: when the arc opens so, and how the microphone and the words under it look. The frame
//! (`Vr::step`) opens the arc, the microphone and what they start.

use solidcraft_vr::icon_models;
use solidcraft_vr::tool_arc::{CARD_SIZE, Card, ToolArc};

use crate::{Board, arc_icons, grab_sphere, sign, tool_call};

/// Whether the arc opens on its microphone (over 0.5); else on a tool with the whole row, as it does
/// with no speech, and listens for as long as it is held.
pub(crate) const MIC_FIRST: f64 = 1.0;

/// The 3D model's id.
const MODEL: &str = "microphone";

/// How strongly it is outlined while it listens, with nothing heard (0 to 1): the rest is the
/// voice's level.
const GLOW_LEAST: f32 = 0.35;

/// How opaque the flat microphone is while it does not listen (percent), where there is no model.
const FLAT_DARK: u8 = 45;

/// How far under the microphone the words' top edge is (metres).
const WORDS_GAP: f64 = 0.012;

/// Whether the arc hand `hand` opens starts on the microphone: the right hand's, whose arc listens,
/// where a tool's name can be heard at all (`speech`: it is on and there is a recogniser).
pub(crate) fn first(hand: usize, speech: bool) -> bool {
    hand == grab_sphere::HAND && speech && tool_call::ToolCall::on() && solidcraft_vr::tune!(MIC_FIRST) > 0.5
}

/// Whether the open arc may listen where its hand is: on its microphone, or anywhere along an arc
/// that opened without one.
pub(crate) fn listens(arc: &ToolArc) -> bool {
    !arc.has_mic() || arc.on_mic()
}

/// The microphone's 3D icon at its `card`: in the accent and outlined by the voice's `level` (0 to
/// 1) while it listens, dark otherwise (`None`). `None` where the set has no model.
pub(crate) fn model(card: &Card, icons: &arc_icons::Loaded, level: Option<f64>) -> Option<arc_icons::Draw> {
    let icon = icons.of(MODEL)?;
    let world = icon_models::placement(card.at, card.axes, CARD_SIZE * card.scale, 0.0)?;
    let (glow, tint) = match level {
        Some(level) => (GLOW_LEAST + (1.0 - GLOW_LEAST) * level.clamp(0.0, 1.0) as f32, arc_icons::NO_TINT),
        None => {
            // The accent does not count for the neutral roles.
            let dark = arc_icons::colours(&solidcraft_theme::Tokens::get(), egui::Color32::BLACK)[icon_models::Role::Dark.index()];
            (0.0, dark)
        }
    };
    Some(arc_icons::Draw { icon, world, opacity: 1.0, glow, alpha: 1.0, tint })
}

/// The flat microphone at its `card`, for where there is no model: its bars lit as far as the
/// voice's `level` while it listens, faint otherwise.
pub(crate) fn flat(card: &Card, level: Option<f64>) -> Board {
    let t = solidcraft_theme::Tokens::get();
    let bars = level.map_or(0, |level| (level.clamp(0.0, 1.0) * f64::from(sign::ROW_MIC_LEVELS)).round() as u8);
    Board {
        text: String::new(),
        at: card.at,
        height: Some(CARD_SIZE * card.scale / sign::ARC_ICON_SHARE),
        factor: 1.0,
        look: sign::Look::RowMic { level: bars, fade: if level.is_some() { 100 } else { FLAT_DARK }, lighten: 0 },
        fill: t.nav_tip,
        ink: t.nav_tip_ink,
        bend: None,
        axes: Some([card.axes[0], card.axes[1]]),
    }
}

/// How far under the microphone's middle the middle of a line `height` tall stands (metres): clear
/// of the microphone as big as it is under the hand.
pub(crate) fn words_down(height: f64) -> f64 {
    CARD_SIZE * 0.6 + WORDS_GAP + height * 0.5
}
