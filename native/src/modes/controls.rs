use super::*;
use crate::tracking::Detection;
use winit::{
    event::{ElementState, MouseButton, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Owner {
    Hand(usize),
    Mouse,
    Keyboard,
}
#[derive(Default)]
pub(super) struct Controls {
    pub hands: super::hands::Hands,
    pub mouse: Option<Point>,
    pub keyboard: Option<Point>,
    shift: bool,
}

pub(super) trait Interactive {
    fn parts(&mut self) -> (&Scene, &mut Controls);
    fn owner(&self) -> Option<Owner>;
    fn near_item(&self, p: Point) -> bool;
    fn is_locked(&self) -> bool {
        false
    }
    fn toggle_lock(&mut self) {}
    fn shortcut(&mut self);
    fn begin(&mut self, owner: Owner, p: Point);
    fn motion(&mut self, owner: Owner, p: Point);
    fn finish(&mut self, drop: bool);
    fn expire_hands(&mut self, dt: f32) {
        for i in 0..2 {
            let active = self.owner() == Some(Owner::Hand(i));
            let hand = &mut self.parts().1.hands.0[i];
            if let Some(h) = hand {
                h.age += dt;
                if h.age > if active { 0.62 } else { 0.28 } {
                    *hand = None;
                    if active {
                        self.finish(false)
                    }
                }
            }
        }
    }
    fn track(&mut self, det: &Detection) {
        if self.is_locked() {
            return;
        }
        let active = self.owner();
        let owner = match active {
            Some(Owner::Hand(i)) => Some(i),
            _ => None,
        };
        let (s, controls) = self.parts();
        // Keep observing hands during manual drags. A pinch already in progress
        // must not immediately pick up the item a mouse or keyboard just placed.
        let closed = controls.hands.0.map(|h| h.is_some_and(|v| v.closed));
        let updated = controls.hands.update(s, det, owner);
        if active.is_some() && owner.is_none() {
            return;
        }
        let hands = controls.hands.0;
        if let Some(i) = owner {
            if updated[i] {
                let h = hands[i].unwrap();
                if h.closed {
                    self.motion(Owner::Hand(i), h.point)
                } else if !h.opening {
                    self.finish(true)
                }
            }
        } else {
            let chosen = hands
                .into_iter()
                .enumerate()
                .filter_map(|(i, h)| h.filter(|p| p.closed && updated[i]).map(|p| (i, p.point)))
                .filter(|(i, p)| !closed[*i] || self.near_item(*p))
                .min_by_key(|(_, p)| !self.near_item(*p));
            if let Some((i, p)) = chosen {
                self.begin(Owner::Hand(i), p)
            }
        }
    }
    fn manual(&mut self, owner: Owner, p: Point) {
        if matches!(self.owner(), Some(Owner::Hand(_))) {
            self.finish(false)
        }
        self.begin(owner, p)
    }
    // Returns true only for the preview's diagnostics button.
    fn handle_event(&mut self, event: &WindowEvent, size: (u32, u32)) -> bool {
        let locked = self.is_locked();
        let (s, control) = self.parts();
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y, w, h) = crate::gpu::viewport(size.0 as f32, size.1 as f32, s.w / s.h);
                if w <= 0. || h <= 0. {
                    return false;
                }
                let p = Point::new(
                    (position.x as f32 - x) * s.w / w,
                    (position.y as f32 - y) * s.h / h,
                );
                control.mouse = Some(p);
                if !locked {
                    self.motion(Owner::Mouse, p);
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                if *state == ElementState::Pressed {
                    if let Some(p) = control.mouse {
                        if p.dist(s.debug_button()) < 24. {
                            return true;
                        }
                        if !locked && p.x >= 0. && p.y >= 0. && p.x <= s.w && p.y <= s.h {
                            self.manual(Owner::Mouse, p)
                        }
                    }
                } else if !locked && self.owner() == Some(Owner::Mouse) {
                    self.finish(true)
                }
            }
            WindowEvent::Focused(false) => {
                control.shift = false;
                self.finish(false);
            }
            WindowEvent::ModifiersChanged(m) => control.shift = m.state().shift_key(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let PhysicalKey::Code(key) = event.physical_key else {
                    return false;
                };
                if key == KeyCode::KeyL && !event.repeat {
                    self.toggle_lock();
                    return false;
                }
                if locked {
                    return false;
                }
                let step = if control.shift { 5. } else { 16. };
                let mut p = control.keyboard.unwrap_or(Point::new(s.w * 0.5, s.h * 0.5));
                match key {
                    KeyCode::ArrowLeft => p.x -= step,
                    KeyCode::ArrowRight => p.x += step,
                    KeyCode::ArrowUp => p.y -= step,
                    KeyCode::ArrowDown => p.y += step,
                    KeyCode::KeyT if !event.repeat => {
                        self.shortcut();
                        return false;
                    }
                    KeyCode::Space if !event.repeat => {
                        control.keyboard = Some(p);
                        if self.owner() == Some(Owner::Keyboard) {
                            self.finish(true)
                        } else {
                            self.manual(Owner::Keyboard, p)
                        }

                        return false;
                    }
                    _ => return false,
                }
                p.x = p.x.clamp(0., s.w);
                p.y = p.y.clamp(0., s.h);
                control.keyboard = Some(p);
                self.motion(Owner::Keyboard, p);
            }
            _ => {}
        }
        false
    }
}
