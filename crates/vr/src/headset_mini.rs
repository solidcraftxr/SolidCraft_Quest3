//! The little headset: a small model of the headset standing in front of the user, with the
//! trigger area of the "pull the headset off" gesture ([`pull_off`](crate::pull_off)) on it and a
//! dot where each hand is. An area beside one's own head cannot be seen; here it can, and be
//! tried and set.
//!
//! It is the head's own surroundings made small: a point `p` of the room is drawn at
//! `stand + (p − head) × size`, so the model turns as the head turns and a dot goes round it as
//! the hand goes round the head. Where it stands ([`Stand`]) follows the head: in front of it and
//! a little below, level, coming back there after the head turns away.
//!
//! The model is simple and made here: a visor with three dark marks on its front, a dark face
//! pad, a strap round the back of the head and one over the top. It copies no drawing or file of
//! anyone's.
//!
//! Triangles in the room (metres) as the marks are ([`Vertex`]), wound counter-clockwise seen
//! from outside. The solid ones come first (the headset, the dots), then the see-through ones
//! (the areas, the farthest first, each clear in its middle and darker toward its silhouette):
//! the first are to be drawn writing depth, the second testing it and writing none.

use crate::marks::Vertex;
use crate::pull_off::{Head, State, Zone, bounded};
use crate::vector::{add, cross, dot, finite, length, scale, sub, turn, unit};

/// How big the little headset is against the real one (1: life size).
pub const MINI_SCALE: f64 = 0.35;

/// How far in front of the head it stands (metres).
pub const MINI_AHEAD: f64 = 0.45;

/// How far below the eyes it stands (metres; above them when negative).
pub const MINI_BELOW: f64 = 0.14;

/// It shows with the settings menu put away too (1; 0: only while the menu shows the gesture's
/// settings).
pub const MINI_STAYS: f64 = 0.0;

/// How quickly it comes back in front of the head (a share of the way a second, as a rate).
pub const FOLLOW_RATE: f64 = 4.0;

/// A head that is suddenly this far from where the model was following it (metres) has jumped:
/// the model is put in front of it at once.
pub const JUMP: f64 = 1.5;

/// A hand's dot: its radius at the head's own size (metres).
pub const DOT: f64 = 0.016;

/// A hand farther than this from the head (metres) has no dot.
pub const DOT_REACH: f64 = 0.9;

/// The most vertices [`vertices`] makes.
pub const MAX_VERTICES: usize = 7_200;

/// How big it is drawn now ([`MINI_SCALE`], live-tuned).
pub fn size() -> f64 {
    bounded(crate::tune!(MINI_SCALE), 0.1, 1.0, MINI_SCALE)
}

/// Whether it shows with the settings menu put away ([`MINI_STAYS`], live-tuned).
pub fn stays() -> bool {
    crate::tune!(MINI_STAYS) > 0.5
}

/// The colours it is drawn in (linear light).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    /// The visor.
    pub body: [f32; 3],
    /// The marks on the visor's front and the face pad.
    pub dark: [f32; 3],
    pub strap: [f32; 3],
    /// An area at rest, and a hand's dot.
    pub zone: [f32; 3],
    /// An area with a hand in it or holding it, and the dot of a hand whose button is held.
    pub lit: [f32; 3],
}

impl Colours {
    /// A light headset with dark marks, white areas and a blue for what is lit.
    pub const PLAIN: Colours =
        Colours { body: [0.84, 0.84, 0.87], dark: [0.014, 0.014, 0.016], strap: [0.19, 0.19, 0.2], zone: [1.0; 3], lit: [0.15, 0.45, 1.0] };
}

/// What the little headset shows of one hand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HandShown {
    /// The hand has a trigger area (the left hand's is the right's mirrored, where both take part).
    pub area: bool,
    /// Where the hand is in the head's own frame ([`Head::local`], metres); `None` while it is
    /// not tracked: no dot.
    pub at: Option<[f64; 3]>,
    /// The hand is inside its area.
    pub inside: bool,
    /// Where its gesture is.
    pub state: State,
    /// Its gesture button is held.
    pub pressed: bool,
}

/// What the little headset shows in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub zone: Zone,
    /// Both hands, left first.
    pub hands: [HandShown; 2],
    /// How lately the room changed, 1 as it does down to 0: the areas light up with it.
    pub flash: f64,
}

/// Where the little headset stands between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stand {
    at: Option<[f64; 3]>,
    /// The way the head last faced, level.
    ahead: Option<[f64; 3]>,
}

impl Stand {
    /// One frame, `dt` seconds after the last: where the model's middle of the eyes stands in the
    /// room. [`MINI_AHEAD`] in front of `head` the way it faces, level, and [`MINI_BELOW`] under
    /// it; it eases there ([`FOLLOW_RATE`]), and is put there at once the first time and after a
    /// jump ([`JUMP`]). A head looking straight up or down faces the way it last did.
    pub fn step(&mut self, head: &Head, dt: f64) -> [f64; 3] {
        let [_, _, back] = head.axes;
        let level = back[0] * back[0] + back[2] * back[2] > 0.04;
        let ahead = unit([-back[0], 0.0, -back[2]]).filter(|_| level).or(self.ahead).unwrap_or([0.0, 0.0, -1.0]);
        self.ahead = Some(ahead);
        let forward = bounded(crate::tune!(MINI_AHEAD), 0.2, 1.5, MINI_AHEAD);
        let below = bounded(crate::tune!(MINI_BELOW), -0.5, 0.8, MINI_BELOW);
        let target = add(add(head.at, scale(ahead, forward)), [0.0, -below, 0.0]);
        let at = match self.at {
            Some(at) if finite(at) && dt.is_finite() && dt >= 0.0 && length(sub(target, at)) < JUMP => {
                add(at, scale(sub(target, at), 1.0 - (-FOLLOW_RATE * dt).exp()))
            }
            _ => target,
        };
        self.at = Some(at);
        at
    }

    /// Put away: the next time it shows it is put in front of the head at once.
    pub fn forget(&mut self) {
        *self = Stand::default();
    }
}

/// The triangles being made: points of the head's own frame put where the model stands.
struct Build<'a> {
    out: Vec<Vertex>,
    head: &'a Head,
    stand: [f64; 3],
    size: f64,
    /// Where the light comes from in the room: above, and the viewer's side.
    light: [f64; 3],
}

impl Build<'_> {
    /// A point of the head's own frame where it is drawn in the room.
    fn place(&self, local: [f64; 3]) -> [f64; 3] {
        add(self.stand, scale(turn(&self.head.axes, local), self.size))
    }

    /// How bright a surface facing `normal` (the head's own frame) is.
    fn shade(&self, normal: [f64; 3]) -> f32 {
        (0.42 + 0.58 * dot(turn(&self.head.axes, normal), self.light).max(0.0)) as f32
    }

    /// A flat triangle (the head's own frame), wound to face away from `inside`, in `colour`
    /// shaded by the way it faces. One with no area is left out.
    fn flat(&mut self, [a, b, c]: [[f64; 3]; 3], inside: [f64; 3], colour: [f32; 3]) {
        let Some(normal) = unit(cross(sub(b, a), sub(c, a))) else { return };
        let middle = scale(add(add(a, b), c), 1.0 / 3.0);
        let outward = dot(normal, sub(middle, inside)) >= 0.0;
        let (normal, b, c) = if outward { (normal, b, c) } else { (scale(normal, -1.0), c, b) };
        let shade = self.shade(normal);
        let colour = [colour[0] * shade, colour[1] * shade, colour[2] * shade, 1.0];
        for point in [a, b, c] {
            self.out.push(Vertex { position: self.place(point).map(|v| v as f32), colour });
        }
    }

    /// A convex outline in the head's right-up plane (`profile`), from `ends[0]` to `ends[1]`
    /// along its back: the sides and both ends.
    fn prism(&mut self, profile: &[[f64; 2]], ends: [f64; 2], colour: [f32; 3]) {
        let n = profile.len();
        if n < 3 {
            return;
        }
        let centre = profile.iter().fold([0.0; 2], |sum, p| [sum[0] + p[0], sum[1] + p[1]]).map(|v| v / n as f64);
        let inside = [centre[0], centre[1], (ends[0] + ends[1]) * 0.5];
        let at = |p: [f64; 2], z: f64| [p[0], p[1], z];
        for (k, p) in profile.iter().enumerate() {
            let q = profile[(k + 1) % n];
            self.flat([at(*p, ends[0]), at(q, ends[0]), at(q, ends[1])], inside, colour);
            self.flat([at(*p, ends[0]), at(q, ends[1]), at(*p, ends[1])], inside, colour);
            for end in ends {
                self.flat([at(centre, end), at(*p, end), at(q, end)], inside, colour);
            }
        }
    }

    /// A flat strap along `path` (the head's own frame): `across` the way its width lies, `half`
    /// half its width and half its thickness.
    fn strap(&mut self, path: &[[f64; 3]], across: [f64; 3], half: [f64; 2], colour: [f32; 3]) {
        let n = path.len();
        // The strap cut across at each point of its path: four corners, the same way round.
        let section = |k: usize| -> Option<[[f64; 3]; 4]> {
            let along = unit(sub(path[(k + 1).min(n - 1)], path[k.saturating_sub(1)]))?;
            let out = unit(cross(along, across))?;
            let (w, t) = (scale(across, half[0]), scale(out, half[1]));
            Some([add(add(path[k], w), t), add(sub(path[k], w), t), sub(sub(path[k], w), t), sub(add(path[k], w), t)])
        };
        for k in 0..n.saturating_sub(1) {
            let (Some(a), Some(b)) = (section(k), section(k + 1)) else { continue };
            let inside = scale(a.iter().chain(&b).fold([0.0; 3], |sum, p| add(sum, *p)), 1.0 / 8.0);
            for j in 0..4 {
                let next = (j + 1) % 4;
                self.flat([a[j], a[next], b[next]], inside, colour);
                self.flat([a[j], b[next], b[j]], inside, colour);
            }
            for end in [a, b] {
                self.flat([end[0], end[1], end[2]], inside, colour);
                self.flat([end[0], end[2], end[3]], inside, colour);
            }
        }
    }

    /// A ball at `middle` (the head's own frame) of `radius`, `segments` round and `rings` from
    /// top to bottom, each corner coloured by `colour` from the way the ball faces there and
    /// where that is (both in the room).
    fn ball(&mut self, middle: [f64; 3], radius: f64, segments: usize, rings: usize, colour: &dyn Fn([f64; 3], [f64; 3]) -> [f32; 4]) {
        use std::f64::consts::{PI, TAU};
        let unit_at = |ring: usize, segment: usize| -> [f64; 3] {
            let (st, ct) = (PI * ring as f64 / rings as f64).sin_cos();
            let (sp, cp) = (TAU * segment as f64 / segments as f64).sin_cos();
            [st * cp, ct, st * sp]
        };
        let (stand, axes, size) = (self.stand, self.head.axes, self.size);
        let corner = |normal: [f64; 3]| {
            let at = add(stand, scale(turn(&axes, add(middle, scale(normal, radius))), size));
            Vertex { position: at.map(|v| v as f32), colour: colour(turn(&axes, normal), at) }
        };
        for ring in 0..rings {
            for segment in 0..segments {
                let (a, b) = (unit_at(ring, segment), unit_at(ring, segment + 1));
                let (c, d) = (unit_at(ring + 1, segment + 1), unit_at(ring + 1, segment));
                // Round the ball first, then down it: counter-clockwise seen from outside. The
                // top ring's first triangle and the bottom ring's second have no area.
                if ring > 0 {
                    self.out.extend([a, b, c].map(&corner));
                }
                if ring + 1 < rings {
                    self.out.extend([a, c, d].map(&corner));
                }
            }
        }
    }

    /// The headset itself, in the head's own frame (metres; the eyes at the origin, looking down
    /// −Z).
    fn headset(&mut self, colours: &Colours) {
        // The visor, a rounded slab in front of the eyes.
        self.prism(&rounded([0.0, 0.0], [0.092, 0.048], 0.03, 6), [-0.088, -0.022], colours.body);
        // Three upright dark marks on its front.
        for x in [-0.05, 0.0, 0.05] {
            self.prism(&rounded([x, 0.004], [0.0085, 0.021], 0.0085, 4), [-0.0905, -0.0875], colours.dark);
        }
        // The pad against the face.
        self.prism(&rounded([0.0, -0.002], [0.078, 0.042], 0.028, 6), [-0.022, 0.004], colours.dark);
        // The strap: back along each side of the head and round the back of it, dropping a little.
        let mut round = vec![[0.092, 0.0, -0.04]];
        for k in 0..=16 {
            let (s, c) = (std::f64::consts::PI * f64::from(k) / 16.0).sin_cos();
            round.push([0.092 * c, -0.02 * s, 0.07 + 0.11 * s]);
        }
        round.push([-0.092, 0.0, -0.04]);
        self.strap(&round, [0.0, 1.0, 0.0], [0.011, 0.003], colours.strap);
        // The strap over the top of the head, from the visor to the back.
        let (from, over, to) = ([0.0, 0.046, -0.05], [0.0, 0.2, 0.06], [0.0, -0.012, 0.18]);
        let top: Vec<[f64; 3]> = (0..=10)
            .map(|k| {
                let t = f64::from(k) / 10.0;
                let u = 1.0 - t;
                add(add(scale(from, u * u), scale(over, 2.0 * u * t)), scale(to, t * t))
            })
            .collect();
        self.strap(&top, [1.0, 0.0, 0.0], [0.01, 0.003], colours.strap);
    }
}

/// A rectangle with rounded corners in the right-up plane: its `middle`, `half` its width and
/// height, its corners' `radius` (no more than fits) in `steps` pieces each, counter-clockwise.
fn rounded(middle: [f64; 2], half: [f64; 2], radius: f64, steps: usize) -> Vec<[f64; 2]> {
    let radius = radius.min(half[0]).min(half[1]).max(0.0);
    let steps = steps.max(1);
    let mut out = Vec::with_capacity(4 * (steps + 1));
    for (corner, [sx, sy]) in [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]].into_iter().enumerate() {
        let centre = [middle[0] + sx * (half[0] - radius), middle[1] + sy * (half[1] - radius)];
        for k in 0..=steps {
            let (s, c) = ((corner as f64 + k as f64 / steps as f64) * std::f64::consts::FRAC_PI_2).sin_cos();
            out.push([centre[0] + radius * c, centre[1] + radius * s]);
        }
    }
    out
}

/// How an area shows: whether it is lit, and how opaque its silhouette and its pull's are.
fn area_look(hand: &HandShown, flash: f64) -> (bool, f32, f32) {
    let (lit, inner, outer) = match hand.state {
        State::Armed => (true, 0.95, 0.7),
        State::Spent => (true, 0.6, 0.3),
        State::Idle if hand.inside => (true, 0.7, 0.22),
        State::Idle => (false, 0.5, 0.16),
    };
    let flash = if flash.is_finite() { flash.clamp(0.0, 1.0) as f32 } else { 0.0 };
    (lit || flash > 0.0, inner + (1.0 - inner) * flash, outer + (1.0 - outer) * flash)
}

/// The little headset's triangles, and how many of them (the first) are solid: the headset as
/// `head` is turned, standing at `stand` (where the middle of its eyes is, the room) at `size`
/// times life size, a dot for each hand tracked within [`DOT_REACH`], then each hand's area and
/// the ball its pull counts at, see-through, the farthest first. Nothing when a number is not one.
pub fn vertices(head: &Head, stand: [f64; 3], size: f64, shown: &Shown, colours: &Colours) -> (Vec<Vertex>, usize) {
    if !(finite(stand) && finite(head.at) && size.is_finite() && size > 0.0) {
        return (Vec::new(), 0);
    }
    let eye = head.at;
    let toward = unit(sub(eye, stand)).unwrap_or(head.axes[2]);
    let light = unit(add([0.0, 0.7, 0.0], scale(toward, 0.7))).unwrap_or([0.0, 1.0, 0.0]);
    let mut build = Build { out: Vec::with_capacity(MAX_VERTICES), head, stand, size, light };
    build.headset(colours);
    for hand in &shown.hands {
        let Some(at) = hand.at.filter(|at| finite(*at) && length(*at) <= DOT_REACH) else { continue };
        let rgb = if hand.pressed { colours.lit } else { colours.zone };
        let paint = |normal: [f64; 3], _: [f64; 3]| {
            let shade = (0.5 + 0.5 * dot(normal, light).max(0.0)) as f32;
            [rgb[0] * shade, rgb[1] * shade, rgb[2] * shade, 1.0]
        };
        build.ball(at, DOT, 10, 6, &paint);
    }
    let solid = build.out.len();
    // Glass: clear where the eye looks straight through it, opaque toward its silhouette.
    let glass = |rgb: [f32; 3], strength: f32, floor: f64| {
        move |normal: [f64; 3], at: [f64; 3]| {
            let rim = unit(sub(eye, at)).map_or(1.0, |toward| (1.0 - dot(normal, toward).abs()).clamp(0.0, 1.0));
            let alpha = ((floor + (1.0 - floor) * rim * rim) as f32 * strength).clamp(0.0, 1.0);
            [rgb[0], rgb[1], rgb[2], alpha]
        }
    };
    let zone = shown.zone.sane();
    let mut areas: Vec<(usize, f64)> =
        (0..2).filter(|i| shown.hands[*i].area).map(|i| (i, length(sub(build.place(zone.middle(i)), eye)))).filter(|(_, away)| away.is_finite()).collect();
    areas.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (i, _) in areas {
        let (lit, inner, outer) = area_look(&shown.hands[i], shown.flash);
        let rgb = if lit { colours.lit } else { colours.zone };
        build.ball(zone.middle(i), zone.radius, 18, 10, &glass(rgb, inner, 0.1));
        if zone.pull > 0.0 {
            build.ball(zone.middle(i), zone.outer(), 18, 10, &glass(rgb, outer, 0.02));
        }
    }
    build.out.truncate(MAX_VERTICES);
    let solid = solid.min(build.out.len());
    (build.out, solid)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A head at eye height at the room's origin, looking down −Z.
    const HEAD: Head = Head { at: [0.0, 1.6, 0.0], axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] };

    /// Both hands with an area, tracked beside the head, nothing held.
    fn both() -> Shown {
        let hand = |x: f64| HandShown { area: true, at: Some([x, 0.0, -0.03]), inside: true, state: State::Idle, pressed: false };
        Shown { zone: Zone::DEFAULT, hands: [hand(-0.14), hand(0.14)], flash: 0.0 }
    }

    fn at(v: &Vertex) -> [f64; 3] {
        v.position.map(f64::from)
    }

    /// Everything shown fits the buffer kept for it, in whole triangles of real numbers, the
    /// solid ones first and every one of them opaque.
    #[test]
    fn everything_shown_fits_and_the_solid_part_comes_first() {
        let (all, solid) = vertices(&HEAD, [0.0, 1.46, -0.45], MINI_SCALE, &both(), &Colours::PLAIN);
        assert!(all.len() <= MAX_VERTICES && all.len() > 5_000, "{}", all.len());
        assert_eq!((all.len() % 3, solid % 3), (0, 0));
        assert!(solid > 2_000 && solid < all.len());
        assert!(all.iter().all(|v| v.position.iter().chain(&v.colour).all(|x| x.is_finite())));
        assert!(all[..solid].iter().all(|v| v.colour[3] == 1.0));
        assert!(all[solid..].iter().all(|v| (0.0..1.0).contains(&v.colour[3])), "the areas are see-through");
        // No area and no hand: the headset alone.
        let none = Shown { hands: [HandShown::default(); 2], ..both() };
        let (alone, alone_solid) = vertices(&HEAD, [0.0, 1.46, -0.45], MINI_SCALE, &none, &Colours::PLAIN);
        assert_eq!(alone.len(), alone_solid);
        assert_eq!(solid - alone_solid, 2 * 10 * (2 * 6 - 2) * 3, "two dots");
        assert_eq!(all.len() - solid, 4 * 18 * (2 * 10 - 2) * 3, "two areas, each with the ball its pull counts at");
        // With no pull the area alone.
        let no_pull = Shown { zone: Zone { pull: 0.0, ..Zone::DEFAULT }, ..both() };
        let (all, solid) = vertices(&HEAD, [0.0, 1.46, -0.45], MINI_SCALE, &no_pull, &Colours::PLAIN);
        assert_eq!(all.len() - solid, 2 * 18 * (2 * 10 - 2) * 3);
    }

    /// Every triangle faces outward: the headset's from the middle of its own piece (by how it
    /// is made), and a ball's from the ball's middle, so drawing with back faces culled shows
    /// each right.
    #[test]
    fn a_ball_is_wound_counter_clockwise_seen_from_outside() {
        let mut build = Build { out: Vec::new(), head: &HEAD, stand: [0.2, 1.0, -0.5], size: 0.5, light: [0.0, 1.0, 0.0] };
        let middle = [0.1, -0.05, 0.02];
        build.ball(middle, 0.08, 12, 8, &|_, _| [1.0; 4]);
        assert_eq!(build.out.len(), 12 * (2 * 8 - 2) * 3);
        let centre = build.place(middle);
        for tri in build.out.chunks(3) {
            let (a, b, c) = (at(&tri[0]), at(&tri[1]), at(&tri[2]));
            let normal = cross(sub(b, a), sub(c, a));
            let out = sub(scale(add(add(a, b), c), 1.0 / 3.0), centre);
            assert!(length(normal) > 1e-9, "a triangle with no area");
            assert!(dot(normal, out) > 0.0, "{a:?} {b:?} {c:?}");
            // On the ball, at the size it is drawn.
            assert!((length(sub(a, centre)) - 0.04).abs() < 1e-5);
        }
        // A box made of flat triangles likewise, whichever way its corners were given.
        let mut build = Build { out: Vec::new(), head: &HEAD, stand: [0.0; 3], size: 1.0, light: [0.0, 1.0, 0.0] };
        build.prism(&rounded([0.0, 0.0], [0.05, 0.03], 0.01, 3), [0.02, -0.02], [1.0; 3]);
        assert!(!build.out.is_empty());
        for tri in build.out.chunks(3) {
            let (a, b, c) = (at(&tri[0]), at(&tri[1]), at(&tri[2]));
            assert!(dot(cross(sub(b, a), sub(c, a)), scale(add(add(a, b), c), 1.0 / 3.0)) > 0.0);
        }
    }

    /// A hand's dot stands where the hand is round the head, made small: `stand + (hand − head) ×
    /// size`. A hand not tracked, or far from the head, has none.
    #[test]
    fn a_hands_dot_is_the_hand_made_small() {
        let stand = [0.3, 1.2, -0.6];
        let none = Shown { hands: [HandShown::default(); 2], ..both() };
        let (alone, _) = vertices(&HEAD, stand, 0.5, &none, &Colours::PLAIN);
        let mut one = none;
        one.hands[1].at = Some([0.2, -0.1, -0.05]);
        let (with, solid) = vertices(&HEAD, stand, 0.5, &one, &Colours::PLAIN);
        assert_eq!(with.len(), solid);
        let dot_vertices = &with[alone.len()..];
        assert_eq!(dot_vertices.len(), 10 * (2 * 6 - 2) * 3);
        let expected = [0.3 + 0.1, 1.2 - 0.05, -0.6 - 0.025];
        assert!(dot_vertices.iter().all(|v| (length(sub(at(v), expected)) - DOT * 0.5).abs() < 1e-5));
        // The head turned a quarter turn to the left: the hand to its right is at the room's −Z.
        let turned = Head { at: HEAD.at, axes: [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]] };
        let (with, _) = vertices(&turned, stand, 0.5, &one, &Colours::PLAIN);
        let expected = [0.3 - 0.025, 1.2 - 0.05, -0.6 - 0.1];
        assert!(with[alone.len()..].iter().all(|v| (length(sub(at(v), expected)) - DOT * 0.5).abs() < 1e-5));
        // Far from the head, or not a place: no dot.
        for far in [[0.0, -1.0, 0.0], [f64::NAN, 0.0, 0.0]] {
            one.hands[1].at = Some(far);
            assert_eq!(vertices(&HEAD, stand, 0.5, &one, &Colours::PLAIN).0.len(), alone.len());
        }
    }

    /// An area lights up with a hand in it, more when it is held, and with the room changing.
    #[test]
    fn an_area_lights_up_as_the_gesture_goes() {
        let hand = |inside: bool, state: State| HandShown { area: true, at: None, inside, state, pressed: false };
        let rest = area_look(&hand(false, State::Idle), 0.0);
        let inside = area_look(&hand(true, State::Idle), 0.0);
        let armed = area_look(&hand(true, State::Armed), 0.0);
        assert!(!rest.0 && inside.0 && armed.0);
        assert!(rest.1 < inside.1 && inside.1 < armed.1, "the area");
        assert!(rest.2 < inside.2 && inside.2 < armed.2, "the ball its pull counts at");
        let flashed = area_look(&hand(false, State::Idle), 1.0);
        assert!(flashed.0 && flashed.1 > 0.999 && flashed.2 > 0.999, "{flashed:?}");
        assert_eq!(area_look(&hand(false, State::Idle), f64::NAN), rest);
    }

    /// It stands in front of the head and a little below, level; it eases back there as the head
    /// turns, is put there at once after a jump, and keeps its side while the head looks straight
    /// down.
    #[test]
    fn it_stands_in_front_of_the_head_and_follows_it() {
        let close = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9);
        let mut stand = Stand::default();
        let first = stand.step(&HEAD, 0.011);
        assert!(close(first, [0.0, 1.6 - MINI_BELOW, -MINI_AHEAD]), "{first:?}");
        // The head turned a quarter turn to the left: in front of it is the room's −X now.
        let turned = Head { at: HEAD.at, axes: [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]] };
        let target = [-MINI_AHEAD, 1.6 - MINI_BELOW, 0.0];
        let next = stand.step(&turned, 0.1);
        let share = 1.0 - (-FOLLOW_RATE * 0.1_f64).exp();
        assert!(close(next, add(first, scale(sub(target, first), share))), "{next:?}");
        for _ in 0..200 {
            stand.step(&turned, 0.011);
        }
        assert!(length(sub(stand.step(&turned, 0.011), target)) < 1e-3, "it gets there");
        // Looking straight down: it stays on the side the head last faced.
        let down = Head { at: HEAD.at, axes: [[0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] };
        assert!(length(sub(stand.step(&down, 0.011), target)) < 1e-3);
        // The head far away at once: no gliding across the room.
        let jumped = Head { at: [5.0, 1.6, 5.0], ..HEAD };
        assert!(close(stand.step(&jumped, 0.011), [5.0, 1.6 - MINI_BELOW, 5.0 - MINI_AHEAD]));
        // Put away and shown again: in front of the head at once.
        stand.forget();
        assert!(close(stand.step(&HEAD, 0.011), first));
        // A time that is not one: at once too.
        assert!(close(stand.step(&turned, f64::NAN), target));
    }

    /// Numbers that are not numbers draw nothing.
    #[test]
    fn hostile_numbers_draw_nothing() {
        for (stand, size) in [([f64::NAN, 0.0, 0.0], 0.35), ([0.0; 3], f64::NAN), ([0.0; 3], 0.0), ([0.0; 3], -1.0), ([f64::INFINITY; 3], 0.35)] {
            assert_eq!(vertices(&HEAD, stand, size, &both(), &Colours::PLAIN), (Vec::new(), 0));
        }
        // A wild area is drawn within its bounds.
        let wild = Shown { zone: Zone { side: f64::NAN, up: 9.0, forward: -9.0, radius: f64::INFINITY, pull: -1.0 }, ..both() };
        let (all, _) = vertices(&HEAD, [0.0, 1.46, -0.45], MINI_SCALE, &wild, &Colours::PLAIN);
        assert!(all.iter().all(|v| v.position.iter().chain(&v.colour).all(|x| x.is_finite())));
    }
}
