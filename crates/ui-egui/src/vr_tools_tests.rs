//! The headset's tools window (`vr_tools`): drawn into a context of its own, a tool's button
//! starts its tool as the ribbon's does, and its dialog's Cancel and OK are the view's corner
//! ones, which the window's next frame takes.

use crate::scenario::Harness;
use crate::vr_tools::Tools;
use serde_json::json;

/// One pass of the headset's tools in `ctx`, 300 × 900 points, given `events`.
fn pass(h: &mut Harness, ctx: &egui::Context, tools: &mut Tools, events: Vec<egui::Event>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 900.0))),
        events,
        focused: true,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| crate::vr_tools::show(&mut h.app, ui, tools));
    // No renderer here: its pictures are let go unapplied.
    out.textures_delta.clear();
}

/// Where the headset's tools drew `handle` (the latest published wins: its own pass).
fn at(handle: &str) -> egui::Pos2 {
    solidcraft_ui_registry::handle_at(handle).unwrap_or_else(|| panic!("no {handle} in the headset's tools"))
}

/// The ray moved onto `handle`, Select pressed and let go there.
fn click(h: &mut Harness, ctx: &egui::Context, tools: &mut Tools, handle: &str) {
    pass(h, ctx, tools, Vec::new());
    let pos = at(handle);
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    pass(h, ctx, tools, vec![egui::Event::PointerMoved(pos)]);
    pass(h, ctx, tools, vec![button(true)]);
    pass(h, ctx, tools, vec![button(false)]);
    pass(h, ctx, tools, Vec::new());
}

/// A design with one box, the window drawn.
fn one_box() -> Harness {
    let mut h = Harness::new();
    h.app.run("solid.box", json!({"length":20,"width":10,"height":5,"operation":"new_body","body_name":"Block"})).unwrap();
    h.settle();
    h
}

/// Fillet started from the headset opens its dialog there; its Cancel there is the view's corner
/// Cancel, and the window's next frame closes the dialog.
#[test]
fn a_tool_started_in_the_headset_is_cancelled_by_the_windows_frame() {
    let mut h = one_box();
    let ctx = egui::Context::default();
    let mut tools = Tools::default();
    assert!(!crate::vr_tools::dialog_open(&h.app), "no dialog yet");
    click(&mut h, &ctx, &mut tools, "vr_tool:solid.fillet");
    assert!(crate::vr_tools::dialog_open(&h.app), "the button started Fillet");
    let heading = crate::dialogs::detached(&h.app).unwrap();
    assert_eq!(heading.ok, Some("OK"), "{heading:?}");
    assert!(heading.close.is_some(), "{heading:?}");
    // The window's own frame draws the dialog's card.
    h.frames(2);
    click(&mut h, &ctx, &mut tools, "vr_tools:cancel");
    assert_eq!(h.app.viewport.corner, Some(crate::ui_kit::Action::Cancel), "Cancel is the view's corner one");
    h.frames(2);
    assert!(!crate::vr_tools::dialog_open(&h.app), "the window's frame took the corner's Cancel");
    assert!(h.app.viewport.corner.is_none());
}

/// A design with one finished sketch of a rectangle and Extrude's dialog open on its profile.
fn extrude_open() -> Harness {
    let mut h = Harness::new();
    h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
    h.app.run("sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [40, 20]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    h.settle();
    h.app.start("solid.extrude");
    h.frames(2);
    assert!(h.app.dialog.as_ref().is_some_and(|d| d.inputs.first().is_some_and(|i| !i.items.is_empty())), "the profile is picked");
    h
}

/// The window's frames until the OK the headset asked for is answered: how it went.
fn answered(h: &mut Harness) -> crate::vr_tools::Confirmed {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        h.frames(1);
        match crate::vr_tools::confirmed(&h.app) {
            crate::vr_tools::Confirmed::Waiting => assert!(std::time::Instant::now() < deadline, "OK did not finish"),
            other => return other,
        }
    }
}

/// The headset's Confirm on an open Extrude runs the dialog's own OK (Dialog OK, as Enter): the
/// feature is made in one undo step and the dialog closes. Until the window's frame has taken
/// it, it waits.
#[test]
fn confirm_runs_the_dialogs_own_ok_and_makes_the_feature() {
    use crate::vr_tools::Confirmed;
    let mut h = extrude_open();
    let (features, undo) = (h.app.session.doc.features.len(), h.app.session.undo.len());
    assert!(crate::vr_tools::confirmable(&h.app), "Extrude has an OK");
    assert_eq!(crate::vr_tools::confirmed(&h.app), Confirmed::Kept, "nothing asked yet: open, with nothing to say");
    assert!(crate::vr_tools::confirm(&mut h.app));
    assert_eq!(crate::vr_tools::confirmed(&h.app), Confirmed::Waiting, "asked: the window's next frame takes it");
    assert_eq!(h.app.session.doc.features.len(), features, "nothing made before the dialog runs it");
    assert_eq!(answered(&mut h), Confirmed::Closed);
    assert!(!crate::vr_tools::dialog_open(&h.app), "the tool closed");
    assert_eq!(h.app.session.doc.features.len(), features + 1, "Extrude is made");
    assert_eq!(h.app.session.undo.len(), undo + 1, "in one undo step");
    assert_eq!(h.app.session.world_state().unwrap().bodies.len(), 1);
    // With the tool closed there is nothing to confirm: the press is free (the tool arc's).
    assert!(!crate::vr_tools::confirmable(&h.app) && !crate::vr_tools::confirm(&mut h.app));
    h.frames(2);
    assert_eq!(h.app.session.doc.features.len(), features + 1, "and nothing more is made");
}

/// The headset's Back on an open Extrude is the dialog's Cancel (the view's corner one, as the
/// tools window's button): the dialog closes and the design is as it was, with nothing to undo
/// more than before.
#[test]
fn back_cancels_the_dialog_and_leaves_the_design_unchanged() {
    let mut h = extrude_open();
    let (features, undo) = (h.app.session.doc.features.len(), h.app.session.undo.len());
    assert!(crate::vr_tools::cancel(&mut h.app));
    assert_eq!(h.app.viewport.corner, Some(crate::ui_kit::Action::Cancel), "the view's corner Cancel");
    h.frames(2);
    assert!(!crate::vr_tools::dialog_open(&h.app), "the window's frame closed the dialog");
    assert_eq!((h.app.session.doc.features.len(), h.app.session.undo.len()), (features, undo), "the design is unchanged");
    assert!(h.app.session.world_state().unwrap().bodies.is_empty(), "no body made");
    assert!(!crate::vr_tools::cancel(&mut h.app), "no dialog: nothing to cancel");
    assert!(h.app.viewport.corner.is_none());
}

/// An OK the inputs cannot make is refused by the dialog itself, as Enter's is on the desktop:
/// Fillet with no edge picked stays open and says why, in the words its card shows, and nothing
/// is made. Confirmed again, it is refused again.
#[test]
fn a_confirm_the_dialog_refuses_keeps_it_open_with_its_error() {
    use crate::vr_tools::Confirmed;
    let mut h = one_box();
    h.app.start("solid.fillet");
    h.frames(2);
    let (features, undo) = (h.app.session.doc.features.len(), h.app.session.undo.len());
    assert!(crate::vr_tools::confirmable(&h.app));
    for attempt in 0..2 {
        assert!(crate::vr_tools::confirm(&mut h.app));
        let Confirmed::Refused(why) = answered(&mut h) else { panic!("attempt {attempt}: not refused: {:?}", crate::vr_tools::confirmed(&h.app)) };
        assert!(!why.is_empty());
        assert!(crate::vr_tools::dialog_open(&h.app), "attempt {attempt}: the dialog stays");
        assert!(h.app.dialog.as_ref().is_some_and(|d| d.error.is_some()), "attempt {attempt}: with its error");
        assert_eq!((h.app.session.doc.features.len(), h.app.session.undo.len()), (features, undo), "attempt {attempt}: nothing made");
    }
}

/// What has no OK is not confirmed: a new sketch's plane question (a pick answers it), a
/// sketch's drawing tool, an open sketch with no tool, an empty hand. Back stops the drawing
/// tool as Done and Esc do (a line's chain first, then the tool) and closes the plane question,
/// which the tools window draws no Cancel for.
#[test]
fn only_a_dialog_with_an_ok_is_confirmed_and_back_stops_a_drawing_tool() {
    let mut h = one_box();
    assert!(!crate::vr_tools::confirmable(&h.app) && !crate::vr_tools::confirm(&mut h.app), "nothing open");
    assert!(!crate::vr_tools::tool_running(&h.app) && !crate::vr_tools::stop_tool(&mut h.app));
    // New Sketch asks for its plane: no OK, and Back closes it.
    h.app.start("sketch.create");
    h.frames(2);
    assert!(crate::vr_tools::dialog_open(&h.app), "the plane question is open");
    assert!(!crate::vr_tools::confirmable(&h.app) && !crate::vr_tools::confirm(&mut h.app), "a pick answers it, not OK");
    assert!(h.app.dialog.as_ref().is_some_and(|d| !d.confirm) && h.app.viewport.corner.is_none(), "nothing was asked of it");
    assert!(crate::vr_tools::cancel(&mut h.app));
    h.frames(2);
    assert!(!crate::vr_tools::dialog_open(&h.app), "Back closed the plane question");
    // A sketch open, with and without a drawing tool: no OK either.
    h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
    h.settle();
    assert!(!crate::vr_tools::confirmable(&h.app), "an open sketch has no OK");
    h.app.start("sketch.line");
    h.frames(2);
    assert!(crate::vr_tools::tool_running(&h.app), "the Line tool runs");
    assert!(!crate::vr_tools::confirmable(&h.app) && !crate::vr_tools::confirm(&mut h.app), "a drawing tool has no OK");
    assert!(!crate::vr_tools::cancel(&mut h.app), "nor a dialog to cancel");
    let undo = h.app.session.undo.len();
    assert!(crate::vr_tools::stop_tool(&mut h.app));
    assert!(!crate::vr_tools::tool_running(&h.app), "Back stopped it, as Esc does");
    assert_eq!(h.app.session.undo.len(), undo, "stopping a tool undoes nothing");
    assert!(crate::sketch_view::active_sketch(&h.app).is_some(), "the sketch stays open");
}

/// The open Fillet dialog's radius, as its field holds it.
fn fillet_radius(h: &Harness) -> String {
    match h.app.dialog.as_ref().map(|d| &d.kind) {
        Some(crate::dialogs::Kind::Fillet { radius, .. }) => radius.clone(),
        other => panic!("no Fillet dialog: {other:?}"),
    }
}

/// Holding Select on a dialog's number in the headset and moving the hand changes it through the
/// field's own path (`ui_kit::hand_scrub`): the tools window offers the dialog's number fields (a
/// plain number with its unit), a drive writes the value into the dialog's own field as typing
/// does, which the window's frame previews, letting go commits it as Enter does (the dialog stays
/// open for OK), and a formula is never rewritten.
#[test]
fn a_hand_changes_a_dialogs_number_as_typing_does() {
    use crate::ui_kit::hand_scrub::{self, ScrubDrive, ScrubKind};
    let mut h = one_box();
    let ctx = egui::Context::default();
    let mut tools = Tools::default();
    click(&mut h, &ctx, &mut tools, "vr_tool:solid.fillet");
    h.frames(2);
    hand_scrub::offer(&ctx, true);
    pass(&mut h, &ctx, &mut tools, Vec::new());
    let fields = hand_scrub::fields(&ctx);
    let radius = fields.iter().find(|f| f.label == "Radius").cloned().unwrap_or_else(|| panic!("no Radius field in {fields:?}"));
    let ScrubKind::Literal(typed) = &radius.kind else { panic!("{radius:?}") };
    assert_eq!(h.app.session.doc.eval(&fillet_radius(&h), solidcraft_engine::doc::expr::Kind::Length).ok(), Some(typed.number), "{typed:?}");
    let drive =
        |value: f64, commit: bool| Some(ScrubDrive { id: radius.id, value: Some(value), precision: 0.1, caption: "3.0 mm · 1 mm".into(), commit });
    hand_scrub::drive(&ctx, drive(3.0, false));
    pass(&mut h, &ctx, &mut tools, Vec::new());
    assert_eq!(fillet_radius(&h), format!("3.0{}", typed.unit), "written as typed, in its unit");
    h.frames(2);
    assert!(crate::vr_tools::dialog_open(&h.app), "previewed by the window's frame");
    hand_scrub::drive(&ctx, drive(3.0, true));
    pass(&mut h, &ctx, &mut tools, Vec::new());
    hand_scrub::drive(&ctx, None);
    h.frames(2);
    assert_eq!(fillet_radius(&h), format!("3.0{}", typed.unit));
    assert!(crate::vr_tools::dialog_open(&h.app), "committed as Enter commits: the dialog waits for OK");
    // A formula is offered as one and never rewritten.
    if let Some(crate::dialogs::Kind::Fillet { radius, .. }) = h.app.dialog.as_mut().map(|d| &mut d.kind) {
        *radius = "1 mm + 1 mm".into();
    }
    pass(&mut h, &ctx, &mut tools, Vec::new());
    let formula = hand_scrub::fields(&ctx).into_iter().find(|f| f.label == "Radius").map(|f| f.kind);
    assert_eq!(formula, Some(ScrubKind::Formula));
    hand_scrub::drive(&ctx, drive(9.0, true));
    pass(&mut h, &ctx, &mut tools, Vec::new());
    hand_scrub::drive(&ctx, None);
    assert_eq!(fillet_radius(&h), "1 mm + 1 mm");
}

/// The headset's tools show the ribbon's tab, and keep a tab chosen in the headset until the
/// ribbon's changes.
#[test]
fn the_tools_follow_the_ribbons_tab_until_another_is_chosen_in_the_headset() {
    let mut h = one_box();
    let ctx = egui::Context::default();
    let mut tools = Tools::default();
    let tabs = crate::workspace::visible_tabs(&h.app);
    let ribbon = h.app.ui.tab.clone();
    pass(&mut h, &ctx, &mut tools, Vec::new());
    assert_eq!(tools_tab(&mut h, &mut tools, &tabs), tabs.iter().copied().find(|t| *t == ribbon));
    // Chosen in the headset: kept while the ribbon stays where it was.
    let other = tabs.iter().copied().find(|t| *t != ribbon).unwrap();
    tools_choose(&mut tools, other);
    assert_eq!(tools_tab(&mut h, &mut tools, &tabs), Some(other));
    // The ribbon moves on: the headset follows it.
    let third = tabs.iter().copied().find(|t| *t != ribbon && *t != other).unwrap();
    h.app.ui.tab = third.to_string();
    assert_eq!(tools_tab(&mut h, &mut tools, &tabs), Some(third));
}

/// Every command of the tool arc's row and columns, each once.
fn arc_ids(arc: &crate::vr_tools::ArcTools) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = Vec::new();
    for item in &arc.items {
        for id in std::iter::once(item.id).chain(item.up.iter().copied()).chain(item.down.iter().copied()) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
}

/// The tool arc offers what the tools window shows, from the same filter: every command in its
/// row and its columns has a button there (on the model's tab and in a sketch), but for the tools
/// MODEL's arc has from another tab, which have theirs on their own; its row stays
/// within the size asked for with every panel of the tab in it, its columns too, and each command
/// has its entry. A row of no room holds nothing.
#[test]
fn the_arc_offers_only_what_the_tools_window_shows() {
    let mut h = one_box();
    for sketch in [false, true] {
        if sketch {
            h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
            h.settle();
        }
        let ctx = egui::Context::default();
        let mut tools = Tools::default();
        pass(&mut h, &ctx, &mut tools, Vec::new());
        let arc = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
        assert_eq!(arc.tab, Some(if sketch { "SKETCH" } else { "MODEL" }), "the ribbon's tab");
        assert!(!arc.items.is_empty() && arc.items.len() <= 12, "{sketch}: {} items", arc.items.len());
        assert!(arc.items.iter().all(|item| item.up.len() <= 8 && item.down.len() <= 8), "columns within their size");
        let ids = arc_ids(&arc);
        let guests = crate::vr_tools::guests(&h.app, arc.tab.unwrap());
        assert_eq!(guests.is_empty(), sketch, "{guests:?}");
        assert!(guests.iter().all(|id| ids.contains(id)), "{guests:?}");
        for id in &ids {
            let there = solidcraft_ui_registry::handle_at(&format!("vr_tool:{id}")).is_some();
            assert!(there != guests.contains(id), "{id} is in the arc: in the tools window {there}");
            assert_eq!(arc.entries.iter().filter(|e| e.id == *id).count(), 1, "{id} has one entry");
        }
        assert_eq!(arc.entries.len(), ids.len(), "an entry for each command and no more");
        assert!(arc.focus < arc.items.len());
        // Every panel the tools window shows is reached from the row.
        let rows: Vec<&str> = arc.items.iter().map(|item| item.id).collect();
        if sketch {
            assert!(rows.contains(&"sketch.line") && rows.contains(&"sketch.finish"), "{rows:?}");
        } else {
            assert!(rows.contains(&"sketch.create") && rows.contains(&"solid.fillet") && rows.contains(&"construct.plane"), "{rows:?}");
        }
        // The patterns are a lift away from Move, as the tab's arc is laid out.
        let pattern = arc.items.iter().find(|item| item.id == "solid.move").map(|item| item.up.clone());
        if !sketch {
            assert!(pattern.is_some_and(|up| up.contains(&"solid.pattern.rectangular")), "{:?}", arc.items);
        }
    }
    let none = crate::vr_tools::arc_tools(&h.app, None, 0, 8, None);
    assert!(none.items.is_empty() && none.entries.is_empty() && none.focus == 0, "a row of no room holds nothing");
}

/// An arc entry starts its command as the tools window's button does (`SolveApp::start`): Fillet
/// opens its dialog; the arc opened again then opens on it, as it shows pressed.
#[test]
fn an_arc_entry_starts_its_tool_as_the_windows_button_does() {
    let mut h = one_box();
    let arc = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
    let fillet = arc.entries.iter().find(|e| e.id == "solid.fillet").expect("Fillet is in the arc");
    assert!(fillet.enabled && fillet.why.is_none() && !fillet.pressed, "{fillet:?}");
    assert_eq!(fillet.icon, solidcraft_engine::find_command("solid.fillet").map(|c| c.icon).filter(|i| !i.is_empty()));
    assert!(!crate::vr_tools::dialog_open(&h.app));
    h.app.start(fillet.id);
    h.settle();
    assert!(crate::vr_tools::dialog_open(&h.app), "the entry started Fillet");
    let again = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
    assert!(again.entries.iter().any(|e| e.id == "solid.fillet" && e.pressed), "Fillet shows pressed");
    assert_eq!(again.items[again.focus].id, "solid.fillet", "the arc opens on what is open");
    // Nothing open: on the last pick, wherever it is (here a column's).
    let mut h = one_box();
    let arc = crate::vr_tools::arc_tools(&h.app, None, 12, 8, Some("solid.pattern.rectangular"));
    assert_eq!(arc.items[arc.focus].id, "solid.move", "{:?}", arc.items);
    h.app.ui.tab = "NOT A TAB".into();
    assert_eq!(crate::vr_tools::arc_tools(&h.app, None, 12, 8, None).tab, crate::workspace::visible_tabs(&h.app).first().copied(), "the first tab");
}

/// The arc shows the tab chosen in the headset's tools window (the ribbon, on a hidden window or
/// under the headset, is out of sight), until the ribbon's own tab changes, as the window does.
#[test]
fn the_arc_shows_the_tab_chosen_in_the_tools_window() {
    let mut h = one_box();
    let ctx = egui::Context::default();
    let mut tools = Tools::default();
    pass(&mut h, &ctx, &mut tools, Vec::new());
    let tabs = crate::workspace::visible_tabs(&h.app);
    let other = tabs.iter().copied().find(|t| *t != h.app.ui.tab).expect("a second tab");
    assert_eq!(tools_tab(&mut h, &mut tools, &tabs), Some("MODEL"));
    crate::vr_tools::choose(&mut tools, other);
    let arc = crate::vr_tools::arc_tools(&h.app, Some(&mut tools), 12, 8, None);
    assert_eq!(arc.tab, Some(other), "the window's tab");
    assert_eq!(crate::vr_tools::arc_tools(&h.app, None, 12, 8, None).tab, Some("MODEL"), "with no window, the ribbon's");
    // The ribbon's tab changing (a sketch opened) is followed by both.
    h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
    h.settle();
    assert_eq!(crate::vr_tools::arc_tools(&h.app, Some(&mut tools), 12, 8, None).tab, Some("SKETCH"));
    let tabs = crate::workspace::visible_tabs(&h.app);
    assert_eq!(tools_tab(&mut h, &mut tools, &tabs), Some("SKETCH"), "the window agrees");
}

/// In a sketch, each of the ribbon's drawing families is one item of the arc, the variant last
/// used, with the family's other variants above it; no other variant is a row item.
#[test]
fn a_sketch_family_is_one_arc_item_with_its_variants_above() {
    let mut h = one_box();
    h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
    h.settle();
    let rows = |arc: &crate::vr_tools::ArcTools| arc.items.iter().map(|item| item.id).collect::<Vec<_>>();
    let arc = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
    let rectangle = arc.items.iter().find(|item| item.id == "sketch.rectangle.two_point").expect("the rectangle");
    assert!(rectangle.up.contains(&"sketch.rectangle.center") && !rectangle.up.contains(&"sketch.rectangle.two_point"), "{rectangle:?}");
    let family = crate::sketch_families::family("sketch.rectangle.two_point").unwrap();
    assert_eq!(rows(&arc).iter().filter(|id| family.commands.contains(id)).count(), 1, "{:?}", rows(&arc));
    for f in crate::sketch_families::FAMILIES {
        assert!(rows(&arc).iter().filter(|id| f.commands.contains(id)).count() <= 1, "{}: {:?}", f.label, rows(&arc));
    }
    // The variant last used is the item.
    h.app.start("sketch.rectangle.center");
    h.settle();
    h.app.tool = None;
    let arc = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
    let rectangle = arc.items.iter().find(|item| family.commands.contains(&item.id)).expect("the rectangle");
    assert_eq!(rectangle.id, "sketch.rectangle.center");
    assert!(rectangle.up.contains(&"sketch.rectangle.two_point"), "{rectangle:?}");
}

/// A tool of the arc that cannot start says why, in words for the status line.
#[test]
fn a_disabled_tool_says_why() {
    let h = Harness::new();
    let arc = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
    assert!(arc.entries.iter().any(|e| !e.enabled), "an empty design has tools that cannot start");
    for e in &arc.entries {
        assert_eq!(e.why.is_some(), !e.enabled, "{e:?}");
        assert!(e.why.as_ref().is_none_or(|why| !why.is_empty()), "{e:?}");
        assert!(!e.label.is_empty(), "{e:?}");
    }
}

/// A design offered for recovery, as the launch's scan lists it.
fn offered_entry(id: &str, name: &str) -> solidcraft_engine::recovery::Entry {
    solidcraft_engine::recovery::Entry { id: id.into(), path: None, name: name.into(), saved_at: 0, features: 3 }
}

/// The headset's tools drawn afresh: handles drawn before are forgotten first.
fn fresh_pass(h: &mut Harness, ctx: &egui::Context, tools: &mut Tools) {
    crate::scenario::clear_handles();
    pass(h, ctx, tools, Vec::new());
}

/// The offer to recover unsaved designs, which the desktop shows in a window of the hidden
/// window, is a card at the top of the headset's tools, above the tools: the same designs (at most
/// 20, as the desktop's), each with Recover and Discard, then Later and Discard all; with nothing
/// to recover there is none.
#[test]
fn the_recovery_offer_is_a_card_at_the_top_of_the_tools_listing_what_the_desktop_lists() {
    let mut h = one_box();
    let ctx = egui::Context::default();
    let mut tools = Tools::default();
    fresh_pass(&mut h, &ctx, &mut tools);
    assert!(!crate::vr_tools::recovery_offered(&h.app));
    assert!(crate::scenario::handle_at("vr_recovery:later").is_none(), "nothing to recover: no card");
    h.app.home.open = false;
    h.app.recoverable = vec![offered_entry("a", "Bracket"), offered_entry("b", "Housing")];
    h.frames(4);
    assert!(crate::vr_tools::recovery_offered(&h.app));
    let desktop: Vec<String> = crate::recovery_ui::listed(&h.app).into_iter().map(|o| o.name).collect();
    assert_eq!(desktop, ["Bracket", "Housing"]);
    for name in &desktop {
        assert!(crate::scenario::handle_at(&format!("dialog:cell:{name}")).is_some(), "the desktop's window lists {name}");
    }
    fresh_pass(&mut h, &ctx, &mut tools);
    for index in 0..desktop.len() {
        for action in ["recover", "discard"] {
            assert!(crate::scenario::handle_at(&format!("vr_recovery:{index}:{action}")).is_some(), "{index}: {action}");
        }
    }
    assert!(crate::scenario::handle_at("vr_recovery:2:recover").is_none(), "no more rows than designs");
    let later = at("vr_recovery:later");
    assert!(crate::scenario::handle_at("vr_recovery:discard_all").is_some());
    assert!(later.y < at("vr_tool:solid.fillet").y, "above the tools");
    // As many as the desktop's window lists, and no more.
    h.app.recoverable = (0..25).map(|i| offered_entry(&format!("e{i}"), &format!("Design {i}"))).collect();
    assert_eq!(crate::recovery_ui::listed(&h.app).len(), 20);
    fresh_pass(&mut h, &ctx, &mut tools);
    assert!(crate::scenario::handle_at("vr_recovery:19:recover").is_some());
    assert!(crate::scenario::handle_at("vr_recovery:20:recover").is_none());
}

/// A folder of autosaves that a SolidCraft closed without saving left, one per name.
fn left_unsaved(tag: &str, names: &[&str]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("solidcraft-vr-recovery-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = crate::SolveApp::new(solidcraft_engine::Session::default(), crate::Services::default());
    crate::recovery_ui::start(&mut app, &dir, std::time::Duration::from_secs(3600));
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            crate::documents::new_tab(&mut app);
        }
        app.run("file.new", json!({"name": name})).unwrap();
        app.run("solid.box", json!({"length": 10, "width": 10, "height": 10})).unwrap();
    }
    crate::recovery_ui::flush(&mut app);
    drop(app); // Killed: no final save.
    assert_eq!(solidcraft_engine::recovery::orphans(&dir).len(), names.len());
    dir
}

/// The app started again over `dir`, its offer up on the desktop.
fn started_over(dir: &std::path::Path) -> Harness {
    let mut h = Harness::new();
    h.app.home.open = false;
    crate::recovery_ui::start(&mut h.app, dir, std::time::Duration::from_secs(3600));
    h.frames(4);
    h
}

/// What an answer left: the designs still offered, the autosaves left for another launch, and
/// the design in front (its name and how many features it has).
fn after(h: &Harness, dir: &std::path::Path) -> (Vec<String>, usize, String, usize) {
    let offered = h.app.recoverable.iter().map(|e| e.name.clone()).collect();
    (offered, solidcraft_engine::recovery::orphans(dir).len(), h.app.session.doc.name.clone(), h.app.session.doc.features.len())
}

/// Recover and Discard on the headset's card do what the desktop window's buttons do: the same
/// design comes back, or the same autosave goes.
#[test]
fn recover_and_discard_in_the_headset_do_what_the_desktops_buttons_do() {
    for (action, button) in [("recover", "Recover"), ("discard", "Discard")] {
        let dir = left_unsaved(&format!("{action}-desktop"), &["Bracket"]);
        let mut h = started_over(&dir);
        h.step(&json!({"widget": button})).unwrap();
        h.settle();
        h.frames(2);
        let desktop = after(&h, &dir);
        drop(h);
        let _ = std::fs::remove_dir_all(&dir);

        let dir = left_unsaved(&format!("{action}-headset"), &["Bracket"]);
        let mut h = started_over(&dir);
        let ctx = egui::Context::default();
        let mut tools = Tools::default();
        click(&mut h, &ctx, &mut tools, &format!("vr_recovery:0:{action}"));
        h.settle();
        h.frames(2);
        let headset = after(&h, &dir);
        drop(h);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(headset, desktop, "{action}");
        assert!(headset.0.is_empty(), "{action}: no longer offered");
        if action == "recover" {
            assert_eq!((headset.2.as_str(), headset.3), ("Bracket", 1), "the design came back");
        } else {
            assert_eq!(headset.1, 0, "its autosave is gone");
        }
    }
}

/// Later on the headset's card keeps every autosave for the next launch, as the desktop's does;
/// Discard all asks first there too, and Cancel goes back to the list, then confirming discards
/// every listed autosave.
#[test]
fn later_and_discard_all_in_the_headset_do_what_the_desktops_do() {
    let names = ["Bracket", "Housing", "Lid"];
    let dir = left_unsaved("later", &names);
    let mut h = started_over(&dir);
    let ctx = egui::Context::default();
    let mut tools = Tools::default();
    click(&mut h, &ctx, &mut tools, "vr_recovery:later");
    assert!(h.app.recoverable.is_empty() && !crate::vr_tools::recovery_offered(&h.app), "Later puts the offer away");
    assert_eq!(solidcraft_engine::recovery::orphans(&dir).len(), 3, "kept for the next launch");
    drop(h);

    let mut h = started_over(&dir);
    assert_eq!(h.app.recoverable.len(), 3);
    click(&mut h, &ctx, &mut tools, "vr_recovery:discard_all");
    assert!(h.app.recovery_discard_all, "Discard all asks first");
    h.frames(2);
    assert!(h.widget("Discard 3 autosaves?").is_some(), "the desktop asks the same question");
    fresh_pass(&mut h, &ctx, &mut tools);
    assert!(crate::scenario::handle_at("vr_recovery:later").is_none(), "the question replaces the list");
    click(&mut h, &ctx, &mut tools, "vr_recovery:cancel");
    assert!(!h.app.recovery_discard_all && h.app.recoverable.len() == 3, "Cancel goes back to the list");
    assert_eq!(solidcraft_engine::recovery::orphans(&dir).len(), 3, "nothing discarded");
    click(&mut h, &ctx, &mut tools, "vr_recovery:discard_all");
    click(&mut h, &ctx, &mut tools, "vr_recovery:confirm");
    assert!(h.app.recoverable.is_empty() && !h.app.recovery_discard_all);
    assert!(solidcraft_engine::recovery::orphans(&dir).is_empty(), "every listed autosave is gone");
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Both ways along a tool of a tab's own arc lead somewhere, where the arc is made from the ribbon
/// (SKETCH; the design's other tabs are laid out by use): below, the rest of its panel (the
/// ribbon's menu); above, its family's other variants first, then the tab's other panels' tools that
/// are not in the row, the nearest panel first. A tool is in neither of its own columns, and in one
/// of them at most.
#[test]
fn both_ways_along_a_tool_of_the_arc_lead_somewhere() {
    let h = one_box();
    let items = crate::vr_tools::stock_arc(&h.app, "SKETCH", 12, 8);
    assert!(items.len() > 1, "{items:?}");
    let row: Vec<&str> = items.iter().map(|item| item.id).collect();
    for item in &items {
        assert!(!item.up.is_empty(), "nothing above {}: {items:?}", item.id);
        assert!(!item.up.contains(&item.id) && !item.down.contains(&item.id), "{item:?}");
        assert!(item.up.iter().all(|id| !item.down.contains(id)), "{item:?}: in both columns");
        assert!(item.up.iter().all(|id| !row.contains(id)), "{item:?}: above it only what the row has not");
    }
    // Above the first panel's tool: its family's others, then the next panel's menu.
    let first = items.first().expect("a row");
    let family = crate::sketch_families::family(first.id).map(|f| f.commands).unwrap_or_default();
    let others: Vec<&str> = first.up.iter().copied().skip_while(|id| family.contains(id)).collect();
    let next = items.iter().find(|item| item.down != first.down && !item.down.is_empty()).map(|item| &item.down).expect("a second panel");
    assert!(!others.is_empty() && others.starts_with(&next[..next.len().min(others.len())]), "{first:?}: the next panel's first: {next:?}");
}

/// A tool arc layout item as saved.
fn kept_item(id: &str, up: &[&str], down: &[&str]) -> crate::vr_settings::ArcLayoutItem {
    let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect();
    crate::vr_settings::ArcLayoutItem { id: id.into(), up: ids(up), down: ids(down) }
}

/// A tool arc arranged in the headset is kept in the preferences for its tab, reads back the same
/// through the preferences file, and is what the arc shows there from then on, opening on the tool
/// it was arranged to open on (unless one is open or was taken last); commands the tab does not
/// offer are passed over, and repeats. Another tab's layout leaves this one its own. Kept as the
/// tab's own layout, or reset, or with nothing the tab offers, the tab shows its own again.
#[test]
fn an_arranged_tool_arc_is_kept_for_its_tab_and_shown_from_then_on() {
    use crate::vr_settings::ArcLayout;
    let mut h = one_box();
    let row = vec![
        kept_item("solid.fillet", &["solid.chamfer", "no.such.command", "solid.chamfer"], &["solid.shell"]),
        kept_item("solid.extrude", &[], &[]),
        kept_item("no.such.command", &[], &[]),
        kept_item("solid.fillet", &[], &[]),
    ];
    crate::vr_tools::save_arc_layout(&mut h.app, "MODEL", row.clone(), Some("solid.extrude".into()), 12, 8);
    let kept = vec![ArcLayout { tab: "MODEL".into(), row, home: Some("solid.extrude".into()) }];
    assert_eq!(h.app.preferences.vr.tool_arcs, kept, "kept as arranged");
    let saved = serde_json::to_value(&h.app.preferences).unwrap();
    let read = crate::prefs::lenient(&saved);
    assert_eq!(read.vr.tool_arcs, kept, "through the preferences file and back");
    h.app.preferences.vr = read.vr;
    let arc = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
    assert!(arc.custom);
    let shown: Vec<(&str, Vec<&str>, Vec<&str>)> = arc.items.iter().map(|i| (i.id, i.up.clone(), i.down.clone())).collect();
    assert_eq!(shown, vec![("solid.fillet", vec!["solid.chamfer"], vec!["solid.shell"]), ("solid.extrude", vec![], vec![])]);
    assert_eq!(arc.focus, 1, "on the tool it was arranged to open on");
    assert!(["solid.fillet", "solid.chamfer", "solid.shell", "solid.extrude"].iter().all(|id| arc.entries.iter().any(|e| e.id == *id)));
    assert_eq!(crate::vr_tools::arc_tools(&h.app, None, 12, 8, Some("solid.shell")).focus, 0, "the last pick first: Shell, below Fillet");

    let mut other = one_box();
    other.app.preferences.vr.tool_arcs = vec![ArcLayout { tab: "SKETCH".into(), ..kept[0].clone() }];
    assert!(!crate::vr_tools::arc_tools(&other.app, None, 12, 8, None).custom, "SKETCH's layout leaves MODEL its own");

    let own: Vec<_> = crate::vr_tools::arc_editing(&h.app, "MODEL", 12, 8).stock.iter().map(|i| kept_item(i.id, &i.up, &i.down)).collect();
    crate::vr_tools::save_arc_layout(&mut h.app, "MODEL", own, Some("solid.fillet".into()), 12, 8);
    assert!(h.app.preferences.vr.tool_arcs.is_empty(), "the tab's own layout: none kept");
    assert!(!crate::vr_tools::arc_tools(&h.app, None, 12, 8, None).custom);
    h.app.preferences.vr.tool_arcs = kept.clone();
    crate::vr_tools::reset_arc_layouts(&mut h.app);
    assert!(h.app.preferences.vr.tool_arcs.is_empty() && !crate::vr_tools::arc_tools(&h.app, None, 12, 8, None).custom, "reset");
    h.app.preferences.vr.tool_arcs = vec![ArcLayout { tab: "MODEL".into(), row: vec![kept_item("no.such.command", &[], &[])], home: None }];
    let arc = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
    assert!(!arc.custom && arc.items.len() > 1, "nothing the tab offers: its own");
}

/// Arranging the arc offers every tool of the tab, as the tools window shows them, in the
/// ribbon's order, each once with its card, and besides them the way out the ribbon hides while
/// there is nothing to leave and the tools MODEL's arc has from another tab; Reset puts back the
/// tab's own layout, the one the arc opens with while none is arranged, opening on the sketch.
#[test]
fn arranging_offers_every_tool_of_the_tab_and_resets_to_its_own_layout() {
    let mut h = one_box();
    let ctx = egui::Context::default();
    let mut tools = Tools::default();
    fresh_pass(&mut h, &ctx, &mut tools);
    let editing = crate::vr_tools::arc_editing(&h.app, "MODEL", 12, 8);
    let arc = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
    assert_eq!((&editing.stock, editing.stock_focus), (&arc.items, arc.focus));
    assert_eq!(arc.items[arc.focus].id, "sketch.create", "what is made from it to the right, what it stands on to the left");
    let more: Vec<&str> = std::iter::once("component.activate.parent").chain(crate::vr_tools::guests(&h.app, "MODEL")).collect();
    for id in &editing.tools {
        let there = crate::scenario::handle_at(&format!("vr_tool:{id}")).is_some();
        assert!(there != more.contains(id), "{id} is offered: in the tools window {there}");
        assert_eq!(editing.tools.iter().filter(|t| *t == id).count(), 1, "{id} once");
        assert!(editing.entries.iter().any(|e| e.id == *id), "{id} has its card");
    }
    for id in arc_ids(&arc) {
        assert!(editing.tools.contains(&id), "{id} of the arc is offered");
    }
    assert!(editing.tools.len() > arc.items.len(), "more than the row");
}

/// The commands of `items`, the row's and the columns'.
fn item_ids(items: &[crate::vr_tools::ArcItem]) -> Vec<&'static str> {
    items.iter().flat_map(|i| std::iter::once(i.id).chain(i.up.iter().copied()).chain(i.down.iter().copied())).collect()
}

/// Every tab of a design has an arc laid out by use, an item a kind of work. Every tool the layouts
/// name is a command (a renamed one would fall out of its place unseen); each names every tool its
/// tab can offer, once, and no other (one added upstream is named here: give it a place); and every
/// tool the tab offers now stands in its arc exactly once, so nothing is out of reach and nothing is
/// repeated. MODEL's row is the order a part is built in, and what is measured on it.
#[test]
fn every_tabs_arc_is_laid_out_by_use_and_holds_every_tool() {
    let h = one_box();
    let laid = crate::vr_tools::laid_arcs();
    for id in laid.iter().flat_map(|(_, items)| items).flat_map(|(_, tools)| tools) {
        assert!(solidcraft_engine::find_command(id).is_some(), "{id} is laid out but is no command");
    }
    let design = crate::workspace::TABS.iter().copied().chain(crate::workspace::SPECIALTY_TABS.iter().map(|o| o.tab));
    for tab in design.chain([crate::workspace::ASSEMBLE_MODE_TAB]) {
        let (_, items) = laid.iter().find(|(of, _)| *of == tab).unwrap_or_else(|| panic!("{tab} has no layout"));
        let ids = |panels: Vec<(&str, Vec<&'static solidcraft_engine::CommandSpec>, usize)>| {
            let own = panels.into_iter().flat_map(|(_, commands, _)| commands).map(|c| c.id);
            let mut ids: Vec<&str> = own.chain(crate::vr_tools::guests(&h.app, tab)).collect();
            ids.sort_unstable();
            ids
        };
        let mut named: Vec<&str> = items.iter().flat_map(|(_, tools)| tools).copied().collect();
        named.sort_unstable();
        let mut ever = ids(crate::vr_tools::offered_ever(&h.app, tab));
        if tab == "MODEL" {
            // Offered only while a linked design is edited in place.
            ever.push("component.finish_edit");
            ever.sort_unstable();
        }
        assert_eq!(named, ever, "{tab}: the layout names what the tab offers");
        let arc = crate::vr_tools::stock_arc(&h.app, tab, 12, 8);
        let mut shown = item_ids(&arc);
        shown.sort_unstable();
        assert_eq!(shown, ids(crate::vr_tools::offered(&h.app, tab)), "{tab}: the arc holds what the tab offers now");
        assert!(arc.len() <= 12 && arc.iter().all(|i| i.up.len() <= 8 && i.down.len() <= 8), "{tab}: within its size");
    }
    let model = crate::vr_tools::stock_arc(&h.app, "MODEL", 12, 8);
    let row: Vec<&str> = model.iter().map(|item| item.id).collect();
    let wanted = [
        "construct.axis",
        "construct.plane",
        "sketch.create",
        "solid.extrude",
        "solid.hole",
        "solid.fillet",
        "solid.press_pull",
        "solid.shell",
        "solid.combine",
        "solid.move",
        "inspect.measure",
        "parameters.change",
    ];
    assert_eq!(row, wanted);
    let of = |id: &str| model.iter().find(|item| item.id == id).unwrap_or_else(|| panic!("{id} in the row"));
    assert!(of("solid.extrude").down.starts_with(&["solid.revolve", "solid.sweep", "solid.loft"]), "{:?}", of("solid.extrude"));
    assert!(of("solid.extrude").up.starts_with(&["solid.box", "solid.cylinder", "solid.sphere"]), "{:?}", of("solid.extrude"));
    assert!(of("solid.move").up.starts_with(&["solid.mirror", "solid.pattern.rectangular", "solid.pattern.circular"]));
    assert_eq!(of("construct.plane").down.first(), Some(&"construct.plane.offset"));
    assert!(crate::vr_tools::stock_arc(&h.app, "MODEL", 0, 8).is_empty());
}

/// The arc says what a tool's item is for in MODEL, SURFACE and the presets (All's words first, then
/// MODEL's and SURFACE's for what All leaves out), each word with its text; the smaller tabs, the
/// contexts and the presets' entries have none.
#[test]
fn the_arc_says_what_a_tools_item_is_for() {
    crate::i18n::install();
    let kind = crate::vr_tools::arc_kind;
    for (tab, items) in crate::vr_tools::laid_arcs() {
        let worded = matches!(tab, "MODEL" | "SURFACE" | "#all");
        for (key, tools) in items {
            assert_eq!(!key.is_empty(), worded, "{tab}: {tools:?}");
            assert!(!worded || solidcraft_ui_text::tr(key) != key, "{key} has no text");
            for id in tools {
                assert_eq!(kind(tab, id), worded.then_some(key), "{tab}: {id}");
            }
        }
    }
    assert_eq!(kind("MODEL", "solid.offset_face"), Some("vr.arc_kind_face"));
    assert_eq!(kind("#1", "solid.offset_face"), Some("vr.arc_kind_edge_face"), "a saved preset");
    assert_eq!(kind("#all", "construct.axis.edge"), Some("vr.arc_kind_axis_point"), "added to All's arc");
    assert!(kind("@edges", "solid.fillet").is_none() && kind("#all", crate::vr_tools::PRESET_ALL).is_none());
}

/// A way out (of a component made active, of annotating) is in the arc and the tools window only
/// while there is something to leave, as on the ribbon. It stays among the tools that can be called
/// by name, and in an arc arranged with it.
#[test]
fn a_way_out_is_in_the_arc_only_while_there_is_something_to_leave() {
    let mut h = one_box();
    let catalog = crate::vr_tools::catalog_ids(&h.app);
    for id in ["component.activate.parent", "annotation.finish", "annotation.cancel"] {
        assert!(catalog.contains(&id), "{id} can be called");
    }
    let holds = |h: &Harness, tab: &str, id: &str| item_ids(&crate::vr_tools::stock_arc(&h.app, tab, 12, 8)).contains(&id);
    assert!(!holds(&h, "MODEL", "component.activate.parent") && !holds(&h, "ANNOTATE", "annotation.finish"));
    crate::vr_tools::save_arc_layout(&mut h.app, "MODEL", vec![kept_item("component.activate.parent", &[], &[])], None, 12, 8);
    let arranged = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
    assert!(arranged.custom && item_ids(&arranged.items) == ["component.activate.parent"], "{:?}", arranged.items);
    crate::vr_tools::reset_arc_layouts(&mut h.app);
    let part = h.app.run("component.create", json!({"name": "Part"})).unwrap();
    let id = part["component"].as_u64().or_else(|| part["id"].as_u64()).unwrap_or_else(|| panic!("{part}"));
    h.app.run("component.activate", json!({"component": id})).unwrap();
    assert!(holds(&h, "MODEL", "component.activate.parent"), "a component is active");
    let mut h = one_box();
    h.app.run("annotation.begin", json!({})).unwrap();
    assert!(holds(&h, "ANNOTATE", "annotation.finish") && holds(&h, "ANNOTATE", "annotation.cancel"), "annotating");
}

/// What the All preset's arc leaves to the tabs' own arcs, sorted. A tool added upstream that is in
/// neither fails the test below: give it a place in `vr_tools::ALL_ARC` where a column has room, or
/// name it here.
const NOT_IN_ALL: &[&str] = &[
    "canvas.edit",
    "component.break_link",
    "component.update_links",
    "config.preview",
    "config.rules",
    "construct.axis.edge",
    "construct.axis.normal_to_face",
    "construct.axis.through_cylinder",
    "construct.axis.two_planes",
    "construct.axis.two_points",
    "construct.plane.along_path",
    "construct.plane.axis_point",
    "construct.plane.perpendicular",
    "construct.plane.square_to_line",
    "construct.plane.two_edges",
    "construct.point.along_path",
    "construct.point.average",
    "construct.point.center",
    "construct.point.edge_plane",
    "construct.point.three_planes",
    "construct.point.two_edges",
    "construct.point.vertex",
    "contact.check",
    "contact.create",
    "contact.disable_all",
    "contact.edit",
    "contact.enable_all",
    "contact.enable_sets",
    "contact.list",
    "document.inspect",
    "file.send_to_app",
    "gear.edit",
    "generator.insert",
    "inspect.accessibility",
    "inspect.colored_components",
    "inspect.continuity",
    "inspect.control_net",
    "inspect.curvature_comb",
    "inspect.environment_map",
    "inspect.isocurve",
    "inspect.minimum_radius",
    "inspect.overhang",
    "inspect.socket_reach",
    "inspect.surface_types",
    "joint.cam",
    "joint.gear",
    "joint.motion_link",
    "joint.rack_pinion",
    "joint.reach",
    "joint.screw",
    "library.apply",
    "library.export",
    "library.inspect",
    "material.properties.validate",
    "parameters.export",
    "parameters.import",
    "parameters.move",
    "parts.insert",
    "sheet.corner_join",
    "sheet.export_bend_table",
    "sheet.export_dxf",
    "sheet.hardware",
    "sheet.jog",
    "sheet.recognize",
    "surface.offset_curve",
    "surface.tspline",
    "timeline.dependents",
    "timeline.play",
    "view.apply",
    "view.browser",
    "view.delete",
    "view.fit",
    "view.home",
    "view.list",
    "view.navigate",
    "view.navigation_bar",
    "view.rename",
    "view.review",
    "view.ribbon_tabs_only",
    "view.save",
    "view.spin",
    "view.timeline",
    "view.tool",
];

/// The All preset's arc: the kinds of work of every tab, twelve items, the tools it leaves out known
/// by name. With a tab hidden its item is the other tools', and while a mode is open what ends the
/// mode is in the row.
#[test]
fn the_all_preset_holds_the_common_tools_of_every_tab_and_a_modes_way_out() {
    let mut h = one_box();
    h.app.preferences.vr.arc_preset = "#all".into();
    let shown = |h: &Harness| {
        let arc = crate::vr_tools::arc_tools(&h.app, None, 12, 8, None);
        assert!(arc.tab == Some("#all") && !arc.custom && arc.items.len() == 12, "{:?}", arc.items);
        arc.items
    };
    let ids = item_ids(&shown(&h));
    let tabs = crate::workspace::visible_tabs(&h.app).into_iter().filter(|tab| *tab != "SKETCH");
    let offers = tabs.flat_map(|tab| crate::vr_tools::offered(&h.app, tab)).flat_map(|(_, commands, _)| commands).map(|c| c.id);
    let left: std::collections::BTreeSet<&str> = offers.filter(|id| !ids.contains(id)).collect();
    assert_eq!(left.into_iter().collect::<Vec<_>>(), NOT_IN_ALL);
    let row = |h: &Harness| shown(h).iter().map(|item| item.id).collect::<Vec<_>>();
    assert!(row(&h).contains(&"sheet.flange") && !row(&h).contains(&"frame.member"));
    crate::workspace::set_tab_shown(&mut h.app, "SHEET METAL", false);
    assert!(row(&h).contains(&"frame.member"), "the weldments' in its place: {:?}", row(&h));
    crate::workspace::set_tab_shown(&mut h.app, "SHEET METAL", true);
    h.app.run("assemble.begin", json!({})).unwrap();
    h.settle();
    let items = shown(&h);
    let last = items.last().expect("a row");
    assert!(last.id == "assemble.finish" && last.down.first() == Some(&"assemble.cancel"), "{last:?}");
}

/// The tool arc as the headset opens it: the tab's (or the preset's) with the presets' item.
fn arc_with_presets(h: &Harness, tools: Option<&mut Tools>) -> crate::vr_tools::ArcTools {
    let mut arc = crate::vr_tools::arc_tools(&h.app, tools, 12, 8, None);
    let tab = arc.tab.expect("an arc");
    arc.preset = crate::vr_tools::add_presets(&h.app, tab, &mut arc.items, &mut arc.entries, 8);
    arc
}

/// A tab's arc ends in the presets' item: below it All and a preset for each tab the ribbon
/// shows, above it the saved ones and Save. A preset taken is the arc that opens from then on,
/// whatever the tools window shows: a tab's tools, every tab's in one arc (All), or one saved in
/// the headset, which Save makes from the arc shown and which reads back through the preferences
/// file. Resetting the tabs' layouts keeps the saved presets; one taken out is gone, and the arc
/// follows the tools window again; with every place taken Save says so. A tab chosen in the tools
/// window is the newer choice, and the arc follows it again.
#[test]
fn a_preset_taken_in_the_arc_is_the_arc_that_opens_from_then_on() {
    use crate::vr_tools::{PRESET_ALL, PRESET_SAVE, PRESETS, choose_preset, is_preset, saved_presets};
    let mut h = one_box();
    let arc = arc_with_presets(&h, None);
    assert_eq!((arc.tab, arc.preset), (Some("MODEL"), Some("vr.preset.tab.model")));
    assert_eq!(arc.items.len(), 13, "twelve tools and the presets");
    assert!(arc.focus < 12, "it opens on a tool");
    let presets = arc.items.last().unwrap().clone();
    assert_eq!(presets.id, PRESETS);
    let shown = crate::workspace::visible_tabs(&h.app);
    // All and a preset a tab: as many below as a column holds, the rest above, past Save.
    assert_eq!(presets.down.len() + presets.up.len(), 2 + shown.len(), "{presets:?} for {shown:?}");
    assert!(presets.down.len() <= 8 && presets.up.len() <= 8);
    assert_eq!(presets.down.first(), Some(&PRESET_ALL));
    assert!(presets.down.contains(&"vr.preset.tab.model") && presets.down.contains(&"vr.preset.tab.surface"), "{:?}", presets.down);
    assert_eq!(presets.up.first(), Some(&PRESET_SAVE), "nothing saved yet");
    assert!(presets.up.iter().skip(1).all(|id| id.starts_with("vr.preset.tab.")), "{:?}", presets.up);
    for id in std::iter::once(presets.id).chain(presets.up.iter().copied()).chain(presets.down.iter().copied()) {
        assert!(is_preset(id) && solidcraft_engine::find_command(id).is_none(), "{id}: no command");
        let entry: Vec<_> = arc.entries.iter().filter(|e| e.id == id).collect();
        assert!(entry.len() == 1 && entry[0].enabled && !entry[0].pressed && !entry[0].label.is_empty(), "{id}: {entry:?}");
    }
    assert!(arc.entries.iter().any(|e| e.id == "vr.preset.tab.model" && e.icon == Some(crate::workspace::tab_icon("MODEL"))));
    // A context's arc has no presets.
    let mut edges = crate::vr_tools::context_arc(&h.app, crate::vr_arc_contexts::ArcContext::Edges, 12, 8, None);
    assert_eq!(crate::vr_tools::add_presets(&h.app, "@edges", &mut edges.items, &mut edges.entries, 8), None);
    assert!(edges.items.iter().all(|item| !is_preset(item.id)));

    // The Surface preset.
    assert!(choose_preset(&mut h.app, "vr.preset.tab.surface", arc.tab, 12, 8).is_some_and(|said| !said.is_empty()));
    let surface = arc_with_presets(&h, None);
    assert_eq!((surface.tab, surface.preset), (Some("SURFACE"), Some("vr.preset.tab.surface")));
    assert_eq!(surface.items.iter().take(2).map(|i| i.id).collect::<Vec<_>>(), ["sketch.create", "surface.extrude"]);

    // Saved: the same tools under a preset of its own, which is the one shown.
    assert!(choose_preset(&mut h.app, PRESET_SAVE, surface.tab, 12, 8).is_some());
    assert_eq!(saved_presets(&h.app), [("vr.preset.user.1", 1)]);
    let saved = arc_with_presets(&h, None);
    assert_eq!((saved.tab, saved.preset, saved.custom), (Some("#1"), Some("vr.preset.user.1"), true));
    assert_eq!(saved.items[..saved.items.len() - 1], surface.items[..surface.items.len() - 1], "the tools it was saved from");
    assert!(saved.items.last().unwrap().up.starts_with(&["vr.preset.user.1", PRESET_SAVE]));
    let read = crate::prefs::lenient(&serde_json::to_value(&h.app.preferences).unwrap());
    assert_eq!((read.vr.arc_preset.as_str(), &read.vr.tool_arcs), ("#1", &h.app.preferences.vr.tool_arcs), "through the preferences file");

    // All: the tools of every tab in one arc, each once.
    assert!(choose_preset(&mut h.app, PRESET_ALL, saved.tab, 12, 8).is_some());
    let all = arc_with_presets(&h, None);
    assert_eq!((all.tab, all.preset, all.custom), (Some("#all"), Some(PRESET_ALL), false));
    let rows: Vec<&str> = all.items.iter().map(|i| i.id).collect();
    assert_eq!(rows.len(), 13, "{rows:?}");
    assert!(["solid.extrude", "surface.extrude", "inspect.measure"].iter().all(|id| rows.contains(id)), "{rows:?}");
    let tools: Vec<&str> = all
        .items
        .iter()
        .flat_map(|i| std::iter::once(i.id).chain(i.up.iter().copied()).chain(i.down.iter().copied()))
        .filter(|id| !is_preset(id))
        .collect();
    assert!(tools.len() > 150, "{} tools", tools.len());
    for id in &tools {
        assert_eq!(tools.iter().filter(|t| *t == id).count(), 1, "{id} once");
    }
    assert!(all.items.iter().all(|i| i.up.len() <= 8 && i.down.len() <= 8));
    // Arranged, it offers the tools of every tab, a group a tab in the picker.
    let editing = crate::vr_tools::arc_editing(&h.app, "#all", 12, 8);
    assert!(editing.tools.len() > 200 && editing.tools.contains(&"view.fit") && editing.tools.contains(&"solid.extrude"), "{}", editing.tools.len());
    let picker = crate::vr_tools::arc_picker(&h.app, "#all", None, &["inspect.measure".to_string(), "solid.extrude".to_string()]);
    let names: Vec<String> = ["MODEL", "INSPECT"].iter().map(|tab| h.app.tr_label(&crate::workspace::tab_name(tab)).to_string()).collect();
    assert_eq!(picker.iter().map(|t| t.name.clone()).collect::<Vec<_>>(), names);

    // Back to the saved one; the tabs' reset keeps it; taken out, it is gone.
    assert!(choose_preset(&mut h.app, "vr.preset.user.1", all.tab, 12, 8).is_some());
    assert_eq!(arc_with_presets(&h, None).tab, Some("#1"));
    crate::vr_tools::reset_arc_layouts(&mut h.app);
    assert_eq!(saved_presets(&h.app).len(), 1, "reset keeps the saved presets");
    crate::vr_tools::delete_preset(&mut h.app, "vr.preset.user.1");
    assert!(saved_presets(&h.app).is_empty() && h.app.preferences.vr.arc_preset.is_empty());
    assert_eq!(arc_with_presets(&h, None).tab, Some("MODEL"), "the tools window's tab again");

    // Every place taken: Save says so and keeps nothing more.
    for n in 1..=5 {
        assert_eq!(crate::vr_tools::save_preset(&mut h.app, "MODEL", 12, 8), Some(n));
    }
    assert_eq!(crate::vr_tools::save_preset(&mut h.app, "MODEL", 12, 8), None);
    let full = arc_with_presets(&h, None);
    let above = &full.items.last().unwrap().up;
    assert!(above.len() <= 8 && above.get(5) == Some(&PRESET_SAVE), "five saved, then Save: {above:?}");
    assert!(full.entries.iter().any(|e| e.id == PRESET_SAVE && !e.enabled && e.why.is_some()));

    // A tab chosen in the tools window: the arc follows it again.
    assert!(choose_preset(&mut h.app, PRESET_ALL, full.tab, 12, 8).is_some());
    let ctx = egui::Context::default();
    let mut tools = Tools::default();
    click(&mut h, &ctx, &mut tools, "vr_tools_tab:SURFACE");
    assert!(h.app.preferences.vr.arc_preset.is_empty());
    assert_eq!(arc_with_presets(&h, Some(&mut tools)).tab, Some("SURFACE"));
}

fn tools_tab(h: &mut Harness, tools: &mut Tools, tabs: &[&'static str]) -> Option<&'static str> {
    crate::vr_tools::tab_shown(&h.app, tools, tabs)
}

fn tools_choose(tools: &mut Tools, tab: &'static str) {
    crate::vr_tools::choose(tools, tab);
}

// The headset's Options window (`vr_options`): Preferences' own pages in a window of the
// headset's own.

/// One pass of the headset's Options window in `ctx`, 720 × 540 points (as the headset draws
/// it), given `events`.
fn options_pass(h: &mut Harness, ctx: &egui::Context, pages: &mut crate::vr_options::Pages, events: Vec<egui::Event>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(720.0, 540.0))),
        events,
        focused: true,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| crate::vr_options::show(&mut h.app, ui, pages));
    out.textures_delta.clear();
}

/// The ray moved onto `handle` in the Options window, Select pressed and let go there.
fn options_click(h: &mut Harness, ctx: &egui::Context, pages: &mut crate::vr_options::Pages, handle: &str) {
    options_pass(h, ctx, pages, Vec::new());
    let pos = at(handle);
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    options_pass(h, ctx, pages, vec![egui::Event::PointerMoved(pos)]);
    options_pass(h, ctx, pages, vec![button(true)]);
    options_pass(h, ctx, pages, vec![button(false)]);
    options_pass(h, ctx, pages, Vec::new());
}

/// The headset lists Preferences' own pages in the window's order, every one but those it leaves
/// out (the desktop's layout, mouse navigation, the 3D mouse, keyboard shortcuts, plugins), each
/// group's heading once, where its first page shown is: XR keeps the Input heading although the
/// Navigation page that starts it is left out.
#[test]
fn the_headsets_options_are_preferences_own_pages_but_those_left_out() {
    use crate::prefs::*;
    let pages = crate::vr_options::pages();
    assert_eq!(
        pages,
        [PAGE_GENERAL, PAGE_APPEARANCE, PAGE_GRAPHICS, PAGE_DESIGN, PAGE_SECURITY, PAGE_SKETCH, PAGE_TOOLS, PAGE_XR, PAGE_ASSISTANT, PAGE_PRIVACY]
    );
    for page in crate::vr_options::LEFT_OUT {
        assert!(!pages.contains(&page), "{}", PAGES[page]);
    }
    assert_eq!(pages.len() + crate::vr_options::LEFT_OUT.len(), PAGES.len(), "every page shown or left out");
    let headings: Vec<(usize, &str)> = crate::vr_options::listed().into_iter().filter_map(|(page, heading)| heading.map(|g| (page, g))).collect();
    assert_eq!(
        headings,
        [
            (PAGE_APPEARANCE, "prefs.structure.look"),
            (PAGE_DESIGN, "prefs.structure.work"),
            (PAGE_XR, "prefs.input"),
            (PAGE_ASSISTANT, "prefs.extend")
        ]
    );
    // A page left out, or none, shows the first.
    let mut chosen = crate::vr_options::Pages::default();
    assert_eq!(chosen.shown(), PAGE_GENERAL);
    chosen.choose(PAGE_SHORTCUTS);
    assert_eq!(chosen.shown(), PAGE_GENERAL);
    chosen.choose(PAGE_XR);
    assert_eq!(chosen.shown(), PAGE_XR);
}

/// In the headset's Options window a page's tab shows that page, drawn by Preferences' own page
/// (its settings change the preferences at once, with no OK); Restore Defaults puts that page's
/// settings back. Its title has no close button: the window's own controls under it close it
/// (`vr-ui`'s `window_frame`).
#[test]
fn the_headsets_options_show_a_page_and_restore_its_defaults() {
    let mut h = one_box();
    let ctx = egui::Context::default();
    let mut pages = crate::vr_options::Pages::default();
    let ray = crate::vr_settings::VrSettings::default().ray_length;
    h.app.preferences.vr.ray_length = ray + 1.0;
    options_pass(&mut h, &ctx, &mut pages, Vec::new());
    // Every page's tab is in view, above Restore Defaults, without scrolling the list.
    let last = crate::scenario::rect_of("vr_options:page:Privacy").expect("the last tab");
    let defaults = crate::scenario::rect_of("vr_options:defaults").expect("Restore Defaults");
    assert!(last.bottom() <= defaults.top(), "{last:?} above {defaults:?}");
    options_click(&mut h, &ctx, &mut pages, "vr_options:page:XR");
    assert_eq!(pages.shown(), crate::prefs::PAGE_XR, "the XR tab shows its page");
    assert_eq!(h.app.preferences.vr.ray_length, ray + 1.0, "showing a page changes nothing");
    options_click(&mut h, &ctx, &mut pages, "vr_options:defaults");
    assert_eq!(h.app.preferences.vr.ray_length, ray, "Restore Defaults put the page's settings back");
    assert!(crate::scenario::rect_of("vr_options:close").is_none(), "no close button in the title");
    assert_eq!(pages.shown(), crate::prefs::PAGE_XR, "the page is kept for the next time it opens");
}

/// The file listing the tools the tool arc can show without a 3D icon, beside the user's models.
const MISSING_3D: &str = "../../assets/Icons-3D/sculpted/missing-in-app.md";

/// What rewrites [`MISSING_3D`] (the test below, with this set).
const MISSING_3D_ENV: &str = "SOLIDCRAFT_WRITE_MISSING_3D";

/// [`MISSING_3D`] as the tools of `catalog` (`vr_tools::arc_catalog`) and the 3D icons' manifest
/// (`icons.json`: each icon id to its parts) make it: every tool with neither a model of its own
/// (`vr_tools::own_model`) nor one of its icon, by tab.
fn missing_3d_list(catalog: &[(&'static str, Vec<crate::vr_tools::ToolEntry>)], models: &serde_json::Map<String, serde_json::Value>) -> String {
    let own = |e: &crate::vr_tools::ToolEntry| models.contains_key(&crate::vr_tools::own_model(e.id));
    let has = |e: &crate::vr_tools::ToolEntry| own(e) || e.icon.is_some_and(|icon| models.contains_key(icon));
    let mut tools: Vec<&str> = catalog.iter().flat_map(|(_, entries)| entries.iter().map(|e| e.id)).collect();
    tools.sort_unstable();
    tools.dedup();
    let count = |of: &dyn Fn(&crate::vr_tools::ToolEntry) -> bool| {
        catalog.iter().flat_map(|(_, entries)| entries).filter(|e| of(e)).map(|e| e.id).collect::<std::collections::BTreeSet<_>>().len()
    };
    let (modelled, owned) = (count(&has), count(&own));
    let mut icons: Vec<&str> = catalog.iter().flat_map(|(_, entries)| entries).filter(|e| !has(e)).map(|e| e.icon.unwrap_or("")).collect();
    icons.sort_unstable();
    icons.dedup();
    let mut out = String::new();
    out.push_str("# Tool arc tools without a 3D icon\n\n");
    out.push_str("Generated; do not edit. After adding models to `exports/` (and `exports/icons.json`), rewrite it with:\n\n");
    out.push_str(&format!("```sh\n{MISSING_3D_ENV}=1 cargo test -p solidcraft-ui-egui the_missing_3d_icons_list_is_current\n```\n\n"));
    out.push_str(&format!(
        "Every tool the headset's tool arc can show (every tab's row, its columns and the arranging \"+\" palette) with no model in `exports/icons.json`, neither its own (`tool_` and the command's id with an underscore for each dot) nor its icon id's: it shows its 2D icon. {modelled} of {} tools have a 3D icon, {owned} of them their own; {} tools below have none, {} icon ids to model. A tool on more than one tab is listed under each.\n",
        tools.len(),
        tools.len() - modelled,
        icons.len()
    ));
    for (tab, entries) in catalog {
        let missing: Vec<&crate::vr_tools::ToolEntry> = entries.iter().filter(|e| !has(e)).collect();
        if missing.is_empty() {
            continue;
        }
        out.push_str(&format!("\n## {tab}\n\n| Command | Label | Icon id to model |\n|---|---|---|\n"));
        for e in missing {
            let icon = e.icon.map_or("(none: the command has no icon)".to_string(), |i| format!("`{i}`"));
            out.push_str(&format!("| `{}` | {} | {icon} |\n", e.id, e.label.replace('|', "\\|")));
        }
    }
    out
}

/// The list of the tool arc's tools without a 3D icon (`assets/Icons-3D/sculpted/missing-in-app.md`)
/// is the one the tools and the models make now; with `SOLIDCRAFT_WRITE_MISSING_3D=1` it is
/// written anew (after models are added). Every tab of the catalog offers tools, each once, what
/// the arc shows among them.
#[test]
fn the_missing_3d_icons_list_is_current() {
    let h = Harness::new();
    let catalog = crate::vr_tools::arc_catalog(&h.app);
    assert!(catalog.iter().any(|(tab, _)| *tab == "MODEL") && catalog.iter().any(|(tab, _)| *tab == "SKETCH"));
    for (tab, entries) in &catalog {
        assert!(!entries.is_empty(), "{tab}");
        let mut ids: Vec<&str> = entries.iter().map(|e| e.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), entries.len(), "{tab}: each command once");
    }
    let arc = crate::vr_tools::arc_tools(&h.app, None, crate::vr_settings::ARC_ROW, crate::vr_settings::ARC_COLUMN, None);
    let model = catalog.iter().find(|(tab, _)| Some(*tab) == arc.tab).map(|(_, e)| e).expect("the arc's tab in the catalog");
    let elsewhere: Vec<&str> = arc_ids(&arc).into_iter().filter(|id| !model.iter().any(|e| e.id == *id)).collect();
    assert_eq!(elsewhere, crate::vr_tools::guests(&h.app, "MODEL"), "the arc shows only what the catalog has under its tab, and the other tab's");
    assert!(elsewhere.iter().all(|id| catalog.iter().any(|(tab, entries)| *tab == "INSPECT" && entries.iter().any(|e| e.id == *id))));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read(dir.join("../../assets/Icons-3D/sculpted/exports/icons.json")).expect("the 3D icons' manifest");
    let models: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&manifest).expect("a map of icons");
    let list = missing_3d_list(&catalog, &models);
    let path = dir.join(MISSING_3D);
    if std::env::var_os(MISSING_3D_ENV).is_some() {
        std::fs::write(&path, &list).expect("the list written");
    }
    let kept = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(
        kept == list,
        "{} is out of date: run `{MISSING_3D_ENV}=1 cargo test -p solidcraft-ui-egui the_missing_3d_icons_list_is_current`",
        path.display()
    );
}

/// The 3D icons' models that are a tool's own (`tool_…`) are each a command's by the rule that looks
/// them up, so none is there under an id nothing asks for; and every kind of work an arc lays its
/// items out by has its model.
#[test]
fn every_own_model_is_a_tools_and_every_kind_has_one() {
    assert_eq!(crate::vr_tools::own_model("surface.extrude"), "tool_surface_extrude");
    assert_eq!(crate::vr_tools::kind_model("vr.arc_kind_face"), "kind_face");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read(dir.join("../../assets/Icons-3D/sculpted/exports/icons.json")).expect("the 3D icons' manifest");
    let models: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&manifest).expect("a map of icons");
    let known: std::collections::BTreeSet<String> =
        solidcraft_engine::command_specs().iter().map(|c| crate::vr_tools::own_model(c.id)).collect();
    let stray: Vec<&String> = models.keys().filter(|id| id.starts_with("tool_") && !known.contains(*id)).collect();
    assert!(stray.is_empty(), "models of no tool: {stray:?}");
    for (tab, laid) in crate::vr_tools::laid_arcs() {
        for (kind, tools) in laid {
            if tools.iter().any(|t| crate::vr_tools::arc_kind(tab, t).is_some()) {
                assert!(models.contains_key(crate::vr_tools::kind_model(kind)), "{tab}: {kind}");
            }
        }
    }
}

/// The tool arc's contexts (`vr_arc_contexts`): a block 20 × 10 × 5 from (−10, −5, 0) and,
/// beside it, a finished sketch of a rectangle on XY from (20, 0) to (40, 20).
fn block_and_sketch() -> Harness {
    let mut h = Harness::new();
    h.app.run("solid.box", json!({"length":20,"width":10,"height":5,"corner":[-10,-5,0],"operation":"new_body","body_name":"Block"})).unwrap();
    h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
    h.app.run("sketch.rectangle.two_point", json!({"p0": [20, 0], "p1": [40, 20]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    h.settle();
    h
}

/// Where the ray from straight above `at` is in the design, what it is over (`vr_point::hover`).
fn hover_at(h: &mut Harness, at: [f64; 3]) -> crate::vr_arc_contexts::ArcHover {
    let mut picker = crate::vr_point::RayPicker::default();
    crate::vr_point::hover(&mut h.app, &mut picker, [at[0], at[1], at[2] + 100.0], [0.0, 0.0, -1.0]);
    crate::vr_arc_contexts::ArcHover::Element(crate::vr_point::over(&h.app).cloned().expect("the ray is on something"))
}

/// The ray's Select from straight above `at` (`vr_point::select`), adding with `add`.
fn select_at(h: &mut Harness, at: [f64; 3], add: bool) {
    let mut picker = crate::vr_point::RayPicker::default();
    crate::vr_point::select(&mut h.app, &mut picker, [at[0], at[1], at[2] + 100.0], [0.0, 0.0, -1.0], 0.0, add);
}

/// A corner, an edge and a face of the block, and the sketch's profile, from above.
const CORNER: [f64; 3] = [10.0, 5.0, 5.0];
const EDGE: [f64; 3] = [0.0, 5.0, 5.0];
const FACE: [f64; 3] = [4.0, 2.0, 5.0];
const PROFILE: [f64; 3] = [30.0, 10.0, 0.0];

/// The arc's context is what a hand is on (a corner, an edge, a face, a profile, a part), which
/// wins over a selection of another kind; with nothing under a hand, the selection's (one kind's,
/// or Mixed for several); with neither, none (the tab's arc).
#[test]
fn the_arcs_context_is_what_a_hand_is_on_else_the_selection() {
    use crate::vr_arc_contexts::{ArcContext as C, ArcHover, arc_context};
    let mut h = block_and_sketch();
    assert_eq!(arc_context(&h.app, None), None, "nothing: the tab's arc");
    for (at, context) in [(CORNER, C::Corners), (EDGE, C::Edges), (FACE, C::Faces), (PROFILE, C::Profiles)] {
        let hover = hover_at(&mut h, at);
        assert_eq!(arc_context(&h.app, Some(&hover)), Some(context), "{at:?}: {hover:?}");
    }
    let part = ArcHover::Part(solidcraft_engine::Sel::Body { name: "Block".into() });
    assert_eq!(arc_context(&h.app, Some(&part)), Some(C::Parts));
    // The selection, with nothing under a hand.
    select_at(&mut h, EDGE, false);
    assert_eq!(arc_context(&h.app, None), Some(C::Edges));
    // A face under a hand wins over the edge selected.
    let face = hover_at(&mut h, FACE);
    assert_eq!(arc_context(&h.app, Some(&face)), Some(C::Faces));
    select_at(&mut h, FACE, true);
    assert_eq!(arc_context(&h.app, None), Some(C::Mixed), "an edge and a face");
    crate::viewport::select(&mut h.app, Some(solidcraft_engine::Sel::Body { name: "Block".into() }), false, false);
    assert_eq!(arc_context(&h.app, None), Some(C::Parts));
    select_at(&mut h, PROFILE, false);
    assert_eq!(arc_context(&h.app, None), Some(C::Profiles));
}

/// A tool taken from the arc opened on an edge the ray was on, not yet selected, selects it first
/// and starts with it: Fillet's dialog opens holding that edge. With another edge selected, the
/// one under the ray joins it (the selection and it); with a face selected, it takes its place.
#[test]
fn a_tool_from_an_edges_arc_starts_with_the_edge_under_the_ray() {
    use crate::vr_arc_contexts::preselect;
    let held = |h: &Harness| h.app.dialog.as_ref().map(|d| d.inputs.iter().map(|i| i.items.len()).sum::<usize>()).unwrap_or(0);
    let mut h = block_and_sketch();
    let edge = hover_at(&mut h, EDGE);
    assert!(h.app.session.selection.is_empty());
    assert!(preselect(&mut h.app, &edge));
    assert!(matches!(h.app.session.selection.as_slice(), [solidcraft_engine::Sel::Edge { .. }]), "{:?}", h.app.session.selection);
    h.app.start("solid.fillet");
    h.frames(2);
    assert_eq!(held(&h), 1, "Fillet holds the edge: {:?}", h.app.dialog.as_ref().map(|d| &d.inputs));
    assert!(!preselect(&mut h.app, &edge) || h.app.session.selection.len() <= 1, "selected already: nothing more");

    let mut h = block_and_sketch();
    select_at(&mut h, [10.0, 0.0, 5.0], false);
    let edge = hover_at(&mut h, EDGE);
    assert!(preselect(&mut h.app, &edge));
    assert_eq!(h.app.session.selection.len(), 2, "the edge selected and the one under the ray");
    h.app.start("solid.fillet");
    h.frames(2);
    assert_eq!(held(&h), 2);

    let mut h = block_and_sketch();
    select_at(&mut h, FACE, false);
    let edge = hover_at(&mut h, EDGE);
    assert!(preselect(&mut h.app, &edge));
    assert!(matches!(h.app.session.selection.as_slice(), [solidcraft_engine::Sel::Edge { .. }]), "in the face's place");
}

/// Every tool of each context's own layout is a command there is, and takes that context's
/// preselection: started with a corner, an edge, a face, the profile, the block, or an edge and a
/// face selected, it opens with them picked (or opens its sketch on the face, or does its work on
/// them). Each layout's row is short (four to eight).
#[test]
fn every_tool_of_a_contexts_own_arc_takes_its_preselection() {
    use crate::vr_arc_contexts::ArcContext as C;
    let mut refused = Vec::new();
    for context in C::ALL {
        let h = block_and_sketch();
        let stock = crate::vr_tools::stock_arc(&h.app, context.key(), crate::vr_settings::ARC_ROW, crate::vr_settings::ARC_COLUMN);
        assert!((3..=8).contains(&stock.len()), "{context:?}: {} in the row", stock.len());
        let ids: Vec<&'static str> =
            stock.iter().flat_map(|item| std::iter::once(item.id).chain(item.up.iter().copied()).chain(item.down.iter().copied())).collect();
        // The sketch's arcs take an open sketch, and its own selection (`vr_sketch_draw_tests`).
        if matches!(context, C::Sketch | C::SketchSelection) {
            continue;
        }
        for id in ids {
            let mut h = block_and_sketch();
            match context {
                C::Corners => select_at(&mut h, CORNER, false),
                C::Edges => select_at(&mut h, EDGE, false),
                C::Faces => select_at(&mut h, FACE, false),
                C::Profiles => select_at(&mut h, PROFILE, false),
                C::Parts => crate::viewport::select(&mut h.app, Some(solidcraft_engine::Sel::Body { name: "Block".into() }), false, false),
                C::Mixed => {
                    select_at(&mut h, EDGE, false);
                    select_at(&mut h, FACE, true);
                }
                C::Sketch | C::SketchSelection => {}
            }
            let before = h.app.session.selection.clone();
            assert!(!before.is_empty(), "{context:?}: something selected");
            assert_eq!(crate::vr_arc_contexts::of_selection(&before), Some(context), "{context:?}: {before:?}");
            let features = h.app.session.doc.features.len();
            let block = |h: &Harness| h.app.session.world_state().ok().is_some_and(|s| s.body("Block").is_some());
            let sketch = h.app.session.active_sketch;
            h.app.start(id);
            h.frames(3);
            let picked = h.app.dialog.as_ref().is_some_and(|d| {
                d.inputs.iter().flat_map(|i| &i.items).any(|item| before.iter().any(|s| crate::selection::same_item(s, item) || s == item))
            });
            let sketching = h.app.session.active_sketch.is_some() && h.app.session.active_sketch != sketch;
            let done = h.app.session.doc.features.len() != features || !block(&h);
            if !(picked || sketching || done) {
                refused.push(format!(
                    "{context:?} {id}: dialog {:?}",
                    h.app.dialog.as_ref().map(|d| d.inputs.iter().map(|i| i.items.clone()).collect::<Vec<_>>())
                ));
            }
        }
    }
    assert!(refused.is_empty(), "{refused:#?}");
}

/// Arranging a context's arc keeps its layout under the context's key, apart from the tabs':
/// it shows from then on, the tab's arc and the other contexts' are as they were, and settings
/// saved before the contexts (a tab's layout) load as ever. Reset of the contexts drops only
/// theirs, Reset of the tabs only theirs.
#[test]
fn a_contexts_arc_is_arranged_and_kept_on_its_own() {
    use crate::vr_arc_contexts::ArcContext as C;
    use crate::vr_settings::{ARC_COLUMN, ARC_ROW, ArcLayoutItem, VrSettings};
    let mut h = block_and_sketch();
    let own = crate::vr_tools::context_arc(&h.app, C::Edges, ARC_ROW, ARC_COLUMN, None);
    assert_eq!(own.tab, Some("@edges"));
    assert!(!own.custom && own.items.first().map(|i| i.id) == Some("solid.fillet"), "{:?}", own.items);
    let row = vec![
        ArcLayoutItem { id: "solid.chamfer".into(), up: Vec::new(), down: vec!["solid.fillet".into()] },
        ArcLayoutItem { id: "solid.shell".into(), up: Vec::new(), down: Vec::new() },
    ];
    crate::vr_tools::save_arc_layout(&mut h.app, "@edges", row, Some("solid.chamfer".into()), ARC_ROW, ARC_COLUMN);
    let mine = crate::vr_tools::context_arc(&h.app, C::Edges, ARC_ROW, ARC_COLUMN, None);
    assert!(mine.custom);
    assert_eq!(mine.items.iter().map(|i| i.id).collect::<Vec<_>>(), ["solid.chamfer", "solid.shell"], "a MODEL tool added from the palette");
    assert_eq!(mine.items[0].down, ["solid.fillet"]);
    assert!(!crate::vr_tools::context_arc(&h.app, C::Faces, ARC_ROW, ARC_COLUMN, None).custom, "the faces' own");
    assert!(!crate::vr_tools::arc_tools(&h.app, None, ARC_ROW, ARC_COLUMN, None).custom, "the tab's own");
    // Arranging offers every MODEL tool, the context's own first.
    let editing = crate::vr_tools::arc_editing(&h.app, "@edges", ARC_ROW, ARC_COLUMN);
    assert_eq!(editing.stock.first().map(|i| i.id), Some("solid.fillet"));
    assert!(editing.tools.first() == Some(&"solid.fillet") && editing.tools.contains(&"solid.extrude"), "{:?}", editing.tools);
    // Kept and read back with a tab's layout saved before the contexts.
    let mut saved = serde_json::to_value(&h.app.preferences.vr).unwrap();
    saved["tool_arcs"].as_array_mut().unwrap().push(json!({"tab": "MODEL", "row": [{"id": "solid.extrude"}], "home": "solid.extrude"}));
    let read = VrSettings::from_saved(saved).unwrap();
    assert_eq!(read.tool_arcs.iter().map(|l| l.tab.as_str()).collect::<Vec<_>>(), ["@edges", "MODEL"]);
    h.app.preferences.vr = read;
    assert!(crate::vr_tools::arc_tools(&h.app, None, ARC_ROW, ARC_COLUMN, None).custom, "the tab's arranged one");
    crate::vr_arc_contexts::reset_layouts(&mut h.app);
    assert_eq!(h.app.preferences.vr.tool_arcs.iter().map(|l| l.tab.as_str()).collect::<Vec<_>>(), ["MODEL"]);
    crate::vr_tools::save_arc_layout(
        &mut h.app,
        "@faces",
        vec![ArcLayoutItem { id: "solid.shell".into(), ..Default::default() }],
        None,
        ARC_ROW,
        ARC_COLUMN,
    );
    crate::vr_tools::reset_arc_layouts(&mut h.app);
    assert_eq!(h.app.preferences.vr.tool_arcs.iter().map(|l| l.tab.as_str()).collect::<Vec<_>>(), ["@faces"]);
}
