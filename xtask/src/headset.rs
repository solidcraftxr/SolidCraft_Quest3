//! `cargo xtask headset [build | install | run | log] [--release | --profiling]`: the standalone headset app
//! (apps/solidcraft-headset) as an Android app for a Meta Quest (docs/vr.md, "Standalone
//! headsets"), packed without Gradle from the Android SDK's own tools:
//!
//! 1. the app's library for arm64 Android (`cargo ndk`);
//! 2. the Khronos OpenXR loader for Android ([`LOADER_VERSION`], Apache-2.0 OR MIT) from Maven
//!    Central, checked against [`LOADER_SHA256`] and kept in `target/headset/`;
//! 3. the app's one Java class ([`JAVA`]: the listener Android hands the headset's own speech
//!    recogniser's events to), compiled with the JDK's `javac` and the build-tools' `d8` into
//!    `classes.dex`; where either is missing the app is built without it and says so;
//! 4. the manifest (`aapt2 link`), both libraries stored beside it, the tool arc's 3D icons as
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
//! that runs `apksigner` and compiles the Java class `JAVA_HOME` (or a JDK Android Studio
//! downloaded).
//!
//! `control [--port P] [--off]` reaches the app's control channel from this computer (docs/vr.md,
//! "Driving it from a computer"): it asks the app to open it (the listen file in the app's
//! external files folder, which the app looks for), starts the app when it is not running,
//! forwards the port over USB (`adb forward`), reads the port and the token from the headset, and
//! says, and writes to `target/headset/control.json`, what a client needs. `--off`: the app no
//! longer opens it by itself.
//!
//! `--store` makes the package for a store instead ([`Store`]), beside the everyday one and
//! installable with it: `target/headset/solidcraft-headset-store.apk`, built with the
//! `headset-store` profile (release, no debug information, stripped) and the `store` feature (no
//! control channel), its manifest made from the everyday one (its own package name and label,
//! no network permission, not profileable; both target SDK [`TARGET_API`]), signed with a release
//! key the environment names. `inspect [--store | APK]` says what a package is: its name, version,
//! SDKs, whether it is debuggable or profileable, its signatures, ABIs and size.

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

/// The app's Java sources: one class, the listener of the headset's own speech recogniser
/// (apps/solidcraft-headset/src/speech/system.rs). Android hands a recogniser's events to a Java
/// interface, which native code cannot be.
const JAVA: &str = "apps/solidcraft-headset/android/java";

/// The Android platform the Java class needs to compile against: the recogniser's test input
/// and its favoured words came with API 33.
const JAVA_PLATFORM: u64 = 33;

/// The manifest's line that says the package holds no Java code, and what it becomes when the
/// Java class is packed. Android refuses a package whose manifest and content disagree on it.
const NO_CODE: &str = "android:hasCode=\"false\"";
const HAS_CODE: &str = "android:hasCode=\"true\"";

/// The Cargo profile `args` ask for, and the folder its build goes in.
fn profile(args: &[&str]) -> (&'static str, &'static str) {
    if args.contains(&"--store") {
        ("headset-store", "headset-store")
    } else if args.contains(&"--release") {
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
    // The store package's identity and key, read (and refused) before anything is built.
    let store = match (args.contains(&"--store"), step) {
        (true, "build" | "install" | "run") => Some(Store::from_env(root)?),
        (true, "control") => return Err("headset: the store package has no control channel".into()),
        _ => None,
    };
    match step {
        "build" => {
            let apk = build(root, &tools, release, store.as_ref())?;
            println!("headset: {}", apk.display());
            if store.is_some() {
                inspect(&tools, &apk)?;
            }
            Ok(())
        }
        "install" => install(&tools, &build(root, &tools, release, store.as_ref())?),
        "run" => {
            install(&tools, &build(root, &tools, release, store.as_ref())?)?;
            let package = store.as_ref().map_or(PACKAGE, |s| s.package.as_str());
            let mut c = Command::new(&tools.adb);
            c.args(["shell", "am", "start", "-S", "-n", &format!("{package}/{ACTIVITY}")]);
            crate::run(c, "adb shell am start (the app on the headset)")
        }
        "inspect" => {
            // A package named after the step, else the store's or the everyday one.
            let named = args.iter().skip_while(|a| **a != "inspect").skip(1).find(|a| !a.starts_with("--"));
            let out = target_dir(root).join("headset");
            let apk = match named {
                Some(path) => PathBuf::from(path),
                None if args.contains(&"--store") => out.join(STORE_APK),
                None => out.join("solidcraft-headset.apk"),
            };
            inspect(&tools, &apk)
        }
        "log" => {
            let mut c = Command::new(&tools.adb);
            // The app's own log, and what Android says when an app's process dies.
            c.args(["logcat", "-v", "time", "-s", "SolidCraft:V", "AndroidRuntime:E", "DEBUG:V", "libc:F"]);
            crate::run(c, "adb logcat (the app's log; Ctrl+C ends it)")
        }
        "control" => control(root, &tools, args),
        other => Err(format!("headset: no step `{other}` (build, install, run, log, control or inspect)")),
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

/// Build the app with `(profile, folder)` ([`profile`]) and pack it, the store's package when
/// `store` says: the signed package's path.
fn build(root: &Path, tools: &Tools, (profile, folder): (&str, &str), store: Option<&Store>) -> Result<PathBuf, String> {
    let target = target_dir(root);
    let out = target.join("headset");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    // The store package's steps in a folder of their own, so neither package's files are the other's.
    let work = if store.is_some() { out.join("store") } else { out.clone() };
    std::fs::create_dir_all(&work).map_err(|e| at(&work, e))?;

    let mut c = crate::cargo();
    c.args(["ndk", "-t", "arm64-v8a", "-P", API, "build", "-p", "solidcraft-headset", "--lib", "--profile", profile]);
    // The speech recogniser (apps/solidcraft-headset/src/speech.rs) is built in when the build
    // is told where its Android libraries are.
    let speech = speech_libraries()?;
    // The headset's own recogniser (apps/solidcraft-headset/src/speech/system.rs) is built in
    // when its Java class can be compiled.
    let dex = java_classes(root, tools, &work)?;
    let features: Vec<&str> =
        [store.is_some().then_some("store"), (!speech.is_empty()).then_some("speech"), dex.is_some().then_some("speech-system")]
            .into_iter()
            .flatten()
            .collect();
    if !features.is_empty() {
        c.args(["--features", &features.join(",")]);
    }
    // The recogniser's crate links the libraries in that folder, and fetches none itself.
    if let Some(dir) = speech.first().and_then(|(_, path)| path.parent()) {
        c.env("SHERPA_ONNX_LIB_DIR", dir);
    }
    c.env("ANDROID_NDK_HOME", &tools.ndk).env("ANDROID_HOME", &tools.sdk);
    crate::run(c, "cargo ndk build -p solidcraft-headset (arm64 Android; `cargo install cargo-ndk` if it is missing)")?;
    let library = target.join("aarch64-linux-android").join(folder).join(LIBRARY);
    let loader = loader(&out)?;

    let base = work.join("base.apk");
    let manifest = root.join("apps/solidcraft-headset/android/AndroidManifest.xml");
    let manifest = if store.is_none() && dex.is_none() {
        manifest
    } else {
        let mut text = std::fs::read_to_string(&manifest).map_err(|e| at(&manifest, e))?;
        if let Some(store) = store {
            text = store.manifest(&text)?;
        }
        if dex.is_some() {
            text = with_code(&text)?;
        }
        let made = work.join("AndroidManifest.xml");
        std::fs::write(&made, text).map_err(|e| at(&made, e))?;
        made
    };
    let mut c = Command::new(tools.tool("aapt2"));
    c.arg("link").arg("-o").arg(&base).arg("-I").arg(&tools.android_jar);
    c.arg("--manifest").arg(manifest);
    let name = env!("CARGO_PKG_VERSION");
    let code = match store {
        Some(store) => store.version_code,
        None => version_code(name).ok_or_else(|| format!("headset: the version {name} is not major.minor.patch"))?,
    };
    c.args(["--version-code", &code.to_string(), "--version-name", name]);
    crate::run(c, "aapt2 link (the manifest)")?;

    let unaligned = work.join("unaligned.apk");
    let mut libraries: Vec<(String, &Path)> = vec![(format!("lib/arm64-v8a/{LIBRARY}"), &library), ("lib/arm64-v8a/libopenxr_loader.so".to_string(), &loader)];
    libraries.extend(speech.iter().map(|(name, path)| (format!("lib/arm64-v8a/{name}"), path.as_path())));
    let libraries: Vec<(&str, &Path)> = libraries.iter().map(|(name, path)| (name.as_str(), *path)).collect();
    let mut assets = icon_assets(root)?;
    if let Some(dex) = dex {
        assets.push(("classes.dex".to_string(), dex));
    }
    pack(&base, &unaligned, &libraries, &assets)?;
    let aligned = work.join("aligned.apk");
    let mut c = Command::new(tools.tool("zipalign"));
    // The libraries on page boundaries, so Android maps them where they are (extractNativeLibs="false").
    if tools.page_size_flag {
        c.args(["-f", "-P", "16", "4"]);
    } else {
        c.args(["-f", "-p", "4"]);
    }
    c.arg(&unaligned).arg(&aligned);
    crate::run(c, "zipalign")?;

    if let Some(store) = store {
        return store.sign(tools, &aligned, &out.join(STORE_APK));
    }
    let keystore = debug_keystore(tools)?;
    let apk = out.join("solidcraft-headset.apk");
    let mut c = tools.java(tools.tool("apksigner"));
    c.arg("sign").arg("--ks").arg(&keystore);
    c.args(["--ks-pass", "pass:android", "--key-pass", "pass:android", "--ks-key-alias", "androiddebugkey", "--out"]);
    c.arg(&apk).arg(&aligned);
    crate::run(c, "apksigner sign (the Android debug key; needs Java 11 or later: set JAVA_HOME)")?;
    Ok(apk)
}

/// `manifest` saying that the package holds Java code ([`NO_CODE`], there exactly once).
fn with_code(manifest: &str) -> Result<String, String> {
    if manifest.matches(NO_CODE).count() != 1 {
        return Err(format!(
            "headset: apps/solidcraft-headset/android/AndroidManifest.xml must say `{NO_CODE}` exactly once: \
             the build turns it into `{HAS_CODE}` when it packs the Java class"
        ));
    }
    Ok(manifest.replacen(NO_CODE, HAS_CODE, 1))
}

/// Every file under `dir` whose name ends in `.ending`, in the order of their paths.
fn files_ending(dir: &Path, ending: &str) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).map_err(|e| at(&folder, e))? {
            let path = entry.map_err(|e| at(&folder, e))?.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == ending) {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The app's Java ([`JAVA`]) compiled into `work`: its `classes.dex`. None, with a note of what
/// is missing, where it cannot be compiled: the app is then built without the headset's own
/// speech recogniser and keeps its own.
fn java_classes(root: &Path, tools: &Tools, work: &Path) -> Result<Option<PathBuf>, String> {
    let sources = files_ending(&root.join(JAVA), "java")?;
    let without = |missing: String| {
        eprintln!("headset: note: {missing}: built without the headset's own speech recogniser ({JAVA})");
        Ok(None)
    };
    if sources.is_empty() {
        return without(format!("no .java file in {JAVA}"));
    }
    let bin = tools.java_home.as_ref().map(|home| home.join("bin")).filter(|bin| bin.join(exe("javac")).is_file());
    let Some(bin) = bin else {
        return without("no JDK with javac (set JAVA_HOME to a JDK 11 or later)".to_string());
    };
    let d8 = tools.build_tools.join("lib").join("d8.jar");
    if !d8.is_file() {
        return without(format!("no {}", d8.display()));
    }
    let platform = tools.android_jar.parent().and_then(|dir| dir.file_name()).and_then(|name| name.to_str()).and_then(|name| version(name).first().copied());
    if !platform.is_some_and(|level| level >= JAVA_PLATFORM) {
        return without(format!("no Android platform {JAVA_PLATFORM} or later (add one in Android Studio's SDK Manager)"));
    }
    let (classes, out) = (work.join("java-classes"), work.join("java-dex"));
    for dir in [&classes, &out] {
        // What an earlier build left: a class of a source that is gone must not be packed.
        if dir.is_dir() {
            std::fs::remove_dir_all(dir).map_err(|e| at(dir, e))?;
        }
        std::fs::create_dir_all(dir).map_err(|e| at(dir, e))?;
    }
    // Java 8's language and library, which every JDK from 9 on compiles and Android reads; the
    // Android classes from the platform's jar.
    let mut c = Command::new(bin.join(exe("javac")));
    c.args(["--release", "8", "-Xlint:-options", "-classpath"]).arg(&tools.android_jar).arg("-d").arg(&classes).args(&sources);
    crate::run(c, "javac (the app's Java class)")?;
    let mut c = Command::new(bin.join(exe("java")));
    c.arg("-cp").arg(&d8).args(["com.android.tools.r8.D8", "--release", "--min-api", API, "--lib"]).arg(&tools.android_jar);
    c.arg("--output").arg(&out).args(files_ending(&classes, "class")?);
    crate::run(c, "d8 (the app's Java class as classes.dex)")?;
    let dex = out.join("classes.dex");
    if !dex.is_file() {
        return Err(format!("headset: d8 made no {}", dex.display()));
    }
    Ok(Some(dex))
}

/// The variable naming the folder of the speech recogniser's Android libraries (arm64 `.so`
/// files): set, the app is built with its `speech` feature and they are packed beside it.
const SPEECH_LIBS: &str = "SOLIDCRAFT_HEADSET_SPEECH_LIBS";

/// The speech recogniser's libraries (file name, path), in the order of their names; none when
/// [`SPEECH_LIBS`] is not set.
fn speech_libraries() -> Result<Vec<(String, PathBuf)>, String> {
    let Some(dir) = std::env::var_os(SPEECH_LIBS).filter(|dir| !dir.is_empty()).map(PathBuf::from) else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| at(&dir, e))? {
        let path = entry.map_err(|e| at(&dir, e))?.path();
        if path.extension().is_some_and(|e| e == "so")
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
        {
            found.push((name.to_string(), path.clone()));
        }
    }
    if found.is_empty() {
        return Err(format!("headset: {SPEECH_LIBS} names {}, which holds no .so file", dir.display()));
    }
    found.sort();
    Ok(found)
}

/// Install `apk` on the headset connected over USB.
fn install(tools: &Tools, apk: &Path) -> Result<(), String> {
    let mut c = Command::new(&tools.adb);
    c.args(["install", "-r"]).arg(apk);
    crate::run(c, "adb install (the headset over USB, in developer mode)")
}

/// The store package's file, beside the everyday one in `target/headset`.
const STORE_APK: &str = "solidcraft-headset-store.apk";

/// The Android API level both packages target (Meta's store asks it of new apps; the everyday
/// package's manifest says it too, so what is tried every day is what the store gets); their
/// lowest stays [`API`].
const TARGET_API: &str = "34";

/// The store package's label when the environment names none.
const STORE_LABEL: &str = "VR CAD (alpha)";

/// Android's largest version code.
const MAX_VERSION_CODE: u32 = 2_100_000_000;

/// The environment that names the store package: nothing of it is in the repository, and the
/// passwords reach `apksigner` by their variables' names, never their values.
const ENV_PACKAGE: &str = "HEADSET_STORE_PACKAGE";
const ENV_LABEL: &str = "HEADSET_STORE_LABEL";
const ENV_VERSION_CODE: &str = "HEADSET_STORE_VERSION_CODE";
const ENV_KEYSTORE: &str = "HEADSET_STORE_KEYSTORE";
const ENV_KEY_ALIAS: &str = "HEADSET_STORE_KEY_ALIAS";
const ENV_KEYSTORE_PASS: &str = "HEADSET_STORE_KEYSTORE_PASS";
const ENV_KEY_PASS: &str = "HEADSET_STORE_KEY_PASS";

/// How to make a release key, said when the environment names none.
const MAKE_A_KEY: &str = "make one once, outside the repository, with `keytool -genkeypair -v -storetype PKCS12 -keystore <path>.p12 \
     -alias <alias> -keyalg RSA -keysize 4096 -validity 10000` (it asks for the password), and keep it and its password safe: \
     every update must be signed with it";

/// The store package's identity and release key, from the environment.
struct Store {
    package: String,
    label: String,
    version_code: u32,
    keystore: PathBuf,
    alias: String,
    /// The variable holding the key's password: its own, else the keystore's.
    key_pass_env: &'static str,
}

impl Store {
    /// The store package the environment names, refused with what is missing or wrong.
    fn from_env(root: &Path) -> Result<Store, String> {
        let var = |name: &str| std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let need = |name: &str, what: &str| var(name).ok_or_else(|| format!("headset: --store needs {name}: {what}"));
        let package = store_package(&need(ENV_PACKAGE, "the package name, a reverse domain you own (`com.yourname.vrcad`)")?)?;
        let label = var(ENV_LABEL).unwrap_or_else(|| STORE_LABEL.to_string());
        if label.chars().any(char::is_control) || label.chars().count() > 50 {
            return Err(format!("headset: {ENV_LABEL} is no app name (one line, at most 50 characters)"));
        }
        let code = need(ENV_VERSION_CODE, "the version code, a whole number above every one uploaded before")?;
        let version_code = code
            .parse::<u32>()
            .ok()
            .filter(|c| (1..=MAX_VERSION_CODE).contains(c))
            .ok_or_else(|| format!("headset: {ENV_VERSION_CODE} is {code:?}, not a whole number from 1 to {MAX_VERSION_CODE}"))?;
        let keystore = PathBuf::from(need(ENV_KEYSTORE, &format!("the release keystore's path; {MAKE_A_KEY}"))?);
        if !keystore.is_file() {
            return Err(format!("headset: {ENV_KEYSTORE} names no file; {MAKE_A_KEY}"));
        }
        let inside = |dir: &Path| keystore.canonicalize().ok().zip(dir.canonicalize().ok()).is_some_and(|(k, d)| k.starts_with(d));
        if inside(root) {
            return Err(format!("headset: {ENV_KEYSTORE} is inside the repository: keep the release key outside it"));
        }
        let alias = need(ENV_KEY_ALIAS, "the key's alias in the keystore")?;
        // Only whether they are set: apksigner reads them from the environment itself.
        let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
        if !set(ENV_KEYSTORE_PASS) {
            return Err(format!("headset: --store needs {ENV_KEYSTORE_PASS}: the keystore's password ({ENV_KEY_PASS} too when the key's differs)"));
        }
        let key_pass_env = if set(ENV_KEY_PASS) { ENV_KEY_PASS } else { ENV_KEYSTORE_PASS };
        Ok(Store { package, label, version_code, keystore, alias, key_pass_env })
    }

    /// The store's manifest, made from the everyday one: its package name and label, without the
    /// network permission (the control channel's, which the store build has not) and without
    /// being profileable; its SDKs as the everyday one has them, which must target [`TARGET_API`].
    /// Each change must find its line exactly once.
    fn manifest(&self, everyday: &str) -> Result<String, String> {
        let target = format!("android:targetSdkVersion=\"{TARGET_API}\"");
        if everyday.matches(target.as_str()).count() != 1 {
            return Err(format!(
                "headset: apps/solidcraft-headset/android/AndroidManifest.xml must target API {TARGET_API} \
                 (`{target}`, exactly once), as the store asks"
            ));
        }
        let changes = [
            (format!("package=\"{PACKAGE}\""), format!("package=\"{}\"", self.package), "the package name"),
            ("android:label=\"SolidCraft\"".to_string(), format!("android:label=\"{}\"", xml_escape(&self.label)), "the label"),
            ("<uses-permission android:name=\"android.permission.INTERNET\" />".to_string(), String::new(), "the network permission"),
            ("<profileable android:shell=\"true\" />".to_string(), String::new(), "profileable"),
        ];
        let mut text = everyday.to_string();
        for (from, to, what) in changes {
            if text.matches(from.as_str()).count() != 1 {
                return Err(format!(
                    "headset: the store's manifest is made from apps/solidcraft-headset/android/AndroidManifest.xml, \
                     where `{from}` ({what}) is not there exactly once: change Store::manifest to match it"
                ));
            }
            text = text.replacen(from.as_str(), &to, 1);
        }
        Ok(text)
    }

    /// Sign `aligned` with the release key into `apk`, and check that a v2 signature verifies.
    fn sign(&self, tools: &Tools, aligned: &Path, apk: &Path) -> Result<PathBuf, String> {
        let _ = std::fs::remove_file(apk);
        let mut c = tools.java(tools.tool("apksigner"));
        c.arg("sign").arg("--ks").arg(&self.keystore).arg("--ks-key-alias").arg(&self.alias);
        // The passwords by their variables' names: their values are on no command line.
        c.arg("--ks-pass").arg(format!("env:{ENV_KEYSTORE_PASS}"));
        c.arg("--key-pass").arg(format!("env:{}", self.key_pass_env));
        c.args(["--v2-signing-enabled", "true", "--out"]).arg(apk).arg(aligned);
        crate::run(c, "apksigner sign (the release key the environment names)")?;
        let (schemes, _) = signatures(tools, apk)?;
        if !schemes.iter().any(|s| s == "v2") {
            return Err(format!("headset: {} has no verified v2 signature (verified: {})", apk.display(), schemes.join(", ")));
        }
        Ok(apk.to_path_buf())
    }
}

/// `id` as the store package's name: Android's form (two or more parts, each a letter then
/// letters, digits or `_`), and not upstream's namespace.
fn store_package(id: &str) -> Result<String, String> {
    let parts: Vec<&str> = id.split('.').collect();
    let part = |p: &&str| p.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if parts.len() < 2 || !parts.iter().all(part) {
        return Err(format!("headset: {ENV_PACKAGE} is {id:?}, not a package name (`com.yourname.vrcad`)"));
    }
    if parts.first().zip(parts.get(1)).is_some_and(|(a, b)| a.eq_ignore_ascii_case("io") && b.eq_ignore_ascii_case("tangencylabs")) {
        return Err(format!("headset: {ENV_PACKAGE} is {id:?}, in upstream's namespace: name it in one you own"));
    }
    if parts.first().is_some_and(|a| a.eq_ignore_ascii_case("com")) && parts.get(1).is_some_and(|b| b.eq_ignore_ascii_case("example")) {
        eprintln!("headset: warning: {id} is a placeholder name; a store refuses com.example packages");
    }
    Ok(id.to_string())
}

/// `text` for an XML attribute in double quotes.
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// The signature schemes that verify on `apk` (`v2`, `v3`, ...) and its signers' certificates'
/// SHA-256 digests.
fn signatures(tools: &Tools, apk: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    // apksigner checks only the newest scheme the package's Android versions read (v3 from
    // Android 9), so v2 is checked again as Android 7 to 8.1 read it, which have no v3.
    let mut c = tools.java(tools.tool("apksigner"));
    c.args(["verify", "--verbose", "--print-certs"]).arg(apk);
    let report = output(c, "apksigner verify")?;
    let mut c = tools.java(tools.tool("apksigner"));
    c.args(["verify", "--verbose", "--min-sdk-version", "24", "--max-sdk-version", "27"]).arg(apk);
    let as_v2 = output(c, "apksigner verify (as Android 7 to 8.1)").unwrap_or_default();
    let mut schemes: Vec<String> = report
        .lines()
        .chain(as_v2.lines())
        .filter_map(|l| {
            let (scheme, verified) = l.strip_prefix("Verified using ")?.rsplit_once(": ")?;
            (verified.trim() == "true").then(|| scheme.split(' ').next().unwrap_or(scheme).to_string())
        })
        .collect();
    schemes.sort();
    schemes.dedup();
    let certificates =
        report.lines().filter_map(|l| l.split_once("certificate SHA-256 digest: ").map(|(_, digest)| digest.trim().to_string())).collect();
    Ok((schemes, certificates))
}

/// Run `c`, which must succeed: its standard output.
fn output(mut c: Command, what: &str) -> Result<String, String> {
    let out = c.output().map_err(|e| format!("{what}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{what}: {} {}", text(&out.stdout), text(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The value of `key='...'` in a line of `aapt2 dump badging`.
fn quoted<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = &line[line.find(&format!("{key}='"))? + key.len() + 2..];
    rest.split('\'').next()
}

/// `cargo xtask headset inspect`: what a package is, as a store reads it.
fn inspect(tools: &Tools, apk: &Path) -> Result<(), String> {
    if !apk.is_file() {
        return Err(format!("headset: no package at {} (build it first)", apk.display()));
    }
    let mut c = Command::new(tools.tool("aapt2"));
    c.args(["dump", "badging"]).arg(apk);
    let badging = output(c, "aapt2 dump badging")?;
    let mut c = Command::new(tools.tool("aapt2"));
    c.args(["dump", "xmltree", "--file", "AndroidManifest.xml"]).arg(apk);
    let tree = output(c, "aapt2 dump xmltree")?;
    let (schemes, certificates) = signatures(tools, apk)?;
    let size = std::fs::metadata(apk).map_err(|e| at(apk, e))?.len();
    let mut archive = zip::ZipArchive::new(File::open(apk).map_err(|e| at(apk, e))?).map_err(|e| at(apk, e))?;
    let (mut abis, mut entries) = (Vec::<String>::new(), Vec::new());
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(|e| at(apk, e))?;
        let name = entry.name().map_err(|e| at(apk, e))?.to_string();
        if let Some((abi, _)) = name.strip_prefix("lib/").and_then(|rest| rest.split_once('/'))
            && !abis.iter().any(|a| a == abi)
        {
            abis.push(abi.to_string());
        }
        entries.push((entry.compressed_size(), name));
    }
    entries.sort_by(|a, b| b.cmp(a));
    let line = |start: &str| badging.lines().find(|l| l.starts_with(start)).unwrap_or("");
    let package = line("package:");
    let get = |l: &str, key: &str| quoted(l, key).unwrap_or("?").to_string();
    let min = badging.lines().find_map(|l| l.strip_prefix("minSdkVersion:").or_else(|| l.strip_prefix("sdkVersion:"))).unwrap_or("?");
    let target = badging.lines().find_map(|l| l.strip_prefix("targetSdkVersion:")).unwrap_or("?");
    let permissions: Vec<String> = badging.lines().filter(|l| l.starts_with("uses-permission:")).map(|l| get(l, "name")).collect();
    let yes = |b: bool| if b { "yes" } else { "no" };
    let mb = |bytes: u64| format!("{:.1} MB", bytes as f64 / 1e6);
    println!("headset: {}", apk.display());
    println!("  package:      {} (label '{}')", get(package, "name"), get(line("application:"), "label"));
    println!("  version:      code {}, name {}", get(package, "versionCode"), get(package, "versionName"));
    println!("  SDK:          min {}, target {}", min.trim_matches('\''), target.trim_matches('\''));
    println!("  debuggable:   {}", yes(badging.lines().any(|l| l.starts_with("application-debuggable"))));
    println!("  profileable:  {}", yes(tree.contains("profileable")));
    println!("  permissions:  {}", if permissions.is_empty() { "none".to_string() } else { permissions.join(", ") });
    println!("  signatures:   {} (verified)", if schemes.is_empty() { "none".to_string() } else { schemes.join(", ") });
    for digest in &certificates {
        println!("  certificate:  SHA-256 {digest}");
    }
    let only_64 = !abis.is_empty() && abis.iter().all(|a| a == "arm64-v8a" || a == "x86_64");
    println!("  ABIs:         {}{}", abis.join(", "), if only_64 { " (64-bit only)" } else { " (NOT 64-bit only)" });
    let largest: Vec<String> = entries.iter().take(3).map(|(bytes, name)| format!("{name} {}", mb(*bytes))).collect();
    println!("  size:         {} ({size} bytes){}", mb(size), if size >= 1 << 30 { ", OVER 1 GB" } else { "" });
    println!("  largest:      {}", largest.join(", "));
    Ok(())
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

    /// The everyday manifest says once that it holds no Java code, which the build turns round
    /// when it packs the Java class; and that class is where the build looks for it.
    #[test]
    fn the_manifest_can_be_made_to_hold_java_code() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let manifest = std::fs::read_to_string(root.join("apps/solidcraft-headset/android/AndroidManifest.xml")).expect("the manifest");
        let made = with_code(&manifest).expect("one hasCode line");
        assert!(made.contains(HAS_CODE) && !made.contains(NO_CODE));
        assert!(with_code(&made).is_err(), "twice");
        assert!(manifest.contains("android.speech.RecognitionService"), "the recogniser's service is not seen without its <queries> entry");
        let sources = files_ending(&root.join(JAVA), "java").expect("the Java folder");
        assert!(sources.iter().any(|path| path.ends_with("io/tangencylabs/solidcraft/headset/OnDeviceSpeech.java")), "{sources:?}");
    }

    #[test]
    fn folder_versions_compare_by_number() {
        assert!(version("36.1.0") > version("35.0.0"));
        assert!(version("27.3.13750724") > version("27.0.12077973"));
        assert!(version("corretto-17.0.13") > version("corretto-11.0.25"));
        assert!(version("android-36") > version("android-34"));
    }
}
