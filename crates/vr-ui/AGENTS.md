# VR front end: a map for agents

This file loads when you open something in `crates/vr-ui/`. It says where things are, so you
grep a name instead of reading files to find it. The repository's rules are in the root
`AGENTS.md`; this adds only what is particular to the VR code.

Short paths used below: `vr-ui/` = `crates/vr-ui/src/`, `vr/` = `crates/vr/src/`,
`xr/` = `crates/xr/src/`, `ui/` = `crates/ui-egui/src/`, `app/` = `apps/solidcraft-headset/src/`.
"log 3.x" = a section of `docs/vr-fork-changes.md` (`grep -n '^### 3\.' docs/vr-fork-changes.md`):
the history and the reason for a feature, not a guide to the code.

## How to work here

1. **Find by name.** Look the behaviour up in section 1, grep the names, read the module's `//!`
   header, then only the functions you need. No line numbers are given anywhere: they move daily.
2. **`Vr::step` (`vr-ui/lib.rs`) is one function of about 4,000 lines.** Its order is who gets a
   button first. `grep -n "STAGE:" crates/vr-ui/src/lib.rs` lists its stages with today's lines.
   A new behaviour goes into the stage that owns its input; say so with a comment there.
3. **Layers** (section 2). Anything that reads or changes the design goes through a bridge
   function in `ui/vr_*.rs`; pure maths goes in `vr/`; `vr-ui/` decides and draws.
4. **Numbers are tunable.** A size, time or threshold is a `pub(crate) const` read with
   `solidcraft_vr::tune!(NAME)`, so it can be changed on a worn headset. An optional effect gets
   a switch the same way, so its cost can be measured.
5. **A changed button changes three things:** the code, the table in `vr-ui/control_layout.rs`,
   and that table's strings.
6. **Text shown to the user** is a key in `assets/locales/pending/vr-<slug>.json`, never a literal.
7. **Write the change down** in `docs/vr-fork-changes.md`: a Section 3 entry, and a Section 2
   line when a file that is not the fork's own changed.
8. **Line endings:** on Windows the files are a mix of CRLF (checked out by Git) and LF (written
   since). Keep what a file has: the Edit tool does; a script that rewrites a file must too.
9. **Builds:** never edit sources while a build of these crates runs; never `cargo clean`; never
   stop a build you did not start. Day to day only a compile check and a headset build are run;
   the tests run at milestones, so a test you break must be named in your report.
10. **`docs/vr.md` is out of date on buttons** (2026-12). Trust the code and `control_layout.rs`.
11. **Keep this map true.** If you rename, move or delete something it names, or add a behaviour
    a user would look for, change the map in the same piece of work.
    `python crates/vr-ui/.claude/skills/vr-build-install/scripts/check-map.py` lists every name
    and file here that is no longer in the code.

Recipes (also loadable as skills once you work in this folder):

| Task | Read |
|---|---|
| Compile check, headset build, install | `crates/vr-ui/.claude/skills/vr-build-install/SKILL.md` |
| A new tunable number or switch, with its row in the headset's settings menu | `crates/vr-ui/.claude/skills/vr-add-setting/SKILL.md` |
| A changed or new controller binding | `crates/vr-ui/.claude/skills/vr-change-binding/SKILL.md` |
| A new string shown to the user | `crates/vr-ui/.claude/skills/vr-add-string/SKILL.md` |

## 1. Where things are

| User sees / does | File(s) | Names to grep |
|---|---|---|
| The headset app's start: what every program hands the engine before its first command | app/host.rs, apps/solidcraft-headset/build.rs | `solidcraft_engine_app::install` (the commands that live in crates of their own; without it the first look at a command panics), `set_evaluation_source` (without it the models design files keep are not trusted), `expect_look`; log 3.73 |
| Frame loop | app/host.rs, vr-ui/lib.rs | `run` calls `vr.frame(`; `Vr::frame`; `Vr::step` |
| Raw buttons, sticks, poses | xr/input.rs, xr/session.rs | `HandInput` (`primary` = A/X, `secondary` = B/Y, `menu`, `stick_click`), `Button::next`, `PRESS`/`RELEASE`, `Session::hands` |
| Which input is which action | ui/vr_settings.rs, vr-ui/lib.rs | `VrSettings`, `Binding::of(left, right)`, `action_value`, action indices `GRAB` … `ACTIONS`, `let bindings = [&set.grab` |
| Control mode A/B (trigger and lower button change places) | vr-ui/control_mode.rs | `ControlMode::apply`, `SketchKeys::apply`; log 3.15 |
| Right B tap / hold (delete, Accept) | vr-ui/control_mode.rs, lib.rs | `BackHold`, `Held::Delete`/`Held::Accept`, `let b_deletes`, `delete_selected`, `HandDelete`; log 3.31, 3.54 |
| Right B in a sketch = Back | lib.rs, sketch_edit.rs, sketch_draw.rs, confirm.rs | `let right_b =`, `SketchEdit::back`, `SketchDraw::back`, `confirm::Watch::back` |
| Right A = Confirm / Accept / tool arc | lib.rs, confirm.rs | `let right_a =`, `confirm::Watch::ask`, `SketchEdit::confirm`, `confirm_or_arc`; A while dragging commits: `SketchEdit::commit`, `Handles::commit` |
| Left Y (the binding named `set.undo`) | lib.rs | It accepts, it does not undo: `(PUT_BACK, Act::PutBack)`, `finish_sketch`. In a sketch in mode A it holds the Dimension tool: `y_dimension` |
| Left X | lib.rs, browser_menu.rs | Browser menu (`BrowserMenu::take`, `x_else`); while drawing = next tool; while pulling a fillet = Chamfer (`Round::takes_x`) |
| Left menu button | context_menu.rs | `ContextMenu::read`, `Around`; with a tool arc open it pins the arc: `arc_menu`, `pin_arc` |
| Left trigger in a sketch (mode A) | lib.rs, sketch_draw.rs, sketch_edit.rs | add to selection `sketch_adds`, `SketchDraw::adding`; no snapping `free_of_geometry`; grid `SNAP_GRID_PULL`, `self.grid_pull`; Trim deletes `TRIM_DELETE_PULL` |
| Grips: move and scale the model | vr/grab.rs, lib.rs | `WorldGrab::update_with`, `self.grab.update_with(`, `let both = self.buttons.iter().all` |
| Left stick | lib.rs, sketch_draw.rs | undo/redo `STICK_UNDO_REPEAT_DELAY`, `Act::Undo`; polygon sides `SketchDraw::sides_step` (log 3.46; it ticks on every push); line level or plumb `align_toggle` (log 3.49); grid level `snap_centre`, `centre_after` (silent at either end); click `click_opens`. In the sticks stage the loop is `for hand in Hand::BOTH`; after `if i != Hand::Left.index()` only the left hand is left |
| Right stick | lib.rs, sketch_draw.rs, vr/view_snap.rs, grab_sphere.rs | in a sketch: tool ring `SketchDraw::flick`, `choose`; outside: standard views `view_glide`, `VIEW_SNAP_PUSH`; with the right grip: sphere size `GrabSphere::stick` |
| Tool ring (right stick, in a sketch) | sketch_draw.rs, ui/vr_sketch_draw.rs, lib.rs | `SketchDraw::carousel`, `carousel_models`, `CarouselItem`, `CYCLE`, `FAMILIES`, `family_of`, `ring_of`, `ring_label_board`, `let mut carousel_draws`; log 3.19, 3.55 |
| Favourite tools by thumb slide (hidden: `FAVOURITE_TOOLS` is 0; it stays hidden) | quick_tools.rs | `QuickTools::step`, `Slide`; log 3.16 |
| Drawing a shape (right trigger) | sketch_draw.rs, ui/vr_sketch_draw.rs, vr/sketch_draw.rs | `SketchDraw::take`, `take_right`, `SketchDraw::step`, `Stage::Drawing`, `first_point`, `follow`, `let_go`, `shape_done`; bridge `begin`, `press`, `place`, `set_size` |
| Sketch on a face / open a sketch | sketch_draw.rs, lib.rs, sketch_pick.rs | `Stage::Watching`, `Stage::Opening`, `SKETCH_ENTER_FULL`, `enter_full`, `SketchPick::open`, `sketch_hold`; log 3.28 |
| Pull a profile into Extrude | sketch_draw.rs, select.rs | `PullWatch`, `decide`, `SketchDraw::pull_out`, `Selecting::pull_out`; bridge `extrude`, `profiles_at` |
| Snapping and alignment while drawing | sketch_draw.rs, ui/vr_sketch_draw.rs, laser_tip.rs | `geometry_snap`, `SNAP_POINT_DEGREES`, `SNAP_CURVE_DEGREES`, `ANGLE_ALIGN`, `ANGLE_BOTH_WAYS`, `align_onto`, `ALIGN_ANYWHERE`; bridge `snap`, `snap_except`, `Snap`, `SnapKind`, `ModelSnaps`, `guides`; marks `laser_tip::guides`; log 3.34, 3.49, 3.50 |
| Snapping while dragging; size steps | sketch_edit.rs, vr/scrub.rs | `DRAG_SNAP_POINT_DEGREES`, `ORIGIN_SNAP_DEGREES`, `vr_sketch_edit::GeometrySnap`, `scrub::Level`; log 3.35 |
| Select tool: pick and reach circle | lib.rs, laser_tip.rs, sketch_edit.rs | `sketch_ray_ball`, `SELECT_REACH_METRES`, `select_ring`, `laser_tip::reach_ring`, `SELECT_HOLD`; log 3.48 |
| Select's box / line stroke | sketch_draw.rs | It is Trim's code: `Trimming` with `selects`, `SketchDraw::take_stroke`, `stroking`, `stroke_boxed`, `SELECT_STROKE`, `unselect_missed`; bridge `box_curves`, `crossed_curves`; log 3.33, 3.51 |
| Trim | sketch_draw.rs, lib.rs, ui/vr_sketch_draw.rs | `hold_trim`, `trim_hold_on`, `self.trim_b_was`, `Stage::Trim`, `trimming`, `trim_released`; bridge `trim`, `trim_path`, `trim_path_preview`; log 3.32 |
| Pick / drag sketch elements | sketch_edit.rs, ui/vr_sketch_edit.rs | `take_right_grip`, `take_right_trigger`, `begin_press`, `release`, `advance`, `Press`, `DRAG_START`; bridge `touched`, `within`, `drag_start`, `drag_to`, `drag_end`, `On`; double press `DOUBLE_TAP_SECONDS`, bridge `chain` (log 3.52) |
| Dimensions shown; their text size | sketch_edit.rs, ui/vr_sketch_edit.rs | `SketchEdit::vertices`, `SketchEdit::boards` (slot `SKETCH_DIMS`), bridge `dimensions`; `TEXT_HEIGHT`, `text_height`, `TEXT_FOLLOW`, `TEXT_STEP` (log 3.43) |
| Placing a dimension (Dimension tool) | sketch_edit.rs | `arm_dimension`, `dimension_hold`, `Step::dimension_key`, `pick`, `keep`, `give_up`; bridge `place_dimension`, `Draft`; log 3.44 |
| Changing a value by hand | sketch_edit.rs, vr/handles.rs | `start_scrub`, `write`, `Scrub`, `SCRUB_START`; bridge `value_axis`, `type_value` |
| Deleting (right B) | sketch_edit.rs, lib.rs | `on_value`, `delete_pointed`, `delete_held`, `delete_selection`; log 3.31, 3.54 |
| Microphone: seven ways to open it | lib.rs, sketch_edit.rs, control_mode.rs, spoken_sizes.rs, tool_call.rs, trigger_call.rs | right A held in a sketch: `MicHold`, `self.mic_hold.apply(`, `mic_on`; trigger held still: `SketchEdit::speaks`, `size_hold`, `QUICK_SPEAK`, `SPEAK_AFTER`, `SPEAK_MOVED`; pointer resting on a value: `pointed_speak`, `SPEAK_POINTED_AFTER`; aim `spoken_sizes::aim_on`; right A held on a tool's value: `value_held`; the tool arc held open, the hand on its microphone: `ToolCall::listens`, `arc_mic::listens`; the trigger pulled all the way on the model outside a sketch: `TriggerCall::takes`; closed whatever opened it (every early return of `Vr::step` must): `Vr::hush`, `SpokenSizes::close`; log 3.18, 3.29, 3.42, 3.66, 3.69, 3.71 |
| A value said to a tool's handle, or to a number of the tools window (A held with the ray on it; tapped it confirms) | lib.rs, control_mode.rs, spoken_sizes.rs, handles.rs, number_scrub.rs, panel.rs, ui/vr_handles.rs | `pointed_value`, `value_held`, `value_tool`, `HANDLE_SPEAKS`, `VALUE_HOLD_SECONDS`, `LISTENS`, `MicHold::spend`, `Handles::pointed`, `Panel::field_over`, `Aim::Handle`, `Aim::Number`, the last size said `spoken::last_size`, `take_number`, `number_scrub::say`, `said_value`; the line "Say a value" `VoiceLine`, slot `VOICE_LINE`; bridge `say`, `in_unit`, `Unsaid`, radius or diameter `Round::of_label`; log 3.66 |
| Speech, from the microphone to a size | app/speech.rs, app/host.rs, lib.rs, spoken_sizes.rs, vr/spoken.rs | `speech::start`, the frames' ends `Speech`, `vr.hear(`, `Vr::hear`, `SpokenSizes::listen`, `self.spoken.step(`, `SpokenSizes::heard`, `RELATION_WORDS`; bridge `set_size` |
| Which recogniser hears: the headset's own, else the app's own; whose microphone it is | app/speech.rs, app/speech/system.rs, app/speech/own.rs, app/speech/microphone.rs, app/speech/clips.rs, vr/system_speech.rs, apps/solidcraft-headset/android/java/io/tangencylabs/solidcraft/headset/OnDeviceSpeech.java, xtask/src/headset.rs | the thread `ears::run`, `With`, `System::find`, `System::step`, `Going::GaveUp`, `LONGEST_WAIT`, `Own::load`; the rules `Talk`, `Guard`, `meant` (what a final text never shown live must hold to count), any other of them handed on as doubted `Trust::Doubted` (vr/spoken.rs) but for `MADE_UP`, taken by the tool call only as a name `Names::read_surely`, `tidy`, `SYSTEM_SPEECH`, `SYSTEM_NEED_LIVE`, `SYSTEM_FREE_FORM`, `SYSTEM_OWN_WORDS`, `SYSTEM_RETRY_SECONDS`; the app's microphone handed to the headset's recogniser (so it plays no sound of its own) `Capture`, `System::hand_over`, `ToRate`, `SYSTEM_OWN_MICROPHONE`, `SYSTEM_MICROPHONE_GAIN`, the Java class's `feed`; test files in place of the microphone `clips::run`; the Java class is compiled and packed by the build tool; log 3.64 |
| Relations in a row on the sketch (A held) | relation_row.rs, lib.rs | `relation_row::Row::open(`, `Row::refresh`, `Row::choice`, `listens`, `on_mic`, `SketchDraw::relations_offered`, `apply_picked`; slot `RELATION_ROW`; log 3.40 |
| Relation list at the laser (A tapped) | relation_popup.rs, lib.rs | `relation_popup::Popup::open`, `Popup::choice`, `nudge`; slot `RELATION_POPUP`; log 3.27 |
| Relations applied | sketch_draw.rs, ui/vr_sketch_draw.rs | `apply_relation`, `apply_named`; bridge `RELATIONS`, `CONSTRUCTION`, `OFFERED`, `relations`, `relate_as`, `construct` (log 3.53) |
| Grab sphere | grab_sphere.rs, vr/grab_sphere.rs, ui/vr_grab.rs, sphere_veil.rs | `GrabSphere::step`, `ball`, `reach`, `look`, `HAND`; `Reach`; outside a sketch `Selecting::sphere_grip`; on a finished sketch `sketch_touched` |
| Laser, its end ball, the tool figure at its tip | lib.rs, laser_tip.rs, vr/marks.rs | `ray_end_looks`, `marks::end_radius`, `LASER_SKETCH_R`; `laser_tip::fade`, `Dashes`, `LASER_TIP_SCALE`; `cursor_ring`; log 3.17, 3.20, 3.21 |
| Pointing at parts outside a sketch | lib.rs, select.rs, ui/vr_pick.rs, ui/vr_point.rs | `Pointer::point`, `Pointed`, `DesignPointer`, `Selecting::press`, `RayPicker`; "Select other" `PickRing`, `PICK_DWELL_SECONDS` |
| Messages to the user | lib.rs, sign.rs, labels.rs | `self.pointer.say(` goes to slot `2 + i` in `boards()`, then onto the sketch: `let on_sketch =`, `SURFACE_SAID`; tool name `tool_named`, `SURFACE_NAME`; `Board`, `sign::Painter::paint`; log 3.45 |
| Haptics | lib.rs, xr/input.rs, confirm.rs | `let buzz = \|session` (scaled by the user's setting), `session.pulse(`, `Pulse::TICK`, `Pulse::GRAB`, `confirm::DID`/`REFUSED`/`NOTHING` |
| Belt | belt.rs, lib.rs | `Belt`, `Act`, `GROUPS`, `belt_act`, `belt_do`, `belt_boards`, `BELT_DWELL_SECONDS`, `self.belt.lock_select(` |
| File window: Open, Save As…, Export…, any command's file picker | ui/vr_files.rs, options.rs, belt.rs, lib.rs, app/storage.rs | `vr_files::install`, `Shared::ask`, `Waiting`, `vr_files::show`, `list`, `file_name`, `keyboard_keys`; `Pages::files`, `files_for`, `summon_files`; `EXPORTS`, `asked_files`, `belt_ask_files`, `belt_export`, `belt_opened`, `FileWait`, `file_news`, `save_quick`; places `Dirs::file_places`; log 3.62 |
| Browser menu (left hand) | browser_menu.rs, vr/browser_menu.rs, ui/vr_browser_menu.rs | `BrowserMenu::step`, `take`, `boards`, `let menu_step = browser_menu::Step`; log 3.4 |
| Tool arc | lib.rs, vr/tool_arc.rs, ui/vr_tools.rs, ui/vr_arc_contexts.rs, arc_icons.rs, arc_blur.rs, arc_mic.rs, kind_sign.rs | `ArcOpen::new(i, arc`, `take_arc`, `leave_arc`, `arc_hover`, `arc_boards`, `arc_models`, `ToolArc`; bridge `arc_tools`, `context_arc`, `fits`; what stands where `LAID_ARCS`, `ALL_ARC` (log 3.67; a tool added upstream needs a place there, two tests name it), the kind of work beside the item `KindSign`, `KIND_SIGN` (else before the name), `arc_kind`, `arc_label`; a tool's own 3D icon before its 2D icon's `Loaded::tool`, bridge `own_model` (log 3.70); presets `choose_preset` (log 3.24) |
| The arc opening on a microphone alone, the row coming up as the hand moves off it | arc_mic.rs, vr/tool_arc.rs, lib.rs, tool_call.rs, control_layout.rs | `arc_mic::first`, `MIC_FIRST`; `ToolArc::open_on_mic`, `come_up`, `drop_mic` (arranged it has none), `Entry::Mic`, `on_mic`, `mic_alone`, `opened_on`, `MIC_STEP`; it listens `arc_mic::listens`, what was said is dropped `SpokenSizes::give_up`; the words under it `mic_stood`, `VoiceLine`; log 3.71 |
| A tool called by its name (said while A holds the arc open), and the card that opens | tool_call.rs, tool_card.rs, lib.rs, sign.rs, spoken_sizes.rs, vr/tool_words.rs, ui/vr_tool_call.rs | the words to a tool `Names::read`, `BEFORE`, `AFTER`, `TAKES_BACK`, `fn form`, `fn among`, `fn called` (names of one word), `fn sounding`; what recognisers mishear (data, add rows there) vr/misheard.rs `WORDS`, `PHRASES`; the names tools answer to: bridge `callable`, `OTHER_WORDS`, `NOT_CALLED`, `meant`, `help`; `ToolCall::hold`, `ToolCall::let_go`, `ToolCall::read`, `Called::Unnamed` (the hand's pick after all: `struct Left`, `arc_left`), `tool_call::start`, `fn start_tool`, `ARC_LISTENS`, `CALL_AFTER`, `CALL_SAID_SECONDS`, `for_tools`, `take_called`; the card `Card::open`, `Card::stands`, `Card::closes`, `CARD_LIFT`, `CARD_STAYS`, `Look::ToolCard`, slot `TOOL_CARD`; log 3.66 |
| The same with the trigger: all the way on a face, edge, corner or part, outside a sketch (mode A) | trigger_call.rs, lib.rs (stage "speech holds"), select.rs, sketch_draw.rs, spoken_sizes.rs, tool_call.rs, ui/vr_point.rs | whose the press is and when it listens `TriggerCall::step`, `Did`, `takes`; what it was on `Selecting::press`, bridge `pressed_on`; the selection the tool starts with, bridge `select_pressed`; its words `ToolCall::hold_press`; no drag or pull `SketchDraw::drop_press`; a firm click shows nothing `SpokenSizes::unseen`; `TRIGGER_CALLS`, `TRIGGER_CALL_HOLD`; the pull itself `SPOKEN_TRIGGER_FULL`; log 3.69 |
| Tool picker (the arranged arc's "+") | lib.rs, vr/tool_picker.rs, ui/vr_tools.rs | `picker_step`, `PickerCarry`, `picker_boards`, `tool_picker::Picker` |
| Windows in the room (Browser, Options) | panel.rs, options.rs, window_frame.rs, ui/vr_browser.rs, ui/vr_tools.rs, ui/vr_options.rs | `Panel`, `window_hover`, `browser_frame`, `Options`, `window_frame::Frame`, `MenuRow`; number scrub `number_scrub::NumberScrub`; log 3.25 |
| Settings menu in the headset; live tuning | context_menu.rs, ui/vr_context_menu.rs, tune.rs, vr/tune.rs, switches.rs | `entries`, `Context`, `Entry { name: "solidcraft_vr_ui::`; `tune!`, `Poll::step`, `tune.json`; `Switches::read`; log 3.22, 3.37 |
| What a frame costs; switches that put the dearer way back, for measuring | switches.rs, sketch_edit.rs, sketch_draw.rs, panel.rs, app/host.rs | `Switches::read` (what is drawn); `KEEP_MODEL_SNAPS`, `KEEP_TOUCHED_SKETCHES`, `SKETCH_MODEL_TOUCH`, `SNAP_MODEL_EDGES`, `RELATIONS_REST`, `LAYOUT_STEP`, `HOVER_HZ`, `HOVER_STILL` (what is worked out); the numbers: `Report` (`vr.state`'s `frames`, the log every 30 s); log 3.60 |
| Control layout view | control_layout.rs, ui/vr_control_layout.rs | `layout`, `State`, `b.set(`, `b.within(`, `app.services.vr_control_layout.now`; log 3.38 |
| Undo / redo | lib.rs | `act_on`, `Act::Undo`, `Act::Redo`, `STICK_UNDO_REPEAT_DELAY`, `undo_held` |
| Section plane | lib.rs, ui/vr_section.rs, vr/section.rs | `Section`, `vr_section::take(app)`, `vr_section::place`, `section_moves`; log 3.26 |
| Handles on the model; fillet by pull | handles.rs, vr/handles.rs, ui/vr_handles.rs, round.rs | `Handles::take`, `self.handles.step(`, `Handles::vertices`, `round::Round`; log 3.7 |
| Origin widget | origin_widget.rs, lib.rs | `origin_widget_of`, `OriginLook`, `let origin_press`; log 3.6 |
| Controllers' models and tints | controllers.rs, vr/model.rs, lib.rs | `Controllers`, `Reader`, `Look`, `SHELL_HELD`, `self.shells.iter_mut()`, `TINT_STRENGTH` |
| Unsaved-changes question | lib.rs | `SaveQuestion`, `self.save_question.as_mut()` |
| Passthrough by "taking the glasses off" (a grip closed in the area beside the headset, pulled out); the little headset that shows the area | vr/pull_off.rs, vr/headset_mini.rs, pull_off.rs, context_menu.rs, lib.rs | `PullOff::step`, `Zone::tuned`, `Head::of`, `Press::tuned`, `pull_off::step`, `Gesture::read`, `hand_holds`, `pull_off::mini`, `headset_mini::vertices`, `Stand`, `Context::Headset`, `on_headset`, `at_head`; drawn by `vs_mark_near`, `marks_near`, `marks_near_glass`; log 3.63 |
| Scripted hands and `vr.state` (remote control, measuring) | remote.rs, app/control.rs | `VirtualHand`, `Vr::set_virtual_hand`, `Vr::state`, `self.virtual_hands.apply(` |
| What is drawn each frame | lib.rs | `let scene = Scene {`, `Scene`, `Gpu::draw`, `Gpu::place_signs`, `SHADER`, board slots `READOUT` … `BOARDS` |

## 2. How the layers talk

- Dependencies: `app/` uses `vr-ui`, `ui-egui`, `xr`. `vr-ui` uses `ui-egui`, `vr`, `xr`. `vr`
  uses `xr` only. `ui-egui` uses none of them: `ui/vr_*.rs` never sees a headset type and `vr/`
  never sees `SolveApp`.
- `vr/`: maths and state machines (`ToolArc`, `WorldGrab`, `scrub::Level`, `spoken`, the `tune!`
  registry), tested without an app.
- `vr-ui/`: the frame. It owns `Vr`, reads the controllers, decides and draws. It reaches the
  design only through bridge functions.
- Bridge (`ui/vr_*.rs`): plain functions on `&SolveApp` or `&mut SolveApp` in the app's own
  terms (sketch ids, `Sel`, the design's units, command ids). Model decisions stay there, on
  exact geometry and through commands. Imported as `bridge` (`sketch_draw.rs`) or `edit`
  (`sketch_edit.rs`). Example: `vr_sketch_draw::set_size(app, label, expression)` types a size
  into the running tool's box as the desktop would.
- Hook in an upstream file: where upstream code must behave differently for the headset, the
  upstream file gets a `thread_local!` with a `pub fn set_…`, a bridge function wraps the setter,
  and `vr-ui` calls it every frame. Nothing else sets it, so the desktop is unchanged. Example:
  `bridge::angle_both_ways(…)` in `sketch_draw.rs`, to `vr_sketch_draw::angle_both_ways`, to
  `sketch_dims::set_angle_both_ways`, read by `both_ways`. Others: `set_axis_free`,
  `set_angle_align`, `sketch_tools::set_align_anywhere`. Every such change is listed in
  Section 2 of `docs/vr-fork-changes.md`.
- Shared slots in `app.services` (`vr_control_layout`, `vr_controller_inputs`, `vr_context`,
  `vr_reference`, `vr_display`): the frame writes, a view in `ui/vr_*.rs` reads.
- Caches: `app.session.revision` goes up on every frame of a sketch drag and on every selection
  change. A cache keyed on it misses for a whole drag; key on what the cached thing depends on.

## 3. Naming traps

- "Tool ring" in the docs is `carousel` in the code (`SketchDraw::carousel`, `CAROUSEL_*`,
  `RING_*` in `sketch_draw.rs`). Other rings are other things: `cursor_ring` (grip point on the
  model), `PickRing` ("Select other"), `laser_tip::reach_ring` (Select's reach circle).
- The tool arc (`ToolArc`, right A outside a sketch) is not the tool ring; "arc" is also the
  sketch shape.
- `HAND`: `grab_sphere::HAND` is 1, the right hand, and is used across `lib.rs` for it;
  `browser_menu::HAND` is 0, the left. Elsewhere `Hand::Right.index()`, or locals `r` and `l`.
- `SELECT` in `lib.rs` is an action index (the trigger by default); `vr_sketch_draw::SELECT` is
  the Select tool; `select.rs` / `Selecting` is selecting outside a sketch.
- The `UNDO` action and `set.undo` (left Y) accept; undo and redo are the left stick.
- After `ControlMode::apply` in mode B, "trigger" means the Select input, not the physical
  trigger. `self.trigger_pull` and `self.left_pull` are read raw, before the swap.
- Two `Input` enums (`vr_settings::Input`, `vr_control_layout::Input`) and two `ControlMode`s
  (`vr_settings::ControlMode` is the A/B setting; `control_mode::ControlMode` is the swapper).
- "Ball" and "sphere": `GrabSphere::ball()` is the grab sphere; `sketch_ray_ball` is the Select
  laser's pick point and reach (nothing is drawn as a ball); `ray_end_looks` is the small ball
  at each laser's end; `sphere_veil.rs` is the sphere drawn over dimension text.
- The Dimension tool: `SKETCH_DIMENSION` in `lib.rs` is the desktop command; the headset's own
  hold is `arm_dimension`, `dimension_hold`, `y_dimension`. `SKETCH_DIMS` is a board slot.
- `vr_sketch_edit::open` is none while a dialog is open; `vr_sketch_edit::in_sketch` is true
  with one.
- Menus: the Browser menu (left X), the context menu (left menu button), the belt's group
  lists, a window's "More" menu (`MenuRow`), and `arc_menu` (the menu button on a tool arc).
- "Window": the hidden desktop window carries the logic; the windows in the room are `panel.rs`
  (the Browser's, field `panel`) and `options.rs`. `WINDOW` is a board slot.
- Handles: `handles.rs` is values on the model; `window_frame::Handle` is a resize corner.
- `tune!` names are the module path of the place that calls `tune!` plus the constant's name.
  Move a constant or its reader to another module and the name changes; the `Entry { name: … }`
  strings in `context_menu.rs` must follow by hand.
- Board slot constants (`READOUT` … `BOARDS` in `lib.rs`) are a chain, each defined from the
  next; `boards()` uses a bare `2 + i` for what is said to hand `i`.
- Haptics: `buzz` scales by the user's setting; a direct `session.pulse(` near the top of
  `step`, before `buzz` exists, does not.
- "Pick": `PickRing`, `sketch_pick` (the list of sketches), `vr_pick` (rays on parts),
  `RayPicker`, the tool picker (`picker_step`).
- `pull_off` is two files: `vr/pull_off.rs` (the gesture, with no app in it) and
  `vr-ui/pull_off.rs` (the frame's part of it). In `context_menu.rs` the name `pull_off` is the
  maths crate's. Its "area" is `Zone`; "the little headset" is `headset_mini`.
- Strings that look like text keys but are ids: `vr.select`, `vr.construction_line`,
  `vr.preset.*`, `vr.row.microphone`, and the control channel's `vr.state`, `vr.hands`.
