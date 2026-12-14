# Mirra Core v0.4.0

Worker thử nghiệm chạy riêng trên Windows 10/11 x64, cần GPU DirectX 12.
Ứng dụng Qt vẫn khởi chạy bằng `app.py`. Bốn mode sẽ chuyển dần từ v0.5.0.

## Build và chạy

Từ thư mục gốc dùng PowerShell, Rust stable MSVC x64, Visual Studio C++
Build Tools và Windows SDK. Đóng gói cần `.venv` theo `requirements.txt`
để lấy DLL MediaPipe 1.3.0 và cần bốn model có sẵn trong dự án.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_core.ps1
$core = ".\dist-native\MirraCore\mirra-core.exe"
& $core --list
& $core --camera 0 --size 1280x720 --tracking all
& $core --camera 0 --size 1280x720 --tracking hands,pose,mask --vcam
```

- Dùng toàn bộ thư mục `dist-native\MirraCore`. Worker nạp DLL và model
  theo vị trí EXE, chạy độc lập với Python và Rust. Máy đích cần runtime
  MSVC x64 và driver Unity Video Capture nếu dùng `--vcam`.
- Mặc định chỉ Preview, 1280×720, lật gương, tắt AI. Chọn kích thước có
  trong `--list`, mỗi dòng gồm chiều rộng, chiều cao và FPS phần cứng.
  Camera đánh số theo Media Foundation, thứ tự có thể khác DirectShow.
- `--tracking` nhận `hands`, `face`, `pose`, `mask` hoặc `all`. Các tác vụ xử lý
  tối đa mỗi hai ảnh đầu vào một lần. Dữ liệu tọa độ theo ảnh trước lật.
- `--no-flip` tắt lật. `D` hiện số liệu ở thanh tiêu đề, `Esc` đóng.
  `--duration 20` dừng sau 20 giây kể từ lần dựng hình đầu tiên.
- Mặc định giữ màu gốc. Bấm phím chữ `O` trong Preview để bật hoặc tắt Vivid,
  tăng nhẹ độ bão hòa cho cả Preview và Camera Ảo. Dùng `--vivid` để
  bật từ đầu. Tùy chọn này chỉ có hiệu lực trong phiên đang chạy.
- Preview và Camera Ảo giữ tỷ lệ hiển thị theo kích thước và tỷ lệ điểm
  ảnh camera. Khung khác tỷ lệ có viền đen. Nguồn `--image` cũng giữ
  tỷ lệ, nên ảnh mẫu khác tỷ lệ sẽ có bố cục khác các số đo đầu v0.4.0.
- `--vcam` xuất thêm sang Unity Video Capture. Mở thiết bị đó trong
  ứng dụng nhận. `requested_fps` bằng 0 nếu chưa có bên nhận.
- `--worker` đọc `stop` từ stdin và dừng khi pipe đóng. Stdout phát JSON
  `@@EVENT:` gồm `opening_camera`, `running_preview` hoặc `running_vcam`,
  `telemetry`, `error` và `stopped`. MediaPipe ghi log riêng vào stderr.

## Luồng khung hình

`camera.rs` chuẩn hóa BGRA theo stride. `pipeline.rs` chia sẻ ảnh mới nhất
qua Arc, giữ thời điểm nhận ảnh và tái sử dụng bộ nhớ khi hết người đọc.
`tracking.rs` kiểm tra SHA-256 của DLL trước khi gọi API C. Mỗi detector
giữ kết quả gần nhất, gồm điểm XYZ hoặc mặt nạ độ tin cậy.

`gpu.rs` và `render.wgsl` đưa ảnh lên GPU, tạo texture RGBA dùng chung.
Preview giữ tỷ lệ ảnh. Khi có bên nhận, worker đọc texture về CPU đồng bộ,
bỏ padding và đảo thứ tự hàng cho DirectShow trong `unity.rs`. Đồng bộ GPU
có thể làm chậm Preview trên máy khác. Chưa hỗ trợ tự kết nối lại webcam.

## Kiểm thử

```powershell
cargo fmt --manifest-path native/Cargo.toml --check
cargo test --manifest-path native/Cargo.toml --release --locked
cargo clippy --manifest-path native/Cargo.toml --release --locked --all-targets -- -D warnings
```

## Đo hiệu năng

Dùng Python với `psutil==7.2.2` như bộ đo v0.3.1. Mỗi lệnh cần đường dẫn
kết quả mới. Mặc định làm nóng 5 giây và đo 20 giây với cả bốn detector.
Chỉ lưu số đo, không ghi hình hoặc lưu tọa độ.

```powershell
$py = ".\.venv\Scripts\python.exe"
& $py tools/benchmark_core.py --gpu --output .pytest_cache/run1/preview.json
& $py tools/benchmark_core.py --gpu --vcam --ffmpeg ffmpeg.exe --output .pytest_cache/run1/unity.json
```

Có thể chỉ định đường dẫn đầy đủ tới FFmpeg hoặc bỏ `--ffmpeg` và tự mở
Unity Video Capture trong ứng dụng khác. Thêm
`--image .pytest_cache/bench-fixtures/christmas_tree.jpg` để lặp lại
chuyển động mô phỏng. Dùng `--size 1920x1080 --seconds 600` để đo dài.
