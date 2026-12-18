#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::{bail, Context, Result};
use mirra_core::{
    app::registry::{MODES, POSE_CATALOG},
    ui,
};
use std::path::PathBuf;

fn resolve_default_app_dir() -> Result<PathBuf> {
    let exe_dir = std::env::current_exe()?
        .parent()
        .context("Missing executable folder")?
        .to_owned();
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("Missing workspace folder")?
        .to_owned();
    if exe_dir == dev.join("native/target/release") || exe_dir == dev.join("native/target/debug") {
        Ok(dev)
    } else {
        Ok(exe_dir)
    }
}

fn run() -> Result<()> {
    let mut mode = "reaction".to_owned();
    let mut app_dir: Option<PathBuf> = None;
    let mut check_ui = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!(
                    "Mirra {} (Native Rust UI) | Windows x64\n--mode reaction|fog_mirror|christmas_tree|snowman | --app-dir PATH | --check-ui",
                    env!("CARGO_PKG_VERSION")
                );
                return Ok(());
            }
            "--mode" => {
                mode = args.next().context("Missing value for --mode")?;
            }
            "--app-dir" => {
                app_dir = Some(args.next().context("Missing value for --app-dir")?.into());
            }
            "--check-ui" => check_ui = true,
            _ => bail!("Unknown flag {arg}. Use --help"),
        }
    }

    let resolved_dir = match app_dir {
        Some(dir) => dir,
        None => resolve_default_app_dir()?,
    };

    if check_ui {
        let state = ui::state::MirraUiState::new(resolved_dir, &mode);
        let logo = ui::theme::load_logo_rgba().context("Failed to decode embedded logo")?;
        anyhow::ensure!(MODES.len() == 4 && POSE_CATALOG.len() == 14);
        anyhow::ensure!(!ui::guides::actions_for(&state.selected_mode_id).is_empty());
        anyhow::ensure!(logo.0 > 0 && logo.1 > 0);
        println!("OK");
        return Ok(());
    }

    ui::run_gui(resolved_dir, &mode)
}

fn main() {
    if let Err(err) = run() {
        eprintln!("{err:#}");
        std::process::exit(1);
    }
}
