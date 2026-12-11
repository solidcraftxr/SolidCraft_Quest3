//! The Control layout view of the headset's Options window (docs/vr.md): both controllers drawn
//! from above in plain lines at the window's two sides, the contexts the user is in over them in
//! one line (the outermost first, each one
//! within the one before it), and between the controllers, for every input, what it does there on
//! a press, a hold or a drag; an input with no use says it is free. The drawing is live: an input pressed is lit, one
//! touched or with a finger near is tinted, and the trigger, the grip and the stick show their
//! amounts. Nothing of it moves as the contexts and the uses change: the contexts' line is as
//! tall with one context as with five, and every input's label has a place of its own
//! ([`SLOT_LINES`]). A label's leader leaves its part level, runs along a lane of its own beside
//! the controller and turns to the label, so no leader crosses a part or another leader.
//! Opened by Control layout under the Options window's page list, and by Control layout on the
//! context menu ([`Shared::open`]); its back button goes back to the Preferences pages. The
//! window's frame (close, move, resize) is the Options window's own.
//!
//! What the inputs do comes from the VR session (`vr-ui` fills [`Shared::now`] each frame while
//! the view shows) as message ids, and their readings are the Controller inputs view's
//! ([`crate::vr_inputs`]), so this crate knows nothing of OpenXR or of the session's state.

use egui::{Align2, Color32, Pos2, Rect, Stroke, pos2, vec2};
use solidcraft_theme::Tokens;

use crate::SolveApp;
use crate::vr_inputs::{Reading, Row};
use crate::vr_options::Pages;

/// An input of one controller that has a use: the stick's four ways are four inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Trigger,
    Grip,
    StickLeft,
    StickRight,
    StickUp,
    StickDown,
    StickClick,
    /// The lower face button: X on the left, A on the right.
    Lower,
    /// The upper face button: Y on the left, B on the right.
    Upper,
    /// The menu button (the left's; the right's is the headset's own).
    Menu,
}

/// How an input is used for what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// Pressed and let go (the stick: pushed that way).
    Press,
    /// Pressed and held.
    Hold,
    /// Held while the hand moves.
    Drag,
    /// Pressed while another input is held: that input's name (a message id).
    With(&'static str),
}

/// One use of an input in the contexts the user is in: what it does (a message id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use {
    pub input: Input,
    pub how: How,
    pub does: &'static str,
}

/// What the view shows of the session now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// The contexts the user is in (message ids), the outermost first: the session's, the same
    /// for both hands.
    pub contexts: Vec<&'static str>,
    /// What each hand's pointer is on, or what the hand holds or pulls (a message id), left
    /// first: none with nothing of its own (the pointer is free for what the contexts give it).
    pub on: [Option<&'static str>; 2],
    /// Each hand's uses, left first; an input with none is free.
    pub hands: [Vec<Use>; 2],
}

/// The view's link to the VR session (`Services::vr_control_layout`).
#[derive(Clone, Debug, Default)]
pub struct Shared {
    /// The layout as the session last gave it; `None` without a session, or while the view
    /// does not show.
    pub now: Option<Layout>,
    /// Control layout was pressed on the context menu: the session shows the view in the Options
    /// window, in the menu's place.
    pub open: bool,
}

/// A part of the controller with a label of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Trigger,
    Stick,
    Upper,
    Lower,
    Menu,
    Grip,
}

/// The parts in the order their labels stand, which is the order their leaders leave the
/// controller in, from its front to its handle (so the leaders need not cross).
const PARTS: [Part; 6] = [Part::Trigger, Part::Upper, Part::Stick, Part::Lower, Part::Menu, Part::Grip];

impl Part {
    fn of(input: Input) -> Part {
        match input {
            Input::Trigger => Part::Trigger,
            Input::Grip => Part::Grip,
            Input::StickLeft | Input::StickRight | Input::StickUp | Input::StickDown | Input::StickClick => Part::Stick,
            Input::Lower => Part::Lower,
            Input::Upper => Part::Upper,
            Input::Menu => Part::Menu,
        }
    }

    /// Its name on hand `k` (a message id, the Controller inputs view's).
    fn name(self, k: usize) -> &'static str {
        let left = k == 0;
        match self {
            Part::Trigger => "vr.inputs_trigger",
            Part::Stick => "vr.inputs_stick",
            Part::Upper if left => "vr.inputs_y",
            Part::Upper => "vr.inputs_b",
            Part::Lower if left => "vr.inputs_x",
            Part::Lower => "vr.inputs_a",
            Part::Menu => "vr.inputs_menu",
            Part::Grip => "vr.inputs_grip",
        }
    }

    /// The letter on a face button of hand `k`.
    fn letter(self, k: usize) -> &'static str {
        match (self, k == 0) {
            (Part::Upper, true) => "Y",
            (Part::Upper, false) => "B",
            (Part::Lower, true) => "X",
            (Part::Lower, false) => "A",
            _ => "",
        }
    }
}

/// How much a part is in use, the least first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Rest,
    /// A finger or the thumb is near it.
    Near,
    /// It is touched.
    Touch,
    /// It is pressed, pulled or pushed.
    Down,
}

/// What `name` reads among `rows` (not offered where there is no such row).
fn read(rows: &[Row], name: &str) -> Reading {
    rows.iter().find(|r| r.name == name).map_or(Reading::NotOffered, |r| r.reading)
}

/// An amount's reading as a number, 0 to 1 (nothing where it is no amount).
fn amount(reading: Reading) -> f32 {
    match reading {
        Reading::Amount(v) if v.is_finite() => v.clamp(0.0, 1.0),
        _ => 0.0,
    }
}

/// The stick's reading, each way −1 to 1 (its middle where it is none).
fn stick(reading: Reading) -> [f32; 2] {
    match reading {
        Reading::Stick([x, y]) if x.is_finite() && y.is_finite() => [x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)],
        _ => [0.0, 0.0],
    }
}

/// How much `part` of hand `k` is in use by its `rows`.
fn level(part: Part, k: usize, rows: &[Row]) -> Level {
    let on = |name: &str| read(rows, name).active();
    let left = k == 0;
    let (down, touch, near) = match part {
        Part::Trigger => (on("vr.inputs_trigger"), on("vr.inputs_trigger_touch"), on("vr.inputs_trigger_near")),
        Part::Stick => (on("vr.inputs_stick") || on("vr.inputs_stick_click"), on("vr.inputs_stick_touch"), false),
        Part::Upper => (on(if left { "vr.inputs_y" } else { "vr.inputs_b" }), on(if left { "vr.inputs_y_touch" } else { "vr.inputs_b_touch" }), false),
        Part::Lower => (on(if left { "vr.inputs_x" } else { "vr.inputs_a" }), on(if left { "vr.inputs_x_touch" } else { "vr.inputs_a_touch" }), false),
        Part::Menu => (on("vr.inputs_menu"), false, false),
        Part::Grip => (on("vr.inputs_grip"), false, false),
    };
    if down {
        Level::Down
    } else if touch {
        Level::Touch
    } else if near {
        Level::Near
    } else {
        Level::Rest
    }
}

/// The colour over a part at `level`: lit while down, a tint while touched, a fainter one with
/// a finger near, nothing at rest.
fn tint(level: Level) -> Color32 {
    let lit = Tokens::get().form_primary;
    match level {
        Level::Down => lit,
        Level::Touch => lit.gamma_multiply(0.4),
        Level::Near => lit.gamma_multiply(0.18),
        Level::Rest => Color32::TRANSPARENT,
    }
}

/// The lines under a part's name: each of its uses among `uses`, as "how: what".
fn lines(part: Part, uses: &[Use]) -> Vec<String> {
    let tr = solidcraft_ui_text::tr;
    uses.iter()
        .filter(|u| Part::of(u.input) == part)
        .map(|u| {
            let way = match u.input {
                Input::StickLeft => Some("vr.layout_left"),
                Input::StickRight => Some("vr.layout_right"),
                Input::StickUp => Some("vr.layout_up"),
                Input::StickDown => Some("vr.layout_down"),
                Input::StickClick => Some("vr.layout_click"),
                _ => None,
            };
            let how = match (way, u.how) {
                (Some(way), How::Press) => tr(way).to_string(),
                (Some(way), How::Hold) => format!("{}, {}", tr(way), tr("vr.layout_hold")),
                (Some(way), How::Drag) => format!("{}, {}", tr(way), tr("vr.layout_drag")),
                (Some(way), How::With(with)) => format!("{} + {}", tr(with), tr(way)),
                (None, How::Press) => tr("vr.layout_press").to_string(),
                (None, How::Hold) => tr("vr.layout_hold").to_string(),
                (None, How::Drag) => tr("vr.layout_drag").to_string(),
                (None, How::With(with)) => format!("{} +", tr(with)),
            };
            format!("{how}: {}", tr(u.does))
        })
        .collect()
}

/// How the view is laid out in the window's `rect`: the title, the contexts' line under it, then
/// each hand's controller and its labels (left first): the controllers at the two sides, the
/// labels between them, each hand's beside its controller. The same however many contexts there
/// are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Places {
    pub title: Rect,
    pub contexts: Rect,
    pub labels: [Rect; 2],
    pub controllers: [Rect; 2],
}

/// How tall the contexts' line is (points), and how far apart its contexts stand (the mark
/// between them stands there).
const CONTEXT_LINE: f32 = 22.0;
const CONTEXT_GAP: f32 = 16.0;

/// How wide the dots are that stand for the contexts left out of a line too long (points).
const CONTEXT_DOTS: f32 = 14.0;

/// The widest a controller is drawn (points), and its height for its width.
const CONTROLLER_MOST: f32 = 170.0;
const CONTROLLER_TALL: f32 = 1.9;

/// How wide the room for the leaders is between a controller and its labels (points), how far
/// from the controller the first leader's lane is, and how far apart the lanes are.
const LEADER_GUTTER: f32 = 30.0;
const LEADER_PAD: f32 = 4.0;
const LEADER_STEP: f32 = 4.5;

/// The view in `rect` ([`Places`]).
pub fn places(rect: Rect) -> Places {
    let t = Tokens::get();
    let title = rect.with_max_y(rect.top() + t.control_height + t.space_8);
    let band = Rect::from_min_max(
        pos2(rect.left() + t.space_16, title.bottom() + t.space_8),
        pos2(rect.right() - t.space_16, title.bottom() + t.space_8 + CONTEXT_LINE),
    );
    let top = band.bottom() + t.space_8;
    let body = Rect::from_min_max(pos2(band.left(), top), pos2(band.right().max(band.left()), (rect.bottom() - t.space_8).max(top)));
    let half = (body.width() * 0.5).max(0.0);
    let wide = CONTROLLER_MOST.min(half * 0.42).min(body.height() / CONTROLLER_TALL).max(0.0);
    let middle = body.center().x;
    let gap = t.space_8;
    let controllers = [
        Rect::from_min_max(body.min, pos2(body.left() + wide, body.bottom())),
        Rect::from_min_max(pos2(body.right() - wide, body.top()), body.max),
    ];
    let inner = [controllers[0].right() + LEADER_GUTTER, controllers[1].left() - LEADER_GUTTER];
    let labels = [
        Rect::from_min_max(pos2(inner[0], body.top()), pos2((middle - gap * 0.5).max(inner[0]), body.bottom())),
        Rect::from_min_max(pos2((middle + gap * 0.5).min(inner[1]), body.top()), pos2(inner[1], body.bottom())),
    ];
    Places { title, contexts: band, labels, controllers }
}

/// The view into `ui` (the whole Options window): its title with the way back to the Preferences
/// pages, the contexts, then each hand's controller with its labels. It is drawn again a few
/// dozen times a second while it shows, as its readings change.
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui, pages: &mut Pages) {
    let t = Tokens::get();
    let rect = ui.max_rect();
    let layout = app.services.vr_control_layout.now.clone();
    let inputs = app.services.vr_controller_inputs.now.clone();
    let at = places(rect);
    if title_bar(ui, at.title.shrink2(vec2(t.space_8, t.space_4))) {
        pages.close_layout();
    }
    ui.painter().hline(rect.x_range(), at.title.bottom(), Stroke::new(1.0, t.dialog_rule));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let (Some(layout), Some(inputs)) = (layout, inputs) else {
        ui.painter().text(
            at.contexts.left_top(),
            Align2::LEFT_TOP,
            solidcraft_ui_text::tr("vr.inputs_no_session"),
            egui::FontId::proportional(t.font_label),
            t.form_dim,
        );
        return;
    };
    contexts(ui, at.contexts, &layout.contexts);
    let hands = ["vr.inputs_left", "vr.inputs_right"];
    for k in 0..2 {
        let (Some(rows), Some(uses)) = (inputs.hands.get(k), layout.hands.get(k)) else { continue };
        let (Some(space), Some(labels)) = (at.controllers.get(k).copied(), at.labels.get(k).copied()) else { continue };
        let on = layout.on.get(k).copied().flatten().map(solidcraft_ui_text::tr);
        let anchors = controller(ui, space, k, rows, solidcraft_ui_text::tr(hands.get(k).copied().unwrap_or_default()), on);
        label_column(ui, labels, k, rows, uses, &anchors);
    }
}

/// The title bar: the way back to the Preferences pages and the view's name. Whether the way back
/// was taken.
fn title_bar(ui: &mut egui::Ui, rect: Rect) -> bool {
    let t = Tokens::get();
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let back = crate::ui_kit::button(&mut bar, solidcraft_ui_text::tr("vr.inputs_back"), crate::ui_kit::Button::Normal);
    crate::scenario::publish_target("vr_layout:back", back.rect);
    bar.add_space(t.space_8);
    bar.label(
        egui::RichText::new(solidcraft_ui_text::tr("vr.layout_title")).font(crate::ui_kit::type_face::semibold(t.font_label)).color(t.form_ink),
    );
    back.clicked()
}

/// The contexts in one line from the left of `rect`, the outermost first, a mark between each and
/// the one within it; the innermost (where the inputs act) is the lit one.
fn contexts(ui: &egui::Ui, rect: Rect, contexts: &[&'static str]) {
    let t = Tokens::get();
    let painter = ui.painter_at(rect);
    let pad = t.space_8;
    let words: Vec<_> = contexts
        .iter()
        .enumerate()
        .map(|(i, context)| {
            let innermost = i + 1 == contexts.len();
            let font = if innermost { crate::ui_kit::type_face::semibold(t.font_label) } else { egui::FontId::proportional(t.font_label) };
            painter.layout_no_wrap(solidcraft_ui_text::tr(*context).to_string(), font, if innermost { t.form_primary } else { t.form_ink })
        })
        .collect();
    // The line starts at the left. Wider than the window, the outermost contexts are left out
    // (the innermost says most of what the inputs do), and dots stand for them.
    let wide = |from: usize| -> f32 {
        let chips: f32 = words.iter().skip(from).map(|g| g.size().x + 2.0 * pad).sum();
        let dots = if from > 0 { CONTEXT_DOTS + CONTEXT_GAP } else { 0.0 };
        dots + chips + CONTEXT_GAP * words.len().saturating_sub(from + 1) as f32
    };
    let mut from = 0;
    while from + 1 < words.len() && wide(from) > rect.width() {
        from += 1;
    }
    let stroke = Stroke::new(1.0, t.form_dim);
    let y = rect.center().y;
    // The mark between two contexts, about `x`: the one after is within the one before.
    let within = |x: f32| {
        let (back, tip, reach) = (x - 2.0, x + 2.0, 4.0);
        painter.line_segment([pos2(back, y - reach), pos2(tip, y)], stroke);
        painter.line_segment([pos2(tip, y), pos2(back, y + reach)], stroke);
    };
    let mut x = rect.left();
    if from > 0 {
        painter.text(pos2(x, y), Align2::LEFT_CENTER, "…", egui::FontId::proportional(t.font_label), t.form_dim);
        within(x + CONTEXT_DOTS + CONTEXT_GAP * 0.5);
        x += CONTEXT_DOTS + CONTEXT_GAP;
    }
    let last = words.len().saturating_sub(1);
    for (i, galley) in words.into_iter().enumerate().skip(from) {
        let chip = Rect::from_min_size(pos2(x, rect.top() + 1.0), vec2(galley.size().x + 2.0 * pad, CONTEXT_LINE - 2.0));
        painter.rect_filled(chip, t.control_radius, if i == last { t.selected_bg } else { t.hover });
        painter.galley(pos2(chip.left() + pad, chip.center().y - galley.size().y * 0.5), galley, t.form_ink);
        if i < last {
            within(chip.right() + CONTEXT_GAP * 0.5);
        }
        x = chip.right() + CONTEXT_GAP;
    }
}

/// The outline round `circles` (each a middle and a radius): the points of their hull, in order
/// round it. The handle, the trigger and the grip are such outlines, so each is rounded
/// everywhere and fills as one.
fn hull(circles: &[(Pos2, f32)]) -> Vec<Pos2> {
    const STEPS: usize = 28;
    let mut points: Vec<Pos2> = circles
        .iter()
        .filter(|(c, r)| c.x.is_finite() && c.y.is_finite() && r.is_finite())
        .flat_map(|(c, r)| {
            (0..STEPS).map(move |i| {
                let angle = std::f32::consts::TAU * i as f32 / STEPS as f32;
                *c + vec2(angle.cos(), angle.sin()) * *r
            })
        })
        .collect();
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    // One side of the hull, from the first of `points` to the last (without the last): a point
    // the way turns back at is left out.
    let side = |points: &mut dyn Iterator<Item = Pos2>| {
        let mut side: Vec<Pos2> = Vec::new();
        for p in points {
            while let [.., o, a] = side.as_slice()
                && (a.x - o.x) * (p.y - o.y) - (a.y - o.y) * (p.x - o.x) <= 0.0
            {
                side.pop();
            }
            side.push(p);
        }
        side.pop();
        side
    };
    let mut round = side(&mut points.iter().copied());
    round.extend(side(&mut points.iter().rev().copied()));
    round
}

/// Hand `k`'s controller from above in `space`, in plain lines, over it its name (`heading`)
/// and, in a place that is always there, what its pointer is on or what it holds (`on`; free
/// with none): the round face with its rim, the stick, the two lettered buttons and the menu button, the
/// trigger showing behind its front, the handle swept under it from its outer side and the grip
/// where the handle leaves the face. Its parts are lit and tinted by `rows`. Where each part of
/// [`PARTS`] is, on its side toward the labels: where its label's leader ends.
fn controller(ui: &egui::Ui, space: Rect, k: usize, rows: &[Row], heading: &str, on: Option<&str>) -> [Pos2; 6] {
    let t = Tokens::get();
    // The face reaches the side of its space, so its outline needs a little more than the space.
    let painter = ui.painter_at(space.expand(3.0));
    let w = space.width().min(space.height() / CONTROLLER_TALL).max(1.0);
    // Away from the other hand (and from the labels): the stick and the menu button are on that
    // side of the face and the handle starts under that side; the lettered buttons and the grip
    // are toward the other hand.
    let out = if k == 0 { -1.0 } else { 1.0 };
    // The face's radius: everything else is measured in it. How far the trigger shows above.
    let r = 0.47 * w;
    let above = 0.22 * r;
    // It stands in the middle of its space's height, its name and its pointer's line over it
    // (the handle ends 2.34 radii under the face's middle), so its labels' leaders are short.
    let name_tall = t.font_label + t.space_8;
    let over = name_tall + CONTEXT_LINE + t.space_6;
    let top = space.top() + ((space.height() - (over + above + 3.34 * r)) * 0.5).max(0.0);
    let centre = pos2(space.center().x - out * 0.03 * w, top + over + above + r);
    let at = |x: f32, y: f32| pos2(centre.x + out * x * r, centre.y + y * r);
    let ground = t.dialog_footer;
    let outline = Stroke::new(2.0, t.form_ink);
    let fine = Stroke::new(1.0, t.form_ink);
    let level = |part: Part| level(part, k, rows);
    painter.text(pos2(centre.x, top + name_tall * 0.5), Align2::CENTER_CENTER, heading, crate::ui_kit::type_face::semibold(t.font_label), t.form_ink);
    // What its pointer is on: lit like the innermost context, as it takes the hand's inputs
    // first; dim words while the pointer is free. Words too long for the space are smaller.
    {
        let line = Rect::from_center_size(pos2(space.center().x, top + name_tall + CONTEXT_LINE * 0.5), vec2(space.width(), CONTEXT_LINE));
        let pad = t.space_8;
        let (words, ink) = match on {
            Some(on) => (on.to_string(), t.form_ink),
            None => (solidcraft_ui_text::tr("vr.layout_pointer_free").to_string(), t.form_dim),
        };
        let font = |size: f32| if on.is_some() { crate::ui_kit::type_face::semibold(size) } else { egui::FontId::proportional(size) };
        let mut galley = painter.layout_no_wrap(words.clone(), font(t.font_small), ink);
        let room = (line.width() - 2.0 * pad).max(1.0);
        if galley.size().x > room {
            galley = painter.layout_no_wrap(words, font((t.font_small * room / galley.size().x).max(1.0)), ink);
        }
        let chip = Rect::from_center_size(line.center(), vec2(galley.size().x + 2.0 * pad, CONTEXT_LINE - 2.0));
        if on.is_some() {
            painter.rect_filled(chip, t.control_radius, t.selected_bg);
        }
        painter.galley(pos2(chip.left() + pad, chip.center().y - galley.size().y * 0.5), galley, ink);
    }
    // An outline filled as far across as `part` (0 to 1) from its side at `from` (its left or
    // its right).
    let filled = |outline: &[Pos2], part: f32, from_left: bool, colour: Color32| {
        let all = Rect::from_points(outline);
        let reach = all.width() * part.clamp(0.0, 1.0);
        let clip = if from_left { all.with_max_x(all.left() + reach) } else { all.with_min_x(all.right() - reach) };
        painter.with_clip_rect(clip).add(egui::Shape::convex_polygon(outline.to_vec(), colour, Stroke::NONE));
    };

    // The handle, toward the user: from under the face's outer side it sweeps down to end under
    // the face's middle, wide at the face and narrower at its end.
    let spine: Vec<(Pos2, f32)> = (0..=8)
        .map(|i| {
            let s = i as f32 / 8.0;
            let (a, b, c) = ((1.0 - s) * (1.0 - s), 2.0 * s * (1.0 - s), s * s);
            (at(a * 0.24 + b * 0.36 + c * 0.03, a * 0.72 + b * 1.45 + c * 2.0), (0.6 - 0.26 * s) * r)
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(hull(&spine), ground, outline));

    // The grip, where the handle leaves the face, toward the other hand: a short round button
    // seen from its side, filled from the handle outward by how far it is squeezed.
    let grip = hull(&[(at(-0.3, 1.03), 0.115 * r), (at(-0.45, 1.1), 0.115 * r)]);
    painter.add(egui::Shape::convex_polygon(grip.clone(), ground, Stroke::NONE));
    let squeezed = amount(read(rows, "vr.inputs_grip"));
    if squeezed > 0.0 {
        filled(&grip, 1.0, true, tint(Level::Touch));
        filled(&grip, squeezed, out < 0.0, tint(Level::Down));
    }
    painter.add(egui::Shape::closed_line(grip, outline));
    painter.add(egui::Shape::ellipse_stroke(at(-0.46, 1.105), vec2(0.06 * r, 0.09 * r), fine));

    // The trigger, a low dome showing behind the face's front: filled across by how far it is
    // pulled.
    let trigger = hull(&[(at(-0.27, -1.0), 0.22 * r), (at(0.35, -1.0), 0.22 * r), (at(-0.36, -0.7), 0.1 * r), (at(0.44, -0.7), 0.1 * r)]);
    painter.add(egui::Shape::convex_polygon(trigger.clone(), ground, Stroke::NONE));
    let pulled = amount(read(rows, "vr.inputs_trigger"));
    let trigger_level = level(Part::Trigger);
    if trigger_level != Level::Rest && pulled <= 0.0 {
        filled(&trigger, 1.0, true, tint(trigger_level));
    } else if pulled > 0.0 {
        filled(&trigger, 1.0, true, tint(Level::Touch));
        filled(&trigger, pulled, true, tint(Level::Down));
    }
    painter.add(egui::Shape::closed_line(trigger, outline));

    // The face with its rim, tinted with the thumb near it; the thumb rest on it shows while it
    // is touched.
    painter.circle_filled(centre, r, ground);
    if read(rows, "vr.inputs_thumb_near").active() {
        painter.circle_filled(centre, r, tint(Level::Near));
    }
    painter.circle_stroke(centre, r, outline);
    painter.circle_stroke(centre, 0.935 * r, fine);
    if read(rows, "vr.inputs_thumbrest_touch").active() {
        painter.rect_filled(Rect::from_center_size(at(-0.56, 0.32), vec2(0.22 * r, 0.36 * r)), 0.1 * r, tint(Level::Touch));
    }

    // The stick: its well, and its cap where it is pushed.
    let (well, well_radius) = (at(0.36, -0.08), 0.21);
    painter.circle_filled(well, well_radius * r, ground);
    painter.circle_stroke(well, well_radius * r, outline);
    let [x, y] = stick(read(rows, "vr.inputs_stick"));
    let cap = well + vec2(x, -y) * 0.06 * r;
    painter.circle_filled(cap, 0.135 * r, ground);
    painter.circle_filled(cap, 0.135 * r, tint(level(Part::Stick)));
    painter.circle_stroke(cap, 0.135 * r, outline);

    // The face buttons with their letters, and the menu button.
    let (upper, lower, menu) = (at(-0.22, -0.2), at(-0.06, 0.28), at(0.32, 0.54));
    let (button, small) = (0.175, 0.13);
    for (part, middle, radius) in [(Part::Upper, upper, button), (Part::Lower, lower, button), (Part::Menu, menu, small)] {
        let now = level(part);
        painter.circle_filled(middle, radius * r, ground);
        painter.circle_filled(middle, radius * r, tint(now));
        painter.circle_stroke(middle, radius * r, outline);
        let letter = part.letter(k);
        if !letter.is_empty() {
            let ink = if now == Level::Down { t.form_primary_fill } else { t.form_ink };
            painter.text(middle, Align2::CENTER_CENTER, letter, crate::ui_kit::type_face::semibold((radius * r * 1.45).max(1.0)), ink);
        }
    }
    // Where each part's leader ends: on its side toward the labels, at a height its leader can
    // leave the face level at without crossing another part (the stick's passes between the two
    // lettered buttons, the menu button's under the lower one).
    let toward = |middle: Pos2, radius: f32| pos2(middle.x - out * radius * r, middle.y);
    let between = 0.04;
    let reach = (well_radius * well_radius - (between + 0.08) * (between + 0.08)).max(0.0).sqrt();
    [at(-0.44, -1.1), toward(upper, button), at(0.36 - reach, between), toward(lower, button), toward(menu, small), at(-0.565, 1.1)]
}

/// The tallest a line of a label is (points).
const LINE_MOST: f32 = 17.0;

/// How many lines each part's label has room for, in the order of [`PARTS`]: its name, the
/// trigger's sensors, and as many uses as it has in the fullest of its contexts. A label stands
/// in its room whatever it says now, so none moves when another gains or loses a use.
const SLOT_LINES: [usize; 6] = [6, 4, 7, 4, 2, 4];

/// Hand `k`'s labels in `rect`, one for each part of [`PARTS`] from the top, each in a place of
/// its own ([`SLOT_LINES`]): its name with its reading, then what it does (`uses`), or that it is
/// free. The words stand against the side toward the hand's controller (the left hand's at the
/// left, the right hand's at the right), where the label's leader starts; the leader ends on its
/// part (`anchors`). A label with more lines than its room has them smaller, within it. A label
/// is lit while its part is pressed and tinted while it is touched.
fn label_column(ui: &egui::Ui, rect: Rect, k: usize, rows: &[Row], uses: &[Use], anchors: &[Pos2; 6]) {
    let t = Tokens::get();
    let tr = solidcraft_ui_text::tr;
    let texts: Vec<Vec<String>> = PARTS.iter().map(|part| lines(*part, uses)).collect();
    // A label's lines: its name, the trigger's sensors, then its uses (or that it is free).
    let tall = |i: usize| 1 + usize::from(PARTS.get(i) == Some(&Part::Trigger)) + texts.get(i).map_or(1, |l| l.len().max(1));
    let total: usize = SLOT_LINES.iter().sum();
    let gap = t.space_4;
    let unit = ((rect.height() - gap * PARTS.len() as f32) / total.max(1) as f32).clamp(0.0, LINE_MOST);
    let left = k == 0;
    let align = if left { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER };
    // Where each label's leader starts (its first line's height), and how much its part is in use.
    let mut starts: Vec<(f32, Level)> = Vec::with_capacity(PARTS.len());
    let mut top = rect.top();
    for (i, part) in PARTS.iter().enumerate() {
        let room = SLOT_LINES.get(i).copied().unwrap_or(2);
        let slot = unit * room as f32;
        let line = slot / tall(i).max(room) as f32;
        let font = egui::FontId::proportional(t.font_small.min(line * 0.82).max(1.0));
        let name_font = crate::ui_kit::type_face::semibold(t.font_small.min(line * 0.82).max(1.0));
        let block = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), line * tall(i) as f32));
        top += slot + gap;
        let painter = ui.painter_at(block);
        let now = level(*part, k, rows);
        starts.push((block.top() + line * 0.5, now));
        let ground = match now {
            Level::Down => Some(t.selected_bg),
            Level::Touch => Some(t.hover),
            _ => None,
        };
        if let Some(ground) = ground {
            painter.rect_filled(block, t.control_radius, ground);
        }
        let pad = t.space_6;
        let inner = block.shrink2(vec2(pad, 0.0));
        let row = |n: usize| Rect::from_min_size(pos2(inner.left(), block.top() + line * n as f32), vec2(inner.width(), line));
        // The words' side of a row.
        let side = |row: Rect| if left { row.left_center() } else { row.right_center() };
        // Its name, and beside it (in the row's other half) what it reads.
        let offered = !(*part == Part::Menu && read(rows, "vr.inputs_menu") == Reading::NotOffered);
        let first = row(0);
        painter.text(side(first), align, tr(part.name(k)), name_font.clone(), t.form_ink);
        let half = first.width() * 0.5;
        let value = if left {
            Rect::from_min_max(pos2(first.left() + half, first.top() + 2.0), pos2(first.right(), first.bottom() - 2.0))
        } else {
            Rect::from_min_max(pos2(first.left(), first.top() + 2.0), pos2(first.right() - half, first.bottom() - 2.0))
        };
        match part {
            Part::Trigger => bar(&painter, value, amount(read(rows, "vr.inputs_trigger")), &font),
            Part::Grip => bar(&painter, value, amount(read(rows, "vr.inputs_grip")), &font),
            Part::Stick => {
                let [x, y] = stick(read(rows, "vr.inputs_stick"));
                let (at, aligned) = if left { (value.right_center(), Align2::RIGHT_CENTER) } else { (value.left_center(), Align2::LEFT_CENTER) };
                painter.text(at, aligned, format!("{x:+.2}  {y:+.2}"), font.clone(), t.form_dim);
            }
            _ => {}
        }
        let mut next = 1;
        if *part == Part::Trigger {
            // The trigger's own sensors: how hard it is pressed past its end, how far the finger
            // is curled round it and where along it the finger is.
            let sensors = [("vr.layout_force", "vr.inputs_trigger_force"), ("vr.layout_curl", "vr.inputs_trigger_curl"), ("vr.layout_slide", "vr.inputs_trigger_slide")];
            let cells = row(1);
            let wide = cells.width() / sensors.len() as f32;
            for (n, (word, name)) in sensors.iter().enumerate() {
                let cell = Rect::from_min_size(pos2(cells.left() + wide * n as f32, cells.top()), vec2(wide - pad, cells.height()));
                let reading = read(rows, name);
                let text = if reading == Reading::NotOffered { format!("{} –", tr(word)) } else { format!("{} {:.2}", tr(word), amount(reading)) };
                painter.text(cell.left_center(), Align2::LEFT_CENTER, text, font.clone(), if reading.active() { t.form_primary } else { t.form_dim });
            }
            next = 2;
        }
        // What it does here, or that it is free (the right's menu button is the headset's own).
        let mine = texts.get(i).map(Vec::as_slice).unwrap_or_default();
        if mine.is_empty() {
            let words = if offered { "vr.layout_free" } else { "vr.layout_system" };
            painter.text(side(row(next)), align, tr(words), font.clone(), t.form_dim);
        }
        for (n, text) in mine.iter().enumerate() {
            painter.text(side(row(next + n)), align, text, font.clone(), t.form_ink);
        }
    }
    // The leaders, in the room between the controller and the labels: each leaves its part
    // level, runs up or down a lane of its own, and turns to its label. The parts and their
    // labels stand in the same order down the window, so of the leaders that run up the upper
    // ones take the lanes nearer the controller, and of those that run down the lower ones do:
    // none crosses another.
    let edge = if left { rect.left() } else { rect.right() };
    let controller_side = if left { -1.0 } else { 1.0 };
    let lane = |n: usize| edge + controller_side * (LEADER_GUTTER - LEADER_PAD - LEADER_STEP * n as f32).max(0.0);
    let ends: Vec<(Pos2, f32, Level)> = anchors.iter().zip(&starts).map(|(anchor, (y, now))| (*anchor, *y, *now)).collect();
    let mut lanes = vec![0usize; ends.len()];
    let mut taken = 0;
    for (mine, (anchor, y, _)) in lanes.iter_mut().zip(&ends) {
        if *y < anchor.y - 1.0 {
            *mine = taken;
            taken += 1;
        }
    }
    taken = 0;
    for (mine, (anchor, y, _)) in lanes.iter_mut().zip(&ends).rev() {
        if *y > anchor.y + 1.0 {
            *mine = taken;
            taken += 1;
        }
    }
    // Those of the parts in use last, over the others.
    for lit in [false, true] {
        for ((anchor, y, now), mine) in ends.iter().zip(&lanes) {
            if (*now != Level::Rest) != lit {
                continue;
            }
            let stroke = Stroke::new(1.0, if lit { t.form_primary } else { t.form_dim.gamma_multiply(0.8) });
            let x = lane(*mine);
            ui.painter().add(egui::Shape::line(vec![*anchor, pos2(x, anchor.y), pos2(x, *y), pos2(edge, *y)], stroke));
            ui.painter().circle_filled(*anchor, 2.0, stroke.color);
        }
    }
}

/// An amount in `rect`: a bar filled by `v` (0 to 1) and its number.
fn bar(painter: &egui::Painter, rect: Rect, v: f32, font: &egui::FontId) {
    let t = Tokens::get();
    let number = 34.0f32.min(rect.width() * 0.45);
    let track = Rect::from_min_max(pos2(rect.left(), rect.center().y - rect.height() * 0.2), pos2(rect.right() - number, rect.center().y + rect.height() * 0.2));
    painter.rect_filled(track, t.control_radius, t.hover);
    painter.rect_filled(track.with_max_x(track.left() + track.width() * v), t.control_radius, t.form_primary);
    painter.text(rect.right_center(), Align2::RIGHT_CENTER, format!("{v:.2}"), font.clone(), t.form_ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Options window at its opening size (points; `vr-ui`'s `options::POINTS`).
    const WINDOW: egui::Vec2 = egui::vec2(720.0, 540.0);

    /// In the window at its opening size the controllers stand at the two sides and the labels
    /// between them (the left hand's beside the left controller, the right's beside the right), all
    /// below the contexts' line, which is one line tall; a window made very small still lays out
    /// without a size below nothing.
    #[test]
    fn the_labels_stand_between_the_controllers() {
        let rect = Rect::from_min_size(Pos2::ZERO, WINDOW);
        let at = places(rect);
        let [left, right] = at.controllers;
        assert!(left.right() <= at.labels[0].left() && at.labels[0].right() < at.labels[1].left() && at.labels[1].right() <= right.left(), "{at:?}");
        assert!(left.left() <= rect.left() + 20.0 && right.right() >= rect.right() - 20.0, "at the window's sides: {at:?}");
        assert!(at.title.bottom() <= at.contexts.top() && at.contexts.bottom() <= left.top());
        assert!(at.labels.iter().all(|l| l.width() > 150.0 && rect.contains_rect(*l)), "room for a label's words: {at:?}");
        assert_eq!(at.contexts.height(), CONTEXT_LINE, "one line, however many contexts");
        let tiny = places(Rect::from_min_size(Pos2::ZERO, vec2(10.0, 10.0)));
        assert!(tiny.controllers.iter().chain(&tiny.labels).all(|r| r.width() >= 0.0 && r.height() >= 0.0), "{tiny:?}");
    }

    /// A part's lines say how each of its uses is made: the stick's by its way, another's by
    /// press, hold or drag, one made with another input held by that input; a part with no use
    /// has no line (the view says it is free).
    #[test]
    fn a_parts_lines_say_how_each_use_is_made() {
        let uses = [
            Use { input: Input::StickLeft, how: How::Press, does: "a" },
            Use { input: Input::StickClick, how: How::Hold, does: "b" },
            Use { input: Input::Upper, how: How::With("c"), does: "d" },
            Use { input: Input::Trigger, how: How::Drag, does: "e" },
        ];
        assert_eq!(lines(Part::Stick, &uses).len(), 2);
        assert_eq!(lines(Part::Upper, &uses).len(), 1);
        assert_eq!(lines(Part::Trigger, &uses).len(), 1);
        assert!(lines(Part::Grip, &uses).is_empty() && lines(Part::Menu, &uses).is_empty() && lines(Part::Lower, &uses).is_empty());
    }

    /// A part is lit by its press before its touch before a finger near it.
    #[test]
    fn a_part_is_lit_by_what_is_most() {
        let row = |name: &'static str, reading| Row { name, kind: crate::vr_inputs::Kind::Click, reading };
        let near = [row("vr.inputs_trigger_near", Reading::On)];
        let touch = [row("vr.inputs_trigger_near", Reading::On), row("vr.inputs_trigger_touch", Reading::On)];
        let down = [row("vr.inputs_trigger_touch", Reading::On), row("vr.inputs_trigger", Reading::Amount(0.6))];
        assert_eq!(level(Part::Trigger, 0, &near), Level::Near);
        assert_eq!(level(Part::Trigger, 0, &touch), Level::Touch);
        assert_eq!(level(Part::Trigger, 0, &down), Level::Down);
        assert_eq!(level(Part::Upper, 1, &[row("vr.inputs_b_touch", Reading::On)]), Level::Touch);
        assert_eq!(level(Part::Upper, 0, &[row("vr.inputs_b_touch", Reading::On)]), Level::Rest, "B is the right's");
        assert_eq!(level(Part::Grip, 0, &[]), Level::Rest);
    }
}
