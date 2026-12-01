//! Pulling an edge or a corner round (docs/vr.md, "Pulling an edge or a corner round"): the right
//! grip pressed with the grab sphere on an edge or a corner of a body and pulled out of it, or
//! into it, starts Fillet on that edge, or on the edges that meet at the corner, with the hand on
//! its arrow; while the grip still pulls, the left X turns the Fillet into a Chamfer and back.
//!
//! What is rounded and which way is out of the material are `vr_grab::rounding`'s, on the exact
//! geometry; when the hand has pulled far enough is `select`'s (`Selecting::pull_out`, as for a
//! profile pulled out); the arrow, the pull, the size it stops at and the tangent chain are the
//! handles' (`vr_handles`, `handles`).

use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::dialogs::Kind;
use solidcraft_ui_egui::viewport::Hit;
use solidcraft_ui_egui::vr_grab::{self, Rounding};
use solidcraft_ui_egui::vr_handles::Field;

use crate::grab_sphere::HAND;
use crate::handles::Handles;

/// The command an edge or a corner pulled round starts.
pub(crate) const FILLET: &str = "solid.fillet";

/// How far the hand goes out of the material at an edge or a corner, or into it, the right grip
/// held since it pressed on it with the grab sphere, before that is a pull that starts Fillet (the
/// room, metres; measured along the way out of the material there, so a hand sliding along the
/// edge pulls nothing): as for a profile pulled out, more than a hand's own jolt as it squeezes
/// the grip, little enough that taking hold and pulling is one movement.
pub(crate) const PULL: f64 = 0.008;

/// Whether a Fillet (not a Chamfer) is open.
fn fillet_open(app: &SolveApp) -> bool {
    matches!(app.dialog.as_ref().map(|d| &d.kind), Some(Kind::Fillet { chamfer: false, .. }))
}

/// Fillet starts on what `rounding` rounds (the edge or the corner `pressed` the right grip
/// pressed on with the sphere, its edges put in the selection first: `vr_grab::select_rounding`),
/// as the tool arc starts a tool on what is selected (`SolveApp::start`), and the hand goes
/// straight on as a pull of its arrow (`Handles::begin_along`). The hand's grab ball is at `ball`
/// (the design's units) and has gone `pulled` (the design's units) out of the material
/// (`out`) or into it since it took hold. The arrow points into the material from the point
/// taken (pushed in, the size grows; pulled out, it shrinks back to the sharp edge): pushed in,
/// it stands on that line where the hand took hold, so the size is how far the hand has gone in
/// since and follows it one to one; pulled out, it stands where the hand is now, so the Fillet
/// opens at its least and grows as soon as the hand comes back in. Whether Fillet started.
pub(crate) fn start(app: &mut SolveApp, handles: &mut Handles, pressed: &Hit, rounding: &Rounding, ball: [f64; 3], pulled: f64, out: bool) -> bool {
    if !vr_grab::select_rounding(app, pressed, rounding) {
        return false;
    }
    app.start(FILLET);
    // Refused (its reason is on the status line): nothing to pull.
    if !fillet_open(app) {
        return false;
    }
    let axis = rounding.outward.map(|v| -v);
    let at = rounding.at;
    let over: f64 = (0..3).map(|k| (ball[k] - at[k]) * axis[k]).sum();
    let from = if out { over } else { over - pulled.abs() };
    if !from.is_finite() {
        return false;
    }
    let stand = [0, 1, 2].map(|k| at[k] + axis[k] * from);
    handles.begin_along(HAND, Field::Primary, stand, axis);
    true
}

/// The Fillet a pull started, between frames ([`Round::frame`]).
#[derive(Default)]
pub(crate) struct Round {
    /// The open Fillet or Chamfer is the one an edge or a corner pulled round started.
    ours: bool,
    /// The left X as the last frame read it.
    x: bool,
}

impl Round {
    /// A pull out of the design started a tool (`Selecting::pull_out`): an open Fillet is this
    /// pull's.
    pub(crate) fn began(&mut self, app: &SolveApp) {
        self.ours = fillet_open(app);
    }

    /// Each frame, after the handles' step, the left hand's lower face button (X) read as `x`:
    /// pressed while the right grip pulls the arrow of the Fillet or Chamfer an edge or a corner
    /// pulled round started, it turns the one into the other (`Handles::switch_blend`), with its
    /// edges and its size. Otherwise X is left alone: it is read elsewhere for other things (in a
    /// sketch). `Some(true)` when it turned into a Chamfer now, `Some(false)` into a Fillet.
    pub(crate) fn frame(&mut self, app: &mut SolveApp, handles: &mut Handles, x: bool) -> Option<bool> {
        let pressed = x && !self.x;
        self.x = x;
        if !app.dialog.as_ref().is_some_and(|d| matches!(d.kind, Kind::Fillet { .. })) {
            self.ours = false;
        }
        if !(pressed && self.ours && handles.grip_pulls(HAND)) {
            return None;
        }
        handles.switch_blend(app)
    }

    /// Whether a press of the left X would be this one's now ([`Round::frame`]): the right grip
    /// pulls the arrow of the Fillet or Chamfer a pull started. The Browser menu, whose button X
    /// otherwise is, leaves such a press alone.
    pub(crate) fn takes_x(&self, handles: &Handles) -> bool {
        self.ours && handles.grip_pulls(HAND)
    }

    /// The headset was taken off, the session ends: nothing is held.
    pub(crate) fn clear(&mut self) {
        *self = Round::default();
    }

    /// Whether the open Fillet or Chamfer is one an edge or a corner pulled round started.
    #[cfg(test)]
    pub(crate) fn ours(&self) -> bool {
        self.ours
    }
}
