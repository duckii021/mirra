#![allow(dead_code)]
//! Pure-Rust worker lifecycle supervisor and live configuration session state machine.

use super::registry::MODES;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, ChildStdin, Command, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const EVENT_PREFIX: &str = "@@EVENT:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerAction {
    Preview,
    Vcam,
    Calibrate,
}

#[derive(Clone, Debug)]
pub struct WorkerLaunchSpec {
    pub exe: PathBuf,
    pub mode: String,
    pub action: WorkerAction,
    pub camera: usize,
    pub size: String,
    pub mirror: bool,
    pub app_dir: PathBuf,
}

impl WorkerLaunchSpec {
    /// Validate launch settings and build `mirra-core --worker` CLI arguments.
    pub fn build_args(&self) -> Result<Vec<String>> {
        let meta = MODES
            .iter()
            .find(|m| m.id == self.mode)
            .with_context(|| format!("Unknown mode: {}", self.mode))?;
        if self.action == WorkerAction::Calibrate && !meta.supports_calibration {
            bail!("Mode {} does not support calibration", self.mode);
        }
        let (w_str, h_str) = self
            .size
            .split_once('x')
            .context("Size must have WIDTHxHEIGHT format")?;
        let (w, h): (u64, u64) = (w_str.parse()?, h_str.parse()?);
        ensure!(
            w.min(h) >= 16 && w.max(h) <= 8192 && w * h <= 33_177_600,
            "Invalid size {} (must fit 16..=8192px and <= 33 MP)",
            self.size
        );

        let mut args = vec![
            "--mode".into(),
            self.mode.clone(),
            "--worker".into(),
            "--camera".into(),
            self.camera.to_string(),
            "--size".into(),
            self.size.clone(),
        ];
        if meta.id == "reaction" || meta.id == "fog_mirror" {
            args.push("--app-dir".into());
            args.push(self.app_dir.to_string_lossy().into_owned());
        }
        if self.action == WorkerAction::Calibrate {
            args.push("--calibrate".into());
        }
        if !self.mirror {
            args.push("--no-flip".into());
        }
        if self.action == WorkerAction::Vcam {
            args.push("--vcam".into());
        }
        Ok(args)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum WorkerEvent {
    OpeningCamera,
    RunningPreview,
    RunningVcam,
    Calibrating,
    Calibrated(Value),
    CalibrationFinished,
    LockChanged(bool),
    ShortcutState(bool),
    WorkerReady(String),
    ConfigApplied {
        session: String,
        revision: i64,
        config: Value,
    },
    Telemetry(Value),
    Warning(String),
    Error(String),
    Stopped(String),
    Other(Value),
    Log(String),
}

/// Parse one stdout line from `mirra-core --worker` into a typed `WorkerEvent`.
pub fn parse_event_line(line: &str) -> WorkerEvent {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let Some(raw_json) = trimmed.strip_prefix(EVENT_PREFIX) else {
        return WorkerEvent::Log(trimmed.to_owned());
    };
    let Ok(val) = serde_json::from_str::<Value>(raw_json) else {
        return WorkerEvent::Log(trimmed.to_owned());
    };
    let Some(kind) = val.get("type").and_then(Value::as_str) else {
        return WorkerEvent::Log(trimmed.to_owned());
    };
    match kind {
        "opening_camera" => WorkerEvent::OpeningCamera,
        "running_preview" => WorkerEvent::RunningPreview,
        "running_vcam" => WorkerEvent::RunningVcam,
        "calibrating" => WorkerEvent::Calibrating,
        "calibrated" => WorkerEvent::Calibrated(val),
        "calibration_finished" => WorkerEvent::CalibrationFinished,
        "lock_changed" => WorkerEvent::LockChanged(val["locked"].as_bool().unwrap_or(false)),
        "shortcut_state" => WorkerEvent::ShortcutState(val["active"].as_bool().unwrap_or(false)),
        "worker_ready" => {
            WorkerEvent::WorkerReady(val["session"].as_str().unwrap_or("").to_owned())
        }
        "config_applied" => WorkerEvent::ConfigApplied {
            session: val["session"].as_str().unwrap_or("").to_owned(),
            revision: val["revision"].as_i64().unwrap_or(0),
            config: val["config"].clone(),
        },
        "telemetry" => WorkerEvent::Telemetry(val),
        "warning" => WorkerEvent::Warning(val["message"].as_str().unwrap_or("").to_owned()),
        "error" => WorkerEvent::Error(val["message"].as_str().unwrap_or("").to_owned()),
        "stopped" => WorkerEvent::Stopped(val["reason"].as_str().unwrap_or("").to_owned()),
        _ => WorkerEvent::Other(val),
    }
}

/// Session and revision state machine for atomic live configuration updates.
#[derive(Debug, Default)]
pub struct ModeSession {
    pub session: String,
    pub revision: i64,
    pub applied_revision: i64,
    pub values: Value,
    pub applied: Value,
    commands: Vec<Value>,
    seq: u64,
}

impl ModeSession {
    pub fn new() -> Self {
        let mut s = Self::default();
        s.invalidate();
        s
    }

    pub fn begin(&mut self, session: impl Into<String>, config: Value) {
        self.invalidate();
        self.session = session.into();
        self.values = if config.is_object() {
            config
        } else {
            json!({})
        };
    }

    pub fn update(&mut self, patch: &Value) -> i64 {
        if let (Some(dst), Some(src)) = (self.values.as_object_mut(), patch.as_object()) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
        self.revision += 1;
        self.revision
    }

    pub fn configuration_line(&self) -> String {
        json!({
            "type": "configure",
            "session": self.session,
            "revision": self.revision,
            "patch": self.values,
        })
        .to_string()
    }

    pub fn ack(&mut self, session: &str, revision: i64, config: &Value) -> bool {
        if session != self.session
            || !(self.applied_revision < revision && revision <= self.revision)
            || !config.is_object()
        {
            return false;
        }
        self.applied = config.clone();
        self.applied_revision = revision;
        true
    }

    pub fn queue_command(&mut self, name: &str, payload: Value) -> String {
        self.seq += 1;
        let id = format!("req-{}-{}", std::process::id(), self.seq);
        self.commands.push(json!({
            "type": "command",
            "session": self.session,
            "request_id": id,
            "name": name,
            "payload": payload,
        }));
        id
    }

    pub fn take_commands(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.commands)
    }

    pub fn invalidate(&mut self) {
        self.session.clear();
        self.revision = 0;
        self.applied_revision = -1;
        self.values = json!({});
        self.applied = json!({});
        self.commands.clear();
    }
}

/// Optional callback invoked from background worker threads to wake the UI event loop.
pub type WakeCallback = Arc<dyn Fn() + Send + Sync>;

fn merge_telemetry_slot(slot: &Mutex<Option<Value>>, val: Value) {
    let mut guard = slot.lock().unwrap();
    match (&mut *guard, val) {
        (Some(Value::Object(dst)), Value::Object(src)) => {
            for (k, v) in src {
                dst.insert(k, v);
            }
        }
        (_, next) => {
            *guard = Some(next);
        }
    }
}

/// Asynchronous worker subprocess handle with background stdout/stderr event collection.
pub struct WorkerHandle {
    child: Child,
    stdin: Option<ChildStdin>,
    events: Receiver<WorkerEvent>,
    latest_telemetry: Arc<Mutex<Option<Value>>>,
    reader: Option<JoinHandle<()>>,
    stderr_reader: Option<JoinHandle<()>>,
}

fn is_noisy_core_stderr(trimmed: &str) -> bool {
    trimmed.is_empty()
        || trimmed.starts_with("INFO:")
        || trimmed.starts_with("All log messages before absl::InitializeLog")
        || trimmed.contains("Created TensorFlow Lite XNNPACK delegate")
        || trimmed.contains("gl_context")
        || trimmed.contains("model_load.cc")
}

impl WorkerHandle {
    /// Spawn `spec.exe` with `CREATE_NO_WINDOW`, piped stdin/stdout/stderr, and stream events over a channel.
    pub fn spawn(spec: &WorkerLaunchSpec) -> Result<Self> {
        Self::spawn_with_hooks(spec, None, Arc::new(AtomicBool::new(false)))
    }

    /// Spawn `spec.exe` with coalesced telemetry storage and optional UI wake hooks.
    pub fn spawn_with_hooks(
        spec: &WorkerLaunchSpec,
        wake: Option<WakeCallback>,
        minimized: Arc<AtomicBool>,
    ) -> Result<Self> {
        let args = spec.build_args()?;
        let mut child = Command::new(&spec.exe)
            .args(&args)
            .current_dir(&spec.app_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("Failed to spawn {}", spec.exe.display()))?;

        let stdin = child.stdin.take();
        let stdout = child.stdout.take().context("Missing worker stdout pipe")?;
        let stderr = child.stderr.take();
        let (tx, rx) = mpsc::channel();
        let tx_err = tx.clone();
        let latest_telemetry = Arc::new(Mutex::new(None));
        let latest_slot = latest_telemetry.clone();
        let wake_out = wake.clone();
        let min_out = minimized.clone();
        let reader = thread::spawn(move || {
            let mut last_telemetry_wake = Instant::now() - Duration::from_secs(1);
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let ev = parse_event_line(&line);
                let should_wake = match ev {
                    WorkerEvent::Telemetry(val) => {
                        merge_telemetry_slot(&latest_slot, val);
                        if !min_out.load(Ordering::Relaxed)
                            && last_telemetry_wake.elapsed() >= Duration::from_millis(250)
                        {
                            last_telemetry_wake = Instant::now();
                            true
                        } else {
                            false
                        }
                    }
                    WorkerEvent::Other(_) => {
                        let min = min_out.load(Ordering::Relaxed);
                        if tx.send(ev).is_err() {
                            break;
                        }
                        !min
                    }
                    _ => {
                        if tx.send(ev).is_err() {
                            break;
                        }
                        true
                    }
                };
                if should_wake {
                    if let Some(w) = &wake_out {
                        w();
                    }
                }
            }
            if let Some(w) = &wake_out {
                w();
            }
        });
        let stderr_reader = stderr.map(|pipe| {
            let wake_err = wake;
            let min_err = minimized;
            thread::spawn(move || {
                for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if is_noisy_core_stderr(trimmed) {
                        continue;
                    }
                    if tx_err
                        .send(WorkerEvent::Log(format!("[core] {trimmed}")))
                        .is_err()
                    {
                        break;
                    }
                    if !min_err.load(Ordering::Relaxed) {
                        if let Some(w) = &wake_err {
                            w();
                        }
                    }
                }
            })
        });

        Ok(Self {
            child,
            stdin,
            events: rx,
            latest_telemetry,
            reader: Some(reader),
            stderr_reader,
        })
    }

    /// Spawn an arbitrary command line (primarily for testing worker IPC).
    fn spawn_raw(program: &str, args: &[&str]) -> Result<Self> {
        let mut child = Command::new(program)
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().context("Missing stdout")?;
        let (tx, rx) = mpsc::channel();
        let reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(parse_event_line(&line)).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            stdin,
            events: rx,
            latest_telemetry: Arc::new(Mutex::new(None)),
            reader: Some(reader),
            stderr_reader: None,
        })
    }

    pub fn send_command(&mut self, command: &str) -> Result<()> {
        let stdin = self.stdin.as_mut().context("Worker stdin is closed")?;
        writeln!(stdin, "{command}")?;
        stdin.flush()?;
        Ok(())
    }

    pub fn try_recv(&self) -> Option<WorkerEvent> {
        self.events.try_recv().ok().or_else(|| {
            self.latest_telemetry
                .lock()
                .unwrap()
                .take()
                .map(WorkerEvent::Telemetry)
        })
    }

    pub fn drain_events(&self) -> Vec<WorkerEvent> {
        let mut items = Vec::new();
        while let Ok(ev) = self.events.try_recv() {
            items.push(ev);
        }
        if let Some(val) = self.latest_telemetry.lock().unwrap().take() {
            items.push(WorkerEvent::Telemetry(val));
        }
        items
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn try_exit_status(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }

    pub fn stop(&mut self, timeout: Duration) -> Result<ExitStatus> {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = writeln!(stdin, "stop");
            let _ = stdin.flush();
        }
        let deadline = Instant::now() + timeout;
        let status = loop {
            if let Some(status) = self.child.try_wait()? {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = self.child.kill();
                break self.child.wait()?;
            }
            thread::sleep(Duration::from_millis(10));
        };
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.stderr_reader.take() {
            let _ = handle.join();
        }
        Ok(status)
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        drop(self.stdin.take());
        if self.is_running() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.stderr_reader.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_args_validates_modes_calibration_and_size() {
        let exe = PathBuf::from("mirra-core.exe");
        let app_dir = PathBuf::from(r"C:\Mirra");

        let react = WorkerLaunchSpec {
            exe: exe.clone(),
            mode: "reaction".into(),
            action: WorkerAction::Calibrate,
            camera: 1,
            size: "1280x720".into(),
            mirror: true,
            app_dir: app_dir.clone(),
        };
        assert_eq!(
            react.build_args().unwrap(),
            vec![
                "--mode",
                "reaction",
                "--worker",
                "--camera",
                "1",
                "--size",
                "1280x720",
                "--app-dir",
                r"C:\Mirra",
                "--calibrate"
            ]
        );

        let tree = WorkerLaunchSpec {
            exe: exe.clone(),
            mode: "christmas_tree".into(),
            action: WorkerAction::Vcam,
            camera: 0,
            size: "1920x1080".into(),
            mirror: false,
            app_dir: app_dir.clone(),
        };
        assert_eq!(
            tree.build_args().unwrap(),
            vec![
                "--mode",
                "christmas_tree",
                "--worker",
                "--camera",
                "0",
                "--size",
                "1920x1080",
                "--no-flip",
                "--vcam"
            ]
        );

        let bad_calib = WorkerLaunchSpec {
            action: WorkerAction::Calibrate,
            ..tree
        };
        assert!(bad_calib.build_args().is_err());

        let bad_mode = WorkerLaunchSpec {
            mode: "unknown_mode".into(),
            ..react.clone()
        };
        assert!(bad_mode.build_args().is_err());

        let bad_size = WorkerLaunchSpec {
            size: "10000x10000".into(),
            ..react
        };
        assert!(bad_size.build_args().is_err());
    }

    #[test]
    fn parse_event_line_handles_typed_events_and_fallbacks() {
        assert_eq!(
            parse_event_line(r#"@@EVENT:{"type":"lock_changed","locked":true}"#),
            WorkerEvent::LockChanged(true)
        );
        assert_eq!(
            parse_event_line(r#"@@EVENT:{"type":"shortcut_state","active":false}"#),
            WorkerEvent::ShortcutState(false)
        );
        assert_eq!(
            parse_event_line(
                r#"@@EVENT:{"type":"config_applied","session":"s1","revision":2,"config":{"density":0.7}}"#
            ),
            WorkerEvent::ConfigApplied {
                session: "s1".into(),
                revision: 2,
                config: json!({"density": 0.7}),
            }
        );
        assert_eq!(
            parse_event_line(r#"@@EVENT:{"type":"error","message":"Camera lost"}"#),
            WorkerEvent::Error("Camera lost".into())
        );
        assert_eq!(
            parse_event_line(r#"@@EVENT:{"type":"stopped","reason":"exited"}"#),
            WorkerEvent::Stopped("exited".into())
        );
        assert_eq!(
            parse_event_line("@@EVENT:{not json"),
            WorkerEvent::Log("@@EVENT:{not json".into())
        );
        assert_eq!(
            parse_event_line("plain log line\n"),
            WorkerEvent::Log("plain log line".into())
        );
    }

    #[test]
    fn mode_session_tracks_revisions_rejects_stale_acks_and_queues_commands() {
        let mut session = ModeSession::new();
        session.begin("sess-1", json!({"density": 0.55}));
        assert_eq!(session.update(&json!({"density": 0.7})), 1);
        assert_eq!(session.update(&json!({"blur": 22.0})), 2);

        // Wrong session or out-of-range revision is rejected.
        assert!(!session.ack("other", 2, &json!({"density": 0.7})));
        assert!(!session.ack("sess-1", 3, &json!({"density": 0.7})));
        assert!(!session.ack("sess-1", 1, &json!("not-an-object")));

        // Revision 1 accepted; duplicate or older revision 1 is rejected.
        assert!(session.ack("sess-1", 1, &json!({"density": 0.7})));
        assert!(!session.ack("sess-1", 1, &json!({"density": 0.7})));
        assert!(session.ack("sess-1", 2, &json!({"density": 0.7, "blur": 22.0})));

        let id = session.queue_command("undo", json!({}));
        let cmds = session.take_commands();
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0]["request_id"], id);
        assert_eq!(cmds[0]["name"], "undo");
        assert!(session.take_commands().is_empty());

        session.invalidate();
        assert!(session.session.is_empty());
        assert_eq!(session.revision, 0);
        assert_eq!(session.applied_revision, -1);
    }

    #[test]
    fn worker_handle_streams_events_and_stops_cleanly() {
        let mut handle = WorkerHandle::spawn_raw("cmd", &["/C", "findstr .*"]).unwrap();
        handle
            .send_command(r#"@@EVENT:{"type":"opening_camera"}"#)
            .unwrap();
        handle
            .send_command(r#"@@EVENT:{"type":"stopped","reason":"exited"}"#)
            .unwrap();
        let status = handle.stop(Duration::from_secs(3)).unwrap();
        assert!(status.success());
        let events = handle.drain_events();
        assert!(events.contains(&WorkerEvent::OpeningCamera));
        assert!(events.contains(&WorkerEvent::Stopped("exited".into())));
    }

    #[test]
    fn merge_telemetry_slot_coalesces_keys_in_place() {
        let slot = Mutex::new(None);
        merge_telemetry_slot(&slot, json!({"canUndo": true, "hands": 1}));
        merge_telemetry_slot(&slot, json!({"fps": 30.0, "hands": 2}));
        let merged = slot.lock().unwrap().take().unwrap();
        assert_eq!(merged["canUndo"], true);
        assert_eq!(merged["hands"], 2);
        assert_eq!(merged["fps"], 30.0);
        assert!(slot.lock().unwrap().is_none());
    }
}
