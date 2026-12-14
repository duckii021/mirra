"""Keep the sensor aspect ratio in Win32 HighGUI's stretch-to-fill client area."""
import cv2
import numpy as np


class Preview:
    def __init__(self) -> None:
        self._canvas: np.ndarray | None = None

    def fit(self, frame: np.ndarray, width: int, height: int) -> np.ndarray:
        h, w = frame.shape[:2]
        if min(width, height) <= 0 or abs(width * h - height * w) <= max(w, h) / 2:
            return frame

        # Pad at camera resolution when possible. Limit memory for very narrow
        # windows and large HiDPI desktops, letting HighGUI do the final scaling.
        scale = min(max(w / width, h / height), 2 * max(w, h) / max(width, height))
        cw, ch = max(1, round(width * scale)), max(1, round(height * scale))
        fit = min(cw / w, ch / h)
        fw, fh = max(1, round(w * fit)), max(1, round(h * fit))
        x, y = (cw - fw) // 2, (ch - fh) // 2
        if self._canvas is None or self._canvas.shape[:2] != (ch, cw):
            self._canvas = np.zeros((ch, cw, 3), dtype=frame.dtype)
        target = self._canvas[y:y + fh, x:x + fw]
        if (fw, fh) == (w, h):
            target[:] = frame
        else:
            cv2.resize(frame, (fw, fh), dst=target, interpolation=cv2.INTER_LINEAR)
        return self._canvas

    def show(self, title: str, frame: np.ndarray) -> None:
        try:
            _, _, width, height = cv2.getWindowImageRect(title)
        except cv2.error:
            # Closing the window can invalidate its handle between frames.
            return
        if width > 0 and height > 0:
            cv2.imshow(title, self.fit(frame, width, height))
