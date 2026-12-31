//! The headset's own speech recogniser (Android's `android.speech`; on a Meta headset Horizon
//! OS's on-device one), as the headset app's speech thread hears it: its events, read from the
//! lines the app's one Java class hands over ([`parse`]), and one opening of the microphone
//! carried over as many of the recogniser's sessions as it takes ([`Talk`]), so the frames get
//! what the app's own recogniser gives them: all that was said since the microphone opened,
//! each time more of it is known, and whether that is settled.
//!
//! What the service does, measured on Horizon OS 210 in the owner's other headset app and, with
//! recordings in the microphone's place, in this one (2026-12-30):
//! - Over a pause in the speech (some 0.2 to 0.5 s after the last word) the session goes on but
//!   the service forgets the words: its text becomes empty and starts anew, and its final text
//!   is only what came after the last pause. So the words are settled here when the text
//!   empties.
//! - A session ends by itself (after 60 s, or with an error): the next one follows while the
//!   microphone is held open.
//! - A session that ends after such a pause, or in silence, mostly ends with words nobody said
//!   ("Hey, Meta.", "N.", "Hi.", "Music."), which it never showed as live words before. A final
//!   text counts only after live words of its own piece ([`Guard`]), or with a voice loud enough
//!   in the service's own level (it gave no level at all when measured).
//! - Live words come 0.7 to 1.4 s after the session's start, a lone short word last. So a size
//!   said and let go at once comes as a final text with no live words before it, like the
//!   made-up ones (some 0.1 s after the stop, and then it is what was said). What tells them
//!   apart: this app acts on sizes and on relations' names; a final text never shown counts
//!   when it holds either ([`meant`]). Of any other it is not known here whether it was said
//!   ("Plane.", "Ball." and "Arc." came so, 2026-12-31): it is handed on as doubted
//!   ([`Trust::Doubted`]), and counts where whoever takes the words listens for just that name.
//!   The words known to be made up ([`MADE_UP`]) are not handed on at all. The service writes numbers in digits ("20", "33 by 20",
//!   "1200", ".25 inches", "2 1/4 inches", "45°"), but a number under ten that starts the text
//!   as a word ("Five", "Two inches by 4 inches").
//! - "No match" and "speech timeout" are silence, no failure. Three other errors in a row, a
//!   missing permission, a missing language, or no sign of the service some seconds after a
//!   session's start: it does not work, and the app's own recogniser takes over
//!   ([`Talk::is_hopeless`]).
//!
//! The events carry no session's number. The app's Java class writes an event of its own,
//! "started", as it starts a session: what comes before it is the session before's.
//!
//! Plain logic with no Android in it: the speech thread hands it the events and the time, and
//! does what [`Talk::step`] says.

use crate::spoken::Trust;

/// The headset's own recogniser is tried first (1); 0: the app's own one always.
pub const SYSTEM_SPEECH: f64 = 1.0;

/// A final text with no live words before it is left out (1) unless it holds a size or a
/// relation's name ([`meant`]), or is exactly the name of a tool while those are listened for
/// ([`Trust::Doubted`]): the service makes words up at a session's end. Other words said in a hold
/// of under about a second are left out with them; 0 takes every final text as it comes.
pub const SYSTEM_NEED_LIVE: f64 = 1.0;

/// Such a final text still counts when the service's own level (decibels on its own scale)
/// reached this while it was said. The default is above any level it gives: never (measured
/// 2026-12-30 with recordings, the service gave no level at all).
pub const SYSTEM_VOICE_DB: f64 = 100.0;

/// The service writes what it hears as dictation (1: capitals, full stops, numbers as it sees
/// fit) or as a search (0).
pub const SYSTEM_FREE_FORM: f64 = 1.0;

/// The service is told the app's own words ([`OWN_WORDS`]) to favour (1). It may ignore them.
pub const SYSTEM_OWN_WORDS: f64 = 0.0;

/// After the headset's own recogniser gave up, the app's own one is used for this long
/// (seconds) before the headset's is tried again.
pub const SYSTEM_RETRY_SECONDS: f64 = 60.0;

/// The app opens the microphone itself and hands its sound to the service (1); 0: the service
/// opens the microphone, and plays a sound of its own each time it does and each time it lets
/// go (nothing in Android's interface turns that sound off).
pub const SYSTEM_OWN_MICROPHONE: f64 = 1.0;

/// The app's microphone's sound is handed to the service this many times as loud.
pub const SYSTEM_MICROPHONE_GAIN: f64 = 1.0;

/// The service's level (decibels on its own scale) shown as no sound and as the loudest, where
/// the service has the microphone. With the headset's microphone a quiet room read 0.0 and a
/// voice up to 5.7 (2026-12-30).
pub const SYSTEM_LEVEL_QUIET_DB: f64 = 0.5;
pub const SYSTEM_LEVEL_LOUD_DB: f64 = 8.0;

/// The rate the service takes sound at (samples a second, one channel of 16 bit): no other.
pub const SOUND_RATE: u32 = 16_000;

/// The microphone's level as the frames read it (a root mean square, 1 the loudest) that they
/// show as none and as full by default (`SPOKEN_LEVEL_LEAST` and `SPOKEN_LEVEL_FULL` of the
/// frames' `spoken_sizes`): the service's level is put between the two.
const LEVEL_NONE: f32 = 0.004;
const LEVEL_FULL: f32 = 0.12;

/// The words of this app that everyday English has less of, `;` between them.
pub const OWN_WORDS: &str = "millimetres;centimetres;metres;inches;degrees;radius;diameter;width;height;length;sides;horizontal;vertical;\
                             coincident;tangent;equal;parallel;perpendicular;midpoint;concentric;collinear;symmetric;construction;fix;\
                             hexagon;pentagon;octagon;point five";

/// `android.speech.SpeechRecognizer.ERROR_*`.
const ERROR_SPEECH_TIMEOUT: i32 = 6;
const ERROR_NO_MATCH: i32 = 7;
const ERROR_PERMISSIONS: i32 = 9;
const ERROR_LANGUAGE_NOT_SUPPORTED: i32 = 12;
const ERROR_LANGUAGE_UNAVAILABLE: i32 = 13;

/// This many failures in a row: it does not work.
const ERRORS_MOST: u32 = 3;

/// Seconds until the next session after one that ended in silence, and after one that failed.
const AFTER_SILENCE: f64 = 0.05;
const AFTER_ERROR: f64 = 0.25;

/// The end of the last word is still on its way when the microphone is asked to close: the
/// service is told to stop this long (seconds) after.
const TAIL: f64 = 0.15;

/// No final text this long (seconds) after the microphone was asked to close: what was shown
/// last is taken as settled.
const RESULT_WITHIN: f64 = 5.0;

/// No event of the service this long (seconds) after a session's start: it is not there.
const SIGN_WITHIN: f64 = 4.0;

/// What the service makes up in silence, as [`bare`] has it: never handed on where it was not
/// shown live before.
const MADE_UP: [&str; 6] = ["n", "a", "hi", "hey", "heymeta", "music"];

/// The app's Java class's own event as it starts a session.
const STARTED: &str = "started";

/// The service's own event that tells nothing of the words but that it is there.
const END_OF_SPEECH: &str = "end";

/// The most of an event's text that is read (characters).
const MAX_TEXT: usize = 2000;

/// Whether the headset's own recogniser is to be tried first ([`SYSTEM_SPEECH`]).
pub fn wanted() -> bool {
    crate::tune!(SYSTEM_SPEECH) > 0.5
}

/// Whether the service writes as dictation ([`SYSTEM_FREE_FORM`]).
pub fn free_form() -> bool {
    crate::tune!(SYSTEM_FREE_FORM) > 0.5
}

/// The words the service is told to favour: [`OWN_WORDS`], or none ([`SYSTEM_OWN_WORDS`]).
pub fn own_words() -> &'static str {
    if crate::tune!(SYSTEM_OWN_WORDS) > 0.5 { OWN_WORDS } else { "" }
}

/// How long the app's own recogniser stands in after the headset's gave up (seconds).
pub fn retry_seconds() -> f64 {
    crate::tune!(SYSTEM_RETRY_SECONDS).clamp(1.0, 3600.0)
}

/// Whether the app opens the microphone itself and hands its sound over
/// ([`SYSTEM_OWN_MICROPHONE`]).
pub fn own_microphone() -> bool {
    crate::tune!(SYSTEM_OWN_MICROPHONE) > 0.5
}

/// How many times as loud the app's microphone's sound is handed over
/// ([`SYSTEM_MICROPHONE_GAIN`]).
pub fn microphone_gain() -> f32 {
    let gain = crate::tune!(SYSTEM_MICROPHONE_GAIN) as f32;
    if gain.is_finite() { gain.clamp(0.1, 16.0) } else { 1.0 }
}

/// A microphone's sound made into what the service takes ([`SOUND_RATE`], 16 bit), piece by piece
/// as it comes. What is too high for the new rate is filtered out first (a windowed-sinc
/// low-pass at the microphone's rate); then a sample is taken at each of the new rate's places,
/// between two old ones where a place falls between them. The pieces may be of any length: they
/// give what the whole gives at once.
pub struct ToRate {
    /// Old samples to a new one: the microphone's rate over the service's.
    step: f64,
    /// The low-pass's weights; the one weight 1 where nothing is to be filtered out.
    taps: Vec<f32>,
    /// The sound not used up yet: as many samples as the filter looks back, then the newer ones.
    past: Vec<f32>,
    /// How many new samples were made, and how many old ones were let go from `past`'s front.
    made: u64,
    gone: u64,
}

impl ToRate {
    /// For a microphone at `rate` (samples a second).
    pub fn new(rate: u32) -> ToRate {
        use std::f64::consts::PI;
        let rate = f64::from(rate.clamp(4_000, 384_000));
        let step = rate / f64::from(SOUND_RATE);
        // What passes: up to 0.45 of the service's rate, in cycles a sample of the microphone's.
        let cut = 0.45 * f64::from(SOUND_RATE) / rate;
        let half = if step > 1.0 { (10.0 * step).ceil() as usize } else { 0 };
        let count = 2 * half + 1;
        let weights: Vec<f64> = (0..count)
            .map(|i| {
                let x = i as f64 - half as f64;
                let sinc = if x == 0.0 { 2.0 * cut } else { (2.0 * PI * cut * x).sin() / (PI * x) };
                // A Hamming window.
                let window = if half == 0 { 1.0 } else { 0.54 - 0.46 * (2.0 * PI * i as f64 / (count - 1) as f64).cos() };
                sinc * window
            })
            .collect();
        let sum: f64 = weights.iter().sum();
        let taps: Vec<f32> = if half == 0 || sum.abs() < 1e-9 { vec![1.0] } else { weights.iter().map(|weight| (weight / sum) as f32).collect() };
        let back = taps.len().saturating_sub(1);
        ToRate { step, taps, past: vec![0.0; back], made: 0, gone: 0 }
    }

    /// The new samples that `sound` (one channel, 1 the loudest) brings, `gain` times as loud,
    /// put after what `out` holds.
    pub fn take(&mut self, sound: &[f32], gain: f32, out: &mut Vec<i16>) {
        self.past.extend(sound.iter().map(|sample| if sample.is_finite() { *sample } else { 0.0 }));
        let back = self.taps.len().saturating_sub(1);
        loop {
            // The next new sample's place in `past`: so many old samples after the first, which
            // lies behind as many as the filter looks back.
            let place = self.made as f64 * self.step + back as f64 - self.gone as f64;
            let whole = place as usize;
            let part = (place - whole as f64) as f32;
            let last = if part > 0.0 { whole.saturating_add(1) } else { whole };
            if last >= self.past.len() {
                break;
            }
            let mut value = self.filtered(whole);
            if part > 0.0 {
                value += (self.filtered(whole + 1) - value) * part;
            }
            out.push((value * gain * 32767.0).clamp(-32768.0, 32767.0) as i16);
            self.made = self.made.saturating_add(1);
        }
        // What no later sample looks back to is let go.
        let place = self.made as f64 * self.step + back as f64 - self.gone as f64;
        let go = (place as usize).saturating_sub(back).min(self.past.len());
        self.past.drain(..go);
        self.gone = self.gone.saturating_add(go as u64);
    }

    /// The low-pass's value at the place `at` of `past`: no sound where it looks back too far.
    fn filtered(&self, at: usize) -> f32 {
        let back = self.taps.len().saturating_sub(1);
        let Some(span) = at.checked_sub(back).and_then(|from| self.past.get(from..=at)) else { return 0.0 };
        span.iter().zip(self.taps.iter().rev()).map(|(sample, tap)| sample * tap).sum()
    }
}

/// The guard as it is set now ([`SYSTEM_NEED_LIVE`], [`SYSTEM_VOICE_DB`]).
pub fn guard() -> Guard {
    Guard { need_live: crate::tune!(SYSTEM_NEED_LIVE) > 0.5, voice_db: crate::tune!(SYSTEM_VOICE_DB) as f32 }
}

/// The service's level `db` (decibels on its own scale) as the level the frames read (a root
/// mean square): no sound at all at [`SYSTEM_LEVEL_QUIET_DB`] and below (the frames take any
/// level over their least as a voice), full at [`SYSTEM_LEVEL_LOUD_DB`].
pub fn level(db: f32) -> f32 {
    let (quiet, loud) = (crate::tune!(SYSTEM_LEVEL_QUIET_DB) as f32, crate::tune!(SYSTEM_LEVEL_LOUD_DB) as f32);
    if !(db.is_finite() && loud > quiet && db > quiet) {
        return 0.0;
    }
    let at = ((db - quiet) / (loud - quiet)).clamp(0.0, 1.0);
    LEVEL_NONE * (LEVEL_FULL / LEVEL_NONE).powf(at)
}

/// `SpeechRecognizer.ERROR_*` in words; -1 is an exception on the app's own side.
pub fn error_name(code: i32) -> &'static str {
    const NAMES: [&str; 16] = [
        "?",
        "network timeout",
        "network",
        "audio",
        "server",
        "client",
        "speech timeout",
        "no match",
        "recogniser busy",
        "no microphone permission",
        "too many requests",
        "server disconnected",
        "language not supported",
        "language unavailable",
        "cannot check support",
        "cannot listen to download events",
    ];
    if code == -1 {
        return "exception";
    }
    usize::try_from(code).ok().and_then(|i| NAMES.get(i)).copied().unwrap_or("?")
}

/// What an event tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Whether on-device recognition is there: `code` 1 or 0.
    Available,
    /// The service is ready for sound, and heard a sound begin (in silence too: it tells nothing).
    Ready,
    Begin,
    /// The sound's level: `level`, decibels on the service's own scale.
    Level,
    /// The words so far, still changing: `text`.
    Partial,
    /// The session's final words: `text`; `level` is the service's trust in them, -1 for none.
    Final,
    /// The session failed: `code`, a `SpeechRecognizer.ERROR_*`.
    Error,
    /// Anything else ("created", "end", "feeding", ...): only logged.
    Other,
}

/// One event of the recogniser, as the app's Java class wrote it.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub kind: Kind,
    /// The kind's own word, for the log.
    pub name: String,
    pub code: i32,
    pub level: f32,
    /// Milliseconds since the session was started, and since it was told to stop (-1: it was not).
    pub since_start_ms: i64,
    pub since_stop_ms: i64,
    pub text: String,
}

/// The event in `line`: kind, code, level, milliseconds since the start, milliseconds since the
/// stop and the text, a tab between them (the text may hold more tabs). None when it is not one.
pub fn parse(line: &str) -> Option<Event> {
    let mut fields = line.splitn(6, '\t');
    let name = fields.next()?;
    let code = fields.next()?.trim().parse::<i32>().ok()?;
    let level = fields.next()?.trim().parse::<f32>().ok()?;
    let since_start_ms = fields.next()?.trim().parse::<i64>().ok()?;
    let since_stop_ms = fields.next()?.trim().parse::<i64>().ok()?;
    let text: String = fields.next()?.chars().take(MAX_TEXT).collect();
    let kind = match name {
        "available" => Kind::Available,
        "ready" => Kind::Ready,
        "begin" => Kind::Begin,
        "level" => Kind::Level,
        "partial" => Kind::Partial,
        "final" => Kind::Final,
        "error" => Kind::Error,
        _ => Kind::Other,
    };
    Some(Event { kind, name: name.chars().take(32).collect(), code, level, since_start_ms, since_stop_ms, text })
}

/// `raw` with each run of blank space as one space, none at its ends, and without the sentence
/// marks at its end (a decimal point inside a number stays).
pub fn tidy(raw: &str) -> String {
    let joined = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.trim_end_matches(['.', '!', '?', ',', ';', ':', '…', ' ']).to_string()
}

/// `text` after `before`, a space between them where both have words.
fn join(before: &str, text: &str) -> String {
    if before.is_empty() || text.is_empty() { format!("{before}{text}") } else { format!("{before} {text}") }
}

/// Whether `text` holds what this app acts on, as the service writes it: a size, in digits or
/// in words (a lone number under ten it writes as a word: "Five."), or a relation's name as it
/// is written. The words the service makes up in silence ("Hey, Meta.", "N.", "Hi.") hold
/// neither.
pub fn meant(text: &str) -> bool {
    !crate::spoken::sizes(text).is_empty() || crate::spoken::relations(text).iter().any(|(_, exact)| *exact)
}

/// The letters and digits of `text`, small: whether two texts are the same words.
fn bare(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// When a final text with no live words before it still counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guard {
    /// It counts only after live words of its own piece.
    pub need_live: bool,
    /// Or when the service's level reached this while it was said (decibels on its own scale).
    pub voice_db: f32,
}

impl Default for Guard {
    fn default() -> Self {
        Guard { need_live: true, voice_db: f32::INFINITY }
    }
}

/// What the speech thread is to do with the recogniser now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Nothing,
    /// Start a session.
    Start,
    /// No more sound: the final text is still to come.
    Stop,
    /// End the session without a result.
    Cancel,
}

/// One opening of the microphone, over as many of the recogniser's sessions as it takes.
#[derive(Clone, Debug, Default)]
pub struct Talk {
    /// The microphone is wanted or the last words are still to come; it was asked to close; a
    /// session runs; the session was told to stop; the recogniser does not work.
    active: bool,
    closing: bool,
    running: bool,
    stop_sent: bool,
    hopeless: bool,
    guard: Guard,
    /// One session and no more (a test file: a second session would hear the room).
    once: bool,
    /// The session's own "started" has not come yet (what comes before it is the session
    /// before's); the service gave a sign of itself in this session; when the session started.
    awaiting: bool,
    alive: bool,
    started_at: f64,
    /// When the next session may start, and when the microphone was asked to close.
    start_at: f64,
    closed_at: f64,
    /// Failures in a row, and the sessions of this opening.
    errors: u32,
    sessions: u32,
    /// The words of the sessions that ended; with them the pieces of this one before its last
    /// pause; the last such piece.
    before_session: String,
    before: String,
    last_piece: String,
    /// The live words of the piece being said, and the last final text the guard left out.
    partial: String,
    doubted: String,
    /// That text, where it may have been said after all and is not handed on yet.
    unsure: Option<String>,
    /// The loudest level since the piece being said began.
    loudest: f32,
    /// What there is to hand on, as live and as settled words, and what was handed on last.
    live: String,
    settled: String,
    sent_live: String,
    sent_settled: String,
}

impl Talk {
    /// The microphone opens. `once`: one session and no more.
    pub fn open(&mut self, guard: Guard, once: bool) {
        self.reset();
        self.active = true;
        self.guard = guard;
        self.once = once;
    }

    /// No opening. Failures in a row are still counted: each opening may end after one.
    pub fn reset(&mut self) {
        let errors = if self.hopeless { 0 } else { self.errors };
        *self = Talk { errors, ..Talk::default() };
    }

    /// The microphone is asked to close at `now` (seconds): the last words are still to come.
    pub fn close(&mut self, now: f64) {
        self.closing = true;
        self.closed_at = now;
        // Between two sessions nothing more can come.
        self.active = self.active && self.running;
    }

    /// The recogniser's `event`, at `now` (seconds).
    pub fn on(&mut self, event: &Event, now: f64) {
        // What is left of an earlier session comes before this one's start: dropped.
        if !self.active || !self.running {
            return;
        }
        if self.awaiting {
            self.awaiting = !(event.kind == Kind::Other && event.name == STARTED);
            return;
        }
        self.alive |= event.kind != Kind::Other || event.name == END_OF_SPEECH;
        match event.kind {
            Kind::Level => {
                if event.level.is_finite() {
                    self.loudest = self.loudest.max(event.level);
                }
            }
            Kind::Partial => {
                let (text, was) = (bare(&event.text), bare(&self.partial));
                // Emptied at a pause. A text that only changed, however much ("twenty five" as
                // "25"), is the same piece said.
                if !was.is_empty() && text.is_empty() {
                    let piece = std::mem::take(&mut self.partial);
                    self.keep_piece(&piece);
                }
                if text.is_empty() {
                    return;
                }
                self.partial.clone_from(&event.text);
                self.live = join(&self.before, &tidy(&self.partial));
            }
            Kind::Final => {
                self.errors = 0;
                let voiced = self.loudest >= self.guard.voice_db;
                let unseen = self.partial.is_empty() && !event.text.is_empty() && bare(&event.text) != bare(&self.last_piece);
                let doubted = self.guard.need_live && unseen && !voiced && !meant(&event.text);
                self.doubted = if doubted { event.text.clone() } else { String::new() };
                self.unsure = (doubted && !MADE_UP.contains(&bare(&event.text).as_str())).then(|| tidy(&event.text));
                let text = if doubted || event.text.is_empty() { self.partial.clone() } else { event.text.clone() };
                self.end_session(&text, now);
            }
            Kind::Error => {
                let silence = event.code == ERROR_NO_MATCH || event.code == ERROR_SPEECH_TIMEOUT;
                let fatal = [ERROR_PERMISSIONS, ERROR_LANGUAGE_NOT_SUPPORTED, ERROR_LANGUAGE_UNAVAILABLE].contains(&event.code);
                // An error after the microphone was asked to close may be the stop's own (a
                // click, stopped before the service was ready): it tells nothing either way.
                if silence {
                    self.errors = 0;
                } else if fatal || !self.closing {
                    self.errors = self.errors.saturating_add(1);
                }
                self.hopeless = self.errors >= ERRORS_MOST || fatal;
                // Words that were shown are not taken away.
                let text = self.partial.clone();
                self.end_session(&text, now + if silence { AFTER_SILENCE } else { AFTER_ERROR });
            }
            Kind::Available | Kind::Ready | Kind::Begin | Kind::Other => {}
        }
    }

    /// What to do with the recogniser at `now` (seconds): called every little while, after the
    /// events that came were handed to [`Talk::on`].
    pub fn step(&mut self, now: f64) -> Do {
        if !self.active {
            return Do::Nothing;
        }
        if !self.running {
            if now < self.start_at {
                return Do::Nothing;
            }
            self.running = true;
            (self.awaiting, self.alive, self.started_at) = (true, false, now);
            self.sessions = self.sessions.saturating_add(1);
            self.loudest = f32::NEG_INFINITY;
            return Do::Start;
        }
        // No sign of the service at all: it is not there, whatever the microphone is asked.
        if !self.alive && now - self.started_at > SIGN_WITHIN {
            self.hopeless = true;
            self.end_session("", now);
            return Do::Cancel;
        }
        if self.closing && !self.stop_sent && now - self.closed_at >= TAIL {
            self.stop_sent = true;
            return Do::Stop;
        }
        if self.closing && now - self.closed_at > RESULT_WITHIN {
            self.errors = self.errors.saturating_add(1);
            self.hopeless = self.errors >= ERRORS_MOST;
            let text = self.partial.clone();
            self.end_session(&text, now);
            return Do::Cancel;
        }
        Do::Nothing
    }

    /// The next words to hand on: all that was said in this opening so far, live or settled, each
    /// text once as live words and once as settled ones; and a final text the guard left out, by
    /// itself and once, as doubted, unless it is known to be made up ([`MADE_UP`]).
    pub fn take(&mut self) -> Option<(String, Trust)> {
        if !self.settled.is_empty() && self.settled != self.sent_settled {
            self.sent_settled.clone_from(&self.settled);
            self.sent_live.clone_from(&self.settled);
            return Some((self.settled.clone(), Trust::Settled));
        }
        if let Some(text) = self.unsure.take().filter(|text| !text.is_empty()) {
            return Some((text, Trust::Doubted));
        }
        if !self.live.is_empty() && self.live != self.sent_live {
            self.sent_live.clone_from(&self.live);
            return Some((self.live.clone(), Trust::Live));
        }
        None
    }

    /// The last words are waited for no longer (the microphone is wanted again): the words
    /// shown last are settled, and the session is to be cancelled. No failure.
    pub fn cut(&mut self, now: f64) {
        if self.active && self.closing {
            let text = self.partial.clone();
            self.end_session(&text, now);
        }
    }

    /// No failure stands against the recogniser: its last session ended with a result or in
    /// silence.
    pub fn is_well(&self) -> bool {
        self.errors == 0 && !self.hopeless
    }

    /// The service gave a sign of itself in the session that runs or ran last.
    pub fn is_alive(&self) -> bool {
        self.alive
    }

    /// The microphone is wanted, or the last words are still to come.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// The microphone was asked to close and the last words are still to come.
    pub fn is_closing(&self) -> bool {
        self.active && self.closing
    }

    /// The recogniser does not work: given up.
    pub fn is_hopeless(&self) -> bool {
        self.hopeless
    }

    /// The last final text the guard left out (handed on as doubted at most: [`Talk::take`]); empty
    /// when it left none out.
    pub fn doubted(&self) -> &str {
        &self.doubted
    }

    /// The sessions of this opening so far.
    pub fn sessions(&self) -> u32 {
        self.sessions
    }

    /// The loudest level of the piece being said (decibels on the service's own scale), where
    /// the service gave one.
    pub fn loudest(&self) -> Option<f32> {
        self.loudest.is_finite().then_some(self.loudest)
    }

    /// The words before a pause are settled.
    fn keep_piece(&mut self, text: &str) {
        self.last_piece = tidy(text);
        self.before = join(&self.before, &self.last_piece);
        self.partial.clear();
        self.live.clear();
        self.settled.clone_from(&self.before);
        self.loudest = f32::NEG_INFINITY;
    }

    /// A session ended with `text`; the next may start at `start_again_at` (seconds).
    fn end_session(&mut self, text: &str, start_again_at: f64) {
        self.running = false;
        self.stop_sent = false;
        let said = bare(text);
        // The pieces this session settled at its pauses.
        let kept = bare(self.before.get(self.before_session.len()..).unwrap_or_default());
        let live = bare(&self.partial);
        if !kept.is_empty() && !live.is_empty() && said.strip_prefix(kept.as_str()) == Some(live.as_str()) {
            // A service that does give all of the session in its final text: the pieces and
            // the live words, exactly. ("thirty", a pause, "thirty five" is two sizes.)
            self.before = join(&self.before_session, &tidy(text));
        } else if !(self.partial.is_empty() && !self.last_piece.is_empty() && said == bare(&self.last_piece)) {
            // Else the words before the pause are told again: they are there already.
            self.before = join(&self.before, &tidy(text));
        }
        self.before_session.clone_from(&self.before);
        self.last_piece.clear();
        self.partial.clear();
        self.live.clear();
        self.settled.clone_from(&self.before);
        self.start_at = start_again_at;
        self.active = !self.closing && !self.hopeless && !self.once;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: &str, code: i32, level: f32, text: &str) -> Event {
        parse(&format!("{kind}\t{code}\t{level}\t100\t-1\t{text}")).expect("an event")
    }

    /// Everything [`Talk::take`] has now.
    fn taken(talk: &mut Talk) -> Vec<(String, Trust)> {
        std::iter::from_fn(|| talk.take()).collect()
    }

    fn words(text: &str, settled: bool) -> (String, Trust) {
        (text.to_string(), Trust::of(settled))
    }

    /// A session starts at `now`: the thread is told to start one, and the Java class's own
    /// "started" comes.
    fn start(talk: &mut Talk, now: f64) {
        assert_eq!(talk.step(now), Do::Start);
        talk.on(&event("started", 0, 0.0, ""), now);
    }

    #[test]
    fn a_line_is_read_as_an_event_and_anything_else_is_none() {
        let read = parse("partial\t0\t0.0\t1050\t-1\tTwelve point\tfive").expect("an event");
        assert_eq!((read.kind, read.code, read.since_start_ms, read.since_stop_ms), (Kind::Partial, 0, 1050, -1));
        assert_eq!(read.text, "Twelve point\tfive");
        assert_eq!(parse("error\t7\t0.0\t900\t40\t").map(|e| (e.kind, e.code, e.text)), Some((Kind::Error, 7, String::new())));
        assert_eq!(parse("feeding\t0\t0.0\t3\t-1\t").map(|e| e.kind), Some(Kind::Other));
        for bad in ["", "partial", "partial\t0\t0.0\t1\t-1", "partial\tx\t0.0\t1\t-1\twords", "partial\t0\t0.0\tsoon\t-1\twords"] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
        assert_eq!(parse(&format!("final\t0\t-1\t1\t1\t{}", "a".repeat(5000))).map(|e| e.text.len()), Some(MAX_TEXT));
        assert_eq!((error_name(7), error_name(9), error_name(-1), error_name(99), error_name(-5)), ("no match", "no microphone permission", "exception", "?", "?"));
    }

    #[test]
    fn text_is_tidied_but_a_decimal_point_stays() {
        assert_eq!(tidy("  Twelve   point five. "), "Twelve point five");
        assert_eq!(tidy("12.5 mm."), "12.5 mm");
        assert_eq!(tidy("Hey, Meta."), "Hey, Meta");
        assert_eq!(tidy(" \n"), "");
    }

    #[test]
    fn words_are_shown_as_they_are_said_and_settled_at_the_end() {
        let mut talk = Talk::default();
        assert_eq!(talk.step(0.0), Do::Nothing, "nothing is open");
        talk.open(Guard::default(), false);
        start(&mut talk, 0.0);
        assert_eq!(talk.step(0.02), Do::Nothing);
        talk.on(&event("partial", 0, 0.0, "twenty"), 1.0);
        talk.on(&event("partial", 0, 0.0, "twenty five"), 1.3);
        assert_eq!(taken(&mut talk), [words("twenty five", false)]);
        assert_eq!(taken(&mut talk), [], "the same words come once");
        talk.close(2.0);
        assert!(talk.is_closing());
        assert_eq!(talk.step(2.1), Do::Nothing, "the end of the last word is still on its way");
        assert_eq!(talk.step(2.16), Do::Stop);
        assert_eq!(talk.step(2.2), Do::Nothing);
        talk.on(&event("final", 0, 0.9, "Twenty five."), 2.25);
        assert_eq!(taken(&mut talk), [words("Twenty five", true)]);
        assert!(!talk.is_active());
        assert_eq!((talk.sessions(), talk.is_hopeless()), (1, false));
    }

    #[test]
    fn the_words_before_a_pause_are_settled_when_the_service_forgets_them() {
        let mut talk = Talk::default();
        talk.open(Guard::default(), false);
        start(&mut talk, 0.0);
        talk.on(&event("partial", 0, 0.0, "thirty"), 1.0);
        assert_eq!(taken(&mut talk), [words("thirty", false)]);
        talk.on(&event("partial", 0, 0.0, ""), 1.6);
        assert_eq!(taken(&mut talk), [words("thirty", true)]);
        talk.on(&event("partial", 0, 0.0, "by forty"), 2.4);
        assert_eq!(taken(&mut talk), [words("thirty by forty", false)]);
        talk.close(3.0);
        assert_eq!(talk.step(3.2), Do::Stop);
        // The final text is only what came after the pause.
        talk.on(&event("final", 0, -1.0, "By forty."), 3.3);
        assert_eq!(taken(&mut talk), [words("thirty By forty", true)]);

        // The words before the pause told again as the final text: they are there once.
        talk.open(Guard::default(), false);
        start(&mut talk, 4.0);
        talk.on(&event("partial", 0, 0.0, "thirty"), 5.0);
        talk.on(&event("partial", 0, 0.0, ""), 5.6);
        talk.close(6.0);
        assert_eq!(talk.step(6.2), Do::Stop);
        talk.on(&event("final", 0, -1.0, "Thirty."), 6.3);
        assert_eq!(taken(&mut talk), [words("thirty", true)]);

        // A service that gives all of the session in its final text: nothing twice.
        talk.open(Guard::default(), false);
        start(&mut talk, 7.0);
        talk.on(&event("partial", 0, 0.0, "thirty"), 8.0);
        talk.on(&event("partial", 0, 0.0, ""), 8.6);
        talk.on(&event("partial", 0, 0.0, "forty"), 9.0);
        talk.close(9.5);
        assert_eq!(talk.step(9.7), Do::Stop);
        talk.on(&event("final", 0, -1.0, "Thirty. Forty."), 9.8);
        assert_eq!(taken(&mut talk).last(), Some(&words("Thirty. Forty", true)));
    }

    #[test]
    fn words_made_up_in_a_quiet_room_are_left_out() {
        let silent = |guard: Guard, level: f32| {
            let mut talk = Talk::default();
            talk.open(guard, false);
            start(&mut talk, 0.0);
            talk.on(&event("begin", 0, 0.0, ""), 0.65);
            talk.on(&event("level", 0, level, ""), 0.7);
            talk.close(1.5);
            assert_eq!(talk.step(1.7), Do::Stop);
            talk.on(&event("final", 0, 0.4, "Hey, Meta."), 1.8);
            let all = taken(&mut talk);
            assert!(!talk.is_active());
            (all, talk.doubted().to_string())
        };
        assert_eq!(silent(Guard::default(), -1.5), (vec![], "Hey, Meta.".to_string()));
        assert_eq!(silent(Guard { need_live: false, voice_db: f32::INFINITY }, -1.5), (vec![words("Hey, Meta", true)], String::new()));
        // A voice loud enough in the service's own level: a short word said in a short hold.
        assert_eq!(silent(Guard { need_live: true, voice_db: 4.0 }, 6.0), (vec![words("Hey, Meta", true)], String::new()));
        assert_eq!(silent(Guard { need_live: true, voice_db: 4.0 }, 1.0).0, vec![]);

        // A size or a relation's name said in a hold too short for live words: what the app
        // acts on is no made-up word.
        let heard_and_kept = [
            ("20.", "20"),
            ("33 by 20", "33 by 20"),
            ("12.5 mm.", "12.5 mm"),
            ("Five.", "Five"),
            ("Horizontal.", "Horizontal"),
            ("Music.", ""),
            ("N.", ""),
            ("Hey, Meta.", ""),
            ("Hi.", ""),
        ];
        for (heard, kept) in heard_and_kept {
            let mut talk = Talk::default();
            talk.open(Guard::default(), false);
            start(&mut talk, 0.0);
            talk.close(0.9);
            assert_eq!(talk.step(1.1), Do::Stop);
            talk.on(&event("final", 0, -1.0, heard), 1.3);
            let all = taken(&mut talk);
            assert_eq!(all, if kept.is_empty() { vec![] } else { vec![words(kept, true)] }, "{heard}");
        }
        assert!(meant("radius 5") && meant("Perpendicular") && meant("Eight.") && meant("Three quarters of an inch"));
        assert!(!meant("Hey, Meta.") && !meant("N.") && !meant("Hey.") && !meant("A."));
    }

    /// One short word often comes with no live words before it. Whether it was said is not known
    /// here: it is handed on as doubted, and reaches a tool where tools' names are listened for;
    /// it is no size, and what the service makes up reaches nothing.
    #[test]
    fn a_short_name_never_shown_live_is_handed_on_as_doubted() {
        let mut names = crate::tool_words::Names::default();
        for (tool, name) in ["Plane", "Sphere", "Rib", "Note"].into_iter().enumerate() {
            names.add(tool, name, true);
        }
        names.add(1, "ball", false);
        let tool = |text: &str| match names.read_surely(text)?.what {
            crate::tool_words::What::Tools(tools) => tools.first().copied(),
            crate::tool_words::What::Close => None,
        };
        let last = |heard: &str| {
            let mut talk = Talk::default();
            talk.open(Guard::default(), false);
            start(&mut talk, 0.0);
            talk.close(0.9);
            assert_eq!(talk.step(1.1), Do::Stop);
            talk.on(&event("final", 0, -1.0, heard), 1.3);
            let all = taken(&mut talk);
            assert_eq!(talk.take(), None, "once");
            assert_eq!(talk.doubted(), heard, "told as left out");
            all
        };
        for (heard, text, wanted) in [("Plane.", "Plane", 0), ("Ball.", "Ball", 1), ("Reb.", "Reb", 2)] {
            assert_eq!(last(heard), [(text.to_string(), Trust::Doubted)], "{heard}");
            assert_eq!(tool(text), Some(wanted), "{heard}");
            assert!(!meant(heard), "{heard} is no size: left out where only sizes are listened for");
        }
        for heard in ["N.", "Hey, Meta.", "Hi.", "Music."] {
            assert_eq!(last(heard), [], "{heard}");
            assert_eq!(tool(heard), None, "{heard}");
        }
        // After words that did count, by itself; and a session cut off hands on none.
        let mut talk = Talk::default();
        talk.open(Guard::default(), false);
        start(&mut talk, 0.0);
        talk.on(&event("partial", 0, 0.0, "well now"), 1.0);
        talk.on(&event("partial", 0, 0.0, ""), 1.5);
        talk.on(&event("final", 0, -1.0, "Plane."), 2.0);
        assert_eq!(taken(&mut talk), [words("well now", true), ("Plane".to_string(), Trust::Doubted)]);
        talk.reset();
        assert_eq!(talk.take(), None);
    }

    #[test]
    fn silence_is_no_failure_and_the_next_session_follows_while_it_is_held() {
        let mut talk = Talk::default();
        talk.open(Guard::default(), false);
        start(&mut talk, 0.0);
        talk.on(&event("partial", 0, 0.0, "radius five"), 1.0);
        talk.on(&event("error", 7, 0.0, ""), 5.0);
        // Words that were shown are not taken away: they are settled.
        assert_eq!(taken(&mut talk), [words("radius five", true)]);
        assert!(talk.is_active() && !talk.is_hopeless());
        assert_eq!(talk.step(5.01), Do::Nothing);
        start(&mut talk, 5.06);
        talk.on(&event("partial", 0, 0.0, "width ten"), 6.0);
        assert_eq!(taken(&mut talk), [words("radius five width ten", false)]);
        talk.close(6.5);
        assert_eq!(talk.step(6.7), Do::Stop);
        talk.on(&event("final", 0, -1.0, "Width ten."), 6.8);
        assert_eq!(taken(&mut talk), [words("radius five Width ten", true)]);
        assert_eq!(talk.sessions(), 2);

        // One session only: a test file.
        talk.open(Guard::default(), true);
        start(&mut talk, 7.0);
        talk.on(&event("error", 6, 0.0, ""), 9.0);
        assert!(!talk.is_active());
    }

    #[test]
    fn three_failures_in_a_row_or_a_missing_permission_give_up() {
        let mut talk = Talk::default();
        talk.open(Guard::default(), false);
        let mut now = 0.0;
        for failure in 1..=3 {
            start(&mut talk, now);
            talk.on(&event("error", 5, 0.0, ""), now + 0.1);
            now += 0.4;
            assert_eq!(talk.is_hopeless(), failure == 3);
        }
        assert!(!talk.is_active());
        assert_eq!(talk.step(now), Do::Nothing);
        // Given up once, the count starts anew.
        talk.reset();
        assert!(!talk.is_hopeless());

        // Failures are counted over openings that each end after one, and a result ends the row.
        for _ in 0..2 {
            talk.open(Guard::default(), false);
            start(&mut talk, now);
            talk.on(&event("error", 8, 0.0, ""), now);
            talk.close(now);
            assert!(!talk.is_active() && !talk.is_hopeless());
            now += 1.0;
        }
        talk.open(Guard::default(), false);
        start(&mut talk, now);
        talk.on(&event("final", 0, -1.0, ""), now);
        talk.on(&event("error", 8, 0.0, ""), now);
        assert!(!talk.is_hopeless());

        for code in [9, 12, 13] {
            let mut talk = Talk::default();
            talk.open(Guard::default(), false);
            start(&mut talk, 0.0);
            talk.on(&event("error", code, 0.0, ""), 0.1);
            assert!(talk.is_hopeless() && !talk.is_active(), "error {code}");
        }
    }

    #[test]
    fn with_no_answer_after_the_close_the_words_shown_last_are_kept() {
        let mut talk = Talk::default();
        talk.open(Guard::default(), false);
        start(&mut talk, 0.0);
        talk.on(&event("partial", 0, 0.0, "forty five degrees"), 1.0);
        assert_eq!(taken(&mut talk), [words("forty five degrees", false)]);
        talk.close(2.0);
        assert_eq!(talk.step(2.2), Do::Stop);
        assert_eq!(talk.step(6.9), Do::Nothing);
        assert_eq!(talk.step(7.1), Do::Cancel);
        assert_eq!(taken(&mut talk), [words("forty five degrees", true)]);
        assert!(!talk.is_active() && !talk.is_hopeless());

        // A tap: closed before any session ran, nothing to wait for.
        talk.open(Guard::default(), false);
        talk.close(8.0);
        assert!(!talk.is_active());
        assert_eq!(talk.step(8.1), Do::Nothing);
    }

    #[test]
    fn a_text_that_only_changed_is_one_piece_and_the_same_words_after_a_pause_are_two() {
        // The live words written anew in digits: the same size, once.
        let mut talk = Talk::default();
        talk.open(Guard::default(), false);
        start(&mut talk, 0.0);
        talk.on(&event("partial", 0, 0.0, "twenty five"), 1.0);
        talk.on(&event("partial", 0, 0.0, "25"), 1.2);
        assert_eq!(taken(&mut talk), [words("25", false)]);
        talk.close(2.0);
        assert_eq!(talk.step(2.2), Do::Stop);
        talk.on(&event("final", 0, -1.0, "25."), 2.3);
        assert_eq!(taken(&mut talk), [words("25", true)]);

        // "thirty", a pause, "thirty five": two sizes, the second beginning as the first.
        talk.open(Guard::default(), false);
        start(&mut talk, 3.0);
        talk.on(&event("partial", 0, 0.0, "thirty"), 4.0);
        talk.on(&event("partial", 0, 0.0, ""), 4.6);
        talk.on(&event("partial", 0, 0.0, "thirty five"), 5.2);
        talk.close(5.5);
        assert_eq!(talk.step(5.7), Do::Stop);
        talk.on(&event("final", 0, -1.0, "Thirty five."), 5.8);
        assert_eq!(taken(&mut talk).last(), Some(&words("thirty Thirty five", true)));
    }

    #[test]
    fn what_comes_before_a_sessions_own_start_is_the_session_befores() {
        let mut talk = Talk::default();
        talk.open(Guard::default(), false);
        assert_eq!(talk.step(0.0), Do::Start);
        // Left of the session before: a stop's error, late words.
        talk.on(&event("error", 5, 0.0, ""), 0.01);
        talk.on(&event("final", 0, -1.0, "old words"), 0.01);
        assert!(talk.is_active() && talk.is_well() && !talk.is_alive());
        assert_eq!(taken(&mut talk), []);
        talk.on(&event("started", 0, 0.0, ""), 0.02);
        talk.on(&event("ready", 0, 0.0, ""), 0.05);
        assert!(talk.is_alive());
        talk.on(&event("partial", 0, 0.0, "radius five"), 1.0);
        assert_eq!(taken(&mut talk), [words("radius five", false)]);
    }

    #[test]
    fn no_sign_of_the_service_gives_up_and_a_stops_error_or_a_cut_is_no_failure() {
        // Started, and nothing comes: not there, however long the microphone is held.
        let mut talk = Talk::default();
        talk.open(Guard::default(), false);
        start(&mut talk, 0.0);
        assert_eq!(talk.step(3.9), Do::Nothing);
        assert_eq!(talk.step(4.1), Do::Cancel);
        assert!(talk.is_hopeless() && !talk.is_active() && !talk.is_well());

        // Clicks: an error that comes after the microphone was asked to close is not counted.
        let mut talk = Talk::default();
        for click in 0..5 {
            let now = f64::from(click);
            talk.open(Guard::default(), false);
            start(&mut talk, now);
            talk.on(&event("ready", 0, 0.0, ""), now + 0.02);
            talk.close(now + 0.05);
            assert_eq!(talk.step(now + 0.25), Do::Stop);
            talk.on(&event("error", 5, 0.0, ""), now + 0.3);
            assert!(!talk.is_active() && !talk.is_hopeless() && talk.is_well(), "click {click}");
        }
        // A missing permission is told whenever it comes.
        talk.open(Guard::default(), false);
        start(&mut talk, 9.0);
        talk.close(9.05);
        talk.on(&event("error", 9, 0.0, ""), 9.1);
        assert!(talk.is_hopeless());

        // The microphone is wanted again while the last words are waited for: what was shown
        // is settled at once, and nothing is held against the recogniser.
        let mut talk = Talk::default();
        talk.open(Guard::default(), false);
        start(&mut talk, 0.0);
        talk.on(&event("partial", 0, 0.0, "forty"), 1.0);
        assert_eq!(taken(&mut talk), [words("forty", false)]);
        talk.cut(1.2);
        assert!(talk.is_active(), "only the last words of a closed microphone are cut");
        talk.close(1.5);
        talk.cut(1.9);
        assert_eq!(taken(&mut talk), [words("forty", true)]);
        assert!(!talk.is_active() && talk.is_well());
    }

    #[test]
    fn the_services_level_lies_between_none_and_full_as_the_frames_read_it() {
        // The quiet end is no sound at all: the frames take any level over their least as a voice.
        // A quiet room read 0.0 on the headset's microphone.
        assert_eq!((level(0.5), level(0.0), level(-30.0)), (0.0, 0.0, 0.0));
        assert!(level(0.6) > LEVEL_NONE && level(0.6) < 1.1 * LEVEL_NONE);
        assert!((level(8.0) - LEVEL_FULL).abs() < 1e-6 && (level(40.0) - LEVEL_FULL).abs() < 1e-6);
        assert!(level(4.0) > LEVEL_NONE && level(4.0) < LEVEL_FULL);
        assert_eq!(level(f32::NAN), 0.0);
        assert!(wanted() && free_form() && own_words().is_empty() && own_microphone());
        assert!((microphone_gain() - 1.0).abs() < 1e-6);
        assert_eq!(guard(), Guard { need_live: true, voice_db: 100.0 });
        assert!(OWN_WORDS.split(';').all(|word| !word.trim().is_empty()));
    }

    /// A tone of `hertz` at `rate`, half as loud as the loudest, `seconds` long.
    fn tone(hertz: f64, rate: u32, seconds: f64) -> Vec<f32> {
        (0..(f64::from(rate) * seconds) as usize).map(|i| (0.5 * (2.0 * std::f64::consts::PI * hertz * i as f64 / f64::from(rate)).sin()) as f32).collect()
    }

    /// The loudest of `sound` after its first `skip` samples.
    fn loudest(sound: &[i16], skip: usize) -> i32 {
        sound.iter().skip(skip).map(|sample| i32::from(*sample).abs()).max().unwrap_or(0)
    }

    #[test]
    fn a_microphones_sound_is_brought_to_the_services_rate_piece_by_piece() {
        for rate in [48_000u32, 44_100, 16_000] {
            // A voice's pitch passes as loud as it was, and there is as much sound as before.
            let voice = tone(1_000.0, rate, 0.5);
            let mut whole = Vec::new();
            ToRate::new(rate).take(&voice, 1.0, &mut whole);
            assert!((whole.len() as i64 - 8_000).abs() <= 12, "{rate}: {} samples of 8000", whole.len());
            assert!((loudest(&whole, 400) - 16_383).abs() < 400, "{rate}: {}", loudest(&whole, 400));
            // In pieces of any length it is the same sound.
            let (mut pieces, mut to_rate, mut from) = (Vec::new(), ToRate::new(rate), 0);
            for length in [1usize, 137, 960, 3, 479, 2_000, 7].iter().cycle() {
                if from >= voice.len() {
                    break;
                }
                let to = (from + length).min(voice.len());
                to_rate.take(&voice[from..to], 1.0, &mut pieces);
                from = to;
            }
            assert_eq!(pieces.len(), whole.len(), "{rate}");
            assert!(pieces.iter().zip(&whole).all(|(a, b)| (i32::from(*a) - i32::from(*b)).abs() <= 1), "{rate}");
            // Nothing much is kept of it between pieces.
            assert!(to_rate.past.len() < 200, "{rate}: {}", to_rate.past.len());
        }
        // What is too high for the service's rate would come back as a false low tone: it is gone.
        let mut high = Vec::new();
        ToRate::new(48_000).take(&tone(12_000.0, 48_000, 0.5), 1.0, &mut high);
        assert!(loudest(&high, 400) < 200, "{}", loudest(&high, 400));
        // Louder on request, never past the loudest; and anything at all is taken without harm.
        let (mut loud, mut odd) = (Vec::new(), Vec::new());
        ToRate::new(48_000).take(&tone(1_000.0, 48_000, 0.1), 16.0, &mut loud);
        assert_eq!(loudest(&loud, 0), 32_768);
        let mut to_rate = ToRate::new(0);
        to_rate.take(&[f32::NAN, f32::INFINITY, 1e30, -1e30], f32::NAN, &mut odd);
        to_rate.take(&[], 1.0, &mut odd);
        assert!(odd.len() <= 16);
    }
}
