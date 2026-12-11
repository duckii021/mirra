# Fog Mirror GPU feasibility

Initial experiment on 2026-12-11, Windows x64/Python 3.14.10/PySide6 6.12.1.

Selected path: **Qt QRhi / Direct3D11**, with QQuickRenderControl owning the offscreen
frame/context. PySide exposes texture uploads, pipeline creation and synchronous
readback. QSB shader assets are compiled at build time by Qt Shader Baker; runtime
does not need a browser, qsb executable, Qt Widgets or Rust/C++ extension.

| Synthetic three-pass composition | Observed FPS | Readback median |
|---|---:|---:|
| 1280×720, render/readback only (2 s) | 84.23 | 7.81 ms |
| 1280×720, UnityCapture producer paced at 30 (3 s) | 30.24 | 8.26 ms |
| 1920×1080, render/readback only (2 s) | 39.59 | 14.35 ms |
| Frozen probe, 1280×720 UnityCapture (1 s) | 29.66 | 6.64 ms |

These are short feasibility runs, not final performance claims. They exclude
camera capture, hand/face inference, microphone processing and Preview display.
No meeting-app consumer was active; no camera/audio media was recorded. Synthetic
gradient orientation/color was checked against readback before measurement.

Reproduce with `python tools/probe_fog_gpu.py --vcam --output <report.json>`.
Frozen probe supports `--shaders <folder>` with precompiled QSB assets. The actual
renderer will package these assets and preserve one composed frame for PNG/vcam.
All QRhi operations run on the worker's GUI/render-owning thread; inference/audio
use separate bounded work queues. Existing sounddevice 0.5.6 provides microphone
capture on this Python environment and is now explicitly pinned.

The feasibility gate passes for continuing implementation; higher resolutions,
full inference/display workload, sustained memory use and real Discord/Zoom
acceptance remain part of final validation. GPU readback is measurable and is not
claimed to be zero-copy.
