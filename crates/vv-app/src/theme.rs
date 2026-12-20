//! Single source of the interface look (Creator Flow): colours, type, spacing,
//! radii and shadows. New UI must use these tokens only.

// Tokens reserved for upcoming phases.
#![allow(dead_code)]

use egui::{Color32, CornerRadius, FontId, Shadow, Stroke, TextStyle};

const fn rgba_unmul(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let sr = ((r as u16 * a as u16 + 127) / 255) as u8;
    let sg = ((g as u16 * a as u16 + 127) / 255) as u8;
    let sb = ((b as u16 * a as u16 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(sr, sg, sb, a)
}

// Surfaces.
pub(crate) const BG_WINDOW: Color32 = Color32::from_rgb(11, 13, 17);
pub(crate) const BG_PANEL: Color32 = Color32::from_rgb(19, 22, 28);
pub(crate) const BG_INSET: Color32 = Color32::from_rgb(8, 10, 13);
pub(crate) const BG_INSET_ALT: Color32 = Color32::from_rgb(14, 17, 22);
pub(crate) const BG_RAISED: Color32 = Color32::from_rgb(27, 32, 41);
pub(crate) const BG_RAISED_HOVER: Color32 = Color32::from_rgb(36, 42, 54);
pub(crate) const BG_SELECTED: Color32 = Color32::from_rgb(43, 50, 64);
pub(crate) const BG_MENU: Color32 = Color32::from_rgb(25, 29, 37);
pub(crate) const BORDER_SUBTLE: Color32 = rgba_unmul(255, 255, 255, 19);
pub(crate) const BORDER_STRONG: Color32 = rgba_unmul(255, 255, 255, 36);
pub(crate) const MODAL_SCRIM: Color32 = rgba_unmul(4, 6, 10, 175);

// Text.
pub(crate) const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249);
pub(crate) const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184);
pub(crate) const TEXT_DISABLED: Color32 = Color32::from_rgb(100, 116, 139);

// Accent (cyan): active state, selection, primary action.
pub(crate) const ACCENT: Color32 = Color32::from_rgb(34, 211, 238);
pub(crate) const ACCENT_HOVER: Color32 = Color32::from_rgb(76, 224, 245);
pub(crate) const ACCENT_TEXT: Color32 = Color32::from_rgb(103, 232, 249);
pub(crate) const ACCENT_SOFT: Color32 = rgba_unmul(34, 211, 238, 33);
pub(crate) const ACCENT_BORDER: Color32 = rgba_unmul(34, 211, 238, 96);
/// Kept for legacy call sites paired with `ON_ACCENT` (WCAG >11:1 dark text).
pub(crate) const ACCENT_FILL: Color32 = ACCENT;
pub(crate) const ACCENT_TRANSLUCENT: Color32 = ACCENT_SOFT;
pub(crate) const ON_ACCENT: Color32 = Color32::from_rgb(4, 19, 23);

// Timeline clips.
pub(crate) const CLIP_VIDEO: Color32 = Color32::from_rgb(14, 90, 102);
pub(crate) const CLIP_AUDIO_MUSIC: Color32 = Color32::from_rgb(30, 58, 109);
pub(crate) const CLIP_AUDIO_FX: Color32 = Color32::from_rgb(40, 74, 135);
pub(crate) const CLIP_TEXT: Color32 = Color32::from_rgb(128, 59, 47);
pub(crate) const CLIP_EFFECT: Color32 = Color32::from_rgb(76, 66, 143);
pub(crate) const CLIP_SELECTED: Color32 = Color32::from_rgb(248, 250, 252);

// Status.
pub(crate) const FAVORITE: Color32 = Color32::from_rgb(251, 191, 36);
pub(crate) const SUCCESS: Color32 = Color32::from_rgb(52, 211, 153);
pub(crate) const SUCCESS_SOFT: Color32 = rgba_unmul(52, 211, 153, 31);
pub(crate) const WARNING: Color32 = Color32::from_rgb(251, 191, 36);
pub(crate) const WARNING_SOFT: Color32 = rgba_unmul(251, 191, 36, 31);
pub(crate) const ERROR: Color32 = Color32::from_rgb(248, 113, 113);
pub(crate) const ERROR_SOFT: Color32 = rgba_unmul(248, 113, 113, 31);
/// Solid destructive button fill with white text (WCAG >4.5:1).
pub(crate) const DESTRUCTIVE: Color32 = Color32::from_rgb(220, 38, 38);
pub(crate) const DESTRUCTIVE_HOVER: Color32 = Color32::from_rgb(239, 68, 68);
pub(crate) const ON_DESTRUCTIVE: Color32 = Color32::WHITE;
pub(crate) const PLAYHEAD: Color32 = Color32::from_rgb(241, 245, 249);

// Spacing (strict 4px grid).
pub(crate) const SPACE_1: f32 = 4.0;
pub(crate) const SPACE_2: f32 = 8.0;
pub(crate) const SPACE_3: f32 = 12.0;
pub(crate) const SPACE_4: f32 = 16.0;
pub(crate) const SPACE_5: f32 = 24.0;
pub(crate) const SPACE_6: f32 = 32.0;
pub(crate) const PANEL_GAP: f32 = SPACE_2;
pub(crate) const PANEL_PADDING: f32 = SPACE_3;

// Radii.
pub(crate) const RADIUS_TAG: f32 = 4.0;
pub(crate) const RADIUS_CLIP: f32 = 5.0;
pub(crate) const RADIUS_CONTROL: f32 = 8.0;
pub(crate) const RADIUS_CARD: f32 = 10.0;
pub(crate) const RADIUS_PANEL: f32 = 12.0;
pub(crate) const RADIUS_MODAL: f32 = 16.0;

// Type sizes (px) and control heights.
pub(crate) const FONT_TINY: f32 = 10.0;
pub(crate) const FONT_SMALL: f32 = 11.0;
pub(crate) const FONT_BODY: f32 = 12.0;
pub(crate) const FONT_SECTION: f32 = 13.0;
pub(crate) const FONT_MODAL_TITLE: f32 = 15.0;
pub(crate) const FONT_LARGE: f32 = 16.0;
pub(crate) const FONT_DISPLAY: f32 = 20.0;
pub(crate) const FONT_PAGE_TITLE: f32 = 22.0;

pub(crate) const TOP_BAR_HEIGHT: f32 = 48.0;
pub(crate) const PANEL_HEADER_HEIGHT: f32 = 40.0;
pub(crate) const STATUS_STRIP_HEIGHT: f32 = 32.0;
pub(crate) const CONTROL_HEIGHT: f32 = 28.0;
pub(crate) const FIELD_HEIGHT: f32 = 32.0;
pub(crate) const CTA_HEIGHT: f32 = 36.0;
pub(crate) const HERO_CTA_HEIGHT: f32 = 40.0;
pub(crate) const TOUCH_CONTROL_HEIGHT: f32 = 38.0;
pub(crate) const RAIL_WIDTH: f32 = 48.0;
pub(crate) const BOTTOM_NAV_HEIGHT: f32 = 56.0;
pub(crate) const ICON_SIZE: f32 = 16.0;
pub(crate) const ICON_STROKE: f32 = 1.65;

// Shadows.
pub(crate) fn menu_shadow() -> Shadow {
    Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(140),
    }
}

pub(crate) fn modal_shadow() -> Shadow {
    Shadow {
        offset: [0, 16],
        blur: 48,
        spread: 0,
        color: Color32::from_black_alpha(180),
    }
}

pub(crate) fn panel_radius() -> CornerRadius {
    CornerRadius::same(RADIUS_PANEL as u8)
}

pub(crate) fn card_radius() -> CornerRadius {
    CornerRadius::same(RADIUS_CARD as u8)
}

pub(crate) fn modal_radius() -> CornerRadius {
    CornerRadius::same(RADIUS_MODAL as u8)
}

pub(crate) fn control_radius() -> CornerRadius {
    CornerRadius::same(RADIUS_CONTROL as u8)
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".into(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.insert(0, "Inter".into());
    }
    ctx.set_fonts(fonts);
}

fn set_spacing(style: &mut egui::Style, touch: bool) {
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.slider_rail_height = 4.0;
    if touch {
        style.spacing.item_spacing = egui::vec2(SPACE_2, SPACE_3);
        style.spacing.button_padding = egui::vec2(SPACE_3, SPACE_2);
        style.spacing.interact_size.y = TOUCH_CONTROL_HEIGHT;
        style.spacing.icon_width = 20.0;
        style.spacing.icon_width_inner = 12.0;
        style.interaction.resize_grab_radius_side = 10.0;
    } else {
        let default = egui::Style::default();
        style.spacing.item_spacing = egui::vec2(SPACE_2, SPACE_2);
        style.spacing.button_padding = egui::vec2(SPACE_3, SPACE_1);
        style.spacing.interact_size.y = CONTROL_HEIGHT;
        style.spacing.icon_width = default.spacing.icon_width;
        style.spacing.icon_width_inner = default.spacing.icon_width_inner;
        style.interaction.resize_grab_radius_side = default.interaction.resize_grab_radius_side;
    }
}

/// Bigger targets for fingers, or back to the desktop sizes.
pub(crate) fn set_touch_density(ctx: &egui::Context, touch: bool) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |style| set_spacing(style, touch));
    }
}

pub(crate) fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |style| {
            set_spacing(style, false);
            style.spacing.window_margin = egui::Margin::same(PANEL_PADDING as i8);
            style
                .text_styles
                .insert(TextStyle::Body, FontId::proportional(FONT_BODY));
            style
                .text_styles
                .insert(TextStyle::Button, FontId::proportional(FONT_BODY));
            style
                .text_styles
                .insert(TextStyle::Small, FontId::proportional(FONT_SMALL));
            style
                .text_styles
                .insert(TextStyle::Heading, FontId::proportional(FONT_SECTION));

            let v = &mut style.visuals;
            v.dark_mode = true;
            v.panel_fill = BG_PANEL;
            v.window_fill = BG_PANEL;
            v.window_stroke = Stroke::new(1.0, BORDER_SUBTLE);
            v.window_corner_radius = modal_radius();
            v.menu_corner_radius = card_radius();
            v.window_shadow = modal_shadow();
            v.popup_shadow = menu_shadow();
            v.extreme_bg_color = BG_INSET;
            v.faint_bg_color = BG_INSET;
            v.code_bg_color = BG_RAISED;
            v.hyperlink_color = ACCENT_TEXT;
            v.warn_fg_color = WARNING;
            v.error_fg_color = ERROR;
            v.selection.bg_fill = ACCENT_SOFT;
            v.selection.stroke = Stroke::new(1.0, ACCENT);
            v.text_edit_bg_color = Some(BG_INSET);
            v.override_text_color = None;

            let w = &mut v.widgets;
            w.noninteractive.bg_fill = BG_PANEL;
            w.noninteractive.weak_bg_fill = BG_PANEL;
            w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
            w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SECONDARY);
            w.inactive.bg_fill = BG_RAISED;
            w.inactive.weak_bg_fill = BG_RAISED;
            w.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
            w.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
            w.hovered.bg_fill = BG_RAISED_HOVER;
            w.hovered.weak_bg_fill = BG_RAISED_HOVER;
            w.hovered.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
            w.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
            w.active.bg_fill = BG_SELECTED;
            w.active.weak_bg_fill = BG_SELECTED;
            w.active.bg_stroke = Stroke::new(1.0, ACCENT_BORDER);
            w.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
            w.open.bg_fill = BG_SELECTED;
            w.open.weak_bg_fill = BG_SELECTED;
            w.open.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
            w.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
            for state in [
                &mut w.noninteractive,
                &mut w.inactive,
                &mut w.hovered,
                &mut w.active,
                &mut w.open,
            ] {
                state.corner_radius = control_radius();
                state.expansion = 0.0;
            }
        });
    }
}

#[cfg(test)]
#[path = "tests/theme.rs"]
mod tests;
