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
- [ ] Đo lại 10 phút khi Preview hiển thị liên tục.
- [x] Tự tìm lại đúng webcam khi mất luồng ảnh. Kiểm tra bằng thao tác
  đóng và mở lại webcam qua worker.
- [ ] Rút và cắm lại webcam USB thật, kiểm tra driver chậm, đổi DPI,
  thu nhỏ và khôi phục cửa sổ trong khi phát.
- [ ] Trước khi phát hành, thử ZIP trên Windows 10 x64 và máy sạch,
  kiểm tra hình nhận trong Discord và Zoom qua Unity Video Capture.
- [ ] Chỉ tạo tag và GitHub Release v0.4.0 sau khi hoàn tất kiểm tra.

## v0.5.0 · Chuyển bốn mode

- [ ] Dùng chung cách xử lý màu camera trong Rust Core trước khi ghép
  hiệu ứng. Cả bốn mode dùng màu gốc mặc định và chung trạng thái Vivid
  (phím `O`). Giữ màu khi đổi mode và kiểm tra Preview với Camera Ảo
  bằng cùng một ảnh đầu vào khi tắt hiệu ứng.
- [ ] Nối worker vào Qt qua `ModeSpec`, stdin và `@@EVENT:`. Giữ engine cũ
  để quay lại khi máy thiếu DX12, DLL hoặc model.
- [ ] Christmas Tree trước. Đồng bộ tọa độ tracking với ảnh lật, tải mask
  lên GPU, dựng cây, dây trước/sau, đèn và đồ trang trí. So cử chỉ hai tay,
  chuột, phím và độ trễ kéo thả.
- [ ] Snowman dùng lại phần chung. Đối chiếu mặt, vai, tuyết, trang trí
  và hiệu ứng tan.
- [ ] Reaction giữ hiệu chỉnh và 14 biểu cảm. Kiểm tra thời điểm kích hoạt
  khi nhận diện mặt, tay và tư thế chạy khác nhịp.
- [ ] Fog Mirror giữ cử chỉ, hoàn tác, lưu PNG và cấu hình thời gian thực.
  Đo lại so với D3D11 hiện tại.
- [ ] Chỉ chuyển mặc định từng mode khi đủ tính năng và đạt hiệu năng với
  cùng nguồn 720p/1080p, cả Preview và Camera Ảo. Kiểm tra bản portable,
  pytest, Cargo và phiên chạy dài, sau đó mới xét gỡ Qt WebEngine.

## Sau v0.5.0 · Hướng tới ứng dụng Rust

- [ ] Chuyển cấu hình, registry, quản lý model, driver và vòng đời worker.
- [ ] Xây lại giao diện sau khi core ổn định. Kiểm tra DPI, phím tắt,
  bản dịch, khả năng đọc cấu hình cũ và mức dùng tài nguyên khi rảnh.
- [ ] Đóng gói độc lập với Python/Qt, giữ các thư viện native cần thiết.
  Đánh giá backend cho nền tảng khác sau khi Windows đạt yêu cầu.

## Nhịp bàn giao

Đo và kiểm thử tại máy theo từng bước. Gộp commit, push, tag và phát hành
theo mốc khi được yêu cầu. Mỗi lượt benchmark ghi vào đường dẫn mới.
