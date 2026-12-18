# Giao diện Qt Quick

> Ghi chú v0.6.0: Gói phát hành chính [Mirra_Native_Portable](../native/README.md) hiện dùng giao diện desktop thuần Rust (`eframe`/`wgpu`). Tài liệu này được giữ cho shell Qt Quick dự phòng (`app.py` / `mirra/ui/qt/`).

Từ **v0.1.2**, Qt Quick là giao diện duy nhất của bản Python. Bản phát hành
**v0.1.1** trước đó dùng Tk và được giữ nguyên. Engine xử lý camera dùng
Python như trước; preview/hiệu chỉnh vẫn mở cửa sổ OpenCV riêng. Chưa chuyển Rust.

## Chạy và build

```powershell
.\.venv\Scripts\python.exe -m pip install -r requirements-dev.txt
.\.venv\Scripts\python.exe app.py
powershell -NoProfile -ExecutionPolicy Bypass -File build_portable.ps1 -CreateZip
```

Bản build chính ở `dist/Mirra_Portable/Mirra.exe`, ZIP tại `dist/Mirra_Portable.zip`.
Gói hiện tại chỉ chứa UI Qt. `Mirra.spec` và hook `build_assets/qt_hooks/`
thu thập QML cần dùng, loại Tk, WebEngine và Qt Widgets. Các launcher/build script
Qt thử nghiệm cũ đã được gỡ; dùng duy nhất `app.py` và `build_portable.ps1`.

## Phạm vi

- Sidebar theo mode registry, version động, Dashboard và hướng dẫn nằm trong Reaction.
- Danh sách 14 biểu cảm, ảnh xem trước, tìm kiếm/lọc, nút thử khi worker đang chạy.
- Preview, hiệu chỉnh, camera ảo, HUD, hiệu chỉnh lại và Dừng gọi worker Python hiện có.
- QProcess đọc stdout/stderr và giao thức `@@EVENT:` bất đồng bộ; không mở camera khi khởi động UI.
- Chọn camera/độ phân giải/mirror, tìm webcam ở luồng nền, làm mới ảnh, Logs,
  mở assets và cài/gỡ driver.
- Hiện lỗi worker trong dialog; Dừng có timeout và đóng worker nếu không phản hồi.

Preview/hiệu chỉnh vẫn mở cửa sổ OpenCV riêng. Kiểm thử tự động xác minh lệnh,
sự kiện và đường lỗi camera, chưa thay cho kiểm tra webcam/camera ảo với ứng dụng
họp thật. Bản portable mới lưu calibration cạnh exe của chính nó.

## Tổ chức

`mirra/ui/qt/bridge.py` chứa state và adapter worker; `mirra/ui/qt/qml/` chứa UI.
Nội dung riêng của mode nằm trong `mirra/modes/<id>/qt.py`, cung cấp qua callback
`ModeSpec.load_qt_content`. Mode không có callback vẫn có các thao tác camera mặc định.
Frontend không import view/engine của Reaction lúc dựng UI.

## Kiểm tra độ phản hồi

```powershell
.\.venv\Scripts\python.exe -m pytest -q tests/ui/qt
.\.venv\Scripts\python.exe tools/benchmark_qt.py --output .pytest_cache/qt-250.json
.\.venv\Scripts\python.exe tools/benchmark_qt.py --factor 0.5 --output .pytest_cache/qt-125.json
```

`--factor` nhân với Scale Windows, không sửa thiết lập hệ thống. Công cụ ghi
renderer thực tế, DPI và thời gian đến hai frameSwapped sau thao tác. Cách đo
này gồm presentation; không so trực tiếp với số đo Tk/cProfile chờ layout yên.
Tập trung đối chiếu cảm nhận trên `.exe`: cuộn Dashboard, đổi tab, phóng to/thu
lại, chữ ở vùng mới lộ ra và các mức Scale đang dùng.

Số liệu lịch sử từ bản thử trước khi chuyển Qt làm mặc định, ngày 2026-12-11,
màn 3840×2400: renderer **Direct3D11**, cửa sổ
1160×790 đơn vị giao diện. Trung vị của ba chu kỳ resize và 24 sự kiện chuột:

| Chờ hai frame trình bày (ms) | Scale 250% | Scale 125% |
|---|---:|---:|
| Phóng to | 14.40 | 13.39 |
| Thu lại | 85.65 | 66.92 |
| Cuộn | 33.61 | 32.27 |

Sự kiện chuột có timestamp tăng dần; chờ chuyển động trước ổn định rồi mới gửi
mẫu tiếp theo. [Mẫu đo đầy đủ](benchmarks/qt-preview.json). Các số này không phải
thời gian CPU, FPS hoặc phép so sánh trực tiếp với benchmark Tk.

## Kiểm tra trước khi gỡ Tk (lịch sử)

Sau khi gỡ Tk: 29 test còn lại pass khi CustomTkinter đã được gỡ khỏi môi trường.
Portable Qt đã qua mở/resize/đóng, lỗi camera 9999 và kiểm tra CRC của ZIP.
Thư mục portable hiện tại và ZIP không còn CustomTkinter/Tkinter hay DLL Tk;
checksum calibration cá nhân và gói release v0.1.1 giữ nguyên.

Ngày 2026-12-11: **42 test pass**, `pip check` không báo xung đột. Build chính
đã kiểm tra trên Windows: mở Qt mặc định và `--ui tk`, hai chu kỳ phóng to/thu lại,
đóng bình thường, cùng luồng sự kiện lỗi camera 9999. ZIP qua kiểm tra CRC, có QML,
Qt/Tk, model và driver; không chứa CHANGELOG.md, VERSION.txt hoặc calibration cá nhân.
Checksum calibration đang dùng và gói phát hành v0.1.1 cũ không thay đổi.

Kiểm tra phần cứng riêng: shell QML/bridge chạy từ source, điều khiển worker của
`dist/Mirra_Portable/Mirra.exe` qua QProcess. Camera 0 ở 1280×720 đã vào Preview
và Camera Ảo (UnityCapture), nhận Dừng qua stdin và thoát mã 0, không cần terminate.
Renderer UI là Direct3D11. Không ghi hình, không hiệu chỉnh lại và chưa thử nhận
video trong Zoom/Meet. Đây là kiểm tra chức năng; RAM/CPU và độ trễ của bản tích
hợp chưa đo lại, không dùng số đo lịch sử để suy ra hiệu năng mới.
