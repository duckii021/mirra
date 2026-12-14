# Mirra Core v0.4.0

Worker thử nghiệm chạy riêng trên Windows 10/11 x64, cần GPU DirectX 12.
Ứng dụng Qt vẫn khởi chạy bằng `app.py`. Bốn mode sẽ chuyển dần từ v0.5.0.

Nếu đã tải ZIP, giải nén cả thư mục `MirraCore` rồi mở `mirra-core.exe`.
Trong PowerShell tại thư mục vừa giải nén, chạy
`.\mirra-core.exe --tracking all --vcam` để dùng cả bốn detector và phát
sang driver Unity Video Capture đã cài từ bản Mirra Qt. Gói này không cài
driver. Để kiểm tra mà không phát hình, bỏ `--vcam`.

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

Thêm `-CreateZip` vào lệnh build để tạo ZIP và SHA-256 trong `dist-native`.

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
Preview giữ tỷ lệ ảnh. Khi có bên nhận, worker đọc texture về CPU bất đồng bộ,
bỏ padding và đảo thứ tự hàng cho DirectShow trong `unity.rs`. Nếu lần đọc trước
chưa xong, worker bỏ qua lượt xuất tiếp theo để tránh tích lũy khung trễ.

Sau khi đã mở webcam, nếu đọc lỗi hoặc hết thời gian chờ, worker phát
`camera_disconnected`, xóa ảnh Preview và tìm lại đúng thiết bị theo
đường dẫn Media Foundation mỗi giây. Khi nhận được ảnh mới, worker phát
`camera_reconnected`. Lệnh stdin `reopen_camera` khi chạy `--worker` dùng
để kiểm tra đường phục hồi. Lệnh `stop` vẫn hoạt động khi đang chờ.
Nếu đổi cổng USB làm thay đổi đường dẫn thiết bị, hãy chạy lại `--list`.

## Kiểm thử

```powershell
cargo fmt --manifest-path native/Cargo.toml --check
cargo test --manifest-path native/Cargo.toml --release --locked
cargo clippy --manifest-path native/Cargo.toml --release --locked --all-targets -- -D warnings
```

Kiểm tra phục hồi với webcam 0 hỗ trợ 720p bằng lệnh sau. Bài này
đóng và mở lại camera qua worker, rồi thử dừng giữa lúc chờ kết nối.

```powershell
cargo test --manifest-path native/Cargo.toml --release --locked --test reconnect -- --ignored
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

Trong JSON, `minute_samples` ghi trung vị working set, bộ nhớ riêng và số
handle mỗi phút. `capture_to_submit_ms` dừng ở lúc gửi lệnh vẽ, còn
`capture_to_send_ms` bao gồm cả đọc lại và ghi sang UnityCapture.
`readback_ms` bao gồm thời gian chờ tới lượt kiểm tra GPU tiếp theo.
`unity_requests_fps` đo tín hiệu yêu cầu ảnh từ driver. Ứng dụng nhận
có thể bỏ khung sau bước này.
