use super::*;
pub(super) const HOLD: f32 = 0.30;

fn on_switch(scene: &Scene, p: Point) -> bool {
    let (center, size) = scene.switch();
    (p.x - center.x).abs() < size * 0.48 && (p.y - center.y).abs() < size * 0.63
}
#[derive(Clone, Copy)]
pub(super) enum Drag {
    Turn(f32),
    Switch(f32, f32),
    Arming { start: f32, last: f32 },
    Toggled,
    Ornament(Item, Option<Hanging>, Option<usize>),
}

impl Tree {
    pub(super) fn nearest(&self, p: Point) -> Option<usize> {
        if self.dark {
            return None;
        }
        let s = &self.scene;
        let r = s.radius();
        let reach = (3.4 * r).min(0.2 * s.short());
        let along = 1.35 * r + 5.;
        let (x, y) = if s.w > s.h {
            (reach, along)
        } else {
            (along, reach)
        };
        self.lanes
            .iter()
            .enumerate()
            .filter(|(_, l)| !l.taken && l.item.alpha >= 0.55)
            .map(|(i, l)| (i, ((l.item.p.x - p.x) / x).hypot((l.item.p.y - p.y) / y)))
            .filter(|(_, d)| *d <= 1.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|a| a.0)
    }

    pub(super) fn snap(&self, o: Item) -> Option<(Anchor, Point)> {
        let body = self.body.as_ref()?;
        let r = self.scene.radius();
        let desired = o.p;
        let (mid, half) = body.section(o.p.y);
        let on_body = (o.p.x - mid).abs() < half + 2. * r
            && o.p.y >= body.top - r
            && o.p.y < body.bottom + 2. * r;
        let (index, node) = self
            .strands
            .iter()
            .enumerate()
            .flat_map(|(i, v)| v.iter().map(move |n| (i, n)))
            .filter(|(_, n)| n.z >= 0.)
            .min_by(|a, b| a.1.p.dist(desired).total_cmp(&b.1.p.dist(desired)))?;
        if on_body && (node.p.dist(desired) > r || o.style >= TINSEL) {
            let level = ((desired.y - body.top) / (body.bottom - body.top)).clamp(0., 1.);
            let horizontal = ((desired.x - mid) / half.max(1.)).clamp(-1., 1.);
            let pivot = Point::new(
                mid + horizontal * half,
                body.top + level * (body.bottom - body.top),
            );
            return Some((
                Anchor::Body {
                    level,
                    horizontal,
                    yaw: self.yaw,
                },
                pivot,
            ));
        }
        if o.style >= TINSEL || node.p.dist(desired) > r * 2.8 {
            return None;
        }
        Some((Anchor::Branch(index, node.t), node.p))
    }

    fn toggle(&mut self) {
        self.dark = !self.dark;
        if self.dark {
            self.seconds = 0.;
        }
    }
}
impl Interactive for Tree {
    fn parts(&mut self) -> (&Scene, &mut Controls) {
        (&self.scene, &mut self.controls)
    }
    fn owner(&self) -> Option<Owner> {
        self.drag.map(|d| d.0)
    }
    fn near_item(&self, p: Point) -> bool {
        self.nearest(p).is_some()
    }
    fn is_locked(&self) -> bool {
        self.locked
    }
    fn toggle_lock(&mut self) {
        self.locked = !self.locked;
        if self.locked {
            self.finish(false);
            self.controls.hands = Default::default();
            self.controls.keyboard = None;
            self.falling.clear();
        }
    }
    fn shortcut(&mut self) {
        if !self.locked {
            self.toggle()
        }
    }
    fn begin(&mut self, owner: Owner, p: Point) {
        if self.locked || self.drag.is_some() {
            return;
        }
        let (switch, w) = self.scene.switch();
        let drag =
            if (switch.x - p.x).abs() < w * 0.5 + 8. && (switch.y - p.y).abs() < w * 0.77 + 8. {
                if matches!(owner, Owner::Hand(_)) {
                    if !on_switch(&self.scene, p) {
                        return;
                    }
                    Drag::Arming {
                        start: self.time,
                        last: self.time,
                    }
                } else {
                    Drag::Switch(p.y, 0.)
                }
            } else if let Some(i) = self.nearest(p) {
                let lane = &mut self.lanes[i];
                lane.taken = true;
                let item = Item {
                    p,
                    alpha: 1.,
                    ..lane.item
                };
                Drag::Ornament(item, None, Some(i))
            } else if let Some(i) = self.hanging.iter().rposition(|h| {
                self.body.as_ref().is_some_and(|body| {
                    let reach = self.scene.radius() * h.item.scale;
                    if h.item.style >= TINSEL {
                        h.wrap(body, &self.scene, self.yaw)
                            .any(|(q, depth)| depth >= 0. && q.dist(p) < reach * 0.7 + 6.)
                    } else {
                        !h.item.back && h.item.p.dist(p) < reach + 14.
                    }
                })
            }) {
                let old = self.hanging.remove(i);
                Drag::Ornament(Item { p, ..old.item }, Some(old), None)
            } else {
                Drag::Turn(p.x)
            };
        self.drag = Some((owner, drag));
    }

    fn motion(&mut self, owner: Owner, p: Point) {
        if self.locked {
            return;
        }
        let Some((who, drag)) = self.drag else { return };
        if who != owner {
            return;
        }
        let next = match drag {
            Drag::Turn(x) => {
                if matches!(owner, Owner::Hand(_)) && self.nearest(p).is_some() {
                    self.drag = None;
                    self.begin(owner, p);
                    return;
                }
                self.yaw += (p.x - x) * 5. / self.scene.short();
                Drag::Turn(p.x)
            }
            // Only fresh, closed-hand observations count towards the hold.
            Drag::Arming { start, last } => {
                if !on_switch(&self.scene, p) || self.time - last > 0.18 {
                    self.finish(false);
                    return;
                }
                if self.time - start >= HOLD {
                    self.toggle();
                    Drag::Toggled
                } else {
                    Drag::Arming {
                        start,
                        last: self.time,
                    }
                }
            }
            Drag::Toggled => Drag::Toggled,
            Drag::Switch(start, _) => Drag::Switch(start, p.y - start),
            Drag::Ornament(item, old, lane) => Drag::Ornament(Item { p, ..item }, old, lane),
        };
        self.drag = Some((owner, next));
    }

    fn finish(&mut self, drop: bool) {
        let Some((_, drag)) = self.drag.take() else {
            return;
        };
        if !drop {
            match drag {
                Drag::Ornament(_, Some(old), _) => self.hanging.push(old),
                Drag::Ornament(_, _, Some(i)) => self.lanes[i].taken = false,
                _ => {}
            }
            return;
        }
        match drag {
            Drag::Switch(_, dy) => {
                if dy.abs() < 8. || (dy >= 18. && !self.dark) || (dy <= -18. && self.dark) {
                    self.toggle()
                }
            }
            Drag::Ornament(item, _, _) => {
                if let Some((anchor, pivot)) = self.snap(item) {
                    if self.hanging.len() == 64 {
                        self.hanging.remove(0);
                    }
                    self.hanging.push(Hanging {
                        item,
                        anchor,
                        pivot,
                        velocity: 0.,
                    });
                } else {
                    self.falling.push((item, 0.))
                }
            }
            _ => {}
        }
    }
}
