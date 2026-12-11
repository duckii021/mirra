"""Desktop shell coordinating independent camera-mode views and workers."""

from datetime import datetime
import os
import queue
import subprocess
import sys
import threading
from tkinter import messagebox
from typing import Optional
import customtkinter as ctk
from mirra.core.camera import probe_cameras
from mirra.core.paths import get_app_dir, resolve_dir, resolve_mode_assets_dir
from mirra.platform.windows import DriverStatus, detect_virtual_camera_driver, get_driver_scripts, run_elevated_batch
from mirra.modes import DEFAULT_MODE_ID, MODE_REGISTRY, ModeSpec
from .images import _find_build_asset
from .panels import build_sidebar, build_header, build_shared_bottom_panel, build_guide_view
from .views import ModeView, GenericModeView
from .worker import build_worker_cmd, read_worker_output
from mirra.ui.theme import (
    ACCENT_INDIGO,
    ACCENT_INDIGO_HOVER,
    BADGE_ERR_BG,
    BADGE_ERR_FG,
    BADGE_OK_BG,
    BADGE_OK_FG,
    BADGE_WARN_BG,
    BADGE_WARN_FG,
    BG_APP,
    BG_CARD_ALT,
    TEXT_PRIMARY,
    TEXT_SECONDARY,
)


class MirraApp(ctk.CTk):
    """Application shell; modes own their own workspace widgets."""

    def __init__(self, initial_mode: str = DEFAULT_MODE_ID, mode_specs: tuple[ModeSpec, ...] | None = None):
        super().__init__()
        # Do not expose partially constructed controls during startup.
        self.withdraw()
        ctk.set_appearance_mode("dark")
        ctk.set_default_color_theme("blue")

        self.mode_specs = MODE_REGISTRY if mode_specs is None else mode_specs
        if not self.mode_specs:
            raise ValueError("At least one camera mode must be registered")
        self.modes_by_id = {mode.id: mode for mode in self.mode_specs}
        self.app_dir = get_app_dir()
        self.title("Mirra")
        self.configure(fg_color=BG_APP)
        self.minsize(1020, 680)
        self._center_window(1160, 790)

        ico_path = _find_build_asset("app.ico")
        if ico_path:
            try:
                self.iconbitmap(ico_path)
            except Exception:
                pass

        # Runtime state
        self.active_mode_id: str = initial_mode if initial_mode in self.modes_by_id else self.mode_specs[0].id
        self.active_nav: str = self.active_mode_id
        self.worker_proc: Optional[subprocess.Popen] = None
        self.worker_mode_id: Optional[str] = None
        self.worker_action: Optional[str] = None
        self.worker_queue: queue.Queue = queue.Queue()
        self.driver_status: DriverStatus = detect_virtual_camera_driver()
        self.calib_info: dict = self.get_mode(self.active_mode_id).calibration_info(self.app_dir)
        self.prompted_calib_skip: set[str] = set()
        self.camera_options = ["0 · Mặc định", "1", "2", "3"]

        self.sidebar_buttons: dict[str, ctk.CTkButton] = {}
        self.mode_views: dict[str, ctk.CTkFrame] = {}
        self._shown_view_id: str | None = None
        self._log_height = 160

        self.camera_var = ctk.StringVar(value=self.camera_options[0])
        self.size_var = ctk.StringVar(value="1280x720 (HD)")
        self.mirror_var = ctk.BooleanVar(value=True)

        self._build_layout()
        self._refresh_badges()
        self._select_nav(self.active_mode_id)

        self._log("Khởi động Mirra hoàn tất. Sẵn sàng sử dụng.", "ok")
        self._log(f"Thư mục dữ liệu: {self.app_dir}", "dim")
        if not self.driver_status.installed:
            self._log(
                "Lưu ý: Máy chưa cài Driver Camera Ảo (Unity Video Capture). Bạn vẫn dùng được Preview, hoặc bấm 'Cài Driver' để dùng trong Zoom/Meet.",
                "warn",
            )
        if self.get_mode(self.active_mode_id).supports_calibration and not self.calib_info["calibrated"]:
            self._log(
                f"Chưa có file {self.get_mode(self.active_mode_id).calibration_file} — khuyến nghị hiệu chỉnh trước khi chạy chế độ này.",
                "warn",
            )

        self.protocol("WM_DELETE_WINDOW", self._on_close)
        self.after(80, self._poll_worker_queue)
        # Complete CTk's initial window lifecycle while still hidden. Otherwise
        # mainloop() can withdraw it again during Windows titlebar initialization.
        self.update()
        self.deiconify()

    def _center_window(self, width: int, height: int):
        sw = self.winfo_screenwidth()
        sh = self.winfo_screenheight()
        x = max(20, (sw - width) // 2)
        y = max(20, (sh - height) // 2)
        self.geometry(f"{width}x{height}+{x}+{y}")

    def _build_layout(self):
        self.grid_columnconfigure(0, weight=0)
        self.grid_columnconfigure(1, weight=1)
        self.grid_rowconfigure(0, weight=1)

        build_sidebar(self)

        self.right_area = ctk.CTkFrame(self, fg_color="transparent")
        self.right_area.grid(row=0, column=1, sticky="nsew", padx=18, pady=14)
        self.right_area.grid_columnconfigure(0, weight=1)
        self.right_area.grid_rowconfigure(0, weight=0)
        self.right_area.grid_rowconfigure(1, weight=1)
        self.right_area.grid_rowconfigure(2, weight=0)

        build_header(self)

        self.views_container = ctk.CTkFrame(self.right_area, fg_color="transparent")
        self.views_container.grid(row=1, column=0, sticky="nsew", pady=(12, 0))
        self.views_container.grid_columnconfigure(0, weight=1)
        self.views_container.grid_rowconfigure(0, weight=1)
        # Page requests must not resize the viewport or the shared controls.
        self.views_container.grid_propagate(False)

        build_shared_bottom_panel(self)
        self._set_running_ui(False)

    def _get_or_create_view(self, nav_id: str) -> ctk.CTkFrame:
        if nav_id not in self.mode_views:
            if nav_id == "guide":
                self.guide_frame = ctk.CTkFrame(self.views_container, fg_color="transparent")
                build_guide_view(self)
                frame = self.guide_frame
            else:
                mode = self.get_mode(nav_id)
                frame = (mode.create_view(self.views_container, self) if mode.create_view
                         else GenericModeView(self.views_container, self, mode))
            self.mode_views[nav_id] = frame
            if isinstance(frame, ModeView):
                frame.set_running(self.worker_proc is not None and self.worker_mode_id == nav_id, self.worker_action)
                frame.set_status("Sẵn sàng — Chọn chế độ bên dưới để bắt đầu", "#10B981")
        return self.mode_views[nav_id]

    def _select_nav(self, nav_id: str):
        if nav_id != "guide" and nav_id != self.active_mode_id and self.worker_proc is not None:
            self._log("Đang có tiến trình chạy. Hãy bấm Dừng trước khi chuyển sang chế độ khác.", "warn")
            return
        if nav_id == self._shown_view_id:
            return
        if nav_id != "guide" and nav_id not in self.modes_by_id:
            raise KeyError(f"Unknown page: {nav_id}")

        self.active_nav = nav_id
        if nav_id in self.modes_by_id:
            self.active_mode_id = nav_id
        target = self._get_or_create_view(nav_id)
        if self._shown_view_id is not None:
            self.mode_views[self._shown_view_id].grid_remove()

        if nav_id in self.modes_by_id:
            mode = self.modes_by_id[nav_id]
            self._refresh_badges()
            self.header_title.configure(text=mode.name)
            self.header_subtitle.configure(text=mode.tagline)
            self.shared_panel.grid()
            self._update_assets_button_label(mode)
            if mode.supports_calibration:
                if not self.calib_badge.winfo_ismapped():
                    self.calib_badge.pack(side="left", padx=(0, 8), before=self.driver_badge)
            else:
                self.calib_badge.pack_forget()
        else:
            self.header_title.configure(text="Hướng dẫn sử dụng")
            self.header_subtitle.configure(text="Cài đặt driver, hiệu chỉnh khuôn mặt, phím tắt và xử lý sự cố")
            self.shared_panel.grid_remove()
            self.calib_badge.pack_forget()

        for item_id, btn in self.sidebar_buttons.items():
            is_selected = item_id == nav_id
            btn.configure(
                fg_color=ACCENT_INDIGO if is_selected else "transparent",
                hover_color=ACCENT_INDIGO_HOVER if is_selected else BG_CARD_ALT,
                text_color=TEXT_PRIMARY if is_selected else TEXT_SECONDARY,
            )

        target.grid(row=0, column=0, sticky="nsew")
        self._shown_view_id = nav_id
        self.sync_layout()

    def _update_assets_button_label(self, mode: ModeSpec):
        if mode.assets_subdir:
            self.open_assets_btn.configure(text=f"Mở assets/{mode.assets_subdir}/", state="normal")
        else:
            self.open_assets_btn.configure(text="Mở assets/", state="normal")

    def _refresh_badges(self):
        self.driver_status = detect_virtual_camera_driver()
        self.calib_info = self.get_mode(self.active_mode_id).calibration_info(self.app_dir)

        if self.calib_info["calibrated"]:
            made = self.calib_info.get("made") or "Đã lưu"
            self.calib_badge.configure(
                text=f"Hiệu chỉnh: Đã lưu ({made})", fg_color=BADGE_OK_BG, text_color=BADGE_OK_FG
            )
        else:
            self.calib_badge.configure(
                text="Hiệu chỉnh: Chưa lưu", fg_color=BADGE_WARN_BG, text_color=BADGE_WARN_FG
            )

        if self.driver_status.installed:
            self.driver_badge.configure(
                text=f"Driver: {self.driver_status.device_name}", fg_color=BADGE_OK_BG, text_color=BADGE_OK_FG
            )
            self.install_driver_btn.configure(text="Cài lại Driver")
        elif self.driver_status.broken_registration:
            self.driver_badge.configure(
                text="Driver: Lệch đường dẫn", fg_color=BADGE_ERR_BG, text_color=BADGE_ERR_FG
            )
            self.install_driver_btn.configure(text="Sửa Driver")
        else:
            self.driver_badge.configure(
                text="Driver: Chưa cài", fg_color=BADGE_WARN_BG, text_color=BADGE_WARN_FG
            )
            self.install_driver_btn.configure(text="Cài Driver")

    def _selected_camera_index(self) -> int:
        raw = self.camera_var.get().split("·", 1)[0].strip()
        try:
            return int(raw)
        except ValueError:
            return 0

    def _selected_size(self) -> str:
        return self.size_var.get().split(" ", 1)[0].strip()

    def _confirm_calibration_if_missing(self, mode_id: str) -> Optional[str]:
        """Prompt once if user hasn't calibrated yet. Returns 'calibrate', 'proceed', or None."""
        self.calib_info = self.get_mode(mode_id).calibration_info(self.app_dir)
        if self.calib_info["calibrated"] or mode_id in self.prompted_calib_skip:
            return "proceed"
        ans = messagebox.askyesnocancel(
            "Chưa hiệu chỉnh",
            f"Chế độ {self.get_mode(mode_id).name} chưa được hiệu chỉnh.\n"
            "Hiệu chỉnh trước giúp nhận diện chính xác hơn.\n\n"
            "• Chọn YES để hiệu chỉnh ngay bây giờ.\n"
            "• Chọn NO để bỏ qua và chạy với cấu hình mặc định.\n"
            "• Chọn CANCEL để huỷ.",
        )
        if ans is None:
            return None
        if ans is True:
            return "calibrate"
        self.prompted_calib_skip.add(mode_id)
        return "proceed"

    def _start_vcam_for_mode(self, mode_id: str):
        self._refresh_badges()
        if not self.driver_status.installed:
            ans = messagebox.askyesnocancel(
                "Chưa sẵn sàng Driver Camera Ảo",
                "Windows chưa nhận diện được Driver Camera Ảo (Unity Video Capture hoặc OBS Virtual Camera).\n\n"
                "• Chọn YES để chạy cài đặt Driver ngay bây giờ (cần quyền Admin, chỉ làm 1 lần).\n"
                "• Chọn NO để tạm chạy ở chế độ Preview (chỉ xem trên máy).\n"
                "• Chọn CANCEL để huỷ.",
            )
            if ans is None:
                return
            if ans is True:
                self._install_driver_async(start_vcam_after_mode=mode_id)
                return
            self._launch_worker(mode_id, "preview")
            return

        if self.get_mode(mode_id).supports_calibration:
            choice = self._confirm_calibration_if_missing(mode_id)
            if choice is None:
                return
            if choice == "calibrate":
                self._launch_worker(mode_id, "calibrate")
                return
        self._launch_worker(mode_id, "vcam")

    def _launch_worker(self, mode_id: str, action: str):
        if self.worker_proc is not None:
            self._log("Đang có tiến trình chạy. Hãy bấm Dừng trước.", "warn")
            return

        # Driver installation may finish after navigation changed to another view.
        if self.active_nav != mode_id:
            self._select_nav(mode_id)

        cam_idx = self._selected_camera_index()
        size_str = self._selected_size()
        cmd = self._build_worker_cmd(mode_id, action, cam_idx, size_str, self.mirror_var.get())

        self.worker_mode_id = mode_id
        self.worker_action = action
        action_labels = {
            "calibrate": f"[{self.get_mode(mode_id).name}] Đang mở camera hiệu chỉnh...",
            "preview": f"[{self.get_mode(mode_id).name}] Đang khởi động chế độ Preview...",
            "vcam": f"[{self.get_mode(mode_id).name}] Đang khởi động Camera Ảo cho Zoom / Meet...",
        }
        self._log(
            f"Bắt đầu '{mode_id}' ({action}, Camera {cam_idx}, {size_str}, Mirror={'Bật' if self.mirror_var.get() else 'Tắt'}).",
            "info",
        )
        self._set_running_ui(True, action_labels[action], dot_color="#F59E0B")

        creationflags = getattr(subprocess, "CREATE_NO_WINDOW", 0) if sys.platform == "win32" else 0
        env = os.environ.copy()
        env["PYTHONUNBUFFERED"] = "1"
        try:
            self.worker_proc = subprocess.Popen(
                cmd,
                cwd=self.app_dir,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                encoding="utf-8",
                errors="replace",
                bufsize=1,
                creationflags=creationflags,
                env=env,
            )
        except Exception as exc:
            self.worker_proc = None
            self.worker_mode_id = None
            self.worker_action = None
            self._set_running_ui(False)
            self._log(f"Không thể khởi chạy tiến trình xử lý: {exc}", "err")
            messagebox.showerror("Lỗi khởi chạy", f"Không thể mở tiến trình xử lý:\n{exc}")
            return

        threading.Thread(target=self._read_worker_output, args=(self.worker_proc,), daemon=True).start()

    def _build_worker_cmd(self, mode_id, action, camera_idx, size_str, mirror):
        return build_worker_cmd(mode_id, action, camera_idx, size_str, mirror)

    def _read_worker_output(self, proc):
        read_worker_output(proc, self.worker_queue)

    def _poll_worker_queue(self):
        try:
            while True:
                item = self.worker_queue.get_nowait()
                kind = item[0]
                if kind == "log":
                    self._handle_worker_log(item[1])
                elif kind == "event":
                    self._handle_worker_event(item[1])
                elif kind == "exit":
                    self._handle_worker_exit(item[1], item[2])
                elif kind == "probe_done":
                    self._handle_probe_done(item[1])
                elif kind == "driver_done":
                    self._handle_driver_done(item[1], item[2], item[3])
        except queue.Empty:
            pass
        self.after(80, self._poll_worker_queue)

    def _handle_worker_log(self, line: str):
        low = line.lower()
        if any(
            tok in low
            for tok in (
                "inference_feedback_manager",
                "landmark_projection_calculator",
                "absl::initializelog",
                "xnnpack",
                "face_landmarker_graph",
            )
        ):
            level = "dim"
        elif "virtual camera:" in low or "calibrated on" in low or "saved calibration" in low:
            level = "ok"
        elif "unavailable" in low or "no usable" in low or "missing -> placeholder" in low or line.strip().startswith("!"):
            level = "warn"
        elif "could not read from camera" in low or "failed" in low or "error" in low:
            level = "err"
        else:
            level = "info"
        self._log(line, level)

    def _handle_worker_event(self, ev: dict):
        etype = ev.get("type")
        if etype == "loading_models":
            self._set_running_ui(True, "Đang kiểm tra model MediaPipe...", dot_color="#F59E0B")
        elif etype == "opening_camera":
            self._set_running_ui(True, f"Đang mở Camera {ev.get('camera', 0)}...", dot_color="#F59E0B")
        elif etype == "loading_assets":
            self._set_running_ui(True, "Đang nạp tài nguyên của chế độ...", dot_color="#F59E0B")
        elif etype == "loading_detectors":
            self._set_running_ui(True, "Đang khởi tạo bộ nhận diện...", dot_color="#F59E0B")
        elif etype == "calibrating":
            self._set_running_ui(True, "Đang hiệu chỉnh chế độ đang chạy...", dot_color="#F59E0B")
        elif etype == "calibrated":
            self._refresh_badges()
            fname = os.path.basename(ev.get("path", self.get_mode(self.worker_mode_id or self.active_mode_id).calibration_file or "calibration.json"))
            self._log(f"Hiệu chỉnh thành công ({ev.get('samples', 0)} frames) và đã lưu {fname}.", "ok")
        elif etype == "running_preview":
            reason = ev.get("reason")
            if reason == "vcam_unavailable":
                self._set_running_ui(True, "Đang chạy Preview (không mở được Camera Ảo)", dot_color="#38BDF8")
                self._log(f"Không kết nối được Camera Ảo ({ev.get('error', '')}). Đã tự chuyển sang Preview.", "warn")
            else:
                self._set_running_ui(
                    True, "Đang chạy Preview (chỉ xem trên máy — bấm q hoặc ⏹ Dừng để thoát)", dot_color="#38BDF8"
                )
        elif etype == "running_vcam":
            dev = ev.get("device", "Virtual Camera")
            self._set_running_ui(
                True, f"Đang phát Camera Ảo: '{dev}' — Chọn tên này trong Zoom / Meet", dot_color="#10B981"
            )
        elif etype == "error":
            msg = ev.get("message", "Lỗi không xác định")
            self._log(msg, "err")
            messagebox.showerror("Không thể chạy Camera", msg)

    def _handle_worker_exit(self, rc: int, last_lines: list[str]):
        mode_id = self.worker_mode_id
        action = self.worker_action
        self.worker_proc = None
        self.worker_mode_id = None
        self.worker_action = None
        self._refresh_badges()
        self._set_running_ui(False)
        label = f"{mode_id or 'mode'}/{action or 'run'}"
        if rc == 0:
            self._log(f"Phiên '{label}' đã dừng gọn.", "ok")
        else:
            self._log(f"Tiến trình kết thúc với mã thoát {rc}.", "warn")
            if last_lines and not any("could not read from camera" in l.lower() for l in last_lines):
                self._log("Chi tiết cuối: " + " | ".join(last_lines[-3:]), "dim")

    def send_worker_command(self, cmd: str):
        proc = self.worker_proc
        if proc is None or proc.stdin is None:
            return
        try:
            proc.stdin.write(cmd + "\n")
            proc.stdin.flush()
        except OSError:
            pass

    def stop_worker(self):
        proc = self.worker_proc
        if proc is None:
            return
        self._log("Đang dừng phiên hiện tại...", "info")
        self.send_worker_command("stop")

        def _wait_or_kill():
            try:
                proc.wait(timeout=3.0)
            except subprocess.TimeoutExpired:
                proc.terminate()

        threading.Thread(target=_wait_or_kill, daemon=True).start()

    def _install_driver_async(self, start_vcam_after_mode: Optional[str] = None):
        install_bat, _ = get_driver_scripts(self.app_dir)
        if not os.path.isfile(install_bat):
            messagebox.showerror("Thiếu file Driver", f"Không tìm thấy:\n{install_bat}")
            return
        self._log("Đang mở script cài Driver Camera Ảo (yêu cầu xác nhận UAC Admin)...", "info")
        self.install_driver_btn.configure(state="disabled")

        def _worker():
            ok, msg = run_elevated_batch(install_bat)
            self.worker_queue.put(("driver_done", ok, msg, start_vcam_after_mode))

        threading.Thread(target=_worker, daemon=True).start()

    def _uninstall_driver_async(self):
        _, uninstall_bat = get_driver_scripts(self.app_dir)
        if not os.path.isfile(uninstall_bat):
            messagebox.showerror("Thiếu file Driver", f"Không tìm thấy:\n{uninstall_bat}")
            return
        self._log("Đang mở script gỡ Driver Camera Ảo...", "info")

        def _worker():
            ok, msg = run_elevated_batch(uninstall_bat)
            self.worker_queue.put(("driver_done", ok, msg, None))

        threading.Thread(target=_worker, daemon=True).start()

    def _handle_driver_done(self, ok: bool, msg: str, start_vcam_after_mode: Optional[str]):
        self.install_driver_btn.configure(state="normal")
        self._refresh_badges()
        self._log(msg, "ok" if ok else "warn")
        if start_vcam_after_mode:
            if self.driver_status.installed:
                self._start_vcam_for_mode(start_vcam_after_mode)
            else:
                self._log("Driver vẫn chưa sẵn sàng sau khi chạy script cài đặt.", "warn")

    def _probe_cameras_async(self):
        self.probe_cam_btn.configure(state="disabled", text="Đang tìm...")
        self._log("Đang quét các webcam khả dụng (0..3)...", "info")

        def _worker():
            found = probe_cameras(4)
            self.worker_queue.put(("probe_done", found))

        threading.Thread(target=_worker, daemon=True).start()

    def _handle_probe_done(self, found: list[tuple[int, int, int]]):
        self.probe_cam_btn.configure(state="normal", text="Tìm Cam")
        if not found:
            self._log("Không phát hiện webcam nào phản hồi (kiểm tra kết nối cam hoặc quyền Privacy).", "warn")
            return
        opts = [f"{idx} · {w}x{h}" for idx, w, h in found]
        self.camera_options = opts
        self.camera_menu.configure(values=opts)
        self.camera_var.set(opts[0])
        self._log("Tìm thấy webcam: " + ", ".join(opts), "ok")

    def _open_assets_folder(self):
        self.open_mode_assets(self.active_mode_id)

    def _log(self, text: str, level: str = "info"):
        ts = datetime.now().strftime("%H:%M:%S")
        tag = level if level in ("info", "ok", "warn", "err", "dim") else "info"
        prefix = {"info": "[INFO]", "ok": "[ OK ]", "warn": "[WARN]", "err": "[ERR ]", "dim": "[....]"}[tag]
        self.log_box.configure(state="normal")
        self.log_box.insert("end", f"{ts} {prefix} {text}\n", tag)
        self.log_box.see("end")
        self.log_box.configure(state="disabled")

    def _copy_logs(self):
        content = self.log_box.get("1.0", "end").strip()
        if not content:
            return
        self.clipboard_clear()
        self.clipboard_append(content)
        self._log("Đã sao chép toàn bộ nhật ký vào clipboard.", "dim")

    def _clear_logs(self):
        self.log_box.configure(state="normal")
        self.log_box.delete("1.0", "end")
        self.log_box.configure(state="disabled")

    def _on_close(self):
        proc = self.worker_proc
        if proc is not None:
            self.send_worker_command("stop")
            try:
                proc.wait(timeout=2.5)
            except subprocess.TimeoutExpired:
                proc.terminate()
        self.destroy()

    def get_mode(self, mode_id: str) -> ModeSpec:
        return self.modes_by_id[mode_id]

    def sync_layout(self):
        # A view may request a sync from its constructor, before it is cached.
        if self._shown_view_id != self.active_nav:
            return
        view = self.mode_views.get(self.active_mode_id)
        log_height = view.log_height if isinstance(view, ModeView) else 160
        if log_height != self._log_height:
            self.log_box.configure(height=log_height)
            self._log_height = log_height

    def _set_running_ui(self, running: bool, status_text=None, dot_color="#10B981"):
        state = "disabled" if running else "normal"
        for widget in (self.camera_menu, self.size_menu, self.mirror_switch, self.probe_cam_btn):
            widget.configure(state=state)
        for mode_id, button in self.sidebar_buttons.items():
            if mode_id != "guide":
                button.configure(state="disabled" if running and mode_id != self.worker_mode_id else "normal")
        for mode_id, view in self.mode_views.items():
            if isinstance(view, ModeView):
                view.set_running(running and mode_id == self.worker_mode_id, self.worker_action)
        view = self.mode_views.get(self.worker_mode_id or self.active_mode_id)
        if isinstance(view, ModeView):
            if status_text is not None:
                view.set_status(status_text, dot_color)
            elif not running:
                view.set_status("Sẵn sàng — Chọn chế độ bên dưới để bắt đầu", dot_color)

    def start_mode(self, mode_id: str, action: str):
        mode = self.get_mode(mode_id)
        if self.worker_proc is not None:
            self._log("Đang có tiến trình chạy. Hãy bấm Dừng trước.", "warn")
            return
        if action == "vcam":
            self._start_vcam_for_mode(mode_id)
            return
        if action not in ("preview", "calibrate"):
            raise ValueError(f"Unknown worker action: {action}")
        if action == "calibrate" and not mode.supports_calibration:
            raise ValueError(f"Mode {mode_id} does not support calibration")
        if action == "preview" and mode.supports_calibration:
            choice = self._confirm_calibration_if_missing(mode_id)
            if choice is None:
                return
            if choice == "calibrate":
                action = "calibrate"
        self._launch_worker(mode_id, action)

    def open_mode_assets(self, mode_id: str):
        mode = self.get_mode(mode_id)
        adir = resolve_mode_assets_dir(mode.assets_subdir) if mode.assets_subdir else resolve_dir("assets")
        os.makedirs(adir, exist_ok=True)
        try:
            os.startfile(adir)
        except Exception as exc:
            self._log(f"Không mở được thư mục assets: {exc}", "err")


def run_gui(initial_mode: str = DEFAULT_MODE_ID):
    """Launch the CustomTkinter desktop GUI application."""
    if sys.platform == "win32":
        try:
            import ctypes

            ctypes.windll.shcore.SetProcessDpiAwareness(1)
        except Exception:
            pass
    app = MirraApp(initial_mode=initial_mode)
    app.mainloop()
