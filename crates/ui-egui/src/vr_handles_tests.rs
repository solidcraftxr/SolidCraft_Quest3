//! Handles on the model (`vr_handles`, docs/vr.md): an extrude's arrow stands on the middle of
//! its picks at its far end, whichever of the tool and the pick came first; a pull goes into the
//! dialog as typing does and its preview follows; its far end's outline leans its walls; a
//! formula is never rewritten.

use crate::dialogs::Kind;
use crate::scenario::Harness;
use crate::vr_handles::{self, Field, Handle, Shape, Unit};
use crate::vr_point::{self, RayPicker};
use cad_values::Vec3;
use serde_json::json;
use solidcraft_engine::Sel;

/// A finished sketch on XY holding one rectangle, 50 × 30 from the origin: the harness and the
/// sketch.
fn one_profile() -> (Harness, u64) {
    let mut h = Harness::new();
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.app.run("sketch.rectangle.two_point", json!({"p0":[0,0],"p1":[50,30]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    h.settle();
    h.app.session.selection.clear();
    let sketch = h
        .app
        .session
        .doc
        .features
        .iter()
        .find(|f| matches!(f.kind, solidcraft_engine::doc::FeatureKind::Sketch { .. }))
        .map(|f| f.id)
        .expect("the sketch");
    (h, sketch)
}

/// A design with one block, 20 × 10 × 5 from (−10, −5, 0).
fn one_block() -> Harness {
    let mut h = Harness::new();
    h.app.run("solid.box", json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"})).unwrap();
    h.settle();
    h.app.session.selection.clear();
    h
}

/// The block's top face, picked 4 and 2 off its middle.
fn top_face(h: &Harness) -> Sel {
    let world = h.app.session.world_state().unwrap();
    let faces = world.body("Block").unwrap().body.faces(0.01).unwrap();
    let top = faces.into_iter().find(|f| f.plane_normal.is_some_and(|n| n.z > 0.99)).expect("a top face");
    Sel::Face { body: "Block".into(), index: top.index, point: top.centroid + Vec3::new(4.0, 2.0, 0.0) }
}

/// Select with the headset's ray straight down onto `at`.
fn click(h: &mut Harness, at: [f64; 3]) {
    let mut picker = RayPicker::default();
    vr_point::click(&mut h.app, &mut picker, [at[0], at[1], at[2] + 100.0], [0.0, 0.0, -1.0]);
    h.frames(2);
}

/// The open Extrude's values, to change.
fn extrude_mut(h: &mut Harness) -> &mut Kind {
    let kind = &mut h.app.dialog.as_mut().expect("Extrude is open").kind;
    assert!(matches!(kind, Kind::Extrude { .. }), "{kind:?}");
    kind
}

/// The open Extrude's distance, taper and whether it has one, as its fields hold them.
fn extrude_fields(h: &Harness) -> (String, String, bool) {
    match h.app.dialog.as_ref().map(|d| &d.kind) {
        Some(Kind::Extrude { distance, taper, taper_present, .. }) => (distance.clone(), taper.clone(), *taper_present),
        other => panic!("Extrude is open: {other:?}"),
    }
}

/// Extrude's distance typed as `text`.
fn type_distance(h: &mut Harness, text: &str) {
    if let Kind::Extrude { distance, .. } = extrude_mut(h) {
        *distance = text.into();
    }
    h.frames(2);
}

fn handle(handles: &[Handle], field: Field) -> &Handle {
    handles.iter().find(|x| x.field == field).unwrap_or_else(|| panic!("a {field:?} handle among {handles:?}"))
}

/// An arrow's point, axis and reach.
fn arrow(handle: &Handle) -> ([f64; 3], [f64; 3], f64) {
    match &handle.shape {
        Shape::Arrow { at, axis, reach, .. } => (*at, *axis, *reach),
        other => panic!("an arrow: {other:?}"),
    }
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6)
}

/// Frames until the dialog's preview is up for its values as they are.
fn previewed(h: &mut Harness) {
    for _ in 0..400 {
        h.frame();
        if h.app.preview.active && !h.app.preview.busy {
            return;
        }
    }
    panic!("no preview: busy={}, error={:?}", h.app.preview.busy, h.app.preview.error);
}

/// Extrude chosen first, then its profile picked with the ray: the arrow stands on the profile's
/// middle at the extrusion's far end, pointing the way the distance grows, and its field's number
/// and unit are the ones typed.
#[test]
fn extrude_then_a_profile_stands_the_arrow_on_its_middle_at_the_far_end() {
    let (mut h, _) = one_profile();
    h.app.start("solid.extrude");
    h.frames(2);
    // A lone profile may be Extrude's own first pick; where it is not, there is no handle yet.
    if h.app.dialog.as_ref().expect("Extrude is open").items().is_empty() {
        assert!(vr_handles::describe(&h.app).is_empty(), "nothing picked: nothing to pull");
        click(&mut h, [15.0, 10.0, 0.0]);
    }
    assert_eq!(h.app.dialog.as_ref().unwrap().items().len(), 1);
    type_distance(&mut h, "10 mm");
    let handles = vr_handles::describe(&h.app);
    let primary = handle(&handles, Field::Primary);
    let (at, axis, reach) = arrow(primary);
    assert!(axis[2].abs() > 1.0 - 1e-9 && axis[0].abs() < 1e-9 && axis[1].abs() < 1e-9, "along the sketch's normal: {axis:?}");
    assert!(near(at, [25.0, 15.0, 10.0 * axis[2]]), "the middle of the rectangle, 10 along the axis: {at:?}");
    assert_eq!(reach, 1.0, "a millimetre of the model a millimetre of the value");
    assert_eq!(primary.label, "Distance");
    assert_eq!(primary.unit, Unit::Length { mm: 1.0 });
    assert_eq!(primary.text, "10 mm");
    let number = primary.number.as_ref().expect("a plain number");
    assert_eq!((number.number, number.unit.as_str()), (10.0, " mm"));
    assert!(!primary.locked());
    // No second distance with one side.
    assert!(handles.iter().all(|x| x.field != Field::Second));
}

/// A profile selected first, then Extrude chosen: the selection is its pick, as on the desktop,
/// and the arrow is there at once.
#[test]
fn a_profile_selected_first_is_extrudes_pick_and_the_arrow_is_there_at_once() {
    let (mut h, sketch) = one_profile();
    h.app.session.selection = vec![Sel::Profile { sketch, index: 0 }];
    h.app.start("solid.extrude");
    let d = h.app.dialog.as_ref().expect("Extrude opened");
    assert_eq!(d.inputs[0].items, vec![Sel::Profile { sketch, index: 0 }], "the selection is the pick");
    // Before any frame: the dialog as it opened.
    let handles = vr_handles::describe(&h.app);
    let (at, axis, _) = arrow(handle(&handles, Field::Primary));
    let (distance, ..) = extrude_fields(&h);
    let length = crate::length_input::eval(&h.app.session.doc, &distance, solidcraft_engine::doc::expr::Kind::Length).unwrap();
    assert!(length.abs() > 1e-9, "a distance to start with: {distance}");
    assert!(near(at, [25.0, 15.0, length * axis[2]]), "{at:?} for {distance} along {axis:?}");
}

/// A planar face selected first, then Extrude (or Press Pull) chosen: the face is the pick and
/// the arrow stands on the face's middle (not where it was picked), pointing out of the body.
#[test]
fn a_face_selected_first_is_extrudes_pick_and_the_arrow_is_there_at_once() {
    for command in ["solid.extrude", "solid.press_pull"] {
        let mut h = one_block();
        let face = top_face(&h);
        h.app.session.selection = vec![face.clone()];
        h.app.start(command);
        let d = h.app.dialog.as_ref().unwrap_or_else(|| panic!("{command} opened"));
        assert!(matches!(d.kind, Kind::Extrude { .. }), "{command}: {:?}", d.kind);
        assert!(matches!(d.inputs[0].items.as_slice(), [Sel::Face { body, .. }] if body == "Block"), "{command}: {:?}", d.inputs[0].items);
        let handles = vr_handles::describe(&h.app);
        let (at, axis, _) = arrow(handle(&handles, Field::Primary));
        let (distance, ..) = extrude_fields(&h);
        let length = crate::length_input::eval(&h.app.session.doc, &distance, solidcraft_engine::doc::expr::Kind::Length).unwrap();
        assert!(near(axis, [0.0, 0.0, 1.0]), "{command}: out of the top face: {axis:?}");
        assert!(near(at, [0.0, 0.0, 5.0 + length]), "{command}: over the face's middle: {at:?} for {distance}");
    }
}

/// Extrude chosen first, then a face picked with the ray: no handle before the pick, the arrow on
/// the face's middle after it, and the face's own boundary as the outline at the far end.
#[test]
fn extrude_then_a_face_stands_the_arrow_on_the_faces_middle() {
    let mut h = one_block();
    h.app.start("solid.extrude");
    h.frames(2);
    assert!(h.app.dialog.as_ref().expect("Extrude is open").items().is_empty());
    assert!(vr_handles::describe(&h.app).is_empty(), "nothing picked: nothing to pull");
    click(&mut h, [4.0, 2.0, 5.0]);
    assert!(matches!(h.app.dialog.as_ref().unwrap().items().as_slice(), [Sel::Face { .. }]));
    type_distance(&mut h, "10 mm");
    let handles = vr_handles::describe(&h.app);
    let (at, axis, _) = arrow(handle(&handles, Field::Primary));
    assert!(near(axis, [0.0, 0.0, 1.0]) && near(at, [0.0, 0.0, 15.0]), "{at:?} along {axis:?}");
    let Shape::Outline { loops, normal, height } = &handle(&handles, Field::Taper).shape else { panic!("an outline") };
    assert!(near(*normal, [0.0, 0.0, 1.0]) && (*height - 10.0).abs() < 1e-9);
    assert_eq!(loops.len(), 1, "the face's one boundary");
    let points = &loops[0].points;
    assert_eq!(points.len(), 4, "{points:?}");
    for p in points {
        assert!(
            (p[0].abs() - 10.0).abs() < 1e-6 && (p[1].abs() - 5.0).abs() < 1e-6 && (p[2] - 15.0).abs() < 1e-6,
            "a corner of the face, at the far end: {p:?}"
        );
    }
    // Going round counter-clockwise seen from outside: the material on the left.
    let twice: f64 = (0..4).map(|i| points[i][0] * points[(i + 1) % 4][1] - points[(i + 1) % 4][0] * points[i][1]).sum();
    assert!(twice > 0.0, "{points:?}");
}

/// A pull goes into the distance as text, as typing it: the preview follows it, the arrow moves
/// with it, and pulled below the start the distance is negative while the arrow still points the
/// way it grows.
#[test]
fn a_pull_writes_the_distance_as_typing_does_and_the_preview_follows() {
    let (mut h, sketch) = one_profile();
    h.app.session.selection = vec![Sel::Profile { sketch, index: 0 }];
    h.app.start("solid.extrude");
    type_distance(&mut h, "10 mm");
    let (_, axis, _) = arrow(handle(&vr_handles::describe(&h.app), Field::Primary));
    let undo = h.app.session.undo.len();
    assert!(vr_handles::drive(&mut h.app, Field::Primary, 25.0, 0.1));
    assert_eq!(extrude_fields(&h).0, "25.0 mm", "the number at the pull's precision, the unit as typed");
    previewed(&mut h);
    assert!(h.app.preview.error.is_none(), "{:?}", h.app.preview.error);
    let far = |h: &Harness| if axis[2] > 0.0 { h.app.preview.bounds.max.z } else { -h.app.preview.bounds.min.z };
    assert!((far(&h) - 25.0).abs() < 1e-6, "the preview reaches the pulled distance: {:?}", h.app.preview.bounds);
    let (at, now, _) = arrow(handle(&vr_handles::describe(&h.app), Field::Primary));
    assert!(near(at, [25.0, 15.0, 25.0 * axis[2]]) && near(now, axis), "{at:?}");
    // The same value again writes nothing new.
    assert!(vr_handles::drive(&mut h.app, Field::Primary, 25.0, 0.1));
    assert_eq!(extrude_fields(&h).0, "25.0 mm");
    // Below the start.
    assert!(vr_handles::drive(&mut h.app, Field::Primary, -5.0, 1.0));
    assert_eq!(extrude_fields(&h).0, "-5 mm");
    h.frames(3);
    let (at, now, _) = arrow(handle(&vr_handles::describe(&h.app), Field::Primary));
    assert!(near(at, [25.0, 15.0, -5.0 * axis[2]]) && near(now, axis), "{at:?} along {now:?}");
    // Nothing is made until OK: the dialog is still open, the design as it was.
    assert!(h.app.dialog.is_some());
    assert_eq!(h.app.session.undo.len(), undo);
    assert!(h.app.session.world_state().unwrap().bodies.is_empty());
    // What is not a number is not written.
    assert!(!vr_handles::drive(&mut h.app, Field::Primary, f64::NAN, 0.1));
    assert_eq!(extrude_fields(&h).0, "-5 mm");
}

/// Once the extrusion has a height its far end has an outline: the profile's boundary there,
/// each corner's way out, the height, and how far a pull may lean the walls. A pull writes the
/// taper as typing does, the extrude then has one, the command carries it and the outline leans
/// out with it.
#[test]
fn the_outline_leans_the_walls_and_writes_the_taper() {
    let (mut h, sketch) = one_profile();
    h.app.session.selection = vec![Sel::Profile { sketch, index: 0 }];
    h.app.start("solid.extrude");
    type_distance(&mut h, "10 mm");
    let handles = vr_handles::describe(&h.app);
    let (_, axis, _) = arrow(handle(&handles, Field::Primary));
    let outline = handle(&handles, Field::Taper);
    assert_eq!((outline.label, outline.unit, outline.text.as_str()), ("Taper Angle", Unit::Angle { degrees: 1.0 }, "0°"));
    let Shape::Outline { loops, normal, height } = &outline.shape else { panic!("an outline") };
    assert!((*height - 10.0).abs() < 1e-9 && normal[2].abs() > 1.0 - 1e-9);
    assert_eq!(loops.len(), 1);
    let span = |loops: &[vr_handles::Loop]| {
        let xs = loops.iter().flat_map(|l| &l.points).map(|p| p[0]);
        (xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max))
    };
    assert!((span(loops).0 - 0.0).abs() < 1e-6 && (span(loops).1 - 50.0).abs() < 1e-6, "{:?}", span(loops));
    assert!(loops[0].points.iter().all(|p| (p[2] - 10.0 * axis[2]).abs() < 1e-6), "at the far end");
    // A corner's way out moves both its sides out by one.
    assert_eq!(loops[0].points.len(), loops[0].outward.len());
    for (p, out) in loops[0].points.iter().zip(&loops[0].outward) {
        let want = [if p[0] > 25.0 { 1.0 } else { -1.0 }, if p[1] > 15.0 { 1.0 } else { -1.0 }, 0.0];
        assert!(near(*out, want), "{p:?}: {out:?}");
    }
    // Inward until the walls would close the 30 wide rectangle; outward there is no hole to close.
    let closes = -(0.99_f64 * 15.0 / 10.0).atan().to_degrees();
    assert!((outline.limits.0 - closes).abs() < 0.2 && outline.limits.1 == 89.0, "{:?}", outline.limits);
    // No outline without a height.
    type_distance(&mut h, "0 mm");
    assert!(vr_handles::describe(&h.app).iter().all(|x| x.field != Field::Taper));
    type_distance(&mut h, "10 mm");

    assert!(vr_handles::drive(&mut h.app, Field::Taper, 5.0, 0.1));
    let (_, taper, present) = extrude_fields(&h);
    assert_eq!((taper.as_str(), present), ("5.0°", true));
    h.frames(2);
    let commands = crate::dialogs::preview_commands(&h.app, h.app.dialog.as_ref().unwrap()).unwrap();
    assert_eq!(commands[0].1["taper"], "5.0°", "{commands:?}");
    let handles = vr_handles::describe(&h.app);
    let Shape::Outline { loops, .. } = &handle(&handles, Field::Taper).shape else { panic!("an outline") };
    let lean = 10.0 * 5.0_f64.to_radians().tan();
    assert!((span(loops).0 + lean).abs() < 1e-6 && (span(loops).1 - 50.0 - lean).abs() < 1e-6, "{:?} for {lean}", span(loops));
    assert_eq!(handle(&handles, Field::Taper).text, "5.0°");
}

/// A field holding a formula is shown where it comes to, and never rewritten: its handle is
/// locked. A plain number without a unit is in the design's unit, and keeps none.
#[test]
fn a_formula_is_locked_and_a_bare_number_keeps_no_unit() {
    let (mut h, sketch) = one_profile();
    h.app.session.selection = vec![Sel::Profile { sketch, index: 0 }];
    h.app.start("solid.extrude");
    type_distance(&mut h, "4 mm + 6 mm");
    let handles = vr_handles::describe(&h.app);
    let primary = handle(&handles, Field::Primary);
    let (at, axis, _) = arrow(primary);
    assert!(primary.locked() && primary.number.is_none());
    assert!(near(at, [25.0, 15.0, 10.0 * axis[2]]), "where the formula comes to: {at:?}");
    assert_eq!(primary.text, "10 mm");
    assert!(!vr_handles::drive(&mut h.app, Field::Primary, 25.0, 0.1), "a formula is not rewritten");
    assert_eq!(extrude_fields(&h).0, "4 mm + 6 mm");
    // The taper beside it is still a plain number.
    assert!(!handle(&handles, Field::Taper).locked());

    type_distance(&mut h, "30");
    let handles = vr_handles::describe(&h.app);
    let primary = handle(&handles, Field::Primary);
    assert_eq!(primary.unit, Unit::Length { mm: 1.0 });
    assert_eq!(primary.number.as_ref().map(|n| (n.number, n.unit.as_str())), Some((30.0, "")));
    assert!(vr_handles::drive(&mut h.app, Field::Primary, 31.5, 0.1));
    assert_eq!(extrude_fields(&h).0, "31.5");
}

/// Two sides have an arrow each, the second the other way from the first, and no outline (a
/// taper goes with one side); through everything there is no distance to pull; with no dialog
/// there are no handles and nothing to write.
#[test]
fn two_sides_have_two_arrows_and_through_all_has_none() {
    let (mut h, sketch) = one_profile();
    assert!(vr_handles::describe(&h.app).is_empty(), "no dialog");
    assert!(!vr_handles::drive(&mut h.app, Field::Primary, 1.0, 0.1));
    h.app.session.selection = vec![Sel::Profile { sketch, index: 0 }];
    h.app.start("solid.extrude");
    type_distance(&mut h, "10 mm");
    if let Kind::Extrude { direction, distance2, .. } = extrude_mut(&mut h) {
        *direction = crate::dialogs::TWO_SIDES;
        *distance2 = "4 mm".into();
    }
    h.frames(2);
    let handles = vr_handles::describe(&h.app);
    let (first, axis, _) = arrow(handle(&handles, Field::Primary));
    let (second, axis2, _) = arrow(handle(&handles, Field::Second));
    assert!(near(axis2, axis.map(|v| -v)), "the other way: {axis2:?}");
    assert!(near(first, [25.0, 15.0, 10.0 * axis[2]]) && near(second, [25.0, 15.0, -4.0 * axis[2]]), "{first:?} {second:?}");
    assert!(handles.iter().all(|x| x.field != Field::Taper));
    assert!(vr_handles::drive(&mut h.app, Field::Second, 7.0, 1.0));
    assert!(matches!(&h.app.dialog.as_ref().unwrap().kind, Kind::Extrude { distance2, .. } if distance2 == "7 mm"));
    if let Kind::Extrude { direction, all, .. } = extrude_mut(&mut h) {
        *direction = 0;
        *all = true;
    }
    assert!(vr_handles::describe(&h.app).is_empty(), "through everything");
}

/// A size said for a handle goes into its field as typing it would: in the field's own unit, in
/// degrees for an angle, past a pull's limits, again when it is said again; a length said to an
/// angle and the reverse are refused, and a formula is never rewritten.
#[test]
fn a_size_said_goes_into_the_field_in_the_fields_unit() {
    use crate::vr_handles::{Unsaid, say};
    let (mut h, sketch) = one_profile();
    assert_eq!(say(&mut h.app, Field::Primary, 5.0, None), Err(Unsaid::Gone), "no dialog");
    h.app.session.selection = vec![Sel::Profile { sketch, index: 0 }];
    h.app.start("solid.extrude");
    type_distance(&mut h, "10 mm");
    assert_eq!(say(&mut h.app, Field::Primary, 35.0, None).as_deref(), Ok("35 mm"));
    assert_eq!(extrude_fields(&h).0, "35 mm");
    assert_eq!(say(&mut h.app, Field::Primary, 1.5, Some("in")).as_deref(), Ok("38.1 mm"), "said again, in inches");
    assert_eq!(say(&mut h.app, Field::Primary, -0.125, Some("mm")).as_deref(), Ok("-0.125 mm"));
    assert_eq!(say(&mut h.app, Field::Primary, 0.1 + 0.2, None).as_deref(), Ok("0.3 mm"));
    assert_eq!(say(&mut h.app, Field::Primary, 30.0, Some("deg")), Err(Unsaid::WantsLength));
    assert_eq!(say(&mut h.app, Field::Primary, f64::NAN, None), Err(Unsaid::Gone));
    assert_eq!(extrude_fields(&h).0, "0.3 mm", "refused: as it was");
    // The taper: an angle, its unit written as the field has it, and typing one switches the taper on.
    assert_eq!(say(&mut h.app, Field::Taper, -1.0, Some("deg")).as_deref(), Ok("-1°"));
    assert_eq!(extrude_fields(&h), ("0.3 mm".to_string(), "-1°".to_string(), true));
    assert_eq!(say(&mut h.app, Field::Taper, 5.0, Some("mm")), Err(Unsaid::WantsAngle));
    // A field in centimetres keeps them; a formula is left alone.
    type_distance(&mut h, "2 cm");
    assert_eq!(say(&mut h.app, Field::Primary, 35.0, Some("mm")).as_deref(), Ok("3.5 cm"));
    type_distance(&mut h, "2 * 5 mm");
    assert_eq!(say(&mut h.app, Field::Primary, 35.0, None), Err(Unsaid::Formula));
    assert_eq!(extrude_fields(&h).0, "2 * 5 mm");
    // Every number of decimals is written as it is, on any system's logarithm.
    let mm = crate::ui_kit::Literal { number: 0.0, unit: String::new(), comma: false };
    for text in ["7", "0.5", "0.25", "0.125", "12.0625", "0.03125", "0.015625", "1200"] {
        let value: f64 = text.parse().unwrap();
        assert_eq!(crate::ui_kit::scrub_text(value, vr_handles::said_precision(value), &mm), text);
    }
}

/// An extrude started by pulling its profile out has its arrow where the hand took hold, taken
/// onto the profile's plane, not on the profile's middle: it stands there at the far end, stays
/// there as the distance changes, and goes back to the middle with the next dialog.
#[test]
fn the_arrow_stands_where_the_hand_took_hold_until_the_dialog_closes() {
    let (mut h, sketch) = one_profile();
    h.app.session.selection = vec![Sel::Profile { sketch, index: 0 }];
    h.app.start("solid.extrude");
    type_distance(&mut h, "10 mm");
    let mut handles = vr_handles::Handles::default();
    let (at, ..) = arrow(handle(&handles.describe(&h.app), Field::Primary));
    assert!(near(at, [25.0, 15.0, 10.0]), "on the middle to begin with: {at:?}");
    // Taken hold of at (5, 20), 3 above the plane.
    handles.stand_at(Some([5.0, 20.0, 3.0]));
    let described = handles.describe(&h.app);
    let (at, axis, _) = arrow(handle(&described, Field::Primary));
    assert!(near(at, [5.0, 20.0, 10.0]) && near(axis, [0.0, 0.0, 1.0]), "{at:?} along {axis:?}");
    assert!(matches!(&handle(&described, Field::Taper).shape, Shape::Outline { .. }), "the outline is the profile's own still");
    type_distance(&mut h, "-4 mm");
    let (at, ..) = arrow(handle(&handles.describe(&h.app), Field::Primary));
    assert!(near(at, [5.0, 20.0, -4.0]), "it stays there for further pulls: {at:?}");
    // A point that is not one is no place; and with the dialog closed the place is forgotten.
    handles.stand_at(Some([f64::NAN, 0.0, 0.0]));
    let (at, ..) = arrow(handle(&handles.describe(&h.app), Field::Primary));
    assert!(near(at, [25.0, 15.0, -4.0]), "{at:?}");
    handles.stand_at(Some([5.0, 20.0, 0.0]));
    h.app.dialog = None;
    assert!(handles.describe(&h.app).is_empty());
    h.app.session.selection = vec![Sel::Profile { sketch, index: 0 }];
    h.app.start("solid.extrude");
    type_distance(&mut h, "10 mm");
    let (at, ..) = arrow(handle(&handles.describe(&h.app), Field::Primary));
    assert!(near(at, [25.0, 15.0, 10.0]), "the next extrude's arrow is on the middle again: {at:?}");
}

/// The block's edge the grab sphere finds round `centre`, as the design view's pick names it and
/// as the selection holds it.
fn block_edge(h: &Harness, centre: [f64; 3]) -> (crate::viewport::Hit, Sel) {
    let world = crate::vr_grab::shown_world(&h.app);
    let on = crate::vr_grab::touched(world.body("Block").unwrap(), centre, 2.0, crate::vr_settings::SelectFilter::All, None).expect("on the block").0;
    assert!(matches!(on, crate::vr_grab::Touched::Edge { .. }), "{on:?}");
    let hit = crate::vr_grab::hit(&h.app, &on).expect("named as a pick");
    let sel = crate::viewport::hit_sel(&hit).expect("selectable");
    (hit, sel)
}

/// The block's top edge along X (y 5, z 5), and its top edge along Y at x 10.
fn top_edges(h: &Harness) -> ((crate::viewport::Hit, Sel), (crate::viewport::Hit, Sel)) {
    (block_edge(h, [4.0, 5.5, 5.5]), block_edge(h, [10.5, 0.0, 5.5]))
}

/// The open Fillet's or Chamfer's size, typed as `text`.
fn type_size(h: &mut Harness, text: &str) {
    match h.app.dialog.as_mut().map(|d| &mut d.kind) {
        Some(Kind::Fillet { radius, .. }) => *radius = text.into(),
        other => panic!("a Fillet or a Chamfer is open: {other:?}"),
    }
}

/// The open Fillet's or Chamfer's size as typed, whether it is a chamfer, its Tangent Chain and
/// how many edges it takes.
fn blend_fields(h: &Harness) -> (String, bool, bool, usize) {
    let d = h.app.dialog.as_ref().expect("a Fillet or a Chamfer is open");
    let Kind::Fillet { radius, chamfer, chain, .. } = &d.kind else { panic!("a Fillet or a Chamfer: {:?}", d.kind) };
    (radius.clone(), *chamfer, *chain, d.inputs.first().map_or(0, |i| i.items.len()))
}

/// Fillet and Chamfer have an arrow for their size, pushed in: on their first edge, at its exact
/// point nearest the pick (the drawn edge's middle), pointing into the material between its two
/// faces (pushed in, the size grows), its point as far in as the size, the arrow standing behind
/// it outside; whichever came first, the edge or the tool. It goes no lower than a tenth of a
/// millimetre, and no higher while nothing says it does not fit.
#[test]
fn a_fillet_or_a_chamfer_points_its_arrow_into_its_first_edge_whichever_came_first() {
    let out = std::f64::consts::FRAC_1_SQRT_2;
    for (command, label, size) in [("solid.fillet", "Radius", 2.0), ("solid.chamfer", "Distance", 1.0)] {
        // The edge selected first, then the tool.
        let mut h = one_block();
        let ((hit, sel), _) = top_edges(&h);
        h.app.session.selection = vec![sel.clone()];
        h.app.start(command);
        assert!(matches!(blend_fields(&h), (_, _, true, 1)), "{command}: {:?}", blend_fields(&h));
        let handles = vr_handles::describe(&h.app);
        assert_eq!(handles.len(), 1);
        let primary = handle(&handles, Field::Primary);
        let (at, axis, reach) = arrow(primary);
        assert!(near(axis, [0.0, -out, -out]), "{command}: into the material between the faces: {axis:?}");
        assert!(near(at, [0.0, 5.0 - out * size, 5.0 - out * size]), "{command}: {at:?}");
        assert!(matches!(primary.shape, Shape::Arrow { pushed: true, .. }), "{command}: pushed in, it stands behind its point");
        assert_eq!((primary.label, reach, primary.limits), (label, 1.0, (0.1, f64::INFINITY)), "{command}");
        assert!(!primary.locked());
        // The tool first, then the edge.
        let mut h = one_block();
        h.app.start(command);
        assert!(vr_handles::describe(&h.app).is_empty(), "{command}: nothing picked, nothing to pull");
        crate::viewport::dialog_pick(&mut h.app, &hit, sel.clone());
        let (then, along, _) = arrow(handle(&vr_handles::describe(&h.app), Field::Primary));
        assert!(near(then, at) && near(along, axis), "{command}: as with the edge selected first: {then:?} along {along:?}");
        // Pulled: the size goes into the field as typing it.
        assert!(vr_handles::drive(&mut h.app, Field::Primary, 3.5, 0.1));
        assert_eq!(blend_fields(&h).0, "3.5 mm", "{command}");
    }
}

/// The headset's tangent-chain preset (Automatic): one edge picked follows its tangent chain,
/// more than one rounds exactly those, whichever came first, the edges or the tool; once the box
/// is changed by hand it is left alone. Set to the tool's own, the box stays as the tool has it,
/// as the desktop's does (nothing but the headset's frame asks the preset).
#[test]
fn tangent_chain_follows_how_many_edges_are_picked_until_changed_by_hand() {
    let mut h = one_block();
    let (edge, side) = top_edges(&h);
    // Both edges selected first, then Fillet: the tool's own box ticked, the preset unticks it.
    h.app.session.selection = vec![edge.1.clone(), side.1.clone()];
    h.app.start("solid.fillet");
    assert!(matches!(blend_fields(&h), (_, false, true, 2)), "the tool's own: {:?}", blend_fields(&h));
    let mut handles = vr_handles::Handles::default();
    assert!(handles.follow_chain(&mut h.app, true));
    assert!(matches!(blend_fields(&h), (_, false, false, 2)), "{:?}", blend_fields(&h));
    assert!(!handles.follow_chain(&mut h.app, true), "set: nothing more to do");
    // Ticked by hand: left so.
    if let Some(Kind::Fillet { chain, .. }) = h.app.dialog.as_mut().map(|d| &mut d.kind) {
        *chain = true;
    }
    assert!(!handles.follow_chain(&mut h.app, true));
    assert!(blend_fields(&h).2, "the hand's choice stays");
    // Closed: the next one is the preset's again. The tool first, then the edges.
    h.app.dialog = None;
    assert!(!handles.follow_chain(&mut h.app, true));
    h.app.session.selection.clear();
    h.app.start("solid.fillet");
    crate::viewport::dialog_pick(&mut h.app, &edge.0, edge.1.clone());
    assert!(!handles.follow_chain(&mut h.app, true));
    assert!(matches!(blend_fields(&h), (_, false, true, 1)), "one edge: its chain, {:?}", blend_fields(&h));
    crate::viewport::dialog_pick(&mut h.app, &side.0, side.1.clone());
    assert!(handles.follow_chain(&mut h.app, true));
    assert!(matches!(blend_fields(&h), (_, false, false, 2)), "two: exactly those, {:?}", blend_fields(&h));
    crate::viewport::dialog_pick(&mut h.app, &side.0, side.1.clone());
    assert!(handles.follow_chain(&mut h.app, true));
    assert!(matches!(blend_fields(&h), (_, false, true, 1)), "one again: its chain, {:?}", blend_fields(&h));
    // The tool's own: Chamfer on both edges stays ticked; Automatic unticks it as for Fillet.
    h.app.dialog = None;
    let mut handles = vr_handles::Handles::default();
    h.app.session.selection = vec![edge.1.clone(), side.1.clone()];
    h.app.start("solid.chamfer");
    assert!(!handles.follow_chain(&mut h.app, false));
    assert!(matches!(blend_fields(&h), (_, true, true, 2)), "{:?}", blend_fields(&h));
    assert!(handles.follow_chain(&mut h.app, true));
    assert!(matches!(blend_fields(&h), (_, true, false, 2)), "{:?}", blend_fields(&h));
    // Out of the box the preset is Automatic, in settings saved before it too; a choice is kept.
    use crate::vr_settings::{TangentChain, VrSettings};
    assert_eq!(VrSettings::default().tangent_chain, TangentChain::Automatic);
    assert!(VrSettings::from_saved(json!({"grid": 0.5})).is_ok_and(|s| s.tangent_chain == TangentChain::Automatic));
    assert!(VrSettings::from_saved(json!({"tangent_chain": "tool_default"})).is_ok_and(|s| s.tangent_chain == TangentChain::ToolDefault));
    assert!(
        VrSettings::from_saved(json!({"tangent_chain": "sometimes", "grid": 0.5}))
            .is_ok_and(|s| s.tangent_chain == TangentChain::Automatic && s.grid == 0.5)
    );
}

/// A size the preview refuses as too large, naming the largest that fits ("the largest radius
/// that fits is 4.5 mm"), bounds the arrow's pull there instead of the tool showing an error, once
/// the preview is back; it is kept for those picks while smaller sizes build, and forgotten for
/// another tool (a chamfer has its own).
#[test]
fn a_size_too_large_bounds_the_handle_at_the_largest_that_fits() {
    let mut h = one_block();
    let ((_, sel), _) = top_edges(&h);
    h.app.session.selection = vec![sel];
    h.app.start("solid.fillet");
    let mut handles = vr_handles::Handles::default();
    let most = |handles: &mut vr_handles::Handles, h: &Harness| handle(&handles.describe(&h.app), Field::Primary).limits.1;
    assert_eq!(most(&mut handles, &h), f64::INFINITY);
    type_size(&mut h, "8 mm");
    let fits = solidcraft_engine::kernel::largest_fit_note("radius", 4.5);
    h.app.preview.error = Some(format!("the fillet is larger than the faces beside its edges allow; {fits}"));
    h.app.preview.busy = true;
    assert_eq!(most(&mut handles, &h), f64::INFINITY, "not while the preview is worked out");
    h.app.preview.busy = false;
    assert_eq!(most(&mut handles, &h), 4.5);
    // The size that fits builds: kept.
    type_size(&mut h, "4.5 mm");
    h.app.preview.error = None;
    assert_eq!(most(&mut handles, &h), 4.5);
    // A named size above the one asked for is no refusal of it.
    let mut fresh = vr_handles::Handles::default();
    h.app.preview.error = Some(format!("the fillet is larger than the faces beside its edges allow; {fits}"));
    type_size(&mut h, "3 mm");
    assert_eq!(most(&mut fresh, &h), f64::INFINITY);
    // A chamfer of the same edge: its own largest, not the fillet's.
    h.app.preview.error = None;
    assert_eq!(handles.switch_blend(&mut h.app), Some(true));
    assert_eq!(most(&mut handles, &h), f64::INFINITY);
}

/// The open Fillet becomes a Chamfer and back (X while the grip pulls, in the headset): the same
/// dialog with its edges, its Tangent Chain and its size; the fillet's own options are kept aside
/// while it is a chamfer and come back with the fillet. Without a Fillet or a Chamfer open,
/// nothing switches.
#[test]
fn a_fillet_switched_to_a_chamfer_keeps_its_edges_and_size_and_back() {
    let mut h = one_block();
    let (edge, side) = top_edges(&h);
    h.app.session.selection = vec![edge.1, side.1];
    h.app.start("solid.fillet");
    type_size(&mut h, "3.5 mm");
    if let Some(d) = h.app.dialog.as_mut() {
        d.extra.insert("fit".into(), json!("reduce"));
    }
    let picks = h.app.dialog.as_ref().map(|d| d.inputs[0].items.clone());
    let mut handles = vr_handles::Handles::default();
    let fillet = arrow(handle(&handles.describe(&h.app), Field::Primary));
    assert_eq!(handles.switch_blend(&mut h.app), Some(true));
    let d = h.app.dialog.as_ref().expect("still open");
    assert_eq!(crate::dialogs::report_title(d), "CHAMFER");
    assert_eq!((blend_fields(&h).0.as_str(), blend_fields(&h).1), ("3.5 mm", true));
    assert_eq!(Some(d.inputs[0].items.clone()), picks, "the same edges");
    assert!(!d.extra.contains_key("fit"), "a chamfer takes no fit: {:?}", d.extra);
    let described = handles.describe(&h.app);
    let chamfer = handle(&described, Field::Primary);
    assert_eq!(chamfer.label, "Distance");
    // Its arrow where the fillet's was, pushed in the same way: the switch keeps the feel.
    let (at, axis, _) = arrow(chamfer);
    assert!(near(at, fillet.0) && near(axis, fillet.1) && axis[2] < 0.0, "{at:?} {axis:?} as the fillet's {fillet:?}");
    assert!(matches!(chamfer.shape, Shape::Arrow { pushed: true, .. }));
    assert_eq!(handles.switch_blend(&mut h.app), Some(false));
    let d = h.app.dialog.as_ref().expect("still open");
    assert_eq!(crate::dialogs::report_title(d), "FILLET");
    assert_eq!((blend_fields(&h).0.as_str(), blend_fields(&h).1), ("3.5 mm", false));
    assert_eq!(d.extra.get("fit"), Some(&json!("reduce")), "the fillet's own options back");
    h.app.dialog = None;
    assert_eq!(handles.switch_blend(&mut h.app), None);
}

/// Which of a radius and a diameter a field holds is told by its label's last word, English or a
/// text's key; nothing is guessed from any other.
#[test]
fn a_label_says_whether_its_field_holds_a_radius_or_a_diameter() {
    use crate::vr_handles::Round;
    for label in ["Radius", "End Radius", "Bend Radius", "Radius 2", "ui.radius", "ui.minor_radius"] {
        assert_eq!(Round::of_label(label), Some(Round::Radius), "{label}");
    }
    for label in ["Diameter", "Hole Diameter", "Counterbore Ø", "ui.top_diameter", "shaft_spline.major_diameter"] {
        assert_eq!(Round::of_label(label), Some(Round::Diameter), "{label}");
    }
    for label in ["", "Distance", "Chord length", "ui.radius_gauge", "Diameters", "Radius tolerance", "12", "Rayon"] {
        assert_eq!(Round::of_label(label), None, "{label}");
    }
}
