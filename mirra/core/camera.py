"""Shared camera helpers for Mirra."""
import sys
from dataclasses import dataclass

import cv2


@dataclass(frozen=True)
class CameraFormat:
    width: int
    height: int


def probe_camera_formats(camera_index: int, candidates: list[CameraFormat]) -> list[CameraFormat]:
    """Verify requested modes against real frames, never advertise silent substitutions."""
    found = []
    for requested in candidates:
        cap = None
        try:
            cap = cv2.VideoCapture(camera_index, cv2.CAP_DSHOW) if sys.platform == 'win32' else cv2.VideoCapture(camera_index)
            if not cap.isOpened():
                continue
            cap.set(cv2.CAP_PROP_FRAME_WIDTH, requested.width)
            cap.set(cv2.CAP_PROP_FRAME_HEIGHT, requested.height)
            ok, image = cap.read()
            if ok and image is not None and image.shape[:2] == (requested.height, requested.width) and requested not in found:
                found.append(requested)
        except (RuntimeError, cv2.error):
            continue
        finally:
            if cap is not None:
                cap.release()
    return found


def open_camera(camera_index: int, size_str: str, *, preferred_fps: int | None = None):
    """Open webcam and read warm-up frames; on Windows fall back to DirectShow if needed."""
    backends = [None]
    if sys.platform == "win32" and hasattr(cv2, "CAP_DSHOW"):
        backends.append(cv2.CAP_DSHOW)
    rates = (preferred_fps, None) if preferred_fps else (None,)
    for backend in backends:
        for fps in rates:
            cap = cv2.VideoCapture(camera_index) if backend is None else cv2.VideoCapture(camera_index, backend)
            try:
                if cap.isOpened() and "x" in size_str:
                    w, h = map(int, size_str.lower().split("x"))
                    cap.set(cv2.CAP_PROP_FRAME_WIDTH, w)
                    cap.set(cv2.CAP_PROP_FRAME_HEIGHT, h)
                    # Retry with the default rate if a driver rejects the request,
                    # silently switches resolution or fails during warm-up.
                    if fps and (not cap.set(cv2.CAP_PROP_FPS, fps) or cap.get(cv2.CAP_PROP_FPS) < fps - 1):
                        cap.release()
                        continue
                if cap.isOpened():
                    for _ in range(5):
                        ok, frame = cap.read()
                        if not ok or frame is None:
                            break
                        if fps and "x" in size_str and frame.shape[:2] != (h, w):
                            break
                    else:
                        return cap, frame
            except cv2.error:
                if not fps:
                    cap.release()
                    raise
            cap.release()
    return None, None


def probe_cameras(max_index: int = 4) -> list[tuple[int, int, int]]:
    """Return available camera indices with resolution as list of (index, width, height)."""
    found = []
    backend = cv2.CAP_DSHOW if (sys.platform == "win32" and hasattr(cv2, "CAP_DSHOW")) else None
    for idx in range(max_index):
        cap = cv2.VideoCapture(idx) if backend is None else cv2.VideoCapture(idx, backend)
        if not cap.isOpened() and backend is not None:
            cap.release()
            cap = cv2.VideoCapture(idx)
        ok, frame = (cap.read() if cap.isOpened() else (False, None))
        if ok and frame is not None:
            h, w = frame.shape[:2]
            found.append((idx, w, h))
        cap.release()
    return found


def window_closed(window: str) -> bool:
    """Return True if the user closed the OpenCV window via its close button."""
    try:
        return cv2.getWindowProperty(window, cv2.WND_PROP_VISIBLE) < 1
    except cv2.error:
        return True
