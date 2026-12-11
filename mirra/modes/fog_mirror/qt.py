"""Fog Mirror interface content; engine imports remain inside worker entry points."""


def content() -> dict:
    return {'actions': [
        {'actionId': 'preview', 'tag': 'THỬ TRƯỚC', 'title': 'Preview',
         'description': 'Bắt đầu với camera rõ. Chụm cái–trỏ thành dấu OK để viết, nắm tay để lau rộng.',
         'buttonText': 'Chạy Preview', 'accent': '#0284c7'},
        {'actionId': 'vcam', 'tag': 'DÙNG TRONG CUỘC HỌP', 'title': 'Camera Ảo',
         'description': 'Phát gương sương sang Discord, Zoom hoặc ứng dụng nhận camera ảo.',
         'buttonText': 'Bật Camera Ảo', 'accent': '#6366f1'},
    ], 'poses': [], 'guide': [
        {'title': 'Camera Ảo', 'body': 'Chọn Unity Video Capture hoặc OBS Virtual Camera trong ứng dụng họp. Hình phát không kèm con trỏ và thông số debug.'},
        {'title': 'Ba cử chỉ tay', 'body': 'Mở đủ năm ngón, lòng bàn tay hướng vào camera: giữ để tạo sương. Nắm cả bàn tay rồi di chuyển để lau vùng rộng. Chụm cái–trỏ thành dấu OK để viết nét nhỏ. Khi đang viết/lau, tay còn lại không tạo sương. Không nhận diện miệng hay âm thanh.'},
        {'title': 'Phím tắt trong Preview', 'body': 'Giữ Space: tạo sương · C: xoá sạch · F: phủ lại · S: lưu PNG qua app · D: debug · Esc/Q hoặc đóng Preview: dừng. Cấu hình được lưu, nét vẽ chỉ giữ trong phiên hiện tại.'},
    ]}
