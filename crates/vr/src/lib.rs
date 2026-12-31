//! SolidCraft's VR viewer (docs/vr.md): the design as a thing in the room, held, turned and
//! scaled with the controllers.
//!
//! - [`room`]: where the model is in the room ([`room::Transform`]: one turn, one scale, one
//!   move) and where it first appears.
//! - [`browser_menu`]: the Browser menu at the left hand: its three columns (groups, a list of
//!   items that scrolls, actions), which one the hand is in and what its height picks there.
//! - [`grab`]: the world grab. One hand's grip moves the model; both grips move, turn and scale
//!   it. This is the only way to get around: there is no stick movement, so nobody gets sick.
//! - [`grab_sphere`]: the see-through ball on the right controller, a pointer held in the hand:
//!   its place, sizes and look, and the decision whether it touches a body.
//! - [`handles`]: handles on the model: a running tool's values as an arrow or an outline to take
//!   hold of, where a ray or the grab ball is on one, and the value following the hand along it.
//! - [`labels`]: measurements standing at what they measure: where a flat label turned toward
//!   the head stands beside a line, and which sizes of a shape being drawn stand where.
//! - [`head_jump`]: the head jumping as a headset's tracking settles after a start, after which
//!   what was put in front of the user is put there again.
//! - [`flick`]: a thumbstick pushed out and let go, counted once.
//! - [`icon_models`]: the tool arc's 3D icons: their manifest and parts read into one mesh each
//!   (each vertex knowing its colour role), packed for the GPU, and where one stands on a card.
//! - [`model`]: a controller's model as the VR software hands it out (glTF), ready to draw.
//! - [`controller_fit`]: where a controller's model is drawn (its grip, with the user's own
//!   adjustment of that hand) and where what stands around it goes.
//! - [`marks`]: what is drawn for each controller (its body and its ray), as triangles in the
//!   room.
//! - [`section`]: the section plane held at the controller's tip, in the room and in the
//!   model's units, and the square drawn where it is.
//! - [`tool_arc`]: the tool arc: a curved row of tools in front of the hand with a column above
//!   and below each, picked by moving the hand along it and lifting or lowering it.
//! - [`pull_off`]: the "pull the headset off" gesture that shows the real room or hides it: a
//!   hand closes on a small area beside the headset and pulls out of it.
//! - [`headset_mini`]: the little headset in front of the user that shows that area and where
//!   the hands are round the head, so the gesture can be seen, tried and set.
//! - [`display`]: dynamic resolution (the eyes' scale stepped with the frame work), the
//!   frame-rate counter's numbers and where its sign stands.
//! - [`scrub`]: a number changed by moving the hand: the trigger held on a number field, the
//!   hand moved sideways, the stick picking the step and the grip snapping to it (and the value
//!   following a travel that the handles share).
//! - [`system_speech`]: the headset's own speech recogniser as the app hears it: its events, and
//!   one opening of the microphone over its sessions, pauses and made-up words.
//! - [`tool_words`]: a tool called by its name: the words a recogniser heard matched to the names
//!   the tools answer to. [`misheard`]: what recognisers are known to write for some of them.
//! - [`sketch_draw`]: drawing a sketch with the hand: a press told from a drag, the shape's
//!   sizes for the readout, its sizes snapped to the level's step, and the fine point.
//!
//! The crate is plain maths on the xr crate's poses: the app reads the headset and the
//! controllers, draws the pictures, and feeds the results through here.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod browser_menu;
pub mod controller_fit;
pub mod display;
pub mod flick;
pub mod grab;
pub mod grab_sphere;
pub mod handles;
pub mod head_jump;
pub mod headset_mini;
pub mod icon_models;
pub mod labels;
pub mod marks;
pub mod misheard;
pub mod model;
pub mod picture;
pub mod pull_off;
pub mod room;
pub mod scrub;
pub mod section;
pub mod sketch_draw;
pub mod spoken;
pub mod system_speech;
pub mod tool_arc;
pub mod tool_picker;
pub mod tool_words;
pub mod tune;
pub mod view_snap;

/// Small vector helpers for the room's metres.
pub(crate) mod vector {
    /// The dot product.
    pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    /// The cross product, right-handed.
    pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    }

    /// `a` + `b`.
    pub fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
    }

    /// `a` − `b`.
    pub fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    /// `a` made `s` times as long.
    pub fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
        [a[0] * s, a[1] * s, a[2] * s]
    }

    /// The length of `a`.
    pub fn length(a: [f64; 3]) -> f64 {
        dot(a, a).sqrt()
    }

    /// Whether every component of `a` is a finite number.
    pub fn finite(a: [f64; 3]) -> bool {
        a.iter().all(|x| x.is_finite())
    }

    /// `a` at length 1, or `None` when it has no direction.
    pub fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
        let l = length(a);
        (l.is_finite() && l > 1e-9).then(|| scale(a, 1.0 / l))
    }

    /// The 3 × 3 matrix with these `columns` applied to `v`.
    pub fn turn(columns: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
        add(add(scale(columns[0], v[0]), scale(columns[1], v[1])), scale(columns[2], v[2]))
    }
}
