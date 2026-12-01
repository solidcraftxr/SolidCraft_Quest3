//! The controllers' inputs as the Controller inputs view shows them (`vr_inputs`, in the Options
//! window) and `vr.state` reports them: every button, touch and nearness sensor of each hand's
//! controller with its reading, from what the frame read ([`HandInput`]), the interaction profile
//! the runtime bound and the sensor extensions the session has.

use serde_json::{Value, json};
use solidcraft_ui_egui::vr_inputs::{Inputs, Kind, Reading, Row};
use solidcraft_xr::input::{Control, Hand, HandInput, Offered};

/// One row of the view: its name for each hand (left, right: the face buttons are X and Y on the
/// left, A and B on the right), its kind and the control it reads.
type Line = ([&'static str; 2], Kind, Control);

/// The rows in the order the view lists them: the trigger and its sensors, the grip, the stick,
/// the face buttons, the thumb rest and the thumb, the menu button.
const LINES: [Line; 17] = [
    (["vr.inputs_trigger"; 2], Kind::Value, Control::Trigger),
    (["vr.inputs_trigger_touch"; 2], Kind::Touch, Control::TriggerTouch),
    (["vr.inputs_trigger_near"; 2], Kind::Near, Control::TriggerNear),
    (["vr.inputs_trigger_force"; 2], Kind::Value, Control::TriggerForce),
    (["vr.inputs_trigger_curl"; 2], Kind::Value, Control::TriggerCurl),
    (["vr.inputs_trigger_slide"; 2], Kind::Value, Control::TriggerSlide),
    (["vr.inputs_grip"; 2], Kind::Value, Control::Squeeze),
    (["vr.inputs_stick"; 2], Kind::Stick, Control::Stick),
    (["vr.inputs_stick_click"; 2], Kind::Click, Control::StickClick),
    (["vr.inputs_stick_touch"; 2], Kind::Touch, Control::StickTouch),
    (["vr.inputs_x", "vr.inputs_a"], Kind::Click, Control::Primary),
    (["vr.inputs_x_touch", "vr.inputs_a_touch"], Kind::Touch, Control::PrimaryTouch),
    (["vr.inputs_y", "vr.inputs_b"], Kind::Click, Control::Secondary),
    (["vr.inputs_y_touch", "vr.inputs_b_touch"], Kind::Touch, Control::SecondaryTouch),
    (["vr.inputs_thumbrest_touch"; 2], Kind::Touch, Control::ThumbrestTouch),
    (["vr.inputs_thumb_near"; 2], Kind::Near, Control::ThumbNear),
    (["vr.inputs_menu"; 2], Kind::Click, Control::Menu),
];

/// What `control` reads on `input`'s controller ([`Reading`]): not offered where the runtime
/// binds no input to it on that hand.
fn reading(input: &HandInput, control: Control) -> Reading {
    let sensors = &input.sensors;
    if !sensors.offers(control) {
        return Reading::NotOffered;
    }
    let on = |b: bool| if b { Reading::On } else { Reading::Off };
    match control {
        Control::Trigger => Reading::Amount(input.trigger),
        Control::Squeeze => Reading::Amount(input.squeeze),
        Control::Stick => Reading::Stick(input.stick),
        Control::StickClick => on(input.stick_click),
        Control::Primary => on(input.primary),
        Control::Secondary => on(input.secondary),
        Control::Menu => on(input.menu),
        c => match sensors.amount(c) {
            Some(v) => Reading::Amount(v),
            None => on(sensors.is_on(c)),
        },
    }
}

/// Hand `hand`'s rows from what its controller reads (`input`).
pub fn rows(hand: Hand, input: &HandInput) -> Vec<Row> {
    LINES
        .iter()
        .map(|(names, kind, control)| Row {
            name: names.get(hand.index()).copied().unwrap_or_default(),
            kind: *kind,
            reading: reading(input, *control),
        })
        .collect()
}

/// Both hands' inputs for the view: `hands` as the frame read them, `profiles` each hand's
/// interaction profile (left first) and `offered` the session's input extensions.
pub fn inputs(hands: &[HandInput; 2], profiles: &[Option<String>; 2], offered: Offered) -> Inputs {
    Inputs {
        profiles: profiles.clone(),
        touch_plus: offered.touch_plus,
        touch_proximity: offered.touch_proximity,
        hands: [rows(Hand::Left, &hands[0]), rows(Hand::Right, &hands[1])],
    }
}

/// One hand's sensors for `vr.state` (`hands.<hand>.sensors`): the controls the runtime binds on
/// it (`offered`, by their action names), each touch and nearness sensor's state (`touch`,
/// `near`; `null` where not offered) and the trigger's force, curl and slide (`null` where not
/// offered).
pub fn json(input: &HandInput) -> Value {
    let s = &input.sensors;
    let offered: Vec<&str> = Control::ALL.iter().filter(|c| s.offers(**c)).map(|c| c.name()).collect();
    let state = |c: Control| if s.offers(c) { json!(s.is_on(c)) } else { Value::Null };
    let amount = |c: Control| if s.offers(c) { json!(s.amount(c)) } else { Value::Null };
    json!({
        "offered": offered,
        "touch": {
            "primary": state(Control::PrimaryTouch),
            "secondary": state(Control::SecondaryTouch),
            "stick": state(Control::StickTouch),
            "trigger": state(Control::TriggerTouch),
            "thumbrest": state(Control::ThumbrestTouch),
        },
        "near": {"trigger": state(Control::TriggerNear), "thumb": state(Control::ThumbNear)},
        "trigger_force": amount(Control::TriggerForce),
        "trigger_curl": amount(Control::TriggerCurl),
        "trigger_slide": amount(Control::TriggerSlide),
    })
}

/// The session's side for `vr.state` (`controller_inputs`): each hand's interaction profile and
/// the sensor extensions it has.
pub fn session_json(profiles: &[Option<String>; 2], offered: Offered) -> Value {
    json!({
        "profiles": {"left": profiles[0], "right": profiles[1]},
        "touch_controller_plus": offered.touch_plus,
        "touch_controller_proximity": offered.touch_proximity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_xr::input::Sensors;

    /// A Touch Plus controller on the right: everything offered but the menu button (the left's),
    /// the trigger touched and half curled, the B button touched, A pressed.
    fn plus_right() -> HandInput {
        let offered = Control::ALL.iter().filter(|c| **c != Control::Menu && **c != Control::Haptic).fold(0, |b, c| b | c.bit());
        let on = Control::TriggerTouch.bit() | Control::SecondaryTouch.bit();
        HandInput { trigger: 0.25, stick: [0.0, -1.0], primary: true, sensors: Sensors::new(offered, on, [0.0, 0.5, 0.75]), ..HandInput::NONE }
    }

    /// Each hand has every row in the view's order, its face buttons by their names on that hand;
    /// each row reads its control, and one the runtime binds nothing to reads as not offered.
    #[test]
    fn each_hand_has_every_row_with_its_reading() {
        let right = rows(Hand::Right, &plus_right());
        assert_eq!(right.len(), LINES.len());
        let find = |rows: &[Row], name: &str| rows.iter().find(|r| r.name == name).map(|r| r.reading);
        assert_eq!(find(&right, "vr.inputs_trigger"), Some(Reading::Amount(0.25)));
        assert_eq!(find(&right, "vr.inputs_trigger_touch"), Some(Reading::On));
        assert_eq!(find(&right, "vr.inputs_trigger_near"), Some(Reading::Off));
        assert_eq!(find(&right, "vr.inputs_trigger_curl"), Some(Reading::Amount(0.5)));
        assert_eq!(find(&right, "vr.inputs_trigger_slide"), Some(Reading::Amount(0.75)));
        assert_eq!(find(&right, "vr.inputs_stick"), Some(Reading::Stick([0.0, -1.0])));
        assert_eq!(find(&right, "vr.inputs_a"), Some(Reading::On));
        assert_eq!(find(&right, "vr.inputs_b_touch"), Some(Reading::On));
        assert_eq!(find(&right, "vr.inputs_menu"), Some(Reading::NotOffered), "the right controller has no menu button for apps");
        assert_eq!(find(&right, "vr.inputs_x"), None, "X is the left's");
        let left = rows(Hand::Left, &HandInput::NONE);
        assert!(left.iter().all(|r| r.reading == Reading::NotOffered), "no controller: nothing offered");
        assert!(left.iter().any(|r| r.name == "vr.inputs_x") && left.iter().any(|r| r.name == "vr.inputs_y_touch"));
        // The kinds: a click, a touch, a nearness, a value, the stick.
        assert!(LINES.iter().all(|(_, kind, c)| match kind {
            Kind::Touch | Kind::Near => Control::TOUCHES.contains(c),
            Kind::Stick => *c == Control::Stick,
            Kind::Click => matches!(c, Control::StickClick | Control::Primary | Control::Secondary | Control::Menu),
            Kind::Value => matches!(c, Control::Trigger | Control::Squeeze) || Control::AMOUNTS.contains(c),
        }));
        let shown: std::collections::HashSet<Control> = LINES.iter().map(|(_, _, c)| *c).collect();
        let missing: Vec<&Control> = Control::ALL.iter().filter(|c| !shown.contains(c)).collect();
        assert_eq!(missing, [&Control::Grip, &Control::Aim, &Control::Haptic], "every input but the poses and the vibration");
    }

    /// The view's inputs carry the profiles and the extensions; `vr.state`'s sensors name what is
    /// offered and read `null` for what is not.
    #[test]
    fn the_inputs_and_their_json_say_what_is_offered() {
        let profiles = [None, Some("/interaction_profiles/meta/touch_controller_plus".to_string())];
        let offered = Offered { touch_plus: true, ..Offered::NONE };
        let shown = inputs(&[HandInput::NONE, plus_right()], &profiles, offered);
        assert_eq!(shown.profiles, profiles);
        assert!(shown.touch_plus && !shown.touch_proximity);
        assert_eq!(shown.hands.map(|h| h.len()), [LINES.len(); 2]);
        let j = json(&plus_right());
        assert_eq!(j["touch"]["trigger"], json!(true));
        assert_eq!(j["touch"]["stick"], json!(false));
        assert_eq!(j["near"]["thumb"], json!(false));
        assert_eq!(j["trigger_slide"], json!(0.75));
        assert!(j["offered"].as_array().is_some_and(|a| a.contains(&json!("trigger_curl")) && !a.contains(&json!("menu"))));
        let none = json(&HandInput::NONE);
        assert_eq!((none["touch"]["trigger"].clone(), none["trigger_force"].clone()), (Value::Null, Value::Null));
        assert_eq!(none["offered"], json!([]));
        let s = session_json(&profiles, offered);
        assert_eq!(s["profiles"]["right"], json!("/interaction_profiles/meta/touch_controller_plus"));
        assert_eq!(s["profiles"]["left"], Value::Null);
        assert_eq!((s["touch_controller_plus"].clone(), s["touch_controller_proximity"].clone()), (json!(true), json!(false)));
    }
}
