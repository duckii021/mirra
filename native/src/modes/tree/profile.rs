//! Reconstruct the largest person silhouette and project the five original spirals.
use super::{Point, Scene, MASK_H as H, MASK_W as W};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default)]
struct Slice {
    center: f32,
    radius: f32,
}

#[derive(Clone)]
pub struct Profile {
    pub top: f32,
    pub bottom: f32,
    slices: [Slice; 49],
}

impl Profile {
    pub fn detect(scene: &mut Scene, width: usize, height: usize, data: &[f32]) -> Option<Self> {
        let mut pending = vec![false; W * H];
        for (i, value) in pending.iter_mut().enumerate() {
            let x = (i % W) * width / W;
            let x = if scene.flip { width - 1 - x } else { x };
            *value = data[(i / W * height / H) * width + x] >= 0.54;
        }
        let mut largest = Vec::new();
        let mut region = Vec::new();
        for i in 0..pending.len() {
            if !pending[i] {
                continue;
            }
            pending[i] = false;
            region.clear();
            region.push(i);
            let mut index = 0;
            while index < region.len() {
                let j = region[index];
                index += 1;
                let mut add = |k| {
                    if pending[k] {
                        pending[k] = false;
                        region.push(k)
                    }
                };
                if j % W > 0 {
                    add(j - 1)
                }
                if j % W < W - 1 {
                    add(j + 1)
                }
                if j >= W {
                    add(j - W)
                }
                if j + W < W * H {
                    add(j + W)
                }
            }
            if region.len() > largest.len() {
                std::mem::swap(&mut region, &mut largest)
            }
        }
        if largest.len() < W * H * 9 / 1000 {
            return None;
        }
        let mut rows = [(W, 0, 0); H];
        for &i in &largest {
            let row = &mut rows[i / W];
            row.0 = row.0.min(i % W);
            row.1 = row.1.max(i % W + 1);
            row.2 += 1;
        }
        let valid = |r: &(usize, usize, usize)| r.2 >= W * 18 / 1000;
        let top = rows.iter().position(valid)?;
        let bot = rows.iter().rposition(valid)?;
        if bot - top < H * 15 / 100 {
            return None;
        }
        scene.mask.fill(0);
        for i in largest {
            scene.mask[i] = 255;
        }
        scene.changed = true;
        let (left, offset, w, h) = scene.viewport();
        let slices = std::array::from_fn(|i| {
            let y = top + (bot - top) * i / 48;
            let mut slice = Slice::default();
            let mut sum = 0.;
            for (j, &(a, b, count)) in rows.iter().enumerate() {
                if !valid(&(a, b, count)) {
                    continue;
                }
                let weight = (4. - j.abs_diff(y) as f32).max(0.);
                sum += weight;
                slice.center += weight * (a + b) as f32;
                slice.radius += weight * (b - a) as f32;
            }
            if sum == 0. {
                return Slice {
                    center: scene.w * 0.5,
                    radius: 0.,
                };
            }
            let factor = w / (2. * W as f32 * sum);
            Slice {
                center: left + slice.center * factor,
                radius: slice.radius * factor,
            }
        });
        Some(Self {
            top: offset + h * top as f32 / H as f32,
            bottom: offset + h * (bot + 1) as f32 / H as f32,
            slices,
        })
    }

    pub fn smooth(&mut self, target: &Self, dt: f32) {
        let mix = 1. - (-dt * 16.).exp();
        self.top += (target.top - self.top) * mix;
        self.bottom += (target.bottom - self.bottom) * mix;
        for (a, b) in self.slices.iter_mut().zip(target.slices) {
            a.center += (b.center - a.center) * mix;
            a.radius += (b.radius - a.radius) * mix;
        }
    }

    pub fn section(&self, y: f32) -> (f32, f32) {
        let t = ((y - self.top) / (self.bottom - self.top) * 48.).clamp(0., 48.);
        let i = (t as usize).min(47);
        let (a, b) = (self.slices[i], self.slices[i + 1]);
        let f = t - i as f32;
        (
            a.center + (b.center - a.center) * f,
            a.radius + (b.radius - a.radius) * f,
        )
    }
}

#[derive(Clone, Copy, Default)]
pub struct Node {
    pub p: Point,
    pub z: f32,
    pub t: f32,
}

pub struct Spiral<'a> {
    pub body: &'a Profile,
    pub short: f32,
    pub neck: f32,
    pub yaw: f32,
}

impl Spiral<'_> {
    pub fn node(&self, index: usize, t: f32) -> Node {
        let s = self.short;
        let y = self.body.top + t * s;
        let l = t / 0.32;
        let c = (t - self.neck).max(0.);
        let f = 1.48 * (c - 0.1 * (1. - (-c / 0.1).exp())) / 0.32;
        let mut u = (1.29 * l - 0.59 * (1. - (-l).exp()) + f) * TAU - 0.7;
        let (mut drop, mut offset) = (0., 0.);
        if index == 1 || index == 2 {
            let (head, phase, pitch, tilt, bearing, rate, outset) = if index == 1 {
                (-0.16, -1.5, 3.8, 0.065, 0.3, 7.6, 0.012)
            } else {
                (-0.55, 1.86, -4.15, -0.082, 0.77, 9.1, 0.018)
            };
            let g = ((t - 0.15) / 0.44).clamp(0., 1.);
            let p = head + (phase - head) * g * g * (3. - 2. * g);
            let m = t * rate + p;
            u += p + pitch * t + 0.53 * m.sin();
            let z = (u + bearing + 0.46 * (m * 0.89).cos()).sin()
                * tilt
                * (1. + 0.38 * (m * 0.79).sin());
            drop = s * (0.52 + 0.48 * (t / 0.21).min(1.)) * (z + 0.013 * m.sin());
            offset = s * outset * (1. + 0.46 * m.cos());
        }
        let (x, r) = self.body.section(y + drop);
        let mut radius = r + (s * 0.034).clamp(8., 23.) + offset;
        if index >= 3 {
            let (phase, pitch, tilt, loop_phase, outset) = if index == 3 {
                (0.29, 0., 0., 0., 0.011)
            } else {
                (1.04, -2.9, 0.026, 1.55, 0.023)
            };
            let g = t * 18.1 + 0.45 + loop_phase;
            u += phase + pitch * t + (t * 8.4 + 0.8 + loop_phase).sin() * 0.38 + g.sin() * 0.16;
            radius += s * (outset + (t * 11.3 + loop_phase).sin() * 0.018);
            drop = s
                * (0.012
                    + 0.042 * g.sin().powi(2)
                    + 0.014 * (t * 29.7 + loop_phase).sin()
                    + tilt * (u + 0.65).sin());
        }
        let (sin, cos) = (u + self.yaw).sin_cos();
        Node {
            p: Point::new(
                x + sin * radius,
                y + drop + cos * (radius * 0.2).min(s * 0.035),
            ),
            z: cos * radius * 0.75,
            t,
        }
    }
}
