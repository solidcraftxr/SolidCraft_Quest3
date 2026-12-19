//! The Browser as the headset's menu at the left hand shows it (`vr_browser_menu`, docs/vr.md):
//! the groups and items are the Browser's rows, an item's eye its row's eye, its actions entries
//! of its row's menu, and selecting it a click on its row.

use crate::scenario::Harness;
use crate::vr_browser_menu::{self as menu, Deleting, Done, Entry, Kind};
use serde_json::json;
use solidcraft_engine::Sel;

/// A design with the sketch `Base` and the body `Plate` the feature `Pad` extrudes from it, a
/// box `Block` beside it and the construction plane `Shelf`.
fn design() -> Harness {
    let mut h = Harness::new();
    h.app.run("sketch.create", json!({"plane": "XY", "name": "Base"})).unwrap();
    h.app.run("sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [20, 15]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    h.app.run("solid.extrude", json!({"sketch": "Base", "distance": 10, "name": "Pad", "body_name": "Plate"})).unwrap();
    h.app
        .run("solid.box", json!({"length": 10, "width": 10, "height": 10, "corner": [40, 0, 0], "operation": "new_body", "body_name": "Block"}))
        .unwrap();
    h.app.run("construct.plane.offset", json!({"base": "XY", "offset": 20, "name": "Shelf"})).unwrap();
    h.settle();
    h
}

/// The kinds of the groups shown, in order.
fn kinds(h: &mut Harness) -> Vec<Kind> {
    menu::groups(&mut h.app).iter().map(|g| g.kind).collect()
}

/// The names of the items of `kind`, in order.
fn names(h: &mut Harness, kind: Kind) -> Vec<String> {
    menu::entries(&mut h.app, kind).into_iter().map(|e| e.label).collect()
}

/// The item of `kind` named `name`.
fn item(h: &mut Harness, kind: Kind, name: &str) -> Entry {
    menu::entries(&mut h.app, kind).into_iter().find(|e| e.label == name).unwrap_or_else(|| panic!("no {name} in {kind:?}"))
}

/// The ids of `entry`'s actions, in order.
fn action_ids(h: &Harness, entry: &Entry) -> Vec<String> {
    menu::actions(&h.app, entry).iter().map(|a| a.id().to_string()).collect()
}

/// Do the action `id` of `entry`.
fn act(h: &mut Harness, entry: &Entry, id: &str) -> Done {
    let action = menu::actions(&h.app, entry).into_iter().find(|a| a.id() == id).unwrap_or_else(|| panic!("no action {id}"));
    menu::run(&mut h.app, entry, &action)
}

/// The groups are the rows under the design in the Browser, in its order, each with what it
/// holds; a group with nothing in it is left out, as the Browser draws no folder for it.
#[test]
fn the_groups_are_the_browsers_in_its_order_and_empty_ones_are_left_out() {
    let mut empty = Harness::new();
    assert_eq!(kinds(&mut empty), [Kind::Origin], "an empty design has its Origin alone");
    assert_eq!(names(&mut empty, Kind::Origin), ["O", "X", "Y", "Z", "XY", "XZ", "YZ"]);
    let mut h = design();
    assert_eq!(kinds(&mut h), [Kind::Origin, Kind::Bodies, Kind::Sketches, Kind::Construction, Kind::Features]);
    let groups = menu::groups(&mut h.app);
    assert_eq!(groups.iter().map(|g| g.count).collect::<Vec<_>>(), [7, 2, 1, 1, 3]);
    assert_eq!(groups.iter().map(|g| g.icon).collect::<Vec<_>>(), ["origin", "body", "sketch", "construction", "feature_group"]);
    assert!(groups.iter().all(|g| !g.label.is_empty()), "each has its name");
    // The items are the Browser's own rows, in its order.
    assert_eq!(names(&mut h, Kind::Bodies), crate::browser::body_rows(&h.app));
    assert_eq!(names(&mut h, Kind::Bodies), ["Plate", "Block"]);
    assert_eq!(names(&mut h, Kind::Sketches), ["Base"]);
    assert_eq!(names(&mut h, Kind::Construction), ["Shelf"]);
    // The features in history order, without the sketches (they have their own group).
    assert_eq!(names(&mut h, Kind::Features).first().map(String::as_str), Some("Pad"));
    assert!(!names(&mut h, Kind::Features).contains(&"Base".to_string()));
    // With the history in the Browser, its rows list the sketches too.
    h.app.preferences.history_in_browser = true;
    assert_eq!(names(&mut h, Kind::Features).first().map(String::as_str), Some("Base"));
    assert_eq!(menu::groups(&mut h.app).iter().find(|g| g.kind == Kind::Features).map(|g| g.count), Some(4));
}

/// An item's first action is its eye, drawn as it stands now; doing it hides the item as its
/// row's eye does, in one undo step, and the eye and the item's state follow.
#[test]
fn an_items_eye_is_its_rows_eye() {
    let mut h = design();
    for (kind, name) in
        [(Kind::Bodies, "Block"), (Kind::Sketches, "Base"), (Kind::Construction, "Shelf"), (Kind::Origin, "XY"), (Kind::Features, "Pad")]
    {
        let entry = item(&mut h, kind, name);
        let shown = menu::state(&h.app, &entry).visible.unwrap_or_else(|| panic!("{name} has an eye"));
        let eye = &menu::actions(&h.app, &entry)[0];
        assert_eq!((eye.eye(), eye.icon), (Some(shown), if shown { "eye" } else { "eye_off" }), "{name}");
        assert!(!eye.closes, "the eye leaves the menu open, to press the next");
        let steps = h.app.session.undo.len();
        assert!(matches!(act(&mut h, &entry, "eye"), Done::Did(_)), "{name}");
        assert_eq!(menu::state(&h.app, &entry).visible, Some(!shown), "{name}: its eye turned");
        let eye = &menu::actions(&h.app, &entry)[0];
        assert_eq!((eye.eye(), eye.icon), (Some(!shown), if shown { "eye_off" } else { "eye" }), "{name}");
        assert_eq!(h.app.session.undo.len(), steps + 1, "{name}: one undo step");
        // And back.
        act(&mut h, &entry, "eye");
        assert_eq!(menu::state(&h.app, &entry).visible, Some(shown), "{name}");
    }
    // A hidden body is hidden in the design, as the Browser's own eye leaves it.
    let block = item(&mut h, Kind::Bodies, "Block");
    assert_eq!(act(&mut h, &block, "eye"), Done::Did(solidcraft_ui_text::tr("vr.did_hide").to_string()));
    assert!(!h.app.session.body_visible("Block") && h.app.session.body_visible("Plate"));
    assert_eq!(act(&mut h, &block, "eye"), Done::Did(solidcraft_ui_text::tr("vr.did_show").to_string()));
    assert!(h.app.session.body_visible("Block"));
}

/// The actions after the eye are entries of the row's own menu in the Browser that a controller
/// alone can do, in the menu's own words: nothing that asks for a name, a file or a colour, and
/// nothing the menu does not have.
#[test]
fn the_actions_are_the_browsers_menu_entries_a_controller_can_do() {
    let mut h = design();
    let cases = [
        (Kind::Bodies, "Block", vec!["eye", "ui.isolate", "ui.delete"]),
        (Kind::Sketches, "Base", vec!["eye", "ui.editSketch", "ui.delete"]),
        (Kind::Construction, "Shelf", vec!["eye", "ui.editFeature", "sketch.create", "ui.delete"]),
        (Kind::Origin, "XY", vec!["eye", "sketch.create"]),
        (Kind::Origin, "Z", vec!["eye"]),
        (Kind::Features, "Pad", vec!["eye", "ui.editFeature", "ui.editSketch", "timeline.suppress", "timeline.roll_to", "ui.delete"]),
    ];
    for (kind, name, want) in cases {
        let entry = item(&mut h, kind, name);
        assert_eq!(action_ids(&h, &entry), want, "{name}");
        // Every one is in the row's own menu, with the menu's words.
        let own = crate::context_menu::items(&h.app, &menu_target(kind, &h, name));
        for action in menu::actions(&h.app, &entry).iter().filter(|a| a.id() != "eye") {
            let entry = own.iter().find(|i| i.id == action.id()).unwrap_or_else(|| panic!("{name}: {} is not in its menu", action.id()));
            assert_eq!(action.label, solidcraft_ui_text::tr_label(&entry.label), "{name}");
            assert!(entry.enabled && !action.label.is_empty());
        }
        // Only what opens something to work in closes the menu; Delete and the switches leave it
        // open, for the next one.
        assert!(
            menu::actions(&h.app, &entry).iter().all(|a| a.closes == matches!(a.id(), "ui.editSketch" | "ui.editFeature" | "sketch.create")),
            "{name}"
        );
    }
}

/// A group's rows show one table of buttons: the eye first, then every entry of the Browser's
/// menus any of its items can do, in the headset's order. Each item's own buttons are among the
/// columns in that order, so one without a column's button has an empty place there.
#[test]
fn a_groups_buttons_stand_in_the_same_columns_for_every_row() {
    let mut h = design();
    let columns = |h: &mut Harness, kind: Kind| {
        let entries = menu::entries(&mut h.app, kind);
        menu::columns(&h.app, &entries)
    };
    let ids = |h: &mut Harness, kind: Kind| columns(h, kind).iter().map(|c| c.id).collect::<Vec<_>>();
    // The origin's planes offer Create Sketch; its point and its axes have an empty place there.
    assert_eq!(ids(&mut h, Kind::Origin), ["eye", "sketch.create"]);
    assert_eq!(columns(&mut h, Kind::Origin).iter().map(|c| c.icon).collect::<Vec<_>>(), ["eye", "sketch"], "an empty place shows its column's icon");
    assert_eq!(ids(&mut h, Kind::Bodies), ["eye", "ui.isolate", "ui.delete"]);
    assert_eq!(ids(&mut h, Kind::Sketches), ["eye", "ui.editSketch", "ui.delete"]);
    for kind in kinds(&mut h) {
        let entries = menu::entries(&mut h.app, kind);
        let columns = ids(&mut h, kind);
        let mut used = vec![false; columns.len()];
        for entry in &entries {
            // Its buttons, in the columns' order.
            let mut from = 0;
            for id in action_ids(&h, entry) {
                let at = from
                    + columns[from..]
                        .iter()
                        .position(|c| *c == id)
                        .unwrap_or_else(|| panic!("{kind:?}: {} has {id}, which has no column after {from}", entry.label));
                used[at] = true;
                from = at + 1;
            }
        }
        assert!(used.iter().all(|used| *used), "{kind:?}: a column no item has in {columns:?}");
        assert_eq!(columns.first().copied(), Some("eye"), "{kind:?}: the eye first");
    }
    assert!(menu::columns(&h.app, &[]).is_empty(), "no items, no columns");
}

/// The Browser's menu target of the item `name` of `kind` in [`design`].
fn menu_target(kind: Kind, h: &Harness, name: &str) -> crate::context_menu::Target {
    use crate::context_menu::Target;
    let id = || h.app.session.doc.find_feature(name).map(|f| f.id).unwrap_or_default();
    match kind {
        Kind::Bodies => Target::Body { name: name.into() },
        Kind::Sketches => Target::Sketch { id: id() },
        Kind::Construction => Target::Plane { id: id() },
        Kind::Origin if name.len() == 2 => Target::OriginPlane { name: name.into() },
        Kind::Origin => Target::OriginAxis { name: name.into() },
        _ => Target::Feature { id: id() },
    }
}

/// An item accepted in the list is selected as a plain click on its row in the Browser selects
/// it: alone, in place of what was selected.
#[test]
fn accepting_an_item_selects_it_as_a_click_on_its_row() {
    let mut h = design();
    let block = item(&mut h, Kind::Bodies, "Block");
    assert!(!menu::state(&h.app, &block).selected);
    let said = menu::select(&mut h.app, &block);
    assert!(said.contains("Block"), "{said}");
    assert_eq!(h.app.session.selection, vec![Sel::Body { name: "Block".into() }]);
    assert!(menu::state(&h.app, &block).selected);
    let plate = item(&mut h, Kind::Bodies, "Plate");
    menu::select(&mut h.app, &plate);
    assert_eq!(h.app.session.selection, vec![Sel::Body { name: "Plate".into() }], "in place of the one before");
    let base = h.app.session.doc.find_feature("Base").unwrap().id;
    let sketch = item(&mut h, Kind::Sketches, "Base");
    menu::select(&mut h.app, &sketch);
    assert_eq!(h.app.session.selection, vec![Sel::Feature { id: base }]);
    let pad = h.app.session.doc.find_feature("Pad").unwrap().id;
    let feature = item(&mut h, Kind::Features, "Pad");
    menu::select(&mut h.app, &feature);
    assert_eq!(h.app.session.selection, vec![Sel::Feature { id: pad }]);
    assert!(menu::state(&h.app, &feature).selected);
    let plane = item(&mut h, Kind::Origin, "XZ");
    menu::select(&mut h.app, &plane);
    assert_eq!(h.app.session.selection, vec![Sel::Plane { name: "XZ".into(), feature: None }]);
    let shelf = item(&mut h, Kind::Construction, "Shelf");
    menu::select(&mut h.app, &shelf);
    assert_eq!(h.app.session.selection.len(), 1);
    assert!(menu::state(&h.app, &shelf).selected, "{:?}", h.app.session.selection);
}

/// Edit opens the sketch, or the feature's dialog, as the Browser's menu does; Isolate shows
/// the body alone; Suppress turns the feature off and its words into Unsuppress.
#[test]
fn edit_isolate_and_suppress_do_what_the_browsers_menu_does() {
    let mut h = design();
    let base = h.app.session.doc.find_feature("Base").unwrap().id;
    let sketch = item(&mut h, Kind::Sketches, "Base");
    assert!(matches!(act(&mut h, &sketch, "ui.editSketch"), Done::Did(_)));
    assert_eq!(h.app.session.active_sketch, Some(base), "the sketch is open");
    // Open, it cannot be opened again: the entry the menu greys is left out.
    assert!(!action_ids(&h, &sketch).contains(&"ui.editSketch".to_string()));
    h.app.finish_sketch();
    h.settle();
    let block = item(&mut h, Kind::Bodies, "Block");
    assert!(matches!(act(&mut h, &block, "ui.isolate"), Done::Did(_)));
    assert!(h.app.session.body_visible("Block") && !h.app.session.body_visible("Plate"), "Block alone");
    h.app.start("edit.undo");
    h.settle();
    let pad = item(&mut h, Kind::Features, "Pad");
    let words = |h: &Harness, pad: &Entry| menu::actions(&h.app, pad).into_iter().find(|a| a.id() == "timeline.suppress").map(|a| a.label);
    let before = words(&h, &pad);
    assert!(matches!(act(&mut h, &pad, "timeline.suppress"), Done::Did(_)));
    for _ in 0..500 {
        if h.app.deferred.is_none() && h.app.deferred_queue.is_empty() {
            break;
        }
        h.frame();
    }
    assert!(h.app.session.doc.find_feature("Pad").is_some_and(|f| f.suppressed));
    let pad = item(&mut h, Kind::Features, "Pad");
    assert!(pad.dim, "a suppressed feature is drawn faint");
    assert_ne!(words(&h, &pad), before, "Suppress became Unsuppress");
    // Edit Feature opens the feature's dialog.
    let shelf = item(&mut h, Kind::Construction, "Shelf");
    assert!(matches!(act(&mut h, &shelf, "ui.editFeature"), Done::Did(_)));
    assert!(h.app.dialog.as_ref().is_some_and(|d| d.editing.is_some()), "the plane's dialog, editing it");
}

/// Delete goes at once where nothing else goes with it; where it takes other features with it
/// it asks, in the headset's own words, and is done or kept as the answer says.
#[test]
fn a_delete_that_takes_others_with_it_asks_first() {
    let mut h = design();
    let shelf = item(&mut h, Kind::Construction, "Shelf");
    assert_eq!(act(&mut h, &shelf, "ui.delete"), Done::Did(solidcraft_ui_text::tr("vr.sketch_deleted").to_string()));
    assert_eq!(menu::deleting(&h.app), Deleting::No);
    assert!(names(&mut h, Kind::Construction).is_empty(), "the plane is gone");
    // A body goes with the feature that made it.
    let block = item(&mut h, Kind::Bodies, "Block");
    if act(&mut h, &block, "ui.delete") == Done::Asked {
        assert!(menu::answer_delete(&mut h.app, true));
    }
    assert_eq!(names(&mut h, Kind::Bodies), ["Plate"], "the box is gone");
    // The sketch the Pad is extruded from: the Pad would go with it.
    let sketch = item(&mut h, Kind::Sketches, "Base");
    assert_eq!(act(&mut h, &sketch, "ui.delete"), Done::Asked);
    let Deleting::Asks(question) = menu::deleting(&h.app) else { panic!("it asks: {:?}", menu::deleting(&h.app)) };
    assert!(question.contains("Pad"), "{question}");
    assert!(menu::answer_delete(&mut h.app, false), "kept");
    assert_eq!((menu::deleting(&h.app), names(&mut h, Kind::Sketches)), (Deleting::No, vec!["Base".to_string()]));
    assert!(!menu::answer_delete(&mut h.app, true), "nothing waits any more");
    assert_eq!(act(&mut h, &sketch, "ui.delete"), Done::Asked);
    assert!(menu::answer_delete(&mut h.app, true));
    assert!(names(&mut h, Kind::Sketches).is_empty() && names(&mut h, Kind::Bodies).is_empty(), "the sketch and what it made are gone");
    assert!(!kinds(&mut h).contains(&Kind::Sketches), "and its group with it");
}

/// The item the hand is on is lit in the design as its row under the pointer lights it: a
/// body, a feature, a plane; another item takes its place, and none puts it out. What others
/// lit stays.
#[test]
fn the_item_under_the_hand_is_lit_in_the_design() {
    let mut h = design();
    h.app.viewport.hover_bodies = vec!["Elsewhere".into()];
    let mut lit = menu::Lit::default();
    let block = item(&mut h, Kind::Bodies, "Block");
    menu::light(&mut h.app, &mut lit, Some(&block));
    assert_eq!(h.app.viewport.hover_bodies, ["Elsewhere", "Block"]);
    let pad = h.app.session.doc.find_feature("Pad").unwrap().id;
    let feature = item(&mut h, Kind::Features, "Pad");
    menu::light(&mut h.app, &mut lit, Some(&feature));
    assert_eq!((h.app.viewport.hover_bodies.clone(), h.app.viewport.hover_feature), (vec!["Elsewhere".to_string()], Some(pad)));
    // The window's panels may put a feature out that they did not light: it is lit again.
    h.app.viewport.hover_feature = None;
    menu::light(&mut h.app, &mut lit, Some(&feature));
    assert_eq!(h.app.viewport.hover_feature, Some(pad));
    let plane = item(&mut h, Kind::Origin, "YZ");
    menu::light(&mut h.app, &mut lit, Some(&plane));
    assert_eq!((h.app.viewport.hover_feature, h.app.viewport.hover_plane.as_deref()), (None, Some("YZ")));
    menu::light(&mut h.app, &mut lit, None);
    assert_eq!((h.app.viewport.hover_plane.clone(), h.app.viewport.hover_bodies.clone()), (None, vec!["Elsewhere".to_string()]));
}

/// The placements under the design are a group of their own, each with its eye, selected as a
/// click on its row selects it, and isolated and activated from its row's menu.
#[test]
fn the_designs_placements_are_listed_with_their_rows_eye_and_menu() {
    let mut h = Harness::new();
    h.app.run("solid.box", json!({"length": 10, "width": 10, "height": 10, "body_name": "Top"})).unwrap();
    let part = h.app.run("component.create", json!({"name": "Part"})).unwrap()["occurrence"].as_u64().unwrap();
    h.app.run("solid.box", json!({"length": 10, "width": 10, "height": 10, "corner": [20, 0, 0], "body_name": "Inner"})).unwrap();
    h.app.run("component.activate", json!({"component": 0})).unwrap();
    h.settle();
    assert_eq!(kinds(&mut h).last(), Some(&Kind::Components));
    let placed = menu::entries(&mut h.app, Kind::Components);
    assert_eq!(placed.len(), 1);
    let entry = &placed[0];
    assert_eq!((entry.key.as_str(), entry.icon), (format!("o:{part}").as_str(), "component"));
    assert_eq!(names(&mut h, Kind::Bodies), ["Top"], "the design's own bodies only");
    let ids = action_ids(&h, entry);
    assert_eq!(ids.first().map(String::as_str), Some("eye"));
    assert!(
        ids.contains(&"ui.isolateOccurrence".to_string()) && ids.contains(&"ui.activate".to_string()) && ids.contains(&"ui.delete".to_string()),
        "{ids:?}"
    );
    assert!(!ids.iter().any(|id| id == "ui.rename" || id == "ui.export"), "{ids:?}");
    assert!(matches!(act(&mut h, entry, "eye"), Done::Did(_)));
    assert!(h.app.session.occurrence_hidden(&[part]) && menu::state(&h.app, entry).visible == Some(false));
    act(&mut h, entry, "eye");
    menu::select(&mut h.app, entry);
    assert_eq!(h.app.session.selection, vec![Sel::Occurrence { path: vec![part] }]);
    let mut lit = menu::Lit::default();
    menu::light(&mut h.app, &mut lit, Some(entry));
    assert_eq!(h.app.viewport.hover_bodies, h.app.session.occurrence_bodies(&[part], true).unwrap());
}
