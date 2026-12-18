# Kiến trúc và cách thêm mode

Mirra gồm shell dùng chung và các mode độc lập. `app.py` tại thư mục gốc chỉ gọi
`mirra.app.main()`. GUI dùng `ModeSpec` trong registry để tạo workspace và khởi
chạy worker; CLI gọi `run_cli()` của mode được chọn.

## Ranh giới module

| Thư mục | Trách nhiệm |
|---|---|
| `mirra/core` | Đường dẫn source/portable, webcam, IPC, tải model và đồng hồ |
| `mirra/platform` | Tích hợp riêng với hệ điều hành, hiện có driver Windows |
| `mirra/ui` | Shell, sidebar, thiết lập webcam, logs, theme và worker |
| `mirra/modes/<id>` | Metadata, thuật toán, hiệu chỉnh và UI dự phòng Python của mode |
| `native/` | Toàn bộ lõi xử lý và giao diện desktop thuần Rust (`wgpu`/DX12, `eframe`, MediaPipe C, UnityCapture) |
| `native/src/app/` | Cấu hình, registry 4 mode + 14 biểu cảm, kiểm tra model, driver Windows và giao thức worker |
| `native/src/ui/` | Giao diện Studio Console (`eframe`/`wgpu`), bảng màu Carbon + Pine Emerald, Fog controls, Pose thumbnails bất đồng bộ |

Từ **v0.6.0**, [ứng dụng desktop thuần Rust](../native/README.md) gồm `mirra-app.exe` (`Mirra.exe`) và `mirra-core.exe` chạy độc lập hoàn toàn không cần Python/Qt trong `dist-native/Mirra_Native_Portable` (đóng gói qua `build_native_portable.ps1`). Bản Qt Quick + Python (`app.py`, `mirra/`) vẫn bật Rust Core mặc định từ v0.5.0 và được giữ trong repo để chạy đối chiếu trong lúc hoàn tất kiểm thử phần cứng.

`core` không import mode hoặc UI. Registry chỉ import metadata nhẹ, không import
CustomTkinter, OpenCV hoặc MediaPipe. Các entry point nạp engine/view theo nhu cầu.
UI chung không được import module trong `mirra/modes/reaction`.

## Giao diện Qt mặc định

Fog Mirror bổ sung `ModeSpec.load_qt_controls` (đường dẫn QML lazy) và
`load_config_spec` (defaults, validation, load/save callbacks). `ModeControls`
và `ModeSession` ở UI chung quản lý cấu hình mong muốn/đã áp dụng, debounce,
session/revision ACK và lưu; shell không import engine của mode. Worker Fog Mirror
nhận snapshot đầu qua JSON line sau `worker_ready`, vẫn giữ lệnh chuỗi `stop`
và prefix `@@EVENT:`. Không truyền frame/audio trong event. Xem [fog-mirror.md](fog-mirror.md).

`mirra/ui/qt/app.py` tạo `QGuiApplication` và nạp `qml/Main.qml`.
`bridge.py` cung cấp state, cấu hình webcam, điều khiển driver và worker qua
`QProcess`; mọi camera action vẫn chạy trong tiến trình Python riêng. Chỉ một
worker được chạy tại một thời điểm. Dừng gửi lệnh stdin, chờ ba giây rồi terminate
và thêm một giây trước khi kill nếu worker không phản hồi.

`ModeSpec.load_qt_content` là callback lazy trả về dict với ba danh sách:

- `actions`: `actionId` (`calibrate`, `preview`, `vcam`), `tag`, `title`,
  `description`, `buttonText`, `accent`.
- `guide`: `title`, `body` cho các đoạn hướng dẫn trong Dashboard.
- `poses`: `poseId`, `title`, `category`, `key`, `howTo`, `imageUrl` cho trình duyệt.

Reaction sở hữu nội dung trong `mirra/modes/reaction/qt.py`; shell không import
trực tiếp mode. Không có callback, shell cung cấp các thao tác camera mặc định.
Registry và callback đọc metadata hiệu chỉnh không được nạp Qt, Tk, OpenCV hoặc
MediaPipe. `reaction/baseline.py` đọc/lưu JSON và tính baseline; phần hiệu chỉnh
trực tiếp vẫn nằm trong `calibration.py`. Nhấn Tìm Cam mới dò thiết bị ở luồng nền.

QML dùng `ScrollView` và `StackLayout`; hướng dẫn nằm ngay trong Dashboard của
mode, không có trang Hướng dẫn riêng trên sidebar. Thumbnails có cache; Làm mới
ảnh cập nhật URL theo thời gian sửa file. Tài liệu đo trước khi chuyển mặc định
nằm trong [qt-preview.md](qt-ui.md) và [resource-comparison.md](resource-comparison.md).

Tài nguyên nằm ngoài package: `assets/<mode_id>/`, `models/`, `driver/` và
`build_assets/`. Dùng các hàm trong `mirra.core.paths`, không ghép đường dẫn từ cwd.
Trong source, gốc tài nguyên là thư mục chứa launcher `app.py`; trong portable,
ưu tiên thư mục cạnh exe rồi mới đến `_internal`. Hiệu chỉnh cá nhân được lưu
cạnh launcher/exe, theo `calibration_file` riêng của mode.

## Thêm một mode

Ví dụ mode `focus` cần các file sau:

```text
mirra/modes/focus/
  __init__.py
  mode.py
  engine.py
  qt.py          # tùy chọn: nội dung cho shell Qt qua load_qt_content
assets/focus/    # nếu mode có tài nguyên riêng
tests/modes/focus/
```

Trong `mode.py`, giữ imports nhẹ và dùng lazy import cho entry point:

```python
from mirra.modes.base import ModeSpec


def run_cli(argv=None):
    from .engine import main
    main(argv)


MODE = ModeSpec(
    id="focus",
    name="Focus",
    tagline="Mô tả chế độ Focus",
    supports_calibration=False,
    calibration_file=None,
    assets_subdir="focus",
    run_cli=run_cli,
)
```

Import `MODE` trong `mirra/modes/registry.py` và thêm nó vào `MODE_REGISTRY`.
ID mode phải duy nhất.
Sidebar và giao diện mặc định sẽ có Preview, Camera ảo và Dừng. Với mode hỗ trợ
hiệu chỉnh, giao diện mặc định có thêm nút Hiệu chỉnh.

`app.py --mode focus` mở GUI với Focus được chọn. Để gọi entry point CLI, truyền
thêm cờ như `--camera 0` hoặc `--no-vcam`.

`engine.main(argv)` phải nhận các cờ dùng chung mà shell gửi: `--worker`,
`--camera`, `--size`, `--skip-check`, `--no-flip`, `--no-vcam` và, nếu có hỗ trợ,
`--calibrate`. Có thể tham khảo vòng lặp và cleanup của Reaction; shell vẫn giới
hạn một worker hoạt động tại một thời điểm.

## Metadata hiệu chỉnh

Mode hỗ trợ hiệu chỉnh cung cấp `load_calibration_info(app_dir)` trả về dict
gồm `calibrated`, `made`, `samples`, `path`; khai báo cả `supports_calibration=True`
và tên file riêng. Shell dùng callback của mode đang chọn, và ghi nhớ việc bỏ qua
hiệu chỉnh riêng cho từng mode trong phiên chạy.

## Worker IPC và tài nguyên

Dùng `configure_stdio_utf8()`, `emit(worker_mode, event_type, **payload)` và
`start_stdin_listener(queue)` trong `mirra.core.ipc`. Event dùng tiền tố
`@@EVENT:` kèm JSON; log thường cũng được chuyển về shell. Các event hiện có:
`loading_models`, `opening_camera`, `loading_assets`, `loading_detectors`,
`calibrating`, `calibrated`, `running_preview`, `running_vcam`, `error`, `stopped`.

`core.models.ensure_models(model_urls)` nhận dict tên file → URL do mode khai báo.
Detector và cách diễn giải landmark thuộc mode; không đặt thuật toán riêng vào core.

## Kiểm tra và đóng gói

```powershell
.\.venv\Scripts\python.exe -m pytest -v tests
powershell -NoProfile -ExecutionPolicy Bypass -File .\build_portable.ps1
```

PyInstaller thu thập `mirra.modes`, bao gồm các module được nạp qua entry point
lazy. Script build vẫn copy nguyên thư mục `assets`, `models`, `driver` cạnh exe.
PyInstaller xuất vào thư mục staging; khi cập nhật bản portable, script bỏ qua
các file có cùng SHA-256 để giữ DLL driver không đổi đang được Windows dùng.
ZIP lấy từ staging sạch, không lấy các file cá nhân còn trong bản portable cũ.
Thêm test cho engine và callback UI của mode mới, cùng kiểm tra CLI / IPC trước
khi đóng gói bản phát hành.

Test startup/error với camera không hợp lệ chỉ xác nhận đầu ra sự kiện; nó không
chứng minh worker đã nhận lệnh stdin. Khi thay đổi vòng lặp hoặc cleanup, cần kiểm
tra thêm lệnh Dừng trong một phiên camera và ghi rõ phần kiểm tra phần cứng đã làm.

## Christmas Tree và Snowman

Hai chế độ này chạy hoàn toàn trên **Mirra Rust Core** (`native_only=True`,
dùng `mirra-core.exe` với `wgpu`/DX12 và MediaPipe C), không còn dùng Qt WebEngine
hay thư mục JS cũ. Các model MediaPipe (bao gồm `selfie_segmenter_landscape.tflite`)
được gom chung trong `models/` và đóng gói vào `MirraCore/models/`.
Khóa trạng thái (`L`) và phím tắt (`T`: bật/tắt đèn hoặc làm tan) được đồng bộ hai chiều
giữa Qt Quick và cửa sổ Preview qua stdin và sự kiện `@@EVENT:`.
