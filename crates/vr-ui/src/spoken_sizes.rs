//! Sizes said aloud go into the shape being drawn: the words a speech recogniser heard ("33
//! millimetres by 20", "radius five") are read as sizes (`solidcraft_vr::spoken`) and put into
//! the size boxes of the shape under way, as if typed there (`vr_sketch_draw::set_size`, the
//! window's inline dimensions): the shape keeps those sizes wherever the ray goes, and put down,
//! they are its dimensions.
//!
//! - **Which box.** A size named in the words ("width", "radius", "sides") goes into the box of
//!   that name; a radius into a Diameter box doubled, a diameter into a Radius box halved. A name
//!   the shape has no box for at any stage is passed over (the size is taken as unnamed; a count
//!   of sides, which is no length, is dropped). An
//!   unnamed size goes into the first box still free that it fits: one said in degrees into an
//!   angle's box, one said in a length's unit into a length's, one said with no unit into any (it
//!   is then in the design's unit).
//! - **Said again.** With no free box left for it, a size in new words takes a box filled by
//!   earlier words (the box of its name; unnamed, the first it fits): "forty by twenty" after
//!   "thirty three by twenty five" replaces both.
//! - **Later stages.** A size the boxes showing have no place for waits ([`SpokenSizes::waiting`])
//!   and goes in when the shape shows more boxes (a slot's width, once its length is down).
//!   Sizes said with no shape under way wait for the next one, for [`SPOKEN_WAIT_SECONDS`]. What
//!   is left once the shape they went into is made is dropped, and new words replace what waits.
//!
//! - **A dimension.** With the microphone opened on a dimension of the open sketch (the sphere
//!   or the laser on it, or it alone selected; [`SpokenSizes::aim`]) and no shape under way, the
//!   first size in the words is that dimension's value, as typed into it: a length with the
//!   unit said, an angle in degrees. Said again while the microphone is open, it is changed
//!   again.
//! - **A line, or two.** Opened on a curve (the sphere or the laser on it, or it alone
//!   selected), the size is the value of the dimension that sizes it (a line's length, a
//!   circle's radius or diameter): the one it has, else a new one made at that size. Opened
//!   with two curves selected, it is the dimension between them: an angle said ("25 degrees",
//!   or a number alone where they are not parallel) the angle between two lines, a length the
//!   distance between them; the one they have, else a new one ([`aim_at`]).
//!
//! - **A tool's value.** Opened by A held with the ray on a handle of the running tool, or on a
//!   number of its window ([`Aim::Handle`], [`Aim::Number`]), the size is that value, in the
//!   field's own unit whatever unit was said; "radius five" for a field that says it holds a
//!   diameter is ten there, and the other way round ([`round_factor`]).
//! - **The last one said.** A dimension and a tool's value take one size: the last in all that was
//!   said while the microphone was open (`spoken::last_size`), so "make this one fifty" is fifty,
//!   and what is said again changes it again.
//! - **A tool's name.** With the tool arc held open, or the trigger pulled all the way on the model
//!   outside a sketch (`trigger_call`), the words call a tool by its name instead
//!   ([`SpokenSizes::for_tools`]): no size is read in them, the frame takes them as they come
//!   ([`SpokenSizes::take_called`], `tool_call`).
//!
//! The words come from the recogniser's thread through a channel ([`SpokenSizes::listen`]), read
//! every frame; nothing here listens or recognises. That thread is asked to open the microphone
//! ([`SpokenSizes::hold`]) while the right trigger draws: in control mode A once the trigger is
//! pulled all the way ([`SPOKEN_TRIGGER_FULL`], [`SpokenSizes::pulled`]: a touch of it draws
//! there, so the full pull is free to say "now I speak") until it is let go; in mode B for as
//! long as it holds the press that starts a shape. The sizes said meanwhile go into the shape as
//! they are understood. And for as long as the right thumb is on its rest, anywhere
//! ([`SPOKEN_THUMB_REST`]); it reads what was said at each pause and when the microphone
//! closes. Words with no size in them from a drawing press say nothing, and so does a
//! single word from the thumb's rest (a recogniser makes one of a breath); sizes that come once
//! the drawing press has put its shape down are dropped, not kept for the next shape.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender};

use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::ui_kit::hand_scrub::ScrubField;
use solidcraft_ui_egui::vr_handles::{self, Field, Round};
use solidcraft_ui_egui::vr_sketch_draw::{self as bridge, SizeKind};
use solidcraft_vr::spoken::{self, Role, Spoken, Trust};

/// Sizes said with no shape under way wait this long (seconds) for one to begin.
const SPOKEN_WAIT_SECONDS: f64 = 20.0;

/// Whether the right thumb on its rest opens the microphone (over a half: it does), anywhere:
/// outside a sketch, and in one while a shape is under way between its presses. Off: in a sketch
/// the right A held opens it instead (`control_mode::MicHold`).
const SPOKEN_THUMB_REST: f64 = 0.0;
/// The right thumb held on its rest this long (seconds) opens the microphone, where it does: at
/// once.
const SPOKEN_HOLD_SECONDS: f64 = 0.0;

/// In control mode A the right trigger pulled further than this (0 to 1, as the controller gives
/// it) while it draws opens the microphone.
const SPOKEN_TRIGGER_FULL: f64 = 0.98;

/// The microphone's level (the root mean square of its sound, 1 the loudest) that shows as none
/// and as full, and how fast the level shown falls back (a share of it a second).
const SPOKEN_LEVEL_LEAST: f64 = 0.004;
const SPOKEN_LEVEL_FULL: f64 = 0.12;
const SPOKEN_LEVEL_FALL: f64 = 6.0;

/// The words being said, shown at the microphone on the belt: how long they stay once the
/// microphone has closed (seconds), and the most of them shown (characters, the latest).
const SPOKEN_TEXT_STAYS: f64 = 1.2;
const SPOKEN_TEXT_MOST: f64 = 40.0;

/// How long the belt's circle takes to turn into the microphone and back (seconds), and how long
/// the microphone must have been open before it does (a click that only puts a point down shows
/// nothing).
const SPOKEN_MORPH_SECONDS: f64 = 0.3;
const SPOKEN_SHOW_AFTER: f64 = 0.12;

/// The most messages of heard words read in a frame.
const PER_FRAME: usize = 4;

/// The most of the heard words said back at the hand when no size was in them (characters).
const ECHO_CHARS: usize = 40;

/// What heard words came to.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Heard {
    /// The sizes understood in the words.
    pub sizes: usize,
    /// The boxes filled: each one's name and the expression put into it.
    pub filled: Vec<(&'static str, String)>,
    /// The sizes that wait for the shape's next boxes, or for the next shape.
    pub waiting: usize,
    /// Why a box refused a size.
    pub refused: Option<String>,
}

impl Heard {
    /// What the right controller says of it: the boxes filled, else why not; `text` are the words
    /// heard.
    pub(crate) fn words(&self, text: &str) -> String {
        if !self.filled.is_empty() {
            return filled_words(&self.filled);
        }
        if text.trim().is_empty() && self.sizes == 0 && self.refused.is_none() {
            return solidcraft_ui_text::tr("vr.spoken_nothing").to_string();
        }
        if let Some(why) = &self.refused {
            return why.clone();
        }
        if self.waiting > 0 {
            return solidcraft_ui_text::tr("vr.spoken_waiting").to_string();
        }
        let echo: String = text.chars().filter(|c| !c.is_control()).take(ECHO_CHARS).collect();
        solidcraft_ui_text::format("vr.spoken_none", &[("words", &echo)])
    }
}

/// "Width 33 mm, Height 20 mm".
fn filled_words(filled: &[(&'static str, String)]) -> String {
    filled.iter().map(|(label, expression)| format!("{label} {expression}")).collect::<Vec<_>>().join(", ")
}

/// The box named `label` as what the words called `role`: the factor the size goes in by.
fn named(role: Role, label: &str) -> Option<f64> {
    match (role, label) {
        (Role::Width, "Width")
        | (Role::Height, "Height")
        | (Role::Length, "Length")
        | (Role::Radius, "Radius")
        | (Role::Diameter, "Diameter")
        | (Role::Angle, "Angle" | "Sweep")
        | (Role::Sides, "Sides") => Some(1.0),
        (Role::Radius, "Diameter") => Some(2.0),
        (Role::Diameter, "Radius") => Some(0.5),
        _ => None,
    }
}

/// What a size said is for ([`SpokenSizes::aim`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Aim {
    /// A dimension, by its constraint's id: the size is its value.
    Dimension(String),
    /// One curve, or two, with no dimension of their own yet (their ids): the size makes it.
    Curves(Vec<String>),
    /// A handle of the running tool on the model: the field it changes, and its label in the
    /// dialog. The size is that field's value.
    Handle { field: Field, label: &'static str },
    /// A number of the running tool's window: the size is its value, put there by the frame
    /// ([`SpokenSizes::take_number`]).
    Number(ScrubField),
}

/// What a size said now is for, with the sphere or the laser on the dimension `on_dimension` or
/// the curve `on_curve` of the open sketch (their ids), and the selection as it is. In this
/// order: the dimension pointed at; the one dimension selected; two curves selected, the
/// dimension between them; the curve pointed at; the one curve selected. A curve or a pair that
/// has its dimension already is that dimension.
pub(crate) fn aim_at(app: &SolveApp, on_dimension: Option<&str>, on_curve: Option<&str>) -> Option<Aim> {
    use solidcraft_ui_egui::vr_sketch_edit as edit;
    if let Some(id) = on_dimension.map(str::to_string).or_else(|| edit::selected_dimension(app)) {
        return Some(Aim::Dimension(id));
    }
    let chosen = edit::selected_curves(app);
    if let [a, b] = chosen.as_slice() {
        return Some(edit::angle_between(app, a, b).map_or_else(|| Aim::Curves(chosen.clone()), Aim::Dimension));
    }
    let curve = on_curve.map(str::to_string).or_else(|| match chosen.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    })?;
    Some(edit::dimension_of_curve(app, &curve).map_or_else(|| Aim::Curves(vec![curve.clone()]), Aim::Dimension))
}

/// What a size said is for with the right trigger held on the dimension `dimension` or the curve
/// `curve` of the open sketch (their ids), whatever is selected (`sketch_edit::QUICK_SPEAK`):
/// that dimension; the curve's own dimension, or the curve to make it on.
pub(crate) fn aim_on(app: &SolveApp, dimension: Option<&str>, curve: Option<&str>) -> Option<Aim> {
    use solidcraft_ui_egui::vr_sketch_edit as edit;
    if let Some(id) = dimension {
        return Some(Aim::Dimension(id.to_string()));
    }
    let curve = curve?;
    Some(edit::dimension_of_curve(app, curve).map_or_else(|| Aim::Curves(vec![curve.to_string()]), Aim::Dimension))
}

/// A new dimension on the open sketch's `curves` (one, or two) at the size said: one curve's own
/// size; between two, the angle where the size may be one and they have one, else the distance.
/// What the right controller says of it (the value it took, or why not), and the dimension
/// made.
fn make_dimension(app: &mut SolveApp, curves: &[String], size: &Spoken) -> (String, Option<String>) {
    use solidcraft_ui_egui::vr_sketch_edit as edit;
    let entities: Vec<serde_json::Value> = curves.iter().map(|id| serde_json::Value::String(id.clone())).collect();
    let kinds: &[SizeKind] = if curves.len() == 2 { &[SizeKind::Angle, SizeKind::Length] } else { &[SizeKind::Length] };
    let mut refused = None;
    for kind in kinds {
        if !fits(size, *kind) {
            continue;
        }
        let angle = matches!(kind, SizeKind::Angle);
        let value = expression(size, *kind, 1.0);
        let text = if angle { format!("{value} deg") } else { value };
        match edit::dimension_at(app, &entities, &text, angle) {
            Ok(id) => return (text, Some(id)),
            Err(why) => refused = Some(why),
        }
    }
    let words = refused
        .unwrap_or_else(|| solidcraft_ui_text::tr(if size.is_angle() { "vr.spoken_wants_length" } else { "vr.spoken_wants_angle" }).to_string());
    (words, None)
}

/// The open sketch's dimension `id` given the size said, as typed into it; what the right
/// controller says of it: the value it took, or why not.
fn say_dimension(app: &mut SolveApp, id: &str, size: &Spoken) -> String {
    use solidcraft_ui_egui::vr_sketch_edit as edit;
    let Some(angle) = edit::dimension_is_angle(app, id) else {
        return solidcraft_ui_text::tr("vr.sketch_driven").to_string();
    };
    let kind = if angle { SizeKind::Angle } else { SizeKind::Length };
    if !fits(size, kind) {
        return solidcraft_ui_text::tr(if angle { "vr.spoken_wants_angle" } else { "vr.spoken_wants_length" }).to_string();
    }
    let text = expression(size, kind, 1.0);
    match edit::type_value(app, id, &text) {
        Ok(()) => text,
        Err(why) => why,
    }
}

/// The size said for the running tool's handle on `field`, called `label` in the dialog: what the
/// right controller says of it, the field's name and the value it took ("Distance 35 mm"), or why
/// not. `None` where the tool has no such value any more.
fn say_handle(app: &mut SolveApp, field: Field, label: &str, size: &Spoken) -> Option<String> {
    // The words come a moment after they are said: another tool may run by then.
    if !vr_handles::describe(app).iter().any(|handle| handle.field == field && handle.label == label) {
        return None;
    }
    let factor = round_factor(size, Round::of_handle(app, field));
    match vr_handles::say(app, field, size.value * factor, unit_said(size)) {
        Ok(value) => Some(format!("{} {value}", solidcraft_ui_text::tr_label(label))),
        Err(why) => why.words().map(str::to_string),
    }
}

/// What a size said as a radius or as a diameter is multiplied by for a value that holds `held`: one
/// where nothing was said of it, or where what the value holds is not known.
pub(crate) fn round_factor(size: &Spoken, held: Option<Round>) -> f64 {
    match size.role {
        Some(Role::Radius) => Round::Radius.factor(held),
        Some(Role::Diameter) => Round::Diameter.factor(held),
        _ => 1.0,
    }
}

/// The unit a size was said in, as an expression writes it: degrees too for one named an angle.
pub(crate) fn unit_said(size: &Spoken) -> Option<&'static str> {
    size.unit.map(spoken::Unit::suffix).or(size.is_angle().then_some("deg"))
}

/// Whether an unnamed size fits a box of `kind`.
fn fits(size: &Spoken, kind: SizeKind) -> bool {
    match (kind, size.unit) {
        (SizeKind::Angle, _) => size.unit.is_none() || size.is_angle(),
        (_, None) => !size.is_angle(),
        (SizeKind::Length, Some(unit)) => !unit.is_angle(),
        (SizeKind::Number, Some(_)) => false,
    }
}

/// The size as a box of `kind` takes it, `factor` times it: a length with the unit said ("33
/// mm"), or the number alone (the design's unit; degrees; a count).
fn expression(size: &Spoken, kind: SizeKind, factor: f64) -> String {
    let number = spoken::number_text(size.value * factor);
    match (kind, size.unit) {
        (SizeKind::Length, Some(unit)) if !unit.is_angle() => format!("{number} {}", unit.suffix()),
        _ => number,
    }
}

/// `sizes` into the boxes of the shape under way, the free ones first: the boxes filled, the
/// sizes with no box now, and why one was refused. `again`: these are new words, so a size with no
/// free box takes one filled before them (said again, a size replaces the one that was there).
fn fill(app: &mut SolveApp, sizes: Vec<Spoken>, again: bool) -> (Vec<(&'static str, String)>, Vec<Spoken>, Option<String>) {
    let labels = bridge::size_labels(app);
    let (mut filled, mut left, mut refused): (Vec<(&'static str, String)>, _, _) = (Vec::new(), Vec::new(), None);
    for size in sizes {
        // A count of sides is no length: a shape with no box for it passes it over.
        if size.role == Some(Role::Sides) && !labels.iter().any(|label| named(Role::Sides, label).is_some()) {
            continue;
        }
        let boxes = bridge::size_boxes(app);
        // The free boxes, then (for new words) the ones filled before these words.
        let free = boxes.iter().filter(|b| !b.locked);
        let before = boxes.iter().filter(|b| again && b.locked && !filled.iter().any(|(label, _)| *label == b.label));
        // A name the shape has no box for is no name.
        let role = size.role.filter(|role| labels.iter().any(|label| named(*role, label).is_some()));
        let pick = match role {
            Some(role) => free.chain(before).filter_map(|b| named(role, b.label).map(|factor| (b.label, b.kind, factor))).next(),
            None => free.chain(before).filter(|b| fits(&size, b.kind)).map(|b| (b.label, b.kind, 1.0)).next(),
        };
        let Some((label, kind, factor)) = pick else {
            left.push(size);
            continue;
        };
        let expression = expression(&size, kind, factor);
        match bridge::set_size(app, label, &expression) {
            Ok(()) => filled.push((label, expression)),
            Err(why) => refused = Some(why),
        }
    }
    (filled, left, refused)
}

/// The drawing tool running and how many points its shape has.
fn stage(app: &SolveApp) -> Option<(&'static str, usize)> {
    bridge::running(app).map(|cmd| (cmd, bridge::points(app).len()))
}

/// Sizes said aloud, between frames.
#[derive(Default)]
pub(crate) struct SpokenSizes {
    /// What of the open sketch the microphone was opened on ([`SpokenSizes::aim`]): the sizes
    /// said are its dimension's value. It is the aim of the openings from `aim_from` on; the
    /// ones before were opened on `aim_before`, and their last words may come only after the
    /// microphone has opened again on something else.
    aim: Option<Aim>,
    aim_from: u32,
    aim_before: Option<Aim>,
    /// Sizes heard that no box had a place for yet.
    waiting: Vec<Spoken>,
    /// When they were heard (the frame's time).
    since: f64,
    /// The stage the boxes were last filled at.
    stage: Option<(&'static str, usize)>,
    /// Some of the sizes heard went into the shape under way: what is left goes with that shape.
    used: bool,
    /// The recogniser's words: all that was said since the microphone opened, and whether that is
    /// settled (read at a pause or at the end; else it is only shown, speech still going on) or
    /// doubted ([`Trust`]), and which opening of the microphone it was said in (the recogniser's thread counts them
    /// as this does: `opens`). The words of the openings up to `dropped` are not taken
    /// ([`SpokenSizes::cancel`]).
    words: Option<Receiver<Words>>,
    opens: u32,
    dropped: u32,
    /// The words being said, as last read, and when they came (the frame's time).
    live: Option<(String, f64)>,
    /// When the microphone opened (the frame's time), how far the belt's circle has turned into
    /// the microphone (0 to 1, at the frame's time), and the words it showed last (they stay as
    /// it turns back).
    opened: Option<f64>,
    turned: (f64, f64),
    last_words: String,
    /// Where its thread is told to open the microphone (true) and to close it and read (false).
    ask: Option<Sender<bool>>,
    /// Since when the thumb has been on its rest (the frame's time).
    rested: Option<f64>,
    /// The microphone is open.
    listening: bool,
    /// It was opened, this time or the last, by a press that draws (else by the thumb's rest).
    drawn: bool,
    /// The microphone's level as its thread gives it (the bits of an `f32`), and as it is shown
    /// (0 to 1, at the frame's time).
    level: Option<Arc<AtomicU32>>,
    shown: (f64, f64),
    /// The right trigger was pulled all the way and is not let go yet ([`SpokenSizes::pulled`]).
    pulled: bool,
    /// The relations the selection of the open sketch fits while the right A holds the
    /// microphone open ([`SpokenSizes::offer`]): one of them named in the words is applied.
    offered: Vec<&'static str>,
    /// The relations named since the microphone opened: each is applied once, however often the
    /// growing words are read again.
    tried: Vec<&'static str>,
    /// The relations named and not yet taken ([`SpokenSizes::take_related`]).
    related: Vec<(&'static str, Option<&'static str>)>,
    /// For how long without a break the microphone has heard a voice (seconds), and whether it
    /// has heard one since it opened ([`SpokenSizes::spoke`]).
    voiced: f64,
    spoke: bool,
    /// The openings of the microphone whose words call a tool by its name
    /// ([`SpokenSizes::for_tools`]), the last few; and those words, not yet taken
    /// ([`SpokenSizes::take_called`]).
    calls: Vec<u32>,
    called: Vec<Words>,
    /// The opening of the microphone that shows nowhere ([`SpokenSizes::unseen`]), and the last one
    /// whose words are not taken at all ([`SpokenSizes::give_up`]).
    unseen: Option<u32>,
    given_up: Option<u32>,
    /// The size said for a number of the tool's window, not yet taken
    /// ([`SpokenSizes::take_number`]).
    number: Option<(ScrubField, Spoken)>,
}

/// Words heard: all that was said since the microphone opened, how far that is to be taken, and in
/// which opening of the microphone it was said. Doubted ones ([`Trust::Doubted`]) come by
/// themselves, without what was said before them.
pub(crate) type Words = (String, Trust, u32);

/// The most openings kept whose words call a tool (the last words of one come a moment after it, and
/// each firm click on the model is one, `trigger_call`).
const CALLS_KEPT: usize = 16;

/// A voice heard this long without a break (seconds) counts as something said
/// ([`SpokenSizes::spoke`]): a button's click is shorter.
const SPOKE_SECONDS: f64 = 0.15;

/// The command of the relation the words named, and which of its two ways where it has two.
fn relation_command(relation: spoken::Relation) -> (&'static str, Option<&'static str>) {
    use spoken::Relation::*;
    match relation {
        Horizontal => ("sketch.constraint.horizontal_vertical", Some("horizontal")),
        Vertical => ("sketch.constraint.horizontal_vertical", Some("vertical")),
        Coincident => ("sketch.constraint.coincident", None),
        Tangent => ("sketch.constraint.tangent", None),
        Equal => ("sketch.constraint.equal", None),
        Parallel => ("sketch.constraint.parallel", None),
        Perpendicular => ("sketch.constraint.perpendicular", None),
        Fix => ("sketch.constraint.fix", None),
        Midpoint => ("sketch.constraint.midpoint", None),
        Concentric => ("sketch.constraint.concentric", None),
        Collinear => ("sketch.constraint.collinear", None),
        Symmetric => ("sketch.constraint.symmetry", None),
        Construction => (solidcraft_ui_egui::vr_sketch_draw::CONSTRUCTION, None),
    }
}

impl SpokenSizes {
    /// The recogniser's words come through `words` from now on, its thread is told through `ask`
    /// when to open the microphone and when to close it and read what was said, and `level` is
    /// the microphone's level as that thread hears it.
    pub(crate) fn listen(&mut self, words: Receiver<Words>, ask: Sender<bool>, level: Arc<AtomicU32>) {
        (self.opens, self.dropped) = (0, 0);
        (self.aim_from, self.aim_before) = (0, None);
        (self.calls, self.called) = (Vec::new(), Vec::new());
        (self.number, self.unseen, self.given_up) = (None, None, None);
        self.words = Some(words);
        self.ask = Some(ask);
        self.level = Some(level);
    }

    /// The right trigger as the controller gives it (`pull`, 0 to 1) and whether it still reads
    /// pressed (`held`): whether it was pulled all the way ([`SPOKEN_TRIGGER_FULL`]) and is not
    /// let go since. Eased off a little it still counts, so the microphone does not close in the
    /// middle of a word.
    pub(crate) fn pulled(&mut self, pull: f64, held: bool) -> bool {
        self.pulled = held && (self.pulled || pull > solidcraft_vr::tune!(SPOKEN_TRIGGER_FULL).clamp(0.05, 0.999));
        self.pulled
    }

    /// At the frame's time `now`: the right trigger holds a press that draws (`drawing`), the
    /// right thumb is on its rest (`rest`) or on something else of the controller's top
    /// (`elsewhere`). The microphone opens with a drawing press, or with the thumb on its rest
    /// alone for [`SPOKEN_HOLD_SECONDS`] (`Some(true)`), and closes, what was said then read,
    /// when neither holds it any more (`Some(false)`). Nothing with no recogniser.
    pub(crate) fn hold(&mut self, drawing: bool, rest: bool, elsewhere: bool, now: f64) -> Option<bool> {
        let ask = self.ask.clone()?;
        if self.listening {
            self.drawn |= drawing;
            if drawing || rest {
                return None;
            }
            self.listening = false;
            self.rested = None;
            if ask.send(false).is_err() {
                self.ask = None;
            }
            return Some(false);
        }
        let rested = rest && !elsewhere;
        if !rested {
            self.rested = None;
        }
        let held = rested && now - *self.rested.get_or_insert(now) >= solidcraft_vr::tune!(SPOKEN_HOLD_SECONDS).max(0.0);
        if !(drawing || held) {
            return None;
        }
        // The recogniser's thread has gone: no more asking.
        if ask.send(true).is_err() {
            self.ask = None;
            return None;
        }
        self.opens = self.opens.wrapping_add(1);
        self.listening = true;
        self.drawn = drawing;
        self.live = None;
        self.opened = Some(now);
        self.last_words.clear();
        (self.voiced, self.spoke) = (0.0, false);
        Some(true)
    }

    /// How far the belt's circle has turned into the microphone at the frame's time `now` (0 to
    /// 1): toward it while the microphone has been open a moment or its words still stand, back
    /// otherwise, in [`SPOKEN_MORPH_SECONDS`].
    pub(crate) fn turned(&mut self, now: f64) -> f64 {
        // The thumb's rest shows it at once; a press only once it has held a moment.
        let open = self.listening && !self.is_unseen() && (!self.drawn || self.opened.is_some_and(|at| now - at >= solidcraft_vr::tune!(SPOKEN_SHOW_AFTER)));
        let wanted = open || self.live(now).is_some();
        let (was, then) = self.turned;
        let step = (now - then).clamp(0.0, 0.1) / solidcraft_vr::tune!(SPOKEN_MORPH_SECONDS).max(0.01);
        self.turned = (if wanted { (was + step).min(1.0) } else { (was - step).max(0.0) }, now);
        self.turned.0
    }

    /// The words the microphone on the belt shows at the frame's time `now`: the ones being said
    /// (none yet: the picture shows three dots), and as it turns back the last it showed.
    pub(crate) fn shown_words(&mut self, now: f64) -> String {
        match self.live(now) {
            Some(words) => {
                self.last_words.clone_from(&words);
                words
            }
            None if self.listening => String::new(),
            None => self.last_words.clone(),
        }
    }

    /// The words being said at the frame's time `now`, as they are shown at the microphone on
    /// the belt (the latest of them, in small letters): while the microphone is open, and a
    /// moment after.
    pub(crate) fn live(&self, now: f64) -> Option<String> {
        let (text, came) = self.live.as_ref()?;
        if !self.listening && now - came > solidcraft_vr::tune!(SPOKEN_TEXT_STAYS) {
            return None;
        }
        let text = text.trim().to_lowercase();
        let most = (solidcraft_vr::tune!(SPOKEN_TEXT_MOST) as usize).max(8);
        let count = text.chars().count();
        let shown: String = if count > most { std::iter::once('…').chain(text.chars().skip(count + 1 - most)).collect() } else { text };
        (!shown.is_empty()).then_some(shown)
    }

    /// Whether the right thumb on its rest opens the microphone too ([`SPOKEN_THUMB_REST`]).
    pub(crate) fn thumb_opens() -> bool {
        solidcraft_vr::tune!(SPOKEN_THUMB_REST) > 0.5
    }

    /// While the microphone is open, its level at the frame's time `now` as it is shown (0 to 1):
    /// up at once, down slowly, so a word's loudness is seen.
    pub(crate) fn level(&mut self, now: f64) -> Option<f64> {
        if !self.listening {
            self.shown = (0.0, now);
            return None;
        }
        let heard = self.level.as_ref().map_or(0.0, |level| f64::from(f32::from_bits(level.load(Ordering::Relaxed))));
        let (least, full) = (solidcraft_vr::tune!(SPOKEN_LEVEL_LEAST).max(1e-6), solidcraft_vr::tune!(SPOKEN_LEVEL_FULL));
        // Loudness is heard as a ratio: the level between the two on their logarithms.
        let at = if heard > least && full > least { ((heard / least).ln() / (full / least).ln()).clamp(0.0, 1.0) } else { 0.0 };
        let (was, then) = self.shown;
        // A voice over the level that shows, for a moment without a break: something was said.
        self.voiced = if heard > least { self.voiced + (now - then).clamp(0.0, 0.1) } else { 0.0 };
        self.spoke |= self.voiced >= SPOKE_SECONDS;
        let fallen = was - was * (solidcraft_vr::tune!(SPOKEN_LEVEL_FALL).max(0.0) * (now - then).clamp(0.0, 0.1));
        self.shown = (at.max(fallen).clamp(0.0, 1.0), now);
        Some(self.shown.0)
    }

    /// The words `text` were heard at the frame's time `now`: the sizes in them go into the boxes
    /// of the shape under way, and the ones with no box now wait. Words with no size in them
    /// change nothing.
    pub(crate) fn heard(&mut self, app: &mut SolveApp, text: &str, now: f64) -> Heard {
        let sizes = spoken::sizes(text);
        let count = sizes.len();
        if count == 0 {
            return Heard::default();
        }
        let (filled, left, refused) = fill(app, sizes, true);
        self.used = !filled.is_empty();
        self.waiting = left;
        self.since = now;
        self.stage = stage(app);
        Heard { sizes: count, filled, waiting: self.waiting.len(), refused }
    }

    /// The sizes that wait, as the shape goes on at the frame's time `now`: into the boxes a new
    /// stage shows; dropped once the shape they went into is made or its tool is another one, and
    /// once they have waited too long. What went in, when something did.
    pub(crate) fn settle(&mut self, app: &mut SolveApp, now: f64) -> Option<Heard> {
        if self.waiting.is_empty() {
            return None;
        }
        let at = stage(app);
        let under_way = at.is_some_and(|(_, points)| points > 0);
        let other_tool = self.stage.zip(at).is_some_and(|((was, _), (is, _))| was != is);
        if !(now - self.since <= solidcraft_vr::tune!(SPOKEN_WAIT_SECONDS).max(0.0)) || (self.used && (!under_way || other_tool)) {
            self.waiting.clear();
            return None;
        }
        if at == self.stage {
            return None;
        }
        self.stage = at;
        let (filled, left, refused) = fill(app, std::mem::take(&mut self.waiting), false);
        self.used |= !filled.is_empty();
        self.waiting = left;
        (!filled.is_empty() || refused.is_some()).then(|| Heard { sizes: filled.len(), filled, waiting: self.waiting.len(), refused })
    }

    /// One frame at the frame's time `now`: the words the recogniser sent are taken
    /// ([`SpokenSizes::heard`]), then the sizes that wait ([`SpokenSizes::settle`]). What the
    /// right controller says of it, when something was heard or went in.
    pub(crate) fn step(&mut self, app: &mut SolveApp, now: f64) -> Option<String> {
        let texts: Vec<Words> = self.words.as_ref().map(|words| words.try_iter().take(PER_FRAME).collect()).unwrap_or_default();
        let mut said = None;
        // A shape under way takes the sizes said: no dimension does.
        if stage(app).is_some_and(|(_, points)| points > 0) {
            (self.aim, self.aim_before) = (None, None);
        }
        for (text, trust, opening) in texts {
            // Said in an opening that was given up ([`SpokenSizes::cancel`]): nothing said.
            if opening <= self.dropped || self.given_up == Some(opening) {
                continue;
            }
            // Said with the tool arc held open: a tool's name, no size. One word alone shows only
            // once it is known for one ([`SpokenSizes::show`]).
            if self.calls.contains(&opening) {
                if trust != Trust::Doubted && self.unseen != Some(opening) && text.split_whitespace().count() > 1 {
                    self.live = Some((text.clone(), now));
                }
                self.called.push((text, trust, opening));
                continue;
            }
            // Doubted words hold no size and no relation's name (`system_speech::meant`): with
            // only those listened for they are nothing said.
            if trust == Trust::Doubted {
                continue;
            }
            let settled = trust == Trust::Settled;
            // A relation the selection fits, named in the words: applied by the frame
            // ([`SpokenSizes::take_related`]), once. One heard as it is written is taken while
            // speech still goes on; one only near enough waits for the words to settle.
            let mut named = false;
            if !self.offered.is_empty() {
                for (relation, exact) in spoken::relations(&text) {
                    let (id, mode) = relation_command(relation);
                    if (exact || settled) && self.offered.contains(&id) && !self.tried.contains(&id) {
                        self.tried.push(id);
                        self.related.push((id, mode));
                        named = true;
                    }
                }
            }
            // Shown as it is said; read as sizes once it is settled. One word with no size in
            // it is nothing said (a recogniser makes "and" of a breath): not shown either.
            let sized = !spoken::sizes(&text).is_empty();
            if !named && text.split_whitespace().count() < 2 && !sized {
                continue;
            }
            self.live = Some((text.clone(), now));
            // A relation alone: nothing for the sizes to say.
            if !settled || (named && !sized) {
                continue;
            }
            // The microphone was opened on a dimension, on what one can size, or on a tool's value:
            // the last size said is its value. A dimension made now is the one changed by what is
            // said next.
            // Words of an opening before the one the aim is for are that opening's own aim's.
            let earlier = opening < self.aim_from;
            if let Some(aim) = if earlier { self.aim_before.clone() } else { self.aim.clone() } {
                let Some(size) = spoken::last_size(&text) else { continue };
                match aim {
                    Aim::Dimension(id) => said = Some(say_dimension(app, &id, &size)),
                    Aim::Curves(ids) => {
                        let (words, made) = make_dimension(app, &ids, &size);
                        if let Some(id) = made {
                            *(if earlier { &mut self.aim_before } else { &mut self.aim }) = Some(Aim::Dimension(id));
                        }
                        said = Some(words);
                    }
                    Aim::Handle { field, label } => said = say_handle(app, field, label, &size).or(said),
                    Aim::Number(field) => self.number = Some((field, size)),
                }
                continue;
            }
            // Said during a drawing press whose shape is down by now: for that shape, not the next.
            if self.drawn && !stage(app).is_some_and(|(_, points)| points > 0) {
                continue;
            }
            let heard = self.heard(app, &text, now);
            // Nothing said, or (from a drawing press, or in one word) nothing meant for the shape.
            if heard == Heard::default() && (self.drawn || text.split_whitespace().count() < 2) {
                continue;
            }
            said = Some(heard.words(&text));
        }
        if let Some(settled) = self.settle(app, now) {
            said = Some(settled.words(""));
        }
        said
    }

    /// The size said for a number of the running tool's window since it was last taken, and that
    /// number's field ([`Aim::Number`]).
    pub(crate) fn take_number(&mut self) -> Option<(ScrubField, Spoken)> {
        self.number.take()
    }

    /// The microphone opened on `aim` ([`aim_at`]; `None`: on nothing): the sizes said from now
    /// are its value, until it opens again. The relations named before count no longer.
    pub(crate) fn aim(&mut self, aim: Option<Aim>) {
        // Told as the microphone opens (the frame asks for the next opening after this), or
        // while it is open.
        let from = if self.listening { self.opens } else { self.opens.wrapping_add(1) };
        if from != self.aim_from {
            self.aim_before = self.aim.take();
            self.aim_from = from;
        }
        self.aim = aim;
        self.tried.clear();
        self.related.clear();
    }

    /// What is said while the microphone is open now calls a tool by its name (the right hand
    /// holds the tool arc open, `tool_call`): no size is read in it. Which opening of the
    /// microphone it is; `None` while it is closed.
    pub(crate) fn for_tools(&mut self) -> Option<u32> {
        if !self.listening {
            return None;
        }
        if !self.calls.contains(&self.opens) {
            if self.calls.len() >= CALLS_KEPT {
                self.calls.remove(0);
            }
            self.calls.push(self.opens);
        }
        Some(self.opens)
    }

    /// The words said for a tool's name since they were last taken. Those of an opening not seen yet
    /// ([`SpokenSizes::unseen`]) are kept while the microphone is open.
    pub(crate) fn take_called(&mut self) -> Vec<Words> {
        let keeps = (self.listening && self.is_unseen()).then_some(self.opens);
        let (kept, taken) = std::mem::take(&mut self.called).into_iter().partition(|(_, _, opening)| keeps == Some(*opening));
        self.called = kept;
        taken
    }

    /// This opening of the microphone (the one now, else the last) shows nowhere while `on`: neither
    /// at the belt nor by its words, which are not taken yet either. It may be only a firm click
    /// (`trigger_call`).
    pub(crate) fn unseen(&mut self, on: bool) {
        self.unseen = on.then_some(self.opens);
        if on {
            self.live = None;
        }
    }

    /// The microphone closes and nothing of this opening is read (a firm click, `trigger_call`). After
    /// [`SpokenSizes::hold`] closed it the recogniser first reads the end of what it heard, and the
    /// next opening waits for that, up to 0.6 s in which a word is lost; after this it waits for
    /// nothing. Asked to open and to close again at once, the recogniser's thread drops what it was
    /// hearing, and has counted one opening more.
    pub(crate) fn give_up(&mut self) {
        if std::mem::take(&mut self.listening) {
            if let Some(ask) = &self.ask
                && (ask.send(true).is_err() || ask.send(false).is_err())
            {
                self.ask = None;
            }
            self.given_up = Some(self.opens);
            self.opens = self.opens.wrapping_add(1);
            self.rested = None;
        }
        self.unseen(true);
    }

    /// Whether that is so.
    pub(crate) fn is_unseen(&self) -> bool {
        self.unseen == Some(self.opens)
    }

    /// The words `text`, heard at the frame's time `now`, are shown at the microphone on the belt.
    pub(crate) fn show(&mut self, text: String, now: f64) {
        self.live = Some((text, now));
    }

    /// Whether a voice was heard since the microphone last opened (the microphone's level, not
    /// the recogniser's words, which come later): what was said decides then, and the right A
    /// let go applies no relation of its own (`relation_row`).
    pub(crate) fn spoke(&self) -> bool {
        self.listening && self.spoke
    }

    /// Whether there is a recogniser to hear with.
    pub(crate) fn ready(&self) -> bool {
        self.ask.is_some()
    }

    /// What is being said, and what was said since the microphone last opened and is not read
    /// yet, counts as nothing said (the laser left the microphone among the relations on the
    /// sketch, `relation_row`): its words are not shown, and the ones that still come of this
    /// opening, as the microphone closes too, are not taken. What was applied already stays.
    pub(crate) fn cancel(&mut self) {
        self.dropped = self.opens;
        self.live = None;
        self.last_words.clear();
        self.tried.clear();
        self.related.clear();
        (self.voiced, self.spoke) = (0.0, false);
    }

    /// The microphone is closed now, whoever holds it open (the headset was taken off, the session
    /// ended, no frames come), and what was said to it, or is still to come of this opening,
    /// counts for nothing. Nothing but the next [`SpokenSizes::hold`] opens it again.
    pub(crate) fn close(&mut self) {
        if std::mem::take(&mut self.listening)
            && let Some(ask) = &self.ask
            && ask.send(false).is_err()
        {
            self.ask = None;
        }
        self.cancel();
        self.called.clear();
        self.offered.clear();
        (self.rested, self.pulled, self.number) = (None, false, None);
    }

    /// The relations the selection fits now, where one of them named in the words is to be
    /// applied (the right A holds the microphone open in a sketch, and for a moment after: the
    /// last words come once it has closed); none elsewhere.
    pub(crate) fn offer(&mut self, list: Vec<&'static str>) {
        self.offered = list;
    }

    /// The relations named in the words since the last frame: each one's command and which of
    /// its two ways the word named (Horizontal/Vertical).
    pub(crate) fn take_related(&mut self) -> Vec<(&'static str, Option<&'static str>)> {
        std::mem::take(&mut self.related)
    }

    /// How many sizes wait for a box.
    #[cfg(test)]
    pub(crate) fn waiting(&self) -> usize {
        self.waiting.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use solidcraft_engine::Sel;
    use solidcraft_ui_egui::scenario::Harness;
    use solidcraft_ui_egui::vr_sketch_edit as edit;

    /// A size said on a line with no dimension makes its length's dimension, and the line is
    /// that dimension's from then on. An angle said on one line makes nothing. With two lines
    /// selected, an angle said makes the angle between them, which what is said next changes.
    #[test]
    fn a_size_said_on_a_line_or_on_two_makes_its_dimension() {
        let mut h = Harness::new();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        let line = |h: &mut Harness, points: Value| h.app.run("sketch.line", json!({ "points": points })).unwrap()["curves"][0].as_str().unwrap().to_string();
        let a = line(&mut h, json!([[0, 0], [30, 0]]));
        let b = line(&mut h, json!([[0, 10], [20, 30]]));
        h.settle();
        let said = |text: &str| spoken::sizes(text).into_iter().next().expect("a size");
        let value = |h: &Harness, id: &str| {
            let sk = h.app.session.doc.sketch(edit::open(&h.app).unwrap()).unwrap();
            sk.constraints.iter().find(|c| c.id == id).and_then(|c| c.kind.value()).unwrap()
        };
        let constraints = |h: &Harness| h.app.session.doc.sketch(edit::open(&h.app).unwrap()).unwrap().constraints.len();
        // The first line has no dimension: one is made at the size said.
        assert_eq!(aim_at(&h.app, None, Some(&a)), Some(Aim::Curves(vec![a.clone()])));
        let (words, made) = make_dimension(&mut h.app, std::slice::from_ref(&a), &said("40 mm"));
        let length = made.unwrap_or_else(|| panic!("refused: {words}"));
        h.settle();
        assert_eq!(edit::dimension_is_angle(&h.app, &length), Some(false));
        assert!((value(&h, &length) - 40.0).abs() < 1e-6, "{}", value(&h, &length));
        assert_eq!(aim_at(&h.app, None, Some(&a)), Some(Aim::Dimension(length.clone())), "the line has its dimension now");
        // An angle said on one line: refused, and the sketch is as it was.
        let before = constraints(&h);
        let (_, none) = make_dimension(&mut h.app, std::slice::from_ref(&b), &said("25 degrees"));
        assert_eq!((none, constraints(&h)), (None, before));
        // Two lines selected: the pair goes before the line pointed at, and an angle said is
        // the angle between them.
        h.app.session.selection = vec![Sel::SketchCurve { id: a.clone(), sketch: None }, Sel::SketchCurve { id: b.clone(), sketch: None }];
        assert_eq!(aim_at(&h.app, None, Some(&a)), Some(Aim::Curves(vec![a.clone(), b.clone()])));
        let (words, made) = make_dimension(&mut h.app, &[a.clone(), b.clone()], &said("25 degrees"));
        let angle = made.unwrap_or_else(|| panic!("refused: {words}"));
        h.settle();
        assert_eq!(words, "25 deg");
        assert_eq!(edit::dimension_is_angle(&h.app, &angle), Some(true));
        assert!((value(&h, &angle).abs().to_degrees() - 25.0).abs() < 1e-6, "{}", value(&h, &angle).to_degrees());
        assert_eq!(aim_at(&h.app, None, None), Some(Aim::Dimension(angle.clone())), "the pair has its angle now");
        assert_eq!(say_dimension(&mut h.app, &angle, &said("30 degrees")), "30");
        h.settle();
        assert!((value(&h, &angle).abs().to_degrees() - 30.0).abs() < 1e-6, "{}", value(&h, &angle).to_degrees());
    }

    /// Opened on a handle of the running tool, the size said is that field's value, in the field's
    /// unit; said again in the same opening it is changed again, though the words hold all that
    /// was said; what is no size changes nothing; and with the tool gone nothing is said of it.
    #[test]
    fn a_size_said_on_a_tools_handle_is_its_value_and_again_changes_it() {
        solidcraft_ui_text::pin_system_language();
        let mut h = Harness::new();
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
            .unwrap();
        h.app.session.selection = vec![Sel::Profile { sketch, index: 0 }];
        h.app.start("solid.extrude");
        assert!(vr_handles::drive(&mut h.app, Field::Primary, 10.0, 1.0));
        h.frames(2);
        let label = vr_handles::describe(&h.app).iter().find(|x| x.field == Field::Primary).map(|x| x.label).expect("the arrow");
        let (to_frames, words) = std::sync::mpsc::channel();
        let (ask, _asked) = std::sync::mpsc::channel();
        let mut spoken = SpokenSizes::default();
        spoken.listen(words, ask, Arc::new(AtomicU32::new(0)));
        spoken.aim(Some(Aim::Handle { field: Field::Primary, label }));
        assert_eq!(spoken.hold(false, true, false, 0.0), Some(true));
        let mut say = |h: &mut Harness, text: &str, settled: bool| {
            to_frames.send((text.to_string(), Trust::of(settled), 1)).unwrap();
            spoken.step(&mut h.app, 1.0)
        };
        assert_eq!(say(&mut h, "thirty", false), None, "speech still goes on");
        assert_eq!(say(&mut h, "thirty five", true).as_deref(), Some("Distance 35 mm"));
        assert_eq!(say(&mut h, "thirty five please", true).as_deref(), Some("Distance 35 mm"));
        assert_eq!(say(&mut h, "thirty five please forty two", true).as_deref(), Some("Distance 42 mm"), "said again");
        assert_eq!(say(&mut h, "make this one fifty", true).as_deref(), Some("Distance 50 mm"), "the last number, not the \"one\"");
        assert_eq!(say(&mut h, "radius forty two", true).as_deref(), Some("Distance 42 mm"), "a distance is no diameter");
        assert_eq!(say(&mut h, "a bit more", true), None);
        assert_eq!(say(&mut h, "thirty degrees", true).as_deref(), Some(solidcraft_ui_text::tr("vr.spoken_wants_length")));
        let text = |h: &Harness| vr_handles::describe(&h.app).into_iter().find(|x| x.field == Field::Primary).map(|x| x.text);
        assert_eq!(text(&h).as_deref(), Some("42 mm"), "refused: as it was");
        h.app.dialog = None;
        assert_eq!(say(&mut h, "fifty", true), None);
    }

    /// A size said as a radius or a diameter for a handle that holds the other goes in as that: a
    /// Fillet's holds a radius, but not one by its chord's length.
    #[test]
    fn a_diameter_said_on_a_radius_is_halved() {
        solidcraft_ui_text::pin_system_language();
        let mut h = Harness::new();
        h.app.run("solid.box", json!({"length": 60, "width": 40, "height": 20})).unwrap();
        h.settle();
        h.app.start("solid.fillet");
        h.settle();
        assert_eq!(Round::of_handle(&mut h.app, Field::Primary), Some(Round::Radius));
        assert_eq!(round_factor(&spoken::last_size("diameter ten").unwrap(), Some(Round::Radius)), 0.5);
        assert_eq!(round_factor(&spoken::last_size("radius five").unwrap(), Some(Round::Radius)), 1.0);
        assert_eq!(round_factor(&spoken::last_size("ten").unwrap(), Some(Round::Diameter)), 1.0);
        h.app.dialog.as_mut().unwrap().extra.insert("type".into(), json!("chord"));
        assert_eq!(Round::of_handle(&mut h.app, Field::Primary), None, "the length of a chord");
    }

    /// The microphone held open is closed when the headset comes off, whoever holds it: its thread is
    /// told so at once and only once, what was said in that opening counts for nothing however late
    /// it comes, and the next hold opens it as ever.
    #[test]
    fn the_microphone_closes_when_the_headset_comes_off() {
        let mut h = Harness::new();
        h.settle();
        let (to_frames, words) = std::sync::mpsc::channel();
        let (ask, asked) = std::sync::mpsc::channel();
        let mut spoken = SpokenSizes::default();
        spoken.close();
        spoken.listen(words, ask, Arc::new(AtomicU32::new(0)));
        spoken.close();
        assert!(asked.try_recv().is_err(), "it was not open");
        assert_eq!(spoken.hold(false, true, false, 0.0), Some(true));
        assert_eq!(spoken.for_tools(), Some(1));
        assert_eq!(asked.try_iter().collect::<Vec<_>>(), [true]);
        to_frames.send(("extrude".to_string(), Trust::Live, 1)).unwrap();
        spoken.step(&mut h.app, 0.5);
        spoken.close();
        assert_eq!(asked.try_iter().collect::<Vec<_>>(), [false], "closed at once");
        spoken.close();
        assert!(asked.try_recv().is_err(), "once");
        to_frames.send(("extrude 25 mm".to_string(), Trust::Settled, 1)).unwrap();
        assert_eq!((spoken.step(&mut h.app, 0.7), spoken.live(0.7)), (None, None));
        assert!(spoken.take_called().is_empty() && spoken.for_tools().is_none() && spoken.waiting() == 0);
        assert_eq!(spoken.hold(false, true, false, 1.0), Some(true), "held again");
        assert_eq!(asked.try_iter().collect::<Vec<_>>(), [true]);
    }

    /// Words that were never shown while they were said ([`Trust::Doubted`]) are nothing said where
    /// sizes are listened for, and go to who listens for tools' names where the arc is held open.
    #[test]
    fn doubted_words_go_only_to_who_listens_for_names() {
        let mut h = Harness::new();
        h.settle();
        let (to_frames, words) = std::sync::mpsc::channel();
        let (ask, _asked) = std::sync::mpsc::channel();
        let mut spoken = SpokenSizes::default();
        spoken.listen(words, ask, Arc::new(AtomicU32::new(0)));
        assert_eq!(spoken.hold(false, true, false, 0.0), Some(true));
        to_frames.send(("Plane".to_string(), Trust::Doubted, 1)).unwrap();
        assert_eq!((spoken.step(&mut h.app, 0.5), spoken.live(0.5)), (None, None), "only sizes are listened for");
        assert!(spoken.take_called().is_empty() && spoken.take_related().is_empty());
        assert_eq!(spoken.for_tools(), Some(1));
        to_frames.send(("Plane".to_string(), Trust::Doubted, 1)).unwrap();
        assert_eq!((spoken.step(&mut h.app, 1.0), spoken.live(1.0)), (None, None), "shown once it is known for a name");
        assert_eq!(spoken.take_called(), [("Plane".to_string(), Trust::Doubted, 1)]);
    }

    /// The microphone opened by what may be a firm click (`trigger_call`) shows nothing, and keeps
    /// its words until it is seen: then they are all there. Closed before that, they show nowhere, and
    /// the next opening is seen as ever.
    #[test]
    fn an_opening_not_seen_yet_keeps_its_words() {
        let mut h = Harness::new();
        h.settle();
        let (to_frames, words) = std::sync::mpsc::channel();
        let (ask, asked) = std::sync::mpsc::channel();
        let mut spoken = SpokenSizes::default();
        spoken.listen(words, ask, Arc::new(AtomicU32::new(0)));
        let mut say = |spoken: &mut SpokenSizes, opening: u32, now: f64| {
            to_frames.send(("the fillet tool".to_string(), Trust::Live, opening)).unwrap();
            assert_eq!(spoken.step(&mut h.app, now), None);
        };
        spoken.hold(false, true, false, 0.0);
        assert_eq!(spoken.for_tools(), Some(1));
        spoken.unseen(true);
        say(&mut spoken, 1, 0.5);
        assert!(spoken.is_unseen() && spoken.take_called().is_empty());
        assert_eq!((spoken.live(0.5), spoken.turned(0.55)), (None, 0.0));
        spoken.unseen(false);
        assert_eq!(spoken.take_called(), [("the fillet tool".to_string(), Trust::Live, 1)]);
        say(&mut spoken, 1, 0.6);
        assert!(spoken.live(0.6).is_some() && spoken.turned(0.65) > 0.0);
        assert_eq!(spoken.take_called().len(), 1);
        // The next one a firm click: given up, its thread told to drop it, and nothing of it shows.
        spoken.hold(false, false, false, 1.0);
        spoken.hold(false, true, false, 2.0);
        assert_eq!(spoken.for_tools(), Some(2));
        spoken.unseen(true);
        assert_eq!(asked.try_iter().collect::<Vec<_>>(), [true, false, true]);
        spoken.give_up();
        spoken.give_up();
        assert_eq!(asked.try_iter().collect::<Vec<_>>(), [true, false], "once");
        assert_eq!(spoken.hold(false, false, false, 2.1), None, "closed already");
        say(&mut spoken, 2, 2.2);
        assert_eq!((spoken.live(2.2), spoken.take_called().len()), (None, 0), "sent before the thread was told");
        // The thread counted the one it dropped too: the next one's number is the thread's.
        assert_eq!(spoken.hold(false, true, false, 3.0), Some(true));
        assert_eq!((spoken.for_tools(), spoken.is_unseen()), (Some(4), false));
    }

    /// A size said on one line's dimension, whose words come only once the microphone has opened
    /// again on another's (the headset's own recogniser gives its last words a moment after the
    /// close), is the first one's value: the words are of the opening before.
    #[test]
    fn late_words_go_to_what_their_own_opening_was_on() {
        let mut h = Harness::new();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        let line = |h: &mut Harness, points: Value| h.app.run("sketch.line", json!({ "points": points })).unwrap()["curves"][0].as_str().unwrap().to_string();
        let (a, b) = (line(&mut h, json!([[0, 0], [30, 0]])), line(&mut h, json!([[0, 10], [0, 30]])));
        h.settle();
        let said = |text: &str| spoken::sizes(text).into_iter().next().expect("a size");
        let value = |h: &Harness, id: &str| {
            let sk = h.app.session.doc.sketch(edit::open(&h.app).unwrap()).unwrap();
            sk.constraints.iter().find(|c| c.id == id).and_then(|c| c.kind.value()).unwrap()
        };
        let of_a = make_dimension(&mut h.app, std::slice::from_ref(&a), &said("30")).1.expect("a's length");
        let of_b = make_dimension(&mut h.app, std::slice::from_ref(&b), &said("20")).1.expect("b's length");
        h.settle();
        let (to_frames, words) = std::sync::mpsc::channel();
        let (ask, _asked) = std::sync::mpsc::channel();
        let mut spoken = SpokenSizes::default();
        spoken.listen(words, ask, Arc::new(AtomicU32::new(0)));
        // The first opening, on a's dimension; the second, on b's, before the first one's words.
        spoken.aim(Some(Aim::Dimension(of_a.clone())));
        assert_eq!(spoken.hold(false, true, false, 0.0), Some(true));
        assert_eq!(spoken.hold(false, false, false, 1.0), Some(false));
        spoken.aim(Some(Aim::Dimension(of_b.clone())));
        assert_eq!(spoken.hold(false, true, false, 1.2), Some(true));
        to_frames.send(("40".to_string(), Trust::Settled, 1)).unwrap();
        spoken.step(&mut h.app, 1.3);
        h.settle();
        assert!((value(&h, &of_a) - 40.0).abs() < 1e-6 && (value(&h, &of_b) - 20.0).abs() < 1e-6, "{} {}", value(&h, &of_a), value(&h, &of_b));
        to_frames.send(("25".to_string(), Trust::Settled, 2)).unwrap();
        spoken.step(&mut h.app, 1.5);
        h.settle();
        assert!((value(&h, &of_a) - 40.0).abs() < 1e-6 && (value(&h, &of_b) - 25.0).abs() < 1e-6, "{} {}", value(&h, &of_a), value(&h, &of_b));
    }
}
