"""Measure Mirra source workers with a webcam or a repeatable moving image."""

import argparse
import hashlib
import json
import os
import platform
import queue
import re
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

from benchmark_fog import percentile

ROOT = Path(__file__).resolve().parents[1]
MODES = ("reaction", "fog_mirror", "christmas_tree", "snowman")
SCENARIOS = ("preview", "vcam")


def series(values):
    return {
        "n": len(values), "p50": statistics.median(values) if values else None,
        "p95": percentile(values, .95),
    }


def summarize(events, duration):
    report = {}
    for metric in sorted({event["metric"] for event in events}):
        rows = [event for event in events if event["metric"] == metric]
        times = sorted(row.get("timeline", row["stamp"]) for row in rows)
        intervals = [(b - a) * 1000 for a, b in zip(times, times[1:])]
        report[metric] = {
            "count": len(rows), "per_second": len(rows) / duration,
            "interval_ms": {**series(intervals), "max": max(intervals, default=None)},
            "cost_ms": series([row["ms"] for row in rows if row["ms"] is not None]),
        }
    return report


def process_tree(process):
    import psutil

    processes = {}
    for member in [process, *process.children(recursive=True)]:
        try:
            cpu = member.cpu_times()
            memory = member.memory_info()
            processes[member.pid] = {
                "cpu_s": cpu.user + cpu.system,
                "working_mib": memory.rss / 1024**2,
                "private_mib": getattr(memory, "private", 0) / 1024**2,
            }
        except psutil.Error:
            continue
    return processes


def sample_gpu(pids):
    if sys.platform != "win32":
        return None
    command = (
        "Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine | "
        "Select-Object Name,UtilizationPercentage | ConvertTo-Json -Compress"
    )
    try:
        output = subprocess.check_output(["powershell", "-NoProfile", "-Command", command],
                                         text=True, timeout=6, stderr=subprocess.DEVNULL)
        rows = json.loads(output)
    except (OSError, subprocess.SubprocessError, ValueError):
        return None
    engines = {}
    for row in rows if isinstance(rows, list) else [rows]:
        match = re.fullmatch(r"pid_(\d+)_(.+)", row["Name"])
        if match and int(match[1]) in pids:
            name = match[2]
            engines[name] = engines.get(name, 0) + int(row["UtilizationPercentage"])
    return max(engines.values(), default=0)


def measure(args, mode, scenario, output):
    import psutil

    fixture = args.image or (args.fixtures / (mode + ".jpg") if args.fixtures else None)
    command = [sys.executable, str(ROOT / "tools/benchmark_capture.py"), mode, scenario,
               args.size.lower(), str(args.camera), str(args.rate)]
    digest = None
    if fixture:
        fixture = fixture.resolve(strict=True)
        digest = hashlib.sha256(fixture.read_bytes()).hexdigest()
        command.append(str(fixture))
    process = subprocess.Popen(command, cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    worker = psutil.Process(process.pid)
    incoming = queue.Queue()
    gpu = []
    memory = []
    cancel_gpu = threading.Event()

    def reader():
        with output.with_suffix(".log").open("w", encoding="utf-8") as log:
            for line in process.stdout:
                if line.startswith("@@EVENT:"):
                    try:
                        event = json.loads(line[8:])
                    except ValueError:
                        log.write(line)
                    else:
                        incoming.put(event)
                        if event["type"] == "benchmark":
                            continue
                        log.flush()
                        log.write(line)
                else:
                    log.write(line)
        incoming.put({"type": "exit"})

    def gpu_reader():
        while not cancel_gpu.is_set():
            try:
                pids = {worker.pid, *(p.pid for p in worker.children(recursive=True))}
            except psutil.Error:
                break
            start = time.perf_counter()
            value = sample_gpu(pids)
            if value is not None:
                gpu.append((start, value))
            cancel_gpu.wait(3)

    def send(message):
        process.stdin.write(message + "\n")
        process.stdin.flush()

    log_thread = threading.Thread(target=reader, daemon=True)
    log_thread.start()
    gpu_thread = threading.Thread(target=gpu_reader, daemon=True)
    if args.gpu:
        gpu_thread.start()
    events = []
    started = time.perf_counter()
    next_sample = start = end = None
    next_progress = 60
    actual = renderer = None
    failure = None
    measured_duration = args.duration
    try:
        while True:
            now = time.perf_counter()
            if end is not None and now >= end + .8:
                break
            if end is None and now - started > 50:
                raise RuntimeError("Worker startup timeout")
            try:
                event = incoming.get(timeout=.1)
            except queue.Empty:
                event = {}
            kind = event.get("type")
            if kind == "worker_ready":
                send(json.dumps(dict(type="configure", session=event["session"], revision=0, patch={})))
            elif kind == "renderer_ready":
                renderer = event["backend"]
            elif kind == "benchmark":
                if start is not None and start <= event["stamp"] < end:
                    events.append(event)
            elif kind == "running_" + scenario:
                if start is None:
                    actual = {key: event.get(key) for key in ("width", "height", "device")}
                    start = next_sample = now + args.warmup
                    end = start + args.duration
            elif kind == "format_confirmation":
                raise RuntimeError(f"Camera returned {event['width']}x{event['height']}; rerun with that size")
            elif kind in ("error", "exit", "stopped", "running_preview", "running_vcam"):
                raise RuntimeError(event.get("message") or event.get("error") or kind)
            if next_sample is not None and next_sample <= now <= end:
                elapsed = now - start
                snapshot = process_tree(worker)
                memory.append((round(elapsed, 3), snapshot))
                next_sample = now + 1
                if elapsed >= next_progress:
                    working = sum(row["working_mib"] for row in snapshot.values())
                    print(f"{mode} {scenario} {elapsed:.0f}/{args.duration:g}s, {working:.0f} MiB", flush=True)
                    next_progress += 60
    except (RuntimeError, OSError) as exc:
        failure = str(exc)
        measured_duration = max(0, min(args.duration, time.perf_counter() - start)) if start else 0
    finally:
        cancel_gpu.set()
        if process.poll() is None:
            try:
                send("stop")
                process.wait(8)
            except (OSError, subprocess.TimeoutExpired):
                try:
                    children = worker.children(recursive=True)
                except psutil.NoSuchProcess:
                    children = []
                for child in children:
                    try:
                        child.terminate()
                    except psutil.NoSuchProcess:
                        pass
                process.kill()
                process.wait(5)
        log_thread.join(2)
        if args.gpu:
            gpu_thread.join(7)
    totals = []
    cpu = []
    for elapsed, members in memory:
        totals.append({"elapsed_s": elapsed, "processes": len(members),
                       "working_mib": sum(row["working_mib"] for row in members.values()),
                       "private_mib": sum(row["private_mib"] for row in members.values())})
    for (t0, first), (t1, last) in zip(memory, memory[1:]):
        cpu.append(100 * sum(last[pid]["cpu_s"] - first[pid]["cpu_s"] for pid in first.keys() & last.keys())
                   / ((t1 - t0) * (os.cpu_count() or 1)))
    stats = summarize(events, measured_duration) if measured_duration else {}
    required = ("render", "send") if scenario == "vcam" else ("render",)
    missing = [metric for metric in required if metric not in stats]
    if missing:
        failure = failure or "No frame samples for " + ", ".join(missing)
    report = {
        "mode": mode, "scenario": scenario, "source": "fixture" if fixture else "webcam",
        "fixture": fixture.name if fixture else None, "fixture_sha256": digest,
        "requested_size": args.size, "fixture_rate": args.rate if fixture else None,
        "device": actual, "renderer": renderer, "duration_s": measured_duration,
        "requested_duration_s": args.duration, "warmup_s": args.warmup,
        "failure": failure, "frames": stats, "memory": totals, "cpu_percent_of_host": series(cpu),
        "gpu_busiest_engine_percent": series([value for ts, value in gpu if start and start <= ts <= end]),
    }
    output.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(mode, scenario, failure or {k: round(v["per_second"], 1) for k, v in stats.items()}, flush=True)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=(*MODES, "all"), default="all")
    parser.add_argument("--scenario", choices=(*SCENARIOS, "all"), default="all")
    parser.add_argument("--size", default="1280x720")
    parser.add_argument("--camera", type=int, default=0)
    parser.add_argument("--duration", type=float, default=20)
    parser.add_argument("--warmup", type=float, default=5)
    parser.add_argument("--rate", type=float, default=30)
    parser.add_argument("--gpu", action="store_true")
    parser.add_argument("--output", type=Path, required=True)
    sources = parser.add_mutually_exclusive_group(required=True)
    sources.add_argument("--image", type=Path)
    sources.add_argument("--fixtures", type=Path, help="Directory with one <mode>.jpg per selected mode")
    sources.add_argument("--webcam", action="store_true", help="Read the selected camera without saving frames")
    args = parser.parse_args()
    if (not re.fullmatch(r"[1-9]\d{0,4}x[1-9]\d{0,4}", args.size.lower()) or
            not 1 <= args.rate <= 120 or not 2 <= args.duration <= 3600 or not 0 <= args.warmup <= 120 or
            args.camera < 0):
        parser.error("Invalid size, rate, duration, warm-up or camera")
    try:
        import psutil
    except ImportError:
        parser.error("Install the benchmark dependency with python -m pip install psutil==7.2.2")
    modes = MODES if args.mode == "all" else (args.mode,)
    scenarios = SCENARIOS if args.scenario == "all" else (args.scenario,)
    fixtures = []
    if args.image:
        fixtures.append(args.image)
    elif args.fixtures:
        fixtures.extend(args.fixtures / f"{mode}.jpg" for mode in modes)
    for fixture in fixtures:
        if not fixture.is_file():
            parser.error(f"Fixture not found: {fixture}")
    args.output.mkdir(parents=True, exist_ok=True)
    report = {
        "host": {"os": platform.platform(), "cpu": os.environ.get("PROCESSOR_IDENTIFIER", platform.processor()),
                 "logical_cpus": os.cpu_count(),
                 "python": platform.python_version()},
        "commit": subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True,
                                 capture_output=True).stdout.strip(),
        "cases": [measure(args, mode, scenario, args.output / f"{mode}-{scenario}.json")
                  for mode in modes for scenario in scenarios],
    }
    (args.output / "summary.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n",
                                             encoding="utf-8")
    return int(any(case["failure"] for case in report["cases"]))


if __name__ == "__main__":
    raise SystemExit(main())
