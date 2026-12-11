//! The favourite tools (Preferences › XR › VR › Buttons, "Favourite tools by a thumb slide"): in
//! a sketch, two to four of the tool ring's tools picked by a slide of the right thumb, the eyes
//! staying on the drawing.
//!
//! - **The slide.** The right controller senses the thumb on its thumb rest and on A. The thumb
//!   going from the rest onto A ([`Slide`]) puts the next favourite in hand, and from A onto the
//!   rest the one before (round past the ends, [`QUICK_WRAP`]); with a tool in hand that is no
//!   favourite, either goes to the favourite last picked. A thumb lifted off one and put down on
//!   the other later than [`QUICK_SLIDE_SECONDS`] is no slide, so the thumb gets back by a lift.
//!   Nothing while the trigger holds a drawing or a shape is under way (the thumb then goes to A
//!   to press it), nor with the right grip held. For [`QUICK_SHOWN_SECONDS`] after a slide the
//!   tool ring shows the favourites in their order, the one in hand in front
//!   ([`QuickTools::carousel`]).
//! - **Setting them.** The right stick clicked twice within [`QUICK_DOUBLE_SECONDS`] ([`Clicks`])
//!   starts it. The stick picks a tool as ever; one click keeps the tool in hand as the next
//!   favourite (one kept already is refused); a double click ends it, as does the fourth kept.
//!   Two or more kept are the favourites from then (`VrSettings::quick_tool_list`); with fewer
//!   they stay as they were. A click acts at once: the first click of the double click that ends
//!   it keeps a tool, and the second takes that one out again. The controller says which
//!   favourite is being picked ([`QuickTools::words`]).
//!
//! Out of the box (and with fewer than two kept that the ring has) the favourites are [`FIRST`].

use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_settings::QUICK_TOOLS;
use solidcraft_ui_egui::vr_sketch_draw as bridge;
use solidcraft_vr::flick::Direction;
use solidcraft_xr::input::Pulse;

use crate::confirm;
use crate::sketch_draw::{Carousel, CarouselItem, SketchDraw};

/// The thumb leaving the rest and touching A (or the other way round) within this long (seconds),
/// in either order, is a slide; further apart it was lifted and put down. A first guess, to tune
/// in the hand.
const QUICK_SLIDE_SECONDS: f64 = 0.2;

/// After a slide the next one counts only this much later (seconds): a thumb's edge flickering on
/// a sensor steps once.
const QUICK_SLIDE_PAUSE_SECONDS: f64 = 0.12;

/// Two clicks of the right stick this close together (seconds) are a double click.
const QUICK_DOUBLE_SECONDS: f64 = 0.35;

/// At 1 a slide past the last favourite goes to the first, and back past the first to the last;
/// at 0 it stops at the ends.
const QUICK_WRAP: f64 = 1.0;

/// How long after a slide the tool ring shows the favourites (seconds), and how long they take to
/// pop out.
const QUICK_SHOWN_SECONDS: f64 = 1.5;
const QUICK_POP_SECONDS: f64 = 0.1;

/// At 1 the favourite tools are there where the settings turn them on; at 0 they are put away
/// whatever the settings say: no slide, no double click, no ring of them. Put away for now: a
/// thumb sliding over the sensors is not how they are to be picked (the context menu's "Laser
/// tools" brings them back).
pub(crate) const FAVOURITE_TOOLS: f64 = 0.0;

/// Whether the favourite tools are there at all ([`FAVOURITE_TOOLS`]).
pub(crate) fn offered() -> bool {
    solidcraft_vr::tune!(FAVOURITE_TOOLS) > 0.5
}

/// The favourites out of the box.
const FIRST: [&str; QUICK_TOOLS] = [bridge::LINE, "sketch.rectangle.two_point", "sketch.circle.center", "sketch.arc.three_point"];

/// The fewest favourites kept.
const MIN: usize = 2;

/// The pulse as the setting starts and as its favourites are kept.
const SET: Pulse = Pulse { amplitude: 0.6, seconds: 0.04 };

/// The favourite tools as the settings have them: the kept names the tool ring has, each once;
/// fewer than [`MIN`] of them, [`FIRST`].
pub(crate) fn favourites(app: &SolveApp) -> Vec<&'static str> {
    let mut list: Vec<&'static str> = Vec::new();
    for id in app.preferences.vr.quick_tool_list.iter().take(QUICK_TOOLS) {
        if let Some(cmd) = bridge::ring_entry(id).filter(|cmd| !list.contains(cmd)) {
            list.push(cmd);
        }
    }
    if list.len() < MIN { FIRST.to_vec() } else { list }
}

/// One touch sensor between frames: whether the thumb is on it, and since when it is or is not.
#[derive(Clone, Copy, Debug)]
struct Touch {
    on: bool,
    since: f64,
}

impl Default for Touch {
    fn default() -> Self {
        Touch { on: false, since: f64::NEG_INFINITY }
    }
}

impl Touch {
    fn next(&mut self, on: bool, now: f64) {
        if on != self.on {
            *self = Touch { on, since: now };
        }
    }
}

/// The thumb's slides between the thumb rest and A.
#[derive(Debug, Default)]
pub(crate) struct Slide {
    rest: Touch,
    a: Touch,
    /// When each sensor changed for the slide last counted: a slide needs both changed since.
    counted: Option<(f64, f64)>,
    stepped: Option<f64>,
}

impl Slide {
    /// The sensors this frame (`rest`, `a`: the thumb on each) at `now` (seconds): `Some(true)`
    /// as the thumb has gone from the rest onto A, `Some(false)` from A onto the rest. That is:
    /// it is on the one and off the other, and it came on the one and left the other within
    /// [`QUICK_SLIDE_SECONDS`] of each other, as the later of the two happens. A thumb on both, or
    /// one sensor flickering while the other stays as it is, slides nothing.
    pub(crate) fn read(&mut self, rest: bool, a: bool, now: f64) -> Option<bool> {
        let changed = rest != self.rest.on || a != self.a.on;
        self.rest.next(rest, now);
        self.a.next(a, now);
        if !changed || rest == a {
            return None;
        }
        let within = solidcraft_vr::tune!(QUICK_SLIDE_SECONDS).clamp(0.0, 2.0);
        let recent = |touch: &Touch| now - touch.since <= within;
        let edges = (self.rest.since, self.a.since);
        let fresh = self.counted.is_none_or(|(r, a)| r != edges.0 && a != edges.1);
        if !(recent(&self.rest) && recent(&self.a) && fresh) {
            return None;
        }
        self.counted = Some(edges);
        if self.stepped.is_some_and(|at| now - at < solidcraft_vr::tune!(QUICK_SLIDE_PAUSE_SECONDS).clamp(0.0, 2.0)) {
            return None;
        }
        self.stepped = Some(now);
        Some(a)
    }
}

/// A click of the stick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Click {
    /// A click by itself (so far).
    Single,
    /// The second of two within [`QUICK_DOUBLE_SECONDS`]: the first was a [`Click::Single`].
    Double,
}

/// The right stick's clicks.
#[derive(Debug, Default)]
pub(crate) struct Clicks {
    down: bool,
    last: Option<f64>,
}

impl Clicks {
    /// The stick pressed in or not (`down`) at `now` (seconds): the click as it goes down. A third
    /// click after a double one starts again as a single one.
    pub(crate) fn read(&mut self, down: bool, now: f64) -> Option<Click> {
        let was = std::mem::replace(&mut self.down, down);
        if !down || was {
            return None;
        }
        let within = solidcraft_vr::tune!(QUICK_DOUBLE_SECONDS).clamp(0.05, 1.5);
        if self.last.take().is_some_and(|at| now - at <= within) {
            Some(Click::Double)
        } else {
            self.last = Some(now);
            Some(Click::Single)
        }
    }
}

/// The favourites to try for a slide, in order, as places in a list of `n`: from the one in hand
/// (`at`) the next ones (`forward`) or the ones before, round past the ends (`wrap`) or up to the
/// end; with no favourite in hand, the one last picked (`last`) first.
fn order(n: usize, at: Option<usize>, last: usize, forward: bool, wrap: bool) -> Vec<usize> {
    if n == 0 {
        return Vec::new();
    }
    let step: i64 = if forward { 1 } else { -1 };
    let (first, count) = match at {
        Some(k) => (k as i64 + step, n - 1),
        None => (last.min(n - 1) as i64, n),
    };
    (0..count as i64)
        .map(|j| first + j * step)
        .map_while(|k| if wrap { usize::try_from(k.rem_euclid(n as i64)).ok() } else { usize::try_from(k).ok().filter(|k| *k < n) })
        .collect()
}

/// The favourites being set.
#[derive(Debug, Default)]
struct Setup {
    kept: Vec<&'static str>,
    /// The last click kept a tool: a double click's second takes it out again.
    undo: bool,
    /// When the last one was kept (the frame's time).
    kept_at: f64,
}

/// What a frame reads.
pub(crate) struct Read {
    /// The setting is on and the right stick picks the sketch's tools.
    pub on: bool,
    /// Nothing is held or under way that a slide would change (a drawing, a shape, the grip).
    pub free: bool,
    /// The right thumb on the thumb rest, and on A.
    pub rest: bool,
    pub a: bool,
    /// The right stick pressed in.
    pub click: bool,
    /// The frame's time (seconds).
    pub now: f64,
}

/// What a frame did: what to say at the right controller, and what it feels.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Did {
    pub said: Option<String>,
    pub pulse: Option<Pulse>,
}

/// The favourite tools, between frames.
#[derive(Debug, Default)]
pub(crate) struct QuickTools {
    slide: Slide,
    clicks: Clicks,
    setup: Option<Setup>,
    /// The favourite last picked (its place among them).
    at: usize,
    /// When a slide last picked one (the frame's time): the ring shows the favourites for a while.
    shown: Option<f64>,
    /// The tool a slide put in hand, while it is still the one in hand: the laser's dashes are
    /// the favourites' for as long ([`QuickTools::dashes`]).
    slid_to: Option<&'static str>,
}

impl QuickTools {
    /// One frame. The sensors and the stick are read every frame (a slide or a click begun while
    /// the favourites are off is not finished once they are on). On: a double click starts or
    /// ends the setting, a click in it keeps the tool in hand; outside it a slide puts the next
    /// favourite or the one before in hand.
    pub(crate) fn step(&mut self, app: &mut SolveApp, draw: &mut SketchDraw, read: Read) -> Did {
        let slid = self.slide.read(read.rest, read.a, read.now);
        let click = self.clicks.read(read.click, read.now);
        let mut did = Did::default();
        if !read.on {
            // Off, or no tool ring: a setting under way is dropped, the favourites as they were.
            self.setup = None;
            self.shown = None;
            self.slid_to = None;
            return did;
        }
        // Another tool in hand than the one a slide picked (the stick picked it): the favourites
        // are no longer what is gone through.
        if self.slid_to.is_some() && self.slid_to != draw.tool_shown(app) {
            self.slid_to = None;
        }
        if let Some(setup) = self.setup.as_mut() {
            let ended = match click {
                Some(Click::Single) => {
                    setup.undo = false;
                    match draw.tool_shown(app) {
                        Some(cmd) if setup.kept.contains(&cmd) => {
                            did.said = Some(solidcraft_ui_text::format("vr.quick_already", &[("tool", &bridge::name(app, cmd))]));
                            did.pulse = Some(confirm::REFUSED);
                        }
                        Some(cmd) if setup.kept.len() < QUICK_TOOLS => {
                            setup.kept.push(cmd);
                            setup.undo = true;
                            setup.kept_at = read.now;
                            did.pulse = Some(Pulse::TICK);
                        }
                        _ => did.pulse = Some(confirm::REFUSED),
                    }
                    false
                }
                Some(Click::Double) => {
                    if std::mem::take(&mut setup.undo) {
                        setup.kept.pop();
                    }
                    true
                }
                // Full: over once no second click can still take the last one out.
                None => setup.kept.len() >= QUICK_TOOLS && read.now - setup.kept_at > solidcraft_vr::tune!(QUICK_DOUBLE_SECONDS).clamp(0.05, 1.5),
            };
            if ended {
                let kept = self.setup.take().map(|s| s.kept).unwrap_or_default();
                if kept.len() >= MIN {
                    app.preferences.vr.quick_tool_list = kept.iter().map(|cmd| (*cmd).to_string()).collect();
                    self.at = draw.tool_shown(app).and_then(|cmd| kept.iter().position(|k| *k == cmd)).unwrap_or(0);
                    did.said = Some(solidcraft_ui_text::format("vr.quick_saved", &[("n", &kept.len().to_string())]));
                    did.pulse = Some(SET);
                } else {
                    did.said = Some(solidcraft_ui_text::tr("vr.quick_unchanged").to_string());
                    did.pulse = Some(confirm::NOTHING);
                }
            }
            return did;
        }
        if click == Some(Click::Double) && read.free {
            self.setup = Some(Setup::default());
            self.shown = None;
            did.said = Some(solidcraft_ui_text::tr("vr.quick_setup").to_string());
            did.pulse = Some(SET);
            return did;
        }
        if let Some(forward) = slid.filter(|_| read.free)
            && let Some(cmd) = self.slide_to(app, draw, forward, read.now)
        {
            did.said = Some(bridge::name(app, cmd));
            did.pulse = Some(Pulse::TICK);
        }
        did
    }

    /// The next favourite (`forward`) or the one before put in hand ([`order`]): the first of them
    /// the drawing takes. The tool, when one was.
    fn slide_to(&mut self, app: &mut SolveApp, draw: &mut SketchDraw, forward: bool, now: f64) -> Option<&'static str> {
        let list = favourites(app);
        let shown = draw.tool_shown(app)?;
        let at = list.iter().position(|cmd| *cmd == shown);
        let wrap = solidcraft_vr::tune!(QUICK_WRAP) > 0.5;
        let direction = if forward { Direction::Right } else { Direction::Left };
        for k in order(list.len(), at, self.at, forward, wrap) {
            let Some(&cmd) = list.get(k) else { continue };
            if draw.choose(app, cmd, direction, now).is_some() {
                self.at = k;
                self.shown = Some(now);
                self.slid_to = Some(cmd);
                return Some(cmd);
            }
        }
        None
    }

    /// What the right controller says while the favourites are set: which one is being picked,
    /// and the tool in hand a click would keep.
    pub(crate) fn words(&self, app: &SolveApp, draw: &SketchDraw) -> Option<String> {
        let setup = self.setup.as_ref()?;
        let tool = draw.tool_shown(app)?;
        let n = (setup.kept.len() + 1).min(QUICK_TOOLS);
        Some(solidcraft_ui_text::format("vr.quick_slot", &[("n", &n.to_string()), ("max", &QUICK_TOOLS.to_string()), ("tool", &bridge::name(app, tool))]))
    }

    /// The laser's dashes while the favourites are gone through (`laser_tip`): from a slide
    /// putting one in hand until another tool is: one for each favourite, the one in hand in
    /// gold.
    pub(crate) fn dashes(&self, app: &SolveApp, draw: &SketchDraw) -> Option<crate::laser_tip::Dashes> {
        let cmd = self.slid_to.filter(|cmd| draw.tool_shown(app) == Some(*cmd))?;
        let list = favourites(app);
        let active = list.iter().position(|k| *k == cmd)?;
        Some(crate::laser_tip::Dashes { count: list.len(), active, favourite: true })
    }

    /// The tool ring just after a slide, at the frame's time `now`: the favourites in their order,
    /// the one in hand in front; `None` once [`QUICK_SHOWN_SECONDS`] are over or another tool is
    /// in hand (the ring is then the drawing's own).
    pub(crate) fn carousel(&self, app: &SolveApp, draw: &SketchDraw, now: f64) -> Option<Carousel> {
        let age = now - self.shown?;
        if !(0.0..=solidcraft_vr::tune!(QUICK_SHOWN_SECONDS).max(0.0)).contains(&age) {
            return None;
        }
        let list = favourites(app);
        let shown = draw.tool_shown(app)?;
        let at = list.iter().position(|cmd| *cmd == shown)?;
        let items = list.iter().enumerate().map(|(k, &cmd)| CarouselItem { cmd, across: k as f64 - at as f64, down: 0.0, middle: k == at }).collect();
        let spread = (age / solidcraft_vr::tune!(QUICK_POP_SECONDS).max(1e-3)).clamp(0.0, 1.0);
        Some(Carousel { items, awake: true, relating: false, appear: 1.0, picked: true, ways: 0, focus: 1.0, spread })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frames of `slide` for `(rest, a, seconds)` each: what each read.
    fn reads(slide: &mut Slide, frames: &[(bool, bool, f64)]) -> Vec<Option<bool>> {
        frames.iter().map(|&(rest, a, now)| slide.read(rest, a, now)).collect()
    }

    /// The thumb going from the rest onto A is a slide forward and from A onto the rest one back,
    /// whether it is on both for a moment or on neither; a thumb put down on the other one late
    /// slides nothing.
    #[test]
    fn a_thumb_going_between_the_rest_and_a_is_a_slide() {
        let mut slide = Slide::default();
        // On neither for a moment between.
        assert_eq!(reads(&mut slide, &[(true, false, 0.0), (false, false, 1.0), (false, true, 1.1)]), [None, None, Some(true)]);
        // Back, on both for a moment between.
        assert_eq!(reads(&mut slide, &[(true, true, 2.0), (true, false, 2.05)]), [None, Some(false)]);
        // Lifted off the rest, on A half a second later: no slide.
        assert_eq!(reads(&mut slide, &[(false, false, 3.0), (false, true, 3.5)]), [None, None]);
        // The first frame with the thumb on one: no slide.
        assert_eq!(Slide::default().read(false, true, 0.0), None);
    }

    /// A sensor flickering while the other stays as it is slides nothing, and a flicker just after
    /// a slide does not count it again.
    #[test]
    fn a_flickering_sensor_slides_nothing() {
        // The rest stays touched (the thumb's side) while the tip comes on and off A.
        let mut slide = Slide::default();
        assert_eq!(reads(&mut slide, &[(true, false, 0.0), (true, true, 1.0), (true, false, 1.05), (true, true, 1.1)]), [None; 4]);
        // A slide onto A, then A flickering off and on.
        let mut slide = Slide::default();
        assert_eq!(
            reads(&mut slide, &[(true, false, 0.0), (false, true, 1.0), (false, false, 1.03), (false, true, 1.06), (false, false, 1.5), (false, true, 1.55)]),
            [None, Some(true), None, None, None, None]
        );
    }

    /// A click is a single one as it goes down; a second soon after is the double one, and a third
    /// starts again.
    #[test]
    fn two_clicks_close_together_are_a_double_click() {
        let mut clicks = Clicks::default();
        let mut read = |down, now| clicks.read(down, now);
        assert_eq!(read(true, 0.0), Some(Click::Single));
        assert_eq!(read(true, 0.1), None, "held");
        assert_eq!(read(false, 0.15), None);
        assert_eq!(read(true, 0.25), Some(Click::Double));
        assert_eq!(read(false, 0.3), None);
        assert_eq!(read(true, 0.4), Some(Click::Single), "the third starts again");
        assert_eq!(read(false, 0.5), None);
        assert_eq!(read(true, 1.4), Some(Click::Single), "too late for a double click");
    }

    /// A slide goes to the next favourite or the one before, round past the ends or up to them;
    /// with no favourite in hand, to the one last picked first.
    #[test]
    fn a_slide_goes_through_the_favourites_in_order() {
        assert_eq!(order(4, Some(0), 0, true, true), [1, 2, 3]);
        assert_eq!(order(4, Some(3), 0, true, true), [0, 1, 2]);
        assert_eq!(order(4, Some(0), 0, false, true), [3, 2, 1]);
        assert_eq!(order(4, Some(3), 0, true, false), [] as [usize; 0]);
        assert_eq!(order(4, Some(1), 0, false, false), [0]);
        assert_eq!(order(3, None, 2, true, true), [2, 0, 1]);
        assert_eq!(order(3, None, 9, false, false), [2, 1, 0]);
        assert_eq!(order(2, Some(1), 0, true, true), [0]);
        assert_eq!(order(0, None, 0, true, true), [] as [usize; 0]);
    }
}
