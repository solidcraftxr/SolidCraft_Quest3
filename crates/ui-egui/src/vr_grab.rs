//! The headset's grab sphere (docs/vr.md, `solidcraft_vr::grab_sphere`): the bodies and sketches
//! it may touch, the exact measurements that say whether it touches a body, and which corner,
//! edge, face or sketch profile it is on ([`touched`], [`profile`]), which it lights and selects
//! as a pointer does (`vr_point::touch`).

use std::sync::Arc;

use cad_values::Vec3;
use solidcraft_engine::doc::{ModelBody, ModelState};
use solidcraft_engine::geom::Vec3Geom as _;

use crate::SolveApp;

/// Whether the sphere may be on something of the design now: no dialog is open, no tool runs and
/// no sketch is open. Those take the design's picks themselves.
pub fn can_grab(app: &SolveApp) -> bool {
    app.dialog.is_none() && app.tool.is_none() && crate::sketch_view::active_sketch(app).is_none()
}

/// The world the design view shows (the one [`touchable`] takes its bodies from): a world other
/// than the one it gave means its bodies may be others.
pub fn shown_world(app: &SolveApp) -> Arc<ModelState> {
    crate::open_meshing::shown_world(app)
}

/// The world the design view shows, and the places in its bodies of those the sphere may touch:
/// the ones a ray may point at (`view_pick`), shown, not faded outside the component active and
/// not a see-through frame member.
pub fn touchable(app: &SolveApp) -> (Arc<ModelState>, Vec<usize>) {
    let world = crate::open_meshing::shown_world(app);
    let active = crate::viewport::active_body_names(app);
    let bodies = world
        .bodies
        .iter()
        .enumerate()
        .filter(|(_, b)| app.body_visible(&b.name) && !crate::viewport::body_faded(app, b, &active) && !crate::viewport::frame_ghosted(app, b))
        .map(|(i, _)| i)
        .collect();
    (world, bodies)
}

/// The sketches whose closed shapes the sphere may be in ([`profile`]): the ones the design view
/// shows, as a pick takes their profiles.
pub fn sketches(app: &SolveApp) -> Vec<u64> {
    crate::viewport::visible_sketches(app)
}

fn vec3(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// The exact box of `body` (least and greatest corner, model units), grown by twice its record's
/// tolerance as `kernel::apart` grows it: the body lies inside it, so a ball farther than its
/// radius from the box cannot touch the body. Never the display mesh's box (a mesh body's
/// triangles are its geometry). `None` when it could not be measured: the box then rules nothing
/// out.
pub fn exact_box(body: &ModelBody) -> Option<([f64; 3], [f64; 3])> {
    let bb = body.body.exact_bounds().ok()?.inflated(2.0 * body.body.try_record().ok()?.tolerance);
    let (lo, hi) = ([bb.min.x, bb.min.y, bb.min.z], [bb.max.x, bb.max.y, bb.max.z]);
    lo.iter().chain(&hi).all(|v| v.is_finite()).then_some((lo, hi))
}

/// How far the point `at` (model units) is from the boundary of `body`, on its exact faces as
/// they are trimmed (the kernel's closest-point solve on the B-rep, never the display mesh); for a
/// mesh body, from its triangles, which are its geometry. `None` when it cannot be measured.
pub fn distance(body: &ModelBody, at: [f64; 3]) -> Option<f64> {
    if !at.iter().all(|v| v.is_finite()) {
        return None;
    }
    let p = vec3(at);
    let d = if body.body.is_mesh() {
        let mesh = body.mesh();
        let corner = |k: u32| mesh.positions.get(k as usize).copied();
        mesh.triangles
            .iter()
            .filter_map(|[a, b, c]| Some(solidcraft_engine::geom::compare::closest_on_triangle(p, corner(*a)?, corner(*b)?, corner(*c)?).dist(p)))
            .fold(f64::INFINITY, f64::min)
    } else {
        let faces: Vec<usize> = (0..body.body.face_count()).collect();
        solidcraft_engine::kernel::point_closest(p, &body.body, solidcraft_engine::kernel::Members::Faces(&faces)).ok()??.distance
    };
    d.is_finite().then_some(d)
}

/// Whether the point `at` (model units) is inside `body` or on its boundary, by the kernel's exact
/// classification (a cavity is outside). `None` when it cannot be told.
pub fn inside(body: &ModelBody, at: [f64; 3]) -> Option<bool> {
    if !at.iter().all(|v| v.is_finite()) {
        return None;
    }
    let class = body.body.classify_point(vec3(at)).ok()?;
    Some(class != solidcraft_engine::kernel::PointClass::Outside)
}

/// How much of the sphere's radius a corner is taken within: all of it, so a corner anywhere in
/// the sphere wins over the edges that meet there, and an edge wins over the faces (docs/vr.md,
/// "Selecting").
pub const CORE: f64 = 1.0;

/// What the grab sphere is on, decided on the exact geometry: of a body ([`touched`]), or a closed
/// shape of a sketch ([`profile`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Touched {
    /// An edge, by its index in the body's record, and its point nearest the sphere's middle.
    Edge { body: String, index: usize, at: [f64; 3] },
    /// A corner: the vertex at `at`, an end of the edge `edge`.
    Corner { body: String, edge: usize, at: [f64; 3] },
    /// A face, by its index in the body's record, and its point nearest the sphere's middle.
    Face { body: String, index: usize, at: [f64; 3] },
    /// A sketch's profile, by its index among the sketch's, and the foot of the sphere's middle
    /// on the sketch's plane, which lies in the profile.
    Profile { sketch: u64, index: usize, at: [f64; 3] },
}

impl Touched {
    /// The body it is of; none (the empty name) for a profile.
    pub fn body(&self) -> &str {
        match self {
            Touched::Edge { body, .. } | Touched::Corner { body, .. } | Touched::Face { body, .. } => body,
            Touched::Profile { .. } => "",
        }
    }

    /// Where it is touched (model units).
    pub fn at(&self) -> [f64; 3] {
        match self {
            Touched::Edge { at, .. } | Touched::Corner { at, .. } | Touched::Face { at, .. } | Touched::Profile { at, .. } => *at,
        }
    }

    /// Which comes first where the sphere is on several: a corner in its core, then an edge,
    /// then a face, then a profile (but a profile lying on a face comes before that face, as a
    /// pick has it: [`first`]).
    pub fn rank(&self) -> u8 {
        match self {
            Touched::Corner { .. } => 0,
            Touched::Edge { .. } => 1,
            Touched::Face { .. } => 2,
            Touched::Profile { .. } => 3,
        }
    }
}

/// Of what the sphere is on of the bodies (`piece`, with how far it is from the sphere's middle)
/// and the sketch profile it is in (`shape`, likewise), the one it is on: the body's corner or
/// edge; else the profile where it lies on the face or nearer than it (a sketch on a face means
/// its shape, as under a pick); else the face; else the profile.
pub fn first(piece: Option<(Touched, f64)>, shape: Option<(Touched, f64)>) -> Option<Touched> {
    match (piece, shape) {
        (Some((Touched::Face { .. }, face)), Some((shape, plane))) if plane <= face + 1e-6 * (1.0 + face.abs()) => Some(shape),
        (Some((piece, _)), _) => Some(piece),
        (None, shape) => shape.map(|(shape, _)| shape),
    }
}

/// The profile of the sketches `sketches` of `world` the ball at `centre` of `radius` (model
/// units) is in, with how far its plane is from the ball's middle: the middle within the radius
/// of the sketch's plane, and its foot on the plane inside a closed shape of the sketch, by the
/// solved profile's own region (what a pick asks it too), never a drawn outline. Of several, the
/// nearest plane, then the smallest shape (the innermost, as a pick takes it). The profile it was
/// in (`held`) is kept until the middle is `vr_point::HOLD` radii off the plane, while its foot
/// stays inside. `None` in no profile, or for a ball that is not one.
pub fn profile(world: &ModelState, sketches: &[u64], centre: [f64; 3], radius: f64, held: Option<&Touched>) -> Option<(Touched, f64)> {
    if !(centre.iter().all(|v| v.is_finite()) && radius.is_finite() && radius > 0.0) {
        return None;
    }
    use solidcraft_engine::geom::PlaneGeom as _;
    let p = vec3(centre);
    let mut best: Option<(f64, f64, Touched)> = None;
    for id in sketches {
        let Some(solved) = world.sketch(*id) else { continue };
        let normal = solved.plane.normal();
        let off = normal.dot(p - solved.plane.origin);
        if !(off.is_finite() && off.abs() <= radius * crate::vr_point::HOLD) {
            continue;
        }
        let foot = p - normal * off;
        let local = solved.plane.to_local(foot);
        for (index, shape) in solved.profiles.iter().enumerate() {
            let was = matches!(held, Some(Touched::Profile { sketch, index: i, .. }) if sketch == id && *i == index);
            if (off.abs() > radius && !was) || !shape.contains(local) {
                continue;
            }
            if best.as_ref().is_none_or(|(d, area, _)| (off.abs(), shape.area) < (*d, *area)) {
                best = Some((off.abs(), shape.area, Touched::Profile { sketch: *id, index, at: [foot.x, foot.y, foot.z] }));
            }
        }
    }
    best.map(|(distance, _, shape)| (shape, distance))
}

/// What the ball at `centre` of `radius` (model units) is on of `body`, with how far it is from
/// the ball's middle; `None` when it is on nothing of it that `filter` lets through. Everything
/// is measured on the body's exact geometry: its vertices as its record has them, its edges and
/// faces by the kernel's closest-point solve on their curves and trimmed surfaces
/// (`kernel::point_closest`), never the display mesh; a mesh body's triangles are its geometry,
/// and it is one face.
///
/// The order is the user's: the nearest corner in the sphere ([`CORE`] of its radius: all of it)
/// first; else the nearest edge the sphere reaches; else the nearest face it reaches. With one kind asked for, only that kind (a corner then anywhere
/// in the sphere). What it was on before (`held`) is kept a little longer, as the ray's hover
/// keeps a corner or an edge (`vr_point::HOLD` times its reach), unless something comes within
/// plain reach first. Which edges can be picked at all is the window's rule (a seam is none), as
/// the mesh carries it; nearness is never read from the mesh.
pub fn touched(
    body: &ModelBody,
    centre: [f64; 3],
    radius: f64,
    filter: crate::vr_settings::SelectFilter,
    held: Option<&Touched>,
) -> Option<(Touched, f64)> {
    use crate::vr_settings::SelectFilter;
    use solidcraft_engine::kernel::{Members, point_closest};
    if !(centre.iter().all(|v| v.is_finite()) && radius.is_finite() && radius > 0.0) {
        return None;
    }
    let (corners, edges, faces) = match filter {
        SelectFilter::All => (true, true, true),
        SelectFilter::Corners => (true, false, false),
        SelectFilter::Edges => (false, true, false),
        SelectFilter::Faces => (false, false, true),
        SelectFilter::Parts => return None,
    };
    let p = vec3(centre);
    let name = || body.name.clone();
    let held = held.filter(|h| h.body() == body.name);
    let hold = crate::vr_point::HOLD;
    let place = |q: Vec3| [q.x, q.y, q.z];
    if body.body.is_mesh() {
        let mesh = body.mesh();
        let corner = |k: u32| mesh.positions.get(k as usize).copied();
        let nearest = mesh
            .triangles
            .iter()
            .filter_map(|[a, b, c]| Some(solidcraft_engine::geom::compare::closest_on_triangle(p, corner(*a)?, corner(*b)?, corner(*c)?)))
            .map(|q| (q, q.dist(p)))
            .filter(|(_, d)| d.is_finite())
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        return (faces && nearest.1 <= radius).then(|| (Touched::Face { body: name(), index: 0, at: place(nearest.0) }, nearest.1));
    }
    let record = body.body.try_record().ok()?;
    let flags = body.mesh_in_place().0;
    let pickable: Vec<usize> = (0..record.edges.len()).filter(|e| flags.edge_pickable(*e)).collect();
    if corners {
        let reach = if filter == SelectFilter::Corners { radius } else { radius * CORE };
        // Every end of an edge that can be picked, as the window offers corners.
        let ends = pickable.iter().filter_map(|e| Some((*e, record.edges.get(*e)?))).flat_map(|(e, edge)| edge.vertices.map(|v| (e, v)));
        let near = ends
            .filter_map(|(e, v)| {
                let at = record.vertices.get(v as usize)?.point;
                let d = vec3(at).dist(p);
                d.is_finite().then_some((e, at, d))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((edge, at, d)) = near.filter(|(.., d)| *d <= reach) {
            return Some((Touched::Corner { body: name(), edge, at }, d));
        }
        if let Some(Touched::Corner { edge, at, .. }) = held {
            let d = vec3(*at).dist(p);
            if d <= reach * hold {
                return Some((Touched::Corner { body: name(), edge: *edge, at: *at }, d));
            }
        }
    }
    if edges && !pickable.is_empty() {
        let measure = |list: &[usize]| point_closest(p, &body.body, Members::Edges(list)).ok().flatten().filter(|c| c.distance.is_finite());
        let edge = |index: usize, c: solidcraft_engine::kernel::BodyDistance| (Touched::Edge { body: name(), index, at: place(c.to) }, c.distance);
        let was = match held {
            Some(Touched::Edge { index, .. }) if pickable.contains(index) => measure(&[*index]).map(|c| (*index, c)),
            _ => None,
        };
        if let Some(nearest) = measure(&pickable).filter(|c| c.distance <= radius) {
            // Which edge that is: each is measured on its own curve, the one it was on first.
            let as_near = nearest.distance + 1e-9 * (1.0 + nearest.distance) + record.tolerance;
            let mut best = was.filter(|(_, c)| c.distance <= as_near);
            if best.is_none() {
                for &e in &pickable {
                    let Some(c) = measure(&[e]) else { continue };
                    let done = c.distance <= as_near;
                    if best.as_ref().is_none_or(|(_, b)| c.distance < b.distance) {
                        best = Some((e, c));
                    }
                    if done {
                        break;
                    }
                }
            }
            if let Some((index, c)) = best {
                return Some(edge(index, c));
            }
        } else if let Some((index, c)) = was.filter(|(_, c)| c.distance <= radius * hold) {
            return Some(edge(index, c));
        }
    }
    if faces {
        let all: Vec<usize> = (0..body.body.face_count()).collect();
        let measure = |list: &[usize]| point_closest(p, &body.body, Members::Faces(list)).ok().flatten().filter(|c| c.distance.is_finite());
        let nearest = measure(&all).filter(|c| c.distance <= radius)?;
        let as_near = nearest.distance + 1e-9 * (1.0 + nearest.distance) + record.tolerance;
        // The face it was on is asked first: resting on a face, that is the only question.
        let first = match held {
            Some(Touched::Face { index, .. }) if *index < all.len() => Some(*index),
            _ => None,
        };
        let mut best: Option<(usize, solidcraft_engine::kernel::BodyDistance)> = None;
        for f in first.into_iter().chain(all.iter().copied().filter(|f| Some(*f) != first)) {
            let Some(c) = measure(&[f]) else { continue };
            let done = c.distance <= as_near;
            if best.as_ref().is_none_or(|(_, b)| c.distance < b.distance) {
                best = Some((f, c));
            }
            if done {
                break;
            }
        }
        let (index, c) = best?;
        return Some((Touched::Face { body: name(), index, at: place(c.to) }, c.distance));
    }
    None
}

/// The plane `touched` is pulled out of to extrude it (docs/vr.md, "Pulling a profile out"): a
/// profile's sketch plane, or a flat face's own as the kernel has it (`dialogs::planar_face`),
/// never a mesh's. The point of it under the sphere (where it is touched, taken onto the plane)
/// and its normal (length 1): a sketch's own, a face's out of the material. `None` for what is
/// not pulled out: an edge, a corner, a face that is not flat.
pub fn pull_plane(app: &SolveApp, touched: &Touched) -> Option<([f64; 3], [f64; 3])> {
    use solidcraft_engine::geom::PlaneGeom as _;
    let (origin, normal) = match touched {
        Touched::Profile { sketch, .. } => {
            let plane = crate::open_meshing::shown_world(app).sketch(*sketch)?.plane;
            (plane.origin, plane.normal())
        }
        Touched::Face { body, index, .. } => crate::dialogs::planar_face(&app.session, body, *index)?,
        Touched::Edge { .. } | Touched::Corner { .. } => return None,
    };
    let at = vec3(touched.at());
    let foot = at - normal * normal.dot(at - origin);
    let flat = foot.is_finite() && normal.is_finite() && (normal.dot(normal) - 1.0).abs() < 1e-6;
    flat.then_some(([foot.x, foot.y, foot.z], [normal.x, normal.y, normal.z]))
}

/// What an edge or a corner the grab sphere is on rounds when the right grip pulls it (docs/vr.md,
/// "Pulling an edge or a corner round"), all from the body's exact record and surfaces, never its
/// mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Rounding {
    /// The body.
    pub body: String,
    /// The edges rounded, by their index in the body's record: the edge, or every edge that can
    /// be picked ending at the corner.
    pub edges: Vec<usize>,
    /// The point taken: the edge's point nearest the sphere's middle, or the corner's vertex.
    pub at: [f64; 3],
    /// The way out of the material there (length 1): the outward normals of the faces that meet
    /// there, each the kernel's own at `at` on its exact surface, added up.
    pub outward: [f64; 3],
}

/// What pulling `touched` rounds ([`Rounding`]): an edge, or the edges that meet at a corner.
/// `None` for a face, a profile, a mesh body (no edges to round), or where no way out of the
/// material can be told (faces whose normals cancel).
pub fn rounding(app: &SolveApp, touched: &Touched) -> Option<Rounding> {
    let world = crate::open_meshing::shown_world(app);
    rounding_of(world.body(touched.body())?, touched)
}

/// [`rounding`] on `body`, the body `touched` is of.
pub fn rounding_of(body: &ModelBody, touched: &Touched) -> Option<Rounding> {
    if body.body.is_mesh() || touched.body() != body.name {
        return None;
    }
    let record = body.body.try_record().ok()?;
    let (edges, at) = match touched {
        Touched::Edge { index, at, .. } => (vec![*index], *at),
        Touched::Corner { edge, at, .. } => {
            let vertex = corner_vertex(body, *edge, *at)?;
            (corner_edges(body, vertex), record.vertices.get(vertex)?.point)
        }
        Touched::Face { .. } | Touched::Profile { .. } => return None,
    };
    let mut faces: Vec<usize> =
        edges.iter().filter_map(|e| record.edges.get(*e)).flat_map(|edge| edge.uses.iter().map(|u| u.face as usize)).collect();
    faces.sort_unstable();
    faces.dedup();
    let outward = outward(body, &faces, at)?;
    (!edges.is_empty() && at.iter().all(|v| v.is_finite())).then(|| Rounding { body: body.name.clone(), edges, at, outward })
}

/// The vertex of `body`'s record a corner at `at` is: the end of its edge `edge` nearer `at`.
fn corner_vertex(body: &ModelBody, edge: usize, at: [f64; 3]) -> Option<usize> {
    let record = body.body.try_record().ok()?;
    let ends = record.edges.get(edge)?.vertices;
    ends.iter()
        .filter_map(|v| {
            let v = usize::try_from(*v).ok()?;
            Some((v, vec3(record.vertices.get(v)?.point).dist(vec3(at))))
        })
        .filter(|(_, d)| d.is_finite())
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(v, _)| v)
}

/// The edges of `body` that end at its record's vertex `vertex` and can be picked, as the window
/// offers its edges (a seam is none), by their index in the record: which edges meet at a corner
/// is the record's topology.
pub fn corner_edges(body: &ModelBody, vertex: usize) -> Vec<usize> {
    let Ok(record) = body.body.try_record() else { return Vec::new() };
    let flags = body.mesh_in_place().0;
    let Ok(vertex) = u32::try_from(vertex) else { return Vec::new() };
    (0..record.edges.len()).filter(|e| flags.edge_pickable(*e) && record.edges.get(*e).is_some_and(|edge| edge.vertices.contains(&vertex))).collect()
}

/// The way out of `body`'s material at `at`, where its faces `faces` meet (length 1): their
/// outward normals there added up, each the kernel's own on the face's exact surface. `None`
/// where none can be had, or they cancel.
fn outward(body: &ModelBody, faces: &[usize], at: [f64; 3]) -> Option<[f64; 3]> {
    use solidcraft_engine::kernel::points::{ClassifiedPoint, PointNormalFace};
    let p = vec3(at);
    let mut sum = Vec3::new(0.0, 0.0, 0.0);
    for face in faces {
        let Ok(found) = body.body.classify_points_with_normals(&[p], Some(PointNormalFace::Index(*face))) else { continue };
        if let Some(ClassifiedPoint::On { normal, .. }) = found.first() {
            sum += vec3(normal.value);
        }
    }
    let n = sum.normalized()?;
    n.is_finite().then_some([n.x, n.y, n.z])
}

/// The edges `edges` of `body` as the design view's pick names edges ([`hit`]'s anchors), to put
/// them in the selection as picks there would: for a corner pulled round, whose edges are what
/// Fillet takes. `at`: a point of the design for the pick's own (where it was touched).
pub fn edge_hits(app: &SolveApp, body: &str, edges: &[usize], at: [f64; 3]) -> Vec<crate::viewport::Hit> {
    edges.iter().filter_map(|e| hit(app, &Touched::Edge { body: body.to_string(), index: *e, at })).collect()
}

/// The edges `rounding` rounds put in the design's selection beside what else is there, as picks
/// adding them do (`vr_point::keep_selected`), for Fillet to take: `pressed` (the edge or the
/// corner the grip pressed on) was selected by the press, and a corner, which is no pick Fillet
/// takes, goes out of it in place of its edges. Whether the edges are all in it now.
pub fn select_rounding(app: &mut SolveApp, pressed: &crate::viewport::Hit, rounding: &Rounding) -> bool {
    let edges = edge_hits(app, &rounding.body, &rounding.edges, rounding.at);
    if let crate::viewport::Hit::Vertex { .. } = pressed
        && let Some(corner) = crate::viewport::hit_sel(pressed)
        && app.session.selection.iter().any(|s| crate::selection::same_item(s, &corner))
    {
        // Selected: a press adding it again takes it out.
        crate::viewport::select(app, Some(corner), true, true);
    }
    !edges.is_empty() && edges.iter().all(|e| crate::vr_point::keep_selected(app, e))
}

/// `touched` as the design view's pick names it, to light and select it as a pick there
/// (`vr_point::touch`). The exact geometry chose it; here it only takes the anchors a selection
/// records, which the window reads off the body's drawn lines: an edge's middle, and a corner as
/// the end of its edge's line there. `None` when the body or the edge is not in the design shown.
pub fn hit(app: &SolveApp, touched: &Touched) -> Option<crate::viewport::Hit> {
    use crate::viewport::Hit;
    use solidcraft_engine::geom::MeshGeom as _;
    let world = crate::open_meshing::shown_world(app);
    if let Touched::Profile { sketch, index, .. } = touched {
        return world.sketch(*sketch).filter(|solved| *index < solved.profiles.len()).map(|_| Hit::Profile { sketch: *sketch, index: *index });
    }
    let b = world.body(touched.body())?;
    let (mesh, placed) = b.mesh_in_place();
    let moved = !solidcraft_engine::doc::is_identity(&placed);
    let stands = |q: Vec3| if moved { solidcraft_engine::doc::apply_point(&placed, q) } else { q };
    let body = b.name.clone();
    Some(match touched {
        Touched::Face { index, at, .. } => Hit::Face { body, index: *index, point: vec3(*at) },
        Touched::Edge { index, at, .. } => {
            let line = mesh.edges.get(*index)?;
            Hit::Edge { body, index: *index, mid: stands(crate::viewport::polyline_mid(line)), point: vec3(*at) }
        }
        Touched::Corner { edge, at, .. } => {
            let exact = vec3(*at);
            let line = mesh.edges.get(*edge)?;
            let end = [line.first(), line.last()].into_iter().flatten().map(|q| stands(*q)).min_by(|a, b| a.dist(exact).total_cmp(&b.dist(exact)));
            let near = mesh.bounds().diagonal().max(1.0) * 1e-6 + b.body.try_record().ok()?.tolerance;
            Hit::Vertex { body, point: end.filter(|q| q.dist(exact) <= near).unwrap_or(exact) }
        }
        Touched::Profile { .. } => return None,
    })
}
