# Repository Guidelines

## Project Structure & Module Organization

Mirra is a Windows desktop virtual-camera application targeting Python 3.14.10 x64.

- `app.py` is the stable launcher; `mirra/app.py` routes GUI, CLI, and worker execution.
- `mirra/core/` contains camera I/O, resource paths, model downloads, timing, and IPC.
- `mirra/platform/windows.py` handles virtual-camera driver integration.
- `mirra/ui/qt/` owns the default Qt Quick shell, QML, and QProcess bridge. `mirra/ui/worker.py` holds shared worker helpers; Tk is no longer supported.
- `mirra/modes/<mode_id>/` owns each mode's metadata, processing, calibration, and optional view. Register modes in `mirra/modes/registry.py` using `ModeSpec`.
- `assets/<mode_id>/`, `models/`, `driver/`, and `build_assets/` contain runtime resources. Tests mirror responsibilities under `tests/`; architecture guidance is in `docs/architecture.md`.

Christmas Tree and Snowman run exclusively on Mirra Rust Core (`native/src/modes/tree/`, `native/src/modes/snowman/`, `native_only=True`) without Qt WebEngine; all MediaPipe models including `selfie_segmenter_landscape.tflite` live in `models/`. Keep the 30 FPS cap and preview-only diagnostics.

Keep mode-specific imports out of the shared shell. Registry imports must remain lightweight; load engines and views lazily. Provide Qt actions, guides, and expressions through `ModeSpec.load_qt_content`; calibration metadata must not import camera libraries.

Fog Mirror uses optional `load_qt_controls`/`load_config_spec` callbacks, session/revision ACKs, and `fog_mirror_config.json`. Compile GPU assets with `.\.venv\Scripts\python.exe tools/build_fog_shaders.py` before running from source after shader changes; the portable build does this automatically. Keep personal mode configs untracked.

## Build, Test, and Development Commands

Run from the repository root in PowerShell:

```powershell
py -3.14 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements-dev.txt
.\.venv\Scripts\python.exe app.py
.\.venv\Scripts\python.exe -m pytest -v tests
.\.venv\Scripts\python.exe -m pip check
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_portable.ps1
```

These commands create the environment, install dependencies, launch the GUI, run tests, check dependency consistency, and build `dist/Mirra_Portable/`. Add `-CreateZip` to package a ZIP. Preview without virtual-camera output using `.\.venv\Scripts\python.exe app.py --mode reaction --no-vcam`.

## Coding Style & Naming Conventions

Follow `.editorconfig` and `.gitattributes`: four-space indentation, UTF-8, `snake_case` functions/modules, `PascalCase` classes, and `UPPER_CASE` constants. Add type hints to public interfaces. No formatter or linter is configured; follow surrounding style. Resolve resources through `mirra.core.paths`, never the current working directory. Preserve worker CLI flags and the stdin/`@@EVENT:` protocol when extending modes.

## Testing Guidelines

Use pytest with `test_*.py` files and `test_*` functions. Add regression tests for changed behavior, especially mode isolation, calibration, paths, and worker events. GUI smoke tests require a desktop session; native inference tests use `models/`. Report hardware checks separately from automated event-output tests. No numeric coverage threshold is configured. Validate portable builds when changing imports or packaging.

## Commit & Pull Request Guidelines

Use short, imperative commit subjects with a type prefix, such as `refactor: isolate mode views` or `chore: release v0.1.0`. PRs should explain behavior changes, reference relevant issues, report validation and limitations, and include screenshots for UI changes.

## Configuration & Agent Instructions

Preserve dependency pins; install only `opencv-contrib-python` to avoid competing `cv2` distributions. Keep environments, build outputs, secrets, and personal `calibration*.json` files untracked. Ask before deleting files. Do not commit or push without explicit authorization.
