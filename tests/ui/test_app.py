"""GUI behavior and independent mode integration."""

from mirra.modes import ModeSpec
from mirra.modes.reaction.catalog import POSE_CATALOG
from mirra import __version__


def test_gui_smoke_and_worker_cmd():
    from mirra.ui.app import MirraApp
    app = MirraApp()
    try:
        app.withdraw()
        app.update()
        view = app.mode_views["reaction"]
        assert app.title() == "Mirra"
        assert "reaction" in app.sidebar_buttons
        assert set(app.sidebar_buttons) == {"reaction"}
        assert app.version_badge.cget("text").strip() == f"v{__version__}"
        assert view.reaction_guide is view.dashboard_scroll
        guide_text = view.reaction_guide.document.get("1.0", "end-1c")
        assert "Hiệu chỉnh ngay (7s)" in guide_text
        assert "Phím tắt" in guide_text and "Xử lý sự cố" in guide_text
        view._switch_reaction_tab("14 Biểu cảm")
        assert len(view.pose_thumbnails) == len(POSE_CATALOG)
        assert len(view.pose_test_buttons) == len(POSE_CATALOG)
        assert app.log_box.cget("height") == 120
        view._switch_reaction_tab("Bảng điều khiển")
        assert app.log_box.cget("height") == 120
        cmd = app._build_worker_cmd("reaction", "calibrate", 1, "640x480", False)
        assert cmd[cmd.index("--mode") + 1] == "reaction"
        assert cmd[cmd.index("--camera") + 1] == "1"
        assert cmd[cmd.index("--size") + 1] == "640x480"
        assert "--worker" in cmd and "--calibrate" in cmd and "--no-flip" in cmd
        preview = app._build_worker_cmd("reaction", "preview", 0, "1280x720", True)
        assert "--no-vcam" in preview and "--no-flip" not in preview
        vcam = app._build_worker_cmd("reaction", "vcam", 0, "1280x720", True)
        assert "--no-vcam" not in vcam and "--calibrate" not in vcam
    finally:
        app._on_close()


def test_custom_mode_and_fallback_do_not_depend_on_reaction():
    from mirra.ui.app import MirraApp
    from mirra.ui.views import ModeView, GenericModeView

    class CustomView(ModeView):
        log_height = 120
        def __init__(self, parent, controller):
            super().__init__(parent, fg_color="transparent")
            self.controller = controller
            self.running_state = None
        def set_running(self, running, action):
            self.running_state = (running, action)
        def set_status(self, text, color):
            self.status_text = text

    custom = ModeSpec("custom", "Custom", "Independent mode", True, "custom.json", "custom", lambda argv: None,
                      create_view=CustomView,
                      load_calibration_info=lambda app_dir: {"calibrated": True, "made": "custom", "samples": 42})
    fallback = ModeSpec("plain", "Plain", "Generic view", False, None, None, lambda argv: None)
    app = MirraApp(initial_mode="custom", mode_specs=(custom, fallback))
    try:
        app.withdraw()
        app.update()
        view = app.mode_views["custom"]
        assert isinstance(view, CustomView)
        assert app.calib_info["samples"] == 42
        assert "custom" in app.calib_badge.cget("text")
        assert app.log_box.cget("height") == 120
        app.worker_mode_id, app.worker_action = "custom", "preview"
        app._set_running_ui(True, "custom running")
        assert view.running_state == (True, "preview")
        assert view.status_text == "custom running"
        app.worker_mode_id = app.worker_action = None
        app._set_running_ui(False)
        app._select_nav("plain")
        assert isinstance(app.mode_views["plain"], GenericModeView)
        assert not app.calib_info["calibrated"]
        assert app.log_box.cget("height") == 160
        app._select_nav("custom")
        assert app.calib_info["samples"] == 42
    finally:
        app._on_close()


def test_calibration_prompts_are_scoped_to_each_mode(monkeypatch):
    from mirra.ui.app import MirraApp
    from mirra.ui import app as app_module

    calls = []
    modes = tuple(
        ModeSpec(mode_id, mode_id, "Test mode", True, f"{mode_id}.json", None,
                 lambda argv: None, load_calibration_info=lambda app_dir: {"calibrated": False})
        for mode_id in ("first", "second")
    )
    monkeypatch.setattr(app_module.messagebox, "askyesnocancel", lambda *args: calls.append(args) or False)
    app = MirraApp(mode_specs=modes)
    try:
        app.withdraw()
        launched = []
        monkeypatch.setattr(app, "_launch_worker", lambda mode_id, action: launched.append((mode_id, action)))
        assert app.mode_views["first"].calibrate_btn.cget("text")
        app.start_mode("first", "preview")
        app.start_mode("first", "preview")
        app._select_nav("second")
        app.start_mode("second", "preview")
        assert len(calls) == 2
        assert "first" in calls[0][1] and "second" in calls[1][1]
        assert launched == [("first", "preview"), ("first", "preview"), ("second", "preview")]
        app.mode_views["second"].calibrate_btn.invoke()
        assert launched[-1] == ("second", "calibrate")
    finally:
        app._on_close()


def test_delayed_driver_completion_shows_the_mode_that_starts(monkeypatch):
    from types import SimpleNamespace
    from mirra.platform.windows import DriverStatus
    from mirra.ui.app import MirraApp
    from mirra.ui import app as app_module

    modes = tuple(ModeSpec(mode_id, mode_id, "Mode", False, None, None, lambda argv: None)
                  for mode_id in ("first", "second"))
    ready = DriverStatus(True, "obs", "OBS Virtual Camera", "obs.dll", False, "Ready")
    monkeypatch.setattr(app_module, "detect_virtual_camera_driver", lambda: ready)
    proc = SimpleNamespace(stdin=None, wait=lambda timeout=None: 0)
    monkeypatch.setattr(app_module.subprocess, "Popen", lambda *args, **kwargs: proc)
    app = MirraApp(mode_specs=modes)
    try:
        app.withdraw()
        monkeypatch.setattr(app, "_read_worker_output", lambda proc: None)
        app._select_nav("second")
        app._handle_driver_done(True, "Ready", "first")
        assert app.worker_mode_id == "first"
        assert app.active_mode_id == app.active_nav == "first"
        assert app.header_title.cget("text") == "first"
        assert app.mode_views["first"].stop_btn.cget("state") == "normal"
    finally:
        app._on_close()
