"""Shared camera helpers for Mirra."""
import sys

import cv2


def open_camera(camera_index: int, size_str: str):
    """Open webcam and read warm-up frames; on Windows fall back to DirectShow if needed."""
    backends = [None]
    if sys.platform == "win32" and hasattr(cv2, "CAP_DSHOW"):
        backends.append(cv2.CAP_DSHOW)
    for backend in backends:
        cap = cv2.VideoCapture(camera_index) if backend is None else cv2.VideoCapture(camera_index, backend)
        if cap.isOpened() and "x" in size_str:
            w, h = size_str.lower().split("x")
            cap.set(cv2.CAP_PROP_FRAME_WIDTH, int(w))
            cap.set(cv2.CAP_PROP_FRAME_HEIGHT, int(h))
        ok, frame = False, None
        if cap.isOpened():
            for _ in range(5):
                ok, frame = cap.read()
                if not ok:
                    break
        if ok and frame is not None:
            return cap, frame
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
