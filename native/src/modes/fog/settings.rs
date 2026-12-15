use serde_json::{json, Value};
pub struct Settings(pub Value);
impl Default for Settings {
    fn default() -> Self {
        Self(
            json!({"density":0.55,"blur":18.0,"whiteness":0.62,"brush_radius":15.0,"wipe_size":1.6,
        "wipe_strength":0.34,"hand_sensitivity":0.5,"smoothing":0.45,"auto_fog":true,"draw_enabled":true,
        "wipe_enabled":true,"show_cursor":true,"fog_delay_ms":300,"wipe_delay_ms":100,"fog_guard_ms":300,
        "audio_sensitivity":0.5,"mouth_threshold":0.045,"pucker_threshold":0.4,"mic_device":null}),
        )
    }
}
impl Settings {
    pub fn num(&self, k: &str) -> f32 {
        self.0[k].as_f64().unwrap() as f32
    }
    pub fn on(&self, k: &str) -> bool {
        self.0[k] == true
    }
    pub fn apply(&mut self, patch: &Value) -> Result<(), String> {
        let mut updated = self.0.clone();
        for (key, v) in patch.as_object().ok_or("Invalid configuration")? {
            let valid = match key.as_str() {
                "auto_fog" | "draw_enabled" | "wipe_enabled" | "show_cursor" => v.is_boolean(),
                "mic_device" => v.is_null() || v.as_str().is_some_and(|s| s.chars().count() <= 500),
                key => {
                    let bounds = match key {
                        "blur" => 0.0..=60.,
                        "brush_radius" => 2.0..=80.,
                        "wipe_size" => 0.3..=4.,
                        "wipe_strength" => 0.01..=1.,
                        "smoothing" => 0.1..=0.9,
                        "wipe_delay_ms" => 30.0..=500.,
                        "fog_delay_ms" | "fog_guard_ms" => 100.0..=1000.,
                        "density" | "whiteness" | "hand_sensitivity" | "audio_sensitivity" => {
                            0.0..=1.
                        }
                        "mouth_threshold" => 0.005..=0.4,
                        "pucker_threshold" => 0.1..=0.9,
                        _ => return Err(format!("Unknown setting {key}")),
                    };
                    v.as_f64().is_some_and(|x| bounds.contains(&x))
                }
            };
            if !valid {
                return Err(format!("Invalid setting {key}"));
            }
            updated[key] = v.clone();
        }
        self.0 = updated;
        Ok(())
    }
}
