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
use solidcraft_vr::{tool_picker, tune};
use solidcraft_xr::input::{Hand, HandInput};

use super::{control_mode, controllers, laser_tip, quick_tools, sketch_draw, sketch_edit, switches, window_frame};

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
}

impl Context {
    const ALL: [Context; 5] = [Context::Picker, Context::Windows, Context::Laser, Context::Sketches, Context::Relations];

    /// What the menu knows it by.
    fn key(self) -> &'static str {
        match self {
            Context::Picker => "picker",
            Context::Windows => "windows",
            Context::Laser => "laser",
            Context::Sketches => "sketches",
            Context::Relations => "relations",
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
            Entry { name: "solidcraft_vr_ui::laser_tip::LASER_NAME", label: "vr.context_name", default: laser_tip::LASER_NAME, kind: Kind::Toggle },
            Entry { name: "solidcraft_vr_ui::laser_tip::LASER_NAME_SIZE", label: "vr.context_name_size", default: laser_tip::LASER_NAME_SIZE, kind: number(1.0, 20.0, 0.25) },
            Entry {
                name: "solidcraft_vr_ui::laser_tip::LASER_NAME_TILT_DEGREES",
                label: "vr.context_name_tilt",
                default: laser_tip::LASER_NAME_TILT_DEGREES,
                kind: number(0.0, 90.0, 1.0),
            },
            Entry { name: "solidcraft_vr_ui::laser_tip::LASER_NAME_GAP", label: "vr.context_name_gap", default: laser_tip::LASER_NAME_GAP, kind: number(0.0, 20.0, 0.25) },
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
                name: "solidcraft_vr_ui::sketch_edit::POINT_DOT_SCALE",
                label: "vr.context_point_dot",
                default: sketch_edit::POINT_DOT_SCALE,
                kind: number(0.1, 2.0, 0.05),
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
    }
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
                let context = if around.picker {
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
