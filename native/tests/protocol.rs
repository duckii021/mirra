use serde_json::Value;
use std::process::Command;

#[test]
fn rejects_invalid_configuration_before_opening_camera() {
    let result = Command::new(env!("CARGO_BIN_EXE_mirra-core"))
        .args(["--worker", "--size", "0x0"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stdout = String::from_utf8(result.stdout).unwrap();
    let events: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line.strip_prefix("@@EVENT:").unwrap()).unwrap())
        .collect();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["type"], "error");
    assert_eq!(events[1]["type"], "stopped");
    assert_eq!(events[1]["reason"], "error");
}

#[test]
fn driver_status_and_inspect_emit_json_without_opening_camera() {
    let status = Command::new(env!("CARGO_BIN_EXE_mirra-core"))
        .arg("--driver-status")
        .output()
        .unwrap();
    assert!(status.status.success());
    let status_line = String::from_utf8(status.stdout).unwrap();
    let status_event: Value = serde_json::from_str(
        status_line
            .lines()
            .next()
            .unwrap()
            .strip_prefix("@@EVENT:")
            .unwrap(),
    )
    .unwrap();
    assert_eq!(status_event["type"], "driver_status");
    assert!(status_event["installed"].is_boolean());

    let dir = std::env::temp_dir().join(format!("mirra-inspect-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let inspect = Command::new(env!("CARGO_BIN_EXE_mirra-core"))
        .args(["--inspect", "--app-dir"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(inspect.status.success());
    let inspect_stdout = String::from_utf8(inspect.stdout).unwrap();
    let payload: Value = serde_json::from_str(
        inspect_stdout
            .lines()
            .next()
            .unwrap()
            .strip_prefix("@@EVENT:")
            .unwrap(),
    )
    .unwrap();
    assert_eq!(payload["type"], "inspect");
    assert_eq!(payload["modes"].as_array().unwrap().len(), 4);
    assert_eq!(payload["poses"].as_array().unwrap().len(), 14);
    assert_eq!(payload["calibration"]["calibrated"], false);
    assert_eq!(payload["fog_config"]["config"]["density"], 0.55);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fog_config_cli_round_trip_and_schema_guard() {
    let dir = std::env::temp_dir().join(format!("mirra-fog-cli-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let parse_first = |stdout: &[u8]| -> Value {
        let text = String::from_utf8(stdout.to_vec()).unwrap();
        let line = text.lines().next().unwrap();
        serde_json::from_str(line.strip_prefix("@@EVENT:").unwrap()).unwrap()
    };

    let get0 = Command::new(env!("CARGO_BIN_EXE_mirra-core"))
        .args(["--fog-config-get", "--app-dir"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(get0.status.success());
    assert_eq!(parse_first(&get0.stdout)["data"]["config"]["density"], 0.55);

    let set_ok = Command::new(env!("CARGO_BIN_EXE_mirra-core"))
        .args(["--fog-config-set", r#"{"density":0.75}"#, "--app-dir"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(set_ok.status.success());
    assert_eq!(
        parse_first(&set_ok.stdout)["data"]["config"]["density"],
        0.75
    );

    let set_bad = Command::new(env!("CARGO_BIN_EXE_mirra-core"))
        .args(["--fog-config-set", r#"{"density":9}"#, "--app-dir"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(!set_bad.status.success());
    assert_eq!(parse_first(&set_bad.stdout)["type"], "error");

    // Preserve unknown schema unless --reset is supplied.
    let cfg_path = dir.join("fog_mirror_config.json");
    let future = br#"{"version":99,"config":{"future":1}}"#;
    std::fs::write(&cfg_path, future).unwrap();

    let denied = Command::new(env!("CARGO_BIN_EXE_mirra-core"))
        .args(["--fog-config-set", r#"{"density":0.4}"#, "--app-dir"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(!denied.status.success());
    assert_eq!(std::fs::read(&cfg_path).unwrap(), future);

    let reset = Command::new(env!("CARGO_BIN_EXE_mirra-core"))
        .args([
            "--fog-config-set",
            r#"{"density":0.4}"#,
            "--reset",
            "--app-dir",
        ])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(reset.status.success());
    assert_eq!(parse_first(&reset.stdout)["data"]["config"]["density"], 0.4);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn driver_install_missing_script_reports_clean_event() {
    let dir = std::env::temp_dir().join(format!("mirra-driver-cli-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let res = Command::new(env!("CARGO_BIN_EXE_mirra-core"))
        .args(["--driver-install", "--app-dir"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(res.status.success());
    let text = String::from_utf8(res.stdout).unwrap();
    let ev: Value = serde_json::from_str(
        text.lines()
            .next()
            .unwrap()
            .strip_prefix("@@EVENT:")
            .unwrap(),
    )
    .unwrap();
    assert_eq!(ev["type"], "driver_changed");
    assert_eq!(ev["ok"], false);
    assert!(ev["message"]
        .as_str()
        .unwrap()
        .contains("install_driver.bat"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mirra_app_check_ui_succeeds_for_all_modes() {
    for mode in ["reaction", "fog_mirror", "christmas_tree", "snowman"] {
        let res = Command::new(env!("CARGO_BIN_EXE_mirra-app"))
            .args(["--mode", mode, "--check-ui"])
            .output()
            .unwrap();
        assert!(
            res.status.success(),
            "check-ui failed for {mode}: {}",
            String::from_utf8_lossy(&res.stderr)
        );
        assert_eq!(String::from_utf8(res.stdout).unwrap().trim(), "OK");
    }
}
