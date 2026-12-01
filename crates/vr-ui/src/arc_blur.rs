//! The workpiece blurred behind the tool arc (docs/vr.md, "The model behind the tool arc"): while
//! the arc shows and Preferences › XR › VR › Tool arc › Blur the model behind the arc is on, the
//! model is blurred round the arc's cards wherever it comes near them (in front of them, or
//! [`TOUCH`] + [`FADE`] card half-sizes behind their middles or nearer), fading to sharp at the
//! band's edge and with the distance, and the model's depth there is pushed behind the arc, so its
//! icons are seen whole over the workpiece instead of half inside it. Where the model is well
//! behind the arc nothing changes. Only the model's picture is blurred: the room's backdrop, the
//! real room, the floor's grid, the controllers and the arc itself stay sharp.
//!
//! - The band ([`Band::of`]) follows the line through the cards' middles as the eye sees them:
//!   the row's from left to right, each column's out from the row, neighbours joined where they
//!   stand together. It is fully blurred within [`INNER`] card half-sizes of that line and sharp
//!   again past [`INNER`] + [`FEATHER`], so it follows the curved row in perspective and grows and
//!   shrinks with the cards as they pop in and away. Each piece carries its cards' distance along
//!   the view, so the strength follows the arc's own depth along the row.
//! - Whether it runs at all ([`reaches`]): the model's box against the band, each frame on the
//!   CPU; a model whose box is off the band or farther than its fade draws nothing extra, and the
//!   strength eases in and out over [`FADE_TIME`] ([`ease`]), so nothing pops.
//! - The blur ([`Blur::draw`]) is drawn only over the band's box, in pictures [`SHRINK`] times
//!   smaller each way than the model's and only as big as that box (made again only when the box
//!   outgrows them, or shrinks to a quarter): the model's picture shrunk (each pixel the mean of the
//!   four by four under it: four filtered reads), with the band's strength beside it (the band's
//!   coverage times how near the model is: its depth read once under the pixel, or the nearest of
//!   nine reads round it with [`DEPTH_READS`], which lets the blur reach past the edge of a near
//!   part); then both blurred across and down together (a Gaussian of four small pixels reaching
//!   ten each way, [`BLUR_PAIRS`] filtered reads of each a side), which also smooths the strength
//!   where the model's depth jumps. Both are live tuning, for measuring: the defaults are the
//!   cheaper look (2026-12-01; the whole blur measured 1.2 to 1.8 ms of a Quest 3's GPU a frame
//!   before). The eye's picture mixes the
//!   model toward the blurred one by the strength (`fs_eye`), and `model_depth` pushes the model's
//!   depth there behind the arc's farthest card ([`Band::behind`]). With the soft silhouette
//!   (`switches::SOFT_SILHOUETTE`, [`SOFT_FLOOR`]) the strength is weighed by the model's coverage
//!   before the blur and divided by the blurred coverage after it, so the blurred model's outline
//!   and holes fade into what is behind them instead of ending at the sharp silhouette.

use egui_wgpu::wgpu;
use solidcraft_vr::tool_arc::{AddTo, CARD_SIZE, Card, Entry, Place};
use solidcraft_xr::view::{self, Mat4};

/// The blurred pictures are this many times smaller than the model's, each way.
pub const SHRINK: u32 = 4;

/// The band is fully blurred within this many card half-sizes of the line through the cards'
/// middles (enough for a hovered card's icon, its rise and its swing)...
pub const INNER: f64 = 2.0;

/// ...and fades to sharp over this many more.
pub const FEATHER: f64 = 3.0;

/// The model is blurred fully where it is at most this many card half-sizes behind a card's
/// middle along the view (its icon's back: the icon is going into it), or in front of the card...
pub const TOUCH: f64 = 1.0;

/// ...and not at all from this many half-sizes further behind on (one card size), smoothly
/// between.
pub const FADE: f64 = 2.0;

/// How fast the blur comes in as the model comes near the arc, and goes as it leaves (seconds: the
/// time constant; nearly all of the way in three of them).
pub const FADE_TIME: f64 = 0.08;

/// The model's depth is read this far either way round each small pixel (pixels of the model's
/// picture), the nearest kept, where [`DEPTH_READS`] asks for nine reads: the blur then reaches
/// that far past the edge of a near part of the model, about as far as the blur spreads it.
const SPREAD: f32 = 12.0;

/// How many reads of the model's depth make a small pixel's strength (live tuning,
/// `solidcraft_vr_ui::arc_blur::DEPTH_READS`): 1, the one under the pixel, with the band's pieces
/// gone through once (the default since 2026-12-01: the blur stops at a near part's own edge, the
/// blurring passes soften that); 9 (anything above 4.5), the nearest of nine [`SPREAD`] apart, the
/// pieces gone through twice, as before.
const DEPTH_READS: f64 = 1.0;

/// How faint the blurred model may be and still take the band's full strength, where the soft
/// silhouette is on (`switches::SOFT_SILHOUETTE`; live tuning,
/// `solidcraft_vr_ui::arc_blur::SOFT_FLOOR`, 1/255 to 1). The shrinking pass weighs each small
/// pixel's strength by how much of it the model covers, the blurring passes spread both alike, and
/// `fs_eye` divides the one by the other: so past the model's outline and into its holes the
/// strength is the nearby model's, and the blurred model fades into what is behind it over the
/// blur's own reach. Where the blurred model's coverage is below this the strength falls off with
/// it instead: lower reaches farther into the blur's faint tail (where 8-bit pictures are coarse),
/// higher stops the soft edge sooner.
const SOFT_FLOOR: f64 = 0.0625;

/// How many pairs of filtered reads each way the blurring passes take (live tuning,
/// `solidcraft_vr_ui::arc_blur::BLUR_PAIRS`, 1 to 5): the same Gaussian of four small pixels to
/// ten each way, read at fewer places farther apart. 5 is the blur as before 2026-12-01 (eleven
/// reads a picture a pass, neighbouring pixels read in pairs); the default 2 takes five, a little
/// coarser.
const BLUR_PAIRS: f64 = 2.0;

/// The blurring passes' reach each way at five pairs, in pairs (two pixels a pair).
const FULL_PAIRS: u32 = 5;

/// The blurring passes' uniform: the pairs and how many small pixels apart a pair's reads stand,
/// and the dual filter's reach ([`KAWASE_OFFSET`]).
const TAPS: u64 = 16;

/// How the shrunk model is blurred ([`Method`]): as the VR settings choose (`arc_blur_method`,
/// Options › Tool arc), unless live tuning (`solidcraft_vr_ui::arc_blur::BLUR_MODE`) names one for
/// measuring: 0 across then down, 1 the dual filter, 2 down and up. Below 0 (the default): the
/// setting's.
const BLUR_MODE: f64 = -1.0;

/// How many times the dual filter halves the shrunk model before it comes back up (live tuning,
/// `solidcraft_vr_ui::arc_blur::KAWASE_LEVELS`, 1 to 3): more is a wider blur, two more passes a
/// level.
const KAWASE_LEVELS: f64 = 2.0;

/// How far from a pixel's place the dual filter reads, in its half pixels (live tuning,
/// `solidcraft_vr_ui::arc_blur::KAWASE_OFFSET`, 0 to 4; 1 as the filter is described): more is a
/// wider blur at the same cost, coarser.
const KAWASE_OFFSET: f64 = 1.0;

/// How many reads the dual filter's way up takes (live tuning,
/// `solidcraft_vr_ui::arc_blur::KAWASE_UP_TAPS`): 8 as the filter is described (four a pixel away
/// along the axes, four half a pixel away along the diagonals, those weighted double); 4 (anything
/// up to 6) the diagonal four alone, cheaper and a little blockier.
const KAWASE_UP_TAPS: f64 = 8.0;

/// How many times the down-and-up blur halves the shrunk model before it comes back up (live
/// tuning, `solidcraft_vr_ui::arc_blur::DOWNUP_LEVELS`, 1 to 4): one filtered read a pixel each
/// way, so more is wider and blockier.
const DOWNUP_LEVELS: f64 = 2.0;

/// The most levels a blur goes down: the dual filter's three, the down-and-up blur's four.
const MAX_LEVELS: usize = 4;
const KAWASE_MAX_LEVELS: usize = 3;

/// How the shrunk model is blurred: the shrinking pass, which says where the model is blurred and
/// how strongly, is the same for each; what blurs the shrunk picture differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Across, then down ([`BLUR_PAIRS`]): three passes in all, the smoothest.
    Smooth,
    /// The dual filter, Dual Kawase as Marius Bjorge describes it ("Bandwidth-Efficient
    /// Rendering", SIGGRAPH 2015): down [`KAWASE_LEVELS`] times to half the size each way and back
    /// up, five filtered reads a pixel going down, eight (or four, [`KAWASE_UP_TAPS`]) going up.
    Kawase,
    /// Down [`DOWNUP_LEVELS`] times and back up the same way, one filtered read a pixel: the
    /// cheapest, blocky, and it can shimmer as the head moves.
    DownUp,
}

impl Method {
    /// The method the VR settings choose.
    pub fn of(setting: solidcraft_ui_egui::vr_settings::BlurMethod) -> Method {
        use solidcraft_ui_egui::vr_settings::BlurMethod;
        match setting {
            BlurMethod::Smooth => Method::Smooth,
            BlurMethod::DualKawase => Method::Kawase,
            BlurMethod::DownUp => Method::DownUp,
        }
    }

    /// The method live tuning names (`tuned`, [`BLUR_MODE`]: 0, 1 or 2, nearest), else `setting`.
    fn tuned(tuned: f64, setting: Method) -> Method {
        if !(tuned.is_finite() && tuned >= -0.5) {
            return setting;
        }
        match tuned.round() as i64 {
            0 => Method::Smooth,
            1 => Method::Kawase,
            _ => Method::DownUp,
        }
    }

    /// Its name, for `vr.state`.
    fn name(self) -> &'static str {
        match self {
            Method::Smooth => "smooth",
            Method::Kawase => "dual_kawase",
            Method::DownUp => "down_up",
        }
    }
}

/// Neighbouring cards of the row, or of a column, are joined into the band's line when their
/// middles are at most this far apart (metres): the row's stand 7 cm apart, a column's 6 cm. A card
/// flying away as the arc closes stands alone.
const JOIN: f64 = 0.16;

/// Inside the band the model's depth is pushed this many card half-sizes behind the farthest
/// card's middle (its icon reaches one half-size).
const BEHIND: f64 = 2.0;

/// The most pieces the band is made of (a palette column past the picture's edge is left out
/// before they are counted).
pub const MAX_SEGMENTS: usize = 96;

/// How far the blur reads each way (small pixels): the band's box is grown by this before it is
/// blurred, so no pixel of the box itself reads the blank beyond.
const REACH: u32 = 10;

/// The small pictures are made in steps of this many pixels each way, so a band that moves or
/// grows a little does not make them again.
const STEP: u32 = 64;

/// The uniform's rows before the pieces: the head, the place and the look.
const HEAD_ROWS: usize = 3;

/// The uniform's rows a piece: its ends, its reaches across the picture, its reaches in depth.
const PIECE_ROWS: usize = 3;

/// The band's uniform as the shader's `Band` reads it, at its largest.
const UNIFORM: u64 = 16 * (HEAD_ROWS + PIECE_ROWS * MAX_SEGMENTS) as u64;

/// A card nearer the eye than this along its view (metres) is not followed.
const NEAREST: f64 = 0.01;

/// One piece of the band in an eye's picture: from `a` to `b` (pixels of the model's picture,
/// from its top left), fully blurred within `inner` of the line between them and sharp from
/// `outer` on (pixels), where the model is at most `touch` along the view (metres) and not at all
/// from `clear` on; each at `a` and at `b`, and in proportion between. A single card is a piece
/// from its middle to itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub inner: [f32; 2],
    pub outer: [f32; 2],
    pub touch: [f32; 2],
    pub clear: [f32; 2],
}

/// WGSL's `smoothstep(e0, e1, x)`.
#[cfg(test)]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The distance along the view (metres) of a depth `z` read from the model's depth picture
/// (`reversed`: 1 near and 0 far, else 0 near and 1 far), as the shader's `distance_at` works it
/// out: the room's projection (`view::NEAR`, `view::FAR`) turned back.
#[cfg(test)]
pub fn distance(z: f32, reversed: bool) -> f32 {
    let room = if reversed { 1.0 - z } else { z };
    let (n, f) = (view::NEAR as f32, view::FAR as f32);
    n * f / (f - room * (f - n)).max(1e-6)
}

/// How strongly the model is blurred where it is `distance` along the view (metres), for a card
/// whose icon's back is `touch` along it and whose fade ends at `clear`: fully at `touch` and
/// nearer, not at all from `clear` on, smoothly between, as the shader works it out.
#[cfg(test)]
pub fn strength(distance: f32, touch: f32, clear: f32) -> f32 {
    1.0 - smoothstep(touch, clear.max(touch + 1e-4), distance)
}

impl Segment {
    /// How blurred the model is at `p` (pixels) by this piece, where it is `d` along the view
    /// (metres): the band's coverage (1 within its inner reach, 0 from its outer one on) times
    /// [`strength`], as the shader's `cover` works it out (which the tests check the band with).
    #[cfg(test)]
    pub fn cover(&self, p: [f32; 2], d: f32) -> f32 {
        let ab = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        let along = ab[0] * ab[0] + ab[1] * ab[1];
        let t = if along > 1e-6 { (((p[0] - self.a[0]) * ab[0] + (p[1] - self.a[1]) * ab[1]) / along).clamp(0.0, 1.0) } else { 0.0 };
        let q = [self.a[0] + ab[0] * t, self.a[1] + ab[1] * t];
        let r = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
        let between = |v: [f32; 2]| v[0] + (v[1] - v[0]) * t;
        let inner = between(self.inner);
        let outer = between(self.outer).max(inner + 1.0);
        (1.0 - smoothstep(inner, outer, r)) * strength(d, between(self.touch), between(self.clear))
    }

    /// The box it reaches (left, top, right, bottom; pixels).
    fn reach(&self) -> [f32; 4] {
        [
            (self.a[0] - self.outer[0]).min(self.b[0] - self.outer[1]),
            (self.a[1] - self.outer[0]).min(self.b[1] - self.outer[1]),
            (self.a[0] + self.outer[0]).max(self.b[0] + self.outer[1]),
            (self.a[1] + self.outer[0]).max(self.b[1] + self.outer[1]),
        ]
    }
}

/// The band round the tool arc's cards in one eye's picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub segments: Vec<Segment>,
    /// The box it covers (left, top, right, bottom; pixels of the model's picture), within the
    /// picture.
    pub rect: [f32; 4],
    /// The model's picture's size (pixels).
    pub size: [u32; 2],
    /// The depth (0 at the eye, 1 far) the model's is pushed back to inside the band: behind the
    /// arc's farthest card.
    pub behind: f32,
}

/// Where `p` (room) is in a picture of `size` pixels seen with `view_proj`: pixels from the top
/// left, its depth (0 near, 1 far) and its distance along the view (metres). `None` behind the
/// eye, nearer than [`NEAREST`], or not a number.
fn project(view_proj: &Mat4, p: [f64; 3], size: [f64; 2]) -> Option<([f64; 2], f64, f64)> {
    let [x, y, z, w] = view::apply(view_proj, p);
    let out = ([(x / w + 1.0) * 0.5 * size[0], (1.0 - y / w) * 0.5 * size[1]], z / w, w);
    (w > NEAREST && out.0.iter().all(|v| v.is_finite()) && out.1.is_finite()).then_some(out)
}

/// A card as the eye sees it: its middle (pixels), its half size there (pixels), its distance
/// along the view and its half size (metres).
#[derive(Clone, Copy, Debug)]
struct Stop {
    at: [f64; 2],
    half: f64,
    along: f64,
    metres: f64,
}

/// `card` as seen with `view_proj` in a picture of `size` pixels: `None` where it is behind or
/// at the eye, of no size, or not a number.
fn stop(card: &Card, view_proj: &Mat4, size: [f64; 2]) -> Option<Stop> {
    let metres = CARD_SIZE * card.scale * 0.5;
    if !(metres.is_finite() && metres > 0.0) {
        return None;
    }
    let (at, _, along) = project(view_proj, card.at, size)?;
    // The farther of its right and its up edges' middles, so a card seen edge-on still counts
    // whole.
    let edge = |axis: [f64; 3]| {
        let (p, _, _) = project(view_proj, [0, 1, 2].map(|k| card.at[k] + axis[k] * metres), size)?;
        let d = ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2)).sqrt();
        d.is_finite().then_some(d)
    };
    let half = edge(card.axes[0]).into_iter().chain(edge(card.axes[1])).fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.max(d))))?;
    Some(Stop { at, half: half.clamp(0.5, size[0].max(size[1])), along, metres })
}

/// The piece of the band from `a` to `b`.
fn segment(a: &Stop, b: &Stop) -> Segment {
    let point = |s: &Stop| [s.at[0] as f32, s.at[1] as f32];
    let inner = |s: &Stop| ((s.half * INNER) as f32).max(1.0);
    let outer = |s: &Stop| ((s.half * (INNER + FEATHER)) as f32).max(inner(s) + 1.0);
    let touch = |s: &Stop| (s.along + s.metres * TOUCH) as f32;
    let clear = |s: &Stop| (s.along + s.metres * (TOUCH + FADE)) as f32;
    Segment {
        a: point(a),
        b: point(b),
        inner: [inner(a), inner(b)],
        outer: [outer(a), outer(b)],
        touch: [touch(a), touch(b)],
        clear: [clear(a), clear(b)],
    }
}

/// Whose column a card is in, to tell the columns apart: a row item's, or a row "+"'s while the arc
/// is arranged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    Item(usize),
    End(bool),
    Other,
}

/// The column `card` stands in (whose, and above the row or not) and its place there; `None` for
/// a card of the row.
fn column_of(card: &Card) -> Option<((Owner, bool), usize)> {
    let Place::Column { up, index } = card.place else { return None };
    let owner = match card.entry {
        Entry::Column { item, .. } | Entry::ColumnAdd { item, .. } | Entry::Offer { to: AddTo::Column { item, .. }, .. } => Owner::Item(item),
        Entry::Offer { to: AddTo::End { right }, .. } => Owner::End(right),
        _ => Owner::Other,
    };
    Some(((owner, up), index))
}

/// The distance between two room points (metres).
fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// The pairs of `cards` (indices) the band's line joins: neighbours along the row, from left to
/// right; neighbours along each column, out from the row; and each column's first card with the
/// row's card nearest it. Only pairs at most [`JOIN`] apart.
fn joins(cards: &[Card]) -> Vec<(usize, usize)> {
    let near = |i: usize, j: usize| apart(cards[i].at, cards[j].at) <= JOIN;
    let mut row: Vec<(usize, usize)> =
        cards.iter().enumerate().filter_map(|(k, c)| if let Place::Row(p) = c.place { Some((p, k)) } else { None }).collect();
    row.sort_by_key(|(place, _)| *place);
    let mut out: Vec<(usize, usize)> = row.windows(2).map(|w| (w[0].1, w[1].1)).filter(|(i, j)| near(*i, *j)).collect();
    let mut columns: std::collections::BTreeMap<(Owner, bool), Vec<(usize, usize)>> = std::collections::BTreeMap::new();
    for (k, card) in cards.iter().enumerate() {
        if let Some((key, index)) = column_of(card) {
            columns.entry(key).or_default().push((index, k));
        }
    }
    for column in columns.values_mut() {
        column.sort_by_key(|(index, _)| *index);
        let Some(&(_, first)) = column.first() else { continue };
        let foot = row.iter().map(|(_, k)| *k).min_by(|a, b| apart(cards[*a].at, cards[first].at).total_cmp(&apart(cards[*b].at, cards[first].at)));
        out.extend(foot.map(|k| (k, first)).filter(|(i, j)| near(*i, *j)));
        out.extend(column.windows(2).map(|w| (w[0].1, w[1].1)).filter(|(i, j)| near(*i, *j)));
    }
    out
}

impl Band {
    /// The band round `cards` as the eye at `eye` (room) sees them with `view_proj` (the room's
    /// view and projection, `view::room_view_proj`), in a picture of `size` pixels: a piece for
    /// each pair of neighbours ([`joins`]) and one for each card joined to none. `None` where no
    /// card is in the picture: none at all, all behind the eye or off the picture, or what is
    /// given is not a number (a card that is not one is passed over).
    pub fn of(cards: &[Card], view_proj: &Mat4, eye: [f64; 3], size: [u32; 2]) -> Option<Band> {
        if cards.is_empty()
            || size[0] == 0
            || size[1] == 0
            || !eye.iter().all(|v| v.is_finite())
            || !view_proj.iter().flatten().all(|v| v.is_finite())
        {
            return None;
        }
        let px = [f64::from(size[0]), f64::from(size[1])];
        let stops: Vec<Option<Stop>> = cards.iter().map(|c| stop(c, view_proj, px)).collect();
        let mut joined = vec![false; cards.len()];
        let mut segments = Vec::new();
        for (i, j) in joins(cards) {
            if let (Some(Some(a)), Some(Some(b))) = (stops.get(i), stops.get(j)) {
                segments.push(segment(a, b));
                joined[i] = true;
                joined[j] = true;
            }
        }
        for (s, joined) in stops.iter().zip(&joined) {
            if let (Some(s), false) = (s, joined) {
                segments.push(segment(s, s));
            }
        }
        let (w, h) = (size[0] as f32, size[1] as f32);
        segments.retain(|s| {
            let [l, t, r, b] = s.reach();
            r > 0.0 && b > 0.0 && l < w && t < h
        });
        segments.truncate(MAX_SEGMENTS);
        let rect = segments.iter().map(Segment::reach).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
        let rect = [rect[0].clamp(0.0, w), rect[1].clamp(0.0, h), rect[2].clamp(0.0, w), rect[3].clamp(0.0, h)];
        if !(rect[2] > rect[0] && rect[3] > rect[1]) {
            return None;
        }
        // Behind the farthest card: each card's middle pushed away from the eye by BEHIND
        // half-sizes, the farthest of those.
        let behind = cards
            .iter()
            .zip(&stops)
            .filter(|(_, s)| s.is_some())
            .filter_map(|(c, _)| {
                let away = [0, 1, 2].map(|k| c.at[k] - eye[k]);
                let length = away.iter().map(|v| v * v).sum::<f64>().sqrt();
                let push = CARD_SIZE * c.scale * 0.5 * BEHIND / length;
                (length > 1e-9 && push.is_finite()).then(|| project(view_proj, [0, 1, 2].map(|k| c.at[k] + away[k] * push), px)).flatten()
            })
            .map(|(_, depth, _)| depth)
            .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.max(d))))
            .map_or(1.0, |d| d.clamp(0.0, 1.0)) as f32;
        Some(Band { segments, rect, size, behind })
    }

    /// How blurred the model is at `p` (pixels of its picture), where it is `d` along the view
    /// (metres): the most of every piece.
    #[cfg(test)]
    pub fn at(&self, p: [f32; 2], d: f32) -> f32 {
        self.segments.iter().map(|s| s.cover(p, d)).fold(0.0, f32::max)
    }

    /// The band's box: 0 to 1 across and down the picture.
    pub fn uv(&self) -> [f32; 4] {
        let [w, h] = self.size.map(|v| v.max(1) as f32);
        [self.rect[0] / w, self.rect[1] / h, self.rect[2] / w, self.rect[3] / h]
    }

    /// The band's box in a picture of `drawn` pixels (the eye's, which the model's spans): x, y,
    /// width and height for a scissor, whole pixels round it. `None` where it covers none.
    pub fn scissor(&self, drawn: [u32; 2]) -> Option<[u32; 4]> {
        let [l, t, r, b] = self.uv();
        let edge = |v: f32, n: u32, up: bool| (if up { (v * n as f32).ceil() } else { (v * n as f32).floor() }).clamp(0.0, n as f32) as u32;
        let (x0, y0, x1, y1) = (edge(l, drawn[0], false), edge(t, drawn[1], false), edge(r, drawn[0], true), edge(b, drawn[1], true));
        (x1 > x0 && y1 > y0).then(|| [x0, y0, x1 - x0, y1 - y0])
    }
}

/// The eight corners of the box from `min` to `max`.
pub fn corners(min: [f64; 3], max: [f64; 3]) -> [[f64; 3]; 8] {
    std::array::from_fn(|k| [0, 1, 2].map(|axis| if k >> axis & 1 == 1 { max[axis] } else { min[axis] }))
}

/// Whether the model, inside the box with `corners` (room), may come near enough the arc's
/// `cards` for the blur to show, as the eye with `view_proj` sees them: the box overlaps the band
/// on the picture, and its nearest corner along the view is no farther than the farthest card's
/// fade ([`TOUCH`] + [`FADE`] half-sizes behind it). It may say yes where the model itself stays
/// clear (a box is bigger than what is in it), never no where it comes near; a box round the eye
/// is near. No cards, or a box that is not a number: no.
pub fn reaches(cards: &[Card], view_proj: &Mat4, corners: &[[f64; 3]; 8]) -> bool {
    if !corners.iter().flatten().all(|v| v.is_finite()) || !view_proj.iter().flatten().all(|v| v.is_finite()) {
        return false;
    }
    // In a picture of a stand-in size (any will do: both are measured in it).
    const SIDE: f64 = 2000.0;
    let unit = [SIDE, SIDE];
    let mut band: Option<[f64; 4]> = None;
    let mut farthest = f64::NEG_INFINITY;
    for s in cards.iter().filter_map(|c| stop(c, view_proj, unit)) {
        let r = s.half * (INNER + FEATHER);
        let b = [s.at[0] - r, s.at[1] - r, s.at[0] + r, s.at[1] + r];
        band = Some(band.map_or(b, |a| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]));
        farthest = farthest.max(s.along + s.metres * (TOUCH + FADE));
    }
    let Some(band) = band else { return false };
    let seen: Vec<[f64; 4]> = corners.iter().map(|c| view::apply(view_proj, *c)).collect();
    let ahead: Vec<&[f64; 4]> = seen.iter().filter(|[_, _, _, w]| *w > NEAREST).collect();
    if ahead.is_empty() {
        return false;
    }
    if ahead.len() < seen.len() {
        // Round the eye: it may be anywhere in the picture, and nearer than the arc.
        return true;
    }
    let nearest = ahead.iter().map(|[_, _, _, w]| *w).fold(f64::INFINITY, f64::min);
    let at = |&[x, y, _, w]: &[f64; 4]| [(x / w + 1.0) * 0.5 * SIDE, (1.0 - y / w) * 0.5 * SIDE];
    let boxed = ahead.iter().copied().map(at).fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |a, p| {
        [a[0].min(p[0]), a[1].min(p[1]), a[2].max(p[0]), a[3].max(p[1])]
    });
    nearest <= farthest && boxed[0] <= band[2] && boxed[2] >= band[0] && boxed[1] <= band[3] && boxed[3] >= band[1]
}

/// The blur's strength `fade` (0 to 1) a frame of `dt` seconds later, easing toward 1 while the
/// model is `near` the arc ([`reaches`]) and toward 0 while not, over [`FADE_TIME`]; 0 once it is
/// all but gone, so the passes stop. What is not a number counts as none, a frame that is not a
/// time as no time.
pub fn ease(fade: f32, near: bool, dt: f64) -> f32 {
    let fade = if fade.is_finite() { fade.clamp(0.0, 1.0) } else { 0.0 };
    let target = if near { 1.0 } else { 0.0 };
    let k = if dt.is_finite() && dt > 0.0 { (1.0 - (-dt / FADE_TIME).exp()) as f32 } else { 0.0 };
    let next = fade + (target - fade) * k;
    if near && next > 0.995 {
        1.0
    } else if !near && next < 0.01 {
        0.0
    } else {
        next
    }
}

/// The small grid of a model's picture of `size` pixels: [`SHRINK`] times smaller each way, at
/// least one pixel.
fn small_size(size: [u32; 2]) -> [u32; 2] {
    size.map(|v| v.div_ceil(SHRINK).max(1))
}

/// Where in the small grid of a model's picture of `size` pixels the blur is drawn for a band's
/// box `rect` (pixels): its first small pixel and its size, the box grown by [`REACH`] and held to
/// the grid. `None` where it covers none.
fn window(rect: [f32; 4], size: [u32; 2]) -> Option<([u32; 2], [u32; 2])> {
    let small = small_size(size);
    let scale = [0, 1].map(|k| small[k] as f32 / size[k].max(1) as f32);
    let reach = REACH as f32;
    let at = |v: f32, k: usize, up: bool| {
        let v = v * scale[k];
        (if up { v.ceil() + reach } else { v.floor() - reach }).clamp(0.0, small[k] as f32) as u32
    };
    let (x0, y0, x1, y1) = (at(rect[0], 0, false), at(rect[1], 1, false), at(rect[2], 0, true), at(rect[3], 1, true));
    (x1 > x0 && y1 > y0).then(|| ([x0, y0], [x1 - x0, y1 - y0]))
}

/// How big the small pictures are made for a window of `needed` small pixels in a grid of
/// `grid`, given those made before (`made`): those, while the window fits them and its own size
/// (rounded up to [`STEP`]) is at least a quarter of theirs; else the window's own.
fn allocation(needed: [u32; 2], made: Option<[u32; 2]>, grid: [u32; 2]) -> [u32; 2] {
    let own: [u32; 2] = [0, 1].map(|k| needed[k].max(1).div_ceil(STEP).saturating_mul(STEP).min(grid[k].max(needed[k])).max(1));
    let area = |s: [u32; 2]| u64::from(s[0]) * u64::from(s[1]);
    match made {
        Some(m) if needed[0] <= m[0] && needed[1] <= m[1] && area(own) * 4 >= area(m) => m,
        _ => own,
    }
}

/// The map from the eye's picture (0 to 1 across and down) into the small pictures as drawn:
/// their place = picture place × `[0..2]` + `[2..4]`, for a window starting at `origin` of a grid
/// of `grid` small pixels, in pictures of `made` pixels. What `fs_eye` and `model_depth` read
/// them with; all zeros reads nothing.
fn map(grid: [u32; 2], origin: [u32; 2], made: [u32; 2]) -> [f32; 4] {
    let m = made.map(|v| v.max(1) as f32);
    [grid[0] as f32 / m[0], grid[1] as f32 / m[1], -(origin[0] as f32) / m[0], -(origin[1] as f32) / m[1]]
}

/// The blurring passes' pairs of reads each way for a tuned `value` ([`BLUR_PAIRS`]): the nearest
/// whole number from 1 to [`FULL_PAIRS`]; what is not a number, all of them.
fn pairs(value: f64) -> u32 {
    if value.is_finite() { value.round().clamp(1.0, f64::from(FULL_PAIRS)) as u32 } else { FULL_PAIRS }
}

/// The dual filter's pictures below small pictures of `size`: each half the one before each way
/// (rounded up, at least a pixel), [`MAX_LEVELS`] of them.
fn level_sizes(size: [u32; 2]) -> Vec<[u32; 2]> {
    std::iter::successors(Some(size), |s| Some(s.map(|v| v.div_ceil(2).max(1)))).skip(1).take(MAX_LEVELS).collect()
}

/// The window, `needed` small pixels at the shrunk model's size, at the dual filter's level
/// `level` (0: the shrunk model's own), within pictures of `size` there.
fn level_window(needed: [u32; 2], level: usize, size: [u32; 2]) -> [u32; 4] {
    let at = |v: u32, k: usize| v.div_ceil(1 << level.min(16)).max(1).min(size[k]);
    [0, 0, at(needed[0], 0), at(needed[1], 1)]
}

/// A blur's levels for a tuned `value` ([`KAWASE_LEVELS`], [`DOWNUP_LEVELS`]): the nearest whole
/// number from 1 to `most`; what is not a number, two.
fn levels(value: f64, most: usize) -> usize {
    if value.is_finite() { value.round().clamp(1.0, most as f64) as usize } else { 2.min(most) }
}

/// The dual filter's reach for a tuned `value` ([`KAWASE_OFFSET`]): from 0 to 4; what is not a
/// number, 1.
fn offset(value: f64) -> f32 {
    if value.is_finite() { value.clamp(0.0, 4.0) as f32 } else { 1.0 }
}

/// The soft silhouette's floor for a tuned `value` ([`SOFT_FLOOR`]) where it is `on`: from 1/255
/// to 1, what is not a number the default; 0 where it is off (the strength as before, unweighed).
/// What the shrinking pass (`look.w`) and `fs_eye` (`U.top.w`) are told.
fn soft_floor(on: bool, value: f64) -> f32 {
    if !on {
        0.0
    } else if value.is_finite() {
        value.clamp(1.0 / 255.0, 1.0) as f32
    } else {
        SOFT_FLOOR as f32
    }
}

/// The blurring passes' uniform ([`TAPS`]) for `pairs` each way: those, and how many small pixels
/// apart a pair's places stand, so the last pair still reaches as far as five neighbouring pairs
/// do; then the dual filter's reach (`offset`) and its reads on the way up (`up`: 8, or 4).
fn taps(pairs: u32, offset: f32, up: u32) -> [u8; TAPS as usize] {
    let pairs = pairs.clamp(1, FULL_PAIRS);
    let apart = FULL_PAIRS as f32 / pairs as f32;
    let up = if up < 6 { 4.0 } else { 8.0 };
    let mut out = [0; TAPS as usize];
    for (bytes, v) in out.as_chunks_mut::<4>().0.iter_mut().zip([pairs as f32, apart, offset, up]) {
        *bytes = v.to_le_bytes();
    }
    out
}

/// The band's uniform as the shader's `Band` takes it into `out` (cleared first): how many pieces,
/// the model's pixels a small pixel and whether its depth runs `reversed`; where the window starts
/// (`origin`) and the eye's nearest and farthest depth; the strength `fade`, how many reads of the
/// depth make a pixel's strength (`reads`, [`DEPTH_READS`]) and whether the strength is weighed by
/// the model's coverage (`soft` above 0, [`soft_floor`]); then each piece's rows. Only the rows
/// used are written.
fn uniform(out: &mut Vec<u8>, band: &Band, origin: [u32; 2], reversed: bool, fade: f32, reads: f32, soft: f32) {
    let count = band.segments.len().min(MAX_SEGMENTS);
    let small = small_size(band.size);
    let scale = [0, 1].map(|k| band.size[k] as f32 / small[k].max(1) as f32);
    let head: [[f32; 4]; HEAD_ROWS] = [
        [count as f32, scale[0], scale[1], if reversed { 1.0 } else { 0.0 }],
        [origin[0] as f32, origin[1] as f32, view::NEAR as f32, view::FAR as f32],
        [
            if fade.is_finite() { fade.clamp(0.0, 1.0) } else { 0.0 },
            SPREAD,
            if reads > 4.5 { 9.0 } else { 1.0 },
            if soft > 0.0 { 1.0 } else { 0.0 },
        ],
    ];
    out.clear();
    let pieces = band.segments.iter().take(count).flat_map(|s| {
        [[s.a[0], s.a[1], s.b[0], s.b[1]], [s.inner[0], s.inner[1], s.outer[0], s.outer[1]], [s.touch[0], s.touch[1], s.clear[0], s.clear[1]]]
    });
    out.extend(head.into_iter().chain(pieces).flatten().flat_map(f32::to_le_bytes));
}

/// The shrinking pass's shader, for the model's depth picture of `kind` (`texture_depth_2d` or
/// the multisampled one): the model's picture shrunk (`fs_shrink`) with the band's strength.
fn shrink_shader(kind: &str) -> String {
    format!(
        r#"
struct Band {{
    // x: how many pieces; y, z: the model's picture's pixels a small pixel, across and down;
    // w: its depth runs reversed (1: 1 near, 0 far).
    head: vec4<f32>,
    // x, y: where the window starts in the small grid (small pixels); z, w: the eye's nearest
    // and farthest depth (metres).
    place: vec4<f32>,
    // x: how strongly it shows now (0 to 1); y: how far round a pixel the model's depth is read
    // (pixels of the model's picture); z: how many reads of it (1 or 9); w: the strength is
    // weighed by how much of the pixel the model covers (1: the soft silhouette, `fs_eye` divides
    // it out again after the blur).
    look: vec4<f32>,
    // Three rows a piece: its ends (pixels of the model's picture); how far from the line between
    // them it is fully blurred and how far it reaches, at each end (pixels); where the model is
    // near enough to be blurred fully and where not at all, at each end (metres along the view).
    rows: array<vec4<f32>, {rows}>,
}};
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var<uniform> band: Band;
@group(0) @binding(3) var depth: {kind};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {{
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}}

// How far along the view the model is at `p` (pixels of its picture), metres: its depth read and
// turned back through the room's projection (the far distance where nothing was drawn).
fn distance_at(p: vec2<f32>) -> f32 {{
    let dims = vec2<f32>(textureDimensions(depth));
    let at = vec2<i32>(clamp(floor(p * dims / vec2<f32>(textureDimensions(src))), vec2<f32>(0.0), dims - 1.0));
    let z = textureLoad(depth, at, 0);
    let room = select(z, 1.0 - z, band.head.w > 0.5);
    let n = band.place.z;
    let f = band.place.w;
    return n * f / max(f - room * (f - n), 1e-6);
}}

// The nearest the model is round `p`: nine reads, a spread apart.
fn nearest(p: vec2<f32>) -> f32 {{
    var d = 1e9;
    for (var y = -1; y <= 1; y = y + 1) {{
        for (var x = -1; x <= 1; x = x + 1) {{
            d = min(d, distance_at(p + vec2<f32>(f32(x), f32(y)) * band.look.y));
        }}
    }}
    return d;
}}

// How blurred the model is at `p` (pixels of its picture), where it is `d` along the view: for
// each piece its band's coverage (1 within its inner reach, 0 from its outer one on) times its
// strength (1 where the model is at most `touch` away, 0 from `clear` on), smoothly between; the
// most of every piece. A negative `d` counts the coverage alone.
fn cover(p: vec2<f32>, d: f32) -> f32 {{
    var m = 0.0;
    let n = u32(clamp(band.head.x, 0.0, {pieces}.0));
    for (var k = 0u; k < n; k = k + 1u) {{
        let ends = band.rows[3u * k];
        let reach = band.rows[3u * k + 1u];
        let deep = band.rows[3u * k + 2u];
        let ab = ends.zw - ends.xy;
        let along = dot(ab, ab);
        var t = 0.0;
        if (along > 1e-6) {{
            t = clamp(dot(p - ends.xy, ab) / along, 0.0, 1.0);
        }}
        let r = length(p - (ends.xy + ab * t));
        let inner = mix(reach.x, reach.y, t);
        let outer = max(mix(reach.z, reach.w, t), inner + 1.0);
        var s = 1.0;
        if (d >= 0.0) {{
            let touch = mix(deep.x, deep.y, t);
            let clear = max(mix(deep.z, deep.w, t), touch + 1e-4);
            s = 1.0 - smoothstep(touch, clear, d);
        }}
        m = max(m, (1.0 - smoothstep(inner, outer, r)) * s);
    }}
    return m;
}}

struct Shrunk {{ @location(0) colour: vec4<f32>, @location(1) cover: vec4<f32> }};

// The model's picture a quarter as big each way: each pixel the mean of the four by four under it
// (four filtered reads, each the mean of two by two), colours times alpha as the picture has
// them; and the band's strength there: from one read of the model's depth under the pixel and
// one look at the band's pieces, or (look.z 9) from the nearest of nine reads round it, read only
// where the pieces' coverage alone says the band is there; with the soft silhouette (look.w)
// times how much of the pixel the model covers (its alpha, already read: no read more), so the
// blur spreads it as it spreads the model's own coverage.
@fragment
fn fs_shrink(@builtin(position) pos: vec4<f32>) -> Shrunk {{
    let dims = vec2<f32>(textureDimensions(src));
    let middle = (pos.xy + band.place.xy) * band.head.yz;
    let uv = middle / dims;
    let d = vec2<f32>(1.0, 1.0) / dims;
    var o: Shrunk;
    o.colour = 0.25 * (textureSampleLevel(src, smp, uv - d, 0.0)
        + textureSampleLevel(src, smp, uv + vec2<f32>(d.x, -d.y), 0.0)
        + textureSampleLevel(src, smp, uv + vec2<f32>(-d.x, d.y), 0.0)
        + textureSampleLevel(src, smp, uv + d, 0.0));
    var m = 0.0;
    if (band.look.z > 4.5) {{
        if (cover(middle, -1.0) > 0.0) {{
            m = cover(middle, nearest(middle)) * band.look.x;
        }}
    }} else {{
        m = cover(middle, distance_at(middle)) * band.look.x;
    }}
    if (band.look.w > 0.5) {{
        m = m * clamp(o.colour.a, 0.0, 1.0);
    }}
    o.cover = vec4<f32>(m, 0.0, 0.0, 1.0);
    return o;
}}
"#,
        rows = PIECE_ROWS * MAX_SEGMENTS,
        pieces = MAX_SEGMENTS,
    )
}

/// The blurring passes' shader: the shrunk model and its strength blurred together across
/// (`fs_across`) and down (`fs_down`).
const BLUR_SHADER: &str = r#"
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var strength: texture_2d<f32>;
// x: how many pairs of reads each way (1 to 5); y: how many small pixels apart a pair's two
// pixels stand (1 at five pairs: neighbours).
struct Taps { way: vec4<f32> };
@group(0) @binding(3) var<uniform> taps: Taps;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

struct Blurred { @location(0) colour: vec4<f32>, @location(1) cover: vec4<f32> };

// One way of the blur (`way`: across or down), of the model and of its strength alike: a
// Gaussian of four small pixels reaching ten each way, read in pairs (one filtered read between
// the pair's two places, weighted for both): neighbouring pixels at five pairs, places farther
// apart at fewer.
fn blur(pos: vec2<f32>, way: vec2<f32>) -> Blurred {
    let dims = vec2<f32>(textureDimensions(src));
    let uv = pos / dims;
    let stride = way / dims;
    let pairs = i32(clamp(taps.way.x, 1.0, 5.0));
    let apart = clamp(taps.way.y, 1.0, 5.0);
    var sum = textureSampleLevel(src, smp, uv, 0.0);
    var cover = textureSampleLevel(strength, smp, uv, 0.0).r;
    var total = 1.0;
    for (var k = 0; k < pairs; k = k + 1) {
        let o1 = f32(2 * k + 1) * apart;
        let o2 = o1 + apart;
        let w1 = exp(-o1 * o1 / 32.0);
        let w2 = exp(-o2 * o2 / 32.0);
        let w = w1 + w2;
        let off = stride * (o1 + apart * w2 / w);
        sum = sum + (textureSampleLevel(src, smp, uv + off, 0.0) + textureSampleLevel(src, smp, uv - off, 0.0)) * w;
        cover = cover + (textureSampleLevel(strength, smp, uv + off, 0.0).r + textureSampleLevel(strength, smp, uv - off, 0.0).r) * w;
        total = total + 2.0 * w;
    }
    var o: Blurred;
    o.colour = sum / total;
    o.cover = vec4<f32>(cover / total, 0.0, 0.0, 1.0);
    return o;
}

@fragment
fn fs_across(@builtin(position) pos: vec4<f32>) -> Blurred {
    return blur(pos.xy, vec2<f32>(1.0, 0.0));
}

@fragment
fn fs_down(@builtin(position) pos: vec4<f32>) -> Blurred {
    return blur(pos.xy, vec2<f32>(0.0, 1.0));
}

// The dual filter (`BLUR_MODE` 1): the model and its strength alike taken down to a picture half
// as big each way, then back up, each read a filtered one between pixels. `taps.way.z` scales how
// far from the pixel's place the reads stand (1: as the filter is described).

// The model's colour and its strength at `uv`, added in `o` times `weight`.
fn gather(o: ptr<function, Blurred>, uv: vec2<f32>, weight: f32) {
    (*o).colour = (*o).colour + textureSampleLevel(src, smp, uv, 0.0) * weight;
    (*o).cover.r = (*o).cover.r + textureSampleLevel(strength, smp, uv, 0.0).r * weight;
}

// Down: a pixel of the half-size picture reads the bigger one at its own place, weighted four,
// and at the four corners half a pixel of the bigger one away, each weighted one.
@fragment
fn fs_kawase_down(@builtin(position) pos: vec4<f32>) -> Blurred {
    let dims = vec2<f32>(textureDimensions(src));
    let uv = pos.xy * 2.0 / dims;
    let h = 0.5 * taps.way.z / dims;
    var o: Blurred;
    o.colour = vec4<f32>(0.0);
    o.cover = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    gather(&o, uv, 4.0);
    gather(&o, uv + vec2<f32>(-h.x, -h.y), 1.0);
    gather(&o, uv + vec2<f32>(h.x, -h.y), 1.0);
    gather(&o, uv + vec2<f32>(-h.x, h.y), 1.0);
    gather(&o, uv + vec2<f32>(h.x, h.y), 1.0);
    o.colour = o.colour / 8.0;
    o.cover.r = o.cover.r / 8.0;
    return o;
}

// Up: a pixel of the twice-as-big picture reads the smaller one a pixel of it away along each
// axis, each weighted one, and half a pixel away along each diagonal, each weighted two; with
// `taps.way.w` 4 the diagonal four alone, weighted the same.
@fragment
fn fs_kawase_up(@builtin(position) pos: vec4<f32>) -> Blurred {
    let dims = vec2<f32>(textureDimensions(src));
    let uv = pos.xy * 0.5 / dims;
    let h = 0.5 * taps.way.z / dims;
    var o: Blurred;
    o.colour = vec4<f32>(0.0);
    o.cover = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    var total = 4.0;
    if (taps.way.w > 6.0) {
        gather(&o, uv + vec2<f32>(-2.0 * h.x, 0.0), 1.0);
        gather(&o, uv + vec2<f32>(2.0 * h.x, 0.0), 1.0);
        gather(&o, uv + vec2<f32>(0.0, -2.0 * h.y), 1.0);
        gather(&o, uv + vec2<f32>(0.0, 2.0 * h.y), 1.0);
        gather(&o, uv + vec2<f32>(-h.x, -h.y), 2.0);
        gather(&o, uv + vec2<f32>(h.x, -h.y), 2.0);
        gather(&o, uv + vec2<f32>(-h.x, h.y), 2.0);
        gather(&o, uv + vec2<f32>(h.x, h.y), 2.0);
        total = 12.0;
    } else {
        gather(&o, uv + vec2<f32>(-h.x, -h.y), 1.0);
        gather(&o, uv + vec2<f32>(h.x, -h.y), 1.0);
        gather(&o, uv + vec2<f32>(-h.x, h.y), 1.0);
        gather(&o, uv + vec2<f32>(h.x, h.y), 1.0);
    }
    o.colour = o.colour / total;
    o.cover.r = o.cover.r / total;
    return o;
}

// The down-and-up blur (`BLUR_MODE` 2): each pixel one filtered read of the picture it comes
// from, at its own place there. Going down, the read falls between the four pixels it stands for
// and takes their mean; coming up, it falls between the smaller picture's pixels round it.
@fragment
fn fs_downup_down(@builtin(position) pos: vec4<f32>) -> Blurred {
    var o: Blurred;
    o.colour = vec4<f32>(0.0);
    o.cover = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    gather(&o, pos.xy * 2.0 / vec2<f32>(textureDimensions(src)), 1.0);
    return o;
}

@fragment
fn fs_downup_up(@builtin(position) pos: vec4<f32>) -> Blurred {
    var o: Blurred;
    o.colour = vec4<f32>(0.0);
    o.cover = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    gather(&o, pos.xy * 0.5 / vec2<f32>(textureDimensions(src)), 1.0);
    return o;
}
"#;

/// The strength pictures' format: one number a pixel.
const COVER_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// The small pictures, as big as the band's window needs ([`allocation`]), and the blurring
/// passes' bind groups for them.
struct Targets {
    size: [u32; 2],
    /// The blurred model (the shrunk one, then blurred down into it again)...
    blurred: wgpu::TextureView,
    /// ...and its strength.
    cover: wgpu::TextureView,
    /// The shrunk model blurred across, and its strength.
    across: wgpu::TextureView,
    across_cover: wgpu::TextureView,
    /// What the pass across reads (the shrunk model) and what the pass down reads (the one across).
    read_shrunk: wgpu::BindGroup,
    read_across: wgpu::BindGroup,
    /// The dual filter's smaller pictures, each half the one before each way (the first half of
    /// `size`), with what reads them. Going down, the shrunk model is in `across`; coming up, each
    /// level's picture takes the one below it again, and the last comes into `blurred`.
    levels: Vec<Level>,
}

/// One of the dual filter's pictures and its strength.
struct Level {
    size: [u32; 2],
    colour: wgpu::TextureView,
    cover: wgpu::TextureView,
    read: wgpu::BindGroup,
}

/// The blur's pipelines and pictures, on the window's device.
pub struct Blur {
    /// The shrinking pass for a depth picture of one sample and of several: its layout and
    /// pipeline.
    shrink_single: (wgpu::BindGroupLayout, wgpu::RenderPipeline),
    shrink_multi: (wgpu::BindGroupLayout, wgpu::RenderPipeline),
    blur_layout: wgpu::BindGroupLayout,
    across: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    /// The dual filter's ways down and up, and the down-and-up blur's ([`Method`]).
    kawase_down: wgpu::RenderPipeline,
    kawase_up: wgpu::RenderPipeline,
    downup_down: wgpu::RenderPipeline,
    downup_up: wgpu::RenderPipeline,
    /// This frame's blur ([`Method`]), how many levels it goes down (for the dual filter or the
    /// down-and-up blur), and the dual filter's reach and reads on the way up.
    method: Method,
    levels: usize,
    offset: f32,
    up_taps: u32,
    uniform: wgpu::Buffer,
    /// The uniform's bytes, kept so a frame makes none.
    bytes: Vec<u8>,
    /// The blurring passes' uniform ([`TAPS`]), and this frame's reads of the model's depth
    /// ([`DEPTH_READS`]) and pairs each way ([`BLUR_PAIRS`]), read once a frame ([`Blur::forget`]).
    taps: wgpu::Buffer,
    reads: f32,
    pairs: u32,
    /// This frame's soft silhouette ([`soft_floor`]: 0 off).
    soft: f32,
    sampler: wgpu::Sampler,
    /// The model's picture's format, which the blurred pictures share.
    format: wgpu::TextureFormat,
    targets: Option<Targets>,
    /// Each eye's band as last drawn (its box, 0 to 1 across and down the picture), left first,
    /// for `vr.state`.
    seen: [Option<[f32; 4]>; 2],
}

/// A bind group layout entry for a filtered picture at `binding`.
fn picture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// A bind group layout entry for a filtering sampler at `binding`.
fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

impl Blur {
    /// The pipelines, for a model's picture in `format` (the window's).
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Blur {
        let targets = [format, COVER_FORMAT].map(|format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL }));
        let pipeline = |module: &wgpu::ShaderModule, layout: &wgpu::BindGroupLayout, entry: &str| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sc_vr_arc_blur"),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sc_vr_arc_blur"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState { module, entry_point: Some(entry), targets: &targets, compilation_options: Default::default() }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let shrink = |multisampled: bool| {
            let kind = if multisampled { "texture_depth_multisampled_2d" } else { "texture_depth_2d" };
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("sc_vr_arc_shrink"),
                source: wgpu::ShaderSource::Wgsl(shrink_shader(kind).into()),
            });
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("sc_vr_arc_shrink"),
                entries: &[
                    picture_entry(0),
                    sampler_entry(1),
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(UNIFORM),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled,
                        },
                        count: None,
                    },
                ],
            });
            let pipeline = pipeline(&module, &layout, "fs_shrink");
            (layout, pipeline)
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sc_vr_arc_blur"),
            source: wgpu::ShaderSource::Wgsl(BLUR_SHADER.into()),
        });
        let blur_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sc_vr_arc_blur"),
            entries: &[
                picture_entry(0),
                sampler_entry(1),
                picture_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(TAPS),
                    },
                    count: None,
                },
            ],
        });
        let buffer = |size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sc_vr_arc_blur"),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let (uniform, taps) = (buffer(UNIFORM), buffer(TAPS));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sc_vr_arc_blur"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Blur {
            shrink_single: shrink(false),
            shrink_multi: shrink(true),
            across: pipeline(&module, &blur_layout, "fs_across"),
            down: pipeline(&module, &blur_layout, "fs_down"),
            kawase_down: pipeline(&module, &blur_layout, "fs_kawase_down"),
            kawase_up: pipeline(&module, &blur_layout, "fs_kawase_up"),
            downup_down: pipeline(&module, &blur_layout, "fs_downup_down"),
            downup_up: pipeline(&module, &blur_layout, "fs_downup_up"),
            method: Method::Smooth,
            levels: 2,
            offset: 1.0,
            up_taps: 8,
            blur_layout,
            uniform,
            bytes: Vec::with_capacity(UNIFORM as usize),
            taps,
            reads: 1.0,
            pairs: FULL_PAIRS,
            soft: SOFT_FLOOR as f32,
            sampler,
            format,
            targets: None,
            seen: [None; 2],
        }
    }

    /// A new frame, blurred by `method` (the VR settings' choice, [`Method::of`]), the model's
    /// outline soft or not (`soft`, the `SOFT_SILHOUETTE` switch): the bands of the last one
    /// forgotten (each eye's is noted as it is drawn), and the blur's live tuning ([`DEPTH_READS`],
    /// [`BLUR_PAIRS`], [`BLUR_MODE`], [`KAWASE_LEVELS`], [`KAWASE_OFFSET`], [`KAWASE_UP_TAPS`],
    /// [`DOWNUP_LEVELS`], [`SOFT_FLOOR`]) read for this one.
    pub fn forget(&mut self, method: Method, soft: bool) {
        self.seen = [None; 2];
        self.soft = soft_floor(soft, solidcraft_vr::tune!(SOFT_FLOOR));
        self.reads = solidcraft_vr::tune!(DEPTH_READS) as f32;
        self.pairs = pairs(solidcraft_vr::tune!(BLUR_PAIRS));
        self.method = Method::tuned(solidcraft_vr::tune!(BLUR_MODE), method);
        self.levels = match self.method {
            Method::DownUp => levels(solidcraft_vr::tune!(DOWNUP_LEVELS), MAX_LEVELS),
            Method::Smooth | Method::Kawase => levels(solidcraft_vr::tune!(KAWASE_LEVELS), KAWASE_MAX_LEVELS),
        };
        self.offset = offset(solidcraft_vr::tune!(KAWASE_OFFSET));
        self.up_taps = if solidcraft_vr::tune!(KAWASE_UP_TAPS) > 6.0 { 8 } else { 4 };
    }

    /// The method this frame blurs by, for `vr.state`.
    pub fn method(&self) -> &'static str {
        self.method.name()
    }

    /// This frame's soft silhouette for `fs_eye` (`U.top.w`): the floor the blurred coverage is
    /// taken at least as ([`SOFT_FLOOR`]), 0 where it is off.
    pub fn soft(&self) -> f32 {
        self.soft
    }

    /// The small pictures for a window of `needed` small pixels in a grid of `grid`, made again
    /// only where [`allocation`] says, with the dual filter's levels below them ([`level_sizes`]).
    fn make_targets(&mut self, device: &wgpu::Device, needed: [u32; 2], grid: [u32; 2]) {
        let size = allocation(needed, self.targets.as_ref().map(|t| t.size), grid);
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            let texture_of = |label: &str, format: wgpu::TextureFormat, size: [u32; 2]| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    })
                    .create_view(&wgpu::TextureViewDescriptor::default())
            };
            let texture = |label: &str, format: wgpu::TextureFormat| texture_of(label, format, size);
            let (blurred, cover) = (texture("sc_vr_arc_blurred", self.format), texture("sc_vr_arc_cover", COVER_FORMAT));
            let (across, across_cover) = (texture("sc_vr_arc_across", self.format), texture("sc_vr_arc_across_cover", COVER_FORMAT));
            let read = |colour: &wgpu::TextureView, cover: &wgpu::TextureView| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("sc_vr_arc_blur"),
                    layout: &self.blur_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(colour) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(cover) },
                        wgpu::BindGroupEntry { binding: 3, resource: self.taps.as_entire_binding() },
                    ],
                })
            };
            let (read_shrunk, read_across) = (read(&blurred, &cover), read(&across, &across_cover));
            let levels = level_sizes(size)
                .into_iter()
                .map(|size| {
                    let (colour, cover) = (texture_of("sc_vr_arc_level", self.format, size), texture_of("sc_vr_arc_level_cover", COVER_FORMAT, size));
                    let read = read(&colour, &cover);
                    Level { size, colour, cover, read }
                })
                .collect();
            self.targets = Some(Targets { size, blurred, cover, across, across_cover, read_shrunk, read_across, levels });
        }
    }

    /// Record into `encoder` the blur of `band` for eye `eye` (0 left) at strength `fade`: the
    /// model's `picture` (its size the band's) shrunk with the band's strength from the model's
    /// `depth` (samples a pixel, reversed or not, the picture), then both blurred across and down,
    /// over the band's window only. The map `fs_eye` and `model_depth` read the pictures with
    /// ([`map`]); `None` where nothing was drawn (a window of no size). The uniform is written now,
    /// so the encoder must be submitted before the next eye's blur is recorded.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        picture: &wgpu::TextureView,
        depth: (u32, bool, &wgpu::TextureView),
        band: &Band,
        fade: f32,
        eye: usize,
    ) -> Option<[f32; 4]> {
        let grid = small_size(band.size);
        let (origin, needed) = window(band.rect, band.size)?;
        let (samples, reversed, depth) = depth;
        uniform(&mut self.bytes, band, origin, reversed, fade, self.reads, self.soft);
        queue.write_buffer(&self.uniform, 0, &self.bytes);
        queue.write_buffer(&self.taps, 0, &taps(self.pairs, self.offset, self.up_taps));
        self.make_targets(device, needed, grid);
        let t = self.targets.as_ref()?;
        let (layout, shrink) = if samples > 1 { &self.shrink_multi } else { &self.shrink_single };
        let read_model = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sc_vr_arc_shrink"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(picture) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(depth) },
            ],
        });
        let scissor = [0, 0, needed[0], needed[1]];
        let levels = &t.levels[..self.levels.min(t.levels.len())];
        let chain = match self.method {
            Method::Smooth => None,
            Method::Kawase => Some((&self.kawase_down, &self.kawase_up, "sc_vr_arc_kawase_down", "sc_vr_arc_kawase_up")),
            Method::DownUp => Some((&self.downup_down, &self.downup_up, "sc_vr_arc_downup_down", "sc_vr_arc_downup_up")),
        };
        match (levels.split_last(), chain) {
            // A chain (the dual filter, or down and up): the shrunk model into `across`, down level
            // by level, then back up, each level's picture taking the one below it again, the last
            // into `blurred`.
            (Some((deepest, above)), Some((down, up, down_label, up_label))) => {
                pass(encoder, "sc_vr_arc_shrink", [&t.across, &t.across_cover], shrink, &read_model, scissor);
                let mut from = &t.read_across;
                for (k, level) in levels.iter().enumerate() {
                    let window = level_window(needed, k + 1, level.size);
                    pass(encoder, down_label, [&level.colour, &level.cover], down, from, window);
                    from = &level.read;
                }
                let mut from = &deepest.read;
                for (k, level) in above.iter().enumerate().rev() {
                    let window = level_window(needed, k + 1, level.size);
                    pass(encoder, up_label, [&level.colour, &level.cover], up, from, window);
                    from = &level.read;
                }
                pass(encoder, up_label, [&t.blurred, &t.cover], up, from, scissor);
            }
            // Across, then down.
            _ => {
                pass(encoder, "sc_vr_arc_shrink", [&t.blurred, &t.cover], shrink, &read_model, scissor);
                pass(encoder, "sc_vr_arc_across", [&t.across, &t.across_cover], &self.across, &t.read_shrunk, scissor);
                pass(encoder, "sc_vr_arc_down", [&t.blurred, &t.cover], &self.down, &t.read_across, scissor);
            }
        }
        let drawn = map(grid, origin, t.size);
        if let Some(seen) = self.seen.get_mut(eye) {
            *seen = Some(band.uv());
        }
        Some(drawn)
    }

    /// The blurred model and its strength as last drawn ([`Blur::draw`]).
    pub fn pictures(&self) -> Option<(&wgpu::TextureView, &wgpu::TextureView)> {
        self.targets.as_ref().map(|t| (&t.blurred, &t.cover))
    }
}

/// One pass of the blur: `pipeline` with `bind` over `scissor` (x, y, width, height) of the
/// colour and strength `targets`, cleared first (nothing outside the window).
fn pass(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    targets: [&wgpu::TextureView; 2],
    pipeline: &wgpu::RenderPipeline,
    bind: &wgpu::BindGroup,
    scissor: [u32; 4],
) {
    let attachments = targets.map(|view| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
        })
    });
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &attachments,
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_scissor_rect(scissor[0], scissor[1], scissor[2], scissor[3]);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind, &[]);
    pass.draw(0..3, 0..1);
}

/// The blur for `vr.state`: whether it is on (the setting, `on`), how strongly it shows now
/// (`strength`, 0 while the model is clear of the arc), whether the model's box was near enough
/// last frame for it to show (`near`, [`reaches`]) and how many cards (of the tool arc and the
/// Browser menu) it went by (`cards`), how it is made this frame (`method`: `smooth`,
/// `dual_kawase` or `down_up`; null before the headset draws), and each eye's band last frame
/// (`bands`, left first: its box, left, top, right and bottom, 0 to 1 across and down the
/// picture; null where none was drawn).
pub fn json(on: bool, strength: f32, near: bool, cards: usize, blur: Option<&Blur>) -> serde_json::Value {
    serde_json::json!({
        "on": on,
        "strength": strength,
        "near": near,
        "cards": cards,
        "method": blur.map(Blur::method),
        "bands": blur.map_or([None; 2], |b| b.seen),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_vr::tool_arc::Marks;
    use solidcraft_xr::view::{Eye, Fov, Pose};

    /// A picture of a thousand pixels each way.
    const SIZE: [u32; 2] = [1000, 1000];

    /// Far behind everything: as good as nothing drawn there.
    const FAR: f32 = 100.0;

    /// Right on the cards: fully blurred wherever the band covers.
    const ON: f32 = 0.5;

    /// An eye at `x` (metres, the room's right) and 1.6 m up, looking down −Z, 45° to each side.
    fn eye(x: f64) -> ([f64; 3], Mat4) {
        let a = std::f64::consts::FRAC_PI_4;
        let position = [x, 1.6, 0.0];
        let e = Eye { pose: Pose { position, ..Pose::IDENTITY }, fov: Fov { left: -a, right: a, up: a, down: -a } };
        (position, view::room_view_proj(&e).expect("a view"))
    }

    /// A card at `at` standing in `place`, facing +Z, at `scale`.
    fn card(entry: Entry, place: Place, at: [f64; 3], scale: f64) -> Card {
        Card { entry, place, at, axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], scale, hover: 0.0, spin: 0.0, marks: Marks::default() }
    }

    /// A straight row of five cards 7 cm apart, half a metre in front of the eyes at their height.
    fn row() -> Vec<Card> {
        (0..5).map(|i| card(Entry::Item(i), Place::Row(i), [-0.14 + 0.07 * i as f64, 1.6, -0.5], 1.0)).collect()
    }

    /// Where the eye at `x` sees room point `p` (pixels).
    fn seen(x: f64, p: [f64; 3]) -> [f32; 2] {
        let (_, vp) = eye(x);
        let (at, _, _) = project(&vp, p, [1000.0, 1000.0]).expect("in front of the eye");
        [at[0] as f32, at[1] as f32]
    }

    /// The band follows the row: fully blurred on each card and between neighbours, fading above
    /// and below them, sharp beyond; its box holds every card.
    #[test]
    fn the_band_follows_the_row_of_cards() {
        let (at, vp) = eye(0.0);
        let band = Band::of(&row(), &vp, at, SIZE).expect("a band");
        assert_eq!(band.segments.len(), 4, "four joins, no lone cards");
        // A card at scale 1 half a metre away: 2.25 cm is 22.5 pixels; fully blurred to 45,
        // sharp from 112.5.
        for c in row() {
            let p = seen(0.0, c.at);
            assert_eq!(band.at(p, ON), 1.0, "on the card");
            assert_eq!(band.at([p[0], p[1] - 30.0], ON), 1.0, "over its icon");
            let fading = band.at([p[0], p[1] - 80.0], ON);
            assert!(fading > 0.0 && fading < 1.0, "in the fade: {fading}");
            assert_eq!(band.at([p[0], p[1] + 120.0], ON), 0.0, "past the fade");
            assert!(band.rect[0] <= p[0] && p[0] <= band.rect[2] && band.rect[1] <= p[1] && p[1] <= band.rect[3]);
        }
        let between = seen(0.0, [-0.105, 1.6, -0.5]);
        assert_eq!(band.at(between, ON), 1.0, "between two neighbours");
        let left = seen(0.0, [-0.14, 1.6, -0.5]);
        assert_eq!(band.at([left[0] - 120.0, left[1]], ON), 0.0, "past the row's end");
        // Fading the farther out, all the way.
        let mut last = 1.0;
        for d in 0..130 {
            let v = band.at([500.0, 500.0 - d as f32], ON);
            assert!(v <= last && (0.0..=1.0).contains(&v), "{d}: {v}");
            last = v;
        }
        // Behind the cards, in front of the far plane.
        let (_, card_depth, _) = project(&vp, [0.0, 1.6, -0.5], [1000.0, 1000.0]).expect("seen");
        assert!(f64::from(band.behind) > card_depth && band.behind < 1.0, "{} {card_depth}", band.behind);
    }

    /// The model is blurred only where it comes near the cards: fully where it is in front of
    /// them or touches an icon's back, not at all a card size behind that, and between more the
    /// nearer it is; each piece by its own cards' distance.
    #[test]
    fn the_blur_comes_in_as_the_model_comes_near_the_cards() {
        let (at, vp) = eye(0.0);
        let band = Band::of(&row(), &vp, at, SIZE).expect("a band");
        let p = seen(0.0, [0.0, 1.6, -0.5]);
        // Half a metre away, a half-size of 2.25 cm: full to 52.25 cm, none from 56.75 cm.
        assert!(band.segments.iter().all(|s| (s.touch[0] - 0.5225).abs() < 1e-4 && (s.clear[0] - 0.5675).abs() < 1e-4));
        for d in [0.1, 0.4, 0.5, 0.52] {
            assert_eq!(band.at(p, d), 1.0, "in front or touching: {d}");
        }
        for d in [0.568, 0.6, 1.0, FAR] {
            assert_eq!(band.at(p, d), 0.0, "well behind: {d}");
        }
        let mut last = 1.0;
        for k in 0..=50 {
            let d = 0.52 + 0.05 * k as f32 / 50.0;
            let v = band.at(p, d);
            assert!(v <= last && (0.0..=1.0).contains(&v), "{d}: {v}");
            last = v;
        }
        let partial = band.at(p, 0.545);
        assert!(partial > 0.1 && partial < 0.9, "half-way: {partial}");
        // A card twice as far keeps its own: the model 60 cm away is near it, not the others.
        let mut cards = row();
        cards[4].at = [0.28, 1.6, -1.0];
        let band = Band::of(&cards, &vp, at, SIZE).expect("a band");
        assert_eq!(band.at(seen(0.0, [0.28, 1.6, -1.0]), 0.6), 1.0);
        assert_eq!(band.at(seen(0.0, [-0.14, 1.6, -0.5]), 0.6), 0.0);
    }

    /// The model's depth read either way round (1 near and 0 far, or 0 near and 1 far) is the
    /// same distance, the room's own: near the near plane, far at the far plane, and between in
    /// order.
    #[test]
    fn both_depth_conventions_give_the_same_distance() {
        let (_, vp) = eye(0.0);
        let mut last = 0.0;
        for metres in [0.05, 0.3, 0.5, 0.52, 1.0, 3.0, 20.0] {
            let (_, z, w) = project(&vp, [0.0, 1.6, -metres], [1000.0, 1000.0]).expect("seen");
            let z = z as f32;
            let (plain, turned) = (distance(z, false), distance(1.0 - z, true));
            assert!((plain - w as f32).abs() < 1e-3 * w as f32, "{metres}: {plain} {w}");
            assert!((plain - turned).abs() < 1e-3 * w as f32, "{metres}: {plain} {turned}");
            assert!(plain > last);
            last = plain;
        }
        assert!((distance(1.0, false) - view::FAR as f32).abs() < 1.0, "nothing drawn is far away");
        assert!((distance(0.0, true) - view::FAR as f32).abs() < 1.0);
        assert!((distance(0.0, false) - view::NEAR as f32).abs() < 1e-4);
        // A card's strength from either reads the same.
        let (_, z, _) = project(&vp, [0.0, 1.6, -0.54], [1000.0, 1000.0]).expect("seen");
        let z = z as f32;
        assert!((strength(distance(z, false), 0.5225, 0.5675) - strength(distance(1.0 - z, true), 0.5225, 0.5675)).abs() < 1e-3);
    }

    /// Each eye has its own band, where it sees the cards: the left eye sees a card in front of
    /// the head right of where the right eye sees it.
    #[test]
    fn each_eye_sees_the_band_where_it_sees_the_cards() {
        let one = vec![card(Entry::Item(0), Place::Row(0), [0.0, 1.6, -0.5], 1.0)];
        let bands = [-0.032, 0.032].map(|x| {
            let (at, vp) = eye(x);
            Band::of(&one, &vp, at, SIZE).expect("a band")
        });
        let middles = bands.each_ref().map(|b| (b.rect[0] + b.rect[2]) * 0.5);
        assert!(middles[0] > 500.0 && middles[1] < 500.0, "{middles:?}");
        for (band, x) in bands.iter().zip([-0.032, 0.032]) {
            let p = seen(x, [0.0, 1.6, -0.5]);
            assert_eq!(band.at(p, ON), 1.0);
            assert_eq!(band.segments.len(), 1, "a lone card is a piece of its own");
        }
        // 64 pixels apart, more than the band's fade reaches across a lone card's middle: the
        // left eye's middle is only partly blurred in the right eye's band.
        let p = seen(-0.032, [0.0, 1.6, -0.5]);
        assert!(bands[1].at(p, ON) < 1.0);
    }

    /// A column stands joined to its row card, its cards to each other; a card flying away as
    /// the arc closes stands alone, and so does a column of another item far along the row.
    #[test]
    fn columns_join_their_row_card_and_a_flying_card_stands_alone() {
        let mut cards = row();
        for index in 0..3 {
            cards.push(card(
                Entry::Column { item: 2, up: true, index },
                Place::Column { up: true, index },
                [0.0, 1.66 + 0.06 * index as f64, -0.5],
                0.7,
            ));
        }
        let (at, vp) = eye(0.0);
        let band = Band::of(&cards, &vp, at, SIZE).expect("a band");
        assert_eq!(band.segments.len(), 4 + 3, "the row's four, the column's foot and its two");
        assert_eq!(band.at(seen(0.0, [0.0, 1.63, -0.5]), ON), 1.0, "between the row and the column");
        assert_eq!(band.at(seen(0.0, [0.0, 1.69, -0.5]), ON), 1.0, "up the column");
        // The middle card flown 40 cm away: no piece reaches it from its neighbours.
        let mut flown = row();
        flown[2].at = [0.3, 1.2, -0.5];
        flown[2].scale = 0.3;
        let band = Band::of(&flown, &vp, at, SIZE).expect("a band");
        let middle = seen(0.0, [0.0, 1.6, -0.5]);
        assert!(band.at(middle, ON) < 1.0, "the gap it left is only in its neighbours' fade");
        assert_eq!(band.at(seen(0.0, [0.3, 1.2, -0.5]), ON), 1.0, "it is, where it flies");
    }

    /// No cards, cards behind the eye or off the picture, and a picture of no size have no band.
    #[test]
    fn an_empty_or_unseen_arc_has_no_band() {
        let (at, vp) = eye(0.0);
        assert_eq!(Band::of(&[], &vp, at, SIZE), None);
        let behind: Vec<Card> = row()
            .into_iter()
            .map(|mut c| {
                c.at[2] = 0.5;
                c
            })
            .collect();
        assert_eq!(Band::of(&behind, &vp, at, SIZE), None, "behind the eye");
        let aside: Vec<Card> = row()
            .into_iter()
            .map(|mut c| {
                c.at[0] += 3.0;
                c
            })
            .collect();
        assert_eq!(Band::of(&aside, &vp, at, SIZE), None, "far to the right of the picture");
        assert_eq!(Band::of(&row(), &vp, at, [0, 1000]), None);
        let shrunk: Vec<Card> = row()
            .into_iter()
            .map(|mut c| {
                c.scale = 0.0;
                c
            })
            .collect();
        assert_eq!(Band::of(&shrunk, &vp, at, SIZE), None, "shrunk to nothing");
    }

    /// What is not a number is passed over: a card is left out, a view or an eye gives no band,
    /// and nothing in a band is not a number.
    #[test]
    fn what_is_not_a_number_is_passed_over() {
        let (at, vp) = eye(0.0);
        let mut cards = row();
        cards[1].at = [f64::NAN, 1.6, -0.5];
        cards[3].scale = f64::INFINITY;
        cards.push(card(Entry::Item(9), Place::Row(9), [0.0, 1.6, -0.5], f64::NAN));
        let band = Band::of(&cards, &vp, at, SIZE).expect("the good cards");
        assert!(band.segments.iter().all(|s| [s.a, s.b, s.inner, s.outer, s.touch, s.clear].iter().flatten().all(|v| v.is_finite())));
        assert!(band.rect.iter().all(|v| v.is_finite()) && band.behind.is_finite());
        assert_eq!(band.at(seen(0.0, [-0.14, 1.6, -0.5]), ON), 1.0, "the cards that are numbers still count");
        let mut bad = vp;
        bad[1][1] = f64::NAN;
        assert_eq!(Band::of(&row(), &bad, at, SIZE), None);
        assert_eq!(Band::of(&row(), &vp, [f64::NAN, 1.6, 0.0], SIZE), None);
        assert_eq!(band.at([f32::NAN, 0.0], ON), 0.0, "a point that is not one is not blurred");
        assert_eq!(band.at(seen(0.0, [-0.14, 1.6, -0.5]), f32::NAN), 0.0, "nor a depth that is not one");
    }

    /// The model's box decides whether the passes run: behind the arc but within its fade, round
    /// it or round the eye, yes; well behind it, off to the side, or behind the eye, no.
    #[test]
    fn the_models_box_says_when_the_blur_may_show() {
        let (_, vp) = eye(0.0);
        let cards = row();
        let plate = |near: f64, far: f64| corners([-0.2, 1.5, -far], [0.2, 1.7, -near]);
        assert!(reaches(&cards, &vp, &plate(0.45, 0.6)), "through the cards");
        assert!(reaches(&cards, &vp, &plate(0.55, 0.7)), "just behind them, within the fade");
        assert!(reaches(&cards, &vp, &plate(0.2, 0.3)), "in front of them");
        assert!(!reaches(&cards, &vp, &plate(0.7, 1.0)), "well behind them");
        assert!(!reaches(&cards, &vp, &corners([1.5, 1.5, -0.6], [1.9, 1.7, -0.45])), "off to the side");
        assert!(reaches(&cards, &vp, &corners([-1.0, 0.0, -1.0], [1.0, 3.0, 1.0])), "round the eye");
        assert!(!reaches(&cards, &vp, &corners([-0.2, 1.5, 0.5], [0.2, 1.7, 0.8])), "behind the eye");
        assert!(!reaches(&[], &vp, &plate(0.45, 0.6)), "no cards");
        assert!(!reaches(&cards, &vp, &plate(f64::NAN, 0.6)), "a box that is not one");
        assert_eq!(corners([0.0; 3], [1.0, 2.0, 3.0]).iter().filter(|c| **c == [1.0, 2.0, 3.0] || **c == [0.0; 3]).count(), 2);
    }

    /// The strength eases in and out over a short time, never past its ends: most of the way in
    /// three time constants, all the way once nearly there, and nothing for a frame of no time
    /// or numbers that are not ones.
    #[test]
    fn the_strength_eases_in_and_out() {
        let frame = 1.0 / 72.0;
        let mut fade = 0.0;
        let mut steps = 0;
        while fade < 1.0 && steps < 1000 {
            let next = ease(fade, true, frame);
            assert!(next > fade && next <= 1.0, "{fade} {next}");
            fade = next;
            steps += 1;
        }
        let time = steps as f64 * frame;
        assert!(time > FADE_TIME && time < 8.0 * FADE_TIME, "in over {time} s");
        assert!(ease(0.0, true, frame) < 0.3, "no pop");
        while fade > 0.0 && steps < 2000 {
            let next = ease(fade, false, frame);
            assert!(next < fade && next >= 0.0);
            fade = next;
            steps += 1;
        }
        assert_eq!(fade, 0.0, "gone, so the passes stop");
        assert_eq!(ease(0.5, true, 0.0), 0.5);
        assert_eq!(ease(0.5, true, f64::NAN), 0.5);
        assert_eq!(ease(f32::NAN, false, frame), 0.0);
        assert_eq!(ease(7.0, true, frame), 1.0);
    }

    /// The window the passes draw in: the band's box in the small grid grown by the blur's reach
    /// and held to the grid; the pictures as big as it in steps, kept while it fits and is not
    /// much smaller; the map from the eye's picture into them puts the window where it was drawn.
    #[test]
    fn the_passes_draw_within_the_bands_window() {
        let (at, vp) = eye(0.0);
        let band = Band::of(&row(), &vp, at, SIZE).expect("a band");
        let grid = small_size(SIZE);
        assert_eq!(grid, [250, 250]);
        assert_eq!(small_size([1001, 3]), [251, 1]);
        let ([x, y], [w, h]) = window(band.rect, SIZE).expect("a window");
        assert!(x as f32 <= band.rect[0] / 4.0 - REACH as f32 + 1.0 && (x + w) as f32 >= band.rect[2] / 4.0 + REACH as f32 - 1.0);
        assert!(y + h <= 250 && x + w <= 250);
        assert_eq!(window([0.0, 0.0, 1e9, 1e9], SIZE), Some(([0, 0], [250, 250])), "held to the grid");
        assert_eq!(window([402.0, 402.0, 402.0, 402.0], SIZE).map(|(_, s)| s[0]), Some(2 * REACH + 1));
        assert_eq!(window([f32::NAN; 4], SIZE), None);
        // In steps, held to the grid; kept while the window fits; made again when it outgrows
        // them or is less than a quarter of them.
        assert_eq!(allocation([70, 20], None, grid), [128, 64]);
        assert_eq!(allocation([240, 249], None, grid), [250, 250]);
        assert_eq!(allocation([100, 60], Some([128, 64]), grid), [128, 64]);
        assert_eq!(allocation([130, 60], Some([128, 64]), grid), [192, 64]);
        assert_eq!(allocation([20, 20], Some([250, 250]), grid), [64, 64]);
        assert_eq!(allocation([60, 60], Some([128, 128]), grid), [128, 128], "a quarter is kept");
        assert_eq!(allocation([0, 0], None, grid), [64, 64]);
        // The map takes the window's corner in the eye's picture to the pictures' corner.
        let made = allocation([w, h], None, grid);
        let m = map(grid, [x, y], made);
        let corner = [x as f32 / grid[0] as f32, y as f32 / grid[1] as f32];
        assert!((corner[0] * m[0] + m[2]).abs() < 1e-6 && (corner[1] * m[1] + m[3]).abs() < 1e-6);
        let end = [(x + w) as f32 / grid[0] as f32, (y + h) as f32 / grid[1] as f32];
        assert!(((end[0] * m[0] + m[2]) - w as f32 / made[0] as f32).abs() < 1e-5);
        assert!(((end[1] * m[1] + m[3]) - h as f32 / made[1] as f32).abs() < 1e-5);
        // The eye's picture may be drawn at another size than the model's: the box scales.
        let [x, y, w, h] = band.scissor([2000, 2000]).expect("a box");
        assert!((x as f32 - band.rect[0] * 2.0).abs() <= 1.0 && ((x + w) as f32 - band.rect[2] * 2.0).abs() <= 1.0);
        assert!(y + h <= 2000);
        assert_eq!(band.scissor([0, 0]), None);
        let uv = band.uv();
        assert!(uv.iter().all(|v| (0.0..=1.0).contains(v)) && uv[2] > uv[0] && uv[3] > uv[1]);
    }

    /// The shaders parse and validate with the entry points the pipelines name (the shrinking
    /// one for both kinds of depth picture), and the uniform written is no bigger than its `Band`,
    /// holding the pieces' count, the scale, the window, the depth's ends and each piece.
    #[test]
    fn the_shaders_and_the_uniform_agree() {
        let validate = |source: &str, names: &[&str]| {
            let module = wgpu::naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{e}"));
            let found: Vec<&str> = module.entry_points.iter().map(|e| e.name.as_str()).collect();
            assert_eq!(found, names);
            wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{e:?}"));
        };
        for kind in ["texture_depth_2d", "texture_depth_multisampled_2d"] {
            validate(&shrink_shader(kind), &["vs", "fs_shrink"]);
            assert_eq!(super::super::tests::wgsl_struct_size(&shrink_shader(kind), "Band"), UNIFORM, "{kind}");
        }
        validate(BLUR_SHADER, &["vs", "fs_across", "fs_down", "fs_kawase_down", "fs_kawase_up", "fs_downup_down", "fs_downup_up"]);
        assert!(wgpu::naga::front::wgsl::parse_str(&shrink_shader("texture_2d_of_nothing")).is_err());
        let (at, vp) = eye(0.0);
        let band = Band::of(&row(), &vp, at, SIZE).expect("a band");
        let mut bytes = Vec::new();
        uniform(&mut bytes, &band, [7, 9], true, 0.25, 9.0, 0.0);
        assert_eq!(bytes.len(), 16 * (HEAD_ROWS + PIECE_ROWS * 4), "only the rows used");
        let float = |bytes: &[u8], at: usize| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let row = |bytes: &[u8], at: usize| [0, 4, 8, 12].map(|k| float(bytes, at + k));
        assert_eq!(row(&bytes, 0), [4.0, 4.0, 4.0, 1.0]);
        assert_eq!(row(&bytes, 16), [7.0, 9.0, view::NEAR as f32, view::FAR as f32]);
        assert_eq!([float(&bytes, 32), float(&bytes, 36), float(&bytes, 40)], [0.25, SPREAD, 9.0], "nine reads asked for");
        uniform(&mut bytes, &band, [7, 9], true, 0.25, 1.0, 0.0);
        assert_eq!(float(&bytes, 40), 1.0, "one read");
        uniform(&mut bytes, &band, [7, 9], true, 0.25, f32::NAN, 0.0);
        assert_eq!(float(&bytes, 40), 1.0, "what is not a number is one read");
        // The blurring passes' taps: five neighbouring pairs as before, fewer farther apart to the
        // same reach; a tuning that is not one of them is held to them.
        let taps_of = |p: u32, up: u32| {
            let t = taps(p, 1.5, up);
            [float(&t, 0), float(&t, 4), float(&t, 8), float(&t, 12)]
        };
        assert_eq!(taps_of(5, 8), [5.0, 1.0, 1.5, 8.0]);
        assert_eq!(taps_of(2, 4), [2.0, 2.5, 1.5, 4.0]);
        assert_eq!(taps_of(0, 0), [1.0, 5.0, 1.5, 4.0]);
        assert_eq!([pairs(2.0), pairs(2.4), pairs(9.0), pairs(-3.0), pairs(f64::NAN)], [2, 2, FULL_PAIRS, 1, FULL_PAIRS]);
        assert_eq!(pairs(BLUR_PAIRS), 2, "the default is the cheaper blur");
        // The chains' tuning, held to what each takes.
        assert_eq!([levels(2.0, 3), levels(0.0, 3), levels(7.0, 3), levels(f64::NAN, 3)], [2, 1, 3, 2]);
        assert_eq!([levels(4.0, MAX_LEVELS), levels(9.0, MAX_LEVELS), levels(f64::NAN, 1)], [4, MAX_LEVELS, 1]);
        assert_eq!([offset(1.0), offset(-1.0), offset(9.0), offset(f64::NAN)], [1.0, 0.0, 4.0, 1.0]);
        assert_eq!([float(&bytes, 48), float(&bytes, 52)], band.segments[0].a);
        assert_eq!([float(&bytes, 64 + 8), float(&bytes, 64 + 12)], band.segments[0].outer);
        assert_eq!([float(&bytes, 80 + 8), float(&bytes, 80 + 12)], band.segments[0].clear);
        // Ever so many pieces: the most the shader reads, and never past its `Band`; written
        // again, the bytes are the new ones only.
        let many = Band { segments: vec![band.segments[0]; MAX_SEGMENTS * 2], ..band.clone() };
        uniform(&mut bytes, &many, [0, 0], false, f32::NAN, 1.0, 0.0);
        assert_eq!((bytes.len() as u64, float(&bytes, 0), float(&bytes, 32)), (UNIFORM, MAX_SEGMENTS as f32, 0.0));
        uniform(&mut bytes, &band, [0, 0], false, 1.0, 1.0, 0.0);
        assert_eq!(bytes.len(), 16 * (HEAD_ROWS + PIECE_ROWS * 4));
    }

    /// The dual filter's pictures halve each way, rounded up and never to nothing, and each pass
    /// draws only its share of the band's window there.
    #[test]
    fn the_chains_levels_halve_and_keep_to_the_window() {
        assert_eq!(level_sizes([256, 129]), [[128, 65], [64, 33], [32, 17], [16, 9]]);
        assert_eq!(level_sizes([1, 1]), [[1, 1]; MAX_LEVELS]);
        assert_eq!(level_window([100, 37], 1, [128, 65]), [0, 0, 50, 19]);
        assert_eq!(level_window([100, 37], 3, [32, 17]), [0, 0, 13, 5]);
        assert_eq!(level_window([300, 37], 1, [128, 65]), [0, 0, 128, 19], "never past the picture");
        assert_eq!(level_window([0, 0], 2, [64, 33]), [0, 0, 1, 1]);
    }

    /// The blur's method is the setting's, unless live tuning names one for measuring (its nearest
    /// of 0, 1 and 2; below 0, the default, or not a number: the setting's).
    #[test]
    fn the_method_is_the_settings_unless_tuning_names_one() {
        use solidcraft_ui_egui::vr_settings::BlurMethod;
        assert_eq!(Method::of(BlurMethod::Smooth), Method::Smooth);
        assert_eq!(Method::of(BlurMethod::DualKawase), Method::Kawase);
        assert_eq!(Method::of(BlurMethod::DownUp), Method::DownUp);
        assert_eq!(Method::tuned(BLUR_MODE, Method::Kawase), Method::Kawase, "by default the setting's");
        assert_eq!(Method::tuned(f64::NAN, Method::DownUp), Method::DownUp);
        assert_eq!(
            [0.0, 0.9, 1.2, 2.0, 7.0].map(|t| Method::tuned(t, Method::Smooth)),
            [Method::Smooth, Method::Kawase, Method::Kawase, Method::DownUp, Method::DownUp]
        );
        assert_eq!(Method::tuned(-0.2, Method::Kawase), Method::Smooth, "-0.2 rounds to 0");
        assert_eq!([Method::Smooth.name(), Method::Kawase.name(), Method::DownUp.name()], ["smooth", "dual_kawase", "down_up"]);
    }

    /// `vr.state` says whether the blur is on, how strongly it shows, whether the model was near
    /// enough and how many cards it went by, and where each eye's band was.
    #[test]
    fn the_state_says_whether_it_is_on() {
        assert_eq!(
            json(true, 0.5, true, 7, None),
            serde_json::json!({"on": true, "strength": 0.5, "near": true, "cards": 7, "method": null, "bands": [null, null]})
        );
        assert_eq!(json(false, 0.0, false, 0, None)["on"], serde_json::json!(false));
    }
}
