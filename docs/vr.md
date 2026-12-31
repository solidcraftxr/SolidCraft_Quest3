# VR viewer

Status: the first step of #2172, a simple viewer. The design stands in the room in front of you
in a VR headset, and you hold, turn and scale it with the controllers, point at its corners, edges
and faces to select them, hide and isolate its parts, cut it with a plane held in the hand and
pull an assembly apart. The window on the desktop works as ever. Moving parts and joints are later steps (see
Next).

Off by default. Nothing of it runs, and no VR software is touched, unless it is asked for.

## Using it

1. Start the VR software (SteamVR, or Meta Quest Link). The [OpenXR loader](#the-openxr-loader)
   must be beside the program.
2. Start SolidCraft with `--vr`, or with `SOLIDCRAFT_VR=1`, or turn on Preferences › XR
   › **Start in VR** and press **Restart now** beside it (it shows where a restart would change
   something: ticked and VR not running, or VR running and not ticked). **Disconnect** ends a
   running VR view without a restart. `SOLIDCRAFT_VR=0` turns a saved choice off for one run.
3. Put the headset on. Once a design with a model is open in the design view, the model appears
   about 0.6 m in front of you and a little below your eyes, about 0.4 m across, upright, with
   the side the window's camera shows toward you.

The defaults are for a controller with a trigger, a grip, a stick and two buttons (most have
that); every one is a setting (Preferences › XR › VR, below), applied at once.

| Input | What it does |
|---|---|
| Point | The ray (a line 1.4 mm across, in the theme's primary colour, lighter while the trigger is held) stops at what it points at (or at the belt, when that is nearer), with a small glass ball at its end: drawn as the grab sphere is (clear in its middle, darker toward its edge, so a corner under it stays in sight) in the line's colour, 4 mm across up to half a metre from the eyes and growing with the distance past that so it looks as big (at most 3 cm), on what the ray meets (the model, a sketch's plane, the belt, a window, a tool arc card) or at the ray's free end when it meets nothing; both hands' rays have one. The corner, edge or face under it lights up (in the window too) and a sign says what it is (Selecting, below). |
| Trigger (Select; a pinch with tracked hands) | Selects the corner, edge or face pointed at (the right hand's: the one its grab sphere is on, while it is on one); with the other hand's grip held, adds it to the selection or takes it out; a second press straight after selects its whole part; pointing at nothing, clears the selection. On the belt: opens a group, or does an item. |
| Grip (Grab; a closed hand) | One hand holds the model like a thing in the hand, whatever the other hand's ray is on; both hands scale it (and move, or turn, as set). The right grip going on while the grab sphere is on a corner, an edge, a face or a sketch profile selects that instead (added to the selection while the left grip is held, which goes on holding the model), and held and pulled out of a profile or a flat face starts Extrude on it, pulled off an edge or a corner starts Fillet on it (Selecting, below). |
| Right stick up, down (the right hand holding nothing; the left may hold the model) | The grab sphere bigger, smaller (below). In an open sketch its size also says what a press takes: at its smallest (where it starts) the one thing it is on, at the next every point and every curve in it together, and from the third on the closed shapes it is over with them. |
| Right stick left, right in an open sketch the trigger draws in | The drawing tool: the kind of shape before, or the next (a line, a rectangle, a circle, an arc, a slot, a polygon), before a shape or under one. While the trigger holds a shape or one is under way, and for two seconds after the stick picked a tool, down and up go through the ways of drawing that kind (a rectangle from its centre, a circle through three points) in place of sizing the sphere. The tool carousel stands over the stick ("Drawing a sketch", below). While the selection fits a relation (and no shape is held), left and right pick the relation instead, which the right A then applies; up and down size the sphere ("The relation list", below). |
| Left stick left, right in an open sketch, or while the other hand pulls, drags or draws | The snapping's centre a tenth as big, or ten times: the step everything snapped keeps to with the stick at rest (1 mm to begin with; forward is ten times it, back a tenth). The step stands over the stick while the thumb rests on it ("The snapping's step", below). |
| Right trigger in an open sketch (no tool, or a drawing tool), or pressed on a flat face and dragged | Draws with the current drawing tool (the Line to begin with): a press and a drag one shape, from where it went down to where it is let go, on a face in a new sketch opened there; quick presses a point each (a polyline with the Line tool); the points snap onto the sketch's and the model's points and curves near the ray, marked in the room. Held in a closed region and the hand pushed or pulled along its aim instead: Extrude on the region, the hand pulling its distance. The right stick picks the tool (above; while the trigger holds a shape the left X and Y step through more of them); while a shape is under way the left trigger snaps its size and the left stick picks the step ("Drawing a sketch", below). |
| Right grip in an open sketch, the grab sphere on a point, a curve, a dimension's value or a relation's glyph | Held and moved: drags the point or the curve, the solver keeping the constraints, or changes the value (the hand up bigger, down smaller); twisted about the sketch's normal past 8° while it drags, also turns a curve or a selection about where it took hold, as far as the constraints let it; let go without moving (a tap): selects what the press takes at the sphere's size (added while the left grip is held, so press after press gathers a selection, and a drag on any of it then moves all of it together; one element alone stays selected, its relations on offer), and a tap on what is selected already takes it out of the selection, the rest staying; a drag leaves what it dragged selected; while it drags or changes a value the left trigger held snaps it, a tick in the right hand at each step (the left grip snaps nothing); held, the right B deletes it (the whole selection when it is in it). While the left X is held (or the Dimension tool is armed from the tool arc), picks the point or the curve for a dimension instead. On nothing, it holds the model as ever ("Editing and dimensioning a sketch by hand", below). |
| Left X held in an open sketch (pressed with the right trigger and the right grip let go) | The Dimension tool while it is held: the right grip picks for a dimension. Let go, the grip goes back to its own work (below). |
| Trigger with the ray on a handle on the model, or grip with the grab sphere touching one | While a tool runs: pulls that value with the hand (an extrude's distance by its arrow, its taper by its outline, a fillet's radius or a chamfer's distance by its arrow); the other hand's stick sets how far and its trigger held snaps, a tick at each step; the other hand's grip still moves the model ("Handles on the model", below). |
| Left X, while the right grip pulls a Fillet it started off an edge or a corner | Turns the Fillet into a Chamfer of the same edges and size, and back ("Pulling an edge or a corner round", below). Otherwise X is left to what else reads it. |
| Stick, while a hand holds the model | Moves and turns nothing: the hands alone move and turn the model. The sticks do what they do with nothing held: the right one sizes the grab sphere while only the left hand holds the model, and on the Browser's window the stick scrolls it. |
| Left menu (the three lines), pressed | The Browser menu at the left hand, as the button goes down, on the Features: the design's groups, to the right a group's items, further right an item's buttons in its row; the columns slide against the hand as the tool arc's row does. Pressed again, it goes ("The Browser menu", below). Held, it does nothing more. |
| Left hand moved 7 cm to the left of the Browser menu's groups | Closes the Browser menu, as B does. |
| Right menu button (on a controller that has one for apps) | Nothing. |
| Right A, while a tool's dialog with an OK is open | Confirm: runs the dialog's OK. The feature is made and the tool closes; an OK the dialog refuses leaves it open, saying why (below). |
| Right A, otherwise | The tool arc, held: with speech on, a microphone first (say a tool's name, or move left or right off it for the tools); then the tab's tools in a row in front of the hand; move along it, raise or lower the hand (or tilt the controller) for the columns above and below a tool, let go to start the one under it. |
| Right B | Back: cancels the open dialog, or else stops the running tool; with neither, nothing (it undoes nothing; below). While the Browser menu is open: closes it, and nothing else. With something selected (and B nothing else's), a tap clears the selection and a hold of 0.3 s deletes it, the right grip held or not ("Deleting with B", below). In a sketch with nothing selected, held 0.3 s it finishes the sketch. |
| Left menu (three lines), while the tool arc is open | Arrange the tool arc; again, keep the layout and close it (below). |
| Left Y | Undo: the last step undone, one a press (held, it undoes no more). While the right trigger draws a shape it is the drawing's instead: the drawing tool before ("Drawing a sketch", below), and nothing is undone. |
| Left X | While the Browser menu is open: accepts what the left hand is on (a row's button is pressed, an item selected), and nothing else reads it. While the right trigger draws a shape: the next drawing tool ("Drawing a sketch", below). Otherwise left free, but for the X above. Redo is in the belt's Edit (with Undo), and can be given a button in Preferences. |
| A grip closed in the area beside the headset, pulled out of it | Passthrough on, or off: the real room around the model (below). |

**Confirm and Back.** The right hand's two buttons end what a tool started, without pointing at
the tools window.

| State | Right A (Confirm, the tool arc) | Right B (Back) |
|---|---|---|
| A tool's dialog with an OK is open (Extrude, Fillet…) | Runs its OK; no tool arc opens | Cancels it |
| A dialog without an OK is open (a new sketch's plane question, Measure) | The tool arc | Closes it |
| A shape the right trigger began is under way (the trigger held mid-drag, a polyline, a rectangle's first corner, an arc waiting for its last point, a sketch a face drag just opened) | The tool arc | Ends it where it is (what is drawn stays), stops the tool the trigger started and undoes nothing; held, it stays that press's |
| A tool runs (a sketch's drawing tool) | The tool arc | Stops it as Esc does: a line's chain first, then the tool |
| The right grip holds a point, a curve, a dimension's value or a relation's glyph of an open sketch | The tool arc | Deletes it (the whole selection when it is in it), a drag ending first; until the grip is let go, B again does nothing |
| A dimension stands on an open sketch, placed with the left X held or the Dimension tool armed | Keeps it at its value (an armed tool stays armed for the next) | Takes it back, the sketch as it was |
| The Dimension tool is armed from the tool arc, nothing standing | The tool arc | Takes the point picked back; with none, disarms the tool |
| A sketch is open, the carousel over the right stick lists the relations the selection fits, and a flick picked one less than two seconds ago | Applies the relation in the carousel's middle to the selection (one undo step, the selection kept); no tool arc opens | Nothing |
| A sketch is open, no tool | The tool arc: the sketch's tools, Finish Sketch among them | Nothing |
| Nothing is open | The tool arc | Nothing |
| The hand holds the tool arc open | The arc's own: arranging, picks a tool up and drops it | The arc's own: arranging, takes a tool out |
| Something is selected, and none of the above takes B | The tool arc | A tap clears the selection; held 0.3 s, deletes it ("Deleting with B", below) |
| The headset asks whether to delete more than the selection | Deletes | Keeps everything |

**Deleting with B.** With something selected (by the trigger, a box or line selection, or the
grab sphere's grip) and B nothing else's (no dialog, menu, tool arc, list at the laser, shape
under way or tool running), the right B acts as it is let go: a tap (let go within 0.3 s) clears
the selection, a hold of 0.3 s deletes it, once, whether the right grip is held or not. In an
open sketch the delete is the window's (`sketch.delete`, one undo step). In the model it is the
desktop's Delete with its check first: where deleting would take more than what is selected (the
features that depend on it), the right hand says what and "A deletes, B keeps", and waits. In a
sketch with nothing selected, B held 0.3 s finishes the sketch (as the left Y does), and the left
grip with B holds the Trim tool only while nothing is selected. The hold time is on the context
menu ("Hold B to delete the selection or finish the sketch").

**Control layout.** Options › Control layout (at the bottom of the page list, also on the
context menu) shows both controllers in line drawings at the window's sides, and between them,
for each button, the trigger, the grip and the stick, what it does now, how (press, hold, drag,
with another button held) and its live reading. Across the top, the contexts the session is in
(the model or a sketch, the tool, a menu), the innermost lit; under each controller's name, what
that hand's pointer is on or holds (a window, a sketch element, a handle being pulled; "Pointer
free" otherwise). The labels keep their places as the contexts change, so nothing jumps.

Confirm is the dialog's own OK (Dialog OK, `ui.dialog_ok`, which runs OK as Enter does on the
desktop), run by the dialog in the window's next frame: what it checks, what it refuses and the
one undo step it makes are the dialog's. The press is felt as a light tick. Once the dialog has
closed the controller's sign says Done. An OK the inputs cannot make is refused by the dialog,
which stays open and shows its error in the tools window as its card does on the desktop; the
controller buzzes (short, stronger than a tick) and its sign says the same words. While a
feature is being computed the dialog says so and the answer comes when it is in. Where Enter is
not OK on the desktop (a table that takes it for its cells, a material being edited), Confirm is
the view's corner OK, as the tools window's button.

Back is the first of these that applies: the open dialog's own Cancel (the view's corner one, as
the tools window's button; also a new sketch's plane question, for which that window draws no
Cancel); the running tool stopped as the tools window's Done and the desktop's Esc stop it. Each
is felt as a light tick and said at the controller. With neither, Back does nothing at all: no
word, no buzz, and nothing undone (Undo is the left Y's), so a press meant to cancel never takes a
step away. Back is not Cancel Sketch: with a sketch open and no tool it does nothing, and Finish
Sketch is on the tool arc and in the tools window. The hand holding the tool arc open keeps its
buttons for the arc (below), so Back and Confirm do nothing there.

Both are settings (Preferences › XR › VR › Buttons: Confirm, Back). Confirm may share its
input with the tool arc, as out of the box: the press confirms while a dialog with an OK is open
and opens the arc otherwise, never both. Settings saved before (layouts older than 8) are
brought over once, as they are read: Confirm and Back get the right A and B only where no other
action has that button on that hand, so no input starts two things (a Back or Confirm left
without a button can be given one in Preferences).

Undo is on the left Y out of the box, a step a press; the left X has no action (a drawing and
the sketch's Dimension read it), and Redo has no button of its own: it is in the belt's Edit,
with Undo, and Preferences › XR › VR › Buttons can give either a button. Settings saved before (layouts older than 9) lose Undo on
the left X and Redo on the left Y once, as they are read, where that hand still had the old
default (that button alone; an Undo or Redo whose left-hand inputs were changed, and whatever
they have on the right hand, are kept). Settings saved before layout 10 then get Undo on the
left Y once, where no action has that button on the left hand (one the user put there keeps
it).

**No ring menu.** The headset has no ring menu at the hand: Select acts as it is pressed and
holding it opens nothing, and neither menu button opens a ring (the left one is the Browser
menu's, below; a right one does nothing). Put back and Passthrough are in the belt's Room, Undo
and Redo in its Edit, an item's eye and Isolate in the Browser menu. Section (a section plane at
the tip of the controller pressed: what lies on your side of it is cut away; Select with that
hand leaves it in the model; pressed again, it goes; only the headset is cut) and Put back are
actions Preferences › XR › VR › Buttons can give a button; out of the box they have none.
Settings saved by a version with the ring menu (its button, its slots and groups, what its part
actions acted on, its size, bubble growth and group wait, and how long Select was held for it)
are passed over as they are read; every other setting is kept as saved.

**The grab sphere.** A small see-through ball rides on the right controller, beside its grip:
3.2 cm to the left of the grip, 2 mm down and 4 mm ahead (a starting place set by hand in the
headset, tunable live; see "The controllers", below), and moved
with the controller by its fit (Preferences › XR › VR › Controllers): glass, clear in its middle and darker toward its edge, its
far side seen through the near one. It is drawn in the theme's shadow colour, and in its error red
while it is on something of the design; a big one fades (fully drawn up to twice its middle step's
size, a third as strong at twelve times it). It is a pointer held in the hand. With nothing open, the
corner, edge or face it is on of the bodies it touches, or the closed shape of a shown sketch it
is in, lights in the ball's red, and the right trigger or the right grip selects it (Selecting,
below). What it touches is decided on the bodies' exact shape (a body's exact box only rules it
out; then its exact distance from the ball's middle within the radius, or the middle inside it),
never on what is drawn. Hidden bodies, bodies faded outside the component active and see-through
frame members are not touched, as the ray passes them; it is on nothing of the bodies while a
dialog, a tool or a sketch is open. In an open sketch (no dialog open) it is on the sketch's own
points, curves and dimensions' values instead, which the right grip drags, changes and dimensions
("Editing and dimensioning a sketch by hand", below). It moves nothing by itself: with the ball on no corner, edge, face or profile
(beside the model, or deep inside a body) the right grip holds the model as the left one does,
alone or joining the left to scale and turn it. Bodies are moved with the Move tool.

Its size is the room's (not the model's): 0.53 cm (the first), 1 cm or 1.87 cm across its radius.
With nothing open its size chooses nothing: at every size, the smallest too, it is on a corner,
an edge or a face of a body, or in a shown sketch's closed shape, which the right grip pulls out
into an Extrude ("Pulling a profile out", below). In an open sketch whatever is alone in the
sphere is taken at every size too (a point, a curve, a dimension's value, a relation's glyph, the
closed shape it is over), so a line is picked for a dimension with the smallest sphere. What it is
on is found the same way at every size (a point first, a closed shape last); in an open sketch
its size says what a press takes with it (`grab_sphere::Reach`, `vr_sketch_edit::Choice`,
`vr_sketch_edit::within`), all of it lit in the sphere's red while it hovers: at the smallest, the
one thing it is on, as before; at the next, every point in it and every curve it reaches (on the
curve's exact shape), together; at the largest, and at every size it grows to past it, every
closed shape it is over too (one its middle is over, or whose boundary passes within it, on its
exact pieces; lit round its whole outline). A dimension's value, a relation's glyph or a closed
shape alone in it is still taken alone.
Push the right stick up for the next size and down for the one before (a buzz at each; up at the
largest buzzes nothing); held up at the largest for more than a third of a second it keeps growing,
1.8 times a second, up to 60 cm, and down then puts it back to the largest step. The size eases to
the one asked for. The stick sizes the ball only while its up and down do nothing else: not while a
hand holds the belt or carries a window (they push and pull those), not on the Browser's or the
Options window (it scrolls them), not while the right hand holds anything or reaches along the
tool arc. The left hand holding the model leaves it free: it sizes the ball then
as with nothing held. Its left and right still undo and redo (in an open sketch they pick the
drawing tool instead, and while a shape is drawn, and for two seconds after the stick picked a
tool, its up and down pick the way of drawing it and size nothing: "Drawing a sketch", below). With the stick's labels on (off by
default), "Smaller" and "Bigger" are written beside the stick while it sizes the ball.

**The tool arc's microphone.** With speech on, the right A held outside a sketch first shows a
microphone alone, where the arc's middle is. In the accent it listens: say a tool's name ("extrude",
"open the fillet tool"), the words standing under it, and the tool starts, its card over where the
arc was; "close" closes both. Move the hand left or right off it (1.9 cm, or 10° of the wrist) and the
arc's row comes up round it, the hand on the tool beside it: to the left the one the arc opens on
(below), to the right the next (the other way about where that is the row's last). The
microphone stays the row's middle item, dark and deaf until the hand is back on it. Let go on it with
no name said, the arc closes and nothing starts. "Tool arc: opens on the microphone alone" in the
headset's settings switches it off: the arc then opens on that tool with the whole row and listens
while it is held. So it opens, but without listening, while speech is off or no recogniser is ready.

**The tool arc.** Hold the right A (while no dialog with an OK is open: then A confirms it,
above): the tools of the tab the tools window shows (the one chosen
there, else the ribbon's; while a sketch is open, the sketch's tools, "The tool arc's contexts",
below) stand in a curved row in front of the
hand (where the controller's aim starts, ahead of the grip), as icons alone (no words, no background: 4.5 cm across, 7 cm apart, the row's middle 11 cm out along the
controller's ray, so the icon it opens on is where the controller points, the row curved with a
radius of 62.5 cm), opening on the tool
that is open (else the one last
started from the arc, else the one the tab's arranged arc opens on, else New Sketch in MODEL's
arc, else the first that can start). Each icon of the row (twelve at most) stands for one kind of
work and is the tool of it used most; the rest of that kind are in its columns (below). MODEL's row
is, from left to right: Axis and point, Plane, Sketch, Solid (Extrude), Hole and joint, Edge
(Fillet), Face (Press Pull), Wall (Shell), Body (Combine), Move and copy, Measure, Design
(Parameters): what a sketch stands on to the left of it, what is done after it to the right. The
other tabs are laid out the same way (`LAID_ARCS` in `crates/ui-egui/src/vr_tools.rs`), and so is
the All preset, the common tools of every tab in twelve kinds. Form's tab and a drawing's, which
hold few tools, show the ribbon's front buttons in its order. The icons pop in over 0.22 s with a
slight overshoot, each 0.025 s after its neighbour nearer the middle. The pick is a true pointer:
where the controller's ray crosses the row (move the hand along it, turn the controller left or
right, or both), and the icons slide twice that the other way, so the next ones come under the
ray. The icon the ray is on, where it is drawn, is the one the hand is on (a tick at each change;
between two icons it stays until the crossing is 0.6 of a spacing past it): an icon every 2.3 cm
of the hand or 12° of the wrist (the first neighbour at 7.3°). The ray ends on the front of that
icon's box (the face toward you) in its small glass ball, 5 mm toward you from it (Point, in the
table above), straight from the controller while it points at
the icon, bending only where the pick holds an icon beside it (between two, past a column's end).
When the pick moves to another icon the end eases from the old icon's front to the new one's in
0.09 s (critically damped, following the old icon as it slides), so it never jumps or leaves the
two icons for empty space. The one the hand is on has an even outline in the VR accent round its
whole shape (about 2.7 pixels of the headset's view at any size or distance; its own colours as
they are; none round glass parts), a flat icon an accent frame, easing in and out. It grows to 1.2
times (5.4 cm), rises 1.2 cm, swings gently about its up (10° either way and back in 2.5 s, a slow sine;
it never turns round) and bobs 4 mm; the others stand still. While the arc is open
the name of what the hand is on stands inside the controller holding it (below, "The hovered
name"); it is the only place the arc says it. The row
follows the hand a little in and out and turns a little with the controller only while the hand
moves sideways (faster than 3 cm a second, and faster than it moves up or down), so reaching up
or down, in or out, or turning the wrist leaves it where it is; the turn that points counts from
where the row has turned to.

Raise the hand, or tilt the controller up, for the column above a tool; lower it, or tilt down,
for the column below. Both count together: the rise is how much higher the ray passes the row
than it did as the arc opened (its distance to the row taken as 4 cm at least). Past 2.8 cm up
(14.3° of tilt) or down the column opens, so leaving the row takes a deliberate move, and it
closes once the rise is back within 1.4 cm. From there each entry is 2 cm of rise more (10.3°
near level): the second at 5.5 cm, the third at 7.5 cm. The column slides toward the hand at twice
the rise past 2.8 cm, until its
last entry is level with it; the entry level with where the hand points is the one taken, and it
stays so until the hand points 0.6 of an entry past it. A column's icons are 3.2 cm across, 6 cm
apart, standing at a fixed three-quarter turn (25°) without turning or swinging; the one picked
grows to 1.4 times. Moving sideways with a column open moves to the neighbour's column at the same height, with
a tick at every change. What stands there (each column eight at most):

- **Below** a tool: more of the same kind of work, the likelier nearest the row (below Extrude:
  Revolve, Sweep, Loft and so on).
- **Above** a tool: what is closest to that kind of work (above Extrude the ready shapes, Box
  first; above Move the mirror and the patterns). Many tools have nothing above them.

Every tool the tab shows is in its arc once; a tool added to a tab later stands at the end of a
column with room. MODEL's arc also has the five tools of INSPECT for measuring a part. A way out
(Finish and Cancel of annotating, the parent of the active component) is there only while there is
something to leave, as on the ribbon and in the tools window. Where the arc shows the ribbon's
order, below a tool is the rest of its panel, above it the other panels' tools that are not in the
row, the nearest panel first.

Let go to start it, exactly as its button in the tools window does: a tool, a dialog or a new
sketch, and a dialog turns the window beside the belt to the tools. Its icon flies into the
controller's tip and shrinks over 0.16 s while the others shrink away. With a tool open, letting
go without the hand leaving the icon the arc opened on is only a look: nothing starts again. A
tool that cannot start now is faded (greyed); taken anyway, the controller's sign says why. The hand on the arc
neither points nor clicks, and its other buttons, grip and stick do nothing until it lets go. Its
button is a setting (Preferences › XR › VR › Tool arc); bound to Confirm's (as out of the box),
Confirm takes the press while a dialog with an OK is open. Settings saved before the arc get it on the right A only where no other action
has that button.

**The tool arc's contexts.** Opened while a hand is on something in the design, the arc shows the
tools for that instead of the tab's: the opening hand's grab sphere or ray first (lit, not yet
selected), else the other hand's, else what is selected. A corner, an edge, a face, a sketch's
profile, a part (with the selection filter on parts, the part the ray points at; or a body or a
placement selected, as after the double press), or a selection of several of these kinds (Mixed);
with none of these, the tab's arc as ever. What a hand is on wins over a selection of another
kind; of the same kind it means the selection and it. The name at the controller says the context
first ("Edge · Fillet"). A tool taken from it selects what the hand was on first, through the same
selection the trigger's press makes (joining a selection of its kind, else in its place), then
starts, so it begins with its pick as on the desktop after a click. While a sketch on a plane is
open, the arc is the sketch's whatever a hand is on: with nothing of the sketch selected, its
drawing tools first, and Finish Sketch, which Back does not do; a drawing tool taken from it is
the one the right trigger draws with from then on ("Drawing a sketch", below). With some of the
sketch's curves, points or relations selected (the grab sphere's right grip selects them, the
left grip held gathering more), it is the sketch selection's: the relations, Normal/Construction,
Dimension and Delete, and of them only those that fit what is selected, in one row (two lines:
Parallel, Perpendicular, Equal, Collinear, not Concentric). A relation fits when its command takes
the selection whole at once (`CommandSpec::for_selection`, as its button applies it on the
desktop; one that would wait for more picks, which the headset cannot give, is not offered);
Normal/Construction a curve selected; Dimension one or two curves or points (its value is then
placed with the trigger); Delete anything selected. With none fitting, its whole layout shows,
each tool saying why it cannot start. Taken, it is done at once as its button does it: a relation
is made (one undo step) and the selection cleared, as the window clears it, so the next A shows
the drawing tools again; Delete deletes the selection as the Delete key does; Normal/Construction
turns the curves and, as the window does, keeps them selected. Each context's own layout (every
tool checked to take that preselection on a block, the sketch's every tool to start in an open
sketch; columns below the row's items):

| Context | Row (column below) |
|---|---|
| Corner | Point at vertex (Point), Axis through two points (Axis), Plane through three points (Plane), Measure |
| Edge | Fillet, Chamfer, Axis along edge (Axis), Plane through two edges (Plane along path), Point at centre (Point at two edges), Measure |
| Face | New Sketch, Press Pull (Offset Face, Replace Face, Split Face, Delete Face), Shell, Draft, Offset Plane (Plane at angle, Tangent plane, Axis normal to face), Hole, Measure |
| Profile | Extrude, Revolve, Sweep, Loft, Edit Sketch |
| Part | Move (Align), Mirror, Rectangular Pattern (Circular, Path), Combine (Split Body), Scale, Appearance (Material) |
| Selection (mixed) | Measure, Appearance, Plane |
| Sketch (a sketch open) | Line (Inscribed Polygon, Center to Center Slot), 2-Point Rectangle (Center Rectangle, 3-Point Rectangle), Center Diameter Circle (2-Point Circle, 3-Point Circle), 3-Point Arc (Center Point Arc, Tangent Arc), Dimension, Trim (Offset, Fillet, Normal/Construction), Finish Sketch |
| Sketch selection (a sketch open, some of its curves, points or relations selected) | Horizontal/Vertical, Coincident, Tangent, Equal, Parallel (Perpendicular), Fix (Midpoint), Concentric (Collinear, Symmetry), Normal/Construction (Dimension, Delete): only those that fit the selection, in one row |

Each context's arc is arranged as a tab's is (the menu button while it is open: carry, "+", Reset
to its own layout) and kept apart from the tabs' and the other contexts' (under the context's key
among `tool_arcs`, the sketch's `@sketch` and `@sketch_selection`; the narrowing to what fits
applies to an arranged one too); its "+"s offer every MODEL tool (the sketch's every
SKETCH tool). Preferences › XR › VR › Tool arc › Reset
context arcs puts every context's own layout back (Reset tool arc layouts does the tabs').

**Tuning the tool arc, and the pick's workings.** Preferences › XR › VR › Tool arc (also in the
headset's Options) has a slider for each of the arc's numbers, taken at once by the open arc: the
row's distance along the ray (11 cm), its height above it (0), its facing turn (0°; it turns the
row about its middle, which stays on the ray), its curve (0.8), its slide (2×), the column's
slide (2×), the rise that opens a column (2.8 cm), how far it follows in and out (6 cm), how much
it turns with the controller (0.3), the tilt and turn gains (1: a true pointer; more reaches
further with less of the wrist, the pointer then off the controller's ray), the wobble left out
(0°) and the tick (0.6); "Reset tool arc tuning" puts them back. "Show the pick's workings"
draws, while the arc is open: the controller's own ray (grey) and the pointer's way, a cross at
the pointer, each icon's pick box (the one the hand is on in the accent), the ends of the hold
between two icons, the row's middle with its forward and right, and three lines of numbers just
below the hand (the turn and tilt as measured and as counted, the distance, the crossing, the
rise, the slide, the place and the column's level), written again eight times a second.

**Arranging the tool arc.** While the arc is open, press the left menu button (the three lines; a
menu button of either hand does it, and that press shows no Browser menu): the left controller
buzzes, the arc stays open after A is let go, and every item has a thin ring in the VR accent
(about 1.4 mm on a row icon, no fill), the one the hand is on 1.7 times as wide and deeper in
colour, the one the arc opens on with a dot. Then, with the hand holding the arc:

- A "+" (a plus in the accent in a thin wire cube) stands at each end of the row (while it holds
  fewer than twelve). Raise or lower the hand
  over one for the tools of the tab not in the row (the first half above it, the rest below), and
  press the trigger or A on one to add it at that end. Each column has a smaller "+" past its last
  tool (while it holds fewer than eight): reach it and the tools not in that column show past it,
  to add at the column's end the same way.
- The trigger (pressed past 0.15, let go under 0.05) or A on a tool picks it up: it follows the
  hand along the row, 2.4 cm up, its ring wide and deep, while the others open a gap where
  it would go; let go, it drops there. A tool of a column moves along its column the same way, and
  carried down (or up) past the row it goes into the column on the other side.
- B takes out the tool the hand is on, or the one it carries (the row keeps one). It is not Back
  here: with the hand on the arc nothing is cancelled or undone.
- Reset (its word, the one item with words, and no ring), past the right end of the row, puts
  back the tab's own layout.

Each change buzzes the right controller. Press the left menu button again: the layout is kept and
the arc closes. There is no cancel: leaving keeps what was done, also when the headset is taken
off or another design is shown meanwhile. The layout is kept for the tab of the tools (one each,
in Preferences › XR › VR › Tool arc, with the preferences): the arc of that tab shows it from then
on, and opens on the tool marked with the dot when no tool is open and none was taken from it yet.
A tab without one shows its own layout (above); a layout that is the tab's own keeps
none, and a command a newer SolidCraft no longer offers in the tab is left out. "Reset tool arc
layouts" there gives every tab its own again.

**The hovered name.** While the arc is open, the name of what the hand is on (a tool's; while it
is arranged also "+", Reset's word, a tool a "+" offers, or the tool carried) stands at the
controller holding the arc: white words with a dark outline, no background, 14 mm letters, drawn
over everything. Their end nearest the controller is inside it, low and a little ahead (2.8 cm
toward the other hand, 2.8 cm down and 4 cm forward of the grip, moved with the controller by its
fit), and they run inward toward the
body, ending there (right-aligned for the right hand; the left hand's is mirrored). Each frame
they face the point between the eyes along the line from where the controller's aim starts, kept upright,
then turned 12.5° inward about their own up (the far end toward you) and rolled 9.5° about the
line to the eyes (starting values, tunable live). The name is painted again only when it changes. Closing, it goes.
On MODEL's and SURFACE's arcs and a preset's, the kind of work the tool is for stands up and to
the right of the row's item, its 3D icon (3.5 cm) with its name to the right of it, clear of the item's
column. While the arc is arranged, or with "Tool arc: show the kind of work beside the tool" off in the
headset's settings, it comes before the tool's name instead ("Face · Offset Face"); the name then
stands alone where the two are the same word, or are longer than 48 characters together.

**The tool arc's icons.** An item whose tool's icon has a model among the user's sculpted 3D icons
(`assets/Icons-3D/sculpted/exports`: `icons.json` maps each icon id, aliases too, to its colour
parts, one GLB each) shows the model in its place (a tool's own, `tool_` and the command's id with an
underscore for each dot, before its icon's, which tools can share), its longest side the item's size (4.5 cm on a
row at rest, 3.2 cm in a column): facing the way the row does, its top tipped back 14°, lit as the
room is. The hovered row icon swings gently about its up (above); a column's stands at the
column's three-quarter turn; a tool that cannot start is greyed. Each part is painted by its role, its file
name's last word: `light`, `mid` and `dark` between the dialogs' body colour and the theme's icon
ink (light the furthest from the body, so they stand out in a light theme and a dark one),
`accent` in the VR accent (below), `glass` see-through. A tool without a model, or every tool
until the models are read and on the GPU, shows its flat icon at the same size, without a
background (a tool with no icon at all, its name).
`assets/Icons-3D/sculpted/missing-in-app.md` lists the tools the arc can show (every tab's row,
columns and arranging palette) with no model, neither their own nor their icon's; it is generated, and rewritten after
models are added with `SOLIDCRAFT_WRITE_MISSING_3D=1 cargo test -p solidcraft-ui-egui
the_missing_3d_icons_list_is_current` (without the variable that test fails when the list is out
of date). The log says once, as the models arrive, how many of the arc's tools have one.

The models are read on a thread of their own at the start (never in a frame), each icon's parts
into one mesh of unit size (`solidcraft_vr::icon_models`; a broken, oversized or misnamed file
leaves only its icon out, with a line in the log), then sent to the GPU a megabyte a frame into one
vertex buffer and one index buffer for all of them. A frame draws only the arc's icons, at most
80, with one pipeline, one bind group and one uniform written once for both eyes: one draw an icon
(two with glass parts). The arc stands in the room's depth, as the controllers do: the model, a
controller or a window nearer the eye hides it, and it hides what is behind it. The models' solid
parts are drawn with the opaque things (before the controllers, so their glass shells are
blended over them) and write depth; their glass parts, then the arc's flat cards (flat icons, the
"+"s, the rings, Reset), after the belt and the windows, tested against the depth but writing
none (they are see-through boards). Only the hovered name, like the menu's bubbles and the
frame-rate counter, still stands over everything, so it stays readable. An item shown as a model
has no picture of its own, but for its ring and dot while the arc is arranged.

**The model behind the tool arc.** So the eyes are not asked to focus on an icon and on the
workpiece it sits in at once, where the model comes near the arc's icons it is blurred round
them and the icons are drawn over it there, never half inside it; where the model stays well
behind the arc nothing changes (Preferences › XR › VR › Tool arc › Blur the model behind the tool
arc, on by default; off, the arc is drawn exactly as before). The band follows the line through
the cards' middles as each eye sees them (the row from end to end, an open column out from its
tool): within 2 card half-sizes of it, fading out 3 half-sizes further, so it follows the curved
row in perspective and grows and shrinks with the cards as they pop in and away
(`crates/vr-ui/src/arc_blur.rs`). Within it the blur's strength follows the model's own depth
there, pixel by pixel, against the cards' distance at that part of the band, both as distances
along the view (the depth picture turned back through the room's projection, either way the
renderer stores it): full where the model is in front of the cards or reaches an icon's back
(one half-size behind its middle), none a card size (two half-sizes) further behind, smoothly
between; the depth is read nine times round each small pixel and the nearest kept, so the blur
reaches past the edge of a near part, and the strength is blurred with the model, so where the
model's depth jumps nothing shimmers. The model's box decides each frame whether any of it runs
(off the band or farther than its fade: nothing extra is drawn), and the strength eases in and
out over 0.08 s, so moving the arc into the model and out again never pops. Only the model's
picture is blurred, colours times alpha, so the backdrop, the real room, the floor's grid, the
controllers and the arc stay sharp. Where the strength is half or more the model's depth is
pushed back behind the arc's farthest card (two half-sizes past it), after the floor's grid has
met the model: the icons still hide each other and the controllers, drawn after, still pass in
front or behind them, while a controller deep behind the model stays hidden. The cost: with the
model clear of the arc, nothing on the GPU (a few box corners projected on the CPU); with it near,
per eye three small passes over the band's window in pictures a quarter of the eye's size each
way and only as big as that window (made again only when the window outgrows them or shrinks to
a quarter): the model shrunk with four filtered reads a pixel and its strength beside it (nine
depth reads inside the band), then both blurred across and down (a Gaussian of four small pixels,
eleven filtered reads of each a pixel each way); the eye's pass then reads the strength within the
box and the blurred model where it is not zero, and the model's depth is written again within
the box. A row of eight tools half a metre away covers about a ninth of an eye at Quest 3's
recommended resolution: a window of some 41 000 small pixels, about eight million texel reads a
frame for both eyes, mostly from the small pictures, estimated 0.2 to 0.3 ms of the GPU (more with
a tall column open); the pictures take about half a megabyte. `vr.state`'s `arc_blur` says whether
it is on, how strongly it shows now, and where each eye's band was last frame.

**The VR accent.** Preferences › XR › VR › Look › Accent colour: SolidCraft's own (the theme's
accent, as each tab of the tools accents it; the default, so nothing changes), Orange (the sculpted
icons' own), Green, Violet, Rose, Teal, or Custom with a colour of its own. It paints the 3D icons'
accent parts and the VR interface's highlights that took the theme's or the tab's accent: a lit
bubble of the belt, the arranged arc's rings, its "+" and its home dot,
the belt's handle held. The windows (Browser, tools, Options) keep the theme's, and the controllers
their own paint. SolidCraft has no accent setting of its own (a theme carries one); the VR setting
follows it by default and overrides it in the headset only.

**The belt.** In front of you, curved toward you, its face turned to your eyes, and left where it
is put: Browser, Designs (each open design, and New), File (Save, Close, and Open: the eight newest
`.sc` and `.solidcraft` files of the headset's designs folders, read each time Open is taken, in
place of File's items; on a Quest `/sdcard/Android/data/io.tangencylabs.solidcraft.headset/files/designs`,
which `adb push` writes, and the folder Save puts designs in. A file picked opens as the desktop's
Open does, read and rebuilt beside the frames, the hand that picked it saying how far it is and
then that it is open, or why not), Room (Passthrough, the
real room around the model; Put back), Edit (Undo, Redo), Tools and Options. Where it is put is a
setting (Preferences › XR › VR › Belt and Browser › Belt position, also in the belt's Options):
Top (the default) puts it 18° above the level of your eyes, as far in front as the belt distance
(0.35 m: 0.11 m above the eyes, within a raised arm's reach), out of the way of a model you look
down at; Bottom puts it at the hips, the belt drop (0.4 m) below the eyes, as before. Changing it
puts the belt in front of you again at the new place. Point at a group (or touch it with the
controller) and Select: its items grow out from it toward the view (below a belt at the top,
above one at the bottom); Select on one does it. Save and Close ask nothing in the headset: a
design that has no file yet, or whose moved parts are not captured, is saved on the desktop
(Save As and the capture question are there), and one with unsaved changes is closed on the
desktop (it asks there whether to save them); in the headset the sign at the controller says so
and nothing changes. Grab the belt (or the bar under it) to move it: it goes and turns with the
hand as a held part does, its long side always level, and the stick pulls it closer or pushes it
away. Put back puts it in front of you again. The model, the controllers and the menu cover it
where they are nearer.

Right of the bar stands a lock, drawn open or closed as the belt is. A whole click on it locks the
belt, and another unlocks it: Select pressed with the ray on the lock and let go with the ray
still on it (a press that leaves the lock before it is let go does nothing), a tick and "Belt
locked" or "Belt unlocked" at the controller. Locked, the belt stays where it stands: a grip on
it, its bar or the Browser's window beside it holds it still (and holds no model), the stick
pushes nothing, and the bar no longer lights. Put back, a changed Belt position and the head's
jump at the start (below) still put it in front of you; the windows are moved as ever. The lock is
kept with the VR settings (Preferences › XR › VR › Belt and Browser › Lock the belt where it
stands; unlocked out of the box).

Put in front of you, the belt is centred on the way you face then and square to it: its middle
the belt distance ahead along the floor from between your eyes (the head's turn about the
vertical only; looking up or down, or a tilted head, does not move it), its long side level and
at right angles to that way, its face turned to your eyes. Move in front of me and the windows
the belt opens go by the same way you face at that moment. A headset's tracking settles just
after an app starts: where the VR software says the head is then moves or turns at once, by
more than a head can (more than 0.3 m at over 4 m a second, or more than 30° at over 720° a
second), and a belt put in front on the first frame would be left beside you or askew. Until you
take hold of or press anything, a head that jumps so has the belt, and the model if it was
placed, put in front again where the head now is (`solidcraft_vr::head_jump`); after that, where
things stand is yours and nothing is moved for you. A recentring the VR software announces
counts from the frame it takes effect in (the event carries its time, which may be a few frames
on), so what is put back is put where the head is in the room as it then is.

**The tools.** Select on Tools (at the belt's right end) opens the tools in the same window beside
the belt; its tabs at the top turn it between the Browser and the tools. The tools are the
ribbon's: its tabs (the tab the ribbon shows, and SKETCH while a sketch is open), then each
panel's tools, a button each with its icon and name, lit under the ray and filled while that tool
is the one open. Select on a button starts the tool as its ribbon button does. A dialog that opens
(from here, the Browser menu or the desktop) turns the window to the tools and shows at their top:
its name, the rows its card on the desktop has, and its OK and Cancel, which do what the view's
corner OK and Cancel do; the right A and B confirm and cancel it from anywhere (Confirm and Back,
above). The rows edit the same dialog, so the desktop's card and the preview in
the model follow them. While a field of the window has the keyboard's focus, the desktop's
keyboard types into it and its keys do nothing else. While a tool runs, its name shows at the top
with Done, which does what Esc does on the desktop: it ends a line's chain, or else the tool. A
deletion's question and a plugin's picks stay on the desktop.

**Options.** Select on Options (at the belt's right end, the settings icon) opens SolidCraft's
settings in a window of their own: it stands in front of you, about 0.65 m ahead and below your
eyes (0.2 m below them with the belt at the top, its top edge level with your eyes and clear
under the belt; 0.12 m with the belt at the bottom), facing you, about 0.6 by 0.46 m (720 by 540 points, drawn at 2.5 pixels a point),
and stays there in the room until its Close dot (under it, right of its bar) closes it; it is
moved and resized as every window is (below). Options taken again brings it back in front of you. The pages are listed on the left under their
groups, the chosen page's settings on the right, with Restore Defaults for that page under the
list. The pages are Preferences' own (`HostPage::draw`, and `HostPage::defaults` for Restore
Defaults), not a copy, and a change applies at once, as in a phone's settings: there is no OK,
Cancel or Apply. The headset app writes the preferences within a second of a change. Left out,
as they mean nothing in the headset: Layout (the desktop window's panels, bars and tabs), Navigation
(how the mouse, the wheel and the trackpad move the view; the hands move the model here), 3D mouse
(a device on the desk), Shortcuts (keys recorded on a keyboard) and Plugins (its limits are typed
fields only the desktop window's OK or Apply commits, and plugins are installed from files on the
computer). The ray and Select work it as the belt's window, the stick scrolls it, and the desktop's
keyboard types into its field with the focus.

**The display.** Preferences › XR › VR › Display (also in the belt's Options):

- **Render resolution**: how many pixels each eye is drawn at. Recommended (the default: the size
  the VR software recommends, as before), a fixed 70%, 85%, 115% or 130% of it on each side (within
  the headset's largest picture and the graphics card's largest texture), or Dynamic. Each choice
  shows the pixels an eye gets, and the page says what an eye is drawn at now. The eyes' pictures
  are made for the most the setting can draw (the recommended size, or the fixed scale above it),
  and the eyes are drawn into the part of them the setting asks for, which the VR software is told
  to show (the projection's `imageRect`): so a change within that needs no new pictures. A change to
  a bigger fixed scale makes them again between two frames. The model's picture, its depth and
  the viewport follow the part drawn. **Dynamic** steps the scale by 10% between 60% and 100% from
  the frames' work (the frame thread's time between two waits for the headset; a frame shown
  half a frame or more late counts as a whole budget): down when the work's 95th percentile over
  the last second passes 85% of the frame budget, up after it stayed under 60% for three seconds.
  Each step is judged on a fresh second of frames at the new scale, and a step up that has to be
  taken back within 10 seconds doubles the wait before the next (up to 24 seconds; back to three
  after 30 calm seconds), so it does not go back and forth.
- **Refresh rate**: Headset default (the default), or one of the rates the headset offers
  (`XR_FB_display_refresh_rate`, a Quest's own runtime: a Quest 3 offers 72, 80, 90 and 120 Hz),
  asked for at once; elsewhere the page says the headset offers no choice. The frame budget (for
  Dynamic, the counter and the log's report) follows the rate the display runs at, as the runtime
  reports each change, else as long as it predicts a frame lasts.
- **Show frame rate** (off by default): a small sign low and to the left in view, about 0.9 m
  away, that follows the head smoothly (it lags a third of a second, so it does not shake with
  every small turn): the frames a second, the frame work's median (ms) and the frames shown late
  over the last second, and while the resolution is dynamic the eyes' pixels and their scale. Its
  words change at most four times a second, so its sign is painted again no more often. It stands
  in view rather than on a wrist so that it can be read while both hands hold or work the model.

**Moving and resizing a window.** The Browser's and tools' window and the Options window have
the controls a headset's own windows have, plain white under the window's bottom middle: a long
thin bar, a dot left of it (More) and a dot right of it (Close). Each is at least 48 points to
hit, though drawn thin; the one the ray is on grows a little (the bar thickens, a dot shows its
glyph: three dots for More, an X for Close), and after the ray rests on a dot for a second its
name shows under it.

- **Move:** Select (or Grab) on the bar takes the window. It follows the ray at the distance it
  was taken at, the point taken staying under the ray, and turns about the vertical to keep
  facing you, upright, keeping the tilt it had; the stick's up and down push it further or pull
  it nearer (0.25 to 4 m along the ray). Letting go leaves it there. The window beside the belt,
  once moved, stands in the room and no longer goes with the belt until it is closed (Close, or
  its group on the belt); opened again, it is beside the belt.
- **Close:** Select on Close closes the window.
- **More:** Select on More opens a small menu under the bar: **Move in front of me** (the window
  stands in front of you again, as Options opens) and **Reset size** (the size it opens at).
  Select elsewhere closes the menu.
- **Resize:** pointing near a corner shows a white curved line round it; Select held on it and
  moved resizes the window about its middle. The window's size in points changes, so what is in
  it reflows and its words keep their size: a bigger window shows more. Its picture is drawn
  again at the new size five times a second while dragging (stretched in between) and once more
  when let go. The Options window is 720 × 540 points as it opens, from 480 × 360 to 1100 × 800;
  the Browser's window opens at the settings' size (300 × 484 by default) and goes from 240 × 320
  to 800 × 1100. Past 819 points a side the picture is drawn at fewer pixels a point (1.86 at
  1100), within the 2048 pixels a side a picture may have. A size made this way lasts the session;
  the settings' Browser height and width are not changed by it (they keep its proportions, a
  resized window need not).

**Scrolling a window by dragging.** In every window (the Browser, the tools, Options), Select
pressed and the ray moved up or down scrolls what is under it, as a finger drags a page on a
phone; letting go then clicks nothing. A press that stays within 18 points of where it went down
is a click. Moved more sideways than up or down, it is a drag of what is under it (a slider
follows). Held still for a third of a second first, it is a press of what is under it, and moving
then drags it whichever way (the Browser's eyes swept down a column).

**Changing a number by moving the hand.** On a number field in any window (a dialog's values in
the tools, the numbers on the Options pages), hold Select (either trigger) and move the hand left
or right: the value follows, one step per centimetre along the head's level right. A quick press
that moves less than a centimetre is still a click. The other hand is its modifier, as for a
handle on the model: its stick picks the step, at rest 1 mm (or the power of ten nearest it in the
field's unit), 1°, 1 for a count, 0.1 for another number (a setting: near its own drag step);
held forward ten times that, held back a tenth, and flicked left or right the snapping's centre
moves a power of ten ("The snapping's step", below); the value never jumps as it changes. Without
the other hand's trigger the value moves smoothly, kept one decimal finer than the step; with it
held it snaps to whole steps, a light tick in the changing hand at each. That trigger clicks,
selects and draws nothing meanwhile, until it is let go. The changing hand's stick does nothing
(no scroll), and neither grip is taken: the other one holds and moves the model as ever. The field is outlined
in the accent under a caption ("12.5 mm · 0.1 mm · snap"); the value goes in as typing it would,
so the preview follows, and letting go commits it as Enter does (OK still makes the one command).
A parameter or a formula is never moved: held, it says "A formula: type to change it". The kit's
fields offer themselves (`ui_kit::hand_scrub`), so every dialog and page has it with nothing of
its own; the desktop's are untouched. Belt and Browser › Change numbers by moving the hand turns it
off; `vr.state` reports the number held (`number_scrub`) and each window's fields with where they
stand (`number_fields`), for scripted hands (`vr.hands`) to aim at.

**Handles on the model.** While a tool runs, its values stand on the model as handles to take
hold of and pull, instead of being typed: Extrude (and Press Pull's extrude), Fillet and Chamfer.
The tools window still shows the same values and follows; OK there makes the one command.

- **The arrow** (a length). Once Extrude has its picks an arrow stands on their middle (the
  profiles of a sketch: the middle of their area taken together; a planar face: the face's
  middle, not where it was picked; a thin extrude's curves: their middle), at the extrusion's far
  end (its start plus the distance along its direction), 4 mm off it, pointing the way the
  distance grows. It is 5.5 cm long in the room whatever the model's scale. Either order gives it:
  Extrude chosen and then the profile or face picked, or a planar face or a profile selected and
  then Extrude (or Press Pull) chosen, which takes the selection as its pick as on the desktop.
  An extrude started by pulling a profile or a face out with the grab sphere ("Pulling a profile
  out", below) has its arrows over the point where the hand took hold instead of the middle, for
  as long as its dialog is open.
  Two sides have a second arrow the other way for Distance 2; with an object to go to the arrow
  is the offset past it; through everything (Extent All) there is none.
- **The arrow of a fillet or a chamfer** (its radius, or its distance; a chamfer of two
  distances, or of a distance and an angle, its first distance). Once Fillet or Chamfer has an
  edge, an arrow stands on its first edge, at the edge's point nearest where it was picked (on
  the edge's exact curve), pointing out of the material there (the outward normals of the faces
  that meet at the edge, each the kernel's own on its exact surface, added up), as far out as the
  size: pulled outward, the size grows. Either order gives it, as for Extrude: the tool and then
  the edge, or the edge selected and then the tool. Picks of faces alone have none. A fillet or a
  chamfer started by pulling an edge or a corner round ("Pulling an edge or a corner round",
  below) has its arrow on the line out of the material through the point the hand took, pointing
  the way the hand pulled, for as long as its dialog is open. A pull goes no lower than 0.1 mm,
  and no higher than the largest size the tool can make: when the preview refuses a size as too
  large and names the largest that fits ("the largest radius that fits is 4.5 mm"), the arrow
  stops there (the field is written that size, which builds, so no error stays) and the hand going
  on past it moves nothing; back within it, the arrow follows the hand again. The largest is kept
  for those edges and that tool while the dialog is open; picks, the design, or Fillet turned
  Chamfer forget it. Where the preview names no size (it was not checked, or none builds), the
  pull is not stopped and the dialog says why it cannot be made.
- **The outline** (the taper). While a one-sided extrusion has a height, its far end's boundary
  is drawn 8 mm outside itself (in the room), a 2 mm line, leaning with the taper.
- Both are in the VR accent, brighter and bigger (the arrow by a quarter, the outline nearly
  twice as wide) while a ray is on one, the grab ball touches one or a hand holds one (brighter
  still while held), and are drawn again dimmed where the model hides them, so they are found
  from any side. A value that is a parameter or a formula has its handle greyed: taken,
  it buzzes and says "A formula: type to change it", and nothing moves.
- **Taking one**, with either hand: the trigger while that hand's ray is on it (the ray passing
  within 1.2 cm of the arrow, or 2 cm for each metre it is away, whichever is more; 0.6 of that
  for the outline), or the grip while that hand's grab ball touches it (its surface within 6 mm
  of the handle's line; the right hand's sphere at the size it has, on the left hand, where none
  is drawn, its mirror image 1 cm in radius). A ray on a handle stops there and is not the
  design's pointer, so the press picks nothing behind it.
- **The arrow points the way the hand pulls.** An arrow whose value is above nothing points along
  its line; once the value is below nothing (an extrude's distance pushed through to the other
  side of its sketch) it points the other way from the same point, and it turns over, a quarter of
  a second, swinging through a level way square to its line, as the value passes nothing either
  way. The ray and the grab sphere take the arrow where it is drawn. An Extrude opened with a
  distance below nothing shows its arrow turned from the start. The same for every pull (the ray,
  the grip, a sketch's region pulled with the trigger) and for Press Pull. A fillet's or a
  chamfer's arrow never turns: its size is never below nothing (it points the way the hand pulled
  the edge from the start).
- **Pulling.** The value follows the hand along the handle's line from where both were when it
  was taken, so nothing jumps: for the ray, the point of the line nearest the ray (a ray within
  about 8° of the line says nothing, and the value waits); for the grip, the grab ball's middle
  projected onto the line. At the normal level the arrow's foot stays under the hand, one to one
  in the room (the model's scale is counted). Pulled back past the start the distance is
  negative, which cuts, as the desktop's drag. The outline is pulled across itself, outward or
  inward: the taper is atan(sideways / height), so the far edge stays under the hand, outward
  positive, as far as the profile lets the walls go before they close. Letting go keeps the
  value and leaves the tool open; taken again, it goes on from there.
- **The other hand** changes how: its stick held forward takes the value ten times as far as the
  hand moves, at rest as far, held back a tenth (taken past 0.6 and kept until back within 0.35,
  as for a number field); its trigger held snaps the value to the level's grid: 10 mm, 1 mm and
  0.1 mm (the power of ten nearest them in the field's own unit; the snapping's centre moves
  them), 10°, 1° and 0.1° for an angle. Not snapped, the value is kept one decimal finer than the
  level's step. A change of level or of snapping starts again from where the value and the hand
  are. Felt: a short buzz as the handle is taken, a light tick in the pulling hand at each snapped
  step (none while not snapping), a stronger one in both hands at a change of level or of
  snapping.
- While a hand pulls, its own trigger and grip, the other hand's trigger and both sticks are the
  pull's: nothing is selected, clicked, drawn, scrolled, undone or sized, and a trigger or the
  pulling hand's grip still held when the handle is let go does nothing until it is let go too.
  The other hand's grip is never the pull's: it holds and moves the model during a pull as ever
  (the value follows the hand along the handle as the model now stands). The A and B buttons are
  left alone.
- **The value** stands at the handle, in the room ("Measurements in the room", below), while a
  hand's ray or grab ball is on it or a hand pulls it: beside the middle of the arrow, along it,
  or beside the point of the outline the hand is on (pulled, that point where the lean has taken
  it), along the outline there: the value as its field holds it ("10 mm"), and while a hand pulls,
  as the field will write it, in the VR accent, clear of the grab ball pulling. Inside the
  controller (where the tool arc's name stands; the arc's name has the place while the arc is
  open) only the level's step and whether it snaps are said while a hand pulls ("Step 10 mm",
  "Step 1 mm · snap"), at that hand's controller (the left one's mirrored), and nothing at the
  middle level unsnapped.
- The value goes into the dialog as text, as typing it would (its unit and decimal mark as they
  were), so the preview, the checks and OK are the dialog's own. The arrow and its value follow
  the hand every frame, but the dialog is written at most twenty times a second, five while its
  preview is still being worked out, and once more when the handle is let go: each write makes
  the dialog work out its preview again, and what it asks of the design with it.
- Preferences › XR › VR › Stick and holding › **Handles on the model** turns them off (on by
  default). `vr.state` reports them (`handles`: each one `shown` with its `field`, `kind`
  (`linear` or `outline`), where it is in the room (`at`, a linear one's `tip` and `axis`, an
  outline's `outward` there), its `value` and `text`, whether it is `locked`, and the hands whose
  ray is on it (`hovered_by`), whose grab ball touches it (`touched_by`) and that holds it
  (`held_by`); the `pull` going on with its hand, `by` (`ray` or `grab`), value, `level`, `step`,
  `gain`, `snap`, the `modifier` hand and what the dialog was last `written`; the `readout` at the
  controller; the `label` standing at the handle (its `text`, the point it names, `at`, the way
  its line runs, `along`, and whether it is `lit`); and which hands' Select and Grab are `taken`),
  for scripted hands (`vr.hands`) to aim at and pull.

**Measurements in the room.** The sizes a hand changes stand at what they measure instead of
inside the right controller: a handle's value beside its arrow or its outline (above), a shape's
sizes at the shape being drawn ("Drawing a sketch", below), a dimension's value on its own sign
("Editing and dimensioning a sketch by hand", below). Each is a flat sign turned toward the head
(the words flat, not 3D), drawn over everything so the model never hides it, as big to the eye
wherever it stands: 4 cm tall for each metre from the head (its letters half that), never less
than 1 cm nor more than 12 cm, times Preferences › XR › VR's sign size. It stands beside the
middle of the line it measures, square to the line as you see it: on the line's upper side (on
its right where the line runs up and down as you see it; above a point, or a line pointing at
you), its board's edge half its height off the line, so it covers neither the line, the arrow nor
the ball at a ray's end on it; the grab ball pulling it turns it to the other side. Its words are
painted again at most ten times a second; at most four stand at once (a line's length and angle,
a rectangle's width and height). The controller keeps the words that are not sizes (the level's
step and the snap, the Dimension tool's state, a drawing tool's name while it is new), and says
nothing when that is all there is. The placing is `solidcraft_vr::labels` (`place`,
`shape_labels`), the signs `vr-ui`'s `labels`; the numbers (`HEIGHT_PER_METRE`, `LEAST_HEIGHT`,
`MOST_HEIGHT`, `GAP`, `UPRIGHT`) are first guesses, to tune in the headset.

*A tool's handles.* A tool gets handles by describing them; nothing of the headset changes for
an arrow or a leaning outline. In `crates/ui-egui/src/vr_handles.rs`, add an arm to `handles_of`
for the dialog's kind that returns its `Handle`s as its picks and values stand:

- `shape`: `Shape::Arrow { at, axis, reach }` (the point it stands on in the design's units, the
  way the value grows at length 1, and how far `at` moves for one unit of the value: the unit's
  millimetres, halved for a value that grows both ways), or `Shape::Outline { loops, normal,
  height }` (the closed lines with each point's way out, the way the plane faces, the wall's
  height). Where a handle stands is display only: work it out from what the dialog already knows
  (its picks, its values evaluated as the dialog evaluates them; `canvas::anchor` has where the
  desktop's own arrow stands for most dialogs), never decide the model from a mesh there.
- `field`: which value it writes. `Field::Primary` is the dialog's main value
  (`Dialog::primary`); another value gets a `Field` of its own and its place in `field_mut`.
- `number`, `unit`: `number_of(doc, text, kind)` reads the field as typed (a parameter or a
  formula gives no number, and the handle is locked); `limits` what a pull stays within, in the
  field's unit; `text` what the readout says (`shown`).

`drive` then writes what the hand pulls into that field. A handle of another kind (a ring for an
angle about an axis, Revolve's) adds a `Shape`, its maths in `crates/vr/src/handles.rs` (where a
ray and a ball are on it, and how the value follows the hand: `Drag`, on `scrub::Follow`, which
has the levels, the snapping and the starting again) and its drawing and taking in
`crates/vr-ui/src/handles.rs`.

**Recovering unsaved designs.** When SolidCraft was closed before designs were saved (the headset
app is often ended by its system), the next start offers their last autosaves. In the headset the
offer opens the window beside the belt on the tools and is a card at their top, above the running
tool and the dialog: the designs the desktop's "Recover unsaved design?" window lists, each with
Recover and Discard, then Later and Discard all, which asks first. The answers are the desktop
window's own (`recovery_ui::choose`), so a design recovered or discarded in the headset is as
from the desktop.

**Pointing into the design.** While a tool runs, a dialog takes picks or a sketch is open, the ray
is the design's pointer, as the mouse is in the window: it stops on the face, edge, point, plane or
profile it is over, which lights up as under the mouse (on the desktop too), and Select clicks
there. So New Sketch takes the face or origin plane the ray is on and opens the sketch there, a
dialog takes the edges and faces it asks for, and a drawing tool puts its points where the ray
meets the sketch's plane, its next shape drawn in the room as the ray moves. In a sketch with no
tool open, or a drawing tool, the right trigger draws rather than clicks: by a press and a drag
as well as by presses ("Drawing a sketch", below). It is the hand that
last selected in the design (the right to begin with); the other hand's ray and the rays on the
belt or the window do not take it. The picks are the desktop's own, through a camera at the
controller looking down the ray, so they reach as far off the ray as the mouse's reach in the
window, at 0.15° a point. Meanwhile the mouse resting over the desktop's view lights nothing and
clicks nothing. With the headset's own section on, the ray passes what it cuts away, as the eyes
do not see it. With nothing open, the ray selects (next).

**Selecting.** With no tool running, no dialog taking picks and no sketch open, the same ray is a
CAD pointer: the corner, edge, face or sketch profile under it lights up as under the mouse, and
Select takes it into the design's own selection, so a tool started afterwards finds it selected,
as one started on the desktop after a click does (Extrude takes the face or profile selected). The
picks, their order and the selection are the window's own (`viewport::pick`,
`viewport::candidate`, `viewport::select`); nothing is picked a second way. While the ray is on
something the desktop's mouse lights and clicks nothing in the view, as while a tool has the ray;
with the ray beside the model the mouse has the view as ever.

- **What wins.** As the window orders its picks: a corner within its reach of the ray, else an edge
  within its, else the profile or face the ray meets. The reach is an angle, so it is the same at
  arm's length and across the room: an edge is taken within 0.92° of the ray and a corner within
  1.07° (the window's 6 and 7 points at the ray's 0.15° a point; 8 mm and 9 mm at half a metre).
  Preferences › XR › VR › Selecting › Reach on corners and edges is a factor on both (0.5 to 3; it
  is the ray's reach while a tool runs too).
- **Held.** A corner or an edge the ray is on stays lit until the ray is one and a half times its
  reach away (an edge 1.38°, a corner 1.61°) or comes onto something finer (a corner, from an
  edge), so a shaking hand, or the trigger's pull turning the controller, does not flicker between
  an edge and the face beside it. Select takes what is lit.
- **Select.** A press on something selects it alone, in place of what was selected (a press on
  the only selected thing keeps it), and a press on nothing clears the selection. With the other
  hand's grip held, a press adds to the selection instead, or takes out what is in it already (as
  a pen's tap does in the window), and a press on nothing keeps what was gathered. A second press
  within 0.4 s on the same thing selects the whole part instead: the body, or in an assembly the
  placement, as the Browser selects it (a part is one level inside the component active, below);
  for a profile it is its sketch. While adding, that second press puts the first one's change
  back and the part joins the selection, or leaves it when it was in. The hand that pressed with
  its ray is the design's pointer from then on (the right to begin with): only its ray lights the
  design. The other hand's ray still stops on the part it points at and names it, for its ring
  menu.
- **The other grip.** "Held" is the grip as the controller reads it, whatever else it does: the
  grip is the add and a grab at once. Wherever the other hand's ray or grab sphere is (on a face,
  an edge, a corner, beside the model), a grip going on takes hold of the model at once (or of
  the belt or a window, with its own ray on them), and while it is held the other hand's presses
  add or take out. So the left hand moves and turns the model while the right hand's ray or
  sphere gathers a selection on it, and also while the other hand pulls a handle on the model or
  changes a number (whose snap is this hand's trigger, not its grip).
- **The grab sphere as a pointer.** With nothing open, the corner, edge, face or sketch profile
  the right hand's grab sphere is on is lit too, in the colour the sphere itself takes while it
  is on something (the theme's error red: a face or a profile tinted halfway to it and outlined
  in it, an edge drawn over in it, a corner's dot in it), so it is told from the ray's hover (the
  theme's hover colours) and from the selection (its blue), and both show at once: while the
  sphere is on something, the right hand's ray rests and the left hand's ray is the design's
  pointer, lighting what it points at. The right hand's Select then takes what the sphere is on,
  by the same rules as the ray's (alone, added with the left grip held, the whole part on a
  second press); the left hand's takes its ray's. The sign at the right hand says what the
  sphere is on, where it touches, and a tick is felt when it comes onto another kind of thing.
- **The right grip selects too.** While the sphere is on a corner, an edge, a face or a profile,
  the right grip going on selects it, exactly as that hand's Select does: alone, or with the
  left grip held added to the selection (taken out, when it is in), the whole part on a second
  press. The grip is that press's until it is let go: it holds no model and joins no two-hand
  scale. So the left grip can hold the model and turn it while the right grip goes from corner
  to corner, edge to edge or face to face, each press adding to the chain; the left hand goes on
  holding the model alone, and what the sphere is on follows the model as it turns (it is asked
  with the model where the hand has it that frame). With the sphere on nothing (beside
  the model, or deep inside a body) the right grip is the model's grab as ever, alone or joining
  the left hand's: move it a little with the left, let go, and go on turning it with the right.
  The sphere moves no bodies; that is the Move tool's.
- **Pulling a profile out.** The right grip pressed with the sphere in a sketch's closed shape,
  or on a flat face, and let go, selects it. Held while the hand goes more than 8 mm out of the
  shape's plane, either way, it starts Extrude on it, as the tool arc starts a tool on what is
  selected (the same `SolveApp::start`), and the hand goes straight on as a pull of Extrude's
  arrow ("Handles on the model", above): the distance is where the sphere's middle is over the
  plane from the first frame, the other hand's stick sets the level and its trigger the snap, the
  distance stands beside the arrow, and pulled through to the other side the distance is
  negative, which cuts. The arrow stands where the hand took hold (the point of the profile
  under the sphere at the press, on its plane), not on the shape's middle, and stays there for
  further pulls while the dialog is open. Letting go leaves Extrude open: A confirms it, B
  cancels. The 8 mm are measured in the room along the plane's normal as the model stands, so a
  hand sliding over the plane pulls nothing, nor does a model the other hand moves under a hand
  at rest. An adding press that took the shape out of the selection still pulls it (it is put
  back first); a press that took the whole part (the second of two) pulls nothing, nor does a
  face that is not flat (an edge or a corner is pulled round: next). With "Handles on the model"
  switched off nothing is pulled out: the press only selects.
- **Pulling an edge or a corner round.** The right grip pressed with the sphere on an edge or a
  corner of a body, and let go, selects it. Held while the hand goes more than 8 mm out of the
  material there, or into it, it starts Fillet: on the edge, or on every edge that meets at the
  corner (the edges that end at the corner's vertex in the body's record, those the window lets
  be picked: a block's corner gives three). They go into the selection (a corner's edges in the
  corner's place, beside what else is there) and Fillet starts on it as the tool arc starts a
  tool (`SolveApp::start`). The hand goes straight on as a pull of the fillet's arrow ("Handles on
  the model", above): it stands on the line out of the material through the point the hand took
  (the edge's point nearest the sphere's middle, or the corner), points the way the hand went,
  and the radius is how far the hand has gone along that line since it took hold, so it is 8 mm
  and a little more at once (at real size) and follows the hand one to one; the other hand's
  stick sets the level and its trigger the snap, and the radius stands beside the arrow. "Out of
  the material" is the outward normals of the faces that meet there added up (between the two
  faces of an edge; between the three of a block's corner), each the kernel's own on its exact
  surface. The 8 mm are measured in the room along that line as the model stands, so a hand
  sliding along the edge pulls nothing, nor does a model the other hand moves under a hand at
  rest. The radius stops at the largest that fits, as the arrow's does. While the grip still
  pulls, the left X turns the Fillet into a Chamfer of the same edges, its distance the radius,
  and X again turns it back (a buzz, and the controller says which). X does this only then;
  otherwise it is left to what else reads it (in a sketch). Letting go leaves the tool open:
  A confirms it, B cancels; the arrow stays for further pulls. A press that took the whole part
  pulls nothing; with "Handles on the model" switched off the press only selects.

  The Tangent Chain box of a Fillet or a Chamfer in the headset follows how many edges are picked
  (Preferences › XR › VR › Stick and holding › Tangent chain: Automatic, the default; also in the
  headset's Options): with one edge it is ticked and the fillet follows the edge's tangent chain,
  with more than one (a corner's edges, several picked, a face, which stands for all of its edges)
  it is unticked and exactly those are rounded. It follows as edges are picked into the open tool
  or were selected before it, until the box is changed by hand; a feature being edited keeps its
  saved choice. Tool's default leaves the box as the tool has it (ticked). Only the headset's
  frame applies it: without a headset the desktop's Fillet and Chamfer keep the tool's own box,
  and the commands (`solid.fillet`, `solid.chamfer`) are never changed by it.

  What the sphere is on is decided on the exact geometry, on the thread that asks what it
  touches (`vr_grab::touched`: the vertices as the body's record has them, the edges and faces by
  the kernel's closest-point solve on their curves and trimmed surfaces; `vr_grab::profile`: the
  ball's middle within its radius of a shown sketch's plane and its foot inside a closed shape,
  by the solved profile's own region), in the order asked for,
  by kind before nearness: the nearest corner anywhere in the sphere first;
  else the nearest edge within the sphere; else the nearest face within it; else nothing (the
  sphere deep inside a body, further than its radius from every face, is on nothing). What it is
  on is held as the ray's hover is, to one and a half times its reach (a corner to one and a half
  radii, an edge to one and a half radii while the sphere still touches its body, a profile
  to one and a half radii off its plane while the middle's foot stays inside it), unless
  something comes within plain reach first. A profile comes after the body's corners and edges;
  lying on a face, or nearer than it, it comes before that face, as under the ray's pick; of
  several, the nearest plane, then the smallest shape. A sketch's curves and points stay
  unpicked, as for the ray. The filter narrows it as it narrows the ray: with
  Corners asked for a corner anywhere in the sphere, profiles go with the faces, and with Parts
  the sphere is on nothing (the right grip is then the model's grab). Seams are no edges, as for
  the ray.
- **Felt and said.** A light tick when the ray comes onto another kind of thing (from a face onto
  an edge, from nothing onto a face) and when a press selects. The sign at the ray says what it is
  over: Face, Edge, Corner, Profile (Plane, Axis and Point for the origin's and construction
  geometry, where shown); an edge the ray rests on for 0.15 s gets its length (`Edge 24.5 mm`:
  a whole circle's circumference, an arc's length), measured as Measure measures it, beside the
  frames. The window paints a corner's dot on its own picture, which the headset does not show,
  so the corner the ray is on, the one the sphere is on and the selected corners (a dialog's
  picked ones too) get a square dot in the room, in the hover's, the sphere's and the selection's
  colours.
- **The filter.** Preferences › XR › VR › Selecting › The ray selects (also in the belt's Options):
  All (the default), Corners, Edges, Faces (with sketch profiles) or Parts; where the design
  shows its origin's or construction geometry, planes go with the faces, axes with the edges and
  points with the corners. It is the headset's own: for the ray's pick it stands in place of the window's selection mode and selection filter
  (their own ids switched off, so the window's `selection_mode::allowed` narrows), and the
  window's are left as they are. With one kind asked for, a press on something else changes
  nothing (a press that just misses an edge does not clear what was gathered); only a press on
  nothing at all clears. With Parts the rays point at whole parts and Select takes the part (alone,
  or added with the other grip held), as before the corners, edges and faces could be picked.
- **Parts stay.** The Browser's window selects parts as ever. The part actions
  (hide, show, isolate) act on the parts the selection holds: the parts
  selected, and the parts the selected faces, edges and corners belong to, each once.
- **What is left to the open sketch.** A sketch's curves and points are picked while it is open
  (the ray's light is painted on the window's own picture; the grab sphere's is drawn in the room,
  "Editing and dimensioning a sketch by hand", below); with nothing open the ray inside a closed
  shape means its profile. The origin's planes and axes, where the design shows them, are taken
  where the ray meets them, as under the mouse.

**Drawing a sketch.** The right trigger draws with the current drawing tool: the Line to begin
with, then the one last chosen (with the right stick, from the tool arc, the tools window, or the
left X and Y, below).

- **The right stick picks the tool.** While a sketch is open that the trigger draws in (no dialog,
  no tool or a drawing tool), the right stick flicked right goes to the next kind of shape and
  left to the one before, round again past the ends: a line, a rectangle, a circle, an arc, a
  slot, a polygon (`vr_sketch_draw::FAMILIES`: the window's tool families in its order, each with
  every one of its tools that draws by the trigger's gestures, and the Line with the Dimension
  tool, "The tool carousel" below). It works before a shape is begun
  (the choice is what the next press of the trigger starts) and while one is held or under way
  (the shape changes at once, keeping its first point). The stick flicked down goes to the kind's
  next way of drawing it and up to the one before, round again past the ends: a rectangle by two
  corners, from its centre, by three points, from an edge's middle, rounded; a circle from its
  centre, through three points, across two; an arc through three points, from its centre; a slot
  centre to centre, overall; a polygon inscribed, circumscribed, by an edge. It does so while the
  trigger holds a shape or one is under way, and for two seconds after the stick last picked a
  tool (`sketch_draw::CAROUSEL_AWAKE_SECONDS`; each pick, up and down too, starts the two seconds
  again); otherwise its up and down size the grab sphere as ever. Going left or right comes back
  to the way last chosen for a kind. Each change says the tool's name at the hand and ticks in it.
  A three-point shape takes its points as below: the first two by a press and a drag (or a press
  each), the third by a press.
- **The tool carousel.** For as long as the stick picks (not while the right hand holds the tool
  arc), a small carousel of the tools' 3D icons (the tool arc's own, drawn by its
  renderer) stands near the controller's top end, just over the right stick's top (1.5 cm over
  the stick) and 4.5 cm ahead of it, facing the eyes, its row along the controller's right. No
  icon comes nearer the stick's height than 4 mm: the way of drawing peeking out below the middle
  is raised to that, clear of the controller. The current tool is in the middle, 1.8 cm, at its
  full colour. Either side are the kinds of shape a flick left or right goes to, two each way at
  the way last chosen for each, smaller and greyer toward the ends, where they fade out. Above and
  below, the current kind's other ways of drawing peek out from behind the middle icon, small and
  faded (round past the ends, as the flick goes; with two ways, the other one on its side only).
  When the tool changes the carousel slides one place the way the stick went (0.12 s). While up
  and down pick the way (the two seconds, or a shape held) it is awake: 15% bigger, brighter, the
  middle icon outlined in the VR accent. Before the 3D icons are read and on the GPU, the current
  tool's flat icon stands on a small opaque board at the carousel's middle instead. The places,
  sizes and fades are first guesses (the `CAROUSEL_*` constants in the VR interface's
  `sketch_draw`).

  The Line's kind has a second way: the Dimension tool (`vr_sketch_draw::DIMENSION`), peeking out
  below the Line. Flicked down to from the Line, with no shape held or under way, it is armed as
  the tool arc's Sketch context arms it ("Editing and dimensioning a sketch by hand", below: the
  right grip picks, the right A keeps the dimension, B takes it back and then disarms). It cannot
  take over a shape under way, so with one held down from the Line passes it over. While it is on
  (armed from the stick or the tool arc, or held on the left X) the carousel shows it in the
  middle with the Line above, the right trigger draws nothing (its press selects as with no
  drawing), no snap mark shows, and the relation list gives way to it so the right A keeps the
  dimension. Up (or down) back to the Line, or left or right to another kind, disarms it, picks
  that made no dimension going and a dimension standing staying to be kept or taken back. Left or
  right into the Line's kind always comes to the Line, never re-arming it. Because up and down
  pick only while the carousel is awake (or a shape is held, when it is passed over), reaching it
  from a Line that has sat idle takes a flick away and back first (right, left, then down within
  the two seconds). The left X and Y's cycle while the trigger holds a shape never comes to it.
- **The relation list.** While the selection in the open sketch fits a relation and no shape is
  held or under way, the carousel lists the relations instead of the drawing tools: Horizontal/
  Vertical, Coincident, Tangent, Equal, Parallel, Perpendicular, Fix, MidPoint, Concentric,
  Collinear, Symmetry, in the A-menu's Sketch selection order, only those the selection fits by
  the same filter as that context (each command's own selection rule,
  `vr_sketch_draw::relations`): two lines give Coincident, Equal, Parallel, Perpendicular,
  MidPoint and Collinear, not Concentric or Tangent. Whatever the commands take from the
  selection comes in as they take it (model edges and corners once the relation commands accept
  them). Dimension is left out: it waits for its value to be placed by a press, so it is not done
  at once. The list turns in as soon as the selection fits and back to the tools as soon as it
  does not, the new list growing in from smaller and greyer (0.15 s). It looks and slides as the
  tools do, with each relation's 3D icon, but nothing peeks above or below: the stick's up and
  down keep sizing the grab sphere, which selecting needs. A flick left or right only brings the
  next relation to the middle (a tick, its name said at the hand) and wakes the list for two
  seconds (each flick starting them again). While it is awake the right A (the Confirm action)
  applies the relation in the middle to the selection, and a small "A" sign stands low on the
  middle icon's right to say so; asleep, A opens the A-menu as ever. Applied, a relation is one
  undo step, a tick and "Parallel added" (its name) said at the hand; the selection stays (unlike
  the window's button, which clears it) so another can follow; the applied one leaves the list
  while the selection stays, the next comes to the middle, and the list stays awake. One the
  sketch already determines, or that the solver refuses (Perpendicular to lines made parallel),
  changes nothing and its refusal is said at the hand.

- **On a face.** With nothing open, a press with the right ray on a flat face (or on an origin or
  construction plane, where shown) selects it as ever, and a second press straight after its part.
  Held and dragged, once the ray has swept 1.5° off where the trigger went down (about 1.3 cm at
  half a metre, the hand turning or moving), a new sketch opens on that face (New Sketch's own,
  `sketch.create`, one undo step; flat by the face's exact surface) and the drag draws on in it:
  the first point where the trigger went down, the shape following the ray's point on the face,
  made where the trigger is let go. The sketch stays open.
- **In a sketch.** With no tool open, or a drawing tool (the Line, and every tool that puts two or
  three points on the plane: rectangles, circles, arcs, polygons, slots), the right trigger is
  the drawing's from its press until it is let go, and clicks nothing else. The press puts the
  shape's first point where the ray is (the tool started first when none is open). Dragged past
  the 1.5° and let go, the release puts its second point: a line is that one line, a rectangle,
  a circle or a polygon is made, and a three-point shape (the 3-point arc, the slot) has its two
  ends, or centres, and takes its third point (the point the arc passes through, the slot's side)
  by a press. Let go where it went down, the first point stays: with the Line tool a polyline
  begins, each further press adding a point, a press on its first point closing it; another tool
  takes its next points a press each (a rectangle's opposite corner, an arc's end and then the
  point it passes through). A further point of a shape under way goes where the trigger is let
  go, so it can be moved while held. A tool the trigger started stops once its shape is made (the
  sketch stays open, so a press of the left Y, Undo, then undoes the shape); one opened from the tool arc or
  the tools window stays open, as on the desktop. A tool that picks (a constraint, Trim,
  Dimension) keeps the trigger's click.
- **The app's own drawing.** The points go down as the window's clicks put them
  (`tools::on_hover`, `sketch_dims::placed`, `tools::place`): the same horizontal and vertical
  inference, the same lining up with other points, and the constraints the desktop makes with the
  shape; each shape is its tool's own command, one undo step.
- **Snapping.** The point being drawn, the first one of a press too (also the one a drag on a
  face starts its new sketch with), snaps onto what lies near the ray, by its angle off the ray as
  seen from the controller: within 1.5° onto a point, nearest first (a curve's end, a point of
  the sketch, a circle's or an arc's centre, the sketch's origin, a line's middle, and of model
  faces lying in the sketch's plane their corners, the middles of their straight edges and the
  centres of their round edges), else within 1° onto a place on a curve (the sketch's, a face's
  outline projected into it among them) or on those faces' edges. What it is on holds it to 1.5
  times that. All of it is read from the exact sketch and the exact model (a face lies in the
  plane by its exact plane; its points come from its exact outline, and a place on its edge from
  the kernel's closest-point solve on the edge's curve), never a mesh (`vr_sketch_draw::snap`).
  It goes down with what the drawing command takes for it, as the window's snap: a point of the
  sketch is joined to (Coincident), a line's middle is kept (Midpoint), a place on a curve stays on
  it, a model corner is projected; a model edge's middle or centre and a place on a model edge
  are free points there. With nothing near, the tool's own inference stands (about 1°, its
  window's reach through the ray's camera). A small mark in the room shows where (a diamond round
  a point, a cross on a curve, square to the eyes, about 1 cm across at arm's length; shown before
  the press as well, where a press would put the first point), and the readout names it ("End",
  "Midpoint", "Centre", "Origin", "On curve", "Corner", "Edge middle", "Edge centre", "On
  edge"). The window's own snaps reach about 1° there: a hand-held ray needs more, which is why
  the headset adds this. While the left stick sets the point finely nothing snaps it.
- **Back** while an element the trigger began is under way (the trigger held mid-drag, a first
  point placed by a quick press, a polyline, a 3-point arc or slot waiting for its last press, a
  sketch just opened by a drag on a face) drops that element only: a polyline keeps the segments
  already drawn, another shape's points are dropped, the tool the trigger started stops, and
  nothing is undone. That press is never Back's, on its frame or a later one while it is held,
  and a trigger still held after it starts nothing until it is let go. A fresh press of B after
  that is Back as ever: with the shape finished and no tool running it does nothing (the left Y
  undoes the shape).
- **Pulling a region into Extrude.** A press with the ray in a closed region of the sketch (the
  inside of a rectangle, a circle: the innermost one there, by the sketch's solved profile) is
  also watched for the hand going across the sketch's plane (along its normal, whichever way the
  controller points): pushed toward the sketch or pulled back more
  than 1.5 cm while the ray has not swept the 1.5° that makes a drawing, it is a pull. Whichever
  comes first decides, and the other is off for that press. Nothing of the press stays a drawing
  (its first point is dropped as Back drops it, no undo step) and Extrude starts on the region, or
  on every region selected when the one under the ray is among them, as its button starts it
  (the sketch is finished first, as on the desktop, its drawing kept). Its arrow stands where the
  ray met the sketch, and the pull goes straight on as the arrow's drag while the trigger stays
  down: the distance is the hand's way along the arrow (the plane's normal) since the press, one
  to one in the room, so pulling back toward you extrudes toward your side of the sketch and
  pushing forward the other way (with the ray nearly along the plane, most of the hand's way is
  across the normal and little of it counts). The other hand's stick sets the level and its
  trigger the snap as for any handle. Letting the trigger go leaves Extrude open with its arrow: A confirms
  it, B cancels. A quick press in a region without moving is a point of the drawing tool as ever.
- **The same with nothing open.** The right trigger pressed with the ray on a closed shape of a
  shown sketch selects it as ever (`vr_sketch_draw::profile_over`). Held, and the hand moved more
  than 1.5 cm across that sketch's plane, Extrude starts on it (on every selected shape of that
  sketch when it is among them) and the hand goes on pulling the distance, as above. A hand that
  only slides along the plane pulls nothing.
- **The left hand.** The left stick's forward, rest and back are steps about the snapping's
  centre, which its left and right move ("The snapping's step", below): 10, 1 and 0.1 mm to begin
  with. While the right trigger holds a shape, the left X steps forward through Line,
  2-Point Rectangle, Center Rectangle, Center Diameter Circle, 3-Point Arc, Inscribed Polygon and
  Center to Center Slot (`vr_sketch_draw::CYCLE`), and Y back;
  the shape changes at once, keeping its first point, and the tool chosen stays for the next
  shape. Meanwhile an action bound to X or Y (out of the box Undo, on the Y) reads them let go, on
  that press and until it is let go, so Y steps the tool back and undoes nothing. (Without the
  right trigger held X and Y are left to what else reads them: the Y undoes.) While a shape
  is under way the left trigger held snaps its size to the level's step: a line's length (its
  way kept), a rectangle's width and height, a circle's diameter, a polygon's radius, an arc's
  chord and then its radius, a slot's length and then its width; never to nothing. Not while the
  point is snapped onto something of the sketch, which wins as on the desktop. The left stick
  picks the level as everywhere else: forward 10 mm, the middle 1 mm, back 0.1 mm (taken past 0.6,
  kept until back within 0.35; the power of ten nearest them in an inch design), and held back
  the point moves a tenth of the ray's movement from where both were when it went back
  (`scrub::Follow`'s fine level), so small sizes are set by hand; back in the middle it is where
  the ray is again. Meanwhile the left trigger selects nothing and the left stick scrolls,
  undoes and redoes nothing. Felt: a tick as a point goes down, a light buzz as a press becomes a
  drag, a tick in the left hand at another tool, a stronger one at another level or the snap
  going on or off, a light tick at each snapped step.
- **The shape's sizes stand at the shape** in the room while it is drawn ("Measurements in the
  room", below), lengths in the design's unit as it shows them: a line's length beside its
  middle and its angle beside its start ("24.50 mm", "30°"); a rectangle's width beside the
  middle of its side along the sketch's X through the first corner (a centred one's: through the
  corner being placed) and its height beside the middle of its side along Y through the corner
  being placed; a circle's diameter on the circle across from the point being placed, along it
  ("Ø12.00 mm"); a polygon's radius halfway out to the corner ("R 8.00 mm"); an arc's chord at
  its middle, then its radius and angle there ("R 10.00 mm · 90°"); a slot's length on its
  centre line, then its width halfway out to its side at its second end.
- **The readout** inside the right controller, where the tool arc's name stands, keeps what is
  not a size: the drawing tool's name for 1.5 s after it changes (or a shape starts), what the
  point is snapped onto, and while the left hand snaps or the level is not the middle one its
  step ("Step 1.00 mm · snap"); before a shape has a size, or for a tool whose sizes are not
  known, the tool's name as before. Nothing while that is all there is. Written again ten times a
  second at most.
- **The tool arc** in an open sketch shows the sketch's tools ("The tool arc's contexts",
  above); a drawing tool taken from it is the trigger's from then on. With some of the sketch
  selected it shows instead the relations (and Construction, Dimension, Delete) that fit the
  selection, each made at once.
- `vr.state` reports it (`sketch_draw`: the current drawing `tool`, the one the trigger
  `started` while it runs, the trigger's `press` (its `stage`: `watching` a face, `opening` its
  sketch, the `first` point or the `next` one, and whether it is `dragged`), whether a `shape`
  and a `polyline` are under way, the left hand's `level`, `snap` and `fine` control, what the
  point is `snapped` onto (its `kind`, where it is, `at`, and the point argument it goes in as,
  `id`; null on nothing), how many model points and edges the open sketch offers to snap to
  (`model_snaps`), the `readout`, what the `last` press did (`pressed`, `placed`, `made`,
  `closed`, `same_point`, `ended`, `pulled` into Extrude, `refused`) and the buttons `taken`
  (`right_select`, `left_select`, `back`)). A pull into Extrude shows in `handles` as a `pull`
  `by` `trigger`.

The numbers (the 1.5° that makes a drag, the tenth, the 1.5° and 1° snap reaches and their 1.5
hold, the 1.5 cm that makes a pull) are first guesses, to tune in the headset
(`solidcraft_vr::sketch_draw`, `crates/vr-ui/src/sketch_draw.rs`).

**Editing and dimensioning a sketch by hand.** While a sketch is open (and no dialog), the grab
sphere is a pointer into it: the right grip drags its points and curves as the mouse drags them in
the window, changes its dimensions' values, and places new dimensions as the Dimension tool does.

- **What the sphere is on**, decided on the sketch as solved, never on what is drawn: a point of
  the sketch anywhere in the sphere first (a point wins over the curves that meet there), else
  the nearest line, arc, circle or other curve the sphere reaches (measured on the curve's exact
  shape: an ellipse, a conic or a spline on its exact pieces, off the sketch's plane too), else a
  dimension's value whose text is within 0.8 cm past the sphere, else a relation's glyph within
  0.6 cm past it. What it was on is held to one and a half times its reach. The sphere turns red
  and what it is on lights in its red, drawn in the room: a point's dot, a curve over its length,
  a value's sign, a glyph with the curves and points its relation ties. The points and curves are
  only those the window shows (`SketchPointVisibility`, `sketch_curve_visible`).
- **The workpiece's edges and corners**, for a relation or a dimension to tie the sketch to: with
  no point, curve, dimension's value or glyph of the sketch in the sphere, it is on a body's
  corner anywhere in it, else the body's edge it reaches, decided on the body's exact B-rep as the
  sphere decides with no sketch open (`vr_grab::touched`; the bodies it may touch, shown and not
  faded), before the closed shape it is over. Any edge or corner counts, on the sketch's plane or
  off it: it is touched where it is and lit in the sphere's red there (and in the design view, as
  the pointer's hover lights it); nothing of it is drawn on the sketch's plane while it is only
  touched, so many edges near the sphere make no clutter. A face is not taken: the relations take
  a body's edges and corners, not its faces (pick the face's edges). It is taken alone at every
  size of the sphere (never with what a press takes together). A press selects it as a click in
  the window would (the window's own item: the edge by its middle, the corner where it is), added
  with the left grip held, so a sketch point and a body's corner, or a line and a body's edge, are
  selected together. Once selected, where it lands on the sketch's plane (what a relation will tie
  to: its projection, `sketch_selection::model_projection`, worked out as the commands project
  it, without adding anything to the sketch) is drawn dotted, a dot for a corner or an edge seen
  end on, in the selection's colour (`sel_edge`), until it is no longer selected (at most 8
  pieces). The relations the selection takes are then on offer as for sketch geometry
  (`CommandSpec::for_selection`): the edge or corner goes in as its reference, which the command
  projects into the sketch first, in the relation's one undo step, linked to the body so the
  sketch follows when the body changes (the window's constraint tools' path, #6348); only what
  the relation needs is added, and it stays in the sketch drawn as the window draws projected
  geometry (its own colour, not dotted). A point and a
  corner take Coincident; a point and a straight edge Coincident and Midpoint; a line and a
  straight edge Parallel, Perpendicular, Collinear, Equal, Coincident and Midpoint; a circle or an
  arc and a round edge Concentric, Equal, Tangent and Coincident; a line and a round edge, or a
  circle and a straight one, Tangent. Two of the body's, or one alone, take none (nothing of the
  sketch to tie), nor do Horizontal/Vertical, Symmetry and Fix. Moved with the grip held, it drags
  nothing; B with the grip held deletes nothing of it. The Dimension tool (left X held) picks it
  too, as the window's does (#7912): an edge is a length of its own as a curve is, a corner waits
  for the second pick as a point does, and the dimension measures to its projection. `vr.state`
  reports it as `on` `model_edge` or `model_corner` (its `id` the body's name), and the
  selected ones' `projection` (runs of points on the plane).
- **The dimensions stand in the room** while the sketch is open: their extension and dimension
  lines and arrowheads where the window lays them out (`dim_layout_reaching`, for a value 1.2 cm
  tall), and each value on a sign turned toward you, as the window writes it ("25 mm", "Ø20 mm",
  in brackets when driven). At most the 24 nearest you stand at once. A sketch whose dimensions
  are hidden shows only the one being placed.
- **The sketch's origin and its circles' centres stand in the room** too, drawn over the model so
  it does not hide them. The origin: two arrows 1.5 cm long whatever the model's scale, lying in
  the sketch's plane along its X and its Y, in the theme's `axis_x` and `axis_y` (the colours of
  every axis SolidCraft draws). Each circle's and arc's centre as the window draws a sketch point:
  a square 3 mm across in the point's colour (`sketch_point` once fully constrained,
  `sketch_point_free` before, `sketch_locked` fixed, `sketch_conflict` in conflict), with a ring
  in the selection's `sel_edge` round it while it or its circle is selected; none while the sketch
  hides its points. A centre is a point of the sketch: the sphere is on it (and reddens it) as on
  any point, and dragged it takes its circle or arc with it.
- **The sketch's relations stand in the room** too: each constraint's glyph where the window lays
  its glyphs out (`sketch_tools`: one by each entity a relation ties, beside it away from a line,
  stepping along clear of the glyphs already placed and of the dimensions' values, with the
  window's faint leader back to an entity it was pushed away from), and painted as the window
  paints them (its own icon for the relation, or its letter; in conflict, selected and redundant
  as the window colours them), on a sign 1 cm across turned toward you, over the model. At most
  the 32 nearest you stand at once. They follow the sketch's Show Constraints (the Sketch Palette's,
  in the window; `sketch.options` with `show_constraints`): with it off none stand. The headset's
  size stays fixed; the window's zoomed-out hiding is the window's own.
- **Right B with the right grip held** on a point, a curve, a dimension's value or a relation's
  glyph deletes it, as the window's Delete does (`sketch.delete`, one undo step; a relation as its
  glyph's deletion takes it, with the point a shared midpoint leaves). Held on something that is
  selected, the whole selection of the sketch goes with it; what a press takes at the sphere's
  larger sizes is selected first as a press let go would select it (in place of the selection, or
  added to it with the left grip held), so all of it goes. Dragging, the drag ends first where it
  is (its own undo step, as letting go would; the delete is the next); changing a value, it keeps
  what was written. The dimension being placed is taken back instead. The grip then holds nothing
  until it is let go: B again does nothing (it never undoes under a held grip), and let go, B is
  Back's as ever. A press and release on a glyph selects its relation, as a click on the window's
  glyph does; points and curves picked so (with the left grip held to gather several) are the
  window's own items, as its constraint commands take them.
- **The right grip** pressed with the sphere on something of the sketch is that press's until it
  is let go: it holds no model. Let go before the hand moved 0.8 cm (a tap: the drag's own
  threshold, no time limit), it selects what the press takes at the sphere's size, as a click in
  the window selects (the window's own items): in place of what was selected, or added to it while
  the left grip is held, so with the left grip held press after press gathers a selection, at any
  size, the left hand moving the model meanwhile. One element tapped alone stays selected, so the
  relations it takes alone (Horizontal/Vertical, Fix…) are on offer over the right stick at once.
  A tap on what is selected already takes it out of the selection instead, only that, the rest
  staying, with the left grip held or not (tap, tap toggles; a tick either way). At the larger
  sizes a tap takes out everything the press would take together when all of it is selected; when
  only some of it is, the tap selects it as before. A closed shape is selected as the window's
  profile, for the tool arc's tools; it is not dragged, and a drag of the rest leaves a selected
  shape's other sides where they are, as in the window.
  Moved 0.8 cm, a point or a curve is taken hold of where the hand is then and follows it, and
  with it everything selected when it is in the selection, as a drag that starts on a selected
  entity in the window. What the press takes joins the selection first when the left grip is held
  or the press was on something already selected (so the last of a gathered selection can be
  pressed and dragged in one go, and any of it dragged later); otherwise what it takes becomes the
  selection (what it is on, at the smallest size) and is dragged. A drag deselects nothing: let
  go, what it dragged stays selected, a grab that moves selecting as a tap does. The
  hand's place taken onto the sketch's plane is the target, the point (or the curve's point the
  sphere was on) keeping its way from the hand so nothing jumps (a circle's radius does not jump
  to the hand), and the solver keeps the constraints (the mouse's own drag, `sketch.drag` each
  frame, the rest of a selection it is part of moving with it). Letting go ends the drag
  (`sketch.drag_end`): the model follows, and the whole drag is one undo step. Moved 1 cm on a
  dimension's value, the value follows the hand up and down: up bigger, down smaller, 1 mm (or
  1°) for each centimetre at the normal level, written as typing it would (its unit as written)
  through `parameters.change`, the sketch solving at it, one undo step for the whole change. A
  driven dimension and a value that is a parameter or a formula refuse, saying so. Pressed on
  nothing, the right grip is the model's grab as ever.
- **Turning while dragging.** Twisting the right hand about the sketch's normal while it drags
  turns what it drags with the move: a curve, or a selection dragged by a point or a curve in it
  (a point dragged alone has nothing to turn; a circle, an arc or an ellipse dragged alone by its
  edge changes its radius, and does not turn). The twist is the hand's turn since it took hold,
  measured about the sketch's normal as the model stands (its swing-twist part: tilting the hand
  other ways turns nothing; the left hand turning the model under it counts too), counted on past
  half a turn. Nothing turns until the twist passes 8° either way (`sketch_edit::TWIST_START`), so
  a plain move does not turn by accident; past it the turn follows the hand from there (8° less,
  no jump), and stays on for the rest of the drag. It turns about where the hand took hold: the
  point dragged, or the curve's point the sphere was on, as the move carries it. Each frame is one
  `sketch.drag` with `turn`, what is left of the turn asked for (the engine moves first, then
  turns about the grab in held solves as it drags: the constraints decide, so a line held
  horizontal or vertical, or a selection holding one or a fixed point, moves and does not turn,
  and the rest of the sketch follows as far as it can; `turned` says how far it went). Circles,
  arcs and ellipses in a selection turn about the grab whole: their centres go round it and an
  arc's ends turn with it, radii kept. It is all in the drag's one undo step; B with the grip held
  and letting go do what they do for any drag. `vr.state` reports the drag's `twist` (degrees
  since it took hold), whether it is `turning`, the `turn` asked for and how far it `turned`.
- **While a drag or a value's change goes on**, the left hand is its modifier: the left stick
  held forward takes the value ten times as far, held back a tenth, and flicked left or right moves
  the snapping's centre a power of ten; the left trigger held is the snap for all of it: a value
  to the level's step about the snapping's centre (10, 1 or 0.1 mm; 10°, 1° or 0.1° to begin
  with; "The snapping's step", below), a dragged point (and a selection dragged by it) onto that
  grid on the sketch, a dragged curve (and a selection dragged by it) by whole steps from where
  the hand took hold, a turn by whole steps of the angle's grid at the same level and centre (10°,
  1° or 0.1° to begin with), with a light tick in the right hand at each step it takes. The left trigger
  then selects nothing (until it is let go), the left stick undoes nothing, and the right stick
  sizes no sphere. The left grip snaps nothing: it holds the model as ever, so the model can be
  turned under a drag, and gathers the selection. The value being changed stands on its own sign as the hand has it, ahead of the sketch
  between two writes (painted again ten times a second at most); the readout inside the right
  controller says only the step and the snap ("Step 1 mm · snap"; nothing at the middle level
  unsnapped), or where a dragged point goes, or how far a dragged curve went ("Moved by 3 mm,
  2 mm · 1 mm · snap"), and once it turns how far it turned beside it, with the angle's step
  ("Moved by 3 mm, 2 mm · turned 12° · 1 mm · 1° · snap"). Values are written at most twenty times a second,
  five while a write takes long (the sketch and what follows it slow to solve), and once more when
  let go.
- **The Dimension tool.** The left X is its button, held: pressed while a sketch is open and
  neither the right trigger nor the right grip is down, and for as long as it is held, the readout
  inside the right controller says "Dimension" and each right grip press with the sphere on a
  point or a curve picks it, as clicks do in the window: one line gives its length, a circle its
  diameter, an arc its radius, two points the distance between them, a point and a line the
  distance across, two lines the angle between them, and so on, whatever `sketch.dimension`
  measures of them. A point alone waits for a second pick. As soon as the picks make a dimension
  it stands on the sketch with its value, in the accent (the readout keeps saying "Dimension",
  the value being on its sign; in the design already, made as the
  window's tool makes one: `sketch.dimension` with the same options; a dimension the sketch cannot
  take as a driving one is placed driven).
- **X let go**, the right grip goes back to its own work at once (dragging, selecting, changing a
  value): it picks nothing more, and a pick that made no dimension yet goes. A dimension standing
  stays: its value is held and moved as any other's, the sketch solving at each value (the first
  dimension of a sketch scales it, as the Sketch preference says); right A keeps it at the value
  shown; right B takes it back (the design as it was before it). With nothing standing, B is
  Back's at once. Starting something else on the sketch with one standing (dragging a point or a
  curve, changing another dimension's value, the first pick of a new hold of X) keeps the one
  standing first. A pick that makes no dimension says why and leaves the one shown; a third pick
  in one hold starts the next dimension from it.
- **From the tool arc** (the Sketch context's Dimension, `SketchEdit::arm_dimension`), which cannot
  be held, the tool is armed until B: the readout says "Dimension (armed)", the right grip picks
  as with X held, A keeps a dimension standing and the tool stays armed for the next, B takes one
  standing back and, with none, disarms the tool. The left X pressed and let go disarms it too.
- `vr.state` reports it (`sketch_edit`: whether the tool is `armed` from the tool arc, whether X is
  `held` for it and whether the grip is `picking`, what the sphere is `on` (its
  `kind`, `id` and where it is), the `press` (`waiting`, `dragging` with where the point goes,
  `scrubbing` with its `value`, `level` and `snap`, or `held` with what it still holds), the
  `picks`, the `draft` being placed, the `dimensions` and the relations' `glyphs` standing in the
  room with where, the sphere's `choice` (`one`, `points_and_curves` or `everything`) and the ids
  of what a press takes `together` with it, the snapping's `centre`, the `readout` and what the
  `last` press did, `selected`, `added` and `deleted` among them).

The numbers (0.8 cm to drag, 1 cm to change a value, a centimetre a step, 0.8 cm past the sphere
for a value, a value 1.2 cm tall, the origin's 1.5 cm arrows, a centre's 3 mm square and 7 mm
ring, a glyph 1 cm across reached 0.6 cm past the sphere) are first guesses, to tune in the
headset (`sketch_edit`).

**The snapping's step.** Everything a hand snaps (a shape's size as it is drawn, a dragged
sketch point or curve, a dimension's value, a handle's value, a number changed in a window) keeps to a
step chosen by one stick: the left one while a sketch is open, else the other hand's of a pull, a
number's change, a drag or a drawing; that other hand's trigger held is the snap. Held
forward the step is ten times the snapping's centre, at rest the centre, held back a tenth of
it, as before. New: the stick flicked right makes the centre ten times as big and left a tenth
(a buzz; from 0.01 mm to 100 mm, 1 mm to begin with, and the same powers of ten of a degree for
an angle), so the three steps can be put where the work needs them, 100, 10 and 1 mm or 0.1, 0.01
and 0.001 mm. Only the grid moves with the centre: how far a value follows the hand stays the
level's. The step as it is now (the centre at the level the stick holds: "1 mm", "0.01 mm")
stands on a small sign near the controller's top end, 3 cm over that stick and 4.5 cm ahead of
it (away from you along the controller, so the thumb does not hide it), following the stick held forward or back as it is
held, while the thumb rests on it, read from the stick's
touch sensor (on a controller without one: while the stick is off its middle), and for 1.2 s
after the centre moved. In an open sketch that stick's left and right therefore undo and redo
nothing; the left Y undoes. `vr.state` reports it (`snap`: its `centre` in powers of ten and the
`level` held).

**The Browser.** Select on Browser opens the window's own Browser beside the belt (Select again
closes it), on its left by default (Browser window: left, right, or toward the view, under a belt
at the top and over one at the bottom). Beside a belt at the top it hangs down from it, its top
level with the belt's; beside one at the bottom it rises from it, its bottom level with the
belt's. Move in front of me (its More menu) puts it where Options opens. Every row the desktop Browser has, with its folds, eyes and selecting. The ray is its
pointer and Select its click; with the ray on it, the stick scrolls it, and so does Select dragged
up or down (above). Pointing at a row lights
its part. It only views the design: a row is never renamed or dragged there, a double click is
a plain click (no editor, dialog or edit in place opens), a sketch's Edit button does nothing, the
history marker stays where it is, and Document Settings only shows its values; the component's
radio still activates it.

**The Browser menu.** Press the left menu button: as it goes down, the design's Browser stands
at the left hand as a menu (nothing else is on that button, so there is no
waiting for it to be let go). Pressed again, it goes as the button goes down; held, a press does
nothing more, however long. It stands where the hand was when it
opened, upright, facing you across the floor, 8 cm past the hand. It is moved through as the
tool arc is: what is level with the hand is lit, and the column slides the other way as the hand
moves, twice as far (the arc's slide), so the next places come under the hand quickly and a long
list needs little travel; each column eases to where it stands as the arc's row does. The menu
follows the hand in and out by up to 6 cm while the hand moves across it (the arc's follow), and
while it is open the left controller's shell is see-through (a quarter as opaque, fading there
and back in about half a second; its buttons stay solid), so the menu shows through the
controller. It is a faster way to the rows of the Browser's window, which is as it was.

- **Groups.** The first column: the rows the desktop Browser lists under the design, in its
  order, each its icon with its name beside it: Origin, Bodies, Sketches, Construction, Features
  (History, with its sketches, while the history is in the Browser), Joints, and Components (the
  design's top-level placements, which the Browser lists under the design itself). A group with
  nothing in it is left out, as the Browser draws no folder for it; Document Settings, Named
  Views, Canvases, Point Clouds and Analysis are left out too. The icons are 4 cm, 5.5 cm apart.
  The hand's height picks one: a group passes the hand every 1.8 cm of travel (a third of their
  spacing, the column sliding the other two thirds the other way; between two it stays until the
  hand is 0.6 of a place past it), and the group the hand is on stands level with it, 1.25 times
  as big and outlined in the VR accent. Pushed past the first or the last group the column comes
  along with the hand, so coming back takes the next group at once. An icon is the
  tool arc's sculpted 3D one where the set has it (all seven groups do: `origin`, `body`,
  `sketch`, `construction`, `feature_group`, `joint`, `component`), and the flat one, framed in
  the accent while lit, until the models are on the GPU. The menu opens on the Features every
  time (the last group of a design without joints or components), whichever group it was closed
  on; a design without features opens on the nearest group it has.
- **Items.** Move the hand 4 cm to the right of where the menu opened: the lit group's items
  open in a list beside the icons, whose names fold away, and the groups move 3 cm to the left
  with the list beside them; the first item is level with the hand
  (or the one the list was on when it last showed this group). A row is 2.4 cm tall and 16 cm
  wide, the rows 2.8 cm apart: the item's icon as the Browser draws it, its name, and at the
  right its eye, open while it is shown and struck through while it is hidden (a feature that
  made no body has none). A hidden or suppressed item is faint, a selected one has a bar in the
  accent down its left edge, and the one level with the hand is lit in the accent and a little
  bigger. The list slides against the hand as the groups do: a row passes the hand every 0.93 cm
  of travel, so the tenth row is 8.4 cm down and the twenty-fifth 22 cm, each with its tick. At
  most ten rows show, around the row the hand is on: with more, the rows shown move on with it,
  three rows kept in sight past it while the list goes on that way, a row
  growing in at one end as one shrinks away at the other, and a small arrowhead over or under
  the list where it holds more. The item under the hand is
  lit in the design as its row under the pointer lights it in the window (a body, a placement's
  bodies; a feature, a sketch, a plane, a joint). The group is kept while the hand is in the
  list, whatever its height; 1.5 cm back left of the threshold the list closes, and the group
  stands level with the hand again.
- **Buttons.** 8 cm to the right of where the menu opened the hand is on the lit row's buttons:
  small square icons (2.2 cm, 2.6 cm apart) in line in the row, the first where the row draws
  its eye, the others on past the row's end. First its eye (Show/Hide), as its row's eye is; then,
  of the entries of its row's own menu in the Browser, those a controller alone can do and that
  can be done now: Edit Feature, Edit Sketch (a feature's Edit Profile Sketch), Edit Joint,
  Create Sketch (a plane), Activate (a placement), Isolate, Suppress or Unsuppress, Roll Back
  Here, and Delete last. Never Rename, the clipboard, an export, a colour or a material, nor what
  only moves the desktop's view (Zoom to Selection, Find in Timeline); the tools are the tool
  arc's. The hand comes onto the first; each 1.5 cm further right is the next one (between two
  it stays until the hand is 0.6 of a step past it), and back left it steps back, then, 0.9 cm
  left of the first, is on the plain row again. The button the hand is on is 1.25 times as big
  and in the accent, with its name on a line above it. While the hand is on a row's buttons
  every other row of the list is faded (35% as opaque), so that row alone stands out; back on
  the plain row they are as they were. The hand's height still picks the row, and on another
  row it is on the same button there (Suppress stays Suppress, the eye the eye, wherever that
  row has it); a row without that button has the hand on the button at the same place (its last
  where it has fewer), and a row with no buttons is a plain row, the next one that has some
  opening on its first.
- **X accepts** what the left hand is on. A button is pressed as a click on that entry of the
  Browser's menu does it (the app's commands, a step Undo takes back): the eye and the other
  switches leave the menu open, so one item after another can be hidden or shown; Edit, Create
  Sketch and Delete close it. An item in the list is selected in the design as a plain click on
  its row in the Browser selects it: alone, or as a pick where an open dialog takes it. On a
  group X does nothing. What was done is said at the left controller. A Delete that would take
  other features with it, or make some fail, asks first on a line under the button (the
  desktop's own question, which nobody sees in the standalone headset): X again deletes; B, or
  the hand leaving the Delete, keeps everything.
- **B** (the right one) closes the menu, and that press does nothing else: no Back.
- **Left past the groups, and a little more,** closes it too: with the hand on the groups, 7 cm
  to the left of where the menu opened. Up to 3 cm nothing happens, so a hand coming back from
  the list a little too far closes nothing (from where the list shuts that is 9.5 cm of travel);
  from 3 cm on the menu shrinks, to half its size, so the close is seen coming, and moving back
  right undoes it. It is felt as B's close is.
- **While it is open** the left X is the menu's alone (it arms no Dimension, steps through no
  drawing tools, turns no Fillet into a Chamfer), and X and B are read let go by everything else
  until they are let go after it closed. The left hand's ray is not drawn and points at nothing,
  and its trigger and stick do nothing. The left grip still moves the model, and while it is held
  the menu rides with the hand and keeps what it is on. Y still undoes, the menu following the design as it changes: its
  groups and its list are read again, the hand staying on its group (a group that went from under
  the hand closes its list, and none opens until the hand has come back left), and it closes when
  another design is shown. The right hand works as ever; with the tool arc open the menu button
  and B are the arc's.

Each group, item or button the hand comes onto is felt as a tick, and the list or a row's buttons
opening a little stronger; they come in over 0.12 s. The menu's signs are drawn over everything, so the
model never hides them; the groups' 3D icons stand in the room's depth,
as the tool arc's. Every size, threshold and time above is a named constant of
`solidcraft_vr::browser_menu` (the slide, the follow, the easing and the 0.6 band are the tool
arc's own; how see-through the controller goes and how faint the rows out of focus are, of
`crates/vr-ui/src/browser_menu.rs`), a first guess to tune in the headset. `vr.state` reports the menu
(`browser_menu`: `open`; the `column` the hand is in, `categories`, `items` or `actions`; the
`categories` with their kinds, names and counts; the `category`, the `item` (its key, name, eye
and whether it is selected) and the `action` (the button: its id, `eye` for the eye) the hand is on; the
`actions` offered; `focus` while the hand is on a row's buttons and the other rows are faded;
the list's `scroll`, the `rows` shown and where it holds `more`; a Delete's
`question`; `closing`, how far the hand has gone toward closing the menu to the left, 0 to 1;
and where the menu stands, `anchor` with its `right` and `up`, the hand `across` and
`up` of it and the `thresholds` (how far right the `items` and the `actions` open, the hand's
travel for the next `action`, `row` and `category`, and how far left it is to `close`), to move
a scripted hand along it; closed, the group it `opens_on`).

**Joints** are drawn as the window draws them (their badges, where their eyes and the Joints
folder show them), over the model.

**Passthrough** (the real room): where the VR software can show it, the model stands in the real
room instead of the drawn one, with no backdrop, floor or floor grid; the controllers, the belt,
the signs and the menus are drawn over the room as ever. Two ways, the first the VR software
offers: its alpha-blended view (`ALPHA_BLEND`: not tried on a headset yet, the Steam Frame's
firmware does not offer it yet), or Meta's passthrough (`XR_FB_passthrough`: a Quest's own
runtime, which offers only the opaque view), the cameras' picture as a layer under the drawn one,
blended over it by its alpha. Meta's is started when the room is first wanted and stopped when it
is not (its cameras off), and the headset app's manifest asks for it
(`com.oculus.feature.PASSTHROUGH`), without which the runtime does not offer it. While it runs,
Meta caps a Quest 3's clocks (CPU level 3, GPU level 2) whatever the app asks for, so frames take
longer: the log says when it starts and stops. Off by default (Preferences › XR › VR, the belt's
Room). Where neither way is there, or Meta's fails to start (the log says
why), nothing changes. The log says at the start of each session which blend modes the VR
software offers and whether and how the real room can be shown.

**Pull the headset off** to turn it on or off with no menu, as glasses are taken off: bring a
hand into the area beside the headset (a very light tick says it is in), close its grip there (a
light tick), and pull the hand out of the area, whichever way: a stronger buzz, and the room
changes. The area is a ball fixed to the head, 0.065 m in radius, its middle 0.115 m to the
hand's side of the middle of the eyes, 0.015 m below them and 0.055 m in front of them; the pull
counts 0.015 m past its surface. The left hand has the same area mirrored, and both hands may take hold at once: the
first to pull out counts, once. It arms only on the frame the grip goes on (the buttons' own
thresholds: held from 0.6, let go below 0.4), with the hand holding nothing (the model, the
belt, the section, the menus, a part), its grab sphere on nothing of the design and the other
hand not grabbing something of its own; while armed the grip grabs nothing. Letting go before
the pull, or the other hand's grab, gives it up without a word, and the grip then does nothing
until it is let go. It changes the same Passthrough setting (kept, and shown in Preferences);
where the room cannot be shown, a short tick is all it does.

**The little headset** shows that area, which nobody can see beside their own head. Open the
settings menu (the left menu button) on "Headset gesture" (pick it in the menu's list, or press
the menu button with the right hand in the area): a small headset stands in front of you, turned
as your head is, with the area and the ball the pull counts at as glass balls on it and a dot
where each hand is round your head. The area lights up with a hand in it, more once it is held,
and flashes as the room changes. The menu's rows set, at once and kept: the area's place (to the
side, up, forward) and radius, how far the pull goes, which button takes hold (the grip, the
trigger or either), whether the left hand takes part, whether coming into the area is felt, and
the little headset's size and place and whether it stays with the menu closed.

**Settings** (Preferences › XR › VR, applied at once, also with the headset on, where the belt's
Options shows the same page): which inputs
(trigger, grip, A/X, B/Y, stick click, menu) do Select, Grab, the tool arc, Confirm, Back,
Undo, Redo, Put back and Section, and on which hands; what the ray selects with no
tool running (all, corners, edges, faces or parts) and its reach on corners and edges; what the stick does; what both hands do (scale and
move; scale, move and turn with both hands equal, the default, where hands closer than 1 cm
turn nothing; or the first hand holds and turns while the second scales); the real-size snap; when the scale (1:1, 1:4) is shown; the belt's bubbles' size, how
faint what cannot be taken is; the signs' size, the
ray's length, the vibration's strength, where the model first appears, and how fast the stick
pushes a held belt or window; where the belt stands (top, the default, or bottom), whether it is
locked, its height at the bottom, its distance and curve, where the Browser's window stands and
how big it is,
whether joints are drawn, the VR accent (above), the display (the render resolution, the
refresh rate and the frame-rate counter, above), and each controller's fit (below). The labels
beside the sticks are off by default (settings saved before turned them on have them turned off
once, as they are read; the setting turns them back on).
"Restore VR defaults" puts them back.

Where the VR software hands out the models of the controllers actually held
(`XR_EXT_render_model`, SteamVR does), they are drawn in place of the boxes, their stick, trigger
and buttons moving as the runtime reports them. A Meta headset hands out its own models instead
(`XR_FB_render_model`: the Quest's own runtime, and Quest Link with its developer runtime
features on), placed at the grip, their parts still; their pictures are KTX2 (Basis Universal),
which SolidCraft does not read, so SolidCraft paints them itself (their battery quad left out).
The headset app asks for them in its manifest (`com.oculus.permission.RENDER_MODEL`), without
which the runtime does not offer them. Elsewhere a box stands for each controller.

A controller's model is drawn in SolidCraft's own look (`controllers::Look`): the body in the
boxes' colour and its buttons, stick, trigger and grip in a lighter one, told apart by the bone
that moves each vertex (Meta's models are one mesh skinned to a bone per button) or the node a
mesh hangs on (`model::Part`). Each part glows in the pressed ray's colour as far as it is pressed
(the trigger and grip as far as they are pulled, the stick a little as it is pushed). On Meta's
models, whose runtime moves nothing, the parts move in their bone's own frame at bind (the inverse
of its inverse bind matrix, in the mesh's space, worked out once a model): a button goes in 1.2 mm
along its bone's axis nearest into the controller and flattens; the trigger turns 20° and the grip
8° about their bone's origin, about the bone's axis that takes them into the handle (toward the
body's middle); the stick leans up to 18° about its bone's origin (under the cap, on its shaft)
toward where it is pushed, and goes in 1.2 mm when clicked. Its way up is from its bone to its
middle (a closed cap's normals cancel out); its x is the controller's right and its y ahead, away
from the user, in the grip's space, carried into the mesh's own space by the inverse of where the
mesh hangs: Meta's mesh is turned 180° about the grip's up and 60° about its x, so read in the
mesh's own axes a push right tipped the stick left and a push ahead barely moved it. A part whose bone has no frame,
or one standing more than 6 cm from it, stays still. The headset app saves each hand's model as
the runtime hands it out, once, to `controller-models/left.glb` and `right.glb` in its external
files folder (`adb pull /sdcard/Android/data/<package>/files/controller-models`; the log says where).

**The controllers' fit.** Preferences › XR › VR › Controllers (also in the belt's Options): for
each hand, sliders that move its model along its own right, up and forward (±10 cm), tilt, turn
and roll it (±90°) and size it (0.8 to 1.2 times) about the grip, applied at once, and a Reset. Out
of the box none: Meta's model at the grip sits on the real controller. What stands around the
controller (the grab sphere, the tool arc's name) moves with it; the rays and where the tool arc
reaches from stay on the aim. The places around the controller (the grab sphere's middle, the
tool arc's name and how it is turned) are starting values set by hand in the headset, each
tunable live (`solidcraft_vr::controller_fit`). While a
hand holds the model its controller's body fades to glass in a third of a second (seen through
face-on, more solid edge-on) and its buttons stay solid; it comes back when the hand lets go.
The left controller's body is clearer still (a quarter as opaque) while the Browser menu is open
at it, so the menu is seen through it, and comes back when the menu closes. A
model with pictures of its own keeps their colours and takes only the glow and the glass.

**Controller inputs.** Preferences › XR › VR › Controllers has Controller inputs… while VR runs:
the Options window (opened in front of you if it was closed) shows every input of both
controllers side by side, live, with Back to its pages (Options on the belt opens the pages
again). Each row has its name, its kind (click, touch, near, value, x, y), and its reading: a light
for a click or a sensor, a bar and number for an amount (the trigger, the grip, the trigger's
force, curl and slide), a dot in a circle for the stick; lit while in use, greyed "not offered"
where the VR software binds no such input on that controller. Above them: the interaction profile
each hand is bound as (`xrGetCurrentInteractionProfile`, read when the controls are attached and
on each `XR_TYPE_EVENT_DATA_INTERACTION_PROFILE_CHANGED`) and whether the sensor extensions are
on. The sensors are only shown (and reported in `vr.state`: `hands.<hand>.sensors`,
`controller_inputs`); no button's job reads them. What the controllers sense
(`input::Control`, bound in `input::PROFILES`):

| Sensor | Touch (`oculus/touch_controller`) | Touch Plus (`meta/touch_controller_plus`, `XR_META_touch_controller_plus`) |
|---|---|---|
| A/B (right), X/Y (left) touched | `/input/{a,b,x,y}/touch` | the same |
| Stick, trigger, thumb rest touched | `/input/thumbstick/touch`, `trigger/touch`, `thumbrest/touch` | the same |
| Finger near the trigger, thumb near the top (on, off) | `/input/trigger/proximity_fb`, `/input/thumb_fb/proximity_fb` with `XR_FB_touch_controller_proximity` | `/input/trigger/proximity_meta`, `/input/thumb_meta/proximity_meta` |
| Trigger force past its travel (0 to 1) | none | `/input/trigger/force` |
| Finger curl on the trigger (0 pointing, 1 flat on it) | none | `/input/trigger/curl_meta` |
| Finger slide along the trigger (0 flat on it, 1 drawn back) | none | `/input/trigger/slide_meta` |

Each extension is enabled where the runtime lists it, and the Touch Plus profile is suggested
only then; a profile the runtime refuses with its sensors is suggested again without them, as it
was before, so a sensor never stops the controllers working. The Index controller's A, B, trigger
and stick touches are bound too.

The room never moves, only the model does. The floor is drawn where the VR software says it is
(`XR_EXT_local_floor`, else the play area), as a grid fixed under you; the design's own grid and
ground shadow are left out in the headset, because they would move with the model. The model
starts in front of you, and is put there again when another design is opened or switched to.
The grip buzzes briefly when it takes hold. There is no stick movement: moving the model is the
only way around, so nobody gets sick. A hand holding the model does not point: moving the model
neither lights nor selects anything.

A sign at the controller says what an item or the stick did. Hiding, isolating and showing are
the desktop's Show/Hide, one undo step each.

A part is one level inside the component active (the Browser's radio): the placement directly
inside it on the way to the body, or the body itself where it is that component's own. With the
design itself active that is the top-level placement; activate a subassembly to point at the
parts it holds, and one inside it to go deeper. A body outside the component active is picked as
with the design active. Hidden and ghosted
bodies are passed through; with a section on, what it cuts away is too, and the cut face stops
the ray.

The window on the desktop goes on as ever: whoever sits at it sees the design, opens files and
runs commands with mouse and keyboard, and the headset shows the result. Preferences › XR
says what the session is doing, or why VR did not start; in a run without VR it says whether
OpenXR was found (the loader beside the program and a registered VR runtime, looked up as files
and settings only, so no VR software is started). Leaving VR in the VR software ends the
session; the window goes on. A start that cannot (no VR software running, no headset, no Vulkan,
the loader missing, safe mode or the software renderer) leaves the app exactly as it starts
without VR.

The buttons are the VR software's to rebind (SteamVR: Settings › Controllers › Manage controller
bindings › SolidCraft). SolidCraft suggests bindings for Valve Index, Meta Touch, Windows Mixed
Reality and HTC Vive controllers, tracked hands (`XR_EXT_hand_interaction`: pinch and grasp), and
one button for any other; SteamVR binds the Steam Frame's controllers from the Index ones.

What is different in a run that started VR, for the whole run:

- The window draws on the Vulkan device the VR runtime created, and while the headset shows the
  design it waits for the headset's frames instead of the monitor's.
- Pictures of the model drawn off the window's thread (thumbnails, file previews) are drawn by
  the CPU: the runtime shares the device's queue, which Vulkan lets only one thread at a time use.

Known limits of this first step:

- The headset shows what the window's design view drew. While the window is minimized or
  covered it draws nothing new: the headset keeps the last picture and gets about ten frames a
  second, so keep the window open. What the window draws for its own camera alone the headset's
  eyes, looking anywhere, would see cut off: so while a headset shows the picture the sketches'
  curves (their own, construction and projected ones, at any size) are sampled whole, each exact
  piece at a fixed share of its own size, a whole circle in about 110 chords, with no view to cut
  them to (`sketch_display::curve_whole`; at most 262 144 vertices a sketch, past which its last
  curves go undrawn). Sampled for the window's view they stopped at an invisible square round
  the middle of that view while the profiles' fill went on.
- The signs, the Browser menu and the joints' badges are drawn over everything (the controllers,
  their rays, the belt and the tool arc hide behind the model).
- A sketch's curves and points light only on the window's own picture: in the headset they are
  picked (while their sketch is open) without lighting up. An edge on the far rim of a face, or in
  an inside corner seen at a slant, is taken from beside the body or right on it, as under the
  mouse: from the face in front of it, it is hidden behind that face.
- The menus, the belt and the signs are a first working layout, not a finished design.
- A VR runtime that stops answering holds the window too (OpenXR's frame wait has no time limit).

### The OpenXR loader

On Windows the OpenXR loader (`openxr_loader.dll`, Khronos, Apache-2.0 OR MIT) is a library an
app brings along, not part of the system. SolidCraft looks for it beside the program first, then
on the search path. Releases do not ship it yet: copy it beside `solidcraft.exe` to try VR
(SteamVR has one in `SteamVR\bin\win64`). Without it Preferences says that the loader is
missing, which is ours to fix and not the VR software's.

## How it works

- `crates/xr`: the OpenXR session (`Runtime`, `Session`), the decisions it makes from what the
  runtime reports (`plan`), the view maths (`view`) and the controllers (`input`, and
  `session/controls.rs`: `Session::attach_controls`, `hands`, `pulse`). It knows nothing of the
  renderer or the UI.
- `crates/vr`: plain maths, tested without a headset. `room.rs` places the model (`Transform`:
  one turn, one scale, one move; where it first appears), `grab.rs` is the one- and two-handed
  grab, `marks.rs` the triangles drawn for each controller and where a sign stands,
  `controller_fit.rs` where a controller's model is drawn (with the user's fit) and where what
  stands around it goes, `tool_arc.rs`
  where the tool arc's items stand and move, which one the hand is on and where its name stands
  at the controller (`label_place`), `icon_models.rs` the tool arc's 3D icons read into meshes
  and packed for the GPU, and where one stands
  (`crates/vr-ui/src/arc_icons.rs` reads them beside the frame, sends them to the GPU and draws
  them), `pull_off.rs` the
  "pull the headset off" gesture's area on the head and when it arms, counts and is given up
  (`crates/vr-ui/src/pull_off.rs` runs it in the frame, before anything else reads the grip),
  `headset_mini.rs` the little headset that shows that area and the hands round the head, `display.rs` dynamic resolution's
  steps, the frame-rate counter's numbers and where its sign stands (`crates/vr-ui/src/display.rs`
  applies the display settings to the session each frame and puts up the sign), `grab_sphere.rs` the grab sphere:
  where it rides, its sizes and how the stick steps them, how see-through it is, and the touch
  decision from a body's exact distance (and its exact box, which only rules a body out),
  `browser_menu.rs` the Browser menu: where its groups, its list and a row's buttons stand and how
  they slide against the hand, which of them the hand is on, the list's ten rows around the
  hand's, and the close to the left
  (`crates/vr-ui/src/browser_menu.rs` reads its buttons, runs it in the frame and puts up its
  cards; `crates/ui-egui/src/vr_browser_menu.rs` gives it the Browser's own rows, eyes, clicks
  and menu entries).
- The grab sphere in the frame: `crates/vr-ui/src/grab_sphere.rs` asks what the ball touches
  and is on, on a thread of its own (one question at a time; the frame uses the last answer, so
  an exact query that takes longer than a frame never holds it), with the model where the hands
  have it that frame; `grab_sphere/draw.rs` draws the ball. It selects and pulls through
  `select.rs` (below) and moves nothing. The measurements are in
  `crates/ui-egui/src/vr_grab.rs` (`exact_box`, `distance`: the kernel's closest point on the
  trimmed faces; `inside`: its point classification; `touched`, `profile` and `first`: which
  corner, edge, face or profile it is on; `pull_plane`: the plane a profile or a flat face is
  pulled out of), with which bodies may be touched and which sketches are shown.
- Confirm and Back: `crates/vr-ui/src/confirm.rs` decides what a press of Confirm's and the tool
  arc's inputs asks for (`press`), watches the OK it asked for until the dialog answers
  (`Watch`), and goes back a step (`back`); what it asks of the app is in
  `crates/ui-egui/src/vr_tools.rs` (`confirmable`, `confirm`, `confirmed`, `cancel`,
  `stop_tool`), which presses the dialog's own OK and Cancel and never applies anything itself.
- Handles on the model: `crates/ui-egui/src/vr_handles.rs` says what handles the open dialog has
  (where each stands in the design, which field it writes, what the field holds) and writes a
  pulled value into the field as text (`drive`); `crates/vr/src/handles.rs` has the maths (where
  a ray or the grab ball is on an arrow or an outline, how far along its line the hand is, the
  value following it: `Drag`, on `scrub::Follow`, the levels and snapping a number field shares)
  and the triangles; `crates/vr-ui/src/handles.rs` stands them in the room each frame, takes the
  press on one before anything else reads it, runs the pull and paces its writes. A pull begun
  from outside (`Handles::begin`: a profile pulled out with the grab sphere) starts with the
  value that has the arrow where the hand is, and puts the arrows over the point the hand took
  (`vr_handles::Handles::stand_at`, kept while the dialog is open; display only). A fillet's or a
  chamfer's arrow (`vr_handles`'s `blend`) stands on its first edge out of the material
  (`vr_grab::rounding_of`), and stops a pull at the largest size the preview named as fitting: a
  handle whose limits change while it is pulled bounds the pull again (`Drag::bound`).
- Pulling an edge or a corner round: `crates/ui-egui/src/vr_grab.rs` (`rounding`: the edges a
  corner's vertex ends in the record, and the way out of the material from the faces' exact
  outward normals, `classify_points_with_normals`; `select_rounding`) and
  `crates/vr-ui/src/round.rs` (`start`: Fillet on the selection and the pull begun along the way
  the hand went, `Handles::begin_along`; `Round`: the left X turning it into a Chamfer,
  `vr_handles::Handles::switch_blend`); when the hand has pulled far enough is
  `Selecting::pull_out`'s. The tangent-chain preset is `vr_handles::Handles::follow_chain`, asked
  by the headset's frame only.
- `crates/ui-egui/src/vr_tools.rs`: the tools window, and what the tool arc offers
  (`arc_tools`), both from one filter over the ribbon's panels, so the two never disagree. The
  recovery offer's card there lists `recovery_ui::offered` and answers through
  `recovery_ui::choose`, as the desktop's window does.
- `crates/ui-egui/src/vr_options.rs`: the Options window's content: Preferences' pages
  (`prefs::host_page`) but those it leaves out (`LEFT_OUT`, with why), drawn and reset through the
  Preferences window's own page functions; what the window does after its pages drew
  (`prefs::settings_edited`) is the desktop window's too. `vr_inputs.rs` draws its Controller
  inputs view from plain rows `vr-ui`'s `inputs.rs` fills each frame (`Services::vr_controller_inputs`).
- `crates/ui-egui/src/vr_pick.rs`: the part a ray points at, from the same pick index and rules as
  the mouse (`view_pick::nearest_body`), the part a body belongs to as the Browser selects it,
  lighting it (`viewport.hover_bodies`, alongside the Browser's own hover) and selecting it, and
  what the part actions act on (`selected_parts`: also the parts of the selected faces, edges and
  corners).
- `crates/ui-egui/src/vr_point.rs`: the ray as the design view's pointer, through a camera at the
  controller looking down the ray (`view`), so the window's own picks, hover and clicks are the
  ray's: for a running tool, a dialog's picks and an open sketch (`hover`, `click`), and with
  nothing open for selecting (`hover`, `select`: the headset's filter in place of the window's,
  the held corner or edge, the press that selects alone or adds, the double press), with the
  headset's own section in place of the view's for its picks (`RayPicker::cut`); and what the
  grab sphere is on lit beside the hover and selected the same way (`touch`, `select_touched`,
  and `keep_selected` for what it pulls out; which corner, edge, face or profile that is, on the
  exact geometry, is `vr_grab::touched` and `vr_grab::profile`, and its
  second colour is `Stereo::touch`, drawn by the window's highlight). `crates/vr-ui/src/select.rs` is its frame: when the
  rays pick so, what a press does, the grip that adds (`take_grip`), the right grip on what the
  sphere is on (`sphere_grip`), the pull out of a plane that starts Extrude and hands the hand to
  the handles (`pull_out`), the signs' words (an edge's length measured on a thread of its own),
  the corners' dots and `vr.state`'s `selecting`.
- `crates/vr-ui`: whether a run starts in VR, and the frame; `sign.rs` paints a sign's name with
  an egui context of its own, in the app's fonts and the tooltip's colours; `panel.rs` draws a
  window (the belt's, and the Options window) with a context of its own and turns the ray into its
  pointer (`Pointer`: the click, the drag-to-scroll and the drag); `options.rs` places the Options
  window in the room and finds the ray on it; `window_frame.rs` the windows' controls (the bar,
  More and Close, the corners' resize handles, the More menu), where the ray is on them, and the
  window carried or resized by them; `remote.rs` the
  controllers scripted from outside in place of the real ones (`vr.hands`) and the interface's
  state as data (`vr.state`). It was the desktop app's own module; it is a crate so the
  standalone headset app runs the same VR interface.
- Small hooks in the shared crates, idle unless a host switches them on:
  `Renderer::draw_second_view` (viewport-gpu) and `stereo::Stereo` (ui-egui).

### One device for the window and the headset

An OpenXR runtime composes the pictures it allocated, so it has to create the Vulkan instance
and device (`XR_KHR_vulkan_enable2`). That is why VR is chosen at start: `vr::open` connects to
the runtime, has it create the instance and the device with the features and limits the window
would have asked for, wraps both for wgpu (`wgpu-hal`'s `from_raw` constructors) and hands them
to the window's runner as an existing device. The window, the viewport and the headset then share
one device, and the model is uploaded once.

The runner is SolidCraft's own (`crates/window-gpu`, the desktop's default since 0.53); eframe's
runs instead with `SOLIDCRAFT_WINDOW_RUNNER=eframe`, and VR works the same on both: the
headset's frame runs in the window's logic pass, and either runner gives a minimized window a
pass at most every 100 ms (the known limit below). A lost graphics device is replaced in-process
on our own runner (`device_recovery`), but not when the window draws on the device the VR
runtime made (`Vr::runtime_device`), session open or ended: the window's device setup names that
device (and a session lives on it), so no new one can be made from it. The app then closes and
starts again, as it always did on eframe's runner.

Those calls have no safe API. They are in `crates/xr/src/session/interop.rs`, one function each
with its `SAFETY` note, and so are the controllers' models (`XR_EXT_render_model`), which the
`openxr` crate does not wrap, in its child `interop/render_models.rs`, Meta's
(`XR_FB_render_model`: listed and loaded there, with entries and a cap the `openxr` crate's calls
do not have) in `interop/fb_models.rs`, the frame's layer of Meta's passthrough
(`XR_FB_passthrough`: the `openxr` crate makes the cameras' feed and its layer, but does not export
the frame's layer builder) in `interop/passthrough.rs`, and the headset's clocks
(`XR_EXT_performance_settings`); the rest of the crate denies `unsafe`.

### A frame

At the end of the window's UI: `Session::poll` (begin, end or close the session as the runtime
asks), `begin_frame` (waits for the headset's next frame, which paces the window, and says where
the eyes will be), `hands` (the controllers then), the grab, the two eyes, `end_frame`. A frame
that fails ends the session, says so on the status line, and the window draws on.

Each eye draws the scenes the window's design view already uploaded, with its own view and
projection and without the ground grid and shadow (`Renderer::draw_second_view`), into an
offscreen frame of the scene's own kind (depth, MSAA, order-independent transparency). That draw
writes the camera uniform, the culled placements and the glass order for the eye and submits at
once; the window's next `prepare` writes its own again before it draws, and its cached still
picture is not touched. A last pass puts it over the backdrop and the floor into the runtime's
sRGB picture, then the floor grid, the belt, the controllers and their rays, depth-tested
against the model, and the signs over all of it. The pictures go to the runtime as
one projection layer. With the real room shown there is no backdrop or floor: the picture is
transparent where nothing is drawn, its colours multiplied by their alpha (as the model's picture
is and everything over it blends), and the layer says its alpha counts; Meta's passthrough layer
goes under it.

### Decisions tested without a headset

- The picture format: sRGB only, BGRA before RGBA (`plan::pick_format`). A runtime reads a plain
  8-bit format as linear light, which bands.
- The eyes' size: the runtime's recommendation within the view's and the device's limits and a
  pixel budget (`plan::eye_size`), at the render resolution's scale (`plan::scaled_eye_size`);
  the eyes' pictures made again only for a setting that needs more pixels than they have.
- The display rate asked for: one the headset offers, else its own (`plan::refresh_request`).
- Dynamic resolution's steps and the frame-rate counter (`crates/vr/src/display.rs`).
- What each session state asks for (`plan::Lifecycle`): ready begins the frames, stopping ends
  them, exiting and a pending loss close the session for good.
- The view maths (`view`): each eye's view and projection of the placed model. Poses and fields
  of view a runtime reports when it has nothing to report give no picture.
- The controllers (`input`): every suggested binding is well formed and names each control once;
  what a runtime reports is kept to its range; the touch sensors are at their paths on each hand,
  the Touch Plus profile only with its extension, and each profile without its sensors is what it
  was before them.
- The model's first place, the grab, the controllers' marks and the "pull the headset off"
  gesture (`crates/vr`).
- The real room: the alpha-blended view where offered, else Meta's passthrough (`RealRoom`); its
  extension asked for where listed and dropped after the controller models when the runtime
  refuses the extras; what the runtime's news about it asks; the layer struct lent to the frame
  stream laid out as the layer header.

What cannot be tested here is composition: whether the runtime shows the pictures. That needs a
headset.

## Standalone headsets

A standalone headset (Meta Quest 3, and other Android headsets with OpenXR) runs SolidCraft on
its own, with no computer: `apps/solidcraft-headset`. It has no window, only the headset's view.
The same app runs on a computer's VR (Quest Link, SteamVR, Monado) as `solidcraft-headset-pc`,
so a change is tried there first, without packing it for the headset.

```sh
cargo run -p solidcraft-headset            # on the computer's VR (Quest Link)
cargo xtask headset run                    # pack it, install it on the Quest over USB, start it
cargo xtask headset run --profiling        # the same, optimised (release without its LTO)
cargo xtask headset log                    # its log (logcat, tag SolidCraft)
```

`cargo xtask headset` needs the Android SDK with an NDK and build-tools (Android Studio's SDK
Manager), `cargo install cargo-ndk`, `rustup target add aarch64-linux-android`, Java 11 or later
for `apksigner`, and the headset in developer mode. It packs without Gradle: the app's library
for arm64 Android, the Khronos OpenXR loader for Android (pinned and checked against its
SHA-256), `apps/solidcraft-headset/android/AndroidManifest.xml`, and the tool arc's 3D icons
(`assets/Icons-3D/sculpted/exports`: `icons.json` and its `.glb` parts, nothing else of that
folder) as the app's assets under `icons-3d/`, compressed, which the app reads through Android's
asset manager; signed with the Android debug key into `target/headset/solidcraft-headset.apk`.
`solidcraft-headset-pc` reads the same folder from the repository it was built from, or the one
`SOLIDCRAFT_ICONS_3D` names. The desktop app reads none: its VR view shows the flat icons.

On Android the xr crate opens the loader as the app's own library and gives it and the runtime
the app's Java VM and activity (`XR_KHR_loader_init_android`, `XR_KHR_android_create_instance`);
the rest of the session (the runtime's Vulkan device handed to wgpu, the pictures, the
controllers) is the computer's. The activity is Android's own NativeActivity (android-activity).
The app's only Java is one small class, `OnDeviceSpeech`
(`apps/solidcraft-headset/android/java`): Android hands a speech recogniser's events to a Java
interface, which native code cannot be, so the headset's own on-device recogniser is reached
through it. `cargo xtask headset build` compiles it with the JDK's `javac` and the build-tools'
`d8` and packs it as `classes.dex`; with no JDK it leaves it out, says so, and the app keeps its
own recogniser.

It runs SolidCraft itself (`SolveApp`) on a window that is never shown (`SolveApp::chrome_hidden`:
only the design view over the whole window and the open dialog's logic are laid out, no
application bar, ribbon, docked panels, status bar or desktop windows), and each frame the
same VR view as the computer's (`crates/vr-ui`: the belt, its windows, the ray picking, the
Browser menu and the tool arc), shared rather than copied. It opens on the sample design. Its
preferences, autosaves and crash reports are kept in the app's files folder
(`/data/user/0/io.tangencylabs.solidcraft.headset/files/solidcraft`), and Save writes into its
`designs/` folder. Android ends the app without a word, so the unsaved work it had is offered at
the next start, as a card in the tools beside the belt (above): the hidden window's own
"Recover unsaved design?" window is never seen. The frames run on a thread of their own; Android's thread answers the
activity's events and input, so a slow frame never makes Android close the app.

A standalone headset keeps its clocks low until an app asks for more: the session asks for the
CPU's and the GPU's to be kept high (`XR_EXT_performance_settings`, `SUSTAINED_HIGH`), and the log
says when the headset changes them as it warms. Every 30 seconds the log says how the frames go:
how many a second, how many came a frame or more late (against the display's rate, which follows
a change of it), and the median, 95th percentile and
longest of each part of a frame (the work, the wait for the headset, the headset's part and its
eyes, the app's logic and UI, and the window's paint). The app can be profiled from a computer
(`simpleperf`, the manifest makes it `profileable`). The window's pass took 12 to 15 ms of the
13.9 ms at 72 Hz in the unoptimised build when it drew its whole chrome; with the chrome left out
(`chrome_hidden`) and the profiling build, a frame's work is about 3.5 to 4 ms (median) on a
Quest 3, its logic and UI under 1 ms. Still to come: the start's first frames (about 0.3 s while
the pipelines are made), a keyboard in the room, and designs opened from the headset's storage.

### Driving it from a computer

The headset app opens the desktop's control channel ([control-protocol.md](control-protocol.md#vr)),
so a program or an AI assistant on a computer drives and tests the app in the headset, with
nobody wearing it: every request the desktop app answers (`engine.execute`, `engine.batch`,
`ui.inspect`, `ui.screenshot` of the window nobody sees, …), run between the headset's frames
with the desktop's limits, and the headset's own:

- `vr.state`: whether the headset shows the app, where the model is, each hand's input and what
  it holds and points at, the belt (`belt.place`: `top` or
  `bottom`, and `belt.middle`, its box's middle in the room) and its window, the windows'
  controls (`belt.window_frame` for the Browser's window, `belt.options.frame` for Options: where
  the window stands (`place`: `stands` `belt` or `room`, its middle and size in metres, and its
  right and up in the room), its size in points (`size` now, `drawn` as its picture was last
  drawn, `default`, `min`, `max`), the metres a point, the control each hand's ray is on (`on`:
  `bar`, `more`, `close`, `corner_top_left` and the other corners, `menu_in_front`,
  `menu_reset_size`, or null), what is `held` (hand, control, by Grab or not) and whether the More
  `menu` is open), the Browser menu at the left hand (`browser_menu`: "The Browser
  menu", above), what Confirm and Back would do now (`confirm_back`: `confirm`
  is `dialog` while one with an OK is open, else null, its press being the tool arc's; `back` is
  `dialog`, `tool`, or null when it would do nothing; `waiting`, the hand whose OK the dialog
  has not answered yet; `last`, `applied` or `refused`),
  the tool arc (`tool_arc`: the hand, whether it is open, what the hand is on (`microphone` on
  that), whether the microphone it opened on shows alone (`mic_alone`: null without one) and listens
  (`listening`), the kind of work standing beside the item (`kind`), its tab, its
  context (`corners`, `edges`, `faces`, `profiles`, `parts`, `mixed`, or null for the tab's arc), whether its
  row was arranged in the headset (`custom`), the tool it opens on, its row with each tool's
  columns, the name shown at the controller (`label`: null while it is closed), and while it is
  arranged (`arranging`) the tool carried, whether anything changed and how many tools the "+"s
  offer; whether the 3D icons are read and on the GPU (`icons_3d`), and
  for each tool of its items whether it shows a 3D icon (`models`: the command's id to `true`, or
  `false` for its flat icon)), the blur round it (`arc_blur`: `on` as set, `strength` 0 to 1 as it
  shows now, 0 while the model is clear of the arc, and `bands`, each eye's band's box last frame, 0 to 1 across and down its picture, null where none was drawn), the grab sphere (`grab_sphere`: its radius and the one it eases to, where it is,
  the bodies it touches (`touching`) and what of the design it is on (`on`: `edge`, `corner`,
  `face` or `profile`, or null)), selecting with nothing
  open (`selecting`: the `filter`; `picking`, whether the rays pick corners, edges and faces now;
  `over`, what the design's pointer is over: its `hand`, its `kind` (`corner`, `edge`, `face`,
  `profile`, `plane`, `axis`, `point`), the `body` it belongs to, the sign's words (`label`) and
  where the ray stops (`at`), or null on nothing; `sphere`, the same for what the grab sphere is
  on; `sphere_press`, what the right grip pressed on with the sphere while it is held (its
  `kind`, and `pulls`: whether pulling it out of its plane would start Extrude, or pulling an
  edge or a corner round Fillet), or null;
  `adding`, whether each hand's Select adds now (the other hand's grip is held); `last`,
  what the last Select or sphere grip with nothing open did: `selected` (alone), `added`,
  `removed`, `whole` (a double press), `cleared`, `nothing` (on something the filter leaves out,
  or on nothing while adding), `part` with parts asked for, `pulled` (a pull out started
  Extrude) or `rounded` (an edge or a corner pulled round started Fillet); and `selection`, what
  the design's selection
  holds: its `count`, how many `corners`, `edges`, `faces`, `profiles`, `parts` and `other`, and
  its first 32 `items` as the design holds them), the running tool's
  handles on the model (`handles`: "Handles on the model", above), drawing a sketch with the
  right trigger (`sketch_draw`: "Drawing a sketch", above), the section, the
  real room (`passthrough`: how it is shown, `none` where it cannot be, whether it is wanted and
  shown) and the gesture that turns it on and off (`pull_off`: its button and its area as set,
  each hand's gesture idle, armed or spent and its distance from the middle of its area, and
  whether the little headset shows), each hand's controller fit (`hands.*.controller_fit`: metres
  along the grip's right, up and back, degrees, the scale), the controllers' models, the display (`display`: the rate it
  runs at and the ones it offers, the frame budget, each eye's pixels, the scale, the render
  setting's mode and the counter's words), and how the frames go (the numbers the log gives
  every 30 seconds, with the budget a frame is late against).
- `vr.hands`: scripted controllers in place of the real ones, for some frames, some seconds or
  until cleared: poses relative to the head (or in the room) that face a way, a point or the
  model, the trigger, the grip, the stick and the buttons. They go into what the VR interface
  reads each frame (`crates/vr-ui/src/remote.rs`), so a script grabs, points, selects, opens
  the menu and the tool arc, confirms a dialog (the right `a`) and goes back (the right `b`) as
  a hand does.

```sh
cargo xtask headset run            # the app on the headset (or start it there)
cargo xtask headset control        # open its channel, forward it over USB, print how to reach it
cargo xtask headset control --off  # it no longer opens by itself
```

`control` writes the port to `control/listen.port` in the app's external files folder (the
app's stand-in for the desktop's `--control PORT`, which it looks for once a second while no
channel is open and reads at each start), starts the app if it is not running, waits for its
discovery file, forwards the port (`adb forward tcp:P tcp:P`, or another free port here), checks
that the app answers with its token, and prints, and writes to `target/headset/control.json`, the
`solidcraft-cli mcp --connect 127.0.0.1:P --token T` line and a first request. The token is shown
nowhere else. As on the desktop, Preferences › AI › Agents through MCP › "Let AI agents connect"
opens the channel too (off by default).

The channel listens on the headset's own loopback only (the manifest asks for Android's
`INTERNET` permission, without which an app opens no socket at all; nothing listens off the
headset). Other apps on the headset can reach that port but not the token: it is in the app's
external files folder (`/sdcard/Android/data/io.tangencylabs.solidcraft.headset/files/control/`),
which since Android 11 only the app itself and `adb shell` can read. Whoever has the headset's
USB debugging can drive the app, as they can install another one. On Android the token file's
modes are left alone (the app's folders are its own whatever the modes say, and modes set there
would shut out the storage service `adb shell` reads through).

A headset that nobody wears stops showing the app after a while, and the app's frames wait
(`vr.state` says `waiting`; requests are still answered, about ten a second). To try the VR
interface without wearing it, keep it awake: `adb shell am broadcast -a
com.oculus.vrpowermanager.prox_close` (and `…automation_disable` to undo it). Until the headset
has been worn, scripted poses relative to the head take a head standing at the room's origin,
1.6 m up, looking down −Z.

On a computer, `solidcraft-headset-pc --control PORT` (or `SOLIDCRAFT_CONTROL_PORT`) opens it for
the run, as the desktop app's flag does; its token file is in the headset app's own folder (the
desktop's data folder's `headset/control`, so the two never take each other's files), which the
log names: `solidcraft-cli mcp --connect 127.0.0.1:PORT --token T`, or set
`SOLIDCRAFT_CONTROL_DIR` to that folder.

`vr.eye_picture`, a picture of what an eye sees, is refused for now: the runtime's pictures are
made for drawing into only (`COLOR_ATTACHMENT | SAMPLED`, wrapped for wgpu as render targets).
Reading one back takes asking the runtime for transfer use (`XR_SWAPCHAIN_USAGE_TRANSFER_SRC_BIT`,
with a fallback where it refuses), wrapping the pictures as copy sources, and a copy at the end
of the left eye's drawing, put back into the layout the runtime expects; each needs trying on a
headset. Meanwhile `ui.screenshot` gives the window's design view and `vr.state` where the model,
the head and the hands are.

## Next

Viewing first, then assemblies, each step tried in the headset on its own:

- Modeling in the headset, one step at a time: the tools in a window, the ray picking faces,
  edges, points and planes for them, and drawing a sketch with the ray on its plane (done, above);
  then shapes dragged out with Select held, the typed values of a tool's next shape in the window,
  a sketch's dimensions and the Select Other list in the headset, and tools brought out of the
  window into the room (the tool arc swept by the hand, done, above; a value changed by holding
  the trigger on it and moving the hand).

- See-through for the rest instead of hiding; the explode as a motion instead of a jump.
- Assemblies: grab a part and it moves as its joints allow, with a buzz at limits and contact;
  play and scrub motion studies; make joints by picking on two parts.
- Comfort: a steady frame rate (the render resolution, its dynamic steps and the display's refresh
  rate are settings now, above; still to come: the GPU's own time, which the dynamic steps see only
  through late frames).

Modeling in the headset drives the same commands and dialogs as the desktop, never a second copy
of a tool; direct modeling (#15584), being built for the desktop, would be driven the same way
once it lands.

## Hardware seen so far

| Headset | Runtime | Vulkan | Eye | Notes |
|---|---|---|---|---|
| Meta Quest 3S | Oculus 1.208.0 | `XR_KHR_vulkan_enable2` | 1824 × 1872 | from the `xr-info` probe (#7275) |
| Meta Quest 3 (standalone) | Oculus 210.137.0 (Horizon OS) | `XR_KHR_vulkan_enable2` | 1680 × 1760 | the headset app running SolidCraft, 72 frames a second |
| Steam Frame (streaming) | SteamVR/OpenXR 2.18.4 | `XR_KHR_vulkan_enable2` | 2644 × 2644 | from the `xr-info` probe (#13469); the viewer tried on it |
| Simulated headset, two WMR controllers (Linux) | Monado 25.1.0 | `XR_KHR_vulkan_enable2` | 896 × 1007 | the viewer tried on it in #18712 (Arch, Wayland, NVIDIA) |

Oculus and SteamVR do not offer `XR_KHR_vulkan_swapchain_format_list`, Monado does; formats are
enumerated and picked either way.
