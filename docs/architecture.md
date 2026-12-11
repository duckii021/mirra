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
| `mirra/modes/<id>` | Metadata, thuật toán, hiệu chỉnh và UI riêng của mode |

`core` không import mode hoặc UI. Registry chỉ import metadata nhẹ, không import
CustomTkinter, OpenCV hoặc MediaPipe. Các entry point nạp engine/view theo nhu cầu.
UI chung không được import module trong `mirra/modes/reaction`.

Shell tạo workspace của một mode khi được chọn lần đầu, sau đó giữ lại instance.
Sidebar chỉ liệt kê các mode. Chỉ trang đang chọn được đưa vào `grid`;
các trang khác dùng `grid_remove()` để không tham gia bố cục khi resize. Viewport
nội dung co giãn theo cửa sổ, còn Logs giữ chiều cao mode yêu cầu. Tránh đổi chiều
cao Logs giữa các tab con hoặc gọi `configure()` lại khi kích thước không đổi.

Trong Reaction, hai tab dùng chung chiều cao Logs. Browser biểu cảm được chuẩn bị
một lần khi view chưa hiện, giữ nguyên các thẻ và thumbnail khi chuyển tab/lọc;
chỉ nút Làm mới ảnh mới đọc lại tài nguyên. Cửa sổ chính hiện sau khi dựng xong
workspace ban đầu để tránh lộ quá trình tạo từng control.

Hướng dẫn nằm trực tiếp trong Bảng điều khiển của Reaction, dưới ba thẻ thao tác;
nội dung cuộn trong workspace, không có trang hướng dẫn riêng trên sidebar.
`mirra/modes/reaction/guide.py` sở hữu nội dung này và gọi dịch vụ driver qua controller.
Dashboard dùng một `tkinter.Text` chỉ đọc làm viewport cuộn, định dạng tiêu đề bằng
text tags và nhúng các thẻ/nút thao tác. Để Text tự xuống dòng và cuộn nội dung;
không bọc tài liệu dài này trong một `CTkScrollableFrame` khác. Chỉ cập nhật kích
thước hàng thẻ qua một callback `after_idle` khi chiều rộng hoặc DPI thay đổi.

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
  view.py        # tùy chọn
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

## Giao diện riêng

Kế thừa `mirra.ui.views.ModeView`, tạo widget trong `__init__(parent, controller)`
và thực hiện hai hook:

- `set_running(running: bool, action: str | None)`: cập nhật trạng thái nút.
- `set_status(text: str, color: str)`: cập nhật trạng thái phiên.

`log_height` mặc định là `160`; đặt `120` hoặc dùng property khi workspace cần
thêm chiều cao. Khi thay đổi layout, gọi `controller.sync_layout()`.

`controller` tuân theo `mirra.modes.base.ModeController`:

```python
controller.start_mode("focus", "preview")  # hoặc "vcam", "calibrate"
controller.send_worker_command("stop")    # hoặc lệnh riêng do engine hỗ trợ
controller.stop_worker()                  # dừng có timeout rồi terminate
controller.open_mode_assets("focus")
controller.install_virtual_camera_driver()
controller.uninstall_virtual_camera_driver()
controller.sync_layout()
```

Thêm factory lazy import vào `mode.py` và truyền nó vào `ModeSpec.create_view`:

```python
def create_view(parent, controller):
    from .view import FocusView
    return FocusView(parent, controller)
```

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
