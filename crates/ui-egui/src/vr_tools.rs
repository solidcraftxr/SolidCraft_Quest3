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
    /// The plugin command dialog shown as a card, and what its last run said.
    plugins: crate::plugin_menu::vr::Card,
}

/// Whether a dialog the tools window shows is open ([`crate::dialogs::detached`]): the window turns
/// to its tools when one opens.
pub fn dialog_open(app: &SolveApp) -> bool {
    crate::dialogs::detached(app).is_some()
}

/// Whether the offer to recover the designs SolidCraft closed before saving waits for an answer
/// ([`crate::recovery_ui::prompt`]): the window turns to its tools, where the offer's card is,
/// when it comes.
pub fn recovery_offered(app: &SolveApp) -> bool {
    crate::recovery_ui::prompt(app).is_some()
}

/// The tools window's content into `ui` (of the headset's context): the offer to recover unsaved
/// designs, the running tool, the open dialog, the open plugin command's dialog, then the tools
/// of the tab shown.
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui, tools: &mut Tools) {
    // The dialog's value fields read SolidCraft's expressions here as on the desktop: plain
    // numbers and their units, which the headset's hand changes (`ui_kit::hand_scrub`).
    crate::params_dialog::install_expressions(ui.ctx());
    egui::ScrollArea::vertical().id_salt("sc_vr_tools").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        recovery(app, ui);
        running(app, ui);
        dialog(app, ui);
        plugin_dialog(app, ui, tools);
        palette(app, ui, tools);
    });
}

/// The plugin command's dialog a button of the window opened, as a card like the open dialog's
/// (`plugin_menu::vr`): its rows, Run and Cancel.
fn plugin_dialog(app: &mut SolveApp, ui: &mut egui::Ui, tools: &mut Tools) {
    let t = Tokens::get();
    let mut drawn = false;
    crate::plugin_menu::vr::show(app, ui, &mut tools.plugins, |ui, icon, title, rows| {
        drawn = true;
        card(ui, t.accent, |ui| {
            card_title(ui, icon, title);
            ui.separator();
            rows(ui);
        });
    });
    if drawn {
        ui.add_space(t.space_8);
    }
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
            let list = crate::recovery_ui::listed(app);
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
/// nearest the row first. In a tab's own layout ([`stock_arc`]) an item is one kind of work: below
/// it more of the same, above it its close relative ([`LAID_ARCS`]); in one made from the ribbon,
/// below it the rest of its panel (the ribbon's menu), above it its sketch family's other variants
/// (which the ribbon puts under its split button), then the tab's other panels' tools that are not
/// in the row, the nearest panels first.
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
    /// The presets' entry that stands for what the arc shows ([`add_presets`]); `None` without
    /// the presets' item, or where none does.
    pub preset: Option<&'static str>,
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

/// The panels of `tab` on the ribbon now, as [`offered_ever`] has them: without a group of ways out
/// while there is nothing to leave (`toolbar::panel_shown`: Finish and Cancel of Annotate, the
/// parent of the active component). What the tools window and the arcs' own layouts show.
pub(crate) fn offered(app: &SolveApp, tab: &str) -> Vec<(&'static str, Vec<&'static solidcraft_engine::CommandSpec>, usize)> {
    offered_ever(app, tab).into_iter().filter(|(panel, _, _)| crate::toolbar::panel_shown(app, tab, panel)).collect()
}

/// The panels of `tab` with the commands the headset offers in each, and how many of those the
/// ribbon puts in front (its buttons; the rest are in the panel's menu). The ribbon's own data
/// (`workspace::panels`, `workspace::layout`), so a command added upstream shows here too; what is
/// only for agents, tools still to come, and Finish Edit outside an edit in place are left out. A
/// panel with nothing left is too. The other groups the ribbon hides at times are here: what can
/// be called by name ([`catalog_ids`]) and what an arranged arc may hold do not change with them.
pub(crate) fn offered_ever(app: &SolveApp, tab: &str) -> Vec<(&'static str, Vec<&'static solidcraft_engine::CommandSpec>, usize)> {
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

/// The tools of another tab that `tab`'s own arc holds too ([`MODEL_GUESTS`]), while that tab is
/// shown; the tools window has them on their own tab only.
pub(crate) fn guests(app: &SolveApp, tab: &str) -> Vec<&'static str> {
    if tab != "MODEL" || !crate::workspace::visible_tabs(app).contains(&GUESTS_TAB) {
        return Vec::new();
    }
    let offers: Vec<&'static str> = offered(app, GUESTS_TAB).into_iter().flat_map(|(_, commands, _)| commands).map(|c| c.id).collect();
    MODEL_GUESTS.iter().copied().filter(|id| offers.contains(id)).collect()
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
        pressed: solidcraft_engine::cmd::state::command_state(&app.session, &crate::toolbar::state_overlay(app), c.id).pressed,
    }
}

/// The colour SolidCraft's icon set gives icon `icon` as its own (the middle step of its accent:
/// a sketch tool's green, a surface tool's orange, a mesh tool's yellow, a form tool's purple, a
/// relation's red, construction's brown), in the theme shown; `None` for an icon of the set's
/// base colours, which the headset paints in its own accent. What the headset's 3D icons paint
/// their accent parts in, so a tool reads as on the desktop.
pub fn icon_accent(icon: &str) -> Option<egui::Color32> {
    let accent = crate::ui_kit::icons::resolve(icon).accent?;
    let look = crate::ui_kit::icons::Look::themed(solidcraft_theme::is_dark(), Some(accent), solidcraft_theme::vision());
    Some(crate::ui_kit::icons::role_colour("active-2", look))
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
/// and filter as the tools window (and the [`guests`] from another tab), so the two never disagree
/// and a command added upstream is in both.
///
/// The row is the one arranged in the headset for the tab, where there is one
/// (`VrSettings::tool_arcs`; its commands the tab no longer offers left out), else the tab's own
/// ([`stock_arc`]). The arc opens on the item holding what is open now, else the one holding
/// `last` (the last pick), else the arranged layout's own, or the tab's own layout's
/// ([`stock_home`]), else the first that can start. Empty
/// where the workspace has no tabs (rendering).
pub fn arc_tools(app: &SolveApp, tools: Option<&mut Tools>, max_row: usize, max_column: usize, last: Option<&str>) -> ArcTools {
    let tabs = crate::workspace::visible_tabs(app);
    let mut ribbon = Tools::default();
    let Some(tab) = tab_shown(app, tools.unwrap_or(&mut ribbon), &tabs) else {
        return ArcTools::default();
    };
    // A preset chosen in the headset comes before the tab the tools window shows.
    arc_of(app, preset_key(app).unwrap_or(tab), max_row, max_column, last)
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
        .or_else(|| stock_home(tab).filter(|home| !is_custom && enabled(home)).and_then(|home| items.iter().position(|item| item.id == home)))
        .or_else(|| items.iter().position(|item| enabled(item.id)))
        .unwrap_or(0);
    ArcTools { tab: Some(tab), items, focus, entries, custom: is_custom, preset: None }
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

/// The tab's own tool arc. The tabs laid out here by kind of work are as [`LAID_ARCS`] has them. Any
/// other's (SKETCH, FORM, a drawing's) is made from the ribbon: its row holds the ribbon's front
/// buttons in its order, at most `max_row`: every panel's first one, then the rest of each panel's front ones while there is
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
    // A preset's (`#all`, and what Reset puts back in a saved one): the tools of every tab.
    if is_preset_key(tab) {
        return all_arc(app, max_row, max_column);
    }
    // A tab laid out here by use ([`LAID_ARCS`]).
    let laid = laid_of(tab).map(|laid| laid_arc(app, tab, laid, max_row, max_column)).unwrap_or_default();
    if !laid.is_empty() {
        return laid;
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

/// One item of a tool arc laid out here: one kind of work, of the row's tool, the tools below it
/// (more of the same) and those above it (its close relative), the likeliest next to the row.
struct Laid {
    /// The key of what the item is for, in a word or two, which the arc says before the name of
    /// a tool of it ([`arc_kind`]); empty in the tabs with few enough items to need none.
    kind: &'static str,
    id: &'static str,
    down: &'static [&'static str],
    up: &'static [&'static str],
}

/// The MODEL tab's own tool arc: an item a kind of work, in the order a part is built, what it
/// stands on to the left of the sketch it opens on ([`stock_home`]), what is done to a solid to the
/// right. The Measure item holds tools of the INSPECT tab ([`MODEL_GUESTS`]). What the tab offers
/// and is not named here is dealt into the columns with room ([`laid_arc`]).
const MODEL_ARC: &[Laid] = &[
    Laid {
        kind: "vr.arc_kind_axis_point",
        id: "construct.axis",
        down: &[
            "construct.axis.through_cylinder",
            "construct.axis.edge",
            "construct.axis.two_points",
            "construct.axis.normal_to_face",
            "construct.axis.two_planes",
        ],
        up: &[
            "construct.point",
            "construct.point.vertex",
            "construct.point.center",
            "construct.point.along_path",
            "construct.point.two_edges",
            "construct.point.edge_plane",
            "construct.point.three_planes",
            "construct.point.average",
        ],
    },
    Laid {
        kind: "vr.arc_kind_plane",
        id: "construct.plane",
        down: &["construct.plane.offset", "construct.plane.at_angle", "construct.plane.midplane", "construct.plane.tangent"],
        up: &[
            "construct.plane.three_points",
            "construct.plane.two_edges",
            "construct.plane.along_path",
            "construct.plane.perpendicular",
            "construct.plane.axis_point",
            "construct.plane.square_to_line",
        ],
    },
    Laid {
        kind: "vr.arc_kind_sketch",
        id: "sketch.create",
        down: &["sketch.edit"],
        up: &[
            "sketch.create3d",
            "sketch.line3d",
            "sketch.spline3d",
            "sketch.arc3d",
            "sketch.point3d",
            "sketch.spline3d.control_point",
            "sketch.blend_curve3d",
        ],
    },
    Laid {
        kind: "vr.arc_kind_solid",
        id: "solid.extrude",
        down: &[
            "solid.revolve",
            "solid.sweep",
            "solid.loft",
            "solid.pipe",
            "solid.rib",
            "solid.web",
            "solid.emboss",
            "form.prototype.create",
        ],
        up: &["solid.box", "solid.cylinder", "solid.sphere", "solid.cone", "solid.torus", "solid.wedge", "solid.coil", "solid.bounding_solid"],
    },
    Laid {
        kind: "vr.arc_kind_hole_joint",
        id: "solid.hole",
        down: &["solid.thread", "solid.cell_grid", "shaft_spline.insert"],
        up: &["solid.finger_joint", "solid.tab_slot", "solid.dogbone", "solid.living_hinge"],
    },
    Laid { kind: "vr.arc_kind_edge", id: "solid.fillet", down: &["solid.chamfer", "solid.vertex_chamfer"], up: &[] },
    Laid {
        kind: "vr.arc_kind_face",
        id: "solid.press_pull",
        down: &["solid.offset_face", "solid.transform_face", "solid.replace_face", "face.delete", "solid.split_face", "solid.dome"],
        up: &[],
    },
    Laid {
        kind: "vr.arc_kind_wall",
        id: "solid.shell",
        down: &["solid.draft", "solid.parting_draft"],
        up: &["plastic.boss", "plastic.lip", "plastic.snap_fit", "plastic.rest"],
    },
    Laid {
        kind: "vr.arc_kind_body",
        id: "solid.combine",
        down: &["solid.split_body", "solid.scale", "solid.boundary_fill", "solid.remove", "sheet.convert"],
        up: &[],
    },
    Laid {
        kind: "vr.arc_kind_move_copy",
        id: "solid.move",
        down: &["solid.align", "scan.align"],
        up: &["solid.mirror", "solid.pattern.rectangular", "solid.pattern.circular", "solid.pattern.path"],
    },
    Laid {
        kind: "vr.arc_kind_measure",
        id: "inspect.measure",
        down: &["inspect.section", "inspect.interference", "inspect.center_of_mass", "component.properties"],
        up: &[],
    },
    Laid {
        kind: "vr.arc_kind_design",
        id: "parameters.change",
        down: &["config.table", "config.configure"],
        up: &["timeline.delete", "component.activate.parent", "component.finish_edit"],
    },
];

/// The tools of the INSPECT tab the MODEL tab's own arc holds too, so that measuring a part is not
/// a change of tab ([`guests`]).
const MODEL_GUESTS: &[&str] = &["inspect.measure", "inspect.section", "inspect.interference", "inspect.center_of_mass", "component.properties"];

/// The tab of [`MODEL_GUESTS`].
const GUESTS_TAB: &str = "INSPECT";

/// The SURFACE tab's own tool arc: the surfaces made from a sketch, from a face and into a gap, what
/// trims, rounds and joins them, Thicken to end as a solid, then fairing, the Form and the meshes.
const SURFACE_ARC: &[Laid] = &[
    Laid { kind: "vr.arc_kind_sketch", id: "sketch.create", down: &[], up: &[] },
    Laid { kind: "vr.arc_kind_from_sketch", id: "surface.extrude", down: &["surface.revolve", "surface.sweep", "surface.loft"], up: &[] },
    Laid { kind: "vr.arc_kind_from_face", id: "surface.offset", down: &["surface.ruled", "surface.midsurface", "surface.offset_curve"], up: &[] },
    Laid { kind: "vr.arc_kind_fill_gap", id: "surface.patch", down: &["surface.boundary", "surface.blend"], up: &[] },
    Laid { kind: "vr.arc_kind_cut_extend", id: "surface.trim", down: &["surface.extend", "surface.untrim", "solid.split_body"], up: &[] },
    Laid { kind: "vr.arc_kind_edge", id: "surface.fillet", down: &["surface.chamfer"], up: &[] },
    Laid { kind: "vr.arc_kind_join", id: "surface.stitch", down: &["surface.unstitch", "surface.reverse_normal"], up: &[] },
    Laid { kind: "vr.arc_kind_make_solid", id: "surface.thicken", down: &[], up: &[] },
    Laid { kind: "vr.arc_kind_smooth_fit", id: "surface.fair", down: &["surface.match", "surface.morph"], up: &[] },
    Laid {
        kind: "vr.arc_kind_form",
        id: "form.prototype.create",
        down: &[
            "form.extrude",
            "form.revolve",
            "form.edit_face",
            "form.surface",
            "form.pipe",
            "form.refined_weld",
            "form.blend.import",
            "form.blend.export",
        ],
        up: &["surface.tspline"],
    },
    Laid {
        kind: "vr.arc_kind_mesh",
        id: "file.insert_mesh",
        down: &["mesh.reduce", "mesh.convert", "mesh.section_stack", "file.save_mesh"],
        up: &[],
    },
];

/// The SHEET METAL tab's own tool arc: walls, bends, holes, flat and folded, the flat pattern, from
/// a solid.
const SHEET_ARC: &[Laid] = &[
    Laid { kind: "", id: "sketch.create", down: &[], up: &[] },
    Laid { kind: "", id: "sheet.flange", down: &["sheet.path_flange", "sheet.hem", "sheet.tab"], up: &[] },
    Laid { kind: "", id: "sheet.fold", down: &["sheet.jog", "sheet.corner_join", "solid.fillet", "solid.chamfer"], up: &[] },
    Laid { kind: "", id: "sheet.perforate", down: &["sheet.hardware"], up: &[] },
    Laid { kind: "", id: "sheet.unfold", down: &["sheet.refold"], up: &[] },
    Laid { kind: "", id: "sheet.flat_pattern", down: &["sheet.export_dxf", "sheet.export_bend_table"], up: &[] },
    Laid { kind: "", id: "sheet.convert", down: &["sheet.recognize"], up: &[] },
    Laid { kind: "", id: "sheet.manage_rules", down: &[], up: &[] },
    Laid { kind: "", id: "parameters.change", down: &["config.table", "config.configure"], up: &[] },
];

/// The WELDMENTS tab's own tool arc: the members, the plates on them, the welds.
const WELD_ARC: &[Laid] = &[
    Laid { kind: "", id: "sketch.create", down: &[], up: &[] },
    Laid { kind: "", id: "frame.member", down: &["frame.trim", "frame.rotate_member"], up: &[] },
    Laid { kind: "", id: "frame.plate", down: &["frame.end_cap", "frame.end_plate", "frame.gusset"], up: &[] },
    Laid { kind: "", id: "weld.create", down: &[], up: &[] },
    Laid { kind: "", id: "parameters.change", down: &["config.table", "config.configure"], up: &[] },
];

/// The ASSEMBLE tab's own tool arc: the parts, the joints between them and those that drive one
/// another, where a part stands, how it moves, what it touches.
const ASSEMBLE_ARC: &[Laid] = &[
    Laid { kind: "", id: "assemble.begin", down: &[], up: &[] },
    Laid { kind: "", id: "component.create", down: &["component.from_bodies", "component.insert_design", "parts.library"], up: &[] },
    Laid {
        kind: "",
        id: "joint.create",
        down: &["joint.as_built", "assembly.constraint.create", "joint.rigid_group", "joint.origin", "joint.limits"],
        up: &[],
    },
    Laid { kind: "", id: "joint.motion_link", down: &["joint.gear", "joint.rack_pinion", "joint.screw", "joint.cam"], up: &[] },
    Laid {
        kind: "",
        id: "occurrence.move",
        down: &["occurrence.ground", "joint.reach"],
        up: &["component.capture_position", "component.revert_position"],
    },
    Laid { kind: "", id: "joint.drive", down: &["motion.study", "motion.trace"], up: &[] },
    Laid { kind: "", id: "explode.create", down: &[], up: &[] },
    Laid {
        kind: "",
        id: "contact.enable_sets",
        down: &["contact.create", "contact.edit", "contact.list"],
        up: &["contact.check", "contact.enable_all", "contact.disable_all"],
    },
];

/// The tool arc of Assemble mode's tab, with what ends the mode in its row.
const ASSEMBLE_MODE_ARC: &[Laid] = &[
    Laid { kind: "", id: "joint.create", down: &["joint.as_built", "assembly.constraint.create", "joint.rigid_group"], up: &[] },
    Laid { kind: "", id: "occurrence.move", down: &["occurrence.ground", "occurrence.align"], up: &[] },
    Laid { kind: "", id: "joint.drive", down: &["assembly.drag_scope", "explode.create"], up: &[] },
    Laid { kind: "", id: "assemble.finish", down: &["assemble.cancel"], up: &[] },
];

/// The INSERT tab's own tool arc, by what comes in, then what goes out.
const INSERT_ARC: &[Laid] = &[
    Laid { kind: "", id: "file.insert_step", down: &["file.insert_mesh", "pointcloud.insert", "file.insert_gerber"], up: &[] },
    Laid { kind: "", id: "component.insert_design", down: &["component.update_links", "component.break_link"], up: &[] },
    Laid {
        kind: "",
        id: "parts.library",
        down: &["parts.fastener", "parts.resize", "parts.insert", "generator.insert"],
        up: &["gear.insert", "gear.edit", "pulley.insert"],
    },
    Laid { kind: "", id: "sketch.insert_dxf", down: &["sketch.insert_svg", "sketch.insert_airfoil"], up: &[] },
    Laid { kind: "", id: "canvas.insert", down: &["canvas.edit", "canvas.decal"], up: &[] },
    Laid { kind: "", id: "file.save_mesh", down: &["file.send_to_slicer", "file.send_to_app"], up: &[] },
];

/// The INSPECT tab's own tool arc: measuring, cutting it open, whether parts fit, whether it can be
/// made, how good its surfaces are, then the parts list, the notes and the history.
const INSPECT_ARC: &[Laid] = &[
    Laid { kind: "", id: "inspect.measure", down: &["inspect.center_of_mass", "component.properties"], up: &[] },
    Laid { kind: "", id: "inspect.section", down: &[], up: &[] },
    Laid { kind: "", id: "inspect.interference", down: &["inspect.compare", "contact.check"], up: &[] },
    Laid {
        kind: "",
        id: "inspect.draft",
        down: &["inspect.thickness", "inspect.overhang", "inspect.accessibility", "inspect.socket_reach", "inspect.minimum_radius"],
        up: &[],
    },
    Laid {
        kind: "",
        id: "inspect.zebra",
        down: &["inspect.curvature_map", "inspect.curvature_comb", "inspect.continuity", "inspect.environment_map"],
        up: &["inspect.isocurve", "inspect.control_net", "inspect.surface_types"],
    },
    Laid { kind: "", id: "assembly.bom", down: &["inspect.colored_components"], up: &[] },
    Laid { kind: "", id: "note.add", down: &["view.review"], up: &[] },
    Laid { kind: "", id: "timeline.play", down: &["timeline.dependents", "document.inspect"], up: &[] },
];

/// The ANNOTATE tab's own tool arc: where a note stands, then what is written there.
const ANNOTATE_ARC: &[Laid] = &[
    Laid { kind: "", id: "annotation.plane.add", down: &[], up: &[] },
    Laid { kind: "", id: "sketch.dimension", down: &[], up: &[] },
    Laid { kind: "", id: "annotation.frame.add", down: &["annotation.datum.add"], up: &[] },
    Laid { kind: "", id: "note.add", down: &["sketch.brush_3d"], up: &[] },
    Laid { kind: "", id: "annotation.finish", down: &["annotation.cancel"], up: &[] },
];

/// The MANAGE tab's own tool arc.
const MANAGE_ARC: &[Laid] = &[
    Laid { kind: "", id: "parameters.change", down: &["parameters.graph", "parameters.move", "parameters.import", "parameters.export"], up: &[] },
    Laid { kind: "", id: "config.table", down: &["config.configure", "config.rules", "config.preview"], up: &[] },
    Laid {
        kind: "",
        id: "appearance.assign",
        down: &["material.assign", "material.properties.validate"],
        up: &["library.apply", "library.inspect", "library.export"],
    },
    Laid { kind: "", id: "sheet.manage_rules", down: &["plastic.manage_rules", "plastic.assign_rule"], up: &[] },
    Laid { kind: "", id: "document.units", down: &["timeline.compute_all", "edit.checkpoint", "edit.restore_checkpoint"], up: &[] },
];

/// The VIEW tab's own tool arc: how the design is drawn, where it is looked at from, the saved views,
/// and which of the desktop's panels show.
const VIEW_ARC: &[Laid] = &[
    Laid { kind: "", id: "view.visual_style", down: &["view.grid", "view.ground_shadow"], up: &[] },
    Laid { kind: "", id: "view.home", down: &["view.fit", "view.navigate", "view.tool", "view.spin"], up: &[] },
    Laid { kind: "", id: "view.apply", down: &["view.save", "view.rename", "view.delete", "view.list"], up: &[] },
    Laid { kind: "", id: "view.browser", down: &["view.timeline", "view.navigation_bar", "view.ribbon_tabs_only"], up: &[] },
];

/// The All preset's own arc ([`all_arc`]): the kinds of work of every tab in twelve items, the
/// commonest tools of each. What it leaves out stays in its tab's own arc; a column may name more
/// than fits, for tools that are offered only at times.
const ALL_ARC: &[Laid] = &[
    Laid {
        kind: "vr.arc_kind_sketch_plane",
        id: "sketch.create",
        down: &[
            "sketch.edit",
            "sketch.create3d",
            "sketch.line3d",
            "sketch.spline3d",
            "sketch.arc3d",
            "sketch.point3d",
            "sketch.spline3d.control_point",
            "sketch.blend_curve3d",
        ],
        up: &[
            "construct.plane",
            "construct.plane.offset",
            "construct.plane.at_angle",
            "construct.plane.midplane",
            "construct.plane.tangent",
            "construct.plane.three_points",
            "construct.axis",
            "construct.point",
        ],
    },
    Laid {
        kind: "vr.arc_kind_solid",
        id: "solid.extrude",
        down: &["solid.revolve", "solid.sweep", "solid.loft", "solid.pipe", "solid.rib", "solid.web", "solid.emboss"],
        up: &["solid.box", "solid.cylinder", "solid.sphere", "solid.cone", "solid.torus", "solid.wedge", "solid.coil", "solid.bounding_solid"],
    },
    Laid {
        kind: "vr.arc_kind_hole_joint",
        id: "solid.hole",
        down: &["solid.thread", "solid.cell_grid", "shaft_spline.insert"],
        up: &["solid.finger_joint", "solid.tab_slot", "solid.dogbone", "solid.living_hinge"],
    },
    Laid {
        kind: "vr.arc_kind_edge_face",
        id: "solid.fillet",
        down: &[
            "solid.chamfer",
            "solid.vertex_chamfer",
            "solid.press_pull",
            "solid.offset_face",
            "solid.transform_face",
            "solid.replace_face",
            "face.delete",
            "solid.split_face",
        ],
        up: &["solid.shell", "solid.draft", "solid.parting_draft", "plastic.boss", "plastic.lip", "plastic.snap_fit", "plastic.rest", "solid.dome"],
    },
    Laid {
        kind: "vr.arc_kind_body",
        id: "solid.move",
        down: &["solid.combine", "solid.split_body", "solid.scale", "solid.boundary_fill", "solid.remove", "sheet.convert", "timeline.delete"],
        up: &["solid.mirror", "solid.pattern.rectangular", "solid.pattern.circular", "solid.pattern.path", "solid.align", "scan.align"],
    },
    Laid {
        kind: "vr.arc_kind_surface",
        id: "surface.extrude",
        down: &[
            "surface.revolve",
            "surface.sweep",
            "surface.loft",
            "surface.offset",
            "surface.ruled",
            "surface.patch",
            "surface.boundary",
            "surface.blend",
        ],
        up: &[
            "surface.trim",
            "surface.extend",
            "surface.untrim",
            "surface.fillet",
            "surface.chamfer",
            "surface.stitch",
            "surface.unstitch",
            "surface.thicken",
        ],
    },
    Laid {
        kind: "vr.arc_kind_form_mesh",
        id: "form.prototype.create",
        down: &[
            "form.extrude",
            "form.revolve",
            "form.edit_face",
            "form.surface",
            "form.pipe",
            "form.refined_weld",
            "form.blend.import",
            "form.blend.export",
        ],
        up: &[
            "mesh.convert",
            "mesh.reduce",
            "mesh.section_stack",
            "surface.fair",
            "surface.match",
            "surface.morph",
            "surface.midsurface",
            "surface.reverse_normal",
        ],
    },
    Laid {
        kind: "vr.arc_kind_sheet_frame",
        id: "sheet.flange",
        down: &["sheet.path_flange", "sheet.hem", "sheet.tab", "sheet.fold", "sheet.perforate", "sheet.unfold", "sheet.refold", "sheet.flat_pattern"],
        up: &["frame.member", "frame.trim", "frame.rotate_member", "frame.plate", "frame.end_cap", "frame.end_plate", "frame.gusset", "weld.create"],
    },
    Laid {
        kind: "vr.arc_kind_assembly",
        id: "joint.create",
        down: &[
            "joint.as_built",
            "assembly.constraint.create",
            "joint.rigid_group",
            "joint.origin",
            "joint.limits",
            "joint.drive",
            "motion.study",
            "motion.trace",
        ],
        up: &[
            "component.create",
            "occurrence.move",
            "occurrence.ground",
            "component.from_bodies",
            "explode.create",
            "assemble.begin",
            "component.capture_position",
            "component.revert_position",
        ],
    },
    Laid {
        kind: "vr.arc_kind_measure_note",
        id: "inspect.measure",
        down: &[
            "inspect.section",
            "inspect.interference",
            "component.properties",
            "inspect.center_of_mass",
            "inspect.draft",
            "inspect.thickness",
            "inspect.zebra",
            "inspect.curvature_map",
        ],
        up: &[
            "note.add",
            "sketch.dimension",
            "annotation.frame.add",
            "annotation.datum.add",
            "annotation.plane.add",
            "sketch.brush_3d",
            "annotation.finish",
            "annotation.cancel",
            "assembly.bom",
            "inspect.compare",
        ],
    },
    Laid {
        kind: "vr.arc_kind_insert",
        id: "file.insert_step",
        down: &[
            "file.insert_mesh",
            "pointcloud.insert",
            "file.insert_gerber",
            "sketch.insert_dxf",
            "sketch.insert_svg",
            "sketch.insert_airfoil",
            "canvas.insert",
            "canvas.decal",
        ],
        up: &[
            "component.insert_design",
            "parts.library",
            "parts.fastener",
            "gear.insert",
            "parts.resize",
            "pulley.insert",
            "file.save_mesh",
            "file.send_to_slicer",
        ],
    },
    Laid {
        kind: "vr.arc_kind_settings",
        id: "parameters.change",
        down: &[
            "config.table",
            "config.configure",
            "parameters.graph",
            "document.units",
            "timeline.compute_all",
            "edit.checkpoint",
            "edit.restore_checkpoint",
            "sheet.manage_rules",
        ],
        up: &[
            "appearance.assign",
            "material.assign",
            "view.visual_style",
            "view.grid",
            "view.ground_shadow",
            "plastic.manage_rules",
            "component.activate.parent",
            "component.finish_edit",
            "plastic.assign_rule",
        ],
    },
];

/// The tabs with a layout here, each with it; the others' arcs are made from the ribbon
/// ([`stock_arc`]).
const LAID_ARCS: &[(&str, &[Laid])] = &[
    ("MODEL", MODEL_ARC),
    ("SURFACE", SURFACE_ARC),
    ("SHEET METAL", SHEET_ARC),
    ("WELDMENTS", WELD_ARC),
    ("ASSEMBLE", ASSEMBLE_ARC),
    (crate::workspace::ASSEMBLE_MODE_TAB, ASSEMBLE_MODE_ARC),
    ("INSERT", INSERT_ARC),
    ("INSPECT", INSPECT_ARC),
    ("ANNOTATE", ANNOTATE_ARC),
    ("MANAGE", MANAGE_ARC),
    ("VIEW", VIEW_ARC),
];

/// The layout of `tab` here; `None` for a tab whose arc is made from the ribbon.
fn laid_of(tab: &str) -> Option<&'static [Laid]> {
    LAID_ARCS.iter().find(|(of, _)| *of == tab).map(|(_, laid)| *laid)
}

impl Laid {
    /// Its tools: the row's, those below, those above, nearest the row first.
    fn tools(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.id).chain(self.down.iter().copied()).chain(self.up.iter().copied())
    }
}

/// The key of what tool `id` is for in the arc kept under `tab`: the kind of work of the item it is
/// laid out in ("Face" for Offset Face), wherever it stands in an arranged arc. A preset's arc has
/// the All preset's kinds, then MODEL's and SURFACE's for what All leaves out. `None` for a tool
/// of a tab whose items have no kinds, a context's, a preset's entry.
pub fn arc_kind(tab: &str, id: &str) -> Option<&'static str> {
    let laid: &[&[Laid]] = match tab {
        "MODEL" => &[MODEL_ARC],
        "SURFACE" => &[SURFACE_ARC],
        tab if is_preset_key(tab) => &[ALL_ARC, MODEL_ARC, SURFACE_ARC],
        _ => return None,
    };
    laid.iter().copied().flatten().find(|l| l.tools().any(|t| t == id)).map(|l| l.kind)
}

/// The id of the 3D model of the command `command`'s own: `tool_` and the command's id with an
/// underscore for each dot (`tool_surface_extrude`). Where the set has it, it is shown before the
/// model of the command's 2D icon, which several tools can share.
pub fn own_model(command: &str) -> String {
    format!("tool_{}", command.replace('.', "_"))
}

/// The id of the 3D model of the kind of work whose name has the key `kind` ([`arc_kind`]):
/// `kind_face` for `vr.arc_kind_face`.
pub fn kind_model(kind: &str) -> &str {
    kind.strip_prefix("vr.arc_").unwrap_or(kind)
}

/// The item the own arc of `tab` opens on, while its tool can start, before the first that can: the
/// sketch in MODEL's, with what it stands on to its left and what is made from it to its right.
fn stock_home(tab: &str) -> Option<&'static str> {
    (tab == "MODEL").then_some("sketch.create")
}

/// Every layout here, for the tests: the tab it is of (`#all`: the All preset's), and each item's
/// kind of work and tools.
#[cfg(test)]
pub(crate) fn laid_arcs() -> Vec<(&'static str, Vec<(&'static str, Vec<&'static str>)>)> {
    LAID_ARCS.iter().chain([&(ALL_KEY, ALL_ARC)]).map(|(tab, laid)| (*tab, laid.iter().map(|l| (l.kind, l.tools().collect())).collect())).collect()
}

/// The items of `laid` with a tool among `offers` (in `laid`'s order, at most `max_row`), each with
/// its columns' tools that are too, at most `max_column` a column; a tool stands once, and one of
/// the row in no column. An item whose own tool is not offered now has the first of the others
/// that is in the row, so that its kind of work keeps its place. `placed` takes every tool put.
fn lay(laid: &[Laid], offers: &[&'static str], placed: &mut Vec<&'static str>, max_row: usize, max_column: usize) -> Vec<ArcItem> {
    let offered = |id: &str| offers.iter().copied().find(|o| *o == id);
    let mut items: Vec<(ArcItem, &Laid)> = Vec::new();
    for l in laid {
        if items.len() >= max_row {
            break;
        }
        if let Some(id) = l.tools().filter_map(offered).find(|id| !placed.contains(id)) {
            placed.push(id);
            items.push((ArcItem { id, up: Vec::new(), down: Vec::new() }, l));
        }
    }
    for (item, l) in &mut items {
        for (list, column) in [(l.down, &mut item.down), (l.up, &mut item.up)] {
            for id in list.iter().filter_map(|id| offered(id)) {
                if column.len() < max_column && !placed.contains(&id) {
                    placed.push(id);
                    column.push(id);
                }
            }
        }
    }
    items.into_iter().map(|(item, _)| item).collect()
}

/// A tab's own tool arc as `laid` lays it out: its items the tab offers, its [`guests`] too
/// ([`lay`]); then every tool the tab offers that `laid` does not name (one added upstream) at
/// the end of a column with room, so that nothing the tab has is out of reach: below, else
/// above, a row tool of its own panel; else above, else below, the row tool nearest those. Empty
/// where the tab offers none of them.
fn laid_arc(app: &SolveApp, tab: &str, laid: &[Laid], max_row: usize, max_column: usize) -> Vec<ArcItem> {
    let mut panels: Vec<Vec<&'static str>> = offered(app, tab).into_iter().map(|(_, commands, _)| commands.iter().map(|c| c.id).collect()).collect();
    panels.push(guests(app, tab));
    let offers: Vec<&'static str> = panels.iter().flatten().copied().collect();
    let mut placed: Vec<&'static str> = Vec::new();
    let mut items = lay(laid, &offers, &mut placed, max_row, max_column);
    let put = |items: &mut Vec<ArcItem>, at: usize, own: bool, id: &'static str| {
        let Some(item) = items.get_mut(at) else { return false };
        let columns = if own { [&mut item.down, &mut item.up] } else { [&mut item.up, &mut item.down] };
        for column in columns {
            if column.len() < max_column {
                column.push(id);
                return true;
            }
        }
        false
    };
    for panel in &panels {
        let own: Vec<usize> = items.iter().enumerate().filter(|(_, item)| panel.contains(&item.id)).map(|(i, _)| i).collect();
        let mut others: Vec<usize> = (0..items.len()).filter(|i| !own.contains(i)).collect();
        others.sort_by_key(|i| own.iter().map(|o| o.abs_diff(*i)).min().unwrap_or(*i));
        for id in panel.iter().copied() {
            if placed.contains(&id) {
                continue;
            }
            if own.iter().any(|at| put(&mut items, *at, true, id)) || others.iter().any(|at| put(&mut items, *at, false, id)) {
                placed.push(id);
            }
        }
    }
    items
}

/// The tabs whose tools a preset's arc may hold: the ribbon's tabs shown, without SKETCH (no
/// tool arc opens in a sketch, and its tools start only in one).
fn all_tabs(app: &SolveApp) -> Vec<&'static str> {
    crate::workspace::visible_tabs(app).into_iter().filter(|tab| *tab != "SKETCH").collect()
}

/// The All preset's own arc: the tools of every tab shown in one, as [`ALL_ARC`] lays them out by
/// kind of work. An arc holds at most `max_row` items of `max_column` up and down, fewer places
/// than the tabs have tools: the rarer ones are left to their tab's own arc (its preset), and to
/// the "+"s of the arranged arc.
///
/// The tabs it does not name are those shown only at times, an open mode's (Form, Assemble mode) or
/// a drawing's: an item each at the row's end, in the last item's place where the row is full, with
/// what ends the mode in the row, so that a mode entered is never without a way out.
fn all_arc(app: &SolveApp, max_row: usize, max_column: usize) -> Vec<ArcItem> {
    let tabs = all_tabs(app);
    let offers: Vec<&'static str> = tabs.iter().flat_map(|tab| offered(app, tab)).flat_map(|(_, commands, _)| commands).map(|c| c.id).collect();
    let mut placed: Vec<&'static str> = Vec::new();
    let mut items = lay(ALL_ARC, &offers, &mut placed, max_row, max_column);
    let named = |tab: &str| crate::workspace::TABS.contains(&tab) || crate::workspace::SPECIALTY_TABS.iter().any(|o| o.tab == tab);
    for tab in tabs.into_iter().filter(|tab| !named(tab)) {
        let (ends, others): (Vec<_>, Vec<_>) =
            offered(app, tab).into_iter().partition(|(panel, _, _)| crate::environment::is_finish_panel(tab, panel));
        let mut tools = ends.into_iter().chain(others).flat_map(|(_, commands, _)| commands).map(|c| c.id).filter(|id| !placed.contains(id));
        let Some(id) = tools.next() else { continue };
        let down: Vec<&'static str> = tools.by_ref().take(max_column).collect();
        let up: Vec<&'static str> = tools.take(max_column).collect();
        placed.push(id);
        placed.extend(down.iter().chain(&up).copied());
        if items.len() >= max_row {
            items.pop();
        }
        if items.len() < max_row {
            items.push(ArcItem { id, up, down });
        }
    }
    items
}

/// The item of a tab's tool arc that holds the arc's presets ([`add_presets`]): not a command.
pub const PRESETS: &str = "vr.presets";

/// The presets' entries that are not a tab's or a saved one's: every tab's tools in one arc, and
/// the arc shown now saved as a preset.
pub const PRESET_ALL: &str = "vr.preset.all";
pub const PRESET_SAVE: &str = "vr.preset.save";

/// The key the All preset is kept under (`VrSettings::arc_preset`, and its arranged layout among
/// `VrSettings::tool_arcs`): no tab's name, nor a context's key, starts with "#".
const ALL_KEY: &str = "#all";

/// A preset's entry for each ribbon tab that can have one, with the tab.
const PRESET_TABS: &[(&str, &str)] = &[
    ("vr.preset.tab.model", "MODEL"),
    ("vr.preset.tab.surface", "SURFACE"),
    ("vr.preset.tab.sheet_metal", "SHEET METAL"),
    ("vr.preset.tab.weldments", "WELDMENTS"),
    ("vr.preset.tab.assemble", "ASSEMBLE"),
    ("vr.preset.tab.inspect", "INSPECT"),
    ("vr.preset.tab.insert", "INSERT"),
    ("vr.preset.tab.annotate", "ANNOTATE"),
    ("vr.preset.tab.manage", "MANAGE"),
    ("vr.preset.tab.view", "VIEW"),
];

/// The presets saved in the headset, as many as there can be: each one's entry and the key it is
/// kept under.
const PRESET_USER: &[(&str, &str)] =
    &[("vr.preset.user.1", "#1"), ("vr.preset.user.2", "#2"), ("vr.preset.user.3", "#3"), ("vr.preset.user.4", "#4"), ("vr.preset.user.5", "#5")];

/// Whether `key` (an `ArcLayout::tab`) is a preset's: the All preset's or a saved one's.
fn is_preset_key(key: &str) -> bool {
    key.starts_with('#')
}

/// Whether `id` is one of the presets' entries of the tool arc ([`PRESETS`] itself too), which
/// start no command ([`choose_preset`] takes them).
pub fn is_preset(id: &str) -> bool {
    id == PRESETS || id.starts_with("vr.preset.")
}

/// The key of the preset the tool arc shows (`VrSettings::arc_preset`), where it can be shown
/// now: the All preset; a saved one that is still kept; a tab the ribbon shows. `None`: the arc
/// follows the tools window's tab.
fn preset_key(app: &SolveApp) -> Option<&'static str> {
    let chosen = app.preferences.vr.arc_preset.as_str();
    if chosen == ALL_KEY {
        return Some(ALL_KEY);
    }
    if let Some((_, key)) = PRESET_USER.iter().find(|(_, key)| *key == chosen) {
        return app.preferences.vr.tool_arcs.iter().any(|l| l.tab == *key).then_some(*key);
    }
    let tabs = crate::workspace::visible_tabs(app);
    PRESET_TABS.iter().map(|(_, tab)| *tab).find(|tab| *tab == chosen && tabs.contains(tab))
}

/// The presets saved in the headset: each one's entry and its number (from 1), in their order.
pub fn saved_presets(app: &SolveApp) -> Vec<(&'static str, usize)> {
    PRESET_USER
        .iter()
        .enumerate()
        .filter(|(_, (_, key))| app.preferences.vr.tool_arcs.iter().any(|l| l.tab == *key))
        .map(|(n, (id, _))| (*id, n + 1))
        .collect()
}

/// A saved preset's name: "Preset 3".
fn saved_name(n: usize) -> String {
    solidcraft_ui_text::format("vr.arc_preset_user", &[("n", &n.to_string())])
}

/// The presets' item at the end of the row `items` of the arc kept under `tab` (a tab's or a
/// preset's; a context's arc has none, nor an empty one), with its entries among `entries`. Its
/// own kind of card, not a tool: below it the presets that come with the app, All first, then one
/// for each tab the ribbon shows (at most `max_column`); above it the ones saved in the headset,
/// then Save, which keeps the arc shown now as the next free one, then the tabs that had no room
/// below (with the specialty tabs turned on there are more tabs than a column holds). Taking one
/// ([`choose_preset`]) makes it the arc that opens from then on. The entry standing for what the
/// arc shows now.
pub fn add_presets(app: &SolveApp, tab: &str, items: &mut Vec<ArcItem>, entries: &mut Vec<ToolEntry>, max_column: usize) -> Option<&'static str> {
    if crate::vr_arc_contexts::ArcContext::of_key(tab).is_some() || items.is_empty() {
        return None;
    }
    let tr = |key: &str| solidcraft_ui_text::tr(key).to_string();
    let card = |id: &'static str, icon: Option<&'static str>, label: String| ToolEntry { id, icon, label, enabled: true, why: None, pressed: false };
    let shown = crate::workspace::visible_tabs(app);
    let mut made = vec![card(PRESETS, None, tr("vr.arc_presets")), card(PRESET_ALL, None, tr("vr.arc_preset_all"))];
    let mut down = vec![PRESET_ALL];
    let mut over: Vec<&'static str> = Vec::new();
    for (id, of) in PRESET_TABS.iter().filter(|(_, of)| shown.contains(of)) {
        if down.len() < max_column {
            down.push(*id);
        } else {
            over.push(*id);
        }
        let icon = Some(crate::workspace::tab_icon(of)).filter(|icon| !icon.is_empty());
        made.push(card(id, icon, app.tr_label(&crate::workspace::tab_name(of)).to_string()));
    }
    let mut up: Vec<&'static str> = Vec::new();
    for (id, n) in saved_presets(app) {
        if up.len() + 1 < max_column {
            up.push(id);
            made.push(card(id, None, saved_name(n)));
        }
    }
    // Save, while a place is free; else it says why not.
    let free = saved_presets(app).len() < PRESET_USER.len();
    up.push(PRESET_SAVE);
    made.push(ToolEntry { enabled: free, why: (!free).then(|| tr("vr.arc_preset_full")), ..card(PRESET_SAVE, None, tr("vr.arc_preset_save")) });
    // The tabs with no room below, while there is room above; one with none has no card.
    for id in over {
        if up.len() < max_column {
            up.push(id);
        } else {
            made.retain(|e| e.id != id);
        }
    }
    items.retain(|item| item.id != PRESETS);
    items.push(ArcItem { id: PRESETS, up, down });
    entries.retain(|e| !is_preset(e.id));
    entries.extend(made);
    if tab == ALL_KEY {
        return Some(PRESET_ALL);
    }
    PRESET_USER.iter().chain(PRESET_TABS).find(|(_, key)| *key == tab).map(|(id, _)| *id)
}

/// The presets' entry `id` taken in the tool arc showing the arc kept under `shown`: a preset
/// becomes the arc that opens from now on (`VrSettings::arc_preset`); Save keeps the arc shown
/// now as the next free saved preset ([`save_preset`]) and goes on with it. What to say at the
/// hand; `None` for what is no preset's entry.
pub fn choose_preset(app: &mut SolveApp, id: &str, shown: Option<&str>, max_row: usize, max_column: usize) -> Option<String> {
    let tr = |key: &str| solidcraft_ui_text::tr(key).to_string();
    if id == PRESETS {
        return Some(tr("vr.arc_presets_hint"));
    }
    if id == PRESET_SAVE {
        return Some(match shown.and_then(|shown| save_preset(app, shown, max_row, max_column)) {
            Some(n) => solidcraft_ui_text::format("vr.arc_preset_saved", &[("name", &saved_name(n))]),
            None => tr("vr.arc_preset_full"),
        });
    }
    let (key, name) = if id == PRESET_ALL {
        (ALL_KEY, tr("vr.arc_preset_all"))
    } else if let Some((_, tab)) = PRESET_TABS.iter().find(|(preset, _)| *preset == id) {
        (*tab, app.tr_label(&crate::workspace::tab_name(tab)).to_string())
    } else {
        let (n, (_, key)) = PRESET_USER.iter().enumerate().find(|(_, (preset, _))| *preset == id)?;
        (*key, saved_name(n + 1))
    };
    app.preferences.vr.arc_preset = key.to_string();
    Some(solidcraft_ui_text::format("vr.arc_preset_chosen", &[("name", &name)]))
}

/// The arc kept under `shown` (as arranged in the headset, else its own) saved as the next free
/// preset, which is the arc that opens from now on; arranging that one later changes the preset,
/// not what it was saved from. Its number (from 1); `None` when every place is taken or there is
/// nothing to save.
pub fn save_preset(app: &mut SolveApp, shown: &str, max_row: usize, max_column: usize) -> Option<usize> {
    let kept = |key: &str| app.preferences.vr.tool_arcs.iter().any(|l| l.tab == key);
    let (n, key) = PRESET_USER.iter().enumerate().find(|(_, (_, key))| !kept(key)).map(|(n, (_, key))| (n + 1, *key))?;
    let (items, home) = custom_arc(app, shown, max_row, max_column).unwrap_or_else(|| (stock_arc(app, shown, max_row, max_column), None));
    if items.is_empty() {
        return None;
    }
    let ids = |list: &[&'static str]| list.iter().map(|id| id.to_string()).collect();
    let row =
        items.iter().map(|item| crate::vr_settings::ArcLayoutItem { id: item.id.to_string(), up: ids(&item.up), down: ids(&item.down) }).collect();
    keep_arc_layout(app, key, row, home.map(str::to_string), max_row, max_column, true);
    app.preferences.vr.arc_preset = key.to_string();
    Some(n)
}

/// Whether the preset saved under `key` (an `ArcLayout::tab`) is kept; `None` for what is no
/// saved preset's key.
pub fn preset_kept(app: &SolveApp, key: &str) -> Option<bool> {
    PRESET_USER.iter().any(|(_, k)| *k == key).then(|| app.preferences.vr.tool_arcs.iter().any(|l| l.tab == key))
}

/// The saved preset with entry `id` taken out (its card removed while the arc was arranged): its
/// layout dropped, and the arc follows the tools window's tab again where it was the one shown.
pub fn delete_preset(app: &mut SolveApp, id: &str) {
    let Some((_, key)) = PRESET_USER.iter().find(|(preset, _)| *preset == id) else { return };
    app.preferences.vr.tool_arcs.retain(|l| l.tab != *key);
    if app.preferences.vr.arc_preset == *key {
        app.preferences.vr.arc_preset.clear();
    }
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
/// order, then its [`guests`], or a context's (`vr_arc_contexts::palette`).
fn layout_tools(app: &SolveApp, tab: &str) -> Vec<&'static str> {
    if let Some(context) = crate::vr_arc_contexts::ArcContext::of_key(tab) {
        return crate::vr_arc_contexts::palette(app, context);
    }
    // A preset's arc may hold the tools of every tab shown.
    let tabs = if is_preset_key(tab) { all_tabs(app) } else { vec![tab] };
    let mut tools: Vec<&'static str> = Vec::new();
    let own = tabs.into_iter().flat_map(|tab| offered_ever(app, tab)).flat_map(|(_, commands, _)| commands).map(|c| c.id);
    for id in own.chain(guests(app, tab)) {
        if !tools.contains(&id) {
            tools.push(id);
        }
    }
    tools
}

/// What arranging the tool arc of `tab` in the headset needs ([`ArcEditing`]): the tab's own
/// layout as [`stock_arc`] makes it (the arc opening on its [`stock_home`], else its first tool that
/// can start), every command the tab offers in the ribbon's order, and the entry of each.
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
    let enabled = |id: &str| entries.iter().any(|e| e.id == id && e.enabled);
    let stock_focus = stock_home(tab)
        .filter(|home| enabled(home))
        .and_then(|home| stock.iter().position(|item| item.id == home))
        .or_else(|| stock.iter().position(|item| enabled(item.id)))
        .unwrap_or(0);
    ArcEditing { stock, stock_focus, tools, entries }
}

/// Every tab the tool arc can show, in the ribbon's order (the design's tabs with SKETCH after
/// MODEL, the specialty tabs, then the drawing's), each with every command its arc can show: its
/// row, its columns and the arranging's "+"s offer only what the tab offers ([`offered_ever`]; the
/// [`guests`] of one are there for their own tab), so this is all of it, in the ribbon's order, each
/// command once a tab. A tab offering nothing is left
/// out. What the headset's 3D icons are counted against (docs/vr.md, "The tool arc's icons").
pub fn arc_catalog(app: &SolveApp) -> Vec<(&'static str, Vec<ToolEntry>)> {
    catalog_tabs()
        .into_iter()
        .filter_map(|tab| {
            let entries = entries_of(app, offered_ever(app, tab).into_iter().flat_map(|(_, commands, _)| commands).map(|c| c.id));
            (!entries.is_empty()).then_some((tab, entries))
        })
        .collect()
}

/// The tabs of [`arc_catalog`], in its order.
fn catalog_tabs() -> Vec<&'static str> {
    let ws = |t: &[&'static str]| t.to_vec();
    let mut tabs = ws(crate::workspace::TABS);
    let at = tabs.iter().position(|t| *t == "MODEL").map_or(0, |i| i + 1);
    tabs.insert(at, "SKETCH");
    tabs.extend(crate::workspace::SPECIALTY_TABS.iter().map(|o| o.tab));
    tabs.extend(ws(crate::workspace::DRAWING_TABS));
    tabs
}

/// The commands of [`arc_catalog`] in its order, without working out each one's entry (whether it
/// can start is much of the cost); a command of several tabs is there for each.
pub(crate) fn catalog_ids(app: &SolveApp) -> Vec<&'static str> {
    catalog_tabs().into_iter().flat_map(|tab| offered_ever(app, tab)).flat_map(|(_, commands, _)| commands).map(|c| c.id).collect()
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
    // A preset saved in the headset is its layout: kept whatever it holds.
    let always = always || PRESET_USER.iter().any(|(_, key)| *key == tab);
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
            None => {
                let bases: Vec<&str> = if is_preset_key(tab) { all_tabs(app) } else { vec![picker_base(tab)] };
                let guests = guests(app, tab);
                (guests.contains(&anchor) && guests.contains(&id))
                    || bases
                        .into_iter()
                        .flat_map(|base| offered_ever(app, base))
                        .any(|(_, commands, _)| commands.iter().any(|c| c.id == anchor) && commands.iter().any(|c| c.id == id))
            }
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
/// context's name, then the panels of the tab its palette comes from; last a tab's [`guests`], under
/// the name of the tab they come from), each with the offered tools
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
    if is_preset_key(tab) {
        // A preset's arc holds the tools of every tab: a group a tab, under the tab's name.
        for base in all_tabs(app) {
            let name = app.tr_label(&crate::workspace::tab_name(base)).to_string();
            groups.push((name, offered_ever(app, base).into_iter().flat_map(|(_, commands, _)| commands).map(|c| c.id).collect()));
        }
    } else {
        for (panel, commands, _) in offered_ever(app, picker_base(tab)) {
            let name = app.tr_label(&crate::workspace::word_cased(panel)).to_string();
            groups.push((name, commands.iter().map(|c| c.id).collect()));
        }
        // The tools of another tab among them, under that tab's name.
        groups.push((app.tr_label(&crate::workspace::tab_name(GUESTS_TAB)).to_string(), guests(app, tab)));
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
/// (Preferences › XR › VR › Tool arc › Reset tool arc layouts), the All preset's too; the
/// contexts' are kept (`vr_arc_contexts::reset_layouts`), and the presets saved in the headset
/// (taken out there, while the arc is arranged).
pub fn reset_arc_layouts(app: &mut SolveApp) {
    app.preferences
        .vr
        .tool_arcs
        .retain(|l| crate::vr_arc_contexts::ArcContext::of_key(&l.tab).is_some() || PRESET_USER.iter().any(|(_, key)| *key == l.tab));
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
                // The tab chosen here is the newer choice: the tool arc follows it again.
                app.preferences.vr.arc_preset.clear();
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
    // The plugins' commands, where the desktop's ribbon has them: on the Model tab, a group each.
    let mut open = None;
    if tab == "MODEL" {
        for group in crate::plugin_menu::vr::groups(app) {
            ui.label(egui::RichText::new(&group.heading).size(t.font_small).color(t.form_dim));
            ui.horizontal_wrapped(|ui| {
                for button in group.buttons {
                    let pressed = crate::plugin_menu::vr::is_open(app, &tools.plugins, &button);
                    let response = tool_button(ui, &button.icon, &button.label, true, pressed);
                    crate::scenario::publish_target(&format!("vr_plugin_tool:{}:{}", button.plugin, button.entry), response.rect);
                    if response.clicked() {
                        open = Some(button);
                    }
                }
            });
            ui.add_space(t.space_4);
        }
    }
    // After the drawing: a tool starts as its ribbon button starts it, with no button of the
    // window's to drop a menu from.
    if let Some(id) = start {
        app.start_at(id, None);
    }
    if let Some(button) = open {
        crate::plugin_menu::vr::open(app, &mut tools.plugins, &button);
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
