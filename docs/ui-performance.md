# Đo phản hồi giao diện

## Phạm vi

Tối ưu thao tác phóng to/thu lại cửa sổ và chuyển tab khi chưa bật camera.
Không thay framework, dependencies hay xử lý video. Cửa sổ chỉ hiện sau khi dựng
xong trang ban đầu; các trang không dùng được gỡ khỏi bố cục và giữ trong cache.
Reaction dùng chiều cao Logs cố định, tái sử dụng thẻ biểu cảm và thumbnail.

## Cách đo

```powershell
.\.venv\Scripts\python.exe tools\benchmark_ui.py --cycles 3 --output .pytest_cache\ui.json
```

Công cụ khởi tạo trực tiếp `MirraApp`, xử lý các sự kiện layout/redraw của Tk sau mỗi thao tác,
và chờ thông báo từ window manager trước thao tác tiếp theo. Chạy trên cùng máy,
mức DPI và kích thước cửa sổ; đóng phiên app khác trước khi so sánh.

Phép đo không tính thời gian import trước khi khởi tạo UI. Nó cũng không đi qua
thiết lập DPI trước Tk của `run_gui()`, nên dùng để so sánh cùng điều kiện giữa hai
phiên bản, không suy ra thời gian mở `.exe` bằng nhấp đúp. Launcher thật được
kiểm tra riêng bằng smoke test.

Đợt đo ngày 2026-12-11 dùng Python 3.14.10 trên Windows, mức scaling 2.5,
cửa sổ 1160×790 đơn vị giao diện (2900×1975 pixel). Mỗi nhóm có ba mẫu.
Thời gian dưới đây tính bằng mili giây; các hàng thông thường là trung vị.

| Thao tác | Trước | Sau |
|---|---:|---:|
| Khởi tạo và vẽ UI, một mẫu | 3969 | 1905 |
| Phóng to Dashboard | 1021 | 556 |
| Thu lại Dashboard | 735 | 406 |
| Mở tab biểu cảm lần đầu, một mẫu | 671 | 243 |
| Mở lại tab biểu cảm, trung vị hai mẫu còn lại | 665 | 124 |
| Quay lại Dashboard | 274 | 44 |
| Phóng to tab biểu cảm | 1269 | 725 |
| Mở trang hướng dẫn | 534 | 221 |

Các mẫu của đợt đo này được giữ trong [ui-before.json](benchmarks/ui-before.json)
và [ui-after.json](benchmarks/ui-after.json) để vẫn tra cứu được sau khi dọn cache.
Kết quả các lần đo mới mặc định lưu cục bộ ở đường dẫn `--output` đã chọn.

## Kiểm chứng và giới hạn

Test kiểm tra trang khuất không được map khi resize, view chỉ được tạo một lần,
Logs không nhảy khi đổi tab, thẻ/ảnh được giữ lại khi lọc và nút phản ánh đúng
trạng thái worker. Kiểm tra cửa sổ nhỏ nhất xét biên dọc của các nút hành động và
ô webcam; chưa bao quát toàn bộ toolbar và cách xuống dòng trên nhiều mức DPI.
Test riêng vào `mainloop()` ngay sau khởi tạo để tránh bỏ sót lỗi cửa sổ bị ẩn mà
các bài dùng `update()` trước có thể che mất.

Không đặt ngưỡng thời gian trong pytest vì tải hệ thống, DPI và môi trường desktop
ảnh hưởng kết quả. Đây là số đo xử lý thao tác của Tk, không phải FPS, thời gian
animation của Windows hay cam kết hết mọi khựng hình. Chi phí resize vẫn còn,
đặc biệt khi phóng to trang có nhiều thẻ. Kiểm tra hiệu năng camera phải thực hiện
riêng với webcam và ứng dụng họp.
