//! The OpenXR session: the runtime and headset it runs on, the Vulkan device it shares with the
//! window, the pictures the runtime shows, the controllers, and one frame at a time.
//!
//! A frame goes: [`Session::poll`] (what the runtime wants), [`Session::begin_frame`] (waits for
//! the headset's next frame and says where the eyes will be), [`Session::hands`] (the
//! controllers then), [`Session::eye_picture`] (the pictures to draw into; the caller draws and
//! submits), then [`Session::end_frame`] (hands them in). Every step is a `Result`: a session that fails leaves
//! the desktop app as it was.

mod controls;
mod interop;

use openxr as xr;

use crate::input::{Hand, HandInput, Offered, Pulse};
use crate::plan::{self, ColorFormat, Lifecycle, State, Step};
use crate::view::{Eye, Fov, Pose};

/// Why there is no VR view.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The OpenXR loader library is not beside the program or on the system: ours to ship.
    #[error("the OpenXR loader was not found ({0})")]
    NoLoader(String),
    /// The loader is there, but no VR software is registered or running.
    #[error("no VR software is running ({0})")]
    NoRuntime(String),
    /// The VR software runs, but has no headset.
    #[error("the VR software found no headset ({0})")]
    NoHeadset(String),
    /// The VR software cannot share pictures with a Vulkan app.
    #[error("this VR software does not support Vulkan (XR_KHR_vulkan_enable2)")]
    NoVulkan,
    /// Vulkan, or the graphics card the headset is on, cannot do what the view needs.
    #[error("{0}")]
    Vulkan(String),
    /// The runtime offers no picture format the view can be drawn in.
    #[error("the VR software offers no sRGB picture format (it offers {0:?})")]
    NoFormat(Vec<i64>),
    /// The runtime describes a headset this view cannot draw for.
    #[error("{0}")]
    Unsupported(String),
    /// The runtime refused a call.
    #[error("{what}: {code}")]
    Xr { what: &'static str, code: String },
}

impl Error {
    /// The runtime refused `what` with `code`. The VR software gone (it was closed or crashed)
    /// or the headset gone is said as such, not in OpenXR's words.
    fn xr(what: &'static str, code: xr::sys::Result) -> Error {
        match code {
            xr::sys::Result::ERROR_INSTANCE_LOST => Error::NoRuntime(format!("{what}: {code:?}")),
            xr::sys::Result::ERROR_SESSION_LOST => Error::NoHeadset(format!("{what}: {code:?}")),
            _ => Error::Xr { what, code: code.to_string() },
        }
    }
}

/// The wgpu device the runtime's Vulkan device became: the window draws with it too.
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// A VR runtime with a headset, before any graphics.
pub struct Runtime {
    instance: xr::Instance,
    system: xr::SystemId,
    /// The runtime's name and version, for the log.
    pub name: String,
    /// The headset's name, for the log.
    pub headset: String,
    /// The runtime knows where the floor is under the user (`XR_EXT_local_floor`).
    local_floor: bool,
}

/// The extensions asked for: `required`, and each extra the runtime lists in `available`. The
/// floor (`XR_EXT_local_floor`; the play area stands in otherwise), tracked hands as controllers
/// (a pinch selects, a closed hand grabs), and the models of the controllers actually held, which
/// take both `XR_EXT_render_model` and `XR_EXT_interaction_render_model`. Their ids are
/// `XR_EXT_uuid`'s type, asked for where the runtime lists it but never required for them: a
/// runtime that wants it and does not list it refuses the extras, and VR starts without them.
/// Where the runtime has no `XR_EXT_render_model`, Meta's own models (`XR_FB_render_model`,
/// which do not move their parts). The headset's clocks (`XR_EXT_performance_settings`): a
/// standalone headset keeps them low until it is asked for more. And Meta's passthrough
/// (`XR_FB_passthrough`), the real room where the runtime offers no alpha-blended view (a Quest).
/// And Meta's display rates (`XR_FB_display_refresh_rate`): which the headset offers, and asking
/// for one. And the controllers' sensors, only shown (the Controller inputs window): the Touch
/// Plus controller's own profile (`XR_META_touch_controller_plus`: the trigger's force, curl,
/// slide and nearness, the thumb's nearness), and the Touch controller's nearness sensors
/// (`XR_FB_touch_controller_proximity`) for a runtime that binds the Touch profile.
fn optional_extensions(available: &xr::ExtensionSet, required: &xr::ExtensionSet) -> xr::ExtensionSet {
    let mut enabled = required.clone();
    enabled.ext_local_floor = available.ext_local_floor;
    enabled.ext_hand_interaction = available.ext_hand_interaction;
    enabled.meta_touch_controller_plus = available.meta_touch_controller_plus;
    enabled.fb_touch_controller_proximity = available.fb_touch_controller_proximity;
    enabled.ext_performance_settings = available.ext_performance_settings;
    enabled.fb_passthrough = available.fb_passthrough;
    enabled.fb_display_refresh_rate = available.fb_display_refresh_rate;
    enabled.ext_render_model = available.ext_render_model && available.ext_interaction_render_model;
    enabled.ext_interaction_render_model = enabled.ext_render_model;
    enabled.ext_uuid = enabled.ext_render_model && available.ext_uuid;
    enabled.fb_render_model = available.fb_render_model && !enabled.ext_render_model;
    enabled
}

/// What to ask for when the runtime refuses `enabled`, in order: the same without the controller
/// models (the extensions most likely to need another the runtime does not list), then without
/// Meta's passthrough too, then `required` alone. A step that asks for nothing less than the one
/// before is left out.
fn fallbacks(enabled: &xr::ExtensionSet, required: &xr::ExtensionSet) -> Vec<xr::ExtensionSet> {
    let mut steps = Vec::new();
    if enabled.ext_render_model || enabled.ext_interaction_render_model || enabled.ext_uuid || enabled.fb_render_model {
        let mut without_models = enabled.clone();
        without_models.ext_render_model = false;
        without_models.ext_interaction_render_model = false;
        without_models.ext_uuid = required.ext_uuid;
        without_models.fb_render_model = required.fb_render_model;
        steps.push(without_models);
    }
    let last = steps.last().unwrap_or(enabled);
    if last.fb_passthrough && !required.fb_passthrough {
        let mut without_room = last.clone();
        without_room.fb_passthrough = false;
        steps.push(without_room);
    }
    let last = steps.last().unwrap_or(enabled);
    let more = |a: bool, b: bool| a && !b;
    if more(last.ext_local_floor, required.ext_local_floor)
        || more(last.ext_hand_interaction, required.ext_hand_interaction)
        || more(last.ext_performance_settings, required.ext_performance_settings)
        || more(last.fb_display_refresh_rate, required.fb_display_refresh_rate)
        || more(last.meta_touch_controller_plus, required.meta_touch_controller_plus)
        || more(last.fb_touch_controller_proximity, required.fb_touch_controller_proximity)
    {
        steps.push(required.clone());
    }
    steps
}

impl Runtime {
    /// Find the VR software and its headset. Each way this can fail is its own [`Error`], so the
    /// app can say what to start or plug in.
    pub fn connect() -> Result<Runtime, Error> {
        let entry = interop::load_entry()?;
        let available = entry.enumerate_extensions().map_err(|e| Error::NoRuntime(e.to_string()))?;
        if !available.khr_vulkan_enable2 {
            return Err(Error::NoVulkan);
        }
        let mut required = xr::ExtensionSet::default();
        required.khr_vulkan_enable2 = true;
        // On Android the runtime is told the app's activity, whose life the session follows.
        #[cfg(target_os = "android")]
        {
            required.khr_android_create_instance = true;
        }
        let mut enabled = optional_extensions(&available, &required);
        log::info!(
            "VR: controller models offered: XR_EXT_render_model {}, XR_EXT_interaction_render_model {}, XR_EXT_uuid {}, XR_FB_render_model {}; clocks: XR_EXT_performance_settings {}; the real room: XR_FB_passthrough {}; display rates: XR_FB_display_refresh_rate {}; controller sensors: XR_META_touch_controller_plus {}, XR_FB_touch_controller_proximity {}",
            available.ext_render_model,
            available.ext_interaction_render_model,
            available.ext_uuid,
            available.fb_render_model,
            available.ext_performance_settings,
            available.fb_passthrough,
            available.fb_display_refresh_rate,
            available.meta_touch_controller_plus,
            available.fb_touch_controller_proximity
        );
        let app = xr::ApplicationInfo {
            application_name: "SolidCraft",
            application_version: 1,
            engine_name: "SolidCraft",
            engine_version: 1,
            api_version: xr::Version::new(1, 0, 0),
        };
        // The extras are never worth not starting for: a runtime that refuses them (one needs
        // another the runtime does not say) gets asked without the controller models, then for
        // the required ones alone, so the floor and tracked hands stay where only the models fail.
        let mut steps = fallbacks(&enabled, &required).into_iter();
        let instance = loop {
            match entry.create_instance(&app, &enabled, &[], &interop::platform()?) {
                Ok(instance) => break instance,
                Err(e) => match steps.next() {
                    Some(next) => {
                        log::warn!("VR: the VR software refused the optional extensions ({e}); asking for fewer");
                        enabled = next;
                    }
                    None => return Err(Error::NoRuntime(e.to_string())),
                },
            }
        };
        let name = instance.properties().map(|p| format!("{} {}", p.runtime_name, p.runtime_version)).unwrap_or_default();
        let system = instance.system(xr::FormFactor::HEAD_MOUNTED_DISPLAY).map_err(|e| Error::NoHeadset(e.to_string()))?;
        let headset = instance.system_properties(system).map(|p| p.system_name).unwrap_or_default();
        Ok(Runtime { instance, system, name, headset, local_floor: enabled.ext_local_floor })
    }

    /// Open the graphics device and the session on it. `describe` gives the features and limits
    /// the window's device is opened with, for the adapter the headset is on; the window then
    /// draws with the returned [`Gpu`]. Keep the [`Session`] no longer than that device's users.
    pub fn open(self, describe: &dyn Fn(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static>) -> Result<(Session, Gpu), Error> {
        let Runtime { instance, system, local_floor, headset, .. } = self;
        // The render resolution's 100 %: the headset's own panel where it is known (standalone on
        // the headset; through a PC the runtime's recommended size stays the unit, as before).
        let native = if cfg!(target_os = "android") { plan::native_eye(&headset) } else { None };
        let (gpu, raw) = interop::open_graphics(&instance, system, describe)?;
        let (session, waiter, stream) = interop::create_session(&instance, system, raw)?;
        let kind = xr::ViewConfigurationType::PRIMARY_STEREO;
        let views = instance.enumerate_view_configuration_views(system, kind).map_err(|e| Error::xr("reading the headset's views", e))?;
        let [left, right] = views.as_slice() else {
            return Err(Error::Unsupported(format!("the headset has {} views, not two eyes", views.len())));
        };
        let max_side = gpu.device.limits().max_texture_dimension_2d;
        let size_of = |v: &xr::ViewConfigurationView| {
            plan::eye_size(
                [v.recommended_image_rect_width, v.recommended_image_rect_height],
                [v.max_image_rect_width, v.max_image_rect_height],
                max_side,
            )
        };
        let limits = [left, right].map(|v| {
            let recommended = [v.recommended_image_rect_width, v.recommended_image_rect_height];
            EyeLimits { recommended, largest: [v.max_image_rect_width, v.max_image_rect_height], unit: native.unwrap_or(recommended) }
        });
        if let Some([w, h]) = native {
            log::info!("VR: {headset}: the render resolution's 100 % is its panel, {w} × {h} an eye");
        }
        let (Some(left), Some(right)) = (size_of(left), size_of(right)) else {
            return Err(Error::Unsupported("the headset recommends no picture size".into()));
        };
        let offered: Vec<i64> =
            session.enumerate_swapchain_formats().map_err(|e| Error::xr("reading the picture formats", e))?.into_iter().map(i64::from).collect();
        let format = plan::pick_format(&offered).ok_or(Error::NoFormat(offered))?;
        let blends = instance.enumerate_environment_blend_modes(system, kind).unwrap_or_default();
        let blend = blends.first().copied().unwrap_or(xr::EnvironmentBlendMode::OPAQUE);
        // The real room around the model: the alpha-blended view, where the VR software has one,
        // else Meta's passthrough layer.
        let room = RealRoom::of(&blends, instance.exts().fb_passthrough.is_some());
        log::info!("VR: the VR software offers the blend modes {blends:?}; the real room (passthrough): {}", room.describe());
        let space = session
            .create_reference_space(xr::ReferenceSpaceType::LOCAL, xr::Posef::IDENTITY)
            .map_err(|e| Error::xr("creating the room's space", e))?;
        // The floor under the user: the floor below the room's origin where the runtime knows it,
        // else the play area's (on the floor, where one was set up), else none.
        let floor_kinds = [local_floor.then_some(xr::ReferenceSpaceType::LOCAL_FLOOR), Some(xr::ReferenceSpaceType::STAGE)];
        let floor = floor_kinds.into_iter().flatten().find_map(|kind| session.create_reference_space(kind, xr::Posef::IDENTITY).ok());
        let refresh = Refresh::read(&instance, &session);
        let session = Session {
            eyes: None,
            models: Vec::new(),
            fb_models: Vec::new(),
            models_ask: ModelAsk::default(),
            controls: None,
            profiles: [None, None],
            floor,
            space,
            stream,
            waiter,
            session,
            instance,
            events: xr::EventDataBuffer::new(),
            life: Lifecycle::NEW,
            recentre: plan::Recentre::default(),
            recentred: false,
            in_frame: false,
            blend,
            room,
            meta_room: None,
            passthrough: false,
            format,
            limits,
            max_side,
            drawn: [left, right],
            capacity: [left, right],
            refresh,
            period: None,
            device: gpu.device.clone(),
        };
        Ok((session, gpu))
    }
}

/// A set of pictures the runtime shows one of each frame, wrapped for wgpu.
struct Chain {
    /// One view per picture, in the runtime's order. Before `swapchain`: they go first.
    views: Vec<wgpu::TextureView>,
    _textures: Vec<wgpu::Texture>,
    swapchain: xr::Swapchain<xr::Vulkan>,
    size: [u32; 2],
    /// The part of the picture drawn this frame, from its top left corner (at most `size`): what
    /// the runtime is told to show.
    drawn: [u32; 2],
    /// A picture is acquired and waited for: it must be released before the frame ends.
    held: bool,
}

impl Chain {
    /// Pictures of `size` in `format`, or why the runtime or the device made none.
    fn new(session: &xr::Session<xr::Vulkan>, device: &wgpu::Device, format: ColorFormat, size: [u32; 2]) -> Result<Chain, Error> {
        let info = xr::SwapchainCreateInfo {
            create_flags: xr::SwapchainCreateFlags::EMPTY,
            usage_flags: xr::SwapchainUsageFlags::COLOR_ATTACHMENT | xr::SwapchainUsageFlags::SAMPLED,
            format: u32::try_from(format.vulkan()).unwrap_or_default(),
            sample_count: 1,
            width: size[0],
            height: size[1],
            face_count: 1,
            array_size: 1,
            mip_count: 1,
        };
        let swapchain = session.create_swapchain(&info).map_err(|e| Error::xr("creating the pictures", e))?;
        let images = swapchain.enumerate_images().map_err(|e| Error::xr("reading the pictures", e))?;
        let textures: Vec<wgpu::Texture> = images
            .into_iter()
            .map(|image| interop::wrap_image(device, image, texture_format(format), size))
            .collect::<Option<_>>()
            .ok_or_else(|| Error::Vulkan("the session's device is not a Vulkan one".into()))?;
        if textures.is_empty() {
            return Err(Error::Unsupported("the VR software gave no pictures to draw into".into()));
        }
        let views = textures.iter().map(|t| t.create_view(&wgpu::TextureViewDescriptor::default())).collect();
        Ok(Chain { views, _textures: textures, swapchain, size, drawn: size, held: false })
    }

    /// The picture to draw into this frame, `drawn` of it (at most its size): acquired and waited
    /// for, to be released by [`Chain::release`] once the drawing is submitted.
    fn acquire(&mut self, drawn: [u32; 2]) -> Result<Picture, Error> {
        if self.held {
            return Err(Error::Xr { what: "acquiring a picture", code: "the last one was not handed in".into() });
        }
        let index = self.swapchain.acquire_image().map_err(|e| Error::xr("acquiring a picture", e))?;
        // Held from here: an acquired picture must be waited for and released, whatever follows.
        self.held = true;
        self.swapchain.wait_image(xr::Duration::INFINITE).map_err(|e| Error::xr("waiting for a picture", e))?;
        let view = self.views.get(index as usize).cloned().ok_or(Error::Xr { what: "acquiring a picture", code: format!("no picture {index}") })?;
        self.drawn = within(drawn, self.size);
        Ok(Picture { view, size: self.size, drawn: self.drawn })
    }

    /// Hand the acquired picture back, if one is held.
    fn release(&mut self) -> Result<(), Error> {
        if !std::mem::take(&mut self.held) {
            return Ok(());
        }
        self.swapchain.release_image().map_err(|e| Error::xr("handing a picture in", e))
    }
}

/// The renderer's name for a runtime picture format.
fn texture_format(format: ColorFormat) -> wgpu::TextureFormat {
    match format {
        ColorFormat::Bgra8Srgb => wgpu::TextureFormat::Bgra8UnormSrgb,
        ColorFormat::Rgba8Srgb => wgpu::TextureFormat::Rgba8UnormSrgb,
    }
}

/// `size` made no bigger than `most` on either side, and at least one pixel.
fn within(size: [u32; 2], most: [u32; 2]) -> [u32; 2] {
    [size[0].min(most[0]).max(1), size[1].min(most[1]).max(1)]
}

/// A picture to draw into this frame.
pub struct Picture {
    pub view: wgpu::TextureView,
    /// Its size in pixels: what a depth buffer drawn with it must be.
    pub size: [u32; 2],
    /// The part to draw into, from its top left corner (at most `size`): the runtime shows only
    /// that, stretched over the eye's field of view. The viewport and every picture made for the
    /// eye (the model's, its depth) follow it.
    pub drawn: [u32; 2],
}

/// What the runtime says of one eye's picture size: the size it recommends, and the largest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EyeLimits {
    recommended: [u32; 2],
    largest: [u32; 2],
    /// The render resolution's 100 %: the headset's panel where it is known
    /// (`plan::native_eye`), else the recommended size.
    unit: [u32; 2],
}

/// The display's refresh rates (`XR_FB_display_refresh_rate`, where the runtime has it).
#[derive(Clone, Debug, Default, PartialEq)]
struct Refresh {
    /// The rates the headset offers (Hz), as the runtime lists them; empty without the extension.
    offered: Vec<f32>,
    /// The rate it runs at now (Hz), as last read or reported.
    current: Option<f32>,
    /// What was last asked for (0: the headset's own, the start).
    asked: f32,
}

impl Refresh {
    /// The rates offered and the one running, where the extension is on.
    fn read(instance: &xr::Instance, session: &xr::Session<xr::Vulkan>) -> Refresh {
        // The crate's calls take for granted that the extension is on (they panic otherwise).
        if instance.exts().fb_display_refresh_rate.is_none() {
            return Refresh::default();
        }
        let offered: Vec<f32> =
            session.enumerate_display_refresh_rates().unwrap_or_default().into_iter().filter(|r| r.is_finite() && *r > 0.0).collect();
        let current = session.get_display_refresh_rate().ok().filter(|r| r.is_finite() && *r > 0.0);
        log::info!("VR: the display offers {offered:?} Hz, and runs at {current:?} Hz");
        Refresh { offered, current, asked: 0.0 }
    }
}

/// One frame of the headset.
pub struct Frame {
    time: xr::Time,
    views: Vec<xr::View>,
    /// The runtime shows what is drawn this frame. `false`: nothing needs drawing.
    pub should_render: bool,
    /// Where the two eyes will be when the frame is shown; `None` while the headset is not
    /// tracked, when nothing drawn for a pose would be right.
    pub eyes: Option<[Eye; 2]>,
}

/// A controller's model as the runtime hands it out ([`Session::new_controller_models`]).
#[derive(Clone, Debug)]
pub struct ModelAsset {
    /// The asset's id: models with the same id look the same.
    pub cache: [u8; 16],
    /// The hand holding it, where it is a hand's controller.
    pub hand: Option<Hand>,
    /// The glTF asset (GLB, core glTF: no extensions asked for).
    pub glb: Vec<u8>,
    /// The names of its moving parts (glTF node names), in the order [`ModelPose::nodes`] has them.
    pub nodes: Vec<String>,
}

/// Where a controller's model is in a frame ([`Session::controller_models`]).
#[derive(Clone, Debug)]
pub struct ModelPose {
    pub cache: [u8; 16],
    pub hand: Option<Hand>,
    /// Where the asset's origin is in the room; `None` while it is not tracked.
    pub pose: Option<Pose>,
    /// Each moving part's pose relative to its parent node (it replaces the asset's own) and
    /// whether it shows; empty when the runtime did not say this frame.
    pub nodes: Vec<(Pose, bool)>,
}

/// How often asking for the controller models is tried in all after the runtime says they
/// changed: the first ask and the tries after it failed or found none.
const MODEL_TRIES: u32 = 5;

/// The frames let pass before the first try again after a failed ask; each later one waits
/// twice as long (half a second, then 1, 2 and 4 at 90 frames a second).
const MODEL_RETRY_FRAMES: u32 = 45;

/// When the controller models are asked for ([`Session::new_controller_models`]): on the frame
/// after the runtime says they changed, and again after an ask failed, later each time and at
/// most [`MODEL_TRIES`] times in all, so a runtime whose list keeps failing is not asked every
/// frame. What it depends on: the runtime's news ([`ModelAsk::changed`] starts afresh) and how
/// each ask went ([`ModelAsk::failed`]); nothing is remembered past the next change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ModelAsk {
    /// The models are to be asked for.
    stale: bool,
    /// The asks that failed since the runtime last said the models changed.
    failures: u32,
    /// The frames still to let pass before asking.
    wait: u32,
}

impl ModelAsk {
    /// The runtime says the models changed (or the controls were just attached): ask on the
    /// next frame, with every try again.
    fn changed(&mut self) {
        *self = ModelAsk { stale: true, failures: 0, wait: 0 };
    }

    /// Whether to ask this frame (asked once a frame); asking takes the request.
    fn due(&mut self) -> bool {
        if !self.stale {
            return false;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return false;
        }
        self.stale = false;
        true
    }

    /// The ask just made failed: ask again after a wait twice as long as the last, unless it
    /// has been tried [`MODEL_TRIES`] times; then only the runtime's next news asks again.
    fn failed(&mut self) {
        self.failures = self.failures.saturating_add(1);
        if self.failures < MODEL_TRIES {
            self.stale = true;
            self.wait = MODEL_RETRY_FRAMES << (self.failures - 1).min(8);
        }
    }
}

/// What [`Session::poll`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The runtime is not showing the app (the headset is off, or it is still starting).
    Waiting,
    /// Frames are running.
    Running,
    /// The session is over: the user left VR, or the runtime went away.
    Closed,
}

/// How the VR software shows the real room around what is drawn ([`Session::real_room`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RealRoom {
    /// It cannot (or Meta's passthrough failed in this session): the room stays drawn.
    None,
    /// The alpha-blended view (`ALPHA_BLEND`): the pictures' alpha lets the room through.
    AlphaBlend,
    /// Meta's passthrough (`XR_FB_passthrough`, a Quest's own runtime): the cameras' picture as
    /// a layer under the drawn one, which is blended over it by its alpha.
    Meta,
}

impl RealRoom {
    /// How the real room can be shown, from the environment blend modes the runtime offers and
    /// whether Meta's passthrough was enabled: the alpha-blended view where there is one (the
    /// runtime's own way, nothing to start), else Meta's layer, else not at all.
    fn of(blends: &[xr::EnvironmentBlendMode], meta: bool) -> RealRoom {
        if blends.contains(&xr::EnvironmentBlendMode::ALPHA_BLEND) {
            RealRoom::AlphaBlend
        } else if meta {
            RealRoom::Meta
        } else {
            RealRoom::None
        }
    }

    /// Its name in `vr.state`.
    pub fn name(self) -> &'static str {
        match self {
            RealRoom::None => "none",
            RealRoom::AlphaBlend => "alpha_blend",
            RealRoom::Meta => "meta_passthrough",
        }
    }

    /// How it is shown, for the log.
    fn describe(self) -> &'static str {
        match self {
            RealRoom::None => "not offered",
            RealRoom::AlphaBlend => "offered, as the alpha-blended view",
            RealRoom::Meta => "offered, as Meta's passthrough (XR_FB_passthrough), a layer under the drawn picture",
        }
    }
}

/// Meta's passthrough while it shows: the cameras' feed and its layer all around
/// (`RECONSTRUCTION`), both made running; the frame hands the layer in under the drawn one
/// (`interop::passthrough`). Dropped, the runtime destroys them (the layer first) and the cameras
/// stop. Made each time the room is shown rather than paused and started again: the `openxr`
/// crate's `Passthrough::start` calls `xrPassthroughPauseFB` (0.22), so a paused feed could not
/// be started through it, and a stopped one gives the headset its clocks back.
struct MetaRoom {
    layer: xr::PassthroughLayerFB,
    _feed: xr::Passthrough,
}

impl MetaRoom {
    /// The cameras' feed and its layer, running.
    fn start(instance: &xr::Instance, session: &xr::Session<xr::Vulkan>) -> Result<MetaRoom, Error> {
        // The crate's calls take for granted that the extension is on (they panic otherwise).
        if instance.exts().fb_passthrough.is_none() {
            return Err(Error::Unsupported("XR_FB_passthrough is not enabled".into()));
        }
        let running = xr::PassthroughFlagsFB::IS_RUNNING_AT_CREATION;
        let feed = session.create_passthrough(running).map_err(|e| Error::xr("starting the passthrough", e))?;
        let layer = session
            .create_passthrough_layer(&feed, running, xr::PassthroughLayerPurposeFB::RECONSTRUCTION)
            .map_err(|e| Error::xr("making the passthrough's layer", e))?;
        Ok(MetaRoom { layer, _feed: feed })
    }
}

/// What the runtime's news about Meta's passthrough (`XrEventDataPassthroughStateChangedFB`)
/// asks of the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PassthroughNews {
    /// It failed for good: the room stays drawn for the rest of the session.
    GiveUp,
    /// It must be made again: let go of it; the next frame that wants the room makes it anew.
    Remake,
    /// It stopped a moment, or came back: the runtime handles it, the log says so.
    Note,
}

/// What `flags` ask of the session (the worst of them).
fn passthrough_news(flags: xr::PassthroughStateChangedFlagsFB) -> PassthroughNews {
    use xr::PassthroughStateChangedFlagsFB as F;
    if flags.contains(F::NON_RECOVERABLE_ERROR) {
        PassthroughNews::GiveUp
    } else if flags.contains(F::REINIT_REQUIRED) {
        PassthroughNews::Remake
    } else {
        PassthroughNews::Note
    }
}

/// A running OpenXR session on the window's device.
pub struct Session {
    // Dropped in this order: the pictures, the room, the frame handles and the session all go
    // before the device they were made on.
    eyes: Option<[Chain; 2]>,
    /// Meta's passthrough while the real room shows that way ([`RealRoom::Meta`]).
    meta_room: Option<MetaRoom>,
    /// The models of the controllers held (`XR_EXT_render_model`), where the runtime has them.
    /// Dropped before the controls: the runtime made them from the bound controllers.
    models: Vec<interop::RawModel>,
    /// Meta's models of the two controllers (`XR_FB_render_model`), where the runtime has those
    /// instead: each one's id and hand (its pose is the hand's grip).
    fb_models: Vec<([u8; 16], usize)>,
    /// When the models are asked for again: the controllers changed (or were just attached), or
    /// asking failed.
    models_ask: ModelAsk,
    /// The controllers, once [`Session::attach_controls`] made them.
    controls: Option<controls::Controls>,
    /// Each hand's interaction profile as the runtime last said it bound it (left first; `None`:
    /// none yet, or no controller), read when the controls are attached and when it changes.
    profiles: [Option<String>; 2],
    /// A space on the floor under the user, where the runtime has one.
    floor: Option<xr::Space>,
    space: xr::Space,
    stream: xr::FrameStream<xr::Vulkan>,
    waiter: xr::FrameWaiter,
    session: xr::Session<xr::Vulkan>,
    instance: xr::Instance,
    events: xr::EventDataBuffer,
    life: Lifecycle,
    /// A recentring of the room the VR software announced, until the frame it takes effect in.
    recentre: plan::Recentre,
    /// The VR software recentred the room since [`Session::recentred`] last asked: a frame was
    /// begun in the room as it now is.
    recentred: bool,
    /// Between a begun and an ended frame.
    in_frame: bool,
    blend: xr::EnvironmentBlendMode,
    /// How the VR software can show the real room around what is drawn: [`RealRoom::None`] too
    /// once Meta's passthrough failed in this session.
    room: RealRoom,
    /// The real room is shown where nothing is drawn ([`Session::set_passthrough`]).
    passthrough: bool,
    format: ColorFormat,
    /// Each eye's sizes as the runtime says them, and the device's largest texture side.
    limits: [EyeLimits; 2],
    max_side: u32,
    /// The size each eye is drawn at ([`Session::set_render_scale`]).
    drawn: [[u32; 2]; 2],
    /// The size each eye's pictures are made at: the most the render setting can draw.
    capacity: [[u32; 2]; 2],
    refresh: Refresh,
    /// How long a frame of the headset lasts, as the runtime last predicted it.
    period: Option<std::time::Duration>,
    device: wgpu::Device,
}

/// A runtime's session state as [`plan::State`].
fn state_of(state: xr::SessionState) -> State {
    match state {
        xr::SessionState::IDLE => State::Idle,
        xr::SessionState::READY => State::Ready,
        xr::SessionState::SYNCHRONIZED => State::Synchronized,
        xr::SessionState::VISIBLE => State::Visible,
        xr::SessionState::FOCUSED => State::Focused,
        xr::SessionState::STOPPING => State::Stopping,
        xr::SessionState::LOSS_PENDING => State::LossPending,
        xr::SessionState::EXITING => State::Exiting,
        _ => State::Other,
    }
}

/// The first `size` pixels of a picture, from its top left corner, as the runtime takes it.
fn pixel_rect(size: [u32; 2]) -> xr::Rect2Di {
    xr::Rect2Di {
        offset: xr::Offset2Di { x: 0, y: 0 },
        extent: xr::Extent2Di { width: i32::try_from(size[0]).unwrap_or(i32::MAX), height: i32::try_from(size[1]).unwrap_or(i32::MAX) },
    }
}

/// One eye of the room's layer: the part of `chain`'s picture drawn this frame, seen as `view` was
/// located.
fn eye_layer<'a>(chain: &'a Chain, view: &xr::View) -> xr::CompositionLayerProjectionView<'a, xr::Vulkan> {
    xr::CompositionLayerProjectionView::new()
        .pose(view.pose)
        .fov(view.fov)
        .sub_image(xr::SwapchainSubImage::new().swapchain(&chain.swapchain).image_array_index(0).image_rect(pixel_rect(chain.drawn)))
}

/// A runtime's pose as [`Pose`].
fn pose_of(pose: xr::Posef) -> Pose {
    let (p, q) = (pose.position, pose.orientation);
    Pose { position: [p.x, p.y, p.z].map(f64::from), orientation: [q.x, q.y, q.z, q.w].map(f64::from) }
}

impl Session {
    /// The format of every picture this session hands out.
    pub fn format(&self) -> wgpu::TextureFormat {
        texture_format(self.format)
    }

    /// The size `eye` is drawn at this frame (pixels): the part of its picture
    /// ([`Picture::drawn`]) the next [`Session::eye_picture`] hands out.
    pub fn eye_size(&self, eye: usize) -> [u32; 2] {
        let eye = eye.min(1);
        let drawn = self.drawn[eye];
        match &self.eyes {
            Some(chains) => within(drawn, chains[eye].size),
            None => within(drawn, self.capacity[eye]),
        }
    }

    /// The size the eyes would be drawn at `scale` times the render resolution's 100 % (the
    /// headset's panel where known, else the runtime's recommended size; each side, so the aspect
    /// is the panel's), within the headset's and the device's limits (left, right); `None` where
    /// the runtime recommends none.
    pub fn eye_size_at(&self, scale: f32) -> Option<[[u32; 2]; 2]> {
        let at = |l: &EyeLimits| plan::scaled_eye_size(l.unit, l.largest, self.max_side, scale);
        Some([at(&self.limits[0])?, at(&self.limits[1])?])
    }

    /// The runtime's recommended size as a share of the render resolution's 100 % (by width; 1
    /// where the headset's panel is not known and the recommended size is the 100 %).
    pub fn recommended_share(&self) -> f32 {
        let l = &self.limits[0];
        if l.unit[0] == 0 { 1.0 } else { l.recommended[0] as f32 / l.unit[0] as f32 }
    }

    /// Draw the eyes at `scale` times the render resolution's 100 % ([`Session::eye_size_at`]), their
    /// pictures made for `most` times it (at least `scale`): so a scale changed within `most` is a
    /// smaller or bigger part of the same pictures, and needs no new ones. Pictures too small for
    /// a new `most` are made again between frames (after the frame being drawn is handed in).
    /// Called every frame with what the settings ask: only a change does anything.
    pub fn set_render_scale(&mut self, scale: f32, most: f32) {
        let most = if most.is_finite() { most.max(scale) } else { scale };
        let (Some(drawn), Some(capacity)) = (self.eye_size_at(scale), self.eye_size_at(most)) else { return };
        self.drawn = drawn;
        if capacity != self.capacity {
            log::info!("VR: the eyes' pictures are {} × {} for the render resolution set", capacity[0][0], capacity[0][1]);
            self.capacity = capacity;
        }
    }

    /// The display rates the headset offers (Hz); empty where the runtime cannot say
    /// (`XR_FB_display_refresh_rate`).
    pub fn refresh_rates(&self) -> &[f32] {
        &self.refresh.offered
    }

    /// The rate the display runs at now (Hz): as the runtime reports it, else from how long it
    /// predicts a frame lasts; `None` before the first frame where it cannot say.
    pub fn refresh_rate(&self) -> Option<f32> {
        self.refresh.current.or_else(|| self.period.filter(|p| !p.is_zero()).map(|p| (1.0 / p.as_secs_f64()) as f32))
    }

    /// How long a frame may take: one period of the display at the rate it runs at now.
    pub fn frame_budget(&self) -> Option<std::time::Duration> {
        match self.refresh.current {
            Some(rate) => std::time::Duration::try_from_secs_f64(1.0 / f64::from(rate)).ok(),
            None => self.period.filter(|p| !p.is_zero()),
        }
    }

    /// Ask the display to run at `hz` (0: the headset's own) where the headset offers it
    /// (`XR_FB_display_refresh_rate`); a rate it does not offer asks for its own. Called every
    /// frame with what the settings ask: only a change asks the runtime. The runtime says when
    /// the rate changed (`Session::poll`). A refusal is said in the log once.
    pub fn request_refresh_rate(&mut self, hz: f32) {
        if self.instance.exts().fb_display_refresh_rate.is_none() || !self.life.running {
            return;
        }
        let rate = plan::refresh_request(&self.refresh.offered, hz);
        if rate == self.refresh.asked {
            return;
        }
        self.refresh.asked = rate;
        match self.session.request_display_refresh_rate(rate) {
            Ok(()) => log::info!("VR: the display is asked to run at {}", if rate > 0.0 { format!("{rate} Hz") } else { "its own rate".into() }),
            Err(e) => log::warn!("VR: the display did not take the rate {rate} Hz: {e}"),
        }
    }

    /// Take the runtime's news: begin the frames when it is ready for them, end them when it
    /// asks, and say when the session is over.
    pub fn poll(&mut self) -> Result<Status, Error> {
        // At most this many a call: a runtime that never runs out of events must not hold the
        // window's frame.
        for _ in 0..64 {
            let state = match self.instance.poll_event(&mut self.events).map_err(|e| Error::xr("reading the VR software's events", e))? {
                None => break,
                Some(xr::Event::SessionStateChanged(e)) => state_of(e.state()),
                Some(xr::Event::InstanceLossPending(_)) => State::LossPending,
                // The room's space changes at a time of its own, which may be after the frame
                // drawn now: it counts from the frame shown then ([`Session::begin_frame`]).
                Some(xr::Event::ReferenceSpaceChangePending(e)) => {
                    self.recentre.pending(e.change_time().as_nanos());
                    continue;
                }
                Some(xr::Event::InteractionRenderModelsChangedEXT) => {
                    self.models_ask.changed();
                    continue;
                }
                // Other controllers picked up, or the runtime bound them: which profile it chose.
                Some(xr::Event::InteractionProfileChanged(_)) => {
                    self.read_profiles();
                    continue;
                }
                // The headset is getting hot, or has cooled: its clocks follow on their own.
                Some(xr::Event::PerfSettingsEXT(e)) => {
                    log::info!("VR: the headset's {:?} is {:?} now ({:?})", e.domain(), e.to_level(), e.sub_domain());
                    continue;
                }
                Some(xr::Event::PassthroughStateChangedFB(e)) => {
                    let flags = e.flags();
                    self.passthrough_changed(flags);
                    continue;
                }
                // The frame budget follows the rate the display runs at.
                Some(xr::Event::DisplayRefreshRateChangedFB(e)) => {
                    let (from, to) = (e.from_display_refresh_rate(), e.to_display_refresh_rate());
                    log::info!("VR: the display runs at {to} Hz now (it ran at {from} Hz)");
                    self.refresh.current = Some(to).filter(|r| r.is_finite() && *r > 0.0);
                    continue;
                }
                Some(_) => continue,
            };
            let (step, life) = self.life.on(state);
            match step {
                Step::Stay | Step::Close => {}
                Step::Begin => {
                    self.session.begin(xr::ViewConfigurationType::PRIMARY_STEREO).map_err(|e| Error::xr("beginning the session", e))?;
                    self.raise_clocks();
                }
                Step::End => {
                    self.session.end().map_err(|e| Error::xr("ending the session", e))?;
                }
            }
            self.life = life;
        }
        Ok(if self.life.closed {
            Status::Closed
        } else if self.life.running {
            Status::Running
        } else {
            Status::Waiting
        })
    }

    /// Ask the runtime to end the session (the app leaves VR): [`Session::poll`] reports
    /// [`Status::Closed`] once it has.
    pub fn request_exit(&mut self) {
        if self.life.running {
            if let Err(e) = self.session.request_exit() {
                log::warn!("VR: the session did not take the request to end: {e}");
                self.life = Lifecycle { running: false, closed: true };
            }
        } else {
            self.life = Lifecycle { running: false, closed: true };
        }
    }

    /// Wait for the headset's next frame and begin it. `None` while frames are not running. A
    /// begun frame must be ended with [`Session::end_frame`].
    pub fn begin_frame(&mut self) -> Result<Option<Frame>, Error> {
        if !self.life.running || self.in_frame {
            return Ok(None);
        }
        let state = self.waiter.wait().map_err(|e| Error::xr("waiting for the headset's frame", e))?;
        self.period = u64::try_from(state.predicted_display_period.as_nanos()).ok().filter(|n| *n > 0).map(std::time::Duration::from_nanos);
        self.stream.begin().map_err(|e| Error::xr("beginning the frame", e))?;
        self.in_frame = true;
        // A recentring announced takes effect in this frame or took effect before it: the head
        // read below is in the room as it now is.
        if self.recentre.due(state.predicted_display_time.as_nanos()) {
            self.recentred = true;
        }
        let located = self.session.locate_views(xr::ViewConfigurationType::PRIMARY_STEREO, state.predicted_display_time, &self.space);
        let (views, eyes) = match located {
            Ok((flags, views)) if flags.contains(xr::ViewStateFlags::ORIENTATION_VALID | xr::ViewStateFlags::POSITION_VALID) => {
                let eye = |v: &xr::View| Eye {
                    pose: pose_of(v.pose),
                    fov: Fov {
                        left: f64::from(v.fov.angle_left),
                        right: f64::from(v.fov.angle_right),
                        up: f64::from(v.fov.angle_up),
                        down: f64::from(v.fov.angle_down),
                    },
                };
                let eyes = match views.as_slice() {
                    [left, right] => Some([eye(left), eye(right)]),
                    _ => None,
                };
                (views, eyes)
            }
            Ok(_) => (Vec::new(), None),
            Err(e) => {
                log::debug!("VR: the eyes were not located: {e}");
                (Vec::new(), None)
            }
        };
        Ok(Some(Frame { time: state.predicted_display_time, views, should_render: state.should_render, eyes }))
    }

    /// Ask for the clocks a frame's work needs: the CPU's and the GPU's kept high
    /// (`SUSTAINED_HIGH`, the most a headset holds without overheating), as each frame lays out
    /// SolidCraft's whole window beside drawing the eyes. A runtime that refuses keeps its own
    /// clocks, and the log says so.
    fn raise_clocks(&self) {
        use xr::sys::{PerfSettingsDomainEXT as Domain, PerfSettingsLevelEXT as Level};
        for domain in [Domain::CPU, Domain::GPU] {
            match interop::set_performance_level(&self.instance, &self.session, domain, Level::SUSTAINED_HIGH) {
                Ok(true) => log::info!("VR: the headset's {domain:?} clocks are kept high"),
                Ok(false) => {}
                Err(e) => log::info!("VR: the headset's {domain:?} clocks were not raised: {e}"),
            }
        }
    }

    /// Read the controllers from now on ([`Session::hands`]): make the actions, suggest the
    /// bindings of [`crate::input::PROFILES`] and attach them. Once a session; a second call
    /// changes nothing. A session without it never asks the runtime for the controllers, so
    /// they stay with whatever else uses them.
    pub fn attach_controls(&mut self) -> Result<(), Error> {
        if self.controls.is_none() {
            self.controls = Some(controls::Controls::new(&self.instance, &self.session, self.input_extensions())?);
            self.models_ask.changed();
            self.read_profiles();
        }
        Ok(())
    }

    /// The extensions this session has that change which controller inputs it binds.
    pub fn input_extensions(&self) -> Offered {
        let exts = self.instance.exts();
        Offered {
            hands_tracked: exts.ext_hand_interaction.is_some(),
            touch_plus: exts.meta_touch_controller_plus.is_some(),
            touch_proximity: exts.fb_touch_controller_proximity.is_some(),
        }
    }

    /// Each hand's interaction profile as the runtime bound it (left first), e.g.
    /// `/interaction_profiles/meta/touch_controller_plus`; `None` while it has bound none (no
    /// controller, or the session not focused yet).
    pub fn interaction_profiles(&self) -> &[Option<String>; 2] {
        &self.profiles
    }

    /// Read each hand's interaction profile now (`xrGetCurrentInteractionProfile`); a runtime that
    /// refuses leaves none, and the log says why.
    fn read_profiles(&mut self) {
        let Some(controls) = &self.controls else { return };
        let read = |hand: xr::Path| -> Option<String> {
            match self.session.current_interaction_profile(hand) {
                Ok(profile) if profile != xr::Path::NULL => self.instance.path_to_string(profile).ok(),
                Ok(_) => None,
                Err(e) => {
                    log::debug!("VR: the controllers' profile was not read: {e}");
                    None
                }
            }
        };
        let profiles = controls.hand_paths().map(read);
        if profiles != self.profiles {
            log::info!("VR: the controllers are bound as {profiles:?} (left, right)");
            self.profiles = profiles;
        }
    }

    /// The models of the controllers held, when they changed since the last call (the user
    /// picked up other controllers, or the runtime found them): every model now, each with its
    /// asset. `None` when nothing changed, and always where the runtime does not hand out models
    /// (`XR_EXT_render_model`, or Meta's `XR_FB_render_model`); the app then draws its own marks.
    /// Asking that failed or found none (with Meta's, fewer than both hands' models) is tried
    /// again a little later, a few times ([`ModelAsk`]); meanwhile there are no models.
    pub fn new_controller_models(&mut self) -> Option<Vec<ModelAsset>> {
        let exts = self.instance.exts();
        let (ext, fb) = (exts.ext_render_model.is_some(), exts.fb_render_model.is_some());
        if !self.models_ask.due() || self.controls.is_none() || !(ext || fb) {
            return None;
        }
        if !ext {
            return Some(self.new_fb_models());
        }
        self.models.clear();
        let path = |p: &str| self.instance.string_to_path(p).ok();
        let (Some(left), Some(right)) = (path(Hand::Left.path()), path(Hand::Right.path())) else {
            self.models_ask.failed();
            return None;
        };
        match interop::controller_models(&self.instance, &self.session, [left, right]) {
            Ok(models) => {
                // None yet: the runtime may not have bound the controllers this soon after the
                // controls were attached, and need not say so when it has; asked again a little
                // later, as after a failure.
                if models.is_empty() {
                    self.models_ask.failed();
                }
                self.models = models;
            }
            Err(e) => {
                log::info!("VR: no controller models: {e}");
                self.models_ask.failed();
            }
        }
        Some(
            self.models
                .iter_mut()
                .map(|m| ModelAsset { cache: m.cache, hand: m.hand.map(|i| Hand::BOTH[i]), glb: std::mem::take(&mut m.glb), nodes: m.nodes.clone() })
                .collect(),
        )
    }

    /// Meta's models of the two controllers now ([`Session::new_controller_models`]).
    fn new_fb_models(&mut self) -> Vec<ModelAsset> {
        self.fb_models.clear();
        match interop::fb_models::controller_models(&self.instance, &self.session) {
            Ok(models) => {
                // A controller still off, or not found yet: asked again a little later.
                if models.len() < interop::fb_models::PATHS.len() {
                    self.models_ask.failed();
                }
                let held = |m: &interop::fb_models::FbModel| Hand::BOTH.get(m.hand).copied();
                self.fb_models = models.iter().map(|m| (m.cache, m.hand)).collect();
                models.into_iter().map(|m| ModelAsset { cache: m.cache, hand: held(&m), glb: m.glb, nodes: Vec::new() }).collect()
            }
            Err(e) => {
                log::info!("VR: no controller models: {e}");
                self.models_ask.failed();
                Vec::new()
            }
        }
    }

    /// Where each controller model (in the order [`Session::new_controller_models`] gave them)
    /// is when `frame` is shown, and how its moving parts stand (Meta's models: at the hand's
    /// grip, their parts where the asset has them).
    pub fn controller_models(&self, frame: &Frame) -> Vec<ModelPose> {
        let valid = xr::SpaceLocationFlags::ORIENTATION_VALID | xr::SpaceLocationFlags::POSITION_VALID;
        let fb = self.fb_models.iter().map(|&(cache, hand)| {
            let pose = self.controls.as_ref().and_then(|c| c.grip(&self.session, &self.space, frame.time, hand)).filter(|p| p.axes().is_some());
            ModelPose { cache, hand: Hand::BOTH.get(hand).copied(), pose, nodes: Vec::new() }
        });
        self.models
            .iter()
            .map(|m| {
                let pose = m
                    .space
                    .as_ref()
                    .and_then(|s| s.locate(&self.space, frame.time).ok())
                    .filter(|l| l.location_flags.contains(valid))
                    .map(|l| pose_of(l.pose))
                    .filter(|p| p.axes().is_some());
                let nodes = m.state(frame.time).map(|states| states.into_iter().map(|(p, v)| (pose_of(p), v)).collect()).unwrap_or_default();
                ModelPose { cache: m.cache, hand: m.hand.map(|i| Hand::BOTH[i]), pose, nodes }
            })
            .chain(fb)
            .collect()
    }

    /// Both hands' controllers as they will be when `frame` is shown, left first: all
    /// [`HandInput::NONE`] before [`Session::attach_controls`], and while the session does not
    /// have the input focus (the runtime's own menu is open).
    pub fn hands(&self, frame: &Frame) -> [HandInput; 2] {
        match &self.controls {
            Some(controls) if self.life.running => controls.read(&self.session, &self.space, frame.time),
            _ => [HandInput::NONE; 2],
        }
    }

    /// The floor's height in the room (metres, the room's Y) when `frame` is shown, or `None`
    /// where the runtime does not know where the floor is.
    pub fn floor_height(&self, frame: &Frame) -> Option<f64> {
        let location = self.floor.as_ref()?.locate(&self.space, frame.time).ok()?;
        let y = f64::from(location.pose.position.y);
        (location.location_flags.contains(xr::SpaceLocationFlags::POSITION_VALID) && y.is_finite()).then_some(y)
    }

    /// Whether the VR software recentred the room (the user reset the view) since the last ask:
    /// what was placed in front of the user is not any more.
    pub fn recentred(&mut self) -> bool {
        std::mem::take(&mut self.recentred)
    }

    /// Show the real room where nothing is drawn (a picture's alpha below one lets it through),
    /// or not; where the VR software cannot (`false` back), the room stays as drawn. Called every
    /// frame with what the user wants: only a change does anything. Meta's passthrough starts
    /// (its cameras and layer made) when the room is first wanted, and stops when it is not; one
    /// that fails to start is said in the log and not tried again in this session, and the room
    /// stays drawn. It never fails the session.
    pub fn set_passthrough(&mut self, on: bool) -> bool {
        match self.room {
            RealRoom::None => self.passthrough = false,
            RealRoom::AlphaBlend => self.passthrough = on,
            RealRoom::Meta => self.show_meta_room(on),
        }
        self.room != RealRoom::None
    }

    /// Start or stop Meta's passthrough as `on` asks ([`Session::set_passthrough`]).
    fn show_meta_room(&mut self, on: bool) {
        if on && self.meta_room.is_none() {
            match MetaRoom::start(&self.instance, &self.session) {
                Ok(room) => {
                    // Meta caps a Quest 3's clocks while its passthrough runs (CPU level 3, GPU
                    // level 2), whatever the app asked for: the frame report reads differently.
                    log::info!(
                        "VR: the real room shows (XR_FB_passthrough, under the drawn picture); while it does the headset caps its clocks (a Quest 3: CPU level 3, GPU level 2), so read the frame report with that in mind"
                    );
                    self.meta_room = Some(room);
                }
                Err(e) => {
                    log::warn!("VR: the real room cannot be shown ({e}); it stays drawn for this session");
                    self.room = RealRoom::None;
                }
            }
        } else if !on && self.meta_room.take().is_some() {
            log::info!("VR: the real room is hidden (XR_FB_passthrough stopped): the headset's clocks are its own again");
        }
        self.passthrough = on && self.meta_room.is_some();
    }

    /// The runtime's news about Meta's passthrough: given up for good, made again by the next
    /// frame that wants it, or only said in the log.
    fn passthrough_changed(&mut self, flags: xr::PassthroughStateChangedFlagsFB) {
        match passthrough_news(flags) {
            PassthroughNews::GiveUp => {
                log::warn!("VR: the real room stopped for good (XR_FB_passthrough: {flags:?}); it stays drawn for this session");
                self.meta_room = None;
                self.passthrough = false;
                if self.room == RealRoom::Meta {
                    self.room = RealRoom::None;
                }
            }
            PassthroughNews::Remake => {
                log::info!("VR: the passthrough asks to be made again ({flags:?})");
                self.meta_room = None;
                self.passthrough = false;
            }
            PassthroughNews::Note => log::info!("VR: the passthrough says {flags:?}"),
        }
    }

    /// Whether the real room shows where nothing is drawn: the pictures' alpha counts.
    pub fn passthrough(&self) -> bool {
        self.passthrough
    }

    /// How the VR software shows the real room ([`RealRoom::None`]: it cannot, or Meta's
    /// passthrough failed in this session).
    pub fn real_room(&self) -> RealRoom {
        self.room
    }

    /// Vibrate `hand`'s controller (nothing before [`Session::attach_controls`]).
    pub fn pulse(&self, hand: Hand, pulse: Pulse) {
        if let Some(controls) = &self.controls {
            controls.pulse(&self.session, hand, pulse);
        }
    }

    /// The picture to draw `eye` (0 left, 1 right) into this frame. Draw into it and submit
    /// before [`Session::end_frame`].
    pub fn eye_picture(&mut self, eye: usize) -> Result<Picture, Error> {
        if self.eyes.is_none() {
            let make = |size| Chain::new(&self.session, &self.device, self.format, size);
            self.eyes = Some([make(self.capacity[0])?, make(self.capacity[1])?]);
        }
        let drawn = self.eye_size(eye);
        let chain =
            self.eyes.as_mut().and_then(|eyes| eyes.get_mut(eye)).ok_or(Error::Xr { what: "acquiring a picture", code: format!("no eye {eye}") })?;
        chain.acquire(drawn)
    }

    /// Hand the frame in: the eyes' pictures as the view of the room when `eyes` (both were drawn
    /// this frame), else nothing. Everything drawn into this frame's pictures must have been
    /// submitted.
    pub fn end_frame(&mut self, frame: &Frame, eyes: bool) -> Result<(), Error> {
        if !std::mem::take(&mut self.in_frame) {
            return Ok(());
        }
        let mut released = Ok(());
        for chain in self.eyes.iter_mut().flatten() {
            released = released.and(chain.release());
        }
        let projection_views: Option<[xr::CompositionLayerProjectionView<'_, xr::Vulkan>; 2]> = match (&self.eyes, frame.views.as_slice()) {
            (Some([left, right]), [left_view, right_view]) if eyes && released.is_ok() && frame.eyes.is_some() => {
                Some([eye_layer(left, left_view), eye_layer(right, right_view)])
            }
            _ => None,
        };
        // With the real room shown, the pictures' alpha says where it shows through. Their
        // colours are already multiplied by it (the model's picture is, and everything drawn
        // over it blends premultiplied), as a layer's are taken unless `UNPREMULTIPLIED_ALPHA`.
        let flags = if self.passthrough { xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA } else { xr::CompositionLayerFlags::EMPTY };
        let projection =
            projection_views.as_ref().map(|views| xr::CompositionLayerProjection::new().layer_flags(flags).space(&self.space).views(views));
        // Meta's passthrough: the cameras' layer first, under the drawn one.
        let meta = self
            .meta_room
            .as_ref()
            .filter(|_| self.passthrough)
            .map(|room| interop::passthrough::PassthroughLayer::new(&room.layer, xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA));
        let mut layers: Vec<&xr::CompositionLayerBase<'_, xr::Vulkan>> = Vec::with_capacity(2);
        if let Some(meta) = &meta {
            layers.push(meta.as_base());
        }
        if let Some(projection) = &projection {
            layers.push(projection);
        }
        // The alpha-blended view is the environment's blend mode; Meta's layer goes with the
        // runtime's own (opaque).
        let blend = if self.passthrough && self.room == RealRoom::AlphaBlend { xr::EnvironmentBlendMode::ALPHA_BLEND } else { self.blend };
        let ended = self.stream.end(frame.time, blend, &layers).map_err(|e| Error::xr("handing the frame in", e));
        drop(layers);
        // Between frames: pictures too small for the render setting are let go once the frame is
        // handed in, and the next frame makes them at the size it needs.
        if self.eyes.as_ref().is_some_and(|chains| needs_bigger(chains.iter().map(|c| c.size), &self.capacity))
            && let Some(chains) = self.eyes.take()
        {
            retire(&self.device, chains);
        }
        released.and(ended)
    }
}

/// Whether pictures of `sizes` are too small for `wanted` (eye by eye) on either side.
fn needs_bigger(sizes: impl IntoIterator<Item = [u32; 2]>, wanted: &[[u32; 2]; 2]) -> bool {
    sizes.into_iter().zip(wanted).any(|(have, want)| have[0] < want[0] || have[1] < want[1])
}

/// Let go of `chains`: the device frees its views of their pictures (once the drawing that used
/// them is done) before the runtime frees the pictures themselves.
fn retire(device: &wgpu::Device, chains: impl IntoIterator<Item = Chain>) {
    let swapchains: Vec<xr::Swapchain<xr::Vulkan>> = chains
        .into_iter()
        .map(|chain| {
            let Chain { views, _textures, swapchain, .. } = chain;
            drop(views);
            drop(_textures);
            swapchain
        })
        .collect();
    if swapchains.is_empty() {
        return;
    }
    if let Err(e) = device.poll(wgpu::PollType::wait_indefinitely()) {
        log::debug!("VR: the device was not idle as pictures were let go: {e}");
    }
    drop(swapchains);
}

impl Drop for Session {
    /// The pictures go the way [`retire`] lets them go; the fields then drop in their order.
    fn drop(&mut self) {
        let chains: Vec<Chain> = self.eyes.take().into_iter().flatten().collect();
        retire(&self.device, chains);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The controller models are asked for where the runtime lists both of their extensions,
    /// with `XR_EXT_uuid` only where it is listed too; with either of the two missing, none of
    /// them is, and the required ones always are.
    #[test]
    fn controller_models_do_not_wait_for_the_uuid_extension() {
        let mut required = xr::ExtensionSet::default();
        required.khr_vulkan_enable2 = true;
        let mut available = required.clone();
        available.ext_render_model = true;
        available.ext_interaction_render_model = true;
        let enabled = optional_extensions(&available, &required);
        assert!(enabled.khr_vulkan_enable2 && enabled.ext_render_model && enabled.ext_interaction_render_model);
        assert!(!enabled.ext_uuid, "not listed, not asked for");
        available.ext_uuid = true;
        assert!(optional_extensions(&available, &required).ext_uuid);
        available.ext_interaction_render_model = false;
        let enabled = optional_extensions(&available, &required);
        assert!(!enabled.ext_render_model && !enabled.ext_interaction_render_model && !enabled.ext_uuid);
        assert!(enabled.khr_vulkan_enable2);
    }

    /// A refused start asks again without the controller models first, keeping the floor and
    /// tracked hands, and only then for the required extensions alone; with nothing optional
    /// asked for, there is nothing to fall back to.
    #[test]
    fn a_refusal_drops_the_controller_models_before_the_floor_and_hands() {
        let mut required = xr::ExtensionSet::default();
        required.khr_vulkan_enable2 = true;
        let mut available = required.clone();
        available.ext_local_floor = true;
        available.ext_hand_interaction = true;
        available.ext_render_model = true;
        available.ext_interaction_render_model = true;
        let enabled = optional_extensions(&available, &required);
        let steps = fallbacks(&enabled, &required);
        assert_eq!(steps.len(), 2);
        assert!(steps[0].ext_local_floor && steps[0].ext_hand_interaction && steps[0].khr_vulkan_enable2);
        assert!(!steps[0].ext_render_model && !steps[0].ext_interaction_render_model && !steps[0].ext_uuid);
        assert!(!steps[1].ext_local_floor && !steps[1].ext_hand_interaction && steps[1].khr_vulkan_enable2);
        // Only the models offered: one step, straight to the required ones.
        let mut models_only = required.clone();
        models_only.ext_render_model = true;
        models_only.ext_interaction_render_model = true;
        let steps = fallbacks(&optional_extensions(&models_only, &required), &required);
        assert_eq!(steps.len(), 1);
        assert!(!steps[0].ext_render_model && steps[0].khr_vulkan_enable2);
        // Nothing optional: the first refusal is the answer.
        assert!(fallbacks(&required, &required).is_empty());
    }

    /// Meta's controller models are asked for only where the runtime has no `XR_EXT_render_model`
    /// (whose models move their parts), and go in the first refusal with the others.
    #[test]
    fn metas_controller_models_stand_in_for_the_cross_vendor_ones() {
        let mut required = xr::ExtensionSet::default();
        required.khr_vulkan_enable2 = true;
        let mut available = required.clone();
        available.fb_render_model = true;
        let enabled = optional_extensions(&available, &required);
        assert!(enabled.fb_render_model);
        let steps = fallbacks(&enabled, &required);
        assert!(!steps[0].fb_render_model && steps[0].khr_vulkan_enable2);
        available.ext_render_model = true;
        available.ext_interaction_render_model = true;
        let enabled = optional_extensions(&available, &required);
        assert!(enabled.ext_render_model && !enabled.fb_render_model);
    }

    /// The headset's clocks are asked for where the runtime lists them, and a refusal of only
    /// them still falls back to the required extensions.
    #[test]
    fn the_clocks_are_asked_for_where_offered_and_dropped_on_a_refusal() {
        let mut required = xr::ExtensionSet::default();
        required.khr_vulkan_enable2 = true;
        assert!(!optional_extensions(&required, &required).ext_performance_settings);
        let mut available = required.clone();
        available.ext_performance_settings = true;
        let enabled = optional_extensions(&available, &required);
        assert!(enabled.ext_performance_settings);
        let steps = fallbacks(&enabled, &required);
        assert_eq!(steps.len(), 1);
        assert!(!steps[0].ext_performance_settings && steps[0].khr_vulkan_enable2);
    }

    /// Meta's passthrough is asked for where the runtime lists it; a refusal drops it after the
    /// controller models and before the floor and tracked hands, and a refusal of it alone falls
    /// back to the required extensions.
    #[test]
    fn metas_passthrough_is_asked_for_where_offered_and_dropped_after_the_models() {
        let mut required = xr::ExtensionSet::default();
        required.khr_vulkan_enable2 = true;
        assert!(!optional_extensions(&required, &required).fb_passthrough);
        let mut available = required.clone();
        available.fb_passthrough = true;
        let enabled = optional_extensions(&available, &required);
        assert!(enabled.fb_passthrough);
        let steps = fallbacks(&enabled, &required);
        assert_eq!(steps.len(), 1);
        assert!(!steps[0].fb_passthrough && steps[0].khr_vulkan_enable2);
        // With the models, the floor and the hands: models first, then the room, then the rest.
        available.fb_render_model = true;
        available.ext_local_floor = true;
        available.ext_hand_interaction = true;
        let steps = fallbacks(&optional_extensions(&available, &required), &required);
        assert_eq!(steps.len(), 3);
        assert!(!steps[0].fb_render_model && steps[0].fb_passthrough && steps[0].ext_local_floor);
        assert!(!steps[1].fb_passthrough && steps[1].ext_local_floor && steps[1].ext_hand_interaction);
        assert!(!steps[2].ext_local_floor && !steps[2].fb_passthrough && steps[2].khr_vulkan_enable2);
    }

    /// Meta's display rates are asked for where the runtime lists them, and a refusal of only them
    /// falls back to the required extensions.
    #[test]
    fn the_display_rates_are_asked_for_where_offered_and_dropped_on_a_refusal() {
        let mut required = xr::ExtensionSet::default();
        required.khr_vulkan_enable2 = true;
        assert!(!optional_extensions(&required, &required).fb_display_refresh_rate);
        let mut available = required.clone();
        available.fb_display_refresh_rate = true;
        let enabled = optional_extensions(&available, &required);
        assert!(enabled.fb_display_refresh_rate);
        let steps = fallbacks(&enabled, &required);
        assert_eq!(steps.len(), 1);
        assert!(!steps[0].fb_display_refresh_rate && steps[0].khr_vulkan_enable2);
        // With the models: they go first, the rates stay with the floor.
        available.fb_render_model = true;
        let steps = fallbacks(&optional_extensions(&available, &required), &required);
        assert_eq!(steps.len(), 2);
        assert!(!steps[0].fb_render_model && steps[0].fb_display_refresh_rate);
        assert!(!steps[1].fb_display_refresh_rate);
    }

    /// The controllers' sensor extensions (the Touch Plus profile, the Touch controller's
    /// nearness) are asked for only where the runtime lists them, and a refusal falls back to the
    /// required extensions without them.
    #[test]
    fn the_controller_sensor_extensions_are_asked_for_where_offered() {
        let mut required = xr::ExtensionSet::default();
        required.khr_vulkan_enable2 = true;
        let none = optional_extensions(&required, &required);
        assert!(!none.meta_touch_controller_plus && !none.fb_touch_controller_proximity);
        let mut available = required.clone();
        available.meta_touch_controller_plus = true;
        let enabled = optional_extensions(&available, &required);
        assert!(enabled.meta_touch_controller_plus && !enabled.fb_touch_controller_proximity);
        available.fb_touch_controller_proximity = true;
        let enabled = optional_extensions(&available, &required);
        assert!(enabled.meta_touch_controller_plus && enabled.fb_touch_controller_proximity);
        let steps = fallbacks(&enabled, &required);
        assert_eq!(steps.len(), 1);
        assert!(!steps[0].meta_touch_controller_plus && !steps[0].fb_touch_controller_proximity && steps[0].khr_vulkan_enable2);
    }

    /// The eyes' pictures are made again only when the render setting needs more pixels than they
    /// have on a side: a smaller setting draws a part of the same pictures.
    #[test]
    fn the_pictures_are_made_again_only_for_a_bigger_setting() {
        let have = [[1680, 1760], [1680, 1760]];
        assert!(!needs_bigger(have, &[[1680, 1760], [1680, 1760]]));
        assert!(!needs_bigger(have, &[[1176, 1232], [1176, 1232]]));
        assert!(needs_bigger(have, &[[2184, 2288], [2184, 2288]]));
        assert!(needs_bigger(have, &[[1680, 1760], [1680, 1761]]), "one side of one eye");
        assert_eq!(within([2184, 2288], [1680, 1760]), [1680, 1760]);
        assert_eq!(within([1176, 1232], [1680, 1760]), [1176, 1232]);
        assert_eq!(within([0, 0], [1680, 1760]), [1, 1]);
    }

    /// The real room is the alpha-blended view where the runtime offers it (nothing to start),
    /// else Meta's passthrough where enabled (a Quest offers only the opaque view), else none.
    #[test]
    fn the_real_room_is_the_alpha_blended_view_else_metas_passthrough() {
        use xr::EnvironmentBlendMode as Blend;
        assert_eq!(RealRoom::of(&[Blend::OPAQUE], true), RealRoom::Meta, "a Quest");
        assert_eq!(RealRoom::of(&[Blend::OPAQUE, Blend::ALPHA_BLEND], true), RealRoom::AlphaBlend);
        assert_eq!(RealRoom::of(&[Blend::OPAQUE, Blend::ALPHA_BLEND], false), RealRoom::AlphaBlend);
        assert_eq!(RealRoom::of(&[Blend::OPAQUE], false), RealRoom::None);
        assert_eq!(RealRoom::of(&[], false), RealRoom::None, "no modes reported");
        assert_eq!(RealRoom::of(&[Blend::ADDITIVE], false), RealRoom::None);
    }

    /// The runtime's news about Meta's passthrough: a failure for good gives it up (whatever
    /// else it says), one that asks to be made again lets go of it, the rest is only said.
    #[test]
    fn passthrough_news_gives_up_only_on_a_failure_for_good() {
        use xr::PassthroughStateChangedFlagsFB as F;
        assert_eq!(passthrough_news(F::NON_RECOVERABLE_ERROR), PassthroughNews::GiveUp);
        assert_eq!(passthrough_news(F::NON_RECOVERABLE_ERROR | F::REINIT_REQUIRED), PassthroughNews::GiveUp);
        assert_eq!(passthrough_news(F::REINIT_REQUIRED), PassthroughNews::Remake);
        assert_eq!(passthrough_news(F::RECOVERABLE_ERROR), PassthroughNews::Note);
        assert_eq!(passthrough_news(F::RESTORED_ERROR), PassthroughNews::Note);
        assert_eq!(passthrough_news(F::EMPTY), PassthroughNews::Note);
    }

    /// The frames on which `ask` asks within `frames` frames, each ask failing when `fails`.
    fn asks(ask: &mut ModelAsk, frames: u32, fails: bool) -> Vec<u32> {
        let mut out = Vec::new();
        for frame in 0..frames {
            if ask.due() {
                out.push(frame);
                if fails {
                    ask.failed();
                }
            }
        }
        out
    }

    /// Nothing is asked until the runtime says the models changed; then once, on the next
    /// frame, and not again while the ask worked.
    #[test]
    fn the_models_are_asked_for_once_after_each_change() {
        let mut ask = ModelAsk::default();
        assert!(asks(&mut ask, 100, false).is_empty());
        ask.changed();
        assert_eq!(asks(&mut ask, 100, false), [0]);
    }

    /// An ask that failed is tried again later, each wait twice the last, at most
    /// [`MODEL_TRIES`] times in all, never every frame; the runtime's next news starts afresh.
    #[test]
    fn a_failed_ask_is_tried_again_later_a_few_times() {
        let mut ask = ModelAsk::default();
        ask.changed();
        let r = MODEL_RETRY_FRAMES;
        let tried = asks(&mut ask, 100_000, true);
        assert_eq!(tried, [0, r + 1, 3 * r + 2, 7 * r + 3, 15 * r + 4]);
        assert_eq!(tried.len() as u32, MODEL_TRIES);
        assert!(asks(&mut ask, 100_000, true).is_empty(), "given up until the runtime has news");
        ask.changed();
        assert_eq!(asks(&mut ask, 10, true), [0], "news: asked at once again");
        // A failed ask, then news before the try again: asked on the next frame.
        ask.changed();
        assert_eq!(asks(&mut ask, 1, true), [0]);
        ask.changed();
        assert_eq!(asks(&mut ask, 1, false), [0]);
    }

    /// The VR software closed or crashed under a running session (Monado stopped, seen on
    /// Linux): that is said as no VR software running, the headset unplugged as no headset;
    /// any other refusal keeps the runtime's words.
    #[test]
    fn a_lost_runtime_or_headset_is_said_plainly() {
        let lost = Error::xr("reading the VR software's events", xr::sys::Result::ERROR_INSTANCE_LOST);
        assert!(matches!(lost, Error::NoRuntime(_)), "{lost:?}");
        let unplugged = Error::xr("waiting for the frame", xr::sys::Result::ERROR_SESSION_LOST);
        assert!(matches!(unplugged, Error::NoHeadset(_)), "{unplugged:?}");
        let other = Error::xr("ending the frame", xr::sys::Result::ERROR_VALIDATION_FAILURE);
        assert!(matches!(other, Error::Xr { what: "ending the frame", .. }), "{other:?}");
    }
}
