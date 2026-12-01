//! Confirm and Back (docs/vr.md, "Confirm and Back"): the two buttons that end what a tool
//! started. Confirm runs OK in the open tool's dialog, by the dialog's own OK
//! (`vr_tools::confirm`: Dialog OK, `ui.dialog_ok`), so what it checks, refuses and makes are
//! the dialog's; how it went is read in the frames after ([`Watch`]). While no dialog has an OK
//! the press is left to what else its input does: out of the box the tool arc, on the same
//! button ([`press`]). Back goes back a step ([`back`]): the open dialog cancelled, else the
//! running tool stopped as Esc stops it, else nothing (it undoes nothing: Undo is the left Y's).

use serde_json::{Value, json};
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_tools::{self, Confirmed};
use solidcraft_xr::input::{Button, Pulse};

use crate::{ACTIONS, CONFIRM, TOOL_ARC};

/// Felt when Confirm asks for OK, and when Back cancels or stops: a light tick.
pub(crate) const DID: Pulse = Pulse::TICK;

/// Felt when the dialog refuses its OK: short, but stronger and longer than a tick.
pub(crate) const REFUSED: Pulse = Pulse { amplitude: 0.6, seconds: 0.08 };

/// Felt when a press finds nothing to do: soft and dull, unlike a tick.
pub(crate) const NOTHING: Pulse = Pulse { amplitude: 0.2, seconds: 0.05 };

/// What a hand's press of Confirm's and the tool arc's inputs asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    Nothing,
    /// OK in the open dialog; the tool arc stays shut, also where both are on one input.
    Confirm,
    /// The tool arc.
    Arc,
}

/// What a hand's press asks for this frame. `confirm` and `arc`: its Confirm and its tool arc
/// button went down this frame; `confirmable`: the tools window shows a dialog with an OK
/// (`vr_tools::confirmable`); `on_arc`: the hand holds the tool arc open, whose buttons are the
/// arc's own (arranging it, its button picks a tool up), so it confirms nothing.
pub(crate) fn press(confirm: bool, arc: bool, confirmable: bool, on_arc: bool) -> Press {
    if confirm && confirmable && !on_arc {
        Press::Confirm
    } else if arc {
        Press::Arc
    } else {
        Press::Nothing
    }
}

/// What Back did ([`back`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Backed {
    /// The open dialog's Cancel was asked for.
    Cancelled,
    /// The running tool was stopped as Esc stops it (a line's chain first, then the tool).
    Stopped,
    /// Nothing open and nothing running: nothing is done (nothing is undone either).
    Nothing,
}

impl Backed {
    /// What the controller's sign says of it (a catalogue entry); nothing for nothing done.
    pub(crate) fn words(self) -> Option<&'static str> {
        match self {
            Backed::Cancelled => Some("vr.did_cancel"),
            Backed::Stopped => Some("vr.did_stop_tool"),
            Backed::Nothing => None,
        }
    }

    /// What the hand feels for a step back: a light tick.
    pub(crate) fn pulse(self) -> Pulse {
        DID
    }
}

/// What Back would do now, the first that applies: cancel the open dialog (its own Cancel), stop
/// the running tool, or nothing.
fn back_next(app: &SolveApp) -> Backed {
    if vr_tools::dialog_open(app) {
        Backed::Cancelled
    } else if vr_tools::tool_running(app) {
        Backed::Stopped
    } else {
        Backed::Nothing
    }
}

/// Back: the first that applies ([`back_next`]). A dialog is cancelled by its own Cancel, taken in
/// the window's next frame as the tools window's button is (`vr_tools::cancel`); a tool stops as
/// the tools window's Done stops it (`vr_tools::stop_tool`); with neither, nothing happens.
pub(crate) fn back(app: &mut SolveApp) -> Backed {
    let next = back_next(app);
    match next {
        Backed::Cancelled => {
            vr_tools::cancel(app);
        }
        Backed::Stopped => {
            vr_tools::stop_tool(app);
        }
        Backed::Nothing => {}
    }
    next
}

/// How an OK asked for with Confirm ended ([`Watch::answer`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// The dialog closed: its feature is made.
    Applied,
    /// The dialog refused it and stays, saying this.
    Refused(String),
}

/// The OK a hand asked for with Confirm, until the dialog answers it, and what Confirm and Back
/// would do now, for `vr.state`.
#[derive(Debug, Default)]
pub(crate) struct Watch {
    /// The hand that asked (left 0), while its OK is not answered.
    asked: Option<usize>,
    /// How the last OK asked for ended: `applied` or `refused`; `None` before the first answer
    /// and while one is waited for.
    last: Option<&'static str>,
    /// A dialog with an OK was open as the last frame read it: Confirm runs it.
    confirmable: bool,
    /// What Back would have done as the last frame read it.
    back: Option<Backed>,
}

impl Watch {
    /// Confirm pressed by `hand`: OK asked of the open dialog (`vr_tools::confirm`). Whether
    /// there was one with an OK.
    pub(crate) fn ask(&mut self, app: &mut SolveApp, hand: usize) -> bool {
        let asked = vr_tools::confirm(app);
        if asked {
            self.asked = Some(hand);
            self.last = None;
        }
        asked
    }

    /// The OK asked for is answered: the hand that asked, and how it ended. `None` while none is
    /// asked for or it still waits (the window's frame has not taken it, or the feature is being
    /// computed).
    pub(crate) fn answer(&mut self, app: &SolveApp) -> Option<(usize, Answer)> {
        let hand = self.asked?;
        let answer = match vr_tools::confirmed(app) {
            Confirmed::Waiting => return None,
            Confirmed::Closed => Answer::Applied,
            Confirmed::Refused(why) => Answer::Refused(why),
            // OK could not be run at all (it is not offered now): the dialog has no words for it.
            Confirmed::Kept => Answer::Refused(solidcraft_ui_text::tr("vr.confirm_refused").to_string()),
        };
        self.asked = None;
        self.last = Some(if answer == Answer::Applied { "applied" } else { "refused" });
        Some((hand, answer))
    }

    /// The OK asked for is waited for no longer (its dialog was cancelled, the headset taken off).
    pub(crate) fn let_go(&mut self) {
        self.asked = None;
    }

    /// What Confirm and Back would do in the design as it is now, kept for `vr.state`.
    pub(crate) fn see(&mut self, app: &SolveApp) {
        self.confirmable = vr_tools::confirmable(app);
        self.back = Some(back_next(app));
    }

    /// For `vr.state`: what Confirm would do (`dialog`: run its OK; null: nothing, its press is
    /// left to the tool arc), what Back would (`dialog`: cancel it, `tool`: stop it, or null: it
    /// does nothing), the hand whose OK is waited for, and how the last one ended.
    pub(crate) fn json(&self) -> Value {
        let back = self.back.and_then(|b| match b {
            Backed::Cancelled => Some("dialog"),
            Backed::Stopped => Some("tool"),
            Backed::Nothing => None,
        });
        json!({
            "confirm": self.confirmable.then_some("dialog"),
            "back": back,
            "waiting": self.asked.map(|hand| if hand == 0 { "left" } else { "right" }),
            "last": self.last,
        })
    }
}

impl Watch {
    /// Hand `i`'s Confirm and tool arc buttons this frame (`b`, its actions; `on_arc`: it holds
    /// the tool arc open): pressed while the tools window shows a dialog with an OK, Confirm asks
    /// for that OK ([`Watch::ask`]) and the arc stays shut; otherwise the arc's press is the
    /// arc's ([`press`]).
    pub(crate) fn confirm_or_arc(&mut self, app: &mut SolveApp, i: usize, b: &[Button; ACTIONS], on_arc: bool) -> Press {
        let confirmable = b[CONFIRM].pressed && vr_tools::confirmable(app);
        match press(b[CONFIRM].pressed, b[TOOL_ARC].pressed, confirmable, on_arc) {
            Press::Confirm if !self.ask(app, i) => Press::Nothing,
            pressed => pressed,
        }
    }

    /// Back pressed: what it did ([`back`]), with what to say at the controller. `None` with the
    /// hand on the tool arc (`on_arc`), whose buttons are the arc's own: arranging it, B takes a
    /// tool out, and reaching along it, its other buttons do nothing; `None` too with nothing to
    /// cancel or stop, where Back does nothing (no word, no buzz). A dialog cancelled answers no
    /// OK asked of it before.
    pub(crate) fn back(&mut self, app: &mut SolveApp, on_arc: bool) -> Option<(Backed, String)> {
        if on_arc {
            return None;
        }
        let did = back(app);
        if did == Backed::Cancelled {
            self.let_go();
        }
        did.words().map(|words| (did, solidcraft_ui_text::tr(words).to_string()))
    }
}
