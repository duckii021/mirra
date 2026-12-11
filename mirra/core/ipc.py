"""Shared ipc helpers for Mirra."""
import json
import sys
import threading


def configure_stdio_utf8() -> None:
    """Ensure piped stdout/stderr use UTF-8 with immediate line flushing."""
    for stream in (sys.stdout, sys.stderr):
        if stream is not None and hasattr(stream, "reconfigure"):
            try:
                stream.reconfigure(encoding="utf-8", errors="replace", line_buffering=True)
            except Exception:
                pass


def emit(worker_mode: bool, event_type: str, **payload) -> None:
    """Emit a structured JSON event line to stdout when running under GUI worker mode."""
    if worker_mode:
        print("@@EVENT:" + json.dumps({"type": event_type, **payload}, ensure_ascii=False), flush=True)


def start_stdin_listener(cmd_queue):
    """Read line commands from GUI parent process without blocking the frame loop."""

    def _reader():
        if sys.stdin is None:
            return
        try:
            for line in sys.stdin:
                cmd = line.strip()
                if cmd:
                    cmd_queue.put(cmd)
                if cmd == "stop":
                    break
        except Exception:
            pass

    t = threading.Thread(target=_reader, daemon=True)
    t.start()
    return t
