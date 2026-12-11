"""Catalog of supported Reaction mode poses with Vietnamese descriptions and test hotkeys."""

from dataclasses import dataclass


@dataclass(frozen=True)
class PoseInfo:
    """Metadata and user-facing Vietnamese guide for one reaction pose."""

    id: str
    key: str
    title: str
    category: str
    how_to: str


POSE_CATALOG: tuple[PoseInfo, ...] = (
    PoseInfo(
        id="time_out",
        key="1",
        title="Time Out (Xin tạm dừng)",
        category="2 tay",
        how_to="Làm ký hiệu chữ T trọng tài: một bàn tay nằm ngang ở trên, bàn tay kia dựng dọc chạm phía dưới.",
    ),
    PoseInfo(
        id="heart",
        key="2",
        title="Thả Tim (Heart Hands)",
        category="2 tay",
        how_to="Ghép hai bàn tay tạo hình trái tim: hai đầu ngón trỏ chạm nhau phía trên, hai đầu ngón cái chạm nhau phía dưới.",
    ),
    PoseInfo(
        id="cover_nose",
        key="3",
        title="Che Mũi Miệng",
        category="2 tay",
        how_to="Đưa cả hai bàn tay lên che sát vùng mũi và miệng.",
    ),
    PoseInfo(
        id="crashing_out",
        key="4",
        title="Hoảng Loạn (Crashing Out)",
        category="2 tay + Mặt",
        how_to="Đưa hai tay lên vùng đầu (hoặc giơ khuỷu tay cao) đồng thời há to miệng như đang hét.",
    ),
    PoseInfo(
        id="dance",
        key="5",
        title="Quẩy / Nhảy (Dance)",
        category="2 tay",
        how_to="Giơ cả hai khuỷu tay và bàn tay lên cao cạnh hoặc sau đầu, giữ miệng ngậm.",
    ),
    PoseInfo(
        id="nose_closed",
        key="6",
        title="Bịt Mũi",
        category="1 tay",
        how_to="Dùng ngón cái và ngón trỏ của một tay chụm sát lại ngay đầu mũi như đang bịt mũi.",
    ),
    PoseInfo(
        id="flirty",
        key="7",
        title="Suỵt / Quyến Rũ (Flirty)",
        category="1 tay",
        how_to="Chạm nhẹ đầu ngón trỏ của một tay vào môi (giữ lòng bàn tay hơi cách ra ngoài).",
    ),
    PoseInfo(
        id="hand_up",
        key="8",
        title="Giơ Tay Phát Biểu",
        category="1 tay",
        how_to="Xoè mở bàn tay và giơ cao hơn mũi, lệch hẳn sang một bên đầu.",
    ),
    PoseInfo(
        id="tongue_out",
        key="9",
        title="Lè Lưỡi",
        category="Biểu cảm mặt",
        how_to="Há miệng và thè lưỡi ra rõ trước ánh sáng tốt để camera bắt được màu hồng của lưỡi.",
    ),
    PoseInfo(
        id="open_mouth",
        key="0",
        title="Há Hốc Mồm (Gasp)",
        category="Biểu cảm mặt",
        how_to="Há to miệng tỏ vẻ ngạc nhiên / sốc (không cần đưa tay lên).",
    ),
    PoseInfo(
        id="disgusted",
        key="-",
        title="Ghê Tởm / Nhăn Mặt",
        category="Biểu cảm mặt",
        how_to="Nhăn mũi, cau mày hoặc trề môi biểu lộ vẻ khó chịu.",
    ),
    PoseInfo(
        id="talking_to_wall",
        key="=",
        title="Nói Với Bức Tường",
        category="Chuyển động tay",
        how_to="Đưa tay vào khung hình và vung tay / ra hiệu liên tục qua lại.",
    ),
    PoseInfo(
        id="suspicious",
        key="[",
        title="Nghi Ngờ (Side-eye)",
        category="Biểu cảm mặt",
        how_to="Quay nghiêng đầu sang một bên và nheo mắt nhìn dò xét.",
    ),
    PoseInfo(
        id="spin",
        key="]",
        title="Biến Mất (Spin)",
        category="Khung hình",
        how_to="Rời hẳn khỏi khung hình để camera không còn thấy mặt, tay và vai nữa.",
    ),
)

POSE_BY_ID: dict[str, PoseInfo] = {pose.id: pose for pose in POSE_CATALOG}
