//! SolidCraft itself in the headset: the whole app (`SolveApp`) runs on a window no one sees
//! ([`hidden`]), painted offscreen each frame, and the VR interface the desktop's VR view runs
//! (`solidcraft_vr_ui`) draws the headset's frames from it and works it with the controllers. So
//! the headset shows the same design, belt, windows and tools as the desktop's VR view, and a
//! change there is in both.
//!
//! One thread does all of it ([`spawn`]): the OpenXR runtime shares the device's queue during a
//! frame, and Vulkan lets only one thread at a time use a queue. The frame's order is the
//! desktop's: the headset's frame (from the scenes the last frame's paint uploaded), then the
//! app's logic and UI, then the paint.

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui_wgpu::wgpu;
use serde_json::{Value, json};
use solidcraft_ui_egui::{Services, SolveApp};

use crate::control::{self, Control};
use crate::hidden;
use crate::storage::{self, Dirs, Every, PrefsFile};

/// What the platform tells the frames' thread between frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Life {
    /// The app may be ended from now on without a word (Android paused or stopped it, and kills
    /// such an app when it needs the memory): what is kept on disk is written now.
    Flush,
    /// The app is closing (Android destroyed the activity).
    Stop,
}

/// How long the frames' thread waits between frames while the runtime is not showing the app
/// (the headset is off, or the runtime's own menu is up), and how long the platform's thread
/// waits for its news.
pub const IDLE: Duration = Duration::from_millis(100);

/// The hidden window's colour format: the one egui-wgpu picks where there is no screen to show
/// on. Not sRGB, which the VR interface's pictures of the model take into account.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The 3D view's stencil bits, as the desktop has them.
const STENCIL_BITS: u8 = 8;

/// How often the log says how the frames go.
const REPORT_EVERY: Duration = Duration::from_secs(30);

/// Start `frames` on a thread of their own, with the kernel's stack (8 MiB: a design's rebuild
/// runs on it and recurses deeply, where a computer's main thread may have 1 MiB and Android's
/// glue thread an unknown size). The platform's own thread stays free to answer the system
/// whatever a frame is doing (Android closes an app that leaves its input unanswered).
pub fn spawn<T: Send + 'static>(frames: impl FnOnce() -> T + Send + 'static) -> std::io::Result<JoinHandle<T>> {
    solidcraft_engine::kernel::kernel_thread("solidcraft-headset").spawn(frames)
}

/// Run SolidCraft in the headset until the session ends (the headset's menu, Quit), the app is
/// closed from within (File › Exit), or `life` says [`Life::Stop`]. `life` is asked before every
/// frame for the platform's news, until it has none. `dirs`: where it keeps its preferences,
/// autosaves and saved designs; without them nothing is kept. `options`: what the launch asks of
/// the control channel (`control`). `icons`: the tool arc's 3D icons' files (the app's package,
/// the repository's folder on a computer), read beside the frames; without them the arc shows
/// its flat icons. `speech`: the speech thread's channels (`speech`), where there is one: sizes
/// said aloud go into the shape being drawn.
pub fn run(
    dirs: Option<Dirs>,
    options: control::Options,
    icons: Option<solidcraft_vr_ui::IconFiles>,
    speech: Option<crate::speech::Speech>,
    mut life: impl FnMut() -> Option<Life>,
) -> Result<(), solidcraft_xr::Error> {
    // First of all, as every program must: the first look at a command panics without it. (Up to
    // 0.68 `SolveApp::new` did it.)
    solidcraft_engine_app::install();
    // The models design files keep are trusted only from the source this program computes with.
    solidcraft_engine::io::set_evaluation_source(env!("SOLIDCRAFT_EVALUATION_SOURCE"));
    solidcraft_engine::kernel::start();
    // As the desktop app: each design's work runs with its own "Certify geometry" (off for new
    // designs, several times faster blends); without it every design certifies.
    solidcraft_engine::kernel::rigor::follow_designs();
    let (mut vr, gpu) = solidcraft_vr_ui::open_with(&solidcraft_vr_ui::headset_device)?;
    if let Some(files) = icons {
        vr.load_icon_models(files);
    }
    if let Some(speech) = speech {
        vr.hear(speech.words, speech.listen, speech.level);
    }
    let info = gpu.adapter.get_info();
    log::info!("SolidCraft headset: the VR session is open, on {} ({:?})", info.name.trim(), info.backend);
    let mut host = Host::new(gpu, dirs.as_ref());
    let mut control = Control::start(&mut host.app, options);
    let mut ui_ran = true;
    let mut report = Report::new(Instant::now());
    let mut status = vr.status().clone();
    'frames: loop {
        for news in std::iter::from_fn(&mut life) {
            match news {
                Life::Stop => break 'frames,
                Life::Flush => host.flush(),
            }
        }
        let began = Instant::now();
        // The control channel: the headset's own requests are answered now, before the frame
        // reads the controllers (a script of them counts from this frame); the rest go to the app,
        // which runs them in this frame's pass, as the desktop runs them between frames.
        control.tick(&mut host.app, began);
        control.pump(&mut vr, &report, began);
        let mut raw = host.input();
        // As the desktop: keys for the headset's window first, then the app's own hook.
        vr.take_keys(&mut raw);
        host.app.raw_input_hook(&mut raw);
        // While frames are shown this waits for the headset's next one, which paces the loop.
        vr.frame(&mut host.app, &host.ctx, &host.rs, std::mem::take(&mut ui_ran));
        let headset = began.elapsed();
        if *vr.status() != status {
            status = vr.status().clone();
            log::info!("SolidCraft headset: VR is {status:?}");
        }
        if !vr.has_session() {
            break;
        }
        raw.time = Some(host.clock.elapsed().as_secs_f64());
        let pass = host.pass(raw);
        report.window(pass.painted);
        ui_ran = true;
        if host.app.ready_to_quit() {
            break;
        }
        let now = Instant::now();
        if host.prefs_due(now) {
            host.write_prefs();
        }
        if vr.is_running() {
            let times = vr.times();
            // Late against the display's rate, which follows a change of it.
            report.budget = vr.frame_budget();
            report.frame(
                now,
                Sample {
                    headset: headset.saturating_sub(times.waited),
                    waited: times.waited,
                    drew: times.drew,
                    ui: pass.ui,
                    paint: pass.paint,
                    gpu: times.gpu.map(|g| g.span),
                },
            );
        } else {
            std::thread::sleep(IDLE);
        }
    }
    // What is kept goes to disk first: Android may end the app before the rest is done (it
    // gives a closing activity a few seconds). Then as the desktop closes: the session, while the
    // device is whole, and the app.
    host.flush();
    control.close();
    vr.shut_down();
    host.close();
    // The app's pictures and the window go before the device (`Host`'s fields, in order).
    drop(vr);
    drop(host);
    Ok(())
}

/// SolidCraft on the hidden window, on the device the headset's session was opened on. Its fields
/// are dropped in order: the app before the window's picture, both before the device.
pub(crate) struct Host {
    pub(crate) app: SolveApp,
    pub(crate) ctx: egui::Context,
    /// The window's picture, painted on a pass whose picture is read (a screenshot, `ui.screenshot`,
    /// copied out of it) or on every pass with the `HIDDEN_PAINT_ALWAYS` switch.
    target: wgpu::Texture,
    pub(crate) rs: egui_wgpu::RenderState,
    prefs: Option<PrefsFile>,
    /// The Preferences as last written, and when they and the rest are next compared.
    written: Option<solidcraft_ui_egui::prefs::Prefs>,
    look: Every,
    look_all: Every,
    /// The app's clock, for each frame's input.
    clock: Instant,
}

impl Host {
    /// SolidCraft started on `gpu`, its preferences read from `dirs` and its autosaves going there,
    /// SolidCraft's sample design open in the design view, and one pass of the window drawn (the
    /// VR interface's signs take their fonts from it).
    pub(crate) fn new(gpu: solidcraft_xr::Gpu, dirs: Option<&Dirs>) -> Host {
        // Pictures drawn off this thread (thumbnails, Home's cards) are drawn by the CPU: the
        // runtime uses the device's queue during a frame.
        solidcraft_ui_egui::gpu::install_cpu_picture_renderer();
        let rs = render_state(gpu);
        let ctx = egui::Context::default();
        solidcraft_ui_egui::fonts::setup_bundled_fonts(&ctx);
        if let Some(dirs) = dirs
            && let Err(e) = std::fs::create_dir_all(dirs.designs())
        {
            log::warn!("SolidCraft headset: designs cannot be saved in {}: {e}", dirs.designs().display());
        }
        // The belt's File › Open lists the designs saved here too (on a computer, where this
        // folder is the user's to put files in, it is the only one), and those saved among the
        // app's own files before the shared folder took them.
        if let Some(dirs) = dirs {
            solidcraft_vr_ui::open_designs_from(dirs.designs());
            solidcraft_vr_ui::open_designs_from(dirs.own_designs());
            solidcraft_vr_ui::open_pictures_from(dirs.pictures());
            // The shared pictures folder is there from the first start, to be found from a
            // computer, as the designs folder is.
            if let Some(pictures) = dirs.pictures_shared()
                && let Err(e) = std::fs::create_dir_all(&pictures)
            {
                log::warn!("SolidCraft headset: no pictures folder at {}: {e}", pictures.display());
            }
            // So is the exports folder, where the file window saves an export first.
            if let Err(e) = std::fs::create_dir_all(dirs.exports()) {
                log::warn!("SolidCraft headset: no exports folder at {}: {e}", dirs.exports().display());
            }
        }
        let mut app = SolveApp::new(solidcraft_engine::Session::new_design("Untitled"), services(dirs));
        // A rebuild goes on beside the frames, which the headset needs on time: the frame never
        // waits for it (the desktop waits up to `APPLY_AT_ONCE` so a quick one shows no computing
        // state; in the headset that wait is frames dropped). Its result is taken in a later frame.
        app.apply_off_thread = Some(std::time::Duration::ZERO);
        // Nobody sees the window: only the design view and the dialogs' logic are laid out.
        app.chrome_hidden = true;
        let mut prefs = dirs.map(|d| PrefsFile::new(d.prefs()));
        match prefs.as_mut().and_then(PrefsFile::read) {
            Some(text) => {
                app.load_prefs(&text);
                log::info!("SolidCraft headset: the preferences kept in {} are read", dirs.map(|d| d.data.display().to_string()).unwrap_or_default());
            }
            None => log::info!("SolidCraft headset: no preferences kept yet: the defaults"),
        }
        install_view(&mut app, &rs);
        open_sample(&mut app);
        solidcraft_ui_egui::open_elsewhere::start(&mut app);
        let every = autosave_every(app.autosave_minutes);
        match dirs {
            Some(dirs) => solidcraft_ui_egui::recovery_ui::start(&mut app, &dirs.recovery(), every),
            None => log::warn!("SolidCraft headset: no folder to keep things in: preferences, autosaves and saving are off"),
        }
        let target = window_texture(&rs);
        let (look, look_all) = (Every::new(storage::PREFS_CHANGED_EVERY), Every::new(storage::PREFS_ALL_EVERY));
        let mut host = Host { app, ctx, target, rs, prefs, written: None, look, look_all, clock: Instant::now() };
        // The first look, within a second, writes them all; the next full look is in a while.
        host.look_all.due(host.clock);
        let first = host.input();
        host.pass(first);
        host
    }

    /// This frame's input to the hidden window.
    pub(crate) fn input(&self) -> egui::RawInput {
        hidden::raw_input(self.clock.elapsed().as_secs_f64(), self.rs.device.limits().max_texture_dimension_2d as usize, Vec::new())
    }

    /// One pass of the hidden window (the app's logic and UI) at `raw`, painted: the paint uploads
    /// the design view's scenes, which the headset's next frame draws. How long its parts took.
    /// A screenshot the pass asked for (`ui.screenshot`) is copied out of the painted picture
    /// and handed back once the GPU has done it, a pass or two later, as a window's would be.
    pub(crate) fn pass(&mut self, raw: egui::RawInput) -> Pass {
        let began = Instant::now();
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(raw, |ui| {
            app.logic(ui.ctx());
            app.ui(ui);
        });
        let shots = screenshots(&mut out);
        let laid_out = Instant::now();
        app.retain_view_pictures(Some(&self.rs));
        let rs = &self.rs;
        // The picture is painted only when something reads it: a screenshot asked for this pass
        // (the VR panels draw their own pictures from the app). Otherwise only the paint callbacks
        // are prepared, the 3D view's uploading the scenes the eyes draw next frame.
        let why = if !shots.is_empty() {
            Some("screenshot")
        } else if solidcraft_vr_ui::hidden_paint_always() {
            Some("HIDDEN_PAINT_ALWAYS")
        } else {
            None
        };
        if why.is_some() {
            solidcraft_ui_egui::gpu::paint_output(egui::ViewportId::ROOT, &self.ctx, &mut out, &rs.renderer, &rs.device, &rs.queue, &self.target);
            if !shots.is_empty() {
                copy_out(rs, &self.target, shots);
            }
        } else {
            let size = self.target.size();
            solidcraft_ui_egui::gpu::prepare_output(&self.ctx, &mut out, &rs.renderer, &rs.device, &rs.queue, [size.width, size.height]);
        }
        // Done callbacks and buffer maps (a screenshot's among them); never waits.
        let _ = rs.device.poll(wgpu::PollType::Poll);
        Pass { ui: laid_out.saturating_duration_since(began), paint: laid_out.elapsed(), painted: why }
    }

    /// Whether the preferences file is due to be written at `now`: within a second of a change to
    /// the Preferences, and now and then for the rest it keeps. Writing it all out to compare it
    /// costs a frame or two on a headset, so that is rare.
    pub(crate) fn prefs_due(&mut self, now: Instant) -> bool {
        if self.prefs.is_none() {
            return false;
        }
        (self.look.due(now) && self.written.as_ref() != Some(&self.app.preferences)) || self.look_all.due(now)
    }

    /// Write the preferences if they changed since they were last written.
    pub(crate) fn write_prefs(&mut self) {
        let Some(prefs) = self.prefs.as_mut() else { return };
        // Whatever comes of it: a write that failed is tried again with the rest, not every second.
        self.written = Some(self.app.preferences.clone());
        // A panel layout that cannot be written portably keeps the one in the file, as the
        // desktop does, and the rest is written.
        let text = self.app.try_prefs().or_else(|reason| {
            log::warn!("SolidCraft headset: the panel layout was not saved: {reason}");
            self.app.prefs_with_stored_panel_layout(prefs.written())
        });
        match text.map(|text| prefs.write_if_changed(&text)) {
            Ok(Ok(_)) => {}
            Ok(Err(e)) | Err(e) => log::warn!("SolidCraft headset: the preferences were not saved: {e}"),
        }
    }

    /// The app may be ended from now on without a word: every open design's unsaved work and the
    /// preferences are written now.
    pub(crate) fn flush(&mut self) {
        solidcraft_ui_egui::recovery_ui::flush(&mut self.app);
        self.write_prefs();
    }

    /// Close as the desktop does, once the session is gone: work still running beside the frames
    /// ends, and the preferences are written once more.
    pub(crate) fn close(&mut self) {
        let app = &mut self.app;
        solidcraft_ui_egui::save_job::tick(app, true);
        if !solidcraft_engine::capture::close(Duration::from_secs(5)) {
            log::warn!("SolidCraft headset: a picture was still being drawn as the app closed");
        }
        solidcraft_ui_egui::recovery_ui::close(app);
        solidcraft_ui_egui::render_workspace::close(app);
        solidcraft_ui_egui::open_elsewhere::close(app);
        self.write_prefs();
        log::info!("SolidCraft headset: closed");
    }
}

/// The render state the app and the VR interface draw with, on the device the runtime made.
/// Built here rather than by egui-wgpu, which would list every adapter of every graphics API
/// again (on Android, OpenGL's too) for a device that is already chosen.
fn render_state(gpu: solidcraft_xr::Gpu) -> egui_wgpu::RenderState {
    let options = egui_wgpu::RendererOptions { msaa_samples: 1, depth_stencil_format: None, ..Default::default() };
    let renderer = egui_wgpu::Renderer::new(&gpu.device, FORMAT, options);
    let rs = egui_wgpu::RenderState {
        available_adapters: vec![gpu.adapter.clone()],
        renderer: std::sync::Arc::new(egui::epaint::mutex::RwLock::new(renderer)),
        target_format: FORMAT,
        adapter: gpu.adapter,
        instance: gpu.instance,
        device: gpu.device,
        queue: gpu.queue,
    };
    // What stock egui-wgpu's render state does not keep: the device's loss, watched from here on,
    // and the one sample the hidden window's own pass draws with (`gpu::window_device` reads them).
    solidcraft_ui_egui::gpu::watch_window(&rs, 1);
    rs
}

/// The hidden window's picture: as big as the window, in the renderer's format (RGBA, 8 bits), and
/// one a screenshot can be copied out of.
fn window_texture(rs: &egui_wgpu::RenderState) -> wgpu::Texture {
    let [width, height] = hidden::pixels(rs.device.limits().max_texture_dimension_2d);
    rs.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sc_headset_window"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: rs.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// Copy the painted window `target` out for the screenshots `shots` asked for: the GPU copies it
/// into a buffer, and once a later poll finds the buffer mapped its pixels go to each of them.
/// Nothing waits for it. A copy the device fails is said in the log; its requests then time out
/// as a window's would.
fn copy_out(rs: &egui_wgpu::RenderState, target: &wgpu::Texture, shots: Vec<egui::ScreenshotCallback>) {
    let size = target.size();
    let row = size.width * 4;
    let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = std::sync::Arc::new(rs.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sc_headset_screenshot"),
        size: u64::from(padded) * u64::from(size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    }));
    let mut encoder = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sc_headset_screenshot") });
    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: None };
    encoder.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, size);
    rs.queue.submit([encoder.finish()]);
    let held = std::sync::Arc::clone(&buffer);
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |mapped| {
        if let Err(e) = mapped {
            log::warn!("SolidCraft headset: a screenshot could not be read back: {e}");
            return;
        }
        let pixels: Vec<egui::Color32> = match held.slice(..).get_mapped_range() {
            Ok(range) => range
                .chunks(padded as usize)
                .flat_map(|line| line.get(..row as usize).unwrap_or_default().as_chunks::<4>().0)
                .map(|[r, g, b, a]| egui::Color32::from_rgba_premultiplied(*r, *g, *b, *a))
                .collect(),
            Err(e) => {
                log::warn!("SolidCraft headset: a screenshot could not be read back: {e}");
                return;
            }
        };
        held.unmap();
        let image = std::sync::Arc::new(egui::ColorImage::new([size.width as usize, size.height as usize], pixels));
        for shot in shots {
            shot.complete(std::sync::Arc::clone(&image));
        }
    });
}

/// The screenshots a pass asked egui for (`ui.screenshot`), taken out of its commands: the hidden
/// window answers them itself, as a window's integration does.
fn screenshots(out: &mut egui::FullOutput) -> Vec<egui::ScreenshotCallback> {
    let mut shots = Vec::new();
    if let Some(root) = out.viewport_output.get_mut(&egui::ViewportId::ROOT) {
        for command in std::mem::take(&mut root.commands) {
            match command {
                egui::ViewportCommand::Screenshot(shot) => shots.push(shot),
                other => root.commands.push(other),
            }
        }
    }
    shots
}

/// The services the headset has: VR (always), and the file pickers, which the file window in
/// the headset answers (`vr_files`), in the app's own and shared folders. No network or
/// programs.
fn services(dirs: Option<&Dirs>) -> Services {
    let mut services = Services { vr_status: Some(String::new()), vr_connected: true, ..Default::default() };
    if let Some(dirs) = dirs {
        services.vr_files = solidcraft_ui_egui::vr_files::Shared::new(dirs.file_places(), true);
        solidcraft_ui_egui::vr_files::install(&mut services);
    }
    services
}

/// The 3D view's pipelines, on this thread before the headset's first frame (their anti-aliasing
/// check uses the queue, which the runtime shares from then on), with the desktop's depth and the
/// anti-aliasing the preferences ask for where the device draws it.
fn install_view(app: &mut SolveApp, rs: &egui_wgpu::RenderState) {
    // The light of the 3D look the preferences keep is built here, not in the first frame.
    solidcraft_ui_egui::gpu::expect_look(&app.preferences);
    let depth_bits = if rs.device.features().contains(solidcraft_viewport_gpu::FLOAT_DEPTH_STENCIL) { 32 } else { 24 };
    let depth = egui_wgpu::depth_format_from_bits(depth_bits, STENCIL_BITS);
    let supported = solidcraft_ui_egui::gpu::supported_msaa_samples(&rs.adapter, &rs.device, rs.target_format, depth);
    let backend = rs.adapter.get_info().backend;
    let asked = solidcraft_ui_egui::gpu::scene_samples(backend, app.preferences.msaa, &supported);
    let samples = app.set_wgpu_split(rs, depth_bits, STENCIL_BITS, asked);
    app.msaa_supported = solidcraft_ui_egui::gpu::scene_sample_choices(backend, supported);
    if app.viewport.gpu.is_some() {
        log::info!("SolidCraft headset: the 3D view draws with {depth_bits}-bit depth, MSAA {samples}x");
    } else {
        log::error!("SolidCraft headset: the 3D view could not be set up on this device");
    }
}

/// SolidCraft's sample design, open in the design view as `--sample` opens it on the desktop: the
/// headset shows a model from the start, and has no file picker to open one with.
fn open_sample(app: &mut SolveApp) {
    match app.session.run_script(&solidcraft_engine::sample::script()) {
        Ok(_) => log::info!("SolidCraft headset: the sample design is open"),
        Err(e) => {
            log::warn!("SolidCraft headset: the sample design did not open: {e}");
            app.set_status(format!("sample: {e}"), true);
        }
    }
    app.session.doc_mut().name = "Sample Plate".into();
    app.session.mark_saved();
    app.session.undo.clear();
    app.cam.set_view(solidcraft_viewport::StandardView::Iso);
    app.fit_view();
}

/// How often designs are autosaved, from the preference in minutes (none or not a number: as good
/// as never), as the desktop reads it.
fn autosave_every(minutes: f64) -> Duration {
    let seconds = if minutes > 0.0 { minutes * 60.0 } else { f64::MAX / 4.0 };
    Duration::try_from_secs_f64(seconds.min(1e9)).unwrap_or(Duration::MAX)
}

/// How long the parts of one pass of the hidden window took.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pass {
    /// The app's logic and its UI laid out (`run_ui`).
    pub(crate) ui: Duration,
    /// The window's picture painted (the shapes made into triangles, the design view's scenes
    /// uploaded, the commands recorded and submitted), or on a frame nothing reads it only the
    /// paint callbacks prepared (the design view's scenes uploaded).
    pub(crate) paint: Duration,
    /// Why the picture was painted this pass (a screenshot, or the `HIDDEN_PAINT_ALWAYS` switch);
    /// `None`: only its callbacks were prepared.
    pub(crate) painted: Option<&'static str>,
}

/// Where one frame's time went.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sample {
    /// The headset's part, less its waiting: the controllers, the VR interface, the eyes drawn.
    pub(crate) headset: Duration,
    /// Waiting for the headset's frame.
    pub(crate) waited: Duration,
    /// The eyes drawn (in `headset`).
    pub(crate) drew: Duration,
    pub(crate) ui: Duration,
    pub(crate) paint: Duration,
    /// The GPU's time for a frame shortly before (`solidcraft_vr_ui::GpuFrame::span`: from the
    /// frame's first timestamp to its last), where it is taken: the headset's `GPU_TIMES` switch
    /// is on and the device has timestamp queries.
    pub(crate) gpu: Option<Duration>,
}

impl Sample {
    /// The frame's work, without the wait.
    fn work(&self) -> Duration {
        self.headset + self.ui + self.paint
    }
}

/// How the frames go, said in the log now and then: how many were shown and how many came late,
/// and where the time went (the median, the 95th percentile and the longest of each part).
pub(crate) struct Report {
    since: Instant,
    last: Option<Instant>,
    /// Each frame's time from the one before (microseconds), and its parts.
    periods: Vec<u32>,
    samples: Vec<Sample>,
    /// What the log said last, as numbers (`vr.state`'s `frames.last`).
    said: Option<Value>,
    /// How long a frame may take at the rate the display runs at now: a frame is late against it
    /// (against the usual frame, the median, where it is not known).
    pub(crate) budget: Option<Duration>,
    /// How many passes of the hidden window painted its picture since the log last spoke.
    painted: usize,
    /// The hidden window's last pass: whether it ran, whether it painted and why (`vr.state`'s
    /// `hidden`).
    hidden: Value,
}

impl Report {
    pub(crate) fn new(now: Instant) -> Report {
        Report { since: now, last: None, periods: Vec::new(), samples: Vec::new(), said: None, budget: None, painted: 0, hidden: Value::Null }
    }

    /// The hidden window's pass ran this frame, its picture painted for the reason `painted` gives
    /// (`None`: only its paint callbacks prepared, nothing reading the picture).
    pub(crate) fn window(&mut self, painted: Option<&'static str>) {
        self.painted += usize::from(painted.is_some());
        self.hidden = json!({"ran": true, "painted": painted.is_some(), "why": painted});
    }

    /// `vr.state`'s `hidden`: the hidden window's last pass (null before the first).
    pub(crate) fn hidden(&self) -> Value {
        self.hidden.clone()
    }

    /// A frame was shown at `now`, its parts taking `sample`.
    pub(crate) fn frame(&mut self, now: Instant, sample: Sample) {
        if let Some(last) = self.last {
            self.periods.push(micros(now.saturating_duration_since(last)));
        }
        self.last = Some(now);
        self.samples.push(sample);
        let over = now.saturating_duration_since(self.since);
        if over >= REPORT_EVERY {
            log::info!("SolidCraft headset: {}", self.text(over));
            let (last, said, budget, hidden) = (self.last, Some(self.numbers(over)), self.budget, std::mem::take(&mut self.hidden));
            *self = Report::new(now);
            (self.last, self.said, self.budget, self.hidden) = (last, said, budget, hidden);
        }
    }

    /// How many frames came a frame or more late of those in `periods`: shown half again the
    /// frame budget (where it is not known, the usual time: the median) after the one before.
    fn late(&self) -> usize {
        let usual = self.budget.map(micros).filter(|b| *b > 0).unwrap_or_else(|| spread(self.periods.clone())[0]);
        self.periods.iter().filter(|p| u64::from(**p) * 2 > u64::from(usual) * 3).count()
    }

    /// The parts of a frame, with what each sample spent on it.
    const PARTS: [(&'static str, fn(&Sample) -> Duration); 6] = [
        ("work", Sample::work),
        ("waiting", |s| s.waited),
        ("headset", |s| s.headset),
        ("eyes", |s| s.drew),
        ("logic_and_ui", |s| s.ui),
        ("paint", |s| s.paint),
    ];

    /// The GPU's times of the frames that have one ([`Sample::gpu`]), as [`spread`] gives them
    /// (microseconds); `None` where none has.
    fn gpu(&self) -> Option<[u32; 3]> {
        let times: Vec<u32> = self.samples.iter().filter_map(|s| s.gpu).map(micros).collect();
        (!times.is_empty()).then(|| spread(times))
    }

    /// The frames of `over` as numbers: how many, how many a second, how many late, each part's
    /// median, 95th percentile and longest (ms), and the GPU's (`gpu_ms`, the same three over the
    /// frames that have one; null where none has).
    pub(crate) fn numbers(&self, over: Duration) -> Value {
        let rate = self.samples.len() as f64 / over.as_secs_f64().max(1e-3);
        let parts: serde_json::Map<String, Value> = Self::PARTS
            .iter()
            .map(|(name, take)| {
                let spread = spread(self.samples.iter().map(|s| micros(take(s))).collect());
                ((*name).to_string(), json!(spread.map(|m| f64::from(m) / 1000.0)))
            })
            .collect();
        let budget = self.budget.map(|b| b.as_secs_f64() * 1000.0);
        let gpu = self.gpu().map(|spread| spread.map(|m| f64::from(m) / 1000.0));
        json!({
            "seconds": over.as_secs_f64(),
            "frames": self.samples.len(),
            "per_second": rate,
            "late": self.late(),
            "budget_ms": budget,
            "ms": parts,
            "gpu_ms": gpu,
            // Passes of the hidden window that painted its picture (the rest only prepared it).
            "window_painted": self.painted,
        })
    }

    /// `vr.state`'s `frames`: the frames since the log last spoke (`now`), and what it said then
    /// (`last`, null before it has).
    pub(crate) fn json(&self, now: Instant) -> Value {
        json!({"now": self.numbers(now.saturating_duration_since(self.since)), "last": self.said, "report_every_s": REPORT_EVERY.as_secs()})
    }

    /// What the log says for the frames of `over`.
    pub(crate) fn text(&self, over: Duration) -> String {
        let rate = self.samples.len() as f64 / over.as_secs_f64().max(1e-3);
        let late = self.late();
        let part = |name: &str, take: fn(&Sample) -> Duration| {
            let [median, high, most] = spread(self.samples.iter().map(|s| micros(take(s))).collect());
            format!("{name} {}/{}/{}", ms(median), ms(high), ms(most))
        };
        let budget = self.budget.map_or(String::new(), |b| format!(" (a frame may take {:.1} ms)", b.as_secs_f64() * 1000.0));
        // The GPU's time, where it was taken (the headset's GPU_TIMES switch).
        let gpu = self.gpu().map_or(String::new(), |[median, high, most]| format!(", gpu {}/{}/{}", ms(median), ms(high), ms(most)));
        format!(
            "{rate:.0} frames a second, {late} late{budget}; ms (median/95%/longest): {}, {}, {}, {}, {}, {}{gpu}; window painted {} times",
            part("work", Sample::work),
            part("waiting", |s| s.waited),
            part("headset", |s| s.headset),
            part("eyes", |s| s.drew),
            part("logic and UI", |s| s.ui),
            part("paint", |s| s.paint),
            self.painted
        )
    }
}

/// `d` in whole microseconds (at most `u32::MAX`, over an hour).
fn micros(d: Duration) -> u32 {
    u32::try_from(d.as_micros()).unwrap_or(u32::MAX)
}

/// Microseconds as milliseconds with one decimal.
fn ms(micros: u32) -> String {
    format!("{:.1}", f64::from(micros) / 1000.0)
}

/// The median, the 95th percentile and the largest of `values` (all 0 for none).
pub(crate) fn spread(mut values: Vec<u32>) -> [u32; 3] {
    values.sort_unstable();
    let at = |q: f64| {
        let i = ((values.len().saturating_sub(1)) as f64 * q).round() as usize;
        values.get(i).copied().unwrap_or(0)
    };
    [at(0.5), at(0.95), values.last().copied().unwrap_or(0)]
}
