mod items;
mod paint;
mod shape;
#[cfg(test)]
mod tests;

use super::*;
use items::{Decoration, Drag, Gear, View};
use shape::{Body, Face};
use std::f32::consts::TAU;

fn shift(p: Point, angle: f32, x: f32, y: f32) -> Point {
    let (s, c) = angle.sin_cos();
    Point::new(p.x + x * c - y * s, p.y + x * s + y * c)
}
fn ease(t: f32) -> f32 {
    let f = t.clamp(0., 1.);
    f * f * (3. - 2. * f)
}

struct Fall {
    view: View,
    delay: f32,
    dx: f32,
    vy: f32,
    spin: f32,
    rest: bool,
}
impl Fall {
    fn new(view: View, delay: f32, dir: f32) -> Self {
        Self {
            view,
            delay,
            dx: dir * 41.,
            vy: 28.,
            spin: dir * 1.98,
            rest: false,
        }
    }
    fn step(&mut self, dt: f32, s: &Scene, melt: bool) {
        self.delay -= dt;
        if self.delay > 0. || self.rest {
            return;
        }
        self.vy += dt * (s.h * 1.45).max(850.);
        self.view.p.x += self.dx * dt;
        self.view.p.y += self.vy * dt;
        self.view.angle += self.spin * dt;
        let floor = s.h - self.view.r * 0.45;
        if melt && self.view.p.y > floor {
            self.view.p.y = floor;
            if self.vy > 140. {
                self.vy *= -0.31;
                self.spin *= 0.6;
            } else {
                self.rest = true;
            }
        }
    }
}

pub(super) struct Snowman {
    scene: Scene,
    controls: Controls,
    last: Instant,
    frames: [u64; 4],
    body: Option<Body>,
    face: Option<Face>,
    shoulders: Option<(Point, f32)>,
    missing: f32,
    held: Option<Drag>,
    items: Vec<Decoration>,
    belt: Vec<(usize, View)>,
    next_id: u32,
    uses: [i32; 27],
    time: f32,
    melt: Option<f32>,
    reveal: f32,
    falling: Vec<Fall>,
    locked: bool,
}

impl Snowman {
    pub fn new(size: (u32, u32), flip: bool) -> Self {
        Self {
            scene: Scene::new(size, flip),
            controls: Controls::default(),
            last: Instant::now(),
            frames: [0; 4],
            body: None,
            face: None,
            shoulders: None,
            missing: 0.,
            held: None,
            items: vec![],
            belt: Vec::with_capacity(27),
            next_id: 0,
            uses: [0; 27],
            time: 0.,
            melt: None,
            reveal: 1.,
            falling: vec![],
            locked: false,
        }
    }
    fn radius(&self) -> f32 {
        (self.scene.short() * 0.052).clamp(18., 44.)
    }
    fn inset(&self, side: usize) -> f32 {
        let s = &self.scene;
        if s.h >= s.w {
            (if side == 0 { 72f32 } else { 105. }).min(s.h * 0.2)
        } else {
            (self.radius() + 17.).min(s.w * 0.2)
        }
    }
    fn sun(&self) -> (Point, f32) {
        let s = &self.scene;
        let r = (s.short() * 0.048).clamp(20., 37.);
        let gap = self.radius() * 1.42 + r * 1.55 + 12.;
        let p = if s.h >= s.w {
            Point::new(s.w - r * 1.55 - 18., self.inset(0) + gap)
        } else {
            Point::new(s.w - self.inset(1) - gap, r * 1.55 + 25.)
        };
        (p, r)
    }
    fn start_melt(&mut self) {
        let Some(body) = &self.body else { return };
        if self.melt.is_some() {
            return;
        }
        self.held = None;
        self.melt = Some(0.);
        self.falling.clear();
        let mut views = self
            .items
            .iter()
            .filter(|d| d.gear != Gear::Snow)
            .filter_map(|d| d.view(body, &self.items))
            .collect::<Vec<_>>();
        views.sort_by(|a, b| a.p.y.total_cmp(&b.p.y));
        let last = views.len().saturating_sub(1).max(1) as f32;
        for (i, v) in views.into_iter().enumerate() {
            self.falling.push(Fall::new(
                v,
                0.95 + i as f32 * 2.65 / last,
                if i % 2 == 0 { -1. } else { 1. },
            ));
        }
        self.items.retain(|d| d.gear == Gear::Snow);
    }
    fn advance(&mut self, dt: f32) {
        self.time += dt;
        if let Some(t) = &mut self.melt {
            *t += dt;
            if *t >= 7.4 {
                self.items.clear();
                self.falling.clear();
                self.melt = None;
                self.reveal = 0.;
            }
        } else {
            self.reveal = (self.reveal + dt / 0.55).min(1.)
        }
        if self.missing > 0.35 {
            self.face = None;
            self.shoulders = None;
            if self.melt.is_none() {
                self.body = None;
            }
        }
        if let Some(face) = self.face {
            self.body
                .get_or_insert_with(|| Body::new(face))
                .follow(&face, self.shoulders, dt);
        }
        if !self.locked {
            self.falling.retain_mut(|fall| {
                fall.step(dt, &self.scene, self.melt.is_some());
                self.melt.is_some() || fall.view.p.y < self.scene.h + fall.view.r * 2.
            });
            self.lanes();
        }
    }
}

impl Effect for Snowman {
    fn command(&mut self, line: &str) {
        match line.trim() {
            "lock" => self.toggle_lock(),
            "shortcut" => self.shortcut(),
            _ => {}
        }
    }
    fn locked(&self) -> bool {
        self.locked
    }
    fn shortcut_active(&self) -> Option<bool> {
        Some(self.melt.is_some())
    }
    fn diagnostics(&self) -> serde_json::Value {
        serde_json::json!({"person":self.body.is_some(),"melting":self.melt.is_some(),
            "locked":self.locked,"ornaments":self.items.len(),"drag":self.held.is_some(),
            "hands":self.controls.hands.0.iter().flatten().count(),"sprites":self.scene.split})
    }
    fn event(&mut self, event: &WindowEvent, size: (u32, u32)) -> bool {
        self.handle_event(event, size)
    }
    fn reset_tracking(&mut self) {
        self.held = None;
        self.controls = Controls::default();
        self.face = None;
        self.shoulders = None;
        self.body = None;
    }
    fn tick(&mut self, pipeline: &Pipeline, aspect: f32) -> &Scene {
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f32();
        self.last = now;
        self.scene.aspect = aspect;
        self.scene.changed = false;
        self.missing += elapsed;
        self.expire_hands(elapsed);
        let mut hands = None;
        for (kind, id, result) in pipeline.detections() {
            let prev = &mut self.frames[kind as usize];
            if id == *prev {
                continue;
            }
            *prev = id;
            match kind {
                Kind::Face => {
                    if let Some(f) = result
                        .landmarks
                        .first()
                        .and_then(|p| Face::read(&self.scene, p))
                    {
                        self.face = Some(f);
                        self.missing = 0.;
                    }
                }
                Kind::Pose => {
                    self.shoulders =
                        result
                            .landmarks
                            .first()
                            .filter(|p| p.len() >= 13)
                            .and_then(|p| {
                                let a = self.scene.map(p[11]);
                                let b = self.scene.map(p[12]);
                                let span = a.dist(b);
                                (span >= 16.
                                    && span <= self.scene.w
                                    && a.y >= 0.
                                    && b.y >= 0.
                                    && a.y < self.scene.h
                                    && b.y < self.scene.h)
                                    .then(|| (a.mix(b, 0.5), span))
                            });
                }
                Kind::Hands => hands = Some(result),
                Kind::Mask => {}
            }
        }
        self.advance(elapsed.min(0.075));
        if let Some(hands) = hands.filter(|_| !self.locked && self.melt.is_none()) {
            self.track(&hands)
        }
        self.paint();
        &self.scene
    }
}
