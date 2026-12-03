//! The grab sphere on the right controller (docs/vr.md; its maths in `solidcraft_vr::grab_sphere`):
//! its size from the right stick, what of the design it is on, and its drawing ([`draw`]).
//!
//! - It is a pointer held in the hand. With nothing open, which corner, edge or face of the bodies
//!   it touches it is on, or which closed shape of a shown sketch it is in, is decided on the
//!   exact geometry (`vr_grab`: a body's exact box only to rule it out, then its exact distance
//!   from the middle, or the middle inside it; then `vr_grab::touched` and `vr_grab::profile`).
//!   That can take longer than a frame, so it is asked beside the frames on a thread of its own,
//!   one question at a time, and the last answer is used.
//! - In an open sketch (`sketch_edit`) its size chooses among several things in it
//!   ([`GrabSphere::reach`]): at its smallest step (where it starts) a point before a curve, at
//!   the next the nearer of the two, at the largest and past it everything in it together.
//!   Whatever is alone in it is taken at every size. With nothing open its size chooses nothing:
//!   it is on a corner, an edge, a face or a profile at every size.
//! - What it is on is lit in the sphere's own colour and selected by the right grip or trigger
//!   (`select`); the sphere reddens while it is on something. It moves nothing: on nothing, the
//!   right grip holds the model, as the left one does.
//! - In an open sketch the same thread answers which body corner or edge the ball is on, for the
//!   sketch to tie to (`vr_sketch_edit::model_under_in`, [`Input::sketch`]): that walks the bodies'
//!   exact edges, which on a big body takes far longer than a frame. The sketch's editing
//!   (`sketch_edit`) takes the last answer ([`GrabSphere::sketch_answer`]) for the design and the
//!   size it was asked in.

mod draw;

pub(crate) use draw::{Look, SphereGpu};

use std::sync::{Arc, mpsc};

use serde_json::{Value, json};
use solidcraft_engine::doc::{ModelBody, ModelState};
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_grab;
use solidcraft_ui_egui::vr_settings::SelectFilter;
use solidcraft_vr::controller_fit::Fit;
use solidcraft_vr::grab_sphere::{self as sphere, Size};
use solidcraft_vr::room::Transform;
use solidcraft_xr::input::Pulse;
use solidcraft_xr::view::Pose;

/// The hand the sphere is on: the right (its index, left first).
pub(crate) const HAND: usize = 1;

/// The grab sphere between frames.
#[derive(Default)]
pub(crate) struct GrabSphere {
    size: Size,
    touch: Touch,
    /// Where its middle is in the room this frame (metres); `None` while the right grip is not
    /// tracked.
    centre: Option<[f64; 3]>,
    /// It is on a point, a curve or a dimension's value of the open sketch (`sketch_edit`).
    sketch: bool,
}

/// What the frame gives the sphere ([`GrabSphere::step`]).
pub(crate) struct Input<'a> {
    /// The right grip's pose, while tracked.
    pub grip: Option<Pose>,
    /// The user's fit of the right controller (Preferences › XR › VR › Controllers): the sphere
    /// stands on the controller's model where it is drawn, so it moves with it.
    pub fit: Fit,
    /// Where the model is in the room, once placed.
    pub transform: Option<&'a Transform>,
    /// Seconds since the last frame.
    pub dt: f64,
    /// The sphere is a pointer now (nothing is open and the filter does not ask for parts): which
    /// corner, edge, face or profile it is on is asked, as this filter lets it. `None`: it is on
    /// nothing.
    pub entities: Option<SelectFilter>,
    /// In an open sketch, with no pointer asked for: which body corner or edge the ball is on, for
    /// the sketch ([`GrabSphere::sketch_answer`]).
    pub sketch: Option<SketchAsk>,
}

/// What the sketch's editing asks of the bodies under the ball ([`Input::sketch`]): what it was on
/// last (held a little past the ball's reach).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SketchAsk {
    pub held: Option<vr_grab::Touched>,
}

/// The body corner or edge the ball is on, for an open sketch (`vr_sketch_edit::model_under_in`):
/// asked in the design `design` (its uid and revision) with the ball at `centre` of `radius`
/// (model units); `serial` tells one answer from the next.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SketchAnswer {
    pub design: (u64, u64),
    pub centre: [f64; 3],
    pub radius: f64,
    pub on: Option<solidcraft_ui_egui::vr_sketch_edit::On>,
    pub serial: u64,
}

impl GrabSphere {
    /// Whether it is on something of the design now (the last answer): the right grip and trigger
    /// are then that thing's, and the sphere is drawn red.
    pub(crate) fn touching(&self) -> bool {
        self.touch.over.is_some() || self.sketch
    }

    /// Whether it is on something of the open sketch this frame (`sketch_edit`, which asks that
    /// itself): it is red then, and the right grip is that thing's.
    pub(crate) fn on_sketch(&mut self, on: bool) {
        self.sketch = on;
    }

    /// One frame: the size eases, what it is on is taken from the last answer and asked again for
    /// where it is now. It is on something only while the model is placed, no dialog, tool or
    /// sketch is open (`vr_grab::can_grab`) and a filter is given.
    pub(crate) fn step(&mut self, app: &mut SolveApp, input: Input<'_>) {
        self.size.ease(input.dt);
        self.centre = input.grip.as_ref().and_then(|grip| sphere::centre(grip, &input.fit));
        let world = vr_grab::shown_world(app);
        self.touch.poll(&world);
        let filter = input.entities.filter(|_| vr_grab::can_grab(app));
        let asking = match (filter, input.sketch) {
            (Some(filter), _) => Some(Asking::Pointer(filter)),
            (None, Some(sketch)) => Some(Asking::Sketch(sketch.held)),
            (None, None) => None,
        };
        match (asking, input.transform, self.centre) {
            (Some(asking), Some(transform), Some(centre)) => self.touch.ask(app, world, transform, centre, self.size.radius(), asking),
            _ => self.touch.forget(),
        }
    }

    /// The last answer for an open sketch: the body corner or edge the ball is on, and the design
    /// and the ball it was asked for ([`Input::sketch`]). `None` before one comes, or once the
    /// sketch asks nothing.
    pub(crate) fn sketch_answer(&self) -> Option<&SketchAnswer> {
        self.touch.sketch.as_ref()
    }

    /// The corner, edge, face or profile the ball is on now (the last answer), while it is a
    /// pointer ([`Input::entities`]).
    pub(crate) fn over(&self) -> Option<&vr_grab::Touched> {
        self.touch.over.as_ref()
    }

    /// How far the sphere's size has it choose among several things of an open sketch in it: a
    /// point first, the nearer of a point and a curve, or everything together (`sketch_edit`).
    /// With nothing open the size chooses nothing.
    pub(crate) fn reach(&self) -> sphere::Reach {
        self.size.reach()
    }

    /// The right stick's up and down this frame (`y`, up positive): they size the sphere while it
    /// is `free` (doing nothing else); otherwise a push it makes steps nothing afterwards. The
    /// buzz of a step.
    pub(crate) fn stick(&mut self, y: f32, dt: f64, free: bool) -> Option<Pulse> {
        if free {
            self.size.stick(y, dt)
        } else {
            self.size.taken(y);
            None
        }
    }

    /// It is on nothing any more (the headset was taken off, or the session ends).
    pub(crate) fn let_go(&mut self) {
        self.touch.forget();
        self.sketch = false;
    }

    /// The ball this frame: its middle in the room and its radius (metres); `None` while the right
    /// grip is not tracked. What a handle on the model is touched with (`handles`).
    pub(crate) fn ball(&self) -> Option<([f64; 3], f64)> {
        self.centre.map(|centre| (centre, self.size.radius()))
    }

    /// How the sphere is drawn this frame: where, how big, and in which colour (the theme's
    /// error red while it is on something, else its neutral shadow); `None` while the right grip
    /// is not tracked.
    pub(crate) fn look(&self) -> Option<Look> {
        let centre = self.centre?;
        let radius = self.size.radius();
        let t = solidcraft_theme::Tokens::get();
        let colour = egui::Rgba::from(if self.touching() { t.error } else { t.figure_shadow });
        let alpha = sphere::RIM_ALPHA * sphere::opacity(radius) as f32;
        Some(Look { centre, radius, colour: [colour.r(), colour.g(), colour.b()], alpha, power: sphere::RIM_POWER })
    }

    /// The sphere as data, for `vr.state`: its radius (and the one it eases to), where it is, the
    /// bodies it touches, and what of the design it is on (`on`: `edge`, `corner`, `face` or
    /// `profile`, or null; `selecting.sphere` says more).
    pub(crate) fn state(&self) -> Value {
        let on = self.touch.over.as_ref().map(|piece| match piece {
            vr_grab::Touched::Edge { .. } => "edge",
            vr_grab::Touched::Corner { .. } => "corner",
            vr_grab::Touched::Face { .. } => "face",
            vr_grab::Touched::Profile { .. } => "profile",
        });
        json!({
            "radius": self.size.radius(),
            "target_radius": self.size.target(),
            "reach": self.size.reach().name(),
            "centre": self.centre,
            "touching": self.touch.bodies,
            "on": on,
        })
    }
}

/// What the sphere touches and is on: asked beside the frames ([`touched`]), one question at a
/// time, the last answer kept.
#[derive(Default)]
struct Touch {
    worker: Option<Worker>,
    /// The worker could not be started, or stopped: nothing is touched from then on.
    failed: bool,
    /// A question is out and not answered yet.
    asked: bool,
    /// Numbers the questions; an answer to one asked before [`Touch::from`] is not taken.
    serial: u64,
    from: u64,
    /// The bodies touched, by the last answer taken.
    bodies: Vec<String>,
    /// The corner, edge or face of them, or the sketch profile, the ball is on, by the last
    /// answer taken, as the filter last asked with lets it.
    over: Option<vr_grab::Touched>,
    /// The last answer for an open sketch ([`Input::sketch`]).
    sketch: Option<SketchAnswer>,
    /// What was asked last: as a pointer with a filter, or for a sketch.
    mode: Option<Mode>,
    /// The bodies that may be touched (their places in the world's bodies) and the sketches whose
    /// shapes the ball may be in, with the design, its revision and the world they were found for.
    touchable: Option<((u64, u64, usize), Arc<ModelState>, Arc<Vec<usize>>, Arc<Vec<u64>>)>,
    /// The ball last asked about (its middle and radius, model units) and what it was asked in:
    /// a ball that has not moved or changed noticeably since is not asked about again.
    last: Option<([f64; 3], f64, (u64, u64, usize))>,
}

/// How far (a share of its radius) the ball moves, or its radius changes, before what it touches
/// is asked again.
const ASK_AGAIN: f64 = 0.02;

/// The thread that answers, and the way to it and back.
struct Worker {
    asks: mpsc::Sender<Ask>,
    answers: mpsc::Receiver<Answer>,
}

/// What is asked: what the ball touches and is on as a pointer, as this filter lets it; or, in an
/// open sketch, which body corner or edge it is on (what it was on given).
#[derive(Clone, Debug, PartialEq)]
enum Asking {
    Pointer(SelectFilter),
    Sketch(Option<vr_grab::Touched>),
}

/// What was asked last, to tell when the kind of question changed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Pointer(SelectFilter),
    Sketch,
}

/// A question: which of `bodies` (places in `world`'s bodies) the ball at `centre` of `radius`
/// (model units) touches, and what of them, or which profile of `sketches`, it is on (as a
/// pointer); or which body corner or edge it is on (for a sketch). `design`: the design's uid and
/// revision it is asked in.
struct Ask {
    serial: u64,
    design: (u64, u64),
    world: Arc<ModelState>,
    bodies: Arc<Vec<usize>>,
    sketches: Arc<Vec<u64>>,
    centre: [f64; 3],
    radius: f64,
    /// As a pointer, what the ball is on is asked as this filter lets it; `None`: for a sketch.
    filter: Option<SelectFilter>,
    /// What it was on, held a little past its reach.
    held: Option<vr_grab::Touched>,
}

/// The answer to the question `serial` in `world`.
struct Answer {
    serial: u64,
    world: Arc<ModelState>,
    reply: Reply,
}

/// As a pointer: the bodies touched, by name, and the corner, edge or face of them, or the sketch
/// profile, the ball is on. For a sketch: the body corner or edge it is on, with the question's
/// design and ball.
enum Reply {
    Pointer { touched: Vec<String>, over: Option<vr_grab::Touched> },
    Sketch(SketchAnswer),
}

impl Touch {
    /// Take the worker's answers: the last counts, when it is for a question asked since the last
    /// [`Touch::forget`] and for the world shown now.
    fn poll(&mut self, world: &Arc<ModelState>) {
        let Some(worker) = &self.worker else { return };
        loop {
            match worker.answers.try_recv() {
                Ok(answer) => {
                    self.asked = false;
                    if answer.serial >= self.from && Arc::ptr_eq(&answer.world, world) {
                        match answer.reply {
                            Reply::Pointer { touched, over } => {
                                self.bodies = touched;
                                self.over = over;
                            }
                            Reply::Sketch(found) => self.sketch = Some(found),
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    log::warn!("VR: the grab sphere's touch stopped");
                    self.worker = None;
                    self.failed = true;
                    self.asked = false;
                    self.bodies.clear();
                    self.over = None;
                    self.sketch = None;
                    break;
                }
            }
        }
    }

    /// Ask what the ball at `centre` of `radius` (room, metres) touches and is on, as `asking`
    /// says, the model placed by `transform`, unless a question is out: the bodies that may be
    /// touched and the sketches shown are found again when the design, its revision or the world
    /// shown changed. Nothing here measures the bodies: the worker does.
    fn ask(&mut self, app: &SolveApp, world: Arc<ModelState>, transform: &Transform, centre: [f64; 3], radius: f64, asking: Asking) {
        let key = (app.session.uid, app.session.revision, Arc::as_ptr(&world) as usize);
        if self.touchable.as_ref().is_none_or(|(k, ..)| *k != key) {
            let (world, bodies) = vr_grab::touchable(app);
            self.touchable = Some((key, world, Arc::new(bodies), Arc::new(vr_grab::sketches(app))));
            // What the last answer touched may be gone.
            if !self.bodies.is_empty() {
                self.bodies.clear();
            }
            self.over = None;
        }
        // Another kind of question, or another filter: what the ball was on may not be let
        // through any more, and a ball that has not moved is asked about again.
        let mode = match asking {
            Asking::Pointer(filter) => Mode::Pointer(filter),
            Asking::Sketch(_) => Mode::Sketch,
        };
        if self.mode != Some(mode) {
            self.mode = Some(mode);
            self.over = None;
            self.bodies.clear();
            self.sketch = None;
            self.last = None;
        }
        if self.asked || self.failed {
            return;
        }
        if self.worker.is_none() {
            self.worker = start();
            self.failed = self.worker.is_none();
        }
        let (Some(worker), Some((_, world, bodies, sketches))) = (&self.worker, &self.touchable) else { return };
        let (middle, reach) = (transform.to_model(centre), radius / transform.scale);
        let same = self.last.is_some_and(|(m, r, k)| {
            let moved = (0..3).map(|i| (middle[i] - m[i]).powi(2)).sum::<f64>().sqrt();
            k == key && moved <= ASK_AGAIN * r && (reach - r).abs() <= ASK_AGAIN * r
        });
        if same {
            return;
        }
        let (filter, held) = match asking {
            Asking::Pointer(filter) => (Some(filter), self.over.clone()),
            Asking::Sketch(held) => (None, held),
        };
        let ask = Ask {
            serial: self.serial,
            design: (key.0, key.1),
            world: world.clone(),
            bodies: bodies.clone(),
            sketches: sketches.clone(),
            centre: middle,
            radius: reach,
            filter,
            held,
        };
        self.serial += 1;
        if worker.asks.send(ask).is_ok() {
            self.asked = true;
            self.last = Some((middle, reach, key));
        } else {
            self.worker = None;
            self.failed = true;
        }
    }

    /// What it touched goes out, and an answer to a question asked before now is not taken.
    fn forget(&mut self) {
        self.bodies.clear();
        self.over = None;
        self.sketch = None;
        self.from = self.serial;
        self.last = None;
    }
}

/// The answer to `ask`, measured on the exact geometry (what the worker does, and only it).
fn respond(ask: &Ask) -> Reply {
    match ask.filter {
        Some(filter) => {
            let (touched, over) = touched(&ask.world, &ask.bodies, &ask.sketches, ask.centre, ask.radius, filter, ask.held.as_ref());
            Reply::Pointer { touched, over }
        }
        None => {
            let on = solidcraft_engine::kernel::guard("the grab sphere's touch in a sketch", || {
                Ok(solidcraft_ui_egui::vr_sketch_edit::model_under_in(&ask.world, &ask.bodies, ask.centre, ask.radius, ask.held.as_ref()))
            })
            .ok()
            .flatten();
            Reply::Sketch(SketchAnswer { design: ask.design, centre: ask.centre, radius: ask.radius, on, serial: ask.serial })
        }
    }
}

/// Start the thread that answers what the sphere touches. `None` (and a line in the log) when it
/// cannot start: nothing is touched then.
fn start() -> Option<Worker> {
    let (asks, questions) = mpsc::channel::<Ask>();
    let (replies, answers) = mpsc::channel::<Answer>();
    let spawned = solidcraft_engine::kernel::kernel_thread("vr-grab-sphere").spawn(move || {
        while let Ok(mut ask) = questions.recv() {
            // Only the latest question matters.
            while let Ok(newer) = questions.try_recv() {
                ask = newer;
            }
            let reply = respond(&ask);
            if replies.send(Answer { serial: ask.serial, world: ask.world, reply }).is_err() {
                break;
            }
        }
    });
    match spawned {
        Ok(_) => Some(Worker { asks, answers }),
        Err(e) => {
            log::warn!("VR: the grab sphere cannot touch anything: {e}");
            None
        }
    }
}

/// The names of the bodies of `world` at `bodies` (places in its bodies) that the ball at
/// `centre` of `radius` (model units) touches ([`touches`]), and what the ball is on, as `filter`
/// lets it (`held`: what it was on), on the exact geometry: the corner, edge or face of the
/// touched bodies (`vr_grab::touched`; of several bodies', a corner before an edge before a face,
/// then the nearest), or the profile of `sketches` it is in (`vr_grab::profile`), in the order
/// `vr_grab::first` gives. A body whose pieces cannot be measured gives none; a panic in the
/// kernel is that body's loss alone.
fn touched(
    world: &ModelState,
    bodies: &[usize],
    sketches: &[u64],
    centre: [f64; 3],
    radius: f64,
    filter: SelectFilter,
    held: Option<&vr_grab::Touched>,
) -> (Vec<String>, Option<vr_grab::Touched>) {
    let mut names = Vec::new();
    let mut piece: Option<(vr_grab::Touched, f64)> = None;
    for body in bodies.iter().filter_map(|i| world.bodies.get(*i)).filter(|b| touches(b, centre, radius)) {
        names.push(body.name.clone());
        if filter == SelectFilter::Parts {
            continue;
        }
        let found =
            solidcraft_engine::kernel::guard("the grab sphere's touch", || Ok(vr_grab::touched(body, centre, radius, filter, held))).ok().flatten();
        if let Some((found, distance)) = found
            && piece.as_ref().is_none_or(|(best, nearest)| (found.rank(), distance) < (best.rank(), *nearest))
        {
            piece = Some((found, distance));
        }
    }
    // Profiles go with the faces.
    let shape = matches!(filter, SelectFilter::All | SelectFilter::Faces).then(|| vr_grab::profile(world, sketches, centre, radius, held)).flatten();
    (names, vr_grab::first(piece, shape))
}

/// Whether the ball at `centre` of `radius` (model units) touches `body`, on its exact geometry:
/// its exact box only rules it out (lying beyond the radius); then its exact distance from the
/// middle within the radius, or the middle inside it, says it does. A body that cannot be
/// measured is not touched; a panic in the kernel is that body's loss alone.
fn touches(body: &ModelBody, centre: [f64; 3], radius: f64) -> bool {
    solidcraft_engine::kernel::guard("the grab sphere's touch", || {
        let bounds = vr_grab::exact_box(body);
        if bounds.is_some_and(|(lo, hi)| sphere::out_of_reach(centre, radius, lo, hi)) {
            return Ok(false);
        }
        let distance = vr_grab::distance(body, centre);
        if sphere::touches(false, distance, radius) {
            return Ok(true);
        }
        // Farther than the radius from its boundary: touched only from inside it.
        let maybe_inside = bounds.is_none_or(|(lo, hi)| sphere::in_box(centre, lo, hi));
        let inside = maybe_inside && vr_grab::inside(body, centre) == Some(true);
        Ok(sphere::touches(inside, distance, radius))
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_ui_egui::scenario::Harness;

    /// A design with a 10 mm cube at the origin (`Cube`) and a 4 mm one 30 mm along X
    /// (`Small`).
    fn two_cubes() -> Harness {
        let mut h = Harness::new();
        h.app.run("solid.box", json!({"length": 10, "width": 10, "height": 10, "body_name": "Cube"})).unwrap();
        h.app
            .run("solid.box", json!({"length": 4, "width": 4, "height": 4, "corner": [30, 0, 0], "operation": "new", "body_name": "Small"}))
            .unwrap();
        h.settle();
        h
    }

    /// What the ball at `centre` of `radius` touches in `h`'s design, measured as the worker
    /// measures it.
    fn touching(h: &Harness, centre: [f64; 3], radius: f64) -> Vec<String> {
        let (world, bodies) = vr_grab::touchable(&h.app);
        touched(&world, &bodies, &[], centre, radius, SelectFilter::Parts, None).0
    }

    /// The grip where the ball's middle is at `middle` (metres), the controller not turned.
    fn grip(middle: [f64; 3]) -> Pose {
        let offset = sphere::offset();
        Pose { position: [0, 1, 2].map(|k| middle[k] - offset[k]), orientation: [0.0, 0.0, 0.0, 1.0] }
    }

    /// Steps the sphere with its grip at `at` and `entities` asked for until `done` says so. It
    /// waits for the thread's answer, never for a time: the bound only stops a test that hangs.
    fn until(grab: &mut GrabSphere, h: &mut Harness, at: Pose, entities: Option<SelectFilter>, done: &dyn Fn(&GrabSphere) -> bool) {
        let model = Transform::MILLIMETRES;
        let give_up = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !done(grab) && std::time::Instant::now() < give_up {
            grab.step(&mut h.app, Input { grip: Some(at), fit: Fit::NONE, transform: Some(&model), dt: 0.01, entities, sketch: None });
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// The exact distance decides: a ball whose radius reaches the cube's face touches it, one
    /// short of it does not; a ball inside the cube touches it whatever its size; a ball far from
    /// both touches neither, and one big enough touches both.
    #[test]
    fn the_sphere_touches_what_its_radius_reaches_on_the_exact_geometry() {
        let h = two_cubes();
        assert_eq!(touching(&h, [15.0, 5.0, 5.0], 5.5), ["Cube"], "5 mm off its face");
        assert!(touching(&h, [15.0, 5.0, 5.0], 4.5).is_empty(), "short of it");
        assert_eq!(touching(&h, [5.0, 5.0, 5.0], 0.5), ["Cube"], "inside it, 5 mm from every face");
        assert!(touching(&h, [15.0, 15.0, 5.0], 7.0).is_empty(), "off an edge: √50 > 7");
        assert_eq!(touching(&h, [15.0, 15.0, 5.0], 7.1), ["Cube"]);
        assert!(touching(&h, [100.0, 100.0, 100.0], 1.0).is_empty());
        assert_eq!(touching(&h, [20.0, 2.0, 2.0], 10.5), ["Cube", "Small"]);
        assert!(touching(&h, [f64::NAN; 3], 1.0).is_empty(), "a middle that is no point touches nothing");
    }

    /// The thread beside the frames says which corner, edge or face of what it touches the ball
    /// is on: in the 10 mm cube's middle the 1 cm ball reaches its corners (8.7 mm off), which come
    /// before its edges and its faces; with faces asked for it is on a face; taken away, on nothing. Nothing of
    /// the design is lit whole or moved by it.
    #[test]
    fn the_sphere_finds_the_piece_it_is_on_beside_the_frames() {
        let mut h = two_cubes();
        let mut grab = GrabSphere::default();
        // At its largest step (1.87 cm), which reaches the cube's corners from its middle.
        for _ in 0..2 {
            grab.stick(0.0, 0.01, true);
            grab.stick(0.9, 0.01, true);
        }
        let inside = grip([0.005; 3]);
        // Its size eases to the largest: the faces 5 mm off come within it first, then the corners.
        until(&mut grab, &mut h, inside, Some(SelectFilter::All), &|g| matches!(g.over(), Some(vr_grab::Touched::Corner { .. })));
        assert!(matches!(grab.over(), Some(vr_grab::Touched::Corner { body, .. }) if body == "Cube"), "{:?}", grab.over());
        assert_eq!(grab.touch.bodies, ["Cube"]);
        assert!(grab.touching() && h.app.viewport.hover_bodies.is_empty(), "on a piece; no whole body is lit");
        assert_eq!(grab.state()["on"], "corner");
        until(&mut grab, &mut h, inside, Some(SelectFilter::Faces), &|g| matches!(g.over(), Some(vr_grab::Touched::Face { .. })));
        assert!(matches!(grab.over(), Some(vr_grab::Touched::Face { .. })), "{:?}", grab.over());
        until(&mut grab, &mut h, grip([1.0; 3]), Some(SelectFilter::All), &|g| g.over().is_none() && g.touch.bodies.is_empty());
        assert!(!grab.touching() && grab.touch.bodies.is_empty(), "taken away: on nothing");
        // Not a pointer (a tool has the picks, or parts are asked for): on nothing at once.
        until(&mut grab, &mut h, inside, Some(SelectFilter::All), &|g| g.over().is_some());
        grab.step(
            &mut h.app,
            Input { grip: Some(inside), fit: Fit::NONE, transform: Some(&Transform::MILLIMETRES), dt: 0.01, entities: None, sketch: None },
        );
        assert!(grab.over().is_none() && !grab.touching());
    }

    /// In a shown sketch's closed shape the ball is on its profile: 1 mm over a 20 mm square
    /// sketched beside the cubes. On the cube's top face, a sketch drawn on that face is what the
    /// ball is on, not the face; near the cube's edge, the edge still comes first.
    #[test]
    fn the_sphere_in_a_sketchs_closed_shape_is_on_its_profile() {
        let mut h = two_cubes();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.app.run("sketch.rectangle.two_point", json!({"p0":[-40,0],"p1":[-20,20]})).unwrap();
        h.app.run("sketch.finish", json!({})).unwrap();
        h.settle();
        let (world, bodies) = vr_grab::touchable(&h.app);
        let sketches = vr_grab::sketches(&h.app);
        assert_eq!(sketches.len(), 1);
        let on = |centre: [f64; 3], filter: SelectFilter| touched(&world, &bodies, &sketches, centre, 2.0, filter, None).1;
        assert!(matches!(on([-30.0, 10.0, 1.0], SelectFilter::All), Some(vr_grab::Touched::Profile { index: 0, .. })));
        assert!(matches!(on([-30.0, 10.0, 1.0], SelectFilter::Faces), Some(vr_grab::Touched::Profile { .. })), "profiles go with the faces");
        assert_eq!(on([-30.0, 10.0, 1.0], SelectFilter::Edges), None);
        assert_eq!(on([-30.0, 10.0, 1.0], SelectFilter::Parts), None);
        assert_eq!(on([-30.0, 30.0, 1.0], SelectFilter::All), None, "beside the shape");
        // A sketch on the cube's bottom face plane (z 0), reaching under the cube: from below the
        // cube's middle the ball is 1 mm from both; the sketch's shape is what it is on.
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.app.run("sketch.rectangle.two_point", json!({"p0":[2,2],"p1":[8,8]})).unwrap();
        h.app.run("sketch.finish", json!({})).unwrap();
        h.settle();
        let (world, bodies) = vr_grab::touchable(&h.app);
        let sketches = vr_grab::sketches(&h.app);
        let on = |centre: [f64; 3]| touched(&world, &bodies, &sketches, centre, 2.0, SelectFilter::All, None).1;
        assert!(matches!(on([5.0, 5.0, -1.0]), Some(vr_grab::Touched::Profile { .. })), "on the face, its sketch: {:?}", on([5.0, 5.0, -1.0]));
        assert!(matches!(on([5.0, 5.0, 11.0]), Some(vr_grab::Touched::Face { body, .. }) if body == "Cube"), "the top has no sketch");
        assert!(matches!(on([5.0, 0.5, -1.0]), Some(vr_grab::Touched::Edge { .. })), "near the cube's edge, the edge");
    }

    /// With nothing open the sphere's size chooses nothing: at its smallest (where it starts) it
    /// is on a sketch's closed shape it is in, and on a body's edge between its corners, as at any
    /// size.
    #[test]
    fn with_nothing_open_the_smallest_sphere_takes_every_kind() {
        let mut h = two_cubes();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.app.run("sketch.rectangle.two_point", json!({"p0":[-40,0],"p1":[-20,20]})).unwrap();
        h.app.run("sketch.finish", json!({})).unwrap();
        h.settle();
        let (world, bodies) = vr_grab::touchable(&h.app);
        let sketches = vr_grab::sketches(&h.app);
        assert_eq!(GrabSphere::default().reach(), sphere::Reach::Corners, "the smallest: a point first, in an open sketch");
        // The smallest step at real size: 5.3 mm of the model.
        let radius = sphere::STEPS[sphere::START] * 1000.0;
        let on = |centre: [f64; 3]| touched(&world, &bodies, &sketches, centre, radius, SelectFilter::All, None).1;
        assert!(matches!(on([-30.0, 10.0, 1.0]), Some(vr_grab::Touched::Profile { .. })), "{:?}", on([-30.0, 10.0, 1.0]));
        // The 4 mm cube's edge, its corners 2 mm either way: 0.5 mm off its middle with a 1 mm ball.
        let edge = touched(&world, &bodies, &sketches, [32.0, 4.5, 4.0], 1.0, SelectFilter::All, None).1;
        assert!(matches!(edge, Some(vr_grab::Touched::Edge { .. })), "{edge:?}");
    }

    /// A worker with no thread behind it: the test takes its questions and gives its answers.
    fn by_hand(touch: &mut Touch) -> (mpsc::Receiver<Ask>, mpsc::Sender<Answer>) {
        let (asks, questions) = mpsc::channel();
        let (replies, answers) = mpsc::channel();
        touch.worker = Some(Worker { asks, answers });
        (questions, replies)
    }

    /// In an open sketch the frame only asks which body corner or edge the ball is on: the step
    /// sends the question beside it and has no answer until the worker's comes (one question out
    /// at a time); the answer says the design and the ball it was asked for. Once the sketch asks
    /// nothing, it goes.
    #[test]
    fn in_a_sketch_the_body_under_the_ball_is_asked_beside_the_frames() {
        let mut h = two_cubes();
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.settle();
        let mut grab = GrabSphere::default();
        let (questions, replies) = by_hand(&mut grab.touch);
        let model = Transform::MILLIMETRES;
        // 0.5 mm off the cube's corner at (10, 0, 0).
        let at = grip([0.0105, -0.0005, 0.0]);
        let step = |grab: &mut GrabSphere, h: &mut Harness, sketch: Option<SketchAsk>| {
            grab.step(&mut h.app, Input { grip: Some(at), fit: Fit::NONE, transform: Some(&model), dt: 0.01, entities: None, sketch });
        };
        step(&mut grab, &mut h, Some(SketchAsk::default()));
        let ask = questions.try_recv().expect("asked beside the frame");
        assert!(ask.filter.is_none(), "for the sketch");
        assert_eq!(grab.sketch_answer(), None, "nothing measured on the frame");
        step(&mut grab, &mut h, Some(SketchAsk::default()));
        assert!(questions.try_recv().is_err(), "one question out at a time");
        // Answered as the thread answers.
        let reply = respond(&ask);
        replies.send(Answer { serial: ask.serial, world: ask.world.clone(), reply }).unwrap();
        step(&mut grab, &mut h, Some(SketchAsk::default()));
        let answer = grab.sketch_answer().expect("taken").clone();
        assert_eq!(answer.design, (h.app.session.uid, h.app.session.revision));
        assert!((answer.centre[0] - 10.5).abs() < 1e-9 && (answer.radius - sphere::STEPS[sphere::START] * 1000.0).abs() < 1e-9, "{answer:?}");
        assert!(matches!(answer.on, Some(solidcraft_ui_egui::vr_sketch_edit::On::Model { corner: true, .. })), "{answer:?}");
        assert!(!grab.touching() && grab.over().is_none(), "not the pointer's");
        step(&mut grab, &mut h, None);
        assert_eq!(grab.sketch_answer(), None, "the sketch asks nothing: gone");
    }

    /// The stick sizes the sphere only while it is free to; a push made meanwhile steps nothing
    /// afterwards.
    #[test]
    fn the_stick_sizes_the_sphere_only_while_free() {
        let mut grab = GrabSphere::default();
        assert_eq!(grab.stick(0.9, 0.01, false), None);
        assert_eq!(grab.size.target(), sphere::STEPS[sphere::START]);
        assert_eq!(grab.stick(0.9, 0.01, true), None, "the same push, now free");
        grab.stick(0.0, 0.01, true);
        assert_eq!(grab.stick(0.9, 0.01, true), Some(sphere::STEPPED));
        assert_eq!(grab.size.target(), sphere::STEPS[1]);
    }

    /// The sphere is drawn in the theme's shadow colour, and in its error red while it is on
    /// something of the design; without a tracked grip it is not drawn.
    #[test]
    fn the_sphere_reddens_while_it_is_on_something() {
        let mut grab = GrabSphere::default();
        assert!(grab.look().is_none(), "no grip: no ball");
        grab.centre = Some([0.0, 1.0, 0.0]);
        let t = solidcraft_theme::Tokens::get();
        let linear = |c: egui::Color32| {
            let l = egui::Rgba::from(c);
            [l.r(), l.g(), l.b()]
        };
        let plain = grab.look().unwrap();
        assert_eq!(plain.colour, linear(t.figure_shadow));
        assert_eq!(plain.alpha, sphere::RIM_ALPHA);
        // Touching a body without being on a piece of it (deep inside it) is not being on something.
        grab.touch.bodies = vec!["Cube".into()];
        assert_eq!(grab.look().unwrap().colour, linear(t.figure_shadow));
        grab.touch.over = Some(vr_grab::Touched::Face { body: "Cube".into(), index: 0, at: [0.0; 3] });
        assert_eq!(grab.look().unwrap().colour, linear(t.error));
        grab.let_go();
        assert_eq!(grab.look().unwrap().colour, linear(t.figure_shadow));
    }
}
