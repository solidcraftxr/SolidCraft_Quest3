//! The model's outline on the design's reference pictures, for the reference view
//! (`solidcraft_ui_egui::vr_pictures`, shown in the Options window): the shown bodies' display
//! meshes seen straight along each picture's normal, with no perspective
//! (`solidcraft_vr::picture::outline`), laid on the picture in its own measure, so a profile can
//! be compared with the picture whatever the head's place. It is a drawing, nothing of the model
//! is decided by it.
//!
//! Worked out beside the frames, as the grab sphere's touch is: one question out at a time, the
//! latest answer shown, asked again when the design, its revision, the world shown or a picture's
//! place changed. Nothing is asked while the reference view is closed.

use std::sync::{Arc, mpsc};

use solidcraft_engine::doc::ModelState;
use solidcraft_engine::doc::ids::ObjectId;
use solidcraft_ui_egui::SolveApp;
use solidcraft_ui_egui::vr_grab;
use solidcraft_ui_egui::vr_pictures::{self, Outline};
use solidcraft_vr::picture;

/// The most lines one picture's outline is drawn with: a model with more (a very fine mesh) is
/// drawn with its first ones, and the log says so.
const MOST_LINES: usize = 40_000;
/// A line shorter than this part of the picture's width is not drawn.
const SHORTEST: f64 = 1e-5;

/// What an outline was asked for: the design, its revision, the world shown, and the pictures
/// with their corners.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    design: (u64, u64),
    world: usize,
    pictures: Vec<(ObjectId, [[f64; 3]; 4])>,
}

struct Ask {
    key: Key,
    world: Arc<ModelState>,
    /// The bodies drawn: their places in the world's bodies.
    bodies: Vec<usize>,
}

struct Answer {
    key: Key,
    outlines: Vec<Outline>,
}

struct Worker {
    asks: mpsc::Sender<Ask>,
    answers: mpsc::Receiver<Answer>,
}

/// The reference view's outlines, kept up beside the frames.
#[derive(Default)]
pub(crate) struct Pictures {
    worker: Option<Worker>,
    /// The worker could not be started, or stopped: no outline from then on.
    failed: bool,
    /// What is asked and not answered yet.
    asked: Option<Key>,
    /// What the outlines shown are for.
    shown: Option<Key>,
    /// Each outline shown: its picture's canvas id and how many lines it has.
    lines: Vec<(ObjectId, usize)>,
}

impl Pictures {
    /// This frame's step: the worker's answers are taken into the app
    /// (`Services::vr_reference`), and, while the reference view shows (`open`), the outline is
    /// asked for again when what it is of changed. Nothing here reads a mesh: the worker does.
    pub(crate) fn step(&mut self, app: &mut SolveApp, open: bool) {
        self.poll(app);
        if !open || self.failed {
            return;
        }
        let pictures = vr_pictures::shown(app);
        if pictures.is_empty() {
            if !app.services.vr_reference.outlines.is_empty() {
                app.services.vr_reference.outlines = Arc::default();
            }
            self.shown = None;
            self.lines.clear();
            return;
        }
        let world = vr_grab::shown_world(app);
        let key = Key { design: (app.session.uid, app.session.revision), world: Arc::as_ptr(&world) as usize, pictures };
        if self.shown.as_ref() == Some(&key) || self.asked.is_some() {
            return;
        }
        if self.worker.is_none() {
            self.worker = start();
            self.failed = self.worker.is_none();
        }
        let Some(worker) = &self.worker else { return };
        let (world, bodies) = vr_grab::touchable(app);
        if worker.asks.send(Ask { key: key.clone(), world, bodies }).is_ok() {
            self.asked = Some(key);
        } else {
            self.worker = None;
            self.failed = true;
        }
    }

    /// Take the worker's answers: the last one is shown.
    fn poll(&mut self, app: &mut SolveApp) {
        let Some(worker) = &self.worker else { return };
        loop {
            match worker.answers.try_recv() {
                Ok(answer) => {
                    self.asked = None;
                    self.lines = answer.outlines.iter().map(|o| (o.canvas, o.lines.len())).collect();
                    app.services.vr_reference.outlines = Arc::new(answer.outlines);
                    self.shown = Some(answer.key);
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    log::warn!("VR: the reference view's outline stopped");
                    self.worker = None;
                    self.failed = true;
                    self.asked = None;
                    break;
                }
            }
        }
    }

    /// What it holds, for the control channel.
    pub(crate) fn state(&self) -> serde_json::Value {
        serde_json::json!({
            "asked": self.asked.is_some(),
            "failed": self.failed,
            "outlines": self.lines.iter().map(|(canvas, lines)| serde_json::json!({"canvas": canvas, "lines": lines})).collect::<Vec<_>>(),
        })
    }
}

/// Start the thread that works the outlines out. `None` (and a line in the log) when it cannot
/// start: the pictures show without an outline then.
fn start() -> Option<Worker> {
    let (asks, questions) = mpsc::channel::<Ask>();
    let (replies, answers) = mpsc::channel::<Answer>();
    let spawned = solidcraft_engine::kernel::kernel_thread("vr-reference-outline").spawn(move || {
        while let Ok(mut ask) = questions.recv() {
            // Only the latest question matters.
            while let Ok(newer) = questions.try_recv() {
                ask = newer;
            }
            let outlines = outlines(&ask.world, &ask.bodies, &ask.key.pictures);
            if replies.send(Answer { key: ask.key, outlines }).is_err() {
                break;
            }
        }
    });
    match spawned {
        Ok(_) => Some(Worker { asks, answers }),
        Err(e) => {
            log::warn!("VR: the reference view shows no outline: {e}");
            None
        }
    }
}

/// The outline of `bodies` (places in `world`'s bodies) on each of `pictures` (canvas id and
/// corners: bottom-left, bottom-right, top-right, top-left), from the bodies' display meshes. A
/// body whose mesh cannot be made gives no lines; a panic in the kernel is that body's loss alone.
fn outlines(world: &ModelState, bodies: &[usize], pictures: &[(ObjectId, [[f64; 3]; 4])]) -> Vec<Outline> {
    let meshes: Vec<(Vec<[f64; 3]>, Vec<[u32; 3]>)> = bodies
        .iter()
        .filter_map(|i| world.bodies.get(*i))
        .filter_map(|body| {
            solidcraft_engine::kernel::guard("the reference view's outline", || {
                let mesh = body.mesh();
                Ok((mesh.positions.iter().map(|p| [p.x, p.y, p.z]).collect(), mesh.triangles.clone()))
            })
            .ok()
        })
        .collect();
    pictures
        .iter()
        .map(|(canvas, corners)| {
            let mut lines = Vec::new();
            if let Some(wall) = picture::Wall::of(*corners) {
                // Seen from the side the picture's normal points to, looking at the picture.
                let along = wall.normal.map(|c| -c);
                for (positions, triangles) in &meshes {
                    lines.extend(picture::outline(positions, triangles, along).into_iter().filter_map(|[a, b]| on_picture(*corners, a, b)));
                }
            }
            if lines.len() > MOST_LINES {
                log::warn!("VR: the reference view draws {MOST_LINES} of the outline's {} lines", lines.len());
                lines.truncate(MOST_LINES);
            }
            Outline { canvas: *canvas, lines }
        })
        .collect()
}

/// The line from `a` to `b` (model units) on the picture with these corners: its ends across the
/// picture from its left edge and up it from its bottom edge, each 0 to 1 over the picture. How
/// far the ends are from the picture's plane does not count: they are laid flat on it. `None` for
/// a picture with no size and a line too short to draw.
fn on_picture(corners: [[f64; 3]; 4], a: [f64; 3], b: [f64; 3]) -> Option<[[f32; 2]; 2]> {
    let [bl, br, _, tl] = corners;
    let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let (across, up) = (sub(br, bl), sub(tl, bl));
    let (w2, h2) = (dot(across, across), dot(up, up));
    if !(w2.is_finite() && h2.is_finite() && w2 > 1e-18 && h2 > 1e-18) {
        return None;
    }
    let at = |p: [f64; 3]| [dot(sub(p, bl), across) / w2, dot(sub(p, bl), up) / h2];
    let (a, b) = (at(a), at(b));
    // Its length in the picture's widths.
    let long = ((b[0] - a[0]).powi(2) + ((b[1] - a[1]).powi(2) * h2 / w2)).sqrt();
    (long.is_finite() && long >= SHORTEST).then(|| [a.map(|c| c as f32), b.map(|c| c as f32)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_ui_egui::scenario::Harness;

    /// A picture 200 wide and 100 high standing on the Front plane's direction at y = 50, read
    /// from in front (the head toward -Y): across is +X, up is +Z.
    const PICTURE: [[f64; 3]; 4] = [[-100.0, 50.0, 0.0], [100.0, 50.0, 0.0], [100.0, 50.0, 100.0], [-100.0, 50.0, 100.0]];

    /// A line in front of the picture lands where it is seen straight on: across and up the
    /// picture in its own measure, however far in front it is; a line along the view is a point
    /// and is not drawn.
    #[test]
    fn a_line_is_laid_on_the_picture_in_the_pictures_own_measure() {
        let line = on_picture(PICTURE, [0.0, -30.0, 0.0], [50.0, 10.0, 100.0]).expect("a line");
        assert_eq!(line, [[0.5, 0.0], [0.75, 1.0]]);
        assert_eq!(on_picture(PICTURE, [10.0, -30.0, 20.0], [10.0, 40.0, 20.0]), None, "seen end-on");
        let none = [[0.0; 3]; 4];
        assert_eq!(on_picture(none, [0.0; 3], [1.0, 0.0, 0.0]), None, "a picture with no size");
    }

    /// A box's outline on a picture behind it is the box's shape seen straight on: here 40 wide
    /// and 100 high, on a picture 200 wide and 100 high, its middle across the picture's.
    #[test]
    fn a_boxes_outline_on_the_picture_is_its_shape_seen_straight_on() {
        let mut h = Harness::new();
        h.app.run("solid.box", serde_json::json!({"length": 40, "width": 20, "height": 100})).expect("a box");
        let (world, bodies) = vr_grab::touchable(&h.app);
        let bounds = solidcraft_ui_egui::viewport::shown_bodies_bounds(&h.app);
        let mid = (bounds.min.x + bounds.max.x) * 0.5;
        let picture = PICTURE.map(|[x, y, z]| [x + mid, y, z + bounds.min.z]);
        let found = outlines(&world, &bodies, &[(ObjectId::numbered(7), picture)]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].canvas, ObjectId::numbered(7));
        let ends: Vec<[f32; 2]> = found[0].lines.iter().flatten().copied().collect();
        assert!(!ends.is_empty(), "the box has an outline");
        let (mut least, mut most) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for [u, v] in &ends {
            least = [least[0].min(*u), least[1].min(*v)];
            most = [most[0].max(*u), most[1].max(*v)];
        }
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(near(least[0], 0.4) && near(most[0], 0.6), "40 wide in 200, in the middle: {least:?} {most:?}");
        assert!(near(least[1], 0.0) && near(most[1], 1.0), "100 high in 100: {least:?} {most:?}");
        // Every line runs along the shape's border: none crosses the box's face.
        for [a, b] in &found[0].lines {
            let on_side = |u: f32| near(u, 0.4) || near(u, 0.6);
            let on_end = |v: f32| near(v, 0.0) || near(v, 1.0);
            assert!((on_side(a[0]) && on_side(b[0]) && near(a[0], b[0])) || (on_end(a[1]) && on_end(b[1]) && near(a[1], b[1])), "{a:?} {b:?}");
        }
    }

    /// The outline is asked for only while the reference view shows, beside the frames, and
    /// lands in the app's link for the view to draw; with no picture there is none.
    #[test]
    fn the_outline_is_worked_out_while_the_reference_view_shows() {
        let mut h = Harness::new();
        h.app.run("solid.box", serde_json::json!({"length": 40, "width": 20, "height": 100})).expect("a box");
        let mut pictures = Pictures::default();
        pictures.step(&mut h.app, true);
        assert!(pictures.asked.is_none() && pictures.worker.is_none(), "no picture in the design: nothing is asked");
        // A 2 × 1 picture.
        const PNG: [u8; 72] = [
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 1, 8, 2, 0, 0, 0, 123, 64, 232, 221, 0, 0, 0, 15, 73, 68, 65,
            84, 120, 218, 99, 60, 33, 39, 199, 192, 192, 0, 0, 5, 204, 1, 6, 252, 243, 229, 147, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        let dir = std::env::temp_dir().join(format!("solidcraft-reference-outline-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = dir.join("front.png");
        std::fs::write(&file, PNG).expect("written");
        let place = vr_pictures::Place { plane: "XZ", offset: -30.0, at: [0.0, 0.0, 50.0], width: 200.0, flip: false };
        vr_pictures::place(&mut h.app, &file.to_string_lossy(), "front", place).expect("placed");
        pictures.step(&mut h.app, false);
        assert!(pictures.asked.is_none(), "the view is closed: nothing is asked");
        let start = std::time::Instant::now();
        while h.app.services.vr_reference.outlines.is_empty() && start.elapsed() < std::time::Duration::from_secs(20) {
            pictures.step(&mut h.app, true);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let outlines = h.app.services.vr_reference.outlines.clone();
        assert_eq!(outlines.len(), 1, "one picture, one outline");
        assert!(!outlines[0].lines.is_empty(), "the box's outline is on it");
        assert_eq!(Some(outlines[0].canvas), h.app.session.doc.canvases.first().map(|c| c.id));
        // Scaled by a length known on it: its bottom edge, 200 long as placed, is 100 in truth.
        let id = outlines[0].canvas;
        let now = vr_pictures::measured(&h.app, id, [0.0, 0.0], [1.0, 0.0]).expect("measured");
        assert!((now - 200.0).abs() < 1e-9, "{now}");
        vr_pictures::calibrate(&mut h.app, id, [0.0, 0.0], [1.0, 0.0], 100.0).expect("scaled");
        let width = h.app.session.doc.canvases.first().map(|c| c.width).expect("the picture");
        assert!((width - 100.0).abs() < 1e-9, "{width}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
