//! Number fields changed by a hand rather than a pointer (docs/vr.md, "Changing a number by
//! moving the hand"): the headset holds its trigger on a field and moves the hand.
//!
//! A context that offers it ([`offer`], before a pass) has every kit number field it draws say
//! where it is and what it holds ([`fields`], after the pass): the expression fields (`field`,
//! `expr_row`, `count_row` and the rest) and the bounded number fields (`number_field`,
//! `settings_number` and the rest). The host then drives one ([`drive`], before a pass): an
//! expression field takes the value as text, as if it were typed (its unit and decimal mark as
//! they were), a number field takes the value as if typed; either is lit in the accent with the
//! host's caption above it, and, committed, does what Enter does (an expression field's row
//! reports its accepted Enter, a field with the keyboard lets it go). A field holding a parameter
//! or a formula is offered as one ([`ScrubKind::Formula`]) and never rewritten, so a parametric
//! link is never broken. A context that does not offer it (the desktop's) draws and behaves as
//! before.

use egui::{Id, Rect, Response, Ui};
use solidcraft_theme::Tokens;

use super::fields::{Literal, expressions, literal, scrub_text};

/// What a number field holds, as the hand sees it.
#[derive(Clone, Debug, PartialEq)]
pub enum ScrubKind {
    /// An expression field holding a plain number and its unit as typed ("12.5 mm", "45°", "3").
    Literal(Literal),
    /// An expression field holding a parameter or a formula ("L/2 - 10"): typed, never moved.
    Formula,
    /// A bounded number field: its value and limits, how far its drag moves it a point, whether it
    /// takes whole numbers only, and the unit it shows after the value.
    Number { value: f64, min: f64, max: f64, speed: f64, whole: bool, suffix: String },
}

/// A number field a pass drew in a context that offers them ([`offer`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ScrubField {
    /// Its widget's id, the one [`ScrubDrive::id`] names.
    pub id: Id,
    /// Where it is (points), as much of it as is in view.
    pub rect: Rect,
    /// Its row's label ("" without one).
    pub label: String,
    pub kind: ScrubKind,
    /// A count's least and most (`count_row`).
    pub count: Option<(i64, i64)>,
    /// A value at or above zero stays there (`expr_row_positive`: a radius, a thickness).
    pub stops_at_zero: bool,
}

/// What the host does to one field in a pass ([`drive`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ScrubDrive {
    /// The field ([`ScrubField::id`]).
    pub id: Id,
    /// The value it takes; `None` leaves its own (a formula, which only shows the caption).
    pub value: Option<f64>,
    /// What the value is shown to (an expression field writes as many decimals as this needs).
    pub precision: f64,
    /// The words shown above the field ("" for none).
    pub caption: String,
    /// The change is done: the field commits it as Enter commits a typed value.
    pub commit: bool,
}

/// The next field this pass is marked ([`mark_next`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Mark {
    pass: u64,
    count: Option<(i64, i64)>,
    stops_at_zero: bool,
}

/// The fields drawn in a pass, by the pass they were drawn in.
#[derive(Clone, Debug, Default)]
struct Drawn {
    pass: u64,
    fields: Vec<ScrubField>,
}

fn offer_id() -> Id {
    Id::unique("sc_hand_scrub_offer")
}

fn drawn_id() -> Id {
    Id::unique("sc_hand_scrub_fields")
}

fn drive_id() -> Id {
    Id::unique("sc_hand_scrub_drive")
}

fn mark_id() -> Id {
    Id::unique("sc_hand_scrub_mark")
}

/// Whether `ctx`'s number fields say where they are and take a hand's drive, from its next pass
/// on (the host's own context for the headset's windows). Off by default.
pub fn offer(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|data| data.insert_temp(offer_id(), on));
}

/// Whether `ctx` offers its number fields ([`offer`]).
pub fn offered(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(offer_id())).unwrap_or(false)
}

/// The number fields `ctx`'s last pass drew, in the order drawn (none where it does not offer
/// them).
pub fn fields(ctx: &egui::Context) -> Vec<ScrubField> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<Drawn>(drawn_id())).filter(|d| offered(ctx) && d.pass + 1 >= pass).map(|d| d.fields).unwrap_or_default()
}

/// What `ctx`'s next passes do to a field (`None`: nothing), until changed.
pub fn drive(ctx: &egui::Context, drive: Option<ScrubDrive>) {
    ctx.data_mut(|data| match drive {
        Some(drive) => {
            data.insert_temp(drive_id(), drive);
        }
        None => data.remove::<ScrubDrive>(drive_id()),
    });
}

/// The drive for the field `id` this pass, where `ctx` offers its fields.
fn driven(ctx: &egui::Context, id: Id) -> Option<ScrubDrive> {
    if !offered(ctx) {
        return None;
    }
    ctx.data(|data| data.get_temp::<ScrubDrive>(drive_id())).filter(|d| d.id == id)
}

/// The next expression field drawn in this pass is a count from `count`'s least to its most, or
/// stops at zero: rows that know it say so just before drawing their field.
pub(crate) fn mark_next(ui: &Ui, count: Option<(i64, i64)>, stops_at_zero: bool) {
    let ctx = ui.ctx();
    if offered(ctx) {
        let mark = Mark { pass: ctx.cumulative_pass_nr(), count, stops_at_zero };
        ctx.data_mut(|data| data.insert_temp(mark_id(), mark));
    }
}

/// The mark left for this field ([`mark_next`]), taken: one left in an earlier pass is stale.
fn take_mark(ctx: &egui::Context) -> Mark {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| data.remove_temp::<Mark>(mark_id())).filter(|m| m.pass == pass).unwrap_or_default()
}

fn publish(ctx: &egui::Context, field: ScrubField) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let drawn = data.get_temp_mut_or_default::<Drawn>(drawn_id());
        if drawn.pass != pass {
            drawn.pass = pass;
            drawn.fields.clear();
        }
        drawn.fields.push(field);
    });
}

/// An expression editor drew `response` over `value` this pass: where its context offers it, it
/// takes a drive's value as typed text (a plain number only: a formula is left as it is), is lit
/// with the caption, and is offered. Whether a drive committed it (the row's accepted Enter).
pub(crate) fn expression(ui: &Ui, response: &Response, value: &mut String) -> bool {
    let ctx = ui.ctx();
    let mark = take_mark(ctx);
    if !offered(ctx) || !ui.is_enabled() {
        return false;
    }
    let host = expressions(ctx);
    let mut commit = false;
    if let Some(drive) = driven(ctx, response.id) {
        if let (Some(v), Some(now)) = (drive.value, host.as_deref().and_then(|h| literal(h, value))) {
            let text = scrub_text(v, drive.precision, &now);
            if text != *value {
                *value = text;
            }
        }
        if drive.commit {
            commit = true;
            if response.has_focus() {
                response.surrender_focus();
            }
        }
        light(ui, response.rect, &drive.caption);
    }
    let kind = match host.as_deref().and_then(|h| literal(h, value)) {
        Some(now) => ScrubKind::Literal(now),
        // Empty: nothing to change, and nothing to say about it.
        None if value.trim().is_empty() => return commit,
        None => ScrubKind::Formula,
    };
    let field = ScrubField {
        id: response.id,
        rect: response.rect.intersect(ui.clip_rect()),
        label: super::layout::label(ui).to_owned(),
        kind,
        count: mark.count,
        stops_at_zero: mark.stops_at_zero,
    };
    publish(ctx, field);
    commit
}

/// The value a drive gives the bounded number field about to be drawn with `id`
/// (`ui.next_auto_id()`), within `min` to `max`; `None` without one.
pub(crate) fn number_value(ui: &Ui, id: Id, min: f64, max: f64) -> Option<f64> {
    let v = driven(ui.ctx(), id)?.value.filter(|v| v.is_finite())?;
    Some(if min <= max { v.max(min).min(max) } else { v })
}

/// A bounded number field drew `response` holding `value` (within `min` to `max`, dragged `speed`
/// a point, whole numbers only or not, `suffix` after it): where its context offers it, it is lit
/// with a drive's caption, lets go of the keyboard when a drive commits, and is offered.
pub(crate) fn number(ui: &Ui, response: &Response, value: f64, (min, max): (f64, f64), speed: f64, whole: bool, suffix: &str) {
    let ctx = ui.ctx();
    if !offered(ctx) || !ui.is_enabled() {
        return;
    }
    if let Some(drive) = driven(ctx, response.id) {
        if drive.commit && response.has_focus() {
            response.surrender_focus();
        }
        light(ui, response.rect, &drive.caption);
    }
    let field = ScrubField {
        id: response.id,
        rect: response.rect.intersect(ui.clip_rect()),
        label: super::layout::label(ui).to_owned(),
        kind: ScrubKind::Number { value, min, max, speed, whole, suffix: suffix.to_owned() },
        count: None,
        stops_at_zero: false,
    };
    publish(ctx, field);
}

/// The driven field at `rect` outlined in the accent, `caption` in an accent bubble above it
/// (below it where the window has no room above), within the window.
/// Tokens: `accent, on_accent, control_radius, font_small, space_2, space_4, space_6`.
fn light(ui: &Ui, rect: Rect, caption: &str) {
    let t = Tokens::get();
    ui.painter().rect_stroke(rect, t.control_radius, egui::Stroke::new(2.0, t.accent), egui::StrokeKind::Inside);
    if caption.is_empty() {
        return;
    }
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("sc_hand_scrub_caption")));
    let galley = painter.layout_no_wrap(caption.to_owned(), egui::FontId::proportional(t.font_small), t.on_accent);
    let pad = egui::vec2(t.space_6, t.space_2);
    let size = galley.size() + pad * 2.0;
    let window = ui.ctx().content_rect();
    let above = rect.top() - t.space_4 - size.y;
    let y = if above >= window.top() { above } else { rect.bottom() + t.space_4 };
    let x = rect.left().min(window.right() - size.x).max(window.left());
    let bubble = Rect::from_min_size(egui::pos2(x, y), size);
    painter.rect_filled(bubble, t.control_radius, t.accent);
    painter.galley(bubble.min + pad, galley, t.on_accent);
}
