//! The tool arc's tuning from the settings, and its workings shown while it is tuned
//! (`VrSettings::arc_workings`, Options' "Show the pick's workings"; docs/vr.md): the
//! controller's own ray, the pointer, each place's pick box (the one the hand is on in the
//! accent), the hovered place's hold band, the row's middle with its forward and right, and the
//! numbers beside the arc (`tool_arc::Workings`).

use solidcraft_ui_egui::vr_settings::ArcTuning;
use solidcraft_vr::marks::{self, Vertex};
use solidcraft_vr::tool_arc::{self, Workings};

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    a.map(|v| v * k)
}

fn length(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// The arc's settings from the settings' tuning (centimetres to metres).
pub(crate) fn settings(t: &ArcTuning) -> tool_arc::Settings {
    let cm = |v: f32| f64::from(v) / 100.0;
    tool_arc::Settings {
        row_forward: cm(t.forward_cm),
        row_up: cm(t.up_cm),
        angle_degrees: f64::from(t.angle),
        curve: f64::from(t.curve),
        slide: f64::from(t.slide),
        column_slide: f64::from(t.column_slide),
        raise_to_open: cm(t.raise_cm),
        follow: cm(t.follow_cm),
        turn_follow: f64::from(t.turn_follow),
        tilt_gain: f64::from(t.tilt_gain),
        yaw_gain: f64::from(t.yaw_gain),
        wobble_degrees: f64::from(t.wobble),
        tick: t.tick,
    }
}

/// The colours the workings are drawn in (linear light): the controller's own ray, the pointer,
/// a pick box, the hovered one's, the hold band's ends, the row's forward and its right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Colours {
    pub ray: [f32; 3],
    pub pointer: [f32; 3],
    pub pick_box: [f32; 3],
    pub hovered: [f32; 3],
    pub band: [f32; 3],
    pub forward: [f32; 3],
    pub right: [f32; 3],
}

impl Colours {
    /// From the theme's tokens and the VR `accent` (sRGB colours, made linear).
    pub(crate) fn of(t: &solidcraft_theme::Tokens, accent: egui::Color32) -> Colours {
        let linear = |c: egui::Color32| {
            let l = egui::Rgba::from(c.to_opaque());
            [l.r(), l.g(), l.b()]
        };
        Colours {
            ray: linear(t.icon).map(|c| c * 0.6),
            pointer: linear(t.form_primary),
            pick_box: linear(t.icon),
            hovered: linear(accent),
            band: linear(t.warning),
            forward: linear(t.axis_z),
            right: linear(t.axis_x),
        }
    }
}

/// Half the width of the workings' lines (metres).
const HALF_WIDTH: f64 = 0.0004;

/// How long the row's forward and right are drawn (metres), and how tall a hold band's end.
const AXIS: f64 = 0.04;

/// The most vertices [`marks`] makes: a box's twelve edges for each of the row's places, and a
/// dozen lines more, twelve vertices a line.
pub(crate) const VERTICES: usize = (tool_arc::ROW_PLACES * 12 + 12) * 12;

/// The workings `w` drawn as lines seen from `head`: the controller's own ray and the pointer's
/// way from the hand out past the row, a small cross at the pointer, each pick box's edges (the
/// hovered one in the accent), the hold band's ends upright on the row, and the row's forward and
/// right from its middle. At most [`VERTICES`].
pub(crate) fn marks(w: &Workings, head: [f64; 3], c: &Colours) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(VERTICES);
    let line = |out: &mut Vec<Vertex>, a: [f64; 3], b: [f64; 3], colour: [f32; 3]| {
        let toward = sub(head, scale(add(a, b), 0.5));
        marks::line(out, a, b, toward, HALF_WIDTH, colour);
    };
    // Out past the row by a half.
    let reach = w.pointer.map_or(w.distance, |p| length(sub(p, w.hand))).max(0.02) * 1.5;
    line(&mut out, w.hand, add(w.hand, scale(w.aim, reach)), c.ray);
    line(&mut out, w.hand, add(w.hand, scale(w.way, reach)), c.pointer);
    if let Some(p) = w.pointer {
        let k = 0.006;
        line(&mut out, add(p, [-k, 0.0, 0.0]), add(p, [k, 0.0, 0.0]), c.pointer);
        line(&mut out, add(p, [0.0, -k, 0.0]), add(p, [0.0, k, 0.0]), c.pointer);
        line(&mut out, add(p, [0.0, 0.0, -k]), add(p, [0.0, 0.0, k]), c.pointer);
    }
    for b in w.boxes.iter().take(tool_arc::ROW_PLACES) {
        let colour = if b.hovered { c.hovered } else { c.pick_box };
        let [r, u, o] = b.axes.map(|a| scale(a, b.half));
        let corner = |i: usize| {
            let s = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
            add(b.at, add(scale(r, s(1)), add(scale(u, s(2)), scale(o, s(4)))))
        };
        for i in 0..8 {
            for bit in [1, 2, 4] {
                if i & bit == 0 {
                    line(&mut out, corner(i), corner(i | bit), colour);
                }
            }
        }
    }
    for end in w.band.iter().flatten() {
        line(&mut out, add(*end, [0.0, -AXIS, 0.0]), add(*end, [0.0, AXIS, 0.0]), c.band);
    }
    line(&mut out, w.middle, add(w.middle, scale(w.forward, AXIS)), c.forward);
    line(&mut out, w.middle, add(w.middle, scale(w.right, AXIS)), c.right);
    out.truncate(VERTICES);
    out
}

/// How many lines the numbers take.
pub(crate) const LINES: usize = 3;

/// How often the numbers are written again (seconds): each change is a sign painted again.
const EVERY: f64 = 0.125;

/// How tall a line of the numbers is (metres).
const LINE_HEIGHT: f64 = 0.011;

/// The numbers beside the arc, written again at most every [`EVERY`] seconds.
#[derive(Clone, Debug, Default)]
pub(crate) struct Readout {
    lines: [String; LINES],
    /// When they were last written (seconds), if ever.
    at: Option<f64>,
}

impl Readout {
    /// The numbers' signs for `w` at `now` (seconds), facing the head from just below the hand
    /// holding the arc, a line under another, `sign_size` times as big; none without workings.
    pub(crate) fn boards(&mut self, w: Option<&Workings>, now: f64, sign_size: f64) -> [Option<crate::Board>; LINES] {
        let Some(w) = w else {
            self.at = None;
            return std::array::from_fn(|_| None);
        };
        if self.at.is_none_or(|at| !(now - at < EVERY && now >= at)) {
            self.lines = words(w);
            self.at = Some(now);
        }
        let t = solidcraft_theme::Tokens::get();
        let height = LINE_HEIGHT * if sign_size.is_finite() && sign_size > 0.0 { sign_size } else { 1.0 };
        std::array::from_fn(|k| {
            let at = add(w.hand, [0.0, -0.05 - 1.4 * height * k as f64, 0.0]);
            Some(crate::Board {
                text: self.lines[k].clone(),
                at,
                height: Some(height),
                factor: 1.0,
                look: crate::sign::Look::Sign,
                fill: t.nav_tip,
                ink: t.nav_tip_ink,
                bend: None,
                axes: None,
            })
        })
    }
}

/// The numbers of `w` in words: the turn and the tilt (as measured, and as counted past the
/// wobble), the distance, the crossing and the rise, the slide, the place and the column's level.
fn words(w: &Workings) -> [String; LINES] {
    use solidcraft_ui_text::format;
    let deg = |v: f64| format!("{v:+.1}");
    let cm = |v: f64| format!("{:+.1}", v * 100.0);
    let level = w.level.map_or_else(|| solidcraft_ui_text::tr("vr.arc_workings_column_none").to_string(), |l| format!("{l:.2}"));
    [
        format(
            "vr.arc_workings_turn",
            &[("turn", &deg(w.turn[0])), ("turn_past", &deg(w.turn[1])), ("tilt", &deg(w.tilt[0])), ("tilt_past", &deg(w.tilt[1]))],
        ),
        format("vr.arc_workings_cross", &[("distance", &format!("{:.1}", w.distance * 100.0)), ("crossing", &cm(w.crossing)), ("rise", &cm(w.rise))]),
        format("vr.arc_workings_place", &[("shift", &cm(w.shift)), ("place", &w.hovered.to_string()), ("level", &level)]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings' tuning out of the box is the arc's own, in metres; centimetres become metres.
    #[test]
    fn the_stock_tuning_is_the_arcs_own() {
        let ours = settings(&ArcTuning::STOCK);
        let theirs = tool_arc::Settings::default();
        let pairs = [
            (ours.row_forward, theirs.row_forward),
            (ours.row_up, theirs.row_up),
            (ours.angle_degrees, theirs.angle_degrees),
            (ours.curve, theirs.curve),
            (ours.slide, theirs.slide),
            (ours.column_slide, theirs.column_slide),
            (ours.raise_to_open, theirs.raise_to_open),
            (ours.follow, theirs.follow),
            (ours.turn_follow, theirs.turn_follow),
            (ours.tilt_gain, theirs.tilt_gain),
            (ours.yaw_gain, theirs.yaw_gain),
            (ours.wobble_degrees, theirs.wobble_degrees),
            (f64::from(ours.tick), f64::from(theirs.tick)),
        ];
        for (k, (a, b)) in pairs.iter().enumerate() {
            assert!((a - b).abs() < 1e-6, "number {k}: {a} for {b}");
        }
        assert!((settings(&ArcTuning { forward_cm: 20.0, ..ArcTuning::STOCK }).row_forward - 0.2).abs() < 1e-7);
    }

    /// An open arc's workings are drawn within their room, all numbers, and read out in three
    /// lines beside the hand, written again only every eighth of a second; none without them.
    #[test]
    fn the_workings_are_drawn_and_read_out() {
        let hand = solidcraft_xr::view::Pose { position: [0.2, 1.2, -0.3], ..solidcraft_xr::view::Pose::IDENTITY };
        let items: Vec<tool_arc::Item> = (0..5).map(|i| tool_arc::Item { id: format!("t{i}"), up: vec!["u".into()], down: Vec::new() }).collect();
        let mut arc = tool_arc::ToolArc::new(items, 2, tool_arc::Settings::default());
        assert!(arc.open(&hand, &hand, None).is_some());
        for _ in 0..30 {
            arc.update(0.011, &hand, &hand);
        }
        let w = arc.workings().expect("open");
        let colours = Colours::of(&solidcraft_theme::Tokens::get(), egui::Color32::from_rgb(255, 128, 0));
        let drawn = marks(&w, [0.2, 1.6, 0.2], &colours);
        assert!(!drawn.is_empty() && drawn.len() <= VERTICES && drawn.iter().all(|v| v.position.iter().all(|x| x.is_finite())));
        assert!(drawn.iter().any(|v| v.colour[..3] == colours.hovered), "the hovered box in the accent");
        let mut readout = Readout::default();
        let boards = readout.boards(Some(&w), 1.0, 1.0);
        assert!(boards.iter().all(|b| b.as_ref().is_some_and(|b| !b.text.is_empty())), "{boards:?}");
        assert_eq!(readout.at, Some(1.0));
        readout.boards(Some(&w), 1.05, 1.0);
        assert_eq!(readout.at, Some(1.0), "not yet written again");
        readout.boards(Some(&w), 1.2, 1.0);
        assert_eq!(readout.at, Some(1.2), "written again");
        assert!(readout.boards(None, 1.3, 1.0).iter().all(Option::is_none));
        assert_eq!(readout.at, None);
    }
}
