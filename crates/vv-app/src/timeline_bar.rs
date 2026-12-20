//! Command bar above the timeline, the empty-timeline placeholder and the
//! hand-drawn icons shared with the track headers (some platforms lack the
//! glyphs in egui's fonts).

use crate::settings::{Action, Keymap};
use crate::theme;
use crate::timeline_ui::{TimelineCommand, TimelineDrag, TimelineState, TimelineTool};

type PaintIcon = dyn Fn(&egui::Painter, egui::Pos2, egui::Color32);

const BUTTON_SIZE: egui::Vec2 = egui::vec2(28.0, 26.0);
const ZOOM_SLIDER_WIDTH: f32 = 96.0;
const ZOOM_STEP: f32 = 0.1;
const TOOL_ROW_SIZE: egui::Vec2 = egui::vec2(200.0, 28.0);

const TOOLS: [(TimelineTool, Action); 7] = [
    (TimelineTool::Select, Action::SelectTool),
    (TimelineTool::Blade, Action::BladeTool),
    (TimelineTool::SelectLeft, Action::SelectLeftTool),
    (TimelineTool::SelectRight, Action::SelectRightTool),
    (TimelineTool::Slip, Action::SlipTool),
    (TimelineTool::Ripple, Action::RippleTool),
    (TimelineTool::Range, Action::RangeTool),
];

fn tool_label(tool: TimelineTool) -> std::borrow::Cow<'static, str> {
    match tool {
        TimelineTool::Select => t!("timeline_bar.mode_select"),
        TimelineTool::Blade => t!("timeline_bar.mode_blade"),
        TimelineTool::SelectLeft => t!("timeline_bar.mode_select_left"),
        TimelineTool::SelectRight => t!("timeline_bar.mode_select_right"),
        TimelineTool::Slip => t!("timeline_bar.mode_slip"),
        TimelineTool::Ripple => t!("timeline_bar.mode_ripple"),
        TimelineTool::Range => t!("timeline_bar.mode_range"),
    }
}

/// The bar above the timeline. Requests go to `state.commands`, the
/// toggles are flipped in place.
pub(crate) fn show_bar(
    ui: &mut egui::Ui,
    state: &mut TimelineState,
    snapping: &mut bool,
    keymap: &Keymap,
    can_undo: bool,
    can_redo: bool,
    can_auto_cut: bool,
    can_voiceover: bool,
) {
    let has_selection = !state.selected.is_empty();
    ui.horizontal(|ui| {
        ui.set_height(BUTTON_SIZE.y);
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            // Right to left: the first added is the rightmost.
            zoom_controls(ui, state, keymap);
            divider(ui);
            let toggles: [(&mut bool, &PaintIcon, _, _); 5] = [
                (
                    &mut state.preview_axis,
                    &paint_preview_axis,
                    t!("timeline_bar.preview_axis_hint"),
                    Action::TogglePreviewAxis,
                ),
                (
                    &mut state.linkage,
                    &paint_linkage,
                    t!("timeline_bar.linkage_hint"),
                    Action::ToggleLinkage,
                ),
                (
                    snapping,
                    &paint_snapping,
                    t!("timeline_bar.snapping_hint"),
                    Action::ToggleSnapping,
                ),
                (
                    &mut state.magnet,
                    &paint_magnet,
                    t!("timeline_bar.magnet_hint"),
                    Action::ToggleMagnet,
                ),
                (
                    &mut state.loop_playback,
                    &paint_loop,
                    t!("timeline_bar.loop_hint"),
                    Action::ToggleLoop,
                ),
            ];
            for (value, paint, label, action) in toggles {
                if icon_button(ui, true, *value, paint)
                    .on_hover_text(keymap.menu_label(&label, action))
                    .clicked()
                {
                    *value = !*value;
                }
            }
            // A narrow window scrolls the commands instead of clipping them.
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("timeline_bar_commands")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            tool_menu(ui, state, keymap);
                            if icon_button(ui, can_voiceover, false, &paint_microphone)
                                .on_hover_text(t!("voiceover.title"))
                                .clicked()
                            {
                                state.commands.push(TimelineCommand::Voiceover);
                            }
                            divider(ui);

                            let mut command =
                                |ui: &mut egui::Ui,
                                 enabled: bool,
                                 paint: &PaintIcon,
                                 label: std::borrow::Cow<str>,
                                 action: Option<Action>,
                                 command: TimelineCommand| {
                                    let tip = match action {
                                        Some(action) => keymap.menu_label(&label, action),
                                        None => label.into_owned(),
                                    };
                                    if icon_button(ui, enabled, false, paint)
                                        .on_hover_text(tip)
                                        .clicked()
                                    {
                                        state.commands.push(command);
                                    }
                                };
                            command(
                                ui,
                                can_undo,
                                &paint_undo,
                                t!("timeline_bar.undo"),
                                Some(Action::Undo),
                                TimelineCommand::Undo,
                            );
                            command(
                                ui,
                                can_redo,
                                &paint_redo,
                                t!("timeline_bar.redo"),
                                Some(Action::Redo),
                                TimelineCommand::Redo,
                            );
                            divider(ui);
                            command(
                                ui,
                                true,
                                &paint_split,
                                t!("timeline_bar.split"),
                                Some(Action::Split),
                                TimelineCommand::SplitAtPlayhead,
                            );
                            command(
                                ui,
                                true,
                                &|p, c, col| paint_delete_side(p, c, col, true),
                                t!("timeline_bar.delete_left"),
                                Some(Action::DeleteLeft),
                                TimelineCommand::DeleteLeft,
                            );
                            command(
                                ui,
                                true,
                                &|p, c, col| paint_delete_side(p, c, col, false),
                                t!("timeline_bar.delete_right"),
                                Some(Action::DeleteRight),
                                TimelineCommand::DeleteRight,
                            );
                            command(
                                ui,
                                has_selection,
                                &paint_trash,
                                t!("timeline_bar.delete"),
                                Some(Action::Delete),
                                TimelineCommand::Delete,
                            );
                            divider(ui);
                            command(
                                ui,
                                true,
                                &paint_freeze,
                                t!("timeline.freeze_frame_action"),
                                None,
                                TimelineCommand::FreezeFrame,
                            );
                            command(
                                ui,
                                has_selection,
                                &paint_mirror,
                                t!("timeline.mirror"),
                                None,
                                TimelineCommand::Mirror,
                            );
                            divider(ui);
                            ai_actions_menu(ui, state, has_selection, can_auto_cut);
                        });
                    });
            });
        });
    });
}

fn ai_actions_menu(
    ui: &mut egui::Ui,
    state: &mut TimelineState,
    has_selection: bool,
    can_auto_cut: bool,
) {
    let label = t!("timeline_bar.ai_actions");
    let font = egui::FontId::proportional(theme::FONT_BODY);
    let galley = ui
        .painter()
        .layout_no_wrap(label.into_owned(), font, theme::ACCENT_TEXT);
    let size = egui::vec2(galley.size().x + 42.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect(
        rect,
        7.0,
        if resp.hovered() {
            theme::ACCENT_BORDER
        } else {
            theme::ACCENT_SOFT
        },
        egui::Stroke::new(1.0, theme::ACCENT_BORDER),
        egui::StrokeKind::Inside,
    );
    crate::ui_kit::icons::spark(
        ui.painter(),
        egui::Rect::from_center_size(
            egui::pos2(rect.left() + 12.0, rect.center().y),
            egui::Vec2::splat(13.0),
        ),
        theme::ACCENT_TEXT,
    );
    ui.painter().galley(
        egui::pos2(rect.left() + 22.0, rect.center().y - galley.size().y * 0.5),
        galley,
        theme::ACCENT_TEXT,
    );
    crate::ui_kit::icons::chevron_down(
        ui.painter(),
        egui::Rect::from_center_size(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            egui::Vec2::splat(10.0),
        ),
        theme::ACCENT_TEXT,
    );
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(210.0);
        if ui
            .add_enabled(can_auto_cut, egui::Button::new(t!("auto_cut.title")))
            .on_disabled_hover_text(t!("auto_cut.select_source"))
            .clicked()
        {
            state.commands.push(TimelineCommand::AutoCut);
            ui.close();
        }
        if ui
            .add_enabled(can_auto_cut, egui::Button::new(t!("auto_zoom.title")))
            .on_disabled_hover_text(t!("auto_zoom.select_video"))
            .clicked()
        {
            state.commands.push(TimelineCommand::AutoZoom);
            ui.close();
        }
        if ui
            .add_enabled(has_selection, egui::Button::new(t!("reframe.button")))
            .clicked()
        {
            state.commands.push(TimelineCommand::Reframe);
            ui.close();
        }
        if ui.button(t!("dub.title")).clicked() {
            state.commands.push(TimelineCommand::Dub);
            ui.close();
        }
        if ui.button(t!("beat.button")).clicked() {
            state.commands.push(TimelineCommand::BeatSync);
            ui.close();
        }
    });
}

fn zoom_controls(ui: &mut egui::Ui, state: &mut TimelineState, keymap: &Keymap) {
    let mut fraction = state.zoom_fraction();
    if icon_button(ui, true, false, &|p, c, col| paint_zoom(p, c, col, true))
        .on_hover_text(keymap.menu_label(&t!("timeline_bar.zoom_in"), Action::ZoomIn))
        .clicked()
    {
        fraction = (fraction + ZOOM_STEP).min(1.0);
    }
    zoom_slider(ui, &mut fraction).on_hover_text(t!("timeline_bar.zoom"));
    if icon_button(ui, true, false, &|p, c, col| paint_zoom(p, c, col, false))
        .on_hover_text(keymap.menu_label(&t!("timeline_bar.zoom_out"), Action::ZoomOut))
        .clicked()
    {
        fraction = (fraction - ZOOM_STEP).max(0.0);
    }
    if fraction != state.zoom_fraction() {
        state.set_zoom_fraction(fraction);
    }
    if icon_button(ui, true, false, &paint_fit)
        .on_hover_text(keymap.menu_label(&t!("timeline_bar.fit"), Action::FitTimeline))
        .clicked()
    {
        state.fit_requested = true;
    }
}

/// A thin line with a small white knob.
fn zoom_slider(ui: &mut egui::Ui, fraction: &mut f32) -> egui::Response {
    const KNOB_RADIUS: f32 = 5.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ZOOM_SLIDER_WIDTH, BUTTON_SIZE.y),
        egui::Sense::click_and_drag(),
    );
    let track = rect.shrink2(egui::vec2(KNOB_RADIUS, 0.0)).x_range();
    if let Some(pos) = response.interact_pointer_pos() {
        *fraction = ((pos.x - track.min) / track.span()).clamp(0.0, 1.0);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let y = rect.center().y;
        let knob_x = track.min + track.span() * *fraction;
        p.hline(track, y, egui::Stroke::new(2.0, crate::theme::BG_SELECTED));
        p.hline(
            egui::Rangef::new(track.min, knob_x),
            y,
            egui::Stroke::new(2.0, crate::theme::TEXT_SECONDARY),
        );
        let radius = if response.hovered() || response.dragged() {
            KNOB_RADIUS + 1.0
        } else {
            KNOB_RADIUS
        };
        p.circle_filled(egui::pos2(knob_x, y), radius, egui::Color32::WHITE);
    }
    response
}

fn divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, BUTTON_SIZE.y), egui::Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.shrink2(egui::vec2(0.0, 6.0)).y_range(),
        egui::Stroke::new(1.0, crate::theme::BORDER_SUBTLE.gamma_multiply(1.6)),
    );
}

/// The current tool's icon with a chevron; the popup lists the tools with
/// their shortcut on the right, as in CapCut.
fn tool_menu(ui: &mut egui::Ui, state: &mut TimelineState, keymap: &Keymap) {
    let size = egui::vec2(BUTTON_SIZE.x + 12.0, BUTTON_SIZE.y);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if ui.is_rect_visible(rect) {
        let color = if response.hovered() || open {
            crate::theme::TEXT_PRIMARY
        } else {
            crate::theme::TEXT_SECONDARY
        };
        if response.hovered() || open {
            ui.painter()
                .rect_filled(rect, 4.0, crate::theme::BG_RAISED_HOVER);
        }
        let icon_center = egui::pos2(rect.left() + BUTTON_SIZE.x / 2.0, rect.center().y);
        paint_tool_icon(ui.painter(), icon_center, state.tool, color);
        let chevron = egui::pos2(rect.right() - 8.0, rect.center().y);
        crate::iconify::paint(
            ui.painter(),
            egui::Rect::from_center_size(chevron, egui::Vec2::splat(11.0)),
            crate::iconify::Icon::ChevronDown,
            color,
        );
    }
    let response =
        response.on_hover_text(keymap.menu_label(&tool_label(state.tool), tool_action(state.tool)));
    egui::Popup::menu(&response).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (tool, action) in TOOLS {
            if tool_row(ui, tool, state.tool == tool, keymap, action).clicked() {
                state.tool = tool;
                ui.close();
            }
        }
    });
}

fn tool_action(tool: TimelineTool) -> Action {
    TOOLS
        .iter()
        .find(|(t, _)| *t == tool)
        .map_or(Action::SelectTool, |(_, a)| *a)
}

fn tool_row(
    ui: &mut egui::Ui,
    tool: TimelineTool,
    current: bool,
    keymap: &Keymap,
    action: Action,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(TOOL_ROW_SIZE, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if response.hovered() {
            p.rect_filled(rect, 4.0, crate::theme::BG_RAISED_HOVER);
        }
        let color = if current {
            crate::theme::ACCENT
        } else {
            crate::theme::TEXT_PRIMARY
        };
        paint_tool_icon(
            p,
            egui::pos2(rect.left() + 16.0, rect.center().y),
            tool,
            color,
        );
        p.text(
            egui::pos2(rect.left() + 34.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            tool_label(tool),
            egui::FontId::proportional(crate::theme::FONT_SECTION),
            color,
        );
        if let Some(shortcut) = keymap.shortcuts(action).first() {
            p.text(
                egui::pos2(rect.right() - 10.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                shortcut.to_string(),
                egui::FontId::proportional(crate::theme::FONT_BODY),
                crate::theme::TEXT_SECONDARY,
            );
        }
    }
    response
}

fn icon_button(
    ui: &mut egui::Ui,
    enabled: bool,
    active: bool,
    paint: &PaintIcon,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(BUTTON_SIZE, sense);
    if ui.is_rect_visible(rect) {
        let hovered = enabled && response.hovered();
        if hovered {
            ui.painter()
                .rect_filled(rect, 4.0, crate::theme::BG_RAISED_HOVER);
        }
        let color = match (enabled, active, hovered) {
            (false, ..) => crate::theme::TEXT_DISABLED,
            (true, true, _) => crate::theme::ACCENT,
            (true, false, true) => crate::theme::TEXT_PRIMARY,
            (true, false, false) => crate::theme::TEXT_SECONDARY,
        };
        paint(ui.painter(), rect.center(), color);
    }
    response
}

fn paint_icon(p: &egui::Painter, c: egui::Pos2, icon: crate::iconify::Icon, color: egui::Color32) {
    crate::iconify::paint(
        p,
        egui::Rect::from_center_size(c, egui::Vec2::splat(16.0)),
        icon,
        color,
    );
}

fn paint_microphone(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::Mic, color);
}

fn paint_undo(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::Undo2, color);
}

fn paint_redo(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::Redo2, color);
}

fn paint_split(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::SquareSplitHorizontal, color);
}

fn paint_delete_side(p: &egui::Painter, c: egui::Pos2, color: egui::Color32, left: bool) {
    let icon = if left {
        crate::iconify::Icon::PanelLeftClose
    } else {
        crate::iconify::Icon::PanelRightClose
    };
    paint_icon(p, c, icon, color);
}

fn paint_trash(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::Trash2, color);
}

fn paint_freeze(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::Snowflake, color);
}

fn paint_mirror(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::FlipHorizontal2, color);
}

fn paint_magnet(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::Magnet, color);
}

fn paint_snapping(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::AlignCenterVertical, color);
}

fn paint_loop(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::Repeat, color);
}

fn paint_linkage(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::Link2, color);
}

fn paint_preview_axis(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::ScanLine, color);
}

fn paint_zoom(p: &egui::Painter, c: egui::Pos2, color: egui::Color32, zoom_in: bool) {
    let icon = if zoom_in {
        crate::iconify::Icon::ZoomIn
    } else {
        crate::iconify::Icon::ZoomOut
    };
    paint_icon(p, c, icon, color);
}

fn paint_fit(p: &egui::Painter, c: egui::Pos2, color: egui::Color32) {
    paint_icon(p, c, crate::iconify::Icon::UnfoldHorizontal, color);
}

pub(crate) fn paint_tool_icon(
    p: &egui::Painter,
    c: egui::Pos2,
    tool: TimelineTool,
    color: egui::Color32,
) {
    let icon = match tool {
        TimelineTool::Select => crate::iconify::Icon::MousePointer2,
        TimelineTool::Blade => crate::iconify::Icon::Scissors,
        TimelineTool::SelectLeft => crate::iconify::Icon::ArrowLeftToLine,
        TimelineTool::SelectRight => crate::iconify::Icon::ArrowRightToLine,
        TimelineTool::Range => crate::iconify::Icon::Brackets,
        TimelineTool::Ripple => crate::iconify::Icon::ArrowRightFromLine,
        TimelineTool::Slip => crate::iconify::Icon::MoveHorizontal,
    };
    paint_icon(p, c, icon, color);
}

pub(crate) fn paint_camera_icon(p: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    crate::iconify::paint(p, rect, crate::iconify::Icon::Video, color);
}

pub(crate) fn paint_note_icon(p: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    crate::iconify::paint(p, rect, crate::iconify::Icon::Music, color);
}

pub(crate) fn paint_text_icon(p: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    crate::iconify::paint(p, rect, crate::iconify::Icon::Type, color);
}

pub(crate) fn paint_pencil_icon(p: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    crate::iconify::paint(
        p,
        egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(14.0)),
        crate::iconify::Icon::Pencil,
        color,
    );
}

pub(crate) fn paint_eye_icon(
    p: &egui::Painter,
    rect: egui::Rect,
    visible: bool,
    color: egui::Color32,
) {
    let icon = if visible {
        crate::iconify::Icon::Eye
    } else {
        crate::iconify::Icon::EyeOff
    };
    crate::iconify::paint(
        p,
        egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(15.0)),
        icon,
        color,
    );
}

pub(crate) fn paint_speaker_icon(
    p: &egui::Painter,
    rect: egui::Rect,
    audible: bool,
    color: egui::Color32,
) {
    let icon = if audible {
        crate::iconify::Icon::Volume2
    } else {
        crate::iconify::Icon::VolumeX
    };
    crate::iconify::paint(
        p,
        egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(15.0)),
        icon,
        color,
    );
}

/// Thick bracket on a clip edge while the pointer is over its trim handle.
pub(crate) fn paint_trim_bracket(p: &egui::Painter, clip_rect: egui::Rect, start: bool) {
    const TICK: f32 = 5.0;
    let towards = if start { 1.0 } else { -1.0 };
    let x = if start {
        clip_rect.left() + 1.0
    } else {
        clip_rect.right() - 1.0
    };
    let (top, bottom) = (clip_rect.top() + 1.0, clip_rect.bottom() - 1.0);
    let points = vec![
        egui::pos2(x + towards * TICK, top),
        egui::pos2(x, top),
        egui::pos2(x, bottom),
        egui::pos2(x + towards * TICK, bottom),
    ];
    p.add(egui::Shape::line(
        points.clone(),
        egui::Stroke::new(6.0, egui::Color32::BLACK),
    ));
    p.add(egui::Shape::line(
        points,
        egui::Stroke::new(4.0, egui::Color32::WHITE),
    ));
}

/// What the timeline shows before the first media: ruler, an empty Main
/// Track and the hint. A media dragged in is returned.
pub(crate) fn show_empty(ui: &mut egui::Ui, header_width: f32) -> Option<TimelineDrag> {
    let rect = ui.available_rect_before_wrap();
    let painter = ui.painter_at(rect);
    let dark = ui.visuals().dark_mode;
    let muted = ui.visuals().widgets.noninteractive.fg_stroke.color;

    let ruler = egui::Rect::from_min_size(
        rect.min + egui::vec2(header_width, 0.0),
        egui::vec2(rect.width() - header_width, 20.0),
    );
    painter.rect_filled(
        ruler,
        0.0,
        if dark {
            egui::Color32::from_gray(38)
        } else {
            egui::Color32::from_gray(225)
        },
    );
    let mut x = ruler.left();
    let mut second = 0;
    while x < ruler.right() {
        painter.line_segment(
            [
                egui::pos2(x, ruler.bottom() - 6.0),
                egui::pos2(x, ruler.bottom()),
            ],
            egui::Stroke::new(1.0, muted),
        );
        painter.text(
            egui::pos2(x + 3.0, ruler.top() + 2.0),
            egui::Align2::LEFT_TOP,
            format!("{second}s"),
            egui::FontId::proportional(crate::theme::FONT_SMALL),
            muted,
        );
        x += 60.0 * 5.0;
        second += 5;
    }

    let track_height = 40.0;
    let free = (rect.height() - ruler.height()).max(track_height);
    let track = egui::Rect::from_min_size(
        egui::pos2(
            rect.left(),
            ruler.bottom() + ((free - track_height) / 2.0).floor(),
        ),
        egui::vec2(rect.width(), track_height),
    );
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(track.left() + header_width, track.top()),
            track.max,
        ),
        0.0,
        if dark {
            egui::Color32::from_gray(32)
        } else {
            egui::Color32::from_gray(238)
        },
    );
    let header = egui::Rect::from_min_size(track.min, egui::vec2(header_width, track_height));
    paint_camera_icon(
        &painter,
        egui::Rect::from_min_size(header.min + egui::vec2(2.0, 11.0), egui::vec2(20.0, 18.0)),
        muted,
    );
    painter.text(
        header.min + egui::vec2(26.0, track_height / 2.0),
        egui::Align2::LEFT_CENTER,
        t!("timeline.main_track"),
        egui::FontId::proportional(crate::theme::FONT_BODY),
        muted,
    );

    let drop_zone = egui::Rect::from_min_max(
        egui::pos2(rect.left() + header_width, ruler.bottom()),
        rect.max,
    );
    let response = ui.interact(
        drop_zone,
        ui.id().with("timeline_drop_zone_empty"),
        egui::Sense::hover(),
    );
    if TimelineDrag::hovered(&response).is_some() {
        let accent = crate::theme::ACCENT;
        painter.rect_filled(track, 0.0, accent.gamma_multiply(0.2));
        painter.rect_stroke(
            track,
            0.0,
            egui::Stroke::new(2.0, accent),
            egui::StrokeKind::Inside,
        );
    }
    painter.text(
        egui::pos2(drop_zone.center().x, track.center().y),
        egui::Align2::CENTER_CENTER,
        t!("timeline.empty_hint"),
        egui::FontId::proportional(crate::theme::FONT_BODY),
        muted.gamma_multiply(0.7),
    );
    ui.allocate_rect(rect, egui::Sense::hover());
    TimelineDrag::released(&response)
}
