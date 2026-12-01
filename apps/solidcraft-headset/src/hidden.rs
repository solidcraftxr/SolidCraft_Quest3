//! The window no one sees: SolidCraft's whole window is laid out and painted offscreen each frame,
//! because its design view is what the headset shows the model from (the scenes it uploads) and
//! its dialogs and tools are what the headset's windows and pointers work. Its input is only
//! the clock: the controllers reach the app through the VR interface, not as mouse or keys.

/// The hidden window's size in points, at one pixel a point: room for the usual layout and a
/// design view some hundreds of pixels across (the view's level of detail is chosen from it)
/// without paying for a big picture the headset never shows.
pub const SIZE: [f32; 2] = [1280.0, 800.0];

/// Pixels a point in the hidden window.
pub const PIXELS_PER_POINT: f32 = 1.0;

/// The window's size in pixels, each side at most `max_side` (the device's largest texture).
pub fn pixels(max_side: u32) -> [u32; 2] {
    SIZE.map(|points| ((points * PIXELS_PER_POINT).round() as u32).clamp(1, max_side.max(1)))
}

/// One frame's input to the hidden window at `time` (seconds since the start), on a device whose
/// textures are at most `max_side` pixels across, with `events` (none but what the VR interface
/// puts in). The window has the focus, so the app runs as when it is used.
pub fn raw_input(time: f64, max_side: usize, events: Vec<egui::Event>) -> egui::RawInput {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(SIZE[0], SIZE[1]));
    let mut raw =
        egui::RawInput { screen_rect: Some(rect), time: Some(time), focused: true, max_texture_side: Some(max_side), events, ..Default::default() };
    let root = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
    root.native_pixels_per_point = Some(PIXELS_PER_POINT);
    root.inner_rect = Some(rect);
    root.outer_rect = Some(rect);
    root.monitor_size = Some(rect.size());
    root.focused = Some(true);
    raw
}
