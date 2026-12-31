//! A tool called by its name (docs/vr-fork-changes.md, "A tool called by its name"): while the
//! right hand holds the tool arc open by its button, outside a sketch, the microphone listens for
//! a tool's name ("extrude", "open the fillet tool"). The tool named starts as one taken from the
//! arc does, the arc closes, and its card stands over where the arc's row was (`tool_card`). "Close"
//! closes the card and the arc and starts nothing.
//!
//! The words come from the recogniser as the spoken sizes do (`spoken_sizes`), are matched by
//! `solidcraft_vr::tool_words` to the names `vr_tool_call` gives each tool, and act once for each
//! opening of the microphone: a name alone at once, one among other words once the speaker is done.
//!
//! The headset's recogniser often does not show one short word ("plane", "ball") while it is said,
//! as it never does the words it makes up in silence: such words come doubted, and name a tool only
//! where they are exactly its name or known to be heard for it (`Names::read_surely`).
//!
//! The arc opens on a microphone alone (`arc_mic`) and then listens only while the hand is on that:
//! let go there with no tool named, nothing starts; gone from it into the row, what was said counts for
//! nothing, and letting go takes the item under the hand at once.
//!
//! The button let go: the last words come a moment after the microphone closes, a quick word's only
//! ones. So where the words so far name a tool, or a voice was heard at all, the words decide,
//! wherever the hand is or was, and nothing is taken by hand yet. They are waited for until the
//! recogniser has said its last ones, [`CALL_SAID_SECONDS`] at most; where none of them named a tool
//! ([`Called::Unnamed`]: other people talking), the item that was under the hand is taken after all,
//! as ever. With no voice heard, letting go takes it at once.
//!
//! The right trigger pulled all the way on the model listens for the same names and in the same way
//! (`trigger_call`), with no arc and so nothing to take by hand: the tool starts with what was pressed
//! on selected ([`ToolCall::hold_press`]).
//!
//! Here: what is listened for between frames, and the tool's start. The frame (`Vr::step`) says
//! when the arc or the press is held, hands the words over, and shows the card.

use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_arc_contexts::{self, ArcHover};
use solidcraft_ui_egui::vr_tool_call as bridge;
use solidcraft_ui_egui::vr_tools::ToolEntry;
use solidcraft_vr::spoken::Trust;
use solidcraft_vr::tool_words::{self, Names, What};

use crate::ArcOpen;
use crate::spoken_sizes::Words;
use crate::trigger_call::Pressed;

/// Whether the tool arc held open listens for a tool's name (over 0.5), where speech is on.
pub(crate) const ARC_LISTENS: f64 = 1.0;

/// How long the arc's button is held before the microphone opens (seconds): a tap of it opens none.
pub(crate) const CALL_AFTER: f64 = 0.12;

/// How long the words are waited for at most once the arc's button is let go (seconds): the last
/// ones are read once the microphone has closed. It ends sooner when the recogniser is done.
pub(crate) const CALL_SAID_SECONDS: f64 = 1.5;

/// What the words asked for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Called {
    /// The card and the arc closed.
    Close,
    /// One of these tools, the name said being each one's.
    Tools(Vec<&'static str>),
    /// Nothing, though something was said, and the arc was let go meanwhile: what was under the
    /// hand then is to be taken after all.
    Unnamed,
}

/// The tool arc the words are said to, as it was while it was held; or, said with the trigger, what
/// stands for it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Arc {
    /// What a hand was on as it opened: selected before the tool starts.
    hover: Option<ArcHover>,
    /// The press on the model it was said with, in place of an arc: what that was on is selected
    /// before the tool starts.
    pressed: Option<Pressed>,
    /// The tools it shows (the arc of what was pressed on, though none is open): of several with one
    /// name, one of these is meant.
    shown: Vec<&'static str>,
    /// The middle of its row, in the room: where the card stands.
    pub(crate) middle: Option<[f64; 3]>,
}

/// What is listened for, between frames.
#[derive(Default)]
pub(crate) struct ToolCall {
    names: Names,
    /// The tools the names are for, by the numbers they were given.
    ids: Vec<&'static str>,
    /// What those were worked out from (`vr_tool_call::names_of`).
    of: Option<(String, bool)>,
    /// Since when the arc has been held (the frame's time).
    since: Option<f64>,
    /// The opening of the microphone whose words are taken; `None` once one named a tool.
    opening: Option<u32>,
    /// The last opening taken: none acts twice.
    last: Option<u32>,
    /// The arc is held open still; else the words are taken until this time.
    held: bool,
    until: f64,
    /// What the words so far name, or that they ask to close.
    named: Option<What>,
    /// The recogniser has said its last words of this opening.
    done: bool,
    /// How many words had been said by the last pause, naming nothing: talk before a pause does
    /// not hide a name said after it.
    past: usize,
    arc: Arc,
}

impl ToolCall {
    /// Whether the tool arc held open listens at all ([`ARC_LISTENS`]).
    pub(crate) fn on() -> bool {
        solidcraft_vr::tune!(ARC_LISTENS) > 0.5
    }

    /// Whether the microphone is to be open for a tool's name at the frame's time `now`: `held`,
    /// the right hand holds the tool arc open by its button and may speak to it, for a moment
    /// already ([`CALL_AFTER`]).
    pub(crate) fn listens(&mut self, held: bool, now: f64) -> bool {
        if !(held && Self::on()) {
            self.since = None;
            return false;
        }
        now - *self.since.get_or_insert(now) >= solidcraft_vr::tune!(CALL_AFTER).clamp(0.0, 2.0)
    }

    /// The microphone is open for the arc `open`, for the time it is held, in this `opening` of it.
    pub(crate) fn hold(&mut self, app: &SolveApp, open: &ArcOpen, opening: u32) {
        if self.last != Some(opening) {
            self.begin(app, opening, Arc { hover: open.hover.clone(), shown: open.entries.keys().copied().collect(), ..Arc::default() });
        }
        self.held = true;
        if let Some(workings) = open.arc.workings() {
            self.arc.middle = Some(workings.middle);
        }
    }

    /// The microphone is open for the press on `pressed`, in this `opening` of it: `shown`, the tools
    /// of the arc that would open there; `middle`, what the card stands over. Held until
    /// [`ToolCall::let_go`].
    pub(crate) fn hold_press(&mut self, app: &SolveApp, pressed: Pressed, shown: Vec<&'static str>, middle: Option<[f64; 3]>, opening: u32) {
        self.begin(app, opening, Arc { hover: None, pressed: Some(pressed), shown, middle });
        self.held = true;
    }

    /// The words of this `opening` are taken from now on, said to `arc`.
    fn begin(&mut self, app: &SolveApp, opening: u32, arc: Arc) {
        (self.last, self.opening) = (Some(opening), Some(opening));
        (self.named, self.done, self.past) = (None, false, 0);
        self.arc = arc;
        let of = bridge::names_of(app);
        if self.of.as_ref() != Some(&of) {
            self.learn(app);
            self.of = Some(of);
        }
    }

    /// The names of every tool the arc can offer.
    fn learn(&mut self, app: &SolveApp) {
        (self.names, self.ids) = (Names::default(), Vec::new());
        for (i, tool) in bridge::callable(app).into_iter().enumerate() {
            for name in &tool.names {
                self.names.add(i, name, true);
            }
            for name in &tool.others {
                self.names.add(i, name, false);
            }
            self.ids.push(tool.id);
        }
    }

    /// Whether the microphone is open for a name.
    pub(crate) fn holds(&self) -> bool {
        self.held && self.opening.is_some()
    }

    /// Whether the button was let go and the last words are waited for ([`ToolCall::let_go`]).
    pub(crate) fn waits(&self) -> bool {
        !self.held && self.opening.is_some()
    }

    /// The arc is not held for a name any more, and was not let go by its button either (another
    /// menu closed it, it was pinned, a sketch opened, the hand went from its microphone into the
    /// row): what was said to it counts for nothing.
    pub(crate) fn rest(&mut self) {
        if self.held {
            (self.held, self.opening) = (false, None);
        }
    }

    /// Nothing said counts any more, and nothing is waited for (the headset was taken off).
    pub(crate) fn forget(&mut self) {
        (self.held, self.opening, self.since) = (false, None, None);
    }

    /// The arc's button let go at the frame's time `now`: whether the words decide (see the
    /// module) and nothing is taken by hand yet; [`ToolCall::read`] then says what they came to.
    /// `spoke`: a voice was heard since the microphone opened.
    pub(crate) fn let_go(&mut self, spoke: bool, now: f64) -> bool {
        if !self.held || self.opening.is_none() {
            return false;
        }
        self.held = false;
        let decide = self.named.is_some() || (spoke && !self.done);
        if decide {
            self.until = now + solidcraft_vr::tune!(CALL_SAID_SECONDS).clamp(0.0, 10.0);
        } else {
            self.opening = None;
        }
        decide
    }

    /// The words heard since the last frame, at its time `now`: what they ask for, once, and the
    /// ones to show at the microphone though they are one word (they name a tool). With the arc let
    /// go and the words over, or waited for long enough: what they named last, else
    /// [`Called::Unnamed`].
    pub(crate) fn read(&mut self, words: Vec<Words>, now: f64) -> (Option<Called>, Option<String>) {
        let mut shown = None;
        for (text, trust, opening) in words {
            if self.opening != Some(opening) {
                continue;
            }
            // No words, settled: the recogniser is done with this opening (`Vr::hear`).
            if text.trim().is_empty() {
                self.done |= trust == Trust::Settled;
                continue;
            }
            if !(self.held || now <= self.until) {
                continue;
            }
            let call = if trust == Trust::Doubted {
                // Nothing said, where it is no name: what was said before it stands.
                let Some(call) = self.names.read_surely(&text) else { continue };
                Some(call)
            } else {
                let since_pause = || self.names.read_after(&text, self.past).filter(|_| self.past > 0);
                self.names.read(&text).or_else(since_pause)
            };
            self.named = call.as_ref().map(|call| call.what.clone());
            let Some(call) = call else {
                if trust == Trust::Settled {
                    self.past = tool_words::words(&text).len();
                }
                continue;
            };
            shown = Some(text);
            if !(call.exact || trust != Trust::Live) {
                continue;
            }
            return (Some(self.act(Some(call.what))), shown);
        }
        let over = !self.held && self.opening.is_some() && (self.done || now > self.until);
        let called = over.then(|| {
            let named = self.named.take();
            self.act(named)
        });
        (called, shown)
    }

    /// The opening has acted: on what its words `named`, or on nothing.
    fn act(&mut self, named: Option<What>) -> Called {
        (self.opening, self.held, self.named) = (None, false, None);
        match named {
            None => Called::Unnamed,
            Some(What::Close) => Called::Close,
            Some(What::Tools(tools)) => Called::Tools(tools.into_iter().filter_map(|i| self.ids.get(i).copied()).collect()),
        }
    }

    /// The arc the words now read were said to.
    pub(crate) fn arc(&self) -> &Arc {
        &self.arc
    }
}

/// The tool one of `ids` means now (`vr_tool_call::meant`) starts as one taken from the tool arc
/// does: what the arc was opened on, or the trigger pressed on, is selected first, then the command
/// runs (`crate::start_tool`).
/// One that cannot start is not started. Its entry, which says so; `None` where none is meant.
pub(crate) fn start(app: &mut SolveApp, ids: &[&'static str], arc: &Arc) -> Option<ToolEntry> {
    if let Some(pressed) = &arc.pressed {
        solidcraft_ui_egui::vr_point::select_pressed(app, &pressed.before, &pressed.sel, pressed.add);
    } else if let Some(hover) = &arc.hover {
        vr_arc_contexts::preselect(app, hover);
    }
    let entry = bridge::meant(app, ids, |id| arc.shown.contains(&id))?;
    if entry.enabled {
        crate::start_tool(app, entry.id);
    }
    Some(entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_ui_egui::scenario::Harness;
    use solidcraft_ui_egui::vr_tools;

    fn call(app: &SolveApp) -> ToolCall {
        let mut call = ToolCall::default();
        call.learn(app);
        (call.opening, call.held) = (Some(1), true);
        call
    }

    fn said(app: &SolveApp, text: &str) -> Option<Called> {
        call(app).read(vec![(text.to_string(), Trust::Settled, 1)], 0.0).0
    }

    /// Every tool the arc offers answers to its own label, each other word names a tool the arc
    /// offers, and a name of the model's tools starts one that can start.
    #[test]
    fn every_tool_answers_to_its_name() {
        let mut h = Harness::new();
        h.settle();
        let tools = bridge::callable(&h.app);
        assert!(tools.len() > 200, "{}", tools.len());
        for tool in &tools {
            let name = &tool.names[0];
            let Some(Called::Tools(ids)) = said(&h.app, name) else { panic!("{name} names nothing") };
            assert!(ids.contains(&tool.id), "{name}: {ids:?}");
        }
        for (word, id) in bridge::OTHER_WORDS {
            assert!(tools.iter().any(|t| t.id == *id), "{word}: the arc does not offer {id}");
            assert!(matches!(said(&h.app, word), Some(Called::Tools(ids)) if ids.contains(id)), "{word}");
        }
        // "Access" is how recognisers write "axis": it is that, and Accessibility Analysis has its
        // whole name (`vr_tool_call::NOT_CALLED`).
        assert_eq!(said(&h.app, "access"), said(&h.app, "axis"));
        assert!(matches!(said(&h.app, "accessibility analysis"), Some(Called::Tools(ids)) if ids == ["inspect.accessibility"]));
        for heard in ["cut it out", "hold the line", "cut the line", "drop me a line", "no point", "round it up", "join in"] {
            assert_eq!(said(&h.app, heard), None, "{heard}: everyday words with a tool's name of one word in them");
        }
        let Some(Called::Tools(ids)) = said(&h.app, "a box please") else { panic!("no box") };
        let entry = start(&mut h.app, &ids, &Arc::default()).unwrap();
        h.settle();
        assert_eq!((entry.id, entry.enabled, vr_tools::active_tool(&h.app)), ("solid.box", true, Some("solid.box")));
    }

    /// Said with the trigger on an edge the press took out of the selection: the tool starts with that
    /// edge and the others selected. Where nothing is named, the selection stays as the press left it.
    /// The words of an arc let go before it are not waited for any more.
    #[test]
    fn a_tool_called_with_the_trigger_starts_on_what_was_pressed() {
        let mut h = Harness::new();
        let made = serde_json::json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"});
        h.app.run("solid.box", made).unwrap();
        h.settle();
        let edges = |h: &mut Harness, n: std::ops::Range<usize>| -> Vec<solidcraft_engine::Sel> {
            let items: Vec<_> = n.map(|index| serde_json::json!({"type": "edge", "body": "Block", "index": index})).collect();
            h.app.run("select.set", serde_json::json!({ "items": items })).unwrap();
            h.app.session.selection.clone()
        };
        let three = edges(&mut h, 0..3);
        let two = edges(&mut h, 0..2);
        assert_eq!((three.len(), two.len()), (3, 2));
        let pressed = Pressed { sel: three[2].clone(), before: three.clone(), add: true };
        let words = |text: &str, opening: u32| vec![(text.to_string(), Trust::Settled, opening)];
        let mut c = call(&h.app);
        assert!(c.holds() && !c.waits());
        assert!(c.let_go(true, 0.0), "an arc's words are waited for");
        assert!(c.waits() && !c.holds());
        c.hold_press(&h.app, pressed.clone(), vec!["solid.chamfer"], Some([0.0; 3]), 2);
        assert_eq!(c.read(words("box", 1), 0.1).0, None);
        assert!(c.let_go(true, 1.0));
        assert_eq!(c.read(vec![("so I told him".to_string(), Trust::Settled, 2), (String::new(), Trust::Settled, 2)], 1.1).0, Some(Called::Unnamed));
        assert_eq!(h.app.session.selection, two, "nothing named: as the press left it");
        c.hold_press(&h.app, pressed, vec!["solid.chamfer"], Some([0.0; 3]), 3);
        let Some(Called::Tools(ids)) = c.read(words("schamfer", 3), 2.0).0 else { panic!("no chamfer") };
        assert_eq!(start(&mut h.app, &ids, c.arc()).map(|entry| (entry.id, entry.enabled)), Some(("solid.chamfer", true)));
        h.settle();
        assert_eq!(vr_tools::active_tool(&h.app), Some("solid.chamfer"));
        let taken = h.app.dialog.as_ref().map(|dialog| dialog.items()).unwrap_or_default();
        assert_eq!(taken.iter().filter(|sel| three.contains(sel)).count(), 3, "{taken:?}");
    }

    /// What recognisers are known to mishear (`solidcraft_vr::misheard`), against the app's own names:
    /// a row reaches no other tool than the one said (so it is no other tool's name itself), and that
    /// one where the arc offers it; and putting a tool's own name through the table leaves it that
    /// tool's.
    #[test]
    fn what_is_misheard_reaches_its_tool_and_turns_none_into_another() {
        use solidcraft_vr::misheard::{PHRASES, WORDS};
        let mut h = Harness::new();
        h.settle();
        let tools = |text: &str| match said(&h.app, text) {
            Some(Called::Tools(ids)) => ids,
            _ => Vec::new(),
        };
        let run_together = |text: &str| tool_words::words(text).concat();
        let callable = bridge::callable(&h.app);
        let names: std::collections::HashSet<String> = callable.iter().flat_map(|tool| &tool.names).map(|name| run_together(name)).collect();
        for (heard, meant) in WORDS.iter().chain(PHRASES) {
            let (got, wanted) = (tools(heard), tools(meant));
            assert!(got.iter().all(|id| wanted.contains(id)), "{heard}, said {meant}: {got:?}, not {wanted:?}");
            assert!(!got.is_empty() || !names.contains(&run_together(meant)), "{heard}, said {meant}: nothing");
        }
        for (heard, id) in [
            ("Fill it", "solid.fillet"),
            ("Taurus", "solid.torus"),
            ("Play a long path", "construct.plane.along_path"),
            ("open extrewd", "solid.extrude"),
            ("offset plain", "construct.plane.offset"),
            ("give me the whole tool", "solid.hole"),
            ("fit points blind", "sketch.spline.fit_point"),
            ("circle a pattern", "solid.pattern.circular"),
            ("dry of joints", "joint.drive"),
            ("Transfer", "solid.chamfer"),
        ] {
            assert!(tools(heard).contains(&id), "{heard}: {:?}, not {id}", tools(heard));
        }
        for tool in &callable {
            for name in &tool.names {
                let Some(put_right) = tool_words::mended(&tool_words::words(name)) else { continue };
                assert!(tools(&put_right.join(" ")).contains(&tool.id), "{name} is {put_right:?} once put right");
            }
        }
    }

    /// One short word the recogniser never showed while it was said still calls its tool, just after
    /// the button is let go too; the same words made up in silence, and what only sounds near a
    /// name, call none and take nothing away from what was said before.
    #[test]
    fn a_doubted_word_calls_a_tool_only_as_its_name() {
        let mut h = Harness::new();
        h.settle();
        let doubted = |text: &str| vec![(text.to_string(), Trust::Doubted, 1)];
        for (heard, id) in [("Plane", "construct.plane"), ("Ball", "solid.sphere"), ("Reb", "solid.rib"), ("Taurus", "solid.torus")] {
            let mut c = call(&h.app);
            assert!(c.let_go(true, 10.0));
            let (called, shown) = c.read(doubted(heard), 10.2);
            assert!(matches!(called, Some(Called::Tools(ids)) if ids.contains(&id)), "{heard}");
            assert_eq!(shown.as_deref(), Some(heard));
        }
        assert_eq!(call(&h.app).read(doubted("Close"), 0.0).0, Some(Called::Close));
        for heard in ["N", "Hey, Meta", "Hi", "Hey", "A", "Music", "Okay", "Back", "Extrood", "that plane there"] {
            assert_eq!(call(&h.app).read(doubted(heard), 0.0), (None, None), "{heard}");
        }
        let mut c = call(&h.app);
        c.read(vec![("point".to_string(), Trust::Live, 1)], 0.0);
        c.read(doubted("N"), 0.1);
        assert!(c.let_go(false, 0.2), "a name was said before it");
    }

    /// The words are all that was said since the microphone opened: talk that named nothing by a
    /// pause is left out of what comes after it.
    #[test]
    fn a_name_said_after_a_pause_counts_though_talk_came_before() {
        let mut h = Harness::new();
        h.settle();
        let talk = "so where on earth did they put that thing yesterday";
        let named = format!("{talk} extrude");
        assert_eq!(said(&h.app, &named), None, "in one breath");
        let mut c = call(&h.app);
        assert_eq!(c.read(vec![(talk.to_string(), Trust::Settled, 1)], 0.0).0, None);
        assert!(matches!(c.read(vec![(named, Trust::Live, 1)], 1.0).0, Some(Called::Tools(ids)) if ids.contains(&"solid.extrude")));
    }

    /// One opening acts once; words of another opening, and words that come too long after the arc
    /// was let go, do nothing.
    #[test]
    fn an_opening_acts_once_and_late_words_only_for_a_moment() {
        let mut h = Harness::new();
        h.settle();
        let words = |text: &str, settled: bool, opening: u32| vec![(text.to_string(), Trust::of(settled), opening)];
        let mut c = call(&h.app);
        assert_eq!(c.read(words("extrude", false, 2), 0.0).0, None, "another opening's");
        assert_eq!(c.read(words("well extrude", false, 1), 0.0).0, None, "still being said");
        assert!(c.read(words("well extrude", true, 1), 0.0).0.is_some());
        assert_eq!(c.read(words("well extrude box", true, 1), 0.0).0, None, "it acted already");
        // Let go with a voice heard: the words decide, once, and those that come too late do not.
        let mut c = call(&h.app);
        assert!(c.let_go(true, 10.0));
        assert!(c.read(words("extrude", true, 1), 10.5).0.is_some());
        assert_eq!(c.read(Vec::new(), 20.0).0, None, "it acted");
        let mut c = call(&h.app);
        assert!(c.let_go(true, 10.0));
        assert_eq!(c.read(words("extrude", true, 1), 10.0 + CALL_SAID_SECONDS + 0.1).0, Some(Called::Unnamed), "too late");
        // The headset taken off: nothing is waited for.
        let mut c = call(&h.app);
        assert!(c.let_go(true, 10.0));
        c.forget();
        assert_eq!(c.read(words("extrude", true, 1), 10.1).0, None);
    }

    /// The button let go just after a quick word, before any words came of it: the word decides, and
    /// where a voice was heard that named nothing, the item under the hand is taken once the
    /// recogniser is done, or after [`CALL_SAID_SECONDS`] at most: never nothing.
    #[test]
    fn let_go_after_a_voice_the_words_decide_or_else_the_hand() {
        let mut h = Harness::new();
        h.settle();
        let words = |text: &str, trust: Trust| vec![(text.to_string(), trust, 1)];
        let let_go = |spoke: bool| {
            let mut c = call(&h.app);
            assert_eq!(c.let_go(spoke, 10.0), spoke, "with no voice the hand's item is taken at once");
            c
        };
        assert_eq!(let_go(false).read(words("extrude", Trust::Settled), 10.1).0, None);
        // A quick word, its words only after the button came up.
        let mut c = let_go(true);
        assert_eq!(c.read(Vec::new(), 10.2).0, None, "waited for");
        assert!(matches!(c.read(words("box", Trust::Settled), 10.4).0, Some(Called::Tools(ids)) if ids.contains(&"solid.box")));
        // A voice in the room: the hand's item, as soon as the recogniser is done.
        let mut c = let_go(true);
        assert_eq!(c.read(words("so I told him yesterday", Trust::Settled), 10.4).0, None, "more may come");
        assert_eq!(c.read(words("", Trust::Settled), 10.5).0, Some(Called::Unnamed));
        assert_eq!(c.read(words("", Trust::Settled), 10.6).0, None, "once");
        // The recogniser says nothing at all.
        let mut c = let_go(true);
        assert_eq!(c.read(Vec::new(), 10.0 + CALL_SAID_SECONDS).0, None);
        assert_eq!(c.read(Vec::new(), 10.1 + CALL_SAID_SECONDS).0, Some(Called::Unnamed));
        // A name shown while it was said, and no settled words of it: that name.
        let mut c = call(&h.app);
        assert_eq!(c.read(words("point", Trust::Live), 9.5).0, None, "a longer name may be coming");
        assert!(c.let_go(false, 10.0));
        assert!(matches!(c.read(words("", Trust::Settled), 10.3).0, Some(Called::Tools(ids)) if ids.contains(&"construct.point")));
        // The recogniser was done before the button came up (it does not work): nothing to wait for.
        let mut c = call(&h.app);
        assert_eq!(c.read(words("", Trust::Settled), 9.0).0, None, "the arc is still held");
        assert!(!c.let_go(true, 10.0));
    }
}
