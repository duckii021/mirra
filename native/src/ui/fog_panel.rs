//! Fog Mirror live parameter panel and gesture controls for the Studio Console UI.

use super::{state::MirraUiState, theme, widgets};
use eframe::egui::{self, CornerRadius, Stroke};
use serde_json::json;

struct SliderSpec {
    key: &'static str,
    caption: &'static str,
    min: f64,
    max: f64,
    step: f64,
    decimals: usize,
    suffix: &'static str,
}

const VISUAL_SLIDERS: &[SliderSpec] = &[
    SliderSpec {
        key: "density",
        caption: "Độ dày sương",
        min: 0.0,
        max: 1.0,
        step: 0.01,
        decimals: 2,
        suffix: "",
    },
    SliderSpec {
        key: "blur",
        caption: "Độ mờ kính",
        min: 0.0,
        max: 60.0,
        step: 1.0,
        decimals: 0,
        suffix: "px",
    },
    SliderSpec {
        key: "whiteness",
        caption: "Độ trắng sương",
        min: 0.0,
        max: 1.0,
        step: 0.01,
        decimals: 2,
        suffix: "",
    },
    SliderSpec {
        key: "brush_radius",
        caption: "Cỡ nét viết",
        min: 2.0,
        max: 80.0,
        step: 1.0,
        decimals: 0,
        suffix: "px",
    },
    SliderSpec {
        key: "wipe_size",
        caption: "Phạm vi lau",
        min: 0.3,
        max: 4.0,
        step: 0.05,
        decimals: 2,
        suffix: "x",
    },
    SliderSpec {
        key: "wipe_strength",
        caption: "Lực lau sạch",
        min: 0.01,
        max: 1.0,
        step: 0.01,
        decimals: 2,
        suffix: "",
    },
    SliderSpec {
        key: "hand_sensitivity",
        caption: "Độ nhạy ngón tay",
        min: 0.0,
        max: 1.0,
        step: 0.01,
        decimals: 2,
        suffix: "",
    },
    SliderSpec {
        key: "smoothing",
        caption: "Làm mượt nét vẽ",
        min: 0.1,
        max: 0.9,
        step: 0.01,
        decimals: 2,
        suffix: "",
    },
];

const TIMING_SLIDERS: &[SliderSpec] = &[
    SliderSpec {
        key: "fog_delay_ms",
        caption: "Giữ một tay phủ sương",
        min: 100.0,
        max: 1000.0,
        step: 10.0,
        decimals: 0,
        suffix: "ms",
    },
    SliderSpec {
        key: "fog_guard_ms",
        caption: "Chờ phủ lại sau khi lau",
        min: 100.0,
        max: 1000.0,
        step: 10.0,
        decimals: 0,
        suffix: "ms",
    },
    SliderSpec {
        key: "wipe_delay_ms",
        caption: "Giữ hai tay lau sương",
        min: 30.0,
        max: 500.0,
        step: 10.0,
        decimals: 0,
        suffix: "ms",
    },
];

const GESTURE_SWITCHES: &[(&str, &str, &str)] = &[
    (
        "auto_fog",
        "Một tay tạo sương",
        "Mở lòng bàn tay để phủ hơi",
    ),
    (
        "wipe_enabled",
        "Hai tay lau sương",
        "Quét hai tay để làm trong kính",
    ),
    (
        "draw_enabled",
        "Viết bằng ngón trỏ",
        "Giơ ngón trỏ 0.1s để vẽ chữ",
    ),
    (
        "show_cursor",
        "Con trỏ Preview",
        "Hiển thị điểm vẽ trên màn hình",
    ),
];

fn render_studio_slider(
    ui: &mut egui::Ui,
    state: &mut MirraUiState,
    spec: &SliderSpec,
    accent: egui::Color32,
) {
    let mut val = state.fog_num(spec.key);
    if widgets::studio_slider(
        ui,
        spec.caption,
        &mut val,
        spec.min..=spec.max,
        spec.decimals,
        spec.suffix,
        accent,
    ) {
        let stepped = if spec.step > 0.0 {
            ((val / spec.step).round() * spec.step).clamp(spec.min, spec.max)
        } else {
            val.clamp(spec.min, spec.max)
        };
        state.update_fog_setting(spec.key, json!(stepped));
    }
}

pub fn render(ui: &mut egui::Ui, state: &mut MirraUiState) {
    let palette = theme::STUDIO_PALETTE;
    let ready = state.is_running() && state.worker_ready;
    let can_undo = state.fog_telemetry["canUndo"] == true;

    // Studio Card 1: Canvas Actions & Optics Sliders
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("ĐIỀU CHỈNH SƯƠNG & BÚT VẼ")
                        .color(palette.secondary)
                        .font(theme::bold_font(10.5_f32)),
                );
                ui.label(
                    egui::RichText::new("Áp dụng tức thì khi đang chạy Preview hoặc Camera Ảo")
                        .color(theme::MUTED)
                        .font(theme::body_font(12.0_f32)),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let reset_btn = egui::Button::new(
                    egui::RichText::new("Khôi phục mặc định")
                        .color(theme::MUTED)
                        .font(theme::body_font(12.0_f32)),
                )
                .fill(theme::SURFACE_RAISED)
                .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                .corner_radius(CornerRadius::same(7));
                if ui
                    .add(reset_btn)
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    state.reset_fog_defaults();
                }
            });
        });

        if let Some(err) = &state.fog_error {
            ui.add_space(4.0_f32);
            ui.label(
                egui::RichText::new(err)
                    .color(theme::WARN)
                    .font(theme::body_font(12.0_f32)),
            );
        }

        ui.add_space(6.0_f32);
        theme::well_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0_f32, 6.0_f32);

                let hold_fill = if state.fog_hold_active {
                    palette.accent
                } else {
                    theme::SURFACE_RAISED
                };
                let hold_text = if state.fog_hold_active {
                    palette.on_accent
                } else {
                    theme::INK
                };
                let hold_btn = egui::Button::new(
                    egui::RichText::new("Giữ để phủ sương")
                        .color(hold_text)
                        .font(theme::bold_font(12.5_f32)),
                )
                .fill(hold_fill)
                .stroke(Stroke::new(
                    1.0_f32,
                    if state.fog_hold_active {
                        palette.accent
                    } else {
                        theme::HAIRLINE_STRONG
                    },
                ))
                .corner_radius(CornerRadius::same(8))
                .min_size(egui::vec2(0.0_f32, 34.0_f32));

                let hold_resp = ui.add_enabled(ready, hold_btn);
                let held_now = ready && hold_resp.is_pointer_button_down_on();
                if held_now && !state.fog_hold_active {
                    state.fog_hold_active = true;
                    state.fog_hold_last_ping = None;
                } else if !held_now && state.fog_hold_active {
                    state.fog_hold_active = false;
                    state.send_fog_command("fog_hold", json!({"active": false}));
                }

                if widgets::hotkey_button(
                    ui,
                    "Z",
                    "Hoàn tác nét",
                    false,
                    ready && can_undo,
                    palette.accent,
                    palette.soft,
                )
                .clicked()
                {
                    state.send_fog_command("undo", json!({}));
                }

                let action_btn = |ui: &mut egui::Ui, text: &str, enabled: bool| -> egui::Response {
                    let b = egui::Button::new(
                        egui::RichText::new(text)
                            .color(if enabled { theme::INK } else { theme::SUBTLE })
                            .font(theme::bold_font(12.0_f32)),
                    )
                    .fill(theme::SURFACE_RAISED)
                    .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                    .corner_radius(CornerRadius::same(8))
                    .min_size(egui::vec2(0.0_f32, 34.0_f32));
                    ui.add_enabled(enabled, b)
                };

                if action_btn(ui, "Xoá sạch nét", ready).clicked() {
                    state.send_fog_command("clear", json!({}));
                }
                if action_btn(ui, "Phủ kín sương", ready).clicked() {
                    state.send_fog_command("refill", json!({}));
                }

                let save_btn = egui::Button::new(
                    egui::RichText::new("Lưu PNG")
                        .color(if ready {
                            palette.on_accent
                        } else {
                            theme::SUBTLE
                        })
                        .font(theme::bold_font(12.5_f32)),
                )
                .fill(if ready {
                    palette.accent
                } else {
                    theme::SURFACE
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if ready {
                        palette.accent
                    } else {
                        theme::HAIRLINE
                    },
                ))
                .corner_radius(CornerRadius::same(8))
                .min_size(egui::vec2(0.0_f32, 34.0_f32));
                if ui.add_enabled(ready, save_btn).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Ảnh PNG", &["png"])
                        .set_file_name("fog_mirror.png")
                        .save_file()
                    {
                        state.send_fog_command("save_png", json!({"path": path.to_string_lossy()}));
                    }
                }
            });
        });

        ui.add_space(12.0_f32);
        for pair in VISUAL_SLIDERS.chunks(2) {
            ui.columns(2, |cols| {
                for (i, spec) in pair.iter().enumerate() {
                    render_studio_slider(&mut cols[i], state, spec, palette.accent);
                }
            });
            ui.add_space(8.0_f32);
        }
    });

    ui.add_space(8.0_f32);

    // Studio Card 2: Hand Gestures, Timings & Telemetry Pills
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            egui::RichText::new("NHẬN DIỆN CỬ CHỈ & CHUỘT")
                .color(palette.secondary)
                .font(theme::bold_font(10.5_f32)),
        );
        ui.label(
            egui::RichText::new(
                "Preview hỗ trợ kéo chuột trái để viết và kéo chuột phải để lau kể cả khi tắt cử chỉ.",
            )
            .color(theme::MUTED)
            .font(theme::body_font(12.0_f32)),
        );

        ui.add_space(10.0_f32);
        for pair in GESTURE_SWITCHES.chunks(2) {
            ui.columns(2, |cols| {
                for (i, &(key, caption, hint)) in pair.iter().enumerate() {
                    let mut checked = state.fog_bool(key);
                    if widgets::labeled_toggle(
                        &mut cols[i],
                        caption,
                        Some(hint),
                        &mut checked,
                        palette.accent,
                    )
                    .changed()
                    {
                        state.update_fog_setting(key, json!(checked));
                        state.flush_fog_patch();
                    }
                }
            });
            ui.add_space(8.0_f32);
        }

        ui.add_space(4.0_f32);
        ui.columns(3, |cols| {
            for (i, spec) in TIMING_SLIDERS.iter().enumerate() {
                render_studio_slider(&mut cols[i], state, spec, palette.accent);
            }
        });

        ui.add_space(10.0_f32);
        theme::well_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 28.0_f32),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0_f32;
                    if !state.is_running() {
                        widgets::badge_pill(
                            ui,
                            "Chờ phiên chạy để đọc cảm biến tay",
                            theme::SURFACE,
                            theme::HAIRLINE,
                            theme::MUTED,
                        );
                    } else {
                        let hands = state.fog_telemetry["hands"].as_u64().unwrap_or(0);
                        let fog_hands = state.fog_telemetry["fogHands"].as_u64().unwrap_or(0);
                        let fps = state.fog_telemetry["fps"].as_f64().unwrap_or(0.0);

                        widgets::badge_pill(
                            ui,
                            &format!("{hands} tay"),
                            theme::SURFACE,
                            theme::HAIRLINE,
                            if hands > 0 {
                                palette.secondary
                            } else {
                                theme::INK
                            },
                        );
                        if fog_hands == 1 {
                            widgets::badge_pill(
                                ui,
                                "Đang phủ sương",
                                palette.soft,
                                palette.soft_border,
                                palette.secondary,
                            );
                        }
                        widgets::badge_pill(
                            ui,
                            &format!("{fps:.1} FPS"),
                            theme::LIVE_BG,
                            theme::LIVE_BORDER,
                            palette.secondary,
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let probe_txt = if state.probe_busy {
                            "Đang dò độ phân giải…"
                        } else {
                            "Dò độ phân giải cam"
                        };
                        let enabled =
                            !state.is_running() && !state.probe_busy && !state.driver_busy;
                        let btn = egui::Button::new(
                            egui::RichText::new(probe_txt)
                                .color(if enabled { theme::INK } else { theme::SUBTLE })
                                .font(theme::body_font(12.0_f32)),
                        )
                        .fill(theme::SURFACE_RAISED)
                        .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                        .corner_radius(CornerRadius::same(7))
                        .min_size(egui::vec2(0.0_f32, 28.0_f32));
                        if ui.add_enabled(enabled, btn).clicked() {
                            state.start_format_probe();
                        }
                    });
                },
            );
        });
    });
}
