use super::{Point, Scene};
use crate::tracking::Detection;

const TIPS: [usize; 5] = [4, 8, 12, 16, 20];
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
fn center(points: &[[f32; 3]]) -> [f32; 3] {
    std::array::from_fn(|i| TIPS.iter().map(|&j| points[j][i]).sum::<f32>() / 5.)
}

// World landmarks distinguish foreshortened fingertips from a fist pointing at the camera.
fn gathered(world: &[[f32; 3]], holding: bool) -> bool {
    if world.len() != 21 || world.iter().flatten().any(|p| !p.is_finite()) {
        return false;
    }
    let palm = distance(world[0], world[9]).max(distance(world[5], world[17]));
    if palm < 1e-5 {
        return false;
    }
    let mid = center(world);
    let radii = TIPS.map(|i| distance(world[i], mid) / palm);
    let (mean, max, extend, wrist) = if holding {
        (0.46, 0.73, 0.32, 0.83)
    } else {
        (0.33, 0.54, 0.42, 1.)
    };
    radii.iter().sum::<f32>() <= mean * 5.
        && radii.iter().all(|r| *r <= max)
        && distance(mid, world[0]) > palm * wrist
        && TIPS[1..]
            .iter()
            .filter(|&&i| distance(world[i], world[i - 3]) > palm * extend)
            .count()
            >= 3
}

#[derive(Clone, Copy, Default)]
pub struct Hand {
    pub point: Point,
    wrist: Point,
    pub closed: bool,
    pub age: f32,
    pub opening: bool,
}

#[derive(Default)]
pub struct Hands(pub [Option<Hand>; 2]);
impl Hands {
    pub fn update(&mut self, scene: &Scene, det: &Detection, owner: Option<usize>) -> [bool; 2] {
        let mut hands = det
            .landmarks
            .iter()
            .zip(&det.world)
            .filter(|(p, w)| {
                p.len() == 21 && w.len() == 21 && p.iter().flatten().all(|x| x.is_finite())
            })
            .take(2)
            .map(|(p, w)| (scene.map(p[0]), scene.map(center(p)), w))
            .collect::<Vec<_>>();
        let cost = |slot: usize, index: usize| match (self.0[slot], hands.get(index)) {
            (_, None) => 0.,
            (Some(prev), Some((wrist, _, _))) => prev.wrist.dist(*wrist) / scene.short(),
            (None, _) => 0.65,
        };
        let swap = cost(0, 1) + cost(1, 0) < cost(0, 0) + cost(1, 1);
        let mut updated = [false; 2];
        for (index, (wrist, mut point, world)) in hands.drain(..).enumerate() {
            let slot = index ^ usize::from(swap);
            let prev = self.0[slot];
            let holding = owner == Some(slot);
            if holding && prev.is_some_and(|p| p.wrist.dist(wrist) > scene.short() * 0.5) {
                continue;
            }
            if let Some(p) = prev.filter(|p| p.age < 0.17) {
                point = p.point.mix(
                    point,
                    if p.point.dist(point) < 12. {
                        0.48
                    } else {
                        0.82
                    },
                );
            }
            let closed = gathered(world, holding);
            let opening = holding && !closed && !prev.is_some_and(|p| p.opening);
            self.0[slot] = Some(Hand {
                point,
                wrist,
                age: 0.,
                closed,
                opening,
            });
            updated[slot] = true;
        }
        updated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pinch() -> Vec<[f32; 3]> {
        let mut p = vec![[0.; 3]; 21];
        p[9] = [0., 1., 0.];
        for i in TIPS {
            p[i] = [0., 1., -1.];
        }
        p
    }
    #[test]
    fn pinch_toward_lens_rejects_fist_and_uses_hysteresis() {
        let mut p = pinch();
        assert!(gathered(&p, false));
        p[4][0] = 0.8;
        assert!(!gathered(&p, false) && gathered(&p, true));
        for i in TIPS {
            p[i] = [0., 0.4, 0.]
        }
        assert!(!gathered(&p, true));
    }
    #[test]
    fn order_change_does_not_transfer_drag() {
        let scene = Scene::new((1280, 720), true);
        let mut d = Detection {
            landmarks: vec![vec![[0.2, 0.5, 0.]; 21], vec![[0.8, 0.5, 0.]; 21]],
            world: vec![pinch(), pinch()],
            ..Default::default()
        };
        let mut hands = Hands::default();
        hands.update(&scene, &d, None);
        d.landmarks.reverse();
        hands.update(&scene, &d, Some(0));
        assert!(hands.0[0].unwrap().point.x > 1000.);
        assert!(hands.0[1].unwrap().point.x < 300.);
    }
}
