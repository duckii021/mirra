"""Mode metadata and the services a mode view can request from the shell."""

from dataclasses import dataclass
from typing import Callable


@dataclass(frozen=True)
class ModeSpec:
    id: str
    name: str
    tagline: str
    supports_calibration: bool
    calibration_file: str | None
    assets_subdir: str | None
    run_cli: Callable[[list[str] | None], None]
    load_calibration_info: Callable[[str], dict] | None = None
    load_qt_content: Callable[[], dict] | None = None
    load_qt_controls: Callable[[], str] | None = None
    native_worker: Callable[[], str | None] | None = None
    load_config_spec: Callable[[], dict] | None = None
    supports_lock: bool = False
    shortcut_label: str | None = None
    shortcut_active_label: str | None = None
    shortcut_one_shot: bool = False
    native_only: bool = False

    def calibration_info(self, app_dir: str) -> dict:
        if self.supports_calibration and self.load_calibration_info is not None:
            return self.load_calibration_info(app_dir)
        return {"calibrated": False, "made": None, "samples": 0, "path": None}
