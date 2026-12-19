//! Reference pictures in the headset (the belt's File › Picture): a picture file placed in the
//! design as SolidCraft's own Canvas (`canvas.insert`, one undo step), so it is kept in the
//! design, listed in the Browser and drawn by the design view as on the desktop. Where it goes is
//! the headset's to say (`solidcraft_vr::picture::place`: behind the model, on the origin plane
//! the user faces).

use serde_json::json;
use solidcraft_engine::doc::ids::ObjectId;

use crate::SolveApp;

/// Where a picture goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place<'a> {
    /// The origin plane's name: `XY`, `YZ` or `XZ`.
    pub plane: &'a str,
    /// How far the plane is moved along its normal (model units).
    pub offset: f64,
    /// A point the picture's middle is behind (model units).
    pub at: [f64; 3],
    /// The picture's width (model units).
    pub width: f64,
    /// Mirrored left to right.
    pub flip: bool,
}

/// Place the picture file `path` in the design under `name`, at `place`. The command's own
/// refusal otherwise (a file that is no picture, one too large, a design that cannot be changed
/// now).
pub fn place(app: &mut SolveApp, path: &str, name: &str, place: Place) -> Result<(), String> {
    let Place { plane, offset, at, width, flip } = place;
    app.run("canvas.insert", json!({"path": path, "name": name, "plane": plane, "offset": offset, "at": at, "width": width, "flip": flip})).map(|_| ())
}

/// The reference view's link to the VR session (`Services::vr_reference`).
#[derive(Clone, Debug, Default)]
pub struct Shared {
    /// The reference view is asked for: the headset opens the Options window on it and clears
    /// this.
    pub open: bool,
    /// With [`Shared::open`]: the view is to show the picture placed last.
    pub newest: bool,
    /// The model's outline on each picture shown, as the session last worked it out beside the
    /// frames (`vr-ui`'s `pictures`).
    pub outlines: std::sync::Arc<Vec<Outline>>,
}

/// The model's outline laid flat on a picture: its lines' ends across and up the picture, each
/// from 0 to 1 over the picture (and past that where the model stands past its edges).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outline {
    /// The picture's canvas id.
    pub canvas: ObjectId,
    pub lines: Vec<[[f32; 2]; 2]>,
}

/// Whether the design has a reference picture at all (cheap: asked every frame for the belt).
pub fn any(app: &SolveApp) -> bool {
    !app.session.doc.canvases.is_empty()
}

/// The design's reference pictures the view can show (drawn, and on no face of the model): each
/// one's canvas id and its corners in the design (bottom-left, bottom-right, top-right,
/// top-left).
pub fn shown(app: &SolveApp) -> Vec<(ObjectId, [[f64; 3]; 4])> {
    crate::ref_images::free_canvases(app)
}

thread_local! {
    /// The view's own textures, by canvas id, with the pixels' version they hold: the view is
    /// painted by the headset's own egui context, which shares no texture with the window's.
    static TEXTURES: std::cell::RefCell<std::collections::HashMap<ObjectId, (u64, egui::TextureHandle)>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The picture of canvas `id` as a texture of `ctx`, with its size in pixels; `None` for a
/// canvas that is gone or a picture that cannot be read.
fn texture(app: &SolveApp, ctx: &egui::Context, id: ObjectId) -> Option<(egui::TextureId, [u32; 2])> {
    let canvas = app.session.doc.canvases.iter().find(|c| c.id == id)?;
    let (version, [w, h], rgba) = crate::ref_images::pixels(canvas)?;
    TEXTURES.with(|textures| {
        let mut textures = textures.borrow_mut();
        textures.retain(|id, _| app.session.doc.canvases.iter().any(|c| c.id == *id));
        if let Some((held, handle)) = textures.get(&id)
            && *held == version
        {
            return Some((handle.id(), [w, h]));
        }
        let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        let handle = ctx.load_texture(format!("sc_vr_reference_{id}"), image, egui::TextureOptions::LINEAR);
        let texture = handle.id();
        textures.insert(id, (version, handle));
        Some((texture, [w, h]))
    })
}

/// How thick the outline is drawn (points).
const OUTLINE_WIDTH: f32 = 2.0;

/// Where a picture of `pixels` is drawn in `room`: as large as fits, in its own shape, in the
/// middle.
pub fn fitted(room: egui::Rect, pixels: [u32; 2]) -> egui::Rect {
    let (w, h) = (pixels[0].max(1) as f32, pixels[1].max(1) as f32);
    let scale = (room.width() / w).min(room.height() / h).max(0.0);
    egui::Rect::from_center_size(room.center(), egui::vec2(w * scale, h * scale))
}

/// Scaling a picture by a length known on it (the view's Scale): two points picked on the
/// picture and the true length between them, which `canvas.calibrate` scales the picture to.
#[derive(Clone, Debug, Default, PartialEq)]
struct Scale {
    /// The picture being scaled (its canvas id); none: not scaling.
    canvas: Option<ObjectId>,
    /// The two points picked, across and up the picture (0 to 1).
    a: Option<[f32; 2]>,
    b: Option<[f32; 2]>,
    /// The true length between them (model units): what they are apart now, until changed.
    distance: f64,
    /// Why the last Apply was refused.
    refused: Option<String>,
}

thread_local! {
    /// The scaling under way in the reference view, kept between its passes.
    static SCALE: std::cell::RefCell<Scale> = std::cell::RefCell::new(Scale::default());
}

/// The least and the greatest true length a picture is scaled by (model units).
const LEAST_LENGTH: f64 = 0.1;
const MOST_LENGTH: f64 = 100_000.0;
/// The radius of a picked point's mark (points).
const MARK: f32 = 5.0;

/// The points `a` and `b` of the picture of canvas `canvas` (across and up it, 0 to 1) on the
/// picture's plane (plane coordinates, model units); `None` for a canvas that is gone.
fn plane_points(app: &SolveApp, canvas: ObjectId, a: [f32; 2], b: [f32; 2]) -> Option<([f64; 2], [f64; 2])> {
    let c = app.session.doc.canvases.iter().find(|c| c.id == canvas)?;
    let [bl, br, _, tl] = c.corners();
    let at = |[u, v]: [f32; 2]| {
        let p = bl + (br - bl) * f64::from(u) + (tl - bl) * f64::from(v);
        [p.x, p.y]
    };
    Some((at(a), at(b)))
}

/// How far apart the points `a` and `b` of the picture of canvas `canvas` (across and up it, 0
/// to 1) are in the design now (model units).
pub fn measured(app: &SolveApp, canvas: ObjectId, a: [f32; 2], b: [f32; 2]) -> Option<f64> {
    let (a, b) = plane_points(app, canvas, a, b)?;
    Some(((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt())
}

/// Scale the picture of canvas `canvas` so that its points `a` and `b` (across and up it, 0 to
/// 1) are `distance` apart (model units), about `a` (`canvas.calibrate`, one undo step). The
/// command's own refusal otherwise (a locked picture, the same point twice).
pub fn calibrate(app: &mut SolveApp, canvas: ObjectId, a: [f32; 2], b: [f32; 2], distance: f64) -> Result<(), String> {
    let Some((a, b)) = plane_points(app, canvas, a, b) else {
        return Err(solidcraft_ui_text::tr("vr.reference_unreadable").to_string());
    };
    app.run("canvas.calibrate", json!({"canvas": canvas, "a": a, "b": b, "distance": distance})).map(|_| ())
}

/// The reference view into `ui` (the whole Options window): its title with the way back to the
/// Preferences pages, with several pictures the step to the next one, and Scale; then the
/// picture, as large as fits, with the model's outline flat on it ([`Shared::outlines`]) in the
/// accent. The picture and the outline are one flat drawing, so they line up from wherever it is
/// looked at. Scale takes two points picked on the picture and the true length between them,
/// and scales the picture in the design to it ([`calibrate`]).
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui, pages: &mut crate::vr_options::Pages) {
    let mut scale = SCALE.with(|s| s.borrow().clone());
    view(app, ui, pages, &mut scale);
    SCALE.with(|s| *s.borrow_mut() = scale);
}

fn view(app: &mut SolveApp, ui: &mut egui::Ui, pages: &mut crate::vr_options::Pages, scale: &mut Scale) {
    use crate::ui_kit::{Button, button};
    use solidcraft_theme::Tokens;
    use solidcraft_ui_text::tr;
    let t = Tokens::get();
    let rect = ui.max_rect();
    let pictures = shown(app);
    let at = if pictures.is_empty() { 0 } else { pages.picture() % pictures.len() };
    let id = pictures.get(at).map(|(id, _)| *id);
    // Another picture, or none: the scaling under way was the other one's.
    if scale.canvas.is_some() && scale.canvas != id {
        *scale = Scale::default();
    }
    let row_height = t.control_height + t.space_8;
    let title = rect.with_max_y(rect.top() + row_height);
    let row = |r: egui::Rect| egui::UiBuilder::new().max_rect(r.shrink2(egui::vec2(t.space_8, t.space_4))).layout(egui::Layout::left_to_right(egui::Align::Center));
    let mut bar = ui.new_child(row(title));
    let back = button(&mut bar, tr("vr.reference_back"), Button::Normal);
    crate::scenario::publish_target("vr_reference:back", back.rect);
    if back.clicked() {
        pages.close_reference();
    }
    bar.add_space(t.space_8);
    let name = id.and_then(|id| app.session.doc.canvases.iter().find(|c| c.id == id)).map(|c| c.name.clone());
    let words = name.unwrap_or_else(|| tr("vr.reference_title").to_string());
    bar.label(egui::RichText::new(words).font(crate::ui_kit::type_face::semibold(t.font_label)).color(t.form_ink));
    if pictures.len() > 1 {
        bar.add_space(t.space_8);
        let next = button(&mut bar, tr("vr.reference_next"), Button::Normal);
        crate::scenario::publish_target("vr_reference:next", next.rect);
        if next.clicked() {
            pages.choose_picture((at + 1) % pictures.len());
        }
    }
    if let Some(id) = id {
        bar.add_space(t.space_8);
        let scaling = scale.canvas.is_some();
        let toggle = button(&mut bar, tr(if scaling { "vr.reference_scale_cancel" } else { "vr.reference_scale" }), Button::Normal);
        crate::scenario::publish_target("vr_reference:scale", toggle.rect);
        if toggle.clicked() {
            *scale = if scaling { Scale::default() } else { Scale { canvas: Some(id), ..Scale::default() } };
        }
    }
    ui.painter().hline(rect.x_range(), title.bottom(), egui::Stroke::new(1.0, t.dialog_rule));
    let mut top = title.bottom() + 0.5;
    // Scaling: what to pick next, or the true length of what was picked and Apply.
    if let Some(id) = scale.canvas {
        let under = egui::Rect::from_min_max(egui::pos2(rect.left(), top), egui::pos2(rect.right(), top + row_height));
        let mut line = ui.new_child(row(under));
        let say = |line: &mut egui::Ui, words: &str, colour: egui::Color32| {
            line.label(egui::RichText::new(words).font(egui::FontId::proportional(t.font_label)).color(colour));
        };
        match (scale.a, scale.b) {
            (Some(a), Some(b)) => {
                say(&mut line, tr("vr.reference_scale_distance"), t.form_ink);
                let step = |line: &mut egui::Ui, by: f64, distance: &mut f64| {
                    if button(line, format!("{by:+}"), Button::Small).clicked() {
                        *distance = (*distance + by).clamp(LEAST_LENGTH, MOST_LENGTH);
                    }
                };
                step(&mut line, -10.0, &mut scale.distance);
                step(&mut line, -1.0, &mut scale.distance);
                crate::ui_kit::compact_number_field(&mut line, &mut scale.distance, LEAST_LENGTH..=MOST_LENGTH, 0.5, " mm");
                step(&mut line, 1.0, &mut scale.distance);
                step(&mut line, 10.0, &mut scale.distance);
                line.add_space(t.space_8);
                let apply = button(&mut line, tr("vr.reference_scale_apply"), Button::Primary);
                crate::scenario::publish_target("vr_reference:apply", apply.rect);
                if apply.clicked() {
                    match calibrate(app, id, a, b, scale.distance) {
                        Ok(()) => *scale = Scale::default(),
                        Err(why) => scale.refused = Some(why),
                    }
                }
            }
            (Some(_), None) => say(&mut line, tr("vr.reference_scale_second"), t.form_dim),
            _ => say(&mut line, tr("vr.reference_scale_first"), t.form_dim),
        }
        if let Some(why) = &scale.refused {
            line.add_space(t.space_8);
            say(&mut line, why, t.error);
        }
        ui.painter().hline(rect.x_range(), under.bottom(), egui::Stroke::new(1.0, t.dialog_rule));
        top = under.bottom() + 0.5;
    }
    // The outline follows the model a few times a second.
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    let room = rect.with_min_y(top).shrink(t.space_8);
    let Some(id) = id else {
        ui.painter().text(room.left_top(), egui::Align2::LEFT_TOP, tr("vr.reference_none"), egui::FontId::proportional(t.font_label), t.form_dim);
        return;
    };
    let Some((texture, pixels)) = texture(app, ui.ctx(), id) else {
        ui.painter().text(room.left_top(), egui::Align2::LEFT_TOP, tr("vr.reference_unreadable"), egui::FontId::proportional(t.font_label), t.form_dim);
        return;
    };
    let picture = fitted(room, pixels);
    let painter = ui.painter_at(picture);
    painter.image(texture, picture, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    let outlines = app.services.vr_reference.outlines.clone();
    if let Some(outline) = outlines.iter().find(|o| o.canvas == id) {
        painter.add(egui::Shape::mesh(strokes(picture, &outline.lines, OUTLINE_WIDTH, t.accent)));
    }
    crate::scenario::publish_target("vr_reference:picture", picture);
    if scale.canvas.is_none() {
        return;
    }
    // Scaling: a press on the picture picks the first point, then the second; a third starts
    // again.
    let over = ui.interact(picture, ui.scope_id().with("vr_reference_picture"), egui::Sense::click());
    if over.clicked()
        && let Some(p) = over.interact_pointer_pos()
        && picture.width() > 0.0
        && picture.height() > 0.0
    {
        let at = [(p.x - picture.left()) / picture.width(), (picture.bottom() - p.y) / picture.height()];
        scale.refused = None;
        match (scale.a, scale.b) {
            (Some(a), None) => {
                scale.b = Some(at);
                // What they are apart now, to the tenth: the length to change into the true one.
                let now = measured(app, id, a, at).unwrap_or(0.0);
                scale.distance = ((now * 10.0).round() / 10.0).clamp(LEAST_LENGTH, MOST_LENGTH);
            }
            _ => (scale.a, scale.b) = (Some(at), None),
        }
    }
    let place = |[u, v]: [f32; 2]| egui::pos2(picture.left() + u * picture.width(), picture.bottom() - v * picture.height());
    if let (Some(a), Some(b)) = (scale.a, scale.b) {
        painter.line_segment([place(a), place(b)], egui::Stroke::new(OUTLINE_WIDTH, t.warning));
    }
    for end in [scale.a, scale.b].into_iter().flatten() {
        painter.circle(place(end), MARK, t.warning, egui::Stroke::new(1.5, t.dialog_bg));
    }
}

/// `lines` (ends across and up the picture, 0 to 1) drawn on `picture` as one mesh, each line a
/// plain four-cornered strip `width` wide: an outline of thousands of lines costs little to
/// draw, where a shape for each line would be tessellated one by one every frame.
pub fn strokes(picture: egui::Rect, lines: &[[[f32; 2]; 2]], width: f32, colour: egui::Color32) -> egui::Mesh {
    // Across the picture from its left, up it from its bottom.
    let place = |[u, v]: [f32; 2]| egui::pos2(picture.left() + u * picture.width(), picture.bottom() - v * picture.height());
    let mut mesh = egui::Mesh::default();
    mesh.reserve_triangles(lines.len() * 2);
    mesh.reserve_vertices(lines.len() * 4);
    for [a, b] in lines {
        let (a, b) = (place(*a), place(*b));
        let along = b - a;
        let length = along.length();
        if !length.is_finite() || length <= 0.0 {
            continue;
        }
        let side = egui::vec2(-along.y, along.x) * (width * 0.5 / length);
        // A little past its ends, so lines meeting at a corner close it.
        let past = along * (width * 0.5 / length);
        let first = mesh.vertices.len() as u32;
        for p in [a - past + side, a - past - side, b + past - side, b + past + side] {
            mesh.colored_vertex(p, colour);
        }
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first, first + 2, first + 3);
    }
    mesh
}
