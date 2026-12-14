//! Explicit hardware check. Run separately, with camera 0 available at 720p.
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[test]
#[ignore = "opens the default webcam"]
fn reopen_same_camera_then_stop_during_recovery() {
    let mut worker = Command::new(env!("CARGO_BIN_EXE_mirra-core"))
        .args(["--worker", "--duration", "15"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = worker.stdin.take().unwrap();
    let mut events = Vec::new();
    for line in BufReader::new(worker.stdout.take().unwrap()).lines() {
        let line = line.unwrap();
        let Some(data) = line.strip_prefix("@@EVENT:") else {
            continue;
        };
        let event: Value = serde_json::from_str(data).unwrap();
        let kind = event["type"].as_str().unwrap();
        match kind {
            "running_preview" | "camera_reconnected" => writeln!(input, "reopen_camera").unwrap(),
            "camera_disconnected" if events.len() == 3 => writeln!(input, "stop").unwrap(),
            "opening_camera" | "telemetry" => continue,
            _ => {}
        }
        events.push(kind.to_owned());
    }
    assert!(worker.wait().unwrap().success());
    assert_eq!(
        events,
        [
            "running_preview",
            "camera_disconnected",
            "camera_reconnected",
            "camera_disconnected",
            "stopped",
        ]
    );
}
