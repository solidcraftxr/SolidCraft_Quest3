//! The Browser's window on the belt (docs/vr.md): the window's own Browser drawn by an egui
//! context of the headset's own into a picture, which the frame shows bent onto the belt's curve.
//! The ray is its pointer, Select its button, the stick its wheel; it is drawn again when it is
//! given input, when egui asks for it, and a few times a second for what changes elsewhere. The
//! Options window (`options`) is another of these, with Preferences' pages in it.
//!
//! Select pressed on a window and the ray moved up or down scrolls what is under it, as a finger
//! drags a page on a phone ([`Pointer`]); a press that stays still is a click. Pressed on a
//! number field, the hand moving changes the number instead (`number_scrub`): the window offers
//! its fields and takes the change through them (`ui_kit::hand_scrub`).

use egui_wgpu::{self, wgpu};
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::ui_kit::hand_scrub::{self, ScrubDrive, ScrubField};

use super::belt::Shows;

/// The picture's format, as the signs': colours as the screen shows them, multiplied by alpha.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Pixels a point in the window's picture, where it fits ([`drawable`]).
pub const PIXELS_PER_POINT: f32 = 2.5;

/// The most pixels the window's picture has on a side: a wider or taller window is drawn with
/// fewer pixels a point ([`drawable`]).
pub const MAX_PIXELS: f32 = 2048.0;

/// The fewest pixels the window's picture has on a side.
const MIN_PIXELS: f32 = 16.0;

/// How the window is drawn: its size in points (what egui lays out, and what the ray's place on
/// it is measured in), its picture's size in pixels, and how many pixels a point is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawable {
    pub points: egui::Vec2,
    pub pixels: [u32; 2],
    pub pixels_per_point: f32,
}

/// How a window `size` points big is drawn: at [`PIXELS_PER_POINT`] where that fits in
/// [`MAX_PIXELS`] a side, else at fewer pixels a point, so the picture keeps the window's shape
/// and egui lays out the same rows in it. A size that is not a number, or none, is drawn as the
/// smallest picture.
pub fn drawable(size: egui::Vec2) -> Drawable {
    let side = |v: f32| if v.is_finite() { v.clamp(1.0, 1e6) } else { 1.0 };
    let size = egui::vec2(side(size.x), side(size.y));
    let ppp = PIXELS_PER_POINT.min(MAX_PIXELS / size.x).min(MAX_PIXELS / size.y);
    let px = |v: f32| (v * ppp).round().clamp(MIN_PIXELS, MAX_PIXELS);
    let pixels = [px(size.x), px(size.y)];
    Drawable { points: egui::vec2(pixels[0] / ppp, pixels[1] / ppp), pixels: pixels.map(|p| p as u32), pixels_per_point: ppp }
}

/// How often (seconds) the window is drawn again with nothing given to it: visibility and the
/// selection change from the desktop, the menu or the other hand too.
const IDLE: f64 = 0.25;

/// How far (points) the ray may wander from where Select went down and the press still be a
/// click; past it, the press scrolls (up or down) or drags (sideways).
const STEADY: f32 = 18.0;

/// How long (seconds) Select may stay still on the window before the press is given to what is
/// under the pointer as a press: moved after that, it drags that (the eyes swept, a row dragged)
/// instead of scrolling.
const HOLD: f64 = 0.35;

/// How often (a second) egui is told of a pointer that only hovers on the window (Select not
/// held on it). Each telling is two whole passes of the window (egui asks for a second one
/// straight after a pointer move, for what the pointer lights), and a hand never holds a ray
/// quite still, so told every frame the window would be drawn anew every frame for as long as a
/// ray rests on it. Held (a press, a drag, a scroll) the pointer is told every frame, and a press
/// goes down where the ray is, not where the pointer was last told. At 0 a hovering pointer is
/// told every frame.
///
/// This alone saves little (measured on the headset, 2026-12-17: at 30 a second on a display at
/// 90, two frames in three still draw the window); what keeps a resting ray from drawing it is
/// [`HOVER_STILL`].
pub(crate) const HOVER_HZ: f64 = 30.0;

/// A hovering pointer within this far (the window's points) of where egui was last told it is,
/// is not told again: a hand at rest sways a point or two, and each telling draws the window
/// twice ([`HOVER_HZ`]). The laser's end is drawn where the ray is on every frame all the same,
/// and a press is told where the ray is first; only what the pointer lights is up to this far
/// behind. At 0 every move is told.
pub(crate) const HOVER_STILL: f64 = 3.0;

/// The window between frames.
pub struct Panel {
    ctx: egui::Context,
    renderer: egui_wgpu::Renderer,
    /// The picture, its size in pixels, and how many pictures were made before it (a new one is
    /// bound anew).
    picture: Option<(wgpu::TextureView, [u32; 2])>,
    pub generation: u32,
    /// The app's fonts last copied, by their fingerprint ([`super::sign::fonts_fingerprint`]).
    fonts_for: Option<u64>,
    /// The theme it was last drawn in ([`super::sign::ThemeWatch`]): another one draws it again.
    theme_for: Option<u64>,
    /// The input not yet given to egui.
    events: Vec<egui::Event>,
    /// Where the pointer is, and where Select went down.
    pointer: Pointer,
    /// When (the frame's clock) the pointer was last given to egui, and where a hovering ray has
    /// been since without egui being told ([`HOVER_HZ`]): across and down the window, and the
    /// window's size then.
    hover_told: f64,
    hover_late: Option<([f64; 2], egui::Vec2)>,
    /// When it was drawn last (the frame's clock), and how soon egui asked to be drawn again.
    drawn_at: Option<f64>,
    again_after: f64,
    /// What its pointer lights in the design.
    lit: Vec<String>,
    /// The tools' own state while they are shown (`vr_tools`).
    tools: solidcraft_ui_egui::vr_tools::Tools,
    /// What it showed when last drawn: the Browser is let go when the window turns from it.
    shown: Option<Shows>,
    /// Its number fields offer to be changed by moving the hand (`number_scrub`), and the ones
    /// its last pass drew, with how big (points) that pass laid the window out.
    offer: bool,
    fields: Vec<ScrubField>,
    points: egui::Vec2,
    /// The number field Select went down on while it is held there ([`Held::Field`],
    /// [`Held::Scrubbing`]).
    field: Option<ScrubField>,
    /// What the hand's change does to its field from the next pass on, and whether that changed
    /// since the last pass (it is drawn again at once).
    drive: Option<ScrubDrive>,
    redraw: bool,
}

impl Panel {
    /// A window for the window's device.
    pub fn new(device: &wgpu::Device) -> Panel {
        Panel {
            ctx: egui::Context::default(),
            renderer: egui_wgpu::Renderer::new(device, FORMAT, Default::default()),
            picture: None,
            generation: 0,
            fonts_for: None,
            theme_for: None,
            events: Vec::new(),
            pointer: Pointer::default(),
            hover_told: f64::NEG_INFINITY,
            hover_late: None,
            drawn_at: None,
            again_after: 0.0,
            lit: Vec::new(),
            tools: solidcraft_ui_egui::vr_tools::Tools::default(),
            shown: None,
            offer: false,
            fields: Vec::new(),
            points: egui::Vec2::ZERO,
            field: None,
            drive: None,
            redraw: false,
        }
    }

    /// Draw it again at the next paint, due or not: what it shows changed.
    pub fn again(&mut self) {
        self.redraw = true;
    }

    /// Whether its number fields offer to be changed by moving the hand (the setting).
    pub fn offer_fields(&mut self, on: bool) {
        if self.offer != on {
            self.offer = on;
            self.redraw = true;
        }
    }

    /// The number fields its last pass drew (none while they are not offered), and how big
    /// (points) that pass laid the window out.
    pub fn fields(&self) -> (&[ScrubField], egui::Vec2) {
        (if self.offer { self.fields.as_slice() } else { &[] }, self.points)
    }

    /// The number field its last pass drew at `uv` (across and down the window, 0 to 1); none
    /// while they are not offered.
    pub fn field_over(&self, [u, v]: [f64; 2]) -> Option<&ScrubField> {
        let (fields, points) = self.fields();
        field_at(fields, Some(egui::pos2(u as f32 * points.x, v as f32 * points.y)))
    }

    /// The number field Select went down on and is still held on, before it is a click or a change
    /// ([`Held::Field`]).
    pub fn field_pressed(&self) -> Option<&ScrubField> {
        self.field.as_ref().filter(|_| matches!(self.pointer.held, Held::Field { .. }))
    }

    /// Whether Select is still held on a number field ([`Held::Field`] or [`Held::Scrubbing`]).
    pub fn holds_field(&self) -> bool {
        matches!(self.pointer.held, Held::Field { .. } | Held::Scrubbing { .. })
    }

    /// The press on a number field is a change, not a click: egui never hears of it, and letting
    /// go clicks nothing ([`Held::Scrubbing`]).
    pub fn begin_scrub(&mut self) {
        if let Held::Field { at } = self.pointer.held {
            self.pointer.held = Held::Scrubbing { at };
        }
    }

    /// What the hand's change does to its field from the next pass on (`None`: nothing). A
    /// committed one is done once, in the next pass.
    pub fn drive(&mut self, drive: Option<ScrubDrive>) {
        if self.drive != drive {
            self.drive = drive;
            self.redraw = true;
        }
    }

    /// Whether a field in the window has the keyboard's focus: keys typed on the desktop's
    /// keyboard then go to it ([`Panel::give`]).
    pub fn wants_keys(&self) -> bool {
        self.ctx.egui_wants_keyboard_input()
    }

    /// An event of the desktop's keyboard for the window's field with the focus.
    pub fn give(&mut self, event: egui::Event) {
        self.events.push(event);
    }

    /// The tools window's own state: the tool arc shows the tab chosen there.
    pub fn tools_mut(&mut self) -> &mut solidcraft_ui_egui::vr_tools::Tools {
        &mut self.tools
    }

    /// The window turns to show `shows`: what the Browser held is let go when it turns from it,
    /// and it is drawn again at once.
    fn turn(&mut self, app: &mut SolveApp, shows: Shows) {
        if self.shown == Some(shows) {
            return;
        }
        if self.shown == Some(Shows::Browser) {
            solidcraft_ui_egui::vr_pick::light(app, &mut self.lit, Vec::new());
            solidcraft_ui_egui::vr_browser::close(app);
        }
        self.shown = Some(shows);
        self.drawn_at = None;
    }

    /// The ray is at `at` (across and down the window, 0 to 1) of a window `size` points big, or
    /// off it (`None`), at `now` (seconds, the frame's clock).
    pub fn point(&mut self, at: Option<[f64; 2]>, size: egui::Vec2, now: f64) {
        // A ray that only hovers on the window: egui hears of it [`HOVER_HZ`] times a second at
        // most, and not while it stays within [`HOVER_STILL`] of where it was last told.
        if self.pointer.hovers()
            && let Some([u, v]) = at
        {
            let hz = solidcraft_vr::tune!(HOVER_HZ);
            let since = now - self.hover_told;
            let soon = hz > 0.0 && since >= 0.0 && since < 1.0 / hz;
            let still = solidcraft_vr::tune!(HOVER_STILL);
            let ray = egui::pos2(u as f32 * size.x, v as f32 * size.y);
            let rests = still > 0.0 && self.pointer.at.is_some_and(|told| f64::from(told.distance(ray)) < still);
            if soon || rests {
                self.hover_late = Some(([u, v], size));
                return;
            }
        }
        self.hover_late = None;
        self.hover_told = now;
        self.events.extend(self.pointer.point(at, size, now));
    }

    /// Select pressed (`true`) or let go on the window, at `now` (seconds, the frame's clock).
    /// Pressed on a number field the window offers (`number_scrub`), it waits there: let go
    /// before it is a change ([`Panel::begin_scrub`]), it is a click on the field.
    pub fn press(&mut self, pressed: bool, now: f64) {
        // Down where the ray is now: a hover egui was not told of yet is told first.
        if pressed && let Some((at, size)) = self.hover_late.take() {
            self.events.extend(self.pointer.point(Some(at), size, now));
        }
        if pressed && let Some(field) = field_at(self.fields().0, self.pointer.at).cloned() {
            self.field = Some(field);
            self.events.extend(self.pointer.press_field());
            return;
        }
        if !pressed {
            self.field = None;
        }
        self.events.extend(self.pointer.press(pressed, now));
    }

    /// The stick turned the wheel by `delta` points (more than nothing: the rows move down,
    /// showing those above).
    pub fn scroll(&mut self, delta: f32) {
        if delta != 0.0 && self.pointer.at.is_some() {
            self.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, delta),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }

    /// Draw the window's picture ([`Panel::picture`]) as `size` says ([`drawable`]), again where
    /// it needs to be at `now` (the frame's clock), in the fonts and style the window (`app_ctx`)
    /// has: `fonts` is its fonts' fingerprint and `theme` the theme's generation
    /// ([`super::sign::ThemeWatch`]); either changed draws it again at once. It shows what
    /// `shows` says, which its tabs change.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        rs: &egui_wgpu::RenderState,
        app_ctx: &egui::Context,
        fonts: u64,
        theme: u64,
        app: &mut SolveApp,
        size: Drawable,
        now: f64,
        shows: &mut Shows,
    ) {
        self.turn(app, *shows);
        let showing = *shows;
        self.draw(rs, app_ctx, fonts, theme, app, size, now, |ui, app, lit, tools| {
            let t = solidcraft_theme::Tokens::get();
            let rect = ui.max_rect();
            let title = rect.with_max_y(rect.top() + t.control_height + t.space_8);
            // Its tabs: the Browser and the tools share the window.
            let mut tabs = ui.new_child(
                egui::UiBuilder::new().max_rect(title.shrink2(egui::vec2(t.space_8, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            for (which, words) in [(Shows::Browser, "vr.belt_browser"), (Shows::Tools, "vr.belt_tools")] {
                let chosen = showing == which;
                let tab = tabs.selectable_label(chosen, egui::RichText::new(solidcraft_ui_text::tr(words)).size(t.font_label).color(t.form_ink));
                solidcraft_ui_egui::scenario::publish_target(&format!("vr_window_tab:{which:?}"), tab.rect);
                if tab.clicked() && !chosen {
                    *shows = which;
                }
            }
            ui.painter().hline(rect.x_range().shrink(t.space_8), title.bottom(), egui::Stroke::new(1.0, t.dialog_rule));
            let body = rect.with_min_y(title.bottom() + t.space_4).shrink2(egui::vec2(t.space_4, t.space_4));
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
            inner.set_clip_rect(body);
            match showing {
                Shows::Browser => solidcraft_ui_egui::vr_browser::show(app, &mut inner, lit),
                Shows::Tools => solidcraft_ui_egui::vr_tools::show(app, &mut inner, tools),
            }
        });
    }

    /// Draw the Options window's picture (`options`): Preferences' pages, the one `pages` keeps
    /// shown, as [`Panel::paint`] draws the belt's window.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_options(
        &mut self,
        rs: &egui_wgpu::RenderState,
        app_ctx: &egui::Context,
        fonts: u64,
        theme: u64,
        app: &mut SolveApp,
        size: Drawable,
        now: f64,
        pages: &mut solidcraft_ui_egui::vr_options::Pages,
    ) {
        self.draw(rs, app_ctx, fonts, theme, app, size, now, |ui, app, _, _| {
            solidcraft_ui_egui::vr_options::show(app, ui, pages);
        });
    }

    /// Draw the window's picture as `size` says, again where it needs to be at `now` (see
    /// [`Panel::paint`]): its frame, then what `body` puts in it (the whole window), given the app,
    /// what the pointer lights and the tools' state.
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        rs: &egui_wgpu::RenderState,
        app_ctx: &egui::Context,
        fonts: u64,
        theme: u64,
        app: &mut SolveApp,
        size: Drawable,
        now: f64,
        mut body: impl FnMut(&mut egui::Ui, &mut SolveApp, &mut Vec<String>, &mut solidcraft_ui_egui::vr_tools::Tools),
    ) {
        let px = size.pixels;
        let new_picture = self.picture.as_ref().is_none_or(|(_, s)| *s != px);
        let due = self.drawn_at.is_none_or(|at| now - at >= IDLE.min(self.again_after) || now < at);
        let restyled = self.fonts_for != Some(fonts) || self.theme_for != Some(theme);
        if !new_picture && !due && !restyled && !self.redraw && self.events.is_empty() {
            return;
        }
        if new_picture {
            let texture = rs.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("sc_vr_panel"),
                size: wgpu::Extent3d { width: px[0], height: px[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.picture = Some((texture.create_view(&wgpu::TextureViewDescriptor::default()), px));
            self.generation = self.generation.wrapping_add(1);
        }
        if self.fonts_for != Some(fonts) {
            self.ctx.set_fonts(app_ctx.fonts(|f| f.definitions().clone()));
            self.fonts_for = Some(fonts);
        }
        self.theme_for = Some(theme);
        self.ctx.set_global_style(app_ctx.global_style());
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.points);
        let mut input = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(now),
            predicted_dt: self.drawn_at.map_or(1.0 / 30.0, |at| (now - at).clamp(0.0, 0.25) as f32),
            events: std::mem::take(&mut self.events),
            focused: true,
            ..Default::default()
        };
        // The picture's pixels a point, from this pass on (a zoom factor would wait for the next).
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(size.pixels_per_point);
        // Its number fields say where they are, and the one the hand changes takes the change
        // (`ui_kit::hand_scrub`).
        hand_scrub::offer(&self.ctx, self.offer);
        hand_scrub::drive(&self.ctx, self.drive.clone().filter(|_| self.offer));
        let lit = &mut self.lit;
        let tools = &mut self.tools;
        let mut out = self.ctx.run_ui(input, |ui| {
            let t = solidcraft_theme::Tokens::get();
            let rect = ui.max_rect();
            // The window's frame, as the Browser's panel on the desktop.
            let stroke = egui::Stroke::new(1.0, t.dialog_border);
            ui.painter().rect(rect.shrink(0.5), f32::from(t.radius_xl), t.panel, stroke, egui::StrokeKind::Inside);
            body(ui, app, lit, tools);
        });
        self.fields = hand_scrub::fields(&self.ctx);
        self.points = size.points;
        self.redraw = false;
        // A committed change is done once.
        if self.drive.as_ref().is_some_and(|d| d.commit) {
            self.drive = None;
        }
        self.again_after = out.viewport_output.get(&egui::ViewportId::ROOT).map_or(IDLE, |v| v.repaint_delay.as_secs_f64());
        self.drawn_at = Some(now);
        let primitives = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        for (id, images) in &out.textures_delta.set {
            for image in images {
                self.renderer.update_texture(&rs.device, &rs.queue, *id, image);
            }
        }
        let Some((view, _)) = self.picture.as_ref() else { return };
        let screen_desc = egui_wgpu::ScreenDescriptor { size_in_pixels: px, pixels_per_point: out.pixels_per_point };
        let mut encoder = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sc_vr_panel") });
        let uploads = self.renderer.update_buffers(&rs.device, &rs.queue, &mut encoder, &primitives, &screen_desc);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("sc_vr_panel"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            self.renderer.render(&mut pass, &primitives, &screen_desc);
        }
        rs.queue.submit(uploads.into_iter().chain([encoder.finish()]));
        for id in &out.textures_delta.free {
            self.renderer.free_texture(id);
        }
        // Handled: egui checks nothing is left unapplied.
        out.textures_delta.clear();
    }

    /// The window's picture as last drawn ([`Panel::paint`]); none before it first is.
    pub fn picture(&self) -> Option<&wgpu::TextureView> {
        self.picture.as_ref().map(|(view, _)| view)
    }

    /// The window closed: Select held on it lets go, the pointer leaves it, what it lit goes
    /// out and what the Browser in it held (a drag over its eyes) ends.
    pub fn close(&mut self, app: &mut SolveApp) {
        self.events.extend(self.pointer.gone());
        // A number held or being changed lets go, as it is (what the hand set is in its field).
        self.field = None;
        self.drive = None;
        solidcraft_ui_egui::vr_pick::light(app, &mut self.lit, Vec::new());
        // Only the window that shows the Browser holds it (the Options window never does).
        if self.shown == Some(Shows::Browser) {
            solidcraft_ui_egui::vr_browser::close(app);
        }
        // Opened again, it is drawn at once, showing what it is opened to.
        self.shown = None;
    }
}

/// The window's pointer: where egui was told it is, and what Select held on the window does.
///
/// Select going down is not told to egui at once: the press waits ([`Held::Waiting`]), the
/// pointer staying where it went down while the ray shakes within [`STEADY`] of it, so the shake
/// of pulling the trigger is neither a drag nor a miss. Then, whichever comes first:
///
/// - let go there: a click where it went down (egui is told of the press and the release);
/// - the ray past [`STEADY`], more up or down than sideways: a scroll ([`Held::Scrolling`]): what
///   is under the pointer moves with the ray, as a page dragged on a phone, and egui is never
///   told of the press, so nothing is clicked or dragged and letting go clicks nothing;
/// - the ray past [`STEADY`], more sideways: a drag ([`Held::Dragging`]): egui is told of the
///   press where it went down and the pointer follows the ray, so a slider moves with it;
/// - held still for [`HOLD`]: a press ([`Held::Pressed`]) of what is under the pointer, as a
///   long press on a phone; moved past [`STEADY`] after that, it drags it whichever way (the
///   Browser's eyes swept down a column, a row dragged).
///
/// On a number field the window offers to the hand (`number_scrub`) the press waits on the field
/// instead ([`Held::Field`]), whatever the ray does: let go there, it is a click on it; the hand's
/// change begun, egui never hears of it ([`Held::Scrubbing`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pointer {
    /// Where egui was told the pointer is (points); `None` while no ray is on the window.
    at: Option<egui::Pos2>,
    held: Held,
}

/// What Select held on the window is doing ([`Pointer`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Held {
    /// Not held on the window.
    #[default]
    Up,
    /// Went down `at` (points) at `since` (seconds), egui not told yet.
    Waiting { at: egui::Pos2, since: f64 },
    /// egui was told of the press `at`: the pointer stays there while the ray is within
    /// [`STEADY`] of it.
    Pressed { at: egui::Pos2 },
    /// egui was told of the press and the pointer follows the ray; `last` is where the pointer
    /// last was on the window (where it lets go when the ray is off it).
    Dragging { last: egui::Pos2 },
    /// A scroll of what is under the pointer, which stays `at` (where Select went down); `last`
    /// is how far down the window the ray was last (`None` while it is off the window).
    Scrolling { at: egui::Pos2, last: Option<f32> },
    /// Went down `at` on a number field the hand may change (`number_scrub`), egui not told yet:
    /// the pointer stays over the field whatever the ray does. Let go, it is a click there; the
    /// hand's change begun, it is [`Held::Scrubbing`].
    Field { at: egui::Pos2 },
    /// The hand changes the field it went down on `at`: egui never hears of the press, the
    /// pointer stays over the field, and letting go clicks nothing.
    Scrubbing { at: egui::Pos2 },
}

/// The number field among `fields` under the pointer at `at` (none while it is off the window).
fn field_at(fields: &[ScrubField], at: Option<egui::Pos2>) -> Option<&ScrubField> {
    let at = at?;
    fields.iter().find(|f| f.rect.contains(at))
}

/// Select pressed or let go `at`, as egui is told.
fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
}

/// What is under the pointer scrolled by `down` points (more than nothing: it moves down, as the
/// ray did), as egui is told: a touch begun and moved (a trackpad's), so egui moves it at once
/// rather than smoothing it out as a wheel's notches.
fn scrolled(down: f32) -> [egui::Event; 2] {
    let wheel = |phase, delta| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        phase,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    };
    [wheel(egui::TouchPhase::Start, egui::Vec2::ZERO), wheel(egui::TouchPhase::Move, egui::vec2(0.0, down))]
}

/// Whether a press that went down `at` and whose ray is now at `ray` has left [`STEADY`], and if
/// so whether it scrolls (`Some(true)`: more up or down than sideways) or drags (`Some(false)`).
/// `None` while it is still a click.
fn steered(at: egui::Pos2, ray: egui::Pos2) -> Option<bool> {
    let moved = ray - at;
    (moved.length() >= STEADY).then(|| moved.y.abs() >= moved.x.abs())
}

impl Pointer {
    /// Whether the pointer only hovers on the window: on it, Select not held there.
    fn hovers(&self) -> bool {
        self.held == Held::Up && self.at.is_some()
    }

    /// The pointer told to be at `pos` (`None`: gone), when it is not there already.
    fn say(&mut self, pos: Option<egui::Pos2>) -> Option<egui::Event> {
        if pos == self.at {
            return None;
        }
        self.at = pos;
        Some(match pos {
            Some(pos) => egui::Event::PointerMoved(pos),
            None => egui::Event::PointerGone,
        })
    }

    /// The ray is at `at` (across and down the window, 0 to 1) of a window `size` points big, or
    /// off it (`None`; a place that is not a number is off it too), at `now` (seconds). What to
    /// tell egui, in order: nothing when the pointer stays where it was.
    fn point(&mut self, at: Option<[f64; 2]>, size: egui::Vec2, now: f64) -> Vec<egui::Event> {
        let ray = at.map(|[u, v]| egui::pos2(u as f32 * size.x, v as f32 * size.y)).filter(|p| p.x.is_finite() && p.y.is_finite());
        let mut out = Vec::new();
        let pos = match (self.held, ray) {
            // On a number field held by the hand: the pointer stays over it.
            (Held::Field { at } | Held::Scrubbing { at }, _) => Some(at),
            (Held::Up, ray) => ray,
            (Held::Waiting { .. } | Held::Pressed { .. }, None) => None,
            (Held::Waiting { at, since }, Some(ray)) => match steered(at, ray) {
                Some(true) => {
                    // A scroll: the pointer stays where Select went down, over what it scrolls,
                    // and what is under it moves as far as the ray already has.
                    self.held = Held::Scrolling { at, last: Some(ray.y) };
                    out.extend(self.say(Some(at)));
                    out.extend(scrolled(ray.y - at.y));
                    return out;
                }
                Some(false) => {
                    // A drag: pressed where Select went down, then the pointer follows the ray.
                    out.extend(self.say(Some(at)));
                    out.push(button(at, true));
                    self.held = Held::Dragging { last: ray };
                    Some(ray)
                }
                None if now - since >= HOLD => {
                    out.extend(self.say(Some(at)));
                    out.push(button(at, true));
                    self.held = Held::Pressed { at };
                    Some(at)
                }
                None => Some(at),
            },
            (Held::Pressed { at }, Some(ray)) if ray.distance(at) < STEADY => Some(at),
            (Held::Pressed { .. }, Some(ray)) => {
                self.held = Held::Dragging { last: ray };
                Some(ray)
            }
            (Held::Dragging { .. }, None) => None,
            (Held::Dragging { .. }, Some(ray)) => {
                self.held = Held::Dragging { last: ray };
                Some(ray)
            }
            (Held::Scrolling { at, last }, ray) => {
                // The pointer stays over what it scrolls; the ray coming back on the window
                // scrolls from where it came back, without a jump.
                if let (Some(last), Some(ray)) = (last, ray)
                    && ray.y != last
                {
                    out.extend(scrolled(ray.y - last));
                }
                self.held = Held::Scrolling { at, last: ray.map(|r| r.y) };
                return out;
            }
        };
        out.extend(self.say(pos));
        out
    }

    /// Select pressed (`true`) or let go at `now` (seconds): what to tell egui, in order. A press
    /// with the ray off the window holds nothing. Let go: a press still waiting is a click where
    /// it went down (none when the ray has left the window), a press or a drag lets go where the
    /// pointer is (where it last was on the window, when the ray is off it), a scroll clicks
    /// nothing.
    fn press(&mut self, pressed: bool, now: f64) -> Vec<egui::Event> {
        let held = std::mem::take(&mut self.held);
        if pressed {
            if let Some(at) = self.at {
                self.held = Held::Waiting { at, since: now };
            }
            return Vec::new();
        }
        match held {
            Held::Waiting { at, .. } if self.at.is_some() => vec![button(at, true), button(at, false)],
            // A press on a number field let go before it was a change: a click on the field.
            Held::Field { at } => vec![button(at, true), button(at, false)],
            Held::Pressed { at } => vec![button(self.at.unwrap_or(at), false)],
            Held::Dragging { last } => vec![button(self.at.unwrap_or(last), false)],
            Held::Up | Held::Waiting { .. } | Held::Scrolling { .. } | Held::Scrubbing { .. } => Vec::new(),
        }
    }

    /// Select pressed on a number field the hand may change ([`Held::Field`]), the pointer on
    /// it: egui is told nothing yet, and the pointer stays there. Nothing held where the pointer
    /// is off the window.
    fn press_field(&mut self) -> Vec<egui::Event> {
        self.held = self.at.map_or(Held::Up, |at| Held::Field { at });
        Vec::new()
    }

    /// The window closed: what to tell egui, in order. A press egui was told of lets go first
    /// (where the pointer is, else where it last was), so nothing in the window stays pressed; a
    /// press still waiting or a scroll clicks nothing. Then the pointer is gone. Nothing when the
    /// pointer was off it and nothing was held.
    fn gone(&mut self) -> Vec<egui::Event> {
        let mut out = Vec::new();
        match std::mem::take(&mut self.held) {
            Held::Pressed { at } => out.push(button(self.at.unwrap_or(at), false)),
            Held::Dragging { last } => out.push(button(self.at.unwrap_or(last), false)),
            Held::Up | Held::Waiting { .. } | Held::Scrolling { .. } | Held::Field { .. } | Held::Scrubbing { .. } => {}
        }
        if self.at.take().is_some() {
            out.push(egui::Event::PointerGone);
        }
        out
    }
}

/// What the window's button does when the hands pressing Select on it go from `before` to `now`
/// (left first): down when the first hand presses, up when the last one lets go, nothing while
/// another hand still holds it (two hands are one pointer's one button).
pub fn button_change(before: [bool; 2], now: [bool; 2]) -> Option<bool> {
    let (was, is) = (before.iter().any(|p| *p), now.iter().any(|p| *p));
    (was != is).then_some(is)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's size in points in these tests (powers of two: places on it are exact).
    const SIZE: egui::Vec2 = egui::vec2(256.0, 512.0);

    /// The pointer moved to (`x`, `y`), as egui is told.
    fn moved(x: f32, y: f32) -> egui::Event {
        egui::Event::PointerMoved(egui::pos2(x, y))
    }

    /// Select pressed or let go at (`x`, `y`), as egui is told.
    fn pushed(x: f32, y: f32, pressed: bool) -> egui::Event {
        button(egui::pos2(x, y), pressed)
    }

    /// A click at (`x`, `y`): pressed and let go there, as egui is told.
    fn click(x: f32, y: f32) -> Vec<egui::Event> {
        vec![pushed(x, y, true), pushed(x, y, false)]
    }

    /// What is under the pointer scrolled `down` points, as egui is told.
    fn scroll(down: f32) -> Vec<egui::Event> {
        scrolled(down).to_vec()
    }

    /// Where the ray is on the window, `x` and `y` points from its top left corner.
    fn on(x: f32, y: f32) -> Option<[f64; 2]> {
        Some([f64::from(x / SIZE.x), f64::from(y / SIZE.y)])
    }

    /// Nothing for egui.
    const NOTHING: Vec<egui::Event> = Vec::new();

    /// The pointer follows the ray across the window, saying nothing while the ray stays put.
    #[test]
    fn the_pointer_follows_the_ray_across_the_window() {
        let mut p = Pointer::default();
        assert_eq!(p.point(Some([0.5, 0.5]), SIZE, 0.0), [moved(128.0, 256.0)]);
        assert_eq!(p.point(Some([0.5, 0.5]), SIZE, 0.0), NOTHING, "nothing new");
        assert_eq!(p.point(on(10.0, 20.0), SIZE, 0.0), [moved(10.0, 20.0)]);
    }

    /// Pressed, the pointer stays where Select went down while the ray shakes within
    /// [`STEADY`], and egui hears of nothing until it is let go: then it is a click where it went
    /// down, so it lands where it was aimed.
    #[test]
    fn a_shaky_click_lands_where_select_went_down() {
        let mut p = Pointer::default();
        p.point(on(100.0, 100.0), SIZE, 0.0);
        assert_eq!(p.press(true, 0.0), NOTHING, "not told yet: it may be a scroll");
        for (x, y) in [(110.0, 100.0), (100.0, 117.0), (88.0, 90.0), (112.0, 112.0)] {
            assert_eq!(p.point(on(x, y), SIZE, 0.1), NOTHING, "{x} {y}: held at the press");
        }
        assert_eq!(p.press(false, 0.2), click(100.0, 100.0));
        assert_eq!(p.point(on(105.0, 100.0), SIZE, 0.3), [moved(105.0, 100.0)], "let go: it follows again at once");
    }

    /// Past [`STEADY`] sideways from where Select went down, the press is a drag: egui is told of
    /// the press where it went down, the pointer follows the ray from then on (a slider moves
    /// with it), even back near where it went down, and lets go where the ray is.
    #[test]
    fn a_press_moved_sideways_past_steady_drags_what_is_under_it() {
        let mut p = Pointer::default();
        p.point(on(100.0, 100.0), SIZE, 0.0);
        p.press(true, 0.0);
        assert_eq!(p.point(on(119.0, 105.0), SIZE, 0.1), [pushed(100.0, 100.0, true), moved(119.0, 105.0)], "past the steady distance");
        assert_eq!(p.point(on(101.0, 100.0), SIZE, 0.2), [moved(101.0, 100.0)], "and back: still following");
        assert_eq!(p.point(on(140.0, 160.0), SIZE, 0.3), [moved(140.0, 160.0)], "a drag goes any way once begun");
        assert_eq!(p.press(false, 0.4), [pushed(140.0, 160.0, false)]);
    }

    /// Past [`STEADY`] up or down from where Select went down, the press scrolls: what is under
    /// the pointer moves with the ray, as far as it has moved and then by each move of it, the
    /// pointer staying over it; egui never hears of the press, so letting go clicks nothing and
    /// nothing is dragged. Then the pointer follows the ray again.
    #[test]
    fn a_press_moved_up_or_down_past_steady_scrolls_and_clicks_nothing() {
        let mut p = Pointer::default();
        p.point(on(100.0, 100.0), SIZE, 0.0);
        p.press(true, 0.0);
        assert_eq!(p.point(on(110.0, 90.0), SIZE, 0.05), NOTHING, "within the steady distance");
        assert_eq!(p.point(on(105.0, 120.0), SIZE, 0.1), scroll(20.0), "down past it: a scroll by all of the way");
        assert_eq!(p.point(on(140.0, 150.0), SIZE, 0.2), scroll(30.0), "then by each move; sideways moves none");
        assert_eq!(p.point(on(140.0, 150.0), SIZE, 0.3), NOTHING, "still");
        assert_eq!(p.point(on(140.0, 60.0), SIZE, 0.4), scroll(-90.0), "up: the other way");
        assert_eq!(p.at, Some(egui::pos2(100.0, 100.0)), "the pointer stays over what it scrolls");
        assert_eq!(p.press(false, 0.5), NOTHING, "no click, no release of a press egui never had");
        assert_eq!(p.point(on(140.0, 60.0), SIZE, 0.6), [moved(140.0, 60.0)]);
        // Straight up from the press, held a while first but moved before the hold was over.
        p.press(true, 1.0);
        assert_eq!(p.point(on(140.0, 30.0), SIZE, 1.3), scroll(-30.0));
        // The ray off the window and back: no jump for the way it went off it.
        assert_eq!(p.point(None, SIZE, 1.4), NOTHING, "the pointer stays over what it scrolls");
        assert_eq!(p.point(on(140.0, 200.0), SIZE, 1.5), NOTHING, "back: scrolled from here on");
        assert_eq!(p.point(on(140.0, 210.0), SIZE, 1.6), scroll(10.0));
        assert_eq!(p.gone(), [egui::Event::PointerGone], "closed mid scroll: nothing to let go of");
    }

    /// Which way a press that left [`STEADY`] goes: up or down (or as much as sideways) scrolls,
    /// more sideways drags; within it, neither.
    #[test]
    fn a_press_scrolls_up_or_down_and_drags_sideways() {
        let at = egui::pos2(50.0, 50.0);
        for (x, y, way) in [
            (50.0, 50.0 + STEADY, Some(true)),
            (50.0, 50.0 - STEADY, Some(true)),
            (50.0 + 20.0, 50.0 + 20.0, Some(true)),
            (50.0 - STEADY, 50.0, Some(false)),
            (50.0 + 30.0, 50.0 - 29.0, Some(false)),
            (50.0 + 10.0, 50.0 + 10.0, None),
            (50.0, 50.0 + STEADY - 0.5, None),
        ] {
            assert_eq!(steered(at, egui::pos2(x, y)), way, "{x} {y}");
        }
    }

    /// Select held still for [`HOLD`] is a press egui is told of (a long press): moved after
    /// that, even up or down, it drags what is under it (the Browser's eyes swept down a column)
    /// instead of scrolling. Let go without moving, it is still a click.
    #[test]
    fn a_press_held_still_is_pressed_and_then_drags_any_way() {
        let mut p = Pointer::default();
        p.point(on(100.0, 100.0), SIZE, 0.0);
        p.press(true, 0.0);
        assert_eq!(p.point(on(102.0, 101.0), SIZE, HOLD * 0.5), NOTHING);
        assert_eq!(p.point(on(102.0, 101.0), SIZE, HOLD), [pushed(100.0, 100.0, true)], "held long enough: pressed where it went down");
        assert_eq!(p.point(on(104.0, 110.0), SIZE, HOLD + 0.1), NOTHING, "within the steady distance: held there");
        assert_eq!(p.point(on(100.0, 140.0), SIZE, HOLD + 0.2), [moved(100.0, 140.0)], "down past it: a drag, not a scroll");
        assert_eq!(p.press(false, HOLD + 0.3), [pushed(100.0, 140.0, false)]);
        // Held and let go still: the press, then its release, where it went down.
        p.point(on(20.0, 20.0), SIZE, 2.0);
        p.press(true, 2.0);
        assert_eq!(p.point(on(20.0, 20.0), SIZE, 2.0 + HOLD), [pushed(20.0, 20.0, true)]);
        assert_eq!(p.press(false, 2.5 + HOLD), [pushed(20.0, 20.0, false)]);
    }

    /// Off the window the pointer is gone (said once); a press there tells egui nothing and holds
    /// nothing, so the ray coming back is followed at once.
    #[test]
    fn a_press_off_the_window_holds_nothing() {
        let mut p = Pointer::default();
        assert_eq!(p.point(None, SIZE, 0.0), NOTHING, "never on it: nothing to say");
        p.point(on(50.0, 50.0), SIZE, 0.0);
        assert_eq!(p.point(None, SIZE, 0.0), [egui::Event::PointerGone]);
        assert_eq!(p.point(None, SIZE, 0.0), NOTHING, "said once");
        assert_eq!(p.press(true, 0.0), NOTHING);
        assert_eq!(p.point(on(52.0, 50.0), SIZE, 0.0), [moved(52.0, 50.0)], "not held at a press that was not on it");
        // Pressed on it, off and back near the press: held there again.
        p.press(true, 0.0);
        p.point(None, SIZE, 0.1);
        assert_eq!(p.point(on(60.0, 50.0), SIZE, 0.2), [moved(52.0, 50.0)], "back within the steady distance");
        // Off again and let go there: no click.
        p.point(None, SIZE, 0.25);
        assert_eq!(p.press(false, 0.3), NOTHING, "let go off the window: no click");
    }

    /// A place on the window or a window size that is not a number is off the window: egui is
    /// never told of a pointer at no place.
    #[test]
    fn a_ray_or_size_that_is_not_a_number_is_off_the_window() {
        let mut p = Pointer::default();
        p.point(on(50.0, 50.0), SIZE, 0.0);
        assert_eq!(p.point(Some([f64::NAN, 0.5]), SIZE, 0.0), [egui::Event::PointerGone]);
        for (at, size) in [
            (Some([0.5, f64::INFINITY]), SIZE),
            (Some([f64::NAN; 2]), SIZE),
            (Some([0.5, 0.5]), egui::vec2(f32::NAN, 10.0)),
            (Some([0.5, 0.5]), egui::vec2(f32::INFINITY, 10.0)),
            (Some([1e300, 0.5]), SIZE),
        ] {
            assert_eq!(p.point(at, size, 0.0), NOTHING, "{at:?} {size:?}: still off");
            assert_eq!(p.at, None);
        }
        assert_eq!(p.press(true, 0.0), NOTHING);
    }

    /// The window as wide as the setting allows (600 points, 968 tall: 2420 pixels at
    /// [`PIXELS_PER_POINT`]) is drawn at fewer pixels a point, its picture within
    /// [`MAX_PIXELS`] and of the window's shape, and egui lays out as many points as the window
    /// has: a ray at the middle of the board is the pointer at the middle of what egui drew. A
    /// window that fits keeps [`PIXELS_PER_POINT`].
    #[test]
    fn the_widest_browser_window_keeps_its_shape_and_its_pointer() {
        let ratio = crate::belt::WINDOW_RATIO as f32;
        for width in (200..=600).step_by(10).map(|w| w as f32) {
            let size = egui::vec2(width, width / ratio);
            let d = drawable(size);
            assert!(d.pixels.iter().all(|p| (16..=2048).contains(p)), "{width}: {:?}", d.pixels);
            let ppp = d.pixels_per_point;
            assert!(ppp > 0.0 && ppp <= PIXELS_PER_POINT, "{width}: {ppp}");
            // What egui lays out is the picture at its pixels a point, within a pixel of the
            // window asked for.
            assert!((d.points.x * ppp - d.pixels[0] as f32).abs() < 1e-3 && (d.points.y * ppp - d.pixels[1] as f32).abs() < 1e-3, "{width}");
            assert!((d.points - size).abs().max_elem() <= 1.0 / ppp, "{width}: {:?} for {size:?}", d.points);
            // The picture has the window's shape (the board is drawn from it), within a pixel.
            let picture = d.pixels[0] as f32 / d.pixels[1] as f32;
            assert!((picture - ratio).abs() < 2.0 / d.pixels[1] as f32, "{width}: {picture}");
            // The middle of the board is the middle of the laid-out window.
            let mut p = Pointer::default();
            assert_eq!(p.point(Some([0.5, 0.5]), d.points, 0.0), [moved(d.points.x * 0.5, d.points.y * 0.5)], "{width}");
        }
        let widest = drawable(egui::vec2(600.0, 600.0 / ratio));
        assert_eq!(widest.pixels[1], 2048, "as tall as a picture may be");
        assert!(widest.pixels_per_point < PIXELS_PER_POINT);
        let usual = drawable(egui::vec2(300.0, 300.0 / ratio));
        assert_eq!(usual.pixels_per_point, PIXELS_PER_POINT, "a window that fits is drawn as ever");
        assert_eq!(usual.pixels, [750, 1210]);
    }

    /// A window size that is not a number, none, or a huge one still makes a picture the GPU
    /// can make, at a pixels-a-point that is a number.
    #[test]
    fn a_window_size_that_is_not_one_makes_a_picture_still() {
        for size in
            [egui::vec2(f32::NAN, 10.0), egui::vec2(0.0, 0.0), egui::vec2(-5.0, 300.0), egui::vec2(f32::INFINITY, 1.0), egui::vec2(1e30, 1e30)]
        {
            let d = drawable(size);
            assert!(d.pixels.iter().all(|p| (16..=2048).contains(p)), "{size:?}: {:?}", d.pixels);
            assert!(d.pixels_per_point.is_finite() && d.pixels_per_point > 0.0, "{size:?}");
            assert!(d.points.x.is_finite() && d.points.y.is_finite(), "{size:?}");
        }
    }

    /// The window closing while a press egui was told of is held on it lets go first, then the
    /// pointer goes, so nothing in it stays pressed; Select let go later says nothing more. A
    /// press still waiting clicks nothing. Closing with nothing held only takes the pointer away,
    /// and closing again says nothing.
    #[test]
    fn closing_the_window_mid_press_lets_go_before_the_pointer_goes() {
        let mut p = Pointer::default();
        p.point(on(100.0, 100.0), SIZE, 0.0);
        p.press(true, 0.0);
        p.point(on(100.0, 100.0), SIZE, HOLD);
        assert_eq!(p.gone(), [pushed(100.0, 100.0, false), egui::Event::PointerGone]);
        assert_eq!(p.press(false, 1.0), NOTHING, "let go once only");
        assert!(p.gone().is_empty(), "said once");
        // Dragged past the steady distance: it lets go where the pointer is.
        p.point(on(50.0, 50.0), SIZE, 2.0);
        p.press(true, 2.0);
        p.point(on(150.0, 50.0), SIZE, 2.1);
        assert_eq!(p.gone(), [pushed(150.0, 50.0, false), egui::Event::PointerGone]);
        // The ray went off it while held: it lets go where it was pressed; the pointer was
        // already said to be gone.
        p.point(on(60.0, 60.0), SIZE, 3.0);
        p.press(true, 3.0);
        p.point(on(60.0, 60.0), SIZE, 3.0 + HOLD);
        p.point(None, SIZE, 3.5 + HOLD);
        assert_eq!(p.gone(), [pushed(60.0, 60.0, false)]);
        // A press still waiting: egui never heard of it.
        p.point(on(70.0, 70.0), SIZE, 5.0);
        p.press(true, 5.0);
        assert_eq!(p.gone(), [egui::Event::PointerGone]);
        assert_eq!(p.press(false, 5.1), NOTHING, "and no click after");
        // Nothing held.
        p.point(on(10.0, 10.0), SIZE, 6.0);
        assert_eq!(p.gone(), [egui::Event::PointerGone]);
    }

    /// A press on a number field the hand may change waits there whatever the ray does (the hand
    /// moving sideways moves it), egui hearing nothing: let go before the change begins, it is a
    /// click where it went down, so a click on a number still focuses it; begun, letting go
    /// clicks nothing and nothing was dragged or selected. Closed meanwhile, nothing is let go
    /// that egui never had.
    #[test]
    fn a_press_on_a_number_field_is_a_click_or_a_change() {
        let mut p = Pointer::default();
        p.point(on(100.0, 100.0), SIZE, 0.0);
        assert_eq!(p.press_field(), NOTHING);
        for (x, y) in [(140.0, 100.0), (30.0, 101.0), (100.0, 200.0)] {
            assert_eq!(p.point(on(x, y), SIZE, 0.1), NOTHING, "{x} {y}: held on the field");
        }
        assert_eq!(p.point(None, SIZE, 0.15), NOTHING, "off the window too");
        assert_eq!(p.press(false, 0.2), click(100.0, 100.0), "a click on the field");
        assert_eq!(p.point(on(105.0, 100.0), SIZE, 0.3), [moved(105.0, 100.0)], "followed again");
        // Begun: nothing for egui, ever.
        p.press_field();
        p.held = match p.held {
            Held::Field { at } => Held::Scrubbing { at },
            other => other,
        };
        assert_eq!(p.point(on(200.0, 300.0), SIZE, 0.5), NOTHING);
        assert_eq!(p.press(false, 0.6), NOTHING, "no click, no drag");
        // Closed while held: only the pointer goes.
        p.press_field();
        assert_eq!(p.gone(), [egui::Event::PointerGone]);
        // A press with the pointer off the window holds nothing.
        assert_eq!(p.press_field(), NOTHING);
        assert_eq!(p.held, Held::Up);
    }

    /// The field under the pointer: the one whose rect holds it, none off the window or between
    /// fields.
    #[test]
    fn the_field_pressed_is_the_one_under_the_pointer() {
        use solidcraft_ui_egui::ui_kit::hand_scrub::ScrubKind;
        let field = |label: &str, y: f32| ScrubField {
            id: egui::Id::unique(label),
            rect: egui::Rect::from_min_size(egui::pos2(100.0, y), egui::vec2(150.0, 28.0)),
            label: label.into(),
            kind: ScrubKind::Formula,
            count: None,
            stops_at_zero: false,
        };
        let fields = [field("Length", 40.0), field("Angle", 80.0)];
        assert_eq!(field_at(&fields, Some(egui::pos2(120.0, 90.0))).map(|f| f.label.as_str()), Some("Angle"));
        assert_eq!(field_at(&fields, Some(egui::pos2(120.0, 50.0))).map(|f| f.label.as_str()), Some("Length"));
        assert!(field_at(&fields, Some(egui::pos2(120.0, 72.0))).is_none(), "between them");
        assert!(field_at(&fields, Some(egui::pos2(20.0, 50.0))).is_none(), "on the label");
        assert!(field_at(&fields, None).is_none());
        assert!(field_at(&[], Some(egui::pos2(120.0, 50.0))).is_none());
    }

    /// Two hands pressing Select on the window are one button: down when the first presses, up
    /// only when the last lets go, nothing when one hand hands over to the other.
    #[test]
    fn two_hands_on_the_window_press_one_button() {
        let (f, t) = (false, true);
        assert_eq!(button_change([f, f], [t, f]), Some(true));
        assert_eq!(button_change([t, f], [t, t]), None, "the second hand adds no press");
        assert_eq!(button_change([t, t], [f, t]), None, "one still holds it");
        assert_eq!(button_change([f, t], [f, f]), Some(false), "the last lets go");
        assert_eq!(button_change([t, f], [f, t]), None, "handed over in one frame");
        assert_eq!(button_change([f, f], [t, t]), Some(true), "both at once: one press");
        assert_eq!(button_change([t, t], [f, f]), Some(false));
        assert_eq!(button_change([f, f], [f, f]), None);
    }
}
