//! Test files in place of the microphone, to see what the headset's own recogniser makes of
//! known sound (how it writes sizes, how sure it is, how loud its levels are) with nobody
//! speaking: never in the store's package.
//!
//! When the app starts and the folder `input` of its `speech` folder (in its external files
//! folder, where `adb push` puts things) holds `.wav` files and no `heard.tsv` yet, each file is
//! heard once by the headset's recogniser, through the recogniser's own way in for sound that is
//! not the microphone's, and read by the app's own recogniser where that is there. What was
//! heard goes to the log and, a line a file, to `input/heard.tsv`; its last line is `# done`.
//! Every event of the recogniser but its levels goes to `input/events.tsv`. The "button" comes
//! up half a second after each file's end, or as many seconds after as `input/hold.txt` says.
//! A file must be one channel of 16 bit samples at 16 kHz: the service takes nothing else. The
//! microphone is not opened. The app must stay in front meanwhile: Android gives the microphone
//! permission, which the service asks for even here, to the app in front only (error 9).

use std::io::Write;
use std::path::{Path, PathBuf};

/// The largest test file read (bytes): about four minutes of sound.
const MOST_BYTES: u64 = 8 << 20;

/// The column names of `heard.tsv`.
const COLUMNS: &str = "file\tseconds\theadset\tsettled\tleft out\tlive texts\tfirst words ms\tfinal ms after stop\ttrust\t\
                       quietest dB\tloudest dB\tlevels\tsessions\terrors\tapp's own";

/// The test files in `folder`, in the order of their names; none when there are none, or when
/// they were heard already (`heard.tsv` is there).
pub(super) fn waiting(folder: &Path) -> Vec<PathBuf> {
    if !folder.is_dir() || folder.join("heard.tsv").exists() {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")))
        .collect();
    files.sort();
    files
}

/// Hear each of `files` (of `folder`) with `system` and, where it is there, read it with `own`:
/// a line each in the log and in `folder`'s `heard.tsv`.
pub(super) fn run(folder: &Path, files: &[PathBuf], system: &mut super::system::System, mut own: Option<&mut super::own::Own>) {
    log::info!("SolidCraft headset: speech test: {} test file(s) in {}; the microphone stays closed", files.len(), folder.display());
    let (table, events) = (folder.join("heard.tsv"), folder.join("events.tsv"));
    let write_to = |to: &Path, line: &str| {
        let opened = std::fs::OpenOptions::new().create(true).append(true).open(to);
        if let Err(e) = opened.and_then(|mut file| writeln!(file, "{line}")) {
            log::warn!("SolidCraft headset: speech test: {}: {e}", to.display());
        }
    };
    let write = |line: &str| write_to(&table, line);
    // The "button" comes up this long (seconds) after each file's end: `hold.txt`, else half a second.
    let hold = std::fs::read_to_string(folder.join("hold.txt")).ok().and_then(|text| text.trim().parse::<f64>().ok()).filter(|hold| (0.0..=10.0).contains(hold)).unwrap_or(0.5);
    log::info!("SolidCraft headset: speech test: the button comes up {hold} s after each file's end");
    write(COLUMNS);
    write_to(&events, "file\tms since start\tevent\tcode\tms since stop\ttext");
    for path in files {
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let sound = match read(path) {
            Ok(sound) => sound,
            Err(why) => {
                log::warn!("SolidCraft headset: speech test: TEST FILE FAILED: {name}: {why}");
                write(&format!("{name}\t\tFAILED: {why}"));
                continue;
            }
        };
        let seconds = sound.len() as f64 / f64::from(super::system::RATE);
        let floats: Vec<f32> = sound.iter().map(|s| f32::from(*s) / 32768.0).collect();
        let (facts, all) = system.hear(sound, hold);
        for line in &all {
            write_to(&events, &format!("{name}\t{line}"));
        }
        let by_own = own.as_mut().and_then(|own| own.read(&floats)).unwrap_or_default();
        let number = |n: Option<i64>| n.map(|n| n.to_string()).unwrap_or_default();
        let level = |db: Option<f32>| db.map(|db| format!("{db:.2}")).unwrap_or_default();
        let errors = facts.errors.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
        log::info!("SolidCraft headset: speech test: {name}: the headset's {:?}, the app's own {by_own:?}", facts.heard);
        write(&format!(
            "{name}\t{seconds:.2}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{errors}\t{by_own}",
            facts.heard,
            u8::from(facts.settled),
            facts.doubted,
            facts.live,
            number(facts.first_ms),
            number(facts.final_ms),
            level(facts.trust),
            level(facts.quietest),
            level(facts.loudest),
            facts.levels,
            facts.sessions,
        ));
    }
    write("# done");
    log::info!("SolidCraft headset: speech test: done; what was heard is in {}", table.display());
}

/// The sound of the WAV file at `path`: one channel of 16 bit samples at the service's rate.
fn read(path: &Path) -> Result<Vec<i16>, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MOST_BYTES {
        return Err(format!("{size} bytes: more than {MOST_BYTES} are not read"));
    }
    samples(&std::fs::read(path).map_err(|e| e.to_string())?)
}

/// The samples in a WAV file's `bytes`.
fn samples(bytes: &[u8]) -> Result<Vec<i16>, String> {
    let number = |at: usize, length: usize| -> Option<u32> {
        let field = bytes.get(at..at.checked_add(length)?)?;
        Some(field.iter().rev().fold(0u32, |all, byte| (all << 8) | u32::from(*byte)))
    };
    if bytes.get(..4) != Some(b"RIFF".as_slice()) || bytes.get(8..12) != Some(b"WAVE".as_slice()) {
        return Err("not a WAV file".to_string());
    }
    let (mut at, mut format, mut sound) = (12usize, None, None);
    while let (Some(id), Some(length)) = (bytes.get(at..at.saturating_add(4)), number(at.saturating_add(4), 4)) {
        let (from, length) = (at.saturating_add(8), length as usize);
        match id {
            b"fmt " => format = Some((number(from, 2), number(from.saturating_add(2), 2), number(from.saturating_add(4), 4), number(from.saturating_add(14), 2))),
            // A data chunk cut short still has its sound.
            b"data" => sound = bytes.get(from..from.saturating_add(length).min(bytes.len())),
            _ => {}
        }
        // A chunk of an odd length is followed by one byte that is not sound.
        at = from.saturating_add(length).saturating_add(length % 2);
    }
    let Some((Some(kind), Some(channels), Some(rate), Some(bits))) = format else {
        return Err("no format in it".to_string());
    };
    // Plain samples, also as the extensible form writes them.
    if !(kind == 1 || kind == 0xFFFE) || channels != 1 || rate != super::system::RATE || bits != 16 {
        return Err(format!("format {kind}, {channels} channel(s), {rate} Hz, {bits} bit: the service takes one channel of 16 bit at 16000 Hz only"));
    }
    let sound = sound.filter(|sound| sound.len() >= 2).ok_or("no sound in it")?;
    Ok(sound.chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect())
}
