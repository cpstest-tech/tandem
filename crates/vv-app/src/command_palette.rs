//! Ctrl+K: Spotlight-style command palette covering actions, hubs, AI tools, and settings.

use crate::library_ribbon::Hub;
use crate::settings::Action;
use crate::settings_dialog::Section;
use crate::timeline_ui::TimelineCommand;
use crate::{VenturiApp, theme, ui_kit};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Entry {
    Action(Action),
    Command(TimelineCommand),
    Hub(Hub),
    Settings(Section),
    Broll,
}

impl Entry {
    fn category(self) -> &'static str {
        match self {
            Self::Hub(_) => "palette.cat_panel",
            Self::Settings(_) => "palette.cat_settings",
            Self::Broll => "palette.cat_ai",
            Self::Command(
                TimelineCommand::AutoCut
                | TimelineCommand::AutoZoom
                | TimelineCommand::Reframe
                | TimelineCommand::Dub
                | TimelineCommand::BeatSync,
            ) => "palette.cat_ai",
            Self::Command(_) => "palette.cat_timeline",
            Self::Action(_) => "palette.cat_action",
        }
    }

    fn tone(self) -> ui_kit::Tone {
        match self {
            Self::Broll
            | Self::Command(
                TimelineCommand::AutoCut
                | TimelineCommand::AutoZoom
                | TimelineCommand::Reframe
                | TimelineCommand::Dub
                | TimelineCommand::BeatSync,
            ) => ui_kit::Tone::Accent,
            Self::Hub(_) => ui_kit::Tone::Success,
            _ => ui_kit::Tone::Neutral,
        }
    }
}

/// Timeline commands that have no shortcut of their own.
const COMMANDS: [TimelineCommand; 11] = [
    TimelineCommand::AutoCut,
    TimelineCommand::AutoZoom,
    TimelineCommand::Reframe,
    TimelineCommand::Dub,
    TimelineCommand::Voiceover,
    TimelineCommand::BeatSync,
    TimelineCommand::FreezeFrame,
    TimelineCommand::Reverse,
    TimelineCommand::Mirror,
    TimelineCommand::SyncByAudio,
    TimelineCommand::MatchColor,
];

fn command_label(command: TimelineCommand) -> std::borrow::Cow<'static, str> {
    match command {
        TimelineCommand::AutoCut => t!("auto_cut.title"),
        TimelineCommand::AutoZoom => t!("auto_zoom.title"),
        TimelineCommand::Reframe => t!("reframe.title"),
        TimelineCommand::Dub => t!("dub.title"),
        TimelineCommand::Voiceover => t!("voiceover.title"),
        TimelineCommand::BeatSync => t!("beat.title"),
        TimelineCommand::FreezeFrame => t!("timeline.freeze_frame_action"),
        TimelineCommand::Reverse => t!("timeline.reverse"),
        TimelineCommand::Mirror => t!("timeline.mirror"),
        TimelineCommand::SyncByAudio => t!("sync.menu"),
        TimelineCommand::MatchColor => t!("color_match.menu"),
        _ => "".into(),
    }
}

fn settings_label(section: Section) -> std::borrow::Cow<'static, str> {
    match section {
        Section::General => t!("settings.section_general"),
        Section::Playback => t!("settings.section_playback"),
        Section::Recording => t!("settings.section_recording"),
        Section::AiProviders => t!("settings.section_ai"),
        Section::Integrations => t!("settings.section_integrations"),
        Section::Shortcuts => t!("settings.section_shortcuts"),
    }
}

/// Whether every word of `query` appears in `label`, in any order.
pub(crate) fn matches(label: &str, query: &str) -> bool {
    let label = label.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| label.contains(word))
}

#[derive(Default)]
pub(crate) struct State {
    pub(crate) open: bool,
    query: String,
    selected: usize,
    /// Run on the next frame, once the palette's text field let go of the keyboard.
    pub(crate) pending: Option<Entry>,
}

impl VenturiApp {
    fn palette_entries(&self) -> Vec<(Entry, String)> {
        let mut out = Vec::new();
        for hub in Hub::ALL {
            out.push((Entry::Hub(hub), hub.label().into_owned()));
        }
        for cmd in COMMANDS {
            out.push((Entry::Command(cmd), command_label(cmd).into_owned()));
        }
        out.push((Entry::Broll, t!("broll.button").into_owned()));
        for section in Section::ALL {
            out.push((
                Entry::Settings(section),
                format!("{} · {}", t!("settings.title"), settings_label(section)),
            ));
        }
        for action in Action::ALL {
            if action != Action::CommandPalette {
                out.push((Entry::Action(action), action.label().into_owned()));
            }
        }
        out
    }

    pub(crate) fn show_command_palette(&mut self, ctx: &egui::Context) {
        if !self.palette.open {
            return;
        }
        let keymap = &self.settings.keymap;
        let query = self.palette.query.clone();
        let entries: Vec<(Entry, String, Option<String>)> = self
            .palette_entries()
            .into_iter()
            .filter(|(entry, label)| {
                matches(label, &query) || matches(&t!(entry.category()), &query)
            })
            .map(|(entry, label)| {
                let shortcut = match entry {
                    Entry::Action(a) => keymap.shortcuts(a).first().map(ToString::to_string),
                    _ => None,
                };
                (entry, label, shortcut)
            })
            .collect();
        let mut chosen = None;
        let mut close = false;
        let viewport = ctx.content_rect().size();
        let width = 520.0_f32.min((viewport.x - theme::SPACE_6).max(300.0));

        let modal = egui::Modal::new(egui::Id::new("command_palette"))
            .backdrop_color(theme::MODAL_SCRIM)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .stroke(egui::Stroke::new(1.0, theme::BORDER_STRONG))
                    .corner_radius(theme::modal_radius())
                    .shadow(theme::modal_shadow()),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                let sr = ui_kit::search_field(
                    ui,
                    &mut self.palette.query,
                    "palette_search_input",
                    &t!("palette.hint"),
                    None,
                );
                sr.response.request_focus();
                if sr.changed {
                    self.palette.selected = 0;
                }
                let (up, down, enter, escape) = ui.input(|i| {
                    (
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::ArrowDown),
                        i.key_pressed(egui::Key::Enter),
                        i.key_pressed(egui::Key::Escape),
                    )
                });
                let count = entries.len();
                if count > 0 {
                    if down {
                        self.palette.selected = (self.palette.selected + 1) % count;
                    }
                    if up {
                        self.palette.selected = (self.palette.selected + count - 1) % count;
                    }
                    self.palette.selected = self.palette.selected.min(count - 1);
                }
                ui.add_space(theme::SPACE_2);
                egui::ScrollArea::vertical()
                    .max_height(340.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (i, (entry, label, shortcut)) in entries.iter().enumerate() {
                            let selected = i == self.palette.selected;
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 32.0),
                                egui::Sense::click(),
                            );
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if selected || resp.hovered() {
                                ui.painter().rect(
                                    rect,
                                    theme::RADIUS_CONTROL,
                                    if selected {
                                        theme::ACCENT_SOFT
                                    } else {
                                        theme::BG_RAISED_HOVER
                                    },
                                    if selected {
                                        egui::Stroke::new(1.0, theme::ACCENT_BORDER)
                                    } else {
                                        egui::Stroke::NONE
                                    },
                                    egui::StrokeKind::Inside,
                                );
                            }
                            let mut row_ui = ui.new_child(
                                egui::UiBuilder::new().max_rect(
                                    rect.shrink2(egui::vec2(theme::SPACE_2, 0.0)),
                                ),
                            );
                            row_ui.horizontal_centered(|ui| {
                                ui_kit::status_pill(
                                    ui,
                                    entry.tone(),
                                    &t!(entry.category()),
                                    false,
                                );
                                ui.label(
                                    egui::RichText::new(label)
                                        .size(theme::FONT_BODY)
                                        .color(if selected {
                                            theme::TEXT_PRIMARY
                                        } else {
                                            theme::TEXT_SECONDARY
                                        }),
                                );
                                if let Some(sc) = shortcut {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let galley = ui.painter().layout_no_wrap(
                                                sc.clone(),
                                                egui::FontId::proportional(theme::FONT_SMALL),
                                                theme::TEXT_DISABLED,
                                            );
                                            let sz = galley.size() + egui::vec2(10.0, 4.0);
                                            let (kr, _) =
                                                ui.allocate_exact_size(sz, egui::Sense::hover());
                                            ui.painter().rect_filled(
                                                kr,
                                                theme::RADIUS_TAG,
                                                theme::BG_INSET,
                                            );
                                            ui.painter().galley(
                                                kr.center() - galley.size() * 0.5,
                                                galley,
                                                theme::TEXT_DISABLED,
                                            );
                                        },
                                    );
                                }
                            });
                            if selected && (up || down) {
                                resp.scroll_to_me(None);
                            }
                            if resp.clicked() {
                                chosen = Some(*entry);
                            }
                        }
                        if entries.is_empty() {
                            ui.add_space(theme::SPACE_3);
                            ui.centered_and_justified(|ui| {
                                ui.label(
                                    egui::RichText::new(t!("palette.none"))
                                        .color(theme::TEXT_DISABLED),
                                );
                            });
                            ui.add_space(theme::SPACE_3);
                        }
                    });
                ui.add_space(theme::SPACE_2);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("↑↓")
                            .size(theme::FONT_SMALL)
                            .color(theme::TEXT_DISABLED),
                    );
                    ui.label(
                        egui::RichText::new("Enter")
                            .size(theme::FONT_SMALL)
                            .color(theme::TEXT_DISABLED),
                    );
                    ui.label(
                        egui::RichText::new("Esc")
                            .size(theme::FONT_SMALL)
                            .color(theme::TEXT_DISABLED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{}", entries.len()))
                                .size(theme::FONT_SMALL)
                                .color(theme::TEXT_DISABLED),
                        );
                    });
                });
                if enter && let Some((entry, _, _)) = entries.get(self.palette.selected) {
                    chosen = Some(*entry);
                }
                close = escape;
            });
        if chosen.is_some() || close || modal.should_close() {
            self.palette = State {
                pending: chosen,
                ..State::default()
            };
        }
    }

    /// Runs palette entries that are not shortcut actions.
    pub(crate) fn run_palette_entry(&mut self, ctx: &egui::Context, entry: Entry) {
        match entry {
            Entry::Action(_) => {}
            Entry::Command(command) => self.run_timeline_command(ctx, command),
            Entry::Hub(hub) => {
                self.select_hub(hub);
                self.reveal_block(crate::workspace::Block::Library);
            }
            Entry::Settings(section) => self.open_settings(section),
            Entry::Broll => {
                let count = self.insert_auto_broll();
                let message = if count == 0 {
                    t!("broll.none").into_owned()
                } else {
                    t!("broll.done", count = count).into_owned()
                };
                self.toast = Some((message, std::time::Instant::now()));
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/command_palette.rs"]
mod tests;
