//! The tools as the headset shows them (docs/vr.md): the open tool's dialog, then the
//! workspace's tools, drawn into the window on the belt by a context of the headset's own, with
//! the controller's ray as its pointer.
//!
//! Nothing here is a second copy of a tool. A tool's button starts it as its ribbon button does
//! (`SolveApp::start_at`); the dialog's rows are its card's own and edit the same dialog, which
//! the window's frame previews and applies; its OK and Cancel are the view's corner ones (#6709),
//! taken by the dialog in the window's next frame. The ribbon's own drawing is not called: it
//! keeps the desktop's layout, which a second drawing would overwrite. The offer to recover
//! unsaved designs is a card above them, answered through `recovery_ui::choose` as the desktop's
//! window is. The headset's Confirm and Back buttons press the same OK, Cancel and Done from
//! anywhere ([`confirm`], [`cancel`], [`stop_tool`]).

use egui::{FontId, Sense, pos2, vec2};
use solidcraft_theme::Tokens;

use crate::SolveApp;

/// A tool's button: wide enough for three in the window's 300 points, its label under its icon.
const BUTTON: egui::Vec2 = egui::vec2(88.0, 54.0);

/// The icon on a tool's button (points).
const ICON: f32 = 24.0;

/// The headset's choice of tab, kept while the window is open.
#[derive(Debug, Default)]
pub struct Tools {
    /// The tab chosen in the headset; `None` follows the ribbon's.
    tab: Option<&'static str>,
    /// The ribbon's tab when the headset last drew: a change there (a sketch opened, which brings
    /// its own tab) is followed.
    followed: String,
}

/// Whether a dialog the tools window shows is open ([`crate::dialogs::detached`]): the window turns
/// to its tools when one opens.
pub fn dialog_open(app: &SolveApp) -> bool {
    crate::dialogs::detached(app).is_some()
}

/// Whether a feature's dialog is open ([`dialog_open`]), not the sketch's own.
pub fn feature_dialog_open(app: &SolveApp) -> bool {
    dialog_open(app) && !app.dialog.as_ref().is_some_and(|d| matches!(d.kind, crate::dialogs::Kind::Sketch))
}

/// Whether the offer to recover the designs SolidCraft closed before saving waits for an answer
/// ([`crate::recovery_ui::prompt`]): the window turns to its tools, where the offer's card is,
/// when it comes.
pub fn recovery_offered(app: &SolveApp) -> bool {
    crate::recovery_ui::prompt(app).is_some()
}

/// The tools window's content into `ui` (of the headset's context): the offer to recover unsaved
/// designs, the running tool, the open dialog, then the tools of the tab shown.
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui, tools: &mut Tools) {
    // The dialog's value fields read SolidCraft's expressions here as on the desktop: plain
    // numbers and their units, which the headset's hand changes (`ui_kit::hand_scrub`).
    crate::params_dialog::install_expressions(ui.ctx());
    egui::ScrollArea::vertical().id_salt("sc_vr_tools").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        recovery(app, ui);
        running(app, ui);
        dialog(app, ui);
        palette(app, ui, tools);
    });
}

/// A card of the window: `stroke` around what `add` draws, the window's width.
fn card(ui: &mut egui::Ui, stroke: egui::Color32, add: impl FnOnce(&mut egui::Ui)) {
    let t = Tokens::get();
    egui::Frame::new().fill(t.dialog_body).stroke(egui::Stroke::new(1.0, stroke)).corner_radius(f32::from(t.radius_md)).inner_margin(t.space_8).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        },
    );
}

/// A card's title: its icon, then its words.
fn card_title(ui: &mut egui::Ui, icon: &str, title: &str) {
    let t = Tokens::get();
    ui.horizontal(|ui| {
        if !icon.is_empty() {
            let (rect, _) = ui.allocate_exact_size(vec2(ICON * 0.75, ICON * 0.75), Sense::hover());
            crate::icons::paint_on(ui.painter(), rect, icon, Some(dark(ui)), 1.0);
        }
        ui.label(egui::RichText::new(title).strong().color(t.form_ink));
    });
}

/// A card's button, published as `handle`: whether it was clicked.
fn card_button(ui: &mut egui::Ui, words: &str, handle: &str) -> bool {
    let response = ui.add(egui::Button::new(words).min_size(vec2(96.0, 32.0)));
    crate::scenario::publish_target(handle, response.rect);
    response.clicked()
}

/// "Recover unsaved design?" ([`crate::recovery_ui`]), first in the window while it waits: the
/// desktop's window is on the hidden window, out of sight. The same list, the same answers in
/// the same words, each done by `recovery_ui::choose` as the desktop's buttons do; Discard all
/// asks first here too.
fn recovery(app: &mut SolveApp, ui: &mut egui::Ui) {
    let Some(prompt) = crate::recovery_ui::prompt(app) else { return };
    let t = Tokens::get();
    let mut choice = None;
    match prompt {
        crate::recovery_ui::Prompt::List => {
            let list = crate::recovery_ui::offered(app);
            card(ui, t.accent, |ui| {
                card_title(ui, "restore", solidcraft_ui_text::tr_label("Recover unsaved design?"));
                let intro = solidcraft_ui_text::tr_label("SolidCraft closed before these designs were saved. Their last autosave can be opened.");
                ui.label(egui::RichText::new(intro).size(t.font_small).color(t.form_dim));
                for (index, e) in list.iter().enumerate() {
                    ui.separator();
                    ui.label(egui::RichText::new(&e.name).strong().color(t.form_ink));
                    ui.label(egui::RichText::new(&e.detail).size(t.font_small).color(t.form_dim));
                    ui.horizontal(|ui| {
                        if card_button(ui, solidcraft_ui_text::tr_label("Recover"), &format!("vr_recovery:{index}:recover")) {
                            choice = Some(crate::recovery_ui::Choice::Recover(e.id.clone()));
                        }
                        if card_button(ui, solidcraft_ui_text::tr_label("Discard"), &format!("vr_recovery:{index}:discard")) {
                            choice = Some(crate::recovery_ui::Choice::Discard(e.id.clone()));
                        }
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if card_button(ui, solidcraft_ui_text::tr_label("Later"), "vr_recovery:later") {
                        choice = Some(crate::recovery_ui::Choice::Later);
                    }
                    if card_button(ui, solidcraft_ui_text::tr("recovery.discard_all"), "vr_recovery:discard_all") {
                        choice = Some(crate::recovery_ui::Choice::DiscardAll);
                    }
                });
            });
        }
        crate::recovery_ui::Prompt::ConfirmDiscardAll => {
            let title = crate::recovery_ui::discard_all_title(app);
            card(ui, t.error, |ui| {
                card_title(ui, "delete", &title);
                ui.label(egui::RichText::new(solidcraft_ui_text::tr("recovery.discard_all_detail")).size(t.font_small).color(t.form_dim));
                ui.add_space(t.space_4);
                ui.horizontal(|ui| {
                    if card_button(ui, solidcraft_ui_text::tr("recovery.discard_all"), "vr_recovery:confirm") {
                        choice = Some(crate::recovery_ui::Choice::ConfirmDiscardAll);
                    }
                    if card_button(ui, solidcraft_ui_text::tr("ui.cancel"), "vr_recovery:cancel") {
                        choice = Some(crate::recovery_ui::Choice::CancelDiscardAll);
                    }
                });
            });
        }
    }
    if let Some(choice) = choice {
        crate::recovery_ui::choose(app, choice);
    }
    ui.add_space(t.space_8);
}

/// The running tool, what the ray does with it, and Done: the window's Esc or right click
/// (`tools::finish`), which ends a line's chain, or else the tool.
fn running(app: &mut SolveApp, ui: &mut egui::Ui) {
    let Some(cmd) = app.tool.as_ref().map(|tool| tool.cmd) else { return };
    let t = Tokens::get();
    let spec = solidcraft_engine::find_command(cmd);
    let mut done = false;
    card(ui, t.accent, |ui| {
        ui.horizontal(|ui| {
            if let Some(icon) = spec.map(|s| s.icon).filter(|icon| !icon.is_empty()) {
                let (rect, _) = ui.allocate_exact_size(vec2(ICON * 0.75, ICON * 0.75), Sense::hover());
                crate::icons::paint_on(ui.painter(), rect, icon, Some(dark(ui)), 1.0);
            }
            let name = spec.map_or_else(|| cmd.to_string(), |s| app.tr_label(s.label).to_string());
            ui.label(egui::RichText::new(name).strong().color(t.form_ink));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let response = ui.add(egui::Button::new(solidcraft_ui_text::tr("vr.tool_done")).min_size(vec2(72.0, 28.0)));
                crate::scenario::publish_target("vr_tools:done", response.rect);
                done = response.clicked();
            });
        });
        ui.label(egui::RichText::new(solidcraft_ui_text::tr("vr.tool_hint")).size(t.font_small).color(t.form_dim));
    });
    if done {
        stop_tool(app);
    }
    ui.add_space(t.space_8);
}

/// The command whose tool or dialog is open now, what Back stops or cancels: the running tool's,
/// else the open dialog's (as the ribbon shows it pressed; not a sketch being edited). `None`
/// with neither.
pub fn active_tool(app: &SolveApp) -> Option<&'static str> {
    if let Some(tool) = &app.tool {
        return Some(tool.cmd);
    }
    let dialog = app.dialog.as_ref()?;
    if matches!(dialog.kind, crate::dialogs::Kind::Sketch) {
        return None;
    }
    let (id, _) = app.last_command.as_ref()?;
    solidcraft_engine::find_command(id).map(|c| c.id)
}

/// Whether a tool runs (a sketch's drawing tool, a pick): the tools window shows it with Done.
pub fn tool_running(app: &SolveApp) -> bool {
    app.tool.is_some()
}

/// The running tool stopped as the window's Esc or right click stops it (`tools::finish`: a
/// line's chain ends first, then the tool): the tools window's Done, and the headset's Back
/// (docs/vr.md, "Confirm and Back"). Whether a tool ran.
pub fn stop_tool(app: &mut SolveApp) -> bool {
    let running = tool_running(app);
    if running {
        crate::tools::finish(app);
    }
    running
}

/// Whether the tools window shows a dialog with an OK (not a new sketch's plane, which a pick
/// answers, nor Measure, which only closes): the headset's Confirm runs it ([`confirm`]).
pub fn confirmable(app: &SolveApp) -> bool {
    crate::dialogs::detached(app).is_some_and(|d| d.ok.is_some())
}

/// The headset's Confirm (docs/vr.md, "Confirm and Back"): OK in the open dialog, run by the
/// dialog itself in the window's next frame, so what it checks, refuses and makes (one undo
/// step) are the dialog's own. It is Dialog OK (`ui.dialog_ok`), which runs OK as Enter does: an
/// OK the inputs cannot make is refused by the dialog, which stays and says why. Where Enter is
/// not OK (a table that takes it for its cells, a material being edited) it is the view's corner
/// OK, as the tools window's own button, taken only while OK is offered. How it went is read
/// afterwards ([`confirmed`]). `false` without a dialog that has an OK: nothing is asked, and the
/// press is free for what else its button does.
pub fn confirm(app: &mut SolveApp) -> bool {
    let Some(heading) = crate::dialogs::detached(app).filter(|d| d.ok.is_some()) else { return false };
    if crate::dialogs::enter_runs_ok(app) {
        app.start("ui.dialog_ok");
    } else if heading.ok_enabled {
        app.viewport.corner = Some(crate::ui_kit::Action::Ok);
    }
    true
}

pub use crate::dialogs::AskedOk as Confirmed;

/// How the OK [`confirm`] asked for stands, read in the frames after it: still waiting (the
/// window's frame has not taken it, or the feature is being computed), the dialog closed
/// (applied), refused with the dialog's own words, or kept open with nothing to say.
pub fn confirmed(app: &SolveApp) -> Confirmed {
    crate::dialogs::asked_ok(app)
}

/// The headset's Back on an open dialog (docs/vr.md, "Confirm and Back"): its Cancel, the view's
/// corner one as the tools window's own button, which the window's next frame takes. Also a
/// dialog the window draws no Cancel for (a new sketch's plane question, which Esc closes on the
/// desktop). `false` without a dialog the tools window shows: nothing is cancelled.
pub fn cancel(app: &mut SolveApp) -> bool {
    let open = dialog_open(app);
    if open {
        app.viewport.corner = Some(crate::ui_kit::Action::Cancel);
    }
    open
}

/// The open dialog, as a card: its title, its rows and its actions.
fn dialog(app: &mut SolveApp, ui: &mut egui::Ui) {
    let Some(heading) = crate::dialogs::detached(app) else { return };
    let t = Tokens::get();
    card(ui, t.accent, |ui| {
        card_title(ui, heading.icon, &heading.title);
        ui.separator();
        crate::dialogs::detached_rows(app, ui);
        ui.add_space(t.space_4);
        ui.horizontal(|ui| {
            if let Some(ok) = heading.ok {
                let response = ui.add_enabled(heading.ok_enabled, egui::Button::new(solidcraft_ui_text::tr(ok)).min_size(vec2(96.0, 32.0)));
                crate::scenario::publish_target("vr_tools:ok", response.rect);
                if response.clicked() {
                    app.viewport.corner = Some(crate::ui_kit::Action::Ok);
                }
            }
            if let Some(close) = heading.close
                && card_button(ui, solidcraft_ui_text::tr(close), "vr_tools:cancel")
            {
                app.viewport.corner = Some(crate::ui_kit::Action::Cancel);
            }
        });
    });
    ui.add_space(t.space_8);
}

/// The headset chose `tab`: shown until the ribbon's tab changes ([`tab_shown`]).
pub(crate) fn choose(tools: &mut Tools, tab: &'static str) {
    tools.tab = Some(tab);
}

/// The tab shown: the one chosen in the headset while it is still offered and the ribbon's has
/// not changed since, else the ribbon's, else the first.
pub(crate) fn tab_shown(app: &SolveApp, tools: &mut Tools, tabs: &[&'static str]) -> Option<&'static str> {
    if tools.followed != app.ui.tab {
        tools.followed = app.ui.tab.clone();
        tools.tab = None;
    }
    tools.tab.filter(|tab| tabs.contains(tab)).or_else(|| tabs.iter().copied().find(|tab| *tab == app.ui.tab)).or_else(|| tabs.first().copied())
}

/// One command as the headset shows it: a button of the tools window, a card of the tool arc.
/// Both are made here, so the two never disagree about a tool's name, icon or state.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolEntry {
    /// The command, which starts it ([`SolveApp::start`], as its ribbon button does).
    pub id: &'static str,
    /// Its icon, where it has one.
    pub icon: Option<&'static str>,
    /// Its name on the ribbon, in the user's language.
    pub label: String,
    /// It can start now.
    pub enabled: bool,
    /// Why it cannot start, in the user's language (what the status line says when it is
    /// started anyway); `None` while it can.
    pub why: Option<String>,
    /// Its tool or dialog is the one open (or its analysis is on): drawn pressed.
    pub pressed: bool,
}

/// One item of the tool arc's row: a command, the commands in the column above it and below it,
/// nearest the row first. In a tab's own layout ([`arc_tools`]) the column below holds the rest of
/// its panel (the ribbon's menu), and the one above its sketch family's other variants (which the
/// ribbon puts under its split button), then the tab's other panels' tools that are not in the
/// row, the nearest panels first.
#[derive(Clone, Debug, PartialEq)]
pub struct ArcItem {
    pub id: &'static str,
    pub up: Vec<&'static str>,
    pub down: Vec<&'static str>,
}

/// What the tool arc offers when it opens ([`arc_tools`]): the tab it is of, its row's items, the
/// item it opens on, the entry of every command in it, and whether the row is the one arranged in
/// the headset for the tab (else the tab's own).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArcTools {
    pub tab: Option<&'static str>,
    pub items: Vec<ArcItem>,
    pub focus: usize,
    pub entries: Vec<ToolEntry>,
    pub custom: bool,
}

/// What arranging the tool arc of a tab needs ([`arc_editing`]): the tab's own layout and the item
/// it opens on (which Reset puts back), every command the tab offers in the ribbon's order (what
/// the arc's "+"s offer), and the entry of each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArcEditing {
    pub stock: Vec<ArcItem>,
    pub stock_focus: usize,
    pub tools: Vec<&'static str>,
    pub entries: Vec<ToolEntry>,
}

/// The panels of `tab` with the commands the headset offers in each, and how many of those the
/// ribbon puts in front (its buttons; the rest are in the panel's menu). The ribbon's own data
/// (`workspace::panels`, `workspace::layout`), so a command added upstream shows here too; what is
/// only for agents, tools still to come, and Finish Edit outside an edit in place (the ribbon
/// hides that panel) are left out. A panel with nothing left is too.
pub(crate) fn offered(app: &SolveApp, tab: &str) -> Vec<(&'static str, Vec<&'static solidcraft_engine::CommandSpec>, usize)> {
    let specs = solidcraft_engine::command_specs();
    let editing_in_place = app.edit_in_place.active.is_some();
    crate::workspace::panels(tab)
        .into_iter()
        .filter(|panel| editing_in_place || !(tab == "MODEL" && *panel == "FINISH EDITING"))
        .filter_map(|panel| {
            let (commands, promoted) = crate::workspace::layout(tab, panel, &specs)?;
            let mut front = 0;
            let kept: Vec<_> = commands
                .into_iter()
                .enumerate()
                .filter(|(_, c)| !crate::workspace::AGENT_ONLY.contains(&c.id) && !crate::toolbar::coming_soon(app, c))
                .map(|(k, c)| {
                    front += usize::from(k < promoted);
                    c
                })
                .collect();
            (!kept.is_empty()).then_some((panel, kept, front))
        })
        .collect()
}

/// Command `c` as the headset shows it: its ribbon name, its icon, whether it can start (and why
/// not) as the ribbon decides, and whether it shows pressed.
pub fn entry(app: &SolveApp, c: &'static solidcraft_engine::CommandSpec) -> ToolEntry {
    let info = crate::render_workspace::interactive_command_info(app, c);
    ToolEntry {
        id: c.id,
        icon: Some(c.icon).filter(|icon| !icon.is_empty()),
        label: app.tr_label(crate::workspace::ribbon_button_label(c)).to_string(),
        enabled: info.enabled,
        why: info.disabled_reason.filter(|_| !info.enabled).map(|why| app.tr_label(&why).to_string()),
        pressed: crate::toolbar::shows_pressed(app, c.id),
    }
}

/// One place of a panel in the tool arc: a command, or a sketch family shown as one item (as the
/// ribbon shows it as one split button).
struct ArcSlot {
    /// The command the item is: the family's variant the ribbon shows.
    id: &'static str,
    /// The family's other variants the headset offers, in the family's order.
    variants: Vec<&'static str>,
}

/// A panel's `commands` (as [`offered`] gives them, the first `front` of them in front) as the
/// arc's slots in their order, each sketch family once where its first variant is (as the
/// variant last used, `Choices::selected`), and how many of the slots are in front.
fn arc_slots(app: &SolveApp, commands: &[&'static solidcraft_engine::CommandSpec], front: usize) -> (Vec<ArcSlot>, usize) {
    let offered = |id: &str| commands.iter().any(|c| c.id == id);
    let mut slots: Vec<ArcSlot> = Vec::new();
    let mut families: Vec<&'static str> = Vec::new();
    let mut slots_in_front = 0;
    for (k, c) in commands.iter().enumerate() {
        let slot = match crate::sketch_families::family(c.id) {
            Some(f) if families.contains(&f.label) => continue,
            Some(f) => {
                families.push(f.label);
                let members: Vec<&'static str> = f.commands.iter().copied().filter(|id| offered(id)).collect();
                let chosen = app.preferences.sketch_variants.selected(f).map(|s| s.id).filter(|id| members.contains(id));
                let id = chosen.unwrap_or(c.id);
                ArcSlot { id, variants: members.into_iter().filter(|m| *m != id).collect() }
            }
            None => ArcSlot { id: c.id, variants: Vec::new() },
        };
        slots_in_front += usize::from(k < front);
        slots.push(slot);
    }
    (slots, slots_in_front)
}

/// The tool arc's commands for the tab the headset's tools window shows (its `tools`, as
/// [`tab_shown`] keeps it: the tab chosen there, else the ribbon's, SKETCH while a sketch is open;
/// `None`: the ribbon's; the first tab where it shows none of the headset's), from the same panels
/// and filter as the tools window, so the two never disagree and a command added upstream is in
/// both.
///
/// The row is the one arranged in the headset for the tab, where there is one
/// (`VrSettings::tool_arcs`; its commands the tab no longer offers left out), else the tab's own
/// ([`stock_arc`]). The arc opens on the item holding what is open now, else the one holding
/// `last` (the last pick), else the arranged layout's own, else the first that can start. Empty
/// where the workspace has no tabs (rendering).
pub fn arc_tools(app: &SolveApp, tools: Option<&mut Tools>, max_row: usize, max_column: usize, last: Option<&str>) -> ArcTools {
    let tabs = crate::workspace::visible_tabs(app);
    let mut ribbon = Tools::default();
    let Some(tab) = tab_shown(app, tools.unwrap_or(&mut ribbon), &tabs) else {
        return ArcTools::default();
    };
    arc_of(app, tab, max_row, max_column, last)
}

/// The tool arc of `context` (`vr_arc_contexts`), as [`arc_tools`] is a tab's: the layout
/// arranged in the headset for it, else its own; its [`ArcTools::tab`] the context's key, under
/// which arranging it keeps its layout.
pub fn context_arc(app: &SolveApp, context: crate::vr_arc_contexts::ArcContext, max_row: usize, max_column: usize, last: Option<&str>) -> ArcTools {
    let mut arc = arc_of(app, context.key(), max_row, max_column, last);
    // A context that offers only what fits what is selected (`vr_arc_contexts::fits`): its row
    // and columns narrowed to that, or as they are when nothing fits (each saying why not).
    if context.narrows() {
        let keep = |id: &str| crate::vr_arc_contexts::fits(app, id);
        let narrowed: Vec<ArcItem> = arc
            .items
            .iter()
            .flat_map(|item| std::iter::once(item.id).chain(item.up.iter().copied()).chain(item.down.iter().copied()))
            .filter(|id| keep(id))
            .fold(Vec::new(), |mut out: Vec<ArcItem>, id| {
                if out.len() < max_row && !out.iter().any(|i| i.id == id) {
                    out.push(ArcItem { id, up: Vec::new(), down: Vec::new() });
                }
                out
            });
        if !narrowed.is_empty() {
            arc.focus = 0;
            arc.items = narrowed;
        }
    }
    arc
}

/// [`arc_tools`] for the tab, or the context, kept under `tab`.
fn arc_of(app: &SolveApp, tab: &'static str, max_row: usize, max_column: usize, last: Option<&str>) -> ArcTools {
    let custom = custom_arc(app, tab, max_row, max_column);
    let is_custom = custom.is_some();
    let (items, home) = custom.unwrap_or_else(|| (stock_arc(app, tab, max_row, max_column), None));
    let entries =
        entries_of(app, items.iter().flat_map(|item| std::iter::once(item.id).chain(item.up.iter().copied()).chain(item.down.iter().copied())));
    // The item holding `id`: as the item itself first, then in the column below (its panel's),
    // then above.
    let holding = |id: &str| {
        items
            .iter()
            .position(|item| item.id == id)
            .or_else(|| items.iter().position(|item| item.down.contains(&id)))
            .or_else(|| items.iter().position(|item| item.up.contains(&id)))
    };
    let enabled = |id: &str| entries.iter().any(|e| e.id == id && e.enabled);
    let focus = entries
        .iter()
        .filter(|e| e.pressed)
        .find_map(|e| holding(e.id))
        .or_else(|| last.and_then(holding))
        .or_else(|| home.and_then(|home| items.iter().position(|item| item.id == home)))
        .or_else(|| items.iter().position(|item| enabled(item.id)))
        .unwrap_or(0);
    ArcTools { tab: Some(tab), items, focus, entries, custom: is_custom }
}

/// The entry of each command of `ids` once, in their order; an id that names no command has none.
fn entries_of(app: &SolveApp, ids: impl IntoIterator<Item = &'static str>) -> Vec<ToolEntry> {
    let mut entries: Vec<ToolEntry> = Vec::new();
    for id in ids {
        if !entries.iter().any(|e| e.id == id)
            && let Some(c) = solidcraft_engine::find_command(id)
        {
            entries.push(entry(app, c));
        }
    }
    entries
}

/// The tab's own tool arc: its row holds the ribbon's front buttons in its order, at most
/// `max_row`: every panel's first one, then the rest of each panel's front ones while there is
/// room. A sketch family is one item, the variant last used. Below every item of a panel are that
/// panel's other commands (the ribbon's menu; a family there as the variant last used). Above an
/// item are its family's other variants, then the other panels' commands that are not in the row,
/// the nearest panel first (the one to the right before the one to the left), so that both ways
/// lead somewhere and every command of the tab is a lift or a lowering away along the row. At most
/// `max_column` a column.
pub(crate) fn stock_arc(app: &SolveApp, tab: &str, max_row: usize, max_column: usize) -> Vec<ArcItem> {
    // A context's own (`vr_arc_contexts`), kept under its key.
    if let Some(context) = crate::vr_arc_contexts::ArcContext::of_key(tab) {
        return crate::vr_arc_contexts::stock(app, context, max_row, max_column);
    }
    let panels: Vec<(Vec<ArcSlot>, usize)> = offered(app, tab).into_iter().map(|(_, commands, front)| arc_slots(app, &commands, front)).collect();
    // How many of each panel's slots stand in the row: one each in the ribbon's order, so that
    // every panel can be reached while there is room, then the rest of the front ones.
    let mut taken = vec![0_usize; panels.len()];
    let mut room = max_row;
    for t in taken.iter_mut() {
        if room == 0 {
            break;
        }
        *t = 1;
        room -= 1;
    }
    for (t, (_, front)) in taken.iter_mut().zip(&panels) {
        let more = front.saturating_sub(*t).min(room) * usize::from(*t > 0);
        *t += more;
        room -= more;
    }
    // Each panel's slots that are not in the row.
    let rests: Vec<Vec<&'static str>> = panels.iter().zip(&taken).map(|((slots, _), t)| slots.iter().skip(*t).map(|s| s.id).collect()).collect();
    let mut items = Vec::new();
    for (p, ((slots, _), taken)) in panels.iter().zip(&taken).enumerate() {
        let down: Vec<&'static str> = rests.get(p).map(|rest| rest.iter().copied().take(max_column).collect()).unwrap_or_default();
        // The other panels, nearest first, the one to the right before the one to the left.
        let others: Vec<&'static str> = (1..panels.len())
            .flat_map(|d| [p.checked_add(d).filter(|q| *q < panels.len()), p.checked_sub(d)])
            .flatten()
            .filter_map(|q| rests.get(q))
            .flatten()
            .copied()
            .collect();
        for s in slots.iter().take(*taken) {
            let mut up: Vec<&'static str> = Vec::new();
            for id in s.variants.iter().chain(&others) {
                if up.len() >= max_column {
                    break;
                }
                if *id != s.id && !up.contains(id) {
                    up.push(*id);
                }
            }
            items.push(ArcItem { id: s.id, up, down: down.clone() });
        }
    }
    items
}

/// The tool arc arranged in the headset for `tab` (`VrSettings::tool_arcs`), and the command it
/// opens on: its commands the tab offers (others, a command renamed or gone, are left out, each
/// once in the row and in each column), at most `max_row` in the row and `max_column` a column.
/// `None` where there is none, or none of its row is offered.
fn custom_arc(app: &SolveApp, tab: &str, max_row: usize, max_column: usize) -> Option<(Vec<ArcItem>, Option<&'static str>)> {
    let layout = app.preferences.vr.tool_arcs.iter().find(|l| l.tab == tab)?;
    let offered = layout_tools(app, tab);
    let known = |id: &str| offered.iter().copied().find(|o| *o == id);
    let column = |list: &[String]| {
        let mut out: Vec<&'static str> = Vec::new();
        for id in list.iter().filter_map(|id| known(id.as_str())) {
            if out.len() >= max_column {
                break;
            }
            if !out.contains(&id) {
                out.push(id);
            }
        }
        out
    };
    let mut items: Vec<ArcItem> = Vec::new();
    for item in &layout.row {
        if items.len() >= max_row {
            break;
        }
        if let Some(id) = known(item.id.as_str())
            && !items.iter().any(|i| i.id == id)
        {
            items.push(ArcItem { id, up: column(&item.up), down: column(&item.down) });
        }
    }
    (!items.is_empty()).then(|| (items, layout.home.as_deref().and_then(known)))
}

/// Every command the tool arc kept under `tab` may hold, each once: the tab's, in the ribbon's
/// order, or a context's (`vr_arc_contexts::palette`).
fn layout_tools(app: &SolveApp, tab: &str) -> Vec<&'static str> {
    if let Some(context) = crate::vr_arc_contexts::ArcContext::of_key(tab) {
        return crate::vr_arc_contexts::palette(app, context);
    }
    let mut tools: Vec<&'static str> = Vec::new();
    for c in offered(app, tab).into_iter().flat_map(|(_, commands, _)| commands) {
        if !tools.contains(&c.id) {
            tools.push(c.id);
        }
    }
    tools
}

/// What arranging the tool arc of `tab` in the headset needs ([`ArcEditing`]): the tab's own
/// layout as [`stock_arc`] makes it (the arc opening on its first tool that can start), every
/// command the tab offers in the ribbon's order, and the entry of each.
pub fn arc_editing(app: &SolveApp, tab: &str, max_row: usize, max_column: usize) -> ArcEditing {
    let stock = stock_arc(app, tab, max_row, max_column);
    let tools = layout_tools(app, tab);
    let entries = entries_of(
        app,
        tools
            .iter()
            .copied()
            .chain(stock.iter().flat_map(|item| std::iter::once(item.id).chain(item.up.iter().copied()).chain(item.down.iter().copied()))),
    );
    let stock_focus = stock.iter().position(|item| entries.iter().any(|e| e.id == item.id && e.enabled)).unwrap_or(0);
    ArcEditing { stock, stock_focus, tools, entries }
}

/// Every tab the tool arc can show, in the ribbon's order (the design's tabs with SKETCH after
/// MODEL, the specialty tabs, then the drawing's), each with every command its arc can show: its
/// row, its columns and the arranging's "+"s offer only what the tab offers ([`offered`]), so this
/// is all of it, in the ribbon's order, each command once a tab. A tab offering nothing is left
/// out. What the headset's 3D icons are counted against (docs/vr.md, "The tool arc's icons").
pub fn arc_catalog(app: &SolveApp) -> Vec<(&'static str, Vec<ToolEntry>)> {
    let ws = |t: &[&'static str]| t.to_vec();
    let mut tabs = ws(crate::workspace::TABS);
    let at = tabs.iter().position(|t| *t == "MODEL").map_or(0, |i| i + 1);
    tabs.insert(at, "SKETCH");
    tabs.extend(crate::workspace::SPECIALTY_TABS.iter().map(|o| o.tab));
    tabs.extend(ws(crate::workspace::DRAWING_TABS));
    tabs.into_iter()
        .filter_map(|tab| {
            let entries = entries_of(app, offered(app, tab).into_iter().flat_map(|(_, commands, _)| commands).map(|c| c.id));
            (!entries.is_empty()).then_some((tab, entries))
        })
        .collect()
}

/// The tool arc of `tab` as arranged in the headset (`row`, opening on `home`) kept in the
/// preferences (`VrSettings::tool_arcs`), in place of the tab's earlier one. A row that is the
/// tab's own layout (as [`stock_arc`] makes it with `max_row` and `max_column`) keeps none, so the
/// tab goes on showing its own, as the ribbon changes.
pub fn save_arc_layout(
    app: &mut SolveApp,
    tab: &str,
    row: Vec<crate::vr_settings::ArcLayoutItem>,
    home: Option<String>,
    max_row: usize,
    max_column: usize,
) {
    keep_arc_layout(app, tab, row, home, max_row, max_column, false);
}

/// [`save_arc_layout`] for a layout whose home was chosen in the headset (a double press while
/// arranging): kept even where the row is the tab's own, which keeps no home of its own.
pub fn save_arc_layout_homed(
    app: &mut SolveApp,
    tab: &str,
    row: Vec<crate::vr_settings::ArcLayoutItem>,
    home: Option<String>,
    max_row: usize,
    max_column: usize,
) {
    keep_arc_layout(app, tab, row, home, max_row, max_column, true);
}

/// [`save_arc_layout`], kept even as the tab's own row where `always`.
fn keep_arc_layout(
    app: &mut SolveApp,
    tab: &str,
    row: Vec<crate::vr_settings::ArcLayoutItem>,
    home: Option<String>,
    max_row: usize,
    max_column: usize,
    always: bool,
) {
    let stock = stock_arc(app, tab, max_row, max_column);
    let same = |a: &[&str], b: &[String]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| *a == b.as_str());
    let own = stock.len() == row.len() && stock.iter().zip(&row).all(|(s, r)| s.id == r.id && same(&s.up, &r.up) && same(&s.down, &r.down));
    let layouts = &mut app.preferences.vr.tool_arcs;
    layouts.retain(|l| l.tab != tab);
    if !own || always {
        layouts.push(crate::vr_settings::ArcLayout { tab: tab.to_string(), row, home });
        // Kept to as many as there can be: the oldest go first.
        let over = layouts.len().saturating_sub(crate::vr_settings::ARC_LAYOUTS);
        *layouts = layouts.split_off(over);
    }
}

/// One tab of the arranged tool arc's tool picker ([`arc_picker`]): a group of the ribbon's (a
/// panel of the tab, or a context's own tools) with the tools it offers, each with whether it fits
/// the place being added to ([`picker_fits`]), those that fit first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickerTab {
    pub name: String,
    pub tools: Vec<(&'static str, bool)>,
}

/// The ribbon tab whose panels group the tools of the arc kept under `tab`: the tab itself, or for
/// a context the tab its palette comes from (`vr_arc_contexts::palette`).
fn picker_base(tab: &str) -> &str {
    use crate::vr_arc_contexts::ArcContext;
    match ArcContext::of_key(tab) {
        Some(ArcContext::Sketch | ArcContext::SketchSelection) => "SKETCH",
        Some(_) => "MODEL",
        None => tab,
    }
}

/// The tool family `id` is of: a sketch family of the ribbon's split buttons
/// (`sketch_families`), else the drawing tools' kinds of shape (`vr_sketch_draw::FAMILIES`).
fn family_of(id: &str) -> Option<&'static [&'static str]> {
    crate::sketch_families::family(id)
        .map(|f| f.commands)
        .or_else(|| crate::vr_sketch_draw::family_of(id).and_then(|(f, _)| crate::vr_sketch_draw::FAMILIES.get(f).copied()))
}

/// Whether tool `id` fits the place being added to in the arc kept under `tab`: at the end of a
/// column whose row tool is `anchor`, the same family as it ([`family_of`]: a rectangle's column
/// takes the other rectangles) or, for a tool of no family, the same ribbon panel; at an end of the
/// row (`anchor` `None`), a context's own tools (a tab's arc: every tool of the tab fits). The
/// picker shows those first and the rest greyed.
pub fn picker_fits(app: &SolveApp, tab: &str, anchor: Option<&str>, id: &str) -> bool {
    match anchor {
        Some(anchor) => match family_of(anchor) {
            Some(family) => family.contains(&id),
            None => offered(app, picker_base(tab))
                .iter()
                .any(|(_, commands, _)| commands.iter().any(|c| c.id == anchor) && commands.iter().any(|c| c.id == id)),
        },
        None => match crate::vr_arc_contexts::ArcContext::of_key(tab) {
            Some(context) => crate::vr_arc_contexts::stock(app, context, usize::MAX, usize::MAX)
                .iter()
                .any(|item| item.id == id || item.up.contains(&id) || item.down.contains(&id)),
            None => true,
        },
    }
}

/// The tool picker's tabs for adding one of `offered` (what the "+" offers) to the arc kept under
/// `tab`: the ribbon's panels of its tab in their order (a context's own tools first, under the
/// context's name, then the panels of the tab its palette comes from), each with the offered tools
/// it holds, those that fit ([`picker_fits`]; `anchor`: the row tool of the column added to, `None`
/// for the row) first, each group in the ribbon's order. Each tool once, in the first tab that has
/// it; one in no panel goes with the first tab. Tabs with nothing are left out.
pub fn arc_picker(app: &SolveApp, tab: &str, anchor: Option<&str>, offered_ids: &[String]) -> Vec<PickerTab> {
    let mut groups: Vec<(String, Vec<&'static str>)> = Vec::new();
    if let Some(context) = crate::vr_arc_contexts::ArcContext::of_key(tab) {
        let own: Vec<&'static str> = crate::vr_arc_contexts::stock(app, context, usize::MAX, usize::MAX)
            .iter()
            .flat_map(|item| std::iter::once(item.id).chain(item.up.iter().copied()).chain(item.down.iter().copied()))
            .collect();
        groups.push((solidcraft_ui_text::tr(context.words()).to_string(), own));
    }
    for (panel, commands, _) in offered(app, picker_base(tab)) {
        let name = app.tr_label(&crate::workspace::word_cased(panel)).to_string();
        groups.push((name, commands.iter().map(|c| c.id).collect()));
    }
    let wanted = |id: &str| offered_ids.iter().any(|o| o == id);
    let mut placed: Vec<&'static str> = Vec::new();
    let mut tabs: Vec<PickerTab> = Vec::new();
    for (name, ids) in groups {
        let mut tools: Vec<(&'static str, bool)> = Vec::new();
        for id in ids {
            if wanted(id) && !placed.contains(&id) {
                placed.push(id);
                tools.push((id, picker_fits(app, tab, anchor, id)));
            }
        }
        tabs.push(PickerTab { name, tools });
    }
    // Offered but in no group: with the first tab.
    let rest: Vec<(&'static str, bool)> = offered_ids
        .iter()
        .filter_map(|id| solidcraft_engine::find_command(id).map(|c| c.id))
        .filter(|id| !placed.contains(id))
        .map(|id| (id, picker_fits(app, tab, anchor, id)))
        .collect();
    if let Some(first) = tabs.first_mut() {
        first.tools.extend(rest);
    }
    for t in &mut tabs {
        // Those that fit first, each part in its order.
        t.tools.sort_by_key(|(_, fits)| !*fits);
    }
    tabs.retain(|t| !t.tools.is_empty());
    tabs
}

/// Every tab's tool arc as its own again: the layouts arranged in the headset for the tabs dropped
/// (Preferences › XR › VR › Tool arc › Reset tool arc layouts); the contexts' are kept
/// (`vr_arc_contexts::reset_layouts`).
pub fn reset_arc_layouts(app: &mut SolveApp) {
    app.preferences.vr.tool_arcs.retain(|l| crate::vr_arc_contexts::ArcContext::of_key(&l.tab).is_some());
}

/// The tabs, then the shown tab's tools panel by panel, a button each.
fn palette(app: &mut SolveApp, ui: &mut egui::Ui, tools: &mut Tools) {
    let t = Tokens::get();
    let tabs = crate::workspace::visible_tabs(app);
    let Some(tab) = tab_shown(app, tools, &tabs) else { return };
    ui.horizontal_wrapped(|ui| {
        for id in &tabs {
            let name = crate::workspace::tab_name(id);
            let words = app.tr_label(&name).to_string();
            let chosen = *id == tab;
            let response = ui.selectable_label(chosen, egui::RichText::new(words).size(t.font_small));
            crate::scenario::publish_target(&format!("vr_tools_tab:{id}"), response.rect);
            if response.clicked() && !chosen {
                choose(tools, id);
            }
        }
    });
    ui.add_space(t.space_4);
    let mut start = None;
    for (panel, commands, _) in offered(app, tab) {
        let heading = crate::workspace::word_cased(panel);
        ui.label(egui::RichText::new(app.tr_label(&heading)).size(t.font_small).color(t.form_dim));
        ui.horizontal_wrapped(|ui| {
            for c in commands {
                let e = entry(app, c);
                let response = tool_button(ui, c.icon, &e.label, e.enabled, e.pressed);
                crate::scenario::publish_target(&format!("vr_tool:{}", c.id), response.rect);
                if response.clicked() && e.enabled {
                    start = Some(c.id);
                }
            }
        });
        ui.add_space(t.space_4);
    }
    // After the drawing: a tool starts as its ribbon button starts it, with no button of the
    // window's to drop a menu from.
    if let Some(id) = start {
        app.start_at(id, None);
    }
}

/// Whether icons are drawn for a dark theme: the window's style, which the headset's context
/// copies.
fn dark(ui: &egui::Ui) -> bool {
    ui.visuals().dark_mode
}

/// One tool's button: its icon over its label, lit while the ray is on it, filled while its tool
/// is the one open, faded while it cannot start.
fn tool_button(ui: &mut egui::Ui, icon: &str, label: &str, enabled: bool, pressed: bool) -> egui::Response {
    let t = Tokens::get();
    let (rect, response) = ui.allocate_exact_size(BUTTON, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let radius = f32::from(t.radius_md);
    if pressed {
        ui.painter().rect_filled(rect, radius, t.selected_bg);
    } else if enabled && response.hovered() {
        ui.painter().rect_filled(rect, radius, t.hover);
    }
    let glyph = egui::Rect::from_center_size(pos2(rect.center().x, rect.top() + 6.0 + ICON * 0.5), vec2(ICON, ICON));
    if !icon.is_empty() {
        crate::icons::paint_on(ui.painter(), glyph, icon, Some(dark(ui)), if enabled { 1.0 } else { 0.35 });
    }
    let ink = if pressed {
        t.selected_ink
    } else if enabled {
        t.form_ink
    } else {
        t.text_dim
    };
    let text = egui::text::LayoutJob::simple(label.to_string(), FontId::proportional(t.font_small), ink, rect.width() - 6.0);
    let galley = ui.painter().layout_job(text);
    let at = pos2(rect.center().x - galley.size().x * 0.5, glyph.bottom() + 3.0);
    ui.painter().galley(at, galley, ink);
    response
}
