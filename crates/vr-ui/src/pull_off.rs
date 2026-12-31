//! The "pull the headset off" gesture in the frame (docs/vr.md, "Passthrough";
//! `solidcraft_vr::pull_off`): it reads each hand's button before anything else in `Vr::step`
//! does, shows or hides the real room through the `passthrough` preference (so it is kept, and
//! Preferences and the belt show it), and while it holds a button the rest of the frame reads
//! that button let go: it grabs neither the room nor a part.
//!
//! It also keeps the little headset (`solidcraft_vr::headset_mini`): a small model in front of
//! the user with the gesture's area on it and a dot where each hand is, shown while the settings
//! menu is on the gesture's own settings (`context_menu::Context::Headset`) or the model is set
//! to stay, so the area can be seen, tried and set.

use serde_json::{Value, json};
use solidcraft_ui_egui::SolveApp;
use solidcraft_vr::headset_mini::{self, HandShown, Shown, Stand};
use solidcraft_vr::marks;
use solidcraft_vr::pull_off::{self, Did, HandReach, Head, Press, PullOff, Reach, Zone};
use solidcraft_xr::input::{Button, Hand, HandInput, PRESS, Pulse};
use solidcraft_xr::view::Eye;

use crate::{ACTIONS, ArcOpen, GRAB, Section, belt, holding_arc};

/// How long the little headset's areas stay lit after the room changed (seconds).
const FLASH_SECONDS: f64 = 0.45;

/// The gesture between frames, and what `vr.state` says of it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Gesture {
    pull_off: PullOff,
    /// How far each hand was from the middle of its area last frame (metres), left first: none
    /// while it or the head is not tracked, and for a hand with no area.
    away: [Option<f64>; 2],
    /// The real room was wanted last frame (the `passthrough` preference).
    wanted: bool,
    /// Which button takes hold, and whether the left hand has an area too, as last read.
    press: Press,
    both: bool,
    /// The head and what the little headset shows round it, as the last frame read them; none
    /// while the head is not tracked.
    seen: Option<(Head, Shown)>,
    /// Where the little headset stands, and when it was last drawn (seconds; none: put away).
    stand: Stand,
    stood: Option<f64>,
    /// When the gesture last counted (seconds).
    pulled_at: Option<f64>,
}

/// Whether hand `i` holds something, as last frame left it: the model or the belt (its Grab
/// held), the section, the tool arc, or a press on a window (`window_pressed`).
pub(crate) fn hand_holds(i: usize, buttons: &[Button; ACTIONS], belt: &belt::Belt, section: Section, arc: Option<&ArcOpen>, window_pressed: bool) -> bool {
    buttons[GRAB].down || belt.held.as_ref().is_some_and(|h| h.hand == i) || section == Section::Held(i) || holding_arc(arc, i) || window_pressed
}

/// Vibrate `hand`'s controller with `pulse`, at the strength the settings give (`haptics`).
fn felt(session: &solidcraft_xr::Session, hand: Hand, pulse: Pulse, haptics: f32) {
    session.pulse(hand, Pulse { amplitude: pulse.amplitude * haptics, ..pulse });
}

impl Gesture {
    /// One frame of the gesture with the head at `head`: `holds`, each hand holds something
    /// ([`hand_holds`]); `touches`, its grab sphere touches something (left first). What it did,
    /// with `hands` left as the rest of the frame reads them: a button the gesture holds let go.
    fn read(&mut self, head: Option<Head>, hands: &mut [HandInput; 2], holds: [bool; 2], touches: [bool; 2]) -> Did {
        let zone = Zone::tuned();
        let press = Press::tuned();
        let both = pull_off::both_hands();
        // The right hand always has its area; the left its mirror image where both take part.
        let area = [both, true];
        let at = [0, 1].map(|i| head.zip(hands[i].grip).map(|(head, grip)| head.local(grip.position)).filter(|at| at.iter().all(|v| v.is_finite())));
        let away = [0, 1].map(|i| at[i].filter(|_| area[i]).map(|at| zone.away(i, at)));
        let reach = Reach {
            hands: [0, 1].map(|i| HandReach {
                press: press.of(hands[i].squeeze, hands[i].trigger),
                grip: hands[i].squeeze,
                away: away[i],
                holds: holds[i],
                touches: touches[i],
            }),
            radius: zone.radius,
            pull: zone.pull,
        };
        let did = self.pull_off.step(&reach);
        for (i, hand) in hands.iter_mut().enumerate() {
            if self.pull_off.holds_button(i) {
                if press.grip() {
                    hand.squeeze = 0.0;
                }
                if press.trigger() {
                    hand.trigger = 0.0;
                }
            }
        }
        (self.away, self.press, self.both) = (away, press, both);
        self.seen = head.map(|head| {
            let hands = [0, 1].map(|i| HandShown {
                area: area[i],
                at: at[i],
                inside: area[i] && self.pull_off.inside(i),
                state: self.pull_off.state(i),
                pressed: reach.hands[i].press >= PRESS,
            });
            (head, Shown { zone, hands, flash: 0.0 })
        });
        did
    }

    /// Whether the right hand is in its area, as the last frame found it: the settings menu
    /// opened then is the gesture's (`context_menu::Around::at_head`).
    pub(crate) fn at_head(&self) -> bool {
        self.pull_off.inside(Hand::Right.index())
    }
}

/// One frame of the gesture at `now` (seconds), before anything else reads the controllers:
/// `holds`, each hand holds something ([`hand_holds`]); `touches`, its grab sphere touches
/// something (left first). The pull turns the real room on or off where the VR software can show
/// it (this frame's `vr_passthrough`), else only a tick says it was taken. Returns the hands as
/// the rest of the frame reads them: a button the gesture holds let go.
#[allow(clippy::too_many_arguments)]
pub(crate) fn step(
    gesture: &mut Gesture,
    app: &mut SolveApp,
    session: &mut solidcraft_xr::Session,
    eyes: Option<&[Eye; 2]>,
    mut hands: [HandInput; 2],
    holds: [bool; 2],
    touches: [bool; 2],
    haptics: f32,
    now: f64,
) -> [HandInput; 2] {
    let head = eyes.and_then(|[left, right]| Head::of(&left.pose, &right.pose));
    let did = gesture.read(head, &mut hands, holds, touches);
    let feel = pull_off::feel_zone();
    for hand in Hand::BOTH {
        let i = hand.index();
        if did.armed[i] {
            felt(session, hand, pull_off::ARMED, haptics);
        } else if did.entered[i] && feel {
            felt(session, hand, pull_off::ENTERED, haptics);
        }
        if did.pulled == Some(i) {
            if app.services.vr_passthrough == Some(true) {
                let on = !app.preferences.vr.passthrough;
                app.preferences.vr.passthrough = on;
                app.services.vr_passthrough = Some(session.set_passthrough(on));
                felt(session, hand, pull_off::PULLED, haptics);
            } else {
                // No real room to show here: only a short tick says the gesture was taken.
                felt(session, hand, Pulse::TICK, haptics);
            }
            gesture.pulled_at = Some(now);
        }
    }
    gesture.wanted = app.preferences.vr.passthrough;
    hands
}

/// The little headset's colours: its own paint, lit in the VR `accent`.
pub(crate) fn colours(accent: egui::Color32) -> headset_mini::Colours {
    let lit = egui::Rgba::from(accent.to_opaque());
    headset_mini::Colours { lit: [lit.r(), lit.g(), lit.b()], ..headset_mini::Colours::PLAIN }
}

/// The little headset's triangles for this frame at `now` (seconds), the solid ones first, and
/// how many those are: while it `shows` and the head is tracked, standing in front of the head
/// (`headset_mini::Stand`) with what the gesture last read. Nothing otherwise, and it is then put
/// in front of the head at once the next time it shows.
pub(crate) fn mini(gesture: &mut Gesture, shows: bool, colours: &headset_mini::Colours, now: f64) -> (Vec<marks::Vertex>, usize) {
    let Some((head, mut shown)) = gesture.seen.filter(|_| shows) else {
        gesture.stand.forget();
        gesture.stood = None;
        return (Vec::new(), 0);
    };
    let dt = gesture.stood.map_or(0.0, |before| (now - before).clamp(0.0, 0.1));
    gesture.stood = Some(now);
    let stand = gesture.stand.step(&head, dt);
    shown.flash = gesture.pulled_at.map_or(0.0, |at| (1.0 - (now - at) / FLASH_SECONDS).clamp(0.0, 1.0));
    headset_mini::vertices(&head, stand, headset_mini::size(), &shown, colours)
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

/// The gesture for `vr.state`: its button, its area as it is set, where each hand's gesture is
/// (left first) and how far the hand is from the middle of its area, and whether the little
/// headset shows.
pub(crate) fn json(gesture: &Gesture) -> Value {
    let zone = Zone::tuned();
    let hands: Vec<Value> = [0, 1]
        .map(|i| {
            json!({
                "state": gesture.pull_off.state(i).name(),
                "inside": gesture.pull_off.inside(i),
                "away_m": gesture.away[i],
                "holds_button": gesture.pull_off.holds_button(i),
            })
        })
        .into();
    json!({
        "button": gesture.press.name(),
        "both_hands": gesture.both,
        "area": {
            "side_m": zone.side,
            "up_m": zone.up,
            "forward_m": zone.forward,
            "radius_m": zone.radius,
            "pull_m": zone.pull,
        },
        "hands": hands,
        "little_headset": gesture.stood.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_xr::view::Pose;

    /// A head at eye height at the room's origin, looking down −Z.
    const HEAD: Head = Head { at: [0.0, 1.6, 0.0], axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] };

    /// A hand at `at` in the room with its grip at `squeeze`.
    fn hand(at: [f64; 3], squeeze: f32) -> HandInput {
        HandInput { grip: Some(Pose { position: at, orientation: [0.0, 0.0, 0.0, 1.0] }), squeeze, ..HandInput::NONE }
    }

    /// The middle of `i`'s area in the room, for [`HEAD`].
    fn area(i: usize) -> [f64; 3] {
        HEAD.room(Zone::DEFAULT.middle(i))
    }

    /// A hand holds what it grabbed or carries: the model or the belt while its Grab is held, the
    /// section at its tip, a press on a window; the other hand's section is not its own.
    #[test]
    fn a_hand_holds_what_it_grabbed_or_carries() {
        let belt = belt::Belt::default();
        let free: [Button; ACTIONS] = Default::default();
        let (left, right) = (Hand::Left.index(), Hand::Right.index());
        assert!(!hand_holds(right, &free, &belt, Section::Off, None, false));
        let mut grabbing = free;
        grabbing[GRAB].down = true;
        assert!(hand_holds(right, &grabbing, &belt, Section::Off, None, false));
        assert!(hand_holds(right, &free, &belt, Section::Held(right), None, false));
        assert!(!hand_holds(right, &free, &belt, Section::Held(left), None, false));
        assert!(hand_holds(left, &free, &belt, Section::Held(left), None, false));
        assert!(hand_holds(right, &free, &belt, Section::Off, None, true), "a press on the window");
    }

    /// The right grip going on in its area beside the head arms the gesture and reads let go to
    /// the rest of the frame; pulled out past the area and the pull it counts, and the grip is
    /// still the gesture's until it is let go. The left hand does the same on its own side.
    #[test]
    fn a_grip_in_its_area_is_the_gestures_until_let_go() {
        for i in [Hand::Right.index(), Hand::Left.index()] {
            let mut gesture = Gesture::default();
            let other = hand([0.0, 1.0, -0.3], 0.0);
            let frame = |at: [f64; 3], squeeze: f32| {
                let mut hands = [other; 2];
                hands[i] = hand(at, squeeze);
                hands
            };
            let inside = area(i);
            let mut hands = frame(inside, 0.0);
            let did = gesture.read(Some(HEAD), &mut hands, [false; 2], [false; 2]);
            assert!(did.entered[i] && did.armed == [false; 2], "{did:?}");
            let mut hands = frame(inside, 1.0);
            assert!(gesture.read(Some(HEAD), &mut hands, [false; 2], [false; 2]).armed[i]);
            assert_eq!(hands[i].squeeze, 0.0, "the grip grabs nothing while the gesture has it");
            // Pulled straight forward, out past the area's radius and the pull.
            let out = [inside[0], inside[1], inside[2] - Zone::DEFAULT.outer() - 0.01];
            let mut hands = frame(out, 1.0);
            assert_eq!(gesture.read(Some(HEAD), &mut hands, [false; 2], [false; 2]).pulled, Some(i));
            assert_eq!(hands[i].squeeze, 0.0);
            let mut hands = frame(out, 1.0);
            assert_eq!(gesture.read(Some(HEAD), &mut hands, [false; 2], [false; 2]), Did::default());
            assert_eq!(hands[i].squeeze, 0.0, "held on: still the gesture's");
            let mut hands = frame(out, 0.0);
            gesture.read(Some(HEAD), &mut hands, [false; 2], [false; 2]);
            let mut hands = frame(out, 1.0);
            gesture.read(Some(HEAD), &mut hands, [false; 2], [false; 2]);
            assert_eq!(hands[i].squeeze, 1.0, "let go and pressed outside the area: a grab as ever");
        }
    }

    /// A hand that holds something, or whose head is not tracked, arms nothing and keeps its grip.
    #[test]
    fn a_hand_that_holds_something_keeps_its_grip() {
        let right = Hand::Right.index();
        for (head, holds) in [(Some(HEAD), true), (None, false)] {
            let mut gesture = Gesture::default();
            let mut hands = [HandInput::NONE, hand(area(right), 1.0)];
            let did = gesture.read(head, &mut hands, [false, holds], [false; 2]);
            assert_eq!(did, Did::default());
            assert_eq!(hands[right].squeeze, 1.0);
        }
    }

    /// The little headset shows only while it is asked for and the head is tracked: the headset,
    /// a dot for each tracked hand and each hand's area; put away, it is in front of the head at
    /// once the next time.
    #[test]
    fn the_little_headset_shows_while_asked_for() {
        let mut gesture = Gesture::default();
        let paint = colours(egui::Color32::from_rgb(200, 80, 20));
        assert_eq!(mini(&mut gesture, true, &paint, 1.0), (Vec::new(), 0), "no head read yet");
        let mut hands = [HandInput::NONE, hand(area(1), 0.0)];
        gesture.read(Some(HEAD), &mut hands, [false; 2], [false; 2]);
        assert_eq!(mini(&mut gesture, false, &paint, 1.0), (Vec::new(), 0), "not asked for");
        assert_eq!(json(&gesture)["little_headset"], false);
        let (all, solid) = mini(&mut gesture, true, &paint, 1.0);
        assert!(solid > 0 && all.len() > solid && all.len() <= headset_mini::MAX_VERTICES);
        assert_eq!(json(&gesture)["little_headset"], true);
        // The right hand is in its area: the area is lit in the accent.
        let lit = egui::Rgba::from(egui::Color32::from_rgb(200, 80, 20));
        assert!(all[solid..].iter().any(|v| (v.colour[0] - lit.r()).abs() < 1e-6 && (v.colour[1] - lit.g()).abs() < 1e-6));
        mini(&mut gesture, false, &paint, 1.1);
        assert_eq!(json(&gesture)["little_headset"], false);
    }

    /// `vr.state` without a session: nothing offered or shown, both hands' gestures idle, and the
    /// area as it is set.
    #[test]
    fn the_state_without_a_session_offers_nothing() {
        let gesture = Gesture::default();
        let room = passthrough_json(&gesture, None);
        assert_eq!(room["how"], "none");
        assert_eq!((room["offered"].as_bool(), room["shown"].as_bool()), (Some(false), Some(false)));
        let state = json(&gesture);
        assert_eq!(state["button"], "grip");
        assert_eq!(state["hands"].as_array().map(Vec::len), Some(2));
        assert_eq!(state["hands"][1]["state"], "idle");
        assert_eq!((state["area"]["radius_m"].as_f64(), state["area"]["pull_m"].as_f64()), (Some(solidcraft_vr::pull_off::ZONE_RADIUS), Some(solidcraft_vr::pull_off::PULL)));
    }
}
