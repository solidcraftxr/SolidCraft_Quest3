//! The Section Analysis in the headset (docs/vr.md, "The section"): a plane held in front of the
//! controller that cuts the model as the hand moves, placed with a click.
//!
//! Nothing here is a second section. The plane placed is a plane of the design's own Section
//! Analysis, made by its command (`inspect.section`, one more plane or one moved): it is in the
//! Browser's Analysis folder with its eye, the desktop edits and deletes it, and it is saved with
//! the views that save a section. Only the dialog is not the desktop's: with a headset on,
//! starting Section Analysis (from the tools, the tool arc, or Edit on a plane's row) asks the
//! VR session to take the plane in hand ([`ask`], [`take`]) in place of opening it.

use serde_json::{Value, json};

use crate::SolveApp;

/// What the hand is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// Place one more plane.
    New,
    /// Move this plane of the section (its id).
    Move(u64),
}

/// The ask's link to the VR session (`Services::vr_section`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shared {
    /// Asked for and not yet taken by the session.
    pub asked: Option<Wanted>,
}

/// Section Analysis was started: with a VR session open, the session is asked to take the plane
/// in hand (`plane`: the one to move; none: a new one) and no dialog opens. `false` without a
/// session: the desktop's dialog is the tool.
pub(crate) fn ask(app: &mut SolveApp, plane: Option<u64>) -> bool {
    if !app.services.vr_connected {
        return false;
    }
    app.services.vr_section.asked = Some(plane.map_or(Wanted::New, Wanted::Move));
    true
}

/// Edit on a plane of the section ([`crate::dialogs::edit_section_plane`]): with a VR session
/// open, that plane (`plane`, else the section's last, as the dialog would load it) is asked for
/// in hand. `false` without a session, or with no such plane.
pub(crate) fn ask_plane(app: &mut SolveApp, plane: Option<u64>) -> bool {
    let mut ids = app.session.section.iter().chain(&app.session.section_hidden).map(|c| c.id);
    let id = match plane {
        Some(id) => ids.find(|c| *c == id),
        None => ids.max(),
    };
    id.is_some_and(|id| ask(app, Some(id)))
}

/// What was asked for since the session last looked.
pub fn take(app: &mut SolveApp) -> Option<Wanted> {
    app.services.vr_section.asked.take()
}

/// A plane of the section on show: a point on it and the side it cuts away (model units).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub id: u64,
    pub origin: [f64; 3],
    pub normal: [f64; 3],
}

/// The design's section planes that cut now, in the order the renderer takes them (a plane's
/// place here is its place among the renderer's clip planes). None while a sketch's Slice stands
/// in for the section.
pub fn shown(app: &SolveApp) -> Vec<Shown> {
    crate::viewport::section_planes(app)
        .iter()
        .filter(|p| p.id != 0)
        .map(|p| Shown { id: p.id, origin: [p.origin.x, p.origin.y, p.origin.z], normal: [p.normal.x, p.normal.y, p.normal.z] })
        .collect()
}

/// Place the plane through `origin` that cuts away the side `normal` points to (model units): in
/// place of plane `moved` of the section where there is such a plane, else as one more. The
/// placed plane's id, or why the command refused (the section is full, the plane is one it
/// already has).
pub fn place(app: &mut SolveApp, origin: [f64; 3], normal: [f64; 3], moved: Option<u64>) -> Result<u64, String> {
    let has = |id: u64| app.session.section.iter().chain(&app.session.section_hidden).any(|c| c.id == id);
    let mut params = json!({ "plane": { "origin": origin, "normal": normal } });
    match moved.filter(|id| has(*id)) {
        Some(id) => params["replace"] = json!(id),
        None => params["add"] = json!(true),
    }
    let made = app.run("inspect.section", params)?;
    let id = made.get("id").or_else(|| made.get("section").and_then(|s| s.get("id"))).and_then(Value::as_u64);
    Ok(id.or(moved).unwrap_or(0))
}
