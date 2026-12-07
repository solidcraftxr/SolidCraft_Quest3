//! Live switches for the headset's drawing, so what each part of a frame costs can be measured on
//! the headset by turning it off and on again, with no rebuild: each is a number live tuning reads
//! (`solidcraft_vr::tune`, the file `tune.json`), on above one half, named
//! `solidcraft_vr_ui::switches::` and the constant's name (`solidcraft_vr_ui::switches::DRAW_FLOOR`).
//! With nothing set each is as its constant: everything drawn, the GPU's times not taken.
//! [`Switches::read`] reads them once a frame; `vr.state` says how they stand (`switches`).

use serde_json::{Value, json};

/// The floor's grid, drawn below the horizon of each eye's picture where a floor is known, the
/// grid is set to show and the real room is not shown. Off: no grid lines on the floor (the
/// floor's ground, darker toward the feet, stays: it is the backdrop's).
pub(crate) const DRAW_FLOOR: f64 = 1.0;

/// The model's depth written into the depth buffer of what is drawn over it, by the pass that lays
/// the model's picture over the backdrop (`fs_eye_depth`). Off: the controllers, the rays, the
/// marks and the belt are no longer hidden by the model; they show in front of it wherever they
/// are.
pub(crate) const DRAW_MODEL_DEPTH: f64 = 1.0;

/// The model's depth pushed back behind the tool arc's and the Browser menu's cards where the
/// model round them is blurred (`model_depth::ModelDepth::bind_band`). Off: within the blurred
/// band the model hides the 3D icons it is nearer than, as it does elsewhere.
pub(crate) const BAND_DEPTH: f64 = 1.0;

/// The blur of the model round the tool arc's and the Browser menu's cards (`arc_blur`: three
/// passes a quarter as big each way, for each eye), even where the setting asks for it. Off: the
/// model stays sharp behind the cards, and its depth is not pushed back there ([`BAND_DEPTH`]).
pub(crate) const ARC_BLUR_LIVE: f64 = 1.0;

/// The Browser menu blurs the model round its cards as the tool arc does (where the setting asks
/// for the arc's blur and [`ARC_BLUR_LIVE`] is on). Off: the model stays sharp behind the menu;
/// the tool arc's blur is as it was.
pub(crate) const MENU_BLUR: f64 = 1.0;

/// Within the blurred band the model's outline and its through-holes go soft: the blurred model
/// fades into what is behind it over the blur's own reach (its strength spread by its coverage,
/// `arc_blur::SOFT_FLOOR`), at no extra pass or read. Off: the blur stops at the model's
/// silhouette, half of its hard edge left, as before 2026-12-01.
pub(crate) const SOFT_SILHOUETTE: f64 = 1.0;

/// The handles on the model and the open sketch's marks drawn a second time, dimmed, where
/// something nearer hides them. Off: they are not seen through the model (or anything nearer).
pub(crate) const SKETCH_MARKS_THROUGH: f64 = 1.0;

/// The grab sphere's glass laid again over the open sketch's numbers and glyphs it is in front of
/// (`sphere_veil`). Off: the numbers stand over the ball whichever is nearer.
pub(crate) const SPHERE_VEIL: f64 = 1.0;

/// The 3D icon models (the tool arc's, the Browser menu's groups', the tool carousel's over the
/// right stick). Off: they show as before the models are read: the arc's and the menu's flat
/// icons on their cards, and of the carousel only the middle tool's flat icon on its board.
pub(crate) const ICONS_3D: f64 = 1.0;

/// The see-through controllers (a hand holding the model, the tool arc or at the Browser menu,
/// or a body set below solid): each mesh drawn three times, solid parts, then the glass's depth,
/// then the glass. Off: every part is drawn solid, once.
pub(crate) const CONTROLLER_SHELL: f64 = 1.0;

/// The straight lasers, the right one's dashes, and what is at their ends (the cursor's ring, the
/// sketch tool's figure, the snap's mark) drawn last, over everything as a mouse's pointer is: the
/// model, the windows, the belt, the sketch's numbers and relation glyphs; only the controllers
/// are over them (their shapes are stamped into the depth first, `Controllers::stamp`). Off: they
/// are drawn in the room's depth, hidden by what is nearer, as before 2026-12-07.
pub(crate) const LASER_OVER: f64 = 1.0;

/// The GPU's time for each frame (`gpu_time`): a few timestamps written and read back a frame or
/// two later, for `vr.state` (`gpu_ms`) and the headset's frame report every 30 seconds (`gpu`).
/// Off by default: taking them costs about 0.2 ms of the frame's CPU time on a Quest 3 (measured
/// 2026-12-01). To measure, set it to 1 in `tune.json`
/// (`"solidcraft_vr_ui::switches::GPU_TIMES": 1`), pushed to the headset's
/// `/sdcard/Android/data/io.tangencylabs.solidcraft.headset/files/`; the app reads it within a
/// second.
pub(crate) const GPU_TIMES: f64 = 0.0;

/// The headset app's hidden window (`solidcraft-headset`'s `host`) painted every frame, as it was
/// before 2026-12-02. Off (the default): painted only on a frame whose picture something reads (a
/// screenshot, `ui.screenshot`); every other frame only its paint callbacks are prepared (the 3D
/// view's uploads the scenes the eyes draw) and egui's shapes are neither tessellated nor drawn.
/// The VR panels (the Browser's and the tools' windows, Options) draw pictures of their own from
/// the app, not from the hidden window's.
pub(crate) const HIDDEN_PAINT_ALWAYS: f64 = 0.0;

/// A finished sketch's projected curves (the automatic border a sketch on a face starts with)
/// drawn in the standalone headset while that sketch is not open, as the desktop draws them. Off
/// (the default): they show only while their sketch is open; the sketch's own curves show as ever.
pub(crate) const SKETCH_BORDER_OUTSIDE: f64 = 0.0;

/// Whether a finished sketch's automatic border is drawn outside it ([`SKETCH_BORDER_OUTSIDE`]),
/// as live tuning has it now.
pub(crate) fn sketch_border_outside() -> bool {
    on(solidcraft_vr::tune!(SKETCH_BORDER_OUTSIDE))
}

/// Whether the hidden window is painted every frame ([`HIDDEN_PAINT_ALWAYS`]), as live tuning has
/// it now: read once a frame by the headset app.
pub fn hidden_paint_always() -> bool {
    on(solidcraft_vr::tune!(HIDDEN_PAINT_ALWAYS))
}

/// How the switches stand this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Switches {
    pub(crate) floor: bool,
    pub(crate) model_depth: bool,
    pub(crate) band_depth: bool,
    pub(crate) arc_blur: bool,
    pub(crate) menu_blur: bool,
    pub(crate) soft_silhouette: bool,
    pub(crate) marks_through: bool,
    pub(crate) veil: bool,
    pub(crate) icons_3d: bool,
    pub(crate) controller_shell: bool,
    pub(crate) laser_over: bool,
    pub(crate) gpu_times: bool,
}

impl Default for Switches {
    /// Each switch as its constant: everything drawn, the GPU's times not taken.
    fn default() -> Switches {
        Switches {
            floor: true,
            model_depth: true,
            band_depth: true,
            arc_blur: true,
            menu_blur: true,
            soft_silhouette: true,
            marks_through: true,
            veil: true,
            icons_3d: true,
            controller_shell: true,
            laser_over: true,
            gpu_times: false,
        }
    }
}

/// A switch's number as on or off: on above one half.
fn on(value: f64) -> bool {
    value > 0.5
}

impl Switches {
    /// The switches as live tuning has them now: read once a frame, and handed to what they gate.
    pub(crate) fn read() -> Switches {
        Switches {
            floor: on(solidcraft_vr::tune!(DRAW_FLOOR)),
            model_depth: on(solidcraft_vr::tune!(DRAW_MODEL_DEPTH)),
            band_depth: on(solidcraft_vr::tune!(BAND_DEPTH)),
            arc_blur: on(solidcraft_vr::tune!(ARC_BLUR_LIVE)),
            menu_blur: on(solidcraft_vr::tune!(MENU_BLUR)),
            soft_silhouette: on(solidcraft_vr::tune!(SOFT_SILHOUETTE)),
            marks_through: on(solidcraft_vr::tune!(SKETCH_MARKS_THROUGH)),
            veil: on(solidcraft_vr::tune!(SPHERE_VEIL)),
            icons_3d: on(solidcraft_vr::tune!(ICONS_3D)),
            controller_shell: on(solidcraft_vr::tune!(CONTROLLER_SHELL)),
            laser_over: on(solidcraft_vr::tune!(LASER_OVER)),
            gpu_times: on(solidcraft_vr::tune!(GPU_TIMES)),
        }
    }

    /// For `vr.state`: each switch by its constant's name, on or off.
    pub(crate) fn json(&self) -> Value {
        json!({
            "DRAW_FLOOR": self.floor,
            "DRAW_MODEL_DEPTH": self.model_depth,
            "BAND_DEPTH": self.band_depth,
            "ARC_BLUR_LIVE": self.arc_blur,
            "MENU_BLUR": self.menu_blur,
            "SOFT_SILHOUETTE": self.soft_silhouette,
            "SKETCH_MARKS_THROUGH": self.marks_through,
            "SPHERE_VEIL": self.veil,
            "ICONS_3D": self.icons_3d,
            "CONTROLLER_SHELL": self.controller_shell,
            "LASER_OVER": self.laser_over,
            "GPU_TIMES": self.gpu_times,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With nothing set by live tuning each switch is as its constant: everything drawn, the GPU's
    /// times not taken; a number at or below one half turns one off.
    #[test]
    fn each_switch_is_its_constant_until_tuned() {
        assert_eq!(Switches::read(), Switches::default());
        let d = Switches::default();
        assert!(
            d.floor
                && d.model_depth
                && d.band_depth
                && d.arc_blur
                && d.menu_blur
                && d.soft_silhouette
                && d.marks_through
                && d.veil
                && d.icons_3d
                && d.controller_shell
                && d.laser_over
        );
        assert!(!d.gpu_times, "the GPU's times are taken only when asked for");
        assert!(on(1.0) && on(0.51));
        assert!(!on(0.5) && !on(0.0) && !on(f64::NAN));
        let names: Vec<String> = d.json().as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        assert_eq!(names.len(), 12);
    }
}
