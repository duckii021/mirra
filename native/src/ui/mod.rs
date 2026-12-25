//! Native Rust Studio Console UI implemented with `eframe` (`wgpu`/DX12 backend) and `egui`.

mod fog_panel;
pub mod guides;
mod poses_panel;
pub mod state;
pub mod theme;
pub mod widgets;

use crate::app::{
    registry::{MODES, POSE_CATALOG},
    worker::WorkerAction,
};
use eframe::egui::{self, ColorImage, CornerRadius, Key, Stroke, TextureHandle, TextureOptions};
use serde_json::json;
use state::{ActiveTab, MirraUiState};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

pub struct MirraDesktopApp {
    state: MirraUiState,
    logo_tex: Option<TextureHandle>,
    pose_cache: poses_panel::PoseAssetsCache,
    minimized: Arc<AtomicBool>,
}

fn expand_card_bottom(ui: &mut egui::Ui, top_y: f32, target_h: f32) {
    let r = ui.min_rect();
    if r.bottom() < top_y + target_h {
        ui.expand_to_include_rect(egui::Rect::from_min_max(
            egui::pos2(r.left(), top_y),
            egui::pos2(r.right(), top_y + target_h),
        ));
    }
}

impl MirraDesktopApp {
    pub fn new(cc: &eframe::CreationContext<'_>, app_dir: PathBuf, initial_mode: &str) -> Self {
        theme::configure_style_and_fonts(&cc.egui_ctx);
        let mut state = MirraUiState::new(app_dir, initial_mode);
        let minimized = Arc::new(AtomicBool::new(false));
        let ctx_wake = cc.egui_ctx.clone();
        state.set_ui_hooks(
            Arc::new(move || ctx_wake.request_repaint()),
            minimized.clone(),
        );

        let logo_tex = theme::load_logo_rgba().map(|(w, h, rgba)| {
            let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx
                .load_texture("mirra-logo", image, TextureOptions::LINEAR)
        });

        Self {
            state,
            logo_tex,
            pose_cache: poses_panel::PoseAssetsCache::default(),
            minimized,
        }
    }

    fn render_sidebar(&mut self, ctx: &egui::Context) {
        let palette = theme::STUDIO_PALETTE;
        let running = self.state.is_running();
        let busy = running || self.state.driver_busy || self.state.probe_busy;
        let core_ok = self.state.cached_missing_runtime.is_none();

        egui::SidePanel::left("studio_rail")
            .exact_width(238.0_f32)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(theme::RAIL)
                    .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| {
                // Brand Identity (consistent neutral badge across all modes)
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.logo_tex {
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(egui::vec2(36.0_f32, 36.0_f32))
                                .corner_radius(CornerRadius::same(8)),
                        );
                    }
                    ui.add_space(4.0_f32);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0_f32;
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Mirra")
                                    .color(theme::INK)
                                    .font(theme::bold_font(20.0_f32)),
                            );
                            egui::Frame::NONE
                                .fill(theme::WELL)
                                .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(egui::Margin::symmetric(6, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "v{}",
                                            env!("CARGO_PKG_VERSION")
                                        ))
                                        .color(theme::MUTED)
                                        .font(theme::mono_font(10.5_f32)),
                                    );
                                });
                        });
                        ui.label(
                            egui::RichText::new("Camera Studio Console")
                                .color(theme::MUTED)
                                .font(theme::body_font(11.0_f32)),
                        );
                    });
                });

                ui.add_space(18.0_f32);
                ui.label(
                    egui::RichText::new("CHẾ ĐỘ HIỆU ỨNG")
                        .color(theme::SUBTLE)
                        .font(theme::bold_font(10.0_f32)),
                );
                ui.add_space(6.0_f32);

                let mut switch_to: Option<&'static str> = None;
                ui.add_enabled_ui(!running, |ui| {
                    ui.spacing_mut().item_spacing.y = 7.0_f32;
                    for mode in MODES {
                        let selected = self.state.selected_mode_id == mode.id;
                        let live = self.state.is_streaming() && selected;
                        if widgets::mode_tile(ui, mode, selected, live, palette).clicked() {
                            switch_to = Some(mode.id);
                        }
                    }
                });
                if let Some(id) = switch_to {
                    self.state.select_mode(id);
                }

                // Bottom System Health Card (text-only badges, zero extra status dots)
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    theme::well_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 6.0_f32;

                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), 26.0_f32),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().button_padding = egui::vec2(8.0_f32, 3.0_f32);
                                let (drv_txt, drv_bg, drv_bd, drv_fg) = if self
                                    .state
                                    .driver
                                    .installed
                                {
                                    (
                                        self.state.driver.device_name.unwrap_or("Driver sẵn sàng"),
                                        theme::ACCENT_SOFT,
                                        theme::ACCENT_BORDER,
                                        palette.secondary,
                                    )
                                } else {
                                    (
                                        "Chưa cài Driver",
                                        theme::SURFACE_RAISED,
                                        theme::HAIRLINE_STRONG,
                                        theme::BANNER_TEXT,
                                    )
                                };
                                widgets::badge_pill(ui, drv_txt, drv_bg, drv_bd, drv_fg);

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let (action_txt, install) = if self.state.driver.installed {
                                            ("Gỡ", false)
                                        } else {
                                            ("Cài", true)
                                        };
                                        let drv_btn = egui::Button::new(
                                            egui::RichText::new(action_txt)
                                                .color(if !busy {
                                                    theme::INK
                                                } else {
                                                    theme::SUBTLE
                                                })
                                                .font(theme::bold_font(11.0_f32)),
                                        )
                                        .fill(theme::SURFACE_RAISED)
                                        .stroke(Stroke::new(1.0_f32, theme::HAIRLINE_STRONG))
                                        .corner_radius(CornerRadius::same(7))
                                        .min_size(egui::vec2(36.0_f32, 26.0_f32));
                                        if ui.add_enabled(!busy, drv_btn).clicked() {
                                            self.state.start_driver_change(install);
                                        }
                                    },
                                );
                            },
                        );

                        ui.label(
                            egui::RichText::new(if core_ok {
                                "MirraCore · DX12"
                            } else {
                                "Thiếu runtime / model"
                            })
                            .color(if core_ok {
                                theme::MUTED
                            } else {
                                theme::BANNER_TEXT
                            })
                            .font(theme::mono_font(10.5_f32)),
                        );
                    });
                });
            });
    }

    fn render_top_strip(&mut self, ui: &mut egui::Ui, palette: theme::ModePalette) {
        let mode = self.state.current_mode();
        let streaming = self.state.is_streaming();
        let running = self.state.is_running();

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0_f32;
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(mode.name)
                            .color(theme::INK)
                            .font(theme::bold_font(23.0_f32)),
                    );
                    ui.add_space(4.0_f32);
                    if mode.supports_calibration {
                        if self.state.calibrated() {
                            widgets::badge_pill(
                                ui,
                                "Đã hiệu chỉnh",
                                palette.soft,
                                palette.soft_border,
                                palette.secondary,
                            );
                        } else {
                            widgets::badge_pill(
                                ui,
                                "Chưa hiệu chỉnh",
                                theme::WARN_BG,
                                theme::LOCK_BORDER,
                                theme::BANNER_TEXT,
                            );
                        }
                    }
                });
                ui.label(
                    egui::RichText::new(mode.tagline)
                        .color(theme::MUTED)
                        .font(theme::body_font(12.5_f32)),
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0_f32;

                if running {
                    let stop_btn = egui::Button::new(
                        egui::RichText::new("Dừng")
                            .color(theme::INK)
                            .font(theme::bold_font(12.5_f32)),
                    )
                    .fill(theme::DANGER)
                    .stroke(Stroke::new(1.0_f32, theme::DANGER_BORDER))
                    .corner_radius(CornerRadius::same(8))
                    .min_size(egui::vec2(68.0_f32, 34.0_f32));
                    if ui
                        .add(stop_btn)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.state.stop_worker();
                    }
                }

                if streaming {
                    if mode.supports_lock {
                        let lock_label = if self.state.locked {
                            "Mở khóa"
                        } else {
                            "Khóa"
                        };
                        if widgets::hotkey_button(
                            ui,
                            "L",
                            lock_label,
                            self.state.locked,
                            true,
                            theme::LOCK_AMBER,
                            theme::LOCK_BG,
                        )
                        .clicked()
                        {
                            self.state.send_command("lock");
                        }
                    }
                    if mode.shortcut_label.is_some() {
                        let enabled = self.state.shortcut_enabled();
                        let label = self.state.shortcut_text().replace(" (T)", "");
                        if widgets::hotkey_button(
                            ui,
                            "T",
                            &label,
                            self.state.shortcut_active,
                            enabled,
                            palette.accent,
                            palette.soft,
                        )
                        .clicked()
                        {
                            self.state.send_command("shortcut");
                        }
                    }
                    if mode.supports_calibration
                        && widgets::hotkey_button(
                            ui,
                            "c",
                            "Đo lại",
                            false,
                            true,
                            palette.accent,
                            palette.soft,
                        )
                        .clicked()
                    {
                        self.state.send_command("recalibrate");
                    }
                    if widgets::hotkey_button(
                        ui,
                        "d",
                        "HUD",
                        false,
                        true,
                        palette.accent,
                        palette.soft,
                    )
                    .clicked()
                    {
                        self.state.send_command("hud");
                    }
                }

                // Single active LIVE dot strictly while a camera worker is running; plain text when idle.
                match self.state.active_action {
                    Some(WorkerAction::Vcam | WorkerAction::Preview | WorkerAction::Calibrate) => {
                        widgets::live_pill(
                            ui,
                            &self.state.status,
                            palette.accent,
                            theme::LIVE_BG,
                            theme::LIVE_BORDER,
                            palette.secondary,
                        );
                    }
                    None => {
                        widgets::badge_pill(
                            ui,
                            &self.state.status,
                            theme::SURFACE,
                            theme::HAIRLINE,
                            theme::MUTED,
                        );
                    }
                }
            });
        });
    }

    fn render_tab_strip(&mut self, ui: &mut egui::Ui, palette: theme::ModePalette) {
        let supports_poses = self.state.supports_poses();
        let mode = self.state.current_mode();
        if !supports_poses && self.state.active_tab == ActiveTab::Poses {
            self.state.active_tab = ActiveTab::Studio;
        }

        theme::well_frame().show(ui, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 30.0_f32),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0_f32;
                    if widgets::segmented_tab(
                        ui,
                        "Studio",
                        None,
                        self.state.active_tab == ActiveTab::Studio,
                        palette,
                    )
                    .clicked()
                    {
                        self.state.active_tab = ActiveTab::Studio;
                    }

                    if supports_poses {
                        let count_str = POSE_CATALOG.len().to_string();
                        if widgets::segmented_tab(
                            ui,
                            "Biểu cảm",
                            Some(&count_str),
                            self.state.active_tab == ActiveTab::Poses,
                            palette,
                        )
                        .clicked()
                        {
                            self.state.active_tab = ActiveTab::Poses;
                        }
                    }

                    if widgets::segmented_tab(
                        ui,
                        "Hướng dẫn",
                        None,
                        self.state.active_tab == ActiveTab::Guide,
                        palette,
                    )
                    .clicked()
                    {
                        self.state.active_tab = ActiveTab::Guide;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if mode.assets_subdir.is_some() {
                            let assets_btn = egui::Button::new(
                                egui::RichText::new("Mở thư mục assets")
                                    .color(theme::MUTED)
                                    .font(theme::body_font(12.0_f32)),
                            )
                            .fill(theme::SURFACE)
                            .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                            .corner_radius(CornerRadius::same(7))
                            .min_size(egui::vec2(0.0_f32, 28.0_f32));
                            if ui
                                .add(assets_btn)
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.state.open_assets_folder();
                            }
                        }
                    });
                },
            );
        });
    }

    fn render_hero_launch_deck(&mut self, ui: &mut egui::Ui, palette: theme::ModePalette) {
        let mode = self.state.current_mode();
        let running = self.state.is_running();
        let probe_busy = self.state.probe_busy;
        let driver_busy = self.state.driver_busy;
        let missing = self.state.cached_missing_runtime.as_deref();
        let can_launch = !running && !probe_busy && !driver_busy && missing.is_none();

        if let Some(reason) = missing {
            egui::Frame::NONE
                .fill(theme::BANNER_BG)
                .stroke(Stroke::new(1.0_f32, theme::BANNER_BORDER))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(reason)
                            .color(theme::BANNER_TEXT)
                            .font(theme::body_font(12.5_f32)),
                    );
                });
            ui.add_space(8.0_f32);
        }

        theme::accent_card_frame(palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("ĐẦU RA & THIẾT BỊ CAMERA")
                        .color(palette.secondary)
                        .font(theme::bold_font(10.5_f32)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {}",
                            self.state.video_size,
                            if self.state.mirror {
                                "Lật gương"
                            } else {
                                "Ảnh gốc"
                            }
                        ))
                        .color(theme::MUTED)
                        .font(theme::mono_font(11.0_f32)),
                    );
                });
            });
            ui.add_space(8.0_f32);

            let cols = if mode.supports_calibration {
                3.0_f32
            } else {
                2.0_f32
            };
            let btn_w =
                ((ui.available_width() - 10.0_f32 * (cols - 1.0_f32)) / cols).max(160.0_f32);
            let is_vcam = self.state.active_action == Some(WorkerAction::Vcam);
            let is_preview = self.state.active_action == Some(WorkerAction::Preview);
            let mut next_action: Option<WorkerAction> = None;
            let mut stop_now = false;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0_f32;
                let vcam_tone = if is_vcam {
                    widgets::HeroTone::ActiveStop
                } else if can_launch {
                    widgets::HeroTone::Primary
                } else {
                    widgets::HeroTone::Disabled
                };
                if widgets::hero_button(
                    ui,
                    btn_w,
                    if is_vcam {
                        "Đang phát Camera Ảo"
                    } else {
                        "Bật Camera Ảo"
                    },
                    if is_vcam {
                        "Bấm để dừng phát ngay"
                    } else {
                        "Phát vào Zoom, Meet, Teams, Discord"
                    },
                    vcam_tone,
                    palette,
                )
                .clicked()
                {
                    if is_vcam {
                        stop_now = true;
                    } else {
                        next_action = Some(WorkerAction::Vcam);
                    }
                }

                let preview_tone = if is_preview {
                    widgets::HeroTone::ActiveStop
                } else if can_launch {
                    widgets::HeroTone::Secondary
                } else {
                    widgets::HeroTone::Disabled
                };
                if widgets::hero_button(
                    ui,
                    btn_w,
                    if is_preview {
                        "Đang chạy Preview"
                    } else {
                        "Xem trước (Preview)"
                    },
                    if is_preview {
                        "Bấm để dừng cửa sổ xem trước"
                    } else {
                        "Thử hiệu ứng trực tiếp trên màn hình"
                    },
                    preview_tone,
                    palette,
                )
                .clicked()
                {
                    if is_preview {
                        stop_now = true;
                    } else {
                        next_action = Some(WorkerAction::Preview);
                    }
                }

                let cal_tone = if can_launch {
                    widgets::HeroTone::Secondary
                } else {
                    widgets::HeroTone::Disabled
                };
                if mode.supports_calibration
                    && widgets::hero_button(
                        ui,
                        btn_w,
                        "Hiệu chỉnh (7s)",
                        if self.state.calibrated() {
                            "Đã lưu — bấm để đo lại ngưỡng mặt"
                        } else {
                            "Nhìn thẳng webcam 7 giây để hiệu chỉnh"
                        },
                        cal_tone,
                        palette,
                    )
                    .clicked()
                {
                    next_action = Some(WorkerAction::Calibrate);
                }
            });

            if stop_now {
                self.state.stop_worker();
            } else if let Some(action) = next_action {
                self.state.request_action(action);
            }

            ui.add_space(10.0_f32);

            // Integrated Camera Hardware Strip — single aligned horizontal row
            theme::well_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), 30.0_f32),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().interact_size.y = 28.0_f32;
                        ui.spacing_mut().item_spacing.x = 8.0_f32;

                        ui.label(
                            egui::RichText::new("Webcam")
                                .color(theme::MUTED)
                                .font(theme::body_font(12.0_f32)),
                        );
                        let selected_cam_label = self
                            .state
                            .cameras
                            .iter()
                            .find(|c| c.index == self.state.camera_index)
                            .map_or_else(
                                || self.state.camera_index.to_string(),
                                |c| c.label.clone(),
                            );
                        ui.add_enabled_ui(!running && !probe_busy, |ui| {
                            egui::ComboBox::from_id_salt("camera_picker")
                                .selected_text(selected_cam_label)
                                .width(168.0_f32)
                                .show_ui(ui, |ui| {
                                    let choices = self.state.cameras.clone();
                                    for cam in choices {
                                        if ui
                                            .selectable_value(
                                                &mut self.state.camera_index,
                                                cam.index,
                                                &cam.label,
                                            )
                                            .clicked()
                                            && !cam.formats.is_empty()
                                        {
                                            self.state.video_sizes = cam.formats;
                                            if !self
                                                .state
                                                .video_sizes
                                                .contains(&self.state.video_size)
                                            {
                                                self.state.video_size =
                                                    self.state.video_sizes[0].clone();
                                            }
                                        }
                                    }
                                });
                        });

                        let probe_txt = if probe_busy {
                            "Đang dò…"
                        } else {
                            "Tìm Cam"
                        };
                        let probe_btn = egui::Button::new(
                            egui::RichText::new(probe_txt)
                                .color(if !running && !probe_busy && !driver_busy {
                                    theme::INK
                                } else {
                                    theme::SUBTLE
                                })
                                .font(theme::body_font(12.0_f32)),
                        )
                        .fill(theme::SURFACE_RAISED)
                        .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                        .corner_radius(CornerRadius::same(7))
                        .min_size(egui::vec2(72.0_f32, 28.0_f32));
                        if ui
                            .add_enabled(!running && !probe_busy && !driver_busy, probe_btn)
                            .clicked()
                        {
                            self.state.start_camera_probe();
                        }

                        // Subtle vertical hairline divider
                        let (div_rect, _) = ui.allocate_exact_size(
                            egui::vec2(8.0_f32, 18.0_f32),
                            egui::Sense::hover(),
                        );
                        ui.painter().line_segment(
                            [
                                egui::pos2(div_rect.center().x, div_rect.top()),
                                egui::pos2(div_rect.center().x, div_rect.bottom()),
                            ],
                            Stroke::new(1.0_f32, theme::HAIRLINE_STRONG),
                        );

                        ui.label(
                            egui::RichText::new("Độ phân giải")
                                .color(theme::MUTED)
                                .font(theme::body_font(12.0_f32)),
                        );
                        ui.add_enabled_ui(!running && !probe_busy, |ui| {
                            egui::ComboBox::from_id_salt("size_picker")
                                .selected_text(&self.state.video_size)
                                .width(104.0_f32)
                                .show_ui(ui, |ui| {
                                    let sizes = self.state.video_sizes.clone();
                                    for sz in sizes {
                                        ui.selectable_value(
                                            &mut self.state.video_size,
                                            sz.clone(),
                                            sz,
                                        );
                                    }
                                });
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0_f32;
                            ui.add_enabled_ui(!running, |ui| {
                                widgets::toggle_switch(ui, &mut self.state.mirror, palette.accent);
                                ui.label(
                                    egui::RichText::new("Lật gương")
                                        .color(theme::INK)
                                        .font(theme::body_font(12.0_f32)),
                                );
                            });
                        });
                    },
                );
            });
        });
    }

    fn render_mode_live_stage(&mut self, ui: &mut egui::Ui, palette: theme::ModePalette) {
        match self.state.selected_mode_id.as_str() {
            "fog_mirror" => {
                fog_panel::render(ui, &mut self.state);
            }
            "reaction" => {
                self.render_reaction_stage(ui, palette);
            }
            _ => {
                self.render_festive_stage(ui, palette);
            }
        }
    }

    fn render_reaction_stage(&mut self, ui: &mut egui::Ui, palette: theme::ModePalette) {
        let streaming = self.state.is_streaming();
        let featured_ids = ["cinema", "heart_hands", "shrug", "prayer"];
        let featured: Vec<_> = POSE_CATALOG
            .iter()
            .filter(|p| featured_ids.contains(&p.id))
            .collect();
        let mut test_pose: Option<&'static str> = None;
        let mut open_all_poses = false;

        let h_id = ui.make_persistent_id("reaction_stage_h");
        let target_h = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(h_id))
            .unwrap_or(140.0_f32);
        let mut max_natural_h: f32 = 0.0_f32;

        ui.columns(2, |cols| {
            // Left card: Quick trigger 2x2 grid
            theme::card_frame().show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                let top_y = ui.cursor().top();

                ui.label(
                    egui::RichText::new("THỬ NHANH MEME NỔI BẬT")
                        .color(palette.secondary)
                        .font(theme::bold_font(10.5_f32)),
                );
                ui.add_space(2.0_f32);
                ui.label(
                    egui::RichText::new(if streaming {
                        "Bấm để kích hoạt meme 2 giây trên stream hiện tại."
                    } else {
                        "Bật Preview hoặc Camera Ảo để thử nhanh bằng 1 click."
                    })
                    .color(theme::MUTED)
                    .font(theme::body_font(12.0_f32)),
                );
                ui.add_space(10.0_f32);

                for row in featured.chunks(2) {
                    ui.columns(2, |c| {
                        for (i, pose) in row.iter().enumerate() {
                            let btn_w = c[i].available_width();
                            if widgets::hotkey_button_fill(
                                &mut c[i],
                                btn_w,
                                pose.key,
                                pose.title,
                                false,
                                streaming,
                                (palette.accent, palette.soft),
                            )
                            .clicked()
                            {
                                test_pose = Some(pose.id);
                            }
                        }
                    });
                    ui.add_space(6.0_f32);
                }

                ui.add_space(4.0_f32);
                let all_btn = egui::Button::new(
                    egui::RichText::new(format!("Mở toàn bộ {} biểu cảm →", POSE_CATALOG.len()))
                        .color(palette.secondary)
                        .font(theme::bold_font(12.5_f32)),
                )
                .fill(palette.soft)
                .stroke(Stroke::new(1.0_f32, palette.soft_border))
                .corner_radius(CornerRadius::same(8))
                .min_size(egui::vec2(ui.available_width(), 32.0_f32));
                if ui
                    .add(all_btn)
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    open_all_poses = true;
                }

                let natural_h = (ui.min_rect().bottom() - top_y).max(0.0_f32);
                max_natural_h = max_natural_h.max(natural_h);
                expand_card_bottom(ui, top_y, target_h);
            });

            // Right card: Calibration & custom assets
            theme::card_frame().show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                let top_y = ui.cursor().top();

                ui.label(
                    egui::RichText::new("NHẬN DIỆN & TÙY BIẾN")
                        .color(palette.secondary)
                        .font(theme::bold_font(10.5_f32)),
                );
                ui.add_space(2.0_f32);
                ui.label(
                    egui::RichText::new(
                        "Giữ nét mặt bình thường khi hiệu chỉnh 7s để tránh kích hoạt nhầm meme. Thay ảnh hoặc GIF cùng tên trong assets/reaction/ để cá nhân hóa.",
                    )
                    .color(theme::MUTED)
                    .font(theme::body_font(12.5_f32)),
                );
                ui.add_space(12.0_f32);

                let (note, pill_bg, pill_bd, pill_fg) = if self.state.calibrated() {
                    (
                        "Đã lưu calibration_reaction.json",
                        palette.soft,
                        palette.soft_border,
                        palette.secondary,
                    )
                } else {
                    (
                        "Chưa có calibration_reaction.json",
                        theme::WARN_BG,
                        theme::LOCK_BORDER,
                        theme::BANNER_TEXT,
                    )
                };
                widgets::badge_pill(ui, note, pill_bg, pill_bd, pill_fg);

                let natural_h = (ui.min_rect().bottom() - top_y).max(0.0_f32);
                max_natural_h = max_natural_h.max(natural_h);
                expand_card_bottom(ui, top_y, target_h);
            });
        });

        if max_natural_h > 0.0_f32 && (max_natural_h - target_h).abs() > 0.5_f32 {
            ui.ctx().data_mut(|d| d.insert_temp(h_id, max_natural_h));
            ui.ctx().request_repaint();
        }

        if let Some(id) = test_pose {
            self.state.send_command(&format!("test:{id}"));
        }
        if open_all_poses {
            self.state.active_tab = ActiveTab::Poses;
        }
    }

    fn render_festive_stage(&mut self, ui: &mut egui::Ui, palette: theme::ModePalette) {
        let mode = self.state.current_mode();
        let streaming = self.state.is_streaming();
        let is_tree = mode.id == "christmas_tree";

        let h_id = ui.make_persistent_id(("festive_stage_h", mode.id));
        let target_h = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(h_id))
            .unwrap_or(140.0_f32);
        let mut max_natural_h: f32 = 0.0_f32;

        ui.columns(2, |cols| {
            // Left card: 3 full-width flush stacked shortcut buttons
            theme::card_frame().show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                let top_y = ui.cursor().top();

                ui.label(
                    egui::RichText::new("ĐIỀU KHIỂN TRỰC TIẾP")
                        .color(palette.secondary)
                        .font(theme::bold_font(10.5_f32)),
                );
                ui.add_space(2.0_f32);
                ui.label(
                    egui::RichText::new(if is_tree {
                        "Điều chỉnh đèn cây thông và khóa trạng thái hiệu ứng ngay cả khi không bấm phím trên cửa sổ Preview."
                    } else {
                        "Kích hoạt mặt trời làm tan người tuyết hoặc khóa nguyên trạng thái hiện tại."
                    })
                    .color(theme::MUTED)
                    .font(theme::body_font(12.5_f32)),
                );
                ui.add_space(10.0_f32);

                let full_w = ui.available_width();
                if mode.shortcut_label.is_some() {
                    let label = self.state.shortcut_text().replace(" (T)", "");
                    if widgets::hotkey_button_fill(
                        ui,
                        full_w,
                        "T",
                        &label,
                        self.state.shortcut_active,
                        self.state.shortcut_enabled(),
                        (palette.accent, palette.soft),
                    )
                    .clicked()
                    {
                        self.state.send_command("shortcut");
                    }
                    ui.add_space(6.0_f32);
                }
                if widgets::hotkey_button_fill(
                    ui,
                    full_w,
                    "L",
                    if self.state.locked {
                        "Mở khóa trạng thái"
                    } else {
                        "Khóa trạng thái"
                    },
                    self.state.locked,
                    streaming,
                    (theme::LOCK_AMBER, theme::LOCK_BG),
                )
                .clicked()
                {
                    self.state.send_command("lock");
                }
                ui.add_space(6.0_f32);
                if widgets::hotkey_button_fill(
                    ui,
                    full_w,
                    "d",
                    "Bật / Tắt HUD",
                    false,
                    streaming,
                    (palette.accent, palette.soft),
                )
                .clicked()
                {
                    self.state.send_command("hud");
                }

                let natural_h = (ui.min_rect().bottom() - top_y).max(0.0_f32);
                max_natural_h = max_natural_h.max(natural_h);
                expand_card_bottom(ui, top_y, target_h);
            });

            // Right card: Concise gesture tips + text-only state pill
            theme::card_frame().show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                let top_y = ui.cursor().top();

                ui.label(
                    egui::RichText::new("TƯƠNG TÁC CỬ CHỈ")
                        .color(palette.secondary)
                        .font(theme::bold_font(10.5_f32)),
                );
                ui.add_space(2.0_f32);
                ui.label(
                    egui::RichText::new(if is_tree {
                        "Chạm nút Tắt/Bật đèn hoặc dùng phím T để chuyển chế độ sáng. Khi khóa (L), toàn bộ hiệu ứng và bóng đèn giữ nguyên nhịp nhấp nháy hiện tại."
                    } else {
                        "Đưa tay chạm các bông tuyết rơi để gom thành người tuyết, hoặc chạm mặt trời / bấm T để làm tan dần."
                    })
                    .color(theme::MUTED)
                    .font(theme::body_font(12.5_f32)),
                );
                ui.add_space(12.0_f32);

                if self.state.locked {
                    widgets::badge_pill(
                        ui,
                        "Đang khóa nguyên trạng thái (L)",
                        theme::LOCK_BG,
                        theme::LOCK_BORDER,
                        theme::BANNER_TEXT,
                    );
                } else {
                    widgets::badge_pill(
                        ui,
                        "MirraCore 30 FPS",
                        theme::WELL,
                        theme::HAIRLINE,
                        palette.secondary,
                    );
                }

                let natural_h = (ui.min_rect().bottom() - top_y).max(0.0_f32);
                max_natural_h = max_natural_h.max(natural_h);
                expand_card_bottom(ui, top_y, target_h);
            });
        });

        if max_natural_h > 0.0_f32 && (max_natural_h - target_h).abs() > 0.5_f32 {
            ui.ctx().data_mut(|d| d.insert_temp(h_id, max_natural_h));
            ui.ctx().request_repaint();
        }
    }

    fn render_studio_tab(&mut self, ui: &mut egui::Ui, palette: theme::ModePalette) {
        egui::ScrollArea::vertical()
            .id_salt("studio_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.render_hero_launch_deck(ui, palette);
                ui.add_space(10.0_f32);
                self.render_mode_live_stage(ui, palette);
                ui.add_space(6.0_f32);
            });
    }

    fn render_guide_tab(&mut self, ui: &mut egui::Ui, palette: theme::ModePalette) {
        let driver_busy = self.state.is_running() || self.state.driver_busy;
        let mut driver_req: Option<bool> = None;
        let cards = guides::guides_for(&self.state.selected_mode_id);

        egui::ScrollArea::vertical()
            .id_salt("guide_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (row_idx, pair) in cards.chunks(2).enumerate() {
                    let row_h_id = ui.make_persistent_id((
                        "guide_row_h",
                        self.state.selected_mode_id.as_str(),
                        row_idx,
                    ));
                    let target_h = ui
                        .ctx()
                        .data(|d| d.get_temp::<f32>(row_h_id))
                        .unwrap_or(96.0_f32);
                    let mut max_natural_h: f32 = 0.0_f32;

                    ui.columns(2, |cols| {
                        for (col_idx, card) in pair.iter().enumerate() {
                            let step_num = row_idx * 2 + col_idx + 1;
                            theme::card_frame().show(&mut cols[col_idx], |ui| {
                                ui.set_width(ui.available_width());
                                let top_y = ui.cursor().top();

                                ui.label(
                                    egui::RichText::new(format!("{step_num:02}"))
                                        .color(palette.secondary)
                                        .font(theme::mono_font(11.0_f32)),
                                );
                                ui.label(
                                    egui::RichText::new(card.title)
                                        .color(theme::INK)
                                        .font(theme::bold_font(14.5_f32)),
                                );
                                ui.add_space(4.0_f32);
                                ui.label(
                                    egui::RichText::new(card.body)
                                        .color(theme::MUTED)
                                        .font(theme::body_font(12.5_f32)),
                                );

                                if step_num == 1 {
                                    ui.add_space(8.0_f32);
                                    ui.horizontal(|ui| {
                                        let install_btn = egui::Button::new(
                                            egui::RichText::new("Cài Driver")
                                                .color(palette.on_accent)
                                                .font(theme::bold_font(12.0_f32)),
                                        )
                                        .fill(palette.accent)
                                        .corner_radius(CornerRadius::same(7));
                                        if ui.add_enabled(!driver_busy, install_btn).clicked() {
                                            driver_req = Some(true);
                                        }

                                        let uninstall_btn = egui::Button::new(
                                            egui::RichText::new("Gỡ Driver")
                                                .color(theme::INK)
                                                .font(theme::body_font(12.0_f32)),
                                        )
                                        .fill(theme::SURFACE_RAISED)
                                        .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                                        .corner_radius(CornerRadius::same(7));
                                        if ui.add_enabled(!driver_busy, uninstall_btn).clicked() {
                                            driver_req = Some(false);
                                        }
                                    });
                                }

                                let natural_h = (ui.min_rect().bottom() - top_y).max(0.0_f32);
                                max_natural_h = max_natural_h.max(natural_h);
                                expand_card_bottom(ui, top_y, target_h);
                            });
                        }
                    });

                    if max_natural_h > 0.0_f32 && (max_natural_h - target_h).abs() > 0.5_f32 {
                        ui.ctx()
                            .data_mut(|d| d.insert_temp(row_h_id, max_natural_h));
                        ui.ctx().request_repaint();
                    }
                    ui.add_space(10.0_f32);
                }
            });

        if let Some(install) = driver_req {
            self.state.start_driver_change(install);
        }
    }

    fn render_logs_drawer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let count = self.state.logs.len();
        let last_preview = self
            .state
            .logs
            .last()
            .map(|s| {
                let single = s.replace(['\r', '\n'], " ");
                if single.chars().count() > 74 {
                    let cut: String = single.chars().take(74).collect();
                    format!("{cut}…")
                } else {
                    single
                }
            })
            .unwrap_or_default();

        egui::Frame::NONE
            .fill(theme::SURFACE)
            .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(12, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), 26.0_f32),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0_f32;
                        ui.spacing_mut().button_padding = egui::vec2(9.0_f32, 3.0_f32);

                        ui.label(
                            egui::RichText::new(format!("Nhật ký ({count})"))
                                .color(theme::INK)
                                .font(theme::bold_font(12.0_f32)),
                        );

                        if self.state.has_unread_error {
                            widgets::badge_pill(
                                ui,
                                "Có lỗi",
                                theme::DANGER_BG,
                                theme::DANGER_BORDER,
                                theme::DANGER,
                            );
                        }

                        if !self.state.logs_open && !last_preview.is_empty() {
                            ui.label(
                                egui::RichText::new(format!("·  {last_preview}"))
                                    .color(theme::MUTED)
                                    .font(theme::body_font(12.0_f32)),
                            );
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let toggle_txt = if self.state.logs_open {
                                "Thu gọn ▼"
                            } else {
                                "Mở rộng ▲"
                            };
                            let toggle_btn = egui::Button::new(
                                egui::RichText::new(toggle_txt)
                                    .color(theme::INK)
                                    .font(theme::bold_font(11.5_f32)),
                            )
                            .fill(theme::SURFACE_RAISED)
                            .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                            .corner_radius(CornerRadius::same(7))
                            .min_size(egui::vec2(0.0_f32, 26.0_f32));
                            if ui
                                .add(toggle_btn)
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.state.set_logs_open(!self.state.logs_open);
                            }

                            if self.state.logs_open {
                                let clear_btn = egui::Button::new(
                                    egui::RichText::new("Xóa")
                                        .color(theme::MUTED)
                                        .font(theme::body_font(11.5_f32)),
                                )
                                .fill(theme::WELL)
                                .corner_radius(CornerRadius::same(7))
                                .min_size(egui::vec2(0.0_f32, 26.0_f32));
                                if ui.add(clear_btn).clicked() {
                                    self.state.logs.clear();
                                }

                                let copy_btn = egui::Button::new(
                                    egui::RichText::new("Sao chép")
                                        .color(theme::INK)
                                        .font(theme::body_font(11.5_f32)),
                                )
                                .fill(theme::WELL)
                                .corner_radius(CornerRadius::same(7))
                                .min_size(egui::vec2(0.0_f32, 26.0_f32));
                                if ui.add(copy_btn).clicked() {
                                    ctx.copy_text(self.state.logs.join("\n"));
                                }
                            }
                        });
                    },
                );

                if self.state.logs_open {
                    ui.add_space(6.0_f32);
                    theme::well_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .id_salt("logs_scroll")
                            .max_height(106.0_f32)
                            .stick_to_bottom(true)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let joined = self.state.logs.join("\n");
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(joined)
                                            .color(theme::MUTED)
                                            .font(theme::mono_font(11.5_f32)),
                                    )
                                    .selectable(true),
                                );
                            });
                    });
                }
            });
    }

    fn render_modals(&mut self, ctx: &egui::Context, palette: theme::ModePalette) {
        if let Some(pending) = self.state.pending_calibration_action {
            let mut close = false;
            egui::Window::new("Chưa hiệu chỉnh khuôn mặt")
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0_f32, 0.0_f32))
                .collapsible(false)
                .resizable(false)
                .max_width(440.0_f32)
                .show(ctx, |ui| {
                    ui.label(
                        egui::RichText::new(
                            "Chế độ này chưa được hiệu chỉnh. Hiệu chỉnh 7 giây giúp nhận diện chuẩn với gương mặt bạn hơn. Bạn muốn hiệu chỉnh ngay hay tiếp tục luôn?",
                        )
                        .color(theme::MUTED)
                        .font(theme::body_font(12.5_f32)),
                    );
                    ui.add_space(12.0_f32);
                    ui.horizontal(|ui| {
                        let cal_btn = egui::Button::new(
                            egui::RichText::new("Hiệu chỉnh (7s)")
                                .color(theme::BG)
                                .font(theme::bold_font(12.5_f32)),
                        )
                        .fill(theme::WARN)
                        .corner_radius(CornerRadius::same(7));
                        if ui.add(cal_btn).clicked() {
                            self.state.pending_calibration_action = None;
                            self.state.start_action(WorkerAction::Calibrate);
                        }

                        if ui.add(theme::accent_button("Tiếp tục", palette)).clicked() {
                            let _ = pending;
                            self.state.skip_calibration_and_start();
                        }

                        let cancel_btn = egui::Button::new(
                            egui::RichText::new("Hủy")
                                .color(theme::MUTED)
                                .font(theme::body_font(12.5_f32)),
                        )
                        .fill(theme::SURFACE_RAISED)
                        .corner_radius(CornerRadius::same(7));
                        if ui.add(cancel_btn).clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.state.pending_calibration_action = None;
            }
        }

        if let Some(msg) = self.state.error_modal.clone() {
            let mut close = false;
            egui::Window::new("Không thể thực hiện thao tác")
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0_f32, 0.0_f32))
                .collapsible(false)
                .resizable(false)
                .max_width(480.0_f32)
                .show(ctx, |ui| {
                    ui.label(
                        egui::RichText::new(msg)
                            .color(theme::INK)
                            .font(theme::body_font(12.5_f32)),
                    );
                    ui.add_space(12.0_f32);
                    if ui.add(theme::accent_button("Đã hiểu", palette)).clicked() {
                        close = true;
                    }
                });
            if close {
                self.state.error_modal = None;
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context, search_focused: bool) {
        if search_focused
            || self.state.pending_calibration_action.is_some()
            || self.state.error_modal.is_some()
        {
            return;
        }
        let streaming = self.state.is_streaming();
        if !streaming {
            return;
        }
        let mode = self.state.current_mode();
        let (d, l, t, z) = ctx.input(|i| {
            let no_mods = !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.command;
            (
                no_mods && i.key_pressed(Key::D),
                no_mods && i.key_pressed(Key::L),
                no_mods && i.key_pressed(Key::T),
                no_mods && i.key_pressed(Key::Z),
            )
        });
        if d {
            self.state.send_command("hud");
        }
        if l && mode.supports_lock {
            self.state.send_command("lock");
        }
        if t && self.state.shortcut_enabled() {
            self.state.send_command("shortcut");
        }
        if z && self.state.selected_mode_id == "fog_mirror"
            && self.state.worker_ready
            && self.state.fog_telemetry["canUndo"] == true
        {
            self.state.send_fog_command("undo", json!({}));
        }
    }
}

impl eframe::App for MirraDesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let minimized = ctx.input(|i| i.viewport().minimized == Some(true));
        self.minimized.store(minimized, Ordering::Relaxed);
        self.state.poll_background_and_worker();
        if self.state.supports_poses() {
            self.pose_cache.poll_loaded(ctx);
        } else {
            self.pose_cache.clear();
        }

        if !ctx.input(|i| i.focused) && self.state.fog_hold_active {
            self.state.fog_hold_active = false;
            self.state
                .send_fog_command("fog_hold", json!({"active": false}));
        }

        let palette = theme::STUDIO_PALETTE;
        self.render_sidebar(ctx);

        let mut search_focused = false;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| {
                self.render_top_strip(ui, palette);
                ui.add_space(10.0_f32);
                self.render_tab_strip(ui, palette);
                ui.add_space(10.0_f32);

                let drawer_reserve = if self.state.logs_open {
                    168.0_f32
                } else {
                    44.0_f32
                };
                let middle_h = (ui.available_height() - drawer_reserve).max(200.0_f32);
                ui.allocate_ui(egui::vec2(ui.available_width(), middle_h), |ui| match self
                    .state
                    .active_tab
                {
                    ActiveTab::Poses if self.state.supports_poses() => {
                        search_focused =
                            poses_panel::render(ui, ctx, &mut self.state, &mut self.pose_cache);
                    }
                    ActiveTab::Guide => {
                        self.render_guide_tab(ui, palette);
                    }
                    _ => {
                        self.render_studio_tab(ui, palette);
                    }
                });

                ui.add_space(8.0_f32);
                self.render_logs_drawer(ui, ctx);
            });

        self.handle_shortcuts(ctx, search_focused);
        self.render_modals(ctx, palette);

        if let Some(delay) = self.state.next_repaint_delay(minimized) {
            ctx.request_repaint_after(delay);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.state.shutdown();
    }
}

fn build_viewport() -> egui::ViewportBuilder {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1200.0_f32, 800.0_f32])
        .with_min_inner_size([1020.0_f32, 680.0_f32])
        .with_title("Mirra");
    if let Some(icon) = theme::load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    viewport
}

fn run_wgpu_gui(app_dir: PathBuf, initial_mode: String) -> anyhow::Result<()> {
    let shared_wgpu: Arc<Mutex<Option<(eframe::wgpu::Device, eframe::wgpu::Queue)>>> =
        Arc::new(Mutex::new(None));
    let shared_on_err = shared_wgpu.clone();
    let shared_init = shared_wgpu;

    let wgpu_options = eframe::egui_wgpu::WgpuConfiguration {
        present_mode: eframe::wgpu::PresentMode::AutoVsync,
        desired_maximum_frame_latency: Some(1),
        wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(
            eframe::egui_wgpu::WgpuSetupCreateNew {
                instance_descriptor: eframe::wgpu::InstanceDescriptor {
                    backends: eframe::wgpu::Backends::DX12,
                    ..Default::default()
                },
                power_preference: eframe::wgpu::PowerPreference::LowPower,
                device_descriptor: Arc::new(|_adapter| eframe::wgpu::DeviceDescriptor {
                    label: Some("Mirra UI wgpu device"),
                    required_features: eframe::wgpu::Features::default(),
                    required_limits: eframe::wgpu::Limits {
                        max_texture_dimension_2d: 8192,
                        ..eframe::wgpu::Limits::default()
                    },
                    memory_hints: eframe::wgpu::MemoryHints::MemoryUsage,
                }),
                ..Default::default()
            },
        ),
        on_surface_error: Arc::new(move |err| {
            // Flush pending_writes staging buffers in wgpu-core 24 / egui-wgpu 0.31.1
            // when get_current_texture() fails while minimized (fixes emilk/egui#7434).
            if let Ok(guard) = shared_on_err.lock() {
                if let Some((device, queue)) = guard.as_ref() {
                    queue.submit(std::iter::empty());
                    let _ = device.poll(eframe::wgpu::Maintain::Poll);
                }
            }
            if err == eframe::wgpu::SurfaceError::Outdated {
                eframe::egui_wgpu::SurfaceErrorAction::SkipFrame
            } else {
                eframe::egui_wgpu::SurfaceErrorAction::RecreateSurface
            }
        }),
    };

    let options = eframe::NativeOptions {
        viewport: build_viewport(),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options,
        run_and_return: true,
        ..Default::default()
    };
    eframe::run_native(
        "Mirra",
        options,
        Box::new(move |cc| {
            if let Some(rs) = &cc.wgpu_render_state {
                if let Ok(mut guard) = shared_init.lock() {
                    *guard = Some((rs.device.clone(), rs.queue.clone()));
                }
            }
            Ok(Box::new(MirraDesktopApp::new(cc, app_dir, &initial_mode)))
        }),
    )
    .map_err(|e| anyhow::anyhow!("Failed to launch Mirra GUI (wgpu): {e}"))
}

/// Launch the standalone Rust desktop window (Glow/OpenGL primary with DX12 `wgpu` fallback).
pub fn run_gui(app_dir: PathBuf, initial_mode: &str) -> anyhow::Result<()> {
    let initial = initial_mode.to_owned();
    let force_wgpu = std::env::var("MIRRA_UI_RENDERER")
        .ok()
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("wgpu"));
    if force_wgpu {
        return run_wgpu_gui(app_dir, initial);
    }

    let glow_app_dir = app_dir.clone();
    let glow_initial = initial.clone();
    let options = eframe::NativeOptions {
        viewport: build_viewport(),
        renderer: eframe::Renderer::Glow,
        run_and_return: true,
        ..Default::default()
    };
    match eframe::run_native(
        "Mirra",
        options,
        Box::new(move |cc| {
            Ok(Box::new(MirraDesktopApp::new(
                cc,
                glow_app_dir,
                &glow_initial,
            )))
        }),
    ) {
        Ok(()) => Ok(()),
        Err(glow_err) => {
            eprintln!("Glow UI renderer unavailable ({glow_err}); falling back to wgpu DX12.");
            run_wgpu_gui(app_dir, initial)
        }
    }
}
