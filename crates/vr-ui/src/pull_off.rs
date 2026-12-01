//! The "pull the headset off" gesture in the frame (docs/vr.md, "Passthrough";
//! `solidcraft_vr::pull_off`): it reads the right grip before anything else in `Vr::step` does,
//! shows or hides the real room through the `passthrough` preference (so it is kept, and
//! Preferences and the belt show it), and while it holds the grip the rest of the
//! frame reads that grip let go: it grabs neither the room nor a part.

use serde_json::{Value, json};
use solidcraft_ui_egui::SolveApp;
use solidcraft_vr::pull_off::{self, PullOff, Reach, State, Step};
use solidcraft_xr::input::{Button, Hand, HandInput, Pulse};
use solidcraft_xr::view::Eye;

use crate::{ACTIONS, ArcOpen, GRAB, Section, belt, holding_arc};

/// The gesture between frames, and what `vr.state` says of it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Gesture {
    pull_off: PullOff,
    /// How far the right grip was from the head last frame (metres), while both were tracked.
    distance: Option<f64>,
    /// The real room was wanted last frame (the `passthrough` preference).
    wanted: bool,
}

/// Whether the right hand holds something, as last frame left it: the model or the belt (its
/// Grab held), the section, the tool arc, or a press on the Browser's window.
pub(crate) fn right_holds(buttons: &[Button; ACTIONS], belt: &belt::Belt, section: Section, arc: Option<&ArcOpen>, window_pressed: bool) -> bool {
    let right = Hand::Right.index();
    buttons[GRAB].down
        || belt.held.as_ref().is_some_and(|h| h.hand == right)
        || section == Section::Held(right)
        || holding_arc(arc, right)
        || window_pressed
}

/// Vibrate the right controller with `pulse`, at the strength the settings give (`haptics`).
fn felt(session: &solidcraft_xr::Session, pulse: Pulse, haptics: f32) {
    session.pulse(Hand::Right, Pulse { amplitude: pulse.amplitude * haptics, ..pulse });
}

/// One frame of the gesture, before anything else reads the controllers: `holds`, the right hand
/// holds something ([`right_holds`]); `touches`, its grab sphere touches something. The pull
/// turns the real room on or off where the VR software can show it (this frame's
/// `vr_passthrough`), else only a tick says it was taken. Returns the hands as the rest of the
/// frame reads them: the right grip let go while the gesture holds it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn step(
    gesture: &mut Gesture,
    app: &mut SolveApp,
    session: &mut solidcraft_xr::Session,
    eyes: Option<&[Eye; 2]>,
    mut hands: [HandInput; 2],
    holds: bool,
    touches: bool,
    haptics: f32,
) -> [HandInput; 2] {
    let right = Hand::Right.index();
    let head = eyes.map(|[l, r]| [0, 1, 2].map(|k| (l.pose.position[k] + r.pose.position[k]) * 0.5));
    let hand = hands[right].grip.map(|p| p.position);
    let reach = Reach { squeeze: hands.map(|h| h.squeeze), hand, head, holds, touches };
    match gesture.pull_off.step(&reach) {
        Step::Armed => felt(session, pull_off::ARMED, haptics),
        Step::Pulled if app.services.vr_passthrough == Some(true) => {
            let on = !app.preferences.vr.passthrough;
            app.preferences.vr.passthrough = on;
            app.services.vr_passthrough = Some(session.set_passthrough(on));
            felt(session, pull_off::PULLED, haptics);
        }
        // No real room to show here: only a short tick says the gesture was taken.
        Step::Pulled => felt(session, Pulse::TICK, haptics),
        Step::Nothing | Step::GaveUp => {}
    }
    gesture.distance = hand.zip(head).map(|(h, e)| (0..3).map(|k| (h[k] - e[k]).powi(2)).sum::<f64>().sqrt()).filter(|d| d.is_finite());
    gesture.wanted = app.preferences.vr.passthrough;
    if gesture.pull_off.holds_grip() {
        hands[right].squeeze = 0.0;
    }
    hands
}

/// The real room for `vr.state`: how the VR software shows it (`none`: it cannot, or Meta's
/// passthrough failed this session), whether it is wanted (the preference) and shown.
pub(crate) fn passthrough_json(gesture: &Gesture, session: Option<&solidcraft_xr::Session>) -> Value {
    let how = session.map_or(solidcraft_xr::RealRoom::None, solidcraft_xr::Session::real_room);
    json!({
        "how": how.name(),
        "offered": how != solidcraft_xr::RealRoom::None,
        "wanted": gesture.wanted,
        "shown": session.is_some_and(solidcraft_xr::Session::passthrough),
    })
}

/// The gesture for `vr.state`: where it is, how far the right grip is from the head, and its
/// distances.
pub(crate) fn json(gesture: &Gesture) -> Value {
    let (state, from) = match gesture.pull_off.state() {
        State::Idle => ("idle", None),
        State::Armed { from } => ("armed", Some(from)),
        State::Spent => ("spent", None),
    };
    json!({
        "state": state,
        "armed_at_m": from,
        "distance_m": gesture.distance,
        "holds_grip": gesture.pull_off.holds_grip(),
        "reach_m": pull_off::REACH,
        "pull_m": pull_off::PULL,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The right hand holds something while its Grab is held (the model, the belt), the section
    /// is at its tip or its window press is down; the left hand's section is not the right's.
    #[test]
    fn the_right_hand_holds_what_it_grabbed_or_carries() {
        let belt = belt::Belt::default();
        let free: [Button; ACTIONS] = Default::default();
        assert!(!right_holds(&free, &belt, Section::Off, None, false));
        let mut grabbing = free;
        grabbing[GRAB].down = true;
        assert!(right_holds(&grabbing, &belt, Section::Off, None, false));
        assert!(right_holds(&free, &belt, Section::Held(Hand::Right.index()), None, false));
        assert!(!right_holds(&free, &belt, Section::Held(Hand::Left.index()), None, false));
        assert!(right_holds(&free, &belt, Section::Off, None, true), "a press on the window");
    }

    /// `vr.state` without a session: nothing offered or shown, the gesture idle with its
    /// distances.
    #[test]
    fn the_state_without_a_session_offers_nothing() {
        let gesture = Gesture::default();
        let room = passthrough_json(&gesture, None);
        assert_eq!(room["how"], "none");
        assert_eq!((room["offered"].as_bool(), room["shown"].as_bool()), (Some(false), Some(false)));
        let state = json(&gesture);
        assert_eq!(state["state"], "idle");
        assert_eq!((state["reach_m"].as_f64(), state["pull_m"].as_f64()), (Some(0.30), Some(0.12)));
    }
}
