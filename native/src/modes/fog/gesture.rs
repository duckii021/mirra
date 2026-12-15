use super::*;
use crate::tracking::Detection;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Action {
    #[default]
    Idle,
    Palm,
    Draw,
    Fog,
    Wipe,
    Gap,
}
use Action::*;
#[derive(Clone, Copy, Default)]
pub struct Sample {
    pub action: Action,
    pub p: Point,
    pub span: f32,
    pub continuous: bool,
    pub progress: f32,
}
#[derive(Default, Clone, Copy)]
struct State {
    wrist: Point,
    p: Point,
    since: f32,
    last: f32,
    action: Action,
    active: bool,
    missing: bool,
}
#[derive(Default)]
pub struct Tracker {
    states: [Option<State>; 2],
    pair: bool,
    guard: Option<f32>,
}
fn pointer(j: &[[f32; 3]], s: f32, writing: bool) -> bool {
    let length = |a: usize, b: usize| {
        (0..3)
            .map(|k| (j[a][k] - j[b][k]).powi(2))
            .sum::<f32>()
            .sqrt()
    };
    let mut index = 0.;
    for tip in [8, 12, 16, 20] {
        let total = (tip - 3..tip).map(|a| length(a, a + 1)).sum::<f32>();
        let straight = length(tip - 3, tip) / total.max(1e-6);
        if tip == 8 {
            index = total;
            if straight < 0.96 - 0.08 * s - if writing { 0.07 } else { 0. } {
                return false;
            }
        } else if straight > 0.9 {
            return false;
        }
    }
    j[5][2] - j[8][2] > 0.4 * index
        && [12, 16, 20]
            .iter()
            .filter(|&&i| j[i][2] > j[8][2] + 0.1 * index)
            .count()
            >= 2
}
fn classify(p: &[Point], j: &[[f32; 3]], s: f32, writing: bool) -> Sample {
    let dist = |i: usize| p[0].dist(p[i]);
    let span = dist(9).max(p[5].dist(p[17])).max(0.01);
    let mut palm = Point::default();
    for i in [0, 5, 9, 13, 17] {
        palm.x += p[i].x * 0.2;
        palm.y += p[i].y * 0.2;
    }
    let extended = |i| dist(i) > dist(i - 2) * (1.2 - 0.1 * s);
    let other = [12, 16, 20];
    let open = extended(8)
        && other.into_iter().all(extended)
        && p[4].dist(p[5]).min(p[4].dist(p[8])) > 0.55 * span;
    let pointing = dist(8) > dist(6) * (1.15 - 0.1 * s - if writing { 0.055 } else { 0. })
        && other
            .iter()
            .filter(|&&i| dist(i) < dist(i - 2) * (1. + 0.08 * s))
            .count()
            >= 2
        && !other.into_iter().any(extended);
    let action = if open {
        Palm
    } else if pointing || pointer(j, s, writing) {
        Draw
    } else {
        Idle
    };
    Sample {
        action,
        p: if action == Draw { p[8] } else { palm },
        span,
        ..Default::default()
    }
}
impl Tracker {
    pub fn update(&mut self, d: &Detection, s: &Scene, now: f32, c: &Settings) -> [Sample; 2] {
        let norm = |v| {
            let p = s.map(v);
            Point::new(p.x / s.w, p.y / s.h)
        };
        let hands = d
            .landmarks
            .iter()
            .enumerate()
            .filter(|(_, p)| p.len() == 21)
            .take(2)
            .collect::<Vec<_>>();
        let cost = |slot: usize, i: usize| {
            let Some((_, p)) = hands.get(i) else {
                return 0.;
            };
            self.states[slot]
                .filter(|v| now - v.last < 0.25)
                .map_or(0.36, |v| v.wrist.dist(norm(p[0])))
        };
        let swap = usize::from(cost(0, 1) + cost(1, 0) < cost(0, 0) + cost(1, 1));
        let mut poses = [None; 2];
        for (i, (idx, points)) in hands.into_iter().enumerate() {
            let slot = i ^ swap;
            let p = points.iter().copied().map(norm).collect::<Vec<_>>();
            if self.states[slot].is_some_and(|v| v.wrist.dist(p[0]) > 0.35 || now - v.last > 0.25) {
                self.states[slot] = None;
            }
            let writing = self.states[slot].is_some_and(|v| {
                v.active && v.action == Draw && (!v.missing || now - v.last <= 0.1)
            });
            let world = d.world.get(idx).filter(|j| j.len() == 21).unwrap_or(points);
            poses[slot] = Some((
                p[0],
                classify(&p, world, c.num("hand_sensitivity"), writing),
            ));
        }
        let pair = poses
            .iter()
            .all(|v| v.is_some_and(|(_, p)| p.action == Palm));
        let writing = c.on("draw_enabled")
            && poses
                .iter()
                .any(|v| v.is_some_and(|(_, p)| p.action == Draw));
        if self.pair && !pair {
            self.guard = Some(now)
        }
        self.pair = pair;
        std::array::from_fn(|id| {
            let last = self.states[id];
            let Some((wrist, mut p)) = poses[id] else {
                if let Some(mut old) = last.filter(|v| {
                    v.active && v.action == Draw && now - v.last <= 0.10 && c.on("draw_enabled")
                }) {
                    old.missing = true;
                    self.states[id] = Some(old);
                    return Sample {
                        action: Gap,
                        p: old.p,
                        ..Default::default()
                    };
                }
                self.states[id] = None;
                return Sample::default();
            };
            let (action, delay) = match p.action {
                Palm if pair && c.on("wipe_enabled") => (Wipe, c.num("wipe_delay_ms")),
                Palm if !pair && !writing && c.on("auto_fog") => (Fog, c.num("fog_delay_ms")),
                Draw if c.on("draw_enabled") => (Draw, 100.),
                _ => (Idle, 0.),
            };
            let old = last.filter(|v| {
                v.action == action
                    && (!v.missing
                        || (now - v.last <= 0.1 && v.p.dist(p.p) < 0.08f32.min(p.span * 0.65)))
            });
            let since = old.map_or(now, |v| v.since);
            let mut end = since + delay * 0.001;
            if action == Fog {
                if let Some(t) = self.guard {
                    end = end.max(t + c.num("fog_guard_ms") * 0.001);
                }
            }
            let active = action != Idle && now >= end;
            if let Some(v) = old.filter(|v| active && v.active && v.p.dist(p.p) < 0.2) {
                p.continuous = true;
                p.p =
                    v.p.mix(p.p, 1. - c.num("smoothing").powf((now - v.last) * 45.));
            }
            self.states[id] = Some(State {
                wrist,
                p: p.p,
                since,
                last: now,
                action,
                active,
                missing: false,
            });
            p.action = if active { action } else { Idle };
            if action != Idle && !active {
                p.progress = (now - since) / (end - since);
            }
            p
        })
    }
}
