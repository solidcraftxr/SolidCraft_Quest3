//! The arranged tool arc's tool picker: a "+" with room selected ([`crate::tool_arc::ToolArc::take_ask`])
//! opens a window just in front of the arc, facing the head (the host may move it: [`Picker::stand`]):
//! a row of tabs of the product's tool groups across its top (dragged sideways where they do not fit), under them a grid of tools that
//! scrolls, those that fit the place being added to first and the rest greyed (still choosable).
//! The ray of the hand holding the arc hovers; its trigger pressed and let go on a tab shows it,
//! pressed and dragged scrolls the grid (following the ray's travel on the window, gliding on a
//! little after), pressed and held still on a tile for [`PICK_HOLD_SECONDS`] picks its tool up for
//! the host to carry to a "+". Only where things stand and the gestures are worked out here; what
//! the groups and tools are is the host's.

use crate::tool_arc::AddTo;
use crate::vector::{add, cross, dot, finite, scale, sub, unit};

/// How long the trigger is held still on a tile to pick its tool up (seconds): the window goes
/// and the tool rides on the ray, to be dropped on a "+" of the arc.
pub const PICK_HOLD_SECONDS: f64 = 0.5;

/// How far the ray travels on the window with the trigger held before the press is a drag that
/// scrolls, not a hold that chooses (metres).
pub const PICK_DRAG: f64 = 0.012;

/// How far apart the grid's tiles stand across, middle to middle (metres): a tile's width.
pub const PICKER_TILE: f64 = 0.075;

/// How far apart the grid's rows stand, as a share of [`PICKER_TILE`]: a tile's icon over its
/// name.
pub const PICKER_ROW_SHARE: f64 = 1.0;

/// How big a tile's 3D icon is (its longest side), as a share of [`PICKER_TILE`].
pub const PICKER_ICON_SHARE: f64 = 0.55;

/// How tall a tile's name block is (two lines at most), as a share of a row.
pub const PICKER_NAME_SHARE: f64 = 0.32;

/// How far behind the icons' fronts the names' surface stands (metres): the models poke out of
/// it a little, the names are never under their bodies.
pub const PICKER_TEXT_RECESS: f64 = 0.004;

/// How much bigger the icon the ray is on is drawn...
pub const PICKER_HOVER_GROWTH: f64 = 1.15;

/// ...and how far toward the head it comes (metres).
pub const PICKER_HOVER_LIFT: f64 = 0.008;

/// How opaque the window's dark background is (0 to 1).
pub const PICKER_FILL: f64 = 0.9;

/// How much of its strength the arc keeps while the picker stands over it (0 to 1), while
/// [`PICKER_BLUR_ARC`] is on.
pub const PICKER_ARC_DIM: f64 = 0.25;

/// The arc put out of focus behind the window (1) or left as it is (0), to compare. Only the
/// model's picture is blurred (`arc_blur`); the arc is drawn after it, so here it is dimmed
/// ([`PICKER_ARC_DIM`]) rather than blurred.
pub const PICKER_BLUR_ARC: f64 = 1.0;

/// How far nearer the head than the arc's nearest card the window opens (metres): just in front
/// of the arc, never through it...
pub const PICKER_DEPTH_GAP: f64 = 0.04;

/// ...and how near the head it opens at most (metres).
pub const PICKER_NEAREST: f64 = 0.25;

/// How far above the middle of the arc's row the window's bottom edge opens (metres; less than
/// nothing: below it). A little below: the window stands over the row's upper side, the bar
/// that moves it just under the row.
pub const PICKER_ROW_RISE: f64 = -0.03;

/// How far round the controls under the window (the host's: the bar that moves it and its dots)
/// a press that misses them closes nothing (metres): the buffer round them, and the window's own
/// margin under its grid with it.
pub const PICKER_BUFFER: f64 = 0.035;

/// How far off a "+" the ray may pass and still drop a carried tool on it (metres; a card's own
/// size counts too).
pub const PICKER_DROP_REACH: f64 = 0.02;

/// How long a carried tool let go off a "+" takes to fade away before the window is back
/// (seconds).
pub const PICKER_DROP_FADE: f64 = 0.2;

/// How tall a tab's letters are, as a share of its row.
pub const PICKER_TAB_TEXT: f64 = 0.45;

/// How wide a letter of a tab's name is on average, as a share of the letters' height: the tabs
/// are as wide as their names.
pub const PICKER_CHAR_WIDTH: f64 = 0.55;

/// The gap between two tabs (metres).
pub const PICKER_TAB_GAP: f64 = 0.006;

/// How many tiles a row of the grid holds (held to 1 to 6).
pub const PICKER_COLUMNS: f64 = 4.0;

/// How many rows of the grid show at once (held so that the tiles shown fit [`TILE_SLOTS`]).
pub const PICKER_ROWS: f64 = 3.0;

/// How tall a row of tabs is (metres).
pub const PICKER_TAB_HEIGHT: f64 = 0.04;

/// The margin round the window's tabs and grid (metres).
pub const PICKER_PAD: f64 = 0.012;

/// How opaque a tile that does not fit the place is drawn (0 to 1).
pub const PICKER_UNFIT_FADE: f64 = 0.4;

/// How fast the grid's glide after a drag dies away (per second).
pub const PICKER_GLIDE_DECAY: f64 = 5.0;

/// The most tiles shown at once: the grid's rows shown and the one more coming in as it scrolls.
pub const TILE_SLOTS: usize = 24;

/// The most tabs.
pub const MAX_TABS: usize = 10;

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
    /// The trigger held still on this tool's tile: it is picked up, to be carried on the ray to a
    /// "+" of the arc (the host's; [`Picker::come_back`] where it is let go elsewhere).
    Chosen(String),
    /// The trigger pressed with the ray off the window.
    Outside,
    /// The trigger pressed and let go on the window where there is nothing to take (its margins,
    /// an empty place of the grid) without dragging: the picker closes, as a popup does.
    Dismiss,
}

/// Where a tab stands (its middle) on the window, how wide it is, and its name as it fits (whole
/// words, an ellipsis where it cannot).
#[derive(Clone, Debug, PartialEq)]
pub struct TabPlace {
    pub at: [f64; 2],
    pub width: f64,
    pub label: String,
}

/// How a tile is drawn, with the tunings as they are now (metres, but for the shares).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileLook {
    /// The icon's side; the hovered one's growth and how far it comes toward the head.
    pub icon: f64,
    pub growth: f64,
    pub lift: f64,
    /// How far above the tile's middle the icon's middle stands, and how far below it the name's.
    pub icon_up: f64,
    pub name_down: f64,
    /// The name block's height, and how far behind the icons' fronts the names stand.
    pub name_height: f64,
    pub recess: f64,
    /// How opaque the window's background is, and how much of its strength the arc keeps.
    pub fill: f64,
    pub arc_dim: f64,
    /// How tall a tab's letters are, as a share of the tab.
    pub tab_text: f64,
}

/// Where the window's parts stand (metres on its face, right and up of its middle), with the
/// tunings as they are now.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
    pub pitch: f64,
    pub row_pitch: f64,
    pub pad: f64,
    pub tab_height: f64,
    pub tab_rows: usize,
    /// The tabs, unscrolled, and how wide their row is in all.
    pub tabs: Vec<TabPlace>,
    pub tabs_wide: f64,
    pub width: f64,
    pub height: f64,
    /// How high the grid's top edge is.
    pub top: f64,
}

impl Grid {
    /// The window's layout for tabs of these `names`: each tab as wide as its name, in rows that
    /// wrap whole tabs.
    pub fn now(names: &[&str]) -> Grid {
        let columns = crate::tune!(PICKER_COLUMNS).round().clamp(1.0, 6.0) as usize;
        let rows = (crate::tune!(PICKER_ROWS).round().clamp(1.0, 8.0) as usize).min((TILE_SLOTS / columns).saturating_sub(1)).max(1);
        let pitch = crate::tune!(PICKER_TILE).clamp(0.03, 0.2);
        let row_pitch = pitch * crate::tune!(PICKER_ROW_SHARE).clamp(0.5, 1.5);
        let pad = crate::tune!(PICKER_PAD).clamp(0.0, 0.05);
        let tab_height = crate::tune!(PICKER_TAB_HEIGHT).clamp(0.01, 0.1);
        let width = columns as f64 * pitch + 2.0 * pad;
        let inner = width - 2.0 * pad;
        let letters = tab_height * crate::tune!(PICKER_TAB_TEXT).clamp(0.2, 0.9);
        let letter = letters * crate::tune!(PICKER_CHAR_WIDTH).clamp(0.3, 1.0);
        let gap = crate::tune!(PICKER_TAB_GAP).clamp(0.0, 0.05);
        let wide = |text: &str| text.chars().count() as f64 * letter + 1.6 * letters;
        // Each name whole where it fits the row, else as many whole words as fit and "…".
        let fitted = |name: &str| -> String {
            if wide(name) <= inner {
                return name.to_string();
            }
            let words: Vec<&str> = name.split_whitespace().collect();
            for n in (1..words.len()).rev() {
                let cut = format!("{}…", words[..n].join(" "));
                if wide(&cut) <= inner {
                    return cut;
                }
            }
            let keep = ((inner - 1.6 * letters) / letter).floor().max(1.0) as usize;
            format!("{}…", name.chars().take(keep.saturating_sub(1).max(1)).collect::<String>())
        };
        // One row, left to right: wider than the window, it scrolls sideways
        // ([`Picker::tab_scroll`]).
        let mut placed: Vec<(f64, f64, String)> = Vec::new();
        let mut x = 0.0_f64;
        for name in names.iter().take(MAX_TABS) {
            let label = fitted(name);
            let w = wide(&label).min(inner);
            placed.push((x, w, label));
            x += w + gap;
        }
        let tabs_wide = (x - gap).max(0.0);
        let tab_rows = 1;
        let height = 3.0 * pad + tab_height + rows as f64 * row_pitch;
        let top = height * 0.5 - 2.0 * pad - tab_height;
        let tabs = placed
            .into_iter()
            .map(|(x, w, label)| TabPlace { at: [-width * 0.5 + pad + x + w * 0.5, height * 0.5 - pad - 0.5 * tab_height], width: w, label })
            .collect();
        Grid { columns, rows, pitch, row_pitch, pad, tab_height, tab_rows, tabs, tabs_wide, width, height, top }
    }

    /// The width the tab row has to show its tabs in.
    pub fn tabs_room(&self) -> f64 {
        self.width - 2.0 * self.pad
    }

    /// The furthest the tab row scrolls (metres).
    pub fn most_tab_scroll(&self) -> f64 {
        (self.tabs_wide - self.tabs_room()).max(0.0)
    }

    /// How a tile is drawn now.
    pub fn tile_look(&self) -> TileLook {
        let icon = self.pitch * crate::tune!(PICKER_ICON_SHARE).clamp(0.2, 1.0);
        let name_height = self.row_pitch * crate::tune!(PICKER_NAME_SHARE).clamp(0.1, 0.6);
        let top_gap = self.row_pitch * 0.06;
        TileLook {
            icon,
            growth: crate::tune!(PICKER_HOVER_GROWTH).clamp(1.0, 2.0),
            lift: crate::tune!(PICKER_HOVER_LIFT).clamp(0.0, 0.05),
            icon_up: self.row_pitch * 0.5 - top_gap - icon * 0.5,
            name_down: self.row_pitch * 0.5 - name_height * 0.5 - top_gap * 0.5,
            name_height,
            recess: crate::tune!(PICKER_TEXT_RECESS).clamp(0.0, 0.05),
            fill: crate::tune!(PICKER_FILL).clamp(0.0, 1.0),
            // Left as it is with the switch off.
            arc_dim: if crate::tune!(PICKER_BLUR_ARC) > 0.5 { crate::tune!(PICKER_ARC_DIM).clamp(0.05, 1.0) } else { 1.0 },
            tab_text: crate::tune!(PICKER_TAB_TEXT).clamp(0.2, 0.9),
        }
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
    /// It went down on nothing to take (a margin, an empty place): let go without a drag, the
    /// picker closes.
    empty: bool,
    /// It went down on the tab row: dragged, the row scrolls sideways; let go without a drag on a
    /// tab, that tab is shown. The row's scroll then.
    tabs: Option<f64>,
    tab: Option<usize>,
}

/// The open picker.
#[derive(Clone, Debug, PartialEq)]
pub struct Picker {
    to: AddTo,
    tabs: Vec<Tab>,
    tab: usize,
    /// The layout, worked out again each update (the tunings may change).
    grid: Grid,
    /// The window's middle, and its right, up and out (toward the head).
    centre: [f64; 3],
    axes: [[f64; 3]; 3],
    /// The grid's first row shown (rows; a fraction while it scrolls), and its glide (rows a
    /// second).
    scroll: f64,
    glide: f64,
    /// How far the tab row is scrolled (metres, to the left), and whether it was dragged since
    /// a tab was last chosen (then it is not brought back to show the chosen tab).
    tab_scroll: f64,
    tabs_dragged: bool,
    hover: Option<Spot>,
    /// Where the ray meets the window's plane, while it does.
    hit: Option<[f64; 3]>,
    press: Option<Press>,
    /// The trigger and the button that closes (B) as last read: both start held, so the press
    /// that opened the picker does nothing in it.
    trigger_was: bool,
    back_was: bool,
    /// How far under the window's bottom edge the host's controls reach (metres): a press there,
    /// or within [`PICKER_BUFFER`] of there, closes nothing ([`Picker::keep_clear`]).
    controls: f64,
}

impl Picker {
    /// Where a window `height` metres tall opens for an arc whose row's middle is `middle`, seen
    /// from the head at `head`: just in front of the arc and just above its row. The middle of
    /// its bottom edge stands on the line from the row's middle to the eyes, [`PICKER_DEPTH_GAP`]
    /// nearer than the arc's nearest card (`front`: how far toward the eyes from its middle the
    /// arc reaches, metres) but no nearer the eyes than [`PICKER_NEAREST`], and
    /// [`PICKER_ROW_RISE`] above there; its face is turned to the eyes from its own middle, its
    /// long side level. Its middle and its right, up and out. `None` with the eyes at the arc's
    /// middle or straight above or below it, or where a number is not one.
    pub fn home(middle: [f64; 3], head: [f64; 3], front: f64, height: f64) -> Option<([f64; 3], [[f64; 3]; 3])> {
        if !finite(middle) || !finite(head) || !height.is_finite() {
            return None;
        }
        let between = sub(head, middle);
        let length = dot(between, between).sqrt();
        let toward = unit(between)?;
        let front = if front.is_finite() { front.max(0.0) } else { 0.0 };
        let nearest = crate::tune!(PICKER_NEAREST).clamp(0.1, 1.0);
        let step = (front + crate::tune!(PICKER_DEPTH_GAP).max(0.0)).min((length - nearest).max(0.0));
        let rise = crate::tune!(PICKER_ROW_RISE).clamp(-0.5, 0.5);
        let foot = add(add(middle, scale(toward, step)), scale(UP, rise));
        // Its middle is half its height up its own face from its foot, and its face looks at
        // the eyes from its middle: a few rounds settle both.
        let half = height.max(0.0) * 0.5;
        let facing = |centre: [f64; 3]| {
            let out = unit(sub(head, centre))?;
            let right = unit(cross(UP, out))?;
            Some([right, cross(out, right), out])
        };
        let mut axes = facing(foot)?;
        let mut centre = add(foot, scale(axes[1], half));
        for _ in 0..4 {
            axes = facing(centre)?;
            centre = add(foot, scale(axes[1], half));
        }
        Some((centre, axes))
    }

    /// The picker for the "+" that adds `to` a place, with `tabs` (empty ones left out, at most
    /// [`MAX_TABS`]), on tab `tab`, standing where [`Picker::home`] puts it for the arc whose
    /// middle is `middle`, the head at `head` and the arc reaching `front` toward it; it stays
    /// there while open, unless the host moves it ([`Picker::stand`]). `None` with nothing to
    /// show or no way to face.
    pub fn open(to: AddTo, tabs: Vec<Tab>, tab: usize, middle: [f64; 3], head: [f64; 3], front: f64) -> Option<Picker> {
        let mut tabs = tabs;
        tabs.retain(|t| !t.tiles.is_empty());
        tabs.truncate(MAX_TABS);
        if tabs.is_empty() {
            return None;
        }
        let grid = Grid::now(&tabs.iter().map(|t| t.name.as_str()).collect::<Vec<_>>());
        let (centre, axes) = Picker::home(middle, head, front, grid.height)?;
        let tab = tab.min(tabs.len().saturating_sub(1));
        Some(Picker {
            to,
            tabs,
            tab,
            grid,
            centre,
            axes,
            scroll: 0.0,
            glide: 0.0,
            tab_scroll: 0.0,
            tabs_dragged: false,
            hover: None,
            hit: None,
            press: None,
            trigger_was: true,
            back_was: true,
            controls: 0.0,
        })
    }

    /// The window stands at `centre` on `axes` (its right, up and out toward the head) from now
    /// on: moved by the host (its bar). What is not numbers, or not three directions of length
    /// one, changes nothing.
    pub fn stand(&mut self, centre: [f64; 3], axes: [[f64; 3]; 3]) {
        let unit_long = |v: [f64; 3]| finite(v) && (dot(v, v) - 1.0).abs() < 1e-3;
        if finite(centre) && axes.iter().all(|v| unit_long(*v)) {
            (self.centre, self.axes) = (centre, axes);
        }
    }

    /// The host's controls reach `below` metres under the window's bottom edge (the bar that
    /// moves it and its dots): a press there that takes none of them, or within
    /// [`PICKER_BUFFER`] of there, or on the window's own margin under its grid, closes nothing,
    /// so a hand a little off the bar does not lose the window.
    pub fn keep_clear(&mut self, below: f64) {
        self.controls = if below.is_finite() { below.max(0.0) } else { 0.0 };
    }

    /// Whether `uv` is in the buffer round the host's controls ([`Picker::keep_clear`]): from
    /// the grid's bottom edge down past the controls, as wide as the window and the buffer.
    fn buffered(&self, uv: [f64; 2]) -> bool {
        let g = &self.grid;
        let buffer = crate::tune!(PICKER_BUFFER).max(0.0);
        let top = g.top - g.rows as f64 * g.row_pitch;
        let bottom = -g.height * 0.5 - self.controls - buffer;
        self.controls > 0.0 && uv[0].abs() <= g.width * 0.5 + buffer && uv[1] <= top && uv[1] >= bottom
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
    pub fn grid(&self) -> &Grid {
        &self.grid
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
        let g = &self.grid;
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

    /// How far the tab row is scrolled (metres, to the left).
    pub fn tab_scroll(&self) -> f64 {
        self.tab_scroll
    }

    /// The tabs as they stand in their row now, scrolled: each one's index, its middle, and how
    /// much of it is inside the row (0 to 1); those mostly outside left out.
    pub fn tab_places(&self) -> Vec<(usize, [f64; 2], f64)> {
        let g = &self.grid;
        let half = g.tabs_room() * 0.5;
        g.tabs
            .iter()
            .enumerate()
            .filter_map(|(k, tab)| {
                let u = tab.at[0] - self.tab_scroll;
                let w = tab.width.max(1e-6);
                let inside = ((u + w * 0.5).min(half) - (u - w * 0.5).max(-half)).max(0.0) / w;
                (inside > 0.6).then_some((k, [u, tab.at[1]], inside))
            })
            .collect()
    }

    /// Whether `uv` is on the tab row's band.
    fn on_tab_row(&self, uv: [f64; 2]) -> bool {
        let g = &self.grid;
        let row = g.height * 0.5 - g.pad - 0.5 * g.tab_height;
        (uv[1] - row).abs() <= g.tab_height * 0.5 && uv[0].abs() <= g.width * 0.5
    }

    /// The tab row scrolled, `dt` seconds on, toward showing the shown tab whole (unless it was
    /// dragged since that tab was chosen), and held within its ends.
    fn keep_tab_in_view(&mut self, dt: f64) {
        let g = &self.grid;
        let most = g.most_tab_scroll();
        if !self.tabs_dragged
            && let Some(tab) = g.tabs.get(self.tab)
        {
            let start = tab.at[0] - tab.width * 0.5 + g.width * 0.5 - g.pad;
            let target = self.tab_scroll.max(start + tab.width - g.tabs_room()).min(start).max(0.0).min(most);
            self.tab_scroll += (target - self.tab_scroll) * (12.0 * dt).min(1.0);
        }
        self.tab_scroll = self.tab_scroll.clamp(0.0, most);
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
        let g = &self.grid;
        if uv[0].abs() > g.width * 0.5 || uv[1].abs() > g.height * 0.5 {
            return None;
        }
        if self.on_tab_row(uv) {
            if uv[0].abs() > g.tabs_room() * 0.5 {
                return None;
            }
            return g
                .tabs
                .iter()
                .position(|tab| (uv[0] - (tab.at[0] - self.tab_scroll)).abs() <= tab.width * 0.5)
                .map(Spot::Tab);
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
    /// [`Event::Outside`]; one on the window where there is nothing to take, let go before it
    /// travels past [`PICK_DRAG`], is [`Event::Dismiss`] (one that travels further scrolls).
    pub fn update(&mut self, ray: Option<([f64; 3], [f64; 3])>, trigger: bool, dt: f64) -> Option<Event> {
        let dt = if dt.is_finite() { dt.clamp(0.0, LONGEST_STEP) } else { 0.0 };
        self.grid = Grid::now(&self.tabs.iter().map(|t| t.name.as_str()).collect::<Vec<_>>());
        let g = self.grid.clone();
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
                // Off the window: closed, unless it is by the host's controls (the buffer).
                (None, _) if uv.is_some_and(|uv| self.buffered(uv)) => {}
                (None, _) => return Some(Event::Outside),
                (Some(at), spot) => {
                    let tile = match spot {
                        Some(Spot::Tile(i)) => Some(i),
                        _ => None,
                    };
                    let tab = match spot {
                        Some(Spot::Tab(k)) => Some(k),
                        _ => None,
                    };
                    let tabs = self.on_tab_row(at).then_some(self.tab_scroll);
                    let empty = tile.is_none() && tab.is_none() && !self.buffered(at);
                    self.press = Some(Press { at, scroll: self.scroll, tile, held: 0.0, dragging: false, empty, tabs, tab });
                    self.glide = 0.0;
                }
            }
        }
        if !trigger && let Some(press) = self.press.take() {
            if !press.dragging {
                // Let go on a tab without a drag: that tab is shown.
                if let Some(k) = press.tab {
                    if k != self.tab {
                        (self.tab, self.scroll, self.glide) = (k, 0.0, 0.0);
                        self.hover = None;
                    }
                    self.tabs_dragged = false;
                    return Some(Event::Tab);
                }
                // Let go where there was nothing to take, without a drag: closed, like a popup.
                if press.empty {
                    return Some(Event::Dismiss);
                }
            }
        }
        match self.press.as_mut() {
            Some(press) => {
                if let Some(at) = uv {
                    let travel = [at[0] - press.at[0], at[1] - press.at[1]];
                    if !press.dragging && travel[0].hypot(travel[1]) > crate::tune!(PICK_DRAG).max(0.0) {
                        (press.dragging, press.tile, press.tab) = (true, None, None);
                    }
                    if let Some(start) = press.tabs.filter(|_| press.dragging) {
                        // The tab row follows the ray sideways.
                        self.tab_scroll = (start - travel[0]).max(0.0).min(g.most_tab_scroll());
                        self.tabs_dragged = true;
                    } else if press.dragging {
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
        if !self.press.is_some_and(|p| p.tabs.is_some() && p.dragging) {
            self.keep_tab_in_view(dt);
        }
        event
    }

    /// Back as it was after a tool picked up from it was let go off a "+": nothing held, the
    /// trigger read as held until it is let go (the tab, the scroll and the tiles as they were).
    pub fn come_back(&mut self) {
        (self.press, self.hover, self.trigger_was, self.glide) = (None, None, true, 0.0);
    }
}

/// How near a ray from `from` along `way` (length 1) passes the middle `at` of a card `size` big
/// for it to drop a carried tool there ([`PICKER_DROP_REACH`] more than its half-size): how far
/// along the ray that is, or `None` where it passes further off (or behind).
pub fn drop_on(from: [f64; 3], way: [f64; 3], at: [f64; 3], size: f64) -> Option<f64> {
    let to = sub(at, from);
    let along = dot(to, way);
    let off = sub(to, scale(way, along));
    let reach = size * 0.5 + crate::tune!(PICKER_DROP_REACH).max(0.0);
    (along > 0.0 && dot(off, off).sqrt() <= reach).then_some(along)
}

/// How long a carried tool let go off a "+" fades before the window is back (seconds).
pub fn drop_fade() -> f64 {
    crate::tune!(PICKER_DROP_FADE).clamp(0.0, 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs() -> Vec<Tab> {
        vec![Tab { name: "Model".into(), tiles: (0..5).map(|k| Tile { id: format!("tool.{k}"), fits: true }).collect() }]
    }

    /// A ray straight at the window's face, at `across` and `up` from its middle (metres).
    fn at(picker: &Picker, across: f64, up: f64) -> Option<([f64; 3], [f64; 3])> {
        let (centre, [right, upward, out]) = picker.frame();
        let from = add(add(add(centre, scale(right, across)), scale(upward, up)), scale(out, 0.4));
        Some((from, scale(out, -1.0)))
    }

    /// The window opens with its bottom edge's middle on the line from the row's middle to
    /// the eyes, a gap nearer than the arc reaches and a little under the row's middle, the
    /// window above there, facing the eyes; never nearer the eyes than its nearest.
    #[test]
    fn the_window_opens_just_in_front_of_the_arc_above_its_row_facing_the_eyes() {
        let (middle, head, height) = ([0.1, 1.0, -0.7], [0.0, 1.5, 0.0], 0.3);
        let (centre, [right, up, out]) = Picker::home(middle, head, 0.06, height).expect("a place");
        let between = sub(head, middle);
        let toward = scale(between, 1.0 / dot(between, between).sqrt());
        let foot = sub(centre, scale(up, height * 0.5));
        let want = add(add(middle, scale(toward, 0.06 + PICKER_DEPTH_GAP)), scale(UP, PICKER_ROW_RISE));
        let off = sub(foot, want);
        assert!(dot(off, off).sqrt() < 1e-9, "its bottom edge in front of the row: {foot:?} {want:?}");
        assert!(centre[1] > middle[1] + 0.1, "the window above the row: {centre:?}");
        let to_eyes = sub(head, centre);
        let to_eyes = scale(to_eyes, 1.0 / dot(to_eyes, to_eyes).sqrt());
        assert!((dot(out, to_eyes) - 1.0).abs() < 1e-6 && right[1].abs() < 1e-9 && up[1] > 0.0, "facing the eyes, level");
        // An arc close to the eyes: the window's foot keeps its distance from them.
        let near = [0.0, 1.4, -0.3];
        let (centre, [_, up, _]) = Picker::home(near, head, 0.2, height).expect("a place");
        let from_eyes = sub(sub(sub(centre, scale(up, height * 0.5)), scale(UP, PICKER_ROW_RISE)), head);
        assert!(dot(from_eyes, from_eyes).sqrt() >= PICKER_NEAREST - 1e-9, "not in the face");
        assert_eq!(Picker::home(head, head, 0.0, height), None);
        assert_eq!(Picker::home([f64::NAN, 0.0, 0.0], head, 0.0, height), None);
    }

    /// A press off the window closes it, but not one by the host's controls under it: there is
    /// a buffer round them. The host moves the window with `stand`.
    #[test]
    fn a_press_by_the_controls_under_the_window_closes_nothing() {
        let open = || Picker::open(AddTo::End { right: true }, tabs(), 0, [0.0, 1.0, -0.7], [0.0, 1.5, 0.0], 0.05).expect("a picker");
        let mut picker = open();
        let half = picker.grid().height * 0.5;
        // No controls: a press under the window is outside it.
        assert_eq!(picker.update(at(&picker, 0.0, -half - 0.03), false, 0.01), None);
        assert_eq!(picker.update(at(&picker, 0.0, -half - 0.03), true, 0.01), Some(Event::Outside));
        let mut picker = open();
        picker.keep_clear(0.045);
        for (across, down) in [(0.0, 0.03), (0.1, 0.044), (picker.grid().width * 0.5 + 0.02, 0.02), (0.0, 0.045 + 0.8 * PICKER_BUFFER)] {
            assert_eq!(picker.update(at(&picker, across, -half - down), false, 0.01), None);
            assert_eq!(picker.update(at(&picker, across, -half - down), true, 0.01), None, "{across} {down}");
            assert_eq!(picker.update(at(&picker, across, -half - down), false, 0.01), None, "let go: {across} {down}");
        }
        // Further down, and above the window, it is outside as before.
        assert_eq!(picker.update(at(&picker, 0.0, -half - 0.045 - 2.0 * PICKER_BUFFER), true, 0.01), Some(Event::Outside));
        let mut picker = open();
        picker.keep_clear(0.045);
        assert_eq!(picker.update(at(&picker, 0.0, half + 0.03), false, 0.01), None);
        assert_eq!(picker.update(at(&picker, 0.0, half + 0.03), true, 0.01), Some(Event::Outside));
        // Moved by the host, it stands where it was put.
        let mut picker = open();
        picker.stand([1.0, 1.2, -0.5], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        assert_eq!(picker.frame(), ([1.0, 1.2, -0.5], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]));
        picker.stand([f64::NAN, 0.0, 0.0], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        assert_eq!(picker.frame().0, [1.0, 1.2, -0.5], "a place that is not one changes nothing");
    }
}
