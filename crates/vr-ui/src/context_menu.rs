//! The context menu (docs/vr.md): the left controller's menu button shows a short list of
//! settings for what the user is in or points at (`solidcraft_ui_egui::vr_context_menu` draws it,
//! in the Options window's place), and the button again puts it away. While it shows, the left
//! stick is its own: up and down step through its rows, across changes the one it is on; the
//! ray changes any of them as on a Preferences page.
//!
//! What it sets are live-tuned numbers (`solidcraft_vr::tune`): a row names one, and a change
//! is set there at once and kept in the tuning file ([`super::tune::Poll::write`]), so it is
//! still set the next time the app starts. To give something a context menu, name its numbers
//! in [`entries`] under a [`Context`].
//!
//! The menu button is the tool arc's while the arc is held open (it pins the arc to arrange it)
//! and while it is arranged with no tool picker open (it keeps the layout); everywhere else it
//! is the context menu's.

use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_context_menu::{Kind, Row};
use solidcraft_vr::{headset_mini, pull_off, tool_picker, tune};
use solidcraft_xr::input::{Hand, HandInput};

use super::{arc_mic, control_mode, controllers, kind_sign, laser_tip, panel, quick_tools, sketch_draw, sketch_edit, switches, tool_call, tool_card, trigger_call, window_frame};

/// How long after the last change the tuning file is written (seconds).
const WRITE_AFTER: f64 = 1.0;

/// What a context menu is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Context {
    /// The tool picker: the window a "+" of the tool arc opens.
    #[default]
    Picker,
    /// The windows' own controls: the bar that moves one, and its dots.
    Windows,
    /// The right laser's end in a sketch: the tool's figure, and the dashes for the tools of its
    /// kind.
    Laser,
    /// A finished sketch under the right laser with nothing open: what a press on it becomes (a
    /// pull into Extrude, a drawing, the sketch opened).
    Sketches,
    /// An open sketch with the Select tool in hand: its relations' glyphs, what the point drawn
    /// or dragged snaps to and how that is shown, and the microphone's button.
    Relations,
    /// The "pull the headset off" gesture that shows the real room or hides it (`pull_off`): its
    /// area beside the head, its button, and the little headset that shows them, which stands in
    /// front of the user while this context shows ([`on_headset`]).
    Headset,
}

impl Context {
    const ALL: [Context; 6] = [Context::Picker, Context::Windows, Context::Laser, Context::Sketches, Context::Relations, Context::Headset];

    /// What the menu knows it by.
    fn key(self) -> &'static str {
        match self {
            Context::Picker => "picker",
            Context::Windows => "windows",
            Context::Laser => "laser",
            Context::Sketches => "sketches",
            Context::Relations => "relations",
            Context::Headset => "headset",
        }
    }

    /// Its name's message.
    fn label(self) -> &'static str {
        match self {
            Context::Picker => "vr.context_picker",
            Context::Windows => "vr.context_windows",
            Context::Laser => "vr.context_laser",
            Context::Sketches => "vr.context_sketches",
            Context::Relations => "vr.context_relations",
            Context::Headset => "vr.context_headset",
        }
    }

    fn of(key: &str) -> Option<Context> {
        Context::ALL.into_iter().find(|c| c.key() == key)
    }
}

/// One live-tuned number a context menu sets: its name there (the module's path and the
/// constant's name, as `solidcraft_vr::tune!` reads it), its row's name's message, the constant
/// itself, and what the row is.
struct Entry {
    name: &'static str,
    label: &'static str,
    default: f64,
    kind: Kind,
}

/// A number from `min` to `max` in steps of `step`.
fn number(min: f64, max: f64, step: f64) -> Kind {
    Kind::Number { min, max, step }
}

/// The settings of `context`, as its menu lists them.
fn entries(context: Context) -> Vec<Entry> {
    let billboard =
        Entry { name: "solidcraft_vr_ui::window_frame::BILLBOARD", label: "vr.context_billboard", default: window_frame::BILLBOARD, kind: Kind::Toggle };
    match context {
        Context::Picker => vec![
            Entry {
                name: "solidcraft_vr::tool_picker::PICKER_FILL",
                label: "vr.context_picker_fill",
                default: tool_picker::PICKER_FILL,
                kind: number(0.0, 1.0, 0.01),
            },
            Entry {
                name: "solidcraft_vr::tool_picker::PICKER_TILE",
                label: "vr.context_picker_tile",
                default: tool_picker::PICKER_TILE,
                kind: number(0.04, 0.14, 0.001),
            },
            billboard,
            Entry {
                name: "solidcraft_vr::tool_picker::PICKER_ROW_RISE",
                label: "vr.context_picker_rise",
                default: tool_picker::PICKER_ROW_RISE,
                kind: number(-0.15, 0.2, 0.005),
            },
            Entry {
                name: "solidcraft_vr::tool_picker::PICKER_DEPTH_GAP",
                label: "vr.context_picker_gap",
                default: tool_picker::PICKER_DEPTH_GAP,
                kind: number(0.0, 0.2, 0.005),
            },
            Entry {
                name: "solidcraft_vr::tool_picker::PICKER_BUFFER",
                label: "vr.context_picker_buffer",
                default: tool_picker::PICKER_BUFFER,
                kind: number(0.0, 0.1, 0.005),
            },
        ],
        Context::Windows => vec![
            billboard,
            Entry {
                name: "solidcraft_vr_ui::window_frame::DOT_GROW",
                label: "vr.context_dot_grow",
                default: window_frame::DOT_GROW,
                kind: number(0.02, 0.4, 0.01),
            },
            Entry { name: "solidcraft_vr_ui::panel::HOVER_HZ", label: "vr.context_hover_hz", default: panel::HOVER_HZ, kind: number(0.0, 120.0, 5.0) },
        ],
        Context::Laser => vec![
            Entry {
                name: "solidcraft_vr_ui::laser_tip::LASER_DASH_LENGTH",
                label: "vr.context_dash_length",
                default: laser_tip::LASER_DASH_LENGTH,
                kind: number(0.2, 8.0, 0.05),
            },
            Entry { name: "solidcraft_vr_ui::laser_tip::LASER_DASH_GAP", label: "vr.context_dash_gap", default: laser_tip::LASER_DASH_GAP, kind: number(0.1, 5.0, 0.05) },
            Entry {
                name: "solidcraft_vr_ui::laser_tip::LASER_DASH_FROM_TIP",
                label: "vr.context_dash_from_tip",
                default: laser_tip::LASER_DASH_FROM_TIP,
                kind: number(0.0, 40.0, 0.25),
            },
            Entry {
                name: "solidcraft_vr_ui::laser_tip::LASER_DASH_WIDTH",
                label: "vr.context_dash_width",
                default: laser_tip::LASER_DASH_WIDTH,
                kind: number(0.5, 5.0, 0.05),
            },
            Entry {
                name: "solidcraft_vr_ui::laser_tip::LASER_DASH_FORESHORTEN",
                label: "vr.context_dash_foreshorten",
                default: laser_tip::LASER_DASH_FORESHORTEN,
                kind: Kind::Toggle,
            },
            Entry { name: "solidcraft_vr_ui::laser_tip::LASER_TIP_SCALE", label: "vr.context_tip_scale", default: laser_tip::LASER_TIP_SCALE, kind: number(0.5, 6.0, 0.05) },
            Entry { name: "solidcraft_vr_ui::laser_tip::LASER_TIP_ROLL", label: "vr.context_tip_roll", default: laser_tip::LASER_TIP_ROLL, kind: number(0.0, 2.0, 0.05) },
            Entry { name: "solidcraft_vr_ui::laser_tip::SELECT_RING", label: "vr.context_select_ring", default: laser_tip::SELECT_RING, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr_ui::laser_tip::SELECT_RING_OPACITY",
                label: "vr.context_select_ring_opacity",
                default: laser_tip::SELECT_RING_OPACITY,
                kind: number(0.01, 1.0, 0.01),
            },
            Entry {
                name: "solidcraft_vr_ui::laser_tip::SELECT_RING_WIDTH",
                label: "vr.context_select_ring_width",
                default: laser_tip::SELECT_RING_WIDTH,
                kind: number(0.05, 3.0, 0.05),
            },
            Entry { name: "solidcraft_vr_ui::SELECT_REACH_METRES", label: "vr.context_select_reach", default: super::SELECT_REACH_METRES, kind: number(0.002, 0.05, 0.0002) },
            Entry { name: "solidcraft_vr_ui::sketch_edit::SELECT_HOLD", label: "vr.context_select_hold", default: sketch_edit::SELECT_HOLD, kind: number(1.0, 2.0, 0.05) },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::DOUBLE_TAP_SECONDS",
                label: "vr.context_double_tap",
                default: sketch_edit::DOUBLE_TAP_SECONDS,
                kind: number(0.0, 1.5, 0.05),
            },
            Entry {
                name: "solidcraft_vr_ui::laser_tip::LASER_TIP_CONE_SCALE",
                label: "vr.context_cone_scale",
                default: laser_tip::LASER_TIP_CONE_SCALE,
                kind: number(0.1, 2.0, 0.05),
            },
            Entry { name: "solidcraft_vr_ui::switches::LASER_OVER", label: "vr.context_laser_over", default: switches::LASER_OVER, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr_ui::laser_tip::LASER_HIDDEN_LIGHTER",
                label: "vr.context_laser_lighter",
                default: laser_tip::LASER_HIDDEN_LIGHTER,
                kind: number(0.0, 1.0, 0.05),
            },
            Entry {
                name: "solidcraft_vr_ui::controllers::CONTROLLER_HIDDEN_OPACITY",
                label: "vr.context_controller_hidden",
                default: controllers::CONTROLLER_HIDDEN_OPACITY,
                kind: number(0.0, 1.0, 0.05),
            },
            Entry {
                name: "solidcraft_vr_ui::control_mode::BACK_HOLD_SECONDS",
                label: "vr.context_back_hold",
                default: control_mode::BACK_HOLD_SECONDS,
                kind: number(0.1, 1.0, 0.05),
            },
            Entry {
                name: "solidcraft_vr_ui::quick_tools::FAVOURITE_TOOLS",
                label: "vr.context_favourite_tools",
                default: quick_tools::FAVOURITE_TOOLS,
                kind: Kind::Toggle,
            },
        ],
        Context::Sketches => vec![
            Entry { name: "solidcraft_vr_ui::sketch_draw::PULL_METRES", label: "vr.context_pull_metres", default: sketch_draw::PULL_METRES, kind: number(0.002, 0.1, 0.001) },
            Entry {
                name: "solidcraft_vr_ui::sketch_draw::OPEN_SKETCH_DEGREES",
                label: "vr.context_open_sketch_degrees",
                default: sketch_draw::OPEN_SKETCH_DEGREES,
                kind: number(0.5, 15.0, 0.25),
            },
            Entry {
                name: "solidcraft_vr_ui::sketch_draw::SKETCH_ENTER_FULL",
                label: "vr.context_sketch_enter_full",
                default: sketch_draw::SKETCH_ENTER_FULL,
                kind: number(0.7, 1.0, 0.01),
            },
            Entry {
                name: "solidcraft_vr_ui::SKETCH_EDIT_TRIGGER_SECONDS",
                label: "vr.context_sketch_enter_hold",
                default: super::SKETCH_EDIT_TRIGGER_SECONDS,
                kind: number(0.0, 3.0, 0.05),
            },
            Entry {
                name: "solidcraft_vr_ui::sketch_draw::PULL_IN_SKETCH",
                label: "vr.context_pull_in_sketch",
                default: sketch_draw::PULL_IN_SKETCH,
                kind: Kind::Toggle,
            },
            Entry {
                name: "solidcraft_vr_ui::SKETCH_ENTER_STILL_DEGREES",
                label: "vr.context_sketch_enter_still_degrees",
                default: super::SKETCH_ENTER_STILL_DEGREES,
                kind: number(0.5, 15.0, 0.25),
            },
            Entry {
                name: "solidcraft_vr_ui::SKETCH_ENTER_STILL_METRES",
                label: "vr.context_sketch_enter_still_metres",
                default: super::SKETCH_ENTER_STILL_METRES,
                kind: number(0.002, 0.1, 0.001),
            },
        ],
        Context::Relations => vec![
            Entry { name: "solidcraft_vr_ui::sketch_edit::GLYPHS_NEAR_ONLY", label: "vr.context_glyphs_near_only", default: sketch_edit::GLYPHS_NEAR_ONLY, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::GLYPHS_NEAR_RADIUS",
                label: "vr.context_glyphs_near_radius",
                default: sketch_edit::GLYPHS_NEAR_RADIUS,
                kind: number(0.01, 0.5, 0.005),
            },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::GLYPH_HOVER_SCALE",
                label: "vr.context_glyph_hover_scale",
                default: sketch_edit::GLYPH_HOVER_SCALE,
                kind: number(1.0, 3.0, 0.05),
            },
            Entry { name: "solidcraft_vr_ui::sketch_edit::GLYPH_RAY_EASE", label: "vr.context_glyph_ray_ease", default: sketch_edit::GLYPH_RAY_EASE, kind: number(0.2, 2.0, 0.05) },
            Entry { name: "solidcraft_vr_ui::sketch_edit::GLYPH_SIZE", label: "vr.context_glyph_size", default: sketch_edit::GLYPH_SIZE, kind: number(0.004, 0.03, 0.001) },
            Entry { name: "solidcraft_vr_ui::laser_tip::SNAP_GUIDES", label: "vr.context_snap_guides", default: laser_tip::SNAP_GUIDES, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::laser_tip::SNAP_GUIDE_WIDTH", label: "vr.context_snap_guide_width", default: laser_tip::SNAP_GUIDE_WIDTH, kind: number(0.1, 3.0, 0.05) },
            Entry { name: "solidcraft_vr_ui::SURFACE_NAME", label: "vr.context_surface_name", default: super::SURFACE_NAME, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::SURFACE_NAME_SIZE", label: "vr.context_surface_name_size", default: super::SURFACE_NAME_SIZE, kind: number(2.0, 15.0, 0.5) },
            Entry { name: "solidcraft_vr_ui::SURFACE_NAME_LIFT", label: "vr.context_surface_name_lift", default: super::SURFACE_NAME_LIFT, kind: number(0.0, 40.0, 1.0) },
            Entry { name: "solidcraft_vr_ui::SURFACE_SAID", label: "vr.context_surface_said", default: super::SURFACE_SAID, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::SURFACE_SAID_SIZE", label: "vr.context_surface_said_size", default: super::SURFACE_SAID_SIZE, kind: number(3.0, 20.0, 0.5) },
            Entry { name: "solidcraft_vr_ui::SURFACE_SAID_LIFT", label: "vr.context_surface_said_lift", default: super::SURFACE_SAID_LIFT, kind: number(0.0, 60.0, 1.0) },
            Entry { name: "solidcraft_vr_ui::SNAP_GRID_PULL", label: "vr.context_snap_grid_pull", default: super::SNAP_GRID_PULL, kind: number(0.1, 1.0, 0.02) },
            Entry {
                name: "solidcraft_vr_ui::sketch_draw::SNAP_ANGLE_DEGREES",
                label: "vr.context_snap_angle",
                default: sketch_draw::SNAP_ANGLE_DEGREES,
                kind: number(0.0, 45.0, 1.0),
            },
            Entry { name: "solidcraft_vr_ui::sketch_draw::ALIGN_ANYWHERE", label: "vr.context_align_anywhere", default: sketch_draw::ALIGN_ANYWHERE, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::sketch_edit::DRAG_ALIGN", label: "vr.context_drag_align", default: sketch_edit::DRAG_ALIGN, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::sketch_edit::DRAG_READOUT", label: "vr.context_drag_readout", default: sketch_edit::DRAG_READOUT, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::SKETCH_SELECTED_COLOUR",
                label: "vr.context_sketch_selected",
                default: sketch_edit::SKETCH_SELECTED_COLOUR,
                kind: Kind::Colour,
            },
            Entry { name: "solidcraft_vr_ui::sketch_edit::SKETCH_HOVER_COLOUR", label: "vr.context_sketch_hover", default: sketch_edit::SKETCH_HOVER_COLOUR, kind: Kind::Colour },
            Entry { name: "solidcraft_vr_ui::sketch_edit::SKETCH_POINTS", label: "vr.context_sketch_points", default: sketch_edit::SKETCH_POINTS, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::SKETCH_POINT_SHADE",
                label: "vr.context_point_shade",
                default: sketch_edit::SKETCH_POINT_SHADE,
                kind: Kind::Choice { labels: sketch_edit::POINT_SHADES },
            },
            Entry { name: "solidcraft_vr_ui::sketch_edit::OPEN_ENDS", label: "vr.context_open_ends", default: sketch_edit::OPEN_ENDS, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::sketch_draw::SELECT_STROKE", label: "vr.context_select_stroke", default: sketch_draw::SELECT_STROKE, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr_ui::relation_popup::POPUP_ICON",
                label: "vr.context_popup_icon",
                default: crate::relation_popup::POPUP_ICON,
                kind: Kind::Number { min: 0.02, max: 0.12, step: 0.005 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_popup::POPUP_STEP",
                label: "vr.context_popup_step",
                default: crate::relation_popup::POPUP_STEP,
                kind: Kind::Number { min: 0.01, max: 0.08, step: 0.0025 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_popup::POPUP_ARM",
                label: "vr.context_popup_arm",
                default: crate::relation_popup::POPUP_ARM,
                kind: Kind::Number { min: 0.0, max: 0.6, step: 0.05 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_popup::POPUP_FOLLOW",
                label: "vr.context_popup_follow",
                default: crate::relation_popup::POPUP_FOLLOW,
                kind: Kind::Number { min: 0.0, max: 1.0, step: 0.05 },
            },
            Entry { name: "solidcraft_vr_ui::relation_popup::POPUP_GROUND", label: "vr.context_popup_ground", default: crate::relation_popup::POPUP_GROUND, kind: Kind::Colour },
            Entry {
                name: "solidcraft_vr_ui::relation_popup::POPUP_GROUND_ALPHA",
                label: "vr.context_popup_alpha",
                default: crate::relation_popup::POPUP_GROUND_ALPHA,
                kind: Kind::Number { min: 0.0, max: 1.0, step: 0.05 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_row::ROW_LOOK",
                label: "vr.context_row_look",
                default: crate::relation_row::ROW_LOOK,
                kind: Kind::Choice { labels: crate::relation_row::ROW_LOOKS },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_row::ROW_TINT",
                label: "vr.context_row_tint",
                default: crate::relation_row::ROW_TINT,
                kind: Kind::Number { min: 0.0, max: 1.0, step: 0.05 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_row::ROW_ENDS",
                label: "vr.context_row_ends",
                default: crate::relation_row::ROW_ENDS,
                kind: Kind::Number { min: 0.0, max: 1.0, step: 0.05 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_row::ROW_ICON_TINT",
                label: "vr.context_row_icon_tint",
                default: crate::relation_row::ROW_ICON_TINT,
                kind: Kind::Number { min: 0.0, max: 100.0, step: 5.0 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_row::ROW_NAME",
                label: "vr.context_row_name",
                default: crate::relation_row::ROW_NAME,
                kind: Kind::Number { min: -2.0, max: 2.5, step: 0.05 },
            },
            Entry { name: "solidcraft_vr_ui::relation_row::ROW_MIC", label: "vr.context_row_mic", default: crate::relation_row::ROW_MIC, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr_ui::relation_row::ROW_LIFT",
                label: "vr.context_row_lift",
                default: crate::relation_row::ROW_LIFT,
                kind: Kind::Number { min: 0.0, max: 2.5, step: 0.1 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_row::ROW_ICON",
                label: "vr.context_row_icon",
                default: crate::relation_row::ROW_ICON,
                kind: Kind::Number { min: 0.02, max: 0.12, step: 0.005 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_row::ROW_GAIN",
                label: "vr.context_row_gain",
                default: crate::relation_row::ROW_GAIN,
                kind: Kind::Number { min: 0.5, max: 6.0, step: 0.25 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_row::ROW_GROUND",
                label: "vr.context_row_ground",
                default: crate::relation_row::ROW_GROUND,
                kind: Kind::Number { min: 1.5, max: 12.0, step: 0.5 },
            },
            Entry {
                name: "solidcraft_vr_ui::relation_row::ROW_GROUND_ALPHA",
                label: "vr.context_row_alpha",
                default: crate::relation_row::ROW_GROUND_ALPHA,
                kind: Kind::Number { min: 0.0, max: 1.0, step: 0.05 },
            },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::POINT_DOT_SCALE",
                label: "vr.context_point_dot",
                default: sketch_edit::POINT_DOT_SCALE,
                kind: number(0.1, 2.0, 0.05),
            },
            Entry { name: "solidcraft_vr_ui::sketch_edit::QUICK_SPEAK", label: "vr.context_quick_speak", default: sketch_edit::QUICK_SPEAK, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::SPEAK_AFTER",
                label: "vr.context_speak_after",
                default: sketch_edit::SPEAK_AFTER,
                kind: number(0.0, 1.0, 0.005),
            },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::SPEAK_POINTED_AFTER",
                label: "vr.context_speak_pointed_after",
                default: sketch_edit::SPEAK_POINTED_AFTER,
                kind: number(0.0, 1.0, 0.01),
            },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::SPEAK_QUIET",
                label: "vr.context_speak_quiet",
                default: sketch_edit::SPEAK_QUIET,
                kind: number(0.5, 10.0, 0.25),
            },
            // A tool called by its name with the tool arc held open, and its card.
            Entry { name: "solidcraft_vr_ui::tool_call::ARC_LISTENS", label: "vr.context_arc_listens", default: tool_call::ARC_LISTENS, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::arc_mic::MIC_FIRST", label: "vr.context_arc_mic_first", default: arc_mic::MIC_FIRST, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr::tool_arc::MIC_STEP",
                label: "vr.context_arc_mic_step",
                default: solidcraft_vr::tool_arc::MIC_STEP,
                kind: number(solidcraft_vr::tool_arc::MIC_STEPS[0], solidcraft_vr::tool_arc::MIC_STEPS[1], 0.05),
            },
            // The kind of work of the arc's tool under the hand, beside it.
            Entry { name: "solidcraft_vr_ui::kind_sign::KIND_SIGN", label: "vr.context_kind_sign", default: kind_sign::KIND_SIGN, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::kind_sign::KIND_ICON", label: "vr.context_kind_icon", default: kind_sign::KIND_ICON, kind: number(0.01, 0.1, 0.005) },
            Entry { name: "solidcraft_vr_ui::kind_sign::KIND_ASIDE", label: "vr.context_kind_aside", default: kind_sign::KIND_ASIDE, kind: number(-0.2, 0.2, 0.005) },
            Entry { name: "solidcraft_vr_ui::kind_sign::KIND_LIFT", label: "vr.context_kind_lift", default: kind_sign::KIND_LIFT, kind: number(-0.2, 0.3, 0.005) },
            Entry {
                name: "solidcraft_vr_ui::tool_call::CALL_AFTER",
                label: "vr.context_call_after",
                default: tool_call::CALL_AFTER,
                kind: number(0.0, 1.0, 0.01),
            },
            Entry {
                name: "solidcraft_vr_ui::tool_call::CALL_SAID_SECONDS",
                label: "vr.context_call_said",
                default: tool_call::CALL_SAID_SECONDS,
                kind: number(0.2, 5.0, 0.1),
            },
            Entry {
                name: "solidcraft_vr_ui::trigger_call::TRIGGER_CALLS",
                label: "vr.context_trigger_calls",
                default: trigger_call::TRIGGER_CALLS,
                kind: Kind::Toggle,
            },
            Entry {
                name: "solidcraft_vr_ui::trigger_call::TRIGGER_CALL_HOLD",
                label: "vr.context_trigger_call_hold",
                default: trigger_call::TRIGGER_CALL_HOLD,
                kind: number(0.0, 1.0, 0.01),
            },
            Entry {
                name: "solidcraft_vr_ui::control_mode::HANDLE_SPEAKS",
                label: "vr.context_handle_speaks",
                default: control_mode::HANDLE_SPEAKS,
                kind: Kind::Toggle,
            },
            Entry {
                name: "solidcraft_vr_ui::control_mode::VALUE_HOLD_SECONDS",
                label: "vr.context_value_hold",
                default: control_mode::VALUE_HOLD_SECONDS,
                kind: number(0.05, 1.0, 0.01),
            },
            Entry { name: "solidcraft_vr_ui::tool_card::CARD_SHOWS", label: "vr.context_card_shows", default: tool_card::CARD_SHOWS, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::tool_card::CARD_STAYS", label: "vr.context_card_stays", default: tool_card::CARD_STAYS, kind: number(0.0, 30.0, 0.5) },
            Entry { name: "solidcraft_vr_ui::tool_card::CARD_WIDTH", label: "vr.context_card_width", default: tool_card::CARD_WIDTH, kind: number(0.08, 0.6, 0.01) },
            Entry { name: "solidcraft_vr_ui::tool_card::CARD_LIFT", label: "vr.context_card_lift", default: tool_card::CARD_LIFT, kind: number(0.0, 0.3, 0.005) },
            Entry { name: "solidcraft_vr_ui::tool_card::CARD_ICON", label: "vr.context_card_icon", default: tool_card::CARD_ICON, kind: number(0.01, 0.2, 0.005) },
            Entry {
                name: "solidcraft_vr_ui::tool_card::CARD_ICON_LIFT",
                label: "vr.context_card_icon_lift",
                default: tool_card::CARD_ICON_LIFT,
                kind: number(-0.05, 0.15, 0.002),
            },
            // Which recogniser hears what is said (the headset app's speech thread reads these).
            Entry {
                name: "solidcraft_vr::system_speech::SYSTEM_SPEECH",
                label: "vr.context_system_speech",
                default: solidcraft_vr::system_speech::SYSTEM_SPEECH,
                kind: Kind::Toggle,
            },
            Entry {
                name: "solidcraft_vr::system_speech::SYSTEM_OWN_MICROPHONE",
                label: "vr.context_system_own_microphone",
                default: solidcraft_vr::system_speech::SYSTEM_OWN_MICROPHONE,
                kind: Kind::Toggle,
            },
            Entry {
                name: "solidcraft_vr::system_speech::SYSTEM_MICROPHONE_GAIN",
                label: "vr.context_system_microphone_gain",
                default: solidcraft_vr::system_speech::SYSTEM_MICROPHONE_GAIN,
                kind: number(0.25, 8.0, 0.25),
            },
            Entry {
                name: "solidcraft_vr::system_speech::SYSTEM_NEED_LIVE",
                label: "vr.context_system_need_live",
                default: solidcraft_vr::system_speech::SYSTEM_NEED_LIVE,
                kind: Kind::Toggle,
            },
            Entry {
                name: "solidcraft_vr::system_speech::SYSTEM_FREE_FORM",
                label: "vr.context_system_free_form",
                default: solidcraft_vr::system_speech::SYSTEM_FREE_FORM,
                kind: Kind::Toggle,
            },
            Entry {
                name: "solidcraft_vr::system_speech::SYSTEM_OWN_WORDS",
                label: "vr.context_system_own_words",
                default: solidcraft_vr::system_speech::SYSTEM_OWN_WORDS,
                kind: Kind::Toggle,
            },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::TEXT_HEIGHT",
                label: "vr.context_text_height",
                default: sketch_edit::TEXT_HEIGHT,
                kind: number(0.008, 0.04, 0.001),
            },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::TEXT_NEAR",
                label: "vr.context_text_near",
                default: sketch_edit::TEXT_NEAR,
                kind: number(0.2, 3.0, 0.1),
            },
            Entry { name: "solidcraft_vr_ui::sketch_edit::TEXT_STEP", label: "vr.context_text_step", default: sketch_edit::TEXT_STEP, kind: number(0.0, 0.1, 0.005) },
            Entry { name: "solidcraft_vr_ui::sketch_edit::LAYOUT_STEP", label: "vr.context_layout_step", default: sketch_edit::LAYOUT_STEP, kind: number(0.0, 0.3, 0.02) },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::TEXT_FOLLOW",
                label: "vr.context_text_follow",
                default: sketch_edit::TEXT_FOLLOW,
                kind: number(0.0, 1.0, 0.05),
            },
            Entry { name: "solidcraft_vr_ui::sketch_draw::ANGLE_ALIGN", label: "vr.context_angle_align", default: sketch_draw::ANGLE_ALIGN, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr_ui::sketch_draw::ANGLE_BOTH_WAYS",
                label: "vr.context_angle_both_ways",
                default: sketch_draw::ANGLE_BOTH_WAYS,
                kind: Kind::Toggle,
            },
            Entry { name: "solidcraft_vr_ui::sketch_draw::TRIM_HOLD", label: "vr.context_trim_hold", default: sketch_draw::TRIM_HOLD, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::sketch_draw::TRIM_HOLD_DRAWS", label: "vr.context_trim_hold_draws", default: sketch_draw::TRIM_HOLD_DRAWS, kind: Kind::Toggle },
            Entry {
                name: "solidcraft_vr_ui::sketch_draw::TRIM_DELETE_TINT",
                label: "vr.context_trim_delete_tint",
                default: sketch_draw::TRIM_DELETE_TINT,
                kind: number(0.0, 1.0, 0.05),
            },
            Entry {
                name: "solidcraft_vr_ui::sketch_edit::DRAG_READOUT_LETTERS",
                label: "vr.context_drag_readout_letters",
                default: sketch_edit::DRAG_READOUT_LETTERS,
                kind: number(0.003, 0.02, 0.0005),
            },
            Entry {
                name: "solidcraft_vr_ui::control_mode::MIC_HOLD_SECONDS",
                label: "vr.context_mic_hold",
                default: control_mode::MIC_HOLD_SECONDS,
                kind: number(0.05, 1.0, 0.01),
            },
        ],
        Context::Headset => vec![
            Entry { name: "solidcraft_vr::pull_off::ZONE_SIDE", label: "vr.context_pull_off_side", default: pull_off::ZONE_SIDE, kind: number(0.0, 0.35, 0.005) },
            Entry { name: "solidcraft_vr::pull_off::ZONE_UP", label: "vr.context_pull_off_up", default: pull_off::ZONE_UP, kind: number(-0.25, 0.25, 0.005) },
            Entry {
                name: "solidcraft_vr::pull_off::ZONE_FORWARD",
                label: "vr.context_pull_off_forward",
                default: pull_off::ZONE_FORWARD,
                kind: number(-0.25, 0.35, 0.005),
            },
            Entry {
                name: "solidcraft_vr::pull_off::ZONE_RADIUS",
                label: "vr.context_pull_off_radius",
                default: pull_off::ZONE_RADIUS,
                kind: number(0.03, 0.3, 0.005),
            },
            Entry { name: "solidcraft_vr::pull_off::PULL", label: "vr.context_pull_off_pull", default: pull_off::PULL, kind: number(0.0, 0.3, 0.005) },
            Entry { name: "solidcraft_vr::pull_off::BUTTON", label: "vr.context_pull_off_button", default: pull_off::BUTTON, kind: Kind::Choice { labels: pull_off::BUTTONS } },
            Entry { name: "solidcraft_vr::pull_off::BOTH_HANDS", label: "vr.context_pull_off_both", default: pull_off::BOTH_HANDS, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr::pull_off::FEEL_ZONE", label: "vr.context_pull_off_feel", default: pull_off::FEEL_ZONE, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr::headset_mini::MINI_SCALE", label: "vr.context_mini_scale", default: headset_mini::MINI_SCALE, kind: number(0.15, 1.0, 0.05) },
            Entry { name: "solidcraft_vr::headset_mini::MINI_AHEAD", label: "vr.context_mini_ahead", default: headset_mini::MINI_AHEAD, kind: number(0.25, 1.0, 0.05) },
            Entry { name: "solidcraft_vr::headset_mini::MINI_BELOW", label: "vr.context_mini_below", default: headset_mini::MINI_BELOW, kind: number(-0.2, 0.5, 0.02) },
            Entry { name: "solidcraft_vr::headset_mini::MINI_STAYS", label: "vr.context_mini_stays", default: headset_mini::MINI_STAYS, kind: Kind::Toggle },
        ],
    }
}

/// Whether the menu shows the "pull the headset off" gesture's settings: the little headset
/// stands in front of the user then (`pull_off::mini`).
pub(crate) fn on_headset(app: &SolveApp) -> bool {
    app.services.vr_context.shown && app.services.vr_context.context == Context::Headset.key()
}

/// What the user is in as the menu button goes down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Around {
    /// The tool arc is held open, not pinned: the button pins it.
    pub arc_held: bool,
    /// The tool arc is pinned to be arranged.
    pub arranging: bool,
    /// The tool picker is open.
    pub picker: bool,
    /// The right hand's ray is on a window or its controls.
    pub on_window: bool,
    /// A sketch is drawn in (or the Origin widget's plane is ready for one): the right laser
    /// carries the tool in hand.
    pub sketch: bool,
    /// Nothing is open and the right laser is on a finished sketch.
    pub on_sketch: bool,
    /// In that sketch the Select tool is in hand (no drawing tool).
    pub selecting: bool,
    /// A hand's ray is on the Options window (which shows the menu): the left stick is the
    /// menu's then, and whatever else it is (undo and redo) the rest of the time.
    pub on_options: bool,
    /// The right hand is in the "pull the headset off" gesture's area beside the head.
    pub at_head: bool,
}

/// What a frame of the menu asks of the session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    /// A tick for the left hand: the menu opened or closed, the stick stepped or flipped a switch.
    pub tick: bool,
    /// The tuning file is to be written: what was changed has settled.
    pub write: bool,
}

/// The context menu between frames.
#[derive(Default)]
pub(crate) struct ContextMenu {
    /// The menu button was down last frame.
    menu_was: bool,
    /// The press now held is the menu's: nothing else reads it.
    taken: bool,
    /// The context it last showed: shown again where nothing says which.
    last: Context,
    /// When the last frame was (seconds).
    before: Option<f64>,
    /// When a value was last changed that the tuning file does not hold yet.
    unwritten: Option<f64>,
}

impl ContextMenu {
    /// The controllers as the rest of the frame reads them, at `now` (seconds), with the user
    /// in `around`: the left menu button shows the menu or puts it away (and is then no button
    /// to anything else until let go), and while the menu shows the left stick is the menu's
    /// (it reads at rest to the rest). The rows changed are set where they belong.
    pub(crate) fn read(&mut self, app: &mut SolveApp, mut hands: [HandInput; 2], around: Around, now: f64) -> ([HandInput; 2], Asked) {
        let mut asked = Asked::default();
        let dt = self.before.map_or(0.0, |before| (now - before).clamp(0.0, 0.1));
        self.before = Some(now);
        let left = Hand::Left.index();
        let Some(hand) = hands.get_mut(left) else { return (hands, asked) };
        let was = std::mem::replace(&mut self.menu_was, hand.menu);
        let pressed = hand.menu && !was;
        if pressed {
            if app.services.vr_context.shown {
                app.services.vr_context.shown = false;
                (self.taken, asked.tick) = (true, true);
            } else if !(around.arc_held || (around.arranging && !around.picker)) {
                let context = if around.at_head {
                    Context::Headset
                } else if around.picker {
                    Context::Picker
                } else if around.on_window {
                    Context::Windows
                } else if around.sketch && around.selecting {
                    Context::Relations
                } else if around.sketch {
                    Context::Laser
                } else if around.on_sketch {
                    Context::Sketches
                } else {
                    self.last
                };
                self.fill(app, context);
                app.services.vr_context.shown = true;
                (self.taken, asked.tick) = (true, true);
            }
        }
        if !hand.menu {
            self.taken = false;
        }
        if self.taken {
            hand.menu = false;
        }
        if app.services.vr_context.shown {
            // The stick is the menu's while a ray is on its window; off it, it is at rest to the
            // menu and what it ever is to everything else.
            let stick = if around.on_options { std::mem::replace(&mut hand.stick, [0.0; 2]) } else { [0.0; 2] };
            // Another context picked in the menu.
            if let Some(context) = app.services.vr_context.chosen.take().as_deref().and_then(Context::of) {
                self.fill(app, context);
            }
            asked.tick |= app.services.vr_context.step(stick, dt);
            if std::mem::take(&mut app.services.vr_context.edited) {
                for row in &app.services.vr_context.rows {
                    // What a row is unchanged is not set: its constant stands.
                    tune::set(&row.key, (row.value != row.default).then_some(row.value));
                }
                self.unwritten = Some(now);
            }
        }
        // Written once what was changed has rested a moment, and as the menu goes away.
        if self.unwritten.is_some_and(|at| now - at >= WRITE_AFTER || !app.services.vr_context.shown) {
            self.unwritten = None;
            asked.write = true;
        }
        (hands, asked)
    }

    /// The menu's rows for `context`, each as its number is now.
    fn fill(&mut self, app: &mut SolveApp, context: Context) {
        self.last = context;
        let menu = &mut app.services.vr_context;
        menu.contexts = Context::ALL.into_iter().map(|c| (c.key().to_string(), solidcraft_ui_text::tr(c.label()).to_string())).collect();
        menu.context = context.key().to_string();
        menu.page = false;
        menu.rows = entries(context)
            .into_iter()
            .map(|e| Row {
                key: e.name.to_string(),
                label: solidcraft_ui_text::tr(e.label).to_string(),
                kind: e.kind,
                value: tune::get(e.name, e.default),
                default: e.default,
            })
            .collect();
        (menu.focus, menu.edited, menu.chosen) = (0, false, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every row names a number by a module of one of the two crates that read them, once, and
    /// a number row's own value is in its range.
    #[test]
    fn every_row_names_a_tuned_number_once_and_starts_in_its_range() {
        for context in Context::ALL {
            assert_eq!(Context::of(context.key()), Some(context));
            let rows = entries(context);
            assert!(!rows.is_empty());
            for (i, row) in rows.iter().enumerate() {
                assert!(row.name.starts_with("solidcraft_vr::") || row.name.starts_with("solidcraft_vr_ui::"), "{}", row.name);
                assert!(rows.iter().skip(i + 1).all(|other| other.name != row.name), "twice: {}", row.name);
                match row.kind {
                    Kind::Number { min, max, step } => assert!(min < max && step > 0.0 && (min..=max).contains(&row.default), "{}", row.name),
                    Kind::Toggle => assert!(row.default == 0.0 || row.default == 1.0, "{}", row.name),
                    Kind::Colour => {}
                    Kind::Choice { labels } => assert!(row.default >= 0.0 && (row.default as usize) < labels.len(), "{}", row.name),
                }
            }
        }
    }
}
