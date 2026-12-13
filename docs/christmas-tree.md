# Christmas Tree

Chế độ này dùng [hiệu ứng của Unknown Reality Archive](https://unknownrealityarchive.com/?content=ChristmasTree).
Mirra chạy Qt WebEngine trong tiến trình riêng và nạp tài nguyên từ
`assets/christmas_tree/` và `assets/shared/`. Giữ cửa sổ hiệu ứng mở khi phát để trình duyệt
tiếp tục vẽ hình.

## Xử lý khung hình

- `engine.py` đọc webcam liên tục và chỉ giữ ảnh JPEG mới nhất. Mỗi phiên có
  một khóa riêng để lấy hình qua địa chỉ nội bộ trên máy.
- `tracking.py` chạy nhận diện hai tay độc lập với tách nền và tư thế. Mô hình tay và tư thế nằm trong
  `models/`, mô hình tách nền nằm trong `assets/christmas_tree/mediapipe/models/`.
- `camera.js` nhận khớp tay, tư thế, mặt nạ và ảnh từ `/live`. `tracking.js`
  căn vùng người theo tỉ lệ cửa sổ và chế độ lật gương. `ornaments.js` lưu
  hình đồ trang trí để không phải dựng lại mô hình 3D ở mọi khung hình.
- `branches.js` vẽ sẵn các cụm lá kim cho mặt trước và sau. Khi người
  di chuyển, từng cụm xoay theo đường cành mới.
- Cả hai chế độ giới hạn xử lý và dựng hình ở 30 FPS. Kích thước dựng hình phụ thuộc
  cửa sổ, tối đa 1280 × 720 khi xem trước và 960 × 540 khi phát. Camera ảo lấy ảnh JPEG từ canvas đã vẽ và đổi
  kích thước về độ phân giải thực của webcam trước khi phát.

## Đo hiệu năng

Nhấn **D** hoặc bấm nút **D** ở góc trên bên phải để bật/tắt bảng.
Các số liệu cập nhật mỗi giây và chỉ hiện trong cửa sổ Mirra.

- **Camera** đếm ảnh webcam được chọn để xử lý. Cả hai chế độ yêu cầu 30 FPS ở
  độ phân giải đã chọn và mở lại với tốc độ mặc định nếu yêu cầu thất bại.
- **Hình mới** đếm số ảnh đầu vào khác nhau đã vẽ. **Vẽ cảnh** tính cả
  các lần vẽ lại cùng một ảnh để cập nhật hiệu ứng.
- **WebEngine** đếm callback vẽ của trình duyệt mỗi giây, không đảm bảo mọi ảnh đã lên màn hình.
- **Theo tay** đếm kết quả MediaPipe mới tới giao diện, kể cả khi không có tay.
- **Ảnh vào** là kích thước ảnh sau khi giới hạn chiều rộng. **Khung vẽ**
  là kích thước canvas trước khi đưa sang camera ảo.
- **Xuất JPEG** đếm ảnh đã nén cho camera ảo. Ứng dụng họp có thể nhận ít hơn.

## Gắp đồ bằng tay

Có thể dùng tay trái hoặc tay phải. Mỗi tay có một vòng trắng riêng.
Mỗi lần gắp một món, dùng cùng tay để kéo và thả. Đưa vòng trắng đến gần món đồ ở một trong hai bên. Khi món đồ sáng lên,
chụm cả 5 đầu ngón tay hướng thẳng vào camera. Bạn cũng có thể chụm trước rồi di chuyển đến món đồ.
Vòng xanh báo đã giữ được đồ. Kéo đến cây rồi xòe tay để thả.
Nếu vòng chuyển sang nét đứt, đưa tay trở lại khung hình ngay để tiếp tục kéo.

`hand.js` nhận các điểm khớp từ MediaPipe và xử lý thao tác gắp.
Con trỏ và vòng sáng nằm ngoài canvas phát sang camera ảo.
Chạy `node tests/modes/christmas_hand.mjs` để kiểm tra hai bên, mất dấu và thả đồ.

## Khi cập nhật mã web

Giữ các thông báo bản quyền. Cập nhật đồng bộ những tệp có mã băm trong tên.
Trong `main-CxC7iMst.js`, bỏ lời gọi khởi động bộ sưu tập. Trong
`ChristmasTree-CShp-9p6.js`, giữ phần Việt hóa và các điểm kết nối
`mirraCamera`, `mirraMirror`, `mirraOutput` và `TwoHands`, cùng bộ vẽ `branches`. Chữ Giáng Sinh trên đồ trang trí
dùng nét chữ DejaVu Sans Bold trong `ornamentRenderer-BV3cBkjN.js`.
Xem giấy phép tại `assets/christmas_tree/LICENSE_DEJAVU.txt`.

## Kiểm tra

Chạy `python app.py --mode christmas_tree --no-vcam --camera 0 --size 1280x720`.
Lùi lại để camera thấy phần thân, thử kéo thả đồ trang trí rồi bật công tắc
để kiểm tra ngôi sao và dây đèn. Bỏ `--no-vcam` để kiểm tra hình phát ra.
Nhấn Esc để đóng.
