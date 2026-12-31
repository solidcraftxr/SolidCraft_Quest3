//! The app's own speech recogniser: the microphone (`microphone.rs`), and sherpa-onnx with a
//! whole-clip transducer model reading what it heard. The one used where the headset has no
//! recogniser of its own, where that one is switched off, and when it fails.
//!
//! What was said so far is read every half second while the speech goes on, to be shown as it
//! is said; at each pause in the speech it is read as settled, and once more when the microphone
//! closes, if more was said since. The same words are given once, and silence gives nothing.
//!
//! The recogniser's model is not in the package: it is read from the folder `speech` of the
//! app's external files folder (`encoder.onnx`, `decoder.onnx`, `joiner.onnx`, `tokens.txt`, put
//! there with `adb push`). It is loaded when it is first needed, which takes some seconds; the
//! microphone's sound gathers meanwhile.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use super::microphone::{Capture, Stats};

/// The rate the recogniser's model reads (samples a second).
const RATE: u32 = 16_000;

/// The most that is kept of one go at speaking (seconds): what comes after is dropped.
const MOST_SECONDS: usize = 30;

/// Less sound than this (seconds) is no speech: a click of the trigger, a brush of the thumb.
const LEAST_SECONDS: f32 = 0.3;

/// A pause this long (seconds) after speech has what was said so far read and settled.
const PAUSE_SECONDS: f32 = 0.35;

/// While speech goes on, what was said so far is read this often at most, to be shown.
const LIVE_EVERY: Duration = Duration::from_millis(500);

/// Less speech than this in all (seconds) is none: a button's click, a knock. Nothing is read
/// before there is this much, so silence gives no words (a recogniser makes "and" of it).
const VOICE_LEAST_SECONDS: f32 = 0.15;

/// The model's files.
const FILES: [&str; 4] = ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"];

/// The app's own recogniser, its microphone open or not.
pub(super) struct Own {
    model: PathBuf,
    /// The model, once it is loaded; it could not be loaded.
    recogniser: Option<Recogniser>,
    failed: bool,
    open: Option<Capture>,
    /// Of the open microphone's sound: how much had come (its samples) at the last reading and
    /// at the last settled one, the words given last and the settled ones given last, and when
    /// the next reading as it goes may be.
    read: usize,
    settled_at: usize,
    sent: Option<String>,
    settled: Option<String>,
    next: Instant,
}

impl Own {
    /// How often the open microphone's sound is looked at for a pause ([`Own::look`]).
    pub(super) const LOOK_EVERY: Duration = Duration::from_millis(40);

    /// The recogniser with the model in `model`, not loaded yet; why not, when a file of it is
    /// not there.
    pub(super) fn new(model: PathBuf) -> Result<Own, String> {
        if let Some(missing) = FILES.iter().find(|name| !model.join(name).is_file()) {
            return Err(format!("{} is not there", model.join(missing).display()));
        }
        Ok(Own { model, recogniser: None, failed: false, open: None, read: 0, settled_at: 0, sent: None, settled: None, next: Instant::now() })
    }

    /// Load the model now, where it is not loaded yet: whether it is there.
    pub(super) fn load(&mut self) -> bool {
        if self.recogniser.is_some() || self.failed {
            return self.recogniser.is_some();
        }
        let began = Instant::now();
        match Recogniser::load(&self.model) {
            Ok(recogniser) => {
                log::info!("SolidCraft headset: speech: the app's own recogniser is ready (the model loaded in {} ms)", began.elapsed().as_millis());
                self.recogniser = Some(recogniser);
            }
            Err(why) => {
                log::warn!("SolidCraft headset: speech: no recogniser of the app's own: {why}");
                self.failed = true;
            }
        }
        self.recogniser.is_some()
    }

    /// Whether it can hear: its model is there and did not fail to load.
    pub(super) fn usable(&self) -> bool {
        !self.failed
    }

    /// Open the microphone; its level goes to `level` as its sound comes.
    pub(super) fn open(&mut self, level: &Arc<AtomicU32>) {
        (self.read, self.settled_at, self.sent, self.settled, self.next) = (0, 0, None, None, Instant::now() + LIVE_EVERY);
        self.open = None;
        if self.failed {
            return;
        }
        match Capture::open(level.clone(), MOST_SECONDS) {
            Ok(capture) => self.open = Some(capture),
            Err(why) => log::warn!("SolidCraft headset: the microphone did not open: {why}"),
        }
    }

    /// Close the microphone: what was said since the last settled reading, as settled words.
    pub(super) fn close(&mut self, level: &AtomicU32) -> Option<(String, bool)> {
        level.store(0, Ordering::Relaxed);
        let (sound, rate, stats) = self.open.take()?.finish();
        let seconds = sound.len() as f32 / rate.max(1) as f32;
        // More was said since the last settled reading.
        if !(seconds >= LEAST_SECONDS && stats.voiced > self.settled_at && stats.spoken as f32 >= VOICE_LEAST_SECONDS * rate as f32) {
            #[cfg(not(feature = "store"))]
            if self.settled.is_none() {
                log::info!("SolidCraft headset: nothing said in {seconds:.1} s of sound (level {:.4} to {:.4})", stats.quiet, stats.loudest);
            }
            return None;
        }
        self.reading(&sound, rate, stats, When::End)
    }

    /// Look at the open microphone's sound: the words said so far when there is news of them,
    /// as they go (not settled) or at a pause (settled).
    pub(super) fn look(&mut self) -> Option<(String, bool)> {
        // The model did not load: nothing will read this sound.
        if self.failed {
            self.open = None;
            return None;
        }
        let capture = self.open.as_ref()?;
        let rate = capture.rate;
        let (length, voiced, spoken) = capture.look()?;
        if (spoken as f32) < VOICE_LEAST_SECONDS * rate as f32 {
            return None;
        }
        let pause = (PAUSE_SECONDS * rate as f32) as usize;
        let when = if voiced > self.settled_at && length >= voiced + pause {
            When::Pause
        } else if voiced > self.read && Instant::now() >= self.next && length as f32 >= LEAST_SECONDS * rate as f32 {
            When::Going
        } else {
            return None;
        };
        let (sound, stats) = capture.copy()?;
        self.reading(&sound, rate, stats, when)
    }

    /// The words in `sound` (one channel, at [`RATE`]), read whole; none when there is no
    /// recogniser. For test files.
    #[cfg(all(feature = "speech-system", not(feature = "store")))]
    pub(super) fn read(&mut self, sound: &[f32]) -> Option<String> {
        if !self.load() {
            return None;
        }
        Some(self.recogniser.as_ref()?.read(sound))
    }

    /// Read `sound` (at `rate`): its words, when they are news, and whether they are settled.
    fn reading(&mut self, sound: &[f32], rate: u32, stats: Stats, when: When) -> Option<(String, bool)> {
        if !self.load() {
            return None;
        }
        let recogniser = self.recogniser.as_ref()?;
        let seconds = sound.len() as f32 / rate.max(1) as f32;
        let began = Instant::now();
        let text = recogniser.read(&resample(sound, rate));
        let took = began.elapsed();
        self.read = sound.len();
        // The longer a reading takes, the longer until the next one as it goes: the frames
        // keep most of the cores.
        self.next = Instant::now() + LIVE_EVERY.max(2 * took);
        let (quiet, loudest) = (stats.quiet, stats.loudest);
        // What was said is in the log of a build made to be tried, never of the store's.
        #[cfg(not(feature = "store"))]
        log::info!("SolidCraft headset: heard {text:?} ({seconds:.1} s of sound, read in {} ms {when:?}; level {quiet:.4} to {loudest:.4})", took.as_millis());
        #[cfg(feature = "store")]
        log::info!("SolidCraft headset: {seconds:.1} s of sound read in {} ms {when:?}; level {quiet:.4} to {loudest:.4}", took.as_millis());
        let settles = when != When::Going;
        if settles {
            self.settled_at = sound.len();
        }
        // The same words are given once as they go and once settled.
        let news = if settles { self.settled.as_ref() != Some(&text) } else { self.sent.as_ref() != Some(&text) };
        if text.is_empty() || !news {
            return None;
        }
        self.sent = Some(text.clone());
        if settles {
            self.settled = Some(text.clone());
        }
        Some((text, settles))
    }
}

/// When what was said is read: while the speech is going on (its words only shown), at a
/// pause in it, and when the microphone closes (its words settled).
#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    Going,
    Pause,
    End,
}

/// `sound` at `rate` as sound at [`RATE`]: each new sample the mean of the old ones it spans
/// (which also keeps what is too high for the new rate out of it) when the rate goes down,
/// the old samples as they are when it is the same or lower.
fn resample(sound: &[f32], rate: u32) -> Vec<f32> {
    if rate <= RATE || sound.is_empty() {
        return sound.to_vec();
    }
    let step = f64::from(rate) / f64::from(RATE);
    let count = (sound.len() as f64 / step) as usize;
    (0..count)
        .map(|i| {
            let from = ((i as f64 * step) as usize).min(sound.len() - 1);
            let to = (((i + 1) as f64 * step) as usize).clamp(from + 1, sound.len());
            let span = sound.get(from..to).unwrap_or_default();
            span.iter().sum::<f32>() / span.len().max(1) as f32
        })
        .collect()
}

use engine::Recogniser;

/// The speech recogniser (sherpa-onnx, with a whole-clip transducer model): the model in a
/// folder, and the words in a stretch of sound.
mod engine {
    use std::path::Path;

    use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};

    /// The threads a reading runs on: two of the headset's cores read a sentence in a fifth of a
    /// second, and the frames keep the rest.
    const THREADS: i32 = 2;

    pub(super) struct Recogniser(OfflineRecognizer);

    impl Recogniser {
        /// The recogniser with the model in `model` (`encoder.onnx`, `decoder.onnx`,
        /// `joiner.onnx`, `tokens.txt`).
        pub(super) fn load(model: &Path) -> Result<Recogniser, String> {
            let file = |name: &str| Some(model.join(name).to_string_lossy().into_owned());
            let mut config = OfflineRecognizerConfig::default();
            config.model_config.transducer = OfflineTransducerModelConfig { encoder: file("encoder.onnx"), decoder: file("decoder.onnx"), joiner: file("joiner.onnx") };
            config.model_config.tokens = file("tokens.txt");
            config.model_config.num_threads = THREADS;
            OfflineRecognizer::create(&config).map(Recogniser).ok_or_else(|| format!("the recogniser did not take the model in {}", model.display()))
        }

        /// The words in `sound` (one channel, 16 kHz); none when it cannot be read.
        pub(super) fn read(&self, sound: &[f32]) -> String {
            let stream = self.0.create_stream();
            stream.accept_waveform(16_000, sound);
            self.0.decode(&stream);
            stream.get_result().map(|result| result.text).unwrap_or_default()
        }
    }
}
