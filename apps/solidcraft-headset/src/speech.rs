//! Sizes said aloud (`solidcraft-vr-ui`'s `spoken_sizes`): the microphone and a speech
//! recogniser, on a thread of their own, so a frame never waits for either.
//!
//! The frames tell the thread when to open the microphone (a press draws, or the right thumb is
//! on its rest) and when to close it; the thread sends back the words, which the frames read as
//! sizes, and keeps the microphone's level where the frames show it. The words are all that was
//! said since the microphone opened, sent each time more of them is known: as they are said
//! (only shown), and settled at each pause and when the microphone closes. The same words are
//! sent once, and silence sends nothing. Once nothing more can come of an opening an empty settled
//! message says so. The microphone is open only between the two, and what it hears is read on the
//! headset and kept nowhere.
//!
//! There are two recognisers, and each opening of the microphone goes to one of them:
//! - the headset's own on-device one (`system`: Android's `android.speech`, which on a Meta
//!   headset is Horizon OS's, from version 210). It is tried first where the headset has it;
//! - the app's own (`own`: sherpa-onnx with a model pushed to the headset), which is used where
//!   the headset has none, where that one is switched off (`SYSTEM_SPEECH` in the settings menu),
//!   and for a while after it failed. When it fails while the microphone is still held, the
//!   app's own hears the rest of that hold. Where there is no recogniser of the app's own (no
//!   model on the headset), the headset's is simply tried again at the next opening.
//!
//! The microphone is the app's for both (`microphone`): the app's own recogniser reads its
//! sound itself, and the headset's is handed it as it comes. (Left to open the microphone
//! itself, the headset's recogniser plays a sound of its own at every opening and close;
//! `SYSTEM_OWN_MICROPHONE` in the settings menu, off, has it do so.)
//!
//! The headset's recogniser hears only once a session starts, and its last words come a moment
//! after the close. So an opening that was closed again before the thread got to it is passed
//! over (nobody heard it), and with the microphone wanted again the last words of the opening
//! before get a short time only.
//!
//! Each is built in only with its feature, on Android: `speech` for the app's own (`cargo xtask
//! headset build` with `SOLIDCRAFT_HEADSET_SPEECH_LIBS` naming its libraries; its model is read
//! from the folder `speech` of the app's external files folder), `speech-system` for the
//! headset's (the same build, where it can compile the app's one Java class). With neither, or
//! with neither there on the headset, nothing listens.

use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use std::sync::mpsc::{Receiver, Sender};

use solidcraft_vr::spoken::Trust;

/// The frames' ends of the speech thread (`solidcraft_vr_ui::Vr::hear`).
pub struct Speech {
    /// What was said: all of it since the microphone opened, each time more of it was read, and
    /// whether that is settled (read at a pause or when the microphone closed) or the speech
    /// still goes on, or whether it is doubted that it was said at all, and which opening of the
    /// microphone it was said in (the first is 1). Empty and settled: that opening is over.
    pub words: Receiver<(String, Trust, u32)>,
    /// True opens the microphone; false closes it and has what was said read.
    pub listen: Sender<bool>,
    /// The open microphone's level: the root mean square of its latest sound, as an `f32`'s bits.
    pub level: Arc<AtomicU32>,
}

#[cfg(all(target_os = "android", any(feature = "speech", feature = "speech-system")))]
pub use ears::start;

#[cfg(all(target_os = "android", any(feature = "speech", feature = "speech-system")))]
mod microphone;

#[cfg(all(target_os = "android", feature = "speech"))]
mod own;
#[cfg(all(target_os = "android", feature = "speech-system", not(feature = "speech")))]
#[path = "speech/no_own.rs"]
mod own;

#[cfg(all(target_os = "android", feature = "speech-system"))]
mod system;
#[cfg(all(target_os = "android", feature = "speech", not(feature = "speech-system")))]
#[path = "speech/no_system.rs"]
mod system;

#[cfg(all(target_os = "android", feature = "speech-system", not(feature = "store")))]
mod clips;

#[cfg(all(target_os = "android", any(feature = "speech", feature = "speech-system")))]
mod ears {
    use std::collections::VecDeque;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::time::{Duration, Instant};

    use android_activity::AndroidApp;

    use super::Speech;
    use super::Trust;
    use super::own::Own;
    use super::system::{Going, Java, System};

    /// How often the headset's own recogniser's events are taken while it has the microphone.
    const STEP: Duration = Duration::from_millis(20);

    /// The longest the app's own recogniser stands in for the headset's before that is tried
    /// again (seconds): the wait doubles with each time in a row that it gave up.
    const LONGEST_WAIT: f64 = 3600.0;

    /// With the microphone wanted again, the last words of the opening before are waited for
    /// this long after its close at most (seconds); they come within about a third of a second.
    const HURRY: f64 = 0.6;

    /// How often the idle thread looks whether the app's own model is to be loaded ahead.
    const IDLE: Duration = Duration::from_secs(1);

    /// How many give-ups in a row are told in the log where nothing stands in.
    const MOST_TOLD: u32 = 5;

    /// Start the speech thread for `app`, the app's own recogniser's model in `model`: the
    /// frames' ends of it, or nothing (with why in the log) when there is neither a model nor a
    /// way to the headset's own recogniser, or the thread cannot start.
    pub fn start(app: &AndroidApp, model: PathBuf) -> Option<Speech> {
        let own = match Own::new(model.clone()) {
            Ok(own) => Some(own),
            Err(why) => {
                log::info!("SolidCraft headset: speech: no recogniser of the app's own: {why}");
                None
            }
        };
        let java = Java::of(app);
        if own.is_none() && java.is_none() {
            log::info!("SolidCraft headset: no speech: neither recogniser is there");
            return None;
        }
        let (listen, asked) = mpsc::channel();
        let (heard, words) = mpsc::channel();
        let level = Arc::new(AtomicU32::new(0));
        let shown = level.clone();
        let thread = std::thread::Builder::new().name("solidcraft-headset-speech".into()).spawn(move || run(&model, own, java, &asked, &heard, &shown));
        match thread {
            Ok(_) => Some(Speech { words, listen, level }),
            Err(e) => {
                log::warn!("SolidCraft headset: no speech: no thread for it: {e}");
                None
            }
        }
    }

    /// Which recogniser has the microphone.
    #[derive(Clone, Copy, PartialEq)]
    enum With {
        Neither,
        System,
        Own,
    }

    /// The app's own recogniser's `text` after `before`, a space between them where both have words.
    fn after(before: &str, (text, settled): (String, bool)) -> (String, Trust) {
        (if before.is_empty() { text } else { format!("{before} {text}") }, Trust::of(settled))
    }

    /// The thread: the microphone is opened and closed as the frames ask, each opening with the
    /// headset's own recogniser where that is there, wanted and working, else with the app's
    /// own; what is said meanwhile is sent to the frames as it is known.
    fn run(model: &std::path::Path, mut own: Option<Own>, java: Option<Java>, asked: &Receiver<bool>, heard: &Sender<(String, Trust, u32)>, level: &Arc<AtomicU32>) {
        use solidcraft_vr::system_speech as rules;
        let mut system = java.and_then(System::find);
        // How often it was asked to open the microphone: what is heard is sent with it, so the
        // frames can tell the words of an opening they gave up from the next one's.
        let mut opening = 0u32;
        // That opening is under way: the frames are told once it is over.
        let mut under_way = false;
        // Test files, where some wait: heard before anything else, the microphone closed.
        #[cfg(all(feature = "speech-system", not(feature = "store")))]
        if let Some(system) = system.as_mut() {
            let folder = model.join("input");
            let files = super::clips::waiting(&folder);
            if !files.is_empty() {
                super::clips::run(&folder, &files, system, own.as_mut());
                // What the frames asked meanwhile is too late to act on; the openings are counted.
                opening = opening.wrapping_add(asked.try_iter().filter(|open| *open).count() as u32);
            }
        }
        let _ = model;
        // The app's own recogniser is loaded now where it is the only one, so its first words
        // do not wait for its model; else when the thread first idles with it wanted (below:
        // the settings are not read yet at this point).
        if system.is_none()
            && let Some(own_now) = own.as_mut()
            && !own_now.load()
        {
            own = None;
        }
        if system.is_none() && own.is_none() {
            log::info!("SolidCraft headset: no speech: neither recogniser is there");
            return;
        }
        if let Some(system) = &system
            && !system.permitted()
        {
            log::info!("SolidCraft headset: speech: the app may not use the microphone yet: the headset asks");
            system.ask();
        }
        let mut with = With::Neither;
        // The headset's recogniser gave up: the app's own stands in until this, and how often
        // in a row it gave up.
        let mut off: Option<Instant> = None;
        let mut gave_up = 0u32;
        let mut said: Vec<(String, Trust)> = Vec::new();
        // What the frames asked and was not got to yet.
        let mut queued: VecDeque<bool> = VecDeque::new();
        // The words the headset's recogniser settled in this opening, and (it gave up with the
        // microphone held) the ones the app's own, which hears the rest, says its own after.
        let mut settled_so_far = String::new();
        let mut carried = String::new();
        let mut told_no_permission = false;
        loop {
            queued.extend(asked.try_iter());
            // The headset's recogniser still reads the end of the last opening: what the frames
            // ask meanwhile waits, one opening at a time.
            let finishing = with == With::System && system.as_ref().is_some_and(System::finishing);
            let asked_for = if finishing {
                // The microphone is wanted again: the last words get only so long.
                if queued.contains(&true)
                    && let Some(system) = system.as_mut()
                {
                    system.hurry(HURRY);
                }
                std::thread::sleep(STEP);
                Err(RecvTimeoutError::Timeout)
            } else if let Some(ask) = queued.pop_front() {
                Ok(ask)
            } else {
                match with {
                    With::Neither => asked.recv_timeout(IDLE),
                    With::System => asked.recv_timeout(STEP),
                    With::Own => asked.recv_timeout(Own::LOOK_EVERY),
                }
            };
            // The app's own recogniser can hear, and it stands in for the headset's.
            let own_hears = own.as_ref().is_some_and(Own::usable);
            let stands_in = own_hears && off.is_some_and(|until| Instant::now() < until);
            match asked_for {
                Ok(true) => {
                    opening = opening.wrapping_add(1);
                    under_way = true;
                    settled_so_far.clear();
                    carried.clear();
                    // Asked to open with no close before: the microphone that is open goes.
                    match with {
                        With::System => system.iter_mut().for_each(System::cancel),
                        With::Own => drop(own.as_mut().and_then(|own| own.close(level))),
                        With::Neither => {}
                    }
                    with = With::Neither;
                    queued.extend(asked.try_iter());
                    if queued.front() == Some(&false) {
                        // Closed again before it was got to: nobody heard anything of it.
                        queued.pop_front();
                    } else if let Some(system) = system.as_mut().filter(|system| rules::wanted() && !stands_in && system.permitted()) {
                        system.open(level);
                        with = With::System;
                    } else if let Some(own) = own.as_mut() {
                        own.open(level);
                        with = With::Own;
                    } else if !told_no_permission {
                        told_no_permission = true;
                        log::warn!("SolidCraft headset: speech: nothing listens: the app may not use the microphone, or the headset's recogniser is switched off");
                    }
                }
                Ok(false) => match with {
                    // Its last words come in the steps that follow.
                    With::System => system.iter_mut().for_each(|system| system.close(level)),
                    With::Own => {
                        said.extend(own.as_mut().and_then(|own| own.close(level)).map(|words| after(&carried, words)));
                        with = With::Neither;
                    }
                    With::Neither => {}
                },
                Err(RecvTimeoutError::Timeout) => match with {
                    With::Own => said.extend(own.as_mut().and_then(Own::look).map(|words| after(&carried, words))),
                    // Idle: the app's own model is loaded ahead where it is the one that hears
                    // next (some seconds, which a held microphone would wait for).
                    With::Neither => {
                        if (system.is_none() || !rules::wanted() || stands_in)
                            && let Some(own) = own.as_mut()
                        {
                            own.load();
                        }
                    }
                    With::System => {}
                },
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if with == With::System
                && let Some(system) = system.as_mut()
            {
                let going = system.step(level, &mut said);
                if let Some((text, _)) = said.iter().rev().find(|(_, trust)| *trust == Trust::Settled) {
                    settled_so_far.clone_from(text);
                }
                match going {
                    Going::On => {}
                    Going::Ended { well } => {
                        with = With::Neither;
                        if well {
                            (off, gave_up) = (None, 0);
                        }
                    }
                    Going::GaveUp { held, why } => {
                        with = With::Neither;
                        gave_up = gave_up.saturating_add(1);
                        if own_hears {
                            let wait = (rules::retry_seconds() * f64::from(1u32 << (gave_up.min(12) - 1))).min(LONGEST_WAIT);
                            off = Some(Instant::now() + Duration::from_secs_f64(wait));
                            log::warn!("SolidCraft headset: speech: the headset's own recogniser gave up ({why}): the app's own recogniser is used for {wait:.0} s");
                        } else {
                            // Nothing to stand in: better tried again than deaf.
                            off = None;
                            if gave_up <= MOST_TOLD {
                                log::warn!("SolidCraft headset: speech: the headset's own recogniser gave up ({why}); no recogniser of the app's own stands in: tried again at the next opening");
                            }
                        }
                        // The microphone is still held: the app's own recogniser hears the rest.
                        if held
                            && own_hears
                            && let Some(own) = own.as_mut()
                        {
                            carried.clone_from(&settled_so_far);
                            own.open(level);
                            with = With::Own;
                        }
                    }
                }
            }
            if with == With::Neither {
                level.store(0, Ordering::Relaxed);
            }
            for (text, trust) in said.drain(..) {
                if heard.send((text, trust, opening)).is_err() {
                    return;
                }
            }
            // Nobody hears it any more, its last words sent (or nothing listens at all).
            if with == With::Neither && std::mem::take(&mut under_way) && heard.send((String::new(), Trust::Settled, opening)).is_err() {
                return;
            }
        }
    }
}
