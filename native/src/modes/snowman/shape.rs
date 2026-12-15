//! The original three snow ellipses use face height as a scale and shoulders as a spring.
use super::*;

const OUTLINE: [usize; 36] = [
    10, 338, 297, 332, 284, 251, 389, 356, 454, 323, 361, 288, 397, 365, 379, 378, 400, 377, 152,
    148, 176, 149, 150, 136, 172, 58, 132, 93, 234, 127, 162, 21, 54, 103, 67, 109,
];

#[derive(Clone, Copy, Default)]
pub(super) struct Ball {
    pub p: Point,
    pub rx: f32,
    pub ry: f32,
    pub angle: f32,
}
impl Ball {
    pub fn local(self, p: Point) -> Point {
        let (s, c) = self.angle.sin_cos();
        let (x, y) = (p.x - self.p.x, p.y - self.p.y);
        Point::new((c * x + s * y) / self.rx, (c * y - s * x) / self.ry)
    }
    pub fn at(self, x: f32, y: f32) -> Point {
        shift(self.p, self.angle, x * self.rx, y * self.ry)
    }
    pub fn melt(mut self, index: usize, time: f32, h: f32) -> Self {
        let i = index as f32;
        let progress = ease((time - 0.32 - (2. - i) * 0.22) / (4.05 - i * 0.34));
        let scale = 1. - progress * 0.975;
        let y = (self.p.y + self.ry * 0.88).min(h);
        self.p.y += (y - self.p.y) * progress * if index == 2 { 1.14 } else { 0.94 };
        self.rx *= (1. + progress * 0.19) * scale.sqrt();
        self.ry *= scale;
        self.p.y += (h - self.ry * 0.72 - self.p.y) * ease((progress - 0.67) / 0.33);
        self.angle *= 1. - progress;
        self
    }
}

#[derive(Clone, Copy)]
pub(super) struct Face {
    pub p: Point,
    pub height: f32,
    pub angle: f32,
    pub nose: Point,
    pub mouth: Point,
    pub yaw: f32,
    pub pitch: f32,
    outline: [Point; 36],
}
impl Face {
    pub fn read(scene: &Scene, points: &[[f32; 3]]) -> Option<Self> {
        if points.len() <= 454 || points.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        let outline = OUTLINE.map(|i| scene.map(points[i]));
        let (top, chin) = (outline[0], outline[18]);
        let height = top.dist(chin);
        if height < 12. || height > scene.short() * 2. {
            return None;
        }
        let angle = (top.x - chin.x).atan2(chin.y - top.y);
        let p = top.mix(chin, 0.5);
        let nose = scene.map(points[1]);
        let (s, c) = angle.sin_cos();
        let tilt = (points[10][2] - points[152][2]) * scene.viewport().2;
        let yaw = (((nose.x - p.x) * c + (nose.y - p.y) * s) / height * 2.2).clamp(-0.99, 0.99);
        let pitch = (-tilt.atan2(height)).clamp(-0.72, 0.72);
        let mouth = scene.map(points[if scene.flip { 291 } else { 61 }]);
        Some(Self {
            p,
            height: height.hypot(tilt).min(height * 1.34),
            angle,
            nose,
            mouth,
            yaw,
            pitch,
            outline,
        })
    }
    pub fn chin_y(&self) -> f32 {
        self.outline
            .iter()
            .map(|p| p.y)
            .fold(f32::NEG_INFINITY, f32::max)
    }
    fn follow(&mut self, target: &Self, dt: f32) {
        let f = 1. - (-dt * 42.).exp();
        self.p = self.p.mix(target.p, f);
        self.nose = self.nose.mix(target.nose, f);
        self.mouth = self.mouth.mix(target.mouth, f);
        self.height += (target.height - self.height) * f;
        self.angle += (target.angle - self.angle) * f;
        self.yaw += (target.yaw - self.yaw) * f;
        self.pitch += (target.pitch - self.pitch) * f;
        for (p, q) in self.outline.iter_mut().zip(target.outline) {
            *p = p.mix(q, f);
        }
    }
    // Cut a feathered hole in the snow over the live face. The same mask coordinates
    // are used by the preview and Unity, even with non-square camera pixels.
    pub fn cutout(self, scene: &mut Scene, alpha: f32) {
        let w = self.height * 1.36;
        let h = w;
        let left = self.p.x - w * 0.5;
        let top = self.p.y - h * 0.5;
        scene.mask_window = Some((self.p, w));
        let poly = self.outline.map(|p| {
            Point::new(
                (p.x - left) * MASK_W as f32 / w,
                (p.y - top) * MASK_H as f32 / h,
            )
        });
        scene.mask.fill(0);
        for (y, row) in scene
            .mask
            .as_chunks_mut::<MASK_W>()
            .0
            .iter_mut()
            .enumerate()
        {
            let y = y as f32 + 0.5;
            let mut min = MASK_W as f32;
            let mut max = 0f32;
            let mut prev = poly[35];
            for &p in &poly {
                if (p.y > y) != (prev.y > y) {
                    let x = p.x + (prev.x - p.x) * (y - p.y) / (prev.y - p.y);
                    min = min.min(x);
                    max = max.max(x);
                }
                prev = p;
            }
            if max <= min {
                continue;
            }
            for (x, pixel) in row
                .iter_mut()
                .enumerate()
                .take((max.ceil() as usize).min(MASK_W))
                .skip(min as usize)
            {
                let x = x as f32 + 0.5;
                *pixel = (255. * alpha * ((x - min).min(max - x) / 4.).clamp(0., 1.)) as u8;
            }
        }
        scene.changed = true;
    }
}

#[derive(Clone, Copy)]
pub(super) struct Body {
    pub face: Face,
    pub balls: [Ball; 3],
    pub unit: f32,
    scale: f32,
    origin: Point,
    soft: Point,
    velocity: Point,
}
impl Body {
    pub fn new(face: Face) -> Self {
        Self {
            face,
            balls: [Ball::default(); 3],
            unit: face.height,
            scale: 0.,
            origin: face.p,
            soft: face.p,
            velocity: Point::default(),
        }
    }
    pub fn follow(&mut self, face: &Face, shoulders: Option<(Point, f32)>, dt: f32) {
        self.face.follow(face, dt);
        let f = self.face;
        let (target, u) = if let Some((p, span)) = shoulders {
            if self.scale == 0. {
                self.scale = (self.unit / span).clamp(0.32, 0.6);
            }
            let u = span * self.scale;
            (Point::new(p.x, p.y - u * 0.94), u)
        } else {
            (f.p, f.height)
        };
        let mix = 1. - (-dt * 16.).exp();
        self.origin = self.origin.mix(target, mix);
        self.unit += (u - self.unit) * mix;
        let u = self.unit;
        let dt = dt.min(1. / 30.);
        self.velocity.x += ((self.origin.x - self.soft.x) * 122. - 14. * self.velocity.x) * dt;
        self.velocity.y += ((self.origin.y - self.soft.y) * 122. - 14. * self.velocity.y) * dt;
        self.soft.x += self.velocity.x * dt;
        self.soft.y += self.velocity.y * dt;
        let angle = ((self.origin.x - self.soft.x) / u * 0.24).clamp(-0.23, 0.23);
        let bounce = ((self.soft.y - self.origin.y) / u * 0.3).clamp(-0.2, 0.2);
        let stretch = 1. + bounce * 0.17;
        let torso = |offset, rx, ry| Ball {
            p: shift(self.origin, angle, 0., u * offset),
            rx: u * rx / stretch,
            ry: u * ry * stretch,
            angle,
        };
        let head = Ball {
            p: shift(
                f.p,
                f.angle,
                -f.height * 0.42 * f.yaw.sin(),
                -f.height * (0.2 + 0.42 * f.pitch.sin()),
            ),
            rx: f.height * (0.99 - 0.085 * f.yaw.sin().powi(2)),
            ry: f.height * (1.08 - 0.15 * f.pitch.sin().powi(2)),
            angle: f.angle,
        };
        self.balls = [
            torso(5.1 + bounce * 2., 2.42, 3.12),
            torso(1.7 + bounce, 1.57, 1.6),
            head,
        ];
    }
    pub fn closest(self, p: Point) -> (usize, Point, f32) {
        (0..3)
            .rev()
            .map(|i| {
                let local = self.balls[i].local(p);
                (i, local, local.x.hypot(local.y))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .unwrap()
    }
}
