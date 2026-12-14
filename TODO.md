# Mirra · Lộ trình chuyển dần sang Rust

**Đã chọn phương án C.** Giữ Python và Qt Quick cho giao diện, cấu hình và
quản lý mode. Chuyển xử lý khung hình và dựng hiệu ứng sang Rust với GPU
native, bắt đầu từ Christmas Tree. Mục tiêu là chạy được tất cả các mode
mà không cần Qt WebEngine. Việc bỏ hoàn toàn Python vẫn đang để ngỏ.

## Ưu tiên hiện tại · Đo hiệu năng trước khi chuyển sang Rust

- [x] Đưa Christmas Tree và Snowman vào bản v0.3.0. Dùng chung
  `mirra/core/web_camera/` và `assets/shared/`. Giữ nhận diện hai tay, chế độ
  lật gương, bảng D và giới hạn 30 FPS.
- [x] Kiểm tra hiệu ứng và camera ảo bằng nguồn mô phỏng. Xem
  [Christmas Tree](docs/christmas-tree.md) và [Snowman](docs/snowman.md).
- [ ] Thử đủ bốn mode với webcam thật trong bản portable, gồm chuyển mode,
  bật tắt, lật gương, thay độ phân giải và kiểm tra camera ảo trong ứng dụng họp.
- [ ] Đo cả hai mode WebEngine ở giai đoạn 0. Ưu tiên chi phí đọc lại canvas,
  nén JPEG và truyền hình sang camera ảo. Chưa bắt đầu triển khai Rust.

## 0. Ghi lại mốc so sánh

- [x] Chạy MediaPipe native, tách nhận diện khỏi trình duyệt và hỗ trợ chụm
  5 đầu ngón hướng vào webcam. Đây là bản Python hiện tại.
- [x] Tạo benchmark lặp lại được cho cả bốn mode và hai đầu ra.
  Xem [cách chạy và đọc số đo](docs/benchmarks/README.md).
- [ ] Mở rộng các ca Christmas Tree và Snowman để kiểm tra khi không có
  người, khi kéo đồ và khi bật đèn hoặc làm tan tuyết. Thử thêm ở 1080p
  và trên màn hình 250% scale.
- [ ] Ghi FPS hình mới, thời gian khung hình p50/p95, độ trễ từ camera tới
  đầu ra, CPU, GPU và RAM của cả cây tiến trình. Theo dõi RAM ít nhất 10 phút.
  Tách số đo webcam thật và nguồn mô phỏng.
- [x] Đo 10 phút với Christmas Tree Preview bằng nguồn mô phỏng. Báo cáo
  ghi mức RAM tăng giữa phút đầu và cuối cùng các quãng gián đoạn vẽ.
  Đo lại khi cửa sổ luôn hiển thị và kiểm tra các vòng mở/đóng để xác định nguyên nhân.

Mốc cũ trước khi tối ưu cành cây, 720p với ảnh người mô phỏng, chưa gồm cửa sổ điều khiển

| Chế độ | RAM tiến trình hiệu ứng và renderer | CPU | Đầu ra |
| --- | ---: | ---: | ---: |
| Xem trước | 1.048 MiB | 15% | ~30 FPS dựng, ~26 hình mới/s |
| Camera Ảo | 1.079 MiB | 18% | ~27 FPS gửi |

### Cách đo và lưu bằng chứng

- [x] Dùng `tools/benchmark_modes.py` và lưu mốc v0.3.1 trong
  `docs/benchmarks/`. Ghi commit nền, phần cứng, độ phân giải và tốc độ nguồn.
- [ ] Chạy từng engine riêng. Làm nóng 15 giây, đo 60 giây mỗi cảnh, lặp 3 lần.
  So sánh trung vị giữa các lượt. Dùng cùng video mẫu và cùng chuỗi cử chỉ.
  Kiểm tra thêm webcam thật để phát hiện độ trễ do driver.
- [ ] Gắn số thứ tự và thời gian đơn điệu từ lúc nhận frame. Ghi thời điểm
  xong nhận diện, dựng hình, hiển thị và gửi driver. Đếm riêng frame mới,
  frame lặp và frame bị bỏ. Đo thời gian GPU bằng bộ đếm GPU nếu có.
- [ ] Tách RAM của giao diện, worker và tiến trình con. Đo thêm khi vừa mở
  app, sau khi dừng và sau 10 vòng mở/đóng. Ghi rõ cách tính bộ nhớ dùng chung.

**Điều kiện chuyển bước** — xác định được phần gây trễ khi cây xuất hiện
và chi phí riêng của Camera Ảo. Nếu thời gian chủ yếu nằm ở dựng hình,
ưu tiên nguyên mẫu giai đoạn 4 ngay sau giai đoạn 1.

## 1. Tích hợp Rust mà vẫn chạy được bản hiện tại

- [ ] Tạo Cargo workspace trong `native/`. Bắt đầu với thư viện xử lý độc lập
  và lớp kết nối Python. Chỉ tách thêm crate khi có ranh giới rõ ràng.
- [ ] Thử PyO3 và maturin với Python 3.14 x64. Đo chi phí trao đổi buffer.
  Nếu cần tiến trình Rust riêng, thử giao tiếp điều khiển qua QProcess và
  truyền frame qua bộ nhớ dùng chung. Không gửi ảnh qua `@@EVENT:`.
- [ ] Thêm tùy chọn thử nghiệm để chạy một trong hai engine. Giữ mặc định
  hiện tại, `ModeSpec`, CLI, lệnh `stop`, sự kiện lỗi và trạng thái worker.
  Chỉ nạp thư viện native khi mở mode cần dùng.
- [ ] Thử đóng gói thư viện trong `Mirra.spec` và `build_portable.ps1`.
  Kiểm tra khi thiếu DLL, sai phiên bản hoặc khởi tạo Rust thất bại.

**Đạt khi** bản portable chạy trên máy không cài Rust, có thể quay lại engine
cũ và không tăng chi phí khởi động các mode khác.

## 2. Camera và bộ đệm

- [ ] So sánh OpenCV hiện tại với nguyên mẫu Windows Media Foundation.
  Kiểm tra đúng thiết bị, định dạng thực, tốc độ mở và độ trễ ở 720p/1080p.
- [ ] Quy định kích thước, stride, định dạng màu, hướng ảnh, timestamp và
  quyền sở hữu buffer. Tái sử dụng vùng nhớ, giới hạn hàng đợi, ưu tiên ảnh mới.
- [ ] Tách tốc độ đọc camera khỏi nhận diện và dựng hình. Thử làm chậm
  từng bước, rút webcam, đổi thiết bị, dừng giữa lúc đọc và mở lại.

**Đạt khi** không tích lũy độ trễ, ảnh không sai màu hoặc lật hai lần.
Chỉ thay backend camera nếu số đo hoặc độ ổn định tốt hơn.

## 3. Nhận diện, cử chỉ và hình học

- [ ] Giữ MediaPipe native làm chuẩn. Xác định cách Rust nhận 21 khớp tay
  2D/3D, tư thế, mặt nạ và timestamp từ `tracking.py`. Loại kết quả quá cũ.
- [ ] Chuyển logic từ `hand.js` và `tracking.js`. So sánh trên cùng dữ liệu
  khớp với `node tests/modes/christmas_hand.mjs`. Thử chụm cả 5 đầu ngón
  hướng vào webcam, chụm trước khi tới đồ, kéo từ hai mép và xòe để thả.
- [ ] Kiểm tra nắm đấm, chỉ chụm hai ngón, mất dấu ngắn và mất dấu lâu.
  Giữ mốc 620 ms khi đang kéo để đối chiếu với bản hiện tại.
- [ ] Chuyển xử lý đường viền cơ thể, vị trí dây lá, điểm treo, xoay cây
  và chuyển động khi thả. Kiểm tra khi người ra vào khung hình.

**Đạt khi** cùng chuỗi khớp cho cùng kết quả gắp, giữ, thả và hủy.
Xác nhận riêng bằng webcam thật trước khi đổi mặc định.

## 4. Nguyên mẫu renderer GPU

- [ ] Thử Rust + `wgpu` và WGSL trên Windows, bắt đầu với DirectX 12.
  Kiểm tra tạo thiết bị, mất thiết bị và phương án dự phòng khi GPU không hỗ trợ.
- [ ] Vẽ lần lượt camera, dây phía sau, mặt nạ người và dây phía trước.
  Đo lại sau từng lớp để tìm bước gây giật.
- [ ] Dùng lại texture và buffer. Thử vẽ nhiều vật cùng loại trong một lệnh,
  lưu các lớp ít thay đổi và cập nhật phản chiếu chậm hơn chuyển động.
- [ ] So sánh cửa sổ preview native riêng với tích hợp texture vào Qt Quick.
  Đo số lần sao chép, thời gian đồng bộ GPU và hành vi khi đổi DPI.

**Đạt khi** dây không xuyên qua cơ thể, khớp đúng khi lật gương hoặc đổi
tỉ lệ cửa sổ và có số đo cho cảnh có cây trước khi thêm hiệu ứng phức tạp.

## 5. Hoàn thiện Christmas Tree

- [ ] Đối chiếu dây lá, kim tuyến, từng mẫu đồ trang trí, vật liệu, bóng,
  ngôi sao, dây đèn, ánh sáng lan và chuyển cảnh sáng/tối.
- [ ] Giữ xoay cây, kéo thả bằng tay, chuột và bàn phím, công tắc đèn,
  vòng sáng báo mục tiêu và con trỏ báo đã gắp.
- [ ] Dùng cùng nguồn hình, vị trí đồ và mốc thời gian để so sánh hai bản.
  Lưu ảnh đối chiếu ban ngày, ban đêm và lúc đang kéo.

**Đạt khi** kiểm tra đủ tính năng trong [hướng dẫn Christmas Tree](docs/christmas-tree.md)
và giải quyết các khác biệt thấy rõ trước khi chuyển mặc định.

## 6. Xem trước và Camera Ảo

- [ ] Dựng một lần rồi phân phối cho cả hai đầu ra. Vẽ con trỏ và chỉ báo
  riêng ở Preview. Loại JPEG, Base64 và HTTP khỏi đường truyền frame native.
- [ ] Nếu driver cần bộ nhớ CPU, thử đọc GPU bất đồng bộ với bộ đệm luân phiên.
  Đo thời gian chờ và kiểm tra độ phân giải thực ở phía nhận.
- [ ] Thử Unity Video Capture và OBS Virtual Camera với Discord, Zoom hoặc OBS.
  Thu nhỏ, phóng to, chuyển cửa sổ và đóng Preview trong khi đang phát.

**Đạt khi** hình phía nhận đúng màu, đúng chiều, không có chỉ báo điều khiển,
không đứng hình khi thu nhỏ và giải phóng driver khi dừng.

## 7. Chuyển mặc định và đóng gói

- [ ] Chạy lại ma trận giai đoạn 0. Mục tiêu đề xuất ở 720p với nguồn 30 FPS
  là 30 FPS ổn định khi có cây, p95 từ lúc nhận frame đến đầu ra dưới 60 ms,
  CPU 5–10% và RAM 400–650 MiB trên máy đối chiếu. Ghi riêng độ trễ quan sát
  trong ứng dụng họp. Các con số này cần được kiểm chứng.
- [ ] Chạy `python -m pytest -q tests`, `cargo test --workspace` trong
  `native/` và build portable trên Windows. Thử tất cả các mode trên máy sạch.
- [ ] Chuyển mặc định sau khi so sánh tính năng, hiệu năng và độ ổn định.
  Giữ bản phát hành trước để quay lại nếu gặp lỗi.
- [ ] Khi không còn phụ thuộc, rà soát Qt WebEngine, JavaScript, tài nguyên
  web, giấy phép và cấu hình đóng gói. Xác nhận trước khi xóa. Đo lại
  dung lượng thư mục portable, mục tiêu đề xuất dưới 600 MiB.

## 8. Mở rộng theo kết quả đo

- [ ] Reaction — thử dùng chung camera, overlay, GIF và compositing.
  Kiểm tra hiệu chỉnh cũ và danh sách biểu cảm.
- [ ] Fog Mirror — đo shader và xử lý mặt nạ hiện có trước khi chuyển.
  Giữ cấu hình trực tiếp, ACK phiên, hoàn tác, lưu PNG và phím tắt.
- [ ] Snowman — đối chiếu với bản trước khi port. Đo riêng chi phí
  camera, nhận diện và hiệu ứng để chọn phần dùng chung với engine Rust.

## Sau v1.0 · Đánh giá chuyển toàn bộ ứng dụng sang Rust

**Chưa chốt triển khai.** Ngay từ giai đoạn 1, giữ lõi Rust độc lập với
Python và Qt. Đặt PyO3 trong lớp kết nối riêng để có thể thay giao diện
mà không phải viết lại engine. Giữ MediaPipe native nếu vẫn đáp ứng yêu cầu.

| Hướng | Phần giữ lại | Chi phí cần kiểm chứng |
| --- | --- | --- |
| Phương án C | Python, Qt Quick/QML và engine Rust | RAM khi rảnh, thời gian mở app, chi phí kết nối Python–Rust |
| Bỏ Python, giữ Qt | QML và engine Rust | Thay PySide6, cầu nối Qt, quản lý worker và đóng gói |
| Bỏ Python và Qt | Engine Rust, mô hình, tài nguyên và driver tương thích | Viết lại giao diện, quản lý cửa sổ, DPI và tích hợp GPU |

Ở đây “100% Rust” nói về mã ứng dụng do Mirra phát triển. Thư viện nhận
diện, driver và API hệ điều hành vẫn có thể dùng C/C++.

- [ ] Đo riêng giao diện khi rảnh và khi chạy từng mode. So thời gian mở,
  RAM, kích thước portable và độ trễ sau khi engine Rust đã ổn định.
- [ ] Nếu chi phí giao diện còn đáng kể, thử cùng một màn hình gồm sidebar,
  chọn camera, thanh chỉnh và Preview với Rust + Qt Quick, Slint hoặc iced.
  Cân nhắc egui cho công cụ kỹ thuật. Kiểm tra giấy phép phân phối từng lựa chọn.
- [ ] So sánh khả năng giữ cấu hình cũ, IPC, phím tắt, tiếng Việt, độ mượt
  khi cuộn, thu/phóng và đổi màn hình ở mức scale 125% và 250%.
- [ ] Ghi quyết định tiếp tục phương án C, chỉ bỏ Python hoặc thay cả Qt.
  Chỉ lên lịch viết lại khi có lợi ích đo được đủ bù chi phí phát triển,
  bảo trì, kiểm thử và rủi ro mất tính năng. Nếu chuyển, thử từng màn hình
  và giữ bản cũ để quay lại.

## Theo dõi tiến độ

Ghi vào mỗi PR các mục đã hoàn thành, cách tái hiện, kết quả trước/sau,
giới hạn và cách quay lại bản cũ. Các mốc phiên bản dưới đây là đề xuất,
chưa phải lịch phát hành.

| Phiên bản | Phạm vi dự kiến |
| --- | --- |
| v0.3.0 | Christmas Tree và Snowman |
| v0.3.1 | Benchmark và profiling trên bản có đủ bốn mode |
| v0.4.0 | Tích hợp Rust và camera |
| v0.4.1 | Cử chỉ, hình học và vật lý |
| v0.5.0 | Renderer GPU thử nghiệm |
| v0.6.0 | Christmas Tree native |
| v0.7.0 | Camera ảo native, gỡ Chromium khi đủ điều kiện |
| v0.8.0 | Đánh giá mở rộng sang Reaction, Fog Mirror và Snowman |
| v1.0.0 | Kiểm tra tương thích, ổn định và đóng gói |
| Sau v1.0.0 | Đánh giá có nên bỏ Python và thay Qt hay không |
