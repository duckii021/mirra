# Changelog

## 1.0.0 - 2026-12-25

### Breaking / Cleanup
- **100% Pure-Rust Repository (Zero Python / Qt)**: Remove all legacy Python/Qt source files, packaging scripts, and tests (`app.py`, `mirra/`, `tests/`, `tools/`, `Mirra.spec`, `build_portable.ps1`, `requirements*.txt`, `.python-version`, `build_assets/qt_hooks/`, `build_assets/make_icon.py`). Historical benchmark reports (`docs/benchmarks/v0.3.1`–`v0.6.0`) and `build_assets/app.ico` / `logo.png` are preserved.
- **Standalone MediaPipe Provisioning**: Add pure-PowerShell `scripts/fetch_mediapipe.ps1` and `third_party/mediapipe/{LICENSE,NOTICE}` so `build_core.ps1`, `build_native_portable.ps1`, and Rust dev runs fetch and verify pinned `libmediapipe.dll` (`1.3.0`, SHA-256 checked) without requiring Python or `.venv`.

### Fixed
- **3.7 GB `Mirra.exe` Memory Leak When Minimized**: Switch the desktop UI primary renderer from `wgpu` to `eframe` `Glow` (OpenGL) with automatic `wgpu` DX12 fallback (`MIRRA_UI_RENDERER=wgpu`), keeping `max_texture_dimension_2d: 8192` for High-DPI displays and flushing `queue.submit(empty)` + `device.poll` inside `on_surface_error` to neutralize the `egui-wgpu 0.31.1` minimized `SurfaceError::Outdated` `pending_writes` leak (`emilk/egui#7434`).
- **Idle Polling & Telemetry Backpressure**: Replace unconditional 20 FPS (`50 ms`) worker polling with event-driven wake hooks, coalesce `telemetry` into a single slot (`merge_telemetry_slot`), stop timed repaints completely while minimized (`next_repaint_delay(true) == None`), and lazy-load/release the 14 Reaction pose thumbnails on demand.

### Improved
- **Memory Footprint**: `Mirra.exe` idle usage drops from `~409 MiB` Private / `~386 MiB` RSS (`766` handles) on `v0.6.0` to **`60.18 MiB` Private / `164.65 MiB` RSS** (`358` handles, `0.019%` avg CPU) on `v1.0.0`, staying completely flat at `78.73 MiB` Private / `135.93 MiB` RSS when minimized (`15s`).
- **Snowman GPU Performance (`render.wgsl`, `paint.rs`)**: Discard transparent circular sprite corners before mask fetches, replace `pow(..., 2.5)` with `t * t * sqrt(t)`, reduce snow particles (`352 → 220`), and tighten snowball glow halos (`3.4/3.5 → 2.6/2.7`). On `Intel(R) UHD Graphics` (`720p` Preview), Snowman improves from `28.93 → 29.80 FPS`, `p95` `43.85 → 38.71 ms`, frames `> 50 ms` `17 → 3`, and CPU `p50` `11.65% → 9.90%`.
- **Packaging & Tests**: Add `mirra_app_check_ui_succeeds_for_all_modes` integration test (`77` lib + `5` integration tests passing, `0` clippy warnings). Package `Mirra_Native_Portable-1.0.0-windows-x64.zip` (`133.2 MB` extracted / `71.66 MB` ZIP).
- **Benchmark Report**: Add [docs/benchmarks/v1.0.0-resources.md](docs/benchmarks/v1.0.0-resources.md) and `.json`.

## 0.6.0 - 2026-12-18

### Added
- **Pure-Rust Standalone Desktop App (`Mirra.exe` via `mirra-app`)**: Replace the Python/Qt runtime requirement with a native `eframe` + `wgpu` (DX12) desktop application (`native/src/app/`, `native/src/ui/`) and standalone packager (`build_native_portable.ps1` emitting `dist-native/Mirra_Native_Portable`, `132.8 MB` extracted / `71.50 MB` ZIP).
- **Unified Studio Console UI**: Matte Carbon (`#0B0C0E`) & Pine Emerald (`#24B474`) design with Soft Mint (`#7CDCB0`) accents, real Windows typography (`Segoe UI`, `Segoe UI Bold`, `Cascadia Mono`), custom painted controls (`mode_tile`, `hero_button`, `studio_slider`, `toggle_switch`, `hotkey_button`, `badge_pill`), segmented `Studio | Biểu cảm | Hướng dẫn` navigation, and a collapsible unread-error-aware Logs drawer.
- **Win32 App & Preview Window Icons**: Embed regenerated obsidian-lens `build_assets/app.ico` into both `Mirra.exe` and `mirra-core.exe` via `native/build.rs`, and attach both resized titlebar (`32×32`) and Windows taskbar (`64×64`) icons to the `winit` Preview window.
- **Infrastructure & Diagnostics Parity**: Add pure-Rust config persistence (`calibration_reaction.json`, `fog_mirror_config.json`), camera/resolution probing via `mirra-core --list`, elevated UnityCapture install/uninstall, `--inspect`, `--driver-*`, `--fog-config-*`, and native `--check-ui` smoke validation.
- **Resource Benchmark Report (`v0.6.0-resources.md`)**: Record `Mirra.exe` idle CPU/RAM (`0.06–0.09%` CPU, `~255 MiB` USS / `~386 MiB` RSS, `0.0%` GPU) and 720p Preview metrics across all four modes on `MirraCore v0.6.0`.

### Improved
- **UI Responsiveness & Layout Alignment**: Eliminate per-frame ~50 MB `libmediapipe.dll` SHA-256 hashing (`models::has_mediapipe_dll` + cached readiness), decode the 14 reaction thumbnails asynchronously on a background thread, switch to floating scrollbars for consistent Hero button widths across modes, and sync card/row heights accurately without vertical over-expansion.

### Fixed
- **Fog Mirror Undo Telemetry Blinking**: Merge incremental JSON keys into `fog_telemetry` inside `MirraUiState` instead of overwriting the whole object, preventing generic 1 Hz core telemetry (`fps`/`tracking`) from erasing `canUndo` and blinking the `Z Hoàn tác nét` button.
- **Preview & Virtual Camera Popup Icon Reliability**: Resize logo icons to 32×32 / 64×64 and re-apply `set_window_icon` and `set_taskbar_icon` after DX12 surface creation so the popup window consistently displays the Mirra icon.
- **Diagnostics Logging & Worker Crash Reporting**: Pipe `mirra-core.exe` stderr (filtering MediaPipe startup noise), install a panic hook emitting `@@EVENT:{"type":"error",...}`, record full worker lifecycle/disconnect/command events in Logs, and surface non-zero worker exit codes via the unread error badge and modal.
- **Virtual Camera Stability**: Recover cleanly in `UnityCapture` (`ready`/`send`) when consumers reconnect or provide smaller initial shared-memory buffers, and treat DX12 `SurfaceError::Other` like `Lost | Outdated` instead of terminating `mirra-core.exe`.
- Clean up `Mirra_Portable` Qt/WebEngine packaging leftovers while retaining legacy `mirra/` Python/Qt modules and tests as reference/parity checks.

## 0.5.0 - 2026-12-15

- Switch **Dùng Rust Core (thử nghiệm)** to ON by default across all four modes (`reaction`, `fog_mirror`, `christmas_tree`, `snowman`) whenever `MirraCore` (`v0.5.0`) is present, keeping automatic fallback to Python workers when missing or toggled off.
- Port all four camera modes natively to `mirra-core` (`wgpu`/DX12 + MediaPipe C), including hardware GPU rendering, mirror flipping, Vivid mode (`O`), HUD (`D`), and Unity Video Capture output (`30.0 FPS` at 720p in benchmarks and 10-minute continuous Preview soak test).
- Stabilize Rust Reaction gesture recognition for two-hand `talking_to_wall` (sustained entry threshold + hold while hands remain raised, looping GIFs reliably) and one-hand/crossed `time_out` (`jesus` cross pose surviving brief face/hand occlusion).
- Add left-mouse drawing and right-mouse wiping to Rust Fog Mirror with undo (`Z` / Qt Undo button) without accidental palm auto-fog interference while drawing.
- Add Lock (`L`) and Qt toolbar controls (`Khóa (L)` / `Mở khóa (L)`, plus `Bật đèn (T)` / `Tắt đèn (T)` for Christmas Tree and `Làm tan (T)` / `Đang tan…` for Snowman) synchronized two-way between Qt and the Preview window, hiding UI overlays/falling props while locked and preserving twinkling lights on the tree.
- Add `v0.5.0` 720p benchmarks for Reaction and Fog Mirror and a 10-minute continuous Preview soak test (`docs/benchmarks/v0.5.0-reaction.md`, `v0.5.0-fog.md`, `v0.5.0-soak.md`), plus updated Qt mode guides and `HUONG_DAN.txt`.

## 0.3.1

- Add a repeatable benchmark for preview and virtual camera across all four modes.
- Record frame rates, frame pacing, Windows GPU engine utilization, and CPU and memory for the worker process tree.
- Record a Python/Qt baseline and identify processing stages to compare during the Rust migration.

## 0.3.0 - 2026-12-13

- Add Christmas Tree and Snowman to the Qt sidebar with Vietnamese controls, offline tracking, preview and virtual camera output.
- Track both hands and keep a single drag owner. Gather all five fingertips to pick up an item, then open the hand to release.
- Share camera capture, the local WebEngine host, 3D libraries and the D diagnostics panel. Limit rendering to 30 FPS.
- Cache moving tree branches and ornament artwork. Use face and shoulder tracking for Snowman and the sun to reset the scene.
- Limit virtual camera rendering to 960 × 540 before resizing to the selected output size. Throughput depends on hardware.

## 0.2.1 - 2026-12-12

- Press Z or use the Fog Mirror dashboard to undo the latest finger stroke while retaining later wipes and fog.
- Use 3D hand joints to recognize pointing toward the camera, bridge brief tracking gaps, and show the hand skeleton in the Preview HUD.
- Hold one palm open to gradually fog the full frame. Sweep both open palms to wipe, point with the index finger to write after a 100 ms hold, and close the hand to rest.
- Add gesture switches, fog and wipe hold times, a delay before fog resumes after wiping, and optional Preview cursors.

## 0.2.0 - 2026-12-11

- Add Fog Mirror mode with D3D11 shader composition, two-hand OK-sign writing/full-fist wiping, and automatic fog from a fully open palm without face inference or microphone input.
- Start each session with a clear camera; improve hand responsiveness and accept a bent index finger in the OK sign.
- Add live acknowledged settings, separate saved configuration, manual fog/clear/refill, a palm-fog toggle and a prominent restore-defaults button and PNG capture from the app.
- Verify camera resolution choices, support custom requests and ask before accepting a different actual size. Keep Preview, virtual output and PNG dimensions consistent.
- Add bounded camera/inference/PNG workers, command session/revision guards, shader build tooling, tests and a real-worker benchmark. Reaction remains the default mode.

### Validation

- 77 automated tests pass; dependency consistency is verified with `pip check`.
- Preview, live settings/reset, PNG dialog cancellation, virtual-camera output, portable resources and ZIP integrity checked on Windows. Receiving video in Discord/Zoom was not tested.

## 0.1.2 - 2026-12-11

- Style Qt dropdowns, search and mirror toggle with consistent dark surfaces, keyboard focus, clearable search and explicit on/off colors.
- Make PySide6 + Qt Quick the sole desktop UI; remove Tk and its dependencies. The published v0.1.1 release remains unchanged.
- Move QML and its QProcess bridge to `mirra/ui/qt/`; supply mode content through the lightweight `ModeSpec.load_qt_content` callback.
- Add asynchronous webcam discovery, asset refresh, calibration prompts, worker error dialogs, and a timed Stop fallback.
- Read calibration metadata without loading OpenCV or MediaPipe into the UI at startup; preserve existing calibration files and camera processing.
- Package Qt resources in the standard portable build; remove obsolete Tk modules, tests and Qt trial launchers. Rename the current benchmark to `tools/benchmark_qt.py`.

### Validation

- 29 automated tests cover registry isolation, calibration, camera processing, worker events, Qt controls/navigation and portable publishing.
- Portable startup, resize/close, invalid-camera events, QML resources and archive integrity checked on Windows. Historical RAM/CPU and UI measurements retain their original scope in `docs/`.
- Preview and UnityCapture were checked through the Qt bridge and frozen worker during migration; receiving video in a meeting application was not tested.

## 0.1.1 - 2026-12-11

### Improved

- Show the application version from `mirra.__version__` in the sidebar.
- Move usage guidance into the Reaction dashboard and remove the separate guide navigation item.
- Increase mouse-wheel scrolling and retain position when switching Reaction tabs.
- Render the dashboard guidance in one native text viewport with embedded action cards and driver buttons. Text wraps and scrolls in place, with fewer child widgets to redraw during resize.
- Update the UI benchmark for the current navigation, effective DPI scales and asynchronous Windows resize events.
- Keep portable ZIPs focused on runtime files, the license and quick-start instructions; omit `CHANGELOG.md` and `VERSION.txt`.

### Validation

- 30 automated tests cover existing behavior plus read-only guidance, scrolling, tab position, resize and DPI changes.
- Controlled source measurements at Scale 250% reduced median wheel-event processing from 20.33 ms to 7.11 ms and maximize processing from 942.74 ms to 713.52 ms. Resize still has a measurable cost; these are not frozen-app frame-time or motion-blur measurements.
- Full conditions, Scale 125% results and samples are in [the UI performance report](https://github.com/duckii021/mirra/blob/v0.1.1/docs/ui-performance.md).

## 0.1.0 - 2026-12-11

### Added

- Windows desktop application with webcam preview and virtual-camera output through UnityCapture or OBS.
- Reaction mode with 14 expression/gesture effects, image/GIF assets, seven-second face calibration, diagnostics and manual effect testing.
- Independent mode packages, a lightweight registry, custom/default workspaces and shared camera/worker services.
- Python 3.14.10 environment, pinned dependencies, portable PyInstaller builds, contributor documentation and a repeatable UI benchmark.

### Improved

- Cache mode views, expression cards and thumbnails; unmap inactive pages and keep the Logs layout stable between Reaction tabs.
- Prepare the initial workspace before revealing the window and preserve visible startup through CustomTkinter's Windows lifecycle.
- Stage portable builds and preserve unchanged registered driver DLLs. ZIP packages use clean staging and exclude personal calibration.
- Exclude local diagnostics, environments, caches, build output and agent working notes from Git.

### Fixed

- GUI startup accessing Logs before construction.
- Delayed driver installation starting a mode while a different workspace remained selected.
- Preview HUD text appearing doubled because foreground and outline glyph widths differed.
- Windows Preview/Calibration title displaying a corrupted separator; HighGUI titles now use ASCII.

### Validation

- Automated tests cover core paths, registry isolation, calibration, expression decisions, native detector inference, GUI lifecycle/navigation, worker startup/error events and portable publishing with a locked driver DLL.
- Controlled UI benchmarks and their limits are documented in [the UI performance report](https://github.com/duckii021/mirra/blob/v0.1.0/docs/ui-performance.md).
- Live webcam, meeting-application output and end-to-end stdin command handling require separate hardware validation.

Reaction originates from [gazijarin/itsgiving](https://github.com/gazijarin/itsgiving). The original MIT attribution is retained in `LICENSE`.
