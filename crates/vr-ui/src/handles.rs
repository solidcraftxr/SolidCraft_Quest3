//! Handles on the model in the headset's frame (docs/vr.md, "Handles on the model"): a running
//! tool's values stand on the design as an arrow or an outline, a hand takes one and pulls, and
//! the value goes into the dialog as typing it would.
//!
//! - What handles there are, where and for which field, is the app's (`ui_egui::vr_handles`,
//!   from the open dialog); the maths of taking and pulling one is `solidcraft_vr::handles`'s.
//!   Here they meet the frame: the handles are stood in the room, each hand's ray and grab ball
//!   are tried on them, a press on one starts a pull, and the pull's values are written back.
//! - **Taking one.** Select pressed with the hand's ray on a handle, or Grab pressed with its
//!   grab ball touching one. The press is the handle's from before anything else reads it
//!   ([`Handles::take`], by where the hand was on the frame before), so it selects and grabs
//!   nothing else.
//! - **While a hand pulls**, its own Select and Grab are the pull's, and so is the other hand's
//!   Select: held, it snaps the value (a tick at each step), and it selects, clicks and draws
//!   nothing. They stay so until let go, so letting go of the handle first grabs nothing. The
//!   other hand's Grab is left free: it moves the model as ever. Both sticks are the pull's (the
//!   other hand's picks the level).
//! - **Begun from outside.** A tool started by pulling something out of the design (`select`: a
//!   profile pulled out with the grab sphere starts Extrude) goes straight on as a pull of its
//!   handle ([`Handles::begin`]): the handle stands where the hand took hold, its value is where
//!   the hand already is, and the hand's grip is the pull's as if it had taken the handle.
//! - **The value in the room.** While a hand is on a handle or pulls it, its value stands beside
//!   it ([`Handles::label`], drawn by `labels`); the controller keeps only the level and the snap.
//! - **Writing.** The value follows the hand every frame for the arrow and its label, but goes
//!   into the dialog at most every [`WRITE_EVERY`] ([`WRITE_BUSY`] while the dialog's preview is
//!   still being worked out), and once more when the handle is let go: each write makes the
//!   dialog work out its preview again, which must not happen every frame of a headset.

use serde_json::{Value, json};
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::ui_kit::{Literal, scrub_text};
use solidcraft_ui_egui::vr_handles::{self, Field, Handle, Shape, Unit};
use solidcraft_vr::handles::{self as maths, Arrow, Drag, On};
use solidcraft_vr::marks::Vertex;
use solidcraft_vr::room::Transform;
use solidcraft_vr::scrub::{Felt, Quantity};
use solidcraft_xr::input::{Button, HandInput, Pulse};

use super::number_scrub::{LEVEL, REFUSED, STARTED, STEPPED};

/// A pulled value goes into the dialog at most this often (seconds)...
pub(crate) const WRITE_EVERY: f64 = 0.05;

/// ...and, while the dialog's preview is still being worked out, no more often than this.
pub(crate) const WRITE_BUSY: f64 = 0.2;

/// The readout at the controller is written again at most this often (seconds): its picture is
/// painted anew each time its words change.
pub(crate) const READOUT_EVERY: f64 = 0.1;

/// What a hand takes a handle with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// Its ray on the handle, Select held.
    Ray,
    /// Its grab ball touching the handle, Grab held.
    Grab,
    /// Select held since a press that started the tool (a sketch's region pulled with the
    /// trigger, `sketch_draw`), the grab ball's middle along the handle's line as for [`By::Grab`]
    /// ([`Handles::begin_held`]).
    Trigger,
}

impl By {
    fn name(self) -> &'static str {
        match self {
            By::Ray => "ray",
            By::Grab => "grab",
            By::Trigger => "trigger",
        }
    }
}

/// A hand on a handle: which one, where, and for an outline which way its line runs there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hit {
    field: Field,
    on: On,
    tangent: Option<[f64; 3]>,
}

/// What a hand is on: with its ray, and with its grab ball.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Hover {
    ray: Option<Hit>,
    touch: Option<Hit>,
}

/// How a handle stands in the room.
#[derive(Clone, Debug, PartialEq)]
enum Look {
    Arrow(Arrow),
    /// The closed lines drawn (already [`maths::OUTLINE_OFFSET`] outside the boundary), and the
    /// way the outline's plane faces.
    Outline {
        loops: Vec<Vec<[f64; 3]>>,
        normal: [f64; 3],
    },
}

/// A handle as the frame shows it.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    field: Field,
    label: &'static str,
    locked: bool,
    /// The value as the readout shows it.
    text: String,
    /// Its number, in its field's unit (`None`: a formula).
    value: Option<f64>,
    look: Look,
    /// A ray is on it, a grab ball touches it, or a hand holds it.
    hot: bool,
    /// An arrow pushed in (a Fillet's or a Chamfer's): it stands behind its point
    /// ([`behind_its_point`]).
    pushed: bool,
}

/// A handle a hand is pulling.
#[derive(Clone, Debug)]
struct Pull {
    hand: usize,
    by: By,
    field: Field,
    /// The handle's line in the design: a point of it and its direction (length 1).
    base: [f64; 3],
    axis: [f64; 3],
    drag: Drag,
    /// What the value is kept within, as the handle last said ([`Handle::limits`]): a handle that
    /// says otherwise while it is pulled bounds the pull again (a size found too large to make).
    limits: (f64, f64),
    /// The field's number as typed when the handle was taken: its unit and decimal mark.
    literal: Literal,
    /// The value the dialog holds from this pull, and when it was written (seconds).
    written: f64,
    wrote_at: f64,
    /// The readout's words (the level's step and the snap, [`caption`]), and when they were last
    /// made (seconds).
    readout: Option<String>,
    readout_at: f64,
}

/// What a frame gives the handles ([`Handles::step`]).
pub(crate) struct Step<'a> {
    /// The setting: "Handles on the model".
    pub enabled: bool,
    /// Where the model is in the room, once placed.
    pub transform: Option<&'a Transform>,
    pub hands: &'a [HandInput; 2],
    /// Each hand's ray may be on a handle: the hand is free and its ray is not on the belt or a
    /// window; and how far the ray reaches (metres).
    pub rays: [bool; 2],
    pub ray_length: [f64; 2],
    /// Each hand's grab ball, where it may touch a handle: its middle and radius in the room.
    pub balls: [Option<([f64; 3], f64)>; 2],
    /// The frame's time (seconds).
    pub now: f64,
}

/// What a frame of the handles did: what each hand feels, and what to say at its controller.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Stepped {
    pub pulses: [Option<Pulse>; 2],
    pub said: [Option<String>; 2],
}

/// The handles between frames.
#[derive(Default)]
pub(crate) struct Handles {
    /// The open dialog's handles, as the app describes them (what its picks give them is kept).
    described: vr_handles::Handles,
    enabled: bool,
    shown: Vec<Shown>,
    hover: [Hover; 2],
    /// A press taken on a handle this frame, for [`Handles::step`] to start the pull.
    pending: Option<(usize, By)>,
    /// A pull begun from outside ([`Handles::begin`]): the hand, holding its grip, and the field
    /// whose handle it pulls once the dialog has it.
    begun: Option<(usize, Field)>,
    /// Begun by the trigger held ([`Handles::begin_held`]): where the hand's grab ball was in the
    /// room as the trigger went down, the value counting from there.
    begun_held: Option<[f64; 3]>,
    pull: Option<Pull>,
    /// Each hand's Select and Grab held, as read before they were taken ([`Handles::take`]).
    select: [bool; 2],
    grab: [bool; 2],
    /// Each hand's Select and Grab are the handles': read as let go by everything else.
    own_select: [bool; 2],
    own_grab: [bool; 2],
    /// How far along each hand's ray the handle it is on (or pulls) is (metres).
    reach: [Option<f64>; 2],
    /// The value standing at the handle a hand pulls or is on (`labels`), as the last step found it.
    label: Option<crate::labels::Label>,
    /// The snapping's centre (powers of ten from the normal step), as the frame last gave it
    /// ([`Handles::set_centre`]).
    centre: i32,
    /// Each arrow shown, by its field: whether it points against its axis (its value is below
    /// nothing: the hand pushed through) and how far it has turned over to that (0 to 1,
    /// `maths::Arrow::turned`); and when the frame before was (seconds).
    flips: Vec<(Field, bool, f64)>,
    flipped_at: f64,
    /// The pull is ended this frame by its hand's A or X ([`Handles::commit`]).
    ending: bool,
}

/// A handle's unit as the pull's maths takes it.
fn quantity(unit: Unit) -> Quantity {
    match unit {
        Unit::Length { mm } => Quantity::Length { mm },
        Unit::Angle { degrees } => Quantity::Angle { degrees },
    }
}

/// A hand's name in `vr.state`.
fn hand_name(i: usize) -> &'static str {
    if i == 0 { "left" } else { "right" }
}

impl Handles {
    /// The snapping's centre from now on (powers of ten from the normal step,
    /// `scrub::Quantity::grid`): a pull's snapped value keeps to the grid it gives.
    pub(crate) fn set_centre(&mut self, centre: i32) {
        self.centre = centre;
    }

    /// Hand `i`'s Select and Grab this frame, as read: a press on the handle the hand was on
    /// last frame takes it (Select with its ray on one, Grab with its grab ball touching one).
    /// While a hand pulls a handle its Select and Grab are the pull's, and the other hand's
    /// Select too (held, it snaps the value). Taken, they read let go to everything else, until
    /// they are let go. The other hand's Grab is never taken: it holds and moves the model during
    /// a pull as ever.
    pub(crate) fn take(&mut self, i: usize, select: &mut Button, grab: &mut Button) {
        if i >= 2 {
            return;
        }
        self.select[i] = select.down;
        self.grab[i] = grab.down;
        if self.pull.is_none() && self.pending.is_none() {
            let hover = self.hover[i];
            if select.pressed && hover.ray.is_some() {
                self.pending = Some((i, By::Ray));
            } else if grab.pressed && hover.touch.is_some() {
                self.pending = Some((i, By::Grab));
            }
        }
        let puller = self.pull.as_ref().map(|p| p.hand.min(1)).or(self.pending.map(|(hand, _)| hand.min(1))).or(self.begun.map(|(hand, _)| hand));
        self.own_select[i] = puller.is_some() || (self.own_select[i] && select.down);
        self.own_grab[i] = puller == Some(i) || (self.own_grab[i] && grab.down);
        if self.own_select[i] {
            *select = Button::default();
        }
        if self.own_grab[i] {
            *grab = Button::default();
        }
    }

    /// Whether hand `i`'s grip is the handles' ([`Handles::take`]), or its grab ball touches one:
    /// its Grab going on is then no other gesture's.
    pub(crate) fn holds_grip(&self, i: usize) -> bool {
        self.own_grab.get(i).copied().unwrap_or(false) || self.hover.get(i).is_some_and(|h| h.touch.is_some())
    }

    /// Whether a hand pulls a handle: both sticks are then the pull's.
    pub(crate) fn pulling(&self) -> bool {
        self.pull.is_some()
    }

    /// Whether hand `i` pulls a handle (or is about to, a pull begun from outside).
    pub(crate) fn pulls(&self, i: usize) -> bool {
        self.pull.as_ref().is_some_and(|p| p.hand.min(1) == i) || self.begun.is_some_and(|(hand, _)| hand == i)
    }

    /// The pulling hand's A (right) or X (left) while it holds the pull: the value is taken where
    /// the hand is this frame and the pull ends, as if let go (the next step writes it); its
    /// trigger or grip then holds nothing until let go. The tool's OK is not asked: a later A or Y
    /// does that. A pull begun from outside that has no handle yet is given up.
    pub(crate) fn commit(&mut self, i: usize) {
        if self.pull.as_ref().is_some_and(|p| p.hand.min(1) == i) {
            self.ending = true;
        }
        if self.begun.is_some_and(|(hand, _)| hand == i) {
            self.begun = None;
            self.begun_held = None;
        }
    }

    /// Hand `hand`, holding its grip, pulls the open dialog's `field` handle from now on, as if
    /// its grab ball had taken it: for a tool just started by pulling something out of the design
    /// with that hand. The dialog's arrows stand over `stand` (the design's units: where the hand
    /// took hold, `vr_handles::Handles::stand_at`), and the pull starts with the handle where the
    /// hand is now, so what the tool makes is under the hand from its first frame. Tried each
    /// frame until the dialog has the handle; given up once the grip is let go.
    pub(crate) fn begin(&mut self, hand: usize, field: Field, stand: [f64; 3]) {
        self.described.stand_at(Some(stand));
        self.begun = Some((hand.min(1), field));
        self.begun_held = None;
    }

    /// [`Handles::begin`] for a hand holding its trigger (Select) since a press, its grab ball
    /// then at `from` (the room): a sketch's region pulled with the trigger starts Extrude
    /// (`sketch_draw`). The value is the hand's way along the arrow's line since that press (its
    /// grab ball's middle, as for a grip's pull), so the hand far from the design pulls from
    /// nothing, and it goes on from there; given up once the trigger is let go.
    pub(crate) fn begin_held(&mut self, hand: usize, field: Field, stand: [f64; 3], from: [f64; 3]) {
        self.begin(hand, field, stand);
        self.begun_held = Some(from);
    }

    /// [`Handles::begin`] with the arrow pointing along `axis` from `stand`, in place of its
    /// tool's own way (`vr_handles::Handles::point_along`): an edge or a corner pulled round
    /// starts Fillet with its arrow the way the hand pulled (`round`).
    pub(crate) fn begin_along(&mut self, hand: usize, field: Field, stand: [f64; 3], axis: [f64; 3]) {
        self.described.point_along(Some(axis));
        self.begin(hand, field, stand);
    }

    /// Whether hand `i` holds its grip on a handle it pulls, or is about to (a pull begun from
    /// outside, waiting for its handle).
    pub(crate) fn grip_pulls(&self, i: usize) -> bool {
        let held = self.grab.get(i).copied().unwrap_or(false);
        let pulls = self.pull.as_ref().is_some_and(|p| p.hand == i && p.by == By::Grab);
        held && (pulls || self.begun.is_some_and(|(hand, _)| hand == i))
    }

    /// The open Fillet becomes a Chamfer or the Chamfer a Fillet, its edges and size kept
    /// (`vr_handles::Handles::switch_blend`): what it is now (`Some(true)` a chamfer).
    pub(crate) fn switch_blend(&mut self, app: &mut SolveApp) -> Option<bool> {
        self.described.switch_blend(app)
    }

    /// The headset's tangent-chain preset for the open Fillet or Chamfer, each frame
    /// (`vr_handles::Handles::follow_chain`): whether its box was changed now.
    pub(crate) fn follow_chain(&mut self, app: &mut SolveApp, automatic: bool) -> bool {
        self.described.follow_chain(app, automatic)
    }

    /// Whether a pull begun from outside still waits for its handle ([`Handles::begin`]).
    #[cfg(test)]
    pub(crate) fn beginning(&self) -> bool {
        self.begun.is_some()
    }

    /// The hand whose stick picks the level and whose trigger snaps, while the other pulls a
    /// handle (its grip stays its own: it moves the model).
    pub(crate) fn modifier(&self) -> Option<usize> {
        self.pull.as_ref().map(|p| 1 - p.hand.min(1))
    }

    /// Whether hand `i`'s ray is the handles' this frame (on one, or a pull runs): it is then not
    /// the design's pointer.
    pub(crate) fn on(&self, i: usize) -> bool {
        self.pull.is_some() || self.hover.get(i).is_some_and(|h| h.ray.is_some())
    }

    /// The handle hand `i`'s ray is on with none pulled, as the last frame found it: its field and
    /// the field's label in the dialog (a locked one too: a size said to it is refused as a pull
    /// is).
    pub(crate) fn pointed(&self, i: usize) -> Option<(Field, &'static str)> {
        if self.pull.is_some() || self.pending.is_some() || self.begun.is_some() {
            return None;
        }
        let hit = self.hover.get(i)?.ray?;
        self.shown.iter().find(|x| x.field == hit.field).map(|x| (x.field, x.label))
    }

    /// How far along hand `i`'s ray the handle it is on, or pulls by its ray, is (metres): the
    /// ray is drawn to there.
    pub(crate) fn reach(&self, i: usize) -> Option<f64> {
        self.reach.get(i).copied().flatten()
    }

    /// Everything is let go (the headset was taken off, the session ends): a pull ends where its
    /// last written value left the dialog.
    pub(crate) fn let_go(&mut self) {
        *self = Handles { described: std::mem::take(&mut self.described), ..Handles::default() };
    }

    /// One frame: the open dialog's handles are stood in the room; a press [`Handles::take`] took
    /// starts a pull (a locked handle refuses, saying why); the hand pulling moves its value, the
    /// other hand's stick and trigger setting the level and the snap, and the value is written into
    /// the dialog at its pace and when the handle is let go; each free hand's ray and grab ball
    /// are tried on the handles for the next frame's press.
    pub(crate) fn step(&mut self, app: &mut SolveApp, s: Step<'_>) -> Stepped {
        let mut out = Stepped::default();
        self.enabled = s.enabled;
        let Some(transform) = s.transform.filter(|_| s.enabled) else {
            self.let_go();
            self.enabled = s.enabled;
            // No handles are shown: none stands where a hand took hold when they come back.
            self.described.stand_at(None);
            self.described.point_along(None);
            return out;
        };
        let handles = self.described.describe(app);
        // The pull going on.
        if let Some(pull) = self.pull.as_mut() {
            let other = 1 - pull.hand.min(1);
            // Ended by the hand's A or X ([`Handles::commit`]) as by letting go.
            let held = match pull.by {
                By::Ray | By::Trigger => self.select[pull.hand.min(1)],
                By::Grab => self.grab[pull.hand.min(1)],
            } && !std::mem::take(&mut self.ending);
            // Its handle is gone (the dialog closed, its picks or its field changed under it):
            // the pull ends with what was written.
            let limits = handles.iter().find(|h| h.field == pull.field && !h.locked()).map(|h| h.limits);
            if let Some(limits) = limits {
                // Bounded otherwise since it was taken (the largest size the tool can make, found
                // as the hand pulled): the value stops there, the hand going on past it.
                if limits != pull.limits {
                    pull.drag.bound(limits);
                    pull.limits = limits;
                }
            }
            if limits.is_none() {
                self.pull = None;
            } else {
                let at = along(transform, &s, pull.hand, pull.by, pull.base, pull.axis);
                let stick = s.hands.get(other).map_or(0.0, |h| h.stick[1]);
                let moved_centre = pull.drag.set_centre(self.centre);
                // The other hand's trigger held snaps: a tick in the pulling hand at each step.
                match pull.drag.update(at, stick, self.select[other]).or(moved_centre) {
                    Some(Felt::Stepped) => out.pulses[pull.hand.min(1)] = Some(STEPPED),
                    Some(Felt::Level) => out.pulses = [Some(LEVEL); 2],
                    Some(Felt::Started) | None => {}
                }
                let value = pull.drag.value();
                let wait = if vr_handles::busy(app) { WRITE_BUSY } else { WRITE_EVERY };
                if value != pull.written
                    && (!held || s.now - pull.wrote_at >= wait)
                    && vr_handles::drive(app, pull.field, value, pull.drag.precision())
                {
                    pull.written = value;
                    pull.wrote_at = s.now;
                }
                if s.now - pull.readout_at >= READOUT_EVERY || !held {
                    pull.readout = caption(&pull.literal, &pull.drag);
                    pull.readout_at = s.now;
                }
                if !held {
                    self.pull = None;
                }
            }
        }
        // A press taken on a handle: the pull starts from where the hand and the value are.
        if let Some((hand, by)) = self.pending.take().filter(|_| self.pull.is_none()) {
            let hit = match by {
                By::Ray => self.hover[hand.min(1)].ray,
                By::Grab | By::Trigger => self.hover[hand.min(1)].touch,
            };
            if let Some(handle) = hit.and_then(|hit| handles.iter().find(|h| h.field == hit.field).zip(Some(hit))) {
                match start(transform, &s, hand, by, handle.0, &handle.1, s.now) {
                    Ok(pull) => {
                        out.pulses[hand.min(1)] = Some(STARTED);
                        self.pull = Some(pull);
                    }
                    // A formula is typed, never pulled.
                    Err(true) => {
                        out.pulses[hand.min(1)] = Some(REFUSED);
                        out.said[hand.min(1)] = Some(solidcraft_ui_text::tr("vr.scrub_formula").to_string());
                    }
                    Err(false) => {}
                }
            }
        }
        // A pull begun from outside: once the dialog has the handle, it goes on from where the
        // hand is. Let go before that, nothing is pulled.
        if let Some((hand, field)) = self.begun.filter(|_| self.pull.is_none()) {
            let held = if self.begun_held.is_some() { self.select[hand] } else { self.grab[hand] };
            if !held {
                self.begun = None;
            } else if let Some(handle) = handles.iter().find(|h| h.field == field) {
                self.begun = None;
                match begin(transform, &s, hand, handle, self.begun_held.take(), s.now) {
                    Ok(pull) => {
                        out.pulses[hand] = Some(STARTED);
                        self.pull = Some(pull);
                    }
                    Err(true) => {
                        out.pulses[hand] = Some(REFUSED);
                        out.said[hand] = Some(solidcraft_ui_text::tr("vr.scrub_formula").to_string());
                    }
                    Err(false) => {}
                }
            }
        }
        // The handles in the room, the pulled one where the hand has it now.
        let pulled = self.pull.as_ref().map(|p| (p.field, p.drag.value()));
        self.shown =
            handles.iter().filter_map(|h| shown(transform, h, pulled.filter(|(field, _)| *field == h.field).map(|(_, value)| value))).collect();
        // An arrow points the way the hand pulls: with its axis while its value is above nothing,
        // against it once the value is below (a distance pushed through to the other side), and
        // it turns over as the value passes nothing. One first shown below nothing starts turned.
        let dt = (s.now - std::mem::replace(&mut self.flipped_at, s.now)).clamp(0.0, 0.1);
        self.flips.retain(|(field, ..)| self.shown.iter().any(|x| x.field == *field));
        // One pushed in (a Fillet's or a Chamfer's) never turns: its size stops above nothing.
        for x in self.shown.iter_mut().filter(|x| !x.pushed) {
            let (Look::Arrow(arrow), Some(value)) = (&mut x.look, x.value) else { continue };
            let k = match self.flips.iter().position(|(field, ..)| *field == x.field) {
                Some(k) => k,
                None => {
                    self.flips.push((x.field, value < 0.0, if value < 0.0 { 1.0 } else { 0.0 }));
                    self.flips.len() - 1
                }
            };
            let Some((_, against, turn)) = self.flips.get_mut(k) else { continue };
            if value != 0.0 {
                *against = value < 0.0;
            }
            let step = dt / maths::FLIP_SECONDS;
            *turn = if *against { (*turn + step).min(1.0) } else { (*turn - step).max(0.0) };
            *arrow = arrow.turned(*turn);
        }
        // What each hand is on: the pulling hand its handle, the other nothing; else what its ray
        // and its grab ball find.
        let before = self.hover;
        self.reach = [None; 2];
        for (i, was) in before.into_iter().enumerate() {
            let hover = match self.pull.as_ref() {
                Some(_) => Hover::default(),
                None => self.find(&s, i),
            };
            self.hover[i] = hover;
            self.reach[i] = hover.ray.map(|hit| hit.on.along);
            let came = |now: Option<Hit>, was: Option<Hit>| now.is_some_and(|n| was.is_none_or(|w| w.field != n.field));
            if out.pulses[i].is_none() && (came(hover.ray, was.ray) || came(hover.touch, was.touch)) {
                out.pulses[i] = Some(super::ONTO_PART);
            }
        }
        // The ray that pulls is drawn as far as the handle it pulls.
        if let Some(pull) = self.pull.as_ref().filter(|p| p.by == By::Ray) {
            let hand = pull.hand.min(1);
            let at = self.shown.iter().find(|x| x.field == pull.field).and_then(|x| match &x.look {
                Look::Arrow(arrow) => Some(arrow.foot),
                Look::Outline { .. } => None,
            });
            let aim = s.hands.get(hand).and_then(|h| h.aim).and_then(|aim| Some((aim.position, aim.axes()?)));
            self.reach[hand] = at
                .zip(aim)
                .map(|(at, (from, [_, _, back]))| -(0..3).map(|k| (at[k] - from[k]) * back[k]).sum::<f64>())
                .filter(|r| r.is_finite() && *r > 0.0);
        }
        let hot = |field: Field| {
            self.pull.as_ref().is_some_and(|p| p.field == field)
                || self.hover.iter().any(|h| [h.ray, h.touch].iter().flatten().any(|hit| hit.field == field))
        };
        let lit: Vec<bool> = self.shown.iter().map(|x| !x.locked && hot(x.field)).collect();
        for (x, hot) in self.shown.iter_mut().zip(lit) {
            x.hot = hot;
            if let Look::Arrow(arrow) = &mut x.look {
                let size = if hot { maths::HOT_GROW } else { 1.0 };
                // One pushed in grows backward, its tip staying where it points.
                let back = if x.pushed { maths::ARROW_LENGTH * (size - arrow.size) } else { 0.0 };
                arrow.foot = [0, 1, 2].map(|k| arrow.foot[k] - arrow.axis[k] * back);
                arrow.size = size;
            }
        }
        self.label = self.label_of(transform, &handles, &s);
        out
    }

    /// The value standing at the handle a hand pulls (lit, its words as the field would write
    /// the value now, clear of the grab ball pulling it), else at the one a hand's ray or grab
    /// ball is on (its value as the field holds it): beside the middle of an arrow, along it; at
    /// an outline, beside the point of it the hand took or is on, along the outline there (while
    /// pulled, that point where the lean has taken it). `None` while no hand is on a handle.
    fn label_of(&self, transform: &Transform, handles: &[Handle], s: &Step<'_>) -> Option<crate::labels::Label> {
        let middle = |arrow: &Arrow| {
            let tip = arrow.tip();
            [0, 1, 2].map(|k| (arrow.foot[k] + tip[k]) * 0.5)
        };
        let ball = |hand: usize| s.balls.get(hand).copied().flatten().map(|(centre, _)| centre);
        if let Some(pull) = &self.pull {
            let x = self.shown.iter().find(|x| x.field == pull.field)?;
            let text = scrub_text(pull.drag.value(), pull.drag.precision(), &pull.literal);
            let avoid = if pull.by == By::Ray { None } else { ball(pull.hand) };
            let (at, along) = match &x.look {
                Look::Arrow(arrow) => (middle(arrow), Some(arrow.axis)),
                Look::Outline { normal, .. } => {
                    // The point taken, moved out as far as the lean has moved the outline.
                    let handle = handles.iter().find(|h| h.field == pull.field)?;
                    let (Shape::Outline { height, .. }, Unit::Angle { degrees }) = (&handle.shape, handle.unit) else { return None };
                    let lean = |v: f64| height * (v * degrees).clamp(-89.0, 89.0).to_radians().tan();
                    let moved = lean(pull.drag.value()) - lean(pull.literal.number);
                    let at = transform.apply([0, 1, 2].map(|k| pull.base[k] + pull.axis[k] * moved));
                    let outward = sub(transform.apply([0, 1, 2].map(|k| pull.base[k] + pull.axis[k])), transform.apply(pull.base));
                    // Along the outline there: square to the way it is pulled, in its plane.
                    let along = [
                        normal[1] * outward[2] - normal[2] * outward[1],
                        normal[2] * outward[0] - normal[0] * outward[2],
                        normal[0] * outward[1] - normal[1] * outward[0],
                    ];
                    (at, Some(along))
                }
            };
            return Some(crate::labels::Label { text, at, along, avoid, lit: true, pinned: None });
        }
        let (hand, hit, touching) =
            [1, 0].into_iter().find_map(|i| self.hover[i].ray.map(|hit| (i, hit, false)).or(self.hover[i].touch.map(|hit| (i, hit, true))))?;
        let x = self.shown.iter().find(|x| x.field == hit.field)?;
        let (at, along) = match &x.look {
            Look::Arrow(arrow) => (middle(arrow), Some(arrow.axis)),
            Look::Outline { .. } => (hit.on.at, hit.tangent),
        };
        Some(crate::labels::Label { text: x.text.clone(), at, along, avoid: if touching { ball(hand) } else { None }, lit: false, pinned: None })
    }

    /// The value standing at the handle a hand pulls or is on, for the room (`labels`).
    pub(crate) fn label(&self) -> Option<crate::labels::Label> {
        self.label.clone()
    }

    /// What hand `i`'s ray and grab ball are on among the handles shown: for each the handle it
    /// is nearest, for the reach it had.
    fn find(&self, s: &Step<'_>, i: usize) -> Hover {
        let nearest = |hits: Vec<Hit>| hits.into_iter().min_by(|a, b| a.on.nearness.total_cmp(&b.on.nearness));
        let ray =
            s.hands.get(i).and_then(|h| h.aim).filter(|_| s.rays.get(i).copied().unwrap_or(false)).and_then(|aim| Some((aim.position, aim.axes()?)));
        let ray = ray.and_then(|(from, [_, _, back])| {
            let toward = back.map(|v| -v);
            let most = s.ray_length.get(i).copied().unwrap_or(f64::INFINITY);
            let hits = self.shown.iter().filter_map(|x| x.ray(from, toward)).filter(|hit| hit.on.along <= most).collect();
            nearest(hits)
        });
        let touch = s
            .balls
            .get(i)
            .copied()
            .flatten()
            .and_then(|(centre, radius)| nearest(self.shown.iter().filter_map(|x| x.touched(centre, radius)).collect()));
        Hover { ray, touch }
    }

    /// The readout at a controller: the hand it stands at and its words. While a hand pulls, at
    /// that hand: the level's step and whether it snaps ("Step 10 mm · snap", `labels::step_hint`),
    /// when it is not the middle level unsnapped; the value itself stands at the handle
    /// ([`Handles::label`]). `None` otherwise.
    pub(crate) fn readout(&self) -> Option<(usize, String)> {
        self.pull.as_ref().and_then(|pull| pull.readout.clone().map(|words| (pull.hand.min(1), words)))
    }

    /// The handles' triangles in the room: each arrow and outline in `accent` (linear light),
    /// brighter while a hand is on it and brighter still while one holds it; a locked one in
    /// `locked`. Outlines are turned toward `head`.
    pub(crate) fn vertices(&self, head: Option<[f64; 3]>, accent: [f32; 3], locked: [f32; 3]) -> Vec<Vertex> {
        let mut out = Vec::new();
        let head = head.unwrap_or([0.0, 1.6, 0.0]);
        let mut arrows = 0;
        let mut pieces = 0;
        for x in &self.shown {
            let held = self.pull.as_ref().is_some_and(|p| p.field == x.field);
            let colour = match (x.locked, x.hot, held) {
                (true, ..) => locked,
                // Held: most of the way to white; a hand on it: nearly half the way.
                (false, _, true) => accent.map(|c| c + (1.0 - c) * 0.75),
                (false, true, false) => accent.map(|c| c + (1.0 - c) * 0.45),
                (false, false, false) => accent,
            };
            match &x.look {
                Look::Arrow(arrow) if arrows < maths::MAX_ARROWS => {
                    arrows += 1;
                    arrow.mesh(&mut out, colour);
                }
                Look::Arrow(_) => {}
                Look::Outline { loops, .. } => {
                    let half = maths::OUTLINE_HALF_WIDTH * if x.hot { 1.8 } else { 1.0 };
                    for points in loops {
                        if pieces + points.len() > maths::MAX_OUTLINE_SEGMENTS {
                            break;
                        }
                        pieces += points.len();
                        maths::loop_mesh(&mut out, points, head, half, colour);
                    }
                }
            }
        }
        out.truncate(maths::MAX_VERTICES);
        out
    }

    /// The handles as `vr.state` reports them: whether they are on, each handle shown (its field
    /// and label, its kind, where it is in the room and which way it is pulled, its value and
    /// words, whether it is locked, the hands whose ray is on it, whose grab ball touches it and
    /// the hand holding it), the pull going on (the hand, by its ray or its grab, the value, its
    /// words, the level, its step, the gain, whether it snaps, the other hand, what the dialog
    /// was last written) and the readout at the controller.
    pub(crate) fn json(&self) -> Value {
        let hands = |on: &dyn Fn(&Hover) -> Option<Hit>, field: Field| -> Vec<&'static str> {
            (0..2).filter(|i| on(&self.hover[*i]).is_some_and(|hit| hit.field == field)).map(hand_name).collect()
        };
        let shown: Vec<Value> = self
            .shown
            .iter()
            .map(|x| {
                let pull = self.pull.as_ref().filter(|p| p.field == x.field);
                let mut v = json!({
                    "field": x.field.name(),
                    "label": x.label,
                    "value": x.value,
                    "text": x.text,
                    "locked": x.locked,
                    "hot": x.hot,
                    "hovered_by": hands(&|h| h.ray, x.field),
                    "touched_by": hands(&|h| h.touch, x.field),
                    "held_by": pull.map(|p| hand_name(p.hand)),
                    "level": pull.map(|p| p.drag.level().name()),
                    "snap": pull.map(|p| p.drag.snapping()),
                });
                let place = match &x.look {
                    Look::Arrow(arrow) => json!({"kind": "linear", "at": arrow.foot, "tip": arrow.tip(), "axis": arrow.axis}),
                    Look::Outline { loops, normal } => {
                        // A point of it to aim at, and the way it is pulled there.
                        let first = loops.iter().find(|l| l.len() >= 2);
                        let ends = first.and_then(|l| l.first().copied().zip(l.get(1).copied()));
                        let at = ends.map(|(a, b)| [0, 1, 2].map(|k| (a[k] + b[k]) * 0.5));
                        let outward = ends.and_then(|(a, b)| outward(sub(b, a), *normal));
                        let points = loops.iter().map(Vec::len).sum::<usize>();
                        json!({"kind": "outline", "at": at, "outward": outward, "axis": normal, "loops": loops.len(), "points": points})
                    }
                };
                if let (Some(v), Some(place)) = (v.as_object_mut(), place.as_object()) {
                    v.extend(place.clone());
                }
                v
            })
            .collect();
        let pull = self.pull.as_ref().map(|p| {
            json!({
                "hand": hand_name(p.hand),
                "by": p.by.name(),
                "field": p.field.name(),
                "value": p.drag.value(),
                "text": scrub_text(p.drag.value(), p.drag.precision(), &p.literal),
                "level": p.drag.level().name(),
                "step": p.drag.step(),
                "gain": p.drag.gain(),
                "snap": p.drag.snapping(),
                "modifier": hand_name(1 - p.hand.min(1)),
                "written": p.written,
            })
        });
        json!({
            "enabled": self.enabled,
            "shown": shown,
            "pull": pull,
            "readout": self.readout().map(|(hand, text)| json!({"hand": hand_name(hand), "text": text})),
            "label": self.label.as_ref().map(|l| json!({"text": l.text, "at": l.at, "along": l.along, "lit": l.lit})),
            "taken": {
                "select": [self.own_select[0], self.own_select[1]],
                "grab": [self.own_grab[0], self.own_grab[1]],
            },
        })
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The way an outline's piece running along `tangent` is pulled outward, the outline's plane
/// facing `normal` (the material on the piece's left going round it): tangent × normal, at
/// length 1. `None` where they give no direction.
fn outward(tangent: [f64; 3], normal: [f64; 3]) -> Option<[f64; 3]> {
    let c = [
        tangent[1] * normal[2] - tangent[2] * normal[1],
        tangent[2] * normal[0] - tangent[0] * normal[2],
        tangent[0] * normal[1] - tangent[1] * normal[0],
    ];
    let length = c.iter().map(|v| v * v).sum::<f64>().sqrt();
    (length.is_finite() && length > 1e-9).then(|| c.map(|v| v / length))
}

impl Shown {
    /// Whether the ray from `from` along `toward` is on it, and where.
    fn ray(&self, from: [f64; 3], toward: [f64; 3]) -> Option<Hit> {
        match &self.look {
            Look::Arrow(arrow) => arrow.ray(from, toward).map(|on| Hit { field: self.field, on, tangent: None }),
            Look::Outline { loops, .. } => loops
                .iter()
                .filter_map(|points| maths::loop_ray(points, from, toward))
                .min_by(|a, b| a.on.nearness.total_cmp(&b.on.nearness))
                .map(|found| Hit { field: self.field, on: found.on, tangent: Some(found.tangent) }),
        }
    }

    /// Whether a ball of `radius` at `centre` touches it, and where.
    fn touched(&self, centre: [f64; 3], radius: f64) -> Option<Hit> {
        match &self.look {
            Look::Arrow(arrow) => arrow.touched(centre, radius).map(|on| Hit { field: self.field, on, tangent: None }),
            Look::Outline { loops, .. } => loops
                .iter()
                .filter_map(|points| maths::loop_touch(points, centre, radius))
                .min_by(|a, b| a.on.nearness.total_cmp(&b.on.nearness))
                .map(|found| Hit { field: self.field, on: found.on, tangent: Some(found.tangent) }),
        }
    }
}

/// `handle` as it stands in the room with the model placed by `transform`: an arrow a fixed size
/// whatever the model's scale, an outline [`maths::OUTLINE_OFFSET`] outside its boundary (thinned
/// to what is drawn). `pulled`: the value a hand has it at now, ahead of what the dialog holds, so
/// the handle stays under the hand between two writes. `None` for a handle that has no place.
fn shown(transform: &Transform, handle: &Handle, pulled: Option<f64>) -> Option<Shown> {
    let held = handle.number.as_ref().map(|n| n.number);
    let turned = |v: [f64; 3]| [0, 1, 2].map(|k| transform.axes[0][k] * v[0] + transform.axes[1][k] * v[1] + transform.axes[2][k] * v[2]);
    let mut pushed = false;
    let look = match &handle.shape {
        Shape::Arrow { at, axis, reach, pushed: behind } => {
            // Ahead of the dialog by what the hand has pulled since it was last written.
            let ahead = pulled.zip(held).map_or(0.0, |(now, was)| (now - was) * reach);
            let at = [0, 1, 2].map(|k| at[k] + axis[k] * ahead);
            let arrow = Arrow::at(transform.apply(at), turned(*axis), false)?;
            pushed = *behind;
            // Pushed in: it stands behind its point, its tip a lift short of it.
            Look::Arrow(if pushed { behind_its_point(arrow) } else { arrow })
        }
        Shape::Outline { loops, normal, height } => {
            let unit = match handle.unit {
                Unit::Angle { degrees } => degrees,
                Unit::Length { .. } => 1.0,
            };
            let lean = |value: f64| height * (value * unit).clamp(-89.0, 89.0).to_radians().tan();
            let ahead = pulled.zip(held).map_or(0.0, |(now, was)| lean(now) - lean(was));
            // Outside the boundary by a fixed width in the room.
            let out = ahead + maths::OUTLINE_OFFSET / transform.scale;
            let loops: Vec<Vec<[f64; 3]>> = loops
                .iter()
                .map(|l| l.points.iter().zip(&l.outward).map(|(p, o)| transform.apply([0, 1, 2].map(|k| p[k] + o[k] * out))).collect())
                .collect();
            let loops = maths::thinned(&loops, maths::MAX_OUTLINE_SEGMENTS);
            if !loops.iter().flatten().flatten().all(|v| v.is_finite()) {
                return None;
            }
            Look::Outline { loops, normal: turned(*normal) }
        }
    };
    Some(Shown {
        field: handle.field,
        label: handle.label,
        locked: handle.locked(),
        text: handle.text.clone(),
        value: pulled.or(held),
        look,
        hot: false,
        pushed,
    })
}

/// `arrow` (standing on its point, `maths::Arrow::at`) moved back along itself so its tip stands
/// a lift short of that point: an arrow pushed in, seen outside the material pointing in. Grown
/// (hot), it grows backward, its tip staying ([`Handles::step`]).
fn behind_its_point(arrow: Arrow) -> Arrow {
    let back = 2.0 * maths::ARROW_LIFT + maths::ARROW_LENGTH * arrow.size;
    Arrow { foot: [0, 1, 2].map(|k| arrow.foot[k] - arrow.axis[k] * back), ..arrow }
}

/// How far along the line through `base` along `axis` (the design's units) hand `hand` is, taking
/// a handle `by` its ray (the point of the line nearest the ray) or its grab (its grab ball's
/// middle projected onto the line). `None` while that cannot be told.
fn along(transform: &Transform, s: &Step<'_>, hand: usize, by: By, base: [f64; 3], axis: [f64; 3]) -> Option<f64> {
    match by {
        By::Ray => {
            let aim = s.hands.get(hand)?.aim?;
            let (from, toward) = super::model_ray(transform, &aim)?;
            maths::ray_on_axis(from, toward, base, axis)
        }
        By::Grab | By::Trigger => {
            let (centre, _) = (*s.balls.get(hand)?)?;
            maths::on_axis(transform.to_model(centre), base, axis)
        }
    }
}

/// Hand `hand` takes `handle` `by` its ray or its grab, where it was on it (`hit`), at `now`: the
/// pull, from the value the field holds and where the hand is. `Err(true)` for a locked handle (a
/// formula), `Err(false)` for one that cannot be pulled now.
fn start(transform: &Transform, s: &Step<'_>, hand: usize, by: By, handle: &Handle, hit: &Hit, now: f64) -> Result<Pull, bool> {
    let literal = handle.number.clone().ok_or(true)?;
    let quantity = quantity(handle.unit);
    let (base, axis, drag) = match &handle.shape {
        Shape::Arrow { at, axis, reach, .. } => {
            let at_hand = along(transform, s, hand, by, *at, *axis);
            (*at, *axis, Drag::linear(literal.number, quantity, handle.limits, *reach, at_hand))
        }
        Shape::Outline { normal, height, .. } => {
            // Pulled across the piece the hand is on, in the outline's plane, from the point of
            // it the hand took.
            let base = transform.to_model(hit.on.at);
            let axis = hit.tangent.map(|t| transform.direction_to_model(t)).and_then(|t| outward(t, *normal)).ok_or(false)?;
            let at_hand = along(transform, s, hand, by, base, axis);
            (base, axis, Drag::lean(literal.number, quantity, handle.limits, *height, at_hand))
        }
    };
    let drag = drag.ok_or(false)?;
    let readout = caption(&literal, &drag);
    let limits = handle.limits;
    Ok(Pull { hand, by, field: handle.field, base, axis, written: literal.number, wrote_at: now, readout, readout_at: now, literal, drag, limits })
}

/// Hand `hand` goes on pulling `handle` (an arrow) with its grab, without having taken it
/// ([`Handles::begin`]): the pull starts with the value that puts the arrow's point where the
/// hand's grab ball is now along the arrow's line, so the first value written is the hand's own
/// place and nothing jumps after. `Err(true)` for a locked handle (a formula), `Err(false)` for
/// one that is no arrow or cannot be pulled now. Begun by the trigger held since a press with
/// the grab ball at `held` (the room, [`Handles::begin_held`]), the value is the hand's way along
/// the line since then instead.
fn begin(transform: &Transform, s: &Step<'_>, hand: usize, handle: &Handle, held: Option<[f64; 3]>, now: f64) -> Result<Pull, bool> {
    let literal = handle.number.clone().ok_or(true)?;
    let Shape::Arrow { at, axis, reach, .. } = &handle.shape else { return Err(false) };
    let by = if held.is_some() { By::Trigger } else { By::Grab };
    let at_hand = along(transform, s, hand, by, *at, *axis).ok_or(false)?;
    // The arrow's point moves `reach` for one of the value's units: the value that has it at
    // the hand, or as far as the hand has come since the press; within the handle's limits (a
    // fillet begun at nothing starts at its least), from where the hand is.
    let value = match held {
        Some(from) => (at_hand - maths::on_axis(transform.to_model(from), *at, *axis).ok_or(false)?) / reach,
        None => literal.number + at_hand / reach,
    };
    let value = value.max(handle.limits.0).min(handle.limits.1);
    let drag = Drag::linear(value, quantity(handle.unit), handle.limits, *reach, Some(at_hand)).ok_or(false)?;
    let readout = caption(&literal, &drag);
    // Written at the next frame, whatever the pace: the dialog still holds the value it opened with.
    let wrote_at = now - WRITE_BUSY;
    let limits = handle.limits;
    Ok(Pull {
        hand,
        by,
        field: handle.field,
        base: *at,
        axis: *axis,
        written: literal.number,
        wrote_at,
        readout,
        readout_at: now,
        literal,
        drag,
        limits,
    })
}

/// The readout's words while a hand pulls: the level's step and whether the other hand's grip
/// snaps to it ("Step 1 mm · snap"; `labels::step_hint`), none at the middle level unsnapped. The
/// value itself stands at the handle ([`Handles::label`]).
fn caption(literal: &Literal, drag: &Drag) -> Option<String> {
    crate::labels::step_hint(drag.level(), drag.snapping(), drag.step(), literal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_engine::Sel;
    use solidcraft_ui_egui::dialogs::Kind;
    use solidcraft_ui_egui::scenario::Harness;
    use solidcraft_xr::view::Pose;

    const PRESSED: Button = Button { down: true, pressed: true, released: false };
    const DOWN: Button = Button { down: true, pressed: false, released: false };
    const UP: Button = Button { down: false, pressed: false, released: false };

    /// The model at real size (a millimetre of it a millimetre of the room), its origin a metre
    /// up and half a metre ahead.
    const PLACED: Transform = Transform { translation: [0.0, 1.0, -0.5], ..Transform::MILLIMETRES };

    /// An Extrude open on a 50 × 30 rectangle sketched on XY, its distance 10 mm: the app, and the
    /// arrow's point and axis in the room.
    fn extruding() -> (Harness, [f64; 3], [f64; 3]) {
        let mut h = Harness::new();
        solidcraft_ui_egui::i18n::install();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.app.run("sketch.rectangle.two_point", json!({"p0":[0,0],"p1":[50,30]})).unwrap();
        h.app.run("sketch.finish", json!({})).unwrap();
        h.settle();
        let sketch = h
            .app
            .session
            .doc
            .features
            .iter()
            .find(|f| matches!(f.kind, solidcraft_engine::doc::FeatureKind::Sketch { .. }))
            .map(|f| f.id)
            .expect("the sketch");
        h.app.session.selection = vec![Sel::Profile { sketch, index: 0 }];
        h.app.start("solid.extrude");
        set_distance(&mut h, "10 mm");
        let handles = vr_handles::describe(&h.app);
        let Shape::Arrow { at, axis, .. } = &handles.first().expect("the arrow").shape else { panic!("an arrow first") };
        (h, PLACED.apply(*at), *axis)
    }

    fn set_distance(h: &mut Harness, text: &str) {
        match h.app.dialog.as_mut().map(|d| &mut d.kind) {
            Some(Kind::Extrude { distance, .. }) => *distance = text.into(),
            other => panic!("Extrude is open: {other:?}"),
        }
    }

    fn distance(h: &Harness) -> String {
        match h.app.dialog.as_ref().map(|d| &d.kind) {
            Some(Kind::Extrude { distance, .. }) => distance.clone(),
            other => panic!("Extrude is open: {other:?}"),
        }
    }

    fn taper(h: &Harness) -> String {
        match h.app.dialog.as_ref().map(|d| &d.kind) {
            Some(Kind::Extrude { taper, .. }) => taper.clone(),
            other => panic!("Extrude is open: {other:?}"),
        }
    }

    /// A hand whose ray runs along the room's −X through `through`, from half a metre off, its
    /// stick at `stick` (forward is up).
    fn pointing(through: [f64; 3], stick: f32) -> HandInput {
        let quarter = std::f64::consts::FRAC_PI_4;
        let aim = Pose { position: [through[0] + 0.5, through[1], through[2]], orientation: [0.0, quarter.sin(), 0.0, quarter.cos()] };
        HandInput { stick: [0.0, stick], ..HandInput::new(Some(aim), Some(aim), 0.0, 0.0, [0.0, stick]) }
    }

    /// The point `along` metres up an arrow standing on `at` along `axis`.
    fn up(at: [f64; 3], axis: [f64; 3], along: f64) -> [f64; 3] {
        [0, 1, 2].map(|k| at[k] + axis[k] * along)
    }

    fn step(handles: &mut Handles, h: &mut Harness, hands: [HandInput; 2], balls: [Option<([f64; 3], f64)>; 2], now: f64) -> Stepped {
        handles.step(&mut h.app, Step { enabled: true, transform: Some(&PLACED), hands: &hands, rays: [true; 2], ray_length: [3.0; 2], balls, now })
    }

    /// A ray on the arrow lights it and stops there; the trigger pressed on it is the handle's
    /// (nothing else reads it), the distance follows the hand along the arrow one to one, is
    /// written into the dialog at its pace and once more when let go, and the tool stays open.
    #[test]
    fn a_ray_takes_the_arrow_and_the_distance_follows_the_hand() {
        let (mut h, at, axis) = extruding();
        let mut handles = Handles::default();
        let none = HandInput::NONE;
        // Two centimetres up the arrow's stem.
        let on = |more: f64| pointing(up(at, axis, 0.02 + more), 0.0);
        let felt = step(&mut handles, &mut h, [none, on(0.0)], [None; 2], 0.0);
        assert_eq!(felt.pulses[1], Some(crate::ONTO_PART), "onto the handle");
        assert!(handles.on(1) && !handles.on(0));
        assert!((handles.reach(1).expect("the ray stops at it") - 0.5).abs() < 1e-6);
        let state = handles.json();
        assert_eq!(state["shown"][0]["hovered_by"], json!(["right"]));
        assert_eq!(state["shown"][0]["hot"], true);
        // The value stands at the middle of the arrow (hot, so grown), along it; the controller
        // says nothing.
        let label = handles.label().expect("the value at the arrow");
        let middle = up(at, axis, maths::ARROW_LIFT + maths::ARROW_LENGTH * maths::HOT_GROW * 0.5);
        assert_eq!((label.text.as_str(), label.lit, label.along, label.avoid), ("10 mm", false, Some(axis), None));
        assert!((0..3).all(|k| (label.at[k] - middle[k]).abs() < 1e-9), "{label:?}");
        assert_eq!(handles.readout(), None);
        // The press is taken before anything else reads it; the grip is taken with it.
        let (mut select, mut grab) = (PRESSED, UP);
        handles.take(1, &mut select, &mut grab);
        assert_eq!(select, Button::default(), "Select is the handle's");
        let felt = step(&mut handles, &mut h, [none, on(0.0)], [None; 2], 0.0);
        assert_eq!(felt.pulses[1], Some(STARTED));
        assert!(handles.pulling() && handles.modifier() == Some(0));
        assert_eq!(distance(&h), "10 mm", "taken: nothing written");
        // The other hand's grip pressed now is the pull's too.
        let (mut select, mut grab) = (DOWN, UP);
        handles.take(1, &mut select, &mut grab);
        assert_eq!(select, Button::default());
        // Five millimetres up, a frame later: the arrow is ahead of the dialog.
        step(&mut handles, &mut h, [none, on(0.005)], [None; 2], 0.011);
        let state = handles.json();
        assert!((state["pull"]["value"].as_f64().unwrap() - 15.0).abs() < 1e-6, "{state}");
        assert_eq!(distance(&h), "10 mm", "not written every frame");
        assert!(
            (state["shown"][0]["at"][2].as_f64().unwrap() - (at[2] + axis[2] * (0.005 + maths::ARROW_LIFT))).abs() < 1e-6,
            "the arrow under the hand: {state}"
        );
        // Past the pace: written, as typing it.
        handles.take(1, &mut { DOWN }, &mut { UP });
        step(&mut handles, &mut h, [none, on(0.005)], [None; 2], WRITE_EVERY + 0.001);
        assert_eq!(distance(&h), "15.0 mm");
        assert_eq!(handles.json()["pull"]["written"], 15.0);
        // Pulled back below the start: negative.
        handles.take(1, &mut { DOWN }, &mut { UP });
        step(&mut handles, &mut h, [none, on(-0.0125)], [None; 2], 1.0);
        assert_eq!(distance(&h), "-2.5 mm");
        // Let go between two writes: the last value is written at once, and the tool stays.
        handles.take(1, &mut { DOWN }, &mut { UP });
        step(&mut handles, &mut h, [none, on(0.012)], [None; 2], 1.01);
        assert_eq!(distance(&h), "-2.5 mm");
        let (mut select, mut grab) = (Button { down: false, pressed: false, released: true }, UP);
        handles.take(1, &mut select, &mut grab);
        step(&mut handles, &mut h, [none, on(0.012)], [None; 2], 1.02);
        assert_eq!(distance(&h), "22.0 mm");
        assert!(!handles.pulling() && h.app.dialog.is_some());
        // Taken again, it goes on from there.
        step(&mut handles, &mut h, [none, pointing(up(at, axis, 0.012 + 0.02), 0.0)], [None; 2], 2.0);
        handles.take(1, &mut { PRESSED }, &mut { UP });
        step(&mut handles, &mut h, [none, pointing(up(at, axis, 0.012 + 0.02), 0.0)], [None; 2], 2.0);
        assert_eq!(handles.json()["pull"]["value"], 22.0);
    }

    /// While one hand pulls, the other hand's stick held forward takes the value ten times as
    /// far and held back a tenth, and its trigger snaps it to the level's grid; a change is felt
    /// in both hands, a snapped step in the pulling one. Both triggers are the pull's until let
    /// go, so neither selects on the way out; the other hand's grip is never taken: it is the
    /// model's grab during the pull.
    #[test]
    fn the_other_hand_sets_the_level_and_the_snap() {
        let (mut h, at, axis) = extruding();
        let mut handles = Handles::default();
        let on = |more: f64| pointing(up(at, axis, 0.02 + more), 0.0);
        let other = |stick: f32| HandInput { stick: [0.0, stick], ..HandInput::NONE };
        step(&mut handles, &mut h, [other(0.0), on(0.0)], [None; 2], 0.0);
        handles.take(0, &mut { UP }, &mut { UP });
        handles.take(1, &mut { PRESSED }, &mut { UP });
        step(&mut handles, &mut h, [other(0.0), on(0.0)], [None; 2], 0.0);
        // The stick forward: felt in both hands, and no jump.
        handles.take(0, &mut { UP }, &mut { UP });
        handles.take(1, &mut { DOWN }, &mut { UP });
        let felt = step(&mut handles, &mut h, [other(0.9), on(0.0)], [None; 2], 0.1);
        assert_eq!(felt.pulses, [Some(LEVEL); 2]);
        assert_eq!(handles.json()["pull"]["level"], "large");
        assert_eq!(handles.json()["pull"]["value"], 10.0);
        step(&mut handles, &mut h, [other(0.9), on(0.002)], [None; 2], 0.2);
        assert_eq!(handles.json()["pull"]["value"], 30.0, "two millimetres of hand, twenty of distance");
        assert_eq!(distance(&h), "30 mm", "kept to whole millimetres at the large level");
        // The value at the arrow, lit; the controller keeps the level's step.
        assert_eq!(handles.label().map(|l| (l.text, l.lit)), Some(("30 mm".to_string(), true)));
        assert_eq!(handles.readout(), Some((1, solidcraft_ui_text::format("vr.readout_step", &[("step", "10 mm")]))));
        // The other grip is the model's: never taken by the pull, and it snaps nothing.
        let mut grab = PRESSED;
        handles.take(0, &mut { UP }, &mut grab);
        assert_eq!(grab, PRESSED, "the other hand's grip grabs the model as ever");
        assert!(!handles.holds_grip(0));
        handles.take(1, &mut { DOWN }, &mut { UP });
        step(&mut handles, &mut h, [other(0.0), on(0.002)], [None; 2], 0.3);
        assert_eq!(handles.json()["pull"]["snap"], false, "the grip snaps nothing");
        // The other trigger: taken (it selects nothing) and the value snaps, a tick a step.
        let mut select = PRESSED;
        handles.take(0, &mut select, &mut { DOWN });
        assert_eq!(select, Button::default(), "the other hand's trigger is the pull's");
        handles.take(1, &mut { DOWN }, &mut { UP });
        let felt = step(&mut handles, &mut h, [other(0.0), on(0.002)], [None; 2], 0.4);
        assert_eq!(felt.pulses, [Some(LEVEL); 2]);
        assert_eq!(handles.json()["pull"]["snap"], true);
        handles.take(0, &mut { DOWN }, &mut { DOWN });
        handles.take(1, &mut { DOWN }, &mut { UP });
        let felt = step(&mut handles, &mut h, [other(0.0), on(0.0048)], [None; 2], 0.6);
        assert_eq!(felt.pulses, [None, Some(STEPPED)]);
        assert_eq!(handles.json()["pull"]["value"], 33.0);
        assert_eq!(handles.label().map(|l| l.text), Some("33 mm".to_string()));
        assert_eq!(handles.readout(), Some((1, solidcraft_ui_text::format("vr.readout_step_snap", &[("step", "1 mm")]))));
        assert_eq!(handles.json()["taken"], json!({"select": [true, true], "grab": [false, true]}));
        // The pull let go with the other trigger still held: that trigger stays taken until let go.
        handles.take(0, &mut { DOWN }, &mut { UP });
        handles.take(1, &mut { UP }, &mut { UP });
        step(&mut handles, &mut h, [other(0.0), on(0.0048)], [None; 2], 0.7);
        assert!(!handles.pulling());
        assert_eq!(distance(&h), "33 mm");
        let mut select = DOWN;
        handles.take(0, &mut select, &mut { UP });
        assert_eq!(select, Button::default(), "still the pull's: it selects nothing on the way out");
        let mut select = UP;
        handles.take(0, &mut select, &mut { UP });
        let mut select = PRESSED;
        handles.take(0, &mut select, &mut { UP });
        assert_eq!(select, PRESSED, "let go and pressed again: a press as ever");
    }

    /// The grab ball touching the arrow, Grab pressed: the distance follows the ball's middle
    /// along the arrow. The left hand pulls too, and the readout is then at its controller.
    #[test]
    fn the_grab_ball_takes_the_arrow_with_either_hand() {
        for hand in [1, 0] {
            let (mut h, at, axis) = extruding();
            let mut handles = Handles::default();
            // A centimetre beside the stem, three up it.
            let ball = |more: f64| {
                let p = up(at, axis, 0.03 + more);
                let mut balls = [None; 2];
                balls[hand] = Some(([p[0] + 0.01, p[1], p[2]], 0.01));
                balls
            };
            let hands = [HandInput::NONE; 2];
            let felt = step(&mut handles, &mut h, hands, ball(0.0), 0.0);
            assert_eq!(felt.pulses[hand], Some(crate::ONTO_PART));
            assert_eq!(handles.json()["shown"][0]["touched_by"], json!([hand_name(hand)]));
            assert!(handles.holds_grip(hand) && !handles.on(hand), "its ray is not on it");
            let (mut select, mut grab) = (UP, PRESSED);
            handles.take(hand, &mut select, &mut grab);
            assert_eq!(grab, Button::default(), "Grab is the handle's: it holds no model");
            step(&mut handles, &mut h, hands, ball(0.0), 0.0);
            assert_eq!(handles.json()["pull"]["by"], "grab");
            assert_eq!(handles.modifier(), Some(1 - hand));
            handles.take(hand, &mut { UP }, &mut { DOWN });
            step(&mut handles, &mut h, hands, ball(0.0073), 0.5);
            assert_eq!(distance(&h), "17.3 mm");
            // The value at the arrow, clear of the ball pulling it; nothing at the controller at
            // the middle level unsnapped.
            let label = handles.label().expect("the value at the arrow");
            assert_eq!((label.text.as_str(), label.lit, label.avoid), ("17.3 mm", true, ball(0.0073)[hand].map(|(c, _)| c)));
            assert_eq!(handles.readout(), None);
            // The ball off the arrow sideways changes nothing: only along it counts.
            let mut far = ball(0.0073);
            far[hand] = far[hand].map(|(c, r)| ([c[0] + 0.2, c[1] + 0.1, c[2]], r));
            handles.take(hand, &mut { UP }, &mut { DOWN });
            step(&mut handles, &mut h, hands, far, 1.0);
            assert_eq!(distance(&h), "17.3 mm");
            handles.take(hand, &mut { UP }, &mut { UP });
            step(&mut handles, &mut h, hands, far, 1.1);
            assert!(!handles.pulling());
        }
    }

    /// The outline at the extrusion's far end stands a little outside its boundary; a ray on it
    /// with the trigger, pulled outward by as much as the extrusion is tall, leans the walls 45°,
    /// and the taper is written as typing it.
    #[test]
    fn the_outline_pulled_outward_leans_the_walls() {
        let (mut h, at, _) = extruding();
        let mut handles = Handles::default();
        let none = HandInput::NONE;
        // The rectangle's right side (x = 50 mm), at the far end, the outline's offset outside it.
        let side = |out: f64| [PLACED.translation[0] + 0.050 + maths::OUTLINE_OFFSET + out, PLACED.translation[1] + 0.015, at[2]];
        // A ray down the room's −Z onto it, from 30 cm off: square to the outline's plane.
        let down = |out: f64| {
            let p = side(out);
            let aim = Pose { position: [p[0], p[1], p[2] + 0.3], ..Pose::IDENTITY };
            HandInput::new(Some(aim), Some(aim), 0.0, 0.0, [0.0; 2])
        };
        step(&mut handles, &mut h, [none, down(0.0)], [None; 2], 0.0);
        let state = handles.json();
        let outline = state["shown"].as_array().unwrap().iter().find(|x| x["field"] == "taper").expect("an outline");
        assert_eq!((&outline["kind"], &outline["hovered_by"]), (&json!("outline"), &json!(["right"])), "{state}");
        assert_eq!(outline["points"], 4);
        // The taper stands beside the point of the outline the ray is on, along the outline.
        let label = handles.label().expect("the taper at the outline");
        assert_eq!(label.text, "0°");
        assert!((0..3).all(|k| (label.at[k] - side(0.0)[k]).abs() < 1e-6), "{label:?}");
        let along = label.along.expect("along the outline");
        assert!(along[0].abs() < 1e-9 && along[1].abs() > 0.99, "the right side runs along y: {along:?}");
        assert_eq!(handles.readout(), None);
        handles.take(1, &mut { PRESSED }, &mut { UP });
        step(&mut handles, &mut h, [none, down(0.0)], [None; 2], 0.0);
        assert_eq!(handles.json()["pull"]["field"], "taper");
        // Outward by the extrusion's 10 mm: 45°.
        handles.take(1, &mut { DOWN }, &mut { UP });
        step(&mut handles, &mut h, [none, down(0.010)], [None; 2], 0.5);
        assert_eq!(taper(&h), "45.0°");
        // Pulled: at the point taken, gone out as far as the outline leans there.
        let label = handles.label().expect("the taper at the outline");
        assert_eq!((label.text.as_str(), label.lit), ("45.0°", true));
        assert!((0..3).all(|k| (label.at[k] - side(0.010)[k]).abs() < 1e-6), "{label:?}");
        assert!(label.along.is_some_and(|a| a[0].abs() < 1e-9 && a[2].abs() < 1e-9 && a[1].abs() > 0.0), "along y: {label:?}");
        assert_eq!(handles.readout(), None);
        // Inward past the start: a negative taper, within what the profile allows.
        handles.take(1, &mut { DOWN }, &mut { UP });
        step(&mut handles, &mut h, [none, down(-0.002)], [None; 2], 1.0);
        let inward: f64 = taper(&h).trim_end_matches('°').parse().unwrap();
        assert!((inward + (0.2_f64).atan().to_degrees()).abs() < 0.06, "{inward}");
        assert_eq!(distance(&h), "10 mm", "the distance is not the outline's");
    }

    /// Where the first handle shown stands in the room and the way it points.
    fn first_arrow(handles: &Handles) -> ([f64; 3], [f64; 3]) {
        let state = handles.json();
        let get = |key: &str| -> [f64; 3] { [0, 1, 2].map(|k| state["shown"][0][key][k].as_f64().unwrap_or(f64::NAN)) };
        (get("at"), get("axis"))
    }

    /// The arrow points the way its value goes: out with a distance, and pulled through to below
    /// nothing (a cut) it turns over within `FLIP_SECONDS` to point into the part; pulled back out
    /// it turns back. Its pick follows the turned arrow. An extrude opened below nothing points
    /// into the part at once.
    #[test]
    fn the_arrow_turns_over_as_its_value_passes_nothing() {
        let (mut h, at, axis) = extruding();
        let mut handles = Handles::default();
        let none = HandInput::NONE;
        let along = |a: [f64; 3]| (0..3).map(|k| a[k] * axis[k]).sum::<f64>();
        let on = |more: f64| pointing(up(at, axis, 0.02 + more), 0.0);
        step(&mut handles, &mut h, [none, on(0.0)], [None; 2], 0.0);
        handles.take(1, &mut { PRESSED }, &mut { UP });
        step(&mut handles, &mut h, [none, on(0.0)], [None; 2], 0.0);
        assert!(along(first_arrow(&handles).1) > 0.999, "out, with its distance");
        // Pushed through to −5 mm: it swings over, then points into the part.
        for (k, now) in [0.05, 0.15, 0.25, 0.35].into_iter().enumerate() {
            handles.take(1, &mut { DOWN }, &mut { UP });
            step(&mut handles, &mut h, [none, on(-0.015)], [None; 2], now);
            let way = along(first_arrow(&handles).1);
            if k == 0 {
                assert!(way > -0.999 && way < 0.999, "turning over, not yet round: {way}");
            }
        }
        assert!((handles.json()["pull"]["value"].as_f64().unwrap() + 5.0).abs() < 1e-6, "{}", handles.json());
        assert!(along(first_arrow(&handles).1) < -0.999, "into the part, as the cut goes");
        // Let go, the turned arrow is the one a ray takes: pulled 2 cm back out, +15 mm, it turns
        // back.
        handles.take(1, &mut { UP }, &mut { UP });
        step(&mut handles, &mut h, [none, on(-0.015)], [None; 2], 0.4);
        assert!(!handles.pulling());
        let (foot, turned) = first_arrow(&handles);
        let middle = up(foot, turned, 0.02);
        step(&mut handles, &mut h, [none, pointing(middle, 0.0)], [None; 2], 0.45);
        assert_eq!(handles.json()["shown"][0]["hovered_by"], json!(["right"]), "the turned arrow is pointed at");
        handles.take(1, &mut { PRESSED }, &mut { UP });
        step(&mut handles, &mut h, [none, pointing(middle, 0.0)], [None; 2], 0.5);
        assert!(handles.pulling());
        for now in [0.6, 0.7, 0.8, 0.9] {
            handles.take(1, &mut { DOWN }, &mut { UP });
            step(&mut handles, &mut h, [none, pointing(up(middle, axis, 0.02), 0.0)], [None; 2], now);
        }
        assert!((handles.json()["pull"]["value"].as_f64().unwrap() - 15.0).abs() < 1e-6, "{}", handles.json());
        assert!(along(first_arrow(&handles).1) > 0.999, "out again");
        // Opened below nothing: into the part from the first frame.
        let (mut h, ..) = extruding();
        set_distance(&mut h, "-4 mm");
        let mut handles = Handles::default();
        step(&mut handles, &mut h, [none, none], [None; 2], 0.0);
        assert!(along(first_arrow(&handles).1) < -0.999, "{}", handles.json());
    }

    /// A handle whose field holds a formula is shown but not pulled: a press on it is still the
    /// handle's (it clicks nothing behind it), is refused with a buzz, and says why.
    #[test]
    fn a_locked_handle_refuses_the_pull() {
        let (mut h, at, axis) = extruding();
        set_distance(&mut h, "4 mm + 6 mm");
        let mut handles = Handles::default();
        let hands = [HandInput::NONE, pointing(up(at, axis, 0.02), 0.0)];
        step(&mut handles, &mut h, hands, [None; 2], 0.0);
        let state = handles.json();
        assert_eq!(
            (&state["shown"][0]["locked"], &state["shown"][0]["hot"], &state["shown"][0]["value"]),
            (&json!(true), &json!(false), &Value::Null),
            "{state}"
        );
        let mut select = PRESSED;
        handles.take(1, &mut select, &mut { UP });
        assert_eq!(select, Button::default());
        let felt = step(&mut handles, &mut h, hands, [None; 2], 0.0);
        assert_eq!(felt.pulses[1], Some(REFUSED));
        assert_eq!(felt.said[1].as_deref(), Some("A formula: type to change it"));
        assert!(!handles.pulling());
        assert_eq!(distance(&h), "4 mm + 6 mm");
        // Held on: still not a click on the design.
        let mut select = DOWN;
        handles.take(1, &mut select, &mut { UP });
        assert_eq!(select, Button::default());
    }

    /// A pull begun from outside (a profile pulled out of the design started the Extrude): the
    /// hand holding its grip has the arrow at once, at the value that puts the arrow where the
    /// hand's ball is, written a frame later; the arrow stands over the point the hand took, not
    /// over the picks' middle, and stays there once let go. Begun with the grip let go, nothing
    /// is pulled; on a formula it is refused, as a press on the handle is.
    #[test]
    fn a_pull_begun_from_outside_goes_on_from_where_the_hand_is() {
        let (mut h, ..) = extruding();
        let mut handles = Handles::default();
        let none = HandInput::NONE;
        // The hand took hold at (10, 5) of the sketch's plane; its ball is `up` mm over it.
        let ball = |up: f64| Some((PLACED.apply([10.0, 5.0, up]), 0.01));
        let over_it = |state: &Value, up: f64| {
            let (foot, want) = (&state["shown"][0]["at"], PLACED.apply([10.0, 5.0, up]));
            (0..2).all(|k| (foot[k].as_f64().unwrap_or(f64::NAN) - want[k]).abs() < 1e-9)
                && (foot[2].as_f64().unwrap_or(f64::NAN) - want[2] - maths::ARROW_LIFT).abs() < 1e-9
        };
        handles.begin(1, Field::Primary, [10.0, 5.0, 0.0]);
        assert!(handles.beginning() && !handles.pulling());
        let mut grab = DOWN;
        handles.take(1, &mut { UP }, &mut grab);
        assert_eq!(grab, Button::default(), "the grip is the pull's: it grabs nothing");
        let felt = step(&mut handles, &mut h, [none, none], [None, ball(4.0)], 0.0);
        assert_eq!(felt.pulses[1], Some(STARTED));
        assert!(handles.pulling() && !handles.beginning() && handles.modifier() == Some(0));
        let state = handles.json();
        assert_eq!((&state["pull"]["hand"], &state["pull"]["by"]), (&json!("right"), &json!("grab")), "{state}");
        assert!((state["pull"]["value"].as_f64().expect("a value") - 4.0).abs() < 1e-6, "{state}");
        assert!(over_it(&state, 4.0), "the arrow under the hand, over the point it took: {state}");
        assert_eq!(distance(&h), "10 mm", "the dialog has it a frame later");
        handles.take(1, &mut { UP }, &mut { DOWN });
        step(&mut handles, &mut h, [none, none], [None, ball(4.0)], 0.011);
        assert_eq!(distance(&h), "4.0 mm");
        // It follows the hand from there, one to one, and through the plane.
        handles.take(1, &mut { UP }, &mut { DOWN });
        step(&mut handles, &mut h, [none, none], [None, ball(12.5)], 1.0);
        assert_eq!(distance(&h), "12.5 mm");
        handles.take(1, &mut { UP }, &mut { DOWN });
        step(&mut handles, &mut h, [none, none], [None, ball(-3.0)], 2.0);
        assert_eq!(distance(&h), "-3.0 mm");
        handles.take(1, &mut { UP }, &mut { DOWN });
        step(&mut handles, &mut h, [none, none], [None, ball(7.0)], 3.0);
        // Let go: the tool stays open, its arrow where the hand took hold.
        handles.take(1, &mut { UP }, &mut { UP });
        step(&mut handles, &mut h, [none, none], [None, ball(7.0)], 3.01);
        assert!(!handles.pulling() && h.app.dialog.is_some());
        assert_eq!(distance(&h), "7.0 mm");
        handles.take(1, &mut { UP }, &mut { UP });
        step(&mut handles, &mut h, [none, none], [None; 2], 4.0);
        assert!(over_it(&handles.json(), 7.0), "{}", handles.json());
        // Begun with the grip let go: given up, nothing pulled or written.
        handles.begin(1, Field::Primary, [10.0, 5.0, 0.0]);
        handles.take(1, &mut { UP }, &mut { UP });
        step(&mut handles, &mut h, [none, none], [None, ball(4.0)], 7.0);
        assert!(!handles.pulling() && !handles.beginning());
        assert_eq!(distance(&h), "7.0 mm");
        // On a formula: refused, saying why.
        set_distance(&mut h, "4 mm + 6 mm");
        handles.begin(1, Field::Primary, [10.0, 5.0, 0.0]);
        handles.take(1, &mut { UP }, &mut { DOWN });
        let felt = step(&mut handles, &mut h, [none, none], [None, ball(4.0)], 8.0);
        assert_eq!((felt.pulses[1], felt.said[1].as_deref()), (Some(REFUSED), Some("A formula: type to change it")));
        assert!(!handles.pulling() && !handles.beginning());
        assert_eq!(distance(&h), "4 mm + 6 mm");
    }

    /// No handles while the setting is off, the model is not placed or no dialog is open; a hand
    /// that is not free, or whose ray is on a window, is on none; a press on none is not taken; a
    /// pull whose dialog closes ends; and `vr.state` has its shape.
    #[test]
    fn handles_show_only_for_an_open_dialog_and_a_free_hand() {
        let (mut h, at, axis) = extruding();
        let mut handles = Handles::default();
        let hands = [HandInput::NONE, pointing(up(at, axis, 0.02), 0.0)];
        let off = |enabled: bool, placed: bool| Step {
            enabled,
            transform: placed.then_some(&PLACED),
            hands: &hands,
            rays: [true; 2],
            ray_length: [3.0; 2],
            balls: [None; 2],
            now: 0.0,
        };
        for (enabled, placed) in [(false, true), (true, false)] {
            assert_eq!(handles.step(&mut h.app, off(enabled, placed)), Stepped::default());
            assert_eq!(handles.json()["shown"], json!([]));
            assert!(!handles.on(1) && handles.readout().is_none() && handles.vertices(None, [1.0; 3], [0.5; 3]).is_empty());
        }
        assert_eq!(handles.json()["enabled"], true);
        // The ray on a window, or too short to reach: not on the handle.
        handles.step(&mut h.app, Step { rays: [true, false], ..off(true, true) });
        assert!(!handles.on(1));
        handles.step(&mut h.app, Step { ray_length: [0.3; 2], ..off(true, true) });
        assert!(!handles.on(1));
        let mut select = PRESSED;
        handles.take(1, &mut select, &mut { UP });
        assert_eq!(select, PRESSED, "on no handle: the press is the hand's own");
        // On it: drawn, the arrow and the outline, within what the frame has room for.
        handles.step(&mut h.app, off(true, true));
        let drawn = handles.vertices(Some([0.0, 1.6, 0.0]), [1.0, 0.5, 0.0], [0.5; 3]);
        assert_eq!(drawn.len(), maths::ARROW_VERTICES + 4 * 12);
        assert!(drawn.iter().all(|v| v.position.iter().chain(&v.colour).all(|x| x.is_finite())));
        let state = handles.json();
        for key in ["enabled", "shown", "pull", "readout", "label", "taken"] {
            assert!(state.get(key).is_some(), "{key}: {state}");
        }
        let arrow = &state["shown"][0];
        for key in
            ["field", "label", "kind", "at", "tip", "axis", "value", "text", "locked", "hot", "hovered_by", "touched_by", "held_by", "level", "snap"]
        {
            assert!(arrow.get(key).is_some(), "{key}: {arrow}");
        }
        assert_eq!(
            (&arrow["field"], &arrow["kind"], &arrow["label"], &arrow["value"]),
            (&json!("primary"), &json!("linear"), &json!("Distance"), &json!(10.0))
        );
        assert_eq!(state["readout"], Value::Null, "the value stands at the handle, not at the controller");
        assert_eq!((&state["label"]["text"], &state["label"]["lit"]), (&json!("10 mm"), &json!(false)), "{state}");
        let outline = &state["shown"][1];
        for key in ["kind", "at", "outward", "axis", "loops", "points"] {
            assert!(outline.get(key).is_some(), "{key}: {outline}");
        }
        // A pull, then the dialog closes under it: the pull ends, nothing more is taken.
        handles.take(1, &mut { PRESSED }, &mut { UP });
        handles.step(&mut h.app, off(true, true));
        let pull = &handles.json()["pull"];
        for key in ["hand", "by", "field", "value", "text", "level", "step", "gain", "snap", "modifier", "written"] {
            assert!(pull.get(key).is_some(), "{key}: {pull}");
        }
        assert_eq!(
            (&pull["hand"], &pull["by"], &pull["modifier"], &pull["level"]),
            (&json!("right"), &json!("ray"), &json!("left"), &json!("normal"))
        );
        h.app.dialog = None;
        handles.take(1, &mut { DOWN }, &mut { UP });
        handles.step(&mut h.app, off(true, true));
        assert!(!handles.pulling() && handles.json()["shown"] == json!([]));
        // The session pausing lets go of everything.
        handles.let_go();
        assert_eq!(handles.json()["taken"], json!({"select": [false, false], "grab": [false, false]}));
    }

    /// A design with one block, 20 × 10 × 5 from (−10, −5, 0), nothing selected, and what the
    /// grab sphere (2 mm across its radius) is on round `centre`.
    fn block_touched(centre: [f64; 3]) -> (Harness, solidcraft_ui_egui::vr_grab::Touched) {
        use solidcraft_ui_egui::vr_grab;
        let mut h = Harness::new();
        solidcraft_ui_egui::i18n::install();
        let made = json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"});
        h.app.run("solid.box", made).unwrap();
        h.settle();
        h.app.set_origin_shown(false);
        h.app.session.selection.clear();
        let world = vr_grab::shown_world(&h.app);
        let on = vr_grab::touched(world.body("Block").unwrap(), centre, 2.0, solidcraft_ui_egui::vr_point::SelectFilter::All, None)
            .expect("on the block")
            .0;
        (h, on)
    }

    /// What the frame keeps for a pull round between frames.
    #[derive(Default)]
    struct Rig {
        selecting: crate::select::Selecting,
        design: crate::DesignPointer,
        handles: Handles,
        round: crate::round::Round,
        /// The left X is the Browser menu's button first, as in the frame.
        browser_menu: crate::browser_menu::BrowserMenu,
    }

    /// The grab sphere lit on `on`, as a frame with nothing open lights it.
    fn lit(h: &mut Harness, rig: &mut Rig, on: &solidcraft_ui_egui::vr_grab::Touched, now: f64) {
        use solidcraft_ui_egui::vr_point;
        let set = solidcraft_ui_egui::vr_settings::VrSettings::default();
        let picks = rig.selecting.frame(&mut rig.design, &set, vr_point::wanted(&h.app), None);
        let touching = vr_point::touch(&mut h.app, &rig.design.picks, picks.then_some(on));
        rig.selecting.touched_at(touching.stop);
        rig.design.leave(&mut h.app);
        rig.selecting.see(&h.app, &rig.design, None, &[HandInput::NONE; 2], Some(&PLACED), now);
    }

    /// One frame of the right grip `grab`, the grab sphere's middle at `ball` (the design's
    /// units), the left X held or not (`x`), in the frame's order: the Browser menu reads X
    /// first, leaving it alone where the pull round takes it (`Round::takes_x`), the handles take
    /// the grip, the sphere's press, the pull out of the design, the tangent-chain preset
    /// (automatic), the handles' step and X as the menu left it. Whether a pull started Fillet,
    /// and what X turned it into.
    fn round_frame(
        h: &mut Harness,
        rig: &mut Rig,
        on: &solidcraft_ui_egui::vr_grab::Touched,
        grab: Button,
        ball: [f64; 3],
        x: bool,
        now: f64,
    ) -> (bool, Option<bool>) {
        let x_else = rig.round.takes_x(&rig.handles);
        let [left, _] = rig.browser_menu.take([HandInput { primary: x, ..HandInput::NONE }, HandInput::NONE], x_else);
        let x = left.primary;
        let (mut select, mut grab) = (UP, grab);
        rig.handles.take(1, &mut select, &mut grab);
        rig.selecting.sphere_grip(&mut h.app, &mut rig.design, &mut grab, Some(on), now);
        rig.selecting.take_grip(1, &grab);
        let at = PLACED.apply(ball);
        let started = rig.selecting.pull_out(&mut h.app, &mut rig.handles, Some(at), Some(&PLACED), true);
        if started {
            rig.round.began(&h.app);
        }
        rig.handles.follow_chain(&mut h.app, true);
        let hands = [HandInput { primary: x, ..HandInput::NONE }, HandInput::NONE];
        let step = Step {
            enabled: true,
            transform: Some(&PLACED),
            hands: &hands,
            rays: [false; 2],
            ray_length: [3.0; 2],
            balls: [None, Some((at, 0.005))],
            now,
        };
        rig.handles.step(&mut h.app, step);
        (started, rig.round.frame(&mut h.app, &mut rig.handles, x))
    }

    /// The open Fillet's or Chamfer's size as typed, whether it is a chamfer, its Tangent Chain
    /// and how many edges it takes.
    fn blend(h: &Harness) -> (String, bool, bool, usize) {
        let d = h.app.dialog.as_ref().expect("a Fillet or a Chamfer is open");
        let Kind::Fillet { radius, chamfer, chain, .. } = &d.kind else { panic!("a Fillet or a Chamfer: {:?}", d.kind) };
        (radius.clone(), *chamfer, *chain, d.inputs.first().map_or(0, |i| i.items.len()))
    }

    /// Where the first handle shown stands in the room (`at`, `tip` or `axis`).
    fn shown_at(handles: &Handles, key: &str) -> [f64; 3] {
        let state = handles.json();
        [0, 1, 2].map(|k| state["shown"][0][key][k].as_f64().unwrap_or(f64::NAN))
    }

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    /// The open Fillet's or Chamfer's size as written, in mm.
    fn written(h: &Harness) -> f64 {
        blend(h).0.trim_end_matches(" mm").parse().unwrap_or(f64::NAN)
    }

    /// The right grip pressed on an edge with the grab sphere and pushed into it starts Fillet on
    /// that edge (its Tangent Chain as for one edge), the hand on its arrow: the radius is how
    /// far the hand has gone in since it took hold, along the way into the material, and follows
    /// it one to one; pulled back out, it is smaller. The arrow points in, standing outside behind
    /// its point, its tip a lift short of it. A hand that goes less than the threshold, or slides
    /// along the edge, pulls nothing. A radius the preview names too large stops the arrow at the
    /// largest that fits. The left X while the grip still pulls (the Browser menu leaves it alone
    /// then) makes it a Chamfer of the same edge and size, pushed in the same way, and a Fillet
    /// again; let go, the tool stays open and X switches nothing.
    #[test]
    fn an_edge_pushed_in_is_rounded_under_the_hand_and_x_makes_it_a_chamfer() {
        let (mut h, on) = block_touched([4.0, 5.5, 5.5]);
        let mut rig = Rig::default();
        // The way out of the material at the edge (y 5, z 5): up and out, between the two faces;
        // `by` below nothing is into it.
        let out = std::f64::consts::FRAC_1_SQRT_2;
        let off = |x: f64, by: f64| [x, 5.0 + out * by, 5.0 + out * by];
        let into = [0.0, -out, -out];
        lit(&mut h, &mut rig, &on, 0.0);
        // Taken hold 2 mm out of the edge.
        assert_eq!(round_frame(&mut h, &mut rig, &on, PRESSED, off(4.0, 2.0), false, 1.0), (false, None));
        assert!(matches!(h.app.session.selection.as_slice(), [solidcraft_engine::Sel::Edge { .. }]), "{:?}", h.app.session.selection);
        assert_eq!(rig.selecting.json()["sphere_press"], json!({"kind": "edge", "pulls": true}));
        // 5 mm in, then slid 5 mm along it: nothing yet.
        assert_eq!(round_frame(&mut h, &mut rig, &on, DOWN, off(4.0, -3.0), false, 1.1), (false, None));
        assert_eq!(round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -3.0), false, 1.2), (false, None));
        assert!(h.app.dialog.is_none());
        // 12 mm in: Fillet on the edge, the hand on its arrow at 12 mm.
        assert_eq!(round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -10.0), false, 1.3), (true, None));
        assert_eq!(rig.selecting.json()["last"], "rounded");
        let (_, chamfer, chain, edges) = blend(&h);
        assert!(!chamfer && chain && edges == 1, "one edge: its tangent chain");
        assert!(rig.handles.pulling() && rig.round.ours());
        let state = rig.handles.json();
        assert_eq!(
            (&state["pull"]["by"], &state["pull"]["field"], &state["shown"][0]["label"]),
            (&json!("grab"), &json!("primary"), &json!("Radius"))
        );
        assert!((state["pull"]["value"].as_f64().unwrap() - 12.0).abs() < 1e-6, "{state}");
        // The arrow points into the material on the line through the point taken, its point
        // 12 mm in from there: it stands outside behind it (lit, so grown backward), its tip a
        // lift short of it.
        let lift = maths::ARROW_LIFT / PLACED.scale;
        let length = maths::ARROW_LENGTH * maths::HOT_GROW / PLACED.scale;
        assert!(close(shown_at(&rig.handles, "axis"), into), "{state}");
        assert!(close(shown_at(&rig.handles, "tip"), PLACED.apply(off(4.0, -10.0 + lift))), "{state}");
        assert!(close(shown_at(&rig.handles, "at"), PLACED.apply(off(4.0, -10.0 + lift + length))), "{state}");
        round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -10.0), false, 1.4);
        assert_eq!(blend(&h).0, "12.0 mm", "written a frame later");
        round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -18.0), false, 2.0);
        assert_eq!(blend(&h).0, "20.0 mm", "one to one");
        // The preview refuses 20 mm, naming the largest radius that fits: the arrow stops there,
        // and the hand going on past it moves nothing; back within it, it follows again.
        let fits = solidcraft_engine::kernel::largest_fit_note("radius", 4.5);
        h.app.preview.error = Some(format!("the fillet is larger than the faces beside its edges allow; {fits}"));
        round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -18.0), false, 3.0);
        assert_eq!(blend(&h).0, "4.5 mm");
        h.app.preview.error = None;
        round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -28.0), false, 4.0);
        assert_eq!(blend(&h).0, "4.5 mm", "stopped at the largest that fits");
        // Pulled back out: smaller.
        round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -1.0), false, 5.0);
        assert_eq!(blend(&h).0, "3.0 mm");
        // X: a Chamfer of the same edge and size, the hand still on its arrow, pointing in.
        assert_eq!(round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -1.0), true, 6.0), (false, Some(true)));
        assert_eq!(blend(&h), ("3.0 mm".to_string(), true, true, 1));
        assert!(rig.handles.pulling());
        assert!(close(shown_at(&rig.handles, "axis"), into), "{}", rig.handles.json());
        assert_eq!(round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -1.0), true, 6.1), (false, None), "held: once a press");
        // Pushed on in, its distance grows as the radius did.
        round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -6.0), false, 7.0);
        assert_eq!(blend(&h).0, "8.0 mm", "a chamfer's own largest is not the fillet's");
        assert_eq!(rig.handles.json()["shown"][0]["label"], "Distance");
        assert!(close(shown_at(&rig.handles, "axis"), into), "{}", rig.handles.json());
        // X again: a Fillet.
        assert_eq!(round_frame(&mut h, &mut rig, &on, DOWN, off(9.0, -6.0), true, 8.0), (false, Some(false)));
        assert_eq!(blend(&h), ("8.0 mm".to_string(), false, true, 1));
        // Let go: Fillet stays open with what was pulled; X switches nothing then.
        round_frame(&mut h, &mut rig, &on, UP, off(9.0, -6.0), false, 9.0);
        assert!(!rig.handles.pulling());
        assert_eq!(round_frame(&mut h, &mut rig, &on, UP, off(9.0, -6.0), true, 10.0), (false, None));
        assert_eq!(blend(&h), ("8.0 mm".to_string(), false, true, 1));
    }

    /// An edge pulled out of the material, the way a round gets smaller, still starts Fillet, at
    /// its least (0.1 mm) with its arrow at the hand, pointing in: pulled on out it stays there (a
    /// size below nothing is never written), and it grows as soon as the hand comes back in past
    /// where the Fillet opened, one to one.
    #[test]
    fn an_edge_pulled_out_opens_at_the_least_and_grows_as_the_hand_comes_back_in() {
        let (mut h, on) = block_touched([4.0, 5.5, 5.5]);
        let mut rig = Rig::default();
        let out = std::f64::consts::FRAC_1_SQRT_2;
        let off = |x: f64, by: f64| [x, 5.0 + out * by, 5.0 + out * by];
        lit(&mut h, &mut rig, &on, 0.0);
        round_frame(&mut h, &mut rig, &on, PRESSED, off(4.0, 2.0), false, 1.0);
        // 10 mm out: Fillet, at its least, the arrow's point at the hand.
        assert!(round_frame(&mut h, &mut rig, &on, DOWN, off(4.0, 12.0), false, 1.1).0);
        assert!(rig.handles.pulling());
        let state = rig.handles.json();
        assert!((state["pull"]["value"].as_f64().unwrap() - 0.1).abs() < 1e-9, "{state}");
        assert!(close(shown_at(&rig.handles, "axis"), [0.0, -out, -out]), "{state}");
        let lift = maths::ARROW_LIFT / PLACED.scale;
        assert!(close(shown_at(&rig.handles, "tip"), PLACED.apply(off(4.0, 12.0 - 0.1 + lift))), "{state}");
        round_frame(&mut h, &mut rig, &on, DOWN, off(4.0, 12.0), false, 1.2);
        assert_eq!(blend(&h).0, "0.1 mm");
        // Pulled on out: it stays at its least.
        for (k, by) in [16.0, 25.0, 40.0].into_iter().enumerate() {
            round_frame(&mut h, &mut rig, &on, DOWN, off(4.0, by), false, 2.0 + k as f64);
            assert!((written(&h) - 0.1).abs() < 1e-9, "{by}: {:?}", blend(&h));
        }
        // Back in: nothing until it passes where the Fillet opened, then one to one.
        round_frame(&mut h, &mut rig, &on, DOWN, off(4.0, 12.0), false, 5.0);
        assert!((written(&h) - 0.1).abs() < 1e-9, "{:?}", blend(&h));
        round_frame(&mut h, &mut rig, &on, DOWN, off(4.0, 7.0), false, 6.0);
        assert!((written(&h) - 5.1).abs() < 1e-9, "{:?}", blend(&h));
        round_frame(&mut h, &mut rig, &on, DOWN, off(4.0, -3.0), false, 7.0);
        assert!((written(&h) - 15.1).abs() < 1e-9, "{:?}", blend(&h));
        round_frame(&mut h, &mut rig, &on, UP, off(4.0, -3.0), false, 8.0);
        assert!(!rig.handles.pulling());
        assert!((written(&h) - 15.1).abs() < 1e-9, "{:?}", blend(&h));
    }

    /// A Fillet's arrow, pushed in, is taken where it is drawn, outside the material behind its
    /// point, not where an arrow standing on its point would be (inside): a ray on its middle
    /// lights it and takes it; pushed in along it the radius is bigger, pulled back out smaller,
    /// down to its least and no lower.
    #[test]
    fn a_pushed_in_arrow_is_taken_where_it_is_drawn() {
        let (mut h, on) = block_touched([4.0, 5.5, 5.5]);
        let mut rig = Rig::default();
        let out = std::f64::consts::FRAC_1_SQRT_2;
        let off = |x: f64, by: f64| [x, 5.0 + out * by, 5.0 + out * by];
        lit(&mut h, &mut rig, &on, 0.0);
        round_frame(&mut h, &mut rig, &on, PRESSED, off(4.0, 2.0), false, 1.0);
        assert!(round_frame(&mut h, &mut rig, &on, DOWN, off(4.0, -8.0), false, 1.1).0, "10 mm in");
        round_frame(&mut h, &mut rig, &on, UP, off(4.0, -8.0), false, 1.2);
        assert!(!rig.handles.pulling());
        assert_eq!(blend(&h).0, "10.0 mm");
        let handles = &mut rig.handles;
        let none = HandInput::NONE;
        step(handles, &mut h, [none, none], [None; 2], 2.0);
        // Drawn outside, pointing in: its tip a lift short of its point (10 mm in from where the
        // hand took hold), its foot an arrow's length behind.
        let (foot, axis) = first_arrow(handles);
        let point = PLACED.apply(off(4.0, -8.0));
        assert!(close(axis, [0.0, -out, -out]), "{axis:?}");
        assert!(close(shown_at(handles, "tip"), up(point, axis, -maths::ARROW_LIFT)), "{}", handles.json());
        assert!(close(foot, up(point, axis, -maths::ARROW_LIFT - maths::ARROW_LENGTH)), "{}", handles.json());
        // Where an arrow standing on its point would have its middle: nothing there.
        step(handles, &mut h, [none, pointing(up(point, axis, maths::ARROW_LIFT + maths::ARROW_LENGTH * 0.5), 0.0)], [None; 2], 2.1);
        assert_eq!(handles.json()["shown"][0]["hovered_by"], json!([]), "not inside the material");
        // On the drawn arrow's middle: lit, and taken.
        let middle = up(foot, axis, maths::ARROW_LENGTH * 0.5);
        step(handles, &mut h, [none, pointing(middle, 0.0)], [None; 2], 2.2);
        assert_eq!(handles.json()["shown"][0]["hovered_by"], json!(["right"]), "the arrow as drawn");
        handles.take(1, &mut { PRESSED }, &mut { UP });
        step(handles, &mut h, [none, pointing(middle, 0.0)], [None; 2], 2.3);
        assert!(handles.pulling());
        // Pushed 5 mm in along it: bigger.
        handles.take(1, &mut { DOWN }, &mut { UP });
        step(handles, &mut h, [none, pointing(up(middle, axis, 0.005), 0.0)], [None; 2], 2.4);
        assert!((handles.json()["pull"]["value"].as_f64().unwrap() - 15.0).abs() < 1e-6, "{}", handles.json());
        // Pulled 20 mm back out: smaller, down to its least and no lower.
        handles.take(1, &mut { DOWN }, &mut { UP });
        step(handles, &mut h, [none, pointing(up(middle, axis, -0.02), 0.0)], [None; 2], 3.0);
        assert!((handles.json()["pull"]["value"].as_f64().unwrap() - 0.1).abs() < 1e-9, "{}", handles.json());
        handles.take(1, &mut { Button { down: false, pressed: false, released: true } }, &mut { UP });
        step(handles, &mut h, [none, pointing(up(middle, axis, -0.02), 0.0)], [None; 2], 3.1);
        assert_eq!(blend(&h).0, "0.1 mm");
    }

    /// A corner pulled off (or into the block) starts Fillet on the three edges that meet there,
    /// the corner itself out of the selection, and with three edges Tangent Chain is off. Its
    /// arrow points into the block either way: pushed in 9 mm the radius is 9 mm; pulled out, it
    /// opens at its least.
    #[test]
    fn a_corner_pulled_rounds_the_edges_that_meet_there() {
        for sign in [1.0, -1.0] {
            let (mut h, on) = block_touched([10.3, 5.3, 5.3]);
            assert!(matches!(on, solidcraft_ui_egui::vr_grab::Touched::Corner { .. }), "{on:?}");
            let mut rig = Rig::default();
            let k = 1.0 / 3.0_f64.sqrt();
            let off = |by: f64| [10.0 + k * by, 5.0 + k * by, 5.0 + k * by];
            lit(&mut h, &mut rig, &on, 0.0);
            round_frame(&mut h, &mut rig, &on, PRESSED, off(1.0), false, 1.0);
            assert!(matches!(h.app.session.selection.as_slice(), [solidcraft_engine::Sel::Vertex { .. }]));
            assert!(round_frame(&mut h, &mut rig, &on, DOWN, off(1.0 + 9.0 * sign), false, 1.1).0, "{sign}");
            let (_, chamfer, chain, edges) = blend(&h);
            assert!(!chamfer && !chain && edges == 3, "{:?}", blend(&h));
            let selection = &h.app.session.selection;
            assert!(!selection.iter().any(|s| matches!(s, solidcraft_engine::Sel::Vertex { .. })), "the corner went out: {selection:?}");
            let picked = h.app.dialog.as_ref().and_then(|d| d.inputs.first()).map(|i| i.items.clone()).unwrap_or_default();
            assert!(picked.iter().all(|s| matches!(s, solidcraft_engine::Sel::Edge { .. })), "{picked:?}");
            let state = rig.handles.json();
            let want = if sign < 0.0 { 9.0 } else { 0.1 };
            assert!((state["pull"]["value"].as_f64().unwrap() - want).abs() < 1e-6, "{sign}: {state}");
            // The arrow points into the block, whichever way the hand went.
            let axis = state["shown"][0]["axis"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
            assert!(axis.iter().all(|a| (a + k).abs() < 1e-6), "{sign}: {axis:?}");
        }
    }
}
