# Snowman

Mirra tích hợp [Snowman của Unknown Reality Archive](https://unknownrealityarchive.com/?content=Snowman)
vào bộ xử lý camera chung. Chạy `python app.py --mode snowman --no-vcam`
để xem trước. Bỏ `--no-vcam` và thêm `--camera 0` để phát qua camera ảo.

## Cách điều khiển

- Để camera thấy mặt và vai. Khi có hai con trỏ, chọn một tay để gắp.
- Chụm năm đầu ngón hướng vào camera gần món đồ, kéo đến điểm gắn rồi
  xòe tay. Có thể dùng chuột hoặc phím mũi tên và phím cách khi canvas có tiêu điểm.
- Kéo quả cầu tuyết để thay đổi hình dáng. Bấm mặt trời để làm tan và tạo lại người tuyết.
- Bấm D để xem thông số, Esc để đóng. Bảng D chỉ hiện trên màn hình.

## Tài nguyên và kiểm tra

Mã riêng nằm trong `assets/snowman/`. Bản gốc dùng các module
`Snowman-C_wjyd0A.js`, `items3D-Cd8bkkQ3.js` và `drawCigarette-CQoJvymS.js`.
Mirra dùng model mặt, vai và tay trong `models/` thay cho worker nhận diện của web.
Xem [kiến trúc](architecture.md) và [cách đọc FPS](christmas-tree.md).

Khi kiểm tra, thử đổi tay gắp, che mặt rồi quay lại, xoay đầu, thêm tuyết
và bật mặt trời. Xác nhận chỉ có hình hiệu ứng xuất hiện trong ứng dụng họp.
