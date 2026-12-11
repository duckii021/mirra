"""Reaction metadata with lazy processing and UI entry points."""

from mirra.modes.base import ModeSpec
from .settings import CALIB_FILE, MODE_ID


def run_cli(argv: list[str] | None = None) -> None:
    from .engine import main

    main(argv)


def load_calibration_info(app_dir: str) -> dict:
    from .baseline import load_calibration_info as load

    return load(app_dir)


def load_qt_content() -> dict:
    from .qt import content

    return content()


MODE = ModeSpec(
    id=MODE_ID,
    name="Reaction",
    tagline="Nhận diện biểu cảm khuôn mặt, tay & dáng — tự động ghép meme lên hình ảnh",
    supports_calibration=True,
    calibration_file=CALIB_FILE,
    assets_subdir="reaction",
    run_cli=run_cli,
    load_calibration_info=load_calibration_info,
    load_qt_content=load_qt_content,
)
