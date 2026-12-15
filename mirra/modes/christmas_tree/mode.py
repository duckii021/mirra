"""Christmas Tree registry entry and Qt content."""
from mirra.modes.base import ModeSpec

_MODELS = ("hand_landmarker.task", "pose_landmarker_lite.task", "selfie_segmenter_landscape.tflite")


def run_cli(argv: list[str] | None = None) -> None:
    from mirra.core.native_worker import run_native_cli
    run_native_cli("christmas_tree", _MODELS, argv)


def native_worker() -> str | None:
    from mirra.core.native_worker import find_worker
    return find_worker(*_MODELS)


def load_qt_content() -> dict:
    return {"actions": [
        {"actionId": "preview", "tag": "THỬ TRƯỚC", "title": "Xem trước",
         "description": "Trang trí cây thông quanh người bằng cử chỉ tay hoặc chuột.",
         "buttonText": "Xem trước", "accent": "#0284c7"},
        {"actionId": "vcam", "tag": "DÙNG TRONG CUỘC HỌP", "title": "Camera Ảo",
         "description": "Phát cây thông và đèn Giáng sinh sang Discord, Zoom hoặc Google Meet.",
         "buttonText": "Bật Camera Ảo", "accent": "#6366f1"},
    ], "poses": [], "guide": [
        {"title": "Trang trí cây", "body": "Đứng lùi để camera thấy phần thân. Dùng tay trái hoặc phải đưa vòng tròn trắng tới gần đồ trang trí ở hai bên. Mỗi lần gắp một món. Khi món đồ sáng lên, chụm cả 5 đầu ngón tay hướng vào camera. Vòng tròn xanh báo đã gắp được. Kéo lên cây rồi xòe tay để thả."},
        {"title": "Xoay và bật đèn", "body": "Chụm tay ở vùng trống rồi kéo ngang để xoay. Bấm công tắc bên phải, nhấn T hoặc dùng nút Bật đèn (T) trên ứng dụng để đổi ánh sáng."},
        {"title": "Điều khiển và khóa", "body": "Bạn có thể kéo thả bằng chuột hoặc dùng phím mũi tên + phím cách (giữ Shift để chậm). Nhấn L hoặc bấm Khóa (L) để ẩn hai dãy đồ + công tắc và khóa trạng thái (đèn vẫn nhấp nháy). Nhấn Esc để dừng."},
        {"title": "Thông số", "body": "Nhấn D hoặc bấm HUD (d) trên ứng dụng để xem FPS và số tay nhận diện được trên thanh tiêu đề cửa sổ Preview. Thông số không phát ra Camera Ảo."},
        {"title": "Camera Ảo", "body": "Chọn Unity Video Capture trong ứng dụng họp. Giữ cửa sổ cây thông mở khi phát."},
    ]}


MODE = ModeSpec(
    id="christmas_tree", name="Christmas Tree",
    tagline="Trang trí cây thông bằng cử chỉ tay",
    supports_calibration=False, calibration_file=None, assets_subdir=None,
    run_cli=run_cli, load_qt_content=load_qt_content, native_worker=native_worker,
    supports_lock=True, shortcut_label="Bật đèn (T)", shortcut_active_label="Tắt đèn (T)",
    native_only=True,
)
