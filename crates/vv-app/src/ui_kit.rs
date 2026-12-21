//! Shared Creator Flow UI components and Iconify vector icons.

#![allow(dead_code)]

use crate::theme;
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Layout, Margin, Pos2,
    Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    Success,
    Warning,
    Error,
    Accent,
    Neutral,
}

impl Tone {
    pub(crate) fn colors(self) -> (Color32, Color32) {
        match self {
            Self::Success => (theme::SUCCESS_SOFT, theme::SUCCESS),
            Self::Warning => (theme::WARNING_SOFT, theme::WARNING),
            Self::Error => (theme::ERROR_SOFT, theme::ERROR),
            Self::Accent => (theme::ACCENT_SOFT, theme::ACCENT_TEXT),
            Self::Neutral => (theme::BG_RAISED, theme::TEXT_SECONDARY),
        }
    }
}

pub(crate) type IconFn = fn(&egui::Painter, Rect, Color32);

pub(crate) fn heading(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(
        RichText::new(text)
            .size(theme::FONT_MODAL_TITLE)
            .strong()
            .color(theme::TEXT_PRIMARY),
    )
}

pub(crate) fn section_title(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .size(theme::FONT_SECTION)
        .strong()
        .color(theme::TEXT_PRIMARY)
}

pub(crate) fn hint(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .size(theme::FONT_SMALL)
        .color(theme::TEXT_SECONDARY)
}

pub(crate) fn status(ui: &mut Ui, tone: Tone, text: impl Into<String>) -> Response {
    let (_, fg) = tone.colors();
    ui.colored_label(fg, RichText::new(text).size(theme::FONT_BODY))
}

pub(crate) fn primary_button_widget(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text)
            .size(theme::FONT_BODY)
            .color(theme::ON_ACCENT),
    )
    .fill(theme::ACCENT)
    .corner_radius(theme::RADIUS_CONTROL)
    .min_size(vec2(0.0, theme::CONTROL_HEIGHT))
}

pub(crate) fn primary_button(ui: &mut Ui, text: impl Into<String>, enabled: bool) -> Response {
    primary_button_inner(
        ui,
        text.into(),
        None,
        enabled,
        theme::CONTROL_HEIGHT,
        theme::FONT_BODY,
        theme::SPACE_3,
        false,
    )
}

pub(crate) fn primary_button_tall(ui: &mut Ui, text: impl Into<String>, enabled: bool) -> Response {
    primary_button_inner(
        ui,
        text.into(),
        None,
        enabled,
        theme::CTA_HEIGHT,
        theme::FONT_SECTION,
        theme::SPACE_4,
        true,
    )
}

pub(crate) fn primary_icon_button(
    ui: &mut Ui,
    icon: IconFn,
    text: impl Into<String>,
    enabled: bool,
    height: f32,
) -> Response {
    primary_button_inner(
        ui,
        text.into(),
        Some(icon),
        enabled,
        height,
        theme::FONT_BODY,
        theme::SPACE_3,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn primary_button_inner(
    ui: &mut Ui,
    text: String,
    icon: Option<IconFn>,
    enabled: bool,
    height: f32,
    font_size: f32,
    pad_x: f32,
    full_width: bool,
) -> Response {
    let font = FontId::proportional(font_size);
    let galley = ui.painter().layout_no_wrap(text, font, theme::ON_ACCENT);
    let icon_size = 14.0;
    let icon_gap = if icon.is_some() { 6.0 } else { 0.0 };
    let content_w = galley.size().x
        + if icon.is_some() {
            icon_size + icon_gap
        } else {
            0.0
        };
    let width = if full_width {
        ui.available_width().max(content_w + pad_x * 2.0)
    } else {
        content_w + pad_x * 2.0
    };
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), sense);
    if enabled {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    let fill = if !enabled {
        theme::BG_RAISED
    } else if response.is_pointer_button_down_on() {
        theme::ACCENT
    } else if response.hovered() {
        theme::ACCENT_HOVER
    } else {
        theme::ACCENT
    };
    let fg = if enabled {
        theme::ON_ACCENT
    } else {
        theme::TEXT_DISABLED
    };
    let painter = ui.painter();
    painter.rect_filled(rect, theme::RADIUS_CONTROL, fill);
    let start_x = rect.center().x - content_w * 0.5;
    if let Some(paint_icon) = icon {
        let icon_rect = Rect::from_center_size(
            Pos2::new(start_x + icon_size * 0.5, rect.center().y),
            Vec2::splat(icon_size),
        );
        paint_icon(painter, icon_rect, fg);
    }
    let text_pos = Pos2::new(
        start_x
            + if icon.is_some() {
                icon_size + icon_gap
            } else {
                0.0
            },
        rect.center().y - galley.size().y * 0.5,
    );
    painter.galley(text_pos, galley, fg);
    response
}

pub(crate) fn secondary_button(ui: &mut Ui, text: impl Into<String>, enabled: bool) -> Response {
    let font = FontId::proportional(theme::FONT_BODY);
    let fg = if enabled {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_DISABLED
    };
    let galley = ui.painter().layout_no_wrap(text.into(), font, fg);
    let size = vec2(
        galley.size().x + theme::SPACE_3 * 2.0,
        theme::CONTROL_HEIGHT,
    );
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(size, sense);
    if enabled {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    let fill = if enabled && response.is_pointer_button_down_on() {
        theme::BG_SELECTED
    } else if enabled && response.hovered() {
        theme::BG_RAISED_HOVER
    } else {
        theme::BG_RAISED
    };
    let stroke_color = if enabled && response.hovered() {
        theme::BORDER_STRONG
    } else {
        theme::BORDER_SUBTLE
    };
    ui.painter().rect(
        rect,
        theme::RADIUS_CONTROL,
        fill,
        Stroke::new(1.0, stroke_color),
        StrokeKind::Inside,
    );
    let text_pos = rect.center() - galley.size() * 0.5;
    ui.painter().galley(text_pos, galley, fg);
    response
}

pub(crate) fn ghost_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    let font = FontId::proportional(theme::FONT_BODY);
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), font, theme::TEXT_SECONDARY);
    let size = vec2(
        galley.size().x + theme::SPACE_2 * 2.0,
        theme::CONTROL_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, theme::RADIUS_CONTROL, theme::BG_RAISED_HOVER);
    }
    let fg = if hovered {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_SECONDARY
    };
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, fg);
    response
}

pub(crate) fn destructive_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    let font = FontId::proportional(theme::FONT_BODY);
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), font, theme::ON_DESTRUCTIVE);
    let size = vec2(
        galley.size().x + theme::SPACE_3 * 2.0,
        theme::CONTROL_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let fill = if response.hovered() {
        theme::DESTRUCTIVE_HOVER
    } else {
        theme::DESTRUCTIVE
    };
    ui.painter().rect_filled(rect, theme::RADIUS_CONTROL, fill);
    ui.painter().galley(
        rect.center() - galley.size() * 0.5,
        galley,
        theme::ON_DESTRUCTIVE,
    );
    response
}

pub(crate) fn icon_button(
    ui: &mut Ui,
    size: f32,
    active: bool,
    paint_icon: IconFn,
    tooltip: &str,
) -> Response {
    let side = size.max(theme::CONTROL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    let (fill, stroke, fg) = if active {
        (
            theme::ACCENT_SOFT,
            Stroke::new(1.0, theme::ACCENT_BORDER),
            theme::ACCENT_TEXT,
        )
    } else if hovered {
        (theme::BG_RAISED_HOVER, Stroke::NONE, theme::TEXT_PRIMARY)
    } else {
        (Color32::TRANSPARENT, Stroke::NONE, theme::TEXT_SECONDARY)
    };
    ui.painter().rect(
        rect,
        theme::RADIUS_CONTROL,
        fill,
        stroke,
        StrokeKind::Inside,
    );
    let icon_rect =
        Rect::from_center_size(rect.center(), Vec2::splat((side * 0.5).clamp(14.0, 18.0)));
    paint_icon(ui.painter(), icon_rect, fg);
    response.on_hover_text(tooltip)
}

/// Compact vertical rail button with an inner left cyan indicator pill when active.
pub(crate) fn rail_button(
    ui: &mut Ui,
    size: f32,
    active: bool,
    paint_icon: IconFn,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    let (fill, stroke, fg) = if active {
        (
            theme::ACCENT_SOFT,
            Stroke::new(1.0, theme::ACCENT_BORDER),
            theme::ACCENT_TEXT,
        )
    } else if hovered {
        (theme::BG_RAISED_HOVER, Stroke::NONE, theme::TEXT_PRIMARY)
    } else {
        (Color32::TRANSPARENT, Stroke::NONE, theme::TEXT_SECONDARY)
    };
    ui.painter().rect(
        rect,
        theme::RADIUS_CONTROL,
        fill,
        stroke,
        StrokeKind::Inside,
    );
    if active {
        let pill = Rect::from_center_size(
            Pos2::new(rect.left() - 3.0, rect.center().y),
            vec2(2.5, 18.0),
        );
        ui.painter().rect_filled(pill, 2.0, theme::ACCENT);
    }
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(17.0));
    paint_icon(ui.painter(), icon_rect, fg);
    response.on_hover_text(tooltip)
}

pub(crate) fn card<R>(ui: &mut Ui, padding: f32, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::same(padding as i8))
        .show(ui, add_contents)
        .inner
}

pub(crate) fn inset_card<R>(
    ui: &mut Ui,
    padding: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    Frame::new()
        .fill(theme::BG_INSET)
        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::same(padding as i8))
        .show(ui, add_contents)
        .inner
}

pub(crate) fn selectable_card(
    ui: &mut Ui,
    selected: bool,
    padding: f32,
    add_contents: impl FnOnce(&mut Ui),
) -> Response {
    let target_w = ui.available_width().max(1.0);
    let frame_resp = Frame::new()
        .fill(if selected {
            theme::ACCENT_SOFT
        } else {
            theme::BG_INSET
        })
        .stroke(Stroke::new(
            1.0,
            if selected {
                theme::ACCENT
            } else {
                theme::BORDER_SUBTLE
            },
        ))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::same(padding as i8))
        .show(ui, |ui| {
            let inner_w = (target_w - padding * 2.0).max(1.0);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.vertical(add_contents);
        });
    let response = ui
        .interact(
            frame_resp.response.rect,
            frame_resp.response.id.with("sel_card"),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    if !selected && response.hovered() {
        ui.painter().rect_stroke(
            frame_resp.response.rect,
            theme::RADIUS_CARD,
            Stroke::new(1.0, theme::BORDER_STRONG),
            StrokeKind::Inside,
        );
    }
    response
}

pub(crate) fn status_pill(ui: &mut Ui, tone: Tone, label: &str, dot: bool) -> Response {
    let (bg, fg) = tone.colors();
    let font = FontId::proportional(theme::FONT_SMALL);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let dot_space = if dot { 10.0 } else { 0.0 };
    let size = vec2(galley.size().x + dot_space + 16.0, 20.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(99), bg);
    let mut x = rect.left() + 8.0;
    if dot {
        ui.painter()
            .circle_filled(Pos2::new(x + 3.0, rect.center().y), 3.0, fg);
        x += dot_space;
    }
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    response
}

pub(crate) fn section_header<R>(
    ui: &mut Ui,
    title: &str,
    right_action: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(24.0);
        ui.label(
            RichText::new(title)
                .size(theme::FONT_SECTION)
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), right_action)
            .inner
    })
    .inner
}

/// Recessed segmented control. Falls back to horizontal scroll rather than clipping labels.
pub(crate) fn segmented_control<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: impl std::hash::Hash + Copy + std::fmt::Debug,
    items: &[(T, &str)],
    value: &mut T,
) -> bool {
    let mut changed = false;
    let font = FontId::proportional(theme::FONT_BODY);
    let widths: Vec<f32> = items
        .iter()
        .map(|(_, label)| {
            ui.painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), theme::TEXT_PRIMARY)
                .size()
                .x
                + 20.0
        })
        .collect();
    let gap = 2.0;
    let pad = 2.0;
    let min_total: f32 =
        widths.iter().sum::<f32>() + gap * items.len().saturating_sub(1) as f32 + pad * 2.0;
    let available = ui.available_width();
    let overflows = min_total > available + 0.5;

    Frame::new()
        .fill(theme::BG_INSET)
        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::same(pad as i8))
        .show(ui, |ui| {
            let inner_w = (available - pad * 2.0).max(1.0);
            let mut draw_items = |ui: &mut Ui, expand: bool| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let item_w = if expand && !items.is_empty() {
                        let usable = inner_w - gap * (items.len() - 1) as f32;
                        let eq = usable / items.len() as f32;
                        let max_needed = widths.iter().copied().fold(0.0_f32, f32::max);
                        if eq >= max_needed { Some(eq) } else { None }
                    } else {
                        None
                    };
                    for ((item, label), needed) in items.iter().zip(&widths) {
                        let selected = *item == *value;
                        let w = item_w.unwrap_or(*needed);
                        let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        let fill = if selected {
                            theme::BG_RAISED
                        } else if resp.hovered() {
                            theme::BG_RAISED_HOVER
                        } else {
                            Color32::TRANSPARENT
                        };
                        let fg = if selected {
                            theme::ACCENT_TEXT
                        } else if resp.hovered() {
                            theme::TEXT_PRIMARY
                        } else {
                            theme::TEXT_SECONDARY
                        };
                        ui.painter().rect_filled(rect, 6.0, fill);
                        let galley =
                            ui.painter()
                                .layout_no_wrap((*label).to_owned(), font.clone(), fg);
                        ui.painter()
                            .galley(rect.center() - galley.size() * 0.5, galley, fg);
                        if resp.clicked() && !selected {
                            *value = *item;
                            changed = true;
                        }
                    }
                });
            };
            if overflows {
                egui::ScrollArea::horizontal()
                    .id_salt(Id::new(id))
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| draw_items(ui, false));
            } else {
                draw_items(ui, true);
            }
        });
    changed
}

pub(crate) fn toggle_switch(ui: &mut Ui, value: &mut bool) -> Response {
    let size = vec2(34.0, 18.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let mut response = response.on_hover_cursor(CursorIcon::PointingHand);
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let track = if *value {
        theme::ACCENT
    } else if response.hovered() {
        theme::BG_RAISED_HOVER
    } else {
        theme::BG_RAISED
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        track,
        Stroke::new(
            1.0,
            if *value {
                theme::ACCENT
            } else {
                theme::BORDER_SUBTLE
            },
        ),
        StrokeKind::Inside,
    );
    let knob_x = if *value {
        rect.right() - 9.0
    } else {
        rect.left() + 9.0
    };
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 7.0, Color32::WHITE);
    response
}

pub(crate) struct SearchFieldResponse {
    pub changed: bool,
    pub submitted: bool,
    pub trailing_clicked: bool,
    pub response: Response,
}

/// Recessed search input with vector magnifier, clear button, and optional trailing icon button.
#[allow(clippy::too_many_arguments)]
pub(crate) fn search_field(
    ui: &mut Ui,
    query: &mut String,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    hint: &str,
    trailing_icon: Option<(IconFn, Color32, &str)>,
) -> SearchFieldResponse {
    let before = query.clone();
    let mut submitted = false;
    let mut trailing_clicked = false;
    let edit_id = ui.make_persistent_id(Id::new(id_salt));
    let focused = ui.memory(|m| m.has_focus(edit_id));
    let frame_stroke = if focused {
        Stroke::new(1.0, theme::ACCENT_BORDER)
    } else {
        Stroke::new(1.0, theme::BORDER_SUBTLE)
    };
    let mut edit_response = None;
    Frame::new()
        .fill(theme::BG_INSET)
        .stroke(frame_stroke)
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::symmetric(theme::SPACE_2 as i8, 0))
        .show(ui, |ui| {
            ui.set_height(theme::FIELD_HEIGHT);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                icons::search(ui.painter(), icon_rect, theme::TEXT_DISABLED);
                let trailing_w = if trailing_icon.is_some() { 26.0 } else { 0.0 };
                let clear_w = if !query.is_empty() { 20.0 } else { 0.0 };
                let text_w = (ui.available_width() - trailing_w - clear_w).max(24.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(query)
                        .id(edit_id)
                        .frame(Frame::NONE)
                        .hint_text(RichText::new(hint).color(theme::TEXT_DISABLED))
                        .desired_width(text_w),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submitted = true;
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    query.clear();
                }
                edit_response = Some(resp);
                if !query.is_empty() {
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    let cresp = cresp.on_hover_cursor(CursorIcon::PointingHand);
                    if cresp.hovered() {
                        ui.painter().rect_filled(cr, 4.0, theme::BG_RAISED_HOVER);
                    }
                    icons::x(
                        ui.painter(),
                        Rect::from_center_size(cr.center(), Vec2::splat(11.0)),
                        if cresp.hovered() {
                            theme::TEXT_PRIMARY
                        } else {
                            theme::TEXT_DISABLED
                        },
                    );
                    if cresp.clicked() {
                        query.clear();
                    }
                }
                if let Some((icon_fn, color, tooltip)) = trailing_icon {
                    let (tr, tresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                    let tresp = tresp.on_hover_cursor(CursorIcon::PointingHand);
                    if tresp.hovered() {
                        ui.painter().rect_filled(tr, 5.0, theme::BG_RAISED_HOVER);
                    }
                    icon_fn(
                        ui.painter(),
                        Rect::from_center_size(tr.center(), Vec2::splat(14.0)),
                        color,
                    );
                    if tresp.on_hover_text(tooltip).clicked() {
                        trailing_clicked = true;
                    }
                }
            });
        });
    SearchFieldResponse {
        changed: *query != before,
        submitted,
        trailing_clicked,
        response: edit_response.expect("search text edit rendered"),
    }
}

pub(crate) fn collapsible_section<R>(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    title: &str,
    subtitle: Option<&str>,
    default_open: bool,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let id = ui.make_persistent_id(Id::new(id_salt));
    let mut open = ui
        .ctx()
        .data_mut(|d| *d.get_persisted_mut_or(id, default_open));
    let mut out = None;
    Frame::new()
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
        .corner_radius(theme::card_radius())
        .show(ui, |ui| {
            let (header_rect, header_resp) =
                ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
            let header_resp = header_resp.on_hover_cursor(CursorIcon::PointingHand);
            if header_resp.clicked() {
                open = !open;
                ui.ctx().data_mut(|d| d.insert_persisted(id, open));
            }
            ui.painter().rect_filled(
                header_rect,
                if open {
                    CornerRadius {
                        nw: theme::RADIUS_CARD as u8,
                        ne: theme::RADIUS_CARD as u8,
                        sw: 0,
                        se: 0,
                    }
                } else {
                    theme::card_radius()
                },
                if header_resp.hovered() {
                    theme::BG_RAISED
                } else {
                    theme::BG_INSET
                },
            );
            let chev_rect = Rect::from_center_size(
                Pos2::new(header_rect.left() + 18.0, header_rect.center().y),
                Vec2::splat(13.0),
            );
            let fg = if open || header_resp.hovered() {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            };
            if open {
                icons::chevron_down(ui.painter(), chev_rect, fg);
            } else {
                icons::chevron_right(ui.painter(), chev_rect, fg);
            }
            ui.painter().text(
                Pos2::new(header_rect.left() + 32.0, header_rect.center().y),
                Align2::LEFT_CENTER,
                title,
                FontId::proportional(theme::FONT_BODY),
                fg,
            );
            if let Some(sub) = subtitle {
                ui.painter().text(
                    Pos2::new(header_rect.right() - theme::SPACE_4, header_rect.center().y),
                    Align2::RIGHT_CENTER,
                    sub,
                    FontId::proportional(theme::FONT_SMALL),
                    theme::TEXT_DISABLED,
                );
            }
            if open {
                ui.painter().hline(
                    header_rect.x_range(),
                    header_rect.bottom(),
                    Stroke::new(1.0, theme::BORDER_SUBTLE),
                );
                Frame::new()
                    .inner_margin(Margin::same(theme::SPACE_4 as i8))
                    .show(ui, |ui| {
                        out = Some(add_contents(ui));
                    });
            }
        });
    out
}

pub(crate) fn modal_frame() -> Frame {
    Frame::new()
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
        .corner_radius(theme::modal_radius())
        .shadow(theme::modal_shadow())
        .inner_margin(Margin::same(theme::SPACE_4 as i8))
}

/// Centered modal shell with dimmed backdrop, fixed header, scrollable body, and optional footer.
pub(crate) fn modal_shell(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    size: Vec2,
    open: &mut bool,
    footer: Option<&mut dyn FnMut(&mut Ui)>,
    body: impl FnOnce(&mut Ui),
) {
    modal_shell_inner(ctx, id, title, size, open, footer, true, body);
}

/// Same frame/header/footer as `modal_shell`, without an outer ScrollArea so callers manage split panes.
pub(crate) fn modal_shell_custom(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    size: Vec2,
    open: &mut bool,
    footer: Option<&mut dyn FnMut(&mut Ui)>,
    body: impl FnOnce(&mut Ui),
) {
    modal_shell_inner(ctx, id, title, size, open, footer, false, body);
}

#[allow(clippy::too_many_arguments)]
fn modal_shell_inner(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    size: Vec2,
    open: &mut bool,
    footer: Option<&mut dyn FnMut(&mut Ui)>,
    scroll_body: bool,
    body: impl FnOnce(&mut Ui),
) {
    if !*open {
        return;
    }
    let viewport = ctx.content_rect().size();
    let clamped = vec2(
        size.x.min((viewport.x - theme::SPACE_6).max(280.0)),
        size.y.min((viewport.y - theme::SPACE_6).max(200.0)),
    );
    let mut close_clicked = false;
    let modal = egui::Modal::new(Id::new(id))
        .backdrop_color(theme::MODAL_SCRIM)
        .frame(
            Frame::new()
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                .corner_radius(theme::modal_radius())
                .shadow(theme::modal_shadow()),
        )
        .show(ctx, |ui| {
            ui.set_min_size(clamped);
            ui.set_max_size(clamped);
            let full = ui.max_rect();
            let header_h = 48.0;
            let footer_h = if footer.is_some() { 56.0 } else { 0.0 };
            let header_rect = full.with_max_y(full.top() + header_h);
            let footer_rect = full.with_min_y(full.bottom() - footer_h);
            let body_rect = Rect::from_min_max(
                Pos2::new(full.left(), header_rect.bottom()),
                Pos2::new(full.right(), footer_rect.top()),
            );

            // Header.
            let mut h_ui = ui.new_child(egui::UiBuilder::new().max_rect(header_rect));
            Frame::new()
                .inner_margin(Margin::symmetric(theme::SPACE_4 as i8, 0))
                .show(&mut h_ui, |ui| {
                    ui.set_height(header_h);
                    ui.horizontal_centered(|ui| {
                        ui.label(
                            RichText::new(title)
                                .size(theme::FONT_MODAL_TITLE)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(ui, theme::CONTROL_HEIGHT, false, icons::x, "").clicked()
                            {
                                close_clicked = true;
                            }
                        });
                    });
                });
            ui.painter().hline(
                header_rect.x_range(),
                header_rect.bottom(),
                Stroke::new(1.0, theme::BORDER_SUBTLE),
            );

            // Body (scrollable by default, or caller-managed split pane).
            let mut b_ui = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));
            b_ui.set_clip_rect(body_rect.intersect(ui.clip_rect()));
            if scroll_body {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(&mut b_ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin::same(theme::SPACE_4 as i8))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                body(ui);
                            });
                    });
            } else {
                body(&mut b_ui);
            }

            // Optional fixed footer.
            if let Some(footer_fn) = footer {
                ui.painter().hline(
                    footer_rect.x_range(),
                    footer_rect.top(),
                    Stroke::new(1.0, theme::BORDER_SUBTLE),
                );
                let mut f_ui = ui.new_child(egui::UiBuilder::new().max_rect(footer_rect));
                Frame::new()
                    .inner_margin(Margin::symmetric(theme::SPACE_4 as i8, 0))
                    .show(&mut f_ui, |ui| {
                        ui.set_height(footer_h);
                        ui.horizontal_centered(|ui| {
                            footer_fn(ui);
                        });
                    });
            }
        });
    if close_clicked || modal.should_close() {
        *open = false;
    }
}

/// UI icons backed by bundled Iconify SVGs (`lucide:`).
pub(crate) mod icons {
    use super::*;
    use crate::iconify::{Icon, paint};

    pub(crate) fn home(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::House, c);
    }

    pub(crate) fn search(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Search, c);
    }

    pub(crate) fn zoom(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::ZoomIn, c);
    }

    pub(crate) fn plus(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Plus, c);
    }

    pub(crate) fn upload(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Upload, c);
    }

    pub(crate) fn download(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Download, c);
    }

    pub(crate) fn play(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Play, c);
    }

    pub(crate) fn pause(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Pause, c);
    }

    pub(crate) fn film(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Film, c);
    }

    pub(crate) fn spark(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Sparkles, c);
    }

    pub(crate) fn lightbulb(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Lightbulb, c);
    }

    pub(crate) fn layers(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Layers, c);
    }

    pub(crate) fn wand(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::WandSparkles, c);
    }

    pub(crate) fn transition(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Blend, c);
    }

    pub(crate) fn smile(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Smile, c);
    }

    pub(crate) fn sliders(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::SlidersVertical, c);
    }

    pub(crate) fn wave(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::AudioLines, c);
    }

    pub(crate) fn subtitles(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Captions, c);
    }

    pub(crate) fn palette(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Palette, c);
    }

    pub(crate) fn gear(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Settings, c);
    }

    pub(crate) fn check(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Check, c);
    }

    pub(crate) fn x(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::X, c);
    }

    pub(crate) fn chevron_down(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::ChevronDown, c);
    }

    pub(crate) fn chevron_right(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::ChevronRight, c);
    }

    pub(crate) fn scissors(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Scissors, c);
    }

    pub(crate) fn trash(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Trash2, c);
    }

    pub(crate) fn undo(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Undo2, c);
    }

    pub(crate) fn redo(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Redo2, c);
    }

    pub(crate) fn reset(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::RotateCcw, c);
    }

    pub(crate) fn mic(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Mic, c);
    }

    pub(crate) fn magnet(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Magnet, c);
    }

    pub(crate) fn link(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Link2, c);
    }

    pub(crate) fn maximize(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Maximize2, c);
    }

    pub(crate) fn fit(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Scan, c);
    }

    pub(crate) fn guides(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Frame, c);
    }

    pub(crate) fn safe_zone(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Smartphone, c);
    }

    pub(crate) fn quality(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::SignalHigh, c);
    }

    pub(crate) fn ratio(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Ratio, c);
    }

    pub(crate) fn detach(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::ExternalLink, c);
    }

    pub(crate) fn monitor(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Monitor, c);
    }

    pub(crate) fn more(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::EllipsisVertical, c);
    }

    pub(crate) fn filter(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Funnel, c);
    }

    pub(crate) fn star(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Star, c);
    }

    pub(crate) fn folder(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Folder, c);
    }

    pub(crate) fn library(p: &egui::Painter, r: Rect, c: Color32) {
        paint(p, r, Icon::Library, c);
    }
}

#[cfg(test)]
#[path = "tests/ui_kit.rs"]
mod tests;
