//! The grab sphere: a small see-through ball fixed to the right controller, a little to the left
//! of the grip (where the user put it on their own prototype's controller, carried onto the one
//! drawn here: `controller_fit`). It is a pointer held in the hand: the corner, edge, face or
//! sketch profile of the design it is on lights up, and the right grip or trigger selects it.
//!
//! Plain maths here, tested without a headset: where the ball is on the controller, its sizes and
//! how the right stick steps and grows them, how its size eases, how see-through it is, and
//! whether it touches a body (given that body's exact distance from the middle, which the app
//! measures on the B-rep). The app measures, finds what the ball is on and draws.

use solidcraft_xr::input::Pulse;
use solidcraft_xr::view::Pose;

use crate::controller_fit::{Controller, Fit};
use crate::vector::finite;

/// Where the user put the ball's middle on their prototype's right controller, in that
/// controller's own space (x right, y up, z back; metres): 3 cm to the left and 4.75 cm back of
/// the prototype model's origin, which is not the grip.
pub const PROTOTYPE_HOME: [f64; 3] = [-0.03, 0.0, 0.0475];

/// Where the ball's middle is on the right controller, in its grip's own axes (x right, y up,
/// z back toward the user; metres), before the user's own fit of that controller: 3.16 cm to the
/// left, 0.23 cm down and 0.45 cm ahead. [`PROTOTYPE_HOME`] through the fit of the prototype's
/// controller model onto the one drawn at the grip (`controller_fit::fitted`); taken straight onto
/// the grip it stood 5 cm too far back.
pub const OFFSET: [f64; 3] = [-0.031_575_388, -0.002_303_49, -0.004_473_768];

/// The sizes the stick steps through (radius, metres), smallest first. The radius is the room's,
/// whatever the model's scale.
pub const STEPS: [f64; 3] = [0.0053, 0.010, 0.0187];

/// The step it starts at: the smallest.
pub const START: usize = 0;

/// The middle step's radius (metres): what a big ball's fading is counted from, and the size of
/// the other hand's ball, where none is drawn.
pub const REFERENCE: f64 = STEPS[1];

/// What a press of the ball takes, at its size, of an open sketch: the bigger it is, the more
/// kinds it takes together. Whatever is alone in it is taken at every size. Only in an open
/// sketch: with nothing open the ball is on a corner, an edge, a face or a profile at every size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// The smallest step: one thing a press, the sketch's corners (its points) first.
    Corners,
    /// The next step: its corners and edges (every point and every curve in it) together.
    Edges,
    /// The largest step and every size past it: its corners, edges and faces (points, curves and
    /// closed shapes) are all taken together.
    Faces,
}

impl Reach {
    /// Its name, as `vr.state` reports it.
    pub fn name(self) -> &'static str {
        match self {
            Reach::Corners => "corners",
            Reach::Edges => "edges",
            Reach::Faces => "faces",
        }
    }

    /// Whether it takes edges (a sketch's curves).
    pub fn edges(self) -> bool {
        self != Reach::Corners
    }

    /// Whether it takes faces (a sketch's closed shapes).
    pub fn faces(self) -> bool {
        self == Reach::Faces
    }
}

/// Pushed past this (up or down, 0 to 1) the stick steps the size once...
pub const PUSH: f32 = 0.6;

/// ...and steps again only after it came back within this of the middle.
pub const REARM: f32 = 0.3;

/// Held up at the largest step for longer than this (seconds), the ball keeps growing...
pub const GROW_AFTER: f64 = 0.35;

/// ...by this factor a second...
pub const GROW_RATE: f64 = 1.8;

/// ...up to this radius (metres).
pub const MAX_RADIUS: f64 = 0.60;

/// How fast the shown size follows the size asked for: the gap shrinks by e^(−rate · seconds).
pub const EASE_RATE: f64 = 14.0;

/// The buzz of a step of the size.
pub const STEPPED: Pulse = Pulse { amplitude: 0.25, seconds: 0.03 };

/// How dark the ball's silhouette is (its alpha seen edge-on), and how quickly it clears toward
/// its middle (the power of 1 − |cos| of the angle between the surface and the eye's ray).
pub const RIM_ALPHA: f32 = 0.9;
pub const RIM_POWER: f32 = 1.5;

/// The ball is fully drawn up to this many times the middle step's radius ([`REFERENCE`])...
pub const FADE_FROM: f64 = 2.0;

/// ...and eases to [`FADED`] by this many times it, staying there beyond: a big ball would
/// otherwise darken much of the view.
pub const FADE_TO: f64 = 12.0;
pub const FADED: f64 = 0.35;

/// The ball's size: the step it is on, the radius asked for and the radius shown (easing toward
/// it), and the stick's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    step: usize,
    target: f64,
    shown: f64,
    /// The stick came back near the middle since it last stepped.
    armed: bool,
    /// How long the stick has been held up at the largest step (seconds).
    up_for: f64,
}

impl Default for Size {
    /// The starting step, shown at its size, the stick free.
    fn default() -> Size {
        let radius = STEPS[START];
        Size { step: START, target: radius, shown: radius, armed: true, up_for: 0.0 }
    }
}

impl Size {
    /// The radius shown now (metres).
    pub fn radius(&self) -> f64 {
        self.shown
    }

    /// The radius asked for (metres): where the shown one is going.
    pub fn target(&self) -> f64 {
        self.target
    }

    /// What a press of the ball takes of an open sketch at this size ([`Reach`]): one thing at
    /// the smallest step, its corners and edges together at the next, its faces too at the largest
    /// and past it.
    pub fn reach(&self) -> Reach {
        match self.step {
            0 => Reach::Corners,
            1 => Reach::Edges,
            _ => Reach::Faces,
        }
    }

    /// The stick's `y` (up positive, −1 to 1) this frame, `dt` seconds after the last: up past
    /// [`PUSH`] steps the size up once (a buzz only when it stepped), and held up at the largest
    /// step for over [`GROW_AFTER`] it grows by [`GROW_RATE`] a second up to [`MAX_RADIUS`];
    /// down past it steps back to the largest step when it had grown past it, else one step
    /// down (a buzz either way). The stick steps again only after coming back within [`REARM`].
    /// A reading that is not a number counts as the middle. The buzz to give, if any.
    pub fn stick(&mut self, y: f32, dt: f64) -> Option<Pulse> {
        let y = if y.is_finite() { y.clamp(-1.0, 1.0) } else { 0.0 };
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let last = STEPS.len() - 1;
        if y.abs() < REARM {
            self.armed = true;
            self.up_for = 0.0;
            return None;
        }
        if y > PUSH {
            if std::mem::replace(&mut self.armed, false) {
                self.up_for = 0.0;
                if self.step < last {
                    self.step += 1;
                    self.target = STEPS[self.step];
                    return Some(STEPPED);
                }
                return None;
            }
            if self.step == last {
                self.up_for += dt;
                if self.up_for > GROW_AFTER {
                    self.target = (self.target * GROW_RATE.powf(dt)).clamp(STEPS[last], MAX_RADIUS);
                }
            }
            return None;
        }
        self.up_for = 0.0;
        if y < -PUSH && std::mem::replace(&mut self.armed, false) {
            if self.target > STEPS[last] {
                self.step = last;
            } else {
                self.step = self.step.saturating_sub(1);
            }
            self.target = STEPS[self.step];
            return Some(STEPPED);
        }
        None
    }

    /// The stick did something else this frame (it moved a held model, scrolled a window):
    /// a push made meanwhile does not step the size afterwards, and a hold up does not grow it.
    pub fn taken(&mut self, y: f32) {
        let y = if y.is_finite() { y } else { 0.0 };
        self.armed = y.abs() < REARM;
        self.up_for = 0.0;
    }

    /// The shown radius `dt` seconds on, eased toward the radius asked for.
    pub fn ease(&mut self, dt: f64) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        if !self.shown.is_finite() {
            self.shown = self.target;
        }
        self.shown += (self.target - self.shown) * (1.0 - (-EASE_RATE * dt).exp());
    }
}

/// How opaque the ball is drawn at `radius` (metres), 0 to 1: fully up to [`FADE_FROM`] times the
/// middle step's radius, easing to [`FADED`] at [`FADE_TO`] times it and beyond. A radius that is not a
/// number is drawn fully.
pub fn opacity(radius: f64) -> f64 {
    let times = radius / REFERENCE;
    if !times.is_finite() || times <= FADE_FROM {
        return 1.0;
    }
    if times >= FADE_TO {
        return FADED;
    }
    let t = (times - FADE_FROM) / (FADE_TO - FADE_FROM);
    1.0 - (1.0 - FADED) * t * t * (3.0 - 2.0 * t)
}

/// Where the ball's middle is in the room with the right controller's grip at `grip` and the
/// user's own `fit` of that controller ([`OFFSET`] in its grip's axes, moved, turned and scaled
/// with the controller's model); `None` when the grip is not a pose.
pub fn centre(grip: &Pose, fit: &Fit) -> Option<[f64; 3]> {
    let at = Controller::at(grip, None, fit)?.around(OFFSET, false);
    finite(at).then_some(at)
}

/// Whether the box from `lo` to `hi` (a body's exact box, grown by its tolerance) lies farther
/// than `radius` from `centre`, so that the ball there cannot touch the body in it. Only ever a
/// reason to leave a body out: a box that is not one (a corner that is not a number, or inside
/// out) rules nothing out.
pub fn out_of_reach(centre: [f64; 3], radius: f64, lo: [f64; 3], hi: [f64; 3]) -> bool {
    if !(finite(centre) && finite(lo) && finite(hi) && radius.is_finite()) || (0..3).any(|k| lo[k] > hi[k]) {
        return false;
    }
    let gap = (0..3).map(|k| (lo[k] - centre[k]).max(centre[k] - hi[k]).max(0.0).powi(2)).sum::<f64>().sqrt();
    gap > radius
}

/// Whether `p` lies in the box from `lo` to `hi` (its faces included): only then can it be inside
/// the body the box holds.
pub fn in_box(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> bool {
    (0..3).all(|k| lo[k] <= p[k] && p[k] <= hi[k])
}

/// Whether a ball of `radius` touches a body: its middle is inside the body (`inside`), or the
/// body's exact distance from the middle (`distance`, `None`: not measured) is within the radius.
/// A distance or radius that is not a number touches nothing.
pub fn touches(inside: bool, distance: Option<f64>, radius: f64) -> bool {
    inside || distance.is_some_and(|d| d.is_finite() && radius.is_finite() && d <= radius)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::{add, scale};

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    /// The pose turned by `angle` about the unit `axis`, at `position`.
    fn pose(position: [f64; 3], axis: [f64; 3], angle: f64) -> Pose {
        let (s, c) = (angle * 0.5).sin_cos();
        Pose { position, orientation: [axis[0] * s, axis[1] * s, axis[2] * s, c] }
    }

    /// Steps of the stick: up steps once per push and buzzes, held up at the largest step
    /// nothing steps or buzzes; down steps back one at a time, buzzing even at the smallest.
    #[test]
    fn the_stick_steps_the_size_once_per_push() {
        let mut size = Size::default();
        assert_eq!((size.target(), size.reach()), (STEPS[0], Reach::Corners), "it starts at the smallest: corners only");
        assert_eq!(size.stick(0.7, 0.01), Some(STEPPED), "up a step");
        assert_eq!((size.target(), size.reach()), (STEPS[1], Reach::Edges), "corners and edges");
        size.stick(0.0, 0.01);
        assert_eq!(size.stick(0.7, 0.01), Some(STEPPED), "up another");
        assert_eq!((size.target(), size.reach()), (STEPS[2], Reach::Faces), "faces too");
        assert_eq!(size.stick(0.9, 0.01), None, "held: no second step");
        assert_eq!(size.stick(0.4, 0.01), None, "not back near the middle yet");
        assert_eq!(size.stick(0.8, 0.01), None, "so not armed again");
        assert_eq!(size.stick(0.1, 0.01), None);
        assert_eq!(size.stick(0.8, 0.01), None, "at the largest step a push steps nothing and buzzes not");
        assert_eq!(size.target(), STEPS[2]);
        size.stick(0.0, 0.01);
        assert_eq!(size.stick(-0.7, 0.01), Some(STEPPED));
        assert_eq!(size.target(), STEPS[1]);
        size.stick(0.0, 0.01);
        assert_eq!(size.stick(-0.7, 0.01), Some(STEPPED));
        assert_eq!(size.target(), STEPS[0]);
        size.stick(0.0, 0.01);
        assert_eq!(size.stick(-0.7, 0.01), Some(STEPPED), "down buzzes every time, also at the smallest");
        assert_eq!(size.target(), STEPS[0]);
        assert_eq!(size.stick(0.55, 0.01), None, "short of the push");
    }

    /// Held up at the largest step the ball grows after a moment, by its rate a second, never
    /// past the largest radius; down then puts it back to the largest step at once.
    #[test]
    fn held_up_at_the_largest_step_it_grows() {
        let mut size = Size::default();
        size.stick(0.9, 0.0);
        size.stick(0.0, 0.0);
        size.stick(0.9, 0.0);
        assert_eq!(size.target(), STEPS[2]);
        // Held up a little under the wait: no growth.
        for _ in 0..30 {
            size.stick(0.9, 0.01);
        }
        assert_eq!(size.target(), STEPS[2], "0.30 s is not over 0.35 s");
        for _ in 0..6 {
            size.stick(0.9, 0.01);
        }
        let grown = size.target();
        assert!(grown > STEPS[2], "past the wait it grows");
        assert_eq!(size.reach(), Reach::Faces, "grown past the largest step it takes what that takes");
        size.stick(0.9, 1.0);
        assert!((size.target() / grown - GROW_RATE).abs() < 1e-9, "by its rate a second");
        for _ in 0..100 {
            size.stick(0.9, 1.0);
        }
        assert_eq!(size.target(), MAX_RADIUS, "never past the largest radius");
        size.stick(0.0, 0.01);
        assert_eq!(size.stick(-0.9, 0.01), Some(STEPPED));
        assert_eq!(size.target(), STEPS[2], "back to the largest step");
        size.stick(0.0, 0.01);
        size.stick(-0.9, 0.01);
        assert_eq!(size.target(), STEPS[1], "then a step at a time");
    }

    /// A push the stick made while it did something else steps nothing afterwards; back near the
    /// middle it steps again. Readings that are not numbers count as the middle.
    #[test]
    fn a_push_made_for_something_else_steps_nothing() {
        let mut size = Size::default();
        size.taken(0.9);
        assert_eq!(size.stick(0.9, 0.01), None, "still the same push");
        assert_eq!(size.target(), STEPS[START]);
        size.stick(0.0, 0.01);
        size.stick(0.9, 0.01);
        size.stick(0.0, 0.01);
        assert_eq!(size.stick(0.9, 0.01), Some(STEPPED));
        size.stick(f32::NAN, 0.01);
        assert_eq!(size.stick(-0.9, f64::NAN), Some(STEPPED), "the NaN re-armed it");
        size.taken(f32::NAN);
        assert_eq!(size.stick(0.9, 0.01), Some(STEPPED), "a NaN taken is the middle");
    }

    /// The shown radius eases toward the one asked for at its rate, never past it, and a time
    /// that is not a number leaves it where it is.
    #[test]
    fn the_shown_size_eases_toward_the_size_asked_for() {
        let mut size = Size::default();
        size.stick(0.9, 0.0);
        let (from, to) = (STEPS[START], STEPS[1]);
        size.ease(0.05);
        let expected = from + (to - from) * (1.0 - (-EASE_RATE * 0.05).exp());
        assert!((size.radius() - expected).abs() < 1e-12, "{} vs {expected}", size.radius());
        size.ease(f64::NAN);
        assert!((size.radius() - expected).abs() < 1e-12);
        size.ease(100.0);
        assert!((size.radius() - to).abs() < 1e-12, "there");
    }

    /// Fully drawn up to twice the starting size, easing to its faded strength at twelve times
    /// and staying there; between, it only ever fades.
    #[test]
    fn a_big_ball_fades() {
        let middle = REFERENCE;
        assert_eq!(opacity(STEPS[0]), 1.0);
        assert_eq!(opacity(middle * FADE_FROM), 1.0);
        assert_eq!(opacity(middle * FADE_TO), FADED);
        assert_eq!(opacity(MAX_RADIUS), FADED);
        assert_eq!(opacity(f64::NAN), 1.0);
        let halfway = opacity(middle * (FADE_FROM + FADE_TO) / 2.0);
        assert!((halfway - (1.0 + FADED) / 2.0).abs() < 1e-12, "{halfway}");
        let mut last = 1.0;
        for k in 0..=100 {
            let a = opacity(middle * (FADE_FROM + (FADE_TO - FADE_FROM) * f64::from(k) / 100.0));
            assert!(a <= last + 1e-15 && (FADED..=1.0).contains(&a));
            last = a;
        }
    }

    /// The ball stands where the user put it on their prototype's controller, carried onto the
    /// model drawn at the grip: 3.16 cm to the left of the grip, 0.23 cm down and 0.45 cm ahead, in
    /// the grip's own axes however the controller is turned, and moved, turned and scaled with the
    /// controller by the user's fit of it.
    #[test]
    fn the_ball_stands_where_the_prototype_put_it_on_the_drawn_controller() {
        let derived = crate::controller_fit::fitted(PROTOTYPE_HOME);
        assert!((0..3).all(|k| (derived[k] - OFFSET[k]).abs() < 1e-9), "{derived:?}");
        let grip = Pose { position: [0.2, 1.1, -0.4], orientation: [0.0, 0.0, 0.0, 1.0] };
        let none = Fit::NONE;
        assert!(close(centre(&grip, &none).unwrap(), add(grip.position, OFFSET)));
        // Turned a quarter to the left about the vertical: its right is the room's −Z (its left
        // +Z), and back toward the user is the room's +X.
        let turned = pose([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_2);
        assert!(close(centre(&turned, &none).unwrap(), [OFFSET[2], 1.0 + OFFSET[1], -OFFSET[0]]));
        // The controller lifted 1 cm and made 1.2 times as big: the ball with it.
        let fit = Fit { offset: [0.0, 0.01, 0.0], scale: 1.2, ..Fit::NONE };
        assert!(close(centre(&grip, &fit).unwrap(), add(add(grip.position, scale(OFFSET, 1.2)), [0.0, 0.01, 0.0])));
        assert!(centre(&Pose { position: [f64::NAN; 3], ..grip }, &none).is_none());
        assert!(centre(&Pose { orientation: [0.0; 4], ..grip }, &none).is_none());
    }

    /// A box only rules a body out: farther than the radius from the middle, nearest along a
    /// face, an edge or a corner. A box that is not one rules nothing out.
    #[test]
    fn a_box_beyond_the_radius_rules_its_body_out() {
        let (lo, hi) = ([0.0; 3], [10.0; 3]);
        assert!(!out_of_reach([5.0; 3], 1.0, lo, hi), "inside");
        assert!(!out_of_reach([11.0, 5.0, 5.0], 1.0, lo, hi), "on the radius off a face");
        assert!(out_of_reach([11.5, 5.0, 5.0], 1.0, lo, hi), "beyond it");
        assert!(out_of_reach([11.0, 11.0, 5.0], 1.0, lo, hi), "off an edge: √2 > 1");
        assert!(!out_of_reach([11.0, 11.0, 11.0], 1.8, lo, hi), "off a corner: √3 < 1.8");
        assert!(!out_of_reach([100.0; 3], 1.0, [f64::NAN; 3], hi));
        assert!(!out_of_reach([100.0; 3], 1.0, hi, lo), "inside out");
        assert!(!out_of_reach([100.0; 3], 1.0, [f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), "the empty box");
        assert!(in_box([10.0, 0.0, 5.0], lo, hi) && !in_box([10.1, 0.0, 5.0], lo, hi));
    }

    /// Touching is decided by the exact distance (or the middle inside): within the radius,
    /// on it, not beyond it; nothing measured touches nothing.
    #[test]
    fn a_body_within_the_radius_is_touched() {
        assert!(touches(false, Some(0.5), 1.0));
        assert!(touches(false, Some(1.0), 1.0));
        assert!(!touches(false, Some(1.000001), 1.0));
        assert!(touches(true, Some(5.0), 1.0), "the middle inside a big body");
        assert!(touches(true, None, 1.0));
        assert!(!touches(false, None, 1.0));
        assert!(!touches(false, Some(f64::NAN), 1.0));
        assert!(!touches(false, Some(0.5), f64::NAN));
    }
}
