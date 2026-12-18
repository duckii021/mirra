# Project Context - Mirra

Updated 2026-12-18 for Mirra v0.6.0 (Windows x64 pure Rust desktop + Python 3.14.10 dev/parity harness).

Mirra v0.6.0 ships Reaction, Fog Mirror, Christmas Tree and Snowman on a standalone pure-Rust desktop app (`Mirra.exe` via `native/src/bin/mirra_app.rs` + `eframe`/`wgpu` DX12 + `native/src/app/` + `native/src/ui/`) and pure-Rust `mirra-core.exe` workers using native MediaPipe C inference and DirectX 12 shaders. Reaction is derived from gazijarin/itsgiving (MIT). Legacy Python/Qt modules (`app.py`, `mirra/`) remain retained in-repo for comparison and automated regression tests while real-hardware validation completes.

## Source map

- native/src/bin/mirra_app.rs, native/src/ui/, native/src/app/: standalone Rust desktop GUI, config/model/driver management, worker orchestration and Win32 icon embedding (`native/build.rs`).
- native/src/lib.rs, native/src/modes/, native/src/gpu.rs, native/src/tracking.rs, native/src/unity.rs: `mirra-core` Media Foundation capture, MediaPipe C inference, DX12 rendering, Preview `winit` window and Unity Video Capture output.
- build_native_portable.ps1: standalone Windows x64 pure-Rust packager producing `dist-native/Mirra_Native_Portable` (`132.8 MB`) and versioned ZIP (`71.50 MB`).
- app.py: legacy Python/Qt launcher; mirra/app.py routes GUI, CLI and worker requests.
- mirra/core/: source/frozen paths, webcam, downloads, IPC and clock.
- mirra/platform/windows.py: driver detection and elevated installer helpers.
- mirra/ui/qt/: default Qt Quick/QML shell and asynchronous QProcess bridge.
- mirra/ui/worker.py: shared worker command and pipe helpers. Tk UI has been removed.
- mirra/modes/registry.py: explicit registration of lazy mode entry points.
- mirra/modes/reaction/: metadata, settings, tracking, calibration, assets,
  engine, catalog and its dedicated workspace.
- tests/: core, platform, modes, UI, architecture and integration checks.

See [architecture.md](architecture.md) for the mode extension contract and examples.

## Runtime and resources

assets/<mode_id>/, models/, driver/ and build_assets/ stay outside the source
package. Paths are resolved from the launcher/executable directory, never cwd.
Personal calibration files stay next to app.py/Mirra.exe. Virtual camera backends
remain UnityCapture or OBS. The shell starts at most one worker and exchanges
line commands on stdin and @@EVENT: JSON messages on stdout.

## Development commands (run from the repository root)

```powershell
cargo test --manifest-path native/Cargo.toml --release --locked
cargo clippy --manifest-path native/Cargo.toml --release --locked --all-targets -- -D warnings
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_native_portable.ps1 -CreateZip
.\dist-native\Mirra_Native_Portable\Mirra.exe --check-ui

py -3.14 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements-dev.txt
.\.venv\Scripts\python.exe -m pytest -v tests
```

The pure-Rust portable output is `dist-native/Mirra_Native_Portable/Mirra.exe` (`Mirra_Native_Portable-0.6.0-windows-x64.zip`). Contributor and agent instructions are in [AGENTS.md](../AGENTS.md).

## Current UI and validation scope

The GUI opens directly into Reaction; registered modes appear in its sidebar.
Version 0.1.2 uses Qt Quick exclusively; v0.1.1 was the last Tk release.
ModeSpec.load_qt_content supplies actions, guides and expression cards. Calibration
metadata uses reaction/baseline.py without importing camera/inference libraries.
Version 0.3.0 adds Christmas Tree and Snowman to Reaction and Fog Mirror.
Fog Mirror uses a dedicated QRhi/D3D11 worker and hand tracking only. Each session
starts clear. One open palm fogs the whole frame, two moving
open palms wipe, a pointing index finger writes after a 100 ms hold and a closed fist rests.
Neither face/mouth inference nor microphone input runs. Legacy mouth/audio
configuration fields remain readable for compatibility but do not activate fog;
live settings use session/revision ACKs, saving only accepted configuration to
fog_mirror_config.json. ModeSpec.load_qt_controls/load_config_spec load its UI
and validation/persistence without shared-shell mode imports. Its PNG action saves
the composed output without overlays. Reaction's 14 expressions remain effects
within Reaction. A startup mode-picker screen has been discussed but is not
implemented. Supplying only --mode selects the GUI workspace; CLI execution also
requires a flag such as --camera 0, --no-vcam or --calibrate.

Automated checks cover mode isolation, calibration, paths, native model inference,
GUI and worker startup/error events. Invalid-camera checks do not prove stdin
command handling or replace a real webcam/virtual-camera session. Record hardware
validation separately when changing capture loops or shutdown behavior.
