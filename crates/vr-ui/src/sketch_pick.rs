//! The sketch pick list (docs/vr.md, "Opening a sketch"): with nothing open, the right trigger
//! pulled all the way on finished sketches lying over one another (`sketch_draw::SKETCH_ENTER_FULL`)
//! stands their names in one column at the right hand, the top one first. It is moved through as
//! the History list is (`solidcraft_vr::browser_menu::Menu::open_list`): the hand's height, the
//! controller's tilt, or the right stick up and down; the hand's ray is drawn bent to the row it
//! is on, and that sketch is lit in the design. Letting the trigger go opens the sketch of that
//! row for editing; the right B puts the list away with nothing opened.
//!
//! Here: the list between frames and its cards. The frame (`Vr::step`) opens it, reads the
//! trigger, the stick and B for it, and draws its cards in the Browser menu's own places, which
//! are free while it shows (neither the menu nor the History list is open then).

use serde_json::{Value, json};
use solidcraft_ui_egui::SolveApp;
use solidcraft_vr::browser_menu::{Card, Lists, Menu};

use crate::{Board, browser_menu};

/// How far the hand would have to go sideways to close the list (metres): further than a hand
/// goes. It closes by the trigger let go or by B alone.
const NEVER: f64 = 1.0e3;

/// The open list.
pub(crate) struct SketchPick {
    menu: Menu,
    /// The sketches, the top one under the laser first: each one's feature and its name.
    rows: Vec<(u64, String)>,
    cards: Vec<Card>,
}

/// The list's one column, as the menu asks for it.
struct Rows(usize);

impl Lists for Rows {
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

impl SketchPick {
    /// The list of `sketches` (features of the design; the ones it does not have are left out)
    /// opened at `hand`, the first level with it. `None` for fewer than two: there is nothing to
    /// choose between.
    pub(crate) fn open(
        app: &SolveApp,
        sketches: &[u64],
        hand: [f64; 3],
        pointing: Option<[f64; 3]>,
        head: [f64; 3],
        back: Option<[f64; 3]>,
    ) -> Option<SketchPick> {
        let rows: Vec<(u64, String)> = sketches.iter().filter_map(|id| Some((*id, app.session.doc.feature(*id)?.name.clone()))).collect();
        if rows.len() < 2 {
            return None;
        }
        let menu = Menu::open_list(hand, pointing, head, back, rows.len(), 0, [NEVER; 2])?;
        let mut pick = SketchPick { menu, rows, cards: Vec::new() };
        pick.lay(0.0);
        Some(pick)
    }

    /// One frame, `dt` seconds on: the hand at `hand` in the room (`None`: not tracked, the list
    /// stays as it is), pointing along `pointing`, the right stick pushed `stick_up` (up
    /// positive). Whether the hand came onto another row (a tick is felt).
    pub(crate) fn step(&mut self, hand: Option<[f64; 3]>, pointing: Option<[f64; 3]>, stick_up: f64, dt: f64) -> bool {
        self.menu.stick([0.0, stick_up], false);
        self.menu.aim(pointing);
        let moved = self.menu.update(hand.unwrap_or([f64::NAN; 3]), dt, &mut Rows(self.rows.len()));
        self.lay(dt);
        moved.place
    }

    /// This frame's cards, and the pointer's end among them.
    fn lay(&mut self, dt: f64) {
        self.cards = self.menu.cards(1, self.rows.len().max(1), 0);
        self.menu.point(&self.cards, dt);
    }

    /// The sketch of the row the hand is on.
    pub(crate) fn choice(&self) -> Option<u64> {
        let row = self.menu.item().min(self.rows.len().checked_sub(1)?);
        self.rows.get(row).map(|(id, _)| *id)
    }

    /// Where the hand points on the list, in the room: the frame draws its ray bent to there.
    pub(crate) fn pointer(&self) -> Option<[f64; 3]> {
        self.menu.pointer()
    }

    /// The list's cards into `out` from `first` on (the Browser menu's own places).
    pub(crate) fn boards(&self, out: &mut [Option<Board>], first: usize) {
        let labels: Vec<&str> = self.rows.iter().map(|(_, name)| name.as_str()).collect();
        browser_menu::list_boards(&self.menu, &self.cards, &labels, Some("sketch"), out, first);
    }

    /// The list for `vr.state`: its sketches' names, the top one first, and the row the hand is on.
    pub(crate) fn json(&self) -> Value {
        json!({
            "rows": self.rows.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(),
            "on": self.menu.item().min(self.rows.len().saturating_sub(1)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_ui_egui::scenario::Harness;

    /// Two sketches on one plane make a list of two, the first lit; the stick pushed down goes
    /// to the second, which is then the choice. One sketch alone makes no list.
    #[test]
    fn the_list_of_sketches_is_moved_through_and_gives_the_one_the_hand_is_on() {
        let mut h = Harness::new();
        let mut ids = Vec::new();
        for _ in 0..2 {
            h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
            ids.extend(h.app.session.active_sketch);
            h.app.run("sketch.rectangle.two_point", json!({"p0":[0,0],"p1":[20,20]})).unwrap();
            h.app.run("sketch.finish", json!({})).unwrap();
            h.settle();
        }
        assert_eq!(ids.len(), 2);
        let (hand, head) = ([0.2, 1.2, -0.3], [0.0, 1.6, 0.0]);
        assert!(SketchPick::open(&h.app, &ids[..1], hand, None, head, None).is_none(), "one sketch: nothing to choose");
        let mut pick = SketchPick::open(&h.app, &ids, hand, None, head, None).expect("a list of two");
        assert_eq!(pick.choice(), Some(ids[0]), "the top one first");
        assert_eq!(pick.json()["rows"].as_array().map(Vec::len), Some(2));
        let mut ticked = false;
        for _ in 0..60 {
            ticked |= pick.step(Some(hand), None, -1.0, 0.011);
        }
        assert!(ticked, "a tick as the hand comes onto the next row");
        assert_eq!(pick.choice(), Some(ids[1]));
        assert!(pick.pointer().is_some());
        let mut boards: Vec<Option<Board>> = (0..browser_menu::SLOTS).map(|_| None).collect();
        pick.boards(&mut boards, 0);
        assert_eq!(boards.iter().flatten().filter(|b| matches!(b.look, crate::sign::Look::BrowserRow { .. })).count(), 2);
    }
}
