//! Handles on the model for the headset (docs/vr.md, "Handles on the model"): the open dialog's
//! values described as things that stand on the design to take hold of, and the values a hand
//! pulls taken back into the dialog.
//!
//! - [`Handles::describe`] says, for the dialog that is open, where its handles are in the
//!   design's own units: an arrow for a length ([`Shape::Arrow`]: a point, the way the value
//!   grows, how far the point moves for one unit of the value) and an outline for an angle that
//!   leans a wall ([`Shape::Outline`]: the closed lines to draw, the way each is pulled, the
//!   wall's height). With each: the field it changes ([`Field`]), what the field holds as typed
//!   and how big its unit is, and the limits a pull stays within.
//! - [`drive`] writes a pulled value into its field as text, as typing it would (the number at
//!   the pull's precision, the field's own unit and decimal mark kept), so the dialog's preview,
//!   its checks, its OK and the one command it makes stay the dialog's own.
//! - [`say`] writes a size said aloud into a handle's field the same way, in the field's own unit
//!   and within no limits of a pull's.
//! - A field holding a parameter or a formula is never rewritten: its handle is locked
//!   ([`Handle::locked`]), shown but not moved.
//!
//! The headset draws the handles, finds the hand on one and works out the pull (`vr-ui`'s
//! `handles`, with `solidcraft_vr::handles` for the maths). Nothing here knows about a headset.
//!
//! # A tool's handles
//!
//! A dialog gets handles by an arm in [`handles_of`]: from the dialog's kind and picks, the
//! [`Handle`]s it has now. Where they stand is display only, worked out from what the dialog
//! already knows (its picks, its values evaluated as the dialog evaluates them); what a pull
//! does to the design is whatever the dialog makes of the text. An arm for a field the dialog's
//! [`Dialog::primary`] does not name adds a [`Field`] and its place in [`field_mut`].

use cad_values::{Plane, Region2, Vec2, Vec3};
use solidcraft_engine::Sel;
use solidcraft_engine::doc::Document;
use solidcraft_engine::doc::expr::{Kind as ValueKind, unit_info};
use solidcraft_engine::geom::prelude::*;

use crate::SolveApp;
use crate::dialogs::{Dialog, Kind};
use crate::ui_kit::Literal;

/// Which of the open dialog's values a handle changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    /// The dialog's main value ([`Dialog::primary`]): an extrude's distance (its offset past the
    /// object it goes to, with one picked).
    Primary,
    /// An extrude's second distance (two sides).
    Second,
    /// An extrude's taper.
    Taper,
}

impl Field {
    /// Its name, as `vr.state` reports it.
    pub fn name(self) -> &'static str {
        match self {
            Field::Primary => "primary",
            Field::Second => "second",
            Field::Taper => "taper",
        }
    }
}

/// How big one of a field's own units is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    /// A length written in a unit `mm` millimetres long.
    Length { mm: f64 },
    /// An angle written in a unit `degrees` degrees big.
    Angle { degrees: f64 },
}

/// One closed line of an outline: its points in order (the design's units), and for each the way
/// it moves when the outline is pulled outward by one unit (in the outline's plane; longer than
/// one at a corner, so the sides on either side of it move out by one).
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub points: Vec<[f64; 3]>,
    pub outward: Vec<[f64; 3]>,
}

/// What a handle looks like and how it is pulled, in the design's own units.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// An arrow for a length: it stands on `at` and points along `axis` (length 1), the way the
    /// value grows; `at` moves `reach` along it for one of the value's units. `pushed`: it is
    /// pushed in instead (a Fillet's or a Chamfer's, pointing into the material): it stands
    /// behind `at`, its tip there, so it is seen outside pointing in.
    Arrow { at: [f64; 3], axis: [f64; 3], reach: f64, pushed: bool },
    /// An outline for an angle that leans a wall `height` tall: the far edge of the wall as it
    /// leans now (`loops`, the material on the left of each going round `normal`, so a piece is
    /// pulled outward along its direction × `normal`). Pulled outward by as much as the wall is
    /// tall, the angle is 45°.
    Outline { loops: Vec<Loop>, normal: [f64; 3], height: f64 },
}

/// One handle of the open dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct Handle {
    pub field: Field,
    /// The field's label in the dialog ("Distance").
    pub label: &'static str,
    pub shape: Shape,
    /// What the field holds as typed: its number, and its unit and decimal mark as written.
    /// `None` for a parameter or a formula, which no handle moves.
    pub number: Option<Literal>,
    /// How big the field's unit is.
    pub unit: Unit,
    /// The least and the most a pull takes the value to, in the field's own unit (a typed value
    /// is not limited).
    pub limits: (f64, f64),
    /// The value as the readout shows it ("12.5 mm").
    pub text: String,
}

impl Handle {
    /// The field holds a parameter or a formula: the handle is shown, and not moved.
    pub fn locked(&self) -> bool {
        self.number.is_none()
    }
}

/// How fine the boundaries the outlines follow are taken (the design's units).
const BOUNDARY_TOLERANCE: f64 = 1e-2;

/// The most points the outlines of one dialog hold: a longer boundary is taken every so-many-th
/// point.
const MAX_POINTS: usize = 1024;

/// The most edges of a face chained into its boundary.
const MAX_EDGES: usize = 2048;

/// How long a corner's way out is at most (a sharp corner's would have no end).
const MAX_MITRE: f64 = 4.0;

/// What a dialog's picks give its handles: worked out once for the picks, the design and the
/// world shown, and kept while they stay the same.
#[derive(Clone, Debug)]
struct Base {
    /// The picks' middle, on their plane.
    centre: Vec3,
    /// The plane's normal: a sketch's own, a face's out of the material.
    normal: Vec3,
    /// The picks' boundary on the plane, the material on the left of each line going round the
    /// normal: with each point its way out.
    loops: Vec<(Vec<Vec3>, Vec<Vec3>)>,
    /// How far the boundary may move in and out before it closes ([`crate::canvas::taper_radii`]).
    radii: (f64, f64),
}

/// What a [`Base`] was worked out for.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    design: u64,
    revision: u64,
    world: usize,
    picks: Vec<Sel>,
}

/// What a largest size that fits was named for: a Fillet's or a Chamfer's picks (as a [`Key`])
/// and which of the two it is.
#[derive(Clone, Debug, PartialEq)]
struct FitKey {
    picks: Key,
    chamfer: bool,
    ctype: usize,
}

/// How the headset's tangent-chain preset stands for the open Fillet or Chamfer
/// ([`Handles::follow_chain`]).
#[derive(Clone, Debug, Default, PartialEq)]
struct Chain {
    /// What the preset last set the box to.
    set: Option<bool>,
    /// The box was changed by hand since: the preset leaves it alone until the dialog closes.
    by_hand: bool,
    /// The hand picks last counted, and how many edges they are ([`picked_count`]): counted
    /// again only when they change.
    counted: Option<(Vec<Sel>, usize)>,
}

/// The open dialog's handles, with what its picks give them kept between frames
/// ([`Handles::describe`]).
#[derive(Default)]
pub struct Handles {
    base: Option<(Key, Option<Base>)>,
    /// Where the open dialog's arrows stand in place of its picks' middle ([`Handles::stand_at`]).
    stand: Option<Vec3>,
    /// The way the open dialog's arrow points in place of its own ([`Handles::point_along`]).
    toward: Option<Vec3>,
    /// Where a Fillet's or a Chamfer's arrow stands on its first edge and the way out of the
    /// material there, for the picks it was worked out for.
    edge: Option<(Key, Option<(Vec3, Vec3)>)>,
    /// The largest size the open Fillet or Chamfer can make with its picks, as its preview's
    /// refusal named it (mm): a pull stops there.
    fit: Option<(FitKey, f64)>,
    chain: Chain,
    /// A fillet's own options, kept aside while it is a chamfer ([`Handles::switch_blend`]).
    fillet_extra: Option<serde_json::Map<String, serde_json::Value>>,
}

/// The least a pull takes a fillet's radius or a chamfer's distance to (mm): a size of nothing
/// is none to make.
const LEAST_BLEND: f64 = 0.1;

impl Handles {
    /// The handles of the dialog that is open now, as its picks and values stand: none without a
    /// dialog that has handles, while its picks are missing, while a value does not evaluate, or
    /// while its OK computes.
    pub fn describe(&mut self, app: &SolveApp) -> Vec<Handle> {
        if app.dialog.is_none() {
            self.stand = None;
            self.toward = None;
            self.fillet_extra = None;
        }
        let Some(d) = app.dialog.as_ref().filter(|_| app.applying.is_none()) else {
            self.base = None;
            return Vec::new();
        };
        handles_of(app, d, self).unwrap_or_default()
    }

    /// The open dialog's arrows stand over `at` (the design's units) from now on, in place of its
    /// picks' middle: where a hand took hold of the profile or face it pulled out to start the
    /// extrude (docs/vr.md, "Pulling a profile out"), so the arrow is under the hand and stays
    /// there for further pulls. The point is taken on the picks' plane. It lasts while a dialog is
    /// open; `None` puts the arrows back on the middle. Display only: what is extruded, and how
    /// far, is the dialog's.
    pub fn stand_at(&mut self, at: Option<[f64; 3]>) {
        self.stand = at.map(|p| Vec3::new(p[0], p[1], p[2])).filter(|p| p.is_finite());
    }

    /// The open Fillet's or Chamfer's arrow points along `axis` (made length 1) from now on, from
    /// where it stands ([`Handles::stand_at`]), in place of into the material at its first edge:
    /// into the edge or the corner a hand pulled to start it (docs/vr.md, "Pulling an edge or a
    /// corner round"). It lasts while a dialog is open; `None` gives the arrow its own
    /// way back. Display only, as where it stands is.
    pub fn point_along(&mut self, axis: Option<[f64; 3]>) {
        self.toward = axis.map(|p| Vec3::new(p[0], p[1], p[2])).and_then(|p| p.normalized()).filter(|p| p.is_finite());
    }

    /// Where a Fillet's or a Chamfer's arrow stands on the first edge of `d`'s picks and the way
    /// out of the material there ([`edge_of`]), worked out again only when the picks, the design
    /// or the world shown changed.
    fn edge(&mut self, app: &SolveApp, d: &Dialog) -> Option<(Vec3, Vec3)> {
        let picks = d.inputs.first().map(|i| i.items.as_slice()).unwrap_or_default();
        let key = key_of(app, picks);
        if !self.edge.as_ref().is_some_and(|(k, _)| *k == key) {
            self.edge = Some((key, edge_of(app, picks)));
        }
        self.edge.as_ref().and_then(|(_, at)| *at)
    }

    /// The largest size the open Fillet or Chamfer (`key`) can make, in mm: what its preview's
    /// refusal named (`kernel::named_fit`, "the largest radius that fits is 3.2 mm") once the
    /// preview of a size `size` (mm) larger than that has come back, and kept for those picks
    /// after, while smaller sizes build. Forgotten when the picks, the design or the tool change.
    fn fit(&mut self, app: &SolveApp, key: FitKey, size: f64) -> Option<f64> {
        if self.fit.as_ref().is_some_and(|(k, _)| *k != key) {
            self.fit = None;
        }
        let named = if app.preview.busy { None } else { app.preview.error.as_deref().and_then(solidcraft_engine::kernel::named_fit) };
        if let Some(most) = named.filter(|most| *most < size) {
            self.fit = Some((key, most));
        }
        self.fit.as_ref().map(|(_, most)| *most)
    }

    /// The headset's tangent-chain preset (docs/vr.md, "Pulling an edge or a corner round";
    /// `vr_settings::TangentChain`), asked each headset frame: while a new Fillet or Chamfer is
    /// open and the preset is `automatic`, its Tangent Chain box follows how many edges are
    /// picked, ticked for one and unticked for more (a corner's edges; a face, which stands for
    /// all of its edges), the edges taken again as the box's own change takes them
    /// (`Dialog::sync_fillet_chain`), until the box is changed by hand. Whichever came first, the
    /// picks or the tool. Not for a feature being edited, which keeps its saved choice. Only the
    /// headset's frame asks this: the desktop's Fillet and the commands keep the tool's own.
    /// Whether the box was changed now.
    pub fn follow_chain(&mut self, app: &mut SolveApp, automatic: bool) -> bool {
        let Some(d) = app.dialog.as_mut().filter(|d| matches!(d.kind, Kind::Fillet { .. })) else {
            self.chain = Chain::default();
            return false;
        };
        if !automatic || self.chain.by_hand || d.editing.is_some() || app.applying.is_some() {
            return false;
        }
        let now = matches!(d.kind, Kind::Fillet { chain: true, .. });
        if self.chain.set.is_some_and(|set| set != now) {
            self.chain.by_hand = true;
            return false;
        }
        let count = match &self.chain.counted {
            Some((picks, count)) if *picks == d.picked_edges => *count,
            _ => {
                let count = picked_count(&app.session, &d.picked_edges);
                self.chain.counted = Some((d.picked_edges.clone(), count));
                count
            }
        };
        let want = count <= 1;
        self.chain.set = Some(want);
        if now == want {
            return false;
        }
        if let Kind::Fillet { chain, .. } = &mut d.kind {
            *chain = want;
        }
        d.sync_fillet_chain(&app.session);
        true
    }

    /// The open Fillet becomes a Chamfer, or the Chamfer a Fillet (docs/vr.md, "Pulling an edge or
    /// a corner round": X while the grip pulls): the same dialog, with its edges, its Tangent
    /// Chain and its size (a radius becomes the chamfer's distance, and back). A fillet's own
    /// options (its type, its fit, its corners) are kept aside while it is a chamfer, which takes
    /// none of them, and come back with the fillet. What it is now: `Some(true)` a chamfer,
    /// `Some(false)` a fillet; `None` with no new Fillet or Chamfer open, or while its OK computes.
    pub fn switch_blend(&mut self, app: &mut SolveApp) -> Option<bool> {
        if app.applying.is_some() {
            return None;
        }
        let d = app.dialog.as_mut().filter(|d| d.editing.is_none())?;
        let Kind::Fillet { chamfer, .. } = &mut d.kind else { return None };
        *chamfer = !*chamfer;
        let now = *chamfer;
        if now {
            let chain = d.extra.remove("tangent_chain");
            self.fillet_extra = Some(std::mem::take(&mut d.extra));
            if let Some(chain) = chain {
                d.extra.insert("tangent_chain".into(), chain);
            }
        } else if let Some(own) = self.fillet_extra.take() {
            for (key, value) in own {
                d.extra.entry(key).or_insert(value);
            }
        }
        d.error = None;
        Some(now)
    }

    /// What the picks of the dialog's first input give its handles, worked out again only when
    /// the picks, the design or the world shown changed.
    fn base(&mut self, app: &SolveApp, d: &Dialog) -> Option<&Base> {
        let picks = d.inputs.first().map(|i| i.items.as_slice()).unwrap_or_default();
        let world = std::sync::Arc::as_ptr(&crate::open_meshing::session_world(&app.session)) as usize;
        let (design, revision) = (app.session.uid, app.session.revision);
        let same = self.base.as_ref().is_some_and(|(k, _)| k.design == design && k.revision == revision && k.world == world && k.picks == picks);
        if !same {
            self.base = Some((Key { design, revision, world, picks: picks.to_vec() }, base_of(app, picks)));
        }
        self.base.as_ref().and_then(|(_, base)| base.as_ref())
    }
}

/// [`Handles::describe`] without anything kept: for a single look.
pub fn describe(app: &SolveApp) -> Vec<Handle> {
    Handles::default().describe(app)
}

/// Whether the open dialog's preview is still being worked out: a pull writes its values less
/// often meanwhile.
pub fn busy(app: &SolveApp) -> bool {
    app.preview.busy
}

/// The handles of `d` by its kind. `None`: none now.
fn handles_of(app: &SolveApp, d: &Dialog, kept: &mut Handles) -> Option<Vec<Handle>> {
    match &d.kind {
        Kind::Extrude { .. } => {
            let stand = kept.stand;
            let base = kept.base(app, d)?;
            extrude(app, d, base, stand)
        }
        Kind::Fillet { .. } => blend(app, d, kept),
        _ => None,
    }
}

/// A fillet's radius or a chamfer's (first) distance: an arrow pushed in at the dialog's first
/// edge picked, at the edge's exact point nearest the pick, pointing into the material there
/// (against the outward normals of the faces that meet at the edge, added up), so pushing it in
/// makes the size bigger and pulling it out smaller, back to the sharp edge; its point as far in
/// as the size is, the arrow standing behind it outside the material (`pushed`). For a tool
/// started by pulling an edge or a corner round it stands where the hand took hold and points
/// in the way given ([`Handles::stand_at`], [`Handles::point_along`]). A pull goes no lower than
/// [`LEAST_BLEND`], and no higher than the largest size the tool's preview named as fitting
/// ([`Handles::fit`]): the value stops there instead of the tool refusing it. The same for a
/// chamfer, so X switching the two mid-pull keeps the feel.
fn blend(app: &SolveApp, d: &Dialog, kept: &mut Handles) -> Option<Vec<Handle>> {
    let Kind::Fillet { radius, chamfer, ctype, .. } = &d.kind else { return None };
    let doc = &app.session.doc;
    let (number, unit) = number_of(doc, radius, ValueKind::Length);
    let Unit::Length { mm } = unit else { return None };
    let size =
        if radius.trim().is_empty() { 0.0 } else { crate::length_input::eval(doc, radius, ValueKind::Length).ok().filter(|v| v.is_finite())? };
    let (base, axis) = match (kept.stand, kept.toward) {
        (Some(at), Some(toward)) => (at, toward),
        _ => kept.edge(app, d).map(|(at, outward)| (at, -outward))?,
    };
    let picks = d.inputs.first().map(|i| i.items.as_slice()).unwrap_or_default();
    let key = FitKey { picks: key_of(app, picks), chamfer: *chamfer, ctype: *ctype };
    let most = kept.fit(app, key, size).map_or(f64::INFINITY, |most| most / mm);
    let label = match (*chamfer, *ctype) {
        (false, _) => "Radius",
        (true, 0) => "Distance",
        (true, _) => "Distance 1",
    };
    Some(vec![Handle {
        field: Field::Primary,
        label,
        shape: Shape::Arrow { at: point(base + axis * size), axis: point(axis), reach: mm, pushed: true },
        number,
        unit,
        limits: (LEAST_BLEND / mm, most),
        text: shown(doc, radius, ValueKind::Length),
    }])
}

/// What [`Handles`] keeps worked out for the picks `picks` is worked out for: the design, its
/// revision, the world shown and the picks.
fn key_of(app: &SolveApp, picks: &[Sel]) -> Key {
    let world = std::sync::Arc::as_ptr(&crate::open_meshing::session_world(&app.session)) as usize;
    Key { design: app.session.uid, revision: app.session.revision, world, picks: picks.to_vec() }
}

/// Where a Fillet's or a Chamfer's arrow stands: on the first edge among `picks`, at the edge's
/// point nearest the pick on its exact curve (`kernel::point_closest`), and the way out of the
/// material there, from the exact faces that meet at the edge (`vr_grab::rounding_of`). `None`
/// without an edge picked (faces alone), or where it cannot be told.
fn edge_of(app: &SolveApp, picks: &[Sel]) -> Option<(Vec3, Vec3)> {
    use solidcraft_engine::kernel::{Members, point_closest};
    let world = crate::open_meshing::session_world(&app.session);
    picks.iter().find_map(|pick| {
        let Sel::Edge { body, index, point } = pick else { return None };
        let b = world.body(body)?;
        let on = point_closest(*point, &b.body, Members::Edges(&[*index])).ok().flatten().filter(|c| c.to.is_finite())?;
        let touched = crate::vr_grab::Touched::Edge { body: body.clone(), index: *index, at: [on.to.x, on.to.y, on.to.z] };
        let rounding = crate::vr_grab::rounding_of(b, &touched)?;
        let [x, y, z] = rounding.at;
        let [u, v, w] = rounding.outward;
        Some((Vec3::new(x, y, z), Vec3::new(u, v, w)))
    })
}

/// How many edges a Fillet's or a Chamfer's hand picks `picked` are, for the tangent-chain preset
/// ([`Handles::follow_chain`]): an edge once (the pieces a seam splits it into are one pick, as a
/// click takes them), a face as several (it stands for all of its edges).
fn picked_count(s: &solidcraft_engine::Session, picked: &[Sel]) -> usize {
    let mut seen: Vec<Sel> = Vec::new();
    let mut count = 0;
    for pick in picked {
        if seen.iter().any(|x| crate::selection::same_item(x, pick)) {
            continue;
        }
        count += if matches!(pick, Sel::Face { .. }) { 2 } else { 1 };
        seen.extend(crate::viewport::grouped_selection(s, pick));
        seen.push(pick.clone());
    }
    count
}

/// An extrude's handles (Press Pull's extrude too): an arrow on the middle of its picks at its
/// far end for its distance (with an object to go to: for its offset past the object), one the
/// other way for its second distance (two sides), and its far end's outline for its taper (one
/// side, once it has a height). None through everything (Extent All): there is no distance to
/// pull. The arrows stand over the picks' middle, or over `stand` taken onto the picks' plane
/// ([`Handles::stand_at`]).
fn extrude(app: &SolveApp, d: &Dialog, base: &Base, stand: Option<Vec3>) -> Option<Vec<Handle>> {
    let Kind::Extrude { distance, direction, distance2, taper, taper2, thin, offset_start, symmetric_offset, to_offset, start, all, .. } = &d.kind
    else {
        return None;
    };
    let doc = &app.session.doc;
    let n = base.normal;
    let centre = stand.map(|at| at - n * n.dot(at - base.centre)).filter(|at| at.is_finite()).unwrap_or(base.centre);
    let plane = Plane::from_normal(centre, n)?;
    let two_sided = crate::dialogs::two_sided(*direction);
    // The tapers the window sends, as the build gets them (`canvas`): none where it offers none,
    // the second only with two sides.
    let tapers = match (crate::dialogs::extrude_taper_shown(*direction, *thin, *offset_start && *symmetric_offset), two_sided) {
        (false, _) => ["", ""],
        (true, false) => [taper.as_str(), ""],
        (true, true) => [taper.as_str(), taper2.as_str()],
    };
    // Where the extrude starts above its picks, as the window's own arrow has it.
    let from = crate::canvas::from_slope_height(app, d, &plane, centre, *all, tapers, two_sided)
        .or_else(|| crate::canvas::reference_height(app, d, solidcraft_engine::doc::ObjectEnd::From, &plane, centre))
        .unwrap_or(0.0);
    let offset = if start.trim().is_empty() { 0.0 } else { crate::length_input::eval(doc, start, ValueKind::Length).ok()? };
    let lift = n * (from + offset);
    let foot = centre + lift;
    let to_object = d.inputs.iter().any(|input| input.label == "To Object");
    let to_span =
        Plane::from_normal(foot, n).and_then(|plane| crate::canvas::reference_height(app, d, solidcraft_engine::doc::ObjectEnd::To, &plane, foot));
    // With an object to go to, the value is the offset past it; before it is picked, and through
    // everything, there is nothing to pull.
    if (to_object && to_span.is_none()) || (*all && to_span.is_none()) {
        return None;
    }
    let sign = match to_span {
        Some(span) if span < 0.0 => -1.0,
        Some(_) => 1.0,
        None if matches!(*direction, 1 | crate::dialogs::TWO_SIDES_REVERSED) => -1.0,
        None => 1.0,
    };
    // A symmetric extrude's distance is the whole of it (or a side's, in an older design).
    let half = if to_span.is_none() && *direction == 2 {
        d.extra
            .get("convention")
            .cloned()
            .and_then(|v| serde_json::from_value::<solidcraft_engine::doc::ExtrudeConvention>(v).ok())
            .unwrap_or(solidcraft_engine::doc::ExtrudeConvention::TotalDistance)
            .symmetric_half_distance(1.0)
    } else {
        1.0
    };
    let baseline = to_span.map_or(0.0, f64::abs);
    let (label, text) = if to_object { ("To Offset", to_offset) } else { ("Distance", distance) };
    let length = if text.trim().is_empty() { 0.0 } else { crate::length_input::eval(doc, text, ValueKind::Length).ok().filter(|v| v.is_finite())? };
    let axis = n * sign;
    // How far the far end is from the start, along the axis.
    let total = length * half + baseline;
    let top = foot + axis * total;
    let mut out = Vec::new();
    let (number, unit) = number_of(doc, text, ValueKind::Length);
    let Unit::Length { mm } = unit else { return None };
    out.push(Handle {
        field: Field::Primary,
        label,
        shape: Shape::Arrow { at: point(top), axis: point(axis), reach: mm * half, pushed: false },
        number,
        unit,
        limits: (f64::NEG_INFINITY, f64::INFINITY),
        text: shown(doc, text, ValueKind::Length),
    });
    // Two sides: the second distance the other way from the first side's.
    if two_sided && let Some(second) = crate::length_input::eval(doc, distance2, ValueKind::Length).ok().filter(|v| v.is_finite()) {
        let axis2 = if sign < 0.0 { n } else { -n };
        let (number, unit) = number_of(doc, distance2, ValueKind::Length);
        if let Unit::Length { mm } = unit {
            out.push(Handle {
                field: Field::Second,
                label: "Distance 2",
                shape: Shape::Arrow { at: point(foot + axis2 * second), axis: point(axis2), reach: mm, pushed: false },
                number,
                unit,
                limits: (f64::NEG_INFINITY, f64::INFINITY),
                text: shown(doc, distance2, ValueKind::Length),
            });
        }
    }
    // One side with a height: its far end's outline leans its walls.
    let height = total.abs();
    if *direction < 2 && height > 1e-9 && !base.loops.is_empty() {
        let angle = crate::length_input::eval(doc, taper, ValueKind::Angle).ok().filter(|v| v.is_finite()).unwrap_or(0.0);
        let lean = height * angle.clamp(-MAX_LEAN, MAX_LEAN).tan();
        let shift = lift + axis * total;
        let loops = base
            .loops
            .iter()
            .map(|(points, outward)| Loop {
                points: points.iter().zip(outward).map(|(p, out)| point(*p + shift + *out * lean)).collect(),
                outward: outward.iter().map(|out| point(*out)).collect(),
            })
            .collect();
        let (number, unit) = number_of(doc, taper, ValueKind::Angle);
        if let Unit::Angle { degrees } = unit {
            let (least, most) = crate::canvas::taper_limits(base.radii, height);
            out.push(Handle {
                field: Field::Taper,
                label: "Taper Angle",
                shape: Shape::Outline { loops, normal: point(n), height },
                number,
                unit,
                limits: (least / degrees, most / degrees),
                text: shown(doc, taper, ValueKind::Angle),
            });
        }
    }
    Some(out)
}

/// The steepest lean an outline is drawn at (radians): short of a right angle, where the far edge
/// would be nowhere.
const MAX_LEAN: f64 = 1.553_343;

/// What a `kind` of field holding `text` holds as typed, and how big its unit is: a plain number
/// with its unit as written (a bare length is in the design's unit, a bare angle in degrees; an
/// empty field is nothing of the design's unit), or no number for a parameter, a formula or a
/// number in a unit of another kind.
fn number_of(doc: &Document, text: &str, kind: ValueKind) -> (Option<Literal>, Unit) {
    let design = crate::length_input::unit(doc);
    let bare = match kind {
        ValueKind::Angle => Unit::Angle { degrees: 1.0 },
        _ => Unit::Length { mm: unit_info(design).map_or(1.0, |(_, mm)| mm) },
    };
    if text.trim().is_empty() {
        let unit = if kind == ValueKind::Angle { " deg".to_string() } else { format!(" {design}") };
        return (Some(Literal { number: 0.0, unit, comma: false }), bare);
    }
    let Some(literal) = crate::ui_kit::literal(&crate::params_dialog::DocExpressions, text) else { return (None, bare) };
    match (unit_info(literal.unit.trim()), kind) {
        (Some((ValueKind::Unitless, _)), _) => (Some(literal), bare),
        (Some((ValueKind::Length, mm)), ValueKind::Length) => (Some(literal), Unit::Length { mm }),
        (Some((ValueKind::Angle, radians)), ValueKind::Angle) => (Some(literal), Unit::Angle { degrees: radians.to_degrees() }),
        _ => (None, bare),
    }
}

/// A field's value as the readout shows it: as typed where it is a plain number, else what it
/// comes to, in the design's unit (degrees for an angle); the text itself where it comes to
/// nothing.
fn shown(doc: &Document, text: &str, kind: ValueKind) -> String {
    let typed = text.trim();
    if number_of(doc, text, kind).0.is_some() && !typed.is_empty() {
        return typed.to_string();
    }
    match (crate::length_input::eval(doc, text, kind), kind) {
        _ if typed.is_empty() && kind == ValueKind::Angle => "0 deg".to_string(),
        _ if typed.is_empty() => crate::length_input::shown(doc, 0.0),
        (Ok(radians), ValueKind::Angle) if radians.is_finite() => {
            let degrees = format!("{:.3}", radians.to_degrees());
            format!("{} deg", degrees.trim_end_matches('0').trim_end_matches('.'))
        }
        (Ok(mm), _) if mm.is_finite() => crate::length_input::shown(doc, mm),
        _ => typed.to_string(),
    }
}

fn point(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// The field `field` of `d` to write, and what kind of value it holds. `None`: the dialog has no
/// such field now.
fn field_mut(d: &mut Dialog, field: Field) -> Option<(&mut String, ValueKind)> {
    match field {
        Field::Primary => d.primary().map(|(_, kind, text)| (text, kind)),
        Field::Second => match &mut d.kind {
            Kind::Extrude { distance2, .. } => Some((distance2, ValueKind::Length)),
            _ => None,
        },
        Field::Taper => match &mut d.kind {
            Kind::Extrude { taper, .. } => Some((taper, ValueKind::Angle)),
            _ => None,
        },
    }
}

/// A hand pulled `field`'s handle to `value` (the field's own unit), kept to `precision`: the
/// field takes it as text, as typing it would, its unit and decimal mark as they were, and the
/// dialog goes on from there (its preview, its checks, its OK). Whether the field holds the value
/// now: not while there is no such field, while it holds a parameter or a formula (never
/// rewritten), while the dialog's OK computes, or for a value that is not a number.
pub fn drive(app: &mut SolveApp, field: Field, value: f64, precision: f64) -> bool {
    if !value.is_finite() || app.applying.is_some() {
        return false;
    }
    let doc = app.session.doc.clone();
    let Some(d) = app.dialog.as_mut() else { return false };
    let changed = {
        let Some((text, kind)) = field_mut(d, field) else { return false };
        let (Some(literal), _) = number_of(&doc, text, kind) else { return false };
        let written = crate::ui_kit::scrub_text(value, precision, &literal);
        let changed = written != *text;
        if changed {
            *text = written;
        }
        changed
    };
    // What typing into the field does besides: a taper typed is one the extrude has; a distance
    // typed ends Extent All.
    if changed && let Kind::Extrude { taper_present, all, .. } = &mut d.kind {
        match field {
            Field::Taper => *taper_present = true,
            Field::Primary => *all = false,
            Field::Second => {}
        }
    }
    true
}

/// Why a size said aloud did not go into a field ([`say`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsaid {
    /// The field holds an angle and a length was said.
    WantsAngle,
    /// The field holds a length and an angle was said.
    WantsLength,
    /// The field holds a parameter or a formula: typed, never rewritten.
    Formula,
    /// The dialog has no such field now, or its OK computes.
    Gone,
}

impl Unsaid {
    /// What the user is told of it.
    pub fn words(self) -> Option<&'static str> {
        match self {
            Unsaid::WantsAngle => Some(solidcraft_ui_text::tr("vr.spoken_wants_angle")),
            Unsaid::WantsLength => Some(solidcraft_ui_text::tr("vr.spoken_wants_length")),
            Unsaid::Formula => Some(solidcraft_ui_text::tr("vr.scrub_formula")),
            Unsaid::Gone => None,
        }
    }
}

/// A `value` said in `said` (a unit as an expression writes it: "mm", "in", "deg") as a number of
/// the field's own unit. With no unit said a length is in the field's unit already, and an angle
/// is in degrees.
pub fn in_unit(value: f64, said: Option<&str>, own: Unit) -> Result<f64, Unsaid> {
    match (said.and_then(unit_info), own) {
        (None, Unit::Length { .. }) => Ok(value),
        (None, Unit::Angle { degrees }) => Ok(value / degrees),
        (Some((ValueKind::Length, said)), Unit::Length { mm }) => Ok(value * said / mm),
        (Some((ValueKind::Angle, radians)), Unit::Angle { degrees }) => Ok(value * radians.to_degrees() / degrees),
        (Some(_), Unit::Length { .. }) => Err(Unsaid::WantsLength),
        (Some(_), Unit::Angle { .. }) => Err(Unsaid::WantsAngle),
    }
}

/// What `value` is kept to so that [`crate::ui_kit::scrub_text`] writes all of its decimals, six
/// at most, and no zeros after them.
pub fn said_precision(value: f64) -> f64 {
    let places = (0..6).find(|places| {
        let step = 10f64.powi(-places);
        ((value / step).round() * step - value).abs() < 5e-7
    });
    // A little over the power of ten: its logarithm never rounds up to one decimal more.
    1.000_1 * 10f64.powi(-places.unwrap_or(6))
}

/// Whether a round thing's size is given as its radius or as its diameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    Radius,
    Diameter,
}

impl Round {
    /// Which of the two a field holds by its label, the row's own as the dialogs give it (English,
    /// "End Radius", or a text's key, "ui.top_diameter"): its last word says it, a number after it
    /// left out ("Radius 2"). `None` where that word is neither, or is translated already.
    pub fn of_label(label: &str) -> Option<Round> {
        let last = label.rsplit(|c: char| !c.is_alphabetic()).find(|word| !word.is_empty())?;
        match last.to_lowercase().as_str() {
            "radius" => Some(Round::Radius),
            "diameter" | "ø" => Some(Round::Diameter),
            _ => None,
        }
    }

    /// Which of the two `field`'s handle holds, as the open dialog stands (a fillet by its chord's
    /// length holds neither).
    pub fn of_handle(app: &mut SolveApp, field: Field) -> Option<Round> {
        match field {
            Field::Primary => Round::of_label(app.dialog.as_mut()?.primary()?.0),
            Field::Second | Field::Taper => None,
        }
    }

    /// What a size said as `self` is multiplied by for a field that holds `held`; as said where
    /// that is not known.
    pub fn factor(self, held: Option<Round>) -> f64 {
        match (self, held) {
            (Round::Radius, Some(Round::Diameter)) => 2.0,
            (Round::Diameter, Some(Round::Radius)) => 0.5,
            _ => 1.0,
        }
    }
}

/// A size said aloud for `field`'s handle: `value` in the unit `unit` ([`in_unit`]; `None` where
/// none was said) goes into the field as typing it would, in the field's own unit ([`drive`]), and
/// is not held to what a pull is held to. What the field holds now, or why it does not take it.
pub fn say(app: &mut SolveApp, field: Field, value: f64, unit: Option<&str>) -> Result<String, Unsaid> {
    let doc = app.session.doc.clone();
    let held = |app: &mut SolveApp| {
        let (text, kind) = field_mut(app.dialog.as_mut()?, field)?;
        Some((text.trim().to_string(), number_of(&doc, text, kind)))
    };
    let Some((_, (literal, own))) = held(app) else { return Err(Unsaid::Gone) };
    if literal.is_none() {
        return Err(Unsaid::Formula);
    }
    let value = in_unit(value, unit, own)?;
    if !drive(app, field, value, said_precision(value)) {
        return Err(Unsaid::Gone);
    }
    held(app).map(|(text, _)| text).ok_or(Unsaid::Gone)
}

/// What `picks` (a dialog's first input) give its handles: the middle of the profiles of one
/// sketch with their merged boundary, a planar face's middle with its boundary, or the middle of
/// sketch curves (a thin extrude's; no boundary). `None` for other picks.
fn base_of(app: &SolveApp, picks: &[Sel]) -> Option<Base> {
    let world = crate::open_meshing::session_world(&app.session);
    match picks.first()? {
        Sel::Profile { sketch, .. } => {
            let solved = world.sketch(*sketch)?;
            let plane = crate::canvas::profile_plane(app, *sketch)?;
            let picked: Vec<&Region2> = picks
                .iter()
                .filter_map(|pick| match pick {
                    Sel::Profile { sketch: id, index } if id == sketch => solved.profiles.get(*index).map(|p| &p.region),
                    _ => None,
                })
                .collect();
            let regions: Vec<Region2> = picked.iter().map(|r| (*r).clone()).collect();
            let merged = solidcraft_engine::sketch::merge_regions(&regions);
            let mut loops = Vec::new();
            for region in &merged {
                loops.push(turned(region.outer.polyline(BOUNDARY_TOLERANCE).into_vec(), true));
                loops.extend(region.holes.iter().map(|hole| turned(hole.polyline(BOUNDARY_TOLERANCE).into_vec(), false)));
            }
            based(&plane, loops, None, crate::canvas::taper_radii(&picked))
        }
        Sel::Face { body, index, point } => {
            let (origin, normal) = crate::dialogs::planar_face(&app.session, body, *index)?;
            let plane = Plane::from_normal(origin, normal)?;
            let mesh = world.body(body)?.mesh();
            let face = u32::try_from(*index).ok()?;
            // The face's own edges as they are drawn: its boundary, for display.
            let edges: Vec<Vec<Vec2>> = mesh
                .edges
                .iter()
                .zip(&mesh.edge_faces)
                .filter(|(_, faces)| faces.contains(&face))
                .take(MAX_EDGES)
                .map(|(points, _)| points.iter().map(|p| plane.to_local(*p)).collect())
                .collect();
            let mut loops = chained(edges);
            // The longest way round is the face's outside; the others are its holes.
            let outer = (0..loops.len()).max_by(|a, b| area2(&loops[*a]).abs().total_cmp(&area2(&loops[*b]).abs()));
            loops = loops.into_iter().enumerate().map(|(i, l)| turned(l, Some(i) == outer)).collect();
            based(&plane, loops, Some(*point), (f64::INFINITY, f64::INFINITY))
        }
        Sel::SketchCurve { id, sketch } => {
            let solved = match sketch {
                Some(sketch) => world.sketch(*sketch)?,
                None => world.sketches.iter().rev().map(|s| &**s).find(|s| s.sketch.curve_index(id).is_some())?,
            };
            let plane = crate::canvas::profile_plane(app, solved.feature)?;
            let points: Vec<Vec2> = picks
                .iter()
                .filter_map(|pick| match pick {
                    Sel::SketchCurve { id, .. } => solved.sketch.curve_index(id).map(|i| solved.sketch.polyline(i)),
                    _ => None,
                })
                .flatten()
                .collect();
            let middle = points.iter().fold(Vec2::default(), |sum, p| sum + *p) * (1.0 / points.len().max(1) as f64);
            let centre = plane.to_world(middle);
            centre.is_finite().then(|| Base { centre, normal: plane.normal(), loops: Vec::new(), radii: (f64::INFINITY, f64::INFINITY) })
        }
        _ => None,
    }
}

/// Twice the area `points` go round, positive going round counter-clockwise.
fn area2(points: &[Vec2]) -> f64 {
    let n = points.len();
    (0..n).map(|i| points[i].cross(points[(i + 1) % n])).sum()
}

/// `points` going round counter-clockwise (`outside`: a boundary's outside) or clockwise (a
/// hole's), so the material is on the left either way; points that repeat the one before taken
/// out.
fn turned(points: Vec<Vec2>, outside: bool) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(points.len());
    for p in points {
        if p.is_finite() && out.last().is_none_or(|last| last.dist(p) > 1e-9) {
            out.push(p);
        }
    }
    while out.len() > 1 && out.first().zip(out.last()).is_some_and(|(a, b)| a.dist(*b) <= 1e-9) {
        out.pop();
    }
    if (area2(&out) > 0.0) != outside {
        out.reverse();
    }
    out
}

/// The pieces `edges` (each a run of points) joined end to end into closed lines: an edge whose
/// end is where the line ends goes on from there, either way round, until the line is back at
/// its start. A line that does not close is left out.
fn chained(mut edges: Vec<Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    edges.retain(|e| e.len() >= 2);
    let size = edges.iter().flatten().fold(0.0_f64, |m, p| m.max(p.x.abs()).max(p.y.abs()));
    let tolerance = (size * 1e-7).max(1e-7);
    let mut loops = Vec::new();
    while let Some(mut line) = edges.pop() {
        while let (Some(first), Some(last)) = (line.first().copied(), line.last().copied()) {
            if line.len() > 2 && first.dist(last) <= tolerance {
                line.pop();
                loops.push(line);
                break;
            }
            let next = edges
                .iter()
                .position(|e| e.first().is_some_and(|p| p.dist(last) <= tolerance) || e.last().is_some_and(|p| p.dist(last) <= tolerance));
            let Some(next) = next else { break };
            let mut piece = edges.swap_remove(next);
            if piece.first().is_none_or(|p| p.dist(last) > tolerance) {
                piece.reverse();
            }
            line.extend(piece.into_iter().skip(1));
        }
    }
    loops
}

/// The [`Base`] of the closed lines `loops` on `plane` (each turned so the material is on its
/// left): their middle (the middle of what they enclose; `fallback`, or their points' mean, where
/// they enclose nothing), and each point's way out. Thinned to [`MAX_POINTS`].
fn based(plane: &Plane, loops: Vec<Vec<Vec2>>, fallback: Option<Vec3>, radii: (f64, f64)) -> Option<Base> {
    let mut loops: Vec<Vec<Vec2>> = loops.into_iter().filter(|l| l.len() >= 3).collect();
    let total: usize = loops.iter().map(Vec::len).sum();
    if total > MAX_POINTS {
        let every = total.div_ceil(MAX_POINTS);
        for line in &mut loops {
            let every = every.min(line.len() / 3).max(1);
            *line = line.iter().step_by(every).copied().collect();
        }
    }
    // The middle of the area: every line's share, a hole's taken off (it goes round the other way).
    let (mut twice, mut sum) = (0.0, Vec2::default());
    for line in &loops {
        for i in 0..line.len() {
            let (p, q) = (line[i], line[(i + 1) % line.len()]);
            let k = p.cross(q);
            twice += k;
            sum += (p + q) * k;
        }
    }
    let centre = if twice.abs() > 1e-12 {
        plane.to_world(sum * (1.0 / (3.0 * twice)))
    } else if let Some(fallback) = fallback {
        fallback
    } else {
        let count = loops.iter().map(Vec::len).sum::<usize>();
        if count == 0 {
            return None;
        }
        plane.to_world(loops.iter().flatten().fold(Vec2::default(), |s, p| s + *p) * (1.0 / count as f64))
    };
    if !centre.is_finite() {
        return None;
    }
    let loops = loops
        .into_iter()
        .map(|line| {
            let n = line.len();
            // Out of the material, across each piece: to its right.
            let across: Vec<Vec2> =
                (0..n).map(|i| (line[(i + 1) % n] - line[i]).normalized().map_or(Vec2::default(), |d| Vec2::new(d.y, -d.x))).collect();
            let outward = (0..n)
                .map(|i| {
                    let (before, after) = (across[(i + n - 1) % n], across[i]);
                    let mitre = (before + after) * (1.0 / (1.0 + before.dot(after)).max(2.0 / (MAX_MITRE * MAX_MITRE)));
                    plane.dir_to_world(mitre)
                })
                .collect();
            (line.iter().map(|p| plane.to_world(*p)).collect(), outward)
        })
        .collect();
    Some(Base { centre, normal: plane.normal(), loops, radii })
}
