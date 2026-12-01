//! The head jumping (docs/vr.md, "The belt"): a headset's tracking settles shortly after an app
//! starts, and where the runtime says the head is then moves or turns at once, farther than a
//! head can. What was put in front of the user before that (the belt, the model) no longer is,
//! and no longer faces them, so it is put in front again.
//!
//! Only until the user takes hold of or presses anything: from then on where things stand is
//! theirs, and a tracking glitch moves nothing.

/// A head has jumped when it is this far from where it was a frame before (metres)...
pub const MOVED: f64 = 0.3;

/// ...faster than a head moves (metres a second), so that a slow frame or a moment without
/// tracking is no jump...
pub const SPEED: f64 = 4.0;

/// ...or looks this far round the vertical from where it looked (degrees)...
pub const TURNED: f64 = 30.0;

/// ...faster than a head turns (degrees a second).
pub const TURN_RATE: f64 = 720.0;

/// The head as a frame sees it: where it is (between the eyes; the room, metres), the way it
/// looks along the floor (a unit vector; `None` looking straight up or down), and when (seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    at: [f64; 3],
    ahead: Option<[f64; 2]>,
    time: f64,
}

/// Watches the head for a jump while nothing has been touched yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadWatch {
    last: Option<Seen>,
    /// The user has taken hold of or pressed something: no jump counts any more.
    touched: bool,
}

impl Default for HeadWatch {
    /// Nothing seen and nothing touched yet.
    fn default() -> HeadWatch {
        HeadWatch { last: None, touched: false }
    }
}

impl HeadWatch {
    /// One frame at `now` (seconds): the head at `head` looking down `back`'s opposite (`None`
    /// while it is not tracked: the head as last seen is kept, and a head found again somewhere
    /// else at once has jumped), and whether the user holds or presses anything (`touching`).
    /// Whether the head jumped since the frame before: what was put in front of the user is to be
    /// put there again. Never once anything was touched, and never for numbers that are not.
    pub fn step(&mut self, head: Option<([f64; 3], [f64; 3])>, now: f64, touching: bool) -> bool {
        self.touched |= touching;
        let Some((at, back)) = head.filter(|(at, back)| at.iter().chain(back).all(|v| v.is_finite()) && now.is_finite()) else {
            return false;
        };
        let level = (back[0] * back[0] + back[2] * back[2]).sqrt();
        let ahead = (level > 1e-6).then(|| [-back[0] / level, -back[2] / level]);
        let seen = Seen { at, ahead, time: now };
        let Some(was) = self.last.replace(seen) else { return false };
        if self.touched {
            return false;
        }
        let dt = (now - was.time).max(1e-3);
        let moved = (0..3).map(|k| (at[k] - was.at[k]).powi(2)).sum::<f64>().sqrt();
        let turned = match (ahead, was.ahead) {
            (Some(a), Some(b)) => (a[0] * b[0] + a[1] * b[1]).clamp(-1.0, 1.0).acos().to_degrees(),
            _ => 0.0,
        };
        (moved > MOVED && moved / dt > SPEED) || (turned > TURNED && turned / dt > TURN_RATE)
    }

    /// The headset was taken off (the frames paused): where the head was is forgotten, so putting
    /// it on again somewhere else is no jump.
    pub fn pause(&mut self) {
        self.last = None;
    }

    /// Whether the user has touched anything yet: no jump counts after.
    pub fn touched(&self) -> bool {
        self.touched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A head looking down −Z.
    const AHEAD: [f64; 3] = [0.0, 0.0, 1.0];
    /// A head looking down −X: a quarter turn to the left.
    const LEFT: [f64; 3] = [1.0, 0.0, 0.0];

    /// A head that walks and turns as heads do, frame after frame at 72 Hz, never jumps; one that
    /// is somewhere else from one frame to the next, or looks another way, has.
    #[test]
    fn a_head_jumps_only_when_it_moves_or_turns_farther_than_a_head_can() {
        let mut w = HeadWatch::default();
        let dt = 1.0 / 72.0;
        assert!(!w.step(Some(([0.0, 1.6, 0.0], AHEAD)), 0.0, false), "the first frame has nothing to jump from");
        // Walking at 2 m/s while turning at 300° a second: no jump, however long.
        for k in 1..200 {
            let t = f64::from(k) * dt;
            let angle = (300.0 * t).to_radians();
            assert!(!w.step(Some(([2.0 * t, 1.6, 0.0], [angle.sin(), 0.0, angle.cos()])), t, false), "frame {k}");
        }
        // Then, a frame later, a metre away.
        let mut w = HeadWatch::default();
        w.step(Some(([0.0, 0.0, 0.0], AHEAD)), 0.0, false);
        assert!(w.step(Some(([0.6, 1.6, 0.8], AHEAD)), dt, false), "moved");
        assert!(!w.step(Some(([0.6, 1.6, 0.8], AHEAD)), 2.0 * dt, false), "and stays: once");
        // In place, but looking a quarter turn round.
        assert!(w.step(Some(([0.6, 1.6, 0.8], LEFT)), 3.0 * dt, false), "turned");
        // Nodding down and up is no turn about the vertical, and straight down has no way it looks.
        let mut w = HeadWatch::default();
        w.step(Some(([0.0, 1.6, 0.0], AHEAD)), 0.0, false);
        assert!(!w.step(Some(([0.0, 1.6, 0.0], [0.0, 0.9, 0.44])), dt, false), "looking down");
        assert!(!w.step(Some(([0.0, 1.6, 0.0], [0.0, 1.0, 0.0])), 2.0 * dt, false), "straight down");
        assert!(!w.step(Some(([0.0, 1.6, 0.0], LEFT)), 3.0 * dt, false), "nothing to compare with after straight down");
    }

    /// A slow frame is no jump (a third of a metre in a second is a step), a head lost for a
    /// moment and found elsewhere at once is one, and after the headset was off it is not.
    #[test]
    fn a_slow_frame_is_no_jump_and_a_head_found_elsewhere_at_once_is() {
        let mut w = HeadWatch::default();
        w.step(Some(([0.0, 1.6, 0.0], AHEAD)), 0.0, false);
        assert!(!w.step(Some(([0.4, 1.6, 0.0], AHEAD)), 1.0, false), "0.4 m in a second");
        assert!(!w.step(None, 1.01, false), "not tracked");
        assert!(w.step(Some(([1.4, 1.6, 0.0], AHEAD)), 1.03, false), "found a metre away 30 ms later");
        w.pause();
        assert!(!w.step(Some(([5.0, 1.6, 0.0], LEFT)), 1.05, false), "the headset was off in between");
    }

    /// Once the user has taken hold of or pressed anything, no jump counts: where things stand
    /// is theirs. Numbers that are not move nothing either.
    #[test]
    fn nothing_jumps_once_the_user_has_touched_something() {
        let mut w = HeadWatch::default();
        w.step(Some(([0.0, 1.6, 0.0], AHEAD)), 0.0, false);
        assert!(!w.touched());
        assert!(!w.step(Some(([0.0, 1.6, 0.0], AHEAD)), 0.01, true));
        assert!(w.touched());
        assert!(!w.step(Some(([3.0, 1.6, 0.0], LEFT)), 0.02, false), "let go again: still theirs");
        let mut w = HeadWatch::default();
        w.step(Some(([0.0, 1.6, 0.0], AHEAD)), 0.0, false);
        assert!(!w.step(Some(([f64::NAN, 1.6, 0.0], AHEAD)), 0.01, false));
        assert!(!w.step(Some(([0.0, 1.6, 0.0], [f64::INFINITY, 0.0, 0.0])), 0.02, false));
        assert!(!w.step(Some(([9.0, 1.6, 0.0], AHEAD)), f64::NAN, false));
        assert!(w.step(Some(([9.0, 1.6, 0.0], AHEAD)), 0.03, false), "the first number again: against the last head seen");
    }
}
