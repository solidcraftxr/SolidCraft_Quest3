//! The controls round a window standing in the room (docs/vr.md, "Moving and resizing a
//! window"), as a headset's own windows have them: under the window's bottom middle a long thin
//! white bar, a dot left of it (More) and a dot right of it (Close), and at each corner a resize
//! handle that shows while the ray is near it.
//!
//! - The bar moves the window: Select (or Grab) on it takes the window, which then follows the ray
//!   at the distance it was taken at, its face turned to the head about the vertical and its long
//!   side level; it tilts back and forward with the hand (the ray's pitch), so pointing higher
//!   or lower, or tipping the wrist as the hand moves, tilts it. The stick's up and down push it
//!   further or pull it nearer. Letting go leaves it there.
//! - Close closes the window. More opens a small menu under the bar: Move in front of me, Reset
//!   size. Either dot grows into its glyph as the ray comes onto it (quickly, eased), and names
//!   itself after the ray rests on it for a second.
//! - A window of a fixed size ([`Frame::fix`]: the tool picker) has the bar and the dots only:
//!   no corners, no Reset size.
//! - A corner dragged with Select held resizes the window about its middle, within its limits:
//!   the window's size in points changes, so its content reflows and its words keep their size.
//!   Its picture is drawn again at the new size a few times a second while dragging, and once
//!   more when let go.
//!
//! Everything is measured in the window's points, from its middle (up is up), and stands on the
//! window's surface: flat ([`Surface::Flat`]) or bent round the belt ([`Surface::Bent`]).

use solidcraft_xr::input::Button;

use super::belt;
use super::options::Place;
use super::panel;

/// A ray: where it starts and its direction (a unit vector), in the room.
pub type Ray = ([f64; 3], [f64; 3]);

/// The bar's board's height (points); its picture is [`super::sign::WINDOW_BAR_PX`] (8 to 1), so
/// it is 168 points wide and its pill about 158 long, 7.5 thick (10 lit).
const BAR_BOARD: f32 = 21.0;

/// How far below the window's bottom edge the middle of the bar and its dots stands (points).
const BAR_BELOW: f32 = 26.0;

/// How tall the band under the window the bar and its dots are found in is (points), from the
/// window's bottom edge down.
const BAND: f32 = 52.0;

/// How far either side of the window's middle the bar is found (points): past it, the dots.
const BAR_HALF: f32 = 74.0;

/// How far from the window's middle (across) each dot stands (points): about a dot's width from
/// the end of the bar.
const DOT_X: f32 = 98.0;

/// How far either side of a dot's middle it is found (points): 48 points across.
const DOT_HALF: f32 = 24.0;

/// A dot's board's side (points): the dot is 11 points across, a little thicker than the bar;
/// lit, it grows to 32 with its glyph.
const DOT_BOARD: f32 = 40.0;

/// How far inside and outside a corner its resize handle is found (points, each way): 56 points
/// square, most of it outside the window, so the window's own controls near the corner stay
/// reachable.
const CORNER_IN: f32 = 16.0;
const CORNER_OUT: f32 = 40.0;

/// The corner handle's board's side (points), centred on the corner (`sign::paint_window_corner`).
pub const CORNER_BOARD: f32 = 56.0;

/// The More menu's rows (points): 256 by 48, one under the other 52 apart, from just under the
/// bar, their left edges at the More dot's.
const ROW_W: f32 = 256.0;
const ROW_H: f32 = 48.0;
const ROW_PITCH: f32 = 52.0;

/// How tall a dot's name is (points), and how far under the dot's middle it stands.
const TIP_HEIGHT: f32 = 14.0;
const TIP_BELOW: f32 = 30.0;

/// How long (seconds) the ray rests on a dot before its name shows.
const TIP_AFTER: f64 = 1.0;

/// How long (seconds) a dot takes to grow into its glyph as the ray comes onto it, and to shrink
/// back: quick, so it reads as the dot answering the ray.
pub(crate) const DOT_GROW: f64 = 0.09;

/// The steepest a carried window is tilted from upright, each way (radians).
const MOST_TILT: f64 = 1.4;

/// How a carried window is turned: free (0), tilting with the hand that carries it, or as a
/// billboard (1), its face straight at the eyes wherever it is carried.
pub(crate) const BILLBOARD: f64 = 0.0;

/// How far a ray along unit `dir` points up from level (radians; down: less than nothing).
fn pitch(dir: [f64; 3]) -> f64 {
    let p = dir[1].clamp(-1.0, 1.0).asin();
    if p.is_finite() { p } else { 0.0 }
}

/// How often (seconds) the window's picture is drawn again at its new size while a corner is
/// dragged: a new picture is made each time, so not every frame.
const RESTEP: f64 = 0.2;

/// How near and how far (metres along the ray) a window carried by its bar can be pushed.
const NEAREST: f64 = 0.25;
const FURTHEST: f64 = 4.0;

/// How far in front of the window the corner handle stands (metres), so it is drawn over the
/// window's edge.
const LIFT: f64 = 0.003;

/// How many boards a window's controls take: the bar, More, Close, a corner, a dot's name and
/// the More menu's two rows.
pub const BOARDS: usize = 7;

/// The Options window's sizes (points): 720 × 540 as it opens (`options::POINTS`), from 480 ×
/// 360 to 1100 × 800. At 1100 points across it is drawn at 1.86 pixels a point (2048 pixels,
/// the most a side may have, [`panel::MAX_PIXELS`]), still about 2.2 pixels a millimetre at
/// 0.85 mm a point, as sharp as a headset shows it at 0.65 m.
pub const OPTIONS_MIN: egui::Vec2 = egui::vec2(480.0, 360.0);
pub const OPTIONS_MAX: egui::Vec2 = egui::vec2(1100.0, 800.0);

/// The Browser and tools window's sizes (points): as the settings make it (300 × 484 by
/// default), from 240 × 320 to 800 × 1100 (1100 tall: 1.86 pixels a point).
pub const BROWSER_MIN: egui::Vec2 = egui::vec2(240.0, 320.0);
pub const BROWSER_MAX: egui::Vec2 = egui::vec2(800.0, 1100.0);

/// A control of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// The bar under it: moves it.
    Bar,
    /// The dot left of the bar: opens the More menu.
    More,
    /// The dot right of the bar: closes it.
    Close,
    /// The resize handle at a corner: 0 to 3, top left, top right, bottom right, bottom left.
    Corner(u8),
    /// A row of the More menu.
    Menu(MenuRow),
}

/// The More menu's rows, top first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRow {
    InFront,
    ResetSize,
}

/// The More menu's rows and their words, top first.
const ROWS: [(MenuRow, &str); 2] = [(MenuRow::InFront, "vr.window_in_front"), (MenuRow::ResetSize, "vr.window_reset_size")];

impl Handle {
    /// Its name in `vr.state`.
    pub fn name(self) -> &'static str {
        match self {
            Handle::Bar => "bar",
            Handle::More => "more",
            Handle::Close => "close",
            Handle::Corner(0) => "corner_top_left",
            Handle::Corner(1) => "corner_top_right",
            Handle::Corner(3) => "corner_bottom_left",
            Handle::Corner(_) => "corner_bottom_right",
            Handle::Menu(MenuRow::InFront) => "menu_in_front",
            Handle::Menu(MenuRow::ResetSize) => "menu_reset_size",
        }
    }
}

/// The way corner `k` lies from the window's middle, across and up (1 or −1).
fn corner_signs(k: u8) -> [f32; 2] {
    match k {
        0 => [-1.0, 1.0],
        1 => [1.0, 1.0],
        3 => [-1.0, -1.0],
        _ => [1.0, -1.0],
    }
}

/// What the ray is on: the window's content (across and down it, 0 to 1) or one of its controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On {
    Content([f64; 2]),
    Handle(Handle),
}

/// What the ray at `p` (points from the middle of a window `half` its size each way, up is up) is
/// on, the More menu open or not (`menu`): the menu's rows first, then the dots, the bar, the
/// corners and the window. `None` beside them all.
pub fn classify(p: [f32; 2], half: egui::Vec2, menu: bool) -> Option<On> {
    let [x, y] = p;
    if !(x.is_finite() && y.is_finite() && half.x > 0.0 && half.y > 0.0) {
        return None;
    }
    let bottom = -half.y;
    if menu {
        let left = -DOT_X - DOT_HALF;
        for (k, (row, _)) in ROWS.iter().enumerate() {
            let middle = row_middle(half, k);
            if (left..=left + ROW_W).contains(&x) && (y - middle[1]).abs() <= ROW_H * 0.5 {
                return Some(On::Handle(Handle::Menu(*row)));
            }
        }
    }
    if (bottom - BAND..=bottom).contains(&y) {
        if x.abs() <= BAR_HALF {
            return Some(On::Handle(Handle::Bar));
        }
        if (x + DOT_X).abs() <= DOT_HALF {
            return Some(On::Handle(Handle::More));
        }
        if (x - DOT_X).abs() <= DOT_HALF {
            return Some(On::Handle(Handle::Close));
        }
    }
    for k in 0..4 {
        let [sx, sy] = corner_signs(k);
        let out = [(x - sx * half.x) * sx, (y - sy * half.y) * sy];
        if out.iter().all(|d| (-CORNER_IN..=CORNER_OUT).contains(d)) {
            return Some(On::Handle(Handle::Corner(k)));
        }
    }
    (x.abs() <= half.x && y.abs() <= half.y).then(|| On::Content([f64::from(0.5 + x / (2.0 * half.x)), f64::from(0.5 - y / (2.0 * half.y))]))
}

/// The middle of the More menu's row `k` (points from the window's middle, up is up).
fn row_middle(half: egui::Vec2, k: usize) -> [f32; 2] {
    [-DOT_X - DOT_HALF + ROW_W * 0.5, -half.y - BAND - 4.0 - ROW_H * 0.5 - k as f32 * ROW_PITCH]
}

/// Where a window stands: flat in the room, or bent round the belt's curve beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    Flat(Place),
    Bent { area: belt::Area, bend: belt::Bend },
}

impl Surface {
    /// Its size (metres across and up).
    pub fn size(&self) -> [f64; 2] {
        match self {
            Surface::Flat(p) => [p.width, p.height],
            Surface::Bent { area, .. } => [area.width, area.height],
        }
    }

    /// Its middle (room metres).
    pub fn middle(&self) -> [f64; 3] {
        match self {
            Surface::Flat(p) => p.middle,
            Surface::Bent { area, .. } => area.middle,
        }
    }

    /// The curve it is bent round, when it is.
    pub fn bend(&self) -> Option<belt::Bend> {
        match self {
            Surface::Flat(_) => None,
            Surface::Bent { bend, .. } => Some(*bend),
        }
    }

    /// The right and up it stands on, when flat.
    pub fn axes(&self) -> Option<[[f64; 3]; 2]> {
        match self {
            Surface::Flat(p) => Some([p.right, p.up]),
            Surface::Bent { .. } => None,
        }
    }

    /// Where `ray` meets its surface (within its edges or past them): across and down it (0 to 1
    /// on the window) and how far along the ray.
    pub fn meet(&self, ray: Ray) -> Option<([f64; 2], f64)> {
        let (origin, dir) = ray;
        match self {
            Surface::Flat(p) => p.meet(origin, dir),
            Surface::Bent { area, bend } => {
                let d = [0, 1, 2].map(|k| area.middle[k] - bend.axis[k]);
                let along = d[0] * bend.up[0] + d[1] * bend.up[1] + d[2] * bend.up[2];
                let flat = [0, 1, 2].map(|k| d[k] - bend.up[k] * along);
                let radius = flat.iter().map(|v| v * v).sum::<f64>().sqrt();
                let (point, t) = bend.meet(origin, dir, radius)?;
                let uv = bend.on_area(area, point);
                uv.iter().all(|v| v.is_finite()).then_some((uv, t))
            }
        }
    }

    /// How far its face is tilted up from upright (radians; less than nothing: down), at its
    /// middle.
    fn tilt(&self) -> f64 {
        let n = match self {
            Surface::Flat(p) => p.normal(),
            Surface::Bent { area, bend } => {
                let d = [0, 1, 2].map(|k| bend.axis[k] - area.middle[k]);
                let along = d[0] * bend.up[0] + d[1] * bend.up[1] + d[2] * bend.up[2];
                [0, 1, 2].map(|k| d[k] - bend.up[k] * along)
            }
        };
        let tilt = n[1].atan2(n[0].hypot(n[2]));
        if tilt.is_finite() { tilt } else { 0.0 }
    }

    /// `uv` (across and down it) as metres from its middle, across and up.
    fn offset(&self, uv: [f64; 2]) -> [f64; 2] {
        let [w, h] = self.size();
        [(uv[0] - 0.5) * w, (0.5 - uv[1]) * h]
    }

    /// The point `at` metres from its middle (across and up, along its surface), `lift` in front
    /// of it.
    fn point(&self, at: [f64; 2], lift: f64) -> Option<[f64; 3]> {
        let [w, h] = self.size();
        let uv = [0.5 + at[0] / w, 0.5 - at[1] / h];
        let p = match self {
            Surface::Flat(p) => p.point(uv, lift),
            Surface::Bent { area, bend } => bend.on_curve(area, uv, lift)?,
        };
        p.iter().all(|v| v.is_finite()).then_some(p)
    }

    /// For `vr.state`.
    fn json(&self) -> serde_json::Value {
        match self {
            Surface::Flat(p) => {
                serde_json::json!({"stands": "room", "middle": p.middle, "right": p.right, "up": p.up, "width": p.width, "height": p.height})
            }
            Surface::Bent { area, .. } => serde_json::json!({"stands": "belt", "middle": area.middle, "width": area.width, "height": area.height}),
        }
    }
}

/// What a control asks of the window's owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Close,
    /// Stand in front of the head again.
    InFront,
}

/// A control held by a hand.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    hand: usize,
    handle: Handle,
    /// Taken with Grab (else with Select): let go when that is.
    grip: bool,
    /// How far along the ray the window was taken (metres).
    distance: f64,
    /// How far its face was tilted up from upright when taken (radians), and how far up the ray
    /// that took it pointed: carried, it tilts from there as the ray's pitch changes.
    tilt: f64,
    pitch: f64,
    /// Where on it the ray was when it was taken: metres from its middle, across and up.
    at: [f64; 2],
    /// Its size then (points).
    size: egui::Vec2,
}

/// A window's controls between frames, and its size.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// Its size now (points): what it shows and how big it stands.
    size: egui::Vec2,
    /// The size its picture was drawn at last (points): follows `size` a few times a second
    /// while a corner is dragged ([`RESTEP`]).
    drawn: egui::Vec2,
    stepped_at: f64,
    /// The size it opens at and Reset size gives back, and its least and most.
    default: egui::Vec2,
    min: egui::Vec2,
    max: egui::Vec2,
    /// How big a point of it is in the room (metres).
    pm: f64,
    /// The control each hand's ray is on and how far along the ray, left first.
    hover: [Option<(Handle, f64)>; 2],
    /// Since when each hand's ray rested on the control it is on (seconds).
    rest: [Option<(Handle, f64)>; 2],
    held: Option<Held>,
    /// The More menu is open.
    menu: bool,
    /// Its size is not the user's to change ([`Frame::fix`]): no corners, no Reset size.
    fixed: bool,
    /// How far each dot has grown into its glyph (0 to 1), More then Close.
    dots: [f64; 2],
    /// The frame's time last given (seconds).
    now: f64,
    /// Where the window stands this frame, while it does.
    pub stands: Option<Surface>,
}

/// `v` within `lo` and `hi`, each way.
fn within(v: egui::Vec2, lo: egui::Vec2, hi: egui::Vec2) -> egui::Vec2 {
    egui::vec2(v.x.clamp(lo.x, hi.x.max(lo.x)), v.y.clamp(lo.y, hi.y.max(lo.y)))
}

impl Frame {
    /// The window opens at `default` points, `pm` metres a point, and is resized within `min`
    /// and `max` (widened to take in `default`). A `default` other than the last one (a setting
    /// changed) sizes it to that; a `pm` or size that is not a number changes nothing.
    pub fn fit(&mut self, default: egui::Vec2, min: egui::Vec2, max: egui::Vec2, pm: f64) {
        if !(default.x.is_finite() && default.y.is_finite() && default.x > 0.0 && default.y > 0.0 && pm.is_finite() && pm > 0.0) {
            return;
        }
        self.min = min.min(default);
        self.max = max.max(default);
        self.pm = pm;
        if default != self.default {
            self.default = default;
            self.size = default;
            self.drawn = default;
        }
    }

    /// A window whose size is its owner's, `size` points big at `pm` metres a point: it has the
    /// bar and the dots, no corners and no Reset size. A size or `pm` that is not a number
    /// changes nothing.
    pub fn fix(&mut self, size: egui::Vec2, pm: f64) {
        if !(size.x.is_finite() && size.y.is_finite() && size.x > 0.0 && size.y > 0.0 && pm.is_finite() && pm > 0.0) {
            return;
        }
        self.fixed = true;
        (self.min, self.max, self.default, self.size, self.drawn, self.pm) = (size, size, size, size, size, pm);
    }

    /// A window fixed before ([`Frame::fix`]) is its user's to resize again: `size` points big,
    /// opening at `default` (what [`Frame::fit`] is then given). Sizes that are not numbers
    /// change nothing.
    pub fn free(&mut self, default: egui::Vec2, size: egui::Vec2) {
        let whole = |v: egui::Vec2| v.x.is_finite() && v.y.is_finite() && v.x > 0.0 && v.y > 0.0;
        if !(whole(default) && whole(size)) {
            return;
        }
        self.fixed = false;
        (self.default, self.size, self.drawn) = (default, size, size);
        (self.min, self.max) = (self.min.min(size), self.max.max(size));
    }

    /// Its size now (points).
    pub fn size(&self) -> egui::Vec2 {
        self.size
    }

    /// How far under the window's bottom edge its bar and its dots are found (metres).
    pub fn band(&self) -> f64 {
        f64::from(BAND) * self.pm
    }

    /// Its size now in the room (metres across and up).
    pub fn metres(&self) -> [f64; 2] {
        [f64::from(self.size.x) * self.pm, f64::from(self.size.y) * self.pm]
    }

    /// How its picture is drawn: at the size last settled ([`RESTEP`]).
    pub fn drawable(&self) -> panel::Drawable {
        panel::drawable(self.drawn)
    }

    /// Its picture's pixels at its size now: the board's shape, which the picture last drawn is
    /// stretched over until it is drawn again.
    pub fn pixels(&self) -> [u32; 2] {
        panel::drawable(self.size).pixels
    }

    /// Whether hand `i`'s ray is on a control of it or holds one: that hand's Select, Grab and
    /// stick are the window's then.
    pub fn on(&self, i: usize) -> bool {
        self.hover.get(i).is_some_and(Option::is_some) || self.held.is_some_and(|h| h.hand == i)
    }

    /// How far along hand `i`'s ray the control it is on is.
    pub fn reach(&self, i: usize) -> Option<f64> {
        self.hover.get(i).copied().flatten().map(|(_, t)| t)
    }

    /// The hand carrying it by its bar.
    pub fn moving_hand(&self) -> Option<usize> {
        self.held.filter(|h| h.handle == Handle::Bar).map(|h| h.hand)
    }

    /// The hand holding a control of it with Grab (it holds nothing else).
    pub fn grip_hand(&self) -> Option<usize> {
        self.held.filter(|h| h.grip).map(|h| h.hand)
    }

    /// Where the ray from `origin` along unit `dir` meets it or its controls, while it stands.
    pub fn hit(&self, origin: [f64; 3], dir: [f64; 3]) -> Option<(On, f64)> {
        let surface = self.stands?;
        let (uv, t) = surface.meet((origin, dir))?;
        let [x, y] = surface.offset(uv).map(|m| (m / self.pm) as f32);
        let [w, h] = surface.size().map(|m| (m / self.pm) as f32);
        let half = egui::vec2(w * 0.5, h * 0.5);
        let on = match classify([x, y], half, self.menu)? {
            // A window of a fixed size has no corners and no Reset size: its content there, or
            // nothing.
            On::Handle(Handle::Corner(_) | Handle::Menu(MenuRow::ResetSize)) if self.fixed => {
                if !(x.abs() <= half.x && y.abs() <= half.y) {
                    return None;
                }
                On::Content([f64::from(0.5 + x / (2.0 * half.x)), f64::from(0.5 - y / (2.0 * half.y))])
            }
            on => on,
        };
        Some((on, t))
    }

    /// The controls the hands' rays are on this frame (`hover`, left first), at `now` (seconds).
    /// Which hands came onto a control (one that was on none before), for a tick.
    pub fn set_hover(&mut self, hover: [Option<(Handle, f64)>; 2], now: f64) -> [bool; 2] {
        let mut came = [false; 2];
        for i in 0..2 {
            let on = hover[i].map(|(h, _)| h);
            came[i] = on.is_some() && self.hover[i].is_none();
            if self.rest[i].map(|(h, _)| h) != on {
                self.rest[i] = on.map(|h| (h, now));
            }
        }
        self.hover = hover;
        // Each dot grows toward its glyph while a ray is on it (More while its menu is open too),
        // and back, a frame's share of [`DOT_GROW`] at a time.
        let step = ((now - self.now) / solidcraft_vr::tune!(DOT_GROW).max(0.01)).clamp(0.0, 1.0);
        let step = if step.is_finite() { step } else { 1.0 };
        let lit = [self.lit(Handle::More) || self.menu, self.lit(Handle::Close)];
        for (grown, lit) in self.dots.iter_mut().zip(lit) {
            *grown = if lit { (*grown + step).min(1.0) } else { (*grown - step).max(0.0) };
        }
        self.now = now;
        came
    }

    /// Whether a ray is on `handle` or a hand holds it.
    fn lit(&self, handle: Handle) -> bool {
        self.hover.iter().flatten().any(|(o, _)| *o == handle) || self.held.is_some_and(|x| x.handle == handle)
    }

    /// Each hand's Select and Grab this frame (left first), its ray (`rays`), at `now`: let go of
    /// what was held when its button is; a press on a control does what it does. Select on the
    /// bar or a corner (or Grab on the bar) takes it; Select on More opens or closes its menu, on
    /// a row of it does that row; Select elsewhere closes the menu. What the owner is asked.
    pub fn press(&mut self, select: [Button; 2], grab: [Button; 2], rays: [Option<Ray>; 2], now: f64) -> Option<Asked> {
        self.now = now;
        if let Some(held) = self.held {
            let button = if held.grip { grab[held.hand] } else { select[held.hand] };
            if !button.down {
                self.release();
            }
        }
        let mut asked = None;
        for i in 0..2 {
            let Some((handle, _)) = self.hover[i] else {
                if select[i].pressed {
                    self.menu = false;
                }
                continue;
            };
            let by_grip = grab[i].pressed && handle == Handle::Bar;
            if !(select[i].pressed || by_grip) || self.held.is_some() {
                continue;
            }
            match handle {
                Handle::Close => {
                    self.menu = false;
                    asked = Some(Asked::Close);
                }
                Handle::More => self.menu = !self.menu,
                Handle::Menu(MenuRow::InFront) => {
                    self.menu = false;
                    asked = Some(Asked::InFront);
                }
                Handle::Menu(MenuRow::ResetSize) => {
                    self.menu = false;
                    self.size = self.default;
                    self.drawn = self.default;
                }
                Handle::Bar | Handle::Corner(_) => {
                    self.menu = false;
                    if let (Some(ray), Some(surface)) = (rays[i], self.stands)
                        && let Some((uv, t)) = surface.meet(ray)
                    {
                        let tilt = surface.tilt();
                        let held = Held { hand: i, handle, grip: by_grip, distance: t, at: surface.offset(uv), size: self.size, tilt, pitch: pitch(ray.1) };
                        self.held = Some(held);
                    }
                }
            }
        }
        asked
    }

    /// Nothing held any more: its picture is drawn at the size it was left at.
    fn release(&mut self) {
        self.held = None;
        self.drawn = self.size;
    }

    /// Nothing held or pointed at any more, and the menu closed.
    pub fn let_go(&mut self) {
        if self.held.is_some() {
            self.release();
        }
        self.hover = [None, None];
        self.rest = [None, None];
        self.menu = false;
    }

    /// Carried by its bar, it goes `step` further along the ray (metres; less than nothing:
    /// nearer), between [`NEAREST`] and [`FURTHEST`]; a step that is not a number moves nothing.
    pub fn push(&mut self, step: f64) {
        if let Some(held) = self.held.as_mut().filter(|h| h.handle == Handle::Bar)
            && step.is_finite()
        {
            held.distance = (held.distance + step).clamp(NEAREST, FURTHEST);
        }
    }

    /// Where it stands this frame, on `surface`, with the hands' `rays` and the head at `head`,
    /// at `now`: carried by its bar it follows the ray that holds it, at the distance it was taken
    /// at, its face turned to the head about the vertical, its long side level, tilted from how it
    /// was taken as far as the ray's pitch has changed since (the ray pointing lower tips its
    /// face up, as if it were fixed to the ray); a corner dragged resizes it about its middle. Where it then stands flat (carried, or flat already), at its size now; `None`
    /// where it stays bent round the belt (its size goes there through the belt) or stands
    /// nowhere.
    pub fn step(&mut self, rays: [Option<Ray>; 2], head: Option<[f64; 3]>, surface: Option<Surface>, now: f64) -> Option<Place> {
        let surface = surface?;
        let held = self.held;
        match held {
            Some(h) if h.handle == Handle::Bar => {
                if let (Some((origin, dir)), Some(head)) = (rays.get(h.hand).copied().flatten(), head) {
                    let p = [0, 1, 2].map(|k| origin[k] + dir[k] * h.distance);
                    let size = self.metres();
                    // Tilted with the hand: as far from how it was taken as the ray's pitch is.
                    let tilt = (h.tilt - (pitch(dir) - h.pitch)).clamp(-MOST_TILT, MOST_TILT);
                    // A billboard looks straight at the eyes instead, as high or low as it is.
                    let billboard = solidcraft_vr::tune!(BILLBOARD) >= 0.5;
                    let stand = |middle: [f64; 3]| if billboard { Place::facing(head, middle, size) } else { Place::upright(head, middle, size, tilt) };
                    // Its middle is where the point taken is from the ray's, along its own right and
                    // up, which turn about the vertical to face the head from its middle (at that
                    // tilt): a few rounds settle both, and the point taken stays exactly on its
                    // face, under the ray.
                    if let Some(mut place) = stand(p) {
                        for _ in 0..4 {
                            let middle = [0, 1, 2].map(|k| p[k] - place.right[k] * h.at[0] - place.up[k] * h.at[1]);
                            match stand(middle) {
                                Some(turned) => place = turned,
                                None => break,
                            }
                        }
                        let middle = [0, 1, 2].map(|k| p[k] - place.right[k] * h.at[0] - place.up[k] * h.at[1]);
                        return Some(Place { middle, ..place });
                    }
                }
            }
            Some(h) => {
                if let Some(ray) = rays.get(h.hand).copied().flatten()
                    && let Some((uv, _)) = surface.meet(ray)
                    && let Handle::Corner(k) = h.handle
                {
                    let o = surface.offset(uv);
                    let [sx, sy] = corner_signs(k).map(f64::from);
                    let grown = [sx * (o[0] - h.at[0]), sy * (o[1] - h.at[1])].map(|d| (2.0 * d / self.pm) as f32);
                    let size = within(h.size + egui::vec2(grown[0], grown[1]), self.min, self.max).round();
                    if size.x.is_finite() && size.y.is_finite() {
                        self.size = size;
                    }
                    if self.drawn != self.size && (now - self.stepped_at >= RESTEP || now < self.stepped_at) {
                        self.drawn = self.size;
                        self.stepped_at = now;
                    }
                }
            }
            None => {}
        }
        match surface {
            Surface::Flat(p) => {
                let [width, height] = self.metres();
                Some(Place { width, height, ..p })
            }
            Surface::Bent { .. } => None,
        }
    }

    /// Its controls' boards where it stands ([`BOARDS`]: the bar, More, Close, the corner the ray
    /// is near or drags, a dot's name after the ray rested on it, the More menu's rows while it is
    /// open), lit where a ray is on them.
    pub fn boards(&self) -> [Option<super::Board>; BOARDS] {
        let mut out: [Option<super::Board>; BOARDS] = Default::default();
        let Some(surface) = self.stands else { return out };
        let t = solidcraft_theme::Tokens::get();
        let pm = self.pm;
        let [w, h] = surface.size();
        let half = [w * 0.5 / pm, h * 0.5 / pm];
        let on = |handle: Handle| self.lit(handle);
        // How far a dot has grown, eased out (quick at first), in the steps its picture has.
        let grown = |k: usize| {
            let share = self.dots.get(k).copied().unwrap_or(0.0).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - share).powi(3);
            (eased * f64::from(super::sign::DOT_STEPS)).round() as u8
        };
        let board = |look, at: [f64; 2], height: f32, lift: f64, text: String, fill, ink| {
            surface.point([at[0] * pm, at[1] * pm], lift).map(|p| super::Board {
                text,
                at: p,
                height: Some(f64::from(height) * pm),
                factor: 1.0,
                look,
                fill,
                ink,
                bend: surface.bend(),
                axes: surface.axes(),
            })
        };
        let bar_y = -half[1] - f64::from(BAR_BELOW);
        let control = |look, x: f64, height| board(look, [x, bar_y], height, 0.0, String::new(), t.dialog_body, t.form_ink);
        out[0] = control(super::sign::Look::WindowBar { lit: on(Handle::Bar) }, 0.0, BAR_BOARD);
        out[1] = control(super::sign::Look::WindowDot { more: true, grown: grown(0) }, -f64::from(DOT_X), DOT_BOARD);
        out[2] = control(super::sign::Look::WindowDot { more: false, grown: grown(1) }, f64::from(DOT_X), DOT_BOARD);
        let corner = self.held.map(|x| x.handle).into_iter().chain(self.hover.iter().flatten().map(|(o, _)| *o)).find_map(|o| match o {
            Handle::Corner(k) if !self.fixed => Some(k),
            _ => None,
        });
        if let Some(k) = corner {
            let [sx, sy] = corner_signs(k).map(f64::from);
            out[3] = board(
                super::sign::Look::WindowCorner { corner: k },
                [sx * half[0], sy * half[1]],
                CORNER_BOARD,
                LIFT,
                String::new(),
                t.dialog_body,
                t.form_ink,
            );
        }
        // A dot's name, once a ray has rested on it a while (not over the open menu).
        let resting = self.rest.iter().flatten().find(|(o, since)| matches!(o, Handle::More | Handle::Close) && self.now - since >= TIP_AFTER);
        if let Some((dot, _)) = resting.filter(|_| !self.menu) {
            let (x, words) = if *dot == Handle::More { (-DOT_X, "vr.window_more") } else { (DOT_X, "vr.window_close") };
            let at = [f64::from(x), bar_y - f64::from(TIP_BELOW)];
            out[4] = board(super::sign::Look::Sign, at, TIP_HEIGHT, 0.0, solidcraft_ui_text::tr(words).to_string(), t.nav_tip, t.nav_tip_ink);
        }
        if self.menu {
            let half = egui::vec2(half[0] as f32, half[1] as f32);
            for (k, (row, words)) in ROWS.iter().enumerate() {
                if self.fixed && *row == MenuRow::ResetSize {
                    continue;
                }
                let [x, y] = row_middle(half, k);
                let lit = on(Handle::Menu(*row));
                let (fill, ink) = if lit { (t.accent, t.on_accent) } else { (t.dialog_body, t.form_ink) };
                let text = solidcraft_ui_text::tr_by_id(words).to_string();
                out[5 + k] = board(super::sign::Look::MenuRow, [f64::from(x), f64::from(y)], ROW_H, 0.0, text, fill, ink);
            }
        }
        out
    }

    /// For `vr.state`: where it stands and how big it is (points: now, as drawn, as it opens,
    /// least and most), the control each hand's ray is on, what is held and whether the More menu
    /// is open.
    pub fn json(&self) -> serde_json::Value {
        let v = |s: egui::Vec2| [s.x, s.y];
        serde_json::json!({
            "place": self.stands.as_ref().map(Surface::json),
            "size": v(self.size),
            "drawn": v(self.drawn),
            "default": v(self.default),
            "min": v(self.min),
            "max": v(self.max),
            "metres_per_point": self.pm,
            "on": self.hover.map(|h| h.map(|(o, _)| o.name())),
            "held": self.held.map(|h| serde_json::json!({"hand": if h.hand == 0 { "left" } else { "right" }, "handle": h.handle.name(), "grip": h.grip})),
            "menu": self.menu,
        })
    }
}

/// Each hand's hit on a window split into its content's (for the window's pointer) and its
/// controls' (for its [`Frame`]).
#[allow(clippy::type_complexity)]
pub fn split(hits: [Option<(On, f64)>; 2]) -> ([Option<([f64; 2], f64)>; 2], [Option<(Handle, f64)>; 2]) {
    let content = hits.map(|h| match h {
        Some((On::Content(uv), t)) => Some((uv, t)),
        _ => None,
    });
    let handles = hits.map(|h| match h {
        Some((On::Handle(handle), t)) => Some((handle, t)),
        _ => None,
    });
    (content, handles)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window 720 × 540 points big, facing a head at the origin from 1 m down −Z.
    fn window() -> (Frame, Place) {
        let mut f = Frame::default();
        f.fit(egui::vec2(720.0, 540.0), OPTIONS_MIN, OPTIONS_MAX, 0.001);
        let place = Place::facing([0.0; 3], [0.0, 0.0, -1.0], f.metres()).expect("a place");
        f.stands = Some(Surface::Flat(place));
        (f, place)
    }

    /// A ray from the head at the window's point `x`, `y` points from its middle (up is up).
    fn at(x: f64, y: f64) -> Ray {
        let p = [x * 0.001, y * 0.001, -1.0];
        let l = (p[0] * p[0] + p[1] * p[1] + 1.0).sqrt();
        ([0.0; 3], p.map(|v| v / l))
    }

    fn pressed() -> Button {
        Button { down: true, pressed: true, released: false }
    }

    fn held() -> Button {
        Button { down: true, pressed: false, released: false }
    }

    /// The controls are found where they are drawn, each at least 48 points across and tall: the
    /// bar under the middle, More left of it, Close right of it, the corners' handles, and the
    /// window's content (as across and down it) inside; beside them all, nothing.
    #[test]
    fn each_control_is_found_where_it_stands_and_is_big_enough_to_hit() {
        let half = egui::vec2(360.0, 270.0);
        let below = -270.0 - BAR_BELOW;
        assert_eq!(classify([0.0, below], half, false), Some(On::Handle(Handle::Bar)));
        assert_eq!(classify([-DOT_X, below], half, false), Some(On::Handle(Handle::More)));
        assert_eq!(classify([DOT_X, below], half, false), Some(On::Handle(Handle::Close)));
        for (k, [sx, sy]) in (0..4).map(|k| (k, corner_signs(k))) {
            assert_eq!(classify([sx * 370.0, sy * 280.0], half, false), Some(On::Handle(Handle::Corner(k))), "corner {k}");
        }
        assert_eq!(classify([0.0, 0.0], half, false), Some(On::Content([0.5, 0.5])));
        assert_eq!(classify([-180.0, 135.0], half, false), Some(On::Content([0.25, 0.25])));
        assert_eq!(classify([0.0, 0.0 - 270.0 - BAND - 10.0], half, false), None, "under the bar");
        assert_eq!(classify([200.0, below], half, false), None, "beside the dots");
        // Each control's hit area is at least 48 points each way.
        for (size, name) in [(2.0 * BAR_HALF, "bar"), (2.0 * DOT_HALF, "dot"), (BAND, "band"), (CORNER_IN + CORNER_OUT, "corner"), (ROW_H, "row")] {
            assert!(size >= 48.0, "{name}: {size}");
        }
        // The menu's rows only while it is open.
        let row = row_middle(half, 1);
        assert_eq!(classify(row, half, true), Some(On::Handle(Handle::Menu(MenuRow::ResetSize))));
        assert_eq!(classify(row, half, false), None);
        assert_eq!(classify([f32::NAN, 0.0], half, false), None);
    }

    /// The ray on the window's face finds the content as across and down it; past its bottom edge
    /// under its middle, the bar, as far along as the window is.
    #[test]
    fn the_ray_finds_the_bar_under_a_window_in_the_room() {
        let (f, _) = window();
        let (on, t) = f.hit(at(0.0, 0.0).0, at(0.0, 0.0).1).expect("on it");
        assert_eq!(on, On::Content([0.5, 0.5]));
        assert!((t - 1.0).abs() < 1e-9);
        let ray = at(0.0, -270.0 - 26.0);
        assert_eq!(f.hit(ray.0, ray.1).map(|h| h.0), Some(On::Handle(Handle::Bar)));
    }

    /// Select on the bar takes the window: it follows the ray at the distance it was taken at,
    /// the point taken staying under the ray, its face to the head and its right level; the stick
    /// pushes it further; letting go leaves it where it is.
    #[test]
    fn the_bar_carries_the_window_along_the_ray_facing_the_head() {
        let (mut f, place) = window();
        let grab = at(0.0, -296.0);
        f.set_hover([Some((Handle::Bar, 1.0)), None], 0.0);
        assert_eq!(f.press([pressed(), Button::default()], [Button::default(); 2], [Some(grab), None], 0.0), None);
        assert_eq!(f.moving_hand(), Some(0));
        assert!(f.on(0) && !f.on(1));
        // The ray swung to the right and up.
        let to = [0.5, 0.2, -1.0];
        let l = (0.25f64 + 0.04 + 1.0).sqrt();
        let ray = ([0.0; 3], to.map(|v| v / l));
        let moved = f.step([Some(ray), None], Some([0.0; 3]), f.stands, 0.1).expect("stands flat");
        assert!(moved.right[1].abs() < 1e-9, "level: {moved:?}");
        // Turned about the vertical to face the head, and tilted with the hand: taken upright,
        // its face tips down as far as the ray now points higher.
        let n = moved.normal();
        let to_head = [-moved.middle[0], -moved.middle[2]];
        let cos = (n[0] * to_head[0] + n[2] * to_head[1]) / (n[0].hypot(n[2]) * to_head[0].hypot(to_head[1]));
        let tipped = -(pitch(ray.1) - pitch(grab.1));
        assert!(tipped < -0.3, "the ray points higher: {tipped}");
        assert!(cos > 1.0 - 1e-9 && (n[1] - tipped.sin()).abs() < 1e-9, "faces the head: {cos} {n:?}");
        // Back where it was taken, it is upright again.
        let back = f.step([Some(grab), None], Some([0.0; 3]), Some(Surface::Flat(moved)), 0.1).expect("flat");
        assert!(back.normal()[1].abs() < 1e-9, "upright again: {back:?}");
        let (uv, t) = Surface::Flat(moved).meet(ray).expect("the ray meets it");
        assert!((t - grab.1[2].recip().abs()).abs() < 0.05, "at the distance taken: {t}");
        assert!((uv[1] - (0.5 + 0.296 / place.height)).abs() < 1e-6 && (uv[0] - 0.5).abs() < 1e-6, "the bar stays under the ray: {uv:?}");
        f.push(0.5);
        let further = f.step([Some(ray), None], Some([0.0; 3]), Some(Surface::Flat(moved)), 0.2).expect("flat");
        let d = |p: [f64; 3]| p.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!(d(further.middle) > d(moved.middle) + 0.4, "pushed away");
        f.push(-100.0);
        let near = f.step([Some(ray), None], Some([0.0; 3]), Some(Surface::Flat(further)), 0.3).expect("flat");
        let (_, t) = Surface::Flat(near).meet(ray).expect("the ray meets it");
        assert!((t - NEAREST).abs() < 1e-6, "never nearer than the nearest: {t}");
        // Let go: it stays.
        f.press([Button::default(); 2], [Button::default(); 2], [Some(ray), None], 0.4);
        assert_eq!(f.moving_hand(), None);
        let stays = f.step([Some(at(0.0, 0.0)), None], Some([0.0; 3]), Some(Surface::Flat(near)), 0.5).expect("flat");
        assert_eq!(stays, near);
    }

    /// Grab on the bar takes it as well, and holds it until Grab is let go (Select let go keeps
    /// it); Grab elsewhere on the window takes nothing.
    #[test]
    fn grab_on_the_bar_takes_the_window_until_grab_is_let_go() {
        let (mut f, _) = window();
        f.set_hover([None, Some((Handle::Bar, 1.0))], 0.0);
        f.press([Button::default(); 2], [Button::default(), pressed()], [None, Some(at(0.0, -296.0))], 0.0);
        assert_eq!((f.moving_hand(), f.grip_hand()), (Some(1), Some(1)));
        f.press([Button::default(); 2], [Button::default(), held()], [None, Some(at(0.0, -296.0))], 0.1);
        assert_eq!(f.grip_hand(), Some(1), "still held");
        f.press([Button::default(); 2], [Button::default(); 2], [None, None], 0.2);
        assert_eq!(f.grip_hand(), None);
        f.set_hover([Some((Handle::Corner(2), 1.0)), None], 0.3);
        f.press([Button::default(); 2], [pressed(), Button::default()], [Some(at(370.0, -280.0)), None], 0.3);
        assert_eq!(f.held, None, "Grab resizes nothing");
    }

    /// A corner dragged with Select resizes the window about its middle: dragged outward by 50
    /// points each way it grows 100 each way; its picture is drawn at the new size no more often
    /// than [`RESTEP`], and at the size it is left at once let go; it never goes past its least or
    /// most, and Reset size gives back the size it opened at.
    #[test]
    fn a_corner_resizes_the_window_about_its_middle_within_its_limits() {
        let (mut f, place) = window();
        let start = at(360.0, -270.0);
        f.set_hover([None, Some((Handle::Corner(2), 1.0))], 0.0);
        f.press([Button::default(), pressed()], [Button::default(); 2], [None, Some(start)], 0.0);
        let surface = Some(Surface::Flat(place));
        let grown = f.step([None, Some(at(410.0, -320.0))], Some([0.0; 3]), surface, 0.05).expect("flat");
        assert_eq!(f.size(), egui::vec2(820.0, 640.0));
        assert!((grown.width - 0.82).abs() < 1e-9 && grown.middle == place.middle, "about its middle: {grown:?}");
        assert_eq!(f.drawable().points.round(), egui::vec2(720.0, 540.0), "not drawn again yet");
        f.step([None, Some(at(415.0, -320.0))], Some([0.0; 3]), surface, 0.3);
        assert_eq!(f.drawable().points.round(), egui::vec2(830.0, 640.0), "drawn again a while after");
        f.step([None, Some(at(5000.0, 5000.0))], Some([0.0; 3]), surface, 0.35);
        assert_eq!(f.size(), egui::vec2(OPTIONS_MAX.x, OPTIONS_MIN.y), "within its limits");
        f.step([None, Some(at(0.0, 0.0))], Some([0.0; 3]), surface, 0.4);
        assert_eq!(f.size(), OPTIONS_MIN);
        f.press([Button::default(); 2], [Button::default(); 2], [None, None], 0.45);
        assert_eq!(f.drawable().points.round(), OPTIONS_MIN, "settled when let go");
        // More, then Reset size.
        f.set_hover([Some((Handle::More, 1.0)), None], 1.0);
        f.press([pressed(), Button::default()], [Button::default(); 2], [None, None], 1.0);
        f.set_hover([Some((Handle::Menu(MenuRow::ResetSize), 1.0)), None], 1.1);
        f.press([pressed(), Button::default()], [Button::default(); 2], [None, None], 1.1);
        assert_eq!(f.size(), egui::vec2(720.0, 540.0));
        assert_eq!(f.drawable().points.round(), egui::vec2(720.0, 540.0));
    }

    /// Close and Move in front of me ask the owner; More opens and closes its menu, and Select
    /// anywhere else closes it; a dot names itself only after the ray rested on it a second.
    #[test]
    fn the_dots_close_open_the_menu_and_name_themselves_after_a_rest() {
        let (mut f, _) = window();
        let none = [Button::default(); 2];
        f.set_hover([Some((Handle::Close, 1.0)), None], 0.0);
        assert!(f.boards()[4].is_none(), "no name at once");
        f.set_hover([Some((Handle::Close, 1.0)), None], 1.2);
        assert!(f.boards()[4].as_ref().is_some_and(|b| b.look == crate::sign::Look::Sign), "named after a rest");
        assert_eq!(f.press([pressed(), Button::default()], none, [None, None], 1.2), Some(Asked::Close));
        f.set_hover([Some((Handle::More, 1.0)), None], 2.0);
        f.press([pressed(), Button::default()], none, [None, None], 2.0);
        assert!(f.menu && f.boards()[5].is_some() && f.boards()[6].is_some(), "the menu's rows");
        f.set_hover([None, None], 2.1);
        f.press([pressed(), Button::default()], none, [None, None], 2.1);
        assert!(!f.menu, "Select elsewhere closes it");
        f.set_hover([Some((Handle::More, 1.0)), None], 3.0);
        f.press([pressed(), Button::default()], none, [None, None], 3.0);
        f.set_hover([Some((Handle::Menu(MenuRow::InFront), 1.0)), None], 3.1);
        assert_eq!(f.press([pressed(), Button::default()], none, [None, None], 3.1), Some(Asked::InFront));
        assert!(!f.menu);
        // The bar, the dots and nothing else while no ray is near.
        f.set_hover([None, None], 4.0);
        let boards = f.boards();
        assert!(boards[0].is_some() && boards[1].is_some() && boards[2].is_some());
        assert!(boards[3..].iter().all(Option::is_none));
    }

    /// A dot grows into its glyph while a ray is on it and shrinks back after, in a tenth of a
    /// second or so, not at once.
    #[test]
    fn a_dot_grows_under_the_ray_and_shrinks_back() {
        let (mut f, _) = window();
        let grown = |f: &Frame, k: usize| match f.boards()[k].as_ref().map(|b| b.look.clone()) {
            Some(crate::sign::Look::WindowDot { grown, .. }) => grown,
            other => panic!("a dot: {other:?}"),
        };
        f.set_hover([None, None], 1.0);
        assert_eq!((grown(&f, 1), grown(&f, 2)), (0, 0));
        f.set_hover([Some((Handle::Close, 1.0)), None], 1.0);
        f.set_hover([Some((Handle::Close, 1.0)), None], 1.0 + 0.3 * DOT_GROW);
        let part = grown(&f, 2);
        assert!(part > 0 && part < crate::sign::DOT_STEPS, "on its way: {part}");
        f.set_hover([Some((Handle::Close, 1.0)), None], 1.0 + 1.5 * DOT_GROW);
        assert_eq!((grown(&f, 1), grown(&f, 2)), (0, crate::sign::DOT_STEPS), "grown, the other not");
        f.set_hover([None, None], 1.0 + 4.0 * DOT_GROW);
        assert_eq!(grown(&f, 2), 0, "shrunk back");
    }

    /// A window whose size is its owner's has the bar and the dots, no corners and no Reset
    /// size.
    #[test]
    fn a_fixed_window_has_its_bar_and_dots_and_no_corners() {
        let mut f = Frame::default();
        f.fix(egui::vec2(400.0, 300.0), 0.001);
        let place = Place::facing([0.0; 3], [0.0, 0.0, -1.0], f.metres()).expect("a place");
        f.stands = Some(Surface::Flat(place));
        assert!((f.band() - f64::from(BAND) * 0.001).abs() < 1e-12);
        let hit = |f: &Frame, x: f64, y: f64| {
            let (from, way) = at(x, y);
            f.hit(from, way).map(|(on, _)| on)
        };
        let below = -150.0 - f64::from(BAR_BELOW);
        assert_eq!(hit(&f, 0.0, below), Some(On::Handle(Handle::Bar)));
        assert_eq!(hit(&f, f64::from(DOT_X), below), Some(On::Handle(Handle::Close)));
        assert_eq!(hit(&f, -f64::from(DOT_X), below), Some(On::Handle(Handle::More)));
        for [sx, sy] in (0..4).map(corner_signs) {
            assert_eq!(hit(&f, f64::from(sx) * 210.0, f64::from(sy) * 160.0), None, "no corner");
        }
        // Its menu has "Move in front of me" only.
        f.set_hover([Some((Handle::More, 1.0)), None], 0.0);
        f.press([pressed(), Button::default()], [Button::default(); 2], [None, None], 0.0);
        let boards = f.boards();
        assert!(f.menu && boards[5..].iter().filter(|b| b.is_some()).count() == 1, "one row");
    }

    /// A window bent round the belt: its controls stand on the curve under it, and the ray finds
    /// the bar there.
    #[test]
    fn a_window_bent_round_the_belt_has_its_bar_under_it() {
        let bend = belt::Bend { axis: [0.0, 1.0, 0.0], up: [0.0, 1.0, 0.0] };
        let area = belt::Area { middle: [0.0, 1.0, -0.6], width: 0.3, height: 0.48 };
        let mut f = Frame::default();
        f.fit(egui::vec2(300.0, 480.0), BROWSER_MIN, BROWSER_MAX, 0.001);
        f.stands = Some(Surface::Bent { area, bend });
        let bar = f.boards()[0].clone().expect("the bar");
        assert!((bar.at[1] - (1.0 - 0.24 - 0.026)).abs() < 1e-9, "{:?}", bar.at);
        assert!(bar.bend.is_some());
        let dir = {
            let d = [bar.at[0], bar.at[1] - 1.0, bar.at[2]];
            let l = d.iter().map(|v| v * v).sum::<f64>().sqrt();
            d.map(|v| v / l)
        };
        assert_eq!(f.hit([0.0, 1.0, 0.0], dir).map(|h| h.0), Some(On::Handle(Handle::Bar)));
        // Not moved, it stays bent: its size goes to the belt.
        assert_eq!(f.step([None, None], Some([0.0, 1.6, 0.0]), f.stands, 0.0), None);
    }
}
