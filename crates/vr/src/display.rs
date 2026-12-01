//! The headset's display as the app drives it: the eyes' render scale stepped with the measured
//! frame work (dynamic resolution, [`DynamicScale`]), the frame-rate counter's numbers
//! ([`Counter`]), and where its sign stands in view ([`CounterPlace`]).

use std::collections::VecDeque;

use crate::vector::{add, dot, scale, sub, unit};

/// The least share of the recommended size dynamic resolution draws the eyes at.
pub const FLOOR: f32 = 0.6;

/// How much the scale changes in one step (of each side).
pub const STEP: f32 = 0.1;

/// The frame work's 95th percentile over [`WINDOW`], as a share of the frame budget, above which
/// the scale steps down.
pub const DOWN_SHARE: f64 = 0.85;

/// The share under which the frame work must stay for [`UP_AFTER`] before the scale steps up
/// again. Far below [`DOWN_SHARE`]: a step up costs about a quarter more pixels, which must still
/// be under it.
pub const UP_SHARE: f64 = 0.6;

/// How long the frames looked at stretch back (seconds).
pub const WINDOW: f64 = 1.0;

/// How long the frame work must stay low before the scale steps up (seconds).
pub const UP_AFTER: f64 = 3.0;

/// The longest wait before a step up: each step down that comes soon after a step up
/// ([`BOUNCE`]) doubles the wait, up to this (seconds).
pub const UP_AFTER_MOST: f64 = 24.0;

/// A step down within this long of a step up (seconds) means the step up was too much: the next
/// one waits longer. Calm this long after the last step down, the wait is back to [`UP_AFTER`]
/// (three times it).
pub const BOUNCE: f64 = 10.0;

/// A frame shown this many times the budget after the one before came late: it counts as a frame
/// whose work took the whole budget (the GPU's part is not measured, being late shows it).
pub const LATE: f64 = 1.5;

/// One frame's share of the budget for [`DynamicScale::sample`]: its `work` over the `budget`
/// (seconds), or the whole budget at least where it came late (`period` since the one before, at
/// least [`LATE`] budgets). `None` where the numbers are not ones.
pub fn frame_share(work: f64, period: f64, budget: f64) -> Option<f64> {
    if !(work.is_finite() && work >= 0.0 && budget.is_finite() && budget > 0.0) {
        return None;
    }
    let share = work / budget;
    Some(if period.is_finite() && period >= budget * LATE { share.max(1.0) } else { share })
}

/// The `q` quantile (0 to 1) of `values`, by the nearest rank (0 for none).
fn quantile(values: impl Iterator<Item = f64>, q: f64) -> f64 {
    let mut v: Vec<f64> = values.filter(|x| x.is_finite()).collect();
    v.sort_by(f64::total_cmp);
    let i = ((v.len().saturating_sub(1)) as f64 * q.clamp(0.0, 1.0)).round() as usize;
    v.get(i).copied().unwrap_or(0.0)
}

/// `x` to the hundredth: the steps stay on the same scales however often they are taken.
fn hundredths(x: f32) -> f32 {
    (x * 100.0).round() / 100.0
}

/// Dynamic resolution: the eyes' scale (a share of the recommended size, each side) between
/// [`FLOOR`] and a ceiling, stepped by [`STEP`] from the frames' work against the budget. Down
/// when the work's 95th percentile over the last [`WINDOW`] passes [`DOWN_SHARE`]; up after it
/// stayed under [`UP_SHARE`] for [`UP_AFTER`] (longer after a step up that had to be taken back:
/// [`BOUNCE`]). Each step starts the looking afresh, so a step is judged on frames drawn at its
/// scale. The gap between the two shares, and the longer wait after a bounce, keep it from going
/// back and forth.
#[derive(Clone, Debug)]
pub struct DynamicScale {
    scale: f32,
    ceiling: f32,
    /// Each frame's time (seconds) and share of the budget, the last [`WINDOW`] of them.
    samples: VecDeque<(f64, f64)>,
    /// When the looking started (the first frame, or the last step).
    since: Option<f64>,
    /// Since when the work has stayed low.
    calm_since: Option<f64>,
    /// How long the work must stay low before a step up.
    up_wait: f64,
    last_up: Option<f64>,
    last_down: Option<f64>,
}

impl DynamicScale {
    /// At `ceiling` (1: the recommended size), the most it steps up to.
    pub fn new(ceiling: f32) -> DynamicScale {
        let ceiling = if ceiling.is_finite() { hundredths(ceiling.max(FLOOR)) } else { 1.0 };
        DynamicScale {
            scale: ceiling,
            ceiling,
            samples: VecDeque::new(),
            since: None,
            calm_since: None,
            up_wait: UP_AFTER,
            last_up: None,
            last_down: None,
        }
    }

    /// The scale to draw the eyes at now.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The most it steps up to.
    pub fn ceiling(&self) -> f32 {
        self.ceiling
    }

    /// Start looking afresh from `now`: what came before was drawn at another scale.
    fn restart(&mut self, now: f64) {
        self.samples.clear();
        self.since = Some(now);
        self.calm_since = None;
    }

    /// A frame at `now` (seconds, never going back) took `share` of the budget
    /// ([`frame_share`]): the scale to draw at from now on. A share or a time that is not a
    /// number is passed over.
    pub fn sample(&mut self, now: f64, share: f64) -> f32 {
        if !(now.is_finite() && share.is_finite() && share >= 0.0) {
            return self.scale;
        }
        let since = *self.since.get_or_insert(now);
        if self.last_down.is_none_or(|t| now - t > 3.0 * BOUNCE) {
            self.up_wait = UP_AFTER;
        }
        self.samples.push_back((now, share));
        while self.samples.front().is_some_and(|(t, _)| *t < now - WINDOW) {
            self.samples.pop_front();
        }
        if now - since < WINDOW {
            return self.scale;
        }
        let high = quantile(self.samples.iter().map(|(_, s)| *s), 0.95);
        if high > DOWN_SHARE {
            self.calm_since = None;
            if self.scale > FLOOR {
                self.scale = hundredths((self.scale - STEP).max(FLOOR));
                if self.last_up.is_some_and(|t| now - t < BOUNCE) {
                    self.up_wait = (self.up_wait * 2.0).min(UP_AFTER_MOST);
                }
                self.last_down = Some(now);
                self.restart(now);
            }
            return self.scale;
        }
        if high >= UP_SHARE {
            self.calm_since = None;
            return self.scale;
        }
        // The window found calm covers the frames in it.
        let oldest = self.samples.front().map_or(now, |(t, _)| *t);
        let calm = *self.calm_since.get_or_insert(oldest);
        if now - calm >= self.up_wait && self.scale < self.ceiling {
            self.scale = hundredths((self.scale + STEP).min(self.ceiling));
            self.last_up = Some(now);
            self.restart(now);
        }
        self.scale
    }
}

/// How often the counter's words may change (seconds): at most four times a second, so its sign
/// is painted again no more often.
pub const COUNTER_EVERY: f64 = 0.25;

/// What the frame-rate counter shows: frames a second and the frame work's median over the last
/// [`WINDOW`], and the frames that came late in it ([`LATE`] budgets or more after the one before).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rate {
    pub per_second: f64,
    /// The frame work's median (milliseconds).
    pub work_ms: f64,
    pub late: usize,
}

/// The frame-rate counter: the last [`WINDOW`] of frames, and when its words last changed.
#[derive(Clone, Debug, Default)]
pub struct Counter {
    /// Each frame's time (seconds), its work and the time since the one before (seconds).
    frames: VecDeque<(f64, f64, f64)>,
    shown_at: Option<f64>,
}

impl Counter {
    /// A frame shown at `now` (seconds) took `work`, `period` after the one before (seconds).
    /// What is not a number is passed over.
    pub fn frame(&mut self, now: f64, work: f64, period: f64) {
        if !(now.is_finite() && work.is_finite() && period.is_finite()) {
            return;
        }
        self.frames.push_back((now, work.max(0.0), period.max(0.0)));
        while self.frames.front().is_some_and(|(t, _, _)| *t <= now - WINDOW) {
            self.frames.pop_front();
        }
    }

    /// The numbers to show at `now`, when it is time to change them (the first time, then at most
    /// every [`COUNTER_EVERY`]); `None` in between, when the words shown stay. `budget`: how long
    /// a frame may take (seconds), against which a frame is late.
    pub fn due(&mut self, now: f64, budget: f64) -> Option<Rate> {
        if self.shown_at.is_some_and(|t| now - t < COUNTER_EVERY && now >= t) {
            return None;
        }
        self.shown_at = Some(now);
        Some(self.rate(budget))
    }

    /// The numbers over the frames kept.
    pub fn rate(&self, budget: f64) -> Rate {
        let (Some(first), Some(last)) = (self.frames.front(), self.frames.back()) else {
            return Rate { per_second: 0.0, work_ms: 0.0, late: 0 };
        };
        // The frames after the first, over the time from it to the last.
        let span = last.0 - first.0;
        let per_second = if span > 0.0 { (self.frames.len() - 1) as f64 / span } else { 0.0 };
        let work_ms = quantile(self.frames.iter().map(|f| f.1), 0.5) * 1000.0;
        let late = if budget.is_finite() && budget > 0.0 { self.frames.iter().filter(|f| f.2 >= budget * LATE).count() } else { 0 };
        Rate { per_second, work_ms, late }
    }
}

/// How far in front of the eyes the counter's sign stands (metres).
pub const COUNTER_DISTANCE: f64 = 0.9;

/// How far below the line of sight (radians, about 22°) and to the left of it (about 20°) it
/// stands: low and to one side, out of the way of what is looked at, seen with a glance.
pub const COUNTER_DOWN: f64 = 0.38;
pub const COUNTER_LEFT: f64 = 0.35;

/// How long the sign takes to follow the head most of the way (seconds): it lags a little, so it
/// does not shake with every small turn of the head.
pub const COUNTER_LAG: f64 = 0.3;

/// Where the counter's sign stands: low and to the left in view, following the head smoothly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CounterPlace {
    /// The way from the head to the sign as last placed (a unit vector, room axes).
    toward: Option<[f64; 3]>,
}

impl CounterPlace {
    /// Where the sign stands this frame for a head at `head` whose right and back are `right` and
    /// `back` (unit vectors, room axes), `dt` seconds after the last frame: the way it stood eased
    /// toward the one the head now asks for. `None` where the head's axes are not ones.
    pub fn place(&mut self, head: [f64; 3], right: [f64; 3], back: [f64; 3], dt: f64) -> Option<[f64; 3]> {
        let target = counter_toward(right, back)?;
        let dt = if dt.is_finite() { dt.clamp(0.0, 1.0) } else { 0.0 };
        let keep = (-dt / COUNTER_LAG).exp();
        let toward = match self.toward {
            // Behind the sign's way (a quick turn round): there at once.
            Some(was) if dot(was, target) > 0.0 => unit(add(scale(was, keep), scale(target, 1.0 - keep))).unwrap_or(target),
            _ => target,
        };
        self.toward = Some(toward);
        Some(add(head, scale(toward, COUNTER_DISTANCE)))
    }

    /// Placed afresh next time (the headset was taken off).
    pub fn forget(&mut self) {
        self.toward = None;
    }
}

/// The way from the head to the counter's sign for a head whose right and back are `right` and
/// `back`: ahead, turned [`COUNTER_LEFT`] to the left and [`COUNTER_DOWN`] down about the head's own
/// axes.
fn counter_toward(right: [f64; 3], back: [f64; 3]) -> Option<[f64; 3]> {
    let (right, ahead) = (unit(right)?, unit(scale(back, -1.0))?);
    let up = unit(crate::vector::cross(right, ahead))?;
    let (down, left) = (COUNTER_DOWN.tan(), COUNTER_LEFT.tan());
    unit(sub(sub(ahead, scale(up, down)), scale(right, left)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `frames` frames a second for `seconds` from `start`, each taking `share`: the scale after.
    fn run(d: &mut DynamicScale, start: f64, seconds: f64, share: f64) -> f32 {
        let frames = (seconds * 72.0).round() as usize;
        let mut scale = d.scale();
        for k in 0..frames {
            scale = d.sample(start + k as f64 / 72.0, share);
        }
        scale
    }

    /// Steady heavy frames step the scale down once a second, never past the floor; light ones
    /// step it back up after three seconds each, never past the ceiling.
    #[test]
    fn dynamic_resolution_steps_down_under_load_and_up_when_calm() {
        let mut d = DynamicScale::new(1.0);
        assert_eq!(d.scale(), 1.0);
        assert_eq!(run(&mut d, 0.0, 0.9, 0.95), 1.0, "not before a second was seen");
        assert_eq!(run(&mut d, 0.9, 0.2, 0.95), 0.9);
        assert_eq!(run(&mut d, 1.1, 0.85, 0.95), 0.9, "the next second is judged afresh");
        assert_eq!(run(&mut d, 2.05, 10.0, 0.95), FLOOR, "down to the floor and no further");
        // Calm: up a step after three seconds of it.
        assert_eq!(run(&mut d, 20.0, 2.9, 0.3), FLOOR);
        assert_eq!(run(&mut d, 22.9, 0.2, 0.3), 0.7);
        assert_eq!(run(&mut d, 23.1, 60.0, 0.3), 1.0, "up to the ceiling and no further");
    }

    /// Work between the two shares changes nothing, either way.
    #[test]
    fn dynamic_resolution_holds_between_the_shares() {
        let mut d = DynamicScale::new(1.0);
        run(&mut d, 0.0, 5.0, 0.95);
        let held = d.scale();
        assert!(held < 1.0);
        assert_eq!(run(&mut d, 5.0, 30.0, 0.75), held);
    }

    /// A few slow frames among many fast ones (a twentieth or fewer) are not a reason to step
    /// down; more are.
    #[test]
    fn dynamic_resolution_steps_down_on_the_95th_percentile() {
        let mut d = DynamicScale::new(1.0);
        for k in 0..144 {
            let share = if k % 30 == 0 { 2.0 } else { 0.7 };
            d.sample(k as f64 / 72.0, share);
        }
        assert_eq!(d.scale(), 1.0, "3 slow frames a second");
        for k in 144..288 {
            let share = if k % 10 == 0 { 2.0 } else { 0.7 };
            d.sample(k as f64 / 72.0, share);
        }
        assert!(d.scale() < 1.0, "7 slow frames a second");
    }

    /// A step up that has to be taken back soon makes the next step up wait twice as long (up to
    /// the longest wait), so the scale does not go back and forth; long calm forgets it.
    #[test]
    fn dynamic_resolution_waits_longer_after_a_bounce() {
        // Frames at 72 a second from `start`, each taking `share`, until the scale changes (a
        // minute at most): when it changed, and the time of the next frame.
        let until_change = |d: &mut DynamicScale, start: f64, share: f64| {
            let before = d.scale();
            for k in 0..72 * 60 {
                let t = start + f64::from(k) / 72.0;
                if d.sample(t, share) != before {
                    return (t, t + 1.0 / 72.0);
                }
            }
            (f64::INFINITY, start + 60.0)
        };
        let mut d = DynamicScale::new(1.0);
        let (_, t) = until_change(&mut d, 0.0, 0.95);
        assert_eq!(d.scale(), 0.9);
        // Calm: up after three seconds; then heavy at once: down again within the bounce.
        let (up, t) = until_change(&mut d, t, 0.3);
        assert_eq!(d.scale(), 1.0);
        assert!((up - 4.0).abs() < 0.05, "{up}");
        let (down, t) = until_change(&mut d, t, 0.95);
        assert_eq!(d.scale(), 0.9);
        // Now the next step up waits six seconds.
        let (up, t) = until_change(&mut d, t, 0.3);
        assert_eq!(d.scale(), 1.0);
        assert!((up - down - 6.0).abs() < 0.05, "{}", up - down);
        // Long calm after the last step down: the wait is three seconds again.
        run(&mut d, t, 40.0, 0.3);
        let (down, t) = until_change(&mut d, t + 40.0, 0.95);
        assert_eq!(d.scale(), 0.9);
        let (up, _) = until_change(&mut d, t, 0.3);
        assert!((up - down - 3.0).abs() < 0.05, "{}", up - down);
    }

    /// The ceiling is the most it draws at; times and shares that are not numbers change nothing.
    #[test]
    fn dynamic_resolution_keeps_to_its_ceiling_and_ignores_nonsense() {
        let mut d = DynamicScale::new(0.8);
        assert_eq!(d.scale(), 0.8);
        assert_eq!(run(&mut d, 0.0, 20.0, 0.1), 0.8);
        for bad in [f64::NAN, f64::INFINITY, -1.0] {
            assert_eq!(d.sample(30.0, bad), 0.8);
        }
        assert_eq!(d.sample(f64::NAN, 5.0), 0.8);
        assert_eq!(DynamicScale::new(f32::NAN).scale(), 1.0);
        assert_eq!(DynamicScale::new(0.1).scale(), FLOOR);
    }

    /// A frame's share is its work over the budget, the whole budget at least when it came late.
    #[test]
    fn a_late_frame_counts_as_the_whole_budget() {
        let budget = 1.0 / 72.0;
        assert_eq!(frame_share(budget / 2.0, budget, budget), Some(0.5));
        assert_eq!(frame_share(budget / 2.0, budget * 2.0, budget), Some(1.0));
        assert_eq!(frame_share(budget * 1.2, budget * 2.0, budget), Some(1.2));
        assert_eq!(frame_share(budget / 2.0, f64::NAN, budget), Some(0.5));
        assert_eq!(frame_share(1.0, 1.0, 0.0), None);
        assert_eq!(frame_share(f64::NAN, 1.0, budget), None);
        assert_eq!(frame_share(-1.0, 1.0, budget), None);
    }

    /// The counter says the frames a second, the median work and the late frames over the last
    /// second, and changes its words at most four times a second.
    #[test]
    fn the_counter_shows_the_last_second_four_times_a_second() {
        let mut c = Counter::default();
        let budget = 1.0 / 72.0;
        assert_eq!(c.rate(budget), Rate { per_second: 0.0, work_ms: 0.0, late: 0 });
        for k in 0..144 {
            let period = if k % 36 == 0 { budget * 2.0 } else { budget };
            c.frame(k as f64 / 72.0, 0.008, period);
        }
        let rate = c.rate(budget);
        assert!((rate.per_second - 72.0).abs() < 0.5, "{rate:?}");
        assert!((rate.work_ms - 8.0).abs() < 1e-9, "{rate:?}");
        assert_eq!(rate.late, 2, "the late frames in the last second only");
        assert!(c.due(2.0, budget).is_some());
        assert!(c.due(2.1, budget).is_none());
        assert!(c.due(2.24, budget).is_none());
        assert!(c.due(2.25, budget).is_some());
        assert!(c.due(1.0, budget).is_some(), "a clock gone back shows at once");
        c.frame(f64::NAN, 0.0, 0.0);
        assert_eq!(c.rate(f64::NAN).late, 0);
    }

    /// The counter's sign stands low and to the left of where the head looks, at its distance, and
    /// eases toward a new place as the head turns, getting there.
    #[test]
    fn the_counter_stands_low_to_the_left_and_follows_the_head() {
        let mut p = CounterPlace::default();
        let head = [0.0, 1.6, 0.0];
        let (right, back) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let at = p.place(head, right, back, 0.0).unwrap();
        let d = sub(at, head);
        assert!((crate::vector::length(d) - COUNTER_DISTANCE).abs() < 1e-9);
        assert!(d[0] < -0.2 && d[1] < -0.2 && d[2] < -0.5, "low, left, ahead: {d:?}");
        // The head turns a quarter to the left (looking down −X): the sign lags, then follows.
        let (right2, back2) = ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0]);
        let target = CounterPlace::default().place(head, right2, back2, 0.0).unwrap();
        let soon = p.place(head, right2, back2, 1.0 / 72.0).unwrap();
        let near = |a: [f64; 3], b: [f64; 3]| crate::vector::length(sub(a, b)) < 1e-3;
        assert!(!near(soon, target) && !near(soon, at), "on its way");
        let mut last = soon;
        for _ in 0..200 {
            last = p.place(head, right2, back2, 1.0 / 72.0).unwrap();
        }
        assert!(near(last, target), "there in the end");
        assert!(p.place(head, [0.0; 3], back, 0.1).is_none());
        p.forget();
        assert!(near(p.place(head, right, back, 0.0).unwrap(), at), "placed afresh");
    }
}
