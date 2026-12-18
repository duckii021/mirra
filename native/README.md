# Mirra Core & Desktop App v0.6.0

Ứng dụng desktop & worker xử lý thuần Rust trên Windows 10/11 x64 (`wgpu` DirectX 12 + MediaPipe C, không phụ thuộc Python hay Qt lúc chạy). Cả hai binary (`mirra-app.exe` đóng gói thành `Mirra.exe` và `mirra-core.exe`) đều nhúng icon Win32 từ [app.ico](../build_assets/app.ico) qua [build.rs](build.rs).

- `mirra-app` ([src/bin/mirra_app.rs](src/bin/mirra_app.rs), [src/ui/](src/ui/mod.rs), [src/app/](src/app/mod.rs)): giao diện desktop `eframe` / `wgpu` DX12 phong cách Studio Console (Carbon + Pine Emerald), quản lý webcam, cấu hình `calibration_reaction.json` & `fog_mirror_config.json`, cài/gỡ driver UnityCapture và tiến trình worker. Hỗ trợ `--check-ui` để smoke test UI không mở cửa sổ.
- `mirra-core` ([src/main.rs](src/main.rs), [src/lib.rs](src/lib.rs), [src/modes/](src/modes/mod.rs)): worker camera, MediaPipe C, dựng hình GPU DX12, cửa sổ Preview `winit` (gắn icon titlebar & taskbar) và xuất sang `Unity Video Capture`.

Nếu tải bản standalone `Mirra_Native_Portable-0.6.0-windows-x64.zip`, giải nén rồi chạy trực tiếp `Mirra.exe`. Nếu tải riêng gói worker `MirraCore`, chạy `.\mirra-core.exe --tracking all --vcam` trong PowerShell.

## Build và chạy

Từ thư mục gốc dùng PowerShell, Rust stable MSVC x64, Visual Studio C++
Build Tools và Windows SDK. Đóng gói cần `.venv` theo `requirements.txt`
để lấy DLL MediaPipe 1.3.0 và cần bốn model có sẵn trong dự án.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_core.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_native_portable.ps1 -CreateZip
$core = ".\dist-native\MirraCore\mirra-core.exe"
& $core --list
& $core --driver-status
& $core --inspect --app-dir .
& $core --mode reaction --camera 0 --size 1280x720
& $core --mode fog_mirror --camera 0 --size 1280x720
& $core --mode christmas_tree --camera 0 --size 1280x720
& $core --mode snowman --camera 0 --size 1280x720
& $core --camera 0 --size 1280x720 --tracking all
& $core --camera 0 --size 1280x720 --tracking hands,pose,mask --vcam
```

`build_native_portable.ps1 -CreateZip` đóng gói bộ ứng dụng thuần Rust **không cần Python/Qt** (`Mirra.exe` từ `mirra-app` + `MirraCore/` + `driver/` + `assets/reaction/`) tại `dist-native/Mirra_Native_Portable` (**132.8 MB** giải nén, **71.50 MB** ZIP). Bản nguồn Qt Quick + Python dự phòng (`app.py`, `mirra/`) vẫn được giữ trong repo để đối chiếu; khi cần build kèm Qt, chạy `powershell -NoProfile -ExecutionPolicy Bypass -File .\build_portable.ps1 -WithCore`.

## Reaction

Nhấn `C` để hiệu chỉnh trong 7 giây. Giữ mặt tự nhiên. Có thể chạy
`--mode reaction --calibrate` để hiệu chỉnh rồi thoát. Qt và Rust dùng chung
`calibration_reaction.json`. Các phím `1234567890-=[]` lần lượt thử 14 biểu
cảm trong hai giây. Ảnh PNG, JPEG và GIF nằm ở `assets/reaction/`.

## Fog Mirror

Xòe một tay để tạo sương, xòe hai tay rồi di chuyển để lau. Giữ ngón trỏ
0,1 giây để viết. Trong Preview, có thể kéo chuột trái để viết/vẽ trực tiếp
lên vùng đã có sương và kéo chuột phải để lau rộng (độc lập với công tắc cử
chỉ tay, giữ nguyên con trỏ Windows mặc định). Phím cách tạo sương, `Z` hoàn
tác nét viết, `C` xóa sạch, `F` phủ lại và `S` mở hộp thoại lưu PNG khi chạy qua
Qt. Con trỏ tay và khung xương tay chỉ hiển thị trong Preview. Thay đổi thiết
lập ngay trong Qt khi đang chạy. Qt lưu vào `fog_mirror_config.json` sau khi
Core xác nhận.

Khi chạy riêng, Core tìm ảnh và cấu hình cạnh file EXE. Dùng
`--app-dir "D:\Code\App\Mirra"` để chỉ định thư mục khác. Chọn đúng
độ phân giải trong `--list`. Nếu không có kích thước đã chọn, Core báo lỗi.

## Christmas Tree

`--mode christmas_tree` tự bật nhận diện hai tay, tư thế và mặt nạ người.
Chụm năm đầu ngón để gắp, xòe tay để thả. Kéo ngang ở vùng trống để xoay.
Có thể dùng chuột hoặc các phím mũi tên và Space, giữ Shift để di chuyển chậm.
Chụm tay tại công tắc bên phải và giữ 0,3 giây để bật hoặc tắt đèn.
Vòng tiến độ chỉ hiện trong Preview. Nhấp chuột hoặc nhấn `T` để đổi ngay.
Nhấn `L` (hoặc bấm **Khóa (L)** trong Qt) để khóa/mở khóa trạng thái hiện tại
và ẩn công tắc cùng dãy đồ hai bên trong khi đèn vẫn nhấp nháy.
Phím D và nút HUD
của Qt hiện số đo trên tiêu đề Preview. Vòng tay và chỉ báo thả không xuất
ra Unity. Dùng `--vcam` với Unity Video Capture.

GPU vẽ cành, dây và đèn bằng wgpu. Rust nhúng `src/modes/tree/atlas.png` lúc build.
Kim tuyến ở cả hai mode phản sáng theo thời gian. Các mẫu trang trí khác
dùng phản chiếu cố định. Để giữ độ nét, công cụ dựng từng nhóm tối đa
1024 × 1024 px. Chỉ khi cần tạo lại bộ hình
từ tài nguyên web mới cần chạy `python tools/build_tree_atlas.py` tại gốc
dự án bằng môi trường riêng có Playwright và Edge. Kiểm tra lại tên các
module JS trong công cụ nếu thay bản web.

## Snowman

`--mode snowman` tự bật nhận diện mặt, vai và hai tay. Lùi lại để khung hình
chứa cả đầu và vai. Chụm năm ngón để gắp, đưa món đồ tới điểm gắn và xòe
tay để thả. Gắn cành trước khi thêm găng tay. Có thể dùng chuột hoặc phím
mũi tên và Space. Bấm mặt trời hoặc nhấn `T` để làm tan và tạo lại người tuyết.
Nhấn `L` (hoặc bấm **Khóa (L)** trong Qt) để khóa/mở khóa trạng thái và ẩn
mặt trời cùng dãy phụ kiện hai bên.

Hai mode dùng chung bộ vẽ, điều khiển và nhận diện tay ở `src/modes/`.
Mũ và chụp tai khi đội dùng ô ảnh 512 px. Khăn quàng có hai lớp nằm trước
và sau thân tuyết. Khi thay mô hình, kiểm tra đường viền khăn trong
`scarf_mesh()` và bố cục ảnh trong `render.wgsl`.
Để tạo lại hình và tọa độ đầu cành từ tài nguyên
web, chạy `python tools/build_snowman_atlas.py` trong môi trường có Playwright
và Edge. Thêm `--mode snowman` khi chạy `tools/benchmark_core.py` để đo mode này.

## Tham số chung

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
- `--worker` đọc `hud`, `lock`, `shortcut`, `recalibrate`, `test:<pose>`, JSON lệnh,
  `reopen_camera` và `stop` từ stdin, dừng khi pipe đóng. Stdout phát JSON
  `@@EVENT:` gồm `opening_camera`, `running_preview` hoặc `running_vcam`,
  `lock_changed`, `shortcut_state`, `telemetry`, `error` và `stopped`. MediaPipe ghi log riêng vào stderr.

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
& $py tools/benchmark_core.py --mode christmas_tree --image .pytest_cache/bench-fixtures/christmas_tree.jpg --output .pytest_cache/run1/tree.json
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
