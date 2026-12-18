//! Custom-painted Studio Console widgets for Mirra's unified desktop UI.

use std::ops::RangeInclusive;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Vec2,
};

use crate::app::registry::ModeMeta;
use crate::ui::theme::{
    self, ModePalette, HAIRLINE, HAIRLINE_STRONG, INK, MUTED, RAIL, SUBTLE, SURFACE,
    SURFACE_RAISED, WELL,
};

/// Smooth custom pill toggle switch with responsive thumb animation.
pub fn toggle_switch(ui: &mut egui::Ui, checked: &mut bool, accent: Color32) -> Response {
    let desired = Vec2::new(40.0_f32, 22.0_f32);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *checked);
        let painter = ui.painter();
        let radius = CornerRadius::same(11);

        let track_fill = theme::mix_color(WELL, accent, how_on * 0.90_f32);
        let border_col = if response.hovered() {
            theme::mix_color(HAIRLINE_STRONG, accent, 0.45_f32)
        } else if *checked {
            accent
        } else {
            HAIRLINE_STRONG
        };
        painter.rect_filled(rect, radius, track_fill);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, border_col),
            StrokeKind::Inside,
        );

        let r = rect.height() * 0.5_f32 - 3.0_f32;
        let x_off = rect.left() + 3.0_f32 + r;
        let x_on = rect.right() - 3.0_f32 - r;
        let cx = x_off + (x_on - x_off) * how_on;
        let knob_col = if *checked { Color32::WHITE } else { MUTED };
        painter.circle_filled(Pos2::new(cx, rect.center().y), r, knob_col);
    }

    response
}

/// Horizontal studio setting row with title + optional subtext and right-aligned pill toggle.
pub fn labeled_toggle(
    ui: &mut egui::Ui,
    label: &str,
    hint: Option<&str>,
    checked: &mut bool,
    accent: Color32,
) -> Response {
    let mut toggle_resp: Option<Response> = None;
    let row = ui
        .horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0_f32;
                ui.label(
                    egui::RichText::new(label)
                        .color(INK)
                        .font(theme::body_font(12.5_f32)),
                );
                if let Some(sub) = hint {
                    ui.label(
                        egui::RichText::new(sub)
                            .color(SUBTLE)
                            .font(theme::body_font(10.5_f32)),
                    );
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                toggle_resp = Some(toggle_switch(ui, checked, accent));
            });
        })
        .response;
    toggle_resp.unwrap_or(row)
}

/// Two-line precision studio slider with tabular monospace readout pill and accent track.
pub fn studio_slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    decimals: usize,
    suffix: &str,
    accent: Color32,
) -> bool {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1e-6_f64);
    let clamped = (*value).clamp(min, max);
    let mut norm = ((clamped - min) / span) as f32;
    let mut changed = false;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0_f32;

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(label)
                    .color(MUTED)
                    .font(theme::body_font(12.0_f32)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = format!("{:.*} {}", decimals, clamped, suffix)
                    .trim()
                    .to_owned();
                let pill_rect_pad = egui::Frame::NONE
                    .fill(WELL)
                    .stroke(Stroke::new(1.0_f32, HAIRLINE))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(6, 2));
                pill_rect_pad.show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(text)
                            .color(INK)
                            .font(theme::mono_font(11.0_f32)),
                    );
                });
            });
        });

        let track_height = 18.0_f32;
        let width = ui.available_width().max(60.0_f32);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, track_height), Sense::click_and_drag());
        let response = response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);

        if (response.dragged() || response.clicked()) && rect.width() > 12.0_f32 {
            if let Some(pos) = response.interact_pointer_pos() {
                let usable = rect.width() - 12.0_f32;
                let t = ((pos.x - (rect.left() + 6.0_f32)) / usable).clamp(0.0_f32, 1.0_f32);
                let next_val = min + (t as f64) * span;
                if (next_val - *value).abs() > 1e-6_f64 {
                    *value = next_val;
                    norm = t;
                    changed = true;
                }
            }
        }

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let groove = Rect::from_min_max(
                Pos2::new(rect.left() + 4.0_f32, rect.center().y - 3.0_f32),
                Pos2::new(rect.right() - 4.0_f32, rect.center().y + 3.0_f32),
            );
            painter.rect_filled(groove, CornerRadius::same(3), WELL);
            painter.rect_stroke(
                groove,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, HAIRLINE),
                StrokeKind::Inside,
            );

            let thumb_x =
                (rect.left() + 6.0_f32) + (rect.width() - 12.0_f32) * norm.clamp(0.0_f32, 1.0_f32);
            let filled = Rect::from_min_max(
                groove.min,
                Pos2::new(thumb_x.max(groove.left() + 4.0_f32), groove.max.y),
            );
            painter.rect_filled(filled, CornerRadius::same(3), accent);

            let thumb_r = if response.hovered() || response.dragged() {
                6.5_f32
            } else {
                5.5_f32
            };
            let thumb_center = Pos2::new(thumb_x, rect.center().y);
            painter.circle_filled(thumb_center, thumb_r + 1.5_f32, RAIL);
            painter.circle_filled(thumb_center, thumb_r, Color32::WHITE);
            painter.circle_stroke(thumb_center, thumb_r, Stroke::new(1.5_f32, accent));
        }
    });

    changed
}

/// Vector mode emblem rendered with `egui::Painter` (no emoji font dependencies).
pub fn draw_mode_emblem(
    painter: &egui::Painter,
    rect: Rect,
    mode_id: &str,
    accent: Color32,
    selected: bool,
) {
    let fg = if selected { accent } else { MUTED };
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42_f32;

    match mode_id {
        "fog_mirror" => {
            let frame = Rect::from_center_size(c, Vec2::splat(r * 1.75_f32));
            painter.rect_stroke(
                frame,
                CornerRadius::same(4),
                Stroke::new(1.5_f32, fg),
                StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.48_f32, c.y + r * 0.15_f32),
                    Pos2::new(c.x + r * 0.18_f32, c.y - r * 0.50_f32),
                ],
                Stroke::new(1.6_f32, fg),
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.15_f32, c.y + r * 0.50_f32),
                    Pos2::new(c.x + r * 0.50_f32, c.y - r * 0.16_f32),
                ],
                Stroke::new(1.6_f32, fg),
            );
        }
        "christmas_tree" => {
            let top = Pos2::new(c.x, c.y - r * 0.86_f32);
            let bl = Pos2::new(c.x - r * 0.72_f32, c.y + r * 0.46_f32);
            let br = Pos2::new(c.x + r * 0.72_f32, c.y + r * 0.46_f32);
            painter.line_segment([top, bl], Stroke::new(1.6_f32, fg));
            painter.line_segment([top, br], Stroke::new(1.6_f32, fg));
            painter.line_segment([bl, br], Stroke::new(1.6_f32, fg));
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y + r * 0.48_f32),
                    Pos2::new(c.x, c.y + r * 0.85_f32),
                ],
                Stroke::new(2.0_f32, fg),
            );
            painter.circle_filled(Pos2::new(c.x, c.y - r * 0.92_f32), 2.1_f32, fg);
        }
        "snowman" => {
            let head = Pos2::new(c.x, c.y - r * 0.34_f32);
            let body = Pos2::new(c.x, c.y + r * 0.40_f32);
            painter.circle_stroke(body, r * 0.48_f32, Stroke::new(1.6_f32, fg));
            painter.circle_stroke(head, r * 0.32_f32, Stroke::new(1.6_f32, fg));
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.46_f32, c.y - r * 0.66_f32),
                    Pos2::new(c.x + r * 0.46_f32, c.y - r * 0.66_f32),
                ],
                Stroke::new(1.6_f32, fg),
            );
        }
        _ => {
            let br = r * 0.84_f32;
            painter.rect_stroke(
                Rect::from_center_size(c, Vec2::splat(br * 2.0_f32)),
                CornerRadius::same(5),
                Stroke::new(1.4_f32, fg),
                StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.50_f32),
                    Pos2::new(c.x, c.y + r * 0.50_f32),
                ],
                Stroke::new(1.6_f32, fg),
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.50_f32, c.y),
                    Pos2::new(c.x + r * 0.50_f32, c.y),
                ],
                Stroke::new(1.6_f32, fg),
            );
            painter.circle_filled(c, 2.3_f32, fg);
        }
    }
}

/// Compact studio rail card for selecting a camera mode.
pub fn mode_tile(
    ui: &mut egui::Ui,
    mode: &ModeMeta,
    selected: bool,
    live: bool,
    palette: ModePalette,
) -> Response {
    let width = ui.available_width();
    let desired = Vec2::new(width, 54.0_f32);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_responsive(response.id.with("hover"), response.hovered());
        let painter = ui.painter();
        let radius = CornerRadius::same(10);

        let fill = if selected {
            theme::mix_color(SURFACE, palette.soft, 0.85_f32)
        } else {
            theme::mix_color(SURFACE, SURFACE_RAISED, hover_t)
        };
        let border = if selected {
            palette.soft_border
        } else {
            theme::mix_color(HAIRLINE, HAIRLINE_STRONG, hover_t)
        };

        painter.rect_filled(rect, radius, fill);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );

        if selected {
            let strip = Rect::from_min_max(
                Pos2::new(rect.left() + 1.0_f32, rect.top() + 8.0_f32),
                Pos2::new(rect.left() + 4.0_f32, rect.bottom() - 8.0_f32),
            );
            painter.rect_filled(strip, CornerRadius::same(2), palette.accent);
        }

        let icon_well = Rect::from_center_size(
            Pos2::new(rect.left() + 26.0_f32, rect.center().y),
            Vec2::splat(30.0_f32),
        );
        let icon_bg = if selected {
            theme::with_alpha(palette.accent, 34)
        } else {
            WELL
        };
        painter.rect_filled(icon_well, CornerRadius::same(7), icon_bg);
        draw_mode_emblem(painter, icon_well, mode.id, palette.accent, selected);

        if live {
            painter.text(
                Pos2::new(rect.right() - 12.0_f32, rect.center().y),
                Align2::RIGHT_CENTER,
                "LIVE",
                theme::mono_font(10.0_f32),
                palette.accent,
            );
        }

        let text_left = rect.left() + 48.0_f32;
        let title_col = if selected {
            INK
        } else {
            Color32::from_rgb(220, 224, 230)
        };
        painter.text(
            Pos2::new(text_left, rect.top() + 11.0_f32),
            Align2::LEFT_TOP,
            mode.name,
            theme::bold_font(13.0_f32),
            title_col,
        );
        let caption = match mode.id {
            "reaction" => "Khuôn mặt · 14 meme".to_owned(),
            "fog_mirror" => "Bàn tay · Vẽ chuột".to_owned(),
            "christmas_tree" => "Cử chỉ tay · Đèn".to_owned(),
            "snowman" => "Cử chỉ tay · Mặt trời".to_owned(),
            _ => mode.tracking.join(" · "),
        };
        painter.text(
            Pos2::new(text_left, rect.top() + 30.0_f32),
            Align2::LEFT_TOP,
            caption,
            theme::body_font(11.0_f32),
            if selected { palette.secondary } else { SUBTLE },
        );
    }

    response
}

/// Clean rectangular-rounded status badge with uniform `7px` radius and `26px` height.
pub fn badge_pill(
    ui: &mut egui::Ui,
    text: &str,
    bg: Color32,
    border: Color32,
    text_color: Color32,
) {
    let font = theme::bold_font(11.5_f32);
    let galley = ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font, text_color));
    let width = galley.size().x + 18.0_f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 26.0_f32), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(7), bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(7),
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let text_pos = Pos2::new(
            rect.center().x - galley.size().x * 0.5_f32,
            rect.center().y - galley.size().y * 0.5_f32,
        );
        painter.galley(text_pos, galley, text_color);
    }
}

/// Active streaming badge with one indicator dot, uniform `7px` radius and `26px` height.
pub fn live_pill(
    ui: &mut egui::Ui,
    text: &str,
    dot_color: Color32,
    bg: Color32,
    border: Color32,
    text_color: Color32,
) {
    let font = theme::bold_font(11.5_f32);
    let galley = ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font, text_color));
    let width = galley.size().x + 31.0_f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 26.0_f32), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(7), bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(7),
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let dot_center = Pos2::new(rect.left() + 11.5_f32, rect.center().y);
        painter.circle_filled(dot_center, 3.5_f32, dot_color);
        let text_pos = Pos2::new(
            rect.left() + 21.0_f32,
            rect.center().y - galley.size().y * 0.5_f32,
        );
        painter.galley(text_pos, galley, text_color);
    }
}

/// Studio segmented tab pill button with smooth selection and hover transitions.
pub fn segmented_tab(
    ui: &mut egui::Ui,
    label: &str,
    badge: Option<&str>,
    selected: bool,
    palette: ModePalette,
) -> Response {
    let text = match badge {
        Some(b) => format!("{label}  ({b})"),
        None => label.to_owned(),
    };
    let font = if selected {
        theme::bold_font(12.5_f32)
    } else {
        theme::body_font(12.5_f32)
    };
    let galley_w = ui.fonts(|f| f.layout_no_wrap(text.clone(), font.clone(), INK).size().x);
    let desired = Vec2::new((galley_w + 26.0_f32).max(86.0_f32), 30.0_f32);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let sel_t = ui
            .ctx()
            .animate_bool_responsive(response.id.with("sel"), selected);
        let hover_t = ui
            .ctx()
            .animate_bool_responsive(response.id.with("hover"), response.hovered());

        let base_fill = theme::mix_color(SURFACE, SURFACE_RAISED, hover_t * 0.85_f32);
        let fill = theme::mix_color(base_fill, palette.soft, sel_t);
        let border_col = theme::mix_color(HAIRLINE, palette.soft_border, sel_t);
        let border_alpha = ((hover_t.max(sel_t)) * 255.0_f32).round() as u8;
        let fg = theme::mix_color(
            MUTED,
            INK,
            (sel_t + hover_t * 0.6_f32).clamp(0.0_f32, 1.0_f32),
        );

        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(8), fill);
        if border_alpha > 4 {
            painter.rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, theme::with_alpha(border_col, border_alpha)),
                StrokeKind::Inside,
            );
        }

        let text_galley = ui.fonts(|f| f.layout_no_wrap(text, font, fg));
        let text_pos = Pos2::new(
            rect.center().x - text_galley.size().x * 0.5_f32,
            rect.center().y - text_galley.size().y * 0.5_f32,
        );
        painter.galley(text_pos, text_galley, fg);

        if sel_t > 0.02_f32 {
            let half_w = (rect.width() * 0.5_f32 - 10.0_f32) * sel_t;
            let bar = Rect::from_min_max(
                Pos2::new(rect.center().x - half_w, rect.bottom() - 2.0_f32),
                Pos2::new(rect.center().x + half_w, rect.bottom()),
            );
            painter.rect_filled(
                bar,
                CornerRadius::same(1),
                theme::with_alpha(palette.accent, (255.0_f32 * sel_t) as u8),
            );
        }
    }

    response
}

/// Visual tone for [`hero_button`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroTone {
    Primary,
    Secondary,
    ActiveStop,
    Disabled,
}

/// Elevated hero launch button with smooth hover transitions and clipped typography.
pub fn hero_button(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    subtitle: &str,
    tone: HeroTone,
    palette: ModePalette,
) -> Response {
    let enabled = tone != HeroTone::Disabled;
    let desired = Vec2::new(width.max(120.0_f32), 54.0_f32);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(desired, sense);
    let response = if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_responsive(response.id.with("hover"), enabled && response.hovered());
        let painter = ui.painter();
        let radius = CornerRadius::same(10);

        let (fill, border, title_col, sub_col) = match tone {
            HeroTone::Disabled => (SURFACE, HAIRLINE, SUBTLE, SUBTLE),
            HeroTone::ActiveStop => (
                theme::mix_color(theme::DANGER_BG, Color32::from_rgb(64, 24, 27), hover_t),
                theme::DANGER,
                Color32::from_rgb(254, 202, 202),
                MUTED,
            ),
            HeroTone::Primary => (
                theme::mix_color(palette.accent, palette.accent_hover, hover_t),
                palette.accent_hover,
                palette.on_accent,
                theme::with_alpha(palette.on_accent, 215),
            ),
            HeroTone::Secondary => (
                theme::mix_color(SURFACE_RAISED, Color32::from_rgb(38, 43, 52), hover_t),
                theme::mix_color(HAIRLINE_STRONG, palette.soft_border, hover_t),
                INK,
                MUTED,
            ),
        };

        painter.rect_filled(rect, radius, fill);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );

        let clipped = painter.with_clip_rect(rect.shrink(4.0_f32));
        clipped.text(
            Pos2::new(rect.left() + 14.0_f32, rect.top() + 10.0_f32),
            Align2::LEFT_TOP,
            title,
            theme::bold_font(14.0_f32),
            title_col,
        );
        clipped.text(
            Pos2::new(rect.left() + 14.0_f32, rect.top() + 31.0_f32),
            Align2::LEFT_TOP,
            subtitle,
            theme::body_font(11.0_f32),
            sub_col,
        );
    }

    response
}

fn hotkey_button_inner(
    ui: &mut egui::Ui,
    fixed_width: Option<f32>,
    key_cap: &str,
    label: &str,
    active: bool,
    enabled: bool,
    colors: (Color32, Color32),
) -> Response {
    let (accent, soft_bg) = colors;
    let cap_font = theme::mono_font(11.0_f32);
    let label_font = theme::bold_font(12.0_f32);

    let (cap_size, label_size) = ui.fonts(|f| {
        let cap_s = f
            .layout_no_wrap(key_cap.to_owned(), cap_font.clone(), INK)
            .size();
        let lbl_s = f
            .layout_no_wrap(label.to_owned(), label_font.clone(), INK)
            .size();
        (cap_s, lbl_s)
    });

    let cap_w = cap_size.x.max(14.0_f32) + 10.0_f32;
    let auto_w = 8.0_f32 + cap_w + 9.0_f32 + label_size.x + 12.0_f32;
    let width = fixed_width.unwrap_or(auto_w).max(60.0_f32);
    let desired = Vec2::new(width, 34.0_f32);

    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(desired, sense);
    let response = if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_responsive(response.id.with("hover"), enabled && response.hovered());
        let painter = ui.painter();
        let radius = CornerRadius::same(8);

        let (bg, border, label_col, cap_fill, cap_col) = if !enabled {
            (SURFACE, HAIRLINE, SUBTLE, WELL, SUBTLE)
        } else if active {
            (
                theme::mix_color(
                    soft_bg,
                    theme::mix_color(soft_bg, accent, 0.20_f32),
                    hover_t,
                ),
                accent,
                INK,
                accent,
                Color32::from_rgb(11, 12, 14),
            )
        } else {
            (
                theme::mix_color(SURFACE_RAISED, Color32::from_rgb(36, 42, 50), hover_t),
                theme::mix_color(HAIRLINE, HAIRLINE_STRONG, hover_t),
                INK,
                WELL,
                theme::mix_color(MUTED, accent, hover_t),
            )
        };

        painter.rect_filled(rect, radius, bg);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );

        let cap_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 8.0_f32, rect.center().y - 10.0_f32),
            Vec2::new(cap_w, 20.0_f32),
        );
        painter.rect_filled(cap_rect, CornerRadius::same(5), cap_fill);
        painter.rect_stroke(
            cap_rect,
            CornerRadius::same(5),
            Stroke::new(1.0_f32, HAIRLINE_STRONG),
            StrokeKind::Inside,
        );

        let (cap_galley, label_galley) = ui.fonts(|f| {
            let cg = f.layout_no_wrap(key_cap.to_owned(), cap_font, cap_col);
            let lg = f.layout_no_wrap(label.to_owned(), label_font, label_col);
            (cg, lg)
        });

        let cap_pos = Pos2::new(
            cap_rect.center().x - cap_galley.size().x * 0.5_f32,
            cap_rect.center().y - cap_galley.size().y * 0.5_f32,
        );
        painter.galley(cap_pos, cap_galley, cap_col);

        let clipped = painter.with_clip_rect(rect.shrink(4.0_f32));
        let label_pos = Pos2::new(
            cap_rect.right() + 9.0_f32,
            rect.center().y - label_galley.size().y * 0.5_f32,
        );
        clipped.galley(label_pos, label_galley, label_col);
    }

    response
}

/// Auto-sized tactile hotkey button measured cleanly with actual font galleys.
pub fn hotkey_button(
    ui: &mut egui::Ui,
    key_cap: &str,
    label: &str,
    active: bool,
    enabled: bool,
    accent: Color32,
    soft_bg: Color32,
) -> Response {
    hotkey_button_inner(ui, None, key_cap, label, active, enabled, (accent, soft_bg))
}

/// Fixed-width tactile hotkey button for flush cards and 2x2 grids.
pub fn hotkey_button_fill(
    ui: &mut egui::Ui,
    width: f32,
    key_cap: &str,
    label: &str,
    active: bool,
    enabled: bool,
    colors: (Color32, Color32),
) -> Response {
    hotkey_button_inner(ui, Some(width), key_cap, label, active, enabled, colors)
}
