use super::*;
use crate::tracking::Detection;
pub const POSES: [&str; 14] = [
    "time_out",
    "heart",
    "cover_nose",
    "crashing_out",
    "dance",
    "nose_closed",
    "flirty",
    "hand_up",
    "tongue_out",
    "open_mouth",
    "disgusted",
    "talking_to_wall",
    "suspicious",
    "spin",
];
pub const ARM: [usize; 14] = [3, 3, 3, 4, 6, 3, 3, 3, 5, 4, 5, 12, 8, 15];

pub struct Face {
    pub center: Point,
    pub w: f32,
    pub h: f32,
    pub turn: f32,
    pub nose: Point,
    top: Point,
    mouth: Point,
    eye: f32,
}
impl Face {
    pub fn read(s: &Scene, d: &Detection) -> Option<Self> {
        let p = d.landmarks.first()?;
        if p.len() < 455 {
            return None;
        }
        let get = |i| s.map(p[i]);
        let mut lo = Point::new(s.w, s.h);
        let mut hi = Point::default();
        for &v in p {
            let a = s.map(v);
            lo.x = lo.x.min(a.x);
            lo.y = lo.y.min(a.y);
            hi.x = hi.x.max(a.x);
            hi.y = hi.y.max(a.y);
        }
        let left = get(234).x.min(get(454).x);
        let turn = (get(1).x - left) / (get(234).x - get(454).x).abs().max(0.001) - 0.5;
        Some(Self {
            center: lo.mix(hi, 0.5),
            w: (hi.x - lo.x).max(1.),
            h: hi.y - lo.y,
            turn,
            nose: get(1),
            top: get(10),
            mouth: get(13).mix(get(14), 0.5),
            eye: (get(33).y + get(263).y) * 0.5,
        })
    }
}

pub struct Hand {
    pub palm: Point,
    wrist: Point,
    knuckle: Point,
    thumb: Point,
    index: Point,
    middle: Point,
    dx: f32,
    dy: f32,
    open: bool,
    pub in_view: bool,
}
impl Hand {
    pub fn horizontal(&self, ratio: f32) -> bool {
        self.dx.abs() > ratio * self.dy.abs()
    }
    pub fn vertical(&self, ratio: f32) -> bool {
        self.dy.abs() > ratio * self.dx.abs()
    }
    pub fn read(s: &Scene, p: &[[f32; 3]]) -> Option<Self> {
        if p.len() != 21 || !p.iter().flatten().all(|v| v.is_finite()) {
            return None;
        }
        let q = |i| s.map(p[i]);
        let mut palm = Point::default();
        for i in [0, 5, 9, 13, 17] {
            palm.x += q(i).x * 0.2;
            palm.y += q(i).y * 0.2;
        }
        let wrist = q(0);
        let knuckle = q(9);
        let dx = knuckle.x - wrist.x;
        let dy = knuckle.y - wrist.y;
        let open = [8, 12, 16, 20]
            .iter()
            .filter(|&&i| wrist.dist(q(i)) > 1.2 * wrist.dist(q(i - 2)))
            .count()
            >= 3;
        let in_view = palm.y < s.h * 0.93 && palm.x > s.w * 0.02 && palm.x < s.w * 0.98;
        Some(Self {
            palm,
            wrist,
            knuckle,
            thumb: q(4),
            index: q(8),
            middle: q(12),
            dx,
            dy,
            open,
            in_view,
        })
    }
}

fn point_seg_dist(p: Point, a: Point, b: Point) -> f32 {
    let vx = b.x - a.x;
    let vy = b.y - a.y;
    let len2 = vx * vx + vy * vy;
    if len2 <= 1e-6 {
        return p.dist(a);
    }
    let t = (((p.x - a.x) * vx + (p.y - a.y) * vy) / len2).clamp(0., 1.);
    p.dist(Point::new(a.x + t * vx, a.y + t * vy))
}

fn orient(a: Point, b: Point, c: Point) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn on_box(a: Point, b: Point, p: Point) -> bool {
    p.x >= a.x.min(b.x) - 1e-3
        && p.x <= a.x.max(b.x) + 1e-3
        && p.y >= a.y.min(b.y) - 1e-3
        && p.y <= a.y.max(b.y) + 1e-3
}

fn seg_dist(a0: Point, a1: Point, b0: Point, b1: Point) -> f32 {
    let o1 = orient(a0, a1, b0);
    let o2 = orient(a0, a1, b1);
    let o3 = orient(b0, b1, a0);
    let o4 = orient(b0, b1, a1);
    if ((o1 > 0. && o2 < 0.) || (o1 < 0. && o2 > 0.))
        && ((o3 > 0. && o4 < 0.) || (o3 < 0. && o4 > 0.))
    {
        return 0.;
    }
    if (o1.abs() <= 1e-3 && on_box(a0, a1, b0))
        || (o2.abs() <= 1e-3 && on_box(a0, a1, b1))
        || (o3.abs() <= 1e-3 && on_box(b0, b1, a0))
        || (o4.abs() <= 1e-3 && on_box(b0, b1, a1))
    {
        return 0.;
    }
    point_seg_dist(a0, b0, b1)
        .min(point_seg_dist(a1, b0, b1))
        .min(point_seg_dist(b0, a0, a1))
        .min(point_seg_dist(b1, a0, a1))
}

fn is_time_out(top: &Hand, under: &Hand, fw: f32, active: bool) -> bool {
    let ratio = if active { 1.05 } else { 1.3 };
    if !top.horizontal(ratio) || !under.vertical(ratio) {
        return false;
    }
    let denom = (top.dx.hypot(top.dy) * under.dx.hypot(under.dy)).max(1e-5);
    if (top.dx * under.dx + top.dy * under.dy).abs() / denom > if active { 0.62 } else { 0.50 } {
        return false;
    }
    if top.palm.y > under.palm.y + (if active { 0.45 } else { 0.30 }) * fw {
        return false;
    }
    let top_tip = if top.wrist.dist(top.middle) >= top.wrist.dist(top.knuckle) {
        top.middle
    } else {
        top.knuckle
    };
    let under_tip = if under.wrist.dist(under.middle) >= under.wrist.dist(under.knuckle) {
        under.middle
    } else {
        under.knuckle
    };
    seg_dist(top.wrist, top_tip, under.wrist, under_tip).min(top.palm.dist(under.middle))
        < (if active { 0.78 } else { 0.62 }) * fw
}

#[derive(Clone, Copy, Default)]
pub struct Context {
    pub face_w: f32,
    pub shown: Option<usize>,
    pub timeout_palms: Option<[Point; 2]>,
}

// Score only the inner lip polygon in the RGB frame that produced these landmarks.
pub(crate) fn tongue(d: &Detection, rgb: &[u8], w: usize, h: usize) -> f32 {
    let Some(p) = d.landmarks.first().filter(|p| p.len() > 415) else {
        return 0.;
    };
    if d.scores.get("jawOpen").copied().unwrap_or_default() < 0.18 {
        return 0.;
    }
    let poly = [
        78, 95, 88, 178, 87, 14, 317, 402, 318, 324, 308, 415, 310, 311, 312, 13, 82, 81, 80, 191,
    ]
    .map(|i| Point::new(p[i][0] * w as f32, p[i][1] * h as f32));
    let top = poly.iter().map(|v| v.y as usize).min().unwrap().min(h);
    let bottom = poly.iter().map(|v| v.y as usize).max().unwrap().min(h);
    if bottom <= top + 4 {
        return 0.;
    }
    let pad = ((bottom - top) as f32 * 0.075).max(1.) as usize;
    let mut pink = 0;
    let mut n = 0;
    for y in top + pad..bottom - pad {
        let mut lo = w;
        let mut hi = 0;
        let mut a = poly[19];
        for b in poly {
            let row = y as f32 + 0.5;
            if (a.y > row) != (b.y > row) {
                let x = (a.x + (row - a.y) * (b.x - a.x) / (b.y - a.y)) as usize;
                lo = lo.min(x);
                hi = hi.max(x.min(w));
            }
            a = b;
        }
        for x in lo + pad..hi.saturating_sub(pad) {
            let i = 3 * (y * w + x);
            let (r, g, b) = (rgb[i] as f32, rgb[i + 1] as f32, rgb[i + 2] as f32);
            let delta = r - g.min(b);
            if r > 110.
                && r >= g.max(b)
                && delta * 255. > 70. * r
                && g - b < 0.4 * delta
                && b - g < 0.667 * delta
            {
                pink += 1;
            }
            n += 1;
        }
    }
    if n >= 10 {
        pink as f32 / n as f32
    } else {
        0.
    }
}

pub fn decide(
    face: Option<&Face>,
    hands: &[Hand],
    body: &Detection,
    d: &Detection,
    base: &Baseline,
    energy: f32,
    ctx: Context,
) -> Option<usize> {
    let fw = face.map_or(ctx.face_w.max(1.), |f| f.w);
    let near = |a: Point, b: Point, k: f32| a.dist(b) < k * fw;
    if let [a, b, ..] = hands {
        for (top, under) in [(a, b), (b, a)] {
            if is_time_out(top, under, fw, ctx.shown == Some(0)) {
                return Some(0);
            }
        }
        if near(a.index, b.index, 0.3)
            && near(a.thumb, b.thumb, 0.3)
            && a.index.y + b.index.y < a.thumb.y + b.thumb.y
        {
            return Some(1);
        }
    } else if ctx.shown == Some(0) && hands.len() == 1 && energy < 0.03 {
        if let Some(palms) = ctx.timeout_palms {
            let h = &hands[0];
            if h.in_view
                && (h.horizontal(1.0) || h.vertical(1.0))
                && palms.iter().any(|p| h.palm.dist(*p) < 0.28 * fw)
            {
                return Some(0);
            }
        }
    }
    let talking_to_wall = !hands.is_empty()
        && hands.iter().any(|h| h.in_view)
        && (ctx.shown == Some(11) || energy > 0.042);
    let Some(f) = face else {
        if hands.is_empty() && !body.visible {
            return Some(13);
        }
        if talking_to_wall {
            return Some(11);
        }
        return None;
    };
    let raw = |n: &str| d.scores.get(n).copied().unwrap_or(0.);
    let z = |n: &str| base.z(n, raw(n));
    let pair = |key: &str| {
        let l = format!("{key}Left");
        let r = format!("{key}Right");
        ((raw(&l) + raw(&r)) * 0.5, (z(&l) + z(&r)) * 0.5)
    };
    let jaw = raw("jawOpen");
    let scream = jaw >= 0.18 && z("jawOpen") >= 3.5;
    if let [a, b, ..] = hands {
        if near(a.palm, f.mouth, 0.6) && near(b.palm, f.mouth, 0.6) {
            return Some(2);
        }
        if scream
            && hands.iter().all(|h| {
                h.palm.y < f.eye
                    && (h.palm.x - f.nose.x).abs() < 1.1 * f.w
                    && h.palm.y > f.top.y - 0.8 * f.h
            })
        {
            return Some(3);
        }
    }
    if body.visible
        && body
            .landmarks
            .first()
            .is_some_and(|p| p.len() > 14 && p[13][1].max(p[14][1]) < (p[11][1] + p[12][1]) * 0.5)
        && hands
            .iter()
            .all(|h| (h.palm.x - f.nose.x).abs() < 1.3 * f.w && h.palm.y < f.eye + 0.3 * f.h)
    {
        return Some(if scream { 3 } else { 4 });
    }
    for h in hands {
        if near(h.thumb, f.nose, 0.35) && near(h.index, f.nose, 0.35) && near(h.thumb, h.index, 0.3)
        {
            return Some(5);
        }
        if near(h.index, f.mouth, 0.22) && !near(h.palm, f.mouth, 0.3) {
            return Some(6);
        }
        if hands.len() == 1
            && (ctx.shown != Some(11) || energy <= 0.035)
            && h.open
            && h.palm.y < f.nose.y
            && (h.palm.x - f.nose.x).abs() > 0.8 * f.w
        {
            return Some(7);
        }
    }
    if scream && d.tongue > 0.5 && !hands.iter().any(|h| near(h.palm, f.mouth, 0.7)) {
        return Some(8);
    }
    if jaw >= 0.3 && z("jawOpen") >= 6. {
        return Some(9);
    }
    let sneer = pair("noseSneer");
    let disgust = 2. * sneer.1.min(8.)
        + ["browDown", "mouthFrown", "mouthUpperUp"]
            .iter()
            .map(|n| pair(n).1.min(8.))
            .sum::<f32>();
    if (sneer.0 >= 0.06 && sneer.1 >= 4.5) || disgust >= 14. {
        return Some(10);
    }
    if talking_to_wall {
        return Some(11);
    }
    let (a, b) = (pair("eyeBlink"), pair("eyeSquint"));
    ((f.turn - base.turn()).abs() > 0.15 && a.0.max(b.0) >= 0.18 && a.1.max(b.1) >= 4.)
        .then_some(12)
}
