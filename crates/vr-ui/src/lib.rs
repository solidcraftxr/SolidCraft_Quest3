//! VR (#2172, docs/vr.md): the design as a thing in the room, held, turned and scaled with the
//! controllers. Asked for with `--vr`, `SOLIDCRAFT_VR=1` or Preferences › XR ([`wanted`]),
//! because the runtime creates the Vulkan device the window then draws with. Off, none of it runs.
//!
//! The window on the desktop goes on as ever, so whoever sits at it sees and drives the same
//! design.
//!
//! How a frame is put together: the model is drawn for each eye from the scenes the window's
//! design view uploaded this frame (`Renderer::draw_second_view`), over a backdrop and a floor
//! fixed in the room, and the controllers' marks over that, and the signs naming what their rays
//! point at. The pictures go to the runtime as the room's layer.
//!
//! Few inputs, so that a controller with one button and a tracked hand work too: Select (the
//! trigger, a face button, a pinch) and Grab (the grip, a closed hand). Each controller's ray stops
//! at the part it points at: the part lights up in the design (on the desktop too) and a sign
//! names it. Select selects it as it is pressed (or clears the selection, pointing at nothing).
//! The stick, where there is one, can undo and redo, and say so beside it.
//!
//! While a tool runs, a dialog takes picks or a sketch is open, the ray of the hand that last
//! selected in the design is the design view's pointer instead (`vr_point`): it stops on the
//! face, edge, point or plane it is over, which lights up as under the mouse, and Select clicks
//! there as the mouse does in the window. A drawing tool's next shape is drawn in the room.
//!
//! A running tool's values stand on the model as handles (`handles`): an arrow for a length, an
//! outline for an angle. A hand takes one with its ray and Select, or its grab ball and Grab, and
//! pulls the value with it; the other hand's stick and grip set how far and whether it snaps.
//!
//! Holding the tool arc's button (the right A) stands the ribbon tab's tools in a row in front of
//! the hand (`solidcraft_vr::tool_arc`, fed by `vr_tools::arc_tools`, the tools window's own
//! filter); letting go starts the one under the hand, as its button in the tools window does. The
//! left menu button pressed while it is open pins it to be arranged, and pressed again keeps the
//! layout for the tab in the preferences (`arc_menu`).
//!
//! A press of the left menu button shows the design's Browser as a menu at the left hand
//! (`browser_menu`): its groups in a column, the lit group's items in a list beside it as the hand
//! moves right, then the lit item's buttons in its row, each sliding against the hand as the tool
//! arc's row does; the left X accepts, the right B (or the hand moved left past the groups)
//! closes it, and the left controller's shell is see-through meanwhile.
//!
//! The desktop app's VR view (`--vr`) and the standalone headset app (`apps/solidcraft-headset`)
//! both run it, so what the controllers do is written once: a change here is in both. The crate
//! is empty where the xr crate has no OpenXR session (macOS, the browser).
#![cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
// The control channel's state is one `json!` of some forty entries (`remote.rs`, `Vr::state`).
#![recursion_limit = "256"]

mod arc_blur;
mod arc_icons;
mod arc_mic;
mod arc_workings;
mod belt;
mod browser_menu;
mod confirm;
mod context_menu;
mod control_layout;
mod control_mode;
mod controllers;
mod display;
mod gpu_time;
mod gaze;
mod grab_sphere;
mod handles;
mod inputs;
mod kind_sign;
mod labels;
mod laser_tip;
mod model_depth;
mod number_scrub;
mod options;
mod origin_widget;
mod panel;
mod pictures;
mod pull_off;
mod quick_tools;
mod relation_popup;
mod relation_row;
mod remote;
mod round;
mod select;
mod sign;
mod sketch_draw;
mod sketch_edit;
mod sketch_pick;
mod sphere_veil;
mod spoken_sizes;
mod switches;
mod tool_call;
mod tool_card;
mod trigger_call;
mod tune;
mod window_frame;

pub use switches::hidden_paint_always;

pub use arc_icons::{Files as IconFiles, MAX_FILE as MAX_ICON_FILE};
pub use belt::{design_folders, open_designs_from, open_pictures_from, picture_folders};
pub use controllers::keep_models_in as keep_controller_models_in;
pub use gpu_time::GpuFrame;
pub use remote::{Facing, Hold, ScriptedPose, Space, UNTRACKED_HEAD, VirtualHand};
pub use tune::read_from as tune_from;

use egui_wgpu::{self, wgpu};
use solidcraft_engine::Sel;
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::stereo::Source;
use solidcraft_ui_egui::vr_arc_contexts::{ArcContext, ArcHover};
use solidcraft_ui_egui::vr_pick::{self, Part};
use solidcraft_ui_egui::vr_point;
use solidcraft_ui_egui::vr_settings::{self as settings, Input, VrSettings};
use solidcraft_viewport_gpu::view::{MAX_SECTION_PLANES, Renderer, ViewTarget};
use solidcraft_vr::controller_fit::{Controller, Fit};
use solidcraft_vr::flick::{Direction, Flick};
use solidcraft_vr::grab::WorldGrab;
use solidcraft_vr::marks::{self, Style, Vertex};
use solidcraft_vr::room::{self, Transform};
use solidcraft_vr::section::{self, Plane};
use solidcraft_vr::tool_arc::{self, ToolArc};
use solidcraft_vr::tool_picker;
use solidcraft_xr::input::{Button, Hand, HandInput, Pulse};
use solidcraft_xr::view::{self, Eye, Pose};
use std::collections::HashMap;

/// Connect to the VR runtime, open the session with the controllers, and change `options` so
/// that the window opens on the device the runtime made: the same features and limits the window
/// would have asked of its own device, on Vulkan. On an error `options` is as it was.
pub fn open(options: &mut egui_wgpu::WgpuConfiguration) -> Result<Vr, solidcraft_xr::Error> {
    let egui_wgpu::WgpuSetup::CreateNew(setup) = &options.wgpu_setup else {
        return Err(solidcraft_xr::Error::Unsupported("the window already has a graphics device".into()));
    };
    let describe = setup.device_descriptor.clone();
    let (vr, gpu) = open_with(&|adapter| describe(adapter))?;
    options.wgpu_setup = egui_wgpu::WgpuSetup::Existing(egui_wgpu::WgpuSetupExisting {
        instance: gpu.instance,
        adapter: gpu.adapter,
        device: gpu.device,
        queue: gpu.queue,
    });
    // The headset's frames set the pace; waiting for the monitor's too would halve it.
    options.surface.present_mode = wgpu::PresentMode::AutoNoVsync;
    Ok(vr)
}

/// The device a host without eframe (the headset app) opens on the headset's adapter: the
/// adapter's own limits, and of the features the 3D view uses those the adapter has (a float
/// depth buffer with a stencil, indirect draws that start at an instance, timestamp queries), as
/// the desktop asks for them on top of egui-wgpu's own descriptor.
///
/// Not the indirect draws on a Qualcomm (Adreno) GPU, the Quest's: there the instanced meshes
/// drawn by `multi_draw_indexed_indirect` and the instanced edges drawn by `multi_draw_indirect`
/// (`viewport-gpu`'s `indirect` and `edges`) came out wrong, every copy of a patterned body
/// missing and a scatter of dots where its edges should be, in the window's view and the eyes
/// alike, while the same scene draws whole on a desktop GPU (D3D12 and Vulkan). Without the
/// feature the renderer draws each instanced mesh with its own direct draw, and their edges with
/// the bodies' lines.
pub fn headset_device(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    let info = adapter.get_info();
    let mut features = headset_features(adapter.features());
    if info.vendor == QUALCOMM {
        features.remove(solidcraft_viewport_gpu::INDIRECT_DRAWS);
        log::info!("VR: indirect draws left off on {} (instanced copies are drawn one mesh at a time)", info.name.trim());
    }
    wgpu::DeviceDescriptor { label: Some("sc_headset"), required_features: features, required_limits: adapter.limits(), ..Default::default() }
}

/// Qualcomm's PCI vendor id, as wgpu reports an Adreno GPU's.
const QUALCOMM: u32 = 0x5143;

/// Of the features `offered`, those [`headset_device`] asks for.
fn headset_features(offered: wgpu::Features) -> wgpu::Features {
    offered
        & (wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
            | solidcraft_viewport_gpu::FLOAT_DEPTH_STENCIL
            | solidcraft_viewport_gpu::INDIRECT_DRAWS
            | wgpu::Features::TIMESTAMP_QUERY)
}

/// Connect to the VR runtime and open the session with the controllers, on a device opened
/// with what `describe` asks of the headset's adapter; the host draws with the device returned.
/// For a host without eframe's window (the standalone headset app), which makes its own render
/// state from it; [`open`] is this for the desktop's window.
pub fn open_with(describe: &dyn Fn(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static>) -> Result<(Vr, solidcraft_xr::Gpu), solidcraft_xr::Error> {
    let runtime = solidcraft_xr::Runtime::connect()?;
    let (name, headset) = (runtime.name.clone(), runtime.headset.clone());
    let (mut session, gpu) = runtime.open(describe)?;
    // Without controllers the model is still shown; the log says why they are missing.
    if let Err(e) = session.attach_controls() {
        log::warn!("VR: no controllers: {e}");
        solidcraft_engine::note!("SolidCraft VR: no controllers: {e}");
    }
    // Whether the real room can be shown: SteamVR offers it to PC apps only in newer betas.
    let passthrough = session.set_passthrough(false);
    solidcraft_engine::note!("SolidCraft VR: the real room (passthrough) is {}offered by the VR software", if passthrough { "" } else { "not " });
    Ok((Vr { session: Some(session), runtime: name, headset, runtime_device: true, ..Vr::blank(Status::Waiting) }, gpu))
}

/// VR for one run.
pub struct Vr {
    /// The session, until it ends. Dropped before the window's device (`App` goes first).
    session: Option<solidcraft_xr::Session>,
    /// What draws the session's pictures, made once the viewport's pipelines are in use.
    gpu: Option<Gpu>,
    runtime: String,
    headset: String,
    status: Status,
    /// Frames were shown in the headset at some point of this run.
    ran: bool,
    /// The host draws on the device the VR runtime made for the session ([`open_with`]), also
    /// once the session has ended.
    runtime_device: bool,
    /// The status last put in Preferences and on the status line, and the language it was put
    /// in (Preferences shows it again in another one when the language changes).
    told: Option<(Status, String)>,
    /// The last design view the window drew: the headset goes on showing it while the window is
    /// hidden (minimized, covered), when the window draws no UI.
    source: Option<Source>,
    /// "Put back" asked for the model to be put back: kept until it can be (a frame with a
    /// design view and a tracked head).
    put_back: bool,
    /// Where the model is in the room: `None` until there is a model and a tracked head to place
    /// it in front of.
    transform: Option<Transform>,
    grab: WorldGrab,
    /// Each hand's actions ([`GRAB`], [`SELECT`], [`PUT_BACK`], [`SECTION`], [`UNDO`], [`REDO`],
    /// [`TOOL_ARC`], [`CONFIRM`], [`BACK`]), as the settings bind them to the controller's
    /// inputs, left first.
    buttons: [[Button; ACTIONS]; 2],
    /// The OK a hand asked for with Confirm, until the dialog answers it (`confirm`).
    confirm: confirm::Watch,
    /// Watches the head for a jump (its tracking settling just after the start) until the user
    /// touches anything: the belt and the model are then put in front again (`head_jump`).
    head_watch: solidcraft_vr::head_jump::HeadWatch,
    belt: belt::Belt,
    /// The Browser menu at the left hand, which the left menu button shows and hides
    /// (`browser_menu`).
    browser_menu: browser_menu::BrowserMenu,
    /// The watch on live tuning's file (`tune`).
    tune: tune::Poll,
    /// The context menu the left menu button shows (`context_menu`).
    context_menu: context_menu::ContextMenu,
    /// Where the belt stood last frame (`None` while it is not shown), for `vr.state`.
    belt_seen: Option<belt::Layout>,
    /// The Browser's window on the belt, made when it first opens.
    panel: Option<panel::Panel>,
    /// Where each hand's ray is on the Browser's window (across and down it, 0 to 1) and how far
    /// along the ray, left first.
    window_hover: [Option<([f64; 2], f64)>; 2],
    /// Each hand's Select was pressed on the window and is not let go yet.
    window_pressed: [bool; 2],
    /// The Options window, standing in the room while the belt's Options has it open.
    options: options::Options,
    /// The Browser's window's controls and size ([`window_frame`]).
    browser_frame: window_frame::Frame,
    /// What waited for an answer in the tools window last frame: one coming turns the window to
    /// the tools ([`Asked::turn`]).
    asked: Asked,
    /// The scale was shown last at this time (seconds, [`Vr::clock`]): it fades after.
    scaled_at: Option<f64>,
    /// The frame's time last frame (seconds, [`Vr::clock`]): how far the stick moves a held model.
    last_frame: f64,
    /// The model was at real size last frame (a tick is felt when a grab snaps it there).
    real_size: bool,
    /// The design the model was placed for (`Session::uid`): another one opened or switched to is
    /// put in front again.
    design: Option<u64>,
    /// The design last frame showed (`Session::uid`): the section, the Browser menu and the tool
    /// arc close when it changes. Not [`Vr::design`], which an empty design never moves on.
    shown_design: Option<u64>,
    pointer: Pointer,
    /// The ray as the design view's pointer, while a tool, a dialog's picks or an open sketch want
    /// one (`vr_point`).
    design_pointer: DesignPointer,
    /// Selecting corners, edges and faces with nothing open: what the design's pointer is over,
    /// its sign and the corners' dots (`select`).
    selecting: select::Selecting,
    /// The tool arc, while its button holds it open or it is closing.
    arc: Option<ArcOpen>,
    /// The command last taken from the tool arc: the arc opens on it next time, when no tool is
    /// open.
    arc_last: Option<String>,
    /// A tool called by its name while the arc is held open (`tool_call`), and the card of the
    /// one last called while it stands (`tool_card`).
    tool_call: tool_call::ToolCall,
    /// The right trigger's press on the model outside a sketch, watched for the full pull that
    /// listens for a tool's name (`trigger_call`).
    trigger_call: trigger_call::TriggerCall,
    tool_card: Option<tool_card::Card>,
    /// What was under the hand as the arc was let go with something said to it: taken after all
    /// where the words name no tool.
    arc_left: Option<Left>,
    /// What stands over the work of what is said aloud ([`VoiceLine`]).
    voice_line: Option<VoiceLine>,
    /// Where the arc's microphone stands (`arc_mic`) while the hand is on it, and after it is let go
    /// there while the last words are waited for: the words stand under it.
    mic_stood: Option<[f64; 3]>,
    /// The kind of work of the tool the hand is on in the arc, as a sign beside it (`kind_sign`).
    kind_sign: kind_sign::KindSign,
    /// The active tool's icon on the front of the right controller ([`ToolInHand`]).
    tool_in_hand: ToolInHand,
    /// Each hand's ray as the laser pointer's settings made it this frame ([`adjust_aims`]);
    /// `None` where none was applied (a scripted or tracked hand).
    pointer_adjust: [Option<PointerSet>; 2],
    /// The sketch's tool ring's settings this frame, for `vr.state`: spread (degrees), radius
    /// (millimetres), longitude and latitude (degrees), dot gap (millimetres), out-of-focus
    /// opacity (percent), scale; and how far it is in focus (0 to 1) while it is shown.
    ring_settings: [f32; 7],
    ring_focus: Option<f64>,
    /// Each hand's stick: left undoes, right redoes.
    flicks: [Flick; 2],
    /// The control mode's swap of each trigger with its lower face button (`control_mode`).
    control_mode: control_mode::ControlMode,
    /// The right B as a tap or a hold (`control_mode::BackHold`): held, it deletes what is
    /// selected, or in a sketch with nothing selected is the left Y.
    back_hold: control_mode::BackHold,
    /// A Delete the right B held asked for outside a sketch, until the design answers it
    /// ([`HandDelete`]).
    hand_delete: Option<HandDelete>,
    /// The right B holds Trim (`SketchDraw::hold_trim`): it went down in a sketch with the left
    /// grip held and the Select tool in hand, and is no B to anything else until let go. And the
    /// right B as the frame before had it.
    trim_hold: bool,
    trim_b_was: bool,
    /// The triggers and X in an open sketch in mode B (`control_mode::SketchKeys`).
    sketch_keys: control_mode::SketchKeys,
    /// The right A held in a sketch opens the microphone (`control_mode::MicHold`), and whether
    /// it holds it open now.
    mic_hold: control_mode::MicHold,
    mic_open: bool,
    /// The value of the running tool A went down on (a handle on the model, a number of its
    /// window): what is said while it is held is for that. And that tool: with it, the hold ends.
    value_held: Option<spoken_sizes::Aim>,
    value_tool: Option<&'static str>,
    /// The hold has the microphone listen now: all through it, or with the microphone among
    /// the relations on the sketch only while that is the one lit (`relation_row`).
    mic_listens: bool,
    /// The left Y as it was last frame, and whether its press holds the Dimension tool (an open
    /// sketch in control mode A, `sketch_edit`): it is then no Accept.
    y_was: bool,
    y_dimension: bool,
    /// The right trigger held still on a curve or a dimension of the open sketch has the
    /// microphone open for its size (`sketch_edit::QUICK_SPEAK`).
    size_hold: bool,
    /// The pointer resting on a dimension's value has the microphone open
    /// (`sketch_edit::SPEAK_POINTED_AFTER`), and when a voice was last heard there (or it opened).
    pointed_speak: bool,
    pointed_heard: f64,
    /// The left trigger as the controller gives it (0 to 1), and whether it is pulled far enough
    /// for the grid ([`SNAP_GRID_PULL`]): in an open sketch in mode A, held short of that it
    /// frees what is drawn or dragged of every snap, and past it the grid's steps snap it.
    left_pull: f32,
    grid_pull: bool,
    /// Sizes said aloud, going into the shape being drawn (`spoken_sizes`).
    spoken: spoken_sizes::SpokenSizes,
    /// While the microphone is open, its level as the belt's resting circle shows it
    /// (`belt_boards`), and how far that circle has turned into the microphone (0 to 1).
    mic: Option<f64>,
    mic_turned: f64,
    /// The favourite tools: the right thumb's slides and the right stick's clicks (`quick_tools`).
    quick: quick_tools::QuickTools,
    /// Control mode B: the trigger (the right A there) as the frame before had it, and where the
    /// right hand aimed as it went down on a finished sketch (the hold that edits it is given up
    /// once the hand has moved on: a pull or a drawing).
    sketch_hold_was: bool,
    sketch_hold_from: Option<Pose>,
    /// Control mode A: the right trigger was pulled all the way the frame before
    /// (`sketch_draw::enter_full`): its going there on a finished sketch opens the sketch.
    sketch_full_was: bool,
    /// Control mode A: how long the right trigger has been held since its press on a finished
    /// sketch (seconds), the press neither a pull nor a drawing yet: held
    /// [`SKETCH_EDIT_TRIGGER_SECONDS`] so, it opens the sketch as the full pull does.
    sketch_trigger_hold: Option<f64>,
    /// Control mode A: where the right hand aimed as its trigger went down, and whether it has
    /// gone further from there since than a press that opens a sketch may
    /// ([`SKETCH_ENTER_STILL_DEGREES`], [`SKETCH_ENTER_STILL_METRES`]): for good, until let go.
    sketch_press_from: Option<Pose>,
    sketch_press_moved: bool,
    /// The list of the finished sketches under the right laser, while it shows (`sketch_pick`);
    /// and the right trigger is that pull's (the one that opened the list or a sketch) until it
    /// is let go: the rest of the frame reads it let go.
    sketch_pick: Option<sketch_pick::SketchPick>,
    sketch_pick_holds: bool,
    /// The relation list at the right laser, while it shows (`relation_popup`).
    relation_popup: Option<relation_popup::Popup>,
    /// The relations lying on the sketch while the right A is held (`relation_row`).
    relation_row: Option<relation_row::Row>,
    /// Until when (the frame's time) a relation named in the words is still applied once the
    /// right A is let go: what was said last is read after the microphone has closed.
    said_until: f64,
    /// A number changed by moving the hand (`number_scrub`).
    scrub: number_scrub::NumberScrub,
    /// The running tool's handles on the model: its values pulled by hand (`handles`).
    handles: handles::Handles,
    /// The Fillet an edge or a corner pulled round started, and the left X that turns it into a
    /// Chamfer while the grip pulls (`round`).
    round: round::Round,
    /// The measurements standing at what they measure, between frames (`labels`).
    labels: labels::Labels,
    /// The two lines of a dragged sketch point's readout as last written, and when: painted
    /// again at most every `labels::EVERY`.
    drag_words: [Option<(String, f64)>; 2],
    /// Drawing a sketch with the right trigger, the left hand cycling the tool, snapping and
    /// fine-tuning (`sketch_draw`).
    sketch_draw: sketch_draw::SketchDraw,
    /// The controllers' own models (by their asset's id), as the VR software handed them out.
    models: controllers::Models,
    /// Reads the models the VR software hands out, beside the frame.
    model_reader: controllers::Reader,
    /// Reads the tool arc's 3D icons beside the frame, once a host hands over their files
    /// ([`Vr::load_icon_models`]).
    icon_reader: arc_icons::Reader,
    /// The tool arc's 3D icons, once read: sent to the GPU a slice a frame, then shown.
    icons: Option<std::sync::Arc<arc_icons::Loaded>>,
    /// The joints' marks, kept while the design and what is drawn of it stay the same.
    joint_marks: vr_pick::JointMarks,
    /// Which joint each joint's sign slot shows.
    joint_slots: JointSlots,
    /// The theme's generation, for the signs and the Browser's window.
    theme: sign::ThemeWatch,
    section: Section,
    /// The plane of the design's section the held one is put in place of when placed (its id);
    /// none: it is placed as one more.
    section_moves: Option<u64>,
    /// When the session began: the presses' clock.
    clock: std::time::Instant,
    /// Where the last frame spent its time.
    times: FrameTimes,
    /// How opaque each hand's controller shell is (1: solid), left first: it fades to glass
    /// while the hand holds the model, and back when it lets go.
    shells: [f32; 2],
    /// Both controllers' tint by mode (its colour, linear, and how strong, eased): green in a
    /// sketch, blue while a feature's dialog is open.
    tint: ([f32; 3], f32),
    /// How far the grab sphere has taken the sketch's green (0 to 1, eased as `tint` is).
    sphere_tint: f64,
    /// The model gliding to a standard view (`view_snap`), and the right stick's state for them:
    /// back near its middle since its last push (a push counts again), and its click (when it
    /// went down, and whether its hold already turned the model to the back).
    view_glide: Option<solidcraft_vr::view_snap::Glide>,
    view_idle: bool,
    view_armed: bool,
    view_click: Option<(f64, bool)>,
    /// The standard view's name under the model: its words, the model's middle where the view
    /// puts it (the room), its bounding sphere's radius there (metres), and when it was asked for.
    view_label: Option<(String, [f64; 3], f64, f64)>,
    /// The standard views' centre (the room): where the last one put the model's middle, kept for
    /// the next while the head stays within the threshold of where it would put it. Dropped when a
    /// hand moves the model, on Put Back or another design. And where a view would put it now.
    view_anchor: Option<[f64; 3]>,
    view_candidate: Option<[f64; 3]>,
    /// How far each of the Origin widget's planes is lit as hovered (0 to 1, eased;
    /// `origin_widget::NAMES` order).
    origin_hover: [f64; 3],
    /// The Origin widget's planes: whether they are open (the laser on its centre, or on it since
    /// a little while), how far (0 to 1, eased), when the laser was last on the widget (seconds),
    /// and how far its dashed outlines show (0 to 1, eased) and whether it was near.
    origin_opened: bool,
    origin_open: [f64; 3],
    origin_seen: f64,
    /// The widget's plane selected outside a sketch (`origin_widget::NAMES` order), whether the
    /// other two were opened again by a click at the centre, whether the cursor snaps to the
    /// origin on it, the right trigger as last read, and whether its press went down at the
    /// centre with the plane selected.
    origin_selected: Option<usize>,
    /// Each plane's name (`origin_widget::NAMES` order): which way is its up
    /// (`origin_widget::up_scores`' order), the next one while it changes, and how much of it
    /// shows (fading out and in again as it changes).
    origin_up: [usize; 3],
    origin_up_next: [Option<usize>; 3],
    origin_up_fade: [f64; 3],
    origin_reopened: bool,
    /// The right laser stopped last frame on the selected plane beyond its square (the plane goes
    /// on past it): a press there is the widget's too.
    origin_plane_on: bool,
    /// How much of the tool's figure at the right laser's end shows (0 to 1): it goes away while
    /// a shape is drawn (`laser_tip::fade`).
    tip_shows: f64,
    /// The tool the right stick or a slide to a favourite just put in hand: its name, and when
    /// (the frame's time). It lies on the sketch at the right laser's point for a moment
    /// ([`SURFACE_NAME`]).
    tool_named: Option<(String, f64)>,
    /// The right trigger as the controller gives it (0 to 1), before the control mode reads it
    /// as pressed or not: a full pull of it opens the microphone (`spoken_sizes`).
    trigger_pull: f32,
    origin_snap: bool,
    origin_trigger: bool,
    origin_centre_press: bool,
    /// The right laser was on the widget's centre last frame (its tick as it comes on).
    origin_on_centre: bool,
    origin_detail: f64,
    origin_near: bool,
    /// The simulated eye-tracking pointer's true gaze this frame, while it is on (`gaze`): the
    /// right hand's aim is the gaze then.
    gaze: Option<Pose>,
    /// The right controller's own aim this frame (the gaze may stand in for it): where the tool
    /// arc opens.
    controller_aim: Option<Pose>,
    /// The left stick held out after it undid (or redid, `true`): when it did last, and whether it
    /// has repeated yet (for [`STICK_UNDO_REPEAT_DELAY`]).
    undo_held: Option<(bool, f64, bool)>,
    /// The right grip pressed with the ray on a face of the model: that face's feature, whether
    /// the trigger was pressed since (only a press after the grip counts), and how long it has
    /// been held (seconds).
    face_edit: Option<(u64, bool, f64)>,
    /// The feature this lit as hovered while armed (`ViewportState::hover_feature`).
    face_lit: Option<u64>,
    /// The finished sketch the right ray is on with nothing open, and whether on its curves (then
    /// lit whole, `sketch_lit`); in control mode B, the trigger there held on it since its press
    /// (seconds), toward editing it ([`SKETCH_EDIT_HOLD_SECONDS_B`]).
    sketch_hovered: Option<(u64, bool)>,
    sketch_lit: Option<u64>,
    sketch_hold: Option<(u64, f64)>,
    /// Select other: where the right laser has rested since when (its way in the room), the ring
    /// while it shows, and whether it lit a body (`ViewportState::hover_bodies`).
    pick_dwell: Option<([f64; 3], f64)>,
    pick_ring: Option<PickRing>,
    pick_lit_body: bool,
    /// The finished sketch the grab sphere is on a line or point of (lit whole), and the right
    /// grip pressed there selecting it (its press taken until let go).
    sketch_sphere: Option<u64>,
    sketch_grip: bool,
    /// The question about a design's unsaved changes as it closes (`SaveQuestion`); its buttons
    /// as last read (each press read against them), held its own until let go after it; the
    /// sticks' sideways step as last read; the left X as last read; and a save it asked for,
    /// waited for before closing: the design's place and session, the status line as it was,
    /// the name it is saved as and when it began (seconds).
    save_question: Option<SaveQuestion>,
    question_down: [[bool; ACTIONS]; 2],
    question_latch: bool,
    question_way: i8,
    question_x_was: bool,
    save_wait: Option<(usize, u64, Option<(String, f64, bool)>, String, f64, bool)>,
    /// A file the file window chose to save, other than the design's own save (which `save_wait`
    /// watches): watched until it is written, to say so (`FileWait`).
    file_wait: Option<FileWait>,
    /// The belt's group button a ray rests on (the group, since when, the ray's way then), whether
    /// the list open was opened so, and when a ray was last on it or its button.
    belt_dwell: Option<(usize, f64, [f64; 3])>,
    belt_dwell_opened: bool,
    belt_list_seen: f64,
    /// The hands' recent poses, for a release to commit where the hand was (`Rollback`).
    rollback: Rollback,
    /// The left X as last read, its press ending the left hand's pull of a handle.
    commit_x_was: bool,
    /// Where each hand's ray stopped on the model last frame (the room) and the surface's normal
    /// there (the room, when known): where a grip going down takes hold.
    model_hits: [Option<([f64; 3], Option<[f64; 3]>)>; 2],
    /// Each hand's grip holding the model, gone down with its ray on it: the point the ray was on
    /// and the normal there (the design's units and directions), which the ray's end keeps while
    /// the grip holds, moving with the model.
    grip_holds: [Option<([f64; 3], Option<[f64; 3]>)>; 2],
    /// Which way each cursor's ring lies (its plane's normal in the room, toward the head),
    /// eased toward the surface's under it (`CURSOR_RING_TURN_SECONDS`).
    ring_normals: [Option<[f64; 3]>; 2],
    /// A Finish Sketch left computing beside the frames, and the status line as it was before
    /// it: what it says if it is refused is said at the right hand.
    finish_watch: Option<Option<(String, f64, bool)>>,
    /// The controllers scripted from outside (`vr.hands`), read in place of the real ones while
    /// a script holds (`remote`).
    virtual_hands: remote::VirtualHands,
    /// The "pull the headset off" gesture, which shows or hides the real room (`pull_off`).
    pull_off: pull_off::Gesture,
    /// The grab sphere on the right controller: what of the design it is on (`grab_sphere`).
    grab_sphere: grab_sphere::GrabSphere,
    /// The model's outline on the design's reference pictures, for the reference view.
    pictures: pictures::Pictures,
    /// Editing and dimensioning the open sketch with the grab sphere and the right grip
    /// (`sketch_edit`).
    sketch_edit: sketch_edit::SketchEdit,
    /// The snapping's centre: the nominal step a snapped value keeps to, in powers of ten from
    /// the normal one (1 mm, 1°), which the modifier hand's stick moves left and right; the level
    /// that stick holds now (forward ten times the centre, back a tenth); and when the centre last
    /// moved (seconds), for its number over the stick.
    snap_centre: i32,
    snap_level: solidcraft_vr::scrub::Level,
    snap_moved: f64,
    /// The render resolution, the display rate and the frame-rate counter (`display`).
    display: display::Display,
    /// The tool arc's workings' numbers, while they are shown (`arc_workings`).
    arc_readout: arc_workings::Readout,
    /// Each hand's controller as the user moved it this frame (Preferences › XR › VR ›
    /// Controllers), left first, for `vr.state`.
    fits: [Fit; 2],
    /// The model is blurred round the tool arc (`arc_blur`; Preferences › XR › VR › Tool arc), as
    /// this frame read the setting, for `vr.state`.
    arc_blur: bool,
    /// How strongly the blur round the tool arc shows (0 to 1): eased toward 1 while the model
    /// comes near the arc's cards (`arc_blur::reaches`), toward 0 while it is clear of them; 0
    /// draws nothing extra.
    arc_fade: f32,
    /// The live switches of the drawing as the last frame read them (`switches`), for `vr.state`.
    switches: switches::Switches,
    /// The runtime asked the last frame to be drawn (`shouldRender`): with the session running it
    /// can still say no, while it shows something of its own (the boundary, finding the room, its
    /// menu), and then no eye is drawn.
    drawing: bool,
    /// The tool arc's blur was asked for last frame, and how many cards it went by (`arc_blur`),
    /// for `vr.state`.
    arc_near: bool,
    arc_cards: usize,
    /// The narrower field of view simulated last frame (`Scene::narrow_fov`) and each eye's
    /// window in its picture (x, y, width, height in pixels: [`fov_window`]), for `vr.state`.
    narrow_fov: Option<NarrowFov>,
}

/// A narrower field of view's angles across and up and down (degrees; `None`: no limit) and each
/// eye's window in its picture (x, y, width, height; `None`: that eye not drawn).
type NarrowFov = ((f64, Option<f64>), [Option<[u32; 4]>; 2]);

/// A Delete of the selection asked for with the right B held, outside a sketch: the design's own
/// Delete (`delete::delete_selection`, as the Delete key), which works out off the window's
/// thread what goes with it and asks first when other features do or would fail.
#[derive(Clone, Debug, PartialEq)]
enum HandDelete {
    /// What it takes with it is being worked out. As it was asked for: the status line (one that
    /// changed to an error by the end is the refusal), how many undo steps there were and how
    /// many things were selected (neither changed by the end: nothing was deleted).
    Checking { status: Option<String>, undo: usize, chosen: usize },
    /// It asks (said at the right hand for as long): the right A deletes, B keeps everything.
    Asks,
}

/// The section plane in the hand (`vr_section`). Placed, it is a plane of the design's own
/// Section Analysis, and the hand holds none.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Section {
    Off,
    /// Held in front of this hand's controller (its index, left first).
    Held(usize),
}

/// Where the last [`Vr::frame`] spent its time, for a host's report of how the frames go. All
/// zero for a frame the headset did not take (no session, not running).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameTimes {
    /// Waiting for the headset's frame (the runtime's pacing: idle, not work).
    pub waited: std::time::Duration,
    /// Drawing the eyes' pictures (recording and submitting them; the GPU's own time is not in it).
    pub drew: std::time::Duration,
    /// Of `drew`, waiting for the runtime to hand out the eyes' pictures (each once the compositor
    /// is done with it): a GPU that falls behind shows here, as time the CPU did not work.
    pub picture_wait: std::time::Duration,
    /// Handing the frame to the runtime.
    pub ended: std::time::Duration,
    /// The GPU's time for a frame drawn a frame or two before (`gpu_time`: the latest read back);
    /// `None` without timestamp queries, with the `GPU_TIMES` switch off, or before one is read.
    pub gpu: Option<GpuFrame>,
}

/// What waited for an answer in the tools window (`vr_tools`) last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Asked {
    /// A dialog the tools window shows was open.
    dialog: bool,
    /// The offer to recover the designs SolidCraft closed before saving waited.
    recovery: bool,
}

impl Asked {
    /// A dialog opening (from the headset's tools, the Browser menu or the desktop) turns the
    /// belt's window to the tools, where its rows, OK and Cancel are; so does the offer to
    /// recover unsaved designs coming (at a start after SolidCraft was closed without saving),
    /// whose card is there. Each turns it once, as it comes: a window turned away stays so.
    fn turn(&mut self, app: &SolveApp, on: &mut belt::Belt) {
        let now = Asked { dialog: solidcraft_ui_egui::vr_tools::dialog_open(app), recovery: solidcraft_ui_egui::vr_tools::recovery_offered(app) };
        if (now.dialog && !self.dialog) || (now.recovery && !self.recovery) {
            on.window = true;
            on.shows = belt::Shows::Tools;
        }
        *self = now;
    }
}

/// The tool arc while a hand holds it open, or while it closes.
struct ArcOpen {
    /// The hand holding it (its index, left first).
    hand: usize,
    arc: ToolArc,
    /// Each command's card as it was when the arc opened: starting one moves the ribbon's tab, so
    /// what the cards show is not read again while the arc is up.
    entries: HashMap<&'static str, solidcraft_ui_egui::vr_tools::ToolEntry>,
    /// The hand has been on another entry than the one the arc opened on: letting go is a pick,
    /// not just a look.
    moved: bool,
    /// The voice's level (0 to 1) while the microphone it opened on listens (`arc_mic`).
    mic: Option<f64>,
    /// How far along this hand's ray the design pointer stopped when the arc opened (metres):
    /// where the drawing cursor is, which the chosen card flies to. `None` when it was not this
    /// hand's (the hand holding the arc is not the design's pointer while it does).
    reach: Option<f64>,
    /// The tab of the tools it shows (`vr_tools::ArcTools::tab`): the one its arranging is kept
    /// for. `None`: it cannot be arranged.
    tab: Option<&'static str>,
    /// Its row is the one arranged in the headset for the tab, not the tab's own.
    custom: bool,
    /// Each hand's menu button was held last frame, left first: a press is one that was not.
    /// Both start held, so a button held as the arc opens presses nothing.
    menu_was: [bool; 2],
    /// The context it opened in (`vr_arc_contexts`: what a hand was on, or the selection), and
    /// what a hand was on, which a tool taken from it selects first. `None`: the tab's arc.
    context: Option<ArcContext>,
    hover: Option<ArcHover>,
    /// While arranged, the tool picker a "+" opened (`tool_picker`), and a tool picked up from it,
    /// carried on the ray to a "+" (the window hidden meanwhile).
    picker: Option<tool_picker::Picker>,
    carry: Option<PickerCarry>,
    /// The presets' entry standing for what the arc shows (`vr_tools::add_presets`): drawn lit.
    preset: Option<&'static str>,
    /// The tool picker's window's controls under it (`window_frame`): the bar that moves it, and
    /// its dots (More, Close). Whether the trigger was held last frame, for its presses; and
    /// whether the press now held began on those controls (theirs until let go, not the
    /// picker's).
    picker_frame: window_frame::Frame,
    picker_trigger: bool,
    picker_frame_press: bool,
    /// The arc's hand's trigger was pressed with its ray on another window (the context menu):
    /// that window's until let go, not the arc's nor the picker's.
    elsewhere_press: bool,
}

/// A tool picked up from the tool picker, carried on the ray of the hand holding the arc to a "+".
struct PickerCarry {
    id: String,
    /// The "+" the ray is on that takes it: where it adds, and its card.
    target: Option<(tool_arc::AddTo, tool_arc::Entry)>,
    /// Where the carried icon stands, and its right, up and out.
    at: [f64; 3],
    axes: [[f64; 3]; 3],
    /// How far along the ray it rides off a "+" (metres).
    reach: f64,
    /// Let go off a "+": how much longer it fades (seconds) before the window is back.
    fading: Option<f64>,
}

impl ArcOpen {
    fn new(hand: usize, arc: ToolArc, entries: Vec<solidcraft_ui_egui::vr_tools::ToolEntry>, reach: Option<f64>) -> ArcOpen {
        ArcOpen {
            hand,
            arc,
            entries: entries.into_iter().map(|e| (e.id, e)).collect(),
            moved: false,
            mic: None,
            reach,
            tab: None,
            custom: false,
            menu_was: [true; 2],
            context: None,
            hover: None,
            picker: None,
            carry: None,
            preset: None,
            picker_frame: window_frame::Frame::default(),
            picker_trigger: true,
            picker_frame_press: false,
            elsewhere_press: false,
        }
    }

    /// Whether the tool picker's window shows (open, no tool carried from it).
    fn window_shown(&self) -> bool {
        self.picker.is_some() && self.carry.is_none()
    }

    /// After the arc's update: whether the hand has left the entry the arc opened on.
    fn follow(&mut self) {
        if self.arc.is_open() && self.arc.hovered() != Some(self.arc.opened_on()) {
            self.moved = true;
        }
    }

    /// Letting go now would be a look, not a pick: a tool was open (or an analysis on) when the
    /// arc opened, and the hand never left the entry it opened on. Starting that again would drop
    /// what the tool holds (a chain of lines, a dialog's inputs) or switch the analysis off.
    fn only_looked(&self) -> bool {
        !self.moved && self.entries.values().any(|e| e.pressed)
    }
}

/// What hand `i` is on in the design as the tool arc opens (`vr_arc_contexts::ArcHover`): with
/// parts asked for (`parts`), the part its ray points at (`pointed`); else for the right hand the
/// corner, edge or face its grab sphere is on, else, for the design's pointer's hand
/// (`design_hand`), what its ray is over.
fn arc_hover(app: &SolveApp, design_hand: usize, pointed: &[Option<Pointed>; 2], parts: bool, i: usize) -> Option<ArcHover> {
    if parts {
        return pointed.get(i)?.as_ref().map(|p| ArcHover::Part(p.part.sel.clone()));
    }
    let sphere = (i == grab_sphere::HAND).then(|| vr_point::touched(app)).flatten();
    let ray = (i == design_hand).then(|| vr_point::over(app)).flatten();
    sphere.or(ray).map(|hit| ArcHover::Element(hit.clone()))
}

/// Whether hand `i` holds the tool arc open (a closing arc holds no hand), its button held or
/// the arc pinned to be arranged.
fn holding_arc(arc: Option<&ArcOpen>, i: usize) -> bool {
    arc.is_some_and(|a| a.hand == i && a.arc.is_open())
}

/// One menu at a time: with the Browser menu shown (`menu_open`), an open tool arc closes with
/// nothing taken (`ToolArc::dismiss`; one being arranged stays, and the Browser menu is not shown
/// then). The hand whose arc closed, to feel it; `None` when nothing closed.
fn one_menu(menu_open: bool, arc: Option<&mut ArcOpen>) -> Option<usize> {
    let open = arc.filter(|_| menu_open)?;
    open.arc.dismiss().then_some(open.hand)
}

/// The hand holding the tool arc open, and whether the arc is pinned to be arranged (then it
/// stays open without its button); `None` while it is closed or closing.
fn arc_held(arc: Option<&ArcOpen>) -> Option<(usize, bool)> {
    arc.filter(|a| a.arc.is_open()).map(|a| (a.hand, a.arc.is_pinned()))
}

/// The menu button of either hand pressed this frame (`hands`, against [`ArcOpen::menu_was`])
/// while the tool arc is open: pins it to be arranged ([`pin_arc`]), or, arranged, keeps its
/// layout and closes it ([`save_arc`]). For each hand whose press did that, what to say at its
/// controller; that press does nothing else (the Browser menu the left one shows stays shut).
fn arc_menu(app: &mut SolveApp, open: &mut ArcOpen, hands: &[HandInput; 2]) -> [Option<String>; 2] {
    let mut said = [None, None];
    for (i, hand) in hands.iter().enumerate() {
        let pressed = hand.menu && !open.menu_was.get(i).copied().unwrap_or(true);
        if let Some(was) = open.menu_was.get_mut(i) {
            *was = hand.menu;
        }
        if !pressed || !open.arc.is_open() {
            continue;
        }
        let words = if open.arc.is_pinned() {
            save_arc(app, open);
            "vr.arc_saved"
        } else if pin_arc(app, open) {
            "vr.arc_arranging"
        } else {
            continue;
        };
        if let Some(slot) = said.get_mut(i) {
            *slot = Some(solidcraft_ui_text::tr(words).to_string());
        }
    }
    said
}

/// The open tool arc pinned to be arranged: its "+"s offer every command its tab offers, and
/// Reset puts back the tab's own layout (`vr_tools::arc_editing`), the cards of those with the
/// rest. Whether it was pinned (not for an arc of no tab, or one not open).
fn pin_arc(app: &SolveApp, open: &mut ArcOpen) -> bool {
    let Some(tab) = open.tab else { return false };
    let mut editing = solidcraft_ui_egui::vr_tools::arc_editing(app, tab, ARC_ROW, tool_arc::MAX_COLUMN);
    // Reset puts the presets' item back with the tab's own tools.
    solidcraft_ui_egui::vr_tools::add_presets(app, tab, &mut editing.stock, &mut editing.entries, tool_arc::MAX_COLUMN);
    let tools = editing.tools.iter().map(|id| id.to_string()).collect();
    let pinned = open.arc.pin(tools, arc_items(&editing.stock), editing.stock_focus);
    if pinned {
        for e in editing.entries {
            open.entries.entry(e.id).or_insert(e);
        }
    }
    pinned
}

/// Arranging the tool arc ends: its layout, where it was changed, kept in the preferences as its
/// tab's (`vr_tools::save_arc_layout`; the tab's own layout keeps none), and the arc closes,
/// taking nothing. There is no cancel: leaving keeps what was done. Whether it was arranged.
fn save_arc(app: &mut SolveApp, open: &mut ArcOpen) -> bool {
    let Some(layout) = open.arc.unpin() else { return false };
    if let (true, Some(tab)) = (layout.changed, open.tab) {
        use solidcraft_ui_egui::vr_tools::is_preset;
        // A saved preset whose card was taken out of the arc (B on it) is dropped: only while
        // the presets' item itself still stands, so taking that out drops none.
        let stands = |id: &str| layout.items.iter().any(|item| item.id == id || item.up.iter().chain(&item.down).any(|other| other == id));
        let was_kept = solidcraft_ui_egui::vr_tools::preset_kept(app, tab);
        if stands(solidcraft_ui_egui::vr_tools::PRESETS) {
            for (id, _) in solidcraft_ui_egui::vr_tools::saved_presets(app) {
                if !stands(id) {
                    solidcraft_ui_egui::vr_tools::delete_preset(app, id);
                }
            }
        }
        // The presets' cards are not the layout's: the item is added again as the arc opens.
        let tools = |list: &[String]| list.iter().filter(|id| !is_preset(id)).cloned().collect();
        let row: Vec<settings::ArcLayoutItem> = layout
            .items
            .iter()
            .filter(|item| !is_preset(&item.id))
            .map(|item| settings::ArcLayoutItem { id: item.id.clone(), up: tools(&item.up), down: tools(&item.down) })
            .collect();
        let home = layout.items.get(layout.focus).map(|item| item.id.clone()).filter(|id| !is_preset(id));
        // The arc arranged was a saved preset's, and its own card was taken out: it stays gone.
        if was_kept == Some(true) && solidcraft_ui_egui::vr_tools::preset_kept(app, tab) == Some(false) {
            return true;
        }
        // A home chosen with a double press is kept even on the tab's own row.
        if layout.homed {
            solidcraft_ui_egui::vr_tools::save_arc_layout_homed(app, tab, row, home, ARC_ROW, tool_arc::MAX_COLUMN);
        } else {
            solidcraft_ui_egui::vr_tools::save_arc_layout(app, tab, row, home, ARC_ROW, tool_arc::MAX_COLUMN);
        }
        open.custom = true;
    }
    true
}

/// The arranged tool arc's tool picker one frame (`tool_picker`): opened by the window when a "+"
/// asks for it (`ToolArc::take_ask`; its tabs `vr_tools::arc_picker`, standing by the arc, facing
/// `head`), then driven by the ray and the trigger of the hand holding the arc (`held`); a tool
/// chosen is added where its "+" stands, and the picker closes; B, or the trigger pressed off the
/// window, or let go on its empty places without dragging, closes it with nothing added, as a
/// popup. The buzz and the words for that hand.
///
/// The window opens just in front of the arc ([`picker_home`]) and has a window's controls under
/// it (`window_frame`): the bar carries it on the ray (tilting with the hand, the stick pushing
/// it away or pulling it closer), Close closes it as B does, More's menu puts it back in front
/// of the arc. A press that misses those controls a little closes nothing (`Picker::keep_clear`).
fn picker_step(app: &SolveApp, open: &mut ArcOpen, held: &HandInput, head: Option<[f64; 3]>, now: f64, dt: f64) -> (Option<Pulse>, Option<String>) {
    use tool_arc::{AddTo, Entry};
    use tool_picker::{Event, Picker};
    if let Some(to) = open.arc.take_ask() {
        let anchor = match to {
            AddTo::Column { item, .. } => open.arc.items().get(item).map(|i| i.id.clone()),
            AddTo::End { .. } => None,
        };
        let offered: Vec<String> = open.arc.offered(to).into_iter().map(str::to_string).collect();
        let tabs: Vec<tool_picker::Tab> = open
            .tab
            .map(|tab| solidcraft_ui_egui::vr_tools::arc_picker(app, tab, anchor.as_deref(), &offered))
            .unwrap_or_default()
            .into_iter()
            .map(|t| tool_picker::Tab {
                name: t.name,
                tiles: t.tools.into_iter().map(|(id, fits)| tool_picker::Tile { id: id.to_string(), fits }).collect(),
            })
            .collect();
        // Just in front of the arc, never through it.
        open.picker = picker_home(&open.arc, head).and_then(|(middle, head, front)| Picker::open(to, tabs, 0, middle, head, front));
        open.carry = None;
        // Its controls as a window just opened has them; the press that opened it is not theirs.
        (open.picker_frame, open.picker_trigger, open.picker_frame_press) = (window_frame::Frame::default(), true, false);
        if open.picker.is_none() {
            open.arc.end_picking();
            return (None, None);
        }
    }
    if open.arc.picking().is_none() {
        (open.picker, open.carry) = (None, None);
        return (None, None);
    }
    let Some(picker) = open.picker.as_mut() else {
        open.arc.end_picking();
        return (None, None);
    };
    let ray = held.aim.as_ref().and_then(|aim| Some((aim.position, aim.axes()?))).map(|(at, [_, _, back])| (at, back.map(|v| -v)));
    // A tool picked up: carried on the ray to a "+" of the arc (the window gone, the arc as it
    // stood, sharp again).
    if let Some(carry) = open.carry.as_mut() {
        if let Some(left) = carry.fading.as_mut() {
            // Let go off a "+": it fades away, then the window is back as it was.
            *left -= dt;
            if *left <= 0.0 {
                open.carry = None;
                picker.come_back();
            }
            return (None, None);
        }
        let back = picker.back(held.secondary);
        let id = carry.id.as_str();
        // The "+" the ray passes nearest that takes this tool: where it would drop.
        let target = ray.and_then(|(from, way)| {
            open.arc
                .cards()
                .into_iter()
                .filter_map(|c| {
                    let to = match c.entry {
                        Entry::Add { right } => AddTo::End { right },
                        Entry::ColumnAdd { item, up } => AddTo::Column { item, up },
                        _ => return None,
                    };
                    let along = tool_picker::drop_on(from, way, c.at, tool_arc::CARD_SIZE * c.scale)?;
                    open.arc.offered(to).contains(&id).then_some((along, to, c))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
        });
        let before = carry.target.map(|(_, entry)| entry);
        carry.target = target.map(|(_, to, c)| (to, c.entry));
        carry.at = match (target, ray) {
            (Some((_, _, c)), _) => c.at,
            (None, Some((from, way))) => [0, 1, 2].map(|k| from[k] + way[k] * carry.reach),
            (None, None) => carry.at,
        };
        if let Some((_, _, c)) = target {
            carry.axes = c.axes;
        }
        let tick = (carry.target.map(|(_, entry)| entry) != before && carry.target.is_some()).then_some(Pulse::TICK);
        if held.trigger > tool_arc::TRIGGER_OFF && !back {
            return (tick, None);
        }
        // Let go on a "+": the tool goes there, as choosing it did; anywhere else (or B): it
        // fades away and the window is back.
        if let (false, Some((to, _))) = (back, carry.target) {
            let id = carry.id.clone();
            let name = open.entries.get(id.as_str()).map(|e| e.label.clone());
            if open.arc.add_dropped(&id, to) {
                (open.picker, open.carry) = (None, None);
                return (tool_arc::EDIT_PULSE.bounded(), name);
            }
        }
        carry.fading = Some(tool_picker::drop_fade());
        return (Some(Pulse::TICK), None);
    }
    if picker.back(held.secondary) {
        open.picker = None;
        open.arc.end_picking();
        return (Some(Pulse::TICK), None);
    }
    // The window's controls under it: where the ray is on them, the trigger is theirs.
    let i = open.hand.min(1);
    let trigger = held.trigger > tool_arc::TRIGGER_ON;
    let select = Button { down: trigger, pressed: trigger && !open.picker_trigger, released: !trigger && open.picker_trigger };
    open.picker_trigger = trigger;
    let (width, height) = (picker.grid().width, picker.grid().height);
    let (centre, [right, up, _]) = picker.frame();
    let stands = options::Place { middle: centre, right, up, width, height };
    let pm = options::POINT;
    open.picker_frame.fix(egui::vec2((width / pm) as f32, (height / pm) as f32), pm);
    open.picker_frame.stands = Some(window_frame::Surface::Flat(stands));
    picker.keep_clear(open.picker_frame.band());
    let on = ray.and_then(|(from, way)| open.picker_frame.hit(from, way));
    let mut hover = [None, None];
    if let (Some(slot), Some((window_frame::On::Handle(handle), t))) = (hover.get_mut(i), on) {
        *slot = Some((handle, t));
    }
    let came = open.picker_frame.set_hover(hover, now);
    let came = came.get(i).copied().unwrap_or(false);
    if select.pressed && open.picker_frame.on(i) {
        open.picker_frame_press = true;
    }
    let (mut selects, mut rays) = ([Button::default(); 2], [None, None]);
    if let (Some(s), Some(r)) = (selects.get_mut(i), rays.get_mut(i)) {
        (*s, *r) = (select, ray);
    }
    match open.picker_frame.press(selects, [Button::default(); 2], rays, now) {
        Some(window_frame::Asked::Close) => {
            open.picker = None;
            open.arc.end_picking();
            return (Some(Pulse::TICK), None);
        }
        // "Move in front of me": back where it opened, in front of the arc.
        Some(window_frame::Asked::InFront) => {
            if let Some((centre, axes)) = picker_home(&open.arc, head).and_then(|(middle, head, front)| Picker::home(middle, head, front, height)) {
                picker.stand(centre, axes);
            }
        }
        None => {}
    }
    // Carried by its bar, it follows the ray.
    if open.picker_frame.moving_hand().is_some() {
        let (centre, [right, up, _]) = picker.frame();
        let stands = options::Place { middle: centre, right, up, width, height };
        if let Some(place) = open.picker_frame.step(rays, head, Some(window_frame::Surface::Flat(stands)), now) {
            picker.stand(place.middle, [place.right, place.up, place.normal()]);
        }
    }
    let (centre, [right, up, _]) = picker.frame();
    open.picker_frame.stands = Some(window_frame::Surface::Flat(options::Place { middle: centre, right, up, width, height }));
    if !trigger {
        open.picker_frame_press = false;
    }
    let tick = came.then_some(Pulse::TICK);
    match picker.update(ray, trigger && !open.picker_frame_press, dt) {
        Some(Event::Chosen(id)) => {
            open.picker_frame.let_go();
            // Picked up: the window goes, the tool rides on the ray, as far out as the "+" it
            // was asked for stood.
            let name = open.entries.get(id.as_str()).map(|e| e.label.clone());
            let plus = match picker.to() {
                AddTo::End { right } => Entry::Add { right },
                AddTo::Column { item, up } => Entry::ColumnAdd { item, up },
            };
            let card = open.arc.cards().into_iter().find(|c| c.entry == plus);
            let reach = card
                .zip(ray)
                .map(|(c, (from, _))| (0..3).map(|k| (c.at[k] - from[k]).powi(2)).sum::<f64>().sqrt())
                .filter(|d| d.is_finite() && *d > 0.05)
                .unwrap_or(0.35);
            let axes = card.map_or(picker.frame().1, |c| c.axes);
            let at = picker.pointer().unwrap_or(picker.frame().0);
            open.carry = Some(PickerCarry { id, target: None, at, axes, reach, fading: None });
            (Some(tool_arc::COLUMN_PULSE), name)
        }
        // A press off the window (the "+" again too), or one let go on its empty places without a
        // drag: closed like a popup, nothing added, the arc as it was.
        Some(Event::Outside | Event::Dismiss) => {
            open.picker = None;
            open.arc.end_picking();
            (Some(Pulse::TICK), None)
        }
        Some(Event::Hover | Event::Tab) => (Some(Pulse::TICK), None),
        None => (tick, None),
    }
}

/// Where the tool picker opens for the open arc `arc` and the head at `head`: the arc's middle,
/// the head, and how far toward the eyes from its middle the arc reaches (its nearest card's near
/// side, metres), for `Picker::home`. `None` without the head or the arc's middle.
fn picker_home(arc: &ToolArc, head: Option<[f64; 3]>) -> Option<([f64; 3], [f64; 3], f64)> {
    let (middle, head) = arc.workings().map(|w| w.middle).zip(head)?;
    let toward = [0, 1, 2].map(|k| head[k] - middle[k]);
    let length = toward.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !(length.is_finite() && length > 1e-6) {
        return None;
    }
    let front = arc
        .cards()
        .iter()
        .map(|c| (0..3).map(|k| (c.at[k] - middle[k]) * toward[k] / length).sum::<f64>() + 0.5 * tool_arc::CARD_SIZE * c.scale)
        .filter(|d| d.is_finite())
        .fold(0.0, f64::max);
    Some((middle, head, front))
}

/// The laser pointer as the settings have it (`VrSettings::pointer_*`), for one controller: its
/// centre point's move from the controller's own (metres, along the grip's right, up and
/// forward), its turn from the controller's own way (degrees: longitude to the right, latitude
/// up), and how far from the centre point the ray starts (metres).
#[derive(Clone, Copy, Debug, PartialEq)]
struct PointerSet {
    moved: [f64; 3],
    longitude: f64,
    latitude: f64,
    start: f64,
}

impl PointerSet {
    /// The settings' pointer for the right controller (`left`: mirrored, the sideways move and
    /// the longitude the other way).
    fn of(set: &VrSettings, left: bool) -> PointerSet {
        use solidcraft_ui_egui::vr_settings as vs;
        let num = |v: f32, range: std::ops::RangeInclusive<f32>, d: f32| f64::from(if v.is_finite() { v.clamp(*range.start(), *range.end()) } else { d });
        let side = if left { -1.0 } else { 1.0 };
        // Measured from the controller's own ray (`*_OWN`), whatever the settings' defaults are.
        let moved = [0, 1, 2].map(|k| {
            let value = num(set.pointer_centre[k], vs::POINTER_CENTRE, vs::POINTER_CENTRE_DEFAULT[k]);
            (value - f64::from(vs::POINTER_CENTRE_OWN[k])) / 1000.0 * if k == 0 { side } else { 1.0 }
        });
        let longitude = num(set.pointer_longitude, vs::POINTER_LONGITUDE, vs::POINTER_LONGITUDE_DEFAULT) - f64::from(vs::POINTER_LONGITUDE_OWN);
        PointerSet {
            moved,
            longitude: longitude * side,
            latitude: num(set.pointer_latitude, vs::POINTER_LATITUDE, vs::POINTER_LATITUDE_DEFAULT) - f64::from(vs::POINTER_LATITUDE_OWN),
            start: num(set.pointer_start, vs::POINTER_START, vs::POINTER_START_DEFAULT) / 1000.0,
        }
    }
}

/// How far back along the controller's own ray its own centre point stands from where that ray
/// starts (metres): `POINTER_START_OWN`.
fn own_start() -> f64 {
    f64::from(solidcraft_ui_egui::vr_settings::POINTER_START_OWN) / 1000.0
}

/// The sketch's tool ring as the settings have it, for the hand whose laser pointer's centre
/// point and ray (`centre`, its right, up and back) it stands round (`left`: mirrored): its frame
/// (the ray's way turned by the ring's longitude about the ray's up and its latitude about its
/// right, the ring's plane tilting with it) and its shape.
fn ring_of(set: &VrSettings, centre: [f64; 3], [right, up, back]: [[f64; 3]; 3], left: bool) -> (solidcraft_vr::sketch_draw::RingFrame, solidcraft_vr::sketch_draw::RingShape) {
    use solidcraft_ui_egui::vr_settings as vs;
    let num = |v: f32, range: std::ops::RangeInclusive<f32>, d: f32| f64::from(if v.is_finite() { v.clamp(*range.start(), *range.end()) } else { d });
    let side = if left { -1.0 } else { 1.0 };
    let longitude = num(set.ring_longitude, vs::RING_ANGLE, 0.0).to_radians() * side;
    let latitude = num(set.ring_latitude, vs::RING_ANGLE, vs::RING_LATITUDE_DEFAULT).to_radians();
    let forward = back.map(|v| -v);
    // Turned to the right about the ray's up, then up about the turned right.
    let (sl, cl) = longitude.sin_cos();
    let way = [0, 1, 2].map(|k| forward[k] * cl + right[k] * sl);
    let across = [0, 1, 2].map(|k| right[k] * cl - forward[k] * sl);
    let (sa, ca) = latitude.sin_cos();
    let front = [0, 1, 2].map(|k| way[k] * ca + up[k] * sa);
    let lifted = [0, 1, 2].map(|k| up[k] * ca - way[k] * sa);
    let shape = solidcraft_vr::sketch_draw::RingShape {
        radius: num(set.ring_radius, vs::RING_RADIUS, vs::RING_RADIUS_DEFAULT) / 1000.0,
        spread_degrees: num(set.ring_spread, vs::RING_SPREAD, vs::RING_SPREAD_DEFAULT),
        dot_gap: num(set.ring_dot_gap, vs::RING_DOT_GAP, vs::RING_DOT_GAP_DEFAULT) / 1000.0,
        scale: num(set.ring_scale, vs::RING_SCALE, vs::RING_SCALE_DEFAULT),
        unfocused: num(set.ring_unfocused, vs::RING_UNFOCUSED, vs::RING_UNFOCUSED_DEFAULT) / 100.0,
    };
    ((centre, [across, lifted, front]), shape)
}

/// Each controller's aim (where its ray starts and the way it points) as the laser pointer's
/// settings have it ([`PointerSet`]): its centre point the controller's own (on its own ray,
/// [`own_start`] back from where the ray starts) moved along the grip's axes, the ray from it
/// turned by the longitude (about the aim's up) and the latitude (about its right), starting the
/// start distance from the centre. With the defaults it is the controller's own ray exactly.
/// Given for the right controller, the left mirrored. Only a controller's (one with a stick:
/// tracked hands keep their own aim). The hands, and each one's settings applied.
fn adjust_aims(mut hands: [HandInput; 2], set: &VrSettings) -> ([HandInput; 2], [Option<PointerSet>; 2]) {
    let mut applied = [None, None];
    for (i, hand) in hands.iter_mut().enumerate() {
        let (Some(aim), Some(grip)) = (hand.aim.filter(|_| hand.has_stick), hand.grip) else { continue };
        let (Some([_, _, back]), Some([g_right, g_up, g_back])) = (aim.axes(), grip.axes()) else { continue };
        let p = PointerSet::of(set, i == Hand::Left.index());
        let centre = [0, 1, 2].map(|k| aim.position[k] + back[k] * own_start() + g_right[k] * p.moved[0] + g_up[k] * p.moved[1] - g_back[k] * p.moved[2]);
        // Turned in the aim's own axes: the longitude about its up (to the right: −Z toward +X,
        // a negative turn about +Y), then the latitude about its right (up: −Z toward +Y).
        let yaw = quat_about(1, -p.longitude.to_radians());
        let pitch = quat_about(0, p.latitude.to_radians());
        let orientation = quat_mul(quat_mul(aim.orientation, yaw), pitch);
        let Some([_, _, way_back]) = (Pose { position: centre, orientation }).axes() else { continue };
        let position = [0, 1, 2].map(|k| centre[k] - way_back[k] * p.start);
        if position.iter().chain(&orientation).all(|v| v.is_finite()) {
            hand.aim = Some(Pose { position, orientation });
            applied[i] = Some(p);
        }
    }
    (hands, applied)
}

/// The turn by `angle` (radians) about axis `axis` (0 x, 1 y, 2 z), as a quaternion (x, y, z, w).
fn quat_about(axis: usize, angle: f64) -> [f64; 4] {
    let (s, c) = (angle * 0.5).sin_cos();
    let mut q = [0.0, 0.0, 0.0, c];
    if let Some(v) = q.get_mut(axis) {
        *v = s;
    }
    q
}

/// The turn `a` then `b` in `a`'s own axes (`a · b`), quaternions (x, y, z, w).
fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// Where a hand's laser pointer's centre point is (`aim` its ray as adjusted, `start` how far
/// from the centre it starts, metres), and the ray's right, up and back.
fn pointer_centre(aim: &Pose, start: f64) -> Option<([f64; 3], [[f64; 3]; 3])> {
    let axes = aim.axes()?;
    let back = axes[2];
    let centre = [0, 1, 2].map(|k| aim.position[k] + back[k] * start);
    centre.iter().all(|v| v.is_finite()).then_some((centre, axes))
}

/// The tool arc gone at once (the headset taken off, the session ending, another design): one
/// being arranged keeps what was done to it first, as leaving the arranging does.
fn leave_arc(app: &mut SolveApp, arc: &mut Option<ArcOpen>) {
    if let Some(open) = arc.as_mut() {
        save_arc(app, open);
    }
    *arc = None;
}

/// Whether hand `i` is free to point: it holds neither the model (`grab_down`), the section nor
/// the open tool arc (`arc_hand`). Only a free hand's ray lights parts, reaches the belt and the
/// window, and is the design's pointer, so a hand reaching along the arc clicks nothing behind it.
fn hand_free(grab_down: bool, section: Section, arc_hand: Option<usize>, i: usize) -> bool {
    !grab_down && section != Section::Held(i) && arc_hand != Some(i)
}

/// The value of the running tool hand `i`'s ray is on, as the last frame found it: a number of the
/// belt's window (`on_window`: where on it the ray is), else a handle on the model.
fn pointed_value(
    on_window: Option<([f64; 2], f64)>,
    window: Option<&panel::Panel>,
    handles: &handles::Handles,
    i: usize,
) -> Option<spoken_sizes::Aim> {
    if let Some((at, _)) = on_window {
        return window?.field_over(at).cloned().map(spoken_sizes::Aim::Number);
    }
    handles.pointed(i).map(|(field, label)| spoken_sizes::Aim::Handle { field, label })
}

/// Whether hand `i`'s ray is on the interface, as the last frame found it: on the belt (a bubble
/// or its handle), on the Browser's window or its controls, or on the Options window or its
/// controls. Its Grab going on then takes hold of the belt or the window.
fn on_interface(
    belt: &belt::Belt,
    window_hover: &[Option<([f64; 2], f64)>; 2],
    options: &options::Options,
    browser: &window_frame::Frame,
    i: usize,
) -> bool {
    belt.hover.get(i).is_some_and(Option::is_some) || window_hover.get(i).is_some_and(Option::is_some) || options.on(i) || browser.on(i)
}

/// One frame of the watch for a jumping head (`head_jump`): the head at `head` (where it is and
/// its back, `None` while it is not tracked) at `now`, and whether the user holds or presses
/// anything. A head that jumped before anything was touched has the belt put in front of it
/// again, where it now is and as it now looks (the next [`belt::Belt::place`]). Whether it
/// jumped: a model placed before is then to be put back too.
fn head_jumped(
    watch: &mut solidcraft_vr::head_jump::HeadWatch,
    belt: &mut belt::Belt,
    head: Option<([f64; 3], [f64; 3])>,
    now: f64,
    touching: bool,
) -> bool {
    let jumped = watch.step(head, now, touching);
    if jumped {
        belt.put_back();
    }
    jumped
}

/// How far ahead of the controller the tool arc's chosen card flies when the ray stops on nothing
/// (metres): about where the drawing cursor is when it does.
const ARC_FLY_AHEAD: f64 = 0.25;

/// The tool arc let go: it closes, its chosen card flying to `fly_to`, and the command under the
/// hand starts as the tools window's button starts it (`SolveApp::start`): a tool, a dialog or a
/// new sketch, as the command is, so nothing here branches on which. One that cannot start is
/// refused there with its reason on the status line. The command taken with what to say at the
/// controller (its name, or why it cannot start, as the design is now: the other hand may have
/// selected something while the arc was up) and whether it started, and the pulse. Only looked
/// at ([`ArcOpen::only_looked`]), it closes where it is and nothing starts.
fn take_arc(app: &mut SolveApp, open: &mut ArcOpen, fly_to: [f64; 3]) -> (Option<(&'static str, String, bool)>, Option<Pulse>) {
    let looked = open.only_looked();
    let left = Left::of(app, open);
    let (_, pulse) = open.arc.close(if looked { [f64::NAN; 3] } else { fly_to });
    (left.take(app), pulse)
}

/// What the hand was on as the tool arc was let go: taken at once ([`take_arc`]), or, with something
/// said to the arc, once the words have named no tool (`tool_call::Called::Unnamed`).
struct Left {
    /// The command and its card as the arc showed it; `None` where letting go takes nothing: past
    /// an end of the row, on its microphone, or only looked at ([`ArcOpen::only_looked`]).
    entry: Option<(&'static str, solidcraft_ui_egui::vr_tools::ToolEntry)>,
    /// The arc's tab, and what a hand was on as it opened ([`ArcOpen::hover`]).
    tab: Option<&'static str>,
    hover: Option<ArcHover>,
    /// The tool open then.
    tool: Option<&'static str>,
}

impl Left {
    /// What letting `open` go now takes. The arc is closed by the caller, after this.
    fn of(app: &SolveApp, open: &ArcOpen) -> Left {
        let hovered = open.arc.hovered().filter(|_| !open.only_looked() && !open.arc.is_pinned() && open.arc.leaving() <= 0.0);
        let entry = hovered.and_then(|entry| picked(open.arc.items(), entry)).and_then(|id| open.entries.get_key_value(id));
        Left {
            entry: entry.map(|(id, entry)| (*id, entry.clone())),
            tab: open.tab,
            hover: open.hover.clone(),
            tool: solidcraft_ui_egui::vr_tools::active_tool(app),
        }
    }

    /// Whether it can still be taken a moment later: no arc is open again (`arc`), no sketch either,
    /// and the tool that was open is.
    fn holds(&self, app: &SolveApp, arc: Option<&ArcOpen>) -> bool {
        !arc.is_some_and(|open| open.arc.is_open())
            && !solidcraft_ui_egui::vr_sketch_edit::in_sketch(app)
            && solidcraft_ui_egui::vr_tools::active_tool(app) == self.tool
    }

    /// It is taken: as [`take_arc`] says.
    fn take(self, app: &mut SolveApp) -> Option<(&'static str, String, bool)> {
        let (id, shown) = self.entry?;
        // One of the presets' entries: no command starts; the preset is the arc that opens next.
        if solidcraft_ui_egui::vr_tools::is_preset(id) {
            let said = solidcraft_ui_egui::vr_tools::choose_preset(app, id, self.tab, ARC_ROW, tool_arc::MAX_COLUMN);
            return said.map(|said| (id, said, false));
        }
        let e = solidcraft_engine::find_command(id).map_or(shown, |c| solidcraft_ui_egui::vr_tools::entry(app, c));
        let (mut said, mut enabled) = (if e.enabled { e.label } else { e.why.unwrap_or(e.label) }, e.enabled);
        // From a context's arc opened on something not yet selected: that is selected first, so the
        // tool begins with it, as one started on the desktop after a click does.
        if let Some(hover) = self.hover
            && solidcraft_ui_egui::vr_arc_contexts::preselect(app, &hover)
            && let Some(e) = solidcraft_engine::find_command(id).map(|c| solidcraft_ui_egui::vr_tools::entry(app, c))
        {
            (said, enabled) = (if e.enabled { e.label } else { e.why.unwrap_or(e.label) }, e.enabled);
        }
        start_tool(app, id);
        Some((id, said, enabled))
    }
}

/// The tool `id` starts, taken from the tool arc by hand ([`take_arc`]) or called by its name while
/// the arc is held open (`tool_call::start`).
fn start_tool(app: &mut SolveApp, id: &str) {
    // Dimension in an open sketch is the headset's own tool (`SketchEdit::arm_dimension`), which
    // the caller arms; the window's would wait for clicks the headset does not make.
    if !(id == SKETCH_DIMENSION && solidcraft_ui_egui::vr_sketch_edit::open(app).is_some()) {
        app.start(id);
    }
}

/// The Dimension command of the sketch's arc.
const SKETCH_DIMENSION: &str = "sketch.dimension";

/// What the controllers' rays point at, and what that lit in the design.
#[derive(Default)]
struct Pointer {
    /// Each hand's, left first.
    pointed: [Option<Pointed>; 2],
    /// The bodies this lit in the design as pointed at (`vr_pick::light`).
    lit: Vec<String>,
    /// The parts [`Pointer::lit`] is for, in which design (`Session::uid`) at which `revision`.
    lit_for: (Vec<Sel>, u64, u64),
    /// The rays light no parts: with nothing open the design's pointer lights the corner, edge
    /// or face under it instead (`select`), which a whole part lit over it would hide. The parts
    /// pointed at are still found, for their signs and the tool arc's context.
    dark: bool,
    parts: Parts,
    /// What each hand last did, shown at the controller until the time given.
    said: [Option<(String, std::time::Instant)>; 2],
}

/// How far past the controller's tip the sign saying what the hand did stands (metres).
const SAID_AHEAD: f64 = 0.06;

/// ...and how far over its laser (metres, at the signs' usual size).
const SAID_LIFT: f64 = 0.022;

/// How long a sign at the controller says what the hand did.
const SAID_FOR: std::time::Duration = std::time::Duration::from_millis(1500);

/// What one controller's ray points at.
#[derive(Clone, Debug)]
struct Pointed {
    part: std::sync::Arc<Part>,
    /// Where the ray stops, in the room (metres).
    at: [f64; 3],
    /// How far the ray goes before it stops (metres).
    reach: f64,
    /// The surface's normal where it stops, in the room (for the cursor's ring; display only).
    normal: Option<[f64; 3]>,
}

/// At most this many bodies' parts are kept: past it the list starts again.
const MAX_PARTS: usize = 4096;

/// The parts bodies belong to, for one state of one design (`Session::uid` and `revision`, which
/// goes up with every change to the design, renames and moves included): finding a body's part
/// walks the assembly, too slow for every frame.
#[derive(Default)]
struct Parts {
    key: Option<(u64, u64)>,
    of: std::collections::HashMap<String, std::sync::Arc<Part>>,
}

impl Parts {
    /// The part `body` belongs to in `app`'s design as it is now.
    fn of(&mut self, app: &SolveApp, body: &str) -> std::sync::Arc<Part> {
        let key = (app.session.uid, app.session.revision);
        if self.key != Some(key) || self.of.len() >= MAX_PARTS {
            self.of.clear();
            self.key = Some(key);
        }
        self.of.entry(body.to_string()).or_insert_with(|| std::sync::Arc::new(vr_pick::part_of(app, body))).clone()
    }
}

/// The light buzz felt when a ray comes onto another part.
const ONTO_PART: Pulse = Pulse { amplitude: 0.15, seconds: 0.006 };

impl Pointer {
    /// Follow each `free` hand's ray to the part it points at, the model placed by `transform` and
    /// cut by `cut`, and light it. A hand holding the model, the section or the tool arc is not free
    /// and points at nothing. The buzz each hand gets when its ray comes onto another part.
    fn point(
        &mut self,
        app: &mut SolveApp,
        hands: &[HandInput; 2],
        free: [bool; 2],
        transform: Option<&Transform>,
        cut: Option<&Plane>,
        ray_length: [f64; 2],
    ) -> [Option<Pulse>; 2] {
        let mut pulses = [None; 2];
        // What the rays pass through: the headset's section, else the design view's, worked out
        // once for both (with the Section dialog open, on a copy of the design).
        let mut view_section: Option<Vec<vr_pick::Cut>> = None;
        for hand in Hand::BOTH {
            let i = hand.index();
            let now = match (transform, hands[i].aim.as_ref()) {
                (Some(t), Some(aim)) if free[i] => {
                    let held;
                    let section: &[vr_pick::Cut] = match cut {
                        Some(p) => {
                            held = [(p.origin, p.normal)];
                            &held
                        }
                        None => view_section.get_or_insert_with(|| vr_pick::view_section(app)),
                    };
                    self.pointed_by(app, t, aim, section, ray_length[i])
                }
                _ => None,
            };
            let before = self.pointed[i].as_ref().map(|p| &p.part.sel);
            if let Some(p) = &now
                && before != Some(&p.part.sel)
            {
                pulses[i] = Some(ONTO_PART);
            }
            if self.said[i].as_ref().is_some_and(|(_, until)| std::time::Instant::now() >= *until) {
                self.said[i] = None;
            }
            self.pointed[i] = now;
        }
        // Lit again only when another part is pointed at, or the design changed (a part's bodies
        // may have): a part can hold thousands of bodies.
        let lit = || self.pointed.iter().flatten().filter(|_| !self.dark);
        let pointed = (lit().map(|p| p.part.sel.clone()).collect(), app.session.uid, app.session.revision);
        if pointed != self.lit_for {
            vr_pick::light(app, &mut self.lit, vr_pick::bodies_of(lit().map(|p| &*p.part)));
            self.lit_for = pointed;
        }
        pulses
    }

    /// Show `words` at hand `i`'s controller for a moment (nothing for no words).
    fn say(&mut self, i: usize, words: String) {
        if words.is_empty() {
            return;
        }
        if let Some(slot) = self.said.get_mut(i) {
            *slot = Some((words, std::time::Instant::now() + SAID_FOR));
        }
    }

    /// What the ray from `aim` (its −Z) stops at, the model placed by `transform` and cut by
    /// the `section`'s planes (each a point on it and the side it cuts away, model units); nothing past
    /// the ray's end (`ray_length`, metres).
    fn pointed_by(&mut self, app: &SolveApp, transform: &Transform, aim: &Pose, section: &[vr_pick::Cut], ray_length: f64) -> Option<Pointed> {
        let [_, _, back] = aim.axes()?;
        let forward = back.map(|v| -v);
        let hit = vr_pick::hit(app, transform.to_model(aim.position), transform.direction_to_model(forward), section)?;
        let reach = hit.depth * transform.scale;
        if !(reach.is_finite() && reach <= ray_length) {
            return None;
        }
        let part = self.parts.of(app, &hit.body);
        let normal = room_direction(transform, hit.point, hit.normal);
        Some(Pointed { part, at: transform.apply(hit.point), reach, normal })
    }

    /// No ray points at anything: what they lit goes dark.
    fn clear(&mut self, app: &mut SolveApp) {
        self.pointed = Default::default();
        self.said = Default::default();
        self.lit_for = Default::default();
        vr_pick::light(app, &mut self.lit, Vec::new());
    }
}

/// The most segments of a running tool's preview drawn in the room.
const PREVIEW_SEGMENTS: usize = 2048;

/// The ray as the design view's pointer (`vr_point`): while a tool, a dialog's picks or an open
/// sketch want one, the ray of the hand that last selected in the design points into it as the
/// mouse does in the window, and Select clicks there.
struct DesignPointer {
    picks: vr_point::RayPicker,
    /// The hand whose ray it is (its index, left first): the right to begin with.
    hand: usize,
    /// How far along its ray it stops this frame (metres): `None` while it stops on nothing or
    /// does not point into the design.
    reach: Option<f64>,
    /// The running tool's preview in the room (metres), segment by segment.
    preview: Vec<[[f64; 3]; 2]>,
}

impl Default for DesignPointer {
    fn default() -> Self {
        DesignPointer { picks: vr_point::RayPicker::default(), hand: Hand::Right.index(), reach: None, preview: Vec::new() }
    }
}

/// The ray of `aim` (its −Z) in the design placed by `transform`: from where and which way, in
/// the design's units.
fn model_ray(transform: &Transform, aim: &Pose) -> Option<([f64; 3], [f64; 3])> {
    let [_, _, back] = aim.axes()?;
    Some((transform.to_model(aim.position), transform.direction_to_model(back.map(|v| -v))))
}

/// How far apart two points in the room are (metres).
fn between(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

impl DesignPointer {
    /// Point `aim`'s ray into the design placed by `transform`, as far as `ray_length` (metres):
    /// what it is over lights up, a running tool follows it and its preview is drawn in the room.
    /// Whether it came onto something it was not over.
    fn point(&mut self, app: &mut SolveApp, transform: &Transform, aim: &Pose, ray_length: f64) -> bool {
        let Some((origin, direction)) = model_ray(transform, aim) else {
            self.leave(app);
            return false;
        };
        let pointing = vr_point::hover(app, &mut self.picks, origin, direction);
        self.reach = pointing.stop.map(|p| between(transform.apply(p), aim.position)).filter(|r| r.is_finite() && *r > 0.0 && *r <= ray_length);
        self.preview = vr_point::preview(app, &self.picks)
            .iter()
            .flat_map(|path| {
                path.windows(2).filter_map(|w| match w {
                    [a, b] => Some([transform.apply(*a), transform.apply(*b)]),
                    _ => None,
                })
            })
            .take(PREVIEW_SEGMENTS)
            .collect();
        pointing.onto
    }

    /// The ray points into the design no more: the window's mouse has the hover again.
    fn leave(&mut self, app: &mut SolveApp) {
        vr_point::leave(app);
        self.reach = None;
        self.preview.clear();
    }

    /// Select with hand `hand` (`aim`) in the design placed by `transform`: a click where its ray
    /// points. Its ray is the design's pointer from now on.
    fn click(&mut self, app: &mut SolveApp, hand: usize, transform: &Transform, aim: &Pose) {
        self.hand = hand;
        if let Some((origin, direction)) = model_ray(transform, aim) {
            vr_point::click(app, &mut self.picks, origin, direction);
        }
    }
}

/// What the Origin's corner widget is drawn from this frame (`origin_widget`): the model's
/// placement, the head, the planes' half side and which are shown (as the view shows and picks
/// them, `viewport::origin_planes`), and how far each is hovered (`hover`).
fn origin_widget_of<'a>(app: &SolveApp, transform: &'a Transform, head: [f64; 3], look: OriginLook) -> origin_widget::Widget<'a> {
    let shown_names: Vec<&str> = solidcraft_ui_egui::viewport::origin_planes_shown(app).into_iter().map(|(n, _, _)| n).collect();
    origin_widget::Widget {
        transform,
        head,
        half: origin_widget::half(transform.scale),
        shown: origin_widget::NAMES.map(|n| shown_names.contains(&n)),
        hover: look.hover,
        open: look.open,
        detail: look.detail,
        selected: look.selected,
        snap: look.snap,
        ups: look.ups,
    }
}

/// The Origin widget's state a frame draws it with (`Vr`'s `origin_*`).
#[derive(Clone, Copy)]
struct OriginLook {
    hover: [f64; 3],
    open: [f64; 3],
    detail: f64,
    selected: Option<usize>,
    snap: bool,
    ups: [(usize, f64); 3],
}

impl Vr {
    /// VR that did not start: it only says why, in Preferences and once on the status line.
    pub fn failed(reason: Reason) -> Vr {
        Vr::blank(Status::Failed(reason))
    }

    /// VR not asked for: Preferences says whether OpenXR is there to turn it on with.
    pub fn off(found: solidcraft_xr::Found) -> Vr {
        Vr::blank(Status::Off(found))
    }

    /// VR with no session, nothing placed and nothing held, at `status`.
    fn blank(status: Status) -> Vr {
        Vr {
            session: None,
            gpu: None,
            runtime: String::new(),
            headset: String::new(),
            status,
            ran: false,
            runtime_device: false,
            told: None,
            source: None,
            put_back: false,
            transform: None,
            grab: WorldGrab::default(),
            buttons: Default::default(),
            confirm: confirm::Watch::default(),
            head_watch: solidcraft_vr::head_jump::HeadWatch::default(),
            scaled_at: None,
            belt: belt::Belt::default(),
            browser_menu: browser_menu::BrowserMenu::default(),
            tune: tune::Poll::default(),
            context_menu: context_menu::ContextMenu::default(),
            belt_seen: None,
            panel: None,
            window_hover: [None, None],
            window_pressed: [false, false],
            options: options::Options::default(),
            browser_frame: window_frame::Frame::default(),
            asked: Asked::default(),
            last_frame: 0.0,
            real_size: false,
            design: None,
            shown_design: None,
            pointer: Pointer::default(),
            design_pointer: DesignPointer::default(),
            selecting: select::Selecting::default(),
            arc: None,
            arc_last: None,
            tool_call: tool_call::ToolCall::default(),
            trigger_call: Default::default(),
            tool_card: None,
            arc_left: None,
            voice_line: None,
            mic_stood: None,
            kind_sign: Default::default(),
            tool_in_hand: ToolInHand::default(),
            pointer_adjust: [None, None],
            ring_settings: [0.0; 7],
            ring_focus: None,
            flicks: Default::default(),
            control_mode: Default::default(),
            back_hold: Default::default(),
            hand_delete: None,
            trim_hold: false,
            trim_b_was: false,
            sketch_keys: Default::default(),
            mic_hold: Default::default(),
            mic_open: false,
            value_held: None,
            value_tool: None,
            mic_listens: false,
            y_was: false,
            y_dimension: false,
            size_hold: false,
            pointed_speak: false,
            pointed_heard: 0.0,
            left_pull: 0.0,
            grid_pull: false,
            spoken: Default::default(),
            mic: None,
            mic_turned: 0.0,
            quick: Default::default(),
            sketch_hold_was: false,
            sketch_hold_from: None,
            sketch_full_was: false,
            sketch_trigger_hold: None,
            sketch_press_from: None,
            sketch_press_moved: false,
            sketch_pick: None,
            relation_popup: None,
            relation_row: None,
            said_until: 0.0,
            sketch_pick_holds: false,
            scrub: Default::default(),
            handles: Default::default(),
            round: Default::default(),
            labels: Default::default(),
            drag_words: [None, None],
            sketch_draw: Default::default(),
            models: HashMap::new(),
            model_reader: controllers::Reader::default(),
            icon_reader: arc_icons::Reader::default(),
            icons: None,
            joint_marks: vr_pick::JointMarks::default(),
            joint_slots: JointSlots::default(),
            theme: sign::ThemeWatch::default(),
            section: Section::Off,
            section_moves: None,
            clock: std::time::Instant::now(),
            times: FrameTimes::default(),
            shells: [1.0; 2],
            tint: ([1.0; 3], 0.0),
            sphere_tint: 0.0,
            undo_held: None,
            view_glide: None,
            view_idle: false,
            view_armed: true,
            view_click: None,
            view_label: None,
            view_anchor: None,
            view_candidate: None,
            origin_hover: [0.0; 3],
            origin_opened: false,
            origin_open: [0.0; 3],
            origin_seen: f64::NEG_INFINITY,
            origin_selected: None,
            origin_up: [2; 3],
            origin_up_next: [None; 3],
            origin_up_fade: [1.0; 3],
            origin_reopened: false,
            origin_plane_on: false,
            tip_shows: 1.0,
            tool_named: None,
            trigger_pull: 0.0,
            origin_snap: false,
            origin_trigger: false,
            origin_centre_press: false,
            origin_on_centre: false,
            origin_detail: 0.0,
            origin_near: false,
            gaze: None,
            controller_aim: None,
            face_edit: None,
            face_lit: None,
            sketch_hovered: None,
            sketch_lit: None,
            sketch_hold: None,
            pick_dwell: None,
            pick_ring: None,
            pick_lit_body: false,
            sketch_sphere: None,
            sketch_grip: false,
            save_question: None,
            question_down: [[false; ACTIONS]; 2],
            question_latch: false,
            question_way: 0,
            question_x_was: false,
            save_wait: None,
            file_wait: None,
            belt_dwell: None,
            belt_dwell_opened: false,
            belt_list_seen: 0.0,
            rollback: Rollback::default(),
            commit_x_was: false,
            model_hits: [None; 2],
            grip_holds: [None; 2],
            ring_normals: [None; 2],
            finish_watch: None,
            virtual_hands: remote::VirtualHands::default(),
            pull_off: pull_off::Gesture::default(),
            grab_sphere: grab_sphere::GrabSphere::default(),
            pictures: pictures::Pictures::default(),
            sketch_edit: sketch_edit::SketchEdit::default(),
            snap_centre: 0,
            snap_level: solidcraft_vr::scrub::Level::Normal,
            snap_moved: f64::NEG_INFINITY,
            display: display::Display::default(),
            arc_readout: arc_workings::Readout::default(),
            fits: [Fit::NONE; 2],
            arc_blur: false,
            arc_fade: 0.0,
            switches: switches::Switches::default(),
            drawing: false,
            arc_near: false,
            arc_cards: 0,
            narrow_fov: None,
        }
    }

    /// Whether a session is open: VR asked for and started (it may still wait for the headset).
    pub fn has_session(&self) -> bool {
        self.session.is_some()
    }

    /// Whether the host draws on the device the VR runtime made: a session was opened at the
    /// start, and may have ended since. A lost one can't be replaced from the same device setup,
    /// which names it (the desktop then closes and starts again, `watch_device`).
    pub fn runtime_device(&self) -> bool {
        self.runtime_device
    }

    /// What VR is doing.
    pub fn status(&self) -> &Status {
        &self.status
    }

    /// Frames are shown in the headset: [`Vr::frame`] waits for the headset's next one, which
    /// paces the host. Otherwise it returns at once, and a host with no window to pace it (the
    /// headset app) waits on its own.
    pub fn is_running(&self) -> bool {
        self.status == Status::Running
    }

    /// Why VR didn't start, in the user's language, for the start's own notice; `None` while it
    /// runs, waits, has ended or wasn't asked for. That notice takes the status line after the
    /// first frames, where `frame` already said it once (a recovery start hid it, #18712).
    pub fn start_failure(&self) -> Option<String> {
        matches!(self.status, Status::Failed(_)).then(|| self.status_text())
    }

    /// The status in the user's language.
    fn status_text(&self) -> String {
        use solidcraft_ui_text::{format, tr};
        let names = [("runtime", self.runtime.as_str()), ("headset", self.headset.as_str())];
        match &self.status {
            Status::Waiting => format("vr.status_waiting", &names),
            Status::Running => format("vr.status_running", &names),
            Status::Ended => tr("vr.status_ended").to_string(),
            Status::Off(found) => off_text(*found),
            Status::Failed(reason) if self.ran => format("vr.status_failed_draw", &[("reason", &reason.text())]),
            Status::Failed(reason) => format("vr.status_failed", &[("reason", &reason.text())]),
        }
    }

    /// One frame of the headset, at the headset's pace, from the window's logic (which runs also
    /// while the window is hidden; `ui_ran`: the window drew its UI since the last call, so this
    /// frame's design view is the one to show). Never fails: a session that does ends, says so,
    /// and leaves the window drawing as it always has.
    ///
    /// A host calls it once a frame, outside `Context::run_ui` and outside any lock of the
    /// renderer, after the last frame's picture was painted and submitted (the model is drawn from
    /// the scenes that painting uploaded) and before this frame's UI pass.
    pub fn frame(&mut self, app: &mut SolveApp, ctx: &egui::Context, rs: &egui_wgpu::RenderState, ui_ran: bool) {
        self.times = FrameTimes::default();
        // Preferences › XR › Disconnect: the session is asked to end; the next polls close it.
        if std::mem::take(&mut app.services.vr_disconnect)
            && let Some(session) = self.session.as_mut()
        {
            session.request_exit();
        }
        app.services.vr_connected = self.session.is_some();
        // The file window answers the app's file pickers while a session runs (`vr_files`); a
        // request it can no longer show is cancelled.
        solidcraft_ui_egui::vr_files::set_active(app, self.session.is_some());
        if self.session.is_none() {
            solidcraft_ui_egui::vr_files::cancel(app);
        }
        if self.session.is_some() {
            if let Err(error) = self.step(app, ctx, rs, ui_ran) {
                log::warn!("VR: {error}");
                solidcraft_engine::note!("SolidCraft VR: stopped: {error}");
                self.status = Status::Failed(Reason::of(&error));
                self.close(app);
            }
        } else {
            app.viewport.stereo.on = false;
        }
        let told = (self.status.clone(), app.preferences.language.clone());
        if self.told.as_ref() != Some(&told) {
            let _language = app.prepare_text(ctx);
            let text = self.status_text();
            // The status line once, when the status changes; Preferences in every language.
            if self.told.as_ref().is_none_or(|(status, _)| *status != self.status) && matches!(self.status, Status::Failed(_) | Status::Ended) {
                app.set_status(text.clone(), matches!(self.status, Status::Failed(_)));
            }
            app.services.vr_status = Some(text);
            self.told = Some(told);
        }
    }

    /// Where the last [`Vr::frame`] spent its time.
    pub fn times(&self) -> FrameTimes {
        self.times
    }

    /// How long a frame of the headset may take now: one period of the display at the rate it
    /// runs at (it follows a change of rate); `None` without a running session.
    pub fn frame_budget(&self) -> Option<std::time::Duration> {
        self.session.as_ref().filter(|_| self.status == Status::Running).and_then(solidcraft_xr::Session::frame_budget)
    }

    /// Let go of the session and everything made for it; the window draws on as ever.
    fn close(&mut self, app: &mut SolveApp) {
        app.viewport.stereo.on = false;
        app.services.vr_passthrough = None;
        app.services.vr_display = None;
        self.let_go(app);
        self.panel = None;
        self.options = options::Options::default();
        self.gpu = None;
        self.session = None;
        self.source = None;
        if self.status == Status::Running || self.status == Status::Waiting {
            self.status = Status::Ended;
        }
    }

    /// Nothing is held, pressed or pointed at any more (the headset was taken off, or the
    /// session ends): the model and the belt are let go, the Browser menu and the tool arc close (taking
    /// nothing), the Browser's window
    /// lets go of its press and its pointer, and what the rays and the window lit in the design
    /// (on the desktop too) goes out. The microphone closes first ([`Vr::hush`]).
    fn let_go(&mut self, app: &mut SolveApp) {
        self.hush();
        self.view_glide = None;
        self.grab.release();
        self.pointer.clear(app);
        self.design_pointer.leave(app);
        vr_point::touch(app, &self.design_pointer.picks, None);
        self.selecting.clear();
        if let Some(panel) = self.panel.as_mut() {
            panel.close(app);
        }
        self.window_hover = [None, None];
        self.window_pressed = [false, false];
        self.options.let_go(app);
        self.browser_frame.let_go();
        leave_arc(app, &mut self.arc);
        self.tool_card = None;
        self.browser_menu.let_go(app);
        self.belt.held = None;
        self.belt.hover = [None, None];
        self.grab_sphere.let_go();
        self.sketch_edit.let_go(app);
        self.scrub.let_go();
        self.handles.let_go();
        self.round.clear();
        self.sketch_draw.let_go_all();
        self.confirm.let_go();
        self.head_watch.pause();
    }

    /// The microphone closes, whatever holds it open, and nothing said to it counts: called wherever
    /// a frame ends before the controllers are read (the headset taken off, no frame to draw), since
    /// the button that holds it is not seen coming up then, and as the app closes. What held it holds
    /// nothing any more; the next hold opens it as ever.
    fn hush(&mut self) {
        self.spoken.close();
        self.tool_call.forget();
        self.trigger_call.forget();
        self.mic_hold.spend();
        (self.mic_open, self.mic_listens, self.size_hold) = (false, false, false);
        (self.mic, self.mic_turned, self.said_until) = (None, 0.0, 0.0);
        (self.value_held, self.value_tool, self.relation_row) = (None, None, None);
        (self.arc_left, self.voice_line, self.mic_stood) = (None, None, None);
    }

    /// The words a speech recogniser hears come through `words` from now on, each message what
    /// was said in one go: in a sketch the sizes in them go into the shape being drawn
    /// (`spoken_sizes`); a message says whether its words are settled (read at a pause or at the
    /// end), and until then they are only shown as they are said, or doubted, and then they count
    /// only as exactly a tool's name where one is listened for; its number is which opening of
    /// the microphone they were said in (the first is 1). An empty settled message says that nothing
    /// more comes of that opening (what waits for its words waits no longer). The recogniser runs on
    /// its own thread; the frame only reads what is there, and tells that thread through `listen`
    /// when to open the microphone (true: a press draws, or the right thumb is on its rest) and when
    /// to close it and read what was said (false). `level` is the microphone's level as that thread
    /// hears it (the bits of an `f32`, the root mean square of its sound), shown on the right
    /// controller while it is open.
    pub fn hear(
        &mut self,
        words: std::sync::mpsc::Receiver<(String, solidcraft_vr::spoken::Trust, u32)>,
        listen: std::sync::mpsc::Sender<bool>,
        level: std::sync::Arc<std::sync::atomic::AtomicU32>,
    ) {
        self.spoken.listen(words, listen, level);
    }

    /// The app is closing: the session is asked to end (for at most half a second, so a runtime
    /// that does not answer cannot hold the app open), then goes before the window's device does.
    pub fn shut_down(&mut self) {
        self.hush();
        if let Some(session) = self.session.as_mut() {
            session.request_exit();
            let until = std::time::Instant::now() + std::time::Duration::from_millis(500);
            while std::time::Instant::now() < until {
                match session.poll() {
                    Ok(solidcraft_xr::Status::Closed) | Err(_) => break,
                    Ok(_) => std::thread::sleep(std::time::Duration::from_millis(10)),
                }
            }
        }
        self.gpu = None;
        self.session = None;
    }

    /// Read the tool arc's 3D icons with `files` (the icons' folder: `icons.json` and its parts),
    /// beside the frame: until they are read and on the GPU, and for a tool without one, the arc
    /// shows the flat icons (docs/vr.md, "The tool arc's icons").
    pub fn load_icon_models(&mut self, files: IconFiles) {
        self.icon_reader = arc_icons::Reader::start(files);
    }

    /// Keys typed while a field of the window beside the belt has the keyboard's focus go to that
    /// field and not to the desktop's window: the desktop's keyboard types into the headset's
    /// dialogs (docs/vr-ergonomics.md, I7: a physical keyboard for text). Taken before the
    /// window's frame reads its input, so no shortcut of the window fires on them.
    pub fn take_keys(&mut self, raw: &mut egui::RawInput) {
        let belt_window = self.belt.window;
        // The belt's window first, else the Options window.
        let Some(panel) = self.panel.as_mut().filter(|p| belt_window && p.wants_keys()).or(self.options.keys()) else { return };
        let (keys, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut raw.events).into_iter().partition(|e| {
            matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Copy | egui::Event::Cut)
        });
        raw.events = rest;
        for key in keys {
            panel.give(key);
        }
    }

    /// One frame of the session, or why it cannot go on.
    ///
    /// Its order is who gets a button first. Each stage starts at a `// STAGE: <name>` line:
    /// `grep -n "STAGE:" crates/vr-ui/src/lib.rs` lists them with their lines. A new stage
    /// gets such a line; a new behaviour goes into the stage that owns its input.
    fn step(&mut self, app: &mut SolveApp, ctx: &egui::Context, rs: &egui_wgpu::RenderState, ui_ran: bool) -> Result<(), solidcraft_xr::Error> {
        let Some(session) = self.session.as_mut() else { return Ok(()) };
        // The viewport's pipelines could not be built: there is nothing to show the model with.
        if app.viewport.gpu_unavailable {
            return Err(solidcraft_xr::Error::Unsupported("the 3D view could not be set up on this graphics card".into()));
        }
        // Not before the viewport's pipelines are in use: they compile on a thread of their own,
        // and the runtime shares the device's queue from its first frame.
        if app.viewport.gpu.is_none() {
            self.hush();
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return Ok(());
        }
        let gpu = self.gpu.get_or_insert_with(|| Gpu::new(rs, session.format()));
        match session.poll()? {
            solidcraft_xr::Status::Closed => {
                solidcraft_engine::note!("SolidCraft VR: the session ended");
                self.status = Status::Ended;
                self.close(app);
                return Ok(());
            }
            solidcraft_xr::Status::Waiting => {
                app.viewport.stereo.on = false;
                self.status = Status::Waiting;
                self.let_go(app);
                self.display.pause();
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return Ok(());
            }
            solidcraft_xr::Status::Running => {}
        }
        self.status = Status::Running;
        self.ran = true;
        app.viewport.stereo.on = true;
        // The open sketch's selected curves in the headset's own colour for them (`sketch_edit`).
        app.viewport.stereo.sketch_selected = Some(sketch_edit::selected_colour());
        // This frame's design view; while the window is hidden it draws none, and the last one
        // stays. Once the window draws again, a frame without one (the start page) has none.
        if ui_ran {
            self.source = app.viewport.stereo.take();
        }
        let source = self.source.as_ref();
        // Waits for the headset's next frame: this is what paces the window while VR runs.
        let waiting = std::time::Instant::now();
        // STAGE: session poll, wait for the frame
        let Some(frame) = session.begin_frame()? else {
            self.hush();
            return Ok(());
        };
        self.times.waited = waiting.elapsed();
        // The controllers' rays where the settings move and turn them (once, before anything
        // reads the aims; not a scripted hand's own aim), then the hands scripted in their place
        // (`vr.hands`, `remote`).
        // The control mode first (`control_mode`): in mode B each real controller's trigger and
        // lower face button change places here, once, so everything after reads them swapped (a
        // scripted hand is given as what it does, and is not swapped).
        let raw = session.hands(&frame);
        self.trigger_pull = raw[Hand::Right.index()].trigger;
        self.left_pull = raw[Hand::Left.index()].trigger;
        let control = app.preferences.vr.control_mode;
        // STAGE: raw hands; control mode A/B swap
        let (swapped, mode_changed) = self.control_mode.apply(raw, control);
        // The right B held in a sketch is the left Y (`control_mode::BackHold`).
        let in_sketch = solidcraft_ui_egui::vr_sketch_edit::in_sketch(app);
        // The right B going down there with the left grip held and the Select tool in hand holds
        // Trim for as long as it is held (`SketchDraw::hold_trim`): no B to anything else, so
        // neither Back nor the hold that finishes the sketch. Without the grip it is B as ever.
        let mut swapped = swapped;
        // STAGE: left Y holds the Dimension tool (mode A, in a sketch)
        // In an open sketch in control mode A the left Y holds the Dimension tool (`sketch_edit`;
        // the left trigger did, which adds to the selection now): its press is then no Accept,
        // which the right B held still is. Decided as Y goes down, and so until it is let go;
        // not while the right trigger holds a drawing (X and Y step through the tools there),
        // nor with a dialog or a question open (Y is their OK).
        {
            let l = Hand::Left.index();
            let y = swapped[l].secondary;
            let was = std::mem::replace(&mut self.y_was, y);
            if y && !was {
                self.y_dimension = in_sketch
                    && control == settings::ControlMode::A
                    && !self.sketch_draw.holding()
                    && !solidcraft_ui_egui::vr_tools::dialog_open(app)
                    && self.save_question.is_none();
            }
            self.y_dimension &= y;
            if self.y_dimension {
                swapped[l].secondary = false;
            }
        }
        {
            let (l, r) = (Hand::Left.index(), Hand::Right.index());
            let b = swapped[r].secondary;
            // STAGE: right B + left grip: Trim hold
            // Read every frame, B up as well: a `b && !replace(..)` would skip the `replace`
            // while B is up, and so see no press after the first.
            let was = std::mem::replace(&mut self.trim_b_was, b);
            let pressed = b && !was;
            // (Not with something selected: B is the selection's then, grip or no grip.)
            if pressed && in_sketch && sketch_draw::trim_hold_on() && app.session.selection.is_empty() {
                let grip = swapped[l].squeeze.max(raw[l].squeeze);
                let select = self.sketch_draw.select_in_hand();
                if grip >= solidcraft_xr::input::RELEASE && select {
                    let state = self.sketch_draw.trim_hold_state(app);
                    let took = self.sketch_draw.hold_trim(app, true);
                    self.sketch_draw.note_trim(format!("left grip {grip:.2}: Trim held {took} ({state})"));
                    log::info!("VR: B with the left grip in a sketch: Trim held {took} ({state})");
                    // No B to anything else until let go, taken or not: with the left grip
                    // held, B never goes back or finishes the sketch.
                    self.trim_hold = true;
                    if took {
                        // What the Select tool's press was at ends where it is.
                        self.sketch_edit.let_go(app);
                        session.pulse(Hand::Right, Pulse::TICK);
                        self.pointer.say(r, solidcraft_ui_egui::vr_sketch_draw::name(app, solidcraft_ui_egui::vr_sketch_draw::TRIM));
                    } else {
                        session.pulse(Hand::Right, confirm::REFUSED);
                    }
                } else {
                    self.sketch_draw.note_trim(format!("left grip {grip:.2}, Select in hand {select}: B as ever"));
                }
            }
            self.trim_hold &= b;
            if self.trim_hold {
                swapped[r].secondary = false;
            } else {
                self.sketch_draw.hold_trim(app, false);
            }
        }
        // STAGE: right B tap / hold: delete, Accept
        // With something selected, B held deletes it and B let go at once clears the selection
        // (Back's); in a sketch with nothing selected, B held is the left Y. Elsewhere B is B as
        // it goes down.
        // It deletes where something is selected and B is nothing else's: no dialog, question,
        // menu, list or tool arc is open, no section plane is in the hand, Trim is not held; in
        // a sketch no shape is under way and the Dimension tool has nothing to take back first;
        // outside one no tool runs.
        let b_deletes = !app.session.selection.is_empty()
            && !solidcraft_ui_egui::vr_tools::dialog_open(app)
            && self.save_question.is_none()
            && self.hand_delete.is_none()
            && !self.browser_menu.holds(browser_menu::HAND)
            && arc_held(self.arc.as_ref()).is_none()
            && matches!(self.section, Section::Off)
            && self.relation_popup.is_none()
            && self.sketch_pick.is_none()
            && !self.trim_hold
            && if in_sketch {
                self.sketch_draw.picks_tools(app) && !self.sketch_draw.busy() && !self.sketch_edit.placing()
            } else {
                !solidcraft_ui_egui::vr_tools::tool_running(app)
            };
        // With the pointer resting on a dimension's value B is B as it goes down: it deletes that
        // dimension at once (`SketchEdit::back`), tapped or held, whatever is selected.
        let on_value = in_sketch && self.sketch_edit.on_value();
        let held = if on_value {
            None
        } else if b_deletes {
            Some(control_mode::Held::Delete)
        } else {
            in_sketch.then_some(control_mode::Held::Accept)
        };
        let (swapped, back_held) = self.back_hold.apply(swapped, held, self.clock.elapsed().as_secs_f64());
        match back_held {
            Some(control_mode::Held::Accept) => session.pulse(Hand::Right, Pulse::TICK),
            Some(control_mode::Held::Delete) => {
                let (said, pulse) = delete_selected(app, &mut self.sketch_edit, &mut self.hand_delete, in_sketch);
                if let Some(said) = said {
                    self.pointer.say(Hand::Right.index(), said);
                }
                session.pulse(Hand::Right, pulse);
            }
            None => {}
        }
        // STAGE: right A held: microphone, relation row
        // The relations the selection fits are not found again on every frame of a drag
        // (`SketchDraw::hold_relations`): told here, before the first to ask for them.
        self.sketch_draw.hold_relations(self.sketch_edit.live());
        // The right A held in a sketch opens the microphone for as long (`control_mode::MicHold`,
        // mode A, where speech is on): a tap of it is A still, once it is let go.
        // (Not while Select's stroke is dragged: A turns it from the box into the line.)
        // The relation list at the laser (`relation_popup`) goes away once the selection or the
        // design is no longer what it was opened on, the selection fits no relation, the sketch
        // closes, or Trim is held. While it shows, A is A as it goes down: no microphone.
        if self.relation_popup.as_ref().is_some_and(|popup| !in_sketch || self.trim_hold || !popup.holds(app) || !self.sketch_draw.relating(app)) {
            self.relation_popup = None;
        }
        // With a selection that fits a relation the hold lays the relations on the sketch
        // (`relation_row`), speech on or off: asked only as A is down (it is read as A goes
        // down).
        // With a tool's dialog open and the ray on one of its values (a handle on the model, or a
        // number of the tools window, as the frame before found it) A is a tap or a hold too, in
        // both control modes: let go it confirms the tool as ever, held longer than an ordinary
        // press (`control_mode::VALUE_HOLD_SECONDS`) it opens the microphone for that value
        // (`spoken_sizes::Aim`) and confirms nothing. Not where A is something else's: a question's,
        // the Browser menu's, the open arc's (as for the right B's Delete above).
        if swapped[Hand::Right.index()].primary && self.mic_hold.up() {
            let speaks = app.preferences.vr.speech
                && self.spoken.ready()
                && control_mode::handle_speaks()
                && solidcraft_ui_egui::vr_tools::confirmable(app)
                && self.save_question.is_none()
                && self.hand_delete.is_none()
                && !self.browser_menu.holds(browser_menu::HAND)
                && arc_held(self.arc.as_ref()).is_none()
                && matches!(self.section, Section::Off)
                && self.scrub.hand().is_none();
            self.value_held = speaks
                .then(|| pointed_value(self.window_hover[Hand::Right.index()], self.panel.as_ref(), &self.handles, Hand::Right.index()))
                .flatten();
            self.value_tool = solidcraft_ui_egui::vr_tools::active_tool(app);
        }
        // Its tool has ended under the hold (cancelled, confirmed at the desktop, another one open):
        // the microphone closes, what was said to it counts for nothing, and A is no press of
        // anything else until it is let go. (The ray may leave the value meanwhile.)
        if self.value_held.is_some()
            && !self.mic_hold.up()
            && !(solidcraft_ui_egui::vr_tools::confirmable(app) && solidcraft_ui_egui::vr_tools::active_tool(app) == self.value_tool)
        {
            if self.mic_open {
                self.spoken.cancel();
            }
            self.mic_hold.spend();
            self.value_held = None;
        }
        let mic_on = self.value_held.is_some()
            || (in_sketch
                && control == settings::ControlMode::A
                && !self.sketch_draw.stroking()
                && self.relation_popup.is_none()
                && (app.preferences.vr.speech || (swapped[Hand::Right.index()].primary && self.sketch_draw.relating(app))));
        let held_at = self.clock.elapsed().as_secs_f64();
        let hold = control_mode::hold_seconds(self.value_held.is_some());
        let (swapped, mic_open, mic_opened) = self.mic_hold.apply(swapped, mic_on, hold, held_at);
        let mic_closed = self.mic_open && !mic_open;
        self.mic_open = mic_open;
        // The relations on the sketch (`relation_row`): for as long as A is held and the
        // selection fits a relation they lie in a row through where the laser met the sketch;
        // once one is applied (said aloud) or the selection is another, the ones that fit now.
        // A let go applies the one lit; with none, or where something was said, a relation named
        // in the words read last is still applied for a moment ([`RELATION_SAID_SECONDS`]).
        // With the microphone in the row's middle the microphone listens only while that is
        // the one lit: the laser moved off it closes it, and what was being said is nothing
        // said (`SpokenSizes::cancel`).
        if mic_open {
            let offered = (in_sketch && self.value_held.is_none() && !self.trim_hold && !self.sketch_edit.live()).then(|| self.sketch_draw.relations_offered(app)).flatten();
            match (offered, self.relation_row.as_mut()) {
                (Some((list, _)), Some(row)) => {
                    if !row.holds(app) {
                        row.refresh(app, list);
                    }
                }
                (Some((list, _)), None) => self.relation_row = Some(relation_row::Row::open(app, list, app.preferences.vr.speech && self.spoken.ready())),
                (None, _) => self.relation_row = None,
            }
        } else {
            // Where something was said the words decide: the relation lit is not applied too.
            let chosen = self.relation_row.take().and_then(|row| row.choice()).filter(|_| !self.spoken.spoke());
            let picked = chosen.and_then(|id| self.sketch_draw.apply_picked(app, id, self.sketch_edit.live()));
            if let Some((said, applied)) = picked {
                self.pointer.say(Hand::Right.index(), said);
                session.pulse(Hand::Right, if applied { Pulse::TICK } else { confirm::NOTHING });
                self.said_until = 0.0;
            } else if mic_closed && self.mic_listens {
                self.said_until = held_at + RELATION_SAID_SECONDS;
            }
        }
        let mic_listens = mic_open && self.relation_row.as_ref().is_none_or(relation_row::Row::listens);
        if mic_open && self.mic_listens && !mic_listens {
            self.spoken.cancel();
            self.said_until = 0.0;
        }
        self.mic_listens = mic_listens;
        // While the row lies on the sketch, what the laser passes over under it is not lit.
        self.sketch_edit.quiet(self.relation_row.is_some());
        if mic_opened {
            // On a tool's value not the tick a confirm gives: this hold confirmed nothing.
            session.pulse(Hand::Right, if self.value_held.is_some() { control_mode::LISTENS } else { Pulse::TICK });
            // Opened with the sphere or the laser on a dimension or a curve, or with one or two
            // curves selected: the size said is that dimension's value, made where there is
            // none yet (`spoken_sizes::aim_at`); not with a shape under way, which takes it.
            // Opened on a value of the running tool: that one.
            let aim = self.value_held.clone().or_else(|| {
                (!self.sketch_draw.busy())
                    .then(|| spoken_sizes::aim_at(app, self.sketch_edit.dimension_on(), self.sketch_edit.curve_on()))
                    .flatten()
            });
            self.spoken.aim(aim);
        }
        // In an open sketch in mode A the left trigger held frees what is drawn or dragged of the
        // sketch's elements; pulled past [`SNAP_GRID_PULL`] the grid's steps snap it instead (and
        // only then is the left stick the grid's: below).
        let grid_at = solidcraft_vr::tune!(SNAP_GRID_PULL).clamp(0.05, 1.0);
        let grid_was = self.grid_pull;
        // STAGE: left trigger in a sketch: add, no snap, grid
        self.grid_pull = f64::from(self.left_pull) >= if self.grid_pull { grid_at * 0.85 } else { grid_at };
        let mode_a_sketch = in_sketch && control == settings::ControlMode::A;
        // The pull crossing that is felt in the left hand, where it means something: a short
        // pulse into the grid's snapping, a lighter one out of it.
        if mode_a_sketch && self.grid_pull != grid_was {
            session.pulse(Hand::Left, if self.grid_pull { Pulse::GRAB } else { Pulse::TICK });
        }
        let left_free = mode_a_sketch && swapped[Hand::Left.index()].trigger >= solidcraft_xr::input::RELEASE;
        // Held there it also adds to the selection, as the left grip does (the Shift of a
        // click): what the right hand's press takes joins what is selected, and its click on
        // nothing leaves that. (The Dimension tool it held is the left Y's now.)
        let sketch_adds = left_free;
        self.sketch_draw.adding(sketch_adds);
        let no_grid = mode_a_sketch && !self.grid_pull;
        // In an open sketch in mode B (`control_mode::SketchKeys`): the right trigger held is the
        // unit snap of what is drawn, dragged or changed (as the last frame left it), the left
        // trigger held keeps the point off the sketch's other elements, and X pressed while a
        // shape is drawn makes it construction geometry or normal again.
        let drawing_shape = self.sketch_draw.modifier().is_some();
        // STAGE: mode B sketch keys
        let (swapped, keys) = self.sketch_keys.apply(
            swapped,
            control == settings::ControlMode::B && in_sketch,
            drawing_shape || self.sketch_edit.snaps(),
            drawing_shape,
        );
        // The context menu (`context_menu`): the left menu button shows it and puts it away,
        // and while it shows the left stick is its own. (Held open or arranged with no tool
        // picker, the tool arc keeps the button.)
        let around = context_menu::Around {
            arc_held: self.arc.as_ref().is_some_and(|open| open.arc.is_open() && !open.arc.is_pinned()),
            arranging: self.arc.as_ref().is_some_and(|open| open.arc.is_open() && open.arc.is_pinned()),
            picker: self.arc.as_ref().is_some_and(|open| open.picker.is_some()),
            on_window: on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, Hand::Right.index()),
            sketch: self.sketch_draw.picks_tools(app),
            on_sketch: self.sketch_hovered.is_some(),
            selecting: self.sketch_draw.selecting(app),
            on_options: self.options.on(Hand::Left.index()) || self.options.on(Hand::Right.index()),
            at_head: self.pull_off.at_head(),
        };
        // STAGE: context menu (left menu button)
        let (swapped, context_asked) = self.context_menu.read(app, swapped, around, self.clock.elapsed().as_secs_f64());
        if context_asked.tick {
            session.pulse(Hand::Left, Pulse::TICK);
        }
        if context_asked.write {
            self.tune.write();
        }
        self.sketch_draw.free_of_geometry(keys.free_of_geometry || left_free);
        self.sketch_edit.free_of_geometry(keys.free_of_geometry || left_free);
        self.sketch_draw.free_of_grid(no_grid);
        self.sketch_edit.free_of_grid(no_grid);
        if keys.construction
            && let Some(on) = self.sketch_draw.toggle_construction(app)
        {
            let said = if on { "vr.item_construction" } else { "vr.item_normal" };
            self.pointer.say(Hand::Right.index(), solidcraft_ui_text::tr(said).to_string());
            session.pulse(Hand::Left, Pulse::TICK);
        }
        if mode_changed {
            // What a trigger held is not what holds it now: the roll-back's presses start again.
            self.rollback = Rollback::default();
        }
        // STAGE: aim offsets; scripted hands
        let (real, adjusted) = adjust_aims(swapped, &app.preferences.vr);
        self.pointer_adjust = adjusted;
        let hands = self.virtual_hands.apply(real, frame.eyes.as_ref(), self.transform.as_ref(), std::time::Instant::now());
        // The controllers' own models: read beside the frame when the VR software hands them out
        // (again when other controllers are picked up), placed every frame. Until they are read
        // the ones there were are drawn (a controller of the same kind is still drawn as one).
        if let Some(assets) = session.new_controller_models() {
            self.model_reader.start(assets);
        }
        if let Some(models) = self.model_reader.poll() {
            self.models = models;
        }
        // The tool arc's 3D icons, read beside the frame, sent to the GPU a slice a frame.
        if let Some(loaded) = self.icon_reader.poll() {
            log_arc_icons(app, &loaded);
            self.icons = Some(std::sync::Arc::new(loaded));
        }
        if let Some(loaded) = &self.icons {
            gpu.icons.send(rs, loaded);
        }
        let draws: Vec<controllers::Draw> = session
            .controller_models(&frame)
            .into_iter()
            .filter_map(|m| {
                let model = self.models.get(&m.cache)?.clone();
                let pose = solidcraft_vr::model::pose_matrix(&m.pose?)?;
                let places = model.places(&m.nodes);
                Some(controllers::Draw { key: (m.cache, m.hand.map(Hand::index)), model, pose, places })
            })
            .collect();
        // How VR is set to work, read every frame: a change in Preferences applies at once (read
        // settings are already at the current layout: `VrSettings::from_saved`).
        // A render scale saved as a percent of the recommended size (before 100 % was the
        // headset's panel) put on the panel's scale once, now the headset says what its
        // recommended size is of its panel: the same pixels.
        if app.preferences.vr.resolution_on_panel(session.recommended_share()) {
            log::info!("VR: the saved render resolution is now {:?} of the headset's panel", app.preferences.vr.resolution);
        }
        let set = app.preferences.vr.sane();
        // The standalone headset (nobody sees the window) draws the design Origin as its corner
        // widget where the settings ask for it (`origin_widget`): the view then leaves its own
        // planes and axes out and picks each plane's whole square. Otherwise as the window does.
        app.viewport.headset_origin = app.chrome_hidden && set.origin_style == settings::OriginStyle::Corner;
        // A face's automatic border only while its sketch is open (`switches::SKETCH_BORDER_OUTSIDE`).
        app.viewport.headset_hide_projected = app.chrome_hidden && !switches::sketch_border_outside();
        // Its planes picked at the widget's own size (`origin_widget::half`, at the model's scale:
        // set again once this frame's hands have moved the model).
        app.viewport.headset_origin_half = origin_widget::half(self.transform.map_or(0.0, |t| t.scale));
        // Each hand's controller where the user moved it (Preferences › XR › VR › Controllers):
        // its model, and what stands around it with it (`controller_fit`); the rays stay.
        self.fits = set.controllers.map(|c| controllers::fit_of(&c));
        self.arc_blur = set.arc_blur;
        let draws: Vec<controllers::Draw> = draws
            .into_iter()
            .map(|mut d| {
                if let Some(fit) = d.key.1.and_then(|i| self.fits.get(i)) {
                    d.pose = solidcraft_vr::model::mul(&d.pose, &fit.matrix());
                }
                d
            })
            .collect();
        app.services.vr_passthrough = Some(session.set_passthrough(set.passthrough));
        // The controllers' inputs for the Controller inputs view (`inputs`), as read this frame.
        // (The controller as it is: a real hand's trigger and button not swapped by mode B.)
        let mut shown = hands;
        for (i, hand) in shown.iter_mut().enumerate() {
            if self.virtual_hands.get(i).is_none()
                && let Some(real) = raw.get(i)
            {
                hand.trigger = real.trigger;
                hand.primary = real.primary;
            }
        }
        app.services.vr_controller_inputs.now = Some(inputs::inputs(&shown, session.interaction_profiles(), session.input_extensions()));
        // STAGE: pull-the-headset-off gesture
        // The "pull the headset off" gesture reads each hand's button (the grip, unless set
        // otherwise) before anything else does, where the hand is in the gesture's area beside
        // the head; while it holds the button, the rest of the frame reads it let go
        // (`pull_off`). While the right hand's grab sphere is on something of the design, the
        // grip is the sphere's (`select`).
        let right = Hand::Right.index();
        // A button that a handle on the model has is not the gesture's either. Nor is one that
        // goes on with the hand's ray on the belt or a window: it takes hold of that (the belt
        // at the top may stand in the gesture's area).
        let holds = [0, 1].map(|i| {
            let taken = self.window_pressed[i]
                || self.handles.holds_grip(i)
                || on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, i);
            pull_off::hand_holds(i, &self.buttons[i], &self.belt, self.section, self.arc.as_ref(), taken)
        });
        let touches = [false, self.grab_sphere.touching()];
        let gesture_now = self.clock.elapsed().as_secs_f64();
        let hands = pull_off::step(&mut self.pull_off, app, session, frame.eyes.as_ref(), hands, holds, touches, set.haptics, gesture_now);
        // The right trigger pulled all the way on a finished sketch (`sketch_pick`) is that
        // pull's until it is let go, and the right stick the list's while the list shows: the
        // rest of the frame reads them at rest.
        let (pick_trigger, pick_stick) = (hands[right].trigger, hands[right].stick);
        let hands = {
            let mut hands = hands;
            if self.sketch_pick_holds {
                if self.sketch_pick.is_none() && pick_trigger < solidcraft_xr::input::PRESS {
                    self.sketch_pick_holds = false;
                } else {
                    hands[right].trigger = 0.0;
                }
            }
            if self.sketch_pick.is_some() {
                hands[right].stick = [0.0; 2];
            }
            hands
        };
        // STAGE: haptics closure; live tuning poll
        let buzz = |session: &solidcraft_xr::Session, hand: Hand, pulse: Pulse| {
            session.pulse(hand, Pulse { amplitude: pulse.amplitude * set.haptics, ..pulse });
        };
        let now = self.clock.elapsed().as_secs_f64();
        self.tune.step(now);
        // STAGE: Control layout state
        // What each input does in the contexts the user is in, for the Control layout view
        // (`control_layout`): worked out only while the view shows, from the frame before.
        app.services.vr_control_layout.now = self.options.layout_shown().then(|| {
            control_layout::layout(&control_layout::State {
                mode_b: control == settings::ControlMode::B,
                question: self.save_question.is_some(),
                browser_menu: self.browser_menu.holds(Hand::Left.index()),
                context_menu: app.services.vr_context.shown,
                arc: arc_held(self.arc.as_ref()),
                arc_listens: app.preferences.vr.speech
                    && self.spoken.ready()
                    && tool_call::ToolCall::on()
                    && self.arc.as_ref().is_none_or(|open| arc_mic::listens(&open.arc))
                    && !solidcraft_ui_egui::vr_sketch_edit::in_sketch(app),
                arc_mic: match self.arc.as_ref().filter(|open| open.arc.is_open()) {
                    Some(open) => open.arc.on_mic(),
                    None => arc_mic::first(Hand::Right.index(), app.preferences.vr.speech && self.spoken.ready()),
                },
                trigger_calls: control == settings::ControlMode::A
                    && app.preferences.vr.speech
                    && self.spoken.ready()
                    && trigger_call::TriggerCall::on(),
                on_window: [0, 1].map(|i| on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, i)),
                scrub: self.scrub.hand(),
                pull: [0, 1].into_iter().find(|i| self.handles.pulls(*i)),
                dialog: solidcraft_ui_egui::vr_tools::confirmable(app),
                tool_running: solidcraft_ui_egui::vr_tools::tool_running(app),
                picks: solidcraft_ui_egui::vr_point::wanted(app),
                sketch: solidcraft_ui_egui::vr_sketch_edit::open(app).is_some(),
                select_tool: self.sketch_draw.selecting(app),
                trigger_adds: control == settings::ControlMode::A,
                quick_speak: app.preferences.vr.speech && self.spoken.ready() && sketch_edit::SketchEdit::quick_speak(),
                select_in_hand: self.sketch_draw.select_in_hand(),
                trim_tool: self.sketch_draw.trims(app),
                trim_hold: self.trim_hold,
                holding: self.sketch_draw.holding(),
                busy: self.sketch_draw.busy(),
                stroke: self.sketch_draw.stroke_boxed(),
                relating: self.sketch_draw.relating(app),
                relation_popup: self.relation_popup.is_some(),
                relation_row: self.relation_row.is_some(),
                variants: self.sketch_draw.picks_variants(app),
                sides: self.sketch_draw.sides_in_hand(app) && (control == settings::ControlMode::A || !self.sketch_draw.busy()),
                align: self.sketch_draw.angle_aligns(app) && control == settings::ControlMode::A,
                on_item: self.sketch_edit.touching(),
                on_value: self.sketch_edit.on_value(),
                moving: self.sketch_edit.live(),
                dimension_hold: self.sketch_edit.dimension_hold(),
                mic: self.mic_listens && app.preferences.vr.speech,
                speech: app.preferences.vr.speech,
                value_speaks: app.preferences.vr.speech && self.spoken.ready() && control_mode::handle_speaks(),
                grid_pull: self.grid_pull,
                origin_plane: self.origin_selected.is_some(),
                on_sketch: self.sketch_hovered.is_some(),
                sphere: self.grab_sphere.over().is_some(),
                idle: self.view_idle,
                selection: !app.session.selection.is_empty(),
                section: match self.section {
                    Section::Held(hand) => Some(hand),
                    Section::Off => None,
                },
                headset_hands: [solidcraft_vr::pull_off::both_hands(), true],
                headset_grip: solidcraft_vr::pull_off::Press::tuned().grip(),
                headset_trigger: solidcraft_vr::pull_off::Press::tuned().trigger(),
            })
        });
        let dt = (now - std::mem::replace(&mut self.last_frame, now)).clamp(0.0, 0.1);
        // STAGE: Browser menu takes X and the stick click
        // The Browser menu's buttons, before anything else reads them (`browser_menu`): the left
        // X shows and hides it, and while it is open the right A (accept) and B (close) and the
        // left trigger and stick are its own, read let go by the rest of the frame. X is not its
        // button where it is something else's: the next drawing tool while the right trigger
        // holds a shape (`sketch_draw`), a Fillet turned into a Chamfer while the right grip
        // pulls it (`round`), and while the tool arc is arranged (the menu is not shown then).
        // (And while the left hand pulls a handle: its X ends the pull, `Handles::commit`.)
        let x_else = self.sketch_draw.holding()
            || self.round.takes_x(&self.handles)
            || arc_held(self.arc.as_ref()).is_some_and(|(_, pinned)| pinned)
            || self.handles.pulls(Hand::Left.index());
        // The left stick's click shows the menu too, while no setting gives it an action.
        let left = Hand::Left.index();
        let click_bound = [&set.grab, &set.select, &set.put_back, &set.section, &set.undo, &set.redo, &set.tool_arc, &set.confirm, &set.back]
            .iter()
            .any(|binding| binding.reads(left, Input::StickClick));
        self.browser_menu.click_opens(!click_bound);
        let mut hands = self.browser_menu.take(hands, x_else);
        // STAGE: gaze pointer; sketch hands; display
        // The simulated eye-tracking pointer (Preferences › XR › VR › Experimental): the head's ray
        // (wandering within the tracker's accuracy where its error is simulated) in place of the
        // right hand's aim, here only, so everything that points with the right hand points with
        // the gaze, and with it off nothing else changes (`gaze`). Before the roll-back, which then
        // keeps the gaze's own history for a release.
        self.gaze = set.gaze_pointer.then(|| frame.eyes.as_ref().map(gaze::head_aim)).flatten();
        self.controller_aim = hands[Hand::Right.index()].aim;
        if let Some(true_aim) = self.gaze {
            let aim = if set.gaze_error { gaze::wandered(&true_aim, f64::from(set.gaze_accuracy), now) } else { true_aim };
            hands[Hand::Right.index()].aim = Some(aim);
        }
        // A trigger or a grip let go this frame: its hand as it was just before the finger began
        // to let go (`Rollback`), for everything its release commits.
        let hands = self.rollback.apply(hands, now);
        // In an open sketch in mode A the left stick is the grid's only while the left trigger is
        // pulled far enough for the grid (`grid_pull`); short of that it undoes and redoes as
        // anywhere (the sticks, below), and sets no level for what is drawn or dragged.
        let grid_stick = !(solidcraft_ui_egui::vr_sketch_edit::in_sketch(app) && set.control_mode == settings::ControlMode::A) || self.grid_pull;
        let sketch_hands = {
            let mut hands = hands;
            if !grid_stick {
                hands[Hand::Left.index()].stick = [0.0; 2];
            }
            hands
        };
        // The hands where they are held: the right controller's own aim even while the gaze points
        // for it (`gaze`). What stands at a hand is placed by these (its words, the readouts, the
        // tool arc and the tool ring, the tool in hand), never on the gaze.
        let mut held_hands = hands;
        if self.gaze.is_some() {
            held_hands[Hand::Right.index()].aim = self.controller_aim;
        }
        // The render resolution and the display rate as set, dynamic resolution fed with the
        // frame before's work (`display`).
        self.display.frame(session, &set, now, waiting, waiting + self.times.waited);
        app.services.vr_display = Some(self.display.offered(session));
        // The Origin widget's plane selected, outside a sketch and with no dialog (the app's own
        // selection: that plane alone): the tool ring shows as in a sketch, and a press on the
        // plane's square is the widget's (`sketch_draw`'s Watching): a drag opens a sketch there
        // and draws from where it went down, from the origin where the cursor snaps to it.
        let origin_plane = (app.viewport.headset_origin
            && !solidcraft_ui_egui::vr_sketch_edit::in_sketch(app)
            && !solidcraft_ui_egui::vr_tools::dialog_open(app))
        .then(|| match app.session.selection.as_slice() {
            [solidcraft_engine::Sel::Plane { name, feature: None }] => origin_widget::NAMES.iter().position(|n| n == name),
            _ => None,
        })
        .flatten();
        if origin_plane != self.origin_selected {
            // Another plane, or none: the others fold away again; none, the widget rests.
            self.origin_reopened = false;
            if origin_plane.is_none() && self.origin_selected.is_some() {
                self.origin_opened = false;
            }
            self.origin_selected = origin_plane;
        }
        self.sketch_draw.plane_ready(origin_plane.is_some());
        // STAGE: origin widget press
        let origin_press = origin_plane.filter(|_| !self.origin_reopened).zip(self.transform).zip(hands[Hand::Right.index()].aim).and_then(|((k, t), aim)| {
            let (from, way) = model_ray(&t, &aim)?;
            let half = origin_widget::half(t.scale);
            // The selected plane goes on past its square: a press anywhere the laser stops on it
            // is the widget's (where something else stops the laser first, it is that thing's).
            let at = origin_widget::on_square(k, from, way, half).or_else(|| origin_widget::on_plane(k, from, way).filter(|_| self.origin_plane_on))?;
            let [_, _, back] = aim.axes()?;
            let name = origin_widget::NAMES.get(k)?;
            let plane = solidcraft_engine::Sel::Plane { name: (*name).to_string(), feature: None };
            // On the centre: snapped to the origin exactly, the sketch's first point put down there
            // (the sketch's own snap ties it to its origin).
            if origin_widget::on_centre(aim.position, back.map(|v| -v), t.apply([0.0; 3])) {
                let to_origin = from.map(|v| -v);
                return Some((plane, [0.0; 3], (from, to_origin), true));
            }
            Some((plane, at, (from, way), false))
        });
        let snap = origin_press.as_ref().is_some_and(|p| p.3);
        if snap && !self.origin_snap {
            buzz(session, Hand::Right, Pulse::TICK);
        }
        self.origin_snap = snap;
        let origin_press = origin_press.map(|(plane, at, from, _)| (plane, at, from));
        // STAGE: closing a design with changes
        // A design asked to close with unsaved changes (`docs.closing`, the desktop's question,
        // which the headset cannot show): asked here instead (`SaveQuestion`).
        if let Some(doc) = app.docs.closing
            && self.save_question.is_none()
            && self.save_wait.is_none()
        {
            self.save_question = Some(SaveQuestion { doc, focus: 0 });
            buzz(session, Hand::Right, Pulse::TICK);
        }
        let asking = self.save_question.is_some();
        // STAGE: PHASE B: actions from the bindings, per hand; modules take their buttons
        let mut answers = [[false; ACTIONS]; 2];
        // The left trigger holding the Dimension tool in a sketch: the right laser's trigger picks
        // for it as the grab sphere's grip does, whatever tool is in hand (not over a shape or a
        // trim under way, which keep the trigger).
        let laser_dimensions = self.sketch_edit.dimension_hold() && !self.sketch_draw.holding();
        for hand in Hand::BOTH {
            let i = hand.index();
            let bindings = [&set.grab, &set.select, &set.put_back, &set.section, &set.undo, &set.redo, &set.tool_arc, &set.confirm, &set.back];
            for (button, binding) in self.buttons[i].iter_mut().zip(bindings) {
                *button = button.next(action_value(&hands[i], binding, i));
            }
            // While the question asks (and until every button is let go after it), the buttons
            // are its own: their presses answer it, and nothing else reads them.
            // (Presses read against the last frame's, replaced every frame: a button already held
            // as the question appears answers nothing until pressed again.)
            let down = self.buttons[i].map(|b| b.down);
            let was = std::mem::replace(&mut self.question_down[i], down);
            if asking || self.question_latch {
                answers[i] = std::array::from_fn(|k| down[k] && !was[k]);
                self.buttons[i] = Default::default();
            }
            // The card of a tool called by its name (`tool_card`): a Select press with the ray not on
            // it closes it. The press is never the card's: it goes on to what it is on.
            if self.tool_card.as_mut().is_some_and(|card| card.closes(i, action_value(&hands[i], &set.select, i))) {
                self.tool_card = None;
            }
            // The right grip pressed with the grab sphere on a finished sketch's line or point
            // (outside a sketch): that whole sketch is selected (with the left grip held, added or
            // taken out), and the press is that, until let go: it grabs nothing.
            if i == grab_sphere::HAND {
                if self.buttons[i][GRAB].pressed
                    && !self.sketch_grip
                    && let Some(id) = self.sketch_sphere.filter(|_| solidcraft_ui_egui::vr_sketch_edit::open(app).is_none())
                {
                    let add = self.selecting.adding(i);
                    solidcraft_ui_egui::vr_point::select_sel(app, solidcraft_engine::Sel::Feature { id }, add);
                    buzz(session, hand, Pulse::TICK);
                    self.sketch_grip = true;
                }
                if self.sketch_grip {
                    if self.buttons[i][GRAB].down {
                        self.buttons[i][GRAB] = Button::default();
                    } else {
                        self.sketch_grip = false;
                    }
                }
            }
            // The right trigger's press is the microphone's (`trigger_call`): the right A opens no arc
            // and accepts nothing until it is let go.
            if i == grab_sphere::HAND && self.trigger_call.takes() {
                for k in [CONFIRM, TOOL_ARC] {
                    self.buttons[i][k].pressed = false;
                }
            }
            // The right A while the right trigger or grip holds something whose release takes its
            // result (a drawing, a trim, a drag or a value's change of the sketch, the dimension
            // being placed, a pull of a handle): it takes it now, from this frame's pointer, and
            // the later release does nothing more. That press of A is no Accept, relation, Finish
            // or tool arc. The left X does the same for a pull the left hand holds.
            let mut commit = false;
            if i == grab_sphere::HAND && self.buttons[i][CONFIRM].pressed {
                let drawing = self.sketch_draw.commits();
                let editing = self.sketch_edit.commits();
                let pulling = self.handles.pulls(i);
                if drawing || editing || pulling {
                    commit = drawing;
                    if editing {
                        let add = self.selecting.adding(i) || sketch_adds;
                        self.sketch_edit.commit(app, add);
                    }
                    if pulling {
                        self.handles.commit(i);
                    }
                    for k in [CONFIRM, TOOL_ARC] {
                        self.buttons[i][k].pressed = false;
                    }
                    buzz(session, hand, Pulse::TICK);
                }
            }
            if i == Hand::Left.index() {
                let x = hands[i].primary;
                let x_was = std::mem::replace(&mut self.commit_x_was, x);
                if x && !x_was && self.handles.pulls(i) {
                    self.handles.commit(i);
                    buzz(session, hand, Pulse::TICK);
                }
            }
            // While a hand changes a number, the other hand's trigger is its snap: nothing else
            // reads it until it is let go (`number_scrub`).
            self.scrub.take_trigger(i, &mut self.buttons[i][SELECT]);
            // A press on a handle on the model, and while a hand pulls one its Select and Grab and
            // the other hand's Select (the snap), are the handle's: nothing else reads them. The
            // other hand's grip is left to the model (`handles`).
            let (mut select, mut grab) = (self.buttons[i][SELECT], self.buttons[i][GRAB]);
            self.handles.take(i, &mut select, &mut grab);
            (self.buttons[i][SELECT], self.buttons[i][GRAB]) = (select, grab);
            // The right trigger drawing a sketch, the left hand's trigger, X and Y with it, and
            // the right B ending a shape under way are the drawing's (`sketch_draw`).
            let draw = sketch_draw::Take {
                app,
                choice: self.pick_ring.as_ref().and_then(PickRing::choice),
                dimension: i == grab_sphere::HAND && laser_dimensions,
                commit,
                clicks: set.control_mode == settings::ControlMode::B,
                free: !on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, i)
                    && !self.handles.on(i)
                    && !holding_arc(self.arc.as_ref(), i)
                    && self.section != Section::Held(i),
                on_arc: holding_arc(self.arc.as_ref(), i),
                xy: bindings.map(|b| b.reads(i, Input::Primary) || b.reads(i, Input::Secondary)),
                design_hand: self.design_pointer.hand,
                select: action_value(&hands[i], &set.select, i),
                back: action_value(&hands[i], &set.back, i),
                widget: origin_press.clone(),
            };
            self.sketch_draw.take(i, &mut self.buttons[i], &hands[i], draw);
            // In an open sketch the right grip on a point, a curve or a dimension's value is the
            // sketch editing's until let go (it moves no model), and while it drags or changes a
            // value the left trigger is its snap: the left Select selects nothing (`sketch_edit`).
            if i == grab_sphere::HAND {
                let free = !on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, i)
                    && !holding_arc(self.arc.as_ref(), i)
                    && self.section != Section::Held(i);
                let ball = self.grab_sphere.ball().map(|(centre, _)| centre);
                let add = self.selecting.adding(i) || sketch_adds;
                self.sketch_edit.take_right_grip(app, &mut self.buttons[i][GRAB], ball, add, free);
                // With the Select tool in hand the trigger does with the ray what the grip does
                // with the sphere, on what the ray is on (`sketch_edit`); then it is no click
                // watched for a pull into Extrude (`sketch_draw`).
                // The same while the left trigger holds the Dimension tool, whatever tool is in
                // hand: the ray's press is its pick.
                let tool = self.sketch_draw.selecting(app) || laser_dimensions;
                let ray = tool.then(|| sketch_ray_ball(app, self.transform.as_ref(), hands[i].aim.as_ref())).flatten();
                if self.sketch_edit.take_right_trigger(app, &mut self.buttons[i][SELECT], ray.map(|(at, _)| at), add, free, tool) {
                    self.sketch_draw.drop_region();
                }
                // On none of the sketch's elements, the press is Select's stroke (`sketch_draw`):
                // dragged, it selects every curve its path crosses.
                self.sketch_draw.take_stroke(&mut self.buttons[i][SELECT]);
                // While the grip holds sketch geometry, the right trigger only snaps its drag.
                self.sketch_edit.take_right_select(&mut self.buttons[i][SELECT]);
            } else {
                // In an open sketch the left trigger is the Dimension tool's or the snap, never a
                // click in the design (the left hand has no ray there): only a press with its ray
                // on the belt, a window or Options, holding the section or the tool arc, is theirs.
                let open = solidcraft_ui_egui::vr_sketch_edit::open(app).is_some();
                let elsewhere = on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, i)
                    || holding_arc(self.arc.as_ref(), i)
                    || self.section == Section::Held(i);
                self.sketch_edit.take_left_select(&mut self.buttons[i][SELECT], open, elsewhere);
            }
            // The right grip pressed with its grab sphere on a corner, an edge, a face or a
            // profile selects that, and is that press's until let go: it holds no model, so a
            // model the left hand holds stays that hand's while a chain is gathered (`select`).
            if i == grab_sphere::HAND
                && self.selecting.sphere_grip(app, &mut self.design_pointer, &mut self.buttons[i][GRAB], self.grab_sphere.over(), now).is_some()
            {
                buzz(session, hand, Pulse::TICK);
            }
            // A grip held makes the other hand's Select add to the selection, and is the model's
            // grab (or the belt's, or a window's) as well, wherever the other hand's ray is
            // (`select`).
            self.selecting.take_grip(i, &self.buttons[i][GRAB]);
            if self.buttons[i][GRAB].pressed {
                buzz(session, hand, Pulse::GRAB);
            }
        }
        // STAGE: unsaved-changes question
        // The question about unsaved changes (`SaveQuestion`): the right stick left and right (or
        // the left's) step through its answers; the right A, the right trigger or the left X
        // answers the one shown; the right B or the left Y cancels.
        if let Some(question) = self.save_question.as_mut() {
            let (r, l) = (Hand::Right.index(), Hand::Left.index());
            let x = hands[r].stick[0].abs().max(hands[l].stick[0].abs());
            let push = if hands[r].stick[0].abs() >= hands[l].stick[0].abs() { hands[r].stick[0] } else { hands[l].stick[0] };
            let way: i8 = if x >= 0.6 { if push > 0.0 { 1 } else { -1 } } else { 0 };
            if way != 0 && way != self.question_way {
                question.focus = (question.focus as i64 + i64::from(way)).clamp(0, 2) as usize;
                buzz(session, Hand::Right, Pulse::TICK);
            }
            self.question_way = way;
            let x_was = std::mem::replace(&mut self.question_x_was, hands[l].primary);
            let answer = answers[r][CONFIRM] || answers[r][SELECT] || (hands[l].primary && !x_was);
            let cancel = answers[r][BACK] || answers[l][UNDO];
            let doc = question.doc;
            let focus = question.focus;
            if cancel || (answer && focus == 2) {
                self.save_question = None;
                app.docs.closing = None;
                self.pointer.say(r, solidcraft_ui_text::tr("vr.save_cancelled").to_string());
                buzz(session, Hand::Right, confirm::DID);
            } else if answer && focus == 1 {
                // Don't save: closed, the changes dropped.
                self.save_question = None;
                solidcraft_ui_egui::documents::close(app, doc, true);
                buzz(session, Hand::Right, confirm::DID);
            } else if answer {
                // Save, then close once the save has landed (`save_wait`).
                self.save_question = None;
                app.docs.closing = None;
                if doc != app.docs.active {
                    solidcraft_ui_egui::documents::switch(app, doc);
                }
                let name = match app.session.path.as_deref() {
                    Some(_) => {
                        solidcraft_ui_egui::toolbar::save(app);
                        app.session.save_as_name()
                    }
                    None => {
                        let name = unused_design_name(&app.session.save_as_name());
                        solidcraft_ui_egui::vr_files::save_quick(app, &name);
                        name
                    }
                };
                self.save_wait = Some((app.docs.active, app.session.uid, app.status.clone(), name.clone(), now, true));
                self.pointer.say(r, solidcraft_ui_text::format("vr.save_saving", &[("name", &name)]));
                buzz(session, Hand::Right, confirm::DID);
            }
            if self.save_question.is_none() {
                self.question_latch = true;
            }
        }
        // After the question, its buttons stay its own until every one is let go.
        if self.question_latch && self.save_question.is_none() && self.question_down.iter().flatten().all(|d| !d) {
            self.question_latch = false;
        }
        // A save the question asked for: once it has landed (nothing left unsaved), the design
        // closes; refused (the status line says why), it stays open and the hand says why.
        if let Some((doc, uid, before, name, started, closes)) = self.save_wait.clone()
            && !solidcraft_ui_egui::toolbar::saving(app)
        {
            let r = Hand::Right.index();
            let refused = app.status.clone().filter(|status| before.as_ref() != Some(status) && status.2).map(|(why, _, _)| why);
            if app.session.uid != uid {
                self.save_wait = None;
            } else if !app.session.is_dirty() && app.session.path.is_some() {
                self.save_wait = None;
                // The name it has now (its file's).
                let name = if name.is_empty() { app.session.save_as_name() } else { name };
                if closes {
                    solidcraft_ui_egui::documents::close(app, doc, true);
                    self.pointer.say(r, solidcraft_ui_text::format("vr.save_saved_closed", &[("name", &name)]));
                } else {
                    self.pointer.say(r, solidcraft_ui_text::format("vr.save_saved", &[("name", &name)]));
                }
            } else if refused.is_some() || now - started > SAVE_WAIT_SECONDS {
                // Refused, or it asked something first (moved parts to capture) and saved nothing.
                self.save_wait = None;
                self.pointer.say(r, solidcraft_ui_text::format("vr.save_failed", &[("why", &refused.unwrap_or_default())]));
                buzz(session, Hand::Right, confirm::REFUSED);
            }
        }
        let head = frame.eyes.as_ref().map(|[l, r]| [0, 1, 2].map(|k| (l.pose.position[k] + r.pose.position[k]) * 0.5));
        // STAGE: first placement; head jump; another design
        // The first frame with a model and a tracked head puts the model in front; so do "Put
        // back", another design opened or switched to, and the VR software recentring the room.
        // Asked for, it waits for a frame where it can be done.
        self.put_back |= session.recentred();
        // A headset's tracking settles just after a start: the head is then somewhere else, or
        // looks another way, from one frame to the next, and the belt (put in front on the first
        // frame) no longer faces the user. Until they touch anything, a head that jumps has the
        // belt and the model put in front again, as it then looks (`head_jump`).
        let looks = frame.eyes.as_ref().and_then(|e| e[0].pose.axes()).map(|[_, _, back]| back);
        let touching = self.buttons.iter().flatten().any(|b| b.down);
        if head_jumped(&mut self.head_watch, &mut self.belt, head.zip(looks), now, touching) && self.transform.is_some() {
            self.put_back = true;
        }
        let design = app.session.uid;
        // A section, a menu or a tool arc of another design's means nothing in this one. Closed
        // once, on the frame the design changes: an empty design is never placed, and comparing
        // with the placed one would close them on every frame in it.
        if self.section == Section::Off {
            self.section_moves = None;
        }
        if self.shown_design.is_some_and(|d| d != design) {
            self.section = Section::Off;
            leave_arc(app, &mut self.arc);
            self.browser_menu.close(app);
        }
        self.shown_design = Some(design);
        let place = [set.first_distance, set.first_size, set.first_drop].map(f64::from);
        if (self.transform.is_none() || self.put_back || self.design != Some(design))
            && let (Some(source), Some(eyes)) = (source, &frame.eyes)
            && let Some(placed) = first_placement(source, eyes, model_box(app), place)
        {
            self.grab.release();
            self.transform = Some(placed);
            self.design = Some(design);
            // The standard views take a fresh centre after this.
            self.view_anchor = None;
            if self.put_back {
                self.belt.put_back();
            }
            self.put_back = false;
        }
        let mode = solidcraft_vr::grab::Mode {
            two_hands: match set.two_hands {
                settings::TwoHands::ScaleMove => solidcraft_vr::grab::TwoHands::ScaleMove,
                settings::TwoHands::Equal => solidcraft_vr::grab::TwoHands::Equal,
                settings::TwoHands::Lead => solidcraft_vr::grab::TwoHands::Lead,
            },
            snap: set.snap_real_size,
        };
        // Grab on the belt (a bubble or its handle, pointed at or touched) moves the belt, not the
        // model; letting go leaves it there. Locked (its lock, as the settings keep it), the hand
        // holds it where it stands: it moves neither the belt nor the model (`belt`).
        self.belt.locked = set.belt_locked;
        // STAGE: belt grab
        let hand_frame = |i: usize| hands[i].grip.or(hands[i].aim).and_then(|p| Some((p.position, p.axes()?)));
        for i in 0..2 {
            let b = self.buttons[i];
            if b[GRAB].pressed
                && set.belt
                && self.belt.held.is_none()
                && (self.belt.hover[i].is_some() || (self.window_hover[i].is_some() && self.belt.window_place.is_none()))
                && let Some(frame) = hand_frame(i)
            {
                self.belt.grab(i, frame);
                buzz(session, Hand::BOTH[i], Pulse::GRAB);
            }
            if !b[GRAB].down && self.belt.held.is_some_and(|h| h.hand == i) {
                self.belt.held = None;
            }
        }
        // STAGE: window controls; world grab
        // The windows' controls (`window_frame`): their bars move them, their corners resize
        // them, their dots close them or open their More menu. Before the grab sphere and the
        // model's grab, which leave out a hand holding a window by Grab.
        let rays: [Option<window_frame::Ray>; 2] = hands.map(|h| h.aim.and_then(|a| a.axes().map(|[_, _, back]| (a.position, back.map(|v| -v)))));
        let back = frame.eyes.as_ref().and_then(|e| e[0].pose.axes()).map(|[_, _, back]| back);
        let selects = [self.buttons[0][SELECT], self.buttons[1][SELECT]];
        let grabs = [self.buttons[0][GRAB], self.buttons[1][GRAB]];
        match self.browser_frame.press(selects, grabs, rays, now) {
            Some(window_frame::Asked::Close) => {
                self.belt.window = false;
                self.belt.window_place = None;
            }
            Some(window_frame::Asked::InFront) => {
                if let (Some(head), Some(back)) = (head, back) {
                    let at = self.belt.at.unwrap_or_default();
                    self.belt.window_place = options::Place::in_front_of_belt(head, back, self.browser_frame.metres(), at);
                }
            }
            None => {}
        }
        self.options.controls(&mut self.belt, selects, grabs, rays, head, back, now);
        let window_grip = self.browser_frame.grip_hand().or(self.options.frame.grip_hand());
        let belt_hand = self.belt.held.map(|h| h.hand);
        if let Some(current) = &self.transform {
            // The hand on the tool arc holds nothing else: reaching along it moves no model. Nor
            // does a right grip that selected what its grab sphere is on: it reads let go here.
            let grips = Hand::BOTH.map(|hand| {
                let i = hand.index();
                hands[i]
                    .grip
                    .filter(|_| self.buttons[i][GRAB].down && belt_hand != Some(i) && window_grip != Some(i) && !holding_arc(self.arc.as_ref(), i))
            });
            self.transform = Some(self.grab.update_with(current, grips, mode));
        }
        // STAGE: standard views (right stick)
        // The right stick's standard views (`view_snap`). Only with nothing selected and nothing
        // else using the right stick: no sketch, no tool or dialog, the right grip not held, the
        // right ray on no window, Options or the belt, nothing pulled or changed, the right hand
        // not on the tool arc. Its click let go before VIEW_SNAP_HOLD_SECONDS turns the model to
        // the front, held that long to the back (at that moment); pushed left, right, up or down
        // past VIEW_SNAP_PUSH to the left, right, top or bottom view (once, until it comes back
        // near its middle). The model then glides to the view in front of the face, its seen side
        // square to the gaze, the view named at the hand; a grip taking hold stops the glide.
        'view: {
            use solidcraft_engine::geom::drawing_view::NamedView;
            use solidcraft_vr::view_snap::{self, Glide, ViewBasis};
            let r = Hand::Right.index();
            // A grip taking hold stops the glide where the model is.
            // A hand taking hold of the model moves it: the next view takes a fresh centre.
            if Hand::BOTH.iter().any(|h| self.buttons[h.index()][GRAB].down) {
                self.view_glide = None;
                self.view_label = None;
                self.view_anchor = None;
            }
            if let Some(glide) = self.view_glide.as_mut() {
                let (at, done) = glide.step(dt);
                if let Some(at) = at {
                    self.transform = Some(at);
                }
                if done {
                    self.view_glide = None;
                }
            }
            let idle = solidcraft_ui_egui::vr_sketch_edit::open(app).is_none()
                && app.session.selection.is_empty()
                && solidcraft_ui_egui::vr_tools::active_tool(app).is_none()
                && !solidcraft_ui_egui::vr_tools::tool_running(app)
                && !self.buttons[r][GRAB].down
                && !holding_arc(self.arc.as_ref(), r)
                && self.window_hover[r].is_none()
                && self.options.hover[r].is_none()
                && self.belt.hover[r].is_none()
                && self.belt.held.is_none()
                && self.scrub.hand().is_none()
                && !self.handles.pulling()
                // The Select other ring takes the right stick while it shows, and the question
                // about unsaved changes both sticks.
                && self.pick_ring.is_none()
                && self.save_question.is_none();
            self.view_idle = idle;
            // The model's middle (its shown bodies' box; a design with no body: what the view
            // shows), and where a view would put it now: the setting's distance plus the
            // bounding sphere's radius from the head, along the gaze turned down by the setting
            // (`view_snap::anchor`), so it clears the face by the setting in every view.
            let bounds = view_box(app);
            let pose = head.zip(frame.eyes.as_ref()).map(|(position, [left_eye, _])| Pose { position, orientation: left_eye.pose.orientation });
            self.view_candidate = match (idle, self.transform, bounds, pose.as_ref()) {
                (true, Some(current), Some(bounds), Some(pose)) => {
                    let away = f64::from(set.view_snap_distance) + view_snap::radius(bounds) * current.scale;
                    view_snap::anchor(pose, f64::from(set.view_snap_below), away)
                }
                _ => None,
            };
            let Some(hand) = hands.get(r) else { break 'view };
            let mut view = None;
            // A push past the threshold, once until the stick is back near its middle.
            let [x, y] = hand.stick.map(f64::from);
            let push = x.hypot(y);
            if push < 0.3 {
                self.view_armed = true;
            }
            if idle && self.view_armed && push > solidcraft_vr::tune!(VIEW_SNAP_PUSH) {
                self.view_armed = false;
                view = Some(if x.abs() > y.abs() {
                    if x > 0.0 { NamedView::Right } else { NamedView::Left }
                } else if y > 0.0 {
                    NamedView::Top
                } else {
                    NamedView::Bottom
                });
            }
            // The click: let go soon, the front; held, the back as the hold's time comes.
            match (hand.stick_click, self.view_click) {
                (true, None) if idle => self.view_click = Some((now, false)),
                (true, Some((at, false))) if now - at >= solidcraft_vr::tune!(VIEW_SNAP_HOLD_SECONDS).max(0.0) => {
                    self.view_click = Some((at, true));
                    view = idle.then_some(NamedView::Back);
                }
                (false, Some((_, fired))) => {
                    self.view_click = None;
                    if !fired && idle {
                        view = Some(NamedView::Front);
                    }
                }
                _ => {}
            }
            let Some(view) = view else { break 'view };
            let (Some(current), Some(bounds), Some(head), Some(candidate)) = (self.transform, bounds, head, self.view_candidate) else { break 'view };
            let basis = view.basis();
            let basis = ViewBasis { x: [basis.x.x, basis.x.y, basis.x.z], y: [basis.y.x, basis.y.y, basis.y.z] };
            // The centre kept from the last view while the head would put it within the
            // threshold of it (the model only turns about it); else where the head puts it now.
            let threshold = f64::from(set.view_snap_threshold);
            let anchor = match self.view_anchor {
                Some(kept) if threshold > 0.0 && between(kept, candidate) <= threshold => kept,
                _ => candidate,
            };
            let Some(to) = view_snap::target(&current, bounds, basis, head, anchor) else { break 'view };
            self.view_anchor = Some(anchor);
            let middle = [0, 1, 2].map(|k| (bounds[0][k] + bounds[1][k]) * 0.5);
            self.view_glide = Some(Glide::new(current, to, middle));
            let words = match view {
                NamedView::Front => "cmd.view_front",
                NamedView::Back => "cmd.view_back",
                NamedView::Top => "cmd.view_top",
                NamedView::Bottom => "cmd.view_bottom",
                NamedView::Left => "cmd.view_left",
                _ => "cmd.view_right",
            };
            // The view's name stands under the model where it lands (not at the hand: the eyes
            // are on the model), for a while ([`VIEW_LABEL_SECONDS`]), then fades.
            let radius = view_snap::radius(bounds) * to.scale;
            self.view_label = Some((solidcraft_ui_text::tr(words).to_string(), anchor, radius, now));
            buzz(session, Hand::Right, confirm::DID);
        }
        // The right hand's grab sphere, with the model where a hand has just moved it, so what
        // it is on is followed while the model turns. With nothing open it is a pointer: which
        // corner, edge, face or profile it is on is asked (`grab_sphere`, `select`).
        let entities = select::picking(vr_point::wanted(app), set.select_filter).then_some(set.select_filter);
        // In an open sketch its worker also finds the body corner or edge under the ball, for the
        // sketch to tie to (`sketch_edit` takes the answer); the frame never measures the bodies.
        let sphere = grab_sphere::Input {
            grip: hands[grab_sphere::HAND].grip,
            fit: self.fits[grab_sphere::HAND],
            transform: self.transform.as_ref(),
            dt,
            entities,
            sketch: self.sketch_edit.model_question(app),
        };
        // STAGE: grab sphere
        self.grab_sphere.step(app, sphere);
        // In an open sketch: the left trigger held from idle is the Dimension tool, the right grip's
        // press drags, picks or changes a value, and what the sphere is on of the sketch is asked
        // (`sketch_edit`). The left trigger pressed while the right hand draws, changes a number or
        // pulls a handle is that work's snap; with the left ray on a panel, the panel's click.
        let r = grab_sphere::HAND;
        let sketch_free = !on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, r)
            && !holding_arc(self.arc.as_ref(), r)
            && self.section != Section::Held(r);
        let l = Hand::Left.index();
        let left_on_panel = on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, l)
            || holding_arc(self.arc.as_ref(), l)
            || self.section == Section::Held(l);
        // (With Trim in hand the left trigger is Trim's: held, it deletes what Trim would trim.)
        let right_busy =
            self.scrub.hand().is_some() || self.handles.pulling() || self.sketch_draw.modifier().is_some() || self.sketch_draw.trims(app);
        // In an open sketch (only there) the sphere's size says what a press takes: at its
        // smallest the one thing it is on, at the next every point and curve in it together, at
        // the largest the closed shapes it is over too. Whatever is alone in it is taken at every
        // size.
        let choice = {
            use solidcraft_ui_egui::vr_sketch_edit::Choice;
            use solidcraft_vr::grab_sphere::Reach;
            match self.grab_sphere.reach() {
                Reach::Corners => Choice::One,
                Reach::Edges => Choice::PointsAndCurves,
                Reach::Faces => Choice::Everything,
            }
        };
        let laser_dimensions = self.sketch_edit.dimension_hold() && !self.sketch_draw.holding();
        let selecting = self.sketch_draw.selecting(app);
        let select_ray = if selecting || laser_dimensions {
            sketch_ray_ball(app, self.transform.as_ref(), hands[r].aim.as_ref())
        } else {
            None
        };
        // With Select in hand (never with a drawing tool), the right laser itself: the relations'
        // glyphs are picked on it first.
        let select_aim = hands[r].aim.filter(|_| selecting).and_then(|aim| aim.axes().map(|[_, _, back]| (aim.position, back.map(|v| -v))));
        // STAGE: sketch edit: sphere, Select laser, Dimension tool
        let edit_step = sketch_edit::Step {
            ball: self.grab_sphere.ball(),
            ray: select_ray,
            transform: self.transform.as_ref(),
            hands: &sketch_hands,
            free: sketch_free,
            head,
            now,
            choice,
            centre: self.snap_centre,
            busy: right_busy,
            left_on_panel,
            model: self.grab_sphere.sketch_answer().cloned(),
            aim: select_aim,
            // Only asked for while the relations near the hand alone stand.
            pointer: sketch_edit::near_only()
                .then(|| select_ray.or_else(|| sketch_ray_ball(app, self.transform.as_ref(), hands[r].aim.as_ref())))
                .flatten()
                .map(|(at, _)| at),
            dimension_key: (app.preferences.vr.control_mode == settings::ControlMode::A).then_some(self.y_dimension),
            speech: app.preferences.vr.speech && self.spoken.ready(),
            voiced: self.spoken.spoke(),
        };
        self.sketch_edit.step(app, edit_step);
        // STAGE: quick speak; microphone on a pointed value
        // The trigger held still on a curve or a dimension: the microphone opens for its size
        // (below, as the thumb's rest opened it), with no relations and no row; what is said
        // is that dimension's value, or makes the curve's dimension.
        // The same with the pointer resting on a dimension's value, nothing pressed: that
        // microphone closes once nothing was heard for a while, or with the first size heard
        // (below, where the words are read); the pointer gone from the value, what was not
        // read yet is nothing said.
        if self.sketch_edit.pointed_speak() {
            let voice = self.mic.is_some_and(|level| level > 0.05);
            if !self.pointed_speak || voice {
                self.pointed_heard = now;
            }
            if now - self.pointed_heard >= sketch_edit::SketchEdit::speak_quiet() {
                self.sketch_edit.pointed_done();
            }
        }
        let pointed = self.sketch_edit.pointed_speak();
        if self.pointed_speak && !pointed {
            self.spoken.cancel();
        }
        self.pointed_speak = pointed;
        let size_hold = self.sketch_edit.speaks();
        if !self.size_hold
            && let Some((dimension, curve)) = size_hold
        {
            let aim = spoken_sizes::aim_on(app, dimension, curve);
            self.spoken.aim(aim);
        }
        self.size_hold = size_hold.is_some();
        // The tool ring shows the Dimension tool in hand while the left trigger holds it.
        self.sketch_draw.dimension_held(self.sketch_edit.dimension_hold(), now);
        self.grab_sphere.on_sketch(self.sketch_edit.touching());
        let (pulse, said) = self.sketch_edit.felt();
        if let Some(pulse) = pulse {
            buzz(session, Hand::Right, pulse);
        }
        if let Some(said) = said {
            self.pointer.say(r, said);
        }
        // A profile or a flat face the right grip pressed on, pulled out of its plane: Extrude
        // starts on it, and the hand goes on pulling its arrow (`select`, `handles`).
        let ball = self.grab_sphere.ball().map(|(centre, _)| centre);
        // STAGE: pull into Extrude; Fillet by grip
        // An edge or a corner pulled off starts Fillet the same way (`round`).
        if self.selecting.pull_out(app, &mut self.handles, ball, self.transform.as_ref(), set.handles) {
            buzz(session, Hand::Right, Pulse::GRAB);
            self.round.began(app);
        }
        // An open Fillet or Chamfer: its Tangent Chain follows how many edges are picked, as the
        // headset's preset asks (`vr_handles`).
        self.handles.follow_chain(app, set.tangent_chain == solidcraft_ui_egui::vr_settings::TangentChain::Automatic);
        // Snapped to real size by a grab: a tick in both hands.
        let real_size = self.transform.is_some_and(|t| t.scale == room::REAL_SIZE);
        if real_size && !self.real_size && self.grab.holding() && set.snap_real_size {
            for hand in Hand::BOTH {
                buzz(session, hand, Pulse::TICK);
            }
        }
        self.real_size = real_size;
        // STAGE: scale shown; window Select; number scrub
        // Both hands scaling: the scale is shown (and for a while after).
        let both = self.buttons.iter().all(|b| b[GRAB].down) && self.grab.holding();
        if both {
            self.scaled_at = Some(now);
        }

        // How big the Browser's window is, in the window's points (what fits in it), and how its
        // picture is drawn: the pointer, the picture and its board all go by this.
        // Its size is the settings' until resized by a corner (`window_frame`), for this session.
        let browser_points = egui::vec2(set.browser_width, set.browser_width / belt::WINDOW_RATIO as f32);
        let browser_pm = f64::from(set.browser_height) / f64::from(browser_points.y);
        self.browser_frame.fit(browser_points, window_frame::BROWSER_MIN, window_frame::BROWSER_MAX, browser_pm);
        self.belt.window_size = Some(self.browser_frame.metres());
        let window = self.browser_frame.drawable();
        // Select on the Browser's window is its pointer's button, pressed and let go: down when
        // the first hand presses on it, up when the last one lets go.
        let pressed_before = self.window_pressed;
        for i in 0..2 {
            let b = self.buttons[i][SELECT];
            if b.pressed && self.window_hover[i].is_some() {
                self.window_pressed[i] = true;
            }
            if self.window_pressed[i] && !b.down {
                self.window_pressed[i] = false;
            }
        }
        if let Some(down) = panel::button_change(pressed_before, self.window_pressed)
            && let Some(panel) = self.panel.as_mut()
        {
            panel.press(down, now);
        }
        // Select on the Options window is its pointer's button as well.
        self.options.select([self.buttons[0][SELECT], self.buttons[1][SELECT]], now);
        // Select pressed on a number field of either window: the hand moving changes the number,
        // the other hand's stick picks the step and its trigger snaps to it, on the snapping's
        // centre's grid (`number_scrub`).
        let pressed_on: [Option<number_scrub::On>; 2] =
            std::array::from_fn(|i| match (self.buttons[i][SELECT].pressed, self.window_pressed[i], self.options.pressed[i]) {
                (true, true, _) => Some(number_scrub::On::Window),
                (true, false, true) => Some(number_scrub::On::Options),
                _ => None,
            });
        let felt = self.scrub.step(number_scrub::Step {
            enabled: set.number_scrub,
            window: self.panel.as_mut(),
            options: self.options.panel_mut(),
            pressed: pressed_on,
            select: [self.buttons[0][SELECT].down, self.buttons[1][SELECT].down],
            hands: &hands,
            back,
            centre: self.snap_centre,
            now,
        });
        for (hand, pulse) in Hand::BOTH.into_iter().zip(felt) {
            if let Some(pulse) = pulse {
                buzz(session, hand, pulse);
            }
        }
        self.asked.turn(app, &mut self.belt);
        // The belt this frame: what its items say, and where it stands.
        let belt_state = belt::State {
            designs: solidcraft_ui_egui::documents::tabs_info(app)
                .into_iter()
                .map(|(name, dirty)| if dirty { format!("{name} •") } else { name })
                .collect(),
            active: app.docs.active,
            passthrough: set.passthrough,
            passthrough_offered: session.passthrough() || app.services.vr_passthrough == Some(true),
            files: self.belt.files.as_ref().map(|files| files.iter().map(|f| f.name.clone()).collect()),
            pictures: self.belt.pictures,
            exports: self.belt.exports,
            reference: solidcraft_ui_egui::vr_pictures::any(app),
        };
        // The file window (`vr_files`) answered: the design the belt's Open chose starts opening;
        // a file it chose to save is watched until it is written, the design's own save as the
        // question's is (`save_wait`), anything else until the file is there (`file_wait`).
        if let Some((hand, words)) = belt_opened(app, &mut self.belt) {
            self.pointer.say(hand, words);
        }
        if let Some(picked) = solidcraft_ui_egui::vr_files::take_picked(app) {
            let asker = self.belt.asked_files.filter(|(serial, _)| *serial == picked.serial).map(|(_, hand)| hand);
            if asker.is_some() {
                self.belt.asked_files = None;
            }
            let hand = asker.unwrap_or(grab_sphere::HAND);
            if let Some(path) = picked.paths.first().filter(|_| picked.mode == solidcraft_ui_egui::vr_files::Mode::Save) {
                let file = std::path::Path::new(path);
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let design = file
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| solidcraft_engine::io::SAVED_DESIGN_EXTS.iter().any(|d| d.eq_ignore_ascii_case(e)));
                if design && self.save_wait.is_none() {
                    let stem = file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    self.save_wait = Some((app.docs.active, app.session.uid, picked.status.clone(), stem, now, false));
                    self.pointer.say(hand, solidcraft_ui_text::format("vr.save_saving", &[("name", &name)]));
                } else if !design {
                    self.file_wait = Some(FileWait { hand, path: path.clone(), status: picked.status.clone(), started: now, since: std::time::SystemTime::now(), looked: now });
                    self.pointer.say(hand, solidcraft_ui_text::format("vr.files_writing", &[("name", &name)]));
                }
            }
        }
        if let Some(wait) = self.file_wait.as_mut()
            && now - wait.looked >= FILE_LOOK_SECONDS
        {
            wait.looked = now;
            let busy = app.file_load.busy() || solidcraft_ui_egui::toolbar::saving(app);
            match file_news(wait, busy, app.status.as_ref(), now) {
                Some(Ok(words)) => {
                    self.pointer.say(wait.hand, words);
                    self.file_wait = None;
                }
                Some(Err(why)) => {
                    let hand = wait.hand;
                    self.file_wait = None;
                    if !why.is_empty() {
                        self.pointer.say(hand, why);
                        buzz(session, Hand::BOTH[hand.min(1)], confirm::REFUSED);
                    }
                }
                None => {}
            }
        }
        // A design File › Open is opening: the hand that picked it says how it goes, every frame
        // while it loads (beside the frames), and once whether it is in.
        if let Some((hand, words)) = belt::opening_news(&mut self.belt, app.file_load.features()) {
            self.pointer.say(hand, words);
        }

        // An OK asked for with Confirm (`confirm`) and answered since: its dialog closed, made
        // (said at the hand that asked), or refused it and stays, saying why (said there too,
        // with a short buzz). What Confirm and Back would do now is kept for `vr.state`.
        if let Some((i, answer)) = self.confirm.answer(app) {
            let said = match answer {
                confirm::Answer::Applied => solidcraft_ui_text::tr("vr.did_confirm").to_string(),
                confirm::Answer::Refused(why) => {
                    buzz(session, Hand::BOTH[i.min(1)], confirm::REFUSED);
                    why
                }
            };
            self.pointer.say(i, said);
        }
        self.confirm.see(app);
        // STAGE: belt state; file opening; Confirm answers; arc menu button
        // A menu button pressed while the tool arc is open (the left one, with the arc in the
        // right hand) pins it to be arranged, or arranged, keeps its layout and closes it: that
        // press shows no Browser menu (`arc_menu`, `browser_menu`).
        let arc_menus = self.arc.as_mut().map_or([None, None], |open| arc_menu(app, open, &hands));
        for (hand, said) in Hand::BOTH.into_iter().zip(&arc_menus) {
            if let Some(said) = said {
                buzz(session, hand, tool_arc::PIN_PULSE);
                self.pointer.say(hand.index(), said.clone());
            }
        }
        // STAGE: Finish Sketch result
        // A Finish Sketch that computed beside the frames: once it is done, a refusal it met (the
        // sketch still open, the status line saying why) is said at the right hand too.
        if let Some(before) = self.finish_watch.clone()
            && !model_busy(app)
        {
            if let Some((why, _, true)) = app.status.clone().filter(|now| before.as_ref() != Some(now))
                && solidcraft_ui_egui::vr_sketch_edit::open(app).is_some()
            {
                self.pointer.say(grab_sphere::HAND, why);
                buzz(session, Hand::Right, confirm::REFUSED);
            }
            self.finish_watch = None;
        }
        // STAGE: finished sketch under the ray: hover, hold, full pull
        // A finished sketch under the right ray with nothing open (`vr_sketch_draw::sketch_over`):
        // on its curves or points the whole sketch is lit (as a Browser row lights it); held, the
        // right A opens it for editing (below).
        {
            let r = grab_sphere::HAND;
            let ours = self.design_pointer.hand == r && self.design_pointer.reach.is_some();
            // The Select other ring's choice, where it shows one: a sketch or a region of one is
            // the sketch held A edits; a face or a body is none.
            self.sketch_hovered = match self.pick_ring.as_ref().and_then(PickRing::choice) {
                Some(solidcraft_engine::Sel::Feature { id }) => Some((id, true)),
                Some(solidcraft_engine::Sel::Profile { sketch, .. }) => Some((sketch, false)),
                Some(_) => None,
                None => ours.then(|| solidcraft_ui_egui::vr_sketch_draw::sketch_over(app)).flatten(),
            };
            // The grab sphere on a finished sketch's line or point: that whole sketch (lit, and
            // what its grip takes; `sketch_grip`). Not while it holds something or the model.
            self.sketch_sphere = self
                .grab_sphere
                .ball()
                .zip(self.transform.as_ref())
                .filter(|_| !self.buttons[r][GRAB].down || self.sketch_grip)
                .and_then(|((centre, radius), t)| {
                    let kept = sketch_edit::keep_touched_sketches();
                    solidcraft_ui_egui::vr_sketch_draw::sketch_touched(app, t.to_model(centre), radius / t.scale.max(1e-12), kept)
                });
            // The sketch pick list, while it shows (`sketch_pick`): the hand's height, the
            // controller's tilt and the right stick move through it; the trigger let go opens the
            // sketch of the row the hand is on, the right B puts the list away. It gives way to
            // anything else that opens.
            if self.sketch_pick.is_some() {
                let gone = solidcraft_ui_egui::vr_sketch_edit::open(app).is_some()
                    || solidcraft_ui_egui::vr_tools::confirmable(app)
                    || self.browser_menu.holds(browser_menu::HAND)
                    || holding_arc(self.arc.as_ref(), r);
                if gone {
                    self.sketch_pick = None;
                } else if self.buttons[r][BACK].pressed {
                    self.sketch_pick = None;
                    self.buttons[r][BACK] = Button::default();
                    buzz(session, Hand::Right, Pulse::TICK);
                } else if pick_trigger < solidcraft_xr::input::PRESS {
                    let chosen = self.sketch_pick.take().and_then(|pick| pick.choice());
                    if let Some(name) = chosen.and_then(|id| solidcraft_ui_egui::vr_browser_menu::edit_feature(app, id)) {
                        self.pointer.say(r, name);
                        buzz(session, Hand::Right, confirm::DID);
                    }
                } else if let Some(pick) = self.sketch_pick.as_mut() {
                    let at = hands[r].aim.or(hands[r].grip).map(|pose| pose.position);
                    let pointing = hands[r].aim.and_then(|pose| pose.axes()).map(|[_, _, back]| back.map(|v| -v));
                    if pick.step(at, pointing, f64::from(pick_stick[1]), dt) {
                        buzz(session, Hand::Right, Pulse::TICK);
                    }
                }
            }
            // The sketch of the list's row the hand is on is the one lit.
            let whole = match self.sketch_pick.as_ref().and_then(sketch_pick::SketchPick::choice) {
                Some(id) => Some(id),
                None => self.sketch_sphere.or(self.sketch_hovered.filter(|(_, whole)| *whole).map(|(id, _)| id)),
            };
            if whole != self.sketch_lit {
                if let Some(was) = self.sketch_lit.take()
                    && app.viewport.hover_feature == Some(was)
                {
                    app.viewport.hover_feature = None;
                }
                self.sketch_lit = whole;
            }
            // Lit again each frame: the hidden window's own panels put out a hovered feature they
            // did not light themselves (as the Browser menu's light does).
            if let Some(id) = self.sketch_lit {
                app.viewport.hover_feature = Some(id);
            }
            // Control mode B: the hold is the trigger's (the right A there), from its press on
            // the sketch, with nothing else under it (no dialog, belt or window), and only while
            // the hand stays where it pressed: moved on, the press is a pull or a drawing.
            let mode_b = set.control_mode == settings::ControlMode::B;
            let trigger = hands[r].trigger >= solidcraft_xr::input::PRESS;
            let pressed = trigger && !std::mem::replace(&mut self.sketch_hold_was, trigger);
            self.sketch_hold_was = trigger;
            if mode_b
                && pressed
                && self.sketch_hold.is_none()
                && solidcraft_ui_egui::vr_sketch_edit::open(app).is_none()
                && !solidcraft_ui_egui::vr_tools::confirmable(app)
                && !on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, r)
                && !self.buttons[r][GRAB].down
                && let Some((id, _)) = self.sketch_hovered
            {
                self.sketch_hold = Some((id, 0.0));
                self.sketch_hold_from = hands[r].aim;
            }
            let moved_on = mode_b
                && self.sketch_hold_from.zip(hands[r].aim).is_some_and(|(from, aim)| {
                    let moved = between(from.position, aim.position);
                    let turned = from.axes().zip(aim.axes()).map_or(0.0, |(a, b)| vector::dot(a[2], b[2]).clamp(-1.0, 1.0).acos().to_degrees());
                    moved > solidcraft_vr::tune!(SKETCH_HOLD_STILL_METRES) || turned > solidcraft_vr::tune!(SKETCH_HOLD_STILL_DEGREES)
                });
            // (Control mode A has no such hold: the right A on a finished sketch is A as anywhere
            // else, and the trigger opens the sketch by its own hold, below.)
            let holding = mode_b && trigger && !moved_on;
            let hold_seconds = sketch_hold_seconds();
            // The hold: still down, on toward editing; let go early, nothing.
            if let Some((id, held)) = self.sketch_hold.as_mut() {
                if holding && solidcraft_ui_egui::vr_sketch_edit::open(app).is_none() {
                    *held += dt;
                    if *held >= hold_seconds {
                        let id = *id;
                        self.sketch_hold = None;
                        // The press is no pull or drawing any more (control mode B).
                        if mode_b {
                            self.sketch_draw.let_go_all();
                        }
                        if let Some(name) = solidcraft_ui_egui::vr_browser_menu::edit_feature(app, id) {
                            self.pointer.say(r, name);
                            buzz(session, Hand::Right, confirm::DID);
                        }
                    }
                } else {
                    self.sketch_hold = None;
                }
            }
            // Control mode A: the trigger pulled all the way (`sketch_draw::SKETCH_ENTER_FULL`)
            // with the ray on a finished sketch opens that sketch for editing, the press no pull
            // or drawing any more; with several sketches under the ray there, the list of them
            // (`sketch_pick`), which opens the one chosen as the trigger is let go. Not once a
            // pull has started Extrude.
            // The same for the trigger held on the sketch [`SKETCH_EDIT_TRIGGER_SECONDS`] while
            // the press is neither a pull nor a drawing yet (`SketchDraw::press_decided`): the
            // hand has not gone far enough for either.
            // Neither opens it once the hand has gone further from where it pressed than a press
            // that opens a sketch may: the ray turned, or the hand moved.
            if pressed {
                (self.sketch_press_from, self.sketch_press_moved) = (hands[r].aim, false);
            }
            if let Some((from, aim)) = self.sketch_press_from.zip(hands[r].aim) {
                let moved = between(from.position, aim.position);
                let turned = from.axes().zip(aim.axes()).map_or(0.0, |(a, b)| vector::dot(a[2], b[2]).clamp(-1.0, 1.0).acos().to_degrees());
                self.sketch_press_moved |=
                    moved > solidcraft_vr::tune!(SKETCH_ENTER_STILL_METRES) || turned > solidcraft_vr::tune!(SKETCH_ENTER_STILL_DEGREES);
            }
            let stayed = !self.sketch_press_moved;
            let trigger_seconds = solidcraft_vr::tune!(SKETCH_EDIT_TRIGGER_SECONDS);
            let may_hold = !mode_b
                && trigger_seconds > 0.0
                && stayed
                && ours
                && solidcraft_ui_egui::vr_sketch_edit::open(app).is_none()
                && !solidcraft_ui_egui::vr_tools::confirmable(app)
                && !self.buttons[r][GRAB].down
                && !self.handles.pulling()
                && !self.sketch_draw.press_decided()
                && self.sketch_pick.is_none()
                && !self.sketch_pick_holds;
            if pressed
                && may_hold
                && self.sketch_hovered.is_some()
                && !on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, r)
                && !holding_arc(self.arc.as_ref(), r)
                && !self.browser_menu.holds(browser_menu::HAND)
            {
                self.sketch_trigger_hold = Some(0.0);
            }
            let mut held_long = false;
            if let Some(held) = self.sketch_trigger_hold.as_mut() {
                if trigger && may_hold {
                    *held += dt;
                    held_long = *held >= trigger_seconds.max(0.05);
                }
                if held_long || !(trigger && may_hold) {
                    self.sketch_trigger_hold = None;
                }
            }
            let full = sketch_draw::enter_full(pick_trigger);
            let full_was = std::mem::replace(&mut self.sketch_full_was, full);
            let clicked = (full && !full_was && stayed) || held_long;
            if clicked
                && !mode_b
                && ours
                && solidcraft_ui_egui::vr_sketch_edit::open(app).is_none()
                && !solidcraft_ui_egui::vr_tools::confirmable(app)
                && !on_interface(&self.belt, &self.window_hover, &self.options, &self.browser_frame, r)
                && !self.buttons[r][GRAB].down
                && !self.handles.pulling()
                && !holding_arc(self.arc.as_ref(), r)
                && !self.browser_menu.holds(browser_menu::HAND)
                && self.sketch_pick.is_none()
            {
                let sketches = sketches_under(&self.design_pointer.picks, self.sketch_hovered);
                let at = hands[r].aim.or(hands[r].grip).map(|pose| pose.position);
                let pointing = hands[r].aim.and_then(|pose| pose.axes()).map(|[_, _, back]| back.map(|v| -v));
                // STAGE: sketch pick list opens (full trigger on a finished sketch)
                let listed = at.zip(head).and_then(|(at, head)| sketch_pick::SketchPick::open(app, &sketches, at, pointing, head, back));
                if !sketches.is_empty() {
                    self.sketch_hold = None;
                    self.sketch_draw.let_go_all();
                    self.sketch_pick_holds = true;
                }
                match (listed, sketches.first().copied()) {
                    (Some(pick), _) => {
                        self.sketch_pick = Some(pick);
                        buzz(session, Hand::Right, tool_arc::OPEN_PULSE);
                    }
                    (None, Some(id)) => {
                        if let Some(name) = solidcraft_ui_egui::vr_browser_menu::edit_feature(app, id) {
                            self.pointer.say(r, name);
                            buzz(session, Hand::Right, confirm::DID);
                        }
                    }
                    (None, None) => {}
                }
            }
        }
        // STAGE: face edit (grip + trigger on a face)
        // Not in a sketch: the right grip pressed with the ray on a face of the model, then the
        // right trigger held for a moment, opens the feature that made the face for editing (its
        // dialog, as the Browser menu's Edit does). Let go earlier, nothing; a face of no such
        // feature (an imported body) takes nothing. The trigger does nothing else with the grip
        // held (Select is not a click while the grip holds).
        {
            let r = grab_sphere::HAND;
            let b = self.buttons[r];
            if !b[GRAB].down || solidcraft_ui_egui::vr_sketch_edit::open(app).is_some() || holding_arc(self.arc.as_ref(), r) {
                self.face_edit = None;
            } else if b[GRAB].pressed {
                let reach = self.design_pointer.reach.filter(|_| self.design_pointer.hand == r);
                // Past a finished sketch lying on the face, to the face behind it.
                let feature =
                    reach.and_then(|_| solidcraft_ui_egui::vr_point::face_under(app)).and_then(|hit| solidcraft_ui_egui::vr_browser_menu::face_feature(app, hit));
                // Armed, not counting: a trigger already down as the grip went down counts for
                // nothing until it is let go and pressed again.
                self.face_edit = feature.zip(reach).map(|(id, _)| (id, false, 0.0));
            }
            // The trigger going down on an armed face (the grip first, then the trigger): a light
            // tick, and its hold counts from here.
            if let Some((_, counting, _)) = self.face_edit.as_mut() {
                if b[SELECT].pressed {
                    *counting = true;
                    buzz(session, Hand::Right, Pulse::TICK);
                } else if !b[SELECT].down {
                    *counting = false;
                }
            }
            if let Some((id, counting, held)) = self.face_edit.as_mut() {
                let holds = *counting && b[SELECT].down;
                // Let go early, the cursor's ring springs back quickly.
                *held = if holds { *held + dt } else { (*held - dt * solidcraft_vr::tune!(FACE_EDIT_SPRING).max(0.1)).max(0.0) };
                // The trigger must be down: a hold time of zero then opens on the press itself, and
                // never on the grip alone.
                if holds && *held >= solidcraft_vr::tune!(FACE_EDIT_HOLD_SECONDS).max(0.0) {
                    let id = *id;
                    self.face_edit = None;
                    if let Some(name) = solidcraft_ui_egui::vr_browser_menu::edit_feature(app, id) {
                        self.pointer.say(r, name);
                        buzz(session, Hand::Right, confirm::DID);
                    }
                }
            }
            // While armed, the feature that would be edited is lit as a hovered Browser row lights
            // its faces (`ViewportState::hover_feature`); put out again once disarmed.
            let armed = self.face_edit.map(|(id, _, _)| id);
            if armed != self.face_lit {
                if let Some(was) = self.face_lit.take()
                    && app.viewport.hover_feature == Some(was)
                {
                    app.viewport.hover_feature = None;
                }
                if let Some(id) = armed
                    && app.viewport.hover_feature.is_none()
                {
                    app.viewport.hover_feature = Some(id);
                    self.face_lit = Some(id);
                }
            }
        }
        // STAGE: right A in a sketch; hand Delete
        // In a sketch (on a plane) the right A accepts and no tool arc opens: one open as the
        // sketch is entered closes with nothing taken.
        let sketching = solidcraft_ui_egui::vr_sketch_edit::in_sketch(app);
        if sketching
            && let Some(open) = self.arc.as_mut()
            && open.arc.is_open()
        {
            open.arc.dismiss();
        }
        // A Delete the right B held asked for outside a sketch (`HandDelete`): done once its check
        // is in; where it asks first, the question stands at the right hand until the right A
        // (delete) or B (keep everything) answers it, and that press does nothing else.
        if let Some(asked) = self.hand_delete.take() {
            use solidcraft_ui_egui::vr_browser_menu::{Deleting, answer_delete, deleting};
            let r = Hand::Right.index();
            self.hand_delete = match (asked, deleting(app)) {
                (asked, Deleting::Checking) => Some(asked),
                (HandDelete::Checking { status, undo, chosen }, Deleting::No) => {
                    let refused = app.status.as_ref().filter(|(now, _, error)| *error && status.as_ref() != Some(now)).map(|(why, ..)| why.clone());
                    let nothing = app.session.undo.len() == undo && app.session.selection.len() == chosen;
                    let (said, pulse) = match refused {
                        Some(why) => (why, confirm::REFUSED),
                        None if nothing => (solidcraft_ui_text::tr("vr.sketch_nothing_deleted").to_string(), confirm::REFUSED),
                        None => (solidcraft_ui_text::tr("vr.sketch_deleted").to_string(), confirm::DID),
                    };
                    self.pointer.say(r, said);
                    buzz(session, Hand::Right, pulse);
                    None
                }
                (HandDelete::Checking { .. }, Deleting::Asks(question)) => {
                    self.pointer.say(r, question);
                    buzz(session, Hand::Right, confirm::REFUSED);
                    Some(HandDelete::Asks)
                }
                (HandDelete::Asks, Deleting::Asks(question)) => {
                    let (delete, keep) = (self.buttons[r][CONFIRM].pressed, self.buttons[r][BACK].pressed);
                    if delete || keep {
                        answer_delete(app, delete && !keep);
                        for action in [CONFIRM, TOOL_ARC, BACK] {
                            self.buttons[r][action] = Button::default();
                        }
                        let said = if delete && !keep { "vr.sketch_deleted" } else { "vr.browser_menu_kept" };
                        self.pointer.say(r, solidcraft_ui_text::tr(said).to_string());
                        buzz(session, Hand::Right, confirm::DID);
                        None
                    } else {
                        self.pointer.say(r, question);
                        Some(HandDelete::Asks)
                    }
                }
                // Answered elsewhere (the Browser menu, the desktop's card).
                (HandDelete::Asks, Deleting::No) => None,
            };
        }
        for hand in Hand::BOTH {
            let i = hand.index();
            let b = self.buttons[i];
            let holds = b[GRAB].down;
            // STAGE: per-hand buttons: belt lock, tool arc, right A, relation list, section
            // The belt's lock turns on a whole click on it: Select pressed and let go with the ray
            // on it (`belt`). Kept with the VR settings, and said at the hand.
            if self.belt.lock_select(i, b[SELECT].down, b[SELECT].pressed) {
                app.preferences.vr.belt_locked = self.belt.locked;
                let said = if self.belt.locked { "vr.belt_locked" } else { "vr.belt_unlocked" };
                self.pointer.say(i, solidcraft_ui_text::tr(said).to_string());
                buzz(session, hand, Pulse::TICK);
            }
            // Letting go of the tool arc's button takes the tool under the hand and starts it, as
            // its button in the tools window does. Not held (rather than let go this frame): an
            // arc whose letting go was missed closes too. One pinned to be arranged stays open.
            if holding_arc(self.arc.as_ref(), i)
                && !b[TOOL_ARC].down
                && !arc_held(self.arc.as_ref()).is_some_and(|(_, pinned)| pinned)
                && let Some(open) = self.arc.as_mut()
            {
                // Something said to it: the words decide, and nothing is taken by hand yet
                // (`tool_call`; its last words come in a moment). What the hand was on is kept for
                // when they name no tool.
                let waits = i == grab_sphere::HAND && self.tool_call.let_go(self.spoken.spoke(), now);
                if waits {
                    self.arc_left = Some(Left::of(app, open));
                    open.arc.dismiss();
                }
                // The chosen card flies to where the drawing cursor is: as far along this
                // hand's ray as the design pointer stopped when the arc opened, else a little
                // ahead of the controller.
                let reach = open.reach.unwrap_or(ARC_FLY_AHEAD);
                let fly_to = hands[i]
                    .aim
                    .as_ref()
                    .and_then(|aim| Some((aim.position, aim.axes()?)))
                    .map_or([f64::NAN; 3], |(at, [_, _, back])| [0, 1, 2].map(|k| at[k] - back[k] * reach));
                let (taken, pulse) = if waits { (None, None) } else { take_arc(app, open, fly_to) };
                if let Some(pulse) = pulse {
                    buzz(session, hand, pulse);
                }
                if let Some((id, said, started)) = taken {
                    // Only one that could start is the arc's next focus: a refused one would
                    // open it on the same refusal.
                    if started {
                        self.arc_last = Some(id.to_string());
                    }
                    if started && id == SKETCH_DIMENSION {
                        self.sketch_edit.arm_dimension(app);
                    }
                    self.pointer.say(i, said);
                }
            }
            // Select acts as it is pressed; held, it opens nothing.
            let click = b[SELECT].pressed;
            // The tool arc's button pressed: the tab's tools stand in a row in front of the hand
            // (`vr_tools::arc_tools`, the tools window's own). Confirm comes first (`confirm`): while a dialog
            // with an OK is open its press asks for that OK and opens no arc, also where both are
            // on one input (the right A, out of the box).
            // In a sketch the right A is a plain press that accepts, the first that fits: an open
            // dialog's OK; the dimension being placed kept (`sketch_edit`); the relation in front
            // of the tool ring applied to the selection, whenever relations are on offer (the ring
            // popping out; `sketch_draw`); else nothing, a soft buzz. No tool arc opens there, and
            // it never finishes the sketch (the left Y and the right B held do).
            let right_a = i == grab_sphere::HAND && b[CONFIRM].pressed && !holding_arc(self.arc.as_ref(), i);
            // Asked for during a drag, the relation is applied once the drag ends.
            let dragging = self.sketch_edit.live();
            let queued = (i == grab_sphere::HAND && !dragging).then(|| self.sketch_draw.apply_queued(app)).flatten();
            if let Some((said, applied)) = queued {
                self.pointer.say(i, said);
                if applied {
                    buzz(session, hand, Pulse::TICK);
                }
            }
            let pressed = if sketching && i == grab_sphere::HAND {
                if right_a {
                    if let Some(popup) = self.relation_popup.take() {
                        // The relation list at the laser (`relation_popup`): the one in its
                        // frame is applied, and the list goes away.
                        match popup.choice().and_then(|id| self.sketch_draw.apply_picked(app, id, dragging)) {
                            Some((said, applied)) => {
                                self.pointer.say(i, said);
                                if applied {
                                    buzz(session, hand, Pulse::TICK);
                                }
                            }
                            None => buzz(session, hand, confirm::NOTHING),
                        }
                    } else if solidcraft_ui_egui::vr_tools::confirmable(app) && self.confirm.ask(app, i) {
                        buzz(session, hand, confirm::DID);
                    } else if let Some(said) = (!dragging).then(|| self.sketch_edit.confirm(app)).flatten() {
                        if !said.is_empty() {
                            self.pointer.say(i, said);
                        }
                        buzz(session, hand, confirm::DID);
                    } else if let Some((list, at)) =
                        (!dragging).then(|| self.sketch_draw.relations_offered(app)).flatten().filter(|(list, _)| list.len() > 1)
                    {
                        // More than one relation fits the selection: they are listed at the
                        // laser, the one in the ring's middle in the frame.
                        self.relation_popup = Some(relation_popup::Popup::open(app, list, at));
                        buzz(session, hand, Pulse::TICK);
                    } else if let Some((said, applied)) = self.sketch_draw.apply_relation(app, dragging) {
                        self.pointer.say(i, said);
                        if applied {
                            buzz(session, hand, Pulse::TICK);
                        }
                    } else {
                        buzz(session, hand, confirm::NOTHING);
                    }
                }
                confirm::Press::Nothing
            } else if right_a
                && !solidcraft_ui_egui::vr_tools::confirmable(app)
                && let Some(name) = origin_plane.and_then(|k| origin_widget::NAMES.get(k))
            {
                // The Origin widget's plane selected: A starts the sketch on it, nothing drawn.
                let (said, pulse) = sketch_on_plane(app, name);
                self.pointer.say(i, said);
                buzz(session, hand, pulse);
                confirm::Press::Nothing
            } else {
                match self.confirm.confirm_or_arc(app, i, &b, holding_arc(self.arc.as_ref(), i)) {
                    // No tool arc from either hand in a sketch.
                    confirm::Press::Arc if sketching => confirm::Press::Nothing,
                    pressed => pressed,
                }
            };
            if pressed == confirm::Press::Confirm {
                buzz(session, hand, confirm::DID);
            }
            // One menu at a time: no tool arc while the Browser menu is open (there the right A
            // accepts and is read let go here; this holds for an arc given another button too).
            if pressed == confirm::Press::Arc
                && self.arc.as_ref().is_none_or(|a| !a.arc.is_open())
                && !self.browser_menu.holds(browser_menu::HAND)
                && !holds
                && self.window_hover[i].is_none()
                && !self.window_pressed[i]
                && !self.options.on(i)
                && !self.browser_frame.on(i)
                && self.section != Section::Held(i)
                // Opened at the controller even while the gaze points for it (`gaze`).
                && let Some(aim) = held_hands[i].aim
            {
                // What a hand is on (this one's first) or the selection picks the arc's context
                // (`vr_arc_contexts`); with none, the tab the headset's tools window shows, where
                // one was chosen there.
                let parts = set.select_filter == vr_point::SelectFilter::Parts;
                let on = |h: usize| arc_hover(app, self.design_pointer.hand, &self.pointer.pointed, parts, h);
                let hover = on(i).or_else(|| on(1 - i.min(1)));
                let context = solidcraft_ui_egui::vr_arc_contexts::arc_context(app, hover.as_ref());
                let last = self.arc_last.as_deref();
                let mut tools = match context {
                    Some(context) => solidcraft_ui_egui::vr_tools::context_arc(app, context, ARC_ROW, tool_arc::MAX_COLUMN, last),
                    None => {
                        let window_tools = self.panel.as_mut().map(panel::Panel::tools_mut);
                        solidcraft_ui_egui::vr_tools::arc_tools(app, window_tools, ARC_ROW, tool_arc::MAX_COLUMN, last)
                    }
                };
                // A tab's arc ends in the presets' item: the arc's other layouts, a move away.
                if let Some(tab) = tools.tab {
                    tools.preset = solidcraft_ui_egui::vr_tools::add_presets(app, tab, &mut tools.items, &mut tools.entries, tool_arc::MAX_COLUMN);
                }
                let mut arc = ToolArc::new(arc_items(&tools.items), tools.focus, arc_workings::settings(&set.arc_tuning));
                let head_forward = frame.eyes.as_ref().and_then(|e| e[0].pose.axes()).map(|[_, _, back]| back.map(|v| -v));
                // The hand the arc follows is where the aim starts, ahead of the grip: where the
                // controller is reached from (`controller_fit::Controller::reach_from`). Where it
                // listens for a tool's name it opens on its microphone alone (`arc_mic`).
                let opened = if arc_mic::first(i, set.speech && self.spoken.ready()) {
                    arc.open_on_mic(&aim, &aim, head_forward)
                } else {
                    arc.open(&aim, &aim, head_forward)
                };
                if let Some(pulse) = opened {
                    buzz(session, hand, pulse);
                    let reach = self.design_pointer.reach.filter(|_| self.design_pointer.hand == i);
                    let mut open = ArcOpen::new(i, arc, tools.entries, reach);
                    (open.tab, open.custom, open.preset) = (tools.tab, tools.custom, tools.preset);
                    (open.context, open.hover) = (context, hover.filter(|h| h.context().is_some() && h.context() == context));
                    open.menu_was = hands.map(|h| h.menu);
                    self.arc = Some(open);
                }
            }
            if click && !holds && !holding_arc(self.arc.as_ref(), i) {
                if let Some((spot, _)) = self.belt.hover[i] {
                    let (unsaved, uid, before) = (app.session.path.is_none(), app.session.uid, app.status.clone());
                    // Where the head is from the model's middle, in the model's own directions: a
                    // reference picture goes behind the model as seen from there.
                    let from = self.transform.zip(head).map(|(t, head)| {
                        let middle = view_box(app).map_or(t.pivot, |[a, b]| [0, 1, 2].map(|k| (a[k] + b[k]) * 0.5));
                        let at = t.apply(middle);
                        t.direction_to_model([0, 1, 2].map(|k| head[k] - at[k]))
                    });
                    let said = belt_act(app, &mut self.belt, spot, i, &belt_state, from, &mut self.put_back);
                    // Save of a design with no file: watched until it lands, to say where it went
                    // (or why not), as the close question's save is (`save_wait`, not closing).
                    if unsaved
                        && app.session.uid == uid
                        && (solidcraft_ui_egui::toolbar::saving(app) || app.session.path.is_some())
                        && self.save_wait.is_none()
                    {
                        self.save_wait = Some((app.docs.active, uid, before, String::new(), now, false));
                    }
                    self.pointer.say(i, said);
                } else if self.window_hover[i].is_some() || self.window_pressed[i] || self.options.on(i) || self.browser_frame.on(i) {
                    // The window took it as its pointer's click.
                } else if self.section == Section::Held(i) {
                    // The plane in the hand placed: one more plane of the design's section, or
                    // the one it was taken up from, moved (`vr_section::place`). Refused (the
                    // section is full, the plane is one it has), it stays in the hand.
                    if let Some(placed) = held_plane(&hands, i).zip(self.transform).and_then(|((p, _), t)| p.to_model(&t)) {
                        match solidcraft_ui_egui::vr_section::place(app, placed.origin, placed.normal, self.section_moves) {
                            Ok(_) => {
                                self.section = Section::Off;
                                self.pointer.say(i, solidcraft_ui_text::tr("vr.section_placed").to_string());
                            }
                            Err(why) => self.pointer.say(i, why),
                        }
                    }
                } else if vr_point::wanted(app) {
                    // In the design: a click where the ray points, as the mouse's in the window
                    // (a tool's next point, a dialog's pick, a sketch's selection).
                    if let (Some(transform), Some(aim)) = (self.transform.as_ref(), hands[i].aim.as_ref()) {
                        self.design_pointer.click(app, i, transform, aim);
                    }
                } else {
                    // With nothing open: the corner, edge or face the ray is on joins the
                    // selection or leaves it, a second press straight after takes its whole
                    // part, and a press on nothing clears; with parts asked for, the part
                    // pointed at, as before (`select`).
                    let part = self.pointer.pointed[i].as_ref().map(|p| &*p.part);
                    // The Select other ring's choice, where it shows one.
                    self.selecting.choice = self.pick_ring.as_ref().and_then(PickRing::choice);
                    // The right one, pulled on all the way, listens for a tool's name for what it is
                    // on (`trigger_call`; not on a finished sketch, whose press opens it): what was
                    // selected before it is kept for that.
                    let calls = i == grab_sphere::HAND
                        && set.control_mode == settings::ControlMode::A
                        && set.speech
                        && self.spoken.ready()
                        && trigger_call::TriggerCall::on()
                        && self.sketch_hovered.is_none();
                    let was = calls.then(|| (app.session.selection.clone(), self.selecting.adding(i)));
                    let on = self.selecting.press(
                        app,
                        &mut self.design_pointer,
                        part,
                        i,
                        self.transform.as_ref(),
                        hands[i].aim.as_ref(),
                        set.select_filter,
                        now,
                    );
                    if let Some(((before, add), sel)) = was.zip(on) {
                        self.trigger_call.press(trigger_call::Pressed { sel, before, add }, trigger_call::design(app));
                    }
                }
                buzz(session, hand, Pulse::TICK);
            }
            // Put back, the section, Accept and redo, where the settings give them a button (not
            // with the hand on the tool arc: its other buttons pressed while reaching do nothing).
            // Undo is the left stick's (below). The button saved as Undo's (the left Y) is Accept:
            // an open feature dialog's OK, else the dimension being placed kept (as the right A
            // keeps it), else in a sketch the sketch finished, keeping what is drawn; else nothing.
            let in_sketch = solidcraft_ui_egui::vr_sketch_edit::open(app).is_some();
            // STAGE: put back; Section; Accept (left Y); Redo
            for (button, act) in [(PUT_BACK, Act::PutBack), (SECTION, Act::Section), (UNDO, Act::Undo), (REDO, Act::Redo)] {
                if b[button].pressed && !holding_arc(self.arc.as_ref(), i) {
                    if act == Act::Undo {
                        if self.relation_popup.take().is_some() {
                            // The relation list at the laser is put away (the right B held is
                            // this button too): nothing is finished.
                            buzz(session, hand, Pulse::TICK);
                        } else if solidcraft_ui_egui::vr_tools::confirmable(app) && self.confirm.ask(app, i) {
                            buzz(session, hand, confirm::DID);
                        } else if let Some(said) = self.sketch_edit.confirm(app) {
                            if !said.is_empty() {
                                self.pointer.say(i, said);
                            }
                            buzz(session, hand, confirm::DID);
                        } else if let Some(name) = origin_plane.and_then(|k| origin_widget::NAMES.get(k)) {
                            // The Origin widget's plane selected: the sketch started on it.
                            let (said, pulse) = sketch_on_plane(app, name);
                            self.pointer.say(i, said);
                            buzz(session, hand, pulse);
                        } else if in_sketch {
                            let (said, pulse) = finish_sketch(app, &mut self.finish_watch);
                            self.pointer.say(i, said);
                            buzz(session, hand, pulse);
                        } else {
                            buzz(session, hand, confirm::NOTHING);
                        }
                        continue;
                    }
                    let said = act_on(app, act, i, &mut self.section, &mut self.put_back);
                    self.pointer.say(i, said);
                    buzz(session, hand, Pulse::TICK);
                }
            }
            // STAGE: Back (right B) chain
            // Back, a press at a time, the first that applies: a shape under way ended (the
            // drawing took that press already, `sketch_draw`); with nothing selected what the
            // right grip holds deleted, else a dimension being placed taken back or the Dimension
            // tool disarmed (`sketch_edit`); an open dialog cancelled (`confirm`); in a sketch the
            // trigger draws in, the selection cleared, else the drawing tool put down
            // (`sketch_draw`); else the running tool stopped. It undoes nothing (the left stick
            // does). Not with the hand on the tool arc: arranging it, B takes a tool out.
            // With something selected B deletes nothing and clears the selection; held, it deletes
            // it (`delete_selected`, before any of this: `control_mode::BackHold`).
            // First of all the relation list at the laser is put away (`relation_popup`), with
            // nothing applied, deleted or unselected.
            // Before those: the section plane in a hand is put away, nothing placed.
            let away = b[BACK].pressed && matches!(self.section, Section::Held(_));
            if away {
                self.section = Section::Off;
                self.pointer.say(i, solidcraft_ui_text::tr("vr.section_off").to_string());
                buzz(session, hand, confirm::DID);
            }
            let unlisted = !away && i == grab_sphere::HAND && b[BACK].pressed && self.relation_popup.take().is_some();
            let right_b = !away && i == grab_sphere::HAND && b[BACK].pressed && !holding_arc(self.arc.as_ref(), i) && !unlisted;
            let unplaced = right_b.then(|| self.sketch_edit.back(app)).flatten();
            // Then, in a sketch the trigger draws in (with no dialog open, which goes first), the
            // selection cleared, else the drawing tool put down (`sketch_draw`).
            let dialog = solidcraft_ui_egui::vr_tools::dialog_open(app);
            let undrawn = (right_b && unplaced.is_none() && !dialog).then(|| self.sketch_draw.back(app)).flatten();
            if unlisted {
                buzz(session, hand, Pulse::TICK);
            } else if let Some(said) = unplaced.or(undrawn) {
                if !said.is_empty() {
                    self.pointer.say(i, said);
                }
                buzz(session, hand, confirm::DID);
            } else if b[BACK].pressed
                && !away
                && let Some((did, said)) = self.confirm.back(app, holding_arc(self.arc.as_ref(), i))
            {
                self.pointer.say(i, said);
                buzz(session, hand, did.pulse());
            } else if right_b && sketching {
                // Select in hand and nothing selected: nothing to go back from.
                buzz(session, hand, confirm::NOTHING);
            } else if right_b && !app.session.selection.is_empty() {
                // Nothing open and nothing to cancel: the selection cleared (a whole sketch picked
                // with the laser, a face…).
                solidcraft_ui_egui::vr_sketch_draw::clear_selection(app);
                buzz(session, hand, confirm::DID);
            }
        }
        // STAGE: Browser menu step
        // The Browser menu at the left hand (`browser_menu`): shown or hidden by its button (the
        // left X), it follows the hand, lights the item the hand is on, and does what the right A
        // accepts.
        let menu_step = browser_menu::Step { hands: &hands, head, back, holding: self.buttons[browser_menu::HAND][GRAB].down, dt };
        let menu_felt = self.browser_menu.step(app, menu_step);
        // One menu at a time: the Browser menu shown while the tool arc is open closes the arc
        // with nothing taken. Its button may still be held: letting it go then starts nothing
        // (the arc is no longer open), and it opens no new arc (while the menu is open it is the
        // menu's accept, read let go here until it is let go after the menu closed).
        if let Some(hand) = one_menu(self.browser_menu.holds(browser_menu::HAND), self.arc.as_mut()) {
            buzz(session, Hand::BOTH[hand], Pulse::TICK);
        }
        for (hand, pulse) in Hand::BOTH.into_iter().zip(menu_felt.pulses) {
            if let Some(pulse) = pulse {
                buzz(session, hand, pulse);
            }
        }
        if let Some(said) = menu_felt.said {
            self.pointer.say(browser_menu::HAND, said);
        }
        // The tool arc follows the hand holding it, and its cards animate while it is open or
        // closing; a hand not tracked this frame leaves the row where it is. Closed, it is gone.
        let lost = Pose { position: [f64::NAN; 3], ..Pose::IDENTITY };
        // A hand whose ray is on the Options window (the context menu shows there) works that
        // window, not the arc it arranges nor its tool picker.
        let on_options = [self.options.on(0), self.options.on(1)];
        let closed = self.arc.as_mut().is_some_and(|open| {
            // The hand is where the aim starts, as the arc opened on.
            let aim = held_hands[open.hand].aim.unwrap_or(lost);
            // Its tuning from the settings, live (Options › Tool arc).
            *open.arc.settings_mut() = arc_workings::settings(&set.arc_tuning);
            // While the tool picker is open the arc stands frozen as it was (no slide, turn, pick,
            // column or tick): only the ray on the picker is live.
            if open.picker.is_none()
                && let Some(pulse) = open.arc.update(dt, &aim, &aim)
            {
                buzz(session, Hand::BOTH[open.hand], pulse);
            }
            // Pinned to be arranged: the trigger or the arc's own button picks a tool up, drops it
            // and opens a "+"'s tool picker, B takes one out; two quick presses of the button make
            // the tool the hand is on the arc's home.
            // (A press that began on that window is the window's until let go.)
            let elsewhere = on_options.get(open.hand).copied().unwrap_or(false);
            open.elsewhere_press = hands[open.hand].trigger > tool_arc::TRIGGER_OFF && (elsewhere || open.elsewhere_press);
            let mut held = hands[open.hand];
            if elsewhere || open.elsewhere_press {
                (held.trigger, held.secondary) = (0.0, false);
            }
            if elsewhere {
                held.aim = None;
            }
            let held = &held;
            let button = self.buttons.get(open.hand).is_some_and(|b| b[TOOL_ARC].down);
            if let Some(pulse) = open.arc.edit(held.trigger, button, held.secondary) {
                buzz(session, Hand::BOTH[open.hand], pulse);
            }
            if let Some(item) = open.arc.homed() {
                buzz(session, Hand::BOTH[open.hand], Pulse::TICK);
                if let Some(name) = open.arc.items().get(item).and_then(|it| open.entries.get(it.id.as_str())).map(|e| e.label.clone()) {
                    self.pointer.say(open.hand, name);
                }
            }
            // STAGE: tool arc follows the hand; tool picker
            let (pulse, said) = picker_step(app, open, held, head, now, dt);
            if let Some(pulse) = pulse {
                buzz(session, Hand::BOTH[open.hand], pulse);
            }
            if let Some(said) = said {
                self.pointer.say(open.hand, said);
            }
            open.follow();
            !open.arc.visible()
        });
        if closed {
            self.arc = None;
        }
        // The favourite tools (`quick_tools`, where the settings turn them on): in a sketch the
        // right thumb sliding between the thumb rest and A puts the next favourite or the one
        // before in hand, and a double click of the right stick sets them. Read every frame.
        {
            use solidcraft_xr::input::Control;
            let r = Hand::Right.index();
            let sensors = hands[r].sensors;
            let read = quick_tools::Read {
                on: set.quick_tools
                    && quick_tools::offered()
                    && self.sketch_draw.picks_tools(app)
                    && !holding_arc(self.arc.as_ref(), r)
                    && self.save_question.is_none(),
                free: !self.sketch_draw.commits() && !self.buttons[r][GRAB].down,
                rest: sensors.is_on(Control::ThumbrestTouch),
                a: sensors.is_on(Control::PrimaryTouch),
                click: hands[r].stick_click,
                now,
            };
            let in_hand = self.sketch_draw.tool_shown(app);
            // STAGE: favourite tools (hidden)
            let did = self.quick.step(app, &mut self.sketch_draw, read);
            if let Some(said) = did.said {
                // A favourite put in hand: its name on the sketch ([`SURFACE_NAME`]), where that
                // is on.
                if self.sketch_draw.tool_shown(app) != in_hand {
                    self.pointer.said[r] = None;
                    self.tool_named = (solidcraft_vr::tune!(SURFACE_NAME) > 0.5).then_some((said, now));
                } else {
                    self.pointer.say(r, said);
                }
            }
            if let Some(pulse) = did.pulse {
                buzz(session, Hand::Right, pulse);
            }
        }
        // STAGE: speech holds
        // Speech (`spoken_sizes`, where the settings turn it on): the microphone is open while
        // the right trigger holds the press that starts a shape (no other press of it), and
        // while the right thumb is on its rest, anywhere; the belt's resting circle shows it
        // open, how loud what it hears is, and the words.
        {
            use solidcraft_xr::input::Control;
            let sensors = hands[Hand::Right.index()].sensors;
            let elsewhere = [Control::PrimaryTouch, Control::SecondaryTouch, Control::StickTouch].into_iter().any(|control| sensors.is_on(control));
            // The right A held in a sketch holds it open as the thumb's rest did (`mic_listens`:
            // with the microphone among the relations on the sketch, only while that is lit);
            // the rest itself no longer does, out of the box (`SPOKEN_THUMB_REST`).
            // The tool arc held open by the right hand's button outside a sketch listens for a
            // tool's name (`tool_call`), not while it is arranged; one that opened on its
            // microphone only while the hand is on that (`arc_mic`).
            let calls = set.speech
                && self.spoken.ready()
                && !sketching
                && arc_held(self.arc.as_ref()) == Some((grab_sphere::HAND, false))
                && self.arc.as_ref().is_some_and(|open| open.picker.is_none() && arc_mic::listens(&open.arc));
            let calls = self.tool_call.listens(calls, now);
            // The hand gone from the microphone into the row: what was said there counts for nothing,
            // and the next opening (the hand back on it) waits for none of it.
            if self.tool_call.holds() && self.arc.as_ref().is_some_and(|open| open.arc.is_open() && !arc_mic::listens(&open.arc)) {
                self.spoken.give_up();
            }
            // In control mode A (where a touch of the trigger is its press) the microphone opens
            // once the trigger is pulled all the way while it draws, and stays open until it is
            // let go; in mode B with the press that starts a shape, as before.
            let r = grab_sphere::HAND;
            // Outside a sketch a scripted hand's trigger counts as pulled as far as it is given
            // (`vr.hands`), so that press can be scripted; in one it never opened the microphone.
            let scripted = !sketching && self.virtual_hands.get(r).is_some();
            let pull = if scripted { hands[r].trigger } else { self.trigger_pull };
            let full = self.spoken.pulled(f64::from(pull), hands[r].trigger >= 0.5);
            // The same full pull of the press on the model, outside a sketch, listens for a tool's
            // name (`trigger_call`): the press is the microphone's from there until it is let go, and
            // no drag or pull comes of it.
            let did = if self.trigger_call.idle() {
                trigger_call::Did::Nothing
            } else {
                let free = set.speech
                    && self.spoken.ready()
                    && trigger_call::TriggerCall::on()
                    && set.control_mode == settings::ControlMode::A
                    && !sketching
                    && !vr_point::wanted(app)
                    && !solidcraft_ui_egui::vr_tools::dialog_open(app)
                    && !self.sketch_draw.holding()
                    && self.arc.as_ref().is_none_or(|open| !open.arc.is_open())
                    && !self.browser_menu.holds(browser_menu::HAND)
                    && self.save_question.is_none()
                    && self.hand_delete.is_none()
                    && self.sketch_pick.is_none()
                    && self.section != Section::Held(r);
                self.trigger_call.step(trigger_call::Read { free, down: self.buttons[r][SELECT].down, full, design: trigger_call::design(app), now })
            };
            match did {
                trigger_call::Did::Takes => self.sketch_draw.drop_press(),
                // Asked before the microphone closes, below: only then is it known.
                trigger_call::Did::LetGo if !self.tool_call.let_go(self.spoken.spoke(), now) => self.trigger_call.done(),
                // Nothing of it is read, so the next opening waits for nothing.
                trigger_call::Did::Short => self.spoken.give_up(),
                trigger_call::Did::Dropped => {
                    self.tool_call.forget();
                    self.spoken.give_up();
                }
                _ => {}
            }
            let pressed = self.trigger_call.takes();
            let rest = self.mic_listens
                || self.size_hold
                || calls
                || pressed
                || (spoken_sizes::SpokenSizes::thumb_opens() && sensors.is_on(Control::ThumbrestTouch));
            let elsewhere = elsewhere && !self.mic_listens && !self.size_hold && !calls && !pressed;
            let drawing = if set.control_mode == settings::ControlMode::A { full && self.sketch_draw.busy() } else { self.sketch_draw.pressing() };
            self.spoken.hold(set.speech && drawing, set.speech && rest, elsewhere, now);
            match self.arc.as_ref().filter(|_| calls).zip(calls.then(|| self.spoken.for_tools()).flatten()) {
                Some((open, opening)) => self.tool_call.hold(app, open, opening),
                None if self.trigger_call.listens() => {}
                None => self.tool_call.rest(),
            }
            if pressed && let Some(opening) = self.spoken.for_tools() {
                // Nothing shows until the pull has been held for a moment: it may be a firm click.
                self.spoken.unseen(!self.trigger_call.listens());
                if let trigger_call::Did::Listens(on) = did {
                    // It listens: felt, and seen over where the ray (or the grab sphere) was on it.
                    buzz(session, Hand::Right, control_mode::LISTENS);
                    let aim = hands[r].aim.as_ref();
                    let ball = self.grab_sphere.over().and_then(|_| self.grab_sphere.ball()).map(|(centre, _)| centre);
                    let reach = self.design_pointer.reach.filter(|_| self.design_pointer.hand == r);
                    let reach = reach.or(self.pointer.pointed[r].as_ref().map(|part| part.reach));
                    let at = ball.or_else(|| marks::ray_end(aim?, reach, f64::from(set.ray_length)));
                    self.trigger_call.stand(at);
                    let shown = solidcraft_ui_egui::vr_arc_contexts::ArcContext::of_sel(&on.sel)
                        .map(|context| solidcraft_ui_egui::vr_tools::context_arc(app, context, ARC_ROW, tool_arc::MAX_COLUMN, None).entries)
                        .unwrap_or_default();
                    let card = aim.zip(at).map(|(aim, at)| trigger_call::card_place(aim.position, at));
                    // An arc let go just before this waits for its words no more.
                    self.arc_left = None;
                    self.tool_call.hold_press(app, on, shown.iter().map(|entry| entry.id).collect(), card, opening);
                }
            }
            self.mic = self.spoken.level(now).filter(|_| !self.spoken.is_unseen());
            if let Some(open) = self.arc.as_mut() {
                open.mic = self.mic.filter(|_| calls);
            }
            match self.arc.as_ref().filter(|open| open.arc.on_mic()).and_then(|open| open.arc.stand()) {
                Some((at, _)) => self.mic_stood = Some(at),
                None if !self.tool_call.waits() => self.mic_stood = None,
                None => {}
            }
            self.mic_turned = self.spoken.turned(now);
        }
        // STAGE: sticks: windows, belt, snap level, tool ring, undo/redo, polygon sides, line alignment
        // The sticks. A hand holding the model leaves them as they are with nothing held: they
        // neither move nor turn it (the hands do that). Left and right undo and redo (when set).
        // Every stick is read every frame, so a push made while it did something else does not
        // count later.
        let flicks: [Option<Direction>; 2] = std::array::from_fn(|i| self.flicks[i].next(hands[i].stick));
        let mut stick_words: [Option<StickWords>; 2] = [None, None];
        // The stick of the hand on the tool arc does nothing while it reaches along it. Nor does
        // the stick of a hand changing a number (it would scroll the window under it): the other
        // hand's picks the number's step (`number_scrub`).
        let scrubbing = self.scrub.hand();
        // Nor do the sticks while a hand pulls a handle on the model: the other hand's picks the
        // pull's level (`handles`). The same while the right hand drags something of a sketch or
        // changes a dimension's value (`sketch_edit`).
        let pulling = self.handles.pulling() || self.sketch_edit.live();
        // The stick that sets the snapping: the other hand's of a pull, a number's change, a drag
        // or a drawing (`handles`, `number_scrub`, `sketch_edit`, `sketch_draw`), else the left one
        // while a sketch is open (off the windows, which it scrolls). Forward and back it holds the
        // level; its left and right move the snapping's centre a power of ten down and up, and so
        // undo and redo nothing.
        // Only while a value is altered: otherwise the left stick undoes and redoes (below), in a
        // sketch too.
        // Not the grid's (`grid_stick`, above), the left stick undoes and redoes in a sketch as
        // anywhere, but not under a drag or a value's change of the sketch still held (it does
        // nothing then).
        let sketch_edit_modifier = self.sketch_edit.modifier().filter(|_| grid_stick);
        let sketch_draw_modifier = self.sketch_draw.modifier().filter(|_| grid_stick);
        let edit_holds = !grid_stick && self.sketch_edit.live();
        let snap_hand = self.handles.modifier().or(self.scrub.modifier()).or(sketch_edit_modifier).or(sketch_draw_modifier);
        let picker_carried = self.arc.as_ref().and_then(|open| open.picker_frame.moving_hand());
        if let Some(h) = self.browser_frame.moving_hand().or(self.options.frame.moving_hand()).or(picker_carried) {
            // Carrying a window by its bar, its stick pushes it away or pulls it closer.
            let push = f64::from(hands[h].stick[1]);
            if push.abs() > 0.15 {
                let step = push * f64::from(set.push_speed) * dt;
                self.browser_frame.push(step);
                self.options.frame.push(step);
                if let Some(open) = self.arc.as_mut() {
                    open.picker_frame.push(step);
                }
            }
            stick_words[h] = Some(StickWords::vertical("vr.stick_away", "vr.stick_closer"));
        } else if let Some(h) = self.belt.held.map(|h| h.hand).filter(|_| !self.belt.locked) {
            // Holding the belt, its stick pulls it closer or pushes it away (not while locked).
            let push = f64::from(hands[h].stick[1]);
            if push.abs() > 0.15 {
                self.belt.push(push * f64::from(set.push_speed) * dt);
            }
            stick_words[h] = Some(StickWords::vertical("vr.stick_away", "vr.stick_closer"));
        } else {
            for hand in Hand::BOTH {
                let i = hand.index();
                // The question about unsaved changes takes both sticks (its answers).
                if self.save_question.is_some() {
                    continue;
                }
                // The right hand on the tool arc: its stick does nothing while it reaches along the
                // row. (The left stick undoes and redoes there as anywhere.)
                if holding_arc(self.arc.as_ref(), i) && i != Hand::Left.index() {
                    continue;
                }
                // A hand changing a number: its stick does nothing (the other hand's is its
                // modifier, below).
                if scrubbing == Some(i) {
                    continue;
                }
                // The stick that sets the snapping: flicked right its centre goes a power of ten
                // up, left one down (a buzz; at either end it stays).
                let snaps = snap_hand == Some(i);
                if snaps && let Some(centre) = centre_after(self.snap_centre, flicks[i]) {
                    self.snap_centre = centre;
                    self.snap_moved = now;
                    buzz(session, hand, number_scrub::LEVEL);
                }
                let snap_words = StickWords {
                    across: Some(["vr.stick_snap_finer", "vr.stick_snap_coarser"]),
                    vertical: Some(["vr.scrub_fine", "vr.scrub_large"]),
                };
                // A hand pulls a handle on the model or changes a number: the other hand's stick
                // held forward or back picks the level, and neither stick scrolls, undoes or redoes
                // meanwhile.
                if let Some(modifier) =
                    self.handles.modifier().or(self.scrub.modifier()).or(sketch_edit_modifier).or(edit_holds.then_some(Hand::Left.index()))
                {
                    if modifier == i && !edit_holds {
                        stick_words[i] = Some(snap_words);
                    }
                    // The right hand dragging something of the sketch: its own stick still goes
                    // through the relations over it (`sketch_draw`, below).
                    let relates = i == grab_sphere::HAND
                        && self.handles.modifier().is_none()
                        && self.scrub.modifier().is_none()
                        && self.sketch_draw.picks_tools(app);
                    if !relates {
                        continue;
                    }
                }
                // The right hand draws a sketch: the left stick held forward or back picks the
                // level (`sketch_draw`), and scrolls, undoes and redoes nothing meanwhile.
                if sketch_draw_modifier == Some(i) {
                    stick_words[i] = Some(snap_words);
                    continue;
                }
                // On the Browser's window, the stick's up and down scroll it; the left stick's left
                // and right still undo and redo (below).
                let mut scrolls = false;
                if self.window_hover[i].is_some() && !self.buttons[i][GRAB].down {
                    let push = hands[i].stick[1];
                    if push.abs() > 0.15
                        && let Some(panel) = self.panel.as_mut()
                    {
                        panel.scroll(push * WHEEL_SPEED * dt as f32);
                    }
                    stick_words[i] = Some(StickWords::vertical("vr.stick_scroll_up", "vr.stick_scroll_down"));
                    scrolls = true;
                } else if self.options.hover[i].is_some() && !self.buttons[i][GRAB].down {
                    // On the Options window, the same with that.
                    let push = hands[i].stick[1];
                    if push.abs() > 0.15 {
                        self.options.scroll(push * WHEEL_SPEED * dt as f32);
                    }
                    stick_words[i] = Some(StickWords::vertical("vr.stick_scroll_up", "vr.stick_scroll_down"));
                    scrolls = true;
                }
                if scrolls && i != Hand::Left.index() {
                    continue;
                }
                // The stick that sets the snapping (while a value is altered): its left and right
                // are the snapping's centre's (above), and undo and redo nothing.
                if snaps {
                    stick_words[i] = Some(StickWords::across("vr.stick_snap_finer", "vr.stick_snap_coarser"));
                    continue;
                }
                // In a sketch the trigger draws in, the right stick picks the drawing tool
                // (`sketch_draw`): left and right the kind of shape, and down and up the way of
                // drawing it while a shape is held or under way and for a moment after the stick
                // picked a tool (otherwise up and down size the grab sphere, below). The tool
                // chosen is said at the hand; the tool carousel stands over the stick, whatever
                // is selected (relations are the right A's, `relation_row`).
                // Up and down always pick the way of drawing now, but with the right grip held,
                // when they size the grab sphere (below).
                if i == grab_sphere::HAND
                    && let Some(popup) = self.relation_popup.as_mut()
                {
                    // The relation list at the laser: left and right go through it too.
                    let by = match flicks[i] {
                        Some(Direction::Left) => -1,
                        Some(Direction::Right) => 1,
                        _ => 0,
                    };
                    if by != 0 && popup.nudge(by) {
                        buzz(session, hand, Pulse::TICK);
                    }
                    stick_words[i] = Some(StickWords { across: Some(["vr.stick_relation_before", "vr.stick_relation_next"]), vertical: None });
                    continue;
                }
                if i == grab_sphere::HAND && self.sketch_draw.picks_tools(app) {
                    let gripped = self.buttons[i][GRAB].down;
                    let flick = flicks[i].filter(|f| !(gripped && matches!(f, Direction::Up | Direction::Down)));
                    if let Some(cmd) = flick.and_then(|flick| self.sketch_draw.flick(app, flick, now)) {
                        // Its name on the sketch ([`SURFACE_NAME`]), where that is on.
                        self.pointer.said[i] = None;
                        self.tool_named = (solidcraft_vr::tune!(SURFACE_NAME) > 0.5).then(|| (solidcraft_ui_egui::vr_sketch_draw::name(app, cmd), now));
                        buzz(session, hand, Pulse::TICK);
                    }
                    let ways = self.sketch_draw.picks_variants(app) && !gripped;
                    let across = ["vr.stick_tool_before", "vr.stick_tool_next"];
                    let vertical = ways.then_some(["vr.stick_way_next", "vr.stick_way_before"]);
                    stick_words[i] = Some(StickWords { across: Some(across), vertical });
                    continue;
                }
                // With nothing selected and nothing else on it, the right stick turns the model to
                // the standard views (`view_snap`): it undoes and redoes nothing then.
                if i == Hand::Right.index() && self.view_idle {
                    continue;
                }
                // The left stick's left and right undo and redo, a step a push (the stick back
                // near its middle before the next; held out, again after STICK_UNDO_REPEAT_DELAY
                // where that is set): the norm, its grip holding the model or not. The right
                // stick does neither.
                if i != Hand::Left.index() {
                    continue;
                }
                // With a polygon tool in hand its up and down are the polygon's number of sides
                // (`sketch_draw::sides_step`), one a push: said where the right hand's words go
                // (on the sketch, under its pointer).
                let sides_stick = !scrolls && self.sketch_draw.sides_in_hand(app);
                let more = match flicks[i] {
                    Some(Direction::Up) => Some(true),
                    Some(Direction::Down) => Some(false),
                    _ => None,
                };
                if let Some(more) = more.filter(|_| sides_stick)
                    && let Some(sides) = self.sketch_draw.sides_step(app, more)
                {
                    self.pointer.say(Hand::Right.index(), solidcraft_ui_text::format("vr.draw_sides", &[("sides", &sides.to_string())]));
                    buzz(session, hand, Pulse::TICK);
                }
                // With a line at a set angle under way, its up and down change how the line
                // ends with the point the laser snaps onto: level with it or plumb with it
                // (`sketch_draw::align_toggle`).
                let align_stick = !scrolls && self.sketch_draw.angle_aligns(app);
                if align_stick
                    && matches!(flicks[i], Some(Direction::Up | Direction::Down))
                    && let Some(level) = self.sketch_draw.align_toggle(app)
                {
                    let said = if level { "vr.draw_align_level" } else { "vr.draw_align_plumb" };
                    self.pointer.say(Hand::Right.index(), solidcraft_ui_text::tr(said).to_string());
                    buzz(session, hand, Pulse::TICK);
                }
                let mut act = match flicks[i] {
                    Some(Direction::Left) => Some(false),
                    Some(Direction::Right) => Some(true),
                    _ => None,
                };
                let [x, y] = hands[i].stick;
                let held_out = x.abs() >= solidcraft_vr::flick::OUT && x.abs() > y.abs();
                match (act, self.undo_held) {
                    (Some(redo), _) => self.undo_held = Some((redo, now, false)),
                    (None, Some((redo, at, again))) if held_out && (x > 0.0) == redo => {
                        let delay = solidcraft_vr::tune!(STICK_UNDO_REPEAT_DELAY);
                        let wait = if again { solidcraft_vr::tune!(STICK_UNDO_REPEAT_EVERY).max(0.05) } else { delay };
                        if delay > 0.0 && now - at >= wait && app.applying.is_none() {
                            act = Some(redo);
                            self.undo_held = Some((redo, now, true));
                        }
                    }
                    (None, Some(_)) if !held_out => self.undo_held = None,
                    _ => {}
                }
                if let Some(redo) = act {
                    let said = act_on(app, if redo { Act::Redo } else { Act::Undo }, i, &mut self.section, &mut self.put_back);
                    self.pointer.say(i, said);
                    buzz(session, hand, Pulse::TICK);
                }
                // On a window its up and down scroll it meanwhile.
                let vertical = scrolls
                    .then_some(["vr.stick_scroll_up", "vr.stick_scroll_down"])
                    .or(sides_stick.then_some(["vr.stick_sides_fewer", "vr.stick_sides_more"]))
                    .or(align_stick.then_some(["vr.stick_align_other", "vr.stick_align_other"]));
                stick_words[i] = Some(StickWords { across: Some(["vr.menu_undo", "vr.menu_redo"]), vertical });
            }
        }
        // The level the snapping's stick holds now, for the number over it.
        self.snap_level = match snap_hand {
            Some(h) => solidcraft_vr::scrub::Level::of_stick(self.snap_level, hands[h].stick[1]),
            None => solidcraft_vr::scrub::Level::Normal,
        };
        // The right stick's up and down size the grab sphere only while the right grip is held,
        // and then while they do nothing else: no hand moves the belt or a window with them, no
        // window scrolls with them (none of that wrote a word for them), no handle or sketch drag
        // is pulled, and the hand is not on the tool arc. Its left and right still undo and redo.
        let r = grab_sphere::HAND;
        let sizing = stick_words[r].is_none_or(|w| w.vertical.is_none())
            && self.buttons[r][GRAB].down
            && !holding_arc(self.arc.as_ref(), r)
            && scrubbing != Some(r)
            && !pulling;
        // STAGE: grab sphere size (stick)
        if let Some(pulse) = self.grab_sphere.stick(hands[r].stick[1], dt, sizing) {
            buzz(session, Hand::Right, pulse);
        }
        if sizing {
            stick_words[r] = Some(StickWords {
                vertical: Some(["vr.sphere_smaller", "vr.sphere_bigger"]),
                ..stick_words[r].unwrap_or(StickWords { across: None, vertical: None })
            });
        }
        // STAGE: section plane
        // Section Analysis started in the headset (the tools, the tool arc, Edit on a plane of
        // the Browser menu's Analysis): its plane goes into the right hand (`vr_section`).
        if let Some(wanted) = solidcraft_ui_egui::vr_section::take(app) {
            use solidcraft_ui_egui::vr_section::Wanted;
            self.section = Section::Held(grab_sphere::HAND);
            self.section_moves = match wanted {
                Wanted::Move(id) => Some(id),
                Wanted::New => None,
            };
            self.pointer.say(grab_sphere::HAND, solidcraft_ui_text::tr("vr.section_on").to_string());
        }
        // The section this frame. The plane in the hand: in the model (for the cut and the ray),
        // in the room with the hand's right (for its rectangle), and the place among the
        // renderer's clip planes of the plane it moves, where it moves one. The design's own
        // planes on show, but that one: in the room, for their rectangles.
        let planes = solidcraft_ui_egui::vr_section::shown(app);
        let moved = self.section_moves.filter(|_| self.section != Section::Off);
        let (cut, outline) = match (self.section, self.transform) {
            (Section::Held(i), Some(t)) => {
                let room = held_plane(&hands, i);
                (room.and_then(|(p, _)| p.to_model(&t)), room)
            }
            _ => (None, None),
        };
        let cut_slot = moved.and_then(|id| planes.iter().position(|p| p.id == id));
        let section_marks: Vec<Plane> = match self.transform {
            Some(t) => planes
                .iter()
                .filter(|p| Some(p.id) != moved)
                .filter_map(|p| Plane { origin: p.origin, normal: p.normal }.to_room(&t))
                .take(MAX_SECTION_PLANES)
                .collect(),
            None => Vec::new(),
        };
        let arc_hand = self.arc.as_ref().filter(|a| a.arc.is_open()).map(|a| a.hand);
        let free = Hand::BOTH.map(|hand| {
            let i = hand.index();
            // The hand at the open Browser menu points at nothing either (`browser_menu`).
            // Nor does the right hand at the sketch pick list (`sketch_pick`).
            hand_free(self.buttons[i][GRAB].down, self.section, arc_hand, i)
                && !self.browser_menu.holds(i)
                && !(i == grab_sphere::HAND && self.sketch_pick.is_some())
        });
        // In an open sketch the left hand has no ray into the design: it points at no part, no
        // handle and nothing of the sketch, and is drawn only while it is on the belt, a window or
        // Options (which it still presses). The right ray is the design's pointer there.
        let sketch_open = solidcraft_ui_egui::vr_sketch_edit::open(app).is_some();
        let points = Hand::BOTH.map(|hand| free[hand.index()] && !(sketch_open && hand == Hand::Left));
        if sketch_open {
            self.design_pointer.hand = Hand::Right.index();
        }
        // STAGE: rays on the belt and windows; context menu reach
        // The belt, and what each free hand's ray reaches on it: nearer than the model, the belt
        // takes the ray (and Select).
        let open_count = self.belt.open.and_then(|g| belt::GROUPS.get(g)).map_or(0, |g| belt::items(*g, &belt_state).len());
        // The long work under way, for the belt's ring: the first operation running (not one
        // waiting its turn), as the operations panel lists it, with how far it is where it counts
        // its steps.
        self.belt.busy = solidcraft_ui_egui::operations::current(app).into_iter().find(|r| !r.queued && r.ended.is_none()).map(|r| belt::Busy {
            fraction: r.steps.filter(|(_, total)| *total > 0).map(|(done, total)| (done as f64 / total as f64).clamp(0.0, 1.0)),
            cancellable: r.cancellable(),
            label: r.label,
            key: r.key,
        });
        // How the ring shows it: the share done from the top clockwise with its number, or a
        // sweep without one; shown once the work has run a while, fading in and out.
        let ring = match self.belt.busy.as_ref() {
            None => 0,
            Some(busy) => match busy.fraction {
                Some(f) => 1 + (f * 100.0).round().clamp(0.0, 100.0) as u8,
                None => 102 + ((now / 1.2 * 24.0) as u64 % 24) as u8,
            },
        };
        let words = self.belt.busy.as_ref().and_then(|b| b.fraction).map(|f| format!("{:.0}", (f * 100.0).floor())).unwrap_or_default();
        self.belt.ring_step(ring, words, dt);
        let layout = match (set.belt, head, frame.eyes.as_ref().and_then(|e| e[0].pose.axes())) {
            (true, Some(head), Some([_, _, back])) => Some(self.belt.place(
                head,
                back,
                set.belt_place,
                f64::from(set.belt_drop),
                f64::from(set.belt_distance),
                f64::from(set.belt_curve),
                f64::from(set.menu_bubble),
                open_count,
                [0, 1].map(hand_frame),
                (f64::from(set.browser_height), set.browser_side),
            )),
            _ => {
                self.belt.open = None;
                None
            }
        };
        self.belt_seen.clone_from(&layout);
        // The Options window where it stands this frame: put in front when it opens.
        let looks = frame.eyes.as_ref().and_then(|e| e[0].pose.axes()).map(|[_, _, back]| back);
        self.options.stand(app, &mut self.belt, head, looks);
        // The model's outline on the reference pictures, while the reference view shows.
        self.pictures.step(app, self.belt.options && self.options.reference_shown());
        self.options.drag(rays, head, now);
        // The Browser's window beside the belt, or where it was moved to in the room; carried by
        // its bar it stands in the room from then on, until it is closed.
        let mut browser = layout.as_ref().and_then(|l| {
            l.window.map(|area| self.belt.window_place.map_or(window_frame::Surface::Bent { area, bend: l.bend }, window_frame::Surface::Flat))
        });
        if let Some(place) = self.browser_frame.step(rays, head, browser, now) {
            self.belt.window_place = Some(place);
            browser = Some(window_frame::Surface::Flat(place));
        }
        self.browser_frame.stands = browser;
        // What each free hand's ray reaches on the belt, on the Browser's window and on the
        // Options window: the nearest takes it.
        let mut belt_hits: [Option<(belt::Spot, f64)>; 2] = [None, None];
        let mut window_hits: [Option<(window_frame::On, f64)>; 2] = [None, None];
        let mut options_hits: [Option<(window_frame::On, f64)>; 2] = [None, None];
        // The hand that arranges the tool arc reaches the context menu too (and nothing else):
        // the menu is about what that hand is at.
        let arranging = self.arc.as_ref().filter(|a| a.arc.is_open() && a.arc.is_pinned()).map(|a| a.hand);
        let context_shown = self.options.context_shown();
        for i in 0..2 {
            let reaches_context = context_shown && arranging == Some(i) && !self.buttons[i][GRAB].down;
            let Some(aim) = hands[i].aim.as_ref().filter(|_| free[i] || reaches_context) else { continue };
            let Some([_, _, back]) = aim.axes() else { continue };
            let dir = back.map(|v| -v);
            options_hits[i] = self.options.hit(aim.position, dir);
            if !free[i] {
                continue;
            }
            if let Some(layout) = layout.as_ref() {
                // While the belt's resting circle shows the open microphone (and the words a
                // moment after), no ray is on the belt: it neither lights nor opens, and the ray
                // goes on to what is behind it.
                let speaking = layout.morph < 0.05 && self.mic_turned > 0.0;
                let bubble = layout.hit(aim.position, dir).filter(|_| !speaking);
                let window = self.browser_frame.hit(aim.position, dir);
                match (bubble, window) {
                    (Some(b), Some(w)) if w.1 < b.1 => window_hits[i] = Some(w),
                    (Some(b), _) => belt_hits[i] = Some(b),
                    (None, w) => window_hits[i] = w,
                }
            }
            options::nearest(&mut options_hits[i], &mut belt_hits[i], &mut window_hits[i]);
        }
        let ray_length: [f64; 2] = std::array::from_fn(|i| {
            let on = belt_hits[i].map(|(_, t)| t).or(window_hits[i].map(|(_, t)| t)).or(options_hits[i].map(|(_, t)| t));
            on.map_or(f64::from(set.ray_length), |t| t.min(f64::from(set.ray_length)))
        });
        // The card of a tool called by its name takes no ray (`tool_card`): the rays go on to what
        // is behind it. It is only told which free hand's ray passes over it before it ends on the
        // belt or a window: the next press of that hand does not close it.
        if let Some(card) = self.tool_card.as_mut() {
            let on: [bool; 2] = std::array::from_fn(|i| {
                let ray = hands[i].aim.as_ref().filter(|_| free[i]).and_then(|aim| Some((aim.position, aim.axes()?)));
                ray.and_then(|(from, [_, _, back])| card.hit(from, back.map(|v| -v))).is_some_and(|t| t < ray_length[i])
            });
            card.hovered(on);
        }
        // While a tool, a dialog's picks or an open sketch want the design's pointer, the ray of
        // the hand that last selected in the design is it (`vr_point`), unless that ray is on the
        // belt or the window; the rays light no parts meanwhile.
        let designing = vr_point::wanted(app);
        // The Origin's planes picked at the size they are drawn this frame: the model as the
        // hands have just moved and scaled it, so a square never lags its drawing.
        app.viewport.headset_origin_half = origin_widget::half(self.transform.map_or(0.0, |t| t.scale));
        // STAGE: handles on the model
        // The running tool's handles on the model (`handles`): stood in the room, pulled by the
        // hand that took one, and tried with each free hand's ray (where it is not on the belt or
        // a window) and grab ball: the right hand's sphere, and its mirror image at its starting
        // size on the left hand, where none is drawn.
        let balls: [Option<([f64; 3], f64)>; 2] = std::array::from_fn(|i| {
            if !free[i] {
                return None;
            }
            if i == grab_sphere::HAND {
                return self.grab_sphere.ball();
            }
            let held = Controller::at(hands[i].grip.as_ref()?, None, self.fits.get(i)?)?;
            Some((held.around(solidcraft_vr::grab_sphere::offset(), true), solidcraft_vr::grab_sphere::REFERENCE))
        });
        self.handles.set_centre(self.snap_centre);
        let pulled = self.handles.step(
            app,
            handles::Step {
                enabled: set.handles,
                transform: self.transform.as_ref(),
                hands: &hands,
                rays: std::array::from_fn(|i| points[i] && belt_hits[i].is_none() && window_hits[i].is_none() && options_hits[i].is_none()),
                ray_length,
                balls,
                now,
            },
        );
        for (hand, (pulse, said)) in Hand::BOTH.into_iter().zip(pulled.pulses.into_iter().zip(pulled.said)) {
            if let Some(pulse) = pulse {
                buzz(session, hand, pulse);
            }
            if let Some(said) = said {
                self.pointer.say(hand.index(), said);
            }
        }
        // The left X while the right grip pulls the arrow of a Fillet an edge or a corner pulled
        // round started: it is a Chamfer now, or a Fillet again (`round`). X is read raw, and only
        // then: elsewhere it is other things'.
        if let Some(chamfer) = self.round.frame(app, &mut self.handles, hands[Hand::Left.index()].primary) {
            buzz(session, Hand::Right, Pulse::TICK);
            let words = if chamfer { "vr.round_chamfer" } else { "vr.round_fillet" };
            self.pointer.say(Hand::Right.index(), solidcraft_ui_text::tr(words).to_string());
        }
        // A ray on a handle, or either ray while a hand pulls one, is not the design's pointer.
        // With nothing open the design's pointer picks corners, edges and faces (`select`): it
        // lights what it is over, and the rays light no parts then, though they still find them.
        let picking = self.selecting.frame(&mut self.design_pointer, &set, designing, cut.as_ref());
        // The grab sphere on a corner, an edge, a face or a profile lights it in its own colour,
        // beside the ray's (`vr_point::touch`), and has the right hand's Select and grip; that
        // hand's ray rests meanwhile, and the other hand's is the design's pointer, so both can
        // light at once.
        let touching = vr_point::touch(app, &self.design_pointer.picks, self.grab_sphere.over().filter(|_| picking && free[grab_sphere::HAND]));
        // In an open sketch, what the sphere is on of it is lit in its place (`sketch_edit`).
        self.sketch_edit.light(app);
        self.selecting.touched_at(touching.stop);
        let h = if touching.kind.is_some() { 1 - grab_sphere::HAND } else { self.design_pointer.hand.min(1) };
        let design_hand = ((designing || picking)
            && points[h]
            && belt_hits[h].is_none()
            && window_hits[h].is_none()
            && options_hits[h].is_none()
            && !self.handles.on(h))
        .then_some(h);
        let parts_free = if designing { [false; 2] } else { points };
        self.pointer.dark = picking;
        let mut pulses = self.pointer.point(app, &hands, parts_free, self.transform.as_ref(), cut.as_ref(), ray_length);
        match (design_hand, self.transform.as_ref(), hands[h].aim.as_ref()) {
            (Some(h), Some(transform), Some(aim)) => {
                if self.design_pointer.point(app, transform, aim, ray_length[h]) {
                    pulses[h] = Some(ONTO_PART);
                }
            }
            _ => self.design_pointer.leave(app),
        }
        // The right trigger drawing a sketch, once the running tool follows the ray: its press,
        // its drag, the left hand's tool, level, snap and fine control, its release (`sketch_draw`).
        let draw = sketch_draw::Step {
            transform: self.transform.as_ref(),
            hands: &sketch_hands,
            pointing: design_hand == Some(Hand::Right.index()),
            ball,
            now,
            centre: self.snap_centre,
            pulls: [self.left_pull, self.trigger_pull],
        };
        // STAGE: sketch drawing step
        let drawn = self.sketch_draw.step(app, &mut self.design_pointer, &mut self.handles, draw);
        // A relation named while the right A holds the microphone open in a sketch (and just
        // after) is applied to the selection, where it fits it (`relation_row`).
        let named = (self.mic_listens || now < self.said_until) && self.value_held.is_none() && !self.sketch_edit.live();
        let offered = named.then(|| self.sketch_draw.relations_offered(app)).flatten().map(|(list, _)| list);
        self.spoken.offer(offered.unwrap_or_default());
        // STAGE: spoken words applied
        // Sizes said aloud go into the shape being drawn, and are said back at the hand.
        if let Some(said) = self.spoken.step(app, now) {
            self.pointer.say(Hand::Right.index(), said);
            buzz(session, Hand::Right, Pulse::TICK);
            // The microphone the pointer opened on a value takes the first size heard only.
            self.sketch_edit.pointed_done();
        }
        // A size said for a number of the running tool's window goes into its field there
        // (`number_scrub::say`).
        if let Some((field, size)) = self.spoken.take_number()
            && let Some(said) =
                self.panel.as_mut().and_then(|panel| number_scrub::say(panel, &field, &size, solidcraft_ui_egui::vr_sketch_draw::unit_mm(app)))
        {
            self.pointer.say(Hand::Right.index(), said);
            buzz(session, Hand::Right, Pulse::TICK);
        }
        // A tool's name said to the tool arc held open, or with the trigger pulled all the way on the
        // model (`trigger_call`): that tool starts, the arc closes and its card stands over where the
        // arc's row was, or by what was pressed on; "close" closes the card and the arc, and starts
        // nothing; words that name none, the arc let go, leave it to the hand as ever, and where
        // that was on nothing to take, say so (`tool_call`, `tool_card`).
        let (called, shown) = self.tool_call.read(self.spoken.take_called(), now);
        if let Some(words) = shown {
            self.spoken.show(words, now);
        }
        if let Some(called) = called {
            self.trigger_call.done();
            let left = self.arc_left.take();
            // Said on the arc's microphone: what there is to say of it stands under that.
            let under = self.mic_stood.take();
            if called != tool_call::Called::Unnamed {
                if let Some(open) = self.arc.as_mut() {
                    open.arc.dismiss();
                }
                self.tool_card = None;
            }
            let mut unheard = false;
            match called {
                tool_call::Called::Close => buzz(session, Hand::Right, confirm::DID),
                tool_call::Called::Tools(ids) => match tool_call::start(app, &ids, self.tool_call.arc()) {
                    Some(entry) => {
                        if entry.enabled {
                            self.arc_last = Some(entry.id.to_string());
                        }
                        let said = entry.why.clone().filter(|_| !entry.enabled).unwrap_or_else(|| entry.label.clone());
                        self.pointer.say(Hand::Right.index(), said);
                        buzz(session, Hand::Right, if entry.enabled { confirm::DID } else { confirm::REFUSED });
                        self.tool_card = self.tool_call.arc().middle.zip(head).and_then(|(row, head)| {
                            tool_card::Card::open(&entry, &solidcraft_ui_egui::vr_tool_call::help(entry.id), row, head, now)
                        });
                    }
                    None => unheard = true,
                },
                // Something else goes on by now (the arc is open again, a sketch, another tool): the
                // hand's pick is out of date, and there is nothing to say of it.
                tool_call::Called::Unnamed if !left.as_ref().is_some_and(|left| left.holds(app, self.arc.as_ref())) => {}
                tool_call::Called::Unnamed => match left.and_then(|left| left.take(app)) {
                    Some((id, said, started)) => {
                        if started {
                            self.arc_last = Some(id.to_string());
                        }
                        self.pointer.say(Hand::Right.index(), said);
                        buzz(session, Hand::Right, Pulse::TICK);
                    }
                    None => unheard = true,
                },
            }
            if unheard {
                buzz(session, Hand::Right, confirm::NOTHING);
                let text = solidcraft_ui_text::tr("vr.call_unheard").to_string();
                let at = under.or(self.tool_call.arc().middle);
                self.voice_line = at.map(|at| VoiceLine { text, at, under: under.is_some(), until: Some(now + VOICE_LINE_SECONDS) });
            }
        }
        if self.tool_card.as_mut().is_some_and(|card| !card.stands(app, now)) {
            self.tool_card = None;
        }
        for (id, mode) in self.spoken.take_related() {
            if let Some((said, applied)) = self.sketch_draw.apply_named(app, id, mode, false) {
                self.pointer.say(Hand::Right.index(), said);
                buzz(session, Hand::Right, if applied { Pulse::TICK } else { confirm::NOTHING });
            }
        }
        for (hand, (pulse, said)) in Hand::BOTH.into_iter().zip(drawn.pulses.into_iter().zip(drawn.said)) {
            if let Some(pulse) = pulse {
                buzz(session, hand, pulse);
            }
            if let Some(said) = said {
                self.pointer.say(hand.index(), said);
            }
        }
        if touching.onto {
            pulses[grab_sphere::HAND] = Some(ONTO_PART);
        }
        // STAGE: Select other ring
        // Select other (`PickRing`): the right laser resting where finished sketches lie over each
        // other or over a face shows what is there on a ring at the right controller; the right
        // stick's left and right step through it, the one stepped to lit in the model at once and
        // taken by the right hand's actions there. It goes once the laser moves away or leaves
        // the model, and never shows while a press is under way.
        {
            use solidcraft_engine::Sel;
            let r = grab_sphere::HAND;
            let forward = hands[r].aim.and_then(|aim| aim.axes().map(|[_, _, back]| back.map(|v| -v)));
            let on_model = self.design_pointer.hand == r && self.design_pointer.reach.is_some();
            let busy = vr_point::wanted(app)
                || solidcraft_ui_egui::vr_sketch_edit::open(app).is_some()
                || solidcraft_ui_egui::vr_tools::dialog_open(app)
                || !free[r]
                || self.browser_menu.holds(browser_menu::HAND)
                || self.arc.as_ref().is_some_and(|a| a.arc.is_open())
                // The press under way is the microphone's.
                || self.trigger_call.takes();
            let pressing = [SELECT, GRAB, CONFIRM].iter().any(|b| self.buttons[r][*b].down);
            match forward.filter(|_| on_model && !busy) {
                Some(way) => match self.pick_ring.as_mut() {
                    Some(ring) if degrees_between(way, ring.anchor) > solidcraft_vr::tune!(PICK_NEAR_DEGREES) => {
                        self.pick_ring = None;
                        self.pick_dwell = Some((way, now));
                    }
                    Some(ring) => {
                        let step: i64 = match flicks[r] {
                            Some(Direction::Right) => 1,
                            Some(Direction::Left) => -1,
                            _ => 0,
                        };
                        let to = (ring.at as i64 + step).clamp(0, ring.items.len().saturating_sub(1) as i64) as usize;
                        if to != ring.at {
                            ring.at = to;
                            buzz(session, Hand::Right, Pulse::TICK);
                        }
                    }
                    None => match self.pick_dwell {
                        Some((from, since)) if degrees_between(way, from) <= solidcraft_vr::tune!(PICK_STILL_DEGREES) => {
                            if now - since >= solidcraft_vr::tune!(PICK_DWELL_SECONDS).max(0.0)
                                && !pressing
                                && let Some(items) = pick_candidates(&self.design_pointer.picks)
                            {
                                self.pick_ring = Some(PickRing { items, at: 0, anchor: way, since: now });
                                buzz(session, Hand::Right, Pulse::TICK);
                            }
                        }
                        _ => self.pick_dwell = Some((way, now)),
                    },
                },
                None => {
                    self.pick_ring = None;
                    self.pick_dwell = None;
                }
            }
            // The one chosen, lit in the model as its hover lights it (a whole sketch is lit as
            // `sketch_lit` lights it).
            let mut body = false;
            match self.pick_ring.as_ref().and_then(PickRing::choice) {
                Some(Sel::Profile { sketch, index }) => app.viewport.hover = Some(solidcraft_ui_egui::viewport::Hit::Profile { sketch, index }),
                Some(Sel::Face { body, index, point }) => app.viewport.hover = Some(solidcraft_ui_egui::viewport::Hit::Face { body, index, point }),
                Some(Sel::Body { name }) => {
                    app.viewport.hover = None;
                    app.viewport.hover_bodies = vec![name];
                    body = true;
                }
                _ => {}
            }
            if self.pick_lit_body && !body {
                app.viewport.hover_bodies.clear();
            }
            self.pick_lit_body = body;
        }
        self.selecting.see(app, &self.design_pointer, design_hand, &hands, self.transform.as_ref(), now);
        for (i, hit) in belt_hits.iter().enumerate() {
            if hit.is_some() && self.belt.hover[i].map(|h| h.0) != hit.map(|h| h.0) {
                buzz(session, Hand::BOTH[i], ONTO_PART);
            }
        }
        // The belt's shape opens from its resting circle while a ray stays on it (not one on its
        // handle or lock), and shuts again a while after none is, not while it is held.
        let on_shape = |hit: &Option<(belt::Spot, f64)>| hit.is_some_and(|(s, _)| !matches!(s, belt::Spot::Handle | belt::Spot::Lock));
        let on = belt_hits.iter().any(on_shape);
        let pressing = (0..2).any(|i| belt_hits[i].is_some() && self.buttons[i][SELECT].down);
        self.belt.morph_step(on, pressing, dt);
        self.belt.hover = belt_hits;
        // On the open bar a group's list opens once a ray has rested on its button for
        // `BELT_DWELL_SECONDS`, moving less than `BELT_DWELL_DEGREES` meanwhile (a sweep across the
        // bar opens nothing); a click opens it at once as ever. Opened so, it shuts once no ray has
        // been on it or its list for `BELT_LIST_SHUT_SECONDS`, and with the bar.
        {
            let list_group = |g: usize| {
                belt::GROUPS.get(g).is_some_and(|group| *group != belt::Group::Options && !group.is_window())
            };
            let on_group = (0..2).find_map(|i| match belt_hits[i] {
                Some((belt::Spot::Group(g), _)) if list_group(g) => {
                    hands[i].aim.and_then(|aim| aim.axes().map(|[_, _, back]| (g, back.map(|v| -v))))
                }
                _ => None,
            });
            match (on_group, self.belt_dwell) {
                (Some((g, way)), Some((was, since, from)))
                    if g == was && degrees_between(way, from) <= solidcraft_vr::tune!(BELT_DWELL_DEGREES) =>
                {
                    if now - since >= solidcraft_vr::tune!(BELT_DWELL_SECONDS).max(0.0) && self.belt.open != Some(g) && self.belt.morph() > 0.9 {
                        self.belt.open = Some(g);
                        self.belt.files = None;
                        self.belt_dwell_opened = true;
                        self.belt.dwelt = true;
                        self.belt_list_seen = now;
                        buzz(session, Hand::BOTH[(0..2).find(|i| matches!(belt_hits[*i], Some((belt::Spot::Group(_), _)))).unwrap_or(1)], Pulse::TICK);
                    }
                }
                (Some((g, way)), _) => self.belt_dwell = Some((g, now, way)),
                (None, _) => self.belt_dwell = None,
            }
            // A list the dwell opened: kept while a ray is on its button or its items.
            if self.belt_dwell_opened {
                let on_it = (0..2).any(|i| match belt_hits[i] {
                    Some((belt::Spot::Group(g), _)) => Some(g) == self.belt.open,
                    Some((belt::Spot::Item(_), _)) => true,
                    _ => false,
                });
                if on_it {
                    self.belt_list_seen = now;
                } else if self.belt.open.is_none() {
                    // Shut otherwise (a click, the bar shutting).
                    self.belt_dwell_opened = false;
                    self.belt.dwelt = false;
                } else if now - self.belt_list_seen >= solidcraft_vr::tune!(BELT_LIST_SHUT_SECONDS).max(0.0) {
                    self.belt.open = None;
                    self.belt_dwell_opened = false;
                    self.belt.dwelt = false;
                }
            }
        }
        let (window_hits, window_handles) = window_frame::split(window_hits);
        for (i, hit) in window_hits.iter().enumerate() {
            if hit.is_some() && self.window_hover[i].is_none() {
                buzz(session, Hand::BOTH[i], ONTO_PART);
            }
        }
        self.window_hover = window_hits;
        let came = self.browser_frame.set_hover(window_handles, now);
        for (i, came) in came.into_iter().enumerate() {
            if came {
                buzz(session, Hand::BOTH[i], ONTO_PART);
            }
        }
        // The window's pointer: the hand that pressed on it, else the first on it.
        let window_open = layout.as_ref().is_some_and(|l| l.window.is_some());
        if window_open {
            let device = &rs.device;
            let panel = self.panel.get_or_insert_with(|| panel::Panel::new(device));
            let pressing = (0..2).find(|i| self.window_pressed[*i]);
            let at = pressing.and_then(|i| self.window_hover[i]).or(self.window_hover.iter().flatten().next().copied()).map(|(uv, _)| uv);
            panel.point(at, window.points, now);
        } else if let Some(panel) = self.panel.as_mut() {
            panel.close(app);
        }
        for (i, hit) in options_hits.iter().enumerate() {
            if hit.is_some() && !self.options.on(i) {
                buzz(session, Hand::BOTH[i], ONTO_PART);
            }
        }
        self.options.set_hover(options_hits, now);
        self.options.point(&rs.device, now);
        for (hand, pulse) in Hand::BOTH.into_iter().zip(pulses) {
            if let Some(pulse) = pulse {
                buzz(session, hand, pulse);
            }
        }
        let held = self.buttons.map(|b| [b[GRAB].down, b[SELECT].down]);
        // A hand holding the model sees through its controller's shell, fading in and out.
        let on_belt = self.belt.held.map(|h| h.hand);
        let placed = self.transform.is_some();
        // STAGE: shells, tints, scale readout
        for (i, (shell, [grab, _])) in self.shells.iter_mut().zip(held).enumerate() {
            // Holding the model, or the tool arc open on this hand: its buttons show through.
            let on_arc = holding_arc(self.arc.as_ref(), i);
            let holds = (grab && placed && on_belt != Some(i) && !on_arc) || on_arc;
            // The hand at the open Browser menu: clearer still, the menu seen through it.
            // Never more solid than the body's setting (Preferences › XR › VR › Controllers).
            *shell = shell_toward(*shell, shell_to(self.browser_menu.holds(i), holds).min(set.controller_body), dt);
        }
        // Both controllers tinted by the mode, easing in and out: green in a sketch, blue while a
        // feature's dialog is open, none otherwise (`controllers::Look::tinted`).
        let sketching = solidcraft_ui_egui::vr_sketch_edit::open(app).is_some();
        let target = if sketching {
            Some([solidcraft_vr::tune!(SKETCH_TINT_R), solidcraft_vr::tune!(SKETCH_TINT_G), solidcraft_vr::tune!(SKETCH_TINT_B)])
        } else if solidcraft_ui_egui::vr_tools::dialog_open(app) {
            Some([solidcraft_vr::tune!(EDIT_TINT_R), solidcraft_vr::tune!(EDIT_TINT_G), solidcraft_vr::tune!(EDIT_TINT_B)])
        } else {
            None
        };
        let k = (1.0 - (-dt / solidcraft_vr::tune!(TINT_SECONDS).max(0.01)).exp()) as f32;
        let (colour, strength) = &mut self.tint;
        if let Some(to) = target {
            *colour = [0, 1, 2].map(|c| colour[c] + (to[c] as f32 - colour[c]) * k);
        }
        let to = if target.is_some() { solidcraft_vr::tune!(TINT_STRENGTH).clamp(0.0, 1.0) as f32 } else { 0.0 };
        *strength += (to - *strength) * k;
        // The grab sphere takes the sketch's green with the controllers, eased the same.
        let to = if sketching { 1.0 } else { 0.0 };
        self.sphere_tint += (to - self.sphere_tint) * f64::from(k);
        // The scale, while both hands scale (and a moment after), or always.
        let readout = match (set.scale_readout, self.transform) {
            (settings::ScaleReadout::Never, _) | (_, None) => None,
            (shown, Some(t)) => {
                let recent = self.scaled_at.is_some_and(|at| now - at < READOUT_FOR);
                let between = (both || recent)
                    .then(|| hands[0].grip.zip(hands[1].grip))
                    .flatten()
                    .map(|(l, r)| [0, 1, 2].map(|k| (l.position[k] + r.position[k]) * 0.5 + if k == 1 { 0.08 } else { 0.0 }));
                let above = || {
                    let p = t.apply(t.pivot);
                    [p[0], p[1] + 0.12, p[2]]
                };
                match (between, shown) {
                    (Some(at), _) => Some((scale_words(t.scale), at)),
                    (None, settings::ScaleReadout::Always) => Some((scale_words(t.scale), above())),
                    _ => None,
                }
            }
        };
        let floor = session.floor_height(&frame);
        // STAGE: ray stops; grip anchors; normals
        // A grip going down with its ray on the model holds the point the ray was on: the ray
        // ends there (on the model, which moves with the hand) until the grip lets go. The hand
        // holding the model is not free, so nothing else stops its ray meanwhile.
        let forward = |i: usize| hands[i].aim.and_then(|aim| aim.axes().map(|[_, _, back]| (aim.position, back.map(|v| -v))));
        for i in 0..2 {
            let grabbing = self.buttons[i][GRAB].down && on_belt != Some(i) && !holding_arc(self.arc.as_ref(), i) && self.section != Section::Held(i);
            match (grabbing, self.transform.as_ref()) {
                (true, Some(t)) => {
                    if self.buttons[i][GRAB].pressed {
                        // The hit was the last frame's ray's: taken onto this frame's ray (the pose
                        // the grab starts from), as far along it, so a hand moving fast holds the
                        // point at its laser's end, not beside it.
                        self.grip_holds[i] = self.model_hits[i].map(|(at, normal)| {
                            let at = forward(i)
                                .map(|(from, way)| (from, way, vector::dot(vector::sub(at, from), way)))
                                .filter(|(_, _, along)| along.is_finite() && *along > 0.0)
                                .map_or(at, |(from, way, along)| vector::add(from, vector::scale(way, along)));
                            (t.to_model(at), normal.and_then(|n| vector::unit(t.direction_to_model(n))))
                        });
                    }
                }
                _ => self.grip_holds[i] = None,
            }
        }
        let held_at: [Option<([f64; 3], Option<[f64; 3]>)>; 2] = std::array::from_fn(|i| {
            let (at, normal) = self.grip_holds[i]?;
            let t = self.transform.as_ref()?;
            Some((t.apply(at), normal.and_then(|n| room_direction(t, at, n))))
        });
        // What a laser stops on that is drawn over the model: a relation's glyph under the Select
        // tool's laser (the right one; over anything in front of it or behind), and the Origin
        // widget's dot while the widget is drawn (a ball round the origin, `origin_widget::dot_stop`,
        // where it is nearer than what else the laser stops on). The ring there faces the head.
        let glyph_stop = self.sketch_edit.ray_stop().filter(|t| t.is_finite() && *t > 0.0);
        let dot_drawn = app.viewport.headset_origin
            && !solidcraft_ui_egui::vr_sketch_edit::in_sketch(app)
            && !solidcraft_ui_egui::viewport::origin_planes_shown(app).is_empty();
        let dot_stop: [Option<f64>; 2] = std::array::from_fn(|i| {
            let (t, head) = (self.transform.as_ref().filter(|_| dot_drawn)?, head?);
            let (from, way) = forward(i)?;
            let origin = t.apply([0.0; 3]);
            let radius = origin_widget::dot_radius(head, origin, origin_widget::half(t.scale) * t.scale, self.origin_snap);
            origin_widget::dot_stop(from, way, origin, radius)
        });
        // The Origin widget's selected plane goes on past its square: the right laser stops on it
        // wherever nothing else stops it first (how far along the laser, and the plane's normal).
        let plane_stop = self.origin_selected.filter(|_| dot_drawn && !self.origin_reopened).zip(self.transform.as_ref()).and_then(|(k, t)| {
            let r = Hand::Right.index();
            let (from, way) = forward(r)?;
            let (model_from, model_way) = model_ray(t, hands[r].aim.as_ref()?)?;
            let on = origin_widget::on_plane(k, model_from, model_way)?;
            let along = vector::dot(vector::sub(t.apply(on), from), way);
            let normal = room_direction(t, on, origin_widget::normal(k))?;
            (along.is_finite() && along > 0.0 && along <= ray_length[r]).then_some((along, normal))
        });
        let mut plane_won = false;
        let mut overlay_won = [false; 2];
        let reach: [Option<f64>; 2] = std::array::from_fn(|i| {
            // Held on the model: as far along the ray as the held point is.
            if let Some((at, _)) = held_at[i] {
                let (from, way) = forward(i)?;
                return Some(vector::dot(vector::sub(at, from), way)).filter(|t| t.is_finite() && *t > 0.0);
            }
            if i == grab_sphere::HAND
                && let Some(t) = glyph_stop
            {
                overlay_won[i] = true;
                return Some(t);
            }
            let on_belt = self.belt.hover[i]
                .map(|(_, t)| t)
                .or(self.window_hover[i].map(|(_, t)| t))
                .or(self.options.hover[i].map(|(_, t)| t))
                .or(self.browser_frame.reach(i))
                .or(self.options.frame.reach(i));
            let in_design = (design_hand == Some(i)).then_some(self.design_pointer.reach).flatten();
            // A ray on a handle on the model (or pulling one) stops there.
            let in_design = self.handles.reach(i).or(in_design);
            let on_model = in_design.or(self.pointer.pointed[i].as_ref().map(|p| p.reach)).filter(|t| *t > 0.0);
            // The selected plane, where it is nearer than what the laser stops on in the design
            // (a little nearer: on its own square the two are as far), and the laser is on no
            // window or belt.
            if i == Hand::Right.index()
                && on_belt.is_none()
                && let Some((plane, _)) = plane_stop
                && on_model.is_none_or(|t| plane < t - PLANE_STOP_NEARER)
            {
                plane_won = true;
                return Some(plane);
            }
            let stops = on_model.or(on_belt).filter(|t| *t > 0.0);
            match (stops, dot_stop[i]) {
                (Some(t), Some(d)) if d < t => {
                    overlay_won[i] = true;
                    Some(d)
                }
                (None, Some(d)) => {
                    overlay_won[i] = true;
                    Some(d)
                }
                (stops, _) => stops,
            }
        });
        // The normal of what each ray stops on, in the order `reach` takes them (display only, from
        // what the hit tests already found): on the model the face's (a sketch's plane, an origin
        // plane), on the belt and the windows their surface's; on an edge, a corner, a handle or
        // nothing, none (the ring faces the head).
        let design_normal = design_hand.and_then(|h| {
            let t = self.transform.as_ref()?;
            let (from, way) = forward(h)?;
            let at = vector::add(from, vector::scale(way, self.design_pointer.reach?));
            let m = t.to_model(at);
            // On the open sketch's plane: its normal.
            if let Some((o, x, y)) = self.sketch_edit.plane()
                && let Some(n) = vector::unit(vector::cross(x, y))
                && vector::dot(vector::sub(m, o), n).abs() * t.scale <= solidcraft_vr::tune!(SKETCH_PLANE_NEAR)
            {
                return room_direction(t, m, n);
            }
            use solidcraft_ui_egui::viewport::Hit;
            // The design's pointer has the view's hover while it stops on something.
            match app.viewport.hover.as_ref() {
                Some(Hit::Plane { name, .. }) => {
                    let n = match name.as_str() {
                        "XY" => [0.0, 0.0, 1.0],
                        "XZ" => [0.0, 1.0, 0.0],
                        "YZ" => [1.0, 0.0, 0.0],
                        _ => return None,
                    };
                    room_direction(t, m, n)
                }
                // A face (or a finished sketch lying on one): its normal where the parts' ray (the
                // same ray, when it runs) met it.
                _ if solidcraft_ui_egui::vr_point::face_under(app).is_some() => {
                    self.pointer.pointed[h].as_ref().filter(|p| vector::distance(p.at, at) <= solidcraft_vr::tune!(SKETCH_PLANE_NEAR)).and_then(|p| p.normal)
                }
                _ => None,
            }
        });
        let interface_normal = |i: usize, at: [f64; 3]| -> Option<[f64; 3]> {
            let bent = |bend: belt::Bend| {
                let d = vector::sub(at, bend.axis);
                vector::unit(vector::sub(d, vector::scale(bend.up, vector::dot(d, bend.up))))
            };
            let window = |surface: Option<window_frame::Surface>| match surface? {
                window_frame::Surface::Flat(place) => Some(place.normal()),
                window_frame::Surface::Bent { bend, .. } => bent(bend),
            };
            if self.belt.hover[i].is_some() {
                self.belt_seen.as_ref().and_then(|l| bent(l.bend))
            } else if self.window_hover[i].is_some() {
                window(self.browser_frame.stands)
            } else if self.options.hover[i].is_some() {
                self.options.normal()
            } else if self.browser_frame.reach(i).is_some() {
                window(self.browser_frame.stands)
            } else if self.options.frame.reach(i).is_some() {
                window(self.options.frame.stands)
            } else {
                None
            }
        };
        let surface: [Option<[f64; 3]>; 2] = std::array::from_fn(|i| {
            if let Some((_, normal)) = held_at[i] {
                return normal;
            }
            let (from, way) = forward(i)?;
            let at = vector::add(from, vector::scale(way, reach[i]?));
            if i == Hand::Right.index() && plane_won {
                plane_stop.map(|(_, normal)| normal)
            } else if self.handles.reach(i).is_some() || overlay_won[i] {
                None
            } else if design_hand == Some(i) && self.design_pointer.reach.is_some() {
                design_normal
            } else if let Some(p) = self.pointer.pointed[i].as_ref() {
                p.normal
            } else {
                interface_normal(i, at)
            }
        });
        self.origin_plane_on = plane_won;
        // Where each ray stops on the model this frame, for a grip going down next frame.
        self.model_hits = std::array::from_fn(|i| {
            if self.handles.reach(i).is_some() {
                return None;
            }
            let (from, way) = forward(i)?;
            if design_hand == Some(i)
                && let Some(r) = self.design_pointer.reach
            {
                return Some((vector::add(from, vector::scale(way, r)), surface[i]));
            }
            self.pointer.pointed[i].as_ref().map(|p| (p.at, p.normal))
        });
        // Each ring turns toward its surface's plane (facing the head where there is none),
        // eased so it does not jitter across facets or snap at edges; held on the model it turns
        // with it.
        let turn = 1.0 - (-dt / solidcraft_vr::tune!(CURSOR_RING_TURN_SECONDS).max(1e-3)).exp();
        for i in 0..2 {
            let end = forward(i).and_then(|(from, way)| Some(vector::add(from, vector::scale(way, reach[i]?))));
            let (Some(end), Some(head)) = (end, head) else {
                self.ring_normals[i] = None;
                continue;
            };
            let Some(toward) = vector::unit(vector::sub(head, end)) else { continue };
            let target = surface[i].map_or(toward, |n| if vector::dot(n, toward) < 0.0 { vector::scale(n, -1.0) } else { n });
            let was = self.ring_normals[i].filter(|n| held_at[i].is_none() && vector::dot(*n, target) > -0.5);
            self.ring_normals[i] = Some(was.and_then(|n| vector::unit(vector::add(n, vector::scale(vector::sub(target, n), turn)))).unwrap_or(target));
        }
        // A hand with its controller's own model drawn has no box drawn for it; its stick's
        // labels stand at the model's stick.
        let mut modelled = [false; 2];
        let mut sticks: [Option<Stick>; 2] = [None; 2];
        for draw in &draws {
            let Some(i) = draw.key.1.filter(|i| *i < 2) else { continue };
            modelled[i] = true;
            if let Some(node) = draw.model.stick()
                && let Some(Some(place)) = draw.places.get(node)
            {
                // Where the stick's own mesh is: a runtime often leaves the node at the model's
                // origin and puts the part's place in its vertices.
                let m = solidcraft_vr::model::mul(&draw.pose, place);
                let [x, y, z] = draw.model.middle_of(node).unwrap_or([0.0; 3]);
                let at = [0, 1, 2].map(|k| m[0][k] * x + m[1][k] * y + m[2][k] * z + m[3][k]);
                let p = &draw.pose;
                sticks[i] =
                    Some(Stick { at, right: [p[0][0], p[0][1], p[0][2]], up: [p[1][0], p[1][1], p[1][2]], forward: [-p[2][0], -p[2][1], -p[2][2]] });
            }
        }
        // Where the model names no stick (or there is no model), where sticks usually sit.
        for (i, stick) in sticks.iter_mut().enumerate() {
            if stick.is_none() {
                *stick = hands[i].grip.as_ref().and_then(stick_at);
            }
        }
        let boxed = Hand::BOTH.map(|hand| {
            let i = hand.index();
            // No ray is drawn from the hand at the open Browser menu: it points at nothing. Nor
            // from the left hand in an open sketch, but while it is on the belt, a window or
            // Options.
            let on_panel = self.belt.hover[i].is_some()
                || self.window_hover[i].is_some()
                || self.options.hover[i].is_some()
                || self.browser_frame.reach(i).is_some()
                || self.options.frame.reach(i).is_some();
            // Nor from the right hand while the gaze points in its place (`gaze`).
            let gazing = self.gaze.is_some() && hand == Hand::Right && !gaze::keeps_laser();
            let drawn = !self.browser_menu.holds(i) && (on_panel || !(sketch_open && hand == Hand::Left)) && !gazing;
            HandInput { grip: hands[i].grip.filter(|_| !modelled[i]), aim: hands[i].aim.filter(|_| drawn), ..hands[i] }
        });
        let words = stick_words.map(|w| w.filter(|_| set.stick_labels));
        // The scale clear of the belt: drawn over everything, it would hide its bubbles.
        let readout = readout.map(|(text, at)| (text, layout.as_ref().map_or(at, |l| l.clear_of(at, READOUT_HEIGHT))));
        // STAGE: DRAWING: boards built
        let mut boards = boards(&self.pointer, &self.selecting.signs(), &held_hands, sticks, words, readout, &set);
        if let Some(layout) = &layout {
            // The open microphone on the belt's resting circle (`spoken_sizes`): its level, the
            // words being said (which stay a moment once it has closed), and how far the circle
            // has turned into it.
            let speech = (self.mic_turned > 0.0).then(|| (self.mic.unwrap_or(0.0), self.spoken.shown_words(now), self.mic_turned));
            belt_boards(&mut boards, layout, &self.belt, &belt_state, set.fade, speech);
        }
        // Over the stick that sets the snapping, the step it gives now (the centre, at the level
        // the stick holds): while the thumb rests on the stick (its touch sensor; on a controller
        // without one, while the stick is off its middle), and for a moment after the centre moved.
        if let Some(h) = snap_hand
            && let Some(stick) = sticks[h]
        {
            let sensors = &hands[h].sensors;
            let stick_touch = solidcraft_xr::input::Control::StickTouch;
            let thumb =
                if sensors.offers(stick_touch) { sensors.is_on(stick_touch) } else { hands[h].stick.iter().any(|v| v.abs() > SNAP_SIGN_STICK) };
            if thumb || now - self.snap_moved < solidcraft_vr::tune!(SNAP_SIGN_STAYS) {
                let unit = solidcraft_ui_egui::vr_sketch_draw::unit_mm(app);
                let step = solidcraft_vr::scrub::Quantity::Length { mm: unit }.grid(self.snap_level, self.snap_centre);
                let t = solidcraft_theme::Tokens::get();
                boards[STICK_SIGNS] = Some(Board {
                    text: solidcraft_ui_egui::vr_sketch_draw::step_text(app, step),
                    // Near the controller's top end: ahead of the stick, like the tool carousel
                    // over the right one.
                    at: behind_stick(&stick, solidcraft_vr::tune!(SNAP_SIGN_LIFT), -solidcraft_vr::tune!(SNAP_SIGN_AHEAD)),
                    height: Some(solidcraft_vr::tune!(SNAP_SIGN_HEIGHT) * f64::from(set.sign_size)),
                    factor: f64::from(set.sign_size),
                    look: sign::Look::Sign,
                    fill: t.nav_tip,
                    ink: t.nav_tip_ink,
                    bend: None,
                    axes: None,
                });
            }
        }
        // The live switches of this frame's drawing (`switches`), read once for the frame.
        let switches = switches::Switches::read();
        // The 3D icons, once every one is on the GPU and while the switch lets them be drawn;
        // otherwise the flat ones stand in, as before the icons are read.
        let icon_models = self.icons.as_deref().filter(|_| gpu.icons.ready() && switches.icons_3d);
        // Over the right stick, the tool carousel it picks from (`sketch_draw`): the tools' 3D
        // icons (or the relations the selection fits), while a sketch is open that the trigger
        // draws in and the hand holds no tool arc. Before the 3D icons are on the GPU
        // (or where the one in the middle has none), its flat icon on an opaque board at the
        // carousel's middle; otherwise, while the relation list is awake, the mark that the right
        // A applies the relation in its middle, on that board's place.
        let r = grab_sphere::HAND;
        // STAGE: tool ring over the stick
        let mut carousel_draws = Vec::new();
        let hand_free = !holding_arc(self.arc.as_ref(), r);
        // The ring stands round the right controller's laser pointer's centre point, lying in
        // the ray's plane (`sketch_draw::ring_spot`).
        self.ring_settings =
            [set.ring_spread, set.ring_radius, set.ring_longitude, set.ring_latitude, set.ring_dot_gap, set.ring_unfocused, set.ring_scale];
        self.ring_focus = None;
        let ring = held_hands[r]
            .aim
            .as_ref()
            .and_then(|aim| pointer_centre(aim, PointerSet::of(&set, false).start))
            .map(|(centre, axes)| ring_of(&set, centre, axes, false));
        // Just after a slide to a favourite tool the ring shows the favourites (`quick_tools`).
        let quick = self.quick.carousel(app, &self.sketch_draw, now);
        let listed = self.relation_popup.is_some() || self.relation_row.is_some();
        if let Some(carousel) = quick.or_else(|| self.sketch_draw.carousel(app, now)).filter(|_| hand_free && !listed)
            && let Some((ring, shape)) = ring
        {
            let models = icon_models;
            self.ring_focus = Some(carousel.focus);
            let shown = sketch_draw::carousel_models(&carousel, ring, shape, models);
            let middle = carousel.items.iter().find(|item| item.middle).map(|item| item.cmd);
            if let Some(cmd) = middle.filter(|_| !shown.as_ref().is_some_and(|s| s.modelled)) {
                let t = solidcraft_theme::Tokens::get();
                boards[STICK_SIGNS + 1] = Some(Board {
                    text: solidcraft_ui_egui::vr_sketch_draw::name(app, cmd),
                    at: shown.as_ref().map_or(ring.0, |s| s.middle),
                    height: Some(solidcraft_vr::tune!(TOOL_SIGN_HEIGHT)),
                    factor: 1.0,
                    look: sign::Look::Tool { icon: solidcraft_ui_egui::vr_sketch_draw::icon(cmd) },
                    fill: t.dialog_body,
                    ink: t.form_ink,
                    bend: None,
                    axes: None,
                });
            }
            carousel_draws = shown.map(|s| s.draws).unwrap_or_default();
        } else if let Some(pick) = self.pick_ring.as_ref().filter(|_| hand_free)
            && let Some((ring, shape)) = ring
        {
            // The Select other ring, as the sketch tool ring is drawn: what is under the laser
            // round it, the chosen one in front, its name on the ring's label.
            use solidcraft_engine::Sel;
            let icon_of = |sel: &Sel| match sel {
                Sel::Feature { .. } | Sel::Profile { .. } => "sketch",
                Sel::Face { .. } => "surface",
                _ => "body",
            };
            let items = pick
                .items
                .iter()
                .enumerate()
                .map(|(k, sel)| sketch_draw::CarouselItem { cmd: icon_of(sel), across: k as f64 - pick.at as f64, down: 0.0, middle: k == pick.at })
                .filter(|item| item.across.abs() <= 3.0)
                .collect();
            let spread = ((now - pick.since) / solidcraft_vr::tune!(PICK_POP_SECONDS).max(1e-3)).clamp(0.0, 1.0);
            let carousel = sketch_draw::Carousel { items, awake: true, appear: 1.0, picked: true, ways: 0, focus: 1.0, spread };
            self.ring_focus = Some(1.0);
            let shown = sketch_draw::carousel_models(&carousel, ring, shape, icon_models);
            let chosen = pick.choice();
            let name = match &chosen {
                Some(Sel::Feature { id } | Sel::Profile { sketch: id, .. }) => app.session.doc.feature(*id).map(|f| f.name.clone()),
                Some(Sel::Face { body, index, point }) => {
                    let hit = solidcraft_ui_egui::viewport::Hit::Face { body: body.clone(), index: *index, point: *point };
                    let feature = solidcraft_ui_egui::vr_browser_menu::face_feature(app, &hit).and_then(|id| app.session.doc.feature(id));
                    Some(feature.map_or_else(|| solidcraft_ui_text::tr("vr.over_face").to_string(), |f| f.name.clone()))
                }
                Some(Sel::Body { name }) => Some(name.clone()),
                _ => None,
            };
            if let Some(sel) = chosen.as_ref().filter(|_| !shown.as_ref().is_some_and(|s| s.modelled)) {
                let t = solidcraft_theme::Tokens::get();
                boards[STICK_SIGNS + 1] = Some(Board {
                    text: name.clone().unwrap_or_default(),
                    at: shown.as_ref().map_or(ring.0, |s| s.middle),
                    height: Some(solidcraft_vr::tune!(TOOL_SIGN_HEIGHT)),
                    factor: 1.0,
                    look: sign::Look::Tool { icon: Some(icon_of(sel)) },
                    fill: t.dialog_body,
                    ink: t.form_ink,
                    bend: None,
                    axes: None,
                });
            }
            if let Some(name) = name {
                boards[ARC_LABEL] = ring_label_board(name, ring, shape);
            }
            carousel_draws = shown.map(|s| s.draws).unwrap_or_default();
        }
        if let Some(open) = &self.arc {
            let head_up = frame.eyes.as_ref().and_then(|e| e[0].pose.axes()).map(|[_, up, _]| up);
            // The controller as it is drawn (with the user's fit), and where its aim starts.
            let held = held_hands.get(open.hand).and_then(|h| Controller::at(h.grip.as_ref()?, h.aim.as_ref(), self.fits.get(open.hand)?));
            // STAGE: tool arc boards; view name; origin plane names
            arc_boards(&mut boards, open, set.fade, held.as_ref().zip(head.zip(head_up)));
        }
        // The kind of work of the tool the hand is on, beside its item (`kind_sign`).
        self.kind_sign.step(self.arc.as_ref(), dt);
        boards[KIND_NAME] = self.kind_sign.name();
        // What the controller still says while a hand changes a value or draws, where the tool
        // arc's name stands (which has the place while the arc is open): at the right controller,
        // or at the left one while the left hand pulls a handle. The values themselves stand at
        // what they measure (`labels`, below); here, the level's step and the snap (`handles`),
        // the Dimension tool's state (`sketch_edit`), a drawing tool's name while it is new and
        // what its point snaps onto (`sketch_draw`). Nothing when that is all there is.
        // A shape with no sizes standing yet (before its first point, a tool whose sizes are not
        // known) keeps the drawing's own readout: its words alone.
        let drawn = self.transform.as_ref().map(|t| self.sketch_draw.labels(app, t)).unwrap_or_default();
        let drawing = self.sketch_draw.controller(app);
        let named = self.labels.tool_name(drawing.as_ref().map(|(cmd, _)| *cmd), now);
        let drawing = match drawing {
            Some(_) if drawn.is_empty() => self.sketch_draw.readout().map(str::to_string),
            Some((cmd, hint)) => labels::joined([named.then(|| solidcraft_ui_egui::vr_sketch_draw::name(app, cmd)), hint]),
            None => None,
        };
        // The question about unsaved changes, at the right controller, the answer shown between
        // the arrows.
        if let Some(question) = &self.save_question {
            let name = solidcraft_ui_egui::documents::tabs_info(app).into_iter().nth(question.doc).map(|(name, _)| name).unwrap_or_default();
            let answer = ["vr.save_answer_save", "vr.save_answer_discard", "vr.save_answer_cancel"].get(question.focus).copied().unwrap_or("vr.save_answer_cancel");
            let text = solidcraft_ui_text::format("vr.save_question", &[("name", &name), ("answer", solidcraft_ui_text::tr(answer))]);
            let r = Hand::Right.index();
            let head_up = frame.eyes.as_ref().and_then(|e| e[0].pose.axes()).map(|[_, up, _]| up);
            let held = held_hands.get(r).and_then(|h| Controller::at(h.grip.as_ref()?, h.aim.as_ref(), self.fits.get(r)?));
            boards[ARC_LABEL] = held.zip(head.zip(head_up)).and_then(|(held, (eyes, up))| label_board(text, &held, eyes, up, true));
        }
        // While the favourite tools are set, which one is being picked (`quick_tools`).
        let other_words = self
            .handles
            .readout()
            .or_else(|| self.sketch_edit.controller())
            .or_else(|| self.quick.words(app, &self.sketch_draw).map(|words| (Hand::Right.index(), words)));
        let from_drawing = other_words.is_none() && drawing.is_some();
        let controller_words = other_words.or_else(|| drawing.map(|words| (Hand::Right.index(), words)));
        if boards[ARC_LABEL].is_none()
            && let Some((hand, text)) = controller_words
        {
            // The drawing's words (the tool's name) lie on the sketch tool ring, in the controller's
            // own frame, ahead of the front tool; the others face the eyes at the controller.
            let on_ring = from_drawing
                .then(|| {
                    let aim = held_hands.get(hand)?.aim?;
                    let (centre, axes) = pointer_centre(&aim, PointerSet::of(&set, hand == Hand::Left.index()).start)?;
                    let (ring, shape) = ring_of(&set, centre, axes, hand == Hand::Left.index());
                    ring_label_board(text.clone(), ring, shape)
                })
                .flatten();
            boards[ARC_LABEL] = on_ring.or_else(|| {
                let head_up = frame.eyes.as_ref().and_then(|e| e[0].pose.axes()).map(|[_, up, _]| up);
                let held = held_hands.get(hand).and_then(|h| Controller::at(h.grip.as_ref()?, h.aim.as_ref(), self.fits.get(hand)?));
                let right = hand != Hand::Left.index();
                held.zip(head.zip(head_up)).and_then(|(held, (eyes, up))| label_board(text, &held, eyes, up, right))
            });
        }
        // The arc's items whose tool has a 3D icon show it, once every icon is on the GPU; then
        // the tool carousel's, as many as there is room for.
        let mut icon_draws = match (&self.arc, icon_models) {
            (Some(open), Some(icons)) => arc_models(&mut boards, open, icons),
            _ => Vec::new(),
        };
        // The arranged arc's tool picker: its boards, and its shown tiles' 3D icons.
        if let Some(open) = &self.arc {
            let room = arc_icons::MAX_SHOWN.saturating_sub(icon_draws.len());
            icon_draws.extend(picker_boards(&mut boards, open, icon_models, room));
        }
        if icon_draws.len() < arc_icons::MAX_SHOWN {
            icon_draws.extend(icon_models.and_then(|icons| self.kind_sign.icon(icons)));
        }
        // The card of a tool called by its name, its 3D icon over it (`tool_card`).
        if let Some(card) = &self.tool_card {
            boards[TOOL_CARD] = Some(card.board());
            if icon_draws.len() < arc_icons::MAX_SHOWN {
                icon_draws.extend(icon_models.and_then(|icons| card.icon(icons, now)));
            }
        }
        // The standard view's name under the model where the view put it (`view_snap`): upright,
        // facing the head, as big to the eye at any distance, over everything; for
        // VIEW_LABEL_SECONDS, then fading out over VIEW_LABEL_FADE_SECONDS.
        if let Some((text, centre, radius, since)) = self.view_label.clone() {
            let age = now - since;
            let (stay, fade) = (solidcraft_vr::tune!(VIEW_LABEL_SECONDS).max(0.0), solidcraft_vr::tune!(VIEW_LABEL_FADE_SECONDS).max(0.01));
            if !(age <= stay + fade) {
                self.view_label = None;
            } else if let Some(head) = head {
                let t = solidcraft_theme::Tokens::get();
                // In tenths, so its picture is painted again only a few times as it fades.
                let alpha = ((if age <= stay { 1.0 } else { 1.0 - (age - stay) / fade }) * 10.0).round().clamp(0.0, 10.0) as f32 / 10.0;
                let away = between(head, centre).max(0.1);
                let below = radius.max(0.0) + solidcraft_vr::tune!(VIEW_LABEL_GAP) * away;
                boards[VIEW_LABEL] = Some(Board {
                    text,
                    at: [centre[0], centre[1] - below, centre[2]],
                    height: None,
                    factor: solidcraft_vr::tune!(VIEW_LABEL_SIZE).clamp(0.2, 5.0),
                    look: sign::Look::Sign,
                    fill: t.nav_tip.gamma_multiply(alpha),
                    ink: t.nav_tip_ink.gamma_multiply(alpha),
                    bend: None,
                    axes: None,
                });
            }
        }
        // The standard views' centre, to tune them (`VrSettings::view_snap_debug`), while they are
        // there to be used: a dot where the last view put the model's middle and the threshold's
        // circle round it, and a dim dot where a view would put it now, while that is elsewhere.
        if set.view_snap_debug && self.view_idle {
            let t = solidcraft_theme::Tokens::get();
            let board = |at: [f64; 3], height: f64, look: sign::Look| Board {
                text: String::new(),
                at,
                height: Some(height),
                factor: 1.0,
                look,
                fill: t.nav_tip,
                ink: t.nav_tip_ink,
                bend: None,
                axes: None,
            };
            let dot = solidcraft_vr::tune!(VIEW_DEBUG_DOT);
            if let Some(kept) = self.view_anchor {
                boards[VIEW_DEBUG] = Some(board(kept, dot, sign::Look::RollbackDot { lit: true }));
                let threshold = f64::from(set.view_snap_threshold);
                if threshold > 0.0 {
                    boards[VIEW_DEBUG + 1] = Some(board(kept, 2.0 * threshold, sign::Look::Progress { steps: sign::PROGRESS_STEPS }));
                }
            }
            if let Some(candidate) = self.view_candidate.filter(|c| self.view_anchor.is_none_or(|kept| between(kept, *c) > 1e-3)) {
                boards[VIEW_DEBUG + 2] = Some(board(candidate, dot * 0.7, sign::Look::RollbackDot { lit: false }));
            }
        }
        // The origin planes' names, faint white, lying at each plane's middle as the design view
        // shows the planes (`viewport::origin_planes`): Base (XY), Front (XZ), Side (YZ). Read
        // from the head's side, never mirrored; Front's and Side's up the model's Z, Base's away
        // from the head. Boards take no pick: the plane under one is picked as ever. With the
        // corner widget (`origin_widget`) its own names instead, in its panels.
        let corner = app.viewport.headset_origin;
        // The widget's planes open with the right laser on its centre (`origin_widget::on_centre`),
        // stay open while it is anywhere on the widget (the centre, a plane, an axis), and close a
        // little while after it leaves, at once once a plane is picked, and never in a sketch;
        // with `ORIGIN_OPEN_WHEN_EMPTY` they stay open in a design with nothing in it. Only open
        // are they picked (`ViewportState::headset_origin_open`).
        {
            use solidcraft_ui_egui::viewport::Hit;
            let r = Hand::Right.index();
            let hovered = app.viewport.hover.clone();
            let on_plane = matches!(&hovered, Some(Hit::Plane { name, .. }) if origin_widget::NAMES.contains(&name.as_str()));
            let on_axis = matches!(&hovered, Some(Hit::Axis { name, .. }) if matches!(name.as_str(), "X" | "Y" | "Z"));
            let origin_room = self.transform.map(|t| t.apply([0.0; 3]));
            let centre = hands[r]
                .aim
                .as_ref()
                .zip(origin_room)
                .and_then(|(aim, origin)| Some((aim.position, aim.axes()?, origin)))
                .is_some_and(|(from, [_, _, back], origin)| origin_widget::on_centre(from, back.map(|v| -v), origin));
            // The planes open with the laser near the origin: within `origin_widget::OPEN_REACH`
            // of L of it (the laser's distance), a wider region than the centre's.
            let half_room = self.transform.map_or(0.0, |t| origin_widget::half(t.scale) * t.scale);
            let near = hands[r]
                .aim
                .as_ref()
                .zip(origin_room)
                .and_then(|(aim, origin)| Some((aim.position, aim.axes()?, origin)))
                .is_some_and(|(from, [_, _, back], origin)| origin_widget::opens(from, back.map(|v| -v), origin, half_room))
                || centre;
            let sketching = solidcraft_ui_egui::vr_sketch_edit::in_sketch(app);
            let empty = origin_widget::open_when_empty() && model_box(app).is_none();
            if near || (self.origin_opened && (on_plane || on_axis)) {
                self.origin_seen = now;
            }
            // A light tick as the laser comes onto the centre (not where the cursor snaps to the
            // origin on a selected plane: that snap ticks already).
            let snapping = self.origin_selected.is_some() && !self.origin_reopened;
            if corner && !sketching && centre && !self.origin_on_centre && !snapping {
                buzz(session, Hand::Right, Pulse::TICK);
            }
            self.origin_on_centre = centre;
            // The right trigger as read, for the clicks at the centre with a plane selected.
            let trigger = hands[r].trigger >= 0.5;
            let (pressed, released) = (trigger && !self.origin_trigger, !trigger && self.origin_trigger);
            self.origin_trigger = trigger;
            if let Some(k) = self.origin_selected {
                // A plane selected (a click on it picked it): it stays, the others folded away, and
                // the widget does not close as the laser leaves. A click at the centre (let go
                // without a drag opening a sketch) opens the others again; then a click on the
                // selected one folds them again (on another, the selection changes to it).
                if pressed && centre && !self.origin_reopened {
                    self.origin_centre_press = true;
                }
                if released && std::mem::take(&mut self.origin_centre_press) && app.session.active_sketch.is_none() {
                    self.origin_reopened = true;
                    // The click that opens the three planes again: a firmer tick.
                    buzz(session, Hand::Right, Pulse::GRAB);
                }
                let on_selected = matches!(&hovered, Some(Hit::Plane { name, .. }) if origin_widget::NAMES.get(k).is_some_and(|n| n == name));
                if pressed && self.origin_reopened && on_selected {
                    self.origin_reopened = false;
                }
                self.origin_opened = true;
            } else {
                self.origin_centre_press = false;
                self.origin_opened = corner
                    && !sketching
                    && (near || empty || (self.origin_opened && now - self.origin_seen <= origin_widget::close_after_seconds()));
            }
            let goals: [bool; 3] = match self.origin_selected {
                Some(k) => [0, 1, 2].map(|i| i == k || self.origin_reopened),
                None => [self.origin_opened; 3],
            };
            app.viewport.headset_origin_open = goals;
            let step = dt / origin_widget::open_seconds();
            for (open, goal) in self.origin_open.iter_mut().zip(goals) {
                let goal = if goal { 1.0 } else { 0.0 };
                *open = if *open < goal { (*open + step).min(goal) } else { (*open - step).max(goal) };
            }
            // The dashed outlines by the widget's size to the eye.
            let half_room = self.transform.map_or(0.0, |t| origin_widget::half(t.scale) * t.scale);
            self.origin_near = head.zip(origin_room).is_some_and(|(head, origin)| origin_widget::near(head, origin, half_room, self.origin_near));
            let step = dt / origin_widget::detail_seconds();
            let goal = if self.origin_near { 1.0 } else { 0.0 };
            self.origin_detail = if self.origin_detail < goal { (self.origin_detail + step).min(goal) } else { (self.origin_detail - step).max(goal) };
        }
        // The widget's plane the design's pointer is on (the one a press takes) eases in to the
        // hover's look, the others out (`origin_widget::HOVER_SECONDS`).
        {
            let on = match &app.viewport.hover {
                Some(solidcraft_ui_egui::viewport::Hit::Plane { name, .. }) => Some(name.as_str()),
                _ => None,
            };
            let step = dt / origin_widget::hover_seconds();
            for (k, name) in origin_widget::NAMES.iter().enumerate() {
                if let Some(h) = self.origin_hover.get_mut(k) {
                    let goal = if corner && on == Some(*name) { 1.0 } else { 0.0 };
                    *h = if *h < goal { (*h + step).min(goal) } else { (*h - step).max(goal) };
                }
            }
        }
        // Each plane's name stands up along its panel's direction that looks most up to the user
        // (`origin_widget::up_scores`): another only once it is clearly better
        // (`origin_widget::up_switch_margin`), the name fading out and in again as it changes.
        if let (Some(t), Some(head)) = (self.transform, head) {
            let scores = origin_widget::up_scores(&t, head, origin_widget::half(t.scale));
            let step = dt * 2.0 / origin_widget::up_fade_seconds();
            for (k, scores) in scores.into_iter().enumerate() {
                let (Some(scores), Some(up), Some(next), Some(fade)) =
                    (scores, self.origin_up.get_mut(k), self.origin_up_next.get_mut(k), self.origin_up_fade.get_mut(k))
                else {
                    continue;
                };
                let best = (0..4).max_by(|a, b| scores[*a].total_cmp(&scores[*b])).unwrap_or(0);
                let now_score = scores.get(*up).copied().unwrap_or(f64::NEG_INFINITY);
                if best != *up && scores[best] > now_score + origin_widget::up_switch_margin() {
                    *next = Some(best);
                }
                match *next {
                    Some(to) => {
                        *fade = (*fade - step).max(0.0);
                        if *fade <= 0.0 {
                            *up = to;
                            *next = None;
                        }
                    }
                    None => *fade = (*fade + step).min(1.0),
                }
            }
        }
        if corner && !solidcraft_ui_egui::vr_sketch_edit::in_sketch(app) && let (Some(t), Some(head)) = (self.transform, head) {
            let look = OriginLook {
                hover: self.origin_hover,
                open: self.origin_open,
                detail: self.origin_detail,
                selected: self.origin_selected,
                snap: self.origin_snap,
                ups: std::array::from_fn(|k| (self.origin_up[k], self.origin_up_fade[k])),
            };
            let widget = origin_widget_of(app, &t, head, look);
            let share = f64::from(sign::LABEL_FONT) / f64::from(sign::LABEL_PX[1]);
            for (k, label) in origin_widget::labels(&widget, share).into_iter().enumerate() {
                let Some(label) = label else { continue };
                // In tenths, so its picture is painted again only a few times as it fades.
                let fade = ((label.shows * 10.0).round().clamp(0.0, 10.0) * 10.0) as u8;
                boards[PLANE_LABELS + k] = Some(Board {
                    text: label.words,
                    at: label.at,
                    height: Some(label.height),
                    factor: 1.0,
                    look: sign::Look::FadedLabel { right: label.right_aligned, fade, ink: [255; 3] },
                    fill: egui::Color32::TRANSPARENT,
                    ink: egui::Color32::WHITE,
                    bend: None,
                    axes: Some([label.right, label.up]),
                });
            }
            // The axes' letters, near enough (as the dashed outlines are).
            for (k, letter) in origin_widget::axis_letters(&widget, share).into_iter().enumerate() {
                let Some(letter) = letter else { continue };
                let fade = ((letter.shows * 10.0).round().clamp(0.0, 10.0) * 10.0) as u8;
                boards[AXIS_LETTERS + k] = Some(Board {
                    text: letter.letter.to_string(),
                    at: letter.at,
                    height: Some(letter.height),
                    factor: 1.0,
                    look: sign::Look::FadedLabel { right: false, fade, ink: letter.colour },
                    fill: egui::Color32::TRANSPARENT,
                    ink: egui::Color32::WHITE,
                    bend: None,
                    axes: Some([letter.right, letter.up]),
                });
            }
        }
        if !corner && let (Some(t), Some(head)) = (self.transform, head) {
            let sub = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|i| a[i] - b[i]);
            let scale = |a: [f64; 3], s: f64| a.map(|v| v * s);
            let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
            let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            let unit = |a: [f64; 3]| {
                let l = (0..3).map(|i| a[i] * a[i]).sum::<f64>().sqrt();
                (l.is_finite() && l > 1e-12).then(|| a.map(|v| v / l))
            };
            let ink = egui::Color32::from_white_alpha((solidcraft_vr::tune!(PLANE_LABEL_OPACITY).clamp(0.0, 1.0) * 255.0).round() as u8);
            let room_way = |at: [f64; 3], way: [f64; 3]| unit(sub(t.apply([0, 1, 2].map(|k| at[k] + way[k])), t.apply(at)));
            for (k, (name, normal, quad)) in solidcraft_ui_egui::viewport::origin_planes(app).into_iter().take(3).enumerate() {
                let words = match name {
                    "XY" => "vr.plane_base",
                    "XZ" => "vr.plane_front",
                    "YZ" => "vr.plane_side",
                    _ => continue,
                };
                let corners = quad.map(|p| [p.x, p.y, p.z]);
                let middle = [0, 1, 2].map(|i| corners.iter().map(|c| c[i]).sum::<f64>() / 4.0);
                let side = between(t.apply(corners[0]), t.apply(corners[1]));
                let centre = t.apply(middle);
                let Some(mut n) = room_way(middle, [normal.x, normal.y, normal.z]) else { continue };
                if dot(n, sub(head, centre)) < 0.0 {
                    n = scale(n, -1.0);
                }
                let up_wanted = if name == "XY" { sub(centre, head) } else { room_way(middle, [0.0, 0.0, 1.0]).unwrap_or([0.0, 1.0, 0.0]) };
                let Some(up) = unit(sub(up_wanted, scale(n, dot(up_wanted, n)))) else { continue };
                let right = cross(up, n);
                boards[PLANE_LABELS + k] = Some(Board {
                    text: solidcraft_ui_text::tr(words).to_string(),
                    // A hair toward the head off the plane, so the plane does not cut it.
                    at: [0, 1, 2].map(|i| centre[i] + n[i] * 0.001),
                    height: Some(side * solidcraft_vr::tune!(PLANE_LABEL_SIZE).clamp(0.01, 1.0)),
                    factor: 1.0,
                    look: sign::Look::Sign,
                    fill: egui::Color32::TRANSPARENT,
                    ink,
                    bend: None,
                    axes: Some([right, up]),
                });
            }
        }
        // The laser pointers' setup aid: each controller's centre point as a bright dot over
        // everything, and a thin line along its ray to where the ray starts.
        if set.pointer_show_centre {
            let t = solidcraft_theme::Tokens::get();
            for hand in Hand::BOTH {
                let i = hand.index();
                let start = PointerSet::of(&set, hand == Hand::Left).start;
                let Some((centre, [_, up, back])) = held_hands[i].aim.as_ref().and_then(|aim| pointer_centre(aim, start)) else { continue };
                let board = |at: [f64; 3], height: f64, look: sign::Look, axes: Option<[[f64; 3]; 2]>| Board {
                    text: String::new(),
                    at,
                    height: Some(height),
                    factor: 1.0,
                    look,
                    fill: t.nav_tip,
                    ink: t.nav_tip_ink,
                    bend: None,
                    axes,
                };
                boards[POINTER_AID + 2 * i] = Some(board(centre, 0.006, sign::Look::RollbackDot { lit: true }, None));
                if start > 1e-4 {
                    // The bar's picture is shaped as a Browser row, its line all of it but a tenth
                    // of its height at each end: that line as long as the start distance.
                    let height = start / (f64::from(sign::BROWSER_ROW_PX[0]) / f64::from(sign::BROWSER_ROW_PX[1]) - 0.2);
                    let forward = back.map(|v| -v);
                    let middle = [0, 1, 2].map(|k| centre[k] + forward[k] * start * 0.5);
                    boards[POINTER_AID + 2 * i + 1] = Some(board(middle, height, sign::Look::RollbackBar { lit: false }, Some([forward, up])));
                }
            }
        }
        // The tool in hand: the active tool's icon on the front of the right controller, face up
        // (not while the right hand holds the tool arc, which shows the tools itself, nor in a
        // sketch drawn in, where the tool ring's front icon is the tool in hand).
        {
            let r = Hand::Right.index();
            let in_sketch = self.sketch_draw.picks_tools(app);
            let active = (set.tool_in_hand && !holding_arc(self.arc.as_ref(), r) && !in_sketch)
                .then(|| solidcraft_ui_egui::vr_tools::active_tool(app))
                .flatten();
            let held = held_hands.get(r).and_then(|h| Controller::at(h.grip.as_ref()?, h.aim.as_ref(), self.fits.get(r)?));
            let room = arc_icons::MAX_SHOWN.saturating_sub(icon_draws.len());
            // STAGE: tool in hand; Browser menu cards; joints
            icon_draws.extend(self.tool_in_hand.step(active, held.as_ref(), &set, dt, &mut boards, icon_models.filter(|_| room > 0)));
        }
        let room = arc_icons::MAX_SHOWN.saturating_sub(icon_draws.len());
        icon_draws.extend(carousel_draws.into_iter().take(room));
        let accent = vr_accent(ctx, &set);
        // The Browser menu's cards (`browser_menu`): its signs, and its groups' 3D icons where
        // the sculpted set has one and there is room for it (else the group's flat icon).
        let room = arc_icons::MAX_SHOWN.saturating_sub(icon_draws.len());
        icon_draws.extend(self.browser_menu.boards(&mut boards, BROWSER_MENU, icon_models, room));
        // The sketch pick list's rows in the same places (it shows only while those are free).
        if let Some(pick) = self.sketch_pick.as_ref().filter(|_| !self.browser_menu.holds(browser_menu::HAND)) {
            pick.boards(&mut boards, BROWSER_MENU);
        }
        // The joints' glyphs at the joints: the nearest where there are more than there is room
        // for, each as big to the eye wherever it is, each joint keeping its slot (and so its
        // painted glyph) while it is shown.
        let shown_joints = match (set.joints, self.transform, head) {
            (true, Some(t), Some(head)) => {
                let far = |p: &[f64; 3]| (0..3).map(|k| (p[k] - head[k]).powi(2)).sum::<f64>();
                let marks = self.joint_marks.get(app).iter().map(|m| {
                    let at = t.apply(m.at);
                    (far(&at), (m.id, at, m.badge))
                });
                nearest(marks.collect(), MAX_JOINTS)
            }
            _ => Vec::new(),
        };
        let ids: Vec<u64> = shown_joints.iter().map(|(_, (id, _, _))| *id).collect();
        let tokens = solidcraft_theme::Tokens::get();
        for ((far, (_, at, badge)), k) in shown_joints.into_iter().zip(self.joint_slots.assign(&ids)) {
            let Some(k) = k else { continue };
            let height = (far.sqrt() * JOINT_PER_METRE).clamp(JOINT_MIN, JOINT_MAX) * f64::from(set.sign_size);
            boards[JOINTS + k] = Some(Board {
                text: String::new(),
                at,
                height: Some(height),
                factor: 1.0,
                look: sign::Look::Joint { badge },
                fill: tokens.nav_tip,
                ink: tokens.nav_tip_ink,
                bend: None,
                axes: None,
            });
        }
        // What the signs and the window are painted in: the window's fonts and the theme.
        let fonts = ctx.fonts(|f| sign::fonts_fingerprint(f.definitions()));
        let theme = self.theme.generation(tokens);
        // STAGE: windows repainted; dimensions; labels; marks
        // The Browser's window drawn again where it needs to be, then its board: a new picture
        // made by this drawing is bound anew (its generation is read after it is made).
        if window_open && let Some(panel) = self.panel.as_mut() {
            panel.paint(rs, ctx, fonts, theme, app, window, now, &mut self.belt.shows);
        }
        let panel = self.panel.as_ref().filter(|_| window_open);
        let picture = panel.and_then(panel::Panel::picture);
        if let (Some(surface), Some(panel)) = (browser.filter(|_| window_open), panel) {
            boards[WINDOW] = Some(Board {
                text: panel.generation.to_string(),
                at: surface.middle(),
                height: Some(surface.size()[1]),
                factor: 1.0,
                // The picture last drawn, stretched over its size now while a corner resizes it.
                look: sign::Look::Picture { size: self.browser_frame.pixels() },
                fill: tokens.dialog_body,
                ink: tokens.form_ink,
                bend: surface.bend(),
                axes: surface.axes(),
            });
        }
        // The Options window likewise, standing where it was put.
        self.options.paint(rs, ctx, fonts, theme, app, now);
        boards[OPTIONS] = self.options.board(&tokens);
        // The windows' controls: their bars, dots, a corner's handle, a dot's name, the More menu.
        let browser_controls = if window_open { self.browser_frame.boards() } else { Default::default() };
        let options_controls = if self.options.place().is_some() { self.options.frame.boards() } else { Default::default() };
        // The tool picker's too, while its window shows (not while a tool is carried from it).
        let picker_controls = self.arc.as_ref().filter(|open| open.window_shown()).map(|open| open.picker_frame.boards()).unwrap_or_default();
        for (k, board) in browser_controls.into_iter().chain(options_controls).chain(picker_controls).enumerate() {
            boards[FRAMES + k] = board;
        }
        boards[RATE] = self.display.board(session, &set, frame.eyes.as_ref(), now, dt);
        // The tool arc's workings, while they are shown (Options › Tool arc).
        let workings = self.arc.as_ref().filter(|_| set.arc_workings).and_then(|open| open.arc.workings());
        for (k, board) in self.arc_readout.boards(workings.as_ref(), now, f64::from(set.sign_size)).into_iter().enumerate() {
            boards[ARC_WORKINGS + k] = board;
        }
        // The open sketch's dimensions' values (`sketch_edit`); the one the right grip changes as
        // the hand has it now, ahead of the sketch (written to its sign at most every tenth of a
        // second, `labels`).
        self.sketch_edit.boards(&mut boards, SKETCH_DIMS);
        // The relation the line being drawn will get, level or plumb: its glyph dimmed, beside
        // the line's middle, until the line is made (`sketch_draw`).
        if let (Some((level, at)), Some(t)) = (self.sketch_draw.axis_glyph(), self.transform.as_ref()) {
            let glyph = solidcraft_ui_egui::vr_sketch_edit::pending_glyph(if level { "Horizontal" } else { "Vertical" });
            boards[SKETCH_DIMS + sketch_edit::PENDING_GLYPH] = Some(Board {
                text: String::new(),
                at: t.apply(at),
                height: Some(sketch_edit::glyph_size()),
                factor: 1.0,
                look: sign::Look::Glyph { glyph },
                fill: glyph.fill,
                ink: glyph.ink,
                bend: None,
                axes: None,
            });
        }
        // A point or a curve of the sketch being dragged: where it is and, under that, how far it
        // has gone, lying on the sketch just above it beside the point, read from the head.
        let dragged = sketch_edit::drag_letters().zip(self.transform.as_ref()).zip(head).and_then(|((letters, t), head)| {
            let (at, coords, delta) = self.sketch_edit.drag_readout(app)?;
            let normal = room_direction(t, at, solidcraft_ui_egui::vr_sketch_draw::normal(app)?)?;
            let at = t.apply(at);
            let normal = if vector::dot(normal, vector::sub(head, at)) < 0.0 { vector::scale(normal, -1.0) } else { normal };
            Some((letters, at, normal, flat_axes(normal, at, head)?, [coords, delta]))
        });
        match dragged {
            Some((letters, at, normal, [right, up], lines)) => {
                let height = letters * f64::from(sign::LABEL_PX[1]) / f64::from(sign::LABEL_FONT);
                let width = height * f64::from(sign::LABEL_PX[0]) / f64::from(sign::LABEL_PX[1]);
                // Each line starts a letter right of the point: its picture's words start a
                // third of a letter in from its left edge.
                let start = vector::add(vector::add(at, vector::scale(normal, letters * 0.3)), vector::scale(right, letters * 0.7 + width * 0.5));
                let inks = [[255, 255, 255], sketch_edit::DRAG_DELTA_INK];
                let rows = [3.1, 1.6];
                let slots = [sketch_edit::DRAG_COORDS, sketch_edit::DRAG_DELTA];
                for (k, text) in lines.into_iter().enumerate() {
                    let text = labels::paced(&mut self.drag_words[k], text, now);
                    boards[SKETCH_DIMS + slots[k]] = Some(Board {
                        text,
                        at: vector::add(start, vector::scale(up, letters * rows[k])),
                        height: Some(height),
                        factor: 1.0,
                        look: sign::Look::FadedLabel { right: false, fade: 100, ink: inks[k] },
                        fill: egui::Color32::TRANSPARENT,
                        ink: egui::Color32::WHITE,
                        bend: None,
                        axes: Some([right, up]),
                    });
                }
            }
            None => self.drag_words = [None, None],
        }
        let live = self.sketch_edit.scrubbed().map(|(id, text)| (id.to_string(), text));
        let live_text = self.labels.live(live.as_ref().map(|(_, text)| text.clone()), now);
        if let (Some((id, _)), Some(text)) = (live, live_text)
            && let Some(Some(board)) = self.sketch_edit.slot_of(&id).and_then(|slot| boards.get_mut(SKETCH_DIMS + slot))
        {
            board.text = text;
        }
        // The values a hand is on, pulls or draws, standing at what they measure (`labels`): a
        // handle's beside it, a shape's sizes at the shape.
        let measured: Vec<labels::Label> = self.handles.label().into_iter().chain(drawn).collect();
        self.labels.boards(&mut boards, LABELS, &measured, head, f64::from(set.sign_size), now);
        let workings_marks = workings.zip(head).map(|(w, head)| arc_workings::marks(&w, head, &arc_workings::Colours::of(&tokens, accent.color)));
        // The running tool's handles on the model, in the VR accent (a locked one dimmed).
        let handle_marks = {
            let linear = |c: egui::Color32| {
                let l = egui::Rgba::from(c);
                [l.r(), l.g(), l.b()]
            };
            self.handles.vertices(head, linear(accent.color), linear(tokens.text_dim))
        };
        // The open sketch's dimensions, what the grab sphere is on of it and the Dimension tool's
        // picks (`sketch_edit`).
        let sketch_marks = {
            let accent = egui::Rgba::from(accent.color);
            self.sketch_edit.vertices(head, [accent.r(), accent.g(), accent.b()])
        };
        // The design Origin as the corner widget (`origin_widget`), while it is the style.
        // Not in a sketch: there the sketch's own origin arrows stand alone (`sketch_edit`).
        let widget_shown = app.viewport.headset_origin && !solidcraft_ui_egui::vr_sketch_edit::in_sketch(app);
        let (mut origin_marks, origin_fills) = match (widget_shown, self.transform, head) {
            (true, Some(t), Some(head)) => {
                let look = OriginLook {
                    hover: self.origin_hover,
                    open: self.origin_open,
                    detail: self.origin_detail,
                    selected: self.origin_selected,
                    snap: self.origin_snap,
                    ups: std::array::from_fn(|k| (self.origin_up[k], self.origin_up_fade[k])),
                };
                origin_widget::vertices(&origin_widget_of(app, &t, head, look))
            }
            _ => (Vec::new(), Vec::new()),
        };
        // The little headset (`pull_off`, `headset_mini`): while the settings menu is on the
        // "pull the headset off" gesture's own settings, or it is set to stay.
        let (mini_marks, mini_solid) = {
            let shows = solidcraft_vr::headset_mini::stays() || context_menu::on_headset(app);
            pull_off::mini(&mut self.pull_off, shows, &pull_off::colours(accent.color), now)
        };
        // The gaze's ring and cross on the true gaze, as far as the right ray stops (`gaze`):
        // drawn with the widget's lines, after them.
        origin_marks.truncate(origin_widget::MAX_LINES);
        if let (Some(aim), Some(head)) = (self.gaze.as_ref(), head) {
            origin_marks.extend(gaze::vertices(head, aim, reach[Hand::Right.index()], f64::from(set.gaze_accuracy)));
        }
        // STAGE: cursor rings; blurs
        // Each cursor's ring (`cursor_ring`): at the point a grip holds on the model, solid for
        // the whole hold (the right one's collapsing as the trigger's hold on an armed face goes);
        // lying as the surface under it does.
        let armed = self.face_edit.map(|(_, _, held)| held / solidcraft_vr::tune!(FACE_EDIT_HOLD_SECONDS).max(1e-3)).or(self
            .sketch_hold
            .map(|(_, held)| held / sketch_hold_seconds().max(1e-3)));
        let cursors: [Cursor; 2] = std::array::from_fn(|i| {
            let held = held_at[i].map(|(at, _)| at);
            let armed = if i == Hand::Right.index() { armed.or(held.map(|_| 0.0)) } else { held.map(|_| 0.0) };
            // Always at the laser's end (its reach along this frame's ray), never at the stored
            // point, which a two-hand move can carry a little off the ray.
            Cursor { at: None, normal: self.ring_normals[i], armed }
        });
        // The blur round the tool arc (`arc_blur`) eases in while the model's box comes near the
        // arc's cards as either eye sees them (bodies drawn moved, on the renderer's moving layer,
        // may be off their box: near), and out while it is clear; at 0 nothing extra is drawn.
        let mut arc_cards = self.arc.as_ref().filter(|_| set.arc_blur).map(|open| open.arc.cards()).unwrap_or_default();
        // The open Browser menu is blurred round the same way (`BrowserMenu::blur_cards`): one
        // band and one strength serve both menus, each blurred only where the model is near it;
        // the menu's only while the `MENU_BLUR` switch is on (`switches`).
        if set.arc_blur && switches.menu_blur {
            arc_cards.extend(self.browser_menu.blur_cards());
        }
        // STAGE: words on the sketch
        // The relations on the sketch in their blurred look (`relation_row`): the model blurred
        // behind their ground, as it lay last frame.
        let row_frame = self.transform.as_ref().zip(self.sketch_edit.plane()).and_then(|(t, (o, x, y))| {
            let origin = t.apply(o);
            let scale = vector::distance(t.apply(vector::add(o, x)), origin);
            Some(relation_row::Frame { origin, x: room_direction(t, o, x)?, y: room_direction(t, o, y)?, scale })
        });
        if set.arc_blur
            && let Some(row) = self.relation_row.as_ref()
        {
            arc_cards.extend(row.blur_cards(row_frame));
        }
        // The arranged arc's tool picker: one card as big as its window, so the model is blurred
        // behind it.
        if set.arc_blur
            && let Some(picker) = self.arc.as_ref().filter(|open| open.window_shown()).and_then(|open| open.picker.as_ref())
        {
            let (centre, axes) = picker.frame();
            let g = picker.grid();
            arc_cards.push(tool_arc::Card {
                entry: tool_arc::Entry::Item(PICKER_BLUR_PLACE),
                place: tool_arc::Place::Row(PICKER_BLUR_PLACE),
                at: centre,
                axes,
                scale: g.width.max(g.height) / tool_arc::CARD_SIZE,
                hover: 0.0,
                spin: 0.0,
                marks: tool_arc::Marks::default(),
            });
        }
        let arc_near = !arc_cards.is_empty()
            && (source.is_some_and(|s| s.frame.moving.is_some())
                || match (self.transform.as_ref(), model_box(app), frame.eyes.as_ref()) {
                    (Some(t), Some([min, max]), Some(eyes)) => {
                        let corners = arc_blur::corners(min, max).map(|c| t.apply(c));
                        eyes.iter().filter_map(view::room_view_proj).any(|vp| arc_blur::reaches(&arc_cards, &vp, &corners))
                    }
                    _ => false,
                });
        self.arc_fade = arc_blur::ease(self.arc_fade, arc_near, dt);
        (self.arc_near, self.arc_cards) = (arc_near, arc_cards.len());
        let language = app.preferences.language.as_str();
        let ray_length = f64::from(set.ray_length);
        // The tool's figure at the right laser's end goes away while a shape is drawn, and the
        // dashes near the laser's end say how many tools the kind in hand has (`laser_tip`).
        self.tip_shows = laser_tip::fade(self.tip_shows, self.sketch_draw.busy(), dt);
        let tool_dashes = self.quick.dashes(app, &self.sketch_draw).or_else(|| {
            let (family, way) = solidcraft_ui_egui::vr_sketch_draw::family_of(self.sketch_draw.tool_shown(app)?)?;
            let count = solidcraft_ui_egui::vr_sketch_draw::FAMILIES.get(family)?.len();
            (count > 1).then_some(laser_tip::Dashes { count, active: way, favourite: false })
        });
        // Where the right laser meets the open sketch: the place, the right and the up of words
        // lying there to be read from the head, and the tool figure's measure there. Not while
        // the hand is on a window, the belt or a tool arc: its laser ends there, and the line on
        // from it meets the sketch somewhere the eyes are not.
        let on_sketch = row_frame.zip(head).filter(|_| sketch_free).and_then(|(frame, head)| {
            let at = frame.hit(boxed[Hand::Right.index()].aim.as_ref()?)?;
            let [right, up] = flat_axes(frame.toward(at, head)?, at, head)?;
            Some((at, right, up, laser_tip::measure(head, at)))
        });
        // What is said to the right hand lies there, where the eyes are, and not at the
        // controller: over the laser's point, clear of the tool's name and of the relations.
        if solidcraft_vr::tune!(SURFACE_SAID) > 0.5
            && let Some((at, right, up, measure)) = on_sketch
            && let Some(said) = boards[2 + Hand::Right.index()].take()
        {
            let row = if self.relation_row.is_some() { SURFACE_SAID_OVER_ROW } else { 0.0 };
            let lift = (solidcraft_vr::tune!(SURFACE_SAID_LIFT).clamp(0.0, 80.0) + row) * measure;
            boards[SKETCH_WORDS + 1] = Some(Board {
                at: [0, 1, 2].map(|k| at[k] + up[k] * lift),
                height: Some(solidcraft_vr::tune!(SURFACE_SAID_SIZE).clamp(1.0, 40.0) * measure),
                axes: Some([right, up]),
                ..said
            });
        }
        if let Some((text, since)) = self.tool_named.clone() {
            let fade = laser_tip::name_fade(now - since);
            // The name of the tool just picked, on the sketch in the middle over the tool's
            // figure for a moment, fading out.
            if fade > 0
                && solidcraft_vr::tune!(SURFACE_NAME) > 0.5
                && let Some((at, right, up, measure)) = on_sketch
            {
                let t = solidcraft_theme::Tokens::get();
                let lift = solidcraft_vr::tune!(SURFACE_NAME_LIFT).clamp(0.0, 80.0) * measure;
                let letters = solidcraft_vr::tune!(SURFACE_NAME_SIZE).clamp(0.5, 40.0) * measure;
                boards[SKETCH_WORDS] = Some(Board {
                    text,
                    at: [0, 1, 2].map(|k| at[k] + up[k] * lift),
                    height: Some(letters * f64::from(sign::LABEL_PX[1]) / f64::from(sign::LABEL_FONT)),
                    factor: 1.0,
                    look: sign::Look::FadedName { fade },
                    fill: t.nav_tip,
                    ink: t.nav_tip_ink,
                    bend: None,
                    axes: Some([right, up]),
                });
            }
            if fade == 0 {
                self.tool_named = None;
            }
        }
        // The line over the work of what is said aloud ([`VoiceLine`]): while the right A holds the
        // microphone open for a tool's value, "Say a value" and then the words as they are heard, over
        // the place its laser was on as it opened (the ray may drift, the words stay).
        if self.value_held.is_some() && self.mic_listens {
            let r = Hand::Right.index();
            let at = self.voice_line.take().filter(|line| line.until.is_none()).map(|line| line.at);
            let at = at.or_else(|| marks::ray_end(boxed[r].aim.as_ref()?, reach[r], ray_length));
            let text = self.spoken.live(now).unwrap_or_else(|| solidcraft_ui_text::tr("vr.say_value").to_string());
            self.voice_line = at.map(|at| VoiceLine { text, at, under: false, until: None });
        } else if let Some(at) = self.trigger_call.line() {
            // The same while the trigger pulled all the way on the model listens for a tool's name;
            // let go, only the words, until they have named one or none (`trigger_call`).
            let ask = self.trigger_call.listens().then(|| solidcraft_ui_text::tr("vr.say_tool").to_string());
            self.voice_line = self.spoken.live(now).or(ask).map(|text| VoiceLine { text, at, under: false, until: None });
        } else if let Some(at) = self.mic_stood {
            // Under the arc's microphone, the words alone as they are heard; let go there, until they
            // have named a tool or none.
            let heard = self.spoken.live(now).filter(|_| self.mic.is_some() || self.tool_call.waits());
            self.voice_line = heard.map(|text| VoiceLine { text, at, under: true, until: None });
        } else if self.voice_line.as_ref().is_some_and(|line| line.until.is_none_or(|until| now > until)) {
            self.voice_line = None;
        }
        if let Some((line, head)) = self.voice_line.as_ref().zip(head) {
            boards[VOICE_LINE] = Some(line.board(head));
        }
        // STAGE: relation list and row boards
        // The relation list at the right laser (`relation_popup`): it stands where the laser
        // ended as it opened, and the hand's way sideways goes through it.
        if let Some(popup) = self.relation_popup.as_mut() {
            let tip_hand = Hand::Right.index();
            let aim = boxed[tip_hand].aim.as_ref();
            let end = aim.and_then(|aim| marks::ray_end(aim, reach[tip_hand], ray_length));
            if popup.step(aim, head, end, dt) {
                buzz(session, Hand::Right, Pulse::TICK);
            }
            popup.boards(&mut boards, RELATION_POPUP);
        }
        // The relations on the sketch (`relation_row`): they lie in a row on the open
        // sketch's plane through where the right laser met it, and pass under the laser as it
        // moves along the row.
        if let Some(row) = self.relation_row.as_mut() {
            let frame = row_frame;
            if row.step(frame, boxed[Hand::Right.index()].aim.as_ref(), head, dt) {
                buzz(session, Hand::Right, Pulse::TICK);
            }
            row.hear(self.mic, self.spoken.live(now));
            row.boards(frame, &mut boards, RELATION_ROW);
        }
        // STAGE: scene; GPU draw; end of the frame
        let scene = Scene {
            picture,
            options: self.options.picture(),
            world: [set.grid, set.horizon, set.grid_reach],
            source,
            transform: self.transform.as_ref(),
            hands: &boxed,
            held,
            floor,
            reach,
            ray_length,
            boards,
            head,
            ctx,
            language,
            fonts,
            theme,
            cut,
            cut_slot,
            outline,
            section_marks,
            passthrough: session.passthrough(),
            controllers: draws,
            live_models: self.models.keys().copied().collect(),
            icons: icon_draws,
            icon_colours: arc_icons::colours(&tokens, accent.color),
            accent,
            preview: &self.design_pointer.preview,
            preview_delete: self.sketch_draw.preview_tint(),
            corners: self.selecting.vertices(head),
            arc_pointer: self
                .arc
                .as_ref()
                .and_then(|open| {
                    // A carried tool: the ray ends at it; the window: where the ray meets it.
                    let end = match &open.carry {
                        Some(carry) => Some(carry.at),
                        None => open.picker.as_ref().and_then(tool_picker::Picker::pointer),
                    };
                    Some((open.hand, end.or_else(|| open.arc.pointer())?))
                })
                // The right hand at the sketch pick list: its ray bent to the row it is on.
                .or_else(|| self.sketch_pick.as_ref().and_then(|pick| Some((grab_sphere::HAND, pick.pointer()?)))),
            menu_pointer: hands[browser_menu::HAND].aim.zip(self.browser_menu.pointer()),
            arc_workings: workings_marks.unwrap_or_default(),
            handles: handle_marks,
            sketch: sketch_marks,
            origin: origin_marks,
            origin_fills,
            mini: mini_marks,
            mini_solid,
            cursors,
            sketch_laser: solidcraft_ui_egui::vr_sketch_edit::in_sketch(app),
            snap_guides: match self.transform.as_ref() {
                Some(t) if laser_tip::guides_on() => {
                    let dragged = self.sketch_edit.guides(app);
                    self.sketch_draw.guides().iter().chain(dragged.iter()).map(|(a, b)| [t.apply(*a), t.apply(*b)]).collect()
                }
                _ => Vec::new(),
            },
            tool_tip: self.sketch_draw.tool_shown(app),
            tip_shows: self.tip_shows,
            tool_dashes,
            // The Select tool's reach on the sketch (`laser_tip::reach_ring`): round where its
            // laser meets the sketch's plane, while the hand is free and holds nothing of it.
            select_ring: select_ray
                .filter(|_| sketch_free && !self.sketch_edit.live())
                .zip(row_frame)
                .zip(head)
                .and_then(|(((at, radius), frame), head)| Some((at, frame.toward(at, head)?, radius))),
            snap_mark: self.transform.as_ref().and_then(|t| {
                let drawn = self.sketch_draw.snap_at().map(|(at, point)| (t.apply(at), point, true));
                drawn.or_else(|| self.sketch_edit.snap_at().map(|(at, point)| (t.apply(at), point, false)))
            }),
            shells: self.shells,
            tint: self.tint,
            buttons: set.controller_buttons,
            // In a sketch the sphere's resting look is tinted green (`SPHERE_TINT_STRENGTH`); on
            // something (its red) it stays as it is.
            sphere: self.grab_sphere.look().map(|mut look| {
                let share = (self.sphere_tint * solidcraft_vr::tune!(SPHERE_TINT_STRENGTH).clamp(0.0, 1.0)) as f32;
                if share > 0.0 && !self.grab_sphere.touching() {
                    let green = [solidcraft_vr::tune!(SKETCH_TINT_R), solidcraft_vr::tune!(SKETCH_TINT_G), solidcraft_vr::tune!(SKETCH_TINT_B)];
                    look.colour = [0, 1, 2].map(|c| look.colour[c] + (green[c] as f32 - look.colour[c]) * share);
                }
                look
            }),
            arc_band: if self.arc_fade > 0.0 { arc_cards } else { Vec::new() },
            arc_fade: self.arc_fade,
            blur_method: arc_blur::Method::of(set.arc_blur_method),
            switches,
            narrow_fov: set.narrow_fov.then(|| {
                let high = f64::from(set.narrow_fov_high);
                (f64::from(set.narrow_fov_across), (high < f64::from(*solidcraft_ui_egui::vr_settings::NARROW_FOV.end())).then_some(high))
            }),
        };
        self.switches = switches;
        let drawing = std::time::Instant::now();
        let drawn = if frame.should_render { gpu.draw(session, rs, &frame, &scene) } else { Ok(false) };
        let ending = std::time::Instant::now();
        // A begun frame is ended whatever happened in it.
        let ended = session.end_frame(&frame, *drawn.as_ref().unwrap_or(&false));
        self.times.drew = ending.saturating_duration_since(drawing);
        self.times.ended = ending.elapsed();
        self.times.picture_wait = if frame.should_render { gpu.picture_wait } else { std::time::Duration::ZERO };
        self.times.gpu = gpu.timer.as_ref().and_then(gpu_time::GpuTimer::last);
        self.drawing = frame.should_render;
        self.narrow_fov = scene.narrow_fov.map(|angles| (angles, gpu.fov_windows));
        ctx.request_repaint();
        drawn.map(|_| ()).and(ended)
    }
}

/// The actions the settings bind to inputs: places in [`Vr::buttons`].
const GRAB: usize = 0;
const SELECT: usize = 1;
const PUT_BACK: usize = 2;
const SECTION: usize = 3;
const UNDO: usize = 4;
const REDO: usize = 5;
const TOOL_ARC: usize = 6;
const CONFIRM: usize = 7;
const BACK: usize = 8;
const ACTIONS: usize = 9;

/// How long the scale stays shown after both hands let go (seconds).
const READOUT_FOR: f64 = 1.5;

/// How opaque a controller's shell is while its hand holds the model.
const SHELL_HELD: f32 = 0.5;

/// How long a controller's shell takes to fade all the way (seconds).
const SHELL_FADE: f64 = 0.35;

/// The controllers' tint by mode (`Vr::tint`): how strongly (0 to 1: the share of the way toward
/// the colour each part's paint is multiplied by), how long it takes to come and go (seconds: the
/// time constant), and the colours (linear, multiplied into the paint): a light green in a sketch,
/// a light blue while a feature's dialog is open.
const TINT_STRENGTH: f64 = 0.35;
const TINT_SECONDS: f64 = 0.25;
const SKETCH_TINT_R: f64 = 0.25;
const SKETCH_TINT_G: f64 = 1.0;
const SKETCH_TINT_B: f64 = 0.25;

/// How far the grab sphere's resting colour goes toward the sketch's green in a sketch (0 to 1):
/// more than the controllers' [`TINT_STRENGTH`], since a thin ring needs more to read as green.
const SPHERE_TINT_STRENGTH: f64 = 0.6;
const EDIT_TINT_R: f64 = 0.55;
const EDIT_TINT_G: f64 = 0.75;
const EDIT_TINT_B: f64 = 1.0;

/// The left stick held out to the left or right after it undid or redid: after this long
/// (seconds) it does it again, then every [`STICK_UNDO_REPEAT_EVERY`] while held, as in the
/// History list (`browser_menu`), and not while a result is still being worked out. 0: off, one
/// step a push (the stick back near its middle before the next).
const STICK_UNDO_REPEAT_DELAY: f64 = 0.4;

/// In an open sketch in control mode A: the left trigger pulled this far (0 to 1, as the
/// controller gives it) snaps what is drawn or dragged to the grid's steps, and makes the left
/// stick the grid's; held short of it, nothing snaps at all. Let go, the sketch's elements snap.
pub(crate) const SNAP_GRID_PULL: f64 = 0.6;
const STICK_UNDO_REPEAT_EVERY: f64 = 0.15;

/// The open sketch finished, keeping what is drawn (Finish Sketch), as the desktop finishes it
/// (`SolveApp::finish_sketch`: where the history after the sketch is rebuilt, off the frame thread,
/// the belt's ring showing it). Not while a feature's OK or a history command still computes: it
/// waits for that. What to say at the hand and the buzz.
///
/// A sketch holding nothing the user drew (only a face's automatic border) is taken away again,
/// as Cancel Sketch does, where that is clean (a sketch just made, with the undo history still
/// leading back to where it opened); otherwise it is finished as ever. A Finish left computing
/// beside the frames (a sketch edited back in the history) is watched (`watch`, the status line
/// as it was), so a refusal it meets later is said at the hand too (`Vr::finish_watch`).
fn finish_sketch(app: &mut SolveApp, watch: &mut Option<Option<(String, f64, bool)>>) -> (String, Pulse) {
    if model_busy(app) {
        return (solidcraft_ui_text::tr("vr.wait_computing").to_string(), confirm::NOTHING);
    }
    if solidcraft_ui_egui::vr_sketch_draw::untouched(app) && app.session.sketch_restore_marker().is_none() {
        let status = app.status.clone();
        app.cancel_sketch();
        if solidcraft_ui_egui::vr_sketch_edit::open(app).is_none() {
            return (solidcraft_ui_egui::vr_sketch_draw::name(app, "sketch.cancel"), confirm::DID);
        }
        // Refused (the history no longer leads back): finished as ever, the refusal unsaid.
        app.status = status;
    }
    let before = app.status.clone();
    app.finish_sketch();
    if solidcraft_ui_egui::vr_sketch_edit::open(app).is_some() && model_busy(app) {
        *watch = Some(before.clone());
    }
    // What it refused it said on the status line.
    match app.status.clone().filter(|now| before.as_ref() != Some(now)) {
        Some((why, _, true)) => (why, confirm::REFUSED),
        _ => (solidcraft_ui_egui::vr_sketch_draw::name(app, "sketch.finish"), confirm::DID),
    }
}

/// A sketch started on the origin plane `name` (`XY`, `XZ`, `YZ`), as New Sketch starts one on it:
/// what to say at the hand and the buzz.
fn sketch_on_plane(app: &mut SolveApp, name: &str) -> (String, Pulse) {
    match solidcraft_ui_egui::vr_sketch_draw::sketch_on(app, &solidcraft_engine::Sel::Plane { name: name.to_string(), feature: None }) {
        Ok(()) => (solidcraft_ui_egui::vr_sketch_draw::name(app, "sketch.create"), confirm::DID),
        Err(why) => (why, confirm::REFUSED),
    }
}

/// The Select tool's pick round where the right ray meets the sketch's plane (room metres).
const SELECT_REACH_METRES: f64 = 0.0056;

/// The Select tool's pointer in a sketch: where the right ray (`aim`) meets the open sketch's
/// plane (the room, the design placed by `transform`), and how far round it it picks (metres).
fn sketch_ray_ball(app: &SolveApp, transform: Option<&solidcraft_vr::room::Transform>, aim: Option<&Pose>) -> Option<([f64; 3], f64)> {
    let t = transform?;
    let (origin, direction) = model_ray(t, aim?)?;
    let at = solidcraft_ui_egui::vr_sketch_draw::on_plane(app, origin, direction)?;
    Some((t.apply(at), solidcraft_vr::tune!(SELECT_REACH_METRES).max(1e-4)))
}

/// Whether a change of the design still computes beside the frames: a feature's OK
/// (`dialogs::Applying`), or a history command, a delete's check or a feature edit being prepared
/// (`deferred`). Another change asked for from the headset waits for it rather than start on top.
fn model_busy(app: &SolveApp) -> bool {
    app.applying.is_some() || app.computing_since().is_some()
}

/// Not in a sketch, the right grip pressed with the ray on a face of the model and then the right
/// trigger held this long (seconds) opens the feature that made the face for editing.
const FACE_EDIT_HOLD_SECONDS: f64 = 0.15;

/// Control mode B: the trigger there (the right A) held this long (seconds) on a finished sketch
/// opens it for editing, while the hand has moved no further than this (metres) and its ray
/// turned no further (degrees) since the press: moved on, the press is a pull or a drawing.
const SKETCH_EDIT_HOLD_SECONDS_B: f64 = 0.4;

/// Control mode A: the right trigger held this long (seconds) on a finished sketch opens it for
/// editing (with several under the ray, the list of them), while the press is neither a pull nor
/// a drawing yet: the hand has gone neither `sketch_draw::PULL_METRES` along the sketch's normal
/// nor swept the ray `sketch_draw::OPEN_SKETCH_DEGREES`. At 0 it never does.
pub(crate) const SKETCH_EDIT_TRIGGER_SECONDS: f64 = 0.4;

/// Control mode A: the right trigger pulled all the way (`sketch_draw::SKETCH_ENTER_FULL`) or
/// held ([`SKETCH_EDIT_TRIGGER_SECONDS`]) on a finished sketch opens it only while, since the
/// press, the ray has turned no further than this (degrees: the hand going left or right, up or
/// down) and the hand has moved no further than this (metres: forward and back, or any way).
/// Gone further once, the press opens no sketch until it is let go. The same as where a drawing
/// and a pull begin (`sketch_draw::OPEN_SKETCH_DEGREES`, `sketch_draw::PULL_METRES`), to begin
/// with.
pub(crate) const SKETCH_ENTER_STILL_DEGREES: f64 = 2.5;
pub(crate) const SKETCH_ENTER_STILL_METRES: f64 = 0.015;
const SKETCH_HOLD_STILL_METRES: f64 = 0.012;
const SKETCH_HOLD_STILL_DEGREES: f64 = 2.0;

/// How long the hold on a finished sketch is before it opens for editing (seconds), in control
/// mode B.
fn sketch_hold_seconds() -> f64 {
    solidcraft_vr::tune!(SKETCH_EDIT_HOLD_SECONDS_B).max(0.0)
}

/// The lasers while a sketch is open: a deep green (sRGB, 0 to 1).
const LASER_SKETCH_R: f64 = 0.094;
const LASER_SKETCH_G: f64 = 0.580;
const LASER_SKETCH_B: f64 = 0.278;

/// The hold let go early: how much faster the cursor's ring springs back than it collapsed.
const FACE_EDIT_SPRING: f64 = 4.0;

/// The cursor's ring at a laser's end (`cursor_ring`): its outer diameter, and the clear gap each
/// side of the laser where the laser crosses it, in laser thicknesses (the laser's own drawn
/// width, `marks::RAY_HALF_WIDTH`); and how much of it covers what is behind while it only hovers
/// (armed to edit a face's feature, it is solid).
const CURSOR_RING_DIAMETER: f64 = 5.0;
const CURSOR_RING_GAP: f64 = 1.0;
const CURSOR_RING_OPACITY: f64 = 0.5;

/// The most vertices [`cursor_ring`] makes.
const CURSOR_RING_VERTICES: usize = 48 * 12 + 16 * 6;

/// How quickly a cursor's ring turns to lie on the surface under it (seconds to come most of the
/// way), and how far it stands off that surface (a share of its outer radius; the depth bias does
/// the rest).
const CURSOR_RING_TURN_SECONDS: f64 = 0.06;
const CURSOR_RING_LIFT: f64 = 0.1;

/// How near the open sketch's plane (metres in the room) a ray's stop counts as on it, and how near
/// the parts' ray's stop it must be to lend that ray's face normal.
const SKETCH_PLANE_NEAR: f64 = 0.002;

/// Select other: with nothing open, the right laser resting on one spot this long (seconds),
/// moving less than this angle meanwhile (degrees), where finished sketches lie over each other
/// or over a face, shows the ring of what is there at the right controller; the choice made holds
/// while the laser stays within this angle of where it was made (degrees).
const PICK_DWELL_SECONDS: f64 = 0.35;
const PICK_STILL_DEGREES: f64 = 1.0;
const PICK_NEAR_DEGREES: f64 = 2.5;

/// How long the Select other ring takes to pop its items out (seconds).
const PICK_POP_SECONDS: f64 = 0.1;

/// The Select other ring, while it shows: what is under the right laser at its spot (top first:
/// sketches, the newest first, then the face, then the body), the one chosen, which way the laser
/// pointed when it showed (the room), and when it showed.
struct PickRing {
    items: Vec<solidcraft_engine::Sel>,
    at: usize,
    anchor: [f64; 3],
    since: f64,
}

impl PickRing {
    /// What the right hand's actions take at the spot: the chosen one.
    fn choice(&self) -> Option<solidcraft_engine::Sel> {
        self.items.get(self.at).cloned()
    }
}

/// What the Select other ring offers under the right laser (`vr_point::under_ray`'s, top first):
/// each sketch once (the whole sketch where the laser is on its curves, else the region it is
/// in), then the face, then the body; and whether that is a real choice (a finished sketch among
/// two or more), else `None`.
fn pick_candidates(picks: &vr_point::RayPicker) -> Option<Vec<solidcraft_engine::Sel>> {
    use solidcraft_engine::Sel;
    let mut out: Vec<Sel> = Vec::new();
    let mut sketches: Vec<u64> = Vec::new();
    for sel in vr_point::under_ray(picks) {
        let sketch = match &sel {
            Sel::Feature { id } => Some(*id),
            Sel::Profile { sketch, .. } => Some(*sketch),
            _ => None,
        };
        match sketch {
            Some(id) if sketches.contains(&id) => {}
            Some(id) => {
                sketches.push(id);
                out.push(sel);
            }
            None => out.push(sel),
        }
    }
    (!sketches.is_empty() && out.len() >= 2).then_some(out)
}

/// The finished sketches under the right laser at its spot (`vr_point::under_ray`'s, the top one
/// first), each once; where it tells of none, the one the laser is on (`hovered`).
fn sketches_under(picks: &vr_point::RayPicker, hovered: Option<(u64, bool)>) -> Vec<u64> {
    use solidcraft_engine::Sel;
    let mut out: Vec<u64> = Vec::new();
    for sel in vr_point::under_ray(picks) {
        let id = match sel {
            Sel::Feature { id } => id,
            Sel::Profile { sketch, .. } => sketch,
            _ => continue,
        };
        if !out.contains(&id) {
            out.push(id);
        }
    }
    if out.is_empty() {
        out.extend(hovered.map(|(id, _)| id));
    }
    out
}

/// The angle between two directions (degrees).
fn degrees_between(a: [f64; 3], b: [f64; 3]) -> f64 {
    match (vector::unit(a), vector::unit(b)) {
        (Some(a), Some(b)) => vector::dot(a, b).clamp(-1.0, 1.0).acos().to_degrees(),
        _ => 180.0,
    }
}

/// Letting go of a trigger or a grip moves the controller a little as the finger lets go: the
/// frame it reads let go, its hand's aim and grip are taken from just before the finger began to
/// let go ([`Rollback`]), so what a release commits (a point drawn, a drag ended, a pull's value)
/// is where the hand was. On at 1 (a live switch); the analog value's high mark (a share of its
/// peak during the press), the longest look back (seconds), the look back for a control that gives
/// no analog value (seconds), and how much is kept (seconds).
const ROLLBACK: f64 = 1.0;
const ROLLBACK_HIGH: f64 = 0.9;
const ROLLBACK_MOST_SECONDS: f64 = 0.12;
const ROLLBACK_FIXED_SECONDS: f64 = 0.06;
const ROLLBACK_KEEP_SECONDS: f64 = 0.25;

/// One frame of a hand kept for [`Rollback`]: when, its aim and grip, its trigger and squeeze.
type Sample = (f64, Option<Pose>, Option<Pose>, [f32; 2]);

/// The hands' recent poses, and each trigger and grip as pressed (hysteresis as `Button`'s), its
/// peak during the press, and whether it has ever read between nothing and full (analog).
#[derive(Default)]
struct Rollback {
    samples: [std::collections::VecDeque<Sample>; 2],
    down: [[bool; 2]; 2],
    peak: [[f32; 2]; 2],
    analog: [[bool; 2]; 2],
}

impl Rollback {
    /// `hands` at `now` (seconds), with the aim and grip of a hand whose trigger or grip is let
    /// go this frame taken from before the finger began to let go: the newest kept frame whose
    /// value was at least [`ROLLBACK_HIGH`] of its peak during the press, no older than
    /// [`ROLLBACK_MOST_SECONDS`] (else the oldest within that); for a control with no analog
    /// value, [`ROLLBACK_FIXED_SECONDS`] back. Off ([`ROLLBACK`] at 0), `hands` as they are.
    fn apply(&mut self, mut hands: [HandInput; 2], now: f64) -> [HandInput; 2] {
        use solidcraft_xr::input::{PRESS, RELEASE};
        let on = solidcraft_vr::tune!(ROLLBACK) > 0.5;
        for (i, hand) in hands.iter_mut().enumerate() {
            let (Some(samples), Some(down), Some(peak), Some(analog)) =
                (self.samples.get_mut(i), self.down.get_mut(i), self.peak.get_mut(i), self.analog.get_mut(i))
            else {
                continue;
            };
            let values = [hand.trigger, hand.squeeze];
            let mut back: Option<Sample> = None;
            for c in 0..2 {
                let v = values[c];
                if v > 0.02 && v < 0.98 {
                    analog[c] = true;
                }
                let was = down[c];
                let is = if was { v > RELEASE } else { v >= PRESS };
                if is {
                    peak[c] = if was { peak[c].max(v) } else { v };
                }
                if was && !is && on {
                    let found = if analog[c] {
                        let high = f64::from(peak[c]) * solidcraft_vr::tune!(ROLLBACK_HIGH).clamp(0.0, 1.0);
                        let oldest = now - solidcraft_vr::tune!(ROLLBACK_MOST_SECONDS).max(0.0);
                        let within = || samples.iter().filter(|s| s.0 >= oldest);
                        within().rev().find(|s| f64::from(s.3[c]) >= high).or_else(|| within().next()).copied()
                    } else {
                        let at = now - solidcraft_vr::tune!(ROLLBACK_FIXED_SECONDS).max(0.0);
                        samples.iter().rev().find(|s| s.0 <= at).or(samples.front()).copied()
                    };
                    back = back.or(found);
                }
                down[c] = is;
            }
            samples.push_back((now, hand.aim, hand.grip, values));
            let keep = now - solidcraft_vr::tune!(ROLLBACK_KEEP_SECONDS).max(0.05);
            while samples.front().is_some_and(|s| s.0 < keep) {
                samples.pop_front();
            }
            if let Some((_, aim, grip, _)) = back {
                hand.aim = aim.or(hand.aim);
                hand.grip = grip.or(hand.grip);
            }
        }
        hands
    }
}

/// A design asked to close with unsaved changes, asked in the headset (the desktop's question
/// cannot be seen there): which design (its place among the open ones), and the answer shown:
/// 0 save and close, 1 close without saving, 2 cancel.
struct SaveQuestion {
    doc: usize,
    focus: usize,
}

/// The belt's group buttons open their list on a ray resting on them this long (seconds), moving
/// less than this angle meanwhile (degrees); opened so, the list shuts once no ray has been on it
/// or its button this long (seconds).
const BELT_DWELL_SECONDS: f64 = 0.2;
const BELT_DWELL_DEGREES: f64 = 1.5;
const BELT_LIST_SHUT_SECONDS: f64 = 0.6;

/// How long a save the question asked for may stay unstarted (it asked something first, as moved
/// parts' capture) before the question's Save is given up (seconds).
const SAVE_WAIT_SECONDS: f64 = 10.0;

/// A file the file window chose to save, other than the design's own save: watched until it is
/// written ([`file_news`]). The hand that says what came of it, the file, the status line as it
/// was when it was chosen, when it was chosen (the frame's clock, and the system's: a file
/// written since is newer), and when it was last looked for.
#[derive(Clone, Debug)]
struct FileWait {
    hand: usize,
    path: String,
    status: Option<(String, f64, bool)>,
    started: f64,
    since: std::time::SystemTime,
    looked: f64,
}

/// How long a file chosen in the file window is watched for (seconds): an export of a large
/// assembly takes a while; one that asks something first and is never written is let go of
/// silently.
const FILE_WAIT_SECONDS: f64 = 300.0;

/// How often a file being written is looked for (seconds): a look at the file system, not every
/// frame.
const FILE_LOOK_SECONDS: f64 = 0.25;

/// What came of a file the file window chose to save ([`FileWait`]) at `now`, the app being still
/// at work on files (`busy`) or not, the status line being `status`: written (what the hand
/// says), refused (the status line's reason; empty: let go of it silently, after
/// [`FILE_WAIT_SECONDS`]), or not known yet (`None`).
fn file_news(wait: &FileWait, busy: bool, status: Option<&(String, f64, bool)>, now: f64) -> Option<Result<String, String>> {
    let path = std::path::Path::new(&wait.path);
    if !busy {
        // Written since it was chosen (a second's slack for the file system's clock).
        let slack = wait.since.checked_sub(std::time::Duration::from_secs(2)).unwrap_or(std::time::UNIX_EPOCH);
        if std::fs::metadata(path).and_then(|m| m.modified()).is_ok_and(|m| m >= slack) {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let folder = path.parent().and_then(std::path::Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            return Some(Ok(solidcraft_ui_text::format("vr.files_written", &[("name", &name), ("folder", &folder)])));
        }
        if let Some((why, _, true)) = status.filter(|s| wait.status.as_ref() != Some(*s)) {
            return Some(Err(why.clone()));
        }
    }
    (now - wait.started > FILE_WAIT_SECONDS).then(|| Err(String::new()))
}

/// A file name for a design never saved, saved from the headset with no keyboard: its own name
/// (`base`; "Design" where it has none), else that name and the first number from 2 up that no
/// design file in the designs folders (`belt::design_folders`) has yet.
fn unused_design_name(base: &str) -> String {
    let base = base.trim();
    let base = if base.is_empty() { "Design" } else { base };
    let folders = belt::design_folders();
    let taken =
        |name: &str| folders.iter().any(|folder| solidcraft_engine::io::DESIGN_EXTS.iter().any(|ext| folder.join(format!("{name}.{ext}")).exists()));
    if !taken(base) {
        return base.to_string();
    }
    (2..10_000).map(|k| format!("{base} {k}")).find(|name| !taken(name)).unwrap_or_else(|| format!("{base} {}", std::process::id()))
}

/// A hand's cursor ring as the frame draws it (`cursor_ring`).
#[derive(Clone, Copy, Debug, Default)]
struct Cursor {
    /// Where it stands when not at the ray's end: the point a grip holds on the model.
    at: Option<[f64; 3]>,
    /// Its plane's normal (the room, toward the head): `None` facing the head.
    normal: Option<[f64; 3]>,
    /// Solid, and how far the trigger's hold has collapsed it (0 to 1); `None` see-through.
    armed: Option<f64>,
}

/// The model's direction `n` at its point `at` (the design's units) in the room, as a unit vector.
fn room_direction(t: &Transform, at: [f64; 3], n: [f64; 3]) -> Option<[f64; 3]> {
    vector::unit(vector::sub(t.apply(vector::add(at, n)), t.apply(at)))
}

/// The right and the up of words lying on a plane (its `normal` toward the head, length 1) at
/// `at`, to be read from `head` (the room): up is the room's up along the plane; on a plane lying
/// too flat for that, the way from the head to `at` along it, as a page on a table is read (the
/// other way on one overhead).
fn flat_axes(normal: [f64; 3], at: [f64; 3], head: [f64; 3]) -> Option<[[f64; 3]; 2]> {
    let along = |v: [f64; 3]| vector::sub(v, vector::scale(normal, vector::dot(v, normal)));
    let upright = along([0.0, 1.0, 0.0]);
    let up = if vector::dot(upright, upright).sqrt() > 0.35 {
        vector::unit(upright)?
    } else {
        let away = vector::unit(along(vector::sub(at, head)))?;
        if normal[1] < 0.0 { vector::scale(away, -1.0) } else { away }
    };
    Some([vector::unit(vector::cross(up, normal))?, up])
}

/// Small sums on room vectors.
mod vector {
    pub fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
    }
    pub fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }
    pub fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
        a.map(|v| v * s)
    }
    pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
    pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    }
    pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
        dot(sub(a, b), sub(a, b)).sqrt()
    }
    /// `a` at length one; `None` for no length or no number.
    pub fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
        let l = dot(a, a).sqrt();
        (l.is_finite() && l > 1e-12).then(|| a.map(|v| v / l))
    }
}

/// The cursor at the end of a laser (`at`, the room; the laser coming from `from`) seen from
/// `head`: a ring in the laser's `colour`, its stroke as thick as the laser, its outer diameter
/// [`CURSOR_RING_DIAMETER`] laser thicknesses (growing with the distance as the ball at a ray's
/// end did, `marks::end_radius`), facing the head, cut away [`CURSOR_RING_GAP`] laser thicknesses
/// each side of where the laser crosses it as the head sees it; and the laser's round end cap at
/// its middle. See-through ([`CURSOR_RING_OPACITY`]) unless `armed`: then solid, collapsing onto
/// the end cap as the hold goes (the share given, eased). With a `normal` (the surface's under
/// it, toward the head) it lies flat in that plane, [`CURSOR_RING_LIFT`] off it, its gap where the
/// laser crosses it as the head sees it; with none it faces the head, standing toward it by its
/// own size so a face under it never cuts it.
fn cursor_ring(head: [f64; 3], at: [f64; 3], from: [f64; 3], colour: [f32; 3], armed: Option<f64>, normal: Option<[f64; 3]>) -> Vec<marks::Vertex> {
    let mut out = Vec::new();
    let Some(toward) = vector::unit(vector::sub(head, at)) else { return out };
    let (cross, unit) = (vector::cross, vector::unit);
    let basis = |n: [f64; 3]| {
        let side = unit(cross(n, [0.0, 1.0, 0.0])).or_else(|| unit(cross(n, [1.0, 0.0, 0.0])))?;
        Some((side, cross(side, n)))
    };
    // The ring's plane: the surface's (turned toward the head), else facing the head.
    let flat = normal.and_then(unit).map(|n| if vector::dot(n, toward) < 0.0 { vector::scale(n, -1.0) } else { n });
    let plane = flat.unwrap_or(toward);
    let Some((side, up)) = basis(plane) else { return out };
    let Some((cap_side, cap_up)) = basis(toward) else { return out };
    // The laser's thickness at its end, and the ring's size there (grown with the distance as the
    // ball at a ray's end did).
    let half_width = marks::RAY_HALF_WIDTH;
    let grow = (marks::end_radius(at, Some(head)) / (0.5 * marks::RAY_END_SIZE)).max(1.0);
    let outer = solidcraft_vr::tune!(CURSOR_RING_DIAMETER).max(1.0) * half_width * grow;
    let full = (outer - half_width).max(half_width);
    let (alpha, radius) = match armed {
        Some(share) => {
            let p = share.clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - p) * (1.0 - p);
            (1.0, full + (half_width - full) * eased)
        }
        None => (solidcraft_vr::tune!(CURSOR_RING_OPACITY).clamp(0.0, 1.0) as f32, full),
    };
    // Lying on the surface: lifted off it a little; facing the head: toward it by its size.
    let lift = if flat.is_some() { solidcraft_vr::tune!(CURSOR_RING_LIFT).max(0.0) * outer } else { outer };
    let c = vector::add(at, vector::scale(plane, lift));
    let point = |r: f64, angle: f64| [0, 1, 2].map(|k| c[k] + side[k] * r * angle.cos() + up[k] * r * angle.sin());
    // Where the laser comes in, as the head sees it: its way from the end to the controller as
    // the head sees it (laid across the view), and the angle round the ring whose point the head
    // sees that way from the middle (the ring seen tilted is an ellipse). `speed`: how long the
    // ring looks there for its true length (1 face on, toward 0 edge on).
    let back = vector::sub(from, at);
    let seen = |d: [f64; 3]| vector::sub(d, vector::scale(toward, vector::dot(d, toward)));
    let comes = unit(seen(back)).and_then(|e| {
        let across = cross(toward, e);
        let (a, b) = (vector::dot(across, side), vector::dot(across, up));
        let angle = if a * a + b * b > 1e-12 {
            // Of the two angles seen along the laser's line, the one on the controller's side.
            let angle = (-a).atan2(b);
            let p = vector::add(vector::scale(side, angle.cos()), vector::scale(up, angle.sin()));
            if vector::dot(p, e) >= 0.0 { angle } else { angle + std::f64::consts::PI }
        } else {
            vector::dot(e, up).atan2(vector::dot(e, side))
        };
        let tangent = vector::add(vector::scale(side, -angle.sin()), vector::scale(up, angle.cos()));
        let speed = vector::dot(seen(tangent), seen(tangent)).sqrt();
        Some((angle, speed))
    });
    let gap = comes.map(|(_, speed)| {
        let half_chord = half_width * (1.0 + 2.0 * solidcraft_vr::tune!(CURSOR_RING_GAP).max(0.0));
        // Seen edge on the ring shrinks across: the gap widens, but no further than this, so it
        // never jumps to nothing as the ring turns.
        if half_chord >= radius { std::f64::consts::PI } else { (half_chord / (radius * speed.max(0.25))).min(0.95).asin() }
    });
    let comes = comes.map(|(angle, _)| angle);
    const PIECES: usize = 48;
    if radius > half_width * 1.01 {
        let (start, sweep) = match (comes, gap) {
            (Some(at), Some(gap)) => (at + gap, std::f64::consts::TAU - 2.0 * gap),
            _ => (0.0, std::f64::consts::TAU),
        };
        if sweep > 1e-3 {
            for k in 0..PIECES {
                let (a0, a1) = (start + sweep * k as f64 / PIECES as f64, start + sweep * (k + 1) as f64 / PIECES as f64);
                marks::line_rgba(&mut out, point(radius, a0), point(radius, a1), plane, half_width, [colour[0], colour[1], colour[2], alpha]);
            }
        }
    }
    // The laser's round end cap, at the ring's middle, facing the head as the laser does.
    const CAP: usize = 16;
    let cap = [colour[0], colour[1], colour[2], 1.0];
    let middle = if flat.is_some() { vector::add(c, vector::scale(toward, half_width)) } else { c };
    let disc = |angle: f64| vector::add(middle, vector::add(vector::scale(cap_side, half_width * angle.cos()), vector::scale(cap_up, half_width * angle.sin())));
    for k in 0..CAP {
        let (a0, a1) = (std::f64::consts::TAU * k as f64 / CAP as f64, std::f64::consts::TAU * (k + 1) as f64 / CAP as f64);
        for p in [middle, disc(a0), disc(a1), middle, disc(a1), disc(a0)] {
            out.push(marks::Vertex { position: p.map(|v| v as f32), colour: cap });
        }
    }
    out.truncate(CURSOR_RING_VERTICES);
    out
}

/// The right stick's standard views: how far it is pushed to turn the model to the left, right,
/// top or bottom view (a share of its travel), and how long its click is held for the back view
/// (seconds; let go sooner, the front).
const VIEW_SNAP_PUSH: f64 = 0.7;
const VIEW_SNAP_HOLD_SECONDS: f64 = 0.5;

/// How opaque a controller's shell is headed: clearest for the hand at the open Browser menu
/// (`at_menu`: `browser_menu::SHELL`), glass while it `holds` the model or the tool arc, else solid.
fn shell_to(at_menu: bool, holds: bool) -> f32 {
    if at_menu {
        solidcraft_vr::tune::get("solidcraft_vr_ui::browser_menu::SHELL", f64::from(browser_menu::SHELL)).clamp(0.0, 1.0) as f32
    } else if holds {
        SHELL_HELD
    } else {
        1.0
    }
}

/// A shell's opacity `from` moved toward `to` over `dt` seconds, at the pace of [`SHELL_FADE`].
fn shell_toward(from: f32, to: f32, dt: f64) -> f32 {
    let from = if from.is_finite() { from } else { to };
    let step = if dt.is_finite() { (dt / solidcraft_vr::tune!(SHELL_FADE)) as f32 * (1.0 - SHELL_HELD) } else { 0.0 };
    if from < to { (from + step).min(to) } else { (from - step).max(to) }
}

/// How far `hand` (hand `i`) presses the action `binding` binds, 0 to 1: the most of its inputs.
fn action_value(hand: &HandInput, binding: &settings::Binding, i: usize) -> f32 {
    let on = |b: bool| if b { 1.0 } else { 0.0 };
    Input::ALL
        .iter()
        .filter(|input| binding.reads(i, **input))
        .map(|input| match input {
            Input::Trigger => hand.trigger,
            Input::Grip => hand.squeeze,
            Input::Primary => on(hand.primary),
            Input::Secondary => on(hand.secondary),
            Input::StickClick => on(hand.stick_click),
            Input::Menu => on(hand.menu),
        })
        .fold(0.0, f32::max)
}

/// The scale as a ratio to real size: `1:1`, `2:1`, `1:4`, `1:2.5`.
fn scale_words(scale: f64) -> String {
    let ratio = scale / room::REAL_SIZE;
    if !ratio.is_finite() || ratio <= 0.0 {
        return String::new();
    }
    let short = |v: f64| {
        let digits = if v >= 10.0 { 0 } else { 1 };
        let text = format!("{v:.digits$}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    if (ratio - 1.0).abs() < 0.005 {
        "1:1".into()
    } else if ratio > 1.0 {
        format!("{}:1", short(ratio))
    } else {
        format!("1:{}", short(1.0 / ratio))
    }
}

/// Where a controller's stick is: its place, and the controller's right and forward.
#[derive(Clone, Copy, Debug)]
struct Stick {
    at: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    forward: [f64; 3],
}

/// What a stick's directions do, written beside it (catalogue entries).
#[derive(Clone, Copy, Debug)]
struct StickWords {
    /// Left, then right.
    across: Option<[&'static str; 2]>,
    /// Down, then up.
    vertical: Option<[&'static str; 2]>,
}

impl StickWords {
    /// Left and right do these.
    fn across(left: &'static str, right: &'static str) -> StickWords {
        StickWords { across: Some([left, right]), vertical: None }
    }

    /// Up and down do these.
    fn vertical(up: &'static str, down: &'static str) -> StickWords {
        StickWords { across: None, vertical: Some([down, up]) }
    }
}

/// `v` made a unit vector, `None` when it has no length.
#[cfg(test)]
fn unit3(v: [f64; 3]) -> Option<[f64; 3]> {
    let l = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    (l > 1e-9 && l.is_finite()).then(|| v.map(|x| x / l))
}

/// What a button the settings give an action does ([`PUT_BACK`], [`SECTION`], [`UNDO`],
/// [`REDO`]), and the stick's left and right where it undoes and redoes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    PutBack,
    Section,
    Undo,
    Redo,
}

/// Do `act`, asked for with hand `i` (its button or its stick). What was done, in the user's
/// language, for the sign at the controller.
fn act_on(app: &mut SolveApp, act: Act, i: usize, section: &mut Section, put_back: &mut bool) -> String {
    use solidcraft_ui_text::tr;
    match act {
        Act::Section if *section == Section::Off => {
            *section = Section::Held(i);
            tr("vr.section_on").to_string()
        }
        Act::Section => {
            *section = Section::Off;
            tr("vr.section_off").to_string()
        }
        Act::PutBack => {
            *put_back = true;
            tr("vr.did_put_back").to_string()
        }
        // Not over a feature's OK still computing; behind a history command still computing it
        // waits its turn (`run_heavy`).
        Act::Undo | Act::Redo if app.applying.is_some() => tr("vr.wait_computing").to_string(),
        Act::Undo if app.session.undo.is_empty() => tr("vr.nothing_to_undo").to_string(),
        Act::Redo if app.session.redo.is_empty() => tr("vr.nothing_to_redo").to_string(),
        Act::Undo => {
            app.start("edit.undo");
            tr("vr.did_undo").to_string()
        }
        Act::Redo => {
            app.start("edit.redo");
            tr("vr.did_redo").to_string()
        }
    }
}

/// The signs in the room: [`BOARDS`] places, each always the same sign's (so its picture is
/// painted again only when its words or colours change). What each ray points at (the part's
/// name, or with nothing open what the design's pointer is over: `over`, `select`); what each hand
/// just did, past its tip; what the stick does, beside it (`sticks`, `words`); the scale
/// (`readout`). Sizes as `set` says.
fn boards(
    pointer: &Pointer,
    over: &[Option<(String, [f64; 3])>; 2],
    hands: &[HandInput; 2],
    sticks: [Option<Stick>; 2],
    words: [Option<StickWords>; 2],
    readout: Option<(String, [f64; 3])>,
    set: &VrSettings,
) -> [Option<Board>; BOARDS] {
    use solidcraft_ui_text::tr;
    let t = solidcraft_theme::Tokens::get();
    let size = f64::from(set.sign_size);
    let plain = |text: String, at: [f64; 3], height: Option<f64>| Board {
        text,
        at,
        height: height.map(|h| h * size),
        factor: size,
        look: sign::Look::Sign,
        fill: t.nav_tip,
        ink: t.nav_tip_ink,
        bend: None,
        axes: None,
    };
    let mut out: [Option<Board>; BOARDS] = std::array::from_fn(|_| None);
    for i in 0..2 {
        out[i] = match &over[i] {
            Some((words, at)) => Some(plain(words.clone(), *at, None)),
            None => pointer.pointed[i].as_ref().map(|p| plain(p.part.name.clone(), p.at, None)),
        };
        out[2 + i] = pointer.said[i].as_ref().and_then(|(text, _)| {
            let aim = hands[i].aim.as_ref()?;
            // Over the laser, not on it: the laser is drawn over everything (`switches::LASER_OVER`).
            let [_, up, back] = aim.axes()?;
            Some(plain(text.clone(), [0, 1, 2].map(|k| aim.position[k] - back[k] * SAID_AHEAD + up[k] * SAID_LIFT * size), Some(SAID_HEIGHT)))
        });
        if hands[i].has_stick
            && let (Some(stick), Some(words)) = (sticks[i], words[i])
        {
            let (gap, lift) = (f64::from(set.stick_label_gap), f64::from(set.stick_label_lift));
            let beside = |along: [f64; 3], side: f64| [0, 1, 2].map(|k| stick.at[k] + along[k] * side * gap + stick.up[k] * lift);
            let first = STICK_SLOTS + 4 * i;
            for (k, (pair, along)) in [(words.across, stick.right), (words.vertical, stick.forward)].into_iter().enumerate() {
                if let Some([less, more]) = pair {
                    out[first + 2 * k] = Some(plain(tr(less).to_string(), beside(along, -1.0), Some(STICK_LABEL_HEIGHT)));
                    out[first + 2 * k + 1] = Some(plain(tr(more).to_string(), beside(along, 1.0), Some(STICK_LABEL_HEIGHT)));
                }
            }
        }
    }
    out[READOUT] = readout.map(|(text, at)| plain(text, at, Some(READOUT_HEIGHT)));
    out
}

/// The small glass ball at the end of each hand's ray (left first), as the grab sphere is drawn
/// and in the ray's colour as it is drawn this frame (its pressed colour while its trigger is
/// held, `held`): where the ray stops (`reach`: on the model, a sketch's plane, the belt, a
/// window), else at its free end `ray_length` out; for the hand on the tool arc (`arc_pointer`,
/// whose straight ray `hands` no longer has), where its bent ray ends by the card. Its size
/// is `marks::end_radius`'s, from `head`. See-through as the grab sphere is (clear in its
/// middle), so a corner under it stays in sight. `None` for a hand with no ray.
fn ray_end_looks(
    hands: &[HandInput; 2],
    held: [[bool; 2]; 2],
    reach: [Option<f64>; 2],
    ray_length: f64,
    head: Option<[f64; 3]>,
    arc_pointer: Option<(usize, [f64; 3])>,
    style: &Style,
) -> [Option<grab_sphere::Look>; 2] {
    std::array::from_fn(|i| {
        let centre = match arc_pointer {
            Some((hand, to)) if hand == i => marks::bent_end(to, head?),
            _ => marks::ray_end(hands[i].aim.as_ref()?, reach[i], ray_length)?,
        };
        let colour = marks::ray_colour(held[i][1], style);
        Some(grab_sphere::Look {
            centre,
            radius: marks::end_radius(centre, head),
            colour,
            alpha: solidcraft_vr::grab_sphere::RIM_ALPHA,
            power: solidcraft_vr::grab_sphere::RIM_POWER,
        })
    })
}

/// Where the stick is on a controller held at `grip`: a guess from where sticks sit on the
/// controllers SolidCraft knows (above and ahead of the hand).
fn stick_at(grip: &Pose) -> Option<Stick> {
    let [right, up, back] = grip.axes()?;
    let at = [0, 1, 2].map(|k| grip.position[k] + up[k] * 0.035 - back[k] * 0.03);
    Some(Stick { at, right, up, forward: back.map(|v| -v) })
}

/// Where the scale's sign is among the boards: after the sticks' labels.
const READOUT: usize = STICK_SLOTS + 8;

/// Where the sticks' labels are among the boards (after the two pointed at and the two said):
/// four for each hand, its left, right, down and up.
const STICK_SLOTS: usize = 4;

/// Where the tool arc's cards are among the boards: its row's items, then its up and its down
/// columns' entries ([`arc_slot`]). In the room's depth, as its 3D icons are ([`board_depth`]).
const ARC_SLOTS: usize = READOUT + 1;

/// How a board's slot is drawn, in this order: 0, in the room writing depth (the belt and the
/// windows, [`BELT`] to [`JOINTS`]); 1, in the room writing none (the tool arc's cards: flat icons,
/// "+", rings, see-through boards, after its 3D icons' glass, and the card of a tool called by its
/// name); 2, over everything (the rest: what
/// a ray points at, the arc's hovered name, the joints, the frame rate, the Browser menu).
fn board_depth(slot: usize) -> usize {
    if (BELT..JOINTS).contains(&slot) {
        0
    } else if (ARC_SLOTS..ARC_LABEL).contains(&slot) || (PLANE_LABELS..AXIS_LETTERS + 3).contains(&slot) || slot == TOOL_CARD {
        1
    } else {
        2
    }
}

/// The most tools the tool arc's row holds: the tab's front tools (`vr_tools::arc_tools`), one
/// fewer than arranging it lets it hold, which leaves the place of the presets' item
/// (`vr_tools::add_presets`).
const ARC_ROW: usize = solidcraft_vr::tool_arc::MAX_ROW - 1;

/// How many slots the tool arc's cards have: the row's places (while arranged, with its "+"s and
/// Reset), and a column's places of each side's (while arranged, with its "+" and the palette).
const ARC_CARDS: usize = solidcraft_vr::tool_arc::ROW_PLACES + 2 * solidcraft_vr::tool_arc::COLUMN_PLACES;

/// Where the name of what the hand is on along the tool arc is among the boards: after its items,
/// so it is drawn over them.
const ARC_LABEL: usize = ARC_SLOTS + ARC_CARDS;

/// Where the belt is among the boards: its box, its handle, its groups, the open group's items,
/// then its lock (drawn in that order, the box behind). From here to [`JOINTS`] the boards stand
/// in the room (hidden behind what is nearer); the ones before stand over everything, but the
/// tool arc's cards ([`board_depth`]).
const BELT: usize = ARC_LABEL + 1;

/// Where the belt's lock is among the boards: after the open group's items.
const BELT_LOCK: usize = BELT + 2 + belt::GROUPS.len() + belt::MAX_ITEMS;

/// Where the Browser's window is among the boards: after the belt's lock.
const WINDOW: usize = BELT_STRIP + 2;

/// Where the open belt's progress strip and its Cancel are among the boards, after its lock (no
/// longer drawn: the lock is part of the belt's shape now).
const BELT_STRIP: usize = BELT_LOCK + 1;

/// Where the Options window is among the boards (`options`): after the belt's window, in the
/// room as it is.
const OPTIONS: usize = WINDOW + 1;

/// Where the joints' glyphs are among the boards: after the belt and the windows (the boards
/// before [`JOINTS`] from [`BELT`] on are the belt's and the windows', hidden behind what is
/// nearer).
const JOINTS: usize = TOOL_IN_HAND + 1;

/// Where the tool in hand's flat icon is among the boards ([`ToolInHand`]; one with a 3D model has
/// none): in the room as the windows are.
const TOOL_IN_HAND: usize = PICKER + PICKER_SLOTS;

/// Where the arranged tool arc's tool picker is among the boards (`tool_picker`): its panel, its
/// tabs, its tiles, the marks over and under its grid, and a hold's ring; in the room as the
/// windows are.
const PICKER: usize = FRAMES + 3 * window_frame::BOARDS;

/// The place of the tool picker's card among those the blur follows: past the tool arc's and the
/// Browser menu's, so it is joined with neither.
const PICKER_BLUR_PLACE: usize = 3000;

/// How many boards the tool picker has ([`PICKER`]).
const PICKER_SLOTS: usize = 1 + tool_picker::MAX_TABS + 2 * tool_picker::TILE_SLOTS + 3;

/// Where the windows' controls are among the boards (`window_frame`): the Browser's window's,
/// then the Options window's, then the tool picker's, in the room as the windows are.
const FRAMES: usize = OPTIONS + 1;

/// The most joints' glyphs drawn: the nearest.
const MAX_JOINTS: usize = 48;

/// The `max` of `items` with the least first number (a squared distance), in no particular order:
/// chosen by a partial selection, not a sort of them all (a design may have thousands of joints).
fn nearest<T>(mut items: Vec<(f64, T)>, max: usize) -> Vec<(f64, T)> {
    if max == 0 {
        return Vec::new();
    }
    if items.len() > max {
        items.select_nth_unstable_by(max, |a, b| a.0.total_cmp(&b.0));
        items.truncate(max);
    }
    items
}

/// Which joint each of the joints' sign slots ([`JOINTS`] on) shows. A joint keeps its slot
/// while it is shown, so its painted glyph stays with it as the head moves and other joints come
/// nearer or go further, instead of the slots' glyphs being painted again in another order.
struct JointSlots {
    ids: [Option<u64>; MAX_JOINTS],
}

impl Default for JointSlots {
    /// No joint shown.
    fn default() -> JointSlots {
        JointSlots { ids: [None; MAX_JOINTS] }
    }
}

impl JointSlots {
    /// The slot of each joint in `ids` (the joints shown now), in their order: the one it had,
    /// else one a joint no longer shown left. Slots of joints no longer shown are freed. A joint
    /// named again (a design file may repeat an id) or past [`MAX_JOINTS`] gets none.
    fn assign(&mut self, ids: &[u64]) -> Vec<Option<usize>> {
        for slot in &mut self.ids {
            if slot.is_some_and(|id| !ids.contains(&id)) {
                *slot = None;
            }
        }
        ids.iter()
            .enumerate()
            .map(|(n, id)| {
                if ids[..n].contains(id) {
                    return None;
                }
                if let Some(k) = self.ids.iter().position(|s| *s == Some(*id)) {
                    return Some(k);
                }
                let k = self.ids.iter().position(Option::is_none)?;
                self.ids[k] = Some(*id);
                Some(k)
            })
            .collect()
    }
}

/// How tall a joint's glyph is for each metre it is from the head, and at least and at most
/// (metres): about as big to the eye as the window's.
const JOINT_PER_METRE: f64 = 0.03;
const JOINT_MIN: f64 = 0.006;
const JOINT_MAX: f64 = 0.08;

/// How many signs there can be: two pointed at, two said, four stick directions, the scale, the
/// tool arc's cards, the belt and its window, the joints, the frame rate,
/// the tool arc's workings, an open sketch's dimensions' values, the measurements standing at
/// what they measure, the two signs over the sticks, the Browser menu's cards, the card of a tool
/// called by its name, the line of what is said aloud and the name of a kind of work.
const BOARDS: usize = KIND_NAME + 1;

/// Where the name of the kind of work beside the tool arc's item under the hand is among the boards
/// (`kind_sign`), over everything.
const KIND_NAME: usize = VOICE_LINE + 1;

/// Where the line over the work of what is said aloud is among the boards ([`VoiceLine`]), over
/// everything.
const VOICE_LINE: usize = TOOL_CARD + 1;

/// How long that line says that no tool's name was heard (seconds).
const VOICE_LINE_SECONDS: f64 = 1.5;

/// Where the card of a tool called by its name is among the boards (`tool_card`): in the room's
/// depth writing none, as the tool arc's cards it stands in place of ([`board_depth`]).
const TOOL_CARD: usize = SKETCH_WORDS + 2;

/// Where the words lying on the open sketch at the right laser's point are among the boards:
/// the name of the tool just picked ([`SURFACE_NAME`]), then what is said to the right hand
/// ([`SURFACE_SAID`]). Over everything.
const SKETCH_WORDS: usize = RELATION_ROW + relation_row::SLOTS;

/// Whether the name of the tool just picked lies on the sketch over the tool's figure at the
/// right laser's end (over 0.5), the eyes being there and not on the controller; how tall its
/// letters are and how far over the laser's point its middle is (the figure's measures,
/// `laser_tip::measure`). It shows for a moment and fades out (`laser_tip::name_fade`).
const SURFACE_NAME: f64 = 1.0;
const SURFACE_NAME_SIZE: f64 = 5.0;
const SURFACE_NAME_LIFT: f64 = 11.0;

/// Whether what is said to the right hand in an open sketch (a refusal, a conflict, what was
/// done) lies on the sketch over the right laser's point and not at the controller (over 0.5);
/// how tall its line is and how far over the laser's point it lies (the figure's measures);
/// and how much further up while the relations lie there (`relation_row`).
const SURFACE_SAID: f64 = 1.0;
const SURFACE_SAID_SIZE: f64 = 8.0;
const SURFACE_SAID_LIFT: f64 = 26.0;
const SURFACE_SAID_OVER_ROW: f64 = 20.0;

/// Where the relations lying on the sketch are among the boards (`relation_row`): the ground,
/// the icons and the name. After the relation list, over everything.
const RELATION_ROW: usize = RELATION_POPUP + relation_popup::SLOTS;

/// How long after the right A is let go a relation named in the words is still applied
/// (seconds): the words said last are read once the microphone has closed.
const RELATION_SAID_SECONDS: f64 = 1.5;

/// Where the relation list at the right laser is among the boards (`relation_popup`): its
/// ground, its icons, its frame and its name. Last, over everything.
const RELATION_POPUP: usize = VIEW_DEBUG + 3;

/// Where the standard views' centre, its threshold's circle and where a view would put it are
/// among the boards (`VrSettings::view_snap_debug`), over everything; and the dots' size (metres).
const VIEW_DEBUG: usize = AXIS_LETTERS + 3;

/// Where the Origin widget's axis letters are among the boards (X, Y, Z), drawn as the planes'
/// names are.
const AXIS_LETTERS: usize = PLANE_LABELS + 3;
const VIEW_DEBUG_DOT: f64 = 0.012;

/// Where the origin planes' names are among the boards (Base, Front, Side), in the room writing no
/// depth, so the model hides them where it is in front.
const PLANE_LABELS: usize = VIEW_LABEL + 1;

/// The origin planes' names: how much of white they are (0 to 1), and how tall (a share of the
/// plane's square's side as drawn).
const PLANE_LABEL_OPACITY: f64 = 0.35;
const PLANE_LABEL_SIZE: f64 = 0.07;

/// Where the standard view's name under the model is among the boards (`view_snap`), over
/// everything.
const VIEW_LABEL: usize = FACE_HOLD + 1;

/// The standard view's name under the model: how long it stays (seconds), how quickly it fades
/// then (seconds), how far under the model's bounding sphere it stands (metres for each metre
/// between it and the head), and its size (a factor on the size its distance asks for).
const VIEW_LABEL_SECONDS: f64 = 2.0;
const VIEW_LABEL_FADE_SECONDS: f64 = 0.25;
const VIEW_LABEL_GAP: f64 = 0.04;
const VIEW_LABEL_SIZE: f64 = 1.0;

/// Where the ring of the hold that edits a face's feature is among the boards, over everything.
const FACE_HOLD: usize = POINTER_AID + 4;

/// Where the laser pointers' setup aid is among the boards (`VrSettings::pointer_show_centre`):
/// each hand's centre point's dot and the line along its ray to where it starts, over everything.
const POINTER_AID: usize = BROWSER_MENU + browser_menu::SLOTS;

/// Where the Browser menu's cards are among the boards (`browser_menu`): after the signs over
/// the sticks, over everything, so the model never hides the menu.
const BROWSER_MENU: usize = STICK_SIGNS + 2;

/// Where the signs over the sticks are among the boards: the snapping's step over the stick that
/// sets it, then the drawing tool's icon over the right stick. Last, over everything.
const STICK_SIGNS: usize = LABELS + labels::MAX_LABELS;

/// The snapping's step over its stick: how tall its sign is and how far over the stick it stands
/// (metres; how far ahead is `SNAP_SIGN_AHEAD`), how long it stays after the centre moved
/// (seconds), and how far off its middle a stick without a touch sensor is before it shows.
const SNAP_SIGN_HEIGHT: f64 = 0.014;
const SNAP_SIGN_LIFT: f64 = 0.03;
/// How far ahead of the stick it stands, near the controller's top end (metres, along the
/// controller's forward): where the tool carousel stands over the right stick.
const SNAP_SIGN_AHEAD: f64 = 0.045;
const SNAP_SIGN_STAYS: f64 = 1.2;
const SNAP_SIGN_STICK: f32 = 0.2;

/// The drawing tool's (or relation's) flat icon over the right stick, where the carousel has no 3D
/// icon for it (`sketch_draw::carousel_models`): how tall its board is (metres).
const TOOL_SIGN_HEIGHT: f64 = 0.018;

/// Where a sign stands `lift` over `stick`, along the controller's up.
fn over_stick(stick: &Stick, lift: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| stick.at[k] + stick.up[k] * lift)
}

/// Where a sign stands `lift` over `stick` and `back` behind it, toward the user along the
/// controller (against its forward).
fn behind_stick(stick: &Stick, lift: f64, back: f64) -> [f64; 3] {
    let over = over_stick(stick, lift);
    [0, 1, 2].map(|k| over[k] - stick.forward[k] * back)
}

/// The snapping's centre after its stick flicked `flick`: right a power of ten up, left one down
/// (`scrub::centre_stepped`). `None` when it stays (no flick, up or down, or at its end).
fn centre_after(centre: i32, flick: Option<Direction>) -> Option<i32> {
    let up = match flick? {
        Direction::Right => true,
        Direction::Left => false,
        Direction::Up | Direction::Down => return None,
    };
    Some(solidcraft_vr::scrub::centre_stepped(centre, up)).filter(|next| *next != centre)
}

/// Where an open sketch's dimensions' values, then its relations' glyphs, are among the boards
/// (`sketch_edit`): after the tool arc's workings, over everything.
const SKETCH_DIMS: usize = ARC_WORKINGS + arc_workings::LINES;

/// Where the measurements standing at what they measure are among the boards (`labels`): last,
/// over everything, so the model never hides them.
const LABELS: usize = SKETCH_DIMS + sketch_edit::SLOTS;

/// Where the frame-rate counter's sign is among the boards (`display`): over everything.
const RATE: usize = JOINTS + MAX_JOINTS;

/// Where the tool arc's workings' numbers are among the boards (`arc_workings`): last, over
/// everything.
const ARC_WORKINGS: usize = RATE + 1;

/// How far the stick scrolls the Browser's window at full push (points a second).
const WHEEL_SPEED: f32 = 700.0;

/// How tall the scale's sign is (metres).
const READOUT_HEIGHT: f64 = 0.03;

/// How tall the sign saying what a hand did is (metres).
const SAID_HEIGHT: f64 = 0.02;

/// How tall the stick's labels are (metres).
const STICK_LABEL_HEIGHT: f64 = 0.012;

/// A sign: its words, where it stands in the room, its height (`None`: as tall as its distance
/// from the head asks, standing above the point), and its colours.
#[derive(Clone, Debug, PartialEq)]
struct Board {
    text: String,
    at: [f64; 3],
    height: Option<f64>,
    /// Without a height: a factor on the size its distance asks for.
    factor: f64,
    /// A sign, a belt bubble or a card.
    look: sign::Look,
    fill: egui::Color32,
    ink: egui::Color32,
    /// Bent round the belt's curve, fixed in the room (not turned toward the head).
    bend: Option<belt::Bend>,
    /// Standing on these right and up directions (the tool arc's cards, which face the way the
    /// arc stands them), not turned toward the head.
    axes: Option<[[f64; 3]; 2]>,
}

/// A line over the work about what is said aloud, where the eyes are and not at the controller: that
/// the microphone is open for a tool's value or name and what it hears, or that no tool's name was
/// heard.
struct VoiceLine {
    text: String,
    /// The place it stands over (the room), or, being the tool arc's microphone, under (`arc_mic`).
    at: [f64; 3],
    under: bool,
    /// Until when (the frame's time); `None`: while the microphone is open for it.
    until: Option<f64>,
}

impl VoiceLine {
    /// Its board, facing `head`: as tall, and as far over its place, as what is said on an open
    /// sketch ([`SURFACE_SAID`]); under the arc's microphone, clear of it.
    fn board(&self, head: [f64; 3]) -> Board {
        let t = solidcraft_theme::Tokens::get();
        let measure = laser_tip::measure(head, self.at);
        let height = solidcraft_vr::tune!(SURFACE_SAID_SIZE).clamp(1.0, 40.0) * measure;
        let lift = if self.under { -arc_mic::words_down(height) } else { solidcraft_vr::tune!(SURFACE_SAID_LIFT).clamp(0.0, 80.0) * measure };
        Board {
            text: self.text.clone(),
            at: [self.at[0], self.at[1] + lift, self.at[2]],
            height: Some(height),
            factor: 1.0,
            look: sign::Look::Sign,
            fill: t.nav_tip,
            ink: t.nav_tip_ink,
            bend: None,
            axes: None,
        }
    }
}

/// The belt's bubbles into `out` ([`BELT`] on): its groups (the open one lit), and the open
/// group's items above it; the one a ray points at bigger. `speech`: the microphone is open (or
/// has just closed), at this level (0 to 1), with these words said so far, the resting circle
/// turned this far into it (0 to 1): the circle shows it (`sign::Look::BeltShape`'s `mic`).
fn belt_boards(out: &mut [Option<Board>; BOARDS], layout: &belt::Layout, belt: &belt::Belt, state: &belt::State, fade: f32, speech: Option<(f64, String, f64)>) {
    let t = solidcraft_theme::Tokens::get();
    let fade = (fade * 100.0).round().clamp(5.0, 100.0) as u8;
    let hovered = |spot: belt::Spot| belt.hover.iter().flatten().any(|(s, _)| *s == spot);
    // The box around the groups, and the handle under it (lit while pointed at or held), all
    // bent round the belt's curve.
    let bend = Some(layout.bend);
    let panel = |look, at, height| Board {
        text: String::new(),
        at,
        height: Some(height),
        factor: 1.0,
        look,
        fill: t.dialog_body,
        ink: t.form_ink,
        bend,
        axes: None,
    };
    // The shape: the resting circle (with the ring of the work under way) opening into the bar,
    // and the handle row under it, round the circle's bottom or straight under the bar; the
    // handle lit while pointed at or held (never while locked: nothing to take hold of), the lock
    // a dot until a ray is on it.
    let shape = layout.shape;
    let thousandths = |v: f64| ((v / shape.height.max(1e-6)) * 1000.0).round().clamp(0.0, 4000.0) as u16;
    let held = !belt.locked && (belt.held.is_some() || hovered(belt::Spot::Handle));
    let lock = match (hovered(belt::Spot::Lock), belt.locked) {
        (true, locked) => 2 + u8::from(locked),
        (false, locked) => u8::from(locked),
    };
    // The ring only once work has run a while (`belt::RING_AFTER_SECONDS`), fading in and out.
    let ring_fade = (belt.ring_shown() * 10.0).round().clamp(0.0, 10.0) as u8;
    let (ring, words) = if ring_fade > 0 { (belt.ring, belt.ring_words.clone()) } else { (0, String::new()) };
    // The open microphone: one more than its level in the picture's steps, and its words in the
    // ring's number's place.
    let (mic, mic_in, words) = match speech {
        Some((level, said, turned)) => {
            let steps = f64::from(sign::MIC_STEPS);
            (1 + (level.clamp(0.0, 1.0) * f64::from(sign::MIC_LEVELS)).round() as u8, (turned.clamp(0.0, 1.0) * steps).round().clamp(1.0, steps) as u8, said)
        }
        None => (0, 0, words),
    };
    let look = sign::Look::BeltShape {
        ratio_tenths: ((shape.width / shape.height.max(1e-6)) * 10.0).round().clamp(10.0, 80.0) as u32,
        disc: thousandths(layout.disc),
        bar: thousandths(layout.panel.height),
        bubble: thousandths(layout.bubble),
        morph: (layout.morph.clamp(0.0, 1.0) * 32.0).round() as u8,
        ring,
        ring_fade,
        handle_lit: held,
        lock,
        mic,
        mic_in,
    };
    out[BELT] = Some(Board { text: words, ..panel(look, shape.middle, shape.height) });
    // The open bar's progress strip, its readout and its Cancel (a dot that shows its X while a
    // ray is on it), while work is under way.
    if let (Some(busy), Some((at, strip_width))) = (belt.busy.as_ref(), layout.strip.filter(|_| layout.morph > 0.5)) {
        let percent = busy.fraction.map_or(255, |f| (f * 100.0).round().clamp(0.0, 100.0) as u8);
        let sweep = ((solidcraft_ui_egui::now_ms() / 1000.0 * 20.0) as u64 % 25) as u8;
        let strip = sign::Look::BusyStrip { percent, sweep };
        let readout = match busy.fraction {
            Some(f) => format!("{} · {:.0}%", busy.label, (f * 100.0).floor()),
            None => busy.label.clone(),
        };
        let height = strip_width * 96.0 / 768.0;
        out[BELT_STRIP] = Some(Board { text: readout, ..panel(strip, at, height) });
        if let Some(cancel) = layout.cancel {
            let look = sign::Look::WindowDot { more: false, grown: if hovered(belt::Spot::Cancel) { sign::DOT_STEPS } else { 0 } };
            out[BELT_STRIP + 1] = Some(panel(look, cancel, layout.bubble * belt::LOCK_SIZE));
        }
    }
    let bubble = |item: &belt::Item, at: [f64; 3], lit: bool, big: bool| {
        let look = sign::Look::Bubble { icon: item.icon, lit, fade: if item.on { 100 } else { fade } };
        let (fill, ink) = match (lit, item.on) {
            (true, _) => (t.accent, t.on_accent),
            (false, true) => (t.nav_tip, t.nav_tip_ink),
            (false, false) => (t.nav_tip, t.text_dim),
        };
        Board {
            text: item.words.clone(),
            at,
            height: Some(layout.bubble * if big { 1.25 } else { 1.0 }),
            factor: 1.0,
            look,
            fill,
            ink,
            bend,
            axes: None,
        }
    };
    // The bubbles once the bar has (nearly) opened.
    for (g, (group, at)) in belt::GROUPS.iter().zip(&layout.groups).enumerate().filter(|_| layout.morph > 0.7) {
        let spot = belt::Spot::Group(g);
        let open = belt.open == Some(g) || (group.is_window() && belt.window) || (*group == belt::Group::Options && belt.options);
        out[BELT + 2 + g] = Some(bubble(&belt::group_item(*group), *at, open || hovered(spot), hovered(spot)));
    }
    if let Some(group) = belt.open.and_then(|g| belt::GROUPS.get(g)) {
        for (k, (item, at)) in belt::items(*group, state).iter().zip(&layout.items).enumerate().take(belt::MAX_ITEMS) {
            let spot = belt::Spot::Item(k);
            out[BELT + 2 + belt::GROUPS.len() + k] = Some(bubble(item, *at, item.current || hovered(spot), hovered(spot)));
        }
    }
}

/// The tool arc's row items as the arc takes them (`tool_arc::Item`, ids it hands back by place).
fn arc_items(items: &[solidcraft_ui_egui::vr_tools::ArcItem]) -> Vec<tool_arc::Item> {
    let ids = |list: &[&'static str]| list.iter().map(|id| id.to_string()).collect();
    items.iter().map(|item| tool_arc::Item { id: item.id.to_string(), up: ids(&item.up), down: ids(&item.down) }).collect()
}

/// The board slot of the tool arc's card at `place`: each place of the row has its own, and each
/// place of the up and of the down column, so a card's picture is painted again only when what
/// it shows changes. The columns of different items take the same places (one is open a side at a
/// time). `None` past what the arc shows (`tool_arc::ROW_PLACES` places of the row,
/// `tool_arc::COLUMN_PLACES` a column).
fn arc_slot(place: tool_arc::Place) -> Option<usize> {
    match place {
        tool_arc::Place::Row(p) if p < tool_arc::ROW_PLACES => Some(ARC_SLOTS + p),
        tool_arc::Place::Column { up, index } if index < tool_arc::COLUMN_PLACES => {
            Some(ARC_SLOTS + tool_arc::ROW_PLACES + if up { 0 } else { tool_arc::COLUMN_PLACES } + index)
        }
        _ => None,
    }
}

/// The command the tool arc's `entry` names among its `items`: a row item's, or an entry's of its
/// up or down column. `None` for a place it does not have, and for the arranging's own cards.
fn picked(items: &[tool_arc::Item], entry: tool_arc::Entry) -> Option<&str> {
    match entry {
        tool_arc::Entry::Item(i) => items.get(i).map(|item| item.id.as_str()),
        tool_arc::Entry::Column { item, up, index } => {
            items.get(item).and_then(|item| if up { &item.up } else { &item.down }.get(index)).map(String::as_str)
        }
        _ => None,
    }
}

/// The name of what the hand is on along the open tool arc (the tool it carries while arranged):
/// a tool's name after what the arc is of or what the tool is for (unless that stands beside it,
/// `kind_sign`), "+" for a "+", Reset's word for Reset. `None` while the arc is not open (closing too)
/// or the hand is on nothing, or on its microphone.
fn arc_label(open: &ArcOpen) -> Option<String> {
    use tool_arc::Entry;
    if !open.arc.is_open() {
        return None;
    }
    // A tool carried from the picker: its name.
    if let Some(carry) = &open.carry {
        return open.entries.get(carry.id.as_str()).map(|e| e.label.clone());
    }
    // The tool picker open: the name of the tile or the tab the ray is on.
    if let Some(picker) = &open.picker {
        return match picker.hovered()? {
            tool_picker::Spot::Tile(i) => picker.tiles().get(i).and_then(|t| open.entries.get(t.id.as_str())).map(|e| e.label.clone()),
            tool_picker::Spot::Tab(k) => picker.tabs().get(k).map(|t| t.name.clone()),
        };
    }
    let entry = open.arc.carried().or_else(|| open.arc.hovered())?;
    let name = match entry {
        Entry::Add { .. } | Entry::ColumnAdd { .. } => Some("+".to_string()),
        Entry::Reset => Some(solidcraft_ui_text::tr("vr.arc_reset").to_string()),
        Entry::Mic => None,
        Entry::Item(_) | Entry::Column { .. } => {
            let e = open.arc.tool_of(entry).and_then(|id| open.entries.get(id))?;
            // A preset's entry (not the presets' item itself) says that it is one.
            let preset = solidcraft_ui_egui::vr_tools::is_preset(e.id) && e.id != solidcraft_ui_egui::vr_tools::PRESETS;
            let name = if preset { solidcraft_ui_text::format("vr.arc_preset_caption", &[("name", &e.label)]) } else { e.label.clone() };
            Some(name).filter(|l| !l.trim().is_empty())
        }
    }?;
    // A context's arc says which it is first ("Edge · Fillet"), so what is arranged is clear.
    Some(match open.context {
        Some(context) => {
            let word = solidcraft_ui_text::tr(context.words()).to_string();
            solidcraft_ui_text::format("vr.arc_context_caption", &[("context", &word), ("name", &name)])
        }
        // A tab's says what the tool's item is for ("Face · Offset Face"), where its items have it
        // and it does not stand beside the item (`kind_sign`).
        None => {
            let kind = open.tab.zip(open.arc.tool_of(entry)).filter(|_| !kind_sign::on(open));
            let kind = kind.and_then(|(tab, id)| solidcraft_ui_egui::vr_tools::arc_kind(tab, id));
            match kind {
                Some(kind) => with_kind(&solidcraft_ui_text::tr(kind), name),
                None => name,
            }
        }
    })
}

/// A tool's `name` after `kind`, what its item of the arc is for ("Face · Offset Face"): the name
/// alone where the two are the same word (Measure), or are too long for the board together.
fn with_kind(kind: &str, name: String) -> String {
    let both = solidcraft_ui_text::format("vr.arc_context_caption", &[("context", kind), ("name", &name)]);
    let same = kind.trim().to_lowercase() == name.trim().to_lowercase();
    if same || both.chars().count() > sign::LABEL_CHARS { name } else { both }
}

/// How tall the name's board is (metres): its picture's height, its letters [`tool_arc::LABEL_EM`].
fn arc_label_height() -> f64 {
    tool_arc::LABEL_EM * f64::from(sign::LABEL_PX[1]) / f64::from(sign::LABEL_FONT)
}

/// How tall a card of the tool arc's presets is, in a tool's icon size there: a bubble, wider
/// than tall, about as wide as the row's spacing leaves it.
const PRESET_CARD: f64 = 1.05;

/// The tool arc's items into `out` ([`ARC_SLOTS`] on): each its icon alone, no words and no
/// background ([`sign::Look::ArcIcon`]), standing on the item's own axes, its icon as big as the
/// arc draws the item; one that cannot start faded to `fade` (0 to 1). A column closing as another
/// opens on the same side shares its places: the bigger item is drawn. While the arc is arranged
/// every item but Reset has a thin ring in the accent, the one the hand is on or carries a wider,
/// deeper one; the one it opens on its dot; its "+"s are a plus in a wire cube (faded with nothing
/// left to add) and Reset its word. And at [`ARC_LABEL`], while the arc is open, the name of what
/// the hand is on ([`arc_label`]) at the controller holding it (`at`: that controller as it is
/// drawn, and the point between the eyes with the head's up), facing the eyes
/// ([`tool_arc::label_place`]).
fn arc_boards(out: &mut [Option<Board>; BOARDS], open: &ArcOpen, fade: f32, at: Option<(&Controller, ([f64; 3], [f64; 3]))>) {
    let t = solidcraft_theme::Tokens::get();
    let fade = (fade * 100.0).round().clamp(5.0, 100.0) as u8;
    let hovered = open.arc.hovered();
    let arranged = open.arc.is_pinned();
    for card in open.arc.cards() {
        let Some(slot) = arc_slot(card.place) else { continue };
        // Its microphone, where there is no 3D model of it ([`arc_models`]).
        if card.entry == tool_arc::Entry::Mic {
            out[slot] = Some(arc_mic::flat(&card, open.mic));
            continue;
        }
        // What it shows: a command's icon, or the arranging's own "+" and Reset.
        let (text, icon, enabled) = match card.entry {
            tool_arc::Entry::Add { .. } | tool_arc::Entry::ColumnAdd { .. } => (String::new(), Some(sign::PLUS_ICON), !card.marks.spent),
            tool_arc::Entry::Reset => (solidcraft_ui_text::tr("vr.arc_reset").to_string(), None, true),
            entry => {
                let Some(e) = open.arc.tool_of(entry).and_then(|id| open.entries.get(id)) else { continue };
                // A tool with no icon at all says its name instead, or it would not be seen.
                match e.icon {
                    Some(icon) => (String::new(), Some(icon), e.enabled),
                    None => (e.label.clone(), None, e.enabled),
                }
            }
        };
        let height = tool_arc::CARD_SIZE * card.scale / sign::ARC_ICON_SHARE;
        if out[slot].as_ref().and_then(|b| b.height).is_some_and(|drawn| drawn >= height) {
            continue;
        }
        // Not arranged, the one the hand is on glows in the accent, eased in and out.
        let glow = (open.arc.glow(&card) * f64::from(sign::GLOW_STEPS)).round() as u8;
        let ring = match card.entry {
            _ if !arranged && glow > 0 => sign::Ring::Glow(glow),
            _ if !arranged => sign::Ring::None,
            tool_arc::Entry::Reset => sign::Ring::None,
            entry if card.marks.carried || hovered == Some(entry) => sign::Ring::Wide,
            _ => sign::Ring::Thin,
        };
        // Dimmed while the tool picker stands over the arc, so the picker reads as a popup.
        let fade = if enabled { 100 } else { fade };
        let fade = match open.picker.as_ref().filter(|_| open.window_shown()) {
            Some(picker) => (f64::from(fade) * picker.grid().tile_look().arc_dim).round().clamp(5.0, 100.0) as u8,
            None => fade,
        };
        // One of the presets' entries is its own kind of card, never a tool's icon: a bubble as
        // the belt's, its name under its tab's icon (its name alone where it has none), lit for
        // the preset the arc shows and for the one the hand is on or carries.
        let preset = open.arc.tool_of(card.entry).and_then(|id| open.entries.get(id)).filter(|e| solidcraft_ui_egui::vr_tools::is_preset(e.id));
        if let Some(e) = preset {
            let lit = open.preset == Some(e.id) || card.marks.carried || hovered == Some(card.entry);
            let height = tool_arc::CARD_SIZE * card.scale * PRESET_CARD;
            if out[slot].as_ref().and_then(|b| b.height).is_some_and(|drawn| drawn >= height) {
                continue;
            }
            out[slot] = Some(Board {
                text: e.label.clone(),
                at: card.at,
                height: Some(height),
                factor: 1.0,
                look: sign::Look::Bubble { icon: e.icon, lit, fade },
                fill: t.nav_tip,
                ink: t.nav_tip_ink,
                bend: None,
                axes: Some([card.axes[0], card.axes[1]]),
            });
            continue;
        }
        let look = sign::Look::ArcIcon { icon, fade, ring, home: arranged && card.marks.home };
        out[slot] = Some(Board {
            text,
            at: card.at,
            height: Some(height),
            factor: 1.0,
            look,
            fill: t.nav_tip,
            ink: t.nav_tip_ink,
            bend: None,
            axes: Some([card.axes[0], card.axes[1]]),
        });
    }
    let right = open.hand != Hand::Left.index();
    out[ARC_LABEL] = arc_label(open).zip(at).and_then(|(text, (held, (eyes, head_up)))| label_board(text, held, eyes, head_up, right));
}

/// The words `text` (the drawing tool's name) lying on the sketch tool ring (`ring`, `shape`):
/// in its plane (tipped up by `sketch_draw::ring_label`'s tilt), just ahead of the front tool, read
/// left to right along the ring's right from the user's side, its top toward the ring's front.
/// Fixed to the controller (no turning to the eyes). `None` where the ring has no front place.
fn ring_label_board(text: String, ring: solidcraft_vr::sketch_draw::RingFrame, shape: solidcraft_vr::sketch_draw::RingShape) -> Option<Board> {
    let t = solidcraft_theme::Tokens::get();
    let (front, [right, way, up]) = solidcraft_vr::sketch_draw::ring_spot(ring, shape, 0.0, 0.0)?;
    let (ahead, tilt, size) = sketch_draw::ring_label();
    let (s, c) = tilt.sin_cos();
    let board_up = [0, 1, 2].map(|k| way[k] * c + up[k] * s);
    let height = arc_label_height() * size;
    let width = height * f64::from(sign::LABEL_PX[0]) / f64::from(sign::LABEL_PX[1]);
    // The words start at the picture's left: about this wide, centred on the front tool.
    let em = height * f64::from(sign::LABEL_FONT) / f64::from(sign::LABEL_PX[1]);
    let words = text.chars().count() as f64 * em * 0.55;
    let anchor = [0, 1, 2].map(|k| front.at[k] + way[k] * (front.size * 0.5 + ahead + height * 0.5 * c));
    let middle = [0, 1, 2].map(|k| anchor[k] + right[k] * (width - words) * 0.5);
    middle.iter().all(|v| v.is_finite()).then(|| Board {
        text,
        at: middle,
        height: Some(height),
        factor: 1.0,
        look: sign::Look::Label { right: false },
        fill: t.nav_tip,
        ink: t.nav_tip_ink,
        bend: None,
        axes: Some([right, board_up]),
    })
}

/// The words `text` at the inside of the controller `held` (as it is drawn; `right`: the right
/// hand's, else the left's, mirrored), where the tool arc's hovered name stands
/// ([`tool_arc::label_place`]), facing the point between the eyes (`eyes`, with the head's up):
/// the tool arc's name, and the readout of a handle on the model (`handles`). `None` with the
/// eyes where the controller is.
fn label_board(text: String, held: &Controller, eyes: [f64; 3], head_up: [f64; 3], right: bool) -> Option<Board> {
    let t = solidcraft_theme::Tokens::get();
    let place = tool_arc::label_place(held, eyes, head_up, !right)?;
    let height = arc_label_height();
    let width = height * f64::from(sign::LABEL_PX[0]) / f64::from(sign::LABEL_PX[1]);
    // The words run inward from the controller: the board's middle half its width that way.
    let [across, up, _] = place.axes;
    let inward = if right { -0.5 } else { 0.5 } * width;
    let middle = [0, 1, 2].map(|k| place.anchor[k] + across[k] * inward);
    Some(Board {
        text,
        at: middle,
        height: Some(height),
        factor: 1.0,
        look: sign::Look::Label { right },
        fill: t.nav_tip,
        ink: t.nav_tip_ink,
        bend: None,
        axes: Some([across, up]),
    })
}

/// The tool arc's items (as [`arc_boards`] put them in `out`) whose tool's icon has a 3D model in
/// `icons`: the model drawn in the item's place ([`sign::MODEL_ICON`] in its picture, which then
/// shows only its ring and dot, or nothing and is left out), its longest side the item's size,
/// facing the way the item does, tipped back a little; a hovered row item's swinging gently (its
/// spin), a column item's at the arc's three-quarter turn; one that cannot start greyed. An item
/// without a model keeps its flat icon. At most [`arc_icons::MAX_SHOWN`].
fn arc_models(out: &mut [Option<Board>; BOARDS], open: &ArcOpen, icons: &arc_icons::Loaded) -> Vec<arc_icons::Draw> {
    use solidcraft_vr::icon_models;
    let mut draws = Vec::new();
    for card in open.arc.cards() {
        if draws.len() >= arc_icons::MAX_SHOWN {
            break;
        }
        // The item its slot shows (a column closing shares its places with one opening).
        let Some(slot) = arc_slot(card.place) else { continue };
        let Some(board) = out[slot].as_mut().filter(|b| b.at == card.at) else { continue };
        // The microphone it opened on.
        if card.entry == tool_arc::Entry::Mic {
            if let Some(draw) = arc_mic::model(&card, icons, open.mic) {
                draws.push(draw);
                out[slot] = None;
            }
            continue;
        }
        // The arranging's "+" is a plus made in code, alone: no flat plus, no box, no ring.
        let plus = matches!(card.entry, tool_arc::Entry::Add { .. } | tool_arc::Entry::ColumnAdd { .. });
        // The tool, and its icon id, whose own colour in SolidCraft's icon set its accent parts take.
        let tool = if plus { None } else { open.arc.tool_of(card.entry).and_then(|id| open.entries.get(id)) };
        let named = tool.and_then(|e| e.icon);
        let model = if plus { icons.of(icon_models::PLUS) } else { tool.and_then(|e| icons.tool(e.id, e.icon)) };
        let tint = named.map_or(arc_icons::NO_TINT, arc_icons::tint_of);
        let Some(icon) = model else { continue };
        let sign::Look::ArcIcon { icon: shown, fade, ring, home } = &mut board.look else { continue };
        let Some(world) = icon_models::placement(card.at, card.axes, tool_arc::CARD_SIZE * card.scale * if plus { 0.7 } else { 1.0 }, card.spin)
        else {
            continue;
        };
        *shown = Some(sign::MODEL_ICON);
        // The "+" a carried tool would drop on: lit.
        let target = open.carry.as_ref().and_then(|c| c.target).is_some_and(|(_, entry)| entry == card.entry);
        let glow = if target { 1.0 } else { open.arc.glow(&card) as f32 };
        draws.push(arc_icons::Draw { icon, world, opacity: f32::from(*fade) / 100.0, glow, alpha: 1.0, tint });
        // Nothing left to paint: no board at all (the model glows itself).
        if plus || (matches!(*ring, sign::Ring::None | sign::Ring::Glow(_)) && !*home) {
            out[slot] = None;
        }
    }
    draws
}

/// The arranged tool arc's tool picker into `out` ([`PICKER`] on), standing on its window's
/// face: its panel; its tabs (the shown one lit); the tiles shown, each the tool's name under its
/// icon (its 3D icon where `icons` has one and there is `room` among the icons drawn, else its
/// flat one), the one the ray is on lit, those that do not fit greyed; the marks over and under the
/// grid where it holds more; and while the trigger is held on a tile, the hold's ring on it. The
/// 3D icons to draw. Only the tiles shown are drawn, each keeping its board while it is shown.
fn picker_boards(out: &mut [Option<Board>; BOARDS], open: &ArcOpen, icons: Option<&arc_icons::Loaded>, room: usize) -> Vec<arc_icons::Draw> {
    use tool_picker::{MAX_TABS, Spot, TILE_SLOTS};
    let mut draws = Vec::new();
    let Some(picker) = &open.picker else { return draws };
    let t = solidcraft_theme::Tokens::get();
    let (_, [right, up, outward]) = picker.frame();
    let g = picker.grid();
    let board = |text: String, look: sign::Look, uv: [f64; 2], lift: f64, height: f64| Board {
        text,
        at: picker.point(uv, lift),
        height: Some(height),
        factor: 1.0,
        look,
        fill: t.nav_tip,
        ink: t.nav_tip_ink,
        bend: None,
        axes: Some([right, up]),
    };
    let look = g.tile_look();
    // A tool picked up: only it, at the ray's end (shrinking away where it was let go off a "+"),
    // as big as a carried card is; the window hidden.
    if let Some(carry) = &open.carry {
        let share = carry.fading.map_or(1.0, |left| (left / tool_picker::drop_fade().max(1e-3)).clamp(0.0, 1.0));
        let side = tool_arc::CARD_SIZE * 1.2 * share;
        let Some(e) = open.entries.get(carry.id.as_str()) else { return draws };
        let model = icons.filter(|_| room > 0).and_then(|l| l.tool(e.id, e.icon));
        match model.zip(solidcraft_vr::icon_models::placement(carry.at, carry.axes, side, 0.0)) {
            Some((model, world)) => {
                let tint = e.icon.map_or(arc_icons::NO_TINT, arc_icons::tint_of);
                draws.push(arc_icons::Draw { icon: model, world, opacity: share as f32, glow: 1.0, alpha: 1.0, tint });
            }
            None if side > 0.0 => {
                let flat = sign::Look::ArcIcon { icon: e.icon, fade: (share * 100.0).round().clamp(5.0, 100.0) as u8, ring: sign::Ring::Wide, home: false };
                out[PICKER + 1 + MAX_TABS + TILE_SLOTS] = Some(Board {
                    text: String::new(),
                    at: carry.at,
                    height: Some(side / sign::ARC_ICON_SHARE),
                    factor: 1.0,
                    look: flat,
                    fill: t.nav_tip,
                    ink: t.nav_tip_ink,
                    bend: None,
                    axes: Some([carry.axes[0], carry.axes[1]]),
                });
            }
            None => {}
        }
        return draws;
    }
    // One dark, see-through rounded rectangle behind everything (the model blurred behind it).
    let ratio_tenths = ((g.width / g.height) * 10.0).round().clamp(1.0, 200.0) as u32;
    let alpha = (look.fill * 255.0).round().clamp(0.0, 255.0) as u8;
    out[PICKER] = Some(board(String::new(), sign::Look::Popup { ratio_tenths, alpha }, [0.0, 0.0], 0.0, g.height));
    // The tabs in one row, each as wide as its name, scrolled sideways where they do not fit (one
    // cut by the row's end fainter): the shown one on the accent's tint, the others plain.
    for (k, at, inside) in picker.tab_places().into_iter().take(MAX_TABS) {
        let Some(place) = g.tabs.get(k) else { continue };
        let lit = k == picker.tab();
        let hovered = picker.hovered() == Some(Spot::Tab(k));
        let height = g.tab_height * 0.8;
        let ratio_tenths = ((place.width / height) * 10.0).round().clamp(1.0, 160.0) as u32;
        let text_share = (look.tab_text / 0.8 * 100.0).round().clamp(10.0, 100.0) as u8;
        let fade = (((inside - 0.6) / 0.4).clamp(0.0, 1.0) * 100.0).round().clamp(20.0, 100.0) as u8;
        let look = sign::Look::PickerTab { lit, hovered, ratio_tenths, text_share, fade };
        out[PICKER + 1 + k] = Some(board(place.label.clone(), look, at, 0.002, height));
    }
    let unfit = (tool_picker::Picker::unfit_fade() * 100.0).round().clamp(5.0, 100.0) as u8;
    let tiles = picker.tiles();
    let names = PICKER + 1 + MAX_TABS;
    let flats = names + TILE_SLOTS;
    // Out of the window: the icon's middle, its front, and the names' surface a little behind it.
    let icon_out = look.icon * 0.55;
    let text_out = (look.icon * 1.05 - look.recess).max(0.001);
    for (i, uv, inside) in picker.shown() {
        let Some(tile) = tiles.get(i) else { continue };
        let Some(e) = open.entries.get(tile.id.as_str()) else { continue };
        let lit = picker.hovered() == Some(Spot::Tile(i));
        let fade = if tile.fits { 100 } else { unfit };
        let (grow, lift) = if lit { (look.growth, look.lift) } else { (1.0, 0.0) };
        let side = look.icon * grow * inside;
        let icon_at = [uv[0], uv[1] + look.icon_up];
        // The name under the icon, on the names' surface: white, the accent where the ray is.
        let name_height = look.name_height.min(g.pitch * 0.96 / 3.0) * inside;
        let name = sign::Look::TileName { lit, fade };
        out[names + i % TILE_SLOTS] = Some(board(e.label.clone(), name, [uv[0], uv[1] - look.name_down], text_out, name_height));
        // The 3D icon above it, grown and toward the head where the ray is; a tool with no model
        // its flat icon, no box.
        let model = icons.filter(|_| draws.len() < room).and_then(|l| l.tool(e.id, e.icon));
        match model.zip(solidcraft_vr::icon_models::placement(picker.point(icon_at, icon_out + lift), [right, up, outward], side, 0.0)) {
            Some((model, world)) => {
                let tint = e.icon.map_or(arc_icons::NO_TINT, arc_icons::tint_of);
                draws.push(arc_icons::Draw { icon: model, world, opacity: f32::from(fade) / 100.0, glow: if lit { 1.0 } else { 0.0 }, alpha: 1.0, tint });
            }
            None => {
                let flat = sign::Look::ArcIcon { icon: e.icon, fade, ring: sign::Ring::None, home: false };
                out[flats + i % TILE_SLOTS] = Some(board(String::new(), flat, icon_at, icon_out + lift, side / sign::ARC_ICON_SHARE));
            }
        }
    }
    let marks = flats + TILE_SLOTS;
    let most = g.most_scroll(tiles.len());
    let bottom = g.top - g.rows as f64 * g.row_pitch;
    for (k, (up_mark, more, v)) in [(true, picker.scroll() > 0.02, g.top + g.pad * 0.5), (false, picker.scroll() < most - 0.02, bottom - g.pad * 0.5)].into_iter().enumerate() {
        if more {
            out[marks + k] = Some(board(String::new(), sign::Look::BrowserMore { up: up_mark }, [0.0, v], 0.002, g.pad.max(0.008)));
        }
    }
    // The hold's ring round the icon held on.
    if let Some((i, share)) = picker.progress()
        && share > 0.0
    {
        let steps = (share * f64::from(sign::PROGRESS_STEPS)).round() as u8;
        let uv = g.tile(i, picker.scroll());
        out[marks + 2] = Some(board(String::new(), sign::Look::Progress { steps }, [uv[0], uv[1] + look.icon_up], look.icon * 1.1, look.icon * 1.45));
    }
    draws
}

/// The active tool's icon standing small on the front of the right controller, face up, fixed to
/// it (the tool in hand, `VrSettings::tool_in_hand`): it grows in as a tool becomes active and
/// shrinks away as none is, in the tool arc's opening time.
#[derive(Default)]
struct ToolInHand {
    /// The tool shown (still while it shrinks away), how far it has grown (0 to 1), and where it
    /// stood this frame (its middle, its right, up and face, its width in metres), for `vr.state`.
    tool: Option<&'static str>,
    appear: f64,
    pose: Option<([f64; 3], [[f64; 3]; 3], f64)>,
}

impl ToolInHand {
    /// One frame: `active` the tool in the right hand now, `held` the right controller as it is
    /// drawn. Its 3D icon to draw where `icons` has one (else its flat icon on its board, at
    /// [`TOOL_IN_HAND`] in `out`), at the settings' place and size in the controller's own axes,
    /// lying with its face along the controller's up and its top toward its front.
    fn step(
        &mut self,
        active: Option<&'static str>,
        held: Option<&Controller>,
        set: &VrSettings,
        dt: f64,
        out: &mut [Option<Board>; BOARDS],
        icons: Option<&arc_icons::Loaded>,
    ) -> Option<arc_icons::Draw> {
        let rate = dt.max(0.0) / tool_arc::OPEN_TIME;
        match active {
            Some(tool) if self.tool == Some(tool) => self.appear = (self.appear + rate).min(1.0),
            Some(tool) => (self.tool, self.appear) = (Some(tool), 0.0),
            None => {
                self.appear = (self.appear - rate).max(0.0);
                if self.appear <= 0.0 {
                    self.tool = None;
                }
            }
        }
        self.pose = None;
        let (tool, held) = (self.tool?, held?);
        let unit = |v: [f64; 3]| {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            (l.is_finite() && l > 1e-9).then(|| v.map(|c| c / l))
        };
        let column = |k: usize| unit([held.place[k][0], held.place[k][1], held.place[k][2]]);
        // The grip's right, up and back: the icon's right, its top toward the front, its face up.
        let (right, up, back) = (column(0)?, column(1)?, column(2)?);
        let mm = |v: f32| f64::from(v) / 1000.0;
        let [x, y, z] = set.tool_in_hand_at.map(mm);
        let at = held.around([x, y, -z], false);
        let t = self.appear.clamp(0.0, 1.0);
        let width = mm(set.tool_in_hand_size) * t * t * (3.0 - 2.0 * t);
        if !(width > 0.0) || !at.iter().all(|v| v.is_finite()) {
            return None;
        }
        let axes = [right, back.map(|v| -v), up];
        self.pose = Some((at, axes, width));
        let icon = solidcraft_ui_egui::vr_sketch_draw::icon(tool);
        if let Some(model) = icons.and_then(|l| l.tool(tool, icon))
            && let Some(world) = solidcraft_vr::icon_models::placement(at, axes, width, 0.0)
        {
            let tint = icon.map_or(arc_icons::NO_TINT, arc_icons::tint_of);
            return Some(arc_icons::Draw { icon: model, world, opacity: 1.0, glow: 0.0, alpha: 1.0, tint });
        }
        let t = solidcraft_theme::Tokens::get();
        out[TOOL_IN_HAND] = Some(Board {
            text: String::new(),
            at,
            height: Some(width / sign::ARC_ICON_SHARE),
            factor: 1.0,
            look: sign::Look::ArcIcon { icon, fade: 100, ring: sign::Ring::None, home: false },
            fill: t.nav_tip,
            ink: t.nav_tip_ink,
            bend: None,
            axes: Some([axes[0], axes[1]]),
        });
        None
    }

    /// For `vr.state`: the tool, whether it is drawn, and where.
    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "tool": self.tool,
            "shown": self.pose.is_some(),
            "appear": self.appear,
            "at": self.pose.map(|p| p.0),
            "axes": self.pose.map(|p| p.1),
            "width": self.pose.map(|p| p.2),
        })
    }
}

/// The VR accent (`VrSettings::accent`): the tab's own (the theme's) unless the settings choose a
/// colour, which then has a tint for a lit bubble's fill and an ink readable on that tint, as the
/// theme's accents have.
fn vr_accent(ctx: &egui::Context, set: &VrSettings) -> solidcraft_theme::TabAccent {
    let Some([r, g, b]) = set.accent.colour(set.accent_custom) else { return solidcraft_theme::TabAccent::current(ctx) };
    let t = solidcraft_theme::Tokens::get();
    let color = egui::Color32::from_rgb(r, g, b);
    let soft = solidcraft_theme::composite(egui::Color32::from_rgba_unmultiplied(r, g, b, 60), t.dialog_body.to_opaque());
    let readable = |ink: egui::Color32| solidcraft_theme::contrast_ratio(ink, soft) >= 4.5;
    let ink = [color, t.form_ink.to_opaque()].into_iter().find(|ink| readable(*ink)).unwrap_or(
        if solidcraft_theme::contrast_ratio(egui::Color32::BLACK, soft) >= solidcraft_theme::contrast_ratio(egui::Color32::WHITE, soft) {
            egui::Color32::BLACK
        } else {
            egui::Color32::WHITE
        },
    );
    solidcraft_theme::TabAccent { color, ink, soft }
}

/// Says once, as the 3D icons arrive, how many of the tools the tool arc can show (every tab's,
/// `vr_tools::arc_catalog`) have one, and how many show their flat icon.
fn log_arc_icons(app: &SolveApp, icons: &arc_icons::Loaded) {
    let mut tools: Vec<(&str, bool)> = solidcraft_ui_egui::vr_tools::arc_catalog(app)
        .into_iter()
        .flat_map(|(_, entries)| entries)
        .map(|e| (e.id, icons.tool(e.id, e.icon).is_some()))
        .collect();
    tools.sort_unstable();
    tools.dedup();
    let modelled = tools.iter().filter(|(_, has)| *has).count();
    log::info!(
        "VR: {modelled} of the {} tools the tool arc can show have a 3D icon; {} show their flat icon (assets/Icons-3D/sculpted/missing-in-app.md)",
        tools.len(),
        tools.len() - modelled
    );
}

/// Select on the belt's `spot` with hand `hand`: a group opens (or closes, when open), an item is
/// done and its group closes; File › Open lists the design files instead ([`belt_list_designs`]).
/// What was done, in the user's language, for the sign at the controller.
fn belt_act(
    app: &mut SolveApp,
    belt: &mut belt::Belt,
    spot: belt::Spot,
    hand: usize,
    state: &belt::State,
    from: Option<[f64; 3]>,
    put_back: &mut bool,
) -> String {
    // A group opening or closing shows File's own items again; Picture reads the folders anew.
    if matches!(spot, belt::Spot::Group(_)) {
        belt.files = None;
        belt.exports = false;
    }
    let act = match spot {
        // The lock turns when Select is let go on it (`Belt::lock_select`), not as it goes down.
        belt::Spot::Handle | belt::Spot::Lock | belt::Spot::Shape => return String::new(),
        // The open bar's Cancel: the work under way stops at its next check, as the operations
        // panel's X stops it.
        belt::Spot::Cancel => {
            let Some(key) = belt.busy.as_ref().map(|b| b.key.clone()) else { return String::new() };
            return match solidcraft_ui_egui::operations::cancel(app, &key) {
                Ok(()) => solidcraft_ui_text::tr("vr.belt_cancelling").to_string(),
                Err(why) => why,
            };
        }
        belt::Spot::Group(g) if belt::GROUPS.get(g) == Some(&belt::Group::Options) => {
            // Options opens its window in front of the user, or brings it back there when open:
            // its own close button closes it. On the Preferences pages, always: the context
            // menu, which shows in the same window, is put away (`Options::stand`).
            app.services.vr_context.shown = false;
            // So is the file window: its request is cancelled.
            solidcraft_ui_egui::vr_files::cancel(app);
            belt.options = true;
            belt.summon_options = true;
            belt.open = None;
            return String::new();
        }
        belt::Spot::Group(g) if belt::GROUPS.get(g).is_some_and(|group| group.is_window()) => {
            // One window shows the Browser or the tools: a group turns it to what it shows, and
            // closes it when it already shows that.
            let shows = belt::GROUPS.get(g).map_or(belt::Shows::Browser, |group| group.shows());
            if belt.window && belt.shows == shows {
                // Closed, it opens beside the belt again, wherever it was moved to.
                belt.window = false;
                belt.window_place = None;
            } else {
                belt.window = true;
                belt.shows = shows;
            }
            return String::new();
        }
        belt::Spot::Group(g) => {
            // Opened by resting on it a moment ago: the click (a habit) keeps it open.
            belt.open = if belt.open == Some(g) && !std::mem::take(&mut belt.dwelt) { None } else { Some(g) };
            return String::new();
        }
        belt::Spot::Item(k) => {
            let Some(item) = belt.open.and_then(|g| belt::GROUPS.get(g)).and_then(|g| belt::items(*g, state).into_iter().nth(k)) else {
                return String::new();
            };
            // The real room is always offered, to say why it cannot be shown where it cannot.
            if !item.on && item.act != belt::Act::Passthrough {
                return String::new();
            }
            item.act
        }
    };
    match act {
        // Open, Save As… and an export ask the file window, in front of the belt.
        belt::Act::Open => {
            (belt.open, belt.files) = (None, None);
            if let Some(opening) = &belt.opening {
                return solidcraft_ui_text::format("vr.belt_open_busy", &[("name", &opening.name)]);
            }
            return belt_ask_files(app, belt, hand, |app| {
                if solidcraft_ui_egui::vr_files::open_design(app) { String::new() } else { solidcraft_ui_text::tr("vr.files_busy").to_string() }
            });
        }
        belt::Act::SaveAs => {
            (belt.open, belt.files) = (None, None);
            let moved = solidcraft_ui_egui::browser::needs_capture(app, solidcraft_ui_egui::browser::SAVE);
            if let Some(why) = belt_refusal(act, moved) {
                return solidcraft_ui_text::tr(why).to_string();
            }
            return belt_ask_files(app, belt, hand, belt_save_as);
        }
        belt::Act::Export => {
            // The kinds of file listed in place of File's items, the group staying open.
            (belt.exports, belt.files) = (true, None);
            return String::new();
        }
        belt::Act::ExportAs(k) => {
            (belt.open, belt.files, belt.exports) = (None, None, false);
            let Some((extension, _)) = belt::EXPORTS.get(k).copied() else { return String::new() };
            return belt_ask_files(app, belt, hand, |app| belt_export(app, extension));
        }
        belt::Act::Picture => return belt_list_pictures(belt, &belt::picture_folders()),
        belt::Act::PictureFile(k) => {
            belt.open = None;
            let file = belt.files.take().and_then(|files| files.into_iter().nth(k));
            return file.map(|file| belt_place_picture(app, &file, from)).unwrap_or_default();
        }
        belt::Act::Reference => {
            belt.open = None;
            belt.files = None;
            app.services.vr_reference.open = true;
            return String::new();
        }
        _ => {}
    }
    belt.open = None;
    belt.files = None;
    belt_do(app, act, state, put_back)
}

/// Do `ask`, which may ask the file window for a file (`vr_files`): a request it made is the
/// belt's, taken by hand `hand` ([`belt::Belt::asked_files`]): the window stands in front of the
/// belt for it, and that hand says what came of it. What the hand says now (why nothing was
/// asked, where nothing was).
fn belt_ask_files(app: &mut SolveApp, belt: &mut belt::Belt, hand: usize, ask: impl FnOnce(&mut SolveApp) -> String) -> String {
    let before = solidcraft_ui_egui::vr_files::asked(app);
    let said = ask(app);
    if let Some(serial) = solidcraft_ui_egui::vr_files::asked(app).filter(|serial| Some(*serial) != before) {
        belt.asked_files = Some((serial, hand));
    }
    said
}

/// File › Save As…: the desktop's Save As, which asks the file window where and under what name
/// (a design never saved: the name the belt's Save would give it, [`unused_design_name`]). What
/// the hand says: why not, where it cannot be done now.
fn belt_save_as(app: &mut SolveApp) -> String {
    use solidcraft_ui_egui::toolbar::FileAction;
    if !FileAction::SaveAs.enabled(app) {
        return solidcraft_ui_text::tr("vr.files_busy").to_string();
    }
    if app.session.path.is_none() {
        let name = unused_design_name(&app.session.save_as_name());
        solidcraft_ui_egui::toolbar::save_named(app, &name);
    } else {
        FileAction::SaveAs.run(app);
    }
    String::new()
}

/// File › Export… › a kind of file: the desktop's File › Export of it (`toolbar::FileAction::Export`),
/// which asks the file window where and under what name and writes the file beside the frames.
/// What the hand says: why not, where it cannot be done now.
fn belt_export(app: &mut SolveApp, extension: &'static str) -> String {
    use solidcraft_ui_egui::toolbar::FileAction;
    let action = FileAction::Export(extension);
    if action.enabled(app) {
        action.run(app);
        return String::new();
    }
    let busy = app.file_picker_busy() || app.file_load_holds();
    solidcraft_ui_text::tr(if busy { "vr.files_busy" } else { "vr.files_nothing" }).to_string()
}

/// File › Picture: the picture files in `folders` are listed in place of File's items, the group
/// staying open; none, the hand says so. Read here, once for each Picture taken, never every
/// frame.
fn belt_list_pictures(belt: &mut belt::Belt, folders: &[std::path::PathBuf]) -> String {
    let files = belt::picture_files(folders, belt::MAX_ITEMS);
    if files.is_empty() {
        belt.files = None;
        return solidcraft_ui_text::tr("vr.belt_no_pictures").to_string();
    }
    belt.files = Some(files);
    belt.pictures = true;
    String::new()
}

/// Place the picture `file` File › Picture listed in the design as a reference picture
/// (`vr_pictures::place`: SolidCraft's Canvas), where `picture::place` puts it: behind the
/// model as seen along `from`, the way from the model's middle to the head in the model's own
/// directions. What the hand says.
fn belt_place_picture(app: &mut SolveApp, file: &belt::DesignFile, from: Option<[f64; 3]>) -> String {
    use solidcraft_ui_text::format;
    let at = solidcraft_vr::picture::place(view_box(app), from);
    let place = solidcraft_ui_egui::vr_pictures::Place { plane: at.plane, offset: at.offset, at: at.at, width: at.width, flip: at.flip };
    match solidcraft_ui_egui::vr_pictures::place(app, &file.path, &file.name, place) {
        Ok(()) => {
            // The reference view opens on it: the picture with the model's outline flat on it.
            app.services.vr_reference.open = true;
            app.services.vr_reference.newest = true;
            format("vr.belt_picture_placed", &[("name", &file.name)])
        }
        Err(why) => format("vr.belt_picture_failed", &[("name", &file.name), ("why", &why)]),
    }
}

/// The design the belt's Open chose in the file window is being opened (`vr_files::open_design`:
/// as the desktop's Open, read and rebuilt beside the frames, in a tab of its own unless the
/// design shown is an empty one): the hand that took Open says how it goes
/// ([`belt::opening_news`]). That hand and what it says now, once, on the frame after the choice.
fn belt_opened(app: &SolveApp, belt: &mut belt::Belt) -> Option<(usize, String)> {
    let (path, reply) = solidcraft_ui_egui::vr_files::take_opened(app)?;
    let hand = belt.asked_files.map_or(grab_sphere::HAND, |(_, hand)| hand);
    let name = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
    let said = solidcraft_ui_text::format("vr.belt_opening", &[("name", &name)]);
    belt.opening = Some(belt::Opening { hand, name, path, reply });
    Some((hand, said))
}

/// Why the belt's `act` is refused in the headset, where it would only ask something on the
/// desktop's screen and nothing would seem to happen: Save while parts are moved and not captured
/// (`moved`: it would ask whether to capture their positions). The catalogue entry the sign at the
/// controller says; `None` where it can be done.
fn belt_refusal(act: belt::Act, moved: bool) -> Option<&'static str> {
    match act {
        // Save with no file yet saves under an automatic name (`belt_do`).
        belt::Act::Save | belt::Act::SaveAs if moved => Some("vr.belt_save_moved"),
        // Close with changes asks in the headset (`SaveQuestion`).
        _ => None,
    }
}

/// Do the belt's item `act` ([`belt_act`]), or say why it is refused ([`belt_refusal`]). What was
/// done, in the user's language, for the sign at the controller.
fn belt_do(app: &mut SolveApp, act: belt::Act, state: &belt::State, put_back: &mut bool) -> String {
    use solidcraft_ui_text::tr;
    let moved = solidcraft_ui_egui::browser::needs_capture(app, solidcraft_ui_egui::browser::SAVE);
    if let Some(why) = belt_refusal(act, moved) {
        return tr(why).to_string();
    }
    match act {
        belt::Act::Switch(i) => {
            solidcraft_ui_egui::documents::switch(app, i);
            String::new()
        }
        belt::Act::NewDesign => {
            solidcraft_ui_egui::documents::new_tab(app);
            String::new()
        }
        // A design with no file yet: saved into the designs folder under its own name, or the
        // first free numbered one (`unused_design_name`); the frame says when it has landed.
        belt::Act::Save if app.session.path.is_none() => {
            let name = unused_design_name(&app.session.save_as_name());
            solidcraft_ui_egui::vr_files::save_quick(app, &name);
            solidcraft_ui_text::format("vr.save_saving", &[("name", &name)])
        }
        belt::Act::Save => {
            solidcraft_ui_egui::toolbar::save(app);
            tr("vr.belt_saving").to_string()
        }
        belt::Act::Close => {
            let active = app.docs.active;
            solidcraft_ui_egui::documents::close(app, active, false);
            String::new()
        }
        belt::Act::Passthrough if !state.passthrough_offered => tr("vr.passthrough_missing").to_string(),
        belt::Act::Passthrough => {
            app.preferences.vr.passthrough = !app.preferences.vr.passthrough;
            tr(if app.preferences.vr.passthrough { "vr.passthrough_on" } else { "vr.passthrough_off" }).to_string()
        }
        belt::Act::PutBack => {
            *put_back = true;
            tr("vr.did_put_back").to_string()
        }
        // Done by `belt_act`, which has the belt.
        belt::Act::Group(_)
        | belt::Act::Open
        | belt::Act::SaveAs
        | belt::Act::Export
        | belt::Act::ExportAs(_)
        | belt::Act::Picture
        | belt::Act::PictureFile(_)
        | belt::Act::Reference => String::new(),
    }
}

/// The right B was held with something selected: it is deleted, whether or not a grip is held. In
/// a sketch what is selected of it goes at once, as the window deletes it
/// (`SketchEdit::delete_selection`, one undo step). Outside one it is the design's own Delete
/// (`delete::delete_selection`, as the Delete key), answered later (`asked`, [`HandDelete`]).
/// What to say at the hand now, and what it feels.
fn delete_selected(
    app: &mut SolveApp,
    sketch_edit: &mut sketch_edit::SketchEdit,
    asked: &mut Option<HandDelete>,
    in_sketch: bool,
) -> (Option<String>, Pulse) {
    if app.session.selection.is_empty() {
        return (None, confirm::NOTHING);
    }
    if in_sketch {
        return match sketch_edit.delete_selection(app) {
            Ok(said) => (Some(said), confirm::DID),
            Err(why) => (Some(why), confirm::REFUSED),
        };
    }
    let status = app.status.as_ref().map(|(said, ..)| said.clone());
    let (undo, chosen) = (app.session.undo.len(), app.session.selection.len());
    solidcraft_ui_egui::delete::delete_selection(app);
    *asked = Some(HandDelete::Checking { status, undo, chosen });
    (None, Pulse::TICK)
}

/// The section plane at the tip of hand `i`'s controller, in the room, while it is tracked.
fn held_plane(hands: &[HandInput; 2], i: usize) -> Option<(Plane, [f64; 3])> {
    hands.get(i)?.aim.as_ref().and_then(Plane::ahead)
}

/// The room direction `room` (a unit vector) in the model's space, as `transform` turns it:
/// the light comes from there, so faces toward the head are lit whichever way the model is held.
fn model_direction(transform: &Transform, room: [f64; 3]) -> [f32; 3] {
    let dot = |a: [f64; 3]| a[0] * room[0] + a[1] * room[1] + a[2] * room[2];
    transform.axes.map(|axis| dot(axis) as f32)
}

/// The box the standard views turn the model about (model units): its shown bodies' (no origin
/// planes, hidden bodies or sketches), else, with no body shown, the model's ([`model_box`]).
fn view_box(app: &SolveApp) -> Option<[[f64; 3]; 2]> {
    let bodies = solidcraft_ui_egui::viewport::shown_bodies_bounds(app);
    if bodies.is_empty() {
        return model_box(app);
    }
    Some([[bodies.min.x, bodies.min.y, bodies.min.z], [bodies.max.x, bodies.max.y, bodies.max.z]])
}

/// The model's box (least and greatest corner, model units), or `None` for an empty design.
fn model_box(app: &SolveApp) -> Option<[[f64; 3]; 2]> {
    let model = solidcraft_ui_egui::viewport::model_bounds(app);
    (!model.is_empty()).then_some([[model.min.x, model.min.y, model.min.z], [model.max.x, model.max.y, model.max.z]])
}

/// Where the model first appears: in front of the head, upright, the side the window's camera
/// shows toward the user, `bounds` (the model's box, model units) across; `place` how far in
/// front, how big and how far below the eyes (metres, the settings'). An empty design is placed
/// too, its origin where the middle would be, at its real size (`room::first_transform_at`): left
/// unplaced, the first shape drawn in it placed it then, fitted to that shape, and the model
/// jumped and changed size under the user's hand. `None` while the head is not where a pose can
/// be.
fn first_placement(source: &Source, eyes: &[Eye; 2], bounds: Option<[[f64; 3]; 2]>, place: [f64; 3]) -> Option<Transform> {
    let [left, right] = eyes;
    let position = [0, 1, 2].map(|k| (left.pose.position[k] + right.pose.position[k]) * 0.5);
    let head = Pose { position, orientation: left.pose.orientation };
    let up = source.camera.up_dir();
    let back = source.camera.back();
    room::first_transform_at(bounds, [up.x, up.y, up.z], [back.x, back.y, back.z], &head, place)
}

/// What a frame shows in the headset.
struct Scene<'a> {
    /// This frame's design view, if one was drawn.
    source: Option<&'a Source>,
    /// Where the model is in the room, once placed.
    transform: Option<&'a Transform>,
    hands: &'a [HandInput; 2],
    /// Each hand's grip and trigger held, left first.
    held: [[bool; 2]; 2],
    /// The floor's height in the room, where the runtime knows it: a grid is drawn there.
    floor: Option<f64>,
    /// How far each controller's ray goes before it stops on the model (metres), left first.
    reach: [Option<f64>; 2],
    /// How far a ray reaches that stops on nothing (metres).
    ray_length: f64,
    /// The signs ([`boards`]).
    boards: [Option<Board>; BOARDS],
    /// The middle of the eyes in the room, while the head is tracked.
    head: Option<[f64; 3]>,
    /// The real room shows where nothing is drawn: no backdrop, no floor.
    passthrough: bool,
    /// The section plane in the hand (model units), which cuts the model with the design's own
    /// planes, and the place among those of the one it moves (none: it is one more).
    cut: Option<Plane>,
    cut_slot: Option<usize>,
    /// Where the plane in the hand is in the room, with the hand's right, for its rectangle.
    outline: Option<(Plane, [f64; 3])>,
    /// The design's section planes on show, in the room, for their rectangles.
    section_marks: Vec<Plane>,
    /// The controllers' own models, where the VR software hands them out.
    controllers: Vec<controllers::Draw>,
    /// The assets of the models the VR software handed out (drawn this frame or not): their
    /// uploads are kept.
    live_models: Vec<[u8; 16]>,
    /// The tool arc's 3D icons on its cards ([`arc_models`]), and their colours.
    icons: Vec<arc_icons::Draw>,
    icon_colours: arc_icons::Colours,
    /// The VR accent ([`vr_accent`]): the bubbles' highlights.
    accent: solidcraft_theme::TabAccent,
    /// The window's context: the signs are painted in its fonts.
    ctx: &'a egui::Context,
    /// The language the fonts are for.
    language: &'a str,
    /// The window's fonts' fingerprint ([`sign::fonts_fingerprint`]) and the theme's generation
    /// ([`sign::ThemeWatch`]): a sign painted in others is painted again.
    fonts: u64,
    theme: u64,
    /// The Browser's window, drawn ([`panel::Panel`]).
    picture: Option<&'a wgpu::TextureView>,
    /// The Options window, drawn ([`options::Options`]): the picture of the [`OPTIONS`] board.
    options: Option<&'a wgpu::TextureView>,
    /// The floor grid's strength, the horizon's glow and the grid's reach (metres).
    world: [f32; 3],
    /// The running tool's preview in the room (metres), segment by segment: where its next
    /// click draws (`vr_point::preview`).
    preview: &'a [[[f64; 3]; 2]],
    /// How far that preview is tinted toward the theme's error colour (0 to 1): a trim that
    /// deletes (`SketchDraw::preview_tint`).
    preview_delete: f32,
    /// The dots on the corner the ray is on and on the selected corners (`select`).
    corners: Vec<marks::Vertex>,
    /// While the tool arc is open, the hand holding it and where it points on it
    /// (`ToolArc::pointer`): that hand's ray is drawn bent to there, with a dot.
    arc_pointer: Option<(usize, [f64; 3])>,
    /// While the Browser menu is open, the left hand's aim and where it points on the menu
    /// (`browser_menu::BrowserMenu::pointer`): a ray bent to there, with a dot, as the tool arc's.
    menu_pointer: Option<(Pose, [f64; 3])>,
    /// The tool arc's workings drawn as lines, while they are shown (`arc_workings`).
    arc_workings: Vec<marks::Vertex>,
    /// The running tool's handles on the model (`handles`): drawn in the room's depth, and again
    /// dimmed where something hides them, so they are always found.
    handles: Vec<marks::Vertex>,
    /// The open sketch's dimensions, what the grab sphere is on of it and the Dimension tool's
    /// picks (`sketch_edit`): drawn as the handles are, and again dimmed where something hides
    /// them.
    sketch: Vec<marks::Vertex>,
    /// The design Origin as the corner widget (`origin_widget`): its lines (with the sign of the
    /// hold that edits a face's feature), and its see-through fills.
    origin: Vec<marks::Vertex>,
    origin_fills: Vec<marks::Vertex>,
    /// The little headset that shows the "pull the headset off" gesture's area (`pull_off`,
    /// `headset_mini`), while it shows: its solid triangles first (`mini_solid` vertices of
    /// them), then its see-through ones, drawn in front of everything but the lasers.
    mini: Vec<marks::Vertex>,
    mini_solid: usize,
    /// Each hand's cursor ring (left first): where it stands, which way it lies and whether it is
    /// solid (`Cursor`).
    cursors: [Cursor; 2],
    /// A sketch is open: the lasers are its green ([`LASER_SKETCH_G`]).
    sketch_laser: bool,
    /// What the point being drawn is held by, as lines (the room): from each point it is lined
    /// up with to where it is, and along what an inference took it from (`laser_tip::guides`).
    snap_guides: Vec<[[f64; 3]; 2]>,
    /// The tool in hand in a sketch: its figure stands at the right laser's end in place of the
    /// cursor's ring (`laser_tip`).
    tool_tip: Option<&'static str>,
    /// How much of that figure shows (0 to 1, `laser_tip::fade`), and the dashes near the
    /// laser's end: the tools of the kind in hand, or the favourites (`laser_tip::dash_plan`).
    tip_shows: f64,
    tool_dashes: Option<laser_tip::Dashes>,
    /// Where the point being drawn or dragged is snapped (the room), whether onto a point (a
    /// small white square) or a place on a line (a small white dot), and whether it is the
    /// drawing's: the tool's figure then stands there too, the mark in its middle
    /// (`laser_tip::snap`).
    /// The Select tool's reach on the open sketch: where its laser meets the sketch's plane, the
    /// plane's normal toward the head, and how far round it it picks (the room, metres).
    select_ring: Option<([f64; 3], [f64; 3], f64)>,
    snap_mark: Option<([f64; 3], bool, bool)>,
    /// How opaque each hand's controller shell is (`Vr::shells`).
    shells: [f32; 2],
    /// Both controllers' tint by mode (`Vr::tint`).
    tint: ([f32; 3], f32),
    /// How opaque both controllers' buttons, trigger, grip and stick are (the setting).
    buttons: f32,
    /// The grab sphere, while the right hand is tracked (`grab_sphere`).
    sphere: Option<grab_sphere::Look>,
    /// The tool arc's cards the model is blurred round (`arc_blur`): none while the arc is not
    /// shown, the blur is off (Preferences › XR › VR › Tool arc) or the model is clear of it.
    arc_band: Vec<tool_arc::Card>,
    /// How strongly that blur shows (0 to 1, eased in time: `Vr::arc_fade`).
    arc_fade: f32,
    /// How that blur is made (Options › Tool arc's blur method, `arc_blur::Method`).
    blur_method: arc_blur::Method,
    /// The live switches of the drawing this frame (`switches`).
    switches: switches::Switches,
    /// A narrower field of view simulated (Options › XR › VR › Display): its angles across and up
    /// and down (degrees; `None` up and down: no limit there). Each eye's picture is then drawn
    /// only within it ([`fov_window`]); `None`: the whole picture, as always.
    narrow_fov: Option<(f64, Option<f64>)>,
}

/// An eye's backdrop and the model over it, and the controllers' marks. The model's picture is
/// in the window's format, where colours may be stored as the screen shows them; the runtime's
/// pictures take linear light.
const SHADER: &str = r#"
struct U {
    // The backdrop's top colour (rgb); w: the tool arc's soft silhouette (`arc_blur::SOFT_FLOOR`):
    // the blurred model's coverage its strength is divided by at least, 0 where it is off.
    top: vec4<f32>,
    bottom: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    back: vec4<f32>,
    // The tangents of the eye's field of view: left, right, up, down.
    tangents: vec4<f32>,
    // x: the model's colours are stored as the screen shows them (1) or as linear light (0).
    // y: there is a model picture (1) or only the backdrop (0).
    // z: the floor's height is known (1): the floor is drawn.
    // w: the real room shows where nothing is drawn (1): no backdrop, no floor.
    flags: vec4<f32>,
    // The eye in the room (xyz) and the floor's height (w).
    eye: vec4<f32>,
    // x: how strongly the floor's grid shows (0 to 1), y: how much brighter the sky is at the
    // horizon (0 to 1), z: how far the grid reaches before it has faded to a third (metres);
    // w: the model's depth picture runs reversed (1: 1 near, 0 far; `fs_eye_depth`).
    look: vec4<f32>,
    // The tool arc's band, where the model is blurred (`arc_blur`): the map from the picture
    // (0 to 1 across and down) into the blur's pictures, place × xy + zw; all 0 while there is
    // none (nothing maps inside them).
    band: vec4<f32>,
};
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var<uniform> u: U;
// The model blurred round the tool arc, and how much of it to take (`arc_blur`).
@group(0) @binding(5) var band_blurred: texture_2d<f32>;
@group(0) @binding(6) var band_cover: texture_2d<f32>;
// The room's view for the floor's grid (the marks' matrix).
struct FM { view_proj: mat4x4<f32> };
@group(0) @binding(4) var<uniform> fm: FM;

struct O { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs(@builtin(vertex_index) i: u32) -> O {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var o: O;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((max(c, vec3<f32>(0.0)) + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

// The floor under the user, fixed in the room: its ground, darker toward the feet and fading
// with the distance, over `background` (a colour as the screen shows it) where `ray` looks down
// at it. Its grid is drawn after the model ([`fs_floor`]), so a model below the floor shows it.
fn on_floor(background: vec3<f32>, ray: vec3<f32>) -> vec3<f32> {
    let height = u.eye.y - u.eye.w;
    let down = min(ray.y, -1e-4);
    let distance = height / -down;
    let seen = select(0.0, 1.0, ray.y < -1e-3 && height > 0.0 && u.flags.z > 0.5);
    let fade = exp(-distance / max(u.look.z, 0.5)) * seen;
    return mix(background, u.bottom.rgb * 0.75, 0.6 * fade);
}

// The ray of the eye through this pixel, in the room.
fn eye_ray(uv: vec2<f32>) -> vec3<f32> {
    let tx = mix(u.tangents.x, u.tangents.y, uv.x);
    let ty = mix(u.tangents.z, u.tangents.w, uv.y);
    return normalize(u.right.xyz * tx + u.up.xyz * ty - u.back.xyz);
}

struct F { @location(0) colour: vec4<f32>, @builtin(frag_depth) depth: f32 };

// The floor's grid of half-metre squares (every metre stronger), fading with the distance, at
// the floor's depth: over whatever is below the floor (a model too), under what is above it.
// In the theme's own colour, lighter than the ground.
@fragment
fn fs_floor(i: O) -> F {
    let ray = eye_ray(i.uv);
    let height = u.eye.y - u.eye.w;
    let distance = height / -min(ray.y, -1e-4);
    let p = u.eye.xyz + ray * distance;
    let at = p.xz / 0.5;
    // Lines about one and a half pixels wide (worked out before anything is discarded: a
    // derivative needs every pixel around it).
    let width = max(fwidth(at), vec2<f32>(1e-4)) * 1.5;
    if (!(ray.y < -1e-3 && height > 0.0 && u.flags.z > 0.5 && u.flags.w < 0.5)) {
        discard;
    }
    let cell = abs(fract(at - 0.5) - 0.5) / width;
    let line = 1.0 - min(min(cell.x, cell.y), 1.0);
    let metre = abs(fract(at * 0.5 - 0.5) - 0.5) / (width * 0.5);
    let major = 1.0 - min(min(metre.x, metre.y), 1.0);
    let fade = exp(-distance / max(u.look.z, 0.5));
    let a = clamp(max(line * 0.75, major) * u.look.x * fade, 0.0, 1.0);
    if (a < 0.01) {
        discard;
    }
    let ink = to_linear(mix(u.top.rgb, vec3<f32>(1.0), 0.3));
    var o: F;
    o.colour = vec4<f32>(ink * a, a);
    let clip = fm.view_proj * vec4<f32>(p, 1.0);
    o.depth = clamp(clip.z / clip.w, 0.0, 1.0);
    return o;
}

// The room's backdrop, fixed in the room (the view's background colours from below to above),
// the floor, and the model's picture (colours times alpha) over them; within the tool arc's band
// the model's picture mixed toward the blurred one (colours times alpha too, so the backdrop and
// the real room behind stay sharp) as far as the band's coverage says.
@fragment
fn fs_eye(i: O) -> @location(0) vec4<f32> {
    return eye_colour(i);
}

// The model's depth (`fs_eye_depth`), one sample a pixel or several (the first sample read), as
// the window's renderer drew it with the room's projection.
@group(0) @binding(7) var model_depth: texture_depth_2d;
@group(0) @binding(8) var model_depth_ms: texture_depth_multisampled_2d;

struct ED { @location(0) colour: vec4<f32>, @builtin(frag_depth) depth: f32 };

// The model's depth `z` as the room's depth buffer takes it (0 near, 1 far): turned round where
// the model's runs reversed (look.w).
fn room_depth(z: f32) -> f32 {
    return clamp(select(z, 1.0 - z, u.look.w > 0.5), 0.0, 1.0);
}

// `fs_eye`, and the model's depth written where it is, so what is drawn after it in the room is
// hidden by the model (the far depth where nothing of it was drawn).
@fragment
fn fs_eye_depth(i: O) -> ED {
    let dims = vec2<f32>(textureDimensions(model_depth));
    let at = vec2<i32>(clamp(floor(i.uv * dims), vec2<f32>(0.0), dims - 1.0));
    var o: ED;
    o.colour = eye_colour(i);
    o.depth = room_depth(textureLoad(model_depth, at, 0));
    return o;
}

@fragment
fn fs_eye_depth_ms(i: O) -> ED {
    let dims = vec2<f32>(textureDimensions(model_depth_ms));
    let at = vec2<i32>(clamp(floor(i.uv * dims), vec2<f32>(0.0), dims - 1.0));
    var o: ED;
    o.colour = eye_colour(i);
    o.depth = room_depth(textureLoad(model_depth_ms, at, 0));
    return o;
}

fn eye_colour(i: O) -> vec4<f32> {
    let tx = mix(u.tangents.x, u.tangents.y, i.uv.x);
    let ty = mix(u.tangents.z, u.tangents.w, i.uv.y);
    let ray = normalize(u.right.xyz * tx + u.up.xyz * ty - u.back.xyz);
    // The sky lighter toward the horizon (as the open air is), the floor in the theme's colours.
    let sky = mix(u.bottom.rgb, u.top.rgb, smoothstep(-0.6, 0.6, ray.y));
    let glow = exp(-abs(ray.y) * 4.0) * select(1.0, 0.0, ray.y < 0.0) * u.look.y;
    let lifted = mix(sky, mix(u.top.rgb, vec3<f32>(1.0), 0.45), glow);
    let background = on_floor(lifted, ray);
    var model = vec4<f32>(0.0);
    if (u.flags.y > 0.5) {
        model = textureSampleLevel(src, smp, i.uv, 0.0);
        let t = i.uv * u.band.xy + u.band.zw;
        if (all(t > vec2<f32>(0.0)) && all(t < vec2<f32>(1.0))) {
            let c = textureSampleLevel(band_cover, smp, t, 0.0).r;
            if (c > 0.0) {
                let blurred = textureSampleLevel(band_blurred, smp, t, 0.0);
                // With the soft silhouette (top.w) the strength was weighed by the model's coverage
                // before the blur, as the blurred model's own coverage was: divided by it, it is the
                // nearby model's past the outline and into a hole, and the blurred model (colours
                // times alpha) fades out over what is behind it there.
                var m = c;
                if (u.top.w > 0.0) {
                    m = clamp(c / max(blurred.a, u.top.w), 0.0, 1.0);
                }
                model = mix(model, blurred, m);
            }
        }
    }
    // The real room around the model: the model alone, its alpha letting the room through.
    if (u.flags.w > 0.5) {
        if (u.flags.x > 0.5) {
            let a = max(model.a, 1e-4);
            return vec4<f32>(to_linear(model.rgb / a) * model.a, model.a);
        }
        return model;
    }
    if (u.flags.x > 0.5) {
        return vec4<f32>(to_linear(model.rgb + background * (1.0 - model.a)), 1.0);
    }
    return vec4<f32>(model.rgb + to_linear(background) * (1.0 - model.a), 1.0);
}

// The controllers' marks: triangles in the room, seen by this eye.
struct M { view_proj: mat4x4<f32> };
@group(0) @binding(0) var<uniform> m: M;

struct P { @builtin(position) pos: vec4<f32>, @location(0) colour: vec4<f32> };

@vertex
fn vs_mark(@location(0) at: vec3<f32>, @location(1) colour: vec4<f32>) -> P {
    var o: P;
    o.pos = m.view_proj * vec4<f32>(at, 1.0);
    o.colour = colour;
    return o;
}

@fragment
fn fs_mark(i: P) -> @location(0) vec4<f32> {
    // Premultiplied: a mark of alpha 1 covers what is behind, a see-through one blends.
    return vec4<f32>(i.colour.rgb * i.colour.a, i.colour.a);
}

// The lasers and what is at their ends, drawn last over everything as a mouse's pointer is: at
// the nearest depth there is but the controllers' stamp (`vs_ctrl_stamp`), which alone is nearer.
@vertex
fn vs_mark_over(@location(0) at: vec3<f32>, @location(1) colour: vec4<f32>) -> P {
    var o: P;
    o.pos = m.view_proj * vec4<f32>(at, 1.0);
    o.pos.z = o.pos.w * 0.000001;
    o.colour = colour;
    return o;
}

// The little headset (`headset_mini`), drawn after everything but the lasers: in front of all
// that, its depth squeezed into the nearest hundredth of the range, where its own parts still
// hide one another as they stand.
@vertex
fn vs_mark_near(@location(0) at: vec3<f32>, @location(1) colour: vec4<f32>) -> P {
    var o: P;
    o.pos = m.view_proj * vec4<f32>(at, 1.0);
    o.pos.z = o.pos.z * 0.01;
    o.colour = colour;
    return o;
}

// The same lasers, lighter where the model is in front of them: each fragment's own distance
// from the eye against the model's depth picture (`model_depth`, as the window's renderer drew
// it with the room's projection) at its place in the eye's picture.
struct LO {
    // xy: the size of the eye's picture as drawn (pixels); z: the model's depth runs reversed
    // (1: 1 near, 0 far); w: how far toward white a hidden laser goes (0 to 1).
    v: vec4<f32>,
};
@group(0) @binding(9) var<uniform> lo: LO;

struct PM {
    @builtin(position) pos: vec4<f32>,
    @location(0) colour: vec4<f32>,
    // The fragment's own depth and distance (clip z and w), before it is put nearest.
    @location(1) depth: vec2<f32>,
};

@vertex
fn vs_mark_over_model(@location(0) at: vec3<f32>, @location(1) colour: vec4<f32>) -> PM {
    var o: PM;
    o.pos = m.view_proj * vec4<f32>(at, 1.0);
    o.depth = o.pos.zw;
    o.pos.z = o.pos.w * 0.000001;
    o.colour = colour;
    return o;
}

// The mark's colour where the model's depth there is `model`: lighter where the model is nearer
// the eye by more than a few millimetres (a laser ending on a face is not inside it). One minus
// the depth goes as one over the distance (the far plane is far beyond anything pointed at), so
// the model's distance is the mark's own times the ratio of the two.
fn over_model(i: PM, model: f32) -> vec4<f32> {
    let there = clamp(select(model, 1.0 - model, lo.v.z > 0.5), 0.0, 1.0);
    let away = max(i.depth.y, 1e-6);
    let own = clamp(i.depth.x / away, 0.0, 1.0);
    let model_away = away * (1.0 - own) / max(1.0 - there, 1e-9);
    let hidden = there < 1.0 && away - model_away > 0.004;
    let lighter = mix(i.colour.rgb, vec3<f32>(1.0), clamp(lo.v.w, 0.0, 1.0));
    let rgb = select(i.colour.rgb, lighter, hidden);
    return vec4<f32>(rgb * i.colour.a, i.colour.a);
}

@fragment
fn fs_mark_over_model(i: PM) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(model_depth));
    let at = vec2<i32>(clamp(floor(i.pos.xy / max(lo.v.xy, vec2<f32>(1.0)) * dims), vec2<f32>(0.0), dims - 1.0));
    return over_model(i, textureLoad(model_depth, at, 0));
}

@fragment
fn fs_mark_over_model_ms(i: PM) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(model_depth_ms));
    let at = vec2<i32>(clamp(floor(i.pos.xy / max(lo.v.xy, vec2<f32>(1.0)) * dims), vec2<f32>(0.0), dims - 1.0));
    return over_model(i, textureLoad(model_depth_ms, at, 0));
}

// A mark seen through what hides it (a handle on the model behind the model): dimmed, blended.
@fragment
fn fs_mark_through(i: P) -> @location(0) vec4<f32> {
    return vec4<f32>(i.colour.rgb * 0.3, 0.3);
}

// The signs: a board in the room with the picture egui painted on it (colours as the screen
// shows them, times alpha), over everything else.
@group(0) @binding(3) var sign_src: texture_2d<f32>;

struct S { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs_sign(@location(0) at: vec3<f32>, @location(1) uv: vec2<f32>) -> S {
    var o: S;
    o.pos = m.view_proj * vec4<f32>(at, 1.0);
    o.uv = uv;
    return o;
}

@fragment
fn fs_sign(i: S) -> @location(0) vec4<f32> {
    let c = textureSampleLevel(sign_src, smp, i.uv, 0.0);
    // Around a board's rounded corners: nothing, not even depth (what is behind shows).
    if c.a < 0.02 {
        discard;
    }
    let a = max(c.a, 1e-4);
    return vec4<f32>(to_linear(c.rgb / a) * c.a, c.a);
}

// The controllers' own models: each mesh placed in the room (`world`), its picture (sRGB, read as
// linear light) times its colour and its part's paint, lit from above, with its part's glow added
// (a pressed button). A part whose paint is not opaque (the body while the hand holds the model)
// is drawn after the rest as glass: seen through face-on, more solid where it is seen edge-on.
struct C {
    world: mat4x4<f32>,
    colour: vec4<f32>,
    // Where the head is; its w, how opaque the mesh is where the model hides it.
    head: vec4<f32>,
    paint: array<vec4<f32>, 8>,
    glow: array<vec4<f32>, 8>,
    // How each part moves within the model (a pressed button goes in, the stick leans).
    motion: array<mat4x4<f32>, 8>,
};
@group(0) @binding(4) var<uniform> mesh: C;

struct CO {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) at: vec3<f32>,
    @location(3) @interpolate(flat) part: u32,
};

@vertex
fn vs_ctrl(@location(0) at: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) part: f32) -> CO {
    var o: CO;
    o.part = u32(clamp(part + 0.5, 0.0, 7.0));
    let placed = mesh.world * mesh.motion[o.part];
    let world = placed * vec4<f32>(at, 1.0);
    o.pos = m.view_proj * world;
    o.normal = (placed * vec4<f32>(normal, 0.0)).xyz;
    o.uv = uv;
    o.at = world.xyz;
    return o;
}

// The fragment's colour (linear) and how opaque it is.
fn ctrl_colour(i: CO) -> vec4<f32> {
    let paint = mesh.paint[i.part];
    let base = textureSampleLevel(sign_src, smp, i.uv, 0.0) * mesh.colour;
    let n = normalize(i.normal + vec3<f32>(0.0, 1e-6, 0.0));
    let light = 0.45 + 0.55 * abs(dot(n, normalize(vec3<f32>(0.3, 1.0, 0.4))));
    let rgb = base.rgb * paint.rgb * light + mesh.glow[i.part].rgb;
    let toward = normalize(mesh.head.xyz - i.at + vec3<f32>(0.0, 1e-6, 0.0));
    let rim = pow(1.0 - abs(dot(n, toward)), 2.0);
    return vec4<f32>(rgb, clamp(paint.a + (1.0 - paint.a) * rim * 0.9, 0.0, 1.0));
}

@fragment
fn fs_ctrl(i: CO) -> @location(0) vec4<f32> {
    if mesh.paint[i.part].a < 0.999 {
        discard;
    }
    return vec4<f32>(ctrl_colour(i).rgb, 1.0);
}

@fragment
fn fs_ctrl_shell(i: CO) -> @location(0) vec4<f32> {
    if mesh.paint[i.part].a >= 0.999 {
        discard;
    }
    let c = ctrl_colour(i);
    return vec4<f32>(c.rgb * c.a, c.a);
}

// A controller where the model hides it: faint over the model, only its faces turned toward the
// head (one layer, with no depth to sort them by).
@fragment
fn fs_ctrl_through(i: CO) -> @location(0) vec4<f32> {
    let n = normalize(i.normal + vec3<f32>(0.0, 1e-6, 0.0));
    let toward = normalize(mesh.head.xyz - i.at + vec3<f32>(0.0, 1e-6, 0.0));
    if dot(n, toward) < 0.0 {
        discard;
    }
    let c = ctrl_colour(i);
    let a = c.a * clamp(mesh.head.w, 0.0, 1.0);
    return vec4<f32>(c.rgb * a, a);
}

// A controller's shape alone at the nearest depth there is (no colour is written): the lasers
// drawn over everything after it (`vs_mark_over`) are not drawn on a controller.
@vertex
fn vs_ctrl_stamp(@location(0) at: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) part: f32) -> CO {
    var o: CO;
    o.part = u32(clamp(part + 0.5, 0.0, 7.0));
    let placed = mesh.world * mesh.motion[o.part];
    let world = placed * vec4<f32>(at, 1.0);
    o.pos = m.view_proj * world;
    o.pos.z = 0.0;
    o.normal = (placed * vec4<f32>(normal, 0.0)).xyz;
    o.uv = uv;
    o.at = world.xyz;
    return o;
}

@fragment
fn fs_ctrl_stamp(i: CO) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
"#;

/// The eye uniform's size in bytes: ten `vec4<f32>`.
const UNIFORM_SIZE: u64 = 10 * 16;

/// The marks' uniform: one `mat4x4<f32>`.
const MARK_UNIFORM_SIZE: u64 = 64;

/// The uniform of the lasers that are lighter behind the model (`fs_mark_over_model`): one
/// `vec4<f32>`.
const OVER_UNIFORM_SIZE: u64 = 16;

/// A mark vertex: its place (3 × f32), then its colour (4 × f32).
const MARK_VERTEX: u64 = 28;

/// The most mark vertices drawn: the controllers', the section planes' rectangles (the one in
/// the hand and the design's) and a running tool's preview (twelve a segment, [`marks::line`]).
const MARK_VERTICES: usize = marks::MAX_VERTICES
    + 2 * marks::BENT_VERTICES
    + arc_workings::VERTICES
    + section::OUTLINE_VERTICES * (1 + MAX_SECTION_PLANES)
    + PREVIEW_SEGMENTS * 12
    + select::MARK_VERTICES
    + solidcraft_vr::handles::MAX_VERTICES
    + sketch_edit::MARK_VERTICES
    + origin_widget::MAX_LINES
    + origin_widget::MAX_FILLS
    + 2 * CURSOR_RING_VERTICES
    + laser_tip::MAX_VERTICES
    + laser_tip::DASH_VERTICES
    + laser_tip::SNAP_VERTICES
    + laser_tip::REACH_VERTICES
    + laser_tip::GUIDE_VERTICES
    + solidcraft_vr::headset_mini::MAX_VERTICES;

/// The Origin widget's selected plane stops the right laser where it is this much nearer
/// (metres) than what the laser stops on in the design: on the plane's own square the two are as
/// far, and the square keeps the laser.
const PLANE_STOP_NEARER: f64 = 0.001;

/// A running tool's preview in the room: half its width, and how far toward the head it is lifted
/// off the sketch (metres).
const PREVIEW_HALF_WIDTH: f64 = 0.0012;
const PREVIEW_LIFT: f64 = 0.002;

/// A sign vertex: its place (3 × f32), then where it is on the sign's picture (2 × f32).
const SIGN_VERTEX: u64 = 20;

/// The vertices of one sign: two triangles.
const SIGN_VERTICES: u64 = 6 * MAX_STRIPS as u64;

/// The most strips a board bent round the belt's curve is drawn in.
const MAX_STRIPS: usize = 16;

/// The most signs drawn: [`BOARDS`].
const SIGNS: usize = BOARDS;

/// A sign painted for one hand, and what it was painted for.
struct Sign {
    /// The text, the language, the fonts' fingerprint and the theme's generation it was painted
    /// in, the board's, the text's and the accent's colours, and what it looks like.
    key: (String, String, u64, u64, [egui::Color32; 3], sign::Look),
    /// The marks' uniform, the sampler and the picture.
    bind: wgpu::BindGroup,
}

/// What draws the session's pictures on the window's device.
struct Gpu {
    /// The model's picture over the backdrop: without its depth, and writing it from a depth
    /// picture of one sample a pixel or several (with their bind group layouts beside [`Gpu::layout`]).
    eye: wgpu::RenderPipeline,
    eye_depth: wgpu::RenderPipeline,
    eye_depth_ms: wgpu::RenderPipeline,
    layout_depth: wgpu::BindGroupLayout,
    layout_depth_ms: wgpu::BindGroupLayout,
    /// This frame's waits for the eyes' pictures (`Session::eye_picture`: the runtime hands one
    /// out once the compositor is done with it), part of the eyes' drawing time.
    picture_wait: std::time::Duration,
    /// Each eye's window last frame while a narrower field of view is simulated (`Scene::narrow_fov`,
    /// [`fov_window`]): x, y, width, height in its picture.
    fov_windows: [Option<[u32; 4]>; 2],
    controllers: controllers::Controllers,
    /// The tool arc's 3D icons (`arc_icons`).
    icons: arc_icons::IconGpu,
    /// The depth buffer of the controllers, rays and signs, and its size.
    depth: Option<(wgpu::TextureView, [u32; 2])>,
    marks: wgpu::RenderPipeline,
    /// The Origin widget's lines and its fills (`origin_widget`): marks with a depth bias, the
    /// fills writing no depth.
    marks_widget_lines: wgpu::RenderPipeline,
    marks_widget_fills: wgpu::RenderPipeline,
    /// Marks where something nearer hides them, dimmed and blended over it (the handles on the
    /// model, which are always to be found): tested the other way round, writing no depth.
    marks_through: wgpu::RenderPipeline,
    /// The lasers and what is at their ends drawn last, over everything but the controllers
    /// (`switches::LASER_OVER`): at the nearest depth, behind only the controllers' stamp.
    marks_over: wgpu::RenderPipeline,
    /// The little headset (`headset_mini`), in front of everything but the lasers: its solid
    /// triangles writing depth (squeezed nearest, `vs_mark_near`), then its see-through ones.
    marks_near: wgpu::RenderPipeline,
    marks_near_glass: wgpu::RenderPipeline,
    /// The same, lighter where the model is in front of them (`fs_mark_over_model`,
    /// `laser_tip::LASER_HIDDEN_LIGHTER`): what they bind and their pipeline, for a model's depth
    /// picture of one sample a pixel, then of several; and their uniform.
    marks_over_model: [(wgpu::BindGroupLayout, wgpu::RenderPipeline); 2],
    over_uniform: wgpu::Buffer,
    /// The grab sphere (`grab_sphere`).
    sphere: grab_sphere::SphereGpu,
    /// The grab sphere's glass over the sketch's numbers it is in front of (`sphere_veil`).
    veil: sphere_veil::Veil,
    /// The small glass ball at the end of each hand's ray (left first), drawn as the grab sphere
    /// is, in the ray's colour ([`ray_end_looks`]).
    ray_ends: [grab_sphere::SphereGpu; 2],
    /// Signs over everything (what a ray points at, the Browser menu, the tool arc's hovered
    /// name, the joints).
    signs: wgpu::RenderPipeline,
    /// Signs in the room (the belt): hidden behind the model, the controllers and what is nearer.
    signs_in_room: wgpu::RenderPipeline,
    /// The tool arc's flat cards (icons, "+", rings): in the room's depth, hidden behind what is
    /// nearer, but see-through boards that write none.
    signs_arc: wgpu::RenderPipeline,
    /// The model's depth into the depth buffer.
    model_depth: model_depth::ModelDepth,
    /// The model blurred round the tool arc's cards (`arc_blur`).
    blur: arc_blur::Blur,
    /// The floor's grid, depth-tested, and what it reads (the eye's uniform and the room's view).
    floor: wgpu::RenderPipeline,
    floor_bind: wgpu::BindGroup,
    sign_layout: wgpu::BindGroupLayout,
    /// Room for [`SIGNS`] signs.
    sign_vertices: wgpu::Buffer,
    painter: sign::Painter,
    /// Each sign as last painted, in [`boards`]' places: painted again only when what it shows
    /// changes.
    painted: [Option<Sign>; SIGNS],
    layout: wgpu::BindGroupLayout,
    mark_bind: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    mark_uniform: wgpu::Buffer,
    /// Room for [`MARK_VERTICES`].
    mark_vertices: wgpu::Buffer,
    /// A stand-in to bind while there is no model picture.
    blank: wgpu::TextureView,
    /// The model as one eye sees it, drawn into for each eye in turn.
    model: Option<ViewTarget>,
    /// The GPU refused the model's picture: it is asked again after this many more tries.
    model_wait: u32,
    /// The window's format stores colours as the screen shows them (not an sRGB format).
    encoded: bool,
    /// The GPU's time for each frame (`gpu_time`); `None` on a device without timestamp queries.
    timer: Option<gpu_time::GpuTimer>,
}

/// After the GPU refused the model's picture, this many tries go by before it is asked again.
const RETRY_AFTER: u32 = 240;

impl Gpu {
    /// The pipelines for pictures in the session's `format`. Pictures of the model off the
    /// window's thread (thumbnails, file previews) are drawn by the CPU from here on: the runtime
    /// shares the device's queue during a frame, and Vulkan lets only one thread at a time use it.
    fn new(rs: &egui_wgpu::RenderState, format: wgpu::TextureFormat) -> Gpu {
        let device = &rs.device;
        solidcraft_ui_egui::gpu::install_cpu_picture_renderer();
        let module =
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("sc_vr"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let uniform_entry = |binding, visibility, size| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        };
        let eye_entries = [
            texture_entry(0),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            uniform_entry(2, wgpu::ShaderStages::FRAGMENT, UNIFORM_SIZE),
            // The model blurred round the tool arc and its coverage (`arc_blur`).
            texture_entry(5),
            texture_entry(6),
        ];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("sc_vr"), entries: &eye_entries });
        // The same with the model's depth, of one sample a pixel (binding 7) or several (8), which
        // `fs_eye_depth` writes into the depth buffer as it lays the model's picture down.
        let depth_entry = |binding, multisampled| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled,
            },
            count: None,
        };
        let layout_with_depth = |binding, multisampled| {
            let mut entries = eye_entries.to_vec();
            entries.push(depth_entry(binding, multisampled));
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("sc_vr_depth"), entries: &entries })
        };
        let layout_depth = layout_with_depth(7, false);
        let layout_depth_ms = layout_with_depth(8, true);
        let mark_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sc_vr_marks"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX, MARK_UNIFORM_SIZE)],
        });
        let sign_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sc_vr_signs"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX, MARK_UNIFORM_SIZE),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture_entry(3),
            ],
        });
        let signs_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sc_vr_signs"),
            bind_group_layouts: &[Some(&sign_layout)],
            immediate_size: 0,
        });
        let marks_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sc_vr_marks"),
            bind_group_layouts: &[Some(&mark_layout)],
            immediate_size: 0,
        });
        let target = [Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })];
        // The model's picture over the backdrop, the first draw of the eye's one pass: without the
        // model's depth (none drawn, or `DRAW_MODEL_DEPTH` off: the depth stays as cleared), or
        // writing it (`fs_eye_depth`, for a depth picture of one sample or several), so what is
        // drawn after it in the room is hidden by the model.
        let eye_pipeline = |layout: &wgpu::BindGroupLayout, entry: &str, writes_depth: bool| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sc_vr"),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sc_vr_eye"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &target,
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(controllers::depth_state(writes_depth, wgpu::CompareFunction::Always)),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let eye = eye_pipeline(&layout, "fs_eye", false);
        let eye_depth = eye_pipeline(&layout_depth, "fs_eye_depth", true);
        let eye_depth_ms = eye_pipeline(&layout_depth_ms, "fs_eye_depth_ms", true);
        const MARK_ATTRIBUTES: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
        // The Origin widget's layers (`origin_widget`): marks pulled toward the eye by a depth bias
        // (the depth is not reversed: less is nearer), so a model face, a sketch or a plane lying
        // in an origin plane never fights them; its lines write depth, its see-through fills none,
        // so the fills fight neither the lines nor the names on them.
        let widget_pipeline = |label: &'static str, write: bool, bias: wgpu::DepthBiasState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&marks_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_mark"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: MARK_VERTEX,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &MARK_ATTRIBUTES,
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_mark"),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), front_face: wgpu::FrontFace::Ccw, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { bias, ..controllers::depth_state(write, wgpu::CompareFunction::LessEqual) }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let marks_widget_lines = widget_pipeline("sc_vr_origin_lines", true, wgpu::DepthBiasState { constant: -96, slope_scale: -2.0, clamp: 0.0 });
        let marks_widget_fills = widget_pipeline("sc_vr_origin_fills", false, wgpu::DepthBiasState { constant: -64, slope_scale: -1.5, clamp: 0.0 });
        let marks = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sc_vr_marks"),
            layout: Some(&marks_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_mark"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: MARK_VERTEX,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &MARK_ATTRIBUTES,
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_mark"),
                // Blended, for the few see-through marks (alpha below 1); the rest cover.
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            // Each mark is a box wound counter-clockwise from outside. Depth-tested, so a ray goes
            // out of the controller's tip, not across it.
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), front_face: wgpu::FrontFace::Ccw, ..Default::default() },
            depth_stencil: Some(controllers::depth_state(true, wgpu::CompareFunction::LessEqual)),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        // The same marks where what was drawn before is nearer: dimmed over it, no depth written
        // (a handle on the model shows through the model).
        let marks_through = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sc_vr_marks_through"),
            layout: Some(&marks_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_mark"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: MARK_VERTEX,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &MARK_ATTRIBUTES,
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_mark_through"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), front_face: wgpu::FrontFace::Ccw, ..Default::default() },
            depth_stencil: Some(controllers::depth_state(false, wgpu::CompareFunction::Greater)),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        // The lasers over everything: at the nearest depth (`vs_mark_over`), so only where the
        // controllers were stamped nearer still are they not drawn; no depth written.
        let marks_over = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sc_vr_marks_over"),
            layout: Some(&marks_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_mark_over"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: MARK_VERTEX,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &MARK_ATTRIBUTES,
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_mark"),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), front_face: wgpu::FrontFace::Ccw, ..Default::default() },
            depth_stencil: Some(controllers::depth_state(false, wgpu::CompareFunction::Less)),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        // The little headset (`headset_mini`): its depth squeezed in front of everything
        // (`vs_mark_near`). Its solid triangles write depth, so its own parts hide one another;
        // its see-through ones are tested against that and write none.
        let near_pipeline = |label: &'static str, write: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&marks_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_mark_near"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: MARK_VERTEX,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &MARK_ATTRIBUTES,
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_mark"),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), front_face: wgpu::FrontFace::Ccw, ..Default::default() },
                depth_stencil: Some(controllers::depth_state(write, wgpu::CompareFunction::LessEqual)),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let marks_near = near_pipeline("sc_vr_marks_near", true);
        let marks_near_glass = near_pipeline("sc_vr_marks_near_glass", false);
        // The same, lighter where the model is in front of them (`fs_mark_over_model`): they read
        // the model's depth picture, of one sample a pixel (binding 7) or several (8), and where
        // they are in the eye's picture (binding 9).
        let over_model = |binding, multisampled, fragment: &str| {
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("sc_vr_marks_over_model"),
                entries: &[
                    uniform_entry(0, wgpu::ShaderStages::VERTEX, MARK_UNIFORM_SIZE),
                    uniform_entry(9, wgpu::ShaderStages::FRAGMENT, OVER_UNIFORM_SIZE),
                    depth_entry(binding, multisampled),
                ],
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sc_vr_marks_over_model"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sc_vr_marks_over_model"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_mark_over_model"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: MARK_VERTEX,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &MARK_ATTRIBUTES,
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), front_face: wgpu::FrontFace::Ccw, ..Default::default() },
                depth_stencil: Some(controllers::depth_state(false, wgpu::CompareFunction::Less)),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
            (layout, pipeline)
        };
        let marks_over_model = [over_model(7, false, "fs_mark_over_model"), over_model(8, true, "fs_mark_over_model_ms")];
        let over_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sc_vr_marks_over_model"),
            size: OVER_UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        const SIGN_ATTRIBUTES: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2];
        let sign_pipeline = |depth_stencil| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sc_vr_signs"),
                layout: Some(&signs_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_sign"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: SIGN_VERTEX,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &SIGN_ATTRIBUTES,
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_sign"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                // Seen from either side.
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(depth_stencil),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let floor_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sc_vr_floor"),
            entries: &[
                uniform_entry(2, wgpu::ShaderStages::FRAGMENT, UNIFORM_SIZE),
                uniform_entry(4, wgpu::ShaderStages::FRAGMENT, MARK_UNIFORM_SIZE),
            ],
        });
        let floor = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sc_vr_floor"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sc_vr_floor"),
                bind_group_layouts: &[Some(&floor_layout)],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_floor"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(controllers::depth_state(false, wgpu::CompareFunction::LessEqual)),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let signs = sign_pipeline(controllers::depth_state(false, wgpu::CompareFunction::Always));
        let signs_in_room = sign_pipeline(controllers::depth_state(true, wgpu::CompareFunction::LessEqual));
        let signs_arc = sign_pipeline(controllers::depth_state(false, wgpu::CompareFunction::LessEqual));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sc_vr"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let buffer =
            |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        let uniform = buffer("sc_vr", UNIFORM_SIZE, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let mark_uniform = buffer("sc_vr_marks", MARK_UNIFORM_SIZE, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let mark_vertices = buffer("sc_vr_marks", MARK_VERTICES as u64 * MARK_VERTEX, wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST);
        let sign_vertices =
            buffer("sc_vr_signs", SIGNS as u64 * SIGN_VERTICES * SIGN_VERTEX, wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST);
        let floor_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sc_vr_floor"),
            layout: &floor_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 2, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: mark_uniform.as_entire_binding() },
            ],
        });
        let mark_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sc_vr_marks"),
            layout: &mark_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: mark_uniform.as_entire_binding() }],
        });
        let blank = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("sc_vr_blank"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        Gpu {
            eye,
            eye_depth,
            eye_depth_ms,
            layout_depth,
            layout_depth_ms,
            picture_wait: std::time::Duration::ZERO,
            fov_windows: [None; 2],
            controllers: controllers::Controllers::new(device, &rs.queue, &module, format, MARK_UNIFORM_SIZE),
            icons: arc_icons::IconGpu::new(device, format, controllers::depth_state, &mark_uniform),
            depth: None,
            marks,
            marks_widget_lines,
            marks_widget_fills,
            marks_through,
            marks_over,
            marks_near,
            marks_near_glass,
            marks_over_model,
            over_uniform,
            sphere: grab_sphere::SphereGpu::new(device, format),
            veil: sphere_veil::Veil::new(device, format, &sign_layout),
            ray_ends: [grab_sphere::SphereGpu::new(device, format), grab_sphere::SphereGpu::new(device, format)],
            signs,
            signs_in_room,
            signs_arc,
            model_depth: model_depth::ModelDepth::new(device, format, controllers::DEPTH),
            // In the model's picture's format: the window's.
            blur: arc_blur::Blur::new(device, rs.target_format),
            floor,
            floor_bind,
            sign_layout,
            sign_vertices,
            painter: sign::Painter::new(device),
            painted: std::array::from_fn(|_| None),
            layout,
            mark_bind,
            sampler,
            uniform,
            mark_uniform,
            mark_vertices,
            blank,
            model: None,
            model_wait: 0,
            encoded: !rs.target_format.is_srgb(),
            timer: gpu_time::GpuTimer::new(device, &rs.queue),
        }
    }

    /// Draw both eyes' pictures for this frame. `true` when both were drawn (only a pair is
    /// shown: one eye without the other is worse than nothing). Each picture is submitted before
    /// this returns.
    fn draw(
        &mut self,
        session: &mut solidcraft_xr::Session,
        rs: &egui_wgpu::RenderState,
        frame: &solidcraft_xr::Frame,
        scene: &Scene<'_>,
    ) -> Result<bool, solidcraft_xr::Error> {
        let Some(eyes) = &frame.eyes else { return Ok(false) };
        let t = solidcraft_theme::Tokens::get();
        let linear = |c: egui::Color32| {
            let l = egui::Rgba::from(c);
            [l.r(), l.g(), l.b()]
        };
        // Most themes give the accent and the primary form colour the same value, so the pressed
        // ray is the ray's own colour brought most of the way to white, not a second token.
        // In a sketch the lasers are its deep green.
        let srgb = |v: f64| {
            let v = v.clamp(0.0, 1.0);
            (if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }) as f32
        };
        let ray = if scene.sketch_laser {
            [srgb(solidcraft_vr::tune!(LASER_SKETCH_R)), srgb(solidcraft_vr::tune!(LASER_SKETCH_G)), srgb(solidcraft_vr::tune!(LASER_SKETCH_B))]
        } else {
            linear(t.form_primary)
        };
        let style = Style { body: linear(t.app_bar), body_held: linear(t.form_primary), ray, ray_pressed: ray.map(|c| c + (1.0 - c) * 0.7) };
        // The hand holding the open tool arc: its ray bent from where it starts to where it points
        // on the arc, in place of its straight ray.
        let mut hands = *scene.hands;
        let arc_ray = scene.arc_pointer.and_then(|(i, to)| Some((hands.get_mut(i)?.aim.take()?, to, scene.held.get(i)?[1])));
        // The right laser a little shorter where the tool's figure stands in for its end (the
        // construction line's dashes, `laser_tip`).
        let mut drawn = scene.reach;
        let tip_hand = Hand::Right.index();
        // ...and cut into dashes a little back from its end, one for each tool of the kind in
        // hand (`laser_tip::dash_plan`).
        let mut dashes = Vec::new();
        if let (Some(tool), Some(head), Some(aim)) = (scene.tool_tip, scene.head, hands[tip_hand].aim.as_ref())
            && let Some(end) = marks::ray_end(aim, scene.reach[tip_hand], scene.ray_length)
        {
            let mut cut = laser_tip::cut(tool, head, end, scene.tip_shows);
            let length = between(aim.position, end);
            if let Some(tools) = scene.tool_dashes
                && let Some(plan) = laser_tip::dash_plan(tools, cut, head, end, aim.position)
            {
                dashes = laser_tip::dash_vertices(&plan, tools, aim, length, marks::ray_colour(scene.held[tip_hand][1], &style));
                cut = plan.cut;
            }
            if cut > 0.0 && length > cut {
                drawn[tip_hand] = Some(length - cut);
            }
        }
        // The straight lasers and the right one's dashes first, by themselves: they can be drawn
        // last, over everything (`switches::LASER_OVER`). Then the boxes that stand in for a
        // controller with no model.
        let rays = hands.map(|hand| HandInput { grip: None, ..hand });
        let bodies = hands.map(|hand| HandInput { aim: None, ..hand });
        let mut vertices = marks::marks(&rays, scene.held, drawn, scene.ray_length, &style);
        vertices.extend(dashes.into_iter().take(laser_tip::DASH_VERTICES));
        let over_to = vertices.len().min(MARK_VERTICES);
        vertices.extend(marks::marks(&bodies, scene.held, drawn, scene.ray_length, &style));
        if let (Some((aim, to, pressed)), Some(head)) = (arc_ray, scene.head) {
            marks::bent_ray(&mut vertices, &aim, to, head, marks::ray_colour(pressed, &style));
        }
        // The hand at the open Browser menu (which has no straight ray): the same bent ray, to
        // what it is on in the menu, added last (`menu_from`).
        let menu_ray = scene.menu_pointer.zip(scene.head);
        // The ball at the end of each ray, in its colour (`ray_end_looks`).
        let mut ends = ray_end_looks(&hands, scene.held, scene.reach, scene.ray_length, scene.head, scene.arc_pointer, &style);
        if let Some(((_, to), head)) = menu_ray {
            let centre = marks::bent_end(to, head);
            ends[browser_menu::HAND] = Some(grab_sphere::Look {
                centre,
                radius: marks::end_radius(centre, scene.head),
                colour: style.ray,
                alpha: solidcraft_vr::grab_sphere::RIM_ALPHA,
                power: solidcraft_vr::grab_sphere::RIM_POWER,
            });
        }
        vertices.extend(scene.arc_workings.iter().take(arc_workings::VERTICES));
        if let Some((plane, right)) = &scene.outline {
            vertices.extend(section::outline(plane, Some(*right), style.ray));
        }
        for plane in scene.section_marks.iter().take(MAX_SECTION_PLANES) {
            vertices.extend(section::outline(plane, None, style.ray));
        }
        // The running tool's preview in the sketch's colour, lifted toward the head a little so
        // that a line drawn on a face is not lost in it.
        if let Some(head) = scene.head {
            let tokens = solidcraft_theme::Tokens::view();
            let ink = linear(if scene.preview_delete > 0.0 {
                tokens.sketch_accent.lerp_to_gamma(tokens.error, scene.preview_delete.clamp(0.0, 1.0))
            } else {
                tokens.sketch_accent
            });
            let lifted = |p: [f64; 3]| {
                let away = between(head, p);
                if away > PREVIEW_LIFT { [0, 1, 2].map(|k| p[k] + (head[k] - p[k]) / away * PREVIEW_LIFT) } else { p }
            };
            for [a, b] in scene.preview.iter().take(PREVIEW_SEGMENTS) {
                let (a, b) = (lifted(*a), lifted(*b));
                let toward = [0, 1, 2].map(|k| head[k] - (a[k] + b[k]) * 0.5);
                marks::line(&mut vertices, a, b, toward, PREVIEW_HALF_WIDTH, ink);
            }
        }
        // The dots on the corner the ray is on and on the selected corners (`select`).
        vertices.extend(scene.corners.iter().take(select::MARK_VERTICES));
        // The handles on the model last: they are drawn with the marks, and once more dimmed
        // where something hides them.
        let handles_from = vertices.len().min(MARK_VERTICES);
        vertices.extend(scene.handles.iter().take(solidcraft_vr::handles::MAX_VERTICES));
        // A sketch's dimensions and what the grab sphere is on of it, likewise (`sketch_edit`).
        vertices.extend(scene.sketch.iter().take(sketch_edit::MARK_VERTICES));
        // The Browser menu's pointer last of all: its boards stand over everything, so it is
        // drawn after them (not with the other marks, which they would cover) to be seen in
        // front of them, as the tool arc's pointer is in front of its cards.
        let menu_from = vertices.len().min(MARK_VERTICES);
        if let Some(((aim, to), head)) = &menu_ray {
            marks::bent_ray(&mut vertices, aim, *to, *head, style.ray);
        }
        // The design Origin's corner widget (`origin_widget`), drawn in its own layers with a
        // depth bias: its lines, and with them the cursor's ring at each straight laser's end in
        // place of the glass ball (`cursor_ring`; the hands on the tool arc and the Browser menu,
        // whose bent rays end on their cards, keep the ball, drawn over them), then its
        // see-through fills, the farthest first.
        let origin_from = vertices.len().min(MARK_VERTICES);
        vertices.extend(scene.origin.iter().take(origin_widget::MAX_LINES + gaze::MAX_VERTICES));
        // What is at the straight lasers' ends, by itself as the lasers are (`over_to`).
        let tips_from = vertices.len().min(MARK_VERTICES);
        // How far round its laser's point the Select tool picks: a faint white circle on the
        // sketch (`laser_tip::reach_ring`), first of these, so the tool's arrow head and the
        // snap's mark are drawn over it.
        if let (Some((at, normal, radius)), Some(head)) = (scene.select_ring, scene.head) {
            vertices.extend(laser_tip::reach_ring(head, at, normal, radius));
        }
        if let Some(head) = scene.head {
            for (i, end) in ends.iter_mut().enumerate() {
                let bent = scene.arc_pointer.is_some_and(|(hand, _)| hand == i) || (menu_ray.is_some() && i == browser_menu::HAND);
                let (Some(look), Some(aim), false) = (end.as_ref(), hands[i].aim.as_ref(), bent) else { continue };
                let cursor = scene.cursors[i];
                let at = cursor.at.unwrap_or(look.centre);
                // In a sketch the right laser ends in the figure of the tool in hand, lying on
                // the surface as the ring does; where the point drawn is snapped, the figure
                // stands on that place, the snap's mark in its middle.
                match scene.tool_tip.filter(|_| i == tip_hand) {
                    Some(tool) => {
                        let at = match scene.snap_mark {
                            Some((snapped, _, true)) => snapped,
                            _ => at,
                        };
                        let hand_up = aim.axes().map(|[_, up, _]| up);
                        vertices.extend(laser_tip::vertices(tool, head, at, aim.position, look.colour, cursor.normal, hand_up, scene.tip_shows));
                    }
                    None => vertices.extend(cursor_ring(head, at, aim.position, look.colour, cursor.armed, cursor.normal)),
                }
                *end = None;
            }
        }
        // Where the point drawn or dragged is snapped: a small white dot or square, over the
        // tool's figure (`laser_tip::snap`).
        if let (Some((at, point, _)), Some(head)) = (scene.snap_mark, scene.head) {
            let from = hands[tip_hand].aim.map_or(head, |aim| aim.position);
            let hand_up = hands[tip_hand].aim.and_then(|aim| aim.axes()).map(|[_, up, _]| up);
            vertices.extend(laser_tip::snap(head, at, from, point, scene.cursors[tip_hand].normal, hand_up));
        }
        // What the point drawn is lined up with: a thin pink line from each reference to it.
        if let Some(head) = scene.head {
            vertices.extend(laser_tip::guides(head, &scene.snap_guides, scene.cursors[tip_hand].normal));
        }
        let fills_from = vertices.len().min(MARK_VERTICES);
        vertices.extend(scene.origin_fills.iter().take(origin_widget::MAX_FILLS));
        // The little headset (`headset_mini`) last, apart from the rest: its solid triangles,
        // then its see-through ones. The buffer keeps room for it past all the other marks.
        let mini_room = solidcraft_vr::headset_mini::MAX_VERTICES;
        let count = vertices.len().min(MARK_VERTICES - mini_room);
        vertices.truncate(count);
        vertices.extend(scene.mini.iter().take(mini_room));
        let mini_to = vertices.len();
        let mini_glass_from = (count + scene.mini_solid).min(mini_to);
        if mini_to > 0 {
            rs.queue.write_buffer(&self.mark_vertices, 0, &mark_bytes(&vertices));
        }
        let signs = self.place_signs(rs, scene);
        // The controllers in their own paint, each part lighter and glowing in its colour while it
        // is pressed (a model with pictures of its own keeps their colours; `controllers::Look`).
        let paint = controllers::paint_linear();
        // The live switches, read once for the frame (`switches`).
        let switches = scene.switches;
        // With the see-through shells switched off, every part is drawn solid, once.
        let looks = [0, 1].map(|i| {
            let look = controllers::Look::of(&scene.hands[i], &paint, scene.shells[i]).with_parts(scene.buttons).tinted(scene.tint.0, scene.tint.1);
            if switches.controller_shell { look } else { look.opaque() }
        });
        let [r, g, b] = paint[solidcraft_vr::model::Part::Body.index()];
        let other = controllers::Look::plain([r, g, b, 1.0]);
        let head = scene.head.unwrap_or([0.0; 3]);
        self.controllers.prepare(rs, &scene.controllers, &scene.live_models, &self.mark_uniform, &self.sampler, &looks, &other, head);
        // What is drawn with the controllers is as faint as they are where the model hides it.
        let hidden = controllers::hidden_opacity();
        self.icons.prepare(&rs.queue, &scene.icons, &scene.icon_colours, head, hidden);
        let background = scene.source.map_or([t.viewport_top, t.viewport_bottom], |s| s.background);
        let placement = scene.transform.map(Transform::placement);
        // The light and the glass order follow the head (one direction for both eyes, so they
        // agree), as the window's follow its camera.
        let back = scene.transform.zip(eyes[0].pose.axes()).map(|(t, [_, _, back])| model_direction(t, back));
        self.blur.forget(scene.blur_method, switches.soft_silhouette);
        self.picture_wait = std::time::Duration::ZERO;
        // The GPU's time for this frame (`gpu_time`): its start written before the left eye's
        // model is drawn.
        if let Some(timer) = self.timer.as_mut() {
            timer.begin(switches.gpu_times);
            if timer.on() {
                let mut start = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sc_vr_gpu_time") });
                timer.mark(&mut start, gpu_time::FRAME_START);
                rs.queue.submit([start.finish()]);
            }
        }
        // A narrower field of view (`Scene::narrow_fov`): centred on the head's straight ahead, the
        // eyes' two looks averaged (an eye canted from the head still has its window there).
        let ahead = {
            let backs: Vec<[f64; 3]> = eyes.iter().filter_map(|e| e.pose.axes().map(|[_, _, back]| back)).collect();
            let sum = [0, 1, 2].map(|k| -backs.iter().map(|b| b[k]).sum::<f64>());
            let length = sum.iter().map(|v| v * v).sum::<f64>().sqrt();
            (length > 1e-9).then(|| sum.map(|v| v / length))
        };
        self.fov_windows = [None; 2];
        let mut pictures = 0;
        for (index, eye) in eyes.iter().enumerate() {
            let size = session.eye_size(index);
            let model = match (scene.source, placement.as_ref(), back) {
                (Some(source), Some(placement), Some(back)) => self.draw_placed(rs, source, eye, placement, back, size, scene.cut.as_ref().map(|cut| (cut, scene.cut_slot))),
                _ => false,
            };
            let (Some(axes), Some(room)) = (eye.pose.axes(), view::room_view_proj(eye)) else { continue };
            let waiting = std::time::Instant::now();
            let picture = session.eye_picture(index)?;
            self.picture_wait += waiting.elapsed();
            let mut encoder = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sc_vr") });
            // Where this eye's own passes start (`gpu_time`).
            if let Some(timer) = self.timer.as_mut() {
                timer.mark(&mut encoder, gpu_time::eye_start(index));
            }
            // While the model comes near the tool arc, the model blurred in a band round its cards
            // where it is near them (`arc_blur`), and the map into the blur's pictures; none while
            // the `ARC_BLUR_LIVE` switch is off (`switches`).
            let band = match self.model.as_ref().filter(|_| model && switches.arc_blur && !scene.arc_band.is_empty()) {
                Some(target) => arc_blur::Band::of(&scene.arc_band, &room, eye.pose.position, target.size()).and_then(|band| {
                    let depth = target.depth()?;
                    let map = self.blur.draw(&rs.device, &rs.queue, &mut encoder, target.picture(), depth, &band, scene.arc_fade, index)?;
                    Some((band, map))
                }),
                None => None,
            };
            let band_pictures = band.as_ref().and_then(|_| self.blur.pictures());
            // The model's depth, where it was drawn for this eye: written with its picture as it is
            // laid over the backdrop, while the `DRAW_MODEL_DEPTH` switch is on (`switches`).
            let depth_source = self.model.as_ref().filter(|_| model).and_then(ViewTarget::depth);
            let model_depth = depth_source.filter(|_| switches.model_depth);
            let fov = [eye.fov.left, eye.fov.right, eye.fov.up, eye.fov.down];
            let uniform = eye_uniform(
                background,
                axes,
                fov,
                self.encoded,
                model,
                eye.pose.position,
                scene.floor,
                scene.passthrough,
                scene.world,
                band.as_ref().filter(|_| band_pictures.is_some()).map(|(_, map)| *map),
                model_depth.is_some_and(|(_, reversed, _)| reversed),
                self.blur.soft(),
            );
            rs.queue.write_buffer(&self.uniform, 0, &uniform);
            rs.queue.write_buffer(&self.mark_uniform, 0, &matrix_bytes(&view::to_f32(&room)));
            self.sphere.prepare(&rs.queue, scene.sphere.as_ref(), &view::to_f32(&room), eye.pose.position, hidden);
            // The same ball laid over the open sketch's numbers it is in front of (`sphere_veil`):
            // only while there is a ball and a number to lay it over, and the `SPHERE_VEIL` switch
            // is on (`switches`).
            let numbers = switches.veil && signs.iter().any(|s| (SKETCH_DIMS..LABELS).contains(&s.0));
            self.veil.prepare(&rs.queue, scene.sphere.as_ref().filter(|_| numbers), &view::to_f32(&room), eye.pose.position);
            for (gpu, look) in self.ray_ends.iter_mut().zip(&ends) {
                gpu.prepare(&rs.queue, look.as_ref(), &view::to_f32(&room), eye.pose.position, 0.0);
            }
            let model_picture = self.model.as_ref().filter(|_| model).map_or(&self.blank, ViewTarget::picture);
            let (blurred, cover) = band_pictures.unwrap_or((&self.blank, &self.blank));
            let mut entries = vec![
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(model_picture) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(blurred) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(cover) },
            ];
            let (layout, eye_pipeline) = match model_depth {
                Some((samples, _, view)) => {
                    let multisampled = samples > 1;
                    entries
                        .push(wgpu::BindGroupEntry { binding: if multisampled { 8 } else { 7 }, resource: wgpu::BindingResource::TextureView(view) });
                    if multisampled { (&self.layout_depth_ms, &self.eye_depth_ms) } else { (&self.layout_depth, &self.eye_depth) }
                }
                None => (&self.layout, &self.eye),
            };
            let bind = rs.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("sc_vr"), layout, entries: &entries });
            // The lasers drawn over everything are lighter where the model is in front of them
            // (`laser_tip::LASER_HIDDEN_LIGHTER`): they read the model's depth where it was drawn
            // for this eye. Not while that is set to nothing, or no model was drawn.
            let lighter = laser_tip::hidden_lighter();
            let over_model = depth_source.filter(|_| switches.laser_over && lighter > 0.004).and_then(|(samples, reversed, view)| {
                let multisampled = samples > 1;
                let (layout, pipeline) = self.marks_over_model.get(usize::from(multisampled))?;
                let numbers = [picture.drawn[0] as f32, picture.drawn[1] as f32, if reversed { 1.0 } else { 0.0 }, lighter];
                rs.queue.write_buffer(&self.over_uniform, 0, &numbers.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
                let bind = rs.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("sc_vr_marks_over_model"),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: self.mark_uniform.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 9, resource: self.over_uniform.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: if multisampled { 8 } else { 7 }, resource: wgpu::BindingResource::TextureView(view) },
                    ],
                });
                Some((bind, pipeline))
            });
            // The depth buffer of everything drawn in the room (the model's picture has none of its
            // own): the model's depth goes into it first, then a controller hides what is behind it.
            if self.depth.as_ref().is_none_or(|(_, size)| *size != picture.size) {
                let texture = rs.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("sc_vr_depth"),
                    size: wgpu::Extent3d { width: picture.size[0], height: picture.size[1], depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: controllers::DEPTH,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                self.depth = Some((texture.create_view(&wgpu::TextureViewDescriptor::default()), picture.size));
            }
            // Within the tool arc's band the model's depth pushed back behind the arc's cards
            // (`arc_blur`), while the `BAND_DEPTH` switch is on (`switches`).
            let band_depth = match (band.as_ref().filter(|_| switches.band_depth), depth_source, band_pictures) {
                (Some((band, map)), Some((samples, reversed, view)), Some((_, cover))) => band.scissor(picture.drawn).map(|scissor| {
                    let drawn = picture.drawn;
                    (
                        self.model_depth.bind_band(&rs.device, &rs.queue, samples, reversed, view, drawn, band.behind, *map, cover, &self.sampler),
                        scissor,
                    )
                }),
                _ => None,
            };
            // The floor's grid only where it can show: a floor known below the eye, the grid set to
            // show, the real room not shown, and the `DRAW_FLOOR` switch on (`switches`); over the
            // rows that look below the horizon somewhere across the picture.
            let floor_known = scene.floor.filter(|h| h.is_finite()).is_some_and(|h| eye.pose.position[1] > h);
            let grid_rows = (switches.floor && floor_known && !scene.passthrough && scene.world[0] > 0.0)
                .then(|| floor_rows(axes, fov.map(f64::tan), picture.drawn[1]))
                .flatten();
            // The narrower field of view's window in this picture: every draw of the eye is cut
            // to it, and outside it the picture is left clear (the real room where passthrough is
            // on, else black). Without it, the whole drawn part, as always.
            let window = scene.narrow_fov.map(|(across, high)| fov_window(fov.map(f64::tan), axes, ahead, across, high, picture.drawn));
            if let Some(slot) = self.fov_windows.get_mut(index) {
                *slot = window;
            }
            let whole = window.unwrap_or([0, 0, picture.drawn[0], picture.drawn[1]]);
            let clear = if window.is_some() && scene.passthrough { wgpu::Color::TRANSPARENT } else { wgpu::Color::BLACK };
            // One pass for the eye's picture: the model's over the backdrop (and its depth), then
            // the floor's grid, the controllers, the rays and the signs over that, in the room's depth.
            if let Some((depth, _)) = &self.depth {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("sc_vr"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &picture.view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                        stencil_ops: None,
                    }),
                    // Where this eye's own passes end (`gpu_time`).
                    timestamp_writes: self.timer.as_mut().and_then(|timer| timer.at_end(gpu_time::eye_start(index) + 1)),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                // The part of the picture drawn at the render resolution (the runtime shows that).
                pass.set_viewport(0.0, 0.0, picture.drawn[0] as f32, picture.drawn[1] as f32, 0.0, 1.0);
                let [wx, wy, ww, wh] = whole;
                pass.set_scissor_rect(wx, wy, ww, wh);
                pass.set_pipeline(eye_pipeline);
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..3, 0..1);
                // The floor's grid over what is below the floor, the model too.
                if let Some(top) = grid_rows {
                    let [x, y, w, h] = overlap([0, top, picture.drawn[0], picture.drawn[1] - top], whole);
                    pass.set_scissor_rect(x, y, w, h);
                    pass.set_pipeline(&self.floor);
                    pass.set_bind_group(0, &self.floor_bind, &[]);
                    pass.draw(0..3, 0..1);
                    pass.set_scissor_rect(wx, wy, ww, wh);
                }
                // Within the tool arc's band the model's depth pushed back behind the arc (after
                // the floor's grid, which still meets the model where it is), so the arc's icons
                // are seen whole over the blurred model.
                if let Some(((pipeline, bind), band)) = &band_depth {
                    let [x, y, w, h] = overlap(*band, whole);
                    pass.set_scissor_rect(x, y, w, h);
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, bind, &[]);
                    pass.draw(0..3, 0..1);
                    pass.set_scissor_rect(wx, wy, ww, wh);
                }
                // The controllers where the model hides them, faint over it: while the depth holds
                // the model's alone (`Controllers::draw_hidden`). What is drawn with them likewise:
                // the tools' 3D icons and the grab sphere.
                self.controllers.draw_hidden(&mut pass);
                self.icons.draw_hidden(&mut pass);
                self.sphere.draw_hidden(&mut pass);
                // The tool arc's 3D icons, solid, in the room's depth: before the controllers, so
                // their glass shells are blended over them.
                self.icons.draw_solid(&mut pass);
                self.controllers.draw(&mut pass);
                // The lasers and what is at their ends are drawn last, over everything, while
                // the `LASER_OVER` switch is on (`switches`); otherwise here, with the marks.
                let over = switches.laser_over;
                let marks_from = if over { over_to } else { 0 };
                let lines_to = if over { tips_from } else { fills_from };
                if menu_from > marks_from {
                    pass.set_pipeline(&self.marks);
                    pass.set_bind_group(0, &self.mark_bind, &[]);
                    pass.set_vertex_buffer(0, self.mark_vertices.slice(..));
                    pass.draw(marks_from as u32..menu_from as u32, 0..1);
                }
                // The design Origin's corner widget (`origin_widget`): its lines writing depth, then
                // its fills writing none, both pulled toward the eye by a depth bias, so nothing
                // lying in an origin plane fights them and they never fight each other.
                if lines_to > origin_from {
                    pass.set_pipeline(&self.marks_widget_lines);
                    pass.set_bind_group(0, &self.mark_bind, &[]);
                    pass.set_vertex_buffer(0, self.mark_vertices.slice(..));
                    pass.draw(origin_from as u32..lines_to as u32, 0..1);
                }
                if count > fills_from {
                    pass.set_pipeline(&self.marks_widget_fills);
                    pass.set_bind_group(0, &self.mark_bind, &[]);
                    pass.set_vertex_buffer(0, self.mark_vertices.slice(..));
                    pass.draw(fills_from as u32..count as u32, 0..1);
                }
                // The handles on the model again where the model (or anything else) hides them:
                // dimmed over it, so they are found from any side (while the
                // `SKETCH_MARKS_THROUGH` switch is on: `switches`).
                if switches.marks_through && menu_from > handles_from {
                    pass.set_pipeline(&self.marks_through);
                    pass.set_bind_group(0, &self.mark_bind, &[]);
                    pass.set_vertex_buffer(0, self.mark_vertices.slice(..));
                    pass.draw(handles_from as u32..menu_from as u32, 0..1);
                }
                // The grab sphere, see-through, over what is behind it.
                self.sphere.draw(&mut pass);
                // The belt's and the windows' boards first (in the room, writing depth), then the
                // tool arc's see-through parts (its icons' glass, then its flat cards: tested
                // against the depth, writing none), then what stands over everything (the
                // hovered name, the menus, the counter).
                for (g, pipeline) in [&self.signs_in_room, &self.signs_arc, &self.signs].into_iter().enumerate() {
                    if g == 1 {
                        self.icons.draw_glass(&mut pass);
                    }
                    // The balls at the rays' ends after the belt, the windows and the tool arc's
                    // cards (so one on them is seen, half of it in front), tested against the
                    // depth and writing none, before what stands over everything.
                    if g == 2 {
                        // (The Browser menu's hand's after its boards, below.)
                        for (i, end) in self.ray_ends.iter().enumerate() {
                            if !(menu_ray.is_some() && i == browser_menu::HAND) {
                                end.draw(&mut pass);
                            }
                        }
                    }
                    for (slot, first, count) in signs.iter().filter(|s| board_depth(s.0) == g) {
                        let Some(sign) = &self.painted[*slot] else { continue };
                        pass.set_pipeline(pipeline);
                        pass.set_bind_group(0, &sign.bind, &[]);
                        pass.set_vertex_buffer(0, self.sign_vertices.slice(..));
                        pass.draw(*first..*first + *count, 0..1);
                        // A sketch's number or relation glyph: the grab sphere's glass over it
                        // where the ball is in front of it and is seen (`sphere_veil`), so the
                        // two show which is nearer; everything else it still stands over.
                        if (SKETCH_DIMS..LABELS).contains(slot) {
                            self.veil.draw(&mut pass, &sign.bind, *first..*first + *count);
                        }
                    }
                }
                // The Browser menu's pointer over its boards: its bent ray, then the ball at its
                // end, both tested against the room's depth as the other rays are.
                if origin_from > menu_from {
                    pass.set_pipeline(&self.marks);
                    pass.set_bind_group(0, &self.mark_bind, &[]);
                    pass.set_vertex_buffer(0, self.mark_vertices.slice(..));
                    pass.draw(menu_from as u32..origin_from as u32, 0..1);
                }
                if let Some(end) = self.ray_ends.get(browser_menu::HAND).filter(|_| menu_ray.is_some()) {
                    end.draw(&mut pass);
                }
                // The little headset (`headset_mini`) in front of all that: the headset and the
                // hands' dots, then the gesture's areas, see-through, over them. The lasers,
                // after this, still go over it.
                if mini_to > count {
                    pass.set_bind_group(0, &self.mark_bind, &[]);
                    pass.set_vertex_buffer(0, self.mark_vertices.slice(..));
                    if mini_glass_from > count {
                        pass.set_pipeline(&self.marks_near);
                        pass.draw(count as u32..mini_glass_from as u32, 0..1);
                    }
                    if mini_to > mini_glass_from {
                        pass.set_pipeline(&self.marks_near_glass);
                        pass.draw(mini_glass_from as u32..mini_to as u32, 0..1);
                    }
                }
                // Last of all, the lasers and what is at their ends over everything, as a mouse's
                // pointer is; but not over the controllers and what is drawn with them (the tools'
                // 3D icons, the grab sphere), whose shapes are stamped into the depth first (it is
                // no use to anything after this). The lasers themselves are lighter where the
                // model is in front of them (`over_model`); what lies at their ends is not.
                if over && (over_to > 0 || fills_from > tips_from) {
                    self.controllers.stamp(&mut pass);
                    self.icons.stamp(&mut pass);
                    self.sphere.stamp(&mut pass);
                    pass.set_vertex_buffer(0, self.mark_vertices.slice(..));
                    if over_to > 0 {
                        match &over_model {
                            Some((bind, pipeline)) => {
                                pass.set_pipeline(pipeline);
                                pass.set_bind_group(0, bind, &[]);
                            }
                            None => {
                                pass.set_pipeline(&self.marks_over);
                                pass.set_bind_group(0, &self.mark_bind, &[]);
                            }
                        }
                        pass.draw(0..over_to as u32, 0..1);
                    }
                    if fills_from > tips_from {
                        pass.set_pipeline(&self.marks_over);
                        pass.set_bind_group(0, &self.mark_bind, &[]);
                        pass.draw(tips_from as u32..fills_from as u32, 0..1);
                    }
                }
            }
            // After the last eye, the frame's timestamps go to be read back (`gpu_time`).
            if index + 1 == eyes.len()
                && let Some(timer) = self.timer.as_mut()
            {
                timer.finish(&mut encoder);
            }
            rs.queue.submit([encoder.finish()]);
            pictures += 1;
        }
        Ok(pictures == eyes.len())
    }

    /// Put up the signs of `scene` ([`boards`]), turned toward the head (bent round the belt, or
    /// standing on their own axes: the tool arc's cards), each picture painted when what it shows
    /// changed (the words, the language, the window's fonts, the theme, the colours). The slots of
    /// [`Gpu::painted`] to draw, in the order their boards are in [`Gpu::sign_vertices`].
    fn place_signs(&mut self, rs: &egui_wgpu::RenderState, scene: &Scene<'_>) -> Vec<(usize, u32, u32)> {
        let Some(head) = scene.head else { return Vec::new() };
        let mut slots = Vec::new();
        let mut bytes = Vec::new();
        // The belt's boards first: they are drawn first, so what stands over everything is
        // drawn over them.
        let order = (BELT..JOINTS).chain(0..BELT).chain(JOINTS..BOARDS);
        for slot in order {
            let Some(board) = &scene.boards[slot] else { continue };
            let [w, h] = board.look.size();
            let aspect = f64::from(w) / f64::from(h);
            // A sign's picture holds a few lines: drawn that much taller, its line keeps the size
            // asked for.
            let lines = if board.look == sign::Look::Sign { sign::SIGN_LINE_SHARE } else { 1.0 };
            let corners = match (board.axes, board.height) {
                (Some([right, up]), Some(height)) => marks::oriented_corners(board.at, right, up, height * lines, aspect),
                (None, Some(height)) => marks::board_corners(board.at, head, height * lines, aspect),
                (_, None) => marks::sign_corners_sized(board.at, head, aspect, board.factor * lines),
            };
            let strips = match (board.bend, board.height) {
                (Some(bend), Some(height)) => bent(board.at, &bend, height * aspect, height),
                _ => corners.map(|c| vec![(c, [0.0, 1.0])]),
            };
            let Some(strips) = strips else { continue };
            let name = board.text.as_str();
            // The tab's accent colours the lit bubbles and cards.
            let accent = scene.accent.color;
            let key = (name.to_string(), scene.language.to_string(), scene.fonts, scene.theme, [board.fill, board.ink, accent], board.look);
            if self.painted[slot].as_ref().is_none_or(|sign| sign.key != key) {
                // The Browser's window and the Options window are drawn by their panels; the
                // other signs here.
                let painted;
                let picture = if let sign::Look::Picture { .. } = board.look {
                    let Some(view) = (if slot == OPTIONS { scene.options } else { scene.picture }) else { continue };
                    view
                } else {
                    painted = self.painter.paint(rs, scene.ctx, scene.fonts, name, board.fill, board.ink, board.look, scene.accent);
                    &painted
                };
                let bind = rs.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("sc_vr_sign"),
                    layout: &self.sign_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: self.mark_uniform.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(picture) },
                    ],
                });
                self.painted[slot] = Some(Sign { key, bind });
            }
            let first = (bytes.len() / SIGN_VERTEX as usize) as u32;
            for (corners, u) in strips.iter().take(MAX_STRIPS) {
                bytes.extend(sign_bytes(corners, *u));
            }
            slots.push((slot, first, (strips.len().min(MAX_STRIPS) * 6) as u32));
        }
        if !bytes.is_empty() {
            rs.queue.write_buffer(&self.sign_vertices, 0, &bytes);
        }
        slots
    }

    /// Draw the model placed in the room as `eye` sees it into [`Gpu::model`], lit from `back`
    /// (toward the head, in the model's space), at the `size` of the eye's picture. `false` when
    /// nothing was drawn.
    fn draw_placed(
        &mut self,
        rs: &egui_wgpu::RenderState,
        source: &Source,
        eye: &Eye,
        placement: &view::Placement,
        back: [f32; 3],
        size: [u32; 2],
        cut: Option<(&Plane, Option<usize>)>,
    ) -> bool {
        let Some(seen) = view::eye_view(eye, placement) else { return false };
        let mut frame = source.frame.clone();
        // The plane in the hand cuts with the design's own planes: in the place of the one it
        // moves (with that one's hatch), else in a free place (a zero normal), the last with
        // none free.
        if let Some((plane, slot)) = cut {
            let free = frame.clip.iter().position(|c| c.iter().take(3).map(|v| v * v).sum::<f32>() < 0.25);
            let at = slot.filter(|at| *at < MAX_SECTION_PLANES).or(free).unwrap_or(MAX_SECTION_PLANES - 1);
            if let Some(clip) = frame.clip.get_mut(at) {
                *clip = plane.clip();
            }
            if slot.is_none()
                && let Some(hatch) = frame.clip_hatch.get_mut(at)
            {
                *hatch = 0;
            }
        }
        frame.back = back;
        frame.view_proj = view::to_f32(&seen.view_proj);
        frame.turned_depth = Some(view::turned_depth_f32(&seen.view_proj));
        frame.eye = [seen.eye[0] as f32, seen.eye[1] as f32, seen.eye[2] as f32, 1.0];
        frame.size_px = [size[0] as f32, size[1] as f32];
        if self.model_wait > 0 {
            self.model_wait -= 1;
            return false;
        }
        let mut renderer = rs.renderer.write();
        let Some(view) = renderer.callback_resources.get_mut::<Renderer>() else { return false };
        // Without the design's own grid and ground shadow: those move with the model, and the
        // room has its floor.
        let drawn = view.draw_second_view(&rs.device, &rs.queue, &frame, size, [0, 0, size[0], size[1]], false, &mut self.model);
        // No picture to draw into: the GPU refused it (the renderer has said so in the log).
        if !drawn && self.model.is_none() {
            self.model_wait = RETRY_AFTER;
        }
        drawn
    }
}

/// The eye shader's uniform: the backdrop's colours (as the screen shows them), the eye's right,
/// up and back directions in the room, its field of view's tangents, the flags, and where the eye
/// and the floor are (`floor`: none where the runtime does not know; a height that is not a
/// number is none too), the map from the picture into the tool arc's blur (`band`, place ×
/// `[0..2]` + `[2..4]`, `arc_blur`; none, or one with a number that is not one, blurs nothing),
/// whether the model's depth picture runs reversed (1 near, 0 far: `fs_eye_depth` turns it round),
/// and the blur's soft silhouette (`soft`, `arc_blur::Blur::soft`: 0 off; a number that is not
/// one is off).
fn eye_uniform(
    background: [egui::Color32; 2],
    axes: [[f64; 3]; 3],
    fov: [f64; 4],
    encoded: bool,
    model: bool,
    eye: [f64; 3],
    floor: Option<f64>,
    passthrough: bool,
    world: [f32; 3],
    band: Option<[f32; 4]>,
    reversed: bool,
    soft: f32,
) -> Vec<u8> {
    let soft = if soft.is_finite() { soft.clamp(0.0, 1.0) } else { 0.0 };
    let floor = floor.filter(|h| h.is_finite());
    let colour = |c: egui::Color32| {
        let [r, g, b, _] = c.to_normalized_gamma_f32();
        [r, g, b]
    };
    let [top, bottom] = background.map(colour);
    let direction = |a: [f64; 3]| [a[0] as f32, a[1] as f32, a[2] as f32, 0.0];
    let tangents = fov.map(|angle| angle.tan() as f32);
    let band = band.filter(|b| b.iter().all(|v| v.is_finite())).unwrap_or([0.0; 4]);
    let rows: [[f32; 4]; 10] = [
        [top[0], top[1], top[2], soft],
        [bottom[0], bottom[1], bottom[2], 1.0],
        direction(axes[0]),
        direction(axes[1]),
        direction(axes[2]),
        // Left, right, up, down; the picture's top row is the up tangent.
        [tangents[0], tangents[1], tangents[2], tangents[3]],
        [
            if encoded { 1.0 } else { 0.0 },
            if model { 1.0 } else { 0.0 },
            if floor.is_some() { 1.0 } else { 0.0 },
            if passthrough { 1.0 } else { 0.0 },
        ],
        [eye[0] as f32, eye[1] as f32, eye[2] as f32, floor.unwrap_or(0.0) as f32],
        [world[0], world[1], world[2], if reversed { 1.0 } else { 0.0 }],
        band,
    ];
    rows.iter().flatten().flat_map(|v| v.to_le_bytes()).collect()
}

/// The first of the `rows` rows of an eye's picture (from the top) that look below the horizon
/// somewhere across it, for the eye's right, up and back directions in the room (`axes`) and its
/// field of view's tangents (left, right, up, down): the floor's grid can show only from there
/// down (`fs_floor` draws nothing where the eye's ray does not look down). `None` where no row
/// does. An eye whose up does not point up (on its side, upside down) may see the floor in any
/// row, as may one whose directions are not numbers.
fn floor_rows(axes: [[f64; 3]; 3], tangents: [f64; 4], rows: u32) -> Option<u32> {
    let [right, up, back] = axes;
    let [left_t, right_t, up_t, down_t] = tangents;
    let numbers = [right[1], up[1], back[1], left_t, right_t, up_t, down_t].iter().all(|v| v.is_finite());
    let span = down_t - up_t;
    if !numbers || up[1] <= 1e-6 || span >= 0.0 {
        return (rows > 0).then_some(0);
    }
    // A ray's rise is right.y × across + up.y × down − back.y: along a row it is least at one of
    // the picture's sides, and that row looks below the horizon where the least is below zero.
    let least_across = (right[1] * left_t).min(right[1] * right_t);
    let horizon = (back[1] - least_across) / up[1];
    // From the top row (0, the up tangent) to the bottom (1, the down tangent).
    let share = (horizon - up_t) / span;
    let top = (share.max(0.0) * f64::from(rows)).floor();
    (top < f64::from(rows)).then_some(top as u32)
}

/// How far below straight ahead the middle of the simulated field of view stands (degrees): the
/// eyes rest a little below the head's forward, and a display would be centred there.
const FOV_DROP_DEGREES: f64 = 8.0;

/// The window a narrower field of view leaves of an eye's picture (x, y, width, height in pixels,
/// within the `drawn` part): `across` degrees wide and `high` degrees tall (`None`: the picture's
/// whole height), round the head's straight ahead `ahead` (a direction in the room; `None`, or one
/// not in front of the eye: the eye's own axis), for the eye's right, up and back directions
/// (`axes`) and its field of view's tangents (left, right, up, down). Only cropped: the picture
/// stays where the runtime shows it. A field of view whose numbers are not numbers: the whole
/// picture.
fn fov_window(tangents: [f64; 4], axes: [[f64; 3]; 3], ahead: Option<[f64; 3]>, across: f64, high: Option<f64>, drawn: [u32; 2]) -> [u32; 4] {
    let whole = [0, 0, drawn[0], drawn[1]];
    let [left, right, up, down] = tangents;
    let (wide, tall) = (right - left, up - down);
    if !(tangents.iter().all(|t| t.is_finite()) && wide > 1e-9 && tall > 1e-9) {
        return whole;
    }
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // Straight ahead as this eye sees it: where it crosses the eye's picture plane.
    let [x_axis, y_axis, back] = axes;
    let centre = ahead
        .map(|a| (dot(a, x_axis), dot(a, y_axis), -dot(a, back)))
        .filter(|(x, y, z)| *z > 0.1 && x.is_finite() && y.is_finite())
        .map_or((0.0, 0.0), |(x, y, z)| (x / z, y / z));
    // The window's middle stands a little below straight ahead, where the eyes rest.
    let drop = solidcraft_vr::tune!(FOV_DROP_DEGREES).clamp(-45.0, 45.0).to_radians();
    let centre = (centre.0, (centre.1.atan() - drop).tan());
    let half = |degrees: f64| (degrees.clamp(1.0, 179.0) * 0.5).to_radians().tan();
    let span = |from: f64, to: f64, size: u32| {
        let size = f64::from(size);
        let (a, b) = (from.clamp(0.0, 1.0) * size, to.clamp(0.0, 1.0) * size);
        let start = a.min(b).floor();
        (start as u32, (a.max(b).ceil() - start).max(0.0) as u32)
    };
    let across = if across.is_finite() { half(across) } else { wide };
    let (x, w) = span((centre.0 - across - left) / wide, (centre.0 + across - left) / wide, drawn[0]);
    let (y, h) = match high.filter(|h| h.is_finite()) {
        // The picture's top row is the up tangent.
        Some(high) => span((up - (centre.1 + half(high))) / tall, (up - (centre.1 - half(high))) / tall, drawn[1]),
        None => (0, drawn[1]),
    };
    overlap([x, y, w, h], whole)
}

/// Where two rectangles (x, y, width, height) overlap; empty (zero wide or tall) where they do not.
fn overlap(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    let x = a[0].max(b[0]);
    let y = a[1].max(b[1]);
    let right = a[0].saturating_add(a[2]).min(b[0].saturating_add(b[2]));
    let bottom = a[1].saturating_add(a[3]).min(b[1].saturating_add(b[3]));
    [x, y, right.saturating_sub(x), bottom.saturating_sub(y)]
}

/// A matrix as the shader takes it: its columns one after another.
fn matrix_bytes(m: &[[f32; 4]; 4]) -> Vec<u8> {
    m.iter().flatten().flat_map(|v| v.to_le_bytes()).collect()
}

/// A sign's two triangles as the shader takes them, from its corners (top left, top right, bottom
/// right, bottom left), the picture's top row at the top, from `u[0]` across to `u[1]` (a strip
/// of a bent board).
fn sign_bytes(corners: &[[f64; 3]; 4], u: [f32; 2]) -> Vec<u8> {
    let uv = [[u[0], 0.0], [u[1], 0.0], [u[1], 1.0], [u[0], 1.0]];
    [0, 1, 2, 0, 2, 3].into_iter().flat_map(|k| corners[k].map(|v| v as f32).into_iter().chain(uv[k])).flat_map(f32::to_le_bytes).collect()
}

/// A board `width` × `height` (metres), its middle at `at`, bent round `bend`: upright along the
/// curve's axis, fixed in the room. Its strips' corners (as [`sign_bytes`] takes them) and how far
/// across the picture each runs. `None` where `at` is on the axis or a size is not one.
fn bent(at: [f64; 3], bend: &belt::Bend, width: f64, height: f64) -> Option<Vec<([[f64; 3]; 4], [f32; 2])>> {
    let (axis, up) = bend.of();
    let d = [0, 1, 2].map(|k| at[k] - axis[k]);
    let rise = d[0] * up[0] + d[1] * up[1] + d[2] * up[2];
    let flat = [0, 1, 2].map(|k| d[k] - up[k] * rise);
    let radius = flat.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !(radius > 1e-6 && width.is_finite() && width > 0.0 && height.is_finite() && height > 0.0) {
        return None;
    }
    let out = flat.map(|v| v / radius);
    // Seen from the axis, looking out.
    let right = [out[1] * up[2] - out[2] * up[1], out[2] * up[0] - out[0] * up[2], out[0] * up[1] - out[1] * up[0]];
    let strips = ((width / 0.02).ceil() as usize).clamp(1, MAX_STRIPS);
    let half = width * 0.5 / radius;
    let point = |a: f64, y: f64| {
        let (sin, cos) = a.sin_cos();
        [0, 1, 2].map(|k| axis[k] + up[k] * (rise + y) + radius * (out[k] * cos + right[k] * sin))
    };
    Some(
        (0..strips)
            .map(|j| {
                let (u0, u1) = (j as f64 / strips as f64, (j + 1) as f64 / strips as f64);
                let (a0, a1) = (-half + 2.0 * half * u0, -half + 2.0 * half * u1);
                let h = height * 0.5;
                ([point(a0, h), point(a1, h), point(a1, -h), point(a0, -h)], [u0 as f32, u1 as f32])
            })
            .collect(),
    )
}

/// The marks' vertices as the shader takes them.
fn mark_bytes(vertices: &[Vertex]) -> Vec<u8> {
    vertices.iter().flat_map(|v| v.position.into_iter().chain(v.colour)).flat_map(|v| v.to_le_bytes()).collect()
}

/// The environment variable that asks for VR for one run (`1`, `true`, `on`, `yes`).
pub const VR_ENV: &str = "SOLIDCRAFT_VR";

/// Whether a start should try VR: the command line's `--vr`, else `SOLIDCRAFT_VR`, else
/// `graphics.json`'s `vr` (Preferences › XR › Start in VR). The environment can also say no (`0`, `off`)
/// to a saved yes. Anything else it holds is ignored, and the saved choice stands.
pub fn wanted(flag: bool, env: Option<&str>, saved: Option<&serde_json::Value>) -> bool {
    if flag {
        return true;
    }
    match env.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "true" | "on" | "yes") => return true,
        Some("0" | "false" | "off" | "no") => return false,
        _ => {}
    }
    saved.and_then(|v| v.get("vr")).and_then(serde_json::Value::as_bool).unwrap_or(false)
}

/// What VR is doing, for Preferences › XR and the status line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Not asked for in this run: what was found of OpenXR, without starting any VR software.
    Off(solidcraft_xr::Found),
    /// The session is open and the runtime is not showing it yet (the headset is not worn).
    Waiting,
    /// Frames are shown in the headset.
    Running,
    /// The session is over for this run.
    Ended,
    /// It never started, or a frame failed: why.
    Failed(Reason),
}

/// What Preferences says in a run without VR, in the user's language.
fn off_text(found: solidcraft_xr::Found) -> String {
    use solidcraft_ui_text::{format, tr};
    match off_words(found) {
        (text, None) => tr(text).to_string(),
        (text, Some(reason)) => format(text, &[("reason", tr(reason))]),
    }
}

/// The catalogue entries for a run without VR: the sentence, and what is missing in it.
fn off_words(found: solidcraft_xr::Found) -> (&'static str, Option<&'static str>) {
    use solidcraft_xr::Found;
    match found {
        Found::Ready => ("vr.status_off_found", None),
        Found::NoLoader => ("vr.status_not_found", Some("vr.reason_no_loader")),
        Found::NoRuntime => ("vr.status_not_found", Some("vr.reason_not_installed")),
    }
}

/// Why there is no VR view, kept as what happened rather than as words: the words are looked up
/// when they are shown, in the language the settings then name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Safe mode, the software renderer, or a start that is recovering from a failed one.
    Software,
    /// The OpenXR loader is not beside the program or on the system.
    NoLoader,
    /// No VR software is registered or running.
    NoRuntime,
    /// The VR software runs but has no headset.
    NoHeadset,
    /// The VR software cannot share pictures with a Vulkan app.
    NoVulkan,
    /// Anything else, in the runtime's or the device's own words.
    Other(String),
}

impl Reason {
    /// What `error` is to the user.
    pub fn of(error: &solidcraft_xr::Error) -> Reason {
        use solidcraft_xr::Error;
        match error {
            Error::NoLoader(_) => Reason::NoLoader,
            Error::NoRuntime(_) => Reason::NoRuntime,
            Error::NoHeadset(_) => Reason::NoHeadset,
            Error::NoVulkan => Reason::NoVulkan,
            other => Reason::Other(other.to_string()),
        }
    }

    /// The reason in the user's language: what to start or plug in where the user can do
    /// something about it, the runtime's own words otherwise.
    pub fn text(&self) -> String {
        use solidcraft_ui_text::tr;
        match self {
            Reason::Software => tr("vr.reason_software").to_string(),
            Reason::NoLoader => tr("vr.reason_no_loader").to_string(),
            Reason::NoRuntime => tr("vr.reason_no_runtime").to_string(),
            Reason::NoHeadset => tr("vr.reason_no_headset").to_string(),
            Reason::NoVulkan => tr("vr.reason_no_vulkan").to_string(),
            Reason::Other(words) => words.clone(),
        }
    }
}

// Linked for what it does as the test binary loads: every command family is installed.
#[cfg(test)]
use solidcraft_engine_app as _;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A host without eframe asks only for features the headset's adapter has, and of those only
    /// the ones the 3D view uses.
    #[test]
    fn the_headset_device_asks_only_for_what_the_adapter_offers_and_the_view_uses() {
        assert_eq!(headset_features(wgpu::Features::empty()), wgpu::Features::empty());
        let used = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
            | solidcraft_viewport_gpu::FLOAT_DEPTH_STENCIL
            | solidcraft_viewport_gpu::INDIRECT_DRAWS
            | wgpu::Features::TIMESTAMP_QUERY;
        assert_eq!(headset_features(wgpu::Features::all()), used);
        assert_eq!(headset_features(wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::POLYGON_MODE_LINE), wgpu::Features::TIMESTAMP_QUERY);
    }

    /// Off unless asked: by the flag, the environment or the saved setting, in that order; the
    /// environment can also turn a saved yes off for a run.
    #[test]
    fn the_vr_view_is_tried_only_when_asked_for() {
        assert!(!wanted(false, None, None), "nothing asked: the app starts as ever");
        assert!(!wanted(false, None, Some(&json!({"msaa": 4}))), "an older graphics.json has no choice");
        assert!(!wanted(false, None, Some(&json!({"vr": false}))));
        assert!(wanted(false, None, Some(&json!({"vr": true}))));
        assert!(wanted(true, None, Some(&json!({"vr": false}))), "--vr");
        assert!(wanted(true, Some("0"), None), "--vr over the environment");
        for yes in ["1", "true", "ON", " yes "] {
            assert!(wanted(false, Some(yes), None), "{yes}");
        }
        for no in ["0", "false", "Off", "no"] {
            assert!(!wanted(false, Some(no), Some(&json!({"vr": true}))), "{no} turns a saved yes off");
        }
    }

    /// A saved or environment value that is not a choice is not taken for one.
    #[test]
    fn a_value_that_is_not_a_choice_changes_nothing() {
        for junk in ["", "2", "maybe", "\u{0}", "yes please"] {
            assert!(!wanted(false, Some(junk), None), "{junk:?}");
            assert!(wanted(false, Some(junk), Some(&json!({"vr": true}))), "{junk:?} leaves the saved choice");
        }
        for saved in [json!({"vr": "true"}), json!({"vr": 1}), json!({"vr": null}), json!({"vr": [true]}), json!("vr"), json!(null)] {
            assert!(!wanted(false, None, Some(&saved)), "{saved}");
        }
    }

    /// A start that failed says what to do about it where the user can do something, and passes
    /// the runtime's own words on otherwise.
    #[test]
    fn a_failed_start_says_what_to_do() {
        use solidcraft_xr::Error;
        assert_eq!(Reason::of(&Error::NoRuntime("XR_ERROR_RUNTIME_UNAVAILABLE".into())), Reason::NoRuntime);
        assert_eq!(Reason::of(&Error::NoHeadset("XR_ERROR_FORM_FACTOR_UNAVAILABLE".into())), Reason::NoHeadset);
        assert_eq!(Reason::of(&Error::NoLoader("openxr_loader.dll".into())), Reason::NoLoader);
        assert_eq!(Reason::of(&Error::NoVulkan), Reason::NoVulkan);
        let other = Reason::of(&Error::NoFormat(vec![37, 44]));
        assert!(matches!(&other, Reason::Other(words) if words.contains("[37, 44]")), "{other:?}");
        assert!(other.text().contains("[37, 44]"), "the runtime's own words are passed on");
        // Each known reason has words of its own in the catalog.
        let known = [Reason::Software, Reason::NoLoader, Reason::NoRuntime, Reason::NoHeadset, Reason::NoVulkan];
        let texts: std::collections::BTreeSet<String> = known.iter().map(Reason::text).collect();
        assert_eq!(texts.len(), known.len(), "{texts:?}");
    }

    /// The buffers' sizes are what the shader reads: ten vectors for the eye, one matrix for
    /// the marks, seven numbers a vertex.
    #[test]
    fn uniforms_and_vertices_have_the_shaders_layout() {
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let u = eye_uniform(
            [egui::Color32::WHITE, egui::Color32::BLACK],
            axes,
            [-1.0, 1.0, 1.0, -1.0],
            true,
            false,
            [0.0, 1.6, 0.0],
            Some(-0.1),
            false,
            [0.8, 0.35, 16.0],
            Some([0.25, 0.5, 0.75, 0.625]),
            true,
            0.0,
        );
        assert_eq!(u.len() as u64, UNIFORM_SIZE);
        let float = |at: usize| f32::from_le_bytes([u[at], u[at + 1], u[at + 2], u[at + 3]]);
        assert_eq!((float(6 * 16 + 8), float(7 * 16 + 4), float(7 * 16 + 12)), (1.0, 1.6, -0.1), "floor known, eye and floor height");
        assert_eq!([float(9 * 16), float(9 * 16 + 4), float(9 * 16 + 8), float(9 * 16 + 12)], [0.25, 0.5, 0.75, 0.625], "the tool arc's band");
        assert_eq!(float(8 * 16 + 12), 1.0, "the model's depth runs reversed");
        let none = eye_uniform(
            [egui::Color32::WHITE; 2],
            axes,
            [-1.0, 1.0, 1.0, -1.0],
            true,
            false,
            [0.0; 3],
            Some(f64::NAN),
            false,
            [0.8, 0.35, 16.0],
            None,
            false,
            0.0,
        );
        assert_eq!(f32::from_le_bytes([none[104], none[105], none[106], none[107]]), 0.0, "a floor at no height is not drawn");
        assert_eq!(f32::from_le_bytes([none[140], none[141], none[142], none[143]]), 0.0, "the model's depth runs 0 near");
        assert_eq!(matrix_bytes(&[[0.0; 4]; 4]).len() as u64, MARK_UNIFORM_SIZE);
        let v = Vertex { position: [1.0, 2.0, 3.0], colour: [0.1, 0.2, 0.3, 1.0] };
        let bytes = mark_bytes(&[v, v]);
        assert_eq!(bytes.len() as u64, 2 * MARK_VERTEX);
        assert_eq!(f32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]), 2.0);
    }

    /// The light's direction turns with the model: toward the head in the room is the model's
    /// own direction toward it, whichever way the model is held.
    #[test]
    fn the_light_follows_the_head_into_the_model() {
        let turned = Transform { axes: solidcraft_vr::room::turn_about_vertical(std::f64::consts::FRAC_PI_2), ..Transform::MILLIMETRES };
        // The model's X points down the room's −Z: a head behind −Z sees the model's +X side.
        let back = model_direction(&turned, [0.0, 0.0, -1.0]);
        assert!((back[0] - 1.0).abs() < 1e-6 && back[1].abs() < 1e-6 && back[2].abs() < 1e-6, "{back:?}");
        assert_eq!(model_direction(&Transform::MILLIMETRES, [0.0, 1.0, 0.0]), [0.0, 1.0, 0.0]);
    }

    /// The floor's grid is drawn only over the rows that look below the horizon somewhere across
    /// the picture: the lower half looking level, more looking down, the rows up to where a rolled
    /// horizon is highest, none looking well up; any row on one's side or with no numbers.
    #[test]
    fn the_floors_grid_is_drawn_only_below_the_horizon() {
        let tangents = [-1.0, 1.0, 1.0, -1.0];
        let level = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(floor_rows(level, tangents, 100), Some(50));
        // Pitched by `a` (up positive): forward (0, sin a, −cos a), so back and up as below.
        let pitched = |a: f64| [[1.0, 0.0, 0.0], [0.0, a.cos(), a.sin()], [0.0, -a.sin(), a.cos()]];
        assert_eq!(floor_rows(pitched(-30f64.to_radians()), tangents, 100), Some(21), "looking down: from higher up");
        assert_eq!(floor_rows(pitched(60f64.to_radians()), tangents, 100), None, "looking well up: no floor in view");
        let rolled = |a: f64| [[a.cos(), a.sin(), 0.0], [-a.sin(), a.cos(), 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(floor_rows(rolled(30f64.to_radians()), tangents, 100), Some(21), "the horizon's high side");
        assert_eq!(floor_rows(rolled(100f64.to_radians()), tangents, 100), Some(0), "on its side: every row");
        assert_eq!(floor_rows([[f64::NAN; 3]; 3], tangents, 100), Some(0));
        assert_eq!(floor_rows(level, tangents, 0), None, "no rows");
    }

    /// The shader parses and validates, with the entry points the pipelines name: the backdrop,
    /// the floor and the model, and the controllers' marks (and the marks seen through what
    /// hides them: the handles on the model; and the lasers drawn over everything, with the
    /// controllers' stamp and the controllers seen through the model).
    #[test]
    fn the_shader_is_valid() {
        let module = wgpu::naga::front::wgsl::parse_str(SHADER).expect("the shader parses");
        let names: Vec<&str> = module.entry_points.iter().map(|e| e.name.as_str()).collect();
        let wanted = [
            "vs",
            "fs_floor",
            "fs_eye",
            "fs_eye_depth",
            "fs_eye_depth_ms",
            "vs_mark",
            "fs_mark",
            "vs_mark_over",
            "vs_mark_over_model",
            "fs_mark_over_model",
            "fs_mark_over_model_ms",
            "fs_mark_through",
            "vs_sign",
            "fs_sign",
            "vs_ctrl",
            "fs_ctrl",
            "fs_ctrl_shell",
            "fs_ctrl_through",
            "vs_ctrl_stamp",
            "fs_ctrl_stamp",
        ];
        assert_eq!(names, wanted);
        let flags = wgpu::naga::valid::ValidationFlags::all();
        let capabilities = wgpu::naga::valid::Capabilities::empty();
        wgpu::naga::valid::Validator::new(flags, capabilities).validate(&module).expect("the shader is valid");
    }

    /// VR that did not start says why, and keeps saying it.
    #[test]
    fn a_failed_start_keeps_saying_why() {
        let vr = Vr::failed(Reason::NoRuntime);
        assert_eq!(vr.status(), &Status::Failed(Reason::NoRuntime));
        assert!(vr.session.is_none() && vr.transform.is_none());
        // The start's notice carries the reason too, so a notice at start can't hide it.
        // (Its words come from the pending catalog, which tests don't load: the key stands in.)
        let note = vr.start_failure().expect("a failed start has a note for the start's notice");
        assert!(!note.is_empty());
    }

    /// A run without VR opens no session and says whether OpenXR is there, each finding in words
    /// of its own: "not found" names what is missing, the loader before the VR software.
    #[test]
    fn a_run_without_vr_says_whether_openxr_is_installed() {
        use solidcraft_xr::Found;
        let vr = Vr::off(Found::NoRuntime);
        assert_eq!(vr.status(), &Status::Off(Found::NoRuntime));
        assert!(!vr.has_session());
        assert!(!vr.runtime_device(), "the window made its own device: a lost one is replaced in-process");
        assert_eq!(vr.start_failure(), None, "VR not asked for adds nothing to the start's notice");
        let words = [Found::Ready, Found::NoLoader, Found::NoRuntime].map(off_words);
        assert_eq!(words[0], ("vr.status_off_found", None));
        assert_eq!(words[1], ("vr.status_not_found", Some("vr.reason_no_loader")), "the loader is the one the failed start names too");
        assert_eq!(words[2], ("vr.status_not_found", Some("vr.reason_not_installed")));
        // Every entry is in the catalogue, and "not found" has the place for what is missing.
        let catalogue: serde_json::Value =
            serde_json::from_str(include_str!("../../../assets/locales/pending/vr-viewer.json")).expect("the VR texts parse");
        for (text, reason) in words {
            let sentence = catalogue["en"][text].as_str().unwrap_or_default();
            assert!(!sentence.is_empty(), "{text}");
            assert_eq!(sentence.contains("{reason}"), reason.is_some(), "{text}: {sentence}");
            assert!(reason.is_none_or(|reason| catalogue["en"][reason].is_string()), "{reason:?}");
        }
        assert!(!off_text(Found::NoRuntime).is_empty());
    }

    /// The size (bytes) WGSL gives the struct `name` in `source`, as a uniform buffer holds it.
    pub(super) fn wgsl_struct_size(source: &str, name: &str) -> u64 {
        let module = wgpu::naga::front::wgsl::parse_str(source).expect("the shader parses");
        let mut layouter = wgpu::naga::proc::Layouter::default();
        layouter.update(module.to_ctx()).expect("the types lay out");
        let (handle, _) = module.types.iter().find(|(_, ty)| ty.name.as_deref() == Some(name)).unwrap_or_else(|| panic!("no struct {name}"));
        u64::from(layouter[handle].size)
    }

    /// The eye's uniform is as big as the shader's `U` (ten vectors since the tool arc's band was
    /// added), the marks' as its `M`, and the bytes written fill it exactly, also for poses,
    /// fields of view, floors and bands that are not numbers.
    #[test]
    fn the_eye_uniform_is_as_big_as_the_shader_reads_it() {
        assert_eq!(wgsl_struct_size(SHADER, "U"), UNIFORM_SIZE);
        assert_eq!(wgsl_struct_size(SHADER, "M"), MARK_UNIFORM_SIZE);
        assert_eq!(wgsl_struct_size(SHADER, "FM"), MARK_UNIFORM_SIZE, "the floor reads the marks' matrix");
        let nan = [f64::NAN; 3];
        let u = eye_uniform(
            [egui::Color32::TRANSPARENT; 2],
            [nan; 3],
            [f64::NAN, f64::INFINITY, -1e300, 0.0],
            false,
            true,
            nan,
            Some(f64::INFINITY),
            true,
            [f32::NAN; 3],
            Some([0.1, f32::NAN, 0.9, 0.9]),
            false,
            f32::NAN,
        );
        assert_eq!(u.len() as u64, UNIFORM_SIZE);
        let float = |at: usize| f32::from_le_bytes([u[at], u[at + 1], u[at + 2], u[at + 3]]);
        assert_eq!((float(6 * 16 + 8), float(7 * 16 + 12)), (0.0, 0.0), "an endless floor is no floor");
        assert_eq!((float(9 * 16), float(9 * 16 + 8)), (0.0, 0.0), "a band that is not a number blurs nothing");
        assert_eq!((float(6 * 16 + 4), float(6 * 16 + 12)), (1.0, 1.0), "the model and the real room flags");
    }

    /// The nearest joints are the ones with the least distance, however many there are and in
    /// whatever order they come; none asked for, none given; a distance that is not a number is
    /// never nearer than one that is.
    #[test]
    fn the_nearest_joints_are_chosen_without_sorting_them_all() {
        let items: Vec<(f64, u64)> = (0..1000u64).rev().map(|k| ((k as f64) * 0.5, k)).collect();
        let mut near: Vec<u64> = nearest(items.clone(), MAX_JOINTS).into_iter().map(|(_, k)| k).collect();
        near.sort();
        assert_eq!(near, (0..MAX_JOINTS as u64).collect::<Vec<_>>());
        assert!(nearest(items.clone(), 0).is_empty());
        assert_eq!(nearest(items[..3].to_vec(), MAX_JOINTS).len(), 3, "fewer than there is room for: all");
        let odd = vec![(f64::NAN, 1u64), (2.0, 2), (1.0, 3)];
        let mut kept: Vec<u64> = nearest(odd, 2).into_iter().map(|(_, k)| k).collect();
        kept.sort();
        assert_eq!(kept, [2, 3]);
    }

    /// A joint keeps its glyph's slot while it is shown, whatever the order the joints come in
    /// (nearest first changes as the head moves); a joint no longer shown frees its slot for the
    /// next new one; a repeated id or one past the slots gets none.
    #[test]
    fn a_joint_keeps_its_slot_while_it_is_shown() {
        let mut slots = JointSlots::default();
        assert_eq!(slots.assign(&[10, 20, 30]), [Some(0), Some(1), Some(2)]);
        assert_eq!(slots.assign(&[30, 10, 20]), [Some(2), Some(0), Some(1)], "the head moved: same slots");
        assert_eq!(slots.assign(&[30, 40, 10]), [Some(2), Some(1), Some(0)], "20 went: 40 takes its slot");
        assert_eq!(slots.assign(&[30, 30, 10]), [Some(2), None, Some(0)], "named twice: one slot");
        let many: Vec<u64> = (100..100 + MAX_JOINTS as u64 + 5).collect();
        let given = slots.assign(&many);
        assert_eq!(given.iter().flatten().count(), MAX_JOINTS, "never more than there are slots");
        let mut distinct: Vec<usize> = given.iter().flatten().copied().collect();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), MAX_JOINTS, "each slot once");
        assert!(slots.assign(&[]).is_empty() && slots.ids.iter().all(Option::is_none), "none shown: all free");
    }

    /// Belt Save on a design that has no file yet or with moved parts not captured, and Close on
    /// one with unsaved changes, would only ask on the desktop's screen: refused in the headset
    /// with a reason; Save of a saved design and Close of an unchanged one are not.
    #[test]
    fn belt_save_without_a_file_and_close_with_changes_are_refused() {
        // Save with no file saves under an automatic name in the headset, no longer refused.
        assert_eq!(belt_refusal(belt::Act::Save, false), None);
        assert_eq!(belt_refusal(belt::Act::Save, true), Some("vr.belt_save_moved"));
        // Close with changes is asked in the headset (`SaveQuestion`), no longer refused.
        assert_eq!(belt_refusal(belt::Act::Close, false), None);
        assert_eq!(belt_refusal(belt::Act::Close, true), None);
        for act in [belt::Act::PutBack, belt::Act::NewDesign, belt::Act::Passthrough] {
            assert_eq!(belt_refusal(act, true), None, "{act:?}");
        }
        // Every refusal has its words in the catalogue, in every language there.
        let catalogue: serde_json::Value =
            serde_json::from_str(include_str!("../../../assets/locales/pending/vr-pick.json")).expect("the VR texts parse");
        let languages = catalogue.as_object().expect("languages");
        for key in ["vr.belt_save_moved", "vr.explode_moved"] {
            for (language, words) in languages {
                assert!(words[key].as_str().is_some_and(|w| !w.is_empty()), "{language}: {key}");
            }
        }
    }

    /// In a design with no file and unsaved changes, belt Save and Close change nothing and ask
    /// nothing on the desktop: no Save As, no question about closing, the design still open.
    #[test]
    fn belt_save_and_close_refused_leave_the_design_as_it_was() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 10, "width": 10, "height": 10})).unwrap();
        assert!(h.app.session.path.is_none() && h.app.session.is_dirty());
        let state = belt::State {
            designs: vec!["Design".into()],
            active: 0,
            passthrough: false,
            passthrough_offered: false,
            files: None,
            pictures: false,
            exports: false,
            reference: false,
        };
        let (uid, revision) = (h.app.session.uid, h.app.session.revision);
        let mut put_back = false;
        // Save with no file: saved under its own name (the designs folder's host picker decides
        // where; with none, as here, nothing is written). The harness's own picker is taken away:
        // its answer would wait for the next frame, and a close is not asked while one waits.
        h.app.services.pick_save = None;
        belt_do(&mut h.app, belt::Act::Save, &state, &mut put_back);
        // Close asks (the headset's own question answers it, `SaveQuestion`): nothing closed yet.
        let said = belt_do(&mut h.app, belt::Act::Close, &state, &mut put_back);
        assert_eq!(said, "");
        assert_eq!(h.app.docs.closing, Some(0), "the question waits");
        assert!(h.app.session.path.is_none() && h.app.session.is_dirty());
        assert_eq!((h.app.session.uid, h.app.session.revision), (uid, revision), "the same design, unchanged");
    }

    /// A controller's shell fades to glass and back in its time, never past where it goes, and
    /// numbers that are not ones move nothing out of its range.
    #[test]
    fn a_controllers_shell_fades_at_its_pace_and_stops_where_it_goes() {
        let full = SHELL_FADE;
        assert_eq!(shell_toward(1.0, SHELL_HELD, full), SHELL_HELD, "all the way in its time");
        assert_eq!(shell_toward(1.0, SHELL_HELD, full * 10.0), SHELL_HELD, "and no further");
        let half = shell_toward(1.0, SHELL_HELD, full / 2.0);
        assert!((half - (1.0 + SHELL_HELD) / 2.0).abs() < 1e-6, "{half}");
        assert_eq!(shell_toward(half, 1.0, full), 1.0, "back to solid");
        assert_eq!(shell_toward(f32::NAN, 1.0, 0.01), 1.0, "a shell that is not a number is where it goes");
        assert_eq!(shell_toward(0.5, 1.0, f64::NAN), 0.5, "a time that is not a number moves nothing");
        // The hand at the open Browser menu is clearer than one holding the model, whatever else
        // it holds, and fades there and back at the same pace.
        assert_eq!([shell_to(false, false), shell_to(false, true)], [1.0, SHELL_HELD]);
        assert_eq!([shell_to(true, false), shell_to(true, true)], [browser_menu::SHELL; 2]);
        const { assert!(browser_menu::SHELL < SHELL_HELD && browser_menu::SHELL > 0.0) };
        let mut shell = 1.0;
        for _ in 0..100 {
            let next = shell_toward(shell, shell_to(true, false), 0.011);
            assert!(next <= shell && next >= browser_menu::SHELL, "{next}");
            shell = next;
        }
        assert_eq!(shell, browser_menu::SHELL, "see-through within a second");
        assert_eq!(shell_toward(shell, shell_to(false, false), full * 2.0), 1.0, "and solid again once the menu closed");
    }

    /// The headset taken off (the session waiting) lets go of everything as ending the session
    /// does: the belt and the Browser's window are no longer held or pressed, the menu and the
    /// tool arc are shut, and what the rays lit goes out on the desktop too.
    #[test]
    fn taking_the_headset_off_lets_go_of_everything() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        let mut vr = Vr::blank(Status::Running);
        vr_pick::light(&mut h.app, &mut vr.pointer.lit, vec!["Lit".into()]);
        assert_eq!(h.app.viewport.hover_bodies, ["Lit"]);
        vr.window_pressed = [true, true];
        vr.window_hover = [Some(([0.5, 0.5], 1.0)), None];
        vr.belt.held = Some(belt::Held::by(1));
        vr.arc = Some(open_arc());
        vr.options.hover = [None, Some(([0.2, 0.3], 0.6))];
        vr.options.pressed = [false, true];
        vr.let_go(&mut h.app);
        assert_eq!(vr.window_pressed, [false, false]);
        assert_eq!(vr.window_hover, [None, None]);
        assert!(!vr.options.on(0) && !vr.options.on(1), "nor the Options window");
        assert!(vr.belt.held.is_none());
        assert!(vr.arc.is_none(), "the tool arc is gone, taking nothing");
        assert!(!solidcraft_ui_egui::vr_tools::dialog_open(&h.app), "and started nothing");
        assert!(h.app.viewport.hover_bodies.is_empty(), "the lit part went out");
        assert_eq!(vr.status(), &Status::Running, "only let go: the session goes on");
    }

    /// The offer to recover unsaved designs (a start after SolidCraft was closed without saving)
    /// opens the belt's window on the tools, where its card is, as a dialog opening does; once:
    /// turned away while it waits, the window stays so, and a dialog opening still turns it.
    #[test]
    fn the_recovery_offer_turns_the_belts_window_to_the_tools() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let mut vr = Vr::blank(Status::Running);
        vr.asked.turn(&h.app, &mut vr.belt);
        assert!(!vr.belt.window, "nothing asks");
        h.app.recoverable = vec![solidcraft_engine::recovery::Entry { id: "a".into(), path: None, name: "Bracket".into(), saved_at: 0, features: 3 }];
        vr.asked.turn(&h.app, &mut vr.belt);
        assert!(vr.belt.window && vr.belt.shows == belt::Shows::Tools, "the offer opened the window on the tools");
        vr.belt.shows = belt::Shows::Browser;
        vr.asked.turn(&h.app, &mut vr.belt);
        assert_eq!(vr.belt.shows, belt::Shows::Browser, "turned away while it waits: it stays so");
        h.app.start("solid.fillet");
        h.settle();
        vr.asked.turn(&h.app, &mut vr.belt);
        assert_eq!(vr.belt.shows, belt::Shows::Tools, "a dialog opening still turns it");
        // Answered, then offered again: it turns again.
        solidcraft_ui_egui::recovery_ui::choose(&mut h.app, solidcraft_ui_egui::recovery_ui::Choice::Later);
        vr.belt.shows = belt::Shows::Browser;
        vr.belt.window = false;
        vr.asked.turn(&h.app, &mut vr.belt);
        assert!(!vr.belt.window, "nothing new asks");
        h.app.recoverable = vec![solidcraft_engine::recovery::Entry { id: "b".into(), path: None, name: "Lid".into(), saved_at: 0, features: 1 }];
        vr.asked.turn(&h.app, &mut vr.belt);
        assert!(vr.belt.window && vr.belt.shows == belt::Shows::Tools);
    }

    /// The belt's Options bubble, by its place.
    fn options_spot() -> belt::Spot {
        belt::Spot::Group(belt::GROUPS.iter().position(|g| *g == belt::Group::Options).expect("Options is on the belt"))
    }

    /// A head 1.6 m up at the room's middle, and the way its back points when it looks down −Z
    /// and down −X.
    const HEAD: [f64; 3] = [0.0, 1.6, 0.0];
    const LOOKS_NORTH: [f64; 3] = [0.0, 0.0, 1.0];
    const LOOKS_WEST: [f64; 3] = [1.0, 0.0, 0.0];

    /// Options on the belt opens its window (lit on the belt, the belt's own window untouched)
    /// in front of the head, at the reading distance and a little below the eyes, facing them,
    /// its long side level, once the head is tracked. It stays where it was put as the head
    /// turns; Options taken again brings it back in front. Closed (its close button), it stands
    /// nowhere, lets go of the hands on it and takes no ray.
    #[test]
    fn options_opens_its_window_in_front_where_it_stays_until_closed() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        let mut vr = Vr::blank(Status::Running);
        // The belt at the bottom (at the top, it stands lower: the test after this).
        vr.belt.at = Some(belt::BeltPlace::Bottom);
        let state = belt::State::default();
        let mut put_back = false;
        assert_eq!(belt_act(&mut h.app, &mut vr.belt, options_spot(), 0, &state, None, &mut put_back), "");
        assert!(vr.belt.options && !vr.belt.window, "its own window, not the belt's");
        // No head yet: it waits for one.
        vr.options.stand(&mut h.app, &mut vr.belt, None, None);
        assert!(vr.options.place().is_none() && vr.belt.summon_options);
        vr.options.stand(&mut h.app, &mut vr.belt, Some(HEAD), Some(LOOKS_NORTH));
        let place = *vr.options.place().expect("put in front");
        assert!(!vr.belt.summon_options);
        let ahead = -place.middle[2];
        assert!((ahead - options::DISTANCE).abs() < 1e-9 && place.middle[0].abs() < 1e-9, "{place:?}");
        assert!((HEAD[1] - place.middle[1] - options::BELOW).abs() < 1e-9, "below the eyes: {place:?}");
        assert!(place.right[1].abs() < 1e-9 && place.right[0] > 0.99, "level, to the user's right: {place:?}");
        assert!(place.up[1] > 0.9 && place.up[2] < 0.0, "upright, its top leaning away: its face turned up to the eyes: {place:?}");
        // The eyes look at its middle straight on.
        let to = [0, 1, 2].map(|k| place.middle[k] - HEAD[k]);
        let far = to.iter().map(|v| v * v).sum::<f64>().sqrt();
        let (on, t) = vr.options.hit(HEAD, to.map(|v| v / far)).expect("the eyes' ray meets it");
        let window_frame::On::Content(uv) = on else { panic!("on its content: {on:?}") };
        assert!((uv[0] - 0.5).abs() < 1e-9 && (uv[1] - 0.5).abs() < 1e-9 && (t - far).abs() < 1e-9, "{uv:?} {t}");
        // The head turns: it stays.
        vr.options.stand(&mut h.app, &mut vr.belt, Some(HEAD), Some(LOOKS_WEST));
        assert_eq!(vr.options.place(), Some(&place), "it stays put in the room");
        // Options again: in front of where the head looks now.
        belt_act(&mut h.app, &mut vr.belt, options_spot(), 0, &state, None, &mut put_back);
        assert!(vr.belt.options, "taken again it stays open");
        vr.options.stand(&mut h.app, &mut vr.belt, Some(HEAD), Some(LOOKS_WEST));
        let again = *vr.options.place().expect("still open");
        assert!((again.middle[0] + options::DISTANCE).abs() < 1e-9 && again.middle[2].abs() < 1e-9, "brought back in front: {again:?}");
        // A hand on it, then the close button.
        vr.options.hover = [Some(([0.5, 0.5], 0.6)), None];
        vr.options.pressed = [true, false];
        assert!(vr.options.on(0) && !vr.options.on(1));
        vr.belt.options = false;
        vr.options.stand(&mut h.app, &mut vr.belt, Some(HEAD), Some(LOOKS_WEST));
        assert!(vr.options.place().is_none());
        assert!(!vr.options.on(0), "let go of the hand on it");
        assert_eq!(vr.options.hit(HEAD, [-1.0, 0.0, 0.0]), None, "closed, it takes no ray");
        // Opened again: in front once more.
        belt_act(&mut h.app, &mut vr.belt, options_spot(), 0, &state, None, &mut put_back);
        vr.options.stand(&mut h.app, &mut vr.belt, Some(HEAD), Some(LOOKS_NORTH));
        assert_eq!(vr.options.place(), Some(&place));
    }

    /// The left menu button shows the context menu: the Options window, small, to the left of
    /// straight ahead, on the context's rows. That press is no menu button to anything else, and
    /// while the menu shows the left stick is its own: it steps through the rows and changes
    /// the one it is on, which is set as live tuning at once. The button again puts it away,
    /// and the window is closed as it was. Held open, the tool arc keeps the button.
    #[test]
    fn the_left_menu_button_shows_the_context_menu_and_puts_it_away() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        let mut vr = Vr::blank(Status::Running);
        vr.belt.at = Some(belt::BeltPlace::Bottom);
        let left = |menu: bool, stick: [f32; 2]| [HandInput { menu, stick, ..HandInput::NONE }, HandInput::NONE];
        // (A ray on the menu's window throughout, until told otherwise.)
        let nothing = context_menu::Around { on_options: true, ..context_menu::Around::default() };
        let (hands, asked) = vr.context_menu.read(&mut h.app, left(true, [0.0; 2]), nothing, 1.0);
        assert!(asked.tick && !hands[0].menu && h.app.services.vr_context.shown, "shown, and the press taken");
        assert_eq!(h.app.services.vr_context.context, "picker");
        assert!(h.app.services.vr_context.rows.len() >= 3 && h.app.services.vr_context.contexts.len() == 5);
        vr.options.stand(&mut h.app, &mut vr.belt, Some(HEAD), Some(LOOKS_NORTH));
        let place = *vr.options.place().expect("it stands");
        assert!(vr.options.context_shown() && vr.belt.options);
        assert!(place.middle[0] < -0.25 && place.middle[2] < -0.4, "ahead, to the left: {place:?}");
        assert!((place.width - f64::from(options::CONTEXT_POINTS.x) * options::POINT).abs() < 1e-9, "at its own size: {place:?}");
        // Held: nothing more. The stick down: the next row, and no stick to the rest.
        let (hands, _) = vr.context_menu.read(&mut h.app, left(true, [0.0, -1.0]), nothing, 1.02);
        assert!(!hands[0].menu && hands[0].stick == [0.0; 2] && h.app.services.vr_context.shown);
        assert_eq!(h.app.services.vr_context.focus, 1);
        // No ray on its window: the stick is not the menu's, and goes on to the rest.
        vr.context_menu.read(&mut h.app, left(false, [0.0; 2]), nothing, 1.03);
        let away = context_menu::Around { on_options: false, ..nothing };
        let (hands, _) = vr.context_menu.read(&mut h.app, left(false, [0.0, -1.0]), away, 1.035);
        assert!(hands[0].stick == [0.0, -1.0] && h.app.services.vr_context.focus == 1, "{:?}", hands[0].stick);
        // Across on a number: changed, and set as live tuning.
        vr.context_menu.read(&mut h.app, left(false, [0.0; 2]), nothing, 1.04);
        let row = h.app.services.vr_context.rows.len() - 1;
        h.app.services.vr_context.focus = row;
        let (name, before) = (h.app.services.vr_context.rows[row].key.clone(), h.app.services.vr_context.rows[row].value);
        vr.context_menu.read(&mut h.app, left(false, [1.0, 0.0]), nothing, 1.1);
        let after = h.app.services.vr_context.rows[row].value;
        assert!(after > before, "{before} {after}");
        let tuned = solidcraft_vr::tune::known().into_iter().find(|(known, _, _)| *known == name).map(|(_, _, now)| now);
        assert_eq!(tuned, Some(after), "{name}");
        solidcraft_vr::tune::set(&name, None);
        // The button again: away, what was changed to be written, the window closed as it was.
        vr.context_menu.read(&mut h.app, left(false, [0.0; 2]), nothing, 1.12);
        let (hands, asked) = vr.context_menu.read(&mut h.app, left(true, [0.0; 2]), nothing, 1.14);
        assert!(asked.write && !hands[0].menu && !h.app.services.vr_context.shown);
        vr.options.stand(&mut h.app, &mut vr.belt, Some(HEAD), Some(LOOKS_NORTH));
        assert!(vr.options.place().is_none() && !vr.belt.options && !vr.options.context_shown());
        // With the tool arc held open the button is the arc's.
        vr.context_menu.read(&mut h.app, left(false, [0.0; 2]), nothing, 2.0);
        let held = context_menu::Around { arc_held: true, ..nothing };
        let (hands, _) = vr.context_menu.read(&mut h.app, left(true, [0.3, 0.0]), held, 2.02);
        assert!(hands[0].menu && hands[0].stick == [0.3, 0.0] && !h.app.services.vr_context.shown);
    }

    /// Each hand's ray ends in a small glass ball, drawn as the grab sphere is: where the ray
    /// stops, else at its free end, in the line's colour (pressed while the trigger is held), 4 mm
    /// across near the head; the hand on the tool arc has it where its bent ray ends by the card.
    /// A hand with no ray has none.
    #[test]
    fn each_ray_ends_in_a_small_ball_in_its_colour() {
        let style = Style { body: [0.5; 3], body_held: [0.6; 3], ray: [0.0, 0.5, 1.0], ray_pressed: [0.8, 0.9, 1.0] };
        let ahead = |x: f64| HandInput { aim: Some(Pose { position: [x, 1.4, 0.0], ..Pose::IDENTITY }), ..HandInput::NONE };
        let hands = [ahead(-0.2), ahead(0.2)];
        let head = Some([0.0, 1.6, 0.0]);
        let [left, right] = ray_end_looks(&hands, [[false, false], [false, true]], [Some(0.3), None], 3.0, head, None, &style);
        let (left, right) = (left.expect("the left ray's ball"), right.expect("the right ray's ball"));
        assert!(between(left.centre, [-0.2, 1.4, -0.3]) < 1e-9, "where it stops: {:?}", left.centre);
        assert!(between(right.centre, [0.2, 1.4, -3.0]) < 1e-9, "at the free end: {:?}", right.centre);
        assert_eq!((left.colour, right.colour), (style.ray, style.ray_pressed), "the line's colour, pressed too");
        assert!((left.radius - 0.002).abs() < 1e-12, "4 mm across near the head");
        assert!(right.radius > left.radius, "bigger far off, as big to the eye");
        assert_eq!(
            (left.alpha, left.power),
            (solidcraft_vr::grab_sphere::RIM_ALPHA, solidcraft_vr::grab_sphere::RIM_POWER),
            "glass, as the grab sphere"
        );
        // The right hand on the tool arc: its straight ray taken, its ball by the card.
        let card = [0.1, 1.45, -0.2];
        let on_arc = [hands[0], HandInput::NONE];
        let [_, arc] = ray_end_looks(&on_arc, [[false; 2]; 2], [None; 2], 3.0, head, Some((1, card)), &style);
        let lifted = marks::bent_end(card, [0.0, 1.6, 0.0]);
        assert!(arc.is_some_and(|look| between(look.centre, lifted) < 1e-12));
        assert_eq!(ray_end_looks(&[HandInput::NONE; 2], [[false; 2]; 2], [None; 2], 3.0, head, None, &style), [None, None]);
    }

    /// With the belt at the top (the default), Options opens in front at the same distance but
    /// lower, facing the eyes, its top edge below the belt's box and a row of items hanging from
    /// it (a second row, five open designs or more, comes over its title, drawn in front of it);
    /// at the bottom, where it did.
    #[test]
    fn options_opens_below_a_belt_at_the_top() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        let mut vr = Vr::blank(Status::Running);
        let state = belt::State::default();
        let mut put_back = false;
        let set = solidcraft_ui_egui::vr_settings::VrSettings::default();
        assert_eq!(set.belt_place, belt::BeltPlace::Top);
        vr.belt.open = Some(1);
        let layout = vr.belt.place(HEAD, LOOKS_NORTH, set.belt_place, 0.4, 0.35, 0.6, 0.045, 4, [None, None], (0.42, set.browser_side));
        belt_act(&mut h.app, &mut vr.belt, options_spot(), 0, &state, None, &mut put_back);
        vr.options.stand(&mut h.app, &mut vr.belt, Some(HEAD), Some(LOOKS_NORTH));
        let place = *vr.options.place().expect("put in front");
        assert!((-place.middle[2] - options::DISTANCE).abs() < 1e-9 && (HEAD[1] - place.middle[1] - options::BELOW_TOP).abs() < 1e-9, "{place:?}");
        assert!(place.up[1] > 0.9 && place.up[2] < 0.0, "its face turned up to the eyes: {place:?}");
        // Seen from the eyes, its top edge is below the belt's lowest bubble.
        let angle = |p: [f64; 3]| (p[1] - HEAD[1]).atan2(-p[2]).to_degrees();
        let top_edge = angle([0, 1, 2].map(|k| place.middle[k] + place.up[k] * place.height * 0.5));
        let lowest = layout.groups.iter().chain(&layout.items).map(|p| angle(*p)).fold(f64::INFINITY, f64::min);
        let bubble = (layout.bubble * 0.5).atan2(0.35).to_degrees();
        assert!(top_edge < lowest - bubble, "{top_edge}° under the belt's lowest bubble at {lowest}°");
        // With the belt at the bottom, it opens where it always did.
        assert!((options::below(belt::BeltPlace::Bottom) - options::BELOW).abs() < 1e-12);
    }

    /// File › Open asks the file window (`vr_files`) for a design, the request the belt's, of the
    /// hand that took Open; the design chosen there opens through the app's own Open
    /// (`file_load`, beside the frames), that hand saying so, and Open again while it opens is
    /// refused. Export… lists the kinds of file in place of File's items until a group is taken;
    /// cancelled, the window's request is let go of and nothing opens.
    #[test]
    fn belt_open_asks_the_file_window_and_the_design_chosen_there_opens() {
        use solidcraft_ui_egui::vr_files;
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        let mut vr = Vr::blank(Status::Running);
        let dir = std::env::temp_dir().join(format!("solidcraft-belt-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        std::fs::write(dir.join("Bracket.sc"), "{}").expect("written");
        let place = vr_files::Place { kind: vr_files::Kind::Designs, label: "vr.files_place_designs", path: dir.clone() };
        h.app.services.vr_files = vr_files::Shared::new(vec![place], true);
        vr_files::install(&mut h.app.services);
        vr_files::set_active(&h.app, true);
        let file = belt::GROUPS.iter().position(|g| *g == belt::Group::File).expect("File");
        let state = belt::State::default();
        let item = |act| belt::items(belt::Group::File, &state).iter().position(|i| i.act == act).expect("an item of File's");
        let mut put_back = false;
        // Cancelled: nothing opens.
        vr.belt.open = Some(file);
        assert_eq!(belt_act(&mut h.app, &mut vr.belt, belt::Spot::Item(item(belt::Act::Open)), 0, &state, None, &mut put_back), "");
        let serial = vr_files::asked(&h.app).expect("the window is asked");
        assert_eq!(vr.belt.asked_files, Some((serial, 0)));
        vr_files::cancel(&h.app);
        h.frame();
        assert!(belt_opened(&h.app, &mut vr.belt).is_none() && vr.belt.opening.is_none());
        assert!(vr_files::take_picked(&h.app).is_some_and(|p| p.serial == serial && p.paths.is_empty()));
        // Chosen: it opens, the hand that took Open saying so.
        vr.belt.open = Some(file);
        let said = belt_act(&mut h.app, &mut vr.belt, belt::Spot::Item(item(belt::Act::Open)), 1, &state, None, &mut put_back);
        assert_eq!(said, "");
        assert!(vr.belt.open.is_none(), "the group closes");
        let serial = vr_files::asked(&h.app).expect("the window is asked");
        assert_eq!(vr.belt.asked_files, Some((serial, 1)));
        let path = dir.join("Bracket.sc").to_string_lossy().into_owned();
        h.app.services.vr_files.answer(serial, vec![path.clone()], None);
        h.frame();
        let (hand, said) = belt_opened(&h.app, &mut vr.belt).expect("opening");
        assert_eq!(hand, 1);
        assert!(said.contains("Bracket"), "{said}");
        let opening = vr.belt.opening.as_ref().expect("opening");
        assert_eq!((opening.hand, opening.path.as_str(), opening.name.as_str()), (1, path.as_str(), "Bracket"));
        assert!(!h.app.file_load.idle(), "the app's Open has the file");
        // Open again while it opens is refused, and asks nothing.
        vr.belt.open = Some(file);
        let busy = belt_act(&mut h.app, &mut vr.belt, belt::Spot::Item(item(belt::Act::Open)), 0, &state, None, &mut put_back);
        assert!(busy.contains("Bracket") && vr_files::asked(&h.app).is_none(), "{busy}");
        // Export… lists the kinds of file; a group taken shows File's own items again.
        vr.belt.open = Some(file);
        belt_act(&mut h.app, &mut vr.belt, belt::Spot::Item(item(belt::Act::Export)), 0, &state, None, &mut put_back);
        assert!(vr.belt.exports && vr.belt.open == Some(file), "the group stays open on the kinds of file");
        belt_act(&mut h.app, &mut vr.belt, belt::Spot::Group(file), 0, &state, None, &mut put_back);
        assert!(!vr.belt.exports);
        h.app.file_load.cancel();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file the file window chose to save is news once it is written since it was chosen (its
    /// name and folder said), or once the app refused it (the status line's reason, a status that
    /// was there before not counting), and is let go of silently after a while; while the app is
    /// still at work on files nothing is said.
    #[test]
    fn a_file_chosen_to_save_is_news_once_written_or_refused() {
        solidcraft_ui_egui::i18n::install();
        let dir = std::env::temp_dir().join(format!("solidcraft-file-wait-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let path = dir.join("Bracket.stl");
        let before = Some(("Saved".to_string(), 1.0, false));
        let wait = FileWait { hand: 1, path: path.to_string_lossy().into_owned(), status: before.clone(), started: 10.0, since: std::time::SystemTime::now(), looked: 10.0 };
        assert_eq!(file_news(&wait, false, before.as_ref(), 11.0), None, "not there yet");
        std::fs::write(&path, "solid").expect("written");
        assert_eq!(file_news(&wait, true, before.as_ref(), 11.0), None, "the app still at it");
        let written = file_news(&wait, false, before.as_ref(), 11.0).expect("news");
        assert!(written.as_ref().is_ok_and(|w| w.contains("Bracket.stl")), "{written:?}");
        let _ = std::fs::remove_file(&path);
        let refused = Some(("The design has no bodies to export".to_string(), 2.0, true));
        assert_eq!(file_news(&wait, false, refused.as_ref(), 11.0), Some(Err("The design has no bodies to export".to_string())));
        let error_before = FileWait { status: refused.clone(), ..wait.clone() };
        assert_eq!(file_news(&error_before, false, refused.as_ref(), 11.0), None, "a refusal from before is not this file's");
        assert_eq!(file_news(&wait, true, before.as_ref(), 10.0 + FILE_WAIT_SECONDS + 1.0), Some(Err(String::new())), "let go of");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// File › Picture lists the picture files of its folder in place of File's items, and a pick
    /// places that picture in the design as a canvas: behind the model as the head sees it (from
    /// in front: on the Front plane, past the model's far side), one undo step.
    #[test]
    fn belt_picture_lists_the_pictures_and_a_pick_places_one_behind_the_model() {
        // A 2 × 1 picture.
        const PNG: [u8; 72] = [
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 1, 8, 2, 0, 0, 0, 123, 64, 232, 221, 0, 0, 0, 15, 73, 68, 65,
            84, 120, 218, 99, 60, 33, 39, 199, 192, 192, 0, 0, 5, 204, 1, 6, 252, 243, 229, 147, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", serde_json::json!({"length": 40, "width": 20, "height": 100})).expect("a box");
        let mut vr = Vr::blank(Status::Running);
        let dir = std::env::temp_dir().join(format!("solidcraft-belt-picture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = belt::GROUPS.iter().position(|g| *g == belt::Group::File).expect("File");
        vr.belt.open = Some(file);
        assert_eq!(belt_list_pictures(&mut vr.belt, std::slice::from_ref(&dir)), solidcraft_ui_text::tr("vr.belt_no_pictures"));
        std::fs::write(dir.join("Bottle front.PNG"), PNG).expect("written");
        std::fs::write(dir.join("Notes.txt"), "no picture").expect("written");
        assert_eq!(belt_list_pictures(&mut vr.belt, std::slice::from_ref(&dir)), "");
        assert!(vr.belt.pictures && vr.belt.open == Some(file), "the list is File › Picture's, the group still open");
        let state = belt::State { files: vr.belt.files.as_ref().map(|f| f.iter().map(|f| f.name.clone()).collect()), pictures: true, ..belt::State::default() };
        assert_eq!(belt::items(belt::Group::File, &state).iter().map(|i| (i.act, i.words.as_str())).collect::<Vec<_>>(), [(belt::Act::PictureFile(0), "Bottle front")]);
        let mut put_back = false;
        let undo = h.app.session.undo.len();
        let said = belt_act(&mut h.app, &mut vr.belt, belt::Spot::Item(0), 1, &state, Some([0.0, -3.0, 0.5]), &mut put_back);
        assert_eq!(said, solidcraft_ui_text::format("vr.belt_picture_placed", &[("name", "Bottle front")]));
        assert!(vr.belt.files.is_none() && vr.belt.open.is_none(), "the list closes");
        assert_eq!(h.app.session.undo.len(), undo + 1, "one undo step");
        let doc = &h.app.session.doc;
        let canvas = doc.canvases.first().expect("the picture is in the design");
        let (vals, _) = doc.param_values();
        let plane = doc.canvas_plane(&vals, canvas, &h.app.session.model.state()).expect("its plane");
        let corners = canvas.world_corners(&plane);
        let bodies = solidcraft_ui_egui::viewport::shown_bodies_bounds(&h.app);
        use solidcraft_engine::geom::PlaneGeom as _;
        assert!(plane.normal().y < -0.99, "on the Front plane: {:?}", plane.normal());
        assert!(corners.iter().all(|c| c.y > bodies.max.y), "behind the model as seen from in front: {corners:?} {bodies:?}");
        let middle = (corners[0] + corners[2]) * 0.5;
        let centre = (bodies.min + bodies.max) * 0.5;
        assert!((middle.x - centre.x).abs() < 1e-6 && (middle.z - centre.z).abs() < 1e-6, "its middle behind the model's: {middle:?} {centre:?}");
        assert!((canvas.width - 150.0).abs() < 1e-6 && !canvas.flip, "width {} flip {}", canvas.width, canvas.flip);
        assert!(h.app.services.vr_reference.open, "the reference view is asked for");
        // From the right it stands past the model's far side on the Right plane; from above,
        // under the model on the ground plane.
        let file = belt::picture_files(std::slice::from_ref(&dir), belt::MAX_ITEMS).into_iter().next().expect("the picture file");
        for (from, axis) in [([3.0, 0.2, 0.5], 0), ([0.2, -0.3, 4.0], 2)] {
            let said = belt_place_picture(&mut h.app, &file, Some(from));
            assert_eq!(said, solidcraft_ui_text::format("vr.belt_picture_placed", &[("name", "Bottle front")]));
            let doc = &h.app.session.doc;
            let canvas = doc.canvases.last().expect("the picture is in the design");
            let (vals, _) = doc.param_values();
            let plane = doc.canvas_plane(&vals, canvas, &h.app.session.model.state()).expect("its plane");
            let corners = canvas.world_corners(&plane);
            let least = [bodies.min.x, bodies.min.y, bodies.min.z][axis];
            assert!(corners.iter().all(|c| [c.x, c.y, c.z][axis] < least), "behind the model as seen along {from:?}: {corners:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Options window is drawn as sharp as the belt's (its pixels a point), its picture of
    /// its shape, and stands about 50° across: read without turning far.
    #[test]
    fn the_options_window_is_sharp_and_fits_in_view() {
        let d = options::Options::drawable();
        assert_eq!(d.pixels_per_point, panel::PIXELS_PER_POINT, "fits in the most pixels a side");
        let place = options::Place::in_front(HEAD, LOOKS_NORTH, d.points).expect("a place");
        let picture = f64::from(d.pixels[0]) / f64::from(d.pixels[1]);
        assert!((place.width / place.height - picture).abs() < 0.01, "{place:?} {d:?}");
        let across = 2.0 * (place.width * 0.5).atan2(options::DISTANCE).to_degrees();
        assert!((40.0..=60.0).contains(&across), "{across}°");
    }

    /// A ray meets the Options window only on its face: at its corners, not past its edges, not
    /// from behind it, not pointing away; a head looking straight up or down, or not a number,
    /// puts it nowhere.
    #[test]
    fn a_ray_meets_the_options_window_only_on_its_face() {
        let place = options::Place::in_front(HEAD, LOOKS_NORTH, options::POINTS).expect("a place");
        let point = |across: f64, down: f64| {
            [0, 1, 2].map(|k| place.middle[k] + place.right[k] * (across - 0.5) * place.width - place.up[k] * (down - 0.5) * place.height)
        };
        let ray_to = |from: [f64; 3], to: [f64; 3]| {
            let d = [0, 1, 2].map(|k| to[k] - from[k]);
            let l = d.iter().map(|v| v * v).sum::<f64>().sqrt();
            d.map(|v| v / l)
        };
        for (across, down) in [(0.01, 0.01), (0.99, 0.01), (0.99, 0.99), (0.01, 0.99), (0.25, 0.75)] {
            let (uv, _) = place.hit(HEAD, ray_to(HEAD, point(across, down))).expect("on its face");
            assert!((uv[0] - across).abs() < 1e-9 && (uv[1] - down).abs() < 1e-9, "{across} {down}: {uv:?}");
        }
        for (across, down) in [(-0.01, 0.5), (1.01, 0.5), (0.5, -0.01), (0.5, 1.01)] {
            assert_eq!(place.hit(HEAD, ray_to(HEAD, point(across, down))), None, "{across} {down}: past its edge");
        }
        let behind = [0.0, 1.5, -2.0];
        assert_eq!(place.hit(behind, ray_to(behind, place.middle)), None, "seen from behind");
        assert_eq!(place.hit(HEAD, [0.0, 0.0, 1.0]), None, "pointing away");
        assert_eq!(options::Place::in_front(HEAD, [0.0, 1.0, 0.0], options::POINTS), None, "looking straight down");
        assert_eq!(options::Place::in_front([f64::NAN, 1.6, 0.0], LOOKS_NORTH, options::POINTS), None);
        assert_eq!(place.hit([f64::NAN; 3], [0.0, 0.0, -1.0]), None);
    }

    /// Of the belt, its window and the Options window, the nearest along the ray takes it.
    #[test]
    fn the_nearest_of_the_belt_and_the_windows_takes_the_ray() {
        type Hits = (Option<([f64; 2], f64)>, Option<(belt::Spot, f64)>, Option<([f64; 2], f64)>);
        let near = |hits: Hits| {
            let (mut o, mut b, mut w) = hits;
            options::nearest(&mut o, &mut b, &mut w);
            (o.is_some(), b.is_some(), w.is_some())
        };
        let (uv, spot) = ([0.5, 0.5], belt::Spot::Handle);
        assert_eq!(near((Some((uv, 0.5)), Some((spot, 0.8)), Some((uv, 0.9)))), (true, false, false), "the Options window nearest");
        assert_eq!(near((Some((uv, 0.5)), Some((spot, 0.3)), None)), (false, true, false), "the belt nearer");
        assert_eq!(near((Some((uv, 0.5)), None, Some((uv, 0.4)))), (false, false, true), "the belt's window nearer");
        assert_eq!(near((None, Some((spot, 0.3)), None)), (false, true, false), "no Options window: as ever");
        assert_eq!(near((Some((uv, 0.5)), None, None)), (true, false, false));
    }

    /// Select pressed with the ray on the Options window holds it until let go (the ray may leave
    /// it meanwhile); pressed elsewhere, it is not the window's.
    #[test]
    fn select_on_the_options_window_is_held_until_let_go() {
        use solidcraft_xr::input::Button;
        let (up, press, hold, release) = (
            Button::default(),
            Button { down: true, pressed: true, released: false },
            Button { down: true, pressed: false, released: false },
            Button { down: false, pressed: false, released: true },
        );
        let mut o = options::Options::default();
        o.select([press, up], 0.0);
        assert!(!o.on(0), "pressed off the window");
        o.hover = [Some(([0.5, 0.5], 0.6)), None];
        o.select([hold, press], 0.1);
        assert_eq!(o.pressed, [false, false], "held from before, or pressed by a hand not on it");
        o.select([release, up], 0.2);
        o.select([press, up], 0.3);
        assert_eq!(o.pressed, [true, false]);
        o.hover = [None, None];
        o.select([hold, up], 0.4);
        assert!(o.on(0), "the ray left it: still held");
        o.select([release, up], 0.5);
        assert!(!o.on(0));
    }

    /// A hand 1.2 m up in the room, its controller pointing straight ahead (−Z).
    const ARC_HAND: Pose = Pose { position: [0.1, 1.2, -0.3], orientation: [0.0, 0.0, 0.0, 1.0] };

    /// A tool arc held in the right hand: three tools (the middle one cannot start, the last has a
    /// variant above it), opened at [`ARC_HAND`] on the first.
    fn open_arc() -> ArcOpen {
        use solidcraft_ui_egui::vr_tools::ToolEntry;
        let tool = |id: &'static str, enabled: bool| ToolEntry {
            id,
            icon: Some("fillet"),
            label: id.to_string(),
            enabled,
            why: (!enabled).then(|| format!("{id} cannot start")),
            pressed: false,
        };
        let item = |id: &str, up: &[&str]| tool_arc::Item { id: id.into(), up: up.iter().map(|u| u.to_string()).collect(), down: Vec::new() };
        let items = vec![item("solid.extrude", &[]), item("solid.fillet", &[]), item("solid.shell", &["solid.chamfer"])];
        let mut arc = ToolArc::new(items, 0, tool_arc::Settings::default());
        assert!(arc.open(&ARC_HAND, &ARC_HAND, None).is_some(), "the arc opens");
        let entries = [tool("solid.extrude", true), tool("solid.fillet", false), tool("solid.shell", true), tool("solid.chamfer", true)];
        ArcOpen::new(1, arc, entries.into(), None)
    }

    /// The tool arc's cards stand in the room's depth writing none (see-through boards), its
    /// hovered name, the scale and the frame rate over everything, and the range of boards drawn
    /// in the room writing depth is still the belt's and its window's alone.
    #[test]
    fn the_arcs_slots_stand_in_the_room_and_the_belts_range_is_only_the_belt() {
        assert_eq!(READOUT, STICK_SLOTS + 8, "the scale right after the sticks' labels");
        const { assert!(ARC_SLOTS > READOUT, "after the scale") };
        assert_eq!(ARC_SLOTS + ARC_CARDS, ARC_LABEL, "the name after the items, drawn over them");
        assert_eq!(ARC_LABEL + 1, BELT, "the belt right after the arc");
        assert_eq!(
            FRAMES - BELT,
            2 + belt::GROUPS.len() + belt::MAX_ITEMS + 1 + 2,
            "in the room: the belt's box, handle, groups, items, lock, window and Options"
        );
        assert_eq!((BELT_LOCK + 1, WINDOW + 1), (WINDOW, OPTIONS), "the lock after the items, the windows after it");
        assert_eq!(PICKER - FRAMES, 3 * window_frame::BOARDS, "then each window's controls");
        assert_eq!(SIGNS, BOARDS);
        assert!((ARC_SLOTS..ARC_LABEL).all(|s| board_depth(s) == 1), "the arc's cards: tested, no depth written");
        assert!((BELT..JOINTS).all(|s| board_depth(s) == 0), "the belt and the windows");
        for over in [0, STICK_SLOTS, READOUT, ARC_LABEL, JOINTS, RATE] {
            assert_eq!(board_depth(over), 2, "{over} over everything");
        }
        // The measurements standing at what they measure: last, after the dimensions' values and
        // the relations' glyphs, as many as stand at once, over everything so the model never
        // hides them.
        assert_eq!(sketch_edit::SLOTS, sketch_edit::MAX_DIMS + sketch_edit::MAX_GLYPHS, "the values, then the glyphs");
        assert_eq!((SKETCH_DIMS + sketch_edit::SLOTS, LABELS + labels::MAX_LABELS), (LABELS, STICK_SIGNS));
        assert_eq!(STICK_SIGNS + 2, BROWSER_MENU, "then the snapping's step and the drawing tool, over the sticks");
        assert_eq!(BROWSER_MENU + browser_menu::SLOTS, BOARDS, "then the Browser menu's cards, over everything");
        assert_eq!(
            (
                centre_after(0, Some(Direction::Right)),
                centre_after(0, Some(Direction::Left)),
                centre_after(0, Some(Direction::Up)),
                centre_after(0, None)
            ),
            (Some(1), Some(-1), None, None)
        );
        assert_eq!(centre_after(*solidcraft_vr::scrub::CENTRE_RANGE.end(), Some(Direction::Right)), None, "it stays at its end");
        const { assert!(labels::MAX_LABELS >= 2, "a rectangle's width and height at once") };
        assert!((LABELS..PLANE_LABELS).all(|s| board_depth(s) == 2), "the measurements over everything");
    }

    /// The snapping's step stands over its stick and ahead of it, near the controller's top end,
    /// so the thumb resting on the stick does not hide it.
    #[test]
    fn the_snapping_step_stands_over_and_ahead_of_its_stick() {
        let stick = Stick { at: [0.1, 1.0, -0.3], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], forward: [0.0, 0.0, -1.0] };
        let at = behind_stick(&stick, SNAP_SIGN_LIFT, -SNAP_SIGN_AHEAD);
        let want = [0.1, 1.0 + SNAP_SIGN_LIFT, -0.3 - SNAP_SIGN_AHEAD];
        assert!((0..3).all(|k| (at[k] - want[k]).abs() < 1e-12), "{at:?}");
        const { assert!(SNAP_SIGN_AHEAD > 0.0 && SNAP_SIGN_LIFT > 0.0) };
    }

    /// Every place the arc can show a card at has a board slot of its own, among the arc's: each
    /// place of the row (its tools, and while arranged its "+"s and Reset), each place of the up and
    /// of the down column (its entries, and while arranged its "+" and the palette past it). Past
    /// what the arc shows there is none; the row holds as many tools as arranging lets it.
    #[test]
    fn each_arc_card_has_a_slot_of_its_own() {
        use tool_arc::{COLUMN_PLACES, MAX_COLUMN, Place, ROW_PLACES};
        const { assert!(ARC_ROW + 3 <= ROW_PLACES && MAX_COLUMN + 1 < COLUMN_PLACES) };
        let columns = [true, false].into_iter().flat_map(|up| (0..COLUMN_PLACES).map(move |index| Place::Column { up, index }));
        let mut seen = Vec::new();
        for place in (0..ROW_PLACES).map(Place::Row).chain(columns) {
            let slot = arc_slot(place).expect("a slot");
            assert!((ARC_SLOTS..BELT).contains(&slot), "{place:?}: {slot}");
            assert!(!seen.contains(&slot), "{place:?}: {slot} taken");
            seen.push(slot);
        }
        assert_eq!(seen.len(), ARC_CARDS);
        assert_eq!(arc_slot(Place::Row(ROW_PLACES)), None);
        assert_eq!(arc_slot(Place::Column { up: true, index: COLUMN_PLACES }), None);
    }

    /// A pick of the arc names its command: a row item's, or an entry's of its up or down column;
    /// a place it does not have names none.
    #[test]
    fn an_arc_pick_names_its_command() {
        use tool_arc::{Entry, Item};
        let items = vec![
            Item { id: "a".into(), up: vec!["a.1".into(), "a.2".into()], down: vec!["b".into()] },
            Item { id: "c".into(), up: Vec::new(), down: Vec::new() },
        ];
        assert_eq!(picked(&items, Entry::Item(0)), Some("a"));
        assert_eq!(picked(&items, Entry::Item(1)), Some("c"));
        assert_eq!(picked(&items, Entry::Column { item: 0, up: true, index: 1 }), Some("a.2"));
        assert_eq!(picked(&items, Entry::Column { item: 0, up: false, index: 0 }), Some("b"));
        for none in [
            Entry::Item(2),
            Entry::Column { item: 0, up: false, index: 1 },
            Entry::Column { item: 1, up: true, index: 0 },
            Entry::Column { item: 5, up: true, index: 0 },
        ] {
            assert_eq!(picked(&items, none), None, "{none:?}");
        }
    }

    /// The point between the eyes, above and behind [`ARC_HAND`], and the head's up.
    const EYES: ([f64; 3], [f64; 3]) = ([0.0, 1.55, 0.05], [0.0, 1.0, 0.0]);

    /// The controller held at [`ARC_HAND`], as it is drawn without a fit.
    fn arc_controller() -> Controller {
        Controller::at(&ARC_HAND, None, &Fit::NONE).expect("a controller")
    }

    /// Each item of the arc is its icon alone, no words and no background, standing on the item's
    /// own right and up (not turned toward the head), where the arc puts it, its icon as big as
    /// the arc draws the item; one that cannot start is faded, and only the one the hand is on is
    /// lit (glowing in the accent), none ringed. An
    /// item bigger than another sharing its slot keeps it.
    #[test]
    fn arc_items_are_icons_alone_on_their_own_axes() {
        let mut open = open_arc();
        for _ in 0..50 {
            open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
        }
        let cards = open.arc.cards();
        assert_eq!(cards.len(), 3, "the row's three, no column open: {cards:?}");
        assert_eq!(open.arc.hovered(), Some(tool_arc::Entry::Item(0)), "on the first, where it opened");
        let mut out: [Option<Board>; BOARDS] = std::array::from_fn(|_| None);
        arc_boards(&mut out, &open, 0.2, None);
        for card in &cards {
            let slot = arc_slot(card.place).expect("a slot");
            let board = out[slot].as_ref().expect("a board");
            assert_eq!(board.at, card.at);
            assert_eq!(board.axes, Some([card.axes[0], card.axes[1]]), "standing on its own axes");
            let icon = tool_arc::CARD_SIZE * card.scale;
            assert!(board.height.is_some_and(|h| (h * sign::ARC_ICON_SHARE - icon).abs() < 1e-12), "{:?} for {icon}", board.height);
            assert!(board.text.is_empty(), "no words: {board:?}");
            let fade = if card.entry == tool_arc::Entry::Item(1) { 20 } else { 100 };
            // The one the hand is on glows in full, eased in by now.
            let ring = if card.entry == tool_arc::Entry::Item(0) { sign::Ring::Glow(sign::GLOW_STEPS) } else { sign::Ring::None };
            assert_eq!(board.look, sign::Look::ArcIcon { icon: Some("fillet"), fade, ring, home: false }, "{card:?}");
        }
        assert!(
            out.iter().enumerate().all(|(k, b)| b.is_none() || (ARC_SLOTS..ARC_SLOTS + 3).contains(&k)),
            "nothing else drawn: no name without a hand"
        );
        let mut shared: [Option<Board>; BOARDS] = std::array::from_fn(|_| None);
        let big = Board { height: Some(1.0), ..out[ARC_SLOTS].clone().expect("the first item") };
        shared[ARC_SLOTS] = Some(big.clone());
        arc_boards(&mut shared, &open, 0.2, None);
        assert_eq!(shared[ARC_SLOTS], Some(big), "the bigger item in a shared slot stays");
    }

    /// On a tab's arc what the tool's item is for stands beside the item, icon and name, and the
    /// name at the controller is the tool's alone; with that switched off, or while the arc is
    /// arranged, the name says it first, but where the two are the same word or do not fit the board
    /// together. A tab without such words has neither, nor has an arc of a context.
    #[test]
    fn the_hovered_name_says_what_its_item_is_for() {
        const SWITCH: &str = "solidcraft_vr_ui::kind_sign::KIND_SIGN";
        solidcraft_ui_egui::i18n::install();
        let mut open = open_arc();
        for _ in 0..50 {
            open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
        }
        open.tab = Some("MODEL");
        assert_eq!(arc_label(&open).as_deref(), Some("solid.extrude"));
        let mut sign = kind_sign::KindSign::default();
        for _ in 0..50 {
            sign.step(Some(&open), 0.01);
        }
        let icons = arc_icons::Loaded {
            vertices: Vec::new(),
            indices: Vec::new(),
            spans: vec![solidcraft_vr::icon_models::Span::default()],
            ids: [("kind_solid".to_string(), 0)].into_iter().collect(),
            edges: Vec::new(),
        };
        let name = sign.name().expect("the kind's name");
        let icon = sign.icon(&icons).expect("the kind's icon");
        assert_eq!((name.text.as_str(), icon.icon, icon.tint), ("Solid", 0, arc_icons::NO_TINT));
        // Up and to the right of the item, its words to the right of its icon; clear of every place a
        // card of the item's column can have, at its biggest, and of the cards beside it.
        let item = open.arc.cards().into_iter().find(|c| c.entry == tool_arc::Entry::Item(0)).expect("the item");
        let place = |p: [f64; 3]| [0, 1].map(|a| (0..3).map(|k| (p[k] - item.at[k]) * item.axes[a][k]).sum::<f64>());
        let at = place([0, 1, 2].map(|k| icon.world[3][k]));
        let half = kind_sign::KIND_ICON * 0.5;
        assert!(at[0] - half > tool_arc::COLUMN_CARD_SIZE * 1.4 * 0.5 && at[0] - half > tool_arc::CARD_SIZE * 1.2 * 0.5, "{at:?}");
        assert!(at[1] - half > tool_arc::CARD_SIZE * 0.5 + 0.005, "over the cards beside it: {at:?}");
        let height = name.height.expect("a height");
        let starts = place(name.at)[0] - 0.5 * height * f64::from(sign::LABEL_PX[0]) / f64::from(sign::LABEL_PX[1]);
        assert!(starts + 0.3 * kind_sign::KIND_ICON * 0.4 > at[0] + half, "the words after the icon");
        // Switched off: the name says it.
        assert!(solidcraft_vr::tune::set(SWITCH, Some(0.0)));
        assert_eq!(arc_label(&open).as_deref(), Some("Solid · solid.extrude"));
        assert!(kind_sign::kind_of(&open).is_none());
        for _ in 0..50 {
            sign.step(Some(&open), 0.01);
        }
        assert!(sign.name().is_none() && sign.icon(&icons).is_none(), "it went away");
        solidcraft_vr::tune::set(SWITCH, None);
        open.tab = Some("VIEW");
        assert_eq!(arc_label(&open).as_deref(), Some("solid.extrude"));
        assert!(kind_sign::kind_of(&open).is_none());
        open.tab = Some("MODEL");
        open.context = Some(ArcContext::Faces);
        assert!(kind_sign::kind_of(&open).is_none(), "a context's arc says its context at the controller");
        open.context = None;
        assert!(open.arc.pin(Vec::new(), Vec::new(), 0));
        assert_eq!(arc_label(&open).as_deref(), Some("Solid · solid.extrude"), "arranged");
        assert!(kind_sign::kind_of(&open).is_none());
        assert_eq!(with_kind("Measure", "measure".into()), "measure");
        let fits = "x".repeat(sign::LABEL_CHARS - "Face · ".chars().count());
        assert_eq!(with_kind("Face", fits.clone()), format!("Face · {fits}"));
        assert_eq!(with_kind("Face", format!("{fits}x")), format!("{fits}x"));
    }

    /// The arc opened on its microphone listens there alone, shows that and says nothing at the
    /// controller; let go there with no word heard, nothing starts and nothing is felt, and with
    /// words that name no tool there is nothing to take either. A step to the left the row is up,
    /// the hand on the tool the arc would have opened on: it listens no more, and let go takes that.
    #[test]
    fn the_arc_on_its_microphone_listens_there_alone_and_let_go_there_starts_nothing() {
        const SWITCH: &str = "solidcraft_vr_ui::arc_mic::MIC_FIRST";
        let r = Hand::Right.index();
        assert!(arc_mic::first(r, true) && !arc_mic::first(r, false) && !arc_mic::first(Hand::Left.index(), true));
        assert!(solidcraft_vr::tune::set(SWITCH, Some(0.0)));
        assert!(!arc_mic::first(r, true), "switched off");
        solidcraft_vr::tune::set(SWITCH, None);

        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let on_mic = |h: &solidcraft_ui_egui::scenario::Harness| {
            let tools = solidcraft_ui_egui::vr_tools::arc_tools(&h.app, None, ARC_ROW, tool_arc::MAX_COLUMN, Some("solid.fillet"));
            let mut open = ArcOpen::new(1, ToolArc::new(arc_items(&tools.items), tools.focus, tool_arc::Settings::default()), tools.entries, None);
            open.tab = tools.tab;
            assert!(open.arc.open_on_mic(&ARC_HAND, &ARC_HAND, None).is_some());
            for _ in 0..30 {
                open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
                open.follow();
            }
            open
        };
        let mut open = on_mic(&h);
        assert!(arc_mic::listens(&open.arc) && !open.moved && arc_label(&open).is_none() && kind_sign::kind_of(&open).is_none());
        // Dark until the microphone is open, then lit with the voice; flat where there is no model.
        let icons = arc_icons::Loaded {
            vertices: Vec::new(),
            indices: Vec::new(),
            spans: vec![solidcraft_vr::icon_models::Span::default()],
            ids: [("microphone".to_string(), 0)].into_iter().collect(),
            edges: Vec::new(),
        };
        let mut seen = Vec::new();
        for level in [None, Some(0.0), Some(1.0)] {
            open.mic = level;
            let mut out: [Option<Board>; BOARDS] = std::array::from_fn(|_| None);
            arc_boards(&mut out, &open, 0.2, Some((&arc_controller(), EYES)));
            let flat: Vec<sign::Look> = out.iter().flatten().map(|b| b.look).collect();
            assert!(matches!(flat[..], [sign::Look::RowMic { .. }]), "the microphone alone: {flat:?}");
            let draws = arc_models(&mut out, &open, &icons);
            assert!(out.iter().all(Option::is_none), "the model in the flat one's place");
            assert_eq!(draws.len(), 1);
            seen.push((draws[0].tint == arc_icons::NO_TINT, draws[0].glow));
        }
        assert_eq!(seen.iter().map(|s| s.0).collect::<Vec<_>>(), [false, true, true], "the accent only while it listens");
        assert!(seen[0].1 == 0.0 && seen[1].1 > 0.0 && seen[2].1 > seen[1].1, "{seen:?}");
        open.mic = None;
        let left = Left::of(&h.app, &open);
        assert!(left.entry.is_none() && left.holds(&h.app, None));
        assert_eq!(left.take(&mut h.app), None, "words that name no tool leave nothing to take");
        assert_eq!(take_arc(&mut h.app, &mut open, [0.0, 1.0, -0.5]), (None, None));
        h.settle();
        assert!(!open.arc.is_open() && !solidcraft_ui_egui::vr_tools::dialog_open(&h.app) && h.app.tool.is_none(), "nothing started");

        let mut open = on_mic(&h);
        let aside = Pose { position: [ARC_HAND.position[0] - tool_arc::SPACING / 3.0, ARC_HAND.position[1], ARC_HAND.position[2]], ..ARC_HAND };
        for _ in 0..40 {
            open.arc.update(0.01, &aside, &aside);
            open.follow();
        }
        assert!(open.moved && open.arc.has_mic() && !arc_mic::listens(&open.arc), "off it, it does not listen");
        assert_eq!(arc_label(&open), Some(open.entries["solid.fillet"].label.clone()));
        let (taken, pulse) = take_arc(&mut h.app, &mut open, [0.0, 1.0, -0.5]);
        assert!(taken.is_some_and(|(id, _, started)| id == "solid.fillet" && started));
        assert_eq!(pulse, Some(tool_arc::ITEM_PULSE));
        h.settle();
        assert!(solidcraft_ui_egui::vr_tools::dialog_open(&h.app), "Fillet's dialog is open");
    }

    /// The line of what is said to the arc's microphone stands under it, clear of it at its biggest;
    /// any other over its place.
    #[test]
    fn the_words_stand_under_the_arcs_microphone() {
        let at = [0.1, 1.2, -0.4];
        let line = |under| VoiceLine { text: "fillet".into(), at, under, until: None }.board([0.0, 1.6, 0.0]);
        let (under, over) = (line(true), line(false));
        let top = under.at[1] + under.height.expect("a height") * 0.5;
        assert!(at[1] - top > tool_arc::CARD_SIZE * 1.2 * 0.5 + 0.004 && at[1] - top < 0.06, "{top}");
        assert!(over.at[1] >= at[1] && (under.at[0], under.at[2]) == (at[0], at[2]));
    }

    /// While the arc is open, the name of what the hand is on stands at the controller holding
    /// it: words alone (no background) on one line, as tall as their em asks, ending at
    /// [`tool_arc::label_place`]'s anchor and running inward, facing as it says; the left hand's
    /// is mirrored. Closing, or with no hand or eyes, there is none.
    #[test]
    fn the_hovered_name_stands_at_the_controller_while_the_arc_is_open() {
        let mut open = open_arc();
        for _ in 0..50 {
            open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
        }
        assert_eq!(arc_label(&open).as_deref(), Some("solid.extrude"), "the name of the tool under the hand");
        let height = arc_label_height();
        assert!((height * f64::from(sign::LABEL_FONT) / f64::from(sign::LABEL_PX[1]) - 0.014).abs() < 1e-12, "14 mm letters");
        let width = height * f64::from(sign::LABEL_PX[0]) / f64::from(sign::LABEL_PX[1]);
        for hand in [1, 0] {
            open.hand = hand;
            let mut out: [Option<Board>; BOARDS] = std::array::from_fn(|_| None);
            arc_boards(&mut out, &open, 0.2, Some((&arc_controller(), EYES)));
            let board = out[ARC_LABEL].as_ref().expect("the name");
            let right = hand == 1;
            assert_eq!((board.text.as_str(), board.look), ("solid.extrude", sign::Look::Label { right }));
            let place = tool_arc::label_place(&arc_controller(), EYES.0, EYES.1, !right).expect("a place");
            assert_eq!(board.axes, Some([place.axes[0], place.axes[1]]));
            assert!(board.height.is_some_and(|h| (h - height).abs() < 1e-12));
            // The end nearest the controller at the anchor: the right hand's right end.
            let side = if right { 1.0 } else { -1.0 };
            let end = [0, 1, 2].map(|k| board.at[k] + place.axes[0][k] * side * width * 0.5);
            assert!((0..3).all(|k| (end[k] - place.anchor[k]).abs() < 1e-12), "{end:?} at {:?}", place.anchor);
        }
        open.arc.close([f64::NAN; 3]);
        let mut out: [Option<Board>; BOARDS] = std::array::from_fn(|_| None);
        arc_boards(&mut out, &open, 0.2, Some((&arc_controller(), EYES)));
        assert!(out[ARC_LABEL].is_none() && arc_label(&open).is_none(), "closing: no name");
    }

    /// An item whose tool's icon has a 3D model shows it in its place, its longest side the item's
    /// size (45 mm a row item at rest), facing the way the item does, turned by its spin, faded as
    /// much as the item; its board, with nothing left to paint, is left out. A tool whose icon
    /// has no model keeps its flat icon. No models: every item as before.
    #[test]
    fn an_item_whose_tool_has_a_3d_icon_shows_it_in_its_place() {
        let mut open = open_arc();
        for _ in 0..50 {
            open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
        }
        if let Some(shell) = open.entries.get_mut("solid.shell") {
            shell.icon = Some("no_model");
        }
        let icons = arc_icons::Loaded {
            vertices: Vec::new(),
            indices: Vec::new(),
            spans: vec![solidcraft_vr::icon_models::Span::default()],
            ids: [("fillet".to_string(), 0)].into_iter().collect(),
            edges: Vec::new(),
        };
        let mut out: [Option<Board>; BOARDS] = std::array::from_fn(|_| None);
        arc_boards(&mut out, &open, 0.2, None);
        let flat = out.clone();
        let draws = arc_models(&mut out, &open, &icons);
        assert_eq!(draws.len(), 2, "Extrude and Fillet: {draws:?}");
        // A tool with a model of its own shows that, not its icon's; one whose icon has none too.
        let own: HashMap<String, usize> = [("fillet", 0), ("tool_solid_extrude", 1), ("tool_solid_shell", 2)].map(|(id, k)| (id.to_string(), k)).into();
        let with_own = arc_icons::Loaded { ids: own, vertices: Vec::new(), indices: Vec::new(), spans: vec![Default::default(); 3], edges: Vec::new() };
        let mut shown = flat.clone();
        let mut drawn: Vec<usize> = arc_models(&mut shown, &open, &with_own).iter().map(|d| d.icon).collect();
        drawn.sort_unstable();
        assert_eq!(drawn, [0, 1, 2], "Fillet by its icon, Extrude and Shell their own");
        assert_eq!((with_own.tool("solid.extrude", Some("fillet")), with_own.tool("solid.rib", Some("rib")), with_own.tool("solid.rib", None)), (Some(1), None, None));
        for card in &open.arc.cards() {
            let slot = arc_slot(card.place).expect("a slot");
            if card.entry == tool_arc::Entry::Item(2) {
                let board = out[slot].as_ref().expect("a board");
                assert!(matches!(board.look, sign::Look::ArcIcon { icon: Some("no_model"), .. }), "no model: its flat icon");
                continue;
            }
            assert!(out[slot].is_none(), "nothing to paint: no board");
            let draw = draws.iter().find(|d| (0..3).all(|k| d.world[3][k] == card.at[k])).expect("a model in its place");
            assert_eq!(draw.icon, 0);
            assert_eq!(draw.opacity, if card.entry == tool_arc::Entry::Item(1) { 0.2 } else { 1.0 });
            let side = (0..3).map(|k| draw.world[0][k].powi(2)).sum::<f64>().sqrt();
            assert!((side - tool_arc::CARD_SIZE * card.scale).abs() < 1e-12, "{side}");
            assert!(card.scale > 1.0 || card.entry != tool_arc::Entry::Item(0), "the hovered one grown");
            let expected = solidcraft_vr::icon_models::placement(card.at, card.axes, tool_arc::CARD_SIZE * card.scale, card.spin);
            assert_eq!(Some(draw.world), expected, "turned by its spin");
        }
        let mut none = flat.clone();
        let empty = arc_icons::Loaded { vertices: Vec::new(), indices: Vec::new(), spans: Vec::new(), ids: HashMap::new(), edges: Vec::new() };
        assert!(arc_models(&mut none, &open, &empty).is_empty());
        assert_eq!(none, flat, "no models: the items as they were");
    }

    /// The VR accent is the tab's own (the theme's) by default; a chosen one is its colour, with a
    /// tint on the card's body and an ink readable on the tint.
    #[test]
    fn the_vr_accent_is_the_tabs_unless_another_is_chosen() {
        let ctx = egui::Context::default();
        let mut set = VrSettings::default();
        assert_eq!(vr_accent(&ctx, &set), solidcraft_theme::TabAccent::current(&ctx));
        for accent in settings::VrAccent::ALL.into_iter().skip(1) {
            set.accent = accent;
            set.accent_custom = [250, 250, 250];
            let a = vr_accent(&ctx, &set);
            let [r, g, b] = accent.colour(set.accent_custom).expect("a colour");
            assert_eq!(a.color, egui::Color32::from_rgb(r, g, b), "{accent:?}");
            assert!(solidcraft_theme::contrast_ratio(a.ink, a.soft) >= 4.5, "{accent:?}: {a:?}");
            assert_ne!(a.soft, a.color);
        }
    }

    /// The hand holding the tool arc open is not free: its ray neither lights parts nor reaches
    /// the belt, the window or the design, so Select clicks nothing behind the arc; the other
    /// hand is free, and so is the hand once the arc closes.
    #[test]
    fn the_hand_on_the_arc_neither_points_nor_clicks() {
        assert!(!hand_free(false, Section::Off, Some(1), 1));
        assert!(hand_free(false, Section::Off, Some(1), 0));
        assert!(hand_free(false, Section::Off, None, 1));
        assert!(!hand_free(true, Section::Off, None, 0), "holding the model");
        assert!(!hand_free(false, Section::Held(0), None, 0) && hand_free(false, Section::Held(0), None, 1), "holding the section");
        let mut open = open_arc();
        assert!(holding_arc(Some(&open), 1) && !holding_arc(Some(&open), 0) && !holding_arc(None, 1));
        open.arc.close([f64::NAN; 3]);
        assert!(open.arc.visible() && !holding_arc(Some(&open), 1), "a closing arc holds no hand");
    }

    /// The arc opened on what the tools window offers and let go on Fillet starts Fillet as the
    /// window's button does: its dialog opens, the controller says its name, and the arc closes.
    /// Let go on one that cannot start, it says why and starts nothing.
    #[test]
    fn letting_go_of_the_arc_starts_the_tool_under_the_hand() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let tools = solidcraft_ui_egui::vr_tools::arc_tools(&h.app, None, ARC_ROW, tool_arc::MAX_COLUMN, Some("solid.fillet"));
        assert_eq!(tools.items.get(tools.focus).map(|item| item.id), Some("solid.fillet"), "on the last pick");
        let mut open = ArcOpen::new(1, ToolArc::new(arc_items(&tools.items), tools.focus, tool_arc::Settings::default()), tools.entries, None);
        assert!(open.arc.open(&ARC_HAND, &ARC_HAND, None).is_some());
        for _ in 0..30 {
            open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
        }
        let (taken, pulse) = take_arc(&mut h.app, &mut open, [0.0, 1.0, -0.5]);
        assert_eq!(pulse, Some(tool_arc::ITEM_PULSE));
        let (id, said, started) = taken.expect("Fillet taken");
        assert_eq!(id, "solid.fillet");
        assert!(started, "Fillet can start");
        assert_eq!(said, open.entries["solid.fillet"].label);
        assert!(!open.arc.is_open() && open.arc.visible(), "closing, its card flying");
        h.settle();
        assert!(solidcraft_ui_egui::vr_tools::dialog_open(&h.app), "Fillet's dialog is open");
        // Taken again while closing: nothing.
        assert_eq!(take_arc(&mut h.app, &mut open, [0.0; 3]), (None, None));

        // An empty design: one of the arc's tools that cannot start yet, alone in a row.
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        let tools = solidcraft_ui_egui::vr_tools::arc_tools(&h.app, None, ARC_ROW, tool_arc::MAX_COLUMN, None);
        let off = tools.entries.iter().find(|e| !e.enabled).cloned().expect("a tool that cannot start");
        let item = tool_arc::Item { id: off.id.into(), up: Vec::new(), down: Vec::new() };
        let mut open = ArcOpen::new(1, ToolArc::new(vec![item], 0, tool_arc::Settings::default()), vec![off.clone()], None);
        assert!(open.arc.open(&ARC_HAND, &ARC_HAND, None).is_some());
        let (taken, _) = take_arc(&mut h.app, &mut open, [f64::NAN; 3]);
        assert_eq!(taken, Some((off.id, off.why.clone().unwrap_or_default(), false)), "said why, and not started");
        assert!(off.why.is_some_and(|why| !why.is_empty()));
        h.settle();
        assert!(!solidcraft_ui_egui::vr_tools::dialog_open(&h.app) && h.app.tool.is_none(), "{}: nothing started", off.id);
    }

    /// With a tool open, holding the arc's button and letting go without the hand leaving the
    /// entry the arc opened on is a look: nothing is started again (which would drop the tool's
    /// chain or the dialog's inputs, or switch an analysis off), and the arc closes where it is.
    /// Once the hand has been on another entry, letting go is a pick, even back on the open one.
    #[test]
    fn a_tap_on_the_arc_with_a_tool_open_starts_nothing() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        h.app.start("solid.fillet");
        h.settle();
        assert!(solidcraft_ui_egui::vr_tools::dialog_open(&h.app), "Fillet's dialog is open");
        let open_on = |h: &solidcraft_ui_egui::scenario::Harness| {
            let tools = solidcraft_ui_egui::vr_tools::arc_tools(&h.app, None, ARC_ROW, tool_arc::MAX_COLUMN, None);
            assert_eq!(tools.items.get(tools.focus).map(|item| item.id), Some("solid.fillet"), "on what is open");
            let mut open = ArcOpen::new(1, ToolArc::new(arc_items(&tools.items), tools.focus, tool_arc::Settings::default()), tools.entries, None);
            assert!(open.arc.open(&ARC_HAND, &ARC_HAND, None).is_some());
            for _ in 0..30 {
                open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
                open.follow();
            }
            open
        };
        let mut open = open_on(&h);
        assert!(!open.moved && open.only_looked(), "the hand stayed where the arc opened");
        let (taken, _) = take_arc(&mut h.app, &mut open, [0.0, 1.0, -0.5]);
        assert_eq!(taken, None, "a look starts nothing");
        assert!(!open.arc.is_open(), "the arc closes");
        assert!(solidcraft_ui_egui::vr_tools::dialog_open(&h.app), "Fillet's dialog is still open");
        // The hand went along the row and came back: a pick.
        let mut open = open_on(&h);
        open.moved = true;
        assert!(!open.only_looked());
        let (taken, _) = take_arc(&mut h.app, &mut open, [0.0, 1.0, -0.5]);
        assert!(taken.is_some_and(|(id, _, started)| id == "solid.fillet" && started), "picked again");
    }

    /// Let go with something said to it, the arc closes with nothing taken, and what the hand was on
    /// waits for the words. They name no tool: it starts then, as it would have at once. It is out of
    /// date where another arc is open by then, or another tool, or a sketch; and a hand that only
    /// looked had nothing to take, which is told.
    #[test]
    fn what_the_hand_was_on_waits_for_the_words() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let let_go = |h: &solidcraft_ui_egui::scenario::Harness| {
            let mut open = opened_arc(h);
            let left = Left::of(&h.app, &open);
            assert!(open.arc.dismiss());
            (left, open)
        };
        let (left, closing) = let_go(&h);
        let id = left.entry.as_ref().expect("the hand is on a tool").0;
        assert!(left.holds(&h.app, None) && left.holds(&h.app, Some(&closing)), "the arc it came from is closing");
        assert!(!left.holds(&h.app, Some(&opened_arc(&h))), "another arc is open");
        let (taken, _, started) = left.take(&mut h.app).expect("taken");
        h.settle();
        assert!(taken == id && started, "{taken}");

        // Another tool is open by the time the words are read: the pick is out of date.
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let (left, _) = let_go(&h);
        h.app.start("solid.fillet");
        h.settle();
        assert!(!left.holds(&h.app, None), "another tool is open");
        // Only looked at with that tool open: there is nothing to take, and nothing starts.
        let tools = solidcraft_ui_egui::vr_tools::arc_tools(&h.app, None, ARC_ROW, tool_arc::MAX_COLUMN, None);
        let mut open = ArcOpen::new(1, ToolArc::new(arc_items(&tools.items), tools.focus, tool_arc::Settings::default()), tools.entries, None);
        assert!(open.arc.open(&ARC_HAND, &ARC_HAND, None).is_some() && open.only_looked());
        let left = Left::of(&h.app, &open);
        assert!(left.entry.is_none() && left.holds(&h.app, None));
        assert_eq!(left.take(&mut h.app), None);
    }

    /// One menu at a time: the Browser menu shown while the tool arc is open closes the arc with
    /// nothing taken, so letting go of its button afterwards starts nothing; with the menu shut
    /// the arc is left alone, and an arc being arranged stays. While the Browser menu is open the
    /// arc's button (the right A) is the menu's accept: the rest of the frame reads it let go,
    /// until it is let go after the menu closed, so no arc opens from a press still held.
    #[test]
    fn showing_the_browser_menu_closes_the_open_arc_with_nothing_taken() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let mut open = opened_arc(&h);
        assert_eq!(one_menu(false, Some(&mut open)), None, "no Browser menu: the arc stays");
        assert!(holding_arc(Some(&open), 1));
        assert_eq!(one_menu(true, None), None);
        assert_eq!(one_menu(true, Some(&mut open)), Some(1), "the arc's hand feels it close");
        assert!(!holding_arc(Some(&open), 1) && open.arc.visible(), "closing, and no longer held");
        assert_eq!(one_menu(true, Some(&mut open)), None, "once");
        // Its button let go now takes nothing and starts nothing.
        assert_eq!(take_arc(&mut h.app, &mut open, [0.0, 1.0, -0.5]), (None, None));
        h.settle();
        assert!(!solidcraft_ui_egui::vr_tools::dialog_open(&h.app) && h.app.tool.is_none(), "nothing started");
        // An arc being arranged is not closed (nor is the Browser menu shown while it is).
        let mut open = opened_arc(&h);
        assert!(open.arc.pin(Vec::new(), Vec::new(), 0));
        assert_eq!(one_menu(true, Some(&mut open)), None);
        assert!(open.arc.is_open());

        // The buttons: X shows the menu while A is held for the arc. That frame A is still the
        // arc's; from the next it is the menu's, and read let go by everything else.
        let mut menu = browser_menu::BrowserMenu::default();
        let left = Pose { position: [0.0, 1.2, -0.4], ..Pose::IDENTITY };
        let mut frame = |menu: &mut browser_menu::BrowserMenu, x: bool, a: bool| {
            let hands = [HandInput { aim: Some(left), primary: x, ..HandInput::NONE }, HandInput { primary: a, ..HandInput::NONE }];
            let read = menu.take(hands, false);
            let step = browser_menu::Step { hands: &read, head: Some([0.0, 1.6, 0.0]), back: None, holding: false, dt: 0.011 };
            menu.step(&mut h.app, step);
            read
        };
        let read = frame(&mut menu, true, true);
        assert!(menu.holds(browser_menu::HAND) && read[1].primary, "the menu is shown; this frame A is still the arc's");
        assert!(!frame(&mut menu, false, true)[1].primary, "then it is the menu's own");
        // Hidden again with A still held: no arc opens from that press, only from a new one.
        let read = frame(&mut menu, true, true);
        assert!(!menu.holds(browser_menu::HAND) && !read[1].primary);
        assert!(!frame(&mut menu, false, true)[1].primary, "still the press the menu had");
        frame(&mut menu, false, false);
        assert!(frame(&mut menu, false, true)[1].primary, "let go and pressed again: the arc's");
    }

    /// The tool arc of the design's tab opened in the right hand as the headset opens it
    /// (`vr_tools::arc_tools`), its hands' menu buttons let go, and a few frames gone by.
    fn opened_arc(h: &solidcraft_ui_egui::scenario::Harness) -> ArcOpen {
        let tools = solidcraft_ui_egui::vr_tools::arc_tools(&h.app, None, ARC_ROW, tool_arc::MAX_COLUMN, None);
        let mut open = ArcOpen::new(1, ToolArc::new(arc_items(&tools.items), tools.focus, tool_arc::Settings::default()), tools.entries, None);
        (open.tab, open.custom, open.menu_was) = (tools.tab, tools.custom, [false; 2]);
        assert!(open.arc.open(&ARC_HAND, &ARC_HAND, None).is_some());
        for _ in 0..30 {
            open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
        }
        open
    }

    /// One of the presets' cards under the hand as the arc is let go: no command starts; the
    /// preset is the arc that opens from then on, and the controller says so. Its card is its own
    /// kind, a bubble with its name, lit for the one the hand is on, not a tool's icon.
    #[test]
    fn letting_go_on_a_preset_chooses_it_and_starts_nothing() {
        use solidcraft_ui_egui::vr_tools::{PRESET_ALL, add_presets, arc_tools};
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let mut tools = arc_tools(&h.app, None, ARC_ROW, tool_arc::MAX_COLUMN, None);
        let tab = tools.tab.expect("the tab's arc");
        tools.preset = add_presets(&h.app, tab, &mut tools.items, &mut tools.entries, tool_arc::MAX_COLUMN);
        assert_eq!(tools.items.len(), ARC_ROW + 1, "the row's tools and the presets' item");
        assert!(tools.items.len() <= tool_arc::MAX_ROW);
        // The All preset alone in a row, under the hand.
        let item = tool_arc::Item { id: PRESET_ALL.into(), up: Vec::new(), down: Vec::new() };
        let mut open = ArcOpen::new(1, ToolArc::new(vec![item], 0, tool_arc::Settings::default()), tools.entries.clone(), None);
        (open.tab, open.preset) = (tools.tab, tools.preset);
        assert!(open.arc.open(&ARC_HAND, &ARC_HAND, None).is_some());
        for _ in 0..30 {
            open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
        }
        let mut out: [Option<Board>; BOARDS] = std::array::from_fn(|_| None);
        arc_boards(&mut out, &open, 0.2, None);
        let board = out[ARC_SLOTS].as_ref().expect("the preset's card");
        assert_eq!(board.look, sign::Look::Bubble { icon: None, lit: true, fade: 100 });
        assert_eq!(board.text, solidcraft_ui_text::tr("vr.arc_preset_all").to_string());
        let (taken, _) = take_arc(&mut h.app, &mut open, [f64::NAN; 3]);
        let (id, said, started) = taken.expect("the preset taken");
        assert_eq!((id, started), (PRESET_ALL, false), "nothing started, so the arc's last pick stays");
        assert!(said.contains(&solidcraft_ui_text::tr("vr.arc_preset_all").to_string()), "{said}");
        h.settle();
        assert!(!solidcraft_ui_egui::vr_tools::dialog_open(&h.app) && h.app.tool.is_none(), "no tool");
        assert_eq!(h.app.preferences.vr.arc_preset, "#all");
        assert_eq!(arc_tools(&h.app, None, ARC_ROW, tool_arc::MAX_COLUMN, None).tab, Some("#all"), "the arc that opens next");
    }

    /// Hands whose menu buttons are `menu` (left first), nothing else pressed.
    fn menus(menu: [bool; 2]) -> [HandInput; 2] {
        menu.map(|menu| HandInput { menu, ..HandInput::NONE })
    }

    /// The left menu button pressed while the tool arc is open pins it to be arranged (every tool
    /// of its tab in its palette, their cards with the rest), and says so; held, it does no more.
    /// Pressed again, the arrangement is kept as the tab's layout in the preferences (the tool the
    /// arc opens on with it) and the arc closes; opened again, the arc shows it and opens on that
    /// tool. Left without a change, nothing is kept. A menu button pressed with no arc open does
    /// nothing to it.
    #[test]
    fn the_menu_button_pins_the_arc_to_arrange_it_and_again_keeps_its_layout() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let mut open = opened_arc(&h);
        assert_eq!(open.tab, Some("MODEL"));
        assert!(!open.custom && h.app.preferences.vr.tool_arcs.is_empty());
        let row: Vec<String> = open.arc.items().iter().map(|item| item.id.clone()).collect();
        let said = arc_menu(&mut h.app, &mut open, &menus([true, false]));
        assert_eq!(said, [Some(solidcraft_ui_text::tr("vr.arc_arranging").to_string()), None]);
        assert!(open.arc.is_pinned() && arc_held(Some(&open)) == Some((1, true)));
        let editing = solidcraft_ui_egui::vr_tools::arc_editing(&h.app, "MODEL", ARC_ROW, tool_arc::MAX_COLUMN);
        assert_eq!(open.arc.palette(), editing.tools.as_slice());
        assert!(open.arc.palette().iter().all(|id| open.entries.contains_key(id.as_str())), "a card for every tool it offers");
        assert_eq!(arc_menu(&mut h.app, &mut open, &menus([true, false])), [None, None], "held: no more");

        // The tool under the hand taken out (B), then the menu button again.
        let gone = row[open.arc.focus()].clone();
        assert!(open.arc.edit(0.0, false, false).is_none());
        assert_eq!(open.arc.edit(0.0, false, true), Some(tool_arc::EDIT_PULSE));
        let home = open.arc.items()[open.arc.focus()].id.clone();
        assert_eq!(arc_menu(&mut h.app, &mut open, &menus([false, false])), [None, None]);
        let said = arc_menu(&mut h.app, &mut open, &menus([true, false]));
        assert_eq!(said, [Some(solidcraft_ui_text::tr("vr.arc_saved").to_string()), None]);
        assert!(!open.arc.is_open() && !open.arc.is_pinned() && arc_held(Some(&open)).is_none(), "closing");
        let kept = h.app.preferences.vr.tool_arcs.clone();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].tab, "MODEL");
        let kept_row: Vec<&str> = kept[0].row.iter().map(|item| item.id.as_str()).collect();
        let wanted: Vec<&str> = row.iter().map(String::as_str).filter(|id| **id != gone).collect();
        assert_eq!(kept_row, wanted);
        assert_eq!(kept[0].home.as_deref(), Some(home.as_str()));

        let mut again = opened_arc(&h);
        assert!(again.custom);
        let shown: Vec<&str> = again.arc.items().iter().map(|item| item.id.as_str()).collect();
        assert_eq!(shown, wanted, "the arranged row");
        assert_eq!(again.arc.items()[again.arc.focus()].id, home, "opening on the arranged arc's own tool");
        assert!(arc_menu(&mut h.app, &mut again, &menus([false, true]))[1].is_some(), "either hand's menu button");
        assert!(arc_menu(&mut h.app, &mut again, &menus([false, false])).iter().all(Option::is_none));
        assert!(arc_menu(&mut h.app, &mut again, &menus([false, true]))[1].is_some());
        assert_eq!(h.app.preferences.vr.tool_arcs, kept, "nothing changed: nothing kept anew");
        assert!(arc_menu(&mut h.app, &mut again, &menus([true, true])).iter().all(Option::is_none), "closed: the press is not the arc's");
    }

    /// The headset taken off (or the session ending, or another design shown) while the arc is
    /// arranged keeps what was done to it, as leaving the arranging does.
    #[test]
    fn letting_go_of_an_arranged_arc_keeps_its_layout() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let mut vr = Vr::blank(Status::Running);
        let mut open = opened_arc(&h);
        assert!(pin_arc(&h.app, &mut open));
        open.arc.edit(0.0, false, false);
        assert_eq!(open.arc.edit(0.0, false, true), Some(tool_arc::EDIT_PULSE));
        let row: Vec<String> = open.arc.items().iter().map(|item| item.id.clone()).collect();
        vr.arc = Some(open);
        vr.let_go(&mut h.app);
        assert!(vr.arc.is_none());
        let kept = &h.app.preferences.vr.tool_arcs;
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].row.iter().map(|item| item.id.clone()).collect::<Vec<_>>(), row);
    }

    /// A hand's actions with those of `down` pressed this frame and the rest let go.
    fn pressing(down: &[usize]) -> [Button; ACTIONS] {
        let mut b: [Button; ACTIONS] = Default::default();
        for k in down {
            b[*k] = Button { down: true, pressed: true, released: false };
        }
        b
    }

    /// A design with a finished sketch of a rectangle, Extrude's dialog open on its profile.
    fn extrude_open() -> solidcraft_ui_egui::scenario::Harness {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
        h.app.run("sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [40, 20]})).unwrap();
        h.app.run("sketch.finish", json!({})).unwrap();
        h.settle();
        h.app.start("solid.extrude");
        h.frames(2);
        assert!(solidcraft_ui_egui::vr_tools::confirmable(&h.app), "Extrude's dialog is open, with its OK");
        h
    }

    /// The window's frames until the OK a hand asked for with Confirm is answered: the hand, and
    /// how it ended.
    fn answered(h: &mut solidcraft_ui_egui::scenario::Harness, watch: &mut confirm::Watch) -> (usize, confirm::Answer) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            h.frames(1);
            if let Some(answer) = watch.answer(&h.app) {
                return answer;
            }
            assert!(std::time::Instant::now() < deadline, "OK was not answered");
        }
    }

    /// The right A with a tool's dialog open confirms it and opens no tool arc, though both are
    /// on that button: the dialog's own OK makes the feature in one undo step and the tool
    /// closes, which the hand that asked is told. A held A asks nothing again. With the tool
    /// closed, the same press is the arc's.
    #[test]
    fn a_with_a_dialog_open_confirms_it_and_opens_no_arc() {
        use confirm::{Answer, Press};
        let mut h = extrude_open();
        let (features, undo) = (h.app.session.doc.features.len(), h.app.session.undo.len());
        let mut vr = Vr::blank(Status::Running);
        let a = pressing(&[CONFIRM, TOOL_ARC]);
        let pressed = vr.confirm.confirm_or_arc(&mut h.app, 1, &a, holding_arc(vr.arc.as_ref(), 1));
        assert_eq!(pressed, Press::Confirm, "Confirm takes the press: no arc opens");
        assert!(vr.arc.is_none());
        assert_eq!(h.app.session.doc.features.len(), features, "nothing is made before the dialog runs its OK");
        assert_eq!(vr.confirm.answer(&h.app), None, "the dialog has not answered yet");
        assert_eq!(vr.confirm.json()["waiting"], json!("right"));
        // Held on: not a press, so nothing more is asked.
        let mut held = a;
        held[CONFIRM].pressed = false;
        held[TOOL_ARC].pressed = false;
        assert_eq!(vr.confirm.confirm_or_arc(&mut h.app, 1, &held, false), Press::Nothing);
        assert_eq!(answered(&mut h, &mut vr.confirm), (1, Answer::Applied));
        assert!(!solidcraft_ui_egui::vr_tools::dialog_open(&h.app), "the tool closed");
        assert_eq!(h.app.session.doc.features.len(), features + 1, "Extrude is made");
        assert_eq!(h.app.session.undo.len(), undo + 1, "in one undo step");
        assert_eq!(vr.confirm.json()["last"], json!("applied"));
        assert_eq!(vr.confirm.answer(&h.app), None, "answered once");
        // Nothing left to confirm: the press is the tool arc's.
        assert_eq!(vr.confirm.confirm_or_arc(&mut h.app, 1, &a, false), Press::Arc);
        assert_eq!(vr.confirm.answer(&h.app), None, "and asks nothing");
        // Confirm on a button of its own does the same, and nothing without a dialog.
        assert_eq!(vr.confirm.confirm_or_arc(&mut h.app, 0, &pressing(&[CONFIRM]), false), Press::Nothing);
        let mut h = extrude_open();
        assert_eq!(vr.confirm.confirm_or_arc(&mut h.app, 0, &pressing(&[CONFIRM]), false), Press::Confirm);
        assert_eq!(answered(&mut h, &mut vr.confirm), (0, Answer::Applied), "the hand that asked");
    }

    /// The right A opens the tool arc as before wherever nothing has an OK to run: nothing open,
    /// a new sketch's plane question, an open sketch, a sketch's drawing tool. None of them is
    /// asked anything.
    #[test]
    fn a_without_a_dialog_to_confirm_opens_the_tool_arc() {
        use confirm::Press;
        use solidcraft_ui_egui::vr_tools;
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let mut watch = confirm::Watch::default();
        let a = pressing(&[CONFIRM, TOOL_ARC]);
        assert_eq!(watch.confirm_or_arc(&mut h.app, 1, &a, false), Press::Arc, "nothing open");
        h.app.start("sketch.create");
        h.frames(2);
        assert!(vr_tools::dialog_open(&h.app) && !vr_tools::confirmable(&h.app), "the plane question has no OK");
        assert_eq!(watch.confirm_or_arc(&mut h.app, 1, &a, false), Press::Arc, "a new sketch's plane question");
        h.frames(2);
        assert!(vr_tools::dialog_open(&h.app), "which stays open, asked nothing");
        assert!(vr_tools::cancel(&mut h.app));
        h.frames(2);
        h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
        h.settle();
        assert!(h.app.session.active_sketch.is_some() && !vr_tools::confirmable(&h.app));
        assert_eq!(watch.confirm_or_arc(&mut h.app, 1, &a, false), Press::Arc, "an open sketch");
        h.app.start("sketch.line");
        h.frames(2);
        assert!(vr_tools::tool_running(&h.app));
        assert_eq!(watch.confirm_or_arc(&mut h.app, 1, &a, false), Press::Arc, "a drawing tool");
        h.frames(2);
        assert!(vr_tools::tool_running(&h.app) && h.app.session.active_sketch.is_some(), "the tool and the sketch go on");
        assert_eq!(watch.answer(&h.app), None, "nothing was asked");
        assert_eq!(watch.json()["waiting"], json!(null));
    }

    /// An OK the dialog refuses (Fillet with no edge picked) keeps it open: the hand that asked
    /// is told the dialog's own words, to be felt as a refusal, and nothing is made.
    #[test]
    fn a_refused_confirm_keeps_the_dialog_and_says_why() {
        use confirm::{Answer, Press};
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        h.app.start("solid.fillet");
        h.frames(2);
        let (features, undo) = (h.app.session.doc.features.len(), h.app.session.undo.len());
        let mut watch = confirm::Watch::default();
        assert_eq!(watch.confirm_or_arc(&mut h.app, 1, &pressing(&[CONFIRM, TOOL_ARC]), false), Press::Confirm);
        let (hand, answer) = answered(&mut h, &mut watch);
        let Answer::Refused(why) = answer else { panic!("not refused: {answer:?}") };
        assert_eq!(hand, 1);
        assert!(!why.is_empty(), "the dialog's own words");
        assert!(solidcraft_ui_egui::vr_tools::dialog_open(&h.app), "the dialog stays");
        assert_eq!((h.app.session.doc.features.len(), h.app.session.undo.len()), (features, undo), "nothing made");
        assert_eq!(watch.json()["last"], json!("refused"));
        assert_ne!(confirm::REFUSED, confirm::DID, "felt unlike the tick");
    }

    /// The right B goes back one step, the first that applies: an open dialog is cancelled (the
    /// design left as it was, though there are steps to undo), else a running drawing tool is
    /// stopped as Esc stops it (the sketch stays open, nothing undone); each with the light tick.
    /// With neither, B does nothing at all, though there are steps to undo: nothing is undone,
    /// nothing said, nothing felt (Undo is the left Y's).
    #[test]
    fn b_cancels_a_dialog_else_stops_a_tool_else_does_nothing() {
        use confirm::Backed;
        use solidcraft_ui_egui::vr_tools;
        let tr = |key: &str| solidcraft_ui_text::tr(key).to_string();
        let mut h = extrude_open();
        let (features, undo) = (h.app.session.doc.features.len(), h.app.session.undo.len());
        assert!(undo > 0, "there are steps to undo");
        let mut watch = confirm::Watch::default();
        watch.see(&h.app);
        assert_eq!((&watch.json()["confirm"], &watch.json()["back"]), (&json!("dialog"), &json!("dialog")));
        assert_eq!(watch.back(&mut h.app, false), Some((Backed::Cancelled, tr("vr.did_cancel"))));
        h.frames(2);
        assert!(!vr_tools::dialog_open(&h.app), "the dialog's own Cancel closed it");
        assert_eq!((h.app.session.doc.features.len(), h.app.session.undo.len()), (features, undo), "the design is unchanged: nothing undone");
        // A drawing tool in an open sketch: stopped, the sketch kept.
        h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
        h.settle();
        h.app.start("sketch.line");
        h.frames(2);
        assert!(vr_tools::tool_running(&h.app));
        let undo = h.app.session.undo.len();
        watch.see(&h.app);
        assert_eq!((&watch.json()["confirm"], &watch.json()["back"]), (&json!(null), &json!("tool")));
        assert_eq!(watch.back(&mut h.app, false), Some((Backed::Stopped, tr("vr.did_stop_tool"))));
        assert!(!vr_tools::tool_running(&h.app), "the tool is stopped");
        assert!(h.app.session.active_sketch.is_some(), "the sketch stays open");
        assert_eq!(h.app.session.undo.len(), undo, "and nothing is undone");
        // Nothing open and nothing running: nothing at all, the steps to undo left as they are.
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let (features, undo) = (h.app.session.doc.features.len(), h.app.session.undo.len());
        assert!(undo > 0, "there are steps to undo");
        watch.see(&h.app);
        assert_eq!(watch.json()["back"], json!(null));
        assert_eq!(watch.back(&mut h.app, false), None, "no word and no buzz");
        h.frames(2);
        assert_eq!((h.app.session.doc.features.len(), h.app.session.undo.len(), h.app.session.redo.len()), (features, undo, 0), "nothing undone");
        for did in [Backed::Cancelled, Backed::Stopped] {
            assert_eq!(did.pulse(), confirm::DID, "{did:?}: the light tick");
            assert!(did.words().is_some(), "{did:?}: said at the hand");
        }
        assert_eq!(Backed::Nothing.words(), None);
    }

    /// Arranging the tool arc keeps B: with the hand on the arc Back does nothing (nothing is
    /// cancelled or undone) and B takes the tool under the hand out of the row, as before; its A
    /// picks a tool up and confirms no dialog. The other hand's Back still goes back.
    #[test]
    fn arranging_the_arc_keeps_b_and_a_for_the_arc() {
        use confirm::{Backed, Press};
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let mut vr = Vr::blank(Status::Running);
        let mut open = opened_arc(&h);
        assert!(pin_arc(&h.app, &mut open));
        vr.arc = Some(open);
        assert!(holding_arc(vr.arc.as_ref(), 1) && !holding_arc(vr.arc.as_ref(), 0));
        // A dialog opened meanwhile (from the desktop, or the tools window with the other hand).
        h.app.start("solid.fillet");
        h.frames(2);
        assert!(solidcraft_ui_egui::vr_tools::confirmable(&h.app));
        let undo = h.app.session.undo.len();
        assert_eq!(vr.confirm.back(&mut h.app, holding_arc(vr.arc.as_ref(), 1)), None, "B is the arc's");
        let a = pressing(&[CONFIRM, TOOL_ARC]);
        assert_eq!(vr.confirm.confirm_or_arc(&mut h.app, 1, &a, holding_arc(vr.arc.as_ref(), 1)), Press::Arc, "A is the arc's too");
        h.frames(2);
        assert!(solidcraft_ui_egui::vr_tools::dialog_open(&h.app), "the dialog was neither cancelled nor confirmed");
        assert_eq!(h.app.session.undo.len(), undo, "and nothing was undone");
        assert_eq!(vr.confirm.answer(&h.app), None);
        // B takes the tool under the hand out of the row, as before.
        let open = vr.arc.as_mut().expect("the arc is still arranged");
        let row = open.arc.items().len();
        open.arc.edit(0.0, false, false);
        assert_eq!(open.arc.edit(0.0, false, true), Some(tool_arc::EDIT_PULSE));
        assert_eq!(open.arc.items().len(), row - 1, "one tool fewer");
        // The other hand's Back goes back: the dialog is cancelled.
        let back = vr.confirm.back(&mut h.app, holding_arc(vr.arc.as_ref(), 0));
        assert_eq!(back.map(|(did, _)| did), Some(Backed::Cancelled));
        h.frames(2);
        assert!(!solidcraft_ui_egui::vr_tools::dialog_open(&h.app));
    }

    /// Scripted hands (`vr.hands`) press Confirm and Back through the buttons the settings bind
    /// them to: out of the box the right A is Confirm and the tool arc, the right B is Back; the
    /// left Y is Undo and the left X is left free (Redo has no button). The menu buttons start no
    /// action the settings bind (the left one is the Browser menu's own; the right one does
    /// nothing). `vr.state` lists Confirm and Back among a hand's actions held, and says what each
    /// would do now: with nothing open, Back nothing.
    #[test]
    fn scripted_hands_press_confirm_and_back_and_the_state_says_what_they_would_do() {
        let set = VrSettings::default();
        let held = |script: VirtualHand| script.over(&HandInput::NONE, &UNTRACKED_HEAD, None);
        let a = held(VirtualHand { primary: Some(true), ..VirtualHand::default() });
        let b = held(VirtualHand { secondary: Some(true), ..VirtualHand::default() });
        let menu = held(VirtualHand { menu: Some(true), ..VirtualHand::default() });
        let on = |hand: &HandInput, i: usize| {
            let actions = [
                ("grab", &set.grab),
                ("select", &set.select),
                ("put_back", &set.put_back),
                ("section", &set.section),
                ("tool_arc", &set.tool_arc),
                ("confirm", &set.confirm),
                ("back", &set.back),
                ("undo", &set.undo),
                ("redo", &set.redo),
            ];
            actions.into_iter().filter(|(_, binding)| action_value(hand, binding, i) > 0.5).map(|(name, _)| name).collect::<Vec<_>>()
        };
        assert_eq!(on(&a, 1), ["tool_arc", "confirm"], "the right A");
        assert_eq!(on(&b, 1), ["back"], "the right B: back");
        assert!(on(&menu, 0).is_empty() && on(&menu, 1).is_empty(), "the menu buttons start no bound action");
        assert_eq!((on(&a, 0), on(&b, 0)), (Vec::<&str>::new(), vec!["undo"]), "the left X does nothing, the left Y undoes");

        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let mut vr = Vr::blank(Status::Running);
        vr.buttons[1] = pressing(&[CONFIRM, BACK]);
        vr.confirm.see(&h.app);
        let state = vr.state(std::time::Instant::now());
        assert_eq!(state["hands"]["right"]["actions_down"], json!(["confirm", "back"]));
        assert_eq!(state["hands"]["left"]["actions_down"], json!([]));
        assert_eq!(state["confirm_back"], json!({"confirm": null, "back": null, "waiting": null, "last": null}), "B undoes nothing");
        h.app.start("solid.fillet");
        h.frames(2);
        vr.confirm.see(&h.app);
        let state = vr.state(std::time::Instant::now());
        assert_eq!((&state["confirm_back"]["confirm"], &state["confirm_back"]["back"]), (&json!("dialog"), &json!("dialog")));
    }

    /// Holding Select opens nothing, however long: no menu stands at either hand, the Browser
    /// menu stays shut and the trigger reaches the rest of the frame as it is, and `vr.state`
    /// lists no menu among what a hand holds, with Select among its actions held.
    #[test]
    fn holding_select_opens_nothing() {
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 20, "width": 10, "height": 5})).unwrap();
        h.settle();
        let mut vr = Vr::blank(Status::Running);
        let aim = Pose { position: [-0.2, 1.2, -0.4], ..Pose::IDENTITY };
        let select = HandInput { trigger: 1.0, aim: Some(aim), ..HandInput::NONE };
        for _ in 0..200 {
            let read = vr.browser_menu.take([select; 2], false);
            assert_eq!(read.map(|h| h.trigger), [1.0; 2], "Select is the rest of the frame's");
            let step = browser_menu::Step { hands: &read, head: Some([0.0, 1.6, 0.0]), back: None, holding: false, dt: 0.011 };
            assert_eq!(vr.browser_menu.step(&mut h.app, step).pulses, [None, None]);
            vr.buttons = [pressing(&[SELECT]), pressing(&[SELECT])];
        }
        let state = vr.state(std::time::Instant::now());
        assert_eq!(state["browser_menu"]["open"], false);
        assert!(state.get("menu").is_none(), "no ring menu in the state: {state}");
        for hand in ["left", "right"] {
            assert_eq!(state["hands"][hand]["holds"], json!([]), "{hand}");
            assert_eq!(state["hands"][hand]["actions_down"], json!(["select"]), "{hand}");
        }
    }

    /// From a fresh start, the tool arc never opened and nothing open, the belt and the windows
    /// can be moved while the other hand's ray rests on the model. That ray is the design's
    /// pointer then, and a grip going on is its "add" (`select`) and a grab at once, as the frame
    /// reads it (the grip, then the belt's and the windows' own presses): of the model beside
    /// the interface, of the belt's handle or a window's bar with its hand's ray on them.
    #[test]
    fn the_belt_and_the_windows_move_from_the_start_with_the_other_ray_on_the_model() {
        use solidcraft_ui_egui::vr_settings::{BeltPlace, BrowserSide};
        let mut h = solidcraft_ui_egui::scenario::Harness::new();
        let made = json!({"length": 20, "width": 10, "height": 5, "corner": [-10, -5, 0], "operation": "new_body", "body_name": "Block"});
        h.app.run("solid.box", made).unwrap();
        h.settle();
        h.app.set_origin_shown(false);
        h.app.session.selection.clear();
        let set = VrSettings::default();
        let mut vr = Vr::blank(Status::Running);
        assert!(vr.arc.is_none() && vr.arc_last.is_none(), "the tool arc was never opened");
        // The right hand's ray rests on the model's top face, with nothing open: it is the
        // design's pointer (the model stands in the room as it is in the design).
        let placed = Transform { scale: 1.0, ..Transform::MILLIMETRES };
        let resting = Pose { position: [2.0, 1.0, 105.0], ..Pose::IDENTITY };
        let hands = [HandInput::NONE, HandInput { aim: Some(resting), ..HandInput::NONE }];
        assert!(vr.selecting.frame(&mut vr.design_pointer, &set, vr_point::wanted(&h.app), None), "nothing open: the rays pick");
        vr.design_pointer.point(&mut h.app, &placed, &resting, 1000.0);
        vr.selecting.see(&h.app, &vr.design_pointer, Some(1), &hands, Some(&placed), 0.0);
        // The left hand's grip as the frame reads it: what its ray is on first, then the grip.
        let read_grip = |vr: &mut Vr, down: bool, pressed: bool| {
            let grab = Button { down, pressed, released: false };
            vr.selecting.take_grip(0, &grab);
            grab
        };
        let hand = [-0.2, 1.2, -0.1];
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let toward = |p: [f64; 3]| unit3([0, 1, 2].map(|k| p[k] - hand[k])).expect("a way to it");
        // Off the belt and the windows, the grip is the model's grab, and the other hand's add.
        let grab = read_grip(&mut vr, true, true);
        assert!(grab.down && grab.pressed && vr.selecting.adding(1), "beside the interface: a grab, and the add");
        read_grip(&mut vr, false, false);

        // The belt at the top with the Browser's window beside it, in front of a head at the
        // room's origin, 1.6 m up.
        let head = [0.0, 1.6, 0.0];
        vr.belt.window = true;
        let stand = |belt: &mut belt::Belt, hands| {
            belt.place(head, [0.0, 0.0, 1.0], BeltPlace::Top, 0.4, 0.35, 0.6, 0.045, 0, hands, (0.42, BrowserSide::Left))
        };
        let layout = stand(&mut vr.belt, [None, None]);
        let area = layout.window.expect("the Browser's window stands beside the belt");
        let points = egui::vec2(set.browser_width, set.browser_width / belt::WINDOW_RATIO as f32);
        let pm = f64::from(set.browser_height) / f64::from(points.y);
        vr.browser_frame.fit(points, window_frame::BROWSER_MIN, window_frame::BROWSER_MAX, pm);
        let beside = window_frame::Surface::Bent { area, bend: layout.bend };
        vr.browser_frame.stands = Some(beside);

        // The left ray on the window's bar, 26 points under its bottom edge: the grip takes it.
        let bar = layout.bend.on_curve(&area, [0.5, 1.0 + 26.0 * pm / area.height], 0.0).expect("under the window");
        let on_bar = (hand, toward(bar));
        let hit = vr.browser_frame.hit(on_bar.0, on_bar.1);
        assert!(matches!(hit, Some((window_frame::On::Handle(window_frame::Handle::Bar), _))), "{hit:?}");
        let (_, controls) = window_frame::split([hit, None]);
        vr.browser_frame.set_hover(controls, 0.0);
        let grab = read_grip(&mut vr, true, true);
        assert!(grab.down && grab.pressed, "on the window's bar the grip is a grab at once");
        vr.browser_frame.press([Button::default(); 2], [grab, Button::default()], [Some(on_bar), None], 0.0);
        assert_eq!((vr.browser_frame.moving_hand(), vr.browser_frame.grip_hand()), (Some(0), Some(0)), "the window is carried by its bar");
        let carried = vr.browser_frame.step([Some((hand, toward([bar[0] + 0.2, bar[1], bar[2]]))), None], Some(head), Some(beside), 0.1);
        assert!(carried.is_some_and(|place| (place.middle[0] - area.middle[0]).abs() > 0.05), "and goes with the ray: {carried:?}");
        let let_go = read_grip(&mut vr, false, false);
        vr.browser_frame.press([Button::default(); 2], [let_go, Button::default()], [Some(on_bar), None], 0.2);
        assert_eq!(vr.browser_frame.moving_hand(), None, "let go");
        // The trigger on the bar takes it too.
        let select = Button { down: true, pressed: true, released: false };
        vr.browser_frame.press([select, Button::default()], [Button::default(); 2], [Some(on_bar), None], 0.3);
        assert_eq!((vr.browser_frame.moving_hand(), vr.browser_frame.grip_hand()), (Some(0), None), "by Select");
        vr.browser_frame.let_go();

        // The left ray on the belt's handle: the grip takes the belt, which goes with the hand.
        let on_handle = layout.hit(hand, toward(layout.handle));
        assert_eq!(on_handle.map(|(spot, _)| spot), Some(belt::Spot::Handle));
        vr.belt.hover[0] = on_handle;
        let grab = read_grip(&mut vr, true, true);
        assert!(grab.down && grab.pressed, "on the belt's handle the grip is a grab at once");
        if grab.pressed && vr.belt.held.is_none() && vr.belt.hover[0].is_some() {
            vr.belt.grab(0, (hand, axes));
        }
        assert_eq!(vr.belt.held.map(|held| held.hand), Some(0), "the belt is held");
        let moved = stand(&mut vr.belt, [Some(([hand[0] + 0.1, hand[1] + 0.05, hand[2]], axes)), None]);
        let by = [0, 1, 2].map(|k| moved.panel.middle[k] - layout.panel.middle[k]);
        assert!((by[0] - 0.1).abs() < 1e-9 && (by[1] - 0.05).abs() < 1e-9 && by[2].abs() < 1e-9, "it went with the hand: {by:?}");

        // The right hand reaching up to a belt at the top may be in the "pull the headset off"
        // gesture's area beside the head: its grip going on with its ray on the belt is the
        // belt's, not the gesture's, which would keep it from everything else.
        use solidcraft_vr::pull_off::{HandReach, PullOff, Reach, Zone};
        let free: [Button; ACTIONS] = Default::default();
        // The right grip going on in the middle of its area: whether the gesture armed.
        let grips = |gesture: &mut PullOff, holds: bool| {
            let frame = |press: f32| Reach {
                hands: [HandReach::default(), HandReach { press, grip: press, away: Some(0.0), holds, touches: false }],
                radius: Zone::DEFAULT.radius,
                pull: Zone::DEFAULT.pull,
            };
            gesture.step(&frame(0.0));
            gesture.step(&frame(1.0)).armed[1]
        };
        vr.belt.held = None;
        vr.belt.hover = [None, None];
        let taken = on_interface(&vr.belt, &vr.window_hover, &vr.options, &vr.browser_frame, 1);
        let holds = pull_off::hand_holds(1, &free, &vr.belt, Section::Off, None, taken);
        assert!(grips(&mut PullOff::default(), holds), "beside the head with its ray on nothing: the gesture's");
        vr.belt.hover[1] = on_handle;
        let taken = on_interface(&vr.belt, &vr.window_hover, &vr.options, &vr.browser_frame, 1);
        let holds = pull_off::hand_holds(1, &free, &vr.belt, Section::Off, None, taken);
        assert!(!grips(&mut PullOff::default(), holds), "with its ray on the belt: the belt's");
    }

    /// Put in front of the user, the belt is centred on the way they face and square to it, at
    /// the top and at the bottom, whichever way the head is turned and however far it looks up
    /// or down; so is a window moved in front of them. A head that jumps just after the start
    /// (its tracking settling) has the belt put in front again as it then looks, not left where
    /// the first frames' head had it; a head that turns as heads do moves nothing, and once the
    /// user has touched anything no jump does.
    #[test]
    fn the_belt_is_put_square_to_the_way_the_user_faces_also_after_the_head_jumps() {
        use solidcraft_ui_egui::vr_settings::{BeltPlace, BrowserSide};
        const DISTANCE: f64 = 0.35;
        // The back of a head turned `yaw` degrees to the left of −Z and looking `pitch` down.
        let back_of = |yaw: f64, pitch: f64| {
            let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
            [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()]
        };
        let stand = |belt: &mut belt::Belt, at: BeltPlace, head: [f64; 3], back: [f64; 3]| {
            belt.place(head, back, at, 0.4, DISTANCE, 0.6, 0.045, 0, [None, None], (0.42, BrowserSide::Left))
        };
        // The way faced along the floor, and the user's right.
        let facing = |back: [f64; 3]| {
            let ahead = unit3([-back[0], 0.0, -back[2]]).expect("a way faced");
            (ahead, [-ahead[2], 0.0, ahead[0]])
        };
        let square = |layout: &belt::Layout, head: [f64; 3], back: [f64; 3], what: &str| {
            let (ahead, right) = facing(back);
            let to = [0, 1, 2].map(|k| layout.panel.middle[k] - head[k]);
            let along = to[0] * ahead[0] + to[2] * ahead[2];
            let aside = to[0] * right[0] + to[2] * right[2];
            assert!((along - DISTANCE).abs() < 1e-9 && aside.abs() < 1e-9, "{what}: centred on the way faced: {along} ahead, {aside} aside");
            let (first, last) = (layout.groups[0], layout.groups[layout.groups.len() - 1]);
            let across = [0, 1, 2].map(|k| last[k] - first[k]);
            let lean = across[0] * ahead[0] + across[2] * ahead[2];
            assert!(lean.abs() < 1e-9 && across[1].abs() < 1e-9, "{what}: square to it and level: {across:?}");
            assert!(across[0] * right[0] + across[2] * right[2] > 0.1, "{what}: left to right as the user sees it");
        };
        for at in [BeltPlace::Top, BeltPlace::Bottom] {
            for (yaw, pitch) in [(0.0, 0.0), (90.0, 0.0), (-135.0, 40.0), (37.0, -25.0), (180.0, 60.0)] {
                let (head, back) = ([0.4, 1.55, -0.3], back_of(yaw, pitch));
                let layout = stand(&mut belt::Belt::default(), at, head, back);
                square(&layout, head, back, &format!("{at:?}, turned {yaw}°, looking {pitch}° down"));
                // A window moved in front of the user goes by the same way faced.
                let (ahead, right) = facing(back);
                let window = options::Place::in_front_of_belt(head, back, [0.3, 0.4], at).expect("a place in front");
                let to = [0, 1, 2].map(|k| window.middle[k] - head[k]);
                assert!((to[0] * ahead[0] + to[2] * ahead[2] - options::DISTANCE).abs() < 1e-9 && (to[0] * right[0] + to[2] * right[2]).abs() < 1e-9);
                assert!(
                    (0..3).all(|k| (window.right[k] - right[k]).abs() < 1e-9),
                    "{at:?} {yaw}: the window's right is the user's: {:?}",
                    window.right
                );
            }
        }

        let middle = |layout: &belt::Layout| layout.panel.middle;
        let apart = |a: [f64; 3], b: [f64; 3]| between(a, b);
        for at in [BeltPlace::Top, BeltPlace::Bottom] {
            let mut vr = Vr::blank(Status::Running);
            let frame = 1.0 / 72.0;
            // The first frames: the head as the VR software has it before its tracking settles.
            let before = ([0.0, 0.0, 0.0], back_of(0.0, 0.0));
            let mut first = None;
            for k in 0..3 {
                assert!(!head_jumped(&mut vr.head_watch, &mut vr.belt, Some(before), f64::from(k) * frame, false), "frame {k}");
                first = Some(stand(&mut vr.belt, at, before.0, before.1));
            }
            let first = first.expect("placed");
            square(&first, before.0, before.1, "the first frames");
            // Then the head is where it really is: a quarter turn round, standing elsewhere.
            let after = ([1.2, 1.6, -0.4], back_of(90.0, 10.0));
            assert!(head_jumped(&mut vr.head_watch, &mut vr.belt, Some(after), 3.0 * frame, false), "{at:?}: the head jumped");
            let again = stand(&mut vr.belt, at, after.0, after.1);
            square(&again, after.0, after.1, "after the jump");
            assert!(apart(middle(&again), middle(&first)) > 1.0, "{at:?}: not left where the first frames' head had it");
            // The head turning as heads do: the belt is left where it was put.
            for k in 0..72 {
                let turned = (after.0, back_of(90.0 + f64::from(k) * 2.0, 10.0));
                assert!(!head_jumped(&mut vr.head_watch, &mut vr.belt, Some(turned), (4.0 + f64::from(k)) * frame, false), "{at:?}: frame {k}");
                assert!(apart(middle(&stand(&mut vr.belt, at, turned.0, turned.1)), middle(&again)) < 1e-12, "{at:?}: left where it was put");
            }
            // Once the user has pressed anything, where it stands is theirs: no jump moves it.
            assert!(!head_jumped(&mut vr.head_watch, &mut vr.belt, Some(after), 2.0, true));
            assert!(!head_jumped(&mut vr.head_watch, &mut vr.belt, Some(before), 2.0 + frame, false), "{at:?}: touched");
            assert!(apart(middle(&stand(&mut vr.belt, at, before.0, before.1)), middle(&again)) < 1e-12, "{at:?}: left where it was");
        }
    }

    /// While the arc is arranged every item but Reset has a thin ring in the accent, the one the
    /// hand is on (and the one it carries) a wide one, the one it opens on its dot; its "+"s are
    /// the plus, Reset its word without a ring. The name at the controller says what the hand is
    /// on, or carries.
    #[test]
    fn an_arranged_arcs_items_are_ringed_and_it_has_its_plus_and_reset() {
        let mut open = open_arc();
        let tools = ["solid.extrude", "solid.fillet", "solid.shell", "solid.chamfer"].map(String::from).to_vec();
        assert!(open.arc.pin(tools, Vec::new(), 0));
        for _ in 0..50 {
            open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
            open.arc.edit(0.0, false, false);
        }
        let looks = |open: &ArcOpen| {
            let mut out: [Option<Board>; BOARDS] = std::array::from_fn(|_| None);
            arc_boards(&mut out, open, 0.2, None);
            open.arc
                .cards()
                .into_iter()
                .filter_map(|c| {
                    let board = out[arc_slot(c.place)?].clone()?;
                    let name = open.arc.tool_of(c.entry).map(str::to_string).unwrap_or_else(|| format!("{:?}", c.entry));
                    Some((name, board.text, board.look))
                })
                .collect::<Vec<_>>()
        };
        let shown = looks(&open);
        let of = |name: &str| shown.iter().find(|(n, ..)| n == name).map(|(_, text, look)| (text.clone(), *look));
        let icon = |ring, home| sign::Look::ArcIcon { icon: Some("fillet"), fade: 100, ring, home };
        assert_eq!(of("solid.extrude"), Some((String::new(), icon(sign::Ring::Wide, true))), "under the hand, the one it opens on");
        assert_eq!(of("solid.shell"), Some((String::new(), icon(sign::Ring::Thin, false))));
        let reset = solidcraft_ui_text::tr("vr.arc_reset").to_string();
        assert_eq!(of("Reset"), Some((reset, sign::Look::ArcIcon { icon: None, fade: 100, ring: sign::Ring::None, home: false })));
        let pluses = shown
            .iter()
            .filter(|(_, text, look)| {
                text.is_empty() && matches!(look, sign::Look::ArcIcon { icon: Some(sign::PLUS_ICON), ring: sign::Ring::Thin, .. })
            })
            .count();
        assert_eq!(pluses, 2, "a \"+\" at each end: {shown:?}");
        assert_eq!(arc_label(&open).as_deref(), Some("solid.extrude"));
        assert_eq!(open.arc.edit(0.5, false, false), Some(tool_arc::EDIT_PULSE), "the one under the hand picked up");
        open.arc.update(0.01, &ARC_HAND, &ARC_HAND);
        let carried = looks(&open).into_iter().find(|(n, ..)| n == "solid.extrude").map(|(_, _, look)| look);
        assert!(matches!(carried, Some(sign::Look::ArcIcon { ring: sign::Ring::Wide, .. })), "{carried:?}");
        assert_eq!(arc_label(&open).as_deref(), Some("solid.extrude"), "the one carried");
    }

    /// A curve round an upright axis through the room's origin, with a board 0.6 m out in front.
    fn bend_and_board() -> (belt::Bend, [f64; 3]) {
        (belt::Bend { axis: [0.0, 1.0, 0.0], up: [0.0, 1.0, 0.0] }, [0.0, 1.2, -0.6])
    }

    /// A board bent round the belt's curve: every corner on the curve, the strips running left to
    /// right across the picture without a gap, as wide as the board, never more than
    /// [`MAX_STRIPS`] however wide it is.
    #[test]
    fn a_bent_board_stands_on_the_curve_in_at_most_sixteen_strips() {
        let (bend, at) = bend_and_board();
        for width in [0.001, 0.05, 0.2, 0.32, 1.0, 3.0, 1e6] {
            let strips = bent(at, &bend, width, 0.1).expect("a board");
            assert!((1..=MAX_STRIPS).contains(&strips.len()), "{width}: {}", strips.len());
            assert_eq!(strips[0].1[0], 0.0);
            assert_eq!(strips[strips.len() - 1].1[1], 1.0);
            for pair in strips.windows(2) {
                assert_eq!(pair[0].1[1], pair[1].1[0], "no gap across the picture");
                assert_eq!(pair[0].0[1], pair[1].0[0], "nor in the room");
            }
            for (corners, _) in &strips {
                for c in corners {
                    let r = (c[0] * c[0] + c[2] * c[2]).sqrt();
                    assert!((r - 0.6).abs() < 1e-9, "{width}: on the curve: {r}");
                    assert!((c[1] - 1.15).abs() < 1e-9 || (c[1] - 1.25).abs() < 1e-9, "upright, as tall as asked: {c:?}");
                }
            }
            if width < 1.0 {
                // As wide along the curve as asked (the angle it spans times the radius).
                let [left, right] = [strips[0].0[0], strips[strips.len() - 1].0[1]];
                let span = (left[0].atan2(-left[2]) - right[0].atan2(-right[2])).abs() * 0.6;
                assert!((span - width).abs() < 1e-9, "{width}: {span}");
                assert!(left[0] < right[0], "left to right seen from the axis");
            }
        }
        assert_eq!(bent(at, &bend, 1e6, 0.1).map(|s| s.len()), Some(MAX_STRIPS), "capped");
    }

    /// A board of no size, one whose size is not a number, or one on the curve's axis is not
    /// drawn.
    #[test]
    fn a_board_of_no_size_or_on_the_axis_is_not_bent() {
        let (bend, at) = bend_and_board();
        for (width, height) in [(0.0, 0.1), (0.1, 0.0), (-0.1, 0.1), (f64::NAN, 0.1), (0.1, f64::NAN), (f64::INFINITY, 0.1), (0.1, f64::INFINITY)] {
            assert!(bent(at, &bend, width, height).is_none(), "{width} × {height}");
        }
        assert!(bent([0.0, 3.0, 0.0], &bend, 0.1, 0.1).is_none(), "on the axis");
        assert!(bent([f64::NAN; 3], &bend, 0.1, 0.1).is_none(), "nowhere");
    }

    /// A point of a bent board's picture, put in the room by [`bent`] and found again on the
    /// board by [`belt::Bend::on_area`], is where it was on the picture: the drawn board and its
    /// hit test agree.
    #[test]
    fn a_point_on_a_bent_board_is_found_where_it_was_on_the_picture() {
        let (bend, at) = bend_and_board();
        let area = belt::Area { middle: at, width: 0.3, height: 0.4 };
        let strips = bent(at, &bend, area.width, area.height).expect("a board");
        for (corners, [u0, u1]) in &strips {
            for (corner, expected) in corners.iter().zip([[*u0, 0.0], [*u1, 0.0], [*u1, 1.0], [*u0, 1.0]]) {
                let uv = bend.on_area(&area, *corner);
                assert!((uv[0] - f64::from(expected[0])).abs() < 1e-6 && (uv[1] - f64::from(expected[1])).abs() < 1e-6, "{uv:?} {expected:?}");
            }
        }
    }
}
