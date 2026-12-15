use super::*;
use std::f32::consts::TAU;

pub(super) const NIGHT: i32 = -6;

// The wave follows height, not the number of bulbs detected on a given frame.
pub(super) fn power(seconds: f32, index: usize, height: f32) -> f32 {
    let t = ((seconds - 0.08 - index as f32 * 0.00625) / 0.095).clamp(0., 1.);
    let wave = (0.5 + 0.5 * (TAU * (height * 1.45 - seconds * 0.48)).cos()).powi(2);
    let phase = tinsel::noise(index + 1) * TAU;
    let flicker = 0.5 + 0.5 * (seconds * 3.65 + phase).sin();
    t * t * (3. - 2. * t) * (0.42 + 0.41 * wave + 0.17 * flicker)
}

impl Scene {
    pub(super) fn behind_person(&self, p: Point) -> bool {
        let (l, t, w, h) = self.viewport();
        let x = (p.x - l) / w;
        let y = (p.y - t) / h;
        (0.0..1.).contains(&x)
            && (0.0..1.).contains(&y)
            && self.mask[(y * MASK_H as f32) as usize * MASK_W + (x * MASK_W as f32) as usize]
                >= 128
    }

    // Combine overlapping pools of reflected light at half mask resolution. No
    // full-frame CPU image or GPU readback is needed for the night pass.
    pub(super) fn spill(&mut self, p: Point, radius: f32, strength: f32) {
        let sx = LIGHT_W as f32 / self.w;
        let sy = LIGHT_H as f32 / self.h;
        let (cx, cy) = (p.x * sx - 0.5, p.y * sy - 0.5);
        let (rx, ry) = (radius * sx, radius * sy);
        let x0 = ((cx - rx) as usize).min(LIGHT_W);
        let x1 = ((cx + rx + 1.) as usize).min(LIGHT_W);
        for y in (cy - ry) as usize..((cy + ry + 1.) as usize).min(LIGHT_H) {
            let line = 1. - ((y as f32 - cy) / ry).powi(2);
            if line <= 0. {
                continue;
            }
            let row = &mut self.light[y * LIGHT_W..][x0..x1];
            for (i, px) in row.iter_mut().enumerate() {
                let k = (line - (((x0 + i) as f32 - cx) / rx).powi(2)).max(0.);
                // Retain a soft outer tail so faces between two runs still catch light.
                let light = strength * (0.74 * k.powi(4) + 0.26 * k.powi(2));
                *px += ((255 - *px) as f32 * light + 0.5) as u8;
            }
        }
    }
}
