//! `cargo xtask headset [build | install | run | log] [--release | --profiling]`: the standalone headset app
//! (apps/solidcraft-headset) as an Android app for a Meta Quest (docs/vr.md, "Standalone
//! headsets"), packed without Gradle from the Android SDK's own tools:
//!
//! 1. the app's library for arm64 Android (`cargo ndk`);
//! 2. the Khronos OpenXR loader for Android ([`LOADER_VERSION`], Apache-2.0 OR MIT) from Maven
//!    Central, checked against [`LOADER_SHA256`] and kept in `target/headset/`;
//! 3. the manifest (`aapt2 link`), both libraries stored beside it, the tool arc's 3D icons as
//!    the app's assets ([`ICONS`]: `icons.json` and its `.glb` parts only, compressed, read with
//!    Android's asset manager), page-aligned (`zipalign`) and signed with the Android debug key
//!    (`apksigner`) into `target/headset/solidcraft-headset.apk`.
//!
//! The app is built with Cargo's `dev` profile, `--release`'s, or `--profiling`'s (release
//! without its link-time optimisation: an optimised build in a few minutes, for measuring the
//! frames while changing them; docs/perf.md).
//!
//! `install` puts it on the headset connected over USB (`adb`, the headset in developer mode),
//! `run` starts it there too, `log` follows its log. The SDK is `ANDROID_HOME` (or Android
//! Studio's default place), the NDK `ANDROID_NDK_HOME` (or the newest in the SDK), and the Java
//! that runs `apksigner` `JAVA_HOME` (or a JDK Android Studio downloaded).
//!
//! `control [--port P] [--off]` reaches the app's control channel from this computer (docs/vr.md,
//! "Driving it from a computer"): it asks the app to open it (the listen file in the app's
//! external files folder, which the app looks for), starts the app when it is not running,
//! forwards the port over USB (`adb forward`), reads the port and the token from the headset, and
//! says, and writes to `target/headset/control.json`, what a client needs. `--off`: the app no
//! longer opens it by itself.

use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

/// The Khronos OpenXR loader for Android: its version on Maven Central...
const LOADER_VERSION: &str = "1.1.58";

/// ...and the SHA-256 of its archive (the `.aar.sha256` Maven Central publishes beside it).
const LOADER_SHA256: &str = "7aca6ea1c717d55735e62e93bea6f1339e57b785f3c8f1ad11e84a4210526aa4";

/// The Android API level built for: Horizon OS (Quest) is Android 12L and later.
const API: &str = "32";

/// The app's package name, and its activity (Android's own NativeActivity).
const PACKAGE: &str = "io.tangencylabs.solidcraft.headset";
const ACTIVITY: &str = "android.app.NativeActivity";

/// The app's library, as the manifest's `android.app.lib_name` names it.
const LIBRARY: &str = "libsolidcraft_headset.so";

/// The tool arc's 3D icons in the repository (the user's sculpted icons, their runtime subset),
/// and where the package holds them (the app reads `icons-3d/<name>` from its assets). Only the
/// manifest and the parts go in: none of the folder's previews, reviews or sources.
const ICONS: &str = "assets/Icons-3D/sculpted/exports";
const ICONS_IN_PACKAGE: &str = "assets/icons-3d";
const ICONS_MANIFEST: &str = "icons.json";

/// The Cargo profile `args` ask for, and the folder its build goes in.
fn profile(args: &[&str]) -> (&'static str, &'static str) {
    if args.contains(&"--release") {
        ("release", "release")
    } else if args.contains(&"--profiling") {
        ("profiling", "profiling")
    } else {
        ("dev", "debug")
    }
}

pub fn run(root: &Path, args: &[&str]) -> Result<(), String> {
    let release = profile(args);
    let step = step(args);
    let tools = Tools::find()?;
    match step {
        "build" => {
            let apk = build(root, &tools, release)?;
            println!("headset: {}", apk.display());
            Ok(())
        }
        "install" => install(&tools, &build(root, &tools, release)?),
        "run" => {
            install(&tools, &build(root, &tools, release)?)?;
            let mut c = Command::new(&tools.adb);
            c.args(["shell", "am", "start", "-S", "-n", &format!("{PACKAGE}/{ACTIVITY}")]);
            crate::run(c, "adb shell am start (the app on the headset)")
        }
        "log" => {
            let mut c = Command::new(&tools.adb);
            // The app's own log, and what Android says when an app's process dies.
            c.args(["logcat", "-v", "time", "-s", "SolidCraft:V", "AndroidRuntime:E", "DEBUG:V", "libc:F"]);
            crate::run(c, "adb logcat (the app's log; Ctrl+C ends it)")
        }
        "control" => control(root, &tools, args),
        other => Err(format!("headset: no step `{other}` (build, install, run, log or control)")),
    }
}

/// The step `args` ask for: the first word that is neither a flag nor a flag's value (`build`
/// without one).
fn step<'a>(args: &[&'a str]) -> &'a str {
    args.iter().enumerate().find(|(i, a)| !a.starts_with("--") && (*i == 0 || args.get(i - 1) != Some(&"--port"))).map_or("build", |(_, a)| *a)
}

/// The app's port when nothing names one: the desktop's (`control_auth::APP.default_port`).
const CONTROL_PORT: u16 = 27878;

/// The file in the app's control folder that has it open its channel (`control::LISTEN_FILE`).
const LISTEN_FILE: &str = "listen.port";

/// How long `control` waits for the app to open its channel.
const CONTROL_WAIT: Duration = Duration::from_secs(40);

/// The app's control folder on the headset: in its external files folder, which `adb shell`
/// reads and other apps cannot (apps/solidcraft-headset/src/control.rs).
fn control_dir() -> String {
    format!("/sdcard/Android/data/{PACKAGE}/files/control")
}

/// `cargo xtask headset control [--port P] [--off]`: the app's control channel, reached from here.
fn control(root: &Path, tools: &Tools, args: &[&str]) -> Result<(), String> {
    let dir = control_dir();
    let saved = target_dir(root).join("headset").join("control.json");
    let state = adb(tools, &["get-state"])?;
    if !state.status.success() {
        return Err(format!("headset: no headset over USB ({}); plug it in, in developer mode, and allow this computer", text(&state.stderr)));
    }
    if args.contains(&"--off") {
        adb_ok(tools, &["shell", &format!("rm -f {dir}/{LISTEN_FILE}")], "adb shell rm (the listen file)")?;
        // The forward this command made, if it wrote one down.
        let local =
            std::fs::read_to_string(&saved).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["port"].as_u64());
        if let Some(local) = local {
            let _ = adb(tools, &["forward", "--remove", &format!("tcp:{local}")]);
        }
        let _ = std::fs::remove_file(&saved);
        println!("headset: the app no longer opens its control channel by itself (from its next start; Preferences can still open it)");
        return Ok(());
    }
    let asked = match args.iter().position(|a| *a == "--port").map(|i| args.get(i + 1)) {
        None => CONTROL_PORT,
        Some(p) => p.and_then(|p| p.parse::<u16>().ok()).filter(|p| *p >= 1024).ok_or("headset: --port takes a port from 1024 to 65535")?,
    };
    let running = !text(&adb(tools, &["shell", &format!("pidof {PACKAGE}")])?.stdout).is_empty();
    let mut forwarded: Option<(u16, u16)> = None;
    let reach = |forwarded: &mut Option<(u16, u16)>| -> Result<(u16, u16, String), String> {
        let port = read_device_port(tools, &dir)?;
        let token = adb(tools, &["shell", &format!("cat {dir}/{port}.token")])?;
        let token = text(&token.stdout);
        if token.len() < 32 || token.len() > 512 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("no token for port {port} yet"));
        }
        let local = match *forwarded {
            Some((device, local)) if device == port => local,
            _ => forward(tools, port)?,
        };
        *forwarded = Some((port, local));
        check(local, &token)?;
        Ok((port, local, token))
    };
    let first = if running { reach(&mut forwarded) } else { Err("the app is not running".into()) };
    let (port, local, token) = match first {
        Ok(found) => found,
        Err(why) => {
            // Ask for the channel: the app looks for the listen file every second while it has
            // none open, and reads it at its start.
            eprintln!("headset: the app's control channel is not open ({why}); asking it to open one on port {asked}");
            adb_ok(tools, &["shell", &format!("mkdir -p {dir} && echo {asked} > {dir}/{LISTEN_FILE}")], "adb shell (the listen file)")?;
            if !running {
                adb_ok(tools, &["shell", "am", "start", "-n", &format!("{PACKAGE}/{ACTIVITY}")], "adb shell am start (the app on the headset)")?;
            }
            let began = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(500));
                match reach(&mut forwarded) {
                    Ok(found) => break found,
                    Err(why) if began.elapsed() > CONTROL_WAIT => {
                        return Err(format!(
                            "headset: the app opened no control channel within {} s ({why}); is it running in the headset? \
                             `cargo xtask headset log` says why",
                            CONTROL_WAIT.as_secs()
                        ));
                    }
                    Err(_) => {}
                }
            }
        }
    };
    let mcp = format!("solidcraft-cli mcp --connect 127.0.0.1:{local} --token {token}");
    let found = serde_json::json!({
        "port": local,
        "device_port": port,
        "token": token,
        "mcp": mcp,
        "request": {"id": 1, "method": "vr.state", "params": {}, "token": token},
    });
    write_private(&saved, &format!("{found:#}\n"))?;
    println!("headset: SolidCraft's control channel in the headset is on 127.0.0.1:{local} (adb forward to the headset's port {port})");
    println!("  MCP:        {mcp}");
    println!("  a request:  {{\"id\": 1, \"method\": \"vr.state\", \"params\": {{}}, \"token\": \"{token}\"}}");
    println!("  written to: {} (it holds the token: keep it to yourself)", saved.display());
    println!("  the app opens it again at each start until `cargo xtask headset control --off`");
    Ok(())
}

/// The port the app's channel listens on, from its discovery file on the headset.
fn read_device_port(tools: &Tools, dir: &str) -> Result<u16, String> {
    let out = adb(tools, &["shell", &format!("cat {dir}/current.port")])?;
    text(&out.stdout).parse::<u16>().ok().filter(|p| *p != 0).ok_or_else(|| "no discovery file on the headset yet".to_string())
}

/// Forward a port of this computer to the headset's `port`: the same number where it is free,
/// else one adb picks. The port here.
fn forward(tools: &Tools, port: u16) -> Result<u16, String> {
    let same = adb(tools, &["forward", &format!("tcp:{port}"), &format!("tcp:{port}")])?;
    if same.status.success() {
        return Ok(port);
    }
    let any = adb(tools, &["forward", "tcp:0", &format!("tcp:{port}")])?;
    if !any.status.success() {
        return Err(format!("adb forward to the headset's port {port}: {}", text(&any.stderr)));
    }
    text(&any.stdout).parse::<u16>().map_err(|_| format!("adb forward: no port in {:?}", text(&any.stdout)))
}

/// Whether the channel at `127.0.0.1:local` answers with `token`: a stale discovery or token file
/// (an app that was ended without closing) does not.
fn check(local: u16, token: &str) -> Result<(), String> {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], local));
    let stream = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|e| format!("no connection: {e}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
    let mut out = stream.try_clone().map_err(|e| e.to_string())?;
    let ask = serde_json::json!({"id": 1, "method": "control.capabilities", "token": token});
    writeln!(out, "{ask}").map_err(|e| format!("no connection: {e}"))?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).map_err(|e| format!("no answer: {e}"))?;
    let reply: serde_json::Value = serde_json::from_str(&line).map_err(|_| "no answer (the app is not listening)".to_string())?;
    if reply["ok"] != true {
        return Err(format!("refused: {}", reply["error"].as_str().unwrap_or("?")));
    }
    if reply["result"]["vr"].is_null() {
        return Err("something else answers on that port (not the headset app)".into());
    }
    Ok(())
}

/// Run adb with `args`.
fn adb(tools: &Tools, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new(&tools.adb).args(args).output().map_err(|e| format!("adb {}: {e}", args.first().unwrap_or(&"")))
}

/// Run adb with `args`, which must succeed.
fn adb_ok(tools: &Tools, args: &[&str], what: &str) -> Result<(), String> {
    let out = adb(tools, args)?;
    if out.status.success() { Ok(()) } else { Err(format!("{what}: {}", text(&out.stderr))) }
}

/// A program's output as one trimmed line.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

/// Write `text` to `path`, readable only by the user where the system says so (Unix).
fn write_private(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| at(dir, e))?;
    }
    let _ = std::fs::remove_file(path);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path).map_err(|e| at(path, e))?;
    file.write_all(text.as_bytes()).map_err(|e| at(path, e))
}

/// The build's target folder.
fn target_dir(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|| root.join("target"))
}

/// The Android SDK's tools, and the Java that runs `apksigner`.
struct Tools {
    sdk: PathBuf,
    ndk: PathBuf,
    build_tools: PathBuf,
    /// `zipalign -P` (pages of any size) is there: build-tools 35 and later.
    page_size_flag: bool,
    android_jar: PathBuf,
    adb: PathBuf,
    java_home: Option<PathBuf>,
}

impl Tools {
    fn find() -> Result<Tools, String> {
        let sdk = env_dir(&["ANDROID_HOME", "ANDROID_SDK_ROOT"])
            .or_else(default_sdk)
            .filter(|d| d.is_dir())
            .ok_or("headset: no Android SDK; install Android Studio, or set ANDROID_HOME")?;
        let ndk = env_dir(&["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT"])
            .or_else(|| newest(&sdk.join("ndk")))
            .ok_or("headset: no Android NDK; add one in Android Studio's SDK Manager (SDK Tools, NDK), or set ANDROID_NDK_HOME")?;
        let build_tools = newest(&sdk.join("build-tools")).ok_or("headset: no Android build-tools; add them in Android Studio's SDK Manager")?;
        let page_size_flag =
            build_tools.file_name().and_then(|n| n.to_str()).and_then(|n| version(n).first().copied()).is_some_and(|major| major >= 35);
        let platforms = sdk.join("platforms");
        let android_jar = std::fs::read_dir(&platforms)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let level: u64 = e.file_name().to_str()?.strip_prefix("android-")?.parse().ok()?;
                Some((level, e.path().join("android.jar")))
            })
            .filter(|(level, jar)| *level >= 32 && jar.is_file())
            .max_by_key(|(level, _)| *level)
            .map(|(_, jar)| jar)
            .ok_or("headset: no Android platform 32 or later; add one in Android Studio's SDK Manager")?;
        let adb = sdk.join("platform-tools").join(exe("adb"));
        let java_home = env_dir(&["JAVA_HOME"]).or_else(jdk);
        Ok(Tools { sdk, ndk, build_tools, page_size_flag, android_jar, adb, java_home })
    }

    /// One of the build-tools (`apksigner` is a script on Windows).
    fn tool(&self, name: &str) -> PathBuf {
        let file = if cfg!(windows) && name == "apksigner" { "apksigner.bat".into() } else { exe(name) };
        self.build_tools.join(file)
    }

    /// A command that runs with the Java found, where one was.
    fn java(&self, program: PathBuf) -> Command {
        let mut c = Command::new(program);
        if let Some(home) = &self.java_home {
            let bin = home.join("bin");
            let path = std::env::var_os("PATH").unwrap_or_default();
            let paths = std::iter::once(bin).chain(std::env::split_paths(&path));
            if let Ok(joined) = std::env::join_paths(paths) {
                c.env("PATH", joined);
            }
            c.env("JAVA_HOME", home);
        }
        c
    }
}

/// Build the app with `(profile, folder)` ([`profile`]) and pack it: the signed package's path.
fn build(root: &Path, tools: &Tools, (profile, folder): (&str, &str)) -> Result<PathBuf, String> {
    let target = target_dir(root);
    let out = target.join("headset");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;

    let mut c = crate::cargo();
    c.args(["ndk", "-t", "arm64-v8a", "-P", API, "build", "-p", "solidcraft-headset", "--lib", "--profile", profile]);
    c.env("ANDROID_NDK_HOME", &tools.ndk).env("ANDROID_HOME", &tools.sdk);
    crate::run(c, "cargo ndk build -p solidcraft-headset (arm64 Android; `cargo install cargo-ndk` if it is missing)")?;
    let library = target.join("aarch64-linux-android").join(folder).join(LIBRARY);
    let loader = loader(&out)?;

    let base = out.join("base.apk");
    let mut c = Command::new(tools.tool("aapt2"));
    c.arg("link").arg("-o").arg(&base).arg("-I").arg(&tools.android_jar);
    c.arg("--manifest").arg(root.join("apps/solidcraft-headset/android/AndroidManifest.xml"));
    let name = env!("CARGO_PKG_VERSION");
    let code = version_code(name).ok_or_else(|| format!("headset: the version {name} is not major.minor.patch"))?;
    c.args(["--version-code", &code.to_string(), "--version-name", name]);
    crate::run(c, "aapt2 link (the manifest)")?;

    let unaligned = out.join("unaligned.apk");
    let libraries: [(&str, &Path); 2] = [(&format!("lib/arm64-v8a/{LIBRARY}"), &library), ("lib/arm64-v8a/libopenxr_loader.so", &loader)];
    pack(&base, &unaligned, &libraries, &icon_assets(root)?)?;
    let aligned = out.join("aligned.apk");
    let mut c = Command::new(tools.tool("zipalign"));
    // The libraries on page boundaries, so Android maps them where they are (extractNativeLibs="false").
    if tools.page_size_flag {
        c.args(["-f", "-P", "16", "4"]);
    } else {
        c.args(["-f", "-p", "4"]);
    }
    c.arg(&unaligned).arg(&aligned);
    crate::run(c, "zipalign")?;

    let keystore = debug_keystore(tools)?;
    let apk = out.join("solidcraft-headset.apk");
    let mut c = tools.java(tools.tool("apksigner"));
    c.arg("sign").arg("--ks").arg(&keystore);
    c.args(["--ks-pass", "pass:android", "--key-pass", "pass:android", "--ks-key-alias", "androiddebugkey", "--out"]);
    c.arg(&apk).arg(&aligned);
    crate::run(c, "apksigner sign (the Android debug key; needs Java 11 or later: set JAVA_HOME)")?;
    Ok(apk)
}

/// Install `apk` on the headset connected over USB.
fn install(tools: &Tools, apk: &Path) -> Result<(), String> {
    let mut c = Command::new(&tools.adb);
    c.args(["install", "-r"]).arg(apk);
    crate::run(c, "adb install (the headset over USB, in developer mode)")
}

/// The OpenXR loader's arm64 library, from its archive in `out` (fetched when missing or not the
/// one pinned).
fn loader(out: &Path) -> Result<PathBuf, String> {
    let v = LOADER_VERSION;
    let aar = out.join(format!("openxr_loader_for_android-{v}.aar"));
    if !aar.is_file() || sha256(&aar)? != LOADER_SHA256 {
        let url = format!("https://repo1.maven.org/maven2/org/khronos/openxr/openxr_loader_for_android/{v}/openxr_loader_for_android-{v}.aar");
        let mut c = Command::new("curl");
        c.args(["-sSfL", "-o"]).arg(&aar).arg(&url);
        crate::run(c, &format!("curl {url}"))?;
        let got = sha256(&aar)?;
        if got != LOADER_SHA256 {
            let _ = std::fs::remove_file(&aar);
            return Err(format!("headset: {url} has the SHA-256 {got}, not the pinned {LOADER_SHA256}"));
        }
    }
    let file = File::open(&aar).map_err(|e| format!("{}: {e}", aar.display()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", aar.display()))?;
    let mut entry = archive.by_name("jni/arm64-v8a/libopenxr_loader.so").map_err(|e| format!("{}: {e}", aar.display()))?;
    let so = out.join("libopenxr_loader.so");
    let mut file = File::create(&so).map_err(|e| format!("{}: {e}", so.display()))?;
    std::io::copy(&mut entry, &mut file).map_err(|e| format!("{}: {e}", so.display()))?;
    Ok(so)
}

/// The tool arc's 3D icons to pack ([`ICONS`]): the manifest and every `.glb` beside it, each with
/// its name in the package, in name order.
fn icon_assets(root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let folder = root.join(ICONS);
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&folder).map_err(|e| at(&folder, e))? {
        let path = entry.map_err(|e| at(&folder, e))?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
        if path.is_file() && (name == ICONS_MANIFEST || name.ends_with(".glb")) {
            out.push((format!("{ICONS_IN_PACKAGE}/{name}"), path));
        }
    }
    out.sort();
    if !out.iter().any(|(name, _)| name.ends_with(ICONS_MANIFEST)) {
        return Err(format!("headset: no {ICONS_MANIFEST} in {}", folder.display()));
    }
    Ok(out)
}

/// `base` with `libraries` (name in the package, file) added, stored uncompressed, and `assets`
/// (the same) compressed, into `out`.
fn pack(base: &Path, out: &Path, libraries: &[(&str, &Path)], assets: &[(String, PathBuf)]) -> Result<(), String> {
    let file = File::open(base).map_err(|e| at(base, e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| at(base, e))?;
    let mut writer = zip::ZipWriter::new(File::create(out).map_err(|e| at(out, e))?);
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(|e| at(base, e))?;
        writer.raw_copy_file(entry).map_err(|e| at(out, e))?;
    }
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, path) in libraries {
        writer.start_file(*name, stored).map_err(|e| at(out, e))?;
        let mut library = File::open(path).map_err(|e| at(path, e))?;
        std::io::copy(&mut library, &mut writer).map_err(|e| at(out, e))?;
    }
    let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, path) in assets {
        writer.start_file(name.as_str(), deflated).map_err(|e| at(out, e))?;
        let mut asset = File::open(path).map_err(|e| at(path, e))?;
        std::io::copy(&mut asset, &mut writer).map_err(|e| at(out, e))?;
    }
    writer.finish().map_err(|e| at(out, e))?;
    Ok(())
}

/// A failure with the file it was on.
fn at(path: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}

/// The Android debug key (the one Android Studio makes), made with `keytool` when missing.
fn debug_keystore(tools: &Tools) -> Result<PathBuf, String> {
    let home = home().ok_or("headset: no home folder for the Android debug key")?;
    let keystore = home.join(".android").join("debug.keystore");
    if keystore.is_file() {
        return Ok(keystore);
    }
    if let Some(parent) = keystore.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let keytool = tools.java_home.as_ref().map(|h| h.join("bin").join(exe("keytool"))).unwrap_or_else(|| exe("keytool").into());
    let mut c = Command::new(keytool);
    c.args(["-genkeypair", "-keystore"]).arg(&keystore);
    c.args(["-storepass", "android", "-alias", "androiddebugkey", "-keypass", "android", "-keyalg", "RSA", "-keysize", "2048"]);
    c.args(["-validity", "10000", "-dname", "CN=Android Debug,O=Android,C=US"]);
    crate::run(c, "keytool (the Android debug key)")?;
    Ok(keystore)
}

/// Android's version code for a `major.minor.patch` version: each later version a larger code.
fn version_code(version: &str) -> Option<u32> {
    let mut parts = version.split(['.', '-', '+']).map(|p| p.parse::<u32>().ok());
    let (major, minor, patch) = (parts.next()??, parts.next()??, parts.next()??);
    if minor >= 1000 || patch >= 1000 {
        return None;
    }
    major.checked_mul(1_000_000)?.checked_add(minor * 1000 + patch)
}

/// A file's SHA-256, in hex.
fn sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The first of `names` set to a folder.
fn env_dir(names: &[&str]) -> Option<PathBuf> {
    names.iter().filter_map(std::env::var_os).map(PathBuf::from).find(|d| d.is_dir())
}

fn home() -> Option<PathBuf> {
    env_dir(&["HOME", "USERPROFILE"])
}

/// Where Android Studio puts the SDK.
fn default_sdk() -> Option<PathBuf> {
    if cfg!(windows) {
        env_dir(&["LOCALAPPDATA"]).map(|d| d.join("Android").join("Sdk"))
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library").join("Android").join("sdk"))
    } else {
        home().map(|h| h.join("Android").join("Sdk"))
    }
}

/// A JDK Android Studio downloaded (its `~/.jdks`), or the one it runs on.
fn jdk() -> Option<PathBuf> {
    let has_java = |d: &PathBuf| d.join("bin").join(exe("java")).is_file();
    let downloaded = home().and_then(|h| newest(&h.join(".jdks"))).filter(has_java);
    let studio =
        ["C:\\Program Files\\Android\\Android Studio\\jbr", "/Applications/Android Studio.app/Contents/jbr/Contents/Home", "/opt/android-studio/jbr"];
    downloaded.or_else(|| studio.iter().map(PathBuf::from).find(has_java))
}

/// The subfolder of `dir` with the highest version in its name.
fn newest(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((version(e.file_name().to_str()?), e.path())))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, path)| path)
}

/// The numbers in a folder's name, in order (`corretto-17.0.13`: 17, 0, 13).
fn version(name: &str) -> Vec<u64> {
    name.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect()
}

/// A program's file name on this system.
fn exe(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_later_version_has_a_larger_code() {
        assert_eq!(version_code("0.46.2"), Some(46_002));
        assert_eq!(version_code("1.0.0"), Some(1_000_000));
        assert!(version_code("0.47.0") > version_code("0.46.999"));
        assert_eq!(version_code("0.46.2-dev"), Some(46_002));
        assert_eq!(version_code("0.46"), None);
        assert_eq!(version_code("0.1000.0"), None, "a minor that would run into the major");
        assert_eq!(version_code("5000.0.0"), None, "past Android's largest code");
    }

    #[test]
    fn the_step_is_the_first_word_that_is_not_a_flag_or_its_value() {
        assert_eq!(step(&[]), "build");
        assert_eq!(step(&["--profiling"]), "build");
        assert_eq!(step(&["run", "--profiling"]), "run");
        assert_eq!(step(&["control", "--port", "27900"]), "control");
        assert_eq!(step(&["--port", "27900", "control"]), "control");
        assert!(control_dir().starts_with("/sdcard/Android/data/io.tangencylabs.solidcraft.headset/files"));
    }

    /// The package carries the tool arc's 3D icons: the manifest and its parts, and nothing else
    /// of the user's folder (no previews, reviews, sources or gallery).
    #[test]
    fn the_package_carries_only_the_icons_manifest_and_parts() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let assets = icon_assets(&root).expect("the icons");
        assert!(assets.iter().any(|(name, _)| name == "assets/icons-3d/icons.json"));
        assert!(assets.len() > 800, "{}", assets.len());
        for (name, path) in &assets {
            assert!(name.starts_with("assets/icons-3d/") && (name.ends_with(".glb") || name.ends_with("/icons.json")), "{name}");
            assert!(path.parent().is_some_and(|p| p.ends_with("exports")), "{}", path.display());
        }
    }

    #[test]
    fn folder_versions_compare_by_number() {
        assert!(version("36.1.0") > version("35.0.0"));
        assert!(version("27.3.13750724") > version("27.0.12077973"));
        assert!(version("corretto-17.0.13") > version("corretto-11.0.25"));
        assert!(version("android-36") > version("android-34"));
    }
}
