//! VR settings (`vr_settings`, docs/vr.md): the defaults are the documented buttons and ways of
//! working, a settings file can hold anything and is made sane, older layouts migrate once, and
//! saved settings keep loading.

use crate::vr_settings::*;
use serde_json::json;

/// A field of [`VrSettings`] that holds a number, to change it in a table of tests.
type Field = fn(&mut VrSettings) -> &mut f32;

/// Every number of the settings with its name and the range `sane` keeps it in.
fn numbers() -> [(&'static str, Field, f32, f32); 20] {
    [
        ("menu_bubble", |s| &mut s.menu_bubble, 0.015, 0.15),
        ("stick_label_gap", |s| &mut s.stick_label_gap, 0.0, 0.15),
        ("stick_label_lift", |s| &mut s.stick_label_lift, -0.05, 0.1),
        ("sign_size", |s| &mut s.sign_size, 0.3, 3.0),
        ("fade", |s| &mut s.fade, 0.05, 1.0),
        ("belt_curve", |s| &mut s.belt_curve, 0.2, 5.0),
        ("grid", |s| &mut s.grid, 0.0, 1.0),
        ("horizon", |s| &mut s.horizon, 0.0, 1.0),
        ("grid_reach", |s| &mut s.grid_reach, 1.0, 100.0),
        ("browser_height", |s| &mut s.browser_height, 0.1, 1.0),
        ("browser_width", |s| &mut s.browser_width, 200.0, 600.0),
        ("ray_length", |s| &mut s.ray_length, 0.3, 20.0),
        ("haptics", |s| &mut s.haptics, 0.0, 2.0),
        ("first_distance", |s| &mut s.first_distance, 0.2, 5.0),
        ("first_size", |s| &mut s.first_size, 0.05, 5.0),
        ("first_drop", |s| &mut s.first_drop, -1.0, 1.5),
        ("push_speed", |s| &mut s.push_speed, 0.05, 5.0),
        ("belt_drop", |s| &mut s.belt_drop, 0.2, 1.2),
        ("belt_distance", |s| &mut s.belt_distance, 0.1, 1.0),
        ("select_reach", |s| &mut s.select_reach, 0.5, 3.0),
    ]
}

/// `left` on the left hand, `right` on the right.
fn binding(left: &[Input], right: &[Input]) -> Binding {
    Binding { left: left.to_vec(), right: right.to_vec() }
}

/// Settings unlike the defaults in every kind of field, at the current layout.
fn customised() -> VrSettings {
    VrSettings {
        select: binding(&[Input::Primary], &[Input::Trigger, Input::StickClick]),
        grab: binding(&[Input::Trigger], &[]),
        undo: binding(&[], &[Input::Primary]),
        stick: StickAction::UndoRedo,
        two_hands: TwoHands::Lead,
        scale_readout: ScaleReadout::Never,
        browser_side: BrowserSide::Above,
        grid: 0.25,
        belt_drop: 0.9,
        belt_distance: 0.8,
        ray_length: 7.5,
        number_scrub: false,
        ..VrSettings::default()
    }
}

/// The buttons out of the box are the table in docs/vr.md: the trigger selects and the grip
/// grabs on both hands, the right A confirms the open dialog and otherwise holds the tool arc,
/// the right B goes back, the left Y undoes, the left X does nothing (Redo has no button of its
/// own: the belt has it), no action is on either menu button (the left one is the Browser
/// menu's own), and the stick is left to what the hands do.
#[test]
fn the_default_buttons_are_the_ones_docs_vr_lists() {
    let d = VrSettings::default();
    assert_eq!(d.select, binding(&[Input::Trigger], &[Input::Trigger]));
    assert_eq!(d.grab, binding(&[Input::Grip], &[Input::Grip]));
    assert_eq!(d.tool_arc, binding(&[], &[Input::Primary]));
    assert_eq!(d.confirm, binding(&[], &[Input::Primary]));
    assert_eq!(d.back, binding(&[], &[Input::Secondary]));
    assert_eq!(d.undo, binding(&[Input::Secondary], &[]), "Undo on the left Y");
    assert!(d.redo.is_empty(), "Redo has no button of its own");
    assert!(d.put_back.is_empty() && d.section.is_empty(), "Put back and Section have no button of their own");
    // The left X is free, and the left Y only Undo's: no other action reads them, nor any other
    // of the left hand's inputs but its trigger and grip. Neither menu button is any action's.
    let all = [&d.select, &d.grab, &d.tool_arc, &d.confirm, &d.back, &d.put_back, &d.section, &d.undo, &d.redo];
    for input in [Input::Primary, Input::StickClick, Input::Menu] {
        assert!(all.iter().all(|b| !b.reads(0, input)), "the left {input:?} is free");
    }
    assert!(all.iter().all(|b| !b.reads(1, Input::Menu)), "the right menu button does nothing");
    assert_eq!(all.iter().filter(|b| b.reads(0, Input::Secondary)).count(), 1, "the left Y starts one thing");
    assert_eq!(d.stick, StickAction::Nothing);
    assert_eq!(d.layout, LAYOUT, "fresh settings are for the current layout");
}

/// Holding, both hands, the belt and the look out of the box are as docs/vr.md describes them:
/// both hands equal, the belt unlocked, no labels beside the sticks, the scale shown while
/// scaling, the Browser left of the belt, joints drawn, no passthrough, the model 0.6 m off and
/// 0.4 m across, both controllers where the VR software puts them, and numbers changed by moving
/// the hand (on in settings saved before it too).
#[test]
fn the_default_ways_of_working_are_the_documented_ones() {
    let d = VrSettings::default();
    assert!(d.number_scrub);
    assert!(VrSettings::from_saved(serde_json::json!({"grid": 0.5})).is_ok_and(|s| s.number_scrub), "missing: on");
    assert!(VrSettings::from_saved(serde_json::json!({"number_scrub": false})).is_ok_and(|s| !s.number_scrub), "kept off");
    // Handles on the model: on out of the box and in settings saved before them, kept off when
    // turned off.
    assert!(d.handles);
    assert!(VrSettings::from_saved(serde_json::json!({"grid": 0.5})).is_ok_and(|s| s.handles), "missing: on");
    assert!(VrSettings::from_saved(serde_json::json!({"handles": false})).is_ok_and(|s| !s.handles), "kept off");
    assert_eq!(d.two_hands, TwoHands::Equal);
    assert!(!d.stick_labels && d.snap_real_size);
    // The belt unlocked, also in settings saved before its lock; a lock is kept.
    assert!(!d.belt_locked);
    assert!(VrSettings::from_saved(serde_json::json!({"grid": 0.5})).is_ok_and(|s| !s.belt_locked), "missing: unlocked");
    assert!(VrSettings::from_saved(serde_json::json!({"belt_locked": true})).is_ok_and(|s| s.belt_locked), "kept locked");
    assert_eq!(d.controllers, [ControllerFit::NONE; 2]);
    assert_eq!(ControllerFit::default(), ControllerFit::NONE);
    assert_eq!(ControllerFit::NONE.scale, 1.0);
    assert_eq!(d.scale_readout, ScaleReadout::WhileScaling);
    assert_eq!(d.browser_side, BrowserSide::Left);
    assert!(d.belt && d.joints && !d.passthrough);
    assert_eq!((d.first_distance, d.first_size), (0.6, 0.4));
}

/// The defaults are already sane: `sane` changes nothing in them, so every default number lies
/// in its range.
#[test]
fn the_defaults_are_left_as_they_are_by_sane() {
    assert_eq!(VrSettings::default().sane(), VrSettings::default());
}

/// A number that is not one (NaN, either infinity) from a settings file is the default again,
/// for every number of the settings.
#[test]
fn sane_puts_numbers_that_are_not_numbers_back_to_their_defaults() {
    let d = VrSettings::default();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for (name, field, _, _) in numbers() {
            let mut s = VrSettings::default();
            *field(&mut s) = bad;
            let mut want = d.clone();
            assert_eq!(*field(&mut s.sane()), *field(&mut want), "{name} = {bad}");
        }
    }
}

/// Huge, negative and tiny numbers are kept to each number's range: below it is its start, above
/// it its end.
#[test]
fn sane_clamps_out_of_range_numbers_into_their_ranges() {
    for (name, field, lo, hi) in numbers() {
        for (bad, want) in [(1e30, hi), (f32::MAX, hi), (-1e30, lo), (f32::MIN, lo), (lo - 1.0, lo), (hi + 1.0, hi)] {
            let mut s = VrSettings::default();
            *field(&mut s) = bad;
            assert_eq!(*field(&mut s.sane()), want, "{name} = {bad}");
        }
        let mut s = VrSettings::default();
        *field(&mut s) = hi;
        assert_eq!(*field(&mut s.sane()), hi, "{name}'s own end is kept");
    }
}

/// The Browser's width is a whole number of points.
#[test]
fn sane_rounds_the_browsers_width_to_whole_points() {
    let s = VrSettings { browser_width: 333.6, ..VrSettings::default() };
    assert_eq!(s.sane().browser_width, 334.0);
}

/// A hand-edited file that repeats an input many times on a hand keeps each input once, in the
/// order it first came, on each hand of each action.
#[test]
fn sane_keeps_each_input_once_on_each_hand() {
    let mut many = Vec::new();
    for _ in 0..10_000 {
        many.extend([Input::Grip, Input::Trigger, Input::Grip]);
    }
    let s = VrSettings { select: binding(&many, &[Input::Menu, Input::Menu]), section: binding(&[], &many), ..VrSettings::default() }.sane();
    assert_eq!(s.select, binding(&[Input::Grip, Input::Trigger], &[Input::Menu]));
    assert_eq!(s.section, binding(&[], &[Input::Grip, Input::Trigger]));
}

/// What `sane` has no range for (choices, switches, the layout) is kept as it is.
#[test]
fn sane_leaves_choices_and_switches_alone() {
    let s = customised();
    assert_eq!(s.sane(), s);
}

/// Settings of the current layout are not migrated: whatever the user chose stays.
#[test]
fn migrate_leaves_the_current_layout_alone() {
    let mut s = customised();
    s.migrate();
    assert_eq!(s, customised());
}

/// Settings saved by a newer SolidCraft (a layout after this one) are left as they are, layout
/// number included, so going back to the newer version finds them unchanged.
#[test]
fn migrate_leaves_a_layout_from_a_newer_version_alone() {
    for layout in [LAYOUT + 1, 99, u32::MAX] {
        let mut s = VrSettings { layout, ..customised() };
        s.migrate();
        assert_eq!(s, VrSettings { layout, ..customised() }, "layout {layout}");
    }
}

/// Layout 3 settings get layout 4's change (both hands equal), layout 5's tool arc and layout
/// 8's Confirm, both here on no input: the user put Undo on the right A. Back gets the right B,
/// which is free, and Undo the left Y as well (layout 10), which is free too. The belt and the
/// buttons the user set stay.
#[test]
fn layout_3_gets_the_two_hands_default_and_keeps_its_buttons() {
    let mut s = VrSettings { layout: 3, ..customised() };
    s.migrate();
    let undo = binding(&[Input::Secondary], &[Input::Primary]);
    assert_eq!(s, VrSettings { two_hands: TwoHands::Equal, tool_arc: Binding::default(), confirm: Binding::default(), undo, ..customised() });
    assert_eq!(s.back, binding(&[], &[Input::Secondary]));
}

/// Layout 2 settings also get layout 3's belt place (higher and further out); the buttons stay.
#[test]
fn layout_2_also_gets_the_belts_new_place() {
    let d = VrSettings::default();
    let mut s = VrSettings { layout: 2, ..customised() };
    s.migrate();
    let want = VrSettings {
        two_hands: d.two_hands,
        belt_drop: d.belt_drop,
        belt_distance: d.belt_distance,
        tool_arc: Binding::default(),
        confirm: Binding::default(),
        undo: binding(&[Input::Secondary], &[Input::Primary]),
        ..customised()
    };
    assert_eq!(s, want);
}

/// Layouts 0 (settings saved before there was a layout) and 1 get the buttons and the stick of
/// this layout, everything else they hold is kept, and only once: a button changed afterwards
/// stays.
#[test]
fn layouts_0_and_1_get_the_buttons_and_stick_once() {
    let d = VrSettings::default();
    for layout in [0, 1] {
        let mut s = VrSettings { layout, ..customised() };
        s.migrate();
        let want = VrSettings {
            select: d.select.clone(),
            grab: d.grab.clone(),
            put_back: d.put_back.clone(),
            section: d.section.clone(),
            undo: d.undo.clone(),
            redo: d.redo.clone(),
            stick: d.stick,
            two_hands: d.two_hands,
            belt_drop: d.belt_drop,
            belt_distance: d.belt_distance,
            ..customised()
        };
        assert_eq!(s, want, "layout {layout}");
        s.select = binding(&[Input::Menu], &[]);
        s.migrate();
        assert_eq!(s.select, binding(&[Input::Menu], &[]), "layout {layout}: migrated once");
    }
}

/// The inputs of `s` that start two things, as "input on hand: the actions". Confirm and the
/// tool arc on one input are one thing: the press confirms while a dialog waits for OK and opens
/// the arc otherwise, never both.
fn starting_two_things(s: &VrSettings) -> Vec<String> {
    let all = [
        ("select", &s.select),
        ("grab", &s.grab),
        ("tool_arc", &s.tool_arc),
        ("confirm", &s.confirm),
        ("back", &s.back),
        ("put_back", &s.put_back),
        ("section", &s.section),
        ("undo", &s.undo),
        ("redo", &s.redo),
    ];
    let mut out = Vec::new();
    for hand in 0..2 {
        for input in Input::ALL {
            let doing: Vec<&str> = all.iter().filter(|(_, b)| b.reads(hand, input)).map(|(name, _)| *name).collect();
            if doing.len() > 1 && doing != ["tool_arc", "confirm"] {
                out.push(format!("{input:?} on hand {hand}: {doing:?}"));
            }
        }
    }
    out
}

/// The tool arc is on the right A out of the box, and no input on either hand does two things
/// in the defaults: one press never starts the arc and something else. Confirm is on the arc's
/// button, which is one thing at a time (a dialog's OK while one waits, the arc otherwise), and
/// Back has the right B to itself.
#[test]
fn the_tool_arc_is_on_the_right_a_and_no_default_input_does_two_things() {
    let d = VrSettings::default();
    assert!(d.tool_arc.reads(1, Input::Primary) && d.tool_arc.on(0).is_empty());
    assert_eq!(d.confirm, d.tool_arc, "Confirm on the arc's button");
    assert_eq!(starting_two_things(&d), Vec::<String>::new());
    // The check itself: Back put on the arc's button would start two things.
    let clash = VrSettings { back: binding(&[], &[Input::Primary]), ..VrSettings::default() };
    assert_eq!(starting_two_things(&clash).len(), 1, "{:?}", starting_two_things(&clash));
}

/// The settings as a SolidCraft of `layout` (5, 6 or 7) saved its defaults: the ring menu (gone
/// since) on the right B and both menu buttons, and no Confirm or Back yet.
fn saved_before_confirm(layout: u32) -> serde_json::Value {
    let mut saved = serde_json::to_value(VrSettings::default()).unwrap();
    let o = saved.as_object_mut().unwrap();
    o.insert("layout".into(), json!(layout));
    o.insert("menu".into(), json!({"left": ["menu"], "right": ["secondary", "menu"]}));
    o.insert("undo".into(), json!({"left": ["primary"], "right": []}));
    o.insert("redo".into(), json!({"left": ["secondary"], "right": []}));
    o.remove("confirm");
    o.remove("back");
    saved
}

/// The settings as layout 8 saved its defaults: Confirm and Back there, and Undo and Redo still on
/// the left X and Y.
fn saved_at_layout_8() -> serde_json::Value {
    let mut saved = serde_json::to_value(VrSettings::default()).unwrap();
    let o = saved.as_object_mut().unwrap();
    o.insert("layout".into(), json!(8));
    o.insert("undo".into(), json!({"left": ["primary"], "right": []}));
    o.insert("redo".into(), json!({"left": ["secondary"], "right": []}));
    saved
}

/// Settings saved with the old defaults (layout 8, and the layouts before it) lose Undo on the
/// left X and Redo on the left Y, once (layout 9), then get Undo on the left Y (layout 10), and
/// end as fresh settings do. An Undo or Redo the user changed on the left hand is kept as saved,
/// and so is whatever they have on the right hand. Put back on X and Y afterwards, they stay.
#[test]
fn layout_9_takes_undo_and_redo_off_the_left_x_and_y() {
    let read = VrSettings::from_saved(saved_at_layout_8()).unwrap();
    assert_eq!(read, VrSettings::default(), "layout 8: as fresh settings");
    let x = binding(&[Input::Primary], &[]);
    let y = binding(&[Input::Secondary], &[]);
    assert!(read.undo == y && read.redo.is_empty());
    assert_eq!(crate::prefs::lenient(&json!({"vr": saved_at_layout_8()})).vr, VrSettings::default(), "through the preferences too");
    for layout in [5, 6, 7] {
        let read = VrSettings::from_saved(saved_before_confirm(layout)).unwrap();
        assert!(read.undo == y && read.redo.is_empty(), "layout {layout}");
    }
    // What was saved over layout 8's defaults, then Undo and Redo as read.
    let cases = [
        // The right hand's own are kept; the left's old default goes, and the free Y undoes.
        (json!({"undo": {"left": ["primary"], "right": ["stick_click"]}}), binding(&[Input::Secondary], &[Input::StickClick]), Binding::default()),
        // Swapped by the user: both kept.
        (json!({"undo": {"left": ["secondary"]}, "redo": {"left": ["primary"]}}), y.clone(), x.clone()),
        // More than the old default on the left hand: the user's, kept whole, and the free Y.
        (
            json!({"undo": {"left": ["primary", "stick_click"]}}),
            binding(&[Input::Primary, Input::StickClick, Input::Secondary], &[]),
            Binding::default(),
        ),
        // Undo taken off by the user, Redo left at the old default: the Y, free, undoes.
        (json!({"undo": {}}), y.clone(), Binding::default()),
        // Redo moved to the left stick's click.
        (json!({"redo": {"left": ["stick_click"]}}), y.clone(), binding(&[Input::StickClick], &[])),
    ];
    for (changes, undo, redo) in &cases {
        for saved in [with(saved_at_layout_8(), changes.clone()), with(saved_before_confirm(7), changes.clone())] {
            let read = VrSettings::from_saved(saved).unwrap();
            assert_eq!((&read.undo, &read.redo), (undo, redo), "{changes}");
            assert_eq!(read.layout, LAYOUT, "{changes}");
            assert_eq!(VrSettings::from_saved(serde_json::to_value(&read).unwrap()).unwrap(), read, "{changes}: migrated once");
        }
    }
    let again = VrSettings { undo: x, redo: y, ..VrSettings::default() };
    assert_eq!(VrSettings::from_saved(serde_json::to_value(&again).unwrap()).unwrap(), again, "saved at this layout: the user's own, kept");
    const { assert!(LAYOUT >= 9) };
}

/// Settings saved at layout 9 get Undo on the left Y, once, where no action has that button on
/// the left hand; one the user bound there (Redo, Back, Undo itself) keeps it, and nothing else
/// of theirs changes. A ring menu saved on it (gone since) is passed over. The left X stays free.
#[test]
fn layout_10_puts_undo_on_the_left_y_where_it_is_free() {
    let at_9 = |changes: serde_json::Value| {
        let mut saved = serde_json::to_value(VrSettings { undo: Binding::default(), ..VrSettings::default() }).unwrap();
        if let Some(o) = saved.as_object_mut() {
            o.insert("layout".into(), json!(9));
        }
        VrSettings::from_saved(with(saved, changes)).unwrap()
    };
    let y = binding(&[Input::Secondary], &[]);
    assert_eq!(at_9(json!({})), VrSettings::default(), "the old defaults: as fresh settings");
    assert_eq!(at_9(json!({"undo": {"right": ["stick_click"]}})).undo, binding(&[Input::Secondary], &[Input::StickClick]), "added to the user's own");
    let redo = at_9(json!({"redo": {"left": ["secondary"]}}));
    assert_eq!((redo.undo, redo.redo), (Binding::default(), y.clone()), "the user's Redo keeps the Y");
    assert!(at_9(json!({"back": {"left": ["secondary"], "right": ["secondary"]}})).undo.is_empty(), "the user's Back keeps it");
    assert_eq!(at_9(json!({"menu": {"left": ["menu", "secondary"], "right": ["menu"]}})).undo, y, "the ring menu's saved inputs: passed over");
    assert_eq!(at_9(json!({"undo": {"left": ["secondary"]}})).undo, y, "already there: once");
    for read in [at_9(json!({})), at_9(json!({"redo": {"left": ["secondary"]}}))] {
        assert_eq!(read.layout, LAYOUT);
        assert_eq!(VrSettings::from_saved(serde_json::to_value(&read).unwrap()).unwrap(), read, "migrated once");
        assert!(!read.undo.reads(0, Input::Primary) && !read.redo.reads(0, Input::Primary), "the left X free");
    }
    let mine = VrSettings { undo: Binding::default(), ..VrSettings::default() };
    assert_eq!(VrSettings::from_saved(serde_json::to_value(&mine).unwrap()).unwrap(), mine, "taken off at this layout: kept off");
    const { assert!(LAYOUT >= 10) };
}

/// `saved` with `changes` (a map of settings) over it.
fn with(mut saved: serde_json::Value, changes: serde_json::Value) -> serde_json::Value {
    let o = saved.as_object_mut().unwrap();
    for (key, value) in changes.as_object().unwrap() {
        o.insert(key.clone(), value.clone());
    }
    saved
}

/// Settings saved with the defaults of layouts 5, 6 and 7 (the ring menu, gone since, on the
/// right B) end as fresh settings do: Confirm is on the right A with the tool arc, Back on the
/// right B, and no input starts two things. Through the preferences too, and only once: Back
/// taken off afterwards stays off.
#[test]
fn layout_8_adds_confirm_and_back_where_the_ring_menu_was() {
    for layout in [5, 6, 7] {
        let read = VrSettings::from_saved(saved_before_confirm(layout)).unwrap();
        assert_eq!(read, VrSettings::default(), "layout {layout}: as fresh settings");
        assert_eq!((&read.confirm, &read.back), (&binding(&[], &[Input::Primary]), &binding(&[], &[Input::Secondary])), "layout {layout}");
        assert_eq!(starting_two_things(&read), Vec::<String>::new(), "layout {layout}");
        let read = crate::prefs::lenient(&json!({"vr": saved_before_confirm(layout)})).vr;
        assert_eq!(read, VrSettings::default(), "layout {layout}: through the preferences too");
        // Whatever the ring menu's saved inputs were, they are passed over: B goes back.
        for menu in [json!({"left": ["stick_click"], "right": ["secondary", "menu"]}), json!({"right": ["secondary"]}), json!({})] {
            let read = VrSettings::from_saved(with(saved_before_confirm(layout), json!({ "menu": menu }))).unwrap();
            assert_eq!(read, VrSettings::default(), "layout {layout}: {menu}");
        }
    }
    let again = VrSettings { back: Binding::default(), ..VrSettings::default() };
    let read = VrSettings::from_saved(serde_json::to_value(&again).unwrap()).unwrap();
    assert_eq!(read, again, "saved at this layout: the user's own, kept");
    const { assert!(LAYOUT >= 8) };
}

/// The layout-8 migration gives Confirm and Back only the inputs nothing else has on that hand
/// (none, where their button is taken: Preferences can give them one), so no input starts two
/// things, from layouts 5, 6 and 7 alike.
#[test]
fn layout_8_gives_confirm_and_back_only_free_buttons() {
    let a = binding(&[], &[Input::Primary]);
    let b = binding(&[], &[Input::Secondary]);
    let none = Binding::default();
    // What was saved over the old defaults, then Confirm and Back as read.
    let cases = [
        // The user's Redo on the right B: Redo keeps it, Back gets no button.
        (json!({"redo": {"right": ["secondary"]}}), a.clone(), none.clone()),
        // The user's Undo on the right A, the arc moved to the stick's click: no Confirm.
        (json!({"undo": {"right": ["primary"]}, "tool_arc": {"right": ["stick_click"]}}), none.clone(), b.clone()),
        // The arc moved to the right B: Confirm keeps the free A, Back gets no button.
        (json!({"tool_arc": {"right": ["secondary"]}}), a.clone(), none.clone()),
        // The ring menu on the right A and B (passed over), the arc taken off: both free.
        (json!({"menu": {"right": ["primary", "secondary", "menu"]}, "tool_arc": {}}), a.clone(), b.clone()),
    ];
    for layout in [5, 6, 7] {
        for (changes, confirm, back) in &cases {
            let read = VrSettings::from_saved(with(saved_before_confirm(layout), changes.clone())).unwrap();
            assert_eq!((&read.confirm, &read.back), (confirm, back), "layout {layout}: {changes}");
            assert_eq!(starting_two_things(&read), Vec::<String>::new(), "layout {layout}: {changes}");
            assert_eq!(read.layout, LAYOUT, "layout {layout}: {changes}");
            // Read again as saved now, nothing more changes.
            assert_eq!(VrSettings::from_saved(serde_json::to_value(&read).unwrap()).unwrap(), read, "layout {layout}: {changes}: migrated once");
        }
    }
}

/// Confirm and Back are saved by name with the other buttons, read back as saved (also sharing
/// an input with another action: the user's choice at this layout), and bounded as they are read:
/// each input once a hand.
#[test]
fn confirm_and_back_read_back_as_saved() {
    let mine = VrSettings {
        confirm: binding(&[Input::Primary], &[Input::StickClick]),
        back: binding(&[Input::Secondary], &[Input::Trigger]),
        ..VrSettings::default()
    };
    let saved = serde_json::to_value(&mine).unwrap();
    assert_eq!(saved["confirm"], json!({"left": ["primary"], "right": ["stick_click"]}));
    assert_eq!(saved["back"], json!({"left": ["secondary"], "right": ["trigger"]}));
    assert_eq!(VrSettings::from_saved(saved.clone()).unwrap(), mine);
    assert_eq!(crate::prefs::lenient(&json!({"vr": saved})).vr, mine, "through the preferences too");
    let none = VrSettings::from_saved(json!({"layout": LAYOUT, "confirm": {}, "back": {}})).unwrap();
    assert!(none.confirm.is_empty() && none.back.is_empty(), "no inputs saved: none");
    let twice =
        VrSettings::from_saved(json!({"layout": LAYOUT, "confirm": {"right": ["primary", "primary"]}, "back": {"left": ["menu", "grip", "menu"]}}))
            .unwrap();
    assert_eq!((twice.confirm, twice.back), (binding(&[], &[Input::Primary]), binding(&[Input::Menu, Input::Grip], &[])));
    let odd = VrSettings::from_saved(json!({"layout": LAYOUT, "back": {"right": ["foot_pedal"]}, "grid": 0.5})).unwrap();
    assert_eq!((odd.back, odd.grid), (VrSettings::default().back, 0.5), "an input this version does not know: the default alone");
}

/// Settings saved before the tool arc (layout 4) get it on the right A where that is free, as
/// out of the box, and are of this layout once read.
#[test]
fn settings_saved_before_the_arc_get_it_where_right_a_is_free() {
    let read = VrSettings::from_saved(json!({"layout": 4})).unwrap();
    assert_eq!(read.tool_arc, VrSettings::default().tool_arc);
    assert_eq!(read.layout, LAYOUT);
    let read = crate::prefs::lenient(&json!({"vr": {"layout": 4, "grid": 0.5}})).vr;
    assert_eq!((read.tool_arc, read.grid), (VrSettings::default().tool_arc, 0.5), "through the preferences too");
}

/// Settings saved before the tool arc with the right A given to another action keep it there, and
/// the arc gets no input (Preferences can give it one); a free input it had is kept.
#[test]
fn settings_saved_before_the_arc_with_right_a_taken_keep_it_and_get_no_arc() {
    let read = VrSettings::from_saved(json!({"layout": 4, "undo": {"right": ["primary"]}})).unwrap();
    assert_eq!(read.undo, binding(&[Input::Secondary], &[Input::Primary]), "the user's Undo stays, and gets the free left Y");
    assert!(read.tool_arc.is_empty(), "{:?}", read.tool_arc);
    assert_eq!(read.layout, LAYOUT);
    let read = VrSettings::from_saved(json!({"layout": 4, "menu": {"right": ["primary", "secondary"]}})).unwrap();
    assert_eq!(read.tool_arc, VrSettings::default().tool_arc, "the ring menu (gone) saved on the right A takes nothing: {:?}", read.tool_arc);
    let read =
        VrSettings::from_saved(json!({"layout": 4, "tool_arc": {"left": ["stick_click"], "right": ["primary"]}, "redo": {"right": ["primary"]}}))
            .unwrap();
    assert_eq!(read.tool_arc, binding(&[Input::StickClick], &[]), "only what clashes is taken off");
}

/// A tool arc binding saved at this layout is kept as saved, read again and through the
/// preferences, even one sharing an input with another action (the user's choice).
#[test]
fn a_saved_tool_arc_binding_is_kept() {
    let mine = binding(&[Input::StickClick], &[Input::Primary, Input::Grip]);
    let saved = serde_json::to_value(VrSettings { tool_arc: mine.clone(), ..VrSettings::default() }).unwrap();
    assert_eq!(saved["tool_arc"], json!({"left": ["stick_click"], "right": ["primary", "grip"]}));
    assert_eq!(VrSettings::from_saved(saved.clone()).unwrap().tool_arc, mine);
    assert_eq!(crate::prefs::lenient(&json!({"vr": saved})).vr.tool_arc, mine);
    let none = VrSettings::from_saved(json!({"layout": LAYOUT, "tool_arc": {}})).unwrap();
    assert!(none.tool_arc.is_empty(), "no inputs saved: none");
}

/// The settings saved with the preferences (JSON) read back the same.
#[test]
fn the_settings_read_back_as_the_preferences_saved_them() {
    let p = crate::prefs::Prefs { vr: customised(), ..crate::prefs::Prefs::default() };
    let saved = serde_json::to_value(&p).unwrap();
    let read = crate::prefs::lenient(&saved);
    assert_eq!(read.vr, customised());
    let text = serde_json::to_string_pretty(&p).unwrap();
    assert_eq!(serde_json::from_str::<VrSettings>(&serde_json::to_string(&p.vr).unwrap()).unwrap(), customised());
    assert!(text.contains("\"two_hands\": \"lead\""), "choices are saved by name");
}

/// Saved VR settings missing fields (saved before those settings existed) read with the missing
/// ones at their defaults; a file without a layout number is layout 0, which reading it brings
/// up to this one (`migrate`).
#[test]
fn saved_settings_missing_fields_read_with_their_defaults() {
    let read = crate::prefs::lenient(&json!({"vr": {"layout": LAYOUT, "two_hands": "lead", "grid": 0.5}}));
    assert_eq!(read.vr, VrSettings { two_hands: TwoHands::Lead, grid: 0.5, ..VrSettings::default() });
    let one_hand = crate::prefs::lenient(&json!({"vr": {"layout": LAYOUT, "select": {"left": ["grip"]}}})).vr;
    assert_eq!(one_hand.select, binding(&[Input::Grip], &[]), "a hand missing from a binding has no inputs");
    let old = crate::prefs::lenient(&json!({"vr": {"select": {"left": ["grip"]}, "grid": 0.5}})).vr;
    assert_eq!(old, VrSettings { grid: 0.5, ..VrSettings::default() }, "no layout: saved before there was one, migrated as read");
    assert_eq!(crate::prefs::lenient(&json!({})).vr, VrSettings::default(), "no VR settings saved: the defaults");
}

/// Settings of an older layout are migrated as they are read (from the preferences file or the
/// control channel), once, so the Preferences page and the headset only ever see the current
/// layout and neither changes the preferences while drawing; a newer layout is read as saved.
#[test]
fn an_older_layout_is_migrated_when_it_is_read() {
    let saved = |layout: u32| serde_json::to_value(VrSettings { layout, ..customised() }).unwrap();
    let d = VrSettings::default();
    let read = VrSettings::from_saved(saved(3)).unwrap();
    let undo = binding(&[Input::Secondary], &[Input::Primary]);
    let want = VrSettings { two_hands: d.two_hands, tool_arc: Binding::default(), confirm: Binding::default(), undo, ..customised() };
    assert_eq!(read, want, "layout 3: layout 4's change, and no tool arc or Confirm where Undo has the right A");
    assert_eq!(read.layout, LAYOUT);
    let read = crate::prefs::lenient(&json!({"vr": saved(1)})).vr;
    assert_eq!((read.layout, read.select.clone(), read.two_hands), (LAYOUT, d.select.clone(), d.two_hands), "through the preferences too");
    assert_eq!((read.grid, read.ray_length), (customised().grid, customised().ray_length), "what migration does not touch stays");
    let newer = VrSettings::from_saved(saved(LAYOUT + 1)).unwrap();
    assert_eq!(newer, VrSettings { layout: LAYOUT + 1, ..customised() });
    // Read again, settings already migrated are not migrated again.
    let again = VrSettings::from_saved(serde_json::to_value(VrSettings { select: binding(&[Input::Menu], &[]), ..read.clone() }).unwrap()).unwrap();
    assert_eq!(again.select, binding(&[Input::Menu], &[]));
}

/// Huge lists from a settings file or the control channel come back bounded as they are read,
/// so the Preferences page never draws a chip for each of a million inputs: each input once a
/// hand. A huge ring menu (gone since) is passed over.
#[test]
fn huge_lists_are_bounded_as_they_are_read() {
    let many_inputs: Vec<&str> = ["grip", "trigger", "menu"].iter().copied().cycle().take(30_000).collect();
    let many_slots: Vec<&str> = vec!["undo"; 10_000];
    let group = json!({"name": "n".repeat(100_000), "icon": "é".repeat(10_000), "items": many_slots});
    let saved = json!({
        "layout": LAYOUT,
        "select": {"left": many_inputs, "right": many_inputs},
        "undo": {"right": many_inputs},
        "ring": many_slots,
        "ring_groups": vec![group; 10],
    });
    for read in [VrSettings::from_saved(saved.clone()).unwrap(), crate::prefs::lenient(&json!({"vr": saved})).vr] {
        let three = binding(&[Input::Grip, Input::Trigger, Input::Menu], &[Input::Grip, Input::Trigger, Input::Menu]);
        assert_eq!(read.select, three);
        assert_eq!(read.undo, binding(&[], &[Input::Grip, Input::Trigger, Input::Menu]));
        let again = serde_json::to_value(&read).unwrap();
        assert!(again.get("ring").is_none() && again.get("ring_groups").is_none(), "not saved again");
        assert_eq!(read.sane(), read, "nothing left for `sane` to cut");
    }
}

/// Fields this version does not know (a newer SolidCraft's settings, a hand edit, an older
/// one's ring menu) are passed over, in the settings and a binding alike, and the rest still
/// reads.
#[test]
fn unknown_fields_in_saved_settings_are_passed_over() {
    let read = crate::prefs::lenient(&json!({"vr": {
        "layout": LAYOUT,
        "teleport": true,
        "grid": 0.5,
        "grab": {"left": ["trigger"], "feet": ["stomp"]},
        "ring_groups": [{"name": "Mine", "colour": "red"}],
    }}));
    assert_eq!(read.vr.grid, 0.5);
    assert_eq!(read.vr.grab, binding(&[Input::Trigger], &[]));
}

/// Settings saved by a SolidCraft that had the ring menu (its button, slots, groups, what its
/// part actions act on, its sizes and waits, and Select's hold) read with every other setting as
/// saved, at the same layout (nothing to migrate), and are saved again without the ring menu's.
#[test]
fn settings_saved_with_the_ring_menu_keep_everything_else() {
    let mine = VrSettings { menu_bubble: 0.06, fade: 0.4, belt_locked: true, ..customised() };
    let mut saved = serde_json::to_value(&mine).unwrap();
    let ring_keys = json!({
        "menu": {"left": ["menu"], "right": ["menu"]},
        "ring": ["toggle_hide", "isolate", "show_all", "section", {"group": 0}, {"group": 1}],
        "ring_groups": [
            {"name": "vr.group_view", "icon": "camera", "items": ["put_back", "explode", "passthrough"]},
            {"name": "vr.group_edit", "icon": "edit", "items": ["undo", "redo"]},
            {"name": "", "icon": "", "items": []},
            {"name": "", "icon": "", "items": []}
        ],
        "acts_on": "pointed",
        "hold_time": 0.5,
        "menu_size": 0.12,
        "menu_grow": 1.5,
        "section_wait": 0.2,
    });
    saved = with(saved, ring_keys.clone());
    for read in [VrSettings::from_saved(saved.clone()).unwrap(), crate::prefs::lenient(&json!({"theme": "light", "vr": saved.clone()})).vr] {
        assert_eq!(read, mine, "every other setting as saved");
        let again = serde_json::to_value(&read).unwrap();
        for key in ring_keys.as_object().unwrap().keys() {
            assert!(again.get(key).is_none(), "`{key}` is not saved again");
        }
    }
    assert_eq!(crate::prefs::lenient(&json!({"theme": "light", "vr": saved})).theme, "light", "nor any other preference");
    // Without a menu button, holding Select opened the ring menu: Select is kept as saved, and
    // acts at once.
    let read = VrSettings::from_saved(with(serde_json::to_value(&mine).unwrap(), json!({"menu": {}}))).unwrap();
    assert_eq!(read.select, mine.select);
}

/// A VR value this version cannot read (a choice or action it does not know, a wrong type) puts
/// the VR settings back to their defaults and leaves every other preference as saved; hostile
/// VR settings that are no map of settings at all fall back to the defaults as a whole and leave
/// every other preference as saved; hostile numbers that do read are then made sane.
#[test]
fn unreadable_vr_settings_fall_back_without_losing_other_preferences() {
    for bad in [json!("garbage"), json!(null), json!(7), json!([1, 2])] {
        let read = crate::prefs::lenient(&json!({"theme": "light", "vr": bad}));
        assert_eq!(read.theme, "light", "{bad}");
        assert_eq!(read.vr, VrSettings::default(), "{bad}");
    }
    let read = crate::prefs::lenient(&json!({"vr": {"layout": LAYOUT, "grid": 1e300, "ray_length": -5, "push_speed": 1e9}})).vr.sane();
    assert_eq!(read.grid, VrSettings::default().grid, "a number too big for the settings is no number: the default");
    assert_eq!((read.ray_length, read.push_speed), (0.3, 5.0));
}

/// One VR setting this version cannot read (a newer version's choice, input, a wrong type)
/// takes its default alone: the other VR settings stay as saved (opening the preferences of a
/// newer version in an older one).
#[test]
fn one_unreadable_vr_setting_takes_its_default_and_keeps_the_others() {
    let d = VrSettings::default();
    let kept = 0.5_f32;
    assert_ne!(d.grid, kept);
    for bad in [json!({"two_hands": "pinch"}), json!({"select": {"left": ["foot_pedal"]}}), json!({"horizon": "lots"})] {
        let mut saved = bad.as_object().cloned().unwrap_or_default();
        saved.insert("layout".into(), json!(LAYOUT));
        saved.insert("grid".into(), json!(kept));
        let read = crate::prefs::lenient(&json!({"theme": "light", "vr": saved}));
        assert_eq!(read.theme, "light", "{bad}");
        assert_eq!(read.vr.grid, kept, "{bad}: the readable setting stays");
        assert_eq!(read.vr.layout, LAYOUT, "{bad}");
        let key = bad.as_object().and_then(|o| o.keys().next().cloned()).unwrap_or_default();
        let fallback = serde_json::to_value(&d).ok().and_then(|v| v.get(&key).cloned());
        let got = serde_json::to_value(&read.vr).ok().and_then(|v| v.get(&key).cloned());
        assert_eq!(got, fallback, "{bad}: the unreadable one takes its default");
    }
    // A layout that is no number is left out: read as an old layout, which is migrated as read.
    let read = VrSettings::from_saved(json!({"layout": -1, "grid": kept})).unwrap_or_default();
    assert_eq!((read.layout, read.grid), (LAYOUT, kept));
}

/// A saved map with a great many keys is read without looking at all of them (no layout among
/// them: migrated to the defaults of this one).
#[test]
fn a_saved_map_of_very_many_keys_is_read_with_the_defaults() {
    let mut saved = serde_json::Map::new();
    for i in 0..100_000 {
        saved.insert(format!("unknown_{i}"), json!(i));
    }
    let read = VrSettings::from_saved(serde_json::Value::Object(saved));
    assert_eq!(read.ok(), Some(VrSettings::default()));
}

/// A chip's Remove takes that input off that hand only; the other hand and the other inputs
/// stay, and removing what is not there changes nothing.
#[test]
fn a_removed_chip_takes_only_that_input_off_that_hand() {
    let mut b = binding(&[Input::Trigger, Input::Grip], &[Input::Trigger]);
    b.remove(0, Input::Trigger);
    assert_eq!(b, binding(&[Input::Grip], &[Input::Trigger]));
    b.remove(0, Input::Menu);
    b.remove(1, Input::Grip);
    assert_eq!(b, binding(&[Input::Grip], &[Input::Trigger]));
    b.remove(1, Input::Trigger);
    b.remove(0, Input::Grip);
    assert!(b.is_empty());
}

/// The "+" menu offers a hand only the inputs it does not have, an input added is put at the
/// end once, and adding it again does nothing.
#[test]
fn an_added_input_is_there_once_and_no_longer_offered() {
    let mut b = binding(&[Input::Trigger], &[]);
    assert_eq!(b.unused(0), Input::ALL[1..].to_vec());
    assert_eq!(b.unused(1), Input::ALL.to_vec());
    b.add(1, Input::Menu);
    b.add(1, Input::Menu);
    b.add(0, Input::Trigger);
    assert_eq!(b, binding(&[Input::Trigger], &[Input::Menu]));
    assert!(!b.unused(1).contains(&Input::Menu));
    for input in Input::ALL {
        b.add(0, input);
    }
    assert!(b.unused(0).is_empty(), "every input taken: nothing more to offer");
    assert!(b.reads(0, Input::StickClick) && !b.reads(1, Input::StickClick));
}

/// A hand past the right one (there are two) has no inputs: it reads nothing, is offered
/// nothing, and adding or removing on it changes nothing.
#[test]
fn a_hand_past_the_right_one_changes_nothing() {
    let mut b = binding(&[Input::Trigger], &[Input::Grip]);
    for hand in [2, 7, usize::MAX] {
        b.add(hand, Input::Menu);
        b.remove(hand, Input::Trigger);
        assert!(b.on(hand).is_empty() && b.unused(hand).is_empty() && !b.reads(hand, Input::Trigger), "hand {hand}");
    }
    assert_eq!(b, binding(&[Input::Trigger], &[Input::Grip]));
}

/// With no tool running the ray selects corners, edges and faces out of the box, at its own
/// reach; settings saved before the filter get that too, a saved choice is kept, a value this
/// version does not know takes the default alone, and the reach is kept within its range.
#[test]
fn the_ray_selects_everything_at_its_own_reach_unless_set_otherwise() {
    use crate::vr_settings::SelectFilter;
    let d = VrSettings::default();
    assert_eq!((d.select_filter, d.select_reach), (SelectFilter::All, 1.0));
    let read = VrSettings::from_saved(json!({"layout": LAYOUT})).unwrap();
    assert_eq!((read.select_filter, read.select_reach), (SelectFilter::All, 1.0), "saved before the filter");
    for (saved, filter) in
        [("corners", SelectFilter::Corners), ("edges", SelectFilter::Edges), ("faces", SelectFilter::Faces), ("parts", SelectFilter::Parts)]
    {
        let read = VrSettings::from_saved(json!({"layout": LAYOUT, "select_filter": saved, "select_reach": 1.5})).unwrap();
        assert_eq!((read.select_filter, read.select_reach), (filter, 1.5));
        assert_eq!(filter.name(), saved, "named in `vr.state` as it is saved");
    }
    let read = VrSettings::from_saved(json!({"layout": LAYOUT, "select_filter": "bodies", "grid": 0.5})).unwrap();
    assert_eq!((read.select_filter, read.grid), (SelectFilter::All, 0.5), "only the unknown value falls back");
    for (reach, kept) in [(0.01, 0.5), (50.0, 3.0), (f32::NAN, 1.0)] {
        assert_eq!(VrSettings { select_reach: reach, ..VrSettings::default() }.sane().select_reach, kept, "{reach}");
    }
}

/// A tool arc layout arranged in the headset, as saved.
fn arranged(tab: &str) -> ArcLayout {
    let item = |id: &str, up: &[&str], down: &[&str]| ArcLayoutItem {
        id: id.into(),
        up: up.iter().map(|s| s.to_string()).collect(),
        down: down.iter().map(|s| s.to_string()).collect(),
    };
    ArcLayout {
        tab: tab.into(),
        row: vec![item("solid.fillet", &["solid.chamfer"], &["solid.shell"]), item("solid.extrude", &[], &[])],
        home: Some("solid.extrude".into()),
    }
}

/// Out of the box no tab has a tool arc of its own, and settings saved before the arc could be
/// arranged read with none; arranged ones are saved with the preferences and read back the same,
/// each a tab with its row, its columns and the tool it opens on.
#[test]
fn tool_arc_layouts_are_none_at_first_and_read_back_as_saved() {
    assert!(VrSettings::default().tool_arcs.is_empty());
    let before = crate::prefs::lenient(&json!({"vr": {"layout": LAYOUT, "grid": 0.5}})).vr;
    assert!(before.tool_arcs.is_empty() && before.grid == 0.5, "saved before: none, the rest as saved");
    let p = crate::prefs::Prefs {
        vr: VrSettings { tool_arcs: vec![arranged("MODEL"), arranged("SKETCH")], ..customised() },
        ..crate::prefs::Prefs::default()
    };
    let saved = serde_json::to_value(&p).unwrap();
    assert_eq!(saved["vr"]["tool_arcs"][0]["row"][0], json!({"id": "solid.fillet", "up": ["solid.chamfer"], "down": ["solid.shell"]}));
    assert_eq!(saved["vr"]["tool_arcs"][0]["home"], json!("solid.extrude"));
    assert_eq!(crate::prefs::lenient(&saved).vr, p.vr);
    // A layout missing parts reads with them empty.
    let read = VrSettings::from_saved(json!({"layout": LAYOUT, "tool_arcs": [{"tab": "MODEL", "row": [{"id": "solid.hole"}]}]})).unwrap();
    assert_eq!(
        read.tool_arcs,
        vec![ArcLayout { tab: "MODEL".into(), row: vec![ArcLayoutItem { id: "solid.hole".into(), ..Default::default() }], home: None }]
    );
}

/// Tool arc layouts from a settings file come back bounded: one a tab (the first kept), at most
/// [`ARC_LAYOUTS`], rows of at most [`ARC_ROW`], columns of [`ARC_COLUMN`], ids of [`ID_CHARS`]
/// characters. Ones this version cannot read take the default (none) alone.
#[test]
fn tool_arc_layouts_are_bounded_as_they_are_read() {
    let long = "x".repeat(ID_CHARS + 70);
    let column: Vec<&str> = vec![long.as_str(); ARC_COLUMN + 2];
    let row: Vec<serde_json::Value> = (0..ARC_ROW + 3).map(|_| json!({"id": long, "up": column, "down": column})).collect();
    let mut layouts: Vec<serde_json::Value> = (0..ARC_LAYOUTS + 6).map(|i| json!({"tab": format!("T{i}"), "row": row, "home": long})).collect();
    layouts.insert(1, json!({"tab": "T0", "row": []}));
    let read = VrSettings::from_saved(json!({"layout": LAYOUT, "tool_arcs": layouts})).unwrap();
    assert_eq!(read.tool_arcs.len(), ARC_LAYOUTS);
    assert_eq!(read.tool_arcs[0].row.len(), ARC_ROW, "the first T0 kept, the second passed over");
    assert_eq!(read.tool_arcs[1].tab, "T1");
    for layout in &read.tool_arcs {
        assert_eq!(layout.row.len(), ARC_ROW);
        assert_eq!(layout.home.as_ref().map(|h| h.chars().count()), Some(ID_CHARS));
        for item in &layout.row {
            assert_eq!((item.id.chars().count(), item.up.len(), item.down.len()), (ID_CHARS, ARC_COLUMN, ARC_COLUMN));
            assert!(item.up.iter().chain(&item.down).all(|id| id.chars().count() == ID_CHARS));
        }
    }
    assert_eq!(read.sane(), read, "nothing left for `sane` to cut");
    for bad in [json!(5), json!("MODEL"), json!([{"tab": 3}]), json!([{"tab": "MODEL", "row": "fillet"}])] {
        let read = VrSettings::from_saved(json!({"layout": LAYOUT, "tool_arcs": bad, "grid": 0.5})).unwrap();
        assert!(read.tool_arcs.is_empty() && read.grid == 0.5, "{bad}: none, the rest as saved");
    }
}

/// The VR accent is SolidCraft's own (the theme's) out of the box and in settings saved before it,
/// so nothing changes; a preset or the custom colour reads back as saved; an accent this version
/// does not know, or a custom colour that is not one, takes its default and keeps the rest.
#[test]
fn the_vr_accent_is_the_themes_until_another_is_chosen() {
    let d = VrSettings::default();
    assert_eq!((d.accent, d.accent.colour(d.accent_custom)), (VrAccent::Theme, None));
    assert_eq!(VrAccent::ALL[0], VrAccent::Theme, "the theme's first");
    let before = crate::prefs::lenient(&json!({"vr": {"layout": LAYOUT, "grid": 0.5}})).vr;
    assert_eq!((before.accent, before.accent_custom), (VrAccent::Theme, d.accent_custom), "saved before the accent");
    let teal = VrSettings::from_saved(json!({"layout": LAYOUT, "accent": "teal"})).unwrap();
    assert_eq!(teal.accent, VrAccent::Teal);
    let custom = VrSettings::from_saved(json!({"layout": LAYOUT, "accent": "custom", "accent_custom": [1, 2, 3]})).unwrap();
    assert_eq!(custom.accent.colour(custom.accent_custom), Some([1, 2, 3]));
    let back = VrSettings::from_saved(serde_json::to_value(&custom).unwrap()).unwrap();
    assert_eq!(back, custom, "read back as saved");
    let odd = VrSettings::from_saved(json!({"layout": LAYOUT, "accent": "plaid", "accent_custom": [300, -1], "grid": 0.5})).unwrap();
    assert_eq!((odd.accent, odd.accent_custom, odd.grid), (VrAccent::Theme, d.accent_custom, 0.5));
    // Every preset is a colour of its own.
    let presets: Vec<[u8; 3]> = VrAccent::ALL[1..6].iter().filter_map(|a| a.colour([0; 3])).collect();
    assert_eq!(presets.len(), 5);
    assert!(presets.iter().enumerate().all(|(i, p)| presets[..i].iter().all(|q| q != p)));
}

/// The belt stands at the top out of the box and in settings saved before the choice (of this
/// layout or an older one, which migrating leaves alone); the bottom reads back as saved, and a
/// place this version does not know takes the top and keeps the rest.
#[test]
fn the_belt_is_at_the_top_until_the_bottom_is_chosen() {
    assert_eq!(VrSettings::default().belt_place, BeltPlace::Top);
    assert_eq!(BeltPlace::default(), BeltPlace::Top);
    for layout in [LAYOUT, 2, 5] {
        let before = crate::prefs::lenient(&json!({"vr": {"layout": layout, "belt_drop": 0.5, "grid": 0.5}})).vr;
        assert_eq!(before.belt_place, BeltPlace::Top, "saved before the choice, layout {layout}");
    }
    let bottom = VrSettings::from_saved(json!({"layout": LAYOUT, "belt_place": "bottom", "belt_drop": 0.5})).unwrap();
    assert_eq!((bottom.belt_place, bottom.belt_drop), (BeltPlace::Bottom, 0.5));
    assert_eq!(serde_json::to_value(&bottom).unwrap()["belt_place"], json!("bottom"), "saved by name");
    assert_eq!(VrSettings::from_saved(serde_json::to_value(&bottom).unwrap()).unwrap(), bottom, "read back as saved");
    let odd = VrSettings::from_saved(json!({"layout": LAYOUT, "belt_place": "middle", "grid": 0.5})).unwrap();
    assert_eq!((odd.belt_place, odd.grid), (BeltPlace::Top, 0.5));
    assert_eq!((BeltPlace::Top.name(), BeltPlace::Bottom.name()), ("top", "bottom"));
}

/// The model is blurred round the tool arc out of the box and in settings saved before the
/// switch (of this layout or an older one); off reads back as saved, and a value that is not a
/// switch takes the default and keeps the rest. `sane` leaves it as it is.
#[test]
fn the_tool_arc_blurs_the_model_until_it_is_turned_off() {
    assert!(VrSettings::default().arc_blur);
    for layout in [LAYOUT, 2, 5] {
        let before = crate::prefs::lenient(&json!({"vr": {"layout": layout, "grid": 0.5}})).vr;
        assert!(before.arc_blur, "saved before the switch, layout {layout}");
    }
    let off = VrSettings::from_saved(json!({"layout": LAYOUT, "arc_blur": false, "grid": 0.5})).unwrap();
    assert_eq!((off.arc_blur, off.grid), (false, 0.5));
    assert_eq!(serde_json::to_value(&off).unwrap()["arc_blur"], json!(false), "saved by name");
    assert_eq!(VrSettings::from_saved(serde_json::to_value(&off).unwrap()).unwrap(), off, "read back as saved");
    assert!(!off.sane().arc_blur);
    let odd = VrSettings::from_saved(json!({"layout": LAYOUT, "arc_blur": "maybe", "grid": 0.5})).unwrap();
    assert_eq!((odd.arc_blur, odd.grid), (true, 0.5));
}

/// The blur's method is Dual Kawase out of the box and in settings saved before the choice; each
/// choice is saved by name and reads back, and one this version does not know takes Dual Kawase
/// and keeps the rest. `sane` leaves it as it is.
#[test]
fn the_blur_is_dual_kawase_until_another_method_is_chosen() {
    use crate::vr_settings::BlurMethod;
    assert_eq!(VrSettings::default().arc_blur_method, BlurMethod::DualKawase);
    let before = crate::prefs::lenient(&json!({"vr": {"layout": LAYOUT, "grid": 0.5}})).vr;
    assert_eq!(before.arc_blur_method, BlurMethod::DualKawase, "saved before the choice");
    for (name, method) in [("smooth", BlurMethod::Smooth), ("dual_kawase", BlurMethod::DualKawase), ("down_up", BlurMethod::DownUp)] {
        let chosen = VrSettings::from_saved(json!({"layout": LAYOUT, "arc_blur_method": name, "grid": 0.5})).unwrap();
        assert_eq!((chosen.arc_blur_method, chosen.grid), (method, 0.5));
        assert_eq!(serde_json::to_value(&chosen).unwrap()["arc_blur_method"], json!(name), "saved by name");
        assert_eq!(chosen.sane().arc_blur_method, method);
    }
    let odd = VrSettings::from_saved(json!({"layout": LAYOUT, "arc_blur_method": "sideways", "grid": 0.5})).unwrap();
    assert_eq!((odd.arc_blur_method, odd.grid), (BlurMethod::DualKawase, 0.5));
}

/// The display settings: the recommended resolution, the headset's own rate and no frame-rate
/// counter out of the box, so nothing changes for anyone who had VR before them; settings saved
/// before them read so.
#[test]
fn the_display_settings_default_to_what_the_headset_does_on_its_own() {
    let d = VrSettings::default();
    assert_eq!((d.resolution, d.refresh_rate, d.show_frame_rate), (Resolution::Recommended, 0.0, false));
    let old = crate::prefs::lenient(&json!({"vr": {"layout": LAYOUT, "grid": 0.5}})).vr;
    assert_eq!((old.resolution, old.refresh_rate, old.show_frame_rate), (Resolution::Recommended, 0.0, false));
}

/// The display settings are saved by name and read back; one this version cannot read takes its
/// default and the others stay.
#[test]
fn the_display_settings_read_back_as_saved() {
    let s = VrSettings { resolution: Resolution::Scale(85), refresh_rate: 90.0, show_frame_rate: true, ..VrSettings::default() };
    let saved = serde_json::to_value(&s).unwrap();
    assert_eq!(saved["resolution"], json!({"scale": 85}));
    assert_eq!(VrSettings::from_saved(saved).unwrap(), s);
    let dynamic = VrSettings::from_saved(json!({"layout": LAYOUT, "resolution": "dynamic"})).unwrap();
    assert_eq!(dynamic.resolution, Resolution::Dynamic);
    let newer = VrSettings::from_saved(json!({"layout": LAYOUT, "resolution": "ultra", "show_frame_rate": true})).unwrap();
    assert_eq!((newer.resolution, newer.show_frame_rate), (Resolution::Recommended, true));
}

/// A saved scale is kept within a quarter and twice the recommended size, and a rate within what a
/// display can run at (one that is not a number is the headset's own).
#[test]
fn sane_keeps_the_display_settings_in_range() {
    let sane = |resolution, refresh_rate| {
        let s = VrSettings { resolution, refresh_rate, ..VrSettings::default() }.sane();
        (s.resolution, s.refresh_rate)
    };
    assert_eq!(sane(Resolution::Scale(5), 90.0), (Resolution::Scale(25), 90.0));
    assert_eq!(sane(Resolution::Scale(1000), f32::NAN), (Resolution::Scale(200), 0.0));
    assert_eq!(sane(Resolution::Dynamic, -3.0), (Resolution::Dynamic, 0.0));
    assert_eq!(sane(Resolution::Recommended, 9999.0), (Resolution::Recommended, 500.0));
}

/// Each resolution's scale now and the most it can draw at (what the eyes' pictures are made for):
/// a fixed one its own, the recommended size at least; dynamic up to the recommended size.
#[test]
fn each_resolution_says_its_scale_and_the_most_it_draws() {
    assert_eq!((Resolution::Recommended.fixed(), Resolution::Recommended.most()), (Some(1.0), 1.0));
    assert_eq!((Resolution::Scale(70).fixed(), Resolution::Scale(70).most()), (Some(0.7), 1.0));
    assert_eq!((Resolution::Scale(130).fixed(), Resolution::Scale(130).most()), (Some(1.3), 1.3));
    assert_eq!((Resolution::Dynamic.fixed(), Resolution::Dynamic.most()), (None, 1.0));
    assert_eq!(Resolution::Scale(0).fixed(), Some(0.25), "kept within range however it was made");
    assert!(RESOLUTION_SCALES.iter().all(|p| (50..=150).contains(p)) && !RESOLUTION_SCALES.contains(&100));
}

/// Settings saved before layout 6 (the stick's labels on by default) have them turned off once,
/// as they are read; turned on again afterwards they stay on, and a layout 6 file keeps its own.
#[test]
fn the_sticks_labels_go_off_once_for_older_settings() {
    for layout in [0, 4, 5] {
        let read = VrSettings::from_saved(json!({"layout": layout, "stick_labels": true, "grid": 0.5})).unwrap();
        assert!(!read.stick_labels, "layout {layout}");
        assert_eq!((read.layout, read.grid), (LAYOUT, 0.5), "layout {layout}: the rest kept");
        let again = VrSettings::from_saved(serde_json::to_value(VrSettings { stick_labels: true, ..read }).unwrap()).unwrap();
        assert!(again.stick_labels, "layout {layout}: turned on again, they stay");
    }
    assert!(VrSettings::from_saved(json!({"layout": LAYOUT, "stick_labels": true})).unwrap().stick_labels);
    const { assert!(LAYOUT >= 6) };
}

/// Each hand's controller fit: older settings without one read as none, a saved one reads back
/// as saved (each hand its own), and `sane` keeps every number in its range (±10 cm, ±90°, 0.8
/// to 1.2 times), one that is not a number back to none.
#[test]
fn each_controllers_fit_reads_back_and_stays_in_range() {
    let old = VrSettings::from_saved(json!({"layout": 5, "grid": 0.5})).unwrap();
    assert_eq!(old.controllers, [ControllerFit::NONE; 2]);
    let left = ControllerFit { right_cm: -1.5, up_cm: 2.0, forward_cm: 0.5, tilt: 10.0, turn: -4.0, roll: 1.0, scale: 1.05 };
    let saved = VrSettings { controllers: [left, ControllerFit::NONE], ..VrSettings::default() };
    let read = VrSettings::from_saved(serde_json::to_value(&saved).unwrap()).unwrap();
    assert_eq!(read.controllers, [left, ControllerFit::NONE]);
    let half = VrSettings::from_saved(json!({"layout": LAYOUT, "controllers": [{"tilt": 20.0}, {}]})).unwrap();
    assert_eq!(half.controllers, [ControllerFit { tilt: 20.0, ..ControllerFit::NONE }, ControllerFit::NONE], "missing numbers: none");
    let wrong = VrSettings::from_saved(json!({"layout": LAYOUT, "controllers": [{"tilt": 20.0}], "grid": 0.5})).unwrap();
    assert_eq!((wrong.controllers, wrong.grid), ([ControllerFit::NONE; 2], 0.5), "not two hands: none, the rest kept");
    let wild = ControllerFit { right_cm: 50.0, up_cm: f32::NAN, forward_cm: -11.0, tilt: 200.0, turn: f32::NEG_INFINITY, roll: -91.0, scale: 3.0 };
    let sane = VrSettings { controllers: [wild, ControllerFit { scale: 0.1, ..ControllerFit::NONE }], ..VrSettings::default() }.sane();
    assert_eq!(sane.controllers[0], ControllerFit { right_cm: 10.0, up_cm: 0.0, forward_cm: -10.0, tilt: 90.0, turn: 0.0, roll: -90.0, scale: 1.2 });
    assert_eq!(sane.controllers[1].scale, 0.8);
    assert_eq!(VrSettings { controllers: [left; 2], ..VrSettings::default() }.sane().controllers, [left; 2], "in range: kept");
}

/// The tool arc's tuning and its workings: older settings without them read as the arc's own
/// and off, a saved tuning reads back (a missing number as the arc's), and `sane` keeps every
/// number in its range, one that is not a number back to the arc's.
#[test]
fn the_tool_arcs_tuning_reads_back_and_stays_in_range() {
    let old = VrSettings::from_saved(json!({"layout": 5, "grid": 0.5})).unwrap();
    assert_eq!((old.arc_tuning, old.arc_workings), (ArcTuning::STOCK, false));
    assert_eq!(ArcTuning::default(), ArcTuning::STOCK);
    let tuned = ArcTuning { slide: 1.0, yaw_gain: 1.5, wobble: 2.0, ..ArcTuning::STOCK };
    let saved = VrSettings { arc_tuning: tuned, arc_workings: true, ..VrSettings::default() };
    let read = VrSettings::from_saved(serde_json::to_value(&saved).unwrap()).unwrap();
    assert_eq!((read.arc_tuning, read.arc_workings), (tuned, true));
    let half = VrSettings::from_saved(json!({"layout": LAYOUT, "arc_tuning": {"slide": 1.0}})).unwrap();
    assert_eq!(half.arc_tuning, ArcTuning { slide: 1.0, ..ArcTuning::STOCK }, "missing numbers: the arc's own");
    let wild = ArcTuning { forward_cm: 80.0, slide: f32::NAN, tilt_gain: -1.0, wobble: f32::INFINITY, raise_cm: 0.0, ..ArcTuning::STOCK };
    let sane = VrSettings { arc_tuning: wild, ..VrSettings::default() }.sane().arc_tuning;
    assert_eq!(sane, ArcTuning { forward_cm: 50.0, tilt_gain: 0.0, raise_cm: 0.2, ..ArcTuning::STOCK });
    assert_eq!(VrSettings { arc_tuning: tuned, ..VrSettings::default() }.sane().arc_tuning, tuned, "in range: kept");
}
