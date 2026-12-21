//! Project format card shown in Properties when nothing is selected.

use super::*;
use crate::first_media::Ratio;

const SHORT_SIDES: [(u32, &str); 4] = [(720, "720p"), (1080, "1080p"), (1440, "2K"), (2160, "4K")];

/// `size` scaled to `short` on its shorter side, aspect kept, sides even.
pub(crate) fn with_short_side(size: (u32, u32), short: u32) -> (u32, u32) {
    let current = size.0.min(size.1).max(1);
    let scale = |v: u32| {
        (((u64::from(v) * u64::from(short) + u64::from(current) / 2) / u64::from(current)) as u32
            & !1)
            .max(2)
    };
    (scale(size.0), scale(size.1))
}

impl VenturiApp {
    pub(crate) fn show_project_details(&mut self, ui: &mut egui::Ui, timeline_id: TimelineId) {
        let timeline = &self.session.project.timelines[timeline_id];
        let (resolution, fps) = (timeline.resolution, timeline.fps);
        let ratio = Ratio::of(resolution);
        let folder_path = self
            .session
            .path()
            .and_then(|p| p.parent())
            .map(Path::to_path_buf);
        let name = self
            .session
            .path()
            .map(projects::project_name)
            .unwrap_or_else(|| timeline.name.clone());
        let ratio_text = ratio
            .label()
            .map_or_else(|| t!("player.original").into_owned(), str::to_owned);
        let fps_display = if (fps.as_f64() - fps.as_f64().round()).abs() < 0.01 {
            format!("{} fps", fps.as_f64().round() as i64)
        } else {
            format!("{:.2} fps", fps.as_f64())
        };

        ui_kit::inset_card(ui, theme::SPACE_3, |ui| {
            ui_kit::section_header(ui, &t!("details.format_title"), |ui| {
                let edit_label = if self.details_editing {
                    t!("details.done")
                } else {
                    t!("details.edit_ellipsis")
                };
                if ui
                    .add(
                        egui::Label::new(
                            egui::RichText::new(edit_label)
                                .size(theme::FONT_BODY)
                                .color(theme::ACCENT_TEXT),
                        )
                        .sense(egui::Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.details_editing = !self.details_editing;
                }
            });
            ui.add_space(theme::SPACE_2);

            ui.horizontal(|ui| {
                ui_kit::status_pill(ui, ui_kit::Tone::Neutral, &ratio_text, false);
                ui.label(
                    egui::RichText::new(format!(
                        "{} × {} · {fps_display} · Rec.709",
                        resolution.0, resolution.1
                    ))
                    .size(theme::FONT_BODY)
                    .color(theme::TEXT_SECONDARY),
                );
            });

            if let Some(dir) = &folder_path {
                ui.add_space(theme::SPACE_2);
                let short_dir = home::abbreviate_home(dir);
                ui.horizontal(|ui| {
                    let left_w = (ui.available_width() - 96.0).max(60.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_w, 24.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&short_dir)
                                        .size(theme::FONT_SMALL)
                                        .color(theme::TEXT_DISABLED),
                                )
                                .truncate(),
                            )
                            .on_hover_text(format!("{name}\n{}", dir.display()));
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui_kit::ghost_button(ui, t!("details.open_folder")).clicked() {
                            let _ = home::reveal_in_file_manager(dir);
                        }
                    });
                });
            }

            if self.details_editing {
                ui.add_space(theme::SPACE_3);
                let (sep, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter().hline(
                    sep.x_range(),
                    sep.center().y,
                    egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
                );
                ui.add_space(theme::SPACE_3);

                ui.label(
                    egui::RichText::new(t!("details.ratio"))
                        .size(theme::FONT_SMALL)
                        .color(theme::TEXT_SECONDARY),
                );
                ui.add_space(theme::SPACE_1);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_1, theme::SPACE_1);
                    for choice in Ratio::MENU {
                        let label = choice
                            .label()
                            .map_or_else(|| t!("player.original").into_owned(), str::to_owned);
                        if detail_chip(ui, ratio == choice, &label).clicked() {
                            self.set_project_ratio(choice);
                        }
                    }
                });

                ui.add_space(theme::SPACE_3);
                ui.label(
                    egui::RichText::new(t!("details.resolution"))
                        .size(theme::FONT_SMALL)
                        .color(theme::TEXT_SECONDARY),
                );
                ui.add_space(theme::SPACE_1);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_1, theme::SPACE_1);
                    for (short, label) in SHORT_SIDES {
                        let selected = resolution.0.min(resolution.1) == short;
                        if detail_chip(ui, selected, label).clicked() {
                            self.set_project_resolution(with_short_side(resolution, short));
                        }
                    }
                });

                ui.add_space(theme::SPACE_3);
                ui.label(
                    egui::RichText::new(t!("details.frame_rate"))
                        .size(theme::FONT_SMALL)
                        .color(theme::TEXT_SECONDARY),
                );
                ui.add_space(theme::SPACE_1);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_1, theme::SPACE_1);
                    for choice in first_media::STANDARD_FPS {
                        let choice = vv_core::Rational::new(choice, 1);
                        if detail_chip(ui, fps == choice, &choice.num.to_string()).clicked() {
                            self.set_project_fps(choice);
                        }
                    }
                });
            }
        });
    }
}

fn detail_chip(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(theme::FONT_BODY)
                .color(if selected {
                    theme::ACCENT_TEXT
                } else {
                    theme::TEXT_SECONDARY
                }),
        )
        .fill(if selected {
            theme::ACCENT_SOFT
        } else {
            theme::BG_RAISED
        })
        .stroke(egui::Stroke::new(
            1.0,
            if selected {
                theme::ACCENT_BORDER
            } else {
                theme::BORDER_SUBTLE
            },
        ))
        .corner_radius(theme::control_radius()),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
#[path = "tests/project_details.rs"]
mod tests;
