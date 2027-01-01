//! A VR controller's ray as the design view's pointer (#2172, docs/vr.md). The ray points into
//! the design as the mouse does in the window: what it is over lights up as under the mouse, a
//! drawing tool follows it, and Select clicks there.
//!
//! - While a tool runs, a dialog takes picks or a sketch is open ([`wanted`]), a dialog takes the
//!   faces, edges, points and planes the ray picks, New Sketch starts on the face or plane picked,
//!   and a drawing tool puts its points where the ray meets the sketch's plane ([`hover`],
//!   [`click`]).
//! - With nothing open the ray selects as a CAD pointer does (docs/vr.md, "Selecting"): the
//!   corner, edge, face or sketch profile under it lights up ([`hover`]) and Select selects it,
//!   or with the other hand's grip held adds it or takes it out ([`select`]), narrowed by the
//!   headset's own filter ([`SelectFilter`]); a second press straight after takes the whole part.
//!   The grab sphere does the same with what it is on ([`touch`], [`select_touched`]), lit in a
//!   colour of its own beside the ray's.
//!
//! The picks and clicks are the window's own (`viewport::pick`, `viewport::candidate`,
//! `viewport::select`, `tools::on_click`, `viewport::dialog_pick`), made through a camera at the
//! controller looking down the ray: its picture is a small square with the ray through its
//! middle, so the window's reach in points is a reach in angle here (0.15° a point).

use cad_values::Vec3;
use egui::{Pos2, Rect, vec2};
use solidcraft_engine::Sel;
use solidcraft_engine::geom::prelude::*;
use solidcraft_viewport::Camera;

use crate::SolveApp;
use crate::viewport::{Hit, Proj};
pub use crate::vr_settings::SelectFilter;

/// The ray's camera: its field of view (degrees) and its picture's side (points). A point of
/// the window's reach is 0.15° of the ray's (30° over 200 points), at a reach of 1
/// ([`RayPicker::reach`]). The window takes an edge within 6 points and a corner within 7: 0.92°
/// and 1.07° of the ray.
const FOV_DEGREES: f64 = 30.0;
const SIDE: f32 = 200.0;

/// How much further off the ray than its reach a corner or an edge the ray is on is still held,
/// with nothing open: a hand at rest shakes, and pulling the trigger turns the controller a
/// little, so the light must not jump between an edge and the face beside it at the reach's
/// rim. 1.5 holds an edge to 1.38° and a corner to 1.61° at a reach of 1.
pub const HOLD: f64 = 1.5;

/// How soon after a Select with nothing open a second one on the same thing takes its whole part
/// (seconds).
pub const DOUBLE_PRESS: f64 = 0.4;

/// The most corners marked in the room ([`corners`]).
const CORNERS: usize = 64;

/// The design's pointer in a headset: its picks, with a cache of the sketches' drawn curves of
/// their own (the window's cache is for the window's camera, and is started again whenever
/// another camera uses it), and the camera of the latest ray.
pub struct RayPicker {
    display: std::sync::Mutex<crate::sketch_display::DisplayCache>,
    last: Option<Proj>,
    /// What the ray lights and Select takes with nothing open (the headset's setting).
    pub filter: SelectFilter,
    /// A factor on how far off the ray it reaches (the headset's setting): 1 is the window's
    /// reach in points at 0.15° a point.
    pub reach: f64,
    /// The headset's own section, in place of the design view's, while this ray picks
    /// ([`RayPicker::cut`]).
    section: Option<Vec<solidcraft_engine::SectionPlane>>,
    /// The last Select with nothing open that took something: what, and when (seconds).
    pressed: Option<(Hit, f64)>,
    /// What the last Select with nothing open was on ([`RayPicker::pressed_on`]).
    on: Option<Sel>,
    /// What the ray was over at its last hover, in the pick's order with the newer sketch's
    /// above an older one's ([`layered`]): for [`under_ray`].
    stack: Vec<Hit>,
}

impl Default for RayPicker {
    fn default() -> Self {
        RayPicker { display: Default::default(), last: None, filter: SelectFilter::All, reach: 1.0, section: None, pressed: None, on: None, stack: Vec::new() }
    }
}

/// The sketch a hit is of: a curve, a point or a closed region of one.
fn sketch_of(hit: &Hit) -> Option<u64> {
    match hit {
        Hit::SketchCurve { sketch, .. }
        | Hit::SketchPoint { sketch, .. }
        | Hit::SketchMidpoint { sketch, .. }
        | Hit::SketchPoint3d { sketch, .. }
        | Hit::PlacedSketchPoint { sketch, .. }
        | Hit::Profile { sketch, .. } => Some(*sketch),
        _ => None,
    }
}

/// `hits` with sketches layered: where the ray is on several sketches' curves (or points), or on
/// several sketches' closed regions, the sketch made last comes first (its place in the
/// timeline), as the one on top. Each kind keeps its own places in the list, so a curve still
/// comes before a region wherever the pick put it so.
fn layered(app: &SolveApp, hits: &mut [Hit]) {
    let place = |hit: &Hit| sketch_of(hit).and_then(|id| app.session.doc.features.iter().position(|f| f.id == id)).unwrap_or(0);
    for regions in [false, true] {
        let slots: Vec<usize> =
            (0..hits.len()).filter(|&i| hits.get(i).is_some_and(|h| sketch_of(h).is_some() && matches!(h, Hit::Profile { .. }) == regions)).collect();
        let mut taken: Vec<Hit> = slots.iter().filter_map(|&i| hits.get(i).cloned()).collect();
        // Newest first; of one sketch, as the pick had them.
        taken.sort_by_key(|h| std::cmp::Reverse(place(h)));
        for (slot, hit) in slots.into_iter().zip(taken) {
            if let Some(at) = hits.get_mut(slot) {
                *at = hit;
            }
        }
    }
}

/// Select `sel` as a press of the ray selects what it is on: alone, or with `add` added (taken
/// out where it is selected already). For the headset's Select other ring's choice.
pub fn select_sel(app: &mut SolveApp, sel: Sel, add: bool) {
    let items: Vec<Sel> = if add {
        let mut now = app.session.selection.clone();
        match now.iter().position(|s| *s == sel) {
            Some(at) => {
                now.remove(at);
            }
            None => now.push(sel),
        }
        now
    } else {
        vec![sel]
    };
    if let Ok(items) = serde_json::to_value(&items) {
        let _ = app.run("select.set", serde_json::json!({ "items": items }));
    }
}

/// Everything under the ray at its last hover, top first, for picking another one later ("select
/// other"; nothing uses it yet): each sketch there, the newest first, as its whole sketch (where
/// the ray is on its curves or points) and then its closed regions; then the face; then that
/// face's body.
pub fn under_ray(picker: &RayPicker) -> Vec<Sel> {
    let mut out: Vec<Sel> = Vec::new();
    let mut push = |sel: Sel| {
        if !out.contains(&sel) {
            out.push(sel);
        }
    };
    let sketches: Vec<u64> = picker.stack.iter().filter_map(sketch_of).fold(Vec::new(), |mut seen, id| {
        if !seen.contains(&id) {
            seen.push(id);
        }
        seen
    });
    for id in sketches {
        if picker.stack.iter().any(|h| sketch_of(h) == Some(id) && !matches!(h, Hit::Profile { .. })) {
            push(Sel::Feature { id });
        }
        for hit in &picker.stack {
            if let Hit::Profile { sketch, index } = hit
                && *sketch == id
            {
                push(Sel::Profile { sketch: *sketch, index: *index });
            }
        }
    }
    if let Some(Hit::Face { body, index, point }) = picker.stack.iter().find(|h| matches!(h, Hit::Face { .. })) {
        push(Sel::Face { body: body.clone(), index: *index, point: *point });
        push(Sel::Body { name: body.clone() });
    }
    out
}

impl RayPicker {
    /// `f` run with this pointer's cache of drawn curves in place of the window's, and its
    /// section in place of the design view's.
    fn with<R>(&mut self, app: &mut SolveApp, f: impl FnOnce(&mut SolveApp) -> R) -> R {
        std::mem::swap(&mut self.display, &mut app.viewport.display);
        app.viewport.stereo.cut = self.section.clone();
        let r = f(app);
        app.viewport.stereo.cut = None;
        std::mem::swap(&mut self.display, &mut app.viewport.display);
        r
    }

    /// What the last Select with nothing open that took something was on, as a selection: the
    /// element, also where the press took it out of the selection or took its whole part.
    pub fn pressed_on(&self) -> Option<Sel> {
        self.on.clone()
    }

    /// The headset's own section from now on (`vr_pick::Cut`s: a point on each plane and the side
    /// it cuts away, the design's units): what it cuts away the ray passes, as the eyes do not see
    /// it, and its cut face stops the ray. `None`: the headset shows the design view's section,
    /// and the ray picks through that. A plane that is not one is left out.
    pub fn cut(&mut self, section: Option<&[crate::vr_pick::Cut]>) {
        let most = solidcraft_viewport_gpu::view::MAX_SECTION_PLANES;
        self.section = section.map(|planes| {
            planes
                .iter()
                .take(most)
                .enumerate()
                .filter_map(|(i, (at, toward))| {
                    let origin = Vec3::new(at[0], at[1], at[2]);
                    let normal = Vec3::new(toward[0], toward[1], toward[2]).normalized()?;
                    origin.is_finite().then_some(solidcraft_engine::SectionPlane { id: i as u64 + 1, origin, normal })
                })
                .collect()
        });
    }
}

/// What the ray is over, as the sign at it and `vr.state` name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Corner,
    Edge,
    Face,
    Profile,
    Plane,
    Axis,
    Point,
    Curve,
}

impl Kind {
    /// The kind of what `hit` is on.
    pub fn of(hit: &Hit) -> Kind {
        match hit {
            Hit::Vertex { .. } | Hit::CutVertex { .. } => Kind::Corner,
            Hit::Edge { .. } | Hit::CutEdge { .. } => Kind::Edge,
            Hit::Face { .. } | Hit::CutFace { .. } => Kind::Face,
            Hit::Profile { .. } => Kind::Profile,
            Hit::Plane { .. } => Kind::Plane,
            Hit::Axis { .. } => Kind::Axis,
            Hit::SketchCurve { .. } | Hit::Centreline { .. } => Kind::Curve,
            Hit::SketchPoint { .. }
            | Hit::SketchPoint3d { .. }
            | Hit::PlacedSketchPoint { .. }
            | Hit::SketchMidpoint { .. }
            | Hit::ConstructionPoint { .. }
            | Hit::PointCloudPoint { .. }
            | Hit::MemberEnd { .. }
            | Hit::PatternOpening { .. }
            | Hit::TsplineMarker { .. } => Kind::Point,
        }
    }

    /// Its name, as `vr.state` reports it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Corner => "corner",
            Kind::Edge => "edge",
            Kind::Face => "face",
            Kind::Profile => "profile",
            Kind::Plane => "plane",
            Kind::Axis => "axis",
            Kind::Point => "point",
            Kind::Curve => "curve",
        }
    }

    /// What the sign at the ray calls it (a catalogue entry).
    pub fn words(self) -> &'static str {
        match self {
            Kind::Corner => "vr.over_corner",
            Kind::Edge => "vr.over_edge",
            Kind::Face => "vr.over_face",
            Kind::Profile => "vr.over_profile",
            Kind::Plane => "vr.over_plane",
            Kind::Axis => "vr.over_axis",
            Kind::Point => "vr.over_point",
            Kind::Curve => "vr.over_curve",
        }
    }

    /// How fine a thing it is: a point before a line before a surface. The finer one wins where
    /// the ray reaches both, as the window orders its picks.
    fn rank(self) -> u8 {
        match self {
            Kind::Corner | Kind::Point => 0,
            Kind::Edge | Kind::Axis | Kind::Curve => 1,
            Kind::Face | Kind::Profile | Kind::Plane => 2,
        }
    }
}

/// Where the ray is, as [`hover`] leaves it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pointing {
    /// Where it stops in the design (its units): on what it is over, or where a drawing tool
    /// puts its next point; `None` where it stops on nothing.
    pub stop: Option<[f64; 3]>,
    /// It came onto something else than it was over; with nothing open, onto another kind of
    /// thing (from a face onto an edge, from nothing onto a face).
    pub onto: bool,
    /// What it is over.
    pub kind: Option<Kind>,
    /// The body what it is over belongs to (a face's, an edge's, a corner's).
    pub body: Option<String>,
}

/// Whether the ray is the design's pointer for something open: a tool runs, a dialog takes picks,
/// or a sketch is open. Otherwise it selects in the design ([`select`]), or points at parts
/// (`vr_pick`) where the headset's filter says parts.
pub fn wanted(app: &SolveApp) -> bool {
    app.tool.is_some() || app.dialog.as_ref().is_some_and(|d| d.wants_picks()) || crate::sketch_view::active_sketch(app).is_some()
}

/// The camera at `origin` looking along `direction` (the design's units; any length but zero),
/// and the middle of its picture, where the ray is. `None` for a ray that is not one. The ray
/// reaches `reach` times as far off itself as the window's reach at 0.15° a point: the picture's
/// field of view is as much wider (by its tangent), so a point of the window's reach is as much
/// more of the ray's. A reach that is no number is 1.
pub(crate) fn view(app: &SolveApp, origin: [f64; 3], direction: [f64; 3], reach: f64) -> Option<(Proj, Pos2)> {
    let o = Vec3::new(origin[0], origin[1], origin[2]);
    let d = Vec3::new(direction[0], direction[1], direction[2]).normalized()?;
    if !o.is_finite() {
        return None;
    }
    let reach = if reach.is_finite() { reach.clamp(0.25, 8.0) } else { 1.0 };
    let fov = 2.0 * ((FOV_DEGREES.to_radians() * 0.5).tan() * reach).atan();
    let bounds = crate::viewport::scene_bounds(app);
    // The camera turns about a point down the ray as far away as the design's middle is.
    let middle = if bounds.is_empty() || !bounds.min.is_finite() || !bounds.max.is_finite() { Vec3::ZERO } else { bounds.center() };
    let distance = (middle - o).len().max(1e-3);
    let up = app.cam.up;
    let back = up.to_frame(-d);
    let pitch = back.z.clamp(-1.0, 1.0).asin();
    let yaw = (-back.x).atan2(-back.y);
    // No view frame of the design's: the camera only looks along the ray, by the world's up axis.
    let cam = Camera { target: o + d * distance, yaw, pitch, roll: 0.0, distance, fov, up, frame: None };
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(SIDE, SIDE));
    let vp = cam.view_proj_bounds(1.0, &solidcraft_engine::render::view_bounds(&bounds));
    Some((Proj { cam, vp, rect, bounds: Some(bounds) }, rect.center()))
}

/// The ray from `origin` along `direction` (the design's units) points into the design this
/// frame: what it is over lights up (`ViewportState::hover`, in the window too), a running tool
/// follows it, and the window's mouse leaves the hover to it. Where it stops, what it is over and
/// whether it came onto something new. A ray that is not one points at nothing ([`leave`]), and so
/// does one with nothing open while the filter says parts (`vr_pick` points at those). With
/// nothing open the ray has the design view's pointer only while it is on something: beside the
/// model the window's mouse keeps it.
pub fn hover(app: &mut SolveApp, picker: &mut RayPicker, origin: [f64; 3], direction: [f64; 3]) -> Pointing {
    let idle = !wanted(app);
    let (filter, reach) = (picker.filter, picker.reach);
    let camera = view(app, origin, direction, reach).filter(|_| !(idle && filter == SelectFilter::Parts));
    let Some((proj, at)) = camera else {
        leave(app);
        picker.last = None;
        return Pointing::default();
    };
    picker.last = Some(proj);
    let mut stack = Vec::new();
    let pointing = picker.with(app, |app| {
        // What this ray was over last frame: the hover is its own only while it has the pointer.
        let had = app.viewport.stereo.pointing;
        let held = app.viewport.hover.clone().filter(|_| had);
        // The ray has the pointer from here on, so its picks go by its own filter
        // (`selection_mode::picks`).
        app.viewport.stereo.pointing = true;
        let mut hits = in_front(app, crate::viewport::pick(app, &proj, at), &proj, at);
        // Sketches over each other: the newest on top.
        layered(app, &mut hits);
        stack.clone_from(&hits);
        // The model's face the ray meets, behind a sketch's shape or curve it may be on: the
        // same pick's (no second one).
        app.viewport.headset_face_behind = hits.iter().find(|h| matches!(h, Hit::Face { .. })).cloned();
        let over = if app.tool.is_some() {
            crate::viewport::tool_hover(app, &hits)
        } else if idle {
            idle_over(app, held.as_ref(), filter, (origin, direction, reach), &hits).map(|(hit, _)| hit)
        } else {
            crate::viewport::candidate(app, &hits).map(|(hit, _)| hit)
        };
        if idle && over.is_none() {
            // With nothing open and the ray on nothing, the window's mouse keeps the design view's
            // pointer: a headset's ray resting beside the model does not take it from the desktop.
            app.viewport.stereo.pointing = false;
            if had {
                app.viewport.hover = None;
            }
            return Pointing::default();
        }
        let kind = over.as_ref().map(Kind::of);
        let onto = if idle {
            kind.is_some() && kind != held.as_ref().map(Kind::of)
        } else {
            over.as_ref().is_some_and(|now| app.viewport.hover.as_ref().is_none_or(|was| !crate::viewport::same_target(was, now)))
        };
        let body = over.as_ref().and_then(body_of).map(str::to_owned);
        app.viewport.hover = over;
        if app.tool.is_some() {
            crate::tools::on_hover(app, &proj, at, false);
        }
        Pointing { stop: stop(app, &proj, at).map(|p| [p.x, p.y, p.z]), onto, kind, body }
    });
    picker.stack = stack;
    pointing
}

/// The ray points into the design no more: what it lit goes dark, and the window's mouse has the
/// design view's hover again.
pub fn leave(app: &mut SolveApp) {
    app.viewport.headset_face_behind = None;
    if std::mem::take(&mut app.viewport.stereo.pointing) {
        app.viewport.hover = None;
    }
}

/// Select with the ray from `origin` along `direction` (the design's units): a click in the design
/// view where it points. A running tool takes it as its next point or pick; a dialog that takes
/// picks takes what is there; otherwise (a sketch open with no tool) it joins the selection or
/// leaves it, and on nothing the selection is cleared. With nothing open, [`select`].
pub fn click(app: &mut SolveApp, picker: &mut RayPicker, origin: [f64; 3], direction: [f64; 3]) {
    let Some((proj, at)) = view(app, origin, direction, picker.reach) else { return };
    picker.last = Some(proj);
    picker.with(app, |app| {
        if app.tool.is_some() {
            crate::tools::on_hover(app, &proj, at, false);
            crate::tools::on_click(app, &proj, at, false);
            return;
        }
        let hits = in_front(app, crate::viewport::pick(app, &proj, at), &proj, at);
        let candidate = crate::viewport::candidate(app, &hits);
        if app.dialog.as_ref().is_some_and(|d| d.wants_picks()) {
            match candidate {
                Some((hit, sel)) => crate::viewport::dialog_pick_with_add(app, &hit, sel, false),
                // A pick field waiting says what it is for when the click is not one (#10428).
                None => {
                    if let Some(dialog) = app.dialog.as_mut().filter(|d| d.awaiting_pick) {
                        dialog.pick_refused = dialog.active_input().and_then(|i| i.tip);
                    }
                }
            }
            return;
        }
        let sel = candidate.map(|(_, sel)| sel);
        let on = sel.is_some();
        crate::viewport::select(app, sel, on, true);
    });
}

/// What a Select with nothing open did ([`select`], [`select_touched`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selected {
    /// Nothing was done: the ray was not one, the filter says parts (`vr_pick` selects those), the
    /// press was on something the filter leaves out, or on nothing while adding.
    Nothing,
    /// Nothing at all under the ray: the selection was cleared.
    Cleared,
    /// What was pressed on is the selection now, alone.
    Alone(Kind),
    /// Adding: what was pressed on joined the selection.
    Added(Kind),
    /// Adding: what was pressed on was selected already, and left the selection.
    Removed(Kind),
    /// A second press straight after the first, on the same thing: the whole part the thing
    /// belongs to was selected in its place.
    Whole(Kind),
}

impl Selected {
    /// Its name, as `vr.state` reports it.
    pub fn name(self) -> &'static str {
        match self {
            Selected::Nothing => "nothing",
            Selected::Cleared => "cleared",
            Selected::Alone(_) => "selected",
            Selected::Added(_) => "added",
            Selected::Removed(_) => "removed",
            Selected::Whole(_) => "whole",
        }
    }
}

/// Select with the ray from `origin` along `direction` (the design's units) with nothing open, at
/// the time `now` (seconds), on what the ray is on ([`hover`]: the corner, edge, face or profile,
/// as the picker's filter lets it, held as the light holds it). What the press does is [`take`]'s:
/// it selects that alone, or with `add` adds it or takes it out; on nothing the selection is
/// cleared (kept, with `add`), and on something the filter leaves out nothing changes.
pub fn select(app: &mut SolveApp, picker: &mut RayPicker, origin: [f64; 3], direction: [f64; 3], now: f64, add: bool) -> Selected {
    let (filter, reach) = (picker.filter, picker.reach);
    let camera = view(app, origin, direction, reach).filter(|_| filter != SelectFilter::Parts);
    let Some((proj, at)) = camera else { return Selected::Nothing };
    picker.last = Some(proj);
    let held = app.viewport.hover.clone().filter(|_| app.viewport.stereo.pointing);
    // Picked as the ray's own, also by a hand whose ray does not light the design this frame.
    let pointing = std::mem::replace(&mut app.viewport.stereo.pointing, true);
    let hits = picker.with(app, |app| {
        let mut hits = in_front(app, crate::viewport::pick(app, &proj, at), &proj, at);
        layered(app, &mut hits);
        hits
    });
    let over = picker.with(app, |app| idle_over(app, held.as_ref(), filter, (origin, direction, reach), &hits));
    // On something the filter leaves out (a face, with edges asked for) nothing is done: a press
    // that just misses an edge must not clear what was gathered. Only a press on nothing at all
    // clears.
    let anything = over.is_some()
        || (filter != SelectFilter::All && picker.with(app, |app| idle_over(app, None, SelectFilter::All, (origin, direction, reach), &hits)).is_some());
    app.viewport.stereo.pointing = pointing;
    take(app, picker, over, anything, now, add)
}

/// Select with the headset's grab sphere, on what it is on ([`touch`]), at the time `now`
/// (seconds): the same press as the ray's ([`take`]), and never a clearing one, since the sphere
/// on nothing selects nothing here.
pub fn select_touched(app: &mut SolveApp, picker: &mut RayPicker, now: f64, add: bool) -> Selected {
    let Some(hit) = app.viewport.stereo.touch.clone() else { return Selected::Nothing };
    let pointing = std::mem::replace(&mut app.viewport.stereo.pointing, true);
    let over = idle_candidate(app, std::slice::from_ref(&hit), picker.filter);
    app.viewport.stereo.pointing = pointing;
    take(app, picker, over, true, now, add)
}

/// A Select with nothing open on `over` (what a pick found, and what selecting it selects), at
/// the time `now` (seconds), in the design's own selection (`viewport::select`).
///
/// - Plain: it is selected alone, in place of what was selected (a press on the only selected
///   thing keeps it); on nothing, the selection is cleared, unless something the filter leaves
///   out was there (`anything`).
/// - Adding (`add`: the other hand's grip is held): it joins the selection, or leaves it when it
///   is in already, as a pen's tap does in the window; on nothing, nothing changes.
/// - A second Select within [`DOUBLE_PRESS`] on the same thing takes the whole part in its place:
///   the placement or body a face, an edge or a corner belongs to, as the Browser selects it
///   (`vr_pick::part_of`), a profile's sketch. Plain, that part alone; adding, the first press's
///   change is put back and the part joins the selection, or leaves it when it was in.
fn take(app: &mut SolveApp, picker: &mut RayPicker, over: Option<(Hit, Sel)>, anything: bool, now: f64, add: bool) -> Selected {
    let before = picker.pressed.take();
    picker.on = over.as_ref().map(|(_, sel)| sel.clone());
    let Some((hit, sel)) = over else {
        if anything || add {
            return Selected::Nothing;
        }
        crate::viewport::select(app, None, false, true);
        return Selected::Cleared;
    };
    let kind = Kind::of(&hit);
    let again = before.is_some_and(|(first, when)| (0.0..=DOUBLE_PRESS).contains(&(now - when)) && crate::viewport::same_target(&first, &hit));
    if again && let Some(whole) = whole(app, &hit) {
        if add {
            crate::viewport::select(app, Some(sel), true, true);
            crate::viewport::select(app, Some(whole), true, true);
        } else {
            crate::viewport::select(app, Some(whole), false, false);
        }
        return Selected::Whole(kind);
    }
    picker.pressed = Some((hit, now));
    if !add {
        crate::viewport::select(app, Some(sel), false, false);
        return Selected::Alone(kind);
    }
    let items = crate::viewport::picked_selection(&app.session, &sel);
    let was_in = !items.is_empty() && items.iter().all(|x| app.session.selection.iter().any(|y| crate::selection::same_item(x, y)));
    crate::viewport::select(app, Some(sel), true, true);
    if was_in { Selected::Removed(kind) } else { Selected::Added(kind) }
}

/// `hit` (what the headset's grab sphere pressed on) is in the design's selection, beside what
/// else is there: put in when it is not, as a pick adding it does (`viewport::select`). What the
/// sphere pulls out is what it pressed on, also when that press, adding, took it out of the
/// selection. Whether it is in now.
pub fn keep_selected(app: &mut SolveApp, hit: &Hit) -> bool {
    let Some(sel) = crate::viewport::hit_sel(hit) else { return false };
    let items = crate::viewport::picked_selection(&app.session, &sel);
    let is_in = |app: &SolveApp| !items.is_empty() && items.iter().all(|x| app.session.selection.iter().any(|y| crate::selection::same_item(x, y)));
    if !is_in(app) {
        crate::viewport::select(app, Some(sel), true, true);
    }
    is_in(app)
}

/// A tool called by its name from a Select press on `sel` is to start (the headset's trigger pulled
/// all the way): it starts with `sel` selected. Was it selected before the press (`before`), all of
/// that is again, whatever the press made of it (took it out, left it alone, or took its whole
/// part). Else it joins `before` where the press was to add (`add`), and is selected alone where not,
/// as any press does.
pub fn select_pressed(app: &mut SolveApp, before: &[Sel], sel: &Sel, add: bool) {
    let new = crate::viewport::picked_selection(&app.session, sel);
    if new.is_empty() {
        return;
    }
    let had = |x: &Sel| before.iter().any(|y| crate::selection::same_item(x, y));
    let items: Vec<Sel> =
        if add || new.iter().all(had) { before.iter().cloned().chain(new.into_iter().filter(|x| !had(x))).collect() } else { new };
    if let Ok(items) = serde_json::to_value(&items) {
        let _ = app.run("select.set", serde_json::json!({ "items": items }));
    }
}

/// The headset's grab sphere is on `touched` this frame (`None`: on nothing, or something is open
/// that takes the picks): it is lit in the design beside the pointer's hover, in a colour of its
/// own (`Stereo::touch`, in the window too), as the picker's filter lets it. Where it is touched,
/// what it is, and whether the sphere came onto another kind of thing.
pub fn touch(app: &mut SolveApp, picker: &RayPicker, touched: Option<&crate::vr_grab::Touched>) -> Pointing {
    let was = app.viewport.stereo.touch.take().as_ref().map(Kind::of);
    let Some(touched) = touched.filter(|_| !wanted(app)) else { return Pointing::default() };
    let Some(hit) = crate::vr_grab::hit(app, touched) else { return Pointing::default() };
    let pointing = std::mem::replace(&mut app.viewport.stereo.pointing, true);
    let over = idle_candidate(app, std::slice::from_ref(&hit), picker.filter);
    app.viewport.stereo.pointing = pointing;
    let Some((hit, _)) = over else { return Pointing::default() };
    let kind = Kind::of(&hit);
    let body = body_of(&hit).map(str::to_owned);
    app.viewport.stereo.touch = Some(hit);
    Pointing { stop: Some(touched.at()), onto: was != Some(kind), kind: Some(kind), body }
}

/// What the headset's grab sphere is on in the design, as [`touch`] left it.
pub fn touched(app: &SolveApp) -> Option<&Hit> {
    app.viewport.stereo.touch.as_ref()
}

/// Where `hit` is on what it is on (the design's units): a face's, an edge's or a corner's point.
pub fn point_of(hit: &Hit) -> Option<[f64; 3]> {
    match hit {
        Hit::Face { point, .. } | Hit::Edge { point, .. } | Hit::Vertex { point, .. } => point.is_finite().then_some([point.x, point.y, point.z]),
        _ => None,
    }
}

/// The whole a second press on `hit` takes: the part its body is picked as in the headset (the
/// placement one level inside the component active, or the body), or a profile's sketch.
fn whole(app: &SolveApp, hit: &Hit) -> Option<Sel> {
    match hit {
        Hit::Profile { .. } => crate::pencil::whole(app, hit).and_then(|items| items.into_iter().next()),
        _ => body_of(hit).map(|body| crate::vr_pick::part_of(app, body).sel),
    }
}

/// The body `hit` is on a face, an edge or a corner of.
pub fn body_of(hit: &Hit) -> Option<&str> {
    match hit {
        Hit::Face { body, .. } | Hit::Edge { body, .. } | Hit::Vertex { body, .. } if !body.is_empty() => Some(body.as_str()),
        _ => None,
    }
}

/// The window's own pick filters (`selection_mode`'s ids) switched off for the ray with nothing
/// open. With nothing open a finished sketch's curves and points are picked too: each stands for
/// its whole sketch (lit whole, selected whole: [`idle_candidate`]); the ray inside a closed
/// shape means its profile.
fn off(filter: SelectFilter) -> &'static [&'static str] {
    match filter {
        SelectFilter::All => &[],
        SelectFilter::Corners => &["sketch", "faces", "edges"],
        SelectFilter::Edges => &["sketch", "faces", "vertices"],
        SelectFilter::Faces => &["sketch_curves", "sketch_points", "edges", "vertices"],
        SelectFilter::Parts => &["sketch", "faces", "edges", "vertices"],
    }
}

/// Whether `filter` lets the ray take `hit`, for what the window's filters do not tell apart: the
/// origin's and construction planes go with the faces, axes with the edges and points with the
/// corners.
fn takes(filter: SelectFilter, hit: &Hit) -> bool {
    let rank = Kind::of(hit).rank();
    match filter {
        SelectFilter::All => true,
        SelectFilter::Corners => rank == 0,
        SelectFilter::Edges => rank == 1,
        SelectFilter::Faces => rank == 2,
        SelectFilter::Parts => false,
    }
}

/// What a click on the first of `hits` the ray's `filter` lets through would select, with
/// nothing open: the window's own choice (`viewport::candidate`, `selection_mode::allowed`), with
/// the ray's filter in place of the window's own for the question.
fn idle_candidate(app: &mut SolveApp, hits: &[Hit], filter: SelectFilter) -> Option<(Hit, Sel)> {
    let kept: Vec<Hit> = hits.iter().filter(|h| takes(filter, h)).cloned().collect();
    let window = std::mem::replace(&mut app.ui.pick_off, off(filter).iter().map(|id| (*id).to_owned()).collect());
    let found = crate::viewport::candidate(app, &kept);
    app.ui.pick_off = window;
    // A curve or a point of a finished sketch (not the one open) stands for its whole sketch: that
    // is lit, and what a press selects.
    let open = crate::sketch_view::active_sketch(app);
    found.map(|(hit, sel)| match sketch_of(&hit) {
        Some(id) if !matches!(hit, Hit::Profile { .. }) && open != Some(id) => (hit, Sel::Feature { id }),
        _ => (hit, sel),
    })
}

/// What the ray (`ray`: where it starts, its direction and its reach) through `at` of `proj` is
/// on with nothing open, and what selecting it selects: the window's pick in the window's order
/// (a corner within its reach, else an edge within its, else the profile or face the ray
/// meets), narrowed by `filter`. A corner or an edge the ray was on (`held`) is kept while the
/// ray is within [`HOLD`] times its reach of it and has come onto nothing finer.
fn idle_over(
    app: &mut SolveApp,
    held: Option<&Hit>,
    filter: SelectFilter,
    ray: ([f64; 3], [f64; 3], f64),
    hits: &[Hit],
) -> Option<(Hit, Sel)> {
    let now = idle_candidate(app, hits, filter);
    let surface = Kind::Face.rank();
    let Some(held) = held.filter(|h| Kind::of(h).rank() < surface && now.as_ref().is_none_or(|(n, _)| Kind::of(n).rank() > Kind::of(h).rank()))
    else {
        return now;
    };
    let (origin, direction, reach) = ray;
    let Some((wide, middle)) = view(app, origin, direction, reach * HOLD) else { return now };
    let near = crate::viewport::pick_all(app, &wide, middle);
    let kept = near.iter().find(|h| crate::viewport::same_target(h, held)).cloned();
    kept.and_then(|h| idle_candidate(app, std::slice::from_ref(&h), filter)).or(now)
}

/// The corners to mark in the room (the design's units): the window paints a corner's dot on its
/// own picture, which a headset does not show. The one the ray is on, and the selected ones (the
/// open dialog's picks among them), at most [`CORNERS`].
pub fn corners(app: &SolveApp) -> (Option<[f64; 3]>, Vec<[f64; 3]>) {
    let at = |p: &Vec3| p.is_finite().then_some([p.x, p.y, p.z]);
    let hovered = match app.viewport.hover.as_ref().filter(|_| app.viewport.stereo.pointing) {
        Some(Hit::Vertex { point, .. } | Hit::CutVertex { point, .. } | Hit::PointCloudPoint { point, .. }) => at(point),
        _ => None,
    };
    let corner = |s: &Sel| match s {
        Sel::Vertex { point, .. } | Sel::CutVertex { point, .. } | Sel::PointCloudPoint { point, .. } => at(point),
        _ => None,
    };
    // Asked every headset frame: the selection is read where it is, and nothing is made for one
    // without corners (most are).
    let picks = app.dialog.as_ref().map(|d| d.items()).unwrap_or_default();
    let selected = app.session.selection.iter().chain(&picks).filter_map(corner).take(CORNERS).collect();
    (hovered, selected)
}

/// The corner the headset's grab sphere is on ([`touch`]), to mark in the room as [`corners`]'
/// are (the design's units).
pub fn touched_corner(app: &SolveApp) -> Option<[f64; 3]> {
    touched(app).filter(|hit| matches!(hit, Hit::Vertex { .. })).and_then(point_of)
}

/// What the headset's ray is over in the design: the hover while the ray has it ([`hover`]).
pub fn over(app: &SolveApp) -> Option<&Hit> {
    app.viewport.hover.as_ref().filter(|_| app.viewport.stereo.pointing)
}

/// The model's face under the headset's ray: what it is over when that is a face; on a sketch's
/// shape, curve or point (a finished sketch lying on the face), the face behind it.
pub fn face_under(app: &SolveApp) -> Option<&Hit> {
    match over(app)? {
        hit @ Hit::Face { .. } => Some(hit),
        Hit::Profile { .. }
        | Hit::SketchCurve { .. }
        | Hit::SketchPoint { .. }
        | Hit::SketchMidpoint { .. }
        | Hit::SketchPoint3d { .. }
        | Hit::PlacedSketchPoint { .. } => app.viewport.headset_face_behind.as_ref(),
        _ => None,
    }
}

/// The running tool's preview, the shape its next click makes, as paths in the design (its
/// units), drawn by the headset where the window paints it (`tools::preview`). Whole at any size
/// (`tools::preview_paths_whole`): the ray's camera sees only a cone along the ray, and a curve
/// sampled for it would be cut to that. The extra sketch tools, which paint their own in the
/// window (a spline, an ellipse, a conic, the slots by three points), give theirs the same way
/// (`sketch_tools::preview_paths_whole`). None without a tool, a sketch, a ray, or for a tool
/// that draws off the sketch's plane.
pub fn preview(app: &SolveApp, picker: &RayPicker) -> Vec<Vec<[f64; 3]>> {
    let mut out = Vec::new();
    let (Some(tool), Some(_)) = (app.tool.as_ref(), picker.last.as_ref()) else { return out };
    if crate::sketch3d::drawing(app) {
        return out;
    }
    let (Some(hover), Some(sketch)) = (tool.hover.as_ref(), crate::sketch_view::active_sketch(app)) else { return out };
    let state = crate::open_meshing::session_world(&app.session);
    let Some(ss) = state.sketch(sketch) else { return out };
    let mut path = |points: &[Vec3], _: u8, _: f64| out.push(points.iter().map(|p| [p.x, p.y, p.z]).collect());
    if tool.kind == crate::tools::Kind::Ext {
        crate::sketch_tools::preview_paths_whole(app, tool, &ss.sketch, &ss.plane, hover, &mut path);
    } else {
        crate::tools::preview_paths_whole(app, tool, &ss.plane, hover, &mut path);
    }
    out
}

/// `hits` without the planes behind the face the ray through `at` is on. While a dialog waits for
/// a plane the window draws the planes over the bodies and picks them through the face in front
/// (#5431); in a headset depth shows, and the ray on a face means that face (New Sketch on it).
/// A plane where no face hides it is picked as ever.
fn in_front(app: &SolveApp, hits: Vec<Hit>, proj: &Proj, at: Pos2) -> Vec<Hit> {
    let (o, d) = proj.ray(at);
    let Some(face) = hits.iter().find_map(|h| match h {
        Hit::Face { point, .. } => Some((*point - o).dot(d)),
        _ => None,
    }) else {
        return hits;
    };
    let slack = crate::viewport::scene_pick_slack(app);
    hits.into_iter().filter(|h| !matches!(h, Hit::Plane { point, .. } if (*point - o).dot(d) > face + slack)).collect()
}

/// Where the ray through `at` stops in the design: where a drawing tool puts its next point, else
/// on what it is over, else on the open sketch's plane in front of it.
fn stop(app: &SolveApp, proj: &Proj, at: Pos2) -> Option<Vec3> {
    let (o, d) = proj.ray(at);
    let state = crate::open_meshing::session_world(&app.session);
    let plane_of = |sketch: u64| state.sketch(sketch).map(|ss| ss.plane);
    let ahead = |p: Vec3| ((p - o).dot(d) > 0.0 && p.is_finite()).then_some(p);
    let active = crate::sketch_view::active_sketch(app);
    if let Some((p, _)) = app.tool.as_ref().and_then(|t| t.hover.as_ref())
        && !crate::sketch3d::drawing(app)
        && let Some(plane) = active.and_then(plane_of)
    {
        return ahead(plane.to_world(*p));
    }
    let on = match app.viewport.hover.as_ref() {
        Some(Hit::SketchPoint3d { at, .. } | Hit::PlacedSketchPoint { at, .. }) => Some(*at),
        Some(Hit::SketchPoint { sketch, at, .. } | Hit::SketchMidpoint { sketch, at, .. }) => plane_of(*sketch).map(|plane| plane.to_world(*at)),
        Some(
            Hit::SketchCurve { point, .. }
            | Hit::Vertex { point, .. }
            | Hit::Edge { point, .. }
            | Hit::Face { point, .. }
            | Hit::CutVertex { point, .. }
            | Hit::CutEdge { point, .. }
            | Hit::CutFace { point, .. }
            | Hit::Plane { point, .. }
            | Hit::PointCloudPoint { point, .. }
            | Hit::MemberEnd { point, .. },
        ) => Some(*point),
        Some(Hit::Profile { sketch, .. }) => plane_of(*sketch).and_then(|plane| plane.intersect_ray(o, d)),
        Some(
            Hit::ConstructionPoint { .. }
            | Hit::Axis { .. }
            | Hit::Centreline { .. }
            | Hit::PatternOpening { .. }
            | Hit::TsplineMarker { .. },
        )
        | None => None,
    };
    on.and_then(ahead).or_else(|| active.and_then(plane_of).and_then(|plane| plane.intersect_ray(o, d)).and_then(ahead))
}
