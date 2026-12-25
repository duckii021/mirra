//! Pure-Rust UI state, worker session orchestration, background probes, and unit tests.

use crate::app::{
    config,
    driver::{self, DriverStatus},
    models,
    registry::{self, ModeMeta, PoseMeta, MODES, POSE_CATALOG},
    worker::{
        ModeSession, WakeCallback, WorkerAction, WorkerEvent, WorkerHandle, WorkerLaunchSpec,
    },
};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const MAX_LOGS: usize = 400;
const PREFERRED_SIZES: &[&str] = &["1280x720", "1920x1080", "640x480", "2560x1440", "3840x2160"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveTab {
    Studio,
    Poses,
    Guide,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraChoice {
    pub index: usize,
    pub label: String,
    pub formats: Vec<String>,
}

pub enum BgJobResult {
    Cameras(Vec<CameraChoice>, Option<String>),
    Formats(usize, Vec<String>, Option<String>),
    DriverChanged(bool, String, DriverStatus),
}

pub struct MirraUiState {
    pub app_dir: PathBuf,
    pub core_exe: Option<PathBuf>,
    pub core_root: PathBuf,

    pub selected_mode_id: String,
    pub active_tab: ActiveTab,
    pub search: String,
    pub category: String,
    pub calibration_skips: HashSet<String>,
    pub asset_epoch: u64,

    pub cameras: Vec<CameraChoice>,
    pub camera_index: usize,
    pub video_sizes: Vec<String>,
    pub video_size: String,
    pub mirror: bool,

    pub driver: DriverStatus,
    pub calibration: Value,
    pub fog_config: Value,
    pub fog_applied: Value,
    pub fog_unknown_schema: bool,
    pub fog_error: Option<String>,
    pub fog_telemetry: Value,
    pub session: ModeSession,
    pub fog_patch_due: Option<Instant>,
    pub fog_dirty_since: Option<Instant>,
    pub fog_hold_active: bool,
    pub fog_hold_last_ping: Option<Instant>,

    pub worker: Option<WorkerHandle>,
    pub active_action: Option<WorkerAction>,
    pub worker_ready: bool,
    pub worker_reported_error: bool,
    pub worker_reported_stop: bool,
    pub locked: bool,
    pub shortcut_active: bool,
    pub status: String,
    pub logs: Vec<String>,
    pub logs_open: bool,
    pub has_unread_error: bool,

    pub probe_busy: bool,
    pub driver_busy: bool,
    pub cached_missing_runtime: Option<String>,
    bg_rx: Option<Receiver<BgJobResult>>,
    ui_wake: Option<WakeCallback>,
    ui_minimized: Arc<AtomicBool>,

    pub pending_calibration_action: Option<WorkerAction>,
    pub error_modal: Option<String>,
}

fn find_core_exe(app_dir: &Path) -> Option<PathBuf> {
    let exe_sibling = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join("mirra-core.exe")));
    [
        Some(app_dir.join("MirraCore").join("mirra-core.exe")),
        Some(
            app_dir
                .join("dist-native")
                .join("MirraCore")
                .join("mirra-core.exe"),
        ),
        exe_sibling,
    ]
    .into_iter()
    .flatten()
    .find(|p| p.is_file())
}

fn sort_sizes(raw: &[(u32, u32, u32)]) -> Vec<String> {
    let mut out = Vec::new();
    for &(w, h, _) in raw {
        if w > 0 && h > 0 {
            let label = format!("{w}x{h}");
            if !out.contains(&label) {
                out.push(label);
            }
        }
    }
    out.sort_by_key(|s| {
        PREFERRED_SIZES
            .iter()
            .position(|&p| p == s)
            .map_or((1usize, s.clone()), |i| (0usize, format!("{i:02}")))
    });
    out
}

impl MirraUiState {
    pub fn new(app_dir: PathBuf, initial_mode: &str) -> Self {
        let selected = if MODES.iter().any(|m| m.id == initial_mode) {
            initial_mode.to_owned()
        } else {
            MODES[0].id.to_owned()
        };
        let core_exe = find_core_exe(&app_dir);
        let core_root = core_exe
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| app_dir.clone());

        let cameras = (0..4)
            .map(|i| CameraChoice {
                index: i,
                label: if i == 0 {
                    "0 · Mặc định".into()
                } else {
                    i.to_string()
                },
                formats: vec![],
            })
            .collect();

        let fog_loaded = config::load_fog_config(&app_dir);
        let fog_config = fog_loaded["config"].clone();
        let fog_unknown_schema = fog_loaded["unknown_schema"] == true;
        let fog_error = fog_loaded["error"].as_str().map(str::to_owned);

        let mut state = Self {
            app_dir: app_dir.clone(),
            core_exe,
            core_root,
            selected_mode_id: selected,
            active_tab: ActiveTab::Studio,
            search: String::new(),
            category: "Tất cả".into(),
            calibration_skips: HashSet::new(),
            asset_epoch: 0,
            cameras,
            camera_index: 0,
            video_sizes: vec!["1280x720".into(), "640x480".into()],
            video_size: "1280x720".into(),
            mirror: true,
            driver: driver::detect_driver(),
            calibration: config::calibration_info(&app_dir),
            fog_config: fog_config.clone(),
            fog_applied: fog_config,
            fog_unknown_schema,
            fog_error,
            fog_telemetry: json!({}),
            session: ModeSession::new(),
            fog_patch_due: None,
            fog_dirty_since: None,
            fog_hold_active: false,
            fog_hold_last_ping: None,
            worker: None,
            active_action: None,
            worker_ready: false,
            worker_reported_error: false,
            worker_reported_stop: false,
            locked: false,
            shortcut_active: false,
            status: "Sẵn sàng".into(),
            logs: Vec::new(),
            logs_open: false,
            has_unread_error: false,
            probe_busy: false,
            driver_busy: false,
            cached_missing_runtime: None,
            bg_rx: None,
            ui_wake: None,
            ui_minimized: Arc::new(AtomicBool::new(false)),
            pending_calibration_action: None,
            error_modal: None,
        };
        state.refresh_runtime_readiness();
        state.push_log("Khởi động Mirra hoàn tất. Sẵn sàng sử dụng.");
        state
    }

    pub fn current_mode(&self) -> &'static ModeMeta {
        MODES
            .iter()
            .find(|m| m.id == self.selected_mode_id)
            .unwrap_or(&MODES[0])
    }

    pub fn is_running(&self) -> bool {
        self.worker.is_some()
    }

    pub fn is_streaming(&self) -> bool {
        self.is_running()
            && matches!(
                self.active_action,
                Some(WorkerAction::Preview | WorkerAction::Vcam)
            )
    }

    pub fn supports_poses(&self) -> bool {
        self.selected_mode_id == "reaction"
    }

    pub fn calibrated(&self) -> bool {
        self.calibration["calibrated"] == true
    }

    pub fn shortcut_text(&self) -> &str {
        let mode = self.current_mode();
        if self.shortcut_active {
            mode.shortcut_active_label
                .or(mode.shortcut_label)
                .unwrap_or("")
        } else {
            mode.shortcut_label.unwrap_or("")
        }
    }

    pub fn shortcut_enabled(&self) -> bool {
        let mode = self.current_mode();
        self.is_streaming()
            && mode.shortcut_label.is_some()
            && !self.locked
            && !(mode.shortcut_one_shot && self.shortcut_active)
    }

    /// Check whether `mirra-core.exe`, `libmediapipe.dll`, and the mode's required models are present.
    pub fn missing_runtime_reason(&self) -> Option<String> {
        let Some(_) = &self.core_exe else {
            return Some(
                "Chưa tìm thấy MirraCore/mirra-core.exe. Hãy chạy build_core.ps1 hoặc dùng bản phát hành đầy đủ.".into(),
            );
        };
        if !models::has_mediapipe_dll(&self.core_root, &self.app_dir) {
            return Some("Thiếu thư viện libmediapipe.dll trong MirraCore.".into());
        }
        let mode = self.current_mode();
        let (ok, missing) =
            models::mode_readiness(&self.core_root, &self.app_dir, mode.required_models);
        if !ok {
            return Some(format!(
                "Thiếu model cho {}: {}",
                mode.name,
                missing.join(", ")
            ));
        }
        None
    }

    pub fn refresh_runtime_readiness(&mut self) {
        self.cached_missing_runtime = self.missing_runtime_reason();
    }

    pub fn set_ui_hooks(&mut self, wake: WakeCallback, minimized: Arc<AtomicBool>) {
        self.ui_wake = Some(wake);
        self.ui_minimized = minimized;
    }

    pub fn set_logs_open(&mut self, open: bool) {
        self.logs_open = open;
        if open {
            self.has_unread_error = false;
        }
    }

    pub fn push_log(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
        if self.logs.len() > MAX_LOGS {
            let drop_count = self.logs.len() - MAX_LOGS;
            self.logs.drain(..drop_count);
        }
    }

    pub fn select_mode(&mut self, mode_id: &str) {
        if self.is_running() || !MODES.iter().any(|m| m.id == mode_id) {
            return;
        }
        self.flush_fog_save();
        self.selected_mode_id = mode_id.to_owned();
        self.active_tab = ActiveTab::Studio;
        self.search.clear();
        self.category = "Tất cả".into();
        self.locked = false;
        self.shortcut_active = false;
        self.calibration = config::calibration_info(&self.app_dir);
        self.refresh_runtime_readiness();
    }

    pub fn request_action(&mut self, action: WorkerAction) {
        if self.is_running() || self.probe_busy || self.driver_busy {
            return;
        }
        self.refresh_runtime_readiness();
        if let Some(reason) = self.cached_missing_runtime.clone() {
            self.status = reason.clone();
            self.push_log(&reason);
            if !self.logs_open {
                self.has_unread_error = true;
            }
            self.error_modal = Some(reason);
            return;
        }
        if action == WorkerAction::Vcam && !self.driver.installed {
            self.start_action(action);
            return;
        }
        let mode = self.current_mode();
        if action != WorkerAction::Calibrate
            && mode.supports_calibration
            && !self.calibrated()
            && !self.calibration_skips.contains(mode.id)
        {
            self.pending_calibration_action = Some(action);
            return;
        }
        self.start_action(action);
    }

    pub fn skip_calibration_and_start(&mut self) {
        if let Some(action) = self.pending_calibration_action.take() {
            self.calibration_skips.insert(self.selected_mode_id.clone());
            self.start_action(action);
        }
    }

    pub fn start_action(&mut self, action: WorkerAction) {
        if self.is_running() || self.probe_busy || self.driver_busy {
            return;
        }
        if action == WorkerAction::Vcam && !self.driver.installed {
            let msg = "Chưa có driver camera ảo — dùng Preview hoặc cài driver.".to_owned();
            self.status = msg.clone();
            self.push_log(&msg);
            if !self.logs_open {
                self.has_unread_error = true;
            }
            self.error_modal = Some(msg);
            return;
        }
        let Some(exe) = self.core_exe.clone() else {
            let msg = "Chưa tìm thấy MirraCore/mirra-core.exe.".to_owned();
            self.status = msg.clone();
            self.push_log(&msg);
            if !self.logs_open {
                self.has_unread_error = true;
            }
            self.error_modal = Some(msg);
            return;
        };

        let spec = WorkerLaunchSpec {
            exe,
            mode: self.selected_mode_id.clone(),
            action,
            camera: self.camera_index,
            size: self.video_size.clone(),
            mirror: self.mirror,
            app_dir: self.app_dir.clone(),
        };
        match WorkerHandle::spawn_with_hooks(&spec, self.ui_wake.clone(), self.ui_minimized.clone())
        {
            Ok(handle) => {
                self.worker = Some(handle);
                self.active_action = Some(action);
                self.worker_ready = false;
                self.worker_reported_error = false;
                self.worker_reported_stop = false;
                self.locked = false;
                self.shortcut_active = false;
                self.fog_hold_active = false;
                self.fog_telemetry = json!({});
                self.session.invalidate();
                self.status = "Đang khởi động…".into();
                let mode_title = self.current_mode().name;
                let action_label = match action {
                    WorkerAction::Preview => "Preview",
                    WorkerAction::Vcam => "Camera Ảo",
                    WorkerAction::Calibrate => "Hiệu chỉnh",
                };
                self.push_log(format!(
                    "Khởi chạy {mode_title} ({action_label}, Cam {}, {}).",
                    self.camera_index, self.video_size
                ));
            }
            Err(err) => {
                let msg = format!("Không thể mở worker: {err}");
                self.status = msg.clone();
                self.push_log(&msg);
                if !self.logs_open {
                    self.has_unread_error = true;
                }
                self.error_modal = Some(msg);
            }
        }
    }

    pub fn send_command(&mut self, command: &str) {
        if let Some(worker) = &mut self.worker {
            if let Err(err) = worker.send_command(command) {
                self.push_log(format!("Lỗi gửi lệnh '{command}': {err}"));
            }
        }
    }

    pub fn stop_worker(&mut self) {
        self.flush_fog_patch();
        self.fog_hold_active = false;
        if let Some(mut handle) = self.worker.take() {
            self.push_log("Đã gửi lệnh dừng phiên đang chạy.");
            let _ = handle.stop(Duration::from_secs(3));
            for ev in handle.drain_events() {
                self.consume_event(ev);
            }
        }
        self.finish_worker_state("Đã dừng");
    }

    fn finish_worker_state(&mut self, status: &str) {
        self.flush_fog_save();
        self.worker = None;
        self.active_action = None;
        self.worker_ready = false;
        self.worker_reported_error = false;
        self.worker_reported_stop = false;
        self.locked = false;
        self.shortcut_active = false;
        self.fog_hold_active = false;
        self.fog_hold_last_ping = None;
        self.fog_telemetry = Value::Null;
        self.session.invalidate();
        self.calibration = config::calibration_info(&self.app_dir);
        self.status = status.to_owned();
    }

    pub fn consume_event(&mut self, event: WorkerEvent) {
        match event {
            WorkerEvent::OpeningCamera => {
                self.status = "Đang mở camera…".into();
                self.push_log("Đang mở webcam…");
            }
            WorkerEvent::RunningPreview => {
                self.status = "Đang chạy Preview".into();
                self.worker_ready = true;
                self.push_log(format!("Đang chạy Preview ({}).", self.current_mode().name));
            }
            WorkerEvent::RunningVcam => {
                self.status = "Đang phát Camera Ảo".into();
                self.worker_ready = true;
                self.push_log("Đang phát Camera Ảo (Unity Video Capture).");
            }
            WorkerEvent::Calibrating => {
                self.status = "Đang hiệu chỉnh khuôn mặt…".into();
                self.push_log("Đang hiệu chỉnh khuôn mặt trung tính (7s)…");
            }
            WorkerEvent::Calibrated(_) => {
                self.calibration = config::calibration_info(&self.app_dir);
                self.status = "Đã lưu hiệu chỉnh".into();
                self.push_log("Hiệu chỉnh khuôn mặt hoàn tất.");
            }
            WorkerEvent::CalibrationFinished => {
                self.status = if self.active_action == Some(WorkerAction::Vcam) {
                    "Đang phát Camera Ảo".into()
                } else {
                    "Đang chạy Preview".into()
                };
            }
            WorkerEvent::LockChanged(locked) => {
                self.locked = locked;
                self.push_log(if locked {
                    "Đã khóa trạng thái cảnh."
                } else {
                    "Đã mở khóa trạng thái cảnh."
                });
            }
            WorkerEvent::ShortcutState(active) => {
                self.shortcut_active = active;
            }
            WorkerEvent::WorkerReady(sess_id) => {
                self.session.begin(sess_id, self.fog_config.clone());
                let line = self.session.configuration_line();
                self.send_command(&line);
            }
            WorkerEvent::ConfigApplied {
                session,
                revision,
                config,
            } => {
                if self.session.ack(&session, revision, &config) {
                    self.fog_applied = config;
                }
            }
            WorkerEvent::Telemetry(val) => {
                if let serde_json::Value::Object(incoming) = val {
                    if !self.fog_telemetry.is_object() {
                        self.fog_telemetry = serde_json::Value::Object(serde_json::Map::new());
                    }
                    if let Some(target) = self.fog_telemetry.as_object_mut() {
                        for (k, v) in incoming {
                            target.insert(k, v);
                        }
                    }
                }
            }
            WorkerEvent::Warning(msg) => {
                self.push_log(msg);
                if !self.logs_open {
                    self.has_unread_error = true;
                }
            }
            WorkerEvent::Error(msg) => {
                self.worker_reported_error = true;
                self.status = msg.clone();
                self.push_log(&msg);
                if !self.logs_open {
                    self.has_unread_error = true;
                }
                self.error_modal = Some(msg);
            }
            WorkerEvent::Stopped(reason) => {
                self.worker_reported_stop = true;
                if reason == "error" {
                    self.push_log("Phiên đã dừng vì lỗi.");
                    if self.status == "Đang khởi động…" {
                        self.status = "Tiến trình dừng vì lỗi; xem Logs.".into();
                    }
                } else {
                    self.push_log("Phiên đã dừng.");
                    self.status = "Đã dừng".into();
                }
            }
            WorkerEvent::Other(val) => {
                let kind = val.get("type").and_then(Value::as_str).unwrap_or("");
                match kind {
                    "camera_disconnected" => {
                        self.push_log("Mất kết nối webcam — đang thử kết nối lại…");
                    }
                    "camera_reconnected" => {
                        self.push_log("Đã kết nối lại webcam.");
                    }
                    "command_done"
                        if val.get("name").and_then(Value::as_str) == Some("save_png") =>
                    {
                        let path = val.get("path").and_then(Value::as_str).unwrap_or("");
                        if path.is_empty() {
                            self.push_log("Đã lưu ảnh PNG.");
                        } else {
                            self.push_log(format!("Đã lưu ảnh PNG: {path}"));
                        }
                    }
                    "command_error" => {
                        let msg = val
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("Không rõ nguyên nhân");
                        self.push_log(format!("Lỗi lệnh: {msg}"));
                        if !self.logs_open {
                            self.has_unread_error = true;
                        }
                    }
                    _ => {}
                }
            }
            WorkerEvent::Log(line) => {
                if !line.trim().is_empty() {
                    self.push_log(line);
                }
            }
        }
    }

    pub fn poll_background_and_worker(&mut self) {
        let bg_items: Vec<BgJobResult> = self
            .bg_rx
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        if !bg_items.is_empty() {
            self.bg_rx = None;
            for item in bg_items {
                match item {
                    BgJobResult::Cameras(found, err) => {
                        self.probe_busy = false;
                        if !found.is_empty() {
                            self.cameras = found;
                            if let Some(sel) =
                                self.cameras.iter().find(|c| c.index == self.camera_index)
                            {
                                if !sel.formats.is_empty() {
                                    self.video_sizes = sel.formats.clone();
                                }
                            } else {
                                self.camera_index = self.cameras[0].index;
                                if !self.cameras[0].formats.is_empty() {
                                    self.video_sizes = self.cameras[0].formats.clone();
                                }
                            }
                            if !self.video_sizes.contains(&self.video_size) {
                                self.video_size = self.video_sizes[0].clone();
                            }
                            self.push_log(format!("Tìm thấy {} webcam.", self.cameras.len()));
                        } else {
                            self.push_log(err.unwrap_or_else(|| {
                                "Không tìm thấy webcam; bạn vẫn có thể chọn chỉ số thủ công.".into()
                            }));
                        }
                    }
                    BgJobResult::Formats(idx, found, err) => {
                        self.probe_busy = false;
                        if idx == self.camera_index && !found.is_empty() {
                            self.video_sizes = found.clone();
                            if !self.video_sizes.contains(&self.video_size) {
                                self.video_size = self.video_sizes[0].clone();
                            }
                            self.push_log(format!(
                                "Độ phân giải camera đã xác minh: {}",
                                found.join(", ")
                            ));
                        } else {
                            self.push_log(err.unwrap_or_else(|| {
                                "Chưa xác minh được độ phân giải. Có thể chọn mức yêu cầu và kiểm tra lúc chạy.".into()
                            }));
                        }
                    }
                    BgJobResult::DriverChanged(_ok, msg, status) => {
                        self.driver_busy = false;
                        self.driver = status;
                        self.push_log(msg);
                    }
                }
            }
        }

        let mut drained = Vec::new();
        let mut exited = false;
        if let Some(worker) = &mut self.worker {
            drained = worker.drain_events();
            if !worker.is_running() {
                exited = true;
            }
        }
        for ev in drained {
            self.consume_event(ev);
        }
        if exited {
            let mut exit_status = None;
            if let Some(mut handle) = self.worker.take() {
                exit_status = handle.stop(Duration::from_millis(50)).ok();
                for ev in handle.drain_events() {
                    self.consume_event(ev);
                }
            }
            if let Some(status) = exit_status.filter(|s| !s.success()) {
                if !self.worker_reported_error {
                    let code = status
                        .code()
                        .map_or_else(|| "không rõ".into(), |c| c.to_string());
                    let msg = format!(
                        "Tiến trình mirra-core thoát bất thường (mã {code}). Mở Nhật ký để xem chi tiết."
                    );
                    self.status = msg.clone();
                    self.push_log(&msg);
                    if !self.logs_open {
                        self.has_unread_error = true;
                    }
                    self.error_modal = Some(msg);
                }
            }
            let keep_status = self.status.clone();
            self.finish_worker_state(&keep_status);
        }

        let now = Instant::now();
        if self.fog_patch_due.is_some_and(|t| now >= t) {
            self.flush_fog_patch();
        }
        if self.fog_dirty_since.is_some_and(|t| now >= t)
            || (self.ui_minimized.load(Ordering::Relaxed) && self.fog_dirty_since.is_some())
        {
            self.flush_fog_save();
        }
        if self.fog_hold_active
            && self
                .fog_hold_last_ping
                .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(150))
        {
            self.send_fog_command("fog_hold", json!({"active": true}));
            self.fog_hold_last_ping = Some(now);
        }
    }

    pub fn fog_num(&self, key: &str) -> f64 {
        self.fog_config[key].as_f64().unwrap_or(0.0)
    }

    pub fn fog_bool(&self, key: &str) -> bool {
        self.fog_config[key] == true
    }

    pub fn update_fog_setting(&mut self, key: &str, value: Value) {
        let mut candidate = crate::modes::Settings::default();
        if candidate.apply(&self.fog_config).is_err() {
            candidate = crate::modes::Settings::default();
        }
        let patch = json!({ key: value });
        if let Err(err) = candidate.apply(&patch) {
            self.fog_error = Some(err);
            return;
        }
        self.fog_error = None;
        self.fog_config = candidate.0;
        let now = Instant::now();
        self.fog_dirty_since = Some(now + Duration::from_millis(450));
        if self.is_running() && !self.session.session.is_empty() {
            self.session.update(&patch);
            self.fog_patch_due = Some(now + Duration::from_millis(40));
        } else {
            self.fog_applied = self.fog_config.clone();
        }
    }

    pub fn flush_fog_patch(&mut self) {
        self.fog_patch_due = None;
        if self.is_running() && !self.session.session.is_empty() {
            let line = self.session.configuration_line();
            self.send_command(&line);
        }
    }

    pub fn flush_fog_save(&mut self) {
        if self.fog_dirty_since.take().is_none() {
            return;
        }
        match config::save_fog_config(&self.app_dir, &self.fog_config, false) {
            Ok(saved) => {
                self.fog_unknown_schema = saved["unknown_schema"] == true;
                self.fog_error = saved["error"].as_str().map(str::to_owned);
            }
            Err(err) => {
                self.fog_error = Some(err);
            }
        }
    }

    pub fn reset_fog_defaults(&mut self) {
        let defaults = crate::modes::Settings::default().0;
        match config::save_fog_config(&self.app_dir, &defaults, true) {
            Ok(saved) => {
                self.fog_config = saved["config"].clone();
                self.fog_unknown_schema = false;
                self.fog_error = None;
                self.fog_dirty_since = None;
                if self.is_running() && !self.session.session.is_empty() {
                    self.session.update(&self.fog_config.clone());
                    self.flush_fog_patch();
                } else {
                    self.fog_applied = self.fog_config.clone();
                }
            }
            Err(err) => {
                self.fog_error = Some(err);
            }
        }
    }

    pub fn send_fog_command(&mut self, name: &str, payload: Value) {
        if !self.is_running() || self.session.session.is_empty() {
            return;
        }
        self.session.queue_command(name, payload);
        for cmd in self.session.take_commands() {
            self.send_command(&cmd.to_string());
        }
    }

    pub fn start_camera_probe(&mut self) {
        if self.is_running() || self.probe_busy || self.driver_busy {
            return;
        }
        self.probe_busy = true;
        let (tx, rx) = mpsc::channel();
        self.bg_rx = Some(rx);
        let wake = self.ui_wake.clone();
        thread::spawn(move || {
            let result = (|| -> Result<(Vec<CameraChoice>, Option<String>), String> {
                let session = crate::camera::Session::start().map_err(|e| e.to_string())?;
                let devices = session.devices().map_err(|e| e.to_string())?;
                let mut found = Vec::new();
                for (idx, device) in devices.iter().enumerate() {
                    let Ok(formats) = crate::camera::formats(device) else {
                        continue;
                    };
                    let sizes = sort_sizes(&formats);
                    if sizes.is_empty() {
                        continue;
                    }
                    let name = crate::camera::name(device).unwrap_or_else(|_| idx.to_string());
                    let pref = if sizes.iter().any(|s| s == "1280x720") {
                        "1280x720"
                    } else {
                        &sizes[0]
                    };
                    found.push(CameraChoice {
                        index: idx,
                        label: format!("{idx} · {pref} ({name})"),
                        formats: sizes,
                    });
                }
                Ok((found, None))
            })();
            let msg = match result {
                Ok((cams, err)) => BgJobResult::Cameras(cams, err),
                Err(err) => BgJobResult::Cameras(Vec::new(), Some(err)),
            };
            let _ = tx.send(msg);
            if let Some(w) = wake {
                w();
            }
        });
    }

    pub fn start_format_probe(&mut self) {
        if self.is_running() || self.probe_busy || self.driver_busy {
            return;
        }
        let target_index = self.camera_index;
        self.probe_busy = true;
        let (tx, rx) = mpsc::channel();
        self.bg_rx = Some(rx);
        let wake = self.ui_wake.clone();
        thread::spawn(move || {
            let result = (|| -> Result<Vec<String>, String> {
                let session = crate::camera::Session::start().map_err(|e| e.to_string())?;
                let devices = session.devices().map_err(|e| e.to_string())?;
                let device = devices
                    .get(target_index)
                    .ok_or_else(|| format!("Không tìm thấy webcam #{target_index}"))?;
                let formats = crate::camera::formats(device).map_err(|e| e.to_string())?;
                Ok(sort_sizes(&formats))
            })();
            let msg = match result {
                Ok(sizes) => BgJobResult::Formats(target_index, sizes, None),
                Err(err) => BgJobResult::Formats(target_index, Vec::new(), Some(err)),
            };
            let _ = tx.send(msg);
            if let Some(w) = wake {
                w();
            }
        });
    }

    pub fn start_driver_change(&mut self, install: bool) {
        if self.is_running() || self.probe_busy || self.driver_busy {
            return;
        }
        self.driver_busy = true;
        let app_dir = self.app_dir.clone();
        let (tx, rx) = mpsc::channel();
        self.bg_rx = Some(rx);
        let wake = self.ui_wake.clone();
        thread::spawn(move || {
            let (ok, message, status) = driver::change_driver(&app_dir, install);
            let _ = tx.send(BgJobResult::DriverChanged(ok, message, status));
            if let Some(w) = wake {
                w();
            }
        });
    }

    pub fn visible_poses(&self) -> Vec<&'static PoseMeta> {
        let q = self.search.trim().to_lowercase();
        POSE_CATALOG
            .iter()
            .filter(|p| {
                let cat_ok = self.category == "Tất cả" || p.category == self.category;
                if !cat_ok {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                p.title.to_lowercase().contains(&q) || p.how_to.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn pose_categories(&self) -> Vec<&'static str> {
        let mut cats = vec!["Tất cả"];
        for p in POSE_CATALOG {
            if !cats.contains(&p.category) {
                cats.push(p.category);
            }
        }
        cats
    }

    pub fn reaction_asset_path(&self, pose_id: &str) -> Option<PathBuf> {
        registry::resolve_reaction_asset(&self.app_dir, pose_id)
    }

    pub fn open_assets_folder(&self) {
        if let Some(sub) = self.current_mode().assets_subdir {
            let dir = self.app_dir.join("assets").join(sub);
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::process::Command::new("explorer").arg(&dir).spawn();
        }
    }

    pub fn needs_active_repaint(&self) -> bool {
        self.is_running()
            || self.probe_busy
            || self.driver_busy
            || self.fog_patch_due.is_some()
            || self.fog_dirty_since.is_some()
            || self.fog_hold_active
    }

    pub fn next_repaint_delay(&self, minimized: bool) -> Option<Duration> {
        if minimized {
            return None;
        }
        if self.fog_hold_active {
            return Some(Duration::from_millis(120));
        }
        let earliest = match (self.fog_patch_due, self.fog_dirty_since) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if let Some(deadline) = earliest {
            return Some(
                deadline
                    .saturating_duration_since(Instant::now())
                    .max(Duration::from_millis(16)),
            );
        }
        if self.probe_busy || self.driver_busy {
            return Some(Duration::from_millis(400));
        }
        if self.is_running() {
            return Some(Duration::from_millis(1000));
        }
        None
    }

    pub fn shutdown(&mut self) {
        self.flush_fog_save();
        if self.is_running() {
            self.stop_worker();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mirra-ui-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn ui_state_initializes_and_resets_transient_flags_on_mode_switch() {
        let dir = scratch_dir("init");
        let mut state = MirraUiState::new(dir.clone(), "reaction");
        assert_eq!(state.selected_mode_id, "reaction");
        assert_eq!(state.active_tab, ActiveTab::Studio);
        assert!(!state.logs_open);
        assert!(!state.has_unread_error);
        assert!(state.supports_poses());
        assert_eq!(state.visible_poses().len(), 14);

        state.locked = true;
        state.shortcut_active = true;
        state.search = "tim".into();
        state.select_mode("christmas_tree");
        assert_eq!(state.selected_mode_id, "christmas_tree");
        assert!(!state.supports_poses());
        assert!(!state.locked && !state.shortcut_active);
        assert!(state.search.is_empty());
        assert_eq!(state.shortcut_text(), "Bật đèn (T)");

        state.shortcut_active = true;
        assert_eq!(state.shortcut_text(), "Tắt đèn (T)");

        state.select_mode("snowman");
        assert_eq!(state.shortcut_text(), "Làm tan (T)");
        state.shortcut_active = true;
        assert_eq!(state.shortcut_text(), "Đang tan…");
        assert!(!state.shortcut_enabled());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pose_filtering_and_log_cap_work_as_expected() {
        let dir = scratch_dir("filter");
        let mut state = MirraUiState::new(dir.clone(), "reaction");

        state.category = "1 tay".into();
        assert_eq!(state.visible_poses().len(), 3);
        state.search = "mũi".into();
        assert_eq!(state.visible_poses().len(), 2);
        state.search = "bịt mũi".into();
        assert_eq!(state.visible_poses().len(), 1);
        assert_eq!(state.visible_poses()[0].id, "nose_closed");

        for i in 0..450 {
            state.push_log(format!("line {i}"));
        }
        assert_eq!(state.logs.len(), MAX_LOGS);
        assert_eq!(state.logs.last().unwrap(), "line 449");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn worker_events_and_fog_config_updates_sync_cleanly() {
        let dir = scratch_dir("events");
        let mut state = MirraUiState::new(dir.clone(), "fog_mirror");
        assert_eq!(state.fog_num("density"), 0.55);

        state.update_fog_setting("density", json!(0.82));
        assert_eq!(state.fog_num("density"), 0.82);
        state.flush_fog_save();
        let reloaded = config::load_fog_config(&dir);
        assert_eq!(reloaded["config"]["density"], 0.82);

        state.consume_event(WorkerEvent::WorkerReady("s1".into()));
        assert_eq!(state.session.session, "s1");

        state.consume_event(WorkerEvent::RunningPreview);
        assert_eq!(state.status, "Đang chạy Preview");
        assert!(state.worker_ready);

        state.consume_event(WorkerEvent::LockChanged(true));
        assert!(state.locked);
        state.consume_event(WorkerEvent::ShortcutState(true));
        assert!(state.shortcut_active);
        state.consume_event(WorkerEvent::Telemetry(
            json!({"canUndo": true, "hands": 1, "fogHands": 0}),
        ));
        state.consume_event(WorkerEvent::Telemetry(
            json!({"fps": 30.0, "tracking": {"hands": 1}}),
        ));
        assert_eq!(state.fog_telemetry["canUndo"], true);
        assert_eq!(state.fog_telemetry["hands"], 1);
        assert_eq!(state.fog_telemetry["fps"], 30.0);

        state.consume_event(WorkerEvent::Other(json!({"type": "camera_disconnected"})));
        assert!(state.logs.iter().any(|l| l.contains("Mất kết nối webcam")));

        state.consume_event(WorkerEvent::Other(json!({
            "type": "command_error",
            "message": "Không lưu được"
        })));
        assert!(state
            .logs
            .iter()
            .any(|l| l.contains("Lỗi lệnh: Không lưu được")));
        assert!(state.has_unread_error);

        state.consume_event(WorkerEvent::Error("Cam failed".into()));
        assert!(state.worker_reported_error);
        assert_eq!(state.error_modal.as_deref(), Some("Cam failed"));
        assert!(state.has_unread_error);
        state.set_logs_open(true);
        assert!(state.logs_open);
        assert!(!state.has_unread_error);

        state.reset_fog_defaults();
        assert_eq!(state.fog_num("density"), 0.55);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn next_repaint_delay_stops_when_minimized_or_idle() {
        let dir = scratch_dir("repaint");
        let mut state = MirraUiState::new(dir.clone(), "fog_mirror");
        assert_eq!(state.next_repaint_delay(false), None);
        assert_eq!(state.next_repaint_delay(true), None);

        state.probe_busy = true;
        assert_eq!(
            state.next_repaint_delay(false),
            Some(Duration::from_millis(400))
        );
        assert_eq!(state.next_repaint_delay(true), None);

        state.probe_busy = false;
        state.driver_busy = true;
        assert_eq!(
            state.next_repaint_delay(false),
            Some(Duration::from_millis(400))
        );
        assert_eq!(state.next_repaint_delay(true), None);

        state.driver_busy = false;
        state.fog_hold_active = true;
        assert_eq!(
            state.next_repaint_delay(false),
            Some(Duration::from_millis(120))
        );
        assert_eq!(state.next_repaint_delay(true), None);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
