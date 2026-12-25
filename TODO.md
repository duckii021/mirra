# Mirra · Lộ trình Rust

Ưu tiên nhịp hình ổn định 30 FPS trên Windows 10/11 x64, sau đó tối ưu
RAM và CPU. Giữ Qt Quick và cả bốn mode hiện tại trong thời gian chuyển đổi.
Giữ toàn bộ dữ liệu [v0.3.1](docs/benchmarks/v0.3.1.md) để so sánh.

## v0.4.0 · Rust Core độc lập

- [x] Workspace Cargo trong `native/`, đóng gói riêng với `build_core.ps1`.
- [x] Liệt kê webcam, chọn độ phân giải, đọc RGB32 qua Media Foundation.
  Giữ khung mới nhất, tái sử dụng buffer và đánh dấu thời gian.
- [x] Dựng hình qua wgpu/DX12, lật gương và dùng chung ảnh đầu ra cho
  Preview và Unity Video Capture. Chẩn đoán bằng phím D chỉ ở Preview.
- [x] Gọi MediaPipe C cho hai tay, mặt, tư thế và mặt nạ người.
  Bật riêng từng detector và tách nhận diện khỏi vòng vẽ.
- [x] Kiểm tra webcam và DirectShow trên Windows 11. Ghi
  [số đo Rust Core](docs/benchmarks/v0.4.0.md) và giữ bản Qt song song.
- [x] Đọc GPU bất đồng bộ với một buffer, đo riêng thời gian gửi Unity.
- [x] [Đo 10 phút với Unity](docs/benchmarks/v0.4.0-soak.md), ghi bộ nhớ
  riêng, working set và số handle theo phút.
- [x] [Đo lại 10 phút khi Preview hiển thị liên tục](docs/benchmarks/v0.5.0-soak.md) (`30.0 FPS`, `18.000` frame, `0` ngắt quãng).
- [x] Tự tìm lại đúng webcam khi mất luồng ảnh. Kiểm tra bằng thao tác
  đóng và mở lại webcam qua worker.
- [ ] Rút và cắm lại webcam USB thật, kiểm tra driver chậm, đổi DPI,
  thu nhỏ và khôi phục cửa sổ trong khi phát.
- [ ] Trước khi phát hành, thử ZIP trên Windows 10 x64 và máy sạch,
  kiểm tra hình nhận trong Discord và Zoom qua Unity Video Capture.
- [ ] Chỉ tạo tag và GitHub Release v0.4.0 sau khi hoàn tất kiểm tra.

## v0.5.0 · Chuyển bốn mode

- [ ] Giữ hướng soi gương mặc định cho cả bốn mode. Tay phải của người
  dùng xuất hiện bên phải Preview và ảnh gửi Unity. Kiểm tra tọa độ tay
  và hiệu ứng khi bật và tắt lật gương, tránh lật hai lần.
- [ ] Dùng chung cách xử lý màu camera trong Rust Core trước khi ghép
  hiệu ứng. Cả bốn mode dùng màu gốc mặc định và chung trạng thái Vivid
  (phím `O`). Giữ màu khi đổi mode và kiểm tra Preview với Camera Ảo
  bằng cùng một ảnh đầu vào khi tắt hiệu ứng.
- [x] Nối worker vào Qt qua `ModeSpec`, stdin và `@@EVENT:`. Giữ engine cũ
  để quay lại khi máy thiếu DX12, DLL hoặc model.
- [x] Christmas Tree có bản thử Rust tùy chọn. Đã nối tọa độ tay và mask
  với ảnh lật, dựng cây, dây trước/sau, đèn và đồ trang trí bằng wgpu.
  Xem [số đo Preview và Unity](docs/benchmarks/v0.5.0-tree.md).
- [ ] So sánh trực tiếp thao tác hai tay, chuột, phím, độ trễ và hình ảnh
  giữa hai engine. Kiểm tra trong phiên dài trước khi đổi mặc định.
- [x] Snowman có bản thử Rust dùng chung điều khiển và renderer với
  Christmas Tree. Đã nối mặt, vai, tuyết, đồ trang trí và hiệu ứng tan.
  Xem [kết quả kiểm tra](docs/benchmarks/v0.5.0-snowman.md).
- [ ] Kiểm tra độ bám khi quay đầu, gắp bằng cả hai tay và so sánh
  hình ảnh với Snowman bản web trước khi đổi mặc định.
- [x] Reaction có bản Rust Core ổn định với 14 biểu cảm, ảnh/GIF và hiệu chỉnh
  dùng chung dữ liệu với Qt. Đã kiểm tra đọc/ghi hiệu chỉnh bằng ảnh mẫu và
  [đo hiệu năng 720p](docs/benchmarks/v0.5.0-reaction.md).
- [x] Fog Mirror có bản Rust Core với cử chỉ tay, vẽ/lau bằng chuột trái/phải,
  hoàn tác, lưu PNG, bộ lọc wgpu, cấu hình thời gian thực qua Qt và
  [số đo 720p](docs/benchmarks/v0.5.0-fog.md).
- [ ] Thử webcam thật với 14 biểu cảm và cử chỉ Fog Mirror, bao gồm ngón
  trỏ hướng vào camera, hai tay đổi vị trí và mất dấu giữa nét.
- [x] Benchmark chung bốn mode ở 720p ([Tree](docs/benchmarks/v0.5.0-tree.md),
  [Snowman](docs/benchmarks/v0.5.0-snowman.md), [Reaction](docs/benchmarks/v0.5.0-reaction.md),
  [Fog Mirror](docs/benchmarks/v0.5.0-fog.md)), giữ toàn bộ số liệu [v0.3.1](docs/benchmarks/v0.3.1.md).
- [x] Đã bật mặc định **Dùng Rust Core** từ v0.5.0 và gỡ **Qt WebEngine** + bản web Three.js cũ khỏi gói portable (`Christmas Tree` và `Snowman` chạy thuần trên Rust Core; `Reaction` và `Fog Mirror` vẫn giữ dự phòng Python).
- [ ] Hoàn tất kiểm thử `1080p` và kiểm tra máy Windows 10 x64 sạch trước khi rút nốt engine Python dự phòng.

## v0.6.0 · Ứng dụng Desktop Thuần Rust

- [x] Chuyển cấu hình, registry, quản lý model, driver và vòng đời worker sang Rust (`native/src/app/`: `config`, `registry`, `models`, `driver`, `worker`, `ModeSession`), kèm CLI `--inspect` / `--driver-status` / `--driver-install` / `--driver-uninstall` / `--fog-config-*` và nối dò camera/độ phân giải Qt sang `mirra-core --list`.
- [x] Xây lại giao diện desktop thuần Rust (`native/src/ui/` với `eframe`/`wgpu` DX12 + `rfd`, binary `mirra-app` xuất thành `Mirra.exe`): bảng màu Carbon + Pine Emerald thống nhất, nạp font Windows `Segoe UI` / `Cascadia Mono`, nhúng icon Win32 cho cả `Mirra.exe` / `mirra-core.exe` (`native/build.rs`) và cửa sổ Preview (`winit`), hỗ trợ `calibration_reaction.json`, `fog_mirror_config.json`, phím tắt `D`/`L`/`T`/`Z`, tab `Biểu cảm (14)` bất đồng bộ và tab `Hướng dẫn`.
- [x] Đóng gói độc lập hoàn toàn không cần Python/Qt qua `build_native_portable.ps1 -CreateZip` (`Mirra_Native_Portable`: `132.8 MB` giải nén, `71.50 MB` ZIP).
- [x] Đo tài nguyên bản thuần Rust v0.6.0 ([v0.6.0-resources.md](docs/benchmarks/v0.6.0-resources.md)): `Mirra.exe` rảnh `0.06–0.09%` CPU, `~255 MiB` USS (`~386 MiB` RSS), `0%` GPU; cả 4 mode `720p` Preview trên `MirraCore v0.6.0`.
- [x] Người dùng kiểm thử thực tế bản `v0.6.0` (4 mode trên webcam thật & Camera Ảo trong ứng dụng họp) và xác nhận sửa xong các lỗi phát sinh trước khi phát hành tag `v0.6.0`.

## v1.0.0 · Full Rust Native

- [x] Vá triệt để lỗi tràn 3.7 GB RAM trên `Mirra.exe` khi thu nhỏ cửa sổ: chuyển renderer UI chính sang `eframe` `Glow` (OpenGL) kèm fallback `wgpu` DX12 xả `pending_writes` trong `on_surface_error` (`max_texture_dimension_2d: 8192` cho High-DPI), thay poll 20 FPS bằng wake hook theo sự kiện, gom `telemetry` 1 slot, ngừng repaint khi thu nhỏ và nạp thumbnail `Biểu cảm` theo nhu cầu (`60.18 MiB` Private / `164.65 MiB` RSS khi rảnh, phẳng ở `78.73 MiB` Private khi thu nhỏ).
- [x] Tách nguồn `libmediapipe.dll` (1.3.0) + `LICENSE`/`NOTICE` sang `third_party/mediapipe/` và script thuần PowerShell `scripts/fetch_mediapipe.ps1` (zero Python).
- [x] Gỡ sạch toàn bộ mã nguồn, test và môi trường Python/Qt cũ (`app.py`, `mirra/`, `tests/`, `tools/`, `Mirra.spec`, `build_portable.ps1`, `requirements*.txt`, `.python-version`, `build_assets/qt_hooks/`, `build_assets/make_icon.py`, `.venv/`, `.pytest_cache/`).
- [x] Tối ưu overdraw GPU cho `Snowman` (`render.wgsl` discard góc tròn + `t*t*sqrt(t)`, giảm tuyết `352 → 220`, thu halo) đưa `Snowman` từ `28.93 → 29.80 FPS`, khung `> 50 ms` từ `17 → 3`.
- [x] Bổ sung test `mirra_app_check_ui_succeeds_for_all_modes`, đo benchmark thuần PowerShell ([v1.0.0-resources.md](docs/benchmarks/v1.0.0-resources.md)) và đóng gói `Mirra_Native_Portable-1.0.0-windows-x64.zip` (`133.2 MB` / `71.66 MB` ZIP).
- [ ] Kiểm thử bổ sung gói ZIP `v1.0.0` trên máy Windows 10 x64 sạch, DPI đa màn hình, `1080p` và rút/cắm nóng webcam USB thật.
- [ ] Đánh giá backend cho nền tảng khác (macOS/Linux) sau khi Windows đạt mọi kiểm thử thực tế.

## Nhịp bàn giao

Đo và kiểm thử tại máy theo từng bước. Gộp commit, push, tag và phát hành
theo mốc khi được yêu cầu. Mỗi lượt benchmark ghi vào đường dẫn mới.
