# Repository Guidelines

## Project Structure & Module Organization

Mirra is a Windows desktop virtual-camera application targeting Windows x64 (`v0.6.0` pure-Rust standalone app + Python 3.14.10 legacy/test harness).

- `native/src/bin/mirra_app.rs`, `native/src/ui/`, and `native/src/app/` implement the standalone Rust desktop Studio Console (`eframe`/`wgpu` DX12, bundled as `Mirra.exe` via `build_native_portable.ps1`). `native/build.rs` embeds `build_assets/app.ico` into both `mirra-app.exe` and `mirra-core.exe`.
- `native/src/lib.rs`, `native/src/modes/`, `native/src/gpu.rs`, `native/src/tracking.rs`, and `native/src/unity.rs` run camera capture, MediaPipe C inference, DX12 shaders, the Preview window, and UnityCapture virtual-camera export.
- `app.py` / `mirra/` (`mirra/core/`, `mirra/platform/windows.py`, `mirra/ui/qt/`, `mirra/modes/<mode_id>/`) hold the legacy Python/Qt Quick shell and parity modules kept for automated tests and comparison.
- `assets/<mode_id>/`, `models/`, `driver/`, and `build_assets/` contain runtime resources (`make_icon.py` generates `logo.png` and `app.ico`). Tests live under `native/tests/`, `native/src/**`, and `tests/`; architecture guidance is in `docs/architecture.md`.

Christmas Tree and Snowman run exclusively on Mirra Rust Core (`native/src/modes/tree/`, `native/src/modes/snowman/`, `native_only=True`) without Qt WebEngine; all MediaPipe models including `selfie_segmenter_landscape.tflite` live in `models/`. Keep the 30 FPS cap and preview-only diagnostics.

Keep mode-specific imports out of the shared shell. Registry imports must remain lightweight; load engines and views lazily. Provide Qt actions, guides, and expressions through `ModeSpec.load_qt_content`; calibration metadata must not import camera libraries.

Fog Mirror uses optional `load_qt_controls`/`load_config_spec` callbacks, session/revision ACKs, and `fog_mirror_config.json`. Compile GPU assets with `.\.venv\Scripts\python.exe tools/build_fog_shaders.py` before running from source after shader changes; the portable build does this automatically. Keep personal mode configs untracked.

## Build, Test, and Development Commands

Run from the repository root in PowerShell:

```powershell
cargo fmt --manifest-path native/Cargo.toml --check
cargo test --manifest-path native/Cargo.toml --release --locked
cargo clippy --manifest-path native/Cargo.toml --release --locked --all-targets -- -D warnings
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_native_portable.ps1 -CreateZip
.\dist-native\Mirra_Native_Portable\Mirra.exe --check-ui

py -3.14 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements-dev.txt
.\.venv\Scripts\python.exe -m pytest -v tests
.\.venv\Scripts\python.exe -m pip check
```

These commands format-check, test, lint, and package the standalone pure-Rust Windows x64 portable app under `dist-native/Mirra_Native_Portable/` (`132.8 MB`, ZIP `71.50 MB`), and validate Python parity tests and dependencies. Omit `-CreateZip` to skip archive creation.

## Coding Style & Naming Conventions

Follow `.editorconfig` and `.gitattributes`: four-space indentation, UTF-8, `snake_case` functions/modules, `PascalCase` classes, and `UPPER_CASE` constants. Add type hints to public interfaces. No formatter or linter is configured; follow surrounding style. Resolve resources through `mirra.core.paths`, never the current working directory. Preserve worker CLI flags and the stdin/`@@EVENT:` protocol when extending modes.

## Testing Guidelines

Use pytest with `test_*.py` files and `test_*` functions. Add regression tests for changed behavior, especially mode isolation, calibration, paths, and worker events. GUI smoke tests require a desktop session; native inference tests use `models/`. Report hardware checks separately from automated event-output tests. No numeric coverage threshold is configured. Validate portable builds when changing imports or packaging.

## Commit & Pull Request Guidelines

Use short, imperative commit subjects with a type prefix, such as `refactor: isolate mode views` or `chore: release v0.1.0`. PRs should explain behavior changes, reference relevant issues, report validation and limitations, and include screenshots for UI changes.

## Configuration & Agent Instructions

Preserve dependency pins; install only `opencv-contrib-python` to avoid competing `cv2` distributions. Keep environments, build outputs, secrets, and personal `calibration*.json` files untracked. Ask before deleting files. Do not commit or push without explicit authorization.
