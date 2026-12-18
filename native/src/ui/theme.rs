//! Unified Pine Emerald & Carbon Matte Studio theme, Windows typography, and surface styling.

use std::path::Path;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    Visuals,
};

// --- Carbon Matte Neutrals ---
pub const BG: Color32 = Color32::from_rgb(11, 12, 14); // #0B0C0E
pub const RAIL: Color32 = Color32::from_rgb(16, 18, 21); // #101215
pub const SURFACE: Color32 = Color32::from_rgb(21, 24, 28); // #15181C
pub const SURFACE_RAISED: Color32 = Color32::from_rgb(28, 32, 38); // #1C2026
pub const WELL: Color32 = Color32::from_rgb(13, 15, 18); // #0D0F12
pub const HAIRLINE: Color32 = Color32::from_rgb(37, 42, 50); // #252A32
pub const HAIRLINE_STRONG: Color32 = Color32::from_rgb(52, 59, 70); // #343B46

// --- Typography Inks ---
pub const INK: Color32 = Color32::from_rgb(243, 242, 238); // #F3F2EE
pub const MUTED: Color32 = Color32::from_rgb(154, 160, 170); // #9AA0AA
pub const SUBTLE: Color32 = Color32::from_rgb(100, 108, 120); // #646C78

// --- Semantic Studio Signals ---
pub const LIVE: Color32 = Color32::from_rgb(36, 180, 116); // #24B474
pub const LIVE_BG: Color32 = Color32::from_rgb(17, 35, 27); // #11231B
pub const LIVE_BORDER: Color32 = Color32::from_rgb(34, 84, 61); // #22543D

pub const ACCENT_SOFT: Color32 = LIVE_BG;
pub const ACCENT_BORDER: Color32 = LIVE_BORDER;

pub const LOCK_AMBER: Color32 = Color32::from_rgb(217, 155, 56); // #D99B38
pub const LOCK_BG: Color32 = Color32::from_rgb(36, 27, 15); // #241B0F
pub const LOCK_BORDER: Color32 = Color32::from_rgb(92, 66, 28); // #5C421C

pub const DANGER: Color32 = Color32::from_rgb(225, 76, 76); // #E14C4C
pub const DANGER_BG: Color32 = Color32::from_rgb(44, 20, 22); // #2C1416
pub const DANGER_BORDER: Color32 = Color32::from_rgb(112, 42, 46); // #702A2E

pub const WARN: Color32 = Color32::from_rgb(217, 155, 56); // #D99B38
pub const WARN_BG: Color32 = Color32::from_rgb(36, 27, 15); // #241B0F
pub const BANNER_BG: Color32 = Color32::from_rgb(31, 24, 14); // #1F180E
pub const BANNER_BORDER: Color32 = Color32::from_rgb(92, 66, 28); // #5C421C
pub const BANNER_TEXT: Color32 = Color32::from_rgb(232, 198, 136); // #E8C688

/// Unified Studio Console palette shared consistently across all modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModePalette {
    pub accent: Color32,
    pub accent_hover: Color32,
    pub soft: Color32,
    pub soft_border: Color32,
    pub secondary: Color32,
    pub on_accent: Color32,
}

pub const STUDIO_PALETTE: ModePalette = ModePalette {
    accent: Color32::from_rgb(36, 180, 116), // #24B474 Pine Emerald
    accent_hover: Color32::from_rgb(46, 202, 132), // #2ECA84
    soft: Color32::from_rgb(17, 35, 27),     // #11231B
    soft_border: Color32::from_rgb(34, 84, 61), // #22543D
    secondary: Color32::from_rgb(124, 220, 176), // #7CDCB0 Soft Mint
    on_accent: BG,
};

pub fn palette_for(_mode_id: &str) -> ModePalette {
    STUDIO_PALETTE
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn body_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn mono_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

pub fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0_f32, 1.0_f32);
    let inv = 1.0_f32 - t;
    let lerp = |u: u8, v: u8| -> u8 { ((u as f32) * inv + (v as f32) * t).round() as u8 };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

const EMBEDDED_LOGO_PNG: &[u8] = include_bytes!("../../../build_assets/logo.png");

/// Decode embedded `build_assets/logo.png` into RGBA bytes for taskbar icon & header badge.
pub fn load_logo_rgba() -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(EMBEDDED_LOGO_PNG)
        .ok()?
        .into_rgba8();
    let (w, h) = img.dimensions();
    Some((w, h, img.into_raw()))
}

pub fn load_window_icon() -> Option<egui::IconData> {
    let (width, height, rgba) = load_logo_rgba()?;
    Some(egui::IconData {
        rgba,
        width,
        height,
    })
}

fn load_first_existing(candidates: &[&str]) -> Option<Vec<u8>> {
    for path in candidates {
        if Path::new(path).is_file() {
            if let Ok(bytes) = std::fs::read(path) {
                return Some(bytes);
            }
        }
    }
    None
}

/// Register real Windows UI fonts (`Segoe UI`, `Segoe UI Bold`, `Cascadia Mono`) once per context.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    if let Some(regular) = load_first_existing(&[
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ]) {
        fonts.font_data.insert(
            "windows_ui_regular".to_owned(),
            FontData::from_owned(regular).into(),
        );
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "windows_ui_regular".to_owned());
    }

    if let Some(bold) = load_first_existing(&[
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\tahomabd.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
    ]) {
        fonts.font_data.insert(
            "windows_ui_bold".to_owned(),
            FontData::from_owned(bold).into(),
        );
        fonts
            .families
            .entry(FontFamily::Name("bold".into()))
            .or_default()
            .insert(0, "windows_ui_bold".to_owned());
    } else if fonts.font_data.contains_key("windows_ui_regular") {
        fonts
            .families
            .entry(FontFamily::Name("bold".into()))
            .or_default()
            .insert(0, "windows_ui_regular".to_owned());
    }

    if let Some(mono) = load_first_existing(&[
        r"C:\Windows\Fonts\CascadiaMono.ttf",
        r"C:\Windows\Fonts\consola.ttf",
        r"C:\Windows\Fonts\lucon.ttf",
    ]) {
        fonts.font_data.insert(
            "windows_ui_mono".to_owned(),
            FontData::from_owned(mono).into(),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "windows_ui_mono".to_owned());
    }

    ctx.set_fonts(fonts);
}

/// Apply the Matte Carbon & Pine Emerald Studio style.
pub fn apply_studio_style(ctx: &egui::Context, palette: ModePalette) {
    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::dark();
    style.animation_time = 0.12_f32;

    style.visuals.window_fill = BG;
    style.visuals.panel_fill = BG;
    style.visuals.extreme_bg_color = WELL;
    style.visuals.faint_bg_color = SURFACE;
    style.visuals.code_bg_color = WELL;
    style.visuals.override_text_color = Some(INK);
    style.visuals.hyperlink_color = palette.accent;
    style.visuals.warn_fg_color = WARN;
    style.visuals.error_fg_color = DANGER;

    style.visuals.selection.bg_fill = palette.soft;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent);

    style.visuals.widgets.noninteractive.bg_fill = SURFACE;
    style.visuals.widgets.noninteractive.weak_bg_fill = SURFACE;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK);
    style.visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);

    style.visuals.widgets.inactive.bg_fill = SURFACE_RAISED;
    style.visuals.widgets.inactive.weak_bg_fill = SURFACE;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(36, 41, 49);
    style.visuals.widgets.hovered.weak_bg_fill = SURFACE_RAISED;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, HAIRLINE_STRONG);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, INK);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    style.visuals.widgets.active.bg_fill = palette.soft;
    style.visuals.widgets.active.weak_bg_fill = palette.soft;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, palette.accent);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, INK);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(8);

    style.visuals.window_corner_radius = CornerRadius::same(12);
    style.visuals.window_stroke = Stroke::new(1.0_f32, HAIRLINE_STRONG);
    style.spacing.item_spacing = egui::vec2(10.0_f32, 8.0_f32);
    style.spacing.button_padding = egui::vec2(12.0_f32, 7.0_f32);
    style.spacing.combo_height = 240.0_f32;
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 6.0_f32,
        floating_width: 4.0_f32,
        ..egui::style::ScrollStyle::floating()
    };

    ctx.set_style(style);
}

pub fn configure_style_and_fonts(ctx: &egui::Context) {
    install_fonts(ctx);
    apply_studio_style(ctx, STUDIO_PALETTE);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, HAIRLINE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
}

pub fn raised_card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(SURFACE_RAISED)
        .stroke(Stroke::new(1.0_f32, HAIRLINE_STRONG))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
}

pub fn well_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(WELL)
        .stroke(Stroke::new(1.0_f32, HAIRLINE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
}

pub fn accent_card_frame(palette: ModePalette) -> egui::Frame {
    egui::Frame::NONE
        .fill(mix_color(SURFACE, palette.soft, 0.40_f32))
        .stroke(Stroke::new(1.0_f32, palette.soft_border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
}

pub fn accent_button(text: &str, palette: ModePalette) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(text)
            .color(palette.on_accent)
            .font(bold_font(13.0_f32)),
    )
    .fill(palette.accent)
    .stroke(Stroke::new(1.0_f32, palette.accent))
    .corner_radius(CornerRadius::same(8))
}

/// Parse `#RRGGBB` / `#RGB` color hex codes from guide metadata.
pub fn parse_hex_color(raw: &str) -> Option<Color32> {
    let hex = raw.trim().strip_prefix('#')?;
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Color32::from_rgb(r, g, b))
    } else if hex.len() == 3 {
        let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
        Some(Color32::from_rgb(r, g, b))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_logo_decodes_cleanly() {
        let (w, h, rgba) = load_logo_rgba().expect("embedded logo should decode");
        assert_eq!(w, 256);
        assert_eq!(h, 256);
        assert_eq!(rgba.len(), 256 * 256 * 4);
    }

    #[test]
    fn hex_color_parser_handles_valid_and_invalid() {
        assert_eq!(
            parse_hex_color("#24b474"),
            Some(Color32::from_rgb(36, 180, 116))
        );
        assert_eq!(parse_hex_color("#fff"), Some(Color32::WHITE));
        assert_eq!(parse_hex_color("invalid"), None);
    }

    #[test]
    fn unified_studio_palette_is_consistent_emerald_and_non_purple() {
        for id in ["reaction", "fog_mirror", "christmas_tree", "snowman"] {
            let p = palette_for(id);
            assert_eq!(p, STUDIO_PALETTE);
            assert_eq!(p.accent, Color32::from_rgb(36, 180, 116));
            assert_eq!(p.secondary, Color32::from_rgb(124, 220, 176));
            assert_ne!(p.secondary, Color32::from_rgb(234, 179, 8));
            assert_ne!(p.accent, Color32::from_rgb(99, 102, 241));
            assert_ne!(p.accent, Color32::from_rgb(79, 70, 229));
            assert_ne!(p.soft, Color32::from_rgb(49, 46, 129));
        }
    }
}
