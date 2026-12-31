//! Selecting in the design with nothing open (docs/vr.md, "Selecting"): the ray of the hand that
//! last selected in the design is a CAD pointer. The corner, edge, face or sketch profile under
//! it lights up, a sign names it (an edge with its length), and Select selects it, or with the
//! other hand's grip held adds it or takes it out; a second press straight after takes its
//! whole part. The right hand's grab sphere does the same with the corner, edge, face or sketch
//! profile it is on, lit in a colour of its own beside the ray's: that hand's Select takes it,
//! and so does its grip, which held and pulled out of a profile's or a flat face's plane starts
//! Extrude on it with the hand on its arrow, and pulled off an edge or a corner starts Fillet on
//! it (`round`).
//!
//! The picks and the selection are the window's own (`vr_point::hover`, `vr_point::select`;
//! what the sphere is on is `vr_grab::touched`'s and `vr_grab::profile`'s, on the exact geometry,
//! lit and selected through `vr_point::touch` and `vr_point::select_touched`). Here is what the
//! frame adds: when the rays pick so and not whole parts ([`picking`]), what a press does
//! ([`Selecting::press`], [`Selecting::sphere_grip`]), the grip that adds
//! ([`Selecting::take_grip`]), the pull out of the design ([`Selecting::pull_out`]), what the
//! signs say and the dots on the corners (the window paints a corner's dot on its own picture,
//! which a headset does not show), and what `vr.state` reports.

use std::sync::mpsc;

use serde_json::{Value, json};
use solidcraft_engine::Sel;
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::viewport::Hit;
use solidcraft_ui_egui::vr_grab;
use solidcraft_ui_egui::vr_handles::Field;
use solidcraft_ui_egui::vr_pick::{self, Part};
use solidcraft_ui_egui::vr_point::{self, Kind, SelectFilter, Selected};
use solidcraft_ui_egui::vr_settings::VrSettings;
use solidcraft_vr::marks::{self, Vertex};
use solidcraft_vr::room::Transform;
use solidcraft_vr::section::Plane;
use solidcraft_xr::input::{Button, HandInput};
use solidcraft_xr::view::Pose;

use crate::DesignPointer;
use crate::grab_sphere::HAND;
use crate::handles::Handles;

/// Whether the rays pick corners, edges and faces now (`vr_point`) and not whole parts
/// (`vr_pick`): nothing is open (`designing`: a tool, a dialog's picks or a sketch has the ray),
/// and the filter does not ask for parts.
pub(crate) fn picking(designing: bool, filter: SelectFilter) -> bool {
    !designing && filter != SelectFilter::Parts
}

/// How long the ray rests on an edge before its length is asked for (seconds): a ray sweeping
/// over the model asks nothing.
const REST: f64 = 0.15;

/// The most corners marked in the room: the one the ray is on, the one the grab sphere is on,
/// and the selected ones.
const MARKS: usize = 66;

/// The most vertices [`Selecting::vertices`] makes: two squares a corner, a [`marks::line`] each.
pub(crate) const MARK_VERTICES: usize = MARKS * 24;

/// A corner's dot: half its side for each metre between it and the head (it looks about as big
/// near or far), within these (metres), and how far toward the head it is lifted off the corner
/// so that the model does not hide it.
const DOT_PER_METRE: f64 = 0.008;
const DOT_HALF: std::ops::RangeInclusive<f64> = 0.003..=0.02;
const DOT_LIFT: f64 = 0.003;

/// The most selected items `vr.state` lists one by one.
const LISTED: usize = 32;

/// How far the hand goes out of a profile's or a flat face's plane, the right grip held since it
/// pressed on it with the grab sphere, before that is a pull that starts Extrude (the room,
/// metres): more than a hand's own jolt as it squeezes the grip, little enough that taking hold
/// and pulling is one movement.
const PULL: f64 = 0.008;

/// The command a profile or a flat face pulled out starts.
const EXTRUDE: &str = "solid.extrude";

/// What the pointing hand's ray is over, or the grab sphere is on, with nothing open.
#[derive(Clone, Debug, PartialEq)]
struct Over {
    /// The hand (left 0).
    hand: usize,
    kind: Kind,
    /// The body it is a face, an edge or a corner of.
    body: Option<String>,
    /// What the sign says: its kind, an edge with its length once that is measured.
    label: String,
    /// Where the ray stops on it, or the sphere touches it, in the room (metres): where its sign
    /// stands. `None` past the ray's end.
    at: Option<[f64; 3]>,
}

/// What the design's selection holds, counted.
#[derive(Clone, Debug, Default, PartialEq)]
struct Holds {
    corners: usize,
    edges: usize,
    faces: usize,
    profiles: usize,
    /// Bodies and placements.
    parts: usize,
    other: usize,
    /// The first [`LISTED`] of them.
    listed: Vec<Sel>,
}

impl Holds {
    fn of(selection: &[Sel]) -> Holds {
        let mut holds = Holds { listed: selection.iter().take(LISTED).cloned().collect(), ..Holds::default() };
        for sel in selection {
            match sel {
                Sel::Vertex { .. } => holds.corners += 1,
                Sel::Edge { .. } => holds.edges += 1,
                Sel::Face { .. } => holds.faces += 1,
                Sel::Profile { .. } => holds.profiles += 1,
                Sel::Body { .. } | Sel::Occurrence { .. } => holds.parts += 1,
                _ => holds.other += 1,
            }
        }
        holds
    }
}

/// Selecting with nothing open, as the frame keeps it.
#[derive(Default)]
pub(crate) struct Selecting {
    /// The filter and whether the rays pick corners, edges and faces, as the last frame had them.
    filter: SelectFilter,
    picking: bool,
    /// What the design's pointer (a ray) is over.
    over: Option<Over>,
    /// What the right hand's grab sphere is on: lit in a colour of its own, beside the ray's.
    ball: Option<Over>,
    /// What the last Select with nothing open did.
    last: Option<&'static str>,
    holds: Holds,
    /// The corners to mark, in the room (metres): the one the ray is on, the selected ones, and
    /// the one the grab sphere is on.
    corners: (Option<[f64; 3]>, Vec<[f64; 3]>),
    touched: Option<[f64; 3]>,
    length: EdgeLength,
    ball_length: EdgeLength,
    /// Each hand's grip as read this frame (left first): held, the other hand's presses add.
    grips: [bool; 2],
    /// What the right grip pressed on with the grab sphere, while it is held
    /// ([`Selecting::sphere_grip`]).
    pressed: Option<Pressed>,
    /// Where the grab sphere touches what it is on (the design's units;
    /// [`Selecting::touched_at`]).
    ball_stop: Option<[f64; 3]>,
    /// What the Select other ring has chosen at the right ray's spot (`Vr`'s, set each frame):
    /// the right press selects that.
    pub(crate) choice: Option<Sel>,
}

/// What the right grip pressed on with the grab sphere ([`Selecting::sphere_grip`]), held since.
#[derive(Clone)]
struct Pressed {
    /// What it is, as the design's pick names it.
    hit: Hit,
    /// The plane it is pulled out of (`vr_grab::pull_plane`; the design's units): the point of it
    /// under the sphere at the press, and its normal. `None`: it is not pulled out (an edge, a
    /// corner, a face that is not flat), or it has been.
    plane: Option<([f64; 3], [f64; 3])>,
    /// What it rounds when it is pulled (`vr_grab::rounding`): an edge, or the edges that meet at
    /// a corner, with the way out of the material there. `None`: it is not pulled round (a face,
    /// a profile), or it has been.
    rounding: Option<vr_grab::Rounding>,
    /// Where the sphere's middle was in the room when the grip went on (metres), from the first
    /// frame that knows it.
    from: Option<[f64; 3]>,
}

impl Selecting {
    /// The frame's settings for the design's pointer: what its ray may take with nothing open
    /// (`set`'s filter), how far off itself it reaches, and the headset's own section (`cut`,
    /// in the design's units), which its picks pass through as the eyes do. Whether the rays pick
    /// corners, edges and faces this frame ([`picking`]).
    pub(crate) fn frame(&mut self, design: &mut DesignPointer, set: &VrSettings, designing: bool, cut: Option<&Plane>) -> bool {
        design.picks.filter = set.select_filter;
        design.picks.reach = f64::from(set.select_reach);
        let held = cut.map(|p| [(p.origin, p.normal)]);
        design.picks.cut(held.as_ref().map(|planes| planes.as_slice()));
        self.filter = set.select_filter;
        self.picking = picking(designing, set.select_filter);
        self.picking
    }

    /// The right hand's Grab this frame (`button`, as read), before [`Selecting::take_grip`].
    /// Pressed with the grab sphere on a corner, an edge, a face or a profile (as it is lit:
    /// `vr_point::touched`; `on`: the same as the sphere found it), it selects that as the hand's
    /// Select does: alone, or with the left grip held it adds it, or takes it out when it is in,
    /// and a second press straight after takes the whole part. The grip is that press's until it
    /// is let go: nothing else reads it, so it holds no model, joins no two-hand scale, and a
    /// model the left hand holds stays that hand's alone, which is how a chain is gathered while
    /// the model is turned. Held, it may pull a profile or a flat face out
    /// ([`Selecting::pull_out`]). With the sphere on nothing the grip is left as read: a grab, as
    /// ever. What the press did.
    pub(crate) fn sphere_grip(
        &mut self,
        app: &mut SolveApp,
        design: &mut DesignPointer,
        button: &mut Button,
        on: Option<&vr_grab::Touched>,
        now: f64,
    ) -> Option<Selected> {
        if !button.down {
            self.pressed = None;
            return None;
        }
        let mut did = None;
        // One selection a press: the grip is blanked below while this press has it, so the next
        // frame reads it as going on again, which is not a new press.
        if button.pressed
            && self.pressed.is_none()
            && !vr_point::wanted(app)
            && let Some(hit) = vr_point::touched(app).cloned()
        {
            design.picks.filter = self.filter;
            let selected = vr_point::select_touched(app, &mut design.picks, now, self.adding(HAND));
            self.last = Some(selected.name());
            // Pulled out only as itself: a press that took its whole part, or nothing, pulls nothing.
            let pulls = matches!(selected, Selected::Alone(_) | Selected::Added(_) | Selected::Removed(_));
            let plane = on.filter(|_| pulls).and_then(|on| vr_grab::pull_plane(app, on));
            let rounding = on.filter(|_| pulls).and_then(|on| vr_grab::rounding(app, on));
            self.pressed = Some(Pressed { hit, plane, rounding, from: None });
            did = Some(selected);
        }
        if self.pressed.is_some() {
            *button = Button::default();
        }
        did
    }

    /// The frame's step for a pull out of the design, once the sphere's place this frame is known
    /// (`ball`: its middle in the room; the model placed by `transform`). What the right grip
    /// pressed on with the sphere ([`Selecting::sphere_grip`]), a profile or a flat face, the grip
    /// still held: once the hand has gone [`PULL`] out of its plane, either way, Extrude starts on
    /// it as the tool arc starts a tool on what is selected (`SolveApp::start`; it is made sure to
    /// be selected first: an adding press may have taken it out), and the hand's pull goes on as
    /// a pull of the Extrude's arrow, which stands where the hand took hold (`Handles::begin`).
    ///
    /// The pull is measured in the room, along the plane's normal as the model stands now: a
    /// model the other hand moves or turns under a hand at rest pulls nothing, nor does a hand
    /// sliding over the plane. Not with the handles switched off (`enabled`): there would be no
    /// arrow to go on with. Whether Extrude started.
    ///
    /// An edge or a corner is pulled round the same way, along the way out of the material there
    /// ([`round::PULL`] out of it or into it): Fillet starts on the edge, or on the edges that
    /// meet at the corner, the hand on its arrow (`round::start`). Whether Fillet started, then.
    pub(crate) fn pull_out(
        &mut self,
        app: &mut SolveApp,
        handles: &mut Handles,
        ball: Option<[f64; 3]>,
        transform: Option<&Transform>,
        enabled: bool,
    ) -> bool {
        let Some(pressed) = self.pressed.as_mut() else { return false };
        let line = pressed.plane.or(pressed.rounding.as_ref().map(|r| (r.at, r.outward)));
        let (Some((at, normal)), Some(ball), Some(transform)) = (line, ball, transform) else { return false };
        let from = *pressed.from.get_or_insert(ball);
        let moved = transform.direction_to_model([0, 1, 2].map(|k| ball[k] - from[k]));
        let out: f64 = (0..3).map(|k| moved[k] * normal[k]).sum();
        let threshold = if pressed.plane.is_some() { PULL } else { crate::round::PULL };
        if !(enabled && out.is_finite() && out.abs() > threshold) || vr_point::wanted(app) {
            return false;
        }
        // Pulled out once: the grip stays this press's until it is let go, and pulls nothing more.
        pressed.plane = None;
        let hit = pressed.hit.clone();
        if let Some(rounding) = pressed.rounding.take() {
            let started = crate::round::start(app, handles, &hit, &rounding, transform.to_model(ball), out.abs() / transform.scale, out > 0.0);
            if started {
                self.last = Some("rounded");
            }
            return started;
        }
        if !vr_point::keep_selected(app, &hit) {
            return false;
        }
        app.start(EXTRUDE);
        // Refused (its reason is on the status line): nothing to pull.
        if !matches!(app.dialog.as_ref().map(|d| &d.kind), Some(solidcraft_ui_egui::dialogs::Kind::Extrude { .. })) {
            return false;
        }
        handles.begin(HAND, Field::Primary, at);
        self.last = Some("pulled");
        true
    }

    /// Where the grab sphere touches what it is on this frame (the design's units; `None` on
    /// nothing), as `vr_point::touch` said: where the sign of a profile stands, which has no
    /// point of its own.
    pub(crate) fn touched_at(&mut self, at: Option<[f64; 3]>) {
        self.ball_stop = at;
    }

    /// Hand `i`'s Grab this frame, `button` as read. Held, it makes the other hand's Select add
    /// to the selection ([`Selecting::adding`]), and it is left as read for everything else: a
    /// grab of the model (or of the belt or the window its ray is on) at once, wherever the other
    /// hand's ray or sphere is. So the left grip moves and turns the model while the right hand's
    /// ray or sphere gathers a selection on it, also while the other hand pulls a handle on the
    /// model or changes a number (their snap is this hand's trigger, `handles`, `number_scrub`).
    pub(crate) fn take_grip(&mut self, i: usize, button: &Button) {
        // The right grip held on what its sphere pressed is a grip held, though nothing reads it.
        let pressing = i == HAND && self.pressed.is_some();
        if let Some(grip) = self.grips.get_mut(i) {
            *grip = button.down || pressing;
        }
    }

    /// Whether hand `i`'s Select adds to the selection now: the other hand's grip is held.
    pub(crate) fn adding(&self, i: usize) -> bool {
        self.grips.get(1 - i.min(1)).copied().unwrap_or(false)
    }

    /// Select pressed by hand `i` with nothing open, its ray (`aim`) on no belt, window or handle.
    ///
    /// - The right hand's, while its grab sphere is on a corner, an edge, a face or a profile:
    ///   that is what the press takes (`vr_point::select_touched`).
    /// - Else what the hand's ray is on in the design placed by `transform` (`vr_point::select`);
    ///   that hand's ray is the design's pointer from now on.
    /// - With parts asked for (`filter`), the part its ray points at (`part`), as the Browser
    ///   selects it (`vr_pick::select`).
    ///
    /// The press selects that alone, in place of what was selected, and on nothing clears; with
    /// the other hand's grip held ([`Selecting::adding`]) it adds it, or takes it out when it is
    /// in, and on nothing changes nothing. A second press straight after takes the whole part.
    ///
    /// What it was on, `None` for nothing: the element (or the part, where that was asked for),
    /// whatever became of the selection (`trigger_call`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn press(
        &mut self,
        app: &mut SolveApp,
        design: &mut DesignPointer,
        part: Option<&Part>,
        i: usize,
        transform: Option<&Transform>,
        aim: Option<&Pose>,
        filter: SelectFilter,
        now: f64,
    ) -> Option<Sel> {
        let add = self.adding(i);
        // The Select other ring's choice (`Vr`'s): the right press takes that, not the top one.
        if i == HAND
            && let Some(sel) = self.choice.clone()
        {
            design.hand = i;
            solidcraft_ui_egui::vr_point::select_sel(app, sel.clone(), add);
            self.last = Some("chosen");
            return Some(sel);
        }
        if filter == SelectFilter::Parts {
            vr_pick::select(app, part, add);
            self.last = Some(match (part.is_some(), add) {
                (true, _) => "part",
                (false, true) => Selected::Nothing.name(),
                (false, false) => Selected::Cleared.name(),
            });
            return part.map(|part| part.sel.clone());
        }
        design.picks.filter = filter;
        let did = if i == HAND && vr_point::touched(app).is_some() {
            vr_point::select_touched(app, &mut design.picks, now, add)
        } else {
            let (origin, direction) = transform.zip(aim).and_then(|(transform, aim)| crate::model_ray(transform, aim))?;
            design.hand = i;
            vr_point::select(app, &mut design.picks, origin, direction, now, add)
        };
        self.last = Some(did.name());
        (!matches!(did, Selected::Nothing | Selected::Cleared)).then(|| design.picks.pressed_on()).flatten()
    }

    /// After the rays pointed and the sphere touched this frame: what the design's pointer
    /// (`hand`, while it picks with nothing open) is over and what the grab sphere is on, for
    /// their signs and `vr.state`; the corners to mark in the room; and what the selection holds.
    pub(crate) fn see(
        &mut self,
        app: &SolveApp,
        design: &DesignPointer,
        hand: Option<usize>,
        hands: &[HandInput; 2],
        transform: Option<&Transform>,
        now: f64,
    ) {
        self.holds = Holds::of(&app.session.selection);
        let (hovered, selected) = vr_point::corners(app);
        let placed = |p: [f64; 3]| transform.map(|t| t.apply(p));
        self.corners = (hovered.and_then(placed), selected.into_iter().filter_map(placed).collect());
        self.touched = vr_point::touched_corner(app).and_then(placed);
        // The sphere: its sign stands where it touches.
        self.ball = match vr_point::touched(app).filter(|_| self.picking) {
            Some(hit) => Some(Over {
                hand: HAND,
                kind: Kind::of(hit),
                body: vr_point::body_of(hit).map(str::to_owned),
                label: label(&mut self.ball_length, app, hit, now),
                at: vr_point::point_of(hit).or(self.ball_stop).and_then(placed),
            }),
            None => {
                self.ball_length.forget();
                None
            }
        };
        // The ray: its sign stands where it stops.
        let over = hand.filter(|_| self.picking).and_then(|h| Some((h, vr_point::over(app)?)));
        let Some((h, hit)) = over else {
            self.over = None;
            self.length.forget();
            return;
        };
        let at = design.reach.zip(hands.get(h).and_then(|hand| hand.aim.as_ref())).and_then(|(reach, aim)| {
            let [_, _, back] = aim.axes()?;
            Some([0, 1, 2].map(|k| aim.position[k] - back[k] * reach))
        });
        let label = label(&mut self.length, app, hit, now);
        self.over = Some(Over { hand: h, kind: Kind::of(hit), body: vr_point::body_of(hit).map(str::to_owned), label, at });
    }

    /// The rays point at nothing and no grip is held (the headset is off, another design is
    /// shown).
    pub(crate) fn clear(&mut self) {
        self.over = None;
        self.ball = None;
        self.corners = Default::default();
        self.touched = None;
        self.length.forget();
        self.ball_length.forget();
        self.grips = [false; 2];
        self.pressed = None;
        self.ball_stop = None;
    }

    /// What each hand's sign says in place of the part its ray points at, and where: what the
    /// design's pointer is over with nothing open, and for the right hand what its grab sphere is
    /// on, which comes first.
    pub(crate) fn signs(&self) -> [Option<(String, [f64; 3])>; 2] {
        let mut out = [None, None];
        for over in [&self.over, &self.ball].into_iter().flatten() {
            if let Some(at) = over.at
                && let Some(slot) = out.get_mut(over.hand)
            {
                *slot = Some((over.label.clone(), at));
            }
        }
        out
    }

    /// The corners' dots (the room, metres), seen from `head`: the selected ones in the
    /// selection's colours, the one the ray is on in the hover's, and the one the grab sphere is
    /// on in the sphere's own (the colour it takes while it touches), each a square turned toward
    /// the head with a rim, as the window paints a corner's dot. At most [`MARK_VERTICES`].
    pub(crate) fn vertices(&self, head: Option<[f64; 3]>) -> Vec<Vertex> {
        let mut out = Vec::new();
        let Some(head) = head else { return out };
        if self.corners.0.is_none() && self.corners.1.is_empty() && self.touched.is_none() {
            return out;
        }
        let t = solidcraft_theme::Tokens::get();
        let linear = |c: egui::Color32| {
            let l = egui::Rgba::from(c);
            [l.r(), l.g(), l.b()]
        };
        for at in self.corners.1.iter().take(MARKS - 2) {
            dot(&mut out, *at, head, 1.0, linear(t.sel_vertex), linear(t.sel_edge));
        }
        // Over the selected ones, a little bigger: the one pointed at or touched may be one of
        // them.
        if let Some(at) = self.corners.0 {
            dot(&mut out, at, head, 1.25, linear(t.hover_edge_halo), linear(t.hover_edge));
        }
        if let Some(at) = self.touched {
            dot(&mut out, at, head, 1.25, linear(t.error), linear(t.error.gamma_multiply(0.5)));
        }
        out
    }

    /// For `vr.state`: the filter, whether the rays pick corners, edges and faces, what the
    /// design's pointer is over (`over`: the hand, the kind, the body it belongs to and the sign's
    /// words; null on nothing), the same for what the grab sphere is on (`sphere`), what the
    /// right grip pressed on with the sphere while it is held (`sphere_press`: its kind, and
    /// whether pulling it out would start Extrude, or Fillet for an edge or a corner; null
    /// otherwise), whether each hand's Select
    /// adds now (`adding`: the other hand's grip is held), what the last Select or sphere grip
    /// with nothing open did
    /// (`selected`, `added`, `removed`, `whole`, `cleared`, `nothing`, `part` with parts asked
    /// for, `pulled` when a pull out started Extrude, or `rounded` when one started Fillet), and
    /// what the design's selection holds
    /// (`selection`: how many of each kind, and the first items as the design holds them).
    pub(crate) fn json(&self) -> Value {
        let over = |over: &Option<Over>| {
            over.as_ref().map(|o| {
                json!({
                    "hand": if o.hand == 0 { "left" } else { "right" },
                    "kind": o.kind.name(),
                    "body": o.body,
                    "label": o.label,
                    "at": o.at,
                })
            })
        };
        let h = &self.holds;
        json!({
            "filter": self.filter.name(),
            "picking": self.picking,
            "over": over(&self.over),
            "sphere": over(&self.ball),
            "sphere_press": self.pressed.as_ref().map(|p| json!({"kind": Kind::of(&p.hit).name(), "pulls": p.plane.is_some() || p.rounding.is_some()})),
            "adding": {"left": self.adding(0), "right": self.adding(1)},
            "last": self.last,
            "selection": {
                "count": h.corners + h.edges + h.faces + h.profiles + h.parts + h.other,
                "corners": h.corners,
                "edges": h.edges,
                "faces": h.faces,
                "profiles": h.profiles,
                "parts": h.parts,
                "other": h.other,
                "items": h.listed,
            },
        })
    }
}

/// What the sign says of `hit`: its kind, an edge with its length once that is measured
/// (`length`: this sign's own measure).
fn label(length: &mut EdgeLength, app: &SolveApp, hit: &Hit, now: f64) -> String {
    match length.of(app, hit, now) {
        Some(mm) => solidcraft_ui_text::format("vr.over_edge_length", &[("length", &solidcraft_ui_egui::prefs::show_mm(app, mm, 1))]),
        None => solidcraft_ui_text::tr(Kind::of(hit).words()).to_string(),
    }
}

/// A corner's dot at `at` seen from `head`, `size` times the usual: a square in `rim`'s colour
/// with a smaller one in `fill`'s before it, turned toward the head and lifted toward it.
fn dot(out: &mut Vec<Vertex>, at: [f64; 3], head: [f64; 3], size: f64, fill: [f32; 3], rim: [f32; 3]) {
    let toward = [0, 1, 2].map(|k| head[k] - at[k]);
    let away = toward.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !(away.is_finite() && away > 1e-6) {
        return;
    }
    let toward = toward.map(|v| v / away);
    // Across the line of sight, level where that can be.
    let level = [toward[2], 0.0, -toward[0]];
    let length = (level[0] * level[0] + level[2] * level[2]).sqrt();
    let across = if length > 1e-6 { level.map(|v| v / length) } else { [1.0, 0.0, 0.0] };
    let half = (away * DOT_PER_METRE).clamp(*DOT_HALF.start(), *DOT_HALF.end()) * size;
    for (half, lift, colour) in [(half, DOT_LIFT, rim), (half * 0.6, DOT_LIFT * 1.5, fill)] {
        let middle = [0, 1, 2].map(|k| at[k] + toward[k] * lift.min(away * 0.5));
        let (a, b) = ([0, 1, 2].map(|k| middle[k] - across[k] * half), [0, 1, 2].map(|k| middle[k] + across[k] * half));
        marks::line(out, a, b, toward, half, colour);
    }
}

/// The length of the edge the ray rests on, measured as Measure measures it
/// (`Session::measure_items`: on the edge's exact curve) beside the frames, on a copy of the
/// session: an exact measure can take longer than a frame. One edge at a time; until its answer
/// is in, and for an edge that has none, the sign says only what it is.
#[derive(Default)]
struct EdgeLength {
    /// The edge asked about (its body and index, in which design at which revision), and since
    /// when the ray has been on it (seconds).
    edge: Option<((String, usize, u64, u64), f64)>,
    answer: Option<mpsc::Receiver<Option<f64>>>,
    /// Its length (mm), once measured.
    length: Option<f64>,
}

impl EdgeLength {
    /// The length (mm) of the edge `hit` is on, once the ray has rested on it ([`REST`]) and its
    /// measure is in; `None` until then, and for anything but an edge.
    fn of(&mut self, app: &SolveApp, hit: &Hit, now: f64) -> Option<f64> {
        let Hit::Edge { body, index, .. } = hit else {
            self.forget();
            return None;
        };
        let key = (body.clone(), *index, app.session.uid, app.session.revision);
        let since = match &self.edge {
            Some((asked, since)) if *asked == key => *since,
            _ => {
                self.forget();
                self.edge = Some((key, now));
                now
            }
        };
        if let Some(answer) = &self.answer {
            match answer.try_recv() {
                Ok(length) => {
                    self.length = length.filter(|mm| mm.is_finite() && *mm > 0.0);
                    self.answer = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.answer = None,
            }
        } else if self.length.is_none() && now - since >= REST && since.is_finite() {
            // Asked once an edge: an edge without a length is not asked about again.
            self.edge = self.edge.take().map(|(asked, _)| (asked, f64::INFINITY));
            self.answer = solidcraft_ui_egui::viewport::hit_sel(hit).and_then(|sel| measure(app, sel));
        }
        self.length
    }

    /// The ray is on no edge: nothing is waited for.
    fn forget(&mut self) {
        *self = EdgeLength::default();
    }
}

/// Measure the edge `sel` on a copy of `app`'s session, on a thread of its own: its length (mm),
/// a whole circle's circumference or an arc's length. `None` when the thread cannot start.
fn measure(app: &SolveApp, sel: Sel) -> Option<mpsc::Receiver<Option<f64>>> {
    let session = app.session.scratch();
    let (answer, answers) = mpsc::channel();
    solidcraft_engine::kernel::kernel_thread("vr-edge-length")
        .spawn(move || {
            let measured = session.measure_items(std::slice::from_ref(&sel));
            let length = measured
                .get("items")
                .and_then(|items| items.get(0))
                .and_then(|it| ["length_mm", "circumference", "arc_length"].into_iter().find_map(|key| it.get(key).and_then(Value::as_f64)));
            // The frame may have moved on: nobody waits then.
            let _ = answer.send(length);
        })
        .ok()?;
    Some(answers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_ui_egui::scenario::Harness;

    /// A design with one block, 20 × 10 × 5 from (−10, −5, 0), nothing selected, its origin's
    /// planes and axes hidden, standing in the room as it is in the design (a metre a unit).
    fn block() -> (Harness, Transform) {
        let mut h = Harness::new();
        let made = serde_json::json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"});
        h.app.run("solid.box", made).unwrap();
        h.settle();
        h.app.set_origin_shown(false);
        h.app.session.selection.clear();
        (h, Transform { scale: 1.0, ..Transform::MILLIMETRES })
    }

    /// A hand whose ray comes straight down onto `at` from 100 above it: a pose not turned points
    /// along its −Z, which is the design's here.
    fn down(at: [f64; 3]) -> Pose {
        Pose { position: [at[0], at[1], at[2] + 100.0], ..Pose::IDENTITY }
    }

    /// The frame's steps for the right hand's ray on `aim`: the settings, the ray pointing, and
    /// what `see` keeps.
    fn point(h: &mut Harness, selecting: &mut Selecting, design: &mut DesignPointer, set: &VrSettings, t: &Transform, aim: Pose, now: f64) {
        let hands = [HandInput::NONE, HandInput { aim: Some(aim), ..HandInput::NONE }];
        let picks = selecting.frame(design, set, vr_point::wanted(&h.app), None);
        let hand = picks.then_some(1);
        match hand {
            Some(_) => {
                design.point(&mut h.app, t, &aim, 1000.0);
            }
            None => design.leave(&mut h.app),
        }
        selecting.see(&h.app, design, hand, &hands, Some(t), now);
    }

    /// A grip as a frame reads it: held, and whether it went on this frame.
    fn grip(down: bool, pressed: bool) -> Button {
        Button { down, pressed, released: false }
    }

    /// With nothing open and the filter on everything the rays pick corners, edges and faces;
    /// with a tool, a dialog's picks or a sketch they are the design's pointer for that, and with
    /// parts asked for they point at parts as before.
    #[test]
    fn the_rays_pick_corners_edges_and_faces_only_with_nothing_open_and_no_parts_filter() {
        for filter in [SelectFilter::All, SelectFilter::Corners, SelectFilter::Edges, SelectFilter::Faces] {
            assert!(picking(false, filter), "{filter:?}");
            assert!(!picking(true, filter), "{filter:?} while a tool has the ray");
        }
        assert!(!picking(false, SelectFilter::Parts));
        assert!(!picking(true, SelectFilter::Parts));
    }

    /// Select where it is routed with nothing open: the face under the ray is selected alone, the
    /// pressing hand becomes the design's pointer, a second press straight after takes the whole
    /// body, and a press beside the model clears. `vr.state` says each.
    #[test]
    fn select_with_nothing_open_selects_what_the_ray_is_on() {
        let (mut h, t) = block();
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let set = VrSettings::default();
        let face = down([4.0, 2.0, 5.0]);
        assert_eq!(design.hand, 1, "the right hand to begin with");
        selecting.press(&mut h.app, &mut design, None, 0, Some(&t), Some(&face), set.select_filter, 1.0);
        assert_eq!(design.hand, 0, "the hand that selected has the pointer");
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::Face { body, .. }] if body == "Block"), "{:?}", h.app.session.selection);
        assert_eq!(selecting.json()["last"], "selected");
        let on = selecting.press(&mut h.app, &mut design, None, 0, Some(&t), Some(&face), set.select_filter, 1.2);
        assert_eq!(h.app.session.selection, vec![Sel::Body { name: "Block".into() }]);
        assert_eq!(selecting.json()["last"], "whole");
        assert!(matches!(on, Some(Sel::Face { .. })), "it was on the face all the same: {on:?}");
        let on = selecting.press(&mut h.app, &mut design, None, 1, Some(&t), Some(&down([40.0, 40.0, 5.0])), set.select_filter, 5.0);
        assert!(h.app.session.selection.is_empty() && on.is_none());
        assert_eq!((selecting.json()["last"].as_str(), design.hand), (Some("cleared"), 1));
        // A hand that is not tracked selects nothing and clears nothing.
        selecting.press(&mut h.app, &mut design, None, 1, Some(&t), Some(&face), set.select_filter, 9.0);
        selecting.press(&mut h.app, &mut design, None, 1, Some(&t), None, set.select_filter, 15.0);
        selecting.press(&mut h.app, &mut design, None, 1, None, Some(&face), set.select_filter, 20.0);
        assert_eq!(h.app.session.selection.len(), 1);
    }

    /// With the other hand's grip held a press adds to the selection, or takes out what is in it,
    /// and a press beside the model keeps what was gathered; let go, a press selects alone again.
    #[test]
    fn the_other_grip_held_makes_select_add() {
        let (mut h, t) = block();
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let all = SelectFilter::All;
        let (face, edge, corner) = (down([4.0, 2.0, 5.0]), down([4.0, 4.5, 5.0]), down([9.6, 4.6, 5.0]));
        let mut press = |h: &mut Harness, selecting: &mut Selecting, aim: &Pose, now: f64| {
            let on = selecting.press(&mut h.app, &mut design, None, 1, Some(&t), Some(aim), all, now);
            assert_eq!(on.is_some(), aim.position[0] < 20.0, "{on:?}");
            selecting.json()["last"].as_str().map(str::to_owned)
        };
        assert_eq!(press(&mut h, &mut selecting, &face, 0.0).as_deref(), Some("selected"));
        // The left grip goes on (the right ray is on nothing known yet: it is a plain grip).
        selecting.take_grip(0, &grip(true, true));
        assert!(selecting.adding(1) && !selecting.adding(0));
        assert_eq!(press(&mut h, &mut selecting, &edge, 5.0).as_deref(), Some("added"));
        assert_eq!(press(&mut h, &mut selecting, &corner, 10.0).as_deref(), Some("added"));
        assert_eq!(h.app.session.selection.len(), 3);
        assert_eq!(press(&mut h, &mut selecting, &edge, 15.0).as_deref(), Some("removed"));
        assert_eq!(press(&mut h, &mut selecting, &down([40.0, 40.0, 5.0]), 20.0).as_deref(), Some("nothing"));
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::Face { .. }, Sel::Vertex { .. }]), "{:?}", h.app.session.selection);
        assert_eq!(selecting.json()["adding"]["right"], true);
        // Let go: a press selects alone.
        selecting.take_grip(0, &grip(false, false));
        assert!(!selecting.adding(1));
        assert_eq!(press(&mut h, &mut selecting, &edge, 25.0).as_deref(), Some("selected"));
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }]), "{:?}", h.app.session.selection);
    }

    /// The left grip moves the model whatever the right hand's ray is on. With that ray on a
    /// face, an edge or a corner, a grip going on used to wait to be the right hand's "add" and
    /// hold nothing, so the model could not be moved or turned until the ray pointed away. Now
    /// the grip, as the frame reads it on, takes hold of the model at once, and while it is held
    /// the right hand's presses add what its ray is on; letting go ends the adding.
    #[test]
    fn the_left_grip_moves_the_model_while_the_right_ray_is_on_it_and_adds_meanwhile() {
        use solidcraft_vr::grab::{Mode, WorldGrab};
        let (mut h, t) = block();
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let set = VrSettings::default();
        let (face, edge, corner) = (down([4.0, 2.0, 5.0]), down([4.0, 4.5, 5.0]), down([9.6, 4.6, 5.0]));
        let (from, to) = (Pose { position: [0.0, 1.0, 0.0], ..Pose::IDENTITY }, Pose { position: [0.03, 1.0, 0.0], ..Pose::IDENTITY });
        // The left hand's grip as the model's grab reads it (the frame: `take_grip`, then the grab).
        let held = |grip: Button, at: Pose| [grip.down.then_some(at), None];
        for (k, (aim, kind)) in [(face, "face"), (edge, "edge"), (corner, "corner")].into_iter().enumerate() {
            let now = 10.0 * k as f64;
            point(&mut h, &mut selecting, &mut design, &set, &t, aim, now);
            assert_eq!((selecting.json()["over"]["kind"].as_str(), selecting.json()["over"]["hand"].as_str()), (Some(kind), Some("right")));
            // The left grip goes on and the hand moves 3 cm: the model goes with it.
            let mut model = WorldGrab::default();
            let left = grip(true, true);
            selecting.take_grip(0, &left);
            let taken = model.update_with(&t, held(left, from), Mode::default());
            let left = grip(true, false);
            selecting.take_grip(0, &left);
            let moved = model.update_with(&taken, held(left, to), Mode::default());
            assert!(model.holding(), "{kind}: the left hand holds the model");
            assert!((moved.translation[0] - taken.translation[0] - 0.03).abs() < 1e-9, "{kind}: moved with the hand, {moved:?}");
            // Held, it is the add: the right hand's press adds what its ray is on.
            assert!(selecting.adding(1) && !selecting.adding(0));
            selecting.press(&mut h.app, &mut design, None, 1, Some(&t), Some(&aim), set.select_filter, now + 1.0);
            assert_eq!(selecting.json()["last"], "added", "{kind}");
            selecting.take_grip(0, &grip(true, false));
            model.update_with(&moved, held(grip(true, false), to), Mode::default());
            assert!(model.holding(), "{kind}: still held after the press");
            selecting.take_grip(0, &grip(false, false));
            assert!(!selecting.adding(1));
        }
        assert!(
            matches!(h.app.session.selection.as_slice(), [Sel::Face { .. }, Sel::Edge { .. }, Sel::Vertex { .. }]),
            "{:?}",
            h.app.session.selection
        );
        // Everything let go at once (the headset taken off): no grip is held for anything.
        selecting.take_grip(1, &grip(true, true));
        selecting.clear();
        assert!(!selecting.adding(0) && !selecting.adding(1));
    }

    /// With parts asked for, Select is the part's: the part the ray points at is selected alone,
    /// with the other grip held it joins the selection or leaves it, and on nothing the selection
    /// is cleared (kept, while adding).
    #[test]
    fn select_with_parts_asked_for_selects_the_part_pointed_at() {
        let (mut h, t) = block();
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let part = vr_pick::part_of(&h.app, "Block");
        let face = down([4.0, 2.0, 5.0]);
        selecting.press(&mut h.app, &mut design, Some(&part), 0, Some(&t), Some(&face), SelectFilter::Parts, 1.0);
        assert_eq!(h.app.session.selection, vec![Sel::Body { name: "Block".into() }]);
        assert_eq!((selecting.json()["last"].as_str(), design.hand), (Some("part"), 1), "the design's pointer stays where it was");
        selecting.press(&mut h.app, &mut design, Some(&part), 0, Some(&t), Some(&face), SelectFilter::Parts, 1.2);
        assert_eq!(h.app.session.selection.len(), 1, "again keeps it: no double press among parts");
        // The right grip held: the left hand's press takes it out, and on nothing keeps the rest.
        selecting.take_grip(1, &grip(true, true));
        selecting.press(&mut h.app, &mut design, Some(&part), 0, Some(&t), Some(&face), SelectFilter::Parts, 5.0);
        assert!(h.app.session.selection.is_empty(), "adding, a press on a selected part takes it out");
        selecting.press(&mut h.app, &mut design, Some(&part), 0, Some(&t), Some(&face), SelectFilter::Parts, 6.0);
        selecting.press(&mut h.app, &mut design, None, 0, Some(&t), Some(&face), SelectFilter::Parts, 7.0);
        assert_eq!((h.app.session.selection.len(), selecting.json()["last"].as_str()), (1, Some("nothing")));
        selecting.take_grip(1, &grip(false, false));
        selecting.press(&mut h.app, &mut design, None, 0, Some(&t), Some(&face), SelectFilter::Parts, 9.0);
        assert!(h.app.session.selection.is_empty(), "on no part: cleared");
    }

    /// What the frame keeps of the pointing: the sign at the ray names what it is over in place
    /// of the part, where the ray stops; a corner the ray is on and the selected corners get
    /// their dots; and `vr.state` says the kind, the body and what the selection holds.
    #[test]
    fn the_sign_and_the_state_say_what_the_ray_is_over() {
        let (mut h, t) = block();
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let set = VrSettings::default();
        point(&mut h, &mut selecting, &mut design, &set, &t, down([4.0, 2.0, 5.0]), 0.0);
        let state = selecting.json();
        assert_eq!((state["filter"].as_str(), state["picking"].as_bool()), (Some("all"), Some(true)));
        assert_eq!(
            (state["over"]["kind"].as_str(), state["over"]["body"].as_str(), state["over"]["hand"].as_str()),
            (Some("face"), Some("Block"), Some("right"))
        );
        assert!(state["sphere"].is_null());
        let [left, right] = selecting.signs();
        let (words, at) = right.expect("the right ray's sign");
        assert!(left.is_none());
        assert_eq!(words, solidcraft_ui_text::tr("vr.over_face"));
        assert!((at[0] - 4.0).abs() < 1e-6 && (at[1] - 2.0).abs() < 1e-6 && (at[2] - 5.0).abs() < 1e-6, "on the top face: {at:?}");
        assert!(selecting.vertices(Some([0.0, 0.0, 50.0])).is_empty(), "no corner: no dots");
        // Onto the corner at (10, 5, 5), and it selected.
        let corner = down([9.6, 4.6, 5.0]);
        point(&mut h, &mut selecting, &mut design, &set, &t, corner, 1.0);
        assert_eq!(selecting.json()["over"]["kind"], "corner");
        assert_eq!(selecting.vertices(Some([0.0, 0.0, 50.0])).len(), 24, "the corner the ray is on");
        selecting.press(&mut h.app, &mut design, None, 1, Some(&t), Some(&corner), set.select_filter, 2.0);
        point(&mut h, &mut selecting, &mut design, &set, &t, corner, 3.0);
        assert_eq!(selecting.vertices(Some([0.0, 0.0, 50.0])).len(), 48, "and the selected one");
        assert!(selecting.vertices(None).is_empty(), "without a head nothing is drawn");
        let state = selecting.json();
        assert_eq!((state["selection"]["count"].as_u64(), state["selection"]["corners"].as_u64()), (Some(1), Some(1)));
        assert_eq!(state["selection"]["items"][0]["type"], "vertex");
        // Beside the model: nothing, and no sign.
        point(&mut h, &mut selecting, &mut design, &set, &t, down([40.0, 40.0, 5.0]), 4.0);
        assert!(selecting.json()["over"].is_null() && selecting.signs() == [None, None]);
        // With parts asked for the rays point at parts: nothing is over, the corner's dot stays.
        let parts = VrSettings { select_filter: SelectFilter::Parts, ..VrSettings::default() };
        point(&mut h, &mut selecting, &mut design, &parts, &t, corner, 5.0);
        let state = selecting.json();
        assert_eq!((state["filter"].as_str(), state["picking"].as_bool(), state["over"].is_null()), (Some("parts"), Some(false), true));
        assert_eq!(selecting.vertices(Some([0.0, 0.0, 50.0])).len(), 24, "the selected corner");
    }

    /// The grab sphere as a pointer: what it is on gets the right hand's sign, where it touches,
    /// beside the ray's own; a corner it is on gets a dot; and the right hand's Select takes what
    /// the sphere is on, not what that hand's ray points at, while the left hand's takes its
    /// ray's. Off the model, the right hand's Select is its ray's again.
    #[test]
    fn the_grab_sphere_on_something_takes_the_right_hands_select() {
        let (mut h, t) = block();
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let set = VrSettings::default();
        let world = vr_grab::shown_world(&h.app);
        let on = |centre: [f64; 3]| vr_grab::touched(world.body("Block").unwrap(), centre, 2.0, SelectFilter::All, None).map(|found| found.0);
        let (edge, corner) = (on([4.0, 5.5, 5.5]), on([10.3, 5.3, 5.3]));
        let face = down([4.0, 2.0, 5.0]);
        // The frame's steps: the settings, the sphere's touch, the left ray on the face, `see`.
        let frame = |h: &mut Harness, selecting: &mut Selecting, design: &mut DesignPointer, touched: Option<&vr_grab::Touched>, now: f64| {
            let hands = [HandInput { aim: Some(face), ..HandInput::NONE }, HandInput::NONE];
            let picks = selecting.frame(design, &set, vr_point::wanted(&h.app), None);
            let touching = vr_point::touch(&mut h.app, &design.picks, touched.filter(|_| picks));
            design.point(&mut h.app, &t, &face, 1000.0);
            selecting.see(&h.app, design, Some(0), &hands, Some(&t), now);
            touching.onto
        };
        assert!(frame(&mut h, &mut selecting, &mut design, edge.as_ref(), 0.0), "it came onto the edge: a tick");
        let state = selecting.json();
        assert_eq!(
            (state["sphere"]["kind"].as_str(), state["sphere"]["hand"].as_str(), state["sphere"]["body"].as_str()),
            (Some("edge"), Some("right"), Some("Block"))
        );
        assert_eq!(
            (state["over"]["kind"].as_str(), state["over"]["hand"].as_str()),
            (Some("face"), Some("left")),
            "the other hand's ray lights its own"
        );
        let [left, right] = selecting.signs();
        assert_eq!(left.map(|s| s.0), Some(solidcraft_ui_text::tr("vr.over_face").to_string()));
        let (words, at) = right.expect("the sphere's sign");
        assert_eq!(words, solidcraft_ui_text::tr("vr.over_edge"));
        assert!((at[0] - 4.0).abs() < 1e-6 && (at[1] - 5.0).abs() < 1e-6 && (at[2] - 5.0).abs() < 1e-6, "where it touches the edge: {at:?}");
        assert!(!frame(&mut h, &mut selecting, &mut design, edge.as_ref(), 0.1), "still on it");
        // The right hand's Select: the edge the sphere is on, though no ray of it is given.
        selecting.press(&mut h.app, &mut design, None, 1, Some(&t), None, set.select_filter, 1.0);
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }]), "{:?}", h.app.session.selection);
        assert_eq!((selecting.json()["last"].as_str(), design.hand), (Some("selected"), 1), "the pointer hand is not changed by it");
        // The left hand's Select, the right grip held: its ray's face is added.
        selecting.take_grip(1, &grip(true, false));
        selecting.press(&mut h.app, &mut design, None, 0, Some(&t), Some(&face), set.select_filter, 5.0);
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }, Sel::Face { .. }]), "{:?}", h.app.session.selection);
        selecting.take_grip(1, &grip(false, false));
        // Onto the corner: a tick, its dot in the room, and the left grip held adds it.
        assert!(frame(&mut h, &mut selecting, &mut design, corner.as_ref(), 6.0));
        assert_eq!(selecting.json()["sphere"]["kind"], "corner");
        assert_eq!(selecting.vertices(Some([0.0, 0.0, 50.0])).len(), 24, "the touched corner's dot");
        selecting.take_grip(0, &grip(true, true));
        assert!(selecting.adding(1), "the left grip went on with the sphere on the model: a grab, and the add");
        selecting.press(&mut h.app, &mut design, None, 1, Some(&t), None, set.select_filter, 7.0);
        assert_eq!((h.app.session.selection.len(), selecting.json()["last"].as_str()), (3, Some("added")));
        selecting.take_grip(0, &grip(false, false));
        // Off the model: no sign of the sphere's, and the right hand's Select is its ray's again.
        frame(&mut h, &mut selecting, &mut design, None, 8.0);
        assert!(selecting.json()["sphere"].is_null() && selecting.signs()[1].is_none());
        selecting.press(&mut h.app, &mut design, None, 1, Some(&t), Some(&down([40.0, 40.0, 5.0])), set.select_filter, 9.0);
        assert!(h.app.session.selection.is_empty(), "its ray beside the model: cleared");
    }

    /// An edge the ray rests on is named with its length, measured beside the frames as Measure
    /// measures it: the block's long edge is 20 mm.
    #[test]
    fn an_edge_the_ray_rests_on_is_named_with_its_length() {
        let (mut h, t) = block();
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let set = VrSettings::default();
        let edge = down([4.0, 4.5, 5.0]);
        point(&mut h, &mut selecting, &mut design, &set, &t, edge, 0.0);
        assert_eq!(selecting.json()["over"]["label"].as_str(), Some(solidcraft_ui_text::tr("vr.over_edge")), "at first only what it is");
        // Waits for the thread's answer (never for a time: the bound only stops a test that hangs).
        let give_up = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut now = 1.0;
        let plain = solidcraft_ui_text::tr("vr.over_edge").to_string();
        while selecting.json()["over"]["label"].as_str() == Some(plain.as_str()) && std::time::Instant::now() < give_up {
            point(&mut h, &mut selecting, &mut design, &set, &t, edge, now);
            now += 0.01;
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let want = solidcraft_ui_text::format("vr.over_edge_length", &[("length", &solidcraft_ui_egui::prefs::show_mm(&h.app, 20.0, 1))]);
        assert_eq!(selecting.json()["over"]["label"].as_str(), Some(want.as_str()));
    }

    /// The frame's steps for the grab sphere on `touched`, no ray on the design: the settings,
    /// the sphere's touch, and what `see` keeps.
    fn sphere(h: &mut Harness, selecting: &mut Selecting, design: &mut DesignPointer, t: &Transform, touched: Option<&vr_grab::Touched>, now: f64) {
        let set = VrSettings::default();
        let picks = selecting.frame(design, &set, vr_point::wanted(&h.app), None);
        let touching = vr_point::touch(&mut h.app, &design.picks, touched.filter(|_| picks));
        selecting.touched_at(touching.stop);
        design.leave(&mut h.app);
        selecting.see(&h.app, design, None, &[HandInput::NONE, HandInput::NONE], Some(t), now);
    }

    /// The right grip pressed with the sphere on an edge, a corner or a face selects it alone,
    /// and is that press's until let go: nothing else reads it, so it grabs no model. With the
    /// left grip held, which holds the model as ever, each press adds what the sphere is on, or
    /// takes it out, and the right grip never joins the left one's grab. On nothing, the right
    /// grip is the grab it always was.
    #[test]
    fn the_right_grip_selects_what_the_sphere_is_on_and_chains_while_the_left_holds_the_model() {
        let (mut h, t) = block();
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let world = vr_grab::shown_world(&h.app);
        let on = |centre: [f64; 3]| vr_grab::touched(world.body("Block").unwrap(), centre, 2.0, SelectFilter::All, None).map(|found| found.0);
        let (edge, corner, face) = (on([4.0, 5.5, 5.5]), on([10.3, 5.3, 5.3]), on([0.0, 0.0, 6.0]));
        assert!(matches!(face, Some(vr_grab::Touched::Face { .. })), "{face:?}");
        let taken = Button { down: true, pressed: true, released: false };
        // The right hand's grip as the frame reads it: the sphere's press first, then the grip.
        let right =
            |h: &mut Harness, selecting: &mut Selecting, design: &mut DesignPointer, on: Option<&vr_grab::Touched>, mut button: Button, now: f64| {
                let did = selecting.sphere_grip(&mut h.app, design, &mut button, on, now);
                selecting.take_grip(1, &button);
                (button, did.map(Selected::name))
            };
        // On the edge: selected alone, and the grip is nobody else's while it is held.
        sphere(&mut h, &mut selecting, &mut design, &t, edge.as_ref(), 0.0);
        assert_eq!(right(&mut h, &mut selecting, &mut design, edge.as_ref(), grip(true, true), 1.0), (Button::default(), Some("selected")));
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }]), "{:?}", h.app.session.selection);
        assert_eq!(selecting.json()["sphere_press"]["kind"], "edge");
        assert_eq!(selecting.json()["sphere_press"]["pulls"], true, "an edge is pulled round (`round`)");
        assert_eq!(
            right(&mut h, &mut selecting, &mut design, edge.as_ref(), grip(true, false), 1.1),
            (Button::default(), None),
            "held: still the press's"
        );
        // The frame keeps the blanked grip, so a held one reads as going on again every frame:
        // that is the same press, not a second one (which would take the whole part).
        assert_eq!(
            right(&mut h, &mut selecting, &mut design, edge.as_ref(), grip(true, true), 1.15),
            (Button::default(), None),
            "held: not pressed again"
        );
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::Edge { .. }]), "{:?}", h.app.session.selection);
        assert!(selecting.adding(0), "held, it makes the other hand's Select add, as a grip does");
        right(&mut h, &mut selecting, &mut design, edge.as_ref(), grip(false, false), 1.2);
        assert!(selecting.json()["sphere_press"].is_null() && !selecting.adding(0));
        // Onto the face, alone again: it takes the edge's place.
        sphere(&mut h, &mut selecting, &mut design, &t, face.as_ref(), 2.0);
        assert_eq!(right(&mut h, &mut selecting, &mut design, face.as_ref(), grip(true, true), 3.0).1, Some("selected"));
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::Face { .. }]), "{:?}", h.app.session.selection);
        right(&mut h, &mut selecting, &mut design, face.as_ref(), grip(false, false), 3.1);
        // The left grip goes on with the sphere on the face: it holds the model at once, and
        // makes the right grip's presses add.
        selecting.take_grip(0, &grip(true, true));
        assert!(selecting.adding(1));
        // The model turns in the left hand; the sphere comes onto the corner, then the edge.
        for (k, (piece, kind)) in [(&corner, "corner"), (&edge, "edge")].into_iter().enumerate() {
            let now = 5.0 + 2.0 * k as f64;
            sphere(&mut h, &mut selecting, &mut design, &t, piece.as_ref(), now);
            assert_eq!(selecting.json()["sphere"]["kind"], kind);
            let (button, did) = right(&mut h, &mut selecting, &mut design, piece.as_ref(), grip(true, true), now + 0.5);
            assert_eq!((button, did), (Button::default(), Some("added")), "{kind}: added, and no second hand on the model");
            selecting.take_grip(0, &grip(true, false));
            assert!(selecting.adding(1), "the left hand goes on holding the model, and adding");
            right(&mut h, &mut selecting, &mut design, piece.as_ref(), grip(false, false), now + 0.6);
        }
        assert!(
            matches!(h.app.session.selection.as_slice(), [Sel::Face { .. }, Sel::Vertex { .. }, Sel::Edge { .. }]),
            "{:?}",
            h.app.session.selection
        );
        sphere(&mut h, &mut selecting, &mut design, &t, edge.as_ref(), 10.0);
        let state = selecting.json();
        assert_eq!(
            (&state["selection"]["count"], &state["selection"]["corners"], &state["adding"]["right"]),
            (&json!(3), &json!(1), &json!(true)),
            "{state}"
        );
        // A press on one that is in takes it out.
        assert_eq!(right(&mut h, &mut selecting, &mut design, edge.as_ref(), grip(true, true), 20.0).1, Some("removed"));
        right(&mut h, &mut selecting, &mut design, edge.as_ref(), grip(false, false), 20.1);
        assert_eq!(h.app.session.selection.len(), 2);
        // Off every element: the right grip is a grab, here joining the left hand's.
        sphere(&mut h, &mut selecting, &mut design, &t, None, 21.0);
        assert_eq!(right(&mut h, &mut selecting, &mut design, None, grip(true, true), 22.0), (taken, None), "on nothing: the model's grab");
        assert_eq!(h.app.session.selection.len(), 2, "and nothing is selected or cleared by it");
        right(&mut h, &mut selecting, &mut design, None, grip(false, false), 22.1);
        selecting.take_grip(0, &grip(false, false));
        // Alone, on nothing: a grab too.
        assert_eq!(right(&mut h, &mut selecting, &mut design, None, grip(true, true), 23.0), (taken, None));
        right(&mut h, &mut selecting, &mut design, None, grip(false, false), 23.1);
        // While a tool has the picks the grip selects nothing, whatever was lit a frame ago.
        sphere(&mut h, &mut selecting, &mut design, &t, face.as_ref(), 24.0);
        h.app.start("solid.fillet");
        assert!(vr_point::wanted(&h.app));
        assert_eq!(right(&mut h, &mut selecting, &mut design, face.as_ref(), grip(true, true), 25.0), (taken, None));
    }

    /// A 50 × 30 rectangle sketched on XY beside nothing else, shown, nothing selected; the
    /// model at real size, its origin a metre up and half a metre ahead; and the profile as the
    /// sphere finds it 2 mm over the point (20, 10) of it.
    fn sketched() -> (Harness, Transform, vr_grab::Touched) {
        let mut h = Harness::new();
        solidcraft_ui_egui::i18n::install();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.app.run("sketch.rectangle.two_point", json!({"p0":[0,0],"p1":[50,30]})).unwrap();
        h.app.run("sketch.finish", json!({})).unwrap();
        h.settle();
        h.app.set_origin_shown(false);
        h.app.session.selection.clear();
        let t = Transform { translation: [0.0, 1.0, -0.5], ..Transform::MILLIMETRES };
        let world = vr_grab::shown_world(&h.app);
        let found = vr_grab::profile(&world, &vr_grab::sketches(&h.app), [20.0, 10.0, 2.0], 5.0, None).expect("in the rectangle").0;
        (h, t, found)
    }

    /// The Extrude dialog's distance as its field holds it, as a number.
    fn distance(h: &Harness) -> Option<f64> {
        match h.app.dialog.as_ref().map(|d| &d.kind) {
            Some(solidcraft_ui_egui::dialogs::Kind::Extrude { distance, .. }) => {
                let number: String = distance.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-')).collect();
                number.parse().ok()
            }
            _ => None,
        }
    }

    /// The right grip pressed on a profile and let go selects it; pressed and pulled 8 mm out
    /// of the sketch's plane it starts Extrude on it, and the hand goes on pulling the arrow:
    /// the distance is where the hand is over the plane from the first frame, the arrow stands
    /// where the hand took hold (not on the shape's middle) and stays there once let go, with
    /// Extrude left open. Pulled through to the other side the distance is negative, as the
    /// arrow has it. A hand sliding over the plane, or a model moved under a hand at rest,
    /// pulls nothing; nor does anything with the handles switched off.
    #[test]
    fn a_profile_pulled_out_of_its_plane_starts_extrude_under_the_hand() {
        let (mut h, t, profile) = sketched();
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let mut handles = Handles::default();
        let radius = 0.005;
        // The sphere's middle in the room, `up` mm over the point (x, 10) of the sketch's plane.
        let ball = |x: f64, up: f64| t.apply([x, 10.0, up]);
        let mut frame = |h: &mut Harness, selecting: &mut Selecting, handles: &mut Handles, button: Button, at: [f64; 3], now: f64| {
            let (mut select, mut grab) = (Button::default(), button);
            handles.take(1, &mut select, &mut grab);
            selecting.sphere_grip(&mut h.app, &mut design, &mut grab, Some(&profile), now);
            selecting.take_grip(1, &grab);
            let started = selecting.pull_out(&mut h.app, handles, Some(at), Some(&t), true);
            let hands = [HandInput::NONE, HandInput::NONE];
            let step = crate::handles::Step {
                enabled: true,
                transform: Some(&t),
                hands: &hands,
                rays: [false; 2],
                ray_length: [3.0; 2],
                balls: [None, Some((at, radius))],
                now,
            };
            handles.step(&mut h.app, step);
            (grab, started)
        };
        let lit = |h: &mut Harness, selecting: &mut Selecting, now: f64| {
            let mut design = DesignPointer::default();
            sphere(h, selecting, &mut design, &t, Some(&profile), now);
        };
        lit(&mut h, &mut selecting, 0.0);
        let state = selecting.json();
        assert_eq!((state["sphere"]["kind"].as_str(), state["sphere"]["hand"].as_str()), (Some("profile"), Some("right")));
        let (_, at) = selecting.signs()[1].clone().expect("the profile's sign, where the sphere touches it");
        let want = t.apply([20.0, 10.0, 0.0]);
        assert!((0..3).all(|k| (at[k] - want[k]).abs() < 1e-9), "{at:?}");
        // Pressed, moved 5 mm out and 3 cm along, and let go: selected, and that is all.
        assert_eq!(frame(&mut h, &mut selecting, &mut handles, grip(true, true), ball(20.0, 2.0), 1.0), (Button::default(), false));
        assert!(matches!(h.app.session.selection.as_slice(), [Sel::Profile { index: 0, .. }]), "{:?}", h.app.session.selection);
        assert_eq!(selecting.json()["sphere_press"], json!({"kind": "profile", "pulls": true}));
        assert!(!frame(&mut h, &mut selecting, &mut handles, grip(true, false), ball(50.0, 7.0), 1.1).1, "5 mm out of the plane, 3 cm along it");
        // The model carried 5 cm off by the other hand, the right hand at rest: nothing is pulled.
        let carried = Transform { translation: [0.0, 1.0, -0.45], ..t };
        assert!(!selecting.pull_out(&mut h.app, &mut handles, Some(ball(50.0, 7.0)), Some(&carried), true));
        // With the handles off there is no arrow to go on with: nothing starts.
        assert!(!selecting.pull_out(&mut h.app, &mut handles, Some(ball(20.0, 14.0)), Some(&t), false));
        frame(&mut h, &mut selecting, &mut handles, grip(false, false), ball(20.0, 14.0), 1.2);
        assert!(h.app.dialog.is_none() && selecting.json()["last"] == "selected" && selecting.json()["sphere_press"].is_null());
        // Pressed again, and pulled: 8 mm is not yet over the threshold, 12 mm is.
        lit(&mut h, &mut selecting, 9.0);
        frame(&mut h, &mut selecting, &mut handles, grip(true, true), ball(20.0, 2.0), 10.0);
        assert!(!frame(&mut h, &mut selecting, &mut handles, grip(true, false), ball(20.0, 9.9), 10.1).1);
        assert!(h.app.dialog.is_none());
        let (grab, started) = frame(&mut h, &mut selecting, &mut handles, grip(true, false), ball(20.0, 14.0), 10.2);
        assert!(started && grab == Button::default());
        assert_eq!(selecting.json()["last"], "pulled");
        assert!(distance(&h).is_some(), "Extrude is open on it: {:?}", h.app.dialog.as_ref().map(|d| &d.kind));
        assert!(matches!(h.app.dialog.as_ref().and_then(|d| d.inputs.first()).map(|i| i.items.as_slice()), Some([Sel::Profile { index: 0, .. }])));
        // The hand has the arrow at once: the distance is where it is over the plane.
        let state = handles.json();
        assert_eq!(
            (state["pull"]["hand"].as_str(), state["pull"]["by"].as_str(), state["pull"]["field"].as_str()),
            (Some("right"), Some("grab"), Some("primary")),
            "{state}"
        );
        assert!((state["pull"]["value"].as_f64().unwrap() - 14.0).abs() < 1e-6, "{state}");
        assert!(handles.pulling() && !handles.beginning());
        // The next frame it is in the dialog, whatever the pace; the grip is the pull's now.
        let (grab, started) = frame(&mut h, &mut selecting, &mut handles, grip(true, false), ball(20.0, 14.0), 10.21);
        assert!(!started && grab == Button::default());
        assert_eq!(distance(&h), Some(14.0));
        assert!(selecting.json()["sphere_press"].is_null(), "the grip is the handle's from here");
        // It follows the hand, and through to the other side it is negative.
        frame(&mut h, &mut selecting, &mut handles, grip(true, false), ball(20.0, 25.0), 11.0);
        assert_eq!(distance(&h), Some(25.0));
        frame(&mut h, &mut selecting, &mut handles, grip(true, false), ball(20.0, -6.0), 12.0);
        assert_eq!(distance(&h), Some(-6.0));
        frame(&mut h, &mut selecting, &mut handles, grip(true, false), ball(20.0, 18.0), 13.0);
        // Let go: Extrude stays open with what was pulled, its arrow where the hand took hold.
        frame(&mut h, &mut selecting, &mut handles, grip(false, false), ball(20.0, 18.0), 13.1);
        assert!(!handles.pulling());
        assert_eq!(distance(&h), Some(18.0));
        frame(&mut h, &mut selecting, &mut handles, grip(false, false), ball(60.0, 40.0), 14.0);
        let state = handles.json();
        let foot = &state["shown"][0]["at"];
        let want = t.apply([20.0, 10.0, 18.0]);
        assert!(
            (foot[0].as_f64().unwrap() - want[0]).abs() < 1e-9 && (foot[1].as_f64().unwrap() - want[1]).abs() < 1e-9,
            "over the grab point, not the middle (25, 15): {state}"
        );
        // Taken again by its ball, it goes on from there.
        let top = [want[0], want[1], want[2] + 0.02];
        frame(&mut h, &mut selecting, &mut handles, grip(false, false), top, 15.0);
        let (grab, _) = frame(&mut h, &mut selecting, &mut handles, grip(true, true), top, 15.1);
        assert_eq!(grab, Button::default());
        assert_eq!(handles.json()["pull"]["value"], 18.0);
    }

    /// A flat face is pulled out as a profile is: Extrude starts on it, the hand on its arrow.
    /// An adding press that took the face out of the selection still pulls it: it is put back.
    #[test]
    fn a_flat_face_pulled_out_starts_extrude_on_it() {
        let (mut h, _) = block();
        solidcraft_ui_egui::i18n::install();
        let t = Transform { translation: [0.0, 1.0, -0.5], ..Transform::MILLIMETRES };
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let mut handles = Handles::default();
        let world = vr_grab::shown_world(&h.app);
        let top =
            vr_grab::touched(world.body("Block").unwrap(), [3.0, 1.0, 6.0], 2.0, SelectFilter::All, None).map(|found| found.0).expect("the top face");
        sphere(&mut h, &mut selecting, &mut design, &t, Some(&top), 0.0);
        // Selected by a press, then pressed again with the left grip held: taken out.
        let mut right = grip(true, true);
        selecting.sphere_grip(&mut h.app, &mut design, &mut right, Some(&top), 1.0);
        selecting.sphere_grip(&mut h.app, &mut design, &mut grip(false, false), Some(&top), 1.1);
        selecting.take_grip(0, &grip(true, true));
        let mut right = grip(true, true);
        assert_eq!(selecting.sphere_grip(&mut h.app, &mut design, &mut right, Some(&top), 5.0), Some(Selected::Removed(Kind::Face)));
        assert!(h.app.session.selection.is_empty());
        // Pulled 1 cm up out of the face.
        let at = |up: f64| t.apply([3.0, 1.0, 6.0 + up]);
        assert!(!selecting.pull_out(&mut h.app, &mut handles, Some(at(0.0)), Some(&t), true));
        assert!(selecting.pull_out(&mut h.app, &mut handles, Some(at(10.0)), Some(&t), true));
        assert!(
            matches!(h.app.dialog.as_ref().and_then(|d| d.inputs.first()).map(|i| i.items.as_slice()), Some([Sel::Face { .. }])),
            "Extrude on the face"
        );
        let (mut select, mut grab) = (Button::default(), grip(true, false));
        handles.take(1, &mut select, &mut grab);
        assert_eq!(grab, Button::default(), "the grip is the pull's");
        let hands = [HandInput::NONE, HandInput::NONE];
        handles.step(
            &mut h.app,
            crate::handles::Step {
                enabled: true,
                transform: Some(&t),
                hands: &hands,
                rays: [false; 2],
                ray_length: [3.0; 2],
                balls: [None, Some((at(10.0), 0.005))],
                now: 5.2,
            },
        );
        let state = handles.json();
        assert!((state["pull"]["value"].as_f64().expect("the hand pulls the arrow") - 11.0).abs() < 1e-6, "11 mm over the face: {state}");
        // An edge is not pulled out into an Extrude: it is pulled round (`round`'s tests).
        let (mut h, _) = block();
        let (mut selecting, mut design) = (Selecting::default(), DesignPointer::default());
        let world = vr_grab::shown_world(&h.app);
        let edge = vr_grab::touched(world.body("Block").unwrap(), [4.0, 5.5, 5.5], 2.0, SelectFilter::All, None).map(|found| found.0);
        sphere(&mut h, &mut selecting, &mut design, &t, edge.as_ref(), 0.0);
        selecting.sphere_grip(&mut h.app, &mut design, &mut grip(true, true), edge.as_ref(), 1.0);
        let mut handles = Handles::default();
        assert!(!selecting.pull_out(&mut h.app, &mut handles, Some([0.0, 1.0, 0.0]), Some(&t), true));
        assert!(selecting.pull_out(&mut h.app, &mut handles, Some([0.0, 1.1, 0.1]), Some(&t), true));
        assert!(!matches!(h.app.dialog.as_ref().map(|d| &d.kind), Some(solidcraft_ui_egui::dialogs::Kind::Extrude { .. })), "no Extrude");
    }
}
