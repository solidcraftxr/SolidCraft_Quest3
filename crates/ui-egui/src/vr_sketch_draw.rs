//! Drawing a sketch with the headset's right hand (docs/vr.md, "Drawing a sketch"): what the
//! frame's gestures (the VR interface's `sketch_draw`) ask of the app.
//!
//! The drawing is the sketch tools' own (`tools`): the ray clicks as the mouse does
//! (`vr_point::click`, through the ray's camera), the tool follows it as it follows the mouse
//! (`vr_point::hover`, `tools::on_hover`), and a point is put down as a click puts it
//! (`sketch_dims::placed`, `tools::place`), so the inference (horizontal and vertical, on a
//! point, lined up with one), the snaps and the constraints made with the shape are the
//! desktop's, and every shape is its tool's own command, one undo step. A new sketch on a face is
//! New Sketch's (`dialogs::start_sketch`, `sketch.create`). What is added here: which tools draw
//! by these gestures ([`draws`], [`CYCLE`]), the point being placed moved by the hand's fine
//! control and snapping ([`set_hover`]), the tool changed under a shape keeping its first point
//! ([`switch`]), and what the readout is made of ([`points`], [`shown`], [`name`]).

use cad_values::Vec2;
use solidcraft_engine::Sel;
use solidcraft_engine::geom::prelude::*;

use crate::SolveApp;
use crate::tools::{Kind, Tool};
use crate::viewport::Hit;

/// The Line tool.
pub const LINE: &str = "sketch.line";

/// The construction line, as the right stick picks it below the Line ([`FAMILIES`]): no command of
/// its own but the Line tool with the sketch's construction mode on (the palette's Construction
/// mode, [`set_construction`]), which makes every curve a drawing command makes construction
/// geometry (`sketch_palette::apply_mode`). A name for the carousel only.
pub const CONSTRUCTION_LINE: &str = "vr.construction_line";

/// Select: no drawing tool in hand, as a sketch starts and as the right B puts a tool down. The
/// right trigger then selects, adds, picks for a dimension, moves and changes values with the ray
/// as the right grip does with the grab sphere. Not one of the ring's tools to pick ([`FAMILIES`]:
/// B is the way to it); a name for what the ring shows meanwhile, the selection's own ("Select",
/// its icon).
pub const SELECT: &str = "vr.select";

/// The tool a carousel entry draws with: the Line for the [`CONSTRUCTION_LINE`].
pub fn tool_of(cmd: &'static str) -> &'static str {
    if cmd == CONSTRUCTION_LINE { LINE } else { cmd }
}

/// Whether the sketch's construction mode is on: new curves are construction geometry.
pub fn construction(app: &SolveApp) -> bool {
    crate::sketch_palette::mode(app) == 1
}

/// Turn the sketch's construction mode on (the palette's Construction) or off (back to Normal; a
/// centerline or infinite mode chosen in the palette is left as it is). Off also forgets a mode
/// left on for a sketch no longer open.
pub fn set_construction(app: &mut SolveApp, on: bool) {
    let mode = crate::sketch_palette::mode(app);
    if on && mode != 1 {
        crate::sketch_palette::set_mode(app, 1);
    } else if !on && !matches!(mode, 2 | 3) {
        crate::sketch_palette::set_mode(app, 0);
    }
}

/// The drawing tools left X steps forward through and left Y back, while the right trigger holds
/// a shape: each draws by a press and a drag (its two defining points) as well as by presses.
pub const CYCLE: [&str; 7] = [
    LINE,
    "sketch.rectangle.two_point",
    "sketch.rectangle.center",
    "sketch.circle.center",
    "sketch.arc.three_point",
    "sketch.polygon.inscribed",
    "sketch.slot.center_to_center",
];

/// The drawing tools the right stick picks among (the tool carousel over it): left and right go
/// from one kind of shape to the next (a line, a rectangle, a circle, an arc, a slot, a polygon:
/// the window's tool families, `sketch_families`, in its order), up and down through that kind's
/// other ways of drawing it, the usual one first (a rectangle by two corners, then from its
/// centre, by three points, from an edge's middle, rounded; a circle from its centre, through
/// three points, across two; ...). The tools that draw by the trigger's gestures ([`draws`]):
/// every one of a family's that does; and with the Line, the [`CONSTRUCTION_LINE`]. After the
/// window's kinds, the ellipse and the conic as one kind. Trim is with the lines, the last of
/// them: the headset's own (it draws nothing, [`TRIM`]). (Not on it: Select, which the right B
/// goes back to; the circles tangent to two and three curves, which pick curves and no points;
/// and the point and the text, which a single click places.)
///
/// The circle is the last of them, which round past the ends stands left of the Line (the
/// owner's order, 2026-12-16): Circle, Line, Rectangle side by side.
pub const FAMILIES: [&[&str]; 8] = [
    &[LINE, CONSTRUCTION_LINE, "sketch.line.midpoint", TRIM],
    &[
        "sketch.rectangle.two_point",
        "sketch.rectangle.center",
        "sketch.rectangle.three_point",
        "sketch.rectangle.edge_center",
        "sketch.rectangle.rounded",
    ],
    &["sketch.arc.three_point", "sketch.arc.center_point", "sketch.arc.tangent"],
    &["sketch.slot.center_to_center", "sketch.slot.overall", "sketch.slot.center_point", "sketch.slot.arc_three_point", "sketch.slot.arc_center"],
    &["sketch.polygon.inscribed", "sketch.polygon.circumscribed", "sketch.polygon.edge"],
    &["sketch.spline.fit_point", "sketch.spline.control_point", "sketch.spline.control_point_5"],
    &["sketch.ellipse", "sketch.conic"],
    &["sketch.circle.center", "sketch.circle.two_point", "sketch.circle.three_point"],
];

/// Where the tool `cmd` is among [`FAMILIES`]: its kind of shape, and which way of drawing it.
pub fn family_of(cmd: &str) -> Option<(usize, usize)> {
    FAMILIES.iter().enumerate().find_map(|(f, variants)| variants.iter().position(|v| *v == cmd).map(|v| (f, v)))
}

/// The tool ring's entry named `id` (a kept name, as the favourite tools are saved: any text);
/// `None` for a name the ring does not have.
pub fn ring_entry(id: &str) -> Option<&'static str> {
    FAMILIES.iter().flat_map(|ways| ways.iter()).copied().find(|cmd| *cmd == id)
}

/// The tool `cmd`'s icon, as its ribbon button shows it (the [`CONSTRUCTION_LINE`]'s, the palette's
/// Construction line type); `None` for a command with none.
pub fn icon(cmd: &str) -> Option<&'static str> {
    if cmd == CONSTRUCTION_LINE {
        return Some("construction");
    }
    // Select: the selection's own icon (Select's, `select.set`).
    if cmd == SELECT {
        return Some("select");
    }
    solidcraft_engine::find_command(cmd).map(|c| c.icon).filter(|icon| !icon.is_empty())
}

/// The relations the right stick's carousel offers while a selection of the open sketch fits
/// one, in the order the A-menu's Sketch selection context stocks them (`vr_arc_contexts`). Not
/// Dimension: it waits for its value to be placed by a press (a latched tool), so it is not done
/// at once on the selection.
pub const RELATIONS: [&str; 11] = [
    "sketch.constraint.horizontal_vertical",
    "sketch.constraint.coincident",
    "sketch.constraint.tangent",
    "sketch.constraint.equal",
    "sketch.constraint.parallel",
    "sketch.constraint.perpendicular",
    "sketch.constraint.fix",
    "sketch.constraint.midpoint",
    "sketch.constraint.concentric",
    "sketch.constraint.collinear",
    "sketch.constraint.symmetry",
];

/// Normal/Construction, offered with the relations ([`relations`]) while a curve of the sketch
/// is selected: the selected curves switch together between normal and construction geometry
/// ([`construct`]). No relation: it stays on offer once done, to switch them back.
pub const CONSTRUCTION: &str = "sketch.construction";

/// The most [`relations`] offers at once.
pub const OFFERED: usize = RELATIONS.len() + 1;

/// The relations that take `if_redundant` (all but Fix and Symmetry): applied from the headset,
/// one the sketch already determines is refused rather than kept as redundant.
const REFUSES_REDUNDANT: [&str; 9] = [
    "sketch.constraint.horizontal_vertical",
    "sketch.constraint.coincident",
    "sketch.constraint.tangent",
    "sketch.constraint.equal",
    "sketch.constraint.parallel",
    "sketch.constraint.perpendicular",
    "sketch.constraint.midpoint",
    "sketch.constraint.concentric",
    "sketch.constraint.collinear",
];

/// The [`RELATIONS`] the session's selection takes whole and at once, as the A-menu's Sketch
/// selection context offers them (`vr_arc_contexts::fits`: the command's own selection rule,
/// `CommandSpec::for_selection`), so whatever the commands take (the sketch's curves and points,
/// model geometry they accept) comes in as they take it. Nothing outside a sketch that the trigger
/// draws in ([`can_draw`]), nor for a selection holding nothing of the sketch, nor a body's edge
/// or corner (only bodies, faces, features, planes or axes). After them [`CONSTRUCTION`], with a
/// curve of the sketch selected.
pub fn relations(app: &SolveApp) -> Vec<&'static str> {
    let related =
        app.session.selection.iter().any(|s| {
            matches!(s, Sel::SketchCurve { .. } | Sel::SketchPoint { .. } | Sel::SketchMidpoint { .. } | Sel::Edge { .. } | Sel::Vertex { .. })
        });
    if !can_draw(app) || !related {
        return Vec::new();
    }
    RELATIONS.into_iter().chain([CONSTRUCTION]).filter(|id| crate::vr_arc_contexts::fits(app, id)).collect()
}

/// The selected curves of the open sketch switched together between normal and construction
/// geometry, as the window's Normal/Construction switches them (`sketch.construction`: to
/// construction unless all of them are already): one undo step, the selection kept. Whether
/// they are construction geometry now; why not, where nothing was switched.
pub fn construct(app: &mut SolveApp) -> Result<bool, String> {
    let curves: Vec<&str> = app.session.selection.iter().filter_map(|s| if let Sel::SketchCurve { id, .. } = s { Some(id.as_str()) } else { None }).collect();
    if curves.is_empty() {
        return Err(solidcraft_ui_text::format("vr.relation_unfit", &[("relation", &name(app, CONSTRUCTION))]));
    }
    let params = serde_json::json!({ "curves": curves });
    app.run(CONSTRUCTION, params).map(|out| out.get("construction").and_then(serde_json::Value::as_bool).unwrap_or(true))
}

/// The selection cleared, as the window's Esc clears it (`select.clear`).
pub fn clear_selection(app: &mut SolveApp) {
    let _ = app.session.execute("select.clear", &serde_json::json!({}));
}

/// Apply the relation `id` to the selection as it is, as its button does at once (its command
/// with the parameters the selection gives, one undo step), keeping the selection so another can
/// follow; one the sketch already determines is refused ([`REFUSES_REDUNDANT`]). Why not, where it
/// was not applied: the selection does not fit it, or the command (the solver) refused it.
pub fn relate(app: &mut SolveApp, id: &str) -> Result<(), String> {
    relate_as(app, id, None)
}

/// [`relate`], the Horizontal/Vertical relation told which of the two it is (`mode`:
/// "horizontal" or "vertical", as the word said names it; `None`, or any other relation: as the
/// selection runs now).
pub fn relate_as(app: &mut SolveApp, id: &str, mode: Option<&str>) -> Result<(), String> {
    let Some(mut params) = solidcraft_engine::find_command(id).and_then(|c| c.for_selection(&app.session)) else {
        return Err(solidcraft_ui_text::format("vr.relation_unfit", &[("relation", &name(app, id))]));
    };
    if REFUSES_REDUNDANT.contains(&id)
        && params.get("curves").is_none()
        && let Some(fields) = params.as_object_mut()
    {
        fields.insert("if_redundant".into(), serde_json::json!("refuse"));
    }
    if id == "sketch.constraint.horizontal_vertical"
        && let Some(mode) = mode
        && let Some(fields) = params.as_object_mut()
    {
        fields.insert("mode".into(), serde_json::json!(mode));
    }
    app.run(id, params).map(|_| ())
}

/// The extra sketch tools (`sketch_tools`) that draw by the trigger's gestures: the ones that
/// place points one after the other on the sketch's plane, as the others do (`tools::place`
/// puts their points down too). A spline takes points until it is ended (the right B).
const EXTRA: [&str; 10] = [
    "sketch.line.midpoint",
    "sketch.arc.tangent",
    "sketch.slot.center_point",
    "sketch.slot.arc_three_point",
    "sketch.slot.arc_center",
    "sketch.spline.fit_point",
    "sketch.spline.control_point",
    "sketch.spline.control_point_5",
    "sketch.ellipse",
    "sketch.conic",
];

/// Whether the tool `cmd` draws by the trigger's gestures: the Line tool, every sketch tool
/// that places two or three points on the sketch's plane (its first two by a drag), and the
/// extra tools that place points ([`EXTRA`]). Not the 3D sketch's tools, nor the tools a single
/// click places (a point, text) or that pick entities.
pub fn draws(cmd: &str) -> bool {
    if cmd.ends_with("3d") {
        return false;
    }
    cmd == LINE || EXTRA.contains(&cmd) || Tool::for_command(cmd).is_some_and(|t| matches!(t.kind, Kind::Draw(n) if n >= 2))
}

/// Whether the right trigger draws now: a sketch on a plane is open in the view (not a 3D one),
/// no dialog is, no dimension's value is being typed, and no tool runs or a drawing tool does
/// ([`draws`]). A tool that picks (a constraint, Trim, Dimension) keeps the trigger's click.
pub fn can_draw(app: &SolveApp) -> bool {
    crate::sketch_view::active_sketch(app).is_some()
        && !crate::sketch3d::active(app)
        && app.dialog.is_none()
        && !crate::dim_view::editing()
        && app.tool.as_ref().is_none_or(|t| draws(t.cmd))
}

/// The drawing tool running ([`draws`]), if one is.
pub fn running(app: &SolveApp) -> Option<&'static str> {
    app.tool.as_ref().map(|t| t.cmd).filter(|cmd| draws(cmd))
}

/// The points the running tool has placed (the sketch's plane, millimetres).
pub fn points(app: &SolveApp) -> Vec<[f64; 2]> {
    app.tool.as_ref().map(|t| t.pts.iter().map(|p| [p.0.x, p.0.y]).collect()).unwrap_or_default()
}

/// Where the running tool would put its next point (the sketch's plane), and whether that is
/// snapped to something of the sketch (a point, a curve, a midpoint).
pub fn hover(app: &SolveApp) -> Option<([f64; 2], bool)> {
    let (p, snap) = app.tool.as_ref()?.hover.as_ref()?;
    Some(([p.x, p.y], snap.is_some()))
}

/// The running tool's next point at `at` (the sketch's plane), moved there by the hand's fine
/// control or its snapping: no longer on what it snapped to.
pub fn set_hover(app: &mut SolveApp, at: [f64; 2]) {
    if let Some(t) = app.tool.as_mut().filter(|_| at.iter().all(|v| v.is_finite())) {
        t.hover = Some((Vec2::new(at[0], at[1]), None));
    }
}

/// Where the ray from `origin` along `direction` (the design's units) meets the open sketch's
/// plane, in the design, ahead of it.
pub fn on_plane(app: &SolveApp, origin: [f64; 3], direction: [f64; 3]) -> Option<[f64; 3]> {
    let o = cad_values::Vec3::new(origin[0], origin[1], origin[2]);
    let d = cad_values::Vec3::new(direction[0], direction[1], direction[2]).normalized()?;
    let state = crate::open_meshing::session_world(&app.session);
    let plane = state.sketch(crate::sketch_view::active_sketch(app)?)?.plane;
    let p = plane.intersect_ray(o, d).filter(|p| p.is_finite() && (*p - o).dot(d) > 0.0)?;
    Some([p.x, p.y, p.z])
}

/// The same point in the sketch's own plane (millimetres, its x and y).
pub fn on_sketch(app: &SolveApp, origin: [f64; 3], direction: [f64; 3]) -> Option<[f64; 2]> {
    let p = on_plane(app, origin, direction)?;
    let state = crate::open_meshing::session_world(&app.session);
    let plane = state.sketch(crate::sketch_view::active_sketch(app)?)?.plane;
    let local = plane.to_local(cad_values::Vec3::new(p[0], p[1], p[2]));
    Some([local.x, local.y])
}

/// Trim on the tool ring (with the lines, the last of them, [`FAMILIES`]): not run as the window's
/// tool, the headset trims with it itself: a click the piece nearest it ([`trim_nearest`],
/// [`trim`]), a drag every piece its path crosses, with SolidCraft's own Trim Along Path
/// ([`trim_path_preview`], [`trim_path`]).
pub const TRIM: &str = "sketch.trim";

/// The trimmable curves of the open sketch (as solved now) with their exact pieces: what Trim may
/// change (not an infinite line, nor geometry projected from elsewhere, which it refuses), each
/// piece as the sketch keeps it exactly (lines, arcs, the circle's halves, an ellipse's conics, a
/// spline's Béziers; a spline of a kind with no exact pieces as its own polyline).
fn trimmable(app: &SolveApp) -> Vec<(String, Vec<cad_values::Seg2>)> {
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = crate::sketch_view::active_sketch(app).and_then(|id| state.sketch(id)) else { return Vec::new() };
    let sk = &ss.sketch;
    (0..sk.curves.len())
        .filter_map(|ci| {
            let c = sk.curves.get(ci)?;
            if c.infinite || sk.is_linked_curve(ci) {
                return None;
            }
            Some((c.id.clone(), sk.exact_segs(ci).unwrap_or_else(|| sk.segs(ci))))
        })
        .collect()
}

/// Where the segment from `a` to `b` (the open sketch's plane) crosses the curves Trim may change,
/// on their exact geometry, in order along it: how far along it (0 to 1), the curve, and the
/// point. A curve only touched (not crossed) at a point counts where the touch is found.
pub fn crossings(app: &SolveApp, a: [f64; 2], b: [f64; 2]) -> Vec<(f64, String, [f64; 2])> {
    let (a, b) = (Vec2::new(a[0], a[1]), Vec2::new(b[0], b[1]));
    if !(a.is_finite() && b.is_finite()) || a.dist(b) <= 1e-12 {
        return Vec::new();
    }
    let mut found: Vec<(f64, String, [f64; 2])> = trimmable(app)
        .into_iter()
        .flat_map(|(id, segs)| {
            segs.iter().flat_map(|seg| seg_crossings(a, b, seg)).map(|(t, q)| (t, id.clone(), [q.x, q.y])).collect::<Vec<_>>()
        })
        .collect();
    found.sort_by(|x, y| x.0.total_cmp(&y.0));
    found
}

/// Where the segment `a`–`b` crosses the exact piece `seg`: the parameter along `a`–`b` (0 to 1)
/// and the point. A line and an arc in closed form; a Bézier or a conic by the sign of its
/// distance across the segment's line, a polynomial in its own parameter, each change of sign
/// narrowed down by halving.
fn seg_crossings(a: Vec2, b: Vec2, seg: &cad_values::Seg2) -> Vec<(f64, Vec2)> {
    use cad_values::Seg2;
    let r = b - a;
    let len2 = r.dot(r);
    let along = |q: Vec2| (q - a).dot(r) / len2;
    let on = |t: f64| (-1e-12..=1.0 + 1e-12).contains(&t);
    match *seg {
        Seg2::Line { a: c, b: d } => {
            let s = d - c;
            let den = r.cross(s);
            if den.abs() <= 1e-15 * len2.max(s.dot(s)).max(1e-30) {
                return Vec::new();
            }
            let t = (c - a).cross(s) / den;
            let u = (c - a).cross(r) / den;
            if on(t) && on(u) { vec![(t.clamp(0.0, 1.0), a + r * t)] } else { Vec::new() }
        }
        Seg2::Arc { center, radius, start, sweep } => {
            // |a + r t − centre|² = radius²
            let f = a - center;
            let (qa, qb, qc) = (len2, 2.0 * f.dot(r), f.dot(f) - radius * radius);
            let disc = qb * qb - 4.0 * qa * qc;
            if disc < 0.0 || qa <= 0.0 {
                return Vec::new();
            }
            let root = disc.sqrt();
            let within = |q: Vec2| {
                let angle = (q - center).angle();
                if sweep >= 0.0 {
                    (angle - start).rem_euclid(std::f64::consts::TAU) <= sweep + 1e-12
                } else {
                    (start - angle).rem_euclid(std::f64::consts::TAU) <= -sweep + 1e-12
                }
            };
            let mut out: Vec<(f64, Vec2)> = Vec::new();
            for t in [(-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa)] {
                let q = a + r * t;
                if on(t) && within(q) && !out.iter().any(|(u, _)| (u - t).abs() < 1e-12) {
                    out.push((t.clamp(0.0, 1.0), q));
                }
            }
            out
        }
        Seg2::Cubic { p0, p1, p2, p3 } => curve_crossings(a, r, |t| bezier(&[p0, p1, p2, p3], t), along),
        Seg2::Bezier { n, p } => {
            let points: Vec<Vec2> = p.iter().take(usize::from(n) + 1).copied().collect();
            curve_crossings(a, r, |t| bezier(&points, t), along)
        }
        Seg2::Conic { a: c0, apex, b: c1, w } => curve_crossings(
            a,
            r,
            |t| {
                let (u, v) = (1.0 - t, t);
                let (k0, k1, k2) = (u * u, 2.0 * u * v * w, v * v);
                let den = k0 + k1 + k2;
                (c0 * k0 + apex * k1 + c1 * k2) * (1.0 / den)
            },
            along,
        ),
    }
}

/// The point at `t` (0 to 1) of the Bézier over `points` (de Casteljau).
fn bezier(points: &[Vec2], t: f64) -> Vec2 {
    let mut p: Vec<Vec2> = points.to_vec();
    let n = p.len();
    for level in 1..n {
        for i in 0..n - level {
            if let (Some(x), Some(y)) = (p.get(i).copied(), p.get(i + 1).copied()) {
                if let Some(slot) = p.get_mut(i) {
                    *slot = x + (y - x) * t;
                }
            }
        }
    }
    p.first().copied().unwrap_or(Vec2::new(f64::NAN, f64::NAN))
}

/// Where the curve `at` (its parameter 0 to 1 to its point) crosses the segment from `a` along
/// `r`: each change of sign of its distance across the segment's line, found among
/// [`CURVE_SAMPLES`] steps and halved down to its point, kept where it lies on the segment
/// (`along`: how far along it a point is).
fn curve_crossings(a: Vec2, r: Vec2, at: impl Fn(f64) -> Vec2, along: impl Fn(Vec2) -> f64) -> Vec<(f64, Vec2)> {
    const CURVE_SAMPLES: usize = 64;
    let side = |t: f64| (at(t) - a).cross(r);
    let mut out = Vec::new();
    let mut t0 = 0.0;
    let mut d0 = side(t0);
    for k in 1..=CURVE_SAMPLES {
        let t1 = k as f64 / CURVE_SAMPLES as f64;
        let d1 = side(t1);
        if d0.is_finite() && d1.is_finite() && (d0 == 0.0 || d0.signum() != d1.signum()) {
            let (mut lo, mut hi, mut dlo) = (t0, t1, d0);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                let dm = side(mid);
                if dm == 0.0 {
                    lo = mid;
                    hi = mid;
                    break;
                }
                if dm.signum() == dlo.signum() {
                    lo = mid;
                    dlo = dm;
                } else {
                    hi = mid;
                }
            }
            let q = at(0.5 * (lo + hi));
            let t = along(q);
            if q.is_finite() && (-1e-12..=1.0 + 1e-12).contains(&t) && !out.iter().any(|(u, _): &(f64, Vec2)| (u - t).abs() < 1e-12) {
                out.push((t.clamp(0.0, 1.0), q));
            }
        }
        (t0, d0) = (t1, d1);
    }
    out
}

/// The piece Trim's click takes at `at` (the open sketch's plane): the curve nearest it, within
/// `reach` (the sketch's units), where a short cross through `at` meets it on its exact geometry,
/// and that point.
pub fn trim_nearest(app: &SolveApp, at: [f64; 2], reach: f64) -> Option<(String, [f64; 2])> {
    if !(reach.is_finite() && reach > 0.0) {
        return None;
    }
    let arms = [([at[0] - reach, at[1]], [at[0] + reach, at[1]]), ([at[0], at[1] - reach], [at[0], at[1] + reach])];
    arms.iter()
        .flat_map(|(a, b)| crossings(app, *a, *b))
        .map(|(_, id, q)| ((q[0] - at[0]).hypot(q[1] - at[1]), id, q))
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, id, q)| (id, q))
}

/// The piece of curve `id` at `at` (the open sketch's plane) trimmed as Trim's click trims it
/// (`sketch.trim`: between the nearest crossings or points on the curve; a lone closed curve
/// goes whole). Why not, where it was refused.
pub fn trim(app: &mut SolveApp, id: &str, at: [f64; 2]) -> Result<(), String> {
    app.session
        .execute("sketch.trim", &serde_json::json!({"curve": id, "at": at}))
        .map(|_| ())
        .map_err(|e| crate::friendly_error("sketch.trim", &e.to_string()))
}

/// The pieces the path `points` (the open sketch's plane) would remove, each as a polyline there:
/// Trim Along Path's dry run (`sketch.trim.path`, on a copy of the sketch: nothing changes). None
/// where the path crosses nothing or the command refuses it.
pub fn trim_path_preview(app: &mut SolveApp, points: &[[f64; 2]]) -> Vec<Vec<[f64; 2]>> {
    if points.len() < 2 {
        return Vec::new();
    }
    let Ok(reply) = app.session.execute("sketch.trim.path", &serde_json::json!({"points": points, "dry_run": true})) else { return Vec::new() };
    let number = |v: &serde_json::Value| v.as_f64().filter(|n| n.is_finite());
    let point = |v: &serde_json::Value| Some([number(v.get(0)?)?, number(v.get(1)?)?]);
    reply["removed"].as_array().into_iter().flatten().map(|piece| piece.as_array().into_iter().flatten().filter_map(point).collect()).collect()
}

/// Every piece the path `points` (the open sketch's plane) crosses trimmed, as Trim Along Path
/// trims them (`sketch.trim.path`: in order along the path, one undo step). How many were
/// trimmed and why a crossing was passed over (the first reason); why not at all, where the
/// command refused.
pub fn trim_path(app: &mut SolveApp, points: &[[f64; 2]]) -> Result<(usize, Option<String>), String> {
    let reply = app
        .session
        .execute("sketch.trim.path", &serde_json::json!({"points": points}))
        .map_err(|e| crate::friendly_error("sketch.trim.path", &e.to_string()))?;
    let cut = reply["trimmed"].as_array().map_or(0, Vec::len);
    let skipped = reply["skipped"].as_array().and_then(|reasons| reasons.first()).and_then(|reason| reason.as_str()).map(str::to_string);
    Ok((cut, skipped))
}

/// The curves Trim may change ([`trimmable`]) that the path `points` (the open sketch's plane)
/// crosses from its piece `from` on (the piece from point `from` to the next), on their exact
/// geometry: each curve's id once, in the order the path meets them.
pub fn crossed_curves(app: &SolveApp, points: &[[f64; 2]], from: usize) -> Vec<String> {
    let curves = trimmable(app);
    let mut found: Vec<String> = Vec::new();
    for pair in points.get(from..).unwrap_or(&[]).windows(2) {
        let (Some(a), Some(b)) = (pair.first(), pair.get(1)) else { continue };
        let (a, b) = (Vec2::new(a[0], a[1]), Vec2::new(b[0], b[1]));
        if !(a.is_finite() && b.is_finite()) || a.dist(b) <= 1e-12 {
            continue;
        }
        let mut met: Vec<(f64, &str)> = curves
            .iter()
            .filter(|(id, _)| !found.iter().any(|f| f == id))
            .filter_map(|(id, segs)| {
                segs.iter().flat_map(|seg| seg_crossings(a, b, seg)).map(|(t, _)| t).min_by(f64::total_cmp).map(|t| (t, id.as_str()))
            })
            .collect();
        met.sort_by(|x, y| x.0.total_cmp(&y.0));
        found.extend(met.into_iter().map(|(_, id)| id.to_string()));
    }
    found
}

/// The way `way` of the design laid on the open sketch's plane, of length 1 there: which way
/// across the sketch something that runs along `way` in the design goes. `None` for a way square
/// to the plane, or with no sketch open.
pub fn plane_way(app: &SolveApp, way: [f64; 3]) -> Option<[f64; 2]> {
    let state = crate::open_meshing::session_world(&app.session);
    let plane = state.sketch(crate::sketch_view::active_sketch(app)?)?.plane;
    let from = plane.to_world(Vec2::new(0.0, 0.0));
    let to = plane.to_local(from + cad_values::Vec3::new(way[0], way[1], way[2]));
    let length = to.x.hypot(to.y);
    (length.is_finite() && length > 1e-6).then(|| [to.x / length, to.y / length])
}

/// The corners of the selection box dragged from `a` to `b` (the open sketch's plane) with its
/// sides along `right` (of length 1) and square to it, in order round it.
pub fn box_corners(a: [f64; 2], b: [f64; 2], right: [f64; 2]) -> [[f64; 2]; 4] {
    let up = [-right[1], right[0]];
    let along = |p: [f64; 2], way: [f64; 2]| p[0] * way[0] + p[1] * way[1];
    let (x0, x1) = (along(a, right).min(along(b, right)), along(a, right).max(along(b, right)));
    let (y0, y1) = (along(a, up).min(along(b, up)), along(a, up).max(along(b, up)));
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|[x, y]| [right[0] * x + up[0] * y, right[1] * x + up[1] * y])
}

/// The curves of the open sketch the selection box from `a` to `b` takes ([`box_corners`]), as
/// the window's box does: a window (`crossing` false, dragged to the right) those wholly inside
/// it, a crossing box (dragged to the left) those inside it or touched by it. Which side a curve
/// is on is found on its exact geometry: a curve none of the box's sides crosses ([`crossings`])
/// is inside when a point of it is. The curves Trim may change ([`trimmable`]), each id once.
pub fn box_curves(app: &SolveApp, a: [f64; 2], b: [f64; 2], right: [f64; 2], crossing: bool) -> Vec<String> {
    let ok = |p: [f64; 2]| p[0].is_finite() && p[1].is_finite();
    if !(ok(a) && ok(b) && ok(right)) {
        return Vec::new();
    }
    let corners = box_corners(a, b, right);
    let mut crossed: Vec<String> = Vec::new();
    for k in 0..4 {
        for (_, id, _) in crossings(app, corners[k], corners[(k + 1) % 4]) {
            if !crossed.contains(&id) {
                crossed.push(id);
            }
        }
    }
    let up = [-right[1], right[0]];
    let along = |p: Vec2, way: [f64; 2]| p.x * way[0] + p.y * way[1];
    let (c0, c2) = (Vec2::new(corners[0][0], corners[0][1]), Vec2::new(corners[2][0], corners[2][1]));
    let inside = |p: Vec2| {
        let (x, y) = (along(p, right), along(p, up));
        x >= along(c0, right) && x <= along(c2, right) && y >= along(c0, up) && y <= along(c2, up)
    };
    let mut taken: Vec<String> = if crossing { crossed.clone() } else { Vec::new() };
    for (id, segs) in trimmable(app) {
        if crossed.contains(&id) {
            continue;
        }
        // A point of the curve itself: where its first exact piece begins.
        if segs.first().and_then(|seg| crate::vr_sketch_edit::piece_point(seg, 0.0)).is_some_and(inside) {
            taken.push(id);
        }
    }
    taken
}

/// Curve `id` of the open sketch as a polyline on its plane, to show it by (never to decide
/// anything by). Empty where there is no such curve.
pub fn curve_outline(app: &SolveApp, id: &str) -> Vec<[f64; 2]> {
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = crate::sketch_view::active_sketch(app).and_then(|sketch| state.sketch(sketch)) else { return Vec::new() };
    let sk = &ss.sketch;
    sk.curves.iter().position(|c| c.id == id).map(|ci| sk.polyline(ci).into_iter().map(|p| [p.x, p.y]).collect()).unwrap_or_default()
}

/// The curves `ids` of the open sketch deleted whole, as the window deletes them (`sketch.delete`,
/// one undo step). How many went, or why none did.
pub fn delete_curves(app: &mut SolveApp, ids: &[String]) -> Result<usize, String> {
    if ids.is_empty() {
        return Ok(0);
    }
    app.run("sketch.delete", serde_json::json!({ "entities": ids }))?;
    Ok(ids.len())
}

/// With nothing open, the flat face or the plane (an origin or a construction one, where shown)
/// the design's pointer is on (`vr_point::over`), as New Sketch takes it, and where the ray is on
/// it (the design's units). Flat by the face's exact surface (`dialogs::planar_face`). On a
/// finished sketch's automatic border lying on the face (its projected curves, or a closed shape
/// made of them alone, [`automatic_profile`]), the face behind it: drawing there starts again.
pub fn face_at(app: &SolveApp) -> Option<(Sel, [f64; 3])> {
    if crate::vr_point::wanted(app) {
        return None;
    }
    let over = crate::vr_point::over(app)?;
    let on_border = match over {
        Hit::Profile { sketch, index } => automatic_profile(app, *sketch, *index),
        Hit::SketchCurve { sketch, id, .. } => projected_curve(app, *sketch, id),
        _ => false,
    };
    let hit = if on_border { app.viewport.headset_face_behind.as_ref()? } else { over };
    let (sel, point) = match hit {
        Hit::Face { body, index, point } if crate::dialogs::planar_face(&app.session, body, *index).is_some() => {
            (Sel::Face { body: body.clone(), index: *index, point: *point }, *point)
        }
        Hit::Plane { name, point, feature } => (Sel::Plane { name: name.clone(), feature: *feature }, *point),
        _ => return None,
    };
    point.is_finite().then_some((sel, [point.x, point.y, point.z]))
}

/// Whether the closed shape `index` of sketch `sketch` is bounded only by projected curves (the
/// automatic border a sketch on a face starts with), none the user drew.
pub fn automatic_profile(app: &SolveApp, sketch: u64, index: usize) -> bool {
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return false };
    let Some(profile) = ss.profiles.get(index) else { return false };
    !profile.outer_curves.is_empty()
        && profile.outer_curves.iter().all(|id| ss.sketch.curve_index(id).and_then(|i| ss.sketch.curves.get(i)).is_some_and(|c| c.link.is_some()))
}

/// Whether curve `id` of sketch `sketch` is projected (reference) geometry.
fn projected_curve(app: &SolveApp, sketch: u64, id: &str) -> bool {
    let state = crate::open_meshing::session_world(&app.session);
    state.sketch(sketch).and_then(|ss| ss.sketch.curve_index(id).and_then(|i| ss.sketch.curves.get(i)).map(|c| c.link.is_some())).unwrap_or(false)
}

/// Whether the open sketch holds nothing the user drew: no curve, point or 3D curve of its own,
/// only projected (reference) geometry, so leaving it can take it away again.
pub fn untouched(app: &SolveApp) -> bool {
    let Some(sid) = crate::sketch_view::active_sketch(app) else { return false };
    let Ok(sketch) = app.session.doc.sketch(sid) else { return false };
    sketch.curves.iter().all(|c| c.link.is_some())
        && sketch.points.iter().all(|p| p.link.is_some() || p.id == "origin")
        && sketch.wires.iter().all(|w| w.fit.is_empty() && w.ink_diameter.is_none())
}

/// With nothing open, the closed shape of a shown sketch the design's pointer is on
/// (`vr_point::over`), as a pick takes it: what the trigger held there and the hand moved across
/// the sketch's plane pulls out into an Extrude.
pub fn profile_over(app: &SolveApp) -> Option<Sel> {
    if crate::vr_point::wanted(app) {
        return None;
    }
    let open = crate::sketch_view::active_sketch(app);
    match crate::vr_point::over(app)? {
        // A shape of the automatic border alone is the face's, for drawing on it ([`face_at`]).
        // A region of a sketch selected whole: the whole sketch (a pull takes all its regions).
        Hit::Profile { sketch, index } if !automatic_profile(app, *sketch, *index) => {
            if app.session.selection.contains(&Sel::Feature { id: *sketch }) {
                Some(Sel::Feature { id: *sketch })
            } else {
                Some(Sel::Profile { sketch: *sketch, index: *index })
            }
        }
        // A curve or a point of a finished sketch: the whole sketch (all its closed regions).
        Hit::SketchCurve { sketch, .. } | Hit::SketchPoint { sketch, .. } | Hit::SketchMidpoint { sketch, .. } if open != Some(*sketch) => {
            Some(Sel::Feature { id: *sketch })
        }
        _ => None,
    }
}

/// The finished sketch the headset's ray is on with nothing open (a curve, a point or one of its
/// closed regions, not one of the automatic border alone), and whether on its curves or points
/// (the whole sketch lit) rather than in a region.
pub fn sketch_over(app: &SolveApp) -> Option<(u64, bool)> {
    if crate::vr_point::wanted(app) {
        return None;
    }
    match profile_over(app)? {
        Sel::Profile { sketch, .. } => Some((sketch, false)),
        Sel::Feature { id } => Some((id, true)),
        _ => None,
    }
}

/// A finished sketch as [`sketch_touched`] asks about it: its place in the timeline, its own
/// curves sampled whole and its own points (the design's units), and the box round them all.
struct TouchedSketch {
    id: u64,
    place: usize,
    low: [f64; 3],
    high: [f64; 3],
    curves: Vec<Vec<cad_values::Vec3>>,
    points: Vec<cad_values::Vec3>,
}

impl TouchedSketch {
    /// Whether a ball at `c` of `radius` touches a curve or a point of it: none outside its box.
    fn touches(&self, c: cad_values::Vec3, radius: f64) -> bool {
        let at = [c.x, c.y, c.z];
        if (0..3).any(|k| at[k] < self.low[k] - radius || at[k] > self.high[k] + radius) {
            return false;
        }
        let near_segment = |a: cad_values::Vec3, b: cad_values::Vec3| {
            let ab = b - a;
            let len2 = ab.dot(ab);
            let t = if len2 > 1e-24 { ((c - a).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
            (a + ab * t).dist(c) <= radius
        };
        self.curves.iter().any(|piece| piece.windows(2).any(|w| matches!(w, [a, b] if near_segment(*a, *b)))) || self.points.iter().any(|p| p.dist(c) <= radius)
    }
}

/// What the kept sketches of [`sketch_touched`] were made for: the world shown (which one it
/// is), the design and its revision, and the sketch open.
type TouchedFor = (*const solidcraft_engine::doc::ModelState, u64, u64, Option<u64>);

thread_local! {
    /// The finished sketches shown as [`sketch_touched`] last made them, the newest first: made
    /// again only when the world shown, the design or the sketch open is another, so a ball that
    /// only moves samples no curve.
    static TOUCHED: std::cell::RefCell<(Option<TouchedFor>, Vec<TouchedSketch>)> = const { std::cell::RefCell::new((None, Vec::new())) };
}

/// The finished sketches shown (not the one `open`), each with its curves sampled and its box,
/// the newest first.
fn touched_sketches(app: &SolveApp, st: &solidcraft_engine::doc::ModelState, open: Option<u64>) -> Vec<TouchedSketch> {
    let place = |id: u64| app.session.doc.features.iter().position(|f| f.id == id).unwrap_or(0);
    let mut out = Vec::new();
    for id in crate::viewport::visible_sketches(app) {
        if Some(id) == open {
            continue;
        }
        let Some(ss) = st.sketch(id) else { continue };
        let mut budget = 20_000usize;
        let mut curves = Vec::new();
        for index in (0..ss.sketch.curves.len()).filter(|i| ss.sketch.curves.get(*i).is_some_and(|c| c.link.is_none())) {
            curves.extend(crate::sketch_display::curve_whole(&ss.sketch, index, &ss.plane, None, &mut budget));
        }
        let points: Vec<cad_values::Vec3> = ss.sketch.points.iter().filter(|p| p.link.is_none() && p.id != "origin").map(|p| ss.plane.to_world(p.pos)).collect();
        let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in curves.iter().flatten().chain(&points) {
            for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                low[k] = low[k].min(v);
                high[k] = high[k].max(v);
            }
        }
        out.push(TouchedSketch { id, place: place(id), low, high, curves, points });
    }
    out.sort_by(|a, b| b.place.cmp(&a.place));
    out
}

/// The finished sketch (not the one open, shown) a ball at `centre` of `radius` (the design's
/// units) touches a curve or a point of: the grab sphere on a sketch's line lights and takes the
/// whole sketch. Its automatic border (projected curves, hidden outside it) does not count. Of two,
/// the newer. `None` with something open that takes the pointer.
///
/// Asked every frame the ball is free, so with `kept` the sketches' sampled curves are kept from
/// frame to frame ([`TOUCHED`]) and a sketch whose box the ball is outside is not looked into.
/// Without it every curve is sampled anew each time (as it was; kept so the two can be compared
/// on a headset).
pub fn sketch_touched(app: &SolveApp, centre: [f64; 3], radius: f64, kept: bool) -> Option<u64> {
    if crate::vr_point::wanted(app) || !(radius.is_finite() && radius > 0.0) || !centre.iter().all(|v| v.is_finite()) {
        return None;
    }
    if kept {
        let open = crate::sketch_view::active_sketch(app);
        let st = crate::open_meshing::shown_world(app);
        let made_for: TouchedFor = (std::sync::Arc::as_ptr(&st), app.session.uid, app.session.revision, open);
        let c = cad_values::Vec3::new(centre[0], centre[1], centre[2]);
        return TOUCHED.with(|touched| {
            let mut touched = touched.borrow_mut();
            if touched.0 != Some(made_for) {
                touched.1 = touched_sketches(app, &st, open);
                touched.0 = Some(made_for);
            }
            touched.1.iter().find(|sketch| sketch.touches(c, radius)).map(|sketch| sketch.id)
        });
    }
    let open = crate::sketch_view::active_sketch(app);
    let st = crate::open_meshing::shown_world(app);
    let c = cad_values::Vec3::new(centre[0], centre[1], centre[2]);
    let near_segment = |a: cad_values::Vec3, b: cad_values::Vec3| {
        let ab = b - a;
        let len2 = ab.dot(ab);
        let t = if len2 > 1e-24 { ((c - a).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
        (a + ab * t).dist(c) <= radius
    };
    let place = |id: u64| app.session.doc.features.iter().position(|f| f.id == id).unwrap_or(0);
    let mut best: Option<u64> = None;
    for id in crate::viewport::visible_sketches(app) {
        if Some(id) == open || best.is_some_and(|b| place(b) > place(id)) {
            continue;
        }
        let Some(ss) = st.sketch(id) else { continue };
        let mut budget = 20_000usize;
        let curves = (0..ss.sketch.curves.len()).filter(|i| ss.sketch.curves.get(*i).is_some_and(|c| c.link.is_none()));
        let on_curve = curves.into_iter().any(|index| {
            crate::sketch_display::curve_whole(&ss.sketch, index, &ss.plane, None, &mut budget)
                .iter()
                .any(|piece| piece.windows(2).any(|w| matches!(w, [a, b] if near_segment(*a, *b))))
        });
        let on_point = || {
            ss.sketch.points.iter().filter(|p| p.link.is_none() && p.id != "origin").any(|p| ss.plane.to_world(p.pos).dist(c) <= radius)
        };
        if on_curve || on_point() {
            best = Some(id);
        }
    }
    best
}

/// Where a new sketch goes for a drawing started on `under` (a closed region of a finished sketch,
/// or the whole sketch): the plane that sketch lies on where it is an origin or a construction
/// plane, else the flat face behind it under the ray (`vr_point::face_under`'s).
pub fn surface_of(app: &SolveApp, under: &Sel) -> Option<Sel> {
    let sketch = match under {
        Sel::Profile { sketch, .. } => *sketch,
        Sel::Feature { id } => *id,
        _ => return None,
    };
    // A construction plane's pick carries its feature id as well as its name (#28984).
    let named = |plane: &solidcraft_engine::doc::PlaneRef| -> Option<(String, Option<u64>)> {
        match plane {
            solidcraft_engine::doc::PlaneRef::Origin { name } => Some((name.clone(), None)),
            solidcraft_engine::doc::PlaneRef::Construction { feature, .. } => {
                app.session.doc.feature(feature.0).map(|f| (f.name.clone(), Some(feature.0)))
            }
            _ => None,
        }
    };
    let plane = app.session.doc.feature(sketch).and_then(|f| match &f.kind {
        solidcraft_engine::doc::FeatureKind::Sketch { plane, .. } => match plane {
            solidcraft_engine::doc::PlaneRef::Flipped { base, .. } => named(base),
            plane => named(plane),
        },
        _ => None,
    });
    if let Some((name, feature)) = plane {
        return Some(Sel::Plane { name, feature });
    }
    match app.viewport.headset_face_behind.as_ref()? {
        Hit::Face { body, index, point } if crate::dialogs::planar_face(&app.session, body, *index).is_some() => {
            Some(Sel::Face { body: body.clone(), index: *index, point: *point })
        }
        _ => None,
    }
}

/// Where the ray from `origin` along `direction` (the design's units) meets the plane of sketch
/// `sketch`, ahead of it, and that plane's normal (length 1). `None` for a sketch that is not
/// there or a ray that misses its plane.
pub fn on_sketch_plane(app: &SolveApp, sketch: u64, origin: [f64; 3], direction: [f64; 3]) -> Option<([f64; 3], [f64; 3])> {
    let o = cad_values::Vec3::new(origin[0], origin[1], origin[2]);
    let d = cad_values::Vec3::new(direction[0], direction[1], direction[2]).normalized()?;
    let state = crate::open_meshing::session_world(&app.session);
    let plane = state.sketch(sketch)?.plane;
    let p = plane.intersect_ray(o, d).filter(|p| p.is_finite() && (*p - o).dot(d) > 0.0)?;
    let n = plane.normal().normalized()?;
    Some(([p.x, p.y, p.z], [n.x, n.y, n.z]))
}

/// The open sketch's plane's normal (the design's units, length 1).
pub fn normal(app: &SolveApp) -> Option<[f64; 3]> {
    let state = crate::open_meshing::session_world(&app.session);
    let n = state.sketch(crate::sketch_view::active_sketch(app)?)?.plane.normal().normalized()?;
    Some([n.x, n.y, n.z])
}

/// What a pull on the profile `under` takes into Extrude: every profile of its sketch that is
/// selected, when it is among them; else it alone.
pub fn with_selected(app: &SolveApp, under: &Sel) -> Vec<Sel> {
    let Sel::Profile { sketch: sid, .. } = under else { return vec![under.clone()] };
    let selected: Vec<Sel> = app.session.selection.iter().filter(|s| matches!(s, Sel::Profile { sketch, .. } if sketch == sid)).cloned().collect();
    if selected.contains(under) { selected } else { vec![under.clone()] }
}

/// A new sketch on `on` (a flat face or a plane), as New Sketch makes it on what it is given
/// (`dialogs::start_sketch`: `sketch.create`, one undo step). Why not, where it cannot be.
pub fn sketch_on(app: &mut SolveApp, on: &Sel) -> Result<(), String> {
    crate::dialogs::start_sketch(app, on)
}

/// Start the drawing tool `cmd` as its button does (`SolveApp::start`). Whether it runs now.
pub fn begin(app: &mut SolveApp, cmd: &str) -> bool {
    app.start(cmd);
    app.tool.as_ref().is_some_and(|t| t.cmd == cmd)
}

/// The running tool's first point where the ray from `origin` along `direction` (the design's
/// units) is, as a click of the window's there puts it (`vr_point::click`). Whether the tool has
/// a point now.
pub fn press(app: &mut SolveApp, picker: &mut crate::vr_point::RayPicker, origin: [f64; 3], direction: [f64; 3]) -> bool {
    crate::vr_point::click(app, picker, origin, direction);
    app.tool.as_ref().is_some_and(|t| !t.pts.is_empty())
}

/// What putting a point down did ([`place`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Where it went (the sketch's plane).
    pub at: [f64; 2],
    /// It went onto something of the sketch it snapped to (a point, a curve).
    pub snapped: bool,
    /// The tool's points before it and after (a shape made leaves none; a line's chain one, its
    /// new end).
    pub before: usize,
    pub after: usize,
}

impl Placed {
    /// Whether the shape it was a point of is made: its tool has no points left (a line's
    /// segment is made with each point after the first, its chain going on from its end).
    pub fn made(&self) -> bool {
        self.after == 0 && self.before > 0
    }
}

/// Put the running tool's next point down where it is ([`hover`], as moved by [`set_hover`]), as
/// a click there puts it: typed values and a line's horizontal or vertical snap as the window's
/// (`sketch_dims::placed`), then `tools::place`, which runs the shape's command once it has its
/// points. `None` with no drawing tool or no next point, and for a point on the last one, which
/// gives no extent (a click there places nothing either).
pub fn place(app: &mut SolveApp) -> Option<Placed> {
    let tool = app.tool.as_ref().filter(|t| draws(t.cmd))?;
    let hover = tool.hover.clone()?;
    let p = crate::sketch_dims::placed(app, tool, &hover);
    if tool.pts.last().is_some_and(|last| last.0 == p.0) {
        return None;
    }
    let before = tool.pts.len();
    let (at, snapped) = ([p.0.x, p.0.y], p.1.is_some());
    crate::tools::place(app, p);
    let after = app.tool.as_ref().map_or(0, |t| t.pts.len());
    Some(Placed { at, snapped, before, after })
}

/// What a size box of the shape under way holds ([`size_boxes`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeKind {
    Length,
    Angle,
    /// A count (a polygon's sides) or a shape factor.
    Number,
}

/// One size box of the shape under way: its name (`sketch_dims`: "Width", "Height", "Diameter",
/// "Length", "Angle", "Radius", "Sides"...), what it holds, and whether a value is typed into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizeBox {
    pub label: &'static str,
    pub kind: SizeKind,
    pub locked: bool,
}

/// The size boxes of the shape under way, in the window's order (the inline dimensions a typed
/// value goes into, `sketch_dims`): a rectangle's Width and Height once its first corner is down,
/// a circle's Diameter, a line's Length and Angle. None with no shape under way.
pub fn size_boxes(app: &mut SolveApp) -> Vec<SizeBox> {
    let Some(t) = app.tool.as_mut().filter(|t| draws(t.cmd) && !t.pts.is_empty()) else { return Vec::new() };
    crate::sketch_dims::sync(t);
    t.dims
        .iter()
        .map(|b| SizeBox {
            label: b.label,
            kind: match b.kind {
                solidcraft_engine::doc::expr::Kind::Length => SizeKind::Length,
                solidcraft_engine::doc::expr::Kind::Angle => SizeKind::Angle,
                _ => SizeKind::Number,
            },
            locked: b.locked,
        })
        .collect()
}

/// The names of every size box the running drawing tool shows at some stage of its shape (a
/// slot's Length, then its Width): what a size can be named as for it. None with no drawing tool.
pub fn size_labels(app: &SolveApp) -> Vec<&'static str> {
    let Some(t) = app.tool.as_ref().filter(|t| draws(t.cmd)) else { return Vec::new() };
    (1..=4).flat_map(|points| crate::sketch_dims::boxes_for(t.cmd, points)).map(|b| b.label).collect()
}

/// Whether the tool `cmd` draws a polygon: a shape with a number of sides.
pub fn has_sides(cmd: &str) -> bool {
    matches!(cmd, "sketch.polygon.inscribed" | "sketch.polygon.circumscribed" | "sketch.polygon.edge")
}

/// The number of sides set for the polygon under way (its "Sides" box, as typed into it). None
/// while it has the tool's own six, or with no polygon under way.
pub fn sides(app: &SolveApp) -> Option<u32> {
    let t = app.tool.as_ref().filter(|t| has_sides(t.cmd) && !t.pts.is_empty())?;
    crate::sketch_dims::locked_value(app, t, "Sides").filter(|v| (3.0..=200.0).contains(v) && v.fract() == 0.0).map(|v| v as u32)
}

/// The size box `label` of the shape under way takes `expression` as if typed into it ("33 mm",
/// "20"): the shape keeps that size from then on, and placed, it is one of its dimensions. A
/// value the box refuses (not a number, a size out of range) leaves the box as it was, with why.
pub fn set_size(app: &mut SolveApp, label: &str, expression: &str) -> Result<(), String> {
    let none = || "no shape is under way".to_string();
    let t = app.tool.as_mut().filter(|t| draws(t.cmd) && !t.pts.is_empty()).ok_or_else(none)?;
    crate::sketch_dims::sync(t);
    let at = t.dims.iter().position(|b| b.label == label).ok_or_else(|| format!("the shape has no {label}"))?;
    let before = t.dims.get(at).cloned();
    if let Some(b) = t.dims.get_mut(at) {
        b.value = expression.to_string();
        b.locked = true;
    }
    let checked = app.tool.as_ref().map_or_else(|| Err(none()), |t| crate::sketch_dims::validate(app, t));
    if checked.is_err()
        && let Some((t, before)) = app.tool.as_mut().zip(before)
        && let Some(b) = t.dims.get_mut(at)
    {
        *b = before;
    }
    checked
}

/// A line dragged out is that one line: no chain goes on from its end (as the window's press and
/// drag, #7247).
pub fn single(app: &mut SolveApp) {
    if let Some(t) = app.tool.as_mut().filter(|t| t.cmd == LINE) {
        t.pts.clear();
        crate::sketch_dims::reset(t);
    }
}

/// The running drawing tool changed to `cmd` (started as its button starts it), the shape under
/// way keeping its first point and where the next one is. Whether it changed; refused, the tool
/// that ran goes on as it was.
pub fn switch(app: &mut SolveApp, cmd: &str) -> bool {
    if !draws(cmd) || app.tool.as_ref().is_some_and(|t| t.cmd == cmd) {
        return false;
    }
    let Some(old) = app.tool.take() else { return false };
    let first = old.pts.first().cloned();
    let lined = old.lined.first().cloned();
    let hover = old.hover.clone();
    app.start(cmd);
    match app.tool.as_mut() {
        Some(t) if t.cmd == cmd => {
            t.pts = first.into_iter().collect();
            t.lined = lined.into_iter().collect();
            t.hover = hover;
            true
        }
        _ => {
            if app.tool.is_none() {
                app.tool = Some(old);
            }
            false
        }
    }
}

/// The shape under way ended as Esc ends it (`tools::finish`): a line's chain ends where it is,
/// the points of another shape are dropped; with `close`, the tool stops too.
pub fn end(app: &mut SolveApp, close: bool) {
    if app.tool.as_ref().is_some_and(|t| !t.pts.is_empty()) {
        crate::tools::finish(app);
    }
    if close {
        stop(app);
    }
}

/// The drawing tool, its shape made, stops (`tools::finish` with no points left), the sketch
/// staying open.
pub fn stop(app: &mut SolveApp) {
    if app.tool.as_ref().is_some_and(|t| draws(t.cmd) && t.pts.is_empty()) {
        crate::tools::finish(app);
    }
}

/// How many millimetres the design's length unit is (1 for millimetres, 25.4 for inches).
pub fn unit_mm(app: &SolveApp) -> f64 {
    solidcraft_engine::doc::expr::unit_info(crate::length_input::unit(&app.session.doc)).map_or(1.0, |(_, mm)| mm)
}

/// A snapping step of `step` of the design's length unit, as the number over the stick writes it
/// ("0.01 mm", "10 mm"): as many decimals as the step has, then the unit.
pub fn step_text(app: &SolveApp, step: f64) -> String {
    let decimals = if step.is_finite() && step > 0.0 { (-step.log10()).ceil().clamp(0.0, 9.0) as usize } else { 0 };
    format!("{step:.decimals$} {}", crate::length_input::unit(&app.session.doc))
}

/// The tool `cmd`'s name, as its ribbon button says it (the [`CONSTRUCTION_LINE`]'s, the
/// Construction Line's).
pub fn name(app: &SolveApp, cmd: &str) -> String {
    if cmd == CONSTRUCTION_LINE {
        return solidcraft_ui_text::tr("cmd.sketch.construction_line").to_string();
    }
    if cmd == SELECT {
        return solidcraft_ui_text::tr("ui.select").to_string();
    }
    solidcraft_engine::find_command(cmd).map(|c| app.tr_label(crate::workspace::ribbon_button_label(c)).to_string()).unwrap_or_default()
}

/// Where the running drawing tool's next point goes as the preview shows it
/// (`sketch_dims::shown`: a line's end held horizontal or vertical as a click would put it), for
/// the readout's sizes (the sketch's plane).
pub fn shown(app: &SolveApp) -> Option<[f64; 2]> {
    let tool = app.tool.as_ref().filter(|t| draws(t.cmd))?;
    let at = crate::sketch_dims::shown(app, tool, tool.hover.as_ref()?);
    at.is_finite().then_some([at.x, at.y])
}

/// Where the point `p` of the open sketch's plane (millimetres) is in the design, as the running
/// tool's preview draws it (`vr_point::preview`): for the shape's sizes standing at the shape in
/// the headset (`labels`). `None` with no sketch open, or a point that is not one.
pub fn plane_point(app: &SolveApp, p: [f64; 2]) -> Option<[f64; 3]> {
    let sketch = crate::sketch_view::active_sketch(app)?;
    let state = crate::open_meshing::session_world(&app.session);
    let at = state.sketch(sketch)?.plane.to_world(Vec2::new(p[0], p[1]));
    at.is_finite().then_some([at.x, at.y, at.z])
}

/// The most guides [`guides`] gives.
pub const MAX_GUIDES: usize = 4;

/// What the running drawing tool's next point is held by, as lines to draw (the design's units):
/// from each point it is lined up with, level or plumb, to where it is (`sketch_tools::Lined`,
/// the window's dotted guides), and the guide of each inference that put it there (along a
/// line's extension, parallel or square to a line, tangent to a circle: `inference`). None once
/// the headset moved the point elsewhere ([`set_hover`], [`set_snap`]).
pub fn guides(app: &SolveApp) -> Vec<([f64; 3], [f64; 3])> {
    let Some(tool) = app.tool.as_ref().filter(|t| draws(t.cmd)) else { return Vec::new() };
    let Some((at, _)) = tool.hover.as_ref() else { return Vec::new() };
    let lined = crate::sketch_tools::lined_at(*at);
    let inferred: Vec<(Vec2, Vec2)> = crate::inference::all().into_iter().filter(|i| i.at.dist(*at) < 1e-9).map(|i| i.guide).collect();
    if lined.is_empty() && inferred.is_empty() {
        return Vec::new();
    }
    let Some(sketch) = crate::sketch_view::active_sketch(app) else { return Vec::new() };
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return Vec::new() };
    let world = |p: Vec2| {
        let w = ss.plane.to_world(p);
        [w.x, w.y, w.z]
    };
    lined
        .iter()
        .map(|l| (world(l.at), world(*at)))
        .chain(inferred.into_iter().map(|(a, b)| (world(a), world(b))))
        .filter(|(a, b)| a.iter().chain(b.iter()).all(|v| v.is_finite()))
        .take(MAX_GUIDES)
        .collect()
}

/// The Line tool's line under way, as a click would put it now, lies level (`true`) or plumb
/// (`false`) with its start, so it is made with that relation: and where the relation's glyph
/// would stand, beside the line's middle, for glyphs `side` across (the design's units).
pub fn axis_held(app: &SolveApp, side: f64) -> Option<(bool, [f64; 3])> {
    let tool = app.tool.as_ref().filter(|t| t.cmd == LINE)?;
    let a = tool.pts.last()?.0;
    let b = crate::sketch_dims::shown(app, tool, tool.hover.as_ref()?);
    let v = b - a;
    let length = v.len();
    if !(length.is_finite() && length > 1e-6 && side.is_finite() && side > 0.0) {
        return None;
    }
    let tol = 1e-9 * (1.0 + length);
    let level = if v.y.abs() <= tol {
        true
    } else if v.x.abs() <= tol {
        false
    } else {
        return None;
    };
    let along = v * (1.0 / length);
    let at = a + v * 0.5 + Vec2::new(-along.y, along.x) * (side * 0.9);
    plane_point(app, [at.x, at.y]).map(|at| (level, at))
}

/// A line drawn is pulled horizontal or vertical by nothing while `on` (`sketch_dims`' axis
/// snap): the headset's hand asks for no snapping. Set every frame a sketch is drawn in.
pub fn free_axis(on: bool) {
    crate::sketch_dims::set_axis_free(on);
}

/// The Line tool's line at a set angle ends level or plumb with the point `at` (the sketch's
/// plane) while one is given, its length not set (`sketch_dims::set_angle_align`): the point the
/// headset's pointer is snapped onto. `level`: for a slanted line, which can end either way,
/// level with the point (`true`) or plumb with it; `None`, whichever is nearer the point. Set
/// every frame a shape is drawn; no point ends it.
pub fn align_angle(at: Option<[f64; 2]>, level: Option<bool>) {
    crate::sketch_dims::set_angle_align(at.map(|p| Vec2::new(p[0], p[1])), level);
}

/// The Line tool's line at a set angle runs either way along it while `on`, to the side of its
/// start the pointer is on, ending where the pointer is along it
/// (`sketch_dims::set_angle_both_ways`). Set every frame a sketch is drawn in.
pub fn angle_both_ways(on: bool) {
    crate::sketch_dims::set_angle_both_ways(on);
}

/// Where that puts the end of the line under way now (the sketch's plane), and whether level
/// with the point (`true`) or plumb with it; `None` while it does not (no such point, no set
/// angle, a set length, the point behind the start of a line that runs one way only).
pub fn angle_aligned(app: &SolveApp) -> Option<([f64; 2], bool)> {
    let tool = app.tool.as_ref().filter(|t| t.cmd == LINE)?;
    crate::sketch_dims::angle_aligned(app, tool).map(|(end, level)| ([end.x, end.y], level))
}

/// Whether the Line tool's line under way has its angle set and its length not: a point the
/// pointer snaps onto then says where it ends ([`align_angle`]).
pub fn angle_set(app: &SolveApp) -> bool {
    app.tool.as_ref().is_some_and(|t| {
        t.cmd == LINE
            && !t.pts.is_empty()
            && crate::sketch_dims::locked_value(app, t, "Angle").is_some()
            && crate::sketch_dims::locked_value(app, t, "Length").is_none()
    })
}

/// The point drawn lines up with the sketch's points wherever they are while `on`, not only with
/// those near the ray (`sketch_tools::set_align_anywhere`). Set every frame a sketch is drawn in.
pub fn align_anywhere(on: bool) {
    crate::sketch_tools::set_align_anywhere(on);
}

/// What the drawn point snaps onto with the headset's reach ([`snap`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapKind {
    /// An end of a line or an arc of the sketch (its outline projected from a face too).
    End,
    /// A point of the sketch that is no curve's end or centre.
    Point,
    /// The centre of a circle or an arc of the sketch.
    Centre,
    /// The sketch's origin.
    Origin,
    /// The middle of a line of the sketch.
    Midpoint,
    /// Where two curves of the sketch cross (and it has no point).
    Crossing,
    /// A point on a curve of the sketch.
    Curve,
    /// A corner of a model face lying in the sketch's plane.
    Corner,
    /// The middle of a straight edge of such a face.
    EdgeMiddle,
    /// The centre of a round edge of such a face.
    EdgeCentre,
    /// A point on an edge of such a face.
    Edge,
}

impl SnapKind {
    /// Its name, as `vr.state` reports it.
    pub fn name(self) -> &'static str {
        match self {
            SnapKind::End => "end",
            SnapKind::Point => "point",
            SnapKind::Centre => "centre",
            SnapKind::Origin => "origin",
            SnapKind::Midpoint => "midpoint",
            SnapKind::Crossing => "crossing",
            SnapKind::Curve => "curve",
            SnapKind::Corner => "corner",
            SnapKind::EdgeMiddle => "edge_middle",
            SnapKind::EdgeCentre => "edge_centre",
            SnapKind::Edge => "edge",
        }
    }

    /// What the readout calls it (a catalogue entry).
    pub fn words(self) -> &'static str {
        match self {
            SnapKind::End => "vr.snap_end",
            SnapKind::Point => "vr.snap_point",
            SnapKind::Centre => "vr.snap_centre",
            SnapKind::Origin => "vr.snap_origin",
            SnapKind::Midpoint => "vr.snap_midpoint",
            SnapKind::Crossing => "vr.snap_crossing",
            SnapKind::Curve => "vr.snap_curve",
            SnapKind::Corner => "vr.snap_corner",
            SnapKind::EdgeMiddle => "vr.snap_edge_middle",
            SnapKind::EdgeCentre => "vr.snap_edge_centre",
            SnapKind::Edge => "vr.snap_edge",
        }
    }

    /// Whether it is a point (else a place on a curve or an edge): points come first.
    pub fn is_point(self) -> bool {
        !matches!(self, SnapKind::Curve | SnapKind::Edge)
    }
}

/// Where the drawn point snaps: what onto, where in the sketch's plane and in the design, and
/// the point argument the drawing command takes for it (a sketch point's id, `mid:<line>`,
/// `x:<curve>+<curve>:x,y` for a crossing, `on:<curve>:x,y`, `vertex:x,y,z` for a model corner,
/// which the command projects), or none for
/// a free point there (a model edge's middle, a round edge's centre, a point on a model edge).
#[derive(Clone, Debug, PartialEq)]
pub struct Snap {
    pub kind: SnapKind,
    pub at: [f64; 2],
    pub world: [f64; 3],
    pub id: Option<String>,
}

/// How far off the ray (degrees, seen from where it starts) the drawn point snaps onto a point,
/// and onto a curve or an edge ([`snap`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub points: f64,
    pub curves: f64,
    /// How many times its reach what the point was snapped to holds it.
    pub hold: f64,
}

/// The model's points and edges the drawn point snaps to in the open sketch: of each shown body's
/// flat faces lying in the sketch's plane (by their exact planes, `dialogs::planar_face`), the
/// corners, the middles of straight edges and the centres of round edges, read from the faces'
/// exact records (`snap::snap_points`; not a face's area centre, which comes from its mesh),
/// and those faces' edges, measured on their exact curves when snapped to. Worked out once for a
/// state of the design and the sketch ([`ModelSnaps::refresh`]).
#[derive(Clone, Debug, Default)]
pub struct ModelSnaps {
    key: Option<ModelKey>,
    /// How many times it was worked out: what the snapping kept of its edges
    /// ([`SnapCache::edges_clear`]) holds for one of them.
    made: u64,
    points: Vec<Snap>,
    /// Each body's edges of those faces (by its name).
    edges: Vec<(String, Vec<usize>)>,
    /// The snapping does not measure onto those edges ([`ModelSnaps::measure_edges`]).
    edges_off: bool,
    /// What [`snap_except`] keeps between calls, so a ray that has not moved in a sketch that has
    /// not changed costs nothing ([`SnapCache`]).
    cache: std::cell::RefCell<SnapCache>,
}

/// What a [`ModelSnaps`] was worked out for: the design and the sketch open, that sketch's plane
/// (origin, x and y), and each body shown that is read (which record it is, and its place among
/// the world's bodies). With `revision`, the design's revision too.
///
/// The revision is left out by default: a drag in the open sketch is a new revision every frame
/// and changes no body, so keyed on it the model's faces were read again on every frame of a
/// drag. A body that does change has another record.
#[derive(Clone, Debug, PartialEq)]
struct ModelKey {
    uid: u64,
    sketch: u64,
    plane: [f64; 9],
    bodies: Vec<(usize, usize)>,
    revision: Option<u64>,
}

/// What [`snap_except`] keeps between calls: the open sketch's own snap points (its points, its
/// origin, its lines' middles) for the design and the sketch they were made for; the last
/// question and its answer; and, for the model faces' edges, where the ray last met the plane and
/// how far the nearest of those edges was then, which rules out measuring them again until the ray
/// could have come within reach of one.
#[derive(Clone, Debug, Default)]
struct SnapCache {
    points_for: Option<(u64, u64, u64)>,
    points: Vec<Snap>,
    last: Option<(SnapQuestion, Option<Snap>)>,
    /// For which working out of the model's edges ([`ModelSnaps::made`]), where the ray met the
    /// plane, and how far the nearest edge was.
    edges_clear: Option<(u64, [f64; 3], f64)>,
    /// How many questions were measured, and how many measured the faces' edges.
    measured: usize,
    edges_measured: usize,
}

/// A question [`snap_except`] was asked: in which design (uid and revision) and sketch, from where
/// along which way, with which reach, what was held, and what the caller passes over (named).
#[derive(Clone, Debug, PartialEq)]
struct SnapQuestion {
    design: (u64, u64, u64),
    origin: [f64; 3],
    direction: [f64; 3],
    reach: Reach,
    held: Option<Snap>,
    except: String,
    edges_off: bool,
}

/// The most faces and edges a sketch's model snaps take, and the most points.
const MAX_MODEL_FACES: usize = 512;
const MAX_MODEL_EDGES: usize = 1024;
const MAX_SNAP_POINTS: usize = 20_000;

impl ModelSnaps {
    /// Up to date for the open sketch as the design is now: worked out again only when the
    /// sketch open, its plane or a body shown is another ([`ModelKey`]). `by_bodies` off: also
    /// whenever the design's revision is another (as it was; kept so the two can be compared on
    /// a headset).
    pub fn refresh(&mut self, app: &SolveApp, by_bodies: bool) {
        let Some(sid) = crate::sketch_view::active_sketch(app) else {
            *self = ModelSnaps { made: self.made, ..ModelSnaps::default() };
            return;
        };
        let state = crate::open_meshing::session_world(&app.session);
        let Some(plane) = state.sketch(sid).map(|ss| ss.plane) else {
            *self = ModelSnaps { made: self.made, edges_off: self.edges_off, ..ModelSnaps::default() };
            return;
        };
        let (world, shown) = crate::vr_grab::touchable(app);
        let bodies = shown
            .iter()
            .filter_map(|i| {
                let record = world.bodies.get(*i).filter(|b| !b.body.is_mesh())?.body.try_record().ok()?;
                Some((std::ptr::from_ref(record).addr(), *i))
            })
            .collect();
        let (o, x, y) = (plane.origin, plane.x, plane.y);
        let key = ModelKey {
            uid: app.session.uid,
            sketch: sid,
            plane: [o.x, o.y, o.z, x.x, x.y, x.z, y.x, y.y, y.z],
            bodies,
            revision: (!by_bodies).then_some(app.session.revision),
        };
        if self.key.as_ref() == Some(&key) {
            return;
        }
        *self = ModelSnaps { key: Some(key), made: self.made.wrapping_add(1), edges_off: self.edges_off, ..ModelSnaps::default() };
        // The model points and edges may be others now: what the snapping kept goes.
        self.cache.get_mut().last = None;
        self.cache.get_mut().edges_clear = None;
        let normal = plane.normal();
        let mut faces = 0;
        for body in shown.iter().filter_map(|i| world.bodies.get(*i)) {
            if body.body.is_mesh() {
                continue;
            }
            let Ok(record) = body.body.try_record() else { continue };
            let tol = (body.body.size() * 1e-7).max(1e-9) * 100.0;
            let mut edges = Vec::new();
            for (index, face) in record.faces.iter().enumerate() {
                if faces >= MAX_MODEL_FACES {
                    break;
                }
                let Some((origin, n)) = crate::dialogs::planar_face(&app.session, &body.name, index) else { continue };
                let Some(n) = n.normalized() else { continue };
                let coplanar = n.dot(normal).abs() >= 1.0 - 1e-9 && (origin - plane.origin).dot(normal).abs() <= tol;
                if !coplanar {
                    continue;
                }
                faces += 1;
                let sel = Sel::Face { body: body.name.clone(), index, point: origin };
                for (p, _) in solidcraft_engine::snap::snap_points_from(&app.session, &sel) {
                    use solidcraft_engine::snap::SnapKind as Model;
                    let (kind, id) = match p.kind {
                        Model::End | Model::Vertex => (SnapKind::Corner, Some(format!("vertex:{},{},{}", p.at.x, p.at.y, p.at.z))),
                        Model::Middle => (SnapKind::EdgeMiddle, None),
                        Model::Centre => (SnapKind::EdgeCentre, None),
                        // A face's area centre is worked out on its mesh: no snap. An axis's middle is a
                        // round face's, never a flat one's.
                        Model::FaceCentre | Model::AxisMiddle => continue,
                    };
                    let local = plane.to_local(p.at);
                    if self.points.len() < MAX_SNAP_POINTS && local.is_finite() {
                        self.points.push(Snap { kind, at: [local.x, local.y], world: [p.at.x, p.at.y, p.at.z], id });
                    }
                }
                for l in &face.loops {
                    if let cad_values::brep::Loop::Edges { edges: loop_edges } = l {
                        edges.extend(loop_edges.iter().map(|oe| oe.edge as usize).take(MAX_MODEL_EDGES.saturating_sub(edges.len())));
                    }
                }
            }
            edges.sort_unstable();
            edges.dedup();
            if !edges.is_empty() {
                self.edges.push((body.name.clone(), edges));
            }
        }
    }

    /// Whether the snapping measures onto the faces' edges, its last and exact stage ([`snap`]):
    /// on by default; off, only the points worked out with [`ModelSnaps::refresh`] are offered (a
    /// switch for measuring what that stage costs).
    pub fn measure_edges(&mut self, on: bool) {
        self.edges_off = !on;
    }

    /// How many questions the snapping measured with it, and how many of those measured the
    /// faces' edges (the rest were answered from what it kept).
    pub fn measured(&self) -> (usize, usize) {
        self.cache.try_borrow().map_or((0, 0), |c| (c.measured, c.edges_measured))
    }

    /// How many points and edges it offers, for `vr.state`.
    pub fn counts(&self) -> (usize, usize) {
        (self.points.len(), self.edges.iter().map(|(_, e)| e.len()).sum())
    }
}

/// How far off the ray from `o` along the unit `d` the design point `p` is (degrees); `None`
/// behind its start.
fn off_ray(o: cad_values::Vec3, d: cad_values::Vec3, p: cad_values::Vec3) -> Option<f64> {
    let v = p - o;
    let along = v.dot(d);
    let across = (v - d * along).len();
    let angle = across.atan2(along).to_degrees();
    (along > 0.0 && angle.is_finite()).then_some(angle)
}

/// What the drawn point snaps onto with the ray from `origin` along `direction` (the design's
/// units) in the open sketch: the nearest point by its angle off the ray within `reach.points`
/// (the sketch's points, its curves' ends and its circles' and arcs' centres, its origin, its
/// lines' middles, then `model`'s points), else where two of its curves cross within that reach
/// of where the ray meets the plane, else the nearest place on a curve within
/// `reach.curves` (the sketch's curves, then `model`'s edges, on their exact curves); what it was
/// on (`held`) holds it to `reach.hold` times its reach, unless something else is within plain
/// reach. All on the exact sketch and model, never a mesh. `None`: nothing near, the tool's own
/// point (its inference) stands.
pub fn snap(app: &SolveApp, model: &ModelSnaps, origin: [f64; 3], direction: [f64; 3], reach: Reach, held: Option<&Snap>) -> Option<Snap> {
    snap_except(app, model, origin, direction, reach, held, &|_| false, "")
}

/// [`snap`], passing over every target `except` says (a dragged sketch point's own geometry and
/// what moves with it, `vr_sketch_edit`'s drag snapping), which `except_key` names: asked again
/// with the same ray, reach, hold and `except_key` in the same design and sketch, the last answer
/// is given without measuring anything ([`ModelSnaps`] keeps it). The sketch's own snap points are
/// made once for each state of the design, the model's taken where they are; the model faces'
/// edges are measured only once the ray could have come within reach of one since they were last
/// measured (how far the nearest was then rules them out until it moves that far).
#[allow(clippy::too_many_arguments)]
pub fn snap_except(
    app: &SolveApp,
    model: &ModelSnaps,
    origin: [f64; 3],
    direction: [f64; 3],
    reach: Reach,
    held: Option<&Snap>,
    except: &dyn Fn(&Snap) -> bool,
    except_key: &str,
) -> Option<Snap> {
    let o = cad_values::Vec3::new(origin[0], origin[1], origin[2]);
    let d = cad_values::Vec3::new(direction[0], direction[1], direction[2]).normalized()?;
    if !o.is_finite() {
        return None;
    }
    let state = crate::open_meshing::session_world(&app.session);
    let sid = crate::sketch_view::active_sketch(app)?;
    let ss = state.sketch(sid)?;
    let (sk, plane) = (&ss.sketch, ss.plane);
    let design = (app.session.uid, app.session.revision, sid);
    let Ok(mut cache) = model.cache.try_borrow_mut() else { return None };
    let question = SnapQuestion { design, origin, direction, reach, held: held.cloned(), except: except_key.to_string(), edges_off: model.edges_off };
    if let Some((asked, found)) = &cache.last
        && *asked == question
    {
        return found.clone();
    }
    if cache.points_for != Some(design) {
        cache.points = sketch_snap_points(sk, &plane);
        cache.points_for = Some(design);
    }
    cache.measured += 1;
    let found = snap_measured(&state, sk, &plane, model, &mut cache, (o, d), reach, held, except);
    cache.last = Some((question, found.clone()));
    found
}

/// The open sketch's own snap points: its points by what they are (a curve's end, a circle's or an
/// arc's centre, its origin, any other point), its origin where it has no point there, and its
/// lines' middles, in that order.
fn sketch_snap_points(sk: &solidcraft_engine::sketch::Sketch, plane: &cad_values::Plane) -> Vec<Snap> {
    use solidcraft_engine::sketch::CurveKind;
    let make = |kind: SnapKind, p: Vec2, id: Option<String>| {
        let w = plane.to_world(p);
        Snap { kind, at: [p.x, p.y], world: [w.x, w.y, w.z], id }
    };
    let mut kinds: Vec<Option<SnapKind>> = vec![None; sk.points.len()];
    for curve in &sk.curves {
        if let Some((a, b)) = curve.kind.ends() {
            for i in [a, b] {
                if let Some(k) = kinds.get_mut(i) {
                    k.get_or_insert(SnapKind::End);
                }
            }
        }
        if let CurveKind::Circle { c, .. } | CurveKind::Arc { c, .. } = curve.kind
            && let Some(k) = kinds.get_mut(c)
        {
            *k = Some(SnapKind::Centre);
        }
    }
    let visible = solidcraft_engine::view::SketchPointVisibility::new(sk);
    let mut points: Vec<Snap> = Vec::new();
    let mut origin_point = false;
    for (i, p) in sk.points.iter().enumerate().take(MAX_SNAP_POINTS) {
        if !visible.takes(p) || !p.pos.is_finite() {
            continue;
        }
        let kind = if p.id == "origin" { SnapKind::Origin } else { kinds.get(i).copied().flatten().unwrap_or(SnapKind::Point) };
        origin_point |= kind == SnapKind::Origin || p.pos.len() <= 1e-12;
        points.push(make(kind, p.pos, Some(p.id.clone())));
    }
    if !origin_point {
        points.push(make(SnapKind::Origin, Vec2::ZERO, None));
    }
    for i in 0..sk.curves.len().min(MAX_SNAP_POINTS) {
        if solidcraft_engine::view::sketch_curve_visible(sk, i)
            && let (Some(curve), Some(mid)) = (sk.curves.get(i), crate::selection::line_midpoint(sk, i))
        {
            points.push(make(SnapKind::Midpoint, mid, Some(format!("mid:{}", curve.id))));
        }
    }
    points
}

/// The same target: a point where it was; a place on the same curve (it slides along it), or on a
/// model edge.
fn same_target(a: &Snap, b: &Snap) -> bool {
    fn curve_of(s: &Snap) -> Option<&str> {
        s.id.as_deref().and_then(|id| id.rsplit_once(':')).map(|(curve, _)| curve)
    }
    a.kind == b.kind
        && match a.kind {
            SnapKind::Curve => curve_of(a) == curve_of(b),
            SnapKind::Edge => true,
            _ => (0..3).all(|k| (a.world[k] - b.world[k]).abs() <= 1e-9 * (1.0 + a.world[k].abs())),
        }
}

/// Of `candidates` (less those `except` passes over), the nearest by its `angle` off the ray
/// within `limit`, or else the one `held` is, kept to `hold` times `limit`.
fn nearest_snap<'a>(
    candidates: impl Iterator<Item = &'a Snap>,
    limit: f64,
    hold: f64,
    held: Option<&Snap>,
    except: &dyn Fn(&Snap) -> bool,
    angle: &dyn Fn(&Snap) -> Option<f64>,
) -> Option<&'a Snap> {
    let mut best: Option<(f64, &Snap)> = None;
    let mut kept: Option<&Snap> = None;
    for c in candidates.filter(|c| !except(c)) {
        let Some(a) = angle(c) else { continue };
        if held.is_some_and(|h| same_target(h, c)) && a <= limit * hold {
            kept = Some(c);
        }
        if a <= limit && best.is_none_or(|(b, _)| a < b) {
            best = Some((a, c));
        }
    }
    best.map(|(_, c)| c).or(kept)
}

/// [`snap_except`]'s measuring, for the ray from `o` along the unit `d`, with the sketch's own
/// snap points in `cache`, and where the faces' edges were last measured.
#[allow(clippy::too_many_arguments)]
fn snap_measured(
    state: &solidcraft_engine::doc::ModelState,
    sk: &solidcraft_engine::sketch::Sketch,
    plane: &cad_values::Plane,
    model: &ModelSnaps,
    cache: &mut SnapCache,
    (o, d): (cad_values::Vec3, cad_values::Vec3),
    reach: Reach,
    held: Option<&Snap>,
    except: &dyn Fn(&Snap) -> bool,
) -> Option<Snap> {
    let angle = |s: &Snap| off_ray(o, d, cad_values::Vec3::new(s.world[0], s.world[1], s.world[2]));
    // The sketch's points, its origin and its lines' middles, then the model's points.
    if let Some(found) = nearest_snap(cache.points.iter().chain(model.points.iter()), reach.points, reach.hold, held, except, &angle) {
        return Some(found.clone());
    }
    // On a curve: where the ray meets the plane, onto the nearest place of each curve there; only
    // the one taken is named with where it is on its curve.
    let at = plane.intersect_ray(o, d).filter(|p| p.is_finite() && (*p - o).dot(d) > 0.0)?;
    let lp = plane.to_local(at);
    // Where two curves cross, before a place on either of them: within the points' reach of
    // where the ray meets the plane (held, as a point is, to `reach.hold` times that).
    let held_here = held.is_some_and(|h| h.kind == SnapKind::Crossing);
    let within = (at - o).len() * (reach.points * if held_here { reach.hold.max(1.0) } else { 1.0 }).to_radians().tan();
    if let Some((q, i, j)) = solidcraft_engine::sketch::nearest_curve_intersection(sk, lp, within)
        && solidcraft_engine::view::sketch_curve_visible(sk, i)
        && solidcraft_engine::view::sketch_curve_visible(sk, j)
        && let (Some(a), Some(b)) = (sk.curves.get(i), sk.curves.get(j))
        && q.is_finite()
    {
        let w = plane.to_world(q);
        let found = Snap { kind: SnapKind::Crossing, at: [q.x, q.y], world: [w.x, w.y, w.z], id: Some(format!("x:{}+{}:{},{}", a.id, b.id, q.x, q.y)) };
        if !except(&found) {
            return Some(found);
        }
    }
    let mut curves: Vec<(usize, Snap)> = Vec::new();
    for (i, curve) in sk.curves.iter().enumerate().take(MAX_SNAP_POINTS) {
        if !solidcraft_engine::view::sketch_curve_visible(sk, i) {
            continue;
        }
        let Some(shape) = sk.shape(i) else { continue };
        let q = shape.project(lp);
        if q.is_finite() {
            let w = plane.to_world(q);
            // Named by its curve alone while it is weighed (`on:<curve>:`): what `except` and
            // the hold read of it.
            curves.push((i, Snap { kind: SnapKind::Curve, at: [q.x, q.y], world: [w.x, w.y, w.z], id: Some(format!("on:{}:", curve.id)) }));
        }
    }
    let on_curve = nearest_snap(curves.iter().map(|(_, s)| s), reach.curves, reach.hold, held, except, &angle);
    if let Some(found) = on_curve {
        let mut found = found.clone();
        if let Some(id) = found.id.as_mut() {
            id.push_str(&format!("{},{}", found.at[0], found.at[1]));
        }
        return Some(found);
    }
    if model.edges_off {
        return None;
    }
    // The faces' edges: not measured while the nearest was, when last measured, farther from
    // where the ray meets the plane than the ray has moved since by more than any edge point at
    // that distance can be off the ray within the reach (on the exact edges, a bound only).
    let at = plane.to_world(lp);
    let p = [at.x, at.y, at.z];
    let widest = reach.curves * reach.hold.max(1.0);
    if let Some((made, then, nearest)) = cache.edges_clear
        && made == model.made
    {
        let moved = (0..3).map(|k| (p[k] - then[k]).powi(2)).sum::<f64>().sqrt();
        if least_off_ray(o, d, at, plane.normal(), nearest - moved).is_some_and(|least| least > widest) {
            return None;
        }
    }
    cache.edges_measured += 1;
    let mut edges = Vec::new();
    let mut nearest: Option<f64> = None;
    for (name, list) in &model.edges {
        let Some(body) = state.body(name) else { continue };
        let Ok(Some(c)) = solidcraft_engine::kernel::point_closest(at, &body.body, solidcraft_engine::kernel::Members::Edges(list)) else { continue };
        let local = plane.to_local(c.to);
        if c.exact && local.is_finite() && c.distance.is_finite() {
            nearest = Some(nearest.map_or(c.distance, |n: f64| n.min(c.distance)));
            let w = plane.to_world(local);
            edges.push(Snap { kind: SnapKind::Edge, at: [local.x, local.y], world: [w.x, w.y, w.z], id: None });
        }
    }
    cache.edges_clear = nearest.map(|n| (model.made, p, n));
    nearest_snap(edges.iter(), reach.curves, reach.hold, held, except, &angle).cloned()
}

/// The least angle (degrees) off the ray from `o` along the unit `d`, which meets a plane with the
/// unit normal `n` at `at`, of any point of that plane `s` or more from `at`: none of them is
/// nearer the ray than `s` times the sine of the ray's slope to the plane, nor farther along it
/// than `s` times its cosine past `at`. `None` for an `s` that rules nothing out.
fn least_off_ray(o: cad_values::Vec3, d: cad_values::Vec3, at: cad_values::Vec3, n: cad_values::Vec3, s: f64) -> Option<f64> {
    let length = (at - o).len();
    let sine = d.dot(n).abs().min(1.0);
    let cosine = (1.0 - sine * sine).max(0.0).sqrt();
    let angle = (s * sine).atan2(length + s * cosine).to_degrees();
    (s > 0.0 && length.is_finite() && angle.is_finite()).then_some(angle)
}

/// The closed regions of the open sketch a press of the ray from `origin` along `direction`
/// (the design's units) would pull out into an Extrude: the one the ray is in (the innermost, by
/// the solved profile's own region, as a pick takes it), and with it every other profile of the
/// sketch selected when it is selected itself; and where the ray meets the plane there. `None`
/// outside every closed region.
pub fn profiles_at(app: &SolveApp, origin: [f64; 3], direction: [f64; 3]) -> Option<(Vec<Sel>, [f64; 3])> {
    let sid = crate::sketch_view::active_sketch(app)?;
    let at = on_plane(app, origin, direction)?;
    let state = crate::open_meshing::session_world(&app.session);
    let ss = state.sketch(sid)?;
    let local = ss.plane.to_local(cad_values::Vec3::new(at[0], at[1], at[2]));
    let (index, _) = ss.profiles.iter().enumerate().filter(|(_, p)| p.contains(local)).min_by(|a, b| a.1.area.total_cmp(&b.1.area))?;
    Some((with_selected(app, &Sel::Profile { sketch: sid, index }), at))
}

/// Extrude started on `profiles` of the open sketch, as its button starts it on what is selected
/// (`SolveApp::start`): the sketch is finished first, as Extrude finishes it on the desktop (its
/// drawing kept, not cancelled), and the dialog takes the profiles. Whether Extrude's dialog is
/// open now, or opens once the history the sketch was edited in is back (`start_after_roll`);
/// refused, its reason is on the status line.
pub fn extrude(app: &mut SolveApp, profiles: &[Sel]) -> bool {
    if profiles.is_empty() || app.run("select.set", serde_json::json!({ "items": profiles })).is_err() {
        return false;
    }
    app.start("solid.extrude");
    let open = matches!(app.dialog.as_ref().map(|d| &d.kind), Some(crate::dialogs::Kind::Extrude { .. }));
    open || app.start_after_roll.as_ref().is_some_and(|(id, _)| id == "solid.extrude")
}

/// The running drawing tool's next point onto `snap`, with its point argument, as the tool's own
/// snap would put it.
pub fn set_snap(app: &mut SolveApp, snap: &Snap) {
    if let Some(t) = app.tool.as_mut().filter(|t| draws(t.cmd) && snap.at.iter().all(|v| v.is_finite())) {
        t.hover = Some((Vec2::new(snap.at[0], snap.at[1]), snap.id.clone()));
    }
}
