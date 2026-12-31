//! The headset's microphone, read with `cpal`: while it is open its sound gathers, with its
//! level and how much of it is speech. The app's own recogniser reads the whole of it
//! (`own.rs`). For the headset's own recogniser it is taken piece by piece and handed over
//! (`system.rs`), so that the service need not open the microphone itself, which it does with a
//! sound of its own each time.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Sound is speech when its level is this many times the quietest heard since the microphone
/// opened, and at least this (the root mean square, 1 the loudest; a quiet room reads 0.0003
/// on the headset's microphone).
const VOICE_OVER_QUIET: f32 = 4.0;
const VOICE_LEAST: f32 = 0.002;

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
    /// The level is shown no more ([`Capture::hush`]).
    hushed: bool,
}

/// What the levels of a stretch of sound were: how much of it there was when speech was last
/// heard, how much of it is speech (samples), and the quietest and the loudest piece's level.
// How much is speech is read by the app's own recogniser only.
#[cfg_attr(not(feature = "speech"), allow(dead_code))]
#[derive(Clone, Copy)]
pub(super) struct Stats {
    pub(super) voiced: usize,
    pub(super) spoken: usize,
    pub(super) quiet: f32,
    pub(super) loudest: f32,
}

impl Sound {
    fn stats(&self) -> Stats {
        Stats { voiced: self.voiced, spoken: self.spoken, quiet: if self.quiet.is_finite() { self.quiet } else { 0.0 }, loudest: self.loudest }
    }
}

/// The microphone, open: its sound gathers until it is taken or the microphone is let go.
pub(super) struct Capture {
    /// Held for as long as the microphone is open: dropped, it closes.
    _stream: cpal::Stream,
    sound: Arc<Mutex<Sound>>,
    /// Its samples a second.
    pub(super) rate: u32,
}

impl Capture {
    /// Open the microphone; its level goes to `level` as its sound comes. At most `most_seconds`
    /// of sound are kept that nobody took: what comes after is dropped.
    pub(super) fn open(level: Arc<AtomicU32>, most_seconds: usize) -> Result<Capture, String> {
        let device = cpal::default_host().default_input_device().ok_or("the headset names no microphone")?;
        let config = device.default_input_config().map_err(|e| e.to_string())?;
        let rate = u32::from(config.sample_rate());
        let channels = usize::from(config.channels()).max(1);
        let most = (rate as usize).saturating_mul(most_seconds);
        let sound = Arc::new(Mutex::new(Sound { samples: Vec::new(), voiced: 0, spoken: 0, quiet: f32::INFINITY, loudest: 0.0, hushed: false }));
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
        Ok(Capture { _stream: stream, sound, rate })
    }

    /// How much sound there is so far, how much there was when speech was last heard, and
    /// how much of it is speech.
    #[cfg(feature = "speech")]
    pub(super) fn look(&self) -> Option<(usize, usize, usize)> {
        let sound = self.sound.lock().ok()?;
        Some((sound.samples.len(), sound.voiced, sound.spoken))
    }

    /// A copy of the sound so far, and its levels.
    #[cfg(feature = "speech")]
    pub(super) fn copy(&self) -> Option<(Vec<f32>, Stats)> {
        let sound = self.sound.lock().ok()?;
        Some((sound.samples.clone(), sound.stats()))
    }

    /// Close the microphone: what it heard, its rate and its levels.
    #[cfg(feature = "speech")]
    pub(super) fn finish(self) -> (Vec<f32>, u32, Stats) {
        let Capture { _stream: stream, sound, rate } = self;
        drop(stream);
        match sound.lock() {
            Ok(mut sound) => {
                let stats = sound.stats();
                (std::mem::take(&mut sound.samples), rate, stats)
            }
            Err(_) => (Vec::new(), rate, Stats { voiced: 0, spoken: 0, quiet: 0.0, loudest: 0.0 }),
        }
    }

    /// The sound that came since it was last taken: it is kept here no longer.
    #[cfg(feature = "speech-system")]
    pub(super) fn drain(&self) -> Vec<f32> {
        self.sound.lock().map(|mut sound| std::mem::take(&mut sound.samples)).unwrap_or_default()
    }

    /// Its level is shown no more (the microphone is asked to close; its last sound still comes).
    #[cfg(feature = "speech-system")]
    pub(super) fn hush(&self, level: &AtomicU32) {
        if let Ok(mut sound) = self.sound.lock() {
            sound.hushed = true;
        }
        level.store(0, Ordering::Relaxed);
    }

    /// The levels so far.
    #[cfg(feature = "speech-system")]
    pub(super) fn stats(&self) -> Option<Stats> {
        self.sound.lock().ok().map(|sound| sound.stats())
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
    if !sound.hushed {
        level.store(loud.to_bits(), Ordering::Relaxed);
    }
    sound.quiet = sound.quiet.min(loud);
    sound.loudest = sound.loudest.max(loud);
    if loud > (sound.quiet * VOICE_OVER_QUIET).max(VOICE_LEAST) {
        sound.voiced = sound.samples.len();
        sound.spoken += length;
    }
}
