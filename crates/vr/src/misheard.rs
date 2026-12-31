//! What speech recognisers write for a word or a name of a tool that was said: the measured
//! mishearings [`crate::tool_words`] puts right before it compares names. Data only: a row more
//! needs nothing else changed.
//!
//! From recordings of the tools' names and the steering words ("close", "accept") in several voices,
//! read by the headset's own recogniser, by the app's, and by one of the app's kind on a computer
//! (2026-12-31). The voice tests' `make_mishearings.py` counts them into `mishearings-words.tsv` and
//! `mishearings-phrases.tsv`. From those two files are here: every row the headset's recogniser
//! made (and "reb", a final text of its that came with no live words), and of the others those
//! seen in two files or more, and what the owner's own voice gave in the headset for Chamfer
//! ("schamfer", "champ", "champ her"; 2026-12-31); without
//!
//! - a word that differs only in its ending ("revolved"), which the matcher takes anyway, and a
//!   phrase the words already put right ("offset plain");
//! - a word people say around a name or while they think ("well" for Weld, "oh" for ball, "second"
//!   for Thicken, "a", "not"), and numbers: a pause after one of these would start a tool;
//! - what is, as heard, already another tool's name ("a line" for Align, "make point" for Midpoint,
//!   "lips" for Ellipse), and what was heard for two tools ("moth").
//!
//! "access", heard for Axis, was Accessibility Analysis's short name: that name is not listened for,
//! so that the row can be here (`solidcraft_ui_egui::vr_tool_call::NOT_CALLED`).
//!
//! Lower case, sorted by what was heard, each heard text once in the two lists together.

/// A word heard, and the word that was said: put right in any phrase.
pub const WORDS: &[(&str, &str)] = &[
    ("ab", "app"),
    ("access", "axis"),
    ("ad", "add"),
    ("arch", "arc"),
    ("ark", "arc"),
    ("art", "arc"),
    ("axes", "axis"),
    ("bevil", "bevel"),
    ("blunder", "blender"),
    ("cansel", "cancel"),
    ("chamfor", "chamfer"),
    ("chamfort", "chamfer"),
    ("champ", "chamfer"),
    ("champher", "chamfer"),
    ("circlar", "circular"),
    ("clothes", "close"),
    ("coincidence", "coincident"),
    ("colinar", "collinear"),
    ("colinear", "collinear"),
    ("colinia", "collinear"),
    ("colinier", "collinear"),
    ("colonier", "collinear"),
    ("confure", "configure"),
    ("consul", "cancel"),
    ("council", "cancel"),
    ("counsel", "cancel"),
    ("cymmetry", "symmetry"),
    ("delight", "delete"),
    ("devil", "bevel"),
    ("draught", "draft"),
    ("eleps", "ellipse"),
    ("elipse", "ellipse"),
    ("embos", "emboss"),
    ("eps", "ellipse"),
    ("except", "accept"),
    ("extreud", "extrude"),
    ("extrew", "extrude"),
    ("extrewd", "extrude"),
    ("extrewed", "extrude"),
    ("fellit", "fillet"),
    ("filet", "fillet"),
    ("fred", "thread"),
    ("hexan", "hexagon"),
    ("hexegan", "hexagon"),
    ("hexegon", "hexagon"),
    ("him", "hem"),
    ("ho", "hole"),
    ("hold", "hole"),
    ("inset", "insert"),
    ("loup", "loop"),
    ("mash", "mesh"),
    ("moft", "loft"),
    ("nearer", "mirror"),
    ("otto", "auto"),
    ("pameters", "parameters"),
    ("passing", "pattern"),
    ("patten", "pattern"),
    ("perameters", "parameters"),
    ("perpendular", "perpendicular"),
    ("philips", "fillet"),
    ("plain", "plane"),
    ("plains", "planes"),
    ("playing", "plane"),
    ("po", "pull"),
    ("pole", "pull"),
    ("poligan", "polygon"),
    ("polygan", "polygon"),
    ("pool", "pull"),
    ("q", "cube"),
    ("reader", "redo"),
    ("reb", "rib"),
    ("redou", "redo"),
    ("redu", "redo"),
    ("revolt", "revolve"),
    ("rifold", "refold"),
    ("schamfer", "chamfer"),
    ("seen", "scene"),
    ("shamfer", "chamfer"),
    ("sheep", "sheet"),
    ("spear", "sphere"),
    ("splain", "spline"),
    ("sweet", "sweep"),
    ("tad", "tab"),
    ("taurus", "torus"),
    ("togel", "toggle"),
    ("torres", "torus"),
    ("transfer", "chamfer"),
    ("undieu", "undo"),
    ("undou", "undo"),
    ("undue", "undo"),
    ("verdicts", "vertex"),
    ("vertico", "vertical"),
    ("whole", "hole"),
];

/// What was heard for a whole name where it is not word for word, and the name: the longest that fits
/// is put right first, before the words by themselves.
pub const PHRASES: &[(&str, &str)] = &[
    ("a line scan", "align scan"),
    ("a line skin", "align scan"),
    ("a sign plastic rule", "assign plastic rule"),
    ("a signed plastic rule", "assign plastic rule"),
    ("blend s surface", "blend surface"),
    ("call linea", "collinear"),
    ("can l sketch", "cancel sketch"),
    ("champ her", "chamfer"),
    ("circle a pattern", "circular pattern"),
    ("co linear", "collinear"),
    ("conicerve", "conic curve"),
    ("control points blind", "control point spline"),
    ("control points blind degree five", "control point spline degree five"),
    ("control points blind with knots", "control point spline with knots"),
    ("distance an angle chamfer", "distance and angle chamfer"),
    ("dry of joints", "drive joints"),
    ("edit s sketch", "edit sketch"),
    ("fill it", "fillet"),
    ("fit points blind", "fit point spline"),
    ("fit points bline", "fit point spline"),
    ("fits blind with intolerance", "fit spline within tolerance"),
    ("guess it", "gusset"),
    ("in certain mesh", "insert mesh"),
    ("include three geometry", "include 3d geometry"),
    ("normal two selection", "normal to selection"),
    ("off sat plain", "offset plane"),
    ("on stitch", "unstitch"),
    ("play a long path", "plane along path"),
    ("play in a long path", "plane along path"),
    ("play net angle", "plane at angle"),
    ("postpool", "push pull"),
    ("repeat not", "repeat that"),
    ("sent her to centre slot", "centre to centre slot"),
    ("sketched i mention", "sketch dimension"),
    ("surface fill it", "surface fillet"),
    ("verdic s champher", "vertex chamfer"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// What steers instead of naming a tool: nothing may be put in the place of it.
    const STEERING: &[&str] = &[
        "accept",
        "again",
        "apply",
        "back",
        "cancel",
        "close",
        "done",
        "finish",
        "never mind",
        "next",
        "no",
        "ok",
        "okay",
        "redo",
        "repeat that",
        "stop",
        "undo",
        "undo that",
        "yes",
    ];

    #[test]
    fn the_rows_are_sorted_once_each_and_plain() {
        for rows in [WORDS, PHRASES] {
            assert!(rows.windows(2).all(|two| two[0].0 < two[1].0), "sorted by what was heard, once each");
        }
        assert!(WORDS.iter().all(|(heard, _)| !heard.contains(' ')), "a word each");
        for (heard, meant) in WORDS.iter().chain(PHRASES) {
            let plain = |text: &str| {
                !text.is_empty() && text.split(' ').all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
            };
            assert!(plain(heard) && plain(meant) && heard != meant, "{heard}: {meant}");
            assert!(!STEERING.contains(heard), "{heard} steers");
        }
        assert!(PHRASES.iter().all(|(heard, _)| !WORDS.iter().any(|(word, _)| word == heard)), "in one of the two");
    }
}
