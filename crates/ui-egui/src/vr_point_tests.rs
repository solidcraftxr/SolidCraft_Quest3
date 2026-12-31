//! The headset's ray as the design view's pointer (`vr_point`): its camera looks down the ray,
//! Select there picks into the open dialog and draws with the running tool as a click of the
//! window's would, and while it points into the design the window's mouse leaves it the hover.

use crate::scenario::Harness;
use crate::viewport::Hit;
use crate::vr_point::{self, Kind, RayPicker, SelectFilter, Selected};
use serde_json::json;
use solidcraft_engine::Sel;
use solidcraft_engine::geom::prelude::*;
use solidcraft_engine::sketch::CurveKind;

/// Straight down onto `at` from 100 above it.
fn down(at: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    ([at[0], at[1], at[2] + 100.0], [0.0, 0.0, -1.0])
}

/// A design with one block, 20 × 10 × 5 from (−10, −5, 0).
fn one_block() -> Harness {
    let mut h = Harness::new();
    h.app.run("solid.box", json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"})).unwrap();
    h.settle();
    h
}

/// A sketch open on XY with `command` running.
fn sketching(command: &str) -> Harness {
    let mut h = Harness::new();
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.settle();
    h.step(&json!({"start":command})).unwrap();
    h
}

fn click(h: &mut Harness, picker: &mut RayPicker, at: [f64; 3]) {
    let (origin, direction) = down(at);
    vr_point::click(&mut h.app, picker, origin, direction);
}

#[test]
fn the_rays_camera_looks_down_the_ray_with_either_axis_up() {
    let mut h = one_block();
    for up in [solidcraft_viewport::UpAxis::Z, solidcraft_viewport::UpAxis::Y] {
        h.app.cam.up = up;
        for direction in [[0.0, 0.0, -1.0], [0.0, 0.0, 1.0], [1.0, 2.0, -3.0], [-0.3, 0.0, 0.1], [0.0, -1.0, 0.0]] {
            let origin = [30.0, -40.0, 50.0];
            let (proj, at) = vr_point::view(&h.app, origin, direction, 1.0).unwrap();
            let (o, d) = proj.ray(at);
            let unit = cad_values::Vec3::new(direction[0], direction[1], direction[2]).normalized().unwrap();
            assert!(o.dist(cad_values::Vec3::new(origin[0], origin[1], origin[2])) < 1e-6, "{up:?} {direction:?}: from {o:?}");
            assert!((d - unit).len() < 1e-6, "{up:?} {direction:?}: along {d:?}");
        }
    }
    assert!(vr_point::view(&h.app, [f64::NAN, 0.0, 0.0], [0.0, 0.0, 1.0], 1.0).is_none(), "a ray from nowhere");
    assert!(vr_point::view(&h.app, [0.0; 3], [0.0; 3], 1.0).is_none(), "a ray going nowhere");
    // A reach that is no number is the ray's own; one out of all proportion is kept in bounds.
    let own = vr_point::view(&h.app, [0.0, 0.0, 50.0], [0.0, 0.0, -1.0], 1.0).unwrap().0.cam.fov;
    assert!((own.to_degrees() - 30.0).abs() < 1e-9, "{own}");
    for (reach, fov) in [(f64::NAN, own), (f64::INFINITY, own), (2.0, 2.0 * ((own * 0.5).tan() * 2.0).atan())] {
        let got = vr_point::view(&h.app, [0.0, 0.0, 50.0], [0.0, 0.0, -1.0], reach).unwrap().0.cam.fov;
        assert!((got - fov).abs() < 1e-12, "reach {reach}: {got}");
    }
    let most = vr_point::view(&h.app, [0.0, 0.0, 50.0], [0.0, 0.0, -1.0], 1e9).unwrap().0.cam.fov;
    assert!(most.to_degrees() < 140.0, "{most}");
}

/// New Sketch waiting for its plane takes the face the ray picks, and the sketch opens on it.
#[test]
fn select_on_a_face_starts_new_sketch_on_it() {
    let mut h = one_block();
    let mut picker = RayPicker::default();
    h.step(&json!({"start":"sketch.create"})).unwrap();
    assert!(vr_point::wanted(&h.app), "New Sketch waits for a pick");
    assert!(h.app.session.active_sketch.is_none());
    click(&mut h, &mut picker, [4.0, 2.0, 5.0]);
    h.settle();
    let sid = h.app.session.active_sketch.expect("the sketch opened on the top face");
    let state = h.app.session.model.state();
    let plane = state.sketch(sid).unwrap().plane;
    assert!((plane.origin.z - 5.0).abs() < 1e-6, "{plane:?}");
    assert!(plane.normal().z.abs() > 1.0 - 1e-9, "{plane:?}");
}

/// Beside the block, where no face hides it, New Sketch takes the origin plane the ray is on.
#[test]
fn select_beside_the_block_starts_new_sketch_on_the_origin_plane() {
    let mut h = one_block();
    // A view far out, so that the origin's planes reach well past the block.
    h.app.cam.distance = 1000.0;
    let mut picker = RayPicker::default();
    h.step(&json!({"start":"sketch.create"})).unwrap();
    let (_, _, xy) = crate::viewport::origin_planes(&h.app).into_iter().find(|(name, _, _)| *name == "XY").expect("the XY plane is shown");
    // Most of the way to the XY quad's corner farthest from the origin.
    let far = xy.into_iter().max_by(|a, b| a.len().total_cmp(&b.len())).unwrap() * 0.9;
    assert!(far.x.abs() > 10.0 || far.y.abs() > 5.0, "beside the block: {far:?}");
    click(&mut h, &mut picker, [far.x, far.y, 0.0]);
    h.settle();
    let sid = h.app.session.active_sketch.expect("the sketch opened on XY");
    let plane = h.app.session.model.state().sketch(sid).unwrap().plane;
    assert!(plane.origin.z.abs() < 1e-6 && plane.normal().z.abs() > 1.0 - 1e-9, "{plane:?}");
}

/// The Line tool takes its points where the ray meets the sketch's plane, and its preview runs
/// from the last point to the ray in the design.
#[test]
fn select_draws_a_line_where_the_ray_meets_the_sketch() {
    let mut h = sketching("sketch.line");
    let mut picker = RayPicker::default();
    click(&mut h, &mut picker, [-20.0, 3.0, 0.0]);
    assert_eq!(h.app.tool.as_ref().map(|t| t.pts.len()), Some(1), "the first point");
    let (origin, direction) = down([15.0, 8.0, 0.0]);
    let pointing = vr_point::hover(&mut h.app, &mut picker, origin, direction);
    let stop = pointing.stop.expect("the ray stops on the sketch's plane");
    assert!((stop[0] - 15.0).abs() < 0.5 && (stop[1] - 8.0).abs() < 0.5 && stop[2].abs() < 1e-6, "{stop:?}");
    let preview = vr_point::preview(&h.app, &picker);
    assert_eq!(preview.len(), 1, "one segment: {preview:?}");
    let ends = [preview[0][0], preview[0][preview[0].len() - 1]];
    assert!((ends[0][0] + 20.0).abs() < 0.5 && (ends[1][0] - 15.0).abs() < 0.5, "{ends:?}");
    click(&mut h, &mut picker, [15.0, 8.0, 0.0]);
    crate::tools::finish(&mut h.app);
    h.settle();
    let sid = h.app.session.active_sketch.unwrap();
    let sketch = h.app.session.model.state().sketch(sid).unwrap().sketch.clone();
    let lines: Vec<_> = (0..sketch.curves.len())
        .filter(|i| matches!(sketch.curves[*i].kind, CurveKind::Line { .. }))
        .filter_map(|i| match sketch.shape(i)? {
            solidcraft_engine::sketch::Shape::Line { a, b } => Some((a, b)),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (a, b) = lines[0];
    let near = |p: cad_values::Vec2, x: f64, y: f64| (p - cad_values::Vec2::new(x, y)).len() < 0.5;
    assert!((near(a, -20.0, 3.0) && near(b, 15.0, 8.0)) || (near(b, -20.0, 3.0) && near(a, 15.0, 8.0)), "{a:?} {b:?}");
}

/// While the ray points into the design, what it is over stays lit through the window's frames
/// (whose mouse is nowhere); once it leaves, the window has the hover again.
#[test]
fn the_ray_keeps_the_hover_until_it_leaves() {
    let mut h = one_block();
    let mut picker = RayPicker::default();
    assert!(!vr_point::wanted(&h.app), "nothing is open: the ray selects");
    h.step(&json!({"start":"sketch.create"})).unwrap();
    let (origin, direction) = down([4.0, 2.0, 5.0]);
    let pointing = vr_point::hover(&mut h.app, &mut picker, origin, direction);
    assert!(pointing.onto, "it came onto the face");
    assert!(matches!(h.app.viewport.hover, Some(Hit::Face { .. })), "{:?}", h.app.viewport.hover);
    let stop = pointing.stop.unwrap();
    assert!((stop[2] - 5.0).abs() < 1e-6, "it stops on the top face: {stop:?}");
    h.frames(2);
    assert!(matches!(h.app.viewport.hover, Some(Hit::Face { .. })), "the window's frame left it: {:?}", h.app.viewport.hover);
    assert!(!vr_point::hover(&mut h.app, &mut picker, origin, direction).onto, "still on the same face");
    vr_point::leave(&mut h.app);
    assert!(h.app.viewport.hover.is_none());
    assert!(!h.app.viewport.stereo.pointing);
}

/// The block with nothing open and nothing selected, and a pointer for it. The origin's planes
/// and axes are hidden: shown, the ray takes them where it meets them, as the mouse does.
fn idle_block() -> (Harness, RayPicker) {
    let mut h = one_block();
    h.app.set_origin_shown(false);
    h.app.session.selection.clear();
    assert!(!vr_point::wanted(&h.app));
    (h, RayPicker::default())
}

/// What the ray straight down onto `at` is over.
fn over(h: &mut Harness, picker: &mut RayPicker, at: [f64; 3]) -> Option<Kind> {
    let (origin, direction) = down(at);
    vr_point::hover(&mut h.app, picker, origin, direction).kind
}

/// A plain Select with the ray straight down onto `at`, at the time `now`.
fn select(h: &mut Harness, picker: &mut RayPicker, at: [f64; 3], now: f64) -> Selected {
    let (origin, direction) = down(at);
    vr_point::select(&mut h.app, picker, origin, direction, now, false)
}

/// The same Select with the other hand's grip held: adding.
fn add(h: &mut Harness, picker: &mut RayPicker, at: [f64; 3], now: f64) -> Selected {
    let (origin, direction) = down(at);
    vr_point::select(&mut h.app, picker, origin, direction, now, true)
}

/// On the block's top (z 5; the ray comes from 100 above it, so the window's 6 points for an
/// edge are 1.6 across it and its 7 for a corner 1.9): its middle, 0.5 inside its long edge at
/// y 5, and 0.57 from its corner at (10, 5).
const FACE: [f64; 3] = [4.0, 2.0, 5.0];
const EDGE: [f64; 3] = [4.0, 4.5, 5.0];
const CORNER: [f64; 3] = [9.6, 4.6, 5.0];
const NOTHING: [f64; 3] = [40.0, 40.0, 5.0];

/// With nothing open the ray lights what a CAD pointer would: the face it meets, an edge within
/// its reach in place of the face, a corner within its reach in place of the edge, and nothing
/// beside the model. The edge is taken from just off the body as well.
#[test]
fn with_nothing_open_the_ray_lights_the_face_edge_or_corner_under_it() {
    let (mut h, mut picker) = idle_block();
    let (origin, direction) = down(FACE);
    let pointing = vr_point::hover(&mut h.app, &mut picker, origin, direction);
    assert_eq!((pointing.kind, pointing.body.as_deref(), pointing.onto), (Some(Kind::Face), Some("Block"), true));
    assert!(matches!(&h.app.viewport.hover, Some(Hit::Face { body, .. }) if body == "Block"), "{:?}", h.app.viewport.hover);
    assert!(pointing.stop.is_some_and(|p| (p[2] - 5.0).abs() < 1e-6), "it stops on the top: {:?}", pointing.stop);
    assert!(h.app.viewport.stereo.pointing, "the ray has the pointer");
    let pointing = vr_point::hover(&mut h.app, &mut picker, origin, direction);
    assert!(!pointing.onto, "still on a face");
    assert_eq!(over(&mut h, &mut picker, EDGE), Some(Kind::Edge));
    assert!(matches!(h.app.viewport.hover, Some(Hit::Edge { .. })), "{:?}", h.app.viewport.hover);
    assert_eq!(over(&mut h, &mut picker, CORNER), Some(Kind::Corner));
    match &h.app.viewport.hover {
        Some(Hit::Vertex { point, .. }) => assert!(point.dist(cad_values::Vec3::new(10.0, 5.0, 5.0)) < 1e-6, "{point:?}"),
        other => panic!("a corner: {other:?}"),
    }
    assert_eq!(over(&mut h, &mut picker, NOTHING), None);
    assert!(h.app.viewport.hover.is_none());
    assert!(!h.app.viewport.stereo.pointing, "beside the model the window's mouse keeps the design view's pointer");
    // What the mouse lit meanwhile is the mouse's: a ray still on nothing leaves it lit.
    h.app.viewport.hover = Some(Hit::Axis { name: "X".into(), feature: None });
    assert_eq!(over(&mut h, &mut picker, NOTHING), None);
    assert!(matches!(h.app.viewport.hover, Some(Hit::Axis { .. })), "{:?}", h.app.viewport.hover);
    h.app.viewport.hover = None;
    // Half a millimetre off the body, where no face is under the ray.
    assert_eq!(over(&mut h, &mut picker, [4.0, 5.5, 5.0]), Some(Kind::Edge));
    // A window that selects whole bodies does not change what the headset's ray takes.
    h.app.ui.pick_mode = solidcraft_engine::PickMode::Bodies;
    assert_eq!(over(&mut h, &mut picker, FACE), Some(Kind::Face));
    assert_eq!(select(&mut h, &mut picker, FACE, 0.0), Selected::Alone(Kind::Face));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Face { .. }]), "{:?}", h.app.session.selection);
    assert_eq!(h.app.ui.pick_mode, solidcraft_engine::PickMode::Bodies, "and the window's mode is left alone");
}

/// A haptic tick is asked for when the ray comes onto another kind of thing, not while it stays
/// on one kind (from the top face onto a side face it passes their edge, which is a change).
#[test]
fn the_ray_says_when_it_comes_onto_another_kind_of_thing() {
    let (mut h, mut picker) = idle_block();
    let mut onto = |h: &mut Harness, at: [f64; 3]| {
        let (origin, direction) = down(at);
        vr_point::hover(&mut h.app, &mut picker, origin, direction).onto
    };
    assert!(onto(&mut h, FACE), "from nothing onto a face");
    assert!(!onto(&mut h, [-4.0, -2.0, 5.0]), "elsewhere on the face");
    assert!(onto(&mut h, EDGE), "onto an edge");
    assert!(onto(&mut h, CORNER), "onto a corner");
    assert!(!onto(&mut h, NOTHING), "off the model: nothing to feel");
    assert!(onto(&mut h, CORNER), "and back onto it");
}

/// An edge the ray is on stays lit while the ray is within one and a half times its reach of it
/// (1.6 × 1.5 = 2.4 here), so a shaking hand does not flicker between the edge and its face; a
/// ray that comes there without having been on the edge is on the face. A corner within reach
/// still takes over from a held edge.
#[test]
fn an_edge_the_ray_is_on_is_held_a_little_past_its_reach() {
    let (mut h, mut picker) = idle_block();
    let beside = [4.0, 3.0, 5.0];
    assert_eq!(over(&mut h, &mut picker, beside), Some(Kind::Face), "2 from the edge: past its reach");
    assert_eq!(over(&mut h, &mut picker, EDGE), Some(Kind::Edge));
    assert_eq!(over(&mut h, &mut picker, beside), Some(Kind::Edge), "held");
    assert_eq!(select(&mut h, &mut picker, beside, 0.0), Selected::Alone(Kind::Edge), "Select takes what is lit");
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }]), "{:?}", h.app.session.selection);
    assert_eq!(over(&mut h, &mut picker, FACE), Some(Kind::Face), "3 from the edge: let go");
    assert_eq!(over(&mut h, &mut picker, beside), Some(Kind::Face), "and not taken up again from there");
    assert_eq!(over(&mut h, &mut picker, EDGE), Some(Kind::Edge));
    assert_eq!(over(&mut h, &mut picker, CORNER), Some(Kind::Corner), "the finer thing wins");
}

/// A plain Select selects what the ray is on alone, in place of what was selected (a press on
/// the only selected thing keeps it), and on nothing clears. With the other hand's grip held
/// (adding) a press adds, a press on something selected takes it out, and a press on nothing
/// keeps what was gathered.
#[test]
fn select_with_nothing_open_selects_alone_or_adds_with_the_other_grip() {
    let (mut h, mut picker) = idle_block();
    assert_eq!(select(&mut h, &mut picker, FACE, 0.0), Selected::Alone(Kind::Face));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Face { body, .. }] if body == "Block"), "{:?}", h.app.session.selection);
    // Well after the first: not a double press. The only selected thing stays selected.
    assert_eq!(select(&mut h, &mut picker, FACE, 5.0), Selected::Alone(Kind::Face));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Face { .. }]), "{:?}", h.app.session.selection);
    assert_eq!(select(&mut h, &mut picker, EDGE, 10.0), Selected::Alone(Kind::Edge));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }]), "the edge in the face's place: {:?}", h.app.session.selection);
    // Adding.
    assert_eq!(add(&mut h, &mut picker, CORNER, 15.0), Selected::Added(Kind::Corner));
    assert_eq!(add(&mut h, &mut picker, FACE, 20.0), Selected::Added(Kind::Face));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }, Sel::Vertex { .. }, Sel::Face { .. }]), "{:?}", h.app.session.selection);
    let at_corner = |p: &[f64; 3]| (p[0] - 10.0).abs() < 1e-6 && (p[1] - 5.0).abs() < 1e-6 && (p[2] - 5.0).abs() < 1e-6;
    let (hovered, selected) = vr_point::corners(&h.app);
    assert!(hovered.is_none() && selected.len() == 1 && at_corner(&selected[0]), "the selected corner is marked in the room: {selected:?}");
    assert_eq!(over(&mut h, &mut picker, CORNER), Some(Kind::Corner));
    assert!(vr_point::corners(&h.app).0.as_ref().is_some_and(at_corner), "and the one the ray is on");
    assert_eq!(add(&mut h, &mut picker, CORNER, 25.0), Selected::Removed(Kind::Corner));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }, Sel::Face { .. }]), "{:?}", h.app.session.selection);
    assert_eq!(add(&mut h, &mut picker, NOTHING, 30.0), Selected::Nothing, "adding, a miss keeps what was gathered");
    assert_eq!(h.app.session.selection.len(), 2);
    // A plain press again: that thing alone, and on nothing none.
    assert_eq!(select(&mut h, &mut picker, FACE, 35.0), Selected::Alone(Kind::Face));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Face { .. }]), "{:?}", h.app.session.selection);
    assert_eq!(select(&mut h, &mut picker, NOTHING, 40.0), Selected::Cleared);
    assert!(h.app.session.selection.is_empty());
}

/// A second press straight after the first, on the same thing, selects the whole body in its
/// place; later presses are single ones again. Adding, the first press's change is put back and
/// the body joins the selection, or leaves it when it was in.
#[test]
fn a_second_press_straight_after_selects_the_whole_body() {
    let (mut h, mut picker) = idle_block();
    let body = Sel::Body { name: "Block".into() };
    assert_eq!(select(&mut h, &mut picker, FACE, 1.0), Selected::Alone(Kind::Face));
    assert_eq!(select(&mut h, &mut picker, FACE, 1.2), Selected::Whole(Kind::Face));
    assert_eq!(h.app.session.selection, vec![body.clone()]);
    // A third at once is a first again.
    assert_eq!(select(&mut h, &mut picker, FACE, 1.4), Selected::Alone(Kind::Face));
    assert_eq!(select(&mut h, &mut picker, FACE, 5.0), Selected::Alone(Kind::Face), "too late for a double press");
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Face { .. }]), "{:?}", h.app.session.selection);
    // On another thing straight after: a single press there.
    assert_eq!(select(&mut h, &mut picker, EDGE, 10.0), Selected::Alone(Kind::Edge));
    assert_eq!(select(&mut h, &mut picker, CORNER, 10.2), Selected::Alone(Kind::Corner));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Vertex { .. }]), "{:?}", h.app.session.selection);
    // Adding: the face's press is put back and its body joins what was gathered.
    assert_eq!(add(&mut h, &mut picker, FACE, 20.0), Selected::Added(Kind::Face));
    assert_eq!(add(&mut h, &mut picker, FACE, 20.2), Selected::Whole(Kind::Face));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Vertex { .. }, Sel::Body { .. }]), "{:?}", h.app.session.selection);
    // And again on a thing of a body selected: the body leaves.
    assert_eq!(add(&mut h, &mut picker, EDGE, 30.0), Selected::Added(Kind::Edge));
    assert_eq!(add(&mut h, &mut picker, EDGE, 30.2), Selected::Whole(Kind::Edge));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Vertex { .. }]), "{:?}", h.app.session.selection);
}

/// The grab sphere's order, decided on the block's exact geometry: a corner anywhere in the ball
/// first, else the nearest edge the ball reaches, else the face it reaches; nothing where it reaches none, or sits deep inside. What it was on is held a little
/// past its reach, and the filter narrows it.
#[test]
fn the_grab_sphere_is_on_a_corner_then_an_edge_then_a_face() {
    use crate::vr_grab::{self, Touched};
    let (h, _) = idle_block();
    let world = vr_grab::shown_world(&h.app);
    let block = world.body("Block").unwrap();
    let on = |centre: [f64; 3], filter: SelectFilter, held: Option<&Touched>| vr_grab::touched(block, centre, 2.0, filter, held);
    let near = |at: [f64; 3], want: [f64; 3]| (0..3).all(|k| (at[k] - want[k]).abs() < 1e-6);
    // 1 above the top's middle: the face, at the point under the ball's middle.
    let (face, d) = on([4.0, 0.0, 6.0], SelectFilter::All, None).expect("the top face");
    assert!(matches!(&face, Touched::Face { body, at, .. } if body == "Block" && near(*at, [4.0, 0.0, 5.0])), "{face:?}");
    assert!((d - 1.0).abs() < 1e-6, "{d}");
    // Half a unit out and up from the long edge at y 5, z 5: the edge, though the top is as near.
    let (edge, d) = on([4.0, 5.5, 5.5], SelectFilter::All, None).expect("the edge");
    assert!(matches!(&edge, Touched::Edge { at, .. } if near(*at, [4.0, 5.0, 5.0])), "{edge:?}");
    assert!((d - 0.5f64.hypot(0.5)).abs() < 1e-6, "{d}");
    // 0.52 from the corner at (10, 5, 5), and 1.7 from it: in the ball, so the corner, not the
    // edges that meet there, though they are as near.
    let (corner, _) = on([10.3, 5.3, 5.3], SelectFilter::All, None).expect("the corner");
    assert!(matches!(&corner, Touched::Corner { at, .. } if near(*at, [10.0, 5.0, 5.0])), "{corner:?}");
    assert!(matches!(on([11.0, 6.0, 6.0], SelectFilter::All, None), Some((Touched::Corner { .. }, _))));
    // 2.6 from it along the long edge: out of the ball, the edge. Having been on the corner,
    // still it (held to one and a half times the radius, 3).
    let beside = [7.5, 5.5, 5.5];
    assert!(matches!(on(beside, SelectFilter::All, None), Some((Touched::Edge { .. }, _))));
    assert!(matches!(on(beside, SelectFilter::All, Some(&corner)), Some((Touched::Corner { .. }, _))));
    assert!(matches!(on([6.5, 5.5, 5.5], SelectFilter::All, Some(&corner)), Some((Touched::Edge { .. }, _))), "3.6 away: let go");
    // 2.2 from the long edge, 1 above the top: the face; having been on that edge, still the edge
    // (held to 3).
    let inward = [4.0, 3.0, 6.0];
    assert!(matches!(on(inward, SelectFilter::All, None), Some((Touched::Face { .. }, _))));
    assert!(matches!(on(inward, SelectFilter::All, Some(&edge)), Some((Touched::Edge { .. }, _))));
    assert!(matches!(on([4.0, 1.0, 6.0], SelectFilter::All, Some(&edge)), Some((Touched::Face { .. }, _))), "4.1 away: let go");
    // Out of reach, and deep inside (2.5 from every face): nothing of it.
    assert_eq!(on([4.0, 0.0, 9.0], SelectFilter::All, None), None);
    assert_eq!(on([0.0, 0.0, 2.5], SelectFilter::All, None), None);
    // One kind asked for: a corner anywhere in the ball, the edge beside the corner, the face
    // beside the edge, and no piece at all with parts asked for.
    assert!(matches!(on([11.0, 6.0, 6.0], SelectFilter::Corners, None), Some((Touched::Corner { .. }, _))));
    assert_eq!(on([4.0, 0.0, 6.0], SelectFilter::Corners, None), None);
    assert!(matches!(on([10.3, 5.3, 5.3], SelectFilter::Edges, None), Some((Touched::Edge { .. }, _))));
    assert!(matches!(on([4.0, 5.5, 5.5], SelectFilter::Faces, None), Some((Touched::Face { .. }, _))));
    assert_eq!(on([4.0, 5.5, 5.5], SelectFilter::Parts, None), None);
    for bad in [f64::NAN, f64::INFINITY] {
        assert_eq!(on([bad, 0.0, 6.0], SelectFilter::All, None), None);
        assert_eq!(vr_grab::touched(block, [4.0, 0.0, 6.0], bad, SelectFilter::All, None), None);
    }
}

/// What the grab sphere is on is lit beside the ray's hover, each in its own slot, and its Select
/// goes the ray's way: the same edge, corner and face the ray's pick names, so a thing selected
/// with the one is taken out with the other.
#[test]
fn the_grab_sphere_lights_and_selects_what_it_is_on_beside_the_ray() {
    use crate::vr_grab::{self, Touched};
    let (mut h, mut picker) = idle_block();
    let world = vr_grab::shown_world(&h.app);
    let on = |centre: [f64; 3]| vr_grab::touched(world.body("Block").unwrap(), centre, 2.0, SelectFilter::All, None).unwrap().0;
    let (edge, corner, face) = (on([4.0, 5.5, 5.5]), on([10.3, 5.3, 5.3]), on([4.0, 0.0, 6.0]));
    // The ray on the face, the ball on the edge: both lit, the ball's in more lines of its own.
    assert_eq!(over(&mut h, &mut picker, FACE), Some(Kind::Face));
    let lines = |h: &Harness| crate::viewport::build_highlight(&h.app).merged().lines.len();
    let before = lines(&h);
    let touching = vr_point::touch(&mut h.app, &picker, Some(&edge));
    assert_eq!((touching.kind, touching.onto, touching.body.as_deref()), (Some(Kind::Edge), true, Some("Block")));
    assert!(touching.stop.is_some_and(|p| (p[1] - 5.0).abs() < 1e-6 && (p[2] - 5.0).abs() < 1e-6), "{:?}", touching.stop);
    assert!(matches!(vr_point::touched(&h.app), Some(Hit::Edge { .. })));
    assert!(matches!(h.app.viewport.hover, Some(Hit::Face { .. })), "the ray's hover is its own: {:?}", h.app.viewport.hover);
    assert!(lines(&h) > before, "the touched edge is drawn as well");
    assert!(!vr_point::touch(&mut h.app, &picker, Some(&edge)).onto, "still on an edge");
    // Its Select: that edge alone, and it is the edge the ray names.
    assert_eq!(vr_point::select_touched(&mut h.app, &mut picker, 0.0, false), Selected::Alone(Kind::Edge));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }]), "{:?}", h.app.session.selection);
    assert_eq!(add(&mut h, &mut picker, EDGE, 5.0), Selected::Removed(Kind::Edge), "the ray's edge is the same one");
    // The corner and the face likewise, adding.
    assert_eq!(vr_point::touch(&mut h.app, &picker, Some(&corner)).kind, Some(Kind::Corner));
    assert!(vr_point::touched_corner(&h.app).is_some_and(|p| (p[0] - 10.0).abs() < 1e-6), "its dot's place");
    assert_eq!(vr_point::select_touched(&mut h.app, &mut picker, 10.0, true), Selected::Added(Kind::Corner));
    assert_eq!(vr_point::touch(&mut h.app, &picker, Some(&face)).kind, Some(Kind::Face));
    assert_eq!(vr_point::select_touched(&mut h.app, &mut picker, 15.0, true), Selected::Added(Kind::Face));
    assert_eq!(h.app.session.selection.len(), 2);
    assert_eq!(add(&mut h, &mut picker, CORNER, 20.0), Selected::Removed(Kind::Corner), "the ray's corner is the same one");
    assert_eq!(add(&mut h, &mut picker, FACE, 25.0), Selected::Removed(Kind::Face), "and its face");
    // A second press straight after takes the whole body, as the ray's does.
    assert_eq!(vr_point::select_touched(&mut h.app, &mut picker, 30.0, false), Selected::Alone(Kind::Face));
    assert_eq!(vr_point::select_touched(&mut h.app, &mut picker, 30.2, false), Selected::Whole(Kind::Face));
    assert_eq!(h.app.session.selection, vec![Sel::Body { name: "Block".into() }]);
    // The filter narrows the ball as the ray, and off the model it is on nothing and selects
    // nothing (it never clears).
    picker.filter = SelectFilter::Corners;
    assert_eq!(vr_point::touch(&mut h.app, &picker, Some(&face)).kind, None);
    picker.filter = SelectFilter::All;
    assert_eq!(vr_point::touch(&mut h.app, &picker, None), vr_point::Pointing::default());
    assert!(vr_point::touched(&h.app).is_none());
    assert_eq!(vr_point::select_touched(&mut h.app, &mut picker, 40.0, false), Selected::Nothing);
    assert_eq!(h.app.session.selection.len(), 1);
    let gone = Touched::Edge { body: "Gone".into(), index: 0, at: [0.0; 3] };
    assert_eq!(vr_point::touch(&mut h.app, &picker, Some(&gone)).kind, None, "a body that is not there");
}

// In an assembly the whole a double press takes is the part as the headset picks it: the
/// placement holding the body, as the Browser selects it.
#[test]
fn a_second_press_on_a_placed_body_selects_its_placement() {
    let mut h = Harness::new();
    let part = h.app.run("component.create", json!({"name":"Part"})).unwrap()["occurrence"].as_u64().unwrap();
    h.app.run("solid.box", json!({"length":10,"width":10,"height":10,"corner":[20,0,0],"body_name":"Inner"})).unwrap();
    h.app.run("component.activate", json!({"component":0})).unwrap();
    h.settle();
    h.app.set_origin_shown(false);
    h.app.session.selection.clear();
    let mut picker = RayPicker::default();
    let top = [25.0, 5.0, 10.0];
    assert_eq!(select(&mut h, &mut picker, top, 0.0), Selected::Alone(Kind::Face));
    assert_eq!(select(&mut h, &mut picker, top, 0.3), Selected::Whole(Kind::Face));
    assert_eq!(h.app.session.selection, vec![Sel::Occurrence { path: vec![part] }]);
}

/// A visible sketch's closed shape is picked as its profile, also beside its outline (its curves
/// are picked in the open sketch); a second press takes the sketch.
#[test]
fn the_ray_takes_a_visible_sketchs_profile() {
    let mut h = Harness::new();
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.app.run("sketch.rectangle.two_point", json!({"p0":[0,0],"p1":[50,30]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    h.settle();
    h.app.set_origin_shown(false);
    h.app.session.selection.clear();
    let sketch =
        h.app.session.doc.features.iter().find(|f| matches!(f.kind, solidcraft_engine::doc::FeatureKind::Sketch { .. })).map(|f| f.id).unwrap();
    let mut picker = RayPicker::default();
    assert_eq!(over(&mut h, &mut picker, [25.0, 15.0, 0.0]), Some(Kind::Profile));
    assert_eq!(over(&mut h, &mut picker, [25.0, 0.3, 0.0]), Some(Kind::Profile), "beside its outline");
    assert_eq!(over(&mut h, &mut picker, [25.0, -5.0, 0.0]), None, "outside the shape");
    assert_eq!(select(&mut h, &mut picker, [25.0, 15.0, 0.0], 0.0), Selected::Alone(Kind::Profile));
    assert_eq!(h.app.session.selection, vec![Sel::Profile { sketch, index: 0 }]);
    assert_eq!(select(&mut h, &mut picker, [25.0, 15.0, 0.0], 0.2), Selected::Whole(Kind::Profile));
    assert_eq!(h.app.session.selection, vec![Sel::Feature { id: sketch }]);
}

/// The headset's filter narrows what the ray lights and takes: corners, edges or faces alone. A
/// press on something it leaves out changes nothing (a press that just misses an edge does not
/// clear what was gathered); only a press on nothing at all clears. With parts asked for the ray
/// is not the design's pointer here at all.
#[test]
fn the_filter_narrows_what_the_ray_takes() {
    let (mut h, mut picker) = idle_block();
    let kinds = |h: &mut Harness, picker: &mut RayPicker| [FACE, EDGE, CORNER].map(|at| over(h, picker, at));
    picker.filter = SelectFilter::Corners;
    assert_eq!(kinds(&mut h, &mut picker), [None, None, Some(Kind::Corner)]);
    picker.filter = SelectFilter::Edges;
    assert_eq!(kinds(&mut h, &mut picker), [None, Some(Kind::Edge), Some(Kind::Edge)], "at a corner, the edge beside it");
    picker.filter = SelectFilter::Faces;
    assert_eq!(kinds(&mut h, &mut picker), [Some(Kind::Face); 3]);
    picker.filter = SelectFilter::Edges;
    assert_eq!(select(&mut h, &mut picker, EDGE, 0.0), Selected::Alone(Kind::Edge));
    assert_eq!(select(&mut h, &mut picker, FACE, 5.0), Selected::Nothing, "a face, with edges asked for");
    assert_eq!(h.app.session.selection.len(), 1, "the edge stays selected");
    assert_eq!(select(&mut h, &mut picker, NOTHING, 10.0), Selected::Cleared);
    assert!(h.app.session.selection.is_empty());
    assert!(h.app.ui.pick_off.is_empty(), "the window's own filter is as it was");
    picker.filter = SelectFilter::Parts;
    assert_eq!(kinds(&mut h, &mut picker), [None; 3]);
    assert!(h.app.viewport.hover.is_none() && !h.app.viewport.stereo.pointing, "parts are `vr_pick`'s");
    assert_eq!(select(&mut h, &mut picker, FACE, 15.0), Selected::Nothing);
    assert!(h.app.session.selection.is_empty());
}

/// The ray's reach is a setting: at twice the reach an edge 2 away (1.15° off the ray) is taken,
/// which at the ray's own reach is the face's.
#[test]
fn a_longer_reach_takes_an_edge_further_off() {
    let (mut h, mut picker) = idle_block();
    let beside = [4.0, 3.0, 5.0];
    assert_eq!(over(&mut h, &mut picker, beside), Some(Kind::Face));
    vr_point::leave(&mut h.app);
    picker.reach = 2.0;
    assert_eq!(over(&mut h, &mut picker, beside), Some(Kind::Edge));
}

/// With the headset's own section on, the ray passes what it cuts away as the eyes do not see
/// it: a ray down onto the block cut at z 4 meets no face of its top, while one from the side
/// below the cut meets the side as ever. Without the section the top is picked again.
#[test]
fn the_ray_passes_what_the_headsets_section_cuts_away() {
    let (mut h, mut picker) = idle_block();
    picker.cut(Some(&[([0.0, 0.0, 4.0], [0.0, 0.0, 1.0])]));
    assert_eq!(over(&mut h, &mut picker, FACE), None, "the top is cut away, and the cut is no face");
    let side = vr_point::hover(&mut h.app, &mut picker, [-100.0, 1.0, 2.0], [1.0, 0.0, 0.0]);
    assert_eq!(side.kind, Some(Kind::Face));
    assert!(side.stop.is_some_and(|p| (p[0] + 10.0).abs() < 1e-6), "{:?}", side.stop);
    assert!(h.app.viewport.stereo.cut.is_none(), "the window's own picks are not cut");
    picker.cut(None);
    assert_eq!(over(&mut h, &mut picker, FACE), Some(Kind::Face));
}

/// The grab sphere in a visible sketch's closed shape is on its profile: its middle within its
/// radius of the sketch's plane and its foot inside the shape, decided on the profile's own
/// region. It is held one and a half radii off the plane, lit beside the ray's hover and selected
/// the ray's way; the filter narrows it as a face.
#[test]
fn the_grab_sphere_in_a_sketchs_closed_shape_is_on_its_profile() {
    use crate::vr_grab::{self, Touched};
    let mut h = Harness::new();
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.app.run("sketch.rectangle.two_point", json!({"p0":[0,0],"p1":[50,30]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    h.settle();
    h.app.set_origin_shown(false);
    h.app.session.selection.clear();
    let sketch =
        h.app.session.doc.features.iter().find(|f| matches!(f.kind, solidcraft_engine::doc::FeatureKind::Sketch { .. })).map(|f| f.id).unwrap();
    let world = vr_grab::shown_world(&h.app);
    let sketches = vr_grab::sketches(&h.app);
    assert_eq!(sketches, vec![sketch], "the finished sketch is shown");
    let on = |centre: [f64; 3], held: Option<&Touched>| vr_grab::profile(&world, &sketches, centre, 2.0, held);
    // 1 above the plane, over the rectangle: its profile, at the foot of the ball's middle.
    let (shape, off) = on([25.0, 15.0, 1.0], None).expect("the profile");
    assert_eq!(shape, Touched::Profile { sketch, index: 0, at: [25.0, 15.0, 0.0] });
    assert!((off - 1.0).abs() < 1e-9);
    assert_eq!(on([25.0, 15.0, -1.5], None).map(|found| found.0), Some(shape.clone()), "from below as well");
    assert_eq!(on([25.0, -5.0, 1.0], None), None, "beside the shape");
    assert_eq!(on([25.0, 15.0, 2.5], None), None, "its plane out of reach");
    assert_eq!(on([25.0, 15.0, 2.5], Some(&shape)).map(|found| found.0.rank()), Some(3), "held to 3 off the plane");
    assert_eq!(on([25.0, 15.0, 3.5], Some(&shape)), None);
    assert_eq!(on([25.0, -5.0, 1.0], Some(&shape)), None, "not held beside the shape");
    assert_eq!(vr_grab::profile(&world, &[], [25.0, 15.0, 1.0], 2.0, None), None, "a sketch that is not shown");
    assert_eq!(vr_grab::profile(&world, &sketches, [f64::NAN, 15.0, 1.0], 2.0, None), None);
    // With a face of a body: the body's corner or edge first; a profile on the face or nearer
    // than it before the face; the face before a profile behind it.
    let face = |d: f64| Some((Touched::Face { body: "B".into(), index: 0, at: [0.0; 3] }, d));
    let edge = Some((Touched::Edge { body: "B".into(), index: 0, at: [0.0; 3] }, 1.9));
    let profile = |d: f64| Some((shape.clone(), d));
    assert_eq!(vr_grab::first(face(1.0), profile(1.0)), Some(shape.clone()), "a sketch on the face");
    assert_eq!(vr_grab::first(face(1.5), profile(1.0)), Some(shape.clone()), "a sketch above the face");
    assert!(matches!(vr_grab::first(face(1.0), profile(1.5)), Some(Touched::Face { .. })), "a sketch behind the face");
    assert!(matches!(vr_grab::first(edge, profile(0.1)), Some(Touched::Edge { .. })), "an edge comes first");
    assert_eq!(vr_grab::first(None, profile(1.0)), Some(shape.clone()));
    assert_eq!(vr_grab::first(None, None), None);
    // Lit in the sphere's slot and selected as the ray selects it.
    let mut picker = RayPicker::default();
    let touching = vr_point::touch(&mut h.app, &picker, Some(&shape));
    assert_eq!((touching.kind, touching.onto, touching.stop), (Some(Kind::Profile), true, Some([25.0, 15.0, 0.0])));
    assert!(matches!(vr_point::touched(&h.app), Some(Hit::Profile { .. })));
    assert_eq!(vr_point::select_touched(&mut h.app, &mut picker, 0.0, false), Selected::Alone(Kind::Profile));
    assert_eq!(h.app.session.selection, vec![Sel::Profile { sketch, index: 0 }]);
    assert_eq!(add(&mut h, &mut picker, [25.0, 15.0, 0.0], 5.0), Selected::Removed(Kind::Profile), "the ray's profile is the same one");
    picker.filter = SelectFilter::Edges;
    assert_eq!(vr_point::touch(&mut h.app, &picker, Some(&shape)).kind, None, "with edges asked for, no profile");
    picker.filter = SelectFilter::Faces;
    assert_eq!(vr_point::touch(&mut h.app, &picker, Some(&shape)).kind, Some(Kind::Profile), "with faces, profiles too");
}

/// What the grab sphere pulls out to extrude: a profile out of its sketch's plane, a flat face
/// out of its own (its normal out of the material), from the point of it under the sphere; an
/// edge, a corner and a round face are not pulled out. What it pulls is kept in the selection:
/// put in when it is not, beside what else is there, and left alone when it is.
#[test]
fn the_grab_sphere_pulls_a_profile_or_a_flat_face_out_of_its_plane() {
    use crate::vr_grab::{self, Touched};
    let mut h = one_block();
    h.app.run("solid.cylinder", json!({"radius":3,"height":8,"base":[40,0,0],"axis":"Z","operation":"new_body","body_name":"Rod"})).unwrap();
    h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
    h.app.run("sketch.rectangle.two_point", json!({"p0":[-60,0],"p1":[-30,20]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    h.settle();
    h.app.set_origin_shown(false);
    h.app.session.selection.clear();
    let world = vr_grab::shown_world(&h.app);
    let near = |at: [f64; 3], want: [f64; 3]| (0..3).all(|k| (at[k] - want[k]).abs() < 1e-6);
    let on = |body: &str, centre: [f64; 3]| vr_grab::touched(world.body(body).unwrap(), centre, 2.0, SelectFilter::All, None).map(|found| found.0);
    // The block's top (z 5), from 1 above it; its side at x 10, from 1 beside it.
    let top = on("Block", [4.0, 1.0, 6.0]).expect("the top");
    let (at, normal) = vr_grab::pull_plane(&h.app, &top).expect("a flat face");
    assert!(near(at, [4.0, 1.0, 5.0]) && near(normal, [0.0, 0.0, 1.0]), "{at:?} {normal:?}");
    let side = on("Block", [11.0, 1.0, 2.5]).expect("the side");
    let (at, normal) = vr_grab::pull_plane(&h.app, &side).expect("a flat face");
    assert!(near(at, [10.0, 1.0, 2.5]) && near(normal, [1.0, 0.0, 0.0]), "out of the material: {at:?} {normal:?}");
    // The profile, from 1.5 below its plane: the foot of the ball's middle, the sketch's normal.
    let (shape, _) = vr_grab::profile(&world, &vr_grab::sketches(&h.app), [-40.0, 10.0, -1.5], 2.0, None).expect("the profile");
    let (at, normal) = vr_grab::pull_plane(&h.app, &shape).expect("a profile");
    assert!(near(at, [-40.0, 10.0, 0.0]) && near(normal, [0.0, 0.0, 1.0]), "{at:?} {normal:?}");
    // Not an edge, a corner, or the rod's round wall.
    let edge = on("Block", [4.0, 5.5, 5.5]).expect("the edge");
    let corner = on("Block", [10.3, 5.3, 5.3]).expect("the corner");
    let wall = on("Rod", [44.0, 0.0, 4.0]).expect("the rod's wall");
    assert!(matches!((&edge, &corner, &wall), (Touched::Edge { .. }, Touched::Corner { .. }, Touched::Face { .. })));
    for piece in [&edge, &corner, &wall] {
        assert_eq!(vr_grab::pull_plane(&h.app, piece), None, "{piece:?}");
    }
    // Kept in the selection: put in beside the edge, and not taken out again.
    let picker = RayPicker::default();
    vr_point::touch(&mut h.app, &picker, Some(&edge));
    let mut picker = picker;
    assert_eq!(vr_point::select_touched(&mut h.app, &mut picker, 0.0, false), Selected::Alone(Kind::Edge));
    let hit = vr_grab::hit(&h.app, &top).expect("the top as a pick names it");
    assert!(vr_point::keep_selected(&mut h.app, &hit));
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }, Sel::Face { .. }]), "{:?}", h.app.session.selection);
    assert!(vr_point::keep_selected(&mut h.app, &hit));
    assert_eq!(h.app.session.selection.len(), 2, "in already: left as it is");
}

/// What the grab sphere pulls round (docs/vr.md, "Pulling an edge or a corner round"), on the
/// exact record and surfaces: an edge, from its point nearest the sphere, out of the material
/// between its two faces; a corner, the edges that meet there (three on a block), out of the
/// material between its three faces; a round rim between its flat top and its wall. A face or a
/// profile is not pulled round. The corner's edges go into the selection in the corner's place.
#[test]
fn the_grab_sphere_rounds_an_edge_or_the_edges_that_meet_at_a_corner() {
    use crate::vr_grab::{self, Touched};
    let mut h = one_block();
    h.app.run("solid.cylinder", json!({"radius":3,"height":8,"base":[40,0,0],"axis":"Z","operation":"new_body","body_name":"Rod"})).unwrap();
    h.settle();
    h.app.set_origin_shown(false);
    h.app.session.selection.clear();
    let world = vr_grab::shown_world(&h.app);
    let near = |at: [f64; 3], want: [f64; 3]| (0..3).all(|k| (at[k] - want[k]).abs() < 1e-6);
    let on = |body: &str, centre: [f64; 3]| vr_grab::touched(world.body(body).unwrap(), centre, 2.0, SelectFilter::All, None).map(|found| found.0);
    let (diagonal, third) = (std::f64::consts::FRAC_1_SQRT_2, 1.0 / 3.0_f64.sqrt());
    // The block's top edge along X at y 5, z 5.
    let edge = on("Block", [4.0, 5.5, 5.5]).expect("the edge");
    let Touched::Edge { index, .. } = &edge else { panic!("an edge: {edge:?}") };
    let round = vr_grab::rounding(&h.app, &edge).expect("an edge is rounded");
    assert_eq!((round.body.as_str(), round.edges.as_slice()), ("Block", std::slice::from_ref(index)));
    assert!(near(round.at, [4.0, 5.0, 5.0]) && near(round.outward, [0.0, diagonal, diagonal]), "{round:?}");
    // The corner at (10, 5, 5): its three edges, each ending there.
    let corner = on("Block", [10.3, 5.3, 5.3]).expect("the corner");
    assert!(matches!(corner, Touched::Corner { .. }), "{corner:?}");
    let round = vr_grab::rounding(&h.app, &corner).expect("a corner is rounded");
    assert!(near(round.at, [10.0, 5.0, 5.0]) && near(round.outward, [third, third, third]), "{round:?}");
    let mut edges = round.edges.clone();
    edges.dedup();
    assert_eq!(edges.len(), 3, "{round:?}");
    let block = world.body("Block").unwrap();
    let record = block.body.try_record().unwrap();
    for e in &round.edges {
        let ends = record.edges[*e].vertices.map(|v| record.vertices[v as usize].point);
        assert!(ends.iter().any(|p| near(*p, [10.0, 5.0, 5.0])), "edge {e} ends at the corner: {ends:?}");
    }
    // The rod's top rim, somewhere round it away from the corners its pieces meet at: between
    // its flat top and its wall.
    let (rim, c, s) = (0..36)
        .map(|k| f64::from(k * 10).to_radians())
        .find_map(|a| {
            let (c, s) = (a.cos(), a.sin());
            match on("Rod", [40.0 + 3.2 * c, 3.2 * s, 8.2]) {
                Some(rim @ Touched::Edge { .. }) => Some((rim, c, s)),
                _ => None,
            }
        })
        .expect("the rim away from its corners");
    let round = vr_grab::rounding(&h.app, &rim).expect("a rim is rounded");
    let about = |at: [f64; 3], want: [f64; 3]| (0..3).all(|k| (at[k] - want[k]).abs() < 1e-4);
    let want = [c * diagonal, s * diagonal, diagonal];
    assert!(about(round.at, [40.0 + 3.0 * c, 3.0 * s, 8.0]) && about(round.outward, want), "{round:?} for {want:?}");
    // Not a face.
    let top = on("Block", [4.0, 1.0, 6.0]).expect("the top");
    assert_eq!(vr_grab::rounding(&h.app, &top), None);
    // The corner pressed on: selected; its edges go in, in its place.
    let mut picker = RayPicker::default();
    vr_point::touch(&mut h.app, &picker, Some(&corner));
    assert_eq!(vr_point::select_touched(&mut h.app, &mut picker, 0.0, false), Selected::Alone(Kind::Corner));
    let pressed = vr_point::touched(&h.app).cloned().expect("the corner as a pick names it");
    let round = vr_grab::rounding(&h.app, &corner).expect("a corner is rounded");
    assert!(vr_grab::select_rounding(&mut h.app, &pressed, &round));
    let selection = &h.app.session.selection;
    assert!(selection.len() == 3 && selection.iter().all(|s| matches!(s, Sel::Edge { body, .. } if body == "Block")), "{selection:?}");
    assert!(vr_grab::select_rounding(&mut h.app, &pressed, &round), "in already: left as they are");
    assert_eq!(h.app.session.selection.len(), 3);
}

/// A tool called from a press starts with what the press was on (`select_pressed`): put back where the
/// press took it out, left the others out or took the whole body, with all that was selected before;
/// new, it joins that where the press added, and is alone where it did not.
#[test]
fn a_tool_called_from_a_press_starts_with_what_it_was_on() {
    let (mut h, mut picker) = idle_block();
    let other: [f64; 3] = [-4.0, -4.5, 5.0];
    // `before` a press at `at` (`adding` or not, `after` seconds after one there): what it was on, the
    // selection before it, and what it left.
    let mut now = 0.0;
    let mut press = |h: &mut Harness, picker: &mut RayPicker, at: [f64; 3], adding: bool, after: f64| {
        now += after;
        let before = h.app.session.selection.clone();
        let (origin, direction) = down(at);
        vr_point::select(&mut h.app, picker, origin, direction, now, adding);
        (before, picker.pressed_on().unwrap())
    };
    press(&mut h, &mut picker, EDGE, false, 5.0);
    press(&mut h, &mut picker, other, true, 5.0);
    let both = h.app.session.selection.clone();
    assert!(matches!(both.as_slice(), [Sel::Edge { .. }, Sel::Edge { .. }]), "{both:?}");
    // Pressed again: plain it is selected alone, adding it is taken out, and twice it is the body's.
    for (adding, after) in [(false, 5.0), (true, 5.0), (true, 0.2)] {
        let (before, on) = press(&mut h, &mut picker, other, adding, after);
        assert!(matches!(on, Sel::Edge { .. }), "{on:?}");
        assert_ne!(h.app.session.selection, both);
        if after > 1.0 {
            assert_eq!(before, both);
            vr_point::select_pressed(&mut h.app, &before, &on, adding);
            assert_eq!(h.app.session.selection, both, "adding {adding}");
        }
    }
    // One selected, pressed twice straight after each other: the edge, not the body.
    press(&mut h, &mut picker, EDGE, false, 5.0);
    let (before, on) = press(&mut h, &mut picker, EDGE, false, 0.2);
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Body { .. }]), "{:?}", h.app.session.selection);
    vr_point::select_pressed(&mut h.app, &before, &on, false);
    assert_eq!(h.app.session.selection, before);
    // New: alone, or with what was there.
    let (before, on) = press(&mut h, &mut picker, FACE, false, 5.0);
    vr_point::select_pressed(&mut h.app, &before, &on, false);
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Face { .. }]), "{:?}", h.app.session.selection);
    let (before, on) = press(&mut h, &mut picker, CORNER, true, 5.0);
    vr_point::select_pressed(&mut h.app, &before, &on, true);
    assert!(matches!(h.app.session.selection.as_slice(), [Sel::Face { .. }, Sel::Vertex { .. }]), "{:?}", h.app.session.selection);
    // On nothing it was on nothing.
    let (origin, direction) = down(NOTHING);
    vr_point::select(&mut h.app, &mut picker, origin, direction, 100.0, false);
    assert_eq!(picker.pressed_on(), None);
}
