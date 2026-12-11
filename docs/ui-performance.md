# Đo phản hồi giao diện

## Phạm vi

Tối ưu thao tác phóng to/thu lại cửa sổ và chuyển tab khi chưa bật camera.
Không thay framework, dependencies hay xử lý video. Cửa sổ chỉ hiện sau khi dựng
xong trang ban đầu; các trang không dùng được gỡ khỏi bố cục và giữ trong cache.
Reaction dùng chiều cao Logs cố định, tái sử dụng thẻ biểu cảm và thumbnail.

## Cách đo

```powershell
.\.venv\Scripts\python.exe tools\benchmark_ui.py --cycles 3 --output .pytest_cache\ui.json
# Mô phỏng mức DPI của UI, không thay đổi thiết lập màn hình Windows:
.\.venv\Scripts\python.exe tools\benchmark_ui.py --cycles 3 --scale 1.25 --output .pytest_cache\ui-125.json
```

Công cụ khởi tạo trực tiếp `MirraApp`, xử lý các sự kiện layout/redraw của Tk sau mỗi thao tác,
và chờ thông báo từ window manager trước thao tác tiếp theo. Chạy trên cùng máy,
mức DPI và kích thước cửa sổ; đóng phiên app khác trước khi so sánh.

Công cụ hiện tại thiết lập DPI trước khi import Tk giống launcher. Resize chờ
ít nhất 200 ms và đến khi sự kiện bố cục yên 50 ms để tránh ghi nhận một lệnh
phóng to chưa được Windows áp dụng. Startup có 300 ms chờ cửa sổ ổn định; không
tính thời gian import trước khởi tạo UI và không tương đương thời gian nhấp đúp
`.exe`. Kiểm tra launcher thật được thực hiện riêng bằng smoke test.

## Số liệu lịch sử trước khi gộp hướng dẫn vào Reaction

Bảng sau dùng công cụ cũ, chưa thiết lập DPI như launcher và chưa có thời gian
chờ resize tối thiểu nói trên. Giữ lại để tra cứu, không so trực tiếp với đợt đo mới.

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

### Viewport văn bản cuộn của Reaction

Đợt đo tiếp theo so sánh renderer hướng dẫn cũ được dựng lại trong cùng shell
với viewport `tkinter.Text` mới, trên màn hình 3840×2400, cửa sổ 1160×790 đơn vị.
Đã đóng bản Mirra khác, chờ build xong rồi đo từng renderer lần lượt. Mỗi mức
Scale có ba chu kỳ phóng to/thu lại sau warmup và 24 sự kiện cuộn xen kẽ lên/xuống;
mỗi mẫu cuộn phải làm nội dung di chuyển, tránh tính cả các nấc đã chạm đáy.

| Thao tác (trung vị, ms) | 250% trước | 250% sau | 125% trước | 125% sau |
|---|---:|---:|---:|---:|
| Phóng to Dashboard | 942.74 | 713.52 | 1016.88 | 786.38 |
| Thu lại Dashboard | 636.39 | 502.02 | 488.68 | 455.26 |
| Một sự kiện cuộn | 20.33 | 7.11 | 10.05 | 6.58 |

Số widget con toàn app giảm từ 549 xuống 509. Các mẫu ổn định giảm từ 115 xuống
75 sự kiện Configure mỗi lần resize; không còn cập nhật wraplength của 10 nhãn
hướng dẫn. Nội dung hướng dẫn được vẽ/cuộn trong một Text có kích thước viewport
cố định, thay vì di chuyển một cửa sổ tài liệu dài trong Canvas.

Đây là số đo source có cProfile và thời gian chờ window manager nêu trên;
Scale 125% được mô phỏng trên cùng màn hình 4K, không phải phép đo màn hình
1920×1200 riêng. Không quy đổi thành thời gian chữ nhòe hay FPS hiển thị. Chi phí
resize vẫn còn và cần đối chiếu cảm nhận trên `.exe` thực tế.
[Metadata và toàn bộ mẫu đo](benchmarks/ui-document-scroll.json).

### Kiểm tra hành vi

Test kiểm tra trang khuất không được map khi resize, view chỉ được tạo một lần,
Logs không nhảy khi đổi tab, thẻ/ảnh được giữ lại khi lọc và nút phản ánh đúng
trạng thái worker. Kiểm tra cửa sổ nhỏ nhất xét biên dọc của các nút hành động và
ô webcam; chưa bao quát toàn bộ toolbar và cách xuống dòng trên nhiều mức DPI.
Test riêng vào `mainloop()` ngay sau khởi tạo để tránh bỏ sót lỗi cửa sổ bị ẩn mà
các bài dùng `update()` trước có thể che mất.
Test guide kiểm tra nội dung chỉ đọc, đoạn cuối còn truy cập được sau resize/DPI,
cuộn 40 pixel mỗi nấc mà viewport đứng yên, không cuộn nhầm Logs và giữ vị trí
khi đổi tab.

Không đặt ngưỡng thời gian trong pytest vì tải hệ thống, DPI và môi trường desktop
ảnh hưởng kết quả. Đây là số đo xử lý thao tác của Tk, không phải FPS, thời gian
animation của Windows hay cam kết hết mọi khựng hình. Chi phí resize vẫn còn,
đặc biệt khi phóng to trang có nhiều thẻ. Kiểm tra hiệu năng camera phải thực hiện
riêng với webcam và ứng dụng họp.
