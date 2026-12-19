//! The Options window (docs/vr.md): SolidCraft's Preferences pages (`vr_options`) in a window of
//! their own, opened by the belt's Options. It is put in front of the user when it opens, facing
//! them at a comfortable distance to read, and stays there in the room until its Close dot
//! closes it; Options taken again brings it back in front. The controls under it move it, and its
//! corners resize it ([`window_frame`]). The ray is its pointer and Select its button, as on the
//! belt's window: it is a second [`Panel`].

use egui_wgpu::wgpu;
use solidcraft_ui_egui::SolveApp;
use solidcraft_xr::input::Button;

use super::belt::{Belt, BeltPlace};
use super::panel::{self, Panel};
use super::window_frame::{self, Frame, On, Ray, Surface};

/// The window's size in points (what egui lays out): the page list, every page in it without
/// scrolling, and a Preferences page beside it. Drawn at the belt window's pixels a point, within
/// its most pixels a side ([`panel::drawable`]): 1800 × 1350 pixels.
pub const POINTS: egui::Vec2 = egui::vec2(720.0, 540.0);

/// How big a point of the window is in the room (metres): at [`DISTANCE`] its words look about
/// as big as the belt's window's from where that stands (a little smaller: it is read straight
/// on). The window is then about 0.61 by 0.46 m, some 50° across.
pub const POINT: f64 = 0.00085;

/// The window's size in points while it shows the context menu (`context_menu`): a list of a
/// few settings, about 0.36 by 0.44 m.
pub const CONTEXT_POINTS: egui::Vec2 = egui::vec2(420.0, 520.0);

/// How far to the left of straight ahead the context menu stands (radians): beside what it is
/// about, not over it.
pub const CONTEXT_LEFT: f64 = 0.55;

/// How far in front of the eyes the window's middle stands, along the floor (metres).
pub const DISTANCE: f64 = 0.65;

/// How far below the eyes the window's middle stands (metres): the eyes a little down, as they
/// read most easily.
pub const BELOW: f64 = 0.12;

/// How far below the eyes the window's middle stands with the belt at the top (metres): lower,
/// so its top edge (about 2° above the level of the eyes, at 0.65 m) stays well below the belt's
/// box (some 13 to 23° up) and the open group's items hanging from it; its middle 17° down, where
/// the eyes read most easily.
pub const BELOW_TOP: f64 = 0.2;

/// How far below the eyes a window put in front of the user stands, with the belt at `at`.
pub fn below(at: BeltPlace) -> f64 {
    match at {
        BeltPlace::Top => BELOW_TOP,
        BeltPlace::Bottom => BELOW,
    }
}

/// What a ray reaches and how far along it, for [`nearest`].
type Hit<T> = Option<(T, f64)>;

/// `a` − `b`.
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] - b[k])
}

/// `a` · `b`.
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `a` × `b`.
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `v` made a unit vector, `None` when it has no length or is not a number.
fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let l = dot(v, v).sqrt();
    (l > 1e-9 && l.is_finite()).then(|| v.map(|x| x / l))
}

/// Where the window stands in the room: its middle, its right and its up (unit vectors, its face
/// toward the user), and its size (metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub middle: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub width: f64,
    pub height: f64,
}

impl Place {
    /// In front of the head at `head` looking down `back`'s opposite: [`DISTANCE`] ahead along the
    /// floor and [`BELOW`] the eyes, its face turned to the eyes (tilted back as much as it stands
    /// below them), its long side level, `size` points big at [`POINT`] a point. `None` where the
    /// head looks straight up or down, or a number is not one. The windows are put in front by
    /// [`Place::in_front_of_belt`] now; this stays for the tests of the place.
    #[cfg(test)]
    pub fn in_front(head: [f64; 3], back: [f64; 3], size: egui::Vec2) -> Option<Place> {
        Place::in_front_below(head, back, [f64::from(size.x) * POINT, f64::from(size.y) * POINT], BELOW)
    }

    /// In front of the head at `head` looking down `back`'s opposite, `size` metres across and up,
    /// with the belt at `at`: as [`Place::in_front`], but as far below the eyes as [`below`] says,
    /// clear of the belt.
    pub fn in_front_of_belt(head: [f64; 3], back: [f64; 3], size: [f64; 2], at: BeltPlace) -> Option<Place> {
        Place::in_front_below(head, back, size, below(at))
    }

    /// [`DISTANCE`] in front of the head at `head` looking down `back`'s opposite and `drop` below
    /// the eyes (metres), its face turned to the eyes, `size` metres across and up.
    fn in_front_below(head: [f64; 3], back: [f64; 3], size: [f64; 2], drop: f64) -> Option<Place> {
        let ahead = unit([-back[0], 0.0, -back[2]])?;
        let middle = [head[0] + ahead[0] * DISTANCE, head[1] - drop, head[2] + ahead[2] * DISTANCE];
        Place::facing(head, middle, size)
    }

    /// A window `size` metres across and up whose middle stands at `middle`, its face turned to
    /// the eyes at `head`, its long side level (upright: it tilts back or forward as it stands
    /// below or above the eyes, and never leans to a side). `None` straight above or below the
    /// head, or where a number is not one.
    pub fn facing(head: [f64; 3], middle: [f64; 3], size: [f64; 2]) -> Option<Place> {
        let toward = unit(sub(head, middle))?;
        let right = unit(cross([0.0, 1.0, 0.0], toward))?;
        let up = cross(toward, right);
        let [width, height] = size;
        let numbers = middle.iter().chain(&up).all(|v| v.is_finite()) && width.is_finite() && height.is_finite();
        (numbers && width > 0.0 && height > 0.0).then_some(Place { middle, right, up, width, height })
    }

    /// A window `size` metres across and up whose middle stands at `middle`, turned about the
    /// vertical to face the head at `head`, its face tilted `tilt` up from upright (radians), its
    /// long side level. `None` straight above or below the head, or where a number is not one.
    pub fn upright(head: [f64; 3], middle: [f64; 3], size: [f64; 2], tilt: f64) -> Option<Place> {
        let ahead = unit([head[0] - middle[0], 0.0, head[2] - middle[2]])?;
        let right = unit(cross([0.0, 1.0, 0.0], ahead))?;
        let (sin, cos) = tilt.clamp(-1.4, 1.4).sin_cos();
        let normal = [ahead[0] * cos, sin, ahead[2] * cos];
        let up = cross(normal, right);
        let [width, height] = size;
        let numbers = middle.iter().chain(&up).all(|v| v.is_finite()) && width.is_finite() && height.is_finite();
        (numbers && width > 0.0 && height > 0.0).then_some(Place { middle, right, up, width, height })
    }

    /// The way its face looks: toward the user (a unit vector).
    pub fn normal(&self) -> [f64; 3] {
        cross(self.right, self.up)
    }

    /// Where the ray from `origin` along unit `dir` meets the window's plane: across and down it
    /// (0 to 1 on the window, as its picture is; past its edges, less than 0 or more than 1) and
    /// how far along the ray. `None` behind the ray, or seen from behind.
    pub fn meet(&self, origin: [f64; 3], dir: [f64; 3]) -> Option<([f64; 2], f64)> {
        let normal = self.normal();
        let facing = dot(dir, normal);
        // Seen from the front only (a ray along the face, or not a number, meets nothing).
        if facing.is_nan() || facing > -1e-9 {
            return None;
        }
        let t = dot(sub(self.middle, origin), normal) / facing;
        if !(t >= 0.0 && t.is_finite()) {
            return None;
        }
        let d = sub([0, 1, 2].map(|k| origin[k] + dir[k] * t), self.middle);
        let uv = [0.5 + dot(d, self.right) / self.width, 0.5 - dot(d, self.up) / self.height];
        uv.iter().all(|v| v.is_finite()).then_some((uv, t))
    }

    /// Where the ray from `origin` along unit `dir` meets the window's face: across and down it
    /// (0 to 1, as its picture is) and how far along the ray. `None` past its edges, behind the
    /// ray, or seen from behind. The frame finds the window through `window_frame` now; this
    /// stays for the tests.
    #[cfg(test)]
    pub fn hit(&self, origin: [f64; 3], dir: [f64; 3]) -> Option<([f64; 2], f64)> {
        self.meet(origin, dir).filter(|(uv, _)| uv.iter().all(|v| (0.0..=1.0).contains(v)))
    }

    /// The point `uv` across and down the window's plane (as [`Place::meet`] gives it), `lift`
    /// in front of it (metres).
    pub fn point(&self, uv: [f64; 2], lift: f64) -> [f64; 3] {
        let (x, y) = ((uv[0] - 0.5) * self.width, (0.5 - uv[1]) * self.height);
        let n = self.normal();
        [0, 1, 2].map(|k| self.middle[k] + self.right[k] * x + self.up[k] * y + n[k] * lift)
    }
}

/// Of what one ray reaches on the Options window (`options`), the belt (`belt`) and the belt's
/// window (`window`), the Options window keeps the ray where it is nearer than both (they lose
/// it), and loses it where either is nearer.
pub fn nearest<O, B, W>(options: &mut Hit<O>, belt: &mut Hit<B>, window: &mut Hit<W>) {
    let Some((_, t)) = *options else { return };
    if belt.as_ref().is_some_and(|(_, b)| *b < t) || window.as_ref().is_some_and(|(_, w)| *w < t) {
        *options = None;
    } else {
        *belt = None;
        *window = None;
    }
}

/// The Options window between frames: open while the belt says so ([`Belt::options`]).
#[derive(Default)]
pub struct Options {
    /// Where it stands, while open and once the head was tracked.
    place: Option<Place>,
    /// Where each hand's ray is on it (across and down it, 0 to 1) and how far along the ray,
    /// left first.
    pub hover: [Option<([f64; 2], f64)>; 2],
    /// Each hand's Select was pressed on it and is not let go yet.
    pub pressed: [bool; 2],
    /// Its picture, made when it first stands.
    panel: Option<Panel>,
    /// The page it shows.
    pages: solidcraft_ui_egui::vr_options::Pages,
    /// Its controls (the bar that moves it, More, Close, the corners that resize it) and its
    /// size ([`window_frame`]).
    pub frame: Frame,
    /// While it shows the context menu: whether it was open before, and where and how big it
    /// stood (it is that again once the menu goes).
    before_context: Option<(bool, Option<Place>, egui::Vec2)>,
    /// The context menu just opened: the window is put where the menu stands.
    summon_context: bool,
    /// The file window's request it shows (`vr_files`), by its number; what the window was before
    /// it (open or not, and where it stood); and that it is to be put in front of the belt.
    files_for: Option<u64>,
    before_files: Option<(bool, Option<Place>)>,
    summon_files: bool,
}

impl Options {
    /// The way its face looks, while it stands.
    pub fn normal(&self) -> Option<[f64; 3]> {
        self.place.as_ref().map(Place::normal)
    }

    /// How it is drawn at its opening size: [`POINTS`] big ([`panel::drawable`]). The frame
    /// draws it at its live size (`window_frame`); this stays for the tests.
    #[cfg(test)]
    pub fn drawable() -> panel::Drawable {
        panel::drawable(POINTS)
    }

    /// Where it stands, while it does.
    pub fn place(&self) -> Option<&Place> {
        self.place.as_ref()
    }

    /// Where it is put in front of the head at `head` looking down `back`'s opposite, at its size
    /// now, clear of the belt where it was last put ([`Place::in_front_of_belt`]; not put yet:
    /// where the settings put it by default).
    fn in_front(&self, head: [f64; 3], back: [f64; 3], belt: &Belt) -> Option<Place> {
        let size = self.frame.size();
        // The context menu stands to the left of straight ahead: turned about the vertical.
        let back = if self.pages.context_shown() {
            let (sin, cos) = solidcraft_vr::tune!(CONTEXT_LEFT).clamp(-1.5, 1.5).sin_cos();
            [back[0] * cos + back[2] * sin, back[1], back[2] * cos - back[0] * sin]
        } else if self.summon_files
            && let Some(at) = belt.middle()
        {
            // The file window the belt asked for stands in front of the belt: the way from the
            // head toward it, along the floor (straight above or below the head: ahead).
            unit([head[0] - at[0], 0.0, head[2] - at[2]]).unwrap_or(back)
        } else {
            back
        };
        Place::in_front_of_belt(head, back, [f64::from(size.x) * POINT, f64::from(size.y) * POINT], belt.at.unwrap_or_default())
    }

    /// Whether it shows the context menu (`context_menu`) in place of everything else.
    pub fn context_shown(&self) -> bool {
        self.pages.context_shown()
    }

    /// Whether it shows the Control layout view (`vr_control_layout`): the session works out
    /// what the inputs do only while it does.
    pub fn layout_shown(&self) -> bool {
        self.place.is_some() && self.pages.layout_shown()
    }

    /// Whether it shows the reference view (`vr_pictures`) in place of the Preferences pages.
    pub fn reference_shown(&self) -> bool {
        self.pages.reference_shown()
    }

    /// Its picture drawn again at the next paint: what it shows changed.
    fn redraw(&mut self) {
        if let Some(panel) = self.panel.as_mut() {
            panel.again();
        }
    }

    /// How it is drawn now: at its size, as resized ([`Frame::drawable`]).
    fn drawn(&self) -> panel::Drawable {
        self.frame.drawable()
    }

    /// Where it stands this frame. Open ([`Belt::options`]), it is put in front of the head at
    /// `head` looking down `back`'s opposite ([`Place::in_front`]) when it opens and when Options
    /// is taken again ([`Belt::summon_options`]), as soon as the head is tracked; otherwise it
    /// stays where it is. Closed, it lets go of what it held and stands nowhere.
    pub fn stand(&mut self, app: &mut SolveApp, belt: &mut Belt, head: Option<[f64; 3]>, back: Option<[f64; 3]>) {
        // The context menu (`context_menu`) shows in this window, at its own size and place,
        // while the session says so; closed by the window's Close dot, it is put away. After
        // it the window is as it was before: closed, or open where and as big as it stood.
        if self.pages.context_shown() && !belt.options {
            app.services.vr_context.shown = false;
        }
        // Controller inputs… pressed on the context menu's VR settings, or Control layout on the
        // menu: the view takes the window from the menu.
        if self.pages.context_shown() && (app.services.vr_controller_inputs.open || app.services.vr_control_layout.open) {
            app.services.vr_context.shown = false;
            belt.summon_options = true;
        }
        match (app.services.vr_context.shown, self.pages.context_shown()) {
            (true, false) => {
                self.before_context = Some((belt.options, self.place, self.frame.size()));
                self.pages.show_context();
                (belt.options, self.summon_context) = (true, true);
            }
            (false, true) => {
                self.pages.close_context();
                self.summon_context = false;
                let (open, place, size) = self.before_context.take().unwrap_or((false, None, POINTS));
                self.frame.free(POINTS, size);
                // Options taken on the belt meanwhile (`summon_options`) opens the pages in
                // front of the user, whatever the window was before the menu.
                belt.options = open || belt.summon_options;
                if open && place.is_some() && !belt.summon_options {
                    self.place = place;
                }
            }
            _ => {}
        }
        if self.pages.context_shown() {
            self.frame.fix(CONTEXT_POINTS, POINT);
        } else {
            self.frame.fit(POINTS, window_frame::OPTIONS_MIN, window_frame::OPTIONS_MAX, POINT);
        }
        // Controller inputs… (Preferences › XR › VR › Controllers) shows the controllers' inputs
        // in this window: opened in front of the user where it was closed, else where it stands.
        if std::mem::take(&mut app.services.vr_controller_inputs.open) {
            self.pages.show_inputs();
            if !belt.options {
                belt.options = true;
                belt.summon_options = true;
            }
        }
        // Control layout (on the context menu) shows what the controllers' inputs do the same way.
        if std::mem::take(&mut app.services.vr_control_layout.open) {
            self.pages.show_layout();
            if !belt.options {
                belt.options = true;
                belt.summon_options = true;
            }
        }
        // The belt's File › Reference view, and a picture just placed, show the reference view
        // in this window the same way; a picture just placed is the one it shows.
        if std::mem::take(&mut app.services.vr_reference.open) {
            self.pages.show_reference();
            if std::mem::take(&mut app.services.vr_reference.newest) {
                self.pages.choose_picture(solidcraft_ui_egui::vr_pictures::shown(app).len().saturating_sub(1));
            }
            if !belt.options {
                belt.options = true;
                belt.summon_options = true;
            }
        }
        // A file picker's request (`vr_files`: the belt's Open, Save As… and exports, Insert Mesh,
        // a folder setting's Browse) shows the file window in this window until it is answered:
        // opened where the window was closed, and put in front of the belt for the belt's own
        // requests. Its Close dot cancels the request. Answered, the window is as it was before:
        // closed, or open where it stood.
        let mut asked = solidcraft_ui_egui::vr_files::asked(app);
        let closed = asked.is_some() && self.files_for.is_some() && !belt.options;
        if closed {
            solidcraft_ui_egui::vr_files::cancel(app);
            asked = None;
        }
        match (asked, self.files_for) {
            (Some(serial), shown) if shown != Some(serial) => {
                if shown.is_none() {
                    self.before_files = Some((belt.options, self.place));
                }
                self.files_for = Some(serial);
                self.pages.show_files();
                let belts = belt.asked_files.is_some_and(|(asked, _)| asked == serial);
                if belts || !belt.options {
                    (belt.options, self.summon_files) = (true, true);
                }
                self.redraw();
            }
            (None, Some(_)) => {
                (self.files_for, self.summon_files) = (None, false);
                self.pages.close_files();
                // Closed by its Close dot, the window stays closed.
                let (open, place) = self.before_files.take().map_or((false, None), |(open, place)| (open && !closed, place));
                belt.options = open || belt.summon_options;
                if open && place.is_some() && !belt.summon_options {
                    self.place = place;
                }
                self.redraw();
            }
            _ => {}
        }
        if !belt.options {
            belt.summon_options = false;
            if self.place.take().is_some() {
                self.let_go(app);
            }
            // Options on the belt opens it on the Preferences pages again.
            self.pages.close_inputs();
            self.pages.close_layout();
            self.pages.close_reference();
            self.frame.stands = None;
            return;
        }
        if (belt.summon_options || self.summon_context || self.summon_files || self.place.is_none())
            && let (Some(head), Some(back)) = (head, back)
            && let Some(place) = self.in_front(head, back, belt)
        {
            self.place = Some(place);
            (belt.summon_options, self.summon_context, self.summon_files) = (false, false, false);
        }
        self.frame.stands = self.place.map(Surface::Flat);
    }

    /// Its controls this frame ([`Frame::press`]): each hand's Select and Grab, and its ray, at
    /// `now`. Close closes it ([`Belt::options`]); Move in front of me puts it in front of the
    /// head at `head` looking down `back`'s opposite.
    #[allow(clippy::too_many_arguments)]
    pub fn controls(
        &mut self,
        belt: &mut Belt,
        select: [Button; 2],
        grab: [Button; 2],
        rays: [Option<Ray>; 2],
        head: Option<[f64; 3]>,
        back: Option<[f64; 3]>,
        now: f64,
    ) {
        match self.frame.press(select, grab, rays, now) {
            Some(window_frame::Asked::Close) => belt.options = false,
            Some(window_frame::Asked::InFront) => {
                if let (Some(head), Some(back)) = (head, back)
                    && let Some(place) = self.in_front(head, back, belt)
                {
                    self.place = Some(place);
                    self.frame.stands = Some(Surface::Flat(place));
                }
            }
            None => {}
        }
    }

    /// Where it stands after its controls this frame ([`Frame::step`]): carried by its bar, or
    /// resized by a corner, with the hands' `rays` and the head at `head`, at `now`.
    pub fn drag(&mut self, rays: [Option<Ray>; 2], head: Option<[f64; 3]>, now: f64) {
        if let Some(place) = self.frame.step(rays, head, self.place.map(Surface::Flat), now) {
            self.place = Some(place);
        }
        self.frame.stands = self.place.map(Surface::Flat);
    }

    /// Where the ray from `origin` along unit `dir` meets it or its controls, while it stands
    /// ([`Frame::hit`]).
    pub fn hit(&self, origin: [f64; 3], dir: [f64; 3]) -> Option<(On, f64)> {
        self.place.as_ref()?;
        self.frame.hit(origin, dir)
    }

    /// Where each hand's ray is on it this frame (`hits`, left first), at `now`: on its content
    /// (its pointer) or on its controls (its [`Frame`]).
    pub fn set_hover(&mut self, hits: [Option<(On, f64)>; 2], now: f64) {
        let (content, handles) = window_frame::split(hits);
        self.hover = content;
        self.frame.set_hover(handles, now);
    }

    /// Whether hand `i`'s ray is on it or its controls, or its Select is held on it: the hand's
    /// Select and stick are the window's then.
    pub fn on(&self, i: usize) -> bool {
        self.hover.get(i).is_some_and(Option::is_some) || self.pressed.get(i).copied().unwrap_or(false) || self.frame.on(i)
    }

    /// Each hand's Select this frame (left first), at `now` (seconds): pressed with the ray on
    /// the window, it holds the window's button until let go; the button goes down when the first
    /// hand presses and up when the last lets go ([`panel::button_change`]), as on the belt's.
    pub fn select(&mut self, select: [Button; 2], now: f64) {
        let before = self.pressed;
        for (i, b) in select.iter().enumerate() {
            if b.pressed && self.hover[i].is_some() {
                self.pressed[i] = true;
            }
            if self.pressed[i] && !b.down {
                self.pressed[i] = false;
            }
        }
        if let Some(down) = panel::button_change(before, self.pressed)
            && let Some(panel) = self.panel.as_mut()
        {
            panel.press(down, now);
        }
    }

    /// Its pointer this frame, at `now` (seconds): the ray of the hand pressing on it, else the
    /// first on it. Its picture is made (on `device`) the first time it stands.
    pub fn point(&mut self, device: &wgpu::Device, now: f64) {
        if self.place.is_none() {
            return;
        }
        let points = self.drawn().points;
        let panel = self.panel.get_or_insert_with(|| Panel::new(device));
        let pressing = (0..2).find(|i| self.pressed[*i]);
        let at = pressing.and_then(|i| self.hover[i]).or(self.hover.iter().flatten().next().copied()).map(|(uv, _)| uv);
        panel.point(at, points, now);
    }

    /// The stick turned its wheel by `delta` points ([`Panel::scroll`]).
    pub fn scroll(&mut self, delta: f32) {
        if let Some(panel) = self.panel.as_mut() {
            panel.scroll(delta);
        }
    }

    /// Whether a field of it has the keyboard's focus: the window to give the desktop's keys to.
    pub fn keys(&mut self) -> Option<&mut Panel> {
        let open = self.place.is_some();
        self.panel.as_mut().filter(|p| open && p.wants_keys())
    }

    /// Its window, while it stands: its number fields, changed by moving the hand
    /// (`number_scrub`).
    pub fn panel_mut(&mut self) -> Option<&mut Panel> {
        let open = self.place.is_some();
        self.panel.as_mut().filter(|_| open)
    }

    /// Its window, while it stands.
    pub fn panel(&self) -> Option<&Panel> {
        self.panel.as_ref().filter(|_| self.place.is_some())
    }

    /// Its picture drawn again where it needs to be ([`Panel::paint_options`]), in the window's
    /// fonts and theme, at its size ([`Frame::drawable`]).
    pub fn paint(&mut self, rs: &egui_wgpu::RenderState, app_ctx: &egui::Context, fonts: u64, theme: u64, app: &mut SolveApp, now: f64) {
        if self.place.is_none() {
            return;
        }
        let drawn = self.drawn();
        if let Some(panel) = self.panel.as_mut() {
            panel.paint_options(rs, app_ctx, fonts, theme, app, drawn, now, &mut self.pages);
        }
    }

    /// Its picture as last drawn, while it stands.
    pub fn picture(&self) -> Option<&wgpu::TextureView> {
        self.place?;
        self.panel.as_ref()?.picture()
    }

    /// Its board: the picture where it stands, facing the way it was put (not turned toward the
    /// head as it moves), once drawn.
    pub fn board(&self, tokens: &solidcraft_theme::Tokens) -> Option<super::Board> {
        let place = self.place?;
        let panel = self.panel.as_ref()?;
        panel.picture()?;
        Some(super::Board {
            text: panel.generation.to_string(),
            at: place.middle,
            height: Some(place.height),
            factor: 1.0,
            // The picture last drawn, stretched over its size now while a corner resizes it.
            look: super::sign::Look::Picture { size: self.frame.pixels() },
            fill: tokens.dialog_body,
            ink: tokens.form_ink,
            bend: None,
            axes: Some([place.right, place.up]),
        })
    }

    /// Nothing is held or pointed at on it any more: Select held on it lets go and its pointer
    /// leaves it.
    pub fn let_go(&mut self, app: &mut SolveApp) {
        if let Some(panel) = self.panel.as_mut() {
            panel.close(app);
        }
        self.hover = [None, None];
        self.pressed = [false, false];
        self.frame.let_go();
    }
}
