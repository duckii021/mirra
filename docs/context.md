# Project Context - Mirra

Updated 2026-12-25 for Mirra **v1.0.0** (100% pure-Rust Windows x64 desktop application — zero Python/Qt).

Mirra v1.0.0 ships Reaction, Fog Mirror, Christmas Tree and Snowman on a standalone pure-Rust desktop app (`Mirra.exe` via `native/src/bin/mirra_app.rs` + `eframe` `Glow`/OpenGL primary renderer with DX12 `wgpu` fallback) and pure-Rust `mirra-core.exe` workers using Windows Media Foundation, native MediaPipe C inference (`libmediapipe.dll` 1.3.0), DirectX 12 shaders, and Unity Video Capture export. Reaction is derived from gazijarin/itsgiving (MIT).

## Source map

- `native/src/bin/mirra_app.rs`, `native/src/ui/`, `native/src/app/`: Studio Console GUI, config/model/driver management, worker supervision with wake hooks and telemetry coalescing, and Win32 icon embedding (`native/build.rs`).
- `native/src/main.rs`, `native/src/lib.rs`, `native/src/modes/`, `native/src/gpu.rs`, `native/src/camera.rs`, `native/src/pipeline.rs`, `native/src/tracking.rs`, `native/src/unity.rs`: `mirra-core` capture, inference, DX12 rendering, Preview `winit` window, and UnityCapture virtual camera output.
- `scripts/fetch_mediapipe.ps1`: pure-PowerShell fetcher/verifier for pinned `libmediapipe.dll` (`1.3.0`, SHA-256 checked) stored untracked at `third_party/mediapipe/libmediapipe.dll` alongside tracked `LICENSE`/`NOTICE`.
- `build_core.ps1`, `build_native_portable.ps1`: pure-PowerShell build and packaging scripts producing `dist-native/Mirra_Native_Portable` (`133.2 MB`) and `Mirra_Native_Portable-1.0.0-windows-x64.zip` (`71.66 MB`).
- `native/tests/`: Rust integration tests (`protocol.rs` incl. `--check-ui` for all 4 modes; `reconnect.rs` webcam test `#[ignore]`).

See [architecture.md](architecture.md) and [v1.0.0-resources.md](benchmarks/v1.0.0-resources.md). Contributor instructions are in [AGENTS.md](../AGENTS.md).

## Key commands (run from repository root)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch_mediapipe.ps1
cargo fmt --manifest-path native/Cargo.toml --check
cargo clippy --manifest-path native/Cargo.toml --release --locked --all-targets -- -D warnings
cargo test --manifest-path native/Cargo.toml --release --locked
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_native_portable.ps1 -CreateZip
.\dist-native\Mirra_Native_Portable\Mirra.exe --check-ui
```

## Notes

- All legacy Python/Qt code (`app.py`, `mirra/`, `tests/`, `tools/`, `Mirra.spec`, `build_portable.ps1`, `requirements*.txt`, `.python-version`, `build_assets/qt_hooks/`, `build_assets/make_icon.py`) and local `.venv/` / `.pytest_cache/` have been removed in `v1.0.0`. Historical benchmark docs (`docs/benchmarks/v0.3.1`–`v0.6.0`) remain for reference.
- `MIRRA_UI_RENDERER=wgpu` forces DX12 fallback in `Mirra.exe`; `MIRRA_MEDIAPIPE_DLL` overrides the `libmediapipe.dll` path for dev/packaging.
