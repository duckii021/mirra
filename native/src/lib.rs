pub mod app;
pub mod camera;
mod gpu;
pub(crate) mod modes;
mod pipeline;
mod tracking;
pub mod ui;
mod unity;

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
compile_error!("Mirra Core currently targets Windows x64");

use anyhow::{bail, ensure, Context, Result};
use serde_json::json;
use std::{
    io::{self, BufRead, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tracking::Kind;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    platform::windows::{WindowAttributesExtWindows, WindowExtWindows},
    window::{Window, WindowId},
};
const PERIOD: Duration = Duration::from_nanos(33_333_333);

#[derive(Clone)]
pub(crate) struct Config {
    camera: usize,
    calibrate: bool,
    root: PathBuf,
    commands: Arc<std::sync::Mutex<Vec<String>>>,
    size: (u32, u32),
    flip: bool,
    vivid: bool,
    vcam: bool,
    worker: bool,
    benchmark: bool,
    duration: Option<Duration>,
    image: Option<PathBuf>,
    tracking: Vec<Kind>,
    mode: Option<modes::Mode>,
    reopen: Arc<AtomicBool>,
    hud: Arc<AtomicBool>,
}
impl Config {
    fn title(&self) -> String {
        self.window_title(false)
    }
    fn window_title(&self, locked: bool) -> String {
        let suffix = if self.vivid { " • Vivid" } else { "" };
        let lock = if locked { " • Đã khóa" } else { "" };
        let mode = self.mode.map_or("Mirra Core", modes::Mode::title);
        format!("{mode} • {}{suffix}{lock}", env!("CARGO_PKG_VERSION"))
    }
}
fn parse(args: impl Iterator<Item = String>) -> Result<Config> {
    let mut c = Config {
        camera: 0,
        calibrate: false,
        commands: Arc::default(),
        root: std::env::current_exe()?
            .parent()
            .context("Missing executable folder")?
            .to_owned(),
        size: (1280, 720),
        flip: true,
        vivid: false,
        vcam: false,
        worker: false,
        benchmark: false,
        duration: None,
        image: None,
        tracking: vec![],
        mode: None,
        reopen: Arc::default(),
        hud: Arc::default(),
    };
    let mut args = args;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .with_context(|| format!("Missing value for {arg}"))
        };
        match arg.as_str() {
            "--camera" => c.camera = value()?.parse()?,
            "--size" => {
                let size = value()?;
                let (w, h) = size.split_once('x').context("Use WIDTHxHEIGHT")?;
                c.size = (w.parse()?, h.parse()?);
                ensure!(
                    (1..=3840).contains(&c.size.0) && (1..=2160).contains(&c.size.1),
                    "Maximum size is 3840x2160"
                );
            }
            "--app-dir" => c.root = value()?.into(),
            "--calibrate" => c.calibrate = true,
            "--mode" => {
                c.mode = Some(match value()?.as_str() {
                    "christmas_tree" => modes::Mode::ChristmasTree,
                    "snowman" => modes::Mode::Snowman,
                    "reaction" => modes::Mode::Reaction,
                    "fog_mirror" => modes::Mode::Fog,
                    _ => bail!("Expected reaction, fog_mirror, christmas_tree or snowman"),
                });
            }
            "--tracking" => {
                c.tracking.clear();
                for name in value()?.split(',') {
                    if name == "all" {
                        c.tracking = Kind::ALL.to_vec();
                        continue;
                    }
                    let kind = Kind::ALL
                        .into_iter()
                        .find(|k| k.name() == name)
                        .context("Expected hands,face,pose,mask or all")?;
                    if !c.tracking.contains(&kind) {
                        c.tracking.push(kind);
                    }
                }
            }
            "--duration" => {
                let secs: u64 = value()?.parse()?;
                ensure!(secs > 0, "Expected positive duration");
                c.duration = Some(Duration::from_secs(secs));
            }
            "--image" => c.image = Some(value()?.into()),
            "--vcam" => c.vcam = true,
            "--no-vcam" => c.vcam = false,
            "--no-flip" => c.flip = false,
            "--vivid" => c.vivid = true,
            "--worker" => c.worker = true,
            "--benchmark" => c.benchmark = true,
            _ => bail!("Unknown flag {arg}. Use --help"),
        }
    }
    if let Some(mode) = c.mode {
        c.tracking = mode.tracking();
    }
    if c.calibrate {
        ensure!(
            matches!(c.mode, Some(modes::Mode::Reaction)) && !c.vcam,
            "Calibration is a Reaction preview action"
        );
        c.tracking = vec![Kind::Face];
    }
    Ok(c)
}
pub(crate) fn emit(data: serde_json::Value) {
    let mut stdout = io::stdout().lock();
    let _ = writeln!(stdout, "@@EVENT:{data}");
    let _ = stdout.flush();
}

pub(crate) fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = std::fs::File::create_new(&tmp)?;
    let result = (|| -> Result<()> {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

struct Viewer {
    window: Arc<Window>,
    gpu: gpu::Gpu,
    effect: Option<Box<dyn modes::Effect>>,
    output: Option<unity::Sender>,
    pipeline: pipeline::Pipeline,
    next: Instant,
    start: Option<Instant>,
    last: Instant,
    previous_id: u64,
    debug: bool,
    locked: bool,
    shortcut_active: Option<bool>,
    reconnecting: bool,
    custom_title: bool,
    samples: Vec<f64>,
    presented: u32,
    requested: u32,
    report: Instant,
    report_id: u64,
}
fn load_preview_icons() -> Option<(winit::window::Icon, winit::window::Icon)> {
    let (w, h, rgba) = ui::theme::load_logo_rgba()?;
    let src = image::RgbaImage::from_raw(w, h, rgba)?;
    let small = image::imageops::resize(&src, 32, 32, image::imageops::FilterType::Lanczos3);
    let big = image::imageops::resize(&src, 64, 64, image::imageops::FilterType::Lanczos3);
    let small_icon = winit::window::Icon::from_rgba(small.into_raw(), 32, 32).ok()?;
    let big_icon = winit::window::Icon::from_rgba(big.into_raw(), 64, 64).ok()?;
    Some((small_icon, big_icon))
}

impl Viewer {
    fn new(el: &ActiveEventLoop, c: &Config) -> Result<Self> {
        let (w, h) = c.size;
        let width = w.min(960);
        let icons = load_preview_icons();
        let small_icon = icons.as_ref().map(|(s, _)| s.clone());
        let big_icon = icons.as_ref().map(|(_, b)| b.clone());
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title(c.title())
                    .with_inner_size(PhysicalSize::new(width, (width * h / w).max(1)))
                    .with_window_icon(small_icon.clone())
                    .with_taskbar_icon(big_icon.clone()),
            )?,
        );
        let mut gpu = pollster::block_on(gpu::Gpu::new(window.clone(), c.size, c.flip))?;
        window.set_window_icon(small_icon);
        window.set_taskbar_icon(big_icon);
        if let Some(mode) = c.mode {
            gpu.enable_overlay(mode.atlas())?;
        }
        let output = if c.vcam {
            Some(unity::Sender::new(c.size)?)
        } else {
            None
        };
        let pipeline = pipeline::Pipeline::start(c)?;
        let now = Instant::now();
        Ok(Self {
            window,
            gpu,
            effect: c.mode.map(|m| m.create(c)),
            output,
            pipeline,
            next: now,
            start: None,
            last: now,
            previous_id: 0,
            debug: false,
            locked: false,
            shortcut_active: None,
            reconnecting: false,
            custom_title: false,
            samples: vec![],
            presented: 0,
            requested: 0,
            report: now,
            report_id: 0,
        })
    }
    fn toggle_debug(&mut self, c: &Config) {
        self.debug = !self.debug;
        if let Some(effect) = &mut self.effect {
            effect.set_debug(self.debug);
        }
        if !self.debug && !self.reconnecting {
            self.window.set_title(&c.window_title(self.locked));
        }
    }
    fn tick(&mut self, c: &Config) -> Result<bool> {
        if c.hud.swap(false, Ordering::Relaxed) {
            self.toggle_debug(c)
        }
        if let Some(output) = &mut self.output {
            if let Some(export) = self.gpu.poll_export(output)? {
                self.requested += u32::from(export.requested);
                if c.benchmark {
                    emit(
                        json!({"type":"export","timestamp":self.start.unwrap().elapsed().as_secs_f64(),
                        "id":export.id,"readback_ms":export.readback_ms,"capture_to_send_ms":export.capture_to_send_ms,
                        "requested":export.requested}),
                    );
                }
            }
        }
        let now = Instant::now();
        if self
            .start
            .is_some_and(|t| c.duration.is_some_and(|d| now.duration_since(t) >= d))
        {
            return Ok(false);
        }
        if now < self.next {
            return Ok(true);
        }
        let Some(frame) = self.pipeline.latest()?.filter(|f| f.id != self.previous_id) else {
            if self.pipeline.recovering() {
                if !self.reconnecting {
                    self.reconnecting = true;
                    self.window
                        .set_title("Mirra Core • Đang kết nối lại camera…");
                    if let Some(effect) = &mut self.effect {
                        effect.reset_tracking()
                    }
                    self.gpu.clear_preview()?;
                }
                self.next = now + Duration::from_millis(50);
                return Ok(true);
            }
            ensure!(
                self.start.is_some() || self.last.elapsed() < Duration::from_secs(10),
                "No initial frame for 10 seconds"
            );
            self.next = now + Duration::from_millis(if self.start.is_some() { 1 } else { 5 });
            return Ok(true);
        };
        if self.reconnecting {
            self.window.set_title(&c.window_title(self.locked));
            self.reconnecting = false;
        }
        if let Some(effect) = &mut self.effect {
            for cmd in c.commands.lock().unwrap().drain(..) {
                effect.command(&cmd);
            }
            if effect.done() {
                return Ok(false);
            }
        }
        let (x, y) = frame.pixel_aspect;
        let scene = self
            .effect
            .as_mut()
            .map(|effect| effect.tick(&self.pipeline, x as f32 / y as f32));
        let presented = self
            .gpu
            .render(&frame, c.vivid, scene, self.output.as_mut())?;
        if let Some(effect) = &mut self.effect {
            if let Some(request) = effect.take_snapshot() {
                self.gpu.snapshot(request);
            }
            let is_locked = effect.locked();
            let lock_changed = self.locked != is_locked;
            if lock_changed {
                self.locked = is_locked;
                emit(json!({"type":"lock_changed","locked":self.locked}));
            }
            let active = effect.shortcut_active();
            if self.shortcut_active != active {
                self.shortcut_active = active;
                if let Some(active) = active {
                    emit(json!({"type":"shortcut_state","active":active}));
                }
            }
            if let Some(text) = effect.title() {
                self.window.set_title(&text);
                self.custom_title = true;
            } else if self.custom_title || lock_changed {
                if !self.debug && !self.reconnecting {
                    self.window.set_title(&c.window_title(self.locked));
                }
                self.custom_title = false;
            }
        }
        let done = Instant::now();
        let start = *self.start.get_or_insert_with(|| {
            emit(json!({
                "type": if c.vcam { "running_vcam" } else { "running_preview" },
                "width": c.size.0, "height": c.size.1,
                "pixel_aspect": frame.pixel_aspect, "vivid": c.vivid,
                "device": if c.vcam { "Unity Video Capture" } else { "preview" },
                "gpu": self.gpu.name, "version": env!("CARGO_PKG_VERSION")
            }));
            self.report = done;
            self.report_id = frame.id;
            done
        });
        let elapsed = done.duration_since(start).as_secs_f64();
        let latency = done.duration_since(frame.stamp).as_secs_f64() * 1000.;
        if self.previous_id != 0 {
            let interval = done.duration_since(self.last).as_secs_f64() * 1000.;
            self.samples.push(interval);
            self.presented += u32::from(presented);
            if c.benchmark {
                emit(
                    json!({"type":"frame","timestamp":elapsed,"id":frame.id,"interval_ms":interval,
                    "capture_to_submit_ms":latency,"preview":presented}),
                );
            }
        }
        self.previous_id = frame.id;
        self.last = done;
        let secs = done.duration_since(self.report).as_secs_f64();
        if secs >= 1. {
            let fps = self.samples.len() as f64 / secs;
            let p95 = percentile(&mut self.samples);
            let mut tracking = self.pipeline.diagnostics();
            if let Some(effect) = &self.effect {
                tracking[c.mode.unwrap().name()] = effect.diagnostics();
            }
            emit(
                json!({"type":"telemetry","timestamp":elapsed,"fps":fps,"p95_ms":p95,
                "capture_fps":(frame.id-self.report_id) as f64/secs,"preview_fps":self.presented as f64/secs,
                "requested_fps":self.requested as f64/secs,"tracking":tracking}),
            );
            if self.debug && !self.custom_title {
                let mut title =
                    format!("Mirra Core | {fps:.1} FPS | p95 {p95:.1} ms | {latency:.1} ms");
                if c.vivid {
                    title.push_str(" | Vivid");
                }
                if c.vcam {
                    title.push_str(&format!(" | Unity {:.1} fps", self.requested as f64 / secs));
                }
                for kind in &c.tracking {
                    let name = kind.name();
                    let key = if *kind == Kind::Mask { "mask" } else { "count" };
                    title.push_str(&format!(" | {name} {}", tracking[name][key]));
                }
                if let Some(mode) = c.mode {
                    let info = &tracking[mode.name()];
                    if let Some(pose) = info["shown"].as_str() {
                        title.push_str(&format!(" | {pose}"));
                    }
                }
                if self.locked {
                    title.push_str(" | Đã khóa");
                }
                self.window.set_title(&title);
            }
            self.samples.clear();
            self.presented = 0;
            self.requested = 0;
            self.report = done;
            self.report_id = frame.id;
        }
        self.next = if elapsed == 0. {
            done + PERIOD
        } else {
            (self.next + PERIOD).max(done)
        };
        Ok(true)
    }
}
fn percentile(data: &mut [f64]) -> f64 {
    data.sort_unstable_by(f64::total_cmp);
    data[(data.len() * 95).div_ceil(100) - 1]
}
struct App {
    config: Config,
    viewer: Option<Viewer>,
    error: Option<anyhow::Error>,
    stop: Arc<AtomicBool>,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.viewer.is_none() {
            match Viewer::new(el, &self.config) {
                Ok(v) => self.viewer = Some(v),
                Err(e) => {
                    self.error = Some(e);
                    el.exit();
                }
            }
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(v) = &mut self.viewer else { return };
        if let Some(effect) = &mut v.effect {
            if effect.event(&event, v.window.inner_size().into()) {
                v.toggle_debug(&self.config);
            }
        }
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => v.gpu.resize(s.width, s.height),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape | KeyCode::KeyQ) => el.exit(),
                    PhysicalKey::Code(KeyCode::KeyO) => {
                        self.config.vivid = !self.config.vivid;
                        if !v.debug && !v.reconnecting && !v.custom_title {
                            v.window.set_title(&self.config.window_title(v.locked));
                        }
                    }
                    PhysicalKey::Code(KeyCode::KeyD) => {
                        v.toggle_debug(&self.config);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.stop.load(Ordering::Relaxed) {
            el.exit();
            return;
        }
        if let Some(v) = &mut self.viewer {
            match v.tick(&self.config) {
                Ok(true) => {
                    let wake = if v.gpu.pending() {
                        v.next.min(Instant::now() + Duration::from_millis(2))
                    } else {
                        v.next
                    };
                    el.set_control_flow(ControlFlow::WaitUntil(wake))
                }
                Ok(false) => el.exit(),
                Err(e) => {
                    self.error = Some(e);
                    el.exit();
                }
            }
        }
    }
}
fn parse_app_dir(cmd: &str, default_root: &std::path::Path) -> Result<PathBuf> {
    let mut app_dir = default_root.to_owned();
    let mut rest = std::env::args().skip(2);
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--app-dir" => {
                app_dir = rest.next().context("Missing value for --app-dir")?.into();
            }
            _ => bail!("Unknown flag {arg} for {cmd}"),
        }
    }
    Ok(app_dir)
}

pub fn run_core() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--help" | "-h") => {
            println!("Mirra Core {} | Windows x64\n--list | --driver-status | --driver-install [--app-dir PATH] | --driver-uninstall [--app-dir PATH] | --inspect [--app-dir PATH] | --fog-config-get [--app-dir PATH] | --fog-config-set <JSON> [--reset] [--app-dir PATH] | [--camera INDEX | --image PATH] [--size 1280x720] [--no-flip] [--vivid] [--vcam] [--mode reaction|fog_mirror|christmas_tree|snowman] [--app-dir PATH] [--calibrate] [--tracking hands,face,pose,mask|all] [--duration SECONDS] [--worker] [--benchmark]\nO: toggle vivid colors, D: diagnostics, L: lock/unlock tree & snowman, T: room lights / melt snowman, Esc: quit",env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("--driver-status") => {
            emit(app::driver::detect_driver().to_event_json());
            return Ok(());
        }
        Some(cmd @ ("--driver-install" | "--driver-uninstall")) => {
            let core_root = std::env::current_exe()?
                .parent()
                .context("Missing executable folder")?
                .to_owned();
            let app_dir = parse_app_dir(cmd, &core_root)?;
            let install = cmd == "--driver-install";
            let (ok, message, status) = app::driver::change_driver(&app_dir, install);
            emit(json!({
                "type": "driver_changed",
                "ok": ok,
                "message": message,
                "driver": status.to_json(),
            }));
            return Ok(());
        }
        Some("--inspect") => {
            let core_root = std::env::current_exe()?
                .parent()
                .context("Missing executable folder")?
                .to_owned();
            let app_dir = parse_app_dir("--inspect", &core_root)?;
            emit(app::inspect(&core_root, &app_dir));
            return Ok(());
        }
        Some("--fog-config-get") => {
            let core_root = std::env::current_exe()?
                .parent()
                .context("Missing executable folder")?
                .to_owned();
            let app_dir = parse_app_dir("--fog-config-get", &core_root)?;
            emit(json!({
                "type": "fog_config",
                "data": app::config::load_fog_config(&app_dir),
            }));
            return Ok(());
        }
        Some("--fog-config-set") => {
            let core_root = std::env::current_exe()?
                .parent()
                .context("Missing executable folder")?
                .to_owned();
            let mut rest = std::env::args().skip(2);
            let raw_patch = rest
                .next()
                .context("Missing JSON patch for --fog-config-set")?;
            let patch: serde_json::Value =
                serde_json::from_str(&raw_patch).context("Invalid JSON patch")?;
            let mut reset = false;
            let mut app_dir = core_root;
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--reset" => reset = true,
                    "--app-dir" => {
                        app_dir = rest.next().context("Missing value for --app-dir")?.into();
                    }
                    _ => bail!("Unknown flag {arg} for --fog-config-set"),
                }
            }
            let saved = app::config::save_fog_config(&app_dir, &patch, reset)
                .map_err(|e| anyhow::anyhow!(e))?;
            emit(json!({
                "type": "fog_config",
                "data": saved,
            }));
            return Ok(());
        }
        Some("--list") => {
            let session = camera::Session::start()?;
            for (index, device) in session.devices()?.iter().enumerate() {
                let formats = camera::formats(device);
                emit(
                    json!({"type":"camera","index":index,"name":camera::name(device)?,"formats":formats.as_ref().ok(),"error":formats.err().map(|e|e.to_string())}),
                );
            }
            return Ok(());
        }
        _ => {}
    }
    let config = parse(std::env::args().skip(1))?;
    let stop = Arc::new(AtomicBool::new(false));
    if config.worker {
        let stop = stop.clone();
        let reopen = config.reopen.clone();
        let hud = config.hud.clone();
        let commands = config.commands.clone();
        std::thread::spawn(move || {
            for line in io::stdin().lock().lines().map_while(Result::ok) {
                if line.trim() == "hud" {
                    hud.fetch_xor(true, Ordering::Relaxed);
                }
                if line.trim() == "reopen_camera" {
                    reopen.store(true, Ordering::Relaxed);
                }
                if line == "lock"
                    || line == "shortcut"
                    || line == "recalibrate"
                    || line.starts_with("test:")
                    || line.starts_with('{')
                {
                    commands.lock().unwrap().push(line);
                    continue;
                }
                if line.trim() == "stop" {
                    break;
                }
            }
            stop.store(true, Ordering::Relaxed);
        });
    }
    emit(json!({"type":"opening_camera"}));
    let mut app = App {
        config,
        viewer: None,
        stop,
        error: None,
    };
    EventLoop::new()?.run_app(&mut app)?;
    if let Some(err) = app.error {
        return Err(err);
    }
    Ok(())
}

pub fn main_entry() {
    std::panic::set_hook(Box::new(|info| {
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("Lỗi nội bộ không xác định");
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".into());
        let message = format!("mirra-core gặp lỗi nghiêm trọng ({location}): {payload}");
        eprintln!("{message}");
        emit(json!({"type":"error","message":message}));
    }));
    match run_core() {
        Ok(()) => emit(json!({"type":"stopped","reason":"exited"})),
        Err(e) => {
            emit(json!({"type":"error","message":format!("{e:#}")}));
            emit(json!({"type":"stopped","reason":"error"}));
            std::process::exit(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_defaults() {
        let c = parse(std::iter::empty()).unwrap();
        assert!(c.tracking.is_empty() && !c.vcam && !c.vivid);
        assert!(parse(["--vivid".to_owned()].into_iter()).unwrap().vivid);
        assert_eq!(c.size, (1280, 720));
    }
    #[test]
    fn invalid_options() {
        for input in [
            "--size 0x720",
            "--size 4000x3000",
            "--tracking unknown",
            "--duration 0",
            "--camera",
        ] {
            assert!(parse(input.split_whitespace().map(String::from)).is_err());
        }
    }
    #[test]
    fn tail_latency() {
        let mut frames: Vec<_> = (1..=20).rev().map(f64::from).collect();
        assert_eq!(percentile(&mut frames), 19.);
    }
    #[test]
    fn mirror_and_vivid_flags_stay_consistent_across_all_modes() {
        for (mode_id, expected_title) in [
            ("reaction", "Reaction"),
            ("fog_mirror", "Fog Mirror"),
            ("christmas_tree", "Christmas Tree"),
            ("snowman", "Snowman"),
        ] {
            let flipped = parse(["--mode", mode_id].into_iter().map(String::from)).unwrap();
            assert!(flipped.flip);
            assert!(!flipped.vivid);
            assert!(flipped.window_title(false).starts_with(expected_title));

            let raw_vivid = parse(
                ["--mode", mode_id, "--no-flip", "--vivid"]
                    .into_iter()
                    .map(String::from),
            )
            .unwrap();
            assert!(!raw_vivid.flip);
            assert!(raw_vivid.vivid);
            assert!(raw_vivid.window_title(false).contains(" • Vivid"));
            let locked_title = raw_vivid.window_title(true);
            assert!(locked_title.contains(" • Vivid") && locked_title.contains(" • Đã khóa"));
        }
    }
    #[test]
    fn preview_window_icon_builds_cleanly() {
        assert!(load_preview_icons().is_some());
    }
}
