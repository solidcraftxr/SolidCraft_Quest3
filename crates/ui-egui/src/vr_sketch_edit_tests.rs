//! Editing and dimensioning the open sketch with the headset's grab sphere (`vr_sketch_edit`):
//! what the sphere is on, decided on the sketch's exact geometry; a point dragged as the mouse
//! drags it; a dimension placed, changed, kept or taken back as the Dimension tool's; and an
//! existing dimension's value changed in one undo step.

use crate::scenario::Harness;
use crate::vr_sketch_edit::{self as edit, On, Refused, Signs};
use serde_json::json;
use solidcore_record::{Seg2, Vec2};
use solidcraft_engine::Sel;
use solidcraft_engine::geom::prelude::*;
use solidcraft_engine::sketch::{ConstraintKind, CurveKind, Sketch};

/// A sketch open on XY with a line from (0, 0) to (20, 0) and a circle of radius 5 about
/// (40, 0).
fn sketched() -> Harness {
    let mut h = Harness::new();
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.settle();
    h.app.run("sketch.line", json!({"points":[[0,0],[20,0]]})).unwrap();
    h.app.run("sketch.circle.center", json!({"center":[40,0],"radius":5})).unwrap();
    h.settle();
    assert!(edit::open(&h.app).is_some(), "the sketch is open for the hand");
    h
}

/// The open sketch as solved now.
fn sketch(h: &Harness) -> Sketch {
    let sid = h.app.session.active_sketch.unwrap();
    crate::open_meshing::session_world(&h.app.session).sketch(sid).unwrap().sketch.clone()
}

/// The id of the open sketch's first curve of the kind `line` says (a line, else a circle).
fn curve(h: &Harness, line: bool) -> String {
    let sk = sketch(h);
    sk.curves.iter().find(|c| matches!(c.kind, CurveKind::Line { .. }) == line && !c.construction).unwrap().id.clone()
}

/// The id of the open sketch's point at `at`.
fn point_at(h: &Harness, at: [f64; 2]) -> String {
    let sk = sketch(h);
    sk.points.iter().find(|p| p.pos.dist(Vec2::new(at[0], at[1])) < 1e-6).unwrap().id.clone()
}

/// The length of the open sketch's line `id`.
fn length(h: &Harness, id: &str) -> f64 {
    let sk = sketch(h);
    let i = sk.curve_index(id).unwrap();
    let CurveKind::Line { a, b } = sk.curves[i].kind else { panic!("not a line") };
    sk.point(a).unwrap().dist(sk.point(b).unwrap())
}

/// The dimensions of the open sketch's model: their constraints.
fn dimension_count(h: &Harness) -> usize {
    let sk = sketch(h);
    sk.constraints.iter().filter(|c| c.kind.value().is_some()).count()
}

/// A point anywhere in the ball wins over the curves that meet there; else the curve the ball
/// reaches, measured on its exact shape (off the plane too); else nothing. What it was on is held
/// a little past its reach.
#[test]
fn the_sphere_is_on_a_point_before_a_curve_on_the_exact_geometry() {
    let h = sketched();
    let line = curve(&h, true);
    let circle = curve(&h, false);
    let end = point_at(&h, [20.0, 0.0]);
    let on = |centre: [f64; 3], held: Option<&On>| edit::touched(&h.app, centre, 2.0, &Signs::default(), held);
    assert!(matches!(on([19.0, 1.0, 0.5], None), Some(On::Point { id, .. }) if id == end), "the line's end: {:?}", on([19.0, 1.0, 0.5], None));
    match on([10.0, 1.0, 1.0], None) {
        Some(On::Curve { id, straight, at }) => {
            assert_eq!((id.as_str(), straight), (line.as_str(), true));
            assert!((at[0] - 10.0).abs() < 1e-9 && at[1].abs() < 1e-9 && at[2].abs() < 1e-9, "its nearest point: {at:?}");
        }
        other => panic!("the line: {other:?}"),
    }
    match on([40.0, 6.5, 0.0], None) {
        Some(On::Curve { id, straight, at }) => {
            assert_eq!((id.as_str(), straight), (circle.as_str(), false), "the circle's edge, 1.5 off it");
            assert!((at[1] - 5.0).abs() < 1e-9, "{at:?}");
        }
        other => panic!("the circle: {other:?}"),
    }
    assert_eq!(on([10.0, 5.0, 0.0], None), None, "beside the line");
    assert_eq!(on([10.0, 0.0, 3.0], None), None, "3 off the plane, past the radius");
    // Held: 2.5 off the line is past its reach, within one and a half radii.
    let held = on([10.0, 1.0, 0.0], None);
    assert!(matches!(on([10.0, 2.5, 0.0], held.as_ref()), Some(On::Curve { .. })), "held");
    assert_eq!(on([10.0, 3.5, 0.0], held.as_ref()), None, "past the hold");
    assert_eq!(edit::touched(&h.app, [f64::NAN; 3], 2.0, &Signs::default(), None), None, "a middle that is no point");
}

/// What a press takes with what the sphere is on, by the sphere's size: nothing more at the
/// smallest; every point and every curve in the ball at the next; at the largest also every closed
/// shape the ball is over, its middle in it or its boundary within the ball (on the exact circle),
/// and none the ball misses.
#[test]
fn within_takes_more_kinds_as_the_sphere_grows() {
    use edit::Choice::{Everything, One, PointsAndCurves};
    let h = sketched();
    let (line, circle, end) = (curve(&h, true), curve(&h, false), point_at(&h, [20.0, 0.0]));
    let kinds = |ons: &[On]| ons.iter().map(|o| (o.kind(), o.id().to_string())).collect::<Vec<_>>();
    let by_the_end = [19.0, 0.5, 0.0];
    assert!(edit::within(&h.app, by_the_end, 2.0, One).is_empty(), "the smallest takes one thing");
    assert_eq!(kinds(&edit::within(&h.app, by_the_end, 2.0, PointsAndCurves)), vec![("point", end.clone()), ("curve", line.clone())]);
    assert_eq!(kinds(&edit::within(&h.app, by_the_end, 2.0, Everything)), vec![("point", end), ("curve", line)], "over no closed shape");
    // Outside the circle, 1 off its edge: the circle, and at the largest the disc it bounds.
    let by_the_edge = [46.0, 0.0, 0.0];
    assert_eq!(kinds(&edit::within(&h.app, by_the_edge, 2.0, PointsAndCurves)), vec![("curve", circle.clone())]);
    let largest = edit::within(&h.app, by_the_edge, 2.0, Everything);
    match largest.as_slice() {
        [On::Curve { id, .. }, On::Profile { index: 0, at, .. }] => {
            assert_eq!(*id, circle);
            assert!((at[0] - 45.0).abs() < 1e-9 && at[1].abs() < 1e-9, "where its boundary is nearest: {at:?}");
        }
        other => panic!("the circle and its disc: {other:?}"),
    }
    // Over the disc, clear of its edge and its centre: the disc alone.
    assert!(matches!(edit::within(&h.app, [42.5, 0.0, 0.5], 2.0, Everything).as_slice(), [On::Profile { index: 0, .. }]));
    assert!(edit::within(&h.app, [42.5, 0.0, 0.5], 2.0, PointsAndCurves).is_empty(), "the next size takes no shape");
    assert!(edit::within(&h.app, [42.5, 0.0, 3.0], 2.0, Everything).is_empty(), "off the plane past the radius");
    assert!(edit::within(&h.app, [48.0, 0.0, 0.0], 2.0, Everything).is_empty(), "beside the circle past the radius");
}

/// A dimension's value is drawn where the window lays it out and is touched within its reach,
/// after the points and the curves.
#[test]
fn a_dimensions_value_is_touched_after_the_geometry() {
    let mut h = sketched();
    let line = curve(&h, true);
    h.app.run("sketch.dimension", json!({"entities":[line]})).unwrap();
    h.settle();
    let dims = edit::dimensions(&h.app, 0.1, None);
    assert_eq!(dims.len(), 1, "{dims:?}");
    let d = &dims[0];
    assert!(d.param.is_some() && !d.driven && d.text.contains("20"), "{d:?}");
    assert!(!d.lines.is_empty(), "its lines");
    assert!((d.at[0] - 10.0).abs() < 1.0 && d.at[1].abs() > 0.5, "over the line's middle, off it: {:?}", d.at);
    let signs = |text_reach: f64| Signs { dims: &dims, text_reach, ..Signs::default() };
    let on = edit::touched(&h.app, d.at, 1.0, &signs(0.5), None);
    assert!(matches!(&on, Some(On::Dimension { id, .. }) if *id == d.id), "{on:?}");
    let beside = [d.at[0], d.at[1] + if d.at[1] > 0.0 { 1.4 } else { -1.4 }, 0.0];
    assert!(matches!(edit::touched(&h.app, beside, 1.0, &signs(0.5), None), Some(On::Dimension { .. })), "within the reach past the radius");
    assert_eq!(edit::touched(&h.app, beside, 1.0, &signs(0.0), None), None);
    // A sketch that hides its dimensions shows only the one being placed.
    h.app.run("sketch.options", json!({"show_dimensions": false})).unwrap();
    assert!(edit::dimensions(&h.app, 0.1, None).is_empty());
    assert_eq!(edit::dimensions(&h.app, 0.1, Some(&d.id)).len(), 1);
}

/// With the undo history full (it keeps `MAX_UNDO` steps and drops the oldest for each one
/// more), a drag is still one undo step: one undo takes the whole of it back. It left a step for
/// every frame, and pushed a real step out for each (`undo_room`).
#[test]
fn a_drag_is_one_undo_step_with_the_undo_history_full() {
    let mut h = sketched();
    let end = point_at(&h, [20.0, 0.0]);
    let mut k = 0.0;
    while h.app.session.undo.len() < solidcraft_engine::MAX_UNDO {
        k += 1.0;
        h.app.run("sketch.point", json!({"point": [100.0 + k, 80.0]})).unwrap();
    }
    let last = h.app.session.undo.last().map(|step| step.label.clone());
    let on = On::Point { id: end.clone(), at: [20.0, 0.0, 0.0] };
    let mut drag = edit::drag_start(&h.app, &on, [20.0, 0.0, 0.0]).expect("a point is dragged");
    for frame in 1..=6 {
        edit::drag_to(&mut h.app, &mut drag, [20.0 + f64::from(frame), 2.0, 0.0], None, None, None);
    }
    edit::drag_end(&mut h.app, drag);
    let steps = &h.app.session.undo;
    assert_eq!(steps.len(), solidcraft_engine::MAX_UNDO, "still full");
    assert_eq!(steps.iter().rev().nth(1).map(|step| step.label.clone()), last, "under the drag's step, the step before it");
    h.app.run("edit.undo", json!({})).unwrap();
    let sk = sketch(&h);
    let at = sk.resolve_point(&end).and_then(|i| sk.point(i)).unwrap();
    assert!(at.dist(Vec2::new(20.0, 0.0)) < 1e-6, "one undo takes the whole drag back: {at:?}");
}

/// A point dragged follows the hand's foot on the plane from where it was taken, the solver
/// keeping the rest; the whole drag is one undo step, and its end lets the model follow.
#[test]
fn a_point_dragged_by_the_hand_moves_in_one_undo_step() {
    let mut h = sketched();
    let end = point_at(&h, [20.0, 0.0]);
    let depth = h.app.session.undo.len();
    let on = On::Point { id: end.clone(), at: [20.0, 0.0, 0.0] };
    // Taken 1 mm beside the point: it keeps that way from the hand.
    let mut drag = edit::drag_start(&h.app, &on, [21.0, 0.0, 4.0]).expect("a point is dragged");
    assert!(drag.point());
    edit::drag_to(&mut h.app, &mut drag, [24.0, 3.0, 2.0], None, None, None);
    edit::drag_to(&mut h.app, &mut drag, [26.0, 5.0, -1.0], None, Some(30.0), None);
    assert_eq!(drag.turned(), 0.0, "a point alone has nothing to turn");
    edit::drag_end(&mut h.app, drag);
    let sk = sketch(&h);
    let at = sk.resolve_point(&end).and_then(|i| sk.point(i)).unwrap();
    assert!(at.dist(Vec2::new(25.0, 5.0)) < 1e-6, "the hand's foot less the 1 mm it was taken beside: {at:?}");
    assert_eq!(h.app.session.undo.len(), depth + 1, "one undo step");
    // On a grid: the target goes to the nearest whole millimetre.
    let on = On::Point { id: end.clone(), at: [25.0, 5.0, 0.0] };
    let mut drag = edit::drag_start(&h.app, &on, [25.0, 5.0, 0.0]).unwrap();
    edit::drag_to(&mut h.app, &mut drag, [27.3, 6.6, 0.0], Some(1.0), None, None);
    assert_eq!(drag.to(), Some([27.0, 7.0]));
    edit::drag_end(&mut h.app, drag);
    assert!(edit::drag_start(&h.app, &On::Dimension { id: "d".into(), at: [0.0; 3] }, [0.0; 3]).is_none(), "a value is not dragged");
}

/// A line dragged with a turn moves with the hand and turns about where the hand took hold, all
/// in the drag's one undo step; the turn asked for is made once, what is left of it on the next
/// frame. A line held horizontal moves and does not turn.
#[test]
fn a_dragged_line_turns_about_the_grab_as_far_as_its_constraints_let_it() {
    let mut h = sketched();
    h.app.run("sketch.line", json!({"points":[[30,40],[50,45]]})).unwrap();
    h.settle();
    let sk = sketch(&h);
    let line = sk.curves.last().unwrap().id.clone();
    let ends = |h: &Harness| {
        let sk = sketch(h);
        let CurveKind::Line { a, b } = sk.curves[sk.curve_index(&line).unwrap()].kind else { panic!("a line") };
        (sk.point(a).unwrap(), sk.point(b).unwrap())
    };
    let depth = h.app.session.undo.len();
    let on = On::Curve { id: line.clone(), straight: true, at: [40.0, 42.5, 0.0] };
    let mut drag = edit::drag_start(&h.app, &on, [40.0, 42.5, 0.0]).unwrap();
    assert!(drag.turns());
    edit::drag_to(&mut h.app, &mut drag, [45.0, 52.5, 0.0], None, Some(90.0), None);
    assert!((drag.turned() - 90.0).abs() < 1e-9, "{}", drag.turned());
    edit::drag_to(&mut h.app, &mut drag, [45.0, 52.5, 0.0], None, Some(90.0), None);
    assert!((drag.turned() - 90.0).abs() < 1e-9, "made once");
    edit::drag_end(&mut h.app, drag);
    // Moved by (5, 10), then a quarter turn about the hand's hold, (45, 52.5).
    let (a, b) = ends(&h);
    assert!(a.dist(Vec2::new(47.5, 42.5)) < 1e-6 && b.dist(Vec2::new(42.5, 62.5)) < 1e-6, "{a:?} {b:?}");
    assert_eq!(h.app.session.undo.len(), depth + 1, "one undo step");
    // Held horizontal: it moves and does not turn.
    h.app.run("sketch.line", json!({"points":[[30,80],[50,80]], "connect": false})).unwrap();
    h.settle();
    let level = sketch(&h).curves.last().unwrap().id.clone();
    h.app.run("sketch.constraint.horizontal_vertical", json!({"line": level})).unwrap();
    h.settle();
    let on = On::Curve { id: level.clone(), straight: true, at: [40.0, 80.0, 0.0] };
    let mut drag = edit::drag_start(&h.app, &on, [40.0, 80.0, 0.0]).unwrap();
    edit::drag_to(&mut h.app, &mut drag, [40.0, 85.0, 0.0], None, Some(30.0), None);
    assert_eq!(drag.turned(), 0.0);
    edit::drag_end(&mut h.app, drag);
    let sk = sketch(&h);
    let CurveKind::Line { a, b } = sk.curves[sk.curve_index(&level).unwrap()].kind else { panic!("a line") };
    let (a, b) = (sk.point(a).unwrap(), sk.point(b).unwrap());
    assert!((a.y - 85.0).abs() < 1e-6 && (b.y - 85.0).abs() < 1e-6, "moved, still level: {a:?} {b:?}");
}

/// A new dimension is placed at what it measures, placed again at the values the hand gives it
/// (the sketch solving at each), and taken back to the design before it; kept, it is one undo step.
#[test]
fn a_dimension_placed_by_hand_is_changed_kept_or_taken_back() {
    let mut h = sketched();
    let line = curve(&h, true);
    let depth = h.app.session.undo.len();
    let mut draft = edit::begin_draft(&mut h.app, vec![json!(line)]).expect("a line has a length");
    assert!(draft.param.is_some() && draft.current(&h.app));
    assert_eq!(dimension_count(&h), 1);
    let number = edit::draft_number(&h.app, &draft).unwrap();
    assert!((number.literal.number - 20.0).abs() < 1e-6, "{number:?}");
    edit::set_draft_value(&mut h.app, &mut draft, "30 mm").unwrap();
    assert!((length(&h, &line) - 30.0).abs() < 1e-6, "solved at the value");
    assert_eq!(h.app.session.undo.len(), depth + 1, "one step while it is placed");
    // A value the sketch cannot take leaves the one it took.
    assert!(edit::set_draft_value(&mut h.app, &mut draft, "0 mm").is_err());
    assert!((length(&h, &line) - 30.0).abs() < 1e-6, "still 30");
    edit::cancel_draft(&mut h.app, draft);
    assert_eq!(dimension_count(&h), 0, "taken back");
    assert!((length(&h, &line) - 20.0).abs() < 1e-6, "as it was");
    assert_eq!(h.app.session.undo.len(), depth);
    // Kept: one undo step, which undo takes back.
    let mut draft = edit::begin_draft(&mut h.app, vec![json!(line)]).unwrap();
    edit::set_draft_value(&mut h.app, &mut draft, "25 mm").unwrap();
    edit::accept_draft(&mut h.app, draft);
    assert_eq!((dimension_count(&h), h.app.session.undo.len()), (1, depth + 1));
    assert!((length(&h, &line) - 25.0).abs() < 1e-6);
    h.app.run("edit.undo", json!({})).unwrap();
    assert_eq!(dimension_count(&h), 0);
    // Two picks: the distance between the line's ends; something changing the design under a
    // draft leaves it as it is.
    let (a, b) = (point_at(&h, [0.0, 0.0]), point_at(&h, [20.0, 0.0]));
    let draft = edit::begin_draft(&mut h.app, vec![json!(a), json!(b)]).unwrap();
    let sk = sketch(&h);
    let c = sk.constraints.iter().find(|c| c.id == draft.constraint).unwrap();
    assert!(matches!(c.kind, ConstraintKind::Distance { .. } | ConstraintKind::DistanceX { .. }), "{:?}", c.kind);
    h.app.run("sketch.line", json!({"points":[[0,10],[5,10]]})).unwrap();
    assert!(!draft.current(&h.app));
    edit::cancel_draft(&mut h.app, draft);
    assert_eq!(dimension_count(&h), 1, "kept: the design moved on");
}

/// An existing dimension's value written by the hand goes in as typed and solves the sketch; the
/// whole change is one undo step. A driven dimension has no value to change.
#[test]
fn an_existing_dimensions_value_changes_in_one_undo_step() {
    let mut h = sketched();
    let line = curve(&h, true);
    h.app.run("sketch.dimension", json!({"entities":[line],"value":"20 mm"})).unwrap();
    let id = sketch(&h).constraints.iter().find(|c| c.param.is_some()).unwrap().id.clone();
    let number = edit::number(&h.app, &id).unwrap();
    assert_eq!((number.literal.number, number.literal.unit.trim()), (20.0, "mm"));
    let mut depth = h.app.session.undo.len();
    assert!(edit::write(&mut h.app, &number.param, 22.5, 0.1, &number.literal, &mut depth));
    assert!(edit::write(&mut h.app, &number.param, 26.0, 0.1, &number.literal, &mut depth));
    assert!((length(&h, &line) - 26.0).abs() < 1e-6);
    assert_eq!(h.app.session.undo.len(), depth + 1);
    assert_eq!(h.app.session.doc.param(&number.param).unwrap().expr, "26.0 mm");
    let circle = curve(&h, false);
    h.app.run("sketch.dimension", json!({"entities":[circle],"driven":true})).unwrap();
    let driven = sketch(&h).constraints.iter().find(|c| c.driven).unwrap().id.clone();
    assert_eq!(edit::number(&h.app, &driven), Err(Refused::Driven));
}

/// A 40 x 20 x 10 block from the origin, and a sketch open on XY (the block's bottom face's plane)
/// with a point `p` at (3, 30) and a point `q` beside the block's bottom front edge, at (20, 1).
fn on_a_block() -> Harness {
    let mut h = Harness::new();
    h.app.run("solid.box", json!({"length": 40, "width": 20, "height": 10})).unwrap();
    h.settle();
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.settle();
    h.app.run("sketch.point", json!({"point": [3, 30], "id": "p"})).unwrap();
    h.app.run("sketch.point", json!({"point": [20, 1], "id": "q"})).unwrap();
    h.settle();
    assert!(edit::open(&h.app).is_some());
    h
}

/// With nothing of the sketch in the sphere, it is on the block's corner (first) or its edge,
/// decided on the body's exact B-rep; a sketch point in the sphere comes first. Nothing of the
/// body is projected while it is only touched; selected, the edge and the corner land on the
/// sketch's plane where a relation would project them (the top front edge along the bottom front
/// one), with nothing added to the sketch. Selected with a sketch point, the corner takes
/// Coincident (the command projecting it), which ties the point to it; a dimension takes the
/// body's edge as one of its two.
#[test]
fn the_sphere_takes_a_bodys_corner_or_edge_for_a_relation() {
    let mut h = on_a_block();
    let touched = |h: &Harness, at: [f64; 3]| edit::touched(&h.app, at, 2.0, &Signs::default(), None);
    let edge = touched(&h, [20.0, -0.5, 10.5]).expect("the top front edge");
    assert!(
        matches!(&edge, On::Model { corner: false, at, .. } if (at[0] - 20.0).abs() < 1e-6 && at[1].abs() < 1e-6 && (at[2] - 10.0).abs() < 1e-6),
        "{edge:?}"
    );
    assert!(!edit::model_path(&h.app, &edge).is_empty());
    assert!(edit::selected_projections(&h.app).is_empty(), "touched only: nothing projected");
    let corner = touched(&h, [39.0, -0.5, 10.5]).expect("the top front corner");
    assert!(
        matches!(&corner, On::Model { corner: true, at, .. } if (at[0] - 40.0).abs() < 1e-6 && at[1].abs() < 1e-6 && (at[2] - 10.0).abs() < 1e-6),
        "{corner:?}"
    );
    assert!(edit::drag_start(&h.app, &corner, [40.0, 0.0, 10.0]).is_none(), "never dragged");
    assert!(matches!(touched(&h, [20.0, 0.5, 0.0]), Some(On::Point { id, .. }) if id == "q"), "the sketch's point first");
    assert_eq!(touched(&h, [20.0, 40.0, 0.0]), None, "clear of both");
    // Selected, the edge lands along the bottom front edge and the corner on its foot; nothing is
    // added to the sketch for it.
    let links = sketch(&h).links.len();
    assert!(edit::select(&mut h.app, &edge, false));
    let lands = edit::selected_projections(&h.app);
    assert_eq!(lands.len(), 1, "{lands:?}");
    assert!(lands[0].len() >= 2 && lands[0].iter().all(|p| p[1].abs() < 1e-6 && p[2].abs() < 1e-6), "{lands:?}");
    assert!(edit::select(&mut h.app, &corner, false));
    assert!(
        matches!(edit::selected_projections(&h.app).as_slice(), [p] if p.len() == 1 && (p[0][0] - 40.0).abs() < 1e-6 && p[0][1].abs() < 1e-6),
        "a point"
    );
    assert_eq!(sketch(&h).links.len(), links, "nothing projected into the sketch");
    // Selected with a sketch point: Coincident, which ties the point to the corner.
    let p = On::Point { id: "p".into(), at: [3.0, 30.0, 0.0] };
    assert!(edit::select(&mut h.app, &p, false));
    assert!(edit::select(&mut h.app, &corner, true));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::SketchPoint { .. }, Sel::Vertex { .. }]), "{:?}", h.app.session.selection);
    let params =
        solidcraft_engine::find_command("sketch.constraint.coincident").and_then(|c| c.for_selection(&h.app.session)).expect("Coincident fits");
    h.app.run("sketch.constraint.coincident", params).unwrap();
    h.settle();
    let at = sketch(&h).resolve_point("p").and_then(|i| sketch(&h).point(i)).unwrap();
    assert!(at.dist(Vec2::new(40.0, 0.0)) < 1e-6, "on the corner, as it lands on the plane: {at:?}");
    // A dimension from `q` to the body's top front edge: their distance.
    let q = On::Point { id: "q".into(), at: [20.0, 1.0, 0.0] };
    let entities = [&q, &edge].map(|on| edit::entity(&h.app, on).expect("an entity")).to_vec();
    assert_eq!(entities[1].get("edge").and_then(|e| e.as_array()).map(Vec::len), Some(3), "{entities:?}");
    let draft = edit::begin_draft(&mut h.app, entities).expect("a distance");
    let sk = sketch(&h);
    let c = sk.constraints.iter().find(|c| c.id == draft.constraint).unwrap();
    assert!(matches!(c.kind, ConstraintKind::PointLineDistance { .. } | ConstraintKind::DistanceY { .. }), "{:?}", c.kind);
    assert!((c.kind.value().unwrap().abs() - 1.0).abs() < 1e-6, "{:?}", c.kind);
    edit::cancel_draft(&mut h.app, draft);
}

/// A press that did not move selects what the sphere is on, as a click in the window does: alone,
/// or added (with the left grip held), where adding what is selected already drops nothing.
/// Several things taken together are selected the same way, in one go.
#[test]
fn a_press_selects_what_the_sphere_is_on() {
    let mut h = sketched();
    let line = curve(&h, true);
    let end = On::Point { id: point_at(&h, [20.0, 0.0]), at: [20.0, 0.0, 0.0] };
    let on_line = On::Curve { id: line.clone(), straight: true, at: [10.0, 0.0, 0.0] };
    assert!(edit::select(&mut h.app, &on_line, false));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::SketchCurve { id, .. }] if *id == line), "{:?}", h.app.session.selection);
    assert!(edit::select(&mut h.app, &end, true));
    assert_eq!(h.app.session.selection.len(), 2, "added");
    assert!(edit::select(&mut h.app, &end, true), "added again, still in");
    assert_eq!(h.app.session.selection.len(), 2, "and nothing dropped");
    assert!(edit::selected(&h.app, &on_line) && edit::selected(&h.app, &end));
    let start = On::Point { id: point_at(&h, [0.0, 0.0]), at: [0.0; 3] };
    assert!(edit::select(&mut h.app, &start, false));
    assert_eq!(h.app.session.selection.len(), 1, "alone");
    assert!(!edit::selected(&h.app, &end));
    edit::select_together(&mut h.app, &[on_line.clone(), end.clone(), start.clone()], true);
    assert_eq!(h.app.session.selection.len(), 3, "added together, the start not twice: {:?}", h.app.session.selection);
    edit::select_together(&mut h.app, &[on_line.clone(), end.clone()], false);
    assert_eq!(h.app.session.selection.len(), 2, "in place of the selection");
    assert!(!edit::selected(&h.app, &start));
    // Taken out again, one of them: the other stays.
    edit::deselect(&mut h.app, std::slice::from_ref(&end));
    assert_eq!(h.app.session.selection.len(), 1, "{:?}", h.app.session.selection);
    assert!(edit::selected(&h.app, &on_line) && !edit::selected(&h.app, &end));
    edit::deselect(&mut h.app, std::slice::from_ref(&end));
    assert_eq!(h.app.session.selection.len(), 1, "what is not selected stays out, the rest in");
    edit::deselect(&mut h.app, &[on_line]);
    assert!(h.app.session.selection.is_empty());
}

/// A circle's centre is drawn as the window draws its points (free until constrained, ringed while
/// its circle is selected), is a point the sphere is on, and dragged takes the circle with it; the
/// sketch's origin stands at its plane's origin along its X and Y.
#[test]
fn a_circles_centre_is_drawn_and_dragged_as_a_point() {
    let mut h = sketched();
    let circle = curve(&h, false);
    let centre = point_at(&h, [40.0, 0.0]);
    let shown = edit::centres(&h.app);
    assert_eq!(shown.len(), 1, "the circle's centre alone: {shown:?}");
    assert_eq!((shown[0].id.as_str(), shown[0].at, shown[0].selected), (centre.as_str(), [40.0, 0.0, 0.0], false));
    assert_eq!(shown[0].colour, solidcraft_theme::Tokens::get().sketch_point_free, "not constrained yet");
    edit::select(&mut h.app, &On::Curve { id: circle.clone(), straight: false, at: [45.0, 0.0, 0.0] }, false);
    assert!(edit::centres(&h.app)[0].selected, "its circle is selected");
    let on = edit::touched(&h.app, [40.5, 0.5, 0.0], 2.0, &Signs::default(), None);
    assert!(matches!(&on, Some(On::Point { id, .. }) if *id == centre), "{on:?}");
    let mut drag = edit::drag_start(&h.app, &On::Point { id: centre.clone(), at: [40.0, 0.0, 0.0] }, [40.0, 0.0, 0.0]).unwrap();
    edit::drag_to(&mut h.app, &mut drag, [45.0, 3.0, 0.0], None, None, None);
    edit::drag_end(&mut h.app, drag);
    let sk = sketch(&h);
    let at = sk.center(sk.curve_index(&circle).unwrap()).unwrap();
    assert!(at.dist(Vec2::new(45.0, 3.0)) < 1e-6, "the circle went with its centre: {at:?}");
    assert_eq!(edit::origin(&h.app), Some(([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0])));
}

/// A relation's glyph stands where the window lays it out (by the point it fixes, up and to the
/// right of it), coloured as the window colours it; the sphere is on it after the geometry; a
/// press selects it as a click on the glyph does, and it lights what it ties; held on it, delete
/// takes the relation away as the window's Delete on its glyph does, in one undo step. A sketch
/// that hides its constraints shows none.
#[test]
fn a_relations_glyph_is_shown_touched_selected_and_deleted() {
    let mut h = sketched();
    let centre = point_at(&h, [40.0, 0.0]);
    let before = edit::glyphs(&h.app, 2.0, &[], None).len();
    h.app.run("sketch.constraint.fix", json!({"entity": centre})).unwrap();
    let glyphs = edit::glyphs(&h.app, 2.0, &[], None);
    assert_eq!(glyphs.len(), before + 1, "{glyphs:?}");
    let sk = sketch(&h);
    let fix = glyphs.iter().find(|g| sk.constraints.iter().any(|c| c.id == g.id && matches!(c.kind, ConstraintKind::Fix { .. }))).unwrap().clone();
    assert!((fix.at[0] - (40.0 + 0.7 * 1.8)).abs() < 1e-6 && (fix.at[1] - 0.7 * 1.8).abs() < 1e-6, "beside its point: {:?}", fix.at);
    assert_eq!(fix.base, [40.0, 0.0, 0.0]);
    let t = solidcraft_theme::Tokens::get();
    assert_eq!((fix.glyph.fill, fix.glyph.edge), (t.glyph_bg, t.glyph_edge));
    assert!(fix.glyph.icon.is_some(), "the window's own icon for a Fix");
    let signs = Signs { glyphs: &glyphs, glyph_reach: 1.2, ..Signs::default() };
    let on = edit::touched(&h.app, fix.at, 0.5, &signs, None);
    assert_eq!(on, Some(On::Glyph { id: fix.id.clone(), at: fix.at }));
    let beside = [fix.at[0] + 1.0, fix.at[1], fix.at[2]];
    assert!(matches!(edit::touched(&h.app, beside, 0.5, &signs, None), Some(On::Glyph { .. })), "within its reach past the ball");
    let past = edit::touched(&h.app, beside, 0.5, &Signs { glyph_reach: 0.0, ..signs }, None);
    assert!(matches!(past, Some(On::Profile { .. })), "out of the glyph's reach: the circle's closed shape it is over: {past:?}");
    let on = on.unwrap();
    assert!(edit::select(&mut h.app, &on, false));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::SketchConstraint { id }] if *id == fix.id));
    let lit = edit::glyphs(&h.app, 2.0, &[], None).into_iter().find(|g| g.id == fix.id).unwrap();
    assert_eq!(lit.glyph.fill, t.accent_soft, "selected, as the window lights it");
    assert_eq!(edit::glyph_ties(&h.app, &fix.id), (Vec::new(), vec![[40.0, 0.0, 0.0]]));
    let depth = h.app.session.undo.len();
    assert!(edit::delete(&mut h.app, &on).is_ok());
    assert!(!sketch(&h).constraints.iter().any(|c| c.id == fix.id), "the relation is gone");
    assert_eq!(h.app.session.undo.len(), depth + 1);
    assert!(h.app.session.selection.is_empty(), "the selection went with it");
    h.app.run("sketch.constraint.fix", json!({"entity": centre})).unwrap();
    h.app.run("sketch.options", json!({"show_constraints": false})).unwrap();
    assert!(edit::glyphs(&h.app, 2.0, &[], None).is_empty());
}

/// Held on a curve or a dimension, delete takes it away in one undo step; held on one of the
/// selection (picked as the window's clicks pick, so its constraint commands take it as it is),
/// the whole selection goes.
#[test]
fn what_the_grip_holds_is_deleted_alone_or_with_the_selection() {
    let mut h = sketched();
    let circle = curve(&h, false);
    let depth = h.app.session.undo.len();
    assert_eq!(edit::delete(&mut h.app, &On::Curve { id: circle.clone(), straight: false, at: [45.0, 0.0, 0.0] }), Ok(1));
    assert!(sketch(&h).curve_index(&circle).is_none());
    assert_eq!(h.app.session.undo.len(), depth + 1, "one undo step");
    h.app.run("sketch.line", json!({"points":[[0,10],[20,10]]})).unwrap();
    let lines: Vec<String> = sketch(&h).curves.iter().filter(|c| matches!(c.kind, CurveKind::Line { .. })).map(|c| c.id.clone()).collect();
    assert_eq!(lines.len(), 2);
    edit::select(&mut h.app, &On::Curve { id: lines[0].clone(), straight: true, at: [10.0, 0.0, 0.0] }, false);
    edit::select(&mut h.app, &On::Curve { id: lines[1].clone(), straight: true, at: [10.0, 10.0, 0.0] }, true);
    assert!(
        matches!(h.app.session.selection.as_slice(), [Sel::SketchCurve { id: a, .. }, Sel::SketchCurve { id: b, .. }] if *a == lines[0] && *b == lines[1]),
        "the window's own items: {:?}",
        h.app.session.selection
    );
    assert_eq!(edit::delete(&mut h.app, &On::Curve { id: lines[1].clone(), straight: true, at: [10.0, 10.0, 0.0] }), Ok(2));
    assert!(sketch(&h).curves.iter().all(|c| !matches!(c.kind, CurveKind::Line { .. })), "both lines");
    assert!(h.app.session.selection.is_empty());
    h.app.run("sketch.line", json!({"points":[[0,20],[20,20]]})).unwrap();
    let line = curve(&h, true);
    h.app.run("sketch.dimension", json!({"entities":[line]})).unwrap();
    let dimension = sketch(&h).constraints.iter().find(|c| c.param.is_some()).unwrap().id.clone();
    assert_eq!(edit::delete(&mut h.app, &On::Dimension { id: dimension.clone(), at: [0.0; 3] }), Ok(1));
    assert!(!sketch(&h).constraints.iter().any(|c| c.id == dimension));
}

/// The nearest point of a free-form piece is found on the piece itself: the top of a symmetric
/// cubic, and a quarter circle's point toward a far corner.
#[test]
fn the_nearest_point_of_a_free_form_piece_is_on_the_piece() {
    let v = |x: f64, y: f64| Vec2::new(x, y);
    let cubic = Seg2::Cubic { p0: v(0.0, 0.0), p1: v(0.0, 10.0), p2: v(10.0, 10.0), p3: v(10.0, 0.0) };
    let top = edit::nearest_on_piece(&cubic, v(5.0, 20.0)).unwrap();
    assert!(top.dist(v(5.0, 7.5)) < 1e-6, "{top:?}");
    let quarter = Seg2::Conic { a: v(1.0, 0.0), apex: v(1.0, 1.0), b: v(0.0, 1.0), w: std::f64::consts::FRAC_1_SQRT_2 };
    let toward = edit::nearest_on_piece(&quarter, v(2.0, 2.0)).unwrap();
    let half = std::f64::consts::FRAC_1_SQRT_2;
    assert!(toward.dist(v(half, half)) < 1e-6, "{toward:?}");
    let arc = Seg2::Arc { center: v(0.0, 0.0), radius: 1.0, start: 0.0, sweep: std::f64::consts::FRAC_PI_2 };
    assert!(edit::nearest_on_piece(&arc, v(0.5, -2.0)).unwrap().dist(v(1.0, 0.0)) < 1e-9, "past its ends: the nearer end");
    assert!(edit::nearest_on_piece(&arc, v(2.0, 2.0)).unwrap().dist(v(half, half)) < 1e-9, "within its sweep: toward the point");
}

/// A dimension's value follows the hand the way the end it moves goes, found by solving it a little
/// grown on a copy (nothing lands in the design or its undo): a rectangle's height with its top
/// side fixed grows downward (its bottom moves), with its bottom side fixed upward, the end going
/// as far as the hand either way.
#[test]
fn a_dimensions_value_grows_the_way_the_end_it_moves_goes() {
    for (fixed_y, grows_up) in [(30.0, false), (10.0, true)] {
        let mut h = Harness::new();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.settle();
        h.app.run("sketch.rectangle.two_point", json!({"p0":[10,10],"p1":[50,30]})).unwrap();
        h.settle();
        let side = |h: &Harness, level: bool, at: f64| {
            let sk = sketch(h);
            sk.curves
                .iter()
                .find(|c| match c.kind {
                    CurveKind::Line { a, b } => {
                        let (pa, pb) = (sk.point(a).unwrap(), sk.point(b).unwrap());
                        if level {
                            (pa.y - at).abs() < 1e-6 && (pb.y - at).abs() < 1e-6
                        } else {
                            (pa.x - at).abs() < 1e-6 && (pb.x - at).abs() < 1e-6
                        }
                    }
                    _ => false,
                })
                .unwrap()
                .id
                .clone()
        };
        let held = side(&h, true, fixed_y);
        h.app.run("sketch.constraint.fix", json!({"entities":[held]})).unwrap();
        let left = side(&h, false, 10.0);
        h.app.run("sketch.dimension", json!({"entities":[left]})).unwrap();
        h.settle();
        let id = sketch(&h).constraints.iter().find(|c| c.param.is_some()).unwrap().id.clone();
        let (depth, before) = (h.app.session.undo.len(), sketch(&h).points.iter().map(|p| p.pos).collect::<Vec<_>>());
        let axis =
            edit::value_axis(&h.app, &id, [0.0; 3], crate::vr_handles::Unit::Length { mm: 1.0 }, [0.0, 20.0, 0.0], 0.01).expect("along its line");
        let way = if grows_up { 1.0 } else { -1.0 };
        assert!((axis.axis[1] - way).abs() < 1e-9 && axis.axis[0].abs() < 1e-9, "fixed at {fixed_y}: {axis:?}");
        assert!((axis.per - 1.0).abs() < 1e-6, "the moving end as far as the hand: {axis:?}");
        assert_eq!(h.app.session.undo.len(), depth, "nothing in the undo history");
        assert_eq!(sketch(&h).points.iter().map(|p| p.pos).collect::<Vec<_>>(), before, "nor in the design");
    }
}

/// A curve or a point of the open sketch selected by the hand is drawn in the selection's look, as
/// the headset sets the view up (nobody sees the window; the sketch opened by command, with no
/// window view to sketch in): the curve in the design's highlight, the point among the marks the
/// headset draws itself.
#[test]
fn what_the_hand_selects_in_the_open_sketch_is_drawn_selected() {
    let mut h = sketched();
    h.app.chrome_hidden = true;
    h.app.viewport.headset_origin = true;
    h.app.viewport.headset_hide_projected = true;
    // A selected curve is drawn over the model (the highlight's overlay).
    let lines = |h: &Harness| {
        let scene = crate::viewport::build_highlight(&h.app);
        scene.overlay.len() + scene.merged().lines.len()
    };
    let before = lines(&h);
    let on = edit::touched(&h.app, [10.0, 1.0, 0.0], 2.0, &Signs::default(), None).expect("the line");
    assert!(edit::select(&mut h.app, &on, false), "selected: {:?}", h.app.session.selection);
    h.settle();
    h.app.chrome_hidden = false;
    eprintln!("as the window: {} lines before, {} selected; its open sketch {:?}", before, lines(&h), crate::sketch_view::active_sketch(&h.app));
    h.app.chrome_hidden = true;
    assert!(lines(&h) > before, "drawn selected: {:?}", h.app.session.selection);
    let end = edit::touched(&h.app, [20.0, 0.5, 0.0], 1.0, &Signs::default(), None).expect("the line's end");
    assert!(matches!(end, On::Point { .. }));
    assert!(edit::select(&mut h.app, &end, false));
    let id = point_at(&h, [20.0, 0.0]);
    assert!(edit::centres(&h.app).iter().any(|c| c.id == id && c.selected), "the end ringed while selected");
}
