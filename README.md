# Mirra

[Lộ trình Rust & v1.0.0](TODO.md) · [Changelog](CHANGELOG.md) · [Benchmark v1.0.0](docs/benchmarks/v1.0.0-resources.md) · [Trang Releases](https://github.com/duckii021/mirra/releases)

**Mirra `v1.0.0`** là ứng dụng desktop **100% thuần Rust** trên Windows 10/11 x64 (`Mirra.exe` dùng `eframe` `Glow`/OpenGL kèm fallback `wgpu` DX12, và `MirraCore/mirra-core.exe` xử lý webcam bằng Windows Media Foundation, MediaPipe C, shader `wgpu` DX12 và xuất Camera Ảo UnityCapture) — **không còn Python hay Qt trong mã nguồn lẫn gói phát hành**.

- Giao diện **Studio Console** nền tối Carbon + Pine Emerald thống nhất cho 4 chế độ (`Reaction`, `Fog Mirror`, `Christmas Tree`, `Snowman`), tab `Biểu cảm (14)` nạp thumbnail theo nhu cầu, tab `Hướng dẫn` và ngăn **Nhật ký (Logs)**.
- Dung lượng portable **`133.2 MB`** giải nén (**`71.66 MB`** ZIP); `Mirra.exe` đứng rảnh chỉ **`60.18 MiB` Private / `164.65 MiB` RSS** (`0.019%` CPU, phẳng ở `78.73 MiB` Private khi thu nhỏ).
- **30 FPS mục tiêu trên cả 4 mode `720p`** trên `Intel(R) UHD Graphics` (`Reaction` `30.00`, `Fog Mirror` `29.93`, `Christmas Tree` `29.80`, `Snowman` `29.80 FPS`). Xem chi tiết tại [docs/benchmarks/v1.0.0-resources.md](docs/benchmarks/v1.0.0-resources.md).

> Khởi nguồn & thuật toán chế độ **Reaction** được phát triển dựa trên dự án mã nguồn mở [`gazijarin/itsgiving`](https://github.com/gazijarin/itsgiving) (MIT License). **Christmas Tree** và **Snowman** lấy cảm hứng hiệu ứng từ [Unknown Reality Archive](https://unknownrealityarchive.com/).

---

## Cấu trúc dự án

```text
native/
  Cargo.toml, Cargo.lock       Workspace thuần Rust (v1.0.0)
  build.rs                     Nhúng icon Win32 (build_assets/app.ico)
  src/
    bin/mirra_app.rs           Entry point Mirra.exe (Studio Console GUI)
    main.rs, lib.rs            Entry point mirra-core.exe (worker + CLI)
    camera.rs, pipeline.rs     Windows Media Foundation & hàng đợi frame mới nhất
    tracking.rs                MediaPipe C ABI (hands, face, pose, mask)
    gpu.rs, unity.rs           wgpu DX12 renderer & Unity Video Capture
    app/                       Config, registry 4 mode + 14 biểu cảm, driver, worker IPC
    ui/                        Giao diện eframe (Glow + DX12 fallback), theme, Fog/Poses/Guides
    modes/                     reaction/, fog/, tree/, snowman/ và overlay renderer
  tests/protocol.rs            Integration tests CLI & --check-ui cả 4 mode
scripts/fetch_mediapipe.ps1    Tải & xác minh SHA-256 libmediapipe.dll (1.3.0, thuần PowerShell)
third_party/mediapipe/         LICENSE/NOTICE của MediaPipe (DLL tải tự động, không commit)
assets/reaction/               Ảnh/GIF 14 biểu cảm (có thể thay thế trực tiếp)
models/                        Model MediaPipe (.task, .tflite)
driver/                        DLL UnityCapture và script cài / gỡ
build_assets/                  logo.png & app.ico
build_core.ps1                 Build riêng MirraCore
build_native_portable.ps1      Build & nén gói Mirra_Native_Portable
docs/                          Kiến trúc, hướng dẫn chế độ và lịch sử benchmark
```

---

## Sử dụng nhanh (bản Portable)

1. Tải và giải nén **`Mirra_Native_Portable-1.0.0-windows-x64.zip`**.
2. Chạy **`Mirra.exe`**.
3. Để phát Camera Ảo sang Zoom / Google Meet / Microsoft Teams / Discord / OBS: bấm nút **Cài** driver ở góc dưới bên trái (hoặc chạy `driver\install_driver.bat` bằng quyền Administrator), bật **Bật Camera Ảo** rồi chọn **`Unity Video Capture`** trong ứng dụng họp. Trước khi di chuyển hoặc xóa thư mục portable, hãy bấm **Gỡ**.

### Phím tắt chính

| Phím | Nơi dùng | Tác dụng |
|---|---|---|
| `d` | GUI / Preview | Bật / tắt HUD chẩn đoán & FPS trên tiêu đề Preview |
| `L` | GUI / Preview | Khóa / mở khóa trạng thái Christmas Tree & Snowman |
| `T` | GUI / Preview | Bật / tắt đèn (Christmas Tree) hoặc làm tan (Snowman) |
| `Z` | GUI / Preview | Hoàn tác nét vẽ gần nhất trong Fog Mirror |
| `C` | Preview | Hiệu chỉnh khuôn mặt 7s (Reaction) / xóa sương (Fog Mirror) |
| `F` / `Space` | Preview | Phủ kín / phun sương (Fog Mirror) |
| `O` | Preview | Bật / tắt màu Vivid trong phiên chạy |
| `1`–`9` `0` `-` `=` `[` `]` | Preview (Reaction) | Ép hiển thị thử từng meme trong 2 giây |
| `Esc` / `q` | Preview | Đóng cửa sổ Preview |

Xem thêm: [Fog Mirror](docs/fog-mirror.md) · [Christmas Tree](docs/christmas-tree.md) · [Snowman](docs/snowman.md) · [Mirra Core & CLI](native/README.md).

---

## Build, Kiểm thử & Đóng gói từ mã nguồn

Yêu cầu **Windows 10/11 x64**, **Rust stable MSVC**, **Visual Studio C++ Build Tools** và **Windows SDK** (không cần Python).

```powershell
# Tải & kiểm tra SHA-256 của libmediapipe.dll (1.3.0)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch_mediapipe.ps1

# Định dạng, lint và chạy toàn bộ test Rust
cargo fmt --manifest-path native/Cargo.toml --check
cargo clippy --manifest-path native/Cargo.toml --release --locked --all-targets -- -D warnings
cargo test --manifest-path native/Cargo.toml --release --locked

# Đóng gói bản portable độc lập và tạo file ZIP + SHA-256
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_native_portable.ps1 -CreateZip
.\dist-native\Mirra_Native_Portable\Mirra.exe --check-ui
```

*(Tùy chọn: đặt biến môi trường `MIRRA_UI_RENDERER=wgpu` nếu muốn ép `Mirra.exe` dùng backend DX12 thay vì `Glow`/OpenGL mặc định; đặt `MIRRA_MEDIAPIPE_DLL` để chỉ định đường dẫn `libmediapipe.dll` khác.)*

Hướng dẫn đóng góp: [AGENTS.md](AGENTS.md). Tóm tắt kỹ thuật: [docs/context.md](docs/context.md) và [docs/architecture.md](docs/architecture.md).
