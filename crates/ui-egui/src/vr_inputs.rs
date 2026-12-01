//! The Controller inputs view of the headset's Options window (docs/vr.md): every button, touch
//! and nearness sensor of both controllers and the value each reads, live, the hands side by
//! side, under the interaction profile the VR software bound and whether its Touch Plus sensors
//! are on. Opened by Controller inputs… on Preferences › XR › VR › Controllers; its back button
//! goes back to the Preferences pages. The window's frame (close, move, resize) is the Options
//! window's own.
//!
//! The readings come from the VR session (`vr-ui` fills [`Shared::now`] each frame) as plain
//! rows, so this crate knows nothing of OpenXR: a row has its name, its kind and its reading.

use egui::vec2;
use solidcraft_theme::Tokens;

use crate::SolveApp;
use crate::vr_options::Pages;

/// What kind of input a row is, as the window says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A button pressed in: on or off.
    Click,
    /// A capacitive touch sensor: on while touched.
    Touch,
    /// A nearness sensor: on while a finger or the thumb is near, not yet touching.
    Near,
    /// An amount, 0 to 1 (the trigger, the grip, the trigger's force, curl and slide).
    Value,
    /// The stick: x right and y ahead, each −1 to 1.
    Stick,
}

impl Kind {
    /// Its word in the window (a message id).
    pub fn words(self) -> &'static str {
        match self {
            Kind::Click => "vr.inputs_kind_click",
            Kind::Touch => "vr.inputs_kind_touch",
            Kind::Near => "vr.inputs_kind_near",
            Kind::Value => "vr.inputs_kind_value",
            Kind::Stick => "vr.inputs_kind_stick",
        }
    }
}

/// What a row reads now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reading {
    /// The VR software binds no such input on this controller (it has none, or none was taken).
    NotOffered,
    /// A click, touch or nearness sensor that is off.
    Off,
    /// One that is on.
    On,
    /// An amount, 0 to 1.
    Amount(f32),
    /// The stick, x right and y ahead, each −1 to 1.
    Stick([f32; 2]),
}

/// Below this an amount is at rest (not lit).
const AMOUNT_REST: f32 = 0.02;

/// Within this of its middle the stick is at rest (not lit).
const STICK_REST: f32 = 0.05;

impl Reading {
    /// Whether it is in use now: on, an amount off its rest, the stick off its middle. Lit in
    /// the window.
    pub fn active(&self) -> bool {
        match *self {
            Reading::NotOffered | Reading::Off => false,
            Reading::On => true,
            Reading::Amount(v) => v.is_finite() && v > AMOUNT_REST,
            Reading::Stick([x, y]) => x.hypot(y).is_finite() && x.hypot(y) > STICK_REST,
        }
    }
}

/// One input of one controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// Its name (a message id).
    pub name: &'static str,
    pub kind: Kind,
    pub reading: Reading,
}

/// Both controllers' inputs as the VR session read them this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inputs {
    /// Each hand's interaction profile as the VR software bound it, left first; `None`: none yet.
    pub profiles: [Option<String>; 2],
    /// The session has `XR_META_touch_controller_plus` (the Touch Plus controller's sensors).
    pub touch_plus: bool,
    /// The session has `XR_FB_touch_controller_proximity` (the Touch controller's nearness).
    pub touch_proximity: bool,
    /// Each hand's rows, left first.
    pub hands: [Vec<Row>; 2],
}

/// The view's link to the VR session (`Services::vr_controller_inputs`).
#[derive(Clone, Debug, Default)]
pub struct Shared {
    /// The inputs as last read; `None` without a VR session.
    pub now: Option<Inputs>,
    /// Controller inputs… was pressed: the headset opens the Options window on this view and
    /// clears it.
    pub open: bool,
}

/// How the view is laid out in the window's `rect` for `rows` rows a hand: the title, the lines
/// under it, each hand's column (left first) with its heading, and the height of a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub title: egui::Rect,
    pub header: egui::Rect,
    pub columns: [egui::Rect; 2],
    pub row: f32,
}

/// The tallest a row is (points).
const ROW_MOST: f32 = 26.0;

/// The view in `rect` for `rows` rows a hand ([`Layout`]): the title bar as the Options window's,
/// two lines for the profile and the extensions, then the hands side by side, each with a heading
/// and its rows sharing what height is left (at most [`ROW_MOST`] each).
pub fn layout(rect: egui::Rect, rows: usize) -> Layout {
    let t = Tokens::get();
    let title = rect.with_max_y(rect.top() + t.control_height + t.space_8);
    let header = egui::Rect::from_min_max(
        egui::pos2(rect.left() + t.space_16, title.bottom() + t.space_4),
        egui::pos2(rect.right() - t.space_16, title.bottom() + t.space_4 + 2.0 * (t.font_label + t.space_4)),
    );
    let body = egui::Rect::from_min_max(
        egui::pos2(rect.left() + t.space_16, header.bottom() + t.space_8),
        egui::pos2(rect.right() - t.space_16, rect.bottom() - t.space_8),
    );
    let gap = t.space_16;
    let width = ((body.width() - gap) * 0.5).max(0.0);
    let left = egui::Rect::from_min_size(body.min, vec2(width, body.height().max(0.0)));
    let right = egui::Rect::from_min_size(egui::pos2(left.right() + gap, body.top()), left.size());
    // A heading over each column, then the rows.
    let heading = t.font_label + t.space_8;
    let row = ((body.height() - heading) / rows.max(1) as f32).clamp(0.0, ROW_MOST);
    Layout { title, header, columns: [left, right], row }
}

/// The view into `ui` (the whole Options window): its title with the way back to the Preferences
/// pages, the profile and extensions, then each hand's inputs. It is drawn again a few dozen
/// times a second while it shows, as its values change.
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui, pages: &mut Pages) {
    let t = Tokens::get();
    let rect = ui.max_rect();
    let inputs = app.services.vr_controller_inputs.now.clone();
    let rows = inputs.as_ref().map_or(0, |i| i.hands.iter().map(Vec::len).max().unwrap_or(0));
    let at = layout(rect, rows);
    if title_bar(ui, at.title.shrink2(vec2(t.space_8, t.space_4))) {
        pages.close_inputs();
    }
    ui.painter().hline(rect.x_range(), at.title.bottom(), egui::Stroke::new(1.0, t.dialog_rule));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let Some(inputs) = inputs else {
        ui.painter().text(
            at.header.left_top(),
            egui::Align2::LEFT_TOP,
            solidcraft_ui_text::tr("vr.inputs_no_session"),
            egui::FontId::proportional(t.font_label),
            t.form_dim,
        );
        return;
    };
    header(ui, at.header, &inputs);
    let hands = ["vr.inputs_left", "vr.inputs_right"];
    for (k, (column, rows)) in at.columns.iter().zip(&inputs.hands).enumerate() {
        let profile = inputs.profiles.get(k).cloned().flatten().unwrap_or_else(|| solidcraft_ui_text::tr("vr.inputs_profile_none").to_string());
        let heading = egui::Rect::from_min_size(column.min, vec2(column.width(), t.font_label + t.space_8));
        let name = solidcraft_ui_text::tr(hands.get(k).copied().unwrap_or_default());
        ui.painter_at(heading).text(
            heading.left_center(),
            egui::Align2::LEFT_CENTER,
            name,
            crate::ui_kit::type_face::semibold(t.font_label),
            t.form_ink,
        );
        let short = profile.rsplit('/').next().unwrap_or_default().to_string();
        ui.painter_at(heading).text(heading.right_center(), egui::Align2::RIGHT_CENTER, short, egui::FontId::proportional(t.font_small), t.form_dim);
        for (i, row) in rows.iter().enumerate() {
            let top = heading.bottom() + at.row * i as f32;
            let r = egui::Rect::from_min_size(egui::pos2(column.left(), top), vec2(column.width(), at.row));
            draw_row(ui, r, row);
        }
    }
}

/// The title bar: the way back to the Preferences pages and the view's name. Whether the way back
/// was taken.
fn title_bar(ui: &mut egui::Ui, rect: egui::Rect) -> bool {
    let t = Tokens::get();
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let back = crate::ui_kit::button(&mut bar, solidcraft_ui_text::tr("vr.inputs_back"), crate::ui_kit::Button::Normal);
    crate::scenario::publish_target("vr_inputs:back", back.rect);
    bar.add_space(t.space_8);
    bar.label(
        egui::RichText::new(solidcraft_ui_text::tr("vr.inputs_title")).font(crate::ui_kit::type_face::semibold(t.font_label)).color(t.form_ink),
    );
    back.clicked()
}

/// The lines under the title: each hand's interaction profile, and which sensor extensions the
/// session has.
fn header(ui: &egui::Ui, rect: egui::Rect, inputs: &Inputs) {
    let t = Tokens::get();
    let none = solidcraft_ui_text::tr("vr.inputs_profile_none").to_string();
    let profile = |k: usize| inputs.profiles.get(k).cloned().flatten().unwrap_or_else(|| none.clone());
    let (left, right) = (profile(0), profile(1));
    let bound = if left == right { left } else { format!("{left} · {right}") };
    let first = solidcraft_ui_text::format("vr.inputs_profile", &[("profile", &bound)]);
    let plus = solidcraft_ui_text::tr(if inputs.touch_plus { "vr.inputs_plus_on" } else { "vr.inputs_plus_off" });
    let near = solidcraft_ui_text::tr(if inputs.touch_proximity { "vr.inputs_proximity_on" } else { "vr.inputs_proximity_off" });
    let painter = ui.painter_at(rect);
    let font = egui::FontId::proportional(t.font_label);
    painter.text(rect.left_top(), egui::Align2::LEFT_TOP, first, font.clone(), t.form_ink);
    painter.text(rect.left_top() + vec2(0.0, t.font_label + t.space_4), egui::Align2::LEFT_TOP, format!("{plus} · {near}"), font, t.form_dim);
}

/// One row in `r`: its name and kind, then its reading (a light for a click or a sensor, a bar
/// for an amount, a dot in a circle for the stick), lit while active and greyed with "not
/// offered" where the controller has no such input.
fn draw_row(ui: &egui::Ui, r: egui::Rect, row: &Row) {
    let t = Tokens::get();
    let painter = ui.painter_at(r);
    let offered = row.reading != Reading::NotOffered;
    if row.reading.active() {
        painter.rect_filled(r.shrink2(vec2(0.0, 1.0)), t.control_radius, t.selected_bg);
    }
    let ink = if offered { t.form_ink } else { t.form_dim };
    let font = egui::FontId::proportional(t.font_label.min(r.height() * 0.7).max(1.0));
    let small = egui::FontId::proportional(t.font_small.min(r.height() * 0.6).max(1.0));
    let pad = t.space_4;
    painter.text(egui::pos2(r.left() + pad, r.center().y), egui::Align2::LEFT_CENTER, solidcraft_ui_text::tr(row.name), font.clone(), ink);
    let kind_x = r.left() + r.width() * 0.42;
    painter.text(egui::pos2(kind_x, r.center().y), egui::Align2::LEFT_CENTER, solidcraft_ui_text::tr(row.kind.words()), small.clone(), t.form_dim);
    let value = egui::Rect::from_min_max(egui::pos2(r.left() + r.width() * 0.58, r.top() + 2.0), egui::pos2(r.right() - pad, r.bottom() - 2.0));
    let lit = t.form_primary;
    match row.reading {
        Reading::NotOffered => {
            painter.text(value.left_center(), egui::Align2::LEFT_CENTER, solidcraft_ui_text::tr("vr.inputs_not_offered"), small, t.form_dim);
        }
        Reading::Off | Reading::On => {
            let on = row.reading == Reading::On;
            let light = egui::Rect::from_center_size(
                egui::pos2(value.left() + value.height() * 0.5, value.center().y),
                vec2(value.height() * 0.6, value.height() * 0.6),
            );
            if on {
                painter.circle_filled(light.center(), light.width() * 0.5, lit);
            } else {
                painter.circle_stroke(light.center(), light.width() * 0.5, egui::Stroke::new(1.0, t.form_dim));
            }
            let words = solidcraft_ui_text::tr(if on { "vr.inputs_on" } else { "vr.inputs_off" });
            painter.text(
                egui::pos2(light.right() + pad, value.center().y),
                egui::Align2::LEFT_CENTER,
                words,
                small,
                if on { t.form_ink } else { t.form_dim },
            );
        }
        Reading::Amount(v) => {
            let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
            let number = 40.0f32.min(value.width() * 0.4);
            let bar = egui::Rect::from_min_max(
                egui::pos2(value.left(), value.center().y - value.height() * 0.2),
                egui::pos2(value.right() - number, value.center().y + value.height() * 0.2),
            );
            painter.rect_filled(bar, t.control_radius, t.hover);
            painter.rect_filled(bar.with_max_x(bar.left() + bar.width() * v), t.control_radius, lit);
            painter.text(egui::pos2(value.right(), value.center().y), egui::Align2::RIGHT_CENTER, format!("{v:.2}"), small, t.form_ink);
        }
        Reading::Stick([x, y]) => {
            let (x, y) = (if x.is_finite() { x.clamp(-1.0, 1.0) } else { 0.0 }, if y.is_finite() { y.clamp(-1.0, 1.0) } else { 0.0 });
            let radius = value.height() * 0.5;
            let middle = egui::pos2(value.left() + radius, value.center().y);
            painter.circle_stroke(middle, radius, egui::Stroke::new(1.0, t.form_dim));
            painter.circle_filled(middle + vec2(x, -y) * radius * 0.85, (radius * 0.25).max(1.0), lit);
            painter.text(egui::pos2(value.right(), value.center().y), egui::Align2::RIGHT_CENTER, format!("{x:+.2}  {y:+.2}"), small, t.form_ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows a Touch Plus controller has: 17 a hand.
    const ROWS: usize = 17;

    /// The Options window at its opening size (points; `vr-ui`'s `options::POINTS`).
    const WINDOW: egui::Vec2 = egui::vec2(720.0, 540.0);

    /// Both hands' columns fit side by side in the window at its opening size, below the title and
    /// the header, every row of a Touch Plus controller tall enough to read; a window made very
    /// small still lays out without a size below nothing, and no rows is no trouble.
    #[test]
    fn both_hands_fit_side_by_side_in_the_window() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW);
        let at = layout(rect, ROWS);
        let [left, right] = at.columns;
        assert!(left.right() < right.left(), "{left:?} {right:?}");
        assert!(rect.contains_rect(left) && rect.contains_rect(right));
        assert!(at.title.bottom() <= at.header.top() && at.header.bottom() <= left.top());
        assert!(at.row >= 18.0, "a row tall enough to read: {}", at.row);
        let t = Tokens::get();
        assert!(left.top() + t.font_label + t.space_8 + at.row * ROWS as f32 <= rect.bottom() + 0.01, "every row in the window");
        let tiny = layout(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(10.0, 10.0)), ROWS);
        assert!(tiny.row >= 0.0 && tiny.columns.iter().all(|c| c.width() >= 0.0 && c.height() >= 0.0), "{tiny:?}");
        assert!(layout(rect, 0).row <= ROW_MOST);
    }

    /// A reading is lit while in use: a sensor on, an amount off its rest, the stick off its
    /// middle; never when not offered, or for numbers that are not ones.
    #[test]
    fn a_reading_is_lit_while_in_use() {
        assert!(Reading::On.active() && !Reading::Off.active() && !Reading::NotOffered.active());
        assert!(Reading::Amount(0.5).active() && !Reading::Amount(0.0).active() && !Reading::Amount(f32::NAN).active());
        assert!(Reading::Stick([0.0, -0.4]).active() && !Reading::Stick([0.01, 0.01]).active() && !Reading::Stick([f32::NAN, 1.0]).active());
        assert_eq!(Kind::Near.words(), "vr.inputs_kind_near");
    }

    /// The way in and back: the view shows once asked, and its back goes to the pages as they were.
    #[test]
    fn the_view_is_shown_and_left() {
        let mut pages = Pages::default();
        assert!(!pages.inputs_shown());
        pages.show_inputs();
        assert!(pages.inputs_shown());
        let shown = pages.shown();
        pages.close_inputs();
        assert!(!pages.inputs_shown() && pages.shown() == shown);
    }
}
