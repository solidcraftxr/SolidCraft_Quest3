//! The headset's display in the frame (docs/vr.md, "Display"): the render resolution and the
//! display rate the settings ask for, applied to the session each frame; dynamic resolution fed
//! with the frames' work; the frame-rate counter's sign; and what Preferences › XR and `vr.state`
//! show of it. The decisions are `solidcraft_vr::display`'s.

use serde_json::{Value, json};
use solidcraft_ui_egui::vr_settings::{RESOLUTION_SCALES, Resolution, VrDisplay, VrSettings};
use solidcraft_vr::display::{self as logic, Counter, CounterPlace, DynamicScale};
use solidcraft_xr::view::Eye;
use std::time::Instant;

/// How tall the counter's line is (metres, before the signs' size setting).
const COUNTER_HEIGHT: f64 = 0.018;

/// A gap between two frames longer than this (seconds) is a pause (the headset was off, the
/// runtime's menu up), not a frame's work.
const PAUSE: f64 = 0.25;

/// The display as the frame drives it.
#[derive(Default)]
pub(crate) struct Display {
    /// Dynamic resolution, while the setting asks for it (made afresh each time it is chosen).
    dynamic: Option<DynamicScale>,
    counter: Counter,
    place: CounterPlace,
    /// When the last wait for the headset's frame ended: the frame's work runs from there to the
    /// next wait.
    last_waited: Option<Instant>,
    /// The counter's words as last made (changed at most four times a second).
    words: String,
    /// The scale the eyes are drawn at, and the setting it comes from.
    scale: f32,
    mode: Resolution,
}

impl Display {
    /// The wait for the headset's frame went from `waiting` to `waited` (`now`: the frame's clock,
    /// seconds): the frame before is measured (its work, from the last wait's end to this wait's
    /// start), dynamic resolution steps with it, and the settings `set` go to `session` (the
    /// eyes' scale, the display rate; only a change does anything there).
    pub(crate) fn frame(&mut self, session: &mut solidcraft_xr::Session, set: &VrSettings, now: f64, waiting: Instant, waited: Instant) {
        let budget = session.frame_budget().map(|b| b.as_secs_f64());
        if let Some(last) = self.last_waited.replace(waited) {
            let work = waiting.saturating_duration_since(last).as_secs_f64();
            let period = waited.saturating_duration_since(last).as_secs_f64();
            if period < PAUSE {
                self.counter.frame(now, work, period);
                if let (Some(dynamic), Some(share)) = (self.dynamic.as_mut(), budget.and_then(|b| logic::frame_share(work, period, b))) {
                    dynamic.sample(now, share);
                }
            }
        }
        self.mode = set.resolution;
        // The scales are shares of the render resolution's 100 % (the headset's panel where it is
        // known); the recommended size is `recommended` of it. Dynamic resolution keeps to its own
        // range of the recommended size (`DynamicScale`), as before.
        let recommended = session.recommended_share();
        self.scale = match set.resolution.fixed(recommended) {
            Some(scale) => {
                self.dynamic = None;
                scale
            }
            None => self.dynamic.get_or_insert_with(|| DynamicScale::new(1.0)).scale() * recommended,
        };
        session.set_render_scale(self.scale, set.resolution.most(recommended));
        session.request_refresh_rate(set.refresh_rate);
    }

    /// The frames stopped (the headset is off, or the session waits): the next one starts the
    /// measuring afresh, and the counter's sign is placed afresh in front.
    pub(crate) fn pause(&mut self) {
        self.last_waited = None;
        self.place.forget();
    }

    /// What Preferences › XR › VR › Display shows of the running headset.
    pub(crate) fn offered(&self, session: &solidcraft_xr::Session) -> VrDisplay {
        let sizes = RESOLUTION_SCALES
            .into_iter()
            .filter_map(|percent| session.eye_size_at(f32::from(percent) / 100.0).map(|[left, _]| (percent, left)))
            .collect();
        // The recommended size on the same scale: its share of the 100 % (by width), read from
        // the runtime.
        let share = session.recommended_share();
        let recommended = session.eye_size_at(share).map(|[left, _]| ((share * 100.0).round().clamp(1.0, 1000.0) as u16, left));
        VrDisplay { sizes, recommended, eye: session.eye_size(0), rates: session.refresh_rates().to_vec(), rate: session.refresh_rate() }
    }

    /// The counter's sign this frame, where the setting shows it: low and to the left in view of
    /// the head between `eyes`, following it smoothly, `dt` seconds after the last frame. Its words
    /// (frames a second, the frame work's median, the late frames, and the eyes' pixels while the
    /// resolution is dynamic) change at most four times a second, so the sign is painted again no
    /// more often.
    pub(crate) fn board(
        &mut self,
        session: &solidcraft_xr::Session,
        set: &VrSettings,
        eyes: Option<&[Eye; 2]>,
        now: f64,
        dt: f64,
    ) -> Option<crate::Board> {
        if !set.show_frame_rate {
            self.place.forget();
            self.words.clear();
            return None;
        }
        let [left, right] = eyes?;
        let head = [0, 1, 2].map(|k| (left.pose.position[k] + right.pose.position[k]) * 0.5);
        let [across, _, back] = left.pose.axes()?;
        let at = self.place.place(head, across, back, dt)?;
        let budget = session.frame_budget().map_or(0.0, |b| b.as_secs_f64());
        if let Some(rate) = self.counter.due(now, budget) {
            self.words = self.words_for(rate, session.eye_size(0));
        }
        let t = solidcraft_theme::Tokens::get();
        Some(crate::Board {
            text: self.words.clone(),
            at,
            height: Some(COUNTER_HEIGHT * f64::from(set.sign_size)),
            factor: 1.0,
            look: crate::sign::Look::Sign,
            fill: t.nav_tip,
            ink: t.nav_tip_ink,
            bend: None,
            axes: None,
        })
    }

    /// The counter's words for `rate`, the eyes drawn at `eye` pixels.
    fn words_for(&self, rate: logic::Rate, eye: [u32; 2]) -> String {
        use solidcraft_ui_text::format;
        let fps = format!("{:.0}", rate.per_second);
        let ms = format!("{:.1}", rate.work_ms);
        let mut words = format("vr.frame_rate", &[("fps", &fps), ("ms", &ms), ("late", &rate.late.to_string())]);
        if self.mode == Resolution::Dynamic {
            let percent = format!("{:.0}", self.scale * 100.0);
            words.push('\n');
            words.push_str(&format("vr.frame_rate_eye", &[("width", &eye[0].to_string()), ("height", &eye[1].to_string()), ("percent", &percent)]));
        }
        words
    }

    /// `vr.state`'s `display`: the rate the display runs at and the ones it offers, the frame
    /// budget, the eyes' pixels and their pictures' scale, and the render setting.
    pub(crate) fn json(&self, session: Option<&solidcraft_xr::Session>) -> Value {
        let Some(session) = session else { return Value::Null };
        json!({
            "refresh_rate": session.refresh_rate(),
            "refresh_rates": session.refresh_rates(),
            "budget_ms": session.frame_budget().map(|b| b.as_secs_f64() * 1000.0),
            "eye_pixels": [session.eye_size(0), session.eye_size(1)],
            "scale": self.scale,
            "mode": self.mode.name(),
            "counter": self.words,
        })
    }
}
