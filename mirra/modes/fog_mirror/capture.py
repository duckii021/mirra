"""Bounded asynchronous PNG encoding with owned snapshots and result events."""
from pathlib import Path
import queue
import threading
import os
import tempfile

import cv2


class PngWriter:
    def __init__(self):
        self._jobs = queue.Queue(maxsize=1)
        self._results = queue.Queue()
        self._closed = False
        self._busy = threading.Event()
        self._thread = threading.Thread(target=self._work, daemon=True, name='Fog PNG')
        self._thread.start()

    def submit(self, request_id: str, frame_bgr, path: Path) -> bool:
        if self._closed or self._busy.is_set(): return False
        self._busy.set()
        try:
            self._jobs.put_nowait((request_id, frame_bgr.copy(), Path(path)))
            return True
        except queue.Full:
            self._busy.clear()
            return False

    def _work(self):
        while True:
            job = self._jobs.get()
            if job is None: return
            identifier, frame, path = job
            temporary = None
            try:
                if path.suffix.lower() != '.png':
                    raise ValueError('Choose a PNG output file')
                ok, data = cv2.imencode('.png', frame)
                if not ok: raise OSError('Cannot encode PNG')
                with tempfile.NamedTemporaryFile(dir=path.parent, prefix='.fog-png-', suffix='.tmp', delete=False) as stream:
                    temporary = stream.name
                    stream.write(data.tobytes())
                    stream.flush()
                    os.fsync(stream.fileno())
                os.replace(temporary, path)
                self._results.put({'type': 'command_done', 'request_id': identifier, 'name': 'save_png', 'path': str(path)})
            except Exception as error:
                self._results.put({'type': 'command_error', 'request_id': identifier, 'message': str(error)})
            finally:
                if temporary and os.path.isfile(temporary): os.unlink(temporary)
                self._busy.clear()

    def results(self) -> list[dict]:
        result = []
        while True:
            try: result.append(self._results.get_nowait())
            except queue.Empty: return result

    def close(self) -> None:
        if self._closed: return
        self._closed = True
        self._jobs.put(None)
        self._thread.join(timeout=3)
