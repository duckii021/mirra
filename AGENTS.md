# Repository Guidelines

## Project Structure & Module Organization

Mirra is a **100% pure-Rust** Windows x64 desktop virtual-camera application (`v1.0.0`, zero Python/Qt runtime or build dependencies).

- `native/src/bin/mirra_app.rs`, `native/src/ui/`, and `native/src/app/` implement the standalone Rust desktop Studio Console (`eframe` with `Glow`/OpenGL primary renderer and DX12 `wgpu` fallback, bundled as `Mirra.exe` via `build_native_portable.ps1`). `native/build.rs` embeds `build_assets/app.ico` into both `mirra-app.exe` and `mirra-core.exe`.
- `native/src/lib.rs`, `native/src/modes/` (`reaction`, `fog`, `tree`, `snowman`), `native/src/gpu.rs`, `native/src/camera.rs`, `native/src/pipeline.rs`, `native/src/tracking.rs`, and `native/src/unity.rs` run Windows Media Foundation capture, MediaPipe C inference, DX12 shaders, the Preview `winit` window, and UnityCapture virtual-camera export.
- `scripts/fetch_mediapipe.ps1` downloads and SHA-256-verifies the pinned `libmediapipe.dll` (`1.3.0`) into `third_party/mediapipe/` (binary untracked; `LICENSE` and `NOTICE` tracked).
- `assets/reaction/`, `models/`, `driver/`, and `build_assets/` contain runtime resources. Tests live under `native/tests/` and `native/src/**`; architecture and benchmark records live in `docs/`.

Keep the 30 FPS cap and preview-only diagnostics. Keep personal `calibration*.json` and `fog_mirror_config.json` files untracked.

## Build, Test, and Development Commands

Run from the repository root in PowerShell:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch_mediapipe.ps1
cargo fmt --manifest-path native/Cargo.toml --check
cargo clippy --manifest-path native/Cargo.toml --release --locked --all-targets -- -D warnings
cargo test --manifest-path native/Cargo.toml --release --locked
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_native_portable.ps1 -CreateZip
.\dist-native\Mirra_Native_Portable\Mirra.exe --check-ui
```

These commands fetch/verify `libmediapipe.dll`, format-check, lint, test, and package the standalone pure-Rust Windows x64 portable app under `dist-native/Mirra_Native_Portable/` (`133.2 MB`, ZIP `71.66 MB`). Omit `-CreateZip` to skip archive creation.

## Coding Style & Naming Conventions

Follow `.editorconfig` and `.gitattributes`: four-space indentation, UTF-8, `snake_case` functions/modules, `PascalCase` structs/enums, `UPPER_CASE` constants, LF for Rust/Markdown/TOML and CRLF for `.ps1`/`.bat`. Format with `cargo fmt` and keep `cargo clippy --all-targets -- -D warnings` clean.

## Testing Guidelines

Add unit tests alongside changed Rust modules and integration tests in `native/tests/protocol.rs`. Hardware webcam tests (`native/tests/reconnect.rs`) stay `#[ignore]` by default. Report hardware checks separately from automated unit/CLI tests. Validate `build_native_portable.ps1` and `Mirra.exe --check-ui` when changing packaging, assets, or UI startup.

## Commit & Pull Request Guidelines

Use short, imperative commit subjects with a type prefix, such as `fix: prevent minimized wgpu staging leak` or `chore: release v1.0.0`. PRs should explain behavior changes, report validation and limitations, and include screenshots for UI changes.

## Configuration & Agent Instructions

Keep `native/Cargo.lock`, pinned `libmediapipe.dll` SHA-256 (`18987559ca8c666e379bba11cb769c2ef37d1eea29bf5dbf2b48808598a9de0b`), and `third_party/mediapipe/{LICENSE,NOTICE}` intact. Keep build outputs, secrets, `third_party/mediapipe/libmediapipe.dll`, and personal config files untracked. Ask before deleting files. Do not commit or push without explicit authorization.
