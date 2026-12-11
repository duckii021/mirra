"""Measure the real Fog worker without recording camera frames or audio."""
import argparse
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import queue
import statistics
import subprocess
import sys
import threading
import time
from types import SimpleNamespace


def memory_mib(process) -> float | None:
    if sys.platform != 'win32': return None
    class Counters(ctypes.Structure):
        _fields_ = [('cb', wintypes.DWORD), ('faults', wintypes.DWORD)] + [(n, ctypes.c_size_t) for n in
            ('peak', 'working', 'quota1', 'quota2', 'quota3', 'quota4', 'pagefile', 'peakpagefile', 'private')]
    value = Counters()
    value.cb = ctypes.sizeof(value)
    api = ctypes.WinDLL('psapi').GetProcessMemoryInfo
    api.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD]
    return value.working / 1024 ** 2 if api(int(process._handle), ctypes.byref(value), value.cb) else None


def cpu_seconds(process) -> float:
    if sys.platform != 'win32': return 0.
    values = [wintypes.FILETIME() for _ in range(4)]
    api = ctypes.WinDLL('kernel32').GetProcessTimes
    api.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
    if not api(int(process._handle), *(ctypes.byref(v) for v in values)):
        return 0.
    return sum((v.dwHighDateTime << 32) + v.dwLowDateTime for v in values[2:]) / 10_000_000


def percentile(values, fraction):
    values = sorted(values)
    return values[min(len(values) - 1, int(len(values) * fraction))] if values else None


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--size', default='1280x720')
    parser.add_argument('--scenario', choices=['preview', 'vcam'], default='preview')
    parser.add_argument('--camera', type=int, default=0)
    parser.add_argument('--duration', type=float, default=10)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--exe', type=Path)
    args = parser.parse_args()
    if args.duration <= 0: parser.error('duration must be positive')
    root = Path(__file__).resolve().parents[1]
    command = [str(args.exe.resolve())] if args.exe else [sys.executable, str(root / 'app.py')]
    command += ['--mode', 'fog_mirror', '--worker', '--camera', str(args.camera), '--size', args.size, '--skip-check']
    if args.scenario == 'preview': command.append('--no-vcam')
    process = subprocess.Popen(command, cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True, encoding='utf-8', errors='replace',
        creationflags=subprocess.CREATE_NO_WINDOW if sys.platform == 'win32' else 0)
    events = queue.Queue()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    def reader():
        with args.output.with_suffix('.log').open('w', encoding='utf-8') as log:
            for line in process.stdout:
                log.write(line)
                if line.startswith('@@EVENT:'):
                    events.put(json.loads(line[8:]))
    thread = threading.Thread(target=reader, daemon=True)
    thread.start()
    session = None
    samples, latencies, memory = [], [], []
    pending = {}
    actual = None
    renderer = None
    measured = process
    measured_handle = None
    def send(data):
        process.stdin.write(json.dumps(data) + '\n'); process.stdin.flush()
    try:
        deadline = time.monotonic() + 45
        while time.monotonic() < deadline:
            try: event = events.get(timeout=.2)
            except queue.Empty:
                if process.poll() is not None: raise RuntimeError('Worker exited; see diagnostic log')
                continue
            kind = event['type']
            if kind == 'worker_ready':
                session = event['session']
                if sys.platform == 'win32':
                    api = ctypes.WinDLL('kernel32').OpenProcess
                    api.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
                    api.restype = wintypes.HANDLE
                    measured_handle = api(0x410, False, event['pid'])
                    if not measured_handle: raise OSError('Cannot measure worker process')
                    measured = SimpleNamespace(_handle=measured_handle)
                send({'type': 'configure', 'session': session, 'revision': 0, 'patch': {}})
            elif kind == 'renderer_ready': renderer = event['backend']
            elif kind == 'format_confirmation':
                raise RuntimeError(f"Camera returned {event['width']}x{event['height']}; rerun with this actual size explicitly.")
            elif kind == 'error': raise RuntimeError(event['message'])
            elif kind.startswith('running_'):
                if kind != 'running_' + args.scenario: raise RuntimeError('Requested virtual output fell back to Preview')
                actual = (event['width'], event['height'])
                break
        if actual is None: raise TimeoutError('Worker did not start')
        # Warm-up includes native inference, GPU, camera and microphone.
        warm = time.monotonic() + 2
        while time.monotonic() < warm:
            try: events.get(timeout=.1)
            except queue.Empty: pass
        began = time.monotonic()
        cpu_start = cpu_seconds(measured)
        revision, last_patch = 0, began - 1
        while time.monotonic() - began < args.duration:
            now = time.monotonic()
            if now - last_patch >= .5:
                revision += 1
                pending[revision] = now
                send({'type': 'configure', 'session': session, 'revision': revision,
                      'patch': {'density': .5 if revision % 2 else .6}})
                last_patch = now
            try: event = events.get(timeout=.1)
            except queue.Empty:
                if process.poll() is not None: raise RuntimeError('Worker exited during measurement')
                continue
            if event['type'] == 'telemetry':
                samples.append(event)
                resident = memory_mib(measured)
                if resident is not None: memory.append(resident)
            elif event['type'] == 'config_applied' and event['revision'] in pending:
                latencies.append((time.monotonic() - pending.pop(event['revision'])) * 1000)
            elif event['type'] == 'error': raise RuntimeError(event['message'])
        elapsed = time.monotonic() - began
        cpu = (cpu_seconds(measured) - cpu_start) / elapsed / (os.cpu_count() or 1) * 100
        process.stdin.write('stop\n'); process.stdin.flush()
        code = process.wait(timeout=12)
        if code != 0: raise RuntimeError('Worker did not stop gracefully')
        report = {'scenario': args.scenario, 'size': actual, 'backend': renderer,
            'duration_s': elapsed, 'samples': len(samples), 'cpu_whole_machine_pct': cpu,
            'worker_rss_mib_mean': statistics.mean(memory) if memory else None,
            'fps_mean': statistics.mean(s['fps'] for s in samples) if samples else None,
            'readback_ms_p50': percentile([s['readbackMs'] for s in samples], .5),
            'readback_ms_p95': percentile([s['readbackMs'] for s in samples], .95),
            'command_ack_ms_p50': percentile(latencies, .5), 'command_ack_ms_p95': percentile(latencies, .95),
            'frame_age_ms_p95': percentile([s.get('frameAgeMs', 0) for s in samples], .95),
            'gpu_memory': None, 'gpu_memory_note': 'not measured', 'exit_code': code,
            'worker_only': True, 'meeting_app_consumer': False, 'recorded_media': False,
            'frozen': args.exe is not None}
        args.output.write_text(json.dumps(report, indent=2), encoding='utf-8')
        print(json.dumps(report, indent=2), flush=True)
    finally:
        if process.poll() is None:
            try:
                process.stdin.write('stop\n'); process.stdin.flush()
                process.wait(timeout=8)
            except (OSError, subprocess.TimeoutExpired):
                process.kill(); process.wait()
        thread.join(timeout=2)
        if measured_handle:
            close = ctypes.WinDLL('kernel32').CloseHandle
            close.argtypes = [wintypes.HANDLE]
            close(measured_handle)


if __name__ == '__main__':
    main()
