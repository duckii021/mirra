"""Reaction's metadata and usage content for the Qt frontend."""

from pathlib import Path

from mirra.core.paths import resolve_mode_assets_dir
from .catalog import POSE_CATALOG


def content() -> dict:
    folder = Path(resolve_mode_assets_dir("reaction"))
    poses = []
    for pose in POSE_CATALOG:
        image = next((folder / (pose.id + ext) for ext in (".png", ".jpg", ".jpeg", ".gif")
                      if (folder / (pose.id + ext)).is_file()), None)
        poses.append({"poseId": pose.id, "title": pose.title, "category": pose.category,
                      "howTo": pose.how_to, "key": pose.key,
                      "imageUrl": image.resolve().as_uri() + "?v=" + str(image.stat().st_mtime_ns) if image else ""})
    return {"poses": poses, "actions": [
        {"actionId": "calibrate", "tag": "BƯỚC 1 · KHUÔN MẶT", "title": "Hiệu chỉnh khuôn mặt",
         "description": "Nhìn thẳng webcam 7 giây với nét mặt bình thường để học ngưỡng biểu cảm riêng của bạn.",
         "buttonText": "Hiệu chỉnh ngay (7s)", "accent": "#c98200"},
        {"actionId": "preview", "tag": "BƯỚC 2 · THỬ NGHIỆM", "title": "Preview (Xem trước)",
         "description": "Thử nhận diện biểu cảm và meme trên máy, chưa phát ra camera ảo.",
         "buttonText": "Chạy Preview", "accent": "#0284c7"},
        {"actionId": "vcam", "tag": "BƯỚC 3 · DÙNG TRONG CUỘC HỌP", "title": "Bật Camera Ảo",
         "description": "Phát video đã ghép meme để chọn trong Zoom, Meet, Teams hoặc Discord.",
         "buttonText": "Bật Camera Ảo", "accent": "#6366f1"},
    ], "guide": [
        {"title": "Cài Driver Camera Ảo", "body": "Để dùng trong ứng dụng họp, cài UnityCapture hoặc có OBS Virtual Camera. Giữ nguyên vị trí thư mục driver sau khi đăng ký; gỡ driver trước khi di chuyển thư mục. Preview không yêu cầu driver."},
        {"title": "Hiệu chỉnh khuôn mặt (7 giây)", "body": "Nhìn thẳng webcam, giữ nét mặt bình thường trong 7 giây. Kết quả lưu vào calibration_reaction.json và dùng lại cho các lần mở sau."},
        {"title": "Preview và Camera Ảo", "body": "Thử Preview trước. Khi dùng Camera Ảo, chọn Unity Video Capture hoặc OBS Virtual Camera trong Zoom, Meet, Teams hoặc Discord. Nếu chưa thấy thiết bị, mở lại ứng dụng họp sau khi cài driver."},
        {"title": "Phím tắt và thay meme", "body": "Trong cửa sổ Preview: q để dừng, d bật/tắt HUD, c hiệu chỉnh lại; 1–9, 0, -, =, [, ] để thử meme. Thay ảnh/GIF cùng tên trong assets/reaction/."},
        {"title": "Xử lý sự cố", "body": "Nếu webcam không mở: thử chỉ số camera khác, đóng ứng dụng đang dùng webcam và kiểm tra quyền Camera trong Windows Settings. Xem Logs bên dưới để biết lỗi chi tiết."},
    ]}
