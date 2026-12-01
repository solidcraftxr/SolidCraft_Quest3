//! The controllers: what each hand holds down and where it is, and which button of which
//! controller means what.
//!
//! The VR viewer (docs/vr.md) is driven by the controllers alone. OpenXR does not hand
//! out buttons; an app names its own actions (pick, grab, the stick) and suggests, for each kind
//! of controller it knows ([`PROFILES`]), which input each action reads. The runtime then binds
//! them, and the user can rebind them in the runtime's own settings (SteamVR's controller
//! bindings, for example). A controller the app has no suggestion for is bound by the runtime
//! from one of those it has.
//!
//! This module is plain data, built and tested everywhere; the session reads the actions into
//! [`HandInput`] (`Session::hands`).

use crate::view::Pose;

/// One of the two hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hand {
    Left,
    Right,
}

impl Hand {
    /// Both hands, left first: the order of every per-hand array.
    pub const BOTH: [Hand; 2] = [Hand::Left, Hand::Right];

    /// Its place in a per-hand array: 0 left, 1 right.
    pub fn index(self) -> usize {
        match self {
            Hand::Left => 0,
            Hand::Right => 1,
        }
    }

    /// The other hand.
    pub fn other(self) -> Hand {
        match self {
            Hand::Left => Hand::Right,
            Hand::Right => Hand::Left,
        }
    }

    /// The hand's OpenXR user path.
    pub fn path(self) -> &'static str {
        match self {
            Hand::Left => "/user/hand/left",
            Hand::Right => "/user/hand/right",
        }
    }
}

/// What the viewer reads from a controller: each physical input on its own, so that the app can
/// give any of them any job (Preferences › XR › VR) without new bindings, and the poses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    /// Where the hand holds the controller (a pose): what a grab moves with.
    Grip,
    /// Where the controller points (a pose, pointing down its −Z): where the ray starts.
    Aim,
    /// The trigger, 0 to 1 (a pinch of a tracked hand; the select button of a one-button
    /// controller).
    Trigger,
    /// The grip button, 0 to 1 (a grip that only clicks reads 0 or 1; a closed tracked hand).
    Squeeze,
    /// The thumbstick, or the touchpad where there is none: x right, y up, each −1 to 1.
    Stick,
    /// The controller's vibration.
    Haptic,
    /// Pressing the stick (the touchpad).
    StickClick,
    /// The lower face button: A (X on a left Touch controller).
    Primary,
    /// The upper face button: B (Y on a left Touch controller).
    Secondary,
    /// The menu button, where a controller has one for apps.
    Menu,
    /// The lower face button (A, X) touched.
    PrimaryTouch,
    /// The upper face button (B, Y) touched.
    SecondaryTouch,
    /// The stick touched.
    StickTouch,
    /// The trigger touched.
    TriggerTouch,
    /// The thumb rest touched.
    ThumbrestTouch,
    /// A finger near the trigger (not touching it yet).
    TriggerNear,
    /// The thumb near the controller's top (its buttons, stick and thumb rest).
    ThumbNear,
    /// How hard the trigger is pressed past the end of its travel, 0 to 1.
    TriggerForce,
    /// How curled the finger on the trigger is, 0 (pointing) to 1 (flat on it).
    TriggerCurl,
    /// How far the finger has slid along the trigger, 0 (flat on it) to 1 (drawn back).
    TriggerSlide,
}

impl Control {
    /// Every control, in the order the session makes its actions.
    pub const ALL: [Control; 20] = [
        Control::Grip,
        Control::Aim,
        Control::Trigger,
        Control::Squeeze,
        Control::Stick,
        Control::Haptic,
        Control::StickClick,
        Control::Primary,
        Control::Secondary,
        Control::Menu,
        Control::PrimaryTouch,
        Control::SecondaryTouch,
        Control::StickTouch,
        Control::TriggerTouch,
        Control::ThumbrestTouch,
        Control::TriggerNear,
        Control::ThumbNear,
        Control::TriggerForce,
        Control::TriggerCurl,
        Control::TriggerSlide,
    ];

    /// The sensors that are on or off: what is touched, and what a finger or the thumb is near.
    pub const TOUCHES: [Control; 7] = [
        Control::PrimaryTouch,
        Control::SecondaryTouch,
        Control::StickTouch,
        Control::TriggerTouch,
        Control::ThumbrestTouch,
        Control::TriggerNear,
        Control::ThumbNear,
    ];

    /// The trigger's sensors that read an amount, 0 to 1: its force, curl and slide.
    pub const AMOUNTS: [Control; 3] = [Control::TriggerForce, Control::TriggerCurl, Control::TriggerSlide];

    /// Whether the control is one of the sensors ([`Control::TOUCHES`], [`Control::AMOUNTS`]):
    /// read for the Controller inputs window and `vr.state`, never for what a button does. A
    /// runtime that refuses a profile with them is asked again without them.
    pub fn is_sensor(self) -> bool {
        Control::TOUCHES.contains(&self) || Control::AMOUNTS.contains(&self)
    }

    /// Its bit in [`Sensors::offered`] and [`Sensors::on`]: its place in [`Control::ALL`].
    pub fn bit(self) -> u32 {
        Control::ALL.iter().position(|c| *c == self).map_or(0, |i| 1 << i)
    }

    /// The action's name for the runtime: lower case, unique within the viewer's action set.
    pub fn name(self) -> &'static str {
        match self {
            Control::Grip => "grip_pose",
            Control::Aim => "aim_pose",
            Control::Trigger => "trigger",
            Control::Squeeze => "squeeze",
            Control::Stick => "stick",
            Control::Haptic => "haptic",
            Control::StickClick => "stick_click",
            Control::Primary => "primary",
            Control::Secondary => "secondary",
            Control::Menu => "menu",
            Control::PrimaryTouch => "primary_touch",
            Control::SecondaryTouch => "secondary_touch",
            Control::StickTouch => "stick_touch",
            Control::TriggerTouch => "trigger_touch",
            Control::ThumbrestTouch => "thumbrest_touch",
            Control::TriggerNear => "trigger_near",
            Control::ThumbNear => "thumb_near",
            Control::TriggerForce => "trigger_force",
            Control::TriggerCurl => "trigger_curl",
            Control::TriggerSlide => "trigger_slide",
        }
    }

    /// What the runtime shows for the action in its binding settings: the input it stands for
    /// (what each one does is set in the app). English: OpenXR takes one name, and the runtime's
    /// binding screen is not translated by the app.
    pub fn label(self) -> &'static str {
        match self {
            Control::Grip => "Hand position",
            Control::Aim => "Pointing direction",
            Control::Trigger => "Trigger",
            Control::Squeeze => "Grip",
            Control::Stick => "Stick",
            Control::Haptic => "Vibration",
            Control::StickClick => "Stick click",
            Control::Primary => "A or X button",
            Control::Secondary => "B or Y button",
            Control::Menu => "Menu button",
            Control::PrimaryTouch => "A or X touched",
            Control::SecondaryTouch => "B or Y touched",
            Control::StickTouch => "Stick touched",
            Control::TriggerTouch => "Trigger touched",
            Control::ThumbrestTouch => "Thumb rest touched",
            Control::TriggerNear => "Finger near the trigger",
            Control::ThumbNear => "Thumb near the buttons",
            Control::TriggerForce => "Trigger force",
            Control::TriggerCurl => "Finger curl on the trigger",
            Control::TriggerSlide => "Finger slide on the trigger",
        }
    }

    /// Whether the control is something the runtime sends (vibration), not something it reads.
    pub fn is_output(self) -> bool {
        matches!(self, Control::Haptic)
    }
}

/// The suggested bindings for one kind of controller: for each control, the input path under
/// each hand's user path (`/user/hand/left` + `/input/trigger/value`).
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    /// The OpenXR interaction profile.
    pub path: &'static str,
    pub bindings: &'static [(Control, &'static str)],
    /// Inputs only one hand has, each a full path: the face buttons of a Touch controller,
    /// named differently on the two hands.
    pub extra: &'static [(Control, &'static str)],
    /// Inputs both hands have that the profile has only where the runtime has
    /// `XR_FB_touch_controller_proximity` ([`Offered::touch_proximity`]).
    pub proximity: &'static [(Control, &'static str)],
    /// What the runtime must offer for the profile to be suggested at all.
    pub needs: Needs,
}

/// What a profile needs of the runtime ([`Profile::suggested`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// Nothing: every runtime knows it.
    Nothing,
    /// `XR_EXT_hand_interaction` ([`Offered::hands_tracked`]).
    HandInteraction,
    /// `XR_META_touch_controller_plus` ([`Offered::touch_plus`]).
    TouchPlus,
}

/// The extensions the session has that change which inputs it can suggest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offered {
    /// `XR_EXT_hand_interaction`: tracked hands as controllers.
    pub hands_tracked: bool,
    /// `XR_META_touch_controller_plus`: the Touch Plus controller's own profile, with the
    /// trigger's force, curl, slide and nearness and the thumb's nearness.
    pub touch_plus: bool,
    /// `XR_FB_touch_controller_proximity`: the finger near the trigger and the thumb near the
    /// buttons on the Touch controller's profile.
    pub touch_proximity: bool,
}

impl Offered {
    /// None of them.
    pub const NONE: Offered = Offered { hands_tracked: false, touch_plus: false, touch_proximity: false };

    /// All of them.
    pub const ALL: Offered = Offered { hands_tracked: true, touch_plus: true, touch_proximity: true };
}

impl Profile {
    /// Every binding as the runtime takes it with the extensions `offered`, a full path for each:
    /// `bindings` under each hand's user path (left first), then `proximity` likewise where the
    /// runtime has its extension, then `extra` as written.
    pub fn paths(&self, offered: Offered) -> impl Iterator<Item = (Control, String)> + use<> {
        let (bindings, extra) = (self.bindings, self.extra);
        let proximity = if offered.touch_proximity { self.proximity } else { &[] };
        let under = move |list: &'static [(Control, &'static str)]| {
            Hand::BOTH.into_iter().flat_map(move |hand| list.iter().map(move |(control, input)| (*control, format!("{}{input}", hand.path()))))
        };
        under(bindings).chain(under(proximity)).chain(extra.iter().map(|(control, path)| (*control, (*path).to_string())))
    }

    /// [`Profile::paths`] without the sensors ([`Control::is_sensor`]): what is suggested again
    /// where the runtime refuses the whole set (a runtime that does not know a touch path).
    pub fn basic_paths(&self, offered: Offered) -> impl Iterator<Item = (Control, String)> + use<> {
        self.paths(offered).filter(|(control, _)| !control.is_sensor())
    }

    /// Whether the session suggests this profile with the extensions `offered`: tracked hands'
    /// only with `XR_EXT_hand_interaction`, the Touch Plus controller's only with
    /// `XR_META_touch_controller_plus`.
    pub fn suggested(&self, offered: Offered) -> bool {
        match self.needs {
            Needs::Nothing => true,
            Needs::HandInteraction => offered.hands_tracked,
            Needs::TouchPlus => offered.touch_plus,
        }
    }
}

/// Tracked hands' profile (`XR_EXT_hand_interaction`): suggested only where the runtime has the
/// extension.
pub const HAND_PROFILE: &str = "/interaction_profiles/ext/hand_interaction_ext";

/// The Touch Plus controller's profile (`XR_META_touch_controller_plus`; a Quest 3's): suggested
/// only where the runtime has the extension.
pub const TOUCH_PLUS_PROFILE: &str = "/interaction_profiles/meta/touch_controller_plus";

/// The poses and the vibration: every OpenXR controller has them, at the same paths.
const POSES: [(Control, &str); 3] = [(Control::Grip, "/input/grip/pose"), (Control::Aim, "/input/aim/pose"), (Control::Haptic, "/output/haptic")];

/// The face buttons of Meta's Touch controllers (Touch, Touch Plus), each clicked and touched: X
/// and Y on the left hand, A and B on the right, and the menu button on the left.
const TOUCH_FACE: [(Control, &str); 9] = [
    (Control::Primary, "/user/hand/left/input/x/click"),
    (Control::Secondary, "/user/hand/left/input/y/click"),
    (Control::Primary, "/user/hand/right/input/a/click"),
    (Control::Secondary, "/user/hand/right/input/b/click"),
    (Control::Menu, "/user/hand/left/input/menu/click"),
    (Control::PrimaryTouch, "/user/hand/left/input/x/touch"),
    (Control::SecondaryTouch, "/user/hand/left/input/y/touch"),
    (Control::PrimaryTouch, "/user/hand/right/input/a/touch"),
    (Control::SecondaryTouch, "/user/hand/right/input/b/touch"),
];

/// The controllers the viewer suggests bindings for. The runtime binds any other from one of
/// these. Only inputs both hands have are named in `bindings`, because a suggestion with one
/// unknown path is refused whole; one-hand inputs go in `extra`.
pub const PROFILES: &[Profile] = &[
    // Valve Index; SteamVR also binds the Steam Frame's controllers from it.
    Profile {
        path: "/interaction_profiles/valve/index_controller",
        bindings: &[
            POSES[0],
            POSES[1],
            POSES[2],
            (Control::Trigger, "/input/trigger/value"),
            (Control::Squeeze, "/input/squeeze/value"),
            (Control::Stick, "/input/thumbstick"),
            (Control::StickClick, "/input/thumbstick/click"),
            (Control::Primary, "/input/a/click"),
            (Control::Secondary, "/input/b/click"),
            (Control::TriggerTouch, "/input/trigger/touch"),
            (Control::StickTouch, "/input/thumbstick/touch"),
            (Control::PrimaryTouch, "/input/a/touch"),
            (Control::SecondaryTouch, "/input/b/touch"),
        ],
        extra: &[],
        proximity: &[],
        needs: Needs::Nothing,
    },
    // Meta Quest (Touch): X and Y on the left hand, A and B on the right, the menu button left;
    // every button and the stick, the trigger and the thumb rest sense a touch, and with
    // `XR_FB_touch_controller_proximity` a finger near the trigger and the thumb near the top.
    Profile {
        path: "/interaction_profiles/oculus/touch_controller",
        bindings: &[
            POSES[0],
            POSES[1],
            POSES[2],
            (Control::Trigger, "/input/trigger/value"),
            (Control::Squeeze, "/input/squeeze/value"),
            (Control::Stick, "/input/thumbstick"),
            (Control::StickClick, "/input/thumbstick/click"),
            (Control::TriggerTouch, "/input/trigger/touch"),
            (Control::StickTouch, "/input/thumbstick/touch"),
            (Control::ThumbrestTouch, "/input/thumbrest/touch"),
        ],
        extra: &TOUCH_FACE,
        proximity: &[(Control::TriggerNear, "/input/trigger/proximity_fb"), (Control::ThumbNear, "/input/thumb_fb/proximity_fb")],
        needs: Needs::Nothing,
    },
    // Meta Quest 3 (Touch Plus, `XR_META_touch_controller_plus`): the Touch controller's inputs,
    // and the trigger's force past its travel, the finger's curl and slide on it, a finger near
    // it and the thumb near the top.
    Profile {
        path: TOUCH_PLUS_PROFILE,
        bindings: &[
            POSES[0],
            POSES[1],
            POSES[2],
            (Control::Trigger, "/input/trigger/value"),
            (Control::Squeeze, "/input/squeeze/value"),
            (Control::Stick, "/input/thumbstick"),
            (Control::StickClick, "/input/thumbstick/click"),
            (Control::TriggerTouch, "/input/trigger/touch"),
            (Control::StickTouch, "/input/thumbstick/touch"),
            (Control::ThumbrestTouch, "/input/thumbrest/touch"),
            (Control::TriggerForce, "/input/trigger/force"),
            (Control::TriggerCurl, "/input/trigger/curl_meta"),
            (Control::TriggerSlide, "/input/trigger/slide_meta"),
            (Control::TriggerNear, "/input/trigger/proximity_meta"),
            (Control::ThumbNear, "/input/thumb_meta/proximity_meta"),
        ],
        extra: &TOUCH_FACE,
        proximity: &[],
        needs: Needs::TouchPlus,
    },
    // Windows Mixed Reality.
    Profile {
        path: "/interaction_profiles/microsoft/motion_controller",
        bindings: &[
            POSES[0],
            POSES[1],
            POSES[2],
            (Control::Trigger, "/input/trigger/value"),
            (Control::Squeeze, "/input/squeeze/click"),
            (Control::Stick, "/input/thumbstick"),
            (Control::StickClick, "/input/thumbstick/click"),
            (Control::Menu, "/input/menu/click"),
        ],
        extra: &[],
        proximity: &[],
        needs: Needs::Nothing,
    },
    // HTC Vive wands: the touchpad stands in for the stick.
    Profile {
        path: "/interaction_profiles/htc/vive_controller",
        bindings: &[
            POSES[0],
            POSES[1],
            POSES[2],
            (Control::Trigger, "/input/trigger/value"),
            (Control::Squeeze, "/input/squeeze/click"),
            (Control::Stick, "/input/trackpad"),
            (Control::StickClick, "/input/trackpad/click"),
            (Control::Menu, "/input/menu/click"),
        ],
        extra: &[],
        proximity: &[],
        needs: Needs::Nothing,
    },
    // Any controller: the select button and the menu button.
    Profile {
        path: "/interaction_profiles/khr/simple_controller",
        bindings: &[POSES[0], POSES[1], POSES[2], (Control::Trigger, "/input/select/click"), (Control::Menu, "/input/menu/click")],
        extra: &[],
        proximity: &[],
        needs: Needs::Nothing,
    },
    // Tracked hands (`XR_EXT_hand_interaction`, where the runtime has it): a pinch is the
    // trigger, a closed hand the grip. Hands do not vibrate.
    Profile {
        path: HAND_PROFILE,
        bindings: &[POSES[0], POSES[1], (Control::Trigger, "/input/pinch_ext/value"), (Control::Squeeze, "/input/grasp_ext/value")],
        extra: &[],
        proximity: &[],
        needs: Needs::HandInteraction,
    },
];

/// A trigger or grip counts as held from this far down (0 to 1)...
pub const PRESS: f32 = 0.6;

/// ...and as let go once back above this, so a value near one threshold does not flicker.
pub const RELEASE: f32 = 0.4;

/// One hand's controller as a frame reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandInput {
    /// Where the hand holds the controller; `None` while it is not tracked.
    pub grip: Option<Pose>,
    /// Where the controller points (down its −Z); `None` while it is not tracked.
    pub aim: Option<Pose>,
    /// The trigger, 0 to 1.
    pub trigger: f32,
    /// The grip button, 0 to 1.
    pub squeeze: f32,
    /// The stick, x right and y up, each −1 to 1.
    pub stick: [f32; 2],
    /// The controller has a stick (or a touchpad standing in for one) bound to the stick action.
    pub has_stick: bool,
    /// The stick (touchpad) pressed in.
    pub stick_click: bool,
    /// The lower face button (A, X) pressed.
    pub primary: bool,
    /// The upper face button (B, Y) pressed.
    pub secondary: bool,
    /// The menu button pressed.
    pub menu: bool,
    /// What the controller offers and senses beside: its touch and nearness sensors and the
    /// trigger's force, curl and slide. Only shown (the Controller inputs window, `vr.state`):
    /// nothing a button does reads them.
    pub sensors: Sensors,
}

impl HandInput {
    /// A hand with no controller: nothing tracked, nothing held.
    pub const NONE: HandInput = HandInput {
        grip: None,
        aim: None,
        trigger: 0.0,
        squeeze: 0.0,
        stick: [0.0; 2],
        has_stick: false,
        stick_click: false,
        primary: false,
        secondary: false,
        menu: false,
        sensors: Sensors::NONE,
    };

    /// A hand from what the runtime reported, with every number kept to its range: a value that
    /// is not a finite number counts as not pressed, and a pose that is not one as not tracked.
    pub fn new(grip: Option<Pose>, aim: Option<Pose>, trigger: f32, squeeze: f32, stick: [f32; 2]) -> HandInput {
        let amount = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let axis = |v: f32| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 };
        let pose = |p: Option<Pose>| p.filter(|p| p.axes().is_some());
        HandInput { grip: pose(grip), aim: pose(aim), trigger: amount(trigger), squeeze: amount(squeeze), stick: stick.map(axis), ..HandInput::NONE }
    }
}

/// What one hand's controller offers and senses beyond what its buttons do ([`HandInput::sensors`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sensors {
    /// The controls the runtime binds an input to on this hand now ([`Control::bit`]): a control
    /// without one is not offered (the controller has no such input, or the runtime did not take
    /// the binding).
    pub offered: u32,
    /// The touch and nearness sensors ([`Control::TOUCHES`]) that are on ([`Control::bit`]).
    pub on: u32,
    /// How hard the trigger is pressed past its travel, 0 to 1.
    pub trigger_force: f32,
    /// How curled the finger on the trigger is, 0 (pointing) to 1 (flat on it).
    pub trigger_curl: f32,
    /// How far the finger has slid along the trigger, 0 (flat on it) to 1 (drawn back).
    pub trigger_slide: f32,
}

impl Sensors {
    /// Nothing offered, nothing sensed.
    pub const NONE: Sensors = Sensors { offered: 0, on: 0, trigger_force: 0.0, trigger_curl: 0.0, trigger_slide: 0.0 };

    /// The sensors from what the runtime reported: `offered` and `on` as [`Control::bit`] has
    /// them (`on` kept to the touch sensors offered), and the trigger's force, curl and slide
    /// ([`Control::AMOUNTS`]'s order) kept to 0 to 1 (a value that is not a number reads 0).
    pub fn new(offered: u32, on: u32, amounts: [f32; 3]) -> Sensors {
        let touches = Control::TOUCHES.iter().fold(0, |bits, c| bits | c.bit());
        let [trigger_force, trigger_curl, trigger_slide] = amounts.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 });
        Sensors { offered, on: on & offered & touches, trigger_force, trigger_curl, trigger_slide }
    }

    /// Whether the runtime binds `control` on this hand.
    pub fn offers(&self, control: Control) -> bool {
        self.offered & control.bit() != 0
    }

    /// Whether the touch or nearness sensor `control` is on.
    pub fn is_on(&self, control: Control) -> bool {
        self.on & control.bit() != 0
    }

    /// The amount `control` reads ([`Control::AMOUNTS`]); `None` for another control.
    pub fn amount(&self, control: Control) -> Option<f32> {
        match control {
            Control::TriggerForce => Some(self.trigger_force),
            Control::TriggerCurl => Some(self.trigger_curl),
            Control::TriggerSlide => Some(self.trigger_slide),
            _ => None,
        }
    }
}

/// A button read as held or let go, with the gap between [`PRESS`] and [`RELEASE`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Button {
    /// Held now.
    pub down: bool,
    /// Pressed this frame.
    pub pressed: bool,
    /// Let go this frame.
    pub released: bool,
}

impl Button {
    /// The button this frame, from how far down it is now and whether it was held last frame.
    pub fn next(self, value: f32) -> Button {
        let down = if self.down { value > RELEASE } else { value >= PRESS };
        Button { down, pressed: down && !self.down, released: !down && self.down }
    }
}

/// A short vibration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulse {
    /// How strong, 0 to 1.
    pub amplitude: f32,
    /// How long (seconds).
    pub seconds: f32,
}

impl Pulse {
    /// The longest pulse sent: a vibration the app forgets to stop must not run on.
    pub const LONGEST: f32 = 0.5;

    /// A tick: a step, a snap.
    pub const TICK: Pulse = Pulse { amplitude: 0.3, seconds: 0.01 };

    /// Something taken hold of.
    pub const GRAB: Pulse = Pulse { amplitude: 0.5, seconds: 0.03 };

    /// The pulse as sent: strength 0 to 1, length 0 to [`Pulse::LONGEST`], and `None` for one
    /// that would not be felt (or has numbers that are not).
    pub fn bounded(self) -> Option<Pulse> {
        let amplitude = if self.amplitude.is_finite() { self.amplitude.clamp(0.0, 1.0) } else { 0.0 };
        let seconds = if self.seconds.is_finite() { self.seconds.clamp(0.0, Pulse::LONGEST) } else { 0.0 };
        (amplitude > 0.0 && seconds > 0.0).then_some(Pulse { amplitude, seconds })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Every profile binds the poses and the vibration (the session needs them on any
    /// controller), names each control at most once, and uses paths the runtime can take: an
    /// output only for the vibration, inputs for the rest.
    #[test]
    fn every_profile_has_the_poses_and_well_formed_paths() {
        let mut seen = HashSet::new();
        for profile in PROFILES {
            assert!(profile.path.starts_with("/interaction_profiles/"), "{}", profile.path);
            assert!(seen.insert(profile.path), "{} twice", profile.path);
            let controls: Vec<Control> = profile.bindings.iter().map(|(c, _)| *c).collect();
            // Hands do not vibrate.
            let haptic = (profile.path != HAND_PROFILE).then_some(Control::Haptic);
            for needed in [Control::Grip, Control::Aim, Control::Trigger].into_iter().chain(haptic) {
                assert!(controls.contains(&needed), "{} has no {needed:?}", profile.path);
            }
            for (control, path) in profile.extra {
                assert!(!control.is_output(), "{path}");
                assert!(path.starts_with("/user/hand/left/input/") || path.starts_with("/user/hand/right/input/"), "{path}");
            }
            let unique: HashSet<Control> = controls.iter().chain(profile.proximity.iter().map(|(c, _)| c)).copied().collect();
            assert_eq!(unique.len(), controls.len() + profile.proximity.len(), "{} binds a control twice", profile.path);
            for (control, _) in profile.proximity {
                assert!(control.is_sensor(), "{}: {control:?} needs an extension, so it is only shown", profile.path);
            }
            for (control, path) in profile.bindings.iter().chain(profile.proximity) {
                let prefix = if control.is_output() { "/output/" } else { "/input/" };
                assert!(path.starts_with(prefix), "{}: {control:?} at {path}", profile.path);
                assert!(path.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '/' || c == '_'), "{path}");
                assert!(!path.ends_with('/') && !path.contains("//"), "{path}");
            }
        }
    }

    /// Action names are what OpenXR takes (lower case, digits, `_`, `-`, `.`) and unique; every
    /// action has a label.
    #[test]
    fn action_names_are_valid_and_unique() {
        let names: HashSet<&str> = Control::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(names.len(), Control::ALL.len());
        for control in Control::ALL {
            assert!(control.name().chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-.".contains(c)));
            assert!(!control.label().is_empty());
        }
    }

    /// Both hands, their order and their paths.
    #[test]
    fn hands_have_an_order_and_paths() {
        assert_eq!(Hand::BOTH.map(Hand::index), [0, 1]);
        assert_eq!(Hand::Left.other(), Hand::Right);
        assert_eq!(Hand::Right.other(), Hand::Left);
        assert_eq!(Hand::Left.path(), "/user/hand/left");
        assert_eq!(Hand::Right.path(), "/user/hand/right");
    }

    /// What a runtime reports is kept to its range: numbers that are not finite read as not
    /// pressed, values past the ends are clamped, and a pose with no rotation is not tracked.
    #[test]
    fn hand_input_refuses_numbers_out_of_range() {
        let pose = Pose { position: [0.1, 1.2, -0.3], orientation: [0.0, 0.0, 0.0, 1.0] };
        let broken = Pose { position: [0.0; 3], orientation: [0.0; 4] };
        let far = Pose { position: [f64::NAN, 0.0, 0.0], orientation: [0.0, 0.0, 0.0, 1.0] };
        let hand = HandInput::new(Some(pose), Some(broken), f32::NAN, 7.0, [f32::INFINITY, -3.0]);
        assert_eq!(hand.grip, Some(pose));
        assert_eq!(hand.aim, None);
        assert_eq!(hand.trigger, 0.0);
        assert_eq!(hand.squeeze, 1.0);
        assert_eq!(hand.stick, [0.0, -1.0]);
        assert_eq!(HandInput::new(Some(far), None, -1.0, 0.5, [0.25, 0.5]), HandInput { squeeze: 0.5, stick: [0.25, 0.5], ..HandInput::NONE });
    }

    /// A button is held from [`PRESS`] and let go below [`RELEASE`], and says on which frame
    /// either happened; a value in between keeps what it was.
    #[test]
    fn a_button_has_a_gap_between_press_and_release() {
        let mut button = Button::default();
        let mut events = Vec::new();
        for value in [0.0, 0.5, PRESS, 0.5, 0.45, RELEASE, 0.5, 0.0, 1.0] {
            button = button.next(value);
            events.push((button.down, button.pressed, button.released));
        }
        assert_eq!(
            events,
            [
                (false, false, false),
                (false, false, false),
                (true, true, false),
                (true, false, false),
                (true, false, false),
                (false, false, true),
                (false, false, false),
                (false, false, false),
                (true, true, false),
            ]
        );
        assert!(!Button::default().next(f32::NAN).down);
    }

    /// A pulse is kept short and within strength; one that would not be felt is not sent.
    #[test]
    fn a_pulse_is_bounded() {
        assert_eq!(Pulse::TICK.bounded(), Some(Pulse::TICK));
        assert_eq!(Pulse { amplitude: 3.0, seconds: 60.0 }.bounded(), Some(Pulse { amplitude: 1.0, seconds: Pulse::LONGEST }));
        assert_eq!(Pulse { amplitude: 0.0, seconds: 0.1 }.bounded(), None);
        assert_eq!(Pulse { amplitude: 0.5, seconds: -1.0 }.bounded(), None);
        assert_eq!(Pulse { amplitude: f32::NAN, seconds: 0.1 }.bounded(), None);
        assert_eq!(Pulse { amplitude: 0.5, seconds: f32::INFINITY }.bounded(), None);
    }

    /// The profile at `path`.
    fn profile(path: &str) -> &'static Profile {
        PROFILES.iter().find(|p| p.path == path).unwrap()
    }

    /// Every path a profile suggests is under one hand's user path, and no hand has one control
    /// bound twice; the shared bindings come once for each hand, then the one-hand ones.
    #[test]
    fn each_profile_binds_each_control_once_per_hand() {
        for p in PROFILES {
            let paths: Vec<(Control, String)> = p.paths(Offered::ALL).collect();
            assert_eq!(paths.len(), 2 * p.bindings.len() + 2 * p.proximity.len() + p.extra.len(), "{}", p.path);
            let mut seen = HashSet::new();
            for (control, path) in &paths {
                let hand = Hand::BOTH.into_iter().find(|h| path.starts_with(&format!("{}/", h.path())));
                let hand = hand.unwrap_or_else(|| panic!("{}: {path} is under no hand", p.path));
                assert!(seen.insert((hand, *control)), "{}: {control:?} twice on {hand:?}", p.path);
            }
            let first = p.bindings.first().map(|(c, input)| (*c, format!("/user/hand/left{input}")));
            assert_eq!(paths.first().cloned(), first, "{}: left first", p.path);
        }
    }

    /// The face buttons: on an Index controller A and B on both hands; on a Touch controller X
    /// and Y on the left, A and B on the right, and the menu button only on the left.
    #[test]
    fn face_buttons_are_bound_by_their_names_on_each_hand() {
        let index: Vec<(Control, String)> = profile("/interaction_profiles/valve/index_controller").paths(Offered::NONE).collect();
        for hand in ["left", "right"] {
            assert!(index.contains(&(Control::Primary, format!("/user/hand/{hand}/input/a/click"))));
            assert!(index.contains(&(Control::Secondary, format!("/user/hand/{hand}/input/b/click"))));
            assert!(index.contains(&(Control::Trigger, format!("/user/hand/{hand}/input/trigger/value"))));
        }
        let touch: Vec<(Control, String)> = profile("/interaction_profiles/oculus/touch_controller").paths(Offered::NONE).collect();
        let on = |control: Control| touch.iter().filter(|(c, _)| *c == control).map(|(_, p)| p.as_str()).collect::<Vec<_>>();
        assert_eq!(on(Control::Primary), ["/user/hand/left/input/x/click", "/user/hand/right/input/a/click"]);
        assert_eq!(on(Control::Secondary), ["/user/hand/left/input/y/click", "/user/hand/right/input/b/click"]);
        assert_eq!(on(Control::Menu), ["/user/hand/left/input/menu/click"]);
        let simple: Vec<Control> = profile("/interaction_profiles/khr/simple_controller").paths(Offered::ALL).map(|(c, _)| c).collect();
        assert!(!simple.contains(&Control::Squeeze) && !simple.contains(&Control::Stick), "one button: no grip, no stick");
    }

    /// Every control the session makes an action for is bound by some profile, so none is left
    /// without a suggestion; only the vibration is an output.
    #[test]
    fn every_control_is_bound_somewhere() {
        for control in Control::ALL {
            assert!(PROFILES.iter().any(|p| p.paths(Offered::ALL).any(|(c, _)| c == control)), "{control:?} is bound nowhere");
            assert_eq!(control.is_output(), control == Control::Haptic);
        }
    }

    /// Tracked hands are suggested only where the runtime has their extension, the Touch Plus
    /// controller only where it has its own; every other controller always.
    #[test]
    fn tracked_hands_are_suggested_only_with_the_extension() {
        let hands = Offered { hands_tracked: true, ..Offered::NONE };
        let plus = Offered { touch_plus: true, ..Offered::NONE };
        assert!(!profile(HAND_PROFILE).suggested(Offered::NONE) && !profile(HAND_PROFILE).suggested(plus));
        assert!(profile(HAND_PROFILE).suggested(hands));
        assert!(!profile(TOUCH_PLUS_PROFILE).suggested(Offered::NONE) && !profile(TOUCH_PLUS_PROFILE).suggested(hands));
        assert!(profile(TOUCH_PLUS_PROFILE).suggested(plus));
        assert_eq!(PROFILES.iter().filter(|p| p.suggested(Offered::NONE)).count(), PROFILES.len() - 2);
        assert!(PROFILES.iter().all(|p| p.suggested(Offered::ALL)));
    }

    /// The paths of `p` with the extensions `offered`, as text.
    fn texts(p: &Profile, offered: Offered) -> Vec<(Control, String)> {
        p.paths(offered).collect()
    }

    /// On Meta's Touch controller every button, the stick, the trigger and the thumb rest sense a
    /// touch: X and Y touched on the left hand, A and B on the right, the rest on both. A finger
    /// near the trigger and the thumb near the top are bound only with
    /// `XR_FB_touch_controller_proximity`, at its `_fb` paths.
    #[test]
    fn touch_sensors_are_bound_on_each_hand_of_a_touch_controller() {
        let touch = profile("/interaction_profiles/oculus/touch_controller");
        let paths = texts(touch, Offered::NONE);
        let on =
            |paths: &[(Control, String)], control: Control| paths.iter().filter(|(c, _)| *c == control).map(|(_, p)| p.clone()).collect::<Vec<_>>();
        assert_eq!(on(&paths, Control::PrimaryTouch), ["/user/hand/left/input/x/touch", "/user/hand/right/input/a/touch"]);
        assert_eq!(on(&paths, Control::SecondaryTouch), ["/user/hand/left/input/y/touch", "/user/hand/right/input/b/touch"]);
        for (control, input) in
            [(Control::StickTouch, "thumbstick/touch"), (Control::TriggerTouch, "trigger/touch"), (Control::ThumbrestTouch, "thumbrest/touch")]
        {
            assert_eq!(on(&paths, control), [format!("/user/hand/left/input/{input}"), format!("/user/hand/right/input/{input}")]);
        }
        assert!(on(&paths, Control::TriggerNear).is_empty() && on(&paths, Control::ThumbNear).is_empty(), "no extension: no nearness");
        let near = texts(touch, Offered { touch_proximity: true, ..Offered::NONE });
        assert_eq!(on(&near, Control::TriggerNear), ["/user/hand/left/input/trigger/proximity_fb", "/user/hand/right/input/trigger/proximity_fb"]);
        assert_eq!(on(&near, Control::ThumbNear), ["/user/hand/left/input/thumb_fb/proximity_fb", "/user/hand/right/input/thumb_fb/proximity_fb"]);
        assert!(on(&near, Control::TriggerForce).is_empty(), "the force is the Touch Plus controller's");
    }

    /// The Touch Plus controller's profile has the Touch controller's buttons and touches (the
    /// same face buttons on each hand), and the trigger's force, curl, slide and nearness and the
    /// thumb's nearness on both hands, at the extension's own paths.
    #[test]
    fn the_touch_plus_profile_binds_the_triggers_sensors_on_both_hands() {
        let plus = profile(TOUCH_PLUS_PROFILE);
        assert_eq!(plus.needs, Needs::TouchPlus);
        let paths = texts(plus, Offered::ALL);
        for (control, input) in [
            (Control::TriggerForce, "trigger/force"),
            (Control::TriggerCurl, "trigger/curl_meta"),
            (Control::TriggerSlide, "trigger/slide_meta"),
            (Control::TriggerNear, "trigger/proximity_meta"),
            (Control::ThumbNear, "thumb_meta/proximity_meta"),
            (Control::TriggerTouch, "trigger/touch"),
            (Control::Trigger, "trigger/value"),
        ] {
            for hand in Hand::BOTH {
                assert!(paths.contains(&(control, format!("{}/input/{input}", hand.path()))), "{control:?} on {hand:?}");
            }
        }
        let touch: HashSet<(Control, String)> = texts(profile("/interaction_profiles/oculus/touch_controller"), Offered::NONE).into_iter().collect();
        let mine: HashSet<(Control, String)> = paths.into_iter().collect();
        assert!(touch.is_subset(&mine), "everything the Touch controller has: {:?}", touch.difference(&mine).collect::<Vec<_>>());
        assert!(mine.iter().all(|(_, p)| !p.contains("proximity_fb")), "Meta's own nearness paths, not the FB extension's");
    }

    /// Asked again without the sensors, a profile suggests what it suggested before they were
    /// added: the poses, the vibration, the buttons, the trigger, the grip and the stick.
    #[test]
    fn a_profile_without_its_sensors_is_what_it_was() {
        for p in PROFILES {
            let basic: Vec<(Control, String)> = p.basic_paths(Offered::ALL).collect();
            assert!(basic.iter().all(|(c, _)| !c.is_sensor()), "{}", p.path);
            let all = texts(p, Offered::ALL);
            assert_eq!(basic.len() + all.iter().filter(|(c, _)| c.is_sensor()).count(), all.len(), "{}", p.path);
        }
        let touch: Vec<Control> = profile("/interaction_profiles/oculus/touch_controller").basic_paths(Offered::ALL).map(|(c, _)| c).collect();
        assert_eq!(touch.len(), 2 * 7 + 5, "the poses, vibration, trigger, grip, stick, its click on each hand; four face buttons and menu");
        let sensors: HashSet<Control> = Control::TOUCHES.into_iter().chain(Control::AMOUNTS).collect();
        assert_eq!(sensors.len(), 10);
        assert!(Control::ALL.iter().all(|c| c.is_sensor() == sensors.contains(c)));
    }

    /// Each control has a bit of its own; the sensors keep their numbers to 0 to 1, and a touch
    /// sensor is on only where it is offered.
    #[test]
    fn sensors_keep_their_numbers_and_bits() {
        let bits: HashSet<u32> = Control::ALL.iter().map(|c| c.bit()).collect();
        assert_eq!(bits.len(), Control::ALL.len());
        assert!(bits.iter().all(|b| b.count_ones() == 1));
        let offered = Control::TriggerTouch.bit() | Control::StickTouch.bit() | Control::TriggerCurl.bit();
        let on = Control::TriggerTouch.bit() | Control::ThumbNear.bit() | Control::Trigger.bit();
        let s = Sensors::new(offered, on, [f32::NAN, 2.0, -1.0]);
        assert!(s.offers(Control::TriggerTouch) && s.offers(Control::TriggerCurl) && !s.offers(Control::ThumbNear));
        assert!(s.is_on(Control::TriggerTouch), "touched");
        assert!(!s.is_on(Control::ThumbNear), "not offered: never on");
        assert!(!s.is_on(Control::Trigger), "not a touch sensor");
        assert!(!s.is_on(Control::StickTouch));
        assert_eq!([Control::TriggerForce, Control::TriggerCurl, Control::TriggerSlide].map(|c| s.amount(c)), [Some(0.0), Some(1.0), Some(0.0)]);
        assert_eq!(s.amount(Control::Trigger), None);
        assert_eq!(HandInput::NONE.sensors, Sensors::NONE);
        assert_eq!(Sensors::default(), Sensors::NONE);
    }

    /// A hand read from the runtime's numbers has no buttons pressed and no stick until the
    /// session says so; one with nothing reported is [`HandInput::NONE`].
    #[test]
    fn a_new_hand_has_no_buttons_until_the_session_reads_them() {
        assert_eq!(HandInput::new(None, None, 0.0, 0.0, [0.0; 2]), HandInput::NONE);
        let hand = HandInput::new(None, None, 1.0, 1.0, [1.0, -1.0]);
        assert!(!hand.has_stick && !hand.stick_click && !hand.primary && !hand.secondary && !hand.menu);
        assert_eq!((hand.trigger, hand.squeeze, hand.stick), (1.0, 1.0, [1.0, -1.0]));
    }

    /// A held button that reads no number is let go, never stuck down; one that reads endlessly
    /// far down is pressed, endlessly far up is not.
    #[test]
    fn a_button_reading_no_number_is_let_go() {
        let held = Button::default().next(1.0);
        assert!(held.down && held.pressed);
        let nan = held.next(f32::NAN);
        assert!(!nan.down && nan.released);
        assert!(Button::default().next(f32::INFINITY).pressed);
        assert!(!Button::default().next(f32::NEG_INFINITY).down);
        assert!(!held.next(f32::NEG_INFINITY).down);
        // Held across frames: pressed and released only on the frame they happen.
        let still = held.next(0.9);
        assert!(still.down && !still.pressed && !still.released);
    }
}
