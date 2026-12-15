use super::*;
use std::f32::consts::FRAC_PI_2;

const BRANCHES: [(f32, f32, f32, f32); 12] = include!("branches.in");

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Gear {
    Hat,
    Coal,
    Button,
    Ears,
    Broom,
    Cap,
    Santa,
    Smoke,
    Antlers,
    Snow,
    Carrot,
    Scarf(usize),
    Glove(usize),
    Tinsel(usize),
    Branch(usize),
}
use Gear::*;
const BELTS: [&[Gear]; 2] = [
    &[
        Hat,
        Scarf(0),
        Glove(0),
        Coal,
        Branch(0),
        Branch(8),
        Button,
        Glove(2),
        Santa,
        Glove(4),
        Branch(9),
        Glove(6),
        Glove(7),
        Snow,
    ],
    &[
        Cap,
        Glove(1),
        Carrot,
        Ears,
        Branch(10),
        Broom,
        Smoke,
        Tinsel(0),
        Glove(3),
        Scarf(8),
        Antlers,
        Glove(5),
        Branch(11),
    ],
];

impl Gear {
    pub fn tile(self, mounted: bool) -> i32 {
        (match self {
            Hat if mounted => 171,
            Cap if mounted => 172,
            Santa if mounted => 173,
            Ears if mounted => 174,
            Antlers if mounted => 175,
            Hat => 0,
            Coal => 1,
            Button => 2,
            Ears => 3,
            Broom => 4,
            Cap => 5,
            Santa => 6,
            Smoke => 7,
            Antlers => 8,
            Snow => 9,
            Carrot => 10,
            Scarf(i) => {
                if mounted {
                    162 + i
                } else {
                    16 + i
                }
            }
            Glove(i) => 48 + i,
            Tinsel(_) => unreachable!("procedural tinsel has no tile"),
            Branch(i) => 34 + i,
        }) as i32
    }
    fn factor(self) -> f32 {
        match self {
            Coal => 0.17,
            Button => 0.25,
            Broom => 0.83,
            Smoke => 0.4,
            Snow => 0.36,
            Carrot => 0.34,
            Glove(_) => 0.53,
            Tinsel(_) => 0.71,
            Branch(i) => 0.75 * BRANCHES[i].0,
            _ => 1.,
        }
    }
    fn variant(self, turn: usize) -> Self {
        match self {
            Branch(0) => Branch(turn % 8),
            Scarf(0) => Scarf(turn % 9),
            Tinsel(_) => Tinsel(turn % 5),
            _ => self,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct View {
    pub gear: Gear,
    pub p: Point,
    pub angle: f32,
    pub r: f32,
}
impl View {
    fn tip(self) -> Option<(Point, f32)> {
        let Branch(i) = self.gear else { return None };
        let (_, x, y, angle) = BRANCHES[i];
        Some((
            shift(self.p, self.angle, self.r * x, self.r * y),
            self.angle + angle,
        ))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Slot {
    Hat,
    Antlers,
    Nose,
    Mouth,
    Ears,
    Neck,
    Glove(u32),
    Free,
}

#[derive(Clone, Copy)]
pub(super) struct Decoration {
    pub id: u32,
    pub gear: Gear,
    pub ball: usize,
    pub local: Point,
    slot: Slot,
}

impl Decoration {
    // Project the same spiral for painting and picking. Orientation stays with
    // the decoration as the head turns and the snow changes shape.
    pub fn wrap(self, body: &Body) -> impl Iterator<Item = (Point, f32)> {
        let ball = body.balls[self.ball];
        let head = self.ball == 2;
        let yaw = if head { body.face.yaw } else { 0. };
        let dir = if self.id.is_multiple_of(2) { 1. } else { -1. };
        let tilt = (0.07 + 0.17 * tinsel::noise(self.id as usize)) * (1. - self.local.y.abs());
        (0..=64).map(move |i| {
            let t = i as f32 / 64. - 0.5;
            let angle = FRAC_PI_2 - self.local.x * 0.72 + t * TAU * 1.18 * dir;
            let (depth, x) = (angle - yaw).sin_cos();
            // Keep the head run shallow so the foil stays on the snow rim.
            let slope = if head { 0.52 } else { 1. };
            let y =
                (self.local.y + (t * 0.44 - angle.cos() * tilt * dir) * slope).clamp(-0.99, 0.99);
            let span = (1. - y * y).sqrt();
            (ball.at(span * x, y + depth * span * 0.105), depth)
        })
    }

    pub fn view(self, body: &Body, items: &[Self]) -> Option<View> {
        let f = body.face;
        let ball = body.balls[self.ball];
        let x = self.local.x;
        let y = self.local.y;
        let unit = if self.ball == 2 { f.height } else { body.unit };
        let mut v = View {
            gear: self.gear,
            p: ball.at(x, y),
            r: unit * self.gear.factor(),
            angle: ball.angle + x * 0.19,
        };
        match self.gear {
            Hat | Santa | Cap | Antlers => {
                let tilt = x.clamp(-0.67, 0.67).asin();
                let (size, offset) = match self.gear {
                    Cap => (1.15, 0.24),
                    Santa => (1.11, 0.21),
                    Hat => (0.94, 0.29),
                    _ => (1., -0.11),
                };
                v.r = ball.rx * size;
                v.angle = ball.angle + tilt;
                v.p = shift(ball.at(tilt.sin(), -tilt.cos()), v.angle, 0., -v.r * offset);
            }
            Carrot => {
                v.p = f.nose;
                v.angle = f.angle + f.pitch * 0.5;
                v.r *= 1. + f.yaw.abs() * 0.45;
            }
            Smoke => {
                v.angle = f.angle + 0.27;
                v.p = shift(f.mouth, v.angle, v.r * 0.75, 0.);
            }
            Ears => {
                v.angle = f.angle;
                v.p = ball.at(0., -0.065);
                v.r = ball.rx / 0.59;
            }
            Scarf(_) => {
                v.angle = ball.angle;
                // Fit the loop around the chest at neck height. Only the front
                // half needs to clear the chin; the high back is behind the snow.
                let neck = ball.at(0., -0.74);
                v.p = neck;
                let clearance = ball.rx * (0.19 + v.angle.sin().abs() * 0.86);
                v.p.y = neck.y.max(f.chin_y() + clearance);
                let y = ball.local(v.p).y.clamp(-0.74, 0.);
                let section = ball.rx * (1. - y * y).sqrt();
                v.r = section / 0.78;
            }
            Branch(_) | Broom => v.angle = ball.angle + y.atan2(x),
            Glove(_) => {
                let Slot::Glove(parent) = self.slot else {
                    return None;
                };
                let branch = items
                    .iter()
                    .find(|d| d.id == parent && matches!(d.gear, Branch(_)))?;
                let (tip, angle) = branch.view(body, &[])?.tip()?;
                v.angle = angle + FRAC_PI_2;
                v.p = shift(tip, angle, v.r * 0.42, 0.);
            }
            Tinsel(_) => {
                v.p = ball.at(0., y);
                v.angle = ball.angle;
            }
            _ => {}
        }
        Some(v)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Drag {
    pub owner: Owner,
    pub view: View,
    pub lane: Option<usize>,
    pub original: Option<u32>,
}

impl Snowman {
    pub(super) fn lanes(&mut self) {
        self.belt.clear();
        if self.melt.is_some() {
            return;
        }
        let s = &self.scene;
        let portrait = s.h >= s.w;
        let a = s.short();
        let r = self.radius();
        for (side, items) in BELTS.iter().enumerate() {
            let direction = if side == 0 { 1. } else { -1. };
            let margin = if portrait {
                0.
            } else {
                (a * 0.26).min(if side == 0 { 38. } else { 66. })
            };
            let end = if !portrait && side == 1 {
                a - margin
            } else {
                a
            };
            let space = end - margin;
            let step = space
                / (space / (r * 2.55))
                    .floor()
                    .clamp(1., (items.len() - 1) as f32);
            let period = step * items.len() as f32;
            for (i, gear) in items.iter().enumerate() {
                let id = side * 14 + i;
                if self.held.is_some_and(|d| d.lane == Some(id)) {
                    continue;
                }
                let offset = (i as f32 + 0.5 + self.time / 1.12 * direction) * step + r * 1.42;
                let along = margin + offset.rem_euclid(period) - r * 1.42;
                let fade = (1. + (along - margin).min(end - along) / (r * 1.42)).min(1.);
                if fade < 0.08 {
                    continue;
                }
                let cycles = ((offset / period).floor() * direction) as i32
                    + self.uses[id]
                    + side as i32 * 4;
                let gear = gear.variant(cycles.rem_euclid(360) as usize);
                let wave = (self.time * 1.8 + id as f32 * 1.5).sin() * 4.;
                let inset = self.inset(side);
                let across = if side == 0 {
                    inset
                } else {
                    s.h.max(s.w) - inset
                } + wave;
                let p = if portrait {
                    Point::new(along, across)
                } else {
                    Point::new(across, along)
                };
                let r = match gear {
                    Branch(i) => r * (0.55 + BRANCHES[i].0 * 0.36),
                    _ => r,
                };
                self.belt.push((
                    id,
                    View {
                        gear,
                        p,
                        r: r * fade,
                        angle: -0.13 + wave * 0.033,
                    },
                ));
            }
        }
    }
    pub(super) fn nearest(&self, p: Point) -> Option<(usize, View)> {
        let r = self.radius();
        let (across, along) = ((3.4 * r).min(0.2 * self.scene.short()), r * 1.35 + 5.);
        let (rx, ry) = if self.scene.h >= self.scene.w {
            (along, across)
        } else {
            (across, along)
        };
        self.belt
            .iter()
            .copied()
            .filter(|(_, v)| v.r > 0.42 * r)
            .map(|item| {
                let q = item.1.p;
                (item, ((q.x - p.x) / rx).hypot((q.y - p.y) / ry))
            })
            .filter(|(_, d)| *d <= 1.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|q| q.0)
    }

    pub(super) fn snap(&self, d: Drag) -> Option<Decoration> {
        let body = self.body.as_ref()?;
        let View { gear, p, .. } = d.view;
        let (mut ball, mut local, dist) = body.closest(p);
        let slot = match gear {
            Hat | Cap | Santa | Antlers => {
                ball = 2;
                local = body.balls[2].local(p);
                if local.y > 0.36 || local.x.hypot(local.y) > 1.8 {
                    return None;
                }
                if gear == Antlers {
                    Slot::Antlers
                } else {
                    Slot::Hat
                }
            }
            Glove(_) => {
                let (parent, delta) = self
                    .items
                    .iter()
                    .filter_map(|item| {
                        let (tip, _) = item.view(body, &self.items)?.tip()?;
                        Some((item, tip.dist(p)))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))?;
                if dist > 1.15 && delta > body.face.height.max(34.) {
                    return None;
                }
                ball = parent.ball;
                Slot::Glove(parent.id)
            }
            Branch(_) | Broom if dist <= 1.62 => {
                let scale = dist.clamp(0.66, 1.) / dist.max(0.001);
                local = if dist < 0.001 {
                    Point::new(0.7, 0.)
                } else {
                    Point::new(local.x * scale, local.y * scale)
                };
                Slot::Free
            }
            _ if dist > 1.18 => return None,
            Scarf(_) => {
                ball = 1;
                Slot::Neck
            }
            Carrot => {
                ball = 2;
                Slot::Nose
            }
            Ears => {
                ball = 2;
                Slot::Ears
            }
            Smoke => {
                ball = 2;
                Slot::Mouth
            }
            Tinsel(_) => {
                local.y = if ball == 2 {
                    // Snap away from the face opening. Prefer the lower rim
                    // when the forehead is outside a close-up camera crop.
                    let head = body.balls[2];
                    let center = head.local(body.face.p).y;
                    let upper = (center - 0.81).clamp(-0.76, -0.48);
                    let lower = (center + 0.60).clamp(0.54, 0.80);
                    if local.y <= center && head.at(0., upper).y > 0. {
                        upper
                    } else {
                        lower
                    }
                } else {
                    local.y.clamp(-0.66, 0.66)
                };
                Slot::Free
            }
            _ => Slot::Free,
        };
        Some(Decoration {
            id: d.original.unwrap_or(self.next_id),
            gear,
            ball,
            local,
            slot,
        })
    }
    fn remove(&mut self, id: u32) {
        self.items
            .retain(|item| item.id != id && item.slot != Slot::Glove(id));
    }
}

impl Interactive for Snowman {
    fn parts(&mut self) -> (&Scene, &mut Controls) {
        (&self.scene, &mut self.controls)
    }
    fn owner(&self) -> Option<Owner> {
        self.held.map(|d| d.owner)
    }
    fn near_item(&self, p: Point) -> bool {
        self.nearest(p).is_some()
    }
    fn is_locked(&self) -> bool {
        self.locked
    }
    fn toggle_lock(&mut self) {
        if !self.locked {
            if self.melt.is_some() {
                return;
            }
            self.locked = true;
            self.finish(false);
            self.controls.hands = Default::default();
            self.controls.keyboard = None;
            self.falling.clear();
            self.belt.clear();
        } else {
            self.locked = false;
            self.lanes();
        }
    }
    fn shortcut(&mut self) {
        if !self.locked {
            self.start_melt()
        }
    }
    fn begin(&mut self, owner: Owner, p: Point) {
        if self.locked || self.melt.is_some() || self.held.is_some() {
            return;
        }
        let (sun, r) = self.sun();
        if sun.dist(p) < r * 1.43 {
            self.start_melt();
            return;
        }
        if let Some((id, v)) = self.nearest(p) {
            self.held = Some(Drag {
                owner,
                view: View { p, ..v },
                lane: Some(id),
                original: None,
            });
        } else if let Some(body) = &self.body {
            for item in self.items.iter().rev() {
                let Some(v) = item.view(body, &self.items) else {
                    continue;
                };
                let hit = match item.gear {
                    Tinsel(_) => item
                        .wrap(body)
                        .any(|(q, z)| z >= 0. && p.dist(q) < v.r * 0.34 + 8.),
                    Scarf(_) => {
                        // The band and the hanging end are grabbable, not the chest below.
                        let (sin, cos) = v.angle.sin_cos();
                        let dx = (p.x - v.p.x) / v.r;
                        let dy = (p.y - v.p.y) / v.r;
                        let (x, y) = (dx * cos + dy * sin, dy * cos - dx * sin);
                        // The ends slant away from the knot. A full bounding
                        // rectangle here would intercept a nearby branch.
                        let tail = (0.22 + 0.17 * y)..(0.60 + 0.17 * y);
                        (x.abs() < 0.92 && (-0.18..0.36).contains(&y))
                            || ((0.0..2.0).contains(&y) && tail.contains(&x))
                    }
                    Ears => (p.x - v.p.x).abs() > v.r * 0.38 && v.p.dist(p) < v.r,
                    _ => v.p.dist(p) < v.r + 8.,
                };
                if hit {
                    self.held = Some(Drag {
                        owner,
                        view: View {
                            p,
                            r: self.radius(),
                            ..v
                        },
                        lane: None,
                        original: Some(item.id),
                    });
                    break;
                }
            }
        }
    }
    fn motion(&mut self, owner: Owner, p: Point) {
        if self.locked {
            return;
        }
        if let Some(d) = self.held.as_mut().filter(|d| d.owner == owner) {
            d.view.p = p;
        }
    }
    fn finish(&mut self, commit: bool) {
        let Some(d) = self.held.take() else { return };
        if !commit {
            return;
        }
        let Some(item) = self.snap(d) else {
            if let Some(i) = d.original {
                self.remove(i)
            }
            if d.view.gear == Ears {
                self.falling.push(Fall::new(d.view, 0., 1.));
            }
            return;
        };
        self.items
            .retain(|v| v.id != item.id && (item.slot == Slot::Free || v.slot != item.slot));
        if self.items.len() >= 32 {
            if let Some(v) = self.items.iter().find(|v| item.slot != Slot::Glove(v.id)) {
                self.remove(v.id)
            }
        }
        if let Some(id) = d.lane {
            self.uses[id] += 1;
            self.next_id += 1;
        }
        self.items.push(item)
    }
}
