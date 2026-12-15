"""Snowman registry entry and Qt content."""
from mirra.modes.base import ModeSpec


def run_cli(argv: list[str] | None = None) -> None:
    from mirra.core.web_camera.engine import main
    main(argv, mode_id="snowman", title="Snowman", track_face=True)


def native_worker() -> str | None:
    from mirra.core.native_worker import find_worker
    return find_worker("hand_landmarker.task", "pose_landmarker_lite.task", "face_landmarker.task")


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
        {"title": "Trang trí và khóa", "body": "Đưa một trong hai tay tới món đồ bên cạnh. Chụm cả 5 đầu ngón hướng vào camera, kéo đến điểm gắn rồi xòe tay. Bạn cũng có thể kéo bằng chuột hoặc phím mũi tên + Space (giữ Shift để chậm). Trên Rust Core, nhấn L hoặc bấm Khóa (L) để ẩn phụ kiện hai bên + mặt trời và giữ nguyên tạo hình."},
        {"title": "Thêm tuyết và làm tan", "body": "Kéo quả cầu tuyết lên người tuyết để thay đổi hình dáng. Bấm mặt trời, nhấn T hoặc bấm nút Làm tan (T) trên ứng dụng để làm tan và bắt đầu lại."},
        {"title": "Thông số", "body": "Nhấn D hoặc bấm nút D ở góc trên bên phải để xem FPS và số tay nhận diện được. Thông số chỉ hiện trên màn hình của bạn. Bản Rust hiển thị ở thanh tiêu đề."},
        {"title": "Camera Ảo", "body": "Chọn Unity Video Capture hoặc OBS Virtual Camera trong ứng dụng họp. Bản Rust dùng Unity Video Capture. Giữ cửa sổ người tuyết mở khi phát."},
    ]}


MODE = ModeSpec(
    id="snowman", name="Snowman",
    tagline="Trang trí người tuyết bằng cử chỉ tay",
    supports_calibration=False, calibration_file=None, assets_subdir=None,
    run_cli=run_cli, load_qt_content=load_qt_content, native_worker=native_worker,
    supports_lock=True, shortcut_label="Làm tan (T)", shortcut_active_label="Đang tan…",
    shortcut_one_shot=True,
)
