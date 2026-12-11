//! The Browser menu (docs/vr.md, "The Browser menu"): the left X shows the design's
//! Browser at the left hand, and hides it again. Its groups stand in a column where the hand was
//! (Origin, Bodies, Sketches…), the features level with the hand, and it is moved through as the
//! tool arc is: the hand's height picks, the column sliding the other way. The hand moved right
//! opens the lit group's items in a list (ten at once, around the hand's), and a little further
//! it is on the lit item's buttons: its eye, Edit, Isolate, Delete… as small icons in its row,
//! the next one each step right, the one it is on named above it, the other rows faded. The right
//! A accepts: a button is pressed, an item in the list is selected. The right B closes the menu,
//! and so does the hand moved left past the groups and a little more. Only one menu stands at a
//! time: showing this one closes the right hand's tool arc, which cannot open while this is open.
//!
//! Where the cards stand and what the hand is on is `solidcraft_vr::browser_menu`'s; what the
//! groups, items and buttons are, and doing them, is the Browser's own, through
//! `solidcraft_ui_egui::vr_browser_menu`. Here: the buttons, the frame's step, the cards as signs
//! and 3D icons (the tool arc's), and `vr.state`.

use serde_json::{Value, json};
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_browser_menu::{self as bridge, Action, Deleting, Done, Entry, Group, Kind, Lit, State};
use solidcraft_vr::browser_menu::{self as layout, Card, Column, Lists, Menu, Part};
use solidcraft_vr::tool_arc;
use solidcraft_xr::input::{HandInput, Pulse};

use crate::{Board, arc_icons, confirm, sign};

/// The hand the menu is at, and whose X shows it (its index).
pub(crate) const HAND: usize = 0;

/// The hand whose B closes it (its index).
const OTHER: usize = 1;

/// The first place of the cards the blur follows for the menu ([`BrowserMenu::blur_cards`]):
/// past every place of the tool arc's row, so the two are never joined in one line.
const BLUR_PLACES: usize = 1000;

/// How opaque the shell of the controller at the open menu is (1: solid): quite see-through, so
/// the menu shows through it. Its buttons stay solid, as they do while a hand holds the model.
pub(crate) const SHELL: f32 = 0.25;

/// How many signs the list's rows have: the ten shown and one coming in at each end. An item
/// keeps its sign while it is shown (its place in the list, over this many), so scrolling paints
/// only the row that comes in.
const ROW_SLOTS: usize = layout::MAX_ROWS + 2;

/// Where each kind of card is among the menu's signs: the groups' flat icons (where a group has
/// no 3D icon), their names, the list's rows, the two marks where it holds more, the lit row's
/// buttons, the name of the one the hand is on, and the Delete question, in the order they are
/// drawn.
const NAMES: usize = layout::MAX_CATEGORIES;
const ROWS: usize = NAMES + layout::MAX_CATEGORIES;
const MORE: usize = ROWS + ROW_SLOTS;
const ACTIONS: usize = MORE + 2;
const ACTION_NAME: usize = ACTIONS + layout::MAX_ACTIONS;
const QUESTION: usize = ACTION_NAME + 1;

/// Where the rollback bar's circle is among the menu's signs (the bar itself is a row's).
const DOT: usize = QUESTION + 1;

/// How many signs the menu has.
pub(crate) const SLOTS: usize = DOT + 1;

/// How big the rollback bar's circle is, as a share of a row's height.
const DOT_SHARE: f64 = 0.55;

/// How tall a line of the Delete's question is, under the button (metres; its letters are half
/// of it).
const QUESTION_HEIGHT: f64 = 0.016;

/// The group the menu opens on, every time: the features, or the nearest group the design has.
const FIRST: Kind = Kind::Features;

/// How opaque a row is whose item is hidden or suppressed (percent).
const DIM: u8 = 50;

/// How opaque the rows out of focus are, while the hand is on another row's buttons (percent).
const UNFOCUSED: u8 = 35;

/// How opaque an empty place of a row's table of buttons is (percent): the row has no button in
/// that column, and A does nothing on it.
const EMPTY: u8 = 30;

/// [`EMPTY`] as live tuning has it, kept within 0 to 100.
fn empty_fade() -> u8 {
    solidcraft_vr::tune!(EMPTY).clamp(0.0, 100.0) as u8
}

/// How opaque a row is drawn (percent): `dim`, its item hidden or suppressed; `unfocused`, the
/// hand on another row's buttons; both, fainter still.
fn fade(dim: bool, unfocused: bool) -> u8 {
    // Live tuning's percent, kept within 0 to 100.
    let percent = |value: f64| value.clamp(0.0, 100.0) as u8;
    match (dim, unfocused) {
        (false, false) => 100,
        (true, false) => percent(solidcraft_vr::tune!(DIM)),
        (false, true) => percent(solidcraft_vr::tune!(UNFOCUSED)),
        (true, true) => percent(solidcraft_vr::tune!(UNFOCUSED)) / 2,
    }
}

/// The group of `groups` the menu opens on: [`FIRST`], or without it the nearest in the
/// Browser's order (of two as near, the one before it); 0 with none.
fn opens_on(groups: &[Group]) -> usize {
    let place = |kind: Kind| Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
    let first = place(FIRST);
    groups.iter().enumerate().min_by_key(|(_, group)| place(group.kind).abs_diff(first)).map_or(0, |(i, _)| i)
}

/// What the menu's lists are read for: the design, its state, and what else changes them (the
/// history listed in the Browser or not, a sketch opened or closed).
type Key = (u64, u64, bool, Option<u64>);

fn key(app: &SolveApp) -> Key {
    (app.session.uid, app.session.revision, app.preferences.history_in_browser, app.session.active_sketch)
}

/// The open menu.
struct Open {
    menu: Menu,
    /// What the lists were read for ([`key`]).
    key: Key,
    groups: Vec<Group>,
    /// The list's items, and the group they are of.
    items: Vec<Entry>,
    items_of: Option<Kind>,
    /// The columns of the list's table of buttons (`bridge::columns`): every row shows them all,
    /// its own button where it has that one, an empty place where not. Read with the items, so
    /// they stand still while the list is open and the design is as it is.
    columns: Vec<bridge::Column>,
    /// The column the hand was on as the design changed: it is on that one again once the
    /// columns are read again, wherever it stands then.
    keep_column: Option<&'static str>,
    /// The buttons the row the hand is on has, and that item (its key).
    actions: Vec<Action>,
    actions_of: Option<String>,
    /// This frame's cards, and how each item shown stands now (its eye, selected).
    cards: Vec<Card>,
    states: Vec<(usize, State)>,
    /// While the rollback bar is dragged, the row it stood at when it was picked up (where a
    /// cancel puts it back).
    drag: Option<usize>,
}

impl Open {
    /// Where the rollback bar is in the list (its row), where the list is the Features'.
    fn bar(&self) -> Option<usize> {
        self.items.iter().position(Entry::is_bar)
    }

    /// Whether the hand is on the rollback bar.
    fn on_bar(&self) -> bool {
        self.menu.column() == Column::Items && self.items.get(self.menu.item()).is_some_and(Entry::is_bar)
    }

    /// The rollback bar moved to row `to` of the list (the rows between moving up or down one).
    fn move_bar(&mut self, to: usize) {
        if let Some(from) = self.bar()
            && from != to
            && to < self.items.len()
        {
            let bar = self.items.remove(from);
            self.items.insert(to, bar);
        }
    }

    /// The bar's drag ends with nothing changed: the bar back where it was.
    fn cancel_drag(&mut self) {
        if let Some(from) = self.drag.take() {
            self.move_bar(from);
        }
        self.menu.hold_row(false);
    }

    /// The menu opened at `hand`, on the ray of a controller `pointing` there, facing `head`, on
    /// the features ([`opens_on`]).
    fn new(app: &mut SolveApp, hand: [f64; 3], pointing: Option<[f64; 3]>, head: [f64; 3], back: Option<[f64; 3]>) -> Option<Open> {
        let groups = bridge::groups(app);
        let menu = Menu::open_pointing(hand, pointing, head, back, groups.len(), opens_on(&groups))?;
        Some(Open {
            menu,
            key: key(app),
            groups,
            items: Vec::new(),
            items_of: None,
            columns: Vec::new(),
            keep_column: None,
            actions: Vec::new(),
            actions_of: None,
            cards: Vec::new(),
            states: Vec::new(),
            drag: None,
        })
    }

    /// The group the hand is on.
    fn group(&self) -> Option<&Group> {
        self.groups.get(self.menu.category())
    }

    /// The item the hand is on, or the one whose buttons it is on.
    fn item(&self) -> Option<&Entry> {
        (self.menu.column() != Column::Categories).then(|| self.items.get(self.menu.item())).flatten()
    }

    /// The button the row the hand is on has in column `k` of the table; `None` for an empty
    /// place (the row has no such button), or a column there is not.
    fn cell(&self, k: usize) -> Option<&Action> {
        let column = self.columns.get(k)?;
        self.actions.iter().find(|action| action.id() == column.id)
    }

    /// The button the hand is on; `None` on an empty place too.
    fn action(&self) -> Option<&Action> {
        (self.menu.column() == Column::Actions).then(|| self.cell(self.menu.action())).flatten()
    }

    /// The design changed under the menu (a step done or undone, here or on the desktop): its
    /// groups are read again, the hand staying on its group where the design still has it, and
    /// the list and the buttons are read again when next asked for.
    fn follow(&mut self, app: &mut SolveApp) {
        let now = key(app);
        if now == self.key {
            return;
        }
        self.key = now;
        let on = self.group().map(|g| g.kind);
        // The hand stays in its column of the table, wherever that stands once read again.
        if self.menu.column() == Column::Actions {
            self.keep_column = self.columns.get(self.menu.action()).map(|column| column.id);
        }
        self.groups = bridge::groups(app);
        self.menu.regroup(on.and_then(|kind| self.groups.iter().position(|g| g.kind == kind)));
        (self.items_of, self.actions_of) = (None, None);
    }

    /// One frame of the menu with the hand at `hand` (`None`: not tracked), its controller
    /// `pointing` as it does, its lists read from `app` as far as the hand has opened them. A hand
    /// `holding` the model moves the model, not the menu's pick: the menu rides with it. What
    /// moved.
    fn update(&mut self, app: &mut SolveApp, hand: Option<[f64; 3]>, pointing: Option<[f64; 3]>, holding: bool, dt: f64) -> layout::Moved {
        let Open { menu, groups, items, items_of, columns, keep_column, actions, actions_of, .. } = self;
        menu.aim(pointing);
        let hand = match hand {
            Some(at) if holding => {
                menu.carry(at);
                None
            }
            hand => hand,
        };
        let mut source = Source { app, groups, items, items_of, columns, actions, actions_of };
        let moved = menu.update(hand.unwrap_or([f64::NAN; 3]), dt, &mut source);
        // The design changed and the table was read again: the hand is on the column it was on.
        if *items_of == groups.get(menu.category()).map(|group| group.kind)
            && let Some(id) = keep_column.take()
            && menu.column() == Column::Actions
            && let Some(to) = columns.iter().position(|column| column.id == id)
        {
            menu.recolumn(to);
        }
        moved
    }
}

/// The Browser's lists as the menu asks for them, each read when the hand first opens it and kept
/// until the hand is on another group or item, or the design changes.
struct Source<'a> {
    app: &'a mut SolveApp,
    groups: &'a [Group],
    items: &'a mut Vec<Entry>,
    items_of: &'a mut Option<Kind>,
    columns: &'a mut Vec<bridge::Column>,
    actions: &'a mut Vec<Action>,
    actions_of: &'a mut Option<String>,
}

impl Lists for Source<'_> {
    fn categories(&mut self) -> usize {
        self.groups.len()
    }

    fn items(&mut self, category: usize) -> usize {
        let Some(group) = self.groups.get(category) else { return 0 };
        if *self.items_of != Some(group.kind) {
            *self.items = bridge::entries(self.app, group.kind);
            // The features with the rollback bar where the history marker stands.
            if group.kind == Kind::Features && !self.items.is_empty() {
                let gap = bridge::rollback_gap(self.app, self.items).min(self.items.len());
                self.items.insert(gap, Entry::rollback_bar(solidcraft_ui_text::tr("cmd.timeline_roll_to").to_string()));
            }
            // The table's columns with them: every button any of the items has, so they stand
            // still while this list is open and the design is as it is.
            *self.columns = bridge::columns(self.app, self.items);
            *self.items_of = Some(group.kind);
            *self.actions_of = None;
        }
        self.items.len()
    }

    /// How many places the row of `item` has for buttons: the table's columns, the same for
    /// every row of the list (its own buttons, read here, fill some of them; the rest are empty
    /// places the hand steps onto all the same). A row's place in the table is its button's
    /// column, so on another row the hand is in the same column.
    fn actions(&mut self, _: usize, item: usize) -> usize {
        let Some(entry) = self.items.get(item) else { return 0 };
        // The rollback bar has no buttons: the hand goes nowhere right of it.
        if entry.is_bar() {
            return 0;
        }
        if self.actions_of.as_deref() != Some(entry.key.as_str()) {
            *self.actions = bridge::actions(self.app, entry);
            *self.actions_of = Some(entry.key.clone());
        }
        self.columns.len()
    }
}

/// The History list (the left stick's click): how far left or right of where it opened the hand
/// goes to close it (metres; a little further than the Browser menu's close), how opaque the
/// steps undone are (percent), how many steps each way it lists at most, and how far the left
/// stick is pushed left or right to undo or redo one step.
const HISTORY_CLOSE_LEFT: f64 = 0.1;
const HISTORY_CLOSE_RIGHT: f64 = 0.1;
const HISTORY_UNDONE_FADE: f64 = 40.0;
const HISTORY_MOST_ROWS: f64 = 300.0;
const HISTORY_STICK_AT: f64 = 0.6;

/// In the History list: the stick held left or right repeats its step after this long (seconds),
/// then every this long; the right A or trigger held this long goes to the newest step.
const HISTORY_REPEAT_DELAY: f64 = 0.4;
const HISTORY_REPEAT_EVERY: f64 = 0.15;
const HISTORY_LONG_SECONDS: f64 = 0.5;

/// The long press's progress circle shows only from this share of its time on (already that full),
/// so a short press never flashes it.
const HISTORY_HOLD_SHOWS_FROM: f64 = 0.5;

/// A step of the undo history as the History list shows it.
struct HistoryRow {
    /// The command's name in the user's language (the step's own label where no command has it).
    label: String,
    /// The command's 2D icon.
    icon: Option<&'static str>,
    /// Done (below the line), or undone (above it, on the redo stack).
    done: bool,
}

/// The undo history as rows, the top first: the steps undone (the farthest first), then the
/// steps done (the newest first), at most [`HISTORY_MOST_ROWS`] each, nearest the line kept; and
/// how many are undone (the line stands under that many rows). Only the history's part the
/// left stick's Undo goes through (the model's, or an open drawing's).
fn history_rows(app: &SolveApp) -> (Vec<HistoryRow>, usize) {
    let part = app.session.history_part();
    let most = solidcraft_vr::tune!(HISTORY_MOST_ROWS).clamp(1.0, 5000.0) as usize;
    let specs = solidcraft_engine::command_specs();
    let row = |label: &str, done: bool| {
        let spec = specs.iter().find(|c| c.label == label);
        let name = match spec {
            Some(c) => solidcraft_ui_egui::vr_sketch_draw::name(app, c.id),
            None => app.tr_label(label).to_string(),
        };
        HistoryRow { label: if name.is_empty() { label.to_string() } else { name }, icon: spec.map(|c| c.icon).filter(|i| !i.is_empty()), done }
    };
    let undone: Vec<&str> = app.session.redo.iter().filter(|s| s.part == part).map(|s| s.label.as_str()).collect();
    let skip = undone.len().saturating_sub(most);
    let mut rows: Vec<HistoryRow> = undone.iter().skip(skip).map(|label| row(label, false)).collect();
    let count = rows.len();
    rows.extend(app.session.undo.iter().rev().filter(|s| s.part == part).take(most).map(|s| row(&s.label, true)));
    (rows, count)
}

/// What the History list's rows were read for: the design, its state, and the history's lengths.
fn history_key(app: &SolveApp) -> (u64, u64, usize, usize) {
    (app.session.uid, app.session.revision, app.session.undo.len(), app.session.redo.len())
}

/// The open History list.
struct History {
    menu: Menu,
    rows: Vec<HistoryRow>,
    /// How many rows are steps undone: the line stands under them.
    undone: usize,
    key: (u64, u64, usize, usize),
    cards: Vec<Card>,
    /// Steps still to run toward the row A jumped to: undo (`true`) or redo, and how many.
    going: Option<(bool, usize)>,
    /// The pointer follows the line as steps land (the stick's steps, a long press).
    follow_line: bool,
    /// The long press's hold so far (0 to 1), while A or the trigger is held.
    holding: Option<f64>,
}

impl History {
    /// The list opened at `hand`, the newest step done level with it (just under the line).
    fn new(app: &SolveApp, hand: [f64; 3], pointing: Option<[f64; 3]>, head: [f64; 3], back: Option<[f64; 3]>) -> Option<History> {
        let (rows, undone) = history_rows(app);
        let item = if undone < rows.len() { undone } else { undone.saturating_sub(1) };
        let close = [solidcraft_vr::tune!(HISTORY_CLOSE_LEFT), solidcraft_vr::tune!(HISTORY_CLOSE_RIGHT)];
        let menu = Menu::open_list(hand, pointing, head, back, rows.len().max(1), item, close)?;
        Some(History { menu, rows, undone, key: history_key(app), cards: Vec::new(), going: None, follow_line: false, holding: None })
    }

    /// The history changed (a step done, undone or redone, here or elsewhere): its rows read
    /// again. Whether they were.
    fn follow(&mut self, app: &SolveApp) -> bool {
        let now = history_key(app);
        if now == self.key {
            return false;
        }
        self.key = now;
        (self.rows, self.undone) = history_rows(app);
        true
    }
}

/// The History list's cards into `out` from `first` on (the menu's signs: its rows', its two
/// marks' and one for the line): each step a Browser row with its command's icon and name, the
/// steps done solid and the ones undone faint ([`HISTORY_UNDONE_FADE`]), the one the hand is on
/// lit; and a line across the list between the two, where the history is now.
fn history_boards(history: &History, out: &mut [Option<Board>], first: usize) {
    let t = solidcraft_theme::Tokens::get();
    let [right, up, _] = history.menu.frame().axes;
    let on_face = |text: String, at: [f64; 3], height: f64, look: sign::Look| Board {
        text,
        at,
        height: Some(height),
        factor: 1.0,
        look,
        fill: t.nav_tip,
        ink: t.nav_tip_ink,
        bend: None,
        axes: Some([right, up]),
    };
    let faint = solidcraft_vr::tune!(HISTORY_UNDONE_FADE).clamp(0.0, 100.0) as u8;
    let mut put = |slot: usize, board: Board| {
        if let Some(place) = out.get_mut(first + slot) {
            *place = Some(board);
        }
    };
    let row_at = |i: usize| history.cards.iter().find(|c| c.part == Part::Item(i));
    for card in &history.cards {
        match card.part {
            Part::Item(i) => {
                let (label, icon, done) = match history.rows.get(i) {
                    Some(row) => (row.label.clone(), row.icon, row.done),
                    None => (solidcraft_ui_text::tr("vr.nothing_to_undo").to_string(), None, true),
                };
                let look = sign::Look::BrowserRow { icon, eye: None, lit: card.lit && !history.rows.is_empty(), picked: false, fade: if done { 100 } else { faint } };
                put(ROWS + i % ROW_SLOTS, on_face(label, card.at, card.height, look));
            }
            Part::More { up: above } => put(MORE + usize::from(!above), on_face(String::new(), card.at, card.height, sign::Look::BrowserMore { up: above })),
            _ => {}
        }
    }
    // The long press's hold: a small circle filling at the pointer, as a held tile's.
    if let (Some(share), Some(at)) = (history.holding.filter(|s| *s > 0.05), history.menu.pointer()) {
        let toward = history.menu.frame().axes[2];
        let at = [0, 1, 2].map(|k| at[k] + toward[k] * 0.003);
        let steps = (share * f64::from(sign::PROGRESS_STEPS)).round().clamp(0.0, f64::from(sign::PROGRESS_STEPS)) as u8;
        put(DOT, on_face(String::new(), at, layout::ROW_HEIGHT * 0.8, sign::Look::Progress { steps }));
    }
    // The line: under the steps undone, over the ones done (half a row from whichever is shown).
    if history.rows.is_empty() {
        return;
    }
    let half = layout::ROW_PITCH * 0.5;
    let shifted = |card: &Card, by: f64| [0, 1, 2].map(|k| card.at[k] + up[k] * by);
    let line = match (history.undone.checked_sub(1).and_then(row_at), row_at(history.undone)) {
        (Some(above), Some(below)) => Some((([0, 1, 2].map(|k| (above.at[k] + below.at[k]) * 0.5)), below.height.min(above.height))),
        (None, Some(below)) => Some((shifted(below, half), below.height)),
        (Some(above), None) => Some((shifted(above, -half), above.height)),
        (None, None) => None,
    };
    if let Some((at, height)) = line {
        let toward = history.menu.frame().axes[2];
        let at = [0, 1, 2].map(|k| at[k] + toward[k] * 0.002);
        put(QUESTION, on_face(String::new(), at, height, sign::Look::RollbackBar { lit: true }));
    }
}

/// A list alone (`Menu::open_list`'s `menu`, this frame's `cards` of it) into `out` from `first`
/// on, in the menu's own rows and marks: for a list that shows only while neither the menu nor
/// the History list does (the sketch pick list, `sketch_pick`). Each row a Browser row with
/// `icon` and its words of `labels`, the one the hand is on lit.
pub(crate) fn list_boards(menu: &Menu, cards: &[Card], labels: &[&str], icon: Option<&'static str>, out: &mut [Option<Board>], first: usize) {
    let t = solidcraft_theme::Tokens::get();
    let [right, up, _] = menu.frame().axes;
    let on_face = |text: String, at: [f64; 3], height: f64, look: sign::Look| Board {
        text,
        at,
        height: Some(height),
        factor: 1.0,
        look,
        fill: t.nav_tip,
        ink: t.nav_tip_ink,
        bend: None,
        axes: Some([right, up]),
    };
    let mut put = |slot: usize, board: Board| {
        if let Some(place) = out.get_mut(first + slot) {
            *place = Some(board);
        }
    };
    for card in cards {
        match card.part {
            Part::Item(i) => {
                let Some(label) = labels.get(i) else { continue };
                let look = sign::Look::BrowserRow { icon, eye: None, lit: card.lit, picked: false, fade: 100 };
                put(ROWS + i % ROW_SLOTS, on_face((*label).to_string(), card.at, card.height, look));
            }
            Part::More { up: above } => put(MORE + usize::from(!above), on_face(String::new(), card.at, card.height, sign::Look::BrowserMore { up: above })),
            _ => {}
        }
    }
}

/// The History list's one column, as the menu asks for it (a quiet row where there is no step).
struct HistoryList(usize);

impl Lists for HistoryList {
    fn categories(&mut self) -> usize {
        1
    }

    fn items(&mut self, _: usize) -> usize {
        self.0.max(1)
    }

    fn actions(&mut self, _: usize, _: usize) -> usize {
        0
    }
}

/// What one frame of the menu asks of the hands.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Felt {
    /// The buzz each hand gets, left first.
    pub(crate) pulses: [Option<Pulse>; 2],
    /// What to say at the left controller.
    pub(crate) said: Option<String>,
}

/// What a frame of the menu goes by.
pub(crate) struct Step<'a> {
    /// The hands as [`BrowserMenu::take`] left them.
    pub(crate) hands: &'a [HandInput; 2],
    /// The point between the eyes, while the head is tracked.
    pub(crate) head: Option<[f64; 3]>,
    /// The head's back, for a menu opened with the hand straight under it.
    pub(crate) back: Option<[f64; 3]>,
    /// The left hand holds the model (its grip): the menu rides with the hand, and what the hand
    /// is on stays as it is while the hand moves the model about.
    pub(crate) holding: bool,
    pub(crate) dt: f64,
}

/// The Browser menu between frames.
#[derive(Default)]
pub(crate) struct BrowserMenu {
    open: Option<Open>,
    /// The left X, the right A and the right B as the last frame read them.
    was: [bool; 3],
    /// Read this frame ([`BrowserMenu::take`]): the menu is to show or hide (the left X), the
    /// right A accepted, the right B went back.
    toggle: bool,
    accept: bool,
    back: bool,
    /// The left X, the right A and the right B are read let go by the rest of the frame: X from
    /// the press that showed or hid the menu until it is let go; A and B while the menu is open,
    /// and after it closed until each is let go (the press that closed it does nothing else, and
    /// an A still held opens no tool arc).
    masked: [bool; 3],
    /// A Delete the menu asked for waits for its check or its answer; `keep`: the hand left it,
    /// so its question is answered No.
    deleting: bool,
    keep: bool,
    /// The Delete's question, while it waits for X or B.
    question: Option<String>,
    /// What the menu lit in the design.
    lit: Lit,
    /// The left stick as [`BrowserMenu::take`] read it while the menu is open: pushed right and up
    /// (−1 to 1), and its click just went down; and the click as the last frame read it.
    stick: [f32; 2],
    stick_clicked: bool,
    click_was: bool,
    /// The left trigger counts as held ([`tool_arc::TRIGGER_ON`] and `TRIGGER_OFF` apart), and
    /// the left trigger or the right A is held while the menu is open (`grab`; it went down this
    /// frame: `grab_pressed`): what picks up and holds the rollback bar.
    trigger_on: bool,
    grab: bool,
    grab_was: bool,
    grab_pressed: bool,
    /// The left stick's click shows the History list ([`BrowserMenu::click_opens`]).
    click_opens: bool,
    /// The History list (the undo history), while it is open, and its click read this frame.
    history: Option<History>,
    history_toggle: bool,
    /// The left X held since a press in the open menu: held as the right A is.
    x_held: bool,
    /// The left Y as the last frame read it, its press closing the open History list (read let go
    /// by the rest meanwhile, and until let go).
    y_was: bool,
    history_close: bool,
    y_masked: bool,
    /// The left Y pressed in the open Browser menu: it closes it, as the hand moved left does.
    menu_close: bool,
    /// The right trigger in the History list: counts as held (hysteresis), and read let go by the
    /// rest while the list is open (and until let go); and the left trigger as the last frame
    /// counted it held.
    right_trigger_on: bool,
    trigger_masked: bool,
    left_trigger_was: bool,
    /// The right A, left X or left trigger in the History list: held this frame, pressed this frame, and how
    /// long held since the press (seconds; `None` once it went to the newest step, or none held).
    history_held: bool,
    history_pressed: bool,
    history_hold: Option<f64>,
    /// The left or right stick held sideways in the History list: since when, and when the next
    /// step repeats (seconds of the frame's clock: summed `dt`).
    stick_since: f64,
    stick_next: f64,
    /// The left stick's step left or right while the History list is open (−1, 0, 1), as the last
    /// frame read it: one undo or redo each time it is pushed.
    stick_way: i8,
}

impl BrowserMenu {
    /// Whether the left stick's click shows and hides the History list: told each frame before
    /// [`BrowserMenu::take`], `true` while no setting gives that click an action.
    pub(crate) fn click_opens(&mut self, on: bool) {
        self.click_opens = on;
    }

    /// Whether hand `i` is at the open menu or the open History list: its ray neither points nor
    /// is drawn, and its controller's shell goes see-through ([`SHELL`]).
    pub(crate) fn holds(&self, i: usize) -> bool {
        i == HAND && (self.open.is_some() || self.history.is_some())
    }

    /// Where the left hand points on the open menu (or History list), in the room: on the group,
    /// the row or the button it is on, easing from one to the next (`Menu::pointer`). The frame
    /// draws the hand's ray bent to there with a dot, as the tool arc's pointer is drawn.
    pub(crate) fn pointer(&self) -> Option<[f64; 3]> {
        match (&self.open, &self.history) {
            (Some(open), _) => open.menu.pointer(),
            (None, Some(history)) => history.menu.pointer(),
            (None, None) => None,
        }
    }

    /// The open menu's extent as cards the tool arc's blur follows (`arc_blur`), so the model is
    /// softened behind the menu where it comes near it, and its depth pushed behind the menu's
    /// 3D icons, as behind the arc: a card for each group's icon and for its name's start, two
    /// along each row of the list, and one for each of the lit row's buttons, each as big as what
    /// it stands for is tall. Their places come after any the arc has, in the order they are
    /// joined into the band's line. Nothing while the menu is closed.
    pub(crate) fn blur_cards(&self) -> Vec<tool_arc::Card> {
        let (cards, axes) = match (&self.open, &self.history) {
            (Some(open), _) => (&open.cards, open.menu.frame().axes),
            (None, Some(history)) => (&history.cards, history.menu.frame().axes),
            (None, None) => return Vec::new(),
        };
        let mut out: Vec<tool_arc::Card> = Vec::new();
        let mut stand = |at: [f64; 3], height: f64| {
            let place = BLUR_PLACES + out.len();
            out.push(tool_arc::Card {
                entry: tool_arc::Entry::Item(place),
                place: tool_arc::Place::Row(place),
                at,
                axes,
                scale: height / tool_arc::CARD_SIZE,
                hover: 0.0,
                spin: 0.0,
                marks: tool_arc::Marks::default(),
            });
        };
        let along = |card: &Card, by: f64| [0, 1, 2].map(|k| card.at[k] + axes[0][k] * by);
        for card in cards {
            match card.part {
                Part::Category(_) | Part::Action(_) => stand(card.at, card.height),
                // The name's words start at its board's left; a row is as wide as its picture.
                Part::Name(_) => stand(along(card, -card.height * layout::NAME_ASPECT * 0.3), card.height),
                Part::Item(_) => {
                    for share in [-0.25, 0.25] {
                        stand(along(card, card.height * layout::ROW_ASPECT * share), card.height);
                    }
                }
                Part::More { .. } | Part::ActionName(_) => {}
            }
        }
        out
    }

    /// The controllers' input before anything else reads it: the left X shows the menu as it
    /// goes down; held, it does nothing more. Open, X presses what the hand is on as the right A
    /// does (and holds the rollback bar as A does); it no longer hides the menu (the right B, or
    /// the hand moved left past the groups, does). Not where X is something else's now
    /// (`x_else`: the next drawing tool while the right trigger holds a shape, a Fillet turned
    /// into a Chamfer while the right grip pulls it, the tool arc being arranged): such a press
    /// is left as it is and shows or presses nothing. A press the menu took is read let go by
    /// the rest of the frame, until it is let go. The left menu button is not the menu's: it
    /// only arranges the tool arc.
    ///
    /// While the menu (or the History list) is open the right A accepts and the right B closes
    /// it, and the rest of the frame reads them let go (no tool arc opens, nothing is confirmed
    /// or gone back on), with the left trigger and both sticks: the right stick steers it as the
    /// left does (the one pushed further), so nothing else arms, cycles, clicks, snaps, turns to
    /// a standard view, sizes the grab sphere or scrolls with them. A and B stay so until let go
    /// after the menu closed. The left grip and Y are left as they are.
    ///
    /// The left stick's click shows and hides the History list (not where X is something else's),
    /// where [`BrowserMenu::click_opens`]: no setting gives the left stick's click an action. In
    /// the open Browser menu it does not (held up or down it jumps to an end of the list). The
    /// History list takes the same buttons as the menu while it is open.
    pub(crate) fn take(&mut self, mut hands: [HandInput; 2], x_else: bool) -> [HandInput; 2] {
        let click_opens = self.click_opens;
        let [x, a, b] = [hands[HAND].primary, hands[OTHER].primary, hands[OTHER].secondary];
        let [x_was, a_was, b_was] = std::mem::replace(&mut self.was, [x, a, b]);
        let open = self.open.is_some() || self.history.is_some();
        let click = hands[HAND].stick_click;
        // (The last frame's click is replaced every frame: inside `click && …` it was replaced only
        // while the click was down, so it stayed down after the first click, and no later click
        // was ever seen as a new press.)
        let click_was = std::mem::replace(&mut self.click_was, click);
        let clicked = click && !click_was;
        // X: shows the shut menu (the History list giving way to it); in the open menu it is A.
        let x_pressed = x && !x_was && !x_else;
        let browser_open = self.open.is_some();
        // In the open History list X is A's there (below), and opens no Browser menu.
        self.toggle = x_pressed && !browser_open && self.history.is_none();
        // X held as A is, from a press in the open menu on (not the press that showed it).
        self.x_held = browser_open && x && (x_pressed || self.x_held);
        // The click: the History list shown or hidden, from the open Browser menu too (which gives
        // way to it), unless the stick is held up or down there (then it jumps to an end). Open,
        // the History list always closes on it, whatever else X or the click may be.
        let jumps = browser_open && f64::from(hands[HAND].stick[1]).abs() >= layout::STICK_JUMP;
        let history_open = self.history.is_some();
        self.history_toggle = clicked && (history_open || (click_opens && !x_else && !jumps));
        // The left Y closes the open History list, and does nothing else meanwhile.
        let y = hands[HAND].secondary;
        let y_was = std::mem::replace(&mut self.y_was, y);
        let y_pressed = y && !y_was;
        self.history_close = history_open && y_pressed;
        // The same in the open Browser menu.
        self.menu_close = browser_open && y_pressed;
        self.y_masked = history_open || browser_open || (self.y_masked && y);
        if self.y_masked {
            hands[HAND].secondary = false;
        }
        // The right trigger in the History list does nothing, and clicks nothing behind it (read
        // let go by the rest while the list is open, and until let go).
        let right_trigger = hands[OTHER].trigger;
        self.right_trigger_on =
            if self.right_trigger_on { right_trigger > tool_arc::TRIGGER_OFF } else { right_trigger > tool_arc::TRIGGER_ON };
        self.trigger_masked = history_open || (self.trigger_masked && self.right_trigger_on);
        if self.trigger_masked {
            hands[OTHER].trigger = 0.0;
        }
        // The left trigger (counted held with the arc's hysteresis), its press read against the
        // last frame's, replaced every frame.
        let trigger = hands[HAND].trigger;
        self.trigger_on = if self.trigger_on { trigger > tool_arc::TRIGGER_OFF } else { trigger > tool_arc::TRIGGER_ON };
        let left_was = std::mem::replace(&mut self.left_trigger_was, self.trigger_on);
        let left_pressed = self.trigger_on && !left_was;
        // In the History list the right A, the left X and the left trigger each go to the row: a
        // fresh press (one already held as the list opened counts once pressed again), and held
        // long, to the newest step.
        let x_fresh = x && !x_was && !x_else;
        self.history_held = history_open && (a || (x && !x_else) || self.trigger_on);
        self.history_pressed = history_open && ((a && !a_was) || x_fresh || left_pressed);
        // The left trigger, the right A or (in the menu) the left X held: the rollback bar's drag
        // holds while any is.
        let grab = open && (self.trigger_on || a || self.x_held);
        self.grab_pressed = grab && !self.grab_was;
        self.grab_was = grab;
        self.grab = grab;
        self.accept = open && ((a && !a_was) || (browser_open && x_pressed));
        self.back = open && b && !b_was;
        // A and B are the open list's (also on the frame a list opens), and stay so until let go.
        let opening = self.toggle || self.history_toggle;
        self.masked = [
            // X: the menu's while it opens it or holds as A, and the History list's while open.
            self.toggle || self.x_held || (history_open && !x_else) || (self.masked[0] && x),
            open || opening || (self.masked[1] && a),
            open || opening || (self.masked[2] && b),
        ];
        if self.masked[0] {
            hands[HAND].primary = false;
        }
        if self.masked[1] {
            hands[OTHER].primary = false;
        }
        if self.masked[2] {
            hands[OTHER].secondary = false;
        }
        // The left stick steers the open menu (its click jumps to an end): nothing else reads it,
        // nor the thumb resting on it. The click that showed the menu is not read by the rest.
        // In the History list the click only closes it (no jump to an end there).
        (self.stick, self.stick_clicked) = if open { (hands[HAND].stick, clicked && !self.history_toggle && browser_open) } else { ([0.0; 2], false) };
        if self.history_toggle {
            hands[HAND].stick_click = false;
        }
        if open {
            // The right stick steers it as the left does: the one pushed further.
            let push = |s: [f32; 2]| f64::from(s[0]).hypot(f64::from(s[1]));
            if push(hands[OTHER].stick) > push(self.stick) {
                self.stick = hands[OTHER].stick;
            }
            hands[HAND].trigger = 0.0;
            // Neither stick (nor its click: the right's is the back view's) reads for the rest.
            for i in [HAND, OTHER] {
                hands[i].stick = [0.0; 2];
                hands[i].stick_click = false;
                hands[i].sensors.on &= !solidcraft_xr::input::Control::StickTouch.bit();
            }
        }
        hands
    }

    /// One frame, after the buttons were read ([`BrowserMenu::take`]): the menu shows (on the
    /// features, every time) or hides, follows the left hand, lights the item the hand is on in
    /// the design, and the right A accepts what the hand is on: a row's button is pressed as its
    /// row's menu in the Browser does it, an item in the list is selected as a click on its row
    /// selects it, a group takes nothing. The eye and the other switches leave the menu open;
    /// Edit and Delete close it. A Delete that would take other features with it asks under the
    /// button: A again deletes, B (or the hand leaving it) keeps everything. The hand moved left
    /// past the groups and a little more closes the menu, felt as B's close is.
    pub(crate) fn step(&mut self, app: &mut SolveApp, step: Step<'_>) -> Felt {
        use solidcraft_ui_text::tr;
        let mut felt = Felt::default();
        let hand = step.hands[HAND].aim.or(step.hands[HAND].grip).map(|pose| pose.position);
        // Where the controller points (its aim's −Z): the menu opens on that ray, and its turn
        // and tilt from then on point along the menu as the tool arc's pointer does.
        let pointing = step.hands[HAND].aim.and_then(|pose| pose.axes()).map(|[_, _, back]| back.map(|v| -v));
        if std::mem::take(&mut self.toggle) {
            if self.open.is_some() {
                self.close(app);
                felt.pulses[HAND] = Some(Pulse::TICK);
            } else if let (Some(hand), Some(head)) = (hand, step.head) {
                // One list at a time: the History list gives way to the menu.
                self.history = None;
                self.open = Open::new(app, hand, pointing, head, step.back);
                felt.pulses[HAND] = self.open.as_ref().map(|_| tool_arc::OPEN_PULSE);
            }
        }
        if std::mem::take(&mut self.history_toggle) {
            if self.history.take().is_some() {
                felt.pulses[HAND] = Some(Pulse::TICK);
            } else if let (Some(hand), Some(head)) = (hand, step.head) {
                // One list at a time: the Browser menu gives way to the History list.
                if self.open.is_some() {
                    self.close(app);
                }
                self.history = History::new(app, hand, pointing, head, step.back);
                self.stick_way = 0;
                felt.pulses[HAND] = self.history.as_ref().map(|_| tool_arc::OPEN_PULSE);
            }
        }
        if self.history.is_some() {
            self.history_step(app, &step, hand, pointing, &mut felt);
            return felt;
        }
        // The left Y: the menu closed, as the hand moved left closes it (a rollback bar's drag
        // dropped, nothing rolled; a Delete's question answered No).
        if std::mem::take(&mut self.menu_close) && self.open.is_some() {
            self.close(app);
            felt.pulses[HAND] = Some(Pulse::TICK);
            return felt;
        }
        if std::mem::take(&mut self.back) && self.open.is_some() {
            felt.pulses[OTHER] = Some(Pulse::TICK);
            // B while the rollback bar is dragged: the drag is cancelled, the bar back where it
            // was, the menu open.
            if let Some(open) = self.open.as_mut().filter(|o| o.drag.is_some()) {
                open.cancel_drag();
            } else if self.question.is_some() {
                self.answer(app, false);
                felt.said = Some(tr("vr.browser_menu_kept").to_string());
            } else {
                self.close(app);
            }
        }
        let accept = std::mem::take(&mut self.accept);
        // A Delete asked for from the menu: its check is in, with or without a question.
        if self.deleting {
            match bridge::deleting(app) {
                Deleting::Checking => {}
                // Done (or refused, as the status line says). The menu stays open for the next
                // one: its list follows the design below, the hand on the row that moved up into
                // the deleted one's place (the last row, where that was the last), in the same
                // column of the table.
                Deleting::No => (self.deleting, self.keep, self.question) = (false, false, None),
                Deleting::Asks(_) if self.keep || self.open.is_none() => self.answer(app, false),
                Deleting::Asks(question) => {
                    if self.question.is_none() {
                        felt.pulses[HAND] = Some(confirm::REFUSED);
                    }
                    self.question = Some(question);
                }
            }
        }
        let Some(open) = self.open.as_mut() else {
            bridge::light(app, &mut self.lit, None);
            return felt;
        };
        open.follow(app);
        // The left stick steers the menu (up and down the list, left and right through the
        // columns), its click jumps to the list's end.
        open.menu.stick(self.stick.map(f64::from), std::mem::take(&mut self.stick_clicked));
        let was_on_bar = open.on_bar();
        let moved = open.update(app, hand, pointing, step.holding, step.dt);
        if moved.closed {
            // Left past the groups, and a little more: closed, as B closes it.
            self.close(app);
            felt.pulses[HAND] = Some(Pulse::TICK);
            return felt;
        }
        if moved.column {
            felt.pulses[HAND] = Some(tool_arc::COLUMN_PULSE);
        } else if moved.place {
            felt.pulses[HAND] = Some(Pulse::TICK);
        }
        // The rollback bar. Dragged: it follows the hand between the rows (each gap a tick, the
        // rows past it greyed as a preview); let go, the model is rolled there (one command);
        // the hand back on the groups (or B) cancels it, nothing changed.
        let mut accept = accept;
        if open.drag.is_some() {
            accept = false;
            if open.menu.column() != Column::Items {
                open.cancel_drag();
                felt.pulses[HAND] = Some(Pulse::TICK);
                felt.said = Some(tr("vr.browser_menu_kept").to_string());
            } else if !self.grab {
                open.drag = None;
                open.menu.hold_row(false);
                if let Some(bar) = open.bar() {
                    match bridge::roll_back_at(app, &open.items, bar) {
                        Done::Did(said) => {
                            felt.said = Some(said);
                            felt.pulses[HAND] = Some(tool_arc::ITEM_PULSE);
                        }
                        Done::Refused(why) => {
                            felt.said = Some(why);
                            felt.pulses[HAND] = Some(confirm::REFUSED);
                        }
                        Done::Asked => {}
                    }
                    // The list is read again with the design (the bar where the marker now is).
                    open.items_of = None;
                }
            } else {
                let to = open.menu.item();
                open.move_bar(to);
            }
        } else if open.on_bar() {
            if std::mem::take(&mut self.grab_pressed) {
                // Picked up: A here starts the drag and accepts nothing.
                accept = false;
                open.drag = open.bar();
                open.menu.hold_row(true);
                felt.pulses[HAND] = Some(tool_arc::COLUMN_PULSE);
            } else if !was_on_bar {
                // Its name at the controller as the hand comes onto it.
                felt.said = Some(tr("cmd.timeline_roll_to").to_string());
            }
        }
        self.grab_pressed = false;
        // The hand left the Delete it asked for: nothing is deleted.
        if self.deleting && (moved.column || moved.place) {
            if self.question.is_some() {
                bridge::answer_delete(app, false);
                (self.deleting, self.question) = (false, None);
                felt.said = Some(tr("vr.browser_menu_kept").to_string());
            } else {
                self.keep = true;
            }
        }
        if accept {
            match open.menu.column() {
                // A group is opened by moving right: X has nothing to accept on it.
                Column::Categories => {}
                Column::Items => {
                    if let Some(entry) = open.items.get(open.menu.item()) {
                        felt.said = Some(bridge::select(app, entry));
                        felt.pulses[HAND] = Some(tool_arc::ITEM_PULSE);
                    }
                }
                Column::Actions if self.question.is_some() => {
                    // X again: the Delete that asked goes ahead (the frame after sees it done).
                    bridge::answer_delete(app, true);
                    self.question = None;
                    felt.said = Some(tr("vr.sketch_deleted").to_string());
                    felt.pulses[HAND] = Some(tool_arc::ITEM_PULSE);
                }
                Column::Actions if self.deleting => {}
                Column::Actions => {
                    // On an empty place of the table (the row has no such button) A does nothing.
                    if let (Some(entry), Some(action)) = (open.items.get(open.menu.item()), open.cell(open.menu.action())) {
                        let closes = action.closes;
                        match bridge::run(app, entry, action) {
                            Done::Did(said) => {
                                felt.said = Some(said);
                                felt.pulses[HAND] = Some(tool_arc::ITEM_PULSE);
                                // What the button changed shows at once: the eye turned, Suppress
                                // now Unsuppress.
                                open.actions_of = None;
                                if closes {
                                    self.close(app);
                                }
                            }
                            Done::Refused(why) => {
                                felt.said = Some(why);
                                felt.pulses[HAND] = Some(confirm::REFUSED);
                            }
                            Done::Asked => (self.deleting, self.keep) = (true, false),
                        }
                    }
                }
            }
        }
        let Some(open) = self.open.as_mut() else {
            bridge::light(app, &mut self.lit, None);
            return felt;
        };
        // This frame's cards, the pointer's end on the one the hand is on, and each shown item as
        // it stands now.
        open.cards = open.menu.cards(open.groups.len(), open.items.len(), open.columns.len());
        open.menu.point(&open.cards, step.dt);
        open.states = open
            .cards
            .iter()
            .filter_map(|card| match card.part {
                Part::Item(i) => open.items.get(i).map(|entry| (i, bridge::state(app, entry))),
                _ => None,
            })
            .collect();
        let on = (open.menu.column() != Column::Categories).then(|| open.items.get(open.menu.item())).flatten();
        bridge::light(app, &mut self.lit, on);
        felt
    }

    /// One frame of the open History list: it follows the history and the left hand as the
    /// menu's list does (the hand's height, the controller's tilt, the stick up and down); the
    /// right A on a row goes back (undo) or on (redo) to it, a step a frame through the usual
    /// Undo and Redo, the list staying open; the left stick pushed left undoes one step, right
    /// redoes one. The right B, the hand moved far left or right, or the stick's click closes it.
    fn history_step(&mut self, app: &mut SolveApp, step: &Step<'_>, hand: Option<[f64; 3]>, pointing: Option<[f64; 3]>, felt: &mut Felt) {
        use solidcraft_ui_text::tr;
        // A and the trigger are this list's own (`history_pressed`, `history_held`).
        self.accept = false;
        // B, or the left Y: closed.
        let y_close = std::mem::take(&mut self.history_close);
        if std::mem::take(&mut self.back) || y_close {
            self.history = None;
            self.history_hold = None;
            // Every buzz of the History list is the left hand's, whichever button did it.
            felt.pulses[HAND] = Some(Pulse::TICK);
            return;
        }
        let [x, y] = self.stick.map(f64::from);
        let at = solidcraft_vr::tune!(HISTORY_STICK_AT).clamp(0.1, 1.0);
        let way: i8 = if x.abs() >= at && x.abs() > y.abs() { if x < 0.0 { -1 } else { 1 } } else { 0 };
        // Left or right: a step as it is pushed, then held, again after the delay, and every
        // interval after that.
        let pushed = if way == 0 {
            false
        } else if way != self.stick_way {
            self.stick_since = 0.0;
            self.stick_next = solidcraft_vr::tune!(HISTORY_REPEAT_DELAY).max(0.05);
            true
        } else {
            self.stick_since += step.dt;
            if self.stick_since >= self.stick_next {
                self.stick_next = self.stick_since + solidcraft_vr::tune!(HISTORY_REPEAT_EVERY).max(0.03);
                true
            } else {
                false
            }
        };
        self.stick_way = way;
        // The right A or trigger: a press goes to the row on its release; held past
        // HISTORY_LONG_SECONDS it goes to the newest step instead, and the release then nothing.
        let (pressed, held) = (std::mem::take(&mut self.history_pressed), self.history_held);
        if pressed {
            self.history_hold = Some(0.0);
        }
        let mut short = false;
        let mut long = false;
        match self.history_hold {
            Some(time) if held => {
                let time = time + step.dt;
                if time >= solidcraft_vr::tune!(HISTORY_LONG_SECONDS).max(0.1) {
                    long = true;
                    self.history_hold = None;
                } else {
                    self.history_hold = Some(time);
                }
            }
            Some(_) => {
                short = true;
                self.history_hold = None;
            }
            None => {}
        }
        let Some(history) = self.history.as_mut() else { return };
        // Landed steps move the line: where the stick or a long press moves it, the pointer goes
        // with it (the list scrolling to keep it in view).
        if history.follow(app) && history.follow_line {
            let line = history.undone.min(history.rows.len().saturating_sub(1));
            history.menu.focus(line, history.rows.len().max(1));
        }
        // Up and down move the list under the hand; left and right are Undo and Redo.
        history.menu.stick([0.0, if way == 0 { y } else { 0.0 }], std::mem::take(&mut self.stick_clicked));
        history.menu.aim(pointing);
        let hand = match hand {
            Some(at) if step.holding => {
                history.menu.carry(at);
                None
            }
            hand => hand,
        };
        let moved = history.menu.update(hand.unwrap_or([f64::NAN; 3]), step.dt, &mut HistoryList(history.rows.len()));
        if moved.closed {
            self.history = None;
            felt.pulses[HAND] = Some(Pulse::TICK);
            return;
        }
        if moved.place {
            felt.pulses[HAND] = Some(Pulse::TICK);
        }
        let busy = app.applying.is_some() || app.computing_since().is_some();
        // A on a row: back to it (a step done stays done, the ones after it undone) or on to it
        // (a step undone redone, with the ones before it).
        let asked = if long {
            // To the newest step: everything undone redone.
            history.follow_line = true;
            felt.said = history.rows.first().map(|r| r.label.clone());
            Some((false, usize::MAX)).filter(|_| history.undone > 0)
        } else if short && !history.rows.is_empty() {
            history.follow_line = false;
            let row = history.menu.item().min(history.rows.len() - 1);
            let goal = if row < history.undone { Some((false, history.undone - row)) } else { Some((true, row - history.undone)) };
            felt.said = history.rows.get(row).map(|r| r.label.clone());
            goal.filter(|(_, count)| *count > 0)
        } else if pushed {
            history.follow_line = true;
            Some((way < 0, 1))
        } else {
            None
        };
        if let Some(goal) = asked {
            if (busy || history.going.is_some()) && pushed && !long && !short {
                // Held: a step that would queue behind one still under way is skipped.
            } else if busy || history.going.is_some() {
                felt.said = Some(tr("vr.wait_computing").to_string());
                felt.pulses[HAND] = Some(confirm::REFUSED);
            } else {
                history.going = Some(goal);
                felt.pulses[HAND] = Some(if pushed { Pulse::TICK } else { tool_arc::ITEM_PULSE });
            }
        }
        // A step a frame, each once the one before has landed.
        if let Some((undo, left)) = history.going
            && !busy
        {
            let part = app.session.history_part();
            let steps = if undo { &app.session.undo } else { &app.session.redo };
            if left == 0 || !steps.iter().any(|s| s.part == part) {
                history.going = None;
            } else {
                app.start(if undo { "edit.undo" } else { "edit.redo" });
                history.going = Some((undo, left - 1));
            }
        }
        history.cards = history.menu.cards(1, history.rows.len().max(1), 0);
        history.menu.point(&history.cards, step.dt);
        // The long press's hold, for its sign at the pointer (0 to 1).
        let shows_from = solidcraft_vr::tune!(HISTORY_HOLD_SHOWS_FROM).clamp(0.0, 0.99);
        history.holding = self
            .history_hold
            .map(|time| (time / solidcraft_vr::tune!(HISTORY_LONG_SECONDS).max(0.1)).clamp(0.0, 1.0))
            .filter(|share| *share >= shows_from);
    }

    /// Answer the Delete's question: delete (`true`) or keep everything.
    fn answer(&mut self, app: &mut SolveApp, delete: bool) {
        bridge::answer_delete(app, delete);
        (self.deleting, self.keep, self.question) = (false, false, None);
    }

    /// The menu closes: what it lit goes out, and a Delete still asking is answered No. It opens
    /// on the features again, whichever group it was on.
    pub(crate) fn close(&mut self, app: &mut SolveApp) {
        self.open = None;
        self.history = None;
        if self.question.take().is_some() {
            self.answer(app, false);
        }
        bridge::light(app, &mut self.lit, None);
    }

    /// The headset was taken off, or the session ends: the menu closes, and nothing is held.
    pub(crate) fn let_go(&mut self, app: &mut SolveApp) {
        self.close(app);
        (self.toggle, self.accept, self.back) = (false, false, false);
    }

    /// The menu's cards into `out` from `first` on ([`SLOTS`] signs), standing on the menu's face,
    /// and its groups' 3D icons (the tool arc's sculpted ones, `models`, once they are on the GPU)
    /// to draw: a group with a 3D icon shows it, the lit one outlined in the accent, and has no
    /// sign; one without (or past the `room` left for 3D icons this frame) shows its flat icon,
    /// the lit one framed. Each group's name stands beside its icon while the list is shut. A row
    /// is the dialog's body with its item's icon, name and eye, the lit one in the accent, a
    /// selected one marked, a hidden or suppressed one faint, and all but the lit one fainter
    /// while the hand is on the lit one's buttons. Those are small tiles in its row, each its
    /// icon alone, the one the hand is on in the accent with its name on a line above it.
    pub(crate) fn boards(&self, out: &mut [Option<Board>], first: usize, models: Option<&arc_icons::Loaded>, room: usize) -> Vec<arc_icons::Draw> {
        let mut draws = Vec::new();
        if self.open.is_none()
            && let Some(history) = &self.history
        {
            history_boards(history, out, first);
            return draws;
        }
        let Some(open) = &self.open else { return draws };
        let t = solidcraft_theme::Tokens::get();
        let frame = open.menu.frame();
        let [right, up, _] = frame.axes;
        let on_face = |text: String, card: &Card, height: f64, look: sign::Look| Board {
            text,
            at: card.at,
            height: Some(height),
            factor: 1.0,
            look,
            fill: t.nav_tip,
            ink: t.nav_tip_ink,
            bend: None,
            axes: Some([right, up]),
        };
        // The button the hand is on: the Delete's question stands under it.
        let mut pressed: Option<&Card> = None;
        for card in &open.cards {
            let (slot, board) = match card.part {
                Part::Category(i) => {
                    let Some(group) = open.groups.get(i) else { continue };
                    let model = models.filter(|_| draws.len() < room).and_then(|m| m.of(group.icon)).zip(solidcraft_vr::icon_models::placement(
                        card.at,
                        frame.axes,
                        card.height,
                        0.0,
                    ));
                    if let Some((icon, world)) = model {
                        let tint = arc_icons::tint_of(group.icon);
                        draws.push(arc_icons::Draw { icon, world, opacity: 1.0, glow: if card.lit { 1.0 } else { 0.0 }, alpha: 1.0, tint });
                        continue;
                    }
                    let ring = if card.lit { sign::Ring::Glow(sign::GLOW_STEPS) } else { sign::Ring::None };
                    let look = sign::Look::ArcIcon { icon: Some(group.icon), fade: 100, ring, home: false };
                    (i, on_face(String::new(), card, card.height / sign::ARC_ICON_SHARE, look))
                }
                Part::Name(i) => {
                    let Some(group) = open.groups.get(i) else { continue };
                    (NAMES + i, on_face(group.label.clone(), card, card.height, sign::Look::Label { right: false }))
                }
                Part::Item(i) => {
                    let Some(entry) = open.items.get(i) else { continue };
                    if entry.is_bar() {
                        // The rollback bar: a thin line across the row's place, and its circle at
                        // its right end, or under the pointer while the hand is on it, following
                        // the pointer's sway along it.
                        let lit = card.lit || open.drag.is_some();
                        let half = card.height * layout::ROW_ASPECT * 0.5;
                        let dot = card.height * DOT_SHARE;
                        let along = match open.menu.pointer().filter(|_| lit) {
                            Some(p) => [0, 1, 2].map(|k| (p[k] - card.at[k]) * right[k]).iter().sum::<f64>(),
                            None => half,
                        }
                        .clamp(-half + dot * 0.5, half - dot * 0.5);
                        let toward = frame.axes[2];
                        let at = [0, 1, 2].map(|k| card.at[k] + right[k] * along + toward[k] * 0.002);
                        if let Some(place) = out.get_mut(first + DOT) {
                            *place = Some(Board { at, ..on_face(String::new(), card, dot, sign::Look::RollbackDot { lit }) });
                        }
                        (ROWS + i % ROW_SLOTS, on_face(String::new(), card, card.height, sign::Look::RollbackBar { lit }))
                    } else {
                        let state =
                            open.states.iter().find(|(item, _)| *item == i).map_or(State { visible: None, selected: false }, |(_, state)| *state);
                        let hidden = state.visible == Some(false);
                        // Past the rollback bar (where the list has one): rolled back, or so while
                        // the bar is dragged.
                        let rolled = open.bar().is_some_and(|bar| i > bar);
                        let dim = (entry.dim && !entry.rolled) || rolled;
                        let look = sign::Look::BrowserRow {
                            icon: Some(entry.icon),
                            eye: state.visible,
                            lit: card.lit,
                            picked: state.selected,
                            fade: fade(dim || (hidden && !card.lit), card.faded),
                        };
                        (ROWS + i % ROW_SLOTS, on_face(entry.label.clone(), card, card.height, look))
                    }
                }
                Part::More { up } => (MORE + usize::from(!up), on_face(String::new(), card, card.height, sign::Look::BrowserMore { up })),
                Part::Action(k) => {
                    let Some(column) = open.columns.get(k) else { continue };
                    if card.lit {
                        pressed = Some(card);
                    }
                    // The row's own button in this column of the table, or an empty place: the
                    // column's icon on a faint tile, lit all the same while the hand is on it.
                    let look = match open.cell(k) {
                        Some(action) => sign::Look::BrowserAction { icon: action.icon, lit: card.lit },
                        None => sign::Look::BrowserSpot { icon: column.icon, lit: card.lit, fade: empty_fade() },
                    };
                    (ACTIONS + k, on_face(String::new(), card, card.height, look))
                }
                // An empty place has no name.
                Part::ActionName(k) => {
                    let Some(action) = open.cell(k) else { continue };
                    (ACTION_NAME, on_face(action.label.clone(), card, card.height, sign::Look::Sign))
                }
            };
            if let Some(place) = out.get_mut(first + slot) {
                *place = Some(board);
            }
        }
        // The Delete's question, under the button that asked.
        if let (Some(question), Some(button), Some(place)) = (&self.question, pressed, out.get_mut(first + QUESTION)) {
            let at = [0, 1, 2].map(|k| button.at[k] - up[k] * layout::ROW_PITCH * 1.2);
            *place = Some(Board { at, ..on_face(question.clone(), button, solidcraft_vr::tune!(QUESTION_HEIGHT), sign::Look::Sign) });
        }
        draws
    }

    /// The menu for `vr.state`: whether it is open, the column the hand is in, the group, the item
    /// and the button it is on (`focus`: on a row's buttons, the other rows faded), the list's
    /// scroll and the rows shown, how far the hand has gone toward closing the menu, and where
    /// the menu stands (to aim a scripted hand at: `anchor` with its `right` and `up`, the hand
    /// `across` and `up` of it; `thresholds`: how far right the list and the buttons open, how
    /// far the hand goes for the next button, row and group, and how far left the menu closes).
    pub(crate) fn json(&self) -> Value {
        let Some(open) = &self.open else {
            return json!({"open": false, "opens_on": FIRST.name()});
        };
        let menu = &open.menu;
        let state_of = |i: usize| open.states.iter().find(|(item, _)| *item == i).map(|(_, state)| *state);
        let rows: Vec<usize> = open.cards.iter().filter_map(|c| if let Part::Item(i) = c.part { Some(i) } else { None }).collect();
        json!({
            "open": true,
            "column": menu.column().name(),
            "categories": open.groups.iter().map(|g| json!({"kind": g.kind.name(), "label": g.label, "icon": g.icon, "count": g.count})).collect::<Vec<_>>(),
            "category": open.group().map(|g| json!({"index": menu.category(), "kind": g.kind.name(), "label": g.label})),
            "items": if menu.column() == Column::Categories { 0 } else { open.items.len() },
            "item": open.item().map(|e| {
                let state = state_of(menu.item());
                json!({"index": menu.item(), "key": e.key, "label": e.label, "icon": e.icon, "visible": state.and_then(|s| s.visible), "selected": state.map(|s| s.selected)})
            }),
            // The table's columns (the same for every row of the list), and the place the hand is
            // on: the row's own button there, or `empty` where it has none (A does nothing).
            "actions": if menu.column() == Column::Actions { open.columns.iter().map(|c| c.id).collect::<Vec<_>>() } else { Vec::new() },
            "action": (menu.column() == Column::Actions).then(|| open.columns.get(menu.action())).flatten().map(|column| match open.action() {
                Some(a) => json!({"index": menu.action(), "id": a.id(), "label": a.label, "icon": a.icon, "closes": a.closes, "empty": false}),
                None => json!({"index": menu.action(), "id": column.id, "icon": column.icon, "empty": true}),
            }),
            "focus": menu.column() == Column::Actions,
            "scroll": menu.scroll(),
            "rows": rows,
            "more": menu.more(open.items.len()),
            "question": self.question,
            // The Features list's rollback bar: its row (the features above it are in), whether
            // the hand is on it, and while it is dragged the row it was picked up at.
            "rollback": open.bar().map(|bar| json!({
                "place": bar,
                "on": open.on_bar(),
                "dragging": open.drag.is_some(),
                "from": open.drag,
                "preview": open.drag.map(|_| bar),
            })),
            "closing": menu.closing(),
            // Which buttons are the menu's: the left X shows and hides it, the right A accepts
            // what the left hand is on, the right B closes it.
            "history": self.history.is_some(), "buttons": {"toggle": "left_x", "history": "left_stick_click","accept": "right_a", "close": "right_b", "drag": ["left_trigger", "right_a"]},
            "pointer": menu.pointer(),
            "anchor": menu.frame().origin,
            "right": menu.frame().axes[0],
            "up": menu.frame().axes[1],
            "hand": {"across": menu.hand()[0], "up": menu.hand()[1]},
            "thresholds": {
                "items": layout::ITEMS_AT,
                "actions": layout::ACTIONS_AT,
                "action": layout::ACTION_STEP,
                "row": layout::reach(layout::ROW_PITCH),
                "category": layout::reach(layout::CATEGORY_PITCH),
                "close": layout::CLOSE_AT,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_engine::Sel;
    use solidcraft_ui_egui::scenario::Harness;
    use solidcraft_xr::view::Pose;

    /// A head 1.6 m up at the room's middle, looking down −Z, and where the left hand is when
    /// the menu opens: straight in front of it and lower, so a controller pointing down −Z
    /// (as the rig's does, unless it is turned) points straight away from the head.
    const HEAD: [f64; 3] = [0.0, 1.6, 0.0];
    const START: [f64; 3] = [0.0, 1.2, -0.4];

    /// One headset frame's length (seconds).
    const FRAME: f64 = 0.011;

    /// How far the hand goes for the next group, the next row, and a row's next button (metres).
    const GROUP: f64 = layout::reach(layout::CATEGORY_PITCH);
    const ROW: f64 = layout::reach(layout::ROW_PITCH);
    const BUTTON: f64 = layout::ACTION_STEP;

    /// Right of where the menu opened: in the list, and on a row's buttons.
    const IN_LIST: f64 = layout::ITEMS_AT + 0.01;
    const IN_ACTIONS: f64 = layout::ACTIONS_AT + 0.01;

    /// A design, the menu, and the hands driving it frame by frame.
    struct Rig {
        h: Harness,
        menu: BrowserMenu,
        /// Where the left hand is in the room, and how its controller is turned from pointing
        /// down −Z: to the left and up (radians).
        at: [f64; 3],
        turned: [f64; 2],
        /// The hands as the rest of the frame read them last ([`BrowserMenu::take`]).
        read: [HandInput; 2],
    }

    /// What is pressed in a frame: the left X, the right A and B, the left grip.
    #[derive(Clone, Copy, Default)]
    struct Pressed {
        x: bool,
        a: bool,
        b: bool,
        grip: bool,
    }

    const X: Pressed = Pressed { x: true, a: false, b: false, grip: false };
    const A: Pressed = Pressed { x: false, a: true, b: false, grip: false };
    const B: Pressed = Pressed { x: false, a: false, b: true, grip: false };
    const NOTHING: Pressed = Pressed { x: false, a: false, b: false, grip: false };

    /// A controller at `at` pointing down −Z turned `yaw` radians to the left, then `pitch` up.
    fn aim(at: [f64; 3], [yaw, pitch]: [f64; 2]) -> Pose {
        let (sy, cy) = (yaw * 0.5).sin_cos();
        let (sp, cp) = (pitch * 0.5).sin_cos();
        // The turn about up after the turn about the controller's right.
        Pose { position: at, orientation: [cy * sp, sy * cp, -sy * sp, cy * cp] }
    }

    impl Rig {
        /// A design with `bodies` boxes named `Body 1`… side by side.
        fn new(bodies: usize) -> Rig {
            let mut h = Harness::new();
            for k in 0..bodies {
                let name = format!("Body {}", k + 1);
                h.app
                    .run(
                        "solid.box",
                        json!({"length": 5, "width": 5, "height": 5, "corner": [10 * k, 0, 0], "operation": "new_body", "body_name": name}),
                    )
                    .unwrap();
            }
            h.settle();
            Rig { h, menu: BrowserMenu::default(), at: START, turned: [0.0; 2], read: [HandInput::NONE; 2] }
        }

        /// One frame with `pressed` held.
        fn frame(&mut self, pressed: Pressed) -> Felt {
            let left = HandInput { aim: Some(aim(self.at, self.turned)), primary: pressed.x, trigger: 1.0, stick: [0.7, -0.7], ..HandInput::NONE };
            let right = HandInput { primary: pressed.a, secondary: pressed.b, ..HandInput::NONE };
            self.read = self.menu.take([left, right], false);
            self.menu.step(&mut self.h.app, Step { hands: &self.read, head: Some(HEAD), back: None, holding: pressed.grip, dt: FRAME })
        }

        /// A press of `pressed` and its letting go: two frames. What the two asked of the hands.
        fn tap(&mut self, pressed: Pressed) -> [Felt; 2] {
            [self.frame(pressed), self.frame(NOTHING)]
        }

        /// The open menu's layout.
        fn layout(&self) -> &Menu {
            &self.menu.open.as_ref().expect("the menu is open").menu
        }

        /// The hand put `across` right and `up` up of where the menu opened: the next frame sees
        /// it there.
        fn put(&mut self, across: f64, up: f64) {
            self.at = self.layout().frame().point(across, up, layout::AHEAD);
        }

        /// The hand moved to `across` right and `up` up of where the menu opened, and frames
        /// enough for the columns to have slid and the list to have scrolled.
        fn reach(&mut self, across: f64, up: f64) {
            self.put(across, up);
            self.settle();
        }

        /// Frames enough for everything to have come to rest.
        fn settle(&mut self) {
            for _ in 0..90 {
                self.frame(NOTHING);
            }
        }

        /// The hand moved `right` and `up` from where it points on the menu.
        fn by(&mut self, right: f64, up: f64) {
            let [across, height] = self.layout().hand();
            self.reach(across + right, height + up);
        }

        /// The hand moved right or left to `across` of where the menu opened, at its height.
        fn across(&mut self, across: f64) {
            let [_, up] = self.layout().hand();
            self.reach(across, up);
        }

        /// The hand moved up or down the groups to the one of `kind`.
        fn go_to_group(&mut self, kind: &str) {
            let state = self.state();
            let groups = state["categories"].as_array().expect("the groups");
            let to = groups.iter().position(|c| c["kind"] == kind).unwrap_or_else(|| panic!("no {kind} in {state}"));
            let on = state["category"]["index"].as_u64().expect("a group") as f64;
            self.by(0.0, (on - to as f64) * GROUP);
            assert_eq!(self.state()["category"]["kind"], kind);
        }

        /// The hand, on a row's buttons, moved right or left to the column of the button `id`.
        fn go_to_action(&mut self, id: &str) {
            let state = self.state();
            let buttons = state["actions"].as_array().expect("the buttons");
            let to = buttons.iter().position(|a| a == id).unwrap_or_else(|| panic!("no {id} in {state}"));
            let on = state["action"]["index"].as_u64().expect("a button") as f64;
            self.by((to as f64 - on) * BUTTON, 0.0);
            assert_eq!(self.state()["action"]["id"], id);
        }

        fn state(&self) -> Value {
            self.menu.json()
        }

        /// The menu opened with a tap of the left X, on the features.
        fn opened(bodies: usize) -> Rig {
            let mut rig = Rig::new(bodies);
            rig.tap(X);
            assert_eq!((rig.state()["open"].clone(), rig.state()["category"]["kind"].clone()), (json!(true), json!("features")));
            rig
        }

        /// The menu opened, the hand in the list of the bodies on `Body 1`.
        fn in_bodies(bodies: usize) -> Rig {
            let mut rig = Rig::opened(bodies);
            rig.go_to_group("bodies");
            rig.across(IN_LIST);
            assert_eq!((rig.state()["column"].clone(), rig.state()["item"]["label"].clone()), (json!("items"), json!("Body 1")));
            rig
        }

        /// The menu's signs this frame, and its 3D icons with `models`.
        fn boards(&self, models: Option<&arc_icons::Loaded>) -> (Vec<Option<Board>>, Vec<arc_icons::Draw>) {
            let mut out: Vec<Option<Board>> = vec![None; SLOTS + 3];
            let draws = self.menu.boards(&mut out, 3, models, arc_icons::MAX_SHOWN);
            assert!(out[..3].iter().all(Option::is_none), "nothing before its first sign");
            (out.split_off(3), draws)
        }
    }

    /// The left Y closes the open Browser menu and is read let go by the rest (no Accept behind
    /// it) until let go; X opens the menu again after it, each time.
    #[test]
    fn the_left_y_closes_the_browser_menu_and_x_opens_it_again() {
        let mut rig = Rig::new(3);
        let frame = |rig: &mut Rig, x: bool, y: bool| {
            let left = HandInput { aim: Some(aim(rig.at, rig.turned)), primary: x, secondary: y, ..HandInput::NONE };
            rig.read = rig.menu.take([left, HandInput::NONE], false);
            rig.menu.step(&mut rig.h.app, Step { hands: &rig.read, head: Some(HEAD), back: None, holding: false, dt: FRAME });
        };
        for round in 0..3 {
            frame(&mut rig, true, false);
            frame(&mut rig, false, false);
            assert!(rig.menu.open.is_some(), "round {round}: X opens it");
            for _ in 0..10 {
                frame(&mut rig, false, false);
            }
            frame(&mut rig, false, true);
            assert!(rig.menu.open.is_none(), "round {round}: Y closes it");
            assert!(!rig.read[HAND].secondary, "round {round}: the press is the menu's");
            for _ in 0..5 {
                frame(&mut rig, false, true);
                assert!(!rig.read[HAND].secondary && rig.menu.open.is_none(), "round {round}: held, still the menu's, nothing opens");
            }
            frame(&mut rig, false, false);
            frame(&mut rig, false, true);
            assert!(rig.read[HAND].secondary && rig.menu.open.is_none(), "round {round}: with the menu shut Y is the rest's again");
            frame(&mut rig, false, false);
        }
    }

    /// The History list (the left stick's click) opens again after each way it closes: the click,
    /// the left Y, the right B, the hand moved far left or right, X to the Browser menu and the
    /// click back; with and without a history; after a jump with A or the trigger, a long press
    /// and a held stick; and with X something else's on the frame it closed.
    #[test]
    fn the_history_list_opens_again_after_every_close() {
        #[derive(Clone, Copy, Default)]
        struct In {
            click: bool,
            x: bool,
            y: bool,
            a: bool,
            b: bool,
            trigger: f32,
            left_trigger: f32,
            stick: [f32; 2],
            x_else: bool,
        }
        fn frame(rig: &mut Rig, i: In) {
            rig.menu.click_opens(true);
            let left = HandInput {
                aim: Some(aim(rig.at, rig.turned)),
                primary: i.x,
                secondary: i.y,
                trigger: i.left_trigger,
                stick: i.stick,
                stick_click: i.click,
                ..HandInput::NONE
            };
            let right = HandInput { primary: i.a, secondary: i.b, trigger: i.trigger, ..HandInput::NONE };
            rig.read = rig.menu.take([left, right], i.x_else);
            rig.menu.step(&mut rig.h.app, Step { hands: &rig.read, head: Some(HEAD), back: None, holding: false, dt: FRAME });
        }
        fn tap(rig: &mut Rig, i: In) {
            frame(rig, i);
            frame(rig, In { x_else: i.x_else, ..In::default() });
        }
        let click = In { click: true, ..In::default() };
        let open = |rig: &Rig| rig.menu.history.is_some();
        // A design with steps (three boxes), and one with none.
        for bodies in [3, 0] {
            type Route = (&'static str, fn(&mut Rig));
            let routes: [Route; 6] = [
                ("click", |rig| tap(rig, In { click: true, ..In::default() })),
                ("left Y", |rig| tap(rig, In { y: true, ..In::default() })),
                ("right B", |rig| tap(rig, In { b: true, ..In::default() })),
                ("far left", |rig| {
                    let start = rig.at;
                    let right = rig.menu.history.as_ref().map(|h| h.menu.frame().axes[0]).unwrap_or([1.0, 0.0, 0.0]);
                    for k in 1..=40 {
                        rig.at = [0, 1, 2].map(|c| start[c] - right[c] * 0.005 * f64::from(k));
                        frame(rig, In::default());
                    }
                    rig.at = start;
                    frame(rig, In::default());
                }),
                ("far right", |rig| {
                    let start = rig.at;
                    let right = rig.menu.history.as_ref().map(|h| h.menu.frame().axes[0]).unwrap_or([1.0, 0.0, 0.0]);
                    for k in 1..=40 {
                        rig.at = [0, 1, 2].map(|c| start[c] + right[c] * 0.005 * f64::from(k));
                        frame(rig, In::default());
                    }
                    rig.at = start;
                    frame(rig, In::default());
                }),
                ("X in the list (no Browser menu), then the click", |rig| {
                    tap(rig, In { x: true, ..In::default() });
                    assert!(rig.menu.open.is_none() && rig.menu.history.is_some(), "X: still the History list");
                    tap(rig, In { click: true, ..In::default() });
                }),
            ];
            type Before = (&'static str, fn(&mut Rig));
            let befores: [Before; 9] = [
                ("nothing", |_| {}),
                ("a jump with A", |rig| tap(rig, In { a: true, ..In::default() })),
                ("a jump with X", |rig| tap(rig, In { x: true, ..In::default() })),
                ("a jump with the left trigger", |rig| tap(rig, In { left_trigger: 1.0, ..In::default() })),
                ("the right trigger", |rig| tap(rig, In { trigger: 1.0, ..In::default() })),
                ("a long press of X", |rig| {
                    for _ in 0..90 {
                        frame(rig, In { x: true, ..In::default() });
                    }
                    frame(rig, In::default());
                }),
                ("a long press", |rig| {
                    for _ in 0..90 {
                        frame(rig, In { a: true, ..In::default() });
                    }
                    frame(rig, In::default());
                }),
                ("a held stick", |rig| {
                    for _ in 0..60 {
                        frame(rig, In { stick: [-1.0, 0.0], ..In::default() });
                    }
                    frame(rig, In::default());
                }),
                ("X something else's while open", |rig| frame(rig, In { x_else: true, ..In::default() })),
            ];
            for (route, close) in routes {
                for (before, prepare) in befores {
                    let mut rig = Rig::new(bodies);
                    for round in 0..3 {
                        tap(&mut rig, click);
                        assert!(open(&rig), "{bodies} bodies, round {round}, {route} after {before}: the click opens it");
                        prepare(&mut rig);
                        for _ in 0..20 {
                            frame(&mut rig, In::default());
                        }
                        assert!(open(&rig), "{bodies} bodies, round {round}, {route} after {before}: still open before closing");
                        close(&mut rig);
                        for _ in 0..5 {
                            frame(&mut rig, In::default());
                        }
                        assert!(
                            !open(&rig) && rig.menu.open.is_none(),
                            "{bodies} bodies, round {round}, {route} after {before}: closed (History {}, Browser {}, click_was {})",
                            open(&rig),
                            rig.menu.open.is_some(),
                            rig.menu.click_was
                        );
                    }
                }
            }
        }
        // What each press does in the list: the left X and the left trigger go to the row the hand
        // is on as the right A does, and held long to the newest step; the right trigger does
        // nothing.
        let mut rig = Rig::new(3);
        let steps = |rig: &Rig| (rig.h.app.session.undo.len(), rig.h.app.session.redo.len());
        let settle = |rig: &mut Rig| {
            for _ in 0..20 {
                frame(rig, In::default());
                rig.h.settle();
            }
        };
        tap(&mut rig, click);
        assert!(open(&rig));
        let (done, _) = steps(&rig);
        assert!(done >= 2, "a history to go through: {done} steps");
        let start = rig.at;
        let to_row = |rig: &mut Rig, rows: f64| {
            rig.at = [start[0], start[1] - ROW * rows, start[2]];
            for _ in 0..30 {
                frame(rig, In::default());
            }
        };
        // The hand one row down: the step before the newest.
        to_row(&mut rig, 1.2);
        assert_eq!(rig.menu.history.as_ref().map(|h| h.menu.item()), Some(1), "on the step before the newest");
        tap(&mut rig, In { trigger: 1.0, ..In::default() });
        settle(&mut rig);
        assert_eq!(steps(&rig), (done, 0), "the right trigger does nothing");
        tap(&mut rig, In { x: true, ..In::default() });
        settle(&mut rig);
        assert_eq!(steps(&rig), (done - 1, 1), "X: back to that step (the newest undone)");
        // The row above the line (the step undone): the left trigger redoes it.
        to_row(&mut rig, 0.0);
        assert_eq!(rig.menu.history.as_ref().map(|h| h.menu.item()), Some(0));
        tap(&mut rig, In { left_trigger: 1.0, ..In::default() });
        settle(&mut rig);
        assert_eq!(steps(&rig), (done, 0), "the left trigger: on to it");
        // X held long: to the newest step from two back.
        to_row(&mut rig, 2.2);
        tap(&mut rig, In { a: true, ..In::default() });
        settle(&mut rig);
        assert_eq!(steps(&rig), (done - 2, 2), "A: two back");
        for _ in 0..90 {
            frame(&mut rig, In { x: true, ..In::default() });
        }
        frame(&mut rig, In::default());
        settle(&mut rig);
        assert_eq!(steps(&rig), (done, 0), "X held long: everything redone");
        assert!(open(&rig), "the list stays open throughout");
    }

    /// The left X shows the menu at the hand as it goes down, and the next press hides it as it
    /// goes down; held, a press does nothing more, however long, and the rest of the frame reads
    /// that press let go. Where X is something else's the press shows nothing and is left as it
    /// is. The menu buttons show nothing.
    #[test]
    fn the_left_x_shows_and_hides_the_menu() {
        let mut rig = Rig::new(2);
        assert_eq!(rig.state(), json!({"open": false, "opens_on": "features"}));
        let down = rig.frame(X);
        assert_eq!(down.pulses, [Some(tool_arc::OPEN_PULSE), None], "felt as it opens, at the press");
        assert!(!rig.read[HAND].primary, "the press that showed it is read let go by the rest");
        let state = rig.state();
        assert_eq!(
            (state["open"].clone(), state["column"].clone(), state["category"]["kind"].clone()),
            (json!(true), json!("categories"), json!("features"))
        );
        assert_eq!(state["buttons"], json!({"toggle": "left_x", "accept": "right_a", "close": "right_b"}));
        let kinds: Vec<&str> = state["categories"].as_array().unwrap().iter().filter_map(|c| c["kind"].as_str()).collect();
        assert_eq!(kinds, ["origin", "bodies", "features"], "the Browser's groups, in its order");
        // Anchored where the hand was, upright, facing the head.
        let anchor: Vec<f64> = state["anchor"].as_array().unwrap().iter().filter_map(Value::as_f64).collect();
        assert!((anchor[1] - START[1]).abs() < 1e-9 && anchor[2] < START[2], "level with the hand, past it: {anchor:?}");
        assert!(rig.menu.holds(HAND) && !rig.menu.holds(OTHER));
        // Held on, and let go: it stays open, and nothing more is felt.
        for _ in 0..60 {
            assert_eq!(rig.frame(X), Felt::default());
            assert!(!rig.read[HAND].primary);
        }
        assert_eq!(rig.frame(NOTHING), Felt::default());
        assert_eq!(rig.state()["open"], true, "held long, it is still the press that showed it");
        // It stays where it opened as the hand moves, and the next press hides it as it goes
        // down; held on, that press shows nothing again.
        rig.reach(0.0, -0.02);
        assert_eq!(rig.state()["anchor"], state["anchor"]);
        let down = rig.frame(X);
        assert_eq!((rig.state()["open"].clone(), down.pulses), (json!(false), [Some(Pulse::TICK), None]));
        assert!(!rig.menu.holds(HAND));
        for _ in 0..60 {
            rig.frame(X);
            assert_eq!(rig.state()["open"], false);
        }
        rig.frame(NOTHING);
        assert_eq!(rig.state()["open"], false);
        // Pressed again: shown again at the press.
        rig.frame(X);
        assert_eq!(rig.state()["open"], true);
        rig.frame(NOTHING);
        rig.frame(X);
        assert_eq!(rig.state()["open"], false, "pressed again: hidden");
        rig.frame(NOTHING);
        // The menu buttons show nothing: the left one only arranges the tool arc.
        let menus = [HandInput { menu: true, ..HandInput::NONE }; 2];
        rig.menu.take(menus, false);
        assert!(!rig.menu.toggle);
        rig.menu.take([HandInput::NONE; 2], false);
        // X that is something else's now (the next drawing tool, a Fillet turned into a Chamfer,
        // the tool arc being arranged) shows nothing, and is left for that to read.
        let x = [HandInput { primary: true, ..HandInput::NONE }, HandInput::NONE];
        let read = rig.menu.take(x, true);
        assert!(!rig.menu.toggle && read[HAND].primary);
        let read = rig.menu.take(x, false);
        assert!(!rig.menu.toggle && read[HAND].primary, "still that press");
        rig.menu.take([HandInput::NONE; 2], false);
        let read = rig.menu.take(x, false);
        assert!(rig.menu.toggle && !read[HAND].primary, "a new press is the menu's again");
    }

    /// The menu opens on the features every time, whichever group it was closed on, the features
    /// on the controller's ray; in a design without features, on the nearest group it has.
    #[test]
    fn the_menu_opens_on_the_features_on_the_controllers_ray() {
        let mut rig = Rig::opened(2);
        rig.go_to_group("bodies");
        rig.tap(B);
        assert_eq!(rig.state(), json!({"open": false, "opens_on": "features"}));
        rig.tap(X);
        assert_eq!(rig.state()["category"]["kind"], "features", "not where it was left");
        // The features level with the hand of a controller pointing level, the other groups above.
        let features = rig.state()["category"]["index"].as_u64().unwrap() as usize;
        let cards = rig.layout().cards(3, 0, 0);
        let lit = cards.iter().find(|c| c.part == Part::Category(features)).expect("the features");
        assert!(lit.lit && (lit.at[1] - rig.at[1]).abs() < 1e-9, "level with the hand");
        rig.tap(X);
        // A controller turned 15° to the left and tilted 10° up as it opens: the features stand on
        // its ray, as far along it across the floor as the menu stands off, the menu facing the
        // head as ever; the hand points at them.
        rig.turned = [15.0_f64.to_radians(), 10.0_f64.to_radians()];
        rig.tap(X);
        let frame = *rig.layout().frame();
        let [_, _, back] = aim(rig.at, rig.turned).axes().expect("a pose");
        let (to, pointing) = ([0, 1, 2].map(|k| frame.origin[k] - rig.at[k]), back.map(|v| -v));
        let along: f64 = (0..3).map(|k| to[k] * pointing[k]).sum();
        assert!(along > 0.0 && (0..3).all(|k| (to[k] - pointing[k] * along).abs() < 1e-9), "on the ray: {to:?} along {pointing:?}");
        assert!((to[0].hypot(to[2]) - layout::AHEAD).abs() < 1e-9, "{to:?}");
        assert!((0..3).all(|k| (frame.axes[2][k] - [0.0, 0.0, 1.0][k]).abs() < 1e-9), "facing the head: {:?}", frame.axes[2]);
        assert!(rig.layout().hand().iter().all(|v| v.abs() < 1e-9) && rig.state()["category"]["kind"] == "features");
        // Which group that is.
        let group = |kind: Kind| Group { kind, label: String::new(), icon: kind.icon(), count: 1 };
        let on = |kinds: &[Kind]| opens_on(&kinds.iter().map(|kind| group(*kind)).collect::<Vec<_>>());
        assert_eq!(on(&Kind::ALL), 4);
        assert_eq!(on(&[Kind::Origin, Kind::Bodies, Kind::Features, Kind::Joints]), 2);
        assert_eq!(on(&[Kind::Origin, Kind::Bodies, Kind::Sketches]), 2, "no features: the sketches are nearest");
        assert_eq!(on(&[Kind::Origin, Kind::Construction, Kind::Joints]), 1, "as near on either side: the one before");
        assert_eq!(on(&[Kind::Origin, Kind::Bodies, Kind::Joints, Kind::Components]), 2);
        assert_eq!((on(&[Kind::Origin]), on(&[])), (0, 0));
        // An empty design has no features: the menu still opens, on what there is.
        let mut empty = Rig::new(0);
        empty.tap(X);
        let state = empty.state();
        assert_eq!(state["open"], true, "{state}");
        assert!(state["categories"].as_array().unwrap().iter().all(|c| c["kind"] != "features"), "{state}");
    }

    /// The hand's height picks the group, the column sliding the other way; moved right it opens
    /// that group's list, its first item level with the hand, and a little further it is on that
    /// row's buttons, the eye first, the next one each step right. Each change is felt. A row down
    /// on the buttons keeps the column; back left it steps back, then is on the plain row, then
    /// the groups. A hand holding the model picks nothing, and the menu rides with it.
    #[test]
    fn moving_right_opens_the_list_then_steps_through_the_rows_buttons() {
        let mut rig = Rig::opened(3);
        assert_eq!(rig.state()["items"], 0, "no list while the hand is on the groups");
        // A group's travel up: the bodies; back down: the features.
        rig.put(0.0, GROUP);
        assert_eq!(rig.frame(NOTHING).pulses, [Some(Pulse::TICK), None], "a tick as the group changes");
        assert_eq!(rig.state()["category"]["kind"], "bodies");
        rig.reach(0.0, 0.0);
        assert_eq!(rig.state()["category"]["kind"], "features");
        rig.reach(0.0, GROUP);
        // Right past the first threshold: the list.
        rig.put(IN_LIST, GROUP);
        assert_eq!(rig.frame(NOTHING).pulses, [Some(tool_arc::COLUMN_PULSE), None]);
        let state = rig.state();
        assert_eq!((state["column"].clone(), state["items"].clone(), state["item"]["label"].clone()), (json!("items"), json!(3), json!("Body 1")));
        assert_eq!(
            (state["item"]["visible"].clone(), state["item"]["selected"].clone(), state["focus"].clone()),
            (json!(true), json!(false), json!(false))
        );
        rig.by(0.0, -ROW);
        assert_eq!(rig.state()["item"]["label"], "Body 2", "a row's travel down");
        assert_eq!(rig.state()["category"]["kind"], "bodies", "the group is kept while the hand is in its list");
        assert_eq!(rig.h.app.viewport.hover_bodies, ["Body 2"], "and the item under the hand is lit in the design");
        // Further right: its buttons, the eye first.
        rig.across(IN_ACTIONS);
        let state = rig.state();
        assert_eq!(
            (state["column"].clone(), state["action"]["id"].clone(), state["action"]["icon"].clone(), state["focus"].clone()),
            (json!("actions"), json!("eye"), json!("eye"), json!(true))
        );
        assert_eq!(state["actions"], json!(["eye", "ui.isolate", "ui.delete"]));
        // A step right: the next button, with a tick; the item is kept.
        let [across, up] = rig.layout().hand();
        rig.put(across + BUTTON, up);
        assert_eq!(rig.frame(NOTHING).pulses, [Some(Pulse::TICK), None]);
        assert_eq!((rig.state()["action"]["id"].clone(), rig.state()["item"]["label"].clone()), (json!("ui.isolate"), json!("Body 2")));
        // A row down: the next item, the same column.
        rig.put(across + BUTTON, up - ROW);
        assert_eq!(rig.frame(NOTHING).pulses, [Some(Pulse::TICK), None]);
        let state = rig.state();
        assert_eq!(
            (state["column"].clone(), state["item"]["label"].clone(), state["action"]["id"].clone()),
            (json!("actions"), json!("Body 3"), json!("ui.isolate"))
        );
        assert_eq!(rig.h.app.viewport.hover_bodies, ["Body 3"]);
        // Back left: the button before, then the plain row, then the groups; what was lit goes out.
        rig.by(-BUTTON, 0.0);
        assert_eq!((rig.state()["column"].clone(), rig.state()["action"]["id"].clone()), (json!("actions"), json!("eye")));
        rig.by(-BUTTON, 0.0);
        let state = rig.state();
        assert_eq!(
            (state["column"].clone(), state["item"]["label"].clone(), state["focus"].clone()),
            (json!("items"), json!("Body 3"), json!(false))
        );
        assert!(state["action"].is_null() && state["actions"] == json!([]));
        rig.across(0.0);
        assert_eq!((rig.state()["column"].clone(), rig.state()["category"]["kind"].clone()), (json!("categories"), json!("bodies")));
        assert!(rig.h.app.viewport.hover_bodies.is_empty());
        // While the left grip holds the model the hand moves the model: the menu rides with the
        // hand, and what the hand is on stays, then and when the grip lets go.
        let before = (*rig.layout().frame(), rig.layout().hand());
        let moved = [0.3, 0.25, -0.1];
        rig.at = [0, 1, 2].map(|k| rig.at[k] + moved[k]);
        for pressed in [Pressed { grip: true, ..NOTHING }, Pressed { grip: true, ..NOTHING }, NOTHING, NOTHING] {
            assert_eq!(rig.frame(pressed), Felt::default());
            assert_eq!((rig.state()["column"].clone(), rig.state()["category"]["kind"].clone()), (json!("categories"), json!("bodies")));
        }
        let after = (*rig.layout().frame(), rig.layout().hand());
        assert!((0..3).all(|k| (after.0.origin[k] - before.0.origin[k] - moved[k]).abs() < 1e-9), "the menu went with the hand");
        assert!((after.1[0] - before.1[0]).abs() < 1e-9 && (after.1[1] - before.1[1]).abs() < 1e-9, "the hand is where it was on it");
    }

    /// The controller's turn and tilt point as its travel does: tilted down a row's worth with
    /// the hand still, the next row; turned right, onto the row's buttons.
    #[test]
    fn turning_and_tilting_the_controller_moves_through_the_menu() {
        let mut rig = Rig::in_bodies(3);
        let lever = layout::AHEAD;
        // The turn (to the left) and the tilt (up) that point `travel` further right, or up.
        let wobble = layout::WOBBLE_DEGREES.to_radians();
        let turn_for = |travel: f64| -((travel / (lever * layout::TURN_GAIN)).atan() + travel.signum() * wobble);
        let tilt_for = |travel: f64| (travel / (lever * layout::TILT_GAIN)).atan() + travel.signum() * wobble;
        let hand = rig.layout().hand();
        rig.turned = [0.0, tilt_for(-ROW)];
        assert_eq!(rig.frame(NOTHING).pulses, [Some(Pulse::TICK), None], "a tick for the row");
        assert_eq!(rig.state()["item"]["label"], "Body 2");
        let pointed = rig.layout().hand();
        assert!((pointed[0] - hand[0]).abs() < 1e-9 && (pointed[1] - hand[1] + ROW).abs() < 1e-9, "{pointed:?} from {hand:?}");
        rig.turned = [turn_for(IN_ACTIONS - hand[0]), tilt_for(-ROW)];
        assert_eq!(rig.frame(NOTHING).pulses, [Some(tool_arc::COLUMN_PULSE), None]);
        let state = rig.state();
        assert_eq!(
            (state["column"].clone(), state["item"]["label"].clone(), state["action"]["id"].clone()),
            (json!("actions"), json!("Body 2"), json!("eye"))
        );
        // Turned back, and the hand moved instead: the same place.
        rig.turned = [0.0; 2];
        rig.put(IN_ACTIONS, hand[1] - ROW);
        assert_eq!(rig.frame(NOTHING), Felt::default(), "the turn and the travel are one pointing");
        assert_eq!(rig.state()["action"]["id"], "eye");
    }

    /// The right A on a row's button presses it: on the eye it hides the item as its row's eye in
    /// the Browser does, the eye turning; the menu stays open, and A again shows it. Each is one
    /// step Undo takes back. The button is a small tile in the row, named above it.
    #[test]
    fn the_right_a_presses_the_button_the_hand_is_on() {
        let mut rig = Rig::in_bodies(2);
        rig.across(IN_ACTIONS);
        assert_eq!((rig.state()["item"]["label"].clone(), rig.state()["action"]["id"].clone()), (json!("Body 1"), json!("eye")));
        let steps = rig.h.app.session.undo.len();
        // The left X is not the accept any more: it would hide the menu. A is.
        let [felt, _] = rig.tap(A);
        assert_eq!(felt, Felt { pulses: [Some(tool_arc::ITEM_PULSE), None], said: Some(solidcraft_ui_text::tr("vr.did_hide").to_string()) });
        assert!(!rig.h.app.session.body_visible("Body 1") && rig.h.app.session.body_visible("Body 2"));
        assert_eq!(rig.h.app.session.undo.len(), steps + 1, "one undo step");
        let state = rig.state();
        assert_eq!((state["open"].clone(), state["column"].clone()), (json!(true), json!("actions")), "the menu stays open, to turn the next");
        assert_eq!((state["action"]["icon"].clone(), state["item"]["visible"].clone()), (json!("eye_off"), json!(false)), "the eye turned");
        // Its row shows the eye struck through, its tile too, named above it.
        let (boards, _) = rig.boards(None);
        let row = boards[ROWS].as_ref().expect("the first row");
        assert!(matches!(row.look, sign::Look::BrowserRow { eye: Some(false), lit: true, fade: 100, .. }), "{:?}", row.look);
        let eye = boards[ACTIONS].as_ref().expect("the eye");
        assert_eq!((eye.look, eye.text.as_str()), (sign::Look::BrowserAction { icon: "eye_off", lit: true }, ""));
        let name = boards[ACTION_NAME].as_ref().expect("its name");
        assert_eq!((name.text.as_str(), name.look), (state["action"]["label"].as_str().unwrap(), sign::Look::Sign));
        assert!(!name.text.is_empty() && name.at[1] > eye.at[1] + eye.height.unwrap() * 0.5, "above the tile");
        let [felt, _] = rig.tap(A);
        assert_eq!(felt.said.as_deref(), Some(solidcraft_ui_text::tr("vr.did_show")));
        assert!(rig.h.app.session.body_visible("Body 1"));
        assert_eq!(rig.state()["action"]["icon"], "eye");
        // Held, A does it once.
        rig.frame(A);
        rig.frame(A);
        rig.frame(A);
        assert!(!rig.h.app.session.body_visible("Body 1"));
        assert_eq!(rig.h.app.session.undo.len(), steps + 3);
        // A row down on the eye: the next item's eye, pressed the same way.
        rig.frame(NOTHING);
        rig.by(0.0, -ROW);
        assert_eq!((rig.state()["item"]["label"].clone(), rig.state()["action"]["id"].clone()), (json!("Body 2"), json!("eye")));
        rig.tap(A);
        assert!(!rig.h.app.session.body_visible("Body 2"));
        assert_eq!(rig.state()["open"], true);
    }

    /// The right A with the hand on an item of the list selects it in the design, as a click on
    /// its row in the Browser does: alone, in place of what was selected; the menu stays open and
    /// the row is marked. On a group A does nothing.
    #[test]
    fn the_right_a_on_an_item_selects_it() {
        let mut rig = Rig::opened(3);
        let [felt, _] = rig.tap(A);
        assert_eq!((felt, rig.h.app.session.selection.len()), (Felt::default(), 0), "on a group: nothing");
        rig.go_to_group("bodies");
        rig.across(IN_LIST);
        rig.by(0.0, -ROW);
        let [felt, _] = rig.tap(A);
        assert_eq!(felt.pulses, [Some(tool_arc::ITEM_PULSE), None]);
        assert!(felt.said.is_some_and(|said| said.contains("Body 2")));
        assert_eq!(rig.h.app.session.selection, vec![Sel::Body { name: "Body 2".into() }]);
        assert_eq!((rig.state()["open"].clone(), rig.state()["item"]["selected"].clone()), (json!(true), json!(true)));
        let (boards, _) = rig.boards(None);
        assert!(matches!(boards[ROWS + 1].as_ref().map(|b| b.look), Some(sign::Look::BrowserRow { picked: true, lit: true, .. })));
        rig.by(0.0, -ROW);
        rig.tap(A);
        assert_eq!(rig.h.app.session.selection, vec![Sel::Body { name: "Body 3".into() }], "in place of the one before");
    }

    /// A list of more than ten items shows ten around the hand's, and needs little travel: the
    /// list slides against the hand, so a row is less than half its height of travel, with a
    /// tick for each row and a mark where more rows are; no item ever has another's sign while
    /// both are shown.
    #[test]
    fn a_long_list_scrolls_with_little_travel() {
        let mut rig = Rig::in_bodies(14);
        let state = rig.state();
        assert_eq!(
            (state["items"].clone(), state["rows"].clone(), state["more"].clone()),
            (json!(14), json!([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]), json!([false, true]))
        );
        let (boards, _) = rig.boards(None);
        assert_eq!(boards[ROWS..MORE].iter().flatten().count(), layout::MAX_ROWS, "ten rows");
        assert!(boards[MORE].is_none() && boards[MORE + 1].is_some(), "more below only");
        // Nine rows' travel down: the tenth row, three more in sight past it.
        const { assert!(ROW < 0.5 * layout::ROW_PITCH, "less than half a row's height of travel a row") };
        rig.by(0.0, -9.0 * ROW);
        let state = rig.state();
        assert_eq!((state["item"]["label"].clone(), state["scroll"].clone()), (json!("Body 10"), json!(3.0)));
        assert_eq!((state["rows"].clone(), state["more"].clone()), (json!([3, 4, 5, 6, 7, 8, 9, 10, 11, 12]), json!([true, true])));
        // Row by row to the last: a tick each, the rows shown never sharing a sign.
        let [across, up] = rig.layout().hand();
        let mut ticks = 0;
        for frame in 0..160 {
            rig.put(across, up - f64::from(frame.min(4)) * ROW);
            ticks += usize::from(rig.frame(NOTHING).pulses[HAND] == Some(Pulse::TICK));
            let rows: Vec<u64> = rig.state()["rows"].as_array().unwrap().iter().filter_map(Value::as_u64).collect();
            let mut signs: Vec<u64> = rows.iter().map(|i| i % ROW_SLOTS as u64).collect();
            signs.sort_unstable();
            signs.dedup();
            assert!(rows.len() <= ROW_SLOTS && signs.len() == rows.len(), "{rows:?}");
            assert!(rows.contains(&rig.state()["item"]["index"].as_u64().unwrap()), "the hand's row is shown: {rows:?}");
        }
        let state = rig.state();
        assert_eq!(
            (state["scroll"].clone(), state["item"]["label"].clone(), state["more"].clone()),
            (json!(4.0), json!("Body 14"), json!([true, false]))
        );
        assert_eq!(state["rows"], json!([4, 5, 6, 7, 8, 9, 10, 11, 12, 13]));
        assert_eq!(ticks, 4, "a tick for each item passed");
        assert_eq!(rig.h.app.viewport.hover_bodies, ["Body 14"]);
        // Back up as far: the first row again, from the top.
        rig.by(0.0, 13.0 * ROW);
        assert_eq!((rig.state()["scroll"].clone(), rig.state()["item"]["label"].clone()), (json!(0.0), json!("Body 1")));
    }

    /// The hand moved left past the groups, and a little more, closes the menu, felt as B's close
    /// is; coming back from the list to the groups, and some way past them, closes nothing.
    #[test]
    fn moving_left_past_the_groups_and_a_little_more_closes_the_menu() {
        let mut rig = Rig::opened(2);
        rig.across(IN_LIST);
        assert_eq!(rig.state()["column"], "items");
        // Back on the groups, and on past them as far as nothing happens.
        rig.across(layout::ITEMS_AT - layout::COLUMN_BACK - 0.002);
        assert_eq!(
            (rig.state()["open"].clone(), rig.state()["column"].clone(), rig.state()["closing"].clone()),
            (json!(true), json!("categories"), json!(0.0))
        );
        rig.across(-layout::CLOSE_FROM + 0.001);
        assert_eq!((rig.state()["open"].clone(), rig.state()["closing"].clone()), (json!(true), json!(0.0)));
        // Further left the menu shrinks, still open and still the hand's.
        rig.across(-0.5 * (layout::CLOSE_FROM + layout::CLOSE_AT));
        assert_eq!(rig.state()["open"], true);
        assert!(rig.state()["closing"].as_f64().is_some_and(|closing| (closing - 0.5).abs() < 1e-6), "{}", rig.state()["closing"]);
        let (boards, _) = rig.boards(None);
        let icon = boards[0].as_ref().expect("a group's icon");
        let whole = layout::CATEGORY_SIZE / sign::ARC_ICON_SHARE;
        assert!(icon.height.is_some_and(|height| (height / whole - 0.5 * (1.0 + layout::CLOSE_SMALL)).abs() < 1e-6), "shrunk: {:?}", icon.height);
        // Back right: whole again. Left again and a little more: closed.
        rig.across(0.0);
        assert_eq!(rig.state()["closing"], 0.0);
        let up = rig.layout().hand()[1];
        rig.put(-layout::CLOSE_AT - 0.005, up);
        let felt = rig.frame(A);
        assert_eq!((rig.state()["open"].clone(), felt), (json!(false), Felt { pulses: [Some(Pulse::TICK), None], said: None }));
        assert!(!rig.menu.holds(HAND) && !rig.read[OTHER].primary, "the A held as it closed does nothing else");
        rig.frame(A);
        assert!(!rig.read[OTHER].primary);
        // It opens again where the hand now is, on the features.
        rig.frame(NOTHING);
        rig.tap(X);
        assert_eq!((rig.state()["open"].clone(), rig.state()["category"]["kind"].clone()), (json!(true), json!("features")));
        assert!(rig.layout().hand().iter().all(|v| v.abs() < 1e-9), "the hand is where it opened");
    }

    /// The right B closes the menu and does nothing else: the rest of the frame reads it let go
    /// until it is let go. While the menu is open the right A and the left trigger and stick are
    /// read let go too, A until it is let go after the menu closed; the left X (but for the press
    /// that shows or hides the menu), the menu button, the grip and Y are left.
    #[test]
    fn b_closes_the_menu_and_its_buttons_are_its_own() {
        let mut rig = Rig::opened(2);
        rig.frame(A);
        assert!(!rig.read[OTHER].primary && rig.read[HAND].trigger == 0.0 && rig.read[HAND].stick == [0.0; 2], "the menu's while it is open");
        assert!(rig.read[HAND].aim.is_some(), "the hand is still tracked for the rest");
        let felt = rig.frame(Pressed { a: true, b: true, ..NOTHING });
        assert_eq!((rig.state()["open"].clone(), felt.pulses), (json!(false), [None, Some(Pulse::TICK)]));
        assert!(!rig.read[OTHER].secondary, "B was the menu's");
        // Both still held with the menu closed: still read let go, so nothing goes back, is
        // confirmed, or opens a tool arc.
        rig.frame(Pressed { a: true, b: true, ..NOTHING });
        assert!(!rig.read[OTHER].secondary && !rig.read[OTHER].primary);
        assert_eq!(rig.read[HAND].trigger, 1.0, "the trigger and the stick are the rest's again");
        rig.frame(NOTHING);
        rig.frame(Pressed { a: true, b: true, ..NOTHING });
        assert!(rig.read[OTHER].secondary && rig.read[OTHER].primary, "let go and pressed again: as ever");
        assert_eq!(rig.state()["open"], false, "and neither opens the menu");
        // Taking the headset off closes it.
        rig.frame(NOTHING);
        rig.tap(X);
        assert_eq!(rig.state()["open"], true);
        rig.menu.let_go(&mut rig.h.app);
        assert_eq!(rig.state()["open"], false);
    }

    /// The cards are signs on the menu's face: a group's flat icon framed while lit, or its 3D
    /// icon outlined where the sculpted set has one (and then no sign), its name beside it while
    /// the list is shut; the rows the dialog's body with their icon and eye, the lit one bigger.
    /// The lit row's buttons are tiles in its row, the one the hand is on in front of the hand,
    /// and while the hand is on them every other row is faded.
    #[test]
    fn the_cards_are_signs_and_3d_icons_on_the_menus_face() {
        let mut rig = Rig::opened(2);
        rig.frame(NOTHING);
        let (boards, draws) = rig.boards(None);
        assert_eq!((boards.len(), draws.len()), (SLOTS, 0));
        let frame = *rig.layout().frame();
        // Origin, Bodies, Features (lit): flat icons and names, nothing else.
        assert_eq!(
            (boards[..NAMES].iter().flatten().count(), boards[NAMES..ROWS].iter().flatten().count(), boards[ROWS..].iter().flatten().count()),
            (3, 3, 0)
        );
        let icon = |i: usize| boards[i].as_ref().expect("a group's icon");
        let features = Kind::Features.icon();
        assert!(
            matches!(icon(2).look, sign::Look::ArcIcon { icon: Some(name), ring: sign::Ring::Glow(_), .. } if name == features),
            "{:?}",
            icon(2).look
        );
        assert!(matches!(icon(0).look, sign::Look::ArcIcon { icon: Some("origin"), ring: sign::Ring::None, .. }));
        assert!(icon(2).height > icon(0).height, "the lit one bigger");
        assert_eq!(icon(2).axes, Some([frame.axes[0], frame.axes[1]]), "standing on the menu's face");
        let name = boards[NAMES + 2].as_ref().expect("its name");
        assert!(!name.text.is_empty() && name.look == sign::Look::Label { right: false });
        // With the sculpted icons: the groups that have one are drawn in 3D and have no sign.
        let models = arc_icons::Loaded {
            vertices: Vec::new(),
            indices: Vec::new(),
            spans: Vec::new(),
            ids: [(features.to_string(), 7), ("origin".to_string(), 9)].into_iter().collect(),
            edges: Vec::new(),
        };
        let (boards, draws) = rig.boards(Some(&models));
        assert_eq!(draws.iter().map(|d| (d.icon, d.glow)).collect::<Vec<_>>(), [(9, 0.0), (7, 1.0)], "the lit one outlined");
        assert!(boards[0].is_none() && boards[1].is_some() && boards[2].is_none(), "only the group without a model keeps its flat icon");
        // With no room left for 3D icons this frame, every group keeps its flat icon.
        let mut out: Vec<Option<Board>> = vec![None; SLOTS];
        assert!(rig.menu.boards(&mut out, 0, Some(&models), 0).is_empty() && out[..NAMES].iter().flatten().count() == 3);
        // The list: rows on the dialog's body, the lit one bigger; the names folded away.
        rig.go_to_group("bodies");
        rig.across(IN_LIST);
        let (boards, _) = rig.boards(None);
        assert_eq!(boards[NAMES..ROWS].iter().flatten().count(), 0);
        let (first, second) = (boards[ROWS].as_ref().expect("a row"), boards[ROWS + 1].as_ref().expect("a row"));
        assert_eq!((first.text.as_str(), second.text.as_str()), ("Body 1", "Body 2"));
        let plain = sign::Look::BrowserRow { icon: Some("body"), eye: Some(true), lit: false, picked: false, fade: 100 };
        assert_eq!(first.look, sign::Look::BrowserRow { icon: Some("body"), eye: Some(true), lit: true, picked: false, fade: 100 });
        assert!(first.height > second.height && second.look == plain);
        assert_eq!(boards[ACTIONS..].iter().flatten().count(), 0, "no buttons while the hand is on the plain row");
        // On the row's buttons: three tiles in line in the row, the first where its eye is, the
        // one the hand is on lit, named, and in front of the hand; the other row faded.
        rig.across(IN_ACTIONS);
        let (boards, _) = rig.boards(None);
        let (first, second) = (boards[ROWS].as_ref().expect("a row"), boards[ROWS + 1].as_ref().expect("a row"));
        assert!(matches!(first.look, sign::Look::BrowserRow { lit: true, fade: 100, .. }), "the row in focus: {:?}", first.look);
        let faded = sign::Look::BrowserRow { icon: Some("body"), eye: Some(true), lit: false, picked: false, fade: UNFOCUSED };
        assert_eq!(second.look, faded, "the other row faded");
        let tiles: Vec<&Board> = boards[ACTIONS..ACTION_NAME].iter().flatten().collect();
        let looks: Vec<sign::Look> = tiles.iter().map(|tile| tile.look).collect();
        let tile = |icon: &'static str, lit: bool| sign::Look::BrowserAction { icon, lit };
        assert_eq!(looks, [tile("eye", true), tile("isolate", false), tile("delete", false)]);
        let across = |at: [f64; 3]| frame.across_up(at).expect("a place")[0];
        assert!(tiles.iter().all(|tile| (tile.at[1] - first.at[1]).abs() < 1e-9 && tile.text.is_empty()), "in the row");
        let right_edge = across(first.at) + first.height.unwrap() * layout::ROW_ASPECT * 0.5;
        assert!(across(tiles[0].at) < right_edge && across(tiles[0].at) > right_edge - first.height.unwrap(), "the first where the row's eye is");
        assert!((across(tiles[1].at) - across(tiles[0].at) - layout::ACTION_PITCH).abs() < 1e-9 && tiles[0].height > tiles[1].height);
        assert!((across(tiles[0].at) - across(rig.at) - layout::ACTION_ASIDE).abs() < 1e-6, "the menu slid to put it in front of the hand");
        assert!(boards[ACTION_NAME].as_ref().is_some_and(|name| !name.text.is_empty()) && boards[QUESTION].is_none());
        // The pointer ends on it.
        let pointer = rig.menu.pointer().expect("a pointer");
        assert!((0..3).all(|k| (pointer[k] - tiles[0].at[k]).abs() < 1e-6), "{pointer:?} on {:?}", tiles[0].at);
        // A hidden item's row is faint, and fainter still out of focus.
        assert_eq!((fade(false, false), fade(true, false), fade(false, true)), (100, DIM, UNFOCUSED));
        assert!(fade(true, true) < UNFOCUSED && UNFOCUSED < DIM);
    }

    /// The design with a sketch (`Base`), the extrude made from it (`Pad`) and an offset plane
    /// (`Shelf`), its menu shut.
    fn sketched() -> Rig {
        let mut rig = Rig::new(0);
        let app = &mut rig.h.app;
        app.run("sketch.create", json!({"plane": "XY", "name": "Base"})).unwrap();
        app.run("sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [20, 15]})).unwrap();
        app.run("sketch.finish", json!({})).unwrap();
        app.run("solid.extrude", json!({"sketch": "Base", "distance": 10, "name": "Pad"})).unwrap();
        app.run("construct.plane.offset", json!({"base": "XY", "offset": 20, "name": "Shelf"})).unwrap();
        rig.h.settle();
        rig
    }

    /// Delete from the menu leaves the menu open. Where other features would go with it, it asks
    /// under the button: B keeps everything, the right A again deletes; the hand leaving the
    /// Delete keeps everything too. A group whose last item went is gone, the hand back on the
    /// groups.
    #[test]
    fn delete_asks_in_the_menu_where_others_go_with_it_and_leaves_it_open() {
        let mut rig = sketched();
        rig.tap(X);
        // The construction plane: nothing depends on it. It goes; the menu stays, on the groups,
        // its group gone with its only item.
        rig.go_to_group("construction");
        rig.across(IN_LIST);
        rig.across(IN_ACTIONS);
        rig.go_to_action("ui.delete");
        rig.tap(A);
        rig.settle();
        assert!(rig.h.app.session.doc.find_feature("Shelf").is_none(), "deleted");
        let state = rig.state();
        assert_eq!((state["open"].clone(), state["column"].clone()), (json!(true), json!("categories")), "Delete leaves the menu open: {state}");
        assert!(state["categories"].as_array().unwrap().iter().all(|c| c["kind"] != "construction"), "{state}");
        // The sketch the Pad is made from: the Pad would go with it, so it asks.
        rig.across(0.0);
        rig.go_to_group("sketches");
        rig.across(IN_LIST);
        rig.across(IN_ACTIONS);
        rig.go_to_action("ui.delete");
        rig.tap(A);
        rig.frame(NOTHING);
        let question = rig.state()["question"].as_str().expect("it asks").to_string();
        assert!(question.contains("Pad"), "{question}");
        assert!(rig.h.app.session.doc.find_feature("Base").is_some() && rig.state()["open"] == true, "nothing deleted yet");
        let (boards, _) = rig.boards(None);
        let asked = boards[QUESTION].as_ref().expect("the question");
        let delete = boards[ACTIONS..ACTION_NAME].iter().flatten().find(|tile| matches!(tile.look, sign::Look::BrowserAction { lit: true, .. }));
        assert_eq!(asked.text, question);
        assert!(delete.is_some_and(|tile| asked.at[1] < tile.at[1]), "under the button that asked");
        // B: kept, the menu still open.
        let [felt, _] = rig.tap(B);
        assert_eq!(felt.said.as_deref(), Some(solidcraft_ui_text::tr("vr.browser_menu_kept")));
        assert!(rig.state()["question"].is_null() && rig.state()["open"] == true && rig.h.app.menu.confirm.is_none());
        assert!(rig.h.app.session.doc.find_feature("Base").is_some());
        // Asked again, the hand moving off the Delete keeps everything too.
        rig.tap(A);
        rig.frame(NOTHING);
        assert!(rig.state()["question"].is_string());
        rig.by(-BUTTON, 0.0);
        assert_ne!(rig.state()["action"]["id"], "ui.delete");
        assert!(rig.state()["question"].is_null() && rig.h.app.menu.confirm.is_none() && rig.h.app.session.doc.find_feature("Base").is_some());
        // Asked once more and A again: deleted, with what it made; the menu is still open.
        rig.go_to_action("ui.delete");
        rig.tap(A);
        rig.frame(NOTHING);
        assert!(rig.state()["question"].is_string());
        rig.tap(A);
        rig.settle();
        assert!(rig.h.app.session.doc.find_feature("Base").is_none() && rig.h.app.session.doc.find_feature("Pad").is_none());
        assert!(rig.state()["open"] == true && rig.state()["question"].is_null());
    }

    /// After a Delete the menu is open on the same row and column: the item below moves up under
    /// the hand, or the hand is on the last row where the last one went, still on Delete, so the
    /// next A deletes the next.
    #[test]
    fn a_delete_leaves_the_hand_on_the_same_row_and_column() {
        let mut rig = Rig::new(0);
        for (k, name) in ["One", "Two", "Three"].into_iter().enumerate() {
            rig.h.app.run("construct.plane.offset", json!({"base": "XY", "offset": 10 * (k + 1), "name": name})).unwrap();
        }
        rig.h.settle();
        rig.tap(X);
        rig.go_to_group("construction");
        rig.across(IN_LIST);
        let labels = |rig: &Rig| -> Vec<String> { rig.menu.open.as_ref().expect("open").items.iter().map(|e| e.label.clone()).collect() };
        assert_eq!(labels(&rig), ["One", "Two", "Three"]);
        rig.by(0.0, -ROW);
        rig.across(IN_ACTIONS);
        rig.go_to_action("ui.delete");
        let column = rig.state()["action"]["index"].clone();
        let hand = rig.layout().hand();
        // The middle one: the last moves up under the hand.
        rig.tap(A);
        rig.settle();
        let state = rig.state();
        assert_eq!(labels(&rig), ["One", "Three"], "{state}");
        assert_eq!(
            (state["open"].clone(), state["column"].clone(), state["item"]["index"].clone(), state["item"]["label"].clone()),
            (json!(true), json!("actions"), json!(1), json!("Three")),
            "{state}"
        );
        assert_eq!((state["action"]["id"].clone(), state["action"]["index"].clone()), (json!("ui.delete"), column.clone()), "still on Delete");
        let now = rig.layout().hand();
        assert!((now[0] - hand[0]).abs() < 1e-9 && (now[1] - hand[1]).abs() < 1e-9, "the hand has not moved");
        // A again: that one too; the hand is on the last row left, still on Delete.
        rig.tap(A);
        rig.settle();
        let state = rig.state();
        assert_eq!(labels(&rig), ["One"]);
        assert_eq!(
            (state["item"]["label"].clone(), state["action"]["id"].clone(), state["column"].clone()),
            (json!("One"), json!("ui.delete"), json!("actions"))
        );
        // And the last: its group goes with it, the hand back on the groups, the menu open.
        rig.tap(A);
        rig.settle();
        let state = rig.state();
        assert_eq!((state["open"].clone(), state["column"].clone()), (json!(true), json!("categories")), "{state}");
        assert!(rig.h.app.session.doc.find_feature("One").is_none());
    }

    /// Every row of a list shows the same columns of buttons. Where a row has no button in a
    /// column its place is empty: a faint tile the hand steps onto as onto any other, with no
    /// name, on which A does nothing. Up and down the hand stays in its column.
    #[test]
    fn an_empty_place_is_stepped_onto_and_a_does_nothing_on_it() {
        let mut rig = sketched();
        rig.h
            .app
            .run("solid.box", json!({"length": 5, "width": 5, "height": 5, "corner": [40, 0, 0], "operation": "new_body", "body_name": "Block"}))
            .unwrap();
        rig.h.settle();
        rig.tap(X);
        // A group whose items do not all have the same buttons, and in it a row with an empty
        // place and a row that has that column's button.
        let found = Kind::ALL.iter().find_map(|kind| {
            let entries = bridge::entries(&mut rig.h.app, *kind);
            let columns = bridge::columns(&rig.h.app, &entries);
            let has = |entry: &Entry, column: &bridge::Column| bridge::actions(&rig.h.app, entry).iter().any(|a| a.id() == column.id);
            columns.iter().enumerate().find_map(|(k, column)| {
                let without = entries.iter().position(|entry| !has(entry, column))?;
                let with = entries.iter().position(|entry| has(entry, column))?;
                Some((*kind, columns.clone(), k, without, with))
            })
        });
        let (kind, columns, k, without, with) = found.expect("a group whose rows differ in their buttons");
        rig.go_to_group(kind.name());
        rig.across(IN_LIST);
        rig.by(0.0, -(without as f64) * ROW);
        assert_eq!(rig.state()["item"]["index"], without);
        rig.across(IN_ACTIONS);
        let ids: Vec<&str> = columns.iter().map(|column| column.id).collect();
        assert_eq!(rig.state()["actions"], json!(ids), "the table's columns, whichever row the hand is on");
        // Step by step to the empty place: none is skipped.
        for step in 1..=k {
            rig.by(BUTTON, 0.0);
            assert_eq!(rig.state()["action"]["index"], step, "{}", rig.state());
        }
        let state = rig.state();
        assert_eq!(
            (state["column"].clone(), state["action"]["id"].clone(), state["action"]["empty"].clone()),
            (json!("actions"), json!(columns[k].id), json!(true)),
            "{state}"
        );
        // A faint tile with the column's icon, lit as the hand's, with no name above it.
        let (boards, _) = rig.boards(None);
        let spot = boards[ACTIONS + k].as_ref().expect("its tile");
        assert_eq!(spot.look, sign::Look::BrowserSpot { icon: columns[k].icon, lit: true, fade: EMPTY });
        assert!(EMPTY < 100 && boards[ACTION_NAME].is_none());
        assert_eq!(boards[ACTIONS..ACTION_NAME].iter().flatten().count(), columns.len(), "a tile for every column");
        // A on it does nothing: nothing is felt, said, done or closed.
        let (steps, revision) = (rig.h.app.session.undo.len(), rig.h.app.session.revision);
        assert_eq!(rig.tap(A), [Felt::default(), Felt::default()]);
        assert_eq!((rig.h.app.session.undo.len(), rig.h.app.session.revision), (steps, revision));
        assert_eq!(rig.state()["action"], state["action"]);
        // To the row that has that button: the same column, its own button there.
        rig.by(0.0, (without as f64 - with as f64) * ROW);
        let state = rig.state();
        assert_eq!(
            (state["item"]["index"].clone(), state["action"]["index"].clone(), state["action"]["id"].clone(), state["action"]["empty"].clone()),
            (json!(with), json!(k), json!(columns[k].id), json!(false)),
            "{state}"
        );
        let (boards, _) = rig.boards(None);
        assert!(matches!(boards[ACTIONS + k].as_ref().map(|tile| tile.look), Some(sign::Look::BrowserAction { lit: true, .. })));
        assert!(boards[ACTION_NAME].is_some());
    }

    /// The design changing under the open menu (an undo with Y, a step on the desktop) is
    /// followed: the groups and the list are read again, the hand staying on its group.
    #[test]
    fn the_open_menu_follows_the_design() {
        let mut rig = Rig::in_bodies(2);
        assert_eq!(rig.state()["items"], 2);
        rig.h
            .app
            .run("solid.box", json!({"length": 5, "width": 5, "height": 5, "corner": [50, 0, 0], "operation": "new_body", "body_name": "Late"}))
            .unwrap();
        rig.frame(NOTHING);
        assert_eq!((rig.state()["items"].clone(), rig.state()["category"]["kind"].clone()), (json!(3), json!("bodies")));
        // The bodies all gone (undone): the hand is back on the groups, the group gone with them.
        for _ in 0..3 {
            rig.h.app.start("edit.undo");
            rig.h.settle();
        }
        assert!(rig.h.app.session.model.state().bodies.is_empty(), "every box undone: {} steps left", rig.h.app.session.undo.len());
        rig.frame(NOTHING);
        let state = rig.state();
        assert_eq!(state["column"], "categories", "{state}");
        assert!(state["categories"].as_array().unwrap().iter().all(|c| c["kind"] != "bodies"), "{state}");
        // Another design: the menu closes (the frame does it as the design changes).
        rig.menu.close(&mut rig.h.app);
        assert_eq!(rig.state()["open"], false);
    }
}
