//! The names the headset's tools are called by (docs/vr.md, "The tool arc"): with the tool arc
//! held open a tool's name said aloud starts it. Here is what each tool the arc can offer answers
//! to, which of several with one name is meant, and what the card that then stands there says of
//! it. The words are matched to the names by the headset (`solidcraft_vr::tool_words`).

use crate::SolveApp;
use crate::vr_tools::ToolEntry;

/// The most characters of a tool's help the headset's card is given.
const HELP_CHARS: usize = 600;

/// A tool and the names it answers to, as they are written.
#[derive(Clone, Debug, PartialEq)]
pub struct Callable {
    /// The command.
    pub id: &'static str,
    /// Its own names, in the user's language: its label, its ribbon button's where that says
    /// something else, and for the first tool of a sketch family the family's ("Rectangle"); not
    /// the ones [`NOT_CALLED`] takes away.
    pub names: Vec<String>,
    /// Other words for it ([`OTHER_WORDS`]).
    pub others: Vec<&'static str>,
}

/// Other words people say for a tool, and the command each is for. **English only**: with
/// SolidCraft in another language these stay English (its labels are translated, these are not).
/// A word that is some tool's own name too means that tool first. "filet" and "fill it" are how
/// recognisers write Fillet.
pub const OTHER_WORDS: &[(&str, &str)] = &[
    ("array", "solid.pattern.rectangular"),
    ("ball", "solid.sphere"),
    ("bevel", "solid.chamfer"),
    ("block", "solid.box"),
    ("bolt", "parts.fastener"),
    ("color", "appearance.assign"),
    ("cube", "solid.box"),
    ("cut", "solid.extrude"),
    ("donut", "solid.torus"),
    ("drill", "solid.hole"),
    ("filet", "solid.fillet"),
    ("fill it", "solid.fillet"),
    ("hexagon", "sketch.polygon.inscribed"),
    ("hollow", "solid.shell"),
    ("join", "solid.combine"),
    ("linear pattern", "solid.pattern.rectangular"),
    ("paint", "appearance.assign"),
    ("push pull", "solid.press_pull"),
    ("round", "solid.fillet"),
    ("ruler", "inspect.measure"),
    ("sketch", "sketch.create"),
    ("spring", "solid.coil"),
    ("subtract", "solid.combine"),
];

/// Names a command is not called by though its label or its ribbon button says so: said aloud they
/// are heard for another tool, which is wanted more often. "Access" is what recognisers write for
/// "axis"; Accessibility Analysis answers to its whole name. **A choice**: without the row, "access"
/// is that tool again (its row in `solidcraft_vr::misheard` has to go too).
pub const NOT_CALLED: &[(&str, &str)] = &[("inspect.accessibility", "Access")];

/// What [`callable`] depends on: asked again only when this changed (going through every tab's
/// tools is too much for each frame, and the names stay the same from one opening of the arc to
/// the next).
pub fn names_of(app: &SolveApp) -> (String, bool) {
    (app.preferences.language.clone(), app.edit_in_place.active.is_some())
}

/// Every tool the tool arc can offer (`vr_tools::arc_catalog`), in its order, each once, with the
/// names it answers to.
pub fn callable(app: &SolveApp) -> Vec<Callable> {
    let mut out: Vec<Callable> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for id in crate::vr_tools::catalog_ids(app) {
        let Some(c) = solidcraft_engine::find_command(id).filter(|c| seen.insert(c.id)) else { continue };
        let mut names: Vec<String> = Vec::new();
        let family = crate::sketch_families::FAMILIES.iter().find(|f| f.commands.first() == Some(&c.id)).map(|f| app.tr_label(f.label));
        for name in [app.tr_command(c.id, c.label), app.tr_label(crate::workspace::ribbon_button_label(c))].into_iter().chain(family) {
            if !name.is_empty() && !names.iter().any(|n| n == name) && !NOT_CALLED.contains(&(c.id, name)) {
                names.push(name.to_string());
            }
        }
        out.push(Callable { id: c.id, names, others: OTHER_WORDS.iter().filter(|(_, tool)| *tool == c.id).map(|(word, _)| *word).collect() });
    }
    out
}

/// Which of the tools `ids` with the name said is meant, as it is now: one that can start, of
/// those one of the open arc's own (`on_arc`), else the first. `None` with none of them.
pub fn meant(app: &SolveApp, ids: &[&'static str], on_arc: impl Fn(&str) -> bool) -> Option<ToolEntry> {
    ids.iter()
        .filter_map(|id| solidcraft_engine::find_command(id))
        .map(|c| crate::vr_tools::entry(app, c))
        .min_by_key(|e| (!e.enabled, !on_arc(e.id)))
}

/// What a tool does, in the user's language: its help text (`command_help::help`); empty where it
/// has none.
pub fn help(id: &str) -> String {
    crate::command_help::help(id).unwrap_or_default().chars().take(HELP_CHARS).collect()
}
