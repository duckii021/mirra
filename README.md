# Mirra

[Lộ trình chuyển dần sang Rust và GPU native](TODO.md)

**Cả bốn mode đều chạy mặc định bằng Rust Core trên Windows x64** từ **v0.5.0**
khi `MirraCore` có mặt trong bản cài đặt; vẫn có thể tắt công tắc
**Dùng Rust Core (thử nghiệm)** trong Qt Quick để chuyển về engine Python cũ khi cần đối chiếu hoặc thiếu DX12.
Xem [cách build và chạy](native/README.md), số đo v0.5.0 ([Reaction](docs/benchmarks/v0.5.0-reaction.md),
[Fog Mirror](docs/benchmarks/v0.5.0-fog.md), [Christmas Tree](docs/benchmarks/v0.5.0-tree.md),
[Snowman](docs/benchmarks/v0.5.0-snowman.md), [soak Preview 10 phút](docs/benchmarks/v0.5.0-soak.md))
và [số đo Core v0.4.0](docs/benchmarks/v0.4.0.md).

[Cách đo FPS, CPU, GPU và RAM cho cả bốn mode](docs/benchmarks/README.md) · [Changelog](CHANGELOG.md) · [Mốc Python/Qt v0.3.1](docs/benchmarks/v0.3.1.md).

Bản Windows portable trước đó là **v0.3.0**; bản **v0.5.0** đang chuẩn bị gói phát hành. [Trang Releases](https://github.com/duckii021/mirra/releases).

Từ v0.1.2, Mirra dùng **PySide6 + Qt Quick** cho toàn bộ giao diện, thay thế Tk.
Xem [giao diện Qt và cách kiểm tra](docs/qt-ui.md).

**Christmas Tree** dùng hiệu ứng từ [Unknown Reality Archive](https://unknownrealityarchive.com/?content=ChristmasTree).
Chọn Xem trước hoặc Camera Ảo và đứng lùi để camera thấy phần thân. Chụm cả 5 đầu ngón hướng vào camera
để kéo đồ trang trí, xòe tay để thả. Kéo ngang ở vùng trống để xoay cây hoặc bấm công tắc để đổi ánh sáng.
Giữ cửa sổ hiệu ứng mở khi phát. Mirra chạy MediaPipe trên máy và dùng Qt WebEngine để vẽ hiệu ứng.
Đầu vào webcam và khung hình đã xử lý chỉ trao đổi qua địa chỉ loopback trên máy.

**Snowman** dùng hiệu ứng từ [Unknown Reality Archive](https://unknownrealityarchive.com/?content=Snowman).
Để camera thấy mặt và vai. Gắp mũ, khăn hoặc quả cầu tuyết bằng tay hoặc chuột.
Bấm mặt trời để làm tan người tuyết và bắt đầu lại.

Cả [Christmas Tree](docs/christmas-tree.md) và [Snowman](docs/snowman.md) hỗ trợ
hai tay, mỗi lần gắp một món. Nhấn **D** để xem FPS và **Esc** để đóng.
Cả hai giới hạn dựng cảnh ở 30 FPS. Tốc độ thực tế tùy camera và máy tính.

**Fog Mirror** hỗ trợ chỉnh trực tiếp và lưu PNG. Từ v0.2.1,
mở một bàn tay để tạo sương toàn màn hình, quét cả hai bàn tay mở để lau,
duỗi riêng ngón trỏ trong 0,1 giây để viết và nắm tay để nghỉ.
Nhấn **Z** để hoàn tác nét gần nhất hoặc **D** trong Preview để xem khung xương tay.
Xem [hướng dẫn Fog Mirror](docs/fog-mirror.md).

**Mirra** là ứng dụng desktop Windows (hỗ trợ đóng gói portable `--onedir`) biến đổi luồng hình ảnh từ webcam theo thời gian thực và phát qua **Virtual Camera** cho Zoom, Google Meet, Microsoft Teams, Discord hoặc OBS.

> Khởi nguồn & thuật toán chế độ **Reaction** được phát triển dựa trên dự án mã nguồn mở [`gazijarin/itsgiving`](https://github.com/gazijarin/itsgiving) (MIT License), tái cấu trúc theo kiến trúc đa chế độ (`mirra/modes/`) cho phép mở rộng thêm nhiều kiểu xử lý hình ảnh mới.

---

## Kiến trúc đa chế độ

```text
app.py                      Launcher chung, giữ nguyên cách chạy
mirra/
  app.py                    Điều phối GUI / CLI / worker
  core/                     Camera, đường dẫn, tải model, IPC và đồng hồ
  platform/windows.py       Phát hiện và cài driver camera ảo Windows
  ui/qt/                    Shell Qt Quick, QML và adapter QProcess
  ui/worker.py              Lệnh và giao thức worker dùng chung
  core/web_camera/          Camera, MediaPipe và WebEngine của hai mode mùa đông
  modes/
    base.py                 ModeSpec và giao tiếp giữa view với shell
    registry.py             Danh sách mode, nạp CLI / view theo nhu cầu
    reaction/
      mode.py               Metadata và các entry point của Reaction
      settings.py           Ngưỡng nhận diện và model cần dùng
      engine.py             Vòng lặp xử lý và quyết định biểu cảm
      tracking.py           Đặc trưng mặt / tay / dáng và detector
      baseline.py           Đọc/lưu baseline, không nạp thư viện camera
      calibration.py        Quy trình hiệu chỉnh trực tiếp
      assets.py             Đọc ảnh / GIF và ghép lên frame
      catalog.py            Thông tin 14 biểu cảm và phím tắt
      qt.py                 Nội dung Dashboard/biểu cảm cho Qt
assets/shared/              Điều khiển bằng tay, bảng FPS, camera và thư viện web
assets/christmas_tree/      Hiệu ứng cây thông
assets/snowman/             Hiệu ứng người tuyết
assets/reaction/            Meme & GIF cho Reaction
models/                     Model MediaPipe (.task)
driver/                     DLL UnityCapture và script cài / gỡ
tests/                      Test chia theo core, platform, mode, UI, integration
tools/benchmark_qt.py        Đo phản hồi Qt khi chưa bật camera
docs/                       Kiến trúc và hướng dẫn phát triển
```

### Thêm một chế độ mới sau này

1. Tạo thư mục riêng trong `mirra/modes/<mode_id>/` với `mode.py` khai báo `ModeSpec` và entry point CLI.
2. Đăng ký mode trong `MODE_REGISTRY` tại `mirra/modes/registry.py`.
3. Đặt tài nguyên riêng (nếu có) vào `assets/<mode_id>/`.
4. Cung cấp callback `load_qt_content` trong `ModeSpec` để thêm thẻ thao tác, hướng dẫn và biểu cảm cho Qt. Không có callback, ứng dụng dùng các thao tác camera mặc định.

Xem [kiến trúc và ví dụ thêm mode](docs/architecture.md). Mỗi mode tự quản lý logic, giao diện và hiệu chỉnh; shell chung không import code riêng của Reaction.

---

## Cài đặt môi trường phát triển

Chạy các lệnh PowerShell bên dưới từ thư mục gốc của dự án.

```powershell
py -3.14 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements-dev.txt
.\.venv\Scripts\python.exe tools/build_fog_shaders.py
```

Môi trường mục tiêu: **Windows x64, Python 3.14.10** (khai báo trong `.python-version`). `requirements.txt` chứa thư viện chạy ứng dụng; `requirements-dev.txt` bổ sung pytest và PyInstaller. Nếu chỉ chạy ứng dụng, cài `requirements.txt`.

Bộ thư viện được ghim gồm MediaPipe 1.3.0, NumPy 2.5.5, OpenCV contrib 5.1.0.95 và PySide6-Essentials 6.12.1. Chỉ cài `opencv-contrib-python` vì gói này đã chứa API `cv2`; không cài thêm `opencv-python` vào cùng môi trường.

Khi chuyển máy, hãy tạo lại `.venv` bằng các lệnh trên. Không sao chép `.venv` từ máy cũ vì môi trường lưu đường dẫn tuyệt đối đến Python đã tạo nó.

---

## Chạy ứng dụng

Hiện ứng dụng mở vào **Reaction** và có thanh bên để chọn các mode đã đăng ký.
Mirra có bốn mode gồm Reaction, Fog Mirror, Christmas Tree và Snowman. Các biểu cảm thuộc Reaction.

```powershell
# Mở giao diện Qt Quick mặc định
.\.venv\Scripts\python.exe app.py

# Hoặc chạy trực tiếp chế độ Reaction qua CLI
.\.venv\Scripts\python.exe app.py --mode reaction --calibrate   # hiệu chỉnh 7s, lưu calibration_reaction.json
.\.venv\Scripts\python.exe app.py --mode reaction --camera 0    # chạy Preview + Virtual Camera
.\.venv\Scripts\python.exe app.py --mode reaction --no-vcam     # chỉ chạy Preview
```

Truyền riêng `--mode <id>` vẫn mở GUI với mode đó được chọn. Để chạy CLI, dùng
thêm cờ như `--camera 0`, `--no-vcam` hoặc `--calibrate` như các ví dụ trên.

### Dùng bản portable

Mở `dist\Mirra_Portable\Mirra.exe`; bản này đã kèm Python và các thư viện.
Preview dùng được ngay khi webcam khả dụng. Để phát sang ứng dụng họp, cần driver
UnityCapture hoặc OBS Virtual Camera: dùng nút **Cài Driver** trong Mirra nếu cần
(Windows yêu cầu quyền Administrator), rồi bật Camera ảo và chọn thiết bị đó
trong ứng dụng họp. Nếu không mở được camera ảo, Mirra chuyển sang Preview và ghi
lý do vào Logs.

Driver UnityCapture đăng ký đường dẫn đến DLL trong thư mục portable. Hãy gỡ
driver bằng `driver\uninstall_driver.bat` trước khi di chuyển hoặc xóa thư mục đó.

### Phím tắt trên cửa sổ xem trước (Reaction)

| Phím | Tác dụng |
|---|---|
| `q` | Thoát |
| `d` | Bật / tắt HUD thông số |
| `c` | Hiệu chỉnh lại khuôn mặt (7s) |
| `1`–`9` `0` `-` `=` `[` `]` | Ép hiển thị thử từng meme trong 2 giây |

---

## Chế độ hiện có: Reaction (14 biểu cảm)

| Pose | Cách thực hiện |
|---|---|
| `time_out` | Ký hiệu chữ T trọng tài (1 tay ngang trên, 1 tay dọc dưới) |
| `heart` | Ghép 2 tay hình trái tim (ngón trỏ chạm trên, ngón cái chạm dưới) |
| `cover_nose` | Đưa cả 2 bàn tay che mũi và miệng |
| `crashing_out` | Hai tay lên vùng đầu (hoặc khuỷu tay cao) + há miệng |
| `dance` | Giơ hai tay/khuỷu tay cao quanh hoặc sau đầu, miệng ngậm |
| `nose_closed` | Chụm ngón cái & ngón trỏ bịt đầu mũi |
| `flirty` | Chạm 1 đầu ngón trỏ lên môi |
| `hand_up` | Xoè mở 1 bàn tay giơ cao sang một bên đầu |
| `tongue_out` | Há miệng thè lưỡi |
| `open_mouth` | Há to miệng (ngạc nhiên) |
| `disgusted` | Nhăn mũi, cau mày hoặc trề môi |
| `talking_to_wall` | Vung tay qua lại trong khung hình |
| `suspicious` | Quay nghiêng đầu và nheo mắt |
| `spin` | Rời hẳn khỏi khung hình |

Để thay ảnh/GIF meme, thả file `.png`, `.jpg`, `.jpeg` hoặc `.gif` cùng tên pose (ví dụ `heart.png`) vào `assets/reaction/`.

---

## Kiểm thử & Đóng gói Portable

```powershell
# Chạy unit test & smoke test GUI
.\.venv\Scripts\python.exe -m pytest -v tests

# Build thư mục portable tại dist\Mirra_Portable\ (thêm -CreateZip để xuất file .zip)
powershell -NoProfile -ExecutionPolicy Bypass -File build_portable.ps1
```

Test GUI cần phiên desktop Windows; test suy luận dùng model trong `models/`.
Test worker với chỉ số camera không hợp lệ kiểm tra sự kiện khởi động/lỗi, không
thay thế việc thử webcam, lệnh Dừng và camera ảo trong ứng dụng họp thực tế.

Build được tạo ở thư mục tạm trước khi cập nhật `dist\Mirra_Portable`. Các file
không đổi được giữ nguyên, kể cả DLL UnityCapture đang được Windows dùng.
Đóng Mirra trước khi build lại để Windows không khóa file `.exe` cần cập nhật.
`-CreateZip` nén bản build sạch ở thư mục tạm để không kèm dữ liệu hiệu chỉnh cá
nhân trong bản portable đang sử dụng.

Hướng dẫn đóng góp: [AGENTS.md](AGENTS.md). Tóm tắt dự án: [docs/context.md](docs/context.md).

Đo phản hồi Qt khi chưa bật camera:

```powershell
.\.venv\Scripts\python.exe tools\benchmark_qt.py --output .pytest_cache\qt.json
```

Công cụ chờ hai frame được trình bày sau resize/cuộn. Xem [phép đo Qt](docs/qt-ui.md).
Các [phép đo Tk](docs/ui-performance.md) và [so sánh RAM/CPU](docs/resource-comparison.md)
được giữ làm lịch sử; hai phương pháp đo độ trễ không so sánh trực tiếp.

## Nội dung repository

Repository chứa mã nguồn, test, tài liệu và tài nguyên cần cho các mode.
`.gitignore` loại môi trường ảo, build portable, cache, dữ liệu hiệu chỉnh cá nhân,
ảnh chẩn đoán cục bộ và ghi chép làm việc của agent. Các ảnh/GIF trong `assets/`,
model `.task` và DLL driver vẫn là tài nguyên của dự án.

`.editorconfig` và `.gitattributes` thống nhất UTF-8 và xuống dòng: LF cho Python,
Markdown và cấu hình; CRLF cho PowerShell/batch; tài nguyên ảnh/model/DLL là binary.
Xem các file sẽ được Git nhận bằng `git ls-files --others --exclude-standard`.
