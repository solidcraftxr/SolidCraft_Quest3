//! The headset app on a computer's VR (Quest Link, SteamVR, Monado): the frames a standalone
//! headset runs, with no window, so a change is tried here before `cargo xtask headset` packs it
//! for the headset. It runs until the session ends (leave it from the headset's menu) or Ctrl+C.
//!
//! Usage: `solidcraft-headset-pc [--control PORT]`. `--control PORT` (or `SOLIDCRAFT_CONTROL_PORT`)
//! opens the control channel on that port for the run, as the desktop app's flag does
//! (docs/control-protocol.md); its token file is in the headset app's own folder, which the log
//! names.

use std::process::ExitCode;

/// The log, on standard error.
struct Stderr;

impl log::Log for Stderr {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            write_line(format_args!("{} {}", record.level(), record.args()));
        }
    }

    fn flush(&self) {}
}

static LOG: Stderr = Stderr;

/// A line on standard error, as `eprintln!` writes it but without its panic when the stream is
/// gone (a pipe its reader closed): `solidcraft_engine::note!`, which this binary has only where
/// it runs the frames.
fn write_line(args: std::fmt::Arguments<'_>) {
    use std::io::Write;
    let mut err = std::io::stderr().lock();
    let _ = err.write_fmt(args).and_then(|()| err.write_all(b"
"));
}

fn main() -> ExitCode {
    if log::set_logger(&LOG).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    run()
}

/// The frames, on a thread of their own as on the headset (with the stack a rebuild needs; this
/// thread's may be 1 MiB), until the session ends. What it keeps goes in a folder of its own in
/// the desktop app's.
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
fn run() -> ExitCode {
    use solidcraft_engine::recovery;
    use solidcraft_headset::{control, host, storage::Dirs};
    // As the desktop app reads them: the flag wins over the variable.
    let mut port = solidcraft_engine::geom::env::var("CONTROL_PORT").and_then(|p| p.parse().ok());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--control" => port = args.next().and_then(|p| p.parse().ok()),
            other => {
                solidcraft_engine::note!("SolidCraft headset: `{other}` is not an option; usage: solidcraft-headset-pc [--control PORT]");
                return ExitCode::FAILURE;
            }
        }
    }
    let dirs = recovery::data_dir().zip(recovery::cache_dir()).map(|(data, cache)| Dirs::beside_desktop(&data, &cache));
    // Everything else that finds SolidCraft's folders (the recover command, crash reports, Home's
    // pictures, the control channel's token files) finds the headset app's own too.
    if let Some(dirs) = &dirs {
        recovery::use_app_dirs(dirs.data.clone(), dirs.cache.clone());
    }
    let options = control::Options { port, listen_file: None };
    let icons = icon_files();
    let ran = match host::spawn(move || host::run(dirs, options, icons, None, || None)) {
        Ok(frames) => frames.join(),
        Err(e) => {
            solidcraft_engine::note!("SolidCraft headset: no thread for the frames: {e}");
            return ExitCode::FAILURE;
        }
    };
    match ran {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(e)) => {
            solidcraft_engine::note!("SolidCraft headset: no view in the headset: {e}");
            ExitCode::FAILURE
        }
        // The panic's message is on standard error already.
        Err(_) => ExitCode::FAILURE,
    }
}

/// The tool arc's 3D icons on a computer: the folder `SOLIDCRAFT_ICONS_3D` names, else the
/// repository's (`assets/Icons-3D/sculpted/exports`, where this was built from). Read beside the
/// frames; a folder that is not there leaves the arc with its flat icons (the log says so).
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
fn icon_files() -> Option<solidcraft_vr_ui::IconFiles> {
    let folder = solidcraft_engine::geom::env::var("ICONS_3D")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Icons-3D/sculpted/exports"));
    log::info!("SolidCraft headset: the tool arc's 3D icons from {}", folder.display());
    Some(Box::new(move |name: &str| {
        let path = folder.join(name);
        // A file far past the largest a part may be is not read whole (`icon_models` refuses it).
        let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
        if size > solidcraft_vr_ui::MAX_ICON_FILE {
            return Err(format!("{size} bytes"));
        }
        std::fs::read(&path).map_err(|e| e.to_string())
    }))
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
fn run() -> ExitCode {
    write_line(format_args!("SolidCraft headset: there is no OpenXR on this system"));
    ExitCode::FAILURE
}
