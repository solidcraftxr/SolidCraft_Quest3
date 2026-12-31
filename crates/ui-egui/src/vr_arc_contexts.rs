//! The tool arc's contexts (docs/vr.md, "The tool arc's contexts"): opened while a hand is on a
//! corner, an edge, a face, a sketch's profile or a part in the design (its ray or the grab sphere
//! on it, not yet selected), or with such things selected, the arc shows the tools that take them
//! in place of the tab's, each context with a layout of its own the user can arrange as a tab's
//! (`VrSettings::tool_arcs`, under the context's key). A tool taken from it selects the element
//! the arc was opened on first ([`preselect`]), so the tool begins with it as on the desktop.
//! While a sketch is open the arc shows its drawing tools instead ([`ArcContext::Sketch`]).

use solidcraft_engine::Sel;

use crate::SolveApp;
use crate::viewport::Hit;
use crate::vr_point::Kind;
use crate::vr_tools::ArcItem;

/// What the tool arc is opened on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArcContext {
    Corners,
    Edges,
    Faces,
    /// Closed regions of sketches.
    Profiles,
    /// Bodies and placements.
    Parts,
    /// A selection of several of these kinds.
    Mixed,
    /// An open sketch: its drawing tools (`vr_sketch_draw`), whatever a hand is on.
    Sketch,
    /// An open sketch with some of its curves, points or relations selected: the relations and
    /// what else acts on them, narrowed to what fits the selection ([`fits`]).
    SketchSelection,
}

impl ArcContext {
    /// Every context, in the order the settings name them.
    pub const ALL: [ArcContext; 8] = [
        ArcContext::Corners,
        ArcContext::Edges,
        ArcContext::Faces,
        ArcContext::Profiles,
        ArcContext::Parts,
        ArcContext::Mixed,
        ArcContext::Sketch,
        ArcContext::SketchSelection,
    ];

    /// The key its arranged layout is kept under among the tabs' (`ArcLayout::tab`): no tab's
    /// name starts with "@".
    pub fn key(self) -> &'static str {
        match self {
            ArcContext::Corners => "@corners",
            ArcContext::Edges => "@edges",
            ArcContext::Faces => "@faces",
            ArcContext::Profiles => "@profiles",
            ArcContext::Parts => "@parts",
            ArcContext::Mixed => "@mixed",
            ArcContext::Sketch => "@sketch",
            ArcContext::SketchSelection => "@sketch_selection",
        }
    }

    /// The context kept under `key` ([`ArcContext::key`]), if it is one.
    pub fn of_key(key: &str) -> Option<ArcContext> {
        ArcContext::ALL.into_iter().find(|c| c.key() == key)
    }

    /// Its name, as `vr.state` reports it.
    pub fn name(self) -> &'static str {
        match self {
            ArcContext::Corners => "corners",
            ArcContext::Edges => "edges",
            ArcContext::Faces => "faces",
            ArcContext::Profiles => "profiles",
            ArcContext::Parts => "parts",
            ArcContext::Mixed => "mixed",
            ArcContext::Sketch => "sketch",
            ArcContext::SketchSelection => "sketch_selection",
        }
    }

    /// What the arc's caption calls it (a catalogue entry).
    pub fn words(self) -> &'static str {
        match self {
            ArcContext::Corners => "vr.arc_context_corners",
            ArcContext::Edges => "vr.arc_context_edges",
            ArcContext::Faces => "vr.arc_context_faces",
            ArcContext::Profiles => "vr.arc_context_profiles",
            ArcContext::Parts => "vr.arc_context_parts",
            ArcContext::Mixed => "vr.arc_context_mixed",
            ArcContext::Sketch => "vr.arc_context_sketch",
            ArcContext::SketchSelection => "vr.arc_context_sketch_selection",
        }
    }

    /// The context of something of `kind` the ray or the sphere is on; `None` for what has none
    /// (a plane, an axis, a sketch's curve or point).
    fn of_kind(kind: Kind) -> Option<ArcContext> {
        match kind {
            Kind::Corner => Some(ArcContext::Corners),
            Kind::Edge => Some(ArcContext::Edges),
            Kind::Face => Some(ArcContext::Faces),
            Kind::Profile => Some(ArcContext::Profiles),
            Kind::Plane | Kind::Axis | Kind::Point | Kind::Curve => None,
        }
    }

    /// The context of `sel` selected; `None` for what has none.
    pub fn of_sel(sel: &Sel) -> Option<ArcContext> {
        match sel {
            Sel::Vertex { .. } => Some(ArcContext::Corners),
            Sel::Edge { .. } => Some(ArcContext::Edges),
            Sel::Face { .. } => Some(ArcContext::Faces),
            Sel::Profile { .. } => Some(ArcContext::Profiles),
            Sel::Body { .. } | Sel::Occurrence { .. } => Some(ArcContext::Parts),
            _ => None,
        }
    }

    /// Its own layout: each item of the row, the commands above it and those below it.
    fn stock(self) -> &'static [Stock] {
        match self {
            ArcContext::Corners => CORNERS,
            ArcContext::Edges => EDGES,
            ArcContext::Faces => FACES,
            ArcContext::Profiles => PROFILES,
            ArcContext::Parts => PARTS,
            ArcContext::Mixed => MIXED,
            ArcContext::Sketch => SKETCH,
            ArcContext::SketchSelection => SKETCH_SELECTION,
        }
    }

    /// Whether its arc offers only what fits what is selected ([`fits`], `vr_tools::context_arc`).
    pub fn narrows(self) -> bool {
        self == ArcContext::SketchSelection
    }
}

/// One item of a context's own layout: its command, the commands above it, those below it.
type Stock = (&'static str, &'static [&'static str], &'static [&'static str]);

/// Construction from a corner, and Measure.
const CORNERS: &[Stock] = &[
    ("construct.point.vertex", &[], &["construct.point"]),
    ("construct.axis.two_points", &[], &["construct.axis"]),
    ("construct.plane.three_points", &[], &["construct.plane"]),
    ("inspect.measure", &[], &[]),
];

/// The edge treatments, construction along an edge, and Measure.
const EDGES: &[Stock] = &[
    ("solid.fillet", &[], &[]),
    ("solid.chamfer", &[], &[]),
    ("construct.axis.edge", &[], &["construct.axis"]),
    ("construct.plane.two_edges", &[], &["construct.plane.along_path"]),
    ("construct.point.center", &[], &["construct.point.two_edges"]),
    ("inspect.measure", &[], &[]),
];

/// A sketch on the face, the face's own modifications, construction from it, a hole, and
/// Measure.
const FACES: &[Stock] = &[
    ("sketch.create", &[], &[]),
    ("solid.press_pull", &[], &["solid.offset_face", "solid.replace_face", "solid.split_face", "face.delete"]),
    ("solid.shell", &[], &[]),
    ("solid.draft", &[], &[]),
    ("construct.plane.offset", &[], &["construct.plane.at_angle", "construct.plane.tangent", "construct.axis.normal_to_face"]),
    ("solid.hole", &[], &[]),
    ("inspect.measure", &[], &[]),
];

/// The features made from a profile, and its sketch to edit.
const PROFILES: &[Stock] =
    &[("solid.extrude", &[], &[]), ("solid.revolve", &[], &[]), ("solid.sweep", &[], &[]), ("solid.loft", &[], &[]), ("sketch.edit", &[], &[])];

/// Moving and patterning parts, the bodies' own operations, and their look.
const PARTS: &[Stock] = &[
    ("solid.move", &[], &["solid.align"]),
    ("solid.mirror", &[], &[]),
    ("solid.pattern.rectangular", &[], &["solid.pattern.circular", "solid.pattern.path"]),
    ("solid.combine", &[], &["solid.split_body"]),
    ("solid.scale", &[], &[]),
    ("appearance.assign", &[], &["material.assign"]),
];

/// What takes things of several kinds selected.
const MIXED: &[Stock] = &[("inspect.measure", &[], &[]), ("appearance.assign", &[], &[]), ("construct.plane", &[], &[])];

/// The drawing tools first (the ones the right trigger draws with; taken here, the trigger's
/// shapes are theirs), then dimensioning and changing what is drawn, then Finish Sketch, which
/// Back does not do.
const SKETCH: &[Stock] = &[
    ("sketch.line", &[], &["sketch.polygon.inscribed", "sketch.slot.center_to_center"]),
    ("sketch.rectangle.two_point", &[], &["sketch.rectangle.center", "sketch.rectangle.three_point"]),
    ("sketch.circle.center", &[], &["sketch.circle.two_point", "sketch.circle.three_point"]),
    ("sketch.arc.three_point", &[], &["sketch.arc.center_point", "sketch.arc.tangent"]),
    ("sketch.dimension", &[], &[]),
    ("sketch.trim", &[], &["sketch.offset", "sketch.fillet", "sketch.construction"]),
    ("sketch.finish", &[], &[]),
];

/// The relations a selection of the sketch takes at once, then what else acts on it: its curves
/// made construction or normal, a dimension on them, and deleting them.
const SKETCH_SELECTION: &[Stock] = &[
    ("sketch.constraint.horizontal_vertical", &[], &[]),
    ("sketch.constraint.coincident", &[], &[]),
    ("sketch.constraint.tangent", &[], &[]),
    ("sketch.constraint.equal", &[], &[]),
    ("sketch.constraint.parallel", &[], &["sketch.constraint.perpendicular"]),
    ("sketch.constraint.fix", &[], &["sketch.constraint.midpoint"]),
    ("sketch.constraint.concentric", &[], &["sketch.constraint.collinear", "sketch.constraint.symmetry"]),
    ("sketch.construction", &[], &["sketch.dimension", "sketch.delete"]),
];

/// The open sketch's curves, points and relations selected.
fn sketch_selected(app: &SolveApp) -> Vec<&Sel> {
    app.session.selection.iter().filter(|s| matches!(s, Sel::SketchCurve { .. } | Sel::SketchPoint { .. } | Sel::SketchConstraint { .. })).collect()
}

/// Whether `id` starts on the sketch's selection as it is and is done at once, as its button
/// does it (`SolveApp::start`): a relation the selection is complete for (its command's own
/// selection rule, `CommandSpec::for_selection`; one that would wait for more picks is not
/// offered); Normal/Construction with a curve selected; a dimension on one or two curves or
/// points (its value is placed by a press); deleting with anything selected.
pub(crate) fn fits(app: &SolveApp, id: &str) -> bool {
    let selected = sketch_selected(app);
    let entities = selected.iter().filter(|s| matches!(s, Sel::SketchCurve { .. } | Sel::SketchPoint { .. })).count();
    match id {
        "sketch.construction" => selected.iter().any(|s| matches!(s, Sel::SketchCurve { .. })),
        "sketch.dimension" => (1..=2).contains(&entities) && entities == selected.len(),
        "sketch.delete" => !selected.is_empty(),
        _ => solidcraft_engine::find_command(id).and_then(|c| c.for_selection(&app.session)).is_some(),
    }
}

/// Every command a context's layout may hold: those of its own layout, then every one the MODEL
/// tab offers (the SKETCH tab for the sketch's: what arranging it offers to add), each once.
pub(crate) fn palette(app: &SolveApp, context: ArcContext) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    let own = context.stock().iter().flat_map(|(id, up, down)| std::iter::once(*id).chain(up.iter().copied()).chain(down.iter().copied()));
    let tab = if matches!(context, ArcContext::Sketch | ArcContext::SketchSelection) { "SKETCH" } else { "MODEL" };
    let model = crate::vr_tools::offered_ever(app, tab).into_iter().flat_map(|(_, commands, _)| commands).map(|c| c.id);
    for id in own.filter_map(|id| known(app, id)).chain(model) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// `id` as a command the headset offers: one there is (not one only for agents, nor one still to
/// come).
fn known(app: &SolveApp, id: &str) -> Option<&'static str> {
    let c = solidcraft_engine::find_command(id)?;
    (!crate::workspace::AGENT_ONLY.contains(&c.id) && !crate::toolbar::coming_soon(app, c)).then_some(c.id)
}

/// A context's own layout ([`ArcContext::stock`]): its commands the headset offers, at most
/// `max_row` in the row and `max_column` a column.
pub(crate) fn stock(app: &SolveApp, context: ArcContext, max_row: usize, max_column: usize) -> Vec<ArcItem> {
    let column = |ids: &[&'static str]| ids.iter().filter_map(|id| known(app, id)).take(max_column).collect::<Vec<_>>();
    context
        .stock()
        .iter()
        .filter_map(|(id, up, down)| Some(ArcItem { id: known(app, id)?, up: column(up), down: column(down) }))
        .take(max_row)
        .collect()
}

/// What a hand is on as the tool arc opens: an element of the design its ray or its grab sphere
/// is on (not yet selected), or the part its ray points at with the selection filter on parts.
#[derive(Clone, Debug, PartialEq)]
pub enum ArcHover {
    Element(Hit),
    Part(Sel),
}

impl ArcHover {
    /// Its context; `None` for what has none.
    pub fn context(&self) -> Option<ArcContext> {
        match self {
            ArcHover::Element(hit) => ArcContext::of_kind(Kind::of(hit)),
            ArcHover::Part(_) => Some(ArcContext::Parts),
        }
    }
}

/// The context of what `selection` holds: its kind's when everything selected is of one kind,
/// [`ArcContext::Mixed`] for several (or something of no kind with something of one), `None` for
/// nothing or only things of no kind.
pub fn of_selection(selection: &[Sel]) -> Option<ArcContext> {
    let mut found: Option<ArcContext> = None;
    let mut other = false;
    for sel in selection {
        match (ArcContext::of_sel(sel), found) {
            (None, _) => other = true,
            (Some(c), None) => found = Some(c),
            (Some(c), Some(f)) if c != f => return Some(ArcContext::Mixed),
            _ => {}
        }
    }
    if other && found.is_some() { Some(ArcContext::Mixed) } else { found }
}

/// The context the tool arc opens in: the sketch's while a sketch on a plane is open in the view
/// (its drawing tools, whatever a hand is on); else that of what a hand is on (`hover`: the
/// opening hand's, else the other's), which wins over a selection of another kind (and, of the
/// same kind, means the selection and it), else that of the selection; `None`: the tab's own arc.
pub fn arc_context(app: &SolveApp, hover: Option<&ArcHover>) -> Option<ArcContext> {
    if crate::sketch_view::active_sketch(app).is_some() && !crate::sketch3d::active(app) {
        // Its curves, points or relations selected: what acts on them.
        return Some(if sketch_selected(app).is_empty() { ArcContext::Sketch } else { ArcContext::SketchSelection });
    }
    hover.and_then(ArcHover::context).or_else(|| of_selection(&app.session.selection))
}

/// Before a tool taken from a context's arc starts: the element it was opened on (`hover`, not
/// yet selected) selected through the window's own selection, as the trigger's press selects it:
/// added to the selection where that is all of its kind (so the tool begins with the selection and
/// it), else in its place. Nothing where it is selected already, or where the window takes no such
/// pick. Whether the selection changed.
pub fn preselect(app: &mut SolveApp, hover: &ArcHover) -> bool {
    let sel = match hover {
        ArcHover::Element(hit) => {
            // As the ray's own pick: the window's filters left out, the ray having taken it.
            let filters = std::mem::take(&mut app.ui.pick_off);
            let pointing = std::mem::replace(&mut app.viewport.stereo.pointing, true);
            let found = crate::viewport::candidate(app, std::slice::from_ref(hit));
            app.viewport.stereo.pointing = pointing;
            app.ui.pick_off = filters;
            found.map(|(_, sel)| sel)
        }
        ArcHover::Part(sel) => Some(sel.clone()),
    };
    let Some(sel) = sel else { return false };
    let items = crate::viewport::picked_selection(&app.session, &sel);
    let selected = |x: &Sel| app.session.selection.iter().any(|y| crate::selection::same_item(x, y));
    if !items.is_empty() && items.iter().all(selected) {
        return false;
    }
    let kind = ArcContext::of_sel(&sel);
    let same = kind.is_some() && !app.session.selection.is_empty() && app.session.selection.iter().all(|s| ArcContext::of_sel(s) == kind);
    crate::viewport::select(app, Some(sel), same, false);
    true
}

/// Every context's arc as its own again: the layouts arranged in the headset for the contexts
/// dropped, the tabs' kept (Preferences › XR › VR › Tool arc › Reset context arcs).
pub fn reset_layouts(app: &mut SolveApp) {
    app.preferences.vr.tool_arcs.retain(|l| ArcContext::of_key(&l.tab).is_none());
}
