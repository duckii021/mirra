mod input;
mod light;
mod paint;
mod profile;
#[cfg(test)]
mod tests;
use super::*;
use input::Drag;
use profile::{Node, Profile, Spiral};
const STEP: f32 = 0.0075;
const TINSEL: usize = 59;
#[derive(Clone, Copy, Default)]
struct Item {
    style: usize,
    p: Point,
    scale: f32,
    angle: f32,
    alpha: f32,
    back: bool,
}

struct Lane {
    phase: f32,
    size: usize,
    taken: bool,
    item: Item,
}
impl Lane {
    fn new(i: usize) -> Self {
        let style = [13, 43, 61, 14, 44, 15, 45, 16, 46, 60, 17, 47][i];
        Self {
            size: (i + i / 6) % 4,
            phase: ((i % 6) as f32 + if i < 6 { 0.2 } else { 0.67 }) / 6.,
            taken: false,
            item: Item {
                style,
                ..Default::default()
            },
        }
    }
    fn advance(&mut self, s: &Scene, right: bool, dt: f32, time: f32) {
        self.phase += dt * if right { 0.099 } else { 0.09 };
        let o = &mut self.item;
        if self.phase >= 1. {
            self.phase -= 1.;
            self.taken = false;
            o.style = if o.style < TINSEL {
                (o.style + 5) % TINSEL
            } else {
                TINSEL + (o.style - TINSEL + 2) % 5
            };
            self.size = (self.size + 1) % 4;
        }
        let t = if right { 1. - self.phase } else { self.phase };
        let r = s.radius();
        let sway = (time * 2.2 + o.style as f32).sin() * 5.;
        o.angle = (time * 2.4 + o.style as f32).sin() * 0.24;
        o.scale = [0.72, 1., 1.24, 1.5][self.size];
        if s.w > s.h {
            let x = 1.5 * r + 16.;
            let y = (s.h * 0.16).min(48.);
            o.p = Point::new(
                if right { s.w - x } else { x } + sway,
                y + (s.h - y - (s.h * 0.2).min(60.)) * t,
            );
            o.alpha = (t.min(1. - t) * 15.).min(1.);
        } else {
            let y = if right {
                s.h - (s.h * 0.26).min(102.)
            } else {
                (s.h * 0.21).min(68.)
            };
            o.p = Point::new((s.w + 4. * r) * t - 2. * r, y + sway);
            o.alpha = 1.;
        }
    }
}

#[derive(Clone, Copy)]
enum Anchor {
    Branch(usize, f32),
    Body {
        level: f32,
        horizontal: f32,
        yaw: f32,
    },
}
#[derive(Clone, Copy)]
struct Hanging {
    item: Item,
    anchor: Anchor,
    pivot: Point,
    velocity: f32,
}

impl Hanging {
    fn wrap<'a>(
        &'a self,
        body: &'a Profile,
        scene: &Scene,
        yaw: f32,
    ) -> impl Iterator<Item = (Point, f32)> + 'a {
        let r = scene.radius() * self.item.scale;
        let s = scene.short();
        let (horizontal, initial) = match self.anchor {
            Anchor::Body {
                horizontal, yaw, ..
            } => (horizontal, yaw),
            _ => (0., 0.),
        };
        let azimuth = horizontal.clamp(-0.95, 0.95).asin() - initial;
        let drift = if self.item.style.is_multiple_of(2) {
            1.
        } else {
            -1.
        };
        let pitch = (s * 0.18).min((body.bottom - body.top) * 0.4);
        // Stable sample IDs prevent the foil from reshuffling as tracking jitters.
        let n = 96;
        (0..=n).map(move |i| {
            let t = i as f32 / n as f32 - 0.5;
            let a = azimuth + t * 7.54 * drift;
            let y = (self.pivot.y + pitch * t + s * 0.042 * (a.sin() - azimuth.sin()))
                .clamp(body.top, body.bottom);
            let (center, radius) = body.section(y);
            let (sin, cos) = (a + yaw).sin_cos();
            let p = Point::new(center + (radius + r * 0.7) * sin, y + cos * r * 0.27);
            (p, cos)
        })
    }
}

pub struct Tree {
    scene: Scene,
    last: Instant,
    time: f32,
    frames: [u64; 4],
    body: Option<Profile>,
    target: Option<Profile>,
    missing: f32,
    pose: Option<(f32, f32)>,
    neck: f32,
    yaw: f32,
    strands: [Vec<Node>; 5],
    bulbs: Vec<Node>,
    lanes: [Lane; 12],
    hanging: Vec<Hanging>,
    falling: Vec<(Item, f32)>,
    dark: bool,
    fade: f32,
    seconds: f32,
    controls: Controls,
    drag: Option<(Owner, Drag)>,
    locked: bool,
}

impl Tree {
    pub fn new(size: (u32, u32), flip: bool) -> Self {
        Self {
            scene: Scene::new(size, flip),
            last: Instant::now(),
            time: 0.,
            frames: [0; 4],
            body: None,
            target: None,
            missing: 0.,
            pose: None,
            neck: 0.3,
            yaw: 0.,
            strands: Default::default(),
            bulbs: vec![],
            lanes: std::array::from_fn(Lane::new),
            hanging: vec![],
            falling: vec![],
            dark: false,
            fade: 0.,
            seconds: 0.,
            controls: Controls::default(),
            drag: None,
            locked: false,
        }
    }
}
impl Effect for Tree {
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
        Some(self.dark)
    }
    fn event(&mut self, event: &WindowEvent, size: (u32, u32)) -> bool {
        self.handle_event(event, size)
    }
    fn diagnostics(&self) -> serde_json::Value {
        serde_json::json!({"person":self.body.is_some(),"bulbs":self.bulbs.len(),
            "ornaments":self.hanging.len(),"dark":self.dark,"locked":self.locked,"drag":self.drag.is_some(),
            "hands":self.controls.hands.0.iter().flatten().count(),"sprites":self.scene.split})
    }

    fn reset_tracking(&mut self) {
        self.finish(false);
        self.controls = Controls::default();
        self.body = None;
        self.target = None;
        self.pose = None;
    }

    fn tick(&mut self, pipeline: &Pipeline, aspect: f32) -> &Scene {
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f32();
        self.last = now;
        let dt = elapsed.min(0.075);
        self.time += dt;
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
                Kind::Mask => {
                    if let Some((w, h, data)) = &result.mask {
                        if let Some(profile) = Profile::detect(&mut self.scene, *w, *h, data) {
                            self.target = Some(profile);
                            self.missing = 0.;
                        }
                    }
                }
                Kind::Pose => {
                    self.pose = result.landmarks.first().filter(|p| p.len() >= 13).map(|p| {
                        (
                            (self.scene.map(p[7]).x + self.scene.map(p[8]).x) * 0.5,
                            (self.scene.map(p[11]).y + self.scene.map(p[12]).y) * 0.5,
                        )
                    })
                }
                Kind::Hands => hands = Some(result),
                Kind::Face => {}
            }
        }
        self.advance(dt);
        if !self.locked {
            if let Some(result) = hands {
                self.track(&result);
                if let Some((Owner::Hand(i), Drag::Arming { .. })) = self.drag {
                    if self.controls.hands.0[i].is_some_and(|h| h.opening) {
                        self.finish(false);
                    }
                }
            }
        }
        self.paint();
        &self.scene
    }
}
impl Tree {
    fn advance(&mut self, dt: f32) {
        let s = &self.scene;
        if !self.locked {
            for (i, lane) in self.lanes.iter_mut().enumerate() {
                lane.advance(s, i >= 6, dt, self.time)
            }
            self.falling.retain_mut(|(o, v)| {
                *v += (s.short() * 2.65).max(420.) * dt;
                o.p.y += *v * dt;
                o.angle += dt * 2.;
                o.p.y < s.h + s.radius() * 3.
            });
        }
        self.fade = (self.fade + dt * if self.dark { 3.8 } else { -4.8 }).clamp(0., 1.);
        if self.missing > 0.35 {
            self.target = None;
            self.body = None;
        }
        self.bulbs.clear();
        for points in &mut self.strands {
            points.clear();
        }
        let Some(target) = &self.target else { return };
        let body = self.body.get_or_insert_with(|| target.clone());
        body.smooth(target, dt);
        let short = s.short();
        let level = self
            .pose
            .map(|(_, y)| (y - body.top) / short)
            .filter(|y| (0.18..=1.5).contains(y))
            .unwrap_or_else(|| {
                (body.section(body.top + 0.11 * short).1 * 2.78 / short).clamp(0.31, 1.18)
            });
        self.neck += (level - self.neck) * (1. - (-dt * 8.).exp());
        let spiral = Spiral {
            body,
            short,
            neck: self.neck,
            yaw: self.yaw,
        };
        let end = ((body.bottom - body.top) / short
            + if body.bottom > s.h * 0.98 { 0.085 } else { 0. })
        .min(3.);
        for (i, strand) in self.strands.iter_mut().enumerate() {
            for j in 0..=(end / STEP).ceil() as usize {
                strand.push(spiral.node(i, (j as f32 * STEP).min(end)));
            }
            if i < 3 {
                continue;
            }
            let spacing = (short * 0.055).clamp(14., 29.) * if i == 3 { 1. } else { 1.24 };
            let mut next = spacing * if i == 3 { 0.46 } else { 0.64 };
            for pair in strand.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let len = a.p.dist(b.p).hypot(b.z - a.z);
                while next <= len && len > 0. {
                    let f = next / len;
                    self.bulbs.push(Node {
                        p: a.p.mix(b.p, f),
                        z: a.z + (b.z - a.z) * f,
                        t: a.t + (b.t - a.t) * f,
                    });
                    next += spacing;
                }
                next -= len;
            }
        }
        self.bulbs.sort_unstable_by(|a, b| a.t.total_cmp(&b.t));
        if self.dark {
            self.seconds += dt
        }
        for hanging in &mut self.hanging {
            let a = hanging.anchor;
            let node = match a {
                Anchor::Branch(i, t) => spiral.node(i, t.min(end)),
                Anchor::Body {
                    level, horizontal, ..
                } => {
                    let y = body.top + level * (body.bottom - body.top);
                    let (center, radius) = body.section(y);
                    Node {
                        p: Point::new(center + horizontal * radius, y),
                        z: 1.,
                        t: level,
                    }
                }
            };
            let length = s.radius() * 1.16 * hanging.item.scale;
            let dx = (hanging.pivot.x - node.p.x) / length;
            let o = &mut hanging.item;
            o.angle = (o.angle + dx * 0.45).clamp(-1.2, 1.2);
            hanging.velocity -= o.angle.sin() * dt * 52.;
            hanging.velocity *= (-dt * 4.).exp();
            o.angle += hanging.velocity * dt;
            hanging.pivot = node.p;
            o.p = Point::new(
                node.p.x + o.angle.sin() * length,
                node.p.y + o.angle.cos() * length,
            );
            o.back = node.z < 0.;
        }
    }
}
