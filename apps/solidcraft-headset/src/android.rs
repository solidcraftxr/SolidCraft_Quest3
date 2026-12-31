//! The entry point Android calls (NativeActivity, through android-activity), and the log (logcat,
//! tag `SolidCraft`). The frames run on a thread of their own; the thread Android started the app
//! on reads the activity's events and answers its input, whatever a frame is doing, and tells the
//! frames' thread what the activity's life asks. Returning finishes the activity.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent};

use crate::control;
use crate::host::{self, Life};
use crate::storage::Dirs;

/// How long a destroyed activity waits for the frames' thread to end the session and write what
/// it keeps, before the activity finishes without it.
const STOP_WAIT: Duration = Duration::from_secs(2);

/// How much longer the process waits, once the activity has finished, for a frames' thread that
/// was still closing, before the process ends anyway.
const LATE_WAIT: Duration = Duration::from_secs(10);

/// Android's NativeActivity starts the app here, on a thread of its own.
// The glue finds the entry point by its unmangled name, which has no safe form.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("SolidCraft"));
    // A panic's message goes to standard error, which Android drops: it goes to the log too.
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("SolidCraft headset: {info}");
        report(info);
    }));
    // The app's own files folder: Android sets no HOME or XDG folders, so SolidCraft is told
    // where its data and cache folders are, before anything reads them.
    // Designs are kept in the external files folder, which a computer on the cable reaches.
    let dirs = app.internal_data_path().map(|files| match app.external_data_path() {
        Some(shared) => Dirs::under(&files).sharing(&shared),
        None => Dirs::under(&files),
    });
    // The control channel's token and port go in the app's external files folder
    // (/sdcard/Android/data/<package>/files/control), which `adb shell` reads and other apps
    // cannot; a port written there by `cargo xtask headset control` opens the channel.
    let options = match app.external_data_path() {
        Some(files) => {
            control::keep_tokens_in(files.clone());
            // The runtime's own controller models, saved once as it hands them out, to pull
            // with adb and look at (`controller-models/left.glb`, `right.glb`).
            solidcraft_vr_ui::keep_controller_models_in(files.join("controller-models"));
            // Live tuning (`solidcraft_vr::tune`): `adb push` writes this file while the headset is worn.
            solidcraft_vr_ui::tune_from(files.join("tune.json"));
            // Designs put there with `adb push`, for the belt's File › Open.
            solidcraft_vr_ui::open_designs_from(crate::storage::shared_designs(&files));
            // Pictures put there the same way, for the belt's File › Picture.
            solidcraft_vr_ui::open_pictures_from(crate::storage::shared_pictures(&files));
            control::Options { port: None, listen_file: Some(files.join("control").join(control::LISTEN_FILE)) }
        }
        None => {
            log::warn!("SolidCraft headset: no external files folder: the control channel's token is not where adb can read it");
            control::Options::default()
        }
    };
    // Sizes said aloud (`speech`): heard by the headset's own recogniser where it has one, else
    // by the app's own, whose model is read from the folder `speech` of the external files
    // folder, where `adb push` puts it; with neither there nothing listens.
    #[cfg(any(feature = "speech", feature = "speech-system"))]
    let speech = app.external_data_path().and_then(|files| crate::speech::start(&app, files.join("speech")));
    #[cfg(not(any(feature = "speech", feature = "speech-system")))]
    let speech = None;
    let (tell, news) = mpsc::channel();
    let icons = icon_files(&app);
    let frames = host::spawn(move || {
        if let Some(dirs) = &dirs {
            solidcraft_engine::recovery::use_app_dirs(dirs.data.clone(), dirs.cache.clone());
        }
        host::run(dirs, options, Some(icons), speech, move || news.try_recv().ok())
    });
    let frames = match frames {
        Ok(frames) => frames,
        Err(e) => {
            log::error!("SolidCraft headset: no thread for the frames: {e}");
            return;
        }
    };
    let mut destroyed: Option<Instant> = None;
    loop {
        app.poll_events(Some(host::IDLE), |event| match event {
            PollEvent::Main(MainEvent::Destroy) => {
                let _ = tell.send(Life::Stop);
                destroyed.get_or_insert_with(Instant::now);
            }
            PollEvent::Main(MainEvent::Pause | MainEvent::Stop | MainEvent::SaveState { .. }) => {
                let _ = tell.send(Life::Flush);
            }
            _ => {}
        });
        answer_input(&app);
        if frames.is_finished() || destroyed.is_some_and(|at| at.elapsed() > STOP_WAIT) {
            break;
        }
    }
    // The process ends with the app. Android keeps a finished app's process for a while and starts
    // the next activity in it, where what this run left (the closed picture gate, an old session,
    // the panic hook) would be in the way: the next start is a new process.
    if !frames.is_finished() {
        log::warn!("SolidCraft headset: the activity closed before the session ended");
        // The activity finishes now (Android waits for it); the frames' thread gets a little
        // longer to write what it keeps.
        let ends = std::thread::Builder::new().name("solidcraft-headset-end".into()).spawn(move || {
            let began = Instant::now();
            while !frames.is_finished() && began.elapsed() < LATE_WAIT {
                std::thread::sleep(Duration::from_millis(50));
            }
            leave();
        });
        if let Err(e) = ends {
            log::warn!("SolidCraft headset: the process stays after the app: {e}");
        }
        return;
    }
    match frames.join() {
        Ok(Ok(())) => log::info!("SolidCraft headset: the session ended"),
        Ok(Err(e)) => log::error!("SolidCraft headset: no view in the headset: {e}"),
        // The panic hook has said why.
        Err(_) => log::error!("SolidCraft headset: the frames stopped on an error"),
    }
    leave();
}

/// Ends the process at once. `std::process::exit` would first run the clean-up the loaded
/// libraries registered (their static destructors) while the app's other threads still run, and
/// a thread that then takes a lock already destroyed aborts: the thread that feeds the headset's
/// recogniser did, when the app closed with the microphone open. Nothing waits for that
/// clean-up: what the app keeps is written by the frames' thread, which has ended or had its
/// time by now.
// `_exit` has no safe form.
#[allow(unsafe_code)]
fn leave() -> ! {
    // SAFETY: `_exit` takes a number, reads and writes no memory of the app's and never returns;
    // ending the process at any moment is what Android itself does to an app.
    unsafe { libc::_exit(0) }
}

/// The folder of the app's package the tool arc's 3D icons are packed in (`cargo xtask headset`).
const ICONS: &str = "icons-3d";

/// The tool arc's 3D icons, read from the app's package (its assets, through Android's asset
/// manager, which may be used from any thread) beside the frames.
fn icon_files(app: &AndroidApp) -> solidcraft_vr_ui::IconFiles {
    let assets = app.asset_manager();
    Box::new(move |name: &str| {
        use std::io::Read as _;
        let path = std::ffi::CString::new(format!("{ICONS}/{name}")).map_err(|e| e.to_string())?;
        let mut asset = assets.open(&path).ok_or_else(|| format!("{ICONS}/{name} is not in the app's package"))?;
        let size = asset.length() as u64;
        if size > solidcraft_vr_ui::MAX_ICON_FILE {
            return Err(format!("{size} bytes"));
        }
        let mut bytes = Vec::with_capacity(size as usize);
        asset.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    })
}

/// Answer every input event Android has queued for the activity. The controllers are read
/// through OpenXR, but Android also sends their buttons to the activity as gamepad keys, and an
/// activity that leaves one unanswered for five seconds is closed as not responding (an ANR).
/// Each is left to Android's own handling (unhandled), so the volume keys still work.
fn answer_input(app: &AndroidApp) {
    match app.input_events_iter() {
        Ok(mut events) => while events.next(|_| InputStatus::Unhandled) {},
        Err(e) => log::warn!("SolidCraft headset: Android's input was not read: {e}"),
    }
}
