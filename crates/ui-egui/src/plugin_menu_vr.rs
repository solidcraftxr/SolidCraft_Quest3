//! Plugin commands in the headset (docs/vr.md): the tools window (`vr_tools`) offers each
//! installed plugin's commands on the Model tab, under its ribbon group's name, as the desktop's
//! ribbon has them; a button opens the command's dialog, which the window shows as a card.
//!
//! Nothing here is a second copy of the dialog. The card is the desktop's entry dialog
//! ([`super::EntryDialog`], opened by [`super::open_entry`]): its rows are drawn by the dialog's
//! own [`super::body`], its Run is [`super::run_dialog`] (one `plugin.run` on the control queue's
//! worker, one undo step) and its replies are taken by [`super::poll`]. The headset's window
//! (`SolveApp::chrome_hidden`) draws none of the desktop's plugin windows, so the card takes the
//! replies itself while the tools window is shown.
//!
//! Only commands are offered: an importer or an exporter needs a file picker, which the headset
//! does not have. A dialog opened here starts with Preview off: a plugin's preview runs the whole
//! command again on every change, which the headset's processor is too slow for.

use crate::SolveApp;
use crate::ui_kit;

/// How long the card says a command is done after its dialog closed (ms).
const NEWS_MS: f64 = 4000.0;

/// One plugin command the tools window offers: the listed plugin and entry
/// (`plugin_menu.listed`), its title and its icon.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Button {
    pub(crate) plugin: usize,
    pub(crate) entry: usize,
    pub(crate) label: String,
    pub(crate) icon: String,
}

/// The buttons under one heading: a plugin's ribbon group, or the plugin's other commands.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Group {
    pub(crate) heading: String,
    pub(crate) buttons: Vec<Button>,
}

/// What the card keeps between frames.
#[derive(Debug, Default)]
pub(crate) struct Card {
    /// The dialog a button of the window opened last: the card shows it while it is open.
    chosen: Option<u64>,
    /// The dialog whose Run the card pressed last, and its title: once it is gone, it is done.
    ran: Option<(u64, String)>,
    /// What the card says after a run closed its dialog, and when (ms).
    news: Option<(String, f64)>,
}

/// The installed plugins' commands, turned on in Preferences › Plugins, each plugin's ribbon
/// groups first, then its other commands under its own name. The plugins folder is read on a
/// worker (`plugin_slots`), so the list fills in a frame or two after the window opens.
pub(crate) fn groups(app: &mut SolveApp) -> Vec<Group> {
    crate::plugin_slots::refresh(app);
    let mut groups = Vec::new();
    for (p, plugin) in app.plugin_menu.listed.iter().enumerate().filter(|(_, plugin)| super::shown(app, plugin)) {
        let button = |e: usize| {
            let entry = plugin.entries.get(e).filter(|entry| entry.kind == solidcraft_engine::plugin::EntryKind::Command)?;
            Some(Button { plugin: p, entry: e, label: super::command_title(plugin, entry), icon: super::command_icon(plugin, entry).to_owned() })
        };
        for group in &plugin.ribbon_groups {
            let buttons: Vec<Button> =
                group.entries.iter().filter_map(|name| plugin.entries.iter().position(|entry| entry.name == *name)).filter_map(button).collect();
            if !buttons.is_empty() {
                groups.push(Group { heading: group.label.trim().to_owned(), buttons });
            }
        }
        let grouped = |name: &str| plugin.ribbon_groups.iter().any(|group| group.entries.iter().any(|entry| entry == name));
        let rest: Vec<Button> = plugin
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| !grouped(&entry.name) && super::listed_in_menus(plugin, entry))
            .filter_map(|(e, _)| button(e))
            .collect();
        if !rest.is_empty() {
            groups.push(Group { heading: plugin.name.clone(), buttons: rest });
        }
    }
    groups
}

/// Whether `button`'s dialog is the one the card shows: its button is drawn pressed.
pub(crate) fn is_open(app: &SolveApp, card: &Card, button: &Button) -> bool {
    let Some(plugin) = app.plugin_menu.listed.get(button.plugin) else { return false };
    let Some(entry) = plugin.entries.get(button.entry) else { return false };
    shown_dialog(app, card).and_then(|id| app.plugin_menu.dialogs.iter().find(|d| d.id == id)).is_some_and(|d| d.plugin.id == plugin.id && d.entry == entry.name)
}

/// Open `button`'s dialog on the design shown, as its ribbon button does ([`super::open_entry`]):
/// one already open there keeps its values. The card shows it from the next frame.
pub(crate) fn open(app: &mut SolveApp, card: &mut Card, button: &Button) {
    let Some(plugin) = app.plugin_menu.listed.get(button.plugin).map(|p| p.id.clone()) else { return };
    let Some(entry) = app.plugin_menu.listed.get(button.plugin).and_then(|p| p.entries.get(button.entry)).map(|e| e.name.clone()) else { return };
    let next = app.plugin_menu.next_dialog;
    super::open_entry(app, button.plugin, button.entry);
    let session = app.session.uid;
    let Some(dialog) = app.plugin_menu.dialogs.iter_mut().find(|d| d.plugin.id == plugin && d.entry == entry && d.session == session) else { return };
    if dialog.id >= next {
        dialog.preview = false;
    }
    card.chosen = Some(dialog.id);
    card.news = None;
}

/// The dialog the card shows: the one a button opened, while it is open on the design shown,
/// else the newest open there.
fn shown_dialog(app: &SolveApp, card: &Card) -> Option<u64> {
    let session = app.session.uid;
    let open = |id: u64| app.plugin_menu.dialogs.iter().any(|d| d.id == id && d.session == session);
    card.chosen.filter(|id| open(*id)).or_else(|| app.plugin_menu.dialogs.iter().rev().find(|d| d.session == session).map(|d| d.id))
}

/// The card of the dialog shown ([`shown_dialog`]) drawn by `frame` (the window's card, given its
/// title's icon and words and what goes in it), or, with none open, what the last run that closed
/// one says for a few seconds. Takes the finished runs' replies first ([`super::poll`]).
pub(crate) fn show(
    app: &mut SolveApp,
    ui: &mut egui::Ui,
    card: &mut Card,
    frame: impl FnOnce(&mut egui::Ui, &str, &str, &mut dyn FnMut(&mut egui::Ui)),
) {
    super::poll(app);
    super::sync_picks(app);
    super::poll_hooks(app, ui.ctx());
    let now = crate::now_ms();
    if let Some((ran, label)) = card.ran.clone()
        && !app.plugin_menu.dialogs.iter().any(|d| d.id == ran)
    {
        card.ran = None;
        card.news = Some((tr!("ui.plugin_dialog_done", entry = &label), now));
    }
    let Some(id) = shown_dialog(app, card) else {
        if let Some((words, at)) = &card.news
            && now - at < NEWS_MS
        {
            ui_kit::status_line(ui, words, ui_kit::StatusTone::Dim);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
        return;
    };
    let Some(at) = app.plugin_menu.dialogs.iter().position(|d| d.id == id) else { return };
    let mut dialog = app.plugin_menu.dialogs.remove(at);
    if let Some(guard) = &dialog.form_guard {
        let changed = guard.document_id != app.session.document_id || guard.revision != app.session.design_revision();
        dialog.changed |= changed;
        if changed {
            dialog.revalidated = false;
        }
    }
    if let Some(fields) = &mut dialog.fields {
        super::refresh_conditions(fields);
    }
    let ready = dialog.ready(app);
    let running = dialog.running.is_some() || dialog.file_job.is_some();
    if running || dialog.hook.as_ref().is_some_and(|h| h.pending.is_some()) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
    let run_key = if dialog.form_guard.is_some() { "ui.plugin_edit_apply" } else { "ui.plugin_dialog_run" };
    let run_words = app.tr_by_id(run_key).to_owned();
    let close_words = (if dialog.read { tr!(app, "ui.close") } else { tr!(app, "ui.cancel") }).to_owned();
    // This dialog's picker, when the view picks into its fields: drawn here, then put back.
    let mut picker = if super::picking(app) == Some(dialog.id) { app.dialog.take() } else { None };
    let mut claim = None;
    let (mut run, mut close) = (false, false);
    let (icon, title) = (dialog.icon.clone(), dialog.label.clone());
    frame(ui, &icon, &title, &mut |ui| {
        // A directory field's Browse opens the desktop's folder picker, which the headset has not.
        let _ = super::body(app, ui, &mut dialog, ready.as_ref().err(), &mut picker, &mut claim);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let response = ui.add_enabled(ready.is_ok() && !running, egui::Button::new(run_words.as_str()).min_size(egui::vec2(96.0, 32.0)));
            crate::scenario::publish_target("vr_tools:plugin_run", response.rect);
            run = response.clicked();
            let response = ui.add(egui::Button::new(close_words.as_str()).min_size(egui::vec2(96.0, 32.0)));
            crate::scenario::publish_target("vr_tools:plugin_cancel", response.rect);
            close = response.clicked();
        });
    });
    if let Some(mut picker) = picker {
        super::take_picks(&mut dialog, &picker, &app.session.doc.clone());
        if dialog.picker_fields != dialog.selection_keys() {
            let active = dialog.picker_fields.get(picker.active).cloned();
            let listed = picker.listed.and_then(|i| dialog.picker_fields.get(i)).cloned();
            picker.inputs = dialog.selection_inputs();
            picker.active = active.and_then(|key| dialog.picker_fields.iter().position(|k| k == &key)).unwrap_or(usize::MAX);
            picker.listed = listed.and_then(|key| dialog.picker_fields.iter().position(|k| k == &key));
            picker.list_hover = None;
        }
        app.dialog = Some(picker);
    }
    if close {
        // A run still computing is stopped: nothing of it is applied.
        if let Some(running) = &dialog.running {
            running.ticket.stop();
            app.plugin_menu.folder_consents.remove(&running.serial);
        }
        card.chosen = None;
        return;
    }
    app.plugin_menu.dialogs.insert(at, dialog);
    if let Some((field, listed)) = claim
        && !super::start_picking_listed(app, id, field, listed)
    {
        app.set_status(tr!(app, "ui.plugin_dialog_finish_tool").to_owned(), true);
    }
    if run {
        match super::run_dialog(app, id) {
            Ok(()) => card.ran = Some((id, title)),
            Err(error) => {
                if let Some(dialog) = app.plugin_menu.dialogs.iter_mut().find(|d| d.id == id) {
                    dialog.error = Some(error);
                }
            }
        }
    }
}
