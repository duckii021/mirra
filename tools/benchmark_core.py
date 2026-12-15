"""Measure Mirra Core without saving webcam images, audio, or landmarks."""

import argparse
import hashlib
import json
import os
import platform
import statistics
import subprocess
import threading
import time
from pathlib import Path

from benchmark_modes import ROOT, sample_gpu, series


def memory_windows(samples: list[tuple], warmup: int, duration: int) -> list[dict]:
    """Report per-minute medians so a high-water mark is not mistaken for a leak."""
    result = []
    for offset in range(0, duration, 60):
        group = [s for s in samples if offset <= s[0] - warmup < offset + 60]
        if group:
            result.append({
                "start_s": offset, "n": len(group),
                "working_mib": round(statistics.median(s[2] for s in group), 2),
                "private_mib": round(statistics.median(s[3] for s in group), 2),
                "handles": round(statistics.median(s[4] for s in group)),
            })
    return result


def measure(args: argparse.Namespace) -> dict:
    import psutil

    end = args.warmup + args.seconds
    command = [str(args.exe), "--size", args.size, "--duration", str(end + 1), "--benchmark"]
    if args.image:
        command.extend(["--image", str(args.image)])
    else:
        command.extend(["--camera", str(args.camera)])
    if args.mode:
        command.extend(["--mode", args.mode])
    elif args.tracking:
        command.extend(["--tracking", args.tracking])
    if args.vcam:
        command.append("--vcam")

    events = []
    samples = []
    gpu = []
    ready = threading.Event()
    finished = threading.Event()
    process = subprocess.Popen(command, stdout=subprocess.PIPE, text=True, encoding="utf-8")
    worker = psutil.Process(process.pid)
    receiver = None

    def read_events() -> None:
        for line in process.stdout:
            if line.startswith("@@EVENT:"):
                event = json.loads(line.removeprefix("@@EVENT:"))
                events.append(event)
                if event["type"] in ("running_preview", "running_vcam", "error", "stopped"):
                    ready.set()

    def read_gpu() -> None:
        while not finished.is_set():
            stamp = time.perf_counter()
            value = sample_gpu([process.pid])
            if value is not None and started + args.warmup <= stamp < started + end:
                gpu.append(value)
            finished.wait(2)

    reader = threading.Thread(target=read_events, daemon=True)
    reader.start()
    try:
        if not ready.wait(timeout=25) or not any(e["type"].startswith("running_") for e in events):
            raise RuntimeError(f"Worker did not start: {events[-2:]}")
        started = time.perf_counter()
        next_report = 60
        if args.ffmpeg:
            receiver = subprocess.Popen([
                str(args.ffmpeg), "-nostdin", "-loglevel", "error", "-f", "dshow",
                # The DirectShow default buffer barely fits one 720p BGR frame.
                "-rtbufsize", "32M",
                "-video_size", args.size, "-framerate", "30", "-i", "video=Unity Video Capture",
                "-fps_mode", "passthrough", "-f", "null", "-",
            ])
        if args.gpu:
            threading.Thread(target=read_gpu, daemon=True).start()
        while process.poll() is None:
            elapsed = time.perf_counter() - started
            if elapsed > end + 10:
                raise TimeoutError("Worker failed to stop")
            if receiver is not None and receiver.poll() is not None:
                raise RuntimeError("DirectShow receiver exited early")
            if args.warmup <= elapsed < end:
                cpu = worker.cpu_times()
                memory = worker.memory_info()
                samples.append((elapsed, cpu.user + cpu.system, memory.rss / 1024**2,
                                memory.private / 1024**2, worker.num_handles()))
                if elapsed - args.warmup >= next_report:
                    print(f"{next_report}s: working={samples[-1][2]:.1f} MiB, "
                          f"private={samples[-1][3]:.1f} MiB", flush=True)
                    next_report += 60
            time.sleep(.25)
        reader.join(timeout=3)
        if process.returncode or not events or events[-1]["type"] != "stopped":
            raise RuntimeError(f"Worker failed: {events[-2:]}")
    finally:
        finished.set()
        for child in (receiver, process):
            if child is not None and child.poll() is None:
                child.terminate()
                child.wait(timeout=5)
        process.stdout.close()

    frames = [e for e in events if e["type"] == "frame" and args.warmup <= e["timestamp"] < end]
    exports = [e for e in events if e["type"] == "export" and args.warmup <= e["timestamp"] < end]
    requests = [e for e in (exports or frames) if e.get("requested")]
    cpu = [100 * (b[1] - a[1]) / ((b[0] - a[0]) * (os.cpu_count() or 1))
           for a, b in zip(samples, samples[1:])]
    if not frames or not samples or (args.vcam and not requests):
        raise RuntimeError("Missing frames or UnityCapture receiver")
    if frames[-1]["timestamp"] < end - .5 or samples[-1][0] < end - .75:
        raise RuntimeError(f"Incomplete benchmark duration: last frame {frames[-1]['timestamp']:.2f}s, "
                           f"last memory sample {samples[-1][0]:.2f}s, expected {end}s")
    preview_count = sum(f["preview"] for f in frames)
    request_count = len(requests)
    return {
        "host": {"os": platform.platform(), "logical_cpus": os.cpu_count()},
        "exe_sha256": hashlib.sha256(args.exe.read_bytes()).hexdigest(),
        "worker": next(e for e in events if e["type"].startswith("running_")),
        "size": args.size, "mode": args.mode,
        "tracking": {"christmas_tree": "hands,pose,mask", "snowman": "hands,pose,face",
                     "reaction": "hands,pose,face", "fog_mirror": "hands"}.get(args.mode, args.tracking),
        "source": "image" if args.image else f"webcam {args.camera}",
        "image_sha256": hashlib.sha256(args.image.read_bytes()).hexdigest() if args.image else None,
        "warmup_s": args.warmup, "duration_s": args.seconds,
        "fps": len(frames) / args.seconds,
        "preview_fps": preview_count / args.seconds,
        "unity_requests_fps": request_count / args.seconds,
        "preview_continuous": preview_count == len(frames),
        "interval_ms": series([f["interval_ms"] for f in frames]),
        "capture_to_submit_ms": series([f["capture_to_submit_ms"] for f in frames]),
        "readback_ms": series([e["readback_ms"] for e in exports]),
        "capture_to_send_ms": series([e["capture_to_send_ms"] for e in exports]),
        "unity_request_interval_ms": series([(b["timestamp"] - a["timestamp"]) * 1000
                                             for a, b in zip(requests, requests[1:])]),
        "minute_samples": memory_windows(samples, args.warmup, args.seconds),
        "peak_private_mib": max(s[3] for s in samples),
        "max_interval_ms": max(f["interval_ms"] for f in frames),
        "interruptions": sum(e["type"] == "camera_disconnected" for e in events),
        "cpu_percent_of_host": series(cpu), "gpu_busiest_engine_percent": series(gpu),
        "peak_working_mib": max(s[2] for s in samples),
        "frames_over_50ms": sum(f["interval_ms"] > 50 for f in frames),
        "telemetry": [e for e in events if e["type"] == "telemetry"],
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=ROOT / "dist-native/MirraCore/mirra-core.exe")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--warmup", type=int, default=5)
    parser.add_argument("--seconds", type=int, default=20)
    parser.add_argument("--size", default="1280x720")
    parser.add_argument("--image", type=Path)
    parser.add_argument("--camera", type=int, default=0)
    detectors = parser.add_mutually_exclusive_group()
    detectors.add_argument("--tracking", default="all")
    detectors.add_argument("--mode", choices=["christmas_tree", "snowman", "reaction", "fog_mirror"])
    parser.add_argument("--vcam", action="store_true")
    parser.add_argument("--ffmpeg", type=Path, help="Optional DirectShow receiver for --vcam")
    parser.add_argument("--gpu", action="store_true")
    args = parser.parse_args()
    if args.output.exists() or args.seconds < 1 or args.warmup < 0 or (args.ffmpeg and not args.vcam):
        parser.error("Choose a new output, valid duration, and use --ffmpeg only with --vcam")
    try:
        result = measure(args)
    except ModuleNotFoundError as exc:
        if exc.name != "psutil":
            raise
        parser.error("Install the benchmark dependency with python -m pip install psutil==7.2.2")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with args.output.open("x", encoding="utf-8") as stream:
        json.dump(result, stream, ensure_ascii=False, indent=2)
    if not result["preview_continuous"]:
        print("Preview missed presentations. Use preview_fps for display throughput, not worker fps.")
    print(json.dumps({k: v for k, v in result.items() if k != "telemetry"}))


if __name__ == "__main__":
    main()
