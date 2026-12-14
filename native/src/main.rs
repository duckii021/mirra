mod camera;
mod gpu;
mod pipeline;
mod tracking;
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
    window::{Window, WindowId},
};
const PERIOD: Duration = Duration::from_nanos(33_333_333);

#[derive(Clone)]
struct Config {
    camera: usize,
    size: (u32, u32),
    flip: bool,
    vivid: bool,
    vcam: bool,
    worker: bool,
    benchmark: bool,
    duration: Option<Duration>,
    image: Option<PathBuf>,
    tracking: Vec<Kind>,
    reopen: Arc<AtomicBool>,
}
impl Config {
    fn title(&self) -> String {
        let suffix = if self.vivid { " • Vivid" } else { "" };
        format!("Mirra Core • {}{suffix}", env!("CARGO_PKG_VERSION"))
    }
}
fn parse(args: impl Iterator<Item = String>) -> Result<Config> {
    let mut c = Config {
        camera: 0,
        size: (1280, 720),
        flip: true,
        vivid: false,
        vcam: false,
        worker: false,
        benchmark: false,
        duration: None,
        image: None,
        tracking: vec![],
        reopen: Arc::default(),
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
    Ok(c)
}
fn emit(data: serde_json::Value) {
    let mut stdout = io::stdout().lock();
    let _ = writeln!(stdout, "@@EVENT:{data}");
    let _ = stdout.flush();
}

struct Viewer {
    window: Arc<Window>,
    gpu: gpu::Gpu,
    output: Option<unity::Sender>,
    pipeline: pipeline::Pipeline,
    next: Instant,
    start: Option<Instant>,
    last: Instant,
    previous_id: u64,
    debug: bool,
    reconnecting: bool,
    samples: Vec<f64>,
    presented: u32,
    requested: u32,
    report: Instant,
    report_id: u64,
}
impl Viewer {
    fn new(el: &ActiveEventLoop, c: &Config) -> Result<Self> {
        let (w, h) = c.size;
        let width = w.min(960);
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title(c.title())
                    .with_inner_size(PhysicalSize::new(width, (width * h / w).max(1))),
            )?,
        );
        let gpu = pollster::block_on(gpu::Gpu::new(window.clone(), c.size, c.flip))?;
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
            output,
            pipeline,
            next: now,
            start: None,
            last: now,
            previous_id: 0,
            debug: false,
            reconnecting: false,
            samples: vec![],
            presented: 0,
            requested: 0,
            report: now,
            report_id: 0,
        })
    }
    fn tick(&mut self, c: &Config) -> Result<bool> {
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
            self.window.set_title(&c.title());
            self.reconnecting = false;
        }
        let presented = self.gpu.render(&frame, c.vivid, self.output.as_mut())?;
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
            let tracking = self.pipeline.diagnostics();
            emit(
                json!({"type":"telemetry","timestamp":elapsed,"fps":fps,"p95_ms":p95,
                "capture_fps":(frame.id-self.report_id) as f64/secs,"preview_fps":self.presented as f64/secs,
                "requested_fps":self.requested as f64/secs,"tracking":tracking}),
            );
            if self.debug {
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
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => v.gpu.resize(s.width, s.height),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) => el.exit(),
                    PhysicalKey::Code(KeyCode::KeyO) => {
                        self.config.vivid = !self.config.vivid;
                        v.window.set_title(&self.config.title());
                    }
                    PhysicalKey::Code(KeyCode::KeyD) => {
                        v.debug = !v.debug;
                        if !v.debug {
                            v.window.set_title(&self.config.title());
                        }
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
fn run() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--help" | "-h") => {
            println!("Mirra Core {} | Windows x64\n--list | [--camera INDEX | --image PATH] [--size 1280x720] [--no-flip] [--vivid] [--vcam] [--tracking hands,face,pose,mask|all] [--duration SECONDS] [--worker] [--benchmark]\nO: toggle vivid colors, D: diagnostics, Esc: quit",env!("CARGO_PKG_VERSION"));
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
        std::thread::spawn(move || {
            for line in io::stdin().lock().lines().map_while(Result::ok) {
                if line.trim() == "reopen_camera" {
                    reopen.store(true, Ordering::Relaxed);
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
fn main() {
    match run() {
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
}
