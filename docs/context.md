# Project Context - Mirra

Updated: 2026-12-11. Target: Windows x64 / Python 3.14.10.

Mirra is a portable desktop virtual camera application. The current mode is
Reaction, derived from gazijarin/itsgiving (MIT). The application supports
independent mode engines and custom or default workspaces through ModeSpec.

## Source map

- app.py: stable launcher; mirra/app.py routes GUI, CLI and worker requests.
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
py -3.14 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements-dev.txt
.\.venv\Scripts\python.exe app.py
.\.venv\Scripts\python.exe -m pytest -v tests
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_portable.ps1
```

The portable output is dist/Mirra_Portable/Mirra.exe. Mirra.spec collects
mirra.modes and dependencies; the build script copies runtime resources beside
that executable. Contributor and agent instructions are in [AGENTS.md](../AGENTS.md).

## Current UI and validation scope

The GUI opens directly into Reaction; registered modes appear in its sidebar.
Version 0.1.2 uses Qt Quick exclusively; v0.1.1 was the last Tk release.
ModeSpec.load_qt_content supplies actions, guides and expression cards. Calibration
metadata uses reaction/baseline.py without importing camera/inference libraries.
Development now includes Reaction and Fog Mirror (not yet released after v0.1.2).
Fog Mirror uses a dedicated QRhi/D3D11 worker and hand tracking only. Each session
starts clear. Open palms generate fog after a short hold; full fists wipe and
thumb/index pinches write. Writing/wiping suppresses fog from the other hand.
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
