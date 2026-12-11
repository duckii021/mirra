# RAM và CPU: Tk v0.1.1 và Qt Quick Preview

Số liệu lịch sử của hai bản `.exe` trước khi Qt trở thành giao diện mặc định.
Chưa đo lại bản tích hợp Qt hiện tại; các số dưới đây không đại diện cho bản build mới.

Đo trên Dell XPS 17 9710, Intel Core i7-11800H (8 core / 16 luồng), RAM 16 GB, màn 3840×2400 / Scale 250%.

## Kết quả

Giá trị trung bình theo thời gian của hai lượt chạy. RAM là tổng working set resident của UI + worker, đơn vị MiB; CPU quy về toàn máy 16 luồng, như cách đọc phần trăm tổng trong Task Manager.

| Trạng thái | Tk RAM | Qt RAM | Tk CPU | Qt CPU |
|---|---:|---:|---:|---:|
| Idle | 116 | 269 | 0.11% | 0.04% |
| Preview | 705 | 867 | 8.05% | 8.42% |
| Camera Ảo | 704 | 854 | 8.74% | 8.76% |

Working set có thể đếm trùng các trang dùng chung giữa các tiến trình. RAM riêng resident (USS) cũng được đo:

| Trạng thái | Tk USS (MiB) | Qt USS (MiB) |
|---|---:|---:|
| Idle | 78 | 195 |
| Preview | 596 | 718 |
| Camera Ảo | 594 | 706 |

## Điều kiện và giới hạn

- Hai bản portable `.exe`, chạy lần lượt; lượt hai đảo thứ tự frontend và thứ tự Preview/Camera Ảo.
- Mỗi lượt mở UI mới, warmup 5 giây rồi lấy 15 mẫu idle. Với camera: chờ sự kiện chạy thành công, warmup 8 giây rồi lấy 20 mẫu, một mẫu mỗi giây.
- Camera 0 thực tế trả 1280×720; mirror và HUD bật. Người dùng ngồi trước webcam; không sử dụng video cố định và không ghi/lưu hình ảnh.
- Cả hai worker dùng baseline chung `--no-calibration`; không sao chép hoặc chỉnh sửa calibration cá nhân.
- GUI được giữ mở ở Dashboard. Worker được chạy độc lập bằng đúng `.exe` của mỗi bản, rồi cộng các tiến trình UI + worker cùng mọi tiến trình con. Không tính cập nhật Logs/nút/trạng thái trong GUI do worker độc lập, nên đây là phép so sánh các thành phần cùng cấu hình, không phải replay đầy đủ thao tác bấm nút của người dùng.
- Camera Ảo chỉ tính producer UnityCapture; đã xác nhận `running_vcam`, không rơi về Preview. Không mở Zoom/Meet nhận luồng.
- Không đo GPU/VRAM, FPS, tốc độ xuất hình hoặc điện năng. Cảnh webcam, cache ảnh/GIF, tác vụ nền và nhiệt độ máy có thể làm CPU/RAM dao động.
- Chỉ dừng các tiến trình benchmark tự mở. Không chỉnh source app, dependency pins, driver hoặc calibration.

[Metadata, từng mẫu và số đo tách UI/worker](benchmarks/runtime-resources.json).
