//! Native application metadata, configuration, model inventory, and Windows driver probing.

pub mod config;
pub mod driver;
pub mod models;
pub mod registry;
pub mod worker;

use serde_json::{json, Value};
use std::path::Path;

/// Return a single JSON diagnostic/inspection snapshot for `core_root` and `app_dir`.
pub fn inspect(core_root: &Path, app_dir: &Path) -> Value {
    json!({
        "type": "inspect",
        "version": env!("CARGO_PKG_VERSION"),
        "driver": driver::detect_driver().to_json(),
        "models": models::inventory(core_root, app_dir),
        "modes": registry::modes_json(core_root, app_dir),
        "poses": registry::poses_json(app_dir),
        "calibration": config::calibration_info(app_dir),
        "fog_config": config::load_fog_config(app_dir),
    })
}
