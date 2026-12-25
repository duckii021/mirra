//! Calibration metadata and atomic Fog Mirror configuration persistence.

use crate::modes::{Baseline, Settings};
use serde_json::{json, Value};
use std::path::Path;

const CALIBRATION_FILE: &str = "calibration_reaction.json";
const FOG_CONFIG_FILE: &str = "fog_mirror_config.json";
const FOG_SCHEMA_VERSION: u64 = 1;

/// Return calibration summary metadata from `calibration_reaction.json`.
pub fn calibration_info(app_dir: &Path) -> Value {
    let path = app_dir.join(CALIBRATION_FILE);
    let baseline = Baseline::read(&path);
    let calibrated = baseline.0["version"] == 1 && baseline.0["mean"].is_object();
    let made = if calibrated {
        baseline.0["made"].as_str().map(str::to_owned)
    } else {
        None
    };
    let samples = if calibrated {
        baseline.0["samples"].as_u64().unwrap_or(0)
    } else {
        0
    };
    json!({
        "calibrated": calibrated,
        "made": made,
        "samples": samples,
        "path": path.to_string_lossy(),
    })
}

/// Load `<app_dir>/fog_mirror_config.json` safely, preserving unknown schemas cleanly.
pub fn load_fog_config(app_dir: &Path) -> Value {
    let path = app_dir.join(FOG_CONFIG_FILE);
    let defaults = Settings::default();
    let raw = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return json!({
                "version": FOG_SCHEMA_VERSION,
                "config": defaults.0,
                "path": path.to_string_lossy(),
                "unknown_schema": false,
                "error": Value::Null,
            });
        }
        Err(err) => {
            return json!({
                "version": FOG_SCHEMA_VERSION,
                "config": defaults.0,
                "path": path.to_string_lossy(),
                "unknown_schema": false,
                "error": err.to_string(),
            });
        }
    };

    let data: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(err) => {
            return json!({
                "version": FOG_SCHEMA_VERSION,
                "config": defaults.0,
                "path": path.to_string_lossy(),
                "unknown_schema": false,
                "error": err.to_string(),
            });
        }
    };

    if data.get("version").and_then(Value::as_u64) != Some(FOG_SCHEMA_VERSION) {
        return json!({
            "version": FOG_SCHEMA_VERSION,
            "config": defaults.0,
            "path": path.to_string_lossy(),
            "unknown_schema": true,
            "error": "Unsupported configuration version; file preserved",
        });
    }

    let mut patch = match data.get("config").and_then(Value::as_object) {
        Some(obj) => obj.clone(),
        None => {
            return json!({
                "version": FOG_SCHEMA_VERSION,
                "config": defaults.0,
                "path": path.to_string_lossy(),
                "unknown_schema": false,
                "error": "Configuration must be an object",
            });
        }
    };

    patch.remove("draw_delay_ms");
    if let Some(guard) = patch.remove("wipe_guard_ms") {
        patch.entry("fog_guard_ms".to_string()).or_insert(guard);
    }

    let mut settings = Settings::default();
    if let Err(err) = settings.apply(&Value::Object(patch)) {
        return json!({
            "version": FOG_SCHEMA_VERSION,
            "config": defaults.0,
            "path": path.to_string_lossy(),
            "unknown_schema": false,
            "error": err,
        });
    }

    json!({
        "version": FOG_SCHEMA_VERSION,
        "config": settings.0,
        "path": path.to_string_lossy(),
        "unknown_schema": false,
        "error": Value::Null,
    })
}

/// Apply a validated patch to `<app_dir>/fog_mirror_config.json`, refusing to overwrite unknown schemas unless `explicit_reset` is true.
pub fn save_fog_config(
    app_dir: &Path,
    patch: &Value,
    explicit_reset: bool,
) -> Result<Value, String> {
    let loaded = load_fog_config(app_dir);
    if loaded["unknown_schema"] == true && !explicit_reset {
        return Err("Unsupported configuration version; cannot overwrite this file".into());
    }

    let mut settings = Settings::default();
    if loaded["unknown_schema"] == false && loaded["error"].is_null() {
        settings
            .apply(&loaded["config"])
            .map_err(|e| format!("Failed to read existing configuration: {e}"))?;
    }
    settings.apply(patch)?;

    let path = app_dir.join(FOG_CONFIG_FILE);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let payload = json!({
        "version": FOG_SCHEMA_VERSION,
        "config": settings.0,
    });
    let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
    crate::atomic_write(&path, &bytes).map_err(|e| e.to_string())?;
    Ok(load_fog_config(app_dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn scratch_dir(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mirra-config-test-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn calibration_info_handles_missing_corrupt_and_valid_files() {
        let dir = scratch_dir("calib");
        assert_eq!(calibration_info(&dir)["calibrated"], false);

        std::fs::write(dir.join(CALIBRATION_FILE), b"{not json").unwrap();
        assert_eq!(calibration_info(&dir)["calibrated"], false);

        std::fs::write(
            dir.join(CALIBRATION_FILE),
            br#"{"version":1,"samples":45,"made":"2026-12-15 10:00","mean":{"jawOpen":0.05},"sigma":{"jawOpen":0.02}}"#,
        )
        .unwrap();
        let info = calibration_info(&dir);
        assert_eq!(info["calibrated"], true);
        assert_eq!(info["samples"], 45);
        assert_eq!(info["made"], "2026-12-15 10:00");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fog_config_round_trips_rejects_invalid_and_preserves_unknown_schema() {
        let dir = scratch_dir("fog");

        let initial = load_fog_config(&dir);
        assert_eq!(initial["config"]["density"], 0.55);
        assert_eq!(initial["unknown_schema"], false);

        let updated = save_fog_config(&dir, &json!({"density": 0.8, "blur": 24.0}), false).unwrap();
        assert_eq!(updated["config"]["density"], 0.8);
        assert_eq!(updated["config"]["blur"], 24.0);

        let err = save_fog_config(&dir, &json!({"density": 2.5}), false).unwrap_err();
        assert!(err.contains("Invalid"));
        assert_eq!(load_fog_config(&dir)["config"]["density"], 0.8);

        // Corrupt JSON falls back to defaults and reports an error.
        std::fs::write(dir.join(FOG_CONFIG_FILE), b"{corrupt").unwrap();
        let corrupt = load_fog_config(&dir);
        assert_eq!(corrupt["config"]["density"], 0.55);
        assert!(corrupt["error"].is_string());

        // Unknown schema refuses silent overwrite unless explicitly reset.
        let future = br#"{"version":99,"config":{"future_flag":true}}"#;
        std::fs::write(dir.join(FOG_CONFIG_FILE), future).unwrap();
        let unknown = load_fog_config(&dir);
        assert_eq!(unknown["unknown_schema"], true);
        assert!(save_fog_config(&dir, &json!({"density": 0.4}), false).is_err());
        assert_eq!(std::fs::read(dir.join(FOG_CONFIG_FILE)).unwrap(), future);

        let reset = save_fog_config(&dir, &json!({"density": 0.4}), true).unwrap();
        assert_eq!(reset["unknown_schema"], false);
        assert_eq!(reset["config"]["density"], 0.4);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
