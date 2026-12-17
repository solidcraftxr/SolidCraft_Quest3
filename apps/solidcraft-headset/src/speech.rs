//! Sizes said aloud (`solidcraft-vr-ui`'s `spoken_sizes`): the microphone and the speech
//! recogniser, on a thread of their own, so a frame never waits for either.
//!
//! The frames tell the thread when to open the microphone (a press draws, or the right thumb is
//! on its rest) and when to close it; the thread sends back the words, which the frames read as
//! sizes, and keeps the microphone's level where the frames show it. What was said so far is
//! read every half second while the speech goes on, to be shown as it is said; at each pause in
//! the speech it is read as settled, so its sizes are in the shape while the press still holds
//! it, and once more when the microphone closes, if more was said since. The same words are sent
//! once, and silence sends nothing. The microphone is open only between the two, and what it hears is
//! read on the headset and kept nowhere.
//!
//! Built only with the `speech` feature, on Android (`cargo xtask headset build` with
//! `SOLIDCRAFT_HEADSET_SPEECH_LIBS` naming the recogniser's libraries). The recogniser's model
//! is not in the package: it is read from the folder `speech` of the app's external files folder
//! (`encoder.onnx`, `decoder.onnx`, `joiner.onnx`, `tokens.txt`, put there with `adb push`), and
//! with no model there nothing listens.

use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use std::sync::mpsc::{Receiver, Sender};

/// The frames' ends of the speech thread (`solidcraft_vr_ui::Vr::hear`).
pub struct Speech {
    /// What was said: all of it since the microphone opened, each time more of it was read, and
    /// whether that is settled (read at a pause or when the microphone closed) or the speech
    /// still goes on, and which opening of the microphone it was said in (the first is 1).
    pub words: Receiver<(String, bool, u32)>,
    /// True opens the microphone; false closes it and has what was said read.
    pub listen: Sender<bool>,
    /// The open microphone's level: the root mean square of its latest sound, as an `f32`'s bits.
    pub level: Arc<AtomicU32>,
}

#[cfg(all(target_os = "android", feature = "speech"))]
pub use ears::start;

#[cfg(all(target_os = "android", feature = "speech"))]
mod ears {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    use super::Speech;
    use super::engine::Recogniser;

    /// The rate the recogniser's model reads (samples a second).
    const RATE: u32 = 16_000;

    /// The most that is kept of one go at speaking (seconds): what comes after is dropped.
    const MOST_SECONDS: usize = 30;

    /// Less sound than this (seconds) is no speech: a click of the trigger, a brush of the thumb.
    const LEAST_SECONDS: f32 = 0.3;

    /// How often the open microphone's sound is looked at for a pause.
    const LOOK_EVERY: Duration = Duration::from_millis(40);

    /// A pause this long (seconds) after speech has what was said so far read and settled.
    const PAUSE_SECONDS: f32 = 0.35;

    /// While speech goes on, what was said so far is read this often at most, to be shown.
    const LIVE_EVERY: Duration = Duration::from_millis(500);

    /// Sound is speech when its level is this many times the quietest heard since the microphone
    /// opened, and at least this (the root mean square, 1 the loudest; a quiet room reads 0.0003
    /// on the headset's microphone).
    const VOICE_OVER_QUIET: f32 = 4.0;
    const VOICE_LEAST: f32 = 0.002;

    /// Less speech than this in all (seconds) is none: a button's click, a knock. Nothing is read
    /// before there is this much, so silence gives no words (a recogniser makes "and" of it).
    const VOICE_LEAST_SECONDS: f32 = 0.15;

    /// Start the speech thread with the model in `model`: the frames' ends of it, or nothing
    /// (with why in the log) when the model is not there or the thread cannot start.
    pub fn start(model: PathBuf) -> Option<Speech> {
        let files = ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"];
        if let Some(missing) = files.iter().find(|name| !model.join(name).is_file()) {
            log::info!("SolidCraft headset: no speech: {} is not there", model.join(missing).display());
            return None;
        }
        let (listen, asked) = mpsc::channel();
        let (heard, words) = mpsc::channel();
        let level = Arc::new(AtomicU32::new(0));
        let shown = level.clone();
        let thread = std::thread::Builder::new().name("solidcraft-headset-speech".into()).spawn(move || run(&model, &asked, &heard, &shown));
        match thread {
            Ok(_) => Some(Speech { words, listen, level }),
            Err(e) => {
                log::warn!("SolidCraft headset: no speech: no thread for it: {e}");
                None
            }
        }
    }

    /// The thread: the recogniser is loaded once, then the microphone is opened and closed as
    /// the frames ask, and what is said meanwhile is read as it goes, at its pauses and at the
    /// end, and sent to them.
    fn run(model: &Path, asked: &Receiver<bool>, heard: &Sender<(String, bool, u32)>, level: &Arc<AtomicU32>) {
        let began = Instant::now();
        let recogniser = match Recogniser::load(model) {
            Ok(recogniser) => recogniser,
            Err(why) => {
                log::warn!("SolidCraft headset: no speech: {why}");
                return;
            }
        };
        log::info!("SolidCraft headset: speech is ready (the model loaded in {} ms)", began.elapsed().as_millis());
        let mut open: Option<Capture> = None;
        // Of the open microphone's sound: how much had come (its samples) at the last reading
        // and at the last settled one, the words sent last and the settled ones sent last, and
        // when the next reading as it goes may be.
        let (mut read, mut settled_at) = (0, 0);
        let (mut sent, mut settled): (Option<String>, Option<String>) = (None, None);
        let mut next = Instant::now();
        // How often it was asked to open the microphone: what is heard is sent with it, so the
        // frames can tell the words of an opening they gave up from the next one's.
        let mut opening = 0u32;
        loop {
            // With the microphone open its sound is looked at every little while; closed, the
            // thread only waits to be asked.
            let asked_for = if open.is_some() { asked.recv_timeout(LOOK_EVERY) } else { asked.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            let (sound, rate, stats, when) = match asked_for {
                Ok(true) => {
                    opening = opening.wrapping_add(1);
                    (read, settled_at, sent, settled, next) = (0, 0, None, None, Instant::now() + LIVE_EVERY);
                    open = match Capture::open(level.clone()) {
                        Ok(capture) => Some(capture),
                        Err(why) => {
                            log::warn!("SolidCraft headset: the microphone did not open: {why}");
                            None
                        }
                    };
                    continue;
                }
                Ok(false) => {
                    level.store(0, Ordering::Relaxed);
                    let Some(capture) = open.take() else { continue };
                    let (sound, rate, stats) = capture.finish();
                    let seconds = sound.len() as f32 / rate.max(1) as f32;
                    // More was said since the last settled reading.
                    if !(seconds >= LEAST_SECONDS && stats.voiced > settled_at && stats.spoken as f32 >= VOICE_LEAST_SECONDS * rate as f32) {
                        #[cfg(not(feature = "store"))]
                        if settled.is_none() {
                            log::info!("SolidCraft headset: nothing said in {seconds:.1} s of sound (level {:.4} to {:.4})", stats.quiet, stats.loudest);
                        }
                        continue;
                    }
                    (sound, rate, stats, When::End)
                }
                Err(RecvTimeoutError::Timeout) => {
                    let Some(capture) = &open else { continue };
                    let Some((length, voiced, spoken)) = capture.look() else { continue };
                    if (spoken as f32) < VOICE_LEAST_SECONDS * capture.rate as f32 {
                        continue;
                    }
                    let pause = (PAUSE_SECONDS * capture.rate as f32) as usize;
                    let when = if voiced > settled_at && length >= voiced + pause {
                        When::Pause
                    } else if voiced > read && Instant::now() >= next && length as f32 >= LEAST_SECONDS * capture.rate as f32 {
                        When::Going
                    } else {
                        continue;
                    };
                    let Some((sound, stats)) = capture.copy() else { continue };
                    (sound, capture.rate, stats, when)
                }
                Err(RecvTimeoutError::Disconnected) => break,
            };
            let seconds = sound.len() as f32 / rate.max(1) as f32;
            let began = Instant::now();
            let text = recogniser.read(&resample(&sound, rate));
            let took = began.elapsed();
            read = sound.len();
            // The longer a reading takes, the longer until the next one as it goes: the frames
            // keep most of the cores.
            next = Instant::now() + LIVE_EVERY.max(2 * took);
            let (quiet, loudest) = (stats.quiet, stats.loudest);
            // What was said is in the log of a build made to be tried, never of the store's.
            #[cfg(not(feature = "store"))]
            log::info!("SolidCraft headset: heard {text:?} ({seconds:.1} s of sound, read in {} ms {when:?}; level {quiet:.4} to {loudest:.4})", took.as_millis());
            #[cfg(feature = "store")]
            log::info!("SolidCraft headset: {seconds:.1} s of sound read in {} ms {when:?}; level {quiet:.4} to {loudest:.4}", took.as_millis());
            let settles = when != When::Going;
            if settles {
                settled_at = sound.len();
            }
            // The same words are sent once as they go and once settled.
            let news = if settles { settled.as_ref() != Some(&text) } else { sent.as_ref() != Some(&text) };
            if text.is_empty() || !news {
                continue;
            }
            sent = Some(text.clone());
            if settles {
                settled = Some(text.clone());
            }
            if heard.send((text, settles, opening)).is_err() {
                break;
            }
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

    /// The open microphone's sound so far.
    struct Sound {
        /// One channel, at the microphone's own rate.
        samples: Vec<f32>,
        /// How much of it there was when speech was last heard, and how much of it is speech.
        voiced: usize,
        spoken: usize,
        /// The quietest and the loudest piece's level since the microphone opened.
        quiet: f32,
        loudest: f32,
    }

    /// What the levels of a stretch of sound were.
    #[derive(Clone, Copy)]
    struct Stats {
        voiced: usize,
        spoken: usize,
        quiet: f32,
        loudest: f32,
    }

    impl Sound {
        fn stats(&self) -> Stats {
            Stats { voiced: self.voiced, spoken: self.spoken, quiet: if self.quiet.is_finite() { self.quiet } else { 0.0 }, loudest: self.loudest }
        }
    }

    /// The microphone, open: its sound gathers until [`Capture::finish`].
    struct Capture {
        stream: cpal::Stream,
        sound: Arc<Mutex<Sound>>,
        rate: u32,
    }

    impl Capture {
        /// Open the microphone; its level goes to `level` as its sound comes.
        fn open(level: Arc<AtomicU32>) -> Result<Capture, String> {
            let device = cpal::default_host().default_input_device().ok_or("the headset names no microphone")?;
            let config = device.default_input_config().map_err(|e| e.to_string())?;
            let rate = u32::from(config.sample_rate());
            let channels = usize::from(config.channels()).max(1);
            let most = rate as usize * MOST_SECONDS;
            let sound = Arc::new(Mutex::new(Sound { samples: Vec::new(), voiced: 0, spoken: 0, quiet: f32::INFINITY, loudest: 0.0 }));
            let wrong = |e: cpal::Error| log::warn!("SolidCraft headset: the microphone: {e}");
            let stream = match config.sample_format() {
                cpal::SampleFormat::F32 => {
                    let into = sound.clone();
                    device.build_input_stream(
                        config.config(),
                        move |data: &[f32], _: &cpal::InputCallbackInfo| {
                            keep(&into, &level, most, data.chunks(channels).map(|frame| frame.iter().sum::<f32>() / channels as f32));
                        },
                        wrong,
                        None,
                    )
                }
                cpal::SampleFormat::I16 => {
                    let into = sound.clone();
                    device.build_input_stream(
                        config.config(),
                        move |data: &[i16], _: &cpal::InputCallbackInfo| {
                            keep(&into, &level, most, data.chunks(channels).map(|frame| frame.iter().map(|s| f32::from(*s) / 32768.0).sum::<f32>() / channels as f32));
                        },
                        wrong,
                        None,
                    )
                }
                other => return Err(format!("the microphone's samples are {other:?}")),
            }
            .map_err(|e| e.to_string())?;
            stream.play().map_err(|e| e.to_string())?;
            Ok(Capture { stream, sound, rate })
        }

        /// How much sound there is so far, how much there was when speech was last heard, and
        /// how much of it is speech.
        fn look(&self) -> Option<(usize, usize, usize)> {
            let sound = self.sound.lock().ok()?;
            Some((sound.samples.len(), sound.voiced, sound.spoken))
        }

        /// A copy of the sound so far, and its levels.
        fn copy(&self) -> Option<(Vec<f32>, Stats)> {
            let sound = self.sound.lock().ok()?;
            Some((sound.samples.clone(), sound.stats()))
        }

        /// Close the microphone: what it heard, its rate and its levels.
        fn finish(self) -> (Vec<f32>, u32, Stats) {
            drop(self.stream);
            match self.sound.lock() {
                Ok(mut sound) => {
                    let stats = sound.stats();
                    (std::mem::take(&mut sound.samples), self.rate, stats)
                }
                Err(_) => (Vec::new(), self.rate, Stats { voiced: 0, spoken: 0, quiet: 0.0, loudest: 0.0 }),
            }
        }
    }

    /// `frames` (one channel) after what `into` holds, up to `most` samples; their level goes to
    /// `level`, and is marked as speech when it is well over the quietest so far.
    fn keep(into: &Mutex<Sound>, level: &AtomicU32, most: usize, frames: impl Iterator<Item = f32>) {
        let Ok(mut sound) = into.lock() else { return };
        let from = sound.samples.len();
        sound.samples.extend(frames.take(most.saturating_sub(from)));
        let piece = sound.samples.get(from..).unwrap_or_default();
        if piece.is_empty() {
            return;
        }
        let (loud, length) = ((piece.iter().map(|s| s * s).sum::<f32>() / piece.len() as f32).sqrt(), piece.len());
        if !loud.is_finite() {
            return;
        }
        level.store(loud.to_bits(), Ordering::Relaxed);
        sound.quiet = sound.quiet.min(loud);
        sound.loudest = sound.loudest.max(loud);
        if loud > (sound.quiet * VOICE_OVER_QUIET).max(VOICE_LEAST) {
            sound.voiced = sound.samples.len();
            sound.spoken += length;
        }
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
}

/// The speech recogniser (sherpa-onnx, with a whole-clip transducer model): the model in a
/// folder, and the words in a stretch of sound.
#[cfg(all(target_os = "android", feature = "speech"))]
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
