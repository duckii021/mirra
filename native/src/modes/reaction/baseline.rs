use super::*;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

#[derive(Default)]
pub struct Baseline(pub Value);
impl Baseline {
    pub fn read(path: &Path) -> Self {
        let value: Value = std::fs::read(path)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        if value["version"] == 1 && value["mean"].is_object() {
            Self(value)
        } else {
            Self::default()
        }
    }
    pub fn turn(&self) -> f32 {
        self.0["mean"]["turn_signed"].as_f64().unwrap_or(0.) as f32
    }
    pub fn z(&self, key: &str, v: f32) -> f32 {
        if let Some(m) = self.0["mean"][key].as_f64() {
            return (v - m as f32)
                / (self.0["sigma"][key].as_f64().unwrap_or(0.08) as f32).clamp(0.015, 0.08);
        }
        let mean = if key == "jawOpen" {
            0.08
        } else if key.starts_with("eye") {
            0.1
        } else if key.starts_with("nose") {
            0.03
        } else if key.starts_with("brow") {
            0.06
        } else {
            0.05
        };
        (v - mean) / 0.035
    }
}
pub struct Collector {
    pub start: Instant,
    pub n: usize,
    sums: BTreeMap<String, (f64, f64)>,
}
impl Collector {
    pub fn new() -> Self {
        crate::emit(json!({"type":"calibrating"}));
        Self {
            start: Instant::now(),
            n: 0,
            sums: BTreeMap::new(),
        }
    }
    pub fn add(&mut self, face: &Face, d: &Detection) {
        if self.start.elapsed().as_secs_f32() < 1.5 || d.scores.is_empty() {
            return;
        }
        for (k, v) in d
            .scores
            .iter()
            .map(|(k, v)| (k.as_str(), *v as f64))
            .chain([("turn_signed", face.turn as f64)])
        {
            let entry = self.sums.entry(k.into()).or_default();
            entry.0 += v;
            entry.1 += v * v;
        }
        self.n += 1;
    }
    pub fn finish(self, path: &Path) -> anyhow::Result<Baseline> {
        anyhow::ensure!(
            self.n >= 30,
            "Cần ít nhất 30 mẫu khuôn mặt, đã thu được {}",
            self.n
        );
        let mut mean = json!({});
        let mut sigma = json!({});
        for (k, (sum, sq)) in self.sums {
            let m = sum / self.n as f64;
            mean[&k] = json!(m);
            sigma[&k] = json!((sq / self.n as f64 - m * m)
                .max(0.)
                .sqrt()
                .clamp(0.015, 0.08));
        }
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let made = format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute
        );
        let data = json!({"version":1,"samples":self.n,"made":made,"mean":mean,"sigma":sigma});
        crate::atomic_write(path, &serde_json::to_vec_pretty(&data)?)?;
        crate::emit(json!({"type":"calibrated","made":made,"samples":self.n,"path":path}));
        Ok(Baseline(data))
    }
}
