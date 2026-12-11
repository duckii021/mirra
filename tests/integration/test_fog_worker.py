import json
from pathlib import Path
import queue
import subprocess
import sys
import threading
import time

ROOT = Path(__file__).resolve().parents[2]


def launch(*extra):
    process = subprocess.Popen([sys.executable, str(ROOT / 'app.py'), '--mode', 'fog_mirror',
        '--worker', '--no-vcam', '--camera', '9999', '--skip-check', *extra],
        cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, encoding='utf-8', errors='replace')
    events = queue.Queue()
    def read():
        for line in process.stdout:
            if line.startswith('@@EVENT:'): events.put(json.loads(line[8:]))
    threading.Thread(target=read, daemon=True).start()
    return process, events


def wait_for(events, kind, timeout=20):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        event = events.get(timeout=max(.01, deadline - time.monotonic()))
        if event['type'] == kind: return event
    raise AssertionError(kind)


def test_fog_invalid_camera_after_real_config_handshake():
    process, events = launch()
    try:
        ready = wait_for(events, 'worker_ready')
        process.stdin.write(json.dumps({'type': 'configure', 'session': ready['session'], 'revision': 0, 'patch': {}}) + '\n')
        process.stdin.flush()
        wait_for(events, 'config_applied')
        error = wait_for(events, 'error')
        assert '9999' in error['message']
        assert process.wait(timeout=10) != 0
    finally:
        if process.poll() is None: process.kill(); process.wait()


def test_stop_during_handshake_exits_without_opening_camera():
    process, events = launch()
    try:
        wait_for(events, 'worker_ready')
        process.stdin.write('stop\n'); process.stdin.flush()
        assert process.wait(timeout=10) == 0
        remaining = []
        while not events.empty(): remaining.append(events.get()['type'])
        assert 'opening_camera' not in remaining
    finally:
        if process.poll() is None: process.kill(); process.wait()


def test_missing_configuration_times_out_and_help_does_not_open_devices():
    process, events = launch('--config-timeout', '0.2')
    try:
        wait_for(events, 'worker_ready')
        assert 'cấu hình' in wait_for(events, 'error')['message'].lower()
        assert process.wait(timeout=10) != 0
    finally:
        if process.poll() is None: process.kill(); process.wait()
    result = subprocess.run([sys.executable, str(ROOT / 'app.py'), '--mode', 'fog_mirror', '--help'], capture_output=True, timeout=15)
    assert result.returncode == 0 and b'--size' in result.stdout
