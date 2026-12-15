use super::*;
impl Scene {
    pub(super) fn radius(&self) -> f32 {
        (self.short() * 0.053).clamp(17., 38.)
    }
    pub(super) fn switch(&self) -> (Point, f32) {
        let r = self.radius();
        let side = if self.w > self.h {
            (self.w * 0.46).min(3.525 * r + 35.)
        } else {
            29f32.max(self.w * 0.11)
        };
        let size = (self.short() * 0.164).clamp(54., 78.);
        (
            Point::new((self.w - side - size).max(8.) + size * 0.5, self.h * 0.5),
            size,
        )
    }
    fn item(&mut self, o: Item) {
        if o.style >= TINSEL {
            return Tinsel::loose(
                self,
                o.style - TINSEL,
                o.p,
                self.radius() * o.scale,
                o.angle,
                o.alpha,
            );
        }
        let d = self.radius() * o.scale * 128. / 34.;
        self.sprite(
            o.style as i32,
            o.p,
            (d, d),
            o.angle,
            [1., 1., 1., o.alpha],
            o.back,
        )
    }

    fn strand(&mut self, index: usize, nodes: &[Node], back: bool) {
        let scale = (self.short() * 0.031).clamp(8., 24.) / 20.;
        let wire = (self.short() * 0.019).clamp(5., 15.);
        for (i, pair) in nodes.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            if (a.z + b.z < 0.) != back {
                continue;
            }
            let length = a.p.dist(b.p);
            if length < 0.3 {
                continue;
            }
            if index >= 3 {
                self.line(a.p, b.p, wire * 0.33, [0.055, 0.115, 0.085], back);
                self.line(a.p, b.p, wire * 0.11, [0.33, 0.39, 0.23], back);
                continue;
            }
            let step = 21. * scale * [1., 0.97, 0.94][index];
            let n = (length / step).ceil().min(6.) as usize;
            let angle = (b.p.y - a.p.y).atan2(b.p.x - a.p.x);
            for j in 0..n {
                let tile = 80
                    + (index + if back { 0 } else { 3 }) * 12
                    + ((i + 1) * 7 + j * 5 + index * 3) % 12;
                let p = a.p.mix(b.p, (j as f32 + 0.5) / n as f32);
                self.sprite(
                    tile as i32,
                    p,
                    (112. * scale, 112. * scale),
                    angle,
                    [1.; 4],
                    back,
                );
            }
        }
    }

    fn tinsel(&mut self, h: &Hanging, body: &Profile, yaw: f32, back: bool) {
        let r = self.radius() * h.item.scale;
        let points = h.wrap(body, self, yaw);
        Tinsel {
            variant: h.item.style - TINSEL,
            width: (r * 0.43).clamp(6., 17.),
            alpha: h.item.alpha,
            masked: back,
        }
        .draw(self, points, back);
    }
}

impl Tree {
    pub(super) fn paint(&mut self) {
        let s = &mut self.scene;
        s.sprites.clear();
        s.time = self.time;
        let short = s.short();
        let bulb = (short * 0.015).clamp(5., 13.);
        for back in [true, false] {
            for index in [2, 1, 0, 3, 4] {
                s.strand(index, &self.strands[index], back)
            }
            for b in &self.bulbs {
                if (b.z < 0.) != back {
                    continue;
                }
                let p = Point::new(b.p.x, b.p.y + bulb * 0.55);
                s.circle(DOT, p, bulb * 1.2, [0.1, 0.14, 0.09], 1., back);
                s.circle(DOT, p, bulb, [0.96, 0.88, 0.72], 0.94, back);
                s.circle(
                    DOT,
                    Point::new(p.x - bulb * 0.15, p.y - bulb * 0.15),
                    bulb * 0.45,
                    WHITE,
                    0.92,
                    back,
                );
            }
            if let Some(body) = &self.body {
                for h in &self.hanging {
                    if h.item.style >= TINSEL {
                        s.tinsel(h, body, self.yaw, back)
                    } else if h.item.back == back {
                        s.line(h.pivot, h.item.p, 1.7, GOLD, back);
                        s.item(h.item);
                    }
                }
            }
        }
        s.light.clear();
        if self.fade > 0. {
            s.light.resize(LIGHT_W * LIGHT_H, 0);
            s.sprite(
                light::NIGHT,
                Point::new(s.w * 0.5, s.h * 0.5),
                (s.w, s.h),
                0.,
                [0.012, 0.018, 0.067, 0.88 * self.fade],
                false,
            );
            let warm = [1., 0.93, 0.78];
            for (i, b) in self.bulbs.iter().enumerate() {
                let power = light::power(self.seconds, i, b.t);
                if power <= 0. {
                    continue;
                }
                let p = Point::new(b.p.x, b.p.y + bulb * 0.55);
                let rear = b.z < 0.;
                if rear && s.behind_person(p) {
                    continue;
                }
                s.spill(p, short * 0.24, power * 0.32);
                let intensity = power * self.fade;
                s.circle(GLOW, p, bulb * 5.2, warm, intensity * 0.81, rear);
                s.circle(DOT, p, bulb * 0.98, [1., 0.97, 0.87], intensity, rear);
                s.circle(DOT, p, bulb * 0.56, WHITE, intensity, rear);
            }
            for h in &self.hanging {
                if self.body.is_some() && h.item.style < TINSEL {
                    s.item(Item {
                        alpha: self.fade * 0.61,
                        ..h.item
                    });
                }
            }
            let star =
                ((self.seconds - 0.34 - self.bulbs.len() as f32 * 0.00625) / 0.43).clamp(0., 1.);
            if let Some(body) = &self.body {
                let r = (short * 0.085)
                    .min(54.)
                    .min((body.top - 4.) / 2.25)
                    .max(18.);
                let x = self
                    .pose
                    .map(|p| p.0)
                    .unwrap_or_else(|| body.section(body.top).0);
                let p = Point::new(x, (body.top - r * 1.12).max(r * 1.1 + 2.));
                s.spill(p, short * 0.248, star * 0.75);
                s.circle(GLOW, p, r * 7., warm, star * self.fade * 0.65, false);
                s.circle(
                    63,
                    p,
                    r * 2.78 * (1. + 0.04 * (self.time * 3.).sin()),
                    WHITE,
                    star * self.fade,
                    false,
                );
            }
        }
        if !self.locked {
            if !self.dark {
                for lane in &self.lanes {
                    if !lane.taken {
                        s.item(lane.item)
                    }
                }
            }
            let (switch, w) = s.switch();
            s.circle(
                if self.dark { 62 } else { 61 },
                switch,
                w * 128. / 68.,
                WHITE,
                1.,
                false,
            );
            for (item, _) in &self.falling {
                s.item(*item)
            }
            if let Some((_, Drag::Ornament(o, _, _))) = self.drag {
                let mut item = o;
                item.p.y += s.radius() * o.scale * if o.style >= TINSEL { 0.45 } else { 1.16 };
                if o.style < TINSEL {
                    s.line(o.p, item.p, 1.7, GOLD, false);
                }
                s.item(item)
            }
        }
        s.split = s.sprites.len() as u32;
        self.hints();
    }

    fn hints(&mut self) {
        let green = [0.32, 1., 0.59];
        if !self.locked {
            if let Some((_, Drag::Arming { start, last })) = self.drag {
                let (center, size) = self.scene.switch();
                let steps = ((last - start) / input::HOLD * 24.) as usize;
                for i in 0..=steps {
                    let a = std::f32::consts::TAU * i as f32 / 24.;
                    let p = Point::new(
                        center.x + size * 0.69 * a.sin(),
                        center.y - size * 0.69 * a.cos(),
                    );
                    self.scene.circle(DOT, p, 6., green, 1., false);
                }
            }
            if let Some((_, Drag::Ornament(o, _, _))) = self.drag {
                if let Some((_, pivot)) = self.snap(o) {
                    self.scene.circle(RING, pivot, 32., green, 1., false);
                    self.scene.line(o.p, pivot, 2., green, false);
                }
            }
            for (i, h) in self.controls.hands.0.iter().enumerate() {
                let Some(h) = h else { continue };
                let held = matches!(self.drag,Some((Owner::Hand(j),Drag::Ornament(..))) if i==j);
                if self.drag.is_none() {
                    if let Some(index) = self.nearest(h.point) {
                        let item = self.lanes[index].item;
                        self.scene.circle(
                            RING,
                            item.p,
                            2. * (self.scene.radius() * item.scale + 8.),
                            GOLD,
                            0.92,
                            false,
                        );
                    }
                }
                let rgb = if held {
                    green
                } else if h.closed {
                    GOLD
                } else {
                    WHITE
                };
                self.scene.circle(DOT, h.point, 29., [0.; 3], 0.32, false);
                self.scene.circle(
                    RING,
                    h.point,
                    30.,
                    rgb,
                    if h.age > 0.28 { 0.42 } else { 1. },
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
