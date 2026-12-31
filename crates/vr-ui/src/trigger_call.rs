//! A tool called by its name with the right trigger (docs/vr-fork-changes.md, "The full pull of the
//! trigger on the model listens for a tool's name"): outside a sketch, the press that selects a
//! face, an edge, a corner or a part, pulled on all the way, opens the microphone until it is let go;
//! the tool named starts with what was pressed on selected. It is the drawing press's full pull in an
//! open sketch (`spoken_sizes`: a touch draws, the full pull speaks) for the model, and what is said is
//! read as with the tool arc held open (`tool_call`).
//!
//! - The microphone opens at the full pull, so no word is lost; what is said counts, and it is felt
//!   and seen that it listens, only once the pull has been held for [`TRIGGER_CALL_HOLD`]. A firm
//!   click selects as ever, and shows and says nothing.
//! - From the full pull until it is let go the press is the microphone's ([`TriggerCall::takes`]):
//!   it becomes no drag and no pull, brings no list up, and the right A does nothing meanwhile.
//! - Let go, the last words are waited for as the arc's are (`tool_call::CALL_SAID_SECONDS`).
//!
//! In control mode A only: in B the right trigger opens the tool arc, which listens itself.
//!
//! Here: whose the press is and when it listens. The frame (`Vr::step`) says what the trigger does and
//! whether anything else has it, opens the microphone and shows what is heard.

use solidcraft_engine::Sel;
use solidcraft_ui_egui::SolveApp;

/// Whether the right trigger pulled all the way on the model listens for a tool's name (over 0.5),
/// where speech is on.
pub(crate) const TRIGGER_CALLS: f64 = 1.0;

/// How long the full pull is held before what is said counts, and shows (seconds): a firm click is
/// shorter.
pub(crate) const TRIGGER_CALL_HOLD: f64 = 0.25;

/// The furthest from the hand along its ray that the card of the tool called stands (metres): by what
/// was pressed on where that is nearer, and never too far off to read.
const CARD_REACH: f64 = 0.6;

/// The press the tool called starts on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pressed {
    /// What it was on.
    pub sel: Sel,
    /// What was selected before it, and whether it was to add to that.
    pub before: Vec<Sel>,
    pub add: bool,
}

/// A design in the state it was in (`Session::uid`, `Session::model_revision`): what was pressed on
/// is only that element while neither changes.
pub(crate) type Design = (u64, u64);

pub(crate) fn design(app: &SolveApp) -> Design {
    (app.session.uid, app.session.model_revision())
}

/// Where the press is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// Not pulled all the way yet: any press.
    Light,
    /// All the way since this time (the frame's): the microphone is open, unseen.
    Full { since: f64 },
    /// What is said calls a tool.
    Listens,
}

/// What a frame knows of the press.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Read {
    /// Nothing else has the trigger or waits for an answer: no sketch, tool, dialog, menu or question.
    pub free: bool,
    /// The right Select is down; the trigger is pulled all the way, or was and is not let go since
    /// (`SpokenSizes::pulled`).
    pub down: bool,
    pub full: bool,
    pub design: Design,
    pub now: f64,
}

/// What the press came to this frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Did {
    Nothing,
    /// It is the microphone's from now on, which opens.
    Takes,
    /// Held for long enough: what is said since it opened, and from now on, calls a tool for it.
    Listens(Pressed),
    /// Let go, or given up, before that: nothing was said.
    Short,
    /// Let go after it listened: the words decide ([`TriggerCall::done`] where there are none).
    LetGo,
    /// Something else came up, or the design changed: what was said counts for nothing.
    Dropped,
}

/// The press, between frames.
#[derive(Debug, Default)]
pub(crate) struct TriggerCall {
    press: Option<(Pressed, Design, Stage)>,
    /// Let go, with the words of the call still to come: the design it was made in.
    waits: Option<Design>,
    /// Where the line of what is heard stands (the room).
    at: Option<[f64; 3]>,
}

impl TriggerCall {
    /// Whether the full pull listens at all ([`TRIGGER_CALLS`]).
    pub(crate) fn on() -> bool {
        solidcraft_vr::tune!(TRIGGER_CALLS) > 0.5
    }

    /// The right trigger pressed on `pressed` with nothing open, in `design`: watched for the full
    /// pull where that is an element of the model.
    pub(crate) fn press(&mut self, pressed: Pressed, design: Design) {
        let model = matches!(pressed.sel, Sel::Face { .. } | Sel::Edge { .. } | Sel::Vertex { .. } | Sel::Body { .. } | Sel::Occurrence { .. });
        self.press = model.then_some((pressed, design, Stage::Light));
    }

    /// Whether no press is watched and no words are waited for: [`TriggerCall::step`] has nothing
    /// to do.
    pub(crate) fn idle(&self) -> bool {
        self.press.is_none() && self.waits.is_none()
    }

    /// One frame of the press.
    pub(crate) fn step(&mut self, read: Read) -> Did {
        let holds = |design: Design| read.free && design == read.design;
        if self.waits.is_some_and(|design| !holds(design)) {
            self.waits = None;
            return Did::Dropped;
        }
        let Some((pressed, design, stage)) = self.press.as_mut() else { return Did::Nothing };
        if !holds(*design) {
            let did = match stage {
                Stage::Light => Did::Nothing,
                Stage::Full { .. } => Did::Short,
                Stage::Listens => Did::Dropped,
            };
            self.press = None;
            return did;
        }
        match *stage {
            Stage::Light if read.full => {
                *stage = Stage::Full { since: read.now };
                Did::Takes
            }
            Stage::Light => {
                if !read.down {
                    self.press = None;
                }
                Did::Nothing
            }
            Stage::Full { .. } if !read.full => {
                self.press = None;
                Did::Short
            }
            Stage::Full { since } if read.now - since >= solidcraft_vr::tune!(TRIGGER_CALL_HOLD).clamp(0.0, 2.0) => {
                *stage = Stage::Listens;
                // A call let go before this one is over: the new one has the words.
                (self.waits, self.at) = (None, None);
                Did::Listens(pressed.clone())
            }
            Stage::Listens if !read.full => {
                self.waits = Some(*design);
                self.press = None;
                Did::LetGo
            }
            Stage::Full { .. } | Stage::Listens => Did::Nothing,
        }
    }

    /// The press is the microphone's: pulled all the way and not let go.
    pub(crate) fn takes(&self) -> bool {
        matches!(self.press, Some((_, _, Stage::Full { .. } | Stage::Listens)))
    }

    /// What is said calls a tool, the press still held.
    pub(crate) fn listens(&self) -> bool {
        matches!(self.press, Some((_, _, Stage::Listens)))
    }

    /// The line of what is heard stands at `at` for this call.
    pub(crate) fn stand(&mut self, at: Option<[f64; 3]>) {
        self.at = at;
    }

    /// Where that line stands, while the call listens or waits for its last words.
    pub(crate) fn line(&self) -> Option<[f64; 3]> {
        self.at.filter(|_| self.listens() || self.waits.is_some())
    }

    /// The call is over (a tool was named, or no words come): a press that listened is no call any
    /// more, however long it is still held.
    pub(crate) fn done(&mut self) {
        self.waits = None;
        if self.listens() {
            self.press = None;
        }
    }

    /// Nothing is pressed and nothing waited for any more (the headset was taken off).
    pub(crate) fn forget(&mut self) {
        *self = TriggerCall::default();
    }

    /// For `vr.state`: where the press is.
    pub(crate) fn name(&self) -> Option<&'static str> {
        match &self.press {
            Some((_, _, Stage::Light)) => Some("pressed"),
            Some((_, _, Stage::Full { .. })) => Some("full"),
            Some((_, _, Stage::Listens)) => Some("listens"),
            None => self.waits.map(|_| "waits"),
        }
    }
}

/// Where the card of the tool called stands over: `at`, where the ray of the hand at `from` ends, or
/// [`CARD_REACH`] along the ray where that is further.
pub(crate) fn card_place(from: [f64; 3], at: [f64; 3]) -> [f64; 3] {
    let way = [0, 1, 2].map(|k| at[k] - from[k]);
    let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length <= CARD_REACH {
        return at;
    }
    [0, 1, 2].map(|k| from[k] + way[k] * (CARD_REACH / length))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESIGN: Design = (1, 1);

    fn body() -> Pressed {
        Pressed { sel: Sel::Body { name: "Block".into() }, before: Vec::new(), add: false }
    }

    fn pressed() -> TriggerCall {
        let mut call = TriggerCall::default();
        call.press(body(), DESIGN);
        call
    }

    /// The trigger down at the time `now`, `full` pulled all the way.
    fn held(full: bool, now: f64) -> Read {
        Read { free: true, down: true, full, design: DESIGN, now }
    }

    fn up(now: f64) -> Read {
        Read { down: false, ..held(false, now) }
    }

    /// A press that is never pulled all the way stays what it was, however long it is held, and is
    /// over once it is let go: a full pull after that is another press's.
    #[test]
    fn a_light_press_is_never_the_microphones() {
        let mut call = pressed();
        for now in [0.0, 0.1, 5.0] {
            assert_eq!(call.step(held(false, now)), Did::Nothing);
            assert!(!call.takes());
        }
        assert_eq!(call.step(up(5.1)), Did::Nothing);
        assert!(call.idle());
        assert_eq!(call.step(held(true, 5.2)), Did::Nothing);
    }

    /// A firm click: the press is the microphone's from the full pull, and comes to nothing.
    #[test]
    fn a_firm_click_says_nothing() {
        let mut call = pressed();
        assert_eq!(call.step(held(true, 1.0)), Did::Takes);
        assert!(call.takes() && !call.listens());
        assert_eq!(call.step(held(true, 1.0 + TRIGGER_CALL_HOLD * 0.5)), Did::Nothing);
        assert_eq!(call.step(held(false, 1.0 + TRIGGER_CALL_HOLD * 0.9)), Did::Short);
        assert!(call.idle() && call.line().is_none());
    }

    /// Held, it listens, once, until it is let go; then the words are waited for until it is said
    /// that the call is over.
    #[test]
    fn held_all_the_way_it_listens_until_it_is_let_go() {
        let mut call = pressed();
        assert_eq!(call.step(held(false, 0.9)), Did::Nothing);
        assert_eq!(call.step(held(true, 1.0)), Did::Takes);
        let at = 1.0 + TRIGGER_CALL_HOLD;
        assert_eq!(call.step(held(true, at)), Did::Listens(body()));
        call.stand(Some([1.0, 2.0, 3.0]));
        assert_eq!(call.step(held(true, at + 0.1)), Did::Nothing);
        assert!(call.takes() && call.listens() && call.line().is_some());
        assert_eq!(call.step(held(false, at + 1.0)), Did::LetGo);
        assert!(!call.takes() && !call.idle() && call.line().is_some(), "its last words are to come");
        assert_eq!(call.step(up(at + 1.1)), Did::Nothing);
        call.done();
        assert!(call.idle() && call.line().is_none());
    }

    /// The tool named while the trigger is still held: the call is over, and holding on starts none.
    #[test]
    fn a_tool_named_ends_the_press() {
        let mut call = pressed();
        call.step(held(true, 0.0));
        call.step(held(true, 1.0));
        call.done();
        assert!(call.idle() && !call.takes());
        assert_eq!(call.step(held(true, 2.0)), Did::Nothing);
        // A call over does not end the next press, which has not listened yet.
        call.press(body(), DESIGN);
        assert_eq!(call.step(held(true, 3.0)), Did::Takes);
        call.done();
        assert_eq!(call.step(held(true, 4.0)), Did::Listens(body()));
    }

    /// A menu, a question, a sketch or a tool that comes up ends it at any stage, and so does a
    /// change of the design (Undo), which may leave the element another one.
    #[test]
    fn what_comes_up_or_another_design_ends_it() {
        let busy = |read: Read| Read { free: false, ..read };
        let undone = |read: Read| Read { design: (1, 2), ..read };
        let end: [&dyn Fn(Read) -> Read; 2] = [&busy, &undone];
        for ended in end {
            let mut call = pressed();
            assert_eq!(call.step(ended(held(true, 0.0))), Did::Nothing, "never the microphone's");
            assert!(call.idle());
            let mut call = pressed();
            call.step(held(true, 0.0));
            assert_eq!(call.step(ended(held(true, 1.0))), Did::Short);
            let mut call = pressed();
            call.step(held(true, 0.0));
            call.step(held(true, 1.0));
            assert_eq!(call.step(ended(held(true, 1.1))), Did::Dropped);
            assert!(call.idle());
            let mut call = pressed();
            call.step(held(true, 0.0));
            call.step(held(true, 1.0));
            call.step(up(1.5));
            assert_eq!(call.step(ended(up(1.6))), Did::Dropped, "its words are not waited for");
            assert!(call.idle());
        }
    }

    /// Only an element of the model is watched: a plane, a profile or a sketch pulled all the way is
    /// what it was.
    #[test]
    fn only_the_model_is_spoken_to() {
        for sel in [Sel::Feature { id: 3 }, Sel::Profile { sketch: 3, index: 0 }] {
            let mut call = TriggerCall::default();
            call.press(Pressed { sel, ..body() }, DESIGN);
            assert!(call.idle());
        }
    }

    /// The card stands by what was pressed on, but no further than it can be read from.
    #[test]
    fn the_card_stands_within_reach_of_the_eyes() {
        assert_eq!(card_place([0.0; 3], [0.0, 0.0, -0.4]), [0.0, 0.0, -0.4]);
        let far = card_place([0.0, 1.0, 0.0], [0.0, 1.0, -6.0]);
        assert!((far[2] + CARD_REACH).abs() < 1e-9 && (far[1] - 1.0).abs() < 1e-9, "{far:?}");
    }
}
