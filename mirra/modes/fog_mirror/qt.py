"""Fog Mirror interface content; engine imports remain inside worker entry points."""


def content() -> dict:
    return {'actions': [
        {'actionId': 'preview', 'tag': 'THỬ TRƯỚC', 'title': 'Preview',
         'description': 'Bắt đầu với camera rõ. Mở một bàn tay để phủ sương, dùng ngón trỏ để viết.',
         'buttonText': 'Chạy Preview', 'accent': '#0284c7'},
        {'actionId': 'vcam', 'tag': 'DÙNG TRONG CUỘC HỌP', 'title': 'Camera Ảo',
         'description': 'Phát gương sương sang Discord, Zoom hoặc ứng dụng nhận camera ảo.',
         'buttonText': 'Bật Camera Ảo', 'accent': '#6366f1'},
    ], 'poses': [], 'guide': [
        {'title': 'Camera Ảo', 'body': 'Chọn Unity Video Capture hoặc OBS Virtual Camera trong ứng dụng họp. Hình phát không kèm con trỏ và thông số debug.'},
        {'title': 'Ba cử chỉ tay', 'body': 'Mở một bàn tay và giữ để phủ sương. Mở cả hai tay rồi di chuyển để lau vùng rộng. Duỗi riêng ngón trỏ trong 0,1 giây để viết. Khi viết, tay kia không tạo thêm sương. Nắm tay để nghỉ hoặc nhấc bút. Vòng trắng báo tạo sương, vòng vàng báo lau, chấm xanh là đầu bút.'},
        {'title': 'Phím tắt trong Preview', 'body': 'Kéo chuột trái: viết/vẽ trên sương · Kéo chuột phải: lau vùng rộng · Giữ Space: tạo sương · Z: hoàn tác nét viết · C: xoá sạch · F: phủ lại · S: lưu PNG qua app · D: hiện khung xương tay và thông số · Esc/Q hoặc đóng Preview: dừng. Cấu hình được lưu, nét vẽ chỉ giữ trong phiên hiện tại.'},
    ]}
