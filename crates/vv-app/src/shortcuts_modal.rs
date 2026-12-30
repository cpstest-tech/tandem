//! Searchable keyboard shortcuts overlay (`?`).

use crate::settings::Action;
use crate::{theme, ui_kit};

#[derive(Default)]
pub(crate) struct State {
    pub open: bool,
    pub query: String,
}

impl crate::VenturiApp {
    pub(crate) fn show_shortcuts_overlay(&mut self, ctx: &egui::Context) {
        if !self.shortcuts_overlay.open {
            return;
        }
        let mut open = self.shortcuts_overlay.open;
        let title = t!("shortcuts_overlay.title").into_owned();
        let keymap = self.settings.keymap.clone();
        ui_kit::modal_shell(
            ctx,
            "shortcuts_overlay",
            &title,
            egui::vec2(520.0, 480.0),
            &mut open,
            None,
            |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.shortcuts_overlay.query)
                        .hint_text(t!("shortcuts_overlay.search"))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(theme::SPACE_2);
                let q = self.shortcuts_overlay.query.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical()
                    .max_height(370.0)
                    .show(ui, |ui| {
                        for action in Action::ALL {
                            let label = action.label().into_owned();
                            let keys: Vec<String> = keymap
                                .shortcuts(action)
                                .iter()
                                .map(ToString::to_string)
                                .collect();
                            let joined = keys.join(" / ");
                            if !q.is_empty()
                                && !label.to_ascii_lowercase().contains(&q)
                                && !joined.to_ascii_lowercase().contains(&q)
                            {
                                continue;
                            }
                            ui.horizontal(|ui| {
                                ui.label(&label);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if joined.is_empty() {
                                            ui.weak("—");
                                        } else {
                                            ui.code(&joined);
                                        }
                                    },
                                );
                            });
                            ui.separator();
                        }
                    });
            },
        );
        self.shortcuts_overlay.open = open;
    }
}
