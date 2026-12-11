import pytest
from mirra.modes.reaction import calibration as reaction_engine


def test_baseline_save_load_and_info(tmp_path):
    assert not reaction_engine.load_calibration_info(str(tmp_path))["calibrated"]

    calib_path = tmp_path / reaction_engine.CALIB_FILE
    calib_path.write_text("{broken json", encoding="utf-8")
    assert not reaction_engine.load_calibration_info(str(tmp_path))["calibrated"]

    base = reaction_engine.Baseline(
        mean={"jawOpen": 0.05}, sigma={"jawOpen": 0.02}, samples=120, made="2026-12-11 08:00"
    )
    base.save(str(calib_path))

    info = reaction_engine.load_calibration_info(str(tmp_path))
    assert info["calibrated"] is True
    assert info["samples"] == 120
    assert info["made"] == "2026-12-11 08:00"

    loaded = reaction_engine.Baseline.load(str(calib_path))
    assert not loaded.generic
    assert loaded.z("jawOpen", 0.25) == pytest.approx(10.0)
