//! Properties panel: Video/Audio tabs, parameter rows with keyframes,
//! title editor.

use std::borrow::Cow;

use super::*;

/// Section title with a chevron that folds it. With `resettable`, the
/// context menu resets the whole section. Returns (open, reset).
pub(crate) fn section_header(ui: &mut egui::Ui, title: &str, resettable: bool) -> (bool, bool) {
    let header = keyed_section_header(ui, title, resettable, None);
    (header.open, header.reset)
}

/// What happened on a section header during this UI frame.
pub(crate) struct SectionHeader {
    pub(crate) open: bool,
    pub(crate) reset: bool,
    pub(crate) toggled_keyframe: bool,
}

/// `section_header` with a diamond that keys every parameter of the
/// section at once; `all_keyed` fills it.
pub(crate) fn keyed_section_header(
    ui: &mut egui::Ui,
    title: &str,
    resettable: bool,
    all_keyed: Option<bool>,
) -> SectionHeader {
    let id = egui::Id::new(("properties_section", title));
    let mut open = ui.data_mut(|d| *d.get_persisted_mut_or(id, true));
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::click());
    if response.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
    }
    let color = if response.hovered() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().text_color()
    };
    paint_chevron(
        ui.painter(),
        egui::pos2(rect.left() + 6.0, rect.center().y),
        open,
        color,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(crate::theme::FONT_SECTION),
        ui.visuals().strong_text_color(),
    );
    let mut reset = false;
    if resettable {
        let icon = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 12.0, rect.center().y),
            egui::vec2(18.0, 18.0),
        );
        let hit = ui.interact(icon, id.with("reset"), egui::Sense::click());
        paint_reset_icon(ui.painter(), icon.center(), hit.hovered());
        if hit.on_hover_text(t!("props.reset_section_hint")).clicked() {
            reset = true;
        }
        response.context_menu(|ui| {
            if ui.button(t!("props.reset_section")).clicked() {
                reset = true;
                ui.close();
            }
        });
    }
    let mut toggled_keyframe = false;
    if let Some(all_keyed) = all_keyed {
        let right = if resettable {
            rect.right() - 32.0
        } else {
            rect.right() - 12.0
        };
        let icon =
            egui::Rect::from_center_size(egui::pos2(right, rect.center().y), KEYFRAME_TOGGLE_SIZE);
        let hit = ui.interact(icon, id.with("keyframe"), egui::Sense::click());
        let visuals = ui.style().interact(&hit);
        if hit.hovered() {
            ui.painter().rect_filled(icon, 3.0, visuals.weak_bg_fill);
        }
        crate::keyframe_editor::paint_keyframe_diamond(
            ui.painter(),
            icon.center(),
            5.0,
            all_keyed,
            visuals.fg_stroke.color,
        );
        let tooltip = if all_keyed {
            t!("props.remove_section_keyframes")
        } else {
            t!("props.add_section_keyframes")
        };
        toggled_keyframe = hit.on_hover_text(tooltip).clicked();
    }
    SectionHeader {
        open,
        reset,
        toggled_keyframe,
    }
}

/// Circular arrow ↺, drawn by hand like the other icons.
pub(crate) fn paint_reset_icon(painter: &egui::Painter, c: egui::Pos2, hovered: bool) {
    let color = if hovered {
        egui::Color32::WHITE
    } else {
        crate::theme::TEXT_SECONDARY
    };
    let stroke = egui::Stroke::new(crate::theme::ICON_STROKE, color);
    let r = 5.0;
    let points: Vec<egui::Pos2> = (0..=10)
        .map(|i| {
            let angle = (-60.0_f32 + i as f32 * 31.0).to_radians();
            c + egui::vec2(angle.cos(), angle.sin()) * r
        })
        .collect();
    let end = points[0];
    painter.add(egui::Shape::line(points, stroke));
    painter.line_segment([end, end + egui::vec2(-1.0, -4.0)], stroke);
    painter.line_segment([end, end + egui::vec2(-4.0, 0.0)], stroke);
}

/// Small ↺ button at the end of a row.
pub(crate) fn reset_icon_button(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
    paint_reset_icon(ui.painter(), rect.center(), response.hovered());
    response.on_hover_text(t!("props.reset_icon_hint"))
}

/// Pointing down when `open`, right otherwise.
fn paint_chevron(painter: &egui::Painter, center: egui::Pos2, open: bool, color: egui::Color32) {
    let points = if open {
        vec![
            center + egui::vec2(-3.5, -1.5),
            center + egui::vec2(0.0, 2.0),
            center + egui::vec2(3.5, -1.5),
        ]
    } else {
        vec![
            center + egui::vec2(-1.5, -3.5),
            center + egui::vec2(2.0, 0.0),
            center + egui::vec2(-1.5, 3.5),
        ]
    };
    painter.add(egui::Shape::line(points, egui::Stroke::new(1.5, color)));
}

/// Text alignment button: lines drawn like the classic icon,
/// shorter where the text does not reach the margin.
pub(crate) fn text_align_button(
    ui: &mut egui::Ui,
    selected: bool,
    align: vv_core::TextAlign,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 20.0), egui::Sense::click());
    let visuals = ui.style().interact_selectable(&response, selected);
    let painter = ui.painter();
    if selected || response.hovered() {
        painter.rect_filled(rect, 3.0, visuals.weak_bg_fill);
    }
    let area = rect.shrink2(egui::vec2(6.0, 5.0));
    for (i, full) in [true, false, true, false].into_iter().enumerate() {
        let y = area.top() + i as f32 * area.height() / 3.0;
        let w = if full || align == vv_core::TextAlign::Justify {
            area.width()
        } else {
            area.width() * 0.6
        };
        let x0 = match align {
            vv_core::TextAlign::Left | vv_core::TextAlign::Justify => area.left(),
            vv_core::TextAlign::Center => area.center().x - w / 2.0,
            vv_core::TextAlign::Right => area.right() - w,
        };
        painter.line_segment(
            [egui::pos2(x0, y), egui::pos2(x0 + w, y)],
            egui::Stroke::new(1.5, visuals.fg_stroke.color),
        );
    }
    response
}

/// Text section of a text clip, which folds as a whole: edits in place
/// `title`, taken `at` the panel's frame. `true` if anything changed, and
/// the row of the text, which is animatable.
pub(crate) fn title_editor(
    ui: &mut egui::Ui,
    title: &mut vv_core::TitleParams,
    text_key: RowKeyframe,
    offset_key: RowKeyframe,
    timeline_size: (u32, u32),
    fonts: &mut FontCatalog,
) -> (bool, RowResponse, RowResponse) {
    use vv_core::{FontCase, HAnchor, TextAlign, VAnchor};
    let defaults = vv_core::TitleParams::default();
    let before = title.clone();
    let (frame_w, frame_h) = (timeline_size.0 as f32, timeline_size.1 as f32);

    let mut text_row = RowResponse::default();
    let mut offset_row = RowResponse::default();
    let (open, _) = section_header(ui, &t!("props.text"), false);
    if open {
        // No label, unlike `param_row`: the section is already named, and
        // the box keeps the full width.
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
            let prev = keyframe_arrow(ui, true, text_key.prev, &t!("props.prev_keyframe"));
            text_row.toggled_keyframe = keyframe_button(ui, text_key.on_keyframe).clicked();
            let next = keyframe_arrow(ui, false, text_key.next, &t!("props.next_keyframe"));
            text_row.goto = prev.or(next);
            text_row.changed = ui
                .add(
                    egui::TextEdit::multiline(&mut title.content.default)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                )
                .changed();
        });
        ui.add_space(crate::theme::SPACE_1);

        let row = param_row(ui, &t!("props.font"), None, |ui| {
            let mut items = vec![(String::new(), "Sans-serif".to_string(), true)];
            items.extend(
                fonts
                    .families()
                    .iter()
                    .map(|f| (f.clone(), f.clone(), true)),
            );
            preview_combo(
                ui,
                "title_font_family",
                &mut title.font_family,
                &items,
                Some(ui.available_width()),
                Some(320.0),
                None,
            )
        });
        if row.reset {
            title.font_family = defaults.font_family.clone();
        }

        let row = param_row(ui, &t!("props.style"), None, |ui| {
            let mut faces = fonts.faces(&title.font_family).to_vec();
            if faces.is_empty() {
                faces = [(400, false), (700, false), (400, true), (700, true)]
                    .into_iter()
                    .map(|(weight, italic)| vv_render::text::FontFace {
                        weight,
                        italic,
                        name: vv_render::text::face_name(weight, italic),
                    })
                    .collect();
            }
            let items: Vec<_> = faces
                .iter()
                .map(|face| ((face.weight, face.italic), face.name.clone(), true))
                .collect();
            let mut face = (title.font_weight, title.italic);
            let changed = preview_combo(
                ui,
                "title_font_face",
                &mut face,
                &items,
                Some(ui.available_width()),
                None,
                None,
            );
            if changed {
                (title.font_weight, title.italic) = face;
            }
            changed
        });
        if row.reset {
            title.font_weight = defaults.font_weight;
            title.italic = defaults.italic;
        }

        subsection_title(ui, &t!("props.appearance"));
        if color_row(ui, &t!("props.color"), &mut title.color).reset {
            title.color = defaults.color;
        }

        for (label, value, default, range, speed) in [
            (
                t!("props.size"),
                &mut title.size,
                defaults.size,
                1.0..=1000.0,
                1.0,
            ),
            (
                t!("props.tracking"),
                &mut title.tracking,
                defaults.tracking,
                -300.0..=1000.0,
                1.0,
            ),
            (
                t!("props.line_spacing"),
                &mut title.line_spacing,
                defaults.line_spacing,
                -200.0..=500.0,
                1.0,
            ),
        ] {
            let row = param_row(ui, &label, None, |ui| {
                slider_field(ui, value, range, speed, 0)
            });
            if row.reset {
                *value = default;
            }
        }

        let row = param_row(ui, &t!("props.decorations"), None, |ui| {
            let u = ui
                .selectable_label(title.underline, egui::RichText::new("U").underline())
                .on_hover_text(t!("props.underline"))
                .clicked();
            let s = ui
                .selectable_label(
                    title.strikethrough,
                    egui::RichText::new("S").strikethrough(),
                )
                .on_hover_text(t!("props.strikethrough"))
                .clicked();
            title.underline ^= u;
            title.strikethrough ^= s;
            u || s
        });
        if row.reset {
            title.underline = defaults.underline;
            title.strikethrough = defaults.strikethrough;
        }

        let row = param_row(ui, &t!("props.case"), None, |ui| {
            let label = |case| match case {
                FontCase::Mixed => t!("props.case_mixed"),
                FontCase::Upper => t!("props.case_upper"),
                FontCase::Lower => t!("props.case_lower"),
                FontCase::Title => t!("props.case_title"),
            };
            let items: Vec<_> = [
                FontCase::Mixed,
                FontCase::Upper,
                FontCase::Lower,
                FontCase::Title,
            ]
            .into_iter()
            .map(|case| (case, label(case).to_string(), true))
            .collect();
            preview_combo(
                ui,
                "title_font_case",
                &mut title.case,
                &items,
                Some(ui.available_width()),
                None,
                None,
            )
        });
        if row.reset {
            title.case = defaults.case;
        }

        let row = param_row(ui, &t!("props.align"), None, |ui| {
            let mut changed = false;
            for (align, hint) in [
                (TextAlign::Left, t!("props.align_left")),
                (TextAlign::Center, t!("props.align_center")),
                (TextAlign::Right, t!("props.align_right")),
                (TextAlign::Justify, t!("props.align_justify")),
            ] {
                if text_align_button(ui, title.align == align, align)
                    .on_hover_text(hint)
                    .clicked()
                {
                    title.align = align;
                    changed = true;
                }
            }
            changed
        });
        if row.reset {
            title.align = defaults.align;
        }

        subsection_title(ui, &t!("props.placement"));
        let row = param_row(ui, &t!("props.anchor"), None, |ui| {
            let mut changed = false;
            for (anchor, text, hint) in [
                (HAnchor::Left, "⇤", t!("props.anchor_left")),
                (HAnchor::Center, "↔", t!("props.anchor_center")),
                (HAnchor::Right, "⇥", t!("props.anchor_right")),
            ] {
                if ui
                    .selectable_label(title.anchor.0 == anchor, text)
                    .on_hover_text(hint)
                    .clicked()
                {
                    title.anchor.0 = anchor;
                    changed = true;
                }
            }
            ui.separator();
            for (anchor, text, hint) in [
                (VAnchor::Top, "⤒", t!("props.anchor_top")),
                (VAnchor::Middle, "↕", t!("props.anchor_center")),
                (VAnchor::Bottom, "⤓", t!("props.anchor_bottom")),
            ] {
                if ui
                    .selectable_label(title.anchor.1 == anchor, text)
                    .on_hover_text(hint)
                    .clicked()
                {
                    title.anchor.1 = anchor;
                    changed = true;
                }
            }
            changed
        });
        if row.reset {
            title.anchor = defaults.anchor;
        }

        // Shown from the bottom-left corner (960x540 = center of a 1080p
        // frame); saved from the center.
        let row = param_row(ui, &t!("props.position"), None, |ui| {
            let mut x = title.position[0] + frame_w / 2.0;
            let mut y = title.position[1] + frame_h / 2.0;
            let changed = axis_field(ui, "X", &mut x, 1.0, 1, -frame_w..=frame_w * 2.0)
                | axis_field(ui, "Y", &mut y, 1.0, 1, -frame_h..=frame_h * 2.0);
            title.position = [x - frame_w / 2.0, y - frame_h / 2.0];
            changed
        });
        if row.reset {
            title.position = defaults.position;
        }

        crate::text_style_panel::style_sections(
            ui,
            title,
            offset_key,
            timeline_size,
            &mut offset_row,
        );

        ui.add_space(crate::theme::SPACE_2);
        let bg = &mut title.background;
        if title_section_header(ui, &t!("props.background"), &mut bg.enabled) {
            *bg = vv_core::TitleBackground {
                enabled: bg.enabled,
                ..Default::default()
            };
        }
        if bg.enabled {
            let d = vv_core::TitleBackground::default();
            if color_row(ui, &t!("props.color"), &mut bg.color).reset {
                bg.color = d.color;
            }
            if color_row(ui, &t!("props.outline_color"), &mut bg.outline_color).reset {
                bg.outline_color = d.outline_color;
            }
            for (label, value, default, range, decimals) in [
                (
                    t!("props.outline_width"),
                    &mut bg.outline_width,
                    d.outline_width,
                    0.0..=100.0,
                    0,
                ),
                (t!("props.width"), &mut bg.width, d.width, 0.0..=1.0, 3),
                (t!("props.height"), &mut bg.height, d.height, 0.0..=1.0, 3),
                (
                    t!("props.corner_radius"),
                    &mut bg.corner_radius,
                    d.corner_radius,
                    0.0..=0.5,
                    3,
                ),
            ] {
                let speed = if decimals == 0 { 0.5 } else { 0.005 };
                let row = param_row(ui, &label, None, |ui| {
                    slider_field(ui, value, range, speed, decimals)
                });
                if row.reset {
                    *value = default;
                }
            }
            let row = param_row(ui, &t!("props.center"), None, |ui| {
                axis_field(ui, "X", &mut bg.center[0], 1.0, 1, -frame_w..=frame_w)
                    | axis_field(ui, "Y", &mut bg.center[1], 1.0, 1, -frame_h..=frame_h)
            });
            if row.reset {
                bg.center = d.center;
            }
            let row = param_row(ui, &t!("props.opacity"), None, |ui| {
                slider_field(ui, &mut bg.opacity, 0.0..=100.0, 0.5, 0)
            });
            if row.reset {
                bg.opacity = d.opacity;
            }
            crate::text_style_panel::background_extras(ui, title);
        }
    }

    (*title != before, text_row, offset_row)
}

/// Plain title of a group of rows inside a section: it does not fold.
fn subsection_title(ui: &mut egui::Ui, title: &str) {
    ui.add_space(crate::theme::SPACE_2);
    ui.label(egui::RichText::new(title).strong());
}

pub(crate) fn color_row(ui: &mut egui::Ui, label: &str, color: &mut vv_core::Rgba) -> RowResponse {
    param_row(ui, label, None, |ui| {
        let mut rgba: [f32; 4] = (*color).into();
        let changed = ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed();
        *color = rgba.into();
        changed
    })
}

/// Header of a toggleable section: switch and title, whose context menu
/// resets the whole section (`true` if chosen).
pub(crate) fn title_section_header(ui: &mut egui::Ui, title: &str, enabled: &mut bool) -> bool {
    title_section_header_with(ui, title, enabled, |_| {})
}

/// Like `title_section_header`, with `trailing` at the right end of the row.
pub(crate) fn title_section_header_with(
    ui: &mut egui::Ui,
    title: &str,
    enabled: &mut bool,
    trailing: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut reset = false;
    ui.horizontal(|ui| {
        toggle_switch(ui, enabled);
        ui.add(egui::Label::new(egui::RichText::new(title).strong()).sense(egui::Sense::click()))
            .context_menu(|ui| {
                if ui.button(t!("props.reset_section")).clicked() {
                    reset = true;
                    ui.close();
                }
            });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), trailing);
    });
    reset
}

pub(crate) fn toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let size = egui::vec2(26.0, 14.0);
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool(response.id, *on);
    let painter = ui.painter();
    let track = if *on {
        crate::theme::ACCENT
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    painter.rect_filled(rect, rect.height() / 2.0, track);
    let r = rect.height() / 2.0 - 2.0;
    let x = egui::lerp(rect.left() + r + 2.0..=rect.right() - r - 2.0, t);
    painter.circle_filled(egui::pos2(x, rect.center().y), r, egui::Color32::WHITE);
    response
}

/// Brings onto `target` only the fields the user changed (`before` ->
/// `after`, read from the primary clip): with several titles selected, changing
/// the color must not overwrite the text of the others.
pub(crate) fn apply_title_edit(
    target: &vv_core::TitleParams,
    before: &vv_core::TitleParams,
    after: &vv_core::TitleParams,
) -> vv_core::TitleParams {
    let mut out = target.clone();
    macro_rules! copy_changed {
        ($group:ident : $($name:ident),*) => {
            $(if before.$group.$name != after.$group.$name {
                out.$group.$name = after.$group.$name.clone();
            })*
        };
        ($($field:ident),*) => {
            $(if before.$field != after.$field {
                out.$field = after.$field.clone();
            })*
        };
    }
    copy_changed!(
        background: enabled,
        color,
        outline_color,
        outline_width,
        width,
        height,
        corner_radius,
        center,
        opacity,
        shape,
        gradient,
        padding,
        rotation
    );
    copy_changed!(style: strokes, shadows, glows, extrude);
    copy_changed!(anim);
    if before.style.fill != after.style.fill {
        out.style.fill = match (&target.style.fill, &after.style.fill) {
            (vv_core::TextFill::Gradient(t), vv_core::TextFill::Gradient(a)) => {
                let mut g = a.clone();
                // Keyframes are edited through the offset row, not here.
                g.offset = if t.offset.is_constant() {
                    vv_core::Keyframed::constant(a.offset.default)
                } else {
                    t.offset.clone()
                };
                vv_core::TextFill::Gradient(g)
            }
            (_, a) => a.clone(),
        };
    }
    // An animated text changes by keyframe, not here.
    if before.content != after.content && target.content.is_constant() {
        out.content = after.content.clone();
    }
    copy_changed!(
        font_family,
        font_weight,
        italic,
        color,
        size,
        tracking,
        line_spacing,
        underline,
        strikethrough,
        case,
        align,
        anchor,
        position
    );
    out
}

/// Width of the label column in the parameters panel.
pub(crate) const PARAM_LABEL_WIDTH: f32 = 96.0;

/// The keyframe state of a panel row, for its diamond.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RowKeyframe {
    pub(crate) on_keyframe: bool,
    /// Nearest keyframes before/after the current frame, in source
    /// frames: where the navigation arrows lead.
    pub(crate) prev: Option<FrameIdx>,
    pub(crate) next: Option<FrameIdx>,
}

impl RowKeyframe {
    pub(crate) const NONE: Self = Self {
        on_keyframe: false,
        prev: None,
        next: None,
    };

    /// The state of `track` at `frame`; the arrows only lead to keyframes
    /// for which `reachable` holds.
    pub(crate) fn of<T: Clone>(
        track: &vv_core::Keyframed<T>,
        frame: FrameIdx,
        reachable: impl Fn(&FrameIdx) -> bool,
    ) -> Self {
        Self {
            on_keyframe: track.keyframe_at(frame).is_some(),
            prev: track.keyframe_before(frame).filter(&reachable),
            next: track.keyframe_after(frame).filter(&reachable),
        }
    }

    /// One row for two tracks.
    pub(crate) fn merge(self, other: Self) -> Self {
        let nearest =
            |a: Option<FrameIdx>, b: Option<FrameIdx>, pick: fn(FrameIdx, FrameIdx) -> FrameIdx| {
                match (a, b) {
                    (Some(a), Some(b)) => Some(pick(a, b)),
                    _ => a.or(b),
                }
            };
        Self {
            on_keyframe: self.on_keyframe || other.on_keyframe,
            prev: nearest(self.prev, other.prev, FrameIdx::max),
            next: nearest(self.next, other.next, FrameIdx::min),
        }
    }
}

/// A keyframed row edited in the panel, before knowing whether the target
/// clip animates it.
#[derive(Debug, Clone)]
pub(crate) enum KeyframeEdit {
    /// New value: the default of a track without keyframes, otherwise a
    /// keyframe at the current frame.
    Set(vv_core::KeyframeValue),
    /// Diamond clicked; `true` if there was a keyframe to remove.
    Toggle(bool),
}

/// What happened in a panel row during this UI frame.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct RowResponse {
    pub(crate) changed: bool,
    pub(crate) reset: bool,
    pub(crate) toggled_keyframe: bool,
    /// Source frame to move the playhead to (arrow clicked).
    pub(crate) goto: Option<FrameIdx>,
}

/// A row of the parameters panel: the keyframe group (previous keyframe,
/// toggle, next keyframe; an empty slot for non-animatable parameters),
/// label and controls. Double click or the context menu on the label reset
/// the row.
pub(crate) fn param_row(
    ui: &mut egui::Ui,
    label: &str,
    keyframe: Option<RowKeyframe>,
    contents: impl FnOnce(&mut egui::Ui) -> bool,
) -> RowResponse {
    let mut response = RowResponse::default();
    ui.horizontal(|ui| {
        match keyframe {
            Some(keyframe) => {
                let prev = keyframe_arrow(ui, true, keyframe.prev, &t!("props.prev_keyframe"));
                response.toggled_keyframe = keyframe_button(ui, keyframe.on_keyframe).clicked();
                let next = keyframe_arrow(ui, false, keyframe.next, &t!("props.next_keyframe"));
                response.goto = prev.or(next);
            }
            None => {
                ui.allocate_exact_size(keyframe_group_size(ui), egui::Sense::hover());
            }
        }
        ui.allocate_ui_with_layout(
            egui::vec2(PARAM_LABEL_WIDTH, 18.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                // Truncated, not wrapped nor overflowing: the panel takes as its
                // minimum width the one it has (`set_min_width`), so
                // a label wider than `PARAM_LABEL_WIDTH` widens it, and
                // on the next frame it widens again, without ever stopping.
                let label_response = ui
                    .add(
                        egui::Label::new(label)
                            .truncate()
                            .sense(egui::Sense::click()),
                    )
                    .on_hover_text(format!("{label}\n{}", t!("props.reset_hint")));
                response.reset = label_response.double_clicked();
                if label_response.clicked() && ui.input(|i| i.modifiers.alt) {
                    response.toggled_keyframe = true;
                }
                label_response.context_menu(|ui| {
                    if ui.button(t!("props.reset_param")).clicked() {
                        response.reset = true;
                        ui.close();
                    }
                });
            },
        );
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            // Flags set by `slider_field`: double click on the knob, Alt+click.
            ui.data_mut(|d| d.remove_temp::<(bool, bool)>(egui::Id::new("slider_flags")));
            response.changed = contents(ui);
            if reset_icon_button(ui).clicked() {
                response.reset = true;
            }
            let flags =
                ui.data_mut(|d| d.remove_temp::<(bool, bool)>(egui::Id::new("slider_flags")));
            if let Some((reset, alt)) = flags {
                response.reset |= reset;
                response.toggled_keyframe |= alt && keyframe.is_some();
            }
        });
    });
    response
}

/// Width of arrows plus toggle, so the labels of non-animatable rows line
/// up with the others.
fn keyframe_group_size(ui: &egui::Ui) -> egui::Vec2 {
    let spacing = ui.spacing().item_spacing.x;
    egui::vec2(
        KEYFRAME_ARROW_SIZE.x * 2.0 + KEYFRAME_TOGGLE_SIZE.x + spacing * 2.0,
        KEYFRAME_TOGGLE_SIZE.y,
    )
}

/// Adds a `kind` filter to the `targets` without one, or (`on` false)
/// removes it from those that have it.
pub(crate) fn toggle_filter_commands(
    tl: Option<&vv_core::Timeline>,
    targets: &[PanelTarget],
    kind: vv_core::FilterKind,
    on: bool,
) -> Vec<BoxedCommand> {
    targets
        .iter()
        .filter_map(|t| {
            let effects = target_effects(tl, t)?;
            if effects.filters.iter().any(|f| f.kind == kind) == on {
                return None;
            }
            let mut filters = effects.filters.clone();
            if on {
                filters.push(vv_core::ClipFilter::new(kind));
            } else {
                filters.retain(|f| f.kind != kind);
            }
            Some(set_filters((t.timeline, t.track_index, t.clip_id), filters))
        })
        .collect()
}

/// Sets, or with `None` removes, the `Colorize` filter of the targets.
pub(crate) fn set_tint_commands(
    tl: Option<&vv_core::Timeline>,
    targets: &[PanelTarget],
    tint: Option<vv_core::Rgba>,
) -> Vec<BoxedCommand> {
    targets
        .iter()
        .filter_map(|t| {
            let effects = target_effects(tl, t)?;
            let mut filters = effects.filters.clone();
            let at = filters
                .iter()
                .position(|f| f.kind == vv_core::FilterKind::Colorize);
            match (at, tint) {
                (Some(i), Some(color)) => filters[i].color = color,
                (None, Some(color)) => {
                    let mut filter = vv_core::ClipFilter::new(vv_core::FilterKind::Colorize);
                    filter.color = color;
                    filters.push(filter);
                }
                (Some(i), None) => {
                    filters.remove(i);
                }
                (None, None) => return None,
            }
            Some(set_filters((t.timeline, t.track_index, t.clip_id), filters))
        })
        .collect()
}

/// The effects of a clip targeted by the panel.
pub(crate) fn target_effects<'a>(
    tl: Option<&'a vv_core::Timeline>,
    t: &PanelTarget,
) -> Option<&'a vv_core::EffectStack> {
    tl?.clip(t.track_index, t.clip_id).map(|c| &c.effects)
}

/// Commands for the parameters changed relative to `before`, so the other
/// clips keep their own values. Default if the parameter is not animated,
/// a keyframe otherwise. Position moves by the same delta on all of them.
pub(crate) fn push_param_changes(
    pending: &mut Vec<BoxedCommand>,
    tl: Option<&vv_core::Timeline>,
    targets: &[PanelTarget],
    params: &[vv_core::TransformParam],
    transform: &vv_core::Transform,
    before: &vv_core::Transform,
) {
    let changed: Vec<_> = params
        .iter()
        .filter(|p| p.of(transform) != p.of(before))
        .collect();
    for t in targets {
        let Some(effects) = target_effects(tl, t) else {
            continue;
        };
        for &&param in &changed {
            let value = match param {
                vv_core::TransformParam::PositionX | vv_core::TransformParam::PositionY => {
                    effects.transform.track(param).value_at(t.source_frame) + param.of(transform)
                        - param.of(before)
                }
                _ => param.of(transform),
            };
            pending.push(if effects.transform.track(param).is_constant() {
                set_transform_param_default((t.timeline, t.track_index, t.clip_id), param, value)
            } else {
                upsert_transform_keyframe(
                    (t.timeline, t.track_index, t.clip_id),
                    t.source_frame,
                    param,
                    value,
                )
            });
        }
    }
}

/// A numeric field of a two-axis parameter (X/Y).
pub(crate) fn axis_field(
    ui: &mut egui::Ui,
    axis: &str,
    value: &mut f32,
    speed: f64,
    decimals: usize,
    range: std::ops::RangeInclusive<f32>,
) -> bool {
    ui.label(axis);
    let mut v = *value as f64;
    let changed = drag_field(
        ui,
        &mut v,
        speed,
        (*range.start() as f64)..=(*range.end() as f64),
        decimals,
        "",
    );
    if changed {
        *value = v as f32;
    }
    changed
}

/// Draggable numeric field. While dragging, the pointer is locked where it is
/// and the value follows the relative mouse movement: if it were
/// let run instead, the drag would stop once it reached the edge of the
/// screen. egui does not get there on its own, because with a locked pointer
/// it only receives `pointer.motion()` and no longer the absolute positions
/// `DragValue` is based on.
pub(crate) fn drag_field(
    ui: &mut egui::Ui,
    value: &mut f64,
    speed: f64,
    range: std::ops::RangeInclusive<f64>,
    decimals: usize,
    suffix: &str,
) -> bool {
    let mut shown = *value;
    let response = ui.add(
        egui::DragValue::new(&mut shown)
            .speed(0.0)
            .range(range.clone())
            .fixed_decimals(decimals)
            .min_decimals(decimals)
            .suffix(suffix)
            .update_while_editing(false),
    );
    let mut changed = false;
    if response.changed() {
        *value = shown;
        changed = true;
    }

    if response.drag_started() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::CursorGrab(
                egui::viewport::CursorGrab::Locked,
            ));
    }
    if response.dragged() {
        let (motion, precise) = ui.input(|i| (i.pointer.motion(), i.modifiers.shift));
        let dx = motion.map_or(0.0, |m| m.x) as f64;
        if dx != 0.0 {
            let speed = if precise { speed / 10.0 } else { speed };
            *value = (*value + dx * speed).clamp(*range.start(), *range.end());
            changed = true;
        }
    }
    if response.drag_stopped() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::CursorGrab(
                egui::viewport::CursorGrab::None,
            ));
    }
    if response.has_focus() {
        let (up, down) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            )
        });
        let step = speed.max(10f64.powi(-(decimals as i32)));
        if up != down {
            let delta = if up { step } else { -step };
            *value = (*value + delta).clamp(*range.start(), *range.end());
            changed = true;
        }
    }
    changed
}

/// A single-value parameter: slider plus numeric field.
pub(crate) fn slider_field(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    speed: f64,
    decimals: usize,
) -> bool {
    // The row has already spent its share on label, keyframe and reset:
    // what is left (minus the numeric field) all goes to the slider.
    ui.spacing_mut().slider_width = (ui.available_width() - 98.0).clamp(80.0, 260.0);
    let slider = ui.add(
        egui::Slider::new(value, range.clone())
            .show_value(false)
            .trailing_fill(false),
    );
    let alt_click = slider.clicked() && ui.input(|i| i.modifiers.alt);
    if slider.double_clicked() || alt_click {
        ui.data_mut(|d| {
            d.insert_temp(
                egui::Id::new("slider_flags"),
                (slider.double_clicked(), alt_click),
            )
        });
    }
    let mut v = *value as f64;
    let drag_changed = drag_field(
        ui,
        &mut v,
        speed,
        (*range.start() as f64)..=(*range.end() as f64),
        decimals,
        "",
    );
    if drag_changed {
        *value = v as f32;
    }
    (slider.changed() && !alt_click) || drag_changed
}

/// Id of the currently open dropdown menu, for whoever needs to know there is
/// a preview in progress.
const OPEN_COMBO: &str = "preview_combo_open";

/// Is there an open dropdown applying the preview of its entries?
/// While it lasts, the changes must be grouped into a single undo step.
pub(crate) fn preview_combo_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<egui::Id>(egui::Id::new(OPEN_COMBO)))
        .is_some_and(|id| egui::ComboBox::is_open(ctx, id))
}

/// Dropdown with preview: the wheel scrolls it even when closed and, when
/// open, the entry under the pointer is applied immediately. If it closes
/// without confirming with a click (Esc, click outside) it goes back to the value
/// it had before opening.
///
/// `items` are `(value, label, enabled)`.
pub(crate) fn preview_combo<T>(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut T,
    items: &[(T, String, bool)],
    width: Option<f32>,
    height: Option<f32>,
    disabled_hint: Option<&str>,
) -> bool
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let button_id = ui.make_persistent_id(egui::IdSalt::new(id_salt));
    let original_id = button_id.with("preview_original");
    let was_open = egui::ComboBox::is_open(ui.ctx(), button_id);
    let before = value.clone();
    let mut confirmed = false;

    let selected_text = items
        .iter()
        .find(|(v, _, _)| v == value)
        .map(|(_, label, _)| label.clone())
        .unwrap_or_default();
    let mut combo = egui::ComboBox::from_id_salt(id_salt).selected_text(selected_text);
    if let Some(width) = width {
        combo = combo.width(width);
    }
    if let Some(height) = height {
        combo = combo.height(height);
    }

    let response = combo
        .show_ui(ui, |ui| {
            for (item, label, enabled) in items {
                let response = ui
                    .add_enabled_ui(*enabled, |ui| ui.selectable_label(item == value, label))
                    .inner;
                if !*enabled {
                    if let Some(hint) = disabled_hint {
                        response.on_disabled_hover_text(hint);
                    }
                    continue;
                }
                if response.clicked() {
                    *value = item.clone();
                    confirmed = true;
                } else if response.hovered() && item != value {
                    *value = item.clone();
                }
            }
        })
        .response;

    if !was_open && response.contains_pointer() {
        let notches: i32 = ui.input(|i| {
            i.raw
                .events
                .iter()
                .map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => {
                        -delta.y.signum() as i32
                    }
                    _ => 0,
                })
                .sum()
        });
        if notches != 0 {
            let step = notches.signum() as isize;
            let start = items.iter().position(|(v, _, _)| v == value).unwrap_or(0) as isize;
            let mut i = start + step;
            while i >= 0 && i < items.len() as isize {
                if items[i as usize].2 {
                    *value = items[i as usize].0.clone();
                    break;
                }
                i += step;
            }
        }
        // The wheel over the menu must not also scroll the panel underneath.
        ui.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
    }

    let open = egui::ComboBox::is_open(ui.ctx(), button_id);
    if open {
        ui.ctx().data_mut(|d| {
            if !was_open {
                d.insert_temp(original_id, before.clone());
            }
            d.insert_temp(egui::Id::new(OPEN_COMBO), button_id);
        });
    } else if was_open {
        let original = ui.ctx().data_mut(|d| {
            let original = d.get_temp::<T>(original_id);
            d.remove::<T>(original_id);
            original
        });
        if let Some(original) = original
            && !confirmed
        {
            *value = original;
        }
    }

    *value != before
}

/// Keyframe toggle: the same diamond as the keyframe editor, filled when
/// the playhead is on a keyframe.
pub(crate) fn keyframe_button(ui: &mut egui::Ui, on_keyframe: bool) -> egui::Response {
    let tooltip = if on_keyframe {
        t!("props.remove_keyframe")
    } else {
        t!("props.add_keyframe")
    };
    let (rect, response) = ui.allocate_exact_size(KEYFRAME_TOGGLE_SIZE, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        if response.hovered() {
            ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
        }
        crate::keyframe_editor::paint_keyframe_diamond(
            ui.painter(),
            rect.center(),
            5.0,
            on_keyframe,
            visuals.fg_stroke.color,
        );
    }
    response.on_hover_text(tooltip)
}

pub(crate) const KEYFRAME_TOGGLE_SIZE: egui::Vec2 = egui::Vec2::new(18.0, 18.0);

/// Size of a keyframe navigation arrow.
const KEYFRAME_ARROW_SIZE: egui::Vec2 = egui::Vec2::new(14.0, 18.0);

/// Chevron to the previous or next keyframe, dimmed when there is none on
/// that side.
pub(crate) fn keyframe_arrow(
    ui: &mut egui::Ui,
    previous: bool,
    target: Option<FrameIdx>,
    tooltip: &str,
) -> Option<FrameIdx> {
    let sense = if target.is_some() {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(KEYFRAME_ARROW_SIZE, sense);
    let color = if target.is_some() {
        ui.style().interact(&response).fg_stroke.color
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke.color
    };
    let c = rect.center();
    let dx = if previous { 2.0 } else { -2.0 };
    ui.painter().add(egui::Shape::line(
        vec![
            c + egui::vec2(dx, -4.0),
            c + egui::vec2(-dx, 0.0),
            c + egui::vec2(dx, 4.0),
        ],
        egui::Stroke::new(1.5, color),
    ));
    let frame = target?;
    response.on_hover_text(tooltip).clicked().then_some(frame)
}

/// The clip a panel command acts on: timeline, track, id.
pub(crate) type ClipRef = (TimelineId, usize, ClipId);

pub(crate) type BoxedCommand = Box<dyn vv_core::Command>;

pub(crate) fn set_transform_param_default(
    (tl, track, clip): ClipRef,
    param: vv_core::TransformParam,
    value: f32,
) -> BoxedCommand {
    Box::new(vv_core::set_clip_transform_param(
        tl, track, clip, param, value,
    ))
}

pub(crate) fn set_flip((tl, track, clip): ClipRef, value: [bool; 2]) -> BoxedCommand {
    Box::new(vv_core::set_clip_flip(tl, track, clip, value))
}

pub(crate) fn reset_transform_params(
    (tl, track, clip): ClipRef,
    params: Vec<vv_core::TransformParam>,
    reset_flip: bool,
) -> BoxedCommand {
    Box::new(vv_core::ResetTransformParams::new(
        tl, track, clip, params, reset_flip,
    ))
}

pub(crate) fn set_gain_default((tl, track, clip): ClipRef, value: f32) -> BoxedCommand {
    Box::new(vv_core::set_clip_gain(tl, track, clip, value))
}

pub(crate) fn reset_gain((tl, track, clip): ClipRef) -> BoxedCommand {
    Box::new(vv_core::reset_clip_gain(tl, track, clip))
}

pub(crate) fn set_color_default((tl, track, clip): ClipRef, value: vv_core::Rgba) -> BoxedCommand {
    Box::new(vv_core::SetClipColor::new(tl, track, clip, value))
}

pub(crate) fn set_title((tl, track, clip): ClipRef, value: vv_core::TitleParams) -> BoxedCommand {
    Box::new(vv_core::set_clip_title(tl, track, clip, value))
}

pub(crate) fn blur_direction_label(direction: vv_core::BlurDirection) -> Cow<'static, str> {
    match direction {
        vv_core::BlurDirection::Both => t!("props.blur_both"),
        vv_core::BlurDirection::Horizontal => t!("props.blur_horizontal"),
        vv_core::BlurDirection::Vertical => t!("props.blur_vertical"),
    }
}

pub(crate) fn blend_mode_label(mode: vv_core::BlendMode) -> Cow<'static, str> {
    use vv_core::BlendMode as B;
    match mode {
        B::Normal => t!("blend.normal"),
        B::Add => t!("blend.add"),
        B::Multiply => t!("blend.multiply"),
        B::Screen => t!("blend.screen"),
        B::Overlay => t!("blend.overlay"),
        B::Darken => t!("blend.darken"),
        B::Lighten => t!("blend.lighten"),
        B::ColorDodge => t!("blend.color_dodge"),
        B::ColorBurn => t!("blend.color_burn"),
        B::HardLight => t!("blend.hard_light"),
        B::SoftLight => t!("blend.soft_light"),
        B::Difference => t!("blend.difference"),
        B::Exclusion => t!("blend.exclusion"),
        B::Subtract => t!("blend.subtract"),
        B::Divide => t!("blend.divide"),
    }
}

pub(crate) fn matte_label(mode: Option<vv_core::MatteMode>) -> Cow<'static, str> {
    use vv_core::MatteMode as M;
    match mode {
        None => t!("matte.none"),
        Some(M::Alpha) => t!("matte.alpha"),
        Some(M::AlphaInverted) => t!("matte.alpha_inverted"),
        Some(M::Luma) => t!("matte.luma"),
        Some(M::LumaInverted) => t!("matte.luma_inverted"),
    }
}

pub(crate) fn set_matte(
    (tl, track, clip): ClipRef,
    value: Option<vv_core::MatteMode>,
) -> BoxedCommand {
    Box::new(vv_core::set_clip_matte(tl, track, clip, value))
}

pub(crate) fn set_blend_mode(
    (tl, track, clip): ClipRef,
    value: vv_core::BlendMode,
) -> BoxedCommand {
    Box::new(vv_core::set_clip_blend_mode(tl, track, clip, value))
}

pub(crate) fn set_filters(
    (tl, track, clip): ClipRef,
    value: Vec<vv_core::ClipFilter>,
) -> BoxedCommand {
    Box::new(vv_core::set_clip_filters(tl, track, clip, value))
}

/// Command to save (or remove, with `value: None`) the transition
/// `sel`, single edge or crossing: the latter needs to find
/// `right_clip` from the existing crossing, it is not carried by
/// `TransitionSelection::Crossing` (which identifies only `left_clip`).
pub(crate) fn set_transition_command(
    project: &vv_core::Project,
    timeline_id: TimelineId,
    sel: timeline_ui::TransitionSelection,
    value: Option<vv_core::Transition>,
) -> BoxedCommand {
    match sel {
        timeline_ui::TransitionSelection::Edge((track_index, clip_id), edge) => Box::new(
            vv_core::set_clip_transition(timeline_id, track_index, clip_id, edge, value),
        ),
        timeline_ui::TransitionSelection::Crossing(track_index, left_clip) => {
            let right_clip = project.timelines[timeline_id]
                .tracks
                .get(track_index)
                .and_then(|t| t.crossing_from(left_clip))
                .map(|c| c.right_clip);
            let crossing_value = match (value, right_clip) {
                (Some(transition), Some(right_clip)) => Some(vv_core::CrossTransition {
                    left_clip,
                    right_clip,
                    transition,
                }),
                _ => None,
            };
            Box::new(vv_core::SetCrossTransition::new(
                timeline_id,
                track_index,
                left_clip,
                crossing_value,
            ))
        }
    }
}

pub(crate) fn upsert_keyframe(
    (tl, track, clip): ClipRef,
    frame: FrameIdx,
    value: vv_core::KeyframeValue,
) -> BoxedCommand {
    Box::new(vv_core::UpsertKeyframe::new(
        tl,
        track,
        clip,
        frame,
        value,
        vv_core::Interpolation::Linear,
    ))
}

pub(crate) fn upsert_transform_keyframe(
    clip: ClipRef,
    frame: FrameIdx,
    param: vv_core::TransformParam,
    value: f32,
) -> BoxedCommand {
    upsert_keyframe(
        clip,
        frame,
        vv_core::KeyframeValue::TransformParam(param, value),
    )
}

pub(crate) fn upsert_gain_keyframe(clip: ClipRef, frame: FrameIdx, value: f32) -> BoxedCommand {
    upsert_keyframe(clip, frame, vv_core::KeyframeValue::Gain(value))
}

pub(crate) fn upsert_color_keyframe(
    clip: ClipRef,
    frame: FrameIdx,
    value: vv_core::Rgba,
) -> BoxedCommand {
    upsert_keyframe(clip, frame, vv_core::KeyframeValue::Color(value))
}

/// Hold: a text has no values in between.
pub(crate) fn upsert_text_keyframe(
    (tl, track, clip): ClipRef,
    frame: FrameIdx,
    text: String,
) -> BoxedCommand {
    Box::new(vv_core::UpsertKeyframe::new(
        tl,
        track,
        clip,
        frame,
        vv_core::KeyframeValue::Text(text),
        vv_core::Interpolation::Hold,
    ))
}

pub(crate) fn remove_keyframe(
    (tl, track, clip): ClipRef,
    frame: FrameIdx,
    target: vv_core::KeyframeTarget,
) -> BoxedCommand {
    Box::new(vv_core::RemoveKeyframe::new(tl, track, clip, target, frame))
}

pub(crate) fn remove_transform_keyframe(
    clip: ClipRef,
    frame: FrameIdx,
    param: vv_core::TransformParam,
) -> BoxedCommand {
    remove_keyframe(clip, frame, vv_core::KeyframeTarget::TransformParam(param))
}

pub(crate) fn remove_gain_keyframe(clip: ClipRef, frame: FrameIdx) -> BoxedCommand {
    remove_keyframe(clip, frame, vv_core::KeyframeTarget::Gain)
}

pub(crate) fn remove_color_keyframe(clip: ClipRef, frame: FrameIdx) -> BoxedCommand {
    remove_keyframe(clip, frame, vv_core::KeyframeTarget::Color)
}

impl VenturiApp {
    /// The values to show in the properties panel for a target clip,
    /// evaluated at its `source_frame`.
    pub(crate) fn clip_panel_info(&self, target: PanelTarget) -> Option<ClipPanelInfo> {
        let timeline_id = self.timeline_id?;
        let timeline_size = self.session.project.timelines[timeline_id].resolution;
        let clip =
            self.session.project.timelines[timeline_id].clip(target.track_index, target.clip_id)?;
        let frame = target.source_frame;
        // A keyframe outside the trim would take the playhead outside the clip.
        let in_clip = |f: &FrameIdx| (clip.source_in()..clip.source_out()).contains(f);
        Some(ClipPanelInfo {
            is_solid_color: target.is_solid_color,
            source_size: frame_provider::clip_source_size(
                &self.session.project,
                clip,
                timeline_size,
            ),
            timeline_size,
            params: vv_core::TransformParam::ALL
                .iter()
                .map(|p| {
                    let track = clip.effects.transform.track(*p);
                    RowKeyframe {
                        on_keyframe: track.keyframe_at(frame).is_some(),
                        prev: clip
                            .effects
                            .transform
                            .previous_keyframe(&[*p], frame)
                            .filter(in_clip),
                        next: clip
                            .effects
                            .transform
                            .next_keyframe(&[*p], frame)
                            .filter(in_clip),
                    }
                })
                .collect(),
            transform: clip.effects.transform.value_at(frame),
            gain_kf_here: clip.effects.gain_db.keyframe_at(frame).is_some(),
            gain: clip.effects.gain_db.value_at(frame),
            gain_prev: clip.effects.gain_db.keyframe_before(frame).filter(in_clip),
            gain_next: clip.effects.gain_db.keyframe_after(frame).filter(in_clip),
            color_kf_here: clip
                .effects
                .color
                .as_ref()
                .and_then(|k| k.keyframe_at(frame))
                .is_some(),
            color: clip
                .effects
                .color
                .as_ref()
                .map(|k| k.value_at(frame))
                .unwrap_or(vv_core::edit::DEFAULT_SOLID_COLOR),
            title: clip.effects.title.as_ref().map(|t| t.at(frame)),
            text_key: clip.effects.title.as_ref().map_or(RowKeyframe::NONE, |t| {
                RowKeyframe::of(&t.content, frame, in_clip)
            }),
            offset_key: match clip.effects.title.as_ref().map(|t| &t.style.fill) {
                Some(vv_core::TextFill::Gradient(g)) => RowKeyframe::of(&g.offset, frame, in_clip),
                _ => RowKeyframe::NONE,
            },
            filters: clip
                .effects
                .filters
                .iter()
                .map(|f| crate::FilterPanelInfo {
                    kind: f.kind,
                    enabled: f.enabled,
                    radius: f.radius.value_at(frame),
                    radius_key: RowKeyframe::of(&f.radius, frame, in_clip),
                    direction: f.direction.value_at(frame),
                    direction_key: RowKeyframe::of(&f.direction, frame, in_clip),
                    amount: f.amount.value_at(frame),
                    amount_key: RowKeyframe::of(&f.amount, frame, in_clip),
                    grade: crate::grade_panel::GradeInfo::of(&f.grade, frame, in_clip),
                    offset: [f.offset[0].value_at(frame), f.offset[1].value_at(frame)],
                    offset_key: RowKeyframe::of(&f.offset[0], frame, in_clip)
                        .merge(RowKeyframe::of(&f.offset[1], frame, in_clip)),
                    grow: f.grow.value_at(frame),
                    grow_key: RowKeyframe::of(&f.grow, frame, in_clip),
                    color: f.color,
                })
                .collect(),
            blend_mode: clip.effects.blend_mode,
            matte: clip.effects.matte,
            tintable: match clip.source {
                vv_core::ClipSource::Media(id) => self
                    .session
                    .project
                    .media_pool
                    .get(id)
                    .is_some_and(|m| crate::stickers::is_tintable_path(&m.path)),
                _ => false,
            },
            tint: clip
                .effects
                .filters
                .iter()
                .find(|f| f.kind == vv_core::FilterKind::Colorize)
                .map(|f| f.color),
        })
    }

    pub(crate) fn apply_effect_changes(
        &mut self,
        mut commands: Vec<BoxedCommand>,
        pointer_down: bool,
    ) {
        if !commands.is_empty() {
            if pointer_down && self.edit_drag_group.is_none() {
                self.edit_drag_group = Some(self.session.history.begin_group());
            }
            let cmd = if commands.len() == 1 {
                commands.remove(0)
            } else {
                Box::new(vv_core::CompositeCommand::new(
                    commands[0].label(),
                    commands,
                ))
            };
            self.session
                .history
                .do_command(&mut self.session.project, cmd);
        }
        if !pointer_down && let Some(mark) = self.edit_drag_group.take() {
            self.session.history.end_group(mark);
        }
    }

    /// Panel of a selected transition (single edge or crossing):
    /// takes the place of the Video/Audio/Selection tabs while it stays
    /// selected (see `TimelineState::selected_transition`).
    fn show_transition_panel(
        &mut self,
        ui: &mut egui::Ui,
        sel: timeline_ui::TransitionSelection,
        pending: &mut Vec<BoxedCommand>,
    ) {
        let Some(timeline_id) = self.timeline_id else {
            return;
        };
        let tl = &self.session.project.timelines[timeline_id];
        // `before`/`max_duration` tell the two cases apart only here: from here
        // down the controls are identical, and the saving/removal at the
        // bottom picks the right command itself based on `sel`.
        let (before, max_duration) = match sel {
            timeline_ui::TransitionSelection::Edge((track_index, clip_id), edge) => {
                let Some(clip) = tl.clip(track_index, clip_id) else {
                    return;
                };
                let Some(transition) = (match edge {
                    vv_core::FadeEdge::In => clip.effects.transition_in.clone(),
                    vv_core::FadeEdge::Out => clip.effects.transition_out.clone(),
                }) else {
                    return;
                };
                (transition, clip.timeline_len.max(1))
            }
            timeline_ui::TransitionSelection::Crossing(track_index, left_clip) => {
                let Some(track) = tl.tracks.get(track_index) else {
                    return;
                };
                let Some(crossing) = track.crossing_from(left_clip) else {
                    return;
                };
                let max_duration = match (
                    track.clip(crossing.left_clip),
                    track.clip(crossing.right_clip),
                ) {
                    (Some(left), Some(right)) => {
                        (2 * left.timeline_len.min(right.timeline_len)).max(1)
                    }
                    _ => return,
                };
                (crossing.transition.clone(), max_duration)
            }
        };
        // The clip (or the pair) was deleted or the transition removed
        // from under the selection (e.g. undo): nothing to show, already handled
        // above with the `return`s.
        let mut transition = before.clone();
        let fps = tl.fps.as_f64().max(1.0);

        crate::ui_kit::heading(ui, t!("props.transition"));
        match transition.asset.as_ref().and_then(|fx| {
            vv_render::assets::library()
                .get(&fx.id)
                .map(|a| a.name.get(&rust_i18n::locale()).to_owned())
        }) {
            Some(name) => ui.label(name),
            None => ui.label(timeline_ui::transition_kind_label(transition.kind)),
        };
        ui.separator();

        ui.horizontal(|ui| {
            ui.label(t!("props.duration"));
            let mut secs = transition.duration as f64 / fps;
            if drag_field(
                ui,
                &mut secs,
                0.02,
                0.0..=(max_duration as f64 / fps),
                2,
                " s",
            ) {
                transition.duration = ((secs * fps).round() as FrameIdx).clamp(1, max_duration);
            }
            let mut frames = transition.duration as f64;
            if drag_field(ui, &mut frames, 0.25, 1.0..=max_duration as f64, 0, "") {
                transition.duration = (frames.round() as FrameIdx).clamp(1, max_duration);
            }
            ui.label(t!("props.frames"));
        });

        if transition.duration >= max_duration {
            ui.small(t!("fx.transition_limit"));
        }
        crate::VenturiApp::show_transition_params(ui, &mut transition);

        if transition.kind.has_direction() && transition.asset.is_none() {
            ui.horizontal(|ui| {
                ui.label(t!("props.direction"));
                let items: Vec<_> = vv_core::PushDirection::ALL
                    .iter()
                    .map(|d| (*d, timeline_ui::push_direction_label(*d).to_string(), true))
                    .collect();
                preview_combo(
                    ui,
                    "transition_direction",
                    &mut transition.direction,
                    &items,
                    None,
                    None,
                    None,
                );
            });
        }

        ui.horizontal(|ui| {
            ui.label(t!("props.ease"));
            let items: Vec<_> = vv_core::Ease::ALL
                .iter()
                .map(|e| (*e, timeline_ui::ease_label(*e).to_string(), true))
                .collect();
            preview_combo(
                ui,
                "transition_ease",
                &mut transition.ease,
                &items,
                None,
                None,
                None,
            );
        });

        ui.horizontal(|ui| {
            ui.label(t!("props.transition_curve"));
            ui.add(egui::Slider::new(&mut transition.curve, 0.0..=1.0));
        });

        if transition != before {
            pending.push(set_transition_command(
                &self.session.project,
                timeline_id,
                sel,
                Some(transition),
            ));
        }

        ui.add_space(crate::theme::SPACE_2);
        if ui.button(t!("props.remove_transition")).clicked() {
            pending.push(set_transition_command(
                &self.session.project,
                timeline_id,
                sel,
                None,
            ));
            self.timeline_state.selected_transition = None;
        }
    }

    /// Returns the effect changes and the playhead jump, if any,
    /// to be applied after the drawing.
    pub(crate) fn show_properties_panel(
        &mut self,
        ui: &mut egui::Ui,
        video_targets: &[PanelTarget],
        audio_targets: &[PanelTarget],
    ) -> (Vec<BoxedCommand>, Option<FrameIdx>) {
        let mut pending_effects: Vec<BoxedCommand> = Vec::new();
        // The panel's keyframe navigation arrows move the
        // playhead: applied after the drawing, like the effect changes.
        let mut pending_playhead: Option<FrameIdx> = None;

        ui.scope(|ui| {
                    // Fixed bar: a floating one would cover the resets on the right.
                    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                        )
                        .show(ui, |ui| {
                        let selected_count = self.timeline_state.selected.len();
                        if let Some(sel) = self.timeline_state.selected_transition {
                            self.show_transition_panel(ui, sel, &mut pending_effects);
                        } else if let Some(element) = video_targets
                            .first()
                            .filter(|t| self.is_effect_element(t))
                        {
                            if video_targets.len() > 1 {
                                ui.small(t!("props.applies_to_first"));
                            }
                            if let Some(frame) = self.show_asset_effects_section(ui, element, &mut pending_effects) {
                                pending_playhead = Some(frame);
                            }
                        } else if selected_count > 0 {
                            let subtitle_ms = video_targets.first().and_then(|t| self.subtitle_clip_ms(t));
                            // Opening a subtitle shows the list; leaving them falls back to Video.
                            let on_subtitle = subtitle_ms.is_some();
                            if on_subtitle != self.subtitles.panel_on_subtitle {
                                self.subtitles.panel_on_subtitle = on_subtitle;
                                if on_subtitle {
                                    self.clip_tab = properties_tabs::ClipTab::Subtitles;
                                } else if self.clip_tab == properties_tabs::ClipTab::Subtitles {
                                    self.clip_tab = properties_tabs::ClipTab::Video;
                                }
                            }
                            if video_targets.len() == 1 { self.show_ai_properties(ui, video_targets[0], &mut pending_effects); }
                            properties_tabs::tab_bar(ui, &mut self.clip_tab, on_subtitle);
                            ui.separator();
                            self.properties_tab = if self.clip_tab == properties_tabs::ClipTab::Audio {
                                PropertiesTab::Audio
                            } else {
                                PropertiesTab::Video
                            };

                            // Values from the first clip of the tab, changes to all of them.
                            {
                            let targets = if self.properties_tab == PropertiesTab::Audio {
                                audio_targets
                            } else {
                                video_targets
                            };
                            let primary = targets.first().copied();
                            let info = primary.and_then(|t| self.clip_panel_info(t));

                            match (primary, info) {
                                (Some(primary), Some(info)) => {
                                    let ClipPanelInfo {
                                        is_solid_color,
                                        source_size,
                                        timeline_size,
                                        mut transform,
                                        gain_kf_here,
                                        mut gain,
                                        gain_prev,
                                        gain_next,
                                        color_kf_here,
                                        mut color,
                                        ..
                                    } = info.clone();
                                    let linked = self.show_subtitle_link(ui, &primary, &mut pending_effects);
                                    if targets.len() > 1 && !linked {
                                        ui.small(t!("props.applies_to_all", count = targets.len()));
                                    }
                                    let tab = self.clip_tab;
                                    let sub = if tab == properties_tabs::ClipTab::Video {
                                        let items = properties_tabs::VIDEO_SUB_TABS.map(|s| (s, s.label()));
                                        properties_tabs::segmented(ui, "video_subtab", &items)
                                    } else {
                                        properties_tabs::VideoSubTab::Basic
                                    };
                                    ui.add_space(crate::theme::SPACE_2);
                                    let show_base = tab == properties_tabs::ClipTab::Video
                                        && sub == properties_tabs::VideoSubTab::Basic;
                                    let show_mask = tab == properties_tabs::ClipTab::Video
                                        && sub == properties_tabs::VideoSubTab::Mask;
                                    match tab {
                                        properties_tabs::ClipTab::Subtitles => self.show_subtitle_lines(ui, subtitle_ms, false),
                                        properties_tabs::ClipTab::Speed => self.show_speed_tab(ui, targets),
                                        properties_tabs::ClipTab::Animation => match info.title.clone() {
                                            Some(before) => {
                                                let mut title = before.clone();
                                                let words = self.transcript_word_ms(&primary, &title);
                                                if text_anim_panel::show(ui, &mut title, timeline_size, words) {
                                                    let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                                    for t in targets.iter().filter(|t| t.is_text) {
                                                        let Some(current) = tl
                                                            .and_then(|tl| tl.tracks.get(t.track_index))
                                                            .and_then(|tr| tr.clip(t.clip_id))
                                                            .and_then(|c| c.effects.title.as_ref())
                                                        else {
                                                            continue;
                                                        };
                                                        let edited = apply_title_edit(current, &before, &title);
                                                        if edited != *current {
                                                            pending_effects.push(set_title((t.timeline, t.track_index, t.clip_id), edited));
                                                        }
                                                    }
                                                }
                                            }
                                            None => {
                                                let current = self.session.project.timelines[primary.timeline]
                                                    .clip(primary.track_index, primary.clip_id)
                                                    .map(|c| c.effects.animations.clone());
                                                if let Some(mut animations) = current {
                                                    let (changed, restart) = self.show_clip_animations(ui, &mut animations);
                                                    if restart {
                                                        pending_playhead = self.session.project.timelines[primary.timeline]
                                                            .clip(primary.track_index, primary.clip_id)
                                                            .map(|c| c.timeline_start);
                                                    }
                                                    if changed {
                                                        for t in targets.iter().filter(|t| !t.is_text) {
                                                            pending_effects.push(Box::new(vv_core::SetClipValue::new(
                                                                t.timeline, t.track_index, t.clip_id,
                                                                vv_core::CommandLabel::Transform,
                                                                animations.clone(), |c| &mut c.effects.animations,
                                                            )));
                                                        }
                                                    }
                                                }
                                            },
                                        },
                                        _ => {}
                                    }
                                    if tab == properties_tabs::ClipTab::Animation {
                                        if let Some(frame) = self.show_motion_section(ui, targets, &mut pending_effects) {
                                            pending_playhead = Some(frame);
                                        }
                                        self.show_beat_pulse_section(ui, targets, &mut pending_effects);
                                    }

                                    let is_text = show_base && info.title.is_some();
                                    if is_text {
                                            let before = info.title.clone().unwrap_or_default();
                                            let mut title = before.clone();
                                            let (changed, text_row, offset_row) = title_editor(ui, &mut title, info.text_key, info.offset_key, timeline_size, &mut self.fonts);
                                            if changed || text_row.toggled_keyframe || offset_row.toggled_keyframe {
                                                let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                                for t in targets.iter().filter(|t| t.is_text) {
                                                    let Some(current) = tl
                                                        .and_then(|tl| tl.tracks.get(t.track_index))
                                                        .and_then(|tr| tr.clip(t.clip_id))
                                                        .and_then(|c| c.effects.title.as_ref())
                                                    else {
                                                        continue;
                                                    };
                                                    let clip_ref = (t.timeline, t.track_index, t.clip_id);
                                                    // Before the keyframes: it replaces the whole title.
                                                    let mut edited = apply_title_edit(current, &before, &title);
                                                    // The words of the other subtitles stay theirs.
                                                    let own_text = self.timeline_state.selected.contains(&(t.track_index, t.clip_id));
                                                    if !own_text {
                                                        edited.content = current.content.clone();
                                                    }
                                                    if edited != *current {
                                                        pending_effects.push(set_title(clip_ref, edited));
                                                    }
                                                    let offset_now = match &title.style.fill {
                                                        vv_core::TextFill::Gradient(g) => Some(g.offset.default),
                                                        vv_core::TextFill::Solid => None,
                                                    };
                                                    if let (Some(value), vv_core::TextFill::Gradient(cur)) = (offset_now, &current.style.fill) {
                                                        if offset_row.toggled_keyframe {
                                                            if cur.offset.keyframe_at(t.source_frame).is_some() {
                                                                pending_effects.push(remove_keyframe(clip_ref, t.source_frame, vv_core::KeyframeTarget::GradientOffset));
                                                            } else {
                                                                pending_effects.push(upsert_keyframe(clip_ref, t.source_frame, vv_core::KeyframeValue::GradientOffset(cur.offset.value_at(t.source_frame))));
                                                            }
                                                        } else if !cur.offset.is_constant() && cur.offset.value_at(t.source_frame) != value {
                                                            pending_effects.push(upsert_keyframe(clip_ref, t.source_frame, vv_core::KeyframeValue::GradientOffset(value)));
                                                        }
                                                    }
                                                    let text = &title.content.default;
                                                    if own_text && text_row.toggled_keyframe {
                                                        if current.content.keyframe_at(t.source_frame).is_some() {
                                                            pending_effects.push(remove_keyframe(clip_ref, t.source_frame, vv_core::KeyframeTarget::Text));
                                                        } else {
                                                            let text = current.content.value_at(t.source_frame);
                                                            pending_effects.push(upsert_text_keyframe(clip_ref, t.source_frame, text));
                                                        }
                                                    } else if own_text && before.content != title.content && !current.content.is_constant() {
                                                        pending_effects.push(upsert_text_keyframe(clip_ref, t.source_frame, text.clone()));
                                                    }
                                                }
                                            }
                                            if let Some(source_frame) = text_row.goto {
                                                pending_playhead = self
                                                    .timeline_id
                                                    .and_then(|tid| {
                                                        self.session.project.timelines[tid]
                                                            .clip(primary.track_index, primary.clip_id)
                                                    })
                                                    .map(|c| c.timeline_frame_at(source_frame));
                                            }
                                            // A shortcut to the filter, edited in its section below.
                                            ui.add_space(crate::theme::SPACE_2);
                                            let had_shadow = info.filters.iter().any(|f| f.kind == vv_core::FilterKind::DropShadow);
                                            let mut shadow = had_shadow;
                                            title_section_header(ui, &t!("props.drop_shadow"), &mut shadow);
                                            if shadow != had_shadow {
                                                let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                                let titles: Vec<_> = targets.iter().filter(|t| t.is_text).cloned().collect();
                                                pending_effects.extend(toggle_filter_commands(tl, &titles, vv_core::FilterKind::DropShadow, shadow));
                                            }
                                            ui.add_space(crate::theme::SPACE_2);
                                            if ui.button(t!("ribbon.save_template")).clicked() {
                                                self.save_text_template(before.clone());
                                            }
                                            ui.add_space(crate::theme::SPACE_2);
                                            self.show_bubble_section(ui, targets, &mut pending_effects);
                                    }
                                    match self.properties_tab {
                                        PropertiesTab::Video
                                            if !matches!(
                                                tab,
                                                properties_tabs::ClipTab::Video | properties_tabs::ClipTab::Adjust
                                            ) => {}
                                        PropertiesTab::Video => {
                                            use vv_core::TransformParam as P;
                                            let (source_w, source_h) =
                                                (source_size.0 as f32, source_size.1 as f32);

                                            // Diamond of a row: on a keyframe if any of its parameters is (X and Y can be keyed separately).
                                            let row_keyframe = |params: &[P]| RowKeyframe {
                                                on_keyframe: params
                                                    .iter()
                                                    .any(|p| info.params[p.index()].on_keyframe),
                                                prev: params
                                                    .iter()
                                                    .filter_map(|p| info.params[p.index()].prev)
                                                    .max(),
                                                next: params
                                                    .iter()
                                                    .filter_map(|p| info.params[p.index()].next)
                                                    .min(),
                                            };

                                            const TRANSFORM_PARAMS: [P; 7] = [
                                                P::ZoomX,
                                                P::ZoomY,
                                                P::PositionX,
                                                P::PositionY,
                                                P::Rotation,
                                                P::AnchorX,
                                                P::AnchorY,
                                            ];
                                            const CROP_PARAMS: [P; 5] = [
                                                P::CropLeft,
                                                P::CropTop,
                                                P::CropRight,
                                                P::CropBottom,
                                                P::CropSoftness,
                                            ];

                                            // Rows with the parameters their diamond animates; resetting a row
                                            // clears them, keyframes included.
                                            let mut rows: Vec<(Vec<P>, RowResponse)> = Vec::new();
                                            let mut reset_groups: Vec<(Vec<P>, bool)> = Vec::new();
                                            let mut keyed_sections: Vec<&[P]> = Vec::new();
                                            let all_keyed = |params: &[P]| {
                                                Some(params.iter().all(|p| info.params[p.index()].on_keyframe))
                                            };

                                            if show_base {
                                            let header = keyed_section_header(ui, &t!("props.transform"), true, all_keyed(&TRANSFORM_PARAMS));
                                            let (open, reset) = (header.open, header.reset);
                                            if header.toggled_keyframe {
                                                keyed_sections.push(&TRANSFORM_PARAMS);
                                            }
                                            if reset {
                                                reset_groups.push((TRANSFORM_PARAMS.to_vec(), true));
                                            }
                                            if open {

                                            let zoom_params = vec![P::ZoomX, P::ZoomY];
                                            let uniform = self.zoom_link;
                                            let row = param_row(
                                                ui,
                                                &t!("props.resize"),
                                                Some(row_keyframe(&zoom_params)),
                                                |ui| {
                                                    if uniform {
                                                        let mut percent = transform.zoom[0] * 100.0;
                                                        let changed =
                                                            slider_field(ui, &mut percent, 1.0..=1000.0, 1.0, 0);
                                                        if changed {
                                                            transform.zoom = [percent / 100.0; 2];
                                                        }
                                                        changed
                                                    } else {
                                                        let x = axis_field(ui, "X", &mut transform.zoom[0], 0.01, 3, 0.01..=20.0);
                                                        let y = axis_field(ui, "Y", &mut transform.zoom[1], 0.01, 3, 0.01..=20.0);
                                                        x || y
                                                    }
                                                },
                                            );
                                            rows.push((zoom_params.clone(), row));
                                            let mut uniform_row = param_row(ui, &t!("props.uniform"), None, |ui| {
                                                let toggled = ui.checkbox(&mut self.zoom_link, "").changed();
                                                if toggled && self.zoom_link {
                                                    transform.zoom[1] = transform.zoom[0];
                                                }
                                                toggled && self.zoom_link
                                            });
                                            uniform_row.reset = false;
                                            rows.push((zoom_params, uniform_row));

                                            let position_params = vec![P::PositionX, P::PositionY];
                                            let row = param_row(
                                                ui,
                                                &t!("props.position"),
                                                Some(row_keyframe(&position_params)),
                                                |ui| {
                                                    let x = axis_field(
                                                        ui,
                                                        "X",
                                                        &mut transform.position[0],
                                                        1.0,
                                                        1,
                                                        f32::NEG_INFINITY..=f32::INFINITY,
                                                    );
                                                    let y = axis_field(
                                                        ui,
                                                        "Y",
                                                        &mut transform.position[1],
                                                        1.0,
                                                        1,
                                                        f32::NEG_INFINITY..=f32::INFINITY,
                                                    );
                                                    x || y
                                                },
                                            );
                                            rows.push((position_params, row));

                                            let rotation_params = vec![P::Rotation];
                                            let row = param_row(
                                                ui,
                                                &t!("props.rotation"),
                                                Some(row_keyframe(&rotation_params)),
                                                |ui| {
                                                    slider_field(
                                                        ui,
                                                        &mut transform.rotation,
                                                        -180.0..=180.0,
                                                        0.5,
                                                        1,
                                                    )
                                                },
                                            );
                                            rows.push((rotation_params, row));

                                            let anchor_params = vec![P::AnchorX, P::AnchorY];
                                            let row = param_row(
                                                ui,
                                                &t!("props.anchor_point"),
                                                Some(row_keyframe(&anchor_params)),
                                                |ui| {
                                                    let x = axis_field(
                                                        ui,
                                                        "X",
                                                        &mut transform.anchor[0],
                                                        1.0,
                                                        1,
                                                        f32::NEG_INFINITY..=f32::INFINITY,
                                                    );
                                                    let y = axis_field(
                                                        ui,
                                                        "Y",
                                                        &mut transform.anchor[1],
                                                        1.0,
                                                        1,
                                                        f32::NEG_INFINITY..=f32::INFINITY,
                                                    );
                                                    x || y
                                                },
                                            );
                                            rows.push((anchor_params, row));

                                            // The flip is not animated: no
                                            // diamond, only the reset.
                                            let flip_row = param_row(ui, &t!("props.flip"), None, |ui| {
                                                let x = ui
                                                    .selectable_label(transform.flip[0], "⬌")
                                                    .on_hover_text(t!("props.flip_h"))
                                                    .clicked();
                                                let y = ui
                                                    .selectable_label(transform.flip[1], "⬍")
                                                    .on_hover_text(t!("props.flip_v"))
                                                    .clicked();
                                                transform.flip[0] ^= x;
                                                transform.flip[1] ^= y;
                                                x || y
                                            });
                                            if flip_row.changed {
                                                let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                                for t in targets {
                                                    let Some(effects) = target_effects(tl, t) else {
                                                        continue;
                                                    };
                                                    // Only the clicked axis.
                                                    let mut flip = effects.transform.flip;
                                                    for (axis, value) in flip.iter_mut().enumerate() {
                                                        if transform.flip[axis] != info.transform.flip[axis] {
                                                            *value = transform.flip[axis];
                                                        }
                                                    }
                                                    pending_effects.push(set_flip((t.timeline, t.track_index, t.clip_id), flip));
                                                }
                                            }
                                            if flip_row.reset {
                                                reset_groups.push((Vec::new(), true));
                                            }
                                            self.show_align_row(ui, targets, &info, &mut pending_effects);
                                            }

                                            ui.add_space(crate::theme::SPACE_2);
                                            let header = keyed_section_header(ui, &t!("props.cropping"), true, all_keyed(&CROP_PARAMS));
                                            let (open, reset) = (header.open, header.reset);
                                            if header.toggled_keyframe {
                                                keyed_sections.push(&CROP_PARAMS);
                                            }
                                            if reset {
                                                reset_groups.push((CROP_PARAMS.to_vec(), false));
                                            }
                                            if open {

                                            for (label, param, index, limit) in [
                                                (t!("props.crop_left"), P::CropLeft, 0, source_w),
                                                (t!("props.crop_right"), P::CropRight, 2, source_w),
                                                (t!("props.crop_top"), P::CropTop, 1, source_h),
                                                (t!("props.crop_bottom"), P::CropBottom, 3, source_h),
                                            ] {
                                                let params = vec![param];
                                                let row = param_row(
                                                    ui,
                                                    &label,
                                                    Some(row_keyframe(&params)),
                                                    |ui| {
                                                        slider_field(
                                                            ui,
                                                            &mut transform.crop[index],
                                                            0.0..=limit,
                                                            1.0,
                                                            1,
                                                        )
                                                    },
                                                );
                                                rows.push((params, row));
                                            }
                                            // The two opposite crops cannot
                                            // eat the whole frame from each other:
                                            // at least one pixel is left.
                                            transform.crop[0] =
                                                transform.crop[0].min(source_w - 1.0 - transform.crop[2]);
                                            transform.crop[1] =
                                                transform.crop[1].min(source_h - 1.0 - transform.crop[3]);

                                            let softness_params = vec![P::CropSoftness];
                                            let row = param_row(
                                                ui,
                                                &t!("props.softness"),
                                                Some(row_keyframe(&softness_params)),
                                                |ui| {
                                                    let limit = source_w.min(source_h) / 2.0;
                                                    slider_field(
                                                        ui,
                                                        &mut transform.crop_softness,
                                                        -limit..=limit,
                                                        1.0,
                                                        1,
                                                    )
                                                },
                                            );
                                            rows.push((softness_params, row));
                                            }

                                            ui.add_space(crate::theme::SPACE_2);
                                            let mut blend_mode = info.blend_mode;
                                            let mut blend_changed = false;
                                            let mut matte = info.matte;
                                            let mut matte_changed = false;
                                            let header = keyed_section_header(ui, &t!("props.composite"), true, all_keyed(&[P::Opacity]));
                                            let (open, reset) = (header.open, header.reset);
                                            if header.toggled_keyframe {
                                                keyed_sections.push(&[P::Opacity]);
                                            }
                                            if reset {
                                                reset_groups.push((vec![P::Opacity], false));
                                                blend_mode = vv_core::BlendMode::Normal;
                                                blend_changed = true;
                                                matte = None;
                                                matte_changed = true;
                                            }
                                            if open {

                                            let row = param_row(ui, &t!("props.composite_mode"), None, |ui| {
                                                let items: Vec<_> = vv_core::BlendMode::ALL
                                                    .iter()
                                                    .map(|mode| (*mode, blend_mode_label(*mode).to_string(), true))
                                                    .collect();
                                                preview_combo(
                                                    ui,
                                                    "clip_blend_mode",
                                                    &mut blend_mode,
                                                    &items,
                                                    Some(ui.available_width()),
                                                    None,
                                                    None,
                                                )
                                            });
                                            blend_changed |= row.changed;
                                            if row.reset {
                                                blend_mode = vv_core::BlendMode::Normal;
                                                blend_changed = true;
                                            }
                                            if blend_changed {
                                                for t in targets {
                                                    pending_effects.push(set_blend_mode((t.timeline, t.track_index, t.clip_id), blend_mode));
                                                }
                                            }

                                            let row = param_row(ui, &t!("props.matte"), None, |ui| {
                                                let items: Vec<_> = std::iter::once(None)
                                                    .chain(vv_core::MatteMode::ALL.map(Some))
                                                    .map(|mode| (mode, matte_label(mode).to_string(), true))
                                                    .collect();
                                                preview_combo(
                                                    ui,
                                                    "clip_matte",
                                                    &mut matte,
                                                    &items,
                                                    Some(ui.available_width()),
                                                    None,
                                                    None,
                                                )
                                            });
                                            matte_changed |= row.changed;
                                            if row.reset {
                                                matte = None;
                                                matte_changed = true;
                                            }
                                            if matte_changed {
                                                for t in targets {
                                                    pending_effects.push(set_matte((t.timeline, t.track_index, t.clip_id), matte));
                                                }
                                            }

                                            let opacity_params = vec![P::Opacity];
                                            let row = param_row(
                                                ui,
                                                &t!("props.opacity"),
                                                Some(row_keyframe(&opacity_params)),
                                                |ui| {
                                                    slider_field(
                                                        ui,
                                                        &mut transform.opacity,
                                                        0.0..=100.0,
                                                        0.5,
                                                        2,
                                                    )
                                                },
                                            );
                                            rows.push((opacity_params, row));
                                            }
                                            if info.tintable {
                                                ui.add_space(crate::theme::SPACE_2);
                                                if let Some(choice) = crate::stickers_ui::sticker_color_section(ui, info.tint) {
                                                    let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                                    pending_effects.extend(set_tint_commands(tl, targets, choice));
                                                }
                                            }
                                            self.show_stabilize_section(ui, targets);
                                            self.show_tracking_section(ui, targets);
                                            self.show_canvas_section(ui, targets, &mut pending_effects);
                                            }

                                            let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                            for (params, row) in &rows {
                                                if row.changed {
                                                    push_param_changes(
                                                        &mut pending_effects,
                                                        tl,
                                                        targets,
                                                        params,
                                                        &transform,
                                                        &info.transform,
                                                    );
                                                }
                                                if row.toggled_keyframe {
                                                    let on_keyframe = params
                                                        .iter()
                                                        .any(|p| info.params[p.index()].on_keyframe);
                                                    for t in targets {
                                                        // The keyframe pins the value
                                                        // each clip already has.
                                                        let Some(effects) = target_effects(tl, t) else {
                                                            continue;
                                                        };
                                                        for p in params {
                                                            pending_effects.push(if on_keyframe {
                                                                remove_transform_keyframe((t.timeline, t.track_index, t.clip_id), t.source_frame, *p)
                                                            } else {
                                                                upsert_transform_keyframe((t.timeline, t.track_index, t.clip_id), t.source_frame, *p, effects
                                                                        .transform
                                                                        .track(*p)
                                                                        .value_at(t.source_frame))
                                                            });
                                                        }
                                                    }
                                                }
                                                if row.reset {
                                                    reset_groups.push((params.clone(), false));
                                                }
                                                // The arrows give a source frame, the playhead wants a timeline frame.
                                                if let Some(source_frame) = row.goto {
                                                    pending_playhead = self
                                                        .timeline_id
                                                        .and_then(|tid| {
                                                            self.session.project.timelines[tid]
                                                                .clip(primary.track_index, primary.clip_id)
                                                        })
                                                        .map(|c| c.timeline_frame_at(source_frame));
                                                }
                                            }

                                            // Fully keyed sections lose their keyframes; otherwise the
                                            // missing ones are added, pinning the current values.
                                            for params in keyed_sections {
                                                let remove = all_keyed(params) == Some(true);
                                                for t in targets {
                                                    let Some(effects) = target_effects(tl, t) else {
                                                        continue;
                                                    };
                                                    let clip = (t.timeline, t.track_index, t.clip_id);
                                                    for &p in params {
                                                        let track = effects.transform.track(p);
                                                        let keyed = track.keyframe_at(t.source_frame).is_some();
                                                        if remove && keyed {
                                                            pending_effects.push(remove_transform_keyframe(clip, t.source_frame, p));
                                                        } else if !remove && !keyed {
                                                            pending_effects.push(upsert_transform_keyframe(clip, t.source_frame, p, track.value_at(t.source_frame)));
                                                        }
                                                    }
                                                }
                                            }

                                            for (params, reset_flip) in reset_groups {
                                                for t in targets {
                                                    pending_effects.push(
                                                        reset_transform_params((t.timeline, t.track_index, t.clip_id), params.clone(), reset_flip),
                                                    );
                                                }
                                            }

                                            // One row per filter, in the order they were
                                            // dragged onto the clip from the Effects
                                            // panel; empty until there is one.
                                            if tab == properties_tabs::ClipTab::Adjust && !info.filters.is_empty() {
                                                ui.add_space(crate::theme::SPACE_2);
                                                let (open, _) = section_header(ui, &t!("props.filters"), false);
                                                for filter in info.filters.iter().filter(|_| open) {
                                                    let kind = filter.kind;
                                                    let mut enabled = filter.enabled;
                                                    let mut color_window_open = self.library_ribbon.editor == Some(crate::library_ribbon::RibbonTab::Color);
                                                    let reset = title_section_header_with(
                                                        ui,
                                                        &timeline_ui::filter_label(kind),
                                                        &mut enabled,
                                                        |ui| {
                                                            if kind.has_grade() {
                                                                crate::icon_toggle(ui, &mut color_window_open, crate::ToolbarIcon::Color)
                                                                    .on_hover_text(t!("color.open_window"));
                                                            }
                                                        },
                                                    );
                                                    if color_window_open != (self.library_ribbon.editor == Some(crate::library_ribbon::RibbonTab::Color)) {
                                                        if color_window_open {
                                                            self.open_ribbon_editor(crate::library_ribbon::RibbonTab::Color);
                                                        } else {
                                                            self.library_ribbon.editor = None;
                                                        }
                                                    }
                                                    let mut reset_radius = reset;
                                                    let mut reset_direction = reset;
                                                    let mut reset_amount = reset;
                                                    let mut reset_offset = reset;
                                                    let mut reset_grow = reset;
                                                    let mut reset_color = reset;
                                                    let mut new_color = None;
                                                    let mut keyframes: Vec<(KeyframeEdit, vv_core::KeyframeTarget)> = Vec::new();
                                                    let mut goto = None;
                                                    if kind.has_amount() {
                                                        let mut amount = filter.amount;
                                                        let row = param_row(
                                                            ui,
                                                            &t!("props.exposure_stops"),
                                                            Some(filter.amount_key),
                                                            |ui| slider_field(ui, &mut amount, vv_core::EXPOSURE_MIN..=vv_core::EXPOSURE_MAX, 0.01, 2),
                                                        );
                                                        let target = vv_core::KeyframeTarget::FilterAmount(kind);
                                                        if row.changed {
                                                            keyframes.push((KeyframeEdit::Set(vv_core::KeyframeValue::FilterAmount(kind, amount)), target));
                                                        }
                                                        if row.toggled_keyframe {
                                                            keyframes.push((KeyframeEdit::Toggle(filter.amount_key.on_keyframe), target));
                                                        }
                                                        reset_amount |= row.reset;
                                                        goto = row.goto;
                                                    }
                                                    if kind.is_blur() {
                                                        let mut radius = filter.radius;
                                                        let row = param_row(
                                                            ui,
                                                            &t!("props.blur_radius"),
                                                            Some(filter.radius_key),
                                                            |ui| slider_field(ui, &mut radius, 0.0..=vv_core::BLUR_RADIUS_MAX, 0.5, 1),
                                                        );
                                                        let target = vv_core::KeyframeTarget::FilterRadius(kind);
                                                        if row.changed {
                                                            keyframes.push((KeyframeEdit::Set(vv_core::KeyframeValue::FilterRadius(kind, radius)), target));
                                                        }
                                                        if row.toggled_keyframe {
                                                            keyframes.push((KeyframeEdit::Toggle(filter.radius_key.on_keyframe), target));
                                                        }
                                                        reset_radius |= row.reset;
                                                        goto = row.goto;

                                                        let mut direction = filter.direction;
                                                        let row = param_row(
                                                            ui,
                                                            &t!("props.blur_direction"),
                                                            Some(filter.direction_key),
                                                            |ui| {
                                                                let items: Vec<_> = vv_core::BlurDirection::ALL
                                                                    .iter()
                                                                    .map(|d| (*d, blur_direction_label(*d).to_string(), true))
                                                                    .collect();
                                                                preview_combo(
                                                                    ui,
                                                                    &format!("blur_direction_{kind:?}"),
                                                                    &mut direction,
                                                                    &items,
                                                                    Some(ui.available_width()),
                                                                    None,
                                                                    None,
                                                                )
                                                            },
                                                        );
                                                        let target = vv_core::KeyframeTarget::FilterDirection(kind);
                                                        if row.changed {
                                                            keyframes.push((KeyframeEdit::Set(vv_core::KeyframeValue::FilterDirection(kind, direction)), target));
                                                        }
                                                        if row.toggled_keyframe {
                                                            keyframes.push((KeyframeEdit::Toggle(filter.direction_key.on_keyframe), target));
                                                        }
                                                        reset_direction |= row.reset;
                                                        goto = goto.or(row.goto);
                                                    }
                                                    if kind == vv_core::FilterKind::Colorize {
                                                        let mut color = filter.color;
                                                        let row = color_row(ui, &t!("props.color"), &mut color);
                                                        if row.changed {
                                                            new_color = Some(color);
                                                        }
                                                        reset_color |= row.reset;
                                                    }
                                                    if kind == vv_core::FilterKind::ChromaKey {
                                                        let mut color = filter.color;
                                                        let row = color_row(ui, &t!("props.key_color"), &mut color);
                                                        if row.changed {
                                                            new_color = Some(color);
                                                        }
                                                        reset_color |= row.reset;
                                                        ui.horizontal(|ui| {
                                                            ui.add_space(PARAM_LABEL_WIDTH);
                                                            for (label, rgb) in [
                                                                (t!("props.key_green"), [0.0, 1.0, 0.0]),
                                                                (t!("props.key_blue"), [0.0, 0.28, 1.0]),
                                                            ] {
                                                                if ui.small_button(label).clicked() {
                                                                    new_color = Some(vv_core::Rgba { r: rgb[0], g: rgb[1], b: rgb[2], a: 1.0 });
                                                                }
                                                            }
                                                        });
                                                        for (label, value, key, set, reset) in [
                                                            (t!("props.key_tolerance"), filter.amount, filter.amount_key, vv_core::KeyframeValue::FilterAmount as fn(_, _) -> _, &mut reset_amount),
                                                            (t!("props.key_softness"), filter.grow, filter.grow_key, vv_core::KeyframeValue::FilterGrow, &mut reset_grow),
                                                            (t!("props.key_spill"), filter.radius, filter.radius_key, vv_core::KeyframeValue::FilterRadius, &mut reset_radius),
                                                        ] {
                                                            let mut value = value;
                                                            let row = param_row(ui, &label, Some(key), |ui| slider_field(ui, &mut value, 0.0..=100.0, 0.5, 1));
                                                            let set = set(kind, value);
                                                            let target = set.target();
                                                            if row.changed {
                                                                keyframes.push((KeyframeEdit::Set(set), target));
                                                            }
                                                            if row.toggled_keyframe {
                                                                keyframes.push((KeyframeEdit::Toggle(key.on_keyframe), target));
                                                            }
                                                            *reset |= row.reset;
                                                            goto = goto.or(row.goto);
                                                        }
                                                    }
                                                    if kind == vv_core::FilterKind::DropShadow {
                                                        let mut color = filter.color;
                                                        let row = color_row(ui, &t!("props.color"), &mut color);
                                                        if row.changed {
                                                            new_color = Some(color);
                                                        }
                                                        reset_color |= row.reset;

                                                        let mut offset = filter.offset;
                                                        let (frame_w, frame_h) = (timeline_size.0 as f32, timeline_size.1 as f32);
                                                        let row = param_row(ui, &t!("props.offset"), Some(filter.offset_key), |ui| {
                                                            axis_field(ui, "X", &mut offset[0], 0.5, 1, -frame_w..=frame_w)
                                                                | axis_field(ui, "Y", &mut offset[1], 0.5, 1, -frame_h..=frame_h)
                                                        });
                                                        for axis in vv_core::Axis::ALL {
                                                            let (value, before) = (offset[axis.index()], filter.offset[axis.index()]);
                                                            let target = vv_core::KeyframeTarget::FilterOffset(kind, axis);
                                                            if row.changed && value != before {
                                                                keyframes.push((KeyframeEdit::Set(vv_core::KeyframeValue::FilterOffset(kind, axis, value)), target));
                                                            }
                                                            if row.toggled_keyframe {
                                                                keyframes.push((KeyframeEdit::Toggle(filter.offset_key.on_keyframe), target));
                                                            }
                                                        }
                                                        reset_offset |= row.reset;
                                                        goto = goto.or(row.goto);

                                                        for (label, value, key, max, set, reset) in [
                                                            (t!("props.grow"), filter.grow, filter.grow_key, vv_core::SHADOW_GROW_MAX, vv_core::KeyframeValue::FilterGrow as fn(_, _) -> _, &mut reset_grow),
                                                            (t!("props.softness"), filter.radius, filter.radius_key, vv_core::BLUR_RADIUS_MAX, vv_core::KeyframeValue::FilterRadius, &mut reset_radius),
                                                            (t!("props.opacity"), filter.amount, filter.amount_key, 100.0, vv_core::KeyframeValue::FilterAmount, &mut reset_amount),
                                                        ] {
                                                            let mut value = value;
                                                            let row = param_row(ui, &label, Some(key), |ui| slider_field(ui, &mut value, 0.0..=max, 0.5, 1));
                                                            let set = set(kind, value);
                                                            let target = set.target();
                                                            if row.changed {
                                                                keyframes.push((KeyframeEdit::Set(set), target));
                                                            }
                                                            if row.toggled_keyframe {
                                                                keyframes.push((KeyframeEdit::Toggle(key.on_keyframe), target));
                                                            }
                                                            *reset |= row.reset;
                                                            goto = goto.or(row.goto);
                                                        }
                                                    }
                                                    if kind.has_grade() {
                                                        if self.color_editor_shown() {
                                                            ui.label(egui::RichText::new(t!("color.in_window")).weak());
                                                        } else {
                                                            let can_balance = self.can_auto_balance(targets);
                                                            let mut section = crate::grade_panel::grade_section(ui, &filter.grade, can_balance);
                                                            if section.auto_balance {
                                                                self.balance_isolated(&mut section, &filter.grade.value, targets[0]);
                                                            }
                                                            goto = goto.or(section.goto);
                                                            let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                                            pending_effects.extend(crate::grade_panel::grade_commands(tl, targets, &section));
                                                        }
                                                    }
                                                    if let Some(source_frame) = goto {
                                                        pending_playhead = self
                                                            .timeline_id
                                                            .and_then(|tid| {
                                                                self.session.project.timelines[tid]
                                                                    .clip(primary.track_index, primary.clip_id)
                                                            })
                                                            .map(|c| c.timeline_frame_at(source_frame));
                                                    }
                                                    if !reset
                                                        && !reset_radius
                                                        && !reset_direction
                                                        && !reset_amount
                                                        && !reset_offset
                                                        && !reset_grow
                                                        && !reset_color
                                                        && new_color.is_none()
                                                        && keyframes.is_empty()
                                                        && enabled == filter.enabled
                                                    {
                                                        continue;
                                                    }
                                                    let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                                    for t in targets {
                                                        let Some(effects) = target_effects(tl, t) else {
                                                            continue;
                                                        };
                                                        let Some(pos) = effects.filters.iter().position(|f| f.kind == kind) else {
                                                            continue;
                                                        };
                                                        let clip_ref = (t.timeline, t.track_index, t.clip_id);
                                                        let mut new_filters = effects.filters.clone();
                                                        let defaults = vv_core::ClipFilter::new(kind);
                                                        let own = &mut new_filters[pos];
                                                        if reset || enabled != filter.enabled {
                                                            own.enabled = enabled || reset;
                                                        }
                                                        if reset_radius {
                                                            own.radius = defaults.radius;
                                                        }
                                                        if reset_direction {
                                                            own.direction = defaults.direction;
                                                        }
                                                        if reset_amount {
                                                            own.amount = defaults.amount;
                                                        }
                                                        if reset {
                                                            own.grade = defaults.grade;
                                                        }
                                                        if reset_offset {
                                                            own.offset = defaults.offset.clone();
                                                        }
                                                        if reset_grow {
                                                            own.grow = defaults.grow.clone();
                                                        }
                                                        if reset_color {
                                                            own.color = defaults.color;
                                                        }
                                                        if let Some(color) = new_color {
                                                            own.color = color;
                                                        }
                                                        let mut pending_keyframes = Vec::new();
                                                        for (edit, target) in &keyframes {
                                                            let own = &mut new_filters[pos];
                                                            match edit.clone() {
                                                                // Without keyframes the value is the track's default.
                                                                KeyframeEdit::Set(vv_core::KeyframeValue::FilterRadius(_, v)) if own.radius.is_constant() => {
                                                                    own.radius.default = v;
                                                                }
                                                                KeyframeEdit::Set(vv_core::KeyframeValue::FilterDirection(_, v)) if own.direction.is_constant() => {
                                                                    own.direction.default = v;
                                                                }
                                                                KeyframeEdit::Set(vv_core::KeyframeValue::FilterAmount(_, v)) if own.amount.is_constant() => {
                                                                    own.amount.default = v;
                                                                }
                                                                KeyframeEdit::Set(vv_core::KeyframeValue::FilterOffset(_, axis, v)) if own.offset[axis.index()].is_constant() => {
                                                                    own.offset[axis.index()].default = v;
                                                                }
                                                                KeyframeEdit::Set(vv_core::KeyframeValue::FilterGrow(_, v)) if own.grow.is_constant() => {
                                                                    own.grow.default = v;
                                                                }
                                                                KeyframeEdit::Set(value) => {
                                                                    pending_keyframes.push(upsert_keyframe(clip_ref, t.source_frame, value));
                                                                }
                                                                KeyframeEdit::Toggle(true) => {
                                                                    pending_keyframes.push(remove_keyframe(clip_ref, t.source_frame, *target));
                                                                }
                                                                KeyframeEdit::Toggle(false) => {
                                                                    let value = match target {
                                                                        vv_core::KeyframeTarget::FilterRadius(_) => {
                                                                            vv_core::KeyframeValue::FilterRadius(kind, own.radius.value_at(t.source_frame))
                                                                        }
                                                                        vv_core::KeyframeTarget::FilterAmount(_) => {
                                                                            vv_core::KeyframeValue::FilterAmount(kind, own.amount.value_at(t.source_frame))
                                                                        }
                                                                        vv_core::KeyframeTarget::FilterOffset(_, axis) => {
                                                                            vv_core::KeyframeValue::FilterOffset(kind, *axis, own.offset[axis.index()].value_at(t.source_frame))
                                                                        }
                                                                        vv_core::KeyframeTarget::FilterGrow(_) => {
                                                                            vv_core::KeyframeValue::FilterGrow(kind, own.grow.value_at(t.source_frame))
                                                                        }
                                                                        _ => vv_core::KeyframeValue::FilterDirection(kind, own.direction.value_at(t.source_frame)),
                                                                    };
                                                                    pending_keyframes.push(upsert_keyframe(clip_ref, t.source_frame, value));
                                                                }
                                                            }
                                                        }
                                                        if new_filters != effects.filters {
                                                            pending_effects.push(set_filters(clip_ref, new_filters));
                                                        }
                                                        pending_effects.append(&mut pending_keyframes);
                                                    }
                                                }
                                            }

                                            if let Some(clip) = self.timeline_id.and_then(|tid| {
                                                self.session.project.timelines[tid].clip(primary.track_index, primary.clip_id)
                                            }).filter(|_| show_mask) {
                                                let in_clip = |f: &FrameIdx| (clip.source_in()..clip.source_out()).contains(f);
                                                let focused = self
                                                    .mask_focus
                                                    .filter(|(id, _)| *id == primary.clip_id)
                                                    .map(|(_, index)| index);
                                                let section = crate::mask_panel::masks_section(
                                                    ui,
                                                    &clip.effects.masks,
                                                    primary.source_frame,
                                                    in_clip,
                                                    crate::mask_panel::layer_size(source_size, timeline_size),
                                                    focused,
                                                );
                                                let goto = section.goto.map(|f| clip.timeline_frame_at(f));
                                                if let Some(focus) = section.focus {
                                                    self.mask_focus = focus.map(|index| (primary.clip_id, index));
                                                    self.mask_overlay.reset();
                                                    self.mask_overlay.drawing = section.draw;
                                                }
                                                if let Some(masks) = section.masks {
                                                    pending_effects.push(Box::new(vv_core::set_clip_masks(
                                                        primary.timeline,
                                                        primary.track_index,
                                                        primary.clip_id,
                                                        masks,
                                                    )));
                                                }
                                                pending_playhead = pending_playhead.or(goto);
                                            }

                                            // The color applies only to generator
                                            // clips: the other selected video
                                            // clips stay out of it.
                                            if is_solid_color && show_base {
                                                let solid: Vec<&PanelTarget> =
                                                    targets.iter().filter(|t| t.is_solid_color).collect();
                                                ui.add_space(crate::theme::SPACE_2);
                                                ui.horizontal(|ui| {
                                                    ui.label(egui::RichText::new(t!("props.color")).strong());
                                                    if keyframe_button(ui, color_kf_here).clicked()
                                                    {
                                                        let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                                        for t in &solid {
                                                            let own = target_effects(tl, t)
                                                                .and_then(|e| e.color.as_ref())
                                                                .map_or(color, |k| k.value_at(t.source_frame));
                                                            pending_effects.push(if color_kf_here {
                                                                remove_color_keyframe((t.timeline, t.track_index, t.clip_id), t.source_frame)
                                                            } else {
                                                                upsert_color_keyframe((t.timeline, t.track_index, t.clip_id), t.source_frame, own)
                                                            });
                                                        }
                                                    }
                                                });
                                                let mut rgba: [f32; 4] = color.into();
                                                if ui
                                                    .color_edit_button_rgba_unmultiplied(&mut rgba)
                                                    .changed()
                                                {
                                                    color = rgba.into();
                                                    let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                                    for t in &solid {
                                                        let constant = target_effects(tl, t)
                                                            .is_none_or(|e| e.color.as_ref().is_none_or(|k| k.is_constant()));
                                                        pending_effects.push(if constant {
                                                            set_color_default((t.timeline, t.track_index, t.clip_id), color)
                                                        } else {
                                                            upsert_color_keyframe((t.timeline, t.track_index, t.clip_id), t.source_frame, color)
                                                        });
                                                    }
                                                }
                                            }
                                            if tab == properties_tabs::ClipTab::Adjust
                                                && let Some(frame) = self.show_asset_effects_section(ui, &primary, &mut pending_effects)
                                            {
                                                pending_playhead = Some(frame);
                                            }
                                            match (tab, sub) {
                                                (properties_tabs::ClipTab::Adjust, _) => self.show_adjust_tab(ui, targets, &mut pending_effects),
                                                (_, properties_tabs::VideoSubTab::Mask) => {}
                                                (_, properties_tabs::VideoSubTab::RemoveBackground) => {
                                                    self.show_remove_background_tab(ui, targets, &info.filters, &mut pending_effects)
                                                }
                                                (_, properties_tabs::VideoSubTab::Retouch) => self.show_retouch_tab(ui, targets, &mut pending_effects),
                                                (_, properties_tabs::VideoSubTab::AutoZoom) => self.show_auto_zoom_tab(ui, &primary),
                                                (_, properties_tabs::VideoSubTab::Reframe) => self.show_reframe_tab(ui, &primary),
                                                _ => {}
                                            }
                                        }
                                        PropertiesTab::Audio => {
                                            let row = param_row(
                                                ui,
                                                &t!("props.volume"),
                                                Some(RowKeyframe {
                                                    on_keyframe: gain_kf_here,
                                                    prev: gain_prev,
                                                    next: gain_next,
                                                }),
                                                |ui| {
                                                    slider_field(
                                                        ui,
                                                        &mut gain,
                                                        vv_core::GAIN_DB_MIN..=vv_core::GAIN_DB_MAX,
                                                        0.2,
                                                        1,
                                                    )
                                                },
                                            );
                                            let tl = self.timeline_id.map(|id| &self.session.project.timelines[id]);
                                            if row.changed {
                                                for t in targets {
                                                    let constant = target_effects(tl, t)
                                                        .is_none_or(|e| e.gain_db.is_constant());
                                                    pending_effects.push(if constant {
                                                        set_gain_default((t.timeline, t.track_index, t.clip_id), gain)
                                                    } else {
                                                        upsert_gain_keyframe((t.timeline, t.track_index, t.clip_id), t.source_frame, gain)
                                                    });
                                                }
                                            }
                                            if row.toggled_keyframe {
                                                for t in targets {
                                                    let Some(effects) = target_effects(tl, t) else {
                                                        continue;
                                                    };
                                                    pending_effects.push(if gain_kf_here {
                                                        remove_gain_keyframe((t.timeline, t.track_index, t.clip_id), t.source_frame)
                                                    } else {
                                                        upsert_gain_keyframe((t.timeline, t.track_index, t.clip_id), t.source_frame, effects.gain_db.value_at(t.source_frame))
                                                    });
                                                }
                                            }
                                            if row.reset {
                                                for t in targets {
                                                    pending_effects.push(reset_gain((t.timeline, t.track_index, t.clip_id)));
                                                }
                                            }
                                            if let Some(source_frame) = row.goto {
                                                pending_playhead = self
                                                    .timeline_id
                                                    .and_then(|tid| {
                                                        self.session.project.timelines[tid]
                                                            .clip(primary.track_index, primary.clip_id)
                                                    })
                                                    .map(|c| c.timeline_frame_at(source_frame));
                                            }
                                            self.show_fade_rows(ui, targets, &mut pending_effects);
                                            self.show_audio_cleanup(ui, targets, &mut pending_effects);
                                            self.show_voice_section(ui, targets, &mut pending_effects);
                                        }
                                    }
                                }
                                _ => {
                                    ui.small(if self.properties_tab == PropertiesTab::Audio {
                                        t!("props.no_audio_clip")
                                    } else {
                                        t!("props.no_video_clip")
                                    });
                                }
                            }
                            }
                        } else if let Some(timeline_id) = self.timeline_id {
                            self.show_project_details(ui, timeline_id);
                        } else {
                            ui.label(t!("props.import_to_start"));
                        }
                        });
                });
        (pending_effects, pending_playhead)
    }
}
