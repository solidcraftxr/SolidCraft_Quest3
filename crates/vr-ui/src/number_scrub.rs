//! Changing a number by moving the hand (docs/vr.md, "Changing a number by moving the hand"):
//! Select (the trigger) held on a number field of the belt's window or the Options window, and
//! the hand moved left or right. The maths is `solidcraft_vr::scrub`'s; the windows offer their
//! fields and take the change through the app's own field widgets (`ui_kit::hand_scrub`), so the
//! value goes where typing it goes, and letting go commits it as Enter does.
//!
//! While a hand changes a number, the other hand is its modifier, as for a handle on the model:
//! its stick picks the step (and flicked left or right moves the snapping's centre, `lib`), and
//! its trigger held snaps to it, felt as a tick at each step. That trigger is the change's: it
//! clicks, selects and draws nothing, until it is let go. Both grips stay free (the other one
//! moves the model as ever).
//!
//! A size said for a field of the belt's window (`spoken_sizes::Aim::Number`: A held with the ray
//! on it) goes the same way ([`say`]), as one change committed at once.

use serde_json::{Value, json};
use solidcraft_ui_egui::ui_kit::Literal;
use solidcraft_ui_egui::ui_kit::hand_scrub::{ScrubDrive, ScrubField, ScrubKind};
use solidcraft_ui_egui::vr_handles::{Round, Unit, Unsaid, in_unit, said_precision};
use solidcraft_vr::scrub::{Felt, Quantity, Scrub};
use solidcraft_vr::spoken::Spoken;
use solidcraft_xr::input::{Button, HandInput, Pulse};

use super::panel::Panel;

/// Which window a field is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum On {
    /// The belt's window (the Browser or the tools, and the open dialog in them).
    Window,
    /// The Options window.
    Options,
}

impl On {
    fn name(self) -> &'static str {
        match self {
            On::Window => "window",
            On::Options => "options",
        }
    }
}

/// Felt as a press becomes a change.
pub(crate) const STARTED: Pulse = Pulse { amplitude: 0.2, seconds: 0.015 };

/// Felt as a snapped value takes the next grid line: a light tick.
pub(crate) const STEPPED: Pulse = Pulse { amplitude: 0.25, seconds: 0.008 };

/// Felt as the level changes, or the snap takes hold and the value goes to the grid.
pub(crate) const LEVEL: Pulse = Pulse { amplitude: 0.6, seconds: 0.04 };

/// Felt once as a formula is held: it is not changed by the hand.
pub(crate) const REFUSED: Pulse = Pulse { amplitude: 0.4, seconds: 0.06 };

/// A press on a field, until Select is let go.
#[derive(Clone, Debug)]
struct Gesture {
    hand: usize,
    on: On,
    field: ScrubField,
    /// The change; `None` for a formula, or where the hand was not tracked at the press.
    scrub: Option<Scrub>,
    /// Where the hand was at the press, and when (a formula's hint waits as a change would).
    pressed: [f64; 3],
    since: f64,
    /// The press is past a click: the window was told ([`Panel::begin_scrub`]).
    begun: bool,
    /// The value has moved from the one pressed on: from then on the field shows the hand's
    /// (before, it keeps its text as typed, however many decimals that has).
    changed: bool,
}

/// What a frame gives the change ([`NumberScrub::step`]).
pub(crate) struct Step<'a> {
    /// The setting: "Change numbers by moving the hand".
    pub enabled: bool,
    /// The belt's window and the Options window, while each is open.
    pub window: Option<&'a mut Panel>,
    pub options: Option<&'a mut Panel>,
    /// For each hand (left first), the window its Select went down on this frame.
    pub pressed: [Option<On>; 2],
    /// Each hand's Select held.
    pub select: [bool; 2],
    pub hands: &'a [HandInput; 2],
    /// Which way the back of the head faces (its right is the hand's way).
    pub back: Option<[f64; 3]>,
    /// The snapping's centre, in powers of ten from the normal step (`scrub::Quantity::grid`).
    pub centre: i32,
    pub now: f64,
}

/// The number the hand changes, between frames.
#[derive(Clone, Debug, Default)]
pub(crate) struct NumberScrub {
    gesture: Option<Gesture>,
    /// Each hand's trigger held, as read before it was taken ([`NumberScrub::take_trigger`]).
    trigger: [bool; 2],
    /// Each hand's trigger is the change's snap: read as let go by everything else.
    owned: [bool; 2],
}

impl NumberScrub {
    /// Hand `i`'s Select this frame, `button` as read: while the other hand changes a number,
    /// and after that until it is let go, this trigger is the change's (held, it snaps the value)
    /// and everything else reads it let go, so it clicks, selects and draws nothing. The changing
    /// hand's own Select (its press on the field) is left as read.
    pub(crate) fn take_trigger(&mut self, i: usize, button: &mut Button) {
        let (Some(trigger), Some(owned)) = (self.trigger.get_mut(i), self.owned.get_mut(i)) else { return };
        *trigger = button.down;
        let snaps = self.gesture.as_ref().is_some_and(|g| g.hand != i);
        *owned = snaps || (*owned && button.down);
        if *owned {
            *button = Button::default();
        }
    }

    /// Whether hand `i`'s trigger is the change's snap ([`NumberScrub::take_trigger`]).
    pub(crate) fn owns_trigger(&self, i: usize) -> bool {
        self.owned.get(i).copied().unwrap_or(false)
    }

    /// The hand holding Select on a number field.
    pub(crate) fn hand(&self) -> Option<usize> {
        self.gesture.as_ref().map(|g| g.hand)
    }

    /// The hand whose stick picks the step and whose trigger snaps, while the other changes a
    /// number.
    pub(crate) fn modifier(&self) -> Option<usize> {
        self.gesture.as_ref().map(|g| 1 - g.hand.min(1))
    }

    /// Everything is let go (the session paused): the change ends where it is.
    pub(crate) fn let_go(&mut self) {
        self.gesture = None;
        self.owned = [false; 2];
    }

    /// This frame: a press on a number field starts a change, the hand moves it, letting go
    /// commits it (or, before it began, was a click). What each hand feels.
    pub(crate) fn step(&mut self, s: Step<'_>) -> [Option<Pulse>; 2] {
        let Step { enabled, mut window, mut options, pressed, select, hands, back, centre, now } = s;
        for panel in [window.as_deref_mut(), options.as_deref_mut()].into_iter().flatten() {
            panel.offer_fields(enabled);
        }
        let mut felt = [None; 2];
        if !enabled {
            self.gesture = None;
            return felt;
        }
        // A press on a field.
        if self.gesture.is_none() {
            for (i, on) in pressed.iter().enumerate() {
                let Some(on) = *on else { continue };
                let panel = match on {
                    On::Window => window.as_deref(),
                    On::Options => options.as_deref(),
                };
                let Some(field) = panel.and_then(Panel::field_pressed).cloned() else { continue };
                let hand = hands.get(i).and_then(place);
                let right = level_right(back, hands.get(i));
                let scrub = match (quantity(&field), hand, right) {
                    (Some((value, q)), Some(hand), Some(right)) => Scrub::press(value, q, field.stops_at_zero, hand, right, now),
                    _ => None,
                };
                self.gesture =
                    Some(Gesture { hand: i, on, field, scrub, pressed: hand.unwrap_or([f64::NAN; 3]), since: now, begun: false, changed: false });
                break;
            }
        }
        let Some(g) = self.gesture.as_mut() else { return felt };
        let Some(panel) = (match g.on {
            On::Window => window,
            On::Options => options,
        }) else {
            // Its window closed: what the hand set stays in the field.
            self.gesture = None;
            return felt;
        };
        // Let go: a change is committed as Enter commits a typed value; before it began the
        // window made it a click.
        if !select.get(g.hand).copied().unwrap_or(false) {
            match g.scrub.as_ref().filter(|_| g.begun && g.changed) {
                Some(scrub) => panel.drive(Some(drive(&g.field, scrub, true, true))),
                None => panel.drive(None),
            }
            self.gesture = None;
            return felt;
        }
        // The window no longer holds the press (closed and opened again, turned to another page).
        if !panel.holds_field() {
            panel.drive(None);
            self.gesture = None;
            return felt;
        }
        let Some(input) = hands.get(g.hand) else { return felt };
        let hand = place(input);
        // The other hand: its stick picks the step, its trigger snaps.
        let other = 1 - g.hand.min(1);
        let stick = hands.get(other).map_or(0.0, |h| h.stick[1]);
        let snap = self.trigger.get(other).copied().unwrap_or(false);
        match g.scrub.as_mut() {
            Some(scrub) => {
                let moved_centre = scrub.set_centre(centre);
                let pulse = scrub.update(hand, stick, snap, now).or(moved_centre.filter(|_| scrub.started()));
                if scrub.started() && !g.begun {
                    g.begun = true;
                    panel.begin_scrub();
                }
                g.changed |= quantity(&g.field).is_some_and(|(start, _)| scrub.value() != start);
                if g.begun {
                    panel.drive(Some(drive(&g.field, scrub, g.changed, false)));
                }
                if let Some(f) = felt.get_mut(g.hand) {
                    *f = pulse.map(|p| match p {
                        Felt::Started => STARTED,
                        Felt::Stepped => STEPPED,
                        Felt::Level => LEVEL,
                    });
                }
            }
            // A formula: past a click, it says how it is changed instead, once felt.
            None if matches!(g.field.kind, ScrubKind::Formula) && !g.begun && solidcraft_vr::scrub::past_click(g.pressed, g.since, hand, now) => {
                g.begun = true;
                panel.begin_scrub();
                let caption = solidcraft_ui_text::tr("vr.scrub_formula").to_string();
                panel.drive(Some(ScrubDrive { id: g.field.id, value: None, precision: 1.0, caption, commit: false }));
                if let Some(f) = felt.get_mut(g.hand) {
                    *f = Some(REFUSED);
                }
            }
            // A formula still a click, or shown already; a number pressed without a tracked hand
            // (it stays a press, a click when let go).
            None => {}
        }
        felt
    }

    /// The change as `vr.state` reports it: the hand, the window and the field, whether it has
    /// begun, and its value, level, step and precision, whether the other hand's trigger snaps
    /// it and whether that trigger is taken; `null` while no number is held.
    pub(crate) fn json(&self) -> Value {
        let Some(g) = &self.gesture else { return Value::Null };
        let scrub = g.scrub.as_ref();
        json!({
            "hand": if g.hand == 0 { "left" } else { "right" },
            "window": g.on.name(),
            "field": g.field.label,
            "formula": matches!(g.field.kind, ScrubKind::Formula),
            "begun": g.begun,
            "value": scrub.map(Scrub::value),
            "text": scrub.map(|s| shown(&g.field, s.value(), s.precision())),
            "level": scrub.map(|s| s.level().name()),
            "step": scrub.map(Scrub::step),
            "precision": scrub.map(Scrub::precision),
            "snap": scrub.is_some_and(Scrub::snapping),
            "trigger_taken": self.owns_trigger(1 - g.hand.min(1)),
        })
    }
}

/// The number fields `panel`'s last pass drew, as `vr.state` lists them so a script can aim at
/// one: each field's label, what it holds (`number`, `count`, `setting`, `formula`) and its
/// value, its middle across and down the window (0 to 1) and in the room (`at`, through
/// `room`). Empty while the window is closed or its fields are not offered.
pub(crate) fn fields_json(panel: Option<&Panel>, room: impl Fn([f64; 2]) -> Option<[f64; 3]>) -> Value {
    let Some(panel) = panel else { return json!([]) };
    let (fields, points) = panel.fields();
    let list: Vec<Value> = fields
        .iter()
        .map(|f| {
            let middle = f.rect.center();
            let uv = [f64::from(middle.x / points.x), f64::from(middle.y / points.y)];
            let uv = uv.iter().all(|v| v.is_finite()).then_some(uv);
            let (kind, value) = match &f.kind {
                ScrubKind::Literal(l) if f.count.is_some() => ("count", Some(l.number)),
                ScrubKind::Literal(l) => ("number", Some(l.number)),
                ScrubKind::Number { value, .. } => ("setting", Some(*value)),
                ScrubKind::Formula => ("formula", None),
            };
            json!({"field": f.label, "kind": kind, "value": value, "uv": uv, "at": uv.and_then(&room)})
        })
        .collect();
    Value::Array(list)
}

/// The point `uv` across and down a window standing as `surface`, in the room.
pub(crate) fn surface_point(surface: &super::window_frame::Surface, uv: [f64; 2]) -> Option<[f64; 3]> {
    match surface {
        super::window_frame::Surface::Flat(place) => Some(place.point(uv, 0.0)),
        super::window_frame::Surface::Bent { area, bend } => bend.on_curve(area, uv, 0.0),
    }
}

/// Where a hand is (its grip, else its aim), while tracked.
fn place(hand: &HandInput) -> Option<[f64; 3]> {
    hand.grip.or(hand.aim).map(|p| p.position).filter(|p| p.iter().all(|v| v.is_finite()))
}

/// The head's level right, from which way the back of the head faces (`back`); where that has
/// no level direction (or no head), the hand's own right, levelled; else the room's +X.
fn level_right(back: Option<[f64; 3]>, hand: Option<&HandInput>) -> Option<[f64; 3]> {
    let level = |v: [f64; 3]| {
        let l = (v[0] * v[0] + v[2] * v[2]).sqrt();
        (l.is_finite() && l > 1e-6).then(|| [v[0] / l, 0.0, v[2] / l])
    };
    // Right × up is back, so right is up × back: (back.z, 0, −back.x).
    back.and_then(|b| level([b[2], 0.0, -b[0]]))
        .or_else(|| hand.and_then(|h| h.aim.or(h.grip)).and_then(|p| p.axes()).and_then(|[right, _, _]| level(right)))
        .or(Some([1.0, 0.0, 0.0]))
}

/// What a field holds as the change's maths takes it: its value and what it is (a length or an
/// angle by its unit, a count, a plain number); `None` for a formula.
fn quantity(field: &ScrubField) -> Option<(f64, Quantity)> {
    use solidcraft_engine::doc::expr::{Kind, unit_info};
    const ANY: f64 = 1e12;
    match &field.kind {
        ScrubKind::Formula => None,
        ScrubKind::Literal(literal) => {
            let q = match field.count {
                Some((min, max)) => Quantity::Count { min: min as f64, max: max as f64 },
                None => match unit_info(literal.unit.trim()) {
                    Some((Kind::Length, mm)) => Quantity::Length { mm },
                    Some((Kind::Angle, radians)) => Quantity::Angle { degrees: radians.to_degrees() },
                    _ => Quantity::Plain { step: 0.1, min: -ANY, max: ANY, whole: false },
                },
            };
            Some((literal.number, q))
        }
        ScrubKind::Number { value, min, max, speed, whole, .. } => {
            Some((*value, Quantity::Plain { step: *speed, min: *min, max: *max, whole: *whole }))
        }
    }
}

/// The number `size` is in `field`, in the field's own unit. What a field that names no unit
/// holds is not known here: it takes a length in the design's unit (`design_mm` millimetres big)
/// and an angle in degrees; a count takes the number alone. A radius said for a field whose label
/// says it holds a diameter goes in doubled, a diameter for a radius halved ([`Round`]). A bounded
/// number field takes the nearest it can hold.
fn said_value(field: &ScrubField, size: &Spoken, design_mm: f64) -> Result<f64, Unsaid> {
    let unit = super::spoken_sizes::unit_said(size);
    let own = match &field.kind {
        ScrubKind::Formula => return Err(Unsaid::Formula),
        ScrubKind::Literal(literal) => literal.unit.as_str(),
        ScrubKind::Number { suffix, .. } => suffix.as_str(),
    };
    use solidcraft_engine::doc::expr::{Kind, unit_info};
    let said = size.value * super::spoken_sizes::round_factor(size, Round::of_label(&field.label));
    let value = match unit_info(own.trim()) {
        Some((Kind::Length, mm)) => in_unit(said, unit, Unit::Length { mm }),
        Some((Kind::Angle, radians)) => in_unit(said, unit, Unit::Angle { degrees: radians.to_degrees() }),
        _ if field.count.is_some() => Ok(said),
        _ if size.is_angle() => in_unit(said, unit, Unit::Angle { degrees: 1.0 }),
        _ => in_unit(said, unit, Unit::Length { mm: design_mm }),
    }?;
    Ok(match &field.kind {
        ScrubKind::Number { min, max, whole, .. } => {
            let value = if *whole { value.round() } else { value };
            if min <= max { value.max(*min).min(*max) } else { value }
        }
        _ => value,
    })
}

/// The size said for the number `field` of `panel`'s window goes into it as typing it and Enter
/// would. What the right controller says of it: the field's name and the value ("Length 35 mm"),
/// or why not; `None` where the window no longer shows that field.
pub(crate) fn say(panel: &mut Panel, field: &ScrubField, size: &Spoken, design_mm: f64) -> Option<String> {
    // As the window drew it last: its unit may have been typed anew since the microphone opened.
    let now = panel.fields().0.iter().find(|f| f.id == field.id && f.label == field.label)?.clone();
    let value = match said_value(&now, size, design_mm) {
        Ok(value) => value,
        Err(why) => return why.words().map(str::to_string),
    };
    let precision = said_precision(value);
    let words = format!("{} {}", solidcraft_ui_text::tr_label(&now.label), shown(&now, value, precision));
    panel.drive(Some(ScrubDrive { id: now.id, value: Some(value), precision, caption: String::new(), commit: true }));
    Some(words.trim().to_string())
}

/// How the field writes a value after its number: its unit as typed (" mm", "°"), or its suffix.
fn unit_of(field: &ScrubField) -> Literal {
    match &field.kind {
        ScrubKind::Literal(literal) => literal.clone(),
        ScrubKind::Number { suffix, .. } => Literal { number: 0.0, unit: suffix.clone(), comma: false },
        ScrubKind::Formula => Literal { number: 0.0, unit: String::new(), comma: false },
    }
}

/// `value` as the field shows it at `precision`.
fn shown(field: &ScrubField, value: f64, precision: f64) -> String {
    solidcraft_ui_egui::ui_kit::scrub_text(value, precision, &unit_of(field))
}

/// The words above the field while the hand changes it: the value, the level's step, and whether
/// the other hand's trigger snaps to it ("12.5 mm · 0.1 mm · snap").
fn caption(field: &ScrubField, scrub: &Scrub) -> String {
    let value = shown(field, scrub.value(), scrub.precision());
    let step = shown(field, scrub.step(), scrub.step());
    let key = if scrub.snapping() { "vr.scrub_readout_snap" } else { "vr.scrub_readout" };
    solidcraft_ui_text::format(key, &[("value", &value), ("step", &step)])
}

/// What the hand's change does to the field: its value at its precision once it has `changed`
/// (until then the field keeps its own text), the caption, and whether it is committed.
fn drive(field: &ScrubField, scrub: &Scrub, changed: bool, commit: bool) -> ScrubDrive {
    let value = changed.then_some(scrub.value());
    ScrubDrive { id: field.id, value, precision: scrub.precision(), caption: caption(field, scrub), commit }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_vr::scrub::Level;
    use solidcraft_xr::view::Pose;

    fn field(kind: ScrubKind, count: Option<(i64, i64)>) -> ScrubField {
        ScrubField { id: egui::Id::unique("field"), rect: egui::Rect::NOTHING, label: "Distance".into(), kind, count, stops_at_zero: false }
    }

    fn literal(number: f64, unit: &str) -> ScrubKind {
        ScrubKind::Literal(Literal { number, unit: unit.into(), comma: false })
    }

    /// A field's unit says what its number is: millimetres, inches, degrees, radians; a count by
    /// its limits; a plain number otherwise; a number field by its drag step, limits and whether
    /// it is whole. A formula is none.
    #[test]
    fn a_fields_unit_says_what_its_number_is() {
        assert_eq!(quantity(&field(literal(12.5, " mm"), None)), Some((12.5, Quantity::Length { mm: 1.0 })));
        assert_eq!(quantity(&field(literal(2.0, "in"), None)), Some((2.0, Quantity::Length { mm: 25.4 })));
        let Some((_, Quantity::Angle { degrees })) = quantity(&field(literal(45.0, " deg"), None)) else { panic!("an angle") };
        assert!((degrees - 1.0).abs() < 1e-9);
        let Some((_, Quantity::Angle { degrees })) = quantity(&field(literal(45.0, "°"), None)) else { panic!("an angle") };
        assert!((degrees - 1.0).abs() < 1e-9);
        let Some((_, Quantity::Angle { degrees })) = quantity(&field(literal(1.0, " rad"), None)) else { panic!("an angle") };
        assert!((degrees - 57.29577951308232).abs() < 1e-9);
        assert_eq!(quantity(&field(literal(4.0, ""), Some((1, 99)))), Some((4.0, Quantity::Count { min: 1.0, max: 99.0 })));
        assert!(matches!(quantity(&field(literal(0.5, ""), None)), Some((0.5, Quantity::Plain { step: 0.1, whole: false, .. }))));
        let number = ScrubKind::Number { value: 0.4, min: 0.2, max: 1.2, speed: 0.05, whole: false, suffix: String::new() };
        assert_eq!(quantity(&field(number, None)), Some((0.4, Quantity::Plain { step: 0.05, min: 0.2, max: 1.2, whole: false })));
        assert_eq!(quantity(&field(ScrubKind::Formula, None)), None);
    }

    /// A size said for a field is a number of the field's own unit; a length said to an angle and
    /// the reverse are refused, and so is a formula; a field that names no unit takes a length in
    /// the design's.
    #[test]
    fn a_size_said_is_a_number_of_the_fields_unit() {
        let said = |text: &str| solidcraft_vr::spoken::sizes(text).into_iter().next().expect("a size");
        let value = |f: &ScrubField, text: &str| said_value(f, &said(text), 25.4);
        let near = |a: Result<f64, Unsaid>, b: f64| a.is_ok_and(|a| (a - b).abs() < 1e-9);
        let length = field(literal(10.0, " mm"), None);
        assert!(near(value(&length, "thirty five"), 35.0) && near(value(&length, "two inches"), 50.8));
        assert_eq!(value(&length, "30 degrees"), Err(Unsaid::WantsLength));
        let angle = field(literal(10.0, "°"), None);
        assert!(near(value(&angle, "minus one degree"), -1.0) && near(value(&angle, "forty five"), 45.0));
        assert_eq!(value(&angle, "5 mm"), Err(Unsaid::WantsAngle));
        assert_eq!(value(&field(ScrubKind::Formula, None), "5"), Err(Unsaid::Formula));
        let bare = field(literal(2.0, ""), None);
        assert!(near(value(&bare, "3"), 3.0) && near(value(&bare, "50.8 mm"), 2.0) && near(value(&bare, "30 degrees"), 30.0));
        assert!(near(value(&field(literal(4.0, ""), Some((1, 99))), "six"), 6.0));
        let slider = ScrubKind::Number { value: 90.0, min: 5.0, max: 360.0, speed: 5.0, whole: false, suffix: "°".into() };
        let slider = field(slider, None);
        assert!(near(value(&slider, "120"), 120.0) && near(value(&slider, "500"), 360.0));
        // A radius said for a diameter, and the reverse, where the field's label says which it is.
        for (label, text, wanted) in [
            ("ui.diameter", "radius five", 10.0),
            ("Hole Diameter", "radius two inches", 101.6),
            ("Counterbore Ø", "radius five", 10.0),
            ("ui.radius", "diameter ten", 5.0),
            ("End Radius", "ten diameter", 5.0),
            ("ui.radius", "radius five", 5.0),
            ("ui.diameter", "five", 5.0),
            ("Length", "radius five", 5.0),
        ] {
            let f = ScrubField { label: label.into(), ..field(literal(1.0, " mm"), None) };
            assert!(near(value(&f, text), wanted), "{text} for {label}: {:?}", value(&f, text));
        }
    }

    /// The caption says the value as the field shows it, the level's step in the field's unit, and
    /// whether the other hand's trigger snaps ("12.5 mm · 0.1 mm · snap").
    #[test]
    fn the_caption_says_the_value_the_step_and_the_snap() {
        solidcraft_ui_text::pin_system_language();
        solidcraft_ui_egui::i18n::install();
        let f = field(literal(12.0, " mm"), None);
        let mut s = Scrub::press(12.0, Quantity::Length { mm: 1.0 }, false, [0.0; 3], [1.0, 0.0, 0.0], 0.0).unwrap();
        s.update(Some([0.005, 0.0, 0.0]), 0.0, false, 1.0);
        assert_eq!(caption(&f, &s), "12.5 mm · 1 mm");
        s.update(Some([0.005, 0.0, 0.0]), -0.9, true, 1.1);
        assert_eq!(s.level(), Level::Fine);
        assert_eq!(caption(&f, &s), "12.5 mm · 0.1 mm · snap");
        let d = drive(&f, &s, true, true);
        assert_eq!((d.value, d.precision, d.commit), (Some(12.5), 0.1, true));
        assert_eq!(drive(&f, &s, false, false).value, None, "unchanged: the field keeps its text as typed");
        // A number field's suffix.
        let n = field(ScrubKind::Number { value: 90.0, min: 5.0, max: 360.0, speed: 5.0, whole: false, suffix: "°".into() }, None);
        assert_eq!(shown(&n, 95.0, 1.0), "95°");
    }

    /// The hand's way is the head's level right: from the back of the head, else the hand's own
    /// right, else the room's +X.
    #[test]
    fn the_hands_way_is_the_heads_level_right() {
        let close = |a: Option<[f64; 3]>, b: [f64; 3]| a.is_some_and(|a| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9));
        assert!(close(level_right(Some([0.0, 0.0, 1.0]), None), [1.0, 0.0, 0.0]), "looking down −Z: right is +X");
        assert!(close(level_right(Some([1.0, 0.0, 0.0]), None), [0.0, 0.0, -1.0]), "looking down −X: right is −Z");
        assert!(close(level_right(Some([0.0, 0.6, 0.8]), None), [1.0, 0.0, 0.0]), "tipped down: levelled");
        let hand = HandInput::new(Some(Pose::IDENTITY), Some(Pose::IDENTITY), 0.0, 0.0, [0.0; 2]);
        assert!(close(level_right(Some([0.0, 1.0, 0.0]), Some(&hand)), [1.0, 0.0, 0.0]), "straight up: the hand's right");
        assert!(close(level_right(None, None), [1.0, 0.0, 0.0]));
        assert!(close(level_right(Some([f64::NAN; 3]), None), [1.0, 0.0, 0.0]));
    }

    /// While a hand changes a number the other hand is its modifier, and that hand's trigger is
    /// the change's snap (read let go by everything else, so it clicks and selects nothing) and
    /// stays so until it is let go, even after the change ends; the changing hand's own trigger
    /// (its press on the field) is left as read. No grip is taken.
    #[test]
    fn the_other_hands_trigger_is_the_snap_and_taken_until_let_go() {
        let mut n = NumberScrub::default();
        let held = Button { down: true, pressed: true, released: false };
        let mut b = held;
        n.take_trigger(0, &mut b);
        assert_eq!(b, held, "no change: the trigger is the hand's");
        assert_eq!(n.modifier(), None);
        n.gesture = Some(Gesture {
            hand: 1,
            on: On::Window,
            field: field(literal(1.0, " mm"), None),
            scrub: None,
            pressed: [0.0; 3],
            since: 0.0,
            begun: true,
            changed: false,
        });
        assert_eq!((n.hand(), n.modifier()), (Some(1), Some(0)));
        let mut b = held;
        n.take_trigger(0, &mut b);
        assert_eq!(b, Button::default(), "the other hand's trigger: taken");
        assert!(n.owns_trigger(0) && n.trigger[0], "and read for the snap");
        let mut own = held;
        n.take_trigger(1, &mut own);
        assert_eq!(own, held, "the changing hand's press is its own");
        assert_eq!(n.json()["trigger_taken"], true);
        // The change ends with the trigger still held: still taken until let go.
        n.gesture = None;
        let mut b = Button { down: true, pressed: false, released: false };
        n.take_trigger(0, &mut b);
        assert_eq!(b, Button::default());
        let mut b = Button { down: false, pressed: false, released: true };
        n.take_trigger(0, &mut b);
        assert!(!n.owns_trigger(0));
        let mut b = held;
        n.take_trigger(0, &mut b);
        assert_eq!(b, held, "the next press selects again");
        n.take_trigger(7, &mut b);
        assert_eq!(b, held, "no such hand");
        assert_eq!(n.json(), Value::Null);
    }
}
