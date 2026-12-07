//! Where a reference picture goes in the design (`solidcraft-ui-egui`'s `vr_pictures`, the belt's
//! File › Picture): on the origin plane the user looks at the model most squarely against, moved
//! behind the model as seen from the head, its middle behind the model's, wide enough to stand
//! round it. So the picture is a wall behind the model in the view the user chose by standing
//! there: Front, Top or Right (or their far sides, mirrored to read from where the user is).
//!
//! And the model's outline on a picture ([`outline`], [`Wall`]): where the model's surface turns
//! from facing the picture to facing away, seen straight at the picture with no perspective, laid
//! flat on the picture's own plane. Picture and outline are then in one plane, so they line up
//! from wherever the head is, which a model standing in front of its picture never does. The
//! outline is taken from the display mesh: it is a drawing to compare by eye, and decides nothing
//! about the model.

use std::collections::HashMap;

use crate::vector::{cross, dot};

/// The origin planes a picture goes on, each with the side its picture reads upright from (the
/// plane's normal, as SolidCraft's Canvas places a picture on a named plane), the two directions
/// its picture runs in (right, up), and which way `canvas.insert` moves the plane by its offset
/// against that normal: along the axis the plane is square to, which for the Front plane is +Y
/// though its picture reads from -Y.
const PLANES: [(&str, [f64; 3], usize, usize, f64); 3] =
    [("XY", [0.0, 0.0, 1.0], 0, 1, 1.0), ("YZ", [1.0, 0.0, 0.0], 1, 2, 1.0), ("XZ", [0.0, -1.0, 0.0], 0, 2, -1.0)];

/// How wide a picture is in a design with nothing to stand round (model units, millimetres).
pub const EMPTY_WIDTH: f64 = 200.0;
/// How wide a picture is against the model's larger extent in its plane.
pub const FIT: f64 = 1.5;
/// How far behind the model the picture stands, as a part of the model's diagonal, and at least
/// (model units).
pub const BEHIND_PART: f64 = 0.05;
pub const BEHIND_LEAST: f64 = 1.0;

/// Where a picture goes ([`place`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The origin plane's name: `XY`, `YZ` or `XZ`.
    pub plane: &'static str,
    /// How far the plane is moved along the axis it is square to (model units), as
    /// `canvas.insert` takes its offset: XY along +Z, YZ along +X, XZ along +Y.
    pub offset: f64,
    /// A point the picture's middle is behind (model units).
    pub at: [f64; 3],
    /// The picture's width (model units).
    pub width: f64,
    /// Mirrored left to right: the user is on the plane's far side, and it reads from there.
    pub flip: bool,
}

/// Where a picture goes for a user whose head is along `from` from the model's middle (the
/// model's own directions; any length; `None` or no length: in front, the Front view), the
/// model's box being `bounds` (least and greatest corner, model units; `None`: nothing to stand
/// behind, so the plane stays through the origin).
pub fn place(bounds: Option<[[f64; 3]; 2]>, from: Option<[f64; 3]>) -> Place {
    let from = from.filter(|v| v.iter().all(|c| c.is_finite()) && dot(*v, *v) > 1e-12).unwrap_or([0.0, -1.0, 0.0]);
    // The plane looked at most squarely: the first of equals, so a tie never flickers.
    let (mut best, mut most) = (PLANES[2], f64::NEG_INFINITY);
    for plane in PLANES {
        let squarely = dot(from, plane.1).abs();
        if squarely > most {
            (best, most) = (plane, squarely);
        }
    }
    let (plane, normal, right, up, way) = best;
    // The user is on the side the normal points to, or on the far one.
    let near = dot(from, normal) >= 0.0;
    let Some([least, greatest]) = bounds.filter(|[a, b]| a.iter().chain(b).all(|c| c.is_finite()) && (0..3).all(|k| a[k] <= b[k])) else {
        return Place { plane, offset: 0.0, at: [0.0; 3], width: EMPTY_WIDTH, flip: !near };
    };
    let size = [0, 1, 2].map(|k| greatest[k] - least[k]);
    let behind = (dot(size, size).sqrt() * BEHIND_PART).max(BEHIND_LEAST);
    // The box's ends along the normal, which is an axis or its opposite.
    let (a, b) = (dot(least, normal), dot(greatest, normal));
    // Past the model's far end as seen from the head, measured along the normal; then along the
    // axis the offset is taken on.
    let offset = way * if near { a.min(b) - behind } else { a.max(b) + behind };
    let across = size[right].max(size[up]);
    let width = if across > 1e-9 { across * FIT } else { EMPTY_WIDTH };
    Place { plane, offset, at: [0, 1, 2].map(|k| (least[k] + greatest[k]) * 0.5), width, flip: !near }
}

/// A picture's plane in the design: a point of it and its unit normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub origin: [f64; 3],
    pub normal: [f64; 3],
}

impl Wall {
    /// The plane of a picture with these corners (bottom-left, bottom-right, top-right,
    /// top-left); `None` for a picture with no area or corners that are no numbers.
    pub fn of(corners: [[f64; 3]; 4]) -> Option<Wall> {
        let [bl, br, _, tl] = corners;
        let side = |to: [f64; 3]| [0, 1, 2].map(|k| to[k] - bl[k]);
        let n = cross(side(br), side(tl));
        let length = dot(n, n).sqrt();
        (length.is_finite() && length > 1e-12 && bl.iter().all(|c| c.is_finite())).then(|| Wall { origin: bl, normal: n.map(|c| c / length) })
    }

    /// `p` laid flat on the plane: moved straight onto it, along its normal.
    pub fn flat(&self, p: [f64; 3]) -> [f64; 3] {
        let off = dot([0, 1, 2].map(|k| p[k] - self.origin[k]), self.normal);
        [0, 1, 2].map(|k| p[k] - off * self.normal[k])
    }
}

/// How finely corners are told apart when the faces of a mesh are joined along their shared
/// edges, as a part of the mesh's size (and at least, model units): a display mesh has each
/// face's corners for itself, the same places twice along an edge.
const JOIN_PART: f64 = 1e-6;
const JOIN_LEAST: f64 = 1e-9;
/// A triangle is seen edge-on when its normal is this near to square to the view (the sine of
/// the angle between its plane and the view's direction).
const EDGE_ON: f64 = 1e-6;

/// The outline of the mesh (`positions`, `triangles` by their corners' places in it) seen along
/// `along` with no perspective: its edges where the surface turns from facing the viewer to
/// facing away or edge-on, and its open borders, each as its two ends (model units, where they
/// are on the mesh: [`Wall::flat`] lays them on a picture). Edges hidden behind nearer parts of
/// the mesh are in it too: it is a see-through drawing. Triangles naming a corner that is not
/// there, or with no area, are passed over; nothing here panics on a broken mesh.
pub fn outline(positions: &[[f64; 3]], triangles: &[[u32; 3]], along: [f64; 3]) -> Vec<[[f64; 3]; 2]> {
    let length = dot(along, along).sqrt();
    if !length.is_finite() || length < 1e-12 {
        return Vec::new();
    }
    let along = along.map(|c| c / length);
    // The mesh's size, for how near two corners are one.
    let (mut least, mut greatest) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in positions.iter().filter(|p| p.iter().all(|c| c.is_finite())) {
        for k in 0..3 {
            least[k] = least[k].min(p[k]);
            greatest[k] = greatest[k].max(p[k]);
        }
    }
    let size = (0..3).map(|k| greatest[k] - least[k]).fold(0.0, f64::max);
    if !size.is_finite() {
        return Vec::new();
    }
    let step = (size * JOIN_PART).max(JOIN_LEAST);
    // Corners at one place are one corner.
    let mut places: HashMap<[i64; 3], u32> = HashMap::new();
    let mut joined: Vec<Option<u32>> = Vec::with_capacity(positions.len());
    let mut first: Vec<[f64; 3]> = Vec::new();
    for p in positions {
        if !p.iter().all(|c| c.is_finite()) {
            joined.push(None);
            continue;
        }
        let cell = [0, 1, 2].map(|k| ((p[k] - least[k]) / step).round() as i64);
        let next = first.len() as u32;
        let id = *places.entry(cell).or_insert(next);
        if id == next {
            first.push(*p);
        }
        joined.push(Some(id));
    }
    // Each edge's triangles: how many face the viewer, face away, and are seen edge-on.
    let mut edges: HashMap<(u32, u32), [u32; 3]> = HashMap::new();
    for triangle in triangles {
        let corner = |k: usize| joined.get(triangle[k] as usize).copied().flatten();
        let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else { continue };
        if a == b || b == c || a == c {
            continue;
        }
        let at = |id: u32| first.get(id as usize).copied().unwrap_or([0.0; 3]);
        let (pa, pb, pc) = (at(a), at(b), at(c));
        let n = cross([0, 1, 2].map(|k| pb[k] - pa[k]), [0, 1, 2].map(|k| pc[k] - pa[k]));
        let area = dot(n, n).sqrt();
        if !area.is_finite() || area <= 0.0 {
            continue;
        }
        // The viewer looks along `along`: a face whose normal runs against it faces the viewer.
        let facing = -dot(n, along) / area;
        let kind = if facing > EDGE_ON {
            0
        } else if facing < -EDGE_ON {
            1
        } else {
            2
        };
        for (i, j) in [(a, b), (b, c), (c, a)] {
            edges.entry((i.min(j), i.max(j))).or_insert([0; 3])[kind] += 1;
        }
    }
    let mut out: Vec<[[f64; 3]; 2]> = edges
        .into_iter()
        .filter(|(_, [toward, away, edge_on])| {
            let border = toward + away + edge_on == 1;
            border || (*toward > 0 && (*away > 0 || *edge_on > 0))
        })
        .filter_map(|((i, j), _)| Some([*first.get(i as usize)?, *first.get(j as usize)?]))
        .collect();
    // In one order whatever the map's: the drawing does not shimmer from frame to frame.
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: Option<[[f64; 3]; 2]> = Some([[-10.0, -20.0, 0.0], [30.0, 20.0, 100.0]]);

    /// From in front (the head toward -Y) the picture is on the Front plane, behind the model
    /// (past its +Y end), not mirrored, its middle behind the model's, wider than the model.
    #[test]
    fn from_in_front_the_picture_stands_behind_the_model_on_the_front_plane() {
        let p = place(BOX, Some([0.1, -2.0, 0.3]));
        assert_eq!((p.plane, p.flip), ("XZ", false));
        // Behind the model is y past +20, and the Front plane's offset runs along +Y.
        assert!(p.offset > 20.0 && p.offset < 30.0, "{p:?}");
        assert_eq!(p.at, [10.0, 0.0, 50.0]);
        assert_eq!(p.width, 150.0, "the larger of 40 across and 100 up, and half again");
    }

    /// From behind, the same plane, on the model's other side and mirrored to read from there.
    #[test]
    fn from_behind_it_is_on_the_other_side_and_mirrored() {
        let p = place(BOX, Some([0.0, 5.0, 0.0]));
        assert_eq!((p.plane, p.flip), ("XZ", true));
        assert!(p.offset < -20.0 && p.offset > -30.0, "{p:?}");
    }

    /// From above it lies under the model on the ground plane; from the right, behind it on YZ.
    #[test]
    fn from_above_and_from_the_right_it_takes_those_planes() {
        let top = place(BOX, Some([0.2, -0.3, 4.0]));
        assert_eq!((top.plane, top.flip), ("XY", false));
        assert!(top.offset < 0.0, "under the model: {top:?}");
        assert_eq!(top.width, 60.0);
        let right = place(BOX, Some([3.0, 0.5, 0.5]));
        assert_eq!((right.plane, right.flip), ("YZ", false));
        assert!(right.offset < -10.0, "{right:?}");
        let left = place(BOX, Some([-3.0, 0.5, 0.5]));
        assert_eq!((left.plane, left.flip), ("YZ", true));
        assert!(left.offset > 30.0, "{left:?}");
    }

    /// A box of 2 × 4 × 6 with each face's corners for itself, as a display mesh has them.
    fn box_mesh() -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
        let (mut positions, mut triangles) = (Vec::new(), Vec::new());
        let size = [2.0, 4.0, 6.0];
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for (end, flip) in [(0.0, true), (size[axis], false)] {
                let base = positions.len() as u32;
                for (a, b) in [(0.0, 0.0), (size[u], 0.0), (size[u], size[v]), (0.0, size[v])] {
                    let mut p = [0.0; 3];
                    (p[axis], p[u], p[v]) = (end, a, b);
                    positions.push(p);
                }
                // Outward: counter-clockwise seen from outside.
                let quad = if flip { [[0, 2, 1], [0, 3, 2]] } else { [[0, 1, 2], [0, 2, 3]] };
                triangles.extend(quad.map(|t| t.map(|k| base + k)));
            }
        }
        (positions, triangles)
    }

    /// Seen straight at one face, a box's outline is that face's four edges, once each, though
    /// its faces share no corner in the mesh; seen at a slant it is the six edges round it.
    #[test]
    fn a_boxes_outline_is_the_edges_round_it_as_seen() {
        let (positions, triangles) = box_mesh();
        let front = outline(&positions, &triangles, [0.0, 1.0, 0.0]);
        assert_eq!(front.len(), 4, "{front:?}");
        assert!(front.iter().all(|[a, b]| a[1] == 0.0 && b[1] == 0.0), "the edges of the face toward the viewer: {front:?}");
        let length: f64 = front.iter().map(|[a, b]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()).sum();
        assert!((length - 16.0).abs() < 1e-9, "2 + 6 + 2 + 6: {length}");
        let slant = outline(&positions, &triangles, [1.0, 2.0, 3.0]);
        assert_eq!(slant.len(), 6, "{slant:?}");
        // The same whichever way the triangles are listed.
        let mut turned = triangles.clone();
        turned.reverse();
        assert_eq!(outline(&positions, &turned, [1.0, 2.0, 3.0]), slant);
    }

    /// A sheet's border is its outline from any side; a broken mesh gives what it can and never
    /// panics.
    #[test]
    fn an_open_sheets_border_is_its_outline_and_a_broken_mesh_is_passed_over() {
        let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]];
        let sheet = outline(&positions, &[[0, 1, 2], [0, 2, 3]], [0.0, 0.0, -1.0]);
        assert_eq!(sheet.len(), 4, "the diagonal is no border: {sheet:?}");
        assert!(outline(&positions, &[[0, 1, 2]], [0.0; 3]).is_empty(), "no direction to see it along");
        assert!(outline(&[], &[[0, 1, 2]], [0.0, 0.0, 1.0]).is_empty());
        let broken = outline(&[[0.0; 3], [f64::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], &[[0, 1, 2], [0, 2, 9], [0, 0, 2], [0, 2, 3]], [0.0, 0.0, 1.0]);
        assert_eq!(broken.len(), 3, "the one whole triangle: {broken:?}");
    }

    /// A picture's plane from its corners, and a point laid flat on it.
    #[test]
    fn a_point_is_laid_flat_on_the_pictures_plane() {
        let wall = Wall::of([[0.0, 5.0, 0.0], [10.0, 5.0, 0.0], [10.0, 5.0, 8.0], [0.0, 5.0, 8.0]]).expect("a plane");
        assert_eq!(wall.normal, [0.0, -1.0, 0.0]);
        assert_eq!(wall.flat([3.0, -7.0, 2.0]), [3.0, 5.0, 2.0]);
        assert!(Wall::of([[0.0; 3]; 4]).is_none(), "no area, no plane");
    }

    /// An empty design, an unknown head or numbers that are none: the Front plane through the
    /// origin at the starting width, never a panic.
    #[test]
    fn with_nothing_to_stand_behind_it_is_on_the_front_plane_through_the_origin() {
        let empty = Place { plane: "XZ", offset: 0.0, at: [0.0; 3], width: EMPTY_WIDTH, flip: false };
        assert_eq!(place(None, None), empty);
        assert_eq!(place(None, Some([0.0; 3])), empty);
        assert_eq!(place(Some([[f64::NAN; 3], [1.0; 3]]), Some([f64::INFINITY, 0.0, 0.0])), empty);
        assert_eq!(place(Some([[1.0; 3], [0.0; 3]]), None), empty, "a box inside out is no box");
        let flat = place(Some([[0.0; 3], [0.0; 3]]), None);
        assert_eq!((flat.width, flat.offset), (EMPTY_WIDTH, BEHIND_LEAST), "a point has no width to stand round");
    }
}
