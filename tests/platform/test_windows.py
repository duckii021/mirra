import os
from pathlib import Path
from mirra.platform import windows as driver_utils
ROOT = str(Path(__file__).resolve().parents[2])


def test_driver_detection_handles_missing_and_stale_dll(monkeypatch, tmp_path):
    monkeypatch.setattr(driver_utils, "_query_clsid_dll", lambda _clsid: None)
    st = driver_utils.detect_virtual_camera_driver()
    assert not st.installed
    assert not st.broken_registration

    missing_dll = str(tmp_path / "UnityCaptureFilter64.dll")
    monkeypatch.setattr(
        driver_utils,
        "_query_clsid_dll",
        lambda clsid: missing_dll if clsid == driver_utils.UNITY_CAPTURE_CLSID else None,
    )
    st_broken = driver_utils.detect_virtual_camera_driver()
    assert not st_broken.installed
    assert st_broken.broken_registration

    install_bat, uninstall_bat = driver_utils.get_driver_scripts(ROOT)
    assert os.path.isfile(install_bat)
    assert os.path.isfile(uninstall_bat)
