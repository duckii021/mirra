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
