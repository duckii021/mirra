"""Reaction metadata with lazy processing and UI entry points."""

from mirra.modes.base import ModeSpec
from .settings import CALIB_FILE, MODE_ID


def run_cli(argv: list[str] | None = None) -> None:
    from .engine import main

    main(argv)


def create_view(parent, controller):
    from .view import ReactionView

    return ReactionView(parent, controller)


def load_calibration_info(app_dir: str) -> dict:
    from .calibration import load_calibration_info as load

    return load(app_dir)


MODE = ModeSpec(
    id=MODE_ID,
    name="Reaction",
    tagline="Nhận diện biểu cảm khuôn mặt, tay & dáng — tự động ghép meme lên hình ảnh",
    supports_calibration=True,
    calibration_file=CALIB_FILE,
    assets_subdir="reaction",
    run_cli=run_cli,
    create_view=create_view,
    load_calibration_info=load_calibration_info,
)
