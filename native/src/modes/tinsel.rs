//! Shared metallic strands. Geometry is seeded by the curve, never by the frame.
use super::*;
use std::f32::consts::TAU;

pub(super) fn noise(seed: usize) -> f32 {
    let x = (seed as u32).wrapping_mul(0x9e3779b9);
    (x ^ (x >> 16)).wrapping_mul(0x85ebca6b) as f32 / u32::MAX as f32
}

const COLORS: [[u32; 4]; 5] = [
    [0x58421a, 0xd4a32b, 0xffe99b, 0xfff8d8],
    [0x172968, 0x2549c9, 0xa4bdff, 0xe2edff],
    [0x62102a, 0xcc1737, 0xffadba, 0xffe7e8],
    [0x586577, 0xafbfc8, 0xffffff, 0xffffff],
    [0x113e2b, 0x138454, 0xa2ffd2, 0xe6ffef],
];

pub(super) struct Tinsel {
    pub variant: usize,
    pub width: f32,
    pub alpha: f32,
    pub masked: bool,
}

impl Tinsel {
    pub fn loose(s: &mut Scene, variant: usize, p: Point, r: f32, angle: f32, alpha: f32) {
        let (sin, cos) = angle.sin_cos();
        let points = (0..=16).map(|i| {
            let t = i as f32 / 16. - 0.5;
            let x = t * 1.78 * r;
            let y = (0.66 - 0.99 * (2. * t).abs().powf(1.51) + 0.16 * ((t + 0.5) * TAU).sin()) * r;
            (
                Point::new(p.x + x * cos - y * sin, p.y + y * cos + x * sin),
                0.42 + 0.5 * (t * TAU * 0.5).cos(),
            )
        });
        Self {
            variant,
            width: (r * 0.38).clamp(4., 17.),
            alpha,
            masked: false,
        }
        .draw(s, points, false)
    }

    pub fn draw(&self, s: &mut Scene, mut points: impl Iterator<Item = (Point, f32)>, rear: bool) {
        let Some(mut prev) = points.next() else {
            return;
        };
        let alpha = self.alpha * if rear { 0.72 } else { 1. };
        let colors = COLORS[self.variant].map(|c| {
            [
                (c >> 16) as f32 / 255.,
                ((c >> 8) & 255) as f32 / 255.,
                (c & 255) as f32 / 255.,
                alpha,
            ]
        });
        let w = self.width;
        for (i, (b, z)) in points.enumerate() {
            let (a, depth) = prev;
            prev = (b, z);
            let depth = (depth + z) * 0.5;
            let len = a.dist(b);
            if (depth < 0.) != rear || len < 0.3 {
                continue;
            }
            let (x, y) = ((b.x - a.x) / len, (b.y - a.y) / len);
            let middle = a.mix(b, 0.5);
            s.sprite(
                RECT,
                middle,
                (len + w * 0.28, w * 0.76),
                y.atan2(x),
                colors[0],
                self.masked,
            );
            let phase = s.time * 1.4 + depth * 1.65 + x * 0.85 + y * 0.52;
            let groups = (len / (w * 0.36)).ceil().min(5.) as usize;
            for j in 0..groups {
                let root = a.mix(b, (j as f32 + 0.5) / groups as f32);
                for k in 0..8 {
                    let seed = self.variant * 3149 + i * 211 + j * 37 + k * 3;
                    let size = noise(seed);
                    let normal = w * (0.45 + 1.04 * size) * if k % 2 == 0 { 1. } else { -1. };
                    let along = w * (0.94 * noise(seed + 1) - 0.43);
                    let dx = x * along - y * normal;
                    let dy = y * along + x * normal;
                    let p = Point::new(root.x + dx * 0.5, root.y + dy * 0.5);
                    let t = noise(seed + 2) * TAU + phase;
                    let flash = (t - 0.8).cos().max(0.).powi(10);
                    let shine = flash.max((t + 1.5).cos().max(0.).powi(5) * 0.56);
                    let color = if flash > 0.82 && size > 0.39 {
                        3
                    } else if shine > 0.48 {
                        2
                    } else if shine > 0.13 || size > 0.33 {
                        1
                    } else {
                        0
                    };
                    let thickness = (w * [0.17, 0.15, 0.12, 0.1][color]).max(0.85);
                    s.sprite(
                        RECT,
                        p,
                        (dx.hypot(dy), thickness),
                        dy.atan2(dx),
                        colors[color],
                        self.masked,
                    );
                    if flash > 0.94 && k % 4 == 1 && size > 0.56 {
                        let tip = Point::new(root.x + dx, root.y + dy);
                        let sparkle = [1., 1., 0.98, alpha * (flash - 0.94) / 0.06];
                        for angle in [0., TAU * 0.25] {
                            s.sprite(
                                RECT,
                                tip,
                                (w * 0.67, thickness),
                                angle,
                                sparkle,
                                self.masked,
                            );
                        }
                    }
                }
            }
        }
    }
}
