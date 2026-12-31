//! The signs in the room (what a ray points at, what a hand did, the stick's labels, the belt's
//! bubbles and the menus' cards): the words painted by egui, in the app's fonts and the colours given, into a picture of
//! their own, which the frame then shows as a small board in the room.

use egui_wgpu::{self, wgpu};

/// A sign's picture in pixels: wide enough for a long part name at [`FONT_SIZE`], tall enough
/// for [`SIGN_LINES`] lines (a short sign uses the middle).
pub const SIGN_PX: [u32; 2] = [1024, 256];

/// How many lines a sign's words may take before they are cut short.
const SIGN_LINES: usize = 3;

/// How many times one line's height a sign's picture is: a board said to be `h` tall is drawn
/// this many times `h`, so its one line keeps the size asked for.
pub const SIGN_LINE_SHARE: f64 = 2.0;

/// A belt bubble's picture in pixels: the desktop radial menu's slot, scaled up.
pub const BUBBLE_PX: [u32; 2] = [320, 224];

/// A tool arc item's picture in pixels: square, its icon in the middle [`ARC_ICON_SHARE`] of it,
/// with room around for its ring while the arc is arranged.
pub const ARC_ICON_PX: [u32; 2] = [256, 256];

/// How much of a tool arc item's picture its icon fills across: the item's size (the arc's
/// `CARD_SIZE` times its scale) is the icon's, so its picture is this much smaller than it.
pub const ARC_ICON_SHARE: f64 = 0.75;

/// The icon of a tool arc item drawn in 3D (the sculpted icons, `arc_icons`): nothing is painted
/// in its place, only its ring and dot while the arc is arranged. Not an icon's name.
pub const MODEL_ICON: &str = "\u{1}3d";

/// The icon of the tool arc's "+": a plus in a thin wire cube, drawn here. Not an icon's name.
pub const PLUS_ICON: &str = "\u{1}plus";

/// The hovered name's picture in pixels: one line, wide.
pub const LABEL_PX: [u32; 2] = [1024, 128];

/// The hovered name's letters in its picture (pixels, the font's size).
pub const LABEL_FONT: f32 = 56.0;

/// A room window's move bar's picture in pixels ([`Look::WindowBar`]): as wide for its height as
/// the bar's board (`window_frame`).
pub const WINDOW_BAR_PX: [u32; 2] = [512, 64];

/// A row of a room window's More menu in pixels ([`Look::MenuRow`]).
pub const MENU_ROW_PX: [u32; 2] = [512, 96];

/// A row of the Browser menu's list in pixels ([`Look::BrowserRow`]): as wide for its height as
/// the menu stands it (`browser_menu::ROW_ASPECT`).
pub const BROWSER_ROW_PX: [u32; 2] = [640, 96];

/// A button of a Browser menu row in pixels ([`Look::BrowserAction`]): square.
pub const BROWSER_ACTION_PX: [u32; 2] = [128, 128];

/// The Browser menu's mark where its list holds more rows, in pixels ([`Look::BrowserMore`]).
pub const BROWSER_MORE_PX: [u32; 2] = [128, 64];

/// The white of a room window's controls at rest (`window_frame`): a little short of white, as
/// the screen shows it multiplied by alpha; lit, they are white.
const CONTROL_REST: egui::Color32 = egui::Color32::from_rgba_premultiplied(225, 225, 228, 235);

/// The dark of the glyph on a lit window dot.
const CONTROL_GLYPH: egui::Color32 = egui::Color32::from_rgb(24, 24, 28);

/// What a picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// A board with words on one line.
    Sign,
    /// A belt bubble, drawn as a slot of SolidCraft's radial menu: the dialog's body and border,
    /// its icon in colour, its words small beneath (the icon alone where it has none, the words
    /// alone where there is no icon); `lit` (marked, open or current) in the tab's accent; one
    /// that cannot be taken at `fade` percent opacity (100: not faded).
    Bubble { icon: Option<&'static str>, lit: bool, fade: u8 },
    /// An item of the tool arc: its icon alone, no background ([`MODEL_ICON`]: drawn in 3D, so
    /// nothing; [`PLUS_ICON`]: the "+"; none: its words, outlined, as Reset's), at `fade` percent
    /// opacity (100: not faded). While the arc is arranged its `ring` in the accent around it and,
    /// where `home` (the tool the arc opens on), a dot in the accent at the ring's top left.
    ArcIcon { icon: Option<&'static str>, fade: u8, ring: Ring, home: bool },
    /// An icon alone in one ink, no background, at `fade` percent opacity (the relations on the
    /// sketch, `relation_row`): the board's ink, or with `lighten` the VR accent that many
    /// percent of the way to white; nothing where it has no icon.
    InkIcon { icon: Option<&'static str>, fade: u8, lighten: Option<u8> },
    /// The microphone among the relations on the sketch (`relation_row`): no background, in the
    /// VR accent `lighten` percent of the way to white, at `fade` percent opacity; its head's
    /// four bars lit from the bottom as far as its `level` goes (of [`ROW_MIC_LEVELS`]).
    RowMic { level: u8, fade: u8, lighten: u8 },
    /// A name in the middle of its picture, white words outlined dark, no background, at `fade`
    /// percent opacity (the name of the tool just picked, on the surface it draws on).
    FadedName { fade: u8 },
    /// The name of what the hand is on, at the controller: white words outlined dark, no
    /// background, on one line ending at the picture's right edge (`right`) or starting at its left.
    Label { right: bool },
    /// [`Look::Label`] at `fade` percent opacity (100: not faded): the Origin widget's plane names,
    /// fading in as the planes open and out when too small to read; its letters in `ink` (sRGB;
    /// white for the names, the axis's colour for the widget's X, Y and Z).
    FadedLabel { right: bool, fade: u8, ink: [u8; 3] },
    /// A name with no box behind it (the relation row's): as [`Look::Label`], its words in the
    /// picture's middle.
    Name,
    /// A picture drawn elsewhere (the Browser's window), `size` pixels.
    Picture { size: [u32; 2] },
    /// A joint's glyph, as the window draws it.
    Joint { badge: solidcraft_ui_egui::vr_pick::JointBadge },
    /// A sketch relation's glyph, as the window draws it (`vr_sketch_edit::paint_glyph`).
    Glyph { glyph: solidcraft_ui_egui::vr_sketch_edit::Glyph },
    /// A tool's icon alone on an opaque board (the drawing tool the right stick picks, over the
    /// stick); its words where it has no icon.
    Tool { icon: Option<&'static str> },
    /// A room window's move bar (`window_frame`): a long thin white pill, thicker and brighter
    /// while a ray is on it (`lit`).
    WindowBar { lit: bool },
    /// A dot beside a room window's move bar (`window_frame`): a small white dot that, as a ray
    /// comes onto it, grows into its glyph: three dots (`more`) or an X. `grown` of
    /// [`DOT_STEPS`]: 0 at rest, all of them with the ray on it, between while it grows or
    /// shrinks.
    WindowDot { more: bool, grown: u8 },
    /// The resize handle at a room window's corner (`window_frame`): a white curved line round
    /// the corner, `corner` 0 to 3 (top left, top right, bottom right, bottom left).
    WindowCorner { corner: u8 },
    /// A row of a room window's More menu (`window_frame`): its words on its fill.
    MenuRow,
    /// A row of the Browser menu (`browser_menu`): an item on the dialog's body, its `icon` at
    /// its left, then its words, and at its right its `eye` (open while it is shown, struck
    /// through while it is hidden; none where it has no eye). `lit` (the one the hand is on) in
    /// the VR accent; `picked` (selected in the design) with a bar in the accent down its left
    /// edge; at `fade` percent opacity (100: not faded; less for one hidden or suppressed, and
    /// for the rows out of focus while the hand is on another's buttons).
    BrowserRow { icon: Option<&'static str>, eye: Option<bool>, lit: bool, picked: bool, fade: u8 },
    /// A button of a Browser menu row (`browser_menu`): its `icon` alone on a small tile of the
    /// dialog's body; `lit` (the one the hand is on) in the VR accent.
    BrowserAction { icon: &'static str, lit: bool },
    /// An empty place of a Browser menu row's table of buttons (`browser_menu`): the row has no
    /// button in that column. The tile and the column's `icon` at `fade` percent opacity, so it
    /// reads as nothing there; `lit` (the hand is on it) with the accent's border, as faint.
    BrowserSpot { icon: &'static str, lit: bool, fade: u8 },
    /// The mark over (`up`) or under the Browser menu's list where it holds more rows: a small
    /// white arrowhead outlined dark, as the hovered name's words are.
    BrowserMore { up: bool },
    /// A hold's progress (the tool picker's tile held to choose it): a faint circle, and an arc
    /// in the accent from its top clockwise, `steps` of [`PROGRESS_STEPS`] round.
    Progress { steps: u8 },
    /// The Browser menu's rollback bar (`browser_menu`): a thin line in the accent across a row's
    /// picture, thicker while the hand is on it (`lit`).
    RollbackBar { lit: bool },
    /// The rollback bar's circle: a filled dot in the accent, ringed white while the hand is on it
    /// (`lit`).
    RollbackDot { lit: bool },
    /// A popup's background (the tool picker's window): a dark rounded rectangle, `alpha` of 255
    /// opaque, `ratio_tenths` tenths as wide as tall (narrower than tall too), its corners round
    /// at any shape.
    Popup { ratio_tenths: u32, alpha: u8 },
    /// The card of a tool called by its name (`tool_card`): on a popup's dark ground the board's
    /// first line as its title and the words after it under that, on at most `lines` lines
    /// ([`card_lines`]).
    ToolCard { lines: u8 },
    /// A light popup's background (the relation list at the laser, `relation_popup`): a rounded
    /// rectangle in the board's fill, `alpha` of 255 opaque, shaped as [`Look::Popup`]. With a
    /// `feather` (percent of its shorter side, to 45) that much of it fades out at every edge,
    /// and along its length it grows fainter from its middle to `ends` percent of that near its
    /// two ends (100: the same all along) (the relations on the sketch, `relation_row`).
    Ground { ratio_tenths: u32, alpha: u8, feather: u8, ends: u8 },
    /// A tab of the tool picker: its name on one line, its letters `text_share` percent of the
    /// picture's height; the shown one (`lit`) on a pill of the accent's tint, the others plain
    /// white words (brighter where the ray is, `hovered`). `ratio_tenths` as for [`Look::Popup`].
    /// At `fade` percent opacity (one cut by the end of its scrolled row).
    PickerTab { lit: bool, hovered: bool, ratio_tenths: u32, text_share: u8, fade: u8 },
    /// A tool's name under its icon in the tool picker: no background, centred, white (the accent
    /// where the ray is: `lit`), on one line where it fits, at most two (words kept whole), at
    /// `fade` percent opacity.
    TileName { lit: bool, fade: u8 },
    /// The belt's shape (`belt`), in a picture `ratio_tenths` tenths as wide as tall: opened
    /// `morph` of 32 from its resting circle (`disc` thousandths of the picture's height across)
    /// into its bar (as wide as the picture, `bar` thousandths tall), its bubbles `bubble`
    /// thousandths. Resting, a ring round the circle shows the work under way (`ring`: 0 none, a
    /// quiet glyph in the middle; 1 to 101 that percent less one, the arc from the top clockwise,
    /// the board's words in the middle; 102 to 125 a sweep without a number, at that step less 102
    /// of 24 round). Under it the handle row, round the circle's bottom while resting, straight
    /// under the bar once open: the handle (`handle_lit`) and left of it the lock (`lock`: 0 a dot,
    /// 1 a dot in the accent (locked), 2 the open lock, 3 the closed one: a ray is on it).
    /// The ring (its track, its arc and its number) is `ring_fade` of 10 faded in, the glyph the
    /// rest of the way: no track at all at 0.
    /// While the microphone is open (`mic` over 0: one more than its level, of
    /// [`MIC_LEVELS`]) the resting circle shows a microphone in the glyph's place, its head in
    /// four bars that light from the bottom with the level; the board's words (what is being
    /// said, three dots before any) stand in a box across the circle's lower quarter, as wide as
    /// they are, and the handle row is straight under that box. It gets there in `mic_in` of
    /// [`MIC_STEPS`] steps, and goes back the same way: the glyph's three lines become the four
    /// bars (the middle one two of them) while the rest of the microphone comes in, the box
    /// starts as a dot, grows into a circle and widens to its words, and the handle row
    /// straightens.
    BeltShape { ratio_tenths: u32, disc: u16, bar: u16, bubble: u16, morph: u8, ring: u8, ring_fade: u8, handle_lit: bool, lock: u8, mic: u8, mic_in: u8 },
    /// The open belt's progress strip: the work's name (the board's words) over a bar `percent`
    /// full (255: the work does not count its steps, and a short piece sweeps across, at `sweep`
    /// of 24).
    BusyStrip { percent: u8, sweep: u8 },
}

/// A picture `ratio_tenths` tenths as wide as tall, its longer side `long` pixels (the shorter at
/// least 16).
fn shaped(ratio_tenths: u32, long: u32) -> [u32; 2] {
    let r = f64::from(ratio_tenths.clamp(1, 200)) / 10.0;
    if r >= 1.0 { [long, ((f64::from(long) / r).round() as u32).max(16)] } else { [((f64::from(long) * r).round() as u32).max(16), long] }
}

/// A called tool's card ([`Look::ToolCard`]) in pixels: its width, the room round its words and
/// between the title and them, the title's and the words' font sizes, and how tall a line of either
/// is in its font's sizes.
const CARD_PX: u32 = 1024;
const CARD_PAD: f32 = 52.0;
const CARD_GAP: f32 = 14.0;
const CARD_TITLE: f32 = 68.0;
const CARD_FONT: f32 = 42.0;
const CARD_ROW: f32 = 1.3;

/// The most lines of words under a called tool's name.
const CARD_LINES: u8 = 5;

/// How many lines of a called tool's card `words` take, at most [`CARD_LINES`]; 0 with none. An
/// estimate, before they are laid out: a letter is about half as wide as its font is tall, one of
/// Chinese, Japanese or Korean as wide.
pub fn card_lines(words: &str) -> u8 {
    let wide: f32 = words.chars().take(1000).map(|c| if c >= '\u{2e80}' { 1.0 } else { 0.52 }).sum();
    // Lines end at a word: about a twentieth of each stays empty.
    let line = (CARD_PX as f32 - CARD_PAD * 2.0) / CARD_FONT * 0.95;
    (wide / line).ceil().clamp(0.0, f32::from(CARD_LINES)) as u8
}

/// How many steps a hold's ring ([`Look::Progress`]) fills in: each is a picture painted again.
pub const PROGRESS_STEPS: u8 = 24;

impl Look {
    /// The picture's size in pixels.
    pub fn size(self) -> [u32; 2] {
        match self {
            Look::Sign => SIGN_PX,
            Look::Bubble { .. } => BUBBLE_PX,
            Look::ArcIcon { .. } | Look::InkIcon { .. } | Look::RowMic { .. } => ARC_ICON_PX,
            Look::Label { .. } | Look::FadedLabel { .. } | Look::FadedName { .. } | Look::Name => LABEL_PX,
            Look::Picture { size } => size,
            Look::Joint { .. } | Look::Glyph { .. } | Look::Tool { .. } => [128, 128],
            Look::WindowBar { .. } => WINDOW_BAR_PX,
            Look::WindowDot { .. } | Look::WindowCorner { .. } => [128, 128],
            Look::MenuRow => MENU_ROW_PX,
            Look::BrowserRow { .. } => BROWSER_ROW_PX,
            Look::BrowserAction { .. } | Look::BrowserSpot { .. } => BROWSER_ACTION_PX,
            Look::BrowserMore { .. } => BROWSER_MORE_PX,
            Look::Progress { .. } | Look::RollbackDot { .. } => [128, 128],
            Look::RollbackBar { .. } => BROWSER_ROW_PX,
            Look::Popup { ratio_tenths, .. } | Look::Ground { ratio_tenths, .. } => shaped(ratio_tenths, 512),
            Look::ToolCard { lines } => {
                let words = f32::from(lines.min(CARD_LINES));
                let tall = CARD_PAD * 2.0 + CARD_TITLE * CARD_ROW + if words > 0.0 { CARD_GAP + words * CARD_FONT * CARD_ROW } else { 0.0 };
                [CARD_PX, tall.ceil() as u32]
            }
            // 96 pixels tall, as wide as its shape.
            Look::PickerTab { ratio_tenths, .. } => [(ratio_tenths.clamp(1, 160) * 96 / 10).clamp(24, 1536), 96],
            Look::TileName { .. } => [384, 128],
            Look::BeltShape { ratio_tenths, .. } => [(ratio_tenths.clamp(10, 80) * 256 / 10).min(2048), 256],
            Look::BusyStrip { .. } => [768, 96],
        }
    }
}

/// The ring round a tool arc item while the arc is arranged ([`Look::ArcIcon`]): a thin frame in
/// the accent, no fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ring {
    /// None (the arc not arranged, or Reset).
    None,
    /// An item of the arranged arc: about 1.4 mm wide at a row item's size.
    Thin,
    /// The item the hand is on or carries: [`RING_WIDE`] times as wide, the accent deeper.
    Wide,
    /// While the arc is not arranged, the item the hand is on, highlighted: a frame in the accent
    /// (no fill), this many [`GLOW_STEPS`] strong (eased in and out as the hand moves through).
    Glow(u8),
}

/// How many steps a highlight ([`Ring::Glow`]) eases through: each step is a picture painted
/// again, so a few are enough.
pub const GLOW_STEPS: u8 = 8;

/// A thin ring's width in an item's picture (pixels): 1.4 mm on a row item at rest.
const RING_PX: f32 = 6.0;

/// How much wider the ring of the item the hand is on or carries is.
const RING_WIDE: f32 = 1.7;

/// How much of the accent the deeper ring keeps (the rest darkened away).
const RING_DEEP: f32 = 0.65;

/// Reset's words in its item's picture (pixels): about 14 mm on a row item.
const RESET_FONT: f32 = 60.0;

/// How thick the dark outline round light words is, in their font's sizes.
const OUTLINE_SHARE: f32 = 0.09;

/// The dark of the outline round light words.
const OUTLINE_INK: egui::Color32 = egui::Color32::from_rgb(13, 13, 15);

/// A hovered name longer than this many characters is cut short with an ellipsis.
pub(crate) const LABEL_CHARS: usize = 48;

/// The picture's format: colours as the screen shows them, multiplied by alpha (what egui draws
/// into a format that is not sRGB). The frame's shader turns them into linear light.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The name's size in the picture (pixels).
const FONT_SIZE: f32 = 64.0;

/// A sign's words longer than this many characters are cut short with an ellipsis (they also
/// wrap, and are cut at the end of the last line that fits).
const MAX_CHARS: usize = 160;

/// Paints signs on the window's device, with an egui context of its own (the window's is in the
/// middle of its frame when the headset's runs).
pub struct Painter {
    ctx: egui::Context,
    renderer: egui_wgpu::Renderer,
    /// The app's fonts last copied, by their fingerprint ([`fonts_fingerprint`]): another
    /// language or interface font brings other faces.
    fonts_for: Option<u64>,
}

/// A fingerprint of the window's fonts (`definitions`): which faces each family takes, in order,
/// and which font data each name holds (by identity and length, not by reading every byte). The
/// same definitions give the same number; another face, family order or font file another one.
/// Cheap enough for every frame: the fonts are compared, never copied, until they change.
pub fn fonts_fingerprint(definitions: &egui::FontDefinitions) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (name, data) in &definitions.font_data {
        name.hash(&mut h);
        // A new font (or its tweak) is a new entry. The copy a painter keeps holds the old one,
        // so no new font can take its place in memory while it is compared with.
        (std::sync::Arc::as_ptr(data) as usize).hash(&mut h);
        AsRef::<[u8]>::as_ref(&*data.font).len().hash(&mut h);
        data.index.hash(&mut h);
    }
    for (family, faces) in &definitions.families {
        family.hash(&mut h);
        faces.hash(&mut h);
    }
    h.finish()
}

/// Tells when the theme's colours change: a generation that goes up each time the theme's
/// tokens are not the ones seen last (light or dark, a custom theme, the colour vision mode, a
/// tab's palette). Signs and the Browser's window painted in one generation are painted again in
/// the next.
#[derive(Default)]
pub struct ThemeWatch {
    last: Option<solidcraft_theme::Tokens>,
    generation: u64,
}

impl ThemeWatch {
    /// The generation of the theme whose tokens are `now`.
    pub fn generation(&mut self, now: solidcraft_theme::Tokens) -> u64 {
        if self.last.as_ref() != Some(&now) {
            if self.last.is_some() {
                self.generation = self.generation.wrapping_add(1);
            }
            self.last = Some(now);
        }
        self.generation
    }
}

impl Painter {
    /// A painter for the window's device.
    pub fn new(device: &wgpu::Device) -> Painter {
        Painter { ctx: egui::Context::default(), renderer: egui_wgpu::Renderer::new(device, FORMAT, Default::default()), fonts_for: None }
    }

    /// `text` painted as `look` says in `ink` on `fill`, in the fonts `app` (the window's context)
    /// has now, `fonts` their fingerprint ([`fonts_fingerprint`]), a bubble's highlights in
    /// `accent` (the VR accent). The picture is [`Look::size`], transparent around the board.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        rs: &egui_wgpu::RenderState,
        app: &egui::Context,
        fonts: u64,
        text: &str,
        fill: egui::Color32,
        ink: egui::Color32,
        look: Look,
        accent: solidcraft_theme::TabAccent,
    ) -> wgpu::TextureView {
        let [w, h] = look.size();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32));
        let input = || egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        if self.fonts_for != Some(fonts) {
            // New fonts take effect from the next pass: one empty pass first, its font picture
            // uploaded like any other.
            self.ctx.set_fonts(app.fonts(|f| f.definitions().clone()));
            let mut out = self.ctx.run_ui(input(), |_| {});
            self.upload(rs, &out.textures_delta);
            self.free(&out.textures_delta);
            out.textures_delta.clear();
            self.fonts_for = Some(fonts);
        }
        let mut out = self.ctx.run_ui(input(), |ui| {
            let painter = ui.painter();
            match look {
                Look::Sign => {
                    // Wrapped to the picture's width, at most SIGN_LINES lines, the board around
                    // the words in the picture's middle.
                    let pad = egui::vec2(FONT_SIZE * 0.45, FONT_SIZE * 0.2);
                    let galley = painter.layout_job(wrapped(&short(text, MAX_CHARS), FONT_SIZE, ink, w as f32 - pad.x * 2.0, SIGN_LINES));
                    let board = egui::Rect::from_center_size(screen.center(), (galley.size() + pad * 2.0).min(screen.size()));
                    painter.rect_filled(board, (FONT_SIZE + pad.y * 2.0) * 0.3, fill);
                    painter.galley(board.min + pad, galley, ink);
                }
                Look::Picture { .. } => {}
                Look::Joint { badge } => solidcraft_ui_egui::vr_pick::paint_joint(painter, screen, badge),
                Look::Glyph { glyph } => solidcraft_ui_egui::vr_sketch_edit::paint_glyph(painter, screen, &glyph),
                Look::Tool { icon } => {
                    let t = solidcraft_theme::Tokens::get();
                    let scale = h as f32 / (t.space_24 * 2.0);
                    let stroke = egui::Stroke::new(scale * 1.5, t.dialog_border);
                    let board = screen.shrink(stroke.width);
                    painter.rect(board, f32::from(t.radius_xl) * scale, fill, stroke, egui::StrokeKind::Inside);
                    let inside = board.shrink(h as f32 * 0.14);
                    match icon {
                        Some(name) => {
                            solidcraft_ui_egui::ui_kit::icons::paint_accented(
                                painter,
                                inside,
                                name,
                                solidcraft_theme::TabAccent::current_icon_accent(app),
                                1.0,
                            );
                        }
                        None => {
                            let galley = painter.layout_job(wrapped(&short(text, LABEL_CHARS), h as f32 * 0.2, ink, inside.width(), 2));
                            painter.galley(inside.center() - galley.size() * 0.5, galley, ink);
                        }
                    }
                }
                Look::WindowBar { lit } => paint_window_bar(painter, screen, lit),
                Look::WindowDot { more, grown } => paint_window_dot(painter, screen, more, grown),
                Look::WindowCorner { corner } => paint_window_corner(painter, screen, corner),
                Look::MenuRow => {
                    let t = solidcraft_theme::Tokens::get();
                    let scale = h as f32 / (t.control_height * 1.6);
                    let stroke = egui::Stroke::new(scale, t.dialog_border);
                    painter.rect(screen.shrink(stroke.width), f32::from(t.radius_xl) * scale, fill, stroke, egui::StrokeKind::Inside);
                    let pad = h as f32 * 0.3;
                    let galley = painter.layout_job(wrapped(&short(text, LABEL_CHARS), h as f32 * 0.42, ink, w as f32 - pad * 2.0, 1));
                    painter.galley(egui::pos2(pad, (h as f32 - galley.size().y) * 0.5), galley, ink);
                }
                Look::BrowserRow { icon, eye, lit, picked, fade } => {
                    paint_browser_row(painter, app, screen, text, icon, eye, lit, picked, fade, accent)
                }
                Look::Progress { steps } => {
                    let t = solidcraft_theme::Tokens::get();
                    let side = h as f32;
                    let (c, r, width) = (screen.center(), side * 0.4, side * 0.1);
                    painter.circle_stroke(c, r, egui::Stroke::new(width, t.dialog_border));
                    let share = f32::from(steps.min(PROGRESS_STEPS)) / f32::from(PROGRESS_STEPS);
                    if share > 0.0 {
                        let n = (64.0 * share).ceil().max(2.0) as usize;
                        let points: Vec<egui::Pos2> = (0..=n)
                            .map(|k| {
                                let a = std::f32::consts::TAU * share * k as f32 / n as f32;
                                egui::pos2(c.x + r * a.sin(), c.y - r * a.cos())
                            })
                            .collect();
                        painter.add(egui::Shape::line(points, egui::Stroke::new(width, accent.color)));
                    }
                }
                Look::BeltShape { disc, bar, bubble, morph, ring, ring_fade, handle_lit, lock, mic, mic_in, .. } => {
                    let t = solidcraft_theme::Tokens::get();
                    let (wf, hf) = (w as f32, h as f32);
                    let size = |v: u16| f32::from(v) / 1000.0 * hf;
                    let (d, bar_h, b) = (size(disc), size(bar), size(bubble));
                    let e = f32::from(morph.min(32)) / 32.0;
                    let c = egui::pos2(wf * 0.5, d.max(bar_h) * 0.5);
                    // The shape: the circle widening into the bar's rounded box.
                    let (sw, sh) = (d + (wf - d) * e, d + (bar_h - d) * e);
                    let corner = d * 0.5 + (bar_h * 0.3 - d * 0.5) * e;
                    let rect = egui::Rect::from_center_size(c, egui::vec2(sw.max(1.0), sh.max(1.0)));
                    painter.rect(rect, corner, t.dialog_body, egui::Stroke::new(b * 0.03, t.dialog_border), egui::StrokeKind::Inside);
                    // Resting: the ring of the work under way, its number or a quiet glyph in the
                    // middle; fading out as it opens.
                    let open_fade = 1.0 - e;
                    // The open microphone has the circle's middle: no ring meanwhile. How far it
                    // has come in (eased), 0 with none.
                    let coming = if mic > 0 { f32::from(mic_in.min(MIC_STEPS)) / f32::from(MIC_STEPS) } else { 0.0 };
                    let coming = coming * coming * (3.0 - 2.0 * coming);
                    let shown = if mic > 0 { 0.0 } else { f32::from(ring_fade.min(10)) / 10.0 };
                    // The quiet glyph while no ring shows (crossfading with it), or the microphone
                    // it turns into.
                    if open_fade * (1.0 - shown) > 0.02 {
                        if mic > 0 {
                            let level = f32::from((mic - 1).min(MIC_LEVELS)) / f32::from(MIC_LEVELS);
                            paint_mic(painter, c, d, level, coming, t.form_dim.gamma_multiply(open_fade), t.form_ink.gamma_multiply(open_fade));
                        } else {
                            let ink = t.form_dim.gamma_multiply(open_fade * (1.0 - shown));
                            for k in [-1.0_f32, 0.0, 1.0] {
                                let y = c.y + k * d * 0.1;
                                painter.line_segment([egui::pos2(c.x - d * 0.14, y), egui::pos2(c.x + d * 0.14, y)], egui::Stroke::new(d * 0.035, ink));
                            }
                        }
                    }
                    // What is being said, in a box across the resting circle's lower quarter, in
                    // front of it: first a dot growing into a circle as tall as the box, then
                    // widening to its words, which come in last. Under it the handle row, straight.
                    let mut row_under = None;
                    if mic > 0 && e < 0.05 && coming > 0.0 {
                        let said = if text.trim().is_empty() { "…" } else { text };
                        let (tall, pad) = (d * MIC_BOX_HEIGHT, d * 0.16);
                        let most = (wf - 4.0 - pad * 2.0).max(1.0);
                        let (grown, widened) = ((coming / MIC_BOX_ROUND).min(1.0), ((coming - MIC_BOX_ROUND) / (1.0 - MIC_BOX_ROUND)).clamp(0.0, 1.0));
                        let inked = ((widened - 0.6) / 0.4).clamp(0.0, 1.0);
                        let ink = t.form_ink.gamma_multiply(inked);
                        let size = d * MIC_BOX_TEXT;
                        let mut galley = painter.layout_job(wrapped(said, size, ink, f32::INFINITY, 1));
                        // Words wider than the picture are set smaller, to fit.
                        if galley.size().x > most {
                            galley = painter.layout_job(wrapped(said, size * most / galley.size().x, ink, f32::INFINITY, 1));
                        }
                        let wide = (galley.size().x + pad * 2.0).clamp((d * MIC_BOX_LEAST).min(wf - 4.0), wf - 4.0);
                        let top = c.y + d * (0.5 - MIC_BOX_OVER);
                        let (wide_now, tall_now) = (tall * grown + (wide - tall) * widened, tall * grown);
                        let frame = egui::Rect::from_center_size(egui::pos2(c.x, top + tall * 0.5), egui::vec2(wide_now.max(1.0), tall_now.max(1.0)));
                        painter.rect(frame, tall_now * (0.5 - 0.08 * widened), t.dialog_body, egui::Stroke::new(b * 0.03, t.dialog_border), egui::StrokeKind::Inside);
                        if inked > 0.0 {
                            painter.galley(frame.center() - galley.size() * 0.5, galley, ink);
                        }
                        row_under = Some(((top + tall + b * crate::belt::HANDLE_BELOW as f32).min(hf - b * 0.08), coming));
                    }
                    let fade = open_fade * shown;
                    if fade > 0.02 {
                        let radius = d * 0.5 * 0.8;
                        let width = d * 0.08;
                        let track = egui::Color32::from_gray(110).gamma_multiply(fade);
                        painter.circle_stroke(c, radius, egui::Stroke::new(width, track));
                        let arc = |from: f32, to: f32| {
                            let n = ((to - from).abs() * 40.0).ceil().max(2.0) as usize;
                            let points: Vec<egui::Pos2> = (0..=n)
                                .map(|k| {
                                    let a = from + (to - from) * k as f32 / n as f32;
                                    egui::pos2(c.x + radius * a.sin(), c.y - radius * a.cos())
                                })
                                .collect();
                            let ink = egui::Color32::WHITE.gamma_multiply(fade);
                            painter.add(egui::Shape::line(points.clone(), egui::Stroke::new(width, ink)));
                            for end in [points.first(), points.last()].into_iter().flatten() {
                                painter.circle_filled(*end, width * 0.5, ink);
                            }
                        };
                        let tau = std::f32::consts::TAU;
                        match ring {
                            1..=101 => {
                                let share = f32::from(ring - 1) / 100.0;
                                if share > 0.0 {
                                    arc(0.0, tau * share);
                                }
                                let font = egui::FontId::proportional(d * 0.34);
                                painter.text(c, egui::Align2::CENTER_CENTER, text, font, egui::Color32::WHITE.gamma_multiply(fade));
                            }
                            102..=125 => {
                                let start = f32::from(ring - 102) / 24.0 * tau;
                                arc(start, start + tau * 0.25);
                            }
                            _ => {}
                        }
                    }
                    // The handle row: round the circle's bottom while resting, straight under the
                    // bar once open (`belt::row_point`, the same as where a ray finds them).
                    let at = |along: f32| {
                        let [x, y] = crate::belt::row_point(f64::from(along), f64::from(e), f64::from(d), f64::from(bar_h), f64::from(b));
                        let round = egui::pos2(c.x + x as f32, c.y - y as f32);
                        // Straightening under the words' box as the microphone comes in.
                        match row_under {
                            Some((under, coming)) => round + (egui::pos2(c.x + along, under) - round) * coming,
                            None => round,
                        }
                    };
                    let half = b * crate::belt::HANDLE_LENGTH as f32 * 0.5;
                    let pill: Vec<egui::Pos2> = (0..=16).map(|k| at(-half + 2.0 * half * k as f32 / 16.0)).collect();
                    let ink = if handle_lit { accent.color } else { t.form_dim };
                    let thick = b * 0.12;
                    painter.add(egui::Shape::line(pill.clone(), egui::Stroke::new(thick, ink)));
                    for end in [pill.first(), pill.last()].into_iter().flatten() {
                        painter.circle_filled(*end, thick * 0.5, ink);
                    }
                    // Left of it the lock: a dot, the lock itself while a ray is on it.
                    let spot = at(-b * crate::belt::LOCK_ALONG as f32);
                    match lock {
                        2 | 3 => {
                            let side = b * crate::belt::LOCK_SIZE as f32;
                            paint_lock(painter, egui::Rect::from_center_size(spot, egui::Vec2::splat(side)), lock == 3, accent.color);
                        }
                        _ => {
                            let dot = if lock == 1 { accent.color } else { t.form_dim };
                            painter.circle_filled(spot, b * 0.07, dot);
                        }
                    }
                }
                Look::BusyStrip { percent, sweep } => {
                    let t = solidcraft_theme::Tokens::get();
                    let (wf, hf) = (w as f32, h as f32);
                    painter.rect(screen.shrink(1.0), hf * 0.3, t.dialog_body, egui::Stroke::new(hf * 0.03, t.dialog_border), egui::StrokeKind::Inside);
                    let pad = hf * 0.25;
                    let galley = painter.layout_job(wrapped(&short(text, LABEL_CHARS), hf * 0.32, t.form_ink, wf - pad * 2.0, 1));
                    painter.galley(egui::pos2(pad, hf * 0.12), galley, t.form_ink);
                    let track = egui::Rect::from_min_max(egui::pos2(pad, hf * 0.62), egui::pos2(wf - pad, hf * 0.78));
                    painter.rect_filled(track, track.height() * 0.5, egui::Color32::from_gray(90));
                    let fill = if percent <= 100 {
                        let right = track.left() + track.width() * f32::from(percent) / 100.0;
                        egui::Rect::from_min_max(track.min, egui::pos2(right, track.bottom()))
                    } else {
                        let piece = track.width() * 0.25;
                        let left = track.left() + (track.width() - piece) * f32::from(sweep.min(24)) / 24.0;
                        egui::Rect::from_min_max(egui::pos2(left, track.top()), egui::pos2(left + piece, track.bottom()))
                    };
                    if fill.width() > 0.5 {
                        painter.rect_filled(fill, track.height() * 0.5, accent.color);
                    }
                }
                Look::Popup { alpha, .. } => {
                    // Rounded generously at any shape: a share of the shorter side.
                    let short = (w as f32).min(h as f32);
                    let a = f32::from(alpha) / 255.0;
                    let fill = egui::Color32::from_rgba_premultiplied((16.0 * a) as u8, (18.0 * a) as u8, (22.0 * a) as u8, alpha);
                    let edge = egui::Color32::from_rgba_premultiplied(40, 40, 44, 40);
                    painter.rect(screen.shrink(short * 0.004), short * 0.09, fill, egui::Stroke::new(short * 0.004, edge), egui::StrokeKind::Inside);
                }
                Look::ToolCard { lines } => {
                    let fill = egui::Color32::from_rgba_premultiplied(15, 17, 20, 238);
                    let edge = egui::Color32::from_rgba_premultiplied(40, 40, 44, 40);
                    painter.rect(screen.shrink(2.0), CARD_PAD * 0.8, fill, egui::Stroke::new(2.0, edge), egui::StrokeKind::Inside);
                    let (title, words) = text.split_once('\n').unwrap_or((text, ""));
                    let width = w as f32 - CARD_PAD * 2.0;
                    let title = painter.layout_job(wrapped(title, CARD_TITLE, egui::Color32::WHITE, width, 1));
                    painter.galley(egui::pos2(CARD_PAD, CARD_PAD), title, egui::Color32::WHITE);
                    if lines > 0 {
                        let ink = egui::Color32::from_gray(212);
                        let words = painter.layout_job(wrapped(words, CARD_FONT, ink, width, usize::from(lines.min(CARD_LINES))));
                        painter.galley(egui::pos2(CARD_PAD, CARD_PAD + CARD_TITLE * CARD_ROW + CARD_GAP), words, ink);
                    }
                }
                Look::Ground { alpha, feather, ends, .. } => {
                    let short = (w as f32).min(h as f32);
                    let ground = fill.gamma_multiply(f32::from(alpha) / 255.0);
                    if feather == 0 {
                        painter.rect_filled(screen.shrink(short * 0.004), short * 0.16, ground);
                    } else {
                        paint_feathered(painter, screen, short * f32::from(feather.min(45)) / 100.0, ground, f32::from(ends.min(100)) / 100.0);
                    }
                }
                Look::PickerTab { lit, hovered, text_share, fade, .. } => {
                    let mut painter = painter.clone();
                    painter.multiply_opacity(f32::from(fade.min(100)) / 100.0);
                    let height = h as f32;
                    let size = height * f32::from(text_share.clamp(10, 100)) / 100.0;
                    let ink = if lit {
                        accent.ink
                    } else if hovered {
                        egui::Color32::WHITE
                    } else {
                        egui::Color32::from_rgba_premultiplied(200, 200, 204, 220)
                    };
                    if lit {
                        painter.rect_filled(screen.shrink(height * 0.04), height * 0.5, accent.soft);
                    }
                    let pad = height * 0.3;
                    let natural = painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(size), ink).size().x;
                    let size = fit_size(natural, w as f32 - pad * 2.0, size);
                    let galley = painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(size), ink);
                    painter.galley(screen.center() - galley.size() * 0.5, galley, ink);
                }
                Look::TileName { lit, fade } => {
                    let mut faint = painter.clone();
                    faint.multiply_opacity(f32::from(fade.min(100)) / 100.0);
                    let ink = if lit { accent.color } else { egui::Color32::WHITE };
                    let (width, height) = (w as f32 * 0.96, h as f32);
                    let full = height * 0.4;
                    // One line where it fits, a little smaller before it breaks; else two lines,
                    // broken between words.
                    let natural = faint.layout_no_wrap(text.to_string(), egui::FontId::proportional(full), ink).size().x;
                    let galley = if natural <= width {
                        faint.layout_no_wrap(text.to_string(), egui::FontId::proportional(full), ink)
                    } else if natural * 0.85 <= width {
                        faint.layout_no_wrap(text.to_string(), egui::FontId::proportional(full * 0.85), ink)
                    } else {
                        let mut job = wrapped(text, full * 0.85, ink, width, 2);
                        job.halign = egui::Align::Center;
                        faint.layout_job(job)
                    };
                    let at = egui::pos2(screen.center().x - galley.size().x * 0.5, (height - galley.size().y) * 0.5);
                    let at = if galley.job.halign == egui::Align::Center { egui::pos2(screen.center().x, at.y) } else { at };
                    faint.galley(at, galley, ink);
                }
                Look::RollbackBar { lit } => {
                    let thick = h as f32 * if lit { 0.16 } else { 0.09 };
                    let y = screen.center().y;
                    let line = egui::Rect::from_min_max(egui::pos2(h as f32 * 0.1, y - thick * 0.5), egui::pos2(w as f32 - h as f32 * 0.1, y + thick * 0.5));
                    painter.rect_filled(line, thick * 0.5, accent.color);
                }
                Look::RollbackDot { lit } => {
                    let side = h as f32;
                    let r = side * 0.36;
                    painter.circle_filled(screen.center(), r, accent.color);
                    if lit {
                        painter.circle_stroke(screen.center(), r, egui::Stroke::new(side * 0.08, egui::Color32::WHITE));
                    }
                }
                Look::BrowserAction { icon, lit } => {
                    // A small tile as a row is drawn, its icon in the middle.
                    let t = solidcraft_theme::Tokens::get();
                    let side = h as f32;
                    let stroke = if lit { egui::Stroke::new(side * 0.06, accent.color) } else { egui::Stroke::new(side * 0.03, t.dialog_border) };
                    let fill = if lit { accent.soft } else { t.dialog_body };
                    painter.rect(screen.shrink(stroke.width), side * 0.22, fill, stroke, egui::StrokeKind::Inside);
                    let at = egui::Rect::from_center_size(screen.center(), egui::Vec2::splat(side * 0.62));
                    solidcraft_ui_egui::ui_kit::icons::paint_accented(painter, at, icon, solidcraft_theme::TabAccent::current_icon_accent(app), 1.0);
                }
                Look::BrowserSpot { icon, lit, fade } => {
                    // The same tile, all of it faint: nothing to press here.
                    let t = solidcraft_theme::Tokens::get();
                    let side = h as f32;
                    let mut faint = painter.clone();
                    faint.multiply_opacity(f32::from(fade.min(100)) / 100.0);
                    let stroke = egui::Stroke::new(side * 0.03, t.dialog_border);
                    faint.rect(screen.shrink(stroke.width), side * 0.22, t.dialog_body, stroke, egui::StrokeKind::Inside);
                    let at = egui::Rect::from_center_size(screen.center(), egui::Vec2::splat(side * 0.62));
                    solidcraft_ui_egui::ui_kit::icons::paint_accented(&faint, at, icon, solidcraft_theme::TabAccent::current_icon_accent(app), 1.0);
                    // The hand on it: the accent's border in full, so the highlight is seen.
                    if lit {
                        let border = egui::Stroke::new(side * 0.06, accent.color);
                        painter.rect_stroke(screen.shrink(border.width), side * 0.22, border, egui::StrokeKind::Inside);
                    }
                }
                Look::BrowserMore { up } => {
                    // An arrowhead pointing the way the rows go on.
                    let (c, reach, way) = (screen.center(), h as f32 * 0.3, if up { -1.0 } else { 1.0 });
                    let points =
                        vec![c + egui::vec2(-reach * 1.6, -way * reach), c + egui::vec2(0.0, way * reach), c + egui::vec2(reach * 1.6, -way * reach)];
                    painter.add(egui::Shape::line(points.clone(), egui::Stroke::new(h as f32 * 0.28, OUTLINE_INK)));
                    painter.add(egui::Shape::line(points, egui::Stroke::new(h as f32 * 0.16, egui::Color32::WHITE)));
                }
                Look::Bubble { icon, lit, fade } => paint_bubble(painter, app, screen, text, icon, lit, fade, accent),
                Look::ArcIcon { icon, fade, ring, home } => paint_arc_icon(painter, app, screen, text, icon, fade, ring, home, accent),
                Look::InkIcon { icon, fade, lighten } => {
                    if let Some(name) = icon {
                        let side = (w as f32).min(h as f32) * ARC_ICON_SHARE as f32;
                        let at = egui::Rect::from_center_size(screen.center(), egui::Vec2::splat(side));
                        let ink = lighten.map_or(ink, |percent| lightened(accent.color, percent));
                        solidcraft_ui_egui::ui_kit::icons::paint_ink(painter, at, name, ink.gamma_multiply(f32::from(fade.min(100)) / 100.0));
                    }
                }
                Look::RowMic { level, fade, lighten } => {
                    // The microphone as tall as an icon: from its head's top to its foot it is
                    // half of `d`, its middle a little under that of `d`.
                    let side = (w as f32).min(h as f32) * ARC_ICON_SHARE as f32;
                    let d = side * 1.8;
                    let ink = lightened(accent.color, lighten).gamma_multiply(f32::from(fade.min(100)) / 100.0);
                    let level = f32::from(level.min(ROW_MIC_LEVELS)) / f32::from(ROW_MIC_LEVELS);
                    paint_mic(painter, screen.center() + egui::vec2(0.0, d * 0.08), d, level, 1.0, ink, ink);
                }
                Look::Label { right } => {
                    let pad = LABEL_FONT * 0.3;
                    let galley = painter.layout_job(wrapped(&short(text, LABEL_CHARS), LABEL_FONT, egui::Color32::WHITE, w as f32 - pad * 2.0, 1));
                    let x = if right { w as f32 - pad - galley.size().x } else { pad };
                    outlined(painter, egui::pos2(x, (h as f32 - galley.size().y) * 0.5), &galley, LABEL_FONT);
                }
                Look::Name => {
                    let pad = LABEL_FONT * 0.3;
                    let galley = painter.layout_job(wrapped(&short(text, LABEL_CHARS), LABEL_FONT, egui::Color32::WHITE, w as f32 - pad * 2.0, 1));
                    outlined(painter, egui::pos2((w as f32 - galley.size().x) * 0.5, (h as f32 - galley.size().y) * 0.5), &galley, LABEL_FONT);
                }
                Look::FadedLabel { right, fade, ink } => {
                    paint_faded(painter, text, [w as f32, h as f32], if right { 1.0 } else { 0.0 }, fade, egui::Color32::from_rgb(ink[0], ink[1], ink[2]));
                }
                Look::FadedName { fade } => paint_faded(painter, text, [w as f32, h as f32], 0.5, fade, egui::Color32::WHITE),
            }
        });
        let primitives = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        self.upload(rs, &out.textures_delta);
        let texture = rs.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sc_vr_sign"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: out.pixels_per_point };
        let mut encoder = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sc_vr_sign") });
        let uploads = self.renderer.update_buffers(&rs.device, &rs.queue, &mut encoder, &primitives, &screen);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("sc_vr_sign"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            self.renderer.render(&mut pass, &primitives, &screen);
        }
        rs.queue.submit(uploads.into_iter().chain([encoder.finish()]));
        self.free(&out.textures_delta);
        // Handled: egui checks nothing is left unapplied.
        out.textures_delta.clear();
        view
    }

    /// Give the renderer the pictures (the font atlas) egui made or changed in a pass.
    fn upload(&mut self, rs: &egui_wgpu::RenderState, delta: &egui::TexturesDelta) {
        for (id, images) in &delta.set {
            for image in images {
                self.renderer.update_texture(&rs.device, &rs.queue, *id, image);
            }
        }
    }

    /// Let go of the pictures egui no longer uses after a pass.
    fn free(&mut self, delta: &egui::TexturesDelta) {
        for id in &delta.free {
            self.renderer.free_texture(id);
        }
    }
}

/// `galley` (light words) at `at` with a dark outline round it, its font `size` pixels.
fn outlined(painter: &egui::Painter, at: egui::Pos2, galley: &std::sync::Arc<egui::Galley>, size: f32) {
    let r = size * OUTLINE_SHARE;
    for k in 0..12 {
        let (s, c) = (k as f32 * std::f32::consts::TAU / 12.0).sin_cos();
        let reach = if k % 2 == 0 { r } else { r * 0.6 };
        painter.galley_with_override_text_color(at + egui::vec2(c, s) * reach, galley.clone(), OUTLINE_INK);
    }
    painter.galley(at, galley.clone(), egui::Color32::WHITE);
}

/// A tool arc item into `screen` (the whole picture, [`ARC_ICON_PX`]) with `painter`: its icon
/// alone in the middle [`ARC_ICON_SHARE`] (nothing for one drawn in 3D, a plus in a wire cube for
/// the "+", `text` outlined where there is no icon), faded to `fade` percent; while the arc is
/// arranged its `ring` and, where `home`, the dot, in the VR `accent`.
#[allow(clippy::too_many_arguments)]
fn paint_arc_icon(
    painter: &egui::Painter,
    app: &egui::Context,
    screen: egui::Rect,
    text: &str,
    icon: Option<&'static str>,
    fade: u8,
    ring: Ring,
    home: bool,
    accent: solidcraft_theme::TabAccent,
) {
    let mut painter = painter.clone();
    if fade < 100 {
        painter.multiply_opacity(f32::from(fade) / 100.0);
    }
    let side = screen.width().min(screen.height());
    let centre = screen.center();
    let deep = |c: egui::Color32| {
        let d = |v: u8| (f32::from(v) * RING_DEEP).round() as u8;
        egui::Color32::from_rgb(d(c.r()), d(c.g()), d(c.b()))
    };
    let frame = egui::Rect::from_center_size(centre, egui::Vec2::splat(side * 0.88));
    let corner = side * 0.12;
    match ring {
        Ring::None => {}
        Ring::Thin => {
            painter.rect_stroke(frame, corner, egui::Stroke::new(RING_PX, accent.color), egui::StrokeKind::Inside);
        }
        Ring::Wide => {
            painter.rect_stroke(frame, corner, egui::Stroke::new(RING_PX * RING_WIDE, deep(accent.color)), egui::StrokeKind::Inside);
        }
        Ring::Glow(steps) => {
            let strength = f32::from(steps.min(GLOW_STEPS)) / f32::from(GLOW_STEPS);
            painter.rect_stroke(
                frame,
                corner,
                egui::Stroke::new(RING_PX * RING_WIDE, accent.color.gamma_multiply(strength)),
                egui::StrokeKind::Inside,
            );
        }
    }
    if home {
        painter.circle_filled(frame.left_top() + egui::Vec2::splat(corner * 0.75), side * 0.035, accent.color);
    }
    let at = egui::Rect::from_center_size(centre, egui::Vec2::splat(side * ARC_ICON_SHARE as f32));
    match icon {
        Some(MODEL_ICON) => {}
        Some(PLUS_ICON) => {
            // A wire cube seen a little from below and to the left: its back face up and to the
            // right of its front, joined at the corners; the plus in the accent in its middle.
            let half = at.width() * 0.36;
            let o = egui::vec2(at.width() * 0.08, -at.width() * 0.08);
            let wire = egui::Stroke::new(side * 0.012, egui::Color32::from_rgb(242, 242, 247));
            let front = egui::Rect::from_center_size(centre - o, egui::Vec2::splat(half * 2.0));
            let back = front.translate(o * 2.0);
            painter.rect_stroke(back, 0.0, wire, egui::StrokeKind::Middle);
            for corner in [front.left_top(), front.right_top(), front.right_bottom(), front.left_bottom()] {
                painter.line_segment([corner, corner + o * 2.0], wire);
            }
            let (long, thick) = (half * 1.3, half * 0.36);
            for (bar, offset) in [(deep(accent.color), o * 0.5), (accent.color, egui::Vec2::ZERO)] {
                painter.rect_filled(egui::Rect::from_center_size(centre + offset, egui::vec2(long, thick)), thick * 0.2, bar);
                painter.rect_filled(egui::Rect::from_center_size(centre + offset, egui::vec2(thick, long)), thick * 0.2, bar);
            }
            painter.rect_stroke(front, 0.0, wire, egui::StrokeKind::Middle);
        }
        Some(name) => {
            solidcraft_ui_egui::ui_kit::icons::paint_accented(&painter, at, name, solidcraft_theme::TabAccent::current_icon_accent(app), 1.0);
        }
        None => {
            let galley = painter.layout_job(wrapped(&short(text, BUBBLE_CHARS), RESET_FONT, egui::Color32::WHITE, frame.width(), 1));
            outlined(&painter, centre - galley.size() * 0.5, &galley, RESET_FONT);
        }
    }
}

/// How many steps the microphone's level is shown in ([`Look::BeltShape`]'s `mic`), and how
/// many its coming in and going out take (`mic_in`).
pub(crate) const MIC_LEVELS: u8 = 16;
pub(crate) const MIC_STEPS: u8 = 20;

/// How many steps the level of the microphone among the relations on the sketch is shown in
/// ([`Look::RowMic`]).
pub(crate) const ROW_MIC_LEVELS: u8 = 8;

/// `text` on one line in a label's picture `size` big with `painter`: outlined dark, in `ink`, at
/// `fade` percent opacity; `across` of the way from its left edge to its right (0, starting at
/// the left; 0.5, in the middle; 1, ending at the right).
fn paint_faded(painter: &egui::Painter, text: &str, [w, h]: [f32; 2], across: f32, fade: u8, ink: egui::Color32) {
    let a = f32::from(fade.min(100)) / 100.0;
    let pad = LABEL_FONT * 0.3;
    let galley = painter.layout_job(wrapped(&short(text, LABEL_CHARS), LABEL_FONT, egui::Color32::WHITE, w - pad * 2.0, 1));
    let at = egui::pos2(pad + (w - pad * 2.0 - galley.size().x) * across.clamp(0.0, 1.0), (h - galley.size().y) * 0.5);
    let r = LABEL_FONT * OUTLINE_SHARE;
    for k in 0..12 {
        let (s, c) = (k as f32 * std::f32::consts::TAU / 12.0).sin_cos();
        let reach = if k % 2 == 0 { r } else { r * 0.6 };
        painter.galley_with_override_text_color(at + egui::vec2(c, s) * reach, galley.clone(), OUTLINE_INK.gamma_multiply(a));
    }
    painter.galley_with_override_text_color(at, galley, ink.gamma_multiply(a));
}

/// `colour` `percent` of the way to white.
fn lightened(colour: egui::Color32, percent: u8) -> egui::Color32 {
    let by = f32::from(percent.min(100)) / 100.0;
    let toward = |v: u8| (f32::from(v) + (255.0 - f32::from(v)) * by).round() as u8;
    egui::Color32::from_rgb(toward(colour.r()), toward(colour.g()), toward(colour.b()))
}

/// The box of the words being said on the belt's resting circle, in the circle's width: how tall
/// it is, how far up the circle its top lies from the circle's bottom, its words' size, and the
/// narrowest it is (with the three dots in it); and the share of its coming in it spends growing
/// from a dot into a circle, before it widens.
const MIC_BOX_HEIGHT: f32 = 0.34;
const MIC_BOX_OVER: f32 = 0.25;
const MIC_BOX_TEXT: f32 = 0.2;
const MIC_BOX_LEAST: f32 = 1.2;
const MIC_BOX_ROUND: f32 = 0.35;

/// The open microphone on the belt's resting circle (middle `c`, `d` across), `coming` (0 to 1)
/// of the way in from the menu's glyph: the glyph's three lines (in `dim`) become the four bars
/// of its head (in `ink`), the middle line two of them; the bars, one over the other, are lit
/// from the bottom as far as the `level` (0 to 1) goes and faint above; under the head its
/// cradle, its stem and its foot come in over the later part of the way.
fn paint_mic(painter: &egui::Painter, c: egui::Pos2, d: f32, level: f32, coming: f32, dim: egui::Color32, ink: egui::Color32) {
    const BARS: usize = 4;
    let p = coming.clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * p;
    let blend = |a: egui::Color32, b: egui::Color32| {
        let part = |x: u8, y: u8| mix(f32::from(x), f32::from(y)).round().clamp(0.0, 255.0) as u8;
        egui::Color32::from_rgba_premultiplied(part(a.r(), b.r()), part(a.g(), b.g()), part(a.b(), b.b()), part(a.a(), b.a()))
    };
    let half = d * 0.1;
    let (top, bottom) = (c.y - d * 0.33, c.y + d * 0.05);
    let gap = d * 0.016;
    let tall = ((bottom - top) - gap * (BARS as f32 - 1.0)) / BARS as f32;
    let round = half.min(tall) * p;
    // A bar `wide` each way from the middle, from `y0` down to `y1`, its top or its bottom round.
    let bar = |wide: f32, y0: f32, y1: f32, round_top: bool, round_bottom: bool, colour: egui::Color32| {
        let mut points = Vec::new();
        let arc = |points: &mut Vec<egui::Pos2>, middle_y: f32, up: bool| {
            for k in 0..=12 {
                let a = std::f32::consts::PI * k as f32 / 12.0;
                let (x, y) = (wide * a.cos(), round * a.sin());
                points.push(if up { egui::pos2(c.x - x, middle_y - y) } else { egui::pos2(c.x + x, middle_y + y) });
            }
        };
        if round_top && round > 0.5 {
            arc(&mut points, y0 + round, true);
        } else {
            points.extend([egui::pos2(c.x - wide, y0), egui::pos2(c.x + wide, y0)]);
        }
        if round_bottom && round > 0.5 {
            arc(&mut points, y1 - round, false);
        } else {
            points.extend([egui::pos2(c.x + wide, y1), egui::pos2(c.x - wide, y1)]);
        }
        painter.add(egui::Shape::convex_polygon(points, colour, egui::Stroke::NONE));
    };
    // The glyph's lines the bars come from, top to bottom: the middle one gives two.
    let lines = [-0.1_f32, 0.0, 0.0, 0.1];
    for (from_top, line) in lines.into_iter().enumerate() {
        // From the bottom: the bar `k` is lit as far as the level has come into it.
        let k = BARS - 1 - from_top;
        let lit = (level.clamp(0.0, 1.0) * BARS as f32 - k as f32).clamp(0.0, 1.0);
        let middle = mix(c.y + line * d, top + from_top as f32 * (tall + gap) + tall * 0.5);
        let (wide, high) = (mix(d * 0.14, half), mix(d * 0.035, tall));
        bar(wide, middle - high * 0.5, middle + high * 0.5, from_top == 0, k == 0, blend(dim, ink.gamma_multiply(0.3 + 0.7 * lit)));
    }
    // The rest of the microphone over the later part of the way.
    let rest = ((p - 0.35) / 0.65).clamp(0.0, 1.0);
    if rest <= 0.0 {
        return;
    }
    let ink = ink.gamma_multiply(rest);
    // The cradle round the head's lower end, its two ends going up beside the head.
    let (middle, radius, stroke) = (bottom - half, half + d * 0.06, egui::Stroke::new(d * 0.035, ink));
    let cradle: Vec<egui::Pos2> = std::iter::once(egui::pos2(c.x + radius, middle - d * 0.05))
        .chain((0..=16).map(|k| {
            let a = std::f32::consts::PI * k as f32 / 16.0;
            egui::pos2(c.x + radius * a.cos(), middle + radius * a.sin())
        }))
        .chain(std::iter::once(egui::pos2(c.x - radius, middle - d * 0.05)))
        .collect();
    for end in [cradle.first(), cradle.last()].into_iter().flatten() {
        painter.circle_filled(*end, stroke.width * 0.5, ink);
    }
    painter.add(egui::Shape::line(cradle, stroke));
    // The stem and the foot.
    let foot = middle + radius + d * 0.06;
    painter.line_segment([egui::pos2(c.x, middle + radius), egui::pos2(c.x, foot)], stroke);
    painter.line_segment([egui::pos2(c.x - d * 0.09, foot), egui::pos2(c.x + d * 0.09, foot)], stroke);
    for x in [c.x - d * 0.09, c.x + d * 0.09] {
        painter.circle_filled(egui::pos2(x, foot), stroke.width * 0.5, ink);
    }
}

/// The belt's lock ([`Look::BeltShape`]) into `screen` in `ink`: a padlock, its body a rounded block
/// with a keyhole, its shackle a round arch on two legs; `locked`, both legs go into the body,
/// else the shackle is lifted and its right leg stands free of it.
fn paint_lock(painter: &egui::Painter, screen: egui::Rect, locked: bool, ink: egui::Color32) {
    let side = screen.width().min(screen.height());
    let c = screen.center();
    let body = egui::Rect::from_center_size(c + egui::vec2(0.0, side * 0.18), egui::vec2(side * 0.6, side * 0.4));
    painter.rect_filled(body, side * 0.07, ink);
    let hole = solidcraft_theme::Tokens::get().dialog_body;
    painter.circle_filled(body.center() - egui::vec2(0.0, side * 0.04), side * 0.05, hole);
    painter.rect_filled(egui::Rect::from_center_size(body.center() + egui::vec2(0.0, side * 0.04), egui::vec2(side * 0.04, side * 0.1)), 0.0, hole);
    let (r, leg) = (side * 0.17, side * 0.06);
    let lift = if locked { 0.0 } else { side * 0.12 };
    let top = body.top() - leg - lift;
    let mut points = vec![egui::pos2(c.x - r, body.top() + side * 0.02)];
    for k in 0..=16 {
        let a = std::f32::consts::PI * k as f32 / 16.0;
        points.push(egui::pos2(c.x - r * a.cos(), top - r * a.sin()));
    }
    let foot = if locked { body.top() + side * 0.02 } else { top + leg * 0.6 };
    points.push(egui::pos2(c.x + r, foot));
    painter.add(egui::Shape::line(points, egui::Stroke::new(side * 0.08, ink)));
}

/// A room window's move bar ([`Look::WindowBar`]): a white pill with round ends, thicker and
/// white while lit.
fn paint_window_bar(painter: &egui::Painter, screen: egui::Rect, lit: bool) {
    let h = screen.height();
    let thick = h * if lit { 0.48 } else { 0.36 };
    let bar = egui::Rect::from_center_size(screen.center(), egui::vec2(screen.width() - h * 0.5, thick));
    painter.rect_filled(bar, thick * 0.5, if lit { egui::Color32::WHITE } else { CONTROL_REST });
}

/// How many steps a window's dot grows into its glyph in ([`Look::WindowDot`]): each step is a
/// picture painted again, so a few are enough for the tenth of a second it takes.
pub const DOT_STEPS: u8 = 6;

/// A dot beside a room window's move bar ([`Look::WindowDot`]): small and plain at rest; with a
/// ray on it, bigger with its glyph (three dots for More, an X for Close) in dark; `grown` of
/// [`DOT_STEPS`] of the way between, the dot growing and whitening and its glyph growing out of
/// its middle with it, there from the first step on.
fn paint_window_dot(painter: &egui::Painter, screen: egui::Rect, more: bool, grown: u8) {
    let c = screen.center();
    let side = screen.width().min(screen.height());
    let share = f32::from(grown.min(DOT_STEPS)) / f32::from(DOT_STEPS);
    if share <= 0.0 {
        painter.circle_filled(c, side * 0.14, CONTROL_REST);
        return;
    }
    let r = side * (0.14 + (0.4 - 0.14) * share);
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * share).round().clamp(0.0, 255.0) as u8;
    let [r0, g0, b0, a0] = CONTROL_REST.to_array();
    painter.circle_filled(c, r, egui::Color32::from_rgba_premultiplied(mix(r0, 255), mix(g0, 255), mix(b0, 255), mix(a0, 255)));
    // The glyph as big as the dot is now would have it, and as strong as the dot has grown.
    let glyph = CONTROL_GLYPH.gamma_multiply(share);
    if more {
        for k in [-1.0, 0.0, 1.0] {
            painter.circle_filled(c + egui::vec2(k * r * 0.42, 0.0), r * 0.12, glyph);
        }
    } else {
        let arm = r * 0.36;
        let stroke = egui::Stroke::new(r * 0.13, glyph);
        painter.line_segment([c + egui::vec2(-arm, -arm), c + egui::vec2(arm, arm)], stroke);
        painter.line_segment([c + egui::vec2(-arm, arm), c + egui::vec2(arm, -arm)], stroke);
    }
}

/// The resize handle at a room window's corner ([`Look::WindowCorner`]): the picture stands
/// centred on the corner, and a white quarter circle runs round it outside the window's rounded
/// corner, with a short straight end along each edge. `corner` 0 to 3: top left, top right,
/// bottom right, bottom left (another number is the bottom right).
fn paint_window_corner(painter: &egui::Painter, screen: egui::Rect, corner: u8) {
    let (sx, sy) = match corner {
        0 => (-1.0, -1.0),
        1 => (1.0, -1.0),
        3 => (-1.0, 1.0),
        _ => (1.0, 1.0),
    };
    // The picture spans 56 points of the window (`window_frame::CORNER_BOARD`).
    let k = screen.width() / 56.0;
    let c = screen.center() - egui::vec2(sx * 10.0 * k, sy * 10.0 * k);
    let r = 20.0 * k;
    let tail = 9.0 * k;
    let mut points = vec![c + egui::vec2(sx * r, -sy * tail)];
    for j in 0..=16 {
        let a = j as f32 / 16.0 * std::f32::consts::FRAC_PI_2;
        points.push(c + egui::vec2(sx * r * a.cos(), sy * r * a.sin()));
    }
    points.push(c + egui::vec2(-sx * tail, sy * r));
    let width = 5.0 * k;
    if let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) {
        painter.circle_filled(first, width * 0.5, egui::Color32::WHITE);
        painter.circle_filled(last, width * 0.5, egui::Color32::WHITE);
    }
    painter.add(egui::Shape::line(points, egui::Stroke::new(width, egui::Color32::WHITE)));
}

/// A patch of `colour` filling `screen` with `painter`, its outer `feather` (pixels) fading out
/// to nothing all round (smoothly, its corners with it), and along its length growing fainter
/// from its middle to `ends` (0 to 1) of the colour near its two ends: a ground with soft edges,
/// darkest in its middle (a mesh, the colour given at its points).
fn paint_feathered(painter: &egui::Painter, screen: egui::Rect, feather: f32, colour: egui::Color32, ends: f32) {
    /// The points along its length, and the ones through each edge's fade across it.
    const COLUMNS: usize = 48;
    const STEPS: usize = 6;
    let (wide, tall) = (screen.width(), screen.height());
    if !(feather.is_finite() && feather > 0.5 && wide > 2.0 * feather + 1.0 && tall > 2.0 * feather + 1.0) {
        return;
    }
    let smooth = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let ends = if ends.is_finite() { ends.clamp(0.0, 1.0) } else { 1.0 };
    let half = wide * 0.5;
    // Across it: through the fade at the top, then through the one at the bottom.
    let rows: Vec<f32> = (0..=STEPS)
        .map(|k| feather * k as f32 / STEPS as f32)
        .chain((0..=STEPS).map(|k| tall - feather + feather * k as f32 / STEPS as f32))
        .collect();
    let mut mesh = egui::Mesh::default();
    for column in 0..=COLUMNS {
        let x = wide * column as f32 / COLUMNS as f32;
        // Fainter from the middle to where the end's fade starts, then out to nothing.
        let out = smooth((x - half).abs() / (half - feather));
        let along = (ends + (1.0 - ends) * (1.0 - out)) * smooth(x.min(wide - x) / feather);
        for y in &rows {
            let across = smooth(y.min(tall - y) / feather);
            mesh.colored_vertex(screen.min + egui::vec2(x, *y), colour.gamma_multiply(along * across));
        }
    }
    let at = |column: usize, row: usize| (column * rows.len() + row) as u32;
    for column in 0..COLUMNS {
        for row in 0..rows.len() - 1 {
            mesh.add_triangle(at(column, row), at(column + 1, row), at(column + 1, row + 1));
            mesh.add_triangle(at(column, row), at(column + 1, row + 1), at(column, row + 1));
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// `text` as a bubble into `screen` (the whole picture) with `painter`: the desktop radial menu's
/// slot (`ui_kit::radial`), its colours and strokes, the pictogram and its words laid out to fit
/// inside it; `lit` (marked, open or current) in the VR `accent` (the tab's, unless the VR
/// settings choose another), at `fade` percent opacity.
#[allow(clippy::too_many_arguments)]
fn paint_bubble(
    painter: &egui::Painter,
    app: &egui::Context,
    screen: egui::Rect,
    text: &str,
    icon: Option<&'static str>,
    lit: bool,
    fade: u8,
    accent: solidcraft_theme::TabAccent,
) {
    let t = solidcraft_theme::Tokens::get();
    let scale = bubble_scale(screen);
    let mut painter = painter.clone();
    if fade < 100 {
        painter.multiply_opacity(f32::from(fade) / 100.0);
    }
    let stroke = if lit { egui::Stroke::new(1.6 * scale, accent.color) } else { egui::Stroke::new(scale, t.dialog_border) };
    let board = screen.shrink(stroke.width);
    let fill = if lit { accent.soft } else { t.dialog_body };
    let corner = f32::from(t.radius_xl) * scale;
    painter.rect(board, corner, fill, stroke, egui::StrokeKind::Inside);
    let ink = if lit { accent.ink } else { t.form_ink };
    let inside = board.shrink(corner * 0.6);
    let paint_icon = |at: egui::Rect, name: &str| {
        // A 3D icon stands there (the tool picker's tiles): its place is kept, nothing painted.
        if name != MODEL_ICON {
            solidcraft_ui_egui::ui_kit::icons::paint_accented(&painter, at, name, solidcraft_theme::TabAccent::current_icon_accent(app), 1.0);
        }
    };
    match icon {
        // Without words the icon alone fills the middle.
        Some(name) if text.trim().is_empty() => paint_icon(icon_alone(inside), name),
        Some(name) => {
            // One line under the pictogram: a word too long for it ("Show/Hide",
            // "Zusammensetzen") is set smaller before it is cut.
            let words = short(text, BUBBLE_CHARS);
            let natural = painter.layout_no_wrap(words.clone(), egui::FontId::proportional(t.font_small * scale), ink).size().x;
            let size = fit_size(natural, inside.width(), t.font_small * scale);
            let label = painter.layout_job(wrapped(&words, size, ink, inside.width(), 1));
            let gap = t.space_2 * scale;
            let at = icon_over_words(inside, label.size().y, gap);
            paint_icon(at, name);
            let label_at = egui::pos2(inside.center().x - label.size().x * 0.5, at.bottom() + gap);
            painter.galley(label_at, label, ink);
        }
        None => {
            let label = painter.layout_job(wrapped(&short(text, BUBBLE_CHARS), t.font_label * scale, ink, inside.width(), 2));
            painter.galley(inside.center() - label.size() * 0.5, label, ink);
        }
    }
}

/// A row of the Browser menu ([`Look::BrowserRow`]) into `screen` (the whole picture) with
/// `painter`: the dialog's body and border as a bubble has them (`lit`: the VR `accent`'s tint,
/// border and ink), its `icon` at the left, `text` on one line (set smaller before it is cut),
/// and its `eye` at the right, open or struck through; `picked`, a bar in the accent down the
/// left edge; the whole row at `fade` percent opacity.
#[allow(clippy::too_many_arguments)]
fn paint_browser_row(
    painter: &egui::Painter,
    app: &egui::Context,
    screen: egui::Rect,
    text: &str,
    icon: Option<&'static str>,
    eye: Option<bool>,
    lit: bool,
    picked: bool,
    fade: u8,
    accent: solidcraft_theme::TabAccent,
) {
    let t = solidcraft_theme::Tokens::get();
    let h = screen.height();
    let mut painter = painter.clone();
    if fade < 100 {
        painter.multiply_opacity(f32::from(fade) / 100.0);
    }
    let stroke = if lit { egui::Stroke::new(h * 0.05, accent.color) } else { egui::Stroke::new(h * 0.025, t.dialog_border) };
    let board = screen.shrink(stroke.width);
    painter.rect(board, h * 0.22, if lit { accent.soft } else { t.dialog_body }, stroke, egui::StrokeKind::Inside);
    let ink = if lit { accent.ink } else { t.form_ink };
    let (pad, side, middle) = (h * 0.2, h * 0.56, screen.center().y);
    let mut left = board.left() + pad;
    if picked {
        let bar = egui::Rect::from_min_max(
            egui::pos2(board.left() + h * 0.09, board.top() + h * 0.18),
            egui::pos2(board.left() + h * 0.15, board.bottom() - h * 0.18),
        );
        painter.rect_filled(bar, h * 0.03, accent.color);
        left += h * 0.06;
    }
    let paint_icon = |centre: f32, name: &str| {
        let at = egui::Rect::from_center_size(egui::pos2(centre, middle), egui::Vec2::splat(side));
        solidcraft_ui_egui::ui_kit::icons::paint_accented(&painter, at, name, solidcraft_theme::TabAccent::current_icon_accent(app), 1.0);
    };
    if let Some(name) = icon {
        paint_icon(left + side * 0.5, name);
        left += side + pad * 0.7;
    }
    let mut right = board.right() - pad;
    if let Some(shown) = eye {
        paint_icon(right - side * 0.5, if shown { "eye" } else { "eye_off" });
        right -= side + pad * 0.5;
    }
    let (words, size) = (short(text, BUBBLE_CHARS), h * 0.42);
    let natural = painter.layout_no_wrap(words.clone(), egui::FontId::proportional(size), ink).size().x;
    let galley = painter.layout_job(wrapped(&words, fit_size(natural, right - left, size), ink, right - left, 1));
    painter.galley(egui::pos2(left, middle - galley.size().y * 0.5), galley, ink);
}

/// A bubble's words longer than this many characters are cut short with an ellipsis.
const BUBBLE_CHARS: usize = 40;

/// How much a bubble picture of `screen` scales the desktop radial menu's slot.
fn bubble_scale(screen: egui::Rect) -> f32 {
    let t = solidcraft_theme::Tokens::get();
    let slot = egui::vec2(t.space_24 * 2.0 + t.space_12, t.space_24 + t.space_16 + t.space_2);
    (screen.width() / slot.x).min(screen.height() / slot.y)
}

/// Where a bubble's pictogram goes with no words: the middle of what is `inside` its border.
fn icon_alone(inside: egui::Rect) -> egui::Rect {
    let side = inside.height().min(inside.width() * 0.6).max(0.0);
    egui::Rect::from_center_size(inside.center(), egui::vec2(side, side))
}

/// Where a bubble's pictogram goes above its line of words (`label` tall, `gap` under the icon):
/// the two together in the middle of what is `inside` its border.
fn icon_over_words(inside: egui::Rect, label: f32, gap: f32) -> egui::Rect {
    let side = (inside.height() - label - gap).min(inside.width() * 0.6).max(0.0);
    let top = inside.center().y - (side + gap + label) * 0.5;
    egui::Rect::from_min_size(egui::pos2(inside.center().x - side * 0.5, top), egui::vec2(side, side))
}

/// `text` in `ink` at `size`, wrapped to `width`, at most `rows` lines (the last ending in an
/// ellipsis where the words go on).
fn wrapped(text: &str, size: f32, ink: egui::Color32, width: f32, rows: usize) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), egui::FontId::proportional(size), ink, width.max(1.0));
    job.wrap.max_rows = rows.max(1);
    job.wrap.break_anywhere = false;
    job.wrap.overflow_character = Some('…');
    job
}

/// The smallest share of its size a bubble's line of words is set at to fit; below it, the
/// words are cut with an ellipsis instead.
const BUBBLE_MIN_SHRINK: f32 = 0.7;

/// The size to set a line `natural` wide at `size` in, so it fits in `width`: `size` where it
/// fits, smaller where not, never below [`BUBBLE_MIN_SHRINK`] of it.
fn fit_size(natural: f32, width: f32, size: f32) -> f32 {
    if !(natural.is_finite() && width.is_finite() && natural > width && width > 0.0) {
        return size;
    }
    size * (width / natural).max(BUBBLE_MIN_SHRINK)
}

/// `text` on one line, at most `max` characters (the last an ellipsis when cut).
fn short(text: &str, max: usize) -> String {
    let line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let mut cut: String = line.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bubble's line that is too wide is set smaller to fit, but never below the floor; one
    /// that fits, or a width that is no width, keeps its size.
    #[test]
    fn a_bubbles_long_word_is_set_smaller_before_it_is_cut() {
        assert_eq!(fit_size(80.0, 100.0, 20.0), 20.0);
        assert!((fit_size(125.0, 100.0, 20.0) - 16.0).abs() < 1e-4);
        assert!((fit_size(1000.0, 100.0, 20.0) - 20.0 * BUBBLE_MIN_SHRINK).abs() < 1e-4);
        for (natural, width) in [(f32::NAN, 100.0), (125.0, 0.0), (125.0, f32::INFINITY), (f32::INFINITY, 100.0)] {
            assert_eq!(fit_size(natural, width, 20.0), 20.0, "{natural} in {width}");
        }
    }

    /// A sign's words are put on one line (runs of spaces and line breaks made one space) and
    /// cut at the most characters with an ellipsis, counting characters, not bytes.
    #[test]
    fn a_signs_words_are_put_on_one_line_and_cut_with_an_ellipsis() {
        assert_eq!(short("Bracket  left\n\tside ", 40), "Bracket left side");
        assert_eq!(short("", 40), "");
        assert_eq!(short("exactly", 7), "exactly", "as long as allowed: not cut");
        let cut = short(&"x".repeat(500), MAX_CHARS);
        assert_eq!(cut.chars().count(), MAX_CHARS);
        assert!(cut.ends_with('…') && cut.starts_with("xxx"));
        let umlauts = short(&"äöü ".repeat(100), BUBBLE_CHARS);
        assert_eq!(umlauts.chars().count(), BUBBLE_CHARS, "characters, not bytes");
        for max in 1..5 {
            assert!(short("a long name", max).chars().count() <= max, "{max}");
        }
    }

    /// Wrapped words never ask for no lines or a width of nothing (or one that is not a number):
    /// at least one line, at least a point wide.
    #[test]
    fn wrapped_words_take_at_least_one_line_a_point_wide() {
        for (width, rows) in [(f32::NAN, 0), (-5.0, 0), (0.0, 3), (300.0, 2)] {
            let job = wrapped("words", 20.0, egui::Color32::WHITE, width, rows);
            assert!(job.wrap.max_width >= 1.0, "{width}");
            assert_eq!(job.wrap.max_rows, rows.max(1));
            assert_eq!(job.wrap.overflow_character, Some('…'));
        }
    }

    /// The fonts' fingerprint is the same for the same definitions (a copy of them too: the
    /// font files are shared, not read), and another for another face first in a family, a face
    /// added, or another font file under the same name.
    #[test]
    fn the_fonts_fingerprint_changes_with_the_faces_not_with_a_copy() {
        let fonts = egui::FontDefinitions::default();
        let same = fonts_fingerprint(&fonts);
        assert_eq!(fonts_fingerprint(&fonts.clone()), same, "a copy shares the files");
        let mut reordered = fonts.clone();
        if let Some(faces) = reordered.families.get_mut(&egui::FontFamily::Proportional) {
            faces.reverse();
        }
        assert_ne!(fonts_fingerprint(&reordered), same, "another face first");
        let mut added = fonts.clone();
        added.font_data.insert("extra".into(), std::sync::Arc::new(egui::FontData::from_static(b"not a font")));
        assert_ne!(fonts_fingerprint(&added), same, "a face added");
        let mut replaced = fonts.clone();
        let name = replaced.font_data.keys().next().cloned().expect("egui has default fonts");
        replaced.font_data.insert(name, std::sync::Arc::new(egui::FontData::from_static(b"another file")));
        assert_ne!(fonts_fingerprint(&replaced), same, "another file under the same name");
    }

    /// The theme's generation stays while its tokens do and goes up once for each change, also
    /// back to a theme seen before (its signs were painted over since).
    #[test]
    fn the_theme_generation_goes_up_when_the_tokens_change() {
        let mut watch = ThemeWatch::default();
        let dark = solidcraft_theme::Tokens::get();
        let first = watch.generation(dark);
        assert_eq!(watch.generation(dark), first, "the same theme");
        let mut light = dark;
        light.dialog_body = egui::Color32::from_rgb(1, 2, 3);
        let second = watch.generation(light);
        assert_ne!(second, first, "a colour the signs paint with changed");
        assert_eq!(watch.generation(light), second);
        let third = watch.generation(dark);
        assert!(third != second && third != first, "back again is another painting");
    }

    /// Each picture is a size the GPU can make.
    #[test]
    fn every_look_has_a_picture_size_the_gpu_can_make() {
        assert_eq!(Look::Sign.size(), SIGN_PX);
        assert_eq!(Look::Bubble { icon: None, lit: false, fade: 100 }.size(), BUBBLE_PX);
        assert_eq!(Look::ArcIcon { icon: None, fade: 100, ring: Ring::Wide, home: true }.size(), ARC_ICON_PX, "square");
        assert_eq!(Look::Label { right: true }.size(), LABEL_PX);
        assert_eq!(Look::Picture { size: [600, 900] }.size(), [600, 900]);
        assert_eq!(Look::WindowBar { lit: true }.size(), WINDOW_BAR_PX);
        assert_eq!(Look::WindowDot { more: true, grown: 0 }.size(), [128, 128], "round");
        assert_eq!(Look::WindowCorner { corner: 9 }.size(), [128, 128]);
        assert_eq!(Look::MenuRow.size(), MENU_ROW_PX);
        let row = Look::BrowserRow { icon: Some("body"), eye: Some(true), lit: true, picked: false, fade: 100 };
        assert_eq!((row.size(), Look::BrowserMore { up: true }.size()), (BROWSER_ROW_PX, BROWSER_MORE_PX));
        let [w, h] = Look::BrowserAction { icon: "eye", lit: true }.size();
        assert_eq!((w, h), (BROWSER_ACTION_PX[0], BROWSER_ACTION_PX[1]));
        assert_eq!(w, h, "a row's button is square");
        let shape = f64::from(BROWSER_ROW_PX[0]) / f64::from(BROWSER_ROW_PX[1]);
        assert!((shape - solidcraft_vr::browser_menu::ROW_ASPECT).abs() < 1e-9, "the row's picture has the shape the menu stands it in");
        let label = f64::from(LABEL_PX[0]) / f64::from(LABEL_PX[1]);
        assert!((label - solidcraft_vr::browser_menu::NAME_ASPECT).abs() < 1e-9, "and a group's name the hovered name's");
        let looks = [
            Look::Sign,
            Look::Bubble { icon: Some("eye"), lit: true, fade: 0 },
            Look::WindowBar { lit: false },
            Look::MenuRow,
        ];
        for look in looks {
            let [w, h] = look.size();
            assert!((1..=2048).contains(&w) && (1..=2048).contains(&h), "{look:?}");
        }
    }
}
