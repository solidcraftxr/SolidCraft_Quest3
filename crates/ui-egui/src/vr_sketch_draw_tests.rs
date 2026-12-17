//! Drawing a sketch with the headset's right hand (`vr_sketch_draw`): the drawing tools put their
//! points where the ray meets the sketch, as a click of the window's does, a shape changes tool
//! keeping its first point, a moved point goes down where it was moved to, a new sketch opens on
//! the flat face the ray is on, and while a sketch is open the tool arc shows its drawing tools.

use crate::scenario::Harness;
use crate::vr_point::{self, RayPicker};
use crate::vr_sketch_draw::{self as draw, LINE};
use serde_json::json;
use solidcraft_engine::Sel;
use solidcraft_engine::geom::prelude::*;
use solidcraft_engine::sketch::Shape;

/// Straight down onto `at` from 100 above it.
fn down(at: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    ([at[0], at[1], at[2] + 100.0], [0.0, 0.0, -1.0])
}

/// A sketch open on XY, no tool running.
fn sketch() -> Harness {
    let mut h = Harness::new();
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.settle();
    assert!(h.app.tool.is_none());
    h
}

/// The running tool's next point follows the ray straight down onto `at`.
fn hover(h: &mut Harness, picker: &mut RayPicker, at: [f64; 3]) {
    let (origin, direction) = down(at);
    vr_point::hover(&mut h.app, picker, origin, direction);
}

/// The running tool's first point where the ray straight down onto `at` is.
fn press(h: &mut Harness, picker: &mut RayPicker, at: [f64; 3]) -> bool {
    let (origin, direction) = down(at);
    draw::press(&mut h.app, picker, origin, direction)
}

/// The open sketch's curves, as their shapes.
fn shapes(h: &Harness) -> Vec<Shape> {
    let sid = h.app.session.active_sketch.expect("a sketch is open");
    let sketch = h.app.session.model.state().sketch(sid).unwrap().sketch.clone();
    (0..sketch.curves.len()).filter_map(|i| sketch.shape(i)).collect()
}

fn near(a: solidcore_record::Vec2, x: f64, y: f64) -> bool {
    (a - solidcore_record::Vec2::new(x, y)).len() < 0.5
}

/// The headset's reach (as the frame sets it: 1.5° for points, 1° for curves, held to 1.5 times).
const REACH: draw::Reach = draw::Reach { points: 1.5, curves: 1.0, hold: 1.5 };

/// What the drawn point snaps onto with the ray straight down onto `at`.
fn snap_at(h: &Harness, model: &draw::ModelSnaps, at: [f64; 3], held: Option<&draw::Snap>) -> Option<draw::Snap> {
    let (origin, direction) = down(at);
    draw::snap(&h.app, model, origin, direction, REACH, held)
}

fn close(p: [f64; 3], q: [f64; 3], within: f64) -> bool {
    (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt() < within
}

/// The block 20 × 10 × 5 from (−10, −5, 0), its origin's planes and axes hidden.
fn block() -> Harness {
    let mut h = Harness::new();
    h.app.run("solid.box", json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"})).unwrap();
    h.settle();
    h.app.set_origin_shown(false);
    h
}

/// In a sketch on the block's top face (its outline projected into it), with a line and a
/// circle drawn, the point drawn snaps by its angle off the ray (from 100 above: 1.5° is
/// 2.6 mm, 1° 1.7 mm), nearest first among points: a line's end, a line's middle, a circle's
/// centre, the sketch's origin, the face's corner (an end of its projected outline), each with
/// the point argument the drawing command takes; else onto a curve (the outline) at the place
/// under the ray; with nothing near, onto nothing. Placed there, the tool's point keeps the
/// argument.
#[test]
fn the_drawn_point_snaps_onto_the_sketchs_points_and_curves() {
    let mut h = block();
    let mut picker = RayPicker::default();
    hover(&mut h, &mut picker, [4.0, 2.0, 5.0]);
    let (on, _) = draw::face_at(&h.app).unwrap();
    draw::sketch_on(&mut h.app, &on).unwrap();
    assert!(draw::begin(&mut h.app, LINE));
    assert!(press(&mut h, &mut picker, [-5.0, 2.0, 5.0]));
    hover(&mut h, &mut picker, [5.0, 2.0, 5.0]);
    draw::place(&mut h.app).unwrap();
    draw::single(&mut h.app);
    draw::stop(&mut h.app);
    assert!(draw::begin(&mut h.app, "sketch.circle.center"));
    assert!(press(&mut h, &mut picker, [4.0, -2.0, 5.0]));
    hover(&mut h, &mut picker, [5.5, -2.0, 5.0]);
    assert!(draw::place(&mut h.app).unwrap().made());
    draw::stop(&mut h.app);
    let mut model = draw::ModelSnaps::default();
    model.refresh(&h.app, true);
    let kind = |at: [f64; 3]| snap_at(&h, &model, at, None).map(|s| (s.kind, s.world, s.id));
    let (k, w, id) = kind([5.9, 2.9, 5.0]).unwrap();
    assert!(k == draw::SnapKind::End && close(w, [5.0, 2.0, 5.0], 1e-6) && id.is_some(), "{k:?} {w:?} {id:?}");
    let (k, w, id) = kind([0.8, 2.6, 5.0]).unwrap();
    assert!(
        k == draw::SnapKind::Midpoint && close(w, [0.0, 2.0, 5.0], 1e-6) && id.as_deref().is_some_and(|i| i.starts_with("mid:")),
        "{k:?} {w:?} {id:?}"
    );
    let (k, w, _) = kind([4.6, -1.4, 5.0]).unwrap();
    assert!(k == draw::SnapKind::Centre && close(w, [4.0, -2.0, 5.0], 1e-6), "{k:?} {w:?}");
    let (k, w, _) = kind([-0.9, -0.6, 5.0]).unwrap();
    assert!(k == draw::SnapKind::Origin && close(w, [0.0, 0.0, 5.0], 1e-6), "{k:?} {w:?}");
    let (k, w, _) = kind([9.3, 4.4, 5.0]).unwrap();
    assert!(k == draw::SnapKind::End && close(w, [10.0, 5.0, 5.0], 1e-6), "the face's corner: {k:?} {w:?}");
    let (k, w, id) = kind([3.0, 4.4, 5.0]).unwrap();
    assert!(
        k == draw::SnapKind::Curve && close(w, [3.0, 5.0, 5.0], 1e-6) && id.as_deref().is_some_and(|i| i.starts_with("on:")),
        "{k:?} {w:?} {id:?}"
    );
    assert_eq!(kind([-7.0, -3.0, 5.0]), None, "nothing within reach");
    // Put down where it snapped, with its argument: a line from the circle's centre.
    let centre = snap_at(&h, &model, [4.6, -1.4, 5.0], None).unwrap();
    assert!(draw::begin(&mut h.app, LINE));
    hover(&mut h, &mut picker, [4.6, -1.4, 5.0]);
    draw::set_snap(&mut h.app, &centre);
    assert_eq!(draw::place(&mut h.app).map(|p| p.snapped), Some(true));
    assert_eq!(h.app.tool.as_ref().and_then(|t| t.pts.first()).and_then(|p| p.1.clone()), centre.id);
}

/// In a sketch on XY with the block standing on it, the drawn point snaps onto the model's
/// geometry lying in the sketch's plane, from the block's bottom face's exact outline: its
/// corners (as a model vertex the command projects), its edges' middles, and a place on an edge
/// (free). What it is on holds it a little past its reach.
#[test]
fn the_drawn_point_snaps_onto_model_geometry_in_the_sketchs_plane() {
    let mut h = block();
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.settle();
    let mut model = draw::ModelSnaps::default();
    model.refresh(&h.app, true);
    let (points, edges) = model.counts();
    assert!(points >= 8 && edges == 4, "the bottom face's four corners and four middles, and its edges: {points} {edges}");
    let corner = snap_at(&h, &model, [10.9, 5.7, 0.0], None).unwrap();
    assert!(corner.kind == draw::SnapKind::Corner && close(corner.world, [10.0, 5.0, 0.0], 1e-6), "{corner:?}");
    assert!(corner.id.as_deref().is_some_and(|i| i.starts_with("vertex:")), "{corner:?}");
    let middle = snap_at(&h, &model, [0.8, 5.6, 0.0], None).unwrap();
    assert!(middle.kind == draw::SnapKind::EdgeMiddle && close(middle.world, [0.0, 5.0, 0.0], 1e-6) && middle.id.is_none(), "{middle:?}");
    let edge = snap_at(&h, &model, [4.0, 5.9, 0.0], None).unwrap();
    assert!(edge.kind == draw::SnapKind::Edge && close(edge.world, [4.0, 5.0, 0.0], 1e-6) && edge.id.is_none(), "{edge:?}");
    // Held to 1.5 times the reach: at 2° off the corner it stays, at 2.5° it lets go.
    let off = |degrees: f64| {
        let d = 100.0 * f64::to_radians(degrees).tan();
        [10.0 + d * 0.6, 5.0 + d * 0.8, 0.0]
    };
    assert_eq!(snap_at(&h, &model, off(2.0), None), None, "past its reach");
    assert_eq!(snap_at(&h, &model, off(2.0), Some(&corner)).map(|s| s.kind), Some(draw::SnapKind::Corner), "held");
    assert_eq!(snap_at(&h, &model, off(2.5), Some(&corner)), None, "let go");
    // Worked out again only for another state of the design.
    let before = model.counts();
    model.refresh(&h.app, true);
    assert_eq!(model.counts(), before);
}

/// The snapping keeps what it measured and answers as one that keeps nothing: along a path of rays
/// (onto the block's corner, the same again, held past its reach, onto a middle, along an edge,
/// clear of everything, a little further, back), each answer is what a fresh snapping gives. The
/// same ray again in the same state of the design is answered without measuring; and the faces'
/// edges are not measured again while the ray stays farther from the nearest than it has moved
/// since they were.
#[test]
fn the_snapping_answers_as_before_and_an_unmoved_ray_from_what_it_kept() {
    let mut h = block();
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.settle();
    let mut kept = draw::ModelSnaps::default();
    kept.refresh(&h.app, true);
    let corner = snap_at(&h, &kept, [10.9, 5.7, 0.0], None);
    let off = [10.0 + 100.0 * 2f64.to_radians().tan() * 0.6, 5.0 + 100.0 * 2f64.to_radians().tan() * 0.8, 0.0];
    let path: [([f64; 3], Option<&draw::Snap>); 9] = [
        ([10.9, 5.7, 0.0], None),
        ([10.9, 5.7, 0.0], None),
        (off, corner.as_ref()),
        ([0.8, 5.6, 0.0], None),
        ([4.0, 5.9, 0.0], None),
        ([4.2, 5.8, 0.0], None),
        ([-5.0, 0.0, 0.0], None),
        ([-5.0, 0.1, 0.0], None),
        ([10.9, 5.7, 0.0], None),
    ];
    for (at, held) in path {
        let mut fresh = draw::ModelSnaps::default();
        fresh.refresh(&h.app, true);
        assert_eq!(snap_at(&h, &kept, at, held), snap_at(&h, &fresh, at, held), "at {at:?}");
    }
    // The same ray again: nothing measured.
    assert_eq!(snap_at(&h, &kept, [4.0, 5.9, 0.0], None).map(|s| s.kind), Some(draw::SnapKind::Edge));
    let (asked, _) = kept.measured();
    assert_eq!(snap_at(&h, &kept, [4.0, 5.9, 0.0], None).map(|s| s.kind), Some(draw::SnapKind::Edge));
    assert_eq!(kept.measured().0, asked, "the same ray: answered from what it kept");
    // Clear of everything, 5 from the nearest edge: measured once; 0.1 further on it cannot have
    // come within reach of one (1° of 100, held to 1.5°), so the edges are not measured again.
    assert_eq!(snap_at(&h, &kept, [-5.0, 0.0, 0.0], None), None);
    let (_, edges) = kept.measured();
    assert_eq!(snap_at(&h, &kept, [-5.0, 0.1, 0.0], None), None);
    assert_eq!(kept.measured().1, edges, "the edges ruled out without measuring");
    assert_eq!(snap_at(&h, &kept, [-5.0, 4.6, 0.0], None).map(|s| s.kind), Some(draw::SnapKind::Edge), "come near one: measured");
    assert_eq!(kept.measured().1, edges + 1);
}

/// The Line tool and the tools that put two or three points on the plane draw by the gestures;
/// a tool that picks, a single point, a 3D sketch's tool and text do not.
#[test]
fn which_tools_draw_by_the_gestures() {
    for cmd in draw::CYCLE {
        assert!(draw::draws(cmd), "{cmd}");
    }
    for cmd in ["sketch.circle.three_point", "sketch.rectangle.three_point", "sketch.arc.center_point", "sketch.polygon.edge"] {
        assert!(draw::draws(cmd), "{cmd}");
    }
    for cmd in [
        "sketch.dimension",
        "sketch.trim",
        "sketch.point",
        "sketch.line3d",
        "sketch.arc3d",
        "sketch.constraint.coincident",
        "solid.extrude",
        "nothing",
    ] {
        assert!(!draw::draws(cmd), "{cmd}");
    }
}

/// The right stick's kinds of shape are the window's tool families in its order, each with every
/// one of its tools that draws by the gestures, its usual one first; besides those, only the
/// Dimension tool, the Line's next way (it draws nothing by the trigger); a rectangle's next way
/// is from its centre.
#[test]
fn the_sticks_kinds_of_shape_are_the_windows_families_that_draw() {
    let window: Vec<Vec<&str>> = crate::sketch_families::FAMILIES
        .iter()
        .map(|f| f.commands.iter().copied().filter(|c| draw::draws(c)).collect::<Vec<_>>())
        .filter(|f| !f.is_empty())
        .collect();
    assert_eq!(window.len(), draw::FAMILIES.len(), "{window:?}");
    assert_eq!(draw::FAMILIES.first().copied(), Some(&[LINE, draw::CONSTRUCTION_LINE][..]), "the Line, then the construction line");
    for (ours, theirs) in draw::FAMILIES.iter().zip(&window) {
        let ours: Vec<&str> = ours.iter().copied().filter(|c| *c != draw::CONSTRUCTION_LINE).collect();
        let (mut a, mut b) = (ours, theirs.clone());
        assert_eq!(a.first(), b.first(), "the usual way first");
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b);
    }
    for (f, variants) in draw::FAMILIES.iter().enumerate() {
        for (v, cmd) in variants.iter().enumerate() {
            assert!(draw::icon(cmd).is_some(), "{cmd} has an icon");
            assert_eq!(draw::family_of(cmd), Some((f, v)));
        }
    }
    assert_eq!(draw::FAMILIES.get(1).and_then(|r| r.get(1)), Some(&"sketch.rectangle.center"));
}

/// The trigger draws in a sketch on a plane with no tool or a drawing tool running; not with a
/// tool that picks, nor with nothing open.
#[test]
fn the_trigger_draws_in_an_open_sketch_with_no_tool_or_a_drawing_tool() {
    let mut h = Harness::new();
    assert!(!draw::can_draw(&h.app), "nothing open");
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.settle();
    assert!(draw::can_draw(&h.app), "a sketch, no tool");
    h.app.start("sketch.rectangle.two_point");
    assert!(draw::can_draw(&h.app) && draw::running(&h.app) == Some("sketch.rectangle.two_point"));
    h.app.tool = None;
    h.app.start("sketch.trim");
    assert!(h.app.tool.is_some() && !draw::can_draw(&h.app), "Trim keeps the trigger's click");
    assert_eq!(draw::running(&h.app), None);
}

/// A drag: the first point where the trigger went down, the second where the ray is when it is
/// let go, one line and no chain; the tool started for it stops and the sketch stays open. The
/// line is the Line command's, one undo step.
#[test]
fn a_dragged_line_is_one_line_and_its_tool_stops() {
    let mut h = sketch();
    let mut picker = RayPicker::default();
    assert!(draw::begin(&mut h.app, LINE));
    let undo = h.app.session.undo.len();
    assert!(press(&mut h, &mut picker, [-20.0, 3.0, 0.0]));
    assert_eq!(draw::points(&h.app).len(), 1);
    hover(&mut h, &mut picker, [15.0, 8.0, 0.0]);
    let (at, _) = draw::hover(&h.app).unwrap();
    assert!((at[0] - 15.0).abs() < 0.5 && (at[1] - 8.0).abs() < 0.5, "{at:?}");
    let placed = draw::place(&mut h.app).expect("put down");
    assert_eq!((placed.before, placed.after, placed.made()), (1, 1, false), "a line's chain goes on from its end");
    draw::single(&mut h.app);
    assert!(draw::points(&h.app).is_empty(), "a dragged line is that one line");
    draw::stop(&mut h.app);
    assert!(h.app.tool.is_none() && h.app.session.active_sketch.is_some(), "the tool stops, the sketch stays");
    let lines = shapes(&h);
    assert!(matches!(lines.as_slice(), [Shape::Line { a, b }] if near(*a, -20.0, 3.0) && near(*b, 15.0, 8.0)), "{lines:?}");
    assert_eq!(h.app.session.undo.len(), undo + 1, "one undo step");
}

/// The point put down is where the hand moved it (fine control, snapping), not where the ray
/// is: a circle whose rim was moved to 6.5 from its centre is 13 across.
#[test]
fn a_moved_point_goes_down_where_it_was_moved() {
    let mut h = sketch();
    let mut picker = RayPicker::default();
    assert!(draw::begin(&mut h.app, "sketch.circle.center"));
    assert!(press(&mut h, &mut picker, [0.0, 0.0, 0.0]));
    hover(&mut h, &mut picker, [5.3, 0.2, 0.0]);
    draw::set_hover(&mut h.app, [6.5, 0.0]);
    assert_eq!(draw::hover(&h.app), Some(([6.5, 0.0], false)), "moved: no longer on what it snapped to");
    assert_eq!(draw::shown(&h.app), Some([6.5, 0.0]));
    let placed = draw::place(&mut h.app).unwrap();
    assert!(placed.made());
    let circles = shapes(&h);
    assert!(matches!(circles.as_slice(), [Shape::Round { r, .. }] if (*r - 6.5).abs() < 1e-6), "{circles:?}");
    // A point not a number moves nothing.
    draw::set_hover(&mut h.app, [f64::NAN, 0.0]);
}

/// X or Y while a shape is dragged: the tool changes and the shape keeps its first point, so the
/// rectangle runs from where the line began.
#[test]
fn another_tool_keeps_the_shapes_first_point() {
    let mut h = sketch();
    let mut picker = RayPicker::default();
    assert!(draw::begin(&mut h.app, LINE));
    assert!(press(&mut h, &mut picker, [-10.0, -5.0, 0.0]));
    hover(&mut h, &mut picker, [10.0, 5.0, 0.0]);
    assert!(draw::switch(&mut h.app, "sketch.rectangle.two_point"));
    assert_eq!(draw::running(&h.app), Some("sketch.rectangle.two_point"));
    let first = draw::points(&h.app);
    assert!(first.len() == 1 && (first[0][0] + 10.0).abs() < 0.5 && (first[0][1] + 5.0).abs() < 0.5, "{first:?}");
    assert!(!draw::switch(&mut h.app, "sketch.rectangle.two_point"), "the same tool");
    assert!(!draw::switch(&mut h.app, "sketch.trim"), "not a drawing tool");
    assert_eq!(draw::running(&h.app), Some("sketch.rectangle.two_point"));
    hover(&mut h, &mut picker, [10.0, 5.0, 0.0]);
    assert!(draw::place(&mut h.app).unwrap().made());
    assert_eq!(shapes(&h).len(), 4, "a rectangle: {:?}", shapes(&h));
}

/// Pressed where the shape's last point is, nothing is put down (it gives no extent). Ended, a
/// line's chain stops where it is and, asked, the tool stops too.
#[test]
fn a_chain_ends_where_it_is() {
    let mut h = sketch();
    let mut picker = RayPicker::default();
    assert!(draw::begin(&mut h.app, LINE));
    assert!(press(&mut h, &mut picker, [0.0, 0.0, 0.0]));
    assert_eq!(draw::place(&mut h.app), None, "on the first point");
    hover(&mut h, &mut picker, [20.0, 0.0, 0.0]);
    assert!(draw::place(&mut h.app).is_some());
    hover(&mut h, &mut picker, [20.0, 10.0, 0.0]);
    assert!(draw::place(&mut h.app).is_some());
    assert_eq!(draw::points(&h.app).len(), 1, "the chain goes on");
    draw::end(&mut h.app, true);
    assert!(h.app.tool.is_none(), "ended and stopped");
    assert_eq!(shapes(&h).len(), 2);
    // Without stopping: the tool stays, with no points.
    assert!(draw::begin(&mut h.app, LINE));
    assert!(press(&mut h, &mut picker, [-5.0, -5.0, 0.0]));
    draw::end(&mut h.app, false);
    assert!(h.app.tool.is_some() && draw::points(&h.app).is_empty());
}

/// With nothing open, the flat face the ray is on is where a sketch opens (New Sketch's own, on
/// the face's plane); an edge, or nothing, is not.
#[test]
fn a_sketch_opens_on_the_flat_face_the_ray_is_on() {
    let mut h = Harness::new();
    h.app.run("solid.box", json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"})).unwrap();
    h.settle();
    h.app.set_origin_shown(false);
    let mut picker = RayPicker::default();
    hover(&mut h, &mut picker, [4.0, 4.5, 5.0]);
    assert_eq!(draw::face_at(&h.app), None, "on an edge");
    hover(&mut h, &mut picker, [40.0, 40.0, 5.0]);
    assert_eq!(draw::face_at(&h.app), None, "on nothing");
    hover(&mut h, &mut picker, [4.0, 2.0, 5.0]);
    let (on, at) = draw::face_at(&h.app).expect("on the top face");
    assert!(matches!(&on, Sel::Face { body, .. } if body == "Block"), "{on:?}");
    assert!((at[2] - 5.0).abs() < 1e-6, "{at:?}");
    let undo = h.app.session.undo.len();
    draw::sketch_on(&mut h.app, &on).unwrap();
    assert!(draw::can_draw(&h.app), "open in the view: the trigger draws in it");
    let sid = h.app.session.active_sketch.unwrap();
    let plane = h.app.session.model.state().sketch(sid).unwrap().plane;
    assert!((plane.origin.z - 5.0).abs() < 1e-6 && plane.normal().z.abs() > 1.0 - 1e-9, "{plane:?}");
    assert_eq!(h.app.session.undo.len(), undo + 1);
    // The ray meets its plane where it points.
    let (origin, direction) = down([3.0, -2.0, 5.0]);
    let on_plane = draw::on_plane(&h.app, origin, direction).unwrap();
    assert!((on_plane[0] - 3.0).abs() < 1e-9 && (on_plane[1] + 2.0).abs() < 1e-9 && (on_plane[2] - 5.0).abs() < 1e-9, "{on_plane:?}");
    assert!(draw::on_plane(&h.app, origin, [0.0, 0.0, 1.0]).is_none(), "pointing away");
    assert!(draw::on_sketch(&h.app, origin, direction).is_some());
    // A sketch open: no face is offered.
    assert_eq!(draw::face_at(&h.app), None);
}

/// While a sketch is open the tool arc shows its drawing tools, whatever a hand is on: Line,
/// Rectangle, Circle, Arc, Dimension, Trim and Finish Sketch in its row, each of which starts
/// there (a tool, a dialog, or the sketch finished). It is arranged and kept as the others are.
#[test]
fn in_a_sketch_the_tool_arc_shows_its_drawing_tools() {
    use crate::vr_arc_contexts::{ArcContext, arc_context};
    use crate::vr_settings::{ARC_COLUMN, ARC_ROW};
    let h = sketch();
    assert_eq!(arc_context(&h.app, None), Some(ArcContext::Sketch));
    let arc = crate::vr_tools::context_arc(&h.app, ArcContext::Sketch, ARC_ROW, ARC_COLUMN, None);
    assert_eq!(arc.tab, Some("@sketch"));
    let row: Vec<&str> = arc.items.iter().map(|i| i.id).collect();
    for id in
        [LINE, "sketch.rectangle.two_point", "sketch.circle.center", "sketch.arc.three_point", "sketch.dimension", "sketch.trim", "sketch.finish"]
    {
        assert!(row.contains(&id), "{id}: {row:?}");
    }
    assert_eq!(ArcContext::of_key("@sketch"), Some(ArcContext::Sketch));
    let editing = crate::vr_tools::arc_editing(&h.app, "@sketch", ARC_ROW, ARC_COLUMN);
    assert!(editing.tools.contains(&"sketch.offset"), "arranging offers the SKETCH tab: {:?}", editing.tools);
    let ids: Vec<&'static str> =
        arc.items.iter().flat_map(|item| std::iter::once(item.id).chain(item.up.iter().copied()).chain(item.down.iter().copied())).collect();
    let mut refused = Vec::new();
    for id in ids {
        let mut h = sketch();
        h.app.run("sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [20, 10]})).unwrap();
        h.settle();
        h.app.start(id);
        h.frames(2);
        let started = h.app.tool.is_some() || h.app.dialog.is_some() || h.app.session.active_sketch.is_none();
        if !started && id != "sketch.construction" {
            refused.push(id);
        }
    }
    assert!(refused.is_empty(), "{refused:?}");
    // With nothing open, the arc goes by what a hand is on or the selection, as before.
    assert_eq!(arc_context(&Harness::new().app, None), None);
}

/// With some of the open sketch selected the tool arc offers what acts on it, narrowed to what
/// fits: two lines get Parallel, Perpendicular, Equal and Collinear, not Concentric nor Tangent.
/// Taken, a relation is made at once (one undo step, nothing waiting for more picks) and the
/// selection is cleared, as the window's button does, so the arc is the drawing tools' again.
/// Delete deletes what is selected; a relation selected alone is offered only that.
#[test]
fn with_the_sketch_selected_the_tool_arc_offers_the_relations_that_fit() {
    use crate::vr_arc_contexts::{ArcContext, arc_context};
    use crate::vr_settings::{ARC_COLUMN, ARC_ROW};
    let mut h = sketch();
    let line = |h: &mut Harness, points: serde_json::Value| {
        h.app.run("sketch.line", json!({ "points": points })).unwrap()["curves"][0].as_str().unwrap().to_string()
    };
    let a = line(&mut h, json!([[0, 0], [20, 5]]));
    let b = line(&mut h, json!([[0, 10], [20, 22]]));
    h.settle();
    let curve = |id: &str| Sel::SketchCurve { id: id.to_string(), sketch: None };
    h.app.session.selection = vec![curve(&a), curve(&b)];
    assert_eq!(arc_context(&h.app, None), Some(ArcContext::SketchSelection));
    assert_eq!(ArcContext::of_key("@sketch_selection"), Some(ArcContext::SketchSelection));
    let arc = crate::vr_tools::context_arc(&h.app, ArcContext::SketchSelection, ARC_ROW, ARC_COLUMN, None);
    let row: Vec<&str> = arc.items.iter().map(|i| i.id).collect();
    for id in
        ["sketch.constraint.parallel", "sketch.constraint.perpendicular", "sketch.constraint.equal", "sketch.constraint.collinear", "sketch.delete"]
    {
        assert!(row.contains(&id), "{id}: {row:?}");
    }
    for id in ["sketch.constraint.concentric", "sketch.constraint.tangent"] {
        assert!(!row.contains(&id), "{id}: {row:?}");
    }
    let undo = h.app.session.undo.len();
    let constraints = |h: &Harness| h.app.session.model.state().sketch(h.app.session.active_sketch.unwrap()).unwrap().sketch.constraints.len();
    let before = constraints(&h);
    h.app.start("sketch.constraint.parallel");
    assert!(h.app.tool.is_none() && h.app.dialog.is_none(), "made at once");
    assert_eq!((h.app.session.undo.len(), constraints(&h)), (undo + 1, before + 1));
    assert!(h.app.session.selection.is_empty(), "the selection cleared");
    assert_eq!(arc_context(&h.app, None), Some(ArcContext::Sketch), "the drawing tools again");
    // A relation selected alone: only Delete fits it.
    let relation = h.app.session.model.state().sketch(h.app.session.active_sketch.unwrap()).unwrap().sketch.constraints.last().unwrap().id.clone();
    h.app.session.selection = vec![Sel::SketchConstraint { id: relation }];
    let arc = crate::vr_tools::context_arc(&h.app, ArcContext::SketchSelection, ARC_ROW, ARC_COLUMN, None);
    assert_eq!(arc.items.iter().map(|i| i.id).collect::<Vec<_>>(), ["sketch.delete"]);
    h.app.start("sketch.delete");
    assert_eq!(constraints(&h), before, "deleted, as the Delete key deletes it");
    // A line selected and Delete: the line goes.
    let curves = |h: &Harness| h.app.session.model.state().sketch(h.app.session.active_sketch.unwrap()).unwrap().sketch.curves.len();
    let lines = curves(&h);
    h.app.session.selection = vec![curve(&a)];
    assert!(crate::vr_arc_contexts::fits(&h.app, "sketch.construction") && crate::vr_arc_contexts::fits(&h.app, "sketch.dimension"));
    h.app.start("sketch.delete");
    assert_eq!(curves(&h), lines - 1);
}

/// The relations the right stick's carousel offers are the A-menu's Sketch selection context's
/// own, in its order (Dimension, which is placed by a press, and the actions that are not relations
/// left out); the selection's fit them as that context's filter does; one applied is made at once
/// (one undo step) and the selection stays for the next; applied again, the solver's refusal
/// changes nothing.
#[test]
fn the_carousels_relations_fit_the_selection_and_apply_keeping_it() {
    use crate::vr_arc_contexts::{ArcContext, stock};
    let h = sketch();
    let stocked: Vec<&str> = stock(&h.app, ArcContext::SketchSelection, 64, 64)
        .into_iter()
        .flat_map(|item| std::iter::once(item.id).chain(item.up).chain(item.down))
        .filter(|id| id.starts_with("sketch.constraint."))
        .collect();
    assert_eq!(stocked, draw::RELATIONS);
    for id in draw::RELATIONS {
        assert!(draw::icon(id).is_some(), "{id} has an icon");
    }
    let mut h = h;
    assert!(draw::relations(&h.app).is_empty(), "nothing selected");
    let line = |h: &mut Harness, points: serde_json::Value| {
        h.app.run("sketch.line", json!({ "points": points })).unwrap()["curves"][0].as_str().unwrap().to_string()
    };
    let a = line(&mut h, json!([[0, 0], [20, 5]]));
    let b = line(&mut h, json!([[0, 10], [20, 22]]));
    h.settle();
    let curve = |id: &str| Sel::SketchCurve { id: id.to_string(), sketch: None };
    h.app.session.selection = vec![curve(&a), curve(&b)];
    let fitting = draw::relations(&h.app);
    for id in ["sketch.constraint.parallel", "sketch.constraint.perpendicular", "sketch.constraint.equal", "sketch.constraint.collinear"] {
        assert!(fitting.contains(&id), "{id}: {fitting:?}");
    }
    assert!(!fitting.contains(&"sketch.constraint.concentric") && !fitting.contains(&"sketch.constraint.tangent"), "{fitting:?}");
    assert!(fitting.iter().all(|id| crate::vr_arc_contexts::fits(&h.app, id)));
    let constraints = |h: &Harness| h.app.session.model.state().sketch(h.app.session.active_sketch.unwrap()).unwrap().sketch.constraints.len();
    let (undo, before) = (h.app.session.undo.len(), constraints(&h));
    assert_eq!(draw::relate(&mut h.app, "sketch.constraint.parallel"), Ok(()));
    assert_eq!((h.app.session.undo.len(), constraints(&h)), (undo + 1, before + 1), "one undo step, one relation");
    assert_eq!(h.app.session.selection, vec![curve(&a), curve(&b)], "the selection kept");
    let why = draw::relate(&mut h.app, "sketch.constraint.parallel").unwrap_err();
    assert!(why.contains("already determined"), "{why}");
    assert_eq!((h.app.session.undo.len(), constraints(&h)), (undo + 1, before + 1), "refused: nothing changed");
    assert!(draw::relate(&mut h.app, "sketch.constraint.concentric").is_err(), "not fitting the selection");
}
