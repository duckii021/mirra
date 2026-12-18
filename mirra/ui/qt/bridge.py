"""Qt view model and asynchronous adapter to the existing Python workers."""

import json
from pathlib import Path
import threading
import re

from PySide6.QtCore import QObject, Property, QProcess, QTimer, QUrl, Signal, Slot
from PySide6.QtGui import QDesktopServices, QGuiApplication

from mirra import __version__
from mirra.core.native_worker import probe_native_cameras, probe_native_formats
from mirra.core.paths import get_app_dir, get_bundle_dir, resolve_mode_assets_dir
from mirra.modes import DEFAULT_MODE_ID, MODE_REGISTRY, ModeSpec
from mirra.platform.windows import detect_virtual_camera_driver, get_driver_scripts, run_elevated_batch
from mirra.ui.worker import build_worker_cmd
from .mode_controls import ModeControls


def _preferred_camera_size(formats: list) -> tuple[int, int] | None:
    valid: list[tuple[int, int]] = []
    for entry in formats:
        if isinstance(entry, (list, tuple)) and len(entry) >= 2:
            try:
                w, h = int(entry[0]), int(entry[1])
            except (TypeError, ValueError):
                continue
            if w > 0 and h > 0:
                valid.append((w, h))
    if not valid:
        return None
    if (1280, 720) in valid:
        return (1280, 720)
    return max(valid, key=lambda wh: wh[0] * wh[1])


def probe_cameras() -> list[tuple[int, int, int]]:
    native = []
    for cam in probe_native_cameras():
        if cam.get("error"):
            continue
        size = _preferred_camera_size(cam.get("formats") or [])
        if size is not None and isinstance(cam.get("index"), int):
            native.append((cam["index"], size[0], size[1]))
    if native:
        return native

    from mirra.core.camera import probe_cameras as probe

    return probe()


def probe_camera_formats(index: int) -> list[str]:
    native = probe_native_formats(index)
    if native:
        return native

    from mirra.core.camera import CameraFormat, probe_camera_formats as probe

    candidates = [CameraFormat(w, h) for w, h in [(640, 480), (1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)]]
    return [f"{mode.width}x{mode.height}" for mode in probe(index, candidates)]


class QtController(QObject):
    stateChanged = Signal()
    contentChanged = Signal()
    logsChanged = Signal()
    driverDone = Signal(bool, str)
    camerasDone = Signal(object, str)
    settingsChanged = Signal()
    calibrationRequested = Signal(str)
    errorRaised = Signal(str)
    formatsDone = Signal(object, str, int)
    saveFileRequested = Signal(str)
    formatConfirmationRequested = Signal(int, int)

    def __init__(self, parent=None, *, mode_specs: tuple[ModeSpec, ...] | None = None,
                 initial_mode: str = DEFAULT_MODE_ID):
        super().__init__(parent)
        self._modes = MODE_REGISTRY if mode_specs is None else mode_specs
        if not self._modes:
            raise ValueError("At least one camera mode must be registered")
        self._mode = next((mode for mode in self._modes if mode.id == initial_mode), self._modes[0])
        self._camera = 0
        self._size = "1280x720"
        self._video_sizes = ["1280x720", "640x480"]
        self._format_request = None
        self._save_request = None
        self._mirror = True
        self._use_native = True
        self._locked = False
        self._shortcut_active = False
        self._status = "Sẵn sàng"
        self._logs = []
        self._buffer = b""
        self._driver_busy = False
        self._probe_busy = False
        self._closing = False
        self._cameras = [{"cameraIndex": i, "label": "0 · Mặc định" if i == 0 else str(i)} for i in range(4)]
        self._calibration_skips = set()
        self._generation = 0
        self._stopping_generation = None
        self._action = ""
        self._content = self._load_content()
        self._driver = detect_virtual_camera_driver()
        self._calibration = self._mode.calibration_info(get_app_dir())
        self.process = QProcess(self)
        self.process.setProcessChannelMode(QProcess.ProcessChannelMode.MergedChannels)
        self.process.readyReadStandardOutput.connect(self._read_output)
        self.process.started.connect(self.stateChanged)
        self.process.finished.connect(self._finished)
        self.process.errorOccurred.connect(self._process_error)
        self.driverDone.connect(self._driver_finished)
        self.camerasDone.connect(self._cameras_finished)
        self.formatsDone.connect(self._formats_finished)
        self._controls = ModeControls(self)
        self._controls.errorRaised.connect(self.errorRaised)
        self._controls.set_spec(self._mode.load_config_spec)
        self._stop_timer = QTimer(self)
        self._stop_timer.setSingleShot(True)
        self._stop_timer.setInterval(3000)
        self._stop_timer.timeout.connect(self._terminate_stalled_worker)
        self._kill_timer = QTimer(self)
        self._kill_timer.setSingleShot(True)
        self._kill_timer.setInterval(1000)
        self._kill_timer.timeout.connect(self._kill_stalled_worker)
        self._log("Khởi động Mirra hoàn tất. Sẵn sàng sử dụng.")

    def _load_content(self):
        data = self._mode.load_qt_content() if self._mode.load_qt_content else {}
        self._native_path = self._mode.native_worker() if self._mode.native_worker else None
        return {"poses": data.get("poses", []), "guide": data.get("guide", []),
                "actions": data.get("actions", self._generic_actions())}

    def _generic_actions(self):
        actions = []
        if self._mode.supports_calibration:
            actions.append({"actionId": "calibrate", "tag": "THIẾT LẬP", "title": "Hiệu chỉnh",
                            "description": "Hiệu chỉnh theo hướng dẫn của chế độ đang chọn.",
                            "buttonText": "Hiệu chỉnh", "accent": "#c98200"})
        actions.extend([
            {"actionId": "preview", "tag": "XEM TRƯỚC", "title": "Preview",
             "description": "Xem kết quả xử lý trên máy, chưa phát ra camera ảo.", "buttonText": "Chạy Preview", "accent": "#0284c7"},
            {"actionId": "vcam", "tag": "CAMERA ẢO", "title": "Bật Camera Ảo",
             "description": "Phát kết quả xử lý để dùng trong ứng dụng họp.", "buttonText": "Bật Camera Ảo", "accent": "#6366f1"},
        ])
        return actions

    @Property(str, constant=True)
    def version(self):
        return __version__

    @Property("QVariantList", constant=True)
    def modes(self):
        return [{"modeId": mode.id, "name": mode.name} for mode in self._modes]

    @Property(str, constant=True)
    def logoUrl(self):
        return (Path(get_bundle_dir()) / "build_assets/logo.png").as_uri()

    @Property("QVariantList", notify=contentChanged)
    def actions(self):
        return self._content["actions"]

    @Property("QVariantList", notify=settingsChanged)
    def cameras(self):
        return self._cameras

    @Property(int, notify=settingsChanged)
    def cameraSelectionIndex(self):
        return next((i for i, camera in enumerate(self._cameras) if camera["cameraIndex"] == self._camera), 0)

    @Property(str, notify=settingsChanged)
    def videoSize(self):
        return self._size

    @Property(bool, notify=settingsChanged)
    def mirror(self):
        return self._mirror

    @Property('QVariantList', notify=settingsChanged)
    def videoSizes(self):
        return self._video_sizes

    @Property(QObject, constant=True)
    def controls(self):
        return self._controls

    @Property(str, notify=contentChanged)
    def controlsUrl(self):
        return Path(self._mode.load_qt_controls()).as_uri() if self._mode.load_qt_controls else ''

    @Property(bool, notify=contentChanged)
    def hasAssets(self):
        return bool(self._mode.assets_subdir)

    @Property(bool, notify=stateChanged)
    def probeBusy(self):
        return self._probe_busy

    @Property(str, notify=stateChanged)
    def modeId(self):
        return self._mode.id

    @Property(str, notify=stateChanged)
    def modeName(self):
        return self._mode.name

    @Property(str, notify=stateChanged)
    def tagline(self):
        return self._mode.tagline

    @Property(bool, notify=stateChanged)
    def calibrated(self):
        return bool(self._calibration["calibrated"])

    @Property(bool, notify=stateChanged)
    def supportsCalibration(self):
        return self._mode.supports_calibration

    @Property(bool, notify=stateChanged)
    def supportsLock(self):
        return self._mode.supports_lock

    @Property(bool, notify=stateChanged)
    def locked(self):
        return self._locked

    @Property(bool, notify=stateChanged)
    def supportsShortcut(self):
        return bool(self._mode.shortcut_label)

    @Property(str, notify=stateChanged)
    def shortcutText(self):
        if self._shortcut_active and self._mode.shortcut_active_label:
            return self._mode.shortcut_active_label
        return self._mode.shortcut_label or ""

    @Property(bool, notify=stateChanged)
    def shortcutActive(self):
        return self._shortcut_active

    @Property(bool, notify=stateChanged)
    def shortcutEnabled(self):
        return (
            self.streaming
            and self.useNative
            and not self._locked
            and not (self._mode.shortcut_one_shot and self._shortcut_active)
        )

    @Property(str, notify=stateChanged)
    def driverText(self):
        return self._driver.device_name or "Chưa cài driver"

    @Property(bool, notify=stateChanged)
    def driverBusy(self):
        return self._driver_busy

    @Property("QVariantList", notify=contentChanged)
    def poses(self):
        return self._content["poses"]

    @Property("QVariantList", notify=contentChanged)
    def guide(self):
        return self._content["guide"]

    @Property(str, notify=logsChanged)
    def logs(self):
        return "\n".join(self._logs)

    @Property(str, notify=stateChanged)
    def status(self):
        return self._status

    @Property(bool, notify=stateChanged)
    def running(self):
        return self.process.state() != QProcess.ProcessState.NotRunning

    @Property(bool, notify=stateChanged)
    def streaming(self):
        return self.running and self._action in ("preview", "vcam")

    @Slot(str)
    def selectMode(self, mode_id):
        if self.running:
            return
        mode = next((mode for mode in self._modes if mode.id == mode_id), None)
        if mode is None:
            return
        self._mode = mode
        self._locked = False
        self._shortcut_active = False
        self._controls.set_spec(mode.load_config_spec)
        self._content = self._load_content()
        self._calibration = mode.calibration_info(get_app_dir())
        self.contentChanged.emit()
        self.stateChanged.emit()

    @Slot(int)
    def setCamera(self, index):
        if not self.running and not self._probe_busy and index >= 0:
            self._camera = index
            self._video_sizes = ["1280x720", "640x480"]
            if self._size not in self._video_sizes: self._size = self._video_sizes[0]
            if not any(camera["cameraIndex"] == index for camera in self._cameras):
                self._cameras.append({"cameraIndex": index, "label": str(index)})
            self.settingsChanged.emit()

    @Slot(str)
    def setVideoSize(self, size):
        if self.running or self._probe_busy: return
        if not re.fullmatch(r'[1-9]\d{1,3}x[1-9]\d{1,3}', size):
            self.errorRaised.emit('Độ phân giải cần có dạng WIDTHxHEIGHT, ví dụ 1920x1080.')
            return
        width, height = map(int, size.split('x'))
        if min(width, height) < 16 or max(width, height) > 8192 or width * height > 33_177_600:
            self.errorRaised.emit('Kích thước không hợp lệ hoặc vượt giới hạn xử lý an toàn (8192px / 33 MP).')
            return
        self._size = size
        if size not in self._video_sizes: self._video_sizes.append(size)
        self.settingsChanged.emit()

    @Slot()
    def probeFormats(self):
        if self.running or self._probe_busy or self._driver_busy: return
        index = self._camera
        self._probe_busy = True
        self.stateChanged.emit()
        def probe():
            try:
                found = probe_camera_formats(index)
                error = ''
            except Exception as exception:
                found, error = [], str(exception)
            if not self._closing: self.formatsDone.emit(found, error, index)
        threading.Thread(target=probe, daemon=True).start()

    def _formats_finished(self, found, error, index):
        self._probe_busy = False
        if index == self._camera and found:
            self._video_sizes = found
            if self._size not in found: self._size = found[0]
            self.settingsChanged.emit()
            self._log('Độ phân giải camera đã xác minh: ' + ', '.join(found))
        else:
            self._log(error or 'Chưa xác minh được độ phân giải. Có thể nhập mức yêu cầu và kiểm tra lúc chạy.')
        self.stateChanged.emit()

    @Slot(str, str)
    def requestSaveFile(self, name_filter: str, command: str):
        if self.running and self._controls.session.session:
            self._save_request = (self._controls.session.session, command)
            self.saveFileRequested.emit(name_filter)

    @Slot(str)
    def completeFileSave(self, url: str):
        request, self._save_request = self._save_request, None
        path = QUrl(url).toLocalFile()
        if request and request[0] == self._controls.session.session and self.running and path:
            self._controls.command(request[1], {'path': path})

    @Slot(bool)
    def confirmFormat(self, accepted: bool):
        if self._format_request is None: return
        size, self._format_request = self._format_request, None
        self._controls.command('confirm_format', {'accepted': accepted, 'size': list(size)})
        if accepted:
            self._size = f'{size[0]}x{size[1]}'
            if self._size not in self._video_sizes: self._video_sizes.append(self._size)
            self.settingsChanged.emit()

    @Slot(bool)
    def setMirror(self, mirror):
        if not self.running:
            self._mirror = mirror
            self.settingsChanged.emit()

    @Slot()
    def probeCameras(self):
        if self.running or self._probe_busy or self._driver_busy:
            return
        self._probe_busy = True
        self.stateChanged.emit()
        def probe():
            try:
                found, error = probe_cameras(), ""
            except Exception as exception:
                found, error = [], str(exception)
            if not self._closing:
                self.camerasDone.emit(found, error)
        threading.Thread(target=probe, daemon=True).start()

    def _cameras_finished(self, found, error):
        self._probe_busy = False
        if found:
            self._cameras = [{"cameraIndex": index, "label": f"{index} · {width}×{height}"} for index, width, height in found]
            if not any(camera["cameraIndex"] == self._camera for camera in self._cameras):
                self._camera = self._cameras[0]["cameraIndex"]
            self.settingsChanged.emit()
            self._log(f"Tìm thấy {len(found)} webcam.")
        else:
            self._log(error or "Không tìm thấy webcam; bạn vẫn có thể chọn chỉ số thủ công.")
        self.stateChanged.emit()

    @Slot()
    def reloadAssets(self):
        self._content = self._load_content()
        self.contentChanged.emit()

    @Slot(str)
    def requestAction(self, action):
        if self.running or self._probe_busy or self._driver_busy:
            return
        if self._mode.native_only and not self._native_path:
            self._report_missing_native()
            return
        self.worker_command(action)
        if action == "vcam" and not detect_virtual_camera_driver().installed:
            self.startAction(action)
            return
        if action != "calibrate" and self.supportsCalibration and not self.calibrated and self.modeId not in self._calibration_skips:
            self.calibrationRequested.emit(action)
        else:
            self.startAction(action)

    @Slot(str)
    def skipCalibration(self, action):
        self._calibration_skips.add(self.modeId)
        self.startAction(action)

    @Property(bool, notify=contentChanged)
    def nativeAvailable(self):
        return bool(self._native_path)

    @Property(bool, notify=stateChanged)
    def nativeOnly(self):
        return self._mode.native_only

    @Property(bool, notify=stateChanged)
    def useNative(self):
        if self._mode.native_only:
            return bool(self._native_path)
        return bool(self._native_path and self._use_native)

    @Slot(bool)
    def setUseNative(self, enabled):
        if not self.running and self._native_path and not self._mode.native_only:
            self._use_native = enabled
            self.stateChanged.emit()

    def _report_missing_native(self):
        self._status = "Chế độ này cần MirraCore (Rust Core). Hãy build MirraCore hoặc dùng bản phát hành có kèm MirraCore."
        self._log(self._status)
        self.stateChanged.emit()
        self.errorRaised.emit(self._status)

    def worker_command(self, action: str) -> list[str]:
        if action not in ("calibrate", "preview", "vcam"):
            raise ValueError(f"Unknown action: {action}")
        if action == "calibrate" and not self.supportsCalibration:
            raise ValueError("This mode does not support calibration")
        if self._mode.native_only and not self._native_path:
            raise RuntimeError("Chế độ này cần MirraCore (Rust Core). Hãy build MirraCore hoặc dùng bản phát hành có kèm MirraCore.")
        if self.useNative:
            cmd = [self._native_path, "--mode", self._mode.id, "--worker",
                   "--camera", str(self._camera), "--size", self._size]
            if self._mode.supports_calibration or self._mode.load_config_spec:
                cmd.extend(["--app-dir", get_app_dir()])
            if action == "calibrate":
                cmd.append("--calibrate")
            if not self._mirror:
                cmd.append("--no-flip")
            if action == "vcam":
                cmd.append("--vcam")
            return cmd
        return build_worker_cmd(self._mode.id, action, self._camera, self._size, self._mirror)

    @Slot(str)
    def startAction(self, action):
        if self.running or self._probe_busy or self._driver_busy:
            return
        if self._mode.native_only and not self._native_path:
            self._report_missing_native()
            return
        command = self.worker_command(action)
        if action == "vcam" and not detect_virtual_camera_driver().installed:
            self._status = "Chưa có driver camera ảo — dùng Preview hoặc cài driver."
            self._log(self._status)
            self.stateChanged.emit()
            self.errorRaised.emit(self._status)
            return
        self._buffer = b""
        self._generation += 1
        self._stopping_generation = None
        self._action = action
        self._locked = False
        self._shortcut_active = False
        self._save_request = None
        self._format_request = None
        self._controls.worker_finished()
        self._status = "Đang khởi động…"
        self.process.setWorkingDirectory(get_app_dir())
        self.process.start(command[0], command[1:])
        self.stateChanged.emit()

    @Slot(str)
    def sendCommand(self, command):
        if self.running:
            self.process.write((command + "\n").encode())

    @Slot()
    def stop(self):
        if not self.running or self._stopping_generation == self._generation:
            return
        self._stopping_generation = self._generation
        self._controls.flushUpdates()
        self.sendCommand("stop")
        self._status = "Đang dừng…"
        self.stateChanged.emit()
        self._stop_timer.start()

    def _terminate_stalled_worker(self):
        if self.running and self._stopping_generation == self._generation:
            self._log("Tiến trình chưa phản hồi lệnh Dừng; đang đóng tiến trình.")
            self.process.terminate()
            self._kill_timer.start()

    def _kill_stalled_worker(self):
        if self.running and self._stopping_generation == self._generation:
            self.process.kill()

    def _read_output(self):
        self.consume_output(bytes(self.process.readAllStandardOutput()))

    def consume_output(self, data: bytes) -> None:
        self._buffer += data
        while b"\n" in self._buffer:
            line, self._buffer = self._buffer.split(b"\n", 1)
            text = line.decode("utf-8", errors="replace").rstrip("\r")
            if text.startswith("@@EVENT:"):
                try:
                    event = json.loads(text[8:])
                    kind = event.get("type")
                    if self._controls.handle_event(event):
                        continue
                    if kind == 'format_confirmation' and event.get('session') == self._controls.session.session:
                        self._format_request = (int(event['width']), int(event['height']))
                        self.formatConfirmationRequested.emit(*self._format_request)
                        continue
                    if kind == 'save_requested' and event.get('session') == self._controls.session.session:
                        self.requestSaveFile('Ảnh PNG (*.png)', 'save_png')
                        continue
                    if kind == "lock_changed":
                        locked = bool(event.get("locked"))
                        if locked != self._locked:
                            self._locked = locked
                            self.stateChanged.emit()
                        continue
                    if kind == "shortcut_state":
                        active = bool(event.get("active"))
                        if active != self._shortcut_active:
                            self._shortcut_active = active
                            self.stateChanged.emit()
                        continue
                    labels = {"loading_models": "Đang kiểm tra model…", "opening_camera": "Đang mở webcam…",
                              "loading_assets": "Đang nạp ảnh/GIF…", "loading_detectors": "Đang khởi tạo nhận diện…",
                              "running_preview": "Đang chạy Preview", "running_vcam": "Đang phát Camera Ảo",
                              "calibrating": "Đang hiệu chỉnh…", "calibrated": "Đã lưu hiệu chỉnh"}
                    if kind == "error":
                        self._status = str(event.get("message", "Không thể chạy camera."))
                        self._log(self._status)
                        self.errorRaised.emit(self._status)
                    elif kind in labels:
                        self._status = labels[kind]
                        if kind in ('running_preview', 'running_vcam'):
                            self._controls.mark_ready()
                    if kind == "calibration_finished":
                        self._status = "Đang phát Camera Ảo" if self._action == "vcam" else "Đang chạy Preview"
                    if kind == "calibrated":
                        self._calibration = self._mode.calibration_info(get_app_dir())
                    self.stateChanged.emit()
                    continue
                except (ValueError, AttributeError):
                    pass
            if text:
                self._log(text)

    def _log(self, text):
        self._logs.append(text)
        self._logs = self._logs[-400:]
        self.logsChanged.emit()

    def _finished(self, exit_code, exit_status):
        stopped = self._stopping_generation == self._generation
        self._stop_timer.stop()
        self._kill_timer.stop()
        self._stopping_generation = None
        self._read_output()
        self._controls.worker_finished()
        self._locked = False
        self._shortcut_active = False
        self._save_request = None
        self._format_request = None
        if self._buffer:
            self._log(self._buffer.decode("utf-8", errors="replace"))
            self._buffer = b""
        self._status = "Đã dừng" if exit_code == 0 or stopped else f"Tiến trình dừng với mã {exit_code}; xem Logs."
        self._calibration = self._mode.calibration_info(get_app_dir())
        self.stateChanged.emit()

    def _process_error(self, error):
        if self._stopping_generation == self._generation:
            return
        self._status = self.process.errorString()
        self._log(self._status)
        self.stateChanged.emit()
        self.errorRaised.emit(self._status)

    @Slot()
    def clearLogs(self):
        self._logs.clear()
        self.logsChanged.emit()

    @Slot()
    def copyLogs(self):
        QGuiApplication.clipboard().setText(self.logs)

    @Slot()
    def openAssets(self):
        QDesktopServices.openUrl(QUrl.fromLocalFile(resolve_mode_assets_dir(self._mode.assets_subdir or "")))

    @Slot(bool)
    def changeDriver(self, install):
        if self._driver_busy or self.running or self._probe_busy:
            return
        scripts = get_driver_scripts(get_app_dir())
        script = scripts[0 if install else 1]
        if not Path(script).is_file():
            self._log(f"Không tìm thấy script driver: {script}")
            return
        self._driver_busy = True
        self.stateChanged.emit()
        def execute():
            try:
                ok, message = run_elevated_batch(script)
            except Exception as error:
                ok, message = False, str(error)
            if not self._closing:
                self.driverDone.emit(ok, message)
        threading.Thread(target=execute, daemon=True).start()

    def _driver_finished(self, ok, message):
        self._driver_busy = False
        self._driver = detect_virtual_camera_driver()
        self._log(message)
        self.stateChanged.emit()

    def shutdown(self) -> None:
        self._closing = True
        if self.running:
            self.stop()
            if not self.process.waitForFinished(1500):
                self.process.terminate()
                if not self.process.waitForFinished(1000):
                    self.process.kill()
                    self.process.waitForFinished(1000)
        self._controls.flush()
