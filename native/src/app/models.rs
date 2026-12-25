//! Inventory of MediaPipe model files and runtime DLLs.

use crate::tracking::{sha256_file, Kind, MEDIAPIPE_SHA256};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn candidate_model_paths(core_root: &Path, app_dir: &Path, filename: &str) -> [PathBuf; 3] {
    [
        core_root.join("models").join(filename),
        app_dir.join("MirraCore").join("models").join(filename),
        app_dir.join("models").join(filename),
    ]
}

fn find_model(core_root: &Path, app_dir: &Path, filename: &str) -> Option<PathBuf> {
    candidate_model_paths(core_root, app_dir, filename)
        .into_iter()
        .find(|path| path.is_file())
}

/// Check whether every model required by a mode is present on disk.
pub fn mode_readiness(core_root: &Path, app_dir: &Path, required: &[&str]) -> (bool, Vec<String>) {
    let missing: Vec<String> = required
        .iter()
        .filter(|name| find_model(core_root, app_dir, name).is_none())
        .map(|name| (*name).to_string())
        .collect();
    (missing.is_empty(), missing)
}

fn find_mediapipe_dll(core_root: &Path, app_dir: &Path) -> Option<PathBuf> {
    if let Some(env_path) = std::env::var_os("MIRRA_MEDIAPIPE_DLL").map(PathBuf::from) {
        if env_path.is_file() {
            return Some(env_path);
        }
    }
    [
        core_root.join("libmediapipe.dll"),
        app_dir.join("MirraCore").join("libmediapipe.dll"),
        app_dir
            .join("third_party")
            .join("mediapipe")
            .join("libmediapipe.dll"),
        core_root
            .join("third_party")
            .join("mediapipe")
            .join("libmediapipe.dll"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

/// Fast presence check for `libmediapipe.dll` without reading/hashing the DLL.
pub fn has_mediapipe_dll(core_root: &Path, app_dir: &Path) -> bool {
    find_mediapipe_dll(core_root, app_dir).is_some()
}

/// Return a JSON inventory of `libmediapipe.dll` and all MediaPipe model tasks.
pub fn inventory(core_root: &Path, app_dir: &Path) -> Value {
    let dll_path = find_mediapipe_dll(core_root, app_dir);
    let dll_hash = dll_path.as_deref().and_then(|p| sha256_file(p).ok());
    let dll = json!({
        "present": dll_path.is_some(),
        "sha256_ok": dll_hash.as_deref() == Some(MEDIAPIPE_SHA256),
        "path": dll_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
    });

    let tasks: Vec<Value> = Kind::ALL
        .into_iter()
        .map(|kind| {
            let filename = kind.filename();
            let path = find_model(core_root, app_dir, filename);
            let bytes = path
                .as_ref()
                .and_then(|p| std::fs::metadata(p).ok().map(|m| m.len()));
            json!({
                "kind": kind.name(),
                "filename": filename,
                "present": path.is_some(),
                "bytes": bytes,
                "path": path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            })
        })
        .collect();

    json!({
        "mediapipe_dll": dll,
        "tasks": tasks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mirra-models-test-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn readiness_and_inventory_track_present_and_missing_models() {
        let root = scratch_dir("ready");
        let core_models = root.join("models");
        std::fs::create_dir_all(&core_models).unwrap();
        std::fs::write(core_models.join("hand_landmarker.task"), b"hand").unwrap();

        let (ok, missing) = mode_readiness(
            &root,
            &root,
            &["hand_landmarker.task", "face_landmarker.task"],
        );
        assert!(!ok);
        assert_eq!(missing, vec!["face_landmarker.task"]);

        std::fs::write(core_models.join("face_landmarker.task"), b"face").unwrap();
        let (ok, missing) = mode_readiness(
            &root,
            &root,
            &["hand_landmarker.task", "face_landmarker.task"],
        );
        assert!(ok && missing.is_empty());

        let inv = inventory(&root, &root);
        assert_eq!(inv["mediapipe_dll"]["present"], false);
        assert_eq!(inv["mediapipe_dll"]["sha256_ok"], false);
        assert_eq!(inv["tasks"].as_array().unwrap().len(), 4);
        let hand = inv["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["kind"] == "hands")
            .unwrap();
        assert_eq!(hand["present"], true);
        assert_eq!(hand["bytes"], 4);

        let _ = std::fs::remove_dir_all(&root);
    }
}
