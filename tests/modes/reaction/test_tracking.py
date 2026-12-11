import sys
import numpy as np
import mediapipe as mp
from mirra.core.models import ensure_models
from mirra.modes.reaction.settings import MODEL_URLS
from mirra.modes.reaction import tracking


def test_preflight_skipped_when_frozen(monkeypatch):
    monkeypatch.setattr(sys, "frozen", True, raising=False)

    def _boom(*_args, **_kwargs):
        raise AssertionError("preflight must not invoke subprocess when frozen")

    monkeypatch.setattr(tracking.subprocess, "run", _boom)
    tracking.preflight("nonexistent.task")


def test_mediapipe_detectors_without_heavy_optional_packages(monkeypatch):
    class _Blocker:
        def find_spec(self, fullname, path=None, target=None):
            if fullname.split(".")[0] in {"scipy", "jax", "jaxlib", "sentencepiece"}:
                raise ImportError(f"blocked {fullname}")
            return None

    for mod in list(sys.modules):
        if mod.split(".")[0] in {"scipy", "jax", "jaxlib", "sentencepiece"}:
            monkeypatch.delitem(sys.modules, mod, raising=False)
    monkeypatch.setattr(sys, "meta_path", [_Blocker()] + sys.meta_path)

    paths = ensure_models(MODEL_URLS)
    face_det, hand_det, pose_det = tracking.build_detectors(paths)
    try:
        # Exercise native inference and the NumPy/Image bridge after dependency upgrades.
        image = mp.Image(
            image_format=mp.ImageFormat.SRGB,
            data=np.zeros((256, 256, 3), dtype=np.uint8),
        )
        for timestamp in (0, 33):
            assert not face_det.detect_for_video(image, timestamp).face_landmarks
            assert not hand_det.detect_for_video(image, timestamp).hand_landmarks
            assert not pose_det.detect_for_video(image, timestamp).pose_landmarks
    finally:
        face_det.close()
        hand_det.close()
        pose_det.close()
