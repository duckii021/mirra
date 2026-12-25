# Kiến trúc Mirra v1.0.0 (100% Pure Rust)

Từ **`v1.0.0`**, toàn bộ mã nguồn, giao diện, pipeline camera, suy luận AI, shader GPU và đóng gói Windows của Mirra chạy **100% bằng Rust** (`native/` + script PowerShell thuần). Mã nguồn Python/Qt cũ (`app.py`, `mirra/`, `tests/`, `tools/`) đã được gỡ bỏ hoàn toàn.

## Sơ đồ thành phần

| Đường dẫn | Trách nhiệm |
|---|---|
| `native/src/bin/mirra_app.rs` | Entry point `Mirra.exe` (CLI `--mode`, `--app-dir`, `--check-ui`, khởi chạy GUI) |
| `native/src/ui/` | Studio Console `eframe` (`Glow`/OpenGL mặc định + fallback `wgpu` DX12 xả `pending_writes`), theme Carbon + Pine Emerald, `Fog` panel, `Poses` tab (nạp ảnh lười bất đồng bộ), `Guides`, `Logs` drawer |
| `native/src/app/` | `config` (`calibration_reaction.json`, `fog_mirror_config.json`), `registry` (4 mode & 14 biểu cảm), `models` (tìm model & `libmediapipe.dll`), `driver` (cài/gỡ UnityCapture), `worker` (`WorkerHandle`, `ModeSession`, wake hook, coalesced telemetry) |
| `native/src/main.rs`, `native/src/lib.rs` | Entry point `mirra-core.exe`, panic hook, vòng lặp Preview `winit` (icon 32×32 / 64×64) và giao thức stdin/`@@EVENT:` |
| `native/src/camera.rs`, `native/src/pipeline.rs` | Capture Windows Media Foundation, tái sử dụng bộ đệm, giữ khung mới nhất và tự nối lại webcam |
| `native/src/tracking.rs` | MediaPipe C ABI (`libmediapipe.dll` 1.3.0, xác minh SHA-256) chạy tách luồng cho `hands`, `face`, `pose`, `mask` |
| `native/src/gpu.rs`, `native/src/unity.rs` | Dựng hình GPU `wgpu` DirectX 12, readback bất đồng bộ 1 buffer, gửi `UnityCapture` chịu lỗi reconnect/buffer nhỏ |
| `native/src/modes/` | `reaction/`, `fog/`, `tree/`, `snowman/`, `hands.rs`, `renderer.rs`, `render.wgsl` |
| `native/tests/` | Integration tests CLI (`protocol.rs`, gồm `--check-ui` cả 4 mode) và test webcam (`reconnect.rs`, `#[ignore]`) |
| `scripts/fetch_mediapipe.ps1` | Tải và kiểm tra SHA-256 `libmediapipe.dll` (1.3.0) vào `third_party/mediapipe/` bằng PowerShell thuần |

## Giao thức worker & tối ưu RAM

- `Mirra.exe` khởi chạy tối đa một tiến trình con `mirra-core.exe --worker`, giao tiếp bằng lệnh dòng trên `stdin` và sự kiện JSON tiền tố `@@EVENT:` trên `stdout` (đọc `stderr` để ghi lỗi/panic thật vào `Logs`, lọc thông báo khởi động ồn của MediaPipe).
- `telemetry` từ `mirra-core.exe` được gom vào **một slot duy nhất** (`merge_telemetry_slot`) và chỉ đánh thức UI tối đa 4 Hz khi cửa sổ đang hiển thị. Khi `Mirra.exe` bị thu nhỏ (`minimized`), mọi timed repaint bị tạm dừng (`next_repaint_delay(true) == None`), đồng thời ở nhánh fallback `wgpu`, `on_surface_error` luôn gọi `queue.submit(empty)` + `device.poll(...)` để tránh rò rỉ `pending_writes` trên `egui-wgpu 0.31.1`.
- Xem chi tiết số đo thực tế tại [docs/benchmarks/v1.0.0-resources.md](benchmarks/v1.0.0-resources.md).

## Tài nguyên ngoài binary

- `assets/reaction/`: ảnh/GIF 14 biểu cảm (thay thế trực tiếp cùng tên rồi bấm **Làm mới ảnh**).
- `models/`: `face_landmarker.task`, `hand_landmarker.task`, `pose_landmarker_lite.task`, `selfie_segmenter_landscape.tflite`.
- `driver/`: `UnityCaptureFilter64.dll` và script cài/gỡ.
- `third_party/mediapipe/`: `LICENSE` và `NOTICE` (tracked); `libmediapipe.dll` được tải tự động và giữ untracked.
- File cá nhân (`calibration_reaction.json`, `fog_mirror_config.json`) luôn lưu cạnh `Mirra.exe` / thư mục `--app-dir` và không đưa vào Git.
