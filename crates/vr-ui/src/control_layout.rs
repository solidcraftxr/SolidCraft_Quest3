//! What each of the controllers' inputs does in the contexts the user is in, for the Control
//! layout view (`vr_control_layout`, in the Options window): the contexts, the outermost first,
//! what each hand's pointer is on or holds, and each hand's uses, from what the frame knows of
//! itself ([`State`]). Worked out only while the view shows.
//!
//! A context is the session's (the model or a sketch, the tool, a menu): both hands are in it.
//! What one hand's ray or sphere is on, and what one hand holds or pulls, is that hand's alone
//! and is said beside its controller, not among the contexts.
//!
//! The table follows what the frame does with a press (`Vr::step`): the model's or the sketch's
//! own uses first, then what is over them and takes inputs before they get there (a question, a
//! menu, the tool arc, a window under the ray, a number or a handle being pulled). It is a
//! guide written by hand beside the code that acts, so a use changed there is changed here too.

use solidcraft_ui_egui::vr_control_layout::{How, Input, Layout, Use};

/// The hands, as the frame numbers them.
const L: usize = 0;
const R: usize = 1;

/// What the frame knows of itself that changes what an input does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct State {
    /// Control mode B: each hand's trigger and lower face button change places.
    pub mode_b: bool,
    /// The save-changes question stands: it takes every input.
    pub question: bool,
    /// The Browser menu (or the History list) is open at the left hand.
    pub browser_menu: bool,
    /// The context menu shows.
    pub context_menu: bool,
    /// The hand holding the tool arc open, and whether the arc is pinned to be arranged.
    pub arc: Option<(usize, bool)>,
    /// The tool arc held open by the right hand listens for a tool's name (`tool_call`).
    pub arc_listens: bool,
    /// The right hand is on the open arc's microphone, or, with none open, the arc opens on it
    /// (`arc_mic`).
    pub arc_mic: bool,
    /// The right trigger pulled all the way on the model, outside a sketch, listens for a tool's name
    /// (`trigger_call`).
    pub trigger_calls: bool,
    /// Each hand's ray is on the belt or a window.
    pub on_window: [bool; 2],
    /// The hand changing a window's number by moving.
    pub scrub: Option<usize>,
    /// The hand pulling a handle on the model.
    pub pull: Option<usize>,
    /// A dialog with OK is open; a tool runs; a tool or dialog wants a point picked.
    pub dialog: bool,
    pub tool_running: bool,
    pub picks: bool,
    /// A sketch is open.
    pub sketch: bool,
    /// In it: the Select tool is the one in hand; with no shape under way and Trim not held.
    pub select_tool: bool,
    pub select_in_hand: bool,
    /// The Trim tool is in hand; it is only held (left grip + right B).
    pub trim_tool: bool,
    pub trim_hold: bool,
    /// The right trigger holds a drawing; a shape is under way.
    pub holding: bool,
    pub busy: bool,
    /// A selection is being dragged: a box (true) or a line.
    pub stroke: Option<bool>,
    /// A relation is offered; the tool has ways of drawing to choose from.
    pub relating: bool,
    pub variants: bool,
    /// A polygon tool is in hand, and the left stick is free for its number of sides.
    pub sides: bool,
    /// A line at a set angle is under way, and the left stick is free to choose how it lines up
    /// with the point snapped onto.
    pub align: bool,
    /// The relation list stands at the right laser.
    pub relation_popup: bool,
    /// The relations lie on the sketch (the right A is held).
    pub relation_row: bool,
    /// The sphere or the ray is on a sketch element; one is being moved or its value changed.
    pub on_item: bool,
    /// The pointer rests on a dimension's value, nothing pressed: the right B deletes it.
    pub on_value: bool,
    pub moving: bool,
    /// The Dimension tool is held by the left trigger.
    pub dimension_hold: bool,
    /// The microphone is open; speech is on.
    pub mic: bool,
    pub speech: bool,
    /// The right trigger held on a curve or a dimension opens the microphone for its size.
    pub quick_speak: bool,
    /// The right A held with the ray on a value of the running tool opens it for that value.
    pub value_speaks: bool,
    /// In a sketch the left trigger adds to the selection and the left Y holds the Dimension
    /// tool (control mode A); else the left trigger holds the tool and the left Y accepts.
    pub trigger_adds: bool,
    /// The left trigger is pulled to the grid snap.
    pub grid_pull: bool,
    /// Outside a sketch: an origin plane is selected; the ray is on a finished sketch; the
    /// sphere is on something of the model; nothing is selected or open (the views' stick).
    pub origin_plane: bool,
    pub on_sketch: bool,
    pub sphere: bool,
    pub idle: bool,
    /// Something is selected.
    pub selection: bool,
    /// The hand holding the section plane.
    pub section: Option<usize>,
    /// The "pull the headset off" gesture (`pull_off`): the hands that have an area beside the
    /// headset, and whether the grip and the trigger take hold there.
    pub headset_hands: [bool; 2],
    pub headset_grip: bool,
    pub headset_trigger: bool,
}

/// The layout being put together.
#[derive(Default)]
struct Build {
    contexts: Vec<&'static str>,
    on: [Option<&'static str>; 2],
    hands: [Vec<Use>; 2],
}

impl Build {
    /// `input` of `hand` does `does` when used `how`, in place of what it did so.
    fn set(&mut self, hand: usize, input: Input, how: How, does: &'static str) {
        let Some(uses) = self.hands.get_mut(hand) else { return };
        match uses.iter_mut().find(|u| u.input == input && u.how == how) {
            Some(u) => u.does = does,
            None => uses.push(Use { input, how, does }),
        }
    }

    /// `input` of `hand` also does `does` when used `how`.
    fn add(&mut self, hand: usize, input: Input, how: How, does: &'static str) {
        if let Some(uses) = self.hands.get_mut(hand) {
            uses.push(Use { input, how, does });
        }
    }

    /// `inputs` of `hand` do nothing.
    fn free(&mut self, hand: usize, inputs: &[Input]) {
        if let Some(uses) = self.hands.get_mut(hand) {
            uses.retain(|u| !inputs.contains(&u.input));
        }
    }

    /// `input` of `hand` does only `does`, used `how`.
    fn only(&mut self, hand: usize, input: Input, how: How, does: &'static str) {
        self.free(hand, &[input]);
        self.add(hand, input, how, does);
    }

    /// `hand`'s pointer is on `what`, or the hand holds or pulls it: what is said last is what
    /// takes the hand's inputs first.
    fn at(&mut self, hand: usize, what: &'static str) {
        if let Some(on) = self.on.get_mut(hand) {
            *on = Some(what);
        }
    }

    /// One more context, within those so far (once).
    fn within(&mut self, context: &'static str) {
        if !self.contexts.contains(&context) {
            self.contexts.push(context);
        }
    }
}

/// The stick's four ways.
const STICK: [Input; 4] = [Input::StickLeft, Input::StickRight, Input::StickUp, Input::StickDown];

/// The layout in state `s`.
pub(crate) fn layout(s: &State) -> Layout {
    use How::{Hold, Press, With};
    use Input::{Grip, Lower, Menu, StickClick, StickLeft, StickRight, StickUp};
    let mut b = Build::default();
    // What is the same in the model and in a sketch.
    for hand in [L, R] {
        b.set(hand, Grip, Hold, "vr.does_move_model");
        b.set(hand, Grip, With("vr.layout_other_grip"), "vr.does_scale");
    }
    b.set(L, StickLeft, Press, "vr.does_undo");
    b.set(L, StickRight, Press, "vr.does_redo");
    b.set(L, StickClick, Press, "vr.does_history");
    b.set(L, Lower, Press, "vr.does_browser_menu");
    b.set(L, Menu, Press, "vr.does_context_menu");
    b.set(R, StickUp, With("vr.inputs_grip"), "vr.does_sphere_size");
    if s.sketch {
        sketch(&mut b, s);
    } else {
        model(&mut b, s);
    }
    over(&mut b, s);
    // The "pull the headset off" gesture (`pull_off`) reads its button before all of that, where
    // the hand is in its area beside the headset and its ray is on no window.
    for hand in [L, R] {
        if !s.headset_hands[hand] || s.on_window[hand] {
            continue;
        }
        if s.headset_grip {
            b.set(hand, Grip, With("vr.layout_at_headset"), "vr.does_pull_off");
        }
        if s.headset_trigger {
            b.set(hand, Input::Trigger, With("vr.layout_at_headset"), "vr.does_pull_off");
        }
    }
    if s.mode_b {
        // Each hand's trigger and lower face button change places.
        b.within("vr.ctx_mode_b");
        for uses in &mut b.hands {
            for u in uses.iter_mut() {
                u.input = match u.input {
                    Input::Trigger => Input::Lower,
                    Input::Lower => Input::Trigger,
                    other => other,
                };
            }
        }
    }
    Layout { contexts: b.contexts, on: b.on, hands: b.hands }
}

/// The model's uses, with no sketch open.
fn model(b: &mut Build, s: &State) {
    use How::{Drag, Hold, Press, With};
    use Input::{Grip, Lower, StickClick, StickDown, StickLeft, StickRight, StickUp, Trigger, Upper};
    b.within("vr.ctx_model");
    b.set(L, Trigger, Press, "vr.does_select");
    b.set(L, Trigger, With("vr.layout_right_grip"), "vr.does_select_add");
    b.set(R, Trigger, Press, "vr.does_select");
    b.set(R, Trigger, With("vr.layout_left_grip"), "vr.does_select_add");
    b.set(R, Lower, Hold, if s.arc_mic { "vr.does_tool_arc_mic" } else { "vr.does_tool_arc" });
    if s.selection {
        b.set(R, Upper, Press, "vr.does_clear_selection");
        b.set(R, Upper, Hold, "vr.does_delete_selection");
    }
    if s.idle {
        b.within("vr.ctx_idle");
        b.set(R, StickLeft, Press, "vr.does_view_left");
        b.set(R, StickRight, Press, "vr.does_view_right");
        b.set(R, StickUp, Press, "vr.does_view_top");
        b.set(R, StickDown, Press, "vr.does_view_bottom");
        b.set(R, StickClick, Press, "vr.does_view_front");
        b.set(R, StickClick, Hold, "vr.does_view_back");
    }
    if s.sphere {
        b.at(R, "vr.ctx_sphere");
        b.set(R, Trigger, Press, "vr.does_sphere_select");
        b.only(R, Grip, Press, "vr.does_sphere_select");
        b.add(R, Grip, Drag, "vr.does_sphere_pull");
    }
    if s.on_sketch {
        b.at(R, "vr.ctx_on_sketch");
        b.set(R, Trigger, Hold, "vr.does_edit_sketch");
        b.set(R, Trigger, Drag, "vr.does_draw_new_sketch");
    }
    if s.trigger_calls && !(s.on_sketch || s.dialog || s.picks || s.browser_menu || s.section == Some(R)) {
        b.add(R, Trigger, With("vr.layout_voice"), "vr.does_trigger_call");
    }
    if s.origin_plane {
        b.within("vr.ctx_plane");
        b.only(R, Lower, Press, "vr.does_new_sketch");
        b.set(L, Upper, Press, "vr.does_new_sketch");
        b.set(R, Trigger, Drag, "vr.does_draw_on_plane");
    }
    dialog(b, s);
}

/// A dialog's or a running tool's uses, over the model's or the sketch's.
fn dialog(b: &mut Build, s: &State) {
    use How::Press;
    use Input::{Lower, Trigger, Upper};
    if s.dialog {
        b.within("vr.ctx_dialog");
        b.only(R, Lower, Press, "vr.does_ok");
        if s.value_speaks {
            b.add(R, Lower, How::Hold, "vr.does_say_value");
        }
        b.only(L, Upper, Press, "vr.does_ok");
        b.only(R, Upper, Press, "vr.does_cancel");
    } else if s.tool_running {
        b.within("vr.ctx_tool");
        b.only(R, Upper, Press, "vr.does_stop_tool");
    }
    if s.picks {
        for hand in [L, R] {
            b.set(hand, Trigger, Press, "vr.does_pick");
        }
    }
}

/// The open sketch's uses.
fn sketch(b: &mut Build, s: &State) {
    use How::{Drag, Hold, Press, With};
    use Input::{Grip, Lower, StickDown, StickLeft, StickRight, StickUp, Trigger, Upper};
    b.within("vr.ctx_sketch");
    // The left hand. In mode A: Y holds the Dimension tool, and the trigger adds to the
    // selection or frees the snaps. In mode B: Y accepts, and the trigger holds the Dimension
    // tool or frees the snaps.
    if s.trigger_adds {
        b.set(L, Upper, Hold, "vr.does_dimension_hold");
    } else {
        b.set(L, Upper, Press, "vr.does_finish_sketch");
    }
    let snaps = |b: &mut Build| {
        b.free(L, &[Trigger]);
        b.add(L, Trigger, Hold, "vr.does_snap_free");
        b.add(L, Trigger, Hold, "vr.does_snap_grid");
    };
    b.set(L, Trigger, Hold, if s.trigger_adds { "vr.does_add_key" } else { "vr.does_dimension_hold" });
    // The right hand: B held deletes what is selected, else it finishes; A held is the
    // microphone, the stick the tool's kind.
    b.set(R, Upper, Hold, if s.selection && !s.busy { "vr.does_delete_selection" } else { "vr.does_finish_sketch" });
    if s.speech {
        b.set(R, Lower, Hold, if s.on_item || s.selection { "vr.does_say_size" } else { "vr.does_microphone" });
    }
    b.set(R, StickLeft, Press, "vr.does_tool_kind");
    b.set(R, StickRight, Press, "vr.does_tool_kind");
    if s.variants {
        b.set(R, StickUp, Press, "vr.does_way");
        b.set(R, StickDown, Press, "vr.does_way");
    }
    if s.trim_hold {
        b.within("vr.ctx_select_tool");
        b.within("vr.ctx_trim_hold");
        b.only(R, Upper, Drag, "vr.does_trim_path");
        b.only(L, Trigger, Hold, "vr.does_delete_curves");
    } else if let Some(boxed) = s.stroke {
        b.within("vr.ctx_select_tool");
        b.at(R, if boxed { "vr.ctx_box" } else { "vr.ctx_line" });
        b.only(R, Trigger, Drag, "vr.does_stroke");
        b.only(R, Lower, Press, if boxed { "vr.does_to_line" } else { "vr.does_to_box" });
    } else if s.trim_tool {
        b.within("vr.ctx_trim_tool");
        b.set(R, Trigger, Press, "vr.does_trim_piece");
        b.set(R, Trigger, Drag, "vr.does_trim_path");
        b.only(L, Trigger, Hold, "vr.does_delete_curves");
        b.set(R, Upper, Press, "vr.does_put_down");
    } else if s.select_tool {
        b.within("vr.ctx_select_tool");
        b.set(R, Trigger, Press, "vr.does_select_item");
        b.set(R, Trigger, Drag, "vr.does_box_or_move");
        if s.quick_speak {
            b.set(R, Trigger, Hold, "vr.does_say_size_on");
        }
        b.set(R, Trigger, With(if s.trigger_adds { "vr.layout_left_trigger" } else { "vr.layout_left_grip" }), "vr.does_select_add");
        if s.selection {
            b.set(R, Upper, Press, "vr.does_clear_selection");
        }
        if s.select_in_hand && !s.selection {
            b.set(R, Upper, With("vr.layout_left_grip"), "vr.does_hold_trim");
        }
    } else {
        b.within("vr.ctx_draw_tool");
        if s.sides {
            b.set(L, StickUp, Press, "vr.does_sides_more");
            b.set(L, StickDown, Press, "vr.does_sides_fewer");
        }
        if s.align {
            b.set(L, StickUp, Press, "vr.does_align_toggle");
            b.set(L, StickDown, Press, "vr.does_align_toggle");
        }
        if s.holding {
            b.within("vr.ctx_shape");
            b.set(R, Trigger, Drag, "vr.does_release_point");
            b.only(R, Lower, Press, "vr.does_commit");
            b.only(L, Lower, Press, "vr.does_next_tool");
            b.only(L, Upper, Press, "vr.does_previous_tool");
            b.only(R, Upper, Press, "vr.does_end_shape");
            snaps(b);
        } else if s.busy {
            b.within("vr.ctx_shape");
            b.set(R, Trigger, Press, "vr.does_next_point");
            b.set(R, Lower, Press, "vr.does_next_point");
            b.set(R, Upper, Press, "vr.does_end_shape");
            snaps(b);
        } else {
            b.set(R, Trigger, Press, "vr.does_first_point");
            b.set(R, Trigger, Drag, "vr.does_sweep");
            b.set(R, Upper, Press, "vr.does_put_down");
        }
    }
    if s.relating {
        b.within("vr.ctx_relations");
        b.set(R, Lower, Press, "vr.does_relation_list");
        b.set(R, Lower, Hold, "vr.does_relation_row");
    }
    if s.moving {
        b.at(R, "vr.ctx_moving");
        if !s.selection {
            b.set(R, Upper, Press, "vr.does_item_delete");
        }
        b.free(L, &[StickLeft, StickRight]);
        snaps(b);
    } else if s.on_item {
        b.at(R, "vr.ctx_on_item");
        b.set(R, Grip, Press, "vr.does_item_select");
        b.set(R, Grip, Drag, "vr.does_item_move");
        if !s.selection {
            b.set(R, Upper, Press, "vr.does_item_delete");
        }
    }
    if s.on_value && !s.moving {
        b.set(R, Upper, Press, "vr.does_item_delete");
        b.set(R, Upper, Hold, "vr.does_item_delete");
    }
    if s.dimension_hold {
        b.within("vr.ctx_dimension");
        b.only(R, Trigger, Press, "vr.does_pick_dimension");
    }
    if s.grid_pull {
        b.within("vr.ctx_grid");
        b.set(L, StickLeft, Press, "vr.does_grid_centre");
        b.set(L, StickRight, Press, "vr.does_grid_centre");
        b.set(L, StickUp, Press, "vr.does_step_up");
        b.set(L, StickDown, Press, "vr.does_step_down");
    }
    if s.mic {
        b.within("vr.ctx_mic");
    }
    if s.relation_row {
        b.within("vr.ctx_relation_row");
        b.set(R, Lower, Hold, "vr.does_row_release");
    }
    if s.relation_popup {
        b.within("vr.ctx_relation_popup");
        b.only(R, Lower, Press, "vr.does_pick_relation");
        b.only(R, Upper, Press, "vr.does_close_list");
        b.only(L, Upper, Press, "vr.does_close_list");
    }
    dialog(b, s);
}

/// What is over the model or the sketch and takes inputs first.
fn over(b: &mut Build, s: &State) {
    use How::{Drag, Hold, Press, With};
    use Input::{Grip, Lower, Menu, StickClick, StickDown, StickLeft, StickRight, StickUp, Trigger, Upper};
    if s.question {
        b.within("vr.ctx_question");
        b.hands = Default::default();
        b.on = Default::default();
        for hand in [L, R] {
            b.add(hand, Trigger, Press, "vr.does_answer");
        }
        return;
    }
    if let Some(hand) = s.section {
        b.at(hand, "vr.ctx_section");
        b.only(hand, Trigger, Press, "vr.does_place_section");
        b.only(R, Upper, Press, "vr.does_section_away");
    }
    if s.browser_menu {
        b.within("vr.ctx_browser_menu");
        b.free(L, &STICK);
        b.free(R, &STICK);
        for hand in [L, R] {
            b.add(hand, StickUp, Press, "vr.does_scroll");
            b.add(hand, StickDown, Press, "vr.does_scroll");
            b.add(hand, StickLeft, Press, "vr.does_sideways");
            b.add(hand, StickRight, Press, "vr.does_sideways");
        }
        b.only(L, Lower, Press, "vr.does_accept");
        b.only(L, Upper, Press, "vr.does_close");
        b.only(L, Trigger, Hold, "vr.does_rollback");
        b.only(R, Lower, Press, "vr.does_accept");
        b.only(R, Upper, Press, "vr.does_back");
    }
    if let Some((hand, pinned)) = s.arc {
        if pinned {
            b.within("vr.ctx_arc_arrange");
            for each in [L, R] {
                b.only(each, Trigger, Press, "vr.does_arc_pick");
            }
            b.only(R, Lower, Press, "vr.does_arc_pick");
            b.only(R, Upper, Press, "vr.does_arc_remove");
            b.only(L, Menu, Press, "vr.does_arc_save");
        } else {
            b.at(hand, "vr.ctx_arc");
            b.free(hand, &[Trigger, Grip, Upper, StickClick]);
            b.free(hand, &STICK);
            b.only(hand, Lower, Hold, if s.arc_mic { "vr.does_arc_leave_mic" } else { "vr.does_arc_release" });
            if hand == R && s.arc_listens {
                b.add(R, Lower, With("vr.layout_voice"), "vr.does_arc_say");
            }
            b.only(L, Menu, Press, "vr.does_arc_arrange");
        }
    }
    if s.context_menu {
        b.within("vr.ctx_context_menu");
        b.only(L, Menu, Press, "vr.does_close_context_menu");
    }
    for hand in [L, R] {
        if !s.on_window.get(hand).copied().unwrap_or(false) {
            continue;
        }
        b.at(hand, "vr.ctx_window");
        b.free(hand, &[Trigger, Grip]);
        b.add(hand, Trigger, Press, "vr.does_click");
        b.add(hand, Trigger, Drag, "vr.does_drag_scroll");
        b.add(hand, Trigger, Hold, "vr.does_long_press");
        b.add(hand, Grip, Hold, "vr.does_carry");
        b.only(hand, StickUp, Press, "vr.does_scroll");
        b.only(hand, StickDown, Press, "vr.does_scroll");
        if hand == R {
            b.free(R, &[StickLeft, StickRight]);
        }
    }
    // The context menu's rows are the left stick's while a ray is on its window.
    if s.context_menu && s.on_window.contains(&true) {
        b.only(L, StickUp, Press, "vr.does_menu_row");
        b.only(L, StickDown, Press, "vr.does_menu_row");
        b.only(L, StickLeft, Press, "vr.does_menu_value");
        b.only(L, StickRight, Press, "vr.does_menu_value");
    }
    let steps = |b: &mut Build, other: usize| {
        b.free(other, &STICK);
        b.add(other, StickUp, Press, "vr.does_step_up");
        b.add(other, StickDown, Press, "vr.does_step_down");
        b.add(other, StickLeft, Press, "vr.does_grid_centre");
        b.add(other, StickRight, Press, "vr.does_grid_centre");
    };
    if let Some(hand) = s.scrub {
        let other = 1 - hand.min(1);
        b.at(hand, "vr.ctx_scrub");
        b.free(hand, &STICK);
        b.only(hand, Trigger, Drag, "vr.does_scrub");
        steps(b, other);
        b.only(other, Trigger, Hold, "vr.does_whole_steps");
    }
    if let Some(hand) = s.pull {
        let other = 1 - hand.min(1);
        b.at(hand, "vr.ctx_handle");
        b.free(hand, &STICK);
        b.only(hand, Trigger, Drag, "vr.does_pull_handle");
        b.only(hand, Grip, Drag, "vr.does_pull_handle");
        steps(b, other);
        b.only(other, Trigger, Hold, "vr.does_snap_steps");
        b.only(R, Lower, Press, "vr.does_commit_pull");
        b.only(L, Lower, Press, "vr.does_commit_pull");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn does(layout: &Layout, hand: usize, input: Input, how: How) -> Option<&'static str> {
        layout.hands[hand].iter().find(|u| u.input == input && u.how == how).map(|u| u.does)
    }

    /// In the model the triggers select, the grips move it, the left stick undoes and redoes, A
    /// holds the tool arc open and B is free until something is selected; with nothing selected
    /// the right stick is the views'.
    #[test]
    fn the_models_uses() {
        let plain = layout(&State::default());
        assert_eq!(plain.contexts, ["vr.ctx_model"]);
        assert_eq!(does(&plain, R, Input::Trigger, How::Press), Some("vr.does_select"));
        assert_eq!(does(&plain, L, Input::StickLeft, How::Press), Some("vr.does_undo"));
        assert_eq!(does(&plain, R, Input::Lower, How::Hold), Some("vr.does_tool_arc"));
        let mic = layout(&State { arc_mic: true, ..State::default() });
        assert_eq!(does(&mic, R, Input::Lower, How::Hold), Some("vr.does_tool_arc_mic"), "it opens on its microphone");
        assert!(plain.hands[R].iter().all(|u| u.input != Input::Upper), "B is free");
        assert!(plain.hands[L].iter().all(|u| u.input != Input::Upper), "Y is free");
        let idle = layout(&State { idle: true, ..State::default() });
        assert_eq!(idle.contexts, ["vr.ctx_model", "vr.ctx_idle"]);
        assert_eq!(does(&idle, R, Input::StickClick, How::Hold), Some("vr.does_view_back"));
        let chosen = layout(&State { selection: true, ..State::default() });
        assert_eq!(does(&chosen, R, Input::Upper, How::Press), Some("vr.does_clear_selection"));
        assert_eq!(does(&chosen, R, Input::Upper, How::Hold), Some("vr.does_delete_selection"));
    }

    /// Beside the headset the gesture's button shows or hides the room: on the hands that have
    /// an area, by the grip or the trigger as it is set, not for a hand whose ray is on a window;
    /// in mode B its trigger is the lower button, as every trigger is.
    #[test]
    fn the_pull_the_headset_off_gestures_uses() {
        let at_headset = How::With("vr.layout_at_headset");
        assert_eq!(does(&layout(&State::default()), R, Input::Grip, at_headset), None, "no hand has an area");
        let grip = State { headset_hands: [false, true], headset_grip: true, ..State::default() };
        let plain = layout(&grip);
        assert_eq!(does(&plain, R, Input::Grip, at_headset), Some("vr.does_pull_off"));
        assert_eq!(does(&plain, L, Input::Grip, at_headset), None, "the right hand alone");
        assert_eq!(does(&plain, R, Input::Trigger, at_headset), None);
        assert_eq!(does(&plain, R, Input::Grip, How::Hold), Some("vr.does_move_model"), "the grip's other uses stay");
        let both = layout(&State { headset_hands: [true, true], headset_trigger: true, ..grip });
        assert_eq!(does(&both, L, Input::Grip, at_headset), Some("vr.does_pull_off"));
        assert_eq!(does(&both, L, Input::Trigger, at_headset), Some("vr.does_pull_off"));
        let on_window = layout(&State { on_window: [false, true], ..grip });
        assert_eq!(does(&on_window, R, Input::Grip, at_headset), None, "the ray on a window: the grip takes hold of that");
        let mode_b = layout(&State { mode_b: true, headset_grip: false, headset_trigger: true, ..grip });
        assert_eq!(does(&mode_b, R, Input::Lower, at_headset), Some("vr.does_pull_off"));
        assert_eq!(does(&mode_b, R, Input::Trigger, at_headset), None);
    }

    /// In a sketch with the Select tool the right trigger selects and drags a box, B with the
    /// left grip holds Trim, B held finishes; a box being dragged is the right hand's (not a
    /// context), and there A turns it into a line and is no microphone; Trim held makes B's drag
    /// the trim.
    #[test]
    fn the_select_tools_uses_in_a_sketch() {
        let select = State { sketch: true, select_tool: true, select_in_hand: true, speech: true, ..State::default() };
        let plain = layout(&select);
        assert_eq!(plain.contexts, ["vr.ctx_sketch", "vr.ctx_select_tool"]);
        assert_eq!(does(&plain, R, Input::Trigger, How::Drag), Some("vr.does_box_or_move"));
        assert_eq!(does(&plain, R, Input::Upper, How::With("vr.layout_left_grip")), Some("vr.does_hold_trim"));
        assert_eq!(does(&plain, R, Input::Upper, How::Hold), Some("vr.does_finish_sketch"));
        assert_eq!(does(&plain, R, Input::Lower, How::Hold), Some("vr.does_microphone"));
        let chosen = layout(&State { selection: true, ..select });
        assert_eq!(does(&chosen, R, Input::Upper, How::Press), Some("vr.does_clear_selection"));
        assert_eq!(does(&chosen, R, Input::Upper, How::Hold), Some("vr.does_delete_selection"));
        let boxed = layout(&State { stroke: Some(true), ..select });
        assert_eq!(boxed.contexts, ["vr.ctx_sketch", "vr.ctx_select_tool"]);
        assert_eq!(boxed.on, [None, Some("vr.ctx_box")]);
        assert_eq!(does(&boxed, R, Input::Lower, How::Press), Some("vr.does_to_line"));
        assert_eq!(does(&boxed, R, Input::Lower, How::Hold), None);
        let trim = layout(&State { trim_hold: true, trim_tool: true, ..select });
        assert_eq!(trim.contexts.last(), Some(&"vr.ctx_trim_hold"));
        assert_eq!(does(&trim, R, Input::Upper, How::Drag), Some("vr.does_trim_path"));
    }

    /// The full pull that listens for a tool's name is said where it does: outside a sketch, with no
    /// dialog or pick, menu or window taking the trigger, and not on a finished sketch.
    #[test]
    fn the_full_pull_is_said_where_it_listens() {
        let model = State { trigger_calls: true, ..State::default() };
        let voice = How::With("vr.layout_voice");
        assert_eq!(does(&layout(&model), R, Input::Trigger, voice), Some("vr.does_trigger_call"));
        assert_eq!(does(&layout(&model), R, Input::Trigger, How::Press), Some("vr.does_select"));
        for other in [
            State { trigger_calls: false, ..model },
            State { sketch: true, ..model },
            State { on_sketch: true, ..model },
            State { dialog: true, ..model },
            State { picks: true, ..model },
            State { browser_menu: true, ..model },
            State { question: true, ..model },
            State { on_window: [false, true], ..model },
            State { arc: Some((R, false)), ..model },
        ] {
            assert_eq!(does(&layout(&other), R, Input::Trigger, voice), None, "{other:?}");
        }
    }

    /// On the arc's microphone the button held is for saying a tool's name or moving off to the tools;
    /// off it, for a tool, with no name to say; an arc that opened without one is for both.
    #[test]
    fn the_arcs_microphone_changes_what_its_button_does() {
        let voice = How::With("vr.layout_voice");
        let open = State { arc: Some((R, false)), ..State::default() };
        let says = |s: State| (does(&layout(&s), R, Input::Lower, How::Hold), does(&layout(&s), R, Input::Lower, voice));
        assert_eq!(says(State { arc_mic: true, arc_listens: true, ..open }), (Some("vr.does_arc_leave_mic"), Some("vr.does_arc_say")));
        assert_eq!(says(open), (Some("vr.does_arc_release"), None));
        assert_eq!(says(State { arc_listens: true, ..open }), (Some("vr.does_arc_release"), Some("vr.does_arc_say")));
    }

    /// What is over the sketch takes its inputs: a ray on a window makes that hand's trigger
    /// the window's and leaves the other hand's as it was, and is said of that hand alone (the
    /// contexts stay the session's); a handle pulled is said before the window under the ray;
    /// the question takes everything; mode B changes each hand's trigger and lower button over.
    #[test]
    fn what_is_over_takes_the_inputs() {
        let select = State { sketch: true, select_tool: true, ..State::default() };
        let window = layout(&State { on_window: [true, false], ..select });
        assert_eq!(does(&window, L, Input::Trigger, How::Press), Some("vr.does_click"));
        assert_eq!(does(&window, R, Input::Trigger, How::Press), Some("vr.does_select_item"));
        assert_eq!(window.contexts, ["vr.ctx_sketch", "vr.ctx_select_tool"]);
        assert_eq!(window.on, [Some("vr.ctx_window"), None]);
        let pulled = layout(&State { on_window: [true, true], pull: Some(R), ..State::default() });
        assert_eq!(pulled.on, [Some("vr.ctx_window"), Some("vr.ctx_handle")]);
        let question = layout(&State { question: true, ..select });
        assert!(question.hands.iter().all(|uses| uses.len() == 1));
        assert_eq!(layout(&State { question: true, on_window: [true, true], ..select }).on, [None, None]);
        let b = layout(&State { mode_b: true, ..select });
        assert_eq!(does(&b, R, Input::Lower, How::Press), Some("vr.does_select_item"));
    }
}
