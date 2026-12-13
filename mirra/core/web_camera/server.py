"""Expose one effect and its shared resources to a local WebEngine page."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import struct
from threading import Thread
from urllib.parse import urlsplit

TYPES = {".html": "text/html", ".js": "text/javascript", ".css": "text/css",
         ".wasm": "application/wasm", ".task": "application/octet-stream",
         ".tflite": "application/octet-stream"}


def serve_assets(root: Path, token: str, capture) -> ThreadingHTTPServer:
    # Keep module workers and model requests on the same loopback origin.
    files = {}
    # Older portable installs can still have private copies of shared scripts.
    for base in (root, root.parent / "shared"):
        for path in base.rglob("*"):
            if path.suffix in TYPES and path.is_file() and path.resolve().is_relative_to(base.resolve()):
                files["/" + path.relative_to(base).as_posix()] = path

    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def do_GET(self):
            if self.path == "/live":
                if self.headers.get("X-Mirra") != token:
                    self.send_error(403)
                    return
                frame = capture.take()
                if frame is None:
                    self.send_error(503)
                    return
                # Two 32-bit lengths precede the JSON, mask and camera JPEG.
                meta, mask = capture.tracker.result
                header = struct.pack("<II", len(meta), len(mask)) + meta + mask
                self.send_response(200)
                self.send_header("Content-Type", "application/octet-stream")
                self.send_header("Cache-Control", "no-store")
                self.send_header("Content-Length", str(len(header) + frame.nbytes))
                self.end_headers()
                self.wfile.write(header)
                self.wfile.write(memoryview(frame))
                return
            file = files.get(urlsplit(self.path).path)
            if not file or self.headers.get("Host") != f"127.0.0.1:{self.server.server_port}":
                self.send_error(404)
                return
            data = file.read_bytes()
            self.send_response(200)
            self.send_header("Content-Type", TYPES[file.suffix])
            self.send_header("Content-Length", str(len(data)))
            self.send_header("X-Frame-Options", "DENY")
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *args):
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    Thread(target=server.serve_forever, daemon=True).start()
    return server
