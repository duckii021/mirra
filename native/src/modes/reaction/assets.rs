use super::*;
use image::{codecs::gif::GifDecoder, AnimationDecoder, RgbaImage};
use std::{
    collections::BTreeMap,
    io::BufReader,
    path::Path,
    sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError},
    time::Duration,
};

struct Picture {
    image: RgbaImage,
    delay: Duration,
}
fn decode(path: &Path, bytes: Arc<[u8]>, tx: &SyncSender<Picture>) -> anyhow::Result<()> {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gif"))
    {
        loop {
            let gif = GifDecoder::new(BufReader::new(std::io::Cursor::new(&*bytes)))?;
            let mut any = false;
            for f in gif.into_frames() {
                let f = f?;
                let (a, b) = f.delay().numer_denom_ms();
                let delay = Duration::from_millis((a / b.max(1)).max(10) as u64);
                let Some(image) = fit(f.into_buffer()) else {
                    continue;
                };
                if tx.send(Picture { image, delay }).is_err() {
                    return Ok(());
                }
                any = true;
            }
            anyhow::ensure!(any, "Empty GIF");
        }
    } else {
        let image = fit(image::load_from_memory(&bytes)?.into_rgba8())
            .ok_or_else(|| anyhow::anyhow!("Empty image"))?;
        let _ = tx.send(Picture {
            image,
            delay: Duration::ZERO,
        });
        Ok(())
    }
}
fn fit(image: RgbaImage) -> Option<RgbaImage> {
    if image.width() == 0 || image.height() == 0 {
        return None;
    }
    let fitted = if image.width().max(image.height()) <= 1024 {
        image
    } else {
        image::DynamicImage::ImageRgba8(image)
            .thumbnail(1024, 1024)
            .into_rgba8()
    };
    (fitted.width() > 0 && fitted.height() > 0).then_some(fitted)
}
pub struct Player {
    paths: Vec<PathBuf>,
    cache: BTreeMap<PathBuf, Arc<[u8]>>,
    rx: Option<Receiver<Picture>>,
    next: Instant,
    size: Option<(f32, f32)>,
}
impl Player {
    pub fn new(dir: &Path) -> Self {
        let mut paths: Vec<_> = dir
            .read_dir()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|ext| {
                    ["png", "gif", "jpg", "jpeg"]
                        .iter()
                        .any(|v| ext.eq_ignore_ascii_case(v))
                })
            })
            .collect();
        paths.sort();
        Self {
            paths,
            cache: BTreeMap::new(),
            rx: None,
            next: Instant::now(),
            size: None,
        }
    }
    pub fn switch(&mut self, pose: Option<usize>) {
        self.rx = None;
        self.size = None;
        let Some(index) = pose else { return };
        let name = POSES[index];
        let suffix = format!("_{name}");
        let Some(path) = self
            .paths
            .iter()
            .find(|p| {
                p.file_stem()
                    .and_then(|v| v.to_str())
                    .is_some_and(|v| v == name || v.ends_with(&suffix))
            })
            .cloned()
        else {
            crate::emit(json!({"type":"warning","message":format!("Thiếu ảnh {name}")}));
            return;
        };
        let bytes = if let Some(cached) = self.cache.get(&path) {
            cached.clone()
        } else {
            match std::fs::read(&path) {
                Ok(data) => {
                    let shared: Arc<[u8]> = Arc::from(data);
                    self.cache.insert(path.clone(), shared.clone());
                    shared
                }
                Err(e) => {
                    crate::emit(json!({"type":"warning","message":e.to_string()}));
                    return;
                }
            }
        };
        // Dropping the receiver stops the old decoder. Only two GIF frames queue up.
        let (tx, rx) = sync_channel(2);
        self.rx = Some(rx);
        self.next = Instant::now();
        std::thread::spawn(move || {
            if let Err(e) = decode(&path, bytes, &tx) {
                crate::emit(json!({"type":"warning","message":e.to_string()}));
            }
        });
    }
    pub fn render(&mut self, s: &mut Scene, center: Point, height: f32) {
        s.picture = None;
        let now = Instant::now();
        if let Some(rx) = &self.rx {
            while now >= self.next {
                match rx.try_recv() {
                    Ok(pic) => {
                        self.next = if self.size.is_none() || pic.delay.is_zero() {
                            now + pic.delay
                        } else {
                            (self.next + pic.delay).max(now)
                        };
                        self.size = Some((pic.image.width() as f32, pic.image.height() as f32));
                        s.picture = Some(pic.image);
                        if pic.delay.is_zero() {
                            break;
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.rx = None;
                        break;
                    }
                }
            }
        }
        if let Some((w, h)) = self.size.filter(|&(w, h)| w > 0. && h > 0.) {
            let aspect = w / h;
            let height = height.max(8.).min(0.98 * s.h).min(0.98 * s.w / aspect);
            s.sprite(
                -7,
                Point::new(center.x, center.y - 0.05 * height),
                (height * aspect, height),
                0.,
                [1.; 4],
                false,
            );
            s.sprites.last_mut().unwrap()[14..16].copy_from_slice(&[w, h]);
        }
    }
}
