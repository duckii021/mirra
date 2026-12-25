mod assets;
mod baseline;
mod recognize;
use super::*;
use crate::tracking::Detection;
pub(crate) use baseline::Baseline;
use baseline::Collector;
pub(crate) use recognize::tongue;
use recognize::*;
use serde_json::json;
use std::{path::PathBuf, sync::Arc, time::Duration};
use winit::{
    event::ElementState,
    keyboard::{KeyCode, PhysicalKey},
};

fn motion_energy(energy: f32, prev: &[Point], palms: &[Point], fw: f32, elapsed: f32) -> f32 {
    let fw = fw.max(1.);
    let elapsed = elapsed.max(1.);
    let speed = palms
        .iter()
        .map(|palm| {
            prev.iter()
                .map(|p| palm.dist(*p))
                .fold(f32::INFINITY, f32::min)
        })
        .filter(|v| *v < fw * elapsed)
        .fold(0., f32::max)
        / fw;
    // Motion thresholds are expressed in face widths per reference frame, while
    // the tracker typically skips one or more capture frames.
    let decay = 0.8f32.powf(elapsed);
    decay * energy + (1. - decay) * speed / elapsed
}

pub(super) struct Reaction {
    scene: Scene,
    player: assets::Player,
    base: Baseline,
    path: PathBuf,
    calibration: Option<Collector>,
    once: bool,
    finished: bool,
    debug: bool,
    frames: [u64; 4],
    data: [Arc<Detection>; 4],
    last: [Option<Instant>; 4],
    center: Point,
    height: f32,
    face_w: f32,
    prev: Vec<Point>,
    energy: f32,
    timeout_palms: Option<[Point; 2]>,
    forced: Option<(usize, Instant)>,
    raw: Option<usize>,
    since: Instant,
    shown: Option<usize>,
    hold: Instant,
}
impl Reaction {
    pub fn new(c: &crate::Config) -> Self {
        let s = Scene::new(c.size, c.flip);
        let path = c.root.join("calibration_reaction.json");
        Self {
            center: Point::new(s.w * 0.5, s.h * 0.5),
            height: s.h * 0.45,
            face_w: 200.,
            scene: s,
            player: assets::Player::new(&c.root.join("assets/reaction")),
            base: Baseline::read(&path),
            path,
            calibration: c.calibrate.then(Collector::new),
            once: c.calibrate,
            finished: false,
            debug: false,
            frames: [0; 4],
            data: Default::default(),
            last: [None; 4],
            prev: vec![],
            energy: 0.,
            timeout_palms: None,
            forced: None,
            raw: None,
            since: Instant::now(),
            shown: None,
            hold: Instant::now(),
        }
    }
    fn force(&mut self, i: usize) {
        self.forced = Some((i, Instant::now() + Duration::from_secs(2)))
    }
    fn show(&mut self, pose: Option<usize>) {
        if self.shown != pose {
            self.player.switch(pose);
            self.shown = pose
        }
    }
    fn arm(&mut self, raw: Option<usize>, now: Instant) {
        if raw != self.raw {
            self.since = now;
            self.raw = raw;
        }
        let fired = self
            .forced
            .filter(|(_, until)| now < *until)
            .map(|(p, _)| p)
            .or_else(|| {
                raw.filter(|i| {
                    self.shown == Some(*i)
                        || now.duration_since(self.since).as_secs_f32()
                            >= (ARM[*i] - 1) as f32 / 30.
                })
            });
        if fired.is_some() {
            self.show(fired);
            self.hold = now + Duration::from_millis(650)
        } else if now >= self.hold {
            self.show(None)
        }
    }
}
impl Effect for Reaction {
    fn tick(&mut self, pipeline: &Pipeline, aspect: f32) -> &Scene {
        let now = Instant::now();
        self.scene.aspect = aspect;
        let mut fresh = [false; 4];
        let prev_hand_frame = self.frames[Kind::Hands as usize];
        for (kind, id, d) in pipeline.detections() {
            let i = kind as usize;
            if self.frames[i] != id {
                self.frames[i] = id;
                self.data[i] = d;
                self.last[i] = Some(now);
                fresh[i] = true;
            } else if self.last[i].is_some_and(|t| t.elapsed().as_millis() > 600) {
                self.data[i] = Arc::default();
                self.last[i] = None;
            }
        }
        let fi = Kind::Face as usize;
        let hi = Kind::Hands as usize;
        let d = &self.data[fi];
        let face = Face::read(&self.scene, d);
        let hands = self.data[hi]
            .landmarks
            .iter()
            .filter_map(|p| Hand::read(&self.scene, p))
            .collect::<Vec<_>>();
        if let Some(f) = &face {
            if f.center.x.is_finite() && f.center.y.is_finite() && f.h.is_finite() && f.h > 0. {
                self.center = self.center.mix(f.center, 0.3);
                self.height +=
                    ((f.h * 2.).clamp(16., self.scene.h.max(16.) * 1.5) - self.height) * 0.3;
            }
            if f.w.is_finite() && f.w > 1. {
                self.face_w += (f.w - self.face_w) * 0.3;
            }
            if fresh[fi] {
                if let Some(cal) = &mut self.calibration {
                    cal.add(f, d)
                }
            }
        }
        if fresh[hi] {
            let fw = face.as_ref().map_or(self.face_w, |f| f.w);
            let elapsed = self.frames[hi].saturating_sub(prev_hand_frame).max(1) as f32;
            let palms: Vec<Point> = hands.iter().map(|h| h.palm).collect();
            self.energy = motion_energy(self.energy, &self.prev, &palms, fw, elapsed);
            self.prev = palms;
        }
        let ready = self.last[fi].is_some()
            && self.last[hi].is_some()
            && self.last[Kind::Pose as usize].is_some();
        let raw = if ready {
            decide(
                face.as_ref(),
                &hands,
                &self.data[Kind::Pose as usize],
                d,
                &self.base,
                self.energy,
                Context {
                    face_w: self.face_w,
                    shown: self.shown,
                    timeout_palms: self.timeout_palms,
                },
            )
        } else {
            None
        };
        if let Some(cal) = &self.calibration {
            if cal.start.elapsed().as_secs() >= 7 {
                match self.calibration.take().unwrap().finish(&self.path) {
                    Ok(b) => self.base = b,
                    Err(e) => crate::emit(json!({"type":"error","message":e.to_string()})),
                }
                self.finished = self.once;
                if !self.once {
                    crate::emit(json!({"type":"calibration_finished"}));
                }
                self.reset_tracking();
            }
            self.show(None);
        } else {
            self.arm(raw, now);
            if raw == Some(0) && hands.len() >= 2 {
                self.timeout_palms = Some([hands[0].palm, hands[1].palm]);
            } else if self.shown != Some(0) && raw != Some(0) {
                self.timeout_palms = None;
            }
        }
        let s = &mut self.scene;
        s.sprites.clear();
        self.player.render(s, self.center, self.height);
        s.split = s.sprites.len() as u32;
        if let Some(cal) = &self.calibration {
            let width = s.w * (cal.start.elapsed().as_secs_f32() / 7.).min(1.);
            s.sprite(
                RECT,
                Point::new(width * 0.5, 6.),
                (width, 12.),
                0.,
                [0.1, 0.93, 0.4, 1.],
                false,
            );
        }
        if self.debug || self.calibration.is_some() {
            if let Some(f) = face {
                let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, y)| {
                    Point::new(f.center.x + x * f.w * 0.5, f.center.y + y * f.h * 0.5)
                });
                for i in 0..4 {
                    s.line(corners[i], corners[(i + 1) % 4], 2., [0., 1., 0.3], false)
                }
            }
            for h in hands {
                s.circle(DOT, h.palm, 13., GOLD, 1., false)
            }
        }
        s
    }
    fn reset_tracking(&mut self) {
        self.last = [None; 4];
        self.data = Default::default();
        self.energy = 0.;
        self.prev.clear();
        self.timeout_palms = None;
        self.raw = None;
        self.forced = None;
        self.show(None)
    }
    fn command(&mut self, line: &str) {
        if line == "recalibrate" {
            self.calibration = Some(Collector::new())
        }
        if let Some(i) = POSES
            .iter()
            .position(|p| Some(*p) == line.strip_prefix("test:"))
        {
            self.force(i)
        }
    }
    fn event(&mut self, event: &WindowEvent, _: (u32, u32)) -> bool {
        use KeyCode::*;
        if let WindowEvent::KeyboardInput { event, .. } = event {
            if event.state == ElementState::Pressed && !event.repeat {
                if event.physical_key == PhysicalKey::Code(KeyC) {
                    self.command("recalibrate")
                }
                if let Some(i) = [
                    Digit1,
                    Digit2,
                    Digit3,
                    Digit4,
                    Digit5,
                    Digit6,
                    Digit7,
                    Digit8,
                    Digit9,
                    Digit0,
                    Minus,
                    Equal,
                    BracketLeft,
                    BracketRight,
                ]
                .iter()
                .position(|k| event.physical_key == PhysicalKey::Code(*k))
                {
                    self.force(i)
                }
            }
        }
        false
    }
    fn done(&self) -> bool {
        self.finished
    }
    fn set_debug(&mut self, enabled: bool) {
        self.debug = enabled
    }
    fn title(&self) -> Option<String> {
        self.calibration.as_ref().map(|c| {
            format!(
                "Giữ mặt tự nhiên · {:0.1} s · {} mẫu",
                7. - c.start.elapsed().as_secs_f32(),
                c.n
            )
        })
    }
    fn diagnostics(&self) -> serde_json::Value {
        json!({"shown":self.shown.map(|i|POSES[i]),"raw":self.raw.map(|i|POSES[i]),"channels":self.data[Kind::Face as usize].scores.len(),"calibrated":self.base.0["version"]==1,"energy":self.energy})
    }
}

#[cfg(test)]
mod tests;
