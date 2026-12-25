# Đo hiệu năng Mirra

[Tài nguyên CPU, RAM & FPS trên bản 100% thuần Rust v1.0.0 (Glow UI + 4 mode 720p)](v1.0.0-resources.md)

[Tài nguyên CPU, RAM & GPU trên bản thuần Rust v0.6.0 (Idle + 4 mode 720p)](v0.6.0-resources.md)

[Soak test Preview liên tục 10 phút trên Rust Core v0.5.0](v0.5.0-soak.md)

[Reaction trên Rust Core v0.5.0](v0.5.0-reaction.md) · [Fog Mirror trên Rust Core v0.5.0](v0.5.0-fog.md)

[Snowman trên Rust Core v0.5.0-alpha.2](v0.5.0-snowman.md)

[Christmas Tree trên Rust Core v0.5.0-alpha.1](v0.5.0-tree.md)

[Kết quả mốc v0.3.1 ở 720p](v0.3.1.md)

[Kết quả Rust Core v0.4.0](v0.4.0.md) · [Cách đo worker Rust độc lập](../../native/README.md#đo-hiệu-năng)

[Đo 10 phút với Unity Video Capture sau khi chuyển sang đọc GPU bất đồng bộ](v0.4.0-soak.md)

> **Lưu ý từ `v1.0.0`:** Mã nguồn và công cụ Python cũ (`tools/benchmark_*.py`, `.venv/`) đã được gỡ khỏi repository. Từ `v1.0.0`, đo trực tiếp bằng `mirra-core.exe --benchmark --duration <giây> --image <ảnh>` (hoặc `--camera 0`) và ghi dữ liệu mới vào `docs/benchmarks/`. Các hướng dẫn cũ dùng Python bên dưới chỉ giữ để tham chiếu cách đọc các báo cáo lịch sử (`v0.3.1` – `v0.6.0`).

Dùng `--fixtures` với bốn ảnh `reaction.jpg`, `fog_mirror.jpg`,
`christmas_tree.jpg` và `snowman.jpg`. Chọn ảnh có mặt, tay, thân người
hoặc mặt và vai tương ứng. Công cụ dịch ảnh theo chu kỳ để tạo chuyển động
lặp lại được. Có thể cấp một ảnh cho mọi mode bằng `--image`. Để đo webcam
thật, thay tùy chọn nguồn bằng `--webcam --camera 0`. Công cụ chỉ lưu số đo
và nhật ký, không lưu ảnh webcam.

Dùng `--mode` và `--scenario` để chọn một ca. Giá trị mặc định chạy toàn bộ.
Ví dụ đo thay đổi bộ nhớ sau 10 phút:

```powershell
.\.venv\Scripts\python.exe tools/benchmark_modes.py --mode christmas_tree --scenario preview --image .pytest_cache/bench-fixtures/christmas_tree.jpg --warmup 15 --duration 600 --output .pytest_cache/benchmark-soak
```

## Đọc số đo

- `capture` là số lần worker đọc được khung. Reaction đọc và xử lý tuần tự,
  nên số đọc được có thể thấp hơn nhịp nguồn.
- `render` đếm khung vừa vẽ hoặc vừa giao cho cửa sổ Preview. Với hai
  mode WebEngine, `unique` đếm ảnh camera khác nhau và đo từ lúc trình
  duyệt bắt đầu xử lý dữ liệu nhận diện tới lúc vẽ xong.
- `send` đếm lần driver camera ảo nhận khung. `input_jpeg` đo mã hóa đầu vào
  của hai mode WebEngine. `jpeg` đo bước xuất JPEG trong trình duyệt.
- `face`, `hand`, `pose` và `segment` ghi thời gian từng lần gọi model.
  Các tác vụ chạy ở các luồng khác nhau có thể chồng thời gian.
- Reaction đo từ lần đọc camera trả về tới `imshow`. Fog Mirror đo thời gian
  từ lúc luồng capture gắn mốc cho ảnh đến lúc hoàn tất ghép hình. Các mốc
  này chưa bao gồm độ trễ của cảm biến, màn hình hoặc ứng dụng họp.
- CPU tính theo phần trăm tổng công suất CPU logic. RAM working set cộng theo
  từng tiến trình nên có thể đếm vùng chia sẻ hơn một lần. Private memory
  phản ánh lượng bộ nhớ được cam kết riêng. Bộ đếm GPU tùy chọn dùng mức tải
  cao nhất trong các engine của cây tiến trình tại mỗi lần lấy mẫu.

Giữ cùng ảnh nguồn, tỷ lệ màn hình, độ phân giải và driver qua các lượt đo.
`summary.json` ghi SHA-256 của fixture và thông tin máy. Mỗi ca có một JSON
và log riêng. Chạy lặp lại nếu cần so sánh sai số hoặc theo dõi một tối ưu nhỏ.
