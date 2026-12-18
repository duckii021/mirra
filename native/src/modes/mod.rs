mod controls;
mod fog;
pub(crate) mod reaction;
pub(crate) use fog::{Blur, Settings};
pub(crate) use reaction::Baseline;
mod hands;
mod renderer;
mod snowman;
mod tinsel;
mod tree;
use crate::{pipeline::Pipeline, tracking::Kind};
use controls::{Controls, Interactive, Owner};
pub use renderer::Renderer;
use std::time::Instant;
use tinsel::Tinsel;
use winit::event::WindowEvent;

#[derive(Clone, Copy)]
pub enum Mode {
    Reaction,
    Fog,
    ChristmasTree,
    Snowman,
}
impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Reaction => "reaction",
            Self::Fog => "fog_mirror",
            Self::ChristmasTree => "christmas_tree",
            Self::Snowman => "snowman",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Reaction => "Reaction",
            Self::Fog => "Fog Mirror",
            Self::ChristmasTree => "Christmas Tree",
            Self::Snowman => "Snowman",
        }
    }
    pub fn atlas(self) -> &'static [u8] {
        match self {
            Self::Reaction | Self::Fog => &[],
            Self::ChristmasTree => include_bytes!("tree/atlas.png"),
            Self::Snowman => include_bytes!("snowman/atlas.png"),
        }
    }
    pub fn tracking(self) -> Vec<Kind> {
        match self {
            Self::Fog => vec![Kind::Hands],
            Self::Reaction | Self::Snowman => vec![Kind::Hands, Kind::Pose, Kind::Face],
            Self::ChristmasTree => vec![Kind::Hands, Kind::Pose, Kind::Mask],
        }
    }
    pub fn create(self, c: &crate::Config) -> Box<dyn Effect> {
        let (size, flip) = (c.size, c.flip);
        match self {
            Self::Reaction => Box::new(reaction::Reaction::new(c)),
            Self::Fog => Box::new(fog::Fog::new(c)),
            Self::ChristmasTree => Box::new(tree::Tree::new(size, flip)),
            Self::Snowman => Box::new(snowman::Snowman::new(size, flip)),
        }
    }
}
pub trait Effect {
    fn command(&mut self, _line: &str) {}
    fn done(&self) -> bool {
        false
    }
    fn locked(&self) -> bool {
        false
    }
    fn shortcut_active(&self) -> Option<bool> {
        None
    }
    fn set_debug(&mut self, _enabled: bool) {}
    fn take_snapshot(&mut self) -> Option<Snapshot> {
        None
    }
    fn title(&self) -> Option<String> {
        None
    }
    fn tick(&mut self, pipeline: &Pipeline, aspect: f32) -> &Scene;
    fn diagnostics(&self) -> serde_json::Value;
    fn reset_tracking(&mut self);
    fn event(&mut self, event: &WindowEvent, size: (u32, u32)) -> bool;
}
const MASK_W: usize = 256;
const MASK_H: usize = 144;
const LIGHT_W: usize = MASK_W / 2;
const LIGHT_H: usize = MASK_H / 2;
const WHITE: [f32; 3] = [1.; 3];
const GOLD: [f32; 3] = [1., 0.69, 0.22];

#[derive(Clone, Copy, Default, Debug)]
struct Point {
    x: f32,
    y: f32,
}
impl Point {
    fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    fn dist(self, b: Point) -> f32 {
        (self.x - b.x).hypot(self.y - b.y)
    }
    fn mix(self, b: Point, t: f32) -> Point {
        Point::new(self.x + (b.x - self.x) * t, self.y + (b.y - self.y) * t)
    }
}

pub(crate) struct Snapshot {
    pub session: String,
    pub id: String,
    pub path: std::path::PathBuf,
}

// Pixel coordinates throughout. Preview and Unity share everything before split.
pub struct Scene {
    w: f32,
    h: f32,
    flip: bool,
    aspect: f32,
    time: f32,
    light: Vec<u8>,
    picture: Option<image::RgbaImage>,
    pub(crate) fog: Option<fog::Layer>,
    mask: Vec<u8>,
    changed: bool,
    mask_window: Option<(Point, f32)>,
    sprites: Vec<[f32; 18]>,
    split: u32,
}
impl Scene {
    fn new((w, h): (u32, u32), flip: bool) -> Self {
        Self {
            w: w as f32,
            h: h as f32,
            flip,
            aspect: 1.,
            time: 0.,
            light: Vec::new(),
            picture: None,
            fog: None,
            mask_window: None,
            mask: vec![0; MASK_W * MASK_H],
            changed: false,
            sprites: Vec::with_capacity(4096),
            split: 0,
        }
    }
    fn short(&self) -> f32 {
        self.w.min(self.h)
    }
    fn viewport(&self) -> (f32, f32, f32, f32) {
        crate::gpu::viewport(self.w, self.h, self.w / self.h * self.aspect)
    }
    fn map(&self, [x, y, _]: [f32; 3]) -> Point {
        let (left, top, w, h) = self.viewport();
        Point::new(left + w * if self.flip { 1. - x } else { x }, top + h * y)
    }
    fn debug_button(&self) -> Point {
        Point::new(self.w - 31., 31.)
    }
}

const RECT: i32 = -1;
const DOT: i32 = -2;
const GLOW: i32 = -3;
const RING: i32 = -4;
const DEBUG: i32 = -5;

impl Scene {
    fn sprite(
        &mut self,
        tile: i32,
        p: Point,
        size: (f32, f32),
        angle: f32,
        color: [f32; 4],
        back: bool,
    ) {
        let (sin, cos) = angle.sin_cos();
        let [r, g, b, a] = color;
        let (sx, sy, ox, oy) = if let Some((p, extent)) = self.mask_window {
            (
                self.w / extent,
                self.h / extent,
                0.5 - p.x / extent,
                0.5 - p.y / extent,
            )
        } else {
            let sx = (1. / self.aspect).max(1.);
            let sy = self.aspect.max(1.);
            (sx, sy, (1. - sx) * 0.5, (1. - sy) * 0.5)
        };
        self.sprites.push([
            p.x,
            p.y,
            size.0,
            size.1,
            cos,
            sin,
            tile as f32,
            if back { 1. } else { 0. },
            r,
            g,
            b,
            a,
            self.w,
            self.h,
            sx,
            sy,
            ox,
            oy,
        ]);
    }
    fn circle(&mut self, tile: i32, p: Point, d: f32, rgb: [f32; 3], alpha: f32, back: bool) {
        self.sprite(tile, p, (d, d), 0., [rgb[0], rgb[1], rgb[2], alpha], back)
    }
    fn line(&mut self, a: Point, b: Point, width: f32, rgb: [f32; 3], back: bool) {
        self.sprite(
            RECT,
            a.mix(b, 0.5),
            (a.dist(b) + width * 0.65, width),
            (b.y - a.y).atan2(b.x - a.x),
            [rgb[0], rgb[1], rgb[2], 1.],
            back,
        )
    }
}
