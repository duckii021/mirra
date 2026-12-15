use super::*;
use tinsel::noise;

fn flakes(s: &mut Scene, time: f32, front: bool, alpha: f32) {
    if alpha <= 0. {
        return;
    }
    for i in 0..352 {
        if (i % 4 == 0) != front {
            continue;
        }
        let size = 0.7 + noise(i + 1001).powf(1.45) * 3.4;
        let radius = size * if front { 1.22 } else { 0.76 } * 1.4;
        let x = (noise(i + 10) * s.w
            + (noise(i + 711) * TAU + time * 0.66).sin() * (13. + size * 5.)
            + time * 7.)
            .rem_euclid(s.w);
        let y = (noise(i + 1501) * (s.h + 16.) + time * (18. + 52. * noise(i + 2011)))
            % (s.h + 16.)
            - 8.;
        s.circle(
            DOT,
            Point::new(x, y),
            radius * 2.,
            WHITE,
            [0.42, 0.65, 0.88][i % 3] * alpha,
            false,
        );
    }
}

// The 3D scarf is baked at 200 pixels per radius with the neck at (256,100).
// Both layers share this pivot, including during the melt animation.
fn scarf(s: &mut Scene, v: View, tile: i32, alpha: f32, mask: bool) {
    let size = v.r * 512. / 200.;
    let p = shift(v.p, v.angle, 0., v.r * 156. / 200.);
    s.sprite(tile, p, (size, size), v.angle, [1., 1., 1., alpha], mask);
}

fn draw_item(s: &mut Scene, v: View, mounted: bool, alpha: f32) {
    if let Gear::Tinsel(i) = v.gear {
        return Tinsel::loose(s, i, v.p, v.r, v.angle, alpha);
    }
    if mounted {
        if let Gear::Scarf(i) = v.gear {
            // A detached scarf no longer has snow between the layers.
            scarf(s, v, 25 + i as i32, alpha, false);
            return scarf(s, v, v.gear.tile(true), alpha, false);
        }
    }
    let size = v.r
        * match (mounted, v.gear) {
            (true, Gear::Ears) => 512. / 304.,
            (true, Gear::Hat | Gear::Cap | Gear::Santa | Gear::Antlers) => 512. / 256.,
            _ => 512. / 184.,
        };
    let width = if mounted && matches!(v.gear, Gear::Glove(_)) && v.angle.sin() < 0. {
        -size
    } else {
        size
    };
    s.sprite(
        v.gear.tile(mounted),
        v.p,
        (width, size),
        v.angle,
        [1., 1., 1., alpha],
        false,
    )
}

fn snow(
    s: &mut Scene,
    body: &Body,
    items: &[Decoration],
    held: Option<u32>,
    t: f32,
    alpha: f32,
    time: f32,
) {
    let mut deformed = *body;
    for (i, ball) in deformed.balls.iter_mut().enumerate() {
        *ball = ball.melt(i, t, s.h)
    }
    let list = items
        .iter()
        .filter(|d| Some(d.id) != held)
        .filter_map(|d| Some((d, d.view(&deformed, items)?)))
        .collect::<Vec<_>>();
    // The rear run can show through the live face cutout just as the front
    // run can. Clip both, then let the next snowball cover the lower one.
    body.face.cutout(s, 1. - ease((t - 0.66) / 1.78));
    for (i, b) in deformed.balls.iter().enumerate() {
        let wraps = |s: &mut Scene, rear| {
            for (d, v) in list.iter().filter(|(d, _)| d.ball == i) {
                if let Gear::Tinsel(variant) = v.gear {
                    Tinsel {
                        variant,
                        width: (v.r * 0.125).max(3.4),
                        alpha,
                        masked: true,
                    }
                    .draw(s, d.wrap(&deformed), rear);
                }
            }
        };
        if i == 1 {
            for (_, v) in &list {
                if let Gear::Scarf(variant) = v.gear {
                    scarf(s, *v, 25 + variant as i32, alpha, true);
                }
            }
        }
        wraps(s, true);
        s.sprite(
            GLOW,
            Point::new(b.p.x, b.p.y + b.ry * 0.16),
            (b.rx * 3.4, b.ry * 3.5),
            b.angle,
            [0.07, 0.22, 0.42, alpha * 0.76],
            true,
        );
        s.sprite(
            if i == 2 { 161 } else { 160 },
            b.p,
            (2. * b.rx, 2. * b.ry),
            b.angle,
            [1., 1., 1., alpha],
            true,
        );
        wraps(s, false);
        for (_, v) in list
            .iter()
            .filter(|(d, _)| d.ball == i && d.gear == Gear::Snow)
        {
            let r = v.r * (1. - ease(t / 4.));
            s.circle(160, v.p, 2. * r, WHITE, alpha, false);
        }
    }
    for (_, v) in list {
        match v.gear {
            Gear::Snow | Gear::Tinsel(_) => {}
            Gear::Scarf(_) => scarf(s, v, v.gear.tile(true), alpha, true),
            Gear::Smoke => {
                draw_item(s, v, true, alpha);
                let tip = shift(v.p, v.angle, v.r * 0.79, 0.);
                for i in 0..13 {
                    let f = (time * 0.51 + i as f32 / 13.).fract();
                    let p = Point::new(
                        tip.x + v.r * 0.45 * f * (time + f * 6.).sin(),
                        tip.y - f * v.r * 3.,
                    );
                    s.circle(GLOW, p, v.r * (0.23 + f), WHITE, 0.54 * (1. - f), false);
                }
            }
            _ => draw_item(s, v, true, alpha),
        }
    }
}

fn water(s: &mut Scene, body: Body, t: f32, alpha: f32) {
    let amount = ease((t - 0.5) / 4.);
    let x = body.balls[1].p.x;
    s.sprite(
        DOT,
        Point::new(x, s.h - 6.),
        (s.w * amount * 0.54, amount * 51.),
        0.,
        [0.5, 0.84, 0.97, 0.72 * alpha],
        false,
    );
    for i in 0..54 {
        let age = t - 0.41 - i as f32 * 0.079;
        if !(0. ..1.8).contains(&age) {
            continue;
        }
        let b = body.balls[i % 3];
        let x = b.p.x + (noise(i + 1) - 0.5) * b.rx * 1.6;
        let y = b.p.y + b.ry * 0.62 + age * age * s.h * 0.98;
        if y >= s.h {
            let since = (y - s.h) / s.h;
            s.sprite(
                RING,
                Point::new(x, s.h - 7.),
                (20. + 50. * since, 7. + 8. * since),
                0.,
                [0.85, 0.98, 1., alpha * (1. - since * 2.).max(0.)],
                false,
            )
        } else {
            s.sprite(
                DOT,
                Point::new(x, y),
                (7., 13.),
                0.,
                [0.61, 0.84, 0.98, alpha],
                false,
            );
            s.circle(DOT, Point::new(x - 1., y - 2.), 3., WHITE, alpha, false);
        }
    }
}

impl Snowman {
    pub(super) fn paint(&mut self) {
        let (sun, r) = self.sun();
        let t = self.melt.unwrap_or(0.);
        let light = ease(t / 0.7) * (1. - ease((t - 6.26) / 1.14));
        let opacity = (1. - ease((t - 4.18) / 1.25)) * self.reveal;
        let floor = 1. - ease((t - 5.66) / 1.74);
        let snowing = (1. - light * 3.7).max(0.) * opacity;
        let s = &mut self.scene;
        s.sprites.clear();
        s.time = self.time;
        s.mask_window = None;
        flakes(s, self.time, false, snowing);
        if let Some(body) = self.body {
            if opacity > 0. {
                snow(
                    s,
                    &body,
                    &self.items,
                    self.held.and_then(|h| h.original),
                    t,
                    opacity,
                    self.time,
                )
            }
            if t > 0. {
                water(s, body, t, floor);
            }
        }
        for fall in &self.falling {
            draw_item(s, fall.view, true, floor)
        }
        if light > 0. {
            s.circle(
                GLOW,
                sun,
                s.w.max(s.h) * 2.25,
                [1., 0.79, 0.31],
                0.49 * light,
                false,
            );
            s.sprite(
                RECT,
                Point::new(s.w * 0.5, s.h * 0.5),
                (s.w, s.h),
                0.,
                [1., 0.72, 0.21, 0.1 * light],
                false,
            );
        }
        flakes(s, self.time, true, snowing);
        if !self.locked {
            for &(id, v) in &self.belt {
                if self.held.is_some_and(|h| h.lane == Some(id)) {
                    continue;
                }
                s.circle(
                    GLOW,
                    v.p,
                    v.r * 2.9,
                    [0.02, 0.12, 0.21],
                    self.reveal * 0.82,
                    false,
                );
                draw_item(s, v, false, self.reveal);
            }
            if let Some(d) = self.held {
                draw_item(s, d.view, false, 1.)
            }
            if self.body.is_some() {
                s.circle(
                    if t > 0. { 13 } else { 12 },
                    sun,
                    r * 128. / 38.,
                    WHITE,
                    1.,
                    false,
                );
            }
        }
        s.split = s.sprites.len() as u32;
        self.hints();
    }
    fn hints(&mut self) {
        let green = [0.32, 1., 0.59];
        if !self.locked {
            if let Some(d) = self.held {
                if let Some(v) = self
                    .snap(d)
                    .and_then(|q| q.view(self.body.as_ref()?, &self.items))
                {
                    self.scene.circle(RING, v.p, 27., green, 1., false)
                }
            }
            for (i, hand) in self.controls.hands.0.into_iter().enumerate() {
                let Some(hand) = hand else { continue };
                if self.held.is_none() {
                    if let Some((_, v)) = self.nearest(hand.point) {
                        self.scene
                            .circle(RING, v.p, v.r * 2. + 15., GOLD, 0.91, false)
                    }
                }
                let color = if self.owner() == Some(Owner::Hand(i)) {
                    green
                } else if hand.closed {
                    GOLD
                } else {
                    WHITE
                };
                self.scene
                    .circle(DOT, hand.point, 29., [0.; 3], 0.32, false);
                self.scene.circle(
                    RING,
                    hand.point,
                    30.,
                    color,
                    if hand.age > 0.28 { 0.45 } else { 1. },
                    false,
                );
            }
            if let Some(p) = self.controls.keyboard {
                self.scene.circle(RING, p, 26., WHITE, 1., false)
            }
        }
        self.scene.circle(
            DEBUG,
            self.scene.debug_button(),
            42.,
            [0.06, 0.08, 0.12],
            0.67,
            false,
        );
    }
}
