use crate::{
    camera,
    tracking::{Detection, Detector, Kind, Runtime},
    Config, PERIOD,
};
use anyhow::{ensure, Context, Result};
use serde_json::json;
use std::{
    sync::{atomic::Ordering, Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub struct Frame {
    pub id: u64,
    pub stamp: Instant,
    pub bgra: Vec<u8>,
    pub pixel_aspect: (u32, u32),
}
#[derive(Default)]
struct Latest {
    frame: Option<Arc<Frame>>,
    error: Option<String>,
    stop: bool,
    recovering: bool,
}
#[derive(Default)]
struct Shared {
    latest: Mutex<Latest>,
    wake: Condvar,
}
impl Shared {
    fn publish(&self, frame: Arc<Frame>) {
        let mut state = self.latest.lock().unwrap();
        state.frame = Some(frame);
        state.recovering = false;
        drop(state);
        self.wake.notify_all();
    }
    fn wait(&self, min_id: u64) -> Option<Arc<Frame>> {
        let mut state = self.latest.lock().unwrap();
        while !state.stop && state.frame.as_ref().is_none_or(|f| f.id < min_id) {
            state = self.wake.wait(state).unwrap();
        }
        if state.stop {
            None
        } else {
            state.frame.clone()
        }
    }
}

#[derive(Default)]
struct Sample {
    frame: u64,
    runs: u64,
    time_ms: f64,
    result: Arc<Detection>,
}
pub struct Pipeline {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
    samples: Vec<(Kind, Arc<Mutex<Sample>>)>,
}
impl Pipeline {
    pub fn start(config: &Config) -> Result<Self> {
        let mut pipeline = Self {
            shared: Arc::default(),
            threads: vec![],
            samples: vec![],
        };
        let size = config.size;
        if !config.tracking.is_empty() {
            let rt = Runtime::load()?;
            let expressions = matches!(config.mode, Some(crate::modes::Mode::Reaction));
            for &kind in &config.tracking {
                let rt = rt.clone();
                let latest = Arc::new(Mutex::new(Sample::default()));
                pipeline.samples.push((kind, latest.clone()));
                pipeline.spawn(move |shared| {
                    let det = Detector::new(rt, kind, expressions)
                        .with_context(|| format!("Loading {kind:?}"))?;
                    let start = Instant::now();
                    let mut next = 1;
                    let mut rgb = vec![];
                    let mut timestamp = 0;
                    while let Some(frame) = shared.wait(next) {
                        let before = Instant::now();
                        let id = frame.id;
                        next = id + 2;
                        timestamp = (frame.stamp.saturating_duration_since(start).as_millis()
                            as i64)
                            .max(timestamp + 1);
                        let (w, h) = downsample(&frame.bgra, size, &mut rgb);
                        drop(frame);
                        let mut result = det.run(&rgb, w, h, timestamp)?;
                        if expressions && kind == Kind::Face {
                            result.tongue = crate::modes::reaction::tongue(
                                &result, &rgb, w as usize, h as usize,
                            );
                        }
                        let mut sample = latest.lock().unwrap();
                        *sample = Sample {
                            frame: id,
                            runs: sample.runs + 1,
                            time_ms: before.elapsed().as_secs_f64() * 1000.,
                            result: Arc::new(result),
                        };
                    }
                    Ok(())
                });
            }
        }
        let config = config.clone();
        pipeline.spawn(move |shared| capture(shared, &config));
        Ok(pipeline)
    }
    fn spawn(&mut self, job: impl FnOnce(&Shared) -> Result<()> + Send + 'static) {
        let shared = self.shared.clone();
        self.threads.push(thread::spawn(move || {
            if let Err(e) = job(&shared) {
                shared.latest.lock().unwrap().error = Some(format!("{e:#}"));
            }
        }));
    }
    pub fn latest(&self) -> Result<Option<Arc<Frame>>> {
        let state = self.shared.latest.lock().unwrap();
        if let Some(e) = &state.error {
            anyhow::bail!("{e}")
        }
        ensure!(
            !self.threads.iter().any(|h| h.is_finished()),
            "Worker stopped unexpectedly"
        );
        Ok(state.frame.clone())
    }
    pub fn recovering(&self) -> bool {
        self.shared.latest.lock().unwrap().recovering
    }
    pub fn detections(&self) -> impl Iterator<Item = (Kind, u64, Arc<Detection>)> + '_ {
        self.samples.iter().map(|(kind, slot)| {
            let s = slot.lock().unwrap();
            (*kind, s.frame, s.result.clone())
        })
    }
    pub fn diagnostics(&self) -> serde_json::Value {
        let mut out = json!({});
        for (kind, slot) in &self.samples {
            let s = slot.lock().unwrap();
            out[kind.name()] = json!({"id":s.frame,"runs":s.runs,"ms":s.time_ms,
                "count":s.result.landmarks.len(),"points":s.result.landmarks.first().map(Vec::len),
                "mask":s.result.mask.as_ref().map(|(w,h,_)|[w,h])});
        }
        out
    }
}
impl Drop for Pipeline {
    fn drop(&mut self) {
        self.shared.latest.lock().unwrap().stop = true;
        self.shared.wake.notify_all();
        // A disconnected USB device can block inside synchronous ReadSample.
        let deadline = Instant::now() + Duration::from_secs(2);
        for thread in self.threads.drain(..) {
            while !thread.is_finished() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(5));
            }
            if thread.is_finished() {
                let _ = thread.join();
            } else {
                eprintln!("Worker shutdown timeout");
            }
        }
    }
}
fn downsample(bgra: &[u8], (width, height): (u32, u32), out: &mut Vec<u8>) -> (i32, i32) {
    let w = width.min(640);
    let h = (height * w / width).max(1);
    out.clear();
    out.reserve((w * h * 3) as usize);
    if width >= w * 2 && height >= h * 2 {
        let stride = width as usize * 4;
        for y in 0..h {
            let row0 = (y * height / h) as usize * stride;
            let row1 = row0 + stride;
            for x in 0..w {
                let col = (x * width / w) as usize * 4;
                let (a, b, c, d) = (row0 + col, row0 + col + 4, row1 + col, row1 + col + 4);
                let avg = |k: usize| {
                    ((bgra[a + k] as u16
                        + bgra[b + k] as u16
                        + bgra[c + k] as u16
                        + bgra[d + k] as u16
                        + 2)
                        >> 2) as u8
                };
                out.extend_from_slice(&[avg(2), avg(1), avg(0)]);
            }
        }
    } else {
        for y in 0..h {
            let row = (y * height / h) * width;
            for x in 0..w {
                let i = ((row + x * width / w) * 4) as usize;
                out.extend_from_slice(&[bgra[i + 2], bgra[i + 1], bgra[i]]);
            }
        }
    }
    (w as i32, h as i32)
}
fn fit_image(source: image::DynamicImage, (w, h): (u32, u32)) -> Vec<u8> {
    let mut input = source
        .resize(w, h, image::imageops::FilterType::Triangle)
        .into_rgba8();
    for p in input.pixels_mut() {
        p.0.swap(0, 2);
    }
    let mut output = image::RgbaImage::new(w, h);
    image::imageops::replace(
        &mut output,
        &input,
        ((w - input.width()) / 2).into(),
        ((h - input.height()) / 2).into(),
    );
    output.into_raw()
}
fn capture(shared: &Shared, config: &Config) -> Result<()> {
    let (w, h) = config.size;
    let mut session = None;
    let mut link = String::new();
    let mut cam = None;
    let mut image = None;
    if let Some(path) = &config.image {
        image = Some(fit_image(image::open(path)?, config.size));
    } else {
        let active = camera::Session::start()?;
        let devices = active.devices()?;
        let device = devices
            .get(config.camera)
            .with_context(|| format!("Unknown camera {}. Use --list", config.camera))?;
        link = camera::identity(device)?;
        cam = Some(camera::Camera::open(device, config.size)?);
        session = Some(active);
    }
    let mut pool: Vec<Arc<Frame>> = vec![];
    let mut deadline = Instant::now();
    let mut id = 0;
    let mut last_frame = Instant::now();
    let mut recovering = false;
    while !shared.latest.lock().unwrap().stop {
        if let Some(session) = &session {
            if cam.is_none() {
                let state = shared.latest.lock().unwrap();
                let (state, _) = shared
                    .wake
                    .wait_timeout_while(state, Duration::from_secs(1), |s| !s.stop)
                    .unwrap();
                if state.stop {
                    break;
                }
                drop(state);
                // Never switch to another camera if Windows renumbers devices.
                let Ok(devices) = session.devices() else {
                    continue;
                };
                let Some(device) = devices
                    .iter()
                    .find(|d| camera::identity(d).is_ok_and(|id| id.eq_ignore_ascii_case(&link)))
                else {
                    continue;
                };
                let Ok(reopened) = camera::Camera::open(device, config.size) else {
                    continue;
                };
                cam = Some(reopened);
                last_frame = Instant::now();
            }
        }
        // Capture, render and inference may hold different frames. Reuse a slot
        // only after all readers have dropped their references.
        let index = pool
            .iter()
            .position(|f| Arc::strong_count(f) == 1)
            .unwrap_or_else(|| {
                pool.push(Arc::new(Frame {
                    id: 0,
                    pixel_aspect: cam.as_ref().map_or((1, 1), |cam| cam.pixel_aspect),
                    stamp: Instant::now(),
                    bgra: vec![0; (w * h * 4) as usize],
                }));
                pool.len() - 1
            });
        let frame = Arc::get_mut(&mut pool[index]).unwrap();
        if let Some(input) = &cam {
            frame.pixel_aspect = input.pixel_aspect;
            frame.bgra.resize((w * h * 4) as usize, 0);
            let read = if config.reopen.swap(false, Ordering::Relaxed) {
                Err(anyhow::anyhow!("Worker requested camera restart"))
            } else {
                input.read(&mut frame.bgra)
            };
            match read {
                Ok(true) => last_frame = Instant::now(),
                Ok(false) if last_frame.elapsed() < Duration::from_secs(2) => continue,
                failure => {
                    if !recovering {
                        recovering = true;
                        let mut state = shared.latest.lock().unwrap();
                        state.frame = None;
                        state.recovering = true;
                        drop(state);
                        let reason = failure
                            .err()
                            .map_or_else(|| "No samples".to_string(), |e| e.to_string());
                        crate::emit(json!({"type":"camera_disconnected","reason":reason}));
                    }
                    cam = None;
                    continue;
                }
            }
        } else if let Some(src) = &image {
            thread::sleep(deadline.saturating_duration_since(Instant::now()));
            deadline = (deadline + PERIOD).max(Instant::now());
            let shift = ((id as f64 / 15.).sin() * w as f64 * 0.05).round() as i32;
            slide(src, &mut frame.bgra, w as usize, shift);
        }
        id += 1;
        frame.id = id;
        frame.stamp = Instant::now();
        shared.publish(pool[index].clone());
        if recovering {
            recovering = false;
            crate::emit(json!({"type":"camera_reconnected","id":id,"width":w,"height":h}));
        }
    }
    Ok(())
}
fn slide(src: &[u8], out: &mut [u8], width: usize, shift: i32) {
    let n = shift.unsigned_abs() as usize * 4;
    let row = width * 4;
    for (s, d) in src.chunks_exact(row).zip(out.chunks_exact_mut(row)) {
        if shift >= 0 {
            d[n..].copy_from_slice(&s[..row - n]);
            for p in d[..n].as_chunks_mut::<4>().0 {
                p.copy_from_slice(&s[..4]);
            }
        } else {
            d[..row - n].copy_from_slice(&s[n..]);
            for p in d[row - n..].as_chunks_mut::<4>().0 {
                p.copy_from_slice(&s[row - 4..]);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovery_ends_on_a_new_frame() {
        let shared = Shared::default();
        shared.latest.lock().unwrap().recovering = true;
        shared.publish(Arc::new(Frame {
            id: 21,
            pixel_aspect: (1, 1),
            stamp: Instant::now(),
            bgra: vec![],
        }));
        assert!(!shared.latest.lock().unwrap().recovering);
        assert_eq!(shared.wait(21).unwrap().id, 21);
    }
    #[test]
    fn newest_wins() {
        let shared = Shared::default();
        for id in 1..=8 {
            shared.publish(Arc::new(Frame {
                id,
                pixel_aspect: (1, 1),
                stamp: Instant::now(),
                bgra: vec![],
            }));
        }
        assert_eq!(shared.wait(2).unwrap().id, 8);
    }
    #[test]
    fn fixture_fits_without_stretching() {
        let image = image::RgbaImage::from_pixel(4, 3, image::Rgba([3, 2, 1, 255]));
        let pixels = fit_image(image.into(), (16, 9));
        for row in pixels.as_chunks::<64>().0 {
            assert_eq!(&row[..8], &[0; 8]);
            assert_eq!(&row[8..56], &[1, 2, 3, 255].repeat(12));
            assert_eq!(&row[56..], &[0; 8]);
        }
    }
    #[test]
    fn rgb_and_motion() {
        let src = [1, 2, 3, 4, 5, 6, 7, 8];
        let mut dst = [0; 8];
        slide(&src, &mut dst, 2, -1);
        let mut rgb = vec![];
        assert_eq!(downsample(&dst, (2, 1), &mut rgb), (2, 1));
        assert_eq!(rgb, [7, 6, 5, 7, 6, 5]);
        slide(&src, &mut dst, 2, 1);
        assert_eq!(dst, [1, 2, 3, 4, 1, 2, 3, 4]);
    }
    #[test]
    fn downsample_averages_2x2_blocks_for_hd_frames() {
        let (w, h) = (1280usize, 720usize);
        let mut bgra = vec![0u8; w * h * 4];
        // Populate top-left 2x2 block with [0, 40, 80, 255] and [4, 44, 84, 255].
        for (x, y, px) in [
            (0usize, 0usize, [0u8, 40, 80, 255]),
            (1, 0, [4, 44, 84, 255]),
            (0, 1, [0, 40, 80, 255]),
            (1, 1, [4, 44, 84, 255]),
        ] {
            let i = (y * w + x) * 4;
            bgra[i..i + 4].copy_from_slice(&px);
        }
        let mut rgb = vec![];
        assert_eq!(
            downsample(&bgra, (w as u32, h as u32), &mut rgb),
            (640, 360)
        );
        assert_eq!(rgb.len(), 640 * 360 * 3);
        assert_eq!(&rgb[..3], &[82, 42, 2]);
    }
}
