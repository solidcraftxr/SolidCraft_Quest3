//! The Options window as the headset shows it (docs/vr.md): SolidCraft's own Preferences pages,
//! drawn into a window of the headset's own by a context of its own, with the controller's ray as
//! its pointer. The pages are listed on the left, the chosen page's settings are on the right.
//!
//! Nothing here is a copy of a setting: each page is drawn by the Preferences window's own
//! `HostPage::draw` and reset by its `HostPage::defaults`, so a setting added upstream shows here
//! too. A change applies at once, as in a settings app: there is no OK, Cancel or Apply and no
//! snapshot to go back to, only each page's Restore Defaults. The host keeps the preferences file
//! as it always does (the headset app writes it within a second of a change).

use egui::{Sense, vec2};
use solidcraft_theme::Tokens;

use crate::SolveApp;
use crate::prefs;

/// The Preferences pages the headset leaves out, each for what it is about:
///
/// - Layout: the desktop window's panels, bars and tabs, of which the headset draws none.
/// - Navigation: how the mouse, the wheel and the trackpad move the desktop's view; in the
///   headset the hands move the model (Preferences › XR).
/// - 3D mouse: a device on the computer's desk.
/// - Shortcuts: keys of the keyboard, recorded by pressing them; the headset has no keyboard.
/// - Plugins: its limits are typed fields that only the desktop window's OK or Apply commits,
///   and plugins are installed from files on the computer.
/// - XR: the headset's own settings are the context menu's (the left controller's menu button,
///   `vr_context_menu`, its VR settings), so that Options holds SolidCraft's settings as the
///   desktop has them and the menu what is the headset's (the user's decision, 2026-12-09).
pub const LEFT_OUT: [usize; 6] =
    [prefs::PAGE_LAYOUT, prefs::PAGE_NAVIGATION, prefs::PAGE_MOUSE3D, prefs::PAGE_XR, prefs::PAGE_SHORTCUTS, prefs::PAGE_PLUGINS];

/// How wide the page list is (points).
const LIST: f32 = 180.0;

/// The pages the headset shows, by their place in the Preferences window ([`prefs::PAGES`]):
/// every page but those [`LEFT_OUT`], in the window's order.
pub fn pages() -> Vec<usize> {
    (0..prefs::PAGES.len()).filter(|page| !LEFT_OUT.contains(page) && prefs::host_page(*page).is_some()).collect()
}

/// The heading of the group `page` is in: the group of the nearest page at or before it in the
/// Preferences window that starts one (a group's first page may be left out here).
fn group_of(page: usize) -> Option<&'static str> {
    (0..=page).rev().find_map(|p| prefs::host_page(p).and_then(|host| host.group))
}

/// The page list as it is drawn: each page shown, with the heading drawn above it where its group
/// starts (the group of the page before it was another).
pub fn listed() -> Vec<(usize, Option<&'static str>)> {
    let mut last = None;
    pages()
        .into_iter()
        .map(|page| {
            let group = group_of(page);
            let heading = group.filter(|_| group != last);
            last = group;
            (page, heading)
        })
        .collect()
}

/// The page the headset shows, kept between its passes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pages {
    /// The Preferences page chosen in the list ([`prefs::PAGES`]); the first shown where it is not
    /// one of them.
    chosen: usize,
    /// The Controller inputs view shows in place of the pages ([`crate::vr_inputs`]).
    inputs: bool,
    /// The reference view shows in place of the pages ([`crate::vr_pictures`]), and which of the
    /// design's pictures it shows (its place among those shown).
    reference: bool,
    picture: usize,
    /// The context menu shows in place of everything else ([`crate::vr_context_menu`]).
    context: bool,
    /// The Control layout view shows in place of the pages ([`crate::vr_control_layout`]).
    layout: bool,
    /// The file window shows in place of the pages ([`crate::vr_files`]), while a file picker's
    /// request waits for it.
    files: bool,
}

impl Pages {
    /// Show the context menu in place of what the window shows; what it showed is kept.
    pub fn show_context(&mut self) {
        self.context = true;
    }

    /// Back from the context menu to what the window showed.
    pub fn close_context(&mut self) {
        self.context = false;
    }

    /// Whether the context menu shows.
    pub fn context_shown(&self) -> bool {
        self.context
    }

    /// Show the Controller inputs view in place of the pages.
    pub fn show_inputs(&mut self) {
        (self.inputs, self.layout) = (true, false);
    }

    /// Show the Control layout view in place of the pages.
    pub fn show_layout(&mut self) {
        (self.layout, self.inputs, self.reference) = (true, false, false);
    }

    /// Back from the Control layout view to the pages, as they were.
    pub fn close_layout(&mut self) {
        self.layout = false;
    }

    /// Whether the Control layout view shows (the context menu and the file window show over it).
    pub fn layout_shown(&self) -> bool {
        self.layout && !self.context && !self.files
    }

    /// Show the file window in place of what the window shows; what it showed is kept.
    pub fn show_files(&mut self) {
        self.files = true;
    }

    /// Back from the file window to what the window showed.
    pub fn close_files(&mut self) {
        self.files = false;
    }

    /// Back from the Controller inputs view to the pages, as they were.
    pub fn close_inputs(&mut self) {
        self.inputs = false;
    }

    /// Show the reference view in place of the pages.
    pub fn show_reference(&mut self) {
        (self.reference, self.inputs, self.layout) = (true, false, false);
    }

    /// Back from the reference view to the pages, as they were.
    pub fn close_reference(&mut self) {
        self.reference = false;
    }

    /// Whether the reference view shows (the file window shows over it).
    pub fn reference_shown(&self) -> bool {
        self.reference && !self.files
    }

    /// Which of the pictures shown the reference view shows (its place among them), and that
    /// place changed.
    pub fn picture(&self) -> usize {
        self.picture
    }

    pub fn choose_picture(&mut self, picture: usize) {
        self.picture = picture;
    }

    /// The page shown: the one chosen, while the headset shows it, else the first it shows.
    pub fn shown(&self) -> usize {
        let shown = pages();
        if shown.contains(&self.chosen) { self.chosen } else { shown.first().copied().unwrap_or(prefs::PAGE_GENERAL) }
    }

    /// Show `page` (a Preferences page): one the headset leaves out shows the first instead.
    pub fn choose(&mut self, page: usize) {
        self.chosen = page;
    }
}

/// The window's content into `ui` (of the headset's context, the whole window): its title, the
/// page list with Restore Defaults for the page shown under it, and the page. The window is
/// closed, moved and resized by the controls under it (`vr-ui`'s `window_frame`), as a headset's
/// own windows are.
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui, pages: &mut Pages) {
    // The pages' value fields read SolidCraft's expressions here as on the desktop.
    crate::params_dialog::install_expressions(ui.ctx());
    // The left controller's menu button shows the context menu here.
    if pages.context {
        crate::vr_context_menu::show(app, ui);
        return;
    }
    // A file picker's request (Open, Save As, an export, Insert Mesh) shows the file window here
    // until it is answered.
    if pages.files {
        crate::vr_files::show(app, ui);
        return;
    }
    // Controller inputs… (Preferences › XR › VR › Controllers) shows the controllers' inputs here.
    if pages.inputs {
        crate::vr_inputs::show(app, ui, pages);
        return;
    }
    // Control layout (under the page list) shows what the controllers' inputs do here.
    if pages.layout {
        crate::vr_control_layout::show(app, ui, pages);
        return;
    }
    // The reference view (the belt's File › Picture, and Reference view) shows a picture of the
    // design with the model's outline flat on it.
    if pages.reference {
        crate::vr_pictures::show(app, ui, pages);
        return;
    }
    let t = Tokens::get();
    let rect = ui.max_rect();
    let title = rect.with_max_y(rect.top() + t.control_height + t.space_8);
    title_bar(app, ui, title.shrink2(vec2(t.space_8, t.space_4)));
    ui.painter().hline(rect.x_range(), title.bottom(), egui::Stroke::new(1.0, t.dialog_rule));
    let body = rect.with_min_y(title.bottom() + 0.5);
    let list = body.with_max_x(body.left() + LIST.min(body.width() * 0.5));
    // The list's ground, rounded at the window's bottom left corner as its frame is.
    let corner = egui::CornerRadius { nw: 0, ne: 0, sw: t.radius_xl, se: 0 };
    ui.painter().rect_filled(list.with_min_x(list.left() + 1.0).with_max_y(list.bottom() - 1.0), corner, t.dialog_footer);
    ui.painter().vline(list.right(), list.y_range(), egui::Stroke::new(1.0, t.dialog_rule));
    let shown = pages.shown();
    let restore = page_list(ui, list, shown, pages);
    let content = body.with_min_x(list.right()).shrink2(vec2(t.space_16, t.space_8));
    page(app, ui, content, shown);
    if restore && let Some(host) = prefs::host_page(shown) {
        (host.defaults)(app);
    }
}

/// The title: the settings icon and the window's name.
fn title_bar(app: &SolveApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let t = Tokens::get();
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let (icon, _) = bar.allocate_exact_size(vec2(t.space_16, t.space_16), Sense::hover());
    crate::ui_kit::icons::paint_ink(bar.painter(), icon, "settings", t.form_ink);
    bar.add_space(t.space_8);
    bar.label(egui::RichText::new(app.tr("vr.belt_options")).font(crate::ui_kit::type_face::semibold(t.font_label)).color(t.form_ink));
}

/// The page list in `rect`, `shown` lit, a click on a row choosing its page; at its foot Control
/// layout (the view of what the controllers' inputs do, `vr_control_layout`) and Restore
/// Defaults. Whether Restore Defaults was pressed.
fn page_list(ui: &mut egui::Ui, rect: egui::Rect, shown: usize, pages: &mut Pages) -> bool {
    let t = Tokens::get();
    let inner = rect.shrink2(vec2(t.space_8, t.space_8));
    let foot = 2.0 * t.control_height + t.space_8 + t.space_4;
    let rows = inner.with_max_y((inner.bottom() - foot).max(inner.top()));
    let mut list = ui.new_child(egui::UiBuilder::new().id_salt("sc_vr_options_list").max_rect(rows).layout(egui::Layout::top_down(egui::Align::Min)));
    list.set_clip_rect(rows);
    egui::ScrollArea::vertical().id_salt("sc_vr_options_list").auto_shrink([false, false]).show(&mut list, |ui| {
        ui.spacing_mut().item_spacing.y = t.space_2;
        for (page, heading) in listed() {
            let Some(host) = prefs::host_page(page) else { continue };
            if let Some(group) = heading {
                ui.add_space(t.space_4);
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), t.space_16 + t.space_4), Sense::hover());
                let words = solidcraft_ui_text::tr(group).to_uppercase();
                let font = crate::ui_kit::type_face::semibold(t.font_small);
                ui.painter_at(rect).text(rect.left_center() + vec2(t.space_8, 0.0), egui::Align2::LEFT_CENTER, words, font, t.form_dim);
            }
            let label = solidcraft_ui_text::tr(host.label);
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), t.control_height + t.space_2), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, page == shown, label));
            let name = prefs::PAGES.get(page).copied().unwrap_or_default();
            crate::scenario::publish_target(&format!("vr_options:page:{name}"), rect);
            if response.clicked() {
                pages.choose(page);
            }
            let on = page == shown;
            if on || response.hovered() {
                ui.painter().rect_filled(rect, t.control_radius, if on { t.selected_bg } else { t.hover });
            }
            let ink = if on { t.form_primary } else { t.form_ink };
            let icon = egui::Rect::from_center_size(egui::pos2(rect.left() + t.space_8 + t.space_8, rect.center().y), vec2(t.space_16, t.space_16));
            match host.icon {
                crate::ui_kit::Icon::Kit(name) => crate::ui_kit::icons::paint_ink(ui.painter(), icon, name, if on { ink } else { t.form_dim }),
                other => other.paint(ui.painter(), icon, 1.0),
            }
            let font = if on { crate::ui_kit::type_face::semibold(t.font_label) } else { egui::FontId::proportional(t.font_label) };
            ui.painter_at(rect).text(egui::pos2(icon.right() + t.space_8, rect.center().y), egui::Align2::LEFT_CENTER, label, font, ink);
        }
    });
    let foot = egui::Rect::from_min_max(egui::pos2(inner.left(), rows.bottom() + t.space_8), inner.max);
    let mut footer =
        ui.new_child(egui::UiBuilder::new().id_salt("sc_vr_options_foot").max_rect(foot).layout(egui::Layout::top_down(egui::Align::Min)));
    footer.set_clip_rect(foot);
    footer.spacing_mut().item_spacing.y = t.space_4;
    let layout = crate::ui_kit::button(&mut footer, solidcraft_ui_text::tr("vr.layout_open"), crate::ui_kit::Button::Normal);
    crate::scenario::publish_target("vr_options:control_layout", layout.rect);
    if layout.clicked() {
        pages.show_layout();
    }
    let button = crate::ui_kit::button(&mut footer, solidcraft_ui_text::tr("prefs.restore_page_defaults"), crate::ui_kit::Button::Normal);
    crate::scenario::publish_target("vr_options:defaults", button.rect);
    button.clicked()
}

/// Preferences page `shown` in `rect`, scrolled on its own, drawn by the Preferences window's own
/// page, with the note that settings are managed above it where they are. What its settings
/// changed that the app takes up only after the window's pages drew is taken up after it, as the
/// desktop window does.
fn page(app: &mut SolveApp, ui: &mut egui::Ui, rect: egui::Rect, shown: usize) {
    let mut area =
        ui.new_child(egui::UiBuilder::new().id_salt(("sc_vr_options_page", shown)).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    area.set_clip_rect(rect);
    page_in(app, &mut area, shown);
}

/// Preferences page `shown` in what is left of `area`, as [`page`] draws it: the context menu
/// shows the XR page so, under its contexts.
pub(crate) fn page_in(app: &mut SolveApp, area: &mut egui::Ui, shown: usize) {
    let Some(host) = prefs::host_page(shown) else { return };
    let before = app.preferences.clone();
    egui::ScrollArea::vertical().id_salt(("sc_vr_options_page", shown)).auto_shrink([false, false]).show(area, |ui| {
        crate::policy::note(app, ui, "vr_options:managed");
        // The Preferences window's own pass over a page, with nothing searched for.
        let _search = crate::ui_kit::settings_search::begin(ui, "", "vr_options");
        crate::ui_kit::settings_search::begin_page(ui, shown, solidcraft_ui_text::tr(host.label));
        (host.draw)(ui, app);
    });
    prefs::settings_edited(app, &before);
}
