mod gesture;
mod gpu;
mod mask;
mod settings;
use super::*;
use gesture::{Action, Sample, Tracker};
pub(crate) use gpu::Blur;
use mask::Mask;
use serde_json::{json, Value};
pub(crate) use settings::Settings;
use winit::{
    event::{ElementState, MouseButton},
    keyboard::{KeyCode, PhysicalKey},
};
pub(crate) struct Layer {
    pub visible: bool,
    changed: bool,
    w: u32,
    h: u32,
    pixels: Vec<u8>,
    blur: f32,
    density: f32,
    white: f32,
}
pub(super) struct Fog {
    scene: Scene,
    mask: Mask,
    settings: Settings,
    tracker: Tracker,
    samples: [Sample; 2],
    start: Instant,
    last: f32,
    report: f32,
    frames: usize,
    previous: u64,
    manual: f32,
    session: String,
    revision: Option<u64>,
    save: Option<Snapshot>,
    cursor: Option<Point>,
    mouse_left: bool,
    mouse_right: bool,
    debug: bool,
}
impl Fog {
    pub fn new(c: &crate::Config) -> Self {
        let mut scene = Scene::new(c.size, c.flip);
        let scale = (480. / scene.h).min(1.);
        let (w, h) = (
            (scene.w * scale).round().max(1.) as u32,
            (scene.h * scale).round().max(1.) as u32,
        );
        scene.fog = Some(Layer {
            visible: false,
            changed: false,
            w,
            h,
            pixels: vec![0; (w * h) as usize],
            blur: 0.,
            density: 0.,
            white: 0.,
        });
        let session = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let mut settings = Settings::default();
        if c.worker {
            crate::emit(
                json!({"type":"worker_ready","session":session,"microphones":[],"pid":std::process::id()}),
            );
        } else if let Ok(bytes) = std::fs::read(c.root.join("fog_mirror_config.json")) {
            if let Ok(mut v) = serde_json::from_slice::<Value>(&bytes) {
                if v["version"] == 1 {
                    if let Some(cfg) = v["config"].as_object_mut() {
                        cfg.remove("draw_delay_ms");
                        if let Some(old) = cfg.remove("wipe_guard_ms") {
                            cfg.entry("fog_guard_ms").or_insert(old);
                        }
                    }
                    let _ = settings.apply(&v["config"]);
                }
            }
        }
        Self {
            scene,
            settings,
            session,
            mask: Mask::new(w as usize, h as usize),
            tracker: Tracker::default(),
            samples: Default::default(),
            start: Instant::now(),
            last: 0.,
            report: 0.,
            frames: 0,
            previous: 0,
            manual: 0.,
            revision: None,
            save: None,
            cursor: None,
            mouse_left: false,
            mouse_right: false,
            debug: false,
        }
    }
    fn cursor_moved(&mut self, pos: (f32, f32), size: (u32, u32)) {
        let (vx, vy, vw, vh) =
            crate::gpu::viewport(size.0 as f32, size.1 as f32, self.scene.w / self.scene.h);
        if vw <= 0. || vh <= 0. {
            return;
        }
        let p = Point::new((pos.0 - vx) / vw, (pos.1 - vy) / vh);
        self.cursor = Some(p);
        if self.mouse_left {
            self.mask.draw_mouse(p, &self.settings);
        } else if self.mouse_right {
            self.mask.wipe_mouse(p, &self.settings);
        }
    }
    fn mouse_button(&mut self, button: MouseButton, pressed: bool) {
        let inside = self
            .cursor
            .filter(|p| (0. ..=1.).contains(&p.x) && (0. ..=1.).contains(&p.y));
        match (button, pressed) {
            (MouseButton::Left, true) => {
                if let Some(p) = inside {
                    self.mouse_right = false;
                    self.mask.end_mouse_wipe();
                    self.mouse_left = true;
                    self.mask.draw_mouse(p, &self.settings);
                }
            }
            (MouseButton::Left, false) => {
                self.mouse_left = false;
                self.mask.end_mouse_draw();
            }
            (MouseButton::Right, true) => {
                if let Some(p) = inside {
                    self.mouse_left = false;
                    self.mask.end_mouse_draw();
                    self.mouse_right = true;
                    self.mask.wipe_mouse(p, &self.settings);
                }
            }
            (MouseButton::Right, false) => {
                self.mouse_right = false;
                self.mask.end_mouse_wipe();
            }
            _ => {}
        }
    }
    fn end_mouse(&mut self) {
        self.mouse_left = false;
        self.mouse_right = false;
        self.mask.end_mouse_draw();
        self.mask.end_mouse_wipe();
    }
    fn step_hands(&mut self, d: &crate::tracking::Detection, t: f32) {
        self.samples = self.tracker.update(d, &self.scene, t, &self.settings);
        if self.mouse_left || self.mouse_right {
            for s in &mut self.samples {
                if s.action == Action::Fog {
                    s.action = Action::Idle;
                }
            }
        }
        self.mask
            .apply(&self.samples, t - self.last, &self.settings);
        self.last = t;
    }
    fn process(&mut self, v: &Value) -> Result<(), String> {
        if v["session"] != self.session {
            return Ok(());
        }
        if v["type"] == "configure" {
            let rev = v["revision"].as_u64().ok_or("Invalid revision")?;
            if self.revision.is_some_and(|old| old > rev) {
                return Ok(());
            }
            self.settings.apply(&v["patch"])?;
            self.revision = Some(rev);
            crate::emit(
                json!({"type":"config_applied","revision":rev,"session":self.session,"config":self.settings.0}),
            );
            return Ok(());
        }
        if v["type"] != "command" || !v["payload"].is_object() {
            return Err("Invalid command".into());
        }
        let id = v["request_id"].as_str().ok_or("Missing request id")?;
        let payload = &v["payload"];
        let name = v["name"].as_str().ok_or("Missing action")?;
        match name {
            "clear" => self.mask.reset(0.),
            "refill" => self.mask.reset(0.55),
            "undo" => self.mask.undo(),
            "fog_hold" => {
                self.manual = if payload["active"].as_bool().ok_or("Invalid hold")? {
                    self.start.elapsed().as_secs_f32() + 0.5
                } else {
                    0.
                }
            }
            "save_png" => {
                let path =
                    std::path::PathBuf::from(payload["path"].as_str().ok_or("Missing path")?);
                if !path.is_absolute()
                    || !path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("png"))
                {
                    return Err("Chọn đường dẫn PNG đầy đủ".into());
                }
                if self.save.is_some() {
                    return Err("Đang lưu ảnh trước".into());
                }
                self.save = Some(Snapshot {
                    session: self.session.clone(),
                    id: id.into(),
                    path,
                });
                return Ok(());
            }
            _ => return Err("Unknown action".into()),
        }
        crate::emit(
            json!({"type":"command_done","session":self.session,"request_id":id,"name":name}),
        );
        Ok(())
    }
    fn cursors(&mut self) {
        let s = &mut self.scene;
        if !self.settings.on("show_cursor") {
            return;
        }
        for sample in self.samples {
            let p = Point::new(sample.p.x * s.w, sample.p.y * s.h);
            let span = sample.span * s.h;
            match sample.action {
                Action::Draw => s.circle(
                    DOT,
                    p,
                    (10. * s.h / 720.).max(6.),
                    [0.16, 0.58, 1.],
                    1.,
                    false,
                ),
                Action::Wipe => s.circle(
                    RING,
                    p,
                    2. * span * self.settings.num("wipe_size"),
                    GOLD,
                    0.8,
                    false,
                ),
                Action::Fog => s.circle(RING, p, span.max(16.), WHITE, 0.8, false),
                _ => {
                    for j in 0..(24. * sample.progress) as usize {
                        let a = j as f32 * std::f32::consts::TAU / 24.;
                        s.circle(
                            DOT,
                            Point::new(p.x + 16. * a.sin(), p.y - 16. * a.cos()),
                            4.,
                            WHITE,
                            1.,
                            false,
                        );
                    }
                }
            }
        }
    }
}
impl Effect for Fog {
    fn command(&mut self, line: &str) {
        let v: Value = serde_json::from_str(line).unwrap_or_default();
        if let Err(message) = self.process(&v) {
            crate::emit(
                json!({"type":"command_error","session":self.session,"message":message,"revision":v["revision"],"request_id":v["request_id"]}),
            )
        }
    }
    fn take_snapshot(&mut self) -> Option<Snapshot> {
        self.save.take()
    }
    fn reset_tracking(&mut self) {
        self.samples = Default::default();
        self.tracker = Tracker::default();
        self.manual = 0.;
        self.end_mouse();
    }
    fn tick(&mut self, pipeline: &Pipeline, aspect: f32) -> &Scene {
        let t = self.start.elapsed().as_secs_f32();
        self.scene.aspect = aspect;
        self.scene.sprites.clear();
        self.scene.split = 0;
        for (_, id, d) in pipeline.detections() {
            if id != self.previous {
                self.previous = id;
                self.step_hands(&d, t);
            } else if t - self.last > 0.25 {
                self.samples = Default::default();
                continue;
            }
            if self.debug {
                for p in &d.landmarks {
                    if p.len() != 21 {
                        continue;
                    }
                    for base in [1, 5, 9, 13, 17] {
                        for i in base..base + 4 {
                            let prev = if i == base { 0 } else { i - 1 };
                            self.scene.line(
                                self.scene.map(p[prev]),
                                self.scene.map(p[i]),
                                2.,
                                [0.2, 1., 0.48],
                                false,
                            );
                        }
                    }
                }
            }
        }
        if t < self.manual {
            self.mask.mist()
        }
        let l = self.scene.fog.as_mut().unwrap();
        self.mask.upload(l);
        l.blur = self.settings.num("blur");
        l.white = self.settings.num("whiteness");
        l.density = self.settings.num("density");
        self.cursors();
        self.frames += 1;
        if t - self.report >= 0.2 {
            let mut msg = self.diagnostics();
            msg["type"] = json!("telemetry");
            msg["session"] = json!(self.session);
            msg["fps"] = json!(self.frames as f32 / (t - self.report));
            crate::emit(msg);
            self.frames = 0;
            self.report = t;
        }
        &self.scene
    }
    fn diagnostics(&self) -> Value {
        json!({"hands":self.samples.iter().filter(|p|p.span>0.).count(),"fogHands":self.samples.iter().filter(|p|p.action==Action::Fog).count(),
        "canUndo":self.mask.can_undo(),"width":self.scene.w,"height":self.scene.h,"micReady":false,"audioLevel":0})
    }
    fn set_debug(&mut self, enabled: bool) {
        self.debug = enabled
    }
    fn event(&mut self, event: &WindowEvent, size: (u32, u32)) -> bool {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_moved((position.x as f32, position.y as f32), size);
            }
            WindowEvent::MouseInput { button, state, .. } => {
                self.mouse_button(*button, *state == ElementState::Pressed);
            }
            WindowEvent::Focused(false) => self.end_mouse(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    match key {
                        KeyCode::Space => self.manual = self.start.elapsed().as_secs_f32() + 0.5,
                        KeyCode::KeyZ if !event.repeat => self.mask.undo(),
                        KeyCode::KeyC => self.mask.reset(0.),
                        KeyCode::KeyF => self.mask.reset(0.55),
                        KeyCode::KeyS if !event.repeat => {
                            crate::emit(json!({"type":"save_requested","session":self.session}))
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests;
