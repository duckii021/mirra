"""Mode metadata and the services a mode view can request from the shell."""

from dataclasses import dataclass
from typing import Callable, Protocol, TYPE_CHECKING

if TYPE_CHECKING:
    from customtkinter import CTkFrame
    from mirra.ui.views import ModeView


class ModeController(Protocol):
    def start_mode(self, mode_id: str, action: str) -> None: ...
    def send_worker_command(self, command: str) -> None: ...
    def stop_worker(self) -> None: ...
    def open_mode_assets(self, mode_id: str) -> None: ...
    def install_virtual_camera_driver(self) -> None: ...
    def uninstall_virtual_camera_driver(self) -> None: ...
    def sync_layout(self) -> None: ...


@dataclass(frozen=True)
class ModeSpec:
    id: str
    name: str
    tagline: str
    supports_calibration: bool
    calibration_file: str | None
    assets_subdir: str | None
    run_cli: Callable[[list[str] | None], None]
    create_view: Callable[["CTkFrame", ModeController], "ModeView"] | None = None
    load_calibration_info: Callable[[str], dict] | None = None

    def calibration_info(self, app_dir: str) -> dict:
        if self.supports_calibration and self.load_calibration_info is not None:
            return self.load_calibration_info(app_dir)
        return {"calibrated": False, "made": None, "samples": 0, "path": None}
