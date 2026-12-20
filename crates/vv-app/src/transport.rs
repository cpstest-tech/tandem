//! Playback bar under the viewer: playhead, in/out markers and play/pause
//! button. It serves both the preview of a media pool item (in/out = the
//! portion to bring onto the timeline) and the timeline (in/out = the
//! portion to export).

use vv_core::FrameIdx;

/// In/out markers: an unset In follows the start of the bar, and an unset Out
/// follows its end when the content duration changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MarkRange {
    pub mark_in: Option<FrameIdx>,
    /// Exclusive: "o" on frame `p` includes it.
    pub mark_out: Option<FrameIdx>,
}

impl MarkRange {
    /// Effective `(in, out)` within `0..=total`, with `in <= out`.
    pub fn resolve(&self, total: FrameIdx) -> (FrameIdx, FrameIdx) {
        let total = total.max(0);
        let out = self.mark_out.unwrap_or(total).clamp(0, total);
        let mark_in = self.mark_in.unwrap_or(0).clamp(0, out);
        (mark_in, out)
    }

    pub fn set_in(&mut self, frame: FrameIdx, total: FrameIdx) {
        let frame = frame.clamp(0, total.max(0));
        self.mark_in = Some(frame);
        if self.mark_out.is_some_and(|out| out <= frame) {
            self.mark_out = None;
        }
    }

    pub fn set_out(&mut self, frame: FrameIdx, total: FrameIdx) {
        let out = (frame + 1).clamp(0, total.max(0));
        self.mark_out = Some(out);
        if self.mark_in.is_some_and(|mark_in| mark_in >= out) {
            self.mark_in = None;
        }
    }

    pub fn clear_in(&mut self) {
        self.mark_in = None;
    }

    pub fn clear_out(&mut self) {
        self.mark_out = None;
    }

    pub fn clear_all(&mut self) {
        *self = Self::default();
    }

    pub fn is_full(&self, total: FrameIdx) -> bool {
        self.resolve(total) == (0, total.max(0))
    }
}

#[derive(Default)]
pub struct TransportResponse {
    pub seek: Option<FrameIdx>,
    pub scrubbing: bool,
    /// New `(in, out)` while a marker handle is dragged.
    pub marks: Option<(FrameIdx, FrameIdx)>,
    pub toggle_play: bool,
    pub fit_view: bool,
    pub zoom_preset: Option<f32>,
    pub toggle_guides: bool,
    pub toggle_fullscreen: bool,
    pub ratio: Option<crate::first_media::Ratio>,
    pub quality: Option<crate::settings::PreviewResolution>,
    /// `Some(None)` switches the safe zones off.
    pub safe_zones: Option<Option<String>>,
}

/// Current values shown checked in the Player's menus.
#[derive(Clone)]
pub struct PlayerOptions {
    pub ratio: crate::first_media::Ratio,
    pub quality: crate::settings::PreviewResolution,
    /// Index into `safe_zone_platforms` when the overlay is on.
    pub safe_zones: Option<usize>,
    /// (id, name)
    pub safe_zone_platforms: Vec<(String, String)>,
    pub zoom_label: Option<String>,
    pub zoom_current: Option<f32>,
    pub zoom_is_fit: bool,
    pub guides_on: bool,
    pub show_guides: bool,
}

const BAR_HEIGHT: f32 = 30.0;
const TRACK_Y: f32 = 12.0;
const SIDE_PADDING: f32 = 10.0;
const CONTROL_BAR_HEIGHT: f32 = 44.0;
/// Seek bar plus control bar, without the item spacing between them.
pub const HEIGHT: f32 = BAR_HEIGHT + CONTROL_BAR_HEIGHT;
/// Half width of the grab area of an in/out handle.
const HANDLE_GRAB: f32 = 7.0;

/// `total` frames of content; the playhead can sit on `0..total`.
pub fn show_transport(
    ui: &mut egui::Ui,
    total: FrameIdx,
    playhead: FrameIdx,
    marks: (FrameIdx, FrameIdx),
    playing: bool,
    fps: f64,
    options: PlayerOptions,
) -> TransportResponse {
    let mut response = TransportResponse::default();
    let (rect, bar_resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), BAR_HEIGHT),
        egui::Sense::click_and_drag(),
    );
    let track = egui::Rect::from_min_max(
        egui::pos2(rect.left() + SIDE_PADDING, rect.top() + TRACK_Y - 2.0),
        egui::pos2(rect.right() - SIDE_PADDING, rect.top() + TRACK_Y + 2.0),
    );
    let span = total.max(1) as f32;
    let x_of =
        |frame: FrameIdx| track.left() + track.width() * (frame as f32 / span).clamp(0.0, 1.0);

    let (mark_in, mark_out) = marks;
    let handle_rect = |frame: FrameIdx| {
        egui::Rect::from_x_y_ranges(
            x_of(frame) - HANDLE_GRAB..=x_of(frame) + HANDLE_GRAB,
            track.top() - 4.0..=rect.bottom(),
        )
    };
    let handle_at = |pos: egui::Pos2| {
        // Both at the same spot: the one that can still move inwards.
        let on_in = handle_rect(mark_in).contains(pos);
        let on_out = handle_rect(mark_out).contains(pos);
        match (on_in, on_out) {
            (true, true) => Some(pos.x >= x_of(mark_in)),
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    };
    let grabbed_id = bar_resp.id.with("grabbed_mark");
    let mut grabbed: Option<bool> = ui.data(|d| d.get_temp(grabbed_id));
    if bar_resp.is_pointer_button_down_on() {
        if grabbed.is_none() && total > 0 {
            grabbed = ui.input(|i| i.pointer.press_origin()).and_then(handle_at);
        }
    } else {
        grabbed = None;
    }
    ui.data_mut(|d| d.insert_temp(grabbed_id, grabbed));
    if grabbed.is_some()
        || bar_resp
            .hover_pos()
            .is_some_and(|p| total > 0 && handle_at(p).is_some())
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    response.scrubbing = bar_resp.is_pointer_button_down_on();
    if total > 0
        && let Some(pos) = bar_resp.interact_pointer_pos()
    {
        let frac = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
        let at = (frac * span).round() as FrameIdx;
        // The playhead shows the frame the handle now cuts at.
        let frame = match grabbed {
            Some(true) => {
                let new_in = at.min(mark_out - 1).max(0);
                response.marks = Some((new_in, mark_out));
                new_in
            }
            Some(false) => {
                let new_out = at.max(mark_in + 1).min(total);
                response.marks = Some((mark_in, new_out));
                new_out - 1
            }
            None => at.min(total - 1),
        };
        if frame != playhead {
            response.seek = Some(frame);
        }
    }

    let painter = ui.painter_at(rect);
    painter.rect_filled(track, 2.0, crate::theme::BG_RAISED);
    // Only tint the In/Out range subtly when trimmed; fill only played progress in solid accent.
    if mark_in > 0 || mark_out < total {
        let region = egui::Rect::from_min_max(
            egui::pos2(x_of(mark_in), track.top()),
            egui::pos2(x_of(mark_out), track.bottom()),
        );
        painter.rect_filled(region, 2.0, crate::theme::ACCENT_SOFT);
    }
    if total > 0 {
        let played_end = x_of(playhead.clamp(0, total)).max(track.left());
        if played_end > track.left() {
            let played = egui::Rect::from_min_max(
                track.left_top(),
                egui::pos2(played_end, track.bottom()),
            );
            painter.rect_filled(played, 2.0, crate::theme::ACCENT);
        }
    }

    let marker_color = crate::theme::TEXT_SECONDARY;
    for (frame, is_in) in [(mark_in, true), (mark_out, false)] {
        let x = x_of(frame);
        painter.vline(
            x,
            track.top()..=track.bottom() + 6.0,
            egui::Stroke::new(1.0, marker_color),
        );
        // Flag pointing towards the inside of the region.
        let flag_w = if is_in { 6.0 } else { -6.0 };
        let top = track.bottom() + 5.0;
        let mut points = vec![
            egui::pos2(x, top),
            egui::pos2(x + flag_w, top + 2.5),
            egui::pos2(x + flag_w, top + 8.5),
            egui::pos2(x, top + 8.5),
        ];
        if !is_in {
            points.reverse();
        }
        painter.add(egui::Shape::convex_polygon(
            points,
            marker_color,
            egui::Stroke::NONE,
        ));
    }

    let playhead_color = crate::theme::PLAYHEAD;
    let px = x_of(playhead);
    painter.vline(
        px,
        rect.top() + 3.0..=track.bottom() + 3.0,
        egui::Stroke::new(1.5, playhead_color),
    );
    painter.circle_filled(egui::pos2(px, track.center().y), 5.5, playhead_color);

    show_control_bar(ui, total, playhead, fps, playing, options, &mut response);

    response
}

/// Unified square icon-only button matching every control in the Player transport bar.
fn bar_icon_button(
    ui: &mut egui::Ui,
    icon: crate::ui_kit::IconFn,
    active: bool,
    enabled: bool,
    hint: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::Vec2::splat(28.0),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let response = if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    let hovered = enabled && response.hovered();
    let (fill, stroke, fg) = if !enabled {
        (
            crate::theme::BG_RAISED,
            egui::Stroke::new(1.0, crate::theme::BORDER_SUBTLE),
            crate::theme::TEXT_DISABLED,
        )
    } else if active {
        (
            crate::theme::ACCENT_SOFT,
            egui::Stroke::new(1.0, crate::theme::ACCENT_BORDER),
            crate::theme::ACCENT_TEXT,
        )
    } else if hovered {
        (
            crate::theme::BG_RAISED_HOVER,
            egui::Stroke::new(1.0, crate::theme::BORDER_STRONG),
            crate::theme::TEXT_PRIMARY,
        )
    } else {
        (
            crate::theme::BG_RAISED,
            egui::Stroke::new(1.0, crate::theme::BORDER_SUBTLE),
            crate::theme::TEXT_SECONDARY,
        )
    };
    ui.painter().rect(
        rect,
        crate::theme::RADIUS_CONTROL,
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    icon(
        ui.painter(),
        egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(14.0)),
        fg,
    );
    response.on_hover_text(hint)
}

fn bar_icon_menu(
    ui: &mut egui::Ui,
    icon: crate::ui_kit::IconFn,
    active: bool,
    enabled: bool,
    hint: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let response = bar_icon_button(ui, icon, active, enabled, hint);
    if enabled {
        egui::Popup::menu(&response).show(add_contents);
    }
}

fn show_control_bar(
    ui: &mut egui::Ui,
    total: FrameIdx,
    playhead: FrameIdx,
    fps: f64,
    playing: bool,
    options: PlayerOptions,
    response: &mut TransportResponse,
) {
    let (bar, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), CONTROL_BAR_HEIGHT),
        egui::Sense::hover(),
    );
    let enabled = total > 0;
    let fps = fps.max(1e-9);
    let tc =
        |frames: FrameIdx| crate::timeline_ui::format_timecode(frames.max(0) as f64 / fps, fps);
    let font = egui::FontId::proportional(crate::theme::FONT_BODY);
    let painter = ui.painter();
    let (current_color, total_color) = if enabled {
        (crate::theme::ACCENT_TEXT, crate::theme::TEXT_DISABLED)
    } else {
        (crate::theme::TEXT_DISABLED, crate::theme::TEXT_DISABLED)
    };
    let left_text = tc(playhead);
    let total_text = format!("/ {}", tc(total));
    let left_galley = painter.layout_no_wrap(left_text, font.clone(), current_color);
    let total_galley = painter.layout_no_wrap(total_text, font, total_color);

    let right_width_id = ui.id().with("control_bar_right_width");
    let right_width: f32 = ui.data(|d| d.get_temp(right_width_id)).unwrap_or(0.0);
    let half = 17.0 + crate::theme::SPACE_2;
    let needed_for_total = crate::theme::SPACE_3
        + left_galley.size().x
        + 4.0
        + total_galley.size().x
        + half * 2.0
        + right_width
        + crate::theme::SPACE_3;
    let show_total = bar.width() >= needed_for_total;

    let left_pos = egui::pos2(
        bar.left() + crate::theme::SPACE_3,
        bar.center().y - left_galley.size().y * 0.5,
    );
    let left = egui::Rect::from_min_size(left_pos, left_galley.size());
    painter.galley(left_pos, left_galley, current_color);
    let timecode = if show_total {
        let total_pos = egui::pos2(
            left.right() + 4.0,
            bar.center().y - total_galley.size().y * 0.5,
        );
        let rect = egui::Rect::from_min_size(total_pos, total_galley.size());
        painter.galley(total_pos, total_galley, total_color);
        rect
    } else {
        left
    };

    let max_x = bar.right() - crate::theme::SPACE_3 - right_width - half;
    let play_x = bar.center().x.min(max_x).max(timecode.right() + half);
    let play_rect = egui::Rect::from_center_size(
        egui::pos2(play_x, bar.center().y),
        egui::Vec2::splat(34.0),
    );
    let play = ui
        .interact(play_rect, ui.id().with("play_button"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let play_fill = if enabled && play.is_pointer_button_down_on() {
        crate::theme::BG_SELECTED
    } else if enabled && play.hovered() {
        crate::theme::BG_RAISED_HOVER
    } else {
        crate::theme::BG_RAISED
    };
    let play_stroke = if enabled && play.hovered() {
        crate::theme::ACCENT_BORDER
    } else {
        crate::theme::BORDER_STRONG
    };
    ui.painter().circle(
        play_rect.center(),
        17.0,
        play_fill,
        egui::Stroke::new(1.0, play_stroke),
    );
    let color = if !enabled {
        crate::theme::TEXT_DISABLED
    } else {
        crate::theme::TEXT_PRIMARY
    };
    let icon_center = if playing {
        play_rect.center()
    } else {
        play_rect.center() + egui::vec2(1.0, 0.0)
    };
    let icon_rect = egui::Rect::from_center_size(icon_center, egui::Vec2::splat(14.0));
    if playing {
        crate::ui_kit::icons::pause(ui.painter(), icon_rect, color);
    } else {
        crate::ui_kit::icons::play(ui.painter(), icon_rect, color);
    }
    if play.on_hover_text(t!("transport.play_hint")).clicked() {
        response.toggle_play = true;
    }

    let right = egui::Rect::from_min_max(
        egui::pos2(play_rect.right() + crate::theme::SPACE_2, bar.top()),
        egui::pos2(bar.right() - crate::theme::SPACE_3, bar.bottom()),
    );
    let mut right_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right_ui.set_clip_rect(right.intersect(ui.clip_rect()));
    let ui = &mut right_ui;
    ui.spacing_mut().item_spacing.x = 4.0;

    if bar_icon_button(
        ui,
        crate::ui_kit::icons::maximize,
        false,
        true,
        &t!("player.fullscreen"),
    )
    .clicked()
    {
        response.toggle_fullscreen = true;
    }
    let has_zoom = options.zoom_label.is_some();
    bar_icon_menu(
        ui,
        crate::ui_kit::icons::zoom,
        false,
        has_zoom,
        &t!("viewer.zoom_hint"),
        |ui| {
            if ui
                .add(egui::Button::selectable(
                    options.zoom_is_fit,
                    t!("viewer.zoom_fit"),
                ))
                .clicked()
            {
                response.fit_view = true;
                ui.close();
            }
            ui.separator();
            let current = options.zoom_current.unwrap_or(1.0);
            for preset in crate::viewer_zoom::PRESETS {
                let percent = crate::viewer_zoom::percent_label(preset);
                let label = if (preset - 1.0).abs() < 1e-4 {
                    t!("viewer.zoom_actual", percent = percent)
                } else {
                    percent.into()
                };
                let selected = !options.zoom_is_fit && (current - preset).abs() < 1e-4;
                if ui
                    .add(egui::Button::selectable(selected, label))
                    .clicked()
                {
                    response.zoom_preset = Some(preset);
                    ui.close();
                }
            }
        },
    );
    bar_icon_menu(
        ui,
        crate::ui_kit::icons::ratio,
        options.ratio != crate::first_media::Ratio::Original,
        true,
        &t!("player.ratio"),
        |ui| {
            for ratio in crate::first_media::Ratio::MENU {
                let label = ratio
                    .label()
                    .map_or_else(|| t!("player.original").into_owned(), str::to_owned);
                if ui
                    .add(egui::Button::selectable(options.ratio == ratio, label))
                    .clicked()
                {
                    response.ratio = Some(ratio);
                    ui.close();
                }
            }
        },
    );
    let quality_tip = format!(
        "{}: {}",
        t!("menu.preview_resolution"),
        t!(format!("menu.preview_resolution_{}", options.quality.id()))
    );
    bar_icon_menu(
        ui,
        crate::ui_kit::icons::quality,
        options.quality != crate::settings::PreviewResolution::Full,
        true,
        &quality_tip,
        |ui| {
            for quality in crate::settings::PreviewResolution::ALL {
                let label = t!(format!("menu.preview_resolution_{}", quality.id()));
                if ui
                    .add(egui::Button::selectable(options.quality == quality, label))
                    .clicked()
                {
                    response.quality = Some(quality);
                    ui.close();
                }
            }
        },
    );
    safe_zones_menu(ui, &options, response);
    if options.show_guides
        && bar_icon_button(
            ui,
            crate::ui_kit::icons::guides,
            options.guides_on,
            true,
            &t!("toolbar.transform_overlay"),
        )
        .clicked()
    {
        response.toggle_guides = true;
    }

    let used = ui.min_rect().width();
    if (used - right_width).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(right_width_id, used));
        ui.ctx().request_repaint();
    }
}

/// One icon button: same rounded-square style as all neighboring Player controls.
fn safe_zones_menu(ui: &mut egui::Ui, options: &PlayerOptions, response: &mut TransportResponse) {
    let chosen = options
        .safe_zones
        .and_then(|i| options.safe_zone_platforms.get(i));
    let (rect, button) = ui.allocate_exact_size(egui::Vec2::splat(28.0), egui::Sense::click());
    let button = button.on_hover_cursor(egui::CursorIcon::PointingHand);
    let active = chosen.is_some();
    let (fill, stroke, color) = if active {
        (
            crate::theme::ACCENT_SOFT,
            egui::Stroke::new(1.0, crate::theme::ACCENT_BORDER),
            crate::theme::ACCENT_TEXT,
        )
    } else if button.hovered() {
        (
            crate::theme::BG_RAISED_HOVER,
            egui::Stroke::new(1.0, crate::theme::BORDER_STRONG),
            crate::theme::TEXT_PRIMARY,
        )
    } else {
        (
            crate::theme::BG_RAISED,
            egui::Stroke::new(1.0, crate::theme::BORDER_SUBTLE),
            crate::theme::TEXT_SECONDARY,
        )
    };
    ui.painter().rect(
        rect,
        crate::theme::RADIUS_CONTROL,
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    match chosen {
        Some((id, _)) if crate::safe_zones::paint_icon(ui.painter(), rect.center(), id, color) => {}
        _ => crate::ui_kit::icons::safe_zone(
            ui.painter(),
            egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(14.0)),
            color,
        ),
    }
    let button = button.on_hover_text(t!("player.safe_zones"));
    egui::Popup::menu(&button).show(|ui| {
        if menu_row(
            ui,
            chosen.is_none(),
            &t!("player.safe_zones_off"),
            |p, c, color| {
                crate::ui_kit::icons::safe_zone(
                    p,
                    egui::Rect::from_center_size(c, egui::Vec2::splat(14.0)),
                    color,
                );
            },
        )
        .clicked()
        {
            response.safe_zones = Some(None);
        }
        for (i, (id, name)) in options.safe_zone_platforms.iter().enumerate() {
            let row = menu_row(ui, options.safe_zones == Some(i), name, |p, c, color| {
                crate::safe_zones::paint_icon(p, c, id, color);
            });
            if row.clicked() {
                response.safe_zones = Some(Some(id.clone()));
            }
        }
    });
}

fn menu_row(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    icon: impl FnOnce(&egui::Painter, egui::Pos2, egui::Color32),
) -> egui::Response {
    let height = crate::theme::CONTROL_HEIGHT;
    let (rect, row) = ui.allocate_exact_size(egui::vec2(170.0, height), egui::Sense::click());
    let visuals = ui.style().interact_selectable(&row, selected);
    if selected || row.hovered() {
        ui.painter()
            .rect_filled(rect, crate::theme::RADIUS_CONTROL, visuals.weak_bg_fill);
    }
    let color = if selected {
        crate::theme::ACCENT
    } else {
        visuals.text_color()
    };
    icon(
        ui.painter(),
        rect.left_center() + egui::vec2(14.0, 0.0),
        color,
    );
    ui.painter().text(
        rect.left_center() + egui::vec2(30.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(crate::theme::FONT_BODY),
        visuals.text_color(),
    );
    row
}

#[cfg(test)]
#[path = "tests/transport.rs"]
mod tests;
