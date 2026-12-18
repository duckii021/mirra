//! Native mode registry and Reaction pose catalog parity with Python metadata.

use super::models;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug)]
pub struct ModeMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub tagline: &'static str,
    pub supports_calibration: bool,
    pub calibration_file: Option<&'static str>,
    pub assets_subdir: Option<&'static str>,
    pub supports_lock: bool,
    pub shortcut_label: Option<&'static str>,
    pub shortcut_active_label: Option<&'static str>,
    pub shortcut_one_shot: bool,
    pub native_only: bool,
    pub required_models: &'static [&'static str],
    pub tracking: &'static [&'static str],
}

pub const MODES: &[ModeMeta] = &[
    ModeMeta {
        id: "reaction",
        name: "Reaction",
        tagline: "Nhận diện biểu cảm khuôn mặt, tay & dáng — tự động ghép meme lên hình ảnh",
        supports_calibration: true,
        calibration_file: Some("calibration_reaction.json"),
        assets_subdir: Some("reaction"),
        supports_lock: false,
        shortcut_label: None,
        shortcut_active_label: None,
        shortcut_one_shot: false,
        native_only: false,
        required_models: &[
            "hand_landmarker.task",
            "pose_landmarker_lite.task",
            "face_landmarker.task",
        ],
        tracking: &["hands", "pose", "face"],
    },
    ModeMeta {
        id: "fog_mirror",
        name: "Fog Mirror",
        tagline: "Một tay tạo sương · hai tay lau · ngón trỏ viết",
        supports_calibration: false,
        calibration_file: None,
        assets_subdir: None,
        supports_lock: false,
        shortcut_label: None,
        shortcut_active_label: None,
        shortcut_one_shot: false,
        native_only: false,
        required_models: &["hand_landmarker.task"],
        tracking: &["hands"],
    },
    ModeMeta {
        id: "christmas_tree",
        name: "Christmas Tree",
        tagline: "Trang trí cây thông bằng cử chỉ tay",
        supports_calibration: false,
        calibration_file: None,
        assets_subdir: None,
        supports_lock: true,
        shortcut_label: Some("Bật đèn (T)"),
        shortcut_active_label: Some("Tắt đèn (T)"),
        shortcut_one_shot: false,
        native_only: true,
        required_models: &[
            "hand_landmarker.task",
            "pose_landmarker_lite.task",
            "selfie_segmenter_landscape.tflite",
        ],
        tracking: &["hands", "pose", "mask"],
    },
    ModeMeta {
        id: "snowman",
        name: "Snowman",
        tagline: "Trang trí người tuyết bằng cử chỉ tay",
        supports_calibration: false,
        calibration_file: None,
        assets_subdir: None,
        supports_lock: true,
        shortcut_label: Some("Làm tan (T)"),
        shortcut_active_label: Some("Đang tan…"),
        shortcut_one_shot: true,
        native_only: true,
        required_models: &[
            "hand_landmarker.task",
            "pose_landmarker_lite.task",
            "face_landmarker.task",
        ],
        tracking: &["hands", "pose", "face"],
    },
];

#[derive(Clone, Copy, Debug)]
pub struct PoseMeta {
    pub id: &'static str,
    pub key: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub how_to: &'static str,
}

pub const POSE_CATALOG: &[PoseMeta] = &[
    PoseMeta {
        id: "time_out",
        key: "1",
        title: "Time Out (Xin tạm dừng)",
        category: "2 tay",
        how_to: "Làm ký hiệu chữ T trọng tài: một bàn tay nằm ngang ở trên, bàn tay kia dựng dọc chạm phía dưới.",
    },
    PoseMeta {
        id: "heart",
        key: "2",
        title: "Thả Tim (Heart Hands)",
        category: "2 tay",
        how_to: "Ghép hai bàn tay tạo hình trái tim: hai đầu ngón trỏ chạm nhau phía trên, hai đầu ngón cái chạm nhau phía dưới.",
    },
    PoseMeta {
        id: "cover_nose",
        key: "3",
        title: "Che Mũi Miệng",
        category: "2 tay",
        how_to: "Đưa cả hai bàn tay lên che sát vùng mũi và miệng.",
    },
    PoseMeta {
        id: "crashing_out",
        key: "4",
        title: "Hoảng Loạn (Crashing Out)",
        category: "2 tay + Mặt",
        how_to: "Đưa hai tay lên vùng đầu (hoặc giơ khuỷu tay cao) đồng thời há to miệng như đang hét.",
    },
    PoseMeta {
        id: "dance",
        key: "5",
        title: "Quẩy / Nhảy (Dance)",
        category: "2 tay",
        how_to: "Giơ cả hai khuỷu tay và bàn tay lên cao cạnh hoặc sau đầu, giữ miệng ngậm.",
    },
    PoseMeta {
        id: "nose_closed",
        key: "6",
        title: "Bịt Mũi",
        category: "1 tay",
        how_to: "Dùng ngón cái và ngón trỏ của một tay chụm sát lại ngay đầu mũi như đang bịt mũi.",
    },
    PoseMeta {
        id: "flirty",
        key: "7",
        title: "Suỵt / Quyến Rũ (Flirty)",
        category: "1 tay",
        how_to: "Chạm nhẹ đầu ngón trỏ của một tay vào môi (giữ lòng bàn tay hơi cách ra ngoài).",
    },
    PoseMeta {
        id: "hand_up",
        key: "8",
        title: "Giơ Tay Phát Biểu",
        category: "1 tay",
        how_to: "Xoè mở bàn tay và giơ cao hơn mũi, lệch hẳn sang một bên đầu.",
    },
    PoseMeta {
        id: "tongue_out",
        key: "9",
        title: "Lè Lưỡi",
        category: "Biểu cảm mặt",
        how_to: "Há miệng và thè lưỡi ra rõ trước ánh sáng tốt để camera bắt được màu hồng của lưỡi.",
    },
    PoseMeta {
        id: "open_mouth",
        key: "0",
        title: "Há Hốc Mồm (Gasp)",
        category: "Biểu cảm mặt",
        how_to: "Há to miệng tỏ vẻ ngạc nhiên / sốc (không cần đưa tay lên).",
    },
    PoseMeta {
        id: "disgusted",
        key: "-",
        title: "Ghê Tởm / Nhăn Mặt",
        category: "Biểu cảm mặt",
        how_to: "Nhăn mũi, cau mày hoặc trề môi biểu lộ vẻ khó chịu.",
    },
    PoseMeta {
        id: "talking_to_wall",
        key: "=",
        title: "Nói Với Bức Tường",
        category: "Chuyển động tay",
        how_to: "Đưa tay vào khung hình và vung tay / ra hiệu liên tục qua lại.",
    },
    PoseMeta {
        id: "suspicious",
        key: "[",
        title: "Nghi Ngờ (Side-eye)",
        category: "Biểu cảm mặt",
        how_to: "Quay nghiêng đầu sang một bên và nheo mắt nhìn dò xét.",
    },
    PoseMeta {
        id: "spin",
        key: "]",
        title: "Biến Mất (Spin)",
        category: "Khung hình",
        how_to: "Rời hẳn khỏi khung hình để camera không còn thấy mặt, tay và vai nữa.",
    },
];

/// Find `<app_dir>/assets/reaction/<pose_id>.{gif,png,jpg,jpeg}` in extension precedence order.
pub fn resolve_reaction_asset(app_dir: &Path, pose_id: &str) -> Option<PathBuf> {
    let dir = app_dir.join("assets").join("reaction");
    ["gif", "png", "jpg", "jpeg"]
        .into_iter()
        .map(|ext| dir.join(format!("{pose_id}.{ext}")))
        .find(|p| p.is_file())
}

pub fn modes_json(core_root: &Path, app_dir: &Path) -> Vec<Value> {
    MODES
        .iter()
        .map(|m| {
            let (ready, missing_models) =
                models::mode_readiness(core_root, app_dir, m.required_models);
            json!({
                "id": m.id,
                "name": m.name,
                "tagline": m.tagline,
                "supports_calibration": m.supports_calibration,
                "calibration_file": m.calibration_file,
                "assets_subdir": m.assets_subdir,
                "supports_lock": m.supports_lock,
                "shortcut_label": m.shortcut_label,
                "shortcut_active_label": m.shortcut_active_label,
                "shortcut_one_shot": m.shortcut_one_shot,
                "native_only": m.native_only,
                "required_models": m.required_models,
                "tracking": m.tracking,
                "ready": ready,
                "missing_models": missing_models,
            })
        })
        .collect()
}

pub fn poses_json(app_dir: &Path) -> Vec<Value> {
    POSE_CATALOG
        .iter()
        .map(|p| {
            let asset = resolve_reaction_asset(app_dir, p.id);
            json!({
                "id": p.id,
                "key": p.key,
                "title": p.title,
                "category": p.category,
                "how_to": p.how_to,
                "asset_path": asset.as_ref().map(|path| path.to_string_lossy().into_owned()),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn modes_match_registry_order_and_native_flags() {
        let ids: Vec<_> = MODES.iter().map(|m| m.id).collect();
        assert_eq!(ids, ["reaction", "fog_mirror", "christmas_tree", "snowman"]);
        assert!(!MODES[0].native_only && MODES[0].supports_calibration);
        assert!(!MODES[1].native_only && !MODES[1].supports_calibration);
        assert!(MODES[2].native_only && MODES[2].supports_lock);
        assert!(MODES[3].native_only && MODES[3].supports_lock && MODES[3].shortcut_one_shot);
    }

    #[test]
    fn pose_catalog_has_14_unique_entries_and_resolves_assets_by_priority() {
        assert_eq!(POSE_CATALOG.len(), 14);
        let ids: HashSet<_> = POSE_CATALOG.iter().map(|p| p.id).collect();
        let keys: HashSet<_> = POSE_CATALOG.iter().map(|p| p.key).collect();
        assert_eq!(ids.len(), 14);
        assert_eq!(keys.len(), 14);

        let dir = std::env::temp_dir().join(format!("mirra-reg-test-{}", std::process::id()));
        let reaction_dir = dir.join("assets").join("reaction");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&reaction_dir).unwrap();

        let png = reaction_dir.join("heart.png");
        let gif = reaction_dir.join("heart.gif");
        std::fs::write(&png, b"png").unwrap();
        assert_eq!(resolve_reaction_asset(&dir, "heart"), Some(png));
        std::fs::write(&gif, b"gif").unwrap();
        assert_eq!(resolve_reaction_asset(&dir, "heart"), Some(gif));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
