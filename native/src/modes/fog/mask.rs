use super::*;
use std::collections::VecDeque;
#[derive(Clone, Copy)]
struct Stroke {
    number: u64,
    p: Point,
}
pub struct Mask {
    w: usize,
    h: usize,
    plane: Vec<f32>,
    history: VecDeque<(u64, Vec<f32>)>,
    number: u64,
    paths: [Option<Stroke>; 2],
    wipes: [Option<(Point, f32)>; 2],
    paused: [bool; 2],
    mouse_draw: Option<Stroke>,
    mouse_wipe: Option<(Point, f32)>,
    mouse_paused: bool,
    seed: usize,
    dirty: bool,
}
impl Mask {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            plane: vec![0.; w * h],
            history: VecDeque::new(),
            number: 0,
            paths: [None; 2],
            wipes: [None; 2],
            paused: [false; 2],
            mouse_draw: None,
            mouse_wipe: None,
            mouse_paused: false,
            seed: 0,
            dirty: true,
        }
    }
    pub fn reset(&mut self, value: f32) {
        self.plane.fill(value);
        self.history.clear();
        self.paths = [None; 2];
        self.wipes = [None; 2];
        self.paused = [false; 2];
        self.mouse_draw = None;
        self.mouse_wipe = None;
        self.mouse_paused = false;
        self.dirty = true;
    }
    pub fn has_fog(&self) -> bool {
        self.plane.iter().any(|&v| v > 0.)
    }
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }
    pub fn undo(&mut self) {
        if let Some((n, plane)) = self.history.pop_back() {
            self.plane = plane;
            for i in 0..2 {
                if self.paths[i].is_some_and(|p| p.number == n) {
                    self.paused[i] = true;
                    self.paths[i] = None;
                }
            }
            if self.mouse_draw.is_some_and(|p| p.number == n) {
                self.mouse_paused = true;
                self.mouse_draw = None;
            }
            self.dirty = true;
        }
    }
    fn push_history(&mut self) -> u64 {
        self.number += 1;
        let limit = ((16 << 20) / (self.plane.len() * 4)).clamp(1, 8);
        if self.history.len() >= limit {
            self.history.pop_front();
        }
        self.history.push_back((self.number, self.plane.clone()));
        self.number
    }
    pub fn draw_mouse(&mut self, norm: Point, c: &Settings) {
        if self.mouse_paused || !self.has_fog() {
            return;
        }
        let p = Point::new(
            norm.x.clamp(0., 1.) * self.w as f32,
            norm.y.clamp(0., 1.) * self.h as f32,
        );
        let stroke = if let Some(path) = self.mouse_draw {
            path
        } else {
            Stroke {
                number: self.push_history(),
                p,
            }
        };
        let r = (c.num("brush_radius") * self.h as f32 / 720.)
            .round()
            .max(1.);
        self.line(stroke.p, p, r, stroke.number);
        self.mouse_draw = Some(Stroke { p, ..stroke });
    }
    pub fn end_mouse_draw(&mut self) {
        self.mouse_draw = None;
        self.mouse_paused = false;
    }
    pub fn wipe_mouse(&mut self, norm: Point, c: &Settings) {
        if !self.has_fog() {
            return;
        }
        let p = Point::new(
            norm.x.clamp(0., 1.) * self.w as f32,
            norm.y.clamp(0., 1.) * self.h as f32,
        );
        let r = (0.13 * self.h as f32 * c.num("wipe_size")).max(2.);
        if let Some((start, old)) = self.mouse_wipe {
            let dist = start.dist(p);
            if dist < 1.5 {
                return;
            }
            let step = (r * 0.125).max(2.).max(dist / 128.);
            let strength = 1. - (1. - c.num("wipe_strength")).powf(step / (r * 0.5));
            for j in 1..=((dist + old) / step) as usize {
                self.stamp(
                    start.mix(p, ((step * j as f32 - old) / dist).clamp(0., 1.)),
                    r,
                    strength,
                    true,
                );
            }
            self.mouse_wipe = Some((p, (dist + old) % step));
        } else {
            self.stamp(p, r, c.num("wipe_strength") * 0.5, true);
            self.mouse_wipe = Some((p, 0.));
        }
    }
    pub fn end_mouse_wipe(&mut self) {
        self.mouse_wipe = None;
    }
    pub fn upload(&mut self, l: &mut Layer) {
        l.changed = self.dirty;
        if self.dirty {
            for (dst, v) in l.pixels.iter_mut().zip(&self.plane) {
                *dst = (*v * 255.).round() as u8;
            }
            l.visible = l.pixels.iter().any(|v| *v > 0);
            self.dirty = false;
        }
    }
    fn stamp(&mut self, p: Point, r: f32, strength: f32, erase: bool) {
        let r = r.max(1.);
        for y in (p.y - r) as usize..((p.y + r + 1.) as usize).min(self.h) {
            for x in (p.x - r) as usize..((p.x + r + 1.) as usize).min(self.w) {
                let d = ((x as f32 - p.x).powi(2) + (y as f32 - p.y).powi(2)) / (r * r);
                if d > 1. {
                    continue;
                }
                let a = (-3.5 * d).exp() * strength;
                let i = y * self.w + x;
                let target = if erase { 0. } else { 1. };
                for plane in
                    std::iter::once(&mut self.plane).chain(self.history.iter_mut().map(|(_, v)| v))
                {
                    plane[i] += (target - plane[i]) * a;
                }
            }
        }
        self.dirty = true;
    }
    pub fn mist(&mut self) {
        let reach = self.w.min(self.h) as f32 * 0.43 * 1.3;
        for _ in 0..12 {
            let mut rand = || {
                self.seed += 1;
                tinsel::noise(self.seed)
            };
            let a = rand() * std::f32::consts::TAU;
            let d = rand().powf(1.3) * reach;
            let p = Point::new(
                self.w as f32 * 0.5 + a.cos() * d * 1.45,
                self.h as f32 * 0.55 + (a.sin() - 0.18) * d,
            );
            let radius = reach * (0.16 + 0.26 * rand());
            let strength = 0.36 * (0.45 + 0.55 * rand());
            self.stamp(p, radius, strength, false);
        }
    }
    fn line(&mut self, a: Point, b: Point, r: f32, n: u64) {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len2 = (dx * dx + dy * dy).max(0.001);
        for y in (a.y.min(b.y) - r) as usize..((a.y.max(b.y) + r + 1.) as usize).min(self.h) {
            for x in (a.x.min(b.x) - r) as usize..((a.x.max(b.x) + r + 1.) as usize).min(self.w) {
                let (u, v) = (x as f32 - a.x, y as f32 - a.y);
                let t = ((u * dx + v * dy) / len2).clamp(0., 1.);
                if (u - t * dx).powi(2) + (v - t * dy).powi(2) <= r * r {
                    let i = y * self.w + x;
                    self.plane[i] = 0.;
                    for (_, plane) in self.history.iter_mut().rev().take_while(|(id, _)| *id > n) {
                        plane[i] = 0.;
                    }
                }
            }
        }
        self.dirty = true;
    }
    pub fn apply(&mut self, samples: &[Sample; 2], dt: f32, c: &Settings) {
        if samples.iter().any(|s| s.action == Action::Fog) {
            let amount = dt.min(0.1) * 0.55;
            for plane in
                std::iter::once(&mut self.plane).chain(self.history.iter_mut().map(|(_, v)| v))
            {
                for x in plane {
                    *x = (*x + amount).min(1.);
                }
            }
            self.dirty = true;
        }
        for (i, s) in samples.iter().enumerate() {
            let p = Point::new(s.p.x * self.w as f32, s.p.y * self.h as f32);
            if s.action == Action::Gap {
                continue;
            }
            if !s.continuous || s.action != Action::Draw {
                self.paths[i] = None;
                self.paused[i] = false;
            }
            if !s.continuous || s.action != Action::Wipe {
                self.wipes[i] = None;
            }
            if s.action == Action::Draw && !self.paused[i] {
                let stroke = if let Some(path) = self.paths[i] {
                    path
                } else {
                    Stroke {
                        number: self.push_history(),
                        p,
                    }
                };
                self.line(
                    stroke.p,
                    p,
                    (c.num("brush_radius") * self.h as f32 / 720.)
                        .round()
                        .max(1.),
                    stroke.number,
                );
                self.paths[i] = Some(Stroke { p, ..stroke });
            } else if s.action == Action::Wipe {
                let r = (s.span * self.h as f32 * c.num("wipe_size")).max(2.);
                let mut carry = 0.;
                if let Some((start, old)) = self.wipes[i] {
                    let dist = start.dist(p);
                    if dist < (s.span * self.h as f32 * 0.06).max(2.) {
                        continue;
                    }
                    if dist < self.w as f32 * 0.3 {
                        let step = (r * 0.125).max(2.);
                        let strength = 1. - (1. - c.num("wipe_strength")).powf(step / (r * 0.5));
                        for j in 1..=(((dist + old) / step) as usize).min(40) {
                            self.stamp(
                                start.mix(p, ((step * j as f32 - old) / dist).clamp(0., 1.)),
                                r,
                                strength,
                                true,
                            );
                        }
                        carry = (dist + old) % step;
                    }
                }
                self.wipes[i] = Some((p, carry));
            }
        }
    }
}
