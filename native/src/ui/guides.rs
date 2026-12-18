//! Vietnamese action card and guide metadata for all four camera modes.

#[derive(Clone, Copy, Debug)]
pub struct ActionCardSpec {
    pub action_id: &'static str,
    pub tag: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub button_text: &'static str,
    pub accent: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct GuideCardSpec {
    pub title: &'static str,
    pub body: &'static str,
}

const REACTION_ACTIONS: &[ActionCardSpec] = &[
    ActionCardSpec {
        action_id: "calibrate",
        tag: "BƯỚC 1 · KHUÔN MẶT",
        title: "Hiệu chỉnh khuôn mặt",
        description:
            "Nhìn thẳng webcam 7 giây với nét mặt bình thường để học ngưỡng biểu cảm riêng của bạn.",
        button_text: "Hiệu chỉnh ngay (7s)",
        accent: "#c98200",
    },
    ActionCardSpec {
        action_id: "preview",
        tag: "BƯỚC 2 · THỬ NGHIỆM",
        title: "Preview (Xem trước)",
        description: "Thử nhận diện biểu cảm và meme trên máy, chưa phát ra camera ảo.",
        button_text: "Chạy Preview",
        accent: "#0284c7",
    },
    ActionCardSpec {
        action_id: "vcam",
        tag: "BƯỚC 3 · DÙNG TRONG CUỘC HỌP",
        title: "Bật Camera Ảo",
        description: "Phát video đã ghép meme để chọn trong Zoom, Meet, Teams hoặc Discord.",
        button_text: "Bật Camera Ảo",
        accent: "#6366f1",
    },
];

const REACTION_GUIDES: &[GuideCardSpec] = &[
    GuideCardSpec {
        title: "Cài Driver Camera Ảo",
        body: "Để dùng trong ứng dụng họp, cài UnityCapture hoặc có OBS Virtual Camera. Giữ nguyên vị trí thư mục driver sau khi đăng ký; gỡ driver trước khi di chuyển thư mục. Preview không yêu cầu driver.",
    },
    GuideCardSpec {
        title: "Hiệu chỉnh khuôn mặt (7 giây)",
        body: "Nhìn thẳng webcam, giữ nét mặt bình thường trong 7 giây. Kết quả lưu vào calibration_reaction.json và dùng lại cho các lần mở sau.",
    },
    GuideCardSpec {
        title: "Preview và Camera Ảo",
        body: "Thử Preview trước. Khi dùng Camera Ảo, chọn Unity Video Capture hoặc OBS Virtual Camera trong Zoom, Meet, Teams hoặc Discord. Nếu chưa thấy thiết bị, mở lại ứng dụng họp sau khi cài driver.",
    },
    GuideCardSpec {
        title: "Phím tắt và thay meme",
        body: "Trong cửa sổ Preview: q để dừng, d bật/tắt HUD, c hiệu chỉnh lại; 1–9, 0, -, =, [, ] để thử meme. Thay ảnh/GIF cùng tên trong assets/reaction/.",
    },
    GuideCardSpec {
        title: "Xử lý sự cố",
        body: "Nếu webcam không mở: thử chỉ số camera khác, đóng ứng dụng đang dùng webcam và kiểm tra quyền Camera trong Windows Settings. Xem Logs bên dưới để biết lỗi chi tiết.",
    },
];

const FOG_ACTIONS: &[ActionCardSpec] = &[
    ActionCardSpec {
        action_id: "preview",
        tag: "THỬ TRƯỚC",
        title: "Preview",
        description: "Bắt đầu với camera rõ. Mở một bàn tay để phủ sương, dùng ngón trỏ để viết.",
        button_text: "Chạy Preview",
        accent: "#0284c7",
    },
    ActionCardSpec {
        action_id: "vcam",
        tag: "DÙNG TRONG CUỘC HỌP",
        title: "Camera Ảo",
        description: "Phát gương sương sang Discord, Zoom hoặc ứng dụng nhận camera ảo.",
        button_text: "Bật Camera Ảo",
        accent: "#6366f1",
    },
];

const FOG_GUIDES: &[GuideCardSpec] = &[
    GuideCardSpec {
        title: "Camera Ảo",
        body: "Chọn Unity Video Capture hoặc OBS Virtual Camera trong ứng dụng họp. Hình phát không kèm con trỏ và thông số debug.",
    },
    GuideCardSpec {
        title: "Ba cử chỉ tay",
        body: "Mở một bàn tay và giữ để phủ sương. Mở cả hai tay rồi di chuyển để lau vùng rộng. Duỗi riêng ngón trỏ trong 0,1 giây để viết. Khi viết, tay kia không tạo thêm sương. Nắm tay để nghỉ hoặc nhấc bút. Vòng trắng báo tạo sương, vòng vàng báo lau, chấm xanh là đầu bút.",
    },
    GuideCardSpec {
        title: "Phím tắt trong Preview",
        body: "Kéo chuột trái: viết/vẽ trên sương · Kéo chuột phải: lau vùng rộng · Giữ Space: tạo sương · Z: hoàn tác nét viết · C: xoá sạch · F: phủ lại · S: lưu PNG qua app · D: hiện khung xương tay và thông số · Esc/Q hoặc đóng Preview: dừng. Cấu hình được lưu, nét vẽ chỉ giữ trong phiên hiện tại.",
    },
];

const TREE_ACTIONS: &[ActionCardSpec] = &[
    ActionCardSpec {
        action_id: "preview",
        tag: "THỬ TRƯỚC",
        title: "Xem trước",
        description: "Trang trí cây thông quanh người bằng cử chỉ tay hoặc chuột.",
        button_text: "Xem trước",
        accent: "#0284c7",
    },
    ActionCardSpec {
        action_id: "vcam",
        tag: "DÙNG TRONG CUỘC HỌP",
        title: "Camera Ảo",
        description: "Phát cây thông và đèn Giáng sinh sang Discord, Zoom hoặc Google Meet.",
        button_text: "Bật Camera Ảo",
        accent: "#6366f1",
    },
];

const TREE_GUIDES: &[GuideCardSpec] = &[
    GuideCardSpec {
        title: "Trang trí cây",
        body: "Đứng lùi để camera thấy phần thân. Dùng tay trái hoặc phải đưa vòng tròn trắng tới gần đồ trang trí ở hai bên. Mỗi lần gắp một món. Khi món đồ sáng lên, chụm cả 5 đầu ngón tay hướng vào camera. Vòng tròn xanh báo đã gắp được. Kéo lên cây rồi xòe tay để thả.",
    },
    GuideCardSpec {
        title: "Xoay và bật đèn",
        body: "Chụm tay ở vùng trống rồi kéo ngang để xoay. Bấm công tắc bên phải, nhấn T hoặc dùng nút Bật đèn (T) trên ứng dụng để đổi ánh sáng.",
    },
    GuideCardSpec {
        title: "Điều khiển và khóa",
        body: "Bạn có thể kéo thả bằng chuột hoặc dùng phím mũi tên + phím cách (giữ Shift để chậm). Nhấn L hoặc bấm Khóa (L) để ẩn hai dãy đồ + công tắc và khóa trạng thái (đèn vẫn nhấp nháy). Nhấn Esc để dừng.",
    },
    GuideCardSpec {
        title: "Thông số",
        body: "Nhấn D hoặc bấm HUD (d) trên ứng dụng để xem FPS và số tay nhận diện được trên thanh tiêu đề cửa sổ Preview. Thông số không phát ra Camera Ảo.",
    },
    GuideCardSpec {
        title: "Camera Ảo",
        body: "Chọn Unity Video Capture trong ứng dụng họp. Giữ cửa sổ cây thông mở khi phát.",
    },
];

const SNOWMAN_ACTIONS: &[ActionCardSpec] = &[
    ActionCardSpec {
        action_id: "preview",
        tag: "THỬ TRƯỚC",
        title: "Xem trước",
        description: "Trang trí người tuyết bằng cử chỉ tay hoặc chuột.",
        button_text: "Xem trước",
        accent: "#0284c7",
    },
    ActionCardSpec {
        action_id: "vcam",
        tag: "DÙNG TRONG CUỘC HỌP",
        title: "Camera Ảo",
        description: "Phát người tuyết sang Discord, Zoom hoặc Google Meet.",
        button_text: "Bật Camera Ảo",
        accent: "#6366f1",
    },
];

const SNOWMAN_GUIDES: &[GuideCardSpec] = &[
    GuideCardSpec {
        title: "Tạo người tuyết",
        body: "Đứng lùi để camera thấy rõ mặt và vai. Thử nghiêng đầu hoặc xoay người để người tuyết chuyển động theo bạn.",
    },
    GuideCardSpec {
        title: "Trang trí và khóa",
        body: "Đưa một trong hai tay tới món đồ bên cạnh. Chụm cả 5 đầu ngón hướng vào camera, kéo đến điểm gắn rồi xòe tay. Bạn cũng có thể kéo bằng chuột hoặc phím mũi tên + Space (giữ Shift để chậm). Nhấn L hoặc bấm Khóa (L) để ẩn phụ kiện hai bên + mặt trời và giữ nguyên tạo hình.",
    },
    GuideCardSpec {
        title: "Thêm tuyết và làm tan",
        body: "Kéo quả cầu tuyết lên người tuyết để thay đổi hình dáng. Bấm mặt trời, nhấn T hoặc bấm nút Làm tan (T) trên ứng dụng để làm tan và bắt đầu lại.",
    },
    GuideCardSpec {
        title: "Thông số",
        body: "Nhấn D hoặc bấm HUD (d) trên ứng dụng để xem FPS và số tay nhận diện được trên thanh tiêu đề cửa sổ Preview. Thông số không phát ra Camera Ảo.",
    },
    GuideCardSpec {
        title: "Camera Ảo",
        body: "Chọn Unity Video Capture trong ứng dụng họp. Giữ cửa sổ người tuyết mở khi phát.",
    },
];

pub fn actions_for(mode_id: &str) -> &'static [ActionCardSpec] {
    match mode_id {
        "reaction" => REACTION_ACTIONS,
        "fog_mirror" => FOG_ACTIONS,
        "christmas_tree" => TREE_ACTIONS,
        "snowman" => SNOWMAN_ACTIONS,
        _ => REACTION_ACTIONS,
    }
}

pub fn guides_for(mode_id: &str) -> &'static [GuideCardSpec] {
    match mode_id {
        "reaction" => REACTION_GUIDES,
        "fog_mirror" => FOG_GUIDES,
        "christmas_tree" => TREE_GUIDES,
        "snowman" => SNOWMAN_GUIDES,
        _ => REACTION_GUIDES,
    }
}
