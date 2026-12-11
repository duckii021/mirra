# Changelog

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
