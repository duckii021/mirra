# Fog Mirror

Fog Mirror là mode mới từ v0.2.0. Chọn **Fog Mirror**
ở sidebar rồi chạy Preview hoặc Camera Ảo. Renderer dùng Qt QRhi / D3D11; không
nhúng trang web, không cần Rust. Preview mở cửa sổ riêng như Reaction.

## Điều khiển

- Mỗi lần chạy bắt đầu **không có sương**, camera hiển thị như bình thường.
- **Mở một bàn tay** hướng về camera khoảng 300 ms để phủ sương toàn
  khung hình. Tiếp tục giữ để tăng độ dày. Khép tay để dừng.
- **Mở cả hai bàn tay** khoảng 100 ms rồi di chuyển để lau. Khi một tay
  biến mất, app chờ ít nhất 300 ms trước khi cho tạo sương trở lại.
- **Duỗi riêng ngón trỏ** trong 0,1 giây để bắt đầu viết.
  Gập các ngón giữa, áp út và út. Ngón cái có thể thả lỏng. Trong lúc viết,
  bàn tay còn lại không tạo sương.
- **Nắm tay** để nghỉ hoặc nhấc bút. App dùng thêm khớp 3D để nhận ngón trỏ
  hướng về ống kính. Khi mất dấu, bút tạm dừng và chỉ nối lại nếu cùng tay
  xuất hiện gần đầu nét trong 100 ms. Gập ngón trỏ để kết thúc nét ngay.
- Preview hiển thị vòng tiến trình khi chờ, vòng trắng khi tạo sương, vòng
  vàng khi lau và chấm xanh khi viết. Con trỏ chỉ xuất hiện trong Preview.
- Các cử chỉ trên áp dụng từ v0.2.1. Với v0.2.0 trên GitHub,
  mở một tay để tạo sương, nắm tay để lau và chụm cái–trỏ để viết.
- Nút giữ tạo sương, Xoá sạch, Phủ lại sương và Lưu PNG nằm trong Dashboard.
  Thao tác thủ công không cần điều kiện miệng/micro.

Nhấn **Z** trong Preview hoặc bảng điều khiển, hay bấm **Hoàn tác nét (Z)**
để khôi phục vùng sương trước nét viết gần nhất. Mỗi lần bấm lùi một nét,
tối đa 8 nét tuỳ độ phân giải. Các thao tác lau và tạo thêm sương vẫn được giữ.
Nếu đang chỉ tay khi hoàn tác, hãy gập rồi duỗi ngón trỏ để bắt đầu nét mới.
Xoá sạch, Phủ lại hoặc dừng camera sẽ đặt lại lịch sử.

Trong Preview: Space tạo sương, C xoá sạch, F phủ lại, S mở yêu cầu lưu qua app,
D bật/tắt khung xương tay và thông số, Q/Esc hoặc đóng Preview để dừng.
Khung xương chỉ hiện trong Preview. Không có phím tắt toàn hệ thống.
Lệnh giữ từ app có thời hạn ngắn và được gia hạn khi giữ nút, tránh bị kẹt nếu mất focus.
CLI trực tiếp không có dialog của app; dùng giao diện Mirra để chọn nơi Lưu PNG.

## Chỉnh realtime và lưu

Chỉnh độ dày/mờ/trắng sương, cỡ nét, phạm vi/lực lau, độ nhạy/làm mượt tay,
thời gian xác nhận tạo sương, lau và thời gian chờ tạo sương sau khi hạ một tay.
Có thể bật/tắt riêng từng cử chỉ và con trỏ ngay khi Preview/vcam đang chạy.
Các slider không khởi động lại camera. Không có bước chọn micro hoặc đo nền nhiễu.

Bấm **Khôi phục mặc định** cạnh tiêu đề Điều chỉnh trực tiếp để trả toàn bộ thông
số Fog Mirror về mặc định. Nút dùng được cả khi camera đang dừng hoặc đang chạy;
thông số được lưu cho lần mở sau. Nét vẽ và lớp sương hiện tại không bị xoá.

Thông số hợp lệ được worker xác nhận rồi lưu vào `fog_mirror_config.json`
cạnh launcher/exe sau một khoảng ngắn; app cũng flush khi dừng/đóng. Không lưu
nét vẽ, lớp sương, raw audio hay camera frames. File schema lạ được giữ nguyên,
chỉ nút Đặt lại thông số mới cho phép thay bằng mặc định. Lỗi ghi file hiện trong
Dashboard; có thể tiếp tục chỉnh trong phiên. Calibration Reaction độc lập.

Độ dày thay đổi độ hiện của mặt nạ hiện tại: kéo về 0 cho hình rõ nhưng không
xoá nét/lớp sương; kéo lên lại phục hồi trạng thái đó. Xoá sạch mới làm rỗng mặt nạ.

## Camera, độ phân giải và PNG

- Chọn camera/độ phân giải/mirror trước khi chạy. Dò độ phân giải xác minh các
  mức phổ biến bằng frame thực; có thể nhập mức khác. Không khẳng định danh sách
  dò là toàn bộ khả năng thiết bị.
- Nếu camera trả kích thước khác yêu cầu, app hỏi trước khi dùng kích thước đó.
  Renderer/Preview/PNG/vcam dùng cùng đầu ra được chấp nhận, không tự upscale.
- PNG được lưu từ frame hiệu ứng hoàn chỉnh khi bấm nút Lưu PNG và chọn nơi lưu,
  không chụp cửa sổ và không kèm con trỏ/debug/controls. Huỷ dialog không tạo file.
- Kích thước Preview và Windows Scale không làm tăng kích thước xử lý. Camera
  độ phân giải cao có thể chậm hơn; 720p/30 là mốc tham chiếu, không giới hạn lựa chọn.
- Camera Ảo chỉ phát hình. Trong Discord/Zoom chọn Unity Video Capture hoặc OBS
  Virtual Camera; micro cuộc gọi chọn riêng trong ứng dụng đó.

## Phát triển và kiểm tra

```powershell
.\.venv\Scripts\python.exe -m pip install -r requirements-dev.txt
.\.venv\Scripts\python.exe tools/build_fog_shaders.py
.\.venv\Scripts\python.exe app.py --mode fog_mirror
.\.venv\Scripts\python.exe app.py --mode fog_mirror --camera 0 --no-vcam
.\.venv\Scripts\python.exe -m pytest -v tests
.\.venv\Scripts\python.exe tools/benchmark_fog.py --scenario preview --size 1280x720 --output .pytest_cache/fog-preview.json
```

Shader nguồn và QSB ở `mirra/modes/fog_mirror/shaders/`. Qt Shader Baker là công
cụ build, được cung cấp bởi bộ dev; runtime dùng QSB đã biên dịch. QRhi calls ở
thread sở hữu renderer; capture/inference/PNG dùng bộ đệm hữu hạn riêng.
Mặt nạ mật độ cập nhật ở độ phân giải giới hạn trên CPU, còn blur và ghép camera
chạy GPU. Chỉ đọc về một frame hiệu ứng để dùng chung cho PNG/Preview/vcam.

`tools/benchmark_fog.py --exe dist/Mirra_Portable/Mirra.exe ...` đo worker đóng
gói; không tự ghi media hoặc lưu config. CPU/RAM lấy theo PID worker thật (không
phải process redirector của venv), chưa gồm tiến trình Dashboard hay GPU VRAM.
ACK latency là thời gian gửi lệnh đến phản hồi worker, không phải độ trễ Discord.
Các phép đo sơ bộ renderer-only ở [fog-gpu-feasibility.md](fog-gpu-feasibility.md)
không thay thế kiểm tra camera/inference/consumer thực.

## Kiểm tra bản v0.2.0 đã phát hành

Ngày 2026-12-11: 77 test tự động đạt. Hai ảnh tư thế tay do
người dùng cung cấp được kiểm tra với detector thật; dấu OK và nắm đấm đều được
nhận đúng. Test hồi quy kiểm tra camera bắt đầu trong suốt, lòng bàn tay mở,
ngừng khi mất tay và ưu tiên viết/lau. Bản portable đã được
kiểm tra bytecode có các sửa cuối, tài nguyên QML/QSB, CRC của ZIP, mở/resize/đóng
cả hai mode và checksum calibration Reaction không đổi.

Đã thử QML/controller điều khiển worker `.exe` thật: Preview, thay cấu hình khi
chạy, xác nhận/lưu thông số, mở rồi huỷ hộp thoại PNG và Dừng thoát mã 0. PNG
đúng màu/kích thước được kiểm tra bằng ảnh tổng hợp; không lưu camera/audio.

Lượt đo ngắn trước thay đổi điều khiển bằng lòng bàn tay, webcam 0 / 1280×720,
UnityCapture producer: khoảng 30.0 FPS, ACK lệnh p95 khoảng 34 ms, worker RSS
trung bình khoảng 361 MiB. Telemetry xác nhận micro không được mở.
Mẫu đo 5 giây sau warmup 2 giây, scene trực tiếp có thể thay đổi; chưa gồm RAM/CPU
Dashboard hoặc bộ nhớ GPU. Không suy thành kết quả mọi độ phân giải hay độ trễ
cuộc gọi. Chưa thử nhận video trong Discord/Zoom hoặc cắm/rút thiết bị vật lý.
