//! Embed the Windows application icon (`build_assets/app.ico`) into binary executables.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn find_rc_exe() -> Option<PathBuf> {
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    for root_var in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Some(root) = env::var_os(root_var) else {
            continue;
        };
        let kits_bin = PathBuf::from(root)
            .join("Windows Kits")
            .join("10")
            .join("bin");
        let Ok(entries) = fs::read_dir(&kits_bin) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for ver_dir in versions {
            let candidate = ver_dir.join("x64").join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../build_assets/app.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ico_path = manifest_dir.join("..").join("build_assets").join("app.ico");
    if !ico_path.is_file() {
        panic!("Missing icon file: {}", ico_path.display());
    }
    let ico_canon = fs::canonicalize(&ico_path).unwrap_or(ico_path);
    // Strip Windows verbatim prefix `\\?\` so `rc.exe` parses the path cleanly.
    let ico_str = ico_canon
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/");

    let rc = find_rc_exe().expect("Windows SDK rc.exe not found; install Windows 10/11 SDK");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let rc_file = out_dir.join("mirra_app_icon.rc");
    let res_file = out_dir.join("mirra_app_icon.res");

    let rc_body = format!("1 ICON \"{ico_str}\"\n");
    fs::write(&rc_file, rc_body).expect("Failed to write .rc file");

    let status = Command::new(&rc)
        .args([
            Path::new("/nologo"),
            Path::new("/fo"),
            res_file.as_path(),
            rc_file.as_path(),
        ])
        .status()
        .expect("Failed to execute rc.exe");
    if !status.success() || !res_file.is_file() {
        panic!("rc.exe failed to compile {}", rc_file.display());
    }

    println!("cargo:rustc-link-arg-bins={}", res_file.display());
}
