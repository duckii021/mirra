"""Snowman registry entry and Qt content."""
from mirra.modes.base import ModeSpec


def run_cli(argv: list[str] | None = None) -> None:
    from mirra.core.web_camera.engine import main
    main(argv, mode_id="snowman", title="Snowman", track_face=True)


def load_qt_content() -> dict:
    return {"actions": [
        {"actionId": "preview", "tag": "THỬ TRƯỚC", "title": "Xem trước",
         "description": "Trang trí người tuyết bằng cử chỉ tay hoặc chuột.",
         "buttonText": "Xem trước", "accent": "#0284c7"},
        {"actionId": "vcam", "tag": "DÙNG TRONG CUỘC HỌP", "title": "Camera Ảo",
         "description": "Phát người tuyết sang Discord, Zoom hoặc OBS.",
         "buttonText": "Bật Camera Ảo", "accent": "#6366f1"},
    ], "poses": [], "guide": [
        {"title": "Tạo người tuyết", "body": "Đứng lùi để camera thấy rõ mặt và vai. Thử nghiêng đầu hoặc xoay người để người tuyết chuyển động theo bạn."},
        {"title": "Trang trí", "body": "Đưa một trong hai tay tới món đồ bên cạnh. Chụm cả 5 đầu ngón hướng vào camera, kéo đến điểm gắn rồi xòe tay. Bạn cũng có thể kéo bằng chuột hoặc dùng phím mũi tên và phím cách."},
        {"title": "Thêm tuyết và làm tan", "body": "Kéo quả cầu tuyết lên người tuyết để thay đổi hình dáng. Bấm mặt trời để làm tan và bắt đầu lại."},
        {"title": "Thông số", "body": "Nhấn D hoặc bấm nút D ở góc trên bên phải để xem FPS và số tay nhận diện được. Bảng chỉ hiện trên màn hình của bạn."},
        {"title": "Camera Ảo", "body": "Chọn Unity Video Capture hoặc OBS Virtual Camera trong ứng dụng họp. Giữ cửa sổ người tuyết mở khi phát."},
    ]}


MODE = ModeSpec(
    id="snowman", name="Snowman",
    tagline="Trang trí người tuyết bằng cử chỉ tay",
    supports_calibration=False, calibration_file=None, assets_subdir=None,
    run_cli=run_cli, load_qt_content=load_qt_content,
)
