//! Where a controller is drawn, and where what stands around it goes (docs/vr.md, "The
//! controllers").
//!
//! The VR software's own model of a controller is drawn at the controller's grip pose (Meta's
//! `XR_FB_render_model` models are made for it: with the real room in view the model sits on the
//! real controller). Each hand's model can be moved, turned and scaled by hand ([`Fit`],
//! Preferences › XR › VR › Controllers), about the grip; what stands around the controller (the
//! grab sphere, the tool arc's hovered name) stands at fixed places in the model's own frame, so
//! the same fit moves it with the model ([`Controller::around`]). The rays and the tool arc's
//! reach stay on the aim pose.
//!
//! Those places are given in a right grip's own space (metres along its right, up and back),
//! the left hand's mirrored in x ([`on_hand`]): the grab sphere's middle
//! (`grab_sphere::offset`) and the hovered name's anchor (`tool_arc::label_home`). They are
//! starting values set by hand in this app's headset, each tunable live there. The tool arc
//! reaches from where the aim starts, ahead of the grip (the app gives it the aim pose for its
//! hand: [`Controller::reach_from`]).

use solidcraft_xr::view::Pose;

use crate::model::{self, Mat4};
use crate::vector::{finite, unit};

/// Where `m` puts the point `p`.
pub fn apply(m: &Mat4, p: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| m[0][k] * p[0] + m[1][k] * p[1] + m[2][k] * p[2] + m[3][k])
}

/// A point given in a right grip's space, on the `left_hand`'s: mirrored in x.
pub fn on_hand(p: [f64; 3], left_hand: bool) -> [f64; 3] {
    if left_hand { [-p[0], p[1], p[2]] } else { p }
}

/// The user's adjustment of one hand's controller, on top of the grip pose (Preferences › XR ›
/// VR › Controllers): its model and what stands around it moved, turned and scaled about the grip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// Moved along the grip's own right, up and back (metres).
    pub offset: [f64; 3],
    /// Tilted about the grip's right (degrees; its front up).
    pub tilt: f64,
    /// Turned about the grip's up (degrees; its front to the left).
    pub turn: f64,
    /// Rolled about the grip's back (degrees; its right side up).
    pub roll: f64,
    /// Made this many times as big about the grip, and what stands around it as far from it.
    pub scale: f64,
}

impl Fit {
    /// No adjustment: the model at the grip, as the VR software means it.
    pub const NONE: Fit = Fit { offset: [0.0; 3], tilt: 0.0, turn: 0.0, roll: 0.0, scale: 1.0 };

    /// The adjustment in the grip's space (columns, the move last): turned by the turn, then the
    /// tilt, then the roll (Y · X · Z), scaled, then moved. One
    /// with a number that is not one, or a scale of nothing, is no adjustment.
    pub fn matrix(&self) -> Mat4 {
        let numbers = [self.tilt, self.turn, self.roll, self.scale].into_iter().chain(self.offset);
        if !numbers.into_iter().all(f64::is_finite) || self.scale.abs() < 1e-6 {
            return model::IDENTITY;
        }
        let about = |axis: usize, degrees: f64| {
            let (s, c) = degrees.to_radians().sin_cos();
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let mut m = model::IDENTITY;
            m[a][a] = c;
            m[a][b] = s;
            m[b][a] = -s;
            m[b][b] = c;
            m
        };
        let mut m = model::mul(&model::mul(&about(1, self.turn), &about(0, self.tilt)), &about(2, self.roll));
        for column in m.iter_mut().take(3) {
            for v in column.iter_mut().take(3) {
                *v *= self.scale;
            }
        }
        m[3] = [self.offset[0], self.offset[1], self.offset[2], 1.0];
        m
    }
}

impl Default for Fit {
    fn default() -> Fit {
        Fit::NONE
    }
}

/// A controller as it is drawn this frame: where its model stands (its grip moved by the user's
/// [`Fit`]: a matrix in the room, columns, its scale in it), and where its aim starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controller {
    /// The model's place in the room: the grip pose times the fit.
    pub place: Mat4,
    /// Where the controller's aim starts in the room, while it is tracked.
    pub aim: Option<[f64; 3]>,
}

impl Controller {
    /// The controller whose grip is at `grip` (its aim at `aim`), adjusted by `fit`; `None` when
    /// the grip is not a pose.
    pub fn at(grip: &Pose, aim: Option<&Pose>, fit: &Fit) -> Option<Controller> {
        let place = model::mul(&model::pose_matrix(grip)?, &fit.matrix());
        let aim = aim.map(|a| a.position).filter(|p| finite(*p));
        place.iter().flatten().all(|v| v.is_finite()).then_some(Controller { place, aim })
    }

    /// Where `p` (in a right grip's space, before the fit) stands in the room around this
    /// controller, on the `left_hand` mirrored in x.
    pub fn around(&self, p: [f64; 3], left_hand: bool) -> [f64; 3] {
        apply(&self.place, on_hand(p, left_hand))
    }

    /// Where its model's origin stands in the room (the grip, moved by the fit).
    pub fn origin(&self) -> [f64; 3] {
        [self.place[3][0], self.place[3][1], self.place[3][2]]
    }

    /// Where it is reached from: where its aim starts, else its model's origin. The tool arc's
    /// hand and the point its name faces the eyes from.
    pub fn reach_from(&self) -> [f64; 3] {
        self.aim.unwrap_or_else(|| self.origin())
    }

    /// Its model's right, up and back in the room at length 1 (the fit's scale left out); `None`
    /// for a place that flattens one.
    pub fn axes(&self) -> Option<[[f64; 3]; 3]> {
        let [Some(x), Some(y), Some(z)] = [0, 1, 2].map(|c| unit([self.place[c][0], self.place[c][1], self.place[c][2]])) else { return None };
        Some([x, y, z])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f64; 3], b: [f64; 3], tolerance: f64) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < tolerance)
    }

    /// A place given in a right grip's space stands mirrored in x on the left hand.
    #[test]
    fn a_place_on_the_left_hand_is_mirrored() {
        assert_eq!(on_hand([0.1, 0.2, 0.3], true), [-0.1, 0.2, 0.3]);
        assert_eq!(on_hand([0.1, 0.2, 0.3], false), [0.1, 0.2, 0.3]);
    }

    /// A fit turns (turn, then tilt, then roll), scales about the grip and moves along the grip's
    /// own axes; none is the identity; numbers that are not ones are none.
    #[test]
    fn a_fit_turns_scales_and_moves_about_the_grip() {
        assert_eq!(Fit::NONE.matrix(), model::IDENTITY);
        let tilted = Fit { tilt: 90.0, ..Fit::NONE }.matrix();
        assert!(close(apply(&tilted, [0.0, 0.0, -1.0]), [0.0, 1.0, 0.0], 1e-12), "tilt: the front up");
        let turned = Fit { turn: 90.0, ..Fit::NONE }.matrix();
        assert!(close(apply(&turned, [0.0, 0.0, -1.0]), [-1.0, 0.0, 0.0], 1e-12), "turn: the front left");
        let rolled = Fit { roll: 90.0, ..Fit::NONE }.matrix();
        assert!(close(apply(&rolled, [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0], 1e-12), "roll: the right side up");
        // Turned first, then tilted: the tilted front swung left by the turn.
        let both = Fit { turn: 90.0, tilt: 90.0, ..Fit::NONE }.matrix();
        assert!(close(apply(&both, [0.0, 0.0, -1.0]), [0.0, 1.0, 0.0], 1e-12));
        assert!(close(apply(&both, [1.0, 0.0, 0.0]), [0.0, 0.0, -1.0], 1e-12));
        let moved = Fit { offset: [0.01, 0.02, 0.03], scale: 1.2, ..Fit::NONE }.matrix();
        assert!(close(apply(&moved, [0.1, 0.0, 0.0]), [0.13, 0.02, 0.03], 1e-12), "scaled about the grip, then moved");
        for wild in [Fit { tilt: f64::NAN, ..Fit::NONE }, Fit { offset: [f64::INFINITY, 0.0, 0.0], ..Fit::NONE }, Fit { scale: 0.0, ..Fit::NONE }] {
            assert_eq!(wild.matrix(), model::IDENTITY, "{wild:?}");
        }
    }

    /// Around a controller: its grip turned and moved by its pose, then by the fit; a point on the
    /// left hand mirrored; reached from its aim where there is one, else its own origin; its axes
    /// at length 1 whatever its scale. No pose, no controller.
    #[test]
    fn what_stands_around_a_controller_follows_its_fit() {
        let (s, c) = std::f64::consts::FRAC_PI_4.sin_cos();
        // A quarter turn about the room's up: the grip's right is the room's −Z.
        let grip = Pose { position: [1.0, 1.0, 1.0], orientation: [0.0, s, 0.0, c] };
        let plain = Controller::at(&grip, None, &Fit::NONE).unwrap();
        assert!(close(plain.around([0.1, 0.0, 0.0], false), [1.0, 1.0, 0.9], 1e-12));
        assert!(close(plain.around([0.1, 0.0, 0.0], true), [1.0, 1.0, 1.1], 1e-12));
        assert!(close(plain.reach_from(), [1.0, 1.0, 1.0], 1e-12));
        let fit = Fit { offset: [0.0, 0.05, 0.0], scale: 2.0, ..Fit::NONE };
        let aim = Pose { position: [1.0, 1.2, 0.9], ..grip };
        let fitted = Controller::at(&grip, Some(&aim), &fit).unwrap();
        assert!(close(fitted.around([0.1, 0.0, 0.0], false), [1.0, 1.05, 0.8], 1e-12), "twice as far, and up 5 cm");
        assert!(close(fitted.origin(), [1.0, 1.05, 1.0], 1e-12));
        assert_eq!(fitted.reach_from(), [1.0, 1.2, 0.9], "the aim, unmoved by the fit");
        let axes = fitted.axes().unwrap();
        assert!(close(axes[0], [0.0, 0.0, -1.0], 1e-12) && close(axes[1], [0.0, 1.0, 0.0], 1e-12));
        assert!(Controller::at(&Pose { orientation: [0.0; 4], ..grip }, None, &Fit::NONE).is_none());
        let lost_aim = Pose { position: [f64::NAN; 3], ..grip };
        assert_eq!(Controller::at(&grip, Some(&lost_aim), &Fit::NONE).unwrap().aim, None);
    }
}
