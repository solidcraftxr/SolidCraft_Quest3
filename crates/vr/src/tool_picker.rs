//! The arranged tool arc's tool picker: a "+" with room selected ([`crate::tool_arc::ToolArc::take_ask`])
//! opens a window standing by the arc, facing the head: tabs of the product's tool groups across
//! its top, under them a grid of tools that scrolls, those that fit the place being added to first
//! and the rest greyed (still choosable). The ray of the hand holding the arc hovers; its trigger
//! pressed on a tab switches to it at once, pressed and dragged scrolls the grid (following the
//! ray's travel on the window, gliding on a little after), pressed and held still on a tile for
//! [`PICK_HOLD_SECONDS`] chooses it. Only where things stand and the gestures are worked out here;
//! what the groups and tools are is the host's.

use crate::tool_arc::AddTo;
use crate::vector::{add, cross, dot, finite, scale, sub, unit};

/// How long the trigger is held still on a tile to choose it (seconds).
pub const PICK_HOLD_SECONDS: f64 = 1.0;

/// How far the ray travels on the window with the trigger held before the press is a drag that
/// scrolls, not a hold that chooses (metres).
pub const PICK_DRAG: f64 = 0.012;

/// How far apart the grid's tiles stand across, middle to middle (metres): a tile's width.
pub const PICKER_TILE: f64 = 0.075;

/// How far apart the grid's rows stand, as a share of [`PICKER_TILE`].
pub const PICKER_ROW_SHARE: f64 = 0.8;

/// How many tiles a row of the grid holds (held to 1 to 6).
pub const PICKER_COLUMNS: f64 = 4.0;

/// How many rows of the grid show at once (held so that the tiles shown fit [`TILE_SLOTS`]).
pub const PICKER_ROWS: f64 = 3.0;

/// How tall a row of tabs is (metres).
pub const PICKER_TAB_HEIGHT: f64 = 0.04;

/// The margin round the window's tabs and grid (metres).
pub const PICKER_PAD: f64 = 0.012;

/// How far above the arc's middle the window's middle stands (metres).
pub const PICKER_RISE: f64 = 0.1;

/// How far toward the head from the arc's middle the window stands (metres): in front of the arc.
pub const PICKER_AHEAD: f64 = 0.08;

/// How opaque a tile that does not fit the place is drawn (0 to 1).
pub const PICKER_UNFIT_FADE: f64 = 0.4;

/// How fast the grid's glide after a drag dies away (per second).
pub const PICKER_GLIDE_DECAY: f64 = 5.0;

/// The most tiles shown at once: the grid's rows shown and the one more coming in as it scrolls.
pub const TILE_SLOTS: usize = 24;

/// The most tabs.
pub const MAX_TABS: usize = 10;

/// How many tabs a row of tabs holds.
pub const TABS_PER_ROW: usize = 5;

/// The longest step of time one update takes (seconds).
const LONGEST_STEP: f64 = 0.25;

/// The room's up.
const UP: [f64; 3] = [0.0, 1.0, 0.0];

/// A tool of the grid: its command, and whether it fits the place being added to.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub id: String,
    pub fits: bool,
}

/// A tab: its name and its tools, those that fit first.
#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub name: String,
    pub tiles: Vec<Tile>,
}

/// What the ray is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Tab(usize),
    /// A tile of the shown tab, by its index in it.
    Tile(usize),
}

/// What an update did, for the host to feel and act on.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The ray came onto another tab or tile: a tick.
    Hover,
    /// The trigger switched the tab.
    Tab,
    /// The trigger held still on this tool's tile: it is chosen.
    Chosen(String),
    /// The trigger pressed with the ray off the window.
    Outside,
}

/// Where the window's parts stand (metres on its face, right and up of its middle), with the
/// tunings as they are now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
    pub pitch: f64,
    pub row_pitch: f64,
    pub pad: f64,
    pub tab_height: f64,
    pub tab_rows: usize,
    pub width: f64,
    pub height: f64,
    /// How high the grid's top edge is.
    pub top: f64,
}

impl Grid {
    /// The window's layout for `tabs` tabs.
    pub fn now(tabs: usize) -> Grid {
        let columns = crate::tune!(PICKER_COLUMNS).round().clamp(1.0, 6.0) as usize;
        let rows = (crate::tune!(PICKER_ROWS).round().clamp(1.0, 8.0) as usize).min((TILE_SLOTS / columns).saturating_sub(1)).max(1);
        let pitch = crate::tune!(PICKER_TILE).clamp(0.03, 0.2);
        let row_pitch = pitch * crate::tune!(PICKER_ROW_SHARE).clamp(0.5, 1.5);
        let pad = crate::tune!(PICKER_PAD).clamp(0.0, 0.05);
        let tab_height = crate::tune!(PICKER_TAB_HEIGHT).clamp(0.01, 0.1);
        let tab_rows = tabs.clamp(1, MAX_TABS).div_ceil(TABS_PER_ROW);
        let width = columns as f64 * pitch + 2.0 * pad;
        let height = 3.0 * pad + tab_rows as f64 * tab_height + rows as f64 * row_pitch;
        let top = height * 0.5 - 2.0 * pad - tab_rows as f64 * tab_height;
        Grid { columns, rows, pitch, row_pitch, pad, tab_height, tab_rows, width, height, top }
    }

    /// Where tab `k` of `n` stands (its middle) and how wide it is.
    pub fn tab(&self, k: usize, n: usize) -> ([f64; 2], f64) {
        let n = n.clamp(1, MAX_TABS);
        let row = k / TABS_PER_ROW;
        let in_row = n.saturating_sub(row * TABS_PER_ROW).clamp(1, TABS_PER_ROW);
        let w = (self.width - 2.0 * self.pad) / in_row as f64;
        let u = -self.width * 0.5 + self.pad + ((k % TABS_PER_ROW) as f64 + 0.5) * w;
        let v = self.height * 0.5 - self.pad - (row as f64 + 0.5) * self.tab_height;
        ([u, v], w)
    }

    /// Where tile `i` stands (its middle) with the grid scrolled `scroll` rows.
    pub fn tile(&self, i: usize, scroll: f64) -> [f64; 2] {
        let (r, c) = (i / self.columns, i % self.columns);
        [-self.width * 0.5 + self.pad + (c as f64 + 0.5) * self.pitch, self.top - (r as f64 - scroll + 0.5) * self.row_pitch]
    }

    /// The furthest a grid of `tiles` scrolls (rows).
    pub fn most_scroll(&self, tiles: usize) -> f64 {
        (tiles.div_ceil(self.columns) as f64 - self.rows as f64).max(0.0)
    }
}

/// The trigger held down on the window: where it went down, the grid's scroll then, the tile it
/// is held on (none once it left it or dragged), how long, and whether it is a drag.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    at: [f64; 2],
    scroll: f64,
    tile: Option<usize>,
    held: f64,
    dragging: bool,
}

/// The open picker.
#[derive(Clone, Debug, PartialEq)]
pub struct Picker {
    to: AddTo,
    tabs: Vec<Tab>,
    tab: usize,
    /// The window's middle, and its right, up and out (toward the head).
    centre: [f64; 3],
    axes: [[f64; 3]; 3],
    /// The grid's first row shown (rows; a fraction while it scrolls), and its glide (rows a
    /// second).
    scroll: f64,
    glide: f64,
    hover: Option<Spot>,
    /// Where the ray meets the window's plane, while it does.
    hit: Option<[f64; 3]>,
    press: Option<Press>,
    /// The trigger and the button that closes (B) as last read: both start held, so the press
    /// that opened the picker does nothing in it.
    trigger_was: bool,
    back_was: bool,
}

impl Picker {
    /// The picker for the "+" that adds `to` a place, with `tabs` (empty ones left out, at most
    /// [`MAX_TABS`]), on tab `tab`, standing by the arc whose middle is `middle`
    /// ([`PICKER_RISE`] above it, [`PICKER_AHEAD`] toward the head), upright and facing the head
    /// at `head`. `None` with nothing to show or no way to face.
    pub fn open(to: AddTo, tabs: Vec<Tab>, tab: usize, middle: [f64; 3], head: [f64; 3]) -> Option<Picker> {
        let mut tabs = tabs;
        tabs.retain(|t| !t.tiles.is_empty());
        tabs.truncate(MAX_TABS);
        if tabs.is_empty() || !finite(middle) || !finite(head) {
            return None;
        }
        let out = unit([head[0] - middle[0], 0.0, head[2] - middle[2]])?;
        let right = unit(cross(UP, out))?;
        let centre = add(add(middle, scale(UP, crate::tune!(PICKER_RISE))), scale(out, crate::tune!(PICKER_AHEAD)));
        let tab = tab.min(tabs.len().saturating_sub(1));
        Some(Picker {
            to,
            tabs,
            tab,
            centre,
            axes: [right, UP, out],
            scroll: 0.0,
            glide: 0.0,
            hover: None,
            hit: None,
            press: None,
            trigger_was: true,
            back_was: true,
        })
    }

    /// Where the chosen tool goes.
    pub fn to(&self) -> AddTo {
        self.to
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    /// The tab shown.
    pub fn tab(&self) -> usize {
        self.tab
    }

    /// The shown tab's tiles.
    pub fn tiles(&self) -> &[Tile] {
        self.tabs.get(self.tab).map_or(&[], |t| t.tiles.as_slice())
    }

    /// The grid's first row shown (rows).
    pub fn scroll(&self) -> f64 {
        self.scroll
    }

    /// What the ray is on.
    pub fn hovered(&self) -> Option<Spot> {
        self.hover
    }

    /// Where the ray meets the window, for the host to end the ray there.
    pub fn pointer(&self) -> Option<[f64; 3]> {
        self.hit
    }

    /// The window's middle and its right, up and out.
    pub fn frame(&self) -> ([f64; 3], [[f64; 3]; 3]) {
        (self.centre, self.axes)
    }

    /// The layout now.
    pub fn grid(&self) -> Grid {
        Grid::now(self.tabs.len())
    }

    /// The point `uv` (right and up of the window's middle) `out` toward the head.
    pub fn point(&self, uv: [f64; 2], out: f64) -> [f64; 3] {
        let [right, up, toward] = self.axes;
        add(add(add(self.centre, scale(right, uv[0])), scale(up, uv[1])), scale(toward, out))
    }

    /// How opaque a tile that does not fit is drawn.
    pub fn unfit_fade() -> f64 {
        crate::tune!(PICKER_UNFIT_FADE).clamp(0.05, 1.0)
    }

    /// The tile the trigger is held on to choose it, and how far the hold has gone (0 to 1).
    pub fn progress(&self) -> Option<(usize, f64)> {
        let press = self.press?;
        let tile = press.tile.filter(|_| !press.dragging)?;
        let hold = crate::tune!(PICK_HOLD_SECONDS).max(0.05);
        Some((tile, (press.held / hold).clamp(0.0, 1.0)))
    }

    /// The tiles shown: each one's index, where it stands, and how much of it is inside the
    /// grid (0 to 1: one scrolling in or out at an edge is less).
    pub fn shown(&self) -> Vec<(usize, [f64; 2], f64)> {
        let g = self.grid();
        let len = self.tiles().len();
        let rows = g.rows as f64;
        let first = self.scroll.max(0.0).floor() as usize;
        let last = ((self.scroll + rows).ceil().max(1.0) as usize).saturating_sub(1);
        let mut out = Vec::new();
        for r in first..=last {
            let slot = r as f64 - self.scroll;
            let inside = (slot + 1.0).min(rows - slot).clamp(0.0, 1.0);
            if inside < 0.05 {
                continue;
            }
            for c in 0..g.columns {
                let i = r * g.columns + c;
                if i < len {
                    out.push((i, g.tile(i, self.scroll), inside));
                }
            }
        }
        out
    }

    /// Whether the button that closes (B) went down this frame (`held`).
    pub fn back(&mut self, held: bool) -> bool {
        let pressed = held && !self.back_was;
        self.back_was = held;
        pressed
    }

    /// Where a ray from `from` along `way` meets the window's plane, right and up of its middle.
    fn meet(&self, from: [f64; 3], way: [f64; 3]) -> Option<[f64; 2]> {
        let [right, up, out] = self.axes;
        let toward = dot(way, out);
        if !(toward < -1e-6) || !finite(from) || !finite(way) {
            return None;
        }
        let t = dot(sub(self.centre, from), out) / toward;
        if !(t.is_finite() && t > 0.0) {
            return None;
        }
        let p = sub(add(from, scale(way, t)), self.centre);
        Some([dot(p, right), dot(p, up)])
    }

    /// What is at `uv` on the window.
    fn spot(&self, uv: [f64; 2]) -> Option<Spot> {
        let g = self.grid();
        if uv[0].abs() > g.width * 0.5 || uv[1].abs() > g.height * 0.5 {
            return None;
        }
        let n = self.tabs.len();
        for k in 0..n {
            let (at, w) = g.tab(k, n);
            if (uv[0] - at[0]).abs() <= w * 0.5 && (uv[1] - at[1]).abs() <= g.tab_height * 0.5 {
                return Some(Spot::Tab(k));
            }
        }
        let bottom = g.top - g.rows as f64 * g.row_pitch;
        if uv[1] > g.top || uv[1] < bottom {
            return None;
        }
        let c = ((uv[0] + g.width * 0.5 - g.pad) / g.pitch).floor();
        let r = ((g.top - uv[1]) / g.row_pitch + self.scroll).floor();
        if !(c >= 0.0 && (c as usize) < g.columns && r >= 0.0) {
            return None;
        }
        let i = r as usize * g.columns + c as usize;
        (i < self.tiles().len()).then_some(Spot::Tile(i))
    }

    /// One frame, `dt` seconds on: the ray (`from`, `way`; `None`: not tracked) and whether the
    /// trigger is held. A press on a tab switches to it; a press on the window held still on a
    /// tile for [`PICK_HOLD_SECONDS`] chooses it (the ray leaving the tile, the trigger let go,
    /// or a travel past [`PICK_DRAG`] ends that); a press dragged scrolls the grid with the ray's
    /// travel, gliding on a little once let go, never past its ends. A press off the window is
    /// [`Event::Outside`].
    pub fn update(&mut self, ray: Option<([f64; 3], [f64; 3])>, trigger: bool, dt: f64) -> Option<Event> {
        let dt = if dt.is_finite() { dt.clamp(0.0, LONGEST_STEP) } else { 0.0 };
        let g = self.grid();
        let most = g.most_scroll(self.tiles().len());
        let uv = ray.and_then(|(from, way)| self.meet(from, way));
        self.hit = uv.map(|uv| self.point(uv, 0.0));
        let on = uv.filter(|uv| uv[0].abs() <= g.width * 0.5 && uv[1].abs() <= g.height * 0.5);
        let spot = on.and_then(|uv| self.spot(uv));
        let mut event = None;
        if spot != self.hover {
            if spot.is_some() {
                event = Some(Event::Hover);
            }
            self.hover = spot;
        }
        let pressed = trigger && !self.trigger_was;
        self.trigger_was = trigger;
        if pressed {
            match (on, spot) {
                (None, _) => return Some(Event::Outside),
                (Some(_), Some(Spot::Tab(k))) => {
                    if k != self.tab {
                        (self.tab, self.scroll, self.glide) = (k, 0.0, 0.0);
                        self.hover = None;
                    }
                    return Some(Event::Tab);
                }
                (Some(at), spot) => {
                    let tile = match spot {
                        Some(Spot::Tile(i)) => Some(i),
                        _ => None,
                    };
                    self.press = Some(Press { at, scroll: self.scroll, tile, held: 0.0, dragging: false });
                    self.glide = 0.0;
                }
            }
        }
        if !trigger {
            self.press = None;
        }
        match self.press.as_mut() {
            Some(press) => {
                if let Some(at) = uv {
                    let travel = [at[0] - press.at[0], at[1] - press.at[1]];
                    if !press.dragging && travel[0].hypot(travel[1]) > crate::tune!(PICK_DRAG).max(0.0) {
                        (press.dragging, press.tile) = (true, None);
                    }
                    if press.dragging {
                        // The grid follows the ray: up brings the rows further down into sight.
                        let to = (press.scroll + travel[1] / g.row_pitch).clamp(0.0, most);
                        if dt > 0.0 {
                            let now = (to - self.scroll) / dt;
                            self.glide = if now.is_finite() { 0.5 * (self.glide + now) } else { 0.0 };
                        }
                        self.scroll = to;
                    }
                }
                if !press.dragging {
                    match press.tile {
                        Some(i) if spot == Some(Spot::Tile(i)) => {
                            press.held += dt;
                            if press.held >= crate::tune!(PICK_HOLD_SECONDS).max(0.05) {
                                let id = self.tiles().get(i).map(|t| t.id.clone());
                                self.press = None;
                                return id.map(Event::Chosen);
                            }
                        }
                        _ => (press.tile, press.held) = (None, 0.0),
                    }
                }
            }
            None => {
                if self.glide != 0.0 {
                    self.scroll = (self.scroll + self.glide * dt).clamp(0.0, most);
                    self.glide *= (-crate::tune!(PICKER_GLIDE_DECAY).max(0.0) * dt).exp();
                    if self.glide.abs() < 0.05 || self.scroll <= 0.0 || self.scroll >= most {
                        self.glide = 0.0;
                    }
                }
            }
        }
        self.scroll = self.scroll.clamp(0.0, most);
        event
    }
}
