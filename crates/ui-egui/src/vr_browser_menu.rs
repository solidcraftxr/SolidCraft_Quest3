//! The Browser as the headset's menu at the left hand shows it (docs/vr.md, "The Browser menu"):
//! the design's groups (Origin, Bodies, Sketches…), a group's items, and an item's actions.
//!
//! Nothing here is the menu's own: the groups and their items are the rows the window's Browser
//! draws (`browser`, in its order), an item's eye is that row's eye, selecting it is a click on
//! that row, and its actions are entries of that row's own menu (`context_menu::items`), run as a
//! click on them runs them (`context_menu::run_item`). Of that menu only what works with a
//! controller alone is offered ([`OFFERED`]): nothing that asks for a name, a file or a colour.

use serde_json::json;
use solidcraft_engine::Sel;
use solidcraft_engine::doc::FeatureKind;

use crate::SolveApp;
use crate::browser::VrRow;
use crate::context_menu::{self, Target};
use crate::ui_kit::Item;

/// A group of the design's Browser: one of the rows directly under the design.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Origin,
    Bodies,
    Sketches,
    Construction,
    /// The design's features in history order (with the history in the Browser, its sketches too).
    Features,
    Joints,
    /// The design's top-level placements, which the Browser lists under the design itself.
    Components,
    /// The Section Analysis's planes (the Browser's Analysis folder).
    Analysis,
}

impl Kind {
    /// Every group, in the Browser's order.
    pub const ALL: [Kind; 8] =
        [Kind::Origin, Kind::Bodies, Kind::Sketches, Kind::Construction, Kind::Features, Kind::Joints, Kind::Components, Kind::Analysis];

    /// Its name in `vr.state`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Origin => "origin",
            Kind::Bodies => "bodies",
            Kind::Sketches => "sketches",
            Kind::Construction => "construction",
            Kind::Features => "features",
            Kind::Joints => "joints",
            Kind::Components => "components",
            Kind::Analysis => "analysis",
        }
    }

    /// Its icon: the icon of what it holds (the Browser draws every folder with the same one).
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Origin => "origin",
            Kind::Bodies => "body",
            Kind::Sketches => "sketch",
            Kind::Construction => "construction",
            Kind::Features => "feature_group",
            Kind::Joints => "joint",
            Kind::Components => "component",
            Kind::Analysis => "section",
        }
    }

    /// Its name as the Browser's row says it, in the user's language.
    fn label(self, app: &SolveApp) -> String {
        use solidcraft_ui_text::{tr, tr_label};
        match self {
            Kind::Origin => tr_label("Origin"),
            Kind::Bodies => tr_label("Bodies"),
            Kind::Sketches => tr_label("Sketches"),
            Kind::Construction => tr_label("Construction"),
            Kind::Features if app.preferences.history_in_browser => tr("ui.history_title"),
            Kind::Features => tr_label("Features"),
            Kind::Joints => tr_label("Joints"),
            Kind::Components => tr_label("Components"),
            Kind::Analysis => tr_label("Analysis"),
        }
        .to_string()
    }
}

/// One group to show: what it is, its name and icon, and how many items it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub kind: Kind,
    pub label: String,
    pub icon: &'static str,
    pub count: usize,
}

/// The design's groups that hold something, in the Browser's order. A group with nothing in it is
/// left out, as the Browser draws no folder for it.
pub fn groups(app: &mut SolveApp) -> Vec<Group> {
    Kind::ALL
        .into_iter()
        .filter_map(|kind| {
            let count = match kind {
                Kind::Joints => app.session.doc.assembly.joints.len(),
                Kind::Features => features(app).count(),
                _ => entries(app, kind).len(),
            };
            (count > 0).then(|| Group { kind, label: kind.label(app), icon: kind.icon(), count })
        })
        .collect()
}

/// One item of a group: a row of the Browser.
pub struct Entry {
    /// Its row's key in the Browser's tree (`b:<body>`, `s:<id>`, `origin:XY`, `f:<id>`,
    /// `joint:<id>`, `o:<id>`): the same item keeps it while the design changes around it.
    pub key: String,
    /// Its name as the row shows it.
    pub label: String,
    pub icon: &'static str,
    /// Drawn faint whatever its eye says: a feature suppressed or past the history marker, a joint
    /// suppressed.
    pub dim: bool,
    /// A feature past the history marker (rolled back).
    pub rolled: bool,
    what: What,
}

/// The key of the rollback bar's row ([`Entry::rollback_bar`]): no Browser row has it.
pub const ROLLBACK_KEY: &str = "\u{1}rollback";

impl Entry {
    /// The rollback bar as a row of the Features list: the history marker, which the hand can be
    /// on and drag between the rows. It has no eye, no buttons, and selects nothing.
    pub fn rollback_bar(label: String) -> Entry {
        Entry { key: ROLLBACK_KEY.to_string(), label, icon: "rollback", dim: false, rolled: false, what: What::Bar }
    }

    /// Whether it is the rollback bar.
    pub fn is_bar(&self) -> bool {
        matches!(self.what, What::Bar)
    }
}

/// Where the history marker stands among `entries` (the Features list, the rollback bar left
/// out): how many of its features are before it, all of them while nothing is rolled back.
pub fn rollback_gap(app: &SolveApp, entries: &[Entry]) -> usize {
    let doc = &app.session.doc;
    let Some(marker) = doc.marker else { return entries.iter().filter(|e| !e.is_bar()).count() };
    entries
        .iter()
        .filter(|e| match e.what {
            What::Feature { id, .. } => doc.feature_index(id).is_some_and(|i| i < marker),
            _ => false,
        })
        .count()
}

/// The history marker rolled to where the rollback bar stands among `entries` (the Features
/// list with the bar at `bar`): right after the feature above it (as Roll Back Here on it), before
/// the first one where it is at the top, to the end where it is at the bottom. One command
/// (`timeline.roll_to`), one undo step. What to say at the controller.
pub fn roll_back_at(app: &mut SolveApp, entries: &[Entry], bar: usize) -> Done {
    // Not over a feature's OK still computing.
    if app.applying.is_some() {
        return Done::Refused(solidcraft_ui_text::tr("vr.wait_computing").to_string());
    }
    let id = |e: &Entry| match e.what {
        What::Feature { id, .. } => Some(id),
        _ => None,
    };
    let above = entries.iter().take(bar).filter_map(id).last();
    let below = entries.iter().skip(bar + 1).filter_map(id).next();
    let params = match (above, below) {
        (_, None) => json!({ "position": "end" }),
        (Some(id), Some(_)) => json!({ "feature": id }),
        (None, Some(first)) => match app.session.doc.feature_index(first) {
            Some(i) => json!({ "position": i }),
            None => return Done::Refused(solidcraft_ui_text::tr("cmd.timeline_roll_to").to_string()),
        },
    };
    // As the desktop's marker rolls (`run_heavy`): off the frame thread when it takes a while,
    // behind what still computes, a later roll replacing one still waiting.
    match app.run_heavy("timeline.roll_to", params) {
        Ok(_) => Done::Did(solidcraft_ui_text::tr("cmd.timeline_roll_to").to_string()),
        Err(why) => Done::Refused(why),
    }
}

/// What an item is, with what its eye, its click and its menu need.
enum What {
    /// A row of the Bodies, Sketches or Construction folder.
    Row(Box<VrRow>),
    Origin {
        name: &'static str,
        sel: Sel,
        target: Target,
    },
    /// A row of the Features folder (the History's): a feature, with the bodies it made, or a
    /// sketch.
    Feature {
        id: u64,
        sketch: bool,
        bodies: Vec<String>,
    },
    Joint {
        id: u64,
    },
    Placement {
        path: Vec<u64>,
    },
    /// A plane of the Section Analysis (a row of the Analysis folder).
    Section {
        id: u64,
    },
    /// The Features list's rollback bar ([`Entry::rollback_bar`]).
    Bar,
}

/// The design's own features the Features folder lists, each with its place in the history: every
/// feature but the sketches, and none past the marker while one is edited
/// (`browser::features::rows`); with the history in the Browser, every one, the sketches too.
fn features(app: &SolveApp) -> impl Iterator<Item = (usize, &solidcraft_engine::doc::Feature)> {
    let doc = &app.session.doc;
    let history = app.preferences.history_in_browser;
    let all = doc.features.len();
    let shown = if !history && app.dialog.as_ref().is_some_and(|d| d.editing.is_some()) { doc.marker.unwrap_or(all) } else { all };
    doc.features.iter().enumerate().take(shown).filter(move |(_, f)| f.component == 0 && (history || !matches!(f.kind, FeatureKind::Sketch { .. })))
}

/// The items of group `kind`, in the Browser's order.
pub fn entries(app: &mut SolveApp, kind: Kind) -> Vec<Entry> {
    let folder = |app: &mut SolveApp, folder: &'static str| -> Vec<Entry> {
        crate::browser::vr_rows(app, folder)
            .into_iter()
            .map(|row| Entry {
                key: row.row_key().to_string(),
                label: row.label().to_string(),
                icon: row.icon(),
                dim: false,
                rolled: false,
                what: What::Row(Box::new(row)),
            })
            .collect()
    };
    match kind {
        Kind::Origin => crate::browser::vr_origin_rows(app)
            .into_iter()
            .map(|row| Entry {
                key: format!("origin:{}", row.name),
                label: row.label,
                icon: row.icon,
                dim: false,
                rolled: false,
                what: What::Origin { name: row.name, sel: row.sel, target: row.target },
            })
            .collect(),
        Kind::Bodies => folder(app, "bodies"),
        Kind::Sketches => folder(app, "sketches"),
        Kind::Construction => folder(app, "construction"),
        Kind::Features => {
            let marker = app.session.doc.marker;
            let listed: Vec<(u64, String, &'static str, bool, bool, bool)> = features(app)
                .map(|(index, f)| {
                    let sketch = matches!(f.kind, FeatureKind::Sketch { .. });
                    let rolled = marker.is_some_and(|m| index >= m);
                    (f.id, f.name.clone(), crate::timeline::icon_of(&f.kind), sketch, f.suppressed || rolled, rolled)
                })
                .collect();
            listed
                .into_iter()
                .map(|(id, label, icon, sketch, dim, rolled)| {
                    let bodies = if sketch { Vec::new() } else { crate::browser::vr_feature_bodies(app, id) };
                    Entry { key: format!("f:{id}"), label, icon, dim, rolled, what: What::Feature { id, sketch, bodies } }
                })
                .collect()
        }
        Kind::Joints => app
            .session
            .doc
            .assembly
            .joints
            .iter()
            .map(|j| Entry {
                key: format!("joint:{}", j.id),
                label: j.name.clone(),
                icon: "joint",
                dim: j.suppressed,
                rolled: false,
                what: What::Joint { id: j.id },
            })
            .collect(),
        Kind::Components => crate::browser::vr_placements(app)
            .into_iter()
            .map(|(path, label)| {
                let key = format!("o:{}", path.iter().map(u64::to_string).collect::<Vec<_>>().join("/"));
                Entry { key, label, icon: "component", dim: false, rolled: false, what: What::Placement { path } }
            })
            .collect(),
        Kind::Analysis => {
            let mut planes: Vec<u64> = app.session.section.iter().chain(&app.session.section_hidden).map(|c| c.id).collect();
            planes.sort_unstable();
            planes
                .into_iter()
                .map(|id| Entry {
                    key: format!("section_plane:{id}"),
                    label: solidcraft_ui_text::tr_label(&crate::browser::section_row_label(id)).to_string(),
                    icon: "section",
                    dim: false,
                    rolled: false,
                    what: What::Section { id },
                })
                .collect()
        }
    }
}

/// How an item stands now: its eye (`None` where its row has none: a feature that made no body)
/// and whether it is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub visible: Option<bool>,
    pub selected: bool,
}

/// `entry` as it is now ([`State`]): asked each frame for the rows shown, so an eye pressed
/// anywhere (here, on the desktop, an undo) shows at once.
pub fn state(app: &SolveApp, entry: &Entry) -> State {
    let s = &app.session;
    match &entry.what {
        What::Row(row) => State { visible: Some(row.visible(app)), selected: row.selected(app) },
        What::Origin { name, sel, .. } => {
            State { visible: Some(!s.visibility.hidden_origin.iter().any(|h| h.as_str() == *name)), selected: s.selection.contains(sel) }
        }
        What::Feature { id, sketch, bodies } => State {
            visible: if *sketch {
                Some(crate::browser::sketch_visible(app, *id))
            } else {
                (!bodies.is_empty()).then(|| bodies.iter().any(|b| !s.visibility.hidden_bodies.contains(b)))
            },
            selected: s.selection.contains(&Sel::Feature { id: *id }),
        },
        What::Joint { id } => State { visible: Some(s.joint_visible(*id)), selected: app.tree.picked_joints.contains(id) },
        What::Placement { path } => State {
            visible: Some(!s.occurrence_hidden(path)),
            selected: s.selection.iter().any(|x| matches!(x, Sel::Occurrence { path: p } if p == path)),
        },
        What::Section { id } => {
            let cutting = s.section.iter().any(|c| c.id == *id);
            State { visible: Some(crate::browser::section_plane_shown(app, *id, cutting)), selected: false }
        }
        What::Bar => State { visible: None, selected: false },
    }
}

/// `entry`'s eye pressed: shown (`on`) or hidden as its row's eye in the Browser shows and hides
/// it, one undo step.
fn set_visible(app: &mut SolveApp, entry: &Entry, on: bool) -> Result<(), String> {
    let params = match &entry.what {
        What::Row(row) => {
            row.set_visible(app, on);
            return Ok(());
        }
        What::Origin { name, .. } => json!({ "items": [name], "visible": on }),
        What::Feature { id, sketch: true, .. } => {
            crate::browser::set_sketch_visible(app, *id, on);
            return Ok(());
        }
        What::Feature { id, .. } => json!({ "features": [id], "visible": on }),
        What::Joint { id } => json!({ "joints": [id], "visible": on }),
        // With the selection, where the placement is in it, as the row's eye.
        What::Placement { path } => json!({ "paths": crate::browser::selected_occurrence_paths(app, path), "visible": on }),
        What::Section { id } => {
            crate::browser::set_section_shown(app, *id, on);
            return Ok(());
        }
        What::Bar => return Ok(()),
    };
    app.run("browser.visibility", params).map(|_| ())
}

/// What `entry`'s menu in the Browser is about.
fn target(entry: &Entry) -> Option<Target> {
    match &entry.what {
        What::Row(row) => row.target().cloned(),
        What::Origin { target, .. } => Some(target.clone()),
        What::Feature { id, sketch: true, .. } => Some(Target::Sketch { id: *id }),
        What::Feature { id, .. } => Some(Target::Feature { id: *id }),
        What::Joint { id } => Some(Target::Joint { id: *id }),
        What::Placement { path } => Some(Target::Occurrence { path: path.clone() }),
        What::Section { id } => Some(Target::Section { plane: *id }),
        What::Bar => None,
    }
}

/// An entry of the Browser's menus the headset offers.
struct Offer {
    /// The menu entry's id (`context_menu::items`).
    id: &'static str,
    /// The icon its row in the headset shows.
    icon: &'static str,
    /// Doing it closes the menu: it opens something else to work in (a sketch, a feature's or a
    /// joint's dialog). The rest leave it open, Delete too, so several can be done in a row.
    closes: bool,
}

/// The entries of the Browser's own menus the headset's menu offers after an item's eye, in the
/// order it shows them: what a controller alone can do. Left out: what asks for a name (Rename),
/// a file (Export, Save As Mesh, Replace Sketch), a colour or a material; the clipboard; what
/// only moves the desktop's view or its panels (Zoom to Selection, Look At, Find in Timeline); and
/// the tools, which the tool arc starts (Extrude, Move/Copy). Show/Hide is the eye.
const OFFERED: &[Offer] = &[
    Offer { id: "ui.editFeature", icon: "edit", closes: true },
    Offer { id: "ui.editSketch", icon: "sketch", closes: true },
    Offer { id: "ui.editJoint", icon: "edit", closes: true },
    // A section plane's Edit takes it in hand to be placed again (`vr_section`).
    Offer { id: "ui.editSection", icon: "section", closes: true },
    Offer { id: "sketch.create", icon: "sketch", closes: true },
    Offer { id: "ui.activate", icon: "component", closes: false },
    Offer { id: "ui.isolate", icon: "isolate", closes: false },
    Offer { id: "ui.isolateOccurrence", icon: "isolate", closes: false },
    Offer { id: "timeline.suppress", icon: "suppress", closes: false },
    Offer { id: "joint.edit", icon: "suppress", closes: false },
    Offer { id: "timeline.roll_to", icon: "rollback", closes: false },
    Offer { id: DELETE, icon: "delete", closes: false },
    Offer { id: "ui.removeSectionPlane", icon: "delete", closes: false },
];

/// The menus' Delete entry.
const DELETE: &str = "ui.delete";

/// What an action is.
#[derive(Clone, Debug)]
enum Act {
    /// The item's eye: show it (`true`) or hide it.
    Eye(bool),
    /// An entry of its row's menu.
    Menu(Box<Item>),
}

/// One action of an item.
#[derive(Clone, Debug)]
pub struct Action {
    /// Its words, in the user's language.
    pub label: String,
    pub icon: &'static str,
    /// Doing it closes the menu.
    pub closes: bool,
    act: Act,
}

impl Action {
    /// Its id in `vr.state`: `eye`, or its menu entry's.
    pub fn id(&self) -> &str {
        match &self.act {
            Act::Eye(_) => "eye",
            Act::Menu(item) => &item.id,
        }
    }

    /// Whether it is the item's eye, and then whether the item is shown now.
    pub fn eye(&self) -> Option<bool> {
        match self.act {
            Act::Eye(show) => Some(!show),
            Act::Menu(_) => None,
        }
    }
}

/// `entry`'s actions: its eye first where it has one (open while it is shown, struck through
/// while it is hidden), then the entries of its row's menu the headset offers ([`OFFERED`]) that
/// can be done now, each with the words the menu gives it now.
pub fn actions(app: &SolveApp, entry: &Entry) -> Vec<Action> {
    let mut out = Vec::new();
    if let Some(visible) = state(app, entry).visible {
        out.push(Action {
            label: solidcraft_ui_text::tr_label("Show/Hide").to_string(),
            icon: if visible { "eye" } else { "eye_off" },
            closes: false,
            act: Act::Eye(!visible),
        });
    }
    let Some(target) = target(entry) else { return out };
    // The menu's entries, those in its flyouts too.
    fn flat(items: Vec<Item>, out: &mut Vec<Item>) {
        for mut item in items {
            let inside = std::mem::take(&mut item.children);
            out.push(item);
            flat(inside, out);
        }
    }
    let mut menu = Vec::new();
    flat(context_menu::items(app, &target), &mut menu);
    for offer in OFFERED {
        // A command of the menu runs with the parameters the menu gave it; one without any would
        // only start its tool, which is the tool arc's. One the menu greys (a sketch already open,
        // a feature with no profile sketch) is left out: the rows are what X can do.
        let Some(item) = menu.iter().find(|item| item.id == offer.id && item.params.is_some() && item.enabled) else { continue };
        out.push(Action {
            label: solidcraft_ui_text::tr_label(&item.label).to_string(),
            icon: offer.icon,
            closes: offer.closes,
            act: Act::Menu(Box::new(item.clone())),
        });
    }
    out
}

/// A column of a group's table of buttons ([`columns`]): what the buttons in it do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    /// The id the buttons in it have ([`Action::id`]): `eye`, or a menu entry's.
    pub id: &'static str,
    /// The icon of its place on a row that has no such button.
    pub icon: &'static str,
}

/// The columns of the table of buttons the rows of `entries` (one group's items) show, in their
/// order: the eye first where any of them has one, then each entry of the Browser's menus the
/// headset offers ([`OFFERED`], in that order) that any of them can do now. A row shows every
/// column: its own button where it has that one ([`actions`]), an empty place where it has not,
/// so the buttons stand in the same columns down the list.
pub fn columns(app: &SolveApp, entries: &[Entry]) -> Vec<Column> {
    let mut eye = false;
    let mut offered = vec![false; OFFERED.len()];
    for entry in entries {
        for action in actions(app, entry) {
            match &action.act {
                Act::Eye(_) => eye = true,
                Act::Menu(item) => {
                    if let Some(has) = OFFERED.iter().position(|offer| offer.id == item.id).and_then(|k| offered.get_mut(k)) {
                        *has = true;
                    }
                }
            }
        }
    }
    let eye = eye.then_some(Column { id: "eye", icon: "eye" });
    eye.into_iter().chain(OFFERED.iter().zip(offered).filter(|(_, has)| *has).map(|(offer, _)| Column { id: offer.id, icon: offer.icon })).collect()
}

/// How an action went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    /// Done: what to say at the controller.
    Did(String),
    /// Not done: why.
    Refused(String),
    /// A Delete whose check runs, or that asks first ([`deleting`]).
    Asked,
}

/// Do `action` of `entry`, as its row in the Browser does it: its eye, or the entry of its menu
/// run as a click on it runs it (`context_menu::run_item`). A Delete that takes other features
/// with it, or makes some fail, asks first, in the headset ([`deleting`], [`answer_delete`]).
pub fn run(app: &mut SolveApp, entry: &Entry, action: &Action) -> Done {
    use solidcraft_ui_text::tr;
    match &action.act {
        Act::Eye(show) => match set_visible(app, entry, *show) {
            Ok(()) => Done::Did(tr(if *show { "vr.did_show" } else { "vr.did_hide" }).to_string()),
            Err(why) => Done::Refused(why),
        },
        Act::Menu(item) => {
            let before = app.status.clone();
            context_menu::run_item(app, item, egui::Pos2::ZERO);
            // What it refused it said on the status line.
            if let Some((why, _, true)) = app.status.clone().filter(|now| before.as_ref() != Some(now)) {
                return Done::Refused(why);
            }
            if item.id == DELETE && deleting(app) != Deleting::No {
                return Done::Asked;
            }
            Done::Did(if item.id == DELETE { tr("vr.sketch_deleted").to_string() } else { action.label.clone() })
        }
    }
}

/// How a Delete asked for from the menu stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deleting {
    /// Nothing waits: it was done, or refused, or none was asked for.
    No,
    /// What it takes with it is being worked out.
    Checking,
    /// It takes other features with it, makes some fail, or is shared: the question to answer
    /// ([`answer_delete`]).
    Asks(String),
}

/// The most names the Delete question lists before "…".
const QUESTION_NAMES: usize = 4;

/// How the Delete asked for last stands ([`Deleting`]). The question is the desktop's own
/// (`delete::show`), said in a line: on the standalone headset nobody sees the desktop's card.
pub fn deleting(app: &SolveApp) -> Deleting {
    let Some(pending) = &app.menu.confirm else {
        return if app.delete_check.is_some() { Deleting::Checking } else { Deleting::No };
    };
    let names = |key: &str| -> Option<String> {
        let all: Vec<&str> = pending.report[key].as_array()?.iter().filter_map(|x| x.as_str()).collect();
        let mut listed = all.iter().take(QUESTION_NAMES).copied().collect::<Vec<_>>().join(", ");
        if all.len() > QUESTION_NAMES {
            listed.push('…');
        }
        (!all.is_empty()).then_some(listed)
    };
    let said: Vec<String> = [("deleted", "vr.browser_menu_delete_takes"), ("would_fail", "vr.browser_menu_delete_fails")]
        .into_iter()
        .filter_map(|(key, words)| names(key).map(|names| solidcraft_ui_text::format(words, &[("names", &names)])))
        .collect();
    let what = if said.is_empty() { solidcraft_ui_text::tr_label("Delete").to_string() } else { said.join(" · ") };
    Deleting::Asks(solidcraft_ui_text::format("vr.browser_menu_delete_ask", &[("what", &what)]))
}

/// Answer the Delete question ([`Deleting::Asks`]): delete, or keep everything. Whether one was
/// waiting.
pub fn answer_delete(app: &mut SolveApp, delete: bool) -> bool {
    crate::delete::confirm(app, delete)
}

/// `entry` accepted in the list itself: selected in the design as a plain click on its row in
/// the Browser selects it (a pick, where an open dialog takes it). What to say at the controller.
pub fn select(app: &mut SolveApp, entry: &Entry) -> String {
    match &entry.what {
        What::Row(row) => row.click(app),
        What::Origin { sel, .. } => crate::browser::vr_click_origin(app, sel.clone()),
        What::Feature { id, .. } => crate::browser::vr_click_feature(app, *id),
        What::Joint { id } => crate::dialogs_assembly::pick_joint(app, *id, false),
        What::Placement { path } => crate::browser::vr_click_placement(app, path),
        What::Section { .. } | What::Bar => {}
    }
    solidcraft_ui_text::format("vr.browser_menu_selected", &[("name", &entry.label)])
}

/// The feature that made the face `hit` is on, the one Edit Feature opens for it (as the
/// Browser's menu on that face does): none for a face of an imported body, or for what is not a
/// face.
pub fn face_feature(app: &SolveApp, hit: &crate::viewport::Hit) -> Option<u64> {
    let crate::viewport::Hit::Face { body, index, .. } = hit else { return None };
    let state = crate::open_meshing::session_world(&app.session);
    context_menu::face_feature(app, state.body(body)?, *index)
}

/// Feature `id` opened for editing (its dialog, not its sketch), as the Browser menu's Edit does
/// it (`SolveApp::edit_feature`). Its name, to say at the controller; `None` for no such feature.
pub fn edit_feature(app: &mut SolveApp, id: u64) -> Option<String> {
    let name = app.session.doc.feature(id)?.name.clone();
    app.edit_feature(id);
    Some(name)
}

/// What the menu lit in the design for the item the hand is on, kept between frames.
#[derive(Debug, Default)]
pub struct Lit {
    /// The item it is for.
    key: Option<String>,
    bodies: Vec<String>,
    feature: Option<u64>,
    plane: Option<String>,
    joint: Option<u64>,
}

/// Light `entry` in the design as its row under the pointer lights it in the Browser (its bodies,
/// its feature or sketch, its plane, its joint), in place of what `lit` holds; `None` puts out
/// what the menu lit. Other hovers are left as they are.
pub fn light(app: &mut SolveApp, lit: &mut Lit, entry: Option<&Entry>) {
    let key = entry.map(|e| e.key.as_str());
    if lit.key.as_deref() != key {
        let mut now = Lit { key: key.map(str::to_string), ..Lit::default() };
        let mut bodies = Vec::new();
        match entry.map(|e| &e.what) {
            Some(What::Row(row)) => {
                bodies = row.bodies().to_vec();
                match row.sel() {
                    Some(Sel::Feature { id }) => now.feature = Some(*id),
                    Some(Sel::Plane { name, .. }) => now.plane = Some(name.clone()),
                    _ => {}
                }
            }
            Some(What::Origin { sel: Sel::Plane { name, .. }, .. }) => now.plane = Some(name.clone()),
            Some(What::Feature { id, .. }) => now.feature = Some(*id),
            Some(What::Joint { id }) => now.joint = Some(*id),
            Some(What::Placement { path }) => bodies = app.session.occurrence_bodies(path, true).unwrap_or_default(),
            Some(What::Origin { .. } | What::Section { .. } | What::Bar) | None => {}
        }
        // What the menu lit before goes out, where it is still the menu's.
        let view = &mut app.viewport;
        if lit.feature.is_some() && view.hover_feature == lit.feature {
            view.hover_feature = None;
        }
        if lit.plane.is_some() && view.hover_plane == lit.plane {
            view.hover_plane = None;
        }
        if lit.joint.is_some() && view.hover_joint == lit.joint {
            view.hover_joint = None;
        }
        crate::vr_pick::light(app, &mut lit.bodies, bodies);
        now.bodies = std::mem::take(&mut lit.bodies);
        *lit = now;
    }
    // Lit again each frame: the window's own panels put out a feature or a plane they did not
    // light themselves.
    let view = &mut app.viewport;
    if lit.feature.is_some() {
        view.hover_feature = lit.feature;
    }
    if lit.plane.is_some() {
        view.hover_plane.clone_from(&lit.plane);
    }
    if lit.joint.is_some() {
        view.hover_joint = lit.joint;
    }
}
