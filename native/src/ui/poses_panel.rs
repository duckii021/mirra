//! Reaction pose catalog tab with background async thumbnail decoding and flush 2-column cards.

use super::{state::MirraUiState, theme, widgets};
use crate::app::registry::POSE_CATALOG;
use eframe::egui::{self, ColorImage, CornerRadius, Stroke, TextureHandle, TextureOptions};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    thread,
};

#[derive(Default)]
pub struct PoseAssetsCache {
    textures: HashMap<String, Option<TextureHandle>>,
    epoch: u64,
    loading_epoch: Option<u64>,
    rx: Option<Receiver<(u64, String, Option<ColorImage>)>>,
}

impl PoseAssetsCache {
    /// Spawn a background worker once per `asset_epoch` to decode and thumbnail all 14 assets.
    pub fn ensure_loading(&mut self, state: &MirraUiState, ctx: &egui::Context) {
        if self.epoch != state.asset_epoch {
            self.textures.clear();
            self.epoch = state.asset_epoch;
            self.loading_epoch = None;
            self.rx = None;
        }
        if self.loading_epoch == Some(self.epoch) {
            return;
        }
        self.loading_epoch = Some(self.epoch);
        let epoch = self.epoch;
        let items: Vec<(String, Option<PathBuf>)> = POSE_CATALOG
            .iter()
            .map(|p| (p.id.to_owned(), state.reaction_asset_path(p.id)))
            .collect();

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx_clone = ctx.clone();

        thread::spawn(move || {
            for (pose_id, maybe_path) in items {
                let decoded = maybe_path
                    .and_then(|path| image::open(path).ok())
                    .map(|img| {
                        let thumb = img.thumbnail(128, 128).into_rgba8();
                        let (w, h) = (thumb.width() as usize, thumb.height() as usize);
                        ColorImage::from_rgba_unmultiplied([w, h], &thumb)
                    });
                if tx.send((epoch, pose_id, decoded)).is_err() {
                    break;
                }
                ctx_clone.request_repaint();
            }
        });
    }

    /// Non-blocking poll to upload decoded thumbnails onto GPU textures.
    pub fn poll_loaded(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else {
            return;
        };
        let mut exhausted = false;
        loop {
            match rx.try_recv() {
                Ok((epoch, pose_id, maybe_img)) => {
                    if epoch == self.epoch {
                        let tex = maybe_img.map(|img| {
                            ctx.load_texture(format!("pose-{pose_id}"), img, TextureOptions::LINEAR)
                        });
                        self.textures.insert(pose_id, tex);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    exhausted = true;
                    break;
                }
            }
        }
        if exhausted {
            self.rx = None;
        }
    }

    fn get_loaded(&self, pose_id: &str) -> Option<&TextureHandle> {
        self.textures.get(pose_id).and_then(Option::as_ref)
    }

    pub fn clear(&mut self) {
        self.textures.clear();
        self.loading_epoch = None;
        self.rx = None;
    }
}

/// Render Reaction's 14 poses tab and return `true` if the search input currently has focus.
pub fn render(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    state: &mut MirraUiState,
    cache: &mut PoseAssetsCache,
) -> bool {
    cache.ensure_loading(state, ctx);
    cache.poll_loaded(ctx);

    let palette = theme::STUDIO_PALETTE;
    let mut search_focused = false;
    let categories = state.pose_categories();
    let visible = state.visible_poses();
    let count = visible.len();

    theme::well_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 30.0_f32),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().interact_size.y = 28.0_f32;
                ui.spacing_mut().item_spacing.x = 8.0_f32;

                egui::ComboBox::from_id_salt("pose_category_combo")
                    .selected_text(&state.category)
                    .width(146.0_f32)
                    .show_ui(ui, |ui| {
                        for cat in categories {
                            ui.selectable_value(&mut state.category, cat.to_owned(), cat);
                        }
                    });

                let count_label = format!("{count} biểu cảm");
                let badge_w = ui.fonts(|f| {
                    f.layout_no_wrap(count_label.clone(), theme::bold_font(11.5_f32), theme::INK)
                        .size()
                        .x
                }) + 18.0_f32;
                let refresh_w = 96.0_f32;
                let right_cluster_w = refresh_w + 8.0_f32 + badge_w + 8.0_f32;
                let search_w = (ui.available_width() - right_cluster_w).max(140.0_f32);

                let search_edit = egui::TextEdit::singleline(&mut state.search)
                    .hint_text("Tìm tên hoặc cách làm…")
                    .font(theme::body_font(12.5_f32))
                    .vertical_align(egui::Align::Center)
                    .margin(egui::Margin::symmetric(10, 5));
                let search_resp = ui.add_sized([search_w, 28.0_f32], search_edit);
                search_focused = search_resp.has_focus();

                let refresh_btn = egui::Button::new(
                    egui::RichText::new("Làm mới ảnh")
                        .color(theme::INK)
                        .font(theme::body_font(12.0_f32)),
                )
                .fill(theme::SURFACE_RAISED)
                .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                .corner_radius(CornerRadius::same(7))
                .min_size(egui::vec2(refresh_w, 28.0_f32));
                if ui
                    .add(refresh_btn)
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    state.asset_epoch += 1;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    widgets::badge_pill(
                        ui,
                        &count_label,
                        palette.soft,
                        palette.soft_border,
                        palette.secondary,
                    );
                });
            },
        );
    });

    ui.add_space(8.0_f32);
    let streaming = state.is_streaming();
    let mut trigger_pose: Option<&'static str> = None;

    let card_h_id = ui.make_persistent_id("pose_card_uniform_h");
    let target_h = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(card_h_id))
        .unwrap_or(140.0_f32);
    let mut max_natural_h: f32 = 0.0_f32;

    egui::ScrollArea::vertical()
        .id_salt("pose_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if visible.is_empty() && !POSE_CATALOG.is_empty() {
                theme::card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new("Không có biểu cảm khớp bộ lọc.")
                            .color(theme::MUTED)
                            .font(theme::body_font(13.0_f32)),
                    );
                });
                return;
            }

            for pair in visible.chunks(2) {
                ui.columns(2, |cols| {
                    for (col_idx, pose) in pair.iter().enumerate() {
                        theme::card_frame().show(&mut cols[col_idx], |ui| {
                            ui.set_width(ui.available_width());
                            let top_y = ui.cursor().top();

                            ui.horizontal(|ui| {
                                let (thumb_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(68.0_f32, 68.0_f32),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    thumb_rect,
                                    CornerRadius::same(8),
                                    theme::WELL,
                                );
                                ui.painter().rect_stroke(
                                    thumb_rect,
                                    CornerRadius::same(8),
                                    Stroke::new(1.0_f32, theme::HAIRLINE),
                                    egui::StrokeKind::Inside,
                                );

                                if let Some(tex) = cache.get_loaded(pose.id) {
                                    let size = tex.size_vec2();
                                    let scale =
                                        (64.0_f32 / size.x.max(size.y).max(1.0_f32)).min(1.0_f32);
                                    let img_rect = egui::Rect::from_center_size(
                                        thumb_rect.center(),
                                        size * scale,
                                    );
                                    egui::Image::new(tex)
                                        .corner_radius(CornerRadius::same(6))
                                        .paint_at(ui, img_rect);
                                }

                                ui.add_space(6.0_f32);
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(pose.title)
                                            .color(theme::INK)
                                            .font(theme::bold_font(14.0_f32)),
                                    );
                                    ui.add_space(3.0_f32);
                                    ui.horizontal(|ui| {
                                        egui::Frame::NONE
                                            .fill(palette.soft)
                                            .stroke(Stroke::new(1.0_f32, palette.soft_border))
                                            .corner_radius(CornerRadius::same(5))
                                            .inner_margin(egui::Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    egui::RichText::new(pose.category)
                                                        .color(palette.secondary)
                                                        .font(theme::bold_font(10.5_f32)),
                                                );
                                            });
                                        egui::Frame::NONE
                                            .fill(theme::WELL)
                                            .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                                            .corner_radius(CornerRadius::same(5))
                                            .inner_margin(egui::Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "Phím {}",
                                                        pose.key
                                                    ))
                                                    .color(theme::MUTED)
                                                    .font(theme::mono_font(10.5_f32)),
                                                );
                                            });
                                    });
                                });
                            });

                            ui.add_space(6.0_f32);
                            ui.label(
                                egui::RichText::new(pose.how_to)
                                    .color(theme::MUTED)
                                    .font(theme::body_font(12.0_f32)),
                            );

                            let natural_h =
                                (ui.cursor().top() - top_y).max(0.0_f32) + 6.0_f32 + 34.0_f32;
                            max_natural_h = max_natural_h.max(natural_h);
                            let extra_pad = (target_h - natural_h).max(0.0_f32);
                            ui.add_space(6.0_f32 + extra_pad);

                            if widgets::hotkey_button_fill(
                                ui,
                                ui.available_width(),
                                pose.key,
                                "Thử 2s",
                                false,
                                streaming,
                                (palette.accent, palette.soft),
                            )
                            .clicked()
                            {
                                trigger_pose = Some(pose.id);
                            }
                            let r = ui.min_rect();
                            if r.bottom() < top_y + target_h {
                                ui.expand_to_include_rect(egui::Rect::from_min_max(
                                    egui::pos2(r.left(), top_y),
                                    egui::pos2(r.right(), top_y + target_h),
                                ));
                            }
                        });
                    }
                });
                ui.add_space(10.0_f32);
            }
        });

    if max_natural_h > 0.0_f32 && (max_natural_h - target_h).abs() > 0.5_f32 {
        ui.ctx()
            .data_mut(|d| d.insert_temp(card_h_id, max_natural_h));
        ui.ctx().request_repaint();
    }

    if let Some(id) = trigger_pose {
        state.send_command(&format!("test:{id}"));
    }
    search_focused
}
