//! Editing and dimensioning the open sketch with the headset's grab sphere (docs/vr.md, "Editing
//! and dimensioning a sketch by hand"). Nothing here knows about a headset: the frame (`vr-ui`'s
//! `sketch_edit`) says where the sphere is and what the hand does, in the design's own units.
//!
//! - [`touched`]: which point, curve or dimension value of the open sketch the sphere is on,
//!   decided on the sketch's exact geometry (its solved points, its curves' exact pieces), never
//!   on what is drawn: a point anywhere in the sphere first, then a curve the sphere reaches, then a
//!   dimension's value, a relation's glyph, a closed shape. [`within`]: what a press takes with
//!   it at the sphere's larger sizes ([`Choice`]): every point and curve in it, then its closed
//!   shapes too.
//! - [`Drag`]: a point or a curve dragged as the mouse drags it in the window (`viewport`'s sketch
//!   drag): `sketch.drag` frames with `live`, the solver keeping the constraints, one undo step,
//!   then `sketch.drag_end`.
//! - [`Number`] and [`write`]: an existing dimension's value changed by the hand, as typing it
//!   into its value would (`parameters.change`, as `dim_view` does), one undo step for the change.
//! - [`Draft`]: a new dimension, as the Dimension tool makes one (`sketch.dimension` with the
//!   picks, the same parameters as `dim_view`'s), in the design while it is shown so the sketch
//!   solves at its value; going back to before it ([`cancel_draft`]) or keeping it
//!   ([`accept_draft`]) is a checkpoint's (`edit.checkpoint`).
//! - [`dimensions`]: the open sketch's dimensions as the headset draws them: their lines and their
//!   value's text where `dim_view` lays them out, for a picture of the size the headset gives.
//! - [`glyphs`] and [`paint_glyph`]: the open sketch's relations (its constraints' glyphs) where
//!   and as the window lays them out and paints them (`sketch_tools`), and what each ties
//!   ([`glyph_ties`]).
//! - [`delete`]: what the right grip holds deleted as the window deletes it (`sketch.delete`);
//!   [`delete_selection`]: what is selected of the sketch, the same way (the right B held).

use std::sync::Arc;

use serde_json::json;
use solidcore_record::{Plane, Seg2, Vec2, Vec3};
use solidcraft_engine::Sel;
use solidcraft_engine::doc::Document;
use solidcraft_engine::doc::expr::{Kind as ValueKind, unit_info};
use solidcraft_engine::geom::prelude::*;
use solidcraft_engine::sketch::{ConstraintKind, CurveKind, DimFrame, Shape, Sketch};

use crate::SolveApp;
use crate::ui_kit::Literal;
use crate::viewport::Hit;
use crate::vr_handles::Unit;

/// The sketch the headset edits by hand: the open sketch, while no dialog is open (a dialog takes
/// the design's picks itself) and it is not a 3D sketch (its points are not on one plane).
pub fn open(app: &SolveApp) -> Option<u64> {
    if app.dialog.is_some() || crate::sketch3d::active(app) {
        return None;
    }
    crate::sketch_view::active_sketch(app)
}

/// Whether a sketch on a plane is open in the view (not a 3D one), a dialog open in it or not:
/// the headset's right A accepts there and opens no tool arc.
pub fn in_sketch(app: &SolveApp) -> bool {
    !crate::sketch3d::active(app) && crate::sketch_view::active_sketch(app).is_some()
}

/// The open sketch's plane (the design's units), as solved now.
fn plane_of(app: &SolveApp, sketch: u64) -> Option<Plane> {
    crate::open_meshing::session_world(&app.session).sketch(sketch).map(|ss| ss.plane)
}

fn vec3(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

fn point(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// The squared distance between two sketch points.
fn apart2(a: Vec2, b: Vec2) -> f64 {
    (a - b).len2()
}

/// What of the open sketch the grab sphere is on.
#[derive(Clone, Debug, PartialEq)]
pub enum On {
    /// A point, by its id: where it is (the design's units).
    Point { id: String, at: [f64; 3] },
    /// A line, an arc, a circle or another curve, by its id: its point nearest the sphere's
    /// middle. `straight` for a line.
    Curve { id: String, straight: bool, at: [f64; 3] },
    /// A dimension's value, by its constraint's id: where its text stands.
    Dimension { id: String, at: [f64; 3] },
    /// A dimension's lines (its dimension line, its arrows, its extension lines), not its value,
    /// by its constraint's id: their point nearest the sphere's middle. Grabbed, the dimension is
    /// moved where it is drawn ([`place_dimension`]); its value stays.
    DimensionLine { id: String, at: [f64; 3] },
    /// A relation's glyph (a constraint's, as the window draws it), by its constraint's id: where
    /// the glyph the sphere is on stands.
    Glyph { id: String, at: [f64; 3] },
    /// A closed shape of the sketch (a solved profile, the innermost the sphere's middle is over),
    /// by its place among the sketch's profiles (`id`: that number as text): the sphere's foot on
    /// the plane.
    Profile { id: String, index: usize, at: [f64; 3] },
    /// A body's edge or corner (the workpiece's), for a relation or a dimension to tie the sketch
    /// to: the body's name (`id`), the edge's index in its record (a corner's: an edge it ends),
    /// and whether it is the `corner`; `at` the corner, or the edge's point nearest the sphere's
    /// middle. Never dragged.
    Model { id: String, edge: usize, corner: bool, at: [f64; 3] },
}

/// What a press of the sphere takes of the open sketch, by the sphere's size. What the sphere is
/// on ([`touched`]) is the same at every size; the size says what is taken with it ([`within`]).
/// Whatever is alone in the sphere is taken at every size: a point, a curve, a dimension's value,
/// a relation's glyph, a closed shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The smallest sphere: the one thing it is on, alone.
    One,
    /// The next size: every point and every curve in it, together.
    PointsAndCurves,
    /// The largest size and past it: every point and every curve in it, and every closed shape it
    /// is over, together.
    Everything,
}

impl Choice {
    /// Its name, as `vr.state` reports it.
    pub fn name(self) -> &'static str {
        match self {
            Choice::One => "one",
            Choice::PointsAndCurves => "points_and_curves",
            Choice::Everything => "everything",
        }
    }

    /// Whether a press takes several things together: everything [`within`] the sphere at this
    /// size.
    pub fn together(self) -> bool {
        self != Choice::One
    }

    /// Whether a press at this size takes the closed shapes the sphere is over with the rest.
    pub fn shapes(self) -> bool {
        self == Choice::Everything
    }
}

/// The most things a press takes together ([`within`]).
pub const MAX_TOGETHER: usize = 256;

impl On {
    /// Its point's, curve's, dimension's or relation's id; a body's edge's or corner's body.
    pub fn id(&self) -> &str {
        match self {
            On::Point { id, .. }
            | On::Curve { id, .. }
            | On::Dimension { id, .. }
            | On::DimensionLine { id, .. }
            | On::Glyph { id, .. }
            | On::Profile { id, .. }
            | On::Model { id, .. } => id,
        }
    }

    /// Where it is touched (the design's units).
    pub fn at(&self) -> [f64; 3] {
        match self {
            On::Point { at, .. }
            | On::Curve { at, .. }
            | On::Dimension { at, .. }
            | On::DimensionLine { at, .. }
            | On::Glyph { at, .. }
            | On::Profile { at, .. }
            | On::Model { at, .. } => *at,
        }
    }

    /// Its kind's name, as `vr.state` reports it.
    pub fn kind(&self) -> &'static str {
        match self {
            On::Point { .. } => "point",
            On::Curve { .. } => "curve",
            On::Dimension { .. } => "dimension",
            On::DimensionLine { .. } => "dimension_line",
            On::Glyph { .. } => "glyph",
            On::Profile { .. } => "profile",
            On::Model { corner: true, .. } => "model_corner",
            On::Model { .. } => "model_edge",
        }
    }

    /// Whether it is the same thing as `other` (wherever each is touched; a body's corner where it
    /// is).
    pub fn same(&self, other: &On) -> bool {
        match (self, other) {
            (On::Model { id, edge, corner, at }, On::Model { id: id2, edge: edge2, corner: corner2, at: at2 }) => {
                id == id2 && corner == corner2 && if *corner { at == at2 } else { edge == edge2 }
            }
            _ => std::mem::discriminant(self) == std::mem::discriminant(other) && self.id() == other.id(),
        }
    }

    /// A body's edge or corner as the grab sphere's pick has it (`vr_grab::Touched`).
    pub fn touched_model(&self) -> Option<crate::vr_grab::Touched> {
        use crate::vr_grab::Touched;
        match self {
            On::Model { id, edge, corner: true, at } => Some(Touched::Corner { body: id.clone(), edge: *edge, at: *at }),
            On::Model { id, edge, corner: false, at } => Some(Touched::Edge { body: id.clone(), index: *edge, at: *at }),
            _ => None,
        }
    }
}

/// How a dimension's value is laid out for the headset's picture: its line (the text's height,
/// margins included) is this many pixels tall ...
pub const LINE_PX: f64 = 18.0;

/// ... a character of the value about this many pixels wide ...
const CHAR_PX: f64 = 8.0;

/// ... and an arrowhead this long (pixels), its sides this far off its line (radians).
const ARROW_PX: f64 = 9.0;
const ARROW_SPREAD: f64 = 0.4;

/// A dimension of the open sketch as the headset draws it ([`dimensions`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// Its constraint's id.
    pub id: String,
    /// Its parameter; `None` for a driven one, which only measures.
    pub param: Option<String>,
    pub driven: bool,
    /// The solve cannot meet it.
    pub failing: bool,
    /// Its value as the window writes it ("25 mm", "Ø20 mm", "(45°)").
    pub text: String,
    /// Where its value stands (the design's units).
    pub at: [f64; 3],
    /// Its value's box on the sketch's plane: its middle and its half sizes (sketch coordinates),
    /// which a relation's glyph steps clear of as the window's do.
    pub box2: [f64; 4],
    /// Its extension and dimension lines, and its arrowheads' sides, as runs of points (the
    /// design's units).
    pub lines: Vec<Vec<[f64; 3]>>,
    /// The window's colour for it.
    pub colour: egui::Color32,
}

/// A point a dimension measures, for the shape its text is kept outside of (as `dim_view` places
/// an unplaced text).
fn first_point(sk: &Sketch, k: &ConstraintKind) -> Option<usize> {
    use ConstraintKind::*;
    match *k {
        Length { l, .. } => sk.curves.get(l).and_then(|c| c.kind.point_ids().first().copied()),
        Distance { p, .. }
        | DistanceX { p, .. }
        | DistanceY { p, .. }
        | PointLineDistance { p, .. }
        | PointCircleDistance { p, .. }
        | LinearDiameter { p, .. } => Some(p),
        _ => None,
    }
}

/// The open sketch's dimensions, laid out as the window lays them out (`dim_view::show`: its
/// frames, its labels, `dim_layout_reaching`) for a picture where a pixel is `px` of the design's
/// units: a value's text stands where the window would put it at that size. A sketch that hides
/// its dimensions shows none but `keep` (a dimension being placed). None without an open sketch.
pub fn dimensions(app: &SolveApp, px: f64, keep: Option<&str>) -> Vec<Shown> {
    use solidcraft_engine::sketch::{chain_centres, default_text, dim_layout_reaching, dim_reach};
    let mut out = Vec::new();
    let Some(sketch) = open(app) else { return out };
    if !(px.is_finite() && px > 0.0) {
        return out;
    }
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return out };
    let (sk, plane) = (&ss.sketch, ss.plane);
    let centres = chain_centres(sk);
    let prefs = &app.preferences;
    let to = |p: Vec2| point(plane.to_world(p));
    let failing_colour = solidcraft_theme::Tokens::get().error;
    for c in &sk.constraints {
        if sk.view.hide_dimensions && keep != Some(c.id.as_str()) {
            continue;
        }
        let Some(frame) = crate::dim_view::shown_frame(prefs.ellipse_axes, sk, &c.kind, c.text) else { continue };
        let anchor = match frame {
            DimFrame::Linear { p0, p1, .. } => (p0 + p1) * 0.5,
            DimFrame::Radial { center, .. } | DimFrame::ArcLength { center, .. } | DimFrame::HalfAxis { center, .. } => center,
            DimFrame::Angular { vertex, .. } => vertex,
        };
        let expr = c.param.as_ref().and_then(|p| app.session.doc.param(p)).map(|p| p.expr.as_str());
        let text = crate::dim_view::frame_label(&frame, &c.kind, expr, c.driven, &app.session.doc.units, prefs.length_decimals, prefs.angle_decimals);
        let half = Vec2::new((text.chars().count() as f64 * CHAR_PX + 6.0) * 0.5 * px, LINE_PX * 0.5 * px);
        let away = first_point(sk, &c.kind).and_then(|p| centres.get(p).copied()).unwrap_or(anchor);
        let place = c.text.or_else(|| default_text(&frame, away, px, half));
        let lay = dim_layout_reaching(&frame, place, px, half, dim_reach(sk, &c.kind));
        let mut lines: Vec<Vec<[f64; 3]>> = lay.lines.iter().map(|line| line.iter().map(|p| to(*p)).collect()).collect();
        for (tip, dir) in &lay.arrows {
            let back = *dir * -(ARROW_PX * px);
            for turn in [ARROW_SPREAD, -ARROW_SPREAD] {
                let (s, co) = turn.sin_cos();
                let side = Vec2::new(back.x * co - back.y * s, back.x * s + back.y * co);
                lines.push(vec![to(*tip), to(*tip + side)]);
            }
        }
        let at = to(lay.text);
        if !at.iter().all(|v| v.is_finite()) {
            continue;
        }
        let failing = ss.report.failing.contains(&c.id);
        let colour = if failing { failing_colour } else { crate::prefs::dimension_colour(prefs, c.driven) };
        let box2 = [lay.text.x, lay.text.y, half.x, half.y];
        out.push(Shown { id: c.id.clone(), param: c.param.clone(), driven: c.driven, failing, text, at, box2, lines, colour });
    }
    out
}

/// What the ball at `centre` of `radius` (the design's units) is on in the open sketch: decided on
/// the sketch as solved, by kind before nearness, as the sphere decides on a body
/// (`vr_grab::touched`):
///
/// - the nearest point the window shows (`SketchPointVisibility`) anywhere in the ball, so a point
///   wins over the curves that meet there;
/// - else the nearest curve the window shows (`sketch_curve_visible`) the ball reaches, measured
///   on its exact shape (a line, an arc or a circle as it is; an ellipse, a conic or a spline on
///   its exact Bézier pieces, `Sketch::exact_pieces`), off the plane too;
/// - else the nearest of the dimensions' values whose text the ball reaches within the signs'
///   `text_reach` past its radius;
/// - else the nearest of the relations' glyphs it reaches within their `glyph_reach`;
/// - else a body's corner in the ball, or else its edge the ball reaches (the workpiece's, as the
///   sphere is on them with no sketch open: `vr_grab::touched` on the exact B-rep), for a relation
///   or a dimension to tie the sketch to ([`model_under`]);
/// - else the closed shape its middle is over (the innermost, by the solved profiles), the plane
///   within its radius.
///
/// The same at every size of the sphere: what a press takes with it, at the larger sizes, is
/// [`within`]'s (a body's edge or corner is taken alone).
///
/// What it was on (`held`) is kept a little longer, to `vr_point::HOLD` times the reach (or to
/// the pointer's own, `Signs::hold`), unless something comes within plain reach first. `None` without an open sketch, or for a ball that is
/// not one.
pub fn touched(app: &SolveApp, centre: [f64; 3], radius: f64, signs: &Signs<'_>, held: Option<&On>) -> Option<On> {
    let sketch = open(app)?;
    if !(centre.iter().all(|v| v.is_finite()) && radius.is_finite() && radius > 0.0) {
        return None;
    }
    let reach_of = |r: f64| if r.is_finite() { r.max(0.0) } else { 0.0 };
    let (dims, text_reach, glyphs, glyph_reach) = (signs.dims, reach_of(signs.text_reach), signs.glyphs, reach_of(signs.glyph_reach));
    let state = crate::open_meshing::session_world(&app.session);
    let ss = state.sketch(sketch)?;
    let (sk, plane) = (&ss.sketch, ss.plane);
    let c = vec3(centre);
    let hold = signs.hold.filter(|h| h.is_finite()).map_or(crate::vr_point::HOLD, |h| h.max(1.0));
    let (held_point, held_id, held_dim, held_glyph) = match held {
        Some(On::Point { id, .. }) => (Some(id.as_str()), None, None, None),
        Some(On::Curve { id, .. }) => (None, Some(id.as_str()), None, None),
        Some(On::Dimension { id, .. }) => (None, None, Some(id.as_str()), None),
        Some(On::Glyph { id, .. }) => (None, None, None, Some(id.as_str())),
        Some(On::Profile { .. } | On::Model { .. } | On::DimensionLine { .. }) | None => (None, None, None, None),
    };
    // The points.
    let visible = solidcraft_engine::view::SketchPointVisibility::new(sk);
    let mut nearest: Option<(f64, &str, Vec3)> = None;
    let mut kept: Option<(f64, &str, Vec3)> = None;
    for p in sk.points.iter().filter(|p| visible.takes(p)) {
        let at = plane.to_world(p.pos);
        let d = at.dist(c);
        if !d.is_finite() {
            continue;
        }
        if nearest.is_none_or(|(n, ..)| d < n) {
            nearest = Some((d, p.id.as_str(), at));
        }
        if held_point == Some(p.id.as_str()) {
            kept = Some((d, p.id.as_str(), at));
        }
    }
    let point_on = |(_, id, at): (f64, &str, Vec3)| On::Point { id: id.to_string(), at: point(at) };
    // A point in the ball comes before the curves that meet there.
    if let Some(found) = nearest.filter(|(d, ..)| *d <= radius) {
        return Some(point_on(found));
    }
    // The curves: how far the middle is from the plane, and its foot's distance from each.
    let off = plane.height(c);
    let foot = plane.to_local(c);
    let mut nearest: Option<(f64, usize, Vec2)> = None;
    let mut held_curve: Option<(f64, usize, Vec2)> = None;
    // Only what is within the hold's reach matters: on the plane, within this of the foot.
    let across = ((radius * hold).powi(2) - off * off).max(0.0).sqrt();
    let curves = if off.abs() <= radius * hold { sk.curves.len() } else { 0 };
    for i in (0..curves).filter(|i| solidcraft_engine::view::sketch_curve_visible(sk, *i)) {
        let Some(q) = nearest_on_curve(sk, i, foot, across) else { continue };
        let d = (off * off + apart2(q, foot)).sqrt();
        if !d.is_finite() {
            continue;
        }
        if nearest.is_none_or(|(n, ..)| d < n) {
            nearest = Some((d, i, q));
        }
        if held_id.is_some_and(|id| sk.curves.get(i).is_some_and(|cu| cu.id == id)) {
            held_curve = Some((d, i, q));
        }
    }
    let curve_on = |(_, i, q): (f64, usize, Vec2)| {
        let cu = sk.curves.get(i)?;
        Some(On::Curve { id: cu.id.clone(), straight: matches!(cu.kind, CurveKind::Line { .. }), at: point(plane.to_world(q)) })
    };
    if let Some(found) = nearest.filter(|(d, ..)| *d <= radius) {
        return curve_on(found);
    }
    // A point held a little past the ball, before a curve held so.
    if let Some(found) = kept.filter(|(d, ..)| *d <= radius * hold) {
        return Some(point_on(found));
    }
    if let Some(found) = held_curve.filter(|(d, ..)| *d <= radius * hold) {
        return curve_on(found);
    }
    // The dimensions: each one's value, and apart from it its lines (its dimension line, its
    // arrows, its extension lines). Where a dimension's value and its lines are both in reach, the
    // value when the sphere's middle is no farther from its text's box than from its lines.
    let (text_at, line_at) = (radius + text_reach, radius + signs.line_reach.max(0.0));
    let to_box = |d: &Shown| {
        let [cx, cy, hx, hy] = d.box2;
        let (dx, dy) = (((foot.x - cx).abs() - hx).max(0.0), ((foot.y - cy).abs() - hy).max(0.0));
        (off * off + dx * dx + dy * dy).sqrt()
    };
    let value_on = |d: &Shown| On::Dimension { id: d.id.clone(), at: d.at };
    let line_on = |d: &Shown, q: Vec3| On::DimensionLine { id: d.id.clone(), at: point(q) };
    let mut best: Option<(f64, On)> = None;
    for d in dims {
        let text = vec3(d.at).dist(c);
        let lines = nearest_on_lines(d, c);
        let found = match (text <= text_at, lines.filter(|(l, _)| *l <= line_at)) {
            (true, Some((l, _))) if to_box(d) <= l => Some((to_box(d), value_on(d))),
            (_, Some((l, q))) => Some((l, line_on(d, q))),
            (true, None) => Some((to_box(d), value_on(d))),
            (false, None) => None,
        };
        if let Some((score, on)) = found.filter(|(s, _)| s.is_finite())
            && best.as_ref().is_none_or(|(b, _)| score < *b)
        {
            best = Some((score, on));
        }
    }
    if let Some((_, on)) = best {
        return Some(on);
    }
    // What it was on, a little past the reach.
    let held_line = match held {
        Some(On::DimensionLine { id, .. }) => Some(id.as_str()),
        _ => None,
    };
    for d in dims {
        if held_dim == Some(d.id.as_str()) && vec3(d.at).dist(c) <= text_at * hold {
            return Some(value_on(d));
        }
        if held_line == Some(d.id.as_str())
            && let Some((l, q)) = nearest_on_lines(d, c)
            && l <= line_at * hold
        {
            return Some(line_on(d, q));
        }
    }
    // The relations' glyphs (a relation of two curves stands twice, one glyph by each).
    let reach = radius + glyph_reach;
    let far = |g: &ShownGlyph| vec3(g.at).dist(c);
    let near = glyphs.iter().filter(|g| far(g).is_finite()).min_by(|a, b| far(a).total_cmp(&far(b)));
    let on = near
        .filter(|g| far(g) <= reach)
        .or_else(|| glyphs.iter().filter(|g| held_glyph == Some(g.id.as_str()) && far(g) <= reach * hold).min_by(|a, b| far(a).total_cmp(&far(b))));
    if let Some(g) = on {
        return Some(On::Glyph { id: g.id.clone(), at: g.at });
    }
    // A body's corner or edge, for a relation to tie the sketch to.
    if !signs.skip_model
        && let Some(on) = model_under(app, centre, radius, held)
    {
        return Some(on);
    }
    // The closed shape the middle is over, the plane within the ball.
    profile_under(ss, c, radius)
}

/// The body's corner, or else its edge, the ball at `centre` of `radius` (the design's units) is
/// on, of the bodies the sphere may touch (`vr_grab::touchable`: shown, not faded, not a
/// see-through frame member), on their exact B-rep as the sphere decides with no sketch open
/// (`vr_grab::touched`: a corner anywhere in the ball first, else the nearest edge it reaches);
/// of several bodies, a corner before an edge, then the nearest. A body whose exact box the ball
/// is far from is not measured. What it was on (`held`) is kept a little longer, as there.
fn model_under(app: &SolveApp, centre: [f64; 3], radius: f64, held: Option<&On>) -> Option<On> {
    let (world, bodies) = crate::vr_grab::touchable(app);
    let held = held.and_then(On::touched_model);
    model_under_in(&world, &bodies, centre, radius, held.as_ref())
}

/// [`model_under`] in `world`, of its bodies at `bodies` (`vr_grab::touchable`'s), what the ball
/// was on given as the grab sphere's pick has it: what it walks scales with the bodies (their exact
/// edges), so the headset asks it beside its frames (`grab_sphere`'s worker), never on them.
pub fn model_under_in(
    world: &solidcraft_engine::doc::ModelState,
    bodies: &[usize],
    centre: [f64; 3],
    radius: f64,
    held: Option<&crate::vr_grab::Touched>,
) -> Option<On> {
    use crate::vr_grab::Touched;
    use crate::vr_settings::SelectFilter;
    if !(centre.iter().all(|v| v.is_finite()) && radius.is_finite() && radius > 0.0) {
        return None;
    }
    let reach = radius * crate::vr_point::HOLD;
    let mut best: Option<(Touched, f64)> = None;
    for body in bodies.iter().filter_map(|i| world.bodies.get(*i)) {
        let far = crate::vr_grab::exact_box(body).is_some_and(|(lo, hi)| {
            let gap = (0..3).map(|k| (lo[k] - centre[k]).max(centre[k] - hi[k]).max(0.0).powi(2)).sum::<f64>().sqrt();
            gap > reach
        });
        if far {
            continue;
        }
        // A corner of the body before its edges.
        let found =
            [SelectFilter::Corners, SelectFilter::Edges].into_iter().find_map(|filter| crate::vr_grab::touched(body, centre, radius, filter, held));
        if let Some((touched, d)) = found
            && best.as_ref().is_none_or(|(b, bd)| (touched.rank(), d) < (b.rank(), *bd))
        {
            best = Some((touched, d));
        }
    }
    match best?.0 {
        Touched::Corner { body, edge, at } => Some(On::Model { id: body, edge, corner: true, at }),
        Touched::Edge { body, index, at } => Some(On::Model { id: body, edge: index, corner: false, at }),
        Touched::Face { .. } | Touched::Profile { .. } => None,
    }
}

/// The point of dimension `d`'s lines (its dimension line, arrows and extension lines, as drawn)
/// nearest `c`, and how far it is.
fn nearest_on_lines(d: &Shown, c: Vec3) -> Option<(f64, Vec3)> {
    d.lines
        .iter()
        .flat_map(|run| run.windows(2))
        .filter_map(|w| {
            let (a, b) = (vec3(*w.first()?), vec3(*w.get(1)?));
            let ab = b - a;
            let l2 = ab.dot(ab);
            let t = if l2.is_finite() && l2 > 1e-24 { ((c - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let q = a + ab * t;
            let dist = q.dist(c);
            dist.is_finite().then_some((dist, q))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
}

/// The closed shape of the solved sketch `ss` the ball at `c` of `radius` is over: the innermost
/// profile its foot on the plane is in, the plane within the ball.
fn profile_under(ss: &solidcraft_engine::doc::SolvedSketch, c: Vec3, radius: f64) -> Option<On> {
    let (off, foot) = (ss.plane.height(c), ss.plane.to_local(c));
    if !(off.abs() <= radius && foot.is_finite()) {
        return None;
    }
    let (index, _) = ss.profiles.iter().enumerate().filter(|(_, p)| p.contains(foot)).min_by(|a, b| a.1.area.total_cmp(&b.1.area))?;
    Some(On::Profile { id: index.to_string(), index, at: point(ss.plane.to_world(foot)) })
}

/// Everything of the open sketch a press of the ball at `centre` of `radius` (the design's units)
/// takes together at its size (`choice`), at most [`MAX_TOGETHER`]: every point the window shows
/// in the ball and every curve it shows that the ball reaches (on its exact shape, as [`touched`]
/// measures it); at [`Choice::Everything`] also every closed shape (a solved profile) the ball is
/// over, the plane within it: one its foot on the plane is in, or whose boundary passes within the
/// ball (on its exact pieces). Not the dimensions' values nor the relations' glyphs. Empty at
/// [`Choice::One`], without an open sketch, or for a ball that is not one.
pub fn within(app: &SolveApp, centre: [f64; 3], radius: f64, choice: Choice) -> Vec<On> {
    let mut out = Vec::new();
    if !choice.together() {
        return out;
    }
    let Some(sketch) = open(app) else { return out };
    if !(centre.iter().all(|v| v.is_finite()) && radius.is_finite() && radius > 0.0) {
        return out;
    }
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return out };
    let (sk, plane) = (&ss.sketch, ss.plane);
    let c = vec3(centre);
    let visible = solidcraft_engine::view::SketchPointVisibility::new(sk);
    for p in sk.points.iter().filter(|p| visible.takes(p)) {
        let at = plane.to_world(p.pos);
        if at.dist(c) <= radius {
            out.push(On::Point { id: p.id.clone(), at: point(at) });
        }
    }
    let (off, foot) = (plane.height(c), plane.to_local(c));
    if off.abs() <= radius && foot.is_finite() {
        let across = (radius * radius - off * off).max(0.0).sqrt();
        for (i, cu) in sk.curves.iter().enumerate().filter(|(i, _)| solidcraft_engine::view::sketch_curve_visible(sk, *i)) {
            let Some(q) = nearest_on_curve(sk, i, foot, across) else { continue };
            if (off * off + apart2(q, foot)).sqrt() <= radius {
                out.push(On::Curve { id: cu.id.clone(), straight: matches!(cu.kind, CurveKind::Line { .. }), at: point(plane.to_world(q)) });
            }
        }
        // At the next size, each curve in the ball brings its chain: every curve joined to it end
        // to end, as a double-click in the window selects it (`Sketch::chain`).
        if choice == Choice::PointsAndCurves {
            let reached: Vec<usize> = out.iter().filter_map(|on| if let On::Curve { id, .. } = on { sk.curve_index(id) } else { None }).collect();
            for i in reached {
                for j in sk.chain(i) {
                    let Some(cu) = sk.curves.get(j) else { continue };
                    let known = out.iter().any(|on| matches!(on, On::Curve { id, .. } if *id == cu.id));
                    if known || !solidcraft_engine::view::sketch_curve_visible(sk, j) || out.len() >= MAX_TOGETHER {
                        continue;
                    }
                    // Where it stands: the middle of its drawn path.
                    let path = sk.polyline(j);
                    let Some(q) = path.get(path.len() / 2).copied() else { continue };
                    out.push(On::Curve { id: cu.id.clone(), straight: matches!(cu.kind, CurveKind::Line { .. }), at: point(plane.to_world(q)) });
                }
            }
        }
        if choice.shapes() {
            for (index, profile) in ss.profiles.iter().enumerate() {
                let at = if profile.contains(foot) { Some(foot) } else { boundary_within(&profile.region, foot, across) };
                if let Some(at) = at {
                    out.push(On::Profile { id: index.to_string(), index, at: point(plane.to_world(at)) });
                }
            }
        }
    }
    out.truncate(MAX_TOGETHER);
    out
}

/// The point of `region`'s boundary (its outer loop and its holes, on their exact pieces) nearest
/// `p`, where it is within `within` of it (sketch coordinates).
fn boundary_within(region: &solidcore_record::Region2, p: Vec2, within: f64) -> Option<Vec2> {
    region
        .loops()
        .flat_map(|l| l.segs.iter())
        .filter(|seg| hull_gap(seg, p).is_none_or(|gap| gap <= within))
        .filter_map(|seg| nearest_on_piece(seg, p))
        .filter(|q| apart2(*q, p) <= within * within)
        .min_by(|a, b| apart2(*a, p).total_cmp(&apart2(*b, p)))
}

/// Closed shape `index` of the open sketch drawn round: each of its loops (the outer one, then its
/// holes) as a run of points along its exact pieces (the design's units), at most `most` points in
/// all. None without the sketch or the shape.
pub fn profile_paths(app: &SolveApp, index: usize, most: usize) -> Vec<Vec<[f64; 3]>> {
    let Some(sketch) = open(app) else { return Vec::new() };
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return Vec::new() };
    let Some(profile) = ss.profiles.get(index) else { return Vec::new() };
    let pieces = profile.region.loops().map(|l| l.segs.len()).sum::<usize>().max(1);
    // Each piece in as many places as the shape's share of `most` gives it, a line in two.
    let each = (most / pieces).max(2);
    profile
        .region
        .loops()
        .map(|l| {
            let mut run: Vec<[f64; 3]> = Vec::new();
            for seg in &l.segs {
                let places = if matches!(seg, Seg2::Line { .. }) { 2 } else { each };
                let from = usize::from(!run.is_empty());
                for k in from..places {
                    if let Some(q) = piece_point(seg, k as f64 / (places - 1) as f64) {
                        run.push(point(ss.plane.to_world(q)));
                    }
                }
            }
            run
        })
        .filter(|run| run.len() > 1)
        .collect()
}

/// What a press on `on` takes of the open sketch: a closed shape with the curves of its outer loop
/// and their ends (the points the window shows), so the whole drawn shape is selected (and
/// deleted) in one go, the shape itself kept with them for its tint; anything else alone. A curve
/// bounding the shape only in part (a circle crossing a rectangle) comes whole.
pub fn shape(app: &SolveApp, on: &On) -> Vec<On> {
    let mut out = vec![on.clone()];
    let On::Profile { index, .. } = on else { return out };
    let Some(sketch) = open(app) else { return out };
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return out };
    let Some(profile) = ss.profiles.get(*index) else { return out };
    let (sk, plane) = (&ss.sketch, ss.plane);
    let visible = solidcraft_engine::view::SketchPointVisibility::new(sk);
    for id in &profile.outer_curves {
        let Some(i) = sk.curve_index(id) else { continue };
        let Some(cu) = sk.curves.get(i) else { continue };
        if !solidcraft_engine::view::sketch_curve_visible(sk, i) || out.iter().any(|o| matches!(o, On::Curve { id: c, .. } if c == id)) {
            continue;
        }
        let path = sk.polyline(i);
        let Some(q) = path.get(path.len() / 2).copied() else { continue };
        out.push(On::Curve { id: cu.id.clone(), straight: matches!(cu.kind, CurveKind::Line { .. }), at: point(plane.to_world(q)) });
        let Some((a, b)) = cu.kind.ends() else { continue };
        for k in [a, b] {
            let Some(p) = sk.points.get(k).filter(|p| visible.takes(p)) else { continue };
            if !out.iter().any(|o| matches!(o, On::Point { id, .. } if *id == p.id)) {
                out.push(On::Point { id: p.id.clone(), at: point(plane.to_world(p.pos)) });
            }
        }
        if out.len() >= MAX_TOGETHER {
            break;
        }
    }
    out
}

/// What a double press on the curve `id` of the open sketch takes, that curve first: the closed
/// shape it bounds (its outer loop's curves: a square's four sides, another square joined to it
/// left out; of two shapes it lies between, the one `near`, the design's units, is in, else the
/// one of fewer curves); bounding none, every curve joined to it end to end, as a double-click
/// in the window selects it (`Sketch::chain`). Curves only. Empty without the sketch or the
/// curve.
pub fn chain(app: &SolveApp, id: &str, near: Option<[f64; 3]>) -> Vec<On> {
    let Some(sketch) = open(app) else { return Vec::new() };
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return Vec::new() };
    let (sk, plane) = (&ss.sketch, ss.plane);
    let Some(ci) = sk.curve_index(id) else { return Vec::new() };
    let foot = near.filter(|p| p.iter().all(|v| v.is_finite())).map(|p| plane.to_local(vec3(p))).filter(|p| p.is_finite());
    let around = || ss.profiles.iter().filter(|profile| profile.outer_curves.iter().any(|c| c == id));
    let shape = around().find(|profile| foot.is_some_and(|foot| profile.contains(foot))).or_else(|| around().min_by_key(|profile| profile.outer_curves.len()));
    let curves: Vec<usize> = match shape {
        Some(profile) => std::iter::once(ci).chain(profile.outer_curves.iter().filter_map(|c| sk.curve_index(c))).collect(),
        None => sk.chain(ci),
    };
    let mut out: Vec<On> = Vec::new();
    for i in curves {
        let Some(cu) = sk.curves.get(i) else { continue };
        if !solidcraft_engine::view::sketch_curve_visible(sk, i) || out.iter().any(|o| matches!(o, On::Curve { id, .. } if *id == cu.id)) {
            continue;
        }
        // Where it stands: the middle of its drawn path.
        let path = sk.polyline(i);
        let Some(q) = path.get(path.len() / 2).copied() else { continue };
        out.push(On::Curve { id: cu.id.clone(), straight: matches!(cu.kind, CurveKind::Line { .. }), at: point(plane.to_world(q)) });
        if out.len() >= MAX_TOGETHER {
            break;
        }
    }
    out
}

/// `ons` are the selection together: in place of what was selected, or with `add` added to it
/// (none taken out, those already in it kept where they are). What a press of the sphere takes at
/// its larger sizes ([`within`]).
pub fn select_together(app: &mut SolveApp, ons: &[On], add: bool) {
    if open(app).is_none() {
        return;
    }
    if !add {
        crate::viewport::select(app, None, false, false);
    }
    // What a click on each picks, less what is selected already: added in one go.
    let mut items: Vec<Sel> = Vec::new();
    for sel in ons.iter().filter_map(|on| sel_of(app, on)) {
        for item in crate::viewport::picked_selection(&app.session, &sel) {
            let known = |x: &Sel| crate::selection::same_item(x, &item);
            if !(app.session.selection.iter().any(known) || items.iter().any(known)) {
                items.push(item);
            }
        }
    }
    if !items.is_empty() {
        let _ = app.run("select.set", json!({"items": items, "add": true}));
    }
}

/// The curves `ids` of the open sketch added to the selection, each as a click on it picks it
/// (those already in it stay where they are; none is taken out): what the Select tool's stroke
/// crosses.
pub fn select_curves(app: &mut SolveApp, ids: &[String]) {
    let Some(sketch) = open(app) else { return };
    let ons: Vec<On> = {
        let state = crate::open_meshing::session_world(&app.session);
        let Some(ss) = state.sketch(sketch) else { return };
        let sk = &ss.sketch;
        ids.iter()
            .filter_map(|id| {
                let ci = sk.curves.iter().position(|c| c.id == *id)?;
                let cu = sk.curves.get(ci)?;
                // Where a click would be: a point of the curve, about its middle.
                let line = sk.polyline(ci);
                let on = line.get(line.len() / 2).copied()?;
                Some(On::Curve { id: id.clone(), straight: matches!(cu.kind, CurveKind::Line { .. }), at: point(ss.plane.to_world(on)) })
            })
            .collect()
    };
    if !ons.is_empty() {
        select_together(app, &ons, true);
    }
}

/// What stands on the open sketch besides its geometry, for the sphere to be on ([`touched`]): its
/// dimensions' values, reached within `text_reach` past the sphere, their lines within
/// `line_reach`, and its relations' glyphs, within `glyph_reach` (the design's units).
/// `skip_model`: the bodies' corners and edges are not looked for ([`model_under`], which walks
/// the bodies' exact edges): the headset asks that beside its frames ([`model_under_in`]) and puts
/// its answer in where this gives nothing, or only a closed shape.
/// `hold`: how many times its reach what the pointer was on is kept to (at least 1: let go at the
/// reach itself); `None` is the grab sphere's, `vr_point::HOLD`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Signs<'a> {
    pub hold: Option<f64>,
    pub dims: &'a [Shown],
    pub text_reach: f64,
    pub line_reach: f64,
    pub glyphs: &'a [ShownGlyph],
    pub glyph_reach: f64,
    pub skip_model: bool,
}

/// How the window draws a relation's glyph (`sketch_tools`' glyphs): its icon, or its letter where
/// it has none, in `ink`, on `fill` inside `edge`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub icon: Option<&'static str>,
    pub letter: &'static str,
    pub ink: egui::Color32,
    pub fill: egui::Color32,
    pub edge: egui::Color32,
}

/// A relation's glyph as the headset stands it ([`glyphs`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ShownGlyph {
    /// Its constraint's id (a group's first, where one glyph stands for several, as a shared
    /// midpoint's does).
    pub id: String,
    /// Where the glyph stands, and the point of its entity it stands by (the design's units).
    pub at: [f64; 3],
    pub base: [f64; 3],
    /// It was pushed far enough from its entity for the window's faint leader back to it.
    pub leader: bool,
    pub glyph: Glyph,
}

/// The window's glyph side at its default size (points): the steps of its layout are counted in
/// these.
const GLYPH_POINTS: f64 = 15.0;

/// The open sketch's relations' glyphs, laid out as the window lays them out (`sketch_tools`'
/// glyphs: one by each entity a relation ties, beside it away from a line, stepping along until
/// clear of the glyphs already placed and of the dimensions' values, `dims`), for glyphs `side`
/// across (the design's units); and coloured as the window colours them (in conflict, selected,
/// redundant), the one the sphere is on (`touched`) in the sphere's red. None while the sketch
/// hides its constraints (the Sketch Palette's Show Constraints).
pub fn glyphs(app: &SolveApp, side: f64, dims: &[Shown], touched: Option<&str>) -> Vec<ShownGlyph> {
    let Some(sketch) = open(app) else { return Vec::new() };
    if !(side.is_finite() && side > 0.0) {
        return Vec::new();
    }
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return Vec::new() };
    let sk = &ss.sketch;
    if sk.view.hide_constraints {
        return Vec::new();
    }
    // A point of the window's at this glyph size, in the design's units.
    let pt = side / GLYPH_POINTS;
    let on_dim = |p: Vec2| {
        dims.iter().any(|d| {
            let [cx, cy, hx, hy] = d.box2;
            (p.x - cx).abs() < hx + 2.0 * pt + side * 0.5 && (p.y - cy).abs() < hy + 2.0 * pt + side * 0.5
        })
    };
    let mut placed: Vec<(String, Vec2, Vec2)> = Vec::new();
    for c in crate::sketch_tools::glyph_constraints(sk) {
        for (at, dir) in crate::sketch_tools::glyph_anchors(sk, &c.kind) {
            let away = dir.map_or(Vec2::new(0.7, 0.7), |d| Vec2::new(-d.y, d.x));
            let step = if dir.is_some() { Vec2::new(away.y, -away.x) } else { Vec2::new(1.0, 0.0) };
            let start = |s: Vec2| at + s * (side * 0.9);
            let away = if on_dim(start(away)) && !on_dim(start(away * -1.0)) { away * -1.0 } else { away };
            let free = |sp: Vec2| !placed.iter().any(|(_, q, _)| q.dist(sp) < side + pt);
            let settle = |avoid_dims: bool| {
                let mut sp = start(away);
                for _ in 0..12 {
                    if free(sp) && !(avoid_dims && on_dim(sp)) {
                        return Some(sp);
                    }
                    sp += step * (side + 2.0 * pt);
                }
                None
            };
            let sp = settle(true).or_else(|| settle(false)).unwrap_or_else(|| start(away) + step * (12.0 * (side + 2.0 * pt)));
            placed.push((c.id.clone(), sp, at));
        }
    }
    let t = solidcraft_theme::Tokens::get();
    let world = |p: Vec2| point(ss.plane.to_world(p));
    placed
        .into_iter()
        .filter_map(|(id, sp, base)| {
            let c = sk.constraints.iter().find(|c| c.id == id)?;
            let group = crate::sketch_tools::glyph_group(sk, &id);
            let failing = group.iter().any(|g| ss.report.failing.contains(g));
            let redundant = !failing && group.iter().all(|g| ss.report.redundant.contains(g));
            let lit = app.session.selection.iter().any(|s| matches!(s, Sel::SketchConstraint { id: x } if group.contains(x)));
            let hot = touched == Some(id.as_str());
            let ink = if hot {
                t.error
            } else if failing {
                crate::viewport::Conflict::glyph_colour(app, &t)
            } else if lit {
                t.accent
            } else if redundant {
                t.glyph_text.gamma_multiply(0.45)
            } else {
                t.glyph_text
            };
            let fill = if lit || hot { t.accent_soft } else { t.glyph_bg };
            let edge = if failing || lit || hot { ink } else { t.glyph_edge };
            let pattern = sk.patterns.iter().find(|p| p.instances.first().and_then(|i| i.constraints.first()) == Some(&id)).map(|p| {
                if matches!(p.kind, solidcraft_engine::sketch::SketchPatternKind::Circular { .. }) {
                    "sketch_circ_pattern"
                } else {
                    "sketch_rect_pattern"
                }
            });
            let name = c.kind.name();
            let icon = pattern.or_else(|| crate::icons::markers::glyph_icon(name));
            let glyph = Glyph { icon, letter: glyph_letter(name), ink, fill, edge };
            let (at, from) = (world(sp), world(base));
            at.iter().all(|v| v.is_finite()).then(|| ShownGlyph { id, at, base: from, leader: sp.dist(base) > side * 1.6, glyph })
        })
        .collect()
}

/// The glyph of the relation named `name` ("Horizontal", "Vertical", as `ConstraintKind::name`
/// gives it) as it stands for one not made yet (the line being drawn will get it): the window's
/// glyph, dimmed as a redundant one is.
pub fn pending_glyph(name: &str) -> Glyph {
    let t = solidcraft_theme::Tokens::get();
    Glyph {
        icon: crate::icons::markers::glyph_icon(name),
        letter: glyph_letter(name),
        ink: t.glyph_text.gamma_multiply(0.45),
        fill: t.glyph_bg,
        edge: t.glyph_edge.gamma_multiply(0.6),
    }
}

/// The relations of the open sketch that tie something selected, or one of `ons` (a point or a
/// curve the hand is on): their constraints' ids, each with the rest of its glyph's group (so a
/// [`ShownGlyph`]'s id is among them). A curve stands for its own points too (its ends, its
/// centre), so a relation on a line's end shows with the line.
pub fn glyphs_tying(app: &SolveApp, ons: &[On]) -> Vec<String> {
    let Some(sketch) = open(app) else { return Vec::new() };
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return Vec::new() };
    let sk = &ss.sketch;
    let (mut curves, mut points): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    let mut curve = |id: &str, points: &mut Vec<usize>| {
        if let Some(index) = sk.curve_index(id) {
            curves.push(index);
            if let Some(c) = sk.curves.get(index) {
                points.extend(c.kind.point_ids());
            }
        }
    };
    for s in &app.session.selection {
        match s {
            Sel::SketchCurve { id, sketch: owner } if owner.is_none_or(|o| o == sketch) => curve(id, &mut points),
            Sel::SketchPoint { .. } => points.extend(crate::sketch_modify_ui::point_id(&app.session, s).and_then(|id| sk.point_index(id))),
            _ => {}
        }
    }
    for on in ons {
        match on {
            On::Curve { id, .. } => curve(id, &mut points),
            On::Point { id, .. } => points.extend(sk.point_index(id)),
            _ => {}
        }
    }
    if curves.is_empty() && points.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    for c in crate::sketch_tools::glyph_constraints(sk) {
        let (tied_curves, tied_points) = crate::sketch_tools::constraint_entities(&c.kind);
        if tied_curves.iter().any(|i| curves.contains(i)) || tied_points.iter().any(|i| points.contains(i)) {
            for id in crate::sketch_tools::glyph_group(sk, &c.id) {
                if !out.contains(&id) {
                    out.push(id);
                }
            }
            if !out.contains(&c.id) {
                out.push(c.id.clone());
            }
        }
    }
    out
}

/// The letter a relation with no icon of its own shows on its board. The window's glyphs had it
/// (`icons::markers`) until every relation the window draws had an icon; a headset's board still
/// says something for one that has none.
fn glyph_letter(name: &str) -> &'static str {
    match name {
        "Horizontal" => "-",
        "Vertical" => "|",
        _ => "?",
    }
}

/// A relation's glyph painted into `rect` as the window paints one (`sketch_tools`): its fill and
/// its edge round, its icon in the middle (or its letter), at the size of `rect`.
pub fn paint_glyph(painter: &egui::Painter, rect: egui::Rect, glyph: &Glyph) {
    let t = solidcraft_theme::Tokens::get();
    let scale = rect.width().min(rect.height()) / GLYPH_POINTS as f32;
    let r = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(rect.width().min(rect.height()) - scale));
    let round = f32::from(t.radius_sm.saturating_sub(1)) * scale;
    painter.rect_filled(r, round, glyph.fill);
    painter.rect_stroke(r, round, egui::Stroke::new(scale, glyph.edge), egui::StrokeKind::Inside);
    match glyph.icon {
        Some(icon) => crate::icons::paint_icon(painter, r.shrink(2.0 * scale), icon, f32::from(glyph.ink.a()) / 255.0),
        None => {
            painter.text(r.center(), egui::Align2::CENTER_CENTER, glyph.letter, egui::FontId::proportional(t.font_panel * scale), glyph.ink);
        }
    }
}

/// The curves (as paths) and the points (the design's units) the relation `id` of the open sketch
/// ties, all of its glyph's group, to light with it as the window lights them.
pub fn glyph_ties(app: &SolveApp, id: &str) -> (Vec<Vec<[f64; 3]>>, Vec<[f64; 3]>) {
    let mut out = (Vec::new(), Vec::new());
    let Some(sketch) = open(app) else { return out };
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return out };
    let sk = &ss.sketch;
    let group = crate::sketch_tools::glyph_group(sk, id);
    for c in sk.constraints.iter().filter(|c| group.contains(&c.id)) {
        let (curves, points) = crate::sketch_tools::constraint_entities(&c.kind);
        out.0.extend(curves.into_iter().map(|ci| sk.polyline(ci).into_iter().map(|p| point(ss.plane.to_world(p))).collect::<Vec<_>>()));
        out.1.extend(points.into_iter().filter_map(|pi| sk.point(pi)).map(|p| point(ss.plane.to_world(p))));
    }
    out
}

/// The ids `sketch.delete` takes for what the window's glyph deletion gives (its constraints, and
/// the point a shared midpoint leaves behind).
fn deletion_ids(items: Vec<Sel>) -> Vec<String> {
    items
        .into_iter()
        .filter_map(|s| match s {
            Sel::SketchConstraint { id } | Sel::SketchPoint { id } => Some(id),
            _ => None,
        })
        .collect()
}

/// Delete `on`, what the right grip holds, as the window deletes it (`sketch.delete`, one undo
/// step): a point, a curve or a dimension; a relation as its glyph's deletion takes it
/// (`sketch_tools::active_glyph_deletion`, as the window's Delete on a glyph). Held on something
/// that is selected, the whole selection of the sketch goes with it, and the selection is cleared.
/// How many things went, or why nothing did.
pub fn delete(app: &mut SolveApp, on: &On) -> Result<usize, String> {
    let sketch = open(app).ok_or_else(|| solidcraft_ui_text::tr("vr.sketch_dimension_gone").to_string())?;
    let gripped: Vec<String> = match on {
        On::Point { id, .. } | On::Curve { id, .. } | On::Dimension { id, .. } | On::DimensionLine { id, .. } => vec![id.clone()],
        On::Glyph { id, .. } => deletion_ids(crate::sketch_tools::active_glyph_deletion(app, id)),
        // A closed shape is not a thing of the sketch to delete: its curves are. A body's edge or
        // corner is the workpiece's, never deleted from here.
        On::Profile { .. } | On::Model { .. } => Vec::new(),
    };
    let held = |s: &Sel| match (on, s) {
        (On::Point { id, .. }, Sel::SketchPoint { .. }) => crate::sketch_modify_ui::point_id(&app.session, s) == Some(id.as_str()),
        (On::Curve { id, .. }, Sel::SketchCurve { id: x, sketch: owner }) => x == id && owner.is_none_or(|o| o == sketch),
        // A closed shape held: it is in the selection as a press took it whole ([`shape`]).
        (On::Profile { index, .. }, Sel::Profile { sketch: s, index: i }) => *s == sketch && i == index,
        (On::Dimension { id, .. } | On::DimensionLine { id, .. } | On::Glyph { id, .. }, Sel::SketchConstraint { id: x }) => {
            x == id || gripped.contains(x)
        }
        _ => false,
    };
    if app.session.selection.iter().any(held) {
        return delete_selection(app);
    }
    if gripped.is_empty() {
        return Err(solidcraft_ui_text::tr("vr.sketch_nothing_deleted").to_string());
    }
    app.run("sketch.delete", json!({ "entities": gripped }))?;
    Ok(gripped.len())
}

/// Delete what is selected of the open sketch, as the window deletes it (one `sketch.delete`, one
/// undo step): its points, curves and dimensions, and a relation as its glyph's deletion takes it;
/// the selection is cleared. How many things went, or why nothing did (nothing of the sketch is
/// selected, or the sketch refused).
pub fn delete_selection(app: &mut SolveApp) -> Result<usize, String> {
    let sketch = open(app).ok_or_else(|| solidcraft_ui_text::tr("vr.sketch_dimension_gone").to_string())?;
    let mut entities: Vec<String> = Vec::new();
    for s in &app.session.selection {
        let ids = match s {
            Sel::SketchConstraint { id } => deletion_ids(crate::sketch_tools::active_glyph_deletion(app, id)),
            Sel::SketchCurve { id, sketch: owner } if owner.is_none_or(|o| o == sketch) => vec![id.clone()],
            Sel::SketchPoint { .. } => crate::sketch_modify_ui::point_id(&app.session, s).map(|p| vec![p.to_string()]).unwrap_or_default(),
            _ => Vec::new(),
        };
        for id in ids {
            if !entities.contains(&id) {
                entities.push(id);
            }
        }
    }
    if entities.is_empty() {
        return Err(solidcraft_ui_text::tr("vr.sketch_nothing_deleted").to_string());
    }
    app.run("sketch.delete", json!({ "entities": entities }))?;
    crate::viewport::select(app, None, false, false);
    Ok(entities.len())
}

/// The point of curve `i` of `sk` nearest `p` (sketch coordinates), on the curve as it is: a line,
/// an arc or a circle from its own shape, another curve on its exact pieces. A free-form piece
/// whose control points all lie farther than `within` from `p` (it lies inside their hull, so it
/// does too) is not searched. `None` for a curve that has none near.
fn nearest_on_curve(sk: &Sketch, i: usize, p: Vec2, within: f64) -> Option<Vec2> {
    if let Some(shape) = sk.shape(i) {
        return nearest_on_shape(&shape, p);
    }
    sk.exact_pieces(i)
        .iter()
        .filter(|seg| hull_gap(seg, p).is_none_or(|gap| gap <= within))
        .filter_map(|seg| nearest_on_piece(seg, p))
        .min_by(|a, b| apart2(*a, p).total_cmp(&apart2(*b, p)))
}

/// How far `p` is from the box round a free-form piece's control points (a Bézier lies in their
/// hull, and so does a conic of positive weight); `None` for a line or an arc, which are found in
/// closed form, or a conic whose weight does not keep it there.
fn hull_gap(seg: &Seg2, p: Vec2) -> Option<f64> {
    let gap = |points: &[Vec2]| {
        let (mut lo, mut hi) = (Vec2::new(f64::INFINITY, f64::INFINITY), Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
        for q in points {
            (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(q.x), lo.y.min(q.y), hi.x.max(q.x), hi.y.max(q.y));
        }
        let dx = (lo.x - p.x).max(p.x - hi.x).max(0.0);
        let dy = (lo.y - p.y).max(p.y - hi.y).max(0.0);
        dx.hypot(dy)
    };
    match *seg {
        Seg2::Line { .. } | Seg2::Arc { .. } => None,
        Seg2::Cubic { p0, p1, p2, p3 } => Some(gap(&[p0, p1, p2, p3])),
        Seg2::Conic { a, apex, b, w } => (w > 0.0).then(|| gap(&[a, apex, b])),
        Seg2::Bezier { n, p: points } => points.get(..=usize::from(n)).map(gap),
    }
    .filter(|gap| gap.is_finite())
}

/// The point of a line, a circle or an arc nearest `p`.
fn nearest_on_shape(shape: &Shape, p: Vec2) -> Option<Vec2> {
    match *shape {
        Shape::Line { a, b } => Some(nearest_on_line(a, b, p)),
        Shape::Round { c, r, start, sweep } => nearest_on_arc(c, r, start, sweep, p),
    }
}

fn nearest_on_line(a: Vec2, b: Vec2, p: Vec2) -> Vec2 {
    let d = b - a;
    let l2 = d.dot(d);
    if !(l2.is_finite() && l2 > 1e-24) {
        return a;
    }
    a + d * ((p - a).dot(d) / l2).clamp(0.0, 1.0)
}

/// The point of the arc about `c` of radius `r` from angle `start` sweeping `sweep` (either way;
/// a whole turn or more is the circle) nearest `p`.
fn nearest_on_arc(c: Vec2, r: f64, start: f64, sweep: f64, p: Vec2) -> Option<Vec2> {
    if !(r.is_finite() && start.is_finite() && sweep.is_finite()) {
        return None;
    }
    let toward = (p - c).normalized().unwrap_or(Vec2::new(1.0, 0.0));
    if sweep.abs() >= std::f64::consts::TAU - 1e-12 {
        return Some(c + toward * r);
    }
    // Counter-clockwise from the arc's first end.
    let (from, span) = if sweep >= 0.0 { (start, sweep) } else { (start + sweep, -sweep) };
    let along = (toward.y.atan2(toward.x) - from).rem_euclid(std::f64::consts::TAU);
    if along <= span {
        return Some(c + toward * r);
    }
    let end = |angle: f64| c + Vec2::new(angle.cos(), angle.sin()) * r;
    let (a, b) = (end(from), end(from + span));
    Some(if apart2(a, p) <= apart2(b, p) { a } else { b })
}

/// How many places along a free-form piece are tried first ([`nearest_on_piece`]), and how many
/// halvings refine the best.
const PIECE_SAMPLES: usize = 48;
const PIECE_REFINE: usize = 48;

/// The point of an exact piece nearest `p`: a line's and an arc's in closed form; a Bézier's or a
/// conic's evaluated on the piece itself, the nearest of [`PIECE_SAMPLES`] places refined by
/// golden-section search between its neighbours.
pub(crate) fn nearest_on_piece(seg: &Seg2, p: Vec2) -> Option<Vec2> {
    match *seg {
        Seg2::Line { a, b } => Some(nearest_on_line(a, b, p)),
        Seg2::Arc { center, radius, start, sweep } => nearest_on_arc(center, radius, start, sweep, p),
        _ => {
            let far = |t: f64| piece_point(seg, t).map_or(f64::INFINITY, |q| apart2(q, p));
            let step = 1.0 / PIECE_SAMPLES as f64;
            let best = (0..=PIECE_SAMPLES).map(|k| k as f64 * step).min_by(|a, b| far(*a).total_cmp(&far(*b)))?;
            let (mut lo, mut hi) = ((best - step).max(0.0), (best + step).min(1.0));
            let golden = (5f64.sqrt() - 1.0) * 0.5;
            for _ in 0..PIECE_REFINE {
                let (x1, x2) = (hi - golden * (hi - lo), lo + golden * (hi - lo));
                if far(x1) <= far(x2) {
                    hi = x2;
                } else {
                    lo = x1;
                }
            }
            let t = (lo + hi) * 0.5;
            [t, best].into_iter().filter_map(|t| piece_point(seg, t)).min_by(|a, b| apart2(*a, p).total_cmp(&apart2(*b, p)))
        }
    }
}

/// The point of an exact piece at `t` (0 at its start, 1 at its end).
pub(crate) fn piece_point(seg: &Seg2, t: f64) -> Option<Vec2> {
    let q = match *seg {
        Seg2::Line { a, b } => a + (b - a) * t,
        Seg2::Arc { center, radius, start, sweep } => {
            let angle = start + sweep * t;
            center + Vec2::new(angle.cos(), angle.sin()) * radius
        }
        Seg2::Cubic { p0, p1, p2, p3 } => casteljau(&[p0, p1, p2, p3], t)?,
        Seg2::Conic { a, apex, b, w } => {
            let (u, v) = ((1.0 - t) * (1.0 - t), t * t);
            let m = 2.0 * (1.0 - t) * t * w;
            let weight = u + m + v;
            if !(weight.is_finite() && weight.abs() > 1e-300) {
                return None;
            }
            (a * u + apex * m + b * v) * (1.0 / weight)
        }
        Seg2::Bezier { n, p } => casteljau(p.get(..=usize::from(n))?, t)?,
    };
    q.is_finite().then_some(q)
}

/// The Bézier over `points` at `t`, by de Casteljau's construction.
fn casteljau(points: &[Vec2], t: f64) -> Option<Vec2> {
    let mut work = points.to_vec();
    while work.len() > 1 {
        work = work.windows(2).map(|w| w[0] + (w[1] - w[0]) * t).collect();
    }
    work.first().copied()
}

/// What of the open sketch the sphere is on is lit beside the pointer's hover
/// (`Stereo::touch`), as the sphere's own pick: a point or a curve as the window's pick names it;
/// a dimension's value, which the window's hover has no name for, is lit by the headset alone.
/// `None` puts the light out.
pub fn light(app: &mut SolveApp, on: Option<&On>) {
    let Some(sketch) = open(app) else { return };
    let hit = on.and_then(|on| hit_of(app, sketch, on));
    app.viewport.stereo.touch = hit;
}

/// `on` as the design view's pick names it.
fn hit_of(app: &SolveApp, sketch: u64, on: &On) -> Option<Hit> {
    match on {
        On::Point { id, at } => {
            let at = plane_of(app, sketch)?.to_local(vec3(*at));
            Some(Hit::SketchPoint { sketch, id: id.clone(), at })
        }
        On::Curve { id, straight, at } => Some(Hit::SketchCurve { sketch, id: id.clone(), straight: *straight, point: vec3(*at), ink_frame: None }),
        On::Profile { index, .. } => Some(Hit::Profile { sketch, index: *index }),
        // A body's edge or corner as the design view's pick names it (`vr_grab::hit`).
        On::Model { .. } => on.touched_model().and_then(|touched| crate::vr_grab::hit(app, &touched)),
        On::Dimension { .. } | On::DimensionLine { .. } | On::Glyph { .. } => None,
    }
}

/// A press with the sphere on `on` that did not move: it selects that, as a click on it in the
/// window does (the window's own selection, `viewport::select`, and the window's own item for it:
/// `viewport::candidate` for a point or a curve, a constraint for a dimension's value or a
/// relation's glyph, as `viewport::sketch_constraint_at` gives it): alone, in place of what was
/// selected, or with `add` added to the selection (the left grip held: a press adds, so one
/// already in it stays, where it is, with the rest). Whether it is in the selection now.
pub fn select(app: &mut SolveApp, on: &On, add: bool) -> bool {
    let Some(sel) = sel_of(app, on) else { return false };
    if !(add && in_selection(app, &sel)) {
        crate::viewport::select(app, Some(sel.clone()), add, false);
    }
    in_selection(app, &sel)
}

/// Whether `on` is in the selection (all of what a click on it picks).
pub fn selected(app: &SolveApp, on: &On) -> bool {
    sel_of(app, on).is_some_and(|sel| in_selection(app, &sel))
}

/// `ons` taken out of the selection (all of what a click on each picks), the rest of it staying
/// as it is, in one go: a second tap on what is selected already, as a Ctrl click in the window
/// takes a selected item out (`viewport::select`'s toggle).
pub fn deselect(app: &mut SolveApp, ons: &[On]) {
    if open(app).is_none() {
        return;
    }
    let items: Vec<Sel> = ons.iter().filter_map(|on| sel_of(app, on)).flat_map(|sel| crate::viewport::picked_selection(&app.session, &sel)).collect();
    let rest: Vec<Sel> = app.session.selection.iter().filter(|y| !items.iter().any(|x| crate::selection::same_item(x, y))).cloned().collect();
    if rest.len() != app.session.selection.len() {
        let _ = app.run("select.set", json!({ "items": rest }));
    }
}

/// The window's own item for `on` in the open sketch ([`select`]).
fn sel_of(app: &SolveApp, on: &On) -> Option<Sel> {
    let sketch = open(app)?;
    match on {
        On::Dimension { id, .. } | On::DimensionLine { id, .. } | On::Glyph { id, .. } => Some(Sel::SketchConstraint { id: id.clone() }),
        On::Profile { index, .. } => Some(Sel::Profile { sketch, index: *index }),
        // A body's edge or corner: the window's own item for it (an edge by its middle, a corner
        // where it is), which a relation takes as its reference.
        On::Model { .. } => hit_of(app, sketch, on).and_then(|hit| crate::viewport::hit_sel(&hit)),
        _ => hit_of(app, sketch, on)
            .and_then(|hit| crate::viewport::candidate(app, std::slice::from_ref(&hit)).map(|(_, s)| s).or_else(|| crate::viewport::hit_sel(&hit))),
    }
}

/// Whether all of what a click on `sel` picks is selected.
fn in_selection(app: &SolveApp, sel: &Sel) -> bool {
    let items = crate::viewport::picked_selection(&app.session, sel);
    !items.is_empty() && items.iter().all(|x| app.session.selection.iter().any(|y| crate::selection::same_item(x, y)))
}

/// What a dimension takes for `on`, as `sketch.dimension`'s entities: a point's id, a curve's id,
/// or a body's edge or corner as its reference (`{edge: [x,y,z], body}`, `{vertex: …}`), which
/// the command projects into the sketch first, as the window's Dimension tool picks one (#7912);
/// none for a dimension's value, a relation's glyph or a closed shape.
pub fn entity(app: &SolveApp, on: &On) -> Option<serde_json::Value> {
    match on {
        On::Point { id, .. } | On::Curve { id, .. } => Some(json!(id)),
        On::Model { .. } => sel_of(app, on).and_then(|sel| solidcraft_engine::sketch_selection::model_operand(&sel)),
        On::Dimension { .. } | On::DimensionLine { .. } | On::Glyph { .. } | On::Profile { .. } => None,
    }
}

/// A point or a curve of the open sketch being dragged by the hand, as the mouse drags one in
/// the window (`viewport`'s sketch drag): the same `sketch.drag` frames, the rest of a selection
/// it is part of moving with it, one undo step for the whole drag.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    sketch: u64,
    id: String,
    /// The undo history's length when the drag began: every frame's step is folded into one.
    depth: usize,
    /// Where the hand is on the geometry (sketch coordinates), for a curve or a point dragged with
    /// a selection: it moves by the hand's way from there. `None`: a point goes where the hand is.
    grab: Option<Vec2>,
    /// From the hand's foot on the plane to where the point goes (or, mirrored, about it).
    offset: Vec2,
    mirrored: bool,
    /// A point is dragged (not a curve).
    point: bool,
    /// Where the hand took hold (sketch coordinates): a curve snapped moves from there by whole
    /// steps.
    start: Vec2,
    /// Where it was asked to go last (sketch coordinates).
    to: Option<Vec2>,
    /// How far it has turned about the grab since the drag began (degrees, counter-clockwise in
    /// the sketch), as the solver let it ([`drag_to`]'s `turn`).
    turned: f64,
    /// The point of it that snaps onto other geometry ([`drag_to`]'s `geometry`): a point dragged,
    /// a line's end nearer where the hand took hold; none for another curve (its drag is a
    /// radius's or a spline's slide).
    snap_point: Option<String>,
    /// What that point is snapped onto now, which letting go ties it to ([`drag_end`]).
    snapped: Option<crate::vr_sketch_draw::Snap>,
    /// What that point is lined up with now, level or plumb ([`drag_to`]'s `geometry.align`): from
    /// each point it lines up with to where it was asked to go (sketch coordinates). Letting go
    /// ties nothing for it, as the window's drag lines up (`drag_snap`).
    lined: Vec<(Vec2, Vec2)>,
    /// Where every point of the sketch was when the drag began: one that has moved since is not
    /// lined up with (the drag never chases what it moves).
    rest: Vec<Vec2>,
}

/// Snapping a drag onto other geometry ([`drag_to`]): the drawing's snapping
/// (`vr_sketch_draw::snap`: the sketch's points, its lines' middles, its curves, its origin, and the
/// corners, edges' middles and edges of model faces lying in its plane), by the angle seen from
/// `eye` (the design's units), within `reach`.
#[derive(Clone, Copy)]
pub struct GeometrySnap<'a> {
    pub model: &'a crate::vr_sketch_draw::ModelSnaps,
    pub eye: [f64; 3],
    pub reach: crate::vr_sketch_draw::Reach,
    /// Onto the sketch's origin only (the drag's snap always on there, with no modifier); else
    /// onto everything the drawing's snapping offers.
    pub origin_only: bool,
    /// Snapped onto nothing, the snapping point lines up level or plumb with the sketch's points
    /// that stay where they are, within `reach.curves` of it as seen from `eye` (not with
    /// `origin_only`).
    pub align: bool,
}

impl Drag {
    /// What its snapping point is snapped onto now ([`drag_to`]'s `geometry`).
    pub fn snapped(&self) -> Option<&crate::vr_sketch_draw::Snap> {
        self.snapped.as_ref()
    }

    /// The drag, snapped onto nothing: let go so, it ties nothing ([`drag_end`]).
    pub fn unsnapped(mut self) -> Drag {
        self.snapped = None;
        self.lined.clear();
        self
    }

    /// What a readout says of the drag: where its snapping point is now (the point dragged, a
    /// line's end nearer where the hand took hold) and how far that is from where it was when the
    /// drag began; for another curve, where the hand's hold was asked to go and how far that is
    /// from where it took hold (sketch coordinates, the design's units). And where that is in
    /// the design.
    pub fn readout(&self, app: &SolveApp) -> Option<([f64; 2], [f64; 2], [f64; 3])> {
        let state = crate::open_meshing::session_world(&app.session);
        let ss = state.sketch(self.sketch)?;
        let own = self
            .snap_point
            .as_deref()
            .and_then(|id| ss.sketch.point_index(id))
            .and_then(|i| Some((ss.sketch.point(i)?, *self.rest.get(i)?)));
        let (at, from) = match own {
            Some(pair) => pair,
            None => (self.to?, self.start),
        };
        let world = ss.plane.to_world(at);
        (at.is_finite() && from.is_finite() && world.is_finite()).then(|| ([at.x, at.y], [at.x - from.x, at.y - from.y], point(world)))
    }

    /// What its snapping point is lined up with now, as lines to draw (the design's units): from
    /// each point it lines up with to where it was asked to go.
    pub fn guides(&self, app: &SolveApp) -> Vec<([f64; 3], [f64; 3])> {
        if self.lined.is_empty() {
            return Vec::new();
        }
        let Some(plane) = plane_of(app, self.sketch) else { return Vec::new() };
        self.lined
            .iter()
            .map(|(from, to)| (point(plane.to_world(*from)), point(plane.to_world(*to))))
            .filter(|(a, b)| a.iter().chain(b.iter()).all(|v| v.is_finite()))
            .take(crate::vr_sketch_draw::MAX_GUIDES)
            .collect()
    }
    /// A point (not a curve) is dragged.
    pub fn point(&self) -> bool {
        self.point
    }

    /// Whether what it drags can turn about the grab ([`drag_to`]'s `turn`): a curve, or a point
    /// dragged with the rest of a selection; not a point alone.
    pub fn turns(&self) -> bool {
        self.grab.is_some()
    }

    /// How far it has turned about the grab since the drag began (degrees, counter-clockwise in
    /// the sketch).
    pub fn turned(&self) -> f64 {
        self.turned
    }

    /// Where it was asked to go last (sketch coordinates, the design's units).
    pub fn to(&self) -> Option<[f64; 2]> {
        self.to.map(|q| [q.x, q.y])
    }

    /// How far it was asked to go from where the hand took hold, along the sketch's X and Y (the
    /// design's units).
    pub fn moved(&self) -> Option<[f64; 2]> {
        self.to.map(|q| [q.x - self.start.x, q.y - self.start.y])
    }
}

/// The hand at `hand` (the design's units; its foot on the sketch's plane is what counts) takes
/// hold of `on`, a point or a curve of the open sketch, to drag it: as the mouse takes hold
/// where it presses (`viewport::point_drag_mapping`, `viewport::dragged_with`), so the point (or
/// the curve's point the sphere is on, `on`'s `at`) keeps its way from the hand and nothing jumps.
/// `None` for a dimension's value, or without the sketch.
pub fn drag_start(app: &SolveApp, on: &On, hand: [f64; 3]) -> Option<Drag> {
    let sketch = open(app)?;
    let state = crate::open_meshing::session_world(&app.session);
    let ss = state.sketch(sketch)?;
    let pointer = ss.plane.to_local(vec3(hand));
    if !pointer.is_finite() {
        return None;
    }
    let depth = app.session.undo.len();
    let rest: Vec<Vec2> = ss.sketch.points.iter().map(|p| p.pos).collect();
    match on {
        On::Point { id, .. } => {
            let at = ss.sketch.resolve_point(id).and_then(|i| ss.sketch.point(i))?;
            let grab = (!crate::viewport::dragged_with(app, id).is_empty()).then_some(pointer);
            let (offset, mirrored) = crate::viewport::point_drag_mapping(&ss.sketch, id, at, pointer, &app.session.selection);
            let start = if mirrored { offset - pointer } else { pointer + offset };
            let snap_point = ss.sketch.resolve_point(id).and_then(|i| ss.sketch.points.get(i)).map(|p| p.id.clone());
            Some(Drag {
                sketch,
                id: id.clone(),
                depth,
                grab,
                offset,
                mirrored,
                point: true,
                start,
                to: None,
                turned: 0.0,
                snap_point,
                snapped: None,
                lined: Vec::new(),
                rest,
            })
        }
        On::Curve { id, at, .. } => {
            let curve = ss.sketch.curve_index(id).and_then(|c| ss.sketch.curves.get(c))?;
            // Taken hold where the sphere is on it: it keeps its way from the hand (a circle's
            // radius does not jump to the hand), and turns about that point of it.
            let on_curve = ss.plane.to_local(vec3(*at));
            let offset = if on_curve.is_finite() { on_curve - pointer } else { Vec2::default() };
            let (grab, start) = (Some(pointer), pointer + offset);
            // A line snaps by its end nearer where the hand took hold.
            let snap_point = match curve.kind {
                CurveKind::Line { a, b } => [a, b]
                    .into_iter()
                    .filter_map(|q| Some((ss.sketch.points.get(q)?.id.clone(), ss.sketch.point(q)?.dist(start))))
                    .min_by(|x, y| x.1.total_cmp(&y.1))
                    .map(|(point, _)| point),
                _ => None,
            };
            Some(Drag {
                sketch,
                id: id.clone(),
                depth,
                grab,
                offset,
                mirrored: false,
                point: false,
                start,
                to: None,
                turned: 0.0,
                snap_point,
                snapped: None,
                lined: Vec::new(),
                rest,
            })
        }
        // A body's edge or corner is never dragged.
        On::Dimension { .. } | On::DimensionLine { .. } | On::Glyph { .. } | On::Profile { .. } | On::Model { .. } => None,
    }
}

/// One frame of a drag: the hand at `hand` (the design's units), its foot on the plane the target.
/// Snapped to `snap` millimetres where one is given: a point's target on that grid (the rest of a
/// selection dragged with it moving as far), a curve (and a selection dragged by it) by whole
/// steps from where the hand took hold. `turn`: how far it is to have turned about the grab since
/// the drag began (degrees, counter-clockwise in the sketch); what it has not turned yet goes in
/// the same frame, after the move (`sketch.drag`'s `turn`: as far as the constraints let it, a
/// turn they forbid not made), for what [`Drag::turns`]. One `sketch.drag` frame (`live`: the
/// sketch solves, the model follows when the drag ends), folded into the drag's undo step.
/// `geometry` (the right trigger held): its snapping point ([`Drag::snapped`]) snaps onto other
/// geometry, the move taken there (after the grid), and what it is snapped onto is kept for
/// letting go to tie it ([`drag_end`]); snapped onto nothing it lines up, level or plumb, with the
/// points that stay where they are (`geometry.align`, [`Drag::guides`]). Whether the solver asks
/// for another frame to get further (`retry`).
pub fn drag_to(
    app: &mut SolveApp,
    drag: &mut Drag,
    hand: [f64; 3],
    snap: Option<f64>,
    turn: Option<f64>,
    geometry: Option<GeometrySnap<'_>>,
) -> bool {
    if open(app) != Some(drag.sketch) {
        return false;
    }
    let Some(plane) = plane_of(app, drag.sketch) else { return false };
    let pointer = plane.to_local(vec3(hand));
    if !pointer.is_finite() {
        return false;
    }
    let (offset, mirrored) = (drag.offset, drag.mirrored);
    let mut q = if mirrored { offset - pointer } else { pointer + offset };
    if let Some(step) = snap.filter(|s| s.is_finite() && *s > 0.0) {
        let on_grid = |v: f64| (v / step).round() * step;
        q = if drag.point {
            Vec2::new(on_grid(q.x), on_grid(q.y))
        } else {
            let s = drag.start;
            Vec2::new(s.x + on_grid(q.x - s.x), s.y + on_grid(q.y - s.y))
        };
    }
    let grabbed = drag.grab.map(|grab| if mirrored { offset - grab } else { grab + offset });
    // Onto other geometry: the snapping point where this move takes it, moved onto what it snaps to.
    let found = geometry.and_then(|g| geometry_snap(app, drag, q, grabbed, &g));
    if let Some((target, found)) = &found {
        q += Vec2::new(found.at[0], found.at[1]) - *target;
    }
    drag.snapped = found.map(|(_, found)| found);
    // Snapped onto nothing: into line, level or plumb, with the points that stay where they are.
    drag.lined.clear();
    if drag.snapped.is_none()
        && let Some(g) = geometry.filter(|g| g.align && !g.origin_only)
        && let Some((target, lined)) = lined_up(app, drag, q, grabbed, &g)
    {
        let mut to = target;
        for l in &lined {
            if l.horizontal {
                to.y = l.at.y;
            } else {
                to.x = l.at.x;
            }
        }
        q += to - target;
        drag.lined = lined.iter().map(|l| (l.at, to)).collect();
    }
    let from = grabbed.unwrap_or(q);
    let with = crate::viewport::dragged_with(app, &drag.id);
    let mut params = json!({"entity": drag.id, "with": with, "from": [from.x, from.y], "to": [q.x, q.y], "live": true});
    // What it has still to turn.
    let left = turn.filter(|t| t.is_finite() && drag.turns()).map(|t| t - drag.turned).filter(|d| d.abs() > TURN_STILL);
    if let (Some(left), Some(p)) = (left, params.as_object_mut()) {
        p.insert("turn".into(), json!(left));
    }
    drag.to = Some(q);
    undo_room(app, &mut drag.depth);
    let (at, retry) = match app.session.execute("sketch.drag", &params) {
        Ok(r) => {
            app.session.undo.truncate(drag.depth + 1);
            let retry = r.get("retry").and_then(serde_json::Value::as_bool) == Some(true);
            drag.turned += r.get("turned").and_then(serde_json::Value::as_f64).filter(|t| t.is_finite()).unwrap_or(0.0);
            (r.get("at").and_then(solidcraft_engine::params::vec2).unwrap_or(q), retry)
        }
        Err(_) => (from, false),
    };
    // The grab stays on the geometry: what it could not follow this frame it catches up with on
    // the next, as the mouse's does.
    if drag.grab.is_some() {
        drag.grab = Some(if mirrored { offset - at } else { at - offset });
    }
    retry
}

/// Room in the undo history for the next command of a move that folds its frames into one undo
/// step; called before each such command. `depth` is where the move's own step stands (the
/// history's length when the move began), and the fold is `undo.truncate(depth + 1)` after the
/// command.
///
/// A full history (`MAX_UNDO` steps) drops its oldest step for each one added. Then the fold
/// takes nothing off (the length is what it was), every frame's step stays, and a real older
/// step is lost for each: a drag in a long session left a step a frame (found on the headset,
/// 2026-12-17). So where it is full the oldest step goes here, before the command, and `depth`
/// goes down with it: the command's step is then added without pushing anything out, and the
/// fold takes it off as ever. A move costs the history at most its two oldest steps.
fn undo_room(app: &mut SolveApp, depth: &mut usize) {
    if app.session.undo.len() >= solidcraft_engine::MAX_UNDO {
        app.session.undo.remove(0);
        *depth = depth.saturating_sub(1);
    }
}

/// A turn this small (degrees) still to make is not asked for.
const TURN_STILL: f64 = 1e-6;

/// Where the drag's snapping point goes with the move to `q` (`grabbed`: where the hand holds the
/// geometry now, for a drag that moves by the hand's way), and what it snaps onto there: the
/// drawing's snapping seen from `geometry.eye` (`vr_sketch_draw::snap_except`), passing over the
/// dragged geometry and what moves with it (`drag_snap::moving_points`, as the window's drag
/// snapping does) and the curves using it.
fn geometry_snap(
    app: &SolveApp,
    drag: &Drag,
    q: Vec2,
    grabbed: Option<Vec2>,
    geometry: &GeometrySnap<'_>,
) -> Option<(Vec2, crate::vr_sketch_draw::Snap)> {
    let snapping = drag.snap_point.as_deref()?;
    let state = crate::open_meshing::session_world(&app.session);
    let ss = state.sketch(drag.sketch)?;
    let sk = &ss.sketch;
    let index = sk.point_index(snapping)?;
    let target = match grabbed {
        Some(from) if !drag.point => sk.point(index)? + (q - from),
        _ => q,
    };
    let with = crate::viewport::dragged_with(app, &drag.id);
    let (_, moving) = crate::drag_snap::moving_points(sk, std::iter::once(drag.id.as_str()).chain(with.iter().map(String::as_str)));
    // What moves, and what is there, by id: each target is passed over or not at once.
    let still_points: std::collections::HashSet<&str> =
        sk.points.iter().enumerate().filter(|(i, _)| !moving.contains(i)).map(|(_, p)| p.id.as_str()).collect();
    let still_curves: std::collections::HashSet<&str> =
        sk.curves.iter().filter(|c| !moving.iter().any(|&p| c.kind.uses(p))).map(|c| c.id.as_str()).collect();
    let origin_only = geometry.origin_only;
    let except = |s: &crate::vr_sketch_draw::Snap| match s.id.as_deref() {
        // Onto the origin only: everything else passed over.
        _ if origin_only && s.kind != crate::vr_sketch_draw::SnapKind::Origin => true,
        None => false,
        Some(id) if id.starts_with("vertex:") => false,
        // A crossing of two curves that both stay.
        Some(id) if id.starts_with("x:") => !crossing_curves(id).is_some_and(|(a, b)| still_curves.contains(a) && still_curves.contains(b)),
        Some(id) => match (id.strip_prefix("mid:"), id.strip_prefix("on:").and_then(|rest| rest.rsplit_once(':'))) {
            (Some(line), _) => !still_curves.contains(line),
            (None, Some((curve, _))) => !still_curves.contains(curve),
            (None, None) => !still_points.contains(id),
        },
    };
    let at = point(ss.plane.to_world(target));
    let direction = [0, 1, 2].map(|k| at[k] - geometry.eye[k]);
    let held = drag.snapped.as_ref();
    // What it passes over, named: the dragged geometry and what moves with it.
    let except_key = format!("{}|{}|{}", drag.id, with.join(","), if origin_only { "origin" } else { "all" });
    let found = crate::vr_sketch_draw::snap_except(app, geometry.model, geometry.eye, direction, geometry.reach, held, &except, &except_key)?;
    (found.at.iter().all(|v| v.is_finite()) && target.is_finite()).then_some((target, found))
}

/// What the drag's snapping point lines up with, with the move to `q` (`grabbed` as
/// [`geometry_snap`]'s): where the move takes that point, and the nearest point level with it and
/// the nearest plumb with it (`sketch_tools::line_up`, as the point drawn lines up), each within
/// `geometry.reach.curves` of it as seen from `geometry.eye`. Only the sketch's shown points that
/// the drag does not move and that are where they were when it began.
fn lined_up(
    app: &SolveApp,
    drag: &Drag,
    q: Vec2,
    grabbed: Option<Vec2>,
    geometry: &GeometrySnap<'_>,
) -> Option<(Vec2, Vec<crate::sketch_tools::Lined>)> {
    let snapping = drag.snap_point.as_deref()?;
    let state = crate::open_meshing::session_world(&app.session);
    let ss = state.sketch(drag.sketch)?;
    let sk = &ss.sketch;
    let index = sk.point_index(snapping)?;
    let target = match grabbed {
        Some(from) if !drag.point => sk.point(index)? + (q - from),
        _ => q,
    };
    let eye = vec3(geometry.eye);
    let within = (ss.plane.to_world(target) - eye).len() * geometry.reach.curves.to_radians().tan();
    if !(target.is_finite() && within.is_finite() && within > 0.0) {
        return None;
    }
    let with = crate::viewport::dragged_with(app, &drag.id);
    let (own, moving) = crate::drag_snap::moving_points(sk, std::iter::once(drag.id.as_str()).chain(with.iter().map(String::as_str)));
    let visible = solidcraft_engine::view::SketchPointVisibility::new(sk);
    let stays = |i: usize, at: Vec2| drag.rest.len() != sk.points.len() || drag.rest.get(i).is_some_and(|was| was.dist(at) <= 1e-9 * (1.0 + at.len()));
    let still: Vec<(Option<String>, Vec2)> = sk
        .points
        .iter()
        .enumerate()
        .filter(|(i, p)| !own.contains(i) && !moving.contains(i) && visible.takes(p) && p.pos.is_finite() && stays(*i, p.pos))
        .map(|(_, p)| (Some(p.id.clone()), p.pos))
        .collect();
    let (level, plumb) = crate::sketch_tools::line_up(&still, target, within);
    let lined: Vec<crate::sketch_tools::Lined> = level.into_iter().chain(plumb).collect();
    (!lined.is_empty()).then_some((target, lined))
}

/// The two curves of a crossing's point argument (`x:<curve>+<curve>:x,y`).
fn crossing_curves(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix("x:")?.rsplit_once(':')?.0.split_once('+')
}

/// What letting go of a drag snapped onto `snap` ties its snapping `point` with (as the window's
/// drag snapping ties it, `drag_snap::release`): a sketch point or the sketch's origin point,
/// Coincident; a line's middle, Midpoint; a curve, Coincident (the point on it); a model face's
/// corner, Coincident with it, and its edge, Coincident (on it), and its straight edge's middle,
/// Midpoint, the body's geometry as its reference, which the command projects (#6348). None for a
/// round edge's centre or an origin that is no point of the sketch: snapped there, nothing ties.
fn tie(point: &str, snap: &crate::vr_sketch_draw::Snap) -> Option<serde_json::Value> {
    use crate::vr_sketch_draw::SnapKind;
    let world = snap.world;
    let (command, params) = match (snap.kind, snap.id.as_deref()) {
        (_, Some(id)) if id.starts_with("vertex:") => {
            let at: Vec<f64> = id.strip_prefix("vertex:")?.split(',').map(|v| v.trim().parse::<f64>().ok()).collect::<Option<_>>()?;
            ("sketch.constraint.coincident", json!({"a": point, "b": {"vertex": at}}))
        }
        (_, Some(id)) if id.starts_with("mid:") => ("sketch.constraint.midpoint", json!({"point": point, "line": id.strip_prefix("mid:")?})),
        // A crossing: on its first curve here, on its second after ([`drag_end`]).
        (_, Some(id)) if id.starts_with("x:") => ("sketch.constraint.coincident", json!({"a": point, "b": crossing_curves(id)?.0})),
        (_, Some(id)) if id.starts_with("on:") => {
            let (curve, _) = id.strip_prefix("on:")?.rsplit_once(':')?;
            ("sketch.constraint.coincident", json!({"a": point, "b": curve}))
        }
        (_, Some(id)) => ("sketch.constraint.coincident", json!({"a": point, "b": id})),
        (SnapKind::EdgeMiddle, None) => ("sketch.constraint.midpoint", json!({"point": point, "line": {"edge": world}})),
        (SnapKind::Edge, None) => ("sketch.constraint.coincident", json!({"a": point, "b": {"edge": world}})),
        (_, None) => return None,
    };
    Some(json!({"command": command, "params": params}))
}

/// The drag is let go: the model follows the sketch (`sketch.drag_end`), in the drag's one undo
/// step. Snapped onto other geometry ([`drag_to`]'s `geometry`), its snapping point is tied to it
/// in the same step ([`tie`]), as the window's drag ties what it is let go on (`sketch.drag_end`'s
/// `constraint`). Why a tie was refused (one that over-constrains the sketch is not kept: the move
/// stays).
pub fn drag_end(app: &mut SolveApp, drag: Drag) -> Option<String> {
    if open(app) != Some(drag.sketch) {
        return None;
    }
    let constraint = drag.snap_point.as_deref().zip(drag.snapped.as_ref()).and_then(|(point, snap)| tie(point, snap));
    let mut depth = drag.depth;
    undo_room(app, &mut depth);
    let ended = app.session.execute("sketch.drag_end", &json!({ "constraint": constraint }));
    // Let go on a crossing: on its second curve too, in the same step (one that over-constrains
    // the sketch is not kept).
    if let Some((point, (_, second))) =
        drag.snap_point.as_deref().zip(drag.snapped.as_ref().and_then(|s| s.id.as_deref()).and_then(crossing_curves)).filter(|_| ended.is_ok())
    {
        undo_room(app, &mut depth);
        let _ = app.session.execute("sketch.constraint.coincident", &json!({"a": point, "b": second, "if_redundant": "refuse"}));
    }
    app.session.undo.truncate(depth + 1);
    match ended {
        Ok(r) => r.get("constraint").and_then(|c| c.get("error")).and_then(serde_json::Value::as_str).map(str::to_owned),
        Err(e) => Some(e.to_string()),
    }
}

/// A dimension being moved by the hand where it is drawn, as the window drags a dimension's text
/// or lines (`dim_view::drag_to`): its text's place (the constraint's own, which its lines follow,
/// `sketch.dimension_text`) goes by the hand's way on the plane, one undo step for the whole move.
#[derive(Clone, Debug, PartialEq)]
pub struct Placing {
    sketch: u64,
    id: String,
    depth: usize,
    /// Where its text was (sketch coordinates) and the hand's foot on the plane when it took hold.
    from: Vec2,
    hand: Vec2,
}

impl Placing {
    /// The dimension's constraint.
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// The hand at `hand` (the design's units) takes hold of the lines of dimension `id`, whose text
/// stands at `text` (the design's units, as [`dimensions`] lays it out), to move where it is drawn.
pub fn place_dimension(app: &SolveApp, id: &str, text: [f64; 3], hand: [f64; 3]) -> Option<Placing> {
    let sketch = open(app)?;
    let plane = plane_of(app, sketch)?;
    let (from, foot) = (plane.to_local(vec3(text)), plane.to_local(vec3(hand)));
    (from.is_finite() && foot.is_finite()).then(|| Placing { sketch, id: id.to_string(), depth: app.session.undo.len(), from, hand: foot })
}

/// One frame of moving a dimension: its text (and so its lines) by the hand's way on the plane
/// since it took hold, in whole steps of `snap` where one is given, as the window's drag does it
/// (`sketch.dimension_text`, folded into the move's undo step). Whether it moved.
pub fn place_to(app: &mut SolveApp, placing: &mut Placing, hand: [f64; 3], snap: Option<f64>) -> bool {
    if open(app) != Some(placing.sketch) {
        return false;
    }
    let Some(plane) = plane_of(app, placing.sketch) else { return false };
    let foot = plane.to_local(vec3(hand));
    if !foot.is_finite() {
        return false;
    }
    let mut by = foot - placing.hand;
    if let Some(step) = snap.filter(|s| s.is_finite() && *s > 0.0) {
        by = Vec2::new((by.x / step).round() * step, (by.y / step).round() * step);
    }
    let at = placing.from + by;
    undo_room(app, &mut placing.depth);
    let moved = app.session.execute("sketch.dimension_text", &json!({"dimension": placing.id, "at": [at.x, at.y]})).is_ok();
    app.session.undo.truncate(placing.depth + 1);
    moved
}

/// Why a dimension's value is not changed by the hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A driven dimension only measures: it has no value of its own.
    Driven,
    /// Its value is a parameter or a formula: typed, never moved.
    Formula,
    /// It is not a dimension of the open sketch.
    Gone,
}

impl Refused {
    /// What the hand is told (a catalogue entry).
    pub fn words(self) -> &'static str {
        match self {
            Refused::Driven => "vr.sketch_driven",
            Refused::Formula => "vr.scrub_formula",
            Refused::Gone => "vr.sketch_dimension_gone",
        }
    }
}

/// How a dimension's value follows the hand that holds its number: by the hand's way along `axis`
/// (the design's directions, length 1, in the sketch's plane), `per` of the design's units of it
/// for one unit of the value, so what the value moves follows the hand; and whether it `flips`
/// (gone below zero, what it measures goes over to the other side of what it is measured from,
/// as a negative value typed into it does, `Sketch::flip_for_negative_dimension`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueAxis {
    pub axis: [f64; 3],
    pub per: f64,
    pub flips: bool,
}

/// The way dimension `id`'s value follows the hand ([`ValueAxis`]), its text standing at `text`
/// (the design's units, as [`dimensions`] lays it out), its value in `unit` and the hand at `hand`
/// (the design's units) when it took hold:
///
/// - a linear one (a distance, a length, across or along an axis) along its dimension line, the
///   way its value grows being the way the end it moves goes ([`moving_end`]: a dry run of the
///   value grown by `probe` of itself, solved as typing it would solve it, on a copy, so nothing
///   lands in the design or its undo): where both ends move, the one nearer the hand; where that
///   cannot be told, nothing moves or the dry run fails, from its first attachment toward its
///   second growing (the second moving, as `flip_for_negative_dimension` moves it); one a
///   negative value flips (a distance between points, from a point to a line, a linear diameter,
///   where a side can move) goes on through zero to the other side; a length stops at zero;
/// - a radius or a diameter along its radial line toward its text, outward growing (a diameter
///   twice as fast, both sides moving), stopping at zero;
/// - an angle along its arc's tangent at its text, the way the ray it turns goes growing (the
///   same dry run; else the way its sweep runs);
/// - an ellipse's half axis along it toward its text.
///
/// `None` for an arc's length, which follows the hand up and down as before.
pub fn value_axis(app: &SolveApp, id: &str, text: [f64; 3], unit: Unit, hand: [f64; 3], probe: f64) -> Option<ValueAxis> {
    let sketch = open(app)?;
    let state = crate::open_meshing::session_world(&app.session);
    let ss = state.sketch(sketch)?;
    let (sk, plane) = (&ss.sketch, ss.plane);
    let c = sk.constraints.iter().find(|c| c.id == id)?;
    let half_axes = app.preferences.ellipse_axes;
    let frame = crate::dim_view::shown_frame(half_axes, sk, &c.kind, c.text)?;
    let text = plane.to_local(vec3(text));
    let world = |v: Vec2| point(plane.to_world(v) - plane.to_world(Vec2::ZERO));
    let length = match unit {
        Unit::Length { mm } => mm,
        Unit::Angle { .. } => 1.0,
    };
    let hand = plane.to_local(vec3(hand));
    let (along, per, flips) = match frame {
        DimFrame::Linear { p0, p1, dir } => {
            let along = if (p1 - p0).dot(dir) < 0.0 { dir * -1.0 } else { dir };
            let magnitude = c.kind.value().unwrap_or(0.0).abs().max(1e-6);
            let flips = sk.clone().flip_for_negative_dimension(&c.kind, magnitude);
            let (way, rate) = moving_end(half_axes, sk, id, &frame, along, hand, probe).unwrap_or((1.0, 1.0));
            (along * way, length * rate, flips)
        }
        DimFrame::Radial { center, diameter, .. } => ((text - center).normalized()?, if diameter { length * 0.5 } else { length }, false),
        DimFrame::HalfAxis { center, dir, .. } => (if (text - center).dot(dir) < 0.0 { dir * -1.0 } else { dir }, length, false),
        DimFrame::Angular { vertex, sweep, .. } => {
            let t = text - vertex;
            let r = t.len();
            let tangent = Vec2::new(-t.y, t.x).normalized()?;
            let degrees = match unit {
                Unit::Angle { degrees } => degrees,
                Unit::Length { .. } => 1.0,
            };
            let along = if sweep < 0.0 { tangent * -1.0 } else { tangent };
            let (way, rate) = moving_end(half_axes, sk, id, &frame, along, hand, probe).unwrap_or((1.0, 1.0));
            (along * way, r * degrees.to_radians() * rate, false)
        }
        DimFrame::ArcLength { .. } => return None,
    };
    let axis = world(along);
    (axis.iter().all(|v| v.is_finite()) && per.is_finite() && per > 0.0).then_some(ValueAxis { axis, per, flips })
}

/// An end moves with its value when it carries at least this share of the value's change.
const END_MOVES: f64 = 0.25;
/// One end is the one that moves when it goes this many times as far as the other.
const END_LEADS: f64 = 2.0;
/// The hand is nearer one end when its distances to the two differ by this share of the
/// dimension's span, else which end it is nearer cannot be told.
const END_NEARER: f64 = 0.1;

/// Where a dimension's two ends went from frame `from` to frame `to`: a linear one's attachments
/// along `along` (the way from the first toward the second), an angle's two rays turned about its
/// vertex (radians, counter-clockwise); and how far the hand at `hand` (sketch coordinates) is
/// from each in `from`, and the span between them, in the same measure.
fn ends_moved(from: &DimFrame, to: &DimFrame, along: Vec2, hand: Vec2) -> Option<([f64; 2], [f64; 2], f64)> {
    let turn = |a: Vec2, b: Vec2| a.cross(b).atan2(a.dot(b));
    match (*from, *to) {
        (DimFrame::Linear { p0, p1, .. }, DimFrame::Linear { p0: q0, p1: q1, .. }) => Some((
            [(q0 - p0).dot(along), (q1 - p1).dot(along)],
            [(hand - p0).dot(along).abs(), (hand - p1).dot(along).abs()],
            (p1 - p0).dot(along).abs(),
        )),
        (DimFrame::Angular { vertex, d0, sweep }, DimFrame::Angular { d0: e0, sweep: turned, .. }) => {
            let (d1, e1) = (Vec2::from_angle(d0.angle() + sweep), Vec2::from_angle(e0.angle() + turned));
            let h = hand - vertex;
            Some(([turn(d0, e0), turn(d1, e1)], [turn(d0, h).abs(), turn(d1, h).abs()], sweep.abs()))
        }
        _ => None,
    }
}

/// How dimension `id`'s value moves what it measures (a linear one's attachments, an angle's
/// rays), measured, not assumed: on a copy of `sk`, its value grown by `probe` of itself (at least
/// a thousandth of a unit) and solved as a value typed into it is (`solve_after_edit`, continued
/// from the values the copy is solved for), where its ends stand before (`frame`) and after
/// ([`ends_moved`]). The end that moves (where both do, the one nearer the hand) gives the way
/// along `along` (from the first end toward the second, or the way its sweep runs) the value grows
/// (1 or -1), and its share of the value's change. `None` (the first-to-second rule stands) when
/// the dry run fails, neither end moves or both do and the hand is as near one as the other.
fn moving_end(half_axes: bool, sk: &Sketch, id: &str, frame: &DimFrame, along: Vec2, hand: Vec2, probe: f64) -> Option<(f64, f64)> {
    let value = sk.constraints.iter().find(|c| c.id == id)?.kind.value()?;
    let by = (value.abs() * probe).max(1e-3);
    let mut dry = sk.clone();
    let old = dry.driving_values();
    dry.constraints.iter_mut().find(|c| c.id == id)?.kind.set_value(if value < 0.0 { value - by } else { value + by });
    let solved = solidcraft_engine::sketch::solve_after_edit_with_analysis(&mut dry, &old, None, solidcraft_engine::sketch::Analysis::StatusOnly);
    if !solved.ok() {
        return None;
    }
    let c = dry.constraints.iter().find(|c| c.id == id)?;
    let after = crate::dim_view::shown_frame(half_axes, &dry, &c.kind, c.text)?;
    let ([m0, m1], [d0, d1], span) = ends_moved(frame, &after, along, hand)?;
    // Each end's share of the change: the span grows by the one less the other.
    let grew = m1 - m0;
    if !(grew.is_finite() && grew.abs() > 1e-12) {
        return None;
    }
    let (n0, n1) = (m0 / grew, m1 / grew);
    let moving = match (n0.abs() >= END_MOVES, n1.abs() >= END_MOVES) {
        (false, false) => return None,
        (true, false) => n0,
        (false, true) => n1,
        (true, true) if n0.abs() >= n1.abs() * END_LEADS => n0,
        (true, true) if n1.abs() >= n0.abs() * END_LEADS => n1,
        (true, true) => {
            if !(d0 - d1).is_finite() || (d0 - d1).abs() <= span * END_NEARER {
                return None;
            }
            if d0 < d1 { n0 } else { n1 }
        }
    };
    (moving.is_finite() && moving != 0.0).then(|| (moving.signum(), moving.abs()))
}

/// A dimension's value to change by hand: its parameter, its number as typed (its unit and
/// decimal mark as written) and how big its unit is.
#[derive(Clone, Debug, PartialEq)]
pub struct Number {
    pub param: String,
    pub literal: Literal,
    pub unit: Unit,
}

/// The value of the open sketch's dimension `constraint`, to change by hand; refused for a driven
/// one and for one whose value is a parameter or a formula.
pub fn number(app: &SolveApp, constraint: &str) -> Result<Number, Refused> {
    let sketch = open(app).ok_or(Refused::Gone)?;
    let sk = app.session.doc.sketch(sketch).map_err(|_| Refused::Gone)?;
    let c = sk.constraints.iter().find(|c| c.id == constraint).ok_or(Refused::Gone)?;
    let param = c.param.clone().filter(|_| !c.driven).ok_or(Refused::Driven)?;
    let kind = if c.kind.is_angle() { ValueKind::Angle } else { ValueKind::Length };
    let expr = app.session.doc.param(&param).map(|p| p.expr.clone()).ok_or(Refused::Gone)?;
    let (literal, unit) = number_of(&app.session.doc, &expr, kind);
    Ok(Number { param, literal: literal.ok_or(Refused::Formula)?, unit })
}

/// Whether the open sketch's dimension `constraint` is an angle; `None` where there is no such
/// dimension with a value to set (a driven one shows what it measures).
pub fn dimension_is_angle(app: &SolveApp, constraint: &str) -> Option<bool> {
    let sk = app.session.doc.sketch(open(app)?).ok()?;
    let c = sk.constraints.iter().find(|c| c.id == constraint)?;
    c.param.as_ref().filter(|_| !c.driven).map(|_| c.kind.is_angle())
}

/// The one dimension of the open sketch that is selected (its constraint's id): `None` with none
/// selected, or more than one.
pub fn selected_dimension(app: &SolveApp) -> Option<String> {
    let sk = app.session.doc.sketch(open(app)?).ok()?;
    let mut found = app.session.selection.iter().filter_map(|item| match item {
        Sel::SketchConstraint { id } => sk.constraints.iter().find(|c| c.id == *id && c.param.is_some()).map(|c| c.id.clone()),
        _ => None,
    });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// The open sketch's curves that are selected, by their ids, in the order they were selected
/// (whatever else is selected with them).
pub fn selected_curves(app: &SolveApp) -> Vec<String> {
    let Some(sketch) = open(app) else { return Vec::new() };
    let mut found: Vec<String> = Vec::new();
    for item in &app.session.selection {
        if let Sel::SketchCurve { id, sketch: owner } = item
            && owner.is_none_or(|o| o == sketch)
            && !found.contains(id)
        {
            found.push(id.clone());
        }
    }
    found
}

/// The driving dimension of the open sketch that sizes its curve `curve` by itself, by its
/// constraint's id: a line's length (its length's dimension, or the distance between its two
/// ends), a circle's or an arc's radius or diameter.
pub fn dimension_of_curve(app: &SolveApp, curve: &str) -> Option<String> {
    let sk = app.session.doc.sketch(open(app)?).ok()?;
    let i = sk.curves.iter().position(|c| c.id == curve)?;
    let ends = match &sk.curves.get(i)?.kind {
        CurveKind::Line { a, b } => Some((*a, *b)),
        _ => None,
    };
    let sizes = |kind: &ConstraintKind| match kind {
        ConstraintKind::Length { l, .. } => *l == i,
        ConstraintKind::Distance { p, q, .. } => ends.is_some_and(|(a, b)| (*p, *q) == (a, b) || (*p, *q) == (b, a)),
        ConstraintKind::Radius { c, .. } | ConstraintKind::Diameter { c, .. } => *c == i,
        _ => false,
    };
    sk.constraints.iter().find(|c| c.param.is_some() && !c.driven && sizes(&c.kind)).map(|c| c.id.clone())
}

/// The driving angle dimension between the open sketch's lines `a` and `b` (either way round), by
/// its constraint's id.
pub fn angle_between(app: &SolveApp, a: &str, b: &str) -> Option<String> {
    let sk = app.session.doc.sketch(open(app)?).ok()?;
    let i = sk.curves.iter().position(|c| c.id == a)?;
    let j = sk.curves.iter().position(|c| c.id == b)?;
    let between = |kind: &ConstraintKind| match kind {
        ConstraintKind::Angle { a, b, .. } => (*a, *b) == (i, j) || (*a, *b) == (j, i),
        _ => false,
    };
    sk.constraints.iter().find(|c| c.param.is_some() && !c.driven && between(&c.kind)).map(|c| c.id.clone())
}

/// A new driving dimension on `entities` of the open sketch (one curve, or two: whatever
/// `sketch.dimension` measures of them) at the value `text` (as typed: "33 mm", "25 deg"), as
/// the Dimension tool places a typed one, one undo step. `angle`: an angle is meant (else a
/// length); where what they measure is the other kind, or the sketch cannot take the value,
/// the design stays as it was and why is said. Its constraint's id.
pub fn dimension_at(app: &mut SolveApp, entities: &[serde_json::Value], text: &str, angle: bool) -> Result<String, String> {
    let sketch = open(app).ok_or_else(|| solidcraft_ui_text::tr("vr.sketch_dimension_gone").to_string())?;
    let mark = checkpoint(app)?;
    let made = apply(app, sketch, entities, false, Some(text)).and_then(|(constraint, _)| match dimension_is_angle(app, &constraint) {
        Some(is) if is == angle => Ok(constraint),
        Some(true) => Err(solidcraft_ui_text::tr("vr.spoken_wants_angle").to_string()),
        _ => Err(solidcraft_ui_text::tr("vr.spoken_wants_length").to_string()),
    });
    match made {
        Ok(constraint) => {
            forget(app, mark);
            Ok(constraint)
        }
        Err(why) => {
            let mark = again(app, mark)?;
            forget(app, mark);
            Err(why)
        }
    }
}

/// The open sketch's dimension `constraint` given the value `text` (as typed into it: "33 mm",
/// "45"), through `parameters.change`, one undo step, and the sketch solves at it. What refused
/// it, as the hand is told.
pub fn type_value(app: &mut SolveApp, constraint: &str, text: &str) -> Result<(), String> {
    let gone = || solidcraft_ui_text::tr(Refused::Gone.words()).to_string();
    let param = {
        let sk = app.session.doc.sketch(open(app).ok_or_else(gone)?).map_err(|_| gone())?;
        let c = sk.constraints.iter().find(|c| c.id == constraint).ok_or_else(gone)?;
        c.param.clone().filter(|_| !c.driven).ok_or_else(|| solidcraft_ui_text::tr(Refused::Driven.words()).to_string())?
    };
    app.run("parameters.change", json!({"name": param, "expression": text})).map(|_| ()).map_err(|e| crate::friendly_error("parameters.change", &e))
}

/// What a `kind` of value written `text` holds as typed, and how big its unit is: a plain number
/// with its unit as written (a bare length in the design's unit, a bare angle in degrees), or no
/// number for a parameter, a formula or a number in a unit of another kind. As a handle on the
/// model reads its field (`vr_handles`).
fn number_of(doc: &Document, text: &str, kind: ValueKind) -> (Option<Literal>, Unit) {
    let design = crate::length_input::unit(doc);
    let bare = match kind {
        ValueKind::Angle => Unit::Angle { degrees: 1.0 },
        _ => Unit::Length { mm: unit_info(design).map_or(1.0, |(_, mm)| mm) },
    };
    let Some(literal) = crate::ui_kit::literal(&crate::params_dialog::DocExpressions, text) else { return (None, bare) };
    match (unit_info(literal.unit.trim()), kind) {
        (Some((ValueKind::Unitless, _)), _) => (Some(literal), bare),
        (Some((ValueKind::Length, mm)), ValueKind::Length) => (Some(literal), Unit::Length { mm }),
        (Some((ValueKind::Angle, radians)), ValueKind::Angle) => (Some(literal), Unit::Angle { degrees: radians.to_degrees() }),
        _ => (None, bare),
    }
}

/// How many millimetres the design's length unit is.
pub fn unit_mm(app: &SolveApp) -> f64 {
    unit_info(crate::length_input::unit(&app.session.doc)).map_or(1.0, |(_, mm)| mm).max(1e-9)
}

/// A hand changed dimension parameter `param` to `value` (its own unit), kept to `precision`: it
/// takes the value as text, as typing it would (`literal`'s unit and decimal mark kept), through
/// `parameters.change`, and the sketch solves at it. Every write since the change began (the undo
/// history `depth` long then, which follows the history where it is full: [`undo_room`]) is one
/// undo step. Whether the design took it.
pub fn write(app: &mut SolveApp, param: &str, value: f64, precision: f64, literal: &Literal, depth: &mut usize) -> bool {
    if !value.is_finite() || open(app).is_none() {
        return false;
    }
    let text = crate::ui_kit::scrub_text(value, precision, literal);
    undo_room(app, depth);
    let done = app.session.execute("parameters.change", &json!({"name": param, "expression": text})).is_ok();
    if done {
        app.session.undo.truncate(*depth + 1);
    }
    done
}

/// A new dimension being placed with the hand, as the Dimension tool places one: in the design
/// at the value it shows, so the sketch is solved at it; until it is kept ([`accept_draft`]) the
/// design can go back to before it ([`cancel_draft`]).
#[derive(Clone, Debug)]
pub struct Draft {
    /// What it measures, as `sketch.dimension` takes them.
    pub entities: Vec<serde_json::Value>,
    sketch: u64,
    /// The design before it (`edit.checkpoint`).
    checkpoint: u64,
    /// The design as it last left it: another one means something else changed it.
    doc: Arc<Document>,
    /// Its constraint's id.
    pub constraint: String,
    /// Its parameter; `None` for a driven one (a dimension the sketch could not take as a driving
    /// one only measures, as the window places it).
    pub param: Option<String>,
    /// The value that was written last and taken (`None`: what it measured when placed).
    good: Option<String>,
    /// Where the hand picked to place it ([`place_draft`]), relative to what it measures (as the
    /// constraint keeps a text, `encode_text`), and its least distance off it: placed by it again
    /// when its value is placed again.
    text: Option<(Vec2, f64)>,
}

impl Draft {
    /// Whether the design is still as the draft left it: nothing else changed it, and its sketch
    /// is still the open one.
    pub fn current(&self, app: &SolveApp) -> bool {
        Arc::ptr_eq(&self.doc, &app.session.doc) && open(app) == Some(self.sketch)
    }
}

/// A checkpoint of the design as it is now (`edit.checkpoint`).
fn checkpoint(app: &mut SolveApp) -> Result<u64, String> {
    let made = app.session.execute("edit.checkpoint", &json!({})).map_err(|e| e.to_string())?;
    made.get("checkpoint").and_then(serde_json::Value::as_u64).ok_or_else(|| "no checkpoint".to_string())
}

/// The design back at `checkpoint` exactly (its undo history too), and a new checkpoint of it.
fn again(app: &mut SolveApp, checkpoint_id: u64) -> Result<u64, String> {
    app.session.execute("edit.restore_checkpoint", &json!({"checkpoint": checkpoint_id})).map_err(|e| e.to_string())?;
    checkpoint(app)
}

/// `checkpoint` is forgotten: the design stays as it is.
fn forget(app: &mut SolveApp, checkpoint_id: u64) {
    let _ = app.session.execute("edit.restore_checkpoint", &json!({"checkpoint": checkpoint_id, "forget": true}));
}

/// `sketch.dimension` on `entities` of `sketch` with the parameters the window's Dimension tool
/// gives it (`dim_view`: the ellipse preference; with a value, the first dimension scaling the
/// sketch as the Sketch preferences say), `driven` for one that only measures. The solve must
/// meet it. Its constraint's id and its parameter.
fn apply(
    app: &mut SolveApp,
    sketch: u64,
    entities: &[serde_json::Value],
    driven: bool,
    value: Option<&str>,
) -> Result<(String, Option<String>), String> {
    let before: Vec<String> = app.session.doc.sketch(sketch).map(|sk| sk.constraints.iter().map(|c| c.id.clone()).collect()).unwrap_or_default();
    let mut params = json!({"entities": entities});
    match value {
        Some(value) => {
            params["value"] = json!(value);
            params["scale_sketch"] = json!(app.preferences.first_dimension_scales);
            params["scale_about_origin"] = json!(app.preferences.first_dimension_scales_about_origin);
        }
        None => params["driven"] = json!(driven),
    }
    if !app.preferences.ellipse_axes {
        params["half_axes"] = json!(false);
    }
    let result = app.session.execute("sketch.dimension", &params).map_err(|e| crate::friendly_error("sketch.dimension", &e.to_string()))?;
    let state = crate::open_meshing::session_world(&app.session);
    if !state.sketch(sketch).is_some_and(|ss| ss.report.ok()) {
        return Err(solidcraft_ui_text::tr("vr.sketch_dimension_conflicts").to_string());
    }
    let param = result.get("param").and_then(serde_json::Value::as_str).filter(|p| !p.is_empty()).map(str::to_owned);
    let sk = app.session.doc.sketch(sketch).map_err(|e| e.to_string())?;
    let found = sk.constraints.iter().find(|c| match &param {
        Some(param) => c.param.as_deref() == Some(param.as_str()),
        None => c.driven && !before.contains(&c.id),
    });
    let found = found.ok_or_else(|| solidcraft_ui_text::tr("vr.sketch_dimension_gone").to_string())?;
    // A typed value is checked as the window checks one (`dim_view`): a length no less than zero,
    // more than zero where nothing but a distance may be zero.
    if value.is_some()
        && !found.kind.is_angle()
        && let Some(v) = found.kind.value()
    {
        let zero = matches!(
            found.kind,
            ConstraintKind::Distance { .. }
                | ConstraintKind::DistanceX { .. }
                | ConstraintKind::DistanceY { .. }
                | ConstraintKind::PointLineDistance { .. }
        );
        if !v.is_finite() || v < 0.0 || (!zero && v <= 0.0) {
            return Err(solidcraft_ui_text::tr("vr.sketch_dimension_positive").to_string());
        }
    }
    Ok((found.id.clone(), param))
}

/// Place a new dimension on `entities` of the open sketch (one curve, or two entities: whatever
/// `sketch.dimension` measures of them), at what they measure now, as the Dimension tool places
/// one: a driving one, or where the sketch cannot take that a driven one; the first refusal is the
/// one said. The design keeps it until [`cancel_draft`] or [`accept_draft`].
pub fn begin_draft(app: &mut SolveApp, entities: Vec<serde_json::Value>) -> Result<Draft, String> {
    let sketch = open(app).ok_or_else(|| solidcraft_ui_text::tr("vr.sketch_dimension_gone").to_string())?;
    if entities.is_empty() || entities.len() > 2 {
        let tool = solidcraft_ui_text::tr("vr.sketch_dimension").to_string();
        return Err(solidcraft_ui_text::format("vr.sketch_dimension_next", &[("tool", &tool)]));
    }
    let mut mark = checkpoint(app)?;
    let mut first = None;
    for driven in [false, true] {
        match apply(app, sketch, &entities, driven, None) {
            Ok((constraint, param)) => {
                let doc = app.session.doc.clone();
                return Ok(Draft { entities, sketch, checkpoint: mark, doc, constraint, param, good: None, text: None });
            }
            Err(error) => {
                first.get_or_insert(error);
                mark = again(app, mark)?;
            }
        }
    }
    forget(app, mark);
    Err(first.unwrap_or_default())
}

/// The draft at `value` (its parameter's unit, as typed): placed again at that value as the
/// Dimension tool places a typed one (the first dimension of a sketch scales it, as the Sketch
/// preferences say). A value the sketch cannot take leaves it at the last one it took, and says
/// why.
pub fn set_draft_value(app: &mut SolveApp, draft: &mut Draft, value: &str) -> Result<(), String> {
    if draft.param.is_none() {
        return Err(solidcraft_ui_text::tr(Refused::Driven.words()).to_string());
    }
    if !draft.current(app) {
        return Err(solidcraft_ui_text::tr("vr.sketch_dimension_gone").to_string());
    }
    draft.checkpoint = again(app, draft.checkpoint)?;
    let result = match apply(app, draft.sketch, &draft.entities, false, Some(value)) {
        Ok(placed) => {
            draft.good = Some(value.to_string());
            Ok(placed)
        }
        Err(error) => {
            draft.checkpoint = again(app, draft.checkpoint)?;
            let good = draft.good.clone();
            apply(app, draft.sketch, &draft.entities, false, good.as_deref())?;
            Err(error)
        }
    };
    let placed = result.map(|placed| (draft.constraint, draft.param) = (placed.0, placed.1));
    // Placed again, it stands as far out as the hand put it, its number at the middle again.
    if let Some((picked, least)) = draft.text {
        put_text(app, draft, picked, least);
    }
    draft.doc = app.session.doc.clone();
    placed
}

/// The draft's dimension placed by where the hand picked (`at`, the design's units; its foot on
/// the sketch's plane): that decides how far out its line or arc stands, its number staying at
/// its middle as an unplaced one's does ([`put_text`]), in the draft's own undo step. Kept at
/// least `least` (the design's units) off what it measures so its line never lies on the
/// geometry. Placement only: what it measures and its value stay. Whether it moved.
pub fn place_draft(app: &mut SolveApp, draft: &mut Draft, at: [f64; 3], least: f64) -> bool {
    use solidcraft_engine::sketch::{dim_frame, encode_text};
    if !draft.current(app) {
        return false;
    }
    let picked = {
        let state = crate::open_meshing::session_world(&app.session);
        let Some(ss) = state.sketch(draft.sketch) else { return false };
        let Some(frame) = ss.sketch.constraints.iter().find(|c| c.id == draft.constraint).and_then(|c| dim_frame(&ss.sketch, &c.kind)) else {
            return false;
        };
        let foot = ss.plane.to_local(vec3(at));
        if !foot.is_finite() {
            return false;
        }
        encode_text(&frame, foot)
    };
    if !picked.is_finite() {
        return false;
    }
    let least = if least.is_finite() { least.max(0.0) } else { 0.0 };
    draft.text = Some((picked, least));
    let moved = put_text(app, draft, picked, least);
    draft.doc = app.session.doc.clone();
    moved
}

/// The draft's text put by the pick `picked` (relative to what it measures, as the constraint
/// keeps a text) with what it measures as it is now, folded into the draft's undo step: from the
/// pick only how far out it stands, its number at the middle (a length's again for a new value):
/// - a linear one: its dimension line through the pick (as far across, on its side), the number
///   midway between its extension lines;
/// - a radius or a diameter: its leader the way the pick lies from the centre, the number as far
///   out as the pick;
/// - an arc length: its arc as far out as the pick, the number at the arc's middle;
/// - an angle: its arc as far from the vertex as the pick, in the sector the pick is in (the one
///   across the vertex for an angle between two lines), the number halfway round it.
///
/// At least `least` off what it measures: a line across from it, an arc or a number off the
/// circle, an arc from the vertex. Whether it moved.
fn put_text(app: &mut SolveApp, draft: &Draft, picked: Vec2, least: f64) -> bool {
    use solidcraft_engine::sketch::{dim_frame, dim_frame_at};
    let diagonal = Vec2::new(std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2);
    let off = |r: f64, radius: f64| if (r - radius).abs() < least { radius + least } else { r };
    let at = {
        let state = crate::open_meshing::session_world(&app.session);
        let Some(ss) = state.sketch(draft.sketch) else { return false };
        let Some(c) = ss.sketch.constraints.iter().find(|c| c.id == draft.constraint) else { return false };
        let Some(frame) = dim_frame(&ss.sketch, &c.kind) else { return false };
        match frame {
            DimFrame::Linear { p0, p1, dir } => {
                let across = if picked.y.abs() < least { if picked.y < 0.0 { -least } else { least } } else { picked.y };
                (p0 + p1) * 0.5 + dir.perp() * across
            }
            DimFrame::Radial { center, radius, .. } => center + picked.normalized().unwrap_or(diagonal) * off(picked.len(), radius),
            DimFrame::ArcLength { center, radius, start, sweep } => center + Vec2::from_angle(start + sweep * 0.5) * off(picked.len(), radius),
            DimFrame::Angular { .. } => match dim_frame_at(&ss.sketch, &c.kind, Some(picked)) {
                Some(DimFrame::Angular { vertex, d0, sweep }) => vertex + Vec2::from_angle(d0.angle() + sweep * 0.5) * picked.len().max(least),
                _ => return false,
            },
            DimFrame::HalfAxis { center, .. } => center + picked,
        }
    };
    if !at.is_finite() {
        return false;
    }
    let mut depth = app.session.undo.len();
    undo_room(app, &mut depth);
    let moved = app.session.execute("sketch.dimension_text", &json!({"dimension": draft.constraint, "at": [at.x, at.y]})).is_ok();
    app.session.undo.truncate(depth);
    moved
}

/// The draft's value, as its parameter holds it ("25 mm"), for the hand to change; refused for a
/// driven one and for a value that is not a plain number.
pub fn draft_number(app: &SolveApp, draft: &Draft) -> Result<Number, Refused> {
    number(app, &draft.constraint)
}

/// The draft is not kept: the design goes back to before it, its undo history too. A design
/// something else changed since keeps what it is.
pub fn cancel_draft(app: &mut SolveApp, draft: Draft) {
    if draft.current(app) {
        let _ = app.session.execute("edit.restore_checkpoint", &json!({"checkpoint": draft.checkpoint}));
    } else {
        forget(app, draft.checkpoint);
    }
}

/// The draft is kept as it stands: one undo step, as the Dimension tool's.
pub fn accept_draft(app: &mut SolveApp, draft: Draft) {
    forget(app, draft.checkpoint);
}

/// The path of the open sketch's curve `id` (the design's units), to draw it lit; empty for one
/// that is not there.
pub fn curve_path(app: &SolveApp, id: &str) -> Vec<[f64; 3]> {
    let Some(sketch) = open(app) else { return Vec::new() };
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return Vec::new() };
    let Some(i) = ss.sketch.curve_index(id) else { return Vec::new() };
    ss.sketch.polyline(i).into_iter().map(|p| point(ss.plane.to_world(p))).filter(|p| p.iter().all(|v| v.is_finite())).collect()
}

/// How many pieces a round piece of a projection is drawn in ([`projection`]).
const PROJECTION_PIECES: usize = 64;

/// The body's edge `on` (an [`On::Model`] edge) as the design view draws it (the design's units),
/// to draw it lit; empty for a corner, or an edge that is not there. A picture only: what the
/// sphere is on was decided on the exact B-rep.
pub fn model_path(app: &SolveApp, on: &On) -> Vec<[f64; 3]> {
    let On::Model { id, edge, corner: false, .. } = on else { return Vec::new() };
    let world = crate::open_meshing::shown_world(app);
    let Some(body) = world.body(id) else { return Vec::new() };
    let (mesh, placed) = body.mesh_in_place();
    let moved = !solidcraft_engine::doc::is_identity(&placed);
    let Some(line) = mesh.edges.get(*edge) else { return Vec::new() };
    line.iter()
        .map(|q| point(if moved { solidcraft_engine::doc::apply_point(&placed, *q) } else { *q }))
        .filter(|p| p.iter().all(|v| v.is_finite()))
        .collect()
}

/// The most selected body edges and corners whose projections are drawn ([`selected_projections`]).
pub const MAX_PROJECTED: usize = 16;

/// Where the selected body edges and corners land on the open sketch's plane, for a relation to
/// be made with them: each one's [`projection`], in the selection's order, at most
/// [`MAX_PROJECTED`] of them. Nothing is added to the sketch: a relation made with one adds what
/// it needs then. Empty without an open sketch.
pub fn selected_projections(app: &SolveApp) -> Vec<Vec<[f64; 3]>> {
    if open(app).is_none() {
        return Vec::new();
    }
    app.session
        .selection
        .iter()
        .filter(|s| matches!(s, Sel::Edge { .. } | Sel::Vertex { .. }))
        .take(MAX_PROJECTED)
        .flat_map(|s| projection(app, s))
        .collect()
}

/// Where the body's edge or corner `sel` (a `Sel::Edge` or `Sel::Vertex`) lands on the open
/// sketch's plane: what a relation or a dimension made with it projects into the sketch
/// (`sketch_selection::model_projection`, as the commands project it, without changing anything),
/// as runs of points on the plane (the design's units; a point alone where it lands on one).
/// Empty for anything else.
pub fn projection(app: &SolveApp, sel: &Sel) -> Vec<Vec<[f64; 3]>> {
    use solidcraft_engine::sketch::LinkGeom;
    use std::f64::consts::TAU;
    let Some(sketch) = open(app) else { return Vec::new() };
    let Some(plane) = plane_of(app, sketch) else { return Vec::new() };
    let Some(geom) = solidcraft_engine::sketch_selection::model_projection(&app.session, sel) else { return Vec::new() };
    let world = |q: Vec2| point(plane.to_world(q));
    let round = |c: Vec2, u: Vec2, v: Vec2, from: f64, sweep: f64| -> Vec<[f64; 3]> {
        (0..=PROJECTION_PIECES)
            .map(|k| {
                let t = from + sweep * k as f64 / PROJECTION_PIECES as f64;
                world(c + u * t.cos() + v * t.sin())
            })
            .collect()
    };
    let (x, y) = (Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0));
    geom.iter()
        .filter_map(|g| match g {
            LinkGeom::Point(p) => Some(vec![world(*p)]),
            LinkGeom::Line(a, b) => Some(vec![world(*a), world(*b)]),
            LinkGeom::Circle(c, r) => Some(round(*c, x * *r, y * *r, 0.0, TAU)),
            LinkGeom::Arc { c, a, b } => {
                let r = a.dist(*c);
                let (from, to) = ((*a - *c).angle(), (*b - *c).angle());
                let sweep = (to - from).rem_euclid(TAU);
                Some(round(*c, x * r, y * r, from, if sweep > 0.0 { sweep } else { TAU }))
            }
            LinkGeom::Ellipse { c, major, minor } => {
                let u = *major - *c;
                let v = u.normalized().map(|n| Vec2::new(-n.y, n.x) * *minor)?;
                Some(round(*c, u, v, 0.0, TAU))
            }
            LinkGeom::Conic { a, apex, b, rho } if *rho > 0.0 && *rho < 1.0 => {
                let seg = Seg2::Conic { a: *a, apex: *apex, b: *b, w: rho / (1.0 - rho) };
                Some((0..=PROJECTION_PIECES).filter_map(|k| piece_point(&seg, k as f64 / PROJECTION_PIECES as f64)).map(world).collect())
            }
            LinkGeom::Spline { pts, .. } => Some(pts.iter().map(|p| world(*p)).collect()),
            LinkGeom::Conic { .. } => None,
        })
        .map(|run: Vec<[f64; 3]>| run.into_iter().filter(|p| p.iter().all(|v| v.is_finite())).collect::<Vec<_>>())
        .filter(|run| !run.is_empty())
        .collect()
}

/// A circle's or an arc's centre point of the open sketch, as the headset draws it
/// ([`centres`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Centre {
    /// The point's id: the grab sphere is on it as on any point.
    pub id: String,
    /// Where it is (the design's units).
    pub at: [f64; 3],
    /// The window's colour for the point: fully constrained, free, locked or in conflict.
    pub colour: egui::Color32,
    /// The point, or its circle or arc, is selected (or picked in the open dialog).
    pub selected: bool,
    /// The point is selected or a selected curve's (an end of it, its centre): drawn in the
    /// selection's colour, as its curve is.
    pub tinted: bool,
    /// The point is an open end of a profile curve (`solidcraft_sketch::loose_ends`): the
    /// window rings it in the warning colour.
    pub open: bool,
}

/// The open sketch's points as the headset draws them: the centres and the selected points
/// ([`centres`]), then every other point the window shows (a line's ends, a corner), each with
/// whether it is an open end. The window paints its points on its own picture, which the headset
/// does not show.
pub fn points_shown(app: &SolveApp) -> Vec<Centre> {
    let mut out = centres(app);
    let Some(sketch) = open(app) else { return out };
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return out };
    let sk = &ss.sketch;
    if sk.view.hide_points {
        return out;
    }
    let t = solidcraft_theme::Tokens::get();
    let locked = sk.locked_points();
    let conflict = crate::viewport::Conflict::of(app, sk, &ss.report);
    let visible = solidcraft_engine::view::SketchPointVisibility::new(sk);
    // Asked of every point below, so each is a list by the point's place in the sketch (one
    // pass to make, then no search): the points of the selected curves (in the selection's
    // colour with them), the open ends, and the points already drawn as centres.
    let flags = |ks: &mut dyn Iterator<Item = usize>| {
        let mut flags = vec![false; sk.points.len()];
        for k in ks {
            if let Some(flag) = flags.get_mut(k) {
                *flag = true;
            }
        }
        flags
    };
    let of_selected = flags(
        &mut app
            .highlighted()
            .iter()
            .filter_map(|item| match item {
                Sel::SketchCurve { id, sketch: owner } if owner.is_none_or(|owner| owner == sketch) => sk.curves.get(sk.curve_index(id)?),
                _ => None,
            })
            .flat_map(|curve| curve.kind.point_ids()),
    );
    let open_end = flags(&mut ss.ends.open.iter().copied());
    let is = |flags: &[bool], k: usize| flags.get(k).copied().unwrap_or(false);
    // A point's place by its id: the first of that id, as a search from the front finds it.
    let mut place_of = std::collections::HashMap::with_capacity(sk.points.len());
    for (k, p) in sk.points.iter().enumerate() {
        place_of.entry(p.id.as_str()).or_insert(k);
    }
    let mut drawn = vec![false; sk.points.len()];
    for centre in &mut out {
        let k = place_of.get(centre.id.as_str()).copied();
        centre.tinted = centre.selected || k.is_some_and(|k| is(&of_selected, k));
        centre.open = k.is_some_and(|k| is(&open_end, k));
        if let Some(flag) = k.and_then(|k| drawn.get_mut(k)) {
            *flag = true;
        }
    }
    for (k, p) in sk.points.iter().enumerate() {
        // Drawn already (as a centre, or by an earlier point of the same id): once only.
        let first = place_of.get(p.id.as_str()).copied().unwrap_or(k);
        if p.id == "origin" || is(&drawn, first) || !visible.takes(p) || (sk.view.hide_projected && p.link.is_some()) {
            continue;
        }
        let colour = if conflict.point(k) {
            t.sketch_conflict
        } else if p.link.is_none() && locked.get(k).copied().unwrap_or(false) {
            t.sketch_locked
        } else if ss.report.point_determined.get(k).copied().unwrap_or(false) {
            t.sketch_point
        } else {
            t.sketch_point_free
        };
        let at = point(ss.plane.to_world(p.pos));
        if at.iter().all(|v| v.is_finite()) {
            out.push(Centre { id: p.id.clone(), at, colour, selected: false, tinted: is(&of_selected, k), open: is(&open_end, k) });
            if let Some(flag) = drawn.get_mut(first) {
                *flag = true;
            }
        }
    }
    out
}

/// The centres of the open sketch's circles and arcs, as the window draws its sketch points
/// (`viewport`'s points: a square in the point's colour, `sketch_point` once it is fully
/// constrained, `sketch_point_free` before, `sketch_locked` fixed, `sketch_conflict` held by a
/// failing constraint; a ring in `sel_edge` round it while it, or its circle or arc, is selected).
/// Only those the window shows (`SketchPointVisibility`, `sketch_curve_visible`; none while the
/// sketch hides its points, nor projected ones while it hides projected geometry).
pub fn centres(app: &SolveApp) -> Vec<Centre> {
    let Some(sketch) = open(app) else { return Vec::new() };
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return Vec::new() };
    let sk = &ss.sketch;
    if sk.view.hide_points {
        return Vec::new();
    }
    let t = solidcraft_theme::Tokens::get();
    let locked = sk.locked_points();
    let conflict = crate::viewport::Conflict::of(app, sk, &ss.report);
    let visible = solidcraft_engine::view::SketchPointVisibility::new(sk);
    let selected: Vec<usize> = app
        .highlighted()
        .iter()
        .filter_map(|item| {
            let curve = match item {
                Sel::SketchCurve { id, sketch: owner } if owner.is_none_or(|owner| owner == sketch) => Some(id),
                Sel::ExternalSketchCurve { id, sketch: owner } if *owner == sketch => Some(id),
                _ => None,
            };
            if let Some(id) = curve {
                return match sk.curves.get(sk.curve_index(id)?)?.kind {
                    CurveKind::Circle { c, .. } | CurveKind::Arc { c, .. } => Some(c),
                    _ => None,
                };
            }
            crate::sketch_modify_ui::point_id(&app.session, item).and_then(|id| sk.resolve_point(id))
        })
        .collect();
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for (k, curve) in sk.curves.iter().enumerate() {
        let (CurveKind::Circle { c, .. } | CurveKind::Arc { c, .. }) = curve.kind else { continue };
        if seen.contains(&c) || !solidcraft_engine::view::sketch_curve_visible(sk, k) {
            continue;
        }
        seen.push(c);
        let Some(p) = sk.points.get(c).filter(|p| visible.takes(p) && !(sk.view.hide_projected && p.link.is_some())) else { continue };
        let colour = if conflict.point(c) {
            t.sketch_conflict
        } else if p.link.is_none() && locked.get(c).copied().unwrap_or(false) {
            t.sketch_locked
        } else if ss.report.point_determined.get(c).copied().unwrap_or(false) {
            t.sketch_point
        } else {
            t.sketch_point_free
        };
        let at = point(ss.plane.to_world(p.pos));
        if at.iter().all(|v| v.is_finite()) {
            out.push(Centre { id: p.id.clone(), at, colour, selected: selected.contains(&c), tinted: selected.contains(&c), open: false });
        }
    }
    // Any other point selected (a corner, a line's end): drawn the same way while it is, so a
    // selected point shows in the headset as a curve does (the window paints its points on its
    // own picture, which the headset does not show).
    for &k in &selected {
        if seen.contains(&k) {
            continue;
        }
        seen.push(k);
        let Some(p) = sk.points.get(k).filter(|p| p.id != "origin" && visible.takes(p)) else { continue };
        let colour = if conflict.point(k) {
            t.sketch_conflict
        } else if p.link.is_none() && locked.get(k).copied().unwrap_or(false) {
            t.sketch_locked
        } else if ss.report.point_determined.get(k).copied().unwrap_or(false) {
            t.sketch_point
        } else {
            t.sketch_point_free
        };
        let at = point(ss.plane.to_world(p.pos));
        if at.iter().all(|v| v.is_finite()) {
            out.push(Centre { id: p.id.clone(), at, colour, selected: true, tinted: true, open: false });
        }
    }
    out
}

/// The open sketch's origin and its X and Y directions (the design's units, the directions of
/// length 1): where its plane's own axes start, as the sketch's coordinates have them.
pub fn origin(app: &SolveApp) -> Option<([f64; 3], [f64; 3], [f64; 3])> {
    let plane = plane_of(app, open(app)?)?;
    let (o, x, y) = (point(plane.origin), point(plane.x.normalized()?), point(plane.y.normalized()?));
    [o, x, y].iter().all(|v| v.iter().all(|c| c.is_finite())).then_some((o, x, y))
}

/// Where the open sketch's point `id` is now (the design's units).
pub fn point_at(app: &SolveApp, id: &str) -> Option<[f64; 3]> {
    let sketch = open(app)?;
    let state = crate::open_meshing::session_world(&app.session);
    let ss = state.sketch(sketch)?;
    let at = ss.sketch.resolve_point(id).and_then(|i| ss.sketch.point(i))?;
    Some(point(ss.plane.to_world(at)))
}

/// A length in the design's unit as the window writes it ("12.5 mm").
pub fn shown_length(app: &SolveApp, mm: f64) -> String {
    crate::prefs::show_mm(app, mm, 1)
}
