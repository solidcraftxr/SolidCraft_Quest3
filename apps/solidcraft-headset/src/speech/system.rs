//! The headset's own on-device speech recogniser (Android's `android.speech`; on a Meta headset
//! Horizon OS's, from version 210): the one tried first, with the app's own (`own`) behind it.
//!
//! Android hands a recogniser's events to a Java interface, so the app has one Java class,
//! `OnDeviceSpeech` (android/java), packed by `cargo xtask headset build`. It asks only for the
//! on-device recogniser, never for the ordinary one, which may send the sound to a server. This
//! file is its native end: it finds the class through the activity's class loader, tells it to
//! start and stop, and takes its events as lines. What the events mean, and how one opening of
//! the microphone is carried over the recogniser's sessions, pauses and made-up words, is
//! `solidcraft_vr::system_speech`, which has no Android in it and is tested on a computer.
//!
//! The sound: the app opens the microphone itself (`microphone.rs`) and hands its sound over as
//! it comes, at the one rate the service takes; the service reads it in the microphone's place.
//! Left to open the microphone itself (`SYSTEM_OWN_MICROPHONE` off, or the app's microphone did
//! not open), the service plays a sound of its own each time it takes the microphone and each
//! time it lets go, which nothing in Android's interface turns off. A test file's sound goes
//! the same way as the app's microphone's.
//!
//! Not there (an older Horizon OS, another headset, a package without the class), switched off
//! (`SYSTEM_SPEECH`) or failing: the speech thread uses the app's own recogniser.

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use android_activity::AndroidApp;
use jni::objects::{Global, JClass, JObject, JString, JValue, Reference};
use jni::{Env, JavaVM, jni_sig, jni_str};
use solidcraft_vr::spoken::Trust;
use solidcraft_vr::system_speech::{self as rules, Do, Event, Kind, Talk, ToRate};

use super::microphone::Capture;

/// The app's Java class.
const CLASS: &str = "io.tangencylabs.solidcraft.headset.OnDeviceSpeech";

/// The language asked for: the on-device recogniser reads every English with its `en-US` model.
const LANGUAGE: &str = "en-US";

/// The rate of the sound handed to the service (samples a second): the only one it takes.
pub(super) const RATE: u32 = rules::SOUND_RATE;

/// The most sound kept for a session that is not there yet (samples at [`RATE`]): what was said
/// while a session started, or between two, is heard by the next.
const MOST_AHEAD: usize = RATE as usize * 3 / 2;

/// The app's microphone keeps this much sound (seconds) that the thread did not take yet.
const MOST_BEHIND: usize = 5;

/// How long the service has to say whether it is there.
const ANSWER_WITHIN: Duration = Duration::from_secs(3);

/// The most events taken in one step, and the most failed calls that are logged.
const MOST_EVENTS: usize = 600;
const MOST_FAULTS: u32 = 5;

/// Where the service has the microphone, or reads a test file: new live words are a voice. The
/// level the frames are shown for them (a root mean square, between the frames' least and
/// full), and for how long after each (seconds). The service's own level is shown where it
/// gives one and is higher (it gives one with the microphone, none with a test file).
const WORDS_LEVEL: f32 = 0.03;
const WORDS_LEVEL_SECONDS: f64 = 0.5;

/// The Java side of the app: its virtual machine and its activity.
pub(super) struct Java {
    vm: JavaVM,
    activity: Global<JObject<'static>>,
}

impl Java {
    /// The Java side of `app`; none, with why in the log, when it cannot be reached.
    // The activity crate hands out the virtual machine and the activity as raw pointers, which
    // the JNI crate takes in no safe form.
    #[allow(unsafe_code)]
    pub(super) fn of(app: &AndroidApp) -> Option<Java> {
        let (vm, activity) = (app.vm_as_ptr(), app.activity_as_ptr());
        if vm.is_null() || activity.is_null() {
            log::warn!("SolidCraft headset: speech: no Java side of the app");
            return None;
        }
        // SAFETY: the pointer is the process's one Java virtual machine, as Android gave it to
        // the activity crate; it is valid for as long as the process runs.
        let vm = unsafe { JavaVM::from_raw(vm.cast()) };
        let made = vm.attach_current_thread(|env| -> jni::errors::Result<Global<JObject<'static>>> {
            // SAFETY: the pointer is the activity crate's own global reference to the activity,
            // valid while `app` is. It is only borrowed to make a global reference of our own
            // and is never deleted here: a plain `JObject` deletes nothing when it is dropped.
            let activity = unsafe { JObject::from_raw(env, activity.cast()) };
            env.new_global_ref(&activity)
        });
        match made {
            Ok(activity) => Some(Java { vm, activity }),
            Err(e) => {
                log::warn!("SolidCraft headset: speech: no Java side of the app: {e}");
                None
            }
        }
    }
}

/// Where a session's sound comes from.
enum Sound {
    /// The service opens the microphone itself.
    Service,
    /// The app's microphone, handed over as its sound comes. Let go once the service was told
    /// to stop: silence is handed over from then on, until the last words are there.
    Microphone { capture: Option<Capture>, to_rate: ToRate },
    /// A test file's sound, handed over at the pace of speech since `from`, then silence;
    /// `sent`: how much of it went.
    #[cfg(not(feature = "store"))]
    Clip { samples: Vec<i16>, from: Instant, sent: usize },
}

/// How an opening of the microphone goes.
pub(super) enum Going {
    /// It is open, or its last words are still to come.
    On,
    /// It is over. `well`: nothing stands against the recogniser (its last session ended with a
    /// result or in silence).
    Ended { well: bool },
    /// The recogniser does not work: `why`. `held`: the microphone is still wanted.
    GaveUp { held: bool, why: String },
}

/// What an opening was like, for the log and the test files.
#[derive(Clone, Debug, Default)]
pub(super) struct Facts {
    /// All that was heard, and whether that is settled.
    pub(super) heard: String,
    pub(super) settled: bool,
    /// A final text the guard left out as made up.
    pub(super) doubted: String,
    /// How many live texts came, and when the first one with words did (milliseconds after the
    /// session's start).
    pub(super) live: u32,
    pub(super) first_ms: Option<i64>,
    /// When the final text came (milliseconds after the stop), and the service's trust in it.
    pub(super) final_ms: Option<i64>,
    pub(super) trust: Option<f32>,
    /// How many levels came, the quietest and the loudest (decibels on the service's scale).
    pub(super) levels: u32,
    pub(super) quietest: Option<f32>,
    pub(super) loudest: Option<f32>,
    pub(super) sessions: u32,
    pub(super) errors: Vec<i32>,
    /// With the app's microphone: how much sound was handed over (samples at [`RATE`]), and the
    /// quietest and the loudest piece's level (a root mean square, 1 the loudest).
    pub(super) handed: usize,
    pub(super) microphone: Option<(f32, f32)>,
}

/// The headset's own recogniser, a microphone opening under way or not.
pub(super) struct System {
    java: Java,
    object: Global<JObject<'static>>,
    talk: Talk,
    /// The clock the talk is stepped by.
    clock: Instant,
    /// The microphone was asked to close, and when (seconds on `clock`).
    closed: bool,
    closed_at: f64,
    last_error: i32,
    /// The last session failed: what may be left of it is cancelled before the next one starts.
    failed: bool,
    /// The service's own level as the frames read it, the live words last shown, and until
    /// when (seconds on `clock`) they count as a voice.
    service_level: f32,
    last_live: String,
    voice_until: f64,
    /// For a test file: every event but the levels, as a line.
    #[cfg(not(feature = "store"))]
    events: Option<Vec<String>>,
    /// Calls into Java that failed (logged up to [`MOST_FAULTS`]).
    faults: Cell<u32>,
    /// Where this opening's sound comes from; the sound no session took yet; and whether the
    /// session under way takes sound from the app.
    sound: Sound,
    ahead: Vec<i16>,
    taking: bool,
    facts: Facts,
}

impl System {
    /// The headset's own recogniser, where the package has its class and the headset says
    /// on-device recognition is there; none, with why in the log.
    pub(super) fn find(java: Java) -> Option<System> {
        let began = Instant::now();
        let object = match java.vm.attach_current_thread(|env| create(env, java.activity.as_obj())) {
            Ok(object) => object,
            Err(e) => {
                log::info!("SolidCraft headset: speech: no recogniser of the headset's: its class is not in this package or cannot be made ({e})");
                return None;
            }
        };
        let system = System {
            java,
            object,
            talk: Talk::default(),
            clock: began,
            closed: false,
            closed_at: 0.0,
            last_error: 0,
            failed: false,
            service_level: 0.0,
            last_live: String::new(),
            voice_until: 0.0,
            #[cfg(not(feature = "store"))]
            events: None,
            faults: Cell::new(0),
            sound: Sound::Service,
            ahead: Vec::new(),
            taking: false,
            facts: Facts::default(),
        };
        system.call("check");
        while began.elapsed() < ANSWER_WITHIN {
            let Some(event) = system.poll() else {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            };
            if event.kind == Kind::Available {
                let ms = began.elapsed().as_millis();
                if event.code == 1 {
                    log::info!("SolidCraft headset: speech: the headset's own on-device recogniser is there (found in {ms} ms)");
                    return Some(system);
                }
                log::info!("SolidCraft headset: speech: this headset has no on-device recogniser of its own {}", event.text);
                return None;
            }
        }
        log::warn!("SolidCraft headset: speech: the headset did not say within 3 s whether it has a recogniser of its own");
        None
    }

    /// Whether the app may use the microphone.
    pub(super) fn permitted(&self) -> bool {
        self.with("permitted", |env, object| env.call_method(object, jni_str!("permitted"), jni_sig!("()Z"), &[])?.z()).unwrap_or(false)
    }

    /// Has the headset ask its own question about the microphone.
    pub(super) fn ask(&self) {
        self.call("ask");
    }

    /// The microphone opens, its level going to `level`: the next [`System::step`] starts a
    /// session.
    pub(super) fn open(&mut self, level: &Arc<AtomicU32>) {
        let sound = if rules::own_microphone() {
            match Capture::open(level.clone(), MOST_BEHIND) {
                Ok(capture) => {
                    let to_rate = ToRate::new(capture.rate);
                    Sound::Microphone { capture: Some(capture), to_rate }
                }
                Err(why) => {
                    log::warn!("SolidCraft headset: speech: the app's microphone did not open ({why}): the headset's recogniser opens it itself");
                    Sound::Service
                }
            }
        } else {
            Sound::Service
        };
        self.begin(sound);
    }

    /// The microphone is asked to close: the last words come in the steps that follow.
    pub(super) fn close(&mut self, level: &AtomicU32) {
        self.closed = true;
        self.closed_at = self.clock.elapsed().as_secs_f64();
        self.talk.close(self.closed_at);
        // The end of the last word is still handed over; the level is shown no more.
        if let Sound::Microphone { capture: Some(capture), .. } = &self.sound {
            capture.hush(level);
        }
    }

    /// The microphone is wanted again: the last words of the opening that closed are waited for
    /// only until `most` seconds after its close; then what was shown last is settled.
    pub(super) fn hurry(&mut self, most: f64) {
        let now = self.clock.elapsed().as_secs_f64();
        if self.talk.is_closing() && now - self.closed_at >= most {
            self.talk.cut(now);
            self.end_session();
        }
    }

    /// The opening is given up: nothing more of it is heard.
    pub(super) fn cancel(&mut self) {
        if self.talk.is_active() {
            self.end_session();
        }
        self.talk.reset();
        self.let_go();
        self.sound = Sound::Service;
        self.ahead.clear();
    }

    /// The microphone was asked to close and the last words are still to come.
    pub(super) fn finishing(&self) -> bool {
        self.talk.is_closing()
    }

    /// The recogniser's events since the last step, and what they ask for: the words that are
    /// news go to `said`, the service's level to `level`.
    pub(super) fn step(&mut self, level: &AtomicU32, said: &mut Vec<(String, Trust)>) -> Going {
        let now = self.clock.elapsed().as_secs_f64();
        for _ in 0..MOST_EVENTS {
            let Some(event) = self.poll() else { break };
            self.note(&event, now);
            self.talk.on(&event, now);
            if event.kind == Kind::Final && !self.talk.doubted().is_empty() {
                self.facts.doubted = self.talk.doubted().to_string();
                log::info!("SolidCraft headset: speech: {} came with no live words before: taken only as a tool's name, where one is listened for (SYSTEM_NEED_LIVE)", shown(self.talk.doubted()));
            }
        }
        let todo = self.talk.step(now);
        if todo == Do::Start {
            // A session that failed may still run on the service's side, which then refuses
            // the next one as busy: cancelled first (a cancel with no session is nothing).
            if std::mem::take(&mut self.failed) {
                self.end_session();
            }
            self.start();
        }
        // After a start, so the new session gets what came meanwhile; before a stop, so the
        // last of the sound is in.
        self.hand_over();
        match todo {
            Do::Stop => {
                self.call("stop");
                self.let_go();
            }
            Do::Cancel => {
                if self.talk.is_alive() {
                    log::warn!("SolidCraft headset: speech: the headset's recogniser gave no result in time: what was shown last is kept");
                } else {
                    log::warn!("SolidCraft headset: speech: the headset's recogniser gave no sign of itself after a session's start");
                }
                self.end_session();
                self.last_error = 0;
            }
            Do::Start | Do::Nothing => {}
        }
        while let Some((text, trust)) = self.talk.take() {
            // A doubted text is told by itself (`Facts::doubted`), not as what was heard.
            if trust != Trust::Doubted {
                self.facts.heard.clone_from(&text);
                self.facts.settled = trust == Trust::Settled;
            }
            said.push((text, trust));
        }
        if self.talk.is_active() {
            match &self.sound {
                // The app's microphone shows its own level as its sound comes.
                Sound::Microphone { capture: Some(_), .. } if !self.closed => {}
                Sound::Microphone { .. } => level.store(0, Ordering::Relaxed),
                _ => {
                    // The service's own level, or new live words as a voice. Asked to close,
                    // the microphone shows no level, whatever the session still tells.
                    let words = if now < self.voice_until { WORDS_LEVEL } else { 0.0 };
                    let shown = if self.closed { 0.0 } else { self.service_level.max(words) };
                    level.store(shown.to_bits(), Ordering::Relaxed);
                }
            }
            return Going::On;
        }
        // The opening is over: the app's microphone, where it is still open, closes.
        self.let_go();
        let from_microphone = matches!(self.sound, Sound::Microphone { .. });
        (self.sound, self.taking) = (Sound::Service, false);
        self.ahead.clear();
        level.store(0, Ordering::Relaxed);
        self.facts.sessions = self.talk.sessions();
        self.sum_up();
        if from_microphone {
            let dropped = self.with("dropped", |env, object| env.call_method(object, jni_str!("dropped"), jni_sig!("()I"), &[])?.i()).unwrap_or(0);
            if dropped > 0 {
                log::warn!("SolidCraft headset: speech: {dropped} piece(s) of the microphone's sound were dropped: the headset's recogniser did not read them in time");
            }
        }
        let (hopeless, well) = (self.talk.is_hopeless(), self.talk.is_well());
        self.talk.reset();
        if !hopeless {
            return Going::Ended { well };
        }
        // Made anew at the next try.
        self.call("destroy");
        let why = if self.last_error == 0 { "no answer".to_string() } else { format!("error {} ({})", self.last_error, rules::error_name(self.last_error)) };
        Going::GaveUp { held: !self.closed, why }
    }

    /// A test file's `sound` (one channel, at [`RATE`]) heard in place of the microphone, in one
    /// session, the "button" let go `hold` seconds after the sound's end: what the opening was
    /// like, and its events but the levels (milliseconds since the session's start, kind, code,
    /// milliseconds since the stop, text). The microphone is not opened.
    #[cfg(not(feature = "store"))]
    pub(super) fn hear(&mut self, sound: Vec<i16>, hold: f64) -> (Facts, Vec<String>) {
        // The whole is given up this long after the "button" came up.
        const MOST: f64 = 12.0;
        let seconds = sound.len() as f64 / f64::from(RATE);
        self.begin(Sound::Clip { samples: sound, from: Instant::now(), sent: 0 });
        self.events = Some(Vec::new());
        let (began, level, mut said) = (Instant::now(), AtomicU32::new(0), Vec::new());
        loop {
            let gone = began.elapsed().as_secs_f64();
            if !self.closed && gone >= seconds + hold {
                self.close(&level);
            }
            if !matches!(self.step(&level, &mut said), Going::On) {
                break;
            }
            if gone > seconds + hold + MOST {
                self.cancel();
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        (self.facts.clone(), self.events.take().unwrap_or_default())
    }

    /// An opening begins, its sound from `sound`.
    fn begin(&mut self, sound: Sound) {
        // What an opening that was given up left behind.
        if self.talk.is_active() {
            self.end_session();
        }
        self.let_go();
        (self.closed, self.closed_at, self.last_error, self.facts) = (false, 0.0, 0, Facts::default());
        (self.service_level, self.voice_until) = (0.0, 0.0);
        self.last_live.clear();
        self.ahead.clear();
        // A test file is heard in one session.
        let once = !matches!(sound, Sound::Service | Sound::Microphone { .. });
        self.sound = sound;
        self.talk.open(rules::guard(), once);
    }

    /// Start a session: on the sound the app hands over, or on the service's own microphone.
    fn start(&mut self) {
        let (style, words) = (i32::from(rules::free_form()), rules::own_words());
        // No rate: the service opens the microphone itself.
        let rate = if matches!(self.sound, Sound::Service) { 0 } else { i32::try_from(RATE).unwrap_or(16_000) };
        let started = self.with("start", |env, object| {
            let language = env.new_string(LANGUAGE)?;
            let words = env.new_string(words)?;
            let arguments = [(&language).into(), JValue::Int(rate), JValue::Int(style), (&words).into()];
            env.call_method(object, jni_str!("start"), jni_sig!("(Ljava/lang/String;IILjava/lang/String;)V"), &arguments)?;
            Ok(())
        });
        self.taking = started.is_some() && rate > 0;
    }

    /// The session under way, if there is one, ends without a result and takes no more sound.
    fn end_session(&mut self) {
        self.call("cancel");
        self.taking = false;
    }

    /// The app's microphone, where it is open, closes: what its levels were is kept for the log.
    fn let_go(&mut self) {
        if let Sound::Microphone { capture, .. } = &mut self.sound
            && let Some(capture) = capture.take()
        {
            self.facts.microphone = capture.stats().map(|stats| (stats.quiet, stats.loudest));
        }
    }

    /// The sound that came since the last step goes to the session under way. With none under
    /// way it is kept, the newest [`MOST_AHEAD`] of it, for the next one.
    fn hand_over(&mut self) {
        // A step's worth of silence.
        let silence = RATE as usize / 50;
        match &mut self.sound {
            Sound::Service => return,
            Sound::Microphone { capture: Some(capture), to_rate } => to_rate.take(&capture.drain(), rules::microphone_gain(), &mut self.ahead),
            // The microphone is closed: the service reads silence until its last words are there,
            // as it did when it was measured with test files.
            Sound::Microphone { capture: None, .. } => self.ahead.resize(self.ahead.len().saturating_add(silence), 0),
            #[cfg(not(feature = "store"))]
            Sound::Clip { samples, from, sent } => {
                // By the clock, a second at a time at most; silence after the file's end.
                let due = ((from.elapsed().as_secs_f64() * f64::from(RATE)) as usize).min(sent.saturating_add(RATE as usize));
                self.ahead.extend((*sent..due).map(|at| samples.get(at).copied().unwrap_or(0)));
                *sent = (*sent).max(due);
            }
        }
        if self.taking {
            if !self.ahead.is_empty() {
                let sound = std::mem::take(&mut self.ahead);
                self.feed(&sound);
                self.facts.handed = self.facts.handed.saturating_add(sound.len());
            }
        } else if self.ahead.len() > MOST_AHEAD {
            let over = self.ahead.len() - MOST_AHEAD;
            self.ahead.drain(..over);
        }
    }

    /// Hand `sound` (one channel, at [`RATE`]) to the session under way.
    fn feed(&self, sound: &[i16]) {
        self.with("feed", |env, object| {
            let array = env.new_short_array(sound.len())?;
            array.set_region(env, 0, sound)?;
            let array = JObject::from(array);
            env.call_method(object, jni_str!("feed"), jni_sig!("([S)V"), &[(&array).into()])?;
            Ok(())
        });
    }

    /// What `event`, taken at `now` (seconds on the clock), tells the log and the frames' level.
    fn note(&mut self, event: &Event, now: f64) {
        #[cfg(not(feature = "store"))]
        if event.kind != Kind::Level
            && let Some(events) = self.events.as_mut()
        {
            events.push(format!("{}\t{}\t{}\t{}\t{}", event.since_start_ms, event.name, event.code, event.since_stop_ms, event.text));
        }
        let facts = &mut self.facts;
        match event.kind {
            Kind::Level => {
                self.service_level = rules::level(event.level);
                if event.level.is_finite() {
                    facts.levels = facts.levels.saturating_add(1);
                    facts.quietest = Some(facts.quietest.map_or(event.level, |quiet| quiet.min(event.level)));
                    facts.loudest = Some(facts.loudest.map_or(event.level, |loud| loud.max(event.level)));
                }
            }
            Kind::Partial => {
                facts.live = facts.live.saturating_add(1);
                if facts.first_ms.is_none() && !event.text.trim().is_empty() {
                    facts.first_ms = Some(event.since_start_ms);
                }
                // More words than were shown: somebody speaks.
                if !event.text.trim().is_empty() && event.text != self.last_live {
                    self.voice_until = now + WORDS_LEVEL_SECONDS;
                }
                self.last_live.clone_from(&event.text);
            }
            Kind::Final => {
                // Between two sessions the last level is no level, and nothing takes sound.
                (self.service_level, self.voice_until) = (0.0, 0.0);
                self.taking = false;
                facts.final_ms = Some(event.since_stop_ms);
                facts.trust = (event.level >= 0.0).then_some(event.level);
            }
            Kind::Error => {
                (self.service_level, self.voice_until) = (0.0, 0.0);
                self.taking = false;
                self.last_error = event.code;
                self.failed = event.code != 6 && event.code != 7;
                if facts.errors.len() < 8 {
                    facts.errors.push(event.code);
                }
                // "No match" and "speech timeout" are silence.
                if event.code != 6 && event.code != 7 {
                    let (code, name, ms) = (event.code, rules::error_name(event.code), event.since_start_ms);
                    log::warn!("SolidCraft headset: speech: the headset's recogniser: error {code} ({name}) {ms} ms after the start {}", event.text);
                }
            }
            Kind::Available | Kind::Ready | Kind::Begin | Kind::Other => {}
        }
    }

    /// One line in the log for the opening that is over.
    fn sum_up(&self) {
        let facts = &self.facts;
        let ms = |at: Option<i64>| at.map_or("none".to_string(), |ms| format!("{ms} ms"));
        let db = |at: Option<f32>| at.map_or("?".to_string(), |db| format!("{db:.1}"));
        let heard = if facts.heard.is_empty() { "nothing".to_string() } else { shown(&facts.heard) };
        // Whose microphone it was, and how loud.
        let sound = match facts.microphone {
            Some((quiet, loudest)) => format!("the app's microphone: {:.1} s handed over, level {quiet:.4} to {loudest:.4}", facts.handed as f64 / f64::from(RATE)),
            None if facts.handed > 0 => format!("{:.1} s of sound handed over", facts.handed as f64 / f64::from(RATE)),
            None => format!("its own microphone: level {} to {} dB in {} reading(s)", db(facts.quietest), db(facts.loudest), facts.levels),
        };
        log::info!(
            "SolidCraft headset: heard {heard} (the headset's recogniser: {} session(s), {} live text(s), the first {} after the start, \
             the final one {} after the stop; {sound})",
            facts.sessions,
            facts.live,
            ms(facts.first_ms),
            ms(facts.final_ms)
        );
    }

    /// The oldest event not taken yet.
    fn poll(&self) -> Option<Event> {
        let line = self.with("poll", |env, object| {
            let line = env.call_method(object, jni_str!("poll"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
            if line.is_null() {
                return Ok(None);
            }
            let line = env.cast_local::<JString>(line)?;
            line.try_to_string(env).map(Some)
        })??;
        rules::parse(&line)
    }

    /// Call the class's `name`, which takes and gives nothing.
    fn call(&self, name: &str) {
        let method = jni::strings::JNIString::new(name);
        self.with(name, |env, object| env.call_method(object, &method, jni_sig!("()V"), &[]).map(|_| ()));
    }

    /// `call` with this thread's Java environment and the class's object; none, with `what`
    /// failed in the log, when it fails. A Java exception it throws is caught and gone.
    fn with<T>(&self, what: &str, call: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> jni::errors::Result<T>) -> Option<T> {
        match self.java.vm.attach_current_thread(|env| call(env, self.object.as_obj())) {
            Ok(value) => Some(value),
            Err(e) => {
                let faults = self.faults.get().saturating_add(1);
                self.faults.set(faults);
                if faults <= MOST_FAULTS {
                    log::warn!("SolidCraft headset: speech: the call `{what}` into the app's Java class failed: {e}");
                }
                None
            }
        }
    }
}

/// The app's Java class's object, made with the activity.
fn create(env: &mut Env<'_>, activity: &JObject<'_>) -> jni::errors::Result<Global<JObject<'static>>> {
    // Through the app's own class loader: a native thread's own lookup knows the system's
    // classes only.
    let loader = env.call_method(activity, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?.l()?;
    let name = env.new_string(CLASS)?;
    let class = env.call_method(&loader, jni_str!("loadClass"), jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"), &[(&name).into()])?.l()?;
    let class = env.cast_local::<JClass>(class)?;
    let object = env.new_object(&class, jni_sig!("(Landroid/content/Context;)V"), &[activity.into()])?;
    env.new_global_ref(&object)
}

/// `text` as the log shows it: the words in a build made to be tried, only their length in the
/// store's.
fn shown(text: &str) -> String {
    if cfg!(feature = "store") { format!("{} letters", text.chars().count()) } else { format!("{text:?}") }
}
