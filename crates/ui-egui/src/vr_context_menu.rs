//! The headset's context menu (docs/vr.md): a short list of settings for what the user is in or
//! points at, shown in the Options window's place by the left controller's menu button and put
//! away by it again. The left stick steps through its rows (up and down) and changes the one it
//! is on (across); the ray changes any of them as it does a Preferences page: a slider, a value
//! dragged, a switch, a colour.
//!
//! This is the list and how it is drawn, and nothing of what it sets: the VR session fills the
//! rows for a context ([`Shared::rows`]), reads what changed ([`Shared::edited`]) and takes the
//! values where they belong, so anything can be given a context menu by filling its rows.

use egui::{Sense, vec2};
use solidcraft_theme::Tokens;

use crate::SolveApp;

/// The stick this far over (0 to 1) steps to the next row or flips a switch...
const MOVE_AT: f64 = 0.6;

/// ...and back under this, it is at rest: the next push steps again.
const REST_AT: f64 = 0.3;

/// The stick this far across changes a number.
const ADJUST_AT: f64 = 0.2;

/// Held up or down, the stick steps again after this long (seconds), then this often.
const FIRST_REPEAT: f64 = 0.4;
const REPEAT: f64 = 0.15;

/// The stick held fully across takes a number through its whole range in this long (seconds).
const SWEEP: f64 = 2.5;

/// What a row sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A number from `min` to `max`, shown in steps of `step`.
    Number { min: f64, max: f64, step: f64 },
    /// On (1) or off (0).
    Toggle,
    /// A colour, as the number 0xRRGGBB.
    Colour,
    /// One of a few, by its place among them (0, 1, ...): their names' messages, in a dropdown.
    Choice { labels: &'static [&'static str] },
}

/// One setting of the menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// What the session knows it by.
    pub key: String,
    /// Its name, as shown.
    pub label: String,
    pub kind: Kind,
    /// What it is now, and what it is when nothing was changed.
    pub value: f64,
    pub default: f64,
}

/// The menu's link to the VR session (`Services::vr_context`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shared {
    /// The menu shows (the session shows the Options window on it, and takes it away).
    pub shown: bool,
    /// The contexts there are (what the session knows each by, and its name), and the one shown.
    pub contexts: Vec<(String, String)>,
    pub context: String,
    /// The shown context's settings.
    pub rows: Vec<Row>,
    /// The row the stick is on.
    pub focus: usize,
    /// A row's value changed since the session last looked.
    pub edited: bool,
    /// Another context was picked in the menu: the session fills its rows.
    pub chosen: Option<String>,
    /// The VR settings show in place of a context's rows: Preferences' XR page, which the
    /// headset's Options window leaves to this menu (`vr_options::LEFT_OUT`). The ray changes
    /// them; the stick is no part of it.
    pub page: bool,
    /// The stick is held up or down (it stepped), and how long until it steps again.
    moved: bool,
    repeat: f64,
    /// The stick is held across (it flipped a switch).
    flicked: bool,
    /// The stick stepped to another row: the list scrolls to it.
    follow: bool,
}

impl Shared {
    /// One frame of the left stick (`stick`: x right and y up, each −1 to 1) over `dt` seconds:
    /// up and down step to the row before or after (again while held), across changes the row
    /// the stick is on (a number at a speed that grows with the push, a switch on to the right
    /// and off to the left). Whichever way the stick is pushed further counts. Whether it stepped
    /// or flipped a switch (a tick for the hand).
    pub fn step(&mut self, stick: [f32; 2], dt: f64) -> bool {
        let (x, y) = (f64::from(stick[0]), f64::from(stick[1]));
        if !(x.is_finite() && y.is_finite() && dt.is_finite()) || self.rows.is_empty() || self.page {
            return false;
        }
        let dt = dt.clamp(0.0, 0.1);
        let last = self.rows.len() - 1;
        self.focus = self.focus.min(last);
        let mut ticked = false;
        if y.abs() > MOVE_AT && y.abs() >= x.abs() {
            self.repeat -= dt;
            if !self.moved || self.repeat <= 0.0 {
                self.repeat = if self.moved { REPEAT } else { FIRST_REPEAT };
                self.moved = true;
                let next = if y > 0.0 { self.focus.saturating_sub(1) } else { (self.focus + 1).min(last) };
                if next != self.focus {
                    (self.focus, self.follow, ticked) = (next, true, true);
                }
            }
        } else if y.abs() < REST_AT {
            self.moved = false;
        }
        if x.abs() < REST_AT {
            self.flicked = false;
        }
        if x.abs() > ADJUST_AT
            && x.abs() > y.abs()
            && !self.moved
            && let Some(row) = self.rows.get_mut(self.focus)
        {
            match row.kind {
                Kind::Number { min, max, .. } if max > min => {
                    let value = (row.value + x.signum() * x * x * (max - min) / SWEEP * dt).clamp(min, max);
                    if value != row.value {
                        (row.value, self.edited) = (value, true);
                    }
                }
                Kind::Toggle if !self.flicked && x.abs() > MOVE_AT => {
                    self.flicked = true;
                    let on = x > 0.0;
                    if (row.value >= 0.5) != on {
                        (row.value, self.edited, ticked) = (f64::from(u8::from(on)), true, true);
                    }
                }
                // The next or the one before, once a push.
                Kind::Choice { labels } if !self.flicked && x.abs() > MOVE_AT && !labels.is_empty() => {
                    self.flicked = true;
                    let last = (labels.len() - 1) as f64;
                    let value = (row.value.round() + x.signum()).clamp(0.0, last);
                    if value != row.value {
                        (row.value, self.edited, ticked) = (value, true, true);
                    }
                }
                _ => {}
            }
        }
        ticked
    }
}

/// How many decimals a number shown in steps of `step` has.
fn decimals(step: f64) -> usize {
    if !(step.is_finite() && step > 0.0) {
        return 2;
    }
    (-step.log10()).ceil().clamp(0.0, 4.0) as usize
}

/// The colour the number `value` is (0xRRGGBB).
fn rgb(value: f64) -> [u8; 3] {
    let packed = if value.is_finite() { value.clamp(0.0, f64::from(0x00FF_FFFFu32)) as u32 } else { 0 };
    [(packed >> 16) as u8, (packed >> 8) as u8, packed as u8]
}

/// `text` on one line in `rect`, cut off where the rect ends. Longer than the rect, a press on it
/// dragged across slides it along so all of it can be read (how far is kept for `id` while the
/// menu lives); dragged up or down, the list it is in scrolls as it does under any other press.
fn sliding_text(ui: &mut egui::Ui, id: egui::Id, rect: egui::Rect, text: &str, font: egui::FontId, ink: egui::Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, ink);
    let over = (galley.size().x - rect.width()).max(0.0);
    let mut slid = 0.0;
    if over > 0.0 && rect.is_positive() {
        let response = ui.interact(rect, id, Sense::drag());
        slid = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
        if response.dragged() {
            let by = response.drag_delta();
            slid -= by.x;
            if by.y != 0.0 {
                ui.scroll_with_delta_animation(vec2(0.0, by.y), egui::style::ScrollAnimation::none());
            }
        }
        slid = if slid.is_finite() { slid.clamp(0.0, over) } else { 0.0 };
        ui.data_mut(|d| d.insert_temp(id, slid));
    }
    ui.painter_at(rect).galley(egui::pos2(rect.left() - slid, rect.center().y - galley.size().y * 0.5), galley, ink);
}

/// The menu into `ui` (the whole Options window): its title, the contexts there are, and the
/// shown one's rows, the one the stick is on lit. It is drawn again a few dozen times a second
/// while it shows, as the stick changes its values.
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let rect = ui.max_rect();
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let menu = &mut app.services.vr_context;
    let title = rect.with_max_y(rect.top() + t.control_height + t.space_8);
    ui.painter().text(
        title.left_center() + vec2(t.space_16, 0.0),
        egui::Align2::LEFT_CENTER,
        solidcraft_ui_text::tr("vr.context_menu"),
        crate::ui_kit::type_face::semibold(t.font_label),
        t.form_ink,
    );
    ui.painter().hline(rect.x_range(), title.bottom(), egui::Stroke::new(1.0, t.dialog_rule));
    let body = rect.with_min_y(title.bottom() + t.space_4).shrink2(vec2(t.space_8, t.space_4));
    let mut area = ui.new_child(egui::UiBuilder::new().id_salt("sc_vr_context").max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    area.set_clip_rect(body);
    // The contexts, the shown one lit: another picked is asked of the session. After them the
    // VR settings, which are no context's: all of Preferences' XR page; and Control layout, which
    // shows what the controllers' inputs do in the menu's place (`vr_control_layout`).
    let mut chosen = None;
    let mut page = menu.page;
    let mut layout = false;
    area.horizontal_wrapped(|ui| {
        for (key, label) in &menu.contexts {
            let on = *key == menu.context && !page;
            let tab = ui.selectable_label(on, label.as_str());
            crate::scenario::publish_target(&format!("vr_context:context:{key}"), tab.rect);
            if tab.clicked() && !on {
                chosen = Some(key.clone());
            }
        }
        let tab = ui.selectable_label(page, solidcraft_ui_text::tr("vr.context_vr_settings"));
        crate::scenario::publish_target("vr_context:vr_settings", tab.rect);
        if tab.clicked() {
            page = true;
        }
        let tab = ui.selectable_label(false, solidcraft_ui_text::tr("vr.layout_open"));
        crate::scenario::publish_target("vr_context:control_layout", tab.rect);
        layout = tab.clicked();
    });
    if layout {
        app.services.vr_control_layout.open = true;
    }
    let menu = &mut app.services.vr_context;
    if chosen.is_some() {
        (menu.chosen, page) = (chosen, false);
    }
    menu.page = page;
    area.add_space(t.space_4);
    if page {
        crate::vr_options::page_in(app, &mut area, crate::prefs::PAGE_XR);
        return;
    }
    let menu = &mut app.services.vr_context;
    let follow = std::mem::take(&mut menu.follow);
    let focus = menu.focus;
    let mut edited = None;
    let height = t.control_height + t.space_8;
    let hint = solidcraft_ui_text::tr("vr.context_hint");
    let reset = solidcraft_ui_text::tr("vr.context_reset");
    egui::ScrollArea::vertical().id_salt("sc_vr_context_rows").auto_shrink([false, false]).show(&mut area, |ui| {
        ui.spacing_mut().item_spacing.y = t.space_2;
        ui.spacing_mut().slider_width = 120.0;
        for (i, row) in menu.rows.iter_mut().enumerate() {
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
            if i == focus {
                ui.painter().rect_filled(rect, t.control_radius, t.selected_bg);
                if follow {
                    response.scroll_to_me(Some(egui::Align::Center));
                }
            } else if response.hovered() {
                ui.painter().rect_filled(rect, t.control_radius, t.hover);
            }
            crate::scenario::publish_target(&format!("vr_context:row:{}", row.key), rect);
            let inner = rect.shrink2(vec2(t.space_8, t.space_2));
            let mut line = ui.new_child(
                egui::UiBuilder::new().id_salt(("sc_vr_context_row", i)).max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            let before = row.value;
            // From the right: back to what it is unchanged, the control, then its name.
            if line.add_enabled(row.value != row.default, egui::Button::new(reset).small()).clicked() {
                row.value = row.default;
            }
            match row.kind {
                Kind::Number { min, max, step } => {
                    let slider = egui::Slider::new(&mut row.value, min..=max).step_by(step.max(0.0)).fixed_decimals(decimals(step));
                    line.add(slider);
                }
                Kind::Toggle => {
                    let mut on = row.value >= 0.5;
                    line.checkbox(&mut on, "");
                    row.value = f64::from(u8::from(on));
                }
                Kind::Choice { labels } => {
                    let names: Vec<&str> = labels.iter().map(|label| solidcraft_ui_text::tr(*label)).collect();
                    let mut chosen = if row.value.is_finite() { row.value.round().max(0.0) as usize } else { 0 }.min(names.len().saturating_sub(1));
                    crate::ui_kit::dropdown(&mut line, &format!("sc_vr_context_choice_{}", row.key), &mut chosen, &names);
                    row.value = chosen as f64;
                }
                Kind::Colour => {
                    let mut colour = rgb(row.value);
                    line.color_edit_button_srgb(&mut colour);
                    row.value = f64::from((u32::from(colour[0]) << 16) | (u32::from(colour[1]) << 8) | u32::from(colour[2]));
                }
            }
            let name = line.available_rect_before_wrap();
            let ink = if i == focus { t.form_primary } else { t.form_ink };
            sliding_text(
                &mut line,
                egui::Id::unique(("sc_vr_context_name", row.key.as_str())),
                name,
                row.label.as_str(),
                egui::FontId::proportional(t.font_label),
                ink,
            );
            if row.value != before && row.value.is_finite() {
                edited = Some(i);
            } else if !row.value.is_finite() {
                row.value = before;
            }
        }
        ui.add_space(t.space_8);
        ui.label(egui::RichText::new(hint).size(t.font_small).color(t.form_dim));
    });
    // A row changed by the ray is the one the stick is on from then.
    if let Some(i) = edited {
        (menu.edited, menu.focus) = (true, i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Shared {
        let row = |key: &str, kind: Kind, value: f64| Row { key: key.into(), label: key.into(), kind, value, default: value };
        Shared {
            shown: true,
            rows: vec![
                row("size", Kind::Number { min: 0.0, max: 1.0, step: 0.01 }, 0.5),
                row("free", Kind::Toggle, 0.0),
                row("ink", Kind::Colour, f64::from(0x0033_66FFu32)),
            ],
            ..Shared::default()
        }
    }

    /// The stick down steps to the next row once, again only when held, and stops at the last;
    /// up goes back. Across changes the number it is on within its range, faster pushed further,
    /// and flips a switch once a push.
    #[test]
    fn the_stick_steps_through_the_rows_and_changes_the_one_it_is_on() {
        let mut m = menu();
        assert!(m.step([0.0, -1.0], 0.011) && m.focus == 1, "down: the next row");
        assert!(!m.step([0.0, -1.0], 0.011) && m.focus == 1, "held: not at once");
        for _ in 0..40 {
            m.step([0.0, -1.0], 0.011);
        }
        assert_eq!(m.focus, 2, "held: again, and no further than the last");
        m.step([0.0, 0.0], 0.011);
        assert!(m.step([0.0, 1.0], 0.011) && m.focus == 1, "up: the row before");
        // A switch: on to the right, once a push; off to the left.
        m.step([0.0, 0.0], 0.011);
        assert!(m.step([1.0, 0.0], 0.011) && m.rows[1].value == 1.0 && m.edited);
        assert!(!m.step([1.0, 0.0], 0.011) && m.rows[1].value == 1.0);
        m.step([0.0, 0.0], 0.011);
        assert!(m.step([-1.0, 0.0], 0.011) && m.rows[1].value == 0.0);
        // A number: across changes it, a small push slowly, and it stays in its range.
        m.step([0.0, 0.0], 0.011);
        m.step([0.0, 1.0], 0.011);
        m.step([0.0, 0.0], 0.011);
        assert_eq!(m.focus, 0);
        m.edited = false;
        m.step([0.5, 0.0], 0.1);
        let slow = m.rows[0].value - 0.5;
        m.step([1.0, 0.0], 0.1);
        let fast = m.rows[0].value - 0.5 - slow;
        assert!(slow > 0.0 && fast > 3.0 * slow && m.edited, "{slow} {fast}");
        for _ in 0..100 {
            m.step([1.0, 0.0], 0.1);
        }
        assert_eq!(m.rows[0].value, 1.0);
        for _ in 0..100 {
            m.step([-1.0, 0.0], 0.1);
        }
        assert_eq!(m.rows[0].value, 0.0);
        // A push mostly up or down changes nothing; nothing at all with no rows or bad numbers.
        m.step([0.0, 0.0], 0.011);
        m.step([0.5, -0.9], 0.1);
        assert_eq!((m.rows[0].value, m.focus), (0.0, 1));
        assert!(!Shared::default().step([1.0, 1.0], 0.1) && !m.step([f32::NAN, 0.0], 0.1));
        assert_eq!((decimals(0.01), decimals(0.005), decimals(1.0), rgb(f64::from(0x0033_66FFu32))), (2, 3, 0, [0x33, 0x66, 0xFF]));
    }
}
