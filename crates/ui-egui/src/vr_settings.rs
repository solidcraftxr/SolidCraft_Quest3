//! VR settings (Preferences › XR › VR, docs/vr.md): which button does what, and how the grabs, the
//! belt and the signs behave. Each one applies at once, also while the headset is on: what feels
//! right in VR differs from person to person, so a way of working is tried by changing a setting,
//! not by a new build. The defaults are what the viewer did before these were settings, but for
//! the two-hand grab: out of the box both hands turn the model too ([`TwoHands::Equal`], new with
//! layout 4), where the viewer without settings (`solidcraft_vr::grab::Mode::default`) only
//! scales and moves it, the tool arc on the right A (layout 5), the stick's labels off
//! (layout 6), Confirm on the right A and Back on the right B (layout 8), no button for Undo and
//! Redo, which leaves the left X and Y free (layout 9), and Undo on the left Y (layout 10).
//! Settings saved for an older layout take the newer defaults once, when they are read
//! ([`VrSettings::migrate`]). Settings of the ring menu, which the headset no longer has (its
//! button, slots, groups and sizes), are passed over when saved settings are read.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::SolveApp;
use crate::ui_kit;

/// A controller's physical input, as the VR software reports it (tracked hands: a pinch is the
/// trigger, a closed hand the grip).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    Trigger,
    Grip,
    /// A (X on a left Touch controller).
    Primary,
    /// B (Y on a left Touch controller).
    Secondary,
    StickClick,
    Menu,
}

impl Input {
    /// Every input, in the order the page lists them.
    pub const ALL: [Input; 6] = [Input::Trigger, Input::Grip, Input::Primary, Input::Secondary, Input::StickClick, Input::Menu];

    /// Its name on the page (a catalogue entry).
    fn words(self) -> &'static str {
        match self {
            Input::Trigger => "prefs.vr.input_trigger",
            Input::Grip => "prefs.vr.input_grip",
            Input::Primary => "prefs.vr.input_primary",
            Input::Secondary => "prefs.vr.input_secondary",
            Input::StickClick => "prefs.vr.input_stick_click",
            Input::Menu => "prefs.vr.input_menu",
        }
    }
}

/// The inputs that do an action, on each hand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Binding {
    pub left: Vec<Input>,
    pub right: Vec<Input>,
}

impl Binding {
    /// `left` on the left hand, `right` on the right.
    fn of(left: &[Input], right: &[Input]) -> Binding {
        Binding { left: left.to_vec(), right: right.to_vec() }
    }

    /// The inputs on hand `i` (0 left, 1 right).
    pub fn on(&self, i: usize) -> &[Input] {
        match i {
            0 => &self.left,
            1 => &self.right,
            _ => &[],
        }
    }

    /// Whether `input` on hand `i` does the action.
    pub fn reads(&self, i: usize, input: Input) -> bool {
        self.on(i).contains(&input)
    }

    /// No input does the action.
    pub fn is_empty(&self) -> bool {
        self.left.is_empty() && self.right.is_empty()
    }

    /// The inputs on hand `i` (0 left, 1 right) to change; `None` past the right hand.
    fn on_mut(&mut self, i: usize) -> Option<&mut Vec<Input>> {
        match i {
            0 => Some(&mut self.left),
            1 => Some(&mut self.right),
            _ => None,
        }
    }

    /// Takes `input` off hand `i` (a chip's Remove); the other hand and the other inputs stay.
    pub fn remove(&mut self, i: usize, input: Input) {
        if let Some(list) = self.on_mut(i) {
            list.retain(|x| *x != input);
        }
    }

    /// Puts `input` on hand `i` (the "+" menu), once: an input the hand has already is not added
    /// again.
    pub fn add(&mut self, i: usize, input: Input) {
        if let Some(list) = self.on_mut(i)
            && !list.contains(&input)
        {
            list.push(input);
        }
    }

    /// The inputs the "+" menu offers for hand `i`: those it does not have yet (none past the
    /// right hand).
    pub fn unused(&self, i: usize) -> Vec<Input> {
        if i > 1 {
            return Vec::new();
        }
        Input::ALL.into_iter().filter(|x| !self.reads(i, *x)).collect()
    }

    /// This binding without the inputs any of `others` has on the same hand: what is left starts
    /// nothing else.
    fn free_of(&self, others: &[&Binding]) -> Binding {
        let free = |i: usize| self.on(i).iter().copied().filter(|x| !others.iter().any(|b| b.reads(i, *x))).collect();
        Binding { left: free(0), right: free(1) }
    }
}

/// The layout of the buttons the defaults are for: saved settings of an older layout get the
/// buttons (and the stick) of this one once, the rest kept.
pub const LAYOUT: u32 = 14;

/// One hand's controller moved by hand on top of where the VR software puts it (its grip): its
/// model, and what stands around it (the grab sphere, the tool arc's hovered name) with it, about
/// the grip. The rays stay where the VR software aims them. Missing in settings saved before it,
/// and out of the box: none.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControllerFit {
    /// Moved to the controller's own right (centimetres).
    pub right_cm: f32,
    /// Moved along its own up (centimetres).
    pub up_cm: f32,
    /// Moved toward where it points (centimetres).
    pub forward_cm: f32,
    /// Tilted about its right, its front up (degrees).
    pub tilt: f32,
    /// Turned about its up, its front to the left (degrees).
    pub turn: f32,
    /// Rolled about its length, its right side up (degrees).
    pub roll: f32,
    /// Made this many times as big, about its grip.
    pub scale: f32,
}

impl ControllerFit {
    /// No adjustment: where the VR software puts the controller.
    pub const NONE: ControllerFit = ControllerFit { right_cm: 0.0, up_cm: 0.0, forward_cm: 0.0, tilt: 0.0, turn: 0.0, roll: 0.0, scale: 1.0 };

    /// Every number within its range ([`FIT_OFFSET_CM`], [`FIT_ANGLE`], [`FIT_SCALE`]); one that
    /// is not a number is none.
    fn sane(&self) -> ControllerFit {
        let n = ControllerFit::NONE;
        ControllerFit {
            right_cm: within(self.right_cm, FIT_OFFSET_CM, n.right_cm),
            up_cm: within(self.up_cm, FIT_OFFSET_CM, n.up_cm),
            forward_cm: within(self.forward_cm, FIT_OFFSET_CM, n.forward_cm),
            tilt: within(self.tilt, FIT_ANGLE, n.tilt),
            turn: within(self.turn, FIT_ANGLE, n.turn),
            roll: within(self.roll, FIT_ANGLE, n.roll),
            scale: within(self.scale, FIT_SCALE, n.scale),
        }
    }
}

impl Default for ControllerFit {
    fn default() -> ControllerFit {
        ControllerFit::NONE
    }
}

/// How far a controller can be moved by hand each way (centimetres)...
pub const FIT_OFFSET_CM: std::ops::RangeInclusive<f32> = -10.0..=10.0;
/// ...turned each way (degrees)...
pub const FIT_ANGLE: std::ops::RangeInclusive<f32> = -90.0..=90.0;
/// ...and scaled.
pub const FIT_SCALE: std::ops::RangeInclusive<f32> = 0.8..=1.2;

/// The tool arc's tuning (docs/vr.md, "The tool arc"): the headset's arc takes these as its
/// settings (`solidcraft_vr::tool_arc::Settings`, the same numbers in centimetres and degrees),
/// live while it is open. Missing in settings saved before them, and out of the box: the arc's
/// own defaults.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArcTuning {
    /// How far along the controller's ray the row's middle opens (centimetres).
    pub forward_cm: f32,
    /// How far above that point (centimetres).
    pub up_cm: f32,
    /// How far the row's facing is turned to the left (degrees).
    pub angle: f32,
    /// How curved the row is (0: straight).
    pub curve: f32,
    /// How many times the pointer's move along the row the row slides the other way.
    pub slide: f32,
    /// How many times the rise past the raise a column slides toward the hand.
    pub column_slide: f32,
    /// How far the pointer rises before a column opens (centimetres).
    pub raise_cm: f32,
    /// How far the row follows the hand in and out (centimetres).
    pub follow_cm: f32,
    /// What share of the controller's turn the row turns with.
    pub turn_follow: f32,
    /// How strongly tilting points along a column, and turning along the row (1: a true pointer).
    pub tilt_gain: f32,
    pub yaw_gain: f32,
    /// A tilt or turn that counts for nothing (degrees).
    pub wobble: f32,
    /// How strong the tick is (0: none).
    pub tick: f32,
}

impl ArcTuning {
    /// The arc's own tuning (`tool_arc::Settings::default`, which the headset's tests keep it
    /// equal to).
    pub const STOCK: ArcTuning = ArcTuning {
        forward_cm: 11.0,
        up_cm: 0.0,
        angle: 0.0,
        curve: 0.8,
        slide: 2.0,
        column_slide: 2.0,
        raise_cm: 2.8,
        follow_cm: 6.0,
        turn_follow: 0.3,
        tilt_gain: 1.0,
        yaw_gain: 1.0,
        wobble: 0.0,
        tick: 0.6,
    };

    /// Every number within its range ([`ARC_TUNING`]); one that is not a number is the stock one.
    fn sane(&self) -> ArcTuning {
        let mut out = *self;
        let mut stock = ArcTuning::STOCK;
        for f in ARC_TUNING {
            let d = *(f.field)(&mut stock);
            let v = (f.field)(&mut out);
            *v = within(*v, f.range, d);
        }
        out
    }
}

/// One number of [`ArcTuning`] as the settings show it: its words' key, the number, its range,
/// its step and how it is written.
#[derive(Clone)]
pub(crate) struct ArcField {
    pub words: &'static str,
    pub field: fn(&mut ArcTuning) -> &mut f32,
    pub range: std::ops::RangeInclusive<f32>,
    pub step: f64,
    pub format: fn(f64) -> String,
}

/// [`ArcTuning`]'s numbers in the order the settings show them.
pub(crate) const ARC_TUNING: [ArcField; 13] = {
    const CM: fn(f64) -> String = |v| format!("{v:.1} cm");
    const DEGREES: fn(f64) -> String = |v| format!("{v:.1}°");
    const TIMES: fn(f64) -> String = |v| format!("{v:.2}×");
    const SHARE: fn(f64) -> String = |v| format!("{v:.2}");
    [
        ArcField { words: "prefs.vr.arc_forward", field: |t| &mut t.forward_cm, range: 0.0..=50.0, step: 0.5, format: CM },
        ArcField { words: "prefs.vr.arc_up", field: |t| &mut t.up_cm, range: -30.0..=30.0, step: 0.5, format: CM },
        ArcField { words: "prefs.vr.arc_angle", field: |t| &mut t.angle, range: -90.0..=90.0, step: 1.0, format: DEGREES },
        ArcField { words: "prefs.vr.arc_curve", field: |t| &mut t.curve, range: 0.0..=10.0, step: 0.05, format: SHARE },
        ArcField { words: "prefs.vr.arc_slide", field: |t| &mut t.slide, range: 0.0..=10.0, step: 0.1, format: TIMES },
        ArcField { words: "prefs.vr.arc_column_slide", field: |t| &mut t.column_slide, range: 0.0..=10.0, step: 0.1, format: TIMES },
        ArcField { words: "prefs.vr.arc_raise", field: |t| &mut t.raise_cm, range: 0.2..=10.0, step: 0.1, format: CM },
        ArcField { words: "prefs.vr.arc_follow", field: |t| &mut t.follow_cm, range: 0.0..=30.0, step: 0.5, format: CM },
        ArcField { words: "prefs.vr.arc_turn_follow", field: |t| &mut t.turn_follow, range: 0.0..=1.0, step: 0.05, format: SHARE },
        ArcField { words: "prefs.vr.arc_tilt_gain", field: |t| &mut t.tilt_gain, range: 0.0..=5.0, step: 0.05, format: TIMES },
        ArcField { words: "prefs.vr.arc_yaw_gain", field: |t| &mut t.yaw_gain, range: 0.0..=5.0, step: 0.05, format: TIMES },
        ArcField { words: "prefs.vr.arc_wobble", field: |t| &mut t.wobble, range: 0.0..=10.0, step: 0.5, format: DEGREES },
        ArcField { words: "prefs.vr.arc_tick", field: |t| &mut t.tick, range: 0.0..=1.0, step: 0.05, format: SHARE },
    ]
};

impl Default for ArcTuning {
    fn default() -> ArcTuning {
        ArcTuning::STOCK
    }
}

/// The most tool arc layouts kept (one a tab of the tools; a settings file can hold any number).
pub const ARC_LAYOUTS: usize = 64;

/// The most tools a kept tool arc row holds, and a column of it ([`ArcLayout`]).
pub const ARC_ROW: usize = 12;
pub const ARC_COLUMN: usize = 8;

/// The most characters a tab's or a command's id keeps in a kept tool arc layout.
pub const ID_CHARS: usize = 128;

/// The most favourite tools kept ([`VrSettings::quick_tool_list`]).
pub const QUICK_TOOLS: usize = 4;

/// One tool of a kept tool arc row: its command, and the commands in its column above it and
/// below it, nearest the row first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArcLayoutItem {
    pub id: String,
    pub up: Vec<String>,
    pub down: Vec<String>,
}

/// The tool arc of one tab of the tools as arranged in the headset (docs/vr.md, "The tool arc"):
/// its row left to right, each tool with its columns, and the tool it opens on when nothing else
/// says (no tool open, none taken from it yet). A tab without one shows its own tools as the
/// ribbon has them; a command this version does not offer in the tab is passed over.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArcLayout {
    /// The tab's id (`MODEL`, `SKETCH`...), or a context's key (`@edges`, `@faces`...:
    /// `vr_arc_contexts::ArcContext::key`) for the arc that opens on such things.
    pub tab: String,
    pub row: Vec<ArcLayoutItem>,
    pub home: Option<String>,
}

/// What the stick does pushed left or right (outside a grab that uses it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StickAction {
    #[default]
    Nothing,
    UndoRedo,
}

/// How the standalone headset draws the design Origin's planes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OriginStyle {
    /// As the window draws them: three squares out from the origin, faintly named.
    Original,
    /// The corner widget (`vr-ui`'s `origin_widget`): a square round the origin for each plane,
    /// one quarter of each filled into the inside corner of a room, named in it.
    #[default]
    Corner,
}

/// Which of a hand's inputs is its trigger and which its lower face button (`vr-ui`'s
/// `control_mode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlMode {
    /// The controller as it is: the triggers point, draw and hold; A and X are buttons.
    #[default]
    A,
    /// Each hand's trigger and lower face button swapped (A and the right trigger, X and the
    /// left): a face button let go does not move the controller as a trigger does, and a shape
    /// is drawn by presses alone (`vr-ui`'s `sketch_draw`).
    B,
}

/// What the ray lights and Select takes with no tool running (docs/vr.md, "Selecting").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectFilter {
    /// The corner, edge, face or sketch profile under the ray: a corner near a corner, an edge
    /// near an edge, else the face.
    #[default]
    All,
    /// Corners only.
    Corners,
    /// Edges only.
    Edges,
    /// Faces and sketch profiles only.
    Faces,
    /// Whole parts, as the Browser selects them.
    Parts,
}

impl SelectFilter {
    /// Its name, as `vr.state` reports it and the settings save it.
    pub fn name(self) -> &'static str {
        match self {
            SelectFilter::All => "all",
            SelectFilter::Corners => "corners",
            SelectFilter::Edges => "edges",
            SelectFilter::Faces => "faces",
            SelectFilter::Parts => "parts",
        }
    }
}

/// Whether Fillet and Chamfer follow an edge's tangent chain in the headset (docs/vr.md,
/// "Pulling an edge or a corner round"). The desktop and the commands keep the tool's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TangentChain {
    /// By what is picked: one edge follows its tangent chain, more than one (a corner's edges,
    /// a face) rounds exactly those, until the box is changed by hand.
    #[default]
    Automatic,
    /// The tool's own box, as on the desktop (ticked).
    ToolDefault,
}

/// What both grabs do together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TwoHands {
    /// Scale about the point between the hands and move with it; no turn.
    ScaleMove,
    /// Both hands equal: scale, move, and turn with the line between the hands (and their roll
    /// about it).
    #[default]
    Equal,
    /// The hand that grabbed first holds and turns the model as one hand does; the other only
    /// scales it, by its distance to the first.
    Lead,
}

/// How the model is blurred behind the tool arc and the Browser menu (`arc_blur`, docs/vr.md):
/// each a different look and cost, to see which is best in the headset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlurMethod {
    /// Shrunk, then blurred across and then down: the smoothest.
    Smooth,
    /// Dual Kawase: taken down to half the size a few times and back up, five reads a pixel going
    /// down and eight coming up. The one out of the box: it looked best in the headset.
    #[default]
    DualKawase,
    /// Taken down and back up the same way with one read a pixel: the fastest, and the blockiest
    /// (it can shimmer as the head moves).
    DownUp,
}

/// When the scale (1:1, 1:4, 2:1) is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleReadout {
    /// While both hands scale, fading after they let go.
    #[default]
    WhileScaling,
    Always,
    Never,
}

/// Where the Browser's window stands beside the belt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserSide {
    #[default]
    Left,
    Right,
    Above,
}

/// Where the belt (the headset's main bar) stands when it is put in front of the user: above the
/// eyes, its windows hanging down from it, out of the way of a model looked down at; or at the
/// hips, its windows rising from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeltPlace {
    #[default]
    Top,
    Bottom,
}

impl BeltPlace {
    /// Its name in `vr.state`.
    pub fn name(self) -> &'static str {
        match self {
            BeltPlace::Top => "top",
            BeltPlace::Bottom => "bottom",
        }
    }
}

/// The VR interface's accent: the tool arc's 3D icons' accent parts, and its highlights (a lit
/// bubble of the belt or the tool arc, the arranged arc's outlines and its home dot,
/// the belt's handle held). [`VrAccent::Theme`] is SolidCraft's own (the theme's accent, as each
/// tab of the tools accents it), so nothing changes out of the box; the others are the headset's
/// own, over the theme's. The controllers keep their own paint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VrAccent {
    #[default]
    Theme,
    Orange,
    Green,
    Violet,
    Rose,
    Teal,
    /// [`VrSettings::accent_custom`].
    Custom,
}

impl VrAccent {
    /// Every choice, in the page's order.
    pub const ALL: [VrAccent; 7] =
        [VrAccent::Theme, VrAccent::Orange, VrAccent::Green, VrAccent::Violet, VrAccent::Rose, VrAccent::Teal, VrAccent::Custom];

    /// Its colour (sRGB), `custom` for [`VrAccent::Custom`]; `None` for the theme's.
    pub fn colour(self, custom: [u8; 3]) -> Option<[u8; 3]> {
        match self {
            VrAccent::Theme => None,
            // The sculpted icons' own orange.
            VrAccent::Orange => Some([242, 132, 34]),
            VrAccent::Green => Some([38, 168, 92]),
            VrAccent::Violet => Some([132, 92, 238]),
            VrAccent::Rose => Some([226, 72, 122]),
            VrAccent::Teal => Some([22, 160, 168]),
            VrAccent::Custom => Some(custom),
        }
    }

    /// Its name's message id on the page.
    pub fn words(self) -> &'static str {
        match self {
            VrAccent::Theme => "prefs.vr.accent_theme",
            VrAccent::Orange => "prefs.vr.accent_orange",
            VrAccent::Green => "prefs.vr.accent_green",
            VrAccent::Violet => "prefs.vr.accent_violet",
            VrAccent::Rose => "prefs.vr.accent_rose",
            VrAccent::Teal => "prefs.vr.accent_teal",
            VrAccent::Custom => "prefs.vr.accent_custom",
        }
    }
}

/// What resolution the eyes are drawn at (Preferences › XR › VR › Display).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    /// The size the VR software recommends for the headset (a point on the same scale: its share
    /// of the headset's panel).
    #[default]
    Recommended,
    /// This percent of the render resolution's 100 % on each side ([`RESOLUTION_SCALES`] are
    /// offered): the headset's own panel where it is known (Quest 3: 2064 × 2208 an eye), else the
    /// recommended size; within the headset's largest and the graphics card's. At most 100.
    Scale(u16),
    /// Lowered while frames take too long, raised again when there is time (from
    /// [`DYNAMIC_FLOOR`] percent of the recommended size to the recommended size).
    Dynamic,
}

/// The fixed scales the page offers besides the recommended size (percent of the 100 %, each
/// side; 100 the headset's panel).
pub const RESOLUTION_SCALES: [u16; 5] = [100, 90, 80, 70, 60];

/// The least dynamic resolution draws at (percent of the recommended size, each side).
pub const DYNAMIC_FLOOR: u16 = 60;

/// The scales a saved [`Resolution::Scale`] is kept within (percent of the 100 %).
const SCALE_PERCENT: std::ops::RangeInclusive<u16> = 25..=100;

/// The display rates a saved setting is kept within (Hz; 0 is the headset's own).
const REFRESH_RATE: std::ops::RangeInclusive<f32> = 0.0..=500.0;

impl Resolution {
    /// The scale to draw at (a share of the render resolution's 100 %, each side) when it is
    /// fixed, the recommended size being `recommended` of it; `None` when dynamic.
    pub fn fixed(self, recommended: f32) -> Option<f32> {
        match self {
            Resolution::Recommended => Some(recommended),
            Resolution::Scale(percent) => Some(f32::from(percent.clamp(*SCALE_PERCENT.start(), *SCALE_PERCENT.end())) / 100.0),
            Resolution::Dynamic => None,
        }
    }

    /// The most this setting draws at (a share of the 100 %): the eyes' pictures are made this big
    /// (at least the recommended size, `recommended` of it), so a change within it needs no new
    /// pictures.
    pub fn most(self, recommended: f32) -> f32 {
        self.fixed(recommended).unwrap_or(recommended).max(recommended)
    }

    /// Its name in `vr.state`.
    pub fn name(self) -> &'static str {
        match self {
            Resolution::Recommended => "recommended",
            Resolution::Scale(_) => "scale",
            Resolution::Dynamic => "dynamic",
        }
    }
}

/// What the running headset's display offers, for the Display settings: the host fills it in
/// while a VR session is open (`Services::vr_display`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VrDisplay {
    /// The pixels of an eye at each scale the page offers (percent of the 100 %: the headset's
    /// panel where known, else the recommended size), within the headset's and the graphics card's
    /// limits.
    pub sizes: Vec<(u16, [u32; 2])>,
    /// The recommended size as a percent of the 100 % (by width), and its pixels.
    pub recommended: Option<(u16, [u32; 2])>,
    /// The pixels an eye is drawn at now.
    pub eye: [u32; 2],
    /// The display rates the headset offers (Hz); empty where it offers no choice.
    pub rates: Vec<f32>,
    /// The rate it runs at now (Hz).
    pub rate: Option<f32>,
}

/// Every VR setting. Read one setting at a time ([`VrSettings::from_saved`]): one a newer
/// version wrote that this one cannot read takes its default, and the others stay as saved, and
/// one this version no longer has (the ring menu's) is passed over. Read settings are always
/// bounded (each input once a hand, as many tool arc layouts as there can be) and of the current
/// layout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, remote = "Self")]
pub struct VrSettings {
    /// Selects, as soon as it is pressed; held, it does nothing more.
    pub select: Binding,
    /// Holds the model.
    pub grab: Binding,
    /// Holds the tool arc open (the tab's tools in a row in front of the hand); letting go starts
    /// the one under it.
    pub tool_arc: Binding,
    /// Runs OK in the open tool's dialog, as the dialog's own OK does (docs/vr.md, "Confirm and
    /// Back"). While no dialog with an OK is open the press is left to what else its input does:
    /// out of the box the tool arc, on the same button.
    pub confirm: Binding,
    /// Goes back a step: cancels the open dialog, else stops the running tool as Esc does, else
    /// undoes the last step.
    pub back: Binding,
    /// Puts the model back in front.
    pub put_back: Binding,
    /// Takes the section into the hand, or puts it away.
    pub section: Binding,
    /// Accept (saved under its old name, Undo): an open feature dialog's OK, else the dimension
    /// being placed kept, else in a sketch the sketch finished. Undo is the left stick's.
    pub undo: Binding,
    pub redo: Binding,
    /// The button layout these settings are for ([`LAYOUT`]); missing in older saved settings.
    #[serde(default)]
    pub layout: u32,
    /// The real room is seen around the model, where the headset can show it (the VR software
    /// offers an alpha-blended view, or Meta's passthrough). The "pull the headset off" gesture
    /// turns it on and off too.
    pub passthrough: bool,
    /// The belt: groups of what manages the designs and the room, at the hips.
    pub belt: bool,
    /// Where the belt stands ([`BeltPlace`]); missing in settings saved before it: the top.
    pub belt_place: BeltPlace,
    /// The belt is locked where it stands: no hand moves it (docs/vr.md, "The belt"); its lock
    /// beside its handle turns this on and off. Missing in settings saved before it: unlocked.
    pub belt_locked: bool,
    /// How far below the eyes the belt is at the bottom (metres).
    pub belt_drop: f32,
    /// How far in front of the body the belt is (metres).
    pub belt_distance: f32,
    /// How far from the user the belt's curve is centred (metres): it bends round toward them.
    pub belt_curve: f32,
    /// How tall the Browser's window is (metres).
    pub browser_height: f32,
    /// How wide the Browser's window is in the window's points: how much of the Browser fits.
    pub browser_width: f32,
    /// Where the Browser's window stands beside the belt.
    pub browser_side: BrowserSide,
    /// The joints' glyphs are drawn in the room (as the window draws them over the model).
    pub joints: bool,
    /// How strongly the floor's grid shows (0 to 1): the room's reference, against sickness.
    pub grid: f32,
    /// How far the grid reaches before it has faded to a third (metres).
    pub grid_reach: f32,
    /// How much lighter the sky is toward the horizon (0 to 1).
    pub horizon: f32,
    /// No longer read or offered: the left stick's left and right always undo and redo now
    /// (but while it alters a value, or steers a menu or a window). Kept so saved settings load.
    pub stick: StickAction,
    pub two_hands: TwoHands,
    pub snap_real_size: bool,
    pub scale_readout: ScaleReadout,
    /// How tall a belt bubble is (metres). Saved under the name it had when the ring menu's
    /// bubbles shared it.
    pub menu_bubble: f32,
    /// A factor on every sign's size.
    pub sign_size: f32,
    /// How visible a belt item or a tool that cannot be taken stays (0 to 1).
    pub fade: f32,
    /// The stick's jobs written beside it.
    pub stick_labels: bool,
    /// How far beside the stick its labels stand (metres).
    pub stick_label_gap: f32,
    /// How far above the stick its labels stand (metres).
    pub stick_label_lift: f32,
    /// How far the ray reaches (metres).
    pub ray_length: f32,
    /// How strong the buzzes are (0: none).
    pub haptics: f32,
    /// Where the model first appears: this far in front of the head (metres)...
    pub first_distance: f32,
    /// ...this big (its largest side, metres)...
    pub first_size: f32,
    /// ...and this far below the eyes (metres).
    pub first_drop: f32,
    /// How fast the stick pulls or pushes a held belt or window (metres a second, at full push).
    pub push_speed: f32,
    /// The tool arc as arranged in the headset, one layout per tab of the tools (at most
    /// [`ARC_LAYOUTS`]); a tab without one shows its own tools. Missing in settings saved before
    /// the arc could be arranged.
    pub tool_arcs: Vec<ArcLayout>,
    /// The tool arc's preset chosen in the headset (`vr_tools::choose_preset`): a ribbon tab's id
    /// (its tools whatever the tools window shows), "#all" (the tools of every tab in one arc),
    /// "#1" to "#5" (one saved in the headset, kept among [`VrSettings::tool_arcs`] under that
    /// key); empty, and missing in settings saved before it: the tab the tools window shows.
    pub arc_preset: String,
    /// While the tool arc shows, the model is blurred in a band round its cards and its icons
    /// are drawn over the model there, never half inside it (docs/vr.md); missing in settings
    /// saved before it: on.
    pub arc_blur: bool,
    /// How that blur is made ([`BlurMethod`]); missing in settings saved before it: Dual Kawase.
    pub arc_blur_method: BlurMethod,
    /// The tool arc's tuning ([`ArcTuning`]); missing in settings saved before it: the arc's own.
    pub arc_tuning: ArcTuning,
    /// While the tool arc is open, how it picks is drawn and read out at it (docs/vr.md, "The
    /// pick's workings"); missing in settings saved before it: off.
    pub arc_workings: bool,
    /// What resolution the eyes are drawn at.
    pub resolution: Resolution,
    /// A [`Resolution::Scale`] saved as a percent of the recommended size (before layout 11),
    /// still to be put on the headset's panel's scale once a headset says what its recommended
    /// size is of its panel (`resolution_on_panel`).
    pub resolution_of_recommended: bool,
    /// The display rate asked of the headset (Hz, one it offers); 0: the headset's own.
    pub refresh_rate: f32,
    /// A small sign low in view shows the frames a second, the frame work and the late frames.
    pub show_frame_rate: bool,
    /// What the app draws is confined to a narrower field of view round straight ahead, as a
    /// headset or glasses with a smaller display would show it (outside it: the real room where
    /// passthrough is on, else black); missing in settings saved before it: off.
    pub narrow_fov: bool,
    /// That field of view across (degrees, [`NARROW_FOV`]); missing: 70.
    pub narrow_fov_across: f32,
    /// That field of view up and down (degrees, [`NARROW_FOV`]; at the top of the range, or wider
    /// than the headset's own, no limit); missing: no limit.
    pub narrow_fov_high: f32,
    /// The VR interface's accent ([`VrAccent`]); missing in settings saved before it.
    pub accent: VrAccent,
    /// The colour of [`VrAccent::Custom`] (sRGB).
    pub accent_custom: [u8; 3],
    /// Each hand's controller moved by hand ([`ControllerFit`]), left first; missing in settings
    /// saved before it: none.
    pub controllers: [ControllerFit; 2],
    /// How opaque both controllers' bodies (their shells) are, all the time (1: solid, down to
    /// [`CONTROLLER_OPACITY`]'s start); holding the model or the tool arc, or the open Browser
    /// menu, makes the shell clearer still. Missing in settings saved before it: solid.
    pub controller_body: f32,
    /// How opaque both controllers' buttons, trigger, grip and stick are, all the time (1:
    /// solid). Missing in settings saved before it: solid.
    pub controller_buttons: f32,
    /// Select held on a number in a window and the hand moved left or right changes the number
    /// (docs/vr.md, "Changing a number by moving the hand"); missing in settings saved before it:
    /// on.
    pub number_scrub: bool,
    /// A running tool's values stand on the model as handles to take hold of and pull (docs/vr.md,
    /// "Handles on the model"); missing in settings saved before it: on.
    pub handles: bool,
    /// What the ray lights and Select takes with no tool running ([`SelectFilter`]); missing in
    /// settings saved before it: all.
    pub select_filter: SelectFilter,
    /// How the standalone headset draws the design Origin's planes ([`OriginStyle`]).
    pub origin_style: OriginStyle,
    /// Which input is the trigger and which the lower face button ([`ControlMode`]); missing in
    /// settings saved before it: A.
    pub control_mode: ControlMode,
    /// The favourite tools of a sketch are picked by a slide of the right thumb between the thumb
    /// rest and A (`vr-ui`'s `quick_tools`); missing in settings saved before it: off.
    pub quick_tools: bool,
    /// Sizes can be said aloud where the headset has a speech recogniser: the right thumb held
    /// on its rest opens the microphone (`vr-ui`'s `spoken_sizes`); missing in settings saved
    /// before it: on.
    pub speech: bool,
    /// Those tools, in their order (entries of the sketch's tool ring, at most [`QUICK_TOOLS`]):
    /// set in the headset. Fewer than two that the ring has: the headset's own first ones.
    pub quick_tool_list: Vec<String>,
    /// How far off the ray it still takes a corner or an edge, as a factor on the ray's own reach
    /// (docs/vr.md, "Selecting": 1 is 0.92° for an edge and 1.07° for a corner); missing in
    /// settings saved before it: 1.
    pub select_reach: f32,
    /// Whether Fillet and Chamfer in the headset follow an edge's tangent chain by how many edges
    /// are picked ([`TangentChain`]); missing in settings saved before it: automatic.
    pub tangent_chain: TangentChain,
    /// The active tool's icon stands small on the front of the right controller, face up (the
    /// tool in hand); missing in settings saved before it: on.
    pub tool_in_hand: bool,
    /// Where it stands from the right controller's grip, in its own axes: right, up and forward
    /// (millimetres, [`TOOL_IN_HAND_AT`]).
    pub tool_in_hand_at: [f32; 3],
    /// How wide it is (millimetres, [`TOOL_IN_HAND_SIZE`]).
    pub tool_in_hand_size: f32,
    /// The laser pointer's centre point on the controller (the sketch's tool ring turns about it
    /// too), in the right grip's own axes: right, up and forward (millimetres, [`POINTER_CENTRE`]);
    /// the left controller mirrored (its sideways offset the other way). Missing: the default,
    /// [`POINTER_CENTRE_DEFAULT`], on the controller's own ray.
    pub pointer_centre: [f32; 3],
    /// The ray's way from the centre point: its longitude, turned about the controller's up
    /// (degrees, to the right; mirrored on the left), and its latitude, raised above the
    /// controller's top (degrees, up) ([`POINTER_LONGITUDE`], [`POINTER_LATITUDE`]).
    pub pointer_longitude: f32,
    pub pointer_latitude: f32,
    /// How far from the centre point the ray (the line drawn and its picking) starts
    /// (millimetres, [`POINTER_START`]).
    pub pointer_start: f32,
    /// The centre point shown as a bright dot over everything, with a thin line along the ray to
    /// where it starts: a setup aid.
    pub pointer_show_centre: bool,
    /// The sketch's tool ring round the centre point ([`RING_SPREAD`] and the rest): the angle
    /// its tools take up, between the outermost ones' middles (degrees); its radius (millimetres);
    /// its front's way, the laser's turned by a longitude (to the right; mirrored on the left) and
    /// a latitude (up), the ring's plane tilting with it (degrees); and how far each variant dot
    /// stands from the front tool (millimetres).
    pub ring_spread: f32,
    pub ring_radius: f32,
    pub ring_longitude: f32,
    pub ring_latitude: f32,
    pub ring_dot_gap: f32,
    /// How opaque the ring's tools beside the front one and its dots are while it is out of focus
    /// (percent, [`RING_UNFOCUSED`]), and a factor on its icons' and dots' sizes ([`RING_SCALE`]).
    pub ring_unfocused: f32,
    pub ring_scale: f32,
    /// How far from the face the model's near side lands when the right stick turns it to a
    /// standard view (metres, [`VIEW_SNAP_DISTANCE`]).
    pub view_snap_distance: f32,
    /// How far below the gaze a standard view puts the model's middle (degrees,
    /// [`VIEW_SNAP_BELOW`]).
    pub view_snap_below: f32,
    /// How far the head may have moved the view's centre before a standard view moves the model
    /// there, instead of turning it about the centre it has (metres, [`VIEW_SNAP_THRESHOLD`]; 0:
    /// always moves).
    pub view_snap_threshold: f32,
    /// The standard views' centre, where the next one would go and the threshold drawn in the
    /// room, to tune them.
    pub view_snap_debug: bool,
    /// Experimental: a pointer taken from the head (the middle of the view) stands in for the
    /// right hand's ray, as an eye tracker's would, within `gaze_accuracy` (degrees,
    /// [`GAZE_ACCURACY`]); with `gaze_error` the ray it picks with wanders within that, as a
    /// tracker's error does.
    pub gaze_pointer: bool,
    pub gaze_accuracy: f32,
    pub gaze_error: bool,
}

/// The simulated eye tracker's accuracy (degrees), and its default.
pub const GAZE_ACCURACY: std::ops::RangeInclusive<f32> = 0.25..=3.0;
pub const GAZE_ACCURACY_DEFAULT: f32 = 1.0;

/// The range of the standard views' distance (metres), and its default.
pub const VIEW_SNAP_DISTANCE: std::ops::RangeInclusive<f32> = 0.2..=2.0;
pub const VIEW_SNAP_DISTANCE_DEFAULT: f32 = 0.6;
pub const VIEW_SNAP_BELOW: std::ops::RangeInclusive<f32> = 0.0..=40.0;
pub const VIEW_SNAP_BELOW_DEFAULT: f32 = 10.0;
pub const VIEW_SNAP_THRESHOLD: std::ops::RangeInclusive<f32> = 0.0..=0.6;
pub const VIEW_SNAP_THRESHOLD_DEFAULT: f32 = 0.15;

/// The range of each of the centre point's offsets (millimetres).
pub const POINTER_CENTRE: std::ops::RangeInclusive<f32> = -100.0..=100.0;

/// The controller's own laser pointer, the reference the settings are measured against: with
/// these values the ray is the runtime's own aim exactly, wherever that is. The centre point
/// (millimetres right, up and forward of the right grip): the point of Meta's Touch aim ray
/// nearest the middle of the controller's top face; the ray's longitude and latitude (degrees:
/// its aim 56° below the grip's forward); where it starts from the centre (millimetres).
pub const POINTER_CENTRE_OWN: [f32; 3] = [-6.0, 1.0, 31.0];
pub const POINTER_LONGITUDE_OWN: f32 = 0.0;
pub const POINTER_LATITUDE_OWN: f32 = -56.0;
pub const POINTER_START_OWN: f32 = 78.0;

/// The laser pointer out of the box: the owner's standard (measured against the controller's own,
/// [`POINTER_CENTRE_OWN`] and the rest).
pub const POINTER_CENTRE_DEFAULT: [f32; 3] = [-13.0, -15.0, 35.0];
pub const POINTER_LONGITUDE_DEFAULT: f32 = -8.0;
pub const POINTER_LATITUDE_DEFAULT: f32 = -47.0;
pub const POINTER_START_DEFAULT: f32 = 68.0;

/// The range of the ray's longitude (degrees).
pub const POINTER_LONGITUDE: std::ops::RangeInclusive<f32> = -45.0..=45.0;

/// The range of the ray's latitude (degrees).
pub const POINTER_LATITUDE: std::ops::RangeInclusive<f32> = -90.0..=30.0;

/// The range of the ray's start from the centre point (millimetres).
pub const POINTER_START: std::ops::RangeInclusive<f32> = 0.0..=200.0;

/// The sketch's tool ring round the centre point: the angle between its outermost tools' middles
/// (degrees), its radius from the centre point (millimetres), its front's turn from the laser's
/// way (degrees: longitude to the right, latitude up), and how far each variant dot stands from
/// the front tool (millimetres). Ranges and defaults.
pub const RING_SPREAD: std::ops::RangeInclusive<f32> = 30.0..=240.0;
pub const RING_SPREAD_DEFAULT: f32 = 105.0;
pub const RING_RADIUS: std::ops::RangeInclusive<f32> = 30.0..=200.0;
pub const RING_RADIUS_DEFAULT: f32 = 56.0;
pub const RING_ANGLE: std::ops::RangeInclusive<f32> = -60.0..=60.0;
pub const RING_LATITUDE_DEFAULT: f32 = 6.0;
pub const RING_DOT_GAP: std::ops::RangeInclusive<f32> = 5.0..=40.0;
pub const RING_DOT_GAP_DEFAULT: f32 = 15.0;

/// How opaque the ring's tools beside the front one and its dots are out of focus (percent), and
/// a factor on the ring's icons' sizes. Ranges and defaults.
pub const RING_UNFOCUSED: std::ops::RangeInclusive<f32> = 5.0..=100.0;
pub const RING_UNFOCUSED_DEFAULT: f32 = 40.0;
pub const RING_SCALE: std::ops::RangeInclusive<f32> = 0.4..=2.5;
pub const RING_SCALE_DEFAULT: f32 = 1.0;

/// The range of each of the tool in hand's offsets (millimetres).
pub const TOOL_IN_HAND_AT: std::ops::RangeInclusive<f32> = -80.0..=80.0;

/// The range of the tool in hand's width (millimetres).
pub const TOOL_IN_HAND_SIZE: std::ops::RangeInclusive<f32> = 8.0..=60.0;

/// Saved as the derived form ([`VrSettings`] is `remote = "Self"` so that its reading can be
/// lenient).
impl Serialize for VrSettings {
    /// The settings as their fields, by name.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        VrSettings::serialize(self, serializer)
    }
}

/// Read leniently, setting by setting ([`VrSettings::from_saved`]).
impl<'de> Deserialize<'de> for VrSettings {
    /// The saved settings; what is not a map of settings is refused (the preference then takes
    /// its default as a whole).
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = serde_json::Value::deserialize(deserializer)?;
        VrSettings::from_saved(saved).map_err(serde::de::Error::custom)
    }
}

impl VrSettings {
    /// The settings `saved` holds, one at a time: a setting this version cannot read (a newer
    /// version's input, action or choice, a wrong type) is left out and takes its default, and
    /// a missing one does too. At most [`SAVED_FIELDS`] keys are looked at. Not a map: refused.
    /// What is read is bounded (lists and names cut to what the settings can hold, as
    /// [`VrSettings::sane`] does) and, saved for an older layout, migrated
    /// ([`VrSettings::migrate`]), so the page and the headset never see more.
    pub fn from_saved(saved: serde_json::Value) -> Result<VrSettings, serde_json::Error> {
        VrSettings::read_saved(saved).map(|mut s| {
            s.bound();
            s.migrate();
            s
        })
    }

    /// [`VrSettings::from_saved`] before bounding and migrating.
    fn read_saved(saved: serde_json::Value) -> Result<VrSettings, serde_json::Error> {
        let serde_json::Value::Object(saved) = saved else {
            return VrSettings::deserialize(saved);
        };
        let mut kept = serde_json::Map::new();
        for (key, value) in saved.into_iter().take(SAVED_FIELDS) {
            let mut trial = kept.clone();
            trial.insert(key.clone(), value.clone());
            if VrSettings::deserialize(serde_json::Value::Object(trial)).is_ok() {
                kept.insert(key, value);
            } else {
                log::warn!("VR settings: `{key}` is not understood by this version; using its default");
            }
        }
        VrSettings::deserialize(serde_json::Value::Object(kept))
    }
}

/// The most keys [`VrSettings::from_saved`] looks at (the settings have a few dozen; a hostile
/// file may have millions).
const SAVED_FIELDS: usize = 200;

impl Default for VrSettings {
    /// What VR does out of the box (docs/vr.md).
    fn default() -> Self {
        VrSettings {
            // For a controller with a trigger, a grip, a stick and two buttons (most have that):
            // the trigger selects, the grip grabs, the right hand's lower button confirms the
            // open dialog and otherwise holds the tool arc, its upper one goes back (cancels the
            // dialog, else stops the tool; it undoes nothing). The left Y undoes; the left X has
            // no action (a drawing and the sketch's Dimension read it), and Redo has no button of
            // its own (the belt has it). The left menu button is the Browser menu's own, no
            // setting's; the right one has no action. The stick is left to what the hands are
            // doing.
            select: Binding::of(&[Input::Trigger], &[Input::Trigger]),
            grab: Binding::of(&[Input::Grip], &[Input::Grip]),
            tool_arc: Binding::of(&[], &[Input::Primary]),
            confirm: Binding::of(&[], &[Input::Primary]),
            back: Binding::of(&[], &[Input::Secondary]),
            put_back: Binding::default(),
            section: Binding::default(),
            undo: Binding::of(&[Input::Secondary], &[]),
            redo: Binding::default(),
            layout: LAYOUT,
            passthrough: false,
            belt: true,
            belt_place: BeltPlace::Top,
            belt_locked: false,
            belt_drop: 0.4,
            belt_distance: 0.35,
            belt_curve: 0.6,
            browser_height: 0.42,
            browser_width: 300.0,
            browser_side: BrowserSide::Left,
            joints: true,
            grid: 0.8,
            grid_reach: 16.0,
            horizon: 0.35,
            stick: StickAction::Nothing,
            two_hands: TwoHands::Equal,
            snap_real_size: true,
            scale_readout: ScaleReadout::WhileScaling,
            menu_bubble: 0.045,
            sign_size: 1.0,
            fade: 0.2,
            stick_labels: false,
            stick_label_gap: 0.03,
            stick_label_lift: 0.01,
            ray_length: 4.0,
            haptics: 1.0,
            first_distance: 0.6,
            first_size: 0.4,
            first_drop: 0.3,
            push_speed: 1.0,
            tool_arcs: Vec::new(),
            arc_preset: String::new(),
            arc_blur: true,
            arc_blur_method: BlurMethod::DualKawase,
            arc_tuning: ArcTuning::STOCK,
            arc_workings: false,
            resolution: Resolution::Recommended,
            resolution_of_recommended: false,
            refresh_rate: 0.0,
            show_frame_rate: false,
            narrow_fov: false,
            narrow_fov_across: 70.0,
            narrow_fov_high: *NARROW_FOV.end(),
            accent: VrAccent::Theme,
            accent_custom: [242, 132, 34],
            controllers: [ControllerFit::NONE; 2],
            controller_body: 1.0,
            controller_buttons: 1.0,
            number_scrub: true,
            handles: true,
            select_filter: SelectFilter::All,
            origin_style: OriginStyle::Corner,
            control_mode: ControlMode::A,
            quick_tools: false,
            speech: true,
            quick_tool_list: Vec::new(),
            select_reach: 1.0,
            tangent_chain: TangentChain::Automatic,
            tool_in_hand: true,
            // Just ahead of the controller's front end, a little above where the ray starts.
            tool_in_hand_at: [0.0, 22.0, 72.0],
            tool_in_hand_size: 22.0,
            pointer_centre: POINTER_CENTRE_DEFAULT,
            pointer_longitude: POINTER_LONGITUDE_DEFAULT,
            pointer_latitude: POINTER_LATITUDE_DEFAULT,
            pointer_start: POINTER_START_DEFAULT,
            pointer_show_centre: false,
            ring_spread: RING_SPREAD_DEFAULT,
            ring_radius: RING_RADIUS_DEFAULT,
            ring_longitude: 0.0,
            ring_latitude: RING_LATITUDE_DEFAULT,
            ring_dot_gap: RING_DOT_GAP_DEFAULT,
            ring_unfocused: RING_UNFOCUSED_DEFAULT,
            ring_scale: RING_SCALE_DEFAULT,
            view_snap_distance: VIEW_SNAP_DISTANCE_DEFAULT,
            view_snap_below: VIEW_SNAP_BELOW_DEFAULT,
            view_snap_threshold: VIEW_SNAP_THRESHOLD_DEFAULT,
            view_snap_debug: false,
            gaze_pointer: false,
            gaze_accuracy: GAZE_ACCURACY_DEFAULT,
            gaze_error: true,
        }
    }
}

/// The ranges the numbers are kept in (a settings file can hold anything).
const MENU_BUBBLE: std::ops::RangeInclusive<f32> = 0.015..=0.15;
const LABEL_GAP: std::ops::RangeInclusive<f32> = 0.0..=0.15;
const LABEL_LIFT: std::ops::RangeInclusive<f32> = -0.05..=0.1;
const SIGN_SIZE: std::ops::RangeInclusive<f32> = 0.3..=3.0;
const FADE: std::ops::RangeInclusive<f32> = 0.05..=1.0;
const BELT_CURVE: std::ops::RangeInclusive<f32> = 0.2..=5.0;
const SHARE: std::ops::RangeInclusive<f32> = 0.0..=1.0;
const GRID_REACH: std::ops::RangeInclusive<f32> = 1.0..=100.0;
const BROWSER_HEIGHT: std::ops::RangeInclusive<f32> = 0.1..=1.0;
const BROWSER_WIDTH: std::ops::RangeInclusive<f32> = 200.0..=600.0;
const RAY_LENGTH: std::ops::RangeInclusive<f32> = 0.3..=20.0;
const HAPTICS: std::ops::RangeInclusive<f32> = 0.0..=2.0;
const FIRST_DISTANCE: std::ops::RangeInclusive<f32> = 0.2..=5.0;
const FIRST_SIZE: std::ops::RangeInclusive<f32> = 0.05..=5.0;
const FIRST_DROP: std::ops::RangeInclusive<f32> = -1.0..=1.5;
const PUSH_SPEED: std::ops::RangeInclusive<f32> = 0.05..=5.0;
const BELT_DROP: std::ops::RangeInclusive<f32> = 0.2..=1.2;
const BELT_DISTANCE: std::ops::RangeInclusive<f32> = 0.1..=1.0;
const SELECT_REACH: std::ops::RangeInclusive<f32> = 0.5..=3.0;
/// The narrower field of view's angles (degrees); the top of the range is wider than any
/// headset's own up and down, so it is no limit there.
pub const NARROW_FOV: std::ops::RangeInclusive<f32> = 30.0..=120.0;

/// How see-through a controller's body or buttons can be made (opacity): never all the way, so a
/// controller cannot vanish from the hand.
pub const CONTROLLER_OPACITY: std::ops::RangeInclusive<f32> = 0.05..=1.0;

/// `v` within `range`; a value that is not a number is the default `d`.
fn within(v: f32, range: std::ops::RangeInclusive<f32>, d: f32) -> f32 {
    if v.is_finite() { v.clamp(*range.start(), *range.end()) } else { d }
}

impl VrSettings {
    /// Settings saved for an older button layout take this one's buttons and stick, once; the
    /// rest is kept.
    pub fn migrate(&mut self) {
        if self.layout >= LAYOUT {
            return;
        }
        let d = VrSettings::default();
        // Layout 4: both hands scale, move and turn the model by default.
        if self.layout < 4 {
            self.two_hands = d.two_hands;
        }
        // Layout 3: the belt higher and further out (the first one sat too low).
        if self.layout < 3 {
            self.belt_drop = d.belt_drop;
            self.belt_distance = d.belt_distance;
        }
        if self.layout < 2 {
            self.select = d.select;
            self.grab = d.grab;
            self.put_back = d.put_back;
            self.section = d.section;
            self.undo = d.undo;
            self.redo = d.redo;
            self.stick = d.stick;
        }
        // Layout 5: the tool arc, on the right A where no other action has it (an old layout
        // may have put Undo there), so no input starts two things.
        if self.layout < 5 {
            let others = [&self.select, &self.grab, &self.put_back, &self.section, &self.undo, &self.redo];
            let mut arc = self.tool_arc.clone();
            for i in 0..2 {
                if let Some(list) = arc.on_mut(i) {
                    list.retain(|x| !others.iter().any(|b| b.reads(i, *x)));
                }
            }
            self.tool_arc = arc;
        }
        // Layout 6: the stick's labels off (they crowd the controllers); the setting stays, to
        // turn them back on.
        if self.layout < 6 {
            self.stick_labels = d.stick_labels;
        }
        // Layout 7: a column of the tool arc opens after twice the rise; a rise saved at the
        // first default takes the new one, a rise the user tuned is kept.
        if self.layout < 7 && (self.arc_tuning.raise_cm - 1.4).abs() < 1e-3 {
            self.arc_tuning.raise_cm = d.arc_tuning.raise_cm;
        }
        // Layout 8: Confirm and Back (docs/vr.md). They keep only the inputs no other action has
        // on that hand, so no input starts two things (the ring menu, which had the right B
        // then, is gone, and its saved inputs with it). Confirm may share with the tool arc: its
        // press opens the arc only while no dialog waits for OK.
        if self.layout < 8 {
            let others = [&self.select, &self.grab, &self.put_back, &self.section, &self.undo, &self.redo];
            self.confirm = self.confirm.free_of(&others);
            let taken = [&self.tool_arc, &self.confirm];
            self.back = self.back.free_of(&others).free_of(&taken);
        }
        // Layout 9: the left X and Y are left free. Undo leaves the left A/X and Redo the left
        // B/Y where that hand still had the old default (that input alone; a left hand whose
        // inputs the user changed keeps them). The belt's Edit has Undo and Redo.
        if self.layout < 9 {
            if self.undo.left == [Input::Primary] {
                self.undo.left.clear();
            }
            if self.redo.left == [Input::Secondary] {
                self.redo.left.clear();
            }
        }
        // Layout 10: the left Y undoes, and Back no longer does. Undo gets the left Y only where
        // no action has that button on the left hand yet (one the user bound there keeps it).
        if self.layout < 10 {
            let all = [&self.select, &self.grab, &self.tool_arc, &self.confirm, &self.back, &self.put_back, &self.section, &self.undo, &self.redo];
            if !all.iter().any(|b| b.reads(0, Input::Secondary)) {
                self.undo.left.push(Input::Secondary);
            }
        }
        // Layout 11: the render resolution's 100 % is the headset's panel (the recommended size
        // was). A scale saved before is a percent of the recommended size: it is put on the new
        // scale once a headset says what its recommended size is of its panel
        // ([`VrSettings::resolution_on_panel`]), so the pixels drawn do not jump.
        if self.layout < 11 && matches!(self.resolution, Resolution::Scale(_)) {
            self.resolution_of_recommended = true;
        }
        // Layout 12: the standard views' centre and threshold drawn in the room off (the views
        // are tuned); the setting stays, to turn them back on.
        if self.layout < 12 {
            self.view_snap_debug = d.view_snap_debug;
        }
        // Layout 13: the settings of the trigger scroll wheel, tried and taken out again (settings
        // saved with it are at 13).
        // Layout 14: the lasers reach 4 m. A length saved at the first default (3 m) takes the new
        // one; a length the user set is kept.
        if self.layout < 14 && (self.ray_length - 3.0).abs() < 1e-3 {
            self.ray_length = d.ray_length;
        }
        self.layout = self.layout.max(LAYOUT);
    }

    /// A scale saved as a percent of the recommended size ([`VrSettings::resolution_of_recommended`])
    /// put on the panel's scale, the recommended size being `recommended` of the panel (1 where
    /// the panel is not known): the same pixels, at most 100 %. Whether it changed.
    pub fn resolution_on_panel(&mut self, recommended: f32) -> bool {
        if !self.resolution_of_recommended || !(recommended.is_finite() && recommended > 0.0) {
            return false;
        }
        self.resolution_of_recommended = false;
        if let Resolution::Scale(p) = self.resolution {
            let on_panel = (f32::from(p) * recommended).round().clamp(f32::from(*SCALE_PERCENT.start()), f32::from(*SCALE_PERCENT.end()));
            self.resolution = Resolution::Scale(on_panel as u16);
        }
        true
    }

    /// Every list cut to what the settings can hold, in place: each input at most once on each
    /// hand of an action (at most the six there are), and the tool arc's layouts as below.
    fn bound(&mut self) {
        let once = |list: &mut Vec<Input>| {
            let mut out = Vec::new();
            for i in list.iter() {
                if !out.contains(i) {
                    out.push(*i);
                }
            }
            *list = out;
        };
        for b in [
            &mut self.select,
            &mut self.grab,
            &mut self.tool_arc,
            &mut self.confirm,
            &mut self.back,
            &mut self.put_back,
            &mut self.section,
            &mut self.undo,
            &mut self.redo,
        ] {
            once(&mut b.left);
            once(&mut b.right);
        }
        // The tool arc's layouts: one a tab (the first kept), at most as many as there can be, rows
        // and columns as long as the arc shows, ids of at most ID_CHARS characters.
        let id = |text: &mut String| {
            if let Some((at, _)) = text.char_indices().nth(ID_CHARS) {
                text.truncate(at);
            }
        };
        let mut tabs: Vec<String> = Vec::new();
        self.tool_arcs.retain_mut(|layout| {
            id(&mut layout.tab);
            let first = !tabs.contains(&layout.tab) && tabs.len() < ARC_LAYOUTS;
            if first {
                tabs.push(layout.tab.clone());
            }
            first
        });
        for layout in &mut self.tool_arcs {
            layout.row.truncate(ARC_ROW);
            for item in &mut layout.row {
                id(&mut item.id);
                for column in [&mut item.up, &mut item.down] {
                    column.truncate(ARC_COLUMN);
                    column.iter_mut().for_each(id);
                }
            }
            if let Some(home) = layout.home.as_mut() {
                id(home);
            }
        }
        id(&mut self.arc_preset);
        // The favourite tools: at most as many as are kept, each an id.
        self.quick_tool_list.truncate(QUICK_TOOLS);
        self.quick_tool_list.iter_mut().for_each(id);
    }

    /// The settings with every number in its range, and every list cut to what the settings can
    /// hold, as reading them does. Asked every headset frame: what is read is bounded already
    /// ([`VrSettings::from_saved`]), so the copy made here is small.
    pub fn sane(&self) -> VrSettings {
        let d = VrSettings::default();
        let mut out = self.clone();
        out.bound();
        VrSettings {
            belt_drop: within(self.belt_drop, BELT_DROP, d.belt_drop),
            belt_distance: within(self.belt_distance, BELT_DISTANCE, d.belt_distance),
            menu_bubble: within(self.menu_bubble, MENU_BUBBLE, d.menu_bubble),
            sign_size: within(self.sign_size, SIGN_SIZE, d.sign_size),
            fade: within(self.fade, FADE, d.fade),
            belt_curve: within(self.belt_curve, BELT_CURVE, d.belt_curve),
            grid: within(self.grid, SHARE, d.grid),
            grid_reach: within(self.grid_reach, GRID_REACH, d.grid_reach),
            horizon: within(self.horizon, SHARE, d.horizon),
            browser_height: within(self.browser_height, BROWSER_HEIGHT, d.browser_height),
            browser_width: within(self.browser_width, BROWSER_WIDTH, d.browser_width).round(),
            stick_label_gap: within(self.stick_label_gap, LABEL_GAP, d.stick_label_gap),
            stick_label_lift: within(self.stick_label_lift, LABEL_LIFT, d.stick_label_lift),
            ray_length: within(self.ray_length, RAY_LENGTH, d.ray_length),
            haptics: within(self.haptics, HAPTICS, d.haptics),
            first_distance: within(self.first_distance, FIRST_DISTANCE, d.first_distance),
            first_size: within(self.first_size, FIRST_SIZE, d.first_size),
            first_drop: within(self.first_drop, FIRST_DROP, d.first_drop),
            push_speed: within(self.push_speed, PUSH_SPEED, d.push_speed),
            select_reach: within(self.select_reach, SELECT_REACH, d.select_reach),
            resolution: match self.resolution {
                Resolution::Scale(p) => Resolution::Scale(p.clamp(*SCALE_PERCENT.start(), *SCALE_PERCENT.end())),
                other => other,
            },
            refresh_rate: within(self.refresh_rate, REFRESH_RATE, d.refresh_rate),
            narrow_fov_across: within(self.narrow_fov_across, NARROW_FOV, d.narrow_fov_across),
            narrow_fov_high: within(self.narrow_fov_high, NARROW_FOV, d.narrow_fov_high),
            controllers: self.controllers.map(|c| c.sane()),
            controller_body: within(self.controller_body, CONTROLLER_OPACITY, d.controller_body),
            controller_buttons: within(self.controller_buttons, CONTROLLER_OPACITY, d.controller_buttons),
            arc_tuning: self.arc_tuning.sane(),
            tool_in_hand_at: [0, 1, 2].map(|k| within(self.tool_in_hand_at[k], TOOL_IN_HAND_AT, d.tool_in_hand_at[k])),
            tool_in_hand_size: within(self.tool_in_hand_size, TOOL_IN_HAND_SIZE, d.tool_in_hand_size),
            pointer_centre: [0, 1, 2].map(|k| within(self.pointer_centre[k], POINTER_CENTRE, d.pointer_centre[k])),
            pointer_longitude: within(self.pointer_longitude, POINTER_LONGITUDE, d.pointer_longitude),
            pointer_latitude: within(self.pointer_latitude, POINTER_LATITUDE, d.pointer_latitude),
            pointer_start: within(self.pointer_start, POINTER_START, d.pointer_start),
            ring_spread: within(self.ring_spread, RING_SPREAD, d.ring_spread),
            ring_radius: within(self.ring_radius, RING_RADIUS, d.ring_radius),
            ring_longitude: within(self.ring_longitude, RING_ANGLE, d.ring_longitude),
            ring_latitude: within(self.ring_latitude, RING_ANGLE, d.ring_latitude),
            ring_dot_gap: within(self.ring_dot_gap, RING_DOT_GAP, d.ring_dot_gap),
            ring_unfocused: within(self.ring_unfocused, RING_UNFOCUSED, d.ring_unfocused),
            ring_scale: within(self.ring_scale, RING_SCALE, d.ring_scale),
            view_snap_distance: within(self.view_snap_distance, VIEW_SNAP_DISTANCE, d.view_snap_distance),
            view_snap_below: within(self.view_snap_below, VIEW_SNAP_BELOW, d.view_snap_below),
            view_snap_threshold: within(self.view_snap_threshold, VIEW_SNAP_THRESHOLD, d.view_snap_threshold),
            gaze_accuracy: within(self.gaze_accuracy, GAZE_ACCURACY, d.gaze_accuracy),
            ..out
        }
    }
}

/// The VR settings on Preferences › XR, in sections: the buttons (one table, the hands side by
/// side), selecting, the tool arc, the display, the stick and holding, the belt and the Browser,
/// the look, the controllers, and the placement. Every one applies at once.
pub(crate) fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    let tr = |k: &str| solidcraft_ui_text::tr(k).to_string();
    // Older layouts were migrated when the settings were read (`VrSettings::from_saved`).
    ui_kit::settings_section(ui, "vr_buttons", &tr("prefs.vr.sec_buttons"), |ui| {
        // Which input is the trigger and which the lower face button (`ControlMode`), first: the
        // buttons below are named as the controller has them, and mode B swaps what they read.
        let s = &mut app.preferences.vr;
        segments(ui, &tr("prefs.vr.control_mode"), &[tr("prefs.vr.control_mode_a"), tr("prefs.vr.control_mode_b")], &mut s.control_mode, &[ControlMode::A, ControlMode::B]);
        ui_kit::text(ui, &tr("prefs.vr.control_mode_hint"), ui_kit::Text::Hint("vr_control_mode"));
        // The favourite tools by a slide of the right thumb (`vr-ui`'s `quick_tools`): off out of
        // the box.
        ui_kit::checkbox(ui, &tr("prefs.vr.quick_tools"), &mut s.quick_tools);
        ui_kit::text(ui, &tr("prefs.vr.quick_tools_hint"), ui_kit::Text::Hint("vr_quick_tools"));
        // Sizes said aloud (`vr-ui`'s `spoken_sizes`): on out of the box; it does something only
        // where the headset has a speech recogniser.
        ui_kit::checkbox(ui, &tr("prefs.vr.speech"), &mut s.speech);
        ui_kit::text(ui, &tr("prefs.vr.speech_hint"), ui_kit::Text::Hint("vr_speech"));
        buttons(app, ui);
    });
    ui_kit::settings_section(ui, "vr_select", &tr("prefs.vr.sec_select"), |ui| select_settings(&mut app.preferences.vr, ui));
    ui_kit::settings_section(ui, "vr_tool_arc", &tr("prefs.vr.tool_arc"), |ui| arc_layouts(app, ui));
    ui_kit::settings_section(ui, "vr_display", &tr("prefs.vr.sec_display"), |ui| display_settings(app, ui));
    let s = &mut app.preferences.vr;
    // Numbers in fields: they are seldom changed, and only while VR is worked out.
    let number = |ui: &mut egui::Ui, words: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, step: f64| {
        ui_kit::row(ui, &tr(words), |ui| ui_kit::settings_number(ui, value, range, step));
    };
    ui_kit::settings_section(ui, "vr_hold", &tr("prefs.vr.sec_hold"), |ui| {
        ui_kit::checkbox(ui, &tr("prefs.vr.stick_labels"), &mut s.stick_labels);
        choose(
            ui,
            &tr("prefs.vr.two_hands"),
            "vr_two_hands",
            &[tr("prefs.vr.two_hands_scale"), tr("prefs.vr.two_hands_equal"), tr("prefs.vr.two_hands_lead")],
            &mut s.two_hands,
            &[TwoHands::ScaleMove, TwoHands::Equal, TwoHands::Lead],
        );
        ui_kit::checkbox(ui, &tr("prefs.vr.snap_real_size"), &mut s.snap_real_size);
        number(ui, "prefs.vr.push_speed", &mut s.push_speed, PUSH_SPEED, 0.05);
        // The right stick's standard views (nothing selected): how far from the face the model
        // clears, how far below the gaze its middle sits, how far the head may move before a view
        // moves it, and the centre drawn to tune them.
        let metres: fn(f64) -> String = |v| format!("{v:.2} m");
        ui_kit::row(ui, &tr("prefs.vr.view_snap_distance"), |ui| {
            ui_kit::slider(ui, &mut s.view_snap_distance, VIEW_SNAP_DISTANCE, ui_kit::Slider { step: Some(0.05), format: metres, ..Default::default() })
        });
        let degrees: fn(f64) -> String = |v| format!("{v:.0}°");
        ui_kit::row(ui, &tr("prefs.vr.view_snap_below"), |ui| {
            ui_kit::slider(ui, &mut s.view_snap_below, VIEW_SNAP_BELOW, ui_kit::Slider { step: Some(1.0), format: degrees, ..Default::default() })
        });
        ui_kit::row(ui, &tr("prefs.vr.view_snap_threshold"), |ui| {
            ui_kit::slider(ui, &mut s.view_snap_threshold, VIEW_SNAP_THRESHOLD, ui_kit::Slider { step: Some(0.01), format: metres, ..Default::default() })
        });
        ui_kit::checkbox(ui, &tr("prefs.vr.view_snap_debug"), &mut s.view_snap_debug);
        // A running tool's values as handles on the model, pulled by hand (docs/vr.md).
        ui_kit::checkbox(ui, &tr("prefs.vr.handles"), &mut s.handles);
        ui_kit::text(ui, &tr("prefs.vr.handles_hint"), ui_kit::Text::Hint("vr_handles"));
        // Fillet and Chamfer in the headset: Tangent Chain by how many edges are picked.
        segments(
            ui,
            &tr("prefs.vr.tangent_chain"),
            &[tr("prefs.vr.tangent_chain_auto"), tr("prefs.vr.tangent_chain_tool")],
            &mut s.tangent_chain,
            &[TangentChain::Automatic, TangentChain::ToolDefault],
        );
        ui_kit::text(ui, &tr("prefs.vr.tangent_chain_hint"), ui_kit::Text::Hint("vr_tangent_chain"));
    });
    ui_kit::settings_section(ui, "vr_belt", &tr("prefs.vr.sec_belt"), |ui| {
        ui_kit::checkbox(ui, &tr("prefs.vr.belt"), &mut s.belt);
        ui_kit::checkbox(ui, &tr("prefs.vr.belt_locked"), &mut s.belt_locked);
        segments(
            ui,
            &tr("prefs.vr.belt_place"),
            &[tr("prefs.vr.belt_place_top"), tr("prefs.vr.belt_place_bottom")],
            &mut s.belt_place,
            &[BeltPlace::Top, BeltPlace::Bottom],
        );
        // At the top the belt stands at a set angle above the eyes; the drop is the bottom's.
        let top = s.belt_place == BeltPlace::Top;
        if !top {
            number(ui, "prefs.vr.belt_drop", &mut s.belt_drop, BELT_DROP, 0.05);
        }
        number(ui, "prefs.vr.belt_distance", &mut s.belt_distance, BELT_DISTANCE, 0.05);
        number(ui, "prefs.vr.belt_curve", &mut s.belt_curve, BELT_CURVE, 0.05);
        // The middle choice is the side toward the view: above a bottom belt, below a top one.
        let middle = if top { "prefs.vr.side_below" } else { "prefs.vr.side_above" };
        segments(
            ui,
            &tr("prefs.vr.browser_side"),
            &[tr("prefs.vr.side_left"), tr("prefs.vr.side_right"), tr(middle)],
            &mut s.browser_side,
            &[BrowserSide::Left, BrowserSide::Right, BrowserSide::Above],
        );
        number(ui, "prefs.vr.browser_height", &mut s.browser_height, BROWSER_HEIGHT, 0.01);
        number(ui, "prefs.vr.browser_width", &mut s.browser_width, BROWSER_WIDTH, 10.0);
        // The numbers in the windows, changed by moving the hand (docs/vr.md).
        ui_kit::checkbox(ui, &tr("prefs.vr.number_scrub"), &mut s.number_scrub);
        ui_kit::text(ui, &tr("prefs.vr.number_scrub_hint"), ui_kit::Text::Hint("vr_number_scrub"));
    });
    ui_kit::settings_section(ui, "vr_look", &tr("prefs.vr.sec_look"), |ui| {
        ui_kit::checkbox(ui, &tr("prefs.vr.passthrough"), &mut s.passthrough);
        ui_kit::checkbox(ui, &tr("prefs.vr.joints"), &mut s.joints);
        number(ui, "prefs.vr.grid", &mut s.grid, SHARE, 0.05);
        number(ui, "prefs.vr.grid_reach", &mut s.grid_reach, GRID_REACH, 1.0);
        number(ui, "prefs.vr.horizon", &mut s.horizon, SHARE, 0.05);
        segments(
            ui,
            &tr("prefs.vr.scale_readout"),
            &[tr("prefs.vr.readout_while"), tr("prefs.vr.readout_always"), tr("prefs.vr.readout_never")],
            &mut s.scale_readout,
            &[ScaleReadout::WhileScaling, ScaleReadout::Always, ScaleReadout::Never],
        );
        number(ui, "prefs.vr.sign_size", &mut s.sign_size, SIGN_SIZE, 0.1);
        number(ui, "prefs.vr.fade", &mut s.fade, FADE, 0.05);
        number(ui, "prefs.vr.menu_bubble", &mut s.menu_bubble, MENU_BUBBLE, 0.005);
        number(ui, "prefs.vr.ray_length", &mut s.ray_length, RAY_LENGTH, 0.1);
        number(ui, "prefs.vr.stick_label_gap", &mut s.stick_label_gap, LABEL_GAP, 0.005);
        number(ui, "prefs.vr.stick_label_lift", &mut s.stick_label_lift, LABEL_LIFT, 0.005);
        number(ui, "prefs.vr.haptics", &mut s.haptics, HAPTICS, 0.1);
        accent(ui, s);
    });
    // Controller inputs… while a VR session runs: the headset shows them in its Options window.
    let mut inputs = false;
    let vr_running = app.services.vr_connected;
    ui_kit::settings_section(ui, "vr_controllers", &tr("prefs.vr.sec_controllers"), |ui| {
        if vr_running {
            let open = ui_kit::button(ui, tr("vr.inputs_open"), ui_kit::Button::Normal);
            crate::scenario::publish_target("prefs:vr_controller_inputs", open.rect);
            inputs = open.clicked();
        }
        // Both controllers see-through all the time, the body and the buttons apart (applied
        // at once in the headset, as the slider moves).
        let percent: fn(f64) -> String = |v| format!("{:.0}%", v * 100.0);
        for (words, value) in [("prefs.vr.controller_body", &mut s.controller_body), ("prefs.vr.controller_buttons", &mut s.controller_buttons)] {
            ui_kit::row(ui, &tr(words), |ui| {
                ui_kit::slider(ui, value, CONTROLLER_OPACITY, ui_kit::Slider { step: Some(0.05), format: percent, ..Default::default() })
            });
        }
        ui_kit::text(ui, &tr("prefs.vr.controller_opacity_hint"), ui_kit::Text::Hint("vr_controller_opacity"));
        controller_fits(ui, &mut s.controllers);
        // The laser pointer: where its ray starts and how it is turned, for the right controller
        // (the left mirrored), applied at once in the headset.
        ui_kit::text(ui, &tr("prefs.vr.pointer"), ui_kit::Text::Heading("vr_pointer"));
        ui_kit::text(ui, &tr("prefs.vr.pointer_hint"), ui_kit::Text::Hint("vr_pointer_hint"));
        ui_kit::checkbox(ui, &tr("prefs.vr.pointer_show_centre"), &mut s.pointer_show_centre);
        let mm: fn(f64) -> String = |v| format!("{v:+.0} mm");
        let words = ["prefs.vr.pointer_right", "prefs.vr.pointer_up", "prefs.vr.pointer_forward"];
        for (words, value) in words.into_iter().zip(s.pointer_centre.iter_mut()) {
            ui_kit::row(ui, &tr(words), |ui| ui_kit::slider(ui, value, POINTER_CENTRE, ui_kit::Slider { step: Some(1.0), format: mm, ..Default::default() }));
        }
        let degrees: fn(f64) -> String = |v| format!("{v:+.1}°");
        for (words, value, range) in [
            ("prefs.vr.pointer_longitude", &mut s.pointer_longitude, POINTER_LONGITUDE),
            ("prefs.vr.pointer_latitude", &mut s.pointer_latitude, POINTER_LATITUDE),
        ] {
            ui_kit::row(ui, &tr(words), |ui| ui_kit::slider(ui, value, range, ui_kit::Slider { step: Some(0.5), format: degrees, ..Default::default() }));
        }
        let distance: fn(f64) -> String = |v| format!("{v:.0} mm");
        ui_kit::row(ui, &tr("prefs.vr.pointer_start"), |ui| {
            ui_kit::slider(ui, &mut s.pointer_start, POINTER_START, ui_kit::Slider { step: Some(1.0), format: distance, ..Default::default() })
        });
        // The sketch's tool ring round the centre point (applied at once in the headset).
        ui_kit::text(ui, &tr("prefs.vr.ring"), ui_kit::Text::Heading("vr_ring"));
        let whole: fn(f64) -> String = |v| format!("{v:.0}°");
        ui_kit::row(ui, &tr("prefs.vr.ring_spread"), |ui| {
            ui_kit::slider(ui, &mut s.ring_spread, RING_SPREAD, ui_kit::Slider { step: Some(1.0), format: whole, ..Default::default() })
        });
        ui_kit::row(ui, &tr("prefs.vr.ring_radius"), |ui| {
            ui_kit::slider(ui, &mut s.ring_radius, RING_RADIUS, ui_kit::Slider { step: Some(1.0), format: distance, ..Default::default() })
        });
        for (words, value) in [("prefs.vr.ring_longitude", &mut s.ring_longitude), ("prefs.vr.ring_latitude", &mut s.ring_latitude)] {
            ui_kit::row(ui, &tr(words), |ui| ui_kit::slider(ui, value, RING_ANGLE, ui_kit::Slider { step: Some(0.5), format: degrees, ..Default::default() }));
        }
        ui_kit::row(ui, &tr("prefs.vr.ring_dot_gap"), |ui| {
            ui_kit::slider(ui, &mut s.ring_dot_gap, RING_DOT_GAP, ui_kit::Slider { step: Some(1.0), format: distance, ..Default::default() })
        });
        let percent: fn(f64) -> String = |v| format!("{v:.0}%");
        ui_kit::row(ui, &tr("prefs.vr.ring_unfocused"), |ui| {
            ui_kit::slider(ui, &mut s.ring_unfocused, RING_UNFOCUSED, ui_kit::Slider { step: Some(1.0), format: percent, ..Default::default() })
        });
        let times: fn(f64) -> String = |v| format!("{v:.2}×");
        ui_kit::row(ui, &tr("prefs.vr.ring_scale"), |ui| {
            ui_kit::slider(ui, &mut s.ring_scale, RING_SCALE, ui_kit::Slider { step: Some(0.05), format: times, ..Default::default() })
        });
    });
    // The active tool's icon on the front of the right controller (applied at once in the
    // headset, as the sliders move).
    ui_kit::settings_section(ui, "vr_tool_in_hand", &tr("prefs.vr.sec_tool_in_hand"), |ui| {
        ui_kit::checkbox(ui, &tr("prefs.vr.tool_in_hand"), &mut s.tool_in_hand);
        let mm: fn(f64) -> String = |v| format!("{v:+.0} mm");
        let words = ["prefs.vr.tool_in_hand_right", "prefs.vr.tool_in_hand_up", "prefs.vr.tool_in_hand_forward"];
        for (words, value) in words.into_iter().zip(s.tool_in_hand_at.iter_mut()) {
            ui_kit::row(ui, &tr(words), |ui| ui_kit::slider(ui, value, TOOL_IN_HAND_AT, ui_kit::Slider { step: Some(1.0), format: mm, ..Default::default() }));
        }
        let size: fn(f64) -> String = |v| format!("{v:.0} mm");
        ui_kit::row(ui, &tr("prefs.vr.tool_in_hand_size"), |ui| {
            ui_kit::slider(ui, &mut s.tool_in_hand_size, TOOL_IN_HAND_SIZE, ui_kit::Slider { step: Some(1.0), format: size, ..Default::default() })
        });
    });
    ui_kit::settings_section(ui, "vr_place", &tr("prefs.vr.sec_place"), |ui| {
        number(ui, "prefs.vr.first_distance", &mut s.first_distance, FIRST_DISTANCE, 0.05);
        number(ui, "prefs.vr.first_size", &mut s.first_size, FIRST_SIZE, 0.05);
        number(ui, "prefs.vr.first_drop", &mut s.first_drop, FIRST_DROP, 0.05);
    });
    // Experiments, to feel what a way of working is like before it is built for real.
    ui_kit::settings_section(ui, "vr_experimental", &tr("prefs.vr.sec_experimental"), |ui| {
        // A pointer from the head as an eye tracker would give it (the middle of the view), in
        // place of the right hand's ray; its accuracy, and whether the ray it picks with wanders
        // within it.
        ui_kit::checkbox(ui, &tr("prefs.vr.gaze_pointer"), &mut s.gaze_pointer);
        let degrees: fn(f64) -> String = |v| format!("{v:.2}°");
        ui_kit::row(ui, &tr("prefs.vr.gaze_accuracy"), |ui| {
            ui_kit::slider(ui, &mut s.gaze_accuracy, GAZE_ACCURACY, ui_kit::Slider { step: Some(0.05), format: degrees, ..Default::default() })
        });
        ui_kit::checkbox(ui, &tr("prefs.vr.gaze_error"), &mut s.gaze_error);
        ui_kit::text(ui, &tr("prefs.vr.gaze_pointer_hint"), ui_kit::Text::Hint("vr_gaze_pointer"));
    });
    if ui_kit::button(ui, tr("prefs.vr.defaults"), ui_kit::Button::Normal).clicked() {
        *s = VrSettings::default();
    }
    if inputs {
        app.services.vr_controller_inputs.open = true;
    }
}

/// Each hand's controller moved by hand ([`ControllerFit`]): for the left and then the right,
/// sliders for where it is moved, how it is turned and how big it is (applied at once in the
/// headset), and a Reset that puts that hand back where the VR software has it.
fn controller_fits(ui: &mut egui::Ui, fits: &mut [ControllerFit; 2]) {
    let tr = |k: &str| solidcraft_ui_text::tr(k).to_string();
    ui_kit::text(ui, &tr("prefs.vr.controllers_hint"), ui_kit::Text::Hint("vr_controllers"));
    let slider = |ui: &mut egui::Ui, words: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, step: f64, format: fn(f64) -> String| {
        ui_kit::row(ui, &tr(words), |ui| ui_kit::slider(ui, value, range, ui_kit::Slider { step: Some(step), format, ..Default::default() }));
    };
    let cm: fn(f64) -> String = |v| format!("{v:+.1} cm");
    let degrees: fn(f64) -> String = |v| format!("{v:+.1}°");
    let hands = [("prefs.vr.controller_left", "vr_controller_left"), ("prefs.vr.controller_right", "vr_controller_right")];
    for (fit, (heading, id)) in fits.iter_mut().zip(hands) {
        ui_kit::text(ui, &tr(heading), ui_kit::Text::Heading(id));
        slider(ui, "prefs.vr.fit_right", &mut fit.right_cm, FIT_OFFSET_CM, 0.1, cm);
        slider(ui, "prefs.vr.fit_up", &mut fit.up_cm, FIT_OFFSET_CM, 0.1, cm);
        slider(ui, "prefs.vr.fit_forward", &mut fit.forward_cm, FIT_OFFSET_CM, 0.1, cm);
        slider(ui, "prefs.vr.fit_tilt", &mut fit.tilt, FIT_ANGLE, 0.5, degrees);
        slider(ui, "prefs.vr.fit_turn", &mut fit.turn, FIT_ANGLE, 0.5, degrees);
        slider(ui, "prefs.vr.fit_roll", &mut fit.roll, FIT_ANGLE, 0.5, degrees);
        slider(ui, "prefs.vr.fit_scale", &mut fit.scale, FIT_SCALE, 0.01, |v| format!("{v:.2}×"));
        let reset = ui_kit::button(ui, tr("prefs.vr.fit_reset"), ui_kit::Button::Enabled(*fit != ControllerFit::NONE));
        crate::scenario::publish_target(&format!("prefs:{id}_reset"), reset.rect);
        if reset.clicked() {
            *fit = ControllerFit::NONE;
        }
    }
}

/// The VR accent: its choices in a list, SolidCraft's own (the theme's) first, and a colour
/// field for the custom one, shown while it is chosen.
fn accent(ui: &mut egui::Ui, s: &mut VrSettings) {
    let tr = |k: &str| solidcraft_ui_text::tr(k).to_string();
    let names: Vec<String> = VrAccent::ALL.iter().map(|a| tr(a.words())).collect();
    choose(ui, &tr("prefs.vr.accent"), "vr_accent", &names, &mut s.accent, &VrAccent::ALL);
    if s.accent == VrAccent::Custom {
        ui_kit::row(ui, &tr("prefs.vr.accent_custom_colour"), |ui| ui_kit::color_field(ui, &mut s.accent_custom));
    }
    ui_kit::text(ui, &tr("prefs.vr.accent_hint"), ui_kit::Text::Hint("vr_accent"));
}

/// The headset's display: the eyes' render resolution (each choice with the pixels it draws, where
/// a headset is connected), the display rate among those it offers, and the frame-rate counter.
fn display_settings(app: &mut SolveApp, ui: &mut egui::Ui) {
    let tr = |k: &str| solidcraft_ui_text::tr(k).to_string();
    let shown = app.services.vr_display.clone();
    let s = &mut app.preferences.vr;
    let pixels = |percent: u16| {
        let size = shown.as_ref().and_then(|d| d.sizes.iter().find(|(p, _)| *p == percent).map(|(_, size)| *size));
        size.map_or(String::new(), |[w, h]| format!(" ({w} × {h})"))
    };
    // 100 % is the headset's panel; the recommended size stands among the scales where its share
    // of the panel is known (with a headset on), else first.
    let recommended = shown.as_ref().and_then(|d| d.recommended);
    let mut values: Vec<Resolution> = RESOLUTION_SCALES.map(Resolution::Scale).to_vec();
    if let Resolution::Scale(p) = s.resolution
        && !RESOLUTION_SCALES.contains(&p)
    {
        values.push(s.resolution);
    }
    let percent_of = |v: &Resolution| match v {
        Resolution::Scale(p) => u32::from(*p),
        Resolution::Recommended => recommended.map_or(1000, |(p, _)| u32::from(p)),
        Resolution::Dynamic => 0,
    };
    values.push(Resolution::Recommended);
    values.sort_by_key(|v| std::cmp::Reverse(percent_of(v)));
    values.push(Resolution::Dynamic);
    let names: Vec<String> = values
        .iter()
        .map(|v| match v {
            Resolution::Recommended => match recommended {
                Some((p, [w, h])) => format!("{p}% – {} ({w} × {h})", tr("prefs.vr.resolution_recommended")),
                None => tr("prefs.vr.resolution_recommended"),
            },
            Resolution::Scale(p) => format!("{p}%{}", pixels(*p)),
            Resolution::Dynamic => format!("{} ({DYNAMIC_FLOOR}–100%)", tr("prefs.vr.resolution_dynamic")),
        })
        .collect();
    choose(ui, &tr("prefs.vr.resolution"), "vr_resolution", &names, &mut s.resolution, &values);
    ui_kit::text(ui, &tr("prefs.vr.resolution_hint"), ui_kit::Text::Hint("vr_resolution_hint"));
    if let Some(d) = &shown {
        let [w, h] = d.eye;
        let now = solidcraft_ui_text::format("prefs.vr.resolution_now", &[("width", &w.to_string()), ("height", &h.to_string())]);
        ui_kit::text(ui, &now, ui_kit::Text::Hint("vr_resolution_now"));
    }
    // The rates the headset offers, and a saved one it does not (another headset's), so the
    // choice shows as it is.
    let mut rates: Vec<f32> = vec![0.0];
    rates.extend(shown.as_ref().map(|d| d.rates.clone()).unwrap_or_default());
    if s.refresh_rate > 0.0 && !rates.iter().any(|r| (r - s.refresh_rate).abs() <= 0.5) {
        rates.push(s.refresh_rate);
    }
    let hz = |r: f32| solidcraft_ui_text::format("prefs.vr.refresh_hz", &[("rate", &format!("{}", (r * 10.0).round() / 10.0))]);
    let names: Vec<String> = rates.iter().map(|r| if *r > 0.0 { hz(*r) } else { tr("prefs.vr.refresh_default") }).collect();
    let mut chosen = rates.iter().copied().find(|r| (r - s.refresh_rate).abs() <= 0.5).unwrap_or(0.0);
    choose(ui, &tr("prefs.vr.refresh_rate"), "vr_refresh_rate", &names, &mut chosen, &rates);
    s.refresh_rate = chosen;
    match &shown {
        Some(d) if d.rates.is_empty() => {
            ui_kit::text(ui, &tr("prefs.vr.refresh_none"), ui_kit::Text::Hint("vr_refresh_none"));
        }
        Some(VrDisplay { rate: Some(rate), .. }) => {
            let now = solidcraft_ui_text::format("prefs.vr.refresh_now", &[("rate", &format!("{}", (rate * 10.0).round() / 10.0))]);
            ui_kit::text(ui, &now, ui_kit::Text::Hint("vr_refresh_now"));
        }
        _ => {}
    }
    ui_kit::checkbox(ui, &tr("prefs.vr.show_frame_rate"), &mut s.show_frame_rate);
    // A narrower field of view, to see how the interface looks on a smaller display (applied
    // from the next frame).
    ui_kit::checkbox(ui, &tr("prefs.vr.narrow_fov"), &mut s.narrow_fov);
    if s.narrow_fov {
        let degrees: fn(f64) -> String = |v| format!("{v:.0}°");
        let no_limit: fn(f64) -> String = |v| if v >= f64::from(*NARROW_FOV.end()) { solidcraft_ui_text::tr("prefs.vr.narrow_fov_no_limit").to_string() } else { format!("{v:.0}°") };
        for (words, value, format) in [("prefs.vr.narrow_fov_across", &mut s.narrow_fov_across, degrees), ("prefs.vr.narrow_fov_high", &mut s.narrow_fov_high, no_limit)] {
            ui_kit::row(ui, &tr(words), |ui| ui_kit::slider(ui, value, NARROW_FOV, ui_kit::Slider { step: Some(1.0), format, ..Default::default() }));
        }
    }
    ui_kit::text(ui, &tr("prefs.vr.narrow_fov_hint"), ui_kit::Text::Hint("vr_narrow_fov"));
}

/// The tool arc's tuning: "Show the pick's workings", a slider for each of its numbers
/// ([`ARC_TUNING`]; the headset's open arc takes them at once) and a Reset to the arc's own.
fn arc_tuning(ui: &mut egui::Ui, s: &mut VrSettings) {
    let tr = |k: &str| solidcraft_ui_text::tr(k).to_string();
    ui_kit::checkbox(ui, &tr("prefs.vr.arc_workings"), &mut s.arc_workings);
    ui_kit::text(ui, &tr("prefs.vr.arc_workings_hint"), ui_kit::Text::Hint("vr_arc_workings"));
    ui_kit::text(ui, &tr("prefs.vr.arc_tuning"), ui_kit::Text::Heading("vr_arc_tuning"));
    for f in ARC_TUNING {
        let value = (f.field)(&mut s.arc_tuning);
        ui_kit::row(ui, &tr(f.words), |ui| {
            ui_kit::slider(ui, value, f.range.clone(), ui_kit::Slider { step: Some(f.step), format: f.format, ..Default::default() })
        });
    }
    let reset = ui_kit::button(ui, tr("prefs.vr.arc_tuning_reset"), ui_kit::Button::Enabled(s.arc_tuning != ArcTuning::STOCK));
    crate::scenario::publish_target("prefs:vr_arc_tuning_reset", reset.rect);
    if reset.clicked() {
        s.arc_tuning = ArcTuning::STOCK;
    }
}

/// The tool arc: whether the model behind it is blurred, then as arranged in the headset: how it
/// is arranged there, which tabs have a layout of their own, and "Reset tool arc layouts", after
/// which every tab shows its own tools again.
fn arc_layouts(app: &mut SolveApp, ui: &mut egui::Ui) {
    let tr = |k: &str| solidcraft_ui_text::tr(k).to_string();
    ui_kit::checkbox(ui, &tr("prefs.vr.arc_blur"), &mut app.preferences.vr.arc_blur);
    ui_kit::text(ui, &tr("prefs.vr.arc_blur_hint"), ui_kit::Text::Hint("vr_arc_blur"));
    segments(
        ui,
        &tr("prefs.vr.arc_blur_method"),
        &[tr("prefs.vr.arc_blur_method_smooth"), tr("prefs.vr.arc_blur_method_dual_kawase"), tr("prefs.vr.arc_blur_method_down_up")],
        &mut app.preferences.vr.arc_blur_method,
        &[BlurMethod::Smooth, BlurMethod::DualKawase, BlurMethod::DownUp],
    );
    arc_tuning(ui, &mut app.preferences.vr);
    ui_kit::text(ui, &tr("prefs.vr.arc_layouts_hint"), ui_kit::Text::Hint("vr_arc_layouts"));
    use crate::vr_arc_contexts::ArcContext;
    let kept = &app.preferences.vr.tool_arcs;
    let tabs: Vec<String> =
        kept.iter().filter(|l| ArcContext::of_key(&l.tab).is_none()).map(|l| app.tr_label(&crate::workspace::tab_name(&l.tab)).to_string()).collect();
    let contexts: Vec<String> = kept.iter().filter_map(|l| ArcContext::of_key(&l.tab)).map(|c| tr(c.words())).collect();
    let words = if tabs.is_empty() {
        tr("prefs.vr.arc_layouts_none")
    } else {
        solidcraft_ui_text::format("prefs.vr.arc_layouts_some", &[("tabs", &tabs.join(", "))])
    };
    ui_kit::text(ui, &words, ui_kit::Text::Hint("vr_arc_layouts_kept"));
    let response = ui_kit::button(ui, tr("prefs.vr.arc_layouts_reset"), ui_kit::Button::Enabled(!tabs.is_empty()));
    crate::scenario::publish_target("prefs:vr_arc_layouts_reset", response.rect);
    if response.clicked() {
        crate::vr_tools::reset_arc_layouts(app);
    }
    // The contexts' arcs (on an edge, a face...), arranged apart from the tabs'.
    let words = if contexts.is_empty() {
        tr("prefs.vr.arc_contexts_none")
    } else {
        solidcraft_ui_text::format("prefs.vr.arc_contexts_some", &[("contexts", &contexts.join(", "))])
    };
    ui_kit::text(ui, &words, ui_kit::Text::Hint("vr_arc_contexts_kept"));
    let response = ui_kit::button(ui, tr("prefs.vr.arc_contexts_reset"), ui_kit::Button::Enabled(!contexts.is_empty()));
    crate::scenario::publish_target("prefs:vr_arc_contexts_reset", response.rect);
    if response.clicked() {
        crate::vr_arc_contexts::reset_layouts(app);
    }
}

/// Which inputs do what: an action a row, its inputs as chips ("Trigger L"); "+" adds one, a
/// click on a chip offers to take it out.
fn buttons(app: &mut SolveApp, ui: &mut egui::Ui) {
    let tr = |k: &str| solidcraft_ui_text::tr(k).to_string();
    ui_kit::text(ui, &tr("prefs.vr.inputs"), ui_kit::Text::Hint("vr_inputs"));
    let actions: [(&str, &str, fn(&mut VrSettings) -> &mut Binding); 9] = [
        ("select", "prefs.vr.select", |s| &mut s.select),
        ("grab", "prefs.vr.grab", |s| &mut s.grab),
        ("tool_arc", "prefs.vr.tool_arc", |s| &mut s.tool_arc),
        ("confirm", "prefs.vr.confirm", |s| &mut s.confirm),
        ("back", "prefs.vr.back", |s| &mut s.back),
        // Saved as Undo's: the button is Accept now (Undo is the left stick's).
        ("undo", "prefs.vr.accept", |s| &mut s.undo),
        ("redo", "prefs.vr.redo", |s| &mut s.redo),
        ("put_back", "prefs.vr.put_back", |s| &mut s.put_back),
        ("section", "prefs.vr.section_action", |s| &mut s.section),
    ];
    let hands = [tr("prefs.vr.col_left"), tr("prefs.vr.col_right")];
    let chip = |input: Input, side: usize| format!("{} {}", tr(input.words()), hands[side]);
    for (id, words, binding) in actions {
        let b = binding(&mut app.preferences.vr);
        ui_kit::row(ui, &tr(words), |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut remove = None;
                for side in 0..2 {
                    let list = if side == 0 { &b.left } else { &b.right };
                    for input in list {
                        ui_kit::compact_dropdown_menu(ui, format!("vr_input_{id}_{side}_{input:?}"), &chip(*input, side), |ui| {
                            if ui_kit::list_picker(ui, &format!("vr_input_{id}_{side}_{input:?}_remove"), &tr("prefs.vr.remove_input"), false)
                                .clicked()
                            {
                                remove = Some((side, *input));
                            }
                        });
                    }
                }
                let mut add = None;
                ui_kit::compact_dropdown_menu(ui, format!("vr_input_{id}_add"), "+", |ui| {
                    for side in 0..2 {
                        for input in b.unused(side) {
                            if ui_kit::list_picker(ui, &format!("vr_input_{id}_add_{side}_{input:?}"), &chip(input, side), false).clicked() {
                                add = Some((side, input));
                            }
                        }
                    }
                });
                if let Some((side, input)) = remove {
                    b.remove(side, input);
                }
                if let Some((side, input)) = add {
                    b.add(side, input);
                }
            });
        });
    }
    // What Confirm and Back do, and how Confirm shares a button with the tool arc (docs/vr.md).
    ui_kit::text(ui, &tr("prefs.vr.confirm_back_hint"), ui_kit::Text::Hint("vr_confirm_back"));
}

/// Selecting with no tool running: what the ray lights and Select takes ([`SelectFilter`]), and
/// how far off the ray a corner or an edge is still taken (a factor on the ray's own reach).
fn select_settings(s: &mut VrSettings, ui: &mut egui::Ui) {
    let tr = |k: &str| solidcraft_ui_text::tr(k).to_string();
    segments(
        ui,
        &tr("prefs.vr.select_filter"),
        &[
            tr("prefs.vr.select_all"),
            tr("prefs.vr.select_corners"),
            tr("prefs.vr.select_edges"),
            tr("prefs.vr.select_faces"),
            tr("prefs.vr.select_parts"),
        ],
        &mut s.select_filter,
        &[SelectFilter::All, SelectFilter::Corners, SelectFilter::Edges, SelectFilter::Faces, SelectFilter::Parts],
    );
    ui_kit::row(ui, &tr("prefs.vr.select_reach"), |ui| ui_kit::settings_number(ui, &mut s.select_reach, SELECT_REACH, 0.1));
    ui_kit::text(ui, &tr("prefs.vr.select_hint"), ui_kit::Text::Hint("vr_select"));
    // How the standalone headset draws the design Origin's planes (picked as drawn).
    segments(
        ui,
        &tr("prefs.vr.origin_style"),
        &[tr("prefs.vr.origin_original"), tr("prefs.vr.origin_corner")],
        &mut s.origin_style,
        &[OriginStyle::Original, OriginStyle::Corner],
    );
}

/// A row of segments choosing `value` among `values`, named by `names`.
fn segments<T: Copy + PartialEq>(ui: &mut egui::Ui, label: &str, names: &[String], value: &mut T, values: &[T]) {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    ui_kit::row(ui, label, |ui| {
        let mut at = values.iter().position(|v| v == value).unwrap_or(0);
        if ui_kit::settings_segments(ui, label, &mut at, &names) {
            *value = values.get(at).copied().unwrap_or(*value);
        }
    });
}

/// A dropdown row choosing `value` among `values`, named by `names`.
fn choose<T: Copy + PartialEq>(ui: &mut egui::Ui, label: &str, id: &str, names: &[String], value: &mut T, values: &[T]) {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    ui_kit::row(ui, label, |ui| {
        let mut at = values.iter().position(|v| v == value).unwrap_or(0);
        // The dropdown's own response does not say a choice was made in its list: the choice is
        // read back instead.
        ui_kit::dropdown(ui, id, &mut at, &names);
        if let Some(v) = values.get(at) {
            *value = *v;
        }
    });
}
